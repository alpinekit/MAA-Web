use anyhow::{anyhow, Context, Result};
use libloading::Library;
use parking_lot::{Mutex, RwLock};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::ffi::{c_char, c_void, CStr, CString};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::broadcast;

pub type AsstHandle = *mut c_void;
pub type AsstBool = u8;
pub type AsstSize = u64;
pub type AsstMsgId = i32;
pub type AsstTaskId = i32;
pub type AsstAsyncCallId = i32;
pub type AsstOptionKey = i32;

pub type AsstApiCallback =
    Option<unsafe extern "C" fn(msg: AsstMsgId, details_json: *const c_char, custom_arg: *mut c_void)>;

/// Official MaaCore AsstMsg constants from callback-schema.md
pub mod msg_id {
    pub const INTERNAL_ERROR: i32 = 0;
    pub const INIT_FAILED: i32 = 1;
    pub const CONNECTION_INFO: i32 = 2;
    pub const ALL_TASKS_COMPLETED: i32 = 3;
    pub const ASYNC_CALL_INFO: i32 = 4;
    pub const DESTROYED: i32 = 5;

    pub const TASK_CHAIN_ERROR: i32 = 10000;
    pub const TASK_CHAIN_START: i32 = 10001;
    pub const TASK_CHAIN_COMPLETED: i32 = 10002;
    pub const TASK_CHAIN_EXTRA_INFO: i32 = 10003;
    pub const TASK_CHAIN_STOPPED: i32 = 10004;

    pub const SUB_TASK_ERROR: i32 = 20000;
    pub const SUB_TASK_START: i32 = 20001;
    pub const SUB_TASK_COMPLETED: i32 = 20002;
    pub const SUB_TASK_EXTRA_INFO: i32 = 20003;
    pub const SUB_TASK_STOPPED: i32 = 20004;

    pub const REPORT_REQUEST: i32 = 30000;
}

/// Official AsstStaticOptionKey constants from integration.md
#[allow(dead_code)]
pub mod static_option {
    pub const INVALID: i32 = 0;
    pub const CPU_OCR: i32 = 1;
    pub const GPU_OCR: i32 = 2;
}

/// Official AsstInstanceOptionKey constants from integration.md
#[allow(dead_code)]
pub mod instance_option {
    pub const INVALID: i32 = 0;
    pub const MINITOUCH_ENABLED: i32 = 1;
    pub const TOUCH_MODE: i32 = 2;
    pub const DEPLOYMENT_WITH_PAUSE: i32 = 3;
    pub const ADB_LITE_ENABLED: i32 = 4;
    pub const KILL_ADB_ON_EXIT: i32 = 5;
    pub const CLIENT_TYPE: i32 = 6;
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoreEvent {
    pub timestamp: String,
    pub msg_id: i32,
    pub msg_name: String,
    pub details: Value,
}

#[derive(Debug, Clone, Serialize)]
pub struct SelfCheckTaskResult {
    pub task_type: String,
    pub append_ok: bool,
    pub task_id: i32,
    pub set_params_ok: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct MaaSelfCheckReport {
    pub core_loaded: bool,
    pub core_version: String,
    pub resource_loaded: bool,
    pub handle_created: bool,
    pub tasks_checked: Vec<SelfCheckTaskResult>,
    pub all_passed: bool,
    pub asst_log_errors: Vec<String>,
}

struct RawSymbols {
    asst_set_user_dir: unsafe extern "C" fn(*const c_char) -> AsstBool,
    asst_load_resource: unsafe extern "C" fn(*const c_char) -> AsstBool,
    asst_set_static_option: unsafe extern "C" fn(AsstOptionKey, *const c_char) -> AsstBool,
    asst_create_ex: unsafe extern "C" fn(AsstApiCallback, *mut c_void) -> AsstHandle,
    asst_destroy: unsafe extern "C" fn(AsstHandle),
    asst_set_instance_option:
        unsafe extern "C" fn(AsstHandle, AsstOptionKey, *const c_char) -> AsstBool,
    asst_connect:
        unsafe extern "C" fn(AsstHandle, *const c_char, *const c_char, *const c_char) -> AsstBool,
    asst_async_connect: unsafe extern "C" fn(
        AsstHandle,
        *const c_char,
        *const c_char,
        *const c_char,
        AsstBool,
    ) -> AsstAsyncCallId,
    asst_set_connection_extras: unsafe extern "C" fn(*const c_char, *const c_char),
    asst_append_task: unsafe extern "C" fn(AsstHandle, *const c_char, *const c_char) -> AsstTaskId,
    asst_set_task_params:
        unsafe extern "C" fn(AsstHandle, AsstTaskId, *const c_char) -> AsstBool,
    asst_start: unsafe extern "C" fn(AsstHandle) -> AsstBool,
    asst_stop: unsafe extern "C" fn(AsstHandle) -> AsstBool,
    asst_running: unsafe extern "C" fn(AsstHandle) -> AsstBool,
    asst_connected: unsafe extern "C" fn(AsstHandle) -> AsstBool,
    asst_back_to_home: unsafe extern "C" fn(AsstHandle) -> AsstBool,
    asst_async_click: unsafe extern "C" fn(AsstHandle, i32, i32, AsstBool) -> AsstAsyncCallId,
    asst_async_screencap: unsafe extern "C" fn(AsstHandle, AsstBool) -> AsstAsyncCallId,
    asst_get_image: unsafe extern "C" fn(AsstHandle, *mut c_void, AsstSize) -> AsstSize,
    asst_get_image_bgr: unsafe extern "C" fn(AsstHandle, *mut c_void, AsstSize) -> AsstSize,
    asst_get_uuid: unsafe extern "C" fn(AsstHandle, *mut c_char, AsstSize) -> AsstSize,
    asst_get_tasks_list: unsafe extern "C" fn(AsstHandle, *mut AsstTaskId, AsstSize) -> AsstSize,
    asst_get_null_size: unsafe extern "C" fn() -> AsstSize,
    asst_get_version: unsafe extern "C" fn() -> *const c_char,
    asst_log: unsafe extern "C" fn(*const c_char, *const c_char),
}

struct CallbackContext {
    tx: broadcast::Sender<CoreEvent>,
}

unsafe extern "C" fn c_callback_trampoline(
    msg: AsstMsgId,
    details_json: *const c_char,
    custom_arg: *mut c_void,
) {
    if custom_arg.is_null() {
        return;
    }
    let ctx = &*(custom_arg as *const CallbackContext);
    let raw = if details_json.is_null() {
        "{}"
    } else {
        CStr::from_ptr(details_json).to_str().unwrap_or("{}")
    };
    let details: Value = serde_json::from_str(raw).unwrap_or_else(|_| Value::String(raw.to_string()));
    let event = CoreEvent {
        timestamp: chrono::Local::now().format("%Y-%m-%d %H:%M:%S%.3f").to_string(),
        msg_id: msg,
        msg_name: msg_id_name(msg).to_string(),
        details,
    };
    let _ = ctx.tx.send(event);
}

pub fn msg_id_name(id: i32) -> &'static str {
    match id {
        msg_id::INTERNAL_ERROR => "InternalError",
        msg_id::INIT_FAILED => "InitFailed",
        msg_id::CONNECTION_INFO => "ConnectionInfo",
        msg_id::ALL_TASKS_COMPLETED => "AllTasksCompleted",
        msg_id::ASYNC_CALL_INFO => "AsyncCallInfo",
        msg_id::DESTROYED => "Destroyed",
        msg_id::TASK_CHAIN_ERROR => "TaskChainError",
        msg_id::TASK_CHAIN_START => "TaskChainStart",
        msg_id::TASK_CHAIN_COMPLETED => "TaskChainCompleted",
        msg_id::TASK_CHAIN_EXTRA_INFO => "TaskChainExtraInfo",
        msg_id::TASK_CHAIN_STOPPED => "TaskChainStopped",
        msg_id::SUB_TASK_ERROR => "SubTaskError",
        msg_id::SUB_TASK_START => "SubTaskStart",
        msg_id::SUB_TASK_COMPLETED => "SubTaskCompleted",
        msg_id::SUB_TASK_EXTRA_INFO => "SubTaskExtraInfo",
        msg_id::SUB_TASK_STOPPED => "SubTaskStopped",
        msg_id::REPORT_REQUEST => "ReportRequest",
        _ => "Unknown",
    }
}

pub struct MaaCoreEngine {
    _lib: Library,
    sym: RawSymbols,
    handle: Mutex<AsstHandle>,
    _cb_ctx: Box<CallbackContext>,
    pub tx: broadcast::Sender<CoreEvent>,
    pub maa_root: RwLock<PathBuf>,
    pub user_dir: PathBuf,
    pub resource_loaded: RwLock<bool>,
    pub core_version: String,
    pub last_error: RwLock<Option<String>>,
}

// SAFETY: libMaaCore's AsstHandle API is thread-safe for control calls, and handle mutation is guarded by Mutex.
unsafe impl Send for MaaCoreEngine {}
unsafe impl Sync for MaaCoreEngine {}

impl MaaCoreEngine {
    pub fn load(maa_root: &Path, user_dir: &Path, ocr_mode: &str) -> Result<Arc<Self>> {
        std::fs::create_dir_all(user_dir)?;
        let candidates = [
            maa_root.join("libMaaCore.so"),
            maa_root.join("lib").join("libMaaCore.so"),
            PathBuf::from("/opt/maa/libMaaCore.so"),
        ];
        let lib_path = candidates
            .iter()
            .find(|p| p.exists())
            .cloned()
            .ok_or_else(|| anyhow!("libMaaCore.so not found in {:?}", candidates))?;

        tracing::info!("Loading native MaaCore from {}", lib_path.display());

        // Preload sibling shared libraries if present so dynamic linker resolves them without rpath hacks.
        let lib_dir = lib_path.parent().unwrap_or(maa_root);
        for dep in [
            "libc++abi.so.1",
            "libc++.so.1",
            "libunwind.so.1",
            "libMaaUtils.so",
            "libonnxruntime.so.1",
            "libfastdeploy_ppocr.so",
            "libopencv_world4.so.412",
            "libwebgpu_dawn.so",
            "libMaaAdbControlUnit.so",
        ] {
            let p = lib_dir.join(dep);
            if p.exists() {
                if let Ok(loaded) = unsafe { Library::new(&p) } {
                    std::mem::forget(loaded);
                }
            }
        }

        let lib = unsafe { Library::new(&lib_path) }
            .with_context(|| format!("dlopen {}", lib_path.display()))?;

        let sym = unsafe {
            RawSymbols {
                asst_set_user_dir: *lib.get(b"AsstSetUserDir\0")?,
                asst_load_resource: *lib.get(b"AsstLoadResource\0")?,
                asst_set_static_option: *lib.get(b"AsstSetStaticOption\0")?,
                asst_create_ex: *lib.get(b"AsstCreateEx\0")?,
                asst_destroy: *lib.get(b"AsstDestroy\0")?,
                asst_set_instance_option: *lib.get(b"AsstSetInstanceOption\0")?,
                asst_connect: *lib.get(b"AsstConnect\0")?,
                asst_async_connect: *lib.get(b"AsstAsyncConnect\0")?,
                asst_set_connection_extras: *lib.get(b"AsstSetConnectionExtras\0")?,
                asst_append_task: *lib.get(b"AsstAppendTask\0")?,
                asst_set_task_params: *lib.get(b"AsstSetTaskParams\0")?,
                asst_start: *lib.get(b"AsstStart\0")?,
                asst_stop: *lib.get(b"AsstStop\0")?,
                asst_running: *lib.get(b"AsstRunning\0")?,
                asst_connected: *lib.get(b"AsstConnected\0")?,
                asst_back_to_home: *lib.get(b"AsstBackToHome\0")?,
                asst_async_click: *lib.get(b"AsstAsyncClick\0")?,
                asst_async_screencap: *lib.get(b"AsstAsyncScreencap\0")?,
                asst_get_image: *lib.get(b"AsstGetImage\0")?,
                asst_get_image_bgr: *lib.get(b"AsstGetImageBgr\0")?,
                asst_get_uuid: *lib.get(b"AsstGetUUID\0")?,
                asst_get_tasks_list: *lib.get(b"AsstGetTasksList\0")?,
                asst_get_null_size: *lib.get(b"AsstGetNullSize\0")?,
                asst_get_version: *lib.get(b"AsstGetVersion\0")?,
                asst_log: *lib.get(b"AsstLog\0")?,
            }
        };

        let c_user_dir = CString::new(user_dir.to_string_lossy().as_ref())?;
        let user_dir_ok = unsafe { (sym.asst_set_user_dir)(c_user_dir.as_ptr()) } != 0;
        if !user_dir_ok {
            tracing::warn!("AsstSetUserDir returned false for {}", user_dir.display());
        }

        // Apply static OCR option BEFORE AsstLoadResource (required by MaaCore).
        if ocr_mode == "cpu" || ocr_mode.is_empty() {
            let c_empty = CString::new("")?;
            unsafe {
                (sym.asst_set_static_option)(static_option::CPU_OCR, c_empty.as_ptr());
            }
        } else {
            let c_gpu = CString::new(ocr_mode)?;
            unsafe {
                (sym.asst_set_static_option)(static_option::GPU_OCR, c_gpu.as_ptr());
            }
        }

        let c_res_root = CString::new(maa_root.to_string_lossy().as_ref())?;
        let res_ok = unsafe { (sym.asst_load_resource)(c_res_root.as_ptr()) } != 0;

        let version_ptr = unsafe { (sym.asst_get_version)() };
        let core_version = if version_ptr.is_null() {
            "unknown".to_string()
        } else {
            unsafe { CStr::from_ptr(version_ptr) }
                .to_string_lossy()
                .into_owned()
        };

        let (tx, _) = broadcast::channel(512);
        let mut cb_ctx = Box::new(CallbackContext { tx: tx.clone() });
        let ctx_ptr = (&mut *cb_ctx) as *mut CallbackContext as *mut c_void;
        let handle = unsafe { (sym.asst_create_ex)(Some(c_callback_trampoline), ctx_ptr) };
        if handle.is_null() {
            return Err(anyhow!("AsstCreateEx returned NULL handle"));
        }

        tracing::info!(
            "MaaCore initialized: version={}, resource_loaded={}",
            core_version,
            res_ok
        );

        Ok(Arc::new(Self {
            _lib: lib,
            sym,
            handle: Mutex::new(handle),
            _cb_ctx: cb_ctx,
            tx,
            maa_root: RwLock::new(maa_root.to_path_buf()),
            user_dir: user_dir.to_path_buf(),
            resource_loaded: RwLock::new(res_ok),
            core_version,
            last_error: RwLock::new(if res_ok {
                None
            } else {
                Some(format!("AsstLoadResource failed for {}", maa_root.display()))
            }),
        }))
    }

    pub fn reload_resource(&self, path: &Path) -> Result<bool> {
        let c_path = CString::new(path.to_string_lossy().as_ref())?;
        let ok = unsafe { (self.sym.asst_load_resource)(c_path.as_ptr()) } != 0;
        *self.resource_loaded.write() = ok;
        if ok {
            *self.maa_root.write() = path.to_path_buf();
            *self.last_error.write() = None;
        }
        Ok(ok)
    }

    pub fn load_global_resource(&self, client_type: &str) -> Result<bool> {
        if client_type == "Official" || client_type == "Bilibili" || client_type.is_empty() {
            return Ok(true);
        }
        let global_dir = self.maa_root.read().join("resource").join("global").join(client_type);
        if !global_dir.exists() {
            return Ok(false);
        }
        let c_path = CString::new(global_dir.to_string_lossy().as_ref())?;
        let ok = unsafe { (self.sym.asst_load_resource)(c_path.as_ptr()) } != 0;
        Ok(ok)
    }

    pub fn set_instance_option(&self, key: i32, value: &str) -> Result<bool> {
        let h = *self.handle.lock();
        let c_val = CString::new(value)?;
        Ok(unsafe { (self.sym.asst_set_instance_option)(h, key, c_val.as_ptr()) } != 0)
    }

    pub fn set_connection_extras(&self, name: &str, extras_json: &str) -> Result<()> {
        let c_name = CString::new(name)?;
        let c_extras = CString::new(extras_json)?;
        unsafe { (self.sym.asst_set_connection_extras)(c_name.as_ptr(), c_extras.as_ptr()) };
        Ok(())
    }

    pub fn async_connect(&self, adb_path: &str, address: &str, config: &str, block: bool) -> Result<i32> {
        let h = *self.handle.lock();
        let c_adb = CString::new(adb_path)?;
        let c_addr = CString::new(address)?;
        let c_cfg = CString::new(config)?;
        Ok(unsafe {
            (self.sym.asst_async_connect)(
                h,
                c_adb.as_ptr(),
                c_addr.as_ptr(),
                c_cfg.as_ptr(),
                u8::from(block),
            )
        })
    }

    pub fn append_task(&self, task_type: &str, params_json: &str) -> Result<i32> {
        let h = *self.handle.lock();
        let c_type = CString::new(task_type)?;
        let c_params = CString::new(params_json)?;
        Ok(unsafe { (self.sym.asst_append_task)(h, c_type.as_ptr(), c_params.as_ptr()) })
    }

    pub fn set_task_params(&self, task_id: i32, params_json: &str) -> Result<bool> {
        let h = *self.handle.lock();
        let c_params = CString::new(params_json)?;
        Ok(unsafe { (self.sym.asst_set_task_params)(h, task_id, c_params.as_ptr()) } != 0)
    }

    pub fn start(&self) -> bool {
        let h = *self.handle.lock();
        unsafe { (self.sym.asst_start)(h) != 0 }
    }

    pub fn stop(&self) -> bool {
        let h = *self.handle.lock();
        unsafe { (self.sym.asst_stop)(h) != 0 }
    }

    pub fn running(&self) -> bool {
        let h = *self.handle.lock();
        unsafe { (self.sym.asst_running)(h) != 0 }
    }

    pub fn connected(&self) -> bool {
        let h = *self.handle.lock();
        unsafe { (self.sym.asst_connected)(h) != 0 }
    }

    pub fn back_to_home(&self) -> bool {
        let h = *self.handle.lock();
        unsafe { (self.sym.asst_back_to_home)(h) != 0 }
    }

    pub fn async_click(&self, x: i32, y: i32, block: bool) -> i32 {
        let h = *self.handle.lock();
        unsafe { (self.sym.asst_async_click)(h, x, y, u8::from(block)) }
    }

    pub fn async_screencap(&self, block: bool) -> i32 {
        let h = *self.handle.lock();
        unsafe { (self.sym.asst_async_screencap)(h, u8::from(block)) }
    }

    pub fn get_image_png(&self) -> Option<Vec<u8>> {
        let h = *self.handle.lock();
        let null_sz = unsafe { (self.sym.asst_get_null_size)() };
        let mut cap = 4 * 1024 * 1024usize;
        for _ in 0..4 {
            let mut buf = vec![0u8; cap];
            let sz = unsafe { (self.sym.asst_get_image)(h, buf.as_mut_ptr() as *mut c_void, cap as u64) };
            if sz == null_sz || sz == 0 {
                return None;
            }
            if (sz as usize) <= cap {
                buf.truncate(sz as usize);
                return Some(buf);
            }
            cap = (sz as usize).saturating_add(4096);
        }
        None
    }

    pub fn get_image_bgr(&self) -> Option<Vec<u8>> {
        let h = *self.handle.lock();
        let null_sz = unsafe { (self.sym.asst_get_null_size)() };
        let cap = 3840 * 2160 * 3 + 4096;
        let mut buf = vec![0u8; cap];
        let sz = unsafe { (self.sym.asst_get_image_bgr)(h, buf.as_mut_ptr() as *mut c_void, cap as u64) };
        if sz == null_sz || sz == 0 || (sz as usize) > cap {
            return None;
        }
        buf.truncate(sz as usize);
        Some(buf)
    }

    pub fn get_uuid(&self) -> String {
        let h = *self.handle.lock();
        let null_sz = unsafe { (self.sym.asst_get_null_size)() };
        let mut buf = vec![0u8; 256];
        let sz = unsafe { (self.sym.asst_get_uuid)(h, buf.as_mut_ptr() as *mut c_char, buf.len() as u64) };
        if sz == null_sz || sz == 0 || (sz as usize) > buf.len() {
            return String::new();
        }
        buf.truncate(sz as usize);
        String::from_utf8_lossy(&buf).trim_end_matches('\0').to_string()
    }

    pub fn get_tasks_list(&self) -> Vec<i32> {
        let h = *self.handle.lock();
        let null_sz = unsafe { (self.sym.asst_get_null_size)() };
        let mut buf = vec![0i32; 256];
        let count = unsafe { (self.sym.asst_get_tasks_list)(h, buf.as_mut_ptr(), buf.len() as u64) };
        if count == null_sz || count == 0 {
            return Vec::new();
        }
        buf.truncate((count as usize).min(buf.len()));
        buf
    }

    pub fn log(&self, level: &str, message: &str) {
        if let (Ok(cl), Ok(cm)) = (CString::new(level), CString::new(message)) {
            unsafe { (self.sym.asst_log)(cl.as_ptr(), cm.as_ptr()) }
        }
    }

    /// Create an isolated temporary AsstHandle and validate ALL official MAA task types from docs/zh-cn/protocol/integration.md.
    pub fn self_test_all_tasks(&self) -> Result<MaaSelfCheckReport> {
        let test_handle = unsafe { (self.sym.asst_create_ex)(None, std::ptr::null_mut()) };
        if test_handle.is_null() {
            return Err(anyhow!("AsstCreateEx failed during self-test"));
        }

        // Set TouchMode & DeploymentWithPause options on test instance
        if let Ok(v) = CString::new("minitouch") {
            unsafe { (self.sym.asst_set_instance_option)(test_handle, instance_option::TOUCH_MODE, v.as_ptr()) };
        }
        if let Ok(v) = CString::new("1") {
            unsafe { (self.sym.asst_set_instance_option)(test_handle, instance_option::DEPLOYMENT_WITH_PAUSE, v.as_ptr()) };
        }

        let selftest_dir = self.user_dir.join("selftest");
        let _ = std::fs::create_dir_all(&selftest_dir);
        let copilot_sample = selftest_dir.join("copilot.json");
        let _ = std::fs::write(
            &copilot_sample,
            r#"{"stage_name":"main_01-07","opers":[],"groups":[],"actions":[{"type":"SpeedUp"}],"doc":{"title":"selftest"}}"#,
        );
        let builtin_sss = self
            .maa_root
            .read()
            .join("resource/copilot/雷神工业测试平台_Raythean_Industries_Test_Platform/SSS_雷神工业测试平台.json");
        let sss_sample = if builtin_sss.exists() {
            builtin_sss
        } else {
            let p = selftest_dir.join("sss.json");
            let _ = std::fs::write(
                &p,
                r#"{"type":"SSS","stage_name":"雷神工业测试平台","minimum_required":"v4.9.0","buff":"便携式医疗设备","equipment":["A","A","A","A","A","A","B","A"],"strategy":"优选策略","opers":[],"groups":[],"tool_men":{},"drops":[],"blacklist":[],"stages":[]}"#,
            );
            p
        };
        let paradox_sample = selftest_dir.join("paradox.json");
        let _ = std::fs::write(
            &paradox_sample,
            r#"{"stage_name":"mem_angel_1","opers":[],"groups":[],"actions":[{"type":"SpeedUp"}]}"#,
        );
        let video_sample = selftest_dir.join("test.mp4");
        let _ = std::fs::write(&video_sample, b"");

        let copilot_param = serde_json::json!({
            "enable": true,
            "filename": copilot_sample.to_string_lossy(),
            "loop_times": 1,
            "use_sanity_potion": false,
            "formation": false,
            "formation_index": 0,
            "add_trust": false,
            "ignore_requirements": false,
            "support_unit_usage": 0
        })
        .to_string();
        let sss_param = serde_json::json!({
            "enable": true,
            "filename": sss_sample.to_string_lossy(),
            "loop_times": 1
        })
        .to_string();
        let paradox_param = serde_json::json!({
            "enable": true,
            "filename": paradox_sample.to_string_lossy()
        })
        .to_string();
        let video_param = serde_json::json!({
            "enable": true,
            "filename": video_sample.to_string_lossy()
        })
        .to_string();

        let canonical_tasks: Vec<(&str, String)> = vec![
            ("StartUp", r#"{"enable":true,"client_type":"Official","start_game_enabled":false,"account_name":""}"#.into()),
            ("Fight", r#"{"enable":true,"stage":"1-7","medicine":0,"medicine_expire_days":0,"stone":0,"times":1,"series":0,"drops":{},"report_to_penguin":false,"report_to_yituliu":false,"server":"CN","client_type":"Official","DrGrandet":false}"#.into()),
            ("Recruit", r#"{"enable":true,"refresh":false,"select":[4,5],"confirm":[3,4],"level3_recruitment_permit_reserve":0,"first_tags":["高级资深干员"],"extra_tags_mode":0,"times":0,"set_time":true,"expedite":false,"preserve_tags":["支援机械"],"recruitment_time":{"3":540,"4":540},"report_to_penguin":false,"report_to_yituliu":false,"server":"CN"}"#.into()),
            ("Infrast", r#"{"enable":true,"mode":0,"facility":["Mfg","Trade","Power","Control","Reception","Office","Dorm"],"drones":"_NotUse","threshold":0.3,"replenish":false,"dorm_notstationed_enabled":false,"dorm_trust_enabled":true,"reception_message_board":true,"reception_clue_exchange":true,"reception_send_clue":true,"continue_training":false}"#.into()),
            ("Mall", r#"{"enable":true,"visit_friends":true,"shopping":true,"buy_first":["招聘许可","龙门币"],"blacklist":["家具零件"],"force_shopping_if_credit_full":false,"only_buy_discount":false,"reserve_max_credit":false,"credit_fight":false,"formation_index":0}"#.into()),
            ("Award", r#"{"enable":true,"award":true,"mail":true,"recruit":true,"orundum":false,"mining":false,"specialaccess":false,"signinevent":false}"#.into()),
            ("SwitchTheme", r#"{"enable":true,"themes":["夜间"]}"#.into()),
            ("Roguelike", r#"{"enable":true,"theme":"Sami","mode":0,"squad":"指挥分队","roles":"取长补短","core_char":"","use_support":false,"use_nonfriend_support":false,"starts_count":1,"difficulty":-1,"stop_at_final_boss":false,"stop_at_max_level":false,"investment_enabled":true,"investments_count":10,"stop_when_investment_full":false}"#.into()),
            ("Copilot", copilot_param),
            ("SSSCopilot", sss_param),
            ("ParadoxCopilot", paradox_param),
            ("Depot", r#"{"enable":true}"#.into()),
            ("OperBox", r#"{"enable":true}"#.into()),
            ("Reclamation", r#"{"enable":true,"theme":"Tales","mode":1,"tools_to_craft":["荧光棒"],"increment_mode":0,"num_craft_batches":16,"clear_store":true}"#.into()),
            ("StrongholdProtocol", r#"{"enable":true,"mode":"badge","theme":"Regulation","target":3,"runs":60,"attempts":0}"#.into()),
            ("Custom", r#"{"enable":true,"task_names":["StartUp"]}"#.into()),
            ("SingleStep", r#"{"enable":true,"type":"copilot","subtype":"stage","details":{"stage_name":"1-7"}}"#.into()),
            ("VideoRecognition", video_param),
            ("CloseDown", r#"{"enable":true,"client_type":"Official"}"#.into()),
        ];

        let mut results = Vec::with_capacity(canonical_tasks.len());
        let mut all_passed = *self.resource_loaded.read();

        for (task_type, params) in &canonical_tasks {
            let c_type = CString::new(*task_type)?;
            let c_params = CString::new(params.as_str())?;
            let tid = unsafe { (self.sym.asst_append_task)(test_handle, c_type.as_ptr(), c_params.as_ptr()) };
            let append_ok = tid > 0;
            // Some task types disallow set_params when certain fields are fixed, or support live enable update
            let set_params_ok = if append_ok {
                let live_json = CString::new(r#"{"enable":true}"#)?;
                unsafe { (self.sym.asst_set_task_params)(test_handle, tid, live_json.as_ptr()) != 0 }
            } else {
                false
            };
            if !append_ok {
                all_passed = false;
            }
            results.push(SelfCheckTaskResult {
                task_type: task_type.to_string(),
                append_ok,
                task_id: tid,
                set_params_ok,
            });
        }

        unsafe { (self.sym.asst_destroy)(test_handle) };

        let log_path = self.user_dir.join("debug").join("asst.log");
        let mut asst_log_errors = Vec::new();
        if let Ok(content) = std::fs::read_to_string(&log_path) {
            for line in content.lines().rev().take(200) {
                if line.contains("[ERR]") && (line.contains("InitFailed") || line.contains("LoadResource")) {
                    asst_log_errors.push(line.to_string());
                }
            }
        }

        Ok(MaaSelfCheckReport {
            core_loaded: true,
            core_version: self.core_version.clone(),
            resource_loaded: *self.resource_loaded.read(),
            handle_created: true,
            tasks_checked: results,
            all_passed,
            asst_log_errors,
        })
    }
}

impl Drop for MaaCoreEngine {
    fn drop(&mut self) {
        let h = *self.handle.lock();
        if !h.is_null() {
            unsafe { (self.sym.asst_destroy)(h) };
        }
    }
}

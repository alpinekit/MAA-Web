use crate::adb_compat;
use crate::orchestrator::AppState;
use crate::simd::frame_diff_sad_simd;
use anyhow::Result;
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Debug, Clone, Deserialize)]
pub struct ExportDepotRequest {
    pub format: String, // "penguin" | "arktools" | "arkplanner" | "yituliu" | "json"
}

#[derive(Debug, Clone, Deserialize)]
pub struct MiniTaskRequest {
    pub kind: String,
    #[serde(default)]
    pub params: Value,
}

#[derive(Debug, Clone, Serialize)]
pub struct MonitorFrameResponse {
    pub connected: bool,
    pub changed: bool,
    pub diff_sad: u64,
    pub image_png_base64: Option<String>,
}

/// Export cached Depot snapshot to PenguinStats / ArkTools / ArkPlanner / Yituliu / Raw JSON.
pub fn export_depot(state: &AppState, format: &str) -> Result<(String, String)> {
    let profile = state.profiles.read().active();
    let (_, data) = state
        .db
        .load_depot_snapshot(&profile.id)
        .unwrap_or_else(|| (String::new(), json!({})));

    let map = data.as_object().cloned().unwrap_or_default();
    let catalog = state.catalog.read();
    let _ = state.db.unlock_achievement("OperatorRoster", 1);

    let (filename, content) = match format {
        "penguin" => {
            let items: Vec<Value> = map
                .iter()
                .filter_map(|(id, q)| q.as_i64().map(|count| json!({ "id": id, "have": count })))
                .collect();
            let doc = json!({
                "@type": "@penguin-statistics/depot",
                "items": items
            });
            ("maa_depot_penguin.json".to_string(), serde_json::to_string_pretty(&doc)?)
        }
        "arktools" | "arkplanner" => {
            let mut out = serde_json::Map::new();
            for (id, q) in &map {
                let name = catalog.get_item_name(id);
                out.insert(name, q.clone());
            }
            ("maa_depot_planner.json".to_string(), serde_json::to_string_pretty(&Value::Object(out))?)
        }
        "yituliu" => {
            let doc = json!({ "type": "maa_depot", "data": data });
            ("maa_depot_yituliu.json".to_string(), serde_json::to_string_pretty(&doc)?)
        }
        _ => ("maa_depot_raw.json".to_string(), serde_json::to_string_pretty(&data)?),
    };
    Ok((filename, content))
}

/// Trigger one-shot toolbox task (Recruit 0-times calc, OperBox, Depot, Gacha, MiniGames, Reclamation, StrongholdProtocol).
pub async fn run_toolbox_task(state: &AppState, req: MiniTaskRequest) -> Result<i32> {
    if state.core.running() {
        anyhow::bail!("当前已有任务在运行中");
    }
    let profile = state.profiles.read().active();
    if profile.connection.auto_connect && !state.core.connected() {
        let _ = adb_compat::connect_device(&state.core, &profile.connection, &profile.run.client_type).await;
    }

    let (task_type, params) = match req.kind.as_str() {
        "recruit_recognize" => (
            "Recruit",
            json!({
                "enable": true,
                "refresh": false,
                "select": [],
                "confirm": [],
                "times": 0,
                "set_time": false,
                "expedite": false,
                "server": crate::orchestrator::task_chain::client_to_server(&profile.run.client_type)
            }),
        ),
        "operbox" => ("OperBox", json!({ "enable": true })),
        "depot" => ("Depot", json!({ "enable": true })),
        "gacha_once" => {
            let _ = state.db.unlock_achievement("RealGacha", 1);
            ("Custom", json!({ "enable": true, "task_names": ["GachaOnce"] }))
        }
        "gacha_ten" => {
            let _ = state.db.unlock_achievement("RealGacha", 1);
            ("Custom", json!({ "enable": true, "task_names": ["GachaTenTimes"] }))
        }
        "reclamation" => {
            let mut p = req.params.clone();
            if let Some(obj) = p.as_object_mut() {
                obj.insert("enable".into(), json!(true));
            } else {
                p = json!({
                    "enable": true,
                    "theme": "Tales",
                    "mode": 1,
                    "tools_to_craft": ["荧光棒"],
                    "increment_mode": 0,
                    "num_craft_batches": 16,
                    "clear_store": true
                });
            }
            ("Reclamation", p)
        }
        "stronghold" => {
            let mut p = req.params.clone();
            if let Some(obj) = p.as_object_mut() {
                obj.insert("enable".into(), json!(true));
            } else {
                p = json!({
                    "enable": true,
                    "mode": "badge",
                    "theme": "Regulation",
                    "target": 3,
                    "runs": 60,
                    "attempts": 0
                });
            }
            ("StrongholdProtocol", p)
        }
        "secret_front" => {
            let ending = req.params.get("ending").and_then(|v| v.as_str()).unwrap_or("EndingA");
            let task = format!("MiniGame@SecretFront@Begin@{ending}");
            ("Custom", json!({ "enable": true, "task_names": [task] }))
        }
        "auto_raise_potential" => {
            let use_normal = req.params.get("use_normal_token").and_then(|v| v.as_bool()).unwrap_or(false);
            (
                "Custom",
                json!({
                    "enable": true,
                    "task_names": ["MiniGame@AutoRaisePotential@Begin"],
                    "params": { "auto_raise_potential": { "use_normal_token": use_normal } }
                }),
            )
        }
        "material_synthesis" => (
            "Custom",
            json!({ "enable": true, "task_names": ["MiniGame@MaterialSynthesis@Begin"] }),
        ),
        "green_cert_store" => (
            "Custom",
            json!({ "enable": true, "task_names": ["Mall@GreenCertStore@Begin"] }),
        ),
        "yellow_cert_store" => (
            "Custom",
            json!({ "enable": true, "task_names": ["Mall@YellowCertStore@Begin"] }),
        ),
        "reclamation_store" => (
            "Custom",
            json!({ "enable": true, "task_names": ["RA@Store@Begin"] }),
        ),
        "current_activity_store" => {
            let blacklist = req.params.get("blacklist").cloned().unwrap_or_else(|| json!([]));
            (
                "Custom",
                json!({
                    "enable": true,
                    "task_names": ["SS@Store@Begin"],
                    "params": { "event_shop": { "blacklist": blacklist } }
                }),
            )
        }
        "current_activity_stages" => {
            let stage = req.params.get("stage").and_then(|v| v.as_str()).unwrap_or("");
            (
                "Fight",
                json!({
                    "enable": true,
                    "stage": stage,
                    "series": 0,
                    "times": 999
                }),
            )
        }
        custom_name => (
            "Custom",
            json!({ "enable": true, "task_names": [custom_name], "params": req.params }),
        ),
    };

    let tid = state.core.append_task(task_type, &params.to_string())?;
    if tid <= 0 {
        anyhow::bail!("添加工具箱任务失败: {task_type}");
    }
    state.core.start();
    state.push_log("info", format!("启动工具箱任务: {} [id={tid}]", req.kind));
    Ok(tid)
}

/// Capture a live screen frame for 牛牛监控 using SIMD SAD frame-diff to avoid redundant PNG encoding.
pub fn capture_monitor_frame(state: &AppState) -> MonitorFrameResponse {
    if !state.core.connected() {
        return MonitorFrameResponse {
            connected: false,
            changed: false,
            diff_sad: 0,
            image_png_base64: None,
        };
    }
    let _ = state.db.unlock_achievement("PeekScreen", 1);
    let _ = state.core.async_screencap(true);
    let bgr = state.core.get_image_bgr();
    let mut diff_sad = 1u64;
    let mut changed = true;

    if let Some(ref raw_bgr) = bgr {
        let mut prev = state.last_frame_bgr.write();
        if prev.len() == raw_bgr.len() {
            diff_sad = frame_diff_sad_simd(&prev, raw_bgr);
            // Skip encode if frame is virtually identical (average diff < 0.1 per byte)
            changed = diff_sad > (raw_bgr.len() as u64 / 20);
        }
        if changed {
            *prev = raw_bgr.clone();
        }
    }

    let image_png_base64 = if changed {
        state.core.get_image_png().map(|p| B64.encode(p))
    } else {
        None
    };

    MonitorFrameResponse {
        connected: true,
        changed,
        diff_sad,
        image_png_base64,
    }
}

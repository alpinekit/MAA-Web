use crate::ffi::{instance_option, MaaCoreEngine};
use crate::models::ConnectionSettings;
use anyhow::Result;
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use serde::Serialize;
use std::net::SocketAddr;
use std::time::{Duration, Instant};
use tokio::net::TcpStream;
use tokio::process::Command;

#[derive(Debug, Clone, Serialize)]
pub struct AdbDeviceInfo {
    pub address: String,
    pub state: String,
    pub source: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ScreencapBenchmark {
    pub connected: bool,
    pub attempts: usize,
    pub min_ms: u128,
    pub avg_ms: u128,
    pub max_ms: u128,
    pub preview_png_base64: Option<String>,
    pub message: String,
}

/// Apply downward-compatible MAA connection options onto the MaaCore instance.
pub fn apply_instance_connection_options(
    core: &MaaCoreEngine,
    conn: &ConnectionSettings,
    client_type: &str,
) -> Result<()> {
    let touch_mode = if conn.mumu_extras_enabled && conn.preset.starts_with("MuMu") {
        "MumuExtras"
    } else {
        conn.touch_mode.as_str()
    };
    core.set_instance_option(instance_option::TOUCH_MODE, touch_mode)?;
    core.set_instance_option(
        instance_option::ADB_LITE_ENABLED,
        if conn.adb_lite_enabled { "1" } else { "0" },
    )?;
    core.set_instance_option(
        instance_option::KILL_ADB_ON_EXIT,
        if conn.kill_adb_on_exit { "1" } else { "0" },
    )?;
    core.set_instance_option(
        instance_option::DEPLOYMENT_WITH_PAUSE,
        if conn.deployment_with_pause { "1" } else { "0" },
    )?;
    if !client_type.is_empty() {
        core.set_instance_option(instance_option::CLIENT_TYPE, client_type)?;
    }
    if conn.mumu_extras_enabled && !conn.mumu_install_path.is_empty() {
        let extras = serde_json::json!({
            "mumu": {
                "enable": true,
                "path": conn.mumu_install_path,
                "index": extract_mumu_index(&conn.address),
            }
        });
        core.set_connection_extras("MuMuEmulator12", &extras.to_string())?;
    }
    Ok(())
}

fn extract_mumu_index(address: &str) -> i32 {
    if let Some((_, port_str)) = address.rsplit_once(':') {
        if let Ok(port) = port_str.parse::<i32>() {
            if port >= 16384 {
                return (port - 16384) / 32;
            }
        }
    }
    0
}

/// Scan both `adb devices` and common host-network emulator/container ADB ports.
pub async fn scan_adb_devices(adb_path: &str) -> Vec<AdbDeviceInfo> {
    let mut found = Vec::new();
    let adb_bin = if adb_path.trim().is_empty() {
        "adb"
    } else {
        adb_path.trim()
    };

    if let Ok(out) = Command::new(adb_bin).arg("devices").output().await {
        let text = String::from_utf8_lossy(&out.stdout);
        for line in text.lines().skip(1) {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 2 {
                found.push(AdbDeviceInfo {
                    address: parts[0].to_string(),
                    state: parts[1].to_string(),
                    source: "adb devices".to_string(),
                });
            }
        }
    }

    // Host-network port probe for Redroid / Waydroid / MuMu / LD / BlueStacks containers
    let candidate_ports = [5555u16, 5557, 16384, 16416, 7555, 62001, 21503];
    for port in candidate_ports {
        let addr_str = format!("127.0.0.1:{port}");
        if found.iter().any(|d| d.address == addr_str) {
            continue;
        }
        if let Ok(sock_addr) = addr_str.parse::<SocketAddr>() {
            if tokio::time::timeout(Duration::from_millis(120), TcpStream::connect(sock_addr))
                .await
                .map(|r| r.is_ok())
                .unwrap_or(false)
            {
                found.push(AdbDeviceInfo {
                    address: addr_str,
                    state: "tcp_open".to_string(),
                    source: "host-network probe".to_string(),
                });
            }
        }
    }

    found
}

pub async fn connect_device(
    core: &MaaCoreEngine,
    conn: &ConnectionSettings,
    client_type: &str,
) -> Result<(bool, String)> {
    apply_instance_connection_options(core, conn, client_type)?;
    let adb_bin = if conn.adb_path.trim().is_empty() {
        "adb".to_string()
    } else {
        conn.adb_path.trim().to_string()
    };
    let preset = if conn.preset.trim().is_empty() {
        "General".to_string()
    } else {
        conn.preset.trim().to_string()
    };

    if conn.restart_adb_on_fail && !conn.address.is_empty() {
        let _ = Command::new(&adb_bin)
            .args(["connect", &conn.address])
            .output()
            .await;
    }

    let call_id = core.async_connect(&adb_bin, &conn.address, &preset, true)?;
    let ok = call_id > 0 && core.connected();
    let uuid = if ok { core.get_uuid() } else { String::new() };
    let msg = if ok {
        format!("已连接 {} (UUID: {})", conn.address, uuid)
    } else {
        format!("连接请求已下发 (call_id={call_id})，当前未检测到在线设备 {}", conn.address)
    };
    Ok((ok, msg))
}

pub fn run_screencap_benchmark(core: &MaaCoreEngine) -> ScreencapBenchmark {
    if !core.connected() {
        return ScreencapBenchmark {
            connected: false,
            attempts: 0,
            min_ms: 0,
            avg_ms: 0,
            max_ms: 0,
            preview_png_base64: None,
            message: "未连接到模拟器/容器设备，请先执行连接测试或检查 ADB 地址".to_string(),
        };
    }

    let mut durations = Vec::with_capacity(5);
    let mut last_png = None;
    for _ in 0..5 {
        let t = Instant::now();
        let id = core.async_screencap(true);
        let elapsed = t.elapsed().as_millis();
        if id > 0 {
            durations.push(elapsed);
            last_png = core.get_image_png();
        }
    }

    if durations.is_empty() {
        return ScreencapBenchmark {
            connected: true,
            attempts: 5,
            min_ms: 0,
            avg_ms: 0,
            max_ms: 0,
            preview_png_base64: None,
            message: "截图失败，请检查 ADB 连接和截图配置".to_string(),
        };
    }

    let min_ms = *durations.iter().min().unwrap_or(&0);
    let max_ms = *durations.iter().max().unwrap_or(&0);
    let avg_ms = durations.iter().sum::<u128>() / durations.len() as u128;

    ScreencapBenchmark {
        connected: true,
        attempts: durations.len(),
        min_ms,
        avg_ms,
        max_ms,
        preview_png_base64: last_png.map(|b| B64.encode(b)),
        message: format!("截图测试完成: min={min_ms}ms avg={avg_ms}ms max={max_ms}ms"),
    }
}

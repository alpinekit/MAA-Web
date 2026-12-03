use crate::models::NotificationSettings;
use crate::orchestrator::task_chain::{start_link_start, stop_tasks};
use crate::orchestrator::{AppState, RemoteQueuedTask};
use chrono::Local;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::sync::Arc;
use tokio::time::{interval, Duration};

/// Spawn 8-slot timer scheduler + optional Remote Control polling loop.
pub fn spawn_background_services(state: Arc<AppState>) {
    // 1. Timer scheduler (checks every 20s, fires once per minute match)
    let st_timer = state.clone();
    tokio::spawn(async move {
        let mut last_fired = String::new();
        let mut ticker = interval(Duration::from_secs(20));
        loop {
            ticker.tick().await;
            let profile = st_timer.profiles.read().active();
            if !profile.timer.auto_start_maa && !profile.timer.slots.iter().any(|s| s.enabled) {
                continue;
            }
            let now_hhmm = Local::now().format("%H:%M").to_string();
            let now_min_key = Local::now().format("%Y-%m-%d %H:%M").to_string();
            if last_fired == now_min_key {
                continue;
            }
            for slot in &profile.timer.slots {
                if slot.enabled && slot.time == now_hhmm {
                    last_fired = now_min_key.clone();
                    st_timer.push_log("info", format!("定时任务 #{} ({}) 触发 Link Start!", slot.id, slot.time));
                    if profile.timer.custom_profile_per_slot && !slot.profile_id.is_empty() {
                        let _ = st_timer
                            .profiles
                            .write()
                            .switch_active(&st_timer.data_dir, &slot.profile_id);
                    }
                    if profile.timer.force_run_on_timer && st_timer.core.running() {
                        stop_tasks(&st_timer);
                        tokio::time::sleep(Duration::from_secs(1)).await;
                    }
                    let st_run = st_timer.clone();
                    tokio::spawn(async move {
                        let _ = start_link_start(st_run, None).await;
                    });
                    break;
                }
            }
        }
    });

    // 2. Outbound MAA Remote Control polling client (docs/zh-cn/protocol/remote-control-schema.md)
    let st_rc = state;
    tokio::spawn(async move {
        let mut seen_ids: HashSet<String> = HashSet::new();
        loop {
            let rc = st_rc.profiles.read().active().remote_control;
            let sleep_ms = rc.poll_interval_ms.clamp(500, 60_000);
            if rc.enabled && !rc.get_task_endpoint.trim().is_empty() {
                if let Ok(resp) = st_rc
                    .http_client
                    .post(rc.get_task_endpoint.trim())
                    .json(&json!({ "user": rc.user_id, "device": rc.device_id }))
                    .send()
                    .await
                {
                    if let Ok(val) = resp.json::<Value>().await {
                        if let Some(tasks) = val.get("tasks").and_then(|v| v.as_array()) {
                            for t in tasks {
                                let tid = t.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
                                let ttype = t.get("type").and_then(|v| v.as_str()).unwrap_or("").to_string();
                                if tid.is_empty() || seen_ids.contains(&tid) {
                                    continue;
                                }
                                seen_ids.insert(tid.clone());
                                let (status, payload) = execute_remote_command(&st_rc, &ttype, t.get("params")).await;
                                if !rc.report_status_endpoint.trim().is_empty() {
                                    let _ = st_rc
                                        .http_client
                                        .post(rc.report_status_endpoint.trim())
                                        .json(&json!({
                                            "user": rc.user_id,
                                            "device": rc.device_id,
                                            "task": tid,
                                            "status": status,
                                            "payload": payload,
                                        }))
                                        .send()
                                        .await;
                                }
                            }
                        }
                    }
                }
            }
            tokio::time::sleep(Duration::from_millis(sleep_ms)).await;
        }
    });
}

async fn execute_remote_command(
    state: &Arc<AppState>,
    ttype: &str,
    params: Option<&Value>,
) -> (&'static str, String) {
    match ttype {
        "LinkStart" => match start_link_start(state.clone(), None).await {
            Ok(_) => ("SUCCESS", String::new()),
            Err(e) => ("FAILED", e.to_string()),
        },
        s if s.starts_with("LinkStart-") => {
            let sub = s.trim_start_matches("LinkStart-");
            let mapped = match sub {
                "WakeUp" => "WakeUp",
                "Combat" => "Fight",
                "Base" => "Infrast",
                "Mall" => "Mall",
                "Mission" => "Award",
                "Recruiting" => "Recruit",
                "AutoRoguelike" => "Roguelike",
                _ => sub,
            };
            match start_link_start(state.clone(), Some(mapped.to_string())).await {
                Ok(_) => ("SUCCESS", String::new()),
                Err(e) => ("FAILED", e.to_string()),
            }
        }
        "StopTask" => {
            stop_tasks(state);
            ("SUCCESS", String::new())
        }
        "HeartBeat" => {
            let active = state.running_status.read().active_task_name.clone();
            ("SUCCESS", active)
        }
        "CaptureImage" | "CaptureImageNow" => {
            let frame = crate::orchestrator::tools::capture_monitor_frame(state);
            if let Some(b64) = frame.image_png_base64 {
                ("SUCCESS", b64)
            } else {
                ("FAILED", "not connected or screencap unavailable".to_string())
            }
        }
        "Settings-ConnectAddress" => {
            if let Some(addr) = params.and_then(|v| v.as_str()) {
                let mut prof = state.profiles.read().active();
                prof.connection.address = addr.to_string();
                let _ = state.profiles.write().save_profile(prof);
                ("SUCCESS", addr.to_string())
            } else {
                ("FAILED", "missing address param".to_string())
            }
        }
        "Settings-Stage1" => {
            if let Some(stage) = params.and_then(|v| v.as_str()) {
                let mut prof = state.profiles.read().active();
                if let Some(fight) = prof.tasks.iter_mut().find(|t| t.task_type == "Fight") {
                    if let Some(obj) = fight.config.as_object_mut() {
                        obj.insert("stage1".into(), json!(stage));
                    }
                }
                let _ = state.profiles.write().save_profile(prof);
                ("SUCCESS", stage.to_string())
            } else {
                ("FAILED", "missing stage param".to_string())
            }
        }
        _ => ("FAILED", format!("unsupported remote task type: {ttype}")),
    }
}

pub fn enqueue_remote_task(state: &AppState, task: RemoteQueuedTask) {
    state.remote_task_queue.write().push(task);
}

pub async fn send_notifications(
    client: &reqwest::Client,
    settings: &NotificationSettings,
    title: &str,
    content: &str,
) -> Vec<(String, bool, String)> {
    let prefixed = format!("[MAA-Web] {title}");
    let mut results = Vec::new();
    for ch in &settings.channels {
        if !ch.enabled {
            continue;
        }
        let res = match ch.id.as_str() {
            "Webhook" => {
                if ch.endpoint.is_empty() {
                    Err("未配置 Webhook URL".to_string())
                } else {
                    client
                        .post(&ch.endpoint)
                        .json(&json!({ "title": prefixed, "content": content }))
                        .send()
                        .await
                        .map(|r| r.status().is_success())
                        .map_err(|e| e.to_string())
                }
            }
            "ServerChan" => {
                let url = format!("https://sctapi.ftqq.com/{}.send", ch.token);
                client
                    .post(&url)
                    .json(&json!({ "title": prefixed, "desp": content }))
                    .send()
                    .await
                    .map(|r| r.status().is_success())
                    .map_err(|e| e.to_string())
            }
            "Bark" => {
                let base = ch.endpoint.trim_end_matches('/');
                let url = format!("{base}/{}", ch.token);
                client
                    .post(&url)
                    .json(&json!({ "title": prefixed, "body": content }))
                    .send()
                    .await
                    .map(|r| r.status().is_success())
                    .map_err(|e| e.to_string())
            }
            "DingTalk" | "Feishu" => {
                let body = if ch.id == "Feishu" {
                    json!({ "msg_type": "text", "content": { "text": format!("{prefixed}\n{content}") } })
                } else {
                    json!({ "msgtype": "text", "text": { "content": format!("{prefixed}\n{content}") } })
                };
                client
                    .post(&ch.endpoint)
                    .json(&body)
                    .send()
                    .await
                    .map(|r| r.status().is_success())
                    .map_err(|e| e.to_string())
            }
            "Telegram" => {
                let url = format!("https://api.telegram.org/bot{}/sendMessage", ch.token);
                client
                    .post(&url)
                    .json(&json!({ "chat_id": ch.extra, "text": format!("{prefixed}\n{content}") }))
                    .send()
                    .await
                    .map(|r| r.status().is_success())
                    .map_err(|e| e.to_string())
            }
            "PushPlus" => {
                client
                    .post("https://www.pushplus.plus/send")
                    .json(&json!({ "token": ch.token, "title": prefixed, "content": content }))
                    .send()
                    .await
                    .map(|r| r.status().is_success())
                    .map_err(|e| e.to_string())
            }
            "Gotify" => {
                let url = format!("{}/message?token={}", ch.endpoint.trim_end_matches('/'), ch.token);
                client
                    .post(&url)
                    .json(&json!({ "title": prefixed, "message": content, "priority": 5 }))
                    .send()
                    .await
                    .map(|r| r.status().is_success())
                    .map_err(|e| e.to_string())
            }
            "OneBot" => {
                client
                    .post(&ch.endpoint)
                    .json(&json!({ "message": format!("{prefixed}\n{content}"), "user_id": ch.extra }))
                    .send()
                    .await
                    .map(|r| r.status().is_success())
                    .map_err(|e| e.to_string())
            }
            _ => Err(format!("未知通知渠道 {}", ch.id)),
        };

        match res {
            Ok(ok) => results.push((ch.id.clone(), ok, if ok { "发送成功".into() } else { "HTTP 非 2xx".into() })),
            Err(err) => results.push((ch.id.clone(), false, err)),
        }
    }
    results
}

use crate::adb_compat;
use crate::models::{MaaProfile, TaskNode};
use crate::orchestrator::copilot::{
    query_prts_copilots, resolve_copilot, start_copilot, CopilotRunRequest,
};
use crate::orchestrator::scheduler_remote_notify::{enqueue_remote_task, send_notifications};
use crate::orchestrator::task_chain::{start_link_start, stop_tasks};
use crate::orchestrator::tools::{
    capture_monitor_frame, export_depot, run_toolbox_task, MiniTaskRequest,
};
use crate::orchestrator::updater::{check_updates, hot_update_resources, CheckUpdateQuery};
use crate::orchestrator::{AppState, RemoteQueuedTask};
use crate::simd::run_simd_benchmark;
use axum::extract::ws::{Message, WebSocket};
use axum::extract::{Multipart, Path, Query, State, WebSocketUpgrade};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use futures_util::StreamExt;
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;
use tower_http::compression::CompressionLayer;
use tower_http::cors::CorsLayer;
use tower_http::services::ServeDir;

pub fn build_router(state: Arc<AppState>) -> Router {
    let api = Router::new()
        .route("/health", get(health))
        .route("/status", get(get_status))
        .route("/ui-schema", get(get_ui_schema))
        .route("/system/simd", get(get_simd_info))
        .route("/test/maa-selfcheck", get(run_selfcheck).post(run_selfcheck))
        // Profiles & Task Queue
        .route("/profiles", get(list_profiles).post(create_profile))
        .route("/profiles/active", get(get_active_profile).put(update_active_profile))
        .route("/profiles/:id/activate", post(activate_profile))
        .route("/profiles/:id", delete(delete_profile))
        .route("/tasks/start", post(api_start_tasks))
        .route("/tasks/stop", post(api_stop_tasks))
        .route("/tasks/reorder", post(api_reorder_tasks))
        .route("/logs", get(get_logs).delete(clear_logs))
        // Daily Battle Report (作战日报)
        .route("/stats/report", get(get_daily_report))
        .route("/stats/record", post(post_battle_record))
        .route("/stats/prune", post(prune_daily_report))
        // Copilot (自动战斗)
        .route("/copilot/resolve", post(api_resolve_copilot))
        .route("/copilot/start", post(api_start_copilot))
        .route("/copilot/query", get(api_query_copilot))
        .route("/copilot/upload", post(api_upload_copilot))
        // Tools (小工具)
        .route("/tools/recruit/calc", post(api_calc_recruit))
        .route("/tools/run", post(api_run_toolbox_task))
        .route("/tools/depot", get(api_get_depot))
        .route("/tools/depot/export", get(api_export_depot))
        .route("/tools/operbox", get(api_get_operbox))
        .route("/tools/monitor/frame", get(api_monitor_frame))
        .route("/tools/monitor/click", post(api_monitor_click))
        .route("/tools/monitor/back", post(api_monitor_back))
        // Connection (连接设置 & 向下兼容)
        .route("/connection/scan", get(api_scan_adb))
        .route("/connection/connect", post(api_connect_adb))
        .route("/connection/screencap-test", post(api_screencap_test))
        // Updates (更新设置 + SIMD 增量资源更新)
        .route("/update/check", get(api_check_update))
        .route("/update/resources", post(api_update_resources))
        // Notifications & Achievements
        .route("/notifications/test", post(api_test_notifications))
        .route("/achievements", get(api_list_achievements))
        .route("/achievements/unlock", post(api_unlock_achievement))
        // Remote Control management
        .route("/remote/enqueue", post(api_enqueue_remote))
        .route("/remote/reports", get(api_get_remote_reports));

    Router::new()
        .nest("/api", api)
        .route("/ws/events", get(ws_handler))
        // Official MAA Remote Control Protocol endpoints (remote-control-schema.md)
        .route("/maa/getTask", post(maa_remote_get_task))
        .route("/maa/reportStatus", post(maa_remote_report_status))
        .fallback_service(ServeDir::new(&state.web_dir).append_index_html_on_directories(true))
        .layer(CompressionLayer::new())
        .layer(CorsLayer::permissive())
        .with_state(state)
}

async fn health() -> impl IntoResponse {
    Json(json!({ "ok": true, "service": "maa-web" }))
}

async fn get_status(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    let profile = state.profiles.read().active();
    let rt = state.running_status.read().clone();
    let simd = crate::simd::detect_capabilities();
    let res_ver = state.catalog.read().version_info.clone();
    Json(json!({
        "core_loaded": true,
        "core_version": state.core.core_version,
        "resource_loaded": *state.core.resource_loaded.read(),
        "resource_version": res_ver,
        "connected": state.core.connected(),
        "running": state.core.running() || rt.running,
        "runtime": rt,
        "active_profile_id": profile.id,
        "active_profile_name": profile.name,
        "preset": profile.connection.preset,
        "address": profile.connection.address,
        "client_type": profile.run.client_type,
        "simd": simd,
        "last_error": *state.core.last_error.read(),
    }))
}

async fn get_ui_schema(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    let schema = state.catalog.read().build_full_ui_schema();
    Json(schema)
}

async fn get_simd_info() -> impl IntoResponse {
    Json(run_simd_benchmark())
}

async fn run_selfcheck(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    match state.core.self_test_all_tasks() {
        Ok(report) => {
            let status = if report.all_passed {
                StatusCode::OK
            } else {
                StatusCode::INTERNAL_SERVER_ERROR
            };
            (status, Json(serde_json::to_value(report).unwrap())).into_response()
        }
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "ok": false, "error": e.to_string() })),
        )
            .into_response(),
    }
}

async fn list_profiles(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    let pm = state.profiles.read();
    let mut list: Vec<Value> = pm
        .profiles
        .values()
        .map(|p| {
            json!({
                "id": p.id,
                "name": p.name,
                "active": p.id == pm.active_id,
                "client_type": p.run.client_type,
                "address": p.connection.address,
            })
        })
        .collect();
    list.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
    Json(json!({ "active_id": pm.active_id, "profiles": list }))
}

#[derive(Deserialize)]
struct CreateProfileReq {
    name: String,
    clone_from: Option<String>,
}

async fn create_profile(
    State(state): State<Arc<AppState>>,
    Json(req): Json<CreateProfileReq>,
) -> impl IntoResponse {
    let mut pm = state.profiles.write();
    let mut prof = req
        .clone_from
        .as_deref()
        .and_then(|id| pm.profiles.get(id).cloned())
        .unwrap_or_else(|| pm.active());
    prof.id = format!("profile_{}", chrono::Local::now().timestamp_millis());
    prof.name = if req.name.trim().is_empty() {
        "新配置".to_string()
    } else {
        req.name.trim().to_string()
    };
    match pm.save_profile(prof.clone()) {
        Ok(_) => Json(json!({ "ok": true, "profile": prof })).into_response(),
        Err(e) => (StatusCode::BAD_REQUEST, Json(json!({ "error": e.to_string() }))).into_response(),
    }
}

async fn get_active_profile(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    Json(state.profiles.read().active())
}

async fn update_active_profile(
    State(state): State<Arc<AppState>>,
    Json(mut profile): Json<MaaProfile>,
) -> impl IntoResponse {
    let active_id = state.profiles.read().active_id.clone();
    profile.id = active_id;
    match state.profiles.write().save_profile(profile.clone()) {
        Ok(saved) => {
            state.emit_ui_event("profile_updated", serde_json::to_value(&saved).unwrap());
            Json(json!({ "ok": true, "profile": saved })).into_response()
        }
        Err(e) => (StatusCode::BAD_REQUEST, Json(json!({ "error": e.to_string() }))).into_response(),
    }
}

async fn activate_profile(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    match state.profiles.write().switch_active(&state.data_dir, &id) {
        Ok(prof) => {
            state.emit_ui_event("profile_updated", serde_json::to_value(&prof).unwrap());
            Json(json!({ "ok": true, "profile": prof })).into_response()
        }
        Err(e) => (StatusCode::NOT_FOUND, Json(json!({ "error": e.to_string() }))).into_response(),
    }
}

async fn delete_profile(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    match state.profiles.write().delete_profile(&id) {
        Ok(_) => Json(json!({ "ok": true })).into_response(),
        Err(e) => (StatusCode::BAD_REQUEST, Json(json!({ "error": e.to_string() }))).into_response(),
    }
}

#[derive(Deserialize, Default)]
struct StartTaskReq {
    single_task_type: Option<String>,
}

async fn api_start_tasks(
    State(state): State<Arc<AppState>>,
    body: Option<Json<StartTaskReq>>,
) -> impl IntoResponse {
    let single = body.and_then(|b| b.0.single_task_type);
    let st = state.clone();
    match start_link_start(st, single).await {
        Ok(_) => Json(json!({ "ok": true })).into_response(),
        Err(e) => (StatusCode::BAD_REQUEST, Json(json!({ "ok": false, "error": e.to_string() }))).into_response(),
    }
}

async fn api_stop_tasks(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    let ok = stop_tasks(&state);
    Json(json!({ "ok": ok }))
}

async fn api_reorder_tasks(
    State(state): State<Arc<AppState>>,
    Json(tasks): Json<Vec<TaskNode>>,
) -> impl IntoResponse {
    let mut prof = state.profiles.read().active();
    prof.tasks = tasks;
    match state.profiles.write().save_profile(prof) {
        Ok(p) => Json(json!({ "ok": true, "tasks": p.tasks })).into_response(),
        Err(e) => (StatusCode::BAD_REQUEST, Json(json!({ "error": e.to_string() }))).into_response(),
    }
}

async fn get_logs(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    Json(state.logs.read().clone())
}

async fn clear_logs(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    state.logs.write().clear();
    Json(json!({ "ok": true }))
}

#[derive(Deserialize)]
struct DailyReportQuery {
    range: Option<String>,
    group: Option<String>,
    date: Option<String>,
}

async fn get_daily_report(
    State(state): State<Arc<AppState>>,
    Query(q): Query<DailyReportQuery>,
) -> impl IntoResponse {
    let range = q.range.as_deref().unwrap_or("day");
    let group = q.group.as_deref().unwrap_or("stage");
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    let date = q.date.as_deref().unwrap_or(&today);
    match state.db.query_report(range, group, date) {
        Ok(resp) => Json(resp).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))).into_response(),
    }
}

async fn post_battle_record(
    State(state): State<Arc<AppState>>,
    Json(rec): Json<crate::stats_db::BattleRecordInput>,
) -> impl IntoResponse {
    match state.db.record_battle(&rec) {
        Ok(id) => Json(json!({ "ok": true, "id": id })).into_response(),
        Err(e) => (StatusCode::BAD_REQUEST, Json(json!({ "error": e.to_string() }))).into_response(),
    }
}

#[derive(Deserialize)]
struct PruneReq {
    retention_days: i32,
}

async fn prune_daily_report(
    State(state): State<Arc<AppState>>,
    Json(req): Json<PruneReq>,
) -> impl IntoResponse {
    let mut prof = state.profiles.read().active();
    prof.daily_report_retention_days = req.retention_days;
    let _ = state.profiles.write().save_profile(prof);
    match state.db.prune_old_records(req.retention_days) {
        Ok(deleted) => Json(json!({ "ok": true, "deleted": deleted })).into_response(),
        Err(e) => (StatusCode::BAD_REQUEST, Json(json!({ "error": e.to_string() }))).into_response(),
    }
}

#[derive(Deserialize)]
struct ResolveCopilotReq {
    source: String,
}

async fn api_resolve_copilot(
    State(state): State<Arc<AppState>>,
    Json(req): Json<ResolveCopilotReq>,
) -> impl IntoResponse {
    match resolve_copilot(&state, &req.source).await {
        Ok(res) => Json(json!({ "ok": true, "data": res })).into_response(),
        Err(e) => (StatusCode::BAD_REQUEST, Json(json!({ "ok": false, "error": e.to_string() }))).into_response(),
    }
}

async fn api_start_copilot(
    State(state): State<Arc<AppState>>,
    Json(req): Json<CopilotRunRequest>,
) -> impl IntoResponse {
    match start_copilot(&state, req).await {
        Ok(tid) => Json(json!({ "ok": true, "task_id": tid })).into_response(),
        Err(e) => (StatusCode::BAD_REQUEST, Json(json!({ "ok": false, "error": e.to_string() }))).into_response(),
    }
}

#[derive(Deserialize)]
struct QueryCopilotParams {
    q: Option<String>,
}

async fn api_query_copilot(
    State(state): State<Arc<AppState>>,
    Query(params): Query<QueryCopilotParams>,
) -> impl IntoResponse {
    let kw = params.q.unwrap_or_default();
    match query_prts_copilots(&state, &kw).await {
        Ok(res) => Json(res).into_response(),
        Err(e) => (StatusCode::BAD_GATEWAY, Json(json!({ "error": e.to_string() }))).into_response(),
    }
}

async fn api_upload_copilot(
    State(state): State<Arc<AppState>>,
    mut multipart: Multipart,
) -> impl IntoResponse {
    let dir = state.data_dir.join("copilots");
    let _ = std::fs::create_dir_all(&dir);
    while let Ok(Some(field)) = multipart.next_field().await {
        let filename = field
            .file_name()
            .unwrap_or("uploaded_copilot.json")
            .replace(['/', '\\'], "_");
        if let Ok(bytes) = field.bytes().await {
            let target = dir.join(&filename);
            if std::fs::write(&target, &bytes).is_ok() {
                if let Ok(res) = resolve_copilot(&state, &target.to_string_lossy()).await {
                    return Json(json!({ "ok": true, "data": res })).into_response();
                }
            }
        }
    }
    (StatusCode::BAD_REQUEST, Json(json!({ "ok": false, "error": "无效作业文件" }))).into_response()
}

#[derive(Deserialize)]
struct RecruitCalcReq {
    tags: Vec<String>,
}

async fn api_calc_recruit(
    State(state): State<Arc<AppState>>,
    Json(req): Json<RecruitCalcReq>,
) -> impl IntoResponse {
    let combos = state.catalog.read().calculate_recruit(&req.tags);
    Json(json!({ "tags": req.tags, "results": combos }))
}

async fn api_run_toolbox_task(
    State(state): State<Arc<AppState>>,
    Json(req): Json<MiniTaskRequest>,
) -> impl IntoResponse {
    match run_toolbox_task(&state, req).await {
        Ok(tid) => Json(json!({ "ok": true, "task_id": tid })).into_response(),
        Err(e) => (StatusCode::BAD_REQUEST, Json(json!({ "ok": false, "error": e.to_string() }))).into_response(),
    }
}

async fn api_get_depot(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    let profile = state.profiles.read().active();
    let snap = state.db.load_depot_snapshot(&profile.id);
    let catalog = state.catalog.read();
    if let Some((synced_at, val)) = snap {
        let mut items = Vec::new();
        if let Some(map) = val.as_object() {
            for (id, q) in map {
                let count = q.as_i64().unwrap_or(0);
                let meta = catalog.item_by_id.get(id);
                items.push(json!({
                    "id": id,
                    "name": meta.map(|m| m.name.as_str()).unwrap_or(id),
                    "count": count,
                    "sort_id": meta.map(|m| m.sort_id).unwrap_or(99999),
                }));
            }
            items.sort_by_key(|x| x["sort_id"].as_i64().unwrap_or(99999));
        }
        Json(json!({ "synced_at": synced_at, "items": items }))
    } else {
        Json(json!({ "synced_at": null, "items": [] }))
    }
}

#[derive(Deserialize)]
struct ExportDepotQuery {
    format: Option<String>,
}

async fn api_export_depot(
    State(state): State<Arc<AppState>>,
    Query(q): Query<ExportDepotQuery>,
) -> Response {
    let fmt = q.format.as_deref().unwrap_or("penguin");
    match export_depot(&state, fmt) {
        Ok((filename, body)) => (
            StatusCode::OK,
            [
                (header::CONTENT_TYPE, "application/json; charset=utf-8".to_string()),
                (header::CONTENT_DISPOSITION, format!("attachment; filename=\"{filename}\"")),
            ],
            body,
        )
            .into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))).into_response(),
    }
}

async fn api_get_operbox(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    let profile = state.profiles.read().active();
    match state.db.load_operbox_snapshot(&profile.id) {
        Some((synced_at, data)) => Json(json!({ "synced_at": synced_at, "data": data })),
        None => Json(json!({ "synced_at": null, "data": null })),
    }
}

async fn api_monitor_frame(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    Json(capture_monitor_frame(&state))
}

#[derive(Deserialize)]
struct ClickReq {
    x: i32,
    y: i32,
}

async fn api_monitor_click(
    State(state): State<Arc<AppState>>,
    Json(req): Json<ClickReq>,
) -> impl IntoResponse {
    let id = state.core.async_click(req.x, req.y, false);
    Json(json!({ "ok": id > 0, "call_id": id }))
}

async fn api_monitor_back(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    let ok = state.core.back_to_home();
    Json(json!({ "ok": ok }))
}

async fn api_scan_adb(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    let adb_path = state.profiles.read().active().connection.adb_path;
    let devices = adb_compat::scan_adb_devices(&adb_path).await;
    Json(json!({ "devices": devices }))
}

async fn api_connect_adb(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    let prof = state.profiles.read().active();
    match adb_compat::connect_device(&state.core, &prof.connection, &prof.run.client_type).await {
        Ok((ok, msg)) => Json(json!({ "ok": ok, "message": msg })).into_response(),
        Err(e) => (StatusCode::BAD_REQUEST, Json(json!({ "ok": false, "error": e.to_string() }))).into_response(),
    }
}

async fn api_screencap_test(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    let res = tokio::task::spawn_blocking(move || adb_compat::run_screencap_benchmark(&state.core))
        .await
        .unwrap_or_else(|e| adb_compat::ScreencapBenchmark {
            connected: false,
            attempts: 0,
            min_ms: 0,
            avg_ms: 0,
            max_ms: 0,
            preview_png_base64: None,
            message: e.to_string(),
        });
    Json(res)
}

async fn api_check_update(
    State(state): State<Arc<AppState>>,
    Query(q): Query<CheckUpdateQuery>,
) -> impl IntoResponse {
    match check_updates(&state, Some(q)).await {
        Ok(res) => Json(json!({ "ok": true, "data": res })).into_response(),
        Err(e) => (StatusCode::BAD_GATEWAY, Json(json!({ "ok": false, "error": e.to_string() }))).into_response(),
    }
}

async fn api_update_resources(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    match hot_update_resources(&state).await {
        Ok(res) => Json(json!({ "ok": true, "data": res })).into_response(),
        Err(e) => (StatusCode::BAD_GATEWAY, Json(json!({ "ok": false, "error": e.to_string() }))).into_response(),
    }
}

async fn api_test_notifications(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    let notif = state.profiles.read().active().notification;
    let res = send_notifications(&state.http_client, &notif, "测试通知", "来自 MAA-Web 控制台的测试消息").await;
    Json(json!({ "results": res }))
}

async fn api_list_achievements(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    Json(state.db.list_achievements())
}

#[derive(Deserialize)]
struct UnlockAchReq {
    id: String,
    progress: Option<i32>,
}

async fn api_unlock_achievement(
    State(state): State<Arc<AppState>>,
    Json(req): Json<UnlockAchReq>,
) -> impl IntoResponse {
    let newly = state.db.unlock_achievement(&req.id, req.progress.unwrap_or(1)).unwrap_or(false);
    Json(json!({ "ok": true, "newly_unlocked": newly }))
}

async fn api_enqueue_remote(
    State(state): State<Arc<AppState>>,
    Json(task): Json<RemoteQueuedTask>,
) -> impl IntoResponse {
    enqueue_remote_task(&state, task);
    Json(json!({ "ok": true }))
}

async fn api_get_remote_reports(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    Json(state.remote_reports.read().clone())
}

// Official MAA Remote Control Protocol server endpoints (for controller mode & tests)
async fn maa_remote_get_task(
    State(state): State<Arc<AppState>>,
    Json(_body): Json<Value>,
) -> impl IntoResponse {
    let tasks = {
        let mut q = state.remote_task_queue.write();
        let out = q.clone();
        q.clear();
        out
    };
    Json(json!({ "tasks": tasks }))
}

async fn maa_remote_report_status(
    State(state): State<Arc<AppState>>,
    Json(body): Json<Value>,
) -> impl IntoResponse {
    let mut reports = state.remote_reports.write();
    reports.push(body);
    if reports.len() > 200 {
        let drain = reports.len() - 200;
        reports.drain(0..drain);
    }
    Json(json!({ "ok": true }))
}

async fn ws_handler(
    ws: WebSocketUpgrade,
    State(state): State<Arc<AppState>>,
) -> impl IntoResponse {
    ws.on_upgrade(|socket| handle_ws(socket, state))
}

async fn handle_ws(mut socket: WebSocket, state: Arc<AppState>) {
    let mut rx = state.ui_tx.subscribe();
    let init_logs = state.logs.read().clone();
    let _ = socket
        .send(Message::Text(
            json!({ "type": "init", "logs": init_logs }).to_string(),
        ))
        .await;

    loop {
        tokio::select! {
            msg = rx.recv() => {
                match msg {
                    Ok(ev) => {
                        if socket.send(Message::Text(ev.to_string())).await.is_err() {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
            incoming = socket.next() => {
                match incoming {
                    Some(Ok(Message::Close(_))) | None => break,
                    _ => {}
                }
            }
        }
    }
}

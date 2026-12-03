use crate::adb_compat;
use crate::ffi::{msg_id, CoreEvent};
use crate::models::{
    AwardConfig, FightConfig, InfrastConfig, MaaProfile, MallConfig, RecruitConfig, RoguelikeConfig,
    TaskNode, UserDataUpdateConfig, WakeUpConfig,
};
use crate::orchestrator::scheduler_remote_notify::send_notifications;
use crate::orchestrator::AppState;
use crate::stats_db::{BattleRecordInput, DropItemEntry};
use anyhow::Result;
use chrono::{Duration, FixedOffset, Local, Utc};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::Arc;

/// Compile a single UI TaskNode into one or more MaaCore `(task_type, params_json)` calls,
/// implementing all MAA UI-exclusive logic (Fight stage fallbacks, inventory gap targets,
/// Infrast custom schedules, UserDataUpdate intervals, etc.).
pub fn compile_task_node(
    node: &TaskNode,
    profile: &MaaProfile,
    state: &AppState,
) -> Vec<(String, String, Value)> {
    if !node.enabled {
        return Vec::new();
    }
    let client_type = &profile.run.client_type;
    let server = client_to_server(client_type);

    match node.task_type.as_str() {
        "WakeUp" => {
            let cfg: WakeUpConfig = serde_json::from_value(node.config.clone()).unwrap_or_default();
            let ct = if cfg.client_type.is_empty() {
                client_type.clone()
            } else {
                cfg.client_type
            };
            let params = json!({
                "enable": true,
                "client_type": ct,
                "start_game_enabled": cfg.start_game_enabled,
                "account_name": if cfg.multi_account { cfg.account_name } else { String::new() }
            });
            vec![("StartUp".into(), node.name.clone(), params)]
        }
        "Fight" => compile_fight_node(node, profile, state, &server),
        "Infrast" => {
            let cfg: InfrastConfig = serde_json::from_value(node.config.clone()).unwrap_or_default();
            let mut filename = cfg.custom_filename.clone();
            if cfg.mode == 10000 && !cfg.custom_schedule_json.trim().is_empty() {
                let custom_dir = state.data_dir.join("schedules");
                let _ = std::fs::create_dir_all(&custom_dir);
                let p = custom_dir.join(format!("{}_infrast.json", profile.id));
                if std::fs::write(&p, &cfg.custom_schedule_json).is_ok() {
                    filename = p.to_string_lossy().into_owned();
                    let _ = state.db.unlock_achievement("PrivateDormManager", 1);
                }
            }
            let params = json!({
                "enable": true,
                "mode": cfg.mode,
                "facility": cfg.facility,
                "drones": cfg.drones,
                "threshold": cfg.threshold,
                "replenish": cfg.replenish,
                "dorm_notstationed_enabled": cfg.dorm_notstationed_enabled,
                "dorm_trust_enabled": cfg.dorm_trust_enabled,
                "continue_training": cfg.continue_training,
                "reception_message_board": cfg.reception_message_board,
                "reception_clue_exchange": cfg.reception_clue_exchange,
                "reception_send_clue": cfg.reception_send_clue,
                "fiammetta_recovery_enabled": cfg.fiammetta_recovery_enabled,
                "fiammetta_targets": cfg.fiammetta_targets,
                "use_pinus_sylvestris": cfg.use_pinus_sylvestris,
                "use_perception_information": cfg.use_perception_information,
                "use_worldly_plight": cfg.use_worldly_plight,
                "use_abyssal_hunter": cfg.use_abyssal_hunter,
                "filename": filename,
                "plan_index": cfg.plan_index,
            });
            vec![("Infrast".into(), node.name.clone(), params)]
        }
        "Mall" => {
            let cfg: MallConfig = serde_json::from_value(node.config.clone()).unwrap_or_default();
            let today_key = cn_game_day();
            let last_visit = state.db.get_meta("mall_last_visit_day").unwrap_or_default();
            let visit_friends = if cfg.visit_once_daily && last_visit == today_key {
                false
            } else {
                cfg.visit_friends
            };
            let params = json!({
                "enable": true,
                "visit_friends": visit_friends,
                "shopping": cfg.shopping,
                "buy_first": cfg.buy_first,
                "blacklist": cfg.blacklist,
                "force_shopping_if_credit_full": cfg.force_shopping_if_credit_full,
                "only_buy_discount": cfg.only_buy_discount,
                "reserve_max_credit": cfg.reserve_max_credit,
                "credit_fight": cfg.credit_fight,
                "formation_index": cfg.formation_index,
            });
            vec![("Mall".into(), node.name.clone(), params)]
        }
        "Award" => {
            let cfg: AwardConfig = serde_json::from_value(node.config.clone()).unwrap_or_default();
            let params = json!({
                "enable": true,
                "award": cfg.award,
                "mail": cfg.mail,
                "recruit": cfg.recruit,
                "orundum": cfg.orundum,
                "mining": cfg.mining,
                "specialaccess": cfg.specialaccess,
                "signinevent": cfg.signinevent,
            });
            vec![("Award".into(), node.name.clone(), params)]
        }
        "Recruit" => {
            let cfg: RecruitConfig = serde_json::from_value(node.config.clone()).unwrap_or_default();
            let params = json!({
                "enable": true,
                "refresh": cfg.refresh,
                "select": cfg.select_levels,
                "confirm": cfg.confirm_levels,
                "level3_recruitment_permit_reserve": cfg.level3_recruitment_permit_reserve,
                "first_tags": cfg.first_tags,
                "extra_tags_mode": cfg.extra_tags_mode,
                "times": cfg.times,
                "set_time": cfg.set_time,
                "expedite": cfg.expedite,
                "preserve_tags": cfg.preserve_tags,
                "recruitment_time": {
                    "3": cfg.time_3,
                    "4": cfg.time_4,
                    "5": cfg.time_5,
                    "6": cfg.time_6,
                },
                "report_to_penguin": profile.third_party.report_to_penguin,
                "penguin_id": profile.third_party.penguin_id,
                "report_to_yituliu": profile.third_party.report_to_yituliu,
                "server": if cfg.server.is_empty() { server } else { cfg.server },
            });
            vec![("Recruit".into(), node.name.clone(), params)]
        }
        "Roguelike" => {
            let cfg: RoguelikeConfig = serde_json::from_value(node.config.clone()).unwrap_or_default();
            let params = json!({
                "enable": true,
                "theme": cfg.theme,
                "mode": cfg.mode,
                "squad": cfg.squad,
                "roles": cfg.roles,
                "core_char": cfg.core_char,
                "use_support": cfg.use_support,
                "use_nonfriend_support": cfg.use_nonfriend_support,
                "starts_count": cfg.starts_count,
                "difficulty": cfg.difficulty,
                "stop_at_final_boss": cfg.stop_at_final_boss,
                "stop_at_max_level": cfg.stop_at_max_level,
                "investment_enabled": cfg.investment_enabled,
                "investments_count": cfg.investments_count,
                "stop_when_investment_full": cfg.stop_when_investment_full,
                "investment_with_more_score": cfg.investment_with_more_score,
                "start_with_elite_two": cfg.start_with_elite_two,
                "only_start_with_elite_two": cfg.only_start_with_elite_two,
                "refresh_trader_with_dice": cfg.refresh_trader_with_dice,
                "first_floor_foldartal": cfg.first_floor_foldartal,
                "use_foldartal": cfg.use_foldartal,
                "check_collapsal_paradigms": cfg.check_collapsal_paradigms,
                "expected_collapsal_paradigms": cfg.expected_collapsal_paradigms,
                "monthly_squad_auto_iterate": cfg.monthly_squad_auto_iterate,
                "deep_exploration_auto_iterate": cfg.deep_exploration_auto_iterate,
                "collectible_mode_shopping": cfg.collectible_mode_shopping,
                "start_with_seed": cfg.start_with_seed,
                "find_playTime_target": cfg.find_playtime_target,
            });
            vec![("Roguelike".into(), node.name.clone(), params)]
        }
        "UserDataUpdate" => {
            let cfg: UserDataUpdateConfig = serde_json::from_value(node.config.clone()).unwrap_or_default();
            let mut out = Vec::new();
            let today = cn_game_day();
            if cfg.update_oper_box && is_update_due(&state, "operbox", &profile.id, &cfg.trigger_interval, &today) {
                out.push(("OperBox".into(), "更新数据 · 干员识别".into(), json!({ "enable": true })));
            }
            if cfg.update_depot && is_update_due(&state, "depot", &profile.id, &cfg.trigger_interval, &today) {
                out.push(("Depot".into(), "更新数据 · 仓库识别".into(), json!({ "enable": true })));
            }
            out
        }
        "DepotMaintain" => {
            // Reuses Fight with inventory gap target mode
            compile_fight_node(node, profile, state, &server)
        }
        "SwitchTheme" => {
            let themes = node
                .config
                .get("themes")
                .and_then(|v| v.as_array())
                .cloned()
                .unwrap_or_else(|| vec![json!("夜间")]);
            vec![("SwitchTheme".into(), node.name.clone(), json!({ "enable": true, "themes": themes }))]
        }
        "OperProgress" => {
            let plans = node.config.get("plans").cloned().unwrap_or_else(|| json!([]));
            vec![("Custom".into(), node.name.clone(), json!({ "enable": true, "task_names": ["OperProgress@Begin"], "params": { "plans": plans } }))]
        }
        "Custom" => {
            let task_names = node
                .config
                .get("task_names")
                .cloned()
                .unwrap_or_else(|| json!(["StartUp"]));
            let extra = node.config.get("params").cloned();
            let mut params = json!({ "enable": true, "task_names": task_names });
            if let Some(p) = extra {
                params["params"] = p;
            }
            vec![("Custom".into(), node.name.clone(), params)]
        }
        _ => Vec::new(),
    }
}

fn compile_fight_node(
    node: &TaskNode,
    profile: &MaaProfile,
    state: &AppState,
    server: &str,
) -> Vec<(String, String, Value)> {
    let cfg: FightConfig = serde_json::from_value(node.config.clone()).unwrap_or_default();

    let stage_candidates: Vec<String> = if cfg.use_custom_annihilation {
        vec![cfg.annihilation_stage.clone()]
    } else if cfg.use_alternate_stage && !cfg.alternate_stages.is_empty() {
        let mut all = vec![cfg.stage1.clone()];
        all.extend(cfg.alternate_stages.clone());
        all
    } else {
        vec![cfg.stage1.clone()]
    };

    // Resolve target drops (including inventory gap calculation like FightDropsRefresher.kt)
    let mut drops = serde_json::Map::new();
    if cfg.is_specified_drops && !cfg.drops_item_id.is_empty() && cfg.drops_quantity > 0 {
        let needed = if cfg.is_inventory_target {
            let current = state
                .db
                .load_depot_snapshot(&profile.id)
                .and_then(|(_, v)| v.get(&cfg.drops_item_id).and_then(|q| q.as_i64()))
                .unwrap_or(0) as i32;
            (cfg.drops_quantity - current).max(0)
        } else {
            cfg.drops_quantity
        };
        if cfg.is_inventory_target && needed == 0 {
            state.push_log(
                "info",
                format!(
                    "[{}] 库存已达标 ({} >= {})，跳过该理智作战",
                    node.name, cfg.drops_item_id, cfg.drops_quantity
                ),
            );
            return Vec::new();
        }
        drops.insert(cfg.drops_item_id.clone(), json!(needed));
    }

    let medicine = if cfg.use_stone {
        999
    } else if cfg.use_medicine {
        cfg.medicine_number.max(0)
    } else {
        0
    };
    let medicine_expire_days = if cfg.use_expiring_medicine {
        cfg.medicine_expire_days.clamp(1, 30)
    } else {
        0
    };
    let stone = if cfg.use_stone { cfg.stone_number.max(0) } else { 0 };
    let times = if cfg.has_times_limited {
        cfg.max_times.max(1)
    } else {
        i32::MAX
    };

    // Filter out closed weekly stages when alternate stages are configured
    let open_stages = &state.catalog.read().today_tips().open_resource_stages;
    let mut selected_stage = stage_candidates.first().cloned().unwrap_or_default();
    if cfg.use_alternate_stage {
        for cand in &stage_candidates {
            if cand.is_empty() || is_stage_likely_open(cand, open_stages) {
                selected_stage = cand.clone();
                break;
            }
        }
    }

    if times >= 100 && cfg.has_times_limited {
        let _ = state.db.unlock_achievement("OverLimitAgent", times);
    }

    let params = json!({
        "enable": true,
        "stage": selected_stage,
        "medicine": medicine,
        "medicine_expire_days": medicine_expire_days,
        "stone": stone,
        "times": times,
        "series": cfg.series,
        "drops": Value::Object(drops),
        "report_to_penguin": profile.third_party.report_to_penguin,
        "penguin_id": profile.third_party.penguin_id,
        "report_to_yituliu": profile.third_party.report_to_yituliu,
        "server": server,
        "client_type": profile.run.client_type,
        "DrGrandet": cfg.is_dr_grandet,
    });
    vec![("Fight".into(), format!("{} ({})", node.name, if selected_stage.is_empty() { "当前/上次" } else { &selected_stage }), params)]
}

fn is_stage_likely_open(code: &str, open_today: &[String]) -> bool {
    let up = code.to_uppercase();
    for prefix in ["CE-", "LS-", "AP-", "CA-", "SK-", "PR-"] {
        if up.starts_with(prefix) {
            return open_today.iter().any(|s| s.starts_with(prefix));
        }
    }
    true
}

fn is_update_due(state: &AppState, kind: &str, profile_id: &str, interval: &str, today: &str) -> bool {
    if interval == "EVERY_TIME" {
        return true;
    }
    let key = format!("userdata_last_{kind}_{profile_id}");
    let last = state.db.get_meta(&key).unwrap_or_default();
    if last.is_empty() {
        return true;
    }
    match interval {
        "DAILY" => last != today,
        "THREE_DAYS" => days_diff(&last, today) >= 3,
        "WEEKLY" => days_diff(&last, today) >= 7,
        _ => true,
    }
}

fn days_diff(a: &str, b: &str) -> i64 {
    let da = chrono::NaiveDate::parse_from_str(a, "%Y-%m-%d").ok();
    let db = chrono::NaiveDate::parse_from_str(b, "%Y-%m-%d").ok();
    match (da, db) {
        (Some(x), Some(y)) => (y - x).num_days(),
        _ => 999,
    }
}

pub fn cn_game_day() -> String {
    let offset = FixedOffset::east_opt(8 * 3600).unwrap();
    let now_cn = Utc::now().with_timezone(&offset) - Duration::hours(4);
    now_cn.format("%Y-%m-%d").to_string()
}

pub fn client_to_server(client_type: &str) -> String {
    match client_type {
        "YoStarEN" => "US",
        "YoStarJP" => "JP",
        "YoStarKR" => "KR",
        "txwy" => "CN",
        _ => "CN",
    }
    .to_string()
}

/// Start executing the active profile's task chain natively via libMaaCore.so.
pub async fn start_link_start(state: Arc<AppState>, single_task_type: Option<String>) -> Result<()> {
    if state.core.running() {
        anyhow::bail!("MaaCore 正在运行中");
    }
    let profile = state.profiles.read().active();
    state.stop_requested.store(false, Ordering::SeqCst);
    let _ = state.db.unlock_achievement("MissionStartCount", 1);

    // Ensure global client resources are overlaid if non-CN
    let _ = state.core.load_global_resource(&profile.run.client_type);

    // Auto-connect if needed
    if profile.connection.auto_connect && !state.core.connected() {
        state.push_log("info", format!("正在连接设备 {} ({})...", profile.connection.address, profile.connection.preset));
        let (ok, msg) = adb_compat::connect_device(&state.core, &profile.connection, &profile.run.client_type).await?;
        state.push_log(if ok { "success" } else { "warn" }, msg);
    } else {
        let _ = adb_compat::apply_instance_connection_options(&state.core, &profile.connection, &profile.run.client_type);
    }

    // Optional pre-run script
    if !profile.run.pre_run_script.trim().is_empty() {
        state.push_log("info", format!("执行开始前脚本: {}", profile.run.pre_run_script));
        let _ = tokio::process::Command::new("sh")
            .arg("-c")
            .arg(&profile.run.pre_run_script)
            .status()
            .await;
    }

    let mut compiled: Vec<(String, String, Value)> = Vec::new();
    for node in &profile.tasks {
        if let Some(ref only) = single_task_type {
            if !node.task_type.eq_ignore_ascii_case(only) {
                continue;
            }
            let mut forced = node.clone();
            forced.enabled = true;
            compiled.extend(compile_task_node(&forced, &profile, &state));
        } else if node.enabled {
            compiled.extend(compile_task_node(node, &profile, &state));
        }
    }

    if profile.run.after_completed_action == "close_game" {
        compiled.push((
            "CloseDown".into(),
            "完成后退出游戏".into(),
            json!({ "enable": true, "client_type": profile.run.client_type }),
        ));
    }

    if compiled.is_empty() {
        state.push_log("warn", "没有可执行的启用任务");
        return Ok(());
    }

    let mut id_to_label = HashMap::new();
    for (task_type, label, params) in &compiled {
        let tid = state.core.append_task(task_type, &params.to_string())?;
        if tid > 0 {
            id_to_label.insert(tid, label.clone());
            state.push_log("info", format!("已加入任务队列: {label} [id={tid}]"));
        } else {
            state.push_log("error", format!("添加任务失败: {label} ({task_type})"));
        }
    }

    {
        let mut st = state.running_status.write();
        st.running = true;
        st.active_task_name = compiled.first().map(|c| c.1.clone()).unwrap_or_default();
        st.completed_tasks.clear();
    }
    state.emit_ui_event("status_changed", json!({ "running": true }));

    if !state.core.start() {
        let mut st = state.running_status.write();
        st.running = false;
        state.emit_ui_event("status_changed", json!({ "running": false }));
        state.push_log("error", "AsstStart 启动失败，请检查设备连接状态");
    }

    Ok(())
}

pub fn stop_tasks(state: &AppState) -> bool {
    state.stop_requested.store(true, Ordering::SeqCst);
    let ok = state.core.stop();
    let mut st = state.running_status.write();
    st.running = false;
    state.emit_ui_event("status_changed", json!({ "running": false }));
    state.push_log("warn", "已请求停止当前任务");
    ok
}

/// Spawn background event consumer that bridges MaaCore C callbacks to WebSocket, SQLite, and notifications.
pub fn spawn_core_event_bridge(state: Arc<AppState>) {
    let mut rx = state.core.tx.subscribe();
    tokio::spawn(async move {
        while let Ok(ev) = rx.recv().await {
            handle_core_event(&state, ev).await;
        }
    });
}

async fn handle_core_event(state: &AppState, ev: CoreEvent) {
    let profile = state.profiles.read().active();
    match ev.msg_id {
        msg_id::INIT_FAILED => {
            let why = ev.details.get("why").and_then(|v| v.as_str()).unwrap_or("unknown");
            state.push_log("error", format!("MaaCore 初始化失败: {why}"));
        }
        msg_id::CONNECTION_INFO => {
            let what = ev.details.get("what").and_then(|v| v.as_str()).unwrap_or("");
            match what {
                "Connected" => state.push_log("success", "已连接模拟器/设备"),
                "ConnectFailed" => state.push_log("error", "设备连接失败"),
                "UuidGot" => {
                    let uuid = ev.details.get("uuid").and_then(|v| v.as_str()).unwrap_or("");
                    state.push_log("info", format!("设备 UUID: {uuid}"));
                }
                "Reconnecting" => state.push_log("warn", "连接断开，正在自动重连..."),
                "Reconnected" => state.push_log("success", "设备重连成功"),
                "Disconnect" => state.push_log("error", "设备连接已断开"),
                "FastestWayToScreencap" => {
                    let method = ev.details.pointer("/details/method").and_then(|v| v.as_str()).unwrap_or("");
                    let cost = ev.details.pointer("/details/cost").and_then(|v| v.as_i64()).unwrap_or(0);
                    state.push_log("info", format!("最优截图方式: {method} ({cost}ms)"));
                }
                _ => {}
            }
        }
        msg_id::TASK_CHAIN_START => {
            let tc = ev.details.get("taskchain").and_then(|v| v.as_str()).unwrap_or("");
            let tid = ev.details.get("taskid").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
            {
                let mut st = state.running_status.write();
                st.running = true;
                st.active_task_name = tc.to_string();
                st.active_task_id = tid;
            }
            state.push_log("info", format!("开始任务链: {tc}"));
        }
        msg_id::TASK_CHAIN_COMPLETED => {
            let tc = ev.details.get("taskchain").and_then(|v| v.as_str()).unwrap_or("");
            {
                let mut st = state.running_status.write();
                st.completed_tasks.push(tc.to_string());
            }
            if tc == "Mall" {
                let _ = state.db.set_meta("mall_last_visit_day", &cn_game_day());
            }
            state.push_log("success", format!("任务链完成: {tc}"));
        }
        msg_id::TASK_CHAIN_ERROR => {
            let tc = ev.details.get("taskchain").and_then(|v| v.as_str()).unwrap_or("");
            state.push_log("error", format!("任务链异常: {tc} {}", ev.details));
        }
        msg_id::ALL_TASKS_COMPLETED => {
            {
                let mut st = state.running_status.write();
                st.running = false;
                st.active_task_name.clear();
            }
            state.emit_ui_event("status_changed", json!({ "running": false }));
            state.push_log("success", "全部任务已完成！");
            if !profile.run.post_run_script.trim().is_empty() {
                let _ = tokio::process::Command::new("sh")
                    .arg("-c")
                    .arg(&profile.run.post_run_script)
                    .status()
                    .await;
            }
            if profile.notification.external_enabled {
                let logs_text = if profile.notification.include_log_details {
                    state
                        .logs
                        .read()
                        .iter()
                        .rev()
                        .take(15)
                        .map(|l| format!("[{}] {}", l.timestamp, l.message))
                        .collect::<Vec<_>>()
                        .into_iter()
                        .rev()
                        .collect::<Vec<_>>()
                        .join("\n")
                } else {
                    "所有预定 MAA 任务已执行完成。".to_string()
                };
                send_notifications(&state.http_client, &profile.notification, "MAA 任务完成", &logs_text).await;
            }
        }
        msg_id::SUB_TASK_EXTRA_INFO => {
            let what = ev.details.get("what").and_then(|v| v.as_str()).unwrap_or("");
            let details = ev.details.get("details").cloned().unwrap_or(Value::Null);
            match what {
                "StageDrops" => {
                    let stage_code = details.pointer("/stage/stageCode").and_then(|v| v.as_str()).unwrap_or("").to_string();
                    let stage_id = details.pointer("/stage/stageId").and_then(|v| v.as_str()).unwrap_or("").to_string();
                    let stars = details.pointer("/stars").and_then(|v| v.as_i64()).unwrap_or(3) as i32;
                    let ap_cost = state.catalog.read().stage_ap_cost(&stage_code).unwrap_or(18);
                    let mut drops = Vec::new();
                    if let Some(arr) = details.get("drops").and_then(|v| v.as_array()) {
                        for d in arr {
                            let item_id = d.get("itemId").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            let item_name = d.get("itemName").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            let qty = d.get("quantity").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                            if qty > 0 {
                                drops.push(DropItemEntry { item_id, item_name, quantity: qty });
                            }
                        }
                    }
                    let drop_summary: Vec<String> = drops.iter().map(|d| format!("{} x{}", d.item_name, d.quantity)).collect();
                    let _ = state.db.record_battle(&BattleRecordInput {
                        profile_id: profile.id.clone(),
                        stage_code: stage_code.clone(),
                        stage_id,
                        sanity_cost: ap_cost,
                        medicine_used: 0,
                        stone_used: 0,
                        stars,
                        drops,
                    });
                    state.push_log("success", format!("作战结算 [{stage_code}] 掉落: {}", drop_summary.join(", ")));
                    state.emit_ui_event("daily_report_updated", json!({}));
                }
                "RecruitResult" => {
                    let level = details.get("level").and_then(|v| v.as_i64()).unwrap_or(3);
                    let tags = details.get("tags").cloned().unwrap_or(json!([]));
                    let lvl_type = if level >= 5 { "rare" } else { "info" };
                    state.push_log(lvl_type, format!("公招识别结果 (最高 {level}★): {tags}"));
                    state.emit_ui_event("recruit_result", details);
                }
                "DepotInfo" => {
                    if details.get("done").and_then(|v| v.as_bool()) == Some(true) {
                        if let Some(raw_str) = details.get("data").and_then(|v| v.as_str()) {
                            if let Ok(parsed) = serde_json::from_str::<Value>(raw_str) {
                                let _ = state.db.save_depot_snapshot(&profile.id, &parsed);
                                let _ = state.db.set_meta(&format!("userdata_last_depot_{}", profile.id), &cn_game_day());
                                state.emit_ui_event("depot_updated", parsed);
                                state.push_log("success", "仓库识别完成并已缓存");
                            }
                        }
                    }
                }
                "OperBoxInfo" => {
                    if details.get("done").and_then(|v| v.as_bool()) == Some(true) {
                        let _ = state.db.save_operbox_snapshot(&profile.id, &details);
                        let _ = state.db.set_meta(&format!("userdata_last_operbox_{}", profile.id), &cn_game_day());
                        state.emit_ui_event("operbox_updated", details);
                        state.push_log("success", "干员 Box 识别完成并已缓存");
                    }
                }
                _ => {}
            }
        }
        msg_id::REPORT_REQUEST => {
            let url = ev.details.get("url").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let body = ev.details.get("body").and_then(|v| v.as_str()).unwrap_or("").to_string();
            if !url.is_empty() {
                let client = state.http_client.clone();
                let headers_obj = ev.details.get("headers").and_then(|v| v.as_object()).cloned();
                tokio::spawn(async move {
                    let mut req = client.post(&url).header("Content-Type", "application/json").body(body);
                    if let Some(hdrs) = headers_obj {
                        for (k, v) in hdrs {
                            if let Some(vs) = v.as_str() {
                                req = req.header(k, vs);
                            }
                        }
                    }
                    let _ = req.send().await;
                });
            }
        }
        _ => {}
    }
    let _ = Local::now();
}

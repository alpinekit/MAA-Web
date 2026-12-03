use crate::adb_compat;
use crate::orchestrator::AppState;
use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct CopilotRunRequest {
    pub mode: String, // "regular" | "sss" | "paradox" | "other"
    pub source: String, // file path, maa://..., prts://..., prts://s..., or raw JSON
    pub multi_mode: bool,
    pub copilot_list: Vec<CopilotListEntry>,
    pub loop_times: i32,
    pub use_sanity_potion: bool,
    pub formation: bool,
    pub formation_index: i32,
    pub add_trust: bool,
    pub ignore_requirements: bool,
    pub support_unit_usage: i32,
    pub support_unit_name: String,
    pub raid_mode: bool,
}

impl Default for CopilotRunRequest {
    fn default() -> Self {
        Self {
            mode: "regular".to_string(),
            source: String::new(),
            multi_mode: false,
            copilot_list: Vec::new(),
            loop_times: 1,
            use_sanity_potion: false,
            formation: false,
            formation_index: 0,
            add_trust: false,
            ignore_requirements: false,
            support_unit_usage: 0,
            support_unit_name: String::new(),
            raid_mode: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CopilotListEntry {
    pub source: String,
    pub nav_name_override: Option<String>,
    pub is_raid: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct CopilotResolveResult {
    pub id: Option<i64>,
    pub is_set: bool,
    pub stage_name: String,
    pub title: String,
    pub doc_details: String,
    pub operators: Vec<Value>,
    pub copilot_ids: Vec<i64>,
    pub saved_path: String,
    pub raw_json: Value,
}

pub fn extract_copilot_id(input: &str) -> Option<(bool, i64)> {
    let trimmed = input.trim();
    if let Some(rest) = trimmed.strip_prefix("prts://s") {
        if let Ok(id) = rest.trim().parse::<i64>() {
            return Some((true, id));
        }
    }
    if let Some(rest) = trimmed.strip_prefix("prts://") {
        if let Ok(id) = rest.trim().parse::<i64>() {
            return Some((false, id));
        }
    }
    if let Some(rest) = trimmed.strip_prefix("maa://") {
        if let Ok(id) = rest.trim().parse::<i64>() {
            return Some((false, id));
        }
    }
    if let Ok(id) = trimmed.parse::<i64>() {
        return Some((false, id));
    }
    None
}

pub async fn resolve_copilot(state: &AppState, source: &str) -> Result<CopilotResolveResult> {
    let trimmed = source.trim();
    if trimmed.is_empty() {
        return Err(anyhow!("请输入作业文件路径、JSON 内容或 maa:// / prts:// 神秘代码"));
    }

    let cache_dir = state.data_dir.join("copilots");
    std::fs::create_dir_all(&cache_dir)?;

    if trimmed.starts_with('{') {
        let parsed: Value = serde_json::from_str(trimmed)?;
        let stage_name = parsed
            .get("stage_name")
            .and_then(|v| v.as_str())
            .unwrap_or("未知关卡")
            .to_string();
        let saved = cache_dir.join(format!("inline_{}.json", chrono::Local::now().timestamp()));
        std::fs::write(&saved, serde_json::to_string_pretty(&parsed)?)?;
        return Ok(build_resolve_output(None, false, &saved, parsed, stage_name, Vec::new()));
    }

    if let Some((is_set, id)) = extract_copilot_id(trimmed) {
        if is_set {
            let url = format!("https://prts.plus/api/copilot/set/get/{id}");
            let resp: Value = state.http_client.get(&url).send().await?.json().await?;
            let data = resp.get("data").ok_or_else(|| anyhow!("PRTS Plus 作业集未找到: s{id}"))?;
            let title = data.get("name").and_then(|v| v.as_str()).unwrap_or("作业集").to_string();
            let desc = data.get("description").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let ids: Vec<i64> = data
                .get("copilotIds")
                .and_then(|v| v.as_array())
                .map(|arr| arr.iter().filter_map(|x| x.as_i64()).collect())
                .unwrap_or_default();
            return Ok(CopilotResolveResult {
                id: Some(id),
                is_set: true,
                stage_name: format!("作业集 ({} 个作业)", ids.len()),
                title,
                doc_details: desc,
                operators: Vec::new(),
                copilot_ids: ids,
                saved_path: String::new(),
                raw_json: data.clone(),
            });
        } else {
            let url = format!("https://prts.plus/api/copilot/get/{id}");
            let resp: Value = state.http_client.get(&url).send().await?.json().await?;
            let content = resp
                .pointer("/data/content")
                .and_then(|v| v.as_str())
                .ok_or_else(|| anyhow!("PRTS Plus 作业 {id} 不存在或内容为空"))?;
            let parsed: Value = serde_json::from_str(content)?;
            let saved = cache_dir.join(format!("{id}.json"));
            std::fs::write(&saved, content)?;
            let stage_name = parsed
                .get("stage_name")
                .and_then(|v| v.as_str())
                .unwrap_or("未知关卡")
                .to_string();
            return Ok(build_resolve_output(Some(id), false, &saved, parsed, stage_name, Vec::new()));
        }
    }

    // Local file path
    let path = std::path::PathBuf::from(trimmed);
    let resolved_path = if path.is_absolute() {
        path
    } else {
        state.core.maa_root.read().join(trimmed)
    };
    let raw = std::fs::read_to_string(&resolved_path)
        .map_err(|e| anyhow!("无法读取作业文件 {}: {e}", resolved_path.display()))?;
    let parsed: Value = serde_json::from_str(&raw)?;
    let stage_name = parsed
        .get("stage_name")
        .and_then(|v| v.as_str())
        .unwrap_or("未知关卡")
        .to_string();
    Ok(build_resolve_output(None, false, &resolved_path, parsed, stage_name, Vec::new()))
}

fn build_resolve_output(
    id: Option<i64>,
    is_set: bool,
    saved_path: &std::path::Path,
    parsed: Value,
    stage_name: String,
    copilot_ids: Vec<i64>,
) -> CopilotResolveResult {
    let title = parsed
        .pointer("/doc/title")
        .and_then(|v| v.as_str())
        .unwrap_or(&stage_name)
        .to_string();
    let doc_details = parsed
        .pointer("/doc/details")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let operators = parsed
        .get("opers")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();

    CopilotResolveResult {
        id,
        is_set,
        stage_name,
        title,
        doc_details,
        operators,
        copilot_ids,
        saved_path: saved_path.to_string_lossy().into_owned(),
        raw_json: parsed,
    }
}

pub async fn start_copilot(state: &AppState, req: CopilotRunRequest) -> Result<i32> {
    if state.core.running() {
        anyhow::bail!("当前有任务正在执行中");
    }
    let profile = state.profiles.read().active();
    if profile.connection.auto_connect && !state.core.connected() {
        let _ = adb_compat::connect_device(&state.core, &profile.connection, &profile.run.client_type).await;
    }

    let (task_type, params) = match req.mode.as_str() {
        "sss" => {
            let resolved = resolve_copilot(state, &req.source).await?;
            (
                "SSSCopilot",
                json!({
                    "enable": true,
                    "filename": resolved.saved_path,
                    "loop_times": req.loop_times.max(1),
                }),
            )
        }
        "paradox" => {
            let resolved = resolve_copilot(state, &req.source).await?;
            (
                "ParadoxCopilot",
                json!({
                    "enable": true,
                    "filename": resolved.saved_path,
                }),
            )
        }
        _ => {
            if req.multi_mode && !req.copilot_list.is_empty() {
                let mut list_items = Vec::new();
                for item in &req.copilot_list {
                    let res = resolve_copilot(state, &item.source).await?;
                    list_items.push(json!({
                        "filename": res.saved_path,
                        "nav_name_override": item.nav_name_override,
                        "is_raid": item.is_raid,
                    }));
                }
                (
                    "Copilot",
                    json!({
                        "enable": true,
                        "copilot_list": list_items,
                        "use_sanity_potion": req.use_sanity_potion,
                        "formation": req.formation,
                        "formation_index": req.formation_index,
                        "add_trust": req.add_trust,
                        "ignore_requirements": req.ignore_requirements,
                        "support_unit_usage": req.support_unit_usage,
                        "support_unit_name": req.support_unit_name,
                    }),
                )
            } else {
                let resolved = resolve_copilot(state, &req.source).await?;
                if resolved.is_set && !resolved.copilot_ids.is_empty() {
                    let mut list_items = Vec::new();
                    for cid in resolved.copilot_ids {
                        let res = resolve_copilot(state, &format!("prts://{cid}")).await?;
                        list_items.push(json!({
                            "filename": res.saved_path,
                            "is_raid": req.raid_mode,
                        }));
                    }
                    (
                        "Copilot",
                        json!({
                            "enable": true,
                            "copilot_list": list_items,
                            "use_sanity_potion": req.use_sanity_potion,
                            "formation": req.formation,
                            "formation_index": req.formation_index,
                            "add_trust": req.add_trust,
                            "ignore_requirements": req.ignore_requirements,
                            "support_unit_usage": req.support_unit_usage,
                            "support_unit_name": req.support_unit_name,
                        }),
                    )
                } else {
                    (
                        "Copilot",
                        json!({
                            "enable": true,
                            "filename": resolved.saved_path,
                            "loop_times": req.loop_times.max(1),
                            "use_sanity_potion": req.use_sanity_potion,
                            "formation": req.formation,
                            "formation_index": req.formation_index,
                            "add_trust": req.add_trust,
                            "ignore_requirements": req.ignore_requirements,
                            "support_unit_usage": req.support_unit_usage,
                            "support_unit_name": req.support_unit_name,
                        }),
                    )
                }
            }
        }
    };

    let tid = state.core.append_task(task_type, &params.to_string())?;
    if tid <= 0 {
        anyhow::bail!("AsstAppendTask({task_type}) 失败");
    }
    state.core.start();
    state.push_log("info", format!("启动自动战斗 [{task_type}] id={tid}"));
    Ok(tid)
}

pub async fn query_prts_copilots(state: &AppState, stage_or_keyword: &str) -> Result<Value> {
    let url = "https://prts.plus/api/copilot/query";
    let resp: Value = state
        .http_client
        .get(url)
        .query(&[
            ("levelKeyword", stage_or_keyword),
            ("limit", "20"),
            ("page", "1"),
            ("orderBy", "hot"),
        ])
        .send()
        .await?
        .json()
        .await?;
    Ok(resp)
}

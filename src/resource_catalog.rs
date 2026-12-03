use crate::simd::parse_json_value_fast;
use chrono::{Datelike, Duration, FixedOffset, Utc, Weekday};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StageSummary {
    pub code: String,
    pub stage_id: String,
    pub ap_cost: i32,
    pub drop_item_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ItemSummary {
    pub id: String,
    pub name: String,
    pub classify_type: String,
    pub sort_id: i32,
    pub icon: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecruitOperatorEntry {
    pub id: String,
    pub name: String,
    pub rarity: i32,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecruitComboResult {
    pub tags: Vec<String>,
    pub min_rarity: i32,
    pub max_rarity: i32,
    pub operators: Vec<RecruitOperatorEntry>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TodayTips {
    pub activity_name: String,
    pub activity_remaining_text: String,
    pub gacha_pool: String,
    pub gacha_remaining_text: String,
    pub open_resource_stages: Vec<String>,
    pub recommended_lines: Vec<String>,
    pub resource_last_updated: String,
}

pub struct ResourceCatalog {
    pub version_info: Value,
    pub stages: Vec<StageSummary>,
    pub stage_by_code: HashMap<String, StageSummary>,
    pub items: Vec<ItemSummary>,
    pub item_by_id: HashMap<String, ItemSummary>,
    pub recruit_operators: Vec<RecruitOperatorEntry>,
    pub all_recruit_tags: Vec<String>,
    pub connection_presets: Vec<Value>,
    pub ui_manifest: Value,
}

impl ResourceCatalog {
    pub fn load(maa_root: &Path, schema_dir: &Path) -> Self {
        let res_dir = maa_root.join("resource");

        let version_info = read_json_fast(&res_dir.join("version.json")).unwrap_or(Value::Null);
        let config_json = read_json_fast(&res_dir.join("config.json")).unwrap_or(Value::Null);
        let ui_manifest = read_json_fast(&schema_dir.join("ui_manifest.json")).unwrap_or(Value::Null);

        let mut stages = Vec::new();
        let mut stage_by_code = HashMap::new();
        if let Some(Value::Array(arr)) = read_json_fast(&res_dir.join("stages.json")) {
            for entry in arr {
                let code = entry.get("code").and_then(|v| v.as_str()).unwrap_or("").to_string();
                let stage_id = entry
                    .get("stageId")
                    .and_then(|v| v.as_str())
                    .unwrap_or(&code)
                    .to_string();
                let ap_cost = entry.get("apCost").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                let drop_item_ids = entry
                    .get("dropInfos")
                    .and_then(|v| v.as_array())
                    .map(|drops| {
                        drops
                            .iter()
                            .filter_map(|d| d.get("itemId").and_then(|i| i.as_str()).map(String::from))
                            .collect()
                    })
                    .unwrap_or_default();
                if !code.is_empty() {
                    let s = StageSummary {
                        code: code.clone(),
                        stage_id,
                        ap_cost,
                        drop_item_ids,
                    };
                    stage_by_code.entry(code).or_insert_with(|| s.clone());
                    stages.push(s);
                }
            }
        }

        let mut items = Vec::new();
        let mut item_by_id = HashMap::new();
        if let Some(Value::Object(map)) = read_json_fast(&res_dir.join("item_index.json")) {
            for (id, val) in map {
                let name = val.get("name").and_then(|v| v.as_str()).unwrap_or(&id).to_string();
                let classify_type = val
                    .get("classifyType")
                    .and_then(|v| v.as_str())
                    .unwrap_or("NONE")
                    .to_string();
                let sort_id = val.get("sortId").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                let icon = val.get("icon").and_then(|v| v.as_str()).unwrap_or("").to_string();
                let item = ItemSummary {
                    id: id.clone(),
                    name,
                    classify_type,
                    sort_id,
                    icon,
                };
                item_by_id.insert(id, item.clone());
                items.push(item);
            }
            items.sort_by_key(|i| i.sort_id);
        }

        let mut recruit_operators = Vec::new();
        let mut tag_set = BTreeMap::<String, ()>::new();
        if let Some(val) = read_json_fast(&res_dir.join("recruitment.json")) {
            let ops = val
                .get("operators")
                .and_then(|v| v.as_array())
                .cloned()
                .unwrap_or_default();
            for op in ops {
                let id = op.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
                let name = op.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
                let rarity = op.get("rarity").and_then(|v| v.as_i64()).unwrap_or(3) as i32;
                let tags: Vec<String> = op
                    .get("tags")
                    .and_then(|v| v.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|t| t.as_str().map(String::from))
                            .collect()
                    })
                    .unwrap_or_default();
                for t in &tags {
                    tag_set.insert(t.clone(), ());
                }
                if !name.is_empty() {
                    recruit_operators.push(RecruitOperatorEntry {
                        id,
                        name,
                        rarity,
                        tags,
                    });
                }
            }
        }

        let connection_presets = config_json
            .get("connection")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();

        Self {
            version_info,
            stages,
            stage_by_code,
            items,
            item_by_id,
            recruit_operators,
            all_recruit_tags: tag_set.into_keys().collect(),
            connection_presets,
            ui_manifest,
        }
    }

    pub fn get_item_name(&self, id: &str) -> String {
        if id.is_empty() {
            return "Unknown".to_string();
        }
        self.item_by_id
            .get(id)
            .map(|i| i.name.clone())
            .unwrap_or_else(|| id.to_string())
    }

    pub fn stage_ap_cost(&self, code: &str) -> Option<i32> {
        let normalized = code.trim_end_matches("-NORMAL").trim_end_matches("-HARD");
        self.stage_by_code.get(normalized).map(|s| s.ap_cost)
    }

    /// Compute today's open stages & activity countdown in CN (UTC+8, Arknights reset at 04:00).
    pub fn today_tips(&self) -> TodayTips {
        let offset = FixedOffset::east_opt(8 * 3600).unwrap();
        let now_cn = Utc::now().with_timezone(&offset);
        let game_day = now_cn - Duration::hours(4);

        let open_resource_stages = match game_day.weekday() {
            Weekday::Mon => vec!["LS-6", "AP-5", "PR-A-2", "PR-B-2"],
            Weekday::Tue => vec!["CE-6", "CA-5", "PR-B-2", "PR-D-2"],
            Weekday::Wed => vec!["LS-6", "SK-5", "CA-5", "PR-C-2", "PR-D-2"],
            Weekday::Thu => vec!["CE-6", "AP-5", "PR-A-2", "PR-C-2"],
            Weekday::Fri => vec!["LS-6", "CA-5", "SK-5", "PR-A-2", "PR-B-2"],
            Weekday::Sat => vec!["CE-6", "LS-6", "AP-5", "SK-5", "PR-A-2", "PR-B-2", "PR-C-2", "PR-D-2"],
            Weekday::Sun => vec!["CE-6", "LS-6", "AP-5", "CA-5", "PR-A-2", "PR-B-2", "PR-C-2", "PR-D-2"],
        }
        .into_iter()
        .map(String::from)
        .collect::<Vec<_>>();

        let now_ts = Utc::now().timestamp();
        let act_name = self
            .version_info
            .pointer("/activity/name")
            .and_then(|v| v.as_str())
            .unwrap_or("当前活动")
            .to_string();
        let act_ts = self
            .version_info
            .pointer("/activity/time")
            .and_then(|v| v.as_i64())
            .unwrap_or(0);
        let activity_remaining_text = format_remaining(act_ts - now_ts);

        let gacha_pool = self
            .version_info
            .pointer("/gacha/pool")
            .and_then(|v| v.as_str())
            .unwrap_or("标准寻访")
            .to_string();
        let gacha_ts = self
            .version_info
            .pointer("/gacha/time")
            .and_then(|v| v.as_i64())
            .unwrap_or(0);
        let gacha_remaining_text = format_remaining(gacha_ts - now_ts);

        let resource_last_updated = self
            .version_info
            .get("last_updated")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();

        let mut recommended_lines = vec![
            format!("今日开放资源本: {}", open_resource_stages.join(" / ")),
            "SS/活动关: 建议优先刷取后三关高掉率材料".to_string(),
            "主线经典推荐: 1-7 (固源岩 1.25/理智) | R8-11 | 12-17 | 14-12".to_string(),
        ];
        if !activity_remaining_text.is_empty() {
            recommended_lines.insert(0, format!("活动「{act_name}」剩余: {activity_remaining_text}"));
        }

        TodayTips {
            activity_name: act_name,
            activity_remaining_text,
            gacha_pool,
            gacha_remaining_text,
            open_resource_stages,
            recommended_lines,
            resource_last_updated,
        }
    }

    /// Offline recruitment tag combination calculator matching MAA's exact star guarantee logic.
    pub fn calculate_recruit(&self, selected_tags: &[String]) -> Vec<RecruitComboResult> {
        let tags: Vec<String> = selected_tags
            .iter()
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty())
            .take(5)
            .collect();
        if tags.is_empty() {
            return Vec::new();
        }

        let n = tags.len();
        let mut results = Vec::new();

        for mask in 1usize..(1usize << n) {
            let count = mask.count_ones();
            if count > 3 {
                continue;
            }
            let subset: Vec<String> = (0..n)
                .filter(|&i| (mask & (1 << i)) != 0)
                .map(|i| tags[i].clone())
                .collect();
            let has_top_senior = subset.iter().any(|t| t == "高级资深干员");

            let mut matched: Vec<RecruitOperatorEntry> = self
                .recruit_operators
                .iter()
                .filter(|op| {
                    if op.rarity == 6 && !has_top_senior {
                        return false;
                    }
                    subset.iter().all(|req| op.tags.iter().any(|t| t == req))
                })
                .cloned()
                .collect();

            if matched.is_empty() {
                continue;
            }

            matched.sort_by(|a, b| b.rarity.cmp(&a.rarity).then_with(|| a.name.cmp(&b.name)));

            // 1-star and 2-star operators do not lower the guaranteed floor above 3★ except when only 1★/2★ exist.
            let non_1_2_min = matched
                .iter()
                .filter(|o| o.rarity >= 3)
                .map(|o| o.rarity)
                .min();
            let has_robot = matched.iter().any(|o| o.rarity == 1);
            let min_rarity = if has_robot && matched.iter().all(|o| o.rarity == 1) {
                1
            } else {
                non_1_2_min.unwrap_or_else(|| matched.iter().map(|o| o.rarity).min().unwrap_or(1))
            };
            let max_rarity = matched.iter().map(|o| o.rarity).max().unwrap_or(min_rarity);

            results.push(RecruitComboResult {
                tags: subset,
                min_rarity,
                max_rarity,
                operators: matched,
            });
        }

        results.sort_by(|a, b| {
            b.min_rarity
                .cmp(&a.min_rarity)
                .then_with(|| b.max_rarity.cmp(&a.max_rarity))
                .then_with(|| a.tags.len().cmp(&b.tags.len()))
        });
        results
    }

    pub fn build_full_ui_schema(&self) -> Value {
        let mut schema = self.ui_manifest.clone();
        if let Some(obj) = schema.as_object_mut() {
            obj.insert("today_tips".into(), serde_json::to_value(self.today_tips()).unwrap());
            obj.insert("resource_version".into(), self.version_info.clone());
            obj.insert(
                "recruit_tags".into(),
                serde_json::to_value(&self.all_recruit_tags).unwrap(),
            );
            let stage_codes: Vec<&str> = self.stages.iter().map(|s| s.code.as_str()).collect();
            obj.insert(
                "stages_summary".into(),
                serde_json::to_value(&stage_codes).unwrap(),
            );
            let materials: Vec<&ItemSummary> = self
                .items
                .iter()
                .filter(|i| i.classify_type == "MATERIAL" || i.id.starts_with("30") || i.id.starts_with("31"))
                .take(120)
                .collect();
            obj.insert("materials".into(), serde_json::to_value(materials).unwrap());
        }
        schema
    }
}

fn format_remaining(secs: i64) -> String {
    if secs <= 0 {
        return "已结束".to_string();
    }
    let days = secs / 86400;
    let hours = (secs % 86400) / 3600;
    if days > 0 {
        format!("{days} 天 {hours} 小时")
    } else {
        format!("{hours} 小时")
    }
}

fn read_json_fast(path: &Path) -> Option<Value> {
    let bytes = std::fs::read(path).ok()?;
    parse_json_value_fast(bytes).ok()
}

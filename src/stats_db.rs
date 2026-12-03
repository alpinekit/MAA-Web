use anyhow::Result;
use chrono::{Datelike, Duration, Local, NaiveDate};
use parking_lot::Mutex;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DropItemEntry {
    pub item_id: String,
    pub item_name: String,
    pub quantity: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BattleRecordInput {
    pub profile_id: String,
    pub stage_code: String,
    pub stage_id: String,
    pub sanity_cost: i32,
    pub medicine_used: i32,
    pub stone_used: i32,
    pub stars: i32,
    pub drops: Vec<DropItemEntry>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DailyReportChartBucket {
    pub label: String,
    pub sanity: i64,
    pub battles: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct DailyReportItemAgg {
    pub item_id: String,
    pub item_name: String,
    pub quantity: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct DailyReportStageAgg {
    pub stage_code: String,
    pub battles: i64,
    pub sanity: i64,
    pub drops_count: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct DailyReportResponse {
    pub range: String,
    pub group: String,
    pub date: String,
    pub total_battles: i64,
    pub total_sanity: i64,
    pub total_medicine: i64,
    pub total_stone: i64,
    pub total_special_drops: i64,
    pub chart_buckets: Vec<DailyReportChartBucket>,
    pub items: Vec<DailyReportItemAgg>,
    pub stages: Vec<DailyReportStageAgg>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AchievementItem {
    pub id: String,
    pub title: String,
    pub description: String,
    pub condition: String,
    pub category: String,
    pub unlocked: bool,
    pub unlocked_at: Option<String>,
    pub progress: i32,
    pub target: i32,
}

pub struct StatsDb {
    conn: Mutex<Connection>,
}

impl StatsDb {
    pub fn open(db_path: &Path) -> Result<Self> {
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(db_path)?;
        conn.execute_batch(
            r#"
            PRAGMA journal_mode = WAL;
            PRAGMA synchronous = NORMAL;
            CREATE TABLE IF NOT EXISTS battle_records (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                profile_id TEXT NOT NULL,
                stage_code TEXT NOT NULL,
                stage_id TEXT NOT NULL,
                sanity_cost INTEGER NOT NULL DEFAULT 0,
                medicine_used INTEGER NOT NULL DEFAULT 0,
                stone_used INTEGER NOT NULL DEFAULT 0,
                stars INTEGER NOT NULL DEFAULT 3,
                created_at TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_battle_created ON battle_records(created_at);

            CREATE TABLE IF NOT EXISTS item_drops (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                battle_id INTEGER NOT NULL,
                item_id TEXT NOT NULL,
                item_name TEXT NOT NULL,
                quantity INTEGER NOT NULL,
                created_at TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_drop_created ON item_drops(created_at);

            CREATE TABLE IF NOT EXISTS depot_snapshots (
                profile_id TEXT PRIMARY KEY,
                synced_at TEXT NOT NULL,
                data_json TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS operbox_snapshots (
                profile_id TEXT PRIMARY KEY,
                synced_at TEXT NOT NULL,
                data_json TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS achievements (
                id TEXT PRIMARY KEY,
                unlocked INTEGER NOT NULL DEFAULT 0,
                unlocked_at TEXT,
                progress INTEGER NOT NULL DEFAULT 0
            );

            CREATE TABLE IF NOT EXISTS meta_kv (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );
            "#,
        )?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    pub fn record_battle(&self, rec: &BattleRecordInput) -> Result<i64> {
        let now = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
        let mut conn = self.conn.lock();
        let tx = conn.transaction()?;
        tx.execute(
            "INSERT INTO battle_records (profile_id, stage_code, stage_id, sanity_cost, medicine_used, stone_used, stars, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                rec.profile_id,
                rec.stage_code,
                rec.stage_id,
                rec.sanity_cost,
                rec.medicine_used,
                rec.stone_used,
                rec.stars,
                now
            ],
        )?;
        let battle_id = tx.last_insert_rowid();
        for d in &rec.drops {
            tx.execute(
                "INSERT INTO item_drops (battle_id, item_id, item_name, quantity, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![battle_id, d.item_id, d.item_name, d.quantity, now],
            )?;
        }
        tx.commit()?;
        Ok(battle_id)
    }

    pub fn query_report(&self, range: &str, group: &str, date_str: &str) -> Result<DailyReportResponse> {
        let today = Local::now().date_naive();
        let anchor = NaiveDate::parse_from_str(date_str, "%Y-%m-%d").unwrap_or(today);

        let (start_dt, end_dt, bucket_labels, slice_mode) = match range {
            "week" => {
                let days_from_mon = anchor.weekday().num_days_from_monday() as i64;
                let mon = anchor - Duration::days(days_from_mon);
                let sun = mon + Duration::days(6);
                let labels: Vec<String> = (0..7)
                    .map(|i| (mon + Duration::days(i)).format("%m-%d").to_string())
                    .collect();
                (
                    format!("{} 00:00:00", mon.format("%Y-%m-%d")),
                    format!("{} 23:59:59", sun.format("%Y-%m-%d")),
                    labels,
                    "day_mmdd",
                )
            }
            "month" => {
                let first = NaiveDate::from_ymd_opt(anchor.year(), anchor.month(), 1).unwrap();
                let next_m = if anchor.month() == 12 {
                    NaiveDate::from_ymd_opt(anchor.year() + 1, 1, 1).unwrap()
                } else {
                    NaiveDate::from_ymd_opt(anchor.year(), anchor.month() + 1, 1).unwrap()
                };
                let days = (next_m - first).num_days();
                let last = next_m - Duration::days(1);
                let labels: Vec<String> = (1..=days).map(|d| d.to_string()).collect();
                (
                    format!("{} 00:00:00", first.format("%Y-%m-%d")),
                    format!("{} 23:59:59", last.format("%Y-%m-%d")),
                    labels,
                    "day_num",
                )
            }
            "year" => {
                let labels: Vec<String> = (1..=12).map(|m| format!("{m}月")).collect();
                (
                    format!("{}-01-01 00:00:00", anchor.year()),
                    format!("{}-12-31 23:59:59", anchor.year()),
                    labels,
                    "month",
                )
            }
            "all" => {
                let labels: Vec<String> = (1..=12).map(|m| format!("{m}月")).collect();
                (
                    "1970-01-01 00:00:00".to_string(),
                    "2999-12-31 23:59:59".to_string(),
                    labels,
                    "month",
                )
            }
            _ => {
                // "day" (Arknights 04:00 -> next day 03:59 or calendar day)
                let labels: Vec<String> = (0..24)
                    .map(|h| format!("{}", (h + 4) % 24))
                    .collect();
                let ds = anchor.format("%Y-%m-%d").to_string();
                (
                    format!("{ds} 00:00:00"),
                    format!("{ds} 23:59:59"),
                    labels,
                    "hour",
                )
            }
        };

        let conn = self.conn.lock();
        let mut total_battles = 0i64;
        let mut total_sanity = 0i64;
        let mut total_medicine = 0i64;
        let mut total_stone = 0i64;

        let mut bucket_map: BTreeMap<String, (i64, i64)> = bucket_labels
            .iter()
            .map(|l| (l.clone(), (0, 0)))
            .collect();
        let mut stage_map: BTreeMap<String, (i64, i64)> = BTreeMap::new();

        {
            let mut stmt = conn.prepare(
                "SELECT stage_code, sanity_cost, medicine_used, stone_used, created_at
                 FROM battle_records WHERE created_at >= ?1 AND created_at <= ?2",
            )?;
            let rows = stmt.query_map(params![start_dt, end_dt], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, i64>(3)?,
                    row.get::<_, String>(4)?,
                ))
            })?;

            for row in rows.flatten() {
                let (stage_code, sanity, med, stone, created_at) = row;
                total_battles += 1;
                total_sanity += sanity;
                total_medicine += med;
                total_stone += stone;

                let se = stage_map.entry(stage_code).or_insert((0, 0));
                se.0 += 1;
                se.1 += sanity;

                let key = match slice_mode {
                    "hour" => created_at
                        .get(11..13)
                        .and_then(|s| s.parse::<i32>().ok())
                        .map(|h| h.to_string())
                        .unwrap_or_else(|| "4".into()),
                    "day_mmdd" => created_at.get(5..10).unwrap_or("01-01").to_string(),
                    "day_num" => created_at
                        .get(8..10)
                        .and_then(|s| s.parse::<i32>().ok())
                        .map(|d| d.to_string())
                        .unwrap_or_else(|| "1".into()),
                    _ => created_at
                        .get(5..7)
                        .and_then(|s| s.parse::<i32>().ok())
                        .map(|m| format!("{m}月"))
                        .unwrap_or_else(|| "1月".into()),
                };
                if let Some(b) = bucket_map.get_mut(&key) {
                    b.0 += sanity;
                    b.1 += 1;
                }
            }
        }

        let mut item_map: BTreeMap<(String, String), i64> = BTreeMap::new();
        let mut total_special_drops = 0i64;
        {
            let mut stmt = conn.prepare(
                "SELECT item_id, item_name, SUM(quantity) FROM item_drops
                 WHERE created_at >= ?1 AND created_at <= ?2
                 GROUP BY item_id, item_name ORDER BY SUM(quantity) DESC",
            )?;
            let rows = stmt.query_map(params![start_dt, end_dt], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, i64>(2)?,
                ))
            })?;
            for row in rows.flatten() {
                let (id, name, qty) = row;
                if id != "4001" && !id.starts_with("200") {
                    total_special_drops += qty;
                }
                item_map.insert((id, name), qty);
            }
        }

        let chart_buckets = bucket_labels
            .into_iter()
            .map(|label| {
                let (sanity, battles) = bucket_map.get(&label).copied().unwrap_or((0, 0));
                DailyReportChartBucket {
                    label,
                    sanity,
                    battles,
                }
            })
            .collect();

        let items = item_map
            .into_iter()
            .map(|((item_id, item_name), quantity)| DailyReportItemAgg {
                item_id,
                item_name,
                quantity,
            })
            .collect();

        let stages = stage_map
            .into_iter()
            .map(|(stage_code, (battles, sanity))| DailyReportStageAgg {
                stage_code,
                battles,
                sanity,
                drops_count: 0,
            })
            .collect();

        Ok(DailyReportResponse {
            range: range.to_string(),
            group: group.to_string(),
            date: anchor.format("%Y-%m-%d").to_string(),
            total_battles,
            total_sanity,
            total_medicine,
            total_stone,
            total_special_drops,
            chart_buckets,
            items,
            stages,
        })
    }

    pub fn prune_old_records(&self, retention_days: i32) -> Result<usize> {
        if retention_days <= 0 {
            return Ok(0);
        }
        let cutoff = (Local::now() - Duration::days(retention_days as i64))
            .format("%Y-%m-%d %H:%M:%S")
            .to_string();
        let conn = self.conn.lock();
        let n1 = conn.execute("DELETE FROM item_drops WHERE created_at < ?1", params![cutoff])?;
        let n2 = conn.execute("DELETE FROM battle_records WHERE created_at < ?1", params![cutoff])?;
        Ok(n1 + n2)
    }

    pub fn save_depot_snapshot(&self, profile_id: &str, data: &Value) -> Result<()> {
        let now = Local::now().to_rfc3339();
        let json = serde_json::to_string(data)?;
        let conn = self.conn.lock();
        conn.execute(
            "INSERT INTO depot_snapshots (profile_id, synced_at, data_json) VALUES (?1, ?2, ?3)
             ON CONFLICT(profile_id) DO UPDATE SET synced_at = excluded.synced_at, data_json = excluded.data_json",
            params![profile_id, now, json],
        )?;
        Ok(())
    }

    pub fn load_depot_snapshot(&self, profile_id: &str) -> Option<(String, Value)> {
        let conn = self.conn.lock();
        conn.query_row(
            "SELECT synced_at, data_json FROM depot_snapshots WHERE profile_id = ?1",
            params![profile_id],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
        )
        .ok()
        .and_then(|(ts, raw)| serde_json::from_str::<Value>(&raw).ok().map(|v| (ts, v)))
    }

    pub fn save_operbox_snapshot(&self, profile_id: &str, data: &Value) -> Result<()> {
        let now = Local::now().to_rfc3339();
        let json = serde_json::to_string(data)?;
        let conn = self.conn.lock();
        conn.execute(
            "INSERT INTO operbox_snapshots (profile_id, synced_at, data_json) VALUES (?1, ?2, ?3)
             ON CONFLICT(profile_id) DO UPDATE SET synced_at = excluded.synced_at, data_json = excluded.data_json",
            params![profile_id, now, json],
        )?;
        Ok(())
    }

    pub fn load_operbox_snapshot(&self, profile_id: &str) -> Option<(String, Value)> {
        let conn = self.conn.lock();
        conn.query_row(
            "SELECT synced_at, data_json FROM operbox_snapshots WHERE profile_id = ?1",
            params![profile_id],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
        )
        .ok()
        .and_then(|(ts, raw)| serde_json::from_str::<Value>(&raw).ok().map(|v| (ts, v)))
    }

    pub fn set_meta(&self, key: &str, value: &str) -> Result<()> {
        let conn = self.conn.lock();
        conn.execute(
            "INSERT INTO meta_kv (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    pub fn get_meta(&self, key: &str) -> Option<String> {
        let conn = self.conn.lock();
        conn.query_row(
            "SELECT value FROM meta_kv WHERE key = ?1",
            params![key],
            |row| row.get::<_, String>(0),
        )
        .ok()
    }

    pub fn unlock_achievement(&self, id: &str, progress: i32) -> Result<bool> {
        let now = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
        let conn = self.conn.lock();
        let existing: Option<i32> = conn
            .query_row(
                "SELECT unlocked FROM achievements WHERE id = ?1",
                params![id],
                |row| row.get(0),
            )
            .ok();
        let newly_unlocked = existing.unwrap_or(0) == 0;
        conn.execute(
            "INSERT INTO achievements (id, unlocked, unlocked_at, progress) VALUES (?1, 1, ?2, ?3)
             ON CONFLICT(id) DO UPDATE SET unlocked = 1, unlocked_at = COALESCE(achievements.unlocked_at, excluded.unlocked_at), progress = MAX(achievements.progress, excluded.progress)",
            params![id, now, progress],
        )?;
        Ok(newly_unlocked)
    }

    pub fn list_achievements(&self) -> Vec<AchievementItem> {
        let defs = achievement_catalog();
        let conn = self.conn.lock();
        let mut map = BTreeMap::<String, (bool, Option<String>, i32)>::new();
        if let Ok(mut stmt) = conn.prepare("SELECT id, unlocked, unlocked_at, progress FROM achievements") {
            if let Ok(rows) = stmt.query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, i32>(1)? != 0,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, i32>(3)?,
                ))
            }) {
                for row in rows.flatten() {
                    map.insert(row.0, (row.1, row.2, row.3));
                }
            }
        }
        defs.into_iter()
            .map(|mut item| {
                if let Some((unlocked, unlocked_at, progress)) = map.get(&item.id) {
                    item.unlocked = *unlocked;
                    item.unlocked_at = unlocked_at.clone();
                    item.progress = *progress;
                }
                item
            })
            .collect()
    }
}

fn achievement_catalog() -> Vec<AchievementItem> {
    let raw = [
        ("FirstLaunch", "初来乍到", "欢迎使用 MaaAssistantArknights.", "第一次启动软件", "BasicUsage", 1),
        ("ConnectionTester", "连接测试员", "不先看一眼，总觉得不踏实。", "执行一次截图测试", "BasicUsage", 1),
        ("MissionStartCount", "不离不弃", "是信任，也是依赖。", "启动一次 Link Start!", "BasicUsage", 1),
        ("OverLimitAgent", "超限代理", "你进行了一次能将大道磨灭的代理任务。", "单次作战超过 100 次", "AutoBattle", 100),
        ("DoubleSync", "人货两清", "人也盘明白了，货也点清楚了。", "同时同步干员与仓库", "FeatureExploration", 1),
        ("PrivateDormManager", "私人宿管", "排班表当然要用自己的。", "成功载入一次自定义基建排班", "FeatureExploration", 1),
        ("OperatorRoster", "花名册", "这份名单，先存一份。", "导出一次干员表或仓库数据", "FeatureExploration", 1),
        ("PeekScreen", "窥屏", "喜欢盯着看是吧.jpg", "使用一次牛牛监控实时画面", "Humor", 1),
        ("PallasCheers", "给牛牛喝酒", "下次不能喝，喝这么多了。。。", "点击成就页面的帕拉斯头像", "EasterEgg", 1),
        ("LatestVersionInspector", "空跑检查员", "白跑一趟，但至少安心了。", "手动检查更新", "Behavior", 1),
        ("HotkeyMagician", "热键魔术师", "Ctrl + Shift + Alt + L", "使用快捷键触发任务", "Behavior", 1),
        ("ChangelogReader", "我先看看更新了啥", "新版本可以不急着下，但不能不看两眼更新了啥。", "查看更新日志", "Behavior", 1),
    ];
    raw.into_iter()
        .map(|(id, title, description, condition, category, target)| AchievementItem {
            id: id.into(),
            title: title.into(),
            description: description.into(),
            condition: condition.into(),
            category: category.into(),
            unlocked: false,
            unlocked_at: None,
            progress: 0,
            target,
        })
        .collect()
}

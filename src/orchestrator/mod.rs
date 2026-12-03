pub mod copilot;
pub mod scheduler_remote_notify;
pub mod task_chain;
pub mod tools;
pub mod updater;

use crate::ffi::MaaCoreEngine;
use crate::models::{default_task_chain, MaaProfile};
use crate::resource_catalog::ResourceCatalog;
use crate::stats_db::StatsDb;
use anyhow::Result;
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tokio::sync::broadcast;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UiLogEntry {
    pub id: u64,
    pub timestamp: String,
    pub level: String, // "info" | "success" | "warn" | "error" | "rare"
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskRuntimeStatus {
    pub running: bool,
    pub active_task_name: String,
    pub active_task_id: i32,
    pub completed_tasks: Vec<String>,
    pub current_copilot: Option<String>,
}

pub struct ProfileManager {
    pub dir: PathBuf,
    pub active_id: String,
    pub profiles: HashMap<String, MaaProfile>,
}

impl ProfileManager {
    pub fn load(data_dir: &Path) -> Result<Self> {
        let dir = data_dir.join("profiles");
        std::fs::create_dir_all(&dir)?;
        let active_marker = data_dir.join("active_profile.txt");
        let mut active_id = std::fs::read_to_string(&active_marker)
            .unwrap_or_else(|_| "default".to_string())
            .trim()
            .to_string();
        if active_id.is_empty() {
            active_id = "default".to_string();
        }

        let mut profiles = HashMap::new();
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.extension().and_then(|e| e.to_str()) == Some("json") {
                    if let Ok(raw) = std::fs::read_to_string(&p) {
                        if let Ok(prof) = serde_json::from_str::<MaaProfile>(&raw) {
                            profiles.insert(prof.id.clone(), prof);
                        }
                    }
                }
            }
        }

        if !profiles.contains_key("default") {
            let mut def = MaaProfile::default();
            def.tasks = default_task_chain();
            let path = dir.join("default.json");
            let _ = std::fs::write(&path, serde_json::to_string_pretty(&def)?);
            profiles.insert(def.id.clone(), def);
        }

        if !profiles.contains_key(&active_id) {
            active_id = "default".to_string();
        }

        Ok(Self {
            dir,
            active_id,
            profiles,
        })
    }

    pub fn active(&self) -> MaaProfile {
        self.profiles
            .get(&self.active_id)
            .cloned()
            .unwrap_or_default()
    }

    pub fn save_profile(&mut self, profile: MaaProfile) -> Result<MaaProfile> {
        let path = self.dir.join(format!("{}.json", profile.id));
        std::fs::write(&path, serde_json::to_string_pretty(&profile)?)?;
        self.profiles.insert(profile.id.clone(), profile.clone());
        Ok(profile)
    }

    pub fn switch_active(&mut self, data_dir: &Path, id: &str) -> Result<MaaProfile> {
        if !self.profiles.contains_key(id) {
            anyhow::bail!("profile not found: {id}");
        }
        self.active_id = id.to_string();
        std::fs::write(data_dir.join("active_profile.txt"), id)?;
        Ok(self.active())
    }

    pub fn delete_profile(&mut self, id: &str) -> Result<()> {
        if id == "default" {
            anyhow::bail!("cannot delete default profile");
        }
        self.profiles.remove(id);
        let path = self.dir.join(format!("{id}.json"));
        if path.exists() {
            let _ = std::fs::remove_file(path);
        }
        if self.active_id == id {
            self.active_id = "default".to_string();
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemoteQueuedTask {
    pub id: String,
    #[serde(rename = "type")]
    pub task_type: String,
    #[serde(default)]
    pub params: Option<Value>,
}

pub struct AppState {
    pub core: Arc<MaaCoreEngine>,
    pub db: Arc<StatsDb>,
    pub catalog: Arc<RwLock<ResourceCatalog>>,
    pub profiles: Arc<RwLock<ProfileManager>>,
    pub data_dir: PathBuf,
    pub schema_dir: PathBuf,
    pub web_dir: PathBuf,
    pub logs: Arc<RwLock<Vec<UiLogEntry>>>,
    pub log_seq: std::sync::atomic::AtomicU64,
    pub ui_tx: broadcast::Sender<Value>,
    pub running_status: Arc<RwLock<TaskRuntimeStatus>>,
    pub stop_requested: Arc<AtomicBool>,
    pub last_frame_bgr: Arc<RwLock<Vec<u8>>>,
    pub http_client: reqwest::Client,
    pub remote_task_queue: Arc<RwLock<Vec<RemoteQueuedTask>>>,
    pub remote_reports: Arc<RwLock<Vec<Value>>>,
}

impl AppState {
    pub fn push_log(&self, level: &str, message: impl Into<String>) {
        let msg = message.into();
        let id = self.log_seq.fetch_add(1, Ordering::Relaxed) + 1;
        let entry = UiLogEntry {
            id,
            timestamp: chrono::Local::now().format("%H:%M:%S").to_string(),
            level: level.to_string(),
            message: msg.clone(),
        };
        {
            let mut logs = self.logs.write();
            logs.push(entry.clone());
            if logs.len() > 1000 {
                let drain = logs.len() - 1000;
                logs.drain(0..drain);
            }
        }
        let _ = self.ui_tx.send(serde_json::json!({
            "type": "log",
            "entry": entry
        }));
    }

    pub fn emit_ui_event(&self, event_type: &str, payload: Value) {
        let _ = self.ui_tx.send(serde_json::json!({
            "type": event_type,
            "data": payload
        }));
    }
}

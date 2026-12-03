mod adb_compat;
mod ffi;
mod models;
mod orchestrator;
mod resource_catalog;
mod routes;
mod simd;
mod stats_db;

use crate::ffi::MaaCoreEngine;
use crate::orchestrator::scheduler_remote_notify::spawn_background_services;
use crate::orchestrator::task_chain::spawn_core_event_bridge;
use crate::orchestrator::{AppState, ProfileManager, TaskRuntimeStatus};
use crate::resource_catalog::ResourceCatalog;
use crate::stats_db::StatsDb;
use anyhow::Result;
use parking_lot::RwLock;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64};
use std::sync::Arc;
use tokio::sync::broadcast;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let args: Vec<String> = std::env::args().collect();
    let self_test_mode = args.iter().any(|a| a == "--self-test");

    let maa_root = PathBuf::from(
        std::env::var("MAA_ROOT").unwrap_or_else(|_| "/opt/maa".to_string()),
    );
    let data_dir = PathBuf::from(
        std::env::var("MAA_DATA_DIR").unwrap_or_else(|_| "./data".to_string()),
    );
    let schema_dir = PathBuf::from(
        std::env::var("MAA_SCHEMA_DIR").unwrap_or_else(|_| "./schema".to_string()),
    );
    let web_dir = PathBuf::from(
        std::env::var("MAA_WEB_DIR").unwrap_or_else(|_| "./web".to_string()),
    );
    let port: u16 = std::env::var("MAA_WEB_PORT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(8090);

    std::fs::create_dir_all(&data_dir)?;

    let profiles = ProfileManager::load(&data_dir)?;
    let ocr_mode = profiles.active().performance.ocr_mode.clone();

    let simd_caps = simd::detect_capabilities();
    tracing::info!(
        "CPU SIMD tier: {} (avx512bw={}, avx2={}, sse4.2={}, cores={})",
        simd_caps.active_tier,
        simd_caps.avx512bw,
        simd_caps.avx2,
        simd_caps.sse4_2,
        simd_caps.cores
    );

    let core = MaaCoreEngine::load(&maa_root, &data_dir, &ocr_mode)?;
    let db = Arc::new(StatsDb::open(&data_dir.join("maa_web.db"))?);
    let _ = db.unlock_achievement("FirstLaunch", 1);

    let catalog = ResourceCatalog::load(&maa_root, &schema_dir);

    if self_test_mode {
        let report = core.self_test_all_tasks()?;
        let simd_bench = simd::run_simd_benchmark();
        println!(
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({
                "self_check": report,
                "simd_benchmark": simd_bench,
            }))?
        );
        if !report.all_passed {
            std::process::exit(1);
        }
        return Ok(());
    }

    let (ui_tx, _) = broadcast::channel(512);
    let http_client = reqwest::Client::builder()
        .user_agent("MAA-Web/1.0")
        .timeout(std::time::Duration::from_secs(30))
        .build()?;

    let state = Arc::new(AppState {
        core,
        db,
        catalog: Arc::new(RwLock::new(catalog)),
        profiles: Arc::new(RwLock::new(profiles)),
        data_dir,
        schema_dir,
        web_dir,
        logs: Arc::new(RwLock::new(Vec::new())),
        log_seq: AtomicU64::new(0),
        ui_tx,
        running_status: Arc::new(RwLock::new(TaskRuntimeStatus {
            running: false,
            active_task_name: String::new(),
            active_task_id: 0,
            completed_tasks: Vec::new(),
            current_copilot: None,
        })),
        stop_requested: Arc::new(AtomicBool::new(false)),
        last_frame_bgr: Arc::new(RwLock::new(Vec::new())),
        http_client,
        remote_task_queue: Arc::new(RwLock::new(Vec::new())),
        remote_reports: Arc::new(RwLock::new(Vec::new())),
    });

    state.push_log(
        "info",
        format!(
            "MAA-Web 已就绪 (Core {}, SIMD {})",
            state.core.core_version, simd_caps.active_tier
        ),
    );

    spawn_core_event_bridge(state.clone());
    spawn_background_services(state.clone());

    let app = routes::build_router(state);
    let addr = std::net::SocketAddr::from(([0, 0, 0, 0], port));
    tracing::info!("Listening on http://{addr}");
    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_simd_kernels() {
        let bench = simd::run_simd_benchmark();
        assert!(!bench.capabilities.active_tier.is_empty());
        assert!(bench.throughput_gb_per_sec > 0.0);

        // Verify BGR -> RGBA correctness
        let bgr = vec![10u8, 20, 30, 40, 50, 60, 70, 80, 90, 100, 110, 120];
        let mut rgba = vec![0u8; 16];
        simd::bgr_to_rgba_simd(&bgr, &mut rgba);
        assert_eq!(&rgba[0..4], &[30, 20, 10, 255]);
        assert_eq!(&rgba[4..8], &[60, 50, 40, 255]);
        assert_eq!(&rgba[8..12], &[90, 80, 70, 255]);
        assert_eq!(&rgba[12..16], &[120, 110, 100, 255]);

        // Verify SAD frame diff
        let a = vec![10u8; 1024];
        let mut b = vec![10u8; 1024];
        b[100] = 25;
        b[900] = 0;
        assert_eq!(simd::frame_diff_sad_simd(&a, &b), 25);
    }

    #[test]
    fn test_stats_db_daily_report() {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(".cache/unit_test_db");
        let _ = std::fs::remove_dir_all(&dir);
        let db = StatsDb::open(&dir.join("test.db")).unwrap();
        db.record_battle(&stats_db::BattleRecordInput {
            profile_id: "default".into(),
            stage_code: "1-7".into(),
            stage_id: "main_01-07".into(),
            sanity_cost: 6,
            medicine_used: 0,
            stone_used: 0,
            stars: 3,
            drops: vec![stats_db::DropItemEntry {
                item_id: "30011".into(),
                item_name: "源岩".into(),
                quantity: 2,
            }],
        })
        .unwrap();
        let today = chrono::Local::now().format("%Y-%m-%d").to_string();
        let rep = db.query_report("day", "stage", &today).unwrap();
        assert_eq!(rep.total_battles, 1);
        assert_eq!(rep.total_sanity, 6);
        assert_eq!(rep.total_special_drops, 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_native_maacore_selfcheck_if_present() {
        let sdk = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(".cache/maa-sdk");
        if !sdk.join("libMaaCore.so").exists() {
            return;
        }
        let user_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(".cache/unit_test_core");
        let _ = std::fs::remove_dir_all(&user_dir);
        let core = MaaCoreEngine::load(&sdk, &user_dir, "cpu").expect("load MaaCore");
        let report = core.self_test_all_tasks().expect("self_test_all_tasks");
        assert!(report.core_loaded);
        assert!(report.resource_loaded);
        assert!(report.all_passed, "selfcheck failed: {:?}", report.tasks_checked);
        let _ = std::fs::remove_dir_all(&user_dir);
    }
}

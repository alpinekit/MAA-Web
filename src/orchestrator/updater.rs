use crate::orchestrator::AppState;
use crate::resource_catalog::ResourceCatalog;
use crate::simd::{crc32_fast, sha256_hex_fast};
use anyhow::{anyhow, Result};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::io::Read;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

#[derive(Debug, Clone, Serialize)]
pub struct UpdateCheckResult {
    pub current_core_version: String,
    pub latest_core_version: String,
    pub resource_last_updated: String,
    pub latest_resource_commit: String,
    pub update_available: bool,
    pub changelog: String,
    pub source: String,
    pub download_url: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ResourceSyncResult {
    pub files_scanned: usize,
    pub files_updated: usize,
    pub files_skipped_unchanged: usize,
    pub simd_tier: String,
    pub reloaded: bool,
    pub new_version_info: Value,
}

#[derive(Debug, Deserialize)]
pub struct CheckUpdateQuery {
    pub source: Option<String>,
    pub channel: Option<String>,
}

pub async fn check_updates(state: &AppState, q: Option<CheckUpdateQuery>) -> Result<UpdateCheckResult> {
    let profile = state.profiles.read().active();
    let source = q
        .as_ref()
        .and_then(|x| x.source.clone())
        .unwrap_or_else(|| profile.update.update_source.clone());
    let channel = q
        .as_ref()
        .and_then(|x| x.channel.clone())
        .unwrap_or_else(|| profile.update.update_channel.clone());

    let client = build_client(&profile.update.proxy_url, &profile.update.github_token)?;

    let (latest_core_version, changelog, download_url) = if source == "MirrorChyan" && !profile.update.mirror_chyan_cdk.is_empty() {
        let arch = if cfg!(target_arch = "aarch64") { "linux-arm64" } else { "linux-x64" };
        let url = format!(
            "https://mirrorchyan.com/api/resources/MAA/latest?cdk={}&os=linux&arch={}&channel={}",
            profile.update.mirror_chyan_cdk,
            arch,
            channel.to_lowercase()
        );
        let resp: Value = client.get(&url).send().await?.json().await?;
        let ver = resp.pointer("/data/version_name").and_then(|v| v.as_str()).unwrap_or(&state.core.core_version).to_string();
        let notes = resp.pointer("/data/release_note").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let dl = resp.pointer("/data/url").and_then(|v| v.as_str()).map(String::from);
        (ver, notes, dl)
    } else {
        let rel_url = if channel == "Stable" {
            "https://api.github.com/repos/MaaAssistantArknights/MaaAssistantArknights/releases/latest"
        } else {
            "https://api.github.com/repos/MaaAssistantArknights/MaaAssistantArknights/releases?per_page=1"
        };
        let resp: Value = client.get(rel_url).send().await?.json().await?;
        let rel = if resp.is_array() {
            resp.as_array().and_then(|a| a.first()).cloned().unwrap_or(Value::Null)
        } else {
            resp
        };
        let ver = rel.get("tag_name").and_then(|v| v.as_str()).unwrap_or(&state.core.core_version).to_string();
        let notes = rel.get("body").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let dl = Some("https://github.com/MaaAssistantArknights/MaaResource/archive/refs/heads/main.zip".to_string());
        (ver, notes, dl)
    };

    let commit_resp: Value = client
        .get("https://api.github.com/repos/MaaAssistantArknights/MaaResource/commits/HEAD")
        .send()
        .await?
        .json()
        .await
        .unwrap_or(Value::Null);
    let latest_resource_commit = commit_resp
        .get("sha")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    let res_last = state
        .catalog
        .read()
        .version_info
        .get("last_updated")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    let update_available = latest_core_version != state.core.core_version;
    if !update_available {
        let _ = state.db.unlock_achievement("LatestVersionInspector", 1);
    }

    Ok(UpdateCheckResult {
        current_core_version: state.core.core_version.clone(),
        latest_core_version,
        resource_last_updated: res_last,
        latest_resource_commit,
        update_available,
        changelog,
        source,
        download_url,
    })
}

/// Download latest MaaResource archive and apply SIMD CRC32C + SHA-256 parallel delta update.
pub async fn hot_update_resources(state: &AppState) -> Result<ResourceSyncResult> {
    let profile = state.profiles.read().active();
    let client = build_client(&profile.update.proxy_url, &profile.update.github_token)?;
    let simd_tier = crate::simd::detect_capabilities().active_tier;

    state.push_log("info", format!("开始检查并下载 MaaResource 增量更新 (SIMD: {simd_tier})..."));
    let zip_url = "https://github.com/MaaAssistantArknights/MaaResource/archive/refs/heads/main.zip";
    let bytes = client
        .get(zip_url)
        .send()
        .await?
        .error_for_status()?
        .bytes()
        .await?;

    state.push_log("info", format!("资源包下载完成 ({:.2} MB)，正在进行并行 SIMD 增量校验...", bytes.len() as f64 / (1024.0 * 1024.0)));

    let maa_root = state.core.maa_root.read().clone();
    let res_target = maa_root.join("resource");
    std::fs::create_dir_all(&res_target)?;

    let raw_vec = bytes.to_vec();
    let (scanned, updated, skipped) = tokio::task::spawn_blocking(move || -> Result<(usize, usize, usize)> {
        let cursor = std::io::Cursor::new(raw_vec);
        let mut archive = zip::ZipArchive::new(cursor)?;
        let mut entries: Vec<(PathBuf, Vec<u8>)> = Vec::with_capacity(archive.len());

        for i in 0..archive.len() {
            let mut file = archive.by_index(i)?;
            if file.is_dir() {
                continue;
            }
            let name = file.name().to_string();
            // Strip leading `MaaResource-main/` and keep only `resource/...`
            let rel = match name.find("resource/") {
                Some(idx) => &name[idx + "resource/".len()..],
                None => continue,
            };
            if rel.is_empty() || rel.contains("..") {
                continue;
            }
            let mut buf = Vec::with_capacity(file.size() as usize);
            file.read_to_end(&mut buf)?;
            entries.push((res_target.join(rel), buf));
        }

        let scanned = entries.len();
        let updated_cnt = AtomicUsize::new(0);
        let skipped_cnt = AtomicUsize::new(0);

        entries.into_par_iter().try_for_each(|(dest, data)| -> Result<()> {
            if dest.exists() {
                if let Ok(existing) = std::fs::read(&dest) {
                    if existing.len() == data.len()
                        && crc32_fast(&existing) == crc32_fast(&data)
                        && sha256_hex_fast(&existing) == sha256_hex_fast(&data)
                    {
                        skipped_cnt.fetch_add(1, Ordering::Relaxed);
                        return Ok(());
                    }
                }
            }
            if let Some(parent) = dest.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(&dest, &data)?;
            updated_cnt.fetch_add(1, Ordering::Relaxed);
            Ok(())
        })?;

        Ok((scanned, updated_cnt.load(Ordering::Relaxed), skipped_cnt.load(Ordering::Relaxed)))
    })
    .await??;

    // Hot-reload MaaCore resource + ResourceCatalog + notify browser UI
    let reloaded = state.core.reload_resource(&maa_root).unwrap_or(false);
    let new_catalog = ResourceCatalog::load(&maa_root, &state.schema_dir);
    let new_version_info = new_catalog.version_info.clone();
    *state.catalog.write() = new_catalog;

    state.push_log(
        "success",
        format!("资源热更新完成: 扫描 {scanned} 个文件，更新 {updated} 个，跳过未变 {skipped} 个，MaaCore 重载={reloaded}"),
    );
    state.emit_ui_event("ui_schema_updated", json!({ "version": new_version_info }));

    Ok(ResourceSyncResult {
        files_scanned: scanned,
        files_updated: updated,
        files_skipped_unchanged: skipped,
        simd_tier,
        reloaded,
        new_version_info,
    })
}

fn build_client(proxy_url: &str, github_token: &str) -> Result<reqwest::Client> {
    let mut builder = reqwest::Client::builder()
        .user_agent("MAA-Web/1.0")
        .timeout(std::time::Duration::from_secs(60));
    if !proxy_url.trim().is_empty() {
        let p = if proxy_url.contains("://") {
            proxy_url.trim().to_string()
        } else {
            format!("http://{}", proxy_url.trim())
        };
        builder = builder.proxy(reqwest::Proxy::all(&p).map_err(|e| anyhow!("无效代理地址: {e}"))?);
    }
    let mut headers = reqwest::header::HeaderMap::new();
    if !github_token.trim().is_empty() {
        if let Ok(val) = reqwest::header::HeaderValue::from_str(&format!("Bearer {}", github_token.trim())) {
            headers.insert(reqwest::header::AUTHORIZATION, val);
        }
    }
    builder = builder.default_headers(headers);
    Ok(builder.build()?)
}

# MAA-Web

**Native Dockerized Web Console for [MAA (MaaAssistantArknights)](https://github.com/MaaAssistantArknights/MaaAssistantArknights)** — running `libMaaCore.so` natively with a high-performance Rust (`Axum` + `Tokio`) backend, CPU SIMD acceleration, and a faithful MAA desktop-style Web UI bound on port **`8090`**.

## Key Features

- **Native `libMaaCore.so` Integration (Not a CLI Wrapper)**:
  - Directly loads `libMaaCore.so` via C FFI (`AsstCreateEx`, `AsstLoadResource`, `AsstSetStaticOption`, `AsstSetInstanceOption`, `AsstAsyncConnect`, `AsstAppendTask`, `AsstSetTaskParams`, `AsstAsyncScreencap`, `AsstAsyncClick`, `AsstGetImage`, `AsstGetImageBgr`, `AsstSetConnectionExtras`).
  - Fully implements all **UI-exclusive MAA orchestration** modeled after `MaaWpfGui` & [MAA-Meow](https://github.com/Aliothmoon/MAA-Meow):
    - **一键长草**: `开始唤醒` (multi-server + multi-account + global connection preset), `理智作战` (repeatable tasks, `常用设置`/`高级设置`, stage fallback queue, `DrGrandet` 博朗台, expiring medicine, custom annihilation, inventory-gap material targets), `基建换班` (Default / Rotation / Custom JSON plans, drones, dorm trust, clue exchange, Fiammetta, faction combos), `信用收支`, `领取奖励`, `自动公招`, `自动肉鸽` (all themes & modes), `更新数据`, `库存保持`, `更换主题`, `干员养成`, `自定义任务`, plus **作战日报** (SQLite-backed daily/weekly/monthly/yearly/all report with heatmap & bar charts).
    - **自动战斗**: `主线/资源/SideStory`, `保全派驻` (`SSSCopilot`), `悖论模拟` (`ParadoxCopilot`), `其他活动`, `prts://` / `maa://` / `prts://s` resolution, multi-copilot mode, auto-formation.
    - **小工具**: `公招识别` (offline tag combo calculator + in-game recognition), `干员识别`, `仓库识别` (with PenguinStats / ArkTools / ArkPlanner / Yituliu / Raw JSON export), `牛牛抽卡`, `牛牛监控` (live screen + remote click), `牛杂` (current event, `隐秘战线`, `生息演算`, `卫戍协议`, cert stores, auto raise potential, material synthesis).
    - **设置**: `定时执行` (8 slots), `运行设置`, `连接设置` (downward-compatible MAA ADB presets, host-network ADB scanner, `TouchMode` including `minitouch`/`maatouch`/`adb`/`MumuExtras`/`MaaFwAdb`/`MacPlayTools`, `AdbLite`, screenshot benchmark), `界面设置`, `通知设置` (9 channels), `成就设置` (with Pallas easter egg), `更新设置` (GitHub & MirrorChyan + SIMD delta resource hot-updater), plus advanced `切换配置`, `性能设置`, `远程控制` (`remote-control-schema.md` client & `/maa/getTask` + `/maa/reportStatus` server), `热键设置`, and `三方服务`.
- **CPU Instruction-Set Priority (`src/simd.rs`)**:
  - Runtime hardware dispatch for **AVX-512BW/VL**, **AVX2**, **SSSE3 / SSE4.2**, and **ARM64 NEON**:
    - Vectorized `BGR -> RGBA` conversion (`_mm256_shuffle_epi8` / `_mm_shuffle_epi8`)
    - Vectorized frame-diff SAD (`_mm512_sad_epu8` / `_mm256_sad_epu8`) to skip redundant PNG encoding when screen is static
    - Hardware CRC32C (`crc32fast`) + SHA-256 + `rayon` parallel delta sync for `MaaResource` updates
    - `simd-json` accelerated parsing for large game data tables
- **Automatic Sync with Upstream MAA Releases**:
  - `.github/workflows/sync-maa-release.yml` periodically runs `scripts/sync_upstream_maa.py` to pull upstream `MaaAssistantArknights` Release metadata & `MaaResource` schema into `schema/maa_release.json` and `schema/ui_manifest.json`, triggering a tested rebuild.
  - `.github/workflows/ci-cd.yml` builds the Docker image, runs full native `MaaCore` + API + headless Chromium UI tests **before** pushing to GHCR, and automatically prunes older workflow runs and GHCR image versions to keep at most **3** recent builds.

## Quick Start (Docker Host Network, Port `8090`)

```bash
docker run -d \
  --name maa-web \
  --restart unless-stopped \
  --network host \
  -v $(pwd)/data:/data \
  ghcr.io/alpinekit/maa-web:latest
```

Open `http://127.0.0.1:8090` in your browser. Because `--network host` shares the host network namespace, `MAA-Web` can connect directly to Android containers (e.g. Redroid/Waydroid on `127.0.0.1:5555`) or local emulators.

Or with Docker Compose:

```bash
docker compose up -d
```

## Verification & Self-Test

```bash
# Run unit tests + native libMaaCore.so self-test
cargo test

# Run full container test suite against running instance
python3 scripts/ci_test_container.py http://127.0.0.1:8090
```

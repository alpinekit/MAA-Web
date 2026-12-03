#!/usr/bin/env python3
"""Sync upstream MAA Release, MaaResource, and MaaWpfGui metadata into schema/.

Used both locally and in GitHub Actions (`sync-maa-release.yml`) so the
web frontend and backend task schemas automatically stay in sync with
upstream MaaAssistantArknights releases.
"""

from __future__ import annotations

import argparse
import json
import os
import sys
import urllib.error
import urllib.request
import xml.etree.ElementTree as ET
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SCHEMA_DIR = ROOT / "schema"

MAA_REPO = "MaaAssistantArknights/MaaAssistantArknights"
RES_REPO = "MaaAssistantArknights/MaaResource"


def gh_request(url: str, accept: str = "application/vnd.github+json") -> bytes:
    headers = {
        "User-Agent": "MAA-Web-Sync/1.0",
        "Accept": accept,
    }
    token = os.environ.get("GITHUB_TOKEN") or os.environ.get("GH_TOKEN")
    if token:
        headers["Authorization"] = f"Bearer {token}"
    req = urllib.request.Request(url, headers=headers)
    with urllib.request.urlopen(req, timeout=30) as resp:
        return resp.read()


def gh_json(url: str) -> dict | list:
    return json.loads(gh_request(url).decode("utf-8"))


def fetch_raw(repo: str, path: str, ref: str = "HEAD") -> bytes:
    url = f"https://api.github.com/repos/{repo}/contents/{path}?ref={ref}"
    return gh_request(url, accept="application/vnd.github.raw")


def parse_xaml_strings(xml_bytes: bytes) -> dict[str, str]:
    root = ET.fromstring(xml_bytes)
    out: dict[str, str] = {}
    for elem in root:
        for attr_k, attr_v in elem.attrib.items():
            if attr_k.endswith("Key"):
                text = (elem.text or "").strip()
                out[attr_v] = text
                break
    return out


def build_ui_manifest(
    maa_version: str,
    res_commit: str,
    version_json: dict,
    config_json: dict,
    strings: dict[str, str],
) -> dict:
    presets = []
    for c in config_json.get("connection", []):
        name = c.get("configName", "")
        if name:
            presets.append(
                {
                    "id": name,
                    "label": strings.get(f"Connection.Config.{name}", name),
                    "base": c.get("baseConfig", ""),
                }
            )

    packages = config_json.get("packageName", {})
    client_types = [
        {"id": "Official", "label": "官服", "package": packages.get("Official", "com.hypergryph.arknights")},
        {"id": "Bilibili", "label": "Bilibili服", "package": packages.get("Bilibili", "com.hypergryph.arknights.bilibili")},
        {"id": "txwy", "label": "繁中服", "package": packages.get("txwy", "tw.txwy.and.arknights")},
        {"id": "YoStarEN", "label": "国际服 (EN)", "package": packages.get("YoStarEN", "com.YoStarEN.Arknights")},
        {"id": "YoStarJP", "label": "日服 (JP)", "package": packages.get("YoStarJP", "com.YoStarJP.Arknights")},
        {"id": "YoStarKR", "label": "韩服 (KR)", "package": packages.get("YoStarKR", "com.YoStarKR.Arknights")},
    ]

    roguelike_themes = [
        {
            "id": "Phantom",
            "label": "傀影与猩红血钻",
            "modes": [0, 1, 4, 6, 7],
            "squads": ["指挥分队", "集群分队", "后勤分队", "矛头分队", "研究分队", "高规格分队", "突击战术分队", "堡垒战术分队", "远程战术分队", "破坏战术分队"],
        },
        {
            "id": "Mizuki",
            "label": "水月与深蓝之树",
            "modes": [0, 1, 4, 6, 7],
            "squads": ["心胜于物分队", "物尽其用分队", "以人为本分队", "指挥分队", "集群分队", "后勤分队", "矛头分队", "研究分队", "高规格分队", "突击战术分队", "堡垒战术分队", "远程战术分队", "破坏战术分队"],
        },
        {
            "id": "Sami",
            "label": "探索者的银凇止境",
            "modes": [0, 1, 4, 5, 6, 7],
            "squads": ["指挥分队", "集群分队", "后勤分队", "矛头分队", "特训分队", "科学主义分队", "生活至上分队", "永恒狩猎分队", "突击战术分队", "堡垒战术分队", "远程战术分队", "破坏战术分队"],
        },
        {
            "id": "Sarkaz",
            "label": "萨卡兹的无终奇语",
            "modes": [0, 1, 4, 6, 7, 10001],
            "squads": ["魂灵护送分队", "博闻广记分队", "蓝图测绘分队", "点刺成锭分队", "指挥分队", "集群分队", "后勤分队", "矛头分队", "因地制宜分队", "高规格分队", "突击战术分队", "堡垒战术分队", "远程战术分队", "破坏战术分队"],
        },
        {
            "id": "JieGarden",
            "label": "岁的界园志异",
            "modes": [0, 1, 4, 6, 7, 20001],
            "squads": ["高台分队", "地面分队", "指挥分队", "集群分队", "后勤分队", "矛头分队", "突击战术分队", "堡垒战术分队", "远程战术分队", "破坏战术分队"],
        },
        {
            "id": "BlackFlow",
            "label": "黑流树海",
            "modes": [0, 1, 4, 6, 7, 30001, 30003],
            "squads": ["指挥分队", "集群分队", "后勤分队", "矛头分队", "特勤分队", "突击战术分队", "堡垒战术分队", "远程战术分队", "破坏战术分队"],
        },
    ]

    return {
        "schema_version": 1,
        "maa_version": maa_version,
        "resource_commit": res_commit,
        "resource_version": version_json,
        "tabs": [
            {"id": "link-start", "label": strings.get("Tab.LinkStart", "一键长草")},
            {"id": "copilot", "label": strings.get("Tab.Copilot", "自动战斗")},
            {"id": "tools", "label": strings.get("Tab.Tools", "小工具")},
            {"id": "settings", "label": strings.get("Tab.Settings", "设置")},
        ],
        "client_types": client_types,
        "connection_presets": presets,
        "touch_modes": [
            {"id": "minitouch", "label": "minitouch"},
            {"id": "maatouch", "label": "MaaTouch"},
            {"id": "adb", "label": "ADB Input"},
            {"id": "MaaFwAdb", "label": "MaaFwAdb"},
            {"id": "MumuExtras", "label": "MuMu 触控增强 (实验功能)"},
            {"id": "MacPlayTools", "label": "MacPlayTools"},
        ],
        "task_catalog": [
            {"type": "WakeUp", "maa_task": "StartUp", "label": strings.get("TaskQueue.Task.WakeUp", "开始唤醒"), "repeatable": False, "default_enabled": True, "in_default_chain": True},
            {"type": "Fight", "maa_task": "Fight", "label": strings.get("TaskQueue.Task.Combat", "理智作战"), "repeatable": True, "default_enabled": True, "in_default_chain": True},
            {"type": "Infrast", "maa_task": "Infrast", "label": strings.get("TaskQueue.Task.Base", "基建换班"), "repeatable": False, "default_enabled": True, "in_default_chain": True},
            {"type": "Mall", "maa_task": "Mall", "label": strings.get("TaskQueue.Task.Mall", "信用收支"), "repeatable": False, "default_enabled": True, "in_default_chain": True},
            {"type": "Award", "maa_task": "Award", "label": strings.get("TaskQueue.Task.Mission", "领取奖励"), "repeatable": False, "default_enabled": True, "in_default_chain": True},
            {"type": "Recruit", "maa_task": "Recruit", "label": strings.get("TaskQueue.Task.Recruiting", "自动公招"), "repeatable": False, "default_enabled": True, "in_default_chain": True},
            {"type": "Roguelike", "maa_task": "Roguelike", "label": strings.get("TaskQueue.Task.AutoRoguelike", "自动肉鸽"), "repeatable": False, "default_enabled": True, "in_default_chain": True},
            {"type": "UserDataUpdate", "maa_task": "OperBox+Depot", "label": strings.get("TaskQueue.Task.UserDataUpdate", "更新数据"), "repeatable": False, "default_enabled": True, "in_default_chain": True},
            {"type": "DepotMaintain", "maa_task": "Fight", "label": strings.get("TaskQueue.Task.DepotMaintain", "库存保持"), "repeatable": True, "default_enabled": False, "in_default_chain": False},
            {"type": "SwitchTheme", "maa_task": "SwitchTheme", "label": strings.get("TaskQueue.Task.SwitchTheme", "更换主题"), "repeatable": False, "default_enabled": False, "in_default_chain": False},
            {"type": "OperProgress", "maa_task": "Custom", "label": strings.get("TaskQueue.Task.OperProgress", "干员养成"), "repeatable": False, "default_enabled": False, "in_default_chain": False},
            {"type": "Custom", "maa_task": "Custom", "label": strings.get("TaskQueue.Task.Custom", "自定义任务"), "repeatable": True, "default_enabled": False, "in_default_chain": False},
        ],
        "roguelike_themes": roguelike_themes,
        "roguelike_roles": ["取长补短", "稳扎稳打", "随心所欲", "坚不可摧", "先声夺人", "远程火力", "核心输出"],
        "reclamation_themes": [
            {"id": "Tales", "label": "沙洲遗闻", "modes": [{"id": 0, "label": "无存档刷点数"}, {"id": 1, "label": "有存档制造刷点数"}]},
            {"id": "RelaunchAnchor", "label": "重启锚点", "modes": [{"id": 16, "label": "RA-1 精耕细作"}, {"id": 48, "label": "RA-4 维什戴尔"}, {"id": 32, "label": "RA-15 圣聆初雪"}]},
            {"id": "Fire", "label": "沙中之火 (已关闭)", "modes": [{"id": 0, "label": "无存档"}, {"id": 1, "label": "有存档"}]},
        ],
        "stronghold_themes": [
            {"id": "Regulation", "label": "第3期 规程"},
            {"id": "Alliance", "label": "第2期 盟约"},
        ],
        "infrast_facilities": [
            {"id": "Mfg", "label": "制造站"},
            {"id": "Trade", "label": "贸易站"},
            {"id": "Power", "label": "发电站"},
            {"id": "Control", "label": "控制中枢"},
            {"id": "Reception", "label": "会客室"},
            {"id": "Office", "label": "办公室"},
            {"id": "Dorm", "label": "宿舍"},
            {"id": "Processing", "label": "加工站"},
            {"id": "Training", "label": "训练室"},
            {"id": "Recycle", "label": "回收站"},
        ],
        "infrast_drones": [
            {"id": "_NotUse", "label": "不使用"},
            {"id": "Money", "label": "贸易站 - 龙门币"},
            {"id": "SyntheticJade", "label": "贸易站 - 合成玉"},
            {"id": "CombatRecord", "label": "制造站 - 作战记录"},
            {"id": "PureGold", "label": "制造站 - 赤金"},
            {"id": "OriginStone", "label": "制造站 - 源石碎片"},
            {"id": "Chip", "label": "制造站 - 芯片组"},
        ],
        "fiammetta_targets": ["清流", "可露希尔", "但书", "巫恋", "龙舌兰", "歌蕾蒂娅", "琴柳", "承曦格雷伊", "温蒂", "槐琥", "至简", "旅骨"],
        "localization_overrides": {k: v for k, v in strings.items() if k.startswith(("TaskQueue.", "Fight.", "Infrast.", "Roguelike.", "Settings.", "Connection.", "Copilot.", "Tools.", "DailyReport."))},
    }


def main() -> int:
    parser = argparse.ArgumentParser(description="Sync upstream MAA metadata into schema/")
    parser.add_argument("--local-sdk", type=Path, help="Optional local extracted MAA SDK directory")
    args = parser.parse_args()

    SCHEMA_DIR.mkdir(parents=True, exist_ok=True)

    print(f"Fetching latest release from {MAA_REPO}...")
    release = gh_json(f"https://api.github.com/repos/{MAA_REPO}/releases/latest")
    tag = release["tag_name"]
    published_at = release.get("published_at", "")
    assets = {}
    for asset in release.get("assets", []):
        name = asset["name"]
        if name.endswith("-linux-x86_64.tar.gz"):
            assets["x86_64"] = asset["browser_download_url"]
        elif name.endswith("-linux-aarch64.tar.gz"):
            assets["aarch64"] = asset["browser_download_url"]

    print(f"Latest MAA release: {tag}")

    res_commit_info = gh_json(f"https://api.github.com/repos/{RES_REPO}/commits/HEAD")
    res_commit = res_commit_info["sha"]

    if args.local_sdk and (args.local_sdk / "resource" / "version.json").exists():
        version_json = json.loads((args.local_sdk / "resource" / "version.json").read_text("utf-8"))
        config_json = json.loads((args.local_sdk / "resource" / "config.json").read_text("utf-8"))
    else:
        version_json = json.loads(fetch_raw(RES_REPO, "resource/version.json", res_commit).decode("utf-8"))
        config_json = json.loads(fetch_raw(MAA_REPO, "resource/config.json", tag).decode("utf-8"))

    local_xaml = ROOT / ".cache" / "refs" / "maa" / "wpf" / "zh-cn.xaml"
    if local_xaml.exists():
        xaml_bytes = local_xaml.read_bytes()
    else:
        xaml_bytes = fetch_raw(MAA_REPO, "src/MaaWpfGui/Res/Localizations/zh-cn.xaml", tag)

    strings = parse_xaml_strings(xaml_bytes)

    release_manifest = {
        "maa_version": tag,
        "published_at": published_at,
        "assets": assets,
        "resource_commit": res_commit,
    }
    ui_manifest = build_ui_manifest(tag, res_commit, version_json, config_json, strings)

    (SCHEMA_DIR / "maa_release.json").write_text(
        json.dumps(release_manifest, ensure_ascii=False, indent=2) + "\n",
        encoding="utf-8",
    )
    (SCHEMA_DIR / "ui_manifest.json").write_text(
        json.dumps(ui_manifest, ensure_ascii=False, indent=2) + "\n",
        encoding="utf-8",
    )
    print(f"Wrote {SCHEMA_DIR / 'maa_release.json'} and {SCHEMA_DIR / 'ui_manifest.json'}")
    return 0


if __name__ == "__main__":
    sys.exit(main())

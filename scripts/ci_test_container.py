#!/usr/bin/env python3
"""End-to-end functional & native MaaCore verification test against running MAA-Web container."""

from __future__ import annotations

import json
import sys
import time
import urllib.error
import urllib.request
from datetime import date

BASE = sys.argv[1] if len(sys.argv) > 1 else "http://127.0.0.1:8090"


def req(path: str, method: str = "GET", body: dict | list | None = None) -> tuple[int, dict | list | str]:
    url = f"{BASE}{path}"
    data = None
    headers = {}
    if body is not None:
        data = json.dumps(body).encode("utf-8")
        headers["Content-Type"] = "application/json"
    r = urllib.request.Request(url, data=data, headers=headers, method=method)
    with urllib.request.urlopen(r, timeout=20) as resp:
        raw = resp.read().decode("utf-8")
        try:
            return resp.status, json.loads(raw)
        except json.JSONDecodeError:
            return resp.status, raw


def main() -> int:
    # 1. Wait for /api/health
    for _ in range(30):
        try:
            code, health = req("/api/health")
            if code == 200 and health.get("ok"):
                break
        except Exception:
            time.sleep(1)
    else:
        print("FAIL: /api/health did not become ready", file=sys.stderr)
        return 1

    # 2. Verify /api/status (native MaaCore + MaaResource + SIMD)
    code, status = req("/api/status")
    assert code == 200
    assert status["core_loaded"] is True, status
    assert status["resource_loaded"] is True, status
    assert status["core_version"].startswith("v"), f"unexpected core_version: {status}"
    assert status["simd"]["active_tier"] in {"AVX-512", "AVX2", "SSE4.2", "NEON", "Scalar"}, status
    print(f"OK status: core={status['core_version']} simd={status['simd']['active_tier']}")

    # 3. Verify /api/system/simd benchmark
    code, simd = req("/api/system/simd")
    assert code == 200 and simd["throughput_gb_per_sec"] > 0.0, simd
    print(f"OK simd benchmark: {simd['throughput_gb_per_sec']:.2f} GB/s")

    # 4. Verify native MaaCore AsstAppendTask + AsstSetTaskParams across all 19 official MAA task types
    code, sc = req("/api/test/maa-selfcheck")
    assert code == 200, sc
    assert sc["all_passed"] is True, sc
    assert len(sc["tasks_checked"]) == 19, sc
    for t in sc["tasks_checked"]:
        assert t["append_ok"] is True, f"AsstAppendTask failed for {t}"
    assert len(sc["asst_log_errors"]) == 0, sc["asst_log_errors"]
    print(f"OK maa-selfcheck: all {len(sc['tasks_checked'])} official MAA task types passed")

    # 5. Verify /api/ui-schema & /api/profiles
    code, schema = req("/api/ui-schema")
    assert code == 200 and len(schema.get("tabs", [])) == 4
    assert len(schema.get("task_catalog", [])) >= 10
    assert len(schema.get("roguelike_themes", [])) >= 6
    code, prof = req("/api/profiles/active")
    assert code == 200 and len(prof.get("tasks", [])) >= 7

    # 6. Verify offline recruitment tag calculator
    code, rec = req("/api/tools/recruit/calc", method="POST", body={"tags": ["高级资深干员", "近卫干员", "输出"]})
    assert code == 200 and len(rec.get("results", [])) >= 1
    assert any(r["min_rarity"] == 6 for r in rec["results"]), rec
    print("OK recruit tag calculator")

    # 7. Verify Daily Battle Report (作战日报) SQLite write + query
    code, rec_res = req(
        "/api/stats/record",
        method="POST",
        body={
            "profile_id": "default",
            "stage_code": "1-7",
            "stage_id": "main_01-07",
            "sanity_cost": 6,
            "medicine_used": 0,
            "stone_used": 0,
            "stars": 3,
            "drops": [{"item_id": "30011", "item_name": "源岩", "quantity": 2}],
        },
    )
    assert code == 200 and rec_res.get("ok")
    today = date.today().isoformat()
    code, rep = req(f"/api/stats/report?range=day&group=stage&date={today}")
    assert code == 200 and rep["total_battles"] >= 1 and rep["total_sanity"] >= 6
    print("OK daily battle report (作战日报)")

    # 8. Verify Depot export format
    code, dep = req("/api/tools/depot/export?format=penguin")
    assert code == 200 and dep.get("@type") == "@penguin-statistics/depot"

    # 9. Verify MAA Remote Control Protocol endpoints (/maa/getTask & /maa/reportStatus)
    code, _ = req("/api/remote/enqueue", method="POST", body={"id": "rc-1", "type": "HeartBeat"})
    assert code == 200
    code, gt = req("/maa/getTask", method="POST", body={"user": "u1", "device": "d1"})
    assert code == 200 and len(gt.get("tasks", [])) == 1 and gt["tasks"][0]["id"] == "rc-1"
    code, rs = req("/maa/reportStatus", method="POST", body={"user": "u1", "device": "d1", "task": "rc-1", "status": "SUCCESS", "payload": ""})
    assert code == 200 and rs.get("ok") is True
    print("OK remote control protocol endpoints")

    # 10. Verify static frontend assets
    for asset in ["/", "/styles/maa.css", "/js/app.js", "/js/task_forms.js", "/js/tools.js", "/js/settings.js", "/js/report_modal.js"]:
        code, body = req(asset)
        assert code == 200 and len(body) > 100, f"asset failed: {asset}"
    print("OK static frontend assets")
    return 0


if __name__ == "__main__":
    sys.exit(main())

import { api, escapeHtml } from "./app.js";

const selectedRecruitTags = new Set();
let selectedNiuza = "act_store";
let monitorInterval = null;

function formatCompactCount(n) {
  if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(1).replace(/\.0$/, "")}M`;
  if (n >= 10_000) return `${Math.round(n / 1000)}k`;
  return String(n);
}

export async function renderToolsTab(appState) {
  if (appState.activeTool !== "monitor" && monitorInterval) {
    clearInterval(monitorInterval);
    monitorInterval = null;
  }
  const body = document.getElementById("tools-body");
  switch (appState.activeTool) {
    case "recruit":
      renderRecruitTool(body, appState);
      break;
    case "operbox":
      await renderOperBoxTool(body);
      break;
    case "depot":
      await renderDepotTool(body);
      break;
    case "gacha":
      renderGachaTool(body, appState);
      break;
    case "monitor":
      renderMonitorTool(body);
      break;
    case "niuza":
      renderNiuzaTool(body, appState);
      break;
  }
}

function renderRecruitTool(body, appState) {
  const tags = appState.schema?.recruit_tags || [
    "高级资深干员", "资深干员", "新手", "支援机械",
    "近战位", "远程位", "先锋干员", "狙击干员", "医疗干员", "术师干员", "近卫干员", "重装干员", "辅助干员", "特种干员",
    "治疗", "支援", "输出", "群攻", "减速", "生存", "防护", "削弱", "位移", "控场", "爆发", "召唤", "快速复活", "费用回复", "元素",
  ];

  body.innerHTML = `
    <div style="display:flex; flex-direction:column; gap:10px; height:100%;">
      <div style="text-align:center; font-size:12px; color:var(--text-secondary);">
        小提示：本界面公招计算器为独立功能，可点选 Tags 离线计算，或打开游戏公招界面点击「开始识别」。
      </div>
      <div class="col-panel" style="flex:0 0 auto;">
        <div id="recruit-tag-cloud" class="tag-cloud"></div>
      </div>
      <div id="recruit-calc-results" class="col-panel" style="flex:1; overflow-y:auto;">
        <div style="color:var(--text-muted);">请选择 1~5 个公招词条查看保底干员组合...</div>
      </div>
      <div class="col-panel" style="flex:0 0 auto; flex-direction:row; justify-content:space-between; align-items:center; gap:12px;">
        <div style="display:flex; gap:14px; flex-wrap:wrap;">
          <label class="check-row"><input type="checkbox" checked /> 自动选择 3 星 Tags</label>
          <label class="check-row"><input type="checkbox" checked /> 自动选择 4 星 Tags</label>
          <label class="check-row"><input type="checkbox" checked /> 自动选择 5 星 Tags</label>
          <label class="check-row"><input type="checkbox" checked /> 自动选择 6 星 Tags</label>
        </div>
        <div style="display:flex; gap:8px;">
          <button id="btn-recruit-clear" class="btn">清空词条</button>
          <button id="btn-recruit-recognize" class="btn btn-primary" style="min-width:110px;">开始识别</button>
        </div>
      </div>
    </div>
  `;

  const cloud = document.getElementById("recruit-tag-cloud");
  const resBox = document.getElementById("recruit-calc-results");

  const runCalc = async () => {
    if (!selectedRecruitTags.size) {
      resBox.innerHTML = `<div style="color:var(--text-muted);">请选择 1~5 个公招词条查看保底干员组合...</div>`;
      return;
    }
    const resp = await api("/api/tools/recruit/calc", {
      method: "POST",
      body: JSON.stringify({ tags: Array.from(selectedRecruitTags) }),
    });
    const combos = resp.results || [];
    if (!combos.length) {
      resBox.innerHTML = `<div style="color:var(--text-muted);">无匹配组合</div>`;
      return;
    }
    resBox.innerHTML = combos
      .map((c) => {
        const starColor = `var(--star-${Math.min(6, Math.max(1, c.min_rarity))})`;
        const opHtml = c.operators
          .map(
            (o) => `<span style="color:var(--star-${Math.min(6, Math.max(1, o.rarity))}); margin-right:8px;">[${o.rarity}★] ${escapeHtml(o.name)}</span>`
          )
          .join("");
        return `<div style="border-bottom:1px solid #2e2e36; padding:6px 4px;">
          <div style="margin-bottom:3px;"><b style="color:${starColor};">保底 ${c.min_rarity}★</b> · 词条: ${escapeHtml(c.tags.join(" + "))}</div>
          <div style="font-size:12px;">${opHtml}</div>
        </div>`;
      })
      .join("");
  };

  tags.forEach((t) => {
    const chip = document.createElement("button");
    chip.className = `tag-chip ${selectedRecruitTags.has(t) ? "selected" : ""}`;
    chip.textContent = t;
    chip.onclick = () => {
      if (selectedRecruitTags.has(t)) selectedRecruitTags.delete(t);
      else if (selectedRecruitTags.size < 5) selectedRecruitTags.add(t);
      chip.classList.toggle("selected", selectedRecruitTags.has(t));
      runCalc();
    };
    cloud.appendChild(chip);
  });

  document.getElementById("btn-recruit-clear").onclick = () => {
    selectedRecruitTags.clear();
    cloud.querySelectorAll(".tag-chip").forEach((c) => c.classList.remove("selected"));
    runCalc();
  };
  document.getElementById("btn-recruit-recognize").onclick = async () => {
    await api("/api/tools/run", {
      method: "POST",
      body: JSON.stringify({ kind: "recruit_recognize" }),
    });
  };
  runCalc();
}

async function renderOperBoxTool(body) {
  const res = await api("/api/tools/operbox");
  const syncText = res.synced_at ? new Date(res.synced_at).toLocaleString() : "尚未同步";
  const own = res.data?.own_opers || [];

  body.innerHTML = `
    <div style="display:flex; flex-direction:column; gap:8px; height:100%;">
      <div style="text-align:center; font-size:12px; color:var(--text-secondary);">上次同步时间: ${escapeHtml(syncText)} (已拥有 ${own.length} 名干员)</div>
      <div class="depot-grid" id="operbox-grid">
        ${own.length ? own.map((o) => `
          <div class="depot-card">
            <div class="depot-icon" style="color:var(--star-${Math.min(6, Math.max(1, o.rarity || 3))});">${o.rarity}★</div>
            <div class="depot-name">${escapeHtml(o.name)}</div>
            <div style="font-size:11px; color:var(--text-secondary);">精${o.elite} Lv.${o.level} 潜${o.potential}</div>
          </div>
        `).join("") : `<div style="grid-column:1/-1; text-align:center; color:var(--text-muted); padding:40px;">暂无干员识别缓存，请打开游戏干员界面后点击「开始识别」。</div>`}
      </div>
      <div style="display:flex; justify-content:flex-end; gap:8px; padding-top:4px; border-top:1px solid var(--border);">
        <button id="btn-operbox-export" class="btn">导出 JSON</button>
        <button id="btn-operbox-start" class="btn btn-primary">开始识别</button>
      </div>
    </div>
  `;

  document.getElementById("btn-operbox-export").onclick = async () => {
    const blob = new Blob([JSON.stringify(res.data || {}, null, 2)], { type: "application/json" });
    const a = document.createElement("a");
    a.href = URL.createObjectURL(blob);
    a.download = "maa_operbox.json";
    a.click();
    await api("/api/achievements/unlock", { method: "POST", body: JSON.stringify({ id: "OperatorRoster", progress: 1 }) }).catch(() => {});
  };
  document.getElementById("btn-operbox-start").onclick = async () => {
    await api("/api/tools/run", { method: "POST", body: JSON.stringify({ kind: "operbox" }) });
  };
}

async function renderDepotTool(body) {
  const res = await api("/api/tools/depot");
  const syncText = res.synced_at ? new Date(res.synced_at).toLocaleString() : "尚未同步";
  const items = res.items || [];

  body.innerHTML = `
    <div style="display:flex; flex-direction:column; gap:8px; height:100%;">
      <div style="text-align:center; font-size:12px; color:var(--text-secondary);">上次同步时间: ${escapeHtml(syncText)}</div>
      <div style="text-align:center; font-weight:600; color:var(--text-primary);">识别完成</div>
      <div class="depot-grid">
        ${items.length ? items.map((it) => `
          <div class="depot-card">
            <div class="depot-icon">${escapeHtml(it.name.slice(0, 2))}</div>
            <div class="depot-name" title="${escapeHtml(it.name)}">${escapeHtml(it.name)}</div>
            <div class="depot-count">${escapeHtml(formatCompactCount(it.count))}</div>
          </div>
        `).join("") : `<div style="grid-column:1/-1; text-align:center; color:var(--text-muted); padding:40px;">暂无仓库识别缓存，请打开游戏仓库界面后点击「开始识别」。</div>`}
      </div>
      <div style="display:flex; align-items:center; gap:8px; padding-top:6px; border-top:1px solid var(--border);">
        <span style="font-size:12px; color:var(--text-secondary);">导出给:</span>
        <select id="depot-export-format" style="flex:1; max-width:260px;">
          <option value="penguin">企鹅物流刷图规划</option>
          <option value="arktools">明日方舟工具箱</option>
          <option value="arkplanner">ArkPlanner</option>
          <option value="yituliu">明日方舟一图流</option>
          <option value="json">原始 JSON</option>
        </select>
        <button id="btn-depot-export" class="btn">导出</button>
        <div style="flex:1;"></div>
        <button id="btn-depot-start" class="btn btn-primary" style="min-width:120px;">开始识别</button>
      </div>
    </div>
  `;

  document.getElementById("btn-depot-export").onclick = () => {
    const fmt = document.getElementById("depot-export-format").value;
    window.open(`/api/tools/depot/export?format=${encodeURIComponent(fmt)}`, "_blank");
  };
  document.getElementById("btn-depot-start").onclick = async () => {
    await api("/api/tools/run", { method: "POST", body: JSON.stringify({ kind: "depot" }) });
  };
}

function renderGachaTool(body, appState) {
  const pool = appState.schema?.resource_version?.gacha?.pool || "标准寻访";
  body.innerHTML = `
    <div style="display:flex; flex-direction:column; gap:10px; height:100%;">
      <div class="col-panel" style="flex-direction:row; justify-content:space-between; align-items:center;">
        <div>当期卡池: <b>${escapeHtml(pool)}</b></div>
        <div style="display:flex; gap:8px;">
          <button id="btn-sim-1" class="btn">模拟单抽</button>
          <button id="btn-sim-10" class="btn btn-primary">模拟十连</button>
          <button id="btn-real-1" class="btn">游戏内寻访一次</button>
          <button id="btn-real-10" class="btn">游戏内寻访十次</button>
        </div>
      </div>
      <div id="gacha-results" class="col-panel" style="flex:1; overflow-y:auto;">
        <div style="color:var(--text-muted);">点击「模拟十连」测试抽卡概率，或点击「游戏内寻访」调用 MaaCore 实机抽卡。</div>
      </div>
    </div>
  `;

  const simPull = (n) => {
    const ops6 = ["维什戴尔", "玛恩纳", "伊内丝", "逻各斯", "提丰", "史尔特尔", "银灰", "艾雅法拉"];
    const ops5 = ["拉普兰德", "白面鸮", "德克萨斯", "幽灵鲨", "蓝毒", "华法琳"];
    const ops4 = ["桃金娘", "古米", "砾", "调香师", "蛇屠箱"];
    const ops3 = ["克洛丝", "芬", "玫兰莎", "安赛尔", "炎熔"];
    const out = [];
    for (let i = 0; i < n; i++) {
      const r = Math.random();
      if (r < 0.02) out.push({ star: 6, name: ops6[Math.floor(Math.random() * ops6.length)] });
      else if (r < 0.10) out.push({ star: 5, name: ops5[Math.floor(Math.random() * ops5.length)] });
      else if (r < 0.60) out.push({ star: 4, name: ops4[Math.floor(Math.random() * ops4.length)] });
      else out.push({ star: 3, name: ops3[Math.floor(Math.random() * ops3.length)] });
    }
    document.getElementById("gacha-results").innerHTML = `<div class="depot-grid">${out
      .map(
        (o) => `<div class="depot-card" style="border-color:var(--star-${o.star});">
        <div class="depot-icon" style="color:var(--star-${o.star});">${o.star}★</div>
        <div class="depot-count" style="color:var(--star-${o.star});">${escapeHtml(o.name)}</div>
      </div>`
      )
      .join("")}</div>`;
  };

  document.getElementById("btn-sim-1").onclick = () => simPull(1);
  document.getElementById("btn-sim-10").onclick = () => simPull(10);
  document.getElementById("btn-real-1").onclick = () =>
    api("/api/tools/run", { method: "POST", body: JSON.stringify({ kind: "gacha_once" }) });
  document.getElementById("btn-real-10").onclick = () =>
    api("/api/tools/run", { method: "POST", body: JSON.stringify({ kind: "gacha_ten" }) });
}

function renderMonitorTool(body) {
  body.innerHTML = `
    <div style="display:flex; flex-direction:column; gap:8px; height:100%;">
      <div class="col-panel" style="flex-direction:row; justify-content:space-between; align-items:center;">
        <div id="monitor-info" style="font-size:12px; color:var(--text-secondary);">点击画面任意坐标可远控点击 (1280x720 坐标映射)</div>
        <div style="display:flex; gap:6px;">
          <button id="btn-mon-refresh" class="btn btn-sm">立即截图</button>
          <button id="btn-mon-home" class="btn btn-sm">返回主界面</button>
        </div>
      </div>
      <div class="col-panel" style="flex:1; align-items:center; justify-content:center; background:#0d0d10; overflow:hidden;">
        <img id="mon-img" alt="等待连接设备以显示实时画面..." style="max-width:100%; max-height:100%; cursor:crosshair; border-radius:4px;" />
      </div>
    </div>
  `;

  const img = document.getElementById("mon-img");
  const info = document.getElementById("monitor-info");

  const pullFrame = async () => {
    try {
      const f = await api("/api/tools/monitor/frame");
      if (!f.connected) {
        info.textContent = "设备未连接，请先在「设置 -> 连接设置」或「一键长草」连接设备";
        return;
      }
      info.textContent = `实时监控中 · SIMD SAD 帧差: ${f.diff_sad} (${f.changed ? "已刷新" : "静止跳过编码"})`;
      if (f.image_png_base64) {
        img.src = `data:image/png;base64,${f.image_png_base64}`;
      }
    } catch {}
  };

  img.onclick = async (e) => {
    const rect = img.getBoundingClientRect();
    if (!rect.width || !rect.height) return;
    const x = Math.round(((e.clientX - rect.left) / rect.width) * 1280);
    const y = Math.round(((e.clientY - rect.top) / rect.height) * 720);
    await api("/api/tools/monitor/click", { method: "POST", body: JSON.stringify({ x, y }) });
    setTimeout(pullFrame, 250);
  };
  document.getElementById("btn-mon-refresh").onclick = pullFrame;
  document.getElementById("btn-mon-home").onclick = () => api("/api/tools/monitor/back", { method: "POST" });

  pullFrame();
  monitorInterval = setInterval(pullFrame, 1200);
}

function renderNiuzaTool(body, appState) {
  const actName = appState.schema?.resource_version?.activity?.name || "当期活动";
  const items = [
    { cat: "当前活动", id: "act_store", label: `${actName} · 无限池/商店兑换`, kind: "current_activity_store" },
    { cat: "当前活动", id: "act_stage", label: "当前活动刷关", kind: "current_activity_stages" },
    { cat: "常驻活动", id: "secret_front", label: "隐秘战线", kind: "secret_front" },
    { cat: "常驻活动", id: "reclamation", label: "生息演算", kind: "reclamation" },
    { cat: "常驻活动", id: "stronghold", label: "卫戍协议", kind: "stronghold" },
    { cat: "常驻功能", id: "green_cert", label: "绿票商店", kind: "green_cert_store" },
    { cat: "常驻功能", id: "yellow_cert", label: "黄票商店", kind: "yellow_cert_store" },
    { cat: "常驻功能", id: "ra_store", label: "生息演算商店", kind: "reclamation_store" },
    { cat: "常驻功能", id: "raise_pot", label: "自动提升潜能", kind: "auto_raise_potential" },
    { cat: "常驻功能", id: "mat_synth", label: "加工站材料合成", kind: "material_synthesis" },
  ];

  body.innerHTML = `
    <div class="niuza-grid">
      <div class="col-panel">
        <div id="niuza-list" style="flex:1; overflow-y:auto;"></div>
        <button id="btn-niuza-start" class="btn btn-outline-primary link-start-btn" style="margin-top:8px;">Link Start!</button>
      </div>
      <div class="col-panel" id="niuza-detail" style="overflow-y:auto;"></div>
    </div>
  `;

  const listEl = document.getElementById("niuza-list");
  let lastCat = "";
  items.forEach((it) => {
    if (it.cat !== lastCat) {
      lastCat = it.cat;
      const hdr = document.createElement("div");
      hdr.className = "niuza-cat";
      hdr.textContent = it.cat;
      listEl.appendChild(hdr);
    }
    const btn = document.createElement("button");
    btn.className = `niuza-item ${it.id === selectedNiuza ? "active" : ""}`;
    btn.textContent = it.label;
    btn.onclick = () => {
      selectedNiuza = it.id;
      listEl.querySelectorAll(".niuza-item").forEach((b) => b.classList.toggle("active", b === btn));
      renderDetail(it);
    };
    listEl.appendChild(btn);
  });

  const extraParams = {};
  const renderDetail = (item) => {
    const det = document.getElementById("niuza-detail");
    if (item.id === "reclamation") {
      det.innerHTML = `
        <div class="settings-group">
          <div class="settings-group-title">生息演算参数</div>
          <div class="field-row"><label>主题</label>
            <select id="nz-ra-theme">
              <option value="Tales">沙洲遗闻 (Tales)</option>
              <option value="RelaunchAnchor">重启锚点 (RelaunchAnchor)</option>
            </select>
          </div>
          <div class="field-row"><label>模式</label>
            <select id="nz-ra-mode">
              <option value="1">有存档制造刷点数 (1)</option>
              <option value="0">无存档刷点数 (0)</option>
              <option value="16">RA-1 (16)</option>
              <option value="48">RA-4 (48)</option>
              <option value="32">RA-15 (32)</option>
            </select>
          </div>
          <div class="field-row"><label>制造物品</label><input id="nz-ra-tools" type="text" value="荧光棒" /></div>
          <div class="field-row"><label>最大轮数</label><input id="nz-ra-batches" type="number" value="16" /></div>
        </div>
      `;
    } else if (item.id === "stronghold") {
      det.innerHTML = `
        <div class="settings-group">
          <div class="settings-group-title">卫戍协议参数</div>
          <div class="field-row"><label>模式</label>
            <select id="nz-sh-mode">
              <option value="badge">刷角标 (完整通关)</option>
              <option value="score">刷分 (速通)</option>
            </select>
          </div>
          <div class="field-row"><label>目标次数</label><input id="nz-sh-target" type="number" value="3" /></div>
          <div class="field-row"><label>目标胜场</label><input id="nz-sh-runs" type="number" value="60" /></div>
        </div>
      `;
    } else if (item.id === "secret_front") {
      det.innerHTML = `
        <div class="settings-group">
          <div class="settings-group-title">隐秘战线参数</div>
          <div class="field-row"><label>目标结局</label>
            <select id="nz-sf-ending">
              <option value="EndingA">结局 A</option>
              <option value="EndingB">结局 B</option>
              <option value="EndingC">结局 C</option>
              <option value="EndingD">结局 D</option>
              <option value="EndingE">结局 E</option>
            </select>
          </div>
        </div>
      `;
    } else {
      det.innerHTML = `
        <div class="settings-group">
          <div class="settings-group-title">${escapeHtml(item.label)}</div>
          <div style="color:var(--text-secondary);">请切换游戏到对应模块入口页面，然后点击左下角「Link Start!」即可自动运行。</div>
        </div>
      `;
    }
  };

  const activeItem = items.find((i) => i.id === selectedNiuza) || items[0];
  renderDetail(activeItem);

  document.getElementById("btn-niuza-start").onclick = async () => {
    const cur = items.find((i) => i.id === selectedNiuza) || items[0];
    let params = { ...extraParams };
    if (cur.id === "reclamation") {
      params = {
        theme: document.getElementById("nz-ra-theme")?.value || "Tales",
        mode: Number(document.getElementById("nz-ra-mode")?.value ?? 1),
        tools_to_craft: (document.getElementById("nz-ra-tools")?.value || "荧光棒").split(";"),
        num_craft_batches: Number(document.getElementById("nz-ra-batches")?.value || 16),
      };
    } else if (cur.id === "stronghold") {
      params = {
        mode: document.getElementById("nz-sh-mode")?.value || "badge",
        theme: "Regulation",
        target: Number(document.getElementById("nz-sh-target")?.value || 3),
        runs: Number(document.getElementById("nz-sh-runs")?.value || 60),
        attempts: 0,
      };
    } else if (cur.id === "secret_front") {
      params = { ending: document.getElementById("nz-sf-ending")?.value || "EndingA" };
    }
    await api("/api/tools/run", {
      method: "POST",
      body: JSON.stringify({ kind: cur.kind, params }),
    });
  };
}

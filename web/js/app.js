import { renderTaskForm } from "./task_forms.js";
import { openReportModal } from "./report_modal.js";
import { renderToolsTab } from "./tools.js";
import { renderSettingsTab } from "./settings.js";

export const state = {
  status: null,
  schema: null,
  profile: null,
  selectedTaskIndex: 0,
  taskConfigMode: "basic", // "basic" | "advanced"
  activeTab: "link-start",
  activeTool: "recruit",
  activeSettingsSection: "timer",
  copilotSubTab: "regular",
  multiCopilots: [],
  liveInline: false,
  liveTimer: null,
};

export async function api(path, opts = {}) {
  const res = await fetch(path, {
    headers: opts.body instanceof FormData ? {} : { "Content-Type": "application/json" },
    ...opts,
  });
  const text = await res.text();
  let data = null;
  try {
    data = JSON.parse(text);
  } catch {
    data = text;
  }
  if (!res.ok) {
    throw new Error(data?.error || `HTTP ${res.status}`);
  }
  return data;
}

export async function saveProfile() {
  if (!state.profile) return;
  await api("/api/profiles/active", {
    method: "PUT",
    body: JSON.stringify(state.profile),
  });
  updateTitlebar();
}

export function updateTitlebar() {
  const st = state.status || {};
  const sc = state.schema || {};
  const p = state.profile || {};
  const coreVer = st.core_version || "v6.x";
  const actName = sc.resource_version?.activity?.name || "明日方舟";
  const preset = p.connection?.preset || st.preset || "General";
  const addr = p.connection?.address || st.address || "";
  const portMatch = addr.match(/:(\d+)$/);
  const portStr = portMatch ? ` (${portMatch[1]})` : addr ? ` (${addr})` : "";
  const clientId = p.run?.client_type || st.client_type || "Official";
  const clientLabel =
    (sc.client_types || []).find((c) => c.id === clientId)?.label || clientId;

  document.getElementById("titlebar-text").textContent =
    `MAA - ${coreVer} - ${actName} - ${preset}${portStr} - ${clientLabel}`;

  const simdTier = st.simd?.active_tier || "Scalar";
  const simdEl = document.getElementById("simd-badge");
  if (simdEl) simdEl.textContent = `SIMD: ${simdTier}`;

  const dot = document.getElementById("conn-dot");
  const ctext = document.getElementById("conn-text");
  if (st.running) {
    dot.className = "dot run";
    ctext.textContent = st.runtime?.active_task_name ? `运行中: ${st.runtime.active_task_name}` : "运行中";
  } else if (st.connected) {
    dot.className = "dot ok";
    ctext.textContent = "已连接";
  } else {
    dot.className = "dot";
    ctext.textContent = "未连接";
  }

  const startBtn = document.getElementById("btn-link-start");
  if (startBtn) {
    if (st.running) {
      startBtn.textContent = "停止";
      startBtn.className = "btn btn-danger link-start-btn";
    } else {
      startBtn.textContent = "Link Start!";
      startBtn.className = "btn btn-outline-primary link-start-btn";
    }
  }

  const overlay = document.getElementById("bg-overlay");
  if (overlay) {
    const bg = p.gui?.background_image || "";
    overlay.style.backgroundImage = bg ? `url('${bg}')` : "none";
    overlay.style.opacity = String(p.gui?.background_opacity ?? 0.25);
    overlay.style.filter = p.gui?.background_blur ? `blur(${p.gui.background_blur}px)` : "none";
  }
}

export function renderTaskList() {
  const container = document.getElementById("task-list");
  const tasks = state.profile?.tasks || [];
  container.innerHTML = "";

  tasks.forEach((task, idx) => {
    const row = document.createElement("div");
    row.className = `task-item ${idx === state.selectedTaskIndex ? "active" : ""}`;

    const left = document.createElement("div");
    left.className = "task-item-left";
    const chk = document.createElement("input");
    chk.type = "checkbox";
    chk.checked = !!task.enabled;
    chk.addEventListener("change", async (e) => {
      e.stopPropagation();
      task.enabled = chk.checked;
      await saveProfile();
    });
    const name = document.createElement("span");
    name.className = "task-item-name";
    name.textContent = task.name;
    left.append(chk, name);
    left.addEventListener("click", (e) => {
      if (e.target === chk) return;
      state.selectedTaskIndex = idx;
      renderTaskList();
      renderActiveTaskForm();
    });

    const actions = document.createElement("div");
    actions.className = "task-item-actions";

    const catalogEntry = (state.schema?.task_catalog || []).find((c) => c.type === task.task_type);
    if (catalogEntry?.repeatable || tasks.length > 1) {
      if (catalogEntry?.repeatable) {
        const dupBtn = document.createElement("button");
        dupBtn.className = "icon-btn";
        dupBtn.title = "复制任务";
        dupBtn.textContent = "+";
        dupBtn.addEventListener("click", async (e) => {
          e.stopPropagation();
          const clone = structuredClone(task);
          clone.id = `${task.task_type.toLowerCase()}_${Date.now()}`;
          tasks.splice(idx + 1, 0, clone);
          state.selectedTaskIndex = idx + 1;
          await saveProfile();
          renderTaskList();
          renderActiveTaskForm();
        });
        actions.appendChild(dupBtn);
      }
      if (idx > 0) {
        const upBtn = document.createElement("button");
        upBtn.className = "icon-btn";
        upBtn.title = "上移";
        upBtn.textContent = "↑";
        upBtn.addEventListener("click", async (e) => {
          e.stopPropagation();
          [tasks[idx - 1], tasks[idx]] = [tasks[idx], tasks[idx - 1]];
          state.selectedTaskIndex = idx - 1;
          await saveProfile();
          renderTaskList();
        });
        actions.appendChild(upBtn);
      }
      const delBtn = document.createElement("button");
      delBtn.className = "icon-btn";
      delBtn.title = "删除";
      delBtn.textContent = "🗑";
      delBtn.addEventListener("click", async (e) => {
        e.stopPropagation();
        tasks.splice(idx, 1);
        state.selectedTaskIndex = Math.max(0, Math.min(state.selectedTaskIndex, tasks.length - 1));
        await saveProfile();
        renderTaskList();
        renderActiveTaskForm();
      });
      actions.appendChild(delBtn);
    }

    const gear = document.createElement("button");
    gear.className = `icon-btn ${idx === state.selectedTaskIndex ? "gear-active" : ""}`;
    gear.textContent = "⚙";
    gear.title = "配置任务";
    gear.addEventListener("click", (e) => {
      e.stopPropagation();
      state.selectedTaskIndex = idx;
      renderTaskList();
      renderActiveTaskForm();
    });
    actions.appendChild(gear);

    row.append(left, actions);
    container.appendChild(row);
  });

  const addSel = document.getElementById("add-task-select");
  if (addSel && state.schema?.task_catalog) {
    addSel.innerHTML = state.schema.task_catalog
      .map((t) => `<option value="${t.type}">${t.label}</option>`)
      .join("");
  }

  const afterSel = document.getElementById("after-completed-select");
  if (afterSel && state.profile?.run) {
    afterSel.value = state.profile.run.after_completed_action || "none";
  }
}

export function renderActiveTaskForm() {
  const panel = document.getElementById("task-config-panel");
  const tasks = state.profile?.tasks || [];
  const task = tasks[state.selectedTaskIndex];
  if (!task) {
    panel.innerHTML = `<div style="color:var(--text-muted); padding:12px;">请从左侧添加或选择一个任务</div>`;
    return;
  }
  renderTaskForm(panel, task, state.taskConfigMode, state);
}

export function renderTodayTips() {
  const el = document.getElementById("today-tips-content");
  const tips = state.schema?.today_tips;
  if (!tips) return;
  el.innerHTML = (tips.recommended_lines || [])
    .map((line) => `<div class="tips-line">${escapeHtml(line)}</div>`)
    .join("");
}

export function appendLogEntry(entry) {
  const stream = document.getElementById("log-stream");
  if (!stream) return;
  const div = document.createElement("div");
  div.className = `log-line log-${entry.level || "info"}`;
  div.innerHTML = `<span class="log-ts">[${escapeHtml(entry.timestamp || "")}]</span>${escapeHtml(entry.message || "")}`;
  stream.appendChild(div);
  if (stream.children.length > 400) {
    stream.removeChild(stream.firstChild);
  }
  stream.scrollTop = stream.scrollHeight;
}

export function escapeHtml(str) {
  return String(str)
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");
}

function connectWebSocket() {
  const proto = location.protocol === "https:" ? "wss:" : "ws:";
  const ws = new WebSocket(`${proto}//${location.host}/ws/events`);
  ws.onmessage = async (ev) => {
    try {
      const msg = JSON.parse(ev.data);
      if (msg.type === "init") {
        const stream = document.getElementById("log-stream");
        stream.innerHTML = "";
        (msg.logs || []).forEach(appendLogEntry);
      } else if (msg.type === "log") {
        appendLogEntry(msg.entry);
      } else if (msg.type === "status_changed") {
        state.status = await api("/api/status");
        updateTitlebar();
      } else if (msg.type === "ui_schema_updated") {
        state.schema = await api("/api/ui-schema");
        renderTodayTips();
        renderTaskList();
        renderActiveTaskForm();
        updateTitlebar();
      } else if (msg.type === "profile_updated") {
        state.profile = msg.data;
        renderTaskList();
        renderActiveTaskForm();
        updateTitlebar();
      }
    } catch {
      // ignore malformed ws frame
    }
  };
  ws.onclose = () => {
    setTimeout(connectWebSocket, 3000);
  };
}

function setupTopNavigation() {
  document.querySelectorAll("#top-tabs .top-tab").forEach((btn) => {
    btn.addEventListener("click", () => {
      const tab = btn.dataset.tab;
      state.activeTab = tab;
      document.querySelectorAll("#top-tabs .top-tab").forEach((b) => b.classList.toggle("active", b === btn));
      document.querySelectorAll(".tab-pane").forEach((p) => p.classList.toggle("active", p.id === `tab-${tab}`));
      if (tab === "tools") renderToolsTab(state);
      if (tab === "settings") renderSettingsTab(state);
    });
  });

  document.querySelectorAll("#tools-subtabs .tools-subtab").forEach((btn) => {
    btn.addEventListener("click", () => {
      state.activeTool = btn.dataset.tool;
      document.querySelectorAll("#tools-subtabs .tools-subtab").forEach((b) => b.classList.toggle("active", b === btn));
      renderToolsTab(state);
    });
  });
}

function setupLinkStartActions() {
  document.getElementById("btn-mode-basic").addEventListener("click", () => {
    state.taskConfigMode = "basic";
    document.getElementById("btn-mode-basic").classList.add("active");
    document.getElementById("btn-mode-adv").classList.remove("active");
    renderActiveTaskForm();
  });
  document.getElementById("btn-mode-adv").addEventListener("click", () => {
    state.taskConfigMode = "advanced";
    document.getElementById("btn-mode-adv").classList.add("active");
    document.getElementById("btn-mode-basic").classList.remove("active");
    renderActiveTaskForm();
  });

  document.getElementById("btn-select-all").addEventListener("click", async () => {
    (state.profile?.tasks || []).forEach((t) => (t.enabled = true));
    await saveProfile();
    renderTaskList();
  });
  document.getElementById("btn-clear-all").addEventListener("click", async () => {
    (state.profile?.tasks || []).forEach((t) => (t.enabled = false));
    await saveProfile();
    renderTaskList();
  });

  document.getElementById("btn-add-task").addEventListener("click", async () => {
    const type = document.getElementById("add-task-select").value;
    const cat = (state.schema?.task_catalog || []).find((c) => c.type === type);
    if (!cat) return;
    state.profile.tasks.push({
      id: `${type.toLowerCase()}_${Date.now()}`,
      task_type: type,
      name: cat.label,
      enabled: true,
      config: {},
    });
    state.selectedTaskIndex = state.profile.tasks.length - 1;
    await saveProfile();
    renderTaskList();
    renderActiveTaskForm();
  });

  document.getElementById("after-completed-select").addEventListener("change", async (e) => {
    state.profile.run.after_completed_action = e.target.value;
    await saveProfile();
  });

  document.getElementById("btn-link-start").addEventListener("click", async () => {
    if (state.status?.running) {
      await api("/api/tasks/stop", { method: "POST" });
    } else {
      await api("/api/tasks/start", { method: "POST", body: JSON.stringify({}) });
    }
    state.status = await api("/api/status");
    updateTitlebar();
  });

  document.getElementById("btn-open-report").addEventListener("click", () => openReportModal(state));
  document.getElementById("btn-clear-logs").addEventListener("click", async () => {
    await api("/api/logs", { method: "DELETE" });
    document.getElementById("log-stream").innerHTML = "";
  });

  document.getElementById("btn-toggle-live").addEventListener("click", () => {
    state.liveInline = !state.liveInline;
    const box = document.getElementById("live-screen-inline");
    box.style.display = state.liveInline ? "block" : "none";
    if (state.liveInline) {
      const refresh = async () => {
        if (!state.liveInline) return;
        try {
          const f = await api("/api/tools/monitor/frame");
          if (f.image_png_base64) {
            document.getElementById("live-screen-inline-img").src = `data:image/png;base64,${f.image_png_base64}`;
          }
        } catch {}
        if (state.liveInline) state.liveTimer = setTimeout(refresh, 900);
      };
      refresh();
    } else if (state.liveTimer) {
      clearTimeout(state.liveTimer);
    }
  });
}

function setupCopilotTab() {
  document.querySelectorAll("#copilot-subtabs .subtab-btn").forEach((btn) => {
    btn.addEventListener("click", () => {
      state.copilotSubTab = btn.dataset.sub;
      document.querySelectorAll("#copilot-subtabs .subtab-btn").forEach((b) => b.classList.toggle("active", b === btn));
      document.getElementById("copilot-options-regular").style.display =
        state.copilotSubTab === "regular" || state.copilotSubTab === "other" ? "flex" : "none";
      document.getElementById("copilot-prts-search").style.display =
        state.copilotSubTab === "paradox" || state.copilotSubTab === "regular" ? "block" : "none";
    });
  });

  document.getElementById("cp-multi-mode").addEventListener("change", (e) => {
    document.getElementById("copilot-multi-box").style.display = e.target.checked ? "block" : "none";
  });

  const renderMulti = () => {
    const box = document.getElementById("cp-multi-list");
    box.innerHTML = "";
    state.multiCopilots.forEach((item, idx) => {
      const row = document.createElement("div");
      row.className = "field-row";
      row.innerHTML = `<span style="font-size:12px; overflow:hidden; text-overflow:ellipsis;">${escapeHtml(item.source)}</span>`;
      const rm = document.createElement("button");
      rm.className = "icon-btn";
      rm.textContent = "✕";
      rm.onclick = () => {
        state.multiCopilots.splice(idx, 1);
        renderMulti();
      };
      row.appendChild(rm);
      box.appendChild(row);
    });
  };

  document.getElementById("btn-cp-add-multi").addEventListener("click", () => {
    const src = document.getElementById("copilot-source-input").value.trim();
    if (!src) return;
    state.multiCopilots.push({
      source: src,
      nav_name_override: null,
      is_raid: document.getElementById("cp-raid").checked,
    });
    renderMulti();
  });

  document.getElementById("btn-copilot-resolve").addEventListener("click", async () => {
    const src = document.getElementById("copilot-source-input").value.trim();
    const prev = document.getElementById("copilot-preview");
    try {
      const res = await api("/api/copilot/resolve", {
        method: "POST",
        body: JSON.stringify({ source: src }),
      });
      const d = res.data;
      prev.style.display = "block";
      prev.innerHTML = `<div><b>${escapeHtml(d.title)}</b> (${escapeHtml(d.stage_name)})</div>
        <div style="margin-top:4px; white-space:pre-wrap;">${escapeHtml(d.doc_details || "无描述")}</div>`;
    } catch (e) {
      prev.style.display = "block";
      prev.innerHTML = `<span style="color:var(--log-error);">${escapeHtml(e.message)}</span>`;
    }
  });

  document.getElementById("copilot-file-input").addEventListener("change", async (e) => {
    const file = e.target.files?.[0];
    if (!file) return;
    const fd = new FormData();
    fd.append("file", file);
    const res = await api("/api/copilot/upload", { method: "POST", body: fd });
    document.getElementById("copilot-source-input").value = res.data.saved_path;
  });

  document.getElementById("btn-cp-search").addEventListener("click", async () => {
    const kw = document.getElementById("cp-search-kw").value.trim();
    const box = document.getElementById("cp-search-results");
    box.innerHTML = "搜索中...";
    try {
      const res = await api(`/api/copilot/query?q=${encodeURIComponent(kw)}`);
      const list = res?.data?.data || [];
      box.innerHTML = "";
      list.slice(0, 15).forEach((item) => {
        const b = document.createElement("button");
        b.className = "niuza-item";
        b.textContent = `prts://${item.id} · ${item.views || 0}浏览`;
        b.onclick = () => {
          document.getElementById("copilot-source-input").value = `prts://${item.id}`;
        };
        box.appendChild(b);
      });
      if (!list.length) box.textContent = "未找到匹配作业";
    } catch (e) {
      box.textContent = `查询失败: ${e.message}`;
    }
  });

  document.getElementById("btn-copilot-start").addEventListener("click", async () => {
    const payload = {
      mode: state.copilotSubTab,
      source: document.getElementById("copilot-source-input").value.trim(),
      multi_mode: document.getElementById("cp-multi-mode").checked,
      copilot_list: state.multiCopilots,
      loop_times: Number(document.getElementById("cp-loop-times").value) || 1,
      use_sanity_potion: document.getElementById("cp-sanity-potion").checked,
      formation: document.getElementById("cp-formation").checked,
      formation_index: 0,
      add_trust: document.getElementById("cp-add-trust").checked,
      ignore_requirements: document.getElementById("cp-ignore-req").checked,
      support_unit_usage: Number(document.getElementById("cp-support-usage").value) || 0,
      support_unit_name: "",
      raid_mode: document.getElementById("cp-raid").checked,
    };
    await api("/api/copilot/start", { method: "POST", body: JSON.stringify(payload) });
  });
}

function setupHotkeys() {
  window.addEventListener("keydown", async (e) => {
    if (e.ctrlKey && e.shiftKey && e.altKey && e.key.toLowerCase() === "l") {
      e.preventDefault();
      await api("/api/achievements/unlock", {
        method: "POST",
        body: JSON.stringify({ id: "HotkeyMagician", progress: 1 }),
      }).catch(() => {});
      document.getElementById("btn-link-start").click();
    }
  });
}

async function init() {
  setupTopNavigation();
  setupLinkStartActions();
  setupCopilotTab();
  setupHotkeys();

  const [status, schema, profile] = await Promise.all([
    api("/api/status"),
    api("/api/ui-schema"),
    api("/api/profiles/active"),
  ]);
  state.status = status;
  state.schema = schema;
  state.profile = profile;

  updateTitlebar();
  renderTaskList();
  renderActiveTaskForm();
  renderTodayTips();
  connectWebSocket();

  setInterval(async () => {
    try {
      state.status = await api("/api/status");
      updateTitlebar();
    } catch {}
  }, 5000);
}

init().catch((err) => {
  console.error("MAA-Web init failed:", err);
  document.getElementById("titlebar-text").textContent = `MAA-Web 初始化错误: ${err.message}`;
});

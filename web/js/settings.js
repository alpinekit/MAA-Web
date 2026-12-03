import { api, saveProfile, escapeHtml, updateTitlebar } from "./app.js";

const BASIC_SECTIONS = [
  { id: "timer", label: "定时执行" },
  { id: "run", label: "运行设置" },
  { id: "connection", label: "连接设置" },
  { id: "startup", label: "启动设置" },
  { id: "gui", label: "界面设置" },
  { id: "notification", label: "通知设置" },
  { id: "achievement", label: "成就设置" },
  { id: "update", label: "更新设置" },
  { id: "feedback", label: "问题反馈" },
  { id: "about", label: "关于我们" },
];

const ADV_SECTIONS = [
  { id: "profiles", label: "切换配置" },
  { id: "performance", label: "性能设置" },
  { id: "remote", label: "远程控制" },
  { id: "hotkey", label: "热键设置" },
  { id: "thirdparty", label: "三方服务" },
];

function debouncedSave() {
  clearTimeout(debouncedSave._t);
  debouncedSave._t = setTimeout(() => {
    saveProfile().catch(() => {});
  }, 200);
}

export async function renderSettingsTab(appState) {
  const advChk = document.getElementById("chk-show-advanced");
  advChk.checked = !!appState.profile?.gui?.show_advanced_settings;
  advChk.onchange = async () => {
    appState.profile.gui.show_advanced_settings = advChk.checked;
    await saveProfile();
    renderNav(appState);
  };

  renderNav(appState);
  await renderSection(appState);
}

function renderNav(appState) {
  const nav = document.getElementById("settings-nav");
  const showAdv = !!appState.profile?.gui?.show_advanced_settings;
  const list = showAdv ? [...BASIC_SECTIONS, ...ADV_SECTIONS] : BASIC_SECTIONS;

  if (!list.some((s) => s.id === appState.activeSettingsSection)) {
    appState.activeSettingsSection = "timer";
  }

  nav.innerHTML = "";
  list.forEach((sec) => {
    const btn = document.createElement("button");
    btn.className = `settings-nav-btn ${sec.id === appState.activeSettingsSection ? "active" : ""}`;
    btn.textContent = sec.label;
    btn.onclick = () => {
      appState.activeSettingsSection = sec.id;
      renderNav(appState);
      renderSection(appState);
    };
    nav.appendChild(btn);
  });
}

async function renderSection(appState) {
  const box = document.getElementById("settings-content");
  const p = appState.profile;
  const sc = appState.schema || {};

  switch (appState.activeSettingsSection) {
    case "timer": {
      const slots = p.timer.slots || [];
      box.innerHTML = `
        <div class="settings-group">
          <div class="settings-group-title">定时执行</div>
          <label class="check-row"><input type="checkbox" id="tm-auto" ${p.timer.auto_start_maa ? "checked" : ""} /> 定时启用时开启任务调度</label>
          <label class="check-row"><input type="checkbox" id="tm-force" ${p.timer.force_run_on_timer ? "checked" : ""} /> 强制定时启动 (若运行中则中断重启)</label>
          <label class="check-row"><input type="checkbox" id="tm-notify" ${p.timer.notify_before_run ? "checked" : ""} /> 定时执行前发送系统通知</label>
          <label class="check-row"><input type="checkbox" id="tm-custom-prof" ${p.timer.custom_profile_per_slot ? "checked" : ""} /> 自定义配置选择</label>
          <div class="timer-grid" id="tm-slots"></div>
        </div>
      `;
      document.getElementById("tm-auto").onchange = (e) => { p.timer.auto_start_maa = e.target.checked; debouncedSave(); };
      document.getElementById("tm-force").onchange = (e) => { p.timer.force_run_on_timer = e.target.checked; debouncedSave(); };
      document.getElementById("tm-notify").onchange = (e) => { p.timer.notify_before_run = e.target.checked; debouncedSave(); };
      document.getElementById("tm-custom-prof").onchange = (e) => { p.timer.custom_profile_per_slot = e.target.checked; debouncedSave(); };

      const grid = document.getElementById("tm-slots");
      slots.forEach((slot) => {
        const row = document.createElement("div");
        row.className = "field-row";
        row.innerHTML = `
          <label class="check-row"><input type="checkbox" ${slot.enabled ? "checked" : ""} /> 定时 ${slot.id}</label>
          <input type="time" value="${escapeHtml(slot.time)}" style="max-width:110px;" />
        `;
        row.querySelector("input[type=checkbox]").onchange = (e) => { slot.enabled = e.target.checked; debouncedSave(); };
        row.querySelector("input[type=time]").onchange = (e) => { slot.time = e.target.value; debouncedSave(); };
        grid.appendChild(row);
      });
      break;
    }

    case "run": {
      const clientOpts = (sc.client_types || [])
        .map((c) => `<option value="${escapeHtml(c.id)}" ${p.run.client_type === c.id ? "selected" : ""}>${escapeHtml(c.label)}</option>`)
        .join("");
      box.innerHTML = `
        <div class="settings-group">
          <div class="settings-group-title">运行设置</div>
          <div class="stack-field" style="margin-bottom:8px;">
            <label>客户端类型</label>
            <select id="run-client">${clientOpts}</select>
          </div>
          <label class="check-row"><input type="checkbox" id="run-afk" ${p.run.afk_mode ? "checked" : ""} /> 熄火模式 (自动战斗相关)</label>
          <div class="stack-field" style="margin-top:6px;">
            <label>开始前脚本</label>
            <input type="text" id="run-pre" value="${escapeHtml(p.run.pre_run_script)}" placeholder="可选 shell 命令" />
          </div>
          <div class="stack-field" style="margin-top:6px;">
            <label>结束后脚本</label>
            <input type="text" id="run-post" value="${escapeHtml(p.run.post_run_script)}" placeholder="可选 shell 命令" />
          </div>
          <label class="check-row" style="margin-top:6px;"><input type="checkbox" id="run-lim" ${p.run.limit_max_run_time ? "checked" : ""} /> 限制单次运行时长 (分钟)</label>
          <input type="number" id="run-lim-min" value="${p.run.max_run_minutes}" min="5" max="1440" />
        </div>
      `;
      document.getElementById("run-client").onchange = (e) => { p.run.client_type = e.target.value; debouncedSave(); };
      document.getElementById("run-afk").onchange = (e) => { p.run.afk_mode = e.target.checked; debouncedSave(); };
      document.getElementById("run-pre").oninput = (e) => { p.run.pre_run_script = e.target.value; debouncedSave(); };
      document.getElementById("run-post").oninput = (e) => { p.run.post_run_script = e.target.value; debouncedSave(); };
      document.getElementById("run-lim").onchange = (e) => { p.run.limit_max_run_time = e.target.checked; debouncedSave(); };
      document.getElementById("run-lim-min").oninput = (e) => { p.run.max_run_minutes = Number(e.target.value) || 120; debouncedSave(); };
      break;
    }

    case "connection": {
      const presetOpts = (sc.connection_presets || [])
        .map((c) => `<option value="${escapeHtml(c.id)}" ${p.connection.preset === c.id ? "selected" : ""}>${escapeHtml(c.label || c.id)}</option>`)
        .join("");
      const touchOpts = (sc.touch_modes || [])
        .map((m) => `<option value="${escapeHtml(m.id)}" ${p.connection.touch_mode === m.id ? "selected" : ""}>${escapeHtml(m.label)}</option>`)
        .join("");

      box.innerHTML = `
        <div class="settings-group">
          <div class="settings-group-title">连接设置 (向下兼容原生 MAA & 容器宿主机网络)</div>
          <label class="check-row"><input type="checkbox" id="conn-auto" ${p.connection.auto_connect ? "checked" : ""} /> 自动检测连接</label>
          <div class="field-row"><label>连接配置</label><select id="conn-preset">${presetOpts}</select></div>
          <div class="field-row"><label>连接地址</label><input type="text" id="conn-addr" value="${escapeHtml(p.connection.address)}" /></div>
          <div class="field-row"><label>ADB 路径</label><input type="text" id="conn-adb" value="${escapeHtml(p.connection.adb_path)}" /></div>
          <label class="check-row"><input type="checkbox" id="conn-mumu" ${p.connection.mumu_extras_enabled ? "checked" : ""} /> 启用 MuMu 触控增强</label>
          <div class="field-row"><label>MuMu 安装路径</label><input type="text" id="conn-mumu-path" value="${escapeHtml(p.connection.mumu_install_path)}" /></div>
          <div class="field-row"><label>触控模式</label><select id="conn-touch">${touchOpts}</select></div>
          <label class="check-row"><input type="checkbox" id="conn-adblite" ${p.connection.adb_lite_enabled ? "checked" : ""} /> 使用 ADB Lite</label>
          <label class="check-row"><input type="checkbox" id="conn-killadb" ${p.connection.kill_adb_on_exit ? "checked" : ""} /> 退出时关闭 ADB 进程</label>
          <label class="check-row"><input type="checkbox" id="conn-pause" ${p.connection.deployment_with_pause ? "checked" : ""} /> 下干员时暂停</label>
          <div style="display:flex; gap:8px; margin-top:10px; flex-wrap:wrap;">
            <button id="btn-conn-scan" class="btn">扫描宿主机/容器 ADB</button>
            <button id="btn-conn-connect" class="btn btn-primary">连接测试</button>
            <button id="btn-conn-screencap" class="btn">截图测试</button>
          </div>
          <div id="conn-test-out" style="margin-top:8px; font-size:12px; color:var(--text-secondary);"></div>
        </div>
      `;
      document.getElementById("conn-auto").onchange = (e) => { p.connection.auto_connect = e.target.checked; debouncedSave(); };
      document.getElementById("conn-preset").onchange = (e) => { p.connection.preset = e.target.value; debouncedSave(); };
      document.getElementById("conn-addr").oninput = (e) => { p.connection.address = e.target.value; debouncedSave(); };
      document.getElementById("conn-adb").oninput = (e) => { p.connection.adb_path = e.target.value; debouncedSave(); };
      document.getElementById("conn-mumu").onchange = (e) => { p.connection.mumu_extras_enabled = e.target.checked; debouncedSave(); };
      document.getElementById("conn-mumu-path").oninput = (e) => { p.connection.mumu_install_path = e.target.value; debouncedSave(); };
      document.getElementById("conn-touch").onchange = (e) => { p.connection.touch_mode = e.target.value; debouncedSave(); };
      document.getElementById("conn-adblite").onchange = (e) => { p.connection.adb_lite_enabled = e.target.checked; debouncedSave(); };
      document.getElementById("conn-killadb").onchange = (e) => { p.connection.kill_adb_on_exit = e.target.checked; debouncedSave(); };
      document.getElementById("conn-pause").onchange = (e) => { p.connection.deployment_with_pause = e.target.checked; debouncedSave(); };

      const out = document.getElementById("conn-test-out");
      document.getElementById("btn-conn-scan").onclick = async () => {
        const res = await api("/api/connection/scan");
        const devs = res.devices || [];
        out.innerHTML = devs.length
          ? `检测到设备: ${devs.map((d) => `<button class="btn btn-sm pick-dev" data-addr="${escapeHtml(d.address)}">${escapeHtml(d.address)} (${escapeHtml(d.state)})</button>`).join(" ")}`
          : "未扫描到在线 ADB 设备（若在容器内请确认已启用 --network host）";
        out.querySelectorAll(".pick-dev").forEach((b) => {
          b.onclick = () => {
            p.connection.address = b.dataset.addr;
            document.getElementById("conn-addr").value = p.connection.address;
            debouncedSave();
          };
        });
      };
      document.getElementById("btn-conn-connect").onclick = async () => {
        await saveProfile();
        const res = await api("/api/connection/connect", { method: "POST" });
        out.textContent = res.message;
      };
      document.getElementById("btn-conn-screencap").onclick = async () => {
        const res = await api("/api/connection/screencap-test", { method: "POST" });
        out.innerHTML = `<div>${escapeHtml(res.message)}</div>` +
          (res.preview_png_base64 ? `<img src="data:image/png;base64,${res.preview_png_base64}" style="max-width:260px; margin-top:6px; border-radius:4px;" />` : "");
        if (res.connected) {
          await api("/api/achievements/unlock", { method: "POST", body: JSON.stringify({ id: "ConnectionTester", progress: 1 }) }).catch(() => {});
        }
      };
      break;
    }

    case "startup": {
      box.innerHTML = `
        <div class="settings-group">
          <div class="settings-group-title">启动设置</div>
          <div style="color:var(--text-secondary);">Docker 容器模式下随容器入口自动启动 MAA-Web 控制台与内置定时调度器。</div>
          <div style="margin-top:8px;">当前端口绑定: <code>8090</code> (Host Network Compatible)</div>
        </div>
      `;
      break;
    }

    case "gui": {
      box.innerHTML = `
        <div class="settings-group">
          <div class="settings-group-title">界面设置</div>
          <div class="field-row"><label>主题</label>
            <select id="gui-theme"><option value="Dark" selected>深色 (MAA 原生暗黑)</option></select>
          </div>
          <div class="stack-field" style="margin-top:6px;"><label>背景图片 URL</label>
            <input type="text" id="gui-bg" value="${escapeHtml(p.gui.background_image)}" placeholder="留空使用默认纯黑背景" />
          </div>
          <div class="field-row" style="margin-top:6px;"><label>背景不透明度 (0~1)</label>
            <input type="number" id="gui-op" step="0.05" min="0" max="1" value="${p.gui.background_opacity}" />
          </div>
          <div class="field-row"><label>背景模糊半径 (px)</label>
            <input type="number" id="gui-blur" min="0" max="40" value="${p.gui.background_blur}" />
          </div>
        </div>
      `;
      document.getElementById("gui-bg").oninput = (e) => { p.gui.background_image = e.target.value; updateTitlebar(); debouncedSave(); };
      document.getElementById("gui-op").oninput = (e) => { p.gui.background_opacity = Number(e.target.value) || 0.25; updateTitlebar(); debouncedSave(); };
      document.getElementById("gui-blur").oninput = (e) => { p.gui.background_blur = Number(e.target.value) || 0; updateTitlebar(); debouncedSave(); };
      break;
    }

    case "notification": {
      const channelsHtml = (p.notification.channels || [])
        .map(
          (ch, idx) => `<div style="border-top:1px solid var(--border); padding-top:8px; margin-top:8px;">
            <label class="check-row"><input type="checkbox" class="notif-chk" data-idx="${idx}" ${ch.enabled ? "checked" : ""} /> <b>${escapeHtml(ch.id)}</b></label>
            <div style="display:grid; grid-template-columns:1fr 1fr; gap:6px; margin-top:4px;">
              <input type="text" class="notif-ep" data-idx="${idx}" placeholder="Endpoint / URL" value="${escapeHtml(ch.endpoint)}" />
              <input type="password" class="notif-tk" data-idx="${idx}" placeholder="Token / Key" value="${escapeHtml(ch.token)}" />
            </div>
          </div>`
        )
        .join("");

      box.innerHTML = `
        <div class="settings-group">
          <div class="settings-group-title">通知设置</div>
          <label class="check-row"><input type="checkbox" id="nf-ext" ${p.notification.external_enabled ? "checked" : ""} /> 启用外部推送通知</label>
          <label class="check-row"><input type="checkbox" id="nf-logs" ${p.notification.include_log_details ? "checked" : ""} /> 推送附带运行日志明细</label>
          ${channelsHtml}
          <div style="margin-top:10px; display:flex; gap:8px; align-items:center;">
            <button id="btn-nf-test" class="btn btn-primary">发送测试通知</button>
            <span id="nf-test-out" style="font-size:12px; color:var(--text-secondary);"></span>
          </div>
        </div>
      `;
      document.getElementById("nf-ext").onchange = (e) => { p.notification.external_enabled = e.target.checked; debouncedSave(); };
      document.getElementById("nf-logs").onchange = (e) => { p.notification.include_log_details = e.target.checked; debouncedSave(); };
      box.querySelectorAll(".notif-chk").forEach((c) => (c.onchange = () => { p.notification.channels[c.dataset.idx].enabled = c.checked; debouncedSave(); }));
      box.querySelectorAll(".notif-ep").forEach((i) => (i.oninput = () => { p.notification.channels[i.dataset.idx].endpoint = i.value; debouncedSave(); }));
      box.querySelectorAll(".notif-tk").forEach((i) => (i.oninput = () => { p.notification.channels[i.dataset.idx].token = i.value; debouncedSave(); }));
      document.getElementById("btn-nf-test").onclick = async () => {
        await saveProfile();
        const res = await api("/api/notifications/test", { method: "POST" });
        document.getElementById("nf-test-out").textContent = JSON.stringify(res.results);
      };
      break;
    }

    case "achievement": {
      const achs = await api("/api/achievements");
      box.innerHTML = `
        <div class="settings-group" style="display:flex; justify-content:space-between; align-items:center;">
          <div>
            <div class="settings-group-title">成就列表 (${achs.filter((a) => a.unlocked).length} / ${achs.length})</div>
            <div style="font-size:12px; color:var(--text-secondary);">点击右侧帕拉斯头像触发隐藏彩蛋</div>
          </div>
          <button id="btn-pallas-cheers" class="btn" title="给牛牛喝酒">🍺 帕拉斯</button>
        </div>
        <div style="display:grid; grid-template-columns:repeat(auto-fill, minmax(230px, 1fr)); gap:8px;">
          ${achs
            .map(
              (a) => `<div class="settings-group" style="margin:0; border-color:${a.unlocked ? "#FFD700" : "var(--border)"}; opacity:${a.unlocked ? "1" : "0.6"};">
              <div style="font-weight:600; color:${a.unlocked ? "#FFD700" : "var(--text-primary)"};">${a.unlocked ? "🏅" : "🔒"} ${escapeHtml(a.title)}</div>
              <div style="font-size:12px; color:var(--text-secondary); margin:4px 0;">${escapeHtml(a.description)}</div>
              <div style="font-size:11px; color:var(--text-muted);">条件: ${escapeHtml(a.condition)}</div>
            </div>`
            )
            .join("")}
        </div>
      `;
      document.getElementById("btn-pallas-cheers").onclick = async () => {
        await api("/api/achievements/unlock", { method: "POST", body: JSON.stringify({ id: "PallasCheers", progress: 1 }) });
        renderSection(appState);
      };
      break;
    }

    case "update": {
      const st = appState.status || {};
      const resVer = sc.resource_version || {};
      box.innerHTML = `
        <div class="settings-group">
          <div class="settings-group-title">更新设置</div>
          <div style="display:grid; grid-template-columns:1fr 1fr; gap:8px; margin-bottom:10px; font-size:12px;">
            <div>软件版本: <b>${escapeHtml(st.core_version || "")}</b></div>
            <div>资源更新时间: <b>${escapeHtml(resVer.last_updated || "")}</b></div>
          </div>
          <label class="check-row"><input type="checkbox" id="up-auto" ${p.update.auto_check_update ? "checked" : ""} /> 定时检查更新？</label>
          <div class="field-row"><label>更新源</label>
            <select id="up-src">
              <option value="GitHub" ${p.update.update_source === "GitHub" ? "selected" : ""}>GitHub</option>
              <option value="MirrorChyan" ${p.update.update_source === "MirrorChyan" ? "selected" : ""}>Mirror 酱</option>
            </select>
          </div>
          <div class="field-row"><label>更新通道</label>
            <select id="up-chan">
              <option value="Stable" ${p.update.update_channel === "Stable" ? "selected" : ""}>Stable</option>
              <option value="Beta" ${p.update.update_channel === "Beta" ? "selected" : ""}>Beta</option>
              <option value="Alpha" ${p.update.update_channel === "Alpha" ? "selected" : ""}>Alpha</option>
            </select>
          </div>
          <div class="field-row"><label>MirrorChyan CDK</label><input type="password" id="up-cdk" value="${escapeHtml(p.update.mirror_chyan_cdk)}" /></div>
          <div class="field-row"><label>GitHub Token</label><input type="password" id="up-tk" value="${escapeHtml(p.update.github_token)}" /></div>
          <div class="field-row"><label>代理地址</label><input type="text" id="up-proxy" value="${escapeHtml(p.update.proxy_url)}" placeholder="http://127.0.0.1:10808" /></div>
          <div style="display:flex; gap:8px; margin-top:10px;">
            <button id="btn-up-check" class="btn">检查更新</button>
            <button id="btn-up-res" class="btn btn-primary">资源热更新 (SIMD 增量)</button>
          </div>
          <div id="up-out" style="margin-top:8px; font-size:12px; color:var(--text-secondary); white-space:pre-wrap;"></div>
        </div>
      `;
      document.getElementById("up-auto").onchange = (e) => { p.update.auto_check_update = e.target.checked; debouncedSave(); };
      document.getElementById("up-src").onchange = (e) => { p.update.update_source = e.target.value; debouncedSave(); };
      document.getElementById("up-chan").onchange = (e) => { p.update.update_channel = e.target.value; debouncedSave(); };
      document.getElementById("up-cdk").oninput = (e) => { p.update.mirror_chyan_cdk = e.target.value; debouncedSave(); };
      document.getElementById("up-tk").oninput = (e) => { p.update.github_token = e.target.value; debouncedSave(); };
      document.getElementById("up-proxy").oninput = (e) => { p.update.proxy_url = e.target.value; debouncedSave(); };

      const out = document.getElementById("up-out");
      document.getElementById("btn-up-check").onclick = async () => {
        out.textContent = "正在查询上游 Release 与 MaaResource...";
        try {
          const r = await api("/api/update/check");
          const d = r.data;
          out.textContent = `当前 Core: ${d.current_core_version}\n最新 Core: ${d.latest_core_version}\n资源 Commit: ${d.latest_resource_commit}\n是否可更新: ${d.update_available}`;
        } catch (e) {
          out.textContent = `检查失败: ${e.message}`;
        }
      };
      document.getElementById("btn-up-res").onclick = async () => {
        out.textContent = "正在下载并使用 CPU SIMD 并行增量更新 MaaResource...";
        try {
          const r = await api("/api/update/resources", { method: "POST" });
          const d = r.data;
          out.textContent = `热更新成功 (${d.simd_tier}): 扫描 ${d.files_scanned}, 更新 ${d.files_updated}, 跳过 ${d.files_skipped_unchanged}`;
        } catch (e) {
          out.textContent = `资源更新失败: ${e.message}`;
        }
      };
      break;
    }

    case "feedback": {
      box.innerHTML = `
        <div class="settings-group">
          <div class="settings-group-title">问题反馈与日志诊断</div>
          <div style="font-size:12px; color:var(--text-secondary); margin-bottom:8px;">原生 MaaCore 调试日志位于容器内 <code>/data/debug/asst.log</code>。</div>
          <button id="btn-selfcheck" class="btn btn-primary">运行 MaaCore 原生全任务自检</button>
          <pre id="selfcheck-out" style="margin-top:8px; font-size:11px; background:#141416; padding:8px; border-radius:4px; overflow-x:auto;"></pre>
        </div>
      `;
      document.getElementById("btn-selfcheck").onclick = async () => {
        const res = await api("/api/test/maa-selfcheck");
        document.getElementById("selfcheck-out").textContent = JSON.stringify(res, null, 2);
      };
      break;
    }

    case "about": {
      const st = appState.status || {};
      box.innerHTML = `
        <div class="settings-group">
          <div class="settings-group-title">关于 MAA-Web</div>
          <div>原生运行 <b>libMaaCore.so</b> (${escapeHtml(st.core_version || "")}) 的高性能 Docker 网页控制台</div>
          <div style="margin-top:8px; display:flex; gap:12px; flex-wrap:wrap;">
            <a class="copilot-link" href="https://github.com/alpinekit/MAA-Web" target="_blank">MAA-Web GitHub</a>
            <a class="copilot-link" href="https://github.com/MaaAssistantArknights/MaaAssistantArknights" target="_blank">MAA 主仓库</a>
            <a class="copilot-link" href="https://maa.plus" target="_blank">MAA 官网</a>
          </div>
        </div>
      `;
      break;
    }

    case "profiles": {
      const data = await api("/api/profiles");
      box.innerHTML = `
        <div class="settings-group">
          <div class="settings-group-title">切换配置 (多账号/多模拟器实例)</div>
          <div style="display:flex; gap:6px; margin-bottom:10px;">
            <input id="new-prof-name" type="text" placeholder="新配置名称" style="flex:1;" />
            <button id="btn-prof-create" class="btn btn-primary">新建配置</button>
          </div>
          <div style="display:flex; flex-direction:column; gap:6px;">
            ${(data.profiles || [])
              .map(
                (pr) => `<div class="field-row" style="background:#232328; padding:6px 10px; border-radius:4px;">
                <span><b>${escapeHtml(pr.name)}</b> (${escapeHtml(pr.client_type)} · ${escapeHtml(pr.address)})</span>
                <div style="display:flex; gap:6px;">
                  <button class="btn btn-sm prof-act" data-id="${escapeHtml(pr.id)}" ${pr.active ? "disabled" : ""}>${pr.active ? "当前使用" : "切换"}</button>
                  ${pr.id !== "default" ? `<button class="btn btn-sm prof-del" data-id="${escapeHtml(pr.id)}">删除</button>` : ""}
                </div>
              </div>`
              )
              .join("")}
          </div>
        </div>
      `;
      document.getElementById("btn-prof-create").onclick = async () => {
        const name = document.getElementById("new-prof-name").value.trim() || "新配置";
        await api("/api/profiles", { method: "POST", body: JSON.stringify({ name }) });
        renderSection(appState);
      };
      box.querySelectorAll(".prof-act").forEach((b) => {
        b.onclick = async () => {
          const r = await api(`/api/profiles/${encodeURIComponent(b.dataset.id)}/activate`, { method: "POST" });
          appState.profile = r.profile;
          updateTitlebar();
          renderSection(appState);
        };
      });
      box.querySelectorAll(".prof-del").forEach((b) => {
        b.onclick = async () => {
          await api(`/api/profiles/${encodeURIComponent(b.dataset.id)}`, { method: "DELETE" });
          renderSection(appState);
        };
      });
      break;
    }

    case "performance": {
      const bench = await api("/api/system/simd");
      const c = bench.capabilities;
      box.innerHTML = `
        <div class="settings-group">
          <div class="settings-group-title">性能设置 & CPU 指令集加速</div>
          <div>当前指令集层级: <b style="color:#8eb2ff;">${escapeHtml(c.active_tier)}</b> (Arch: ${escapeHtml(c.arch)}, Cores: ${c.cores})</div>
          <div style="font-size:12px; color:var(--text-secondary); margin:6px 0;">
            AVX-512BW=${c.avx512bw} · AVX2=${c.avx2} · FMA=${c.fma} · SSE4.2=${c.sse4_2} · SHA=${c.sha} · NEON=${c.neon}
          </div>
          <div style="font-size:12px; margin-bottom:8px;">
            1080p BGR→RGBA: <b>${bench.bgr_to_rgba_1080p_us} µs</b> (${bench.throughput_gb_per_sec.toFixed(2)} GB/s) ·
            SAD 帧差: <b>${bench.frame_diff_sad_1080p_us} µs</b> ·
            4MB CRC32: <b>${bench.crc32_4mb_us} µs</b>
          </div>
          <div class="field-row"><label>OCR 推理模式</label>
            <select id="perf-ocr">
              <option value="cpu" ${p.performance.ocr_mode === "cpu" ? "selected" : ""}>CPU (ONNXRuntime AVX2/AVX512)</option>
              <option value="webgpu:0" ${p.performance.ocr_mode === "webgpu:0" ? "selected" : ""}>WebGPU:0</option>
            </select>
          </div>
          <label class="check-row"><input type="checkbox" id="perf-diff" ${p.performance.frame_diff_skip ? "checked" : ""} /> 启用 SIMD 帧差去重跳过静止画面编码</label>
        </div>
      `;
      document.getElementById("perf-ocr").onchange = (e) => { p.performance.ocr_mode = e.target.value; debouncedSave(); };
      document.getElementById("perf-diff").onchange = (e) => { p.performance.frame_diff_skip = e.target.checked; debouncedSave(); };
      break;
    }

    case "remote": {
      box.innerHTML = `
        <div class="settings-group">
          <div class="settings-group-title">远程控制协议 (兼容 MAA remote-control-schema)</div>
          <label class="check-row"><input type="checkbox" id="rc-en" ${p.remote_control.enabled ? "checked" : ""} /> 启用远程控制轮询</label>
          <div class="stack-field"><label>用户标识符 (user)</label><input type="text" id="rc-user" value="${escapeHtml(p.remote_control.user_id)}" /></div>
          <div class="stack-field"><label>设备标识符 (device)</label><input type="text" id="rc-dev" value="${escapeHtml(p.remote_control.device_id)}" /></div>
          <div class="stack-field"><label>获取任务端点 (getTask)</label><input type="text" id="rc-get" value="${escapeHtml(p.remote_control.get_task_endpoint)}" placeholder="https://example.com/maa/getTask" /></div>
          <div class="stack-field"><label>汇报任务端点 (reportStatus)</label><input type="text" id="rc-rep" value="${escapeHtml(p.remote_control.report_status_endpoint)}" placeholder="https://example.com/maa/reportStatus" /></div>
          <div style="margin-top:8px; font-size:12px; color:var(--text-muted);">本机同时提供兼容控制服务端点: <code>POST /maa/getTask</code> 与 <code>POST /maa/reportStatus</code></div>
        </div>
      `;
      document.getElementById("rc-en").onchange = (e) => { p.remote_control.enabled = e.target.checked; debouncedSave(); };
      document.getElementById("rc-user").oninput = (e) => { p.remote_control.user_id = e.target.value; debouncedSave(); };
      document.getElementById("rc-dev").oninput = (e) => { p.remote_control.device_id = e.target.value; debouncedSave(); };
      document.getElementById("rc-get").oninput = (e) => { p.remote_control.get_task_endpoint = e.target.value; debouncedSave(); };
      document.getElementById("rc-rep").oninput = (e) => { p.remote_control.report_status_endpoint = e.target.value; debouncedSave(); };
      break;
    }

    case "hotkey": {
      box.innerHTML = `
        <div class="settings-group">
          <div class="settings-group-title">热键设置</div>
          <div class="field-row"><label>[热键] Link start/stop</label><input type="text" id="hk-start" value="${escapeHtml(p.gui.hotkey_link_start)}" /></div>
        </div>
      `;
      document.getElementById("hk-start").oninput = (e) => { p.gui.hotkey_link_start = e.target.value; debouncedSave(); };
      break;
    }

    case "thirdparty": {
      box.innerHTML = `
        <div class="settings-group">
          <div class="settings-group-title">三方服务 (企鹅物流 / 一图流 / 森空岛)</div>
          <label class="check-row"><input type="checkbox" id="tp-pg" ${p.third_party.report_to_penguin ? "checked" : ""} /> 掉落与公招数据汇报企鹅物流</label>
          <div class="field-row"><label>汇报 ID (8位数字)</label><input type="text" id="tp-pgid" value="${escapeHtml(p.third_party.penguin_id)}" /></div>
          <label class="check-row"><input type="checkbox" id="tp-yt" ${p.third_party.report_to_yituliu ? "checked" : ""} /> 掉落与公招数据汇报一图流</label>
          <div class="stack-field" style="margin-top:6px;"><label>OpenAPI Token (森空岛/一图流)</label><input type="password" id="tp-oa" value="${escapeHtml(p.third_party.openapi_token)}" /></div>
          <label class="check-row"><input type="checkbox" id="tp-yt-op" ${p.third_party.operbox_from_yituliu ? "checked" : ""} /> 干员练度从一图流获取</label>
          <label class="check-row"><input type="checkbox" id="tp-yt-cp" ${p.third_party.copilot_from_yituliu ? "checked" : ""} /> 使用一图流数据辅助编队</label>
        </div>
      `;
      document.getElementById("tp-pg").onchange = (e) => { p.third_party.report_to_penguin = e.target.checked; debouncedSave(); };
      document.getElementById("tp-pgid").oninput = (e) => { p.third_party.penguin_id = e.target.value; debouncedSave(); };
      document.getElementById("tp-yt").onchange = (e) => { p.third_party.report_to_yituliu = e.target.checked; debouncedSave(); };
      document.getElementById("tp-oa").oninput = (e) => { p.third_party.openapi_token = e.target.value; debouncedSave(); };
      document.getElementById("tp-yt-op").onchange = (e) => { p.third_party.operbox_from_yituliu = e.target.checked; debouncedSave(); };
      document.getElementById("tp-yt-cp").onchange = (e) => { p.third_party.copilot_from_yituliu = e.target.checked; debouncedSave(); };
      break;
    }
  }
}

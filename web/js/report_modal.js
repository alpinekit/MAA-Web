import { api, escapeHtml } from "./app.js";

const reportState = {
  range: "day",
  group: "stage",
  cmode: "heatmap",
  date: new Date().toISOString().slice(0, 10),
  data: null,
};

let wired = false;

export async function openReportModal(appState) {
  const modal = document.getElementById("report-modal");
  modal.classList.add("open");

  if (!wired) {
    wired = true;
    document.getElementById("btn-close-report").onclick = () => modal.classList.remove("open");
    modal.addEventListener("click", (e) => {
      if (e.target === modal) modal.classList.remove("open");
    });

    document.querySelectorAll("#report-range-group .pill-btn").forEach((b) => {
      b.onclick = () => {
        reportState.range = b.dataset.range;
        document.querySelectorAll("#report-range-group .pill-btn").forEach((x) => x.classList.toggle("active", x === b));
        loadReport();
      };
    });

    document.querySelectorAll("#report-type-group .pill-btn").forEach((b) => {
      b.onclick = () => {
        reportState.group = b.dataset.group;
        document.querySelectorAll("#report-type-group .pill-btn").forEach((x) => x.classList.toggle("active", x === b));
        renderItems();
      };
    });

    document.querySelectorAll("#report-chart-mode .pill-btn").forEach((b) => {
      b.onclick = () => {
        reportState.cmode = b.dataset.cmode;
        document.querySelectorAll("#report-chart-mode .pill-btn").forEach((x) => x.classList.toggle("active", x === b));
        renderChart();
      };
    });

    const dateInp = document.getElementById("report-date-input");
    dateInp.value = reportState.date;
    dateInp.onchange = () => {
      reportState.date = dateInp.value || reportState.date;
      loadReport();
    };

    const shiftDate = (deltaDays) => {
      const d = new Date(reportState.date + "T00:00:00");
      d.setDate(d.getDate() + deltaDays);
      reportState.date = d.toISOString().slice(0, 10);
      dateInp.value = reportState.date;
      loadReport();
    };
    document.getElementById("btn-report-prev").onclick = () => shiftDate(reportState.range === "week" ? -7 : -1);
    document.getElementById("btn-report-next").onclick = () => shiftDate(reportState.range === "week" ? 7 : 1);

    const retSel = document.getElementById("report-retention-select");
    retSel.value = String(appState.profile?.daily_report_retention_days ?? 0);
    retSel.onchange = async () => {
      await api("/api/stats/prune", {
        method: "POST",
        body: JSON.stringify({ retention_days: Number(retSel.value) || 0 }),
      });
      loadReport();
    };
  }

  await loadReport();
}

async function loadReport() {
  const res = await api(
    `/api/stats/report?range=${encodeURIComponent(reportState.range)}&group=${encodeURIComponent(reportState.group)}&date=${encodeURIComponent(reportState.date)}`
  );
  reportState.data = res;
  document.getElementById("rep-battles").textContent = String(res.total_battles ?? 0);
  document.getElementById("rep-sanity").textContent = String(res.total_sanity ?? 0);
  document.getElementById("rep-med").textContent = String(res.total_medicine ?? 0);
  document.getElementById("rep-stone").textContent = String(res.total_stone ?? 0);
  document.getElementById("rep-special").textContent = String(res.total_special_drops ?? 0);
  renderChart();
  renderItems();
}

function renderChart() {
  const area = document.getElementById("report-chart-area");
  const buckets = reportState.data?.chart_buckets || [];
  const maxVal = Math.max(1, ...buckets.map((b) => b.sanity || 0));

  if (reportState.cmode === "heatmap") {
    area.style.alignItems = "center";
    area.innerHTML = buckets
      .map((b) => {
        const ratio = (b.sanity || 0) / maxVal;
        const alpha = b.sanity > 0 ? (0.25 + ratio * 0.75).toFixed(2) : "0.08";
        const bg = b.sanity > 0 ? `rgba(50, 108, 243, ${alpha})` : "#232329";
        return `<div title="${escapeHtml(b.label)}: ${b.sanity} 理智 / ${b.battles} 场" style="flex:1; display:flex; flex-direction:column; align-items:center; gap:4px;">
          <div style="width:100%; height:44px; border-radius:3px; background:${bg}; border:1px solid #30303a;"></div>
          <span style="font-size:10px; color:var(--text-muted);">${escapeHtml(b.label)}</span>
        </div>`;
      })
      .join("");
  } else {
    area.style.alignItems = "flex-end";
    area.innerHTML = buckets
      .map((b) => {
        const h = Math.max(4, Math.round(((b.sanity || 0) / maxVal) * 86));
        return `<div title="${escapeHtml(b.label)}: ${b.sanity} 理智 / ${b.battles} 场" style="flex:1; display:flex; flex-direction:column; align-items:center; justify-content:flex-end; height:100%; gap:4px;">
          <div style="width:80%; height:${h}px; border-radius:2px 2px 0 0; background:#326cf3;"></div>
          <span style="font-size:10px; color:var(--text-muted);">${escapeHtml(b.label)}</span>
        </div>`;
      })
      .join("");
  }
}

function renderItems() {
  const area = document.getElementById("report-items-area");
  const d = reportState.data;
  if (!d) return;

  if (reportState.group === "item") {
    if (!d.items?.length) {
      area.innerHTML = `<div style="text-align:center; color:var(--text-muted); padding:28px;">暂无作战记录</div>`;
      return;
    }
    area.innerHTML = `<div class="depot-grid">${d.items
      .map(
        (it) => `<div class="depot-card">
        <div class="depot-icon">${escapeHtml(it.item_name.slice(0, 2))}</div>
        <div class="depot-name" title="${escapeHtml(it.item_name)}">${escapeHtml(it.item_name)}</div>
        <div class="depot-count">${it.quantity}</div>
      </div>`
      )
      .join("")}</div>`;
  } else {
    if (!d.stages?.length) {
      area.innerHTML = `<div style="text-align:center; color:var(--text-muted); padding:28px;">暂无作战记录</div>`;
      return;
    }
    area.innerHTML = `<div style="display:flex; flex-direction:column; gap:6px;">${d.stages
      .map(
        (st) => `<div class="field-row" style="background:#232327; padding:8px 12px; border-radius:4px; border:1px solid var(--border);">
        <span style="font-weight:600; color:#fff;">${escapeHtml(st.stage_code || "未知关卡")}</span>
        <span style="color:var(--text-secondary);">场次 ${st.battles} · 消耗理智 ${st.sanity}</span>
      </div>`
      )
      .join("")}</div>`;
  }
}

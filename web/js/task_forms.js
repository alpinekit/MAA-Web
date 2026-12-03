import { api, saveProfile, escapeHtml } from "./app.js";

function debouncedSave() {
  clearTimeout(debouncedSave._t);
  debouncedSave._t = setTimeout(() => {
    saveProfile().catch(() => {});
  }, 200);
}

function mkCheck(label, checked, onChange, help = "") {
  const row = document.createElement("label");
  row.className = "check-row";
  const chk = document.createElement("input");
  chk.type = "checkbox";
  chk.checked = !!checked;
  chk.addEventListener("change", () => {
    onChange(chk.checked);
    debouncedSave();
  });
  const span = document.createElement("span");
  span.textContent = label;
  row.append(chk, span);
  if (help) {
    const h = document.createElement("span");
    h.className = "help-mark";
    h.title = help;
    h.textContent = "?";
    row.appendChild(h);
  }
  return row;
}

function mkNumber(label, value, min, max, onChange) {
  const row = document.createElement("div");
  row.className = "field-row";
  const lbl = document.createElement("label");
  lbl.textContent = label;
  const inp = document.createElement("input");
  inp.type = "number";
  inp.value = value ?? 0;
  if (min !== null) inp.min = min;
  if (max !== null) inp.max = max;
  inp.addEventListener("input", () => {
    onChange(Number(inp.value) || 0);
    debouncedSave();
  });
  row.append(lbl, inp);
  return row;
}

function mkText(label, value, placeholder, onChange) {
  const row = document.createElement("div");
  row.className = "stack-field";
  if (label) {
    const lbl = document.createElement("label");
    lbl.textContent = label;
    row.appendChild(lbl);
  }
  const inp = document.createElement("input");
  inp.type = "text";
  inp.value = value ?? "";
  if (placeholder) inp.placeholder = placeholder;
  inp.addEventListener("input", () => {
    onChange(inp.value);
    debouncedSave();
  });
  row.appendChild(inp);
  return row;
}

function mkSelect(label, value, options, onChange) {
  const row = document.createElement("div");
  row.className = "stack-field";
  if (label) {
    const lbl = document.createElement("label");
    lbl.textContent = label;
    row.appendChild(lbl);
  }
  const sel = document.createElement("select");
  sel.innerHTML = options
    .map((o) => `<option value="${escapeHtml(o.value)}" ${String(o.value) === String(value) ? "selected" : ""}>${escapeHtml(o.label)}</option>`)
    .join("");
  sel.addEventListener("change", () => {
    onChange(sel.value);
    debouncedSave();
  });
  row.appendChild(sel);
  return row;
}

export function renderTaskForm(container, task, mode, appState) {
  container.innerHTML = "";
  const cfg = (task.config = task.config || {});
  const schema = appState.schema || {};
  const prof = appState.profile;

  switch (task.task_type) {
    case "WakeUp":
      renderWakeUp(container, cfg, mode, prof, schema);
      break;
    case "Fight":
    case "DepotMaintain":
      renderFight(container, cfg, mode, prof, schema, task.task_type === "DepotMaintain");
      break;
    case "Infrast":
      renderInfrast(container, cfg, mode, schema);
      break;
    case "Mall":
      renderMall(container, cfg, mode);
      break;
    case "Award":
      renderAward(container, cfg);
      break;
    case "Recruit":
      renderRecruit(container, cfg, mode);
      break;
    case "Roguelike":
      renderRoguelike(container, cfg, mode, schema);
      break;
    case "UserDataUpdate":
      renderUserDataUpdate(container, cfg);
      break;
    case "SwitchTheme":
      container.appendChild(
        mkText(
          "候选主题列表 (逗号分隔)",
          Array.isArray(cfg.themes) ? cfg.themes.join(", ") : "夜间",
          "夜间, 银凇",
          (v) => (cfg.themes = v.split(",").map((s) => s.trim()).filter(Boolean))
        )
      );
      break;
    case "OperProgress":
      renderOperProgress(container, cfg);
      break;
    case "Custom":
      container.appendChild(
        mkText(
          "自定义任务名列表 (逗号分隔)",
          Array.isArray(cfg.task_names) ? cfg.task_names.join(", ") : "StartUp",
          "StartUp, Fight",
          (v) => (cfg.task_names = v.split(",").map((s) => s.trim()).filter(Boolean))
        )
      );
      break;
    default:
      container.textContent = `未定义的任务配置: ${task.task_type}`;
  }
}

function renderWakeUp(el, cfg, mode, prof, schema) {
  const clientOpts = (schema.client_types || []).map((c) => ({ value: c.id, label: c.label }));
  const presetOpts = (schema.connection_presets || []).map((c) => ({ value: c.id, label: c.label || c.id }));

  if (mode === "basic") {
    el.appendChild(mkCheck("账号切换？", !!cfg.multi_account, (v) => (cfg.multi_account = v)));
    if (cfg.multi_account) {
      el.appendChild(mkText("切换账号名", cfg.account_name || "", "输入登录名片段", (v) => (cfg.account_name = v)));
    }
    const hint = document.createElement("div");
    hint.style.cssText = "font-size:12px; color:#8eb2ff; border-bottom:1px solid var(--border); padding-bottom:4px; margin:2px 0;";
    hint.textContent = "以下选项为全局任务通用";
    el.appendChild(hint);

    el.appendChild(mkCheck("是否启动客户端", cfg.start_game_enabled !== false, (v) => (cfg.start_game_enabled = v)));
    el.appendChild(
      mkSelect("客户端类型", prof.run.client_type || "Official", clientOpts, (v) => {
        prof.run.client_type = v;
        cfg.client_type = v;
      })
    );
    el.appendChild(
      mkCheck("自动检测连接？", prof.connection.auto_connect !== false, (v) => (prof.connection.auto_connect = v))
    );
    el.appendChild(
      mkSelect("连接配置", prof.connection.preset || "General", presetOpts, (v) => (prof.connection.preset = v))
    );
    el.appendChild(mkText("ADB 路径", prof.connection.adb_path || "adb", "adb", (v) => (prof.connection.adb_path = v)));
    el.appendChild(
      mkText("连接地址", prof.connection.address || "127.0.0.1:5555", "127.0.0.1:5555", (v) => (prof.connection.address = v))
    );
  } else {
    el.appendChild(
      mkText("连接地址？", prof.connection.address || "127.0.0.1:5555", "127.0.0.1:5555", (v) => (prof.connection.address = v))
    );
    el.appendChild(
      mkSelect(
        "触控模式",
        prof.connection.touch_mode || "maatouch",
        (schema.touch_modes || []).map((m) => ({ value: m.id, label: m.label })),
        (v) => (prof.connection.touch_mode = v)
      )
    );
    el.appendChild(
      mkCheck("启用 MuMu 触控增强 (实验功能)", !!prof.connection.mumu_extras_enabled, (v) => (prof.connection.mumu_extras_enabled = v))
    );
    el.appendChild(
      mkText("MuMu 安装路径", prof.connection.mumu_install_path || "", "如 E:\\Program Files\\Netease\\MuMu", (v) => (prof.connection.mumu_install_path = v))
    );
    const btn = document.createElement("button");
    btn.className = "btn btn-block";
    btn.textContent = "截图测试";
    btn.onclick = async () => {
      btn.textContent = "测试中...";
      try {
        const res = await api("/api/connection/screencap-test", { method: "POST" });
        btn.textContent = res.connected ? `截图测试 (${res.avg_ms}ms)` : "未连接设备";
      } catch {
        btn.textContent = "截图测试失败";
      }
    };
    el.appendChild(btn);
  }
}

function renderFight(el, cfg, mode, prof, schema, isDepotMaintain) {
  const materials = (schema.materials || []).map((m) => ({ value: m.id, label: `${m.name} (${m.id})` }));
  const stageList = (schema.stages_summary || []).slice(0, 120);

  if (mode === "basic") {
    el.appendChild(mkCheck("使用理智药", !!cfg.use_medicine, (v) => (cfg.use_medicine = v)));
    el.appendChild(mkNumber("吃药数量", cfg.medicine_number ?? 0, 0, 999, (v) => (cfg.medicine_number = v)));
    el.appendChild(mkCheck("吃临期药 (天内)", !!cfg.use_expiring_medicine, (v) => (cfg.use_expiring_medicine = v)));
    if (cfg.use_expiring_medicine) {
      el.appendChild(mkNumber("临期天数 (1-30)", cfg.medicine_expire_days ?? 7, 1, 30, (v) => (cfg.medicine_expire_days = v)));
    }
    el.appendChild(mkCheck("使用源石", !!cfg.use_stone, (v) => (cfg.use_stone = v)));
    el.appendChild(mkNumber("源石数量", cfg.stone_number ?? 0, 0, 999, (v) => (cfg.stone_number = v)));
    el.appendChild(mkCheck("限定次数", !!cfg.has_times_limited, (v) => (cfg.has_times_limited = v)));
    el.appendChild(mkNumber("战斗次数", cfg.max_times ?? 999, 1, 9999, (v) => (cfg.max_times = v)));

    el.appendChild(
      mkCheck(
        isDepotMaintain ? "启用目标库存 (必选)" : "指定材料",
        isDepotMaintain || !!cfg.is_specified_drops,
        (v) => (cfg.is_specified_drops = v)
      )
    );
    el.appendChild(
      mkSelect("选择材料", cfg.drops_item_id || "", [{ value: "", label: "不选择" }, ...materials], (v) => (cfg.drops_item_id = v))
    );
    el.appendChild(
      mkCheck("按目标库存刷取 (缺口自动重算)", isDepotMaintain || !!cfg.is_inventory_target, (v) => (cfg.is_inventory_target = v))
    );
    el.appendChild(mkNumber("目标数量", cfg.drops_quantity ?? 5, 1, 99999, (v) => (cfg.drops_quantity = v)));

    const seriesOpts = [
      { value: "0", label: "AUTO" },
      { value: "6", label: "6 倍" },
      { value: "5", label: "5 倍" },
      { value: "4", label: "4 倍" },
      { value: "3", label: "3 倍" },
      { value: "2", label: "2 倍" },
      { value: "1", label: "1 倍" },
      { value: "-1", label: "不切换" },
    ];
    el.appendChild(mkSelect("代理倍率", cfg.series ?? 0, seriesOpts, (v) => (cfg.series = Number(v))));

    const stageOpts = [
      { value: "", label: "当前/上次" },
      { value: "1-7", label: "1-7 (固源岩)" },
      { value: "CE-6", label: "CE-6 (龙门币)" },
      { value: "LS-6", label: "LS-6 (作战记录)" },
      { value: "AP-5", label: "AP-5 (采购凭证)" },
      { value: "CA-5", label: "CA-5 (技巧概要)" },
      { value: "SK-5", label: "SK-5 (碳)" },
      { value: "PR-A-2", label: "PR-A-2" },
      { value: "PR-B-2", label: "PR-B-2" },
      { value: "PR-C-2", label: "PR-C-2" },
      { value: "PR-D-2", label: "PR-D-2" },
      ...stageList.filter((s) => !["1-7", "CE-6", "LS-6", "AP-5", "CA-5", "SK-5"].includes(s)).map((s) => ({ value: s, label: s })),
    ];

    if (cfg.custom_stage_code) {
      el.appendChild(mkText("关卡设定 (手动代码)", cfg.stage1 || "", "例如 1-7 或 SSReopen-IC", (v) => (cfg.stage1 = v)));
    } else {
      el.appendChild(mkSelect("关卡设定", cfg.stage1 || "", stageOpts, (v) => (cfg.stage1 = v)));
    }

    if (cfg.use_alternate_stage) {
      el.appendChild(
        mkText(
          "备选关卡列表 (逗号分隔)",
          Array.isArray(cfg.alternate_stages) ? cfg.alternate_stages.join(", ") : "",
          "CE-6, 1-7",
          (v) => (cfg.alternate_stages = v.split(",").map((s) => s.trim()))
        )
      );
    }
  } else {
    el.appendChild(mkCheck("自定义剿灭关卡？", !!cfg.use_custom_annihilation, (v) => (cfg.use_custom_annihilation = v)));
    if (cfg.use_custom_annihilation) {
      el.appendChild(
        mkSelect(
          "剿灭关卡",
          cfg.annihilation_stage || "Annihilation",
          [
            { value: "Annihilation", label: "当期剿灭" },
            { value: "Chernobog@Annihilation", label: "切尔诺伯格" },
            { value: "LungmenOutskirts@Annihilation", label: "龙门外环" },
            { value: "LungmenDowntown@Annihilation", label: "龙门市区" },
          ],
          (v) => (cfg.annihilation_stage = v)
        )
      );
    }
    el.appendChild(mkCheck("博朗台模式？", !!cfg.is_dr_grandet, (v) => (cfg.is_dr_grandet = v), "等待理智恢复后碎石，避免溢出"));
    el.appendChild(mkCheck("自定义关卡代码？", !!cfg.custom_stage_code, (v) => (cfg.custom_stage_code = v)));
    el.appendChild(mkCheck("使用备选关卡？", !!cfg.use_alternate_stage, (v) => (cfg.use_alternate_stage = v)));
    el.appendChild(mkCheck("自动隐藏未开放关卡？", !!cfg.hide_unavailable_stage, (v) => (cfg.hide_unavailable_stage = v)));
    el.appendChild(mkCheck("允许使用源石保存状态？", !!cfg.allow_use_stone_save, (v) => (cfg.allow_use_stone_save = v)));
    el.appendChild(
      mkSelect(
        "过期活动关卡重置为",
        cfg.stage_reset_mode || "CURRENT",
        [
          { value: "CURRENT", label: "当前/上次" },
          { value: "IGNORE", label: "保持不变" },
        ],
        (v) => (cfg.stage_reset_mode = v)
      )
    );
  }
}

function renderInfrast(el, cfg, mode, schema) {
  if (mode === "basic") {
    el.appendChild(
      mkSelect(
        "基建模式",
        cfg.mode ?? 0,
        [
          { value: "0", label: "常规模式" },
          { value: "20000", label: "一键轮换" },
          { value: "10000", label: "自定义排班" },
        ],
        (v) => (cfg.mode = Number(v))
      )
    );
    el.appendChild(
      mkSelect(
        "无人机用途",
        cfg.drones || "_NotUse",
        (schema.infrast_drones || []).map((d) => ({ value: d.id, label: d.label })),
        (v) => (cfg.drones = v)
      )
    );
    el.appendChild(mkNumber("基建工作心情阈值 (%)", Math.round((cfg.threshold ?? 0.3) * 100), 0, 100, (v) => (cfg.threshold = v / 100)));

    const title = document.createElement("div");
    title.style.cssText = "font-size:12px; color:var(--text-secondary); margin-top:4px;";
    title.textContent = "换班设施？";
    el.appendChild(title);

    const facList = cfg.facility || ["Mfg", "Trade", "Power", "Control", "Reception", "Office", "Dorm"];
    (schema.infrast_facilities || []).forEach((f) => {
      el.appendChild(
        mkCheck(f.label, facList.includes(f.id), (checked) => {
          const set = new Set(cfg.facility || facList);
          if (checked) set.add(f.id);
          else set.delete(f.id);
          cfg.facility = Array.from(set);
        })
      );
    });
  } else {
    el.appendChild(mkCheck("贸易站源石碎片自动补货？", !!cfg.replenish, (v) => (cfg.replenish = v)));
    el.appendChild(mkCheck("宿舍未进驻干员选项？", !!cfg.dorm_notstationed_enabled, (v) => (cfg.dorm_notstationed_enabled = v)));
    el.appendChild(mkCheck("宿舍余位填入信赖未满干员？", cfg.dorm_trust_enabled !== false, (v) => (cfg.dorm_trust_enabled = v)));
    el.appendChild(mkCheck("会客室信息板收取信用", cfg.reception_message_board !== false, (v) => (cfg.reception_message_board = v)));
    el.appendChild(mkCheck("进行线索交流？", cfg.reception_clue_exchange !== false, (v) => (cfg.reception_clue_exchange = v)));
    el.appendChild(mkCheck("赠送线索", cfg.reception_send_clue !== false, (v) => (cfg.reception_send_clue = v)));
    el.appendChild(mkCheck("训练室继续未完成专精？", !!cfg.continue_training, (v) => (cfg.continue_training = v)));
    el.appendChild(mkCheck("启用菲亚梅塔恢复心情？", !!cfg.fiammetta_recovery_enabled, (v) => (cfg.fiammetta_recovery_enabled = v)));
    el.appendChild(mkCheck("启用红松骑士团跨设施组合？", !!cfg.use_pinus_sylvestris, (v) => (cfg.use_pinus_sylvestris = v)));
    el.appendChild(mkCheck("启用感知信息跨设施组合？", !!cfg.use_perception_information, (v) => (cfg.use_perception_information = v)));
    el.appendChild(mkCheck("启用人间烟火跨设施组合？", !!cfg.use_worldly_plight, (v) => (cfg.use_worldly_plight = v)));
    el.appendChild(mkCheck("启用深海猎人跨设施组合？", !!cfg.use_abyssal_hunter, (v) => (cfg.use_abyssal_hunter = v)));
    if (cfg.mode === 10000) {
      el.appendChild(mkNumber("自定义排班方案序号", cfg.plan_index ?? 0, 0, 20, (v) => (cfg.plan_index = v)));
      const ta = document.createElement("textarea");
      ta.rows = 4;
      ta.placeholder = "粘贴 MAA 自定义基建排班 JSON...";
      ta.value = cfg.custom_schedule_json || "";
      ta.oninput = () => {
        cfg.custom_schedule_json = ta.value;
        debouncedSave();
      };
      el.appendChild(ta);
    }
  }
}

function renderMall(el, cfg, mode) {
  if (mode === "basic") {
    el.appendChild(mkCheck("访问好友", cfg.visit_friends !== false, (v) => (cfg.visit_friends = v)));
    el.appendChild(mkCheck("一日只执行一次？", cfg.visit_once_daily !== false, (v) => (cfg.visit_once_daily = v)));
    el.appendChild(mkCheck("借助战打 OF-1 获取信用？", !!cfg.credit_fight, (v) => (cfg.credit_fight = v)));
    el.appendChild(mkNumber("信用作战编队 (0=当前)", cfg.formation_index ?? 0, 0, 4, (v) => (cfg.formation_index = v)));
    el.appendChild(mkCheck("信用交易所自动购物", cfg.shopping !== false, (v) => (cfg.shopping = v)));
  } else {
    el.appendChild(
      mkText(
        "优先购买 (逗号分隔)",
        (cfg.buy_first || ["招聘许可", "龙门币"]).join(", "),
        "招聘许可, 龙门币",
        (v) => (cfg.buy_first = v.split(",").map((s) => s.trim()).filter(Boolean))
      )
    );
    el.appendChild(
      mkText(
        "黑名单 (逗号分隔)",
        (cfg.blacklist || ["加急许可", "家具零件"]).join(", "),
        "加急许可, 家具零件",
        (v) => (cfg.blacklist = v.split(",").map((s) => s.trim()).filter(Boolean))
      )
    );
    el.appendChild(mkCheck("信用溢出时无视黑名单", !!cfg.force_shopping_if_credit_full, (v) => (cfg.force_shopping_if_credit_full = v)));
    el.appendChild(mkCheck("只购买打折的信用商品？", !!cfg.only_buy_discount, (v) => (cfg.only_buy_discount = v)));
    el.appendChild(mkCheck("信用点低于 300 时停止购买？", !!cfg.reserve_max_credit, (v) => (cfg.reserve_max_credit = v)));
  }
}

function renderAward(el, cfg) {
  el.appendChild(mkCheck("领取每日/每周任务奖励", cfg.award !== false, (v) => (cfg.award = v)));
  el.appendChild(mkCheck("领取所有邮件奖励", cfg.mail !== false, (v) => (cfg.mail = v)));
  el.appendChild(mkCheck("进行限定卡池的每日免费单抽？", cfg.recruit !== false, (v) => (cfg.recruit = v)));
  el.appendChild(mkCheck("领取幸运墙的每日合成玉奖励", cfg.orundum !== false, (v) => (cfg.orundum = v)));
  el.appendChild(mkCheck("领取限时开采许可的每日合成玉奖励", cfg.mining !== false, (v) => (cfg.mining = v)));
  el.appendChild(mkCheck("领取周年赠送月卡奖励", cfg.specialaccess !== false, (v) => (cfg.specialaccess = v)));
  el.appendChild(mkCheck("领取限时签到活动奖励？", !!cfg.signinevent, (v) => (cfg.signinevent = v)));
}

function renderRecruit(el, cfg, mode) {
  if (mode === "basic") {
    el.appendChild(mkNumber("每次执行时最大招募次数", cfg.times ?? 32, 0, 99, (v) => (cfg.times = v)));
    el.appendChild(mkCheck("自动使用加急许可？", !!cfg.expedite, (v) => (cfg.expedite = v)));
    el.appendChild(mkCheck("自动刷新 3★ Tags", cfg.refresh !== false, (v) => (cfg.refresh = v)));
    for (const star of [3, 4, 5, 6]) {
      const sel = new Set(cfg.select_levels || [4, 5, 6]);
      const conf = new Set(cfg.confirm_levels || [3, 4, 5]);
      el.appendChild(
        mkCheck(`自动确认 ${star} 星`, conf.has(star), (v) => {
          if (v) {
            conf.add(star);
            sel.add(star);
          } else {
            conf.delete(star);
          }
          cfg.confirm_levels = Array.from(conf);
          cfg.select_levels = Array.from(sel);
        })
      );
      el.appendChild(mkNumber(`${star} 星招募时长 (分钟)`, cfg[`time_${star}`] ?? 540, 60, 540, (v) => (cfg[`time_${star}`] = v)));
    }
  } else {
    el.appendChild(mkNumber("保留 3 星招聘许可数量 (0=不保留)", cfg.level3_recruitment_permit_reserve ?? 0, 0, 999, (v) => (cfg.level3_recruitment_permit_reserve = v)));
    el.appendChild(
      mkText(
        "保留 Tags 列表 (逗号分隔)",
        (cfg.preserve_tags || ["支援机械"]).join(", "),
        "支援机械",
        (v) => (cfg.preserve_tags = v.split(",").map((s) => s.trim()).filter(Boolean))
      )
    );
    el.appendChild(
      mkText(
        "3 星首选 Tags (逗号分隔)",
        (cfg.first_tags || ["高级资深干员"]).join(", "),
        "高级资深干员",
        (v) => (cfg.first_tags = v.split(",").map((s) => s.trim()).filter(Boolean))
      )
    );
    el.appendChild(
      mkSelect(
        "多选 Tags 模式",
        cfg.extra_tags_mode ?? 0,
        [
          { value: "0", label: "默认" },
          { value: "1", label: "选 3 个 Tags" },
          { value: "2", label: "同时选更多高星组合" },
        ],
        (v) => (cfg.extra_tags_mode = Number(v))
      )
    );
  }
}

function renderRoguelike(el, cfg, mode, schema) {
  const themes = (schema.roguelike_themes || []).map((t) => ({ value: t.id, label: t.label }));
  const currentTheme = (schema.roguelike_themes || []).find((t) => t.id === (cfg.theme || "Sami")) || (schema.roguelike_themes || [])[0];
  const squads = (currentTheme?.squads || ["指挥分队"]).map((s) => ({ value: s, label: s }));
  const roles = (schema.roguelike_roles || ["取长补短"]).map((r) => ({ value: r, label: r }));

  if (mode === "basic") {
    el.appendChild(mkSelect("肉鸽主题", cfg.theme || "Sami", themes, (v) => (cfg.theme = v)));
    el.appendChild(
      mkSelect(
        "策略/模式",
        cfg.mode ?? 0,
        [
          { value: "0", label: "刷分/奖励点数" },
          { value: "1", label: "刷源石锭 (投资即退)" },
          { value: "4", label: "凹开局" },
          { value: "5", label: "刷坍缩范式 (萨米)" },
          { value: "6", label: "月度小队蚊子腿" },
          { value: "7", label: "深入调查蚊子腿" },
          { value: "10001", label: "快速通过第一层 (萨卡兹)" },
          { value: "20001", label: "刷常乐节点 (界园)" },
          { value: "30001", label: "刷襁褓动物 (黑流)" },
          { value: "30003", label: "刷开局 (黑流)" },
        ],
        (v) => (cfg.mode = Number(v))
      )
    );
    el.appendChild(mkNumber("难度 (-1=最高)", cfg.difficulty ?? -1, -1, 18, (v) => (cfg.difficulty = v)));
    el.appendChild(mkSelect("开局分队", cfg.squad || "指挥分队", squads, (v) => (cfg.squad = v)));
    el.appendChild(mkSelect("开局职业组", cfg.roles || "取长补短", roles, (v) => (cfg.roles = v)));
    el.appendChild(mkText("开局干员？ (中文名)", cfg.core_char || "", "如 维什戴尔 (留空自动)", (v) => (cfg.core_char = v)));
    el.appendChild(mkCheck("开局干员使用助战", !!cfg.use_support, (v) => (cfg.use_support = v)));
    el.appendChild(mkCheck("允许非好友助战", !!cfg.use_nonfriend_support, (v) => (cfg.use_nonfriend_support = v)));
  } else {
    el.appendChild(mkNumber("最多探索次数", cfg.starts_count ?? 999, 1, 9999, (v) => (cfg.starts_count = v)));
    el.appendChild(mkCheck("投资源石锭", cfg.investment_enabled !== false, (v) => (cfg.investment_enabled = v)));
    el.appendChild(mkNumber("最多投资次数", cfg.investments_count ?? 999, 0, 9999, (v) => (cfg.investments_count = v)));
    el.appendChild(mkCheck("投资达上限后停止", !!cfg.stop_when_investment_full, (v) => (cfg.stop_when_investment_full = v)));
    el.appendChild(mkCheck("第 5 层 Boss 前停止", !!cfg.stop_at_final_boss, (v) => (cfg.stop_at_final_boss = v)));
    el.appendChild(mkCheck("等级刷满后停止", !!cfg.stop_at_max_level, (v) => (cfg.stop_at_max_level = v)));
    el.appendChild(mkCheck("月度小队自动迭代", !!cfg.monthly_squad_auto_iterate, (v) => (cfg.monthly_squad_auto_iterate = v)));
    el.appendChild(mkCheck("使用密文板 (萨米)", cfg.use_foldartal !== false, (v) => (cfg.use_foldartal = v)));
  }
}

function renderUserDataUpdate(el, cfg) {
  el.appendChild(mkCheck("干员识别", cfg.update_oper_box !== false, (v) => (cfg.update_oper_box = v)));
  el.appendChild(mkCheck("仓库识别", cfg.update_depot !== false, (v) => (cfg.update_depot = v)));
  el.appendChild(
    mkSelect(
      "触发间隔",
      cfg.trigger_interval || "DAILY",
      [
        { value: "EVERY_TIME", label: "每次" },
        { value: "DAILY", label: "每天" },
        { value: "THREE_DAYS", label: "每 3 天" },
        { value: "WEEKLY", label: "每周" },
      ],
      (v) => (cfg.trigger_interval = v)
    )
  );
}

function renderOperProgress(el, cfg) {
  const hint = document.createElement("div");
  hint.style.cssText = "font-size:12px; color:var(--text-secondary);";
  hint.textContent = "配置干员养成计划 JSON 数组 (role, name, elite, skill_level, skill_mastery)";
  el.appendChild(hint);
  const ta = document.createElement("textarea");
  ta.rows = 8;
  ta.value = JSON.stringify(cfg.plans || [], null, 2);
  ta.oninput = () => {
    try {
      cfg.plans = JSON.parse(ta.value);
      debouncedSave();
    } catch {}
  };
  el.appendChild(ta);
}

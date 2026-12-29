  function legacyBlockReason(m) {
    return STATE.summary?.providers?.missing_voice_key ? '当前未检测到 OpenAI 配音密钥。请在设置中补齐密钥或换用系统配音，试听成功后继续运营。' : m.gate?.message || '旧方案自动制作未完成。请检查配音、模型余额和网络，处理后继续运营。';
  }
  // Shared with the project screen. The caller confirms the exact action first.
  async function managedAction(id, action, body) {
    const { mandate } = await api(`/api/mandates/${encodeURIComponent(id)}/${encodeURIComponent(action)}`, { method: 'POST', body });
    STATE.mandates = [mandate, ...STATE.mandates.filter(item => item.id !== mandate.id)];
    try {
      await loadCore();
      if (STATE.route.view === 'project') await loadDetail(STATE.route.id, { silent: true });
    } catch (error) {
      toast(`操作已保存，请刷新查看最新进度。${error.message}`, 'warning');
    }
    render();
    return mandate;
  }

  // Included inside the workbench IIFE. Keep drafts in memory, scoped to their account or project.
  const renderMandates = (() => {
    const drafts = new Map();
    const metrics = { followers: "粉丝数", views: "作品播放量", custom: "自定义指标" };
    const counts = { views: "播放", likes: "点赞", comments: "评论", follows: "涨粉" };
    const statuses = { pending: "待确认", active: "执行中", paused: "已暂停", stopped: "已停止", completed: "已达成", expired: "已到期" };
    const live = m => ["active", "paused", "pending"].includes(m.status);
    const num = n => Number(n).toLocaleString("zh-CN", { maximumFractionDigits: 2 });
    const ownCost = "每天从抖音读取自己的近期作品与互动，不需要 TikHub。官方未返回的播放量与涨粉留空。";
    const syncCost = "可选的 TikHub 外部对标：仅查询公开热榜与指定的外部账号（每天最多 3 次），按服务商规则计费。自己的作品不走这里。";
    const productionCost = "自动生成脚本、配音和成片并预审。模型、配音和重试可能分别计费。";
    const imageNote = '只自动使用本地可用、带“允许托管使用”标签的匹配图片。没有匹配时使用主题背景。';
    const modes = {
      video: ['审批成片（默认）', '小芽先制作。每条成片经你通过后，自动投稿到抖音。'],
      full: ['审批素材和成片', '先由你确认素材，再制作成片。成片经你通过后，自动投稿到抖音。'],
      auto: ['全自动 · 仅限低风险', '预审为低风险时，无需逐条确认，直接自动投稿到抖音。'],
      legacy: ['只建草稿', '仅创建项目草稿，由你决定何时制作和投稿。'],
    };
    const scopes = { private:'仅自己可见', friends:'好友可见', public:'公开' };
    const modeOf = s => Object.hasOwn(modes, s.approval) ? s.approval : 'legacy';
    const managed = s => modeOf(s) !== 'legacy';
    const modeTitle = s => !managed(s) && s.auto_produce ? '自动制作，手动投稿' : modes[modeOf(s)][0].replace('（默认）','');
    const scopeTitle = s => scopes[s.visibility || 'private'] || '可见范围未知';
    const modeDetail = s => !managed(s) && s.auto_produce ? '沿用原委托权限，自动制作成片，不会自动投稿。' : modes[modeOf(s)][1];
    const remoteNote = () => STATE.summary?.workspace?.remote_publish_allowed ? '' : '工作台尚未开启真实发布，任务会在投稿时暂停。';
    const retryNeeded = m => m.gate?.kind === 'blocked' || (m.spec.auto_produce && !!m.error && (m.status === 'paused' || !managed(m.spec)));
    const gateTitle = m => retryNeeded(m) ? '需要处理' : m.gate?.rejected ? '已退回 · 等你修改' : ({materials:'等你确认素材', video:'等你审核成片'})[m.gate?.kind];
    // `activity` is reported only while this process is actually executing the
    // worker. Everything else is idle and says who needs to act next.
    const isLiveRun = m => Boolean(m.activity && m.activity.running);
    const statusText = m => {
      if (m.status === 'pending') return statuses.pending;
      if (!live(m)) return statuses[m.status];
      if (retryNeeded(m)) return '需要处理';
      if (m.status === 'paused') return '已暂停';
      if (gateTitle(m)) return gateTitle(m);
      if (m.status === 'active') {
        if (isLiveRun(m)) return 'AI 正在处理';
        const today = m.days.find(d => d.date === localDay());
        if (!today) return '待命 · 等今日计划';
        if (!today.finished) return '已停下 · 等你继续';
        return '今日已完成';
      }
      return statuses[m.status];
    };
    const quotaNote = cap => `该账号当天的委托真实提交共用额度，当前上限 ${num(cap)} 次。预演不计，失败或结果未知也占名额。条数上限不限制费用金额。`;
    const pauseNote = "暂停或结束后，不再新建项目或发起提交，已开始的操作不会撤销。";
    const planner = a => a.provider === "offline" ? "离线规则 · 不调用语言模型" : `模型 · ${a.provider}`;
    const scopeNote = a => `每日规划检索全局及本账号资料，参考本委托近期作品与复盘。${a.provider === "offline" ? "按离线规则选题，不自动采用热榜。" : "这些内容与已启用的同步线索会交给所选模型，规划和重试可能计费。"}`;
    let selection = "", editing = "", busy = false;
    let timer;

    function localDay(offset = 0) {
      const d = new Date();
      d.setDate(d.getDate() + offset);
      return [d.getFullYear(), String(d.getMonth() + 1).padStart(2, "0"), String(d.getDate()).padStart(2, "0")].join("-");
    }

    function action(key, label, style = "secondary", glyph = "", project = "") {
      return `<button type="button" class="btn btn-sm btn-${style}" data-mandate-action="${key}" data-project="${esc(project)}" ${busy ? "disabled" : ""}>${glyph ? icon(glyph) : ""}${label}</button>`;
    }

    function field(label, control) {
      return `<label class="field"><span class="field-label">${esc(label)}</span>${control}</label>`;
    }

    function input(name, value, attrs, placeholder = "") {
      return `<input name="${name}" class="text-input" value="${esc(value)}" placeholder="${esc(placeholder)}" ${attrs}>`;
    }

    function number(name, value, attrs = "", placeholder = "") {
      return input(name, value, `type="number" min="0" step="1" max="9007199254740991" ${attrs}`, placeholder);
    }

    function select(name, items, selected) {
      return `<span class="select-wrap md-select"><select class="select-input" name="${name}" required>${items.map(([key, text]) => `<option value="${esc(key)}" ${key === selected ? "selected" : ""}>${esc(text)}</option>`).join("")}</select>${icon("chevron-down", "select-chevron")}</span>`;
    }

    function check(name, checked, title, text) {
      return `<label class="md-check"><input type="checkbox" name="${name}" ${checked ? "checked" : ""}><span><strong>${title}</strong><small>${text}</small></span></label>`;
    }

    function editor(account, m) {
      const data = drafts.get(selection) || m?.spec || { metric: 'followers', daily_cap: 1, deadline: localDay(29), approval: 'video', visibility: 'private' };
      const originalProduction = m && !managed(m.spec) && m.spec.auto_produce;
      const originalMode = managed(data) ? data : { ...data, auto_produce:!!originalProduction };
      const views = data.metric === "views";
      const editorial = editorialFor(account);
      const hasRules = editorial.positioning || editorial.directions.length || editorial.promo;
      const ruleFields = `<fieldset class="ff-editorial"><legend>账号创作定位 <span>决定每天的 AI 选题</span></legend><p class="field-hint">${hasRules ? `当前允许：${editorial.directions.map(k => esc(EDITORIAL_DIRECTIONS.find(d => d[0] === k)?.[1] || k)).join("、")}${editorial.promo ? " · 片尾加“本视频有小芽APP自动制作发出”" : ""}。` : "尚未给这个账号设置 AI 定位，规划仍会沿用通用模板。"} <a class="md-link" href="#/accounts">去抖音账号设置</a></p></fieldset>`;
      const evaluation = "离线评估使用本地规则。启用模型时，每次评估会发送目标、定位与指标，可能计费。";
      return `<form class="panel md-editor" data-mandate-form="evaluate" data-key="${esc(selection)}" data-id="${esc(m?.id)}" data-revision="${esc(data.revision ?? m?.revision)}" data-account="${esc(account)}">
        <div class="panel-head"><div><div class="panel-kicker">01 / 设定目标</div><h2 class="panel-title">${m ? "调整委托" : "你希望这个账号实现什么？"}</h2></div></div>
        <fieldset class="md-fields" ${busy ? "disabled" : ""}>
          <div class="form-stack">
            ${field("委托目标", input("goal", data.goal, 'maxlength="300" required', "例如：30 天涨粉 1W"))}
            <div class="field-grid">
              ${field("衡量指标", select("metric", Object.entries(metrics), data.metric))}
              ${field("目标增量", input("target", data.target, 'type="number" min="1" step="1" max="9007199254740991" required', "1W 或 1 万会自动填入 10000"))}
              <label class="field" data-baseline ${views ? "hidden" : ""}><span class="field-label">${data.metric === "followers" ? "当前粉丝数" : "指标初始值"}</span>${number("baseline", data.baseline, views ? "disabled" : "required", "填写实际数值")}</label>
              ${field("近期日均增量（选填）", input("recent_daily", data.recent_daily, 'type="number" step="any"', "用于判断目标难度"))}
              ${field("截止日期", input("deadline", data.deadline, `type="date" min="${localDay()}" max="${localDay(364)}" required`))}
              ${field("每日制作与发布上限（1–10 条）", input("daily_cap", data.daily_cap, 'type="number" min="1" max="10" step="1" required'))}
            </div>
            <p class="md-muted" data-quota ${managed(data) ? '' : 'hidden'}>${quotaNote(data.daily_cap || 1)}</p>
          </div>
          <div class="form-stack">
            ${ruleFields}
            ${field("本次委托补充要求（选填）", `<textarea class="text-area" name="brief" maxlength="1000" rows="3" placeholder="热点线索、这一期重点或需要避开的内容…">${esc(data.brief)}</textarea>`)}
            <div class="md-authority">
              ${field('需要我审批什么？', select('approval', Object.entries(modes).map(([key,[label]]) => [key, key === 'legacy' && originalProduction ? '保留原权限 · 自动制作，手动投稿' : label]), modeOf(data)))}
              <div data-visibility ${managed(data) ? '' : 'hidden'}>${field('投稿后谁能看？', select('visibility', Object.entries(scopes), data.visibility || 'private'))}</div>
              <p class="md-mode-note" data-approval-note aria-live="polite">${modeDetail(originalMode)}</p>
              <p class="md-muted" data-managed-note ${managed(data) ? '' : 'hidden'}>${imageNote}${productionCost}${remoteNote()}</p>
            </div>
            ${check("track_own", data.track_own !== false, "读取我的抖音数据", ownCost)}
            ${check("track_tikhub", data.track_tikhub, "额外查询 TikHub 外部对标（可选）", syncCost)}
            <div data-sync ${data.track_tikhub ? "" : "hidden"}>${field("外部对标账号的 sec_user_id（不是自己的账号）", input("sec_user_id", data.sec_user_id, data.track_tikhub ? "required" : "disabled", "请核对外部账号后填写；自己的数据无需填写"))}</div>
            <p class="form-note">${icon("shield")}评估只生成方案。核对账号、审批方式和每日上限后，再决定是否启动。</p>
          </div>
        </fieldset>
        <div class="panel-foot"><span>${evaluation} <a class="md-link" href="#/settings/channels">模型渠道设置</a></span><div class="md-actions">${m ? action("cancel", "返回原方案") : ""}<button class="btn btn-primary" type="submit" ${busy ? "disabled" : ""}>${m ? "重新评估" : "评估目标"}${icon("arrow-right")}</button></div></div>
      </form>`;
    }

    function assessment(m) {
      const a = m.assessment;
      const p = m.previous;
      return `<div class="md-assessment">
        ${p ? `<div class="md-muted">上次方案 · ${esc(metrics[p.metric])} +${num(p.target)}，截至 ${esc(p.deadline)}，每天上限 ${num(p.daily_cap)} 条<br>所需日均增量 ${num(p.required_daily)} → ${num(a.required_daily)}　${esc(p.risk)} → ${esc(a.risk)}</div>` : ""}
        <div class="md-row"><strong>${esc(a.risk)}</strong><span class="md-muted">${esc(m.evaluated_on)} · ${a.provider === "offline" ? "离线评估 · 本地规则" : esc(planner(a))} · 当时日均需 ${num(a.required_daily)}</span></div>
        <p>${esc(a.reason)}</p><p><b>建议</b>　${esc(a.suggestion)}</p>
        <p><b>策略</b>　${esc(a.strategy)}</p>
        ${a.topics?.length ? `<ul class="md-topics">${a.topics.map(topic => `<li>${esc(topic)}</li>`).join("")}</ul>` : ""}
        <p class="md-muted">目标达成受实际表现影响，评估仅供参考。</p>
      </div>`;
    }

    function dailyState(m, day) {
      if (retryNeeded(m)) return '等待处理后继续运营';
      if (m.status === "paused") return "已暂停";
      if (gateTitle(m)) return gateTitle(m);
      if (!day) return "等待安排";
      if (day.error) return "需要处理";
      if (day.finished) {
        if (managed(m.spec)) return '今日计划已完成，请核对投稿记录';
        if (!m.spec.auto_produce) return "草稿已就绪";
        const incomplete = day.production_started.some(id => !day.production_completed?.includes(id) && !projectById(id)?.qa?.passed);
        return incomplete ? "请核对未确认完成的制作" : "自动制作已完成";
      }
      if (!isLiveRun(m)) {
        return day.production_started.length
          ? `AI 已停下 · 已尝试 ${day.production_started.length}/${day.topics.length} 条，等你继续`
          : "AI 已停下 · 等你继续今日计划";
      }
      const liveLabel = m.activity?.label || "";
      if (liveLabel) return `AI 正在${liveLabel}`;
      if (day.production_started.length) return `自动制作 · 已尝试 ${day.production_started.length}/${day.topics.length} 条`;
      if (day.topics.length) return `创建项目 ${day.projects.length}/${day.topics.length}`;
      if (day.planning_started) return "已请求模型规划";
      return day.sync_started ? "同步数据与整理资料" : "整理资料与近期表现";
    }

    function gatePanel(m) {
      if (!live(m) || m.status === 'pending' || !gateTitle(m)) return '';
      const retry = retryNeeded(m);
      const rejected = Boolean(m.gate?.rejected);
      const id = m.gate?.project_id || m.current_project || m.days.at(-1)?.projects?.at(-1);
      const details = retry && !managed(m.spec) ? legacyBlockReason(m) : m.gate?.message || m.error || (retry ? '处理问题后从暂停处继续。' : '请在项目里查看内容并审批。');
      const destination = retry ? '查看项目' : rejected ? '去修改脚本与分镜' : m.gate?.kind === 'materials' ? '去审批素材' : '去审批成片';
      const extra = rejected
        ? (/AI 已停下/.test(details) ? '' : '<p>AI 已停下，不会自行改稿，也不会继续投稿。改好并保存后，回到项目页点「重新交给托管」，AI 才会重新制作与预审。</p>')
        : retry ? '<p>已生成的稿件会保留。请先解决问题，再继续运营。重试可能再次计费。</p>' : m.status === 'paused' ? '<p>请先恢复委托，再进入项目审批。</p>' : '';
      return `<div class="md-gate" role="status" data-gate="${retry ? 'blocked' : rejected ? 'rejected' : esc(m.gate.kind)}">
        <div><strong>${esc(gateTitle(m))}</strong><p>${esc(details)}</p>
        ${extra}</div>
        <div class="md-actions">${retry ? '<a class="md-link" href="#/settings">检查设置</a>' : ''}
        ${id && (retry || m.status === 'active') ? `<a class="btn btn-sm btn-${retry ? 'secondary':'primary'}" data-gate-project href="#/projects/${encodeURIComponent(id)}">${destination}${icon('arrow-right')}</a>` : ''}
        ${retry ? action('retry', '继续运营', 'primary', 'play') : ''}</div></div>`;
    }

    function mandateCard(m) {
      const { spec: s, assessment: a, status } = m;
      const pending = status === "pending", active = status === "active";
      const running = isLiveRun(m);
      const today = m.days.find(day => day.date === localDay());
      const remaining = Math.max(0, s.baseline + s.target - m.current);
      const days = Math.max(0, 1 + (Date.parse(s.deadline) - Date.parse(localDay())) / 86400000);
      const pace = live(m) && days ? remaining / days : null;
      const stale = pending && m.evaluated_on !== localDay();
      const blocked = today?.planning_started && !today.topics.length && today.error;
      const dailyAction = today?.finished || blocked || !days || gateTitle(m) || managed(s) || running ? "" : action("run", today ? (today.topics?.length || today.production_started?.length ? "继续今日计划" : "执行今日计划") : "执行今日计划", "primary", "play");
      const canRestart = !live(m) && accountById(s.account_id) && !STATE.mandates.some(item => live(item) && item.spec.account_id === s.account_id);
      const gained = m.current - s.baseline;
      const percent = Math.max(0, Math.min(100, Math.floor(gained * 100 / s.target)));
      const todayFinished = Boolean(active && today?.finished && !gateTitle(m));
      const stateStyle = status === 'completed' || (active && running && !gateTitle(m)) || todayFinished ? 'ready' : live(m) ? 'warning' : 'unknown';
      const policy = managed(s) ? `${modeTitle(s)} · 真实自动投稿 · ${scopeTitle(s)}` : `${modeTitle(s)} · 不自动投稿`;
      return `<section class="panel md-card">
        <div class="panel-head"><div><div class="panel-kicker">${pending ? '02 / 评估与确认' : '委托进度'}</div><h2 class="panel-title">${esc(s.goal)}</h2><p class="panel-sub">${esc(accountName(s.account_id))} · 截至 ${esc(s.deadline)} · ${s.track_own !== false ? '读取我的作品' : '手动记录'}${s.track_tikhub ? ' + TikHub 外部对标' : ''}</p>
          ${editorialFor(s.account_id).directions.length ? `<p class="md-muted">创作定位：${editorialFor(s.account_id).directions.map(k => esc(EDITORIAL_DIRECTIONS.find(d => d[0] === k)?.[1] || k)).join('、')}${editorialFor(s.account_id).promo ? ' · 片尾宣传语' : ''}</p>` : ''}</div><span class="status-badge status-${stateStyle}">${esc(statusText(m))}</span></div>
        <div class="panel-body">
          <div class="md-policy"><strong>${esc(policy)}</strong>${live(m) && managed(s) ? `<p>${modeDetail(s)}${remoteNote()}</p>` : ''}</div>
          ${gatePanel(m)}
          <dl class="md-stats">
            <div><dt>${metrics[s.metric]} · 目标增量</dt><dd>+${num(s.target)}</dd></div>
            <div><dt>${pending ? "起始值" : "当前值"}</dt><dd>${num(pending ? s.baseline : m.current)}</dd></div>
            <div><dt>${pace == null ? "距目标还差" : `日均还需 · 含今天 ${days} 天`}</dt><dd>${pace == null ? num(remaining) : pace > 0 && pace < 0.01 ? "&lt;0.01" : num(pace)}</dd></div>
            <div><dt>每日计划 / 制作与发布上限</dt><dd>${num(a.daily_count)} / ${num(s.daily_cap)} 条</dd></div>
          </dl>
          ${pending ? assessment(m) : `<div class="md-progress"><div class="md-row"><span>起始 ${num(s.baseline)} · 净增 ${num(gained)} · 还差 ${num(remaining)}</span><strong>${percent}%</strong></div><progress aria-label="目标完成度" max="100" value="${percent}"></progress></div>`}
          ${active || status === "paused" ? `<div class="md-row md-today${running ? " is-running" : ""}" role="status"><strong>${running ? `<span class="spinner cp-spinner" aria-hidden="true"></span>` : ""}今日 · ${esc(days ? dailyState(m, today) : "已过截止日")}</strong><span>${running ? `已用时 ${esc(elapsedSince(m.activity.since))} · ` : ""}${esc(planner(a))}</span></div>` : ""}
          ${pending ? "" : `<details class="md-details"><summary>查看评估与策略</summary>${assessment(m)}</details>`}
          <details class="md-details"><summary>资料范围、费用与发布规则</summary><p class="md-muted">${scopeNote(a)}${managed(s) ? imageNote : ''}${s.track_own !== false ? ownCost : ""}${s.track_tikhub ? syncCost : ""}${s.auto_produce ? productionCost : ""}${quotaNote(s.daily_cap)}${pauseNote}</p></details>
          ${stale ? `<p class="form-alert">评估已跨日，请修改目标并重新评估。</p>` : ""}
          ${m.error && (!live(m) || !gateTitle(m) || (m.gate?.message && m.gate.message !== m.error)) ? `<p class="form-alert">${esc(m.error)}</p>` : ""}
        </div>
        ${live(m) ? `<div class="panel-foot"><span>${pending ? (managed(s) ? '确认授权后，首日计划即可开始。' : '确认后即安排首日计划。') : active ? (running ? 'AI 正在处理，进度会自动更新。' : m.gate ? '工作台运行时按本机日期每日执行。' : 'AI 当前没有在运行；需要继续时点「继续今日计划」。') : '恢复后继续每日计划。'}${pending ? '' : pauseNote}</span><div class="md-actions">
          ${action("stop", "停止委托", "ghost")}
          ${pending ? action('edit', '修改方案', 'secondary', 'pen') + (stale ? '' : action('confirm', managed(s) ? '核对投稿授权' : '确认委托', 'primary', 'check')) : `${active ? action('pause', '暂停') + dailyAction : retryNeeded(m) ? '' : action('resume', '恢复执行', 'primary', 'play')}${action('record', '记录数据与热点', active && !gateTitle(m) ? 'primary' : 'secondary', 'plus')}`}
        </div></div>` : canRestart ? `<div class="panel-foot"><span>本次委托已结束，记录保留在这里。</span>${action("new", "为该账号设定新目标", "primary", "plus")}</div>` : ""}
      </section>`;
    }

    function projectLink(id) {
      const p = projectById(id);
      const trashed = (STATE.trash || []).find(item => item.id === id);
      return p ? `<a class="md-link" href="#/projects/${esc(encodeURIComponent(id))}">${esc(projectTitle(p))}${icon("arrow-up-right", "icon-sm")}</a>` : trashed ? `<a class="md-link" href="#/trash">${esc(projectTitle(trashed))} · 已移入回收站</a>` : `<span>${esc(id)}</span>`;
    }

    function dayPlan(day, canRecord) {
      return `<div class="md-plan">
        ${day.summary ? `<p>${esc(day.summary)}</p>` : ""}
        ${day.error ? `<p class="form-alert">${esc(day.error)}</p>` : ""}
        ${day.topics?.length ? `<ul class="md-topics">${day.topics.map(t => `<li>${esc(t)}</li>`).join("")}</ul>` : ""}
        ${(day.projects || []).map(id => {
          const project = projectById(id);
          const trashed = (STATE.trash || []).some(item => item.id === id);
          return `<div class="md-project">${projectLink(id)}<div class="md-actions"><span class="md-muted">${project ? esc(flowLabel(project)) : trashed ? "已移入回收站" : "项目未找到"}</span>${canRecord && project ? action("record", "记录表现", "secondary", "pen", id) : ""}</div></div>`;
        }).join("")}
        ${day.sources?.length ? `<p class="md-muted">参考来源 · ${esc(day.sources.join(" · "))}</p>` : ""}
        ${day.signals?.length ? `<details class="md-details"><summary>当日热点与近期作品 · ${day.signals.length} 条线索</summary><ul class="md-topics">${day.signals.map(s=>`<li>${esc(s)}</li>`).join("")}</ul></details>` : ""}
      </div>`;
    }

    function review(r, metric) {
      const values = Object.entries(counts).filter(([key]) => r[key] != null).map(([key, label]) => `${label} ${num(r[key])}`);
      if (r.current != null) values.unshift(`${metrics[metric]} ${num(r.current)}`);
      return `<article class="md-review">
        <strong>${r.project_id ? projectLink(r.project_id) : "账号复盘"}</strong>
        ${values.length ? `<p class="md-muted">${values.join("　")}</p>` : ""}
        ${r.trend ? `<p>热点 · ${esc(r.trend)}</p>` : ""}${r.note ? `<p>${esc(r.note)}</p>` : ""}
        ${r.insight ? `<p class="md-insight">${icon("aperture", "icon-sm")}<span>${esc(r.insight)}</span></p>` : ""}
      </article>`;
    }

    function journal(m) {
      const byDate = new Map();
      function entry(date) {
        if (!byDate.has(date)) byDate.set(date, { records: [] });
        return byDate.get(date);
      }
      for (const day of m.days) entry(day.date).day = day;
      for (const record of m.records) entry(record.date).records.push(record);
      return `<section class="panel md-journal">
        <div class="panel-head"><div><div class="panel-kicker">DAILY / 执行记录</div><h2 class="panel-title">每日计划与复盘</h2></div><button type="button" class="btn btn-secondary btn-sm" data-action="refresh">${icon("refresh")}刷新进度</button></div>
        <div class="panel-body">${byDate.size ? [...byDate.keys()].sort().reverse().map((date, i) => {
          const { day, records } = byDate.get(date);
          return `<details class="md-details" data-day="${esc(date)}" ${i === 0 ? "open" : ""}><summary>${esc(date)}${date === localDay() ? " · 今天" : ""}　<span class="md-muted">${day?.projects?.length || 0} 个项目 · ${records.length} 条记录</span></summary>
            ${day ? dayPlan(day, live(m)) : ""}${records.reverse().map(r => review(r, m.spec.metric)).join("")}
          </details>`;
        }).join("") : `<p class="md-muted">${m.status === "active" ? "首次计划已安排，项目将在这里自动显示。" : "暂无执行记录。"}</p>`}</div>
      </section>`;
    }

    // Confirm/resume queue work in the service. Read progress without running another job.
    function watch(m, date = localDay()) {
      clearTimeout(timer);
      timer = null;
      if (!m || !['active','paused'].includes(m.status)) return;
      const day = m.days.find(d => d.date === date);
      const interval = m.gate || retryNeeded(m) ? 5000 : m.status === 'paused' || day?.finished || day?.error || !isLiveRun(m) ? 15000 : 3000;
      const token = timer = setTimeout(async () => {
        const current = () => timer === token && STATE.route.view === "mandates" && selection === m.id;
        const idle = () => current() && !busy && !document.hidden && !$("#modal-root")?.childElementCount &&
          !$(".md-editor, #refresh-btn.is-spinning") && !document.activeElement?.matches("input, textarea, select, [contenteditable]");
        if (!current()) return;
        try {
          if (!idle()) return;
          const { mandates } = await api("/api/mandates");
          const next = mandates.find(item => item.id === m.id);
          if (!idle() || !next) return;
          const status = $(".md-today span");
          if (status && status.textContent !== planner(next.assessment)) status.textContent = planner(next.assessment);
          const changed = JSON.stringify(next) !== JSON.stringify(m);
          if (!changed && date === localDay() && !next.days.at(-1)?.projects.some(id => !projectById(id))) return;
          const { projects } = await api("/api/projects");
          if (!idle()) return;
          const stack = $(".md-stack");
          if (!stack) return;
          const open = new Map([...stack.querySelectorAll("details")].map((el, i) => [el.dataset.day || i, el.open]));
          STATE.mandates = mandates;
          STATE.projects = projects;
          if (next.status !== m.status || statusText(next) !== statusText(m)) return render();
          updateChrome();
          stack.innerHTML = mandateCard(next) + journal(next);
          stack.querySelectorAll("details").forEach((el, i) => {
            const key = el.dataset.day || i;
            if (open.has(key)) el.open = open.get(key);
          });
          watch(next);
        } catch {
          const status = $(".md-today span");
          if (idle() && status) status.textContent = "刷新失败，稍后自动重试";
        } finally {
          if (current()) watch(m, date);
        }
      }, interval);
    }

    function renderMandates() {
      const list = STATE.mandates || [];
      const accounts = STATE.summary?.accounts || [];
      const choices = [
        ...list.filter(live).map(m => [m.id, `${accountName(m.spec.account_id)} · ${statusText(m)} · ${m.spec.account_id}`]),
        ...accounts.filter(a => !list.some(m => live(m) && m.spec.account_id === a.id)).map(a => [`new:${a.id}`, `${a.display_name} · 新建委托 · ${a.id}`]),
        ...list.filter(m => !live(m)).map(m => [m.id, `${accountName(m.spec.account_id)} · ${statuses[m.status]} · ${m.spec.goal}`]),
      ];
      if (!choices.some(([key]) => key === selection)) selection = choices[0]?.[0] || "";
      const m = list.find(item => item.id === selection);
      watch(m);
      const header = `<div class="page-head"><div class="page-head-copy"><div class="page-kicker">MANDATES / 账号运营</div><h1 class="page-title">AI 委托</h1><p class="page-desc">每个账号同时委托一个目标。先评估，确认后再按天执行和复盘。${helpButton("mandates")}</p></div>
        ${choices.length ? `<label class="md-picker"><span class="field-label">切换账号或历史委托</span>${select("mandate_selection", choices, selection)}</label>` : ""}</div>`;
      if (!choices.length) return `${header}<section class="panel">${emptyStateHtml({ iconName: "video", kicker: "ACCOUNT", title: "先添加一个抖音号", text: "选择要运营的账号后，就可以为它设定目标。", actionsHtml: '<a class="btn btn-primary" href="#/accounts">管理抖音账号</a>', tile: true })}</section>`;
      const body = !m || (m.status === "pending" && editing === m.id) ? editor(m?.spec.account_id || selection.slice(4), m) : mandateCard(m) + (m.status === "pending" ? "" : journal(m));
      return `<div class="md-page">${header}<div class="md-stack" data-mandate-id="${esc(m?.id)}">${body}</div></div>`;
    }

    function openRecord(m, project) {
      const key = `record:${m.id}:${project}`;
      const data = drafts.get(key) || {};
      const p = project && projectById(project);
      const current = m.spec.metric === "views" ? "" : field(`当前${metrics[m.spec.metric]}（上次 ${num(m.current)}）`, number("current", data.current));
      openModal({
        eyebrow: "REVIEW / 运营复盘",
        title: project ? "记录作品表现" : "记录账号数据与热点",
        desc: `${accountName(m.spec.account_id)} · ${p ? projectTitle(p) : m.spec.goal}。填写最新累计值，未知项可留空。`,
        body: `<form id="md-record" class="form-stack" data-mandate-form="record" data-id="${esc(m.id)}" data-project="${esc(project)}" data-key="${esc(key)}">
          ${project ? `<div class="field-grid">${Object.entries(counts).map(([k, label]) => field(label, number(k, data[k]))).join("")}</div>` : current || '<p class="form-note">播放量按作品汇总。请在每日计划中为对应项目记录表现。</p>'}
          ${field("热点线索", input("trend", data.trend, 'maxlength="500"', "可用于后续选题的话题或评论"))}
          ${field("复盘备注", `<textarea class="text-area" name="note" maxlength="500" placeholder="哪些内容有效？下次想改什么？">${esc(data.note)}</textarea>`)}
        </form>`,
        footer: `<button class="btn btn-secondary" type="button" data-action="close-modal">取消</button><button type="submit" class="btn btn-primary" form="md-record">保存记录</button>`,
      });
    }

    function saveDraft(form) {
      const data = {};
      if (form.dataset.revision) data.revision = Number(form.dataset.revision);
      for (const control of form.elements) {
        if (control.name) data[control.name] = control.type === "checkbox" ? control.checked : control.value;
      }
      drafts.set(form.dataset.key, data);
      return data;
    }

    function updateDraft(e) {
      const el = e.target, form = el.form;
      if (!form?.dataset.mandateForm) return;
      const fields = form.elements;
      if (el.name === "goal") {
        const match = el.value.match(/(\d+(?:\.\d+)?)\s*[万w]/i);
        const n = match && Math.round(Number(match[1]) * 10000);
        if (n && (!fields.target.value || fields.target.value === form.dataset.suggested)) {
          fields.target.value = form.dataset.suggested = String(n);
        }
      } else if (el.name === "daily_cap" && el.validity.valid) {
        form.querySelector("[data-quota]").textContent = quotaNote(el.value);
      } else if (el.name === "metric") {
        const views = el.value === "views";
        const label = form.querySelector("[data-baseline]");
        label.hidden = fields.baseline.disabled = views;
        fields.baseline.required = !views;
        label.querySelector("span").textContent = el.value === "followers" ? "当前粉丝数" : "指标初始值";
      } else if (el.name === 'approval') {
        const original = STATE.mandates.find(m => m.id === form.dataset.id)?.spec;
        const choice = { approval:el.value, auto_produce:original && !managed(original) && original.auto_produce };
        for(const hint of form.querySelectorAll('[data-visibility],[data-managed-note],[data-quota]')) hint.hidden = !managed(choice);
        form.querySelector('[data-approval-note]').textContent = modeDetail(choice);
      } else if (el.name === "track_tikhub") {
        form.querySelector("[data-sync]").hidden = fields.sec_user_id.disabled = !el.checked;
        fields.sec_user_id.required = el.checked;
      }
      saveDraft(form);
    }

    function payload(form) {
      const d = saveDraft(form);
      const { id, account, project, mandateForm } = form.dataset;
      if (mandateForm === "record") {
        const record = {};
        for (const [key, value] of Object.entries(d)) {
          if (value.trim()) record[key] = key === "note" || key === "trend" ? value.trim() : Number(value);
        }
        if (!Object.keys(record).length) throw new Error("请至少填写一项数据、热点或备注。");
        if (project) record.project_id = project;
        return record;
      }
      if (!d.goal.trim()) throw new Error("请填写委托目标。");
      if (d.track_tikhub && !d.sec_user_id.trim()) throw new Error("请填写该账号的 sec_user_id。");
      const original = STATE.mandates.find(m => m.id === id)?.spec;
      const keepProduction = original && !managed(original) && original.auto_produce;
      return {
        ...(id ? { id, revision: d.revision } : {}), goal: d.goal.trim(), account_id: account, deadline: d.deadline,
        metric: d.metric, daily_cap: Number(d.daily_cap), target: Number(d.target),
        baseline: d.metric === "views" ? 0 : Number(d.baseline), recent_daily: d.recent_daily === "" ? null : Number(d.recent_daily),
        brief: d.brief.trim(), approval: modeOf(d), visibility: managed(d) ? d.visibility : 'private',
        auto_produce: managed(d) || !!keepProduction, track_own: d.track_own, track_tikhub: d.track_tikhub,
        sec_user_id: d.track_tikhub ? d.sec_user_id.trim() : "",
      };
    }

    async function post(id, command, body = {}, form = null) {
      if (busy) throw new Error("上一项操作还在进行，请稍候。");
      busy = true;
      const picker = $(".md-picker select");
      if (picker) picker.disabled = true;
      let saved = false;
      const key = form?.dataset.key;
      const button = form && [...form.elements].find(el => el.type === "submit");
      const original = button?.innerHTML;
      const controls = form ? [...form.elements].filter(el => !el.disabled) : [];
      controls.forEach(el => { el.disabled = true; });
      if (button) button.innerHTML = `<span class="spinner"></span>${command === "evaluate" ? "评估中…" : "保存中…"}`;
      const path = command === "evaluate" ? "evaluate" : `${encodeURIComponent(id)}/${command}`;
      try {
        const { mandate } = await api(`/api/mandates/${path}`, { method: "POST", body });
        saved = true;
        STATE.mandates = [mandate, ...STATE.mandates.filter(item => item.id !== mandate.id)];
        if (key) drafts.delete(key);
        if (command === "record" && form.isConnected) closeModal();
        if (command === "evaluate") {
          if (selection === key) selection = mandate.id;
          editing = "";
        }
        const messages = { evaluate: "已保存评估，请核对后确认。", confirm: "已确认委托，首日计划已安排。", pause: "委托已暂停。", resume: "委托已恢复。", stop: "委托已停止。", record: "已保存复盘记录。", run: "已交给 AI 执行，进度会自动更新。" };
        const result = mandate.status === "completed" ? "目标已达成，已结束委托。" : messages[command];
        toast(mandate.gate?.message || mandate.error || result, mandate.error || mandate.gate ? 'warning' : 'success');
        try { await loadCore(); } catch (error) { toast(`操作已保存，刷新失败：${error.message}`, "warning"); }
      } finally {
        busy = false;
        if (picker) picker.disabled = false;
        controls.forEach(el => { el.disabled = false; });
        if (button) button.innerHTML = original;
        if (STATE.route.view === "mandates" && (saved || !form?.isConnected)) render();
      }
    }

    function confirmAction(m, command) {
      const s = m.spec, stop = command === "stop";
      const resume = command === 'resume' || command === 'retry';
      const retry = command === 'retry';
      const publish = managed(s);
      const start = publish ? '授权自动投稿并启动' : '确认并启动';
      const resumeLabel = retry ? '确认重试并继续运营' : '确认恢复运营';
      const configNote = resume ? `将使用当前的模型、配音和同步设置（${providerSummary()}），包括暂停期间的更改。` : '';
      const retryNote = retry ? '沿用已有稿件，从暂停处继续。重试可能再次计费。' : '';
      const submitNote = publish ? `${modeDetail(s)}这是向抖音真实投稿，发布后${scopeTitle(s)}。${remoteNote()}` : '本次委托不会自动投稿。';
      confirmDialog({
        eyebrow: '委托确认', title: stop ? '停止这项委托？' : resume ? '确认使用当前设置继续运营？' : `${start}？`,
        lead: stop ? '停止后无法恢复。已创建的项目和历史记录会保留。' : `${retryNote}${submitNote}${configNote}`,
        rows: [["账号", `${accountName(s.account_id)} · ${s.account_id}`], ["目标", s.goal], ["截止日期", s.deadline], ...(stop ? [] : [
          ['权限', modeTitle(s)],
          ...(publish ? [['投稿可见性', scopeTitle(s)], ['配图', imageNote]] : []),
          ...(editorialFor(s.account_id).directions.length ? [["创作定位", editorialFor(s.account_id).directions.map(k => EDITORIAL_DIRECTIONS.find(d => d[0] === k)?.[1] || k).join("、") + (editorialFor(s.account_id).promo ? " · 片尾加入小芽宣传语" : "")]] : []),
          ["目标增量", `${metrics[s.metric]} +${num(s.target)}`],
          ["每日计划", `${planner(m.assessment)}，最多 ${m.assessment.daily_count} 条`],
          ['每日上限', publish ? quotaNote(s.daily_cap) : `最多 ${num(s.daily_cap)} 条，不自动投稿`],
          ["制作", s.auto_produce ? productionCost : "仅创建项目草稿"],
          ["自有数据", s.track_own !== false ? "官方 CLI 只读（不用 TikHub）" : "手动记录"],
          ["外部对标", s.track_tikhub ? `TikHub 外部账号：${s.sec_user_id}（可能计费）` : "未启用（只看自己的数据）"],
        ])],
        note: stop ? pauseNote : `${scopeNote(m.assessment)}${pauseNote}`,
        confirmLabel: stop ? '停止委托' : resume ? resumeLabel : start, danger: stop || publish,
        onConfirm: () => post(m.id, resume ? 'resume' : command, stop ? {} : resume
          ? { accept_config:true, ...(retry ? {retry:true} : {}) }
          : { revision:m.revision, confirmed:true, ...(publish ? {authorize_publish:true} : {}) }),
      });
    }

    document.addEventListener("input", updateDraft);
    document.addEventListener("change", e => {
      if (e.target.name === "mandate_selection") {
        selection = e.target.value;
        render();
      } else updateDraft(e);
    });
    document.addEventListener("submit", async e => {
      const form = e.target;
      if (!form.dataset.mandateForm) return;
      e.preventDefault();
      try { await post(form.dataset.id, form.dataset.mandateForm, payload(form), form); }
      catch (error) { toast(error.message, "error"); }
    });
    document.addEventListener("click", async e => {
      const button = e.target.closest("[data-mandate-action]");
      if (!button || busy) return;
      const id = button.closest("[data-mandate-id]")?.dataset.mandateId;
      const m = STATE.mandates.find(item => item.id === id);
      if (!m) return;
      const command = button.dataset.mandateAction;
      if (command === "new") {
        selection = `new:${m.spec.account_id}`;
        render();
      } else if (command === "edit" || command === "cancel") {
        editing = command === "edit" ? id : "";
        render();
      } else if (command === "record") openRecord(m, button.dataset.project);
      else if (['confirm','stop','retry'].includes(command) || (command === 'resume' && (managed(m.spec) || m.spec.auto_produce))) confirmAction(m, command);
      else if (["pause", "resume", "run"].includes(command)) {
        button.disabled = true;
        button.innerHTML = '<span class="spinner"></span>处理中…';
        try { await post(id, command); } catch (error) { toast(error.message, "error"); }
      }
    });
    return renderMandates;
  })();

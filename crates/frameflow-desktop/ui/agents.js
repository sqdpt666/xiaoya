  // Agent team orchestration page: declarative blueprints (OCCA-style agents
  // and tasks), a leader -> specialists tree, staged runs and a live board.
  // Everything shown here is derived from real project artifacts or persisted
  // run records; human review and publishing stay on the project page.
  const AGENTS_STATE = {
    overview: null,
    teamsView: null,
    error: "",
    projectId: "",
    teamData: null,
    teamProjectId: "",
    teamSig: "",
    teamError: "",
    teamLoading: false,
    busy: false,
    pollTimer: null,
    draft: null,
    draftKey: "",
    draftError: "",
    draftBusy: false,
    copiedFrom: "",
  };

  const AGENTS_STEP_STATUS = {
    done: "已完成",
    ready: "可执行",
    running: "进行中",
    pending: "等前一步",
    waiting_human: "等你确认",
    waiting: "待确认",
    blocked: "需要处理",
    failed: "失败",
    skipped: "已跳过",
  };

  const AGENTS_AGENT_STATUS = {
    working: "进行中",
    ready: "已就绪",
    done: "已完成",
    waiting: "等前一步",
    blocked: "需要处理",
    human: "等你确认",
  };

  const AGENTS_RUN_STATUS = {
    running: "运行中",
    ready: "可继续",
    waiting_human: "等你确认",
    waiting_confirm: "待你确认执行",
    completed: "已完成",
    failed: "已停下",
    cancelled: "已停止",
  };

  const AGENTS_STATUS_KEY = {
    running: "running",
    ready: "ready",
    waiting_human: "waiting_human",
    waiting_confirm: "human",
    completed: "done",
    failed: "failed",
    cancelled: "muted",
  };

  const AGENTS_COST_LABEL = {
    local: "本地 · 免费",
    paid: "可能计费",
    human: "人工关口",
  };

  function agentsGlyph(agent) {
    const map = {
      director: "◆",
      writer: "✎",
      art: "▣",
      voice: "♪",
      qa: "✓",
      editor: "✂",
      reviewer: "◎",
      producer: "✦",
      planner: "◈",
    };
    if (agent?.role === "leader") return "◆";
    return map[agent?.id] || String(agent?.name || "•").slice(0, 1);
  }

  function agentsAvatar(agent, extra = "") {
    return `<span class="ag-avatar${agent?.role === "leader" ? " ag-avatar--leader" : ""}${extra ? " " + extra : ""}" aria-hidden="true">${esc(agentsGlyph(agent))}</span>`;
  }

  function agentsStepLabel(status) {
    return AGENTS_STEP_STATUS[status] || status || "未开始";
  }

  function agentsRunStatusLabel(status) {
    return AGENTS_RUN_STATUS[status] || status || "";
  }

  function agentsStatusKey(status) {
    if (status in AGENTS_STATUS_KEY) return AGENTS_STATUS_KEY[status];
    return status || "muted";
  }

  function agentsActionInfo(actionId) {
    const actions = AGENTS_STATE.teamsView?.actions || [];
    return actions.find((action) => action.id === actionId) || null;
  }

  function agentsTeamById(id) {
    const teams = AGENTS_STATE.teamsView?.teams || [];
    return teams.find((team) => team.id === id) || null;
  }

  function agentsActionLabel(actionId) {
    return agentsActionInfo(actionId)?.label || actionId || "";
  }

  function agentsModeLabel(mode, actionId) {
    const info = agentsActionInfo(actionId);
    if (info?.human_gate || mode === "human") return "人工关口";
    if (mode === "confirm") return "执行前确认";
    return "自动执行";
  }

  function agentsAgentName(team, id) {
    if (!id) return "主 Agent";
    const agent = (team?.agents || []).find((item) => item.id === id);
    return agent?.name || id;
  }

  function agentsStatusBadge(status, label, cls = "") {
    return `<span class="ag-status ag-status--${esc(agentsStatusKey(status))}${cls ? " " + cls : ""}">${esc(label || agentsStepLabel(status))}</span>`;
  }

  function agentsSignature(data) {
    try {
      return JSON.stringify({ team: data?.team ?? null, suggestions: data?.suggestions || [] });
    } catch (_) {
      return "";
    }
  }

  async function agentsLoadLibrary() {
    const data = await api("/api/teams");
    AGENTS_STATE.teamsView = data;
    return data;
  }

  async function agentsLoadOverview() {
    const data = await api("/api/agents/overview");
    AGENTS_STATE.overview = data;
    return data;
  }

  function agentsPatchOverviewItem(projectId, data) {
    const overview = AGENTS_STATE.overview;
    if (!overview?.projects) return;
    const item = overview.projects.find((entry) => entry.id === projectId);
    if (!item || !data?.team) return;
    const team = data.team;
    const tasks = team.tasks || [];
    const done = tasks.filter((task) => ["done", "skipped"].includes(task.status)).length;
    const activity = team.activity || null;
    const running = Boolean(activity?.running);
    const next = team.next_task || null;
    let status = "pending";
    if (running) status = "running";
    else if (next) {
      if (next.status === "waiting_human") status = "waiting_human";
      else if (next.status === "blocked") status = "failed";
      else if (next.status === "ready" && next.mode === "confirm") status = "waiting_confirm";
      else if (next.status === "ready") status = "ready";
    } else status = "completed";
    item.title = data.project?.title || item.title;
    item.team_id = team.team_id || item.team_id;
    item.team_name = team.blueprint?.name || item.team_name;
    item.leader_name = team.leader?.name || item.leader_name;
    item.status = status;
    item.next_task = next;
    item.done_count = done;
    item.total_count = tasks.length;
    item.running = running;
    item.activity = activity;
    const stats = overview.stats || {};
    stats.running = overview.projects.filter((entry) => entry.running).length;
    stats.waiting = overview.projects.filter((entry) => {
      if (entry.running || !entry.next_task) return false;
      const task = entry.next_task;
      return ["waiting_human", "blocked"].includes(task.status) || (task.status === "ready" && task.mode === "confirm");
    }).length;
    stats.projects = overview.projects.length;
    overview.stats = stats;
  }

  async function agentsLoadTeamFor(projectId, { silent = false } = {}) {
    if (!projectId) {
      AGENTS_STATE.teamData = null;
      AGENTS_STATE.teamProjectId = "";
      AGENTS_STATE.teamSig = "";
      return;
    }
    if (!silent) {
      AGENTS_STATE.teamLoading = true;
      AGENTS_STATE.teamError = "";
      AGENTS_STATE.teamProjectId = projectId;
      render();
    }
    try {
      const data = await api(`/api/projects/${encodeURIComponent(projectId)}/team`);
      if (AGENTS_STATE.projectId !== projectId) return;
      AGENTS_STATE.teamData = data;
      AGENTS_STATE.teamSig = agentsSignature(data);
      AGENTS_STATE.teamError = "";
      agentsPatchOverviewItem(projectId, data);
    } catch (error) {
      if (AGENTS_STATE.projectId === projectId) {
        AGENTS_STATE.teamError = error.message || String(error);
      }
    } finally {
      if (AGENTS_STATE.teamProjectId === projectId) {
        AGENTS_STATE.teamLoading = false;
        if (STATE.route.view === "agents" && STATE.route.tab !== "teams") render();
        agentsSchedulePoll();
      }
    }
  }

  function agentsEnsureDraft(routeId) {
    const key = routeId || "__new__";
    if (routeId === "new") {
      if (AGENTS_STATE.draft && AGENTS_STATE.draftKey === "__new__") return;
      const standard = agentsTeamById("standard");
      const draft = standard ? JSON.parse(JSON.stringify(standard)) : null;
      if (!draft) return;
      draft.id = "";
      draft.name = AGENTS_STATE.copiedFrom ? `${standard.name} · 副本` : "新团队方案";
      draft.builtin = false;
      draft.description = AGENTS_STATE.copiedFrom ? `基于「${standard.name}」复制，可继续调整。` : draft.description;
      AGENTS_STATE.draft = draft;
      AGENTS_STATE.draftKey = "__new__";
      AGENTS_STATE.draftError = "";
      AGENTS_STATE.copiedFrom = "";
      return;
    }
    if (AGENTS_STATE.draft && AGENTS_STATE.draftKey === routeId) return;
    const team = agentsTeamById(routeId);
    if (!team) {
      AGENTS_STATE.draft = null;
      AGENTS_STATE.draftKey = "";
      return;
    }
    AGENTS_STATE.draft = JSON.parse(JSON.stringify(team));
    AGENTS_STATE.draftKey = routeId;
    AGENTS_STATE.draftError = "";
  }

  async function agentsRoute(route) {
    AGENTS_STATE.error = "";
    if (route.tab === "teams") {
      try {
        await agentsLoadLibrary();
        if (STATE.route !== route) return;
        if (!AGENTS_STATE.overview) {
          try {
            await agentsLoadOverview();
          } catch (_) {
            /* the teams tab still works without the project overview */
          }
        }
        if (STATE.route !== route) return;
        const projects = AGENTS_STATE.overview?.projects || [];
        if (!AGENTS_STATE.projectId || !projects.some((project) => project.id === AGENTS_STATE.projectId)) {
          AGENTS_STATE.projectId = projects[0]?.id || "";
        }
        if (route.id) agentsEnsureDraft(route.id);
        else {
          AGENTS_STATE.draft = null;
          AGENTS_STATE.draftKey = "";
        }
      } catch (error) {
        AGENTS_STATE.error = error.message || String(error);
      }
      render();
      window.scrollTo({ top: 0, behavior: "auto" });
      return;
    }
    AGENTS_STATE.teamError = "";
    try {
      await Promise.all([agentsLoadLibrary(), agentsLoadOverview()]);
      if (STATE.route !== route) return;
      const projects = AGENTS_STATE.overview?.projects || [];
      const wanted = route.id || AGENTS_STATE.projectId;
      const projectId = wanted && (projects.some((project) => project.id === wanted) || route.id) ? wanted : (projects[0]?.id || "");
      AGENTS_STATE.projectId = projectId;
      AGENTS_STATE.teamData = null;
      AGENTS_STATE.teamSig = "";
      if (projectId) {
        await agentsLoadTeamFor(projectId, { silent: false });
        if (STATE.route !== route) return;
      }
    } catch (error) {
      if (STATE.route === route) AGENTS_STATE.error = error.message || String(error);
    }
    render();
    window.scrollTo({ top: 0, behavior: "auto" });
  }

  async function agentsRefreshPage() {
    try {
      if (STATE.route.tab === "teams") {
        await agentsLoadLibrary();
        if (STATE.route.id) agentsEnsureDraft(STATE.route.id);
      } else {
        await Promise.all([agentsLoadLibrary(), agentsLoadOverview()]);
        if (AGENTS_STATE.projectId) {
          await agentsLoadTeamFor(AGENTS_STATE.projectId, { silent: true });
        }
      }
      render();
      toast("已刷新智能体编排数据。", "success");
    } catch (error) {
      toast(error.message || String(error), "error", "刷新失败");
    }
  }

  function agentsSchedulePoll() {
    clearTimeout(AGENTS_STATE.pollTimer);
    AGENTS_STATE.pollTimer = null;
    const route = STATE.route;
    if (route.view !== "agents" || route.tab === "teams") return;
    const data = AGENTS_STATE.teamData;
    const activity = data?.team?.activity;
    const run = data?.team?.run;
    const live = Boolean(activity?.running) || run?.status === "running" || AGENTS_STATE.busy;
    if (!live || !AGENTS_STATE.projectId) return;
    const projectId = AGENTS_STATE.projectId;
    AGENTS_STATE.pollTimer = setTimeout(async () => {
      if (STATE.route.view !== "agents" || STATE.route.tab === "teams" || AGENTS_STATE.projectId !== projectId) return;
      try {
        const next = await api(`/api/projects/${encodeURIComponent(projectId)}/team`);
        if (STATE.route.view !== "agents" || STATE.route.tab === "teams" || AGENTS_STATE.projectId !== projectId) return;
        const wasLive = Boolean(AGENTS_STATE.teamData?.team?.activity?.running || AGENTS_STATE.teamData?.team?.run?.status === "running");
        const nowLive = Boolean(next.team?.activity?.running || next.team?.run?.status === "running");
        const sig = agentsSignature(next);
        AGENTS_STATE.teamData = next;
        AGENTS_STATE.teamError = "";
        agentsPatchOverviewItem(projectId, next);
        if (sig !== AGENTS_STATE.teamSig) {
          AGENTS_STATE.teamSig = sig;
          if (!$("#modal-root")?.childElementCount) render();
        }
        if (wasLive && !nowLive) {
          await agentsLoadOverview().catch(() => {});
          await loadCore().catch(() => {});
          if (STATE.route.view === "agents" && STATE.route.tab !== "teams") render();
          const run = next.team?.run;
          if (run?.status === "failed") toast(run.error || run.summary || "智能体已停下，请查看原因。", "warning", "编排已停下");
          else if (run?.status === "waiting_human" || run?.status === "waiting_confirm") toast(run.summary || "轮到你确认下一步。", "info", "等你确认");
          else if (run?.status === "completed") toast("任务清单已全部完成。", "success", "编排完成");
        }
      } catch (_) {
        /* keep the last usable snapshot */
      }
      agentsSchedulePoll();
    }, 1500);
  }

  // ------------------------------------------------------------------
  // Board rendering
  // ------------------------------------------------------------------

  function agentsPageHead(activeTab) {
    return `<div class="page-head"><div class="page-head-copy">
        <div class="page-kicker">AGENT TEAM / 多智能体编排</div>
        <h1 class="page-title">智能体编排</h1>
        <p class="page-desc">主 Agent 拆解目标并把任务分派给子 Agent；任务清单是声明式蓝图，每一步状态都从真实产物推导。人工审核与发布永远由你把关。${helpButton("agents")}</p>
      </div>
      <div class="page-actions">
        <button class="btn btn-secondary btn-sm" type="button" data-agents-action="reload">${icon("refresh")}刷新</button>
        <a class="btn btn-primary btn-sm" href="#/agents/teams/new">${icon("plus")}新建团队方案</a>
      </div></div>
      <nav class="library-tabs ag-tabs" aria-label="智能体页面">
        <a href="#/agents" ${activeTab === "board" ? 'aria-current="page"' : ""}>编排台</a>
        <a href="#/agents/teams" ${activeTab === "teams" ? 'aria-current="page"' : ""}>团队方案</a>
      </nav>`;
  }

  function agentsStatTile(label, value, foot) {
    return `<div class="ag-stat"><span class="ag-stat-label">${esc(label)}</span><strong class="ag-stat-value">${esc(String(value ?? 0))}</strong><span class="ag-stat-foot">${esc(foot)}</span></div>`;
  }

  function agentsStatsStrip(stats) {
    const data = stats || {};
    return `<section class="ag-stats" aria-label="智能体概览">
      ${agentsStatTile("视频项目", data.projects, "可编排的项目数")}
      ${agentsStatTile("运行中", data.running, "正在执行的编排")}
      ${agentsStatTile("等你确认", data.waiting, "人工关口 / 待确认步骤")}
      ${agentsStatTile("团队方案", data.teams, "内置与自定义蓝图")}
    </section>`;
  }

  function agentsOverviewStatusText(item) {
    if (item?.running && item.activity) return item.activity.label || "正在处理";
    const next = item?.next_task;
    if (!next) return "任务已完成";
    if (next.status === "waiting_human") return next.action === "publish" ? "等你发布" : "等你审核";
    if (next.status === "blocked") return `需要处理：${next.label}`;
    if (next.status === "ready") return next.mode === "confirm" ? `等你确认：${next.label}` : `下一步：${next.label}`;
    return "等前一步";
  }

  function agentsProjectItem(project, active) {
    const done = Number(project.done_count || 0);
    const total = Number(project.total_count || 0);
    const percent = total ? Math.max(0, Math.min(100, Math.round(done * 100 / total))) : 0;
    const key = agentsStatusKey(project.status || (project.running ? "running" : "pending"));
    return `<li><a class="ag-project${active ? " is-active" : ""}" href="#/agents/projects/${encodeURIComponent(project.id)}"${active ? ' aria-current="page"' : ""}>
      <div class="ag-project-top"><span class="ag-dot ag-dot--${esc(key)}" aria-hidden="true"></span><strong>${esc(project.title || project.topic || project.id)}</strong></div>
      <p class="ag-project-team">${esc(project.team_name || "标准创作组")} · ${esc(project.leader_name || "流程主管")}</p>
      <div class="ag-project-foot"><span class="ag-project-status">${esc(agentsOverviewStatusText(project))}</span><span class="ag-project-progress">${done}/${total}</span></div>
      <div class="ag-progress" role="presentation"><span style="width:${percent}%"></span></div>
    </a></li>`;
  }

  function agentsLeaderStatus(team) {
    if (team.activity?.running) return ["running", "正在编排"];
    const next = team.next_task;
    if (!next) return ["completed", "全部完成"];
    if (next.status === "waiting_human") return ["waiting_human", next.action === "publish" ? "等你发布" : "等你审核"];
    if (next.status === "blocked") return ["failed", "需要处理"];
    if (next.status === "ready" && next.mode === "confirm") return ["waiting_confirm", "等你确认执行"];
    if (next.status === "ready") return ["ready", "待执行"];
    return ["pending", "等前一步"];
  }

  function agentsLeaderDetail(team) {
    const activity = team.activity;
    const next = team.next_task;
    const run = team.run;
    if (activity?.running) {
      return `${activity.agent_name || "子 Agent"} 正在${activity.label || activity.step_label || "执行任务"}…`;
    }
    if (next) {
      if (next.status === "waiting_human") return `下一步「${next.label}」需要你亲自确认：${next.summary || ""}`;
      if (next.status === "blocked") return `「${next.label}」需要先处理：${next.error || next.summary || "请查看任务明细"}`;
      if (next.status === "ready") {
        return next.mode === "confirm"
          ? `下一步「${next.label}」等你确认后执行（${next.agent_name}）。`
          : `下一步「${next.label}」交给 ${next.agent_name}（${next.action_label || next.action}）。`;
      }
    }
    if (run?.summary) return run.summary;
    return "还没有运行记录。点击「执行下一步」或「自动运行到关口」开始。";
  }

  function agentsLeaderActions(data, next, activity, busy) {
    const disabled = busy ? " disabled" : "";
    if (activity?.running) {
      if (activity.cancelling) return `<span class="ag-muted ag-wait-note">${icon("clock")}当前步骤完成后停止</span>`;
      return `<button class="btn btn-secondary btn-sm" type="button" data-agents-action="cancel"${disabled}>${icon("close")}停止排队</button>`;
    }
    if (!next) return `<span class="ag-done-note">${icon("check-circle")}所有任务已完成</span>`;
    if (next.status === "waiting_human") {
      const label = next.action === "publish" ? "去发布" : "去审核成片";
      return `<a class="btn btn-primary btn-sm" href="#/projects/${encodeURIComponent(data.project.id)}">${icon("arrow-right")}${label}</a>`;
    }
    if (next.status === "blocked") {
      return `<button class="btn btn-primary btn-sm" type="button" data-agents-action="step"${disabled}>${icon("refresh")}重试「${esc(next.label)}」</button>
        <button class="btn btn-secondary btn-sm" type="button" data-agents-action="auto"${disabled}>${icon("play")}自动运行到关口</button>`;
    }
    if (next.status === "ready") {
      if (next.mode === "confirm") {
        return `<button class="btn btn-primary btn-sm" type="button" data-agents-action="step"${disabled}>${icon("play")}确认并执行「${esc(next.label)}」</button>`;
      }
      return `<button class="btn btn-primary btn-sm" type="button" data-agents-action="auto"${disabled}>${icon("play")}自动运行到关口</button>
        <button class="btn btn-secondary btn-sm" type="button" data-agents-action="step"${disabled}>${icon("arrow-right")}只执行「${esc(next.label)}」</button>`;
    }
    return `<span class="ag-muted ag-wait-note">${icon("clock")}等前一步完成</span>`;
  }

  function agentsGateCallout(data, next) {
    if (!next || !["waiting_human", "blocked"].includes(next.status)) return "";
    const projectId = encodeURIComponent(data.project.id);
    if (next.status === "waiting_human") {
      const isPublish = next.action === "publish";
      return `<div class="ag-gate ag-gate--human" role="status">
        <span class="ag-gate-icon">${icon("shield")}</span>
        <div><strong>${isPublish ? "轮到你发布" : "轮到你确认"}</strong><p>${esc(next.summary || (isPublish ? "选择账号与可见范围后逐条确认提交。" : "看片并决定通过或退回。"))} Agent 不会替你通过审核或自动发布。</p></div>
        <a class="btn btn-primary btn-sm" href="#/projects/${projectId}">${icon("arrow-right")}${isPublish ? "打开项目发布" : "打开项目审核"}</a>
      </div>`;
    }
    return `<div class="ag-gate ag-gate--blocked" role="status">
      <span class="ag-gate-icon">${icon("alert-triangle")}</span>
      <div><strong>「${esc(next.label)}」需要先处理</strong><p>${esc(next.error || next.summary || "请查看任务明细")}</p></div>
      <a class="btn btn-secondary btn-sm" href="#/projects/${projectId}">${icon("arrow-right")}打开项目查看</a>
    </div>`;
  }

  function agentsTeamSelect(team) {
    const teams = AGENTS_STATE.teamsView?.teams || [];
    const selected = team.team_id || "standard";
    const options = teams.map((item) => `<option value="${esc(item.id)}" ${item.id === selected ? "selected" : ""}>${esc(item.name)}${item.builtin ? "" : " · 自定义"}</option>`).join("");
    return `<label class="field ag-bind-field"><span class="field-label">团队方案</span>
      <span class="select-wrap"><select class="select-input select-input--sm" id="agents-bind-team" ${team.activity?.running ? "disabled" : ""}>${options}</select><span class="select-chevron">${icon("chevron-down")}</span></span>
      <a class="btn btn-ghost btn-sm" href="#/agents/teams/${encodeURIComponent(team.team_id || "standard")}">${icon("pen")}查看方案</a>
    </label>`;
  }

  function agentsBoardMain(data, projectItem) {
    const team = data.team;
    const blueprint = team.blueprint || {};
    const tasks = team.tasks || [];
    const activity = team.activity || null;
    const next = team.next_task || null;
    const busy = Boolean(AGENTS_STATE.busy || activity?.running);
    const done = tasks.filter((task) => ["done", "skipped"].includes(task.status)).length;
    const total = tasks.length;
    const percent = total ? Math.round(done * 100 / total) : 0;
    const [leaderStatus, leaderLabel] = agentsLeaderStatus(team);
    const leader = team.leader || (team.agents || []).find((agent) => agent.role === "leader") || {};
    const elapsed = activity?.running
      ? `<span class="work-elapsed ag-elapsed" data-work-since="${Number(Date.parse(activity.since)) || 0}"><span class="work-clock">${esc(elapsedSince(activity.since))}</span></span>`
      : "";
    return `
      <section class="ag-leader panel" aria-label="主 Agent">
        <div class="ag-leader-main">
          ${agentsAvatar({ ...leader, role: "leader" }, "ag-avatar--xl")}
          <div class="ag-leader-copy">
            <span class="overline">MAIN AGENT / 主 Agent</span>
            <h2 class="ag-leader-name">${esc(leader.name || "流程主管")}<span class="ag-role-chip">${esc(blueprint.name || "标准创作组")}</span></h2>
            <p class="ag-leader-duty">${esc(leader.duty || "")}</p>
            <p class="ag-leader-detail">${esc(agentsLeaderDetail(team))}</p>
            <p class="ag-leader-target">项目：<a class="text-link" href="#/projects/${esc(encodeURIComponent(data.project.id))}">${esc(data.project.title || data.project.name || data.project.id)}</a><span class="ag-sep">·</span>${esc(data.project.topic || "")}</p>
          </div>
          <div class="ag-leader-side">
            ${agentsStatusBadge(leaderStatus, leaderLabel)}
            ${elapsed}
            <div class="ag-progress-block"><div class="ag-progress-head"><span>任务进度</span><strong>${done}/${total}</strong></div><div class="ag-progress" role="progressbar" aria-valuemin="0" aria-valuemax="100" aria-valuenow="${percent}"><span style="width:${percent}%"></span></div></div>
          </div>
        </div>
        <div class="ag-leader-bar">
          ${agentsTeamSelect(team)}
          <div class="ag-actions">${agentsLeaderActions(data, next, activity, AGENTS_STATE.busy)}</div>
        </div>
        ${activity?.running ? `<p class="ag-live-line" role="status"><span class="spinner" aria-hidden="true"></span><span><strong>${esc(activity.agent_name || "子 Agent")}</strong> · ${esc(activity.label || activity.step_label || "正在执行")}</span>${activity.cancelling ? '<span class="ag-cancel-note">收到停止请求：当前步骤完成后停止</span>' : ""}</p>` : ""}
      </section>
      ${agentsGateCallout(data, next)}
      ${agentsPlanPanel(data)}
      ${agentsOrgPanel(team)}
      ${agentsRunPanel(team)}
    `;
  }

  function agentsBoardPage() {
    if (AGENTS_STATE.error && !AGENTS_STATE.overview) {
      return `<div class="agents-page" id="agents-page">${agentsPageHead("board")}
        <section class="panel"><div class="state-card"><div class="state-card-icon">${icon("alert-triangle")}</div><h2 class="state-card-title">无法读取智能体编排</h2><p class="state-card-text">${esc(AGENTS_STATE.error)}</p><div class="state-card-actions"><button class="btn btn-primary" type="button" data-agents-action="reload">${icon("refresh")}重试</button></div></div></section></div>`;
    }
    if (!AGENTS_STATE.overview) {
      return `<div class="agents-page" id="agents-page">${agentsPageHead("board")}
        <div class="state-card"><div class="loader-visual" style="margin-bottom:8px"><span class="loader-orbit"></span><span class="loader-orbit loader-orbit--two"></span><span class="loader-core">${icon("team")}</span></div><h2 class="state-card-title">正在读取智能体编排</h2><p class="state-card-text">汇总团队方案、项目任务与运行记录…</p></div></div>`;
    }
    const projects = AGENTS_STATE.overview.projects || [];
    if (!projects.length) {
      return `<div class="agents-page" id="agents-page">${agentsPageHead("board")}${agentsStatsStrip(AGENTS_STATE.overview.stats)}
        <section class="panel">${emptyStateHtml({ iconName: "team", kicker: "AGENT TEAM", title: "还没有可以编排的视频项目", text: "先创建一个视频项目，智能体团队就会为它生成任务清单。", actionsHtml: `<a class="btn btn-primary" href="#/projects">${icon("projects")}去项目页</a><button class="btn btn-secondary" type="button" data-action="new-project">${icon("plus")}新建视频</button>`, tile: true })}</section></div>`;
    }
    const item = projects.find((project) => project.id === AGENTS_STATE.projectId) || projects[0];
    const data = AGENTS_STATE.teamData && AGENTS_STATE.teamProjectId === item.id ? AGENTS_STATE.teamData : null;
    let main;
    if (AGENTS_STATE.teamError) {
      main = `<section class="panel"><div class="state-card"><div class="state-card-icon">${icon("alert-triangle")}</div><h2 class="state-card-title">无法读取这个项目的智能体</h2><p class="state-card-text">${esc(AGENTS_STATE.teamError)}</p><div class="state-card-actions"><button class="btn btn-primary" type="button" data-agents-action="reload">${icon("refresh")}重试</button></div></div></section>`;
    } else if (!data) {
      main = `<section class="panel"><p class="ag-loading"><span class="spinner"></span>正在读取项目任务清单…</p></section>`;
    } else {
      main = agentsBoardMain(data, item);
    }
    return `<div class="agents-page" id="agents-page" data-agents-page="board">
      ${agentsPageHead("board")}
      ${agentsStatsStrip(AGENTS_STATE.overview.stats)}
      <div class="ag-layout">
        <aside class="ag-side panel" aria-label="选择项目">
          <div class="panel-head"><div><div class="panel-kicker">PROJECTS / 项目</div><h2 class="panel-title panel-title-sm">选择要编排的项目</h2></div></div>
          <div class="panel-body"><ul class="ag-project-list">${projects.map((project) => agentsProjectItem(project, project.id === item.id)).join("")}</ul></div>
        </aside>
        <main class="ag-main">${main}</main>
      </div>
    </div>`;
  }

  function agentsTaskCard(task, index, context) {
    const status = task.status === "running" || (context.activity?.running && context.activity.stage === task.id) ? "running" : task.status;
    const isNext = context.nextId === task.id && !["done", "skipped"].includes(status) && !context.activity?.running;
    const isRunning = status === "running";
    const deps = (task.depends_on || []).map((id) => context.labelOf.get(id) || id);
    const modeLabel = agentsModeLabel(task.mode, task.action);
    const costLabel = AGENTS_COST_LABEL[task.cost] || task.cost;
    let displayLabel = task.status_label || agentsStepLabel(status);
    if (task.mode === "confirm" && task.status === "ready" && isNext) displayLabel = "等你确认";
    if (task.mode === "human" && task.status === "waiting_human") displayLabel = "等你确认";
    return `<li class="ag-task ag-task--${esc(status)}${isNext ? " is-next" : ""}${isRunning ? " is-running" : ""}">
      <div class="ag-task-marker" aria-hidden="true">${status === "done" ? icon("check") : status === "blocked" || status === "failed" ? icon("alert-triangle") : isRunning ? '<span class="spinner"></span>' : String(index + 1)}</div>
      <div class="ag-task-body">
        <div class="ag-task-head">
          <strong>${esc(task.label)}</strong>
          <span class="ag-chip">${icon("pen")}${esc(task.agent_name)}</span>
          <span class="ag-chip ag-chip--mode">${esc(modeLabel)}</span>
          <span class="ag-chip ag-chip--cost-${esc(task.cost)}">${esc(costLabel)}</span>
          ${task.optional ? '<span class="ag-chip ag-chip--soft">可选</span>' : ""}
          ${isNext ? '<span class="ag-chip ag-chip--next">下一步</span>' : ""}
        </div>
        ${task.description ? `<p class="ag-task-desc">${esc(task.description)}</p>` : ""}
        <div class="ag-task-meta">
          <span>动作 · ${esc(task.action_label || task.action)}</span>
          <span>${deps.length ? `依赖 · ${esc(deps.join("、"))}` : "无前置依赖"}</span>
          ${task.attempts ? `<span>已尝试 ${esc(task.attempts)} 次</span>` : ""}
          <span class="ag-status ag-status--${esc(agentsStatusKey(status))}">${esc(displayLabel)}</span>
        </div>
        ${task.summary ? `<p class="ag-task-summary">${esc(task.summary)}</p>` : ""}
        ${task.error ? `<p class="ag-task-error">${icon("alert-circle")}<span>${esc(task.error)}</span></p>` : ""}
      </div>
    </li>`;
  }

  function agentsPlanPanel(data) {
    const team = data.team;
    const tasks = team.tasks || [];
    const activity = team.activity || null;
    const next = team.next_task || null;
    const done = tasks.filter((task) => ["done", "skipped"].includes(task.status)).length;
    const labelOf = new Map(tasks.map((task) => [task.id, task.label]));
    const context = { nextId: next?.id || "", activity, labelOf };
    const suggestions = data.suggestions || [];
    return `<section class="panel ag-plan" aria-label="任务编排清单">
      <div class="panel-head"><div>
          <div class="panel-kicker">TASK DAG / 声明式任务</div>
          <h2 class="panel-title panel-title-sm">任务编排清单</h2>
          <p class="panel-sub">任务来自「${esc(team.blueprint?.name || "团队方案")}」，按依赖拓扑排序；完成状态来自真实产物与运行记录，不单独保存一份状态。</p>
        </div><span class="ag-plan-count">${done}/${tasks.length} 已完成</span></div>
      <div class="panel-body">
        <ol class="ag-tasks">${tasks.map((task, index) => agentsTaskCard(task, index, context)).join("")}</ol>
        ${suggestions.length ? `<details class="ag-suggestions"><summary>${icon("image")}查看 ${suggestions.length} 幕配图建议 <span class="ag-muted">（只有带「允许托管使用」标签的图片会被自动绑定）</span></summary>
          <ul>${suggestions.map((item) => `<li><strong>第 ${Number(item.scene) + 1} 幕 · ${esc(item.headline || "")}</strong><span>${esc(item.name || item.asset_id)} · ${esc(item.license || "未标注许可，请核实使用权")}</span></li>`).join("")}</ul></details>` : ""}
      </div>
    </section>`;
  }

  function agentsAgentCard(agent) {
    const tasks = agent.tasks || [];
    const statusKey = agentsStatusKey(agent.status === "human" ? "waiting_human" : agent.status === "working" ? "running" : agent.status === "waiting" ? "pending" : agent.status === "ready" ? "ready" : agent.status === "blocked" ? "failed" : agent.status === "done" ? "done" : "pending");
    const taskChips = tasks.map((task) => {
      const key = agentsStatusKey(task.status === "waiting_human" ? "waiting_human" : task.status === "running" ? "running" : task.status === "blocked" ? "failed" : task.status === "done" ? "done" : task.status === "skipped" ? "done" : "pending");
      return `<span class="ag-task-chip ag-task-chip--${esc(key)}" title="${esc(task.summary || task.error || agentsStepLabel(task.status))}">${esc(task.label)}</span>`;
    }).join("");
    return `<article class="ag-agent ag-agent--${esc(agentsStatusKey(agent.status === "human" ? "waiting_human" : agent.status === "working" ? "running" : agent.status))}${agent.role === "leader" ? " ag-agent--leader" : ""}">
      <div class="ag-agent-head">
        ${agentsAvatar(agent)}
        <div class="ag-agent-title">
          <div class="ag-agent-name-row"><strong>${esc(agent.name)}</strong><span class="ag-role-chip ag-role-chip--${esc(agent.role || "specialist")}">${agent.role === "leader" ? "主 Agent" : "子 Agent"}</span></div>
          <span class="ag-status ag-status--${esc(statusKey)}">${esc(agent.status_label || AGENTS_AGENT_STATUS[agent.status] || agent.status)}</span>
        </div>
      </div>
      <p class="ag-agent-duty">${esc(agent.duty || "")}</p>
      <p class="ag-agent-detail">${esc(agent.detail || "")}</p>
      ${taskChips ? `<div class="ag-task-chips">${taskChips}</div>` : ""}
      ${agent.instructions ? `<details class="ag-agent-note"><summary>职责说明</summary><p>${esc(agent.instructions)}</p></details>` : ""}
    </article>`;
  }

  function agentsTreeHtml(team) {
    const agents = team.agents || [];
    const leader = agents.find((agent) => agent.role === "leader");
    const childrenOf = (id) => agents.filter((agent) => (agent.reports_to || "") === (id || ""));
    const renderNode = (agent, depth) => {
      const children = childrenOf(agent.id);
      return `<li class="ag-node" data-depth="${depth}">
        ${agentsAgentCard(agent)}
        ${children.length ? `<ul class="ag-children">${children.map((child) => renderNode(child, depth + 1)).join("")}</ul>` : ""}
      </li>`;
    };
    const roots = agents.filter((agent) => !agent.reports_to);
    const ordered = leader ? [leader, ...roots.filter((agent) => agent.id !== leader.id)] : roots;
    return `<ul class="ag-tree">${ordered.map((root) => renderNode(root, 0)).join("")}</ul>`;
  }

  function agentsOrgPanel(team) {
    const agents = team.agents || [];
    const leader = agents.find((agent) => agent.role === "leader");
    const descendants = agents.filter((agent) => agent.role !== "leader");
    return `<section class="panel ag-org" aria-label="主子 Agent 层级">
      <div class="panel-head"><div>
          <div class="panel-kicker">HIERARCHY / 主子 Agent</div>
          <h2 class="panel-title panel-title-sm">主 Agent 与子 Agent</h2>
          <p class="panel-sub">${leader ? `主 Agent「${esc(leader.name)}」负责分派与检查；` : ""}${descendants.length} 个子 Agent 按汇报关系组成层级，每个 Agent 只看到自己的任务与交接。</p>
        </div><a class="btn btn-secondary btn-sm" href="#/agents/teams/${encodeURIComponent(team.team_id || "standard")}">${icon("pen")}调整团队方案</a></div>
      <div class="panel-body">${agents.length ? agentsTreeHtml(team) : `<p class="ag-muted">这个团队方案还没有启用的 Agent。</p>`}</div>
    </section>`;
  }

  function agentsRunPanel(team) {
    const run = team.run;
    const history = team.history || [];
    const handoffs = (team.handoffs || []).slice(-12).reverse();
    const events = (run?.events || []).slice().reverse();
    const steps = run?.steps || [];
    return `<section class="panel ag-runs" aria-label="运行记录与交接">
      <div class="panel-head"><div>
          <div class="panel-kicker">RUNS / 可观察性</div>
          <h2 class="panel-title panel-title-sm">交接与运行日志</h2>
          <p class="panel-sub">每次编排都保存步骤快照与事件日志，便于回看「谁把什么交给了谁」；中断或失败后会停下等你处理。</p>
        </div>${run ? agentsStatusBadge(run.status, agentsRunStatusLabel(run.status)) : ""}</div>
      <div class="panel-body">
        ${run ? `<div class="ag-run-current">
          <div class="ag-run-head"><strong>最近一次运行</strong><span class="ag-muted">${esc(run.mode === "auto" ? "自动运行" : "单步执行")} · ${esc(fmtDate(run.created_at))}${run.finished_at ? ` → ${esc(fmtDate(run.finished_at))}` : ""}</span></div>
          <p class="ag-run-summary">${esc(run.summary || "")}</p>
          ${run.error ? `<p class="ag-task-error">${icon("alert-circle")}<span>${esc(run.error)}</span></p>` : ""}
          ${steps.length ? `<details class="ag-run-steps" ${["failed", "waiting_confirm"].includes(run.status) ? "open" : ""}><summary>步骤快照 · ${steps.length} 项</summary>
            <ol>${steps.map((step) => `<li><span class="ag-status ag-status--${esc(agentsStatusKey(step.status))}">${esc(step.status === "waiting_human" ? "等你确认" : agentsStepLabel(step.status))}</span><strong>${esc(step.label)}</strong><span class="ag-muted">${esc(step.agent_name || "")}${step.attempts ? ` · 第 ${step.attempts} 次` : ""}</span>${step.summary ? `<p>${esc(step.summary)}</p>` : ""}${step.error ? `<p class="ag-task-error">${icon("alert-circle")}<span>${esc(step.error)}</span></p>` : ""}</li>`).join("")}</ol>
          </details>` : ""}
          ${events.length ? `<details class="ag-run-events" ${["failed", "waiting_human", "waiting_confirm"].includes(run.status) ? "open" : ""}><summary>事件日志 · ${events.length} 条</summary>
            <ol>${events.map((event) => `<li class="ag-event ag-event--${esc(event.kind)}"><time>${esc(fmtDate(event.at))}</time><span class="ag-event-agent">${esc(event.agent_name || "主 Agent")}</span><p>${esc(event.message)}</p></li>`).join("")}</ol>
          </details>` : ""}
        </div>` : `<p class="ag-muted">还没有运行记录。点击「执行下一步」或「自动运行到关口」开始。</p>`}
        ${handoffs.length ? `<div class="ag-handoffs"><h3>最近交接</h3><ol>${handoffs.map((handoff) => `<li><span>${esc(agentsAgentName(team, handoff.from || "director"))} → ${esc(agentsAgentName(team, handoff.to))}</span><p>${esc(handoff.message)}</p><time>${esc(fmtDate(handoff.at))}</time></li>`).join("")}</ol></div>` : ""}
        ${history.length ? `<details class="ag-history"><summary>历史运行 · ${history.length} 次</summary><ol>${history.map((item) => `<li><div class="ag-history-head"><strong>${esc(agentsRunStatusLabel(item.status))}</strong><span class="ag-muted">${esc(item.mode === "auto" ? "自动运行" : "单步执行")} · ${esc(fmtDate(item.created_at))}</span></div><p>${esc(item.summary || item.error || "")}</p></li>`).join("")}</ol></details>` : ""}
      </div>
    </section>`;
  }

  // ------------------------------------------------------------------
  // Team blueprint list / detail / editor
  // ------------------------------------------------------------------

  function agentsTeamCard(team) {
    const agents = team.agents || [];
    const leader = agents.find((agent) => agent.role === "leader");
    const specialists = agents.filter((agent) => agent.role !== "leader" && agent.enabled !== false);
    const tasks = team.tasks || [];
    const enabledTasks = tasks.filter((task) => task.enabled !== false).length;
    const projectName = AGENTS_STATE.teamData?.project?.title || AGENTS_STATE.projectId || "";
    return `<article class="ag-team-card${team.builtin ? " is-builtin" : ""}">
      <div class="ag-team-card-head">
        <div>
          <div class="ag-team-badges"><span class="ag-chip ag-chip--${team.builtin ? "builtin" : "custom"}">${team.builtin ? "内置方案" : "自定义方案"}</span><span class="ag-chip ag-chip--soft">${team.pattern === "sequential" ? "顺序执行" : "主子层级"}</span></div>
          <h2 class="ag-team-card-title"><a href="#/agents/teams/${encodeURIComponent(team.id)}">${esc(team.name)}</a></h2>
        </div>
        <code class="code-chip">${esc(team.id)}</code>
      </div>
      <p class="ag-team-card-desc">${esc(team.description || "还没有说明。")}</p>
      <div class="ag-team-card-stats"><span>${icon("projects")}${agents.length} 个 Agent</span><span>${icon("check-circle")}${enabledTasks} / ${tasks.length} 个启用任务</span></div>
      <div class="ag-team-chain" aria-label="Agent 列表">${leader ? `${agentsAvatar(leader)}<strong>${esc(leader.name)}</strong>` : ""}${specialists.length ? `<span class="ag-chain-arrow">→</span>${specialists.map((agent) => `<span class="ag-chain-agent">${esc(agent.name)}</span>`).join("")}` : ""}</div>
      <div class="ag-team-card-actions">
        <a class="btn btn-secondary btn-sm" href="#/agents/teams/${encodeURIComponent(team.id)}">${icon(team.builtin ? "document" : "pen")}${team.builtin ? "查看方案" : "编辑方案"}</a>
        <button class="btn btn-secondary btn-sm" type="button" data-agents-action="copy-team" data-id="${esc(team.id)}">${icon("plus")}复制</button>
        ${AGENTS_STATE.projectId ? `<button class="btn btn-ghost btn-sm" type="button" data-agents-action="apply-team" data-id="${esc(team.id)}">${icon("arrow-right")}应用到${projectName ? `「${esc(projectName)}」` : "当前项目"}</button>` : ""}
        ${team.builtin ? "" : `<button class="btn btn-ghost btn-sm ag-danger" type="button" data-agents-action="delete-team" data-id="${esc(team.id)}">${icon("trash")}删除</button>`}
      </div>
    </article>`;
  }

  function agentsTeamReadOnlyPage(team) {
    const agents = team.agents || [];
    const tasks = team.tasks || [];
    const labelOf = new Map(tasks.map((task) => [task.id, task.label]));
    return `<div class="agents-page" id="agents-page" data-agents-page="teams">
      ${agentsPageHead("teams")}
      <div class="ag-team-detail">
        <a class="back-link" href="#/agents/teams">${icon("arrow-left")}全部团队方案</a>
        <section class="panel">
          <div class="panel-head"><div>
            <div class="ag-team-badges"><span class="ag-chip ag-chip--builtin">内置方案</span><span class="ag-chip ag-chip--soft">${team.pattern === "sequential" ? "顺序执行" : "主子层级"}</span><code class="code-chip">${esc(team.id)}</code></div>
            <h1 class="panel-title">${esc(team.name)}</h1>
            <p class="panel-sub">${esc(team.description || "")}</p>
          </div><div class="ag-actions">
            <button class="btn btn-primary btn-sm" type="button" data-agents-action="copy-team" data-id="${esc(team.id)}">${icon("plus")}复制并编辑</button>
            ${AGENTS_STATE.projectId ? `<button class="btn btn-secondary btn-sm" type="button" data-agents-action="apply-team" data-id="${esc(team.id)}">${icon("arrow-right")}应用到当前项目</button>` : ""}
          </div></div>
        </section>
        <section class="panel">
          <div class="panel-head"><div><div class="panel-kicker">AGENTS / 成员</div><h2 class="panel-title panel-title-sm">主 Agent 与子 Agent（${agents.length}）</h2></div></div>
          <div class="panel-body"><ul class="ag-readonly-list">${agents.map((agent) => `<li>
            <div class="ag-agent-head">${agentsAvatar(agent)}<div class="ag-agent-title"><div class="ag-agent-name-row"><strong>${esc(agent.name)}</strong><span class="ag-role-chip ag-role-chip--${esc(agent.role)}">${agent.role === "leader" ? "主 Agent" : "子 Agent"}</span><code class="code-chip">${esc(agent.id)}</code>${agent.enabled === false ? '<span class="ag-chip ag-chip--soft">已停用</span>' : ""}</div><span class="ag-muted">${agent.role === "leader" ? "编排与分派" : `汇报给 ${esc(agentsAgentName(team, agent.reports_to))}`}</span></div></div>
            <p class="ag-agent-duty">${esc(agent.duty || "")}</p>
            ${agent.instructions ? `<p class="ag-agent-detail">${esc(agent.instructions)}</p>` : ""}
          </li>`).join("")}</ul></div>
        </section>
        <section class="panel">
          <div class="panel-head"><div><div class="panel-kicker">TASKS / 声明式任务</div><h2 class="panel-title panel-title-sm">任务清单与依赖（${tasks.length}）</h2><p class="panel-sub">人工审核与发布固定为「人工关口」：Agent 不会替你通过审核或自动发布。</p></div></div>
          <div class="panel-body"><ol class="ag-readonly-tasks">${tasks.map((task, index) => {
            const info = agentsActionInfo(task.action);
            return `<li class="${task.enabled === false ? "is-disabled" : ""}">
              <span class="ag-task-order">${index + 1}</span>
              <div>
                <div class="ag-task-head"><strong>${esc(task.label)}</strong><span class="ag-chip">${icon("pen")}${esc(agentsAgentName(team, task.agent))}</span><span class="ag-chip ag-chip--mode">${esc(agentsModeLabel(task.mode, task.action))}</span><span class="ag-chip ag-chip--cost-${esc(info?.cost || "local")}">${esc(AGENTS_COST_LABEL[info?.cost] || "")}</span>${task.optional ? '<span class="ag-chip ag-chip--soft">可选</span>' : ""}${task.enabled === false ? '<span class="ag-chip ag-chip--soft">已停用</span>' : ""}</div>
                <p class="ag-task-desc">${esc(task.description || info?.description || "")}</p>
                <div class="ag-task-meta"><span>动作 · ${esc(agentsActionLabel(task.action))}</span><span>${(task.depends_on || []).length ? `依赖 · ${esc(task.depends_on.map((id) => labelOf.get(id) || id).join("、"))}` : "无前置依赖"}</span></div>
              </div>
            </li>`;
          }).join("")}</ol></div>
        </section>
      </div>
    </div>`;
  }

  function agentsEditorAgents(draft) {
    const agents = draft.agents || [];
    const leader = agents.find((agent) => agent.role === "leader");
    return agents.map((agent, index) => {
      const isLeader = agent.role === "leader";
      const reportsOptions = agents
        .filter((item) => item.id !== agent.id)
        .map((item) => `<option value="${esc(item.id)}" ${agent.reports_to === item.id ? "selected" : ""}>${esc(item.name || item.id)}${item.role === "leader" ? "（主 Agent）" : ""}</option>`)
        .join("");
      return `<li class="ag-edit-row" data-agent-index="${index}">
        <div class="ag-edit-row-head">
          ${agentsAvatar(agent)}
          <div class="ag-edit-row-title"><strong>${esc(agent.name || agent.id)}</strong><code class="code-chip">${esc(agent.id)}</code></div>
          <label class="ag-inline-check"><input type="checkbox" data-agent-field="enabled" ${agent.enabled !== false ? "checked" : ""} ${isLeader ? "disabled" : ""}><span>启用</span></label>
          ${isLeader ? '<span class="ag-role-chip ag-role-chip--leader">主 Agent</span>' : `<button class="btn btn-ghost btn-sm" type="button" data-agents-action="remove-agent" data-index="${index}">${icon("trash")}移除</button>`}
        </div>
        <div class="field-grid ag-edit-grid">
          <label class="field"><span class="field-label">名称</span><input class="text-input" type="text" data-agent-field="name" maxlength="24" value="${esc(agent.name || "")}" placeholder="例如：脚本分镜"></label>
          <label class="field"><span class="field-label">角色</span><span class="select-wrap"><select class="select-input" data-agent-field="role" ${isLeader ? "disabled" : ""}><option value="leader" ${isLeader ? "selected" : ""}>主 Agent（编排）</option><option value="specialist" ${!isLeader ? "selected" : ""}>子 Agent（执行）</option></select><span class="select-chevron">${icon("chevron-down")}</span></span></label>
          <label class="field"><span class="field-label">汇报对象</span><span class="select-wrap"><select class="select-input" data-agent-field="reports_to" ${isLeader ? "disabled" : ""}><option value="">${isLeader ? "无（团队主 Agent）" : "请选择汇报对象"}</option>${isLeader ? "" : reportsOptions}</select><span class="select-chevron">${icon("chevron-down")}</span></span></label>
          <label class="field"><span class="field-label">职责（一句话）</span><input class="text-input" type="text" data-agent-field="duty" maxlength="80" value="${esc(agent.duty || "")}" placeholder="决定这个 Agent 负责什么"></label>
        </div>
        <label class="field"><span class="field-label">工作指令（随任务一起交给 Agent）</span><textarea class="text-area ag-textarea-sm" data-agent-field="instructions" maxlength="2000" rows="2" placeholder="补充这个 Agent 的工作方式、边界与注意事项">${esc(agent.instructions || "")}</textarea></label>
      </li>`;
    }).join("");
  }

  function agentsEditorTasks(draft) {
    const actions = AGENTS_STATE.teamsView?.actions || [];
    const agents = draft.agents || [];
    const tasks = draft.tasks || [];
    const leader = agents.find((agent) => agent.role === "leader");
    return tasks.map((task, index) => {
      const info = agentsActionInfo(task.action);
      const actionOptions = actions.map((item) => `<option value="${esc(item.id)}" ${item.id === task.action ? "selected" : ""}>${esc(item.label)}${item.human_gate ? " · 人工关口" : item.cost === "paid" ? " · 可能计费" : " · 本地"}</option>`).join("");
      const agentOptions = agents.map((agent) => `<option value="${esc(agent.id)}" ${task.agent === agent.id ? "selected" : ""}>${esc(agent.name || agent.id)}${agent.role === "leader" ? "（主 Agent）" : ""}</option>`).join("");
      const modeSelect = info?.human_gate
        ? `<select class="select-input" data-task-field="mode" disabled><option value="human" selected>人工关口（只能由你操作）</option></select>`
        : `<select class="select-input" data-task-field="mode"><option value="auto" ${task.mode !== "confirm" ? "selected" : ""}>自动执行</option><option value="confirm" ${task.mode === "confirm" ? "selected" : ""}>执行前需要我确认</option></select>`;
      const deps = tasks.filter((item) => item.id !== task.id).map((item) => `<label class="ag-dep-check"><input type="checkbox" data-task-field="depends_on" data-dep="${esc(item.id)}" ${(task.depends_on || []).includes(item.id) ? "checked" : ""}><span>${esc(item.label || item.id)}</span></label>`).join("");
      return `<li class="ag-edit-row" data-task-index="${index}">
        <div class="ag-edit-row-head">
          <span class="ag-task-order">${index + 1}</span>
          <div class="ag-edit-row-title"><strong>${esc(task.label || "未命名任务")}</strong><code class="code-chip">${esc(task.id)}</code>${info ? `<span class="ag-chip ag-chip--cost-${esc(info.cost)}">${esc(AGENTS_COST_LABEL[info.cost] || info.cost)}</span>` : ""}</div>
          <div class="ag-edit-row-tools">
            <button class="btn btn-ghost btn-sm" type="button" data-agents-action="move-task" data-index="${index}" data-dir="-1" ${index === 0 ? "disabled" : ""} aria-label="上移任务">↑ 上移</button>
            <button class="btn btn-ghost btn-sm" type="button" data-agents-action="move-task" data-index="${index}" data-dir="1" ${index === tasks.length - 1 ? "disabled" : ""} aria-label="下移任务">↓ 下移</button>
            <button class="btn btn-ghost btn-sm" type="button" data-agents-action="remove-task" data-index="${index}">${icon("trash")}移除</button>
          </div>
        </div>
        <div class="field-grid ag-edit-grid">
          <label class="field"><span class="field-label">任务名称</span><input class="text-input" type="text" data-task-field="label" maxlength="24" value="${esc(task.label || "")}"></label>
          <label class="field"><span class="field-label">动作（真实能力）</span><span class="select-wrap"><select class="select-input" data-task-field="action">${actionOptions}</select><span class="select-chevron">${icon("chevron-down")}</span></span></label>
          <label class="field"><span class="field-label">负责 Agent</span><span class="select-wrap"><select class="select-input" data-task-field="agent">${agentOptions}</select><span class="select-chevron">${icon("chevron-down")}</span></span></label>
          <label class="field"><span class="field-label">执行方式</span><span class="select-wrap">${modeSelect}<span class="select-chevron">${icon("chevron-down")}</span></span></label>
        </div>
        <label class="field"><span class="field-label">任务说明</span><input class="text-input" type="text" data-task-field="description" maxlength="200" value="${esc(task.description || "")}"></label>
        <div class="ag-edit-deps"><span class="field-label">依赖任务（全部完成后才会执行；留空表示可立即开始）</span><div class="ag-dep-checks">${deps || '<span class="ag-muted">没有其他任务</span>'}</div></div>
        <div class="ag-edit-checkrow">
          <label class="ag-inline-check"><input type="checkbox" data-task-field="optional" ${task.optional ? "checked" : ""}><span>可选任务（失败时跳过，不阻塞后续）</span></label>
          <label class="ag-inline-check"><input type="checkbox" data-task-field="enabled" ${task.enabled !== false ? "checked" : ""}><span>启用</span></label>
        </div>
      </li>`;
    }).join("");
  }

  function agentsTeamEditorPage(draft, isNew) {
    const agents = draft.agents || [];
    const tasks = draft.tasks || [];
    return `<div class="agents-page" id="agents-page" data-agents-page="teams">
      ${agentsPageHead("teams")}
      <form class="ag-team-editor" data-agents-editor novalidate>
        <div class="ag-team-detail">
          <a class="back-link" href="#/agents/teams">${icon("arrow-left")}全部团队方案</a>
          <section class="panel">
            <div class="panel-head"><div>
              <div class="panel-kicker">${isNew ? "NEW TEAM / 新建团队方案" : "EDIT TEAM / 编辑团队方案"}</div>
              <h1 class="panel-title">${esc(isNew ? "设计你的 Agent Team" : draft.name || "团队方案")}</h1>
              <p class="panel-sub">声明式配置：先定义主 Agent 和子 Agent，再用任务与依赖描述工作流。人工审核与发布固定为人工关口，不能交给 Agent 自动执行。</p>
            </div><code class="code-chip">${esc(draft.id || "保存后生成 ID")}</code></div>
            <div class="panel-body">
              <div class="field-grid ag-edit-grid">
                <label class="field"><span class="field-label">方案名称</span><input class="text-input" type="text" maxlength="40" data-team-field="name" value="${esc(draft.name || "")}" placeholder="例如：标准创作组"></label>
                <label class="field"><span class="field-label">协作模式</span><span class="select-wrap"><select class="select-input" data-team-field="pattern"><option value="hierarchical" ${draft.pattern !== "sequential" ? "selected" : ""}>hierarchical · 主子层级（主 Agent 分派）</option><option value="sequential" ${draft.pattern === "sequential" ? "selected" : ""}>sequential · 顺序执行</option></select><span class="select-chevron">${icon("chevron-down")}</span></span></label>
              </div>
              <label class="field"><span class="field-label">方案说明</span><textarea class="text-area ag-textarea-sm" maxlength="300" rows="2" data-team-field="description" placeholder="这个团队适合什么场景、由谁负责什么">${esc(draft.description || "")}</textarea></label>
            </div>
          </section>
          <section class="panel">
            <div class="panel-head"><div><div class="panel-kicker">AGENTS / 成员</div><h2 class="panel-title panel-title-sm">主 Agent 与子 Agent（${agents.length}）</h2><p class="panel-sub">每个团队有且仅有 1 个主 Agent；子 Agent 通过「汇报对象」组成层级。</p></div><button class="btn btn-secondary btn-sm" type="button" data-agents-action="add-agent">${icon("plus")}添加 Agent</button></div>
            <div class="panel-body"><ol class="ag-edit-list">${agentsEditorAgents(draft)}</ol></div>
          </section>
          <section class="panel">
            <div class="panel-head"><div><div class="panel-kicker">TASKS / 任务与依赖</div><h2 class="panel-title panel-title-sm">任务编排（${tasks.length}）</h2><p class="panel-sub">每个任务绑定一个真实动作和负责 Agent；依赖全部完成后才会执行。人工关口只能设为「人工」。</p></div><button class="btn btn-secondary btn-sm" type="button" data-agents-action="add-task">${icon("plus")}添加任务</button></div>
            <div class="panel-body"><ol class="ag-edit-list">${agentsEditorTasks(draft)}</ol></div>
          </section>
          <div class="ag-editor-foot panel">
            <div id="agents-draft-error" class="form-alert" ${AGENTS_STATE.draftError ? "" : "hidden"}>${AGENTS_STATE.draftError ? `${icon("alert-circle")}<span>${esc(AGENTS_STATE.draftError)}</span>` : ""}</div>
            <div class="ag-editor-actions">
              <a class="btn btn-secondary" href="#/agents/teams">取消</a>
              <button class="btn btn-primary" type="button" data-agents-action="save-team" ${AGENTS_STATE.draftBusy ? "disabled" : ""}>${AGENTS_STATE.draftBusy ? '<span class="spinner"></span>保存中…' : `${icon("check")}保存方案`}</button>
            </div>
            <p class="ag-muted ag-editor-tip">${icon("shield")}保存只写入本地工作区。执行编排时才会调用已配置的模型、配音或渲染能力，可能产生费用；人工审核与发布始终需要你亲自操作。</p>
          </div>
        </div>
      </form>
    </div>`;
  }

  function agentsTeamsPage() {
    const route = STATE.route;
    const head = agentsPageHead("teams");
    if (AGENTS_STATE.error && !AGENTS_STATE.teamsView) {
      return `<div class="agents-page" id="agents-page">${head}<section class="panel"><div class="state-card"><div class="state-card-icon">${icon("alert-triangle")}</div><h2 class="state-card-title">无法读取团队方案</h2><p class="state-card-text">${esc(AGENTS_STATE.error)}</p><div class="state-card-actions"><button class="btn btn-primary" type="button" data-agents-action="reload">${icon("refresh")}重试</button></div></div></section></div>`;
    }
    if (!AGENTS_STATE.teamsView) {
      return `<div class="agents-page" id="agents-page">${head}<div class="state-card"><div class="loader-visual" style="margin-bottom:8px"><span class="loader-orbit"></span><span class="loader-orbit loader-orbit--two"></span><span class="loader-core">${icon("team")}</span></div><h2 class="state-card-title">正在读取团队方案</h2><p class="state-card-text">加载内置与自定义的 Agent Team 蓝图…</p></div></div>`;
    }
    if (route.id) {
      if (route.id === "new") {
        const draft = AGENTS_STATE.draft;
        if (!draft) {
          return `<div class="agents-page" id="agents-page">${head}<section class="panel"><div class="state-card"><h2 class="state-card-title">无法新建团队方案</h2><p class="state-card-text">没有找到可作为起点的内置团队方案。</p><div class="state-card-actions"><a class="btn btn-secondary" href="#/agents/teams">返回团队方案</a></div></div></section></div>`;
        }
        return agentsTeamEditorPage(draft, true);
      }
      const team = agentsTeamById(route.id);
      if (!team) {
        return `<div class="agents-page" id="agents-page">${head}<section class="panel"><div class="state-card"><h2 class="state-card-title">团队方案不存在</h2><p class="state-card-text">这个方案可能已被删除，或者链接已经过期。</p><div class="state-card-actions"><a class="btn btn-primary" href="#/agents/teams">${icon("arrow-left")}返回团队方案</a></div></div></section></div>`;
      }
      if (team.builtin) return agentsTeamReadOnlyPage(team);
      if (!AGENTS_STATE.draft || AGENTS_STATE.draftKey !== team.id) {
        AGENTS_STATE.draft = JSON.parse(JSON.stringify(team));
        AGENTS_STATE.draftKey = team.id;
        AGENTS_STATE.draftError = "";
      }
      return agentsTeamEditorPage(AGENTS_STATE.draft, false);
    }
    const teams = AGENTS_STATE.teamsView.teams || [];
    return `<div class="agents-page" id="agents-page" data-agents-page="teams">
      ${head}
      <p class="ag-team-intro">团队方案采用声明式蓝图：主 Agent 负责编排，子 Agent 各有职责，任务按依赖关系组合，人工审核与发布固定为人工关口。可以复制内置方案后按需调整，再应用到项目。</p>
      <div class="ag-team-grid">${teams.map(agentsTeamCard).join("")}</div>
    </div>`;
  }

  // ------------------------------------------------------------------
  // Editor state sync and actions
  // ------------------------------------------------------------------

  function agentsCollectEditor(root = document) {
    const form = root?.querySelector?.("[data-agents-editor]");
    const draft = AGENTS_STATE.draft;
    if (!form || !draft) return draft;
    for (const el of form.querySelectorAll("[data-team-field]")) {
      draft[el.dataset.teamField] = el.value;
    }
    const previousAgents = draft.agents || [];
    draft.agents = [...form.querySelectorAll("[data-agent-index]")].map((row) => {
      const index = Number(row.dataset.agentIndex);
      const base = previousAgents[index] || {};
      const next = { ...base };
      for (const el of row.querySelectorAll("[data-agent-field]")) {
        const field = el.dataset.agentField;
        if (field === "role") continue;
        if (field === "reports_to") {
          next.reports_to = el.value || undefined;
          continue;
        }
        next[field] = el.type === "checkbox" ? el.checked : el.value;
      }
      next.id = base.id;
      next.role = base.role;
      if (!next.reports_to) delete next.reports_to;
      return next;
    });
    const previousTasks = draft.tasks || [];
    draft.tasks = [...form.querySelectorAll("[data-task-index]")].map((row) => {
      const index = Number(row.dataset.taskIndex);
      const base = previousTasks[index] || {};
      const next = { ...base, depends_on: [] };
      for (const el of row.querySelectorAll("[data-task-field]")) {
        const field = el.dataset.taskField;
        if (field === "depends_on") {
          if (el.checked) next.depends_on.push(el.dataset.dep);
          continue;
        }
        if (field === "optional" || field === "enabled") {
          next[field] = el.checked;
          continue;
        }
        next[field] = el.value;
      }
      next.id = base.id;
      return next;
    });
    return draft;
  }

  function agentsUniqueId(prefix, existing, start) {
    const taken = new Set(existing || []);
    let n = start;
    let id = `${prefix}-${n}`;
    while (taken.has(id)) {
      n += 1;
      id = `${prefix}-${n}`;
    }
    return id;
  }

  function agentsEditorChange(event) {
    const target = event.target;
    if (!target?.closest?.("[data-agents-editor]")) return;
    agentsCollectEditor();
    const draft = AGENTS_STATE.draft;
    if (!draft) return;
    if (target.matches("[data-agent-field=role]")) {
      const index = Number(target.closest("[data-agent-index]")?.dataset.agentIndex);
      const agent = draft.agents?.[index];
      if (!agent) return;
      if (target.value === "leader") {
        draft.agents.forEach((item, i) => {
          if (i === index) {
            item.role = "leader";
            delete item.reports_to;
            item.enabled = true;
          } else {
            item.role = "specialist";
            if (!item.reports_to || item.reports_to === item.id) item.reports_to = agent.id;
          }
        });
      }
      AGENTS_STATE.draftError = "";
      render();
      return;
    }
    if (target.matches("[data-task-field=action]")) {
      const index = Number(target.closest("[data-task-index]")?.dataset.taskIndex);
      const task = draft.tasks?.[index];
      if (!task) return;
      const info = agentsActionInfo(target.value);
      if (info?.human_gate) task.mode = "human";
      else if (!["auto", "confirm"].includes(task.mode)) task.mode = "auto";
      AGENTS_STATE.draftError = "";
      render();
    }
  }

  async function agentsSaveDraft() {
    if (AGENTS_STATE.draftBusy) return;
    const draft = agentsCollectEditor();
    if (!draft) return;
    AGENTS_STATE.draftError = "";
    AGENTS_STATE.draftBusy = true;
    render();
    try {
      const response = await api("/api/teams", { method: "POST", body: draft });
      const team = response.team;
      AGENTS_STATE.draftBusy = false;
      AGENTS_STATE.teamsView = {
        ...(AGENTS_STATE.teamsView || { actions: [], default_team_id: "standard" }),
        teams: response.teams || AGENTS_STATE.teamsView?.teams || [],
      };
      AGENTS_STATE.draft = JSON.parse(JSON.stringify(team));
      AGENTS_STATE.draftKey = team.id;
      AGENTS_STATE.draftError = "";
      toast(`团队方案「${team.name}」已保存。`, "success", "已保存");
      const target = `#/agents/teams/${encodeURIComponent(team.id)}`;
      if (location.hash !== target) location.hash = target;
      else render();
    } catch (error) {
      AGENTS_STATE.draftBusy = false;
      AGENTS_STATE.draftError = error.message || String(error);
      render();
    }
  }

  function agentsCopyTeam(id) {
    const team = agentsTeamById(id);
    if (!team) return;
    const copy = JSON.parse(JSON.stringify(team));
    copy.id = "";
    copy.builtin = false;
    copy.name = `${team.name} · 副本`.slice(0, 40);
    copy.description = `基于「${team.name}」复制，可继续调整。`.slice(0, 300);
    AGENTS_STATE.draft = copy;
    AGENTS_STATE.draftKey = "__new__";
    AGENTS_STATE.draftError = "";
    if (location.hash === "#/agents/teams/new") render();
    else location.hash = "#/agents/teams/new";
  }

  async function agentsApplyTeam(teamId) {
    let projectId = AGENTS_STATE.projectId;
    if (!projectId && !AGENTS_STATE.overview) {
      try {
        await agentsLoadOverview();
      } catch (_) {
        /* handled below */
      }
    }
    projectId = projectId || AGENTS_STATE.overview?.projects?.[0]?.id || "";
    if (!projectId) {
      toast("还没有视频项目可以应用团队方案，请先创建项目。", "warning");
      return;
    }
    try {
      const data = await api(`/api/projects/${encodeURIComponent(projectId)}/team/bind`, {
        method: "POST",
        body: { team_id: teamId },
      });
      AGENTS_STATE.projectId = projectId;
      AGENTS_STATE.teamData = data;
      AGENTS_STATE.teamProjectId = projectId;
      AGENTS_STATE.teamSig = agentsSignature(data);
      agentsPatchOverviewItem(projectId, data);
      const team = agentsTeamById(teamId);
      toast(`已把「${team?.name || teamId}」应用到当前项目。`, "success", "已绑定");
      const target = `#/agents/projects/${encodeURIComponent(projectId)}`;
      if (location.hash !== target) location.hash = target;
      else render();
    } catch (error) {
      toast(error.message || String(error), "error", "应用失败");
    }
  }

  function agentsAskDeleteTeam(id) {
    const team = agentsTeamById(id);
    if (!team || team.builtin) return;
    confirmDialog({
      eyebrow: "团队方案",
      title: `删除「${team.name}」？`,
      lead: "删除后，绑定该方案的项目会自动回到「标准创作组」。已经产生的运行记录会保留在各自项目里。",
      note: "此操作只影响本地工作区里的自定义团队方案。",
      confirmLabel: "删除方案",
      danger: true,
      onConfirm: async () => {
        await api(`/api/teams/${encodeURIComponent(id)}`, { method: "DELETE" });
        try {
          await agentsLoadLibrary();
        } catch (_) {
          /* keep the local list below as fallback */
        }
        if (AGENTS_STATE.draftKey === id) {
          AGENTS_STATE.draft = null;
          AGENTS_STATE.draftKey = "";
        }
        toast(`已删除团队方案「${team.name}」。`, "success");
        if (location.hash !== "#/agents/teams") location.hash = "#/agents/teams";
        else render();
      },
    });
  }

  async function agentsBindTeam(teamId) {
    const projectId = AGENTS_STATE.projectId;
    if (!projectId) return;
    try {
      const data = await api(`/api/projects/${encodeURIComponent(projectId)}/team/bind`, {
        method: "POST",
        body: { team_id: teamId },
      });
      AGENTS_STATE.teamData = data;
      AGENTS_STATE.teamProjectId = projectId;
      AGENTS_STATE.teamSig = agentsSignature(data);
      AGENTS_STATE.teamError = "";
      agentsPatchOverviewItem(projectId, data);
      const team = agentsTeamById(teamId);
      toast(`已切换团队方案为「${team?.name || teamId}」。任务清单已刷新。`, "success", "已绑定");
      render();
    } catch (error) {
      toast(error.message || String(error), "error", "切换失败");
      render();
    }
  }

  function agentsConfirmRun(mode) {
    if (AGENTS_STATE.busy) return;
    const data = AGENTS_STATE.teamData;
    const team = data?.team;
    const next = team?.next_task;
    if (!data || !team) return;
    if (team.activity?.running) {
      toast("智能体正在运行，请等待当前任务完成。", "info");
      return;
    }
    if (!next) {
      toast("任务清单已全部完成，没有可执行的步骤。", "info");
      return;
    }
    if (!["ready", "blocked"].includes(next.status) || next.mode === "human") {
      toast("当前没有可以自动执行的步骤，请查看任务明细或到项目中处理。", "info");
      return;
    }
    if (mode === "auto" && next.mode === "confirm") {
      toast("下一步设置为执行前确认，请使用「确认并执行」。", "info");
      return;
    }
    const tasks = team.tasks || [];
    const startIndex = tasks.findIndex((task) => task.id === next.id);
    const laterAuto = [];
    for (const task of tasks.slice(startIndex + 1)) {
      if (task.mode !== "auto" || task.human_gate) break;
      if (["pending", "ready"].includes(task.status)) laterAuto.push(task.label);
    }
    const rows = [
      ["项目", data.project.title || data.project.name || data.project.id],
      ["团队方案", team.blueprint?.name || team.team_id],
      [mode === "auto" ? "接下来执行" : "本次执行", `${next.label} · ${next.agent_name}（${next.action_label || next.action}）`],
    ];
    if (mode === "auto") {
      rows.push(["随后自动执行", laterAuto.join(" → ") || "无，只执行当前这一步"]);
      rows.push(["何时停下", "需要你确认的步骤、人工审核、发布、失败或出错"]);
    }
    if (next.cost === "paid") rows.push(["费用提示", "这一步可能调用已配置的模型或配音服务并产生费用。"]);
    else if (next.cost === "local") rows.push(["费用提示", "这一步在本机完成，不调用在线模型或配音。"]);
    const title = mode === "auto"
      ? "让智能体自动运行到关口？"
      : (next.mode === "confirm" ? `确认并执行「${next.label}」？` : `执行「${next.label}」？`);
    const note = mode === "auto"
      ? "自动运行只执行团队方案里的自动任务；遇到需要确认的步骤、人工审核、发布会停下并交还给你，不会自动通过审核或发布。失败也会立刻停下，不会自动重复调用可能计费的服务。"
      : "只执行当前这一步；完成后会停下，等你决定下一步。Agent 不会替你通过审核或自动发布。失败不会自动重试。";
    confirmDialog({
      eyebrow: mode === "auto" ? "自动运行" : "单步执行",
      title,
      lead: `使用「${team.blueprint?.name || "当前团队"}」的任务清单，每一步都基于项目的真实产物推进。`,
      rows,
      note,
      confirmLabel: mode === "auto" ? "开始自动运行" : (next.mode === "confirm" ? "确认并执行" : "执行这一步"),
      onConfirm: () => agentsStartRun(mode),
    });
  }

  async function agentsStartRun(mode) {
    const projectId = AGENTS_STATE.projectId;
    const data = AGENTS_STATE.teamData;
    if (!projectId || !data || AGENTS_STATE.busy) return;
    AGENTS_STATE.busy = true;
    render();
    try {
      await api(`/api/projects/${encodeURIComponent(projectId)}/team/orchestrate`, {
        method: "POST",
        body: { mode, revision: data.revision },
      });
      toast(mode === "auto" ? "已开始自动运行；遇到人工关口或失败会停下。" : "已开始执行这一步。", "info", "智能体编排");
    } finally {
      AGENTS_STATE.busy = false;
      if (STATE.route.view === "agents" && STATE.route.tab !== "teams" && AGENTS_STATE.projectId === projectId) {
        await agentsLoadTeamFor(projectId, { silent: true });
      } else {
        render();
      }
    }
  }

  async function agentsCancelRun() {
    const projectId = AGENTS_STATE.projectId;
    if (!projectId) return;
    try {
      await api(`/api/projects/${encodeURIComponent(projectId)}/team/cancel`, { method: "POST", body: {} });
      if (AGENTS_STATE.teamData?.team) {
        const team = AGENTS_STATE.teamData.team;
        AGENTS_STATE.teamData = {
          ...AGENTS_STATE.teamData,
          team: {
            ...team,
            activity: team.activity ? { ...team.activity, cancelling: true } : team.activity,
          },
        };
        AGENTS_STATE.teamSig = agentsSignature(AGENTS_STATE.teamData);
      }
      toast("已请求停止排队；当前步骤完成后会停下并保留结果。", "info", "智能体编排");
      render();
      agentsSchedulePoll();
    } catch (error) {
      toast(error.message || String(error), "error");
    }
  }

  function agentsAskCancel() {
    confirmDialog({
      eyebrow: "停止排队",
      title: "让智能体在当前步骤后停下？",
      lead: "已经完成的步骤和产物会保留；正在执行的那一步会先做完，不会中途打断渲染或配音。",
      note: "停止后不会自动重试或继续后续任务，你可以稍后再点执行。",
      confirmLabel: "停止排队",
      onConfirm: () => agentsCancelRun(),
    });
  }

  function renderAgents() {
    if (STATE.route.view !== "agents") return "";
    if (STATE.route.tab === "teams") return agentsTeamsPage();
    return agentsBoardPage();
  }

  document.addEventListener("click", (event) => {
    const el = event.target?.closest?.("[data-agents-action]");
    if (!el) return;
    const action = el.dataset.agentsAction;
    const actions = ["reload", "step", "auto", "cancel", "copy-team", "apply-team", "delete-team", "add-agent", "remove-agent", "add-task", "remove-task", "move-task", "save-team"];
    if (!actions.includes(action)) return;
    event.preventDefault();
    event.stopPropagation();
    if (action === "reload") return void agentsRefreshPage();
    if (action === "step") return void agentsConfirmRun("step");
    if (action === "auto") return void agentsConfirmRun("auto");
    if (action === "cancel") return void agentsAskCancel();
    if (action === "copy-team") return void agentsCopyTeam(el.dataset.id);
    if (action === "apply-team") return void agentsApplyTeam(el.dataset.id);
    if (action === "delete-team") return void agentsAskDeleteTeam(el.dataset.id);
    if (action === "save-team") return void agentsSaveDraft();
    // Structural editor actions sync the form first so edits aren't lost.
    const draft = agentsCollectEditor();
    if (!draft) return;
    const index = Number(el.dataset.index);
    const leader = (draft.agents || []).find((agent) => agent.role === "leader");
    AGENTS_STATE.draftError = "";
    if (action === "add-agent") {
      if ((draft.agents || []).length >= 12) {
        toast("团队成员最多 12 个 Agent。", "warning");
        return;
      }
      const id = agentsUniqueId("agent", draft.agents.map((agent) => agent.id), draft.agents.length + 1);
      draft.agents.push({ id, name: "新 Agent", duty: "", instructions: "", role: "specialist", reports_to: leader?.id || "", enabled: true });
      render();
    } else if (action === "remove-agent") {
      const agent = draft.agents[index];
      if (!agent || agent.role === "leader") return;
      draft.agents.splice(index, 1);
      draft.agents.forEach((item) => {
        if (item.reports_to === agent.id) item.reports_to = leader?.id || "";
      });
      draft.tasks.forEach((task) => {
        if (task.agent === agent.id) task.agent = leader?.id || "";
      });
      render();
    } else if (action === "add-task") {
      if ((draft.tasks || []).length >= 24) {
        toast("任务最多 24 个。", "warning");
        return;
      }
      const firstAction = (AGENTS_STATE.teamsView?.actions || []).find((item) => !item.human_gate);
      const specialist = draft.agents.find((agent) => agent.role !== "leader" && agent.enabled !== false);
      const id = agentsUniqueId("task", draft.tasks.map((task) => task.id), draft.tasks.length + 1);
      draft.tasks.push({
        id,
        label: "新任务",
        description: "",
        agent: specialist?.id || leader?.id || draft.agents[0]?.id || "",
        action: firstAction?.id || "generate_script",
        mode: "auto",
        depends_on: [],
        optional: false,
        enabled: true,
      });
      render();
    } else if (action === "remove-task") {
      const removed = draft.tasks[index];
      if (!removed) return;
      draft.tasks.splice(index, 1);
      draft.tasks.forEach((task) => {
        task.depends_on = (task.depends_on || []).filter((dep) => dep !== removed.id);
      });
      render();
    } else if (action === "move-task") {
      const dir = Number(el.dataset.dir);
      const target = index + dir;
      if (target < 0 || target >= draft.tasks.length) return;
      const [item] = draft.tasks.splice(index, 1);
      draft.tasks.splice(target, 0, item);
      render();
    }
  }, true);

  document.addEventListener("change", (event) => {
    const bind = event.target?.closest?.("#agents-bind-team");
    if (bind) {
      void agentsBindTeam(bind.value);
      return;
    }
    agentsEditorChange(event);
  });

  document.addEventListener("input", (event) => {
    if (event.target?.closest?.("[data-agents-editor]")) agentsCollectEditor();
  });

  document.addEventListener("submit", (event) => {
    if (event.target?.matches?.("[data-agents-editor]")) {
      event.preventDefault();
      void agentsSaveDraft();
    }
  });


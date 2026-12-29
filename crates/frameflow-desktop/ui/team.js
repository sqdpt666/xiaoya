  // Project crew: the same declarative Agent Team as the 智能体 page. The
  // server derives every status from real artifacts; this panel can drive the
  // granular orchestrator (step / auto) and polls live runs without stealing
  // the project screen's scroll or form focus.
  const teamUI = { project: "", data: null, error: "", generation: 0, busy: false, pollTimer: null, wasRunning: false };

  const TEAM_STATUS = {
    done: ["已完成", "is-done"],
    ready: ["已就绪", "is-ready"],
    working: ["进行中", "is-working"],
    waiting: ["等前一步", "is-waiting"],
    blocked: ["需要处理", "is-blocked"],
    human: ["等你确认", "is-human"],
  };

  function teamAvatar(member) {
    const glyph = { director: "◆", writer: "✎", art: "▣", voice: "♪", qa: "✓", reviewer: "◎", editor: "✂", producer: "✦" }[member.id] || String(member.name || "•").slice(0, 1);
    return `<span class="team-avatar${member.role === "leader" ? " team-avatar--leader" : ""}" aria-hidden="true">${esc(glyph)}</span>`;
  }

  function teamIsLive(team) {
    return Boolean(team && (team.activity?.running || (team.run?.status === "running" && team.activity?.running)));
  }

  function teamMemberList(team) {
    if (Array.isArray(team.agents) && team.agents.length) {
      return team.agents.map((agent) => ({
        id: agent.id,
        name: agent.name,
        duty: agent.duty,
        role: agent.role,
        status: agent.status,
        detail: agent.detail,
        tasks: agent.tasks || [],
      }));
    }
    return (team.members || []).map((member) => ({
      id: member.id,
      name: member.name,
      duty: member.duty,
      role: member.role,
      status: member.status,
      detail: member.detail,
      tasks: (team.tasks || []).filter((task) => task.agent === member.id).map((task) => ({ id: task.id, label: task.label, status: task.status, summary: task.summary, error: task.error })),
    }));
  }

  function teamNextActions(team, projectId) {
    const next = team.next_task;
    const activity = team.activity;
    const disabled = teamUI.busy ? " disabled" : "";
    if (teamIsLive(team)) {
      const cancelling = Boolean(activity?.cancelling);
      return `${cancelling ? '<span class="team-cancel-note">当前步骤完成后停止</span>' : `<button class="btn btn-secondary btn-sm" type="button" data-action="team-cancel" data-id="${esc(projectId)}"${disabled}>${icon("close")}停止排队</button>`}`;
    }
    if (!next) return "";
    if (next.status === "blocked") {
      return `<button class="btn btn-primary btn-sm" type="button" data-action="team-step" data-id="${esc(projectId)}"${disabled}>${icon("refresh")}重试「${esc(next.label)}」</button>`;
    }
    if (next.status !== "ready" || next.mode === "human") return "";
    if (next.mode === "confirm") {
      return `<button class="btn btn-primary btn-sm" type="button" data-action="team-step" data-id="${esc(projectId)}"${disabled}>${icon("play")}确认并执行「${esc(next.label)}」</button>`;
    }
    return `<button class="btn btn-secondary btn-sm" type="button" data-action="team-step" data-id="${esc(projectId)}"${disabled}>${icon("arrow-right")}只执行「${esc(next.label)}」</button>
      <button class="btn btn-primary btn-sm" type="button" data-action="team-auto" data-id="${esc(projectId)}"${disabled}>${icon("play")}自动运行到关口</button>`;
  }

  function teamBoard() {
    const ui = teamUI;
    if (ui.error) return `<div id="project-team" class="team-panel"><p class="team-note team-note--error">${esc(ui.error)}</p><button class="btn btn-secondary" type="button" data-action="reload-detail" data-id="${esc(ui.project)}">重新读取</button></div>`;
    if (!ui.data || ui.project !== STATE.route.id) return `<div id="project-team" class="team-panel"><p class="team-note">正在读取项目分工…</p></div>`;
    const team = ui.data.team;
    const detail = STATE.detail;
    const managed = detail?.project && managedProject(detail.project, flowInfo(detail.project, detail.publications));
    const step = team.next_step;
    const activity = team.activity;
    const live = teamIsLive(team);
    const next = team.next_task;
    let members = teamMemberList(team);
    if (managed) {
      const { stage, label, gate, legacy } = managed;
      const managedLive = Boolean(stage && (managed.m.activity?.running || STATE.working.has(ui.project)));
      members = members.map((member) => {
        if (member.id === 'director') {
          const status = stage === 'sent' ? 'done'
            : stage === 'blocked' ? 'blocked'
              : ['paused','changes','video','materials','unknown'].includes(stage) ? 'human'
                : stage === 'running' ? (managedLive ? 'working' : 'human')
                  : stage === 'queued' ? (managedLive ? 'waiting' : 'human')
                    : gate ? 'human' : 'waiting';
          return { ...member, detail: label, status };
        }
        if (member.id === 'reviewer') {
          return { ...member, detail: legacy ? '制作后由你审核并发布' : ['video','changes','materials'].includes(stage) ? label : stage === 'sent' ? '已提交，等待平台处理' : '按运营方案预审与送审', status: ['changes','video','materials'].includes(stage) ? 'human' : stage === 'sent' ? 'done' : 'waiting' };
        }
        return member;
      });
    }
    const leader = team.leader || (team.agents || []).find((agent) => agent.role === "leader");
    const doneTasks = (team.tasks || []).filter((task) => ["done", "skipped"].includes(task.status)).length;
    const totalTasks = (team.tasks || []).length;
    const cards = members.map((member) => {
      const [baseLabel, cls] = TEAM_STATUS[member.status] || [member.status, ""];
      const waitingToRevise = member.status === 'human' && ((managed && managed.stage === 'changes') || (!managed && step === 'revise'));
      const label = waitingToRevise ? '等你修改' : (member.status === 'human' && managed && managed.stage === 'video') ? '等你审核' : baseLabel;
      const nextTask = next?.id;
      const taskChips = (member.tasks || []).map((task) => {
        const taskStatus = task.status === "running" ? "working" : task.status === "waiting_human" ? "human" : task.status === "blocked" || task.status === "failed" ? "blocked" : task.status === "done" ? "done" : task.status === "skipped" ? "done" : task.status === "ready" ? "ready" : "waiting";
        const title = task.summary || task.error || "";
        return `<span class="team-task-chip team-task-chip--${esc(taskStatus)}${task.id === nextTask ? " is-next" : ""}" title="${esc(title)}">${esc(task.label || task.id)}</span>`;
      }).join("");
      return `<li class="team-member ${cls}${member.role === "leader" ? " team-member--leader" : ""}">
        ${teamAvatar(member)}
        <div class="team-member-copy"><div class="team-member-head"><strong>${esc(member.name)}</strong>${member.role === "leader" ? '<span class="team-role">主 Agent</span>' : ""}<span class="team-status">${esc(label)}</span></div>
        <p class="team-duty">${esc(member.duty)}</p>
        <p class="team-detail">${esc(member.detail)}</p>
        ${taskChips ? `<div class="team-task-chips">${taskChips}</div>` : ""}</div>
      </li>`;
    }).join("");
    const taskTrack = (team.tasks || []).length ? `<ol class="team-task-track" aria-label="任务清单">${(team.tasks || []).map((task, index) => {
      const key = task.status === "running" ? "working" : task.status === "waiting_human" ? "human" : task.status === "blocked" || task.status === "failed" ? "blocked" : task.status === "done" || task.status === "skipped" ? "done" : task.status === "ready" ? "ready" : "waiting";
      const isNext = next && next.id === task.id && !live;
      return `<li class="team-task-step team-task-step--${esc(key)}${isNext ? " is-next" : ""}${task.mode === "human" ? " is-gate" : ""}" title="${esc(task.description || "")}"><span class="team-task-node">${task.status === "done" || task.status === "skipped" ? icon("check") : task.status === "blocked" || task.status === "failed" ? icon("alert-triangle") : task.status === "running" ? '<span class="spinner"></span>' : index + 1}</span><span class="team-task-label">${esc(task.label)}</span><small>${esc(task.agent_name || "")}</small></li>`;
    }).join("")}</ol>` : "";
    const handoffs = (team.handoffs || []).slice(-4).reverse();
    const log = handoffs.length ? `<details class="team-log"><summary>${icon("document")}最近交接 · ${handoffs.length} 条</summary><ol>${handoffs.map(item => {
      const from = members.find(m => m.id === item.from)?.name || item.from;
      const to = members.find(m => m.id === item.to)?.name || item.to;
      return `<li><span>${esc(from)} → ${esc(to)}</span><p>${esc(item.message)}</p><time>${esc(fmtDate(item.at))}</time></li>`;
    }).join("")}</ol></details>` : "";
    let footer;
    if (managed) {
      footer = `<div class="team-next">${icon('aperture')}<div><strong>${esc(managed.label)}</strong><p>${esc(managed.note)}</p></div><button class="btn btn-secondary btn-sm" type="button" data-action="show-operation">查看运营进度</button></div>`;
    } else if (live) {
      const elapsed = activity?.since ? `<span class="work-elapsed team-elapsed" data-work-since="${Number(Date.parse(activity.since)) || 0}"><span class="work-clock">${esc(elapsedSince(activity.since))}</span></span>` : "";
      footer = `<div class="team-next team-next--live" role="status"><span class="spinner" aria-hidden="true"></span><div><strong>${esc(activity?.agent_name || "智能体")} · ${esc(activity?.label || "正在执行")}</strong><p>${icon("shield")}自动运行会在需要确认、人工审核、发布或失败时停下；不会自动通过审核或发布。</p>${elapsed}</div><div class="team-next-actions">${teamNextActions(team, ui.project)}</div></div>`;
    } else if (next && next.status === "waiting_human") {
      footer = `<div class="team-next team-next--human">${icon("shield")}<div><strong>轮到你决定</strong><p>${esc(next.summary || team.next_label)}。代理只做准备，不会替你看片、通过审核或发布。</p></div><div class="team-next-actions">${teamNextActions(team, ui.project)}<a class="btn btn-secondary btn-sm" href="#/agents/projects/${encodeURIComponent(ui.project)}">${icon("team")}智能体编排</a></div></div>`;
    } else if (next && next.status === "blocked") {
      footer = `<div class="team-next team-next--blocked">${icon("alert-triangle")}<div><strong>「${esc(next.label)}」需要先处理</strong><p>${esc(next.error || next.summary || "请查看任务明细")}。处理后可在这里重试；失败不会自动重复计费。</p></div><div class="team-next-actions">${teamNextActions(team, ui.project)}<a class="btn btn-secondary btn-sm" href="#/agents/projects/${encodeURIComponent(ui.project)}">${icon("team")}智能体编排</a></div></div>`;
    } else if (next && next.status === "ready") {
      const confirmMode = next.mode === "confirm";
      footer = `<div class="team-next">${icon("aperture")}<div><strong>下一步 · ${esc(next.label)} · ${esc(next.agent_name || "")}</strong><p>${confirmMode ? "这一步设置为执行前确认，需要你确认后才执行。" : "每次执行一步，或自动运行到人工关口。完成后可在这里查看结果。"}${next.cost === "paid" ? " 这一步可能产生模型/配音费用。" : ""}</p></div><div class="team-next-actions">${teamNextActions(team, ui.project)}<a class="btn btn-secondary btn-sm" href="#/agents/projects/${encodeURIComponent(ui.project)}">${icon("team")}智能体编排</a></div></div>`;
    } else if (step === "revise") {
      footer = `<div class="team-next team-next--human">${icon("pen")}<div><strong>AI 已停下，等你修改</strong><p>${esc(team.next_label)}。改完并重新制作后，审核员会再检查一次；不会自动通过或发布。</p></div><button class="btn btn-secondary btn-sm" type="button" data-action="edit-script" data-id="${esc(ui.project)}">${icon("pen")}修改脚本</button></div>`;
    } else if (!next) {
      footer = `<div class="team-next team-next--done">${icon("check-circle")}<div><strong>任务清单已完成</strong><p>${esc(team.run?.summary || team.next_label || "所有步骤已完成。")}</p></div><a class="btn btn-secondary btn-sm" href="#/agents/projects/${encodeURIComponent(ui.project)}">${icon("team")}智能体编排</a></div>`;
    } else {
      footer = `<div class="team-next team-next--human">${icon("clock")}<div><strong>等前一步完成</strong><p>${esc(next.summary || "当前任务还在等待前置步骤。")}</p></div><a class="btn btn-secondary btn-sm" href="#/agents/projects/${encodeURIComponent(ui.project)}">${icon("team")}智能体编排</a></div>`;
    }
    const suggested = managed ? [] : ui.data.suggestions || [];
    const runStatus = team.run ? (team.run.status === "running" ? "运行中" : { ready: "可继续", waiting_human: "等你确认", waiting_confirm: "待你确认执行", completed: "已完成", failed: "已停下", cancelled: "已停止" }[team.run.status] || team.run.status) : "";
    return `<section class="team-panel" id="project-team" aria-label="项目创作组" data-step="${esc(step)}">
      <div class="team-head"><div><span class="overline">CREW / 项目创作组 · ${esc(team.blueprint?.name || "标准创作组")}</span><h2 class="team-title">${leader ? `主 Agent「${esc(leader.name)}」带 ${Math.max(0, members.length - 1)} 个子 Agent 协作` : `这个项目由 ${members.length} 个角色协作`}</h2>
        ${totalTasks ? `<p class="team-sub">${doneTasks}/${totalTasks} 个任务已完成${runStatus ? ` · 最近运行：${esc(runStatus)}` : ""}${team.next_task?.id ? ` · 下一步：${esc(team.next_task.label)}` : ""}</p>` : ""}</div><div class="team-head-side"><a class="team-open-agents" href="#/agents/projects/${encodeURIComponent(ui.project)}">${icon("team")}完整编排</a><span class="team-badge">${icon("shield")}${managed ? '按运营方案执行' : '关键决定由你把关'}</span></div></div>
      ${taskTrack}
      <ul class="team-grid">${cards}</ul>
      ${suggested.length && ['produce','revise'].includes(step) ? `<details class="team-log"><summary>${icon('image')}查看 ${suggested.length} 幕配图建议</summary><ol>${suggested.map(s=>`<li><span>第 ${s.scene + 1} 幕 · ${esc(s.headline)}</span><p>${esc(s.name)} · ${esc(s.license || '未标注许可，请核实使用权')}</p></li>`).join('')}</ol><button type="button" class="btn btn-secondary btn-sm" data-action="team-images">在分镜中预览，保存后生效</button></details>` : ''}
      ${log}
      ${footer}
    </section>`;
  }

  function teamSchedulePoll(projectId) {
    clearTimeout(teamUI.pollTimer);
    teamUI.pollTimer = null;
    if (!teamIsLive(teamUI.data?.team) || STATE.route.view !== "project" || STATE.route.id !== projectId) return;
    teamUI.pollTimer = setTimeout(async () => {
      if (STATE.route.view !== "project" || STATE.route.id !== projectId) return;
      await loadTeam(projectId, null, { silent: true });
    }, 1500);
  }

  async function loadTeam(projectId, revision, { silent = false } = {}) {
    const generation = ++teamUI.generation;
    if (!silent) Object.assign(teamUI, { project: projectId, data: null, error: '' });
    else teamUI.project = projectId;
    try {
      const result = await api(`/api/projects/${encodeURIComponent(projectId)}/team`);
      if (generation !== teamUI.generation) return;
      const previous = teamUI.data?.team;
      const wasLive = Boolean(previous && teamIsLive(previous));
      teamUI.data = result;
      teamUI.project = projectId;
      teamUI.error = '';
      const nowLive = teamIsLive(result.team);
      teamUI.wasRunning = nowLive;
      if (STATE.route.view === "project" && STATE.route.id === projectId) {
        const host = $("#project-team");
        if (host) host.outerHTML = teamBoard();
        if (wasLive && !nowLive) {
          try { await loadCore(); } catch (_) {}
          if (STATE.route.view === "project" && STATE.route.id === projectId) {
            teamUI.wasRunning = false;
            await loadDetail(projectId, { silent: true, keepPreflight: true });
          }
        } else if (nowLive) teamSchedulePoll(projectId);
      }
    } catch (error) {
      if (generation === teamUI.generation) {
        teamUI.error = error.message || String(error);
        if (STATE.route.view === "project" && STATE.route.id === projectId) {
          const host = $("#project-team");
          if (host) host.outerHTML = teamBoard();
        }
      }
    }
  }

  async function teamStartRun(projectId, mode) {
    if (teamUI.busy) return;
    const data = teamUI.data;
    if (!data) return;
    teamUI.busy = true;
    const host = $("#project-team");
    if (host) host.outerHTML = teamBoard();
    try {
      await api(`/api/projects/${encodeURIComponent(projectId)}/team/orchestrate`, { method: "POST", body: { mode, revision: data.revision } });
      toast(mode === "auto" ? "已开始自动运行；遇到人工关口或失败会停下。" : "已开始执行这一步。", "info", "智能体编排");
      teamUI.busy = false;
      await loadTeam(projectId, null, { silent: true });
    } catch (error) {
      teamUI.busy = false;
      toast(error.message || String(error), "error", "智能体编排");
      if (STATE.route.view === "project" && STATE.route.id === projectId) await loadTeam(projectId, null, { silent: true });
    }
  }

  document.addEventListener("click", async event => {
    const el = event.target.closest("[data-action=team-advance],[data-action=team-step],[data-action=team-auto],[data-action=team-cancel],[data-action=show-team],[data-action=team-images],[data-action=show-operation]");
    if (!el) return;
    event.preventDefault();
    event.stopPropagation();
    if (el.dataset.action === 'show-team') return $('#project-team')?.scrollIntoView({block:'center'});
    if (el.dataset.action === 'show-operation') return $('#managed-project')?.scrollIntoView({block:'center'});
    if (STATE.detail?.project && managedProject(STATE.detail.project, flowInfo(STATE.detail.project,STATE.detail.publications))) return;
    if (!teamUI.data || teamUI.project !== STATE.route.id) return;
    const projectId = el.dataset.id || teamUI.project;
    if (el.dataset.action === 'team-images') {
      try { await openScriptEditor(teamUI.project, teamUI.data); } catch(e) { toast(e.message, 'error'); }
      return;
    }
    const team = teamUI.data.team;
    if (el.dataset.action === 'team-cancel') {
      confirmDialog({
        eyebrow: "停止排队",
        title: "让智能体在当前步骤后停下？",
        lead: "已经完成的步骤和产物会保留；正在执行的那一步会先做完，不会中途打断渲染或配音。",
        note: "停止后不会自动继续后续任务，你可以稍后再点执行。",
        confirmLabel: "停止排队",
        onConfirm: async () => {
          await api(`/api/projects/${encodeURIComponent(projectId)}/team/cancel`, { method: "POST", body: {} });
          toast("已请求停止；当前步骤完成后会停下并保留结果。", "info");
          await loadTeam(projectId, null, { silent: true });
        },
      });
      return;
    }
    const next = team.next_task;
    if (!next || next.mode === "human") return;
    if (el.dataset.action === 'team-advance') {
      // Legacy action id kept as an alias for step mode.
    }
    const mode = el.dataset.action === 'team-auto' ? 'auto' : 'step';
    if (mode === 'auto' && next.mode === 'confirm') { toast('这一步需要你确认后执行。', 'info'); return; }
    confirmDialog({
      eyebrow: mode === 'auto' ? '自动运行' : '单步执行',
      title: mode === 'auto' ? '让智能体自动运行到关口？' : (next.mode === 'confirm' ? `确认并执行「${next.label}」？` : `执行「${next.label}」？`),
      lead: `使用「${team.blueprint?.name || "团队方案"}」的任务清单。`,
      rows: [
        ["项目", teamUI.data.project?.name || projectId],
        [mode === 'auto' ? '接下来执行' : '本次执行', `${next.label} · ${next.agent_name || ""}（${next.action_label || next.action}）`],
        ...(next.cost === 'paid' ? [['费用提示', '这一步可能调用在线模型或配音并产生费用。']] : []),
      ],
      note: mode === 'auto' ? '自动运行只执行自动任务；遇到需要确认的步骤、人工审核、发布或失败会停下。不会自动通过审核或发布，失败不会自动重试。' : '只执行当前这一步，完成后停下等你决定。不会自动通过审核或发布，失败不会自动重试。',
      confirmLabel: mode === 'auto' ? '开始自动运行' : (next.mode === 'confirm' ? '确认并执行' : '执行这一步'),
      onConfirm: () => teamStartRun(projectId, mode),
    });
  }, true);

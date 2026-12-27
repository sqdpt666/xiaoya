  // Project crew: six fixed roles plus a director that reads real artifacts.
  // The board is read-only truth from the server; only safe steps can be run
  // by the crew, and human review/publishing always stays with the operator.
  const teamUI = { project: "", data: null, error: "", generation: 0, busy: false };

  const TEAM_STATUS = {
    done: ["已完成", "is-done"],
    ready: ["已就绪", "is-ready"],
    working: ["进行中", "is-working"],
    waiting: ["等前一步", "is-waiting"],
    blocked: ["需要处理", "is-blocked"],
    human: ["等你确认", "is-human"],
  };

  function teamAvatar(member) {
    const glyph = { director: "◆", writer: "✎", art: "▣", voice: "♪", qa: "✓", reviewer: "◎" }[member.id] || "•";
    return `<span class="team-avatar team-avatar--${esc(member.id)}" aria-hidden="true">${glyph}</span>`;
  }

  function teamBoard() {
    const ui = teamUI;
    if (ui.error) return `<div id="project-team" class="team-panel"><p class="team-note team-note--error">${esc(ui.error)}</p><button class="btn btn-secondary" data-action="reload-detail" data-id="${esc(ui.project)}">重新读取</button></div>`;
    if (!ui.data || ui.project !== STATE.route.id) return `<div id="project-team" class="team-panel"><p class="team-note">正在读取项目分工…</p></div>`;
    const team = ui.data.team;
    const detail = STATE.detail;
    const managed = detail?.project && managedProject(detail.project,flowInfo(detail.project,detail.publications));
    const step = team.next_step;
    const managedLive = Boolean(managed && (managed.m.activity?.running || STATE.working.has(ui.project)));
    const members = (team.members || []).map(member => {
      if (!managed) {
        if (step === 'revise' && member.id === 'director') return {...member, status: 'human', detail: '已退回：等你修改后重新制作'};
        return member;
      }
      const {stage,label,gate,legacy} = managed;
      if (member.id === 'director') {
        const status = stage === 'sent' ? 'done'
          : stage === 'blocked' ? 'blocked'
            : ['paused','changes','video','materials','unknown'].includes(stage) ? 'human'
              : stage === 'running' ? (managedLive ? 'working' : 'human')
                : stage === 'queued' ? (managedLive ? 'waiting' : 'human')
                  : gate ? 'human' : 'waiting';
        return {...member, detail: label, status};
      }
      if (member.id === 'reviewer') return {...member,detail:legacy ? '制作后由你审核并发布' : ['video','changes','materials'].includes(stage) ? label : stage === 'sent' ? '已提交，等待平台处理' : '按运营方案预审与送审',status:['changes','video','materials'].includes(stage) ? 'human' : stage === 'sent' ? 'done' : 'waiting'};
      return member;
    });
    const canRun = !team.needs_confirmation && !["done", "revise"].includes(step);
    const actionLabel = { script: "让脚本分镜开工", produce: "让团队做出成片", review: "让审核员预审" }[step] || "";
    const cards = members.map(member => {
      const [baseLabel, cls] = TEAM_STATUS[member.status] || [member.status, ""];
      const waitingToRevise = member.status === 'human' && ((managed && managed.stage === 'changes') || (!managed && step === 'revise'));
      const label = waitingToRevise ? '等你修改' : (member.status === 'human' && managed && managed.stage === 'video') ? '等你审核' : baseLabel;
      return `<li class="team-member ${cls}">
        ${teamAvatar(member)}
        <div class="team-member-copy"><div class="team-member-head"><strong>${esc(member.name)}</strong><span class="team-status">${esc(label)}</span></div>
        <p class="team-duty">${esc(member.duty)}</p>
        <p class="team-detail">${esc(member.detail)}</p></div>
      </li>`;
    }).join("");
    const handoffs = (team.handoffs || []).slice(-4).reverse();
    const log = handoffs.length ? `<details class="team-log"><summary>${icon("document")}最近交接 · ${handoffs.length} 条</summary><ol>${handoffs.map(item => {
      const from = members.find(m => m.id === item.from)?.name || item.from;
      const to = members.find(m => m.id === item.to)?.name || item.to;
      return `<li><span>${esc(from)} → ${esc(to)}</span><p>${esc(item.message)}</p><time>${esc(fmtDate(item.at))}</time></li>`;
    }).join("")}</ol></details>` : "";
    let footer;
    if (managed) {
      footer = `<div class="team-next">${icon('aperture')}<div><strong>${esc(managed.label)}</strong><p>${esc(managed.note)}</p></div><button class="btn btn-secondary btn-sm" type="button" data-action="show-operation">查看运营进度</button></div>`;
    } else if (team.needs_confirmation && step !== 'revise') {
      footer = `<div class="team-next team-next--human">${icon("shield")}<div><strong>轮到你决定</strong><p>${esc(team.next_label)}。代理只做准备，不会替你看片、通过审核或发布。</p></div></div>`;
    } else if (step === "revise") {
      footer = `<div class="team-next team-next--human">${icon("pen")}<div><strong>AI 已停下，等你修改</strong><p>${esc(team.next_label)}。改完并重新制作后，审核员会再检查一次；不会自动通过或发布。</p></div><button class="btn btn-secondary btn-sm" type="button" data-action="edit-script" data-id="${esc(ui.project)}">${icon("pen")}修改脚本</button></div>`;
    } else if (step === "done") {
      footer = `<div class="team-next team-next--done">${icon("check-circle")}<div><strong>这一条已经完成</strong><p>${esc(team.next_label)}。</p></div></div>`;
    } else {
      footer = `<div class="team-next">${icon("aperture")}<div><strong>下一步 · ${esc(team.next_label)}</strong><p>每次执行一步。完成后可在这里查看结果。</p></div><button class="btn btn-primary btn-sm" type="button" data-action="team-advance" data-id="${esc(ui.project)}"${ui.busy || !canRun || STATE.working.has(ui.project) ? " disabled" : ""}>${ui.busy ? `<span class="spinner"></span>正在处理…` : `${icon("play")}${esc(actionLabel)}`}</button></div>`;
    }
    const suggested = managed ? [] : ui.data.suggestions || [];
    return `<section class="team-panel" id="project-team" aria-label="项目创作组" data-step="${esc(step)}">
      <div class="team-head"><div><span class="overline">CREW / 项目创作组</span><h2 class="team-title">这个项目由 6 个角色协作</h2></div><span class="team-badge">${icon("shield")}${managed ? '按运营方案执行' : '关键决定由你把关'}</span></div>
      <ul class="team-grid">${cards}</ul>
      ${suggested.length && ['produce','revise'].includes(step) ? `<details class="team-log"><summary>${icon('image')}查看 ${suggested.length} 幕配图建议</summary><ol>${suggested.map(s=>`<li><span>第 ${s.scene + 1} 幕 · ${esc(s.headline)}</span><p>${esc(s.name)} · ${esc(s.license || '未标注许可，请核实使用权')}</p></li>`).join('')}</ol><button type="button" class="btn btn-secondary btn-sm" data-action="team-images">在分镜中预览，保存后生效</button></details>` : ''}
      ${log}
      ${footer}
    </section>`;
  }

  async function loadTeam(projectId, revision) {
    const generation = ++teamUI.generation;
    Object.assign(teamUI, { project: projectId, data: null, error: '' });
    try {
      const result = await api(`/api/projects/${encodeURIComponent(projectId)}/team`);
      if (generation !== teamUI.generation) return;
      if (result.revision !== revision) throw Error('项目已有新版本，请重新读取。');
      teamUI.data = result;
    } catch (error) {
      if (generation === teamUI.generation) teamUI.error = error.message || String(error);
    } finally {
      if (generation === teamUI.generation && STATE.route.view === "project" && STATE.route.id === projectId) {
        const host = $("#project-team");
        if (host) host.outerHTML = teamBoard();
      }
    }
  }

  async function advanceTeam(projectId, body) {
    if (teamUI.busy) return;
    teamUI.busy = true;
    const host = $("#project-team");
    if (host) host.outerHTML = teamBoard();
    try {
      const result = await api(`/api/projects/${encodeURIComponent(projectId)}/team/advance`, { method: "POST", body });
      toast(result.team.next_label, result.team.members.some(m=>m.status === 'blocked') ? 'warning' : 'success', '项目创作组');
    } catch (error) {
      toast(error.message || String(error), "error", "请检查最新进度");
    } finally {
      teamUI.busy = false;
      await loadCore();
      if (STATE.route.view === 'project') await loadDetail(STATE.route.id, {silent:true});
    }
  }

  document.addEventListener("click", async event => {
    const el = event.target.closest("[data-action=team-advance],[data-action=show-team],[data-action=team-images],[data-action=show-operation]");
    if (!el) return;
    event.preventDefault();
    event.stopPropagation();
    if (el.dataset.action === 'show-team') return $('#project-team')?.scrollIntoView({block:'center'});
    if (el.dataset.action === 'show-operation') return $('#managed-project')?.scrollIntoView({block:'center'});
    if (STATE.detail?.project && managedProject(STATE.detail.project,flowInfo(STATE.detail.project,STATE.detail.publications))) return;
    if (!teamUI.data || teamUI.project !== STATE.route.id) return;
    if (el.dataset.action === 'team-images') {
      try { await openScriptEditor(teamUI.project, teamUI.data); } catch(e) { toast(e.message, 'error'); }
      return;
    }
    const body = {step:teamUI.data.team.next_step, revision:teamUI.data.revision};
    confirmDialog({title:teamUI.data.team.next_label, lead:teamUI.data.project.name,
      rows:[['当前设置',providerSummary()]], note:'使用在线模型或配音时可能产生费用。本次不会自动发布。',
      confirmLabel:'执行这一步', onConfirm:()=>advanceTeam(el.dataset.id, body)});
  }, true);

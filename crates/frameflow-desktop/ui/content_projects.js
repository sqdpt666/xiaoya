  // 统一项目视图：视频、兴趣卡（以及未来更多内容）都以「项目」呈现，共用固定五步流程。
  // 数据来自 /api/content/projects；每个项目由自己的内容策略给出阶段状态与工作台入口。
  const CONTENT_KIND_FALLBACK = { video: "视频", interest_card: "兴趣卡", image_text: "图文" };
  const CONTENT_STAGE_STATE_LABEL = { done: "已完成", current: "当前阶段", todo: "待开始", blocked: "需先处理" };

  function contentKindPill(kind, label) {
    return `<span class="cp-kind cp-kind--${esc(kind)}">${esc(label || CONTENT_KIND_FALLBACK[kind] || kind)}</span>`;
  }

  function contentPipelineBar(project, shortLabels) {
    const labels = shortLabels || ["热点与素材", "选题", "制作", "审核", "发布"];
    const states = Array.isArray(project.stage_states) ? project.stage_states : [];
    const steps = labels.map((label, index) => {
      const state = states[index] || "todo";
      const glyph = state === "done" ? icon("check") : state === "blocked" ? icon("alert-triangle") : String(index + 1);
      const title = `${label}：${CONTENT_STAGE_STATE_LABEL[state] || state}`;
      return `<li class="cp-flow-step cp-flow-step--${esc(state)}" title="${esc(title)}"${state === "current" ? ' aria-current="step"' : ""}>
        <span class="cp-flow-node">${glyph}</span><span class="cp-flow-label">${esc(label)}</span>
      </li>`;
    }).join("");
    return `<ol class="cp-flow" aria-label="五步流程（${esc(project.current_stage_label || "")}）">${steps}</ol>`;
  }

  function contentProjectCard(project, shortLabels) {
    const kind = project.kind || "video";
    const accounts = (project.account_ids || []).map((id) => (typeof accountName === "function" ? accountName(id) : id));
    const accountText = accounts.length === 1
      ? accounts[0]
      : accounts.length ? `${accounts.length} 个抖音号`
        : (kind === "interest_card" ? "创作者中心项目" : kind === "image_text" ? "本地图文稿" : "未选账号");
    const updated = project.updated_at && typeof fmtDate === "function" ? fmtDate(project.updated_at) : "时间未返回";
    const topicLine = project.topic && project.topic !== project.title ? `<p class="cp-card-topic">${esc(project.topic)}</p>` : "";
    const workbench = project.workbench || (kind === "video" ? `#/projects/${encodeURIComponent(project.id)}` : kind === "image_text" ? `#/image-text/${encodeURIComponent(project.id)}` : "#/interest-cards");
    const findText = [project.title, project.topic || "", project.id, project.status || "", project.current_stage_label || "", project.current_substep || "", kind, ...accounts].join(" ");
    // Video cards share the same "who acts next" model as the home inbox and
    // project page. Interest cards keep their strategy-provided status.
    const full = kind === "video" && typeof projectById === "function" ? projectById(project.id) : null;
    const info = full && typeof flowInfo === "function" ? flowInfo(full) : null;
    const operation = full && info && typeof managedProject === "function" ? managedProject(full, info) : null;
    const attention = full && info && typeof projectAttention === "function" ? projectAttention(full, info, operation) : null;
    const statusText = attention ? attention.label : (project.status || "");
    const live = attention?.owner === "ai";
    const statusClass = attention ? ` cp-status--${esc(attention.owner)}${live ? " is-live" : ""}${attention.tone === "danger" ? " is-danger" : ""}` : "";
    const nextText = attention
      ? (live ? "下一步：等 AI 处理完成，会自动更新" : `下一步：${attention.cta}`)
      : `当前：${project.current_stage_label || ""}`;
    const cta = attention ? attention.cta : "进入工作台";
    return `<article class="cp-card cp-card--${esc(kind)}${info?.rejected ? " cp-card--rejected" : ""}" data-find="${esc(findText)}">
      <div class="cp-card-head">${contentKindPill(kind, project.kind_label)}<span class="cp-status${statusClass}">${live ? '<span class="spinner cp-spinner" aria-hidden="true"></span>' : ""}${esc(statusText)}</span></div>
      <h3 class="cp-title"><a href="${esc(workbench)}">${esc(project.title || project.id)}</a></h3>
      ${topicLine}
      ${contentPipelineBar(project, shortLabels)}
      ${project.current_substep ? `<p class="cp-substep">${icon("arrow-right")}当前小步骤：${esc(project.current_substep)}</p>` : ""}
      <div class="cp-meta"><span>${icon("calendar")}${esc(updated)}</span><span>${icon(kind === "interest_card" ? "cards" : kind === "image_text" ? "assets" : "douyin")}${esc(accountText)}</span></div>
      <div class="cp-foot"><span class="cp-next${attention ? ` cp-next--${esc(attention.owner)}` : ""}">${esc(nextText)}</span><a class="btn ${attention && !live && attention.priority >= 70 ? "btn-primary" : "btn-secondary"} btn-sm" href="${esc(workbench)}">${esc(cta)}${icon("arrow-right")}</a></div>
    </article>`;
  }

  function renderContentProjects() {
    const data = STATE.contentList;
    const kinds = data?.kinds || [];
    const projects = data?.projects || [];
    const filter = STATE.contentKindFilter || "all";
    const pipeline = kinds[0]?.stages || [];
    const shortLabels = pipeline.length ? pipeline.map((stage) => stage.short_label || stage.label) : null;
    const counts = new Map(kinds.map((info) => [info.kind, info.project_count]));
    const allCount = projects.length || [...counts.values()].reduce((sum, value) => sum + value, 0);
    const filtered = filter === "all" ? projects : projects.filter((project) => project.kind === filter);
    const kindOrder = kinds.length ? kinds.map((info) => info.kind) : Object.keys(CONTENT_KIND_FALLBACK);

    const pills = [`<button type="button" class="filter-pill${filter === "all" ? " is-active" : ""}" data-action="filter-content-kind" data-kind="all">全部<span class="pill-count">${allCount}</span></button>`]
      .concat(kindOrder.map((kind) => {
        const info = kinds.find((item) => item.kind === kind);
        const count = counts.get(kind) ?? projects.filter((project) => project.kind === kind).length;
        return `<button type="button" class="filter-pill${filter === kind ? " is-active" : ""}" data-action="filter-content-kind" data-kind="${esc(kind)}">${esc(info?.label || CONTENT_KIND_FALLBACK[kind] || kind)}<span class="pill-count">${count}</span></button>`;
      }))
      .join("");

    const legend = pipeline.length
      ? `<ol class="cp-legend-steps">${pipeline.map((stage, index) => `<li><span class="cp-legend-index">${index + 1}</span>${esc(stage.label)}</li>`).join('<li class="cp-legend-arrow" aria-hidden="true">→</li>')}</ol>`
      : "";

    const error = STATE.contentError
      ? `<div class="form-alert" role="alert">${icon("alert-circle")}<span>统一项目列表读取失败：${esc(STATE.contentError)}</span></div>`
      : "";
    let body = "";
    if (!data && STATE.contentError) {
      body = `<section class="panel cp-empty">${icon("alert-triangle")}<h2>暂时读不到内容项目</h2><p>${esc(STATE.contentError)}</p><div class="cp-empty-actions"><button class="btn btn-primary" type="button" data-action="refresh">${icon("refresh")}重试</button></div></section>`;
    } else if (!data) {
      body = `<div class="state-card"><div class="loader-visual" style="margin-bottom:8px"><span class="loader-orbit"></span><span class="loader-orbit loader-orbit--two"></span><span class="loader-core">${icon("overview")}</span></div><h2 class="state-card-title">正在读取内容项目</h2><p class="state-card-text">汇总视频、兴趣卡与统一的五步流程…</p></div>`;
    } else if (filtered.length) {
      body = `<div class="cp-grid">${filtered.map((project) => contentProjectCard(project, shortLabels)).join("")}</div>`;
    } else {
      const anyProjects = projects.length > 0;
      body = `<section class="panel cp-empty">${icon("projects")}
        <h2>${anyProjects ? "这个类型还没有项目" : "还没有内容项目"}</h2>
        <p>${anyProjects ? "切换到「全部」或其他类型看看。" : "视频和兴趣卡都是项目；从一条视频开始，或者到兴趣卡工作区拉取 / 新建一张兴趣卡。"}</p>
        <div class="cp-empty-actions">
          <button class="btn btn-primary" type="button" data-action="new-project">${icon("plus")}新建视频</button>
          <a class="btn btn-secondary" href="#/interest-cards">${icon("cards")}打开兴趣卡工作区</a>
        </div>
      </section>`;
    }

    return `<div class="content-projects-page">
      <div class="page-head"><div class="page-head-copy"><div class="page-kicker">PROJECTS / 五步内容流水线</div>
        <h1 class="page-title">项目</h1>
        <p class="page-desc">从热点到发布，每条内容都走同一条五步流程。卡片上直接标出下一步由谁来做：AI 正在处理，还是等你决定。</p></div>
        <div class="page-actions">
          <a class="btn btn-secondary btn-sm" href="#/trash" aria-label="打开回收站，${STATE.trash.length} 个项目">${icon("trash")}回收站${STATE.trash.length ? ` <b>${STATE.trash.length}</b>` : ""}</a>
          <a class="btn btn-secondary btn-sm" href="#/interest-cards">${icon("cards")}兴趣卡工作区</a>
          <button class="btn btn-primary btn-sm" type="button" data-action="new-project">${icon("plus")}新建视频</button>
        </div>
      </div>
      ${legend ? `<section class="panel cp-legend" aria-label="所有内容类型共用的五步流程"><span class="overline">COMMON PIPELINE / 统一五步流程</span>${legend}</section>` : ""}
      ${error}
      <div class="find-row">${findBox("projects", "搜索项目、类型或当前阶段")}
        <div class="filter-pills" role="group" aria-label="按内容类型筛选项目">${pills}</div>
        <button id="content-filter-reset" type="button" data-action="reset-content" class="btn btn-secondary btn-sm">清除筛选</button>
      </div>
      <p id="find-empty" class="compact-empty" role="status" hidden>没有匹配的项目，试试其他关键词或类型。</p>
      ${body}
    </div>`;
  }

  // 项目页每次进入都重新读取统一列表，保证刚在兴趣卡工作区拉取 / 校验 / 提交后的状态立即可见。
  async function refreshContentProjects() {
    try {
      STATE.contentList = await api("/api/content/projects");
      STATE.contentError = null;
    } catch (error) {
      STATE.contentError = error.message || String(error);
    }
  }

  // Account editorial rules and project recovery. Kept in a separate module
  // so the regular project workspace remains focused on making and review.
  function editorialFor(account) {
    const raw = account?.metadata?.editorial || {};
    return {
      positioning: String(raw.positioning || ""),
      directions: Array.isArray(raw.directions) ? raw.directions : [],
      promo: raw.promo === true,
    };
  }
  const EDITORIAL_DIRECTIONS = [
    ["general", "多题材创作", "按账号定位创作知识、教程、故事、资讯、产品或生活内容"],
    ["hot_news", "AI 热点资讯", "核实来源再讲，不把选题当已发生新闻"],
    ["ai_tutorial", "AI 实用教程", "用一个具体任务讲清怎么用 AI"],
    ["product_promo", "小芽产品宣传", "用真实功能与流程做演示"],
  ];
  function editorialFields(editorial = {}, prefix = "profile") {
    const e = { positioning: editorial.positioning || "", directions: editorial.directions || [], promo: editorial.promo === true };
    return `<fieldset class="ff-editorial"><legend>创作定位 <span>让选题不跑偏</span></legend>
      <div class="field"><label class="field-label" for="${prefix}-positioning">账号定位与受众</label><textarea class="text-area" id="${prefix}-positioning" name="positioning" rows="3" maxlength="1000" placeholder="例如：面向想学 AI 的普通人，用具体任务讲实操，不夸大收益；不选与 AI 无关的泛生活话题。">${esc(e.positioning)}</textarea><p class="field-hint">这是后续选题、脚本和制作的创作要求，不会改写抖音主页。</p></div>
      <div class="field"><span class="field-label">允许发布的方向 <span class="field-req">至少选一项</span></span><div class="ff-direction-options">${EDITORIAL_DIRECTIONS.map(([key, label, hint]) => `<label><input type="checkbox" name="${prefix}-direction" value="${key}" ${e.directions.includes(key) ? "checked" : ""}><span><strong>${label}</strong><small>${hint}</small></span></label>`).join("")}</div></div>
      <label class="md-check"><input type="checkbox" id="${prefix}-promo" ${e.promo ? "checked" : ""}><span><strong>片尾加一句宣传结束语</strong><small>最后独立一段配音并出字幕：“本视频有小芽APP自动制作发出”。只对启用后新生成的脚本生效。</small></span></label>
    </fieldset>`;
  }
  function readEditorialFields(root, prefix = "profile") {
    return {
      positioning: String(root.querySelector(`#${prefix}-positioning`)?.value || "").trim(),
      directions: Array.from(root.querySelectorAll(`input[name="${prefix}-direction"]:checked`)).map(x => x.value),
      promo: root.querySelector(`#${prefix}-promo`)?.checked === true,
    };
  }
  function editorialSummary(account) {
    const e = editorialFor(account);
    if (!e.positioning && !e.directions.length && !e.promo) {
      return `<div class="ff-positioning ff-positioning--empty"><strong>还没有设置内容定位</strong><span>选题仍沿用通用提纲；先设置 AI 方向，自动制作才有明确边界。</span></div>`;
    }
    return `<div class="ff-positioning"><div class="ff-positioning-head"><strong>${e.directions.length ? e.directions.map(k => esc(EDITORIAL_DIRECTIONS.find(d => d[0] === k)?.[1] || k)).join(" · ") : "未选择内容方向"}</strong><span>${e.promo ? "片尾启用小芽宣传语" : "不追加固定片尾"}</span></div>${e.positioning ? `<p>${esc(e.positioning)}</p>` : ""}</div>`;
  }
  function directionForProject(project) {
    return EDITORIAL_DIRECTIONS.find(([k]) => k === project?.direction)?.[1] || "AI 实用教程";
  }
  function projectTrashButton(project) {
    return `<button class="project-trash-btn" type="button" data-action="trash-project" data-id="${esc(project.id)}" title="移入回收站（可恢复）" aria-label="将「${esc(projectTitle(project))}」移入回收站">${icon("trash")}</button>`;
  }
  async function trashProject(id) {
    const project = STATE.projects.find(p => p.id === id);
    if (!project) return;
    confirmDialog({
      eyebrow: "项目回收站", title: "把这个项目移入回收站？",
      lead: `「${projectTitle(project)}」会从项目列表隐藏，但项目文件、脚本与成片都会保留。`,
      rows: [["项目", projectTitle(project)], ["保留位置", "回收站 · 可恢复"]],
      note: "回收站里再次删除才会彻底删除本机项目文件。抖音上已发布的作品不会因此被删除。",
      confirmLabel: "移入回收站", onConfirm: async () => {
        await api(`/api/projects/${encodeURIComponent(id)}/trash`, { method: "POST", body: {} });
        await loadCore();
        if (STATE.route.view === "project" && STATE.route.id === id) location.hash = "#/trash";
        else render();
        toast(`「${projectTitle(project)}」已移入回收站，可随时恢复。`, "success", "已移入回收站");
      },
    });
  }
  function renderTrash() {
    const items = STATE.trash || [];
    const cards = items.map(project => {
      const accounts = (project.target_account_ids || []).map(id => accountById(id)?.display_name || id).join("、") || "未选账号";
      const files = [project.artifacts?.video && "成片", project.artifacts?.voice && "配音", project.artifacts?.cover && "封面"].filter(Boolean);
      const receipts = (STATE.trashPublications || []).filter(p => p.project_id === project.id).length;
      return `<article class="trash-card" data-trash-project="${esc(project.id)}">
        <div class="trash-card-main"><span class="trash-kind">${icon("video")}已保留本地文件</span><h2>${esc(projectTitle(project))}</h2><p class="trash-topic">${esc(project.topic || "")}</p>
        <div class="trash-meta"><span>${icon("clock")}${esc(fmtDate(project.updated_at))}</span><span>${esc(accounts)}</span><span>${files.length ? esc(files.join(" / ")) : "尚无成片"}</span></div>
        ${receipts ? `<p class="trash-warning">${icon("alert-triangle")}保留 ${receipts} 条发布回执；若曾提交到平台，平台上的作品不会随本地删除而消失。</p>` : ""}</div>
        <div class="trash-actions"><button class="btn btn-secondary btn-sm" type="button" data-action="restore-project" data-id="${esc(project.id)}">${icon("refresh")}恢复项目</button><button class="btn btn-danger btn-sm" type="button" data-action="purge-project" data-id="${esc(project.id)}">${icon("trash")}彻底删除</button></div>
      </article>`;
    }).join("");
    return `<div class="trash-page"><div class="page-head"><div class="page-head-copy"><div class="page-kicker">RECOVERY / 本地回收站</div><h1 class="page-title">回收站</h1><p class="page-desc">移入这里不会丢失项目内容。只有在这里再次删除，才会永久移除本机项目文件。</p></div>${items.length ? `<div class="page-actions"><a class="btn btn-secondary btn-sm" href="#/projects">${icon("arrow-left")}返回项目</a></div>` : ""}</div>
      ${items.length ? `<div class="trash-note">${icon("shield")}<span>恢复会把项目放回原位置；彻底删除不撤销抖音上已经发布的内容。发布回执保留作审计记录，不会被伪装成已删除。</span></div><div class="trash-list">${cards}</div>` : `<section class="panel">${emptyStateHtml({ iconName: "trash", kicker: "TRASH", title: "回收站是空的", text: "在项目卡片或项目详情里选择“移入回收站”，内容会先保留在这里，之后仍可恢复。", actionsHtml: '<a class="btn btn-secondary" href="#/projects">返回项目</a>', tile: true })}</section>`}</div>`;
  }
  async function restoreProject(id) {
    await api(`/api/trash/${encodeURIComponent(id)}/restore`, { method: "POST", body: {} });
    await loadCore(); render();
    toast("项目已恢复到原来的项目列表。", "success", "已恢复");
  }
  function purgeProject(id) {
    const project = (STATE.trash || []).find(p => p.id === id);
    if (!project) return;
    confirmDialog({
      eyebrow: "永久删除", title: "彻底删除这个项目？",
      lead: `「${projectTitle(project)}」的本机文件会被永久移除：脚本、分镜、配音、成片、封面和交付包。`,
      rows: [["项目", projectTitle(project)], ["删除范围", "仅本机项目文件"], ["无法撤销", "回收站不再保留此项目"]],
      note: "已有发布回执会保留，不会删除抖音上已发布或审核中的作品。如果曾在其他位置手动复制过成片，那些副本不受影响。",
      confirmLabel: "永久删除项目", danger: true, onConfirm: async () => {
        await api(`/api/trash/${encodeURIComponent(id)}`, { method: "DELETE" });
        await loadCore(); render();
        toast("本机项目文件已彻底删除，平台发布回执仍保留。", "success", "已彻底删除");
      },
    });
  }
  function bindEditorialEditor(root, prefix = "profile") {
    root.querySelector(`#${prefix}-promo`)?.addEventListener("change", () => {
      const first = root.querySelector(`input[name="${prefix}-direction"]`);
      if (first) first.setCustomValidity("");
    });
  }
  function validateEditorialFields(root, prefix = "profile") {
    const e = readEditorialFields(root, prefix);
    if ((e.positioning || e.promo) && !e.directions.length) {
      return "请至少勾选一个允许的 AI 内容方向。";
    }
    return "";
  }

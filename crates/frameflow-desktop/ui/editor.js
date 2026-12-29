  // Injected inside the workbench IIFE. Keep the fetched revision and the
  // unsaved form local to this dialog, independent of workbench refreshes.
  async function openScriptEditor(id, proposal = null) {
    const path = `/api/projects/${encodeURIComponent(id)}`;
    const route = location.hash;
    const { project, revision, policy = {} } = await api(path);
    if (location.hash !== route || $("#modal-root")?.childElementCount) return;
    if (!project || !revision) throw new Error("未能读取项目版本，请刷新工作台后重试。");

    const original = project.script || {
      title: project.name || project.topic, description: project.topic, tags: [],
      cover: { eyebrow: "", title: project.name || project.topic, subtitle: "" },
      scenes: [], sources: [], language: "zh-CN", ai_generated: false,
    };
    const assets = assetsAvailableForProject(project);
    const images = assets.filter(asset => ["image", "video"].includes(asset.kind));
    if (proposal) {
      if (proposal.revision !== revision) throw new Error('分镜已更新，请刷新后重新查看推荐。');
      for (const item of proposal.suggestions) {
        const scene = original.scenes[item.scene];
        if (scene && !scene.visual_asset && images.some(a => a.id === item.asset_id)) scene.visual_asset = item.asset_id;
      }
    }
    const tracks = assets.filter(asset => ["audio", "music"].includes(asset.kind));
    const SE_AI_STYLES = [["auto", "自动（随题材）"], ["photo", "纪实摄影"], ["illustration", "扁平编辑插画"], ["three_d", "柔和 3D 渲染"], ["cinematic", "电影感"]];
    const projectStyle = project.style?.visual_style || "auto";
    let jobs = [];
    try {
      const data = await api(`/api/generation-jobs?project=${encodeURIComponent(id)}`);
      jobs = Array.isArray(data.jobs) ? data.jobs : [];
    } catch (_) { jobs = []; }
    const count = text => Array.from(text.trim()).length;
    const maxScenes = 24;
    const tagHint = policy.min_tags == null ? "默认 3–5 个" : `${policy.min_tags}–${policy.max_tags} 个`;

    function field(key, label, value, { rows, limit, hint, optional = false } = {}) {
      const attrs = `id="se-${key}" name="${key.replace(/^\d+-/, '')}" data-se-label="${label}"${optional ? "" : " required"}${limit ? ` data-se-limit="${limit}"` : ""}`;
      const control = rows
        ? `<textarea class="text-area" ${attrs} rows="${rows}">${esc(value)}</textarea>`
        : `<input class="text-input" ${attrs} type="text" value="${esc(value)}">`;
      return `<div class="field"><div class="field-label-row">
        <label class="field-label" for="se-${key}">${label}${optional ? '<span class="field-opt">可选</span>' : ""}</label>
        ${limit ? `<span class="se-counter">${count(value || "")} / ${limit}</span>` : ""}
        </div>${control}${hint ? `<p class="field-hint">${hint}</p>` : ""}</div>`;
    }

    function assetField(key, label, list, value, empty) {
      const missing = value && !list.some(asset => asset.id === value);
      return `<div class="field"><label class="field-label" for="se-${key}">${label}<span class="field-opt">可选</span></label>
        <div class="select-wrap"><select class="select-input" id="se-${key}" name="${key === "bgm" ? "bgm_asset_id" : "visual_asset"}">
          <option value="">${empty}${list.length ? "" : "（暂无可用素材）"}</option>
          ${missing ? `<option value="${esc(value)}" selected disabled>已不可用 · ${esc(value)}</option>` : ""}
          ${list.map(asset => `<option value="${esc(asset.id)}"${asset.id === value ? " selected" : ""}>${esc(asset.name)} · ${esc(asset.id)}</option>`).join("")}
        </select><span class="select-chevron">${icon("chevron-down")}</span></div></div>`;
    }

    // The key belongs to the original scene, not its position after reordering.
    let nextKey = original.scenes.length;
    function sceneHtml(scene = {}, key = nextKey++) {
      return `<section class="se-scene" data-se-key="${key}" aria-labelledby="se-number-${key}">
        <header class="se-row"><h4 id="se-number-${key}"></h4><div class="se-tools">
          <button type="button" data-se-action="up">上移</button>
          <button type="button" data-se-action="down">下移</button>
          <button type="button" data-se-action="remove">${icon("trash")}删除</button>
        </div></header>
        <div class="se-columns">
          <div class="se-stack">
            ${field(`${key}-headline`, "画面标题", scene.headline, { limit: 24 })}
            ${field(`${key}-subheadline`, "画面副标题", scene.subheadline, { limit: 48, optional: true })}
            <div class="field"><label class="field-label" for="se-${key}-kind">画面呈现</label><select class="select-input" id="se-${key}-kind" name="visual_kind">${Object.entries({'':'自动',hook:'开场',steps:'步骤',compare:'双项对照',diagram:'关系图',number:'数字',checklist:'清单',quote:'引文',spotlight:'关键词',demo:'完整展示图片或视频'}).map(([k,v]) => `<option value="${k}"${scene.visual_kind === k ? ' selected' : ''}>${v}</option>`).join('')}</select></div>
            ${field(`${key}-points`, '画面要点', (scene.visual_points || []).join('\n'), { rows: 3, optional: true, hint: '每行一项，最多三项，每项不超过 24 字。留空按旁白提取。' })}
            ${field(`${key}-source-refs`, '依据来源序号', (scene.source_refs || []).join(' '), { optional: true, hint: '可选：本幕事实/数字对应「参考资料」里的第几条（如 1 2）。只用于追溯，不代表已核实。' })}
            <div class="se-image">${assetField(`${key}-image`, "图片或视频", images, scene.visual_asset, "使用主题背景")}<div class="se-thumb" hidden></div></div>
            <div class="se-ai" data-se-ai>
              <div class="se-ai-head"><strong>${icon("aperture")}AI 生成这一幕画面</strong><span>调用「设置 → 模型渠道」里启用的生图 / 生视频能力，一次点击一次调用，可能计费。</span></div>
              <div class="field"><label class="field-label" for="se-${key}-ai-prompt">画面描述 <span class="field-opt">可选 · 留空则从旁白与要点推导</span></label>
                <textarea class="text-area" id="se-${key}-ai-prompt" data-se-ai-prompt rows="2" maxlength="600" placeholder="例如：雨天公交站台，一个人撑着蓝伞等车，暖色路灯">${esc(scene.image_prompt || "")}</textarea></div>
              <div class="se-ai-frames">
                <label class="field"><span class="field-label">首帧参考图 <span class="field-opt">视频可选 · 先出图再生视频，人物与场景更稳定</span></span>
                  <span class="select-wrap"><select class="select-input" data-se-ai-first-frame aria-label="首帧参考图"><option value="">不指定</option>${images.filter(asset => asset.kind === "image").map(asset => `<option value="${esc(asset.id)}">${esc(asset.name)}</option>`).join("")}</select><span class="select-chevron">${icon("chevron-down")}</span></span></label>
                <label class="field"><span class="field-label">尾帧参考图 <span class="field-opt">视频可选 · 结尾落在这张图上</span></span>
                  <span class="select-wrap"><select class="select-input" data-se-ai-last-frame aria-label="尾帧参考图"><option value="">不指定</option>${images.filter(asset => asset.kind === "image").map(asset => `<option value="${esc(asset.id)}">${esc(asset.name)}</option>`).join("")}</select><span class="select-chevron">${icon("chevron-down")}</span></span></label>
              </div>
              <div class="se-ai-row">
                <label class="se-ai-confirm"><input type="checkbox" data-se-ai-confirm> 我知道这会真实调用服务商并可能产生费用</label>
                <span class="se-ai-controls">
                  <select class="select-input" data-se-ai-kind aria-label="生成类型"><option value="image">图片</option><option value="video">视频片段</option></select>
                  <select class="select-input" data-se-ai-style aria-label="画面风格">${SE_AI_STYLES.map(([value, label]) => `<option value="${value}"${value === projectStyle ? " selected" : ""}>${label}</option>`).join("")}</select>
                  <button type="button" class="btn btn-secondary btn-sm" data-se-action="ai-generate">${icon("aperture")}生成并绑定到本镜</button>
                </span>
              </div>
              <p class="se-ai-status" data-se-ai-status role="status"></p>
            </div>
          </div>
          ${field(`${key}-narration`, "旁白", scene.narration, { rows: 8, limit: 220, hint: "配音会朗读这段文字。" })}
        </div>
      </section>`;
    }

    let nextSource = original.sources?.length || 0;
    function sourceHtml(source = {}) {
      const key = nextSource++;
      return `<div class="se-source" data-source-key="${key}">
        <div class="se-columns">
          <div class="field"><label class="field-label" for="se-source-${key}-title">来源标题</label><input class="text-input" id="se-source-${key}-title" name="source_title" data-se-label="来源标题" type="text" maxlength="160" value="${esc(source.title || "")}" placeholder="例如：机构名 · 文章标题"></div>
          <div class="field"><label class="field-label" for="se-source-${key}-url">来源链接</label><input class="text-input" id="se-source-${key}-url" name="source_url" data-se-label="来源链接" type="url" maxlength="500" value="${esc(source.url || "")}" placeholder="https://..."></div>
        </div>
        <div class="se-row"><span class="field-hint">只记录可核对链接，系统不会自动抓取；仍需人工确认资料确实支持对应口播。</span><button type="button" class="btn btn-ghost btn-sm" data-se-action="remove-source">${icon("trash")}移除此来源</button></div>
      </div>`;
    }

    openModal({
      size: "script-editor", eyebrow: "Script / Storyboard",
      title: project.script ? "编辑脚本与分镜" : "手写脚本与分镜",
      body: `<form id="script-editor-form" autocomplete="off" novalidate>
        <section class="se-jobs" id="se-jobs" aria-live="polite" hidden></section>
        <div class="se-columns">
          <section class="se-stack"><h3>${icon("document")}发布文案</h3>
            ${field("title", "作品标题", original.title, { limit: policy.max_title_chars })}
            ${field("description", "发布简介", original.description, { rows: 3, limit: 2000 })}
            ${field("tags", "话题标签", original.tags.join(" "), { hint: `用空格或逗号分隔，${tagHint}，每个不超过 24 字。`, optional: policy.min_tags === 0 })}
            ${assetField("bgm", "背景音乐", tracks, project.style?.bgm_asset_id, "不加配乐")}
          </section>
          <section class="se-stack"><h3>${icon("image")}封面文案</h3>
            <div class="se-poster">
              <div class="se-stack">
                ${field("cover-eyebrow", "眉题", original.cover.eyebrow)}
                ${field("cover-title", "封面主标题", original.cover.title, { rows: 3, limit: 40, hint: "按回车指定换行位置。" })}
                ${field("cover-subtitle", "封面副标题", original.cover.subtitle)}
              </div>
              <figure><div id="se-preview" aria-hidden="true"></div><figcaption>封面示意</figcaption></figure>
            </div>
            <p class="modal-tip">${icon("assets")}仅列出项目可用素材。视频会覆盖文字版式，保留字幕与旁白，原声静音。</p>
          </section>
        </div>
        <header class="se-row se-scenes-head"><h3>${icon("projects")}分镜 <span id="se-total" aria-live="polite"></span></h3>
          <button type="button" class="btn btn-secondary btn-sm" id="se-add" data-se-action="add">${icon("plus")}添加分镜</button>
        </header>
        <div class="se-stack" id="se-scenes">${original.scenes.length ? original.scenes.map(sceneHtml).join("") : sceneHtml()}</div>
        <button type="button" class="btn btn-secondary" data-se-action="add">${icon("plus")}在末尾添加分镜</button>
        <header class="se-row se-scenes-head"><h3>${icon("document")}参考资料 <span class="field-opt">可选</span></h3>
          <button type="button" class="btn btn-secondary btn-sm" id="se-add-source" data-se-action="add-source">${icon("plus")}添加来源</button>
        </header>
        <p class="modal-tip">记录实际查阅过的公开来源，便于人工核对并让质检显示记录数。这里只保存标题和链接，不代表系统已经联网验证；自写内容仍应自行确认事实与引用。</p>
        <div class="se-stack" id="se-sources">${(original.sources || []).map(sourceHtml).join("")}</div>
      </form>`,
      footer: `<div id="se-alert" class="form-alert" role="alert" hidden></div>
        <p class="se-notice">${project.script ? `${icon("alert-triangle")}保存修改后，原成片和审核结果将失效，需重新制作并审核。` : `${icon("info")}保存后可在项目中开始制作。`}</p>
        <button type="button" class="btn btn-secondary" data-action="close-modal">取消</button>
        <button type="submit" class="btn btn-primary" form="script-editor-form" id="se-save">${icon("check")}保存脚本</button>`,
    });

    const form = $("#script-editor-form");
    const list = $("#se-scenes", form);
    const save = $("#se-save");
    const value = key => $(`#se-${key}`, form).value.trim();
    const cover = () => ({ ...original.cover, eyebrow: value("cover-eyebrow"), title: value("cover-title"), subtitle: value("cover-subtitle") });
    function preview() {
      const script = { title: value("title"), cover: cover() };
      $("#se-preview", form).innerHTML = coverHtml({ ...project, script }, { portrait: true, note: false, useImage: false });
    }

    function thumbnail(select) {
      const holder = $(".se-thumb", select.closest(".se-image"));
      const image = images.find(asset => asset.id === select.value);
      holder.hidden = !image;
      if (!image) return holder.replaceChildren();
      if (image.kind === 'video') return holder.replaceChildren(image.license ? '视频优先展示 · 原声静音，从头截取，不足定格' : '视频需登记使用许可');
      const img = new Image();
      img.alt = image.name;
      img.loading = "lazy";
      img.onerror = () => img.replaceWith("预览失败");
      img.src = mediaUrl(`/api/assets/${encodeURIComponent(image.id)}/thumbnail`);
      holder.replaceChildren(img);
    }

    function numberScenes() {
      const rows = $$(".se-scene", list);
      $("#se-total", form).textContent = `${rows.length} / ${maxScenes} 幕`;
      for (const button of $$('[data-se-action="add"]', form)) button.disabled = rows.length >= maxScenes;
      rows.forEach((row, i) => {
        const title = `第 ${String(i + 1).padStart(2, "0")} 幕`;
        $("h4", row).textContent = title;
        for (const button of $$("button", row)) {
          const action = button.dataset.seAction;
          button.disabled = action === "up" ? i === 0 : action === "down" ? i === rows.length - 1 : rows.length === 1;
          button.setAttribute("aria-label", `${button.textContent}${title}`);
        }
      });
    }

    function payload() {
      const tags = value("tags");
      const script = {
        ...original, title: value("title"), description: value("description"), cover: cover(),
        tags: tags === original.tags.join(" ") ? original.tags : tags.split(/[\s,，、]+/).map(tag => tag.replace(/^#+/, "")).filter(Boolean),
        scenes: $$(".se-scene", list).map(row => {
          const key = row.dataset.seKey;
          return {
            ...original.scenes[key], headline: value(`${key}-headline`), subheadline: value(`${key}-subheadline`) || null,
            narration: value(`${key}-narration`), visual_asset: value(`${key}-image`) || null,
            visual_kind: value(`${key}-kind`) || null,
            visual_points: value(`${key}-points`).split(/\r?\n/).map(s => s.trim()).filter(Boolean),
            image_prompt: value(`${key}-ai-prompt`) || null,
            source_refs: value(`${key}-source-refs`).split(/[\s,，、]+/).map(Number).filter(n => Number.isInteger(n) && n > 0),
          };
        }),
        sources: $$(".se-source", form).map(row => ({
          title: $('[name="source_title"]', row).value.trim(),
          url: $('[name="source_url"]', row).value.trim(),
        })).filter(source => source.title || source.url),
      };
      return { revision, script, bgm_asset_id: value("bgm") || null };
    }

    numberScenes();
    preview();
    $$('[name="visual_asset"]', form).forEach(thumbnail);
    const initial = JSON.stringify(payload());

    // ---- Per-scene AI generation jobs (persisted server-side; resumed by polling) ----
    const JOB_ACTIVE = new Set(["prepared", "submitting", "submitted", "running", "downloading"]);
    const JOB_LABELS = { prepared: "准备中", submitting: "提交中", submitted: "已提交", running: "生成中", downloading: "下载中", succeeded: "已完成", failed: "失败", timeout: "等待超时", cancelled: "已停止关注", outcome_unknown: "结果未知" };
    let jobTimer = null;
    function upsertJob(job) {
      if (!job || !job.id) return;
      const index = jobs.findIndex(item => item.id === job.id);
      if (index >= 0) jobs[index] = job; else jobs.unshift(job);
    }
    function jobSceneLabel(job) {
      const index = (original.scenes || []).findIndex(scene => scene.id === job.scene_id);
      return index >= 0 ? `第 ${index + 1} 幕` : "分镜";
    }
    function renderJobs() {
      const host = $("#se-jobs", form);
      if (!host) return;
      const visible = jobs.filter(job => JOB_ACTIVE.has(job.status) || (job.remote_id && job.status !== "succeeded" && job.status !== "cancelled")).slice(0, 6);
      host.hidden = !visible.length;
      if (!visible.length) { host.replaceChildren(); return; }
      host.innerHTML = `<h4>${icon("clock")}生成任务</h4>${visible.map(job => {
        const resumable = Boolean(job.remote_id) && job.status !== "succeeded" && job.status !== "cancelled";
        return `<div class="se-job">
          <div class="se-job-copy"><strong>${esc(jobSceneLabel(job))} · ${job.kind === "video" ? "视频" : "图片"} · ${esc(job.model || "")}</strong>
            <span class="se-job-status is-${esc(job.status)}">${esc(JOB_LABELS[job.status] || job.status)}</span>
            ${job.error ? `<small>${esc(String(job.error).slice(0, 180))}</small>` : ""}</div>
          <div class="se-job-actions">
            ${resumable ? `<button type="button" class="btn btn-secondary btn-sm" data-se-job="resume" data-job-id="${esc(job.id)}">继续查询</button>` : ""}
            ${JOB_ACTIVE.has(job.status) ? `<button type="button" class="btn btn-ghost btn-sm" data-se-job="cancel" data-job-id="${esc(job.id)}">停止关注</button>` : ""}
          </div></div>`;
      }).join("")}`;
    }
    function adoptJobAsset(job) {
      if (!job || !job.asset_id) return false;
      const row = $$(".se-scene", list).find(item => original.scenes[item.dataset.seKey]?.id === job.scene_id);
      if (!row) return false;
      const select = $('[name="visual_asset"]', row);
      if (!select) return false;
      if (!Array.from(select.options).some(option => option.value === job.asset_id)) {
        select.add(new Option(`AI 生成素材 · ${job.asset_id}`, job.asset_id, false, false));
        images.push({ id: job.asset_id, name: `AI 生成素材 · ${job.asset_id}`, kind: job.kind === "video" ? "video" : "image", license: "AI 生成" });
      }
      select.value = job.asset_id;
      select.dispatchEvent(new Event("change", { bubbles: true }));
      const kindSelect = $(`#se-${row.dataset.seKey}-kind`, form);
      if (kindSelect) kindSelect.value = "demo";
      const key = row.dataset.seKey;
      if (original.scenes[key]) { original.scenes[key].visual_asset = job.asset_id; original.scenes[key].visual_kind = "demo"; }
      return true;
    }
    async function refreshJobs() {
      jobTimer = null;
      if (!form.isConnected) return;
      let adopted = false;
      try {
        const data = await api(`/api/generation-jobs?project=${encodeURIComponent(id)}`);
        const fresh = Array.isArray(data.jobs) ? data.jobs : [];
        for (const job of fresh) {
          const before = jobs.find(item => item.id === job.id);
          if (job.status === "succeeded" && job.asset_id && (!before || before.status !== "succeeded")) {
            if (adoptJobAsset(job)) adopted = true;
          }
        }
        jobs = fresh;
        renderJobs();
      } catch (_) { /* keep polling; a transient API error must not hide the job */ }
      if (adopted) toast("AI 画面已生成并绑定到本镜。保存脚本后重新制作即可预览。", "success", "生成完成");
      schedulePoll();
    }
    function schedulePoll() {
      if (jobTimer) clearTimeout(jobTimer);
      jobTimer = null;
      if (!form.isConnected) return;
      if (!jobs.some(job => JOB_ACTIVE.has(job.status))) return;
      jobTimer = setTimeout(refreshJobs, 1500);
    }
    async function startAiGeneration(row) {
      const status = $("[data-se-ai-status]", row);
      const confirmBox = $("[data-se-ai-confirm]", row);
      const button = $('[data-se-action="ai-generate"]', row);
      if (button.disabled) return;
      const sceneId = original.scenes[row.dataset.seKey]?.id;
      if (!sceneId) { status.textContent = "请先保存脚本，再为这一幕生成画面。"; return; }
      if (!confirmBox.checked) { status.textContent = "请先勾选确认：这会真实调用服务商并可能产生费用。"; confirmBox.focus(); return; }
      const kind = $("[data-se-ai-kind]", row).value;
      const style = $("[data-se-ai-style]", row).value;
      const description = $("[data-se-ai-prompt]", row).value.trim();
      button.disabled = true;
      status.textContent = "正在提交生成任务…";
      try {
        const data = await api(`/api/projects/${encodeURIComponent(id)}/scenes/${encodeURIComponent(sceneId)}/visual/generate`, {
          method: "POST",
          body: {
            kind, scene_description: description || null, style, confirm_cost: true,
            first_frame_asset_id: $("[data-se-ai-first-frame]", row).value || null,
            last_frame_asset_id: $("[data-se-ai-last-frame]", row).value || null,
          },
        });
        upsertJob(data.job);
        status.textContent = "任务已创建，正在生成。可以继续编辑；完成后会自动绑定到这一镜。";
        renderJobs();
        schedulePoll();
      } catch (error) {
        status.textContent = error.message || String(error);
      } finally {
        button.disabled = false;
      }
    }
    async function jobAction(action, jobId) {
      try {
        const data = await api(`/api/generation-jobs/${encodeURIComponent(jobId)}/${action}`, { method: "POST", body: {} });
        upsertJob(data.job);
        renderJobs();
        if (action === "resume") schedulePoll();
      } catch (error) {
        toast(error.message || String(error), "error", action === "resume" ? "继续查询失败" : "停止关注失败");
      }
    }
    // Close the tiny race where a job finished between loading the project and
    // loading the job list: adopt a succeeded result only into an empty slot.
    for (const job of jobs.slice()) {
      if (job.status !== "succeeded" || !job.asset_id) continue;
      const row = $$(".se-scene", list).find(item => original.scenes[item.dataset.seKey]?.id === job.scene_id);
      const key = row?.dataset.seKey;
      if (row && key != null && !original.scenes[key]?.visual_asset) adoptJobAsset(job);
    }
    renderJobs();
    schedulePoll();

    function onEdit({ target }) {
      showFormAlert("se-alert", "");
      target.removeAttribute("aria-invalid");
      if (target.dataset.seLimit) {
        const length = count(target.value);
        const counter = $(".se-counter", target.closest(".field"));
        counter.textContent = `${length} / ${target.dataset.seLimit}`;
        counter.classList.toggle("is-over", length > Number(target.dataset.seLimit));
      }
      if (target.id === "se-title" || target.id.startsWith("se-cover-")) preview();
    }
    form.addEventListener("input", onEdit);
    form.addEventListener("change", event => {
      onEdit(event);
      if (event.target.name === "visual_asset") thumbnail(event.target);
    });
    form.addEventListener("click", event => {
      const jobButton = event.target.closest("[data-se-job]");
      if (jobButton) {
        if (!jobButton.disabled) jobAction(jobButton.dataset.seJob, jobButton.dataset.jobId);
        return;
      }
      const button = event.target.closest("[data-se-action]");
      if (!button || button.disabled || save.disabled) return;
      const action = button.dataset.seAction;
      if (action === "ai-generate") { startAiGeneration(button.closest(".se-scene")); return; }
      if (action === "add-source") {
        $("#se-sources", form).insertAdjacentHTML("beforeend", sourceHtml());
        $("#se-sources .se-source:last-child [name=source_title]", form)?.focus();
        return;
      }
      if (action === "remove-source") {
        button.closest(".se-source")?.remove();
        showFormAlert("se-alert", "");
        return;
      }
      let row = button.closest(".se-scene");
      if (action === "add") {
        list.insertAdjacentHTML("beforeend", sceneHtml());
        row = list.lastElementChild;
      } else if (action === "remove") {
        const next = row.nextElementSibling || row.previousElementSibling;
        if ($$("input, textarea, select", row).some(control => control.value) && !window.confirm(`删除${$("h4", row).textContent}的画面文案和旁白？`)) return;
        row.remove();
        row = next;
      } else if (action === "up") row.previousElementSibling.before(row);
      else if (action === "down") row.nextElementSibling.after(row);
      numberScenes();
      const headline = $('[name="headline"]', row);
      headline.dispatchEvent(new Event("input", { bubbles: true }));
      headline.focus({ preventScroll: true });
      row.scrollIntoView({ block: "nearest" });
    });

    // Prevent implicit submission while editing a single-line field.
    form.addEventListener("keydown", event => {
      if (event.key === "Enter" && !event.isComposing && event.target.matches("input")) event.preventDefault();
    });
    form.addEventListener("submit", async event => {
      event.preventDefault();
      if (save.disabled) return;
      for (const control of $$("[data-se-label]", form)) {
        const length = count(control.value);
        const limit = control.dataset.seLimit ? Number(control.dataset.seLimit) : Infinity;
        if ((!length && control.required) || length > limit) {
          const row = control.closest(".se-scene");
          const label = (row ? $("h4", row).textContent + "的" : "") + control.dataset.seLabel;
          showFormAlert("se-alert", label + (length ? `不能超过 ${limit} 字。` : "不能为空。"));
          control.setAttribute("aria-invalid", "true");
          control.focus();
          return;
        }
      }
      for (const row of $$(".se-source", form)) {
        const titleInput = $('[name="source_title"]', row);
        const urlInput = $('[name="source_url"]', row);
        titleInput.removeAttribute("aria-invalid");
        urlInput.removeAttribute("aria-invalid");
        const sourceTitle = titleInput.value.trim();
        const sourceUrl = urlInput.value.trim();
        if (!sourceTitle && !sourceUrl) continue;
        if (!sourceTitle || !/^https?:\/\/\S+$/i.test(sourceUrl)) {
          const bad = !sourceTitle ? titleInput : urlInput;
          bad.setAttribute("aria-invalid", "true");
          bad.focus();
          showFormAlert("se-alert", "每条参考资料都需填写标题和完整的 http(s) 链接；不用的空行请移除。");
          return;
        }
      }
      const body = payload();
      for (const [i, scene] of body.script.scenes.entries()) {
        if (scene.visual_kind === 'demo' && !scene.visual_asset) {
          showFormAlert('se-alert', `第 ${i + 1} 幕缺图片或视频，请选择素材或切换画面呈现方式。`);
          return;
        }
        if (scene.visual_points.length > 3 || scene.visual_points.some(s => count(s) > 24)) {
          showFormAlert('se-alert', `第 ${i + 1} 幕画面要点最多三项，每项不超过 24 字。`);
          return;
        }
      }
      const tags = new Set(body.script.tags.map(tag => tag.toLowerCase()));
      if (tags.size < policy.min_tags || tags.size > policy.max_tags || body.script.tags.some(tag => count(tag) > 24)) {
        showFormAlert("se-alert", `请填写 ${tagHint}不同的话题，每个不超过 24 字。当前有 ${tags.size} 个。`);
        $("#se-tags", form).focus();
        return;
      }
      if (JSON.stringify(body) === initial) {
        showFormAlert("se-alert", "内容尚未修改，无需保存。");
        return;
      }
      showFormAlert("se-alert", "");
      const label = save.innerHTML;
      form.setAttribute("aria-busy", "true");
      form.inert = true;
      save.disabled = true;
      save.textContent = "保存中…";
      try {
        await api(`${path}/script`, { method: "PUT", body });
      } catch (error) {
        if (form.isConnected) showFormAlert("se-alert", error.message || String(error));
        else toast(error.message || String(error), "error", "脚本保存失败");
        return;
      } finally {
        form.removeAttribute("aria-busy");
        form.inert = false;
        save.disabled = false;
        save.innerHTML = label;
      }
      if (form.isConnected) closeModal(true);
      toast("请查看项目中的下一步。", "success", "脚本已保存");
      try {
        await loadCore();
      } catch (error) {
        toast(error.message || String(error), "warning", "脚本已保存，工作台刷新失败");
      }
      const current = parseRoute();
      if (current.view === "project" && current.id === id) await loadDetail(id, { keepPreflight: false });
      else render();
    });
  }

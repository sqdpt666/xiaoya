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
            <div class="se-image">${assetField(`${key}-image`, "图片或视频", images, scene.visual_asset, "使用主题背景")}<div class="se-thumb" hidden></div></div>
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
      const button = event.target.closest("[data-se-action]");
      if (!button || button.disabled || save.disabled) return;
      const action = button.dataset.seAction;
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

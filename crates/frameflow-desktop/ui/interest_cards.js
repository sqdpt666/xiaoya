  // 兴趣卡：独立于视频成片流程的互动内容体裁。官方 interest-card-cli 负责
  // 与抖音创作者中心通信；这里只调用后端的 /api/interest-cards 操作并展示回执。
  const icUI = {
    status: null,
    local: [],
    projects: [],
    total: 0,
    loading: true,
    error: "",
    login: { checked: false, loggedIn: false, uid: null, reason: "" },
    busy: "",
    result: null,
  };
  const IC_ACTIONS = {
    verify: "校验", "verify-full": "完整校验", push: "同步改动", dev: "重启预览",
    precheck: "提交前预检", submit: "提交平台审核", "review-status": "审核进度",
    "publish-config": "读取发布配置", "status-detail": "本地状态", rename: "改名",
    open: "打开项目页", pull: "拉取工程", create: "新建兴趣卡", login: "连接创作者中心",
    "check-login": "检查授权", refresh: "刷新", install: "一键安装兴趣卡 CLI",
  };
  const IC_CREATOR_URL = "https://creator.douyin.com/creator-micro/ai-application/creator?_withType=true&space=%22ai_ext_personal%22";
  function icActionName(value) {
    return ({ pull: "拉取工程", rename: "改名", push: "同步改动", verify: "校验", "dev restart": "重启预览", "status-detail": "本地状态" })[value] || value || "—";
  }

  function icTime(value) {
    if (!value) return "";
    const date = new Date(value);
    if (!Number.isFinite(date.getTime())) return String(value);
    return date.toLocaleString("zh-CN", { month: "2-digit", day: "2-digit", hour: "2-digit", minute: "2-digit" });
  }

  function icUpdateNavCount() {
    const count = $("#nav-count-interest-cards");
    if (count) count.textContent = icUI.local.length ? String(icUI.local.length) : "";
  }

  function icBusyLabel() {
    return IC_ACTIONS[icUI.busy] || icUI.busy || "处理中";
  }

  async function icRefreshLocal() {
    const data = await api("/api/interest-cards/local");
    icUI.local = data.projects || [];
    icUpdateNavCount();
  }

  function icScrollToRouteLocal() {
    if (STATE.route.view !== "interest-cards" || !STATE.route.id) return;
    const target = document.getElementById(`ic-local-${STATE.route.id}`);
    if (target) setTimeout(() => target.scrollIntoView({ behavior: "smooth", block: "center" }), 40);
  }

  async function loadInterestCardsPage() {
    icUI.loading = !icUI.status;
    icUI.error = "";
    render();
    icReadDrafts();
    try {
      const [status, local] = await Promise.all([
        api("/api/interest-cards/status"),
        api("/api/interest-cards/local"),
      ]);
      if (STATE.route.view !== "interest-cards") return;
      icUI.status = status;
      icUI.local = local.projects || [];
      icUpdateNavCount();
      icUI.loading = false;
      render();
      if (status.cli_available) {
        await icCheckLogin({ silent: true });
      } else {
        icUI.login = { checked: true, loggedIn: false, uid: null, reason: "CLI 不可用" };
        render();
      }
      icScrollToRouteLocal();
    } catch (error) {
      icUI.loading = false;
      icUI.error = error.message || String(error);
      render();
    }
  }

  async function icCheckLogin({ silent = false } = {}) {
    try {
      const who = await api("/api/interest-cards/whoami");
      icUI.login = {
        checked: true,
        loggedIn: !!who.logged_in,
        uid: who.uid || null,
        reason: who.logged_in ? "" : (who.reason?.message || who.reason?.code || ""),
      };
      if (who.logged_in) {
        const list = await api("/api/interest-cards");
        icUI.projects = list.projects || [];
        icUI.total = list.total || 0;
        icUI.local = list.local || icUI.local;
      } else {
        icUI.projects = [];
      }
      icUpdateNavCount();
      render();
      return !!who.logged_in;
    } catch (error) {
      icUI.login = { checked: true, loggedIn: false, uid: null, reason: error.message || String(error) };
      if (!silent) toast(error.message || String(error), "error", "读取兴趣卡授权状态失败");
      render();
      return false;
    }
  }

  async function icRun(action, projectId = "", extra = {}) {
    if (icUI.busy) return null;
    icUI.busy = action;
    icUI.error = "";
    render();
    try {
      const result = await api("/api/interest-cards/actions", {
        method: "POST",
        body: { action, ...(projectId ? { project_id: projectId } : {}), ...extra },
      }).then((value) => value.result);
      icUI.result = { action, projectId, at: new Date().toISOString(), result };
      await icRefreshLocal();
      return result;
    } catch (error) {
      icUI.error = error.message || String(error);
      toast(icUI.error, "error", `${IC_ACTIONS[action] || "兴趣卡操作"}未完成`);
      return null;
    } finally {
      icUI.busy = "";
      render();
    }
  }

  function icResultPanel() {
    const current = icUI.result;
    if (!current) return "";
    const { action, projectId, at, result } = current;
    const label = IC_ACTIONS[action] || action;
    const ok = result?.ok === false ? "平台未通过" : (result?.ok === true ? "已完成" : "已返回");
    const tone = result?.ok === false ? "error" : "ready";
    let summary = "";
    if (action === "verify") summary = result?.ok ? "静态校验通过。" : "校验未通过，请展开回执查看具体项。";
    else if (action === "precheck") summary = result?.ok ? "提交前预检已返回；请展开回执核对 canSubmit 与 checks。" : "预检未通过，请展开回执查看原因。";
    else if (action === "pull") summary = result?.project ? `已拉取到 ${result.project.dir}，本地版本 ${result.revision || "未计算"}。` : "已拉取工程。";
    else if (action === "dev") summary = result?.ok ? "沙箱开发服务已重启并读取了状态。" : "重启未成功，请展开回执查看。";
    else if (action === "review-status") summary = "已读取平台审核进度，最终以创作者中心为准。";
    else if (action === "publish-config") summary = "已读取名称、简介、封面与可提交状态。";
    else if (action === "status-detail") summary = "已读取本地未同步文件与冲突信息。";
    else if (action === "submit") summary = result?.ok ? String(result.note || "已提交平台审核，是否通过以创作者中心为准。") : (result?.error?.message || "平台未接受本次提交，请展开回执查看。");
    return `<section class="panel ic-result" aria-live="polite">
      <div class="ic-result-head"><div><span class="overline">LAST RECEIPT / 最近回执</span><h2>${esc(label)} <span class="status-badge status-${tone}">${esc(ok)}</span></h2>
        <p>${esc(projectId ? `${projectId} · ` : "")}${esc(icTime(at))}${summary ? ` · ${esc(summary)}` : ""}</p></div>
        <button class="btn btn-ghost btn-sm" type="button" data-ic-action="dismiss-result">收起</button></div>
      <details class="ic-raw"><summary>查看原始回执</summary><pre>${esc(JSON.stringify(result, null, 2))}</pre></details>
    </section>`;
  }

  function icStatusPanel() {
    const status = icUI.status;
    if (!status) {
      return `<section class="panel ic-status"><div class="ic-status-body"><span class="overline">OFFICIAL CLI / 兴趣卡创作通道</span><h2>${icUI.loading ? "正在检查兴趣卡 CLI…" : "未读到平台通道状态，本地创作仍可使用"}</h2></div></section>`;
    }
    const available = !!status.cli_available;
    const login = icUI.login;
    const installer = status.installer || {};
    const installing = icUI.busy === "install";
    const installBlock = !available ? `<div class="ic-install">
          ${installer.can_install
            ? `<button class="btn btn-primary ic-install-btn" type="button" data-ic-action="install"${icUI.busy ? " disabled" : ""}>${installing ? `<span class="spinner"></span>正在安装兴趣卡 CLI…` : `${icon("download")}一键安装兴趣卡 CLI`}</button>`
            : ""}
          <p>${esc(installer.detail || "")}</p>
          ${installing ? `<p class="ic-install-progress">正在通过 npm 从官方源下载并安装，需要联网，通常几十秒到几分钟。请保持窗口打开；安装完成后会自动检查版本并进入授权。</p>` : ""}
          <details class="ic-install-more"><summary>手动安装 / 自定义路径</summary><code>npm install -g @open-dy/interest-card-cli@beta</code><p>需要 Node.js 22+。也可以在小芽里点击「一键安装」：它会从官方 npm 源安装到当前工作区的 <code>tools/interest-card-cli</code>，不需要管理员权限。高级用法：在 <code>config.toml</code> 的 <code>[publishers.interest_card]</code> 指定 <code>program</code> 与 <code>prefix_args</code>。</p></details>
        </div>` : "";
    return `<section class="panel ic-status">
      <div class="ic-status-body">
        <span class="overline">OFFICIAL CLI / 兴趣卡创作通道</span>
        <h2>${available ? `兴趣卡 CLI ${esc(status.cli_version || "")}` : "未检测到兴趣卡 CLI"}</h2>
        <p>${esc(status.detail || "")}</p>
        ${installBlock}
        <p class="ic-note">兴趣卡由抖音创作者中心审核并分发；小芽通过官方 CLI 拉取工程、同步本地改动并提交送审，不读取或保存登录凭据。在本地工程里修改卡片与落地页代码，可用本地 Agent 阅读官方随包技能后完成。</p>
      </div>
      <div class="ic-status-side">
        <span class="status-badge status-${available ? "ready" : "error"}">${available ? "CLI 可用" : "CLI 不可用"}</span>
        <span class="status-badge status-${login.loggedIn ? "ready" : (login.checked ? "warning" : "unknown")}">${login.loggedIn ? "已连接创作者中心" : (login.checked ? "未连接创作者中心" : "授权状态未知")}</span>
        ${available && !login.loggedIn ? `<button class="btn btn-primary btn-sm" type="button" data-ic-action="login">${icon("douyin")}连接抖音创作者中心</button>` : ""}
        ${available && login.loggedIn ? `<button class="btn btn-secondary btn-sm" type="button" data-ic-action="check-login">${icon("refresh")}重新检查授权</button>` : ""}
      </div>
    </section>`;
  }

  function icProjectsSection() {
    if (!icUI.login.loggedIn) {
      return `<section class="ic-section"><div class="ic-section-head"><div><h2>创作者中心的兴趣卡</h2><p>连接抖音创作者中心后，这里显示你的兴趣卡项目（按最近更新排序）。</p></div></div>
        <div class="ic-empty"><strong>还没有连接创作者中心</strong><p>点击上方「连接抖音创作者中心」，在已登录的浏览器里确认授权，即可读取和管理你的兴趣卡。</p></div></section>`;
    }
    const localIds = new Set(icUI.local.map((item) => item.project_id));
    const cards = icUI.projects.map((project) => {
      const pulled = localIds.has(project.id);
      return `<article class="ic-card">
        <div class="ic-card-head"><div class="ic-card-title"><span class="overline">CREATOR PROJECT</span><h3>${esc(project.name || project.id)}</h3></div>${pulled ? '<span class="ic-pill">已拉取到本地</span>' : ""}</div>
        ${project.description ? `<p class="ic-card-desc">${esc(project.description)}</p>` : ""}
        <p class="ic-card-meta"><code>${esc(project.id)}</code>${project.updated_at_text ? `<span>更新于 ${esc(project.updated_at_text)}</span>` : ""}</p>
        <div class="ic-actions">
          ${pulled
            ? `<button class="btn btn-secondary btn-sm" type="button" data-ic-action="focus-local" data-ic-project="${esc(project.id)}">查看本地工程</button>`
            : `<button class="btn btn-primary btn-sm" type="button" data-ic-action="pull" data-ic-project="${esc(project.id)}"${icUI.busy ? " disabled" : ""}>${icon("folder")}拉取到本地</button>`}
          ${project.url ? `<a class="btn btn-ghost btn-sm" href="${esc(project.url)}" target="_blank" rel="noopener noreferrer">${icon("external")}创作者中心</a>` : ""}
        </div>
      </article>`;
    }).join("");
    return `<section class="ic-section">
      <div class="ic-section-head"><div><h2>创作者中心的兴趣卡</h2><p>共 ${esc(String(icUI.total || icUI.projects.length))} 张${icUI.total > icUI.projects.length ? "（仅显示当前页）" : ""}。拉取到本工作区后即可同步代码、校验与提交送审。</p></div>
        <button class="btn btn-ghost btn-sm" type="button" data-ic-action="refresh-list"${icUI.busy ? " disabled" : ""}>${icon("refresh")}刷新列表</button></div>
      ${cards ? `<div class="ic-grid">${cards}</div>` : `<div class="ic-empty"><strong>还没有兴趣卡</strong><p>可以直接在这里新建一张空白兴趣卡，再拉取到本地创作；也可以到创作者中心先建一张。</p><div class="ic-actions"><button class="btn btn-primary btn-sm" type="button" data-ic-action="create">${icon("plus")}新建兴趣卡</button><a class="btn btn-secondary btn-sm" href="${IC_CREATOR_URL}" target="_blank" rel="noopener noreferrer">${icon("external")}打开创作者中心 AI 工坊</a></div></div>`}
    </section>`;
  }

  function icLocalSection() {
    const cards = icUI.local.map((item) => {
      const disabled = icUI.busy ? " disabled" : "";
      return `<article class="ic-card ic-local-card" id="ic-local-${esc(item.project_id)}">
        <div class="ic-card-head"><div class="ic-card-title"><span class="overline">LOCAL PROJECT / 本地工程</span><h3>${esc(item.name || item.project_id)}</h3></div><span class="status-badge status-${item.preview_ready === false ? "warning" : "ready"}">${item.preview_ready === false ? "预览未就绪" : "已拉取"}</span></div>
        <p class="ic-card-meta"><code>${esc(item.project_id)}</code><span>${esc(item.dir)}</span></p>
        <p class="ic-card-note">最近动作：${esc(icActionName(item.last_action))}${item.last_action_at ? ` · ${esc(icTime(item.last_action_at))}` : ""}${item.preview_ready === true ? " · 预览服务就绪" : ""}</p>
        <div class="ic-actions">
          <button class="btn btn-primary btn-sm" type="button" data-ic-action="push" data-ic-project="${esc(item.project_id)}"${disabled}>${icon("refresh")}同步改动到平台</button>
          <button class="btn btn-secondary btn-sm" type="button" data-ic-action="verify" data-ic-project="${esc(item.project_id)}"${disabled}>校验</button>
          <button class="btn btn-secondary btn-sm" type="button" data-ic-action="verify-full" data-ic-project="${esc(item.project_id)}"${disabled}>完整校验</button>
          <button class="btn btn-secondary btn-sm" type="button" data-ic-action="precheck" data-ic-project="${esc(item.project_id)}"${disabled}>提交前预检</button>
          <button class="btn btn-primary btn-sm" type="button" data-ic-action="submit" data-ic-project="${esc(item.project_id)}"${disabled}>提交平台审核…</button>
        </div>
        <div class="ic-actions ic-actions--minor">
          <button class="btn btn-ghost btn-sm" type="button" data-ic-action="dev" data-ic-project="${esc(item.project_id)}"${disabled}>重启预览</button>
          <button class="btn btn-ghost btn-sm" type="button" data-ic-action="review-status" data-ic-project="${esc(item.project_id)}"${disabled}>审核进度</button>
          <button class="btn btn-ghost btn-sm" type="button" data-ic-action="publish-config" data-ic-project="${esc(item.project_id)}"${disabled}>发布配置</button>
          <button class="btn btn-ghost btn-sm" type="button" data-ic-action="status-detail" data-ic-project="${esc(item.project_id)}"${disabled}>本地状态</button>
          <button class="btn btn-ghost btn-sm" type="button" data-ic-action="rename" data-ic-project="${esc(item.project_id)}" data-ic-name="${esc(item.name || "")}"${disabled}>改名称</button>
          <button class="btn btn-ghost btn-sm" type="button" data-ic-action="open" data-ic-project="${esc(item.project_id)}"${disabled}>打开项目页</button>
        </div>
        ${item.last_result ? `<details class="ic-raw"><summary>最近回执</summary><pre>${esc(JSON.stringify(item.last_result, null, 2))}</pre></details>` : ""}
      </article>`;
    }).join("");
    return `<section class="ic-section">
      <div class="ic-section-head"><div><h2>本工作区的本地工程</h2><p>本地目录位于 <code>interest-cards/&lt;项目 ID&gt;</code>。修改代码或素材后，先同步，再校验与送审。</p></div></div>
      ${cards ? `<div class="ic-grid">${cards}</div>` : `<div class="ic-empty"><strong>还没有拉取兴趣卡</strong><p>从上面的创作者中心列表选一张，或新建一张空白兴趣卡后拉取到本地。</p></div>`}
    </section>`;
  }

  // Local authoring has no dependency on the platform login, registry or CLI.
  const icKinds = { quiz: "单题测验", checklist: "行动清单", choice: "分支选择" };
  const icExamples = {
    quiz: ["咖啡冲得太苦，想先减轻萃取，该试哪一招？", "把粉磨得更细 | 更细的粉通常会增加萃取。\n*适当缩短浸泡时间 | 固定其他条件，缩短接触时间再比较味道。\n再多泡一分钟 | 时间更长，苦涩感可能更明显。"],
    checklist: ["周末徒步 · 出发前", "查天气 | 遇到恶劣天气就调整计划。\n下载离线地图 | 切换到飞行模式检查路线。\n带足水和食物 | 按路线长度和补给点安排。"],
    choice: ["半小时的空闲，你想怎么过？", "放空一下 | 收起手机，去附近树荫下慢走一圈。\n动手创作 | 找三件同色物品，拍一张静物照。\n联系朋友 | 给很久没见的人发一段语音，说说今天的趣事。"],
  };
  const icWork = { kind: "quiz", topic: "", material: "", drafts: [], listNote: "", busy: "", error: "", path: "",
    card: null, html: "", source: "", dirty: false, suggestions: null, previewError: "", previewSeq: 0, listSeq: 0 };
  const icCreator = (body) => api("/api/interest-cards/creator", { method: "POST", body });

  function icDraftMenu() {
    return `<select class="text-input" id="ic-draft" aria-label="打开本地草稿" ${!icWork.drafts.length ? "disabled" : ""}>
      <option value="">本地草稿 · ${icWork.drafts.length} 个版本</option>
      ${icWork.drafts.map((d) => `<option value="${esc(d.id)}">${esc(d.title)} · ${esc(icKinds[d.kind])} · ${esc(icTime(d.saved_at))}</option>`).join("")}
    </select>${icWork.listNote ? `<small>${esc(icWork.listNote)}</small>` : ""}`;
  }

  async function icReadDrafts() {
    const seq = ++icWork.listSeq;
    try {
      const result = await icCreator({ action: "list" });
      if (seq !== icWork.listSeq) return;
      icWork.drafts = result.drafts;
      icWork.listNote = result.skipped ? `已跳过 ${result.skipped} 个无效草稿` : "";
    } catch (e) {
      if (seq !== icWork.listSeq) return;
      icWork.listNote = e.message || String(e);
    }
    const menu = $("#ic-draft-menu");
    if (menu) menu.innerHTML = icDraftMenu();
  }

  function icSuggestions() {
    const notes = icWork.suggestions;
    if (!notes) return "";
    if (!notes.length) return "<small>本地文案检查暂无建议，仍请核对事实和每项反馈。</small>";
    const fields = { title: "标题", intro: "引导语", label: "名称", detail: "反馈" };
    return `<strong>文案建议 · ${notes.length} 条</strong> <small>点击定位，不影响保存和导出</small>
      <div class="ic-tips">${notes.map(({ field, index, message }, n) => {
        const item = index == null ? "" : icWork.card.kind === "quiz" ? `${String.fromCharCode(65 + index)} ` : `第 ${index + 1} 项`;
        return `<button type="button" data-card-action="locate" data-index="${n}"><b>${esc(item + fields[field])}</b> ${esc(message)}</button>`;
      }).join("")}</div>`;
  }

  function icEditor(c) {
    const quiz = c.kind === "quiz";
    return `<div class="ic-edit">
      <div class="ic-section-head"><h2>编辑卡片</h2><small>${esc(icKinds[c.kind])} · ${esc(icWork.source)}<span id="ic-dirty">${icWork.dirty ? " · 未保存" : ""}</span></small></div>
      <div id="ic-suggestions" aria-live="polite">${icSuggestions()}</div>
      <label>标题<input class="text-input" data-card-text="title" maxlength="60" value="${esc(c.title)}"></label>
      <label>引导语<textarea class="text-input" data-card-text="intro" maxlength="240" rows="2">${esc(c.intro)}</textarea></label>
      ${c.items.map((item, i) => `<div class="ic-edit-item">
        <div class="ic-actions"><strong>${quiz ? String.fromCharCode(65 + i) : `第 ${i + 1} 项`}</strong>
          ${quiz ? `<label><input type="radio" name="ic-answer" data-answer="${i}" ${i === c.answer ? "checked" : ""}> 正确答案</label>` : ""}
          <button type="button" class="btn btn-ghost btn-sm" data-card-action="remove" data-index="${i}" ${c.items.length === 2 ? "disabled" : ""}>移除</button></div>
        <input class="text-input" data-card-text="label" data-index="${i}" maxlength="80" aria-label="第 ${i + 1} 项名称" placeholder="选项名称" value="${esc(item.label)}">
        <textarea class="text-input" data-card-text="detail" data-index="${i}" rows="2" maxlength="200" aria-label="第 ${i + 1} 项反馈" placeholder="${quiz ? "答案解析" : "点选后的反馈"}">${esc(item.detail)}</textarea>
      </div>`).join("")}
      <button class="btn btn-secondary btn-sm" type="button" data-card-action="add" ${c.items.length >= 8 ? "disabled" : ""}>${icon("plus")}增加一项 · ${c.items.length}/8</button>
    </div>`;
  }

  function icPlayer() {
    if (icWork.previewError) return `<div class="ic-empty" role="alert">${esc(icWork.previewError)}</div>`;
    if (icWork.html) return `<iframe title="本地互动预览" sandbox="allow-scripts" srcdoc="${esc(icWork.html)}"></iframe>`;
    if (icWork.card) return `<div class="ic-empty">正在更新预览…</div>`;
    return `<div class="ic-demo"><span class="overline">${esc(icKinds[icWork.kind])} · 示例</span><h3>${esc(icExamples[icWork.kind][0])}</h3>
      ${icExamples[icWork.kind][1].split("\n").map((line, i) => `<div><b>${i + 1}</b>${esc(line.split("|")[0].replace(/^\*/, ""))}</div>`).join("")}
      <button type="button" class="btn btn-secondary" data-card-action="example">用这个示例开始</button></div>`;
  }

  function icStudio() {
    const w = icWork;
    return `<fieldset ${w.busy ? "disabled" : ""}>
      <div class="ic-studio-head"><div><span class="overline">LOCAL STUDIO / 本地创作</span><h2>从一个想法开始</h2></div><div id="ic-draft-menu">${icDraftMenu()}</div></div>
      <div class="ic-layout"><div class="ic-form">
        <div class="ic-types">${Object.entries(icKinds).map(([kind, name]) => `<button type="button" data-card-action="type" data-kind="${kind}" aria-pressed="${w.kind === kind}">${name}</button>`).join("")}</div>
        <label>主题或问题<input class="text-input" id="ic-topic" maxlength="60" placeholder="例如：手机摄影、周末徒步" value="${esc(w.topic)}"></label>
        <label>材料（可选）<textarea class="text-input" id="ic-material" rows="4" maxlength="6000" placeholder="${esc(icExamples[w.kind][1])}">${esc(w.material)}</textarea></label>
        <small>留空使用主题模板。离线材料每行一项「名称 | 反馈」，共 2–8 行。${w.kind === "quiz" ? "把问题写在主题栏，正确行开头加 *。" : ""} 长文可用 AI 整理。</small>
        <div class="ic-actions"><button class="btn btn-primary" type="button" data-card-action="offline">离线生成</button>
          <button class="btn btn-secondary" type="button" data-card-action="ai">AI 生成</button>
          ${w.card ? `<button class="btn btn-ghost btn-sm" type="button" data-card-action="example">试用示例</button>` : ""}</div>
        <small>仅点击 AI 生成时，主题和材料会发送给已配置的模型。生成后请核对事实与答案。</small>
        ${w.card ? icEditor(w.card) : ""}
      </div><aside class="ic-preview">
        <div class="ic-section-head"><h2>${w.card ? "互动预览" : "灵感样卡"}</h2>${w.card ? "<small>直接点选体验</small>" : ""}</div>
        <div id="ic-player">${icPlayer()}</div>
        ${w.card ? `<div class="ic-actions"><button class="btn btn-primary" type="button" data-card-action="save">保存新版本</button><button class="btn btn-secondary" type="button" data-card-action="export">${icon("download")}导出 HTML</button></div>` : ""}
        <small>草稿只保存卡片内容，不保存原材料。导出的网页可离线互动，不会写入或提交抖音工程。</small>
        ${w.busy ? `<strong role="status"><span class="spinner"></span> ${esc(w.busy)}…</strong>` : ""}
        ${w.error ? `<div class="form-alert" role="alert">${esc(w.error)}</div>` : ""}
        ${w.path ? `<div id="ic-export-path">已导出，可复制路径在浏览器中打开：<input class="text-input" readonly value="${esc(w.path)}" aria-label="已导出文件路径"><button class="btn btn-ghost btn-sm" type="button" data-card-action="copy">复制路径</button></div>` : ""}
      </aside></div></fieldset>`;
  }

  function icPaintStudio() {
    const root = $("#ic-studio");
    if (root) root.innerHTML = icStudio();
  }

  let icPreviewTimer;
  function icUpdatePreview(delay = 0) {
    const seq = ++icWork.previewSeq;
    clearTimeout(icPreviewTimer);
    icWork.html = icWork.previewError = "";
    icWork.suggestions = null;
    icPreviewTimer = setTimeout(async () => {
      try {
        const response = await icCreator({ action: "preview", card: icWork.card });
        if (seq !== icWork.previewSeq) return;
        icWork.html = response.html;
        icWork.suggestions = response.suggestions;
      } catch (e) {
        if (seq !== icWork.previewSeq) return;
        icWork.previewError = e.message || String(e);
      }
      const player = $("#ic-player");
      if (player) player.innerHTML = icPlayer();
      const tips = $("#ic-suggestions");
      if (tips) tips.innerHTML = icSuggestions();
    }, delay);
  }

  function icEdited() {
    icWork.dirty = true;
    icWork.path = icWork.error = "";
    $("#ic-dirty").textContent = " · 未保存";
    $("#ic-export-path")?.remove();
    $("#ic-studio .form-alert")?.remove();
    icUpdatePreview(260);
  }

  document.addEventListener("input", (event) => {
    const el = event.target;
    if (!el.closest?.("#ic-studio")) return;
    if (el.id === "ic-topic") icWork.topic = el.value;
    if (el.id === "ic-material") icWork.material = el.value;
    const { cardText, index, answer } = el.dataset;
    if (answer != null) icWork.card.answer = Number(answer);
    else if (cardText) (index == null ? icWork.card : icWork.card.items[index])[cardText] = el.value;
    else return;
    icEdited();
  });

  async function icDo(action, id) {
    const w = icWork;
    if (w.busy) return;
    w.busy = ({ load: "打开草稿", save: "保存中", export: "导出中", ai: "正在调用模型" })[action] || "生成中";
    w.error = "";
    icPaintStudio();
    try {
      if (action === "save" || action === "export") {
        const result = await icCreator({ action, card: w.card });
        if (action === "save") {
          w.dirty = false;
          await icReadDrafts();
          toast("已保存到本地草稿。", "success");
        } else {
          w.path = result.path;
          toast("已导出独立互动网页。", "success");
        }
        return;
      }
      const [topic, material] = action === "example" ? icExamples[w.kind] : [w.topic, w.material];
      const result = await icCreator(action === "load" ? { action, id } : { action: "generate", kind: w.kind, topic, material, use_ai: action === "ai" });
      w.card = result.card;
      w.kind = w.card.kind;
      w.source = action === "load" ? "本地草稿" : (result.source === "ai" ? "AI 生成" : "离线生成");
      w.dirty = action !== "load";
      w.topic = w.dirty ? topic : w.card.title;
      w.material = w.dirty ? material : w.card.items.map((it, i) => `${i === w.card.answer ? "*" : ""}${it.label} | ${it.detail}`).join("\n");
      w.path = "";
      icUpdatePreview();
    } catch (e) {
      w.error = e.message || String(e);
      toast(w.error, "error", "本地创作未完成");
    } finally {
      w.busy = "";
      icPaintStudio();
    }
  }

  function icReplace(action, id) {
    if (!icWork.dirty) return icDo(action, id);
    confirmDialog({ eyebrow: "LOCAL STUDIO / 本地创作", title: "替换未保存的卡片？", lead: "操作成功后将覆盖当前编辑区。已保存的版本不受影响。",
      rows: [["当前卡片", icWork.card.title]], confirmLabel: "替换当前卡片", danger: true, onConfirm: () => icDo(action, id) });
  }

  document.addEventListener("change", (event) => {
    if (event.target.id !== "ic-draft" || !event.target.value) return;
    const id = event.target.value;
    event.target.value = "";
    icReplace("load", id);
  });

  document.addEventListener("click", async (event) => {
    const btn = event.target.closest?.("#ic-studio [data-card-action]");
    if (!btn || btn.disabled || icWork.busy) return;
    const { cardAction: action, kind, index } = btn.dataset;
    const c = icWork.card;
    if (action === "locate") {
      const note = icWork.suggestions?.[index];
      if (!note) return;
      const target = Array.from(document.querySelectorAll("#ic-studio [data-card-text]")).find((el) =>
        el.dataset.cardText === note.field && (note.index == null || Number(el.dataset.index) === note.index));
      target?.focus();
      target?.scrollIntoView({ block: "center" });
    } else if (action === "type") {
      icWork.kind = kind;
      icWork.error = "";
      icPaintStudio();
    } else if (action === "add" || action === "remove") {
      if (action === "add") c.items.push({ label: "", detail: "" });
      else {
        c.items.splice(Number(index), 1);
        if (c.answer === Number(index)) delete c.answer;
        else if (c.answer > Number(index)) c.answer--;
      }
      icEdited();
      icPaintStudio();
    } else if (action === "copy") {
      try { await navigator.clipboard.writeText(icWork.path); toast("路径已复制。", "success"); }
      catch { $("#ic-export-path input")?.select(); toast("请按 Ctrl+C 复制所选路径。", "info"); }
    } else if (["offline", "ai", "example"].includes(action)) icReplace(action);
    else await icDo(action);
  });

  function renderInterestCards() {
    const busy = icUI.busy ? `<div class="inline-alert inline-alert--info ic-busy"><div class="inline-alert-copy"><strong><span class="spinner"></span>正在${esc(icBusyLabel())}…</strong><p>${icUI.busy === "install" ? "正在从官方 npm 源下载并安装，需要联网；请保持窗口打开。" : "官方 CLI 正在与平台通信，可能需要几十秒；请保持窗口打开。"}</p></div></div>` : "";
    const alert = icUI.error ? `<div class="form-alert" role="alert">${icon("alert-circle")}<span>${esc(icUI.error)}</span></div>` : "";
    const canCreate = icUI.login.loggedIn;
    return `<div class="page-head ic-page-head">
        <div class="page-head-copy"><h1 class="page-title">兴趣卡</h1>
          <p class="page-desc">先在本地做一张能玩的卡，再决定是否接入抖音工程。创作和导出不需要登录。</p></div>
        <div class="page-actions">
          <button class="btn btn-secondary btn-sm" type="button" data-ic-action="refresh"${icUI.busy ? " disabled" : ""}>${icon("refresh")}刷新</button>
          <button class="btn btn-secondary btn-sm" type="button" data-ic-action="create"${!canCreate || icUI.busy ? " disabled" : ""} title="${canCreate ? "" : "连接抖音创作者中心后才能新建"}">${icon("plus")}新建平台空工程</button>
        </div>
      </div>
      <section class="panel ic-studio" id="ic-studio">${icStudio()}</section>
      ${busy}${alert}${icStatusPanel()}${icResultPanel()}
      ${icProjectsSection()}
      ${icLocalSection()}
      <p class="ic-footnote">${icon("shield")}<span>边界：提交送审是平台审核动作，小芽不会替你确认授权、回复平台盘问或伪造审核结果。登录与授权由官方 CLI 完成。缺少官方 CLI 时，点击页面上方的「一键安装兴趣卡 CLI」即可安装。</span></p>`;
  }

  function icShowLoginModal(data) {
    const message = data?.user_message || "";
    const match = message.match(/https:\/\/creator\.douyin\.com\/[^\s]+/);
    const href = data?.verify_url || data?.url || (match ? match[0] : "");
    const qr = data?.qr_image_data_url || "";
    const body = `<div class="ic-auth">
      ${qr ? `<img class="ic-qr" src="${esc(qr)}" alt="抖音兴趣卡 CLI 登录二维码">` : ""}
      ${href ? `<a class="btn btn-primary ic-auth-link" href="${esc(href)}" target="_blank" rel="noopener noreferrer">${icon("external")}打开抖音授权页面</a>` : ""}
      ${data?.expires_at_text ? `<p class="ic-expires">链接在 <strong>${esc(data.expires_at_text)}</strong> 前有效（北京时间）。</p>` : ""}
      ${message ? `<pre class="ic-message">${esc(message)}</pre>` : `<p>${qr ? "请用抖音 App 扫码并确认授权，然后回来检查状态。" : "请在已登录抖音创作者中心的浏览器里完成授权，然后回来检查状态。"}</p>`}
      <div class="ic-auth-actions"><button class="btn btn-secondary btn-sm" type="button" id="ic-auth-check">${icon("refresh")}我已完成授权，检查状态</button></div>
      <div class="form-alert modal-alert" id="ic-auth-alert" hidden></div>
    </div>`;
    openModal({
      eyebrow: "AUTHORIZE / 兴趣卡授权",
      title: "连接抖音创作者中心",
      desc: "授权由官方兴趣卡 CLI 完成；小芽不读取、不保存你的登录凭据。",
      size: "md",
      body,
      footer: `<button class="btn btn-secondary" type="button" data-action="close-modal">稍后再试</button>`,
    });
    $("#ic-auth-check")?.addEventListener("click", async (event) => {
      const button = event.currentTarget;
      button.disabled = true;
      button.innerHTML = `<span class="spinner"></span>正在检查…`;
      try {
        const ok = await icCheckLogin({ silent: true });
        if (ok) {
          closeModal();
          icUI.error = "";
          toast("已连接抖音创作者中心。", "success");
          render();
        } else {
          button.disabled = false;
          button.innerHTML = `${icon("refresh")}我已完成授权，检查状态`;
          const alert = $("#ic-auth-alert");
          if (alert) {
            alert.hidden = false;
            alert.innerHTML = `${icon("alert-circle")}<span>还没有检测到授权。请先在浏览器里确认授权；如果刚完成授权，请等待几秒再试。</span>`;
          }
        }
      } catch (error) {
        button.disabled = false;
        button.innerHTML = `${icon("refresh")}我已完成授权，检查状态`;
        const alert = $("#ic-auth-alert");
        if (alert) { alert.hidden = false; alert.innerHTML = `${icon("alert-circle")}<span>${esc(error.message || String(error))}</span>`; }
      }
    });
  }

  async function icPromptLogin() {
    if (icUI.busy) return;
    icUI.busy = "login";
    icUI.error = "";
    render();
    try {
      const data = await api("/api/interest-cards/login", { method: "POST" });
      icUI.busy = "";
      render();
      icShowLoginModal(data);
    } catch (error) {
      icUI.busy = "";
      icUI.error = error.message || String(error);
      render();
      toast(icUI.error, "error", "无法发起兴趣卡授权");
    }
  }

  function icModalError(message, id = "ic-modal-alert") {
    const alert = $(`#${id}`);
    if (!alert) return;
    alert.hidden = false;
    alert.innerHTML = `${icon("alert-circle")}<span>${esc(message)}</span>`;
  }

  function icOpenCreateModal() {
    openModal({
      eyebrow: "NEW CARD / 新建兴趣卡",
      title: "新建一张空白兴趣卡",
      desc: "会在抖音创作者中心创建一个新的空白项目（每张卡独立，不复用旧项目）。名称可之后修改。",
      size: "sm",
      body: `<form id="ic-create-form" class="form-stack" novalidate>
        <div class="field"><label class="field-label" for="ic-create-name">名称 <span class="field-opt">可选，最多 20 字</span></label><input class="text-input" id="ic-create-name" name="name" type="text" maxlength="20" autocomplete="off" placeholder="例如：每日灵感签"></div>
        <div class="form-alert modal-alert" id="ic-modal-alert" hidden></div>
      </form>`,
      footer: `<button class="btn btn-secondary" type="button" data-action="close-modal">取消</button><button class="btn btn-primary" type="button" id="ic-create-submit">创建空白兴趣卡</button>`,
    });
    const submit = $("#ic-create-submit");
    const run = async () => {
      if (!submit || submit.disabled) return;
      const name = $("#ic-create-name")?.value.trim() || "";
      submit.disabled = true;
      submit.innerHTML = `<span class="spinner"></span>正在创建…`;
      try {
        const response = await api("/api/interest-cards/actions", { method: "POST", body: { action: "create", confirmed: true, ...(name ? { name } : {}) } });
        const result = response.result || {};
        closeModal();
        if (result.ok) {
          icUI.result = { action: "create", projectId: result.project_id || "", at: new Date().toISOString(), result };
          toast(result.status === "seeded" ? "空白兴趣卡已创建。请刷新列表并拉取到本地。" : `平台已返回状态：${result.status || "已提交"}。`, "success", "已新建兴趣卡");
          await icCheckLogin({ silent: true });
        } else {
          icUI.result = { action: "create", projectId: result.project_id || "", at: new Date().toISOString(), result };
          render();
          toast(result.error?.message || "平台没有创建成功，请查看回执。", "warning", "新建兴趣卡未完成");
        }
      } catch (error) {
        submit.disabled = false;
        submit.innerHTML = "创建空白兴趣卡";
        icModalError(error.message || String(error));
      }
    };
    submit?.addEventListener("click", run);
    $("#ic-create-name")?.addEventListener("keydown", (event) => {
      if (event.key === "Enter" && !event.isComposing) { event.preventDefault(); run(); }
    });
  }

  function icOpenRenameModal(projectId, currentName) {
    openModal({
      eyebrow: "RENAME / 修改名称",
      title: "修改兴趣卡名称",
      desc: "只修改创作者中心列表里的名称（最多 20 字）。卡片内部顶部标题来自工程代码，需要在本地修改 feed/feed-card.json。",
      size: "sm",
      body: `<form id="ic-rename-form" class="form-stack" novalidate>
        <div class="field"><label class="field-label" for="ic-rename-name">名称</label><input class="text-input" id="ic-rename-name" type="text" maxlength="20" autocomplete="off" value="${esc(currentName || "")}"></div>
        <div class="form-alert modal-alert" id="ic-modal-alert" hidden></div>
      </form>`,
      footer: `<button class="btn btn-secondary" type="button" data-action="close-modal">取消</button><button class="btn btn-primary" type="button" id="ic-rename-submit">保存名称</button>`,
    });
    const submit = $("#ic-rename-submit");
    submit?.addEventListener("click", async () => {
      const name = $("#ic-rename-name")?.value.trim() || "";
      if (!name) { icModalError("名称不能为空。"); return; }
      submit.disabled = true; submit.innerHTML = `<span class="spinner"></span>正在保存…`;
      try {
        const response = await api("/api/interest-cards/actions", { method: "POST", body: { action: "rename", project_id: projectId, name } });
        closeModal();
        icUI.result = { action: "rename", projectId, at: new Date().toISOString(), result: response.result };
        await icRefreshLocal();
        await icCheckLogin({ silent: true });
        toast(`名称已改为「${name}」。`, "success");
        render();
      } catch (error) {
        submit.disabled = false; submit.innerHTML = "保存名称";
        icModalError(error.message || String(error));
      }
    });
  }

  function icOpenPushModal(projectId, name) {
    openModal({
      eyebrow: "PUSH / 同步改动",
      title: "把本地改动同步到平台沙箱",
      desc: "只同步本地工程到抖音沙箱，不会提交审核或公开发布。",
      size: "sm",
      body: `<form id="ic-push-form" class="form-stack" novalidate>
        <div class="field"><label class="field-label" for="ic-push-message">改动摘要 <span class="field-opt">可选，16 字以内</span></label><input class="text-input" id="ic-push-message" type="text" maxlength="16" autocomplete="off" placeholder="例如：调整首屏文案"></div>
        <p class="ic-message-note">项目：${esc(name || "")}（${esc(projectId)}）</p>
        <div class="form-alert modal-alert" id="ic-modal-alert" hidden></div>
      </form>`,
      footer: `<button class="btn btn-secondary" type="button" data-action="close-modal">取消</button><button class="btn btn-primary" type="button" id="ic-push-submit">${icon("refresh")}同步到平台</button>`,
    });
    const submit = $("#ic-push-submit");
    submit?.addEventListener("click", async () => {
      const message = $("#ic-push-message")?.value.trim() || "";
      submit.disabled = true; submit.innerHTML = `<span class="spinner"></span>正在同步…`;
      try {
        const response = await api("/api/interest-cards/actions", { method: "POST", body: { action: "push", project_id: projectId, ...(message ? { message } : {}) } });
        const result = response.result || {};
        closeModal();
        icUI.result = { action: "push", projectId, at: new Date().toISOString(), result };
        await icRefreshLocal();
        if (result.ok) toast("本地改动已同步到平台沙箱。接下来可以校验或预览。", "success", "已同步");
        else toast(result.error?.message || "平台没有接受本次同步，请查看回执。", "warning", "同步未完成");
        render();
      } catch (error) {
        submit.disabled = false; submit.innerHTML = `${icon("refresh")}同步到平台`;
        icModalError(error.message || String(error));
      }
    });
  }

  async function icStartSubmit(projectId) {
    if (icUI.busy) return;
    const local = icUI.local.find((item) => item.project_id === projectId);
    const pre = await icRun("precheck", projectId);
    if (!pre) return;
    if (!pre.ok) {
      toast("预检未通过，请查看最近回执里的检查项。", "warning", "暂不能提交");
      return;
    }
    const revision = pre.revision || "";
    if (!revision) { toast("没有读到本地版本哈希，请先校验项目。", "error"); return; }
    const data = pre.data || {};
    const checks = Array.isArray(data.checks) ? data.checks : [];
    const failed = checks.filter((check) => check && check.ok === false).map((check) => check.key || check.message || "未通过项").join(", ");
    const canSubmit = data.canSubmit !== false;
    confirmDialog({
      eyebrow: "SUBMIT / 提交送审",
      title: "把这张兴趣卡提交给抖音审核？",
      lead: "提交送审是对外动作，会进入平台审核流程。",
      rows: [
        ["兴趣卡", local?.name || projectId],
        ["项目 ID", projectId],
        ["本地版本", revision],
        ["平台预检", canSubmit ? (failed ? `预检有提醒：${failed}` : "已返回可提交") : `未通过：${failed || "请查看预检回执"}`],
      ],
      note: "提交后是否通过、何时上线以抖音创作者中心为准。确认后小芽只调用一次官方提交；不会自动重复提交。",
      confirmLabel: "确认提交送审",
      danger: true,
      onConfirm: async () => {
        const response = await api("/api/interest-cards/actions", { method: "POST", body: { action: "submit", project_id: projectId, confirmed: true, confirmed_revision: revision } });
        const result = response.result || {};
        icUI.result = { action: "submit", projectId, at: new Date().toISOString(), result };
        await icRefreshLocal();
        render();
        if (!result.ok) throw new Error(result.error?.message || "平台未接受本次提交，请查看回执。");
        toast(result.note || "已提交平台审核，是否通过以创作者中心为准。", "success", "已提交送审");
      },
    });
  }

  document.addEventListener("click", async (event) => {
    const trigger = event.target.closest?.("[data-ic-action]");
    if (!trigger || trigger.disabled || icUI.busy) return;
    if (!trigger.closest("#view-root")) return;
    const action = trigger.dataset.icAction;
    const projectId = trigger.dataset.icProject || "";
    if (action === "dismiss-result") { event.preventDefault(); icUI.result = null; render(); return; }
    event.preventDefault();
    try {
      if (action === "refresh") { icUI.error = ""; await loadInterestCardsPage(); return; }
      if (action === "install") {
        icUI.busy = "install";
        icUI.error = "";
        icUI.result = null;
        render();
        try {
          const outcome = await api("/api/interest-cards/install", { method: "POST" });
          icUI.busy = "";
          icUI.status = outcome.status || null;
          await loadInterestCardsPage();
          const version = outcome.version || outcome.status?.cli_version || "";
          toast(outcome.installed_now ? `兴趣卡 CLI 已安装${version ? `（${version}）` : ""}，可以在「最近回执」上方查看状态。` : `已检测到兴趣卡 CLI${version ? ` ${version}` : ""}，无需重复安装。`, "success", "兴趣卡 CLI 就绪");
          if (icUI.status?.cli_available && !icUI.login.loggedIn) toast("接下来点击「连接抖音创作者中心」，由官方 CLI 完成授权。", "info", "还差一步授权");
        } catch (error) {
          const message = error.message || String(error);
          icUI.busy = "";
          await loadInterestCardsPage().catch(() => {});
          icUI.error = message;
          render();
          toast(message, "error", "兴趣卡 CLI 安装未完成");
        }
        return;
      }
      if (action === "refresh-list") { await icCheckLogin(); return; }
      if (action === "check-login") {
        icUI.busy = "check-login"; render();
        const ok = await icCheckLogin();
        icUI.busy = "";
        render();
        toast(ok ? "创作者中心授权有效。" : "还没有检测到有效授权，请重新连接。", ok ? "success" : "warning");
        return;
      }
      if (action === "login") { await icPromptLogin(); return; }
      if (action === "create") { icOpenCreateModal(); return; }
      if (action === "pull") {
        const result = await icRun("pull", projectId);
        if (result) { toast(`已拉取兴趣卡工程「${result.project?.name || projectId}」到本地。`, "success"); await icCheckLogin({ silent: true }); }
        return;
      }
      if (action === "focus-local") {
        const card = document.getElementById(`ic-local-${projectId}`);
        card?.scrollIntoView({ behavior: "smooth", block: "center" });
        return;
      }
      if (action === "rename") { icOpenRenameModal(projectId, trigger.dataset.icName || ""); return; }
      if (action === "push") { icOpenPushModal(projectId, icUI.local.find((item) => item.project_id === projectId)?.name || ""); return; }
      if (action === "submit") { await icStartSubmit(projectId); return; }
      if (action === "verify") {
        const result = await icRun("verify", projectId, { full: false });
        if (result) toast(result.ok ? "校验通过。可以继续预检或预览。" : "校验未通过，请查看最近回执。", result.ok ? "success" : "warning", "兴趣卡校验");
        return;
      }
      if (action === "verify-full") {
        const result = await icRun("verify", projectId, { full: true });
        if (result) toast(result.ok ? "完整校验通过。" : "完整校验未通过，请查看最近回执。", result.ok ? "success" : "warning", "兴趣卡完整校验");
        return;
      }
      if (action === "dev") {
        const result = await icRun("dev", projectId);
        if (result) toast(result.ok ? "沙箱开发服务已重启。" : "重启未成功，请查看最近回执。", result.ok ? "success" : "warning", "兴趣卡预览");
        return;
      }
      if (action === "open") {
        const result = await icRun("open", projectId);
        if (result?.url) {
          try { await window.__TAURI__.core.invoke("open_external", { url: result.url }); }
          catch (error) { toast(error.message || String(error), "error"); }
        }
        return;
      }
      if (["precheck", "review-status", "publish-config", "status-detail"].includes(action)) {
        await icRun(action, projectId);
        return;
      }
    } catch (error) {
      icUI.busy = "";
      icUI.error = error.message || String(error);
      render();
      toast(icUI.error, "error");
    }
  });

  document.addEventListener("submit", (event) => {
    const formId = event.target?.id;
    if (!["ic-create-form", "ic-rename-form", "ic-push-form"].includes(formId)) return;
    event.preventDefault();
    const submitButton = formId === "ic-create-form" ? $("#ic-create-submit")
      : formId === "ic-rename-form" ? $("#ic-rename-submit") : $("#ic-push-submit");
    submitButton?.click();
  });

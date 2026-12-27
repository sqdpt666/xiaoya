  // Own data comes from the installed official CLI. External TikHub queries
  // stay behind their own tab and are unavailable until the user's Key exists.
  const ownDataUI = { data: null, busy: "", error: "", tab: "works", kind: "works" };

  function ownTime(raw) {
    const date = new Date(raw);
    return Number.isFinite(date.getTime()) ? date.toLocaleDateString("zh-CN", { year: "numeric", month: "2-digit", day: "2-digit" }) : "时间未返回";
  }

  function ownStat(label, value) {
    return value == null ? `<span class="own-stat own-stat--missing">${esc(label)} <span>未返回</span></span>` : `<span class="own-stat"><span>${esc(label)}</span> <strong>${esc(Number(value).toLocaleString("zh-CN"))}</strong></span>`;
  }

  function ownEmpty(title, message, retry = true) {
    return `<div class="own-empty">${icon("douyin")}<strong>${esc(title)}</strong><p>${esc(message)}</p>${retry ? '<button type="button" class="btn btn-secondary btn-sm" data-action="own-refresh" data-kind="works">读取我的作品</button>' : ""}</div>`;
  }

  function ownWorkCard(work) {
    const cover = `<span class="own-cover-fallback">${icon(work.is_video ? "projects" : "assets")}</span>${work.cover_url ? `<img src="${esc(work.cover_url)}" alt="" loading="lazy" referrerpolicy="no-referrer" onerror="this.remove()">` : ""}`;
    return `<article class="own-work">
      <div class="own-work__cover">${cover}</div>
      <div class="own-work__content">
        <span class="own-work__type">${icon(work.is_video ? "play" : "assets")}${work.is_video ? "视频" : "图文"}</span>
        <h3>${esc(work.title)}</h3>
        <time>${esc(work.published_at ? ownTime(work.published_at) : "发布时间未返回")}</time>
        ${work.description ? `<p class="own-work__description">${esc(work.description)}</p><details><summary>展开原文</summary><p>${esc(work.description)}</p></details>` : ""}
      </div>
      <div class="own-work__stats" aria-label="作品互动数据">${ownStat("点赞", work.likes)}${ownStat("评论", work.comments)}${ownStat("分享", work.shares)}${ownStat("收藏", work.favorites)}${ownStat("播放", work.views)}</div>
    </article>`;
  }

  function ownWorkPanel(d) {
    const snapshot = d.works;
    const author = snapshot?.author;
    const works = snapshot?.items || [];
    const fetched = snapshot?.fetched_at;
    return `<div class="own-data-split">
      <section class="own-summary panel" aria-label="我的数据概览">
        <span class="overline">WORKS SNAPSHOT / 自有作品</span>
        <div class="own-summary__stat"><b>${works.length}</b><span>条作品${snapshot?.has_more ? " · 返回页仍有更多" : ""}</span></div>
        <span class="own-source">${icon("shield")}抖音官方数据 · 只读</span>
        <dl><div><dt>最近读取</dt><dd>${fetched ? esc(ownTime(fetched)) : "尚未读取"}</dd></div><div><dt>数据范围</dt><dd>最多 ${works.length || 20} 条近期作品</dd></div><div><dt>互动口径</dt><dd>点赞 / 评论 / 分享 / 收藏</dd></div><div><dt>账号粉丝净增</dt><dd>官方未返回</dd></div></dl>
        <p>用量参考：播放和净增不在此接口中，不用 0 代替缺失值；可继续在 AI 委托中手动记录。</p>
      </section>
      <aside class="own-profile">${author ? profileAvatar({...author, local_avatar: STATE.summary?.accounts?.find(a => author.open_id && a.external_id === author.open_id)?.metadata?.local_avatar}, author.nickname) : ''}<strong>${esc(author?.nickname || "我的抖音账号")}</strong><code>${profileNumber(author)}</code>${author?.signature ? `<p>${esc(author.signature)}</p>` : ''}</aside>
    </div>`;
  }

  function ownWorksHtml(d) {
    const snapshot = d.works;
    const works = snapshot?.items || [];
    const kinds = {
      works: { title: snapshot ? "近期作品" : "读取自己的作品", copy: snapshot ? `共 ${works.length} 条，按发布时间排序；打开「原文」可看完整文案。` : "从官方 CLI 读取自己已发布作品的标题、文案、封面与互动数据，不需要 TikHub。" },
      favorites: { title: snapshot ? "我的收藏" : "读取我的收藏", copy: snapshot ? `共 ${works.length} 条收藏；这里只读展示，不改动你的抖音收藏。` : "使用官方 CLI 读取你本人收藏的作品；如授权范围不足，会明确提示，不影响作品读取。" },
    };
    const copy = kinds[ownDataUI.kind] || kinds.works;
    let content = works.length ? (ownDataUI.kind === "favorites"
      ? `<div class="own-favorites-list">${works.map(w => `<article class="own-favorite"><div class="own-favorite__cover">${icon("assets")}${w.cover_url ? `<img src="${esc(w.cover_url)}" alt="" loading="lazy" referrerpolicy="no-referrer" onerror="this.remove()">` : ""}</div><div><h3>${esc(w.title)}</h3><p>${esc(w.description || "")}</p><p>${esc(w.published_at ? ownTime(w.published_at) : "时间未返回")} · 作者：${esc(snapshot.author?.nickname || snapshot.author?.short_id || "未返回")}</p></div></article>`).join("")}</div>`
      : `<div class="own-works-grid">${works.map(ownWorkCard).join("")}</div>`)
      : ownEmpty(snapshot ? "这次读取没有返回作品" : copy.title, snapshot ? "官方 CLI 返回了空列表。这不代表账号一定没有作品，请检查对应权限范围后重试。" : copy.copy, ownDataUI.kind === "works");
    if (snapshot && works.length && (snapshot.has_more || snapshot.filter_reason && Object.keys(snapshot.filter_reason).length)) {
      content += `<p class="own-cache-note">${snapshot.has_more ? "官方接口还有更早的作品。本页保留近期返回结果，不自动翻页。" : ""}${snapshot.filter_reason && Object.keys(snapshot.filter_reason).length ? "部分作品被官方接口过滤，原始筛选信息未作为作品内容展示。" : ""}</p>`;
    }
    return `<section class="own-works-panel">
      <div class="own-works-head"><div><h2>${esc(copy.title)}</h2><p>${esc(copy.copy)}</p></div>${snapshot ? `<button type="button" class="btn btn-ghost btn-sm" data-action="own-refresh" data-kind="${ownDataUI.kind}"${ownDataUI.busy ? " disabled" : ""}>${icon("refresh")}重新读取</button>` : ""}</div>
      <div class="own-works-content" style="margin-top:14px">${content}</div>
    </section>`;
  }

  function ownFavoritesAside(d) {
    const s = d.favorites;
    return `<section class="panel" style="padding:20px 22px;display:grid;gap:11px">
      <span class="overline">SAVED / 我的收藏</span>
      <div class="own-works-head"><h2>自己的收藏夹</h2><span class="status-badge status-${s ? "ready" : "unknown"}">${s ? `${s.items.length} 条` : "尚未读取"}</span></div>
      <p style="margin:0;color:var(--muted);font-size:12px;line-height:1.8">${s ? `上次读取 ${esc(ownTime(s.fetched_at))}。` : "收藏也走官方 CLI，只读取你自己的数据。"}只读展示，不修改收藏，不使用 TikHub。</p>
      <div class="own-data-actions"><button type="button" class="btn btn-secondary btn-sm" data-action="own-refresh" data-kind="favorites"${ownDataUI.busy ? " disabled" : ""}>${ownDataUI.busy === "favorites" ? "读取中…" : `${icon("refresh")}读取我的收藏`}</button></div>
      ${s?.items?.length ? `<div class="own-favorites-list">${s.items.slice(0, 3).map(w => `<div class="own-favorite"><div class="own-favorite__cover">${icon("assets")}${w.cover_url ? `<img src="${esc(w.cover_url)}" alt="" loading="lazy" referrerpolicy="no-referrer" onerror="this.remove()">` : ""}</div><div><h3>${esc(w.title)}</h3><p>${esc(w.published_at ? ownTime(w.published_at) : "时间未返回")}</p></div></div>`).join("")}</div>` : s ? `<p class="own-cache-note">收藏列表为空，或授权范围不包含收藏。</p>` : ""}
    </section>`;
  }

  function renderDouyinData() {
    const d = ownDataUI.data ?? { status: {}, works: null, favorites: null };
    const t = STATE.summary?.tikhub || { enabled: false, configured: false, api_key_env: "TIKHUB_API_KEY", cache_entries: 0, recent_cache: [], cache_ttl_secs: 0, docs_url: "https://docs.tikhub.io/186826219e0" };
    const tikhubEnabled = t.enabled === true;
    const tikhubReady = tikhubEnabled && t.configured;
    const external = ownDataUI.tab === "external";
    const missing = d?.status?.missing_metrics || [];
    const head = `<div class="page-head"><div class="page-head-copy"><h1 class="page-title">${external ? '热门与对标' : '我的作品'}</h1><p class="page-desc">${external ? '查询公开作品、评论与热榜，使用你自己的 TikHub 额度。' : '从抖音读取自己的作品和互动，不需要 TikHub Key。'}</p></div><div class="page-actions"><button type="button" class="btn btn-secondary btn-sm" data-action="own-tab" ${external ? '' : 'data-tab="external"'}>${external ? '返回我的作品' : '热门与对标 · 可选'}${icon('arrow-right')}</button></div></div>`;
    const alert = ownDataUI.error ? `<div class="form-alert" role="alert">${icon("alert-circle")}<span>${esc(ownDataUI.error)}</span></div>` : "";
    let body = "";
    if (!external && !ownDataUI.data && !alert) {
      body = '<section class="panel own-empty" role="status">正在读取本地快照…</section>';
    } else if (!external) {
      const stale = d?.status?.available ? "" : `<p class="own-cache-note">${esc(d?.status?.cli_detail || "正在检查本机官方 CLI…")}</p>`;
      body = `${alert}
        <section class="panel" style="padding:20px 22px;display:grid;gap:13px">
          <div class="own-works-head"><div><h2>${esc(d.works?.author?.nickname || '当前抖音账号')}</h2><p>${d.works ? '以下为上次保存的数据。切换账号后请重新读取。' : '登录后即可查看作品和互动。'}</p></div><div class="own-data-actions"><button type="button" class="btn btn-primary btn-sm" data-action="own-refresh" data-kind="works"${ownDataUI.busy ? " disabled" : ""}>${ownDataUI.busy === "works" ? "正在读取…" : `${icon("refresh")}${d.works ? '更新作品' : '读取我的作品'}`}</button><a class="btn btn-secondary btn-sm" href="#/accounts">管理账号</a></div></div>
          ${stale}
          <details><summary>数据说明与清理</summary><p class="own-guard">没有返回的数字会标为“未返回”。清理只影响本机保存的作品和收藏数据，不会删除抖音里的内容。</p><button type="button" class="btn btn-ghost btn-sm" data-action="own-clear"${d?.works || d?.favorites ? '' : ' disabled'}>清除本机数据</button></details>
          ${d?.works_fetched_at ? `<p class="own-cache-note">上次读取：${esc(ownTime(d.works_fetched_at))}。${missing.length ? `官方接口暂未返回：${esc(missing.join("、"))}。` : ""}${d?.status?.favorite_count == null ? "收藏需单独读取。" : ""}</p>` : ""}
        </section>
        ${d.works ? ownWorkPanel(d) + ownWorksHtml(d) : ''}
        ${ownFavoritesAside(d)}
        <p class="own-footnote">${icon("shield")}自有数据只在本机展示。清除快照不会解除抖音授权，也不会删除已发布的作品或历史发布记录。</p>`;
    } else {
      body = `<div class="tikhub-page">${alert}
        <div class="tikhub-status-line"><div class="tikhub-status-group">${!tikhubEnabled ? `<span class="status-badge status-warning">${icon("alert-circle")}TikHub 数据源已关闭</span><span class="tikhub-config-detail">到「设置 → 渠道与数据源」开启；不开启时可用免费的 RSS 或离线选题</span>` : t.configured ? `<span class="status-badge status-ready">${icon("check-circle")}你的 TikHub Key 已配置</span><span class="tikhub-config-detail">来自 <code>${esc(t.api_key_env)}</code> · 不显示、不保存</span>` : `<span class="status-badge status-warning">${icon("key")}尚未配置 Key</span><span class="tikhub-config-detail">设置你自己的 <code>${esc(t.api_key_env)}</code> 后重启才可使用</span>`}${helpButton("tikhub-token")}</div><div class="tikhub-status-group tikhub-status-group--right"><span class="tikhub-config-detail">${icon("hash")}外部缓存 <strong>${t.cache_entries || 0}</strong> 条</span>${helpButton("tikhub-billing")}</div></div>
        ${tikhubReady ? `<section class="panel" style="padding:24px"><p class="own-guard"><strong>TikHub 只查询你指定的外部公开数据。</strong>自己的作品、收藏和互动请回到「我的数据」，官方 CLI 不需要 Token。付费查询结果会单独缓存。</p></section>${renderTikhub()}` : `<section class="panel" style="padding:24px"><p class="own-guard"><strong>${tikhubEnabled ? "还需要你自己的 TikHub Token。" : "TikHub 只是可选的付费数据源，当前已关闭。"}</strong>自己的作品、收藏和互动已经在本页「我的数据」通过官方 CLI 独立读取；选题可免费使用内置离线选题池或 RSS。只有额外查询公开热榜、主页、评论时才需要开启 TikHub。${t.cache_entries ? " 之前保存的外部缓存仍可在开启并配置 Key 后查看。" : ""}</p><div class="own-data-actions" style="margin-top:14px"><a class="btn btn-primary btn-sm" href="#/settings" data-action="diagnostic-settings" data-section="integrations">${icon("link")}打开渠道设置</a>${helpButton("tikhub-token")}<a class="btn btn-ghost btn-sm" href="https://docs.tikhub.io/186826219e0" target="_blank" rel="noopener noreferrer">${icon("external")}了解 TikHub</a></div></section>`}
      </div>`;
    }
    return `<div class="own-data-page">${head}${body}</div>`;
  }

  async function loadOwnData(silent = false) {
    try {
      ownDataUI.data = await api("/api/douyin/own");
      if (!silent) ownDataUI.error = "";
    } catch (error) { ownDataUI.error = error.message || String(error); }
    if (STATE.route.view === "douyin-data") render();
  }

  async function refreshOwnData(kind) {
    if (ownDataUI.busy) return;
    ownDataUI.busy = kind;
    ownDataUI.error = "";
    const focus = document.activeElement?.dataset?.action;
    render();
    try {
      ownDataUI.data = await api("/api/douyin/own/refresh", { method: "POST", body: { kind, count: 20 } });
      ownDataUI.busy = "";
      toast(kind === 'favorites' ? '收藏已更新' : '作品已更新', 'success');
    } catch (error) {
      ownDataUI.busy = "";
      ownDataUI.error = error.message || String(error);
      toast(ownDataUI.error, "error", "读取自有数据失败");
    }
    if (STATE.route.view === "douyin-data") {
      render();
      if (focus) $(`[data-action="${focus}"][data-kind="${kind}"]`)?.focus({ preventScroll: true });
    }
  }

  document.addEventListener("click", async event => {
    const el = event.target.closest("[data-action=own-tab], [data-action=own-refresh], [data-action=own-clear]");
    if (!el || !el.closest(".own-data-page")) return;
    event.preventDefault();
    try {
      if (el.dataset.action === "own-tab") {
        ownDataUI.tab = el.dataset.tab === "external" ? "external" : "works";
        ownDataUI.kind = "works";
        ownDataUI.error = "";
        render();
      } else if (el.dataset.action === "own-refresh") await refreshOwnData(el.dataset.kind === "favorites" ? "favorites" : "works");
      else if (el.dataset.action === "own-clear" && !el.disabled) {
        confirmDialog({ eyebrow: "CLEAR SNAPSHOTS", title: "清除本机数据快照？", lead: "只删除 小芽 缓存的自有作品与收藏快照。", rows: [["账号授权", "保持不变"], ["作品与发布", "不会改动"], ["TikHub 缓存", "不受影响"]], note: "清除后需要重新从官方 CLI 读取才能查看。", confirmLabel: "清除快照", danger: true, onConfirm: async () => {
          await api("/api/douyin/own", { method: "DELETE" });
          ownDataUI.data = await api("/api/douyin/own"); ownDataUI.error = ""; render(); toast("自有数据快照已清除，账号授权和历史记录未变。", "success");
        }});
      }
    } catch (error) { ownDataUI.error = error.message || String(error); render(); toast(ownDataUI.error, "error"); }
  });

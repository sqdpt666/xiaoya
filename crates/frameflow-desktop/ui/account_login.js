  // Explicit official Douyin scan login. No implicit login on page load and no
  // token inspection in the browser. Polling stops when the dialog is closed.
  const douyinLoginUI = { serial: 0, timer: null, phase: "idle", qr: null, poll: null, force: false, result: null, error: "", linking: false };

  function profileNumber(meta) {
    if (meta?.unique_id) return `抖音号 ${esc(meta.unique_id)}`;
    return meta?.short_id ? `抖音短号 ${esc(meta.short_id)}` : "";
  }

  function profileAvatar(meta, name) {
    const src = meta?.local_avatar || meta?.avatar_url || "";
    const image = /^(https:\/\/|data:image\/jpeg;base64,)/.test(src) ? `<img src="${esc(src)}" alt="" referrerpolicy="no-referrer" onerror="this.remove()">` : "";
    return `<span class="ff-profile-avatar" title="${meta?.local_avatar ? '本地头像' : image ? '官方头像' : '未获取头像，显示昵称首字'}">${esc(Array.from(name || '抖')[0])}${image}</span>`;
  }

  function editProfile(id) {
    const account = STATE.summary.accounts.find(a => a.id === id);
    if (!account) return;
    const m = account.metadata || {};
    let avatar = m.local_avatar || "";
    openModal({ title: "编辑本地资料", desc: `${account.display_name} · 只保存在当前工作区，不修改抖音主页。定位决定之后能生成哪些 AI 选题。`,
      body: `<div class="form-stack"><div id="profile-preview">${profileAvatar(m, account.display_name)}</div>
        <div class="field"><label class="field-label" for="profile-file">本地头像</label><input type="file" id="profile-file" accept="image/png,image/jpeg,image/webp"><p class="field-hint">${m.avatar_url ? '本地头像优先显示' : '官方未返回头像，可选择本地图片'}，居中裁剪为正方形。</p></div>
        <button type="button" class="btn btn-ghost btn-sm" id="profile-clear">清除本地头像</button>
        <div class="field"><label class="field-label" for="profile-category">分类</label><input class="text-input" id="profile-category" maxlength="32" placeholder="例如 知识分享" value="${esc(m.category || '')}"></div>
        <div class="field"><label class="field-label" for="profile-tags">标签 · 用逗号分隔</label><input class="text-input" id="profile-tags" placeholder="例如 主账号，口播" value="${esc((m.tags || []).join('，'))}"></div>
        ${editorialFields(m.editorial || {}, "profile")}
        <p class="field-hint">${icon("info")} 修改定位、方向或片尾后，原先待确认或进行中的委托会停止，需要用新定位重新评估；已生成的成片和新规则之前的脚本不会自动重写。</p></div>`,
      footer: `<button type="button" class="btn btn-primary" id="profile-save">保存本地资料</button>` });
    const file = $('#profile-file'), preview = $('#profile-preview'), save = $('#profile-save'), clear = $('#profile-clear');
    const update = value => { avatar = value; preview.innerHTML = profileAvatar({...m, local_avatar: value}, account.display_name); };
    clear.onclick = () => { file.value = ''; update(''); };
    file.onchange = async () => {
      const img = file.files[0];
      if (!img) return;
      save.disabled = clear.disabled = file.disabled = true;
      try {
        if (img.size > 10485760 || !['image/png','image/jpeg','image/webp'].includes(img.type)) throw Error();
        const bmp = await createImageBitmap(img), side = Math.min(bmp.width, bmp.height);
        const canvas = document.createElement('canvas');
        canvas.width = canvas.height = 160;
        const ctx = canvas.getContext('2d');
        ctx.fillStyle = '#fff'; ctx.fillRect(0, 0, 160, 160);
        ctx.drawImage(bmp, (bmp.width-side)/2, (bmp.height-side)/2, side, side, 0, 0, 160, 160);
        bmp.close(); update(canvas.toDataURL('image/jpeg', .85));
      } catch { file.value = ''; toast('请选择 10 MB 以内的 PNG、JPEG 或 WebP 图片。', 'error'); }
      finally { save.disabled = clear.disabled = file.disabled = false; }
    };
    save.onclick = async () => {
      save.disabled = true;
      try {
        const editorialError = validateEditorialFields(document, 'profile');
        if (editorialError) { toast(editorialError, 'error'); save.disabled = false; return; }
        await api(`/api/accounts/${encodeURIComponent(id)}/profile`, {method:'POST', body:{category:$('#profile-category').value, tags:$('#profile-tags').value.split(/[,，、]/), local_avatar:avatar, editorial:readEditorialFields(document, 'profile')}});
        await loadCore();
        if (save.isConnected) closeModal();
        if (STATE.route.view === 'accounts') render();
        toast('本地资料已保存', 'success');
      } catch (e) { toast(e.message, 'error'); save.disabled = false; }
    };
  }

  function loginStop() {
    douyinLoginUI.serial++;
    clearTimeout(douyinLoginUI.timer);
    douyinLoginUI.timer = null;
  }

  function loginReset(phase = "idle", force = false) {
    loginStop();
    douyinLoginUI.phase = phase;
    douyinLoginUI.force = force;
    Object.assign(douyinLoginUI, { qr: null, poll: null, result: null, error: "", linking: false });
  }

  function loginBody() {
    const ui = douyinLoginUI;
    let title = "用抖音 App 扫码登录";
    let desc = "授权后自动识别账号、读取昵称与自己的作品，不需要手填 ID。";
    let content = "";
    if (ui.result) {
      const account = ui.result.account;
      title = ui.result.warning ? "登录成功，账号已自动登记" : "账号已登录并自动登记";
      desc = "现在可以在项目里选择这个账号了。";
      if (ui.adopted) { title = "已同步当前抖音账号"; desc = "要登录其他抖音号，请点「切换账号」。"; }
      content = `<div class="account-scan-account">${profileAvatar(account.metadata, account.display_name)}<div><strong>${esc(account.display_name)}</strong><small>${profileNumber(account.metadata) ? profileNumber(account.metadata) + ' · ' : ''}${ui.result.works_loaded ? `已读取 ${Number(ui.result.works_count || 0)} 条自己的作品` : "自有作品需重试读取"}</small></div></div>
        ${ui.result.warning ? `<p class="account-scan-note">${esc(ui.result.warning)}</p>` : ""}`;
      const unlinked = ui.result.unlinked_accounts || [];
      if (unlinked.length) {
        const options = unlinked.map(a => `<option value="${esc(a.id)}"${ui.selectedId === a.id ? ' selected' : ''}>${esc(a.display_name)} · ${esc(a.id)}</option>`).join("");
        content += `<details class="account-scan-more"${ui.selectedId ? ' open' : ''}><summary>之前手动添加过这个抖音号？</summary><p>选择旧记录，关联后会保留原项目和发布记录。不确定是不是同一个号，直接点「完成」即可。</p><div class="account-scan-link"><span class="select-wrap"><select class="select-input" id="login-link-account" aria-label="要关联的已有账号"${ui.linking ? ' disabled' : ''}><option value="">选择旧记录</option>${options}</select></span><button class="btn btn-secondary btn-sm" type="button" data-action="login-link"${ui.linking || !ui.selectedId ? ' disabled' : ''}>${ui.linking ? '<span class="spinner"></span>正在关联…' : '确认是同一个号并关联'}</button></div></details>`;
      }
    } else if (ui.qr && ["waiting", "pending", "scanned"].includes(ui.phase)) {
      title = ui.phase === "scanned" ? "已扫码，请在手机上确认" : "用抖音 App 扫码登录";
      desc = ui.phase === 'scanned' ? '请核对手机上显示的抖音号。' : '打开抖音的「扫一扫」，对准下方二维码。';
      content = `<div class="account-scan-stage"><img id="login-qr-image" src="${esc(ui.qr)}" alt="抖音登录二维码"></div>
        <span class="account-scan-state" data-state="${esc(ui.phase)}" id="login-state">${icon(ui.phase === "scanned" ? "check-circle" : "clock")}${esc(ui.poll?.message || "请用抖音 App 扫描二维码并确认授权")}</span>`;
    } else if (ui.phase === "reused") {
      title = "暂时无法切换账号";
      desc = "可以先同步当前登录，再尝试切换。";
    } else if (["expired", "denied"].includes(ui.phase)) {
      title = ui.phase === "expired" ? "二维码已过期" : "这次授权没有通过";
      desc = ui.phase === "expired" ? "重新获取二维码，再用抖音扫码。" : "请重新扫码，并在手机上确认授权。";
    } else if (["starting", "switching", "finishing", "adopting"].includes(ui.phase)) {
      title = ["finishing", "adopting"].includes(ui.phase) ? "正在同步账号" : "正在获取二维码";
      desc = ["finishing", "adopting"].includes(ui.phase) ? "正在读取昵称和近期作品。" : "请准备好手机上的抖音 App。";
    } else {
      title = "准备扫码登录";
      desc = "获取二维码后，用抖音 App 扫码。";
    }
    const working = ["starting", "switching", "finishing", "adopting"].includes(ui.phase);
    return `<div class="account-scan-modal">
      <div class="account-scan-focus">${working ? `<span class="spinner" aria-hidden="true"></span>` : ""}<h3 id="login-step-title">${esc(title)}</h3><p>${esc(desc)}</p>${content}</div>
      ${ui.error ? `<p class="form-alert account-scan-error" role="alert" id="login-alert">${esc(ui.error)}</p>` : ""}
      ${ui.qr && !ui.force ? `<div class="account-scan-focus"><button class="btn btn-ghost btn-sm" type="button" data-action="login-adopt">已登录？同步当前账号</button></div>` : ""}
    </div>`;
  }

  function loginFooter() {
    const ui = douyinLoginUI;
    const secondary = `<button class="btn btn-secondary" type="button" data-action="login-cancel">取消</button>`;
    if (ui.result) return `${ui.adopted ? '<button class="btn btn-secondary" type="button" data-action="login-force">切换账号</button>' : ''}<button class="btn btn-primary" type="button" data-action="login-done">完成</button>`;
    if (ui.phase === "reused") return `${secondary}<button class="btn btn-primary" type="button" data-action="login-adopt">同步当前账号</button><button class="btn btn-secondary" type="button" data-action="login-force">切换账号</button>`;
    if (ui.qr && ["waiting", "pending", "scanned"].includes(ui.phase)) return `${secondary}<button class="btn btn-primary" type="button" data-action="login-refresh">${icon("refresh")}刷新二维码</button>`;
    if (["starting", "switching", "finishing", "adopting"].includes(ui.phase)) return secondary;
    if (["idle", "expired", "denied", "filling"].includes(ui.phase)) return `${secondary}<button class="btn btn-primary" type="button" data-action="login-start">${icon("douyin")}${ui.phase === "expired" ? "重新获取二维码" : ui.phase === "denied" ? "重新授权" : "获取登录二维码"}</button>`;
    return secondary;
  }

  function paintLogin() {
    const body = $("#login-dialog-body");
    const footer = $("#login-dialog-footer");
    if (!body || !footer) return;
    body.dataset.phase = douyinLoginUI.phase;
    body.innerHTML = loginBody();
    footer.innerHTML = loginFooter();
    const selection = $('#login-link-account', body);
    if (selection) selection.onchange = () => {
      douyinLoginUI.selectedId = selection.value;
      $('[data-action=login-link]', body).disabled = !selection.value;
    };
  }

  function loginErrorText(error) {
    return error?.message || String(error || "登录操作未完成，请重试。");
  }

  function startLogin(force = false) {
    loginStop();
    const serial = douyinLoginUI.serial;
    douyinLoginUI.force = force;
    Object.assign(douyinLoginUI, { phase: force ? "switching" : "starting", qr: null, result: null, error: "", linking: false });
    paintLogin();
    (async () => {
      try {
        const { login } = await api("/api/accounts/douyin/login/start", { method: "POST", body: { force, confirmed: force } });
        if (serial !== douyinLoginUI.serial) return;
        const data = login?.data || {};
        if (typeof data.qr_image_url === "string" && data.qr_image_url.startsWith("data:image/png;base64,")) {
          Object.assign(douyinLoginUI, { phase: "waiting", qr: data.qr_image_url, poll: null, error: "" });
          paintLogin();
          scheduleLoginPoll(serial);
        } else if (data.reused === true || data.logged_in === true) {
          await finishLogin(serial, "adopting");
        } else {
          Object.assign(douyinLoginUI, { phase: "idle", error: "暂时没有拿到二维码。请重试，或在设置里检查抖音登录工具。" });
          paintLogin();
        }
      } catch (error) {
        if (serial !== douyinLoginUI.serial) return;
        Object.assign(douyinLoginUI, { phase: force ? "reused" : "idle", error: loginErrorText(error) });
        paintLogin();
      }
    })();
  }

  function scheduleLoginPoll(serial) {
    clearTimeout(douyinLoginUI.timer);
    douyinLoginUI.timer = setTimeout(() => pollLogin(serial), 1000);
  }

  function pollLogin(serial) {
    if (serial !== douyinLoginUI.serial || !["waiting", "pending", "scanned"].includes(douyinLoginUI.phase)) return;
    (async () => {
      try {
        const { poll } = await api("/api/accounts/douyin/login/poll", { method: "POST", body: {} });
        if (serial !== douyinLoginUI.serial || !["waiting", "pending", "scanned"].includes(douyinLoginUI.phase)) return;
        if (poll.authorized) { await finishLogin(serial, "finishing"); return; }
        if (poll.state === "pending" || poll.state === "scanned") {
          Object.assign(douyinLoginUI, { phase: poll.state, poll, error: "" });
          paintLogin();
          scheduleLoginPoll(serial);
        } else if (poll.state === "expired" || poll.state === "denied") {
          Object.assign(douyinLoginUI, { phase: poll.state, poll, qr: null, error: poll.message || "" });
          paintLogin();
        } else {
          // idle/unknown must not trigger a loop or silently adopt a login.
          Object.assign(douyinLoginUI, { phase: "idle", poll, qr: null, error: poll.message || "扫码尚未确认，请重新获取二维码。" });
          paintLogin();
        }
      } catch (error) {
        if (serial !== douyinLoginUI.serial) return;
        // Conservative retry after transient read errors: this is a read-only
        // status check, not an authorization or publishing action.
        Object.assign(douyinLoginUI, { poll: null, error: `暂未确认登录结果：${loginErrorText(error)}` });
        paintLogin();
        scheduleLoginPoll(serial);
      }
    })();
  }

  async function finishLogin(serial = douyinLoginUI.serial, phase = "adopting") {
    clearTimeout(douyinLoginUI.timer);
    douyinLoginUI.timer = null;
    if (serial !== douyinLoginUI.serial) return;
    Object.assign(douyinLoginUI, { phase, error: "", qr: null, adopted: phase === 'adopting' });
    paintLogin();
    try {
      const result = await api("/api/accounts/douyin/login/finish", { method: "POST", body: {} });
      if (serial !== douyinLoginUI.serial) return;
      Object.assign(douyinLoginUI, { phase: "done", result, error: "", selectedId: '' });
      paintLogin();
      await loadCore();
      if (serial !== douyinLoginUI.serial) return;
      if (STATE.route.view === 'accounts') render();
      paintLogin();
    } catch (error) {
      if (serial !== douyinLoginUI.serial) return;
      Object.assign(douyinLoginUI, { phase: 'idle', error: loginErrorText(error), qr: null });
      paintLogin();
    }
  }

  async function linkLoginAccount(serial) {
    const id = $("#login-link-account")?.value || "";
    if (!id) return;
    douyinLoginUI.linking = true;
    douyinLoginUI.error = "";
    paintLogin();
    try {
      const { account } = await api("/api/accounts/douyin/login/link", { method: "POST", body: { account_id: id, confirmed: true } });
      if (serial !== douyinLoginUI.serial) return;
      const result = douyinLoginUI.result;
      result.account = account;
      // One official login maps to one local ownership record. Do not offer
      // another merge after this dialog has already linked/refreshed it.
      result.unlinked_accounts = [];
      douyinLoginUI.linking = false;
      paintLogin();
      await loadCore();
      if (serial !== douyinLoginUI.serial) return;
      if (STATE.route.view === 'accounts') render();
      paintLogin();
      toast("已保留原账号的项目和发布记录。", "success", "账号已关联");
    } catch (error) {
      if (serial !== douyinLoginUI.serial) return;
      douyinLoginUI.linking = false;
      douyinLoginUI.error = loginErrorText(error);
      paintLogin();
    }
  }

  function openLoginDialog(force = false) {
    loginReset(force ? "switching" : "starting", force);
    openModal({
      title: force ? "切换抖音账号" : "登录抖音", size: "md",
      body: `<div id="login-dialog-body">${loginBody()}</div>`, footer: `<div id="login-dialog-footer">${loginFooter()}</div>`,
    });
    startLogin(force);
  }

  function switchOfficialLogin() {
    confirmDialog({
      title: "要换一个抖音号登录吗？",
      lead: "在手机上切到要登录的抖音号，再用它扫码。",
      rows: [["原账号", "保留账号资料、项目和发布记录"], ["我的数据", "同步后显示新账号的作品"]],
      note: "这台电脑一次只能登录一个抖音号。", confirmLabel: "继续扫码",
      onConfirm: async () => {
        openLoginDialog(true);
      },
    });
  }

  document.addEventListener("click", async event => {
    const el = event.target.closest("[data-action=login-douyin], [data-action=switch-douyin], [data-action=login-start], [data-action=login-refresh], [data-action=login-adopt], [data-action=login-force], [data-action=login-link], [data-action=login-done], [data-action=login-cancel]");
    if (!el) return;
    event.preventDefault();
    event.stopPropagation();
    const action = el.dataset.action;
    if (action === "login-douyin") openLoginDialog(false);
    else if (action === "switch-douyin") switchOfficialLogin();
    else if (action === "login-start" || action === "login-refresh") startLogin(douyinLoginUI.force);
    else if (action === "login-adopt") {
      const serial = douyinLoginUI.serial;
      await finishLogin(serial, "adopting");
    } else if (action === "login-force") {
      if (douyinLoginUI.result) { closeModal(); switchOfficialLogin(); }
      else {
        // Confirmation first; the dedicated dialog will be reopened after OK.
        closeModal();
        switchOfficialLogin();
      }
    } else if (action === "login-link") await linkLoginAccount(douyinLoginUI.serial);
    else if (action === "login-done" || action === "login-cancel") {
      loginStop();
      closeModal();
      await loadCore().catch(() => {});
      if (STATE.route.view === "accounts") render();
    }
  }, true);

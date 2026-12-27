// In-app updater UI. GitHub Releases is the only update source for now.
// Downloads are verified by the Rust updater plugin with the embedded public key
// before the NSIS installer is launched.
const updateUI = {
  env: null, loadingEnv: false, checking: false, info: null, error: "", progress: null,
  installing: false, pollTimer: null,
};

function updateInvoke(command, args) {
  return window.__TAURI__.core.invoke(command, args || {});
}

function updateErrorText(error) {
  if (typeof error === "string") return error;
  if (error && typeof error.message === "string") return error.message;
  try { return JSON.stringify(error); } catch (_) { return String(error); }
}

function updatePhaseBusy(phase) {
  return ["checking", "downloading", "verifying", "installing"].includes(phase);
}

async function initUpdatePanel() {
  if (updateUI.env || updateUI.loadingEnv) return;
  updateUI.loadingEnv = true;
  try {
    updateUI.env = await updateInvoke("update_current");
    try {
      const progress = await updateInvoke("update_progress");
      updateUI.progress = progress;
      if (progress && progress.phase === "error" && progress.message) updateUI.error = progress.message;
      if (progress && updatePhaseBusy(progress.phase)) {
        updateUI.installing = ["downloading", "verifying", "installing"].includes(progress.phase);
        startUpdatePolling();
      }
    } catch (progressError) {
      // Version info is still useful if the progress read fails; the check
      // button works independently and reports its own errors.
      console.warn("update_progress unavailable", updateErrorText(progressError));
    }
  } catch (error) {
    updateUI.error = `无法读取更新状态：${updateErrorText(error)}`;
    console.error("update_current failed", updateErrorText(error));
  } finally {
    updateUI.loadingEnv = false;
    if (STATE.route.view === "settings") render();
  }
}

function stopUpdatePolling() {
  if (updateUI.pollTimer) { clearInterval(updateUI.pollTimer); updateUI.pollTimer = null; }
}

function startUpdatePolling() {
  if (updateUI.pollTimer) return;
  updateUI.pollTimer = setInterval(async () => {
    try {
      const progress = await updateInvoke("update_progress");
      if (!progress) return;
      updateUI.progress = progress;
      if (progress.phase === "error") {
        updateUI.error = progress.message || "更新失败。";
        updateUI.installing = false;
        stopUpdatePolling();
      } else if (!updatePhaseBusy(progress.phase)) {
        updateUI.installing = false;
        stopUpdatePolling();
      }
      if (STATE.route.view === "settings") {
        const host = document.getElementById("settings-update");
        if (host) host.outerHTML = renderUpdatePanel();
      }
    } catch (_) {
      // The app may be exiting to install the update; the next launch shows the new version.
      stopUpdatePolling();
    }
  }, 350);
}

function renderUpdatePanel() {
  if (!updateUI.env && !updateUI.loadingEnv && !updateUI.error) void initUpdatePanel();
  const env = updateUI.env || {};
  const info = updateUI.info;
  const progress = updateUI.progress || {};
  const phase = progress.phase || "idle";
  const busy = updateUI.checking || updateUI.installing || updatePhaseBusy(phase);
  const currentVersion = env.currentVersion || "读取中…";
  const badge = info?.available ? `发现新版本 v${esc(info.version || "")}` : `v${esc(currentVersion)}`;
  let progressHtml = "";
  if (phase === "downloading" || phase === "verifying" || phase === "installing") {
    const pct = progress.total ? Math.min(100, Math.round((Number(progress.downloaded || 0) / Number(progress.total)) * 100)) : null;
    progressHtml = `<div class="update-progress" role="status">
      <div class="update-progress-head"><span class="spinner"></span><strong>${esc(progress.message || "正在更新…")}</strong></div>
      <div class="update-progress-track" role="progressbar" aria-valuemin="0" aria-valuemax="100"${pct == null ? "" : ` aria-valuenow="${pct}"`}><span style="width:${pct == null ? 35 : pct}%"></span></div>
      <p class="update-progress-hint">${phase === "installing" ? "安装程序启动后小芽会退出，安装完成后自动重启；请不要手动关闭安装窗口。" : phase === "verifying" ? "正在用内置公钥核验安装包签名，验证通过前不会安装。" : pct == null ? "正在从 GitHub 下载更新包，请保持网络连接。" : `已下载 ${pct}% · 正在从 GitHub 下载更新包。`}</p>
    </div>`;
  } else if (updateUI.error) {
    progressHtml = `<div class="form-alert update-alert" role="alert">${icon("alert-triangle")}<span>${esc(updateUI.error)}</span></div>`;
  } else if (info && !info.available) {
    progressHtml = `<div class="cap-result is-ok" role="status"><span class="cap-result-icon">${icon("check-circle")}</span><div class="cap-result-copy"><strong>已是最新版本</strong><p>${esc(info.message || "当前已是最新版本。")}</p></div></div>`;
  }
  const updateCard = info?.available ? `<div class="update-available">
    <div class="update-available-head"><div><span class="panel-kicker">UPDATE AVAILABLE</span><h3>小芽 v${esc(info.version || "")}</h3></div><span class="status-badge status-ready">可更新</span></div>
    <p class="update-current-note">当前版本 v${esc(info.currentVersion || currentVersion)}${info.pubDate ? ` · 发布于 ${esc(info.pubDate)}` : ""}。下载前请保存正在进行的工作；更新不会删除项目、素材和配置。</p>
    ${info.notes ? `<div class="update-notes"><span class="cap-result-label">更新说明</span><div>${esc(info.notes)}</div></div>` : `<p class="update-current-note">此次发布没有附加更新说明。</p>`}
  </div>` : "";
  const blocked = updateUI.installing || phase === "downloading" || phase === "verifying" || phase === "installing";
  const statusText = updateUI.checking || phase === "checking" ? "正在检查 GitHub Releases…" : blocked ? "更新进行中，请保持窗口打开…" : updateUI.error ? "检查或安装未完成，可修正网络后重试。" : info?.available ? "准备好后点击右侧按钮下载并安装。" : "手动检查是否有新版本。";
  return `<section class="panel settings-panel update-panel" id="settings-update" tabindex="-1">
    <div class="panel-head"><div><span class="panel-kicker">ABOUT &amp; UPDATES</span><h2 class="panel-title">关于与更新</h2></div><span class="status-badge status-${info?.available ? "ready" : "off"}">${badge}</span></div>
    <div class="panel-body update-body">
      <div class="update-meta">
        <div><span class="update-label">当前版本</span><strong>小芽 v${esc(currentVersion)}</strong></div>
        <div><span class="update-label">更新来源</span><strong>${esc(env.source || "GitHub Releases")}</strong></div>
      </div>
      <p class="update-hint">${icon("refresh")}<span>只在当前页面点击「检查更新」时访问 GitHub Releases，不后台上传工作区数据。流程：检查新版本 → 下载 → 校验更新包签名 → 启动 NSIS 安装并重启。只接受使用小芽内置公钥验证通过的更新包；请先保存正在编辑的内容。</span></p>
      ${progressHtml}${updateCard}
      <div class="update-actions"><span class="update-status" role="status">${esc(statusText)}</span>
        <button type="button" class="btn btn-secondary btn-sm" data-update-action="check"${busy || updateUI.installing ? " disabled" : ""}>${updateUI.checking || phase === "checking" ? "正在检查…" : info ? "重新检查" : "检查更新"}</button>
        ${info?.available ? `<button type="button" class="btn btn-primary btn-sm" data-update-action="install"${busy || updateUI.installing ? " disabled" : ""}>${blocked ? (phase === "downloading" ? "正在下载…" : phase === "verifying" ? "正在校验…" : "正在安装…") : `下载、校验并安装 v${esc(info.version || "")}`}</button>` : ""}
      </div>
      <p class="update-footnote">更新源：${esc(env.feedUrl || "GitHub Releases")}。若网络无法访问 GitHub，请稍后重试或手动从 GitHub Releases 下载安装；当前版本未配置 Gitee 更新源。</p>
    </div>
  </section>`;
}

async function checkForUpdates() {
  if (updateUI.checking || updateUI.installing) return;
  if (!updateUI.env && !updateUI.loadingEnv) await initUpdatePanel();
  updateUI.checking = true;
  updateUI.error = "";
  updateUI.info = null;
  updateUI.progress = { phase: "checking", downloaded: 0, total: null, message: "正在从 GitHub Releases 检查更新…" };
  if (STATE.route.view === "settings") render();
  try {
    updateUI.info = await updateInvoke("update_check");
    updateUI.progress = await updateInvoke("update_progress");
  } catch (error) {
    updateUI.error = updateErrorText(error);
    updateUI.progress = { phase: "error", downloaded: 0, total: null, message: updateUI.error };
  } finally {
    updateUI.checking = false;
    if (STATE.route.view === "settings") render();
  }
}

async function installUpdate() {
  if (!updateUI.info?.available || updateUI.installing) return;
  const version = updateUI.info.version || "";
  const current = updateUI.env?.currentVersion || "";
  if (!window.confirm(`下载并安装小芽 v${version}？\n\n当前版本：v${current}\n\n应用会从 GitHub 下载更新包并校验签名，随后退出并自动重启。更新不会删除工作区项目、素材和配置。请确认已保存正在编辑的内容。`)) return;
  updateUI.installing = true;
  updateUI.error = "";
  updateUI.progress = { phase: "downloading", downloaded: 0, total: null, message: "正在准备下载更新包…" };
  if (STATE.route.view === "settings") render();
  startUpdatePolling();
  try {
    const progress = await updateInvoke("update_install");
    updateUI.progress = progress || updateUI.progress;
    if (progress && progress.phase !== "installing") {
      updateUI.installing = false;
      stopUpdatePolling();
    }
  } catch (error) {
    updateUI.installing = false;
    updateUI.error = updateErrorText(error);
    updateUI.progress = { phase: "error", downloaded: 0, total: null, message: updateUI.error };
    stopUpdatePolling();
  } finally {
    if (STATE.route.view === "settings") render();
  }
}

document.addEventListener("click", (event) => {
  const button = event.target.closest?.("[data-update-action]");
  if (!button) return;
  const action = button.dataset.updateAction;
  if (action === "check") void checkForUpdates();
  else if (action === "install") void installUpdate();
});

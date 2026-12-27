  // Included inside app.js. Keep the original video mounted across mode
  // changes, including during playback. Only the controls move out of frame.
  function viewerMarkup(project, viewer) {
    if (project.style?.width > project.style?.height) {
      return `<div class="viewer-stage" style="aspect-ratio:16/9;width:100%;height:auto;max-width:none">${viewer}</div><p class="field-hint">横版 16:9 · 请在目标平台预览裁切效果。</p>`;
    }
    const report = STATE.detail?.layout;
    const script = project.script || {};
    const accountId = project.target_account_ids?.[0];
    const author = STATE.summary?.accounts?.find(a => a.id === accountId)?.display_name || accountId || "作者昵称";
    const tags = (script.tags || []).map(tag => `#${tag}`).join("  ");
    const workTitle = script.title || project.name || project.topic || "作品标题";
    const desc = script.description || "";
    const caption = desc.startsWith(workTitle) ? desc : `${workTitle}${desc ? ` ${desc}` : ""}`;
    const rectStyle = r => `left:${Number(r.left)}%;top:${Number(r.top)}%;right:${100 - r.right}%;bottom:${100 - r.bottom}%`;
    const feed = report?.feed;
    const zones = (feed?.zones || []).map(([name, rect]) =>
      `<span class="dy-zone" data-zone="${esc(name)}" style="${rectStyle(rect)}"></span>`
    ).join("");
    const warnings = [...(report?.overlaps || []), ...(report?.warnings || [])];
    for (const scene of report?.scenes || []) {
      if (scene.warnings?.length) warnings.push(`${scene.id}：${scene.warnings.join("、")}`);
    }
    const video = Boolean(project.artifacts?.video);
    const note = !report ? "暂无布局数据，请对照画面检查。"
      : !video ? "当前为封面示意，制作后请播放复核。"
      : report.legacy ? "旧版布局估算，建议检查字幕。"
      : warnings.length ? "布局估算发现需复核项。" : "按新版布局估算，未发现区域重叠。";
    const actions = [
      ["点赞", "M12 21.35 10.55 20.03C5.4 15.36 2 12.28 2 8.5 2 5.42 4.42 3 7.5 3c1.74 0 3.41.81 4.5 2.09C13.09 3.81 14.76 3 16.5 3 19.58 3 22 5.42 22 8.5c0 3.78-3.4 6.86-8.55 11.54Z"],
      ["评论", "M12 2C6.2 2 1.5 6.1 1.5 11.2S6.2 20.4 12 20.4l-.4 2c5.8-1.4 10.9-5.5 10.9-11.2C22.5 6.1 17.8 2 12 2ZM7 10a1.2 1.2 0 1 1 0 2.4A1.2 1.2 0 0 1 7 10m5 0a1.2 1.2 0 1 1 0 2.4A1.2 1.2 0 0 1 12 10m5 0a1.2 1.2 0 1 1 0 2.4A1.2 1.2 0 0 1 17 10"],
      ["收藏", "m12 1.8 3.14 6.58 7.36 1.05-5.35 5.16 1.29 7.31L12 18.39 5.56 21.9l1.29-7.31L1.5 9.43l7.36-1.05Z"],
      ["分享", "M14 3v5C6 9 3 14 2 21c2.8-4 6-6 12-6v5l9-8.5Z"],
    ];
    return `<div class="dy-viewer">
      <div class="viewer-stage">${viewer}
        <div class="dy-overlay" id="dy-overlay" hidden aria-hidden="true">
          ${zones}
          ${feed ? `<span class="dy-safe" style="${rectStyle(feed.safe)}"><span class="dy-safe-label">文案安全区</span></span>` : ""}
          <div class="dy-head">${icon("menu")}<span>同城</span><span>关注</span><b>推荐</b><svg class="icon" viewBox="0 0 24 24"><circle cx="10.5" cy="10.5" r="7.5"/><path d="m16 16 5 5"/></svg></div>
          <div class="dy-rail">
            <div class="dy-avatar">${icon("aperture")}<span>${icon("plus")}</span></div>
            ${actions.map(([name, path]) => `<span><svg viewBox="0 0 24 24"><path fill-rule="evenodd" d="${path}"/></svg>${name}</span>`).join("")}
            <div class="dy-disc">${icon("music")}</div>
          </div>
          <div class="dy-copy">
            <b>@${esc(author)}</b>
            <div class="dy-copy-text"><span class="dy-title">${esc(caption)}</span>${tags ? `<span class="dy-tags"> ${esc(tags)}</span>` : ""}</div>
            <div class="dy-music">${icon("music")}<span>${esc(author)}的原声</span></div>
          </div>
          <div class="dy-progress"></div>
          <div class="dy-nav"><b>首页</b><span>朋友</span>${icon("plus")}<span>消息</span><span>我</span></div>
        </div>
      </div>
      <div class="dy-controls" hidden>
        ${video ? `<button type="button" data-dy-play>播放</button>
          <input type="range" data-dy-seek aria-label="播放进度" min="0" max="1" step="0.01" value="0">
          <span class="dy-elapsed">0:00</span><button type="button" data-dy-mute>静音</button>` : ""}
      </div>
      <button type="button" class="dy-toggle" data-overlay-toggle aria-pressed="false" aria-controls="dy-overlay dy-report">
        ${icon("shield")}抖音遮挡预览<span class="dy-switch" aria-hidden="true"></span>
      </button>
      <div class="dy-report" id="dy-report" hidden>
        <div class="dy-key"><span>橙色斜纹：可能遮挡</span><span>绿色虚线：文案安全区</span></div>
        <p>${esc(note)} 实际位置因机型、文案及版本而异。</p>
        ${video ? `<p class="dy-poster-note">播放后可检查视频里的标题和字幕。</p>` : ""}
        ${warnings.length ? `<ul>${warnings.map(w => `<li>${esc(w)}</li>`).join("")}</ul>` : ""}
      </div>
    </div>`;
  }

  function syncDyVideo(video) {
    const viewer = video.closest(".dy-viewer");
    if (!viewer || viewer.querySelector(".dy-overlay").hidden) return;
    if (video.currentTime > 0 || !video.paused) viewer.classList.remove("is-waiting-frame");
    // object-fit: contain can letterbox non-9:16 projects. Size guides to
    // the actual video rectangle, not its surrounding black bars.
    if (video.videoWidth && video.videoHeight) {
      const overlay = viewer.querySelector(".dy-overlay");
      const ratio = (video.videoWidth / video.videoHeight) / (9 / 16);
      overlay.style.width = `${Math.min(1, ratio) * 100}%`;
      overlay.style.height = `${Math.min(1, 1 / ratio) * 100}%`;
    }
    const seek = viewer.querySelector("[data-dy-seek]");
    seek.disabled = !Number.isFinite(video.duration) || video.duration <= 0;
    if (!seek.disabled) {
      seek.max = video.duration;
      seek.value = video.currentTime;
      viewer.querySelector(".dy-progress").style.width = `${video.currentTime / video.duration * 100}%`;
    }
    viewer.querySelector(".dy-poster-note").hidden = video.currentTime > 0 || !video.paused;
    const seconds = Math.floor(video.currentTime);
    viewer.querySelector(".dy-elapsed").textContent = `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`;
    viewer.querySelector("[data-dy-play]").textContent = video.paused ? "播放" : "暂停";
    viewer.querySelector("[data-dy-mute]").textContent = video.muted ? "取消静音" : "静音";
  }

  for (const event of ["timeupdate", "loadedmetadata", "durationchange", "play", "pause", "volumechange"]) {
    document.addEventListener(event, e => {
      if (e.target.matches?.(".dy-viewer video")) syncDyVideo(e.target);
    }, true);
  }

  document.addEventListener("input", e => {
    if (e.target.matches("[data-dy-seek]")) {
      e.target.closest(".dy-viewer").querySelector("video").currentTime = Number(e.target.value);
    }
  });

  document.addEventListener("click", e => {
    const viewer = e.target.closest(".dy-viewer");
    if (!viewer) return;
    const video = viewer.querySelector("video");
    const overlay = viewer.querySelector(".dy-overlay");
    const toggle = e.target.closest("[data-overlay-toggle]");
    if (toggle) {
      const enabled = overlay.hidden;
      overlay.hidden = !enabled;
      viewer.classList.toggle("is-overlay", enabled);
      viewer.classList.toggle("is-waiting-frame", enabled && Boolean(video) && video.currentTime === 0);
      toggle.setAttribute("aria-pressed", String(enabled));
      viewer.querySelector(".dy-report").hidden = !enabled;
      if (video) {
        viewer.querySelector(".dy-controls").hidden = !enabled;
        video.controls = !enabled;
        syncDyVideo(video);
      }
    } else if (video && !overlay.hidden) {
      if (e.target === video || e.target.closest("[data-dy-play]")) {
        if (video.paused) video.play().catch(() => {
          if (video.error) viewer.querySelector("[data-dy-play]").textContent = "无法播放";
        });
        else video.pause();
      } else if (e.target.closest("[data-dy-mute]")) video.muted = !video.muted;
    }
  });

  // ------------------------------------------------------------------
  // Settings → 模型渠道: ordered provider connections. One channel can expose
  // LLM, image, video and speech capabilities at once. Channel order is call
  // priority; calls fall back down the list on quota/rate-limit/auth/connect
  // failures. Secrets are written only to the OS credential vault.
  // ------------------------------------------------------------------

  const CHANNEL_CAPS = [
    { id: "llm", label: "大模型", icon: "pen" },
    { id: "image", label: "生图", icon: "image" },
    { id: "video", label: "生视频", icon: "video" },
    { id: "speech", label: "语音合成", icon: "audio" },
  ];

  const CHANNEL_PRESETS = {
    openai: {
      label: "OpenAI", base_url: "https://api.openai.com/v1", api_key_env: "OPENAI_API_KEY",
      llm: { enabled: true, model: "gpt-4.1-mini", context_tokens: 128000, max_output_tokens: 4096 },
      image: { enabled: false, protocol: "openai_images", model: "gpt-image-1", size: "1024x1024" },
      video: { enabled: false, protocol: "openai_videos", model: "sora-2", seconds: 4, size: "720x1280" },
      speech: { enabled: false, protocol: "openai", model: "tts-1", voice: "alloy", rate: 0 },
    },
    volc: {
      label: "火山方舟", base_url: "https://ark.cn-beijing.volces.com/api/v3", api_key_env: "ARK_API_KEY",
      llm: { enabled: true, model: "doubao-seed-1-6-250615", context_tokens: 128000, max_output_tokens: 4096 },
      image: { enabled: false, protocol: "volc_image", model: "doubao-seedream-4-0-260415", size: "2048x2048" },
      video: { enabled: false, protocol: "volc_video", model: "doubao-seedance-1-0-pro-250528", seconds: 5, size: "720x1280" },
      speech: { enabled: false, protocol: "volc", model: "seed-tts-3.0", voice: "zh_female_vv_uranus_bigtts", rate: 0, base_url: "", api_key_env: "VOLC_TTS_API_KEY" },
    },
    minimax: {
      label: "MiniMax", base_url: "https://api.minimaxi.com/v1", api_key_env: "MINIMAX_API_KEY",
      llm: { enabled: true, model: "MiniMax-Text-01", context_tokens: 200000, max_output_tokens: 4096 },
      image: { enabled: false, protocol: "minimax_image", model: "image-01", size: "1024x1024" },
      video: { enabled: false, protocol: "minimax_video", model: "MiniMax-Hailuo-02", seconds: 6, size: "768x1280" },
      speech: { enabled: false, protocol: "openai", model: "speech-02-hd", voice: "alloy", rate: 0 },
    },
    qwen: {
      label: "阿里百炼", base_url: "https://dashscope.aliyuncs.com/api/v1", api_key_env: "DASHSCOPE_API_KEY",
      llm: { enabled: true, model: "qwen-plus", context_tokens: 128000, max_output_tokens: 4096 },
      image: { enabled: false, protocol: "qwen_image", model: "wan2.5-t2i-preview", size: "1024x1024" },
      video: { enabled: false, protocol: "qwen_video", model: "wanx2.1-t2v-turbo", seconds: 5, size: "720x1280" },
      speech: { enabled: false, protocol: "openai", model: "qwen-tts", voice: "Cherry", rate: 0 },
    },
    custom: {
      label: "自定义", base_url: "", api_key_env: "OPENAI_API_KEY",
      llm: { enabled: true, model: "", context_tokens: null, max_output_tokens: null },
      image: null, video: null, speech: null,
    },
  };

  const channelsUI = {
    view: null, loading: false, error: "", saving: false,
    editor: null, // { index: number|null, draft: ChannelConfig }
    testing: false, testResult: null, testError: "",
    testResults: {}, // channel id -> ChannelTestView
  };

  function channelDefaults(cap) {
    if (cap === "llm") return { enabled: false, model: "", context_tokens: null, max_output_tokens: null, temperature: 0.6, reasoning_effort: "", send_temperature: true, timeout_secs: null, base_url: "", api_key_env: "" };
    if (cap === "image") return { enabled: false, protocol: "openai_images", model: "", size: "1024x1024", timeout_secs: null, base_url: "", api_key_env: "" };
    if (cap === "video") return { enabled: false, protocol: "openai_videos", model: "", seconds: 4, size: "720x1280", timeout_secs: null, base_url: "", api_key_env: "" };
    return { enabled: false, protocol: "openai", model: "", voice: "", rate: 0, timeout_secs: null, base_url: "", api_key_env: "" };
  }

  function ensureCapDrafts(draft) {
    for (const cap of ["llm", "image", "video", "speech"]) {
      draft[cap] = { ...channelDefaults(cap), ...(draft[cap] || {}) };
      for (const key of ["base_url", "api_key_env", "reasoning_effort", "voice"]) {
        if (draft[cap][key] == null) draft[cap][key] = key === "voice" || key === "reasoning_effort" ? "" : "";
      }
    }
    return draft;
  }

  /// Only persisted config fields (drops view-only readiness/status fields).
  function channelConfigOnly(channel) {
    const pick = (cap, keys) => {
      if (!channel[cap]) return null;
      const out = { enabled: Boolean(channel[cap].enabled) };
      for (const key of keys) if (channel[cap][key] !== undefined) out[key] = channel[cap][key];
      return out;
    };
    return {
      id: channel.id || "", name: channel.name || "", enabled: channel.enabled !== false,
      base_url: channel.base_url || "", api_key_env: channel.api_key_env || "", timeout_secs: Number(channel.timeout_secs) || 120,
      llm: pick("llm", ["model", "context_tokens", "max_output_tokens", "temperature", "reasoning_effort", "send_temperature", "timeout_secs", "base_url", "api_key_env"]),
      image: pick("image", ["protocol", "model", "size", "timeout_secs", "base_url", "api_key_env"]),
      video: pick("video", ["protocol", "model", "seconds", "size", "timeout_secs", "base_url", "api_key_env"]),
      speech: pick("speech", ["protocol", "model", "voice", "rate", "timeout_secs", "base_url", "api_key_env"]),
    };
  }

  function newChannelDraft(presetId = "custom") {
    const preset = CHANNEL_PRESETS[presetId] || CHANNEL_PRESETS.custom;
    const draft = ensureCapDrafts({
      id: `ch-${Date.now().toString(36).slice(-6)}`,
      name: "", enabled: true, base_url: preset.base_url || "", api_key_env: preset.api_key_env || "OPENAI_API_KEY", timeout_secs: 120,
    });
    applyPresetToDraft(draft, preset);
    return draft;
  }

  function applyPresetToDraft(draft, preset) {
    draft.base_url = preset.base_url || "";
    draft.api_key_env = preset.api_key_env || "";
    for (const cap of ["llm", "image", "video", "speech"]) {
      if (preset[cap]) draft[cap] = { ...channelDefaults(cap), ...(cap === "llm" ? {} : {}), ...preset[cap] };
      else if (cap !== "llm") draft[cap] = { ...channelDefaults(cap) };
    }
    if (preset === CHANNEL_PRESETS.custom) {
      draft.llm = { ...channelDefaults("llm"), enabled: true };
    }
  }

  function channelConfigs() {
    return (channelsUI.view?.channels || []).map(channelConfigOnly);
  }

  async function loadChannels() {
    if (channelsUI.loading) return;
    channelsUI.loading = true;
    channelsUI.error = "";
    try {
      const view = await api("/api/channels");
      channelsUI.view = view;
      settingsUI.channels = view;
    } catch (error) {
      channelsUI.error = error?.message || String(error);
    } finally {
      channelsUI.loading = false;
      if (STATE.route.view === "settings" && (settingsUI.tab === "channels" || settingsUI.tab === "generation")) render();
    }
  }

  async function putChannels(channels, fallback, successMessage) {
    if (channelsUI.saving) return false;
    channelsUI.saving = true;
    channelsUI.error = "";
    if (STATE.route.view === "settings" && settingsUI.tab === "channels") render();
    try {
      const view = await api("/api/channels", { method: "PUT", body: { channels, fallback } });
      channelsUI.view = view;
      settingsUI.channels = view;
      if (successMessage) toast(successMessage, "success");
      if (typeof refreshSettingsQuiet === "function") void refreshSettingsQuiet();
      return true;
    } catch (error) {
      channelsUI.error = error?.message || String(error);
      toast(channelsUI.error, "error", "未能保存模型渠道");
      return false;
    } finally {
      channelsUI.saving = false;
      if (STATE.route.view === "settings" && settingsUI.tab === "channels") render();
    }
  }

  function channelTestLabel(status) {
    return ({
      connected: "连接成功", configured: "配置检查通过（未联网验证）", missing_key: "缺少密钥", unauthorized: "鉴权失败",
      rate_limited: "限流或额度不足", invalid_config: "配置不完整或有误", disabled: "能力未启用", unreachable: "无法连接",
      timeout: "请求超时", http_error: "服务返回错误", invalid_response: "响应格式不符", error: "测试失败",
    })[status] || status || "测试结果";
  }

  function renderChannelTestRows(result) {
    if (!result) return "";
    const rows = CHANNEL_CAPS.filter((cap) => result[cap.id]).map((cap) => {
      const item = result[cap.id];
      return `<div class="channel-test-row ${item.ok ? "is-ok" : "is-fail"}"><strong>${cap.label} · ${esc(channelTestLabel(item.status))}${item.elapsed_ms ? ` · ${Number(item.elapsed_ms)} ms` : ""}</strong><span>${esc(item.detail || "")}</span></div>`;
    }).join("");
    return `<div class="channel-test-result" role="status">${rows || '<p class="field-hint">没有可测试的能力。</p>'}</div>`;
  }

  function channelCapChip(channel, cap) {
    const cfg = channel[cap.id];
    const status = channel[`${cap.id}_status`];
    if (!cfg || !status) return "";
    const state = status.ready ? "ready" : (status.configured && status.key_present ? "warn" : "off");
    const detail = cfg.model ? ` · ${cfg.model}` : "";
    return `<span class="channel-cap-chip is-${state}" title="${esc(status.detail || "")}"><i></i>${cap.label}${esc(detail)}</span>`;
  }

  function channelCardHtml(channel, index, total) {
    const declared = CHANNEL_CAPS.filter((cap) => channel[cap.id]);
    const issues = declared
      .map((cap) => ({ cap, status: channel[`${cap.id}_status`] }))
      .filter((item) => item.status && !item.status.ready)
      .map((item) => `<p class="channel-issue">${item.cap.label}：${esc(item.status.detail)}</p>`)
      .join("");
    const test = channelsUI.testResults[channel.id];
    return `<article class="channel-card${channel.enabled ? "" : " is-disabled"}" data-channel-id="${esc(channel.id)}">
      <div class="channel-order" aria-label="优先级 ${index + 1}">${index + 1}</div>
      <div class="channel-main">
        <div class="channel-title">
          <h3>${esc(channel.name || channel.id)}</h3>
          <span class="status-badge status-${channel.enabled ? (channel.ready ? "ready" : "warning") : "off"}">${channel.enabled ? (channel.ready ? "已就绪" : "待补齐") : "已停用"}</span>
          <span class="status-badge status-${declared.some((cap) => channel[`${cap.id}_status`]?.key_present) ? "ready" : "warning"}">${icon("key")}${declared.some((cap) => channel[`${cap.id}_status`]?.key_present) ? "已找到密钥" : "未找到密钥"}</span>
        </div>
        <code class="channel-url">${esc(channel.base_url || "未填写服务地址")}</code>
        <div class="channel-caps">${declared.map((cap) => channelCapChip(channel, cap)).join("") || '<span class="channel-cap-chip is-off"><i></i>未启用任何能力</span>'}</div>
        ${issues}
        ${test ? renderChannelTestRows(test) : ""}
      </div>
      <div class="channel-actions">
        <button type="button" class="btn btn-ghost btn-sm" data-channel-action="up" data-index="${index}"${index === 0 || channelsUI.saving ? " disabled" : ""} aria-label="上移渠道">${icon("arrow-left")}上移</button>
        <button type="button" class="btn btn-ghost btn-sm" data-channel-action="down" data-index="${index}"${index === total - 1 || channelsUI.saving ? " disabled" : ""} aria-label="下移渠道">下移${icon("arrow-right")}</button>
        <button type="button" class="btn btn-secondary btn-sm" data-channel-action="test" data-index="${index}"${channelsUI.saving ? " disabled" : ""}>测试</button>
        <button type="button" class="btn btn-secondary btn-sm" data-channel-action="edit" data-index="${index}"${channelsUI.saving ? " disabled" : ""}>编辑</button>
        <button type="button" class="btn btn-secondary btn-sm" data-channel-action="toggle" data-index="${index}"${channelsUI.saving ? " disabled" : ""}>${channel.enabled ? "停用" : "启用"}</button>
        <button type="button" class="btn btn-ghost btn-sm" data-channel-action="delete" data-index="${index}"${channelsUI.saving ? " disabled" : ""}>移除</button>
      </div>
    </article>`;
  }

  function channelOrderLine(view) {
    const parts = [
      ["大模型", view.llm_order || []],
      ["生图", view.image_order || []],
      ["生视频", view.video_order || []],
      ["语音合成", view.speech_order || []],
    ];
    return parts.map(([label, order]) => `<span class="channel-order-chip${order.length ? " is-ready" : " is-off"}"><i></i>${label}：${order.length ? esc(order.join(" → ")) : "未配置"}</span>`).join("");
  }

  function renderChannelsTab() {
    if (!channelsUI.view && !channelsUI.loading && !channelsUI.error) void loadChannels();
    const header = `<div class="panel-head"><div><span class="panel-kicker">MODEL CHANNELS</span><h2 class="panel-title">模型渠道</h2></div>
      <button type="button" class="btn btn-primary btn-sm" data-channel-action="add"${channelsUI.saving ? " disabled" : ""}>${icon("plus")}添加渠道</button></div>`;
    if (channelsUI.error && !channelsUI.view) {
      return `<section class="panel settings-panel" id="settings-channels" tabindex="-1">${header}<div class="panel-body"><div class="form-alert" role="alert">${icon("alert-circle")}<span>${esc(channelsUI.error)}</span><button type="button" class="btn btn-secondary btn-sm" data-channel-action="retry">重新读取</button></div></div></section>`;
    }
    if (!channelsUI.view) {
      return `<section class="panel settings-panel" id="settings-channels" tabindex="-1">${header}<div class="panel-body"><div class="state-card" role="status"><span class="spinner spinner-lg"></span>正在读取模型渠道…</div></div></section>`;
    }
    const view = channelsUI.view;
    const channels = view.channels || [];
    const intro = `<p class="settings-hint">${icon("plug")}<span><strong>按列表顺序调用</strong>：一个渠道可同时提供大模型、生图、生视频与语音合成。当前渠道额度不足、限流、鉴权失败或无法连接时，自动降级到下一个可用渠道；<strong>已受理的请求与超时不重试</strong>，避免重复计费。</span></p>`;
    const fallback = `<label class="settings-switch channel-fallback"><input type="checkbox" data-channel-fallback${view.fallback ? " checked" : ""}${channelsUI.saving ? " disabled" : ""}><span><strong>额度不足时自动降级到下一个渠道</strong><small>关闭后只使用每个能力排在最前面的可用渠道，失败直接报错。</small></span></label>`;
    const error = channelsUI.error ? `<div class="form-alert" role="alert">${icon("alert-circle")}<span>${esc(channelsUI.error)}</span></div>` : "";
    const body = channels.length
      ? `<div class="channel-order-row">${channelOrderLine(view)}</div><div class="channel-list">${channels.map((channel, index) => channelCardHtml(channel, index, channels.length)).join("")}</div>`
      : `<div class="cap-empty">${icon("plug")}<div><strong>还没有模型渠道</strong><p>添加一个渠道即可同时配置大模型、生图、生视频或语音合成；也可以先加两个渠道，让它们在额度不足时互为备份。</p><button type="button" class="btn btn-primary btn-sm" data-channel-action="add">${icon("plus")}添加第一个渠道</button></div></div>`;
    return `<section class="panel settings-panel" id="settings-channels" tabindex="-1">${header}
      <div class="panel-body settings-fields">
        ${intro}${fallback}
        ${error}${body}
        <p class="settings-hint">${icon("key")}<span>密钥只保存变量名，或在编辑器里粘贴后存入 Windows 凭据库（立即生效，不写进工作区配置）。未检测到密钥的能力不会参与调用。</span></p>
      </div>
    </section>`;
  }

  // ---------- channel editor (modal) ----------

  function capField(label, name, value, attrs = "", hint = "") {
    return `<label class="field"><span class="field-label">${label}</span><input class="text-input" name="${name}" value="${esc(value ?? "")}" ${attrs}>${hint ? `<p class="field-hint">${hint}</p>` : ""}</label>`;
  }

  function selectField(label, name, value, options) {
    return `<label class="field"><span class="field-label">${label}</span><div class="select-wrap"><select class="select-input" name="${name}">${options.map(([id, text]) => `<option value="${esc(id)}"${String(value || "") === id ? " selected" : ""}>${esc(text)}</option>`).join("")}</select>${icon("chevron-down", "select-chevron")}</div></label>`;
  }

  function protocolOptions(kind, value) {
    return Object.entries(CAP_PROTOCOLS[kind]).map(([id, info]) => [id, info.label]);
  }

  function capOverrideFields(cap, draft) {
    return `<details class="channel-cap-advanced"><summary>独立地址与密钥（可选，默认沿用渠道）</summary><div class="cap-field-grid">
      ${capField("服务地址覆盖", `${cap}.base_url`, draft[cap].base_url, 'type="url" autocomplete="off" spellcheck="false" placeholder="留空沿用渠道服务地址"')}
      ${capField("密钥变量覆盖", `${cap}.api_key_env`, draft[cap].api_key_env, 'autocomplete="off" spellcheck="false" placeholder="留空沿用渠道密钥变量"')}
    </div></details>`;
  }

  function channelCapBody(cap, draft) {
    const d = draft[cap];
    if (cap === "llm") {
      return `<div class="cap-field-grid">
          ${capField("模型名称", "llm.model", d.model, 'required maxlength="200" autocomplete="off" spellcheck="false" placeholder="例如 gpt-4.1-mini / doubao-seed-1-6"')}
          ${capField("上下文窗口（token）", "llm.context_tokens", d.context_tokens ?? "", 'type="number" min="1024" max="10000000" step="1" placeholder="留空跟随模型，例如 128000"')}
        </div>
        <div class="cap-field-grid">
          ${capField("最大输出（token）", "llm.max_output_tokens", d.max_output_tokens ?? "", 'type="number" min="1" max="1000000" step="1" placeholder="选填，例如 4096"')}
          ${selectField("思考强度", "llm.reasoning_effort", d.reasoning_effort || "", [["", "跟随模型"], ["none", "关闭思考"], ["minimal", "最低"], ["low", "低"], ["medium", "中"], ["high", "高"]])}
        </div>
        <p class="field-hint">上下文窗口用于自动裁剪参考资料并预留输出空间；最大输出会作为 max_tokens 发送，部分推理模型不支持时可留空。留空均保持模型默认行为。</p>
        <details class="channel-cap-advanced"><summary>温度、超时与独立地址（可选）</summary><div class="cap-field-grid">
          ${capField("温度（0–2）", "llm.temperature", d.temperature ?? 0.6, 'type="number" min="0" max="2" step="0.01"')}
          ${capField("请求超时（秒）", "llm.timeout_secs", d.timeout_secs ?? "", 'type="number" min="1" max="3600" step="1" placeholder="留空沿用渠道超时"')}
          <label class="settings-switch cap-switch"><input type="checkbox" name="llm.send_temperature"${d.send_temperature !== false ? " checked" : ""}><span><strong>发送温度参数</strong><small>启用思考强度时会自动不发送温度。</small></span></label>
          ${capField("服务地址覆盖", "llm.base_url", d.base_url, 'type="url" autocomplete="off" spellcheck="false" placeholder="留空沿用渠道服务地址"')}
          ${capField("密钥变量覆盖", "llm.api_key_env", d.api_key_env, 'autocomplete="off" spellcheck="false" placeholder="留空沿用渠道密钥变量"')}
        </div></details>`;
    }
    if (cap === "image") {
      return `<div class="cap-field-grid">
          ${selectField("协议格式", "image.protocol", d.protocol, protocolOptions("image", d.protocol))}
          ${capField("模型 ID", "image.model", d.model, 'required maxlength="200" autocomplete="off" spellcheck="false" placeholder="例如 gpt-image-1"')}
        </div>
        <div class="cap-field-grid">
          ${capField("默认图片尺寸", "image.size", d.size, 'required pattern="[0-9]+x[0-9]+" placeholder="1024x1024"')}
          ${capField("请求超时（秒）", "image.timeout_secs", d.timeout_secs ?? "", 'type="number" min="1" max="3600" step="1" placeholder="留空沿用渠道超时"')}
        </div>
        ${capOverrideFields(cap, draft)}`;
    }
    if (cap === "video") {
      return `<div class="cap-field-grid">
          ${selectField("协议格式", "video.protocol", d.protocol, protocolOptions("video", d.protocol))}
          ${capField("模型 ID", "video.model", d.model, 'required maxlength="200" autocomplete="off" spellcheck="false" placeholder="例如 sora-2"')}
        </div>
        <div class="cap-field-grid">
          ${capField("默认时长（秒，1–60）", "video.seconds", d.seconds ?? 4, 'type="number" min="1" max="60" step="1" required')}
          ${capField("默认尺寸", "video.size", d.size, 'required pattern="[0-9]+x[0-9]+" placeholder="720x1280"')}
        </div>
        <div class="cap-field-grid">
          ${capField("请求超时（秒）", "video.timeout_secs", d.timeout_secs ?? "", 'type="number" min="1" max="3600" step="1" placeholder="留空沿用渠道超时"')}
        </div>
        ${capOverrideFields(cap, draft)}`;
    }
    return `<div class="cap-field-grid">
        ${selectField("语音引擎", "speech.protocol", d.protocol, [["openai", "OpenAI 兼容语音 · /audio/speech"], ["volc", "火山引擎豆包语音（原生）"]])}
        ${capField("模型 / 资源 ID", "speech.model", d.model, 'required maxlength="200" autocomplete="off" spellcheck="false" placeholder="例如 tts-1 / seed-tts-3.0"')}
      </div>
      <div class="cap-field-grid">
        ${capField("音色 ID", "speech.voice", d.voice, 'required maxlength="120" autocomplete="off" spellcheck="false" placeholder="例如 alloy / nova / zh_female_vv_uranus_bigtts"')}
        ${capField("语速", "speech.rate", d.rate ?? 0, 'type="number" min="-5" max="10" step="1" required')}
      </div>
      <div class="cap-field-grid">
        ${capField("请求超时（秒）", "speech.timeout_secs", d.timeout_secs ?? "", 'type="number" min="1" max="3600" step="1" placeholder="留空沿用渠道超时"')}
      </div>
      ${capOverrideFields(cap, draft)}`;
  }

  function channelEditorBody() {
    const editor = channelsUI.editor;
    if (!editor) return "";
    const d = editor.draft;
    const presets = Object.entries(CHANNEL_PRESETS).map(([id, preset]) => `<button type="button" class="cap-preset" data-channel-action="preset" data-preset="${id}">${esc(preset.label)}</button>`).join("");
    const caps = CHANNEL_CAPS.map((cap) => `<fieldset class="channel-cap${d[cap.id]?.enabled ? " is-on" : ""}" data-channel-cap="${cap.id}">
        <label class="channel-cap-head"><input type="checkbox" data-channel-cap-toggle="${cap.id}"${d[cap.id]?.enabled ? " checked" : ""}><strong>${icon(cap.icon)}${cap.label}</strong><small>${{ llm: "脚本、预审、委托与 AI 策略", image: "分镜与手动试跑生图", video: "分镜与手动试跑生视频", speech: "试听与分镜配音" }[cap.id]}</small></label>
        <div class="channel-cap-body"${d[cap.id]?.enabled ? "" : " hidden"}>${channelCapBody(cap.id, d)}</div>
      </fieldset>`).join("");
    return `<form id="channel-editor-form" class="channel-editor" autocomplete="off" novalidate>
      <input type="hidden" name="channel_id" value="${esc(d.id)}">
      <div class="channel-preset-row"><span>快速填充</span>${presets}</div>
      <div class="cap-field-grid">
        <label class="field"><span class="field-label">渠道名称</span><input class="text-input" name="name" value="${esc(d.name || "")}" maxlength="60" required placeholder="例如 火山方舟 · 主账号"></label>
        <label class="field"><span class="field-label">渠道 ID <span class="field-opt">字母、数字、-、_</span></span><input class="text-input" name="id_display" value="${esc(d.id || "")}" maxlength="48" pattern="[A-Za-z0-9_-]+" required autocomplete="off" spellcheck="false"></label>
      </div>
      <div class="cap-field-grid">
        <label class="field"><span class="field-label">服务地址（Base URL）</span><input class="text-input" name="base_url" value="${esc(d.base_url || "")}" placeholder="https://api.openai.com/v1" type="url" required autocomplete="off" spellcheck="false"></label>
        <label class="field"><span class="field-label">密钥环境变量名</span><input class="text-input" name="api_key_env" value="${esc(d.api_key_env || "")}" placeholder="OPENAI_API_KEY" pattern="[A-Za-z_][A-Za-z0-9_]*" required autocomplete="off" spellcheck="false"></label>
      </div>
      <div class="cap-field-grid">
        <label class="field"><span class="field-label">默认超时（秒）</span><input class="text-input" name="timeout_secs" type="number" min="1" max="3600" step="1" value="${esc(d.timeout_secs ?? 120)}" required></label>
        <label class="settings-switch cap-switch"><input type="checkbox" name="enabled"${d.enabled ? " checked" : ""}><span><strong>启用这个渠道</strong><small>停用后保留配置，但不会参与调用或降级。</small></span></label>
      </div>
      <div class="channel-secret-row">
        <label class="field"><span class="field-label">密钥值 <span class="field-opt">可选 · 存入 Windows 凭据库，不写进工作区</span></span>
          <div class="channel-secret-input"><input class="text-input" type="password" id="channel-secret-value" autocomplete="new-password" spellcheck="false" maxlength="2048" placeholder="粘贴 API Key 后点右侧按钮；同名环境变量优先"><button type="button" class="btn btn-secondary btn-sm" data-channel-action="secret-save">保存密钥</button></div></label>
      </div>
      <div class="channel-caps-editor">${caps}</div>
      <div id="channel-editor-error" class="form-alert" role="alert" hidden></div>
      <div id="channel-test-slot">${channelsUI.testError ? `<div class="form-alert" role="alert">${icon("alert-circle")}<span>${esc(channelsUI.testError)}</span></div>` : renderChannelTestRows(channelsUI.testResult)}</div>
    </form>`;
  }

  function channelEditorFooter() {
    const busy = channelsUI.testing || channelsUI.saving;
    return `<button type="button" class="btn btn-secondary" data-action="close-modal"${channelsUI.saving ? " disabled" : ""}>取消</button>
      <button type="button" class="btn btn-secondary" data-channel-action="test-editor"${busy ? " disabled" : ""}>${channelsUI.testing ? '<span class="spinner"></span>正在测试…' : "测试连接"}</button>
      <button type="submit" form="channel-editor-form" class="btn btn-primary"${busy ? " disabled" : ""}>${channelsUI.saving ? "保存中…" : "保存渠道"}</button>`;
  }

  function paintChannelEditor() {
    const panel = $("#modal-root .modal-panel");
    if (!panel || !channelsUI.editor) return;
    const body = $(".modal-body", panel);
    const footer = $(".modal-footer", panel);
    if (body) body.innerHTML = channelEditorBody();
    if (footer) footer.innerHTML = channelEditorFooter();
    panel.dataset.dirty = "true";
  }

  function openChannelEditor(index = null, presetId = null) {
    if (channelsUI.saving) return;
    let draft;
    if (index != null && channelsUI.view?.channels?.[index]) {
      draft = ensureCapDrafts(channelConfigOnly(channelsUI.view.channels[index]));
    } else {
      draft = newChannelDraft(presetId || "custom");
    }
    channelsUI.editor = { index, draft };
    channelsUI.testResult = null;
    channelsUI.testError = "";
    openModal({
      eyebrow: "MODEL CHANNEL", title: index == null ? "添加模型渠道" : "编辑模型渠道",
      desc: "一个渠道可同时提供多种能力；调用时按渠道列表顺序优先使用，失败可自动降级。密钥只保存变量名或存入 Windows 凭据库。",
      size: "lg",
      body: channelEditorBody(),
      footer: channelEditorFooter(),
    });
  }

  function captureChannelEditor() {
    const form = $("#channel-editor-form");
    const editor = channelsUI.editor;
    if (!form || !editor) return;
    const val = (name) => { const el = form.elements.namedItem(name); return el ? el.value : undefined; };
    const num = (name) => {
      const el = form.elements.namedItem(name);
      if (!el) return null;
      const raw = String(el.value ?? "").trim();
      if (!raw) return null;
      const n = Number(raw);
      return Number.isFinite(n) ? n : null;
    };
    const d = editor.draft;
    const idInput = form.elements.namedItem("id_display");
    d.id = String(idInput ? idInput.value : val("channel_id") ?? d.id).trim();
    d.name = String(val("name") ?? "").trim();
    d.enabled = Boolean(form.elements.namedItem("enabled")?.checked);
    d.base_url = String(val("base_url") ?? "").trim();
    d.api_key_env = String(val("api_key_env") ?? "").trim();
    d.timeout_secs = num("timeout_secs") || 120;
    for (const cap of ["llm", "image", "video", "speech"]) {
      const toggle = form.querySelector(`[data-channel-cap-toggle="${cap}"]`);
      const c = { ...(d[cap] || channelDefaults(cap)), enabled: Boolean(toggle?.checked) };
      if (cap === "llm") {
        c.model = String(val("llm.model") ?? "").trim();
        c.context_tokens = num("llm.context_tokens");
        c.max_output_tokens = num("llm.max_output_tokens");
        const temp = num("llm.temperature");
        c.temperature = temp == null ? 0.6 : temp;
        c.reasoning_effort = String(val("llm.reasoning_effort") || "").trim();
        c.send_temperature = Boolean(form.elements.namedItem("llm.send_temperature")?.checked);
        c.timeout_secs = num("llm.timeout_secs");
        c.base_url = String(val("llm.base_url") ?? "").trim();
        c.api_key_env = String(val("llm.api_key_env") ?? "").trim();
      } else if (cap === "image") {
        c.protocol = String(val("image.protocol") || c.protocol || "openai_images");
        c.model = String(val("image.model") ?? "").trim();
        c.size = String(val("image.size") ?? "").trim().toLowerCase();
        c.timeout_secs = num("image.timeout_secs");
        c.base_url = String(val("image.base_url") ?? "").trim();
        c.api_key_env = String(val("image.api_key_env") ?? "").trim();
      } else if (cap === "video") {
        c.protocol = String(val("video.protocol") || c.protocol || "openai_videos");
        c.model = String(val("video.model") ?? "").trim();
        c.seconds = num("video.seconds") || 4;
        c.size = String(val("video.size") ?? "").trim().toLowerCase();
        c.timeout_secs = num("video.timeout_secs");
        c.base_url = String(val("video.base_url") ?? "").trim();
        c.api_key_env = String(val("video.api_key_env") ?? "").trim();
      } else {
        c.protocol = String(val("speech.protocol") || c.protocol || "openai");
        c.model = String(val("speech.model") ?? "").trim();
        c.voice = String(val("speech.voice") ?? "").trim();
        c.rate = num("speech.rate");
        if (c.rate == null) c.rate = 0;
        c.timeout_secs = num("speech.timeout_secs");
        c.base_url = String(val("speech.base_url") ?? "").trim();
        c.api_key_env = String(val("speech.api_key_env") ?? "").trim();
      }
      d[cap] = c;
    }
    editor.draft = d;
  }

  function channelPayloadFromDraft(d) {
    const out = {
      id: d.id, name: d.name, enabled: Boolean(d.enabled), base_url: d.base_url,
      api_key_env: d.api_key_env, timeout_secs: Number(d.timeout_secs) || 120,
    };
    let enabled = 0;
    for (const cap of ["llm", "image", "video", "speech"]) {
      const c = d[cap];
      if (!c?.enabled) continue;
      enabled += 1;
      if (c.timeout_secs == null) delete c.timeout_secs;
      if (!c.base_url) delete c.base_url;
      if (!c.api_key_env) delete c.api_key_env;
      if (cap === "llm") {
        if (c.context_tokens == null) delete c.context_tokens;
        if (c.max_output_tokens == null) delete c.max_output_tokens;
        if (!c.reasoning_effort) delete c.reasoning_effort;
      }
      if (cap === "speech" && !c.voice) delete c.voice;
      out[cap] = { ...c, enabled: true };
    }
    return enabled ? out : null;
  }

  function editorError(message) {
    const slot = $("#channel-editor-error");
    if (!slot) return toast(message, "error");
    slot.innerHTML = `${icon("alert-circle")}<span>${esc(message)}</span>`;
    slot.hidden = false;
    slot.scrollIntoView({ block: "nearest" });
  }

  async function saveChannelEditor() {
    if (!channelsUI.editor || channelsUI.saving || channelsUI.testing) return;
    captureChannelEditor();
    const payload = channelPayloadFromDraft(channelsUI.editor.draft);
    if (!payload) return editorError("请至少启用一种能力（大模型 / 生图 / 生视频 / 语音合成）。");
    if (!/^[A-Za-z0-9_-]{1,48}$/.test(payload.id)) return editorError("渠道 ID 只能包含字母、数字、短横线与下划线。");
    const list = channelConfigs();
    const editor = channelsUI.editor;
    if (editor.index == null) list.push(payload);
    else list[editor.index] = payload;
    channelsUI.saving = true;
    const currentPanel = $("#modal-root");
    channelsUI.editor = editor;
    try {
      const view = await api("/api/channels", { method: "PUT", body: { channels: list, fallback: channelsUI.view?.fallback !== false } });
      channelsUI.view = view;
      settingsUI.channels = view;
      channelsUI.editor = null;
      channelsUI.testResult = null;
      channelsUI.testError = "";
      // Clear the busy flag before re-rendering so the freshly rendered
      // channel card actions are not left disabled.
      channelsUI.saving = false;
      if (currentPanel && currentPanel.childElementCount) closeModal();
      toast(editor.index == null ? "渠道已添加。" : "渠道已更新。", "success");
      if (typeof refreshSettingsQuiet === "function") void refreshSettingsQuiet();
      if (STATE.route.view === "settings") render();
    } catch (error) {
      channelsUI.saving = false;
      editorError(error?.message || String(error));
      return;
    }
  }

  async function testChannelEditor() {
    if (!channelsUI.editor || channelsUI.testing || channelsUI.saving) return;
    captureChannelEditor();
    const payload = channelPayloadFromDraft(channelsUI.editor.draft);
    if (!payload) return editorError("请至少启用一种能力再测试。");
    channelsUI.testing = true;
    channelsUI.testResult = null;
    channelsUI.testError = "";
    paintChannelEditor();
    try {
      channelsUI.testResult = await api("/api/channels/test", { method: "POST", body: payload });
      toast(channelsUI.testResult.ok ? "渠道测试通过。" : "渠道测试未全部通过，请查看结果。", channelsUI.testResult.ok ? "success" : "warning");
    } catch (error) {
      channelsUI.testError = error?.message || String(error);
    } finally {
      channelsUI.testing = false;
      paintChannelEditor();
    }
  }

  async function saveChannelSecretFromEditor() {
    const form = $("#channel-editor-form");
    if (!form) return;
    const name = String(form.elements.namedItem("api_key_env")?.value || "").trim();
    const input = $("#channel-secret-value");
    const value = String(input?.value || "").trim();
    if (!/^[A-Za-z_][A-Za-z0-9_]{0,127}$/.test(name)) return editorError("请先填写有效的密钥环境变量名（字母、数字、下划线，以字母或下划线开头）。");
    if (!value) return editorError("请先粘贴要保存的密钥值。");
    captureChannelEditor();
    try {
      await api(`/api/secrets/${encodeURIComponent(name)}`, { method: "PUT", body: { value } });
      if (input) input.value = "";
      toast(`密钥已存入 Windows 凭据库，立即生效（${name}）。`, "success", "已保存密钥");
      await loadChannelsQuiet();
    } catch (error) {
      editorError(error?.message || String(error));
    }
  }

  async function loadChannelsQuiet() {
    try {
      const view = await api("/api/channels");
      channelsUI.view = view;
      settingsUI.channels = view;
      channelsUI.testResult = null; // presence changed; re-test if needed
    } catch (_) { /* keep previous state */ }
  }

  async function testChannelAt(index) {
    const channel = channelsUI.view?.channels?.[index];
    if (!channel || channelsUI.saving) return;
    const payload = channelConfigOnly(channel);
    toast(`正在测试「${channel.name || channel.id}」…`, "info");
    try {
      channelsUI.testResults[channel.id] = await api("/api/channels/test", { method: "POST", body: payload });
      const result = channelsUI.testResults[channel.id];
      toast(result.ok ? `「${channel.name || channel.id}」测试通过。` : `「${channel.name || channel.id}」测试未全部通过。`, result.ok ? "success" : "warning");
    } catch (error) {
      channelsUI.testResults[channel.id] = { llm: null, ok: false, detail: error?.message || String(error) };
      toast(error?.message || String(error), "error");
    }
    if (STATE.route.view === "settings" && settingsUI.tab === "channels") render();
  }

  async function moveChannel(index, delta) {
    const list = channelConfigs();
    const target = index + delta;
    if (target < 0 || target >= list.length) return;
    [list[index], list[target]] = [list[target], list[index]];
    await putChannels(list, channelsUI.view?.fallback !== false, delta < 0 ? "已上移渠道，调用优先级已更新。" : "已下移渠道，调用优先级已更新。");
  }

  async function toggleChannelAt(index) {
    const list = channelConfigs();
    if (!list[index]) return;
    const name = list[index].name || list[index].id;
    list[index].enabled = !list[index].enabled;
    await putChannels(list, channelsUI.view?.fallback !== false, list[index].enabled ? `已启用「${name}」。` : `已停用「${name}」。`);
  }

  async function deleteChannelAt(index) {
    const list = channelConfigs();
    const name = list[index]?.name || list[index]?.id || "这个渠道";
    if (!window.confirm(`移除渠道「${name}」？\n只会删除这条本地配置，不会注销或删除服务商账号。`)) return;
    list.splice(index, 1);
    await putChannels(list, channelsUI.view?.fallback !== false, `已移除「${name}」。`);
  }

  document.addEventListener("click", (event) => {
    const button = event.target.closest?.("[data-channel-action]");
    if (!button) return;
    const { channelAction, index, preset } = button.dataset;
    if (channelAction === "add") openChannelEditor(null);
    else if (channelAction === "retry") { channelsUI.error = ""; channelsUI.view = null; void loadChannels(); }
    else if (channelAction === "edit") openChannelEditor(Number(index));
    else if (channelAction === "up") void moveChannel(Number(index), -1);
    else if (channelAction === "down") void moveChannel(Number(index), 1);
    else if (channelAction === "toggle") void toggleChannelAt(Number(index));
    else if (channelAction === "delete") void deleteChannelAt(Number(index));
    else if (channelAction === "test") void testChannelAt(Number(index));
    else if (channelAction === "test-editor") void testChannelEditor();
    else if (channelAction === "secret-save") void saveChannelSecretFromEditor();
    else if (channelAction === "preset" && channelsUI.editor) {
      captureChannelEditor();
      const chosen = CHANNEL_PRESETS[preset];
      if (!chosen) return;
      applyPresetToDraft(channelsUI.editor.draft, chosen);
      channelsUI.testResult = null;
      channelsUI.testError = "";
      paintChannelEditor();
    }
  });

  document.addEventListener("change", (event) => {
    const fallback = event.target.closest?.("[data-channel-fallback]");
    if (fallback) {
      void putChannels(channelConfigs(), Boolean(fallback.checked), fallback.checked ? "已开启自动降级。" : "已关闭自动降级。");
      return;
    }
    const capToggle = event.target.closest?.("[data-channel-cap-toggle]");
    if (capToggle && channelsUI.editor) {
      captureChannelEditor();
      paintChannelEditor();
    }
  });

  document.addEventListener("input", (event) => {
    if (event.target.closest?.("#channel-editor-form")) {
      if (channelsUI.editor && !channelsUI.testing) captureChannelEditor();
    }
  });

  document.addEventListener("submit", (event) => {
    const form = event.target;
    // Use getAttribute: a form control named `id` would shadow `form.id`.
    if (!form || form.getAttribute?.("id") !== "channel-editor-form") return;
    event.preventDefault();
    event.stopPropagation();
    void saveChannelEditor();
  }, true);

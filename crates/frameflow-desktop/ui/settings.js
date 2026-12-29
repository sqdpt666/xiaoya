  // Settings are saved one section at a time. Keep drafts out of persistent browser storage.
  const settingsUI = {
    saved: null, drafts: {}, loading: false, loadError: "", saving: "", jump: "", tab: "channels", channels: null,
    text: "清晨六点，海边的第一班渡轮准时靠岸。今天，我们从这里出发。",
    preview: null, previewing: false, previewError: "", diagnosing: false, voiceJob: null, jobBusy: false, jobNotice: "", jobReply: "",
    savedVoices: {},
    // Script-model connection/tool probe: result of the last user-triggered
    // test of the draft values, never auto-saved and never persisted.
    probe: null, probing: false, probeSeq: 0,
  };
  const settingsTabs = [
    { id: "channels", label: "模型渠道", icon: "plug" },
    { id: "ai", label: "脚本写作", icon: "pen" },
    { id: "tts", label: "配音", icon: "audio" },
    { id: "generation", label: "生成与工具", icon: "aperture" },
    { id: "integrations", label: "渠道与数据源", icon: "link" },
    { id: "workspace", label: "本机工作区", icon: "folder" },
    { id: "engine", label: "视频工具与字体", icon: "terminal" },
    { id: "about", label: "关于与更新", icon: "info" },
  ];
  const settingsTitles = {
    channels: "模型渠道", ai: "脚本写作", tts: "配音", generation: "生成与工具",
    integrations: "渠道与数据源", workspace: "本机工作区", engine: "视频工具与字体", about: "关于与更新",
  };
  const settingsProviders = {
    ai: { builtin: "离线提纲（不调用模型）", openai: "模型渠道（自动降级）", cli: "本机写作工具" },
    tts: { volc: "豆包语音（渠道）", system: "Windows 系统语音 · 离线", jianying: "剪映配音 · 实验性（消耗剪映积分）", openai: "在线配音（渠道）", cli: "本机配音工具", silence: "不配音 · 预览画面" },
  };

  function settingsSection(section) {
    return settingsUI.saved[section === "engine" ? "video" : section];
  }

  function settingsSavedValue(section, key) {
    const value = settingsSection(section)[key] ?? "";
    return typeof value === "number" ? Number(value.toFixed(5)) : value;
  }

  function settingsValue(section, key) {
    return settingsUI.drafts[section]?.[key] ?? settingsSavedValue(section, key);
  }

  function acceptSettings(saved) {
    settingsUI.saved = saved;
    const { provider, voice } = saved.tts;
    // Only remember confirmed choices, in memory. Never carry voice IDs across sources.
    if (["system", "openai", "volc", "jianying"].includes(provider)) settingsUI.savedVoices[provider] = voice || "";
  }

  function settingsInput(section, key, label, attrs = "", placeholder = "", options = []) {
    const id = `settings-${section}-${key}`;
    const list = options.length ? `<datalist id="${id}-choices">${options.map((v) => `<option value="${esc(v)}"></option>`).join("")}</datalist>` : "";
    return `<div class="field"><label class="field-label" for="${id}">${esc(label)}</label>
      <input class="text-input" name="${key}" id="${id}" ${attrs} value="${esc(settingsValue(section, key))}" placeholder="${esc(placeholder)}"${list ? ` list="${id}-choices"` : ""}>${list}</div>`;
  }

  function settingsProvider(section) {
    const configured = settingsSection(section).cli?.configured;
    const current = settingsValue(section, "provider");
    if (section === "tts") {
      const speech = (settingsUI.channels?.channels || []).find((channel) => channel.enabled && channel.speech && channel.speech.enabled);
      if (speech) {
        const saved = settingsSection("tts").provider;
        const engine = speech.speech.protocol === "volc" ? "volc" : "openai";
        const channelValue = ["openai", "volc"].includes(saved) ? saved : engine;
        const inChannelMode = current === "openai" || current === "volc";
        const rows = [
          ["channel", channelValue, "模型渠道（自动降级）", inChannelMode],
          ["system", "system", "Windows 系统语音 · 离线", current === "system"],
          ["jianying", "jianying", "剪映配音 · 实验性（消耗剪映积分）", current === "jianying"],
          ["cli", "cli", "本机配音工具", current === "cli"],
          ["silence", "silence", "不配音 · 预览画面", current === "silence"],
        ];
        const choices = rows.map(([key, value, label, selected]) => {
          const missing = value === "cli" && !configured;
          return `<option value="${value}"${selected ? " selected" : ""}${missing ? " disabled" : ""}>${label}${missing ? "（需先在本机配置）" : ""}</option>`;
        }).join("");
        const known = inChannelMode || ["system", "jianying", "cli", "silence"].includes(current);
        return `<div class="field"><label class="field-label" for="settings-tts-provider">语音来源</label>
          <div class="select-wrap"><select class="select-input" required name="provider" id="settings-tts-provider">${known ? choices : `<option value="" selected disabled>请选择语音来源</option>${choices}`}</select>${icon("chevron-down", "select-chevron")}</div></div>`;
      }
    }
    const choices = Object.entries(settingsProviders[section]).map(([value, label]) => {
      const missing = value === "cli" && !configured;
      return `<option value="${value}"${current === value ? " selected" : ""}${missing ? " disabled" : ""}>${label}${missing ? "（需先在本机配置）" : ""}</option>`;
    });
    if (!Object.hasOwn(settingsProviders[section], current)) choices.unshift(`<option value="" selected disabled>${section === 'ai' ? '请选择写作方式' : '请选择语音来源'}</option>`);
    return `<div class="field"><label class="field-label" for="settings-${section}-provider">${section === "ai" ? "脚本生成方式" : "语音来源"}</label>
      <div class="select-wrap"><select class="select-input" required name="provider" id="settings-${section}-provider">${choices.join("")}</select>${icon("chevron-down", "select-chevron")}</div></div>`;
  }

  function settingsApiFields(section) {
    const ai = section === "ai";
    const saved = settingsSection(section);
    const known = settingsValue(section, "api_key_env") === saved.api_key_env;
    const models = ai ? ["gpt-4.1-mini", "gpt-4.1", "gpt-4o-mini"] : ["gpt-4o-mini-tts", "tts-1", "tts-1-hd"];
    return `${settingsInput(section, "model", "模型名称", "required", models[0], models)}
      <details class="settings-extra"${!known || !saved.key_present || !settingsValue(section, 'base_url') || saved.provider !== 'openai' ? ' open' : ''}><summary>服务地址与密钥</summary><div class="settings-fields">
      <div>${settingsInput(section, "base_url", "服务地址", 'type="url" required pattern="https?://[^?#@]+" title="使用 HTTPS 或本机回环 HTTP 地址，不含凭据、查询参数或片段"', "https://api.openai.com/v1")}
        <p class="field-hint">只填写可信服务的 HTTPS 地址。本机服务可用 HTTP。</p></div>
      <div>${settingsInput(section, "api_key_env", "密钥环境变量名", 'required pattern="[A-Z_][A-Z0-9_]*" title="只填大写字母、数字或下划线组成的变量名，不能以数字开头"', "OPENAI_API_KEY")}
        <p class="field-hint"><span data-key-status${known ? "" : " hidden"}>${saved.key_present ? "已找到密钥，尚未联网验证。" : "未找到密钥。"}</span>只填变量名；可在下方粘贴密钥存入 Windows 凭据库（立即生效），或设置同名环境变量。</p>
        <div class="settings-secret-row"><input class="text-input" type="password" id="settings-${section}-secret" data-settings-secret autocomplete="new-password" spellcheck="false" maxlength="2048" placeholder="粘贴 API Key（不会显示，不写进配置）"><button type="button" class="btn btn-secondary btn-sm" data-action="settings-secret-save" data-section="${section}">保存密钥</button><button type="button" class="btn btn-ghost btn-sm" data-action="settings-secret-clear" data-section="${section}">清除已存密钥</button></div></div></div></details>`;
  }

  function settingsChannelSummaryCard(kind) {
    const view = settingsUI.channels;
    const channels = view?.channels || [];
    const order = kind === "llm" ? (view?.llm_order || []) : (view?.speech_order || []);
    const label = kind === "llm" ? "大模型" : "语音合成";
    const chips = channels.filter((channel) => channel[kind]).map((channel) => {
      const status = channel[`${kind}_status`] || {};
      return `<span class="channel-cap-chip is-${status.ready ? "ready" : "warn"}"><i></i>${esc(channel.name || channel.id)}${status.ready ? "" : ` · ${esc(status.configured ? "未找到密钥" : "待补齐")}`}</span>`;
    }).join("");
    const hasDeclared = channels.some((channel) => channel[kind]);
    const hint = !hasDeclared
      ? `还没有配置${label}渠道，请先到「模型渠道」添加并启用。`
      : order.length
        ? `调用顺序：${order.join(" → ")}${view?.fallback ? "（失败时自动降级）" : "（自动降级已关闭）"}`
        : `已声明${label}能力，但没有启用的渠道。`;
    return `<div class="channel-mode-card">
      <div class="channel-mode-head"><strong>${icon(kind === "llm" ? "plug" : "audio")}${label}渠道</strong>
        <button type="button" class="btn btn-secondary btn-sm" data-action="settings-tab" data-tab="channels">管理模型渠道${icon("arrow-right")}</button></div>
      <p class="field-hint">${esc(hint)}</p>
      ${chips ? `<div class="channel-caps">${chips}</div>` : ""}
    </div>`;
  }

  function settingsModelFields(section) {
    const provider = settingsValue(section, "provider");
    const timeout = settingsInput(section, "timeout_secs", "请求超时（秒）", 'type="number" required min="1" max="3600"');
    let fields = "";
    if (section === "ai") {
      if (provider === "builtin") return `<p class="settings-hint">小芽会先列出提纲，你可以在项目里接着写。想直接生成完整脚本，请把脚本写作改为「模型渠道」或「本机写作工具」。内置提纲是离线模板，不是语言模型，也不能用于 AI 策略生成。</p>`;
      if (provider === "cli") {
        return `<p class="settings-hint">使用本机已配置的工具。本机写作工具不能用于 AI 策略生成（AI 策略需要支持工具调用的大模型渠道）。</p>
          <div class="field"><label class="field-label" for="settings-ai-extra_instructions">写作偏好 <span class="field-opt">选填</span></label>
          <textarea class="text-area" name="extra_instructions" id="settings-ai-extra_instructions" rows="3" placeholder="例如：用短句，先说结论，再给两个例子。">${esc(settingsValue("ai", "extra_instructions"))}</textarea></div>`;
      }
      return `${settingsChannelSummaryCard("llm")}<p class="settings-hint">模型名称、上下文窗口、最大输出、温度、思考强度与密钥都在「模型渠道」中按渠道保存；这里只保留写作偏好。修改渠道后，下一次生成、预审与委托立即生效。</p>
        <div class="field"><label class="field-label" for="settings-ai-extra_instructions">写作偏好 <span class="field-opt">选填</span></label>
        <textarea class="text-area" name="extra_instructions" id="settings-ai-extra_instructions" rows="3" placeholder="例如：用短句，先说结论，再给两个例子。">${esc(settingsValue("ai", "extra_instructions"))}</textarea></div>${settingsAiProbeHtml()}`;
    }
    const speechChannels = (settingsUI.channels?.channels || []).filter((channel) => channel.speech);
    if (provider === "system") {
      const voices = settingsSection("tts").system_voices || [];
      fields += `<div>${settingsInput("tts", "voice", "本机音色", "", "留空使用系统默认语音", voices)}
        <p class="field-hint">${voices.length ? `检测到 ${voices.length} 个系统音色。清空后可重新选择或使用系统默认语音。` : "未检测到可用的 Windows 系统语音，请安装语音包后重新检测。"}</p></div>
        <div class="field-grid">${settingsInput("tts", "rate", "语速（−10 至 10）", 'type="number" required min="-10" max="10"')}${timeout}</div>`;
    } else if (provider === "jianying") {
      const allowed = settingsSection("integrations").jianying_allow_write_tools;
      fields = `<div class="safety-callout">${icon("sparkles")}<div><strong>由剪映桌面助手完成配音</strong><p>小芽新建独立草稿，把整篇口播交给剪映做文本朗读，再导出音频给小芽使用。每次重新生成约需 10–60 秒，可能消耗剪映积分。请保留剪映客户端已登录，勿在剪映中切换到其他草稿。</p></div></div>
        <div>${settingsInput("tts", "voice", "音色偏好（选填）", "", "例如：温柔女声；留空由剪映自动挑选")}
        <p class="field-hint">不是完整音色库：只把偏好交给剪映助手，实际采用的音色与是否可用以剪映回执为准。${allowed ? "" : "当前未允许剪映写入，生成会失败；请在「渠道与数据源」开启写入。"}</p></div>`;
    } else if (provider === "silence") {
      fields = `<p class="settings-hint">仅用于预演画面和字幕，成片没有人声。</p>`;
    } else if (speechChannels.length) {
      fields += `${settingsChannelSummaryCard("speech")}<p class="settings-hint">语音的模型、音色、语速与密钥在「模型渠道」的语音合成能力中配置；修改渠道后，下一次试听或制作立即生效。</p>`;
    } else if (provider === "openai") {
      const voices = ["alloy", "nova", "coral", "ash", "echo", "fable", "onyx", "sage", "shimmer", "verse"];
      fields += `${settingsApiFields("tts")}<div class="field-grid">${settingsInput("tts", "voice", "音色 ID", "required", "选择或输入音色", voices)}${timeout}</div>
        <p class="settings-hint">还没有语音合成渠道：在这里保存后会创建「默认渠道」的语音能力。请填写服务商支持的音色 ID，试听和制作可能计费。</p>`;
    } else if (provider === "volc") {
      const saved = settingsSection("tts");
      const defaults = saved.volc_defaults || {};
      const known = settingsValue("tts", "api_key_env") === saved.api_key_env;
      fields = `<div>${settingsInput("tts", "api_key_env", "密钥环境变量名", 'required pattern="[A-Z_][A-Z0-9_]*" title="大写字母、数字或下划线组成的变量名"', "VOLC_TTS_API_KEY")}
          <p class="field-hint"><span data-key-status${known && saved.provider === 'volc' ? "" : " hidden"}>${saved.key_present ? "已找到豆包密钥，尚未联网验证。" : "未找到豆包密钥。"}</span>${defaults.legacy_available ? "可沿用本机已有的豆包配置。" : ""}只填变量名，勿粘贴密钥。</p></div>
        <div class="field-grid">${settingsInput("tts", "model", "资源 ID（2.0 / 3.0）", "required", defaults.resource_id || "seed-tts-3.0")}${settingsInput("tts", "voice", "豆包音色 ID", "required", defaults.speaker || "zh_female_vv_uranus_bigtts")}</div>
        <div class="field-grid">${settingsInput("tts", "rate", "语速（−5 至 10）", 'type="number" required min="-5" max="10"')}${timeout}</div>
        <p class="field-hint">0 为原速，每调一格改变 10%。试听和制作会将文案发给豆包，可能计费。</p>`;
    }
    return `${fields}<details class="settings-extra"><summary>分镜时长与停顿</summary><div class="field-grid">${settingsInput("tts", "min_scene_secs", "每个镜头至少（秒）", 'type="number" required min="0.5" max="30" step="any"')}
      ${settingsInput("tts", "trailing_silence_ms", "镜头末尾停顿（毫秒）", 'type="number" required min="0" max="5000"')}</div>
      <div class="field-grid">${settingsInput("tts", "partner_voice", "提问角色音色（选填）", "", "仅用于标记为由提问角色讲述的分镜；填当前配音渠道支持的音色名，留空则与主讲相同")}</div></details>`;
  }

  function settingsEngineFields() {
    return `<p class="settings-hint">填写本机文件的绝对路径。清空并保存可恢复自动探测。</p>
      ${settingsUI.saved.engine_warning ? `<p class="form-alert">${esc(settingsUI.saved.engine_warning)}</p>` : ""}
      ${settingsInput("engine", "ffmpeg_path", "FFmpeg", "", "自动探测 ffmpeg")}
      ${settingsInput("engine", "ffprobe_path", "FFprobe", "", "自动探测 ffprobe")}
      <div class="field-grid">${settingsInput("engine", "font_regular", "中文常规字体", "", "自动探测")}${settingsInput("engine", "font_bold", "中文粗体", "", "自动探测")}</div>`;
  }

  function settingsIntegrationFields() {
    const integrations = settingsSection("integrations");
    const tikhubStatus = STATE.summary?.tikhub;
    const tikhubKey = tikhubStatus?.configured ? "已检测到 Key" : "尚未检测到 Key";
    const switches = [
      ["douyin_enabled", "启用抖音官方 CLI", "开启后可在「抖音账号」扫码登录并读取自己的作品；不使用任何第三方付费数据源。"],
      ["jianying_enabled", "启用剪映 MCP（可选剪辑入口）", "默认关闭。开启后才会启动或连接剪映 MCP；关闭时内置本地渲染与配音制作不受影响。"],
      ["external_bridge_enabled", `启用外部发布桥（可选，已配置 ${integrations.external_bridge_accounts || 0} 个账号路由）`, "默认关闭。仅在使用兼容的外部发布程序时开启；内置工作流不依赖它。"],
      ["interest_card_enabled", "启用兴趣卡 CLI（可选）", "关闭后仅停用兴趣卡入口，视频项目仍可正常制作。"],
      ["tikhub_enabled", "启用 TikHub（可选付费数据源）", `默认关闭；即使配置了 Key 也不会自动调用。当前${tikhubKey}。开启后查询仍优先命中本地缓存。`],
    ];
    const sources = [
      ["builtin", "内置离线选题池（默认，免费，无网络）"],
      ["rss", "RSS / Atom 自选订阅源（免费，无需 Key）"],
      ["tikhub", "TikHub 抖音热榜（可选，可能计费）"],
    ];
    const currentSource = settingsValue("integrations", "research_source") || "builtin";
    const sourceOptions = sources.map(([value, label]) => `<option value="${value}"${currentSource === value ? " selected" : ""}>${esc(label)}</option>`).join("");
    return `<p class="settings-hint">核心成片由本机 FFmpeg 与内置渲染器完成，不依赖剪映或付费数据源；以下外部渠道均可独立开关。</p>` +
      `<div class="field"><label class="field-label" for="settings-integrations-research_source">热点 / 选题数据源</label>
        <div class="select-wrap"><select class="select-input" name="research_source" id="settings-integrations-research_source">${sourceOptions}</select>${icon("chevron-down", "select-chevron")}</div>
        <p class="field-hint">TikHub 只是其中一个数据源；默认离线选题零成本，RSS 读取公开标题作为未核实线索。</p></div>` +
      settingsInput("integrations", "research_rss_url", "RSS / Atom 地址（仅选择 RSS 时使用）", 'type="url" placeholder="例如 https://export.arxiv.org/rss/cs.AI"') +
      `<p class="field-hint">请自行选择有权使用的官方/授权订阅源（例如实验室、期刊或 arXiv）。可用 <code>{query}</code> 表示搜索词；不填占位符则直接读取固定订阅源。聚合结果只作线索，写稿前需打开原文核对。</p>` +
      switches.map(([name, label, text]) => `<label class="settings-switch"><input type="checkbox" name="${name}"${settingsValue("integrations", name) ? " checked" : ""}>
      <span><strong>${esc(label)}</strong><small>${esc(text)}</small></span></label>`).join("") +
      `<label class="settings-switch"><input type="checkbox" name="jianying_allow_write_tools"${settingsValue("integrations", "jianying_allow_write_tools") ? " checked" : ""}><span><strong>允许剪映配音写入</strong><small>仅在剪映已启用时生效。开启后可由小芽创建配音草稿、提交剪映文本朗读并导出音频，可能消耗积分，不会自动发布。</small></span></label>
      <p class="settings-hint">当前 MCP ${settingsUI.saved.remote_publish_allowed ? "允许" : "禁止"}远程发布。桌面应用里的逐账号确认不受此开关影响。</p>`;
  }

  function settingsPreviewHint() {
    if (settingsUI.saving === "tts") return "正在保存配音设置…";
    if (settingsUI.drafts.tts) return "配音有改动，保存后再试听。";
    const provider = settingsUI.saved.tts.provider;
    if (provider === "silence") return "选择一种语音并保存，就可以试听。";
    if (provider === "jianying") return settingsUI.saved.integrations?.jianying_allow_write_tools
      ? "点击将创建剪映草稿并导出人声；可能消耗剪映积分，实际音色以剪映为准。"
      : "需先允许剪映写入（应用连接）；本按钮不会自动改权限。";
    if (!settingsUI.saved.tts_ready) return "配音尚未就绪，请先检查配置。";
    if (settingsUI.saved.engine_warning) return "试听需要视频工具，请先点「检查与修复」。";
    if (!settingsUI.text.trim()) return "请先填写试听文案。";
    if (provider === "system") return "使用已保存的系统语音。";
    return settingsUI.saved.tts.provider === "jianying" ? "试听会把文案交给剪映助手，创建配音草稿并导出音频。" : "试听会把文案交给已保存的配音服务，可能计费。";
  }

  function settingsPreviewDisabled() {
    return settingsUI.previewing || settingsUI.saving === "tts" || !!settingsUI.drafts.tts ||
      !settingsUI.saved.tts_ready || !!settingsUI.saved.engine_warning || settingsUI.saved.tts.provider === "silence" || !settingsUI.text.trim();
  }

  // The native task is the source of truth, not this widget. Only ids listed
  // in the current connector receipt become selectable options.
  function settingsVoiceJob() {
    const job = settingsUI.voiceJob; if (!job) return "";
    const s = job.job || {}; const busy = settingsUI.jobBusy;
    const stage = s.stage;
    let actions = "";
    if (stage === "needs_switch" && !busy) {
      actions = `<div class="settings-job-actions"><button type="button" class="btn btn-dark btn-sm" data-action="voice-choice" data-value="confirm">切换草稿并继续配音</button><button type="button" class="btn btn-secondary btn-sm" data-action="voice-choice" data-value="cancel" data-switch-cancel>暂不切换</button></div>`;
    } else if (stage === "needs_export_open" && !busy) {
      actions = `<div class="settings-job-request"><strong>原配音已完成，需要重新打开原工程</strong>
        <p>${esc(s.message || "剪映当前没有打开这个原工程。小芽可以重新打开它并继续取回原导出，不会重新生成或消耗配音。")}</p>
        <p class="field-hint">如果剪映当前停在别的草稿，打开原工程会按剪映原有保存流程关闭当前草稿；请先保存未提交的编辑。</p>
        <div class="settings-job-actions"><button type="button" class="btn btn-dark btn-sm" data-action="voice-choice" data-value="confirm">打开原工程并继续导出</button></div></div>`;
    } else if (stage === "needs_reply" && !busy) {
      actions = `<div class="settings-job-request"><strong>剪映助手需要你回答</strong>
        <blockquote>${esc(s.reply?.text || s.message || "")}</blockquote>
        <div class="field"><label class="field-label" for="voice-job-reply">你的答复（音色或风格要求）</label>
          <input class="text-input" id="voice-job-reply" maxlength="500" placeholder="例如：自然男声、温柔女声" value="${esc(settingsUI.jobReply || "")}"></div>
        <p class="field-hint">这里只向原剪映会话说明你的偏好，不保证实际音色；助手可能继续询问或生成新音轨，具体以真实回执为准，不会新建草稿。</p>
        <div class="settings-job-actions"><button type="button" class="btn btn-dark btn-sm" data-action="voice-choice" data-value="reply">继续原任务并发送答复</button></div></div>`;
    } else if (stage === "needs_confirmation" && !busy && (s.interactions || []).some(item => item.can_confirm)) {
      const items = (s.interactions || []).filter(item => item.can_confirm);
      for (const item of items) {
        if (item.kind === "script") {
          const options = (item.voices || []).map(v => `<option value="${esc(v.value)}"${v.value === item.selected_voice ? " selected" : ""}>${esc(v.label)}</option>`).join("");
          actions += `<div class="settings-job-request"><strong>请确认剪映的口播稿${item.voices?.length ? "和音色" : ""}</strong>
            ${item.title ? `<p>${esc(item.title)}</p>` : ""}${item.text ? `<blockquote>${esc(item.text)}</blockquote>` : ""}
            ${options ? `<div class="field"><label class="field-label" for="voice-job-option">剪映提供的音色候选</label><select class="select-input" id="voice-job-option">${options}</select></div>` : `<p class="field-hint">剪映没有给出可选音色；确认表示沿用其建议。</p>`}
            <div class="settings-job-actions"><button type="button" class="btn btn-dark btn-sm" data-action="voice-choice" data-value="confirm">确认并继续原任务</button>${s.task_id ? `<button type="button" class="btn btn-secondary btn-sm" data-action="voice-choice" data-value="cancel">停止原任务</button>` : ""}</div></div>`;
        } else if (item.kind === "commerce") {
          actions += `<div class="settings-job-request"><strong>请确认本次剪映积分消耗</strong>${item.description ? `<p>${esc(item.description)}</p>` : ""}
            ${item.amount ? `<p><b>本次积分：${esc(item.amount)}</b>${item.original_amount ? `（原${esc(item.original_amount)}）` : ""}${item.balance ? ` · ${esc(item.balance)}` : ""}</p>` : ""}
            <p class="field-hint">只确认本次回执列出的操作；不会购买会员或充值。</p>
            <div class="settings-job-actions"><button type="button" class="btn btn-dark btn-sm" data-action="voice-choice" data-value="confirm">同意本次消耗并继续</button>${s.task_id ? `<button type="button" class="btn btn-secondary btn-sm" data-action="voice-choice" data-value="cancel" data-charge-decline>暂不确认</button><button type="button" class="btn btn-secondary btn-sm" data-action="voice-choice" data-value="cancel">停止原任务</button>` : ""}</div></div>`;
        } else if (item.kind === "questions") {
          for (const q of item.questions || []) {
            const options = (q.options || []).map(o => `<option value="${esc(o.value)}">${esc(o.label || o.value)}</option>`).join("");
            if (options) actions += `<div class="settings-job-request"><strong>剪映需要确认：${esc(q.title || item.title || "")}</strong>
              <div class="field"><label class="field-label" for="voice-job-option">选择你的答案</label><select class="select-input" id="voice-job-option">${options}</select></div>
              <div class="settings-job-actions"><button type="button" class="btn btn-dark btn-sm" data-action="voice-choice" data-value="confirm">提交所选答案</button>${s.task_id ? `<button type="button" class="btn btn-secondary btn-sm" data-action="voice-choice" data-value="cancel">停止原任务</button>` : ""}</div></div>`;
          }
        }
      }
    } else if ((stage === "running" || stage === "needs_switch" || stage === "starting" || stage === "accepted" || (stage === "failed" && s.status === "completed" && s.task_id) || (stage === "needs_confirmation" && !(s.interactions || []).some(item => item.can_confirm))) && !busy) {
      actions = `<div class="settings-job-actions"><button type="button" class="btn btn-secondary btn-sm" data-action="voice-job-advance">继续查询</button></div>`;
    }
    const kindLabel = { starting: "请求中", running: "剪映处理中", accepted: "待导出", needs_switch: "等待确认切换", needs_confirmation: "等待你的确认", needs_reply: "等待你的回答", needs_export_open: "等待打开原工程", completed: "试听已就绪", failed: "未能完成", cancelled: "已取消" }[stage] || stage;
    const displayText = job.kind === "scene" ? "正式制作分镜" : "试听";
    return `<section class="settings-job" data-voice-job="${esc(job.job_id)}" aria-live="polite"><div class="settings-job-head"><strong>${esc(displayText)} · ${esc(kindLabel)}</strong>${busy ? '<span class="field-hint">正在等待剪映回执…</span>' : ""}</div>
      ${s.message ? `<p class="field-hint">${esc(s.message)}</p>` : ""}
      ${s.project_id && stage === "needs_switch" ? `<p class="field-hint">小芽已准备新草稿；确认只切换一次。剪映可能按原有保存流程保存或关闭当前草稿，不能保证完全保持未保存的编辑。若有任务正在编辑，请等它结束或先在剪映保存。</p>` : ""}
      ${actions}
      ${settingsUI.jobNotice ? `<p class="form-alert" role="alert">${esc(settingsUI.jobNotice)}</p>` : ""}
      ${stage === "completed" && job.preview?.audio_url === "/api/settings/tts/preview.wav" ? `<p class="field-hint">${esc(job.preview.voice)} · ${esc(job.preview.seconds_text)}</p><audio controls aria-label="试听剪映配音" src="${esc(mediaUrl(job.preview.audio_url))}?v=${encodeURIComponent(job.job_id)}"></audio>` : ""}
    </section>`;
  }

  function updateSettingsVoiceJob() {
    const slot = $("#settings-voice-job"); if (!slot) return;
    slot.innerHTML = settingsVoiceJob();
    const preview = $('[data-action="settings-preview"]'); if (preview) preview.disabled = settingsPreviewDisabled() || settingsUI.jobBusy;
    const player = $("audio", slot);
    if (player) { player.addEventListener("error", () => toast("无法播放本次剪映音频。请重新查询原任务。", "error")); player.play().catch(() => {}); }
  }

  async function refreshSettingsVoiceJob() {
    try {
      const result = await api("/api/settings/tts/jobs");
      settingsUI.voiceJob = result.job || null;
    } catch (_) { settingsUI.voiceJob = null; }
    updateSettingsVoiceJob();
  }

  async function advanceSettingsVoiceJob() {
    const job = settingsUI.voiceJob; if (!job || settingsUI.jobBusy) return;
    settingsUI.jobBusy = true; settingsUI.jobNotice = ""; updateSettingsVoiceJob();
    try {
      settingsUI.voiceJob = await api(`/api/settings/tts/jobs/${encodeURIComponent(job.job_id)}/advance`, { method: "POST" });
    } catch (error) { settingsUI.jobNotice = error.message; }
    settingsUI.jobBusy = false; updateSettingsVoiceJob();
  }

  async function decideSettingsVoiceJob(button) {
    const job = settingsUI.voiceJob; if (!job || settingsUI.jobBusy) return;
    const choice = button.dataset.value;
    const option = job.job?.stage === "needs_reply" ? ($("#voice-job-reply")?.value || "").trim() : ($("#voice-job-option")?.value || null);
    const cancelSwitch = choice === "cancel" && (button.hasAttribute("data-switch-cancel") || button.hasAttribute("data-charge-decline"));
    if (choice === "reply" && !option) { settingsUI.jobNotice = "请先填写要发送给剪映助手的音色或风格要求。"; updateSettingsVoiceJob(); return; }
    const confirmText = job.job?.stage === "needs_export_open" ? "确认由小芽重新打开原配音工程并继续原导出？如果剪映当前打开其他草稿，会按剪映原有保存流程关闭它；不会重新生成配音。" : choice === "reply" ? "确认把这条答复继续发送给原剪映会话？可能开始生成配音并产生积分消耗，具体以剪映回执为准。" : choice === "confirm" ? "确认将这个选择回传到剪映原任务并继续？可能产生积分消耗，具体以剪映回执为准。" : "确认取消这条剪映原任务？已产生的效果或积分不退，取消后以剪映最终停止回执为准。";
    if (!cancelSwitch && !window.confirm(confirmText)) return;
    if (choice === "reply") settingsUI.jobReply = option;
    settingsUI.jobBusy = true; settingsUI.jobNotice = ""; updateSettingsVoiceJob();
    try {
      settingsUI.voiceJob = await api(`/api/settings/tts/jobs/${encodeURIComponent(job.job_id)}/decision`, { method: "POST", body: { choice, ...(option ? { option } : {}) } });
    } catch (error) { settingsUI.jobNotice = error.message; }
    settingsUI.jobBusy = false; updateSettingsVoiceJob();
  }

  function settingsAudition() {
    const { text, preview, previewError, previewing } = settingsUI;
    return `<div class="settings-audition" id="settings-audition">
      <div class="field-label-row"><label class="field-label" for="settings-sample">${icon("audio")}试听文案</label><span id="settings-count">${text.length} / 200</span></div>
      <textarea class="text-area" id="settings-sample" maxlength="200" rows="2"${previewing ? " disabled" : ""}>${esc(text)}</textarea>
      <div class="settings-listen"><p id="settings-preview-hint">${settingsPreviewHint()}</p>
        <button class="btn btn-dark btn-sm" type="button" data-action="settings-preview"${settingsPreviewDisabled() ? " disabled" : ""}>${previewing ? '<span class="spinner"></span>剪映配音中…' : `${icon("play")}${settingsUI.saved.tts.provider === "jianying" ? "让剪映生成并试听" : "试听当前配音"}`}</button></div>
      <div id="settings-audio-result" aria-live="polite">${previewError ? `<p class="form-alert">${esc(previewError)}</p>` : ""}
        ${preview ? `<p class="field-hint">${esc(preview.voice || settingsProviders.tts[preview.provider])} · ${esc(preview.seconds_text)}</p>
          <audio controls aria-label="试听配音" src="${mediaUrl('/api/settings/tts/preview.wav')}?v=${preview.version}"></audio>` : ""}</div>
      ${settingsUI.saved?.tts?.provider === "jianying" ? `<div id="settings-voice-job">${settingsVoiceJob()}</div>` : ""}
    </div>`;
  }

  function settingsForm(section) {
    const model = section === "ai" || section === "tts";
    const dirty = !!settingsUI.drafts[section];
    const saving = settingsUI.saving === section;
    const ready = settingsUI.saved[`${section}_ready`];
    const provider = settingsSection(section).provider;
    const test = ["builtin", "silence"].includes(provider);
    const label = { builtin: "离线提纲", silence: "无声", openai: "模型渠道", volc: "豆包语音", cli: "已找到工具", system: "已找到音色", jianying: "剪映配音" }[provider] || "已设置";
    const badge = model ? `<span class="status-badge status-${!ready ? "error" : test ? "warning" : "ready"}" data-saved-badge${dirty ? " hidden" : ""}>${ready ? label : "待配置"}</span>` : "";
    const fields = model ? `${settingsProvider(section)}<div class="settings-fields" data-provider-fields>${settingsModelFields(section)}</div>`
      : section === "engine" ? settingsEngineFields() : settingsIntegrationFields();
    return `<section class="panel settings-panel" id="settings-${section}" tabindex="-1">
      <div class="panel-head"><h2 class="panel-title">${settingsTitles[section]}</h2>${badge}</div>
      <form data-settings="${section}" autocomplete="off">
        <fieldset class="panel-body settings-fields"${saving || (section === "tts" && settingsUI.previewing) ? " disabled" : ""}>
          ${model && !ready ? `<div class="form-alert" data-saved-alert${dirty ? ' hidden' : ''}>${esc(settingsUI.saved[`${section}_detail`])}</div>` : ""}${fields}
          <div class="form-alert" role="alert" data-settings-error hidden></div>
          <div class="settings-buttons"><span role="status" data-settings-status>${dirty ? "有未保存的改动" : ""}</span>
            <button type="button" class="btn btn-ghost btn-sm" data-action="settings-revert"${dirty ? "" : " hidden"}>撤销</button>
            <button type="submit" class="btn btn-primary btn-sm"${dirty && !settingsUI.saving && !(section === "tts" && settingsUI.previewing) ? "" : " disabled"}>${saving ? "保存中…" : `保存${settingsTitles[section]}`}</button></div>
        </fieldset>
      </form>${section === "tts" ? settingsAudition() : ""}</section>`;
  }

  function renderWorkspaceSettings() {
    const ws = STATE.summary?.workspace || {};
    const name = ws.name || "我的视频工作室";
    const root = ws.root || "";
    const accountCount = (STATE.summary?.accounts || []).length;
    return `<section class="panel settings-panel" id="settings-workspace" tabindex="-1">
      <div class="panel-head"><div><span class="panel-kicker">LOCAL WORKSPACE</span><h2 class="panel-title">本机工作区</h2></div></div>
      <div class="panel-body settings-fields">
        <p class="settings-hint">${icon("folder")}<span><strong>本机工作区</strong>是这台电脑上保存项目、素材、知识库、抖音账号资料和模型渠道配置的文件夹。无需注册或登录云账号即可使用，数据保存在你本机。</span></p>
        <div class="workspace-info-card">
          <div class="workspace-info-row"><span>当前工作区</span><strong>${esc(name)}</strong></div>
          <div class="workspace-info-row"><span>本机路径</span><code>${esc(root || "未读取到路径")}</code></div>
          <div class="workspace-info-row"><span>工作区内的账号</span><strong>${accountCount ? `${accountCount} 个抖音账号资料` : "还没有抖音账号"}</strong></div>
          <div class="workspace-info-row"><span>版本</span><strong>小芽 ${esc(STATE.summary?.product?.version || "")}</strong></div>
        </div>
        <div class="workspace-actions">
          <button type="button" class="btn btn-primary btn-sm" data-action="choose-workspace">${icon("folder")}更换工作区…</button>
          <a class="btn btn-secondary btn-sm" href="#/accounts">${icon("douyin")}管理抖音账号</a>
        </div>
        <p class="field-hint">更换工作区会打开并重启应用，切换到另一个文件夹里的项目与配置；原工作区数据不会被删除。</p>
        <div class="workspace-note">
          <strong>工作区和账号是什么关系？</strong>
          <p>工作区是本机资料仓库，抖音账号是保存在其中的身份资料，两者不是一一绑定关系：一个工作区可以保存多个抖音账号，项目、素材和知识库还可以按账号划分适用范围。切换或扫码登录另一个抖音账号不会切换工作区；只有更换工作区才会更换整套资料。</p>
          <p>所以工作区入口放在设置里统一管理，账号继续在「抖音」页扫码绑定或切换即可。</p>
        </div>
        <p class="settings-path">${icon("folder")}<span>配置文件 · <code>${esc(settingsUI.saved?.config_path || "")}</code></span></p>
      </div>
    </section>`;
  }

  function renderSettings() {
    if (!settingsUI.saved && !settingsUI.loading && !settingsUI.loadError) loadSettings();
    const route = parseRoute();
    if (route.view === "settings" && route.tab && settingsTabs.some((item) => item.id === route.tab)) settingsUI.tab = route.tab;
    const tab = settingsTabs.some((item) => item.id === settingsUI.tab) ? settingsUI.tab : "channels";
    settingsUI.tab = tab;
    const header = `<div class="page-head"><div class="page-head-copy">
      <h1 class="page-title">设置</h1><p class="page-desc">模型渠道、脚本与配音、工具与工作区都在这里管理。</p></div>
      <div class="page-actions"><button type="button" class="btn btn-secondary" data-action="health-details">${icon("shield")}检查与修复</button></div></div>`;
    const nav = `<nav class="settings-nav" aria-label="设置分类">${settingsTabs.map((item) => `<button type="button" class="settings-nav-item${item.id === tab ? " is-active" : ""}" data-action="settings-tab" data-tab="${item.id}"${item.id === tab ? ' aria-current="page"' : ""}>${icon(item.icon)}<span>${esc(item.label)}</span></button>`).join("")}</nav>`;
    const shell = (content, loading = false) => `${header}<div class="settings-layout">${nav}<div class="settings-content" id="settings-content" tabindex="-1">${loading ? `<div class="state-card" role="status"><span class="spinner spinner-lg"></span>${esc(content)}</div>` : content}</div></div>`;
    if (settingsUI.loadError) return shell(`<div class="form-alert" role="alert">${esc(settingsUI.loadError)}<button type="button" class="btn btn-secondary btn-sm" data-action="settings-reload">重新读取</button></div>`);
    if (!settingsUI.saved) return shell("正在读取本机配置…", true);
    let content = "";
    switch (tab) {
      case "channels": content = renderChannelsTab(); break;
      case "ai": content = settingsForm("ai"); break;
      case "tts": content = settingsForm("tts"); break;
      case "generation": content = renderCapabilities(); break;
      case "integrations": content = settingsForm("integrations"); break;
      case "workspace": content = renderWorkspaceSettings(); break;
      case "engine": content = settingsForm("engine"); break;
      case "about": content = renderUpdatePanel(); break;
      default: content = renderChannelsTab();
    }
    return shell(content);
  }

  document.addEventListener('invalid', event => {
    if (event.target.closest('form[data-settings]')) {
      for (let node = event.target.parentElement; node; node = node.parentElement) {
        if (node.matches('details.settings-extra')) node.open = true;
      }
    }
  }, true);

  function jumpToSettings() {
    if (!settingsUI.jump) return;
    const section = settingsUI.jump;
    settingsUI.jump = "";
    const tab = settingsTabs.some((item) => item.id === section) ? section : "channels";
    if (settingsUI.tab !== tab) {
      settingsUI.tab = tab;
      const target = `#/settings/${tab}`;
      if (location.hash !== target) history.replaceState(null, "", target);
      render();
    }
    const target = $(`#settings-${tab}`);
    if (!target) return;
    target.focus({ preventScroll: true });
    target.scrollIntoView({ block: "start" });
  }

  /// Refresh both config views without the loading spinner (used after
  /// channel edits because they may auto-switch the AI/TTS mode).
  async function refreshSettingsQuiet() {
    try {
      const [saved, view] = await Promise.all([api("/api/settings"), api("/api/channels")]);
      if (saved?.ai && saved.tts) acceptSettings(saved);
      if (view) { settingsUI.channels = view; channelsUI.view = view; }
      if (STATE.route.view === "settings") render();
    } catch (_) { /* the visible save already succeeded; next open refreshes */ }
  }

  async function loadSettings() {
    if (settingsUI.loading) return;
    settingsUI.loading = true;
    settingsUI.loadError = "";
    let saved = null;
    try {
      const [settingsResult, channelsResult] = await Promise.allSettled([api("/api/settings"), api("/api/channels")]);
      if (settingsResult.status !== "fulfilled") throw settingsResult.reason;
      saved = settingsResult.value;
      if (!saved?.ai || !saved.tts || !saved.video || !saved.integrations) throw new Error("未能读取完整的工作区配置。");
      if (channelsResult.status === "fulfilled") {
        settingsUI.channels = channelsResult.value;
        channelsUI.view = channelsResult.value;
        channelsUI.error = "";
      } else {
        settingsUI.channels = null;
        channelsUI.view = null;
        channelsUI.error = channelsResult.reason?.message || String(channelsResult.reason);
      }
      acceptSettings(saved);
      settingsUI.probe = null;
      settingsUI.probing = false;
      settingsUI.probeSeq = (settingsUI.probeSeq || 0) + 1;
      settingsUI.preview = null;
      settingsUI.previewError = "";
      settingsUI.jobNotice = "";
    } catch (error) {
      settingsUI.loadError = error.message;
    } finally {
      settingsUI.loading = false;
      if (STATE.route.view === "settings") {
        render();
        jumpToSettings();
        if (saved?.tts?.provider === "jianying") void refreshSettingsVoiceJob();
      }
    }
  }

  window.addEventListener("hashchange", () => {
    const route = parseRoute();
    if (route.view !== "settings") settingsUI.jump = "";
    else if (route.tab && settingsTabs.some((item) => item.id === route.tab)) settingsUI.tab = route.tab;
    settingsUI.loadError = "";
    if (!settingsUI.saving && !settingsUI.previewing) settingsUI.saved = null;
  });

  function updateSettingsButtons() {
    $$("form[data-settings]").forEach((form) => {
      const section = form.dataset.settings;
      const dirty = !!settingsUI.drafts[section];
      const badge = $("[data-saved-badge]", form.parentElement);
      if (badge) badge.hidden = dirty;
      const savedAlert = $('[data-saved-alert]', form);
      if (savedAlert) savedAlert.hidden = dirty;
      $("[data-settings-status]", form).textContent = settingsUI.saving === section ? "" : dirty ? "有未保存的改动" : "";
      $("[data-action=settings-revert]", form).hidden = !dirty;
      $("[type=submit]", form).disabled = !dirty || !!settingsUI.saving || (section === "tts" && settingsUI.previewing);
    });
    const preview = $('[data-action="settings-preview"]');
    if (preview) {
      preview.disabled = settingsPreviewDisabled();
      $("#settings-preview-hint").textContent = settingsPreviewHint();
    }
  }

  function editSettings(event) {
    const input = event.target;
    if (input.id === "settings-sample") {
      settingsUI.text = input.value;
      $("#settings-count").textContent = `${input.value.length} / 200`;
    } else {
      const form = input.closest("form[data-settings]");
      if (!form || !input.name) return;
      const section = form.dataset.settings;
      // Editing any script-model field invalidates a previous probe result
      // (and any probe still in flight, via the sequence number).
      if (section === "ai") {
        const hadProbe = Boolean(settingsUI.probe || settingsUI.probing);
        settingsUI.probe = null;
        settingsUI.probing = false;
        settingsUI.probeSeq = (settingsUI.probeSeq || 0) + 1;
        if (hadProbe) refreshAiProbe();
      }
      const saved = settingsSection(section);
      const draft = settingsUI.drafts[section] || {};
      const value = input.type === "checkbox" ? input.checked : input.value;
      const normalized = input.type === "checkbox" ? value : input.type === "number" ? input.valueAsNumber : value.trim();
      if (settingsSavedValue(section, input.name) === normalized) delete draft[input.name];
      else draft[input.name] = value;
      if (input.name === "provider") {
        const shared = section === "ai" ? ["provider", "extra_instructions"] : ["provider", "trailing_silence_ms", "min_scene_secs", "timeout_secs", "partner_voice"];
        for (const key of Object.keys(draft)) if (!shared.includes(key)) delete draft[key];
        if (value === "builtin") delete draft.extra_instructions;
        if (value === "silence" || value === "cli") delete draft.timeout_secs;
        if (section === "tts" && value === "jianying") draft.voice = "自动选择";
        // Voice IDs belong to a provider; never pass an API voice on to the local CLI.
        if (section === "tts" && value !== saved.provider) {
          const previous = settingsUI.savedVoices[value];
          if (value === "volc") {
            const defaults = saved.volc_defaults || {};
            draft.model = defaults.resource_id || "seed-tts-3.0";
            draft.voice = defaults.speaker || "zh_female_vv_uranus_bigtts";
            draft.api_key_env = "VOLC_TTS_API_KEY";
            draft.rate = 0;
          } else if (value === "openai") {
            draft.voice = previous || "alloy";
            if (saved.provider === "volc") { draft.model = "tts-1"; draft.api_key_env = "OPENAI_API_KEY"; draft.base_url = "https://api.openai.com/v1"; }
          } else if (value === "system") {
            draft.voice = saved.system_voices?.includes(previous) ? previous : "";
          }
        }
      }
      if (Object.keys(draft).length) settingsUI.drafts[section] = draft;
      else delete settingsUI.drafts[section];
      if (input.name === "provider" || (section === "ai" && ["reasoning_effort", "send_temperature"].includes(input.name))) {
        const fields = $("[data-provider-fields]", form);
        const expanded = $('details', fields)?.open;
        fields.innerHTML = settingsModelFields(section);
        if (input.name !== 'provider') {
          if ($('details', fields)) $('details', fields).open = !!expanded;
          form.elements.namedItem(input.name)?.focus({preventScroll:true});
        }
      }
      if (input.name === "api_key_env") $("[data-key-status]", form).hidden = value !== saved.api_key_env;
      $("[data-settings-error]", form).hidden = true;
      if (section !== "tts") return updateSettingsButtons();
    }
    settingsUI.preview = null;
    settingsUI.previewError = "";
    $("#settings-audio-result").replaceChildren();
    updateSettingsButtons();
  }

  document.addEventListener("input", (event) => {
    if (!event.target.matches('select, [type="checkbox"]')) editSettings(event);
  });
  document.addEventListener("change", (event) => {
    if (event.target.matches('select, [type="checkbox"]')) editSettings(event);
  });

  // Only submit visible fields that actually changed, never the whole settings view.
  function settingsPatch(form) {
    const section = form.dataset.settings;
    const saved = settingsSection(section);
    const draft = settingsUI.drafts[section];
    const changes = {};
    for (const input of form.elements) {
      const switchingVoice = input.name === "voice" && draft.provider;
      if (!input.name || (!switchingVoice && !Object.hasOwn(draft, input.name))) continue;
      const value = input.type === "checkbox" ? input.checked : input.type === "number" ? input.valueAsNumber : input.value.trim();
      if (switchingVoice || value !== (saved[input.name] ?? "")) changes[input.name] = value;
    }
    return { [section === "engine" ? "video" : section]: changes };
  }

  document.addEventListener("submit", async (event) => {
    const form = event.target;
    const section = form.dataset.settings;
    if (!section) return;
    event.preventDefault();
    if (settingsUI.saving || !settingsUI.drafts[section] || (section === "tts" && settingsUI.previewing)) return;
    if (settingsUI.diagnosing || settingsUI.loading) return toast("正在更新本机状态，请稍后再保存。");
    const body = settingsPatch(form);
    settingsUI.saving = section;
    $("fieldset", form).disabled = true;
    $("[type=submit]", form).textContent = "保存中…";
    updateSettingsButtons();
    try {
      acceptSettings(await api("/api/settings", { method: "PUT", body }));
      delete settingsUI.drafts[section];
      settingsUI.saving = "";
      const panel = $(`#settings-${section}`);
      if (panel) {
        panel.outerHTML = settingsForm(section);
        updateSettingsButtons();
      }
      if (section === "ai" || section === "tts") void refreshSettingsQuiet();
      const title = `${settingsTitles[section]}设置已保存`;
      if (settingsUI.saved[`${section}_ready`] === false) toast(settingsUI.saved[`${section}_detail`], "warning", title);
      else toast(`${title}。`, "success");
      // Keep focus in other settings forms and don't stop active audio on core refresh.
      lastCheck = 0;
      loadCore().then(() => {
        if (STATE.route.view === "overview") render();
      }).catch((error) => toast(error.message, "warning", "设置已保存，诊断刷新失败"));
    } catch (error) {
      settingsUI.saving = "";
      const current = $(`form[data-settings="${section}"]`);
      if (!current) return toast(error.message, "error", "未能保存设置");
      $("fieldset", current).disabled = false;
      $("[type=submit]", current).textContent = `保存${settingsTitles[section]}`;
      const alert = $("[data-settings-error]", current);
      alert.textContent = error.message;
      alert.hidden = false;
      updateSettingsButtons();
    }
  });

  async function auditionSettings() {
    if (settingsPreviewDisabled()) return;
    if (settingsUI.diagnosing || settingsUI.loading) return toast("正在更新本机状态，请稍后再试听。");
    settingsUI.previewing = true;
    settingsUI.preview = null;
    settingsUI.previewError = "";
    settingsUI.jobNotice = "";
    $("#settings-audition").outerHTML = settingsAudition();
    $("#settings-tts fieldset").disabled = true;
    const viaJob = settingsUI.saved.tts.provider === "jianying";
    try {
      if (viaJob) {
        settingsUI.jobBusy = true;
        settingsUI.voiceJob = { job_id: "starting", kind: "preview", job: { stage: "starting", message: "正在创建剪映配音草稿并提交原任务，可能消耗积分。请稍候…" } };
        updateSettingsVoiceJob();
        settingsUI.voiceJob = await api("/api/settings/tts/jobs", { method: "POST", body: { text: settingsUI.text.trim(), allow_jianying_write: true } });
        if (settingsUI.voiceJob.job?.stage === "cancelled") settingsUI.jobNotice = settingsUI.voiceJob.job.message || "本次未切换草稿，原草稿没有改动。";
        return;
      }
      const result = await api("/api/settings/tts/preview", { method: "POST", body: { text: settingsUI.text.trim() } });
      if (result?.audio_url !== "/api/settings/tts/preview.wav") throw new Error("服务未返回有效的本机试听音频。");
      settingsUI.preview = { ...result, version: Date.now() };
    } catch (error) {
      if (viaJob) settingsUI.jobNotice = error.message;
      else settingsUI.previewError = error.message;
    } finally {
      settingsUI.previewing = false;
      settingsUI.jobBusy = false;
      const panel = $("#settings-audition");
      if (panel) {
        $("#settings-tts fieldset").disabled = false;
        const player = $("#settings-audio-result audio");
        if (player) {
          player.addEventListener("error", () => toast("无法播放试听音频，请重新合成。", "error"));
          player.play().catch(() => {}); // Autoplay may be blocked; native controls remain available.
        }
        updateSettingsVoiceJob();
      }
    }
  }

  function diagnosticRows(checks) {
    const labels = { ffmpeg: '视频合成', fonts: '中文字幕', ai: '脚本写作', tts: '配音', douyin: '抖音账号', jianying: '剪映连接', workspace: '本地文件' };
    const ranks = { error: 0, auth_required: 1, warning: 2, ready: 4 };
    const rows = [...checks].sort((a,b) => (ranks[a.status] ?? 3) - (ranks[b.status] ?? 3));
    return rows.map((check) => {
      const label = labels[check.id] || check.label;
      const action = check.status === "auth_required" ? "扫码登录"
        : ({ ai: "查看设置建议", tts: check.status === 'warning' ? '启用系统配音' : '检查并修复', jianying: "检查连接", douyin: "检查授权", fonts: '自动查找字体', ffmpeg: '自动查找工具', workspace: '修复文件夹' })[check.id] || "尝试修复";
      const fix = check.status === "ready" ? "" : `<button type="button" class="btn btn-secondary btn-sm" data-action="fix-check" data-id="${esc(check.id)}" aria-label="${esc(label)}：${action}">${action}</button>`;
      const hint = check.status === 'warning' ? ({ai:'当前只生成基础提纲。需要完整脚本时，可改用 AI 写作。', tts:'当前只预览画面和字幕。启用系统配音后，会保存为默认配音。'})[check.id] : '';
      return `<div class="diagnostic-row">${checkItem({...check,label,detail:hint || check.detail})}${fix}</div>`;
    }).join("") || `<p class="settings-hint">还没有诊断信息，请重新检测。</p>`;
  }

  function openDiagnostics() {
    const checks = STATE.summary?.integrations || [];
    openModal({
      eyebrow: "小芽", title: "检查与修复", size: "lg",
      desc: "需要处理的项目排在前面。检查连接或登录抖音都不会发布作品。",
      body: `<div id="diagnostics"><div role="status" id="diagnostic-result"></div><div id="diagnostic-rows">${diagnosticRows(checks)}</div></div>`,
      footer: `<button class="btn btn-secondary" type="button" data-action="diagnostic-refresh">${icon("refresh")}重新检测</button>
        <button class="btn btn-primary" type="button" data-action="close-modal">关闭</button>`,
    });
  }

  function diagnosticResult(result) {
    const { message, outcome, section, login } = result;
    const success = outcome === "fixed";
    const title = success ? "检查完成" : outcome === "needs_input" ? "需要你确认" : "需要手动处理";
    const go = !login && Object.hasOwn(settingsTitles, section) ? `<button type="button" class="btn btn-secondary btn-sm" data-action="diagnostic-settings" data-section="${esc(section)}">前往${esc(settingsTitles[section])}${icon("arrow-right")}</button>` : "";
    let qr = "";
    if (login?.step === "begin") {
      const data = login.payload?.data?.qr_image_url;
      qr = typeof data === "string" && /^data:image\/png;base64,[a-zA-Z0-9+/]+=*$/.test(data)
        ? `<img class="diagnostic-qr" src="${esc(data)}" alt="抖音登录二维码">`
        : `<p>未获取到二维码。如果已登录，请在「抖音账号」里同步当前账号。</p>`;
      qr += `<div class="diagnostic-buttons"><button type="button" class="btn btn-primary btn-sm" data-action="diagnostic-login">我已完成扫码</button>
        <button type="button" class="btn btn-secondary btn-sm" data-action="fix-check" data-id="douyin">重新获取二维码</button></div>`;
    }
    return `<div class="diagnostic-feedback${success ? " is-success" : ""}"><strong>${title}</strong><p>${esc(message)}</p>${go}${qr}</div>`;
  }

  async function runDiagnostic(action, id) {
    if (settingsUI.diagnosing || settingsUI.saving || settingsUI.previewing || settingsUI.loading) {
      toast("上一步操作还在进行，请稍后再试。");
      return;
    }
    if (!$("#diagnostics")) openDiagnostics();
    const output = $("#diagnostic-result");
    const prior = $(".diagnostic-feedback", output)?.outerHTML || "";
    const login = action === "diagnostic-login";
    const fix = action === "fix-check";
    const progress = login ? "正在核对登录状态…" : fix ? "正在检查并尝试修复…" : "正在重新检测…";
    settingsUI.diagnosing = true;
    const buttons = $$('#modal-root [data-action]:not([data-action="close-modal"])');
    buttons.forEach((button) => { button.disabled = true; });
    output.innerHTML = `<p class="settings-hint"><span class="spinner"></span>${progress}</p>`;
    output.closest(".modal-body").scrollTop = 0;
    try {
      let result;
      if (login) {
        const data = await api("/api/accounts/douyin/login/complete", { method: "POST" });
        if (data?.login?.data?.logged_in !== true) throw new Error("尚未确认登录，请先用抖音 App 扫码并确认授权。");
        result = { outcome: "fixed", message: "已登录抖音。请在「抖音账号」里同步资料，发布权限需单独确认。" };
      } else if (fix) {
        result = await api("/api/doctor/fix", { method: "POST", body: { id } });
      }
      const report = result?.doctor || await api("/api/doctor");
      healthGeneration++;
      lastCheck = Date.now();
      if (STATE.summary) STATE.summary.integrations = report.checks;
      updateChrome();
      if (STATE.route.view === "overview") render();
      if (output.isConnected) {
        output.innerHTML = result ? diagnosticResult(result) : `<p class="form-note">${icon("check-circle")}检测完成 · ${esc(healthSummary(report.checks).text)}</p>`;
        $("#diagnostic-rows").innerHTML = diagnosticRows(report.checks);
      } else if (result) {
        toast(result.message, result.outcome === "fixed" ? "success" : "info");
      }
      if (STATE.route.view === "settings" && (!fix || result.outcome === "fixed")) await loadSettings();
    } catch (error) {
      if (output.isConnected) {
        output.innerHTML = `${login ? prior : ""}<p class="form-alert" role="alert">${esc(error.message)}</p>`;
      } else toast(error.message, "error");
    } finally {
      settingsUI.diagnosing = false;
      buttons.forEach((button) => { button.disabled = false; });
    }
  }

  // In-app secret entry for the AI / OpenAI-compatible TTS providers. Values
  // go straight to the OS credential vault and are never put in the form's
  // settings payload, config file or page state.
  async function saveSettingsSecret(button) {
    const form = button.closest("form");
    if (!form) return;
    const name = String(form.elements.api_key_env?.value || "").trim();
    const input = form.querySelector("[data-settings-secret]");
    const value = String(input?.value || "").trim();
    if (!/^[A-Za-z_][A-Za-z0-9_]{0,127}$/.test(name)) {
      toast("请先填写有效的密钥环境变量名。", "error", "无法保存密钥");
      form.elements.api_key_env?.focus();
      return;
    }
    if (!value) {
      toast("请先粘贴要保存的密钥值。", "error", "无法保存密钥");
      input?.focus();
      return;
    }
    try {
      await api(`/api/secrets/${encodeURIComponent(name)}`, { method: "PUT", body: { value } });
      if (input) input.value = "";
      const status = form.querySelector("[data-key-status]");
      if (status) { status.hidden = false; status.textContent = "已找到密钥，尚未联网验证。"; }
      toast(`密钥已存入 Windows 凭据库，立即生效（${name}）。`, "success", "已保存密钥");
    } catch (error) {
      toast(error.message || String(error), "error", "保存密钥失败");
    }
  }
  async function clearSettingsSecret(button) {
    const form = button.closest("form");
    const name = String(form?.elements?.api_key_env?.value || "").trim();
    if (!/^[A-Za-z_][A-Za-z0-9_]{0,127}$/.test(name)) {
      toast("请先填写有效的密钥环境变量名。", "error", "无法清除密钥");
      return;
    }
    try {
      const result = await api(`/api/secrets/${encodeURIComponent(name)}`, { method: "DELETE" });
      toast(result?.present ? "已清除内置凭据；同名环境变量仍然存在并会优先使用。" : "已清除内置凭据。", "success", "已清除密钥");
    } catch (error) {
      toast(error.message || String(error), "error", "清除密钥失败");
    }
  }

  // ------------------------------------------------------------------
  // Script-model probe (设置 → 脚本写作 → 测试连接与工具调用).
  // Sends at most two tiny requests (chat + tool call) with the current form
  // values, saves nothing, never echoes the key. Only runs on an explicit click.
  // ------------------------------------------------------------------
  const settingsProbeMeta = {
    connected_tools: { cls: "ok", title: "连接成功 · 支持工具调用" },
    connected_no_tools: { cls: "warn", title: "连接成功 · 未通过工具调用探测" },
    not_openai: { cls: "warn", title: "当前不是 OpenAI 兼容模型" },
    missing_key: { cls: "fail", title: "未找到密钥" },
    invalid_config: { cls: "fail", title: "配置不完整或有误" },
    unauthorized: { cls: "fail", title: "鉴权失败（401 / 403）" },
    not_found: { cls: "fail", title: "地址或模型不存在（404）" },
    rate_limited: { cls: "fail", title: "限流或额度不足（429）" },
    timeout: { cls: "fail", title: "请求超时" },
    unreachable: { cls: "fail", title: "无法连接到服务" },
    invalid_response: { cls: "fail", title: "响应格式不符合预期" },
    http_error: { cls: "fail", title: "服务返回错误" },
    error: { cls: "fail", title: "测试失败" },
  };

  function renderAiProbeResult(result) {
    if (!result) return "";
    const meta = settingsProbeMeta[result.status] || { cls: "fail", title: String(result.status || "测试结果") };
    const metaBits = [];
    if (result.latency_ms) metaBits.push(`用时 ${Math.round(Number(result.latency_ms))} 毫秒`);
    if (result.model) metaBits.push(`模型 ${esc(result.model)}`);
    const parts = [];
    if (result.chat_ok) {
      parts.push(`<li class="is-ok"><strong>写脚本 / AI 预审（对话）：可用</strong><span>${result.reply_preview ? `模型回复：“${esc(result.reply_preview)}”` : "模型已正常返回响应。"}</span></li>`);
      const toolsOk = !!result.tools_ok;
      parts.push(`<li class="${toolsOk ? "is-ok" : "is-warn"}"><strong>AI 策略生成（工具调用）：${toolsOk ? "可用" : "未通过探测"}</strong><span>${esc(result.tools_detail || "模型没有发起工具调用。")}</span></li>`);
    } else if (result.tools_status && result.tools_status !== "skipped" && result.tools_detail) {
      parts.push(`<li class="is-warn"><strong>工具调用探测</strong><span>${esc(result.tools_detail)}</span></li>`);
    }
    return `<div class="ai-probe-result is-${meta.cls}" role="status" data-ai-probe-result>
      <div class="ai-probe-result-head"><strong>${esc(meta.title)}</strong>${metaBits.map((bit) => `<small>${bit}</small>`).join("")}</div>
      ${result.detail ? `<p>${esc(result.detail)}</p>` : ""}
      ${parts.length ? `<ul>${parts.join("")}</ul>` : ""}
    </div>`;
  }

  function settingsAiProbeHtml() {
    const probing = settingsUI.probing;
    return `<div class="ai-probe" data-ai-probe>
      <div class="ai-probe-head">
        <div class="ai-probe-copy"><strong>${icon("sparkles")}测试连接与工具调用</strong><span class="field-hint">可以用当前表单里的值先测（不必先保存）；测试不会保存任何设置，也不会显示密钥。</span></div>
        <button type="button" class="btn btn-secondary btn-sm" data-action="settings-ai-test"${probing ? " disabled" : ""}>${probing ? '<span class="spinner"></span>正在测试模型…' : "测试连接与工具调用"}</button>
      </div>
      <p class="field-hint">点击后会真实调用所选模型服务，可能产生极小费用：先发一条“只回复 OK”的对话，再检查模型能否主动发起工具调用（AI 策略生成需要）。请先保存密钥，或设置同名环境变量。</p>
      ${probing ? '<p class="field-hint" role="status"><span class="spinner"></span>正在请求模型服务，请稍候…</p>' : ""}
      ${renderAiProbeResult(settingsUI.probe)}
    </div>`;
  }

  function refreshAiProbe() {
    const form = $('form[data-settings="ai"]');
    const slot = form && $("[data-ai-probe]", form);
    if (slot) slot.outerHTML = settingsAiProbeHtml();
  }

  async function probeAiSettings() {
    if (settingsUI.probing) return;
    const form = $('form[data-settings="ai"]');
    if (!form) return;
    const field = (name) => form.elements.namedItem(name);
    const provider = String(field("provider")?.value || settingsSection("ai").provider || "builtin");
    const body = { provider };
    if (provider === "openai") {
      const text = (name) => { const el = field(name); return el ? String(el.value || "").trim() : undefined; };
      const number = (name) => { const el = field(name); if (!el || el.disabled) return undefined; const value = el.valueAsNumber; return Number.isFinite(value) ? value : undefined; };
      const base_url = text("base_url"); if (base_url !== undefined) body.base_url = base_url;
      const model = text("model"); if (model !== undefined) body.model = model;
      const api_key_env = text("api_key_env"); if (api_key_env !== undefined) body.api_key_env = api_key_env;
      const timeout_secs = number("timeout_secs"); if (timeout_secs !== undefined) body.timeout_secs = timeout_secs;
      const temperature = number("temperature"); if (temperature !== undefined) body.temperature = temperature;
      const reasoning_effort = text("reasoning_effort"); if (reasoning_effort !== undefined) body.reasoning_effort = reasoning_effort;
      const sendTemp = field("send_temperature"); if (sendTemp) body.send_temperature = Boolean(sendTemp.checked);
    }
    const seq = (settingsUI.probeSeq || 0) + 1;
    settingsUI.probeSeq = seq;
    settingsUI.probing = true;
    settingsUI.probe = null;
    refreshAiProbe();
    try {
      const result = await api("/api/settings/ai/test", { method: "POST", body });
      if (settingsUI.probeSeq !== seq) return;
      settingsUI.probe = result || { ok: false, status: "invalid_response", detail: "服务未返回测试结果。", tools_status: "skipped" };
    } catch (error) {
      if (settingsUI.probeSeq !== seq) return;
      settingsUI.probe = { ok: false, status: "error", detail: error.message || String(error), tools_status: "skipped" };
    } finally {
      if (settingsUI.probeSeq === seq) {
        settingsUI.probing = false;
        refreshAiProbe();
      }
    }
  }

  document.addEventListener("click", async (event) => {
    if (event.target.closest("#refresh-btn") && STATE.route.view === "settings" && !settingsUI.saving && !settingsUI.previewing) {
      await loadSettings();
      return;
    }
    const button = event.target.closest("[data-action]");
    if (!button) return;
    const { action, id, section } = button.dataset;
    switch (action) {
      case "settings-tab": {
        const tab = settingsTabs.some((item) => item.id === button.dataset.tab) ? button.dataset.tab : "channels";
        settingsUI.tab = tab;
        const target = `#/settings/${tab}`;
        if (location.hash !== target) history.replaceState(null, "", target);
        render();
        $("#view-root")?.scrollIntoView({ block: "start" });
        break;
      }
      case "settings-reload": await loadSettings(); break;
      case "settings-revert":
        const key = button.closest("form").dataset.settings;
        delete settingsUI.drafts[key];
        $(`#settings-${key}`).outerHTML = settingsForm(key);
        break;
      case "settings-preview": await auditionSettings(); break;
      case "settings-secret-save": await saveSettingsSecret(button); break;
      case "settings-secret-clear": await clearSettingsSecret(button); break;
      case "settings-ai-test": await probeAiSettings(); break;
      case "voice-job-advance": await advanceSettingsVoiceJob(); break;
      case "voice-choice": await decideSettingsVoiceJob(button); break;
      case "diagnostic-refresh":
      case "diagnostic-login":
      case "fix-check": await runDiagnostic(action, id); break;
      case "diagnostic-settings":
        closeModal();
        settingsUI.jump = section;
        if (STATE.route.view === "settings") {
          const tab = settingsTabs.some((item) => item.id === section) ? section : "channels";
          settingsUI.tab = tab;
          history.replaceState(null, "", `#/settings/${tab}`);
          render();
        } else location.hash = `#/settings/${settingsTabs.some((item) => item.id === section) ? section : "channels"}`;
        break;
    }
  });

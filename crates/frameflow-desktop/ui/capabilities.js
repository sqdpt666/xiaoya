  // ------------------------------------------------------------------
  // Capability hub: image/video generation models and local MCP tools.
  // Secrets never enter this UI or config.toml; only env-var names are saved.
  // ------------------------------------------------------------------

  const CAP_MODEL_LABELS = { image: "生图模型", video: "视频模型" };
  const CAP_PROTOCOLS = {
    image: {
      openai_images: { label: "OpenAI Images 兼容协议", placeholderBase: "https://api.openai.com/v1", placeholderModel: "例如 gpt-image-1", placeholderKey: "OPENAI_API_KEY" },
      minimax_image: { label: "MiniMax 图像生成 · /image_generation", placeholderBase: "https://api.minimaxi.com/v1", placeholderModel: "例如 image-01", placeholderKey: "MINIMAX_API_KEY" },
      volc_image: { label: "字节 · 火山方舟 Seedream", placeholderBase: "https://ark.cn-beijing.volces.com/api/v3", placeholderModel: "例如 doubao-seedream-4-0-260415", placeholderKey: "ARK_API_KEY" },
      qwen_image: { label: "千问 · 阿里云百炼万相", placeholderBase: "https://dashscope.aliyuncs.com/api/v1", placeholderModel: "例如 wan2.5-t2i-preview", placeholderKey: "DASHSCOPE_API_KEY" },
    },
    video: {
      openai_videos: { label: "OpenAI Videos 兼容协议 · 实验", placeholderBase: "https://api.openai.com/v1", placeholderModel: "例如 sora-2", placeholderKey: "OPENAI_API_KEY" },
      minimax_video: { label: "MiniMax 海螺视频 · 异步任务", placeholderBase: "https://api.minimaxi.com/v1", placeholderModel: "例如 MiniMax-Hailuo-02", placeholderKey: "MINIMAX_API_KEY" },
      volc_video: { label: "字节 · 火山方舟 Seedance", placeholderBase: "https://ark.cn-beijing.volces.com/api/v3", placeholderModel: "例如 doubao-seedance-1-0-pro-250528", placeholderKey: "ARK_API_KEY" },
      qwen_video: { label: "千问 · 阿里云百炼万相 · 异步任务", placeholderBase: "https://dashscope.aliyuncs.com/api/v1", placeholderModel: "例如 wanx2.1-t2v-turbo", placeholderKey: "DASHSCOPE_API_KEY" },
    },
  };
  const CAP_MODEL_PRESETS = {
    image: [
      { id: "openai", label: "OpenAI", patch: { protocol: "openai_images", base_url: "https://api.openai.com/v1", model: "gpt-image-1", api_key_env: "OPENAI_API_KEY", size: "1024x1024" } },
      { id: "minimax", label: "MiniMax", patch: { protocol: "minimax_image", base_url: "https://api.minimaxi.com/v1", model: "image-01", api_key_env: "MINIMAX_API_KEY", size: "1024x1024" } },
      { id: "volc", label: "字节 · 方舟", patch: { protocol: "volc_image", base_url: "https://ark.cn-beijing.volces.com/api/v3", model: "doubao-seedream-4-0-260415", api_key_env: "ARK_API_KEY", size: "2048x2048" } },
      { id: "qwen", label: "千问 · 万相", patch: { protocol: "qwen_image", base_url: "https://dashscope.aliyuncs.com/api/v1", model: "wan2.5-t2i-preview", api_key_env: "DASHSCOPE_API_KEY", size: "1024x1024" } },
      { id: "custom", label: "自填", patch: { protocol: "openai_images", base_url: "", model: "", api_key_env: "IMAGE_API_KEY", size: "1024x1024" } },
    ],
    video: [
      { id: "openai", label: "OpenAI", patch: { protocol: "openai_videos", base_url: "https://api.openai.com/v1", model: "sora-2", api_key_env: "OPENAI_API_KEY", seconds: 4, size: "720x1280" } },
      { id: "minimax", label: "MiniMax", patch: { protocol: "minimax_video", base_url: "https://api.minimaxi.com/v1", model: "MiniMax-Hailuo-02", api_key_env: "MINIMAX_API_KEY", seconds: 6, size: "768x1280" } },
      { id: "volc", label: "字节 · 方舟", patch: { protocol: "volc_video", base_url: "https://ark.cn-beijing.volces.com/api/v3", model: "doubao-seedance-1-0-pro-250528", api_key_env: "ARK_API_KEY", seconds: 5, size: "720x1280" } },
      { id: "qwen", label: "千问 · 万相", patch: { protocol: "qwen_video", base_url: "https://dashscope.aliyuncs.com/api/v1", model: "wanx2.1-t2v-turbo", api_key_env: "DASHSCOPE_API_KEY", seconds: 5, size: "720x1280" } },
      { id: "custom", label: "自填", patch: { protocol: "openai_videos", base_url: "", model: "", api_key_env: "VIDEO_API_KEY", seconds: 4, size: "720x1280" } },
    ],
  };
  const CAP_MCP_PRESETS = [
    { id: "filesystem", label: "文件系统", name: "文件系统 MCP", description: "官方参考服务：在指定目录内浏览与编辑文件。请先把参数里的路径换成你允许访问的目录。", command: "npx", argsText: "-y\n@modelcontextprotocol/server-filesystem\nE:\\你的资料目录", timeout_secs: 45 },
    { id: "sequential-thinking", label: "顺序思考", name: "顺序思考 MCP", description: "官方参考服务：分步思考、修订与分支推理工具。", command: "npx", argsText: "-y\n@modelcontextprotocol/server-sequential-thinking", timeout_secs: 45 },
    { id: "memory", label: "知识记忆", name: "知识记忆 MCP", description: "官方参考服务：本地知识图谱记忆。", command: "npx", argsText: "-y\n@modelcontextprotocol/server-memory", timeout_secs: 45 },
    { id: "custom", label: "自定义", name: "", description: "", command: "", argsText: "", timeout_secs: 25 },
  ];
  const capState = {
    view: null, loading: false, error: "",
    drafts: {}, modelErrors: {}, savingModel: "", testingModel: "", testResults: {},
    prompts: {}, generatingModel: "", generateErrors: {}, generateResults: {},
    strategyGoal: "", strategyMax: 3, strategyConsent: false, strategyRunning: false,
    strategyError: "", strategyResult: null,
    mcpEditor: null, savingMcp: false, mcpError: "", testingMcp: "", mcpResults: {}, deletingMcp: "",
  };

  function capModelDraft(kind) {
    const view = capState.view?.[kind] || {};
    const base = {
      enabled: Boolean(view.enabled), base_url: view.base_url || "", model: view.model || "",
      api_key_env: view.api_key_env || "", timeout_secs: view.timeout_secs ?? (kind === "image" ? 180 : 600),
      protocol: view.protocol || (kind === "image" ? "openai_images" : "openai_videos"),
    };
    base.size = view.size || (kind === "image" ? "1024x1024" : "720x1280");
    if (kind === "video") base.seconds = view.seconds ?? 4;
    return Object.assign(base, capState.drafts[kind] || {});
  }

  function captureCapModelDraft(form) {
    const kind = form.dataset.capModel;
    if (!kind || !(kind in CAP_MODEL_LABELS)) return;
    const els = form.elements;
    const draft = {
      enabled: Boolean(els.enabled?.checked), base_url: els.base_url?.value ?? "", model: els.model?.value ?? "",
      api_key_env: els.api_key_env?.value ?? "", timeout_secs: els.timeout_secs?.value ?? "",
      protocol: els.protocol?.value ?? "",
    };
    draft.size = els.size?.value ?? "";
    if (kind === "video") draft.seconds = els.seconds?.value ?? "";
    capState.drafts[kind] = draft;
  }

  function readCapModelPayload(kind, form = $(`form[data-cap-model="${kind}"]`)) {
    const draft = capState.drafts[kind] || {};
    const view = capState.view?.[kind] || {};
    const payload = {
      enabled: Boolean(form?.elements?.enabled?.checked),
      protocol: String(form?.elements?.protocol?.value ?? draft.protocol ?? view.protocol ?? (kind === "image" ? "openai_images" : "openai_videos")),
      base_url: String(form?.elements?.base_url?.value ?? draft.base_url ?? view.base_url ?? "").trim(),
      model: String(form?.elements?.model?.value ?? draft.model ?? view.model ?? "").trim(),
      api_key_env: String(form?.elements?.api_key_env?.value ?? draft.api_key_env ?? view.api_key_env ?? "").trim(),
      timeout_secs: Number(form?.elements?.timeout_secs?.value ?? draft.timeout_secs ?? view.timeout_secs ?? 0),
    };
    payload.size = String(form?.elements?.size?.value ?? draft.size ?? view.size ?? "").trim();
    if (kind === "video") payload.seconds = Number(form?.elements?.seconds?.value ?? draft.seconds ?? view.seconds ?? 0);
    return payload;
  }

  function capModelTestHtml(result) {
    if (!result) return "";
    const labels = {
      connected: "连接成功", missing_key: "缺少密钥", unauthorized: "鉴权失败", timeout: "请求超时",
      unreachable: "无法连接", http_error: "服务返回错误", invalid_response: "响应格式不符", error: "测试请求失败",
      configured: "配置完整（未联网验证）", insufficient_balance: "账户余额不足", content_blocked: "内容未通过安全审核", rate_limited: "服务商限流",
    };
    const cls = result.ok ? "is-ok" : "is-fail";
    const models = (result.models || []).length
      ? `<div class="cap-model-list" aria-label="返回的模型">${result.models.map((m) => `<code>${esc(m)}</code>`).join("")}</div>` : "";
    return `<div class="cap-result ${cls}" role="${result.ok ? "status" : "alert"}">
      <span class="cap-result-icon">${icon(result.ok ? "check-circle" : "alert-triangle")}</span>
      <div class="cap-result-copy"><strong>${esc(labels[result.status] || result.status || "测试完成")}${result.elapsed_ms ? ` · ${Number(result.elapsed_ms)} ms` : ""}</strong>
      <p>${esc(result.detail || "")}</p>${models}</div></div>`;
  }

  function capGenerateResultHtml(kind, result) {
    if (!result) return "";
    const labels = {
      generated: "已生成", disabled: "模型未启用", missing_key: "缺少密钥", invalid_prompt: "提示词有问题",
      invalid_config: "配置不完整", unauthorized: "鉴权失败", rate_limited: "服务商限流", timeout: "生成超时",
      generation_failed: "生成失败", http_error: "服务返回错误", invalid_response: "响应格式不符",
      save_failed: "素材登记失败", error: "生成请求失败",
    };
    if (!result.ok) {
      return `<div class="cap-generate-result" role="status"><div class="cap-result is-fail" role="alert">
        <span class="cap-result-icon">${icon("alert-triangle")}</span><div class="cap-result-copy">
        <strong>${esc(labels[result.status] || result.status || "生成未完成")}${result.elapsed_ms ? ` · ${Number(result.elapsed_ms)} ms` : ""}</strong>
        <p>${esc(result.detail || "")}</p>${result.remote_id ? `<p class="cap-generated-remote">服务商任务 id：<code>${esc(result.remote_id)}</code></p>` : ""}</div></div></div>`;
    }
    const asset = result.asset || {};
    const src = mediaUrl(`/api/assets/${encodeURIComponent(asset.id || "")}/media`);
    const preview = kind === "image"
      ? `<img class="cap-generated-media cap-generated-image" src="${src}" alt="${esc(asset.name || "AI 生成图片")}" loading="lazy">`
      : `<video class="cap-generated-media cap-generated-video" controls preload="metadata" playsinline src="${src}"></video>`;
    const specs = [];
    if (asset.width && asset.height) specs.push(`${asset.width}×${asset.height}`);
    if (asset.duration_ms != null) specs.push(`${(Number(asset.duration_ms) / 1000).toFixed(1)} 秒`);
    if (asset.bytes) specs.push(fmtBytes(asset.bytes));
    return `<div class="cap-generate-result" role="status">
      <div class="cap-result is-ok"><span class="cap-result-icon">${icon("check-circle")}</span><div class="cap-result-copy">
        <strong>已生成并登记到素材库 · ${Number(result.elapsed_ms || 0)} ms</strong><p>${esc(result.detail || "")}</p></div></div>
      ${preview}
      <div class="cap-generated-foot"><span>${esc(asset.name || "AI 生成素材")}${specs.length ? ` · ${esc(specs.join(" · "))}` : ""}</span><a class="text-link" href="#/assets">到素材库查看</a></div>
      ${asset.license ? `<p class="cap-generated-meta">${icon("info")}<span>${esc(asset.license)}</span></p>` : ""}
      ${result.remote_id ? `<p class="cap-generated-remote">服务商任务 id：<code>${esc(result.remote_id)}</code></p>` : ""}
    </div>`;
  }

  function renderCapModelCard(kind) {
    const view = capState.view?.[kind] || {};
    const d = capModelDraft(kind);
    const isImage = kind === "image";
    const label = CAP_MODEL_LABELS[kind];
    const saving = capState.savingModel === kind;
    const testing = capState.testingModel === kind;
    const generating = capState.generatingModel === kind;
    const busy = saving || testing || generating;
    const protocol = d.protocol || (isImage ? "openai_images" : "openai_videos");
    const protocolInfo = (CAP_PROTOCOLS[kind] && CAP_PROTOCOLS[kind][protocol]) || Object.values(CAP_PROTOCOLS[kind])[0];
    const protocolOptions = Object.entries(CAP_PROTOCOLS[kind]).map(([id, info]) => `<option value="${esc(id)}"${protocol === id ? " selected" : ""}>${esc(info.label)}</option>`).join("");
    const readiness = !d.enabled ? "warning" : (view.ready ? "ready" : "error");
    const badge = !d.enabled ? "未启用" : (view.ready ? "配置就绪" : "待补齐");
    const presets = CAP_MODEL_PRESETS[kind].map((p) => `<button type="button" class="cap-preset" data-cap-action="model-preset" data-kind="${kind}" data-preset="${esc(p.id)}">${esc(p.label)}</button>`).join("");
    const prompt = capState.prompts[kind] || "";
    const generateBusyText = generating ? (isImage ? "正在生成图片并登记素材…" : "已提交视频任务，正在等待并轮询服务商…") : "";
    const generateHint = !d.enabled
      ? "生成前请先勾选启用并保存上面的模型。"
      : `只在点击后调用一次${isImage ? "生图" : "视频生成"}接口；使用上面的最新配置，可能产生服务商费用。`;
    const hint = view.key_present
      ? `${icon("key")}<span>已检测到密钥 <code>${esc(view.api_key_env || d.api_key_env)}</code>（环境变量或 Windows 凭据库）。密钥值不会显示、不会写进配置。</span>`
      : `${icon("info")}<span>可在下方粘贴密钥保存到 Windows 凭据库（立即生效），或设置环境变量 <code>${esc(d.api_key_env || "OPENAI_API_KEY")}</code> 后重试。配置文件只保存变量名。</span>`;
    return `<form class="panel cap-card" data-cap-model="${kind}" autocomplete="off">
      <div class="panel-head cap-card-head">
        <div><span class="panel-kicker">${isImage ? "IMAGE GENERATION" : "VIDEO GENERATION"}</span>
          <h2 class="panel-title">${label}</h2><p class="cap-protocol">${esc(protocolInfo.label)}</p></div>
        <span class="status-badge status-${readiness}">${badge}</span>
      </div>
      <div class="panel-body cap-fields">
        <p class="cap-desc">${isImage
          ? "选择供应商格式并填好服务地址、模型 ID 与密钥环境变量。不同格式由小芽自动转换成对应的生图请求；填好保存后还可在下方用提示词手动生成一张并登记到素材库。"
          : "选择供应商格式并填好服务地址、模型 ID 与密钥环境变量；不同格式由小芽转换成对应的异步视频任务。提交一次、只轮询该任务，完成后下载并登记素材，不会重复提交。"}</p>
        <div class="cap-preset-row"><span>供应商示例</span>${presets}</div>
        <div class="cap-field-grid cap-field-grid--single">
          <label class="field"><span class="field-label">供应商格式 / 策略 <span class="field-opt">选好示例后仍可改地址与模型；也可用于兼容网关</span></span>
            <div class="select-wrap"><select class="select-input" name="protocol"${busy ? " disabled" : ""}>${protocolOptions}</select>${icon("chevron-down", "select-chevron")}</div></label>
        </div>
        <div class="cap-field-grid">
          <label class="field"><span class="field-label">服务地址（Base URL）</span><input class="text-input" name="base_url" value="${esc(d.base_url || "")}" placeholder="${esc(protocolInfo.placeholderBase)}" maxlength="500" autocomplete="off" spellcheck="false"${busy ? " disabled" : ""} required></label>
          <label class="field"><span class="field-label">模型 ID</span><input class="text-input" name="model" value="${esc(d.model || "")}" placeholder="${esc(protocolInfo.placeholderModel)}" maxlength="200" autocomplete="off" spellcheck="false"${busy ? " disabled" : ""}${d.enabled ? " required" : ""}></label>
        </div>
        <div class="cap-field-grid">
          <label class="field"><span class="field-label">API 密钥环境变量</span><input class="text-input" name="api_key_env" value="${esc(d.api_key_env || "")}" placeholder="${esc(protocolInfo.placeholderKey)}" maxlength="128" autocomplete="off" spellcheck="false"${busy ? " disabled" : ""} required></label>
          ${isImage
            ? `<label class="field"><span class="field-label">默认图片尺寸</span><input class="text-input" name="size" value="${esc(d.size || "")}" placeholder="1024x1024" maxlength="12" autocomplete="off" spellcheck="false"${busy ? " disabled" : ""} required></label>`
            : `<label class="field"><span class="field-label">视频时长（秒）</span><input class="text-input" name="seconds" type="number" min="1" max="60" step="1" value="${esc(d.seconds ?? 4)}"${busy ? " disabled" : ""} required></label>`}
        </div>
        <div class="cap-field-grid">
          ${isImage
            ? `<label class="field"><span class="field-label">请求超时（秒）</span><input class="text-input" name="timeout_secs" type="number" min="1" max="3600" step="1" value="${esc(d.timeout_secs ?? 180)}"${busy ? " disabled" : ""} required></label>`
            : `<label class="field"><span class="field-label">视频尺寸</span><input class="text-input" name="size" value="${esc(d.size || "")}" placeholder="720x1280" maxlength="12" autocomplete="off" spellcheck="false"${busy ? " disabled" : ""} required></label>`}
          ${isImage
            ? `<label class="settings-switch cap-switch"><input type="checkbox" name="enabled"${d.enabled ? " checked" : ""}${busy ? " disabled" : ""}><span><strong>启用这个${label}</strong><small>启用只代表允许调用；保存草稿与测试仍可单独进行。</small></span></label>`
            : `<label class="field"><span class="field-label">请求超时（秒）</span><input class="text-input" name="timeout_secs" type="number" min="1" max="3600" step="1" value="${esc(d.timeout_secs ?? 600)}"${busy ? " disabled" : ""} required></label>`}
        </div>
        ${isImage ? "" : `<label class="settings-switch cap-switch"><input type="checkbox" name="enabled"${d.enabled ? " checked" : ""}${busy ? " disabled" : ""}><span><strong>启用这个${label}</strong><small>启用只代表允许调用；保存草稿与测试仍可单独进行。</small></span></label>`}
        <p class="cap-env-hint">${hint}</p>
        <div class="cap-secret-row">
          <label class="field"><span class="field-label">密钥值 <span class="field-opt">可选 · 存入 Windows 凭据库，不写进工作区</span></span>
            <input class="text-input" type="password" name="secret_value" data-cap-secret="${kind}" autocomplete="new-password" spellcheck="false" maxlength="2048" placeholder="粘贴 API Key 后点右侧「保存密钥」；同名环境变量优先"${busy ? " disabled" : ""}></label>
          <button type="button" class="btn btn-secondary btn-sm" data-cap-action="secret-save" data-kind="${kind}"${busy ? " disabled" : ""}>保存密钥</button>
          <button type="button" class="btn btn-ghost btn-sm" data-cap-action="secret-clear" data-kind="${kind}"${busy ? " disabled" : ""}>清除已存密钥</button>
        </div>
        ${capState.modelErrors[kind] ? `<div class="form-alert" role="alert">${icon("alert-circle")}<span>${esc(capState.modelErrors[kind])}</span></div>` : ""}
        ${capModelTestHtml(capState.testResults[kind])}
        <div class="cap-actions"><span class="cap-status-line" role="status">${saving ? "正在保存…" : testing ? "正在连接服务…" : ""}</span>
          <button type="button" class="btn btn-secondary btn-sm" data-cap-action="model-test" data-kind="${kind}"${busy ? " disabled" : ""}>${testing ? "正在测试…" : "保存并测试连接"}</button>
          <button type="submit" class="btn btn-primary btn-sm"${busy ? " disabled" : ""}>${saving ? "保存中…" : "保存"}</button>
        </div>
        <div class="cap-generate">
          <div class="cap-generate-head"><div><span class="panel-kicker">TRY IT · 手动试跑</span><h3>用这个${label}生成一次</h3></div></div>
          <p class="cap-generate-note">${esc(generateHint)}</p>
          <label class="field"><span class="field-label">${isImage ? "画面提示词" : "视频内容提示词"} <span class="field-opt">${isImage ? "生成一张并登记到素材库" : "异步生成一段并登记到素材库"}</span></span>
            <textarea class="text-area cap-prompt" data-cap-prompt="${kind}" rows="3" maxlength="2000" placeholder="${isImage ? "例如：一只戴草帽的豆芽在清晨市场挑蔬菜，暖色手绘、留出右侧空白…" : "例如：镜头缓慢推近一枚发芽的豆子，清晨窗边自然光，3 秒竖屏…"}"${busy ? " disabled" : ""}>${esc(prompt)}</textarea></label>
          ${capState.generateErrors[kind] ? `<div class="form-alert" role="alert">${icon("alert-circle")}<span>${esc(capState.generateErrors[kind])}</span></div>` : ""}
          ${generating ? `<div class="cap-result cap-result--pending" role="status"><span class="spinner"></span><div class="cap-result-copy"><strong>${esc(generateBusyText)}</strong><p>${isImage ? "生图可能需要几秒到几十秒；完成后自动校验图片并登记素材。" : "视频任务可能需要数分钟；请勿重复点击，页面只提交一次任务并等待其完成。"}</p></div></div>` : ""}
          ${!generating ? capGenerateResultHtml(kind, capState.generateResults[kind]) : ""}
          <div class="cap-actions"><span class="cap-status-line" role="status">${generating ? "正在生成，请稍候…" : ""}</span>
            <button type="button" class="btn btn-dark btn-sm" data-cap-action="model-generate" data-kind="${kind}"${busy ? " disabled" : ""}>${generating ? (isImage ? "正在生成…" : "正在生成视频…") : (isImage ? "生成一张并登记素材" : "生成一段视频并登记素材")}</button>
          </div>
        </div>
      </div>
    </form>`;
  }

  function renderCapMcpEditor() {
    const e = capState.mcpEditor || {};
    const editing = Boolean(e.id);
    const saving = capState.savingMcp;
    const presets = CAP_MCP_PRESETS.map((p) => `<button type="button" class="cap-preset" data-cap-action="mcp-preset" data-preset="${esc(p.id)}">${esc(p.label)}</button>`).join("");
    return `<form class="cap-mcp-editor" id="cap-mcp-form" autocomplete="off">
      <div class="cap-editor-head"><div><span class="panel-kicker">MCP · STDIO</span><h3>${editing ? "编辑工具 / SKILL" : "添加工具 / SKILL"}</h3></div>
        <button type="button" class="icon-btn" data-cap-action="mcp-cancel" aria-label="关闭工具编辑器">${icon("close")}</button></div>
      <div class="cap-preset-row"><span>开源示例</span>${presets}</div>
      <div class="cap-field-grid">
        <label class="field"><span class="field-label">显示名称</span><input class="text-input" id="cap-mcp-name" name="name" value="${esc(e.name || "")}" placeholder="例如 文件系统 MCP" maxlength="80" required></label>
        <label class="field"><span class="field-label">说明 <span class="field-opt">可选</span></span><input class="text-input" name="description" value="${esc(e.description || "")}" placeholder="它能为创作提供什么" maxlength="400"></label>
      </div>
      <div class="cap-field-grid">
        <label class="field"><span class="field-label">启动命令</span><input class="text-input" name="command" value="${esc(e.command || "")}" placeholder="npx、node 或可执行文件完整路径" maxlength="512" autocomplete="off" spellcheck="false" required></label>
        <label class="field"><span class="field-label">发现超时（秒）</span><input class="text-input" name="timeout_secs" type="number" min="5" max="120" step="1" value="${esc(e.timeout_secs ?? 25)}" required></label>
      </div>
      <label class="field"><span class="field-label">启动参数 <span class="field-opt">每行一个参数；不要把密钥写在这里</span></span>
        <textarea class="text-area cap-args" name="args_text" rows="4" spellcheck="false" placeholder="-y&#10;@modelcontextprotocol/server-filesystem&#10;E:\你的资料目录">${esc(e.args_text || "")}</textarea></label>
      <label class="settings-switch cap-switch"><input type="checkbox" name="enabled"${e.enabled === false ? "" : " checked"}><span><strong>保存后在工具列表中启用</strong><small>停用不会删除配置；发现工具仍可由你手动点击。</small></span></label>
      <p class="cap-env-hint">${icon("terminal")}<span>子进程继承当前环境变量；需要密钥请先在系统中设置。工作区配置只保存这条非敏感命令。</span></p>
      ${capState.mcpError ? `<div class="form-alert" role="alert">${icon("alert-circle")}<span>${esc(capState.mcpError)}</span></div>` : ""}
      <div class="cap-actions"><span class="cap-status-line" role="status">${saving ? "正在保存…" : ""}</span>
        <button type="button" class="btn btn-ghost btn-sm" data-cap-action="mcp-cancel"${saving ? " disabled" : ""}>取消</button>
        <button type="submit" class="btn btn-primary btn-sm"${saving ? " disabled" : ""}>${saving ? "保存中…" : "保存工具"}</button>
      </div>
    </form>`;
  }

  function renderCapMcpResult(result) {
    if (!result) return "";
    if (!result.ok) {
      return `<div class="cap-result is-fail" role="alert"><span class="cap-result-icon">${icon("alert-triangle")}</span>
        <div class="cap-result-copy"><strong>未发现工具 · ${esc(result.status || "error")}${result.elapsed_ms ? ` · ${Number(result.elapsed_ms)} ms` : ""}</strong><p>${esc(result.detail || "")}</p></div></div>`;
    }
    const tools = result.tools || [];
    const prompts = result.prompts || [];
    const toolList = tools.length
      ? `<div class="cap-discovered"><span class="cap-result-label">发现的工具 · ${tools.length}</span><div class="cap-tool-chips">${tools.map((t) => `<div class="cap-tool-chip"><code>${esc(t.name)}</code>${t.description ? `<span>${esc(t.description)}</span>` : ""}</div>`).join("")}</div></div>`
      : `<p class="cap-result-muted">这个服务没有声明工具。</p>`;
    const promptList = prompts.length
      ? `<div class="cap-discovered"><span class="cap-result-label">提示模板（SKILL）· ${prompts.length}</span><div class="cap-tool-chips">${prompts.map((p) => `<div class="cap-tool-chip"><code>${esc(p.name)}</code>${p.description ? `<span>${esc(p.description)}</span>` : ""}</div>`).join("")}</div></div>`
      : "";
    return `<div class="cap-result is-ok" role="status"><span class="cap-result-icon">${icon("check-circle")}</span>
      <div class="cap-result-copy"><strong>已发现能力 · ${Number(result.elapsed_ms || 0)} ms${result.protocol_version ? ` · MCP ${esc(result.protocol_version)}` : ""}</strong><p>${esc(result.detail || "")}</p>${toolList}${promptList}</div></div>`;
  }

  function renderCapMcpCard(tool) {
    const testing = capState.testingMcp === tool.id;
    const busier = capState.savingMcp || capState.deletingMcp === tool.id;
    const result = capState.mcpResults[tool.id];
    const command = [tool.command, ...(tool.args || [])].join(" ");
    return `<article class="cap-mcp-card${tool.enabled ? "" : " is-disabled"}">
      <div class="cap-mcp-head">
        <div class="cap-mcp-copy"><div class="cap-mcp-title"><h3>${esc(tool.name)}</h3><span class="status-badge status-${tool.enabled ? "ready" : "warning"}">${tool.enabled ? "已启用" : "已停用"}</span></div>
          ${tool.description ? `<p class="cap-mcp-desc">${esc(tool.description)}</p>` : ""}
          <code class="cap-command" title="${esc(command)}">${esc(command)}</code>
          <p class="cap-mcp-meta">stdio · 发现超时 ${Number(tool.timeout_secs || 0)} 秒 · 只发现，不自动执行工具</p></div>
        <div class="cap-mcp-actions">
          <button type="button" class="btn btn-dark btn-sm" data-cap-action="mcp-test" data-id="${esc(tool.id)}"${testing || busier ? " disabled" : ""}>${testing ? "正在发现…" : "发现工具"}</button>
          <button type="button" class="btn btn-secondary btn-sm" data-cap-action="mcp-edit" data-id="${esc(tool.id)}"${busier ? " disabled" : ""}>编辑</button>
          <button type="button" class="btn btn-secondary btn-sm" data-cap-action="mcp-toggle" data-id="${esc(tool.id)}"${busier ? " disabled" : ""}>${tool.enabled ? "停用" : "启用"}</button>
          <button type="button" class="btn btn-ghost btn-sm" data-cap-action="mcp-delete" data-id="${esc(tool.id)}"${busier ? " disabled" : ""}>${capState.deletingMcp === tool.id ? "移除中…" : "移除"}</button>
        </div>
      </div>
      ${testing ? `<div class="cap-result cap-result--pending" role="status"><span class="spinner"></span><div class="cap-result-copy"><strong>正在启动并发现工具…</strong><p>首次运行 npx 可能需要下载依赖，请稍候。只做 initialize / tools/list / prompts/list。</p></div></div>` : ""}
      ${!testing ? renderCapMcpResult(result) : ""}
    </article>`;
  }

  const CAP_STRATEGY_STATUS = {
    completed: "AI 策略完成", no_tools: "没有可用的工具", ai_unavailable: "AI 暂不可用", invalid_goal: "目标无效",
    max_rounds: "达到最大轮次", ai_call_failed: "AI 调用失败", unknown_tool: "不可用的工具", tool_budget_exceeded: "超出工具调用预算",
    invalid_arguments: "参数无效", generated: "已生成并入库",
  };

  function capStrategyStepHtml(step, index) {
    const isTool = step.kind === "tool";
    const asset = step.asset;
    const tone = isTool ? (step.ok ? "is-ok" : "is-fail") : step.kind === "assistant" ? "is-note" : "is-fail";
    const title = isTool ? (step.tool === "generate_video" ? "调用生视频工具 generate_video" : "调用生图工具 generate_image") : step.kind === "assistant" ? "AI 规划说明" : "错误";
    const specs = [];
    if (asset?.width && asset?.height) specs.push(`${asset.width}×${asset.height}`);
    if (asset?.duration_ms != null) specs.push(`${(Number(asset.duration_ms) / 1000).toFixed(1)} 秒`);
    if (asset?.bytes) specs.push(fmtBytes(asset.bytes));
    let preview = "";
    if (asset && (asset.kind === "image" || asset.kind === "video")) {
      const src = mediaUrl(`/api/assets/${encodeURIComponent(asset.id || "")}/media`);
      preview = asset.kind === "image"
        ? `<img class="cap-generated-media cap-strategy-media" src="${src}" alt="${esc(asset.name || "AI 生成图片")}" loading="lazy">`
        : `<video class="cap-generated-media cap-strategy-media" controls preload="metadata" playsinline src="${src}"></video>`;
      preview += `<div class="cap-generated-foot"><span>${esc(asset.name || "AI 生成素材")}${specs.length ? ` · ${esc(specs.join(" · "))}` : ""}</span><a class="text-link" href="#/assets">到素材库查看</a></div>${asset.license ? `<p class="cap-generated-meta">${icon("info")}<span>${esc(asset.license)}</span></p>` : ""}`;
    }
    return `<div class="cap-strategy-step ${tone}">
      <div class="cap-strategy-step-head"><span class="cap-step-index">${index + 1}</span><strong>${esc(title)}</strong>${step.status ? `<span class="cap-step-status">${esc(CAP_STRATEGY_STATUS[step.status] || step.status)}</span>` : ""}${isTool && step.ok === false ? `<span class="cap-step-failed">未生成</span>` : ""}</div>
      ${step.args_preview ? `<p class="cap-step-args">提示词：${esc(step.args_preview)}</p>` : ""}
      ${step.detail ? `<p class="cap-step-detail">${esc(step.detail)}</p>` : ""}
      ${preview}
      ${step.remote_id ? `<p class="cap-generated-remote">服务商任务 id：<code>${esc(step.remote_id)}</code></p>` : ""}
    </div>`;
  }

  function renderCapStrategyResult(result) {
    if (!result) return "";
    const steps = Array.isArray(result.steps) ? result.steps : [];
    const ok = Boolean(result.ok);
    return `<div class="cap-strategy-result" role="region" aria-label="AI 策略生成结果">
      <div class="cap-result ${ok ? "is-ok" : "is-fail"}" role="${ok ? "status" : "alert"}">
        <span class="cap-result-icon">${icon(ok ? "check-circle" : "alert-triangle")}</span>
        <div class="cap-result-copy"><strong>${esc(CAP_STRATEGY_STATUS[result.status] || result.status || "策略执行结束")} · 工具调用 ${Number(result.tool_calls || 0)} 次 · ${Number(result.elapsed_ms || 0)} ms</strong><p>${esc(result.detail || "")}</p></div>
      </div>
      ${result.summary ? `<div class="cap-strategy-summary"><span class="cap-result-label">AI 总结</span><p>${esc(result.summary)}</p></div>` : ""}
      ${steps.length ? `<div class="cap-strategy-steps"><span class="cap-result-label">执行过程 · ${steps.length} 步</span>${steps.map(capStrategyStepHtml).join("")}</div>` : ""}
    </div>`;
  }

  function renderCapStrategy() {
    const running = capState.strategyRunning;
    const consent = Boolean(capState.strategyConsent);
    const max = Number(capState.strategyMax) || 3;
    const maxOptions = [1, 2, 3, 4, 5, 6].map((n) => `<option value="${n}"${max === n ? " selected" : ""}>${n} 次</option>`).join("");
    return `<section class="cap-strategy" aria-labelledby="cap-strategy-title">
      <div class="cap-section-head"><div><span class="panel-kicker">AI STRATEGY · TOOL CALLING</span><h2 class="section-title" id="cap-strategy-title">AI 策略生成</h2>
        <p class="cap-section-desc">让 AI 在操作中直接使用你已配置好的生图 / 生视频工具：AI 根据创作目标自己决定提示词、调用哪个工具、是否需要下一张；生成结果仍登记到素材库并标注「AI生成」。使用「设置」里的 AI 写作模型（需为 OpenAI 兼容 API 且支持工具调用）。</p></div></div>
      <div class="cap-strategy-card">
        <label class="field"><span class="field-label">创作目标 <span class="field-opt">AI 会根据它决定要不要生成、生成什么；也请说明数量或风格</span></span>
          <textarea class="text-area cap-prompt cap-strategy-goal" data-cap-strategy-goal rows="4" maxlength="4000" placeholder="例如：为一条关于雨后菜市场的 30 秒竖屏短片准备 2 张关键画面素材——一张封面氛围图、一张摊主收摊的叙事图；暖色、手绘感、右侧留白给标题。不要生成二维码，也不要指向真实人物身份。"${running ? " disabled" : ""}>${esc(capState.strategyGoal || "")}</textarea></label>
        <div class="cap-strategy-options">
          <label class="field cap-strategy-max"><span class="field-label">最多允许 AI 调用工具次数</span>
            <div class="select-wrap"><select class="select-input" data-cap-strategy-max${running ? " disabled" : ""}>${maxOptions}</select>${icon("chevron-down", "select-chevron")}</div></label>
          <label class="settings-switch cap-switch cap-strategy-consent"><input type="checkbox" data-cap-strategy-consent${consent ? " checked" : ""}${running ? " disabled" : ""}><span><strong>我了解 AI 可能真实调用模型并产生费用</strong><small>每次工具调用都向已启用的服务商发起一次真实生成（最多按左侧次数）；失败或超时会返回给 AI，不会自动重试。</small></span></label>
        </div>
        <p class="cap-strategy-tools-note">${icon("info")}<span>可用工具来自上方已启用且密钥环境变量存在的模型：生图 <code>${esc((CAP_PROTOCOLS.image[(capState.view?.image?.protocol || "openai_images")] || {}).label || "未配置")}</code> · 视频 <code>${esc((CAP_PROTOCOLS.video[(capState.view?.video?.protocol || "openai_videos")] || {}).label || "未配置")}</code>。AI 看不到密钥值；MCP 工具不会被自动调用。</span></p>
        ${capState.strategyError ? `<div class="form-alert" role="alert">${icon("alert-circle")}<span>${esc(capState.strategyError)}</span></div>` : ""}
        ${running ? `<div class="cap-result cap-result--pending" role="status"><span class="spinner"></span><div class="cap-result-copy"><strong>AI 正在规划并调用工具…</strong><p>它可能先生成图片或等待视频任务完成；每个工具调用都是真实请求，可能需要数分钟，请不要重复点击。</p></div></div>` : ""}
        ${!running ? renderCapStrategyResult(capState.strategyResult) : ""}
        <div class="cap-actions"><span class="cap-status-line" role="status">${running ? "AI 策略执行中…" : !consent ? "请先勾选了解费用确认" : `最多调用工具 ${max} 次`}</span>
          <button type="button" class="btn btn-dark btn-sm" data-cap-action="strategy-run"${running || !consent ? " disabled" : ""}>${running ? "AI 策略执行中…" : "让 AI 规划并生成素材"}</button></div>
      </div>
      <p class="cap-footnote">AI 只会在需要素材时调用 <code>generate_image</code> / <code>generate_video</code>，工具结果带素材 id、规格与许可；不会自动插入项目或成片。内置提纲与本地 CLI AI 不支持工具调用；外部 AI 通过小芽 MCP 也能看到同名生成工具（<code>frameflow_generate_image</code> / <code>frameflow_generate_video</code>）。</p>
    </section>`;
  }

  function renderCapabilities() {
    if (!capState.view && !capState.loading && !capState.error) void loadCapabilities();
    const header = `<div class="page-head"><div class="page-head-copy">
      <span class="panel-kicker">CAPABILITIES · 接入中心</span>
      <h1 class="page-title">能力接入</h1>
      <p class="page-desc">把 MiniMax、字节方舟、千问、OpenAI 兼容的生图/视频模型与本地 MCP 工具接到同一个入口。配置一次后，可手动试跑，也可以让 AI 在策略操作中直接调用生图/生视频工具；MCP 工具只发现，不自动执行。</p></div>
      <div class="page-actions"><button type="button" class="btn btn-secondary" data-cap-action="reload">${icon("refresh")}刷新状态</button></div></div>`;
    const stage = `<div class="cap-stage-note">${icon("plug")}<div><strong>配置一次，手动试跑或交给 AI 策略调用；不会自动花费。</strong>
      <p>生图/视频可选供应商格式：OpenAI 兼容协议仍用 <code>/models</code> 做鉴权检查；MiniMax、字节方舟、千问原生协议做本地配置检查（不联网）。只有你点「生成」或确认后让 AI 策略调用工具，才会真实请求服务商并可能计费：图片生成一次、视频只提交一次并轮询；结果自动登记到素材库并标注「AI生成」。MCP 工具仍只发现、不自动执行；生成素材不会自动插入项目或成片。</p></div></div>`;
    if (capState.error) {
      return `${header}${stage}<div class="form-alert" role="alert">${icon("alert-circle")}<span>${esc(capState.error)}</span><button type="button" class="btn btn-secondary btn-sm" data-cap-action="reload">重新读取</button></div>`;
    }
    if (!capState.view) {
      return `${header}${stage}<div class="state-card" role="status"><span class="spinner spinner-lg"></span>正在读取已接入的能力…</div>`;
    }
    const view = capState.view;
    const tools = Array.isArray(view.mcp_tools) ? view.mcp_tools : [];
    const enabledTools = tools.filter((tool) => tool.enabled).length;
    const statusChip = (label, state) => `<span class="cap-status-chip is-${state}"><i></i>${esc(label)}</span>`;
    const chips = `<div class="cap-status-row" aria-label="接入状态">
      ${statusChip(`生图 · ${!view.image.enabled ? "未启用" : view.image.ready ? "配置就绪" : "待补齐"}`, !view.image.enabled ? "off" : view.image.ready ? "ready" : "warn")}
      ${statusChip(`视频 · ${!view.video.enabled ? "未启用" : view.video.ready ? "配置就绪" : "待补齐"}`, !view.video.enabled ? "off" : view.video.ready ? "ready" : "warn")}
      ${statusChip(`工具与 SKILL · ${tools.length ? `${enabledTools}/${tools.length} 已启用` : "还没有"}`, tools.length ? (enabledTools ? "ready" : "warn") : "off")}
    </div>`;
    const mcp = `<section class="cap-mcp-section" aria-labelledby="cap-mcp-title">
      <div class="cap-section-head"><div><span class="panel-kicker">TOOLS & SKILLS · MCP</span><h2 class="section-title" id="cap-mcp-title">工具与 SKILL</h2>
        <p class="cap-section-desc">用标准 stdio MCP 接入本地工具或技能服务。先添加，再点「发现工具」核对它实际暴露的能力；启用只是一个开关，不会自动调用。</p></div>
        <button type="button" class="btn btn-primary btn-sm" data-cap-action="mcp-add"${capState.mcpEditor ? " disabled" : ""}>${icon("plus")}添加工具 / SKILL</button></div>
      ${capState.mcpEditor ? renderCapMcpEditor() : ""}
      <div class="cap-mcp-list">${tools.length ? tools.map(renderCapMcpCard).join("") : `<div class="cap-empty">${icon("terminal")}<div><strong>还没有登记工具</strong><p>点「添加工具 / SKILL」，可以快速填入开源的文件系统、顺序思考、知识记忆示例，或填写任意的本地 stdio MCP 命令。常见工具首次运行会由 npx 下载依赖，需要网络。</p></div></div>`}</div>
      <p class="cap-footnote">发现工具会启动一次你填写的本机命令，只执行 MCP initialize、tools/list 与 prompts/list；不会调用任何工具，也不会把环境变量或密钥展示在页面上。最多登记 30 个工具。</p>
    </section>`;
    return `${header}${stage}${chips}<div class="cap-grid">${renderCapModelCard("image")}${renderCapModelCard("video")}</div>${renderCapStrategy()}${mcp}
      <p class="settings-path">${icon("folder")}<span>接入配置保存在本机工作区 · <code>${esc(view.config_path || "")}</code></span></p>`;
  }

  async function loadCapabilities() {
    if (capState.loading) return;
    capState.loading = true;
    capState.error = "";
    try {
      const view = await api("/api/capabilities");
      if (!view?.image || !view?.video || !Array.isArray(view.mcp_tools)) throw new Error("未能读取完整的接入配置。");
      capState.view = view;
    } catch (error) {
      capState.error = error?.message || String(error);
    } finally {
      capState.loading = false;
      if (STATE.route.view === "capabilities") render();
    }
  }

  async function saveCapabilityModel(kind, thenTest, payload) {
    if (capState.savingModel || capState.testingModel || capState.generatingModel) return;
    const label = CAP_MODEL_LABELS[kind];
    capState.savingModel = kind;
    capState.modelErrors[kind] = "";
    if (thenTest) capState.testResults[kind] = null;
    if (STATE.route.view === "capabilities") render();
    try {
      const updated = await api(`/api/capabilities/${kind}`, { method: "PUT", body: payload });
      capState.view = updated;
      delete capState.drafts[kind];
      if (thenTest) {
        capState.savingModel = "";
        capState.testingModel = kind;
        if (STATE.route.view === "capabilities") render();
        try {
          const result = await api(`/api/capabilities/${kind}/test`, { method: "POST" });
          capState.testResults[kind] = result;
          toast(result.ok
            ? (result.status === "configured" ? `${label}配置检查通过（未联网验证）；点击生成才会真实请求服务商。` : `${label}连接测试通过；只验证了 /models 与鉴权。`)
            : `${label}连接测试未通过：${result.detail}`, result.ok ? "success" : "warning");
        } catch (error) {
          capState.testResults[kind] = { ok: false, status: "error", detail: error?.message || String(error), models: [], elapsed_ms: 0 };
          toast(`测试请求失败：${error?.message || String(error)}`, "error");
        } finally {
          capState.testingModel = "";
        }
      } else {
        toast(`${label}配置已保存（尚未联网验证）。`, "success");
      }
    } catch (error) {
      capState.modelErrors[kind] = error?.message || String(error);
    } finally {
      capState.savingModel = "";
      if (thenTest) capState.testingModel = "";
      if (STATE.route.view === "capabilities") render();
    }
  }

  async function generateCapabilityModel(kind) {
    if (!(kind in CAP_MODEL_LABELS) || capState.savingModel || capState.testingModel || capState.generatingModel) return;
    const promptEl = $(`[data-cap-prompt="${kind}"]`);
    const prompt = String(promptEl?.value ?? capState.prompts[kind] ?? "").trim();
    capState.generateErrors[kind] = "";
    if (!prompt) {
      capState.generateErrors[kind] = "请先写一句画面或视频提示词，再点击生成。";
      if (STATE.route.view === "capabilities") render();
      return;
    }
    if (prompt.length > 2000) {
      capState.generateErrors[kind] = "提示词请控制在 2000 个字符以内。";
      if (STATE.route.view === "capabilities") render();
      return;
    }
    const form = $(`form[data-cap-model="${kind}"]`);
    if (form) captureCapModelDraft(form);
    const payload = readCapModelPayload(kind, form);
    capState.drafts[kind] = payload;
    capState.prompts[kind] = prompt;
    capState.generatingModel = kind;
    capState.generateResults[kind] = null;
    if (STATE.route.view === "capabilities") render();
    let saved = null;
    try {
      saved = await api(`/api/capabilities/${kind}`, { method: "PUT", body: payload });
      capState.view = saved;
      delete capState.drafts[kind];
    } catch (error) {
      capState.generateErrors[kind] = `保存模型配置失败：${error?.message || String(error)}`;
      capState.generatingModel = "";
      if (STATE.route.view === "capabilities") render();
      return;
    }
    if (STATE.route.view === "capabilities") render();
    try {
      const result = await api(`/api/capabilities/${kind}/generate`, { method: "POST", body: { prompt } });
      capState.generateResults[kind] = result;
      toast(result.ok
        ? (kind === "image" ? "图片已生成并登记到素材库（AI生成）。" : "视频已生成并登记到素材库（AI生成）。")
        : `生成未完成：${result.detail}`, result.ok ? "success" : "warning");
    } catch (error) {
      const message = error?.message || String(error);
      capState.generateResults[kind] = { ok: false, status: "error", detail: message, asset: null, remote_id: null, elapsed_ms: 0 };
      toast(`生成请求失败：${message}`, "error");
    } finally {
      capState.generatingModel = "";
      if (STATE.route.view === "capabilities") render();
    }
  }

  async function runCapabilityStrategy() {
    if (capState.strategyRunning) return;
    const goalEl = $("[data-cap-strategy-goal]");
    if (goalEl) capState.strategyGoal = goalEl.value;
    const goal = String(capState.strategyGoal || "").trim();
    capState.strategyError = "";
    if (!goal) {
      capState.strategyError = "请先写清楚这次要让 AI 完成的创作目标。";
      if (STATE.route.view === "capabilities") render();
      return;
    }
    if (goal.length > 4000) {
      capState.strategyError = "创作目标请控制在 4000 个字符以内。";
      if (STATE.route.view === "capabilities") render();
      return;
    }
    if (!capState.strategyConsent) {
      capState.strategyError = "请先勾选确认：了解 AI 可能真实调用模型并产生费用。";
      if (STATE.route.view === "capabilities") render();
      return;
    }
    capState.strategyRunning = true;
    capState.strategyResult = null;
    if (STATE.route.view === "capabilities") render();
    try {
      const result = await api("/api/capabilities/strategy/run", { method: "POST", body: { goal, max_tool_calls: Number(capState.strategyMax) || 3 } });
      capState.strategyResult = result;
      toast(result.ok ? `AI 策略已完成，共调用工具 ${Number(result.tool_calls || 0)} 次。` : `AI 策略未完成：${result.detail}`, result.ok ? "success" : "warning");
    } catch (error) {
      capState.strategyError = error?.message || String(error);
      toast(`AI 策略请求失败：${capState.strategyError}`, "error");
    } finally {
      capState.strategyRunning = false;
      if (STATE.route.view === "capabilities") render();
    }
  }

  function openCapMcpEditor(tool = null) {
    capState.mcpError = "";
    capState.mcpEditor = tool ? {
      id: tool.id, name: tool.name || "", description: tool.description || "", enabled: tool.enabled !== false,
      command: tool.command || "", args_text: (tool.args || []).join("\n"), timeout_secs: tool.timeout_secs ?? 25,
    } : { id: "", name: "", description: "", enabled: true, command: "", args_text: "", timeout_secs: 25 };
    if (STATE.route.view === "capabilities") render();
    requestAnimationFrame(() => { const input = $("#cap-mcp-name"); if (input) { input.focus({ preventScroll: true }); input.scrollIntoView({ block: "center", behavior: "smooth" }); } });
  }

  function captureCapMcpEditor() {
    const form = $("#cap-mcp-form");
    if (!form || !capState.mcpEditor) return;
    const els = form.elements;
    capState.mcpEditor = {
      ...capState.mcpEditor,
      name: els.name?.value ?? "", description: els.description?.value ?? "", command: els.command?.value ?? "",
      args_text: els.args_text?.value ?? "", timeout_secs: els.timeout_secs?.value ?? 25, enabled: Boolean(els.enabled?.checked),
    };
  }

  function readCapMcpPayload() {
    const e = capState.mcpEditor || {};
    const args = String(e.args_text || "").split(/\r?\n/).map((arg) => arg.trim()).filter(Boolean);
    const payload = {
      name: String(e.name || "").trim(), description: String(e.description || "").trim(),
      command: String(e.command || "").trim(), args, enabled: e.enabled !== false, timeout_secs: Number(e.timeout_secs) || 0,
    };
    if (e.id) payload.id = e.id;
    return payload;
  }

  async function saveCapabilityMcp(payload) {
    if (capState.savingMcp) return;
    capState.savingMcp = true;
    capState.mcpError = "";
    if (STATE.route.view === "capabilities") render();
    try {
      const updated = await api("/api/capabilities/mcp", { method: "PUT", body: payload });
      capState.view = updated;
      capState.mcpEditor = null;
      toast(payload.id ? "工具配置已更新。可点击「发现工具」核对实际能力。" : "工具已添加。点击「发现工具」核对它实际暴露的能力。", "success");
    } catch (error) {
      capState.mcpError = error?.message || String(error);
    } finally {
      capState.savingMcp = false;
      if (STATE.route.view === "capabilities") render();
    }
  }

  async function testCapabilityMcp(id) {
    if (capState.testingMcp || capState.savingMcp) return;
    capState.testingMcp = id;
    delete capState.mcpResults[id];
    if (STATE.route.view === "capabilities") render();
    try {
      const result = await api(`/api/capabilities/mcp/${encodeURIComponent(id)}/test`, { method: "POST" });
      capState.mcpResults[id] = result;
      toast(result.ok ? `发现 ${result.tools?.length || 0} 个工具、${result.prompts?.length || 0} 个提示模板。` : `未能发现工具：${result.detail}`, result.ok ? "success" : "warning");
    } catch (error) {
      capState.mcpResults[id] = { ok: false, status: "error", detail: error?.message || String(error), tools: [], prompts: [], elapsed_ms: 0 };
      toast(`发现工具失败：${error?.message || String(error)}`, "error");
    } finally {
      capState.testingMcp = "";
      if (STATE.route.view === "capabilities") render();
    }
  }

  async function toggleCapabilityMcp(tool) {
    if (capState.savingMcp || capState.testingMcp) return;
    capState.savingMcp = true;
    if (STATE.route.view === "capabilities") render();
    try {
      const updated = await api("/api/capabilities/mcp", { method: "PUT", body: { id: tool.id, enabled: !tool.enabled } });
      capState.view = updated;
      toast(tool.enabled ? `已停用「${tool.name}」。` : `已启用「${tool.name}」。启用不会自动执行工具。`, "success");
    } catch (error) {
      toast(`更新工具失败：${error?.message || String(error)}`, "error");
    } finally {
      capState.savingMcp = false;
      if (STATE.route.view === "capabilities") render();
    }
  }

  async function deleteCapabilityMcp(tool) {
    if (capState.deletingMcp) return;
    if (!window.confirm(`从接入中心移除「${tool.name}」？\n只会删除这条本地配置，不会卸载任何已安装的软件或删除它的数据。`)) return;
    capState.deletingMcp = tool.id;
    if (STATE.route.view === "capabilities") render();
    try {
      const updated = await api(`/api/capabilities/mcp/${encodeURIComponent(tool.id)}`, { method: "DELETE" });
      capState.view = updated;
      delete capState.mcpResults[tool.id];
      if (capState.mcpEditor?.id === tool.id) capState.mcpEditor = null;
      toast(`已移除「${tool.name}」。`, "success");
    } catch (error) {
      toast(`移除工具失败：${error?.message || String(error)}`, "error");
    } finally {
      capState.deletingMcp = "";
      if (STATE.route.view === "capabilities") render();
    }
  }

  // Secrets typed here are sent once to the OS credential vault; the response
  // and the config only ever carry presence, never the value.
  async function saveCapSecret(kind) {
    const form = $(`form[data-cap-model="${kind}"]`);
    if (!form) return;
    const name = String(form.elements.api_key_env?.value || "").trim();
    const input = form.querySelector("[data-cap-secret]");
    const value = String(input?.value || "").trim();
    if (!/^[A-Za-z_][A-Za-z0-9_]{0,127}$/.test(name)) {
      capState.modelErrors[kind] = "请先填写有效的密钥环境变量名（字母、数字、下划线，以字母或下划线开头）。";
      render();
      return;
    }
    if (!value) {
      capState.modelErrors[kind] = "请先粘贴要保存的密钥值。";
      render();
      return;
    }
    captureCapModelDraft(form);
    capState.modelErrors[kind] = "";
    try {
      await api(`/api/secrets/${encodeURIComponent(name)}`, { method: "PUT", body: { value } });
      if (input) input.value = "";
      capState.view = null;
      capState.testResults[kind] = null;
      await loadCapabilities();
    } catch (error) {
      capState.modelErrors[kind] = error.message || String(error);
      render();
    }
  }

  async function clearCapSecret(kind) {
    const form = $(`form[data-cap-model="${kind}"]`);
    if (!form) return;
    const name = String(form.elements.api_key_env?.value || "").trim();
    captureCapModelDraft(form);
    try {
      await api(`/api/secrets/${encodeURIComponent(name)}`, { method: "DELETE" });
      capState.view = null;
      capState.testResults[kind] = null;
      await loadCapabilities();
    } catch (error) {
      capState.modelErrors[kind] = error.message || String(error);
      render();
    }
  }

  document.addEventListener("input", (event) => {
    const strategyGoal = event.target.closest?.("[data-cap-strategy-goal]");
    if (strategyGoal) {
      if (!capState.strategyRunning) capState.strategyGoal = strategyGoal.value;
      return;
    }
    const promptEl = event.target.closest?.("[data-cap-prompt]");
    if (promptEl) {
      if (!capState.generatingModel) capState.prompts[promptEl.dataset.capPrompt] = promptEl.value;
      return;
    }
    const modelForm = event.target.closest?.("form[data-cap-model]");
    if (modelForm) {
      if (capState.savingModel || capState.testingModel || capState.generatingModel) return;
      captureCapModelDraft(modelForm);
      return;
    }
    if (event.target.closest?.("#cap-mcp-form")) {
      if (!capState.savingMcp) captureCapMcpEditor();
    }
  });
  document.addEventListener("change", (event) => {
    const strategyGoal = event.target.closest?.("[data-cap-strategy-goal]");
    if (strategyGoal) {
      if (!capState.strategyRunning) capState.strategyGoal = strategyGoal.value;
      return;
    }
    const strategyMax = event.target.closest?.("[data-cap-strategy-max]");
    if (strategyMax) {
      if (!capState.strategyRunning) capState.strategyMax = Number(strategyMax.value) || 3;
      return;
    }
    const strategyConsent = event.target.closest?.("[data-cap-strategy-consent]");
    if (strategyConsent) {
      if (!capState.strategyRunning) capState.strategyConsent = Boolean(strategyConsent.checked);
      if (STATE.route.view === "capabilities") render();
      return;
    }
    const promptEl = event.target.closest?.("[data-cap-prompt]");
    if (promptEl) {
      if (!capState.generatingModel) capState.prompts[promptEl.dataset.capPrompt] = promptEl.value;
      return;
    }
    const modelForm = event.target.closest?.("form[data-cap-model]");
    if (modelForm) {
      if (capState.savingModel || capState.testingModel || capState.generatingModel) return;
      if (event.target.matches?.('select[name="protocol"]')) {
        const kind = modelForm.dataset.capModel;
        const chosen = (CAP_MODEL_PRESETS[kind] || []).find((item) => item.patch?.protocol === event.target.value);
        if (chosen) {
          const current = capModelDraft(kind);
          capState.drafts[kind] = { ...current, ...chosen.patch };
          capState.modelErrors[kind] = "";
          capState.testResults[kind] = null;
          capState.generateResults[kind] = null;
          if (STATE.route.view === "capabilities") render();
          return;
        }
      }
      captureCapModelDraft(modelForm);
      return;
    }
    if (event.target.closest?.("#cap-mcp-form")) {
      if (!capState.savingMcp) captureCapMcpEditor();
    }
  });

  document.addEventListener("submit", (event) => {
    const form = event.target;
    if (form?.matches?.("form[data-cap-model]")) {
      event.preventDefault();
      event.stopPropagation();
      const kind = form.dataset.capModel;
      if (!(kind in CAP_MODEL_LABELS) || capState.savingModel || capState.testingModel) return;
      captureCapModelDraft(form);
      const payload = readCapModelPayload(kind, form);
      capState.drafts[kind] = payload;
      void saveCapabilityModel(kind, false, payload);
      return;
    }
    if (form?.id === "cap-mcp-form") {
      event.preventDefault();
      event.stopPropagation();
      if (capState.savingMcp) return;
      captureCapMcpEditor();
      const payload = readCapMcpPayload();
      capState.mcpEditor = { ...(capState.mcpEditor || {}), ...payload, args_text: (payload.args || []).join("\n") };
      void saveCapabilityMcp(payload);
    }
  }, true);

  document.addEventListener("click", (event) => {
    const button = event.target.closest?.("[data-cap-action]");
    if (!button) return;
    const { capAction, kind, id, preset } = button.dataset;
    if (capAction === "reload") {
      capState.view = null;
      capState.error = "";
      void loadCapabilities();
    } else if (capAction === "model-preset") {
      if (!(kind in CAP_MODEL_LABELS) || capState.savingModel || capState.testingModel || capState.generatingModel) return;
      const chosen = CAP_MODEL_PRESETS[kind].find((item) => item.id === preset);
      if (!chosen) return;
      const current = capModelDraft(kind);
      capState.drafts[kind] = { ...current, ...chosen.patch };
      capState.modelErrors[kind] = "";
      capState.testResults[kind] = null;
      if (STATE.route.view === "capabilities") render();
    } else if (capAction === "model-test") {
      if (!(kind in CAP_MODEL_LABELS) || capState.savingModel || capState.testingModel || capState.generatingModel) return;
      const form = $(`form[data-cap-model="${kind}"]`);
      if (form) captureCapModelDraft(form);
      const payload = readCapModelPayload(kind, form);
      capState.drafts[kind] = payload;
      void saveCapabilityModel(kind, true, payload);
    } else if (capAction === "secret-save") {
      if (!(kind in CAP_MODEL_LABELS)) return;
      void saveCapSecret(kind);
    } else if (capAction === "secret-clear") {
      if (!(kind in CAP_MODEL_LABELS)) return;
      void clearCapSecret(kind);
    } else if (capAction === "model-generate") {
      void generateCapabilityModel(kind);
    } else if (capAction === "strategy-run") {
      void runCapabilityStrategy();
    } else if (capAction === "mcp-add") {
      if (!capState.mcpEditor) openCapMcpEditor(null);
    } else if (capAction === "mcp-cancel") {
      if (capState.savingMcp) return;
      capState.mcpEditor = null;
      capState.mcpError = "";
      if (STATE.route.view === "capabilities") render();
    } else if (capAction === "mcp-edit") {
      if (capState.savingMcp) return;
      const tool = (capState.view?.mcp_tools || []).find((item) => item.id === id);
      if (tool) openCapMcpEditor(tool);
    } else if (capAction === "mcp-preset") {
      if (capState.savingMcp || !capState.mcpEditor) return;
      captureCapMcpEditor();
      const chosen = CAP_MCP_PRESETS.find((item) => item.id === preset);
      if (!chosen) return;
      capState.mcpEditor = { ...capState.mcpEditor, name: chosen.name, description: chosen.description, command: chosen.command, args_text: chosen.argsText, timeout_secs: chosen.timeout_secs };
      capState.mcpError = "";
      if (STATE.route.view === "capabilities") render();
    } else if (capAction === "mcp-test") {
      if (id) void testCapabilityMcp(id);
    } else if (capAction === "mcp-toggle") {
      const tool = (capState.view?.mcp_tools || []).find((item) => item.id === id);
      if (tool) void toggleCapabilityMcp(tool);
    } else if (capAction === "mcp-delete") {
      const tool = (capState.view?.mcp_tools || []).find((item) => item.id === id);
      if (tool) void deleteCapabilityMcp(tool);
    }
  });

  window.addEventListener("hashchange", () => {
    if (parseRoute().view !== "capabilities") return;
    capState.view = null;
    capState.error = "";
    capState.mcpEditor = null;
    capState.mcpError = "";
    capState.drafts = {};
    capState.modelErrors = {};
    capState.testResults = {};
    capState.prompts = {};
    capState.generateErrors = {};
    capState.generateResults = {};
    capState.generatingModel = "";
    capState.mcpResults = {};
    capState.testingModel = "";
    capState.testingMcp = "";
    capState.strategyGoal = "";
    capState.strategyMax = 3;
    capState.strategyConsent = false;
    capState.strategyRunning = false;
    capState.strategyError = "";
    capState.strategyResult = null;
    void loadCapabilities();
  });

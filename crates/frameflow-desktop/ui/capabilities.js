  // ------------------------------------------------------------------
  // Settings → 生成与工具: manual image/video try-out, AI strategy mode and
  // local stdio MCP tools. Model endpoints and keys live in 设置 → 模型渠道;
  // this module only calls them. Secrets never enter the UI or config.toml.
  // ------------------------------------------------------------------

  const CAP_MODEL_LABELS = { image: "生图", video: "生视频" };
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
  const CAP_MCP_PRESETS = [
    { id: "filesystem", label: "文件系统", name: "文件系统 MCP", description: "官方参考服务：在指定目录内浏览与编辑文件。请先把参数里的路径换成你允许访问的目录。", command: "npx", argsText: "-y\n@modelcontextprotocol/server-filesystem\nE:\\你的资料目录", timeout_secs: 45 },
    { id: "sequential-thinking", label: "顺序思考", name: "顺序思考 MCP", description: "官方参考服务：分步思考、修订与分支推理工具。", command: "npx", argsText: "-y\n@modelcontextprotocol/server-sequential-thinking", timeout_secs: 45 },
    { id: "memory", label: "知识记忆", name: "知识记忆 MCP", description: "官方参考服务：本地知识图谱记忆。", command: "npx", argsText: "-y\n@modelcontextprotocol/server-memory", timeout_secs: 45 },
    { id: "custom", label: "自定义", name: "", description: "", command: "", argsText: "", timeout_secs: 25 },
  ];
  const capState = {
    view: null, loading: false, error: "",
    prompts: {}, generatingModel: "", generateErrors: {}, generateResults: {},
    strategyGoal: "", strategyMax: 3, strategyConsent: false, strategyRunning: false,
    strategyError: "", strategyResult: null,
    mcpEditor: null, savingMcp: false, mcpError: "", testingMcp: "", mcpResults: {}, deletingMcp: "",
  };

  function capViewActive() {
    return typeof settingsUI !== "undefined" && STATE.route.view === "settings" && settingsUI.tab === "generation";
  }

  function capOrder(kind) {
    const view = settingsUI.channels;
    if (!view) return [];
    return (kind === "image" ? view.image_order : view.video_order) || [];
  }

  function capGenerateResultHtml(kind, result) {
    if (!result) return "";
    const labels = {
      generated: "已生成", disabled: "没有可用渠道", missing_key: "缺少密钥", invalid_prompt: "提示词有问题",
      invalid_config: "配置不完整", unauthorized: "鉴权失败", rate_limited: "服务商限流或额度不足", timeout: "生成超时",
      generation_failed: "生成失败", http_error: "服务返回错误", invalid_response: "响应格式不符",
      save_failed: "素材登记失败", error: "生成请求失败",
    };
    const channelLine = result.channel_name
      ? `<p class="cap-generated-remote">渠道：<code>${esc(result.channel_name)}</code>${result.fallback_used ? " · 已自动降级" : ""}</p>`
      : "";
    if (!result.ok) {
      return `<div class="cap-generate-result" role="status"><div class="cap-result is-fail" role="alert">
        <span class="cap-result-icon">${icon("alert-triangle")}</span><div class="cap-result-copy">
        <strong>${esc(labels[result.status] || result.status || "生成未完成")}${result.elapsed_ms ? ` · ${Number(result.elapsed_ms)} ms` : ""}</strong>
        <p>${esc(result.detail || "")}</p>${channelLine}${result.remote_id ? `<p class="cap-generated-remote">服务商任务 id：<code>${esc(result.remote_id)}</code></p>` : ""}</div></div></div>`;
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
        <strong>已生成并登记到素材库 · ${Number(result.elapsed_ms || 0)} ms</strong><p>${esc(result.detail || "")}</p>${channelLine}</div></div>
      ${preview}
      <div class="cap-generated-foot"><span>${esc(asset.name || "AI 生成素材")}${specs.length ? ` · ${esc(specs.join(" · "))}` : ""}</span><a class="text-link" href="#/assets">到素材库查看</a></div>
      ${asset.license ? `<p class="cap-generated-meta">${icon("info")}<span>${esc(asset.license)}</span></p>` : ""}
      ${result.remote_id ? `<p class="cap-generated-remote">服务商任务 id：<code>${esc(result.remote_id)}</code></p>` : ""}
    </div>`;
  }

  function renderCapGenerateCard(kind) {
    const isImage = kind === "image";
    const label = CAP_MODEL_LABELS[kind];
    const generating = capState.generatingModel === kind;
    const busy = Boolean(capState.generatingModel);
    const prompt = capState.prompts[kind] || "";
    const order = capOrder(kind);
    const chip = order.length
      ? `<span class="cap-status-chip is-ready"><i></i>${esc(order.join(" → "))}</span>`
      : `<span class="cap-status-chip is-off"><i></i>还没有可用的${label}渠道</span>`;
    return `<section class="panel cap-card cap-generate" aria-labelledby="cap-generate-${kind}">
      <div class="cap-generate-head"><div><span class="panel-kicker">${isImage ? "IMAGE" : "VIDEO"} · TRY IT</span>
        <h3 id="cap-generate-${kind}">生成${isImage ? "一张图片" : "一段视频"}</h3></div>${chip}</div>
      <p class="cap-generate-note">只在点击后调用一次，使用已启用的${label}渠道${order.length > 1 ? "，失败时按顺序自动降级" : ""}；结果登记到素材库并标注「AI生成」。${isImage ? "" : "视频为异步任务，提交后只轮询该任务，不会重复提交。"}</p>
      <label class="field"><span class="field-label">提示词</span>
        <textarea class="text-area cap-prompt" data-cap-prompt="${kind}" rows="3" maxlength="2000" placeholder="${isImage ? "例如：一只戴草帽的豆芽在清晨市场挑蔬菜，暖色手绘、留出右侧空白…" : "例如：镜头缓慢推近一枚发芽的豆子，清晨窗边自然光，3 秒竖屏…"}"${busy ? " disabled" : ""}>${esc(prompt)}</textarea></label>
      ${capState.generateErrors[kind] ? `<div class="form-alert" role="alert">${icon("alert-circle")}<span>${esc(capState.generateErrors[kind])}</span></div>` : ""}
      ${generating ? `<div class="cap-result cap-result--pending" role="status"><span class="spinner"></span><div class="cap-result-copy"><strong>${isImage ? "正在生成图片并登记素材…" : "已提交视频任务，正在等待并轮询服务商…"}</strong><p>${isImage ? "生图通常需要几秒到几十秒。" : "视频任务可能需要数分钟，请勿重复点击。"}</p></div></div>` : ""}
      ${!generating ? capGenerateResultHtml(kind, capState.generateResults[kind]) : ""}
      <div class="cap-actions"><span class="cap-status-line" role="status">${generating ? "正在生成，请稍候…" : ""}</span>
        <button type="button" class="btn btn-dark btn-sm" data-cap-action="model-generate" data-kind="${kind}"${busy ? " disabled" : ""}>${generating ? "正在生成…" : (isImage ? "生成一张并登记素材" : "生成一段视频并登记素材")}</button>
      </div>
    </section>`;
  }

  function renderCapMcpEditor() {
    const e = capState.mcpEditor || {};
    const editing = Boolean(e.id);
    const saving = capState.savingMcp;
    const presets = CAP_MCP_PRESETS.map((p) => `<button type="button" class="cap-preset" data-cap-action="mcp-preset" data-preset="${esc(p.id)}">${esc(p.label)}</button>`).join("");
    return `<form class="cap-mcp-editor" id="cap-mcp-form" autocomplete="off">
      <div class="cap-editor-head"><div><span class="panel-kicker">MCP · STDIO</span><h3>${editing ? "编辑工具" : "添加工具"}</h3></div>
        <button type="button" class="icon-btn" data-cap-action="mcp-cancel" aria-label="关闭工具编辑器">${icon("close")}</button></div>
      <div class="cap-preset-row"><span>示例</span>${presets}</div>
      <div class="cap-field-grid">
        <label class="field"><span class="field-label">显示名称</span><input class="text-input" id="cap-mcp-name" name="name" value="${esc(e.name || "")}" placeholder="例如 文件系统 MCP" maxlength="80" required></label>
        <label class="field"><span class="field-label">说明 <span class="field-opt">可选</span></span><input class="text-input" name="description" value="${esc(e.description || "")}" placeholder="它能为创作提供什么" maxlength="400"></label>
      </div>
      <div class="cap-field-grid">
        <label class="field"><span class="field-label">启动命令</span><input class="text-input" name="command" value="${esc(e.command || "")}" placeholder="npx、node 或可执行文件完整路径" maxlength="512" autocomplete="off" spellcheck="false" required></label>
        <label class="field"><span class="field-label">发现超时（秒）</span><input class="text-input" name="timeout_secs" type="number" min="5" max="120" step="1" value="${esc(e.timeout_secs ?? 25)}" required></label>
      </div>
      <label class="field"><span class="field-label">启动参数 <span class="field-opt">每行一个；不要把密钥写在这里</span></span>
        <textarea class="text-area cap-args" name="args_text" rows="4" spellcheck="false" placeholder="-y&#10;@modelcontextprotocol/server-filesystem&#10;E:\你的资料目录">${esc(e.args_text || "")}</textarea></label>
      <label class="settings-switch cap-switch"><input type="checkbox" name="enabled"${e.enabled === false ? "" : " checked"}><span><strong>保存后在工具列表中启用</strong><small>停用不会删除配置；发现工具仍可由你手动点击。</small></span></label>
      <p class="cap-env-hint">${icon("terminal")}<span>子进程继承当前环境变量；需要密钥请先在系统中设置。配置只保存这条命令。</span></p>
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
          <p class="cap-mcp-meta">stdio · 超时 ${Number(tool.timeout_secs || 0)} 秒 · 只发现，不自动执行</p></div>
        <div class="cap-mcp-actions">
          <button type="button" class="btn btn-dark btn-sm" data-cap-action="mcp-test" data-id="${esc(tool.id)}"${testing || busier ? " disabled" : ""}>${testing ? "正在发现…" : "发现工具"}</button>
          <button type="button" class="btn btn-secondary btn-sm" data-cap-action="mcp-edit" data-id="${esc(tool.id)}"${busier ? " disabled" : ""}>编辑</button>
          <button type="button" class="btn btn-secondary btn-sm" data-cap-action="mcp-toggle" data-id="${esc(tool.id)}"${busier ? " disabled" : ""}>${tool.enabled ? "停用" : "启用"}</button>
          <button type="button" class="btn btn-ghost btn-sm" data-cap-action="mcp-delete" data-id="${esc(tool.id)}"${busier ? " disabled" : ""}>${capState.deletingMcp === tool.id ? "移除中…" : "移除"}</button>
        </div>
      </div>
      ${testing ? `<div class="cap-result cap-result--pending" role="status"><span class="spinner"></span><div class="cap-result-copy"><strong>正在启动并发现工具…</strong><p>首次运行 npx 可能需要下载依赖。只做 initialize / tools/list / prompts/list。</p></div></div>` : ""}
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
    const title = isTool ? (step.tool === "generate_video" ? "调用生视频工具" : "调用生图工具") : step.kind === "assistant" ? "AI 规划说明" : "错误";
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
      preview += `<div class="cap-generated-foot"><span>${esc(asset.name || "AI 生成素材")}${specs.length ? ` · ${esc(specs.join(" · "))}` : ""}</span><a class="text-link" href="#/assets">到素材库查看</a></div>`;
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
        <p class="cap-section-desc">让 AI 根据目标自行调用已启用的生图 / 生视频渠道，结果同上登记素材库。使用「脚本写作」里选定的模型（需支持工具调用）。</p></div></div>
      <div class="cap-strategy-card">
        <label class="field"><span class="field-label">创作目标 <span class="field-opt">说明数量、风格与用途</span></span>
          <textarea class="text-area cap-prompt cap-strategy-goal" data-cap-strategy-goal rows="3" maxlength="4000" placeholder="例如：为一条关于雨后菜市场的 30 秒竖屏短片准备 2 张关键画面素材——一张封面氛围图、一张摊主收摊的叙事图；暖色、手绘感、右侧留白给标题。"${running ? " disabled" : ""}>${esc(capState.strategyGoal || "")}</textarea></label>
        <div class="cap-strategy-options">
          <label class="field cap-strategy-max"><span class="field-label">最多调用工具次数</span>
            <div class="select-wrap"><select class="select-input" data-cap-strategy-max${running ? " disabled" : ""}>${maxOptions}</select>${icon("chevron-down", "select-chevron")}</div></label>
          <label class="settings-switch cap-switch cap-strategy-consent"><input type="checkbox" data-cap-strategy-consent${consent ? " checked" : ""}${running ? " disabled" : ""}><span><strong>我了解 AI 可能真实调用模型并产生费用</strong><small>每次工具调用都是一次真实生成（最多按左侧次数）；失败或超时返回给 AI，不会自动重试。</small></span></label>
        </div>
        ${capState.strategyError ? `<div class="form-alert" role="alert">${icon("alert-circle")}<span>${esc(capState.strategyError)}</span></div>` : ""}
        ${running ? `<div class="cap-result cap-result--pending" role="status"><span class="spinner"></span><div class="cap-result-copy"><strong>AI 正在规划并调用工具…</strong><p>每个工具调用都是真实请求，可能需要数分钟，请不要重复点击。</p></div></div>` : ""}
        ${!running ? renderCapStrategyResult(capState.strategyResult) : ""}
        <div class="cap-actions"><span class="cap-status-line" role="status">${running ? "AI 策略执行中…" : !consent ? "请先勾选了解费用确认" : `最多调用工具 ${max} 次`}</span>
          <button type="button" class="btn btn-dark btn-sm" data-cap-action="strategy-run"${running || !consent ? " disabled" : ""}>${running ? "AI 策略执行中…" : "让 AI 规划并生成素材"}</button></div>
      </div>
    </section>`;
  }

  function renderCapabilities() {
    if (!capState.view && !capState.loading && !capState.error) void loadCapabilities();
    if (!settingsUI.channels && typeof loadChannels === "function") void loadChannels(true);
    const header = `<div class="panel-head"><div><span class="panel-kicker">GENERATION &amp; TOOLS</span><h2 class="panel-title">生成与工具</h2></div>
      <button type="button" class="btn btn-secondary btn-sm" data-cap-action="reload">${icon("refresh")}刷新</button></div>`;
    const intro = `<p class="settings-hint">${icon("aperture")}<span>模型渠道在「模型渠道」中管理。这里用于手动试跑、AI 策略调用和本地 MCP 工具；只有点击或确认后才会真实请求服务商并可能计费。</span></p>`;
    if (capState.error) {
      return `<section class="panel settings-panel" id="settings-generation" tabindex="-1">${header}<div class="panel-body">${intro}<div class="form-alert" role="alert">${icon("alert-circle")}<span>${esc(capState.error)}</span><button type="button" class="btn btn-secondary btn-sm" data-cap-action="reload">重新读取</button></div></div></section>`;
    }
    if (!capState.view) {
      return `<section class="panel settings-panel" id="settings-generation" tabindex="-1">${header}<div class="panel-body">${intro}<div class="state-card" role="status"><span class="spinner spinner-lg"></span>正在读取工具配置…</div></div></section>`;
    }
    const view = capState.view;
    const tools = Array.isArray(view.mcp_tools) ? view.mcp_tools : [];
    const mcp = `<section class="cap-mcp-section" aria-labelledby="cap-mcp-title">
      <div class="cap-section-head"><div><span class="panel-kicker">TOOLS &amp; SKILLS · MCP</span><h2 class="section-title" id="cap-mcp-title">MCP 工具</h2>
        <p class="cap-section-desc">接入本地 stdio MCP 工具或技能服务；只发现工具，不自动执行。</p></div>
        <button type="button" class="btn btn-primary btn-sm" data-cap-action="mcp-add"${capState.mcpEditor ? " disabled" : ""}>${icon("plus")}添加工具</button></div>
      ${capState.mcpEditor ? renderCapMcpEditor() : ""}
      <div class="cap-mcp-list">${tools.length ? tools.map(renderCapMcpCard).join("") : `<div class="cap-empty">${icon("terminal")}<div><strong>还没有登记工具</strong><p>点「添加工具」可快速填入文件系统、顺序思考、知识记忆示例，或填写任意本地 stdio MCP 命令。</p></div></div>`}</div>
    </section>`;
    return `<section class="panel settings-panel cap-hub" id="settings-generation" tabindex="-1">${header}
      <div class="panel-body cap-hub-body">
        ${intro}
        <div class="cap-grid">${renderCapGenerateCard("image")}${renderCapGenerateCard("video")}</div>
        ${renderCapStrategy()}
        ${mcp}
        <p class="settings-path">${icon("folder")}<span>配置保存在本机工作区 · <code>${esc(view.config_path || "")}</code></span></p>
      </div>
    </section>`;
  }

  async function loadCapabilities() {
    if (capState.loading) return;
    capState.loading = true;
    capState.error = "";
    try {
      const view = await api("/api/capabilities");
      if (!view || !Array.isArray(view.mcp_tools)) throw new Error("未能读取工具配置。");
      capState.view = view;
    } catch (error) {
      capState.error = error?.message || String(error);
    } finally {
      capState.loading = false;
      if (capViewActive()) render();
    }
  }

  async function generateCapabilityModel(kind) {
    if (!(kind in CAP_MODEL_LABELS) || capState.generatingModel) return;
    const promptEl = $(`[data-cap-prompt="${kind}"]`);
    const prompt = String(promptEl?.value ?? capState.prompts[kind] ?? "").trim();
    capState.generateErrors[kind] = "";
    if (!prompt) {
      capState.generateErrors[kind] = "请先写一句画面或视频提示词，再点击生成。";
      if (capViewActive()) render();
      return;
    }
    if (prompt.length > 2000) {
      capState.generateErrors[kind] = "提示词请控制在 2000 个字符以内。";
      if (capViewActive()) render();
      return;
    }
    capState.prompts[kind] = prompt;
    capState.generatingModel = kind;
    capState.generateResults[kind] = null;
    if (capViewActive()) render();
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
      if (capViewActive()) render();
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
      if (capViewActive()) render();
      return;
    }
    if (goal.length > 4000) {
      capState.strategyError = "创作目标请控制在 4000 个字符以内。";
      if (capViewActive()) render();
      return;
    }
    if (!capState.strategyConsent) {
      capState.strategyError = "请先勾选确认：了解 AI 可能真实调用模型并产生费用。";
      if (capViewActive()) render();
      return;
    }
    capState.strategyRunning = true;
    capState.strategyResult = null;
    if (capViewActive()) render();
    try {
      const result = await api("/api/capabilities/strategy/run", { method: "POST", body: { goal, max_tool_calls: Number(capState.strategyMax) || 3 } });
      capState.strategyResult = result;
      toast(result.ok ? `AI 策略已完成，共调用工具 ${Number(result.tool_calls || 0)} 次。` : `AI 策略未完成：${result.detail}`, result.ok ? "success" : "warning");
    } catch (error) {
      capState.strategyError = error?.message || String(error);
      toast(`AI 策略请求失败：${capState.strategyError}`, "error");
    } finally {
      capState.strategyRunning = false;
      if (capViewActive()) render();
    }
  }

  function openCapMcpEditor(tool = null) {
    capState.mcpError = "";
    capState.mcpEditor = tool ? {
      id: tool.id, name: tool.name || "", description: tool.description || "", enabled: tool.enabled !== false,
      command: tool.command || "", args_text: (tool.args || []).join("\n"), timeout_secs: tool.timeout_secs ?? 25,
    } : { id: "", name: "", description: "", enabled: true, command: "", args_text: "", timeout_secs: 25 };
    if (capViewActive()) render();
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
    if (capViewActive()) render();
    try {
      const updated = await api("/api/capabilities/mcp", { method: "PUT", body: payload });
      capState.view = updated;
      capState.mcpEditor = null;
      toast("工具已保存。可点击「发现工具」核对它实际暴露的能力。", "success");
    } catch (error) {
      capState.mcpError = error?.message || String(error);
    } finally {
      capState.savingMcp = false;
      if (capViewActive()) render();
    }
  }

  async function testCapabilityMcp(id) {
    if (capState.testingMcp || capState.savingMcp) return;
    capState.testingMcp = id;
    delete capState.mcpResults[id];
    if (capViewActive()) render();
    try {
      const result = await api(`/api/capabilities/mcp/${encodeURIComponent(id)}/test`, { method: "POST" });
      capState.mcpResults[id] = result;
      toast(result.ok ? `发现 ${result.tools?.length || 0} 个工具、${result.prompts?.length || 0} 个提示模板。` : `未能发现工具：${result.detail}`, result.ok ? "success" : "warning");
    } catch (error) {
      capState.mcpResults[id] = { ok: false, status: "error", detail: error?.message || String(error), tools: [], prompts: [], elapsed_ms: 0 };
      toast(`发现工具失败：${error?.message || String(error)}`, "error");
    } finally {
      capState.testingMcp = "";
      if (capViewActive()) render();
    }
  }

  async function toggleCapabilityMcp(tool) {
    if (capState.savingMcp || capState.testingMcp) return;
    capState.savingMcp = true;
    if (capViewActive()) render();
    try {
      const updated = await api("/api/capabilities/mcp", { method: "PUT", body: { id: tool.id, enabled: !tool.enabled } });
      capState.view = updated;
      toast(tool.enabled ? `已停用「${tool.name}」。` : `已启用「${tool.name}」。启用不会自动执行工具。`, "success");
    } catch (error) {
      toast(`更新工具失败：${error?.message || String(error)}`, "error");
    } finally {
      capState.savingMcp = false;
      if (capViewActive()) render();
    }
  }

  async function deleteCapabilityMcp(tool) {
    if (capState.deletingMcp) return;
    if (!window.confirm(`移除「${tool.name}」？\n只会删除这条本地配置，不会卸载任何已安装的软件或删除它的数据。`)) return;
    capState.deletingMcp = tool.id;
    if (capViewActive()) render();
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
      if (capViewActive()) render();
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
      if (capViewActive()) render();
      return;
    }
    const promptEl = event.target.closest?.("[data-cap-prompt]");
    if (promptEl) {
      if (!capState.generatingModel) capState.prompts[promptEl.dataset.capPrompt] = promptEl.value;
      return;
    }
    if (event.target.closest?.("#cap-mcp-form")) {
      if (!capState.savingMcp) captureCapMcpEditor();
    }
  });

  document.addEventListener("submit", (event) => {
    const form = event.target;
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
    const { capAction, id, preset } = button.dataset;
    if (capAction === "reload") {
      capState.view = null;
      capState.error = "";
      void loadCapabilities();
    } else if (capAction === "model-generate") {
      void generateCapabilityModel(button.dataset.kind);
    } else if (capAction === "strategy-run") {
      void runCapabilityStrategy();
    } else if (capAction === "mcp-add") {
      if (!capState.mcpEditor) openCapMcpEditor(null);
    } else if (capAction === "mcp-cancel") {
      if (capState.savingMcp) return;
      capState.mcpEditor = null;
      capState.mcpError = "";
      if (capViewActive()) render();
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
      if (capViewActive()) render();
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

/* FrameFlow · 帧序 — local workbench. No framework, no external assets. */
(() => {
  "use strict";

  const $ = (selector, root = document) => root.querySelector(selector);
  const $$ = (selector, root = document) => Array.from(root.querySelectorAll(selector));

  const STATE = {
    mandates: [],
    summary: null,
    projects: [],
    assets: [],
    publications: [],
    route: { view: "overview" },
    detail: null,
    detailLoading: false,
    detailError: null,
    loading: true,
    coreError: null,
    working: new Map(),
    searches: {projects: "", assets: ""},
    projectAccount: "",
    assetDraft: null,
    preflight: null,
    projectFilter: "all",
    assetFilter: "all",
    showAssetForm: false,
    previewVisibility: "public",
    sampleRunning: false,
    lastFocus: null,
    tikhubOperation: "video",
    tikhubForms: {
      video: { aweme_id: "", refresh: false },
      user_profile: { sec_user_id: "", refresh: false },
      user_videos: { sec_user_id: "", max_cursor: "0", count: "20", sort_type: "0", channel: "normal", refresh: false },
      video_comments: { aweme_id: "", cursor: "0", count: "20", refresh: false },
    },
    tikhubResult: null,
    tikhubBusy: false,
    tikhubError: null,
    assetScopeFilter: "",
    assetScopeKind: "all",
    knowledge: [],
    knowledgeQuery: "",
    knowledgeProject: "",
    knowledgeResult: null,
    knowledgeBusy: false,
    knowledgeError: null,
    trash: [],
    trashPublications: [],
    contentList: null,
    contentError: null,
    contentKindFilter: "all",
    productionVoice: null,
  };

  const FLOW_STEPS = [
    ["create", "创建项目"],
    ["produce", "制作"],
    ["review", "审核（AI+人工）"],
    ["publish", "发布"],
  ];
  const FLOW_FILTERS = [["all", "全部"], ["produce", "制作"], ["review", "审核"], ["publish", "待发布"], ["published", "已提交"]];
  const RISK_LABEL = { low: "低风险", medium: "需关注", high: "高风险" };
  const REVIEW_ITEM_LABEL = { pass: "通过", warn: "提醒", fail: "不通过" };
  const TIKHUB_OPS = [
    ["video", "作品详情", "fetch_one_video"],
    ["user_profile", "用户资料", "handler_user_profile"],
    ["user_videos", "用户主页作品", "fetch_user_post_videos"],
    ["video_comments", "作品评论", "fetch_video_comments"],
    ["hot_search", "抖音热榜", "fetch_hot_search_list"],
  ];
  const HELP_TOPICS = {
    agents: {
      eyebrow: "AGENT TEAM / 智能体编排",
      title: "怎样用 Agent Team 推进项目？",
      lead: "主 Agent 按团队方案把任务分派给子 Agent；任务、依赖和交接都是声明式数据，状态始终来自真实产物。",
      groups: [
        { title: "主子 Agent", items: ["每个团队有且只有 1 个主 Agent（leader）负责编排，子 Agent 通过「汇报对象」组成层级。", "在「团队方案」里可以复制内置方案并调整 Agent 名称、职责、指令与汇报关系，再应用到项目。"] },
        { title: "任务与依赖", items: ["每个任务绑定一个真实动作（写脚本、匹配配图、配音、渲染与质检、AI 预审）和负责 Agent，按依赖拓扑执行。", "自动执行 / 执行前确认 / 人工关口三种方式：人工审核与发布固定为人工关口，Agent 不会代你通过或发布。"] },
        { title: "运行与停下", items: ["「自动运行到关口」会连续执行自动任务，遇到确认步骤、人工审核、发布或任何失败都会立刻停下。", "失败不会自动重试，也不会重复计费；确认原因后可点「重试」再执行一次。每次运行保留步骤快照与事件日志。"] },
      ],
    },
    mandates: {
      eyebrow: "AI 委托", title: "怎样把目标变成每日计划？",
      lead: "先选账号和指标，写下受众与内容方向。目标数字以“目标增量”栏为准。",
      groups: [
        { title: "先评估", items: ["已有基准时会计算达标需要的增长速度。没有数据时，建议先试跑。修改后需要重新确认。", "内置模式提供离线估算和选题模板。在「模型与配音」选择语言模型，可结合资料和每日复盘进行规划。"] },
        { title: "选择审批方式", items: ["逐步审批会先等你核对脚本、配图和配乐，再制作视频并送审。只审成片会直接制作，等你批准后投稿。", "低风险免审模式下，通过质检且预审为低风险的成片可按授权自动投稿。中风险等你确认，高风险必须先修改。", "授权前请核对账号、可见范围和每日上限。在线写作、配音和外部对标可能产生费用。旧版方案保持原有授权。"] },
        { title: "查看进度", items: ["保持小芽运行，项目会按方案推进。暂停时先检查原因，再点继续运营。重试可能再次计费。", "需要修改时，在项目里编辑并保存分镜或素材，再交回托管。已过期的版本不能直接批准。"] },
      ],
    },
    "quick-start": {
      eyebrow: "HELP / 使用帮助",
      title: "五步，把想法送到发布",
      lead: "需要解释时，点各个位置旁的「?」。页面只展示当下要做的决定。",
      groups: [
        { title: "主流程", items: ["信息采集与选题：定主题和归属抖音号（可多选），资料库与知识库可继续补充。", "制作：本机完成 3.1 台本制作 → 3.2 配音 → 3.3 分镜 → 3.4 制作 → 3.5 检查 → 3.6 成片，并自动生成 AI 预审。", "审核：4.1 AI 预审列出提醒，4.2 由你阅读后人工通过或退回。", "发布：5.1 生成发布预览，5.2 按账号逐条确认后才可能提交。"] },
        { title: "想马上开始", items: ["点「新建项目」做自己的视频。", "或点「一键体验示例成片」，完成后停在人工审核前，不会自动发布。"] },
        { title: "两个安心规则", items: ["任何内容变化都会让旧审核与旧发布预审失效。", "AI 或 Agent 不能替你人工通过，默认工作台/MCP 也不能真实发布。"] },
      ],
    },
    "flow": {
      eyebrow: "GUIDE / 五步流程",
      title: "五步流程与小步骤",
      lead: "五个大步骤的顺序对所有内容类型固定；每个大步骤还能拆成可核对的小步骤。",
      groups: [
        { title: "1 信息采集 → 2 选题", items: ["信息采集统计参考来源、可用素材与适用知识，可在资料库/知识库继续补充。", "选题确认主题与内容方向；立项本身不调用 AI。"] },
        { title: "3 制作（3.1–3.6）", items: ["3.1 台本制作 → 3.2 配音 → 3.3 分镜 → 3.4 制作 → 3.5 检查 → 3.6 成片。", "每步都由真实产物推导：脚本、配音时间轴、渲染成片、QA 报告与交付包。"] },
        { title: "4 审核 → 5 发布", items: ["审核：4.1 AI 预审给出提醒，4.2 人工给出通过或退回的最终决定。", "发布：5.1 发布预览冻结方案，5.2 逐账号确认提交；结果未知不会自动重试。"] },
      ],
      tip: "重做、改脚本或换归属账号后，旧审核和旧发布预审都会失效。",
    },
    "produce": {
      eyebrow: "GUIDE / 制作",
      title: "「制作」会做什么？",
      lead: "点一次，本机完成 3.1–3.6 全部制作工序；不会上传或发布。",
      groups: [
        { title: "一次完成", items: ["3.1 台本制作：没有脚本时先生成脚本；已有脚本会直接使用。", "3.2 配音 → 3.3 分镜（按真实语音长度生成时间轴）→ 3.4 制作（自绘画面与封面）→ 3.5 检查 → 3.6 成片（交付包）。", "3.5 检查通过后自动生成 4.1 AI 预审，然后进入「审核（AI+人工）」。"] },
        { title: "需要知道", items: ["首次渲染通常要几十秒到几分钟，请保持页面打开。", "如果 AI 预审失败，成片和交付包会保留，可以单独重试 AI 预审。"] },
      ],
    },
    "remake": {
      eyebrow: "GUIDE / 重新制作",
      title: "重新制作会发生什么？",
      lead: "用当前脚本重新生成成片，并重新走审核。",
      groups: [
        { title: "会更新", items: ["配音、时间轴、画面/封面、QA、交付包与 AI 预审。", "此前的人工审核与发布预审会失效，需要重新确认。"] },
        { title: "不会做", items: ["不会改变脚本内容；想改内容请用「重新生成脚本」。", "不会上传、不会自动发布。"] },
      ],
    },
    "project-accounts": {
      eyebrow: "GUIDE / 归属抖音号",
      title: "这条视频要发到哪些抖音号？",
      lead: "一个项目可以属于一个或多个抖音号。",
      groups: [
        { title: "选择规则", items: ["账号是可选的：不选=仅本地导出，制作与下载成片不受影响；要发布时再绑定即可。", "选择多个账号时，每个账号各自生成一条发布记录、各自确认。", "某个账号已提交，不会让另一个账号被跳过。"] },
        { title: "发布前", items: ["选择账号只决定视频要发给谁。", "在项目里核对成片、账号和可见范围。能否直接发布，还取决于该账号是否支持投稿。"] },
      ],
      tip: "归属账号可以在项目里调整，但会作废旧的审核与发布预审。",
    },
    "ai-review": {
      eyebrow: "GUIDE / AI 预审",
      title: "AI 预审是怎么来的？",
      lead: "默认是内置离线规则审阅，不是生成式大模型；报告会标明提供方。",
      groups: [
        { title: "它检查什么", items: ["制作 QA 与交付包是否通过。", "绝对化承诺/站外导流用词、事实来源、AI 声明、标题封面与目标账号。", "使用 OpenAI 兼容或本地 Agent CLI 时，才会调用模型给出结构化审核项。"] },
        { title: "它不是什么", items: ["不是事实核查，也不是平台审核结论。", "不会自动通过人工审核，也不会自动发布。"] },
      ],
    },
    "human-review": {
      eyebrow: "GUIDE / 人工审核",
      title: "人工审核要确认什么？",
      lead: "AI 提醒是输入，最终由你负责决定。",
      groups: [
        { title: "你怎么做", items: ["看 AI 提醒，必要时打开成片或交付包核对。", "「人工审核通过」进入发布；「退回修改」可填写原因。", "审核人默认记为本机操作者，也可以填写负责人姓名。"] },
        { title: "有效期", items: ["结论只对当前版本有效：改脚本、重新制作、换归属账号都会失效。", "重新运行 AI 预审也会重置人工结论。", "人工通过只表示同意进入发布，不等于已经提交。"] },
      ],
      tip: "最多点一次通过：通过后仍需在发布阶段逐账号确认。",
    },
    "rework": {
      eyebrow: "GUIDE / 退回之后",
      title: "退回修改之后，谁在做、做完会怎样？",
      lead: "退回不会让 AI 在后台悄悄继续。每一步由谁来做，页面都会写清楚。",
      groups: [
        { title: "退回后立刻发生什么", items: ["审核结论改为「已退回」，AI 预审不会自动重跑，也不会有隐藏的后台任务继续改稿或投稿。", "项目页顶部会出现「退回处理」卡，原样保留你的退回意见与审核人、时间。"] },
        { title: "修改方式与意见去向", items: ["让 AI 按意见重写并重做：涉及口播、结构、画面风格等意见时，需要配置在线模型或本机 Agent。AI 会参考上一版脚本逐条改写，再重新配音、制作成片、质检并生成新的 AI 预审，完成后停下来等你审核。", "只涉及 LOGO、应用名、页眉等品牌标识的意见由渲染器直接负责：保留原脚本并用当前「小芽」品牌层重新渲染，不调用大模型，也不会把“LOGO 已换新”写进口播。", "自己编辑脚本与分镜：保存后旧成片和旧审核失效，再点「开始制作」重新生成。"] },
        { title: "会不会自动发布", items: ["不会。只有你在新的审核里再次通过，并到发布阶段逐账号确认，才可能提交。", "改写会替换当前脚本并清空旧成片与审核；模型和配音调用可能产生费用。"] },
      ],
      tip: "如果项目属于「AI 委托」，退回后 AI 同样会停下；修改并保存后，到项目页点「重新交给托管」才会继续。",
    },
    "publish-safety": {
      eyebrow: "GUIDE / 发布安全",
      title: "发布是怎么被保护的？",
      lead: "预审只是冻结方案；真正提交是另一件事。",
      groups: [
        { title: "发布预审", items: ["为每个归属抖音号各冻结一条记录：成片、封面、标题、简介、话题、可见范围与账号。", "预审本身不上传；内容或归属账号变化后旧预审失效。"] },
        { title: "真实提交", items: ["需要操作者逐账号显式确认。默认策略下，工作台和 MCP 不提供真实提交；在终端用 publish execute --confirm 或主动开启策略后才可提交。", "已提交≠公开可见，请到平台核对审核状态。", "结果未知时不会自动重试；已提交记录再次执行也不会重发。"] },
      ],
    },
    "account-channels": {
      eyebrow: "抖音账号",
      title: "登录后能做什么？",
      lead: "用抖音扫码，小芽会读取账号资料和近期作品。若这台电脑上已经登录，直接点「同步当前账号」。",
      groups: [
        { title: "管理多个账号", items: ["一次只能登录一个抖音号。切换后，原账号的项目和发布记录仍保留。", "两个卡片是同一个抖音号？同步后选中旧记录，确认是同一个号再关联。"] },
        { title: "准备发布", items: ["在项目里选择目标账号、检查视频。扫码只授权读取资料和作品，能否直接提交还取决于发布工具。", "没有可用的发布工具时，可以用抖音 App 自行上传成片。"] },
      ],
    },
    "tikhub-token": {
      eyebrow: "GUIDE / TikHub Token",
      title: "接入你自己的 TikHub",
      lead: "TikHub 仅用于外部对标。自己的作品与收藏直接用官方 CLI，不需要 Token。配置环境变量即可，不用把 Token 填进页面或项目文件。",
      groups: [
        { title: "三步启用（仅外部对标）", items: ["在「抖音数据 → 我的数据」直接读取自己的作品与收藏，无需这一步。", "额外看别人的公开数据时，在 TikHub 用户中心创建自己的 API Token，并设置 TIKHUB_API_KEY（或 config.toml 的 [tikhub].api_key_env）。", "重启工作台 / CLI；状态显示已配置后外部查询才可用。"] },
        { title: "安全", items: ["Token 只进入 Authorization: Bearer 请求头。", "不写入 config.toml、SQLite、项目、日志或页面。", "未配置 Token 时不会查询 TikHub（包括旧缓存）；需要时重新配置自己的 Key 再查。"] },
      ],
      code: "$env:TIKHUB_API_KEY = \"你的 TikHub Token\"\n# 然后在同一个终端重启：frameflow --workspace .\\demo-workspace studio",
      docs: { label: "TikHub 接口文档", url: "https://docs.tikhub.io/186826219e0" },
    },
    "tikhub-cache": {
      eyebrow: "GUIDE / 本地缓存",
      title: "为什么第二次查询更快？",
      lead: "相同操作 + 相同规范化参数会直接读本地 SQLite 缓存，不再请求 TikHub。",
      groups: [
        { title: "默认规则", items: ["缓存默认永不过期；同一信息不会自动重复获取或重复计费。", "只有勾选强制刷新、清空缓存后，或配置的 cache_ttl_secs 到期才重新请求。", "翻页 cursor、数量、排序、渠道不同，就是新的查询。"] },
        { title: "可靠性与清理", items: ["同一工作台内并发相同查询只发起一次上游请求；失败不写入/不覆盖缓存。", "刷新失败时旧缓存保留。", "清空缓存只在本地删条目，不影响项目、账号、审核或发布记录；之后相同查询会重新请求。"] },
      ],
      tip: "不同的独立 CLI 进程同时首次查询同一条信息时没有跨进程锁，请避免并行冷启动。",
    },
    "tikhub-billing": {
      eyebrow: "GUIDE / 计费",
      title: "TikHub 查询会收费吗？",
      lead: "TikHub 是第三方计费数据服务。每次真实调用它的接口，都可能产生一次费用。",
      groups: [
        { title: "不会请求 TikHub 的情况", items: ["自己的作品、收藏和互动：走官方 CLI，不需要 TikHub。", "相同外部查询命中本地缓存。", "未配置自己的 Token：不会查询外部，包括旧缓存；清空本地缓存或参数校验失败也不会联网。"] },
        { title: "会再次请求的情况", items: ["勾选「强制刷新」并查询。", "清空缓存后再次查询相同信息。", "配置了 cache_ttl_secs，并且缓存已到期。"] },
      ],
      tip: "需要最新数据时再强制刷新；默认优先读缓存。",
      docs: { label: "TikHub 接口文档", url: "https://docs.tikhub.io/186826219e0" },
    },
    "tikhub-inputs": {
      eyebrow: "GUIDE / 参数",
      title: "这些 ID 从哪里来？",
      lead: "TikHub 要的是平台 ID，不是昵称或整段分享文字。",
      groups: [
        { title: "作品 ID · aweme_id", items: ["抖音作品链接 /video/<数字> 中的数字。这里应填外部公开作品；自己的作品请到「我的数据」。"] },
        { title: "用户 sec_user_id", items: ["要查询的外部对标账号的公开标识，不是昵称或抖音号，也不是已登记的本机账号。"] },
        { title: "翻页", items: ["cursor / max_cursor 第一页填 0，下一页填上次返回的同名字段。", "count 保持默认 20，不要超过 20。"] },
      ],
    },
    "health": {
      eyebrow: "GUIDE / 运行环境",
      title: "这些检查说明什么？",
      lead: "只反映本机配置与可用性，不代表平台审核或发布成功。",
      groups: [
        { title: "怎么看", items: ["绿色可用；黄色提醒通常不影响制作；红色错误需要先处理。", "「需登录」只说明某个平台账号没有有效登录，不会伪造成功。", "查看完整诊断可看到每一项的具体细节。"] },
      ],
    },
    "assets": {
      eyebrow: "GUIDE / 素材库",
      title: "素材是怎么管理的？",
      lead: "登记一次，按适用范围复用；原文件保持不变。",
      groups: [
        { title: "自动处理", items: ["文件复制到工作区 assets/blobs，按内容哈希去重；重复登记只合并标签与许可。", "可登记图片、视频、音频、音乐、文档或其他文件；文本/文档内容会进入知识检索。"] },
        { title: "适用范围", items: ["每个素材可设为全部项目、指定项目或指定抖音账号。", "做某个项目时，只能看到并使用：全部项目 + 指定本项目 + 指定所属抖音账号的素材。", "被项目脚本引用的素材不能直接移除，也不能缩小到不再支持引用它的项目。"] },
      ],
    },
    "asset-scope": {
      eyebrow: "GUIDE / 素材适用范围",
      title: "素材能给哪些项目用？",
      lead: "每个素材有一个适用范围；项目只能使用支持它的素材。",
      groups: [
        { title: "三种范围", items: ["全部项目：任何项目都可以使用。", "指定项目：只给勾选的项目使用。", "指定抖音账号：项目的所有目标账号都需要被勾选，避免共用成片时误用专属资料。"] },
        { title: "项目可用素材", items: ["项目详情显示「本项目可用素材」数量，点击查看筛选后的素材库。", "制作、改脚本、调整项目归属账号时都会强制校验；引用不支持当前项目的素材会被拒绝。", "若缩小范围会让已引用它的项目不可用，会先拒绝；请在项目里移除引用后再改。"] },
      ],
      tip: "素材页顶部「可用范围」可以按项目查看：只显示该项目真正能用的素材。",
    },
    "knowledge": {
      eyebrow: "GUIDE / 知识库",
      title: "知识库怎么用？",
      lead: "Wiki 式知识卡片 + 素材索引，本地混合检索，不需要外部向量库或模型。",
      groups: [
        { title: "知识从哪来", items: ["新建知识卡片：写事实、品牌口径、产品要点、口播规范。", "素材自动入库为可检索条目：名称、标签、许可、来源，以及文档/文本素材的正文内容（前 20,000 字）。", "卡片可关联素材；检索命中一边时会带出标签或素材相关的另一边（一跳）。"] },
        { title: "怎么检索", items: ["选择项目后，只搜：全部项目 + 指定本项目 + 指定所属账号的知识与素材。", "不选项目时只搜全局资料，避免项目或账号专属资料泄露到无关查询。", "本地混合排序：中文二元组/英文词加权 BM25 + 精确短语加分 + 标签/关联素材扩展；结果可追溯到卡片或素材。"] },
        { title: "与 AI 的关系", items: ["检索结果是带编号 [1]、来源与摘录的上下文，可复制给模型。", "使用 OpenAI 兼容或本地 Agent CLI 生成脚本时，会自动注入当前项目适用的检索上下文，并要求引用编号；内置提纲不调用模型。", "知识库本身不生成答案、不调查外部事实；请在卡片里写可靠资料与来源。"] },
      ],
      tip: "先给项目选对归属账号和素材/卡片范围，检索与脚本生成只会看到这个项目该看的内容。",
    },
  };
  const STATUSES = {
    prepared: ["待确认", "shield"],
    dry_run: ["已预演", "terminal"],
    submitted: ["已提交 · 待审核", "check-circle"],
    failed: ["发布失败", "alert-circle"],
    needs_auth: ["需要重新授权", "key"],
    outcome_unknown: ["结果未知 · 需核对", "alert-triangle"],
  };
  const HEALTH_LABEL = { ready: "可用", warning: "提醒", error: "错误", auth_required: "需登录", unknown: "未知" };
  const HEALTH_ICON = { ready: "check-circle", warning: "alert-triangle", error: "alert-circle", auth_required: "key", unknown: "info" };
  const THEME_INFO = {
    midnight: ["午夜工作室", "深墨蓝 × 青柠高光"],
    paper: ["纸感编辑", "暖纸色 × 朱砂印"],
    ember: ["琥珀片场", "暖黑 × 琥珀色"],
  };
  const KIND_INFO = {
    image: ["图片", "image"],
    video: ["视频", "video"],
    audio: ["音频", "audio"],
    music: ["音乐", "music"],
    document: ["文档", "document"],
    other: ["其他", "other"],
  };
  const VIEW_META = {
    agents: ["AGENT TEAM", "智能体编排"],
    mandates: ["MANDATES", "AI 委托"],
    settings: ["SETTINGS", "设置"],
    overview: ["OVERVIEW", "首页"],
    projects: ["PROJECTS", "项目"],
    project: ["PROJECT / FLOW", "项目工作台"],
    accounts: ["ACCOUNTS", "抖音账号"],
    "interest-cards": ["INTEREST CARDS", "兴趣卡"],
    tikhub: ["DOUYIN DATA", "抖音数据"],
    "douyin-data": ["DOUYIN DATA", "抖音数据"],
    trash: ["TRASH", "回收站"],
    knowledge: ["KNOWLEDGE", "知识库"],
    assets: ["ASSETS", "素材库"],
    publications: ["PUBLICATIONS", "发布记录"],
  };
  const VISIBILITY_LABEL = { public: "公开", private: "仅自己可见", friends: "好友可见" };

  function icon(name, cls = "") {
    return `<svg class="icon${cls ? " " + cls : ""}" viewBox="0 0 24 24" aria-hidden="true"><use href="#i-${name}"></use></svg>`;
  }

  function esc(value) {
    return String(value == null ? "" : value)
      .replaceAll("&", "&amp;")
      .replaceAll("<", "&lt;")
      .replaceAll(">", "&gt;")
      .replaceAll('"', "&quot;")
      .replaceAll("'", "&#39;");
  }

  function safeTheme(project) {
    const theme = project?.style?.theme;
    return ["midnight", "paper", "ember"].includes(theme) ? theme : "midnight";
  }

  function projectTitle(project) {
    return project?.script?.title || project?.name || project?.topic || project?.id || "未命名项目";
  }

  function accountById(id) {
    return (STATE.summary?.accounts || []).find((account) => account.id === id) || null;
  }

  function accountChannel(account) {
    if (!account) return "未知";
    if ((STATE.summary?.bridge_accounts || []).includes(account.id)) return "已连接发布工具";
    if (account.metadata?.source === "official_cli") return account.metadata.current_official_login ? "当前登录" : "已保存，未登录";
    return "仅保存账号信息";
  }

  /// Four-phase flow: create -> produce -> review (AI + human) -> publish.
  function flowInfo(project, publications = STATE.publications) {
    const own = (publications || []).filter((publication) => publication.project_id === project.id);
    const targets = project.target_account_ids || [];
    const sent = own.filter(p => p.status === "submitted");
    const sentCount = targets.filter(id => sent.some(p => p.account_id === id)).length;
    const submitted = targets.length ? sentCount === targets.length : Boolean(sent.length);
    const unknown = own.some(p => p.status === "outcome_unknown");
    const locked = Boolean(sent.length || unknown);
    const produced = Boolean(project.qa?.passed && project.artifacts?.package);
    const review = project.review || {};
    const ai = review.ai || null;
    const human = review.human || { decision: "pending" };
    const aiCurrent = Boolean(ai && review.subject_hash && ai.subject_hash === review.subject_hash);
    const humanCurrent = Boolean(review.subject_hash && human.subject_hash === review.subject_hash);
    const approved = Boolean(produced && aiCurrent && human.decision === "approved" && humanCurrent && ai.risk_level !== "high");
    const rejected = Boolean(produced && human.decision === "rejected" && humanCurrent);
    const current = submitted ? 4 : approved || locked ? 3 : produced ? 2 : 1;
    return { own, submitted, produced, review, ai, human, aiCurrent, humanCurrent, approved, rejected, current, locked, unknown, sentCount };
  }

  // Project membership is explicit. Account ownership alone never implies delegation.
  function managedProject(project, info = flowInfo(project)) {
    const m = STATE.mandates.find(order => order.days?.some(day => day.projects?.includes(project.id)));
    if (!m) return null;
    const mode = m.spec?.approval || 'legacy';
    const legacy = mode === 'legacy';
    const active = m.status === 'active';
    const paused = m.status === 'paused';
    if (legacy) {
      if (!m.spec?.auto_produce || (!active && !paused) || info.produced || info.locked ||
          m.days.some(day => day.production_completed?.includes(project.id))) return null;
    } else if (!['full','video','auto'].includes(mode)) return null;
    const gate = m.gate?.project_id === project.id ? m.gate : null;
    const ownStep = m.current_project === project.id;
    // Only the in-process worker's transient activity counts as live. An old
    // checkpoint left on disk after the app closed is not "still working".
    const activity = m.activity && m.activity.running ? m.activity : null;
    const state = { m, mode, legacy, gate, label: '托管中', note: '', action: '查看进度', stage: 'running' };
    const show = (stage,label,note,action='查看进度') => ({...state,stage,label,note,action});
    if (info.unknown) return show('unknown','提交结果待核对','请到抖音核对作品，避免重复提交。','核对结果');
    if (info.submitted || m.days.some(day=>day.published?.includes(project.id))) return show('sent','托管已提交','是否公开请到抖音查看。','查看记录');
    if (!active && !paused) return show('ended','托管已结束','此项目保留在原方案中。');
    if (gate?.kind === 'blocked' || (legacy && m.error)) {
      return show('blocked','AI 遇到问题，已停下',legacy ? legacyBlockReason(m) : gate?.message || m.error || '请检查设置后再继续。','查看原因');
    }
    if (paused) return show('paused','AI 已暂停，等你恢复',m.error || '可在 AI 委托中查看并恢复方案。恢复前不会有任何 AI 任务运行。');
    if (gate?.kind === 'materials') return show('materials','等你确认素材',gate.message || '请确认脚本、画面和配乐。批准后小芽才会自动制作。','查看素材');
    if (gate?.kind === 'video') {
      if (gate.rejected || info.rejected || info.ai?.risk_level === 'high') {
        return show('changes','已退回 · 等你修改',gate.rejected ? gate.message : 'AI 已停下，不会自行改稿。请按退回意见修改并保存，再交回托管重做与预审。','查看意见');
      }
      return show('video','等你审核成片',gate.message || '请查看成片及预审意见，由你决定是否通过。','查看成片');
    }
    if (m.gate || (m.current_project && !ownStep)) {
      return show('queued','等待运营', activity ? `同一账号一次只处理一个项目；AI 正在处理「${activity.label}」。` : '今日计划还没完成。点「继续今日计划」让 AI 接着做。');
    }
    const checkpoint = ownStep && ({script:'准备脚本与素材',produce:'配音并制作成片',review:'AI 预审成片',publish:'提交作品',plan:'规划今日选题',sync:'同步作品数据'})[m.checkpoint];
    const phase = (activity && activity.label) || checkpoint || (info.produced ? '成片已就绪' : project.artifacts?.voice ? '配音已就绪' : project.script ? '脚本已就绪' : '等待安排');
    if (activity) {
      return show('running',`${legacy ? '自动制作' : 'AI 正在处理'} · ${phase}`,legacy ? '成片制作后由你审核和发布；现在小芽确实在后台处理。' : '这是真实的后台任务，进度会自动更新；完成后会停下来等你。');
    }
    return show('running',`AI 已停下 · ${phase}`,legacy ? '自动制作还没完成。请到「AI 委托」让 AI 接着做，或手动制作成片。' : '今日计划还没完成。点「继续今日计划」让 AI 接着做，重试可能再次计费。运行之前不会有任何 AI 任务在后台处理。');
  }

  function flowLabel(project, publications = STATE.publications) {
    const info = flowInfo(project, publications);
    const managed = managedProject(project,info);
    if (managed) return managed.label;
    if (info.unknown) return "提交结果待核对";
    if (info.submitted) return "已提交";
    if (info.sentCount) return `已提交 ${info.sentCount}/${project.target_account_ids.length} 个账号`;
    if (info.current === 3) return "待发布";
    if (info.current === 2) {
      if (!info.aiCurrent) return "待 AI 预审";
      if (info.ai?.risk_level === "high") return "AI 高风险，需修改";
      if (info.human.decision === "rejected") return "已退回 · 等你修改";
      if (info.human.decision === "approved") return "待发布";
      return "待人工审核";
    }
    return project.script ? "待制作" : "草稿";
  }

  function flowKey(project, publications = STATE.publications) {
    const info = flowInfo(project, publications);
    const managed = managedProject(project,info);
    if (managed?.stage === 'sent') return 'published';
    if (['materials','video','changes'].includes(managed?.stage)) return 'review';
    if (info.submitted) return "published";
    if (info.current === 3) return "publish";
    if (info.current === 2) return "review";
    return "produce";
  }

  function flowTrack(project, publications = STATE.publications) {
    const info = flowInfo(project, publications);
    return FLOW_STEPS.map(([, label], index) => {
      const done = info.submitted || index < info.current;
      const current = !info.submitted && index === info.current;
      return `<div class="stage-step${done ? " is-done" : ""}${current ? " is-current" : ""}"><span class="stage-dot">${done ? icon("check") : index + 1}</span><span class="stage-label">${esc(label)}</span></div>`;
    }).join("");
  }

  // 统一五步流程与小步骤（数据来自 /api/projects/<id> 的 workflow 字段）。
  // 大步骤沿用固定 5 步；视频「制作」下固定展示 3.1 台本制作 … 3.6 成片。
  const WORKFLOW_STATE_LABEL = { done: "已完成", current: "当前阶段", todo: "待开始", blocked: "需先处理" };
  function workflowStateOf(value) {
    return ["done", "current", "todo", "blocked"].includes(value) ? value : "todo";
  }

  function workflowSubstepHtml(substep) {
    const state = workflowStateOf(substep?.state);
    const glyph = state === "done" ? icon("check") : state === "blocked" ? icon("alert-triangle") : esc(substep?.code || "");
    return `<li class="wf-substep wf-substep--${esc(state)}">
      <span class="wf-substep-node">${glyph}</span>
      <span class="wf-substep-copy">
        <span class="wf-substep-title"><strong>${esc(substep?.code || "")} ${esc(substep?.label || "")}</strong><em>${esc(substep?.state_label || WORKFLOW_STATE_LABEL[state] || state)}</em></span>
        <span class="wf-substep-summary">${esc(substep?.summary || "")}</span>
      </span>
    </li>`;
  }

  function workflowStagesHtml(workflow, currentLabel = "") {
    const stages = Array.isArray(workflow?.stages) ? workflow.stages : [];
    if (!stages.length) return "";
    const activeFound = stages.findIndex((stage) => ["current", "blocked"].includes(workflowStateOf(stage?.state)));
    const activeIndex = activeFound >= 0 ? activeFound : stages.length - 1;
    const steps = stages.map((stage, index) => {
      const state = workflowStateOf(stage?.state);
      const substeps = Array.isArray(stage?.substeps) ? stage.substeps : [];
      const doneCount = substeps.filter((substep) => substep?.state === "done").length;
      const glyph = state === "done" ? icon("check") : state === "blocked" ? icon("alert-triangle") : String(index + 1);
      const substepHint = substeps.length ? ` · 小步骤 ${doneCount}/${substeps.length}` : "";
      const stateText = `${stage?.state_label || WORKFLOW_STATE_LABEL[state] || state}${substepHint}`;
      return `<li class="wf-step wf-step--${esc(state)}" title="${esc(`${stage?.label || ""}：${stateText}`)}"${state === "current" ? ' aria-current="step"' : ""}>
        <span class="wf-step-node">${glyph}</span>
        <span class="wf-step-label">${index + 1}. ${esc(stage?.short_label || stage?.label || "")}</span>
        <span class="wf-step-state">${esc(stateText)}</span>
      </li>`;
    }).join("");
    const details = stages.map((stage, index) => {
      const state = workflowStateOf(stage?.state);
      const substeps = Array.isArray(stage?.substeps) ? stage.substeps : [];
      const doneCount = substeps.filter((substep) => substep?.state === "done").length;
      const stateText = `${stage?.state_label || WORKFLOW_STATE_LABEL[state] || state}${substeps.length ? ` · ${doneCount}/${substeps.length} 小步` : ""}`;
      return `<details class="wf-stage-detail wf-stage-detail--${esc(state)}"${index === activeIndex ? " open" : ""}>
        <summary>
          <span class="wf-detail-index">${index + 1}</span>
          <strong>${esc(stage?.label || "")}</strong>
          <span class="wf-detail-state">${esc(stateText)}</span>
          ${icon("chevron-down")}
        </summary>
        <p class="wf-detail-summary">${esc(stage?.summary || "")}</p>
        ${substeps.length ? `<ol class="wf-substeps">${substeps.map(workflowSubstepHtml).join("")}</ol>` : ""}
      </details>`;
    }).join("");
    return `<div class="stage-block stage-block--flow workflow-flow">
      <div class="overline">五步流程 <span class="stage-current-label">${esc(currentLabel || workflow?.project?.status || "")}</span></div>
      <ol class="wf-steps" aria-label="五步流程">${steps}</ol>
      <div class="wf-stage-details">${details}</div>
    </div>`;
  }

  const WORK_LABEL = {
    generate: "正在重新生成脚本",
    produce: "正在制作成片",
    review: "正在运行 AI 预审",
    "rework-script": "正在按退回意见改写脚本",
    "rework-produce": "正在重新制作成片",
  };
  const STAGE_WORK_LABEL = {
    prepare: "正在整理今日任务",
    sync: "正在同步作品数据",
    plan: "正在规划今日选题",
    script: "正在准备脚本与素材",
    produce: "正在配音并制作成片",
    review: "正在做 AI 预审",
    publish: "正在提交作品",
  };

  function workingEntry(id) {
    const value = STATE.working.get(id);
    if (!value) return null;
    return typeof value === "string" ? { kind: value } : value;
  }

  function workingLabel(entry) {
    return WORK_LABEL[entry?.kind] || STAGE_WORK_LABEL[entry?.stage] || "正在处理";
  }

  function elapsedSince(value) {
    const started = typeof value === "number" ? value : Date.parse(value || "");
    if (!Number.isFinite(started)) return "";
    const total = Math.max(0, Math.floor((Date.now() - started) / 1000));
    const minutes = Math.floor(total / 60);
    const seconds = total % 60;
    return minutes >= 60
      ? `${Math.floor(minutes / 60)}:${String(minutes % 60).padStart(2, "0")}:${String(seconds).padStart(2, "0")}`
      : `${String(minutes).padStart(2, "0")}:${String(seconds).padStart(2, "0")}`;
  }

  // Who owns the next move on a project? "ai" requires evidence that a task is
  // executing right now (foreground STATE.working or the mandate worker's
  // transient activity). Everything else names the human step explicitly.
  function projectAttention(project, info = flowInfo(project), operation = managedProject(project, info)) {
    const projectHref = `#/projects/${encodeURIComponent(project.id)}`;
    const item = (owner, tone, priority, label, detail, cta, href = projectHref) => ({ owner, tone, priority, label, detail, cta, href });
    const working = workingEntry(project.id);
    if (working) {
      return item("ai", "ai", 15, workingLabel(working), "AI 正在处理，完成后会自动回到这里；期间可以离开这一页。", "查看进度");
    }
    if (operation) {
      const { m, gate, stage, legacy } = operation;
      const live = m.activity && m.activity.running ? m.activity : null;
      if (stage === "sent" || stage === "ended") return null;
      if (stage === "unknown") return item("human", "danger", 100, "提交结果待核对", "请到抖音核对作品，避免重复提交。", "核对结果");
      if (stage === "blocked") {
        return item("human", "danger", 86, "AI 遇到问题，已停下", legacy ? legacyBlockReason(m) : gate?.message || m.error || "请检查设置后再继续。", "查看原因");
      }
      if (stage === "paused") {
        return item("human", "warn", 70, "AI 已暂停，等你恢复", m.error || "恢复后小芽才会继续按方案执行；现在没有 AI 任务在运行。", "去 AI 委托", "#/mandates");
      }
      if (stage === "changes") {
        return item("human", "warn", 97, "已退回 · 等你修改", gate?.rejected ? gate.message : "AI 已停下，不会自行改稿。按退回意见修改并保存后，交回托管才会重做。", "去修改");
      }
      if (stage === "materials") return item("human", "warn", 80, "等你确认素材", gate?.message || "请确认脚本、画面和配乐，批准后小芽才会自动制作。", "去确认");
      if (stage === "video") return item("human", "warn", 81, "等你审核成片", gate?.message || "看过成片和预审意见后，由你决定是否通过。", "去审核");
      if (stage === "queued") {
        if (live) return item("ai", "ai", 15, "AI 正在处理其他任务", "同一账号一次只处理一个项目，完成后会轮到这里。", "查看进度", "#/mandates");
        return item("human", "warn", 66, "AI 已停下，等你继续", "今日计划还没完成。点「继续今日计划」让 AI 接着做，重试可能再次计费。", "去 AI 委托", "#/mandates");
      }
      if (stage === "running") {
        if (live) {
          return item("ai", "ai", 15, `AI ${live.label || STAGE_WORK_LABEL[live.stage] || "正在处理"}`, "这是真实的后台任务，完成后会自动更新。你可以离开这一页。", "查看进度");
        }
        if (m.status === "active") {
          const mine = m.current_project === project.id;
          return item("human", "warn", 68, "AI 已停下，等你继续", mine ? "这一步还没完成。点「继续今日计划」让 AI 接着做，重试可能再次计费。" : "今日计划还没完成。点「继续今日计划」让 AI 接着做。", "去 AI 委托", "#/mandates");
        }
        return null;
      }
    }
    if (info.unknown) return item("human", "danger", 100, "提交结果待核对", "有账号的提交结果未知；请先到抖音核对，系统不会自动重试。", "核对结果");
    if (info.submitted) return null;
    if (info.sentCount) {
      const remaining = (project.target_account_ids || []).length - info.sentCount;
      return item("human", "warn", 64, `还有 ${remaining} 个账号待提交`, "已提交的账号不会重复发送，其余账号需要逐条确认。", "继续发布");
    }
    if (info.produced) {
      if (!info.aiCurrent) return item("human", "warn", 52, "等你运行 AI 预审", "成片已生成，但当前版本的 AI 预审还没完成。", "运行 AI 预审");
      if (info.ai?.risk_level === "high") return item("human", "danger", 92, "AI 预审高风险，需修改", "高风险项未通过前不能人工通过。请修改内容后重新制作并预审。", "去修改");
      if (info.rejected) return item("human", "warn", 96, "已退回 · 等你修改", "AI 已停下，不会自动继续。按退回意见修改并重新制作后，它才会再次预审。", "按意见修改");
      if (info.human.decision === "approved") return item("human", "ok", 62, "审核已通过，等你发布", "选好可见范围，预览后逐个账号确认提交。", "去发布");
      return item("human", "warn", 78, "成片已就绪，等你审核", "AI 预审已完成。看过成片和提醒后，由你决定是否通过。", "去审核");
    }
    return item("human", "warn", 45, project.script ? "脚本已就绪，等你制作" : "等你开始制作", "AI 不会自动开始。点「开始制作」后，本机才会生成配音、画面、成片并预审。", "去制作");
  }

  function attentionSort(a, b) {
    return (b.priority - a.priority) || String(b.updated_at || "").localeCompare(String(a.updated_at || ""));
  }

  function projectAttentionList() {
    return STATE.projects
      .map((project) => {
        const info = flowInfo(project);
        const operation = managedProject(project, info);
        const note = projectAttention(project, info, operation);
        return note ? { project, info, operation, note, priority: note.priority, updated_at: project.updated_at } : null;
      })
      .filter(Boolean)
      .sort(attentionSort);
  }

  function liveAiItems() {
    const items = [];
    for (const [id, value] of STATE.working) {
      const entry = typeof value === "string" ? { kind: value } : value;
      const project = projectById(id);
      items.push({
        source: "foreground",
        projectId: id,
        title: project ? projectTitle(project) : "项目",
        label: workingLabel(entry),
        since: entry.startedAt || Date.now(),
        href: `#/projects/${encodeURIComponent(id)}`,
      });
    }
    for (const m of STATE.mandates) {
      if (!m.activity?.running) continue;
      const projectId = m.activity.project_id || m.current_project || "";
      const project = projectId ? projectById(projectId) : null;
      items.push({
        source: "mandate",
        mandateId: m.id,
        projectId,
        title: project ? projectTitle(project) : (m.spec?.goal || "AI 委托"),
        label: m.activity.label || STAGE_WORK_LABEL[m.activity.stage] || "正在处理",
        since: m.activity.since,
        href: projectId ? `#/projects/${encodeURIComponent(projectId)}` : "#/mandates",
      });
    }
    if (typeof AGENTS_STATE !== "undefined") {
      for (const project of AGENTS_STATE.overview?.projects || []) {
        const activity = project.activity;
        if (!activity?.running) continue;
        items.push({
          source: "team",
          projectId: project.id,
          title: project.title || "项目",
          label: activity.label || "智能体正在处理",
          since: activity.since,
          href: `#/agents/projects/${encodeURIComponent(project.id)}`,
        });
      }
    }
    return items;
  }

  function platformForPublication(publication) {
    const account = accountById(publication.account_id);
    if (account || publication.account_id) {
      return { name: "抖音", channel: publication.platform === "douyin" ? "官方工具" : "其他发布工具", icon: "video" };
    }
    return publication.platform === "douyin"
      ? { name: "抖音", channel: "官方工具", icon: "video" }
      : { name: "其他发布工具", channel: "未关联账号", icon: "video" };
  }

  function fmtDate(value) {
    if (!value) return "—";
    const date = new Date(value);
    if (Number.isNaN(date.getTime())) return String(value);
    return new Intl.DateTimeFormat("zh-CN", { month: "2-digit", day: "2-digit", hour: "2-digit", minute: "2-digit", hour12: false }).format(date);
  }

  function fmtBytes(bytes) {
    const n = Number(bytes) || 0;
    if (n >= 1024 * 1024 * 1024) return `${(n / 1024 / 1024 / 1024).toFixed(2)} GB`;
    if (n >= 1024 * 1024) return `${(n / 1024 / 1024).toFixed(1)} MB`;
    if (n >= 1024) return `${(n / 1024).toFixed(1)} KB`;
    return `${n} B`;
  }

  function fmtClock(ms) {
    const total = Math.max(0, Math.floor(ms / 1000));
    return `${String(Math.floor(total / 60)).padStart(2, "0")}:${String(total % 60).padStart(2, "0")}`;
  }

  function fmtDuration(ms) {
    if (ms == null) return "";
    const seconds = Math.round(Number(ms) / 1000);
    return seconds >= 60 ? `${Math.floor(seconds / 60)} 分 ${seconds % 60} 秒` : `${seconds} 秒`;
  }

  function fileExt(name) {
    const match = String(name || "").match(/\.([a-zA-Z0-9]{1,8})$/);
    return match ? match[1].toUpperCase() : "FILE";
  }

  function coverHtml(project, { portrait = false, note = true, useImage = true } = {}) {
    const script = project?.script || {};
    const cover = script.cover || {};
    const theme = safeTheme(project);
    const eyebrow = cover.eyebrow || "小芽原创";
    const title = cover.title || script.title || projectTitle(project);
    const subtitle = cover.subtitle || "";
    let img = "";
    if (useImage && project?.artifacts?.cover) {
      const src = mediaUrl(`/api/projects/${encodeURIComponent(project.id)}/files/cover?v=${encodeURIComponent(project.updated_at || "")}`);
      img = `<img class="cover-img" src="${src}" alt="" loading="lazy" onload="this.classList.add('is-loaded')" onerror="this.style.display='none'">`;
    }
    return `<div class="cover cover--${theme}${portrait ? " cover--portrait" : ""}">
      <div class="cover-glow"></div>
      <div class="cover-fallback"><div class="cover-copy">
        <span class="cover-eyebrow">${esc(eyebrow)}</span>
        <div class="cover-title">${esc(title)}</div>
        ${subtitle ? `<span class="cover-subtitle">${esc(subtitle)}</span>` : ""}
      </div></div>
    ${note ? `<span class="cover-note">小芽${script.scenes?.length ? " / " + String(script.scenes.length).padStart(2, "0") + " SCENES" : ""}</span>` : ""}
      ${img}
    </div>`;
  }

  function healthSummary(checks) {
    const list = Array.isArray(checks) ? checks : [];
    const errors = list.filter((c) => c.status === "error").length;
    const cautions = list.filter((c) => c.status === "warning" || c.status === "auth_required").length;
    if (errors) return { level: "error", text: `${errors} 项环境错误`, errors, cautions };
    if (cautions) return { level: "warn", text: `${cautions} 项提醒`, errors, cautions };
    return { level: "ok", text: "环境就绪", errors, cautions };
  }

  function coverFallbackError(message) {
    return `<div class="state-card"><div class="state-card-icon">${icon("alert-triangle")}</div><h2 class="state-card-title">工作台遇到一点问题</h2><p class="state-card-text">${esc(message)}</p><div class="state-card-actions"><button class="btn btn-primary" type="button" data-action="refresh">${icon("refresh")}重试</button></div></div>`;
  }

  // The desktop window no longer talks to a local HTTP server. Tauri serves
  // custom schemes on http://<scheme>.localhost on Windows and on
  // <scheme>://localhost elsewhere; `ff` is registered in src/main.rs.
  const MEDIA_ORIGIN = navigator.userAgent.includes("Windows") ? "http://ff.localhost" : "ff://localhost";
  function mediaUrl(path) {
    return `${MEDIA_ORIGIN}${path.startsWith("/") ? "" : "/"}${path}`;
  }

  async function api(path, options = {}) {
    const { method = "GET", body } = options;
    const invoke = window.__TAURI__?.core?.invoke;
    if (typeof invoke !== "function") {
      throw new Error("桌面桥不可用：未找到 Tauri invoke。");
    }
    let pending = invoke("api_call", { method, path, body: body === undefined ? null : body });
    if (options.signal) {
      pending = new Promise((resolve, reject) => {
        if (options.signal.aborted) { reject(new DOMException("已取消", "AbortError")); return; }
        const onAbort = () => reject(new DOMException("已取消", "AbortError"));
        options.signal.addEventListener("abort", onAbort, { once: true });
        pending.then(
          (value) => { options.signal.removeEventListener("abort", onAbort); resolve(value); },
          (error) => { options.signal.removeEventListener("abort", onAbort); reject(error); },
        );
      });
    }
    try {
      return await pending;
    } catch (error) {
      const message = error && typeof error === "object" && "message" in error ? error.message : String(error ?? "请求失败");
      const err = new Error(message);
      err.code = (error && error.code) || "IPC_ERROR";
      throw err;
    }
  }

  // ------------------------------------------------------------------
  // Toast + modal primitives
  // ------------------------------------------------------------------

  function toast(message, type = "info", title = "") {
    const region = $("#toast-region");
    if (!region) return;
    const icons = { success: "check-circle", error: "alert-circle", warning: "alert-triangle", info: "info" };
    const titles = { success: "完成", error: "出了点问题", warning: "请注意", info: "提示" };
    const node = document.createElement("div");
    node.className = `toast toast--${type}`;
    node.setAttribute("role", type === "error" ? "alert" : "status");
    node.innerHTML = `<span class="toast-icon">${icon(icons[type] || "info")}</span><div class="toast-copy"><strong class="toast-title">${esc(title || titles[type] || "提示")}</strong><p class="toast-msg">${esc(message)}</p></div><button class="toast-close" type="button" aria-label="关闭通知">${icon("close")}</button>`;
    const remove = () => {
      node.classList.add("is-leaving");
      setTimeout(() => node.remove(), 200);
    };
    $(".toast-close", node)?.addEventListener("click", remove);
    region.appendChild(node);
    setTimeout(remove, type === "error" ? 9000 : 6000);
  }

  function openModal({ eyebrow = "", title, desc = "", body = "", footer = "", size = "md" }) {
    closeModal(true);
    STATE.lastFocus = document.activeElement;
    const root = $("#modal-root");
    root.innerHTML = `<div class="modal-backdrop" data-modal-backdrop>
      <div class="modal-panel modal-${esc(size)}" role="dialog" aria-modal="true" aria-labelledby="modal-title" tabindex="-1">
        <div class="modal-head"><div class="modal-heading">
          ${eyebrow ? `<div class="modal-eyebrow">${esc(eyebrow)}</div>` : ""}
          <h2 class="modal-title" id="modal-title">${esc(title)}</h2>
          ${desc ? `<p class="modal-desc">${esc(desc)}</p>` : ""}
        </div><button class="icon-btn modal-close" type="button" data-action="close-modal" aria-label="关闭对话框">${icon("close")}</button></div>
        <div class="modal-body">${body}</div>
        ${footer ? `<div class="modal-footer">${footer}</div>` : ""}
      </div>
    </div>`;
    document.body.classList.add("modal-open");
    const panel = $(".modal-panel", root);
    const markDirty = () => { panel.dataset.dirty = "true"; };
    panel.addEventListener("input", markDirty);
    panel.addEventListener("change", markDirty);
    const first = $("textarea, input:not([type=radio]):not([type=checkbox]), select, button:not([disabled])", panel);
    (first || panel)?.focus({ preventScroll: true });
  }

  function requestClose() {
    const panel = $("#modal-root .modal-panel");
    if (!panel) return true;
    if ($('[aria-busy="true"], .modal-footer .btn:disabled .spinner, #confirm-ok:disabled', panel)) return false;
    if (panel.dataset.dirty && !window.confirm("还有未保存的内容，确定放弃修改并关闭吗？")) return false;
    closeModal();
    return true;
  }

  function closeModal(keepFocus = false) {
    const root = $("#modal-root");
    if (!root) return;
    if (typeof loginStop === "function") loginStop();
    root.innerHTML = "";
    document.body.classList.remove("modal-open");
    if (!keepFocus && STATE.lastFocus?.isConnected) {
      try { STATE.lastFocus.focus({ preventScroll: true }); } catch (_) {}
    }
    STATE.lastFocus = null;
  }

  function helpButton(topic, extraClass = "") {
    const entry = HELP_TOPICS[topic];
    if (!entry) return "";
    return `<button class="help-btn${extraClass ? " " + extraClass : ""}" type="button" data-action="show-help" data-help="${esc(topic)}" aria-label="帮助：${esc(entry.title)}" title="${esc(entry.title)}">?</button>`;
  }

  function openHelpModal(topicKey) {
    const topic = HELP_TOPICS[topicKey] || HELP_TOPICS["quick-start"];
    const groups = (topic.groups || []).map((group) => `<section class="help-group">${group.title ? `<h3 class="help-group-title">${esc(group.title)}</h3>` : ""}<ul class="help-list">${(group.items || []).map((item) => `<li>${esc(item)}</li>`).join("")}</ul></section>`).join("");
    const code = topic.code ? `<pre class="help-code">${esc(topic.code)}</pre>` : "";
    const tip = topic.tip ? `<div class="help-tip">${icon("info")}<span>${esc(topic.tip)}</span></div>` : "";
    const docs = topic.docs ? `<a class="btn btn-secondary btn-sm" href="${esc(topic.docs.url)}" target="_blank" rel="noopener noreferrer">${icon("external")}${esc(topic.docs.label)}</a>` : "";
    const panel = $("#modal-root .modal-panel");
    if (panel) {
      const prior = $(".inline-guide", panel);
      prior?.remove();
      if (prior?.dataset.topic === topicKey) return;
      const guide = document.createElement("aside");
      guide.className = "inline-guide";
      guide.dataset.topic = topicKey;
      guide.innerHTML = `<div class="inline-guide-head"><strong>${esc(topic.title)}</strong><button type="button" class="btn btn-sm btn-secondary">收起说明</button></div><p>${esc(topic.lead || "")}</p>${tip}${code}${groups}${docs}`;
      const origin = document.activeElement;
      $("button", guide).onclick = () => { guide.remove(); origin?.focus(); };
      $(".modal-body", panel).prepend(guide);
      $("button", guide).focus();
      guide.scrollIntoView({block:"nearest"});
      return;
    }
    openModal({
      eyebrow: topic.eyebrow || "HELP / 帮助",
      title: topic.title,
      desc: topic.lead || "",
      size: "md",
      body: `<div class="help-sheet">${tip}${code}${groups}</div>`,
      footer: `${docs}<button class="btn btn-primary" type="button" data-action="close-modal">知道了</button>`,
    });
  }

  function confirmDialog({ eyebrow = "CONFIRM", title, lead = "", rows = [], note = "", confirmLabel = "确认", danger = false, onConfirm }) {
    const rowsHtml = rows.length
      ? `<div class="confirm-card">${rows.map(([label, value, soft]) => `<div class="confirm-row"><dt>${esc(label)}</dt><dd class="${soft ? "is-soft" : ""}">${esc(value)}</dd></div>`).join("")}</div>`
      : "";
    openModal({
      eyebrow,
      title,
      desc: "",
      size: "sm",
      body: `${lead ? `<p class="confirm-lead">${esc(lead)}</p>` : ""}${rowsHtml}${note ? `<div class="safety-callout ${danger ? "safety-callout--danger" : ""}">${icon(danger ? "alert-triangle" : "shield")}<div><strong>${danger ? "请确认这一步" : "安全边界"}</strong><p>${esc(note)}</p></div></div>` : ""}<div id="confirm-alert" class="form-alert modal-alert" hidden></div>`,
      footer: `<button class="btn btn-secondary" type="button" data-action="close-modal">取消</button><button class="btn ${danger ? "btn-danger" : "btn-primary"}" type="button" id="confirm-ok">${esc(confirmLabel)}</button>`,
    });
    const ok = $("#confirm-ok");
    ok?.addEventListener("click", async () => {
      if (!onConfirm) return;
      ok.disabled = true;
      const original = ok.innerHTML;
      ok.innerHTML = `<span class="spinner"></span>处理中…`;
      try {
        await onConfirm();
        if (ok.isConnected) closeModal();
      } catch (error) {
        ok.disabled = false;
        ok.innerHTML = original;
        const alert = $("#confirm-alert");
        if (alert) {
          alert.hidden = false;
          alert.innerHTML = `${icon("alert-circle")}<span>${esc(error.message || error)}</span>`;
        } else {
          toast(error.message || String(error), "error");
        }
      }
    });
  }

  // ------------------------------------------------------------------
  // Shell, routing and core data
  // ------------------------------------------------------------------

  function bindShell() {
    $("#menu-toggle")?.addEventListener("click", () => setSidebar(!$("#sidebar")?.classList.contains("is-open")));
    $("#sidebar-close")?.addEventListener("click", () => setSidebar(false));
    $("#sidebar-scrim")?.addEventListener("click", () => setSidebar(false));
    $("#refresh-btn")?.addEventListener("click", () => refreshAll(true));
    $("#health-pill")?.addEventListener("click", openHealthModal);
    window.addEventListener("hashchange", onRoute);
    document.addEventListener("keydown", onKeydown);
    document.addEventListener("click", onDocumentClick);
    document.addEventListener("submit", onDocumentSubmit);
    document.addEventListener("change", onDocumentChange);
  }

  function setSidebar(open) {
    $("#sidebar")?.classList.toggle("is-open", open);
    const scrim = $("#sidebar-scrim");
    if (scrim) scrim.hidden = !open;
    $("#menu-toggle")?.setAttribute("aria-expanded", String(open));
  }

  function onKeydown(event) {
    if (event.key === "Escape" && !event.isComposing) {
      if ($("#modal-root")?.childElementCount) {
        const guide = $(".inline-guide button");
        if (guide) guide.click(); else requestClose();
        event.preventDefault();
      } else if ($("#sidebar")?.classList.contains("is-open")) {
        setSidebar(false);
      }
      return;
    }
    if (event.key === "Tab" && $("#modal-root")?.childElementCount) {
      const focusable = $$("#modal-root button:not([disabled]), #modal-root [href], #modal-root input:not([disabled]), #modal-root textarea:not([disabled]), #modal-root select:not([disabled]), #modal-root [tabindex]:not([tabindex='-1'])").filter((el) => el.offsetParent !== null);
      if (!focusable.length) return;
      const first = focusable[0];
      const last = focusable[focusable.length - 1];
      if (event.shiftKey && document.activeElement === first) {
        last.focus();
        event.preventDefault();
      } else if (!event.shiftKey && document.activeElement === last) {
        first.focus();
        event.preventDefault();
      }
    }
  }

  function renderImageText() {
    const id = STATE.route.id;
    const project = id ? STATE.imageTextProject : null;
    return `<section class="panel"><h1>图文工作台</h1><p>图文稿保存在本地。审核后可导出 HTML。</p><form id="image-text-form" class="form-stack" data-id="${esc(id || "")}"><label class="field"><span class="field-label">标题</span><input class="text-input" name="title" maxlength="100" value="${esc(project?.title || "")}" required></label><label class="field"><span class="field-label">正文</span><textarea class="text-area" name="body" maxlength="12000" rows="12" required>${esc(project?.body || "")}</textarea></label><button class="btn btn-primary" type="submit">保存图文稿</button>${id ? `<button class="btn btn-secondary" type="button" data-action="image-text-review" data-id="${esc(id)}">标记审核通过</button><button class="btn btn-secondary" type="button" data-action="image-text-export" data-id="${esc(id)}">导出 HTML</button>` : ""}<p id="image-text-result" role="status"></p></form></section>`;
  }

  function parseRoute() {
    const raw = (location.hash || "#/overview").replace(/^#\/?/, "");
    const parts = raw.split("/").filter(Boolean).map((part) => {
      try { return decodeURIComponent(part); } catch (_) { return part; }
    });
    if (parts[0] === "projects" && parts[1]) return { view: "project", id: parts[1] };
    if (parts[0] === "agents") {
      if (parts[1] === "teams") return { view: "agents", tab: "teams", id: parts[2] || null };
      if (parts[1] === "projects" && parts[2]) return { view: "agents", tab: "board", id: parts[2] };
      return { view: "agents", tab: "board", id: null };
    }
    if (parts[0] === "image-text") return { view: "image-text", id: parts[1] || null };
    if (parts[0] === "tikhub") return { view: "douyin-data", tab: "external" };
    if (parts[0] === "interest-cards") return parts[1] ? { view: "interest-cards", id: parts[1] } : { view: "interest-cards" };
    // 旧的「能力接入」入口收敛到设置页的「生成与工具」。
    if (parts[0] === "capabilities") return { view: "settings", tab: "generation" };
    if (parts[0] === "settings") return { view: "settings", tab: parts[1] || null };
    if (["projects", "accounts", "douyin-data", "interest-cards", "knowledge", "assets", "publications", "mandates"].includes(parts[0])) return { view: parts[0] };
    if (parts[0] === "trash") return { view: "trash" };
    return { view: "overview" };
  }

  let healthGeneration = 0;
  let lastCheck = 0;
  let coreGeneration = 0;
  async function refreshHealth() {
    const version = ++healthGeneration;
    lastCheck = Date.now();
    try {
      const { checks } = await api("/api/doctor");
      if (version !== healthGeneration || !STATE.summary || settingsUI.diagnosing) return;
      STATE.summary.integrations = checks;
      updateChrome();
      const card = $(".health-panel");
      if (card) card.outerHTML = healthPanel();
      const rows = $("#diagnostic-rows");
      if (rows) rows.innerHTML = diagnosticRows(checks);
    } catch (error) {
      if (version !== healthGeneration) return;
      lastCheck = 0;
      $("#health-pill-text").textContent = "诊断未完成";
      toast(error.message, "warning", "环境诊断未完成，点击右上角重试");
    }
  }

  async function loadCore() {
    const version = ++coreGeneration;
    try {
      const [summary, projectData, assetData, publicationData, knowledgeData, orderData, trashData, contentData] = await Promise.all([
        api("/api/summary?fast=true"),
        api("/api/projects"),
        api("/api/assets"),
        api("/api/publications"),
        api("/api/knowledge"),
        api("/api/mandates"),
        api("/api/trash"),
        api("/api/content/projects").catch((error) => ({ error: error.message || String(error) })),
      ]);
      if (version !== coreGeneration) return false;
      summary.integrations = STATE.summary?.integrations || [];
      STATE.mandates = orderData.mandates || [];
      STATE.summary = summary;
      STATE.projects = projectData.projects || [];
      STATE.assets = assetData.assets || [];
      STATE.publications = publicationData.publications || [];
      STATE.knowledge = knowledgeData.entries || [];
      STATE.trash = trashData.projects || [];
      STATE.trashPublications = trashData.publications || [];
      if (contentData?.error) {
        STATE.contentError = contentData.error;
      } else {
        STATE.contentList = contentData;
        STATE.contentError = null;
      }
      STATE.knowledgeResult = null;
      STATE.loading = false;
      STATE.coreError = null;
      updateChrome();
      if (Date.now() - lastCheck > 30000) void refreshHealth();
      return true;
    } catch (error) {
      if (version !== coreGeneration) return false;
      STATE.loading = false;
      STATE.coreError = error.message || String(error);
      throw error;
    }
  }

  async function refreshAll(showToast = false) {
    lastCheck = 0;
    const button = $("#refresh-btn");
    button?.classList.add("is-spinning");
    const iconWrap = $(".refresh-icon", button || document);
    iconWrap?.classList.add("is-spinning");
    try {
      await loadCore();
      const route = parseRoute();
      if (route.view === "project") {
        await loadDetail(route.id, { silent: true, keepPreflight: true });
      } else if (route.view === "interest-cards") {
        await loadInterestCardsPage();
      } else if (route.view === "agents") {
        await agentsRoute(route);
      } else {
        render();
      }
      if (showToast) toast("已读取最新的项目、素材与发布记录。", "success", "工作台已刷新");
    } catch (error) {
      render();
      toast(error.message || String(error), "error", "刷新失败");
    } finally {
      button?.classList.remove("is-spinning");
      iconWrap?.classList.remove("is-spinning");
    }
  }

  async function onRoute() {
    setSidebar(false);
    const route = parseRoute();
    const previous = STATE.route;
    STATE.route = route;
    if (route.view === "settings" && route.tab && typeof settingsTabs !== "undefined" && settingsTabs.some((item) => item.id === route.tab)) {
      settingsUI.tab = route.tab;
    }
    if (route.view === "image-text" && route.id) {
      try { STATE.imageTextProject = await api(`/api/content/projects/image_text/${encodeURIComponent(route.id)}`); }
      catch (error) { STATE.imageTextProject = null; toast(error.message || String(error), "error"); }
    } else { STATE.imageTextProject = null; }
    if (route.view === "douyin-data") {
      ownDataUI.tab = route.tab === "external" ? "external" : "works";
      await loadOwnData();
      if (STATE.route !== route) return;
    }
    if (route.view === "interest-cards") {
      await loadInterestCardsPage();
      if (STATE.route !== route) return;
    }
    if (route.view === "agents") {
      STATE.detail = null;
      STATE.detailError = null;
      await agentsRoute(route);
      return;
    }
    if (route.view === "projects") {
      // 统一项目列表可能在别的内容工作区被改变（拉取 / 校验 / 提交），每次进入都刷新。
      render();
      await refreshContentProjects();
      if (STATE.route !== route) return;
    }
    if (route.view === "project") {
      if (previous.view !== "project" || previous.id !== route.id) {
        STATE.detail = null;
        STATE.detailError = null;
        STATE.preflight = null;
        STATE.previewVisibility = "public";
      }
      render();
      await loadDetail(route.id, { keepPreflight: true });
      if (STATE.route !== route) return;
      window.scrollTo({ top: 0, behavior: "auto" });
    } else {
      STATE.detail = null;
      STATE.detailError = null;
      render();
      window.scrollTo({ top: 0, behavior: "auto" });
    }
  }

  let detailGeneration = 0;
  async function loadDetail(id, { silent = false, keepPreflight = false } = {}) {
    if (parseRoute().view !== "project" || parseRoute().id !== id) { if (["overview","projects"].includes(STATE.route.view)) render(); return; }
    const version = ++detailGeneration;
    if (!silent) {
      STATE.detailLoading = true;
      STATE.detailError = null;
    }
    if (!silent) render();
    try {
      const data = await api(`/api/projects/${encodeURIComponent(id)}`);
      if (version !== detailGeneration || parseRoute().view !== "project" || parseRoute().id !== id) return;
      if (STATE.detail?.revision !== data.revision) STATE.preflight = null;
      STATE.detail = data;
      try {
        const pv = await api(`/api/projects/${encodeURIComponent(id)}/jianying-voices`);
        if (version !== detailGeneration || parseRoute().view !== "project" || parseRoute().id !== id) return;
        STATE.productionVoice = { projectId: id, ...pv };
      } catch (_) {
        if (version === detailGeneration && parseRoute().view === "project" && parseRoute().id === id) STATE.productionVoice = { projectId: id, enabled: false, jobs: [], scenes: [] };
      }
      loadTeam(id, data.revision);
      STATE.detailError = null;
      STATE.detailLoading = false;
      if (!keepPreflight) STATE.preflight = null;
      if (STATE.preflight && STATE.preflight.projectId !== id) STATE.preflight = null;
      render();
    } catch (error) {
      if (version !== detailGeneration || parseRoute().view !== "project" || parseRoute().id !== id) return;
      STATE.detailLoading = false;
      STATE.detailError = error.message || String(error);
      render();
    }
  }

  function updateChrome() {
    const summary = STATE.summary;
    if (!summary) return;
    const workspace = summary.workspace || {};
    const counts = summary.stats || {};
    const name = workspace.name || "我的视频工作室";
    const wsName = $("#workspace-name");
    if (wsName) wsName.textContent = name;
    const version = $("#workspace-version");
    if (version) version.textContent = `小芽 ${summary.product?.version || ""}`.trim();
    const countProjects = $("#nav-count-projects");
    const countAccounts = $("#nav-count-accounts");
    const countAssets = $("#nav-count-assets");
    const countKnowledge = $("#nav-count-knowledge");
    const countPublications = $("#nav-count-publications");
    const contentTotal = STATE.contentList?.projects?.length ?? STATE.projects.length;
    if (countProjects) countProjects.textContent = contentTotal ? String(contentTotal) : "";
    const countAgents = $("#nav-count-agents");
    if (countAgents) {
      const running = typeof AGENTS_STATE !== "undefined" ? Number(AGENTS_STATE.overview?.stats?.running || 0) : 0;
      countAgents.textContent = running > 0 ? String(running) : "";
    }
    if (countAccounts) countAccounts.textContent = (summary.accounts || []).length ? String(summary.accounts.length) : "";
    if (countAssets) countAssets.textContent = String(STATE.assets.length + STATE.knowledge.length || "");
    if (countKnowledge) countKnowledge.textContent = STATE.knowledge.length ? String(STATE.knowledge.length) : "";
    if (countPublications) countPublications.textContent = STATE.publications.length ? String(STATE.publications.length) : "";
    const health = healthSummary(summary.integrations);
    const dot = $("#health-dot");
    if (dot) {
      dot.className = `health-dot health-dot--${health.level === "error" ? "error" : health.level === "warn" ? "warn" : "ok"}`;
    }
    const pillText = $("#health-pill-text");
    if (pillText) pillText.textContent = summary.integrations?.length ? health.text : "环境检查中…";
    const activeNav = ({project:'projects', mandates:'projects', publications:'projects', knowledge:'assets', 'douyin-data':'accounts'})[STATE.route.view] || STATE.route.view;
    $$(".nav-item").forEach((item) => {
      const active = item.dataset.nav === activeNav;
      item.classList.toggle("is-active", active);
      if (active) item.setAttribute("aria-current", "page");
      else item.removeAttribute("aria-current");
    });
    const meta = VIEW_META[STATE.route.view] || VIEW_META.overview;
    const kicker = $("#topbar-kicker");
    const current = $("#topbar-current");
    if (kicker) kicker.textContent = meta[0];
    if (current) current.textContent = meta[1];
    document.title = `${meta[1]} · 小芽`;
    updateActivityChip();
  }

  let lastActivitySignature = "";
  function updateActivityChip() {
    const chip = $("#ai-chip");
    if (!chip) return;
    const items = liveAiItems();
    const text = $("#ai-chip-text");
    const time = $("#ai-chip-time");
    const live = $("#activity-live");
    const signature = items.map((item) => `${item.source}:${item.projectId}:${item.label}`).join("|");
    if (items.length) {
      const first = items[0];
      const label = items.length > 1 ? `${items.length} 项任务 · ${first.label}` : first.label;
      const elapsed = elapsedSince(first.since);
      chip.classList.add("is-busy");
      chip.classList.remove("is-idle");
      chip.dataset.href = first.href;
      if (text) text.textContent = `AI 正在处理 · ${label}`;
      if (time) time.textContent = elapsed;
      chip.setAttribute("aria-label", `AI 正在处理：${label}。已用时 ${elapsed}。点击查看进度。`);
      chip.title = "AI 正在处理。点击查看进度。";
      if (signature !== lastActivitySignature && live) live.textContent = lastActivitySignature ? `AI 正在处理：${label}` : `AI 开始处理：${label}`;
    } else {
      chip.classList.remove("is-busy");
      chip.classList.add("is-idle");
      delete chip.dataset.href;
      if (text) text.textContent = "AI 空闲";
      if (time) time.textContent = "";
      chip.setAttribute("aria-label", "AI 当前空闲，没有任务在运行。点击查看待你处理的事项。");
      chip.title = "当前没有 AI 任务在运行。待你处理的事项在首页。";
      if (lastActivitySignature && live) live.textContent = "AI 已结束处理。请查看最新状态。";
    }
    lastActivitySignature = signature;
  }

  function tickActivityClock() {
    for (const node of $$("#view-root .work-elapsed")) {
      const since = Number(node.dataset.workSince || 0);
      const clock = $(".work-clock", node);
      if (clock && since) clock.textContent = elapsedSince(since);
    }
    const chip = $("#ai-chip");
    if (!chip?.classList.contains("is-busy")) return;
    // While work is live, confirm liveness about once a second so a finished
    // or failed worker stops showing "处理中" almost immediately.
    if (Date.now() - lastActivityPollAt > 1200) void pollMandateActivity();
    const items = liveAiItems();
    if (!items.length) return updateActivityChip();
    const first = items[0];
    const label = items.length > 1 ? `${items.length} 项任务 · ${first.label}` : first.label;
    const elapsed = elapsedSince(first.since);
    const text = $("#ai-chip-text");
    if (text) text.textContent = `AI 正在处理 · ${label}`;
    const time = $("#ai-chip-time");
    if (time) time.textContent = elapsed;
    chip.dataset.href = first.href;
    chip.setAttribute("aria-label", `AI 正在处理：${label}。已用时 ${elapsed}。点击查看进度。`);
  }

  function sectionTabs(view) {
    const group = [
      [['projects','我的项目'],['mandates','AI 委托'],['publications','发布记录']],
      [['accounts','抖音账号'],['douyin-data','作品与数据']],
      [['trash','回收站']],
    ].find(items => items.some(([key]) => key === view));
    if (!group) return '';
    return `<nav class="library-tabs section-tabs" aria-label="切换页面">${group.map(([key, label]) => `<a href="#/${key}" ${view === key ? 'aria-current="page"' : ''}>${label}</a>`).join('')}</nav>`;
  }

  function render() {
    updateChrome();
    const root = $("#view-root");
    if (!root) return;
    if (STATE.coreError && !STATE.summary) {
      root.innerHTML = coverFallbackError(STATE.coreError);
      return;
    }
    if (STATE.loading && !STATE.summary) {
      root.innerHTML = `<div class="state-card"><div class="loader-visual" style="margin-bottom:8px"><span class="loader-orbit"></span><span class="loader-orbit loader-orbit--two"></span><span class="loader-core">${icon("aperture")}</span></div><h2 class="state-card-title">正在打开你的视频工作室</h2><p class="state-card-text">读取工作区、项目与发布记录…</p></div>`;
      return;
    }
    switch (STATE.route.view) {
      case "projects": root.innerHTML = renderProjects(); break;
      case "trash": root.innerHTML = renderTrash(); break;
      case "project": root.innerHTML = renderDetail(); break;
      case "accounts": root.innerHTML = renderAccounts(); break;
      case "douyin-data": root.innerHTML = renderDouyinData(); break;
      case "interest-cards": root.innerHTML = renderInterestCards(); break;
      case "agents": root.innerHTML = renderAgents(); break;
      case "image-text": root.innerHTML = renderImageText(); break;
      case "knowledge": root.innerHTML = libraryTabs("knowledge") + renderKnowledge(); break;
      case "assets": root.innerHTML = libraryTabs("assets") + renderAssets(); break;
      case "mandates": root.innerHTML = renderMandates(); break;
      case "settings": root.innerHTML = renderSettings(); break;
      case "publications": root.innerHTML = renderPublications(); break;
      default: root.innerHTML = renderOverview();
    }
    const tabs = sectionTabs(STATE.route.view);
    if (tabs) root.insertAdjacentHTML('afterbegin', tabs);
    if (STATE.route.view === "assets" && STATE.showAssetForm) {
      const draft = STATE.assetDraft;
      if (draft) {
        for (const el of $$("#asset-form [id]")) if (el.id in draft.values) el.value = draft.values[el.id];
        $("#asset-form details").open = draft.advanced;
      } else if (STATE.assetScopeFilter) $("#asset-scope").value = "projects";
      renderScopeTargets("asset", draft?.ids || [STATE.assetScopeFilter]);
    }
    applyFind();
  }

  // ------------------------------------------------------------------
  // Overview
  // ------------------------------------------------------------------

  function statCard(kind, label, value, foot, iconName) {
    const view = ({projects:"projects", films:"projects",assets:"assets",published:"publications"})[kind];
    return `<a class="stat-card stat-card--${kind}" data-stat="${kind}" href="#/${view}" aria-label="${esc(label)} ${esc(value)}，查看详情">
      <div class="stat-top"><span class="stat-label">${esc(label)}</span><span class="stat-icon">${icon(iconName)}</span></div>
      <div class="stat-value${Number(value) ? "" : " is-empty"}">${esc(String(value ?? 0))}</div>
      <div class="stat-foot">${esc(foot)}</div>
    </a>`;
  }

  function heroMarkup() {
    if (STATE.projects.length) {
      const entries = projectAttentionList();
      const ai = entries.filter((entry) => entry.note.owner === "ai");
      const human = entries.filter((entry) => entry.note.owner !== "ai");
      const next = human[0] || ai[0] || null;
      const attention = next?.note || null;
      const project = next?.project || null;
      const action = attention ? attention.cta : "查看记录";
      const href = attention ? attention.href : "#/publications";
      const eyebrow = attention ? attention.label : (project ? flowLabel(project) : "工作台");
      const rejected = Boolean(attention && attention.owner === "human" && attention.label.startsWith("已退回"));
      const note = rejected
        ? `<p class="hero-handoff">${icon("alert-triangle")}<span>AI 已停下，不会自动继续。你修改并重新制作后，它才会再次预审；通过前不会发布。</span></p>`
        : attention?.owner === "ai"
          ? `<p class="hero-handoff hero-handoff--ai"><span class="spinner"></span><span>${esc(attention.detail || "这是正在运行的真实任务，完成后会自动更新。")}</span></p>`
          : attention
            ? `<p class="hero-detail">${esc(attention.detail)}</p>`
            : "";
      return `<section class="hero resume-hero"><div class="hero-grid" aria-hidden="true"></div><div class="hero-copy">
        <div class="hero-eyebrow"><span class="hero-eyebrow-line"></span>${esc(eyebrow)}</div>
        <h1 class="hero-title">${project ? esc(projectTitle(project)) : "项目已全部提交"}</h1>
        ${note}
        <div class="hero-actions"><a class="btn btn-primary" href="${href}">${esc(action)}${icon("arrow-right")}</a><button class="btn btn-hero-ghost" type="button" data-action="new-project">${icon("plus")}新建视频</button></div></div>
        <div class="resume-side"><a href="#/mandates">${icon("aperture")}<span>AI 委托<small>${esc(mandateSideSummary())}</small></span>${icon("arrow-right")}</a>
    <a href="#/settings/channels">${icon("plug")}<span>模型渠道<small>${esc(providerSummary())}</small></span>${icon("arrow-right")}</a></div></section>`;
    }
    const bars = Array.from({ length: 28 }, () => '<span class="hc-bar"></span>').join("");
    return `<section class="hero" aria-labelledby="hero-title">
      <div class="hero-grid" aria-hidden="true"></div>
      <div class="hero-copy">
        <div class="hero-eyebrow"><span class="hero-eyebrow-line"></span>欢迎使用小芽</div>
        <h1 class="hero-title" id="hero-title">今天想拍点什么？</h1>
        <p class="hero-desc">写下一个主题，小芽帮你写脚本、配音、做视频。</p>
        <div class="hero-actions">
          <button class="btn btn-primary btn-lg" type="button" data-action="new-project">${icon("plus")}新建视频</button>
          <button class="btn btn-hero-ghost btn-lg" type="button" data-action="sample-run">${icon("play")}一键体验示例成片</button>
        </div>
        <ul class="hero-trust"><li>先看成片，再决定是否发布</li></ul>
      </div>
      <div class="hero-art" aria-hidden="true">
        <div class="hero-poster hero-poster--back"></div>
        <div class="hero-poster hero-poster--front">
    <div class="hp-head"><span>小芽 / 001</span><span>● REC</span></div>
          <div class="hp-sun"></div><div class="hp-rule"></div>
          <div class="hp-copy"><span class="hp-kicker">AUTO VIDEO WORKSTATION</span><span class="hp-foot">LOCAL-FIRST · 1080×1920 · 30 FPS</span></div>
        </div>
        <div class="hero-chip hero-chip--timeline">
          <div class="hc-head"><span class="hc-play">${icon("play")}</span><span class="hc-title">配音 / 字幕 / 画面</span><span class="hc-ready">QA PASSED</span></div>
          <div class="hc-wave">${bars}</div>
          <div class="hc-meta"><span>FRAME / 1920</span><span>1080×1920 · 30 FPS</span></div>
        </div>
        <div class="hero-chip hero-chip--qa"><span class="hc-check">${icon("check")}</span><div><strong>质检通过</strong><small>才允许进入发布预审</small></div></div>
      </div>
    </section>`;
  }

  function todayKey() {
    const d = new Date();
    return [d.getFullYear(), String(d.getMonth() + 1).padStart(2, "0"), String(d.getDate()).padStart(2, "0")].join("-");
  }

  function mandateSideSummary() {
    const live = (STATE.mandates || []).filter((m) => ["active", "paused", "pending"].includes(m.status));
    if (!live.length) return "设定账号目标";
    const running = live.filter((m) => m.activity?.running).length;
    if (running) return `${running} 项正在处理`;
    const pending = live.filter((m) => m.status === "pending").length;
    if (pending) return `${pending} 项方案等你确认`;
    const needs = live.filter((m) => m.status === "paused" || m.gate || m.error).length;
    if (needs) return `${needs} 项等你处理`;
    const day = todayKey();
    const finished = live.every((m) => m.days?.some((d) => d.date === day && d.finished));
    return finished ? "今日计划已完成" : "已停下，等你继续";
  }

  function attentionMarkIcon(entry) {
    const { note, info } = entry;
    if (note.owner === "ai") return "aperture";
    if (note.tone === "danger") return "alert-circle";
    if (/审核/.test(note.label)) return "shield";
    if (/发布/.test(note.label)) return "publish";
    if (/素材/.test(note.label)) return "assets";
    if (/修改/.test(note.label)) return "pen";
    if (/制作|脚本/.test(note.label)) return "video";
    if (info?.rejected) return "pen";
    return "clock";
  }

  function attentionInbox(human, ai) {
    if (!human.length && !ai.length) {
      return `<section class="panel attention-panel attention-panel--calm" id="attention-inbox" aria-label="待办">
        <div class="attention-head"><div><h2 class="attention-title">${icon("check-circle")}现在没有需要你处理的事项</h2><p class="attention-desc">AI 也没有在后台处理任务。新建一个视频，或到「AI 委托」设定账号目标。</p></div></div>
      </section>`;
    }
    const row = ({ project, info, operation, note }) => {
      const rejectedNow = note.owner === "human" && (info.rejected || operation?.stage === "changes");
      const quote = rejectedNow ? String(project.review?.human?.note || "").trim() : "";
      return `<a class="attn-row attn-row--${esc(note.tone)}${note.owner === "ai" ? " attn-row--ai" : ""}" href="${esc(note.href)}">
        <span class="attn-mark">${note.owner === "ai" ? '<span class="spinner cp-spinner" aria-hidden="true"></span>' : icon(attentionMarkIcon({ note, info }))}</span>
        <span class="attn-copy">
          <strong>${esc(projectTitle(project))}</strong>
          <span class="attn-status">${esc(note.label)}</span>
          <small>${esc(note.detail)}</small>
          ${quote ? `<span class="attn-quote">退回意见：${esc(quote)}</span>` : ""}
        </span>
        <span class="attn-cta">${esc(note.cta)}${icon("arrow-right")}</span>
      </a>`;
    };
    const description = human.length
      ? "小芽不会替你通过审核或发布；它停下来的地方，都在这里等你。"
      : "AI 正在后台处理，完成后会自动回到待你审核；这期间不需要你操作。";
    const title = human.length
      ? `${icon("pen")}需要你处理 <span class="attention-count">${human.length}</span>`
      : `${icon("aperture")}AI 正在处理`;
    return `<section class="panel attention-panel" id="attention-inbox" aria-labelledby="attention-title">
      <div class="attention-head">
        <div><h2 class="attention-title" id="attention-title">${title}</h2><p class="attention-desc">${esc(description)}</p></div>
        ${human.length && ai.length ? `<span class="attention-live"><span class="spinner cp-spinner" aria-hidden="true"></span>另有 ${ai.length} 项 AI 正在处理</span>` : ""}
      </div>
      ${human.length ? `<div class="attn-list">${human.map(row).join("")}</div>` : ""}
      ${ai.length ? `<div class="attention-ai-group">${human.length ? `<span class="attention-group-label">AI 正在处理 · 不需要你操作</span>` : ""}<div class="attn-list">${ai.map(row).join("")}</div></div>` : ""}
    </section>`;
  }

  function checkItem(check) {
    const status = check.status || "unknown";
    return `<div class="check-item">
      <span class="check-icon check-icon--${esc(status)}">${icon(HEALTH_ICON[status] || "info")}</span>
      <div class="check-main">
        <div class="check-head"><span class="check-label">${esc(check.label || check.id)}</span><span class="status-badge status-${esc(status)}">${esc(HEALTH_LABEL[status] || status)}</span></div>
        <p class="check-detail">${esc(check.detail || "")}</p>
      </div>
    </div>`;
  }

  function healthPanel() {
    const checks = STATE.summary?.integrations || [];
    if (!checks.length) return `<section class="panel health-panel"><div class="panel-head"><h2 class="panel-title">运行环境</h2><button class="btn btn-secondary btn-sm" type="button" data-action="health-details">查看诊断</button></div><div class="compact-empty">正在检查环境，不影响浏览项目。</div></section>`;
    const health = healthSummary(checks);
    const scoreLabel = health.level === "ok" ? "全部就绪" : health.level === "warn" ? `${health.cautions} 项提醒` : `${health.errors} 项错误`;
    const rows = checks.map((check) => {
      const status = check.status || "unknown";
      const repair = status !== "ready" ? `<button type="button" class="btn btn-sm btn-secondary" data-action="fix-check" data-id="${esc(check.id)}">修复</button>` : "";
      return `<div class="health-row"><span class="health-row-icon check-icon--${esc(status)}">${icon(HEALTH_ICON[status] || "info")}</span><span class="health-row-label">${esc(check.label || check.id)}</span><span class="health-row-state">${esc(HEALTH_LABEL[status] || status)} ${repair}</span></div>`;
    }).join("");
    return `<section class="panel health-panel health-panel--compact">
      <div class="panel-head"><div><span class="panel-kicker">SYSTEM HEALTH</span><h2 class="panel-title">运行环境${helpButton("health")}</h2></div><span class="health-score ${health.level === "warn" ? "is-warn" : health.level === "error" ? "is-error" : ""}">${icon(health.level === "ok" ? "check-circle" : health.level === "warn" ? "alert-triangle" : "alert-circle")}${esc(scoreLabel)}</span></div>
      <div class="health-rows">${rows}</div>
      <div class="panel-foot"><button class="btn btn-ghost btn-sm" type="button" data-action="health-details">完整诊断 ${icon("arrow-right")}</button></div>
    </section>`;
  }

  function pubMiniList(items) {
    if (!items.length) {
      return `<div class="mini-empty"><div class="mini-empty-art">${icon("publish")}</div><div class="mini-empty-copy"><strong>还没有发布记录</strong><a class="btn btn-secondary btn-sm" href="#/projects">去项目看看 ${icon("arrow-right")}</a></div></div>`;
    }
    return `<div class="pub-mini-list">${items.map((p) => `<a class="pub-mini" href="#/publications">
      <span class="pub-mini-icon">${icon(p.platform === "douyin" ? "video" : "terminal")}</span>
      <span class="pub-mini-main"><span class="pub-mini-title">${esc(p.title)}</span><span class="pub-mini-meta"><span class="pub-status pub-status--${esc(p.status)}">${esc((STATUSES[p.status] || [p.status])[0])}</span><span>${esc(platformForPublication(p).name)}</span><span>${esc(fmtDate(p.created_at))}</span></span></span>
      <span class="pub-mini-arrow">${icon("arrow-right")}</span>
    </a>`).join("")}</div>`;
  }

  // First-run checklist: only real blockers/setup choices, not a tour. It
  // disappears once the engine works and the first project exists; nothing is
  // auto-installed or auto-purchased.
  function firstRunChecklist() {
    const checks = STATE.summary?.integrations || [];
    const engine = checks.find((check) => check.id === "ffmpeg");
    const engineOk = engine ? engine.status === "ready" : true;
    const providers = STATE.summary?.providers || {};
    const noProjects = !STATE.projects.length;
    const rows = [];
    if (!engineOk) {
    rows.push({ label: "媒体引擎", state: "未就绪", detail: `${engine?.detail || "未检测到 FFmpeg / FFprobe。"} 可以一键下载并校验到当前工作区（约 170–180 MB），也可以自行安装后在「设置 → 视频工具与字体」指定路径。`, href: "#/settings/engine", cta: "手动指定路径", install: true });
    }
    if (noProjects && providers.ai === "builtin") {
    rows.push({ label: "脚本模型", state: "离线提纲", detail: "当前是内置离线提纲：只给结构，不会针对题目写正文。想直接生成完整脚本，请在设置里添加模型渠道或改用本机 CLI。", href: "#/settings/channels", cta: "配置模型渠道" });
    }
    if (noProjects && providers.tts === "system") {
    rows.push({ label: "配音", state: "系统离线语音", detail: "当前用 Windows 系统语音，适合离线试跑；发布前建议在设置里试听，视效果改用在线配音。", href: "#/settings/tts", cta: "查看配音设置" });
    }
    if (!rows.length) return "";
    return `<section class="panel first-run" aria-label="开始前检查">
      <div class="panel-head"><div><span class="panel-kicker">GET READY</span><h2 class="panel-title panel-title-sm">开始前检查</h2></div><button class="btn btn-secondary btn-sm" type="button" data-action="health-details">运行诊断</button></div>
      <div class="first-run-rows">${rows.map((row) => `<div class="first-run-row"><span class="first-run-dot" aria-hidden="true"></span><div class="first-run-copy"><strong>${esc(row.label)} · ${esc(row.state)}</strong><p>${esc(row.detail)}</p></div><div class="first-run-actions">${row.install ? `<button class="btn btn-primary btn-sm" type="button" data-action="install-ffmpeg">${icon("download")}一键下载并配置</button>` : ""}<a class="btn btn-secondary btn-sm" href="${row.href}">${esc(row.cta)}</a></div></div>`).join("")}</div>
    </section>`;
  }

  function installFfmpeg(button) {
    confirmDialog({
      eyebrow: "FFMPEG",
      title: "下载并配置 FFmpeg？",
      lead: "将访问 GitHub 上的 FFmpeg-Builds 上游 Release，下载 Windows x64 LGPL 静态构建（约 170–180 MB）到当前工作区的 tools/ffmpeg 目录。",
      note: "下载后会用 GitHub 公布的 SHA-256 摘要校验，再解压、运行 -version 验证并把路径写入设置；不会修改系统 PATH。网络较慢时可能需要几分钟，期间请不要关闭小芽。",
      confirmLabel: "下载并配置",
      onConfirm: async () => {
        const original = button.innerHTML;
        button.disabled = true;
        button.innerHTML = `<span class="spinner"></span>正在下载并校验（约 1–3 分钟）…`;
        try {
          const data = await api("/api/engine/install", { method: "POST", body: {} });
          toast(data?.report?.detail || "FFmpeg 已下载并配置。", "success", "媒体引擎已就绪");
          await refreshAll(false);
        } catch (error) {
          toast(error.message || String(error), "error", "FFmpeg 安装失败");
          button.disabled = false;
          button.innerHTML = original;
        }
      },
    });
  }

  function renderOverview() {
    const summary = STATE.summary;
    if (!summary) return coverFallbackError(STATE.coreError || "尚未读取工作区数据");
    if (!STATE.projects.length) return `<div class="overview-stack">${heroMarkup()}${firstRunChecklist()}<a class="back-link" href="#/accounts">${icon('douyin')}已有抖音账号？扫码登录，查看自己的作品</a></div>`;
    const attentionEntries = projectAttentionList();
    const aiEntries = attentionEntries.filter((entry) => entry.note.owner === "ai");
    const humanEntries = attentionEntries.filter((entry) => entry.note.owner !== "ai");
    const projects = STATE.projects.slice().sort((a, b) => String(b.updated_at).localeCompare(String(a.updated_at)));
    const recent = projects.slice(0, 4);
    const recentHtml = recent.length
      ? `<div class="project-grid project-grid--recent">${recent.map((project) => projectCard(project, true)).join("")}</div>`
      : `<div class="overview-projects-empty">${emptyStateHtml({ iconName: "video", kicker: "YOUR FIRST FILM", title: "从第一条视频开始", text: "从一个主题开始，或者先看一条示例。", actionsHtml: `<button class="btn btn-primary" type="button" data-action="new-project">${icon("plus")}新建项目</button><button class="btn btn-secondary" type="button" data-action="sample-run">${icon("play")}看示例如何诞生</button>`, overview: true })}</div>`;
    return `<div class="overview-stack">
      ${heroMarkup()}
      ${firstRunChecklist()}
      <div class="studio-counts">
        <a href="#/projects" data-stat="projects">${icon('projects')}全部项目 <b>${projects.length}</b></a>
        <button type="button" class="studio-count-btn" data-stat="attention">${icon('pen')}等你处理 <b>${humanEntries.length}</b></button>
        <button type="button" class="studio-count-btn" data-stat="ai">${icon('aperture')}AI 处理中 <b>${aiEntries.length}</b></button>
        <a href="#/publications">${icon('clock')}发布记录 <b>${STATE.publications.length}</b></a>
      </div>
      ${attentionInbox(humanEntries, aiEntries)}
      <div class="overview-grid">
        <div class="overview-main">
          <div class="section-head"><h2 class="section-title">最近的项目</h2><a class="btn btn-secondary btn-sm" data-stat="projects" href="#/projects">全部项目 ${icon("arrow-right")}</a></div>
          ${recentHtml}
        </div>
        <div class="overview-side">
          <section class="panel"><div class="panel-head"><h2 class="panel-title panel-title-sm">我的抖音</h2><a class="back-link" href="#/accounts">管理账号</a></div><div class="studio-accounts">${(summary.accounts || []).filter(a => a.metadata?.current_official_login).map(a=>`<a href="#/douyin-data">${profileAvatar(a.metadata,a.display_name)}<span>${esc(a.display_name)}<small>查看作品与数据</small></span>${icon('arrow-right')}</a>`).join('') || '<a href="#/accounts">同步当前账号，查看抖音作品 →</a>'}</div></section>
          ${STATE.publications.length ? `<section class="panel"><div class="panel-head"><h2 class="panel-title panel-title-sm">最近发布</h2><a class="back-link" href="#/publications">全部记录</a></div>${pubMiniList((summary.recent_publications || []).slice(0, 3))}</section>` : ''}
        </div>
      </div>
    </div>`;
  }

  function emptyStateHtml({ iconName = "video", kicker = "EMPTY", title, text, actionsHtml = "", overview = false, tile = false }) {
    const art = iconName === "video" && !tile
      ? `<div class="empty-art empty-art--film"><div class="film-frame film-frame--back"></div><div class="film-frame film-frame--front">${icon("play")}</div></div>`
      : `<div class="empty-art empty-art--tile">${icon(iconName)}</div>`;
    return `<div class="empty-state${overview ? " empty-state--overview" : ""}">${art}<div class="empty-kicker">${esc(kicker)}</div><h3 class="empty-title">${esc(title)}</h3><p class="empty-text">${esc(text)}</p>${actionsHtml ? `<div class="empty-actions">${actionsHtml}</div>` : ""}</div>`;
  }

  function providerSummary() {
    const {ai,tts} = STATE.summary?.providers || {};
    return `${({builtin:"离线提纲",openai:"在线写作",cli:"本机写作"})[ai] || "未配置"} · ${({system:"系统语音",silence:"静音测试",openai:"在线配音",volc:"豆包配音",cli:"本机配音",jianying:"剪映配音"})[tts] || "未设置配音"}`;
  }

  function aiProviderLabel() {
    const ai = STATE.summary?.providers?.ai;
    return ({ builtin: "内置离线提纲", openai: "在线模型", cli: "本机 Agent" })[ai] || "未配置的模型";
  }

  function canAiRewrite() {
    return ["openai", "cli"].includes(STATE.summary?.providers?.ai);
  }

  function projectCard(project, recent = false) {
    const qa = project.qa;
    const qaState = qa ? (qa.passed ? "pass" : "fail") : "pending";
    const qaText = qa ? (qa.passed ? "成片检查通过" : "成片需修复") : "待制作";
    const info = flowInfo(project);
    const attention = projectAttention(project, info);
    const aiLive = attention && attention.owner === "ai";
    const key = flowKey(project);
    const label = attention ? (aiLive ? (attention.label.startsWith("AI") ? attention.label : `AI ${attention.label}`) : attention.label) : flowLabel(project);
    const toneClass = info.rejected || attention?.tone === "danger" ? " pill-flow--danger" : "";
    const accounts = (project.target_account_ids || []).map((id) => accountById(id)?.display_name || id);
    const topicLine = project.topic && project.topic !== projectTitle(project) ? `<p class="project-card-topic">${esc(project.topic)}</p>` : "";
    const terms = (project.target_account_ids || []).flatMap(id => { const m = accountById(id)?.metadata || {}; return [m.category,m.short_id,m.unique_id,...(m.tags || [])]; });
    const direction = project.direction ? `<p class="project-card-direction"><span>${esc(directionForProject(project))}</span></p>` : "";
    return `<div class="project-card-wrap" data-find="${esc([projectTitle(project),project.topic,project.id,directionForProject(project),...accounts,...terms,...(project.script?.tags || [])].join(' '))}">
      <a class="project-card${recent ? " project-card--recent" : ""}" href="#/projects/${encodeURIComponent(project.id)}" aria-label="打开项目：${esc(projectTitle(project))}">
      <div class="project-card-cover">${coverHtml(project, { useImage: true, note: false })}
        <div class="project-card-badges"><span class="pill pill-flow pill-flow--${key}${toneClass}">${esc(label)}</span><span class="pill pill-qa pill-qa--${qaState}">${icon(qaState === "pass" ? "check-circle" : qaState === "fail" ? "alert-circle" : "clock")}${qaText}</span></div>
      </div>
      <div class="project-card-body">
        <h3 class="project-card-title">${esc(projectTitle(project))}</h3>
        ${topicLine}
        ${direction}
        <div class="project-card-meta"><span class="project-card-date">${icon("calendar")}${esc(fmtDate(project.updated_at))}${accounts.length === 1 ? ` · ${esc(accounts[0])}` : accounts.length ? ` · ${accounts.length} 个抖音号` : " · 未选账号"}</span><span class="project-card-arrow">${icon("arrow-up-right")}</span></div>
      </div>
      </a>${projectTrashButton(project)}
    </div>`;
  }

  // ------------------------------------------------------------------
  // Projects list + detail
  // ------------------------------------------------------------------

  function findBox(view, placeholder) {
    return `<input type="search" id="find-field" class="text-input find-field" placeholder="${placeholder}" aria-label="${placeholder}" value="${esc(STATE.searches[view])}">`;
  }

  function applyFind() {
    const input = $("#find-field");
    if (!input) return;
    const query = input.value.trim().toLocaleLowerCase();
    const results = $$("#view-root [data-find]");
    let visible = 0;
    for (const item of results) {
      const text = item.dataset.find.toLocaleLowerCase();
      item.hidden = !query.split(/\s+/).every(word => text.includes(word));
      if (!item.hidden) visible++;
    }
    const count = $(".filter-summary strong");
    if (count) count.textContent = String(visible);
    $("#find-empty").hidden = visible > 0 || !results.length;
    const reset = $('#project-reset');
    if (reset) reset.hidden = !query && !STATE.projectAccount && STATE.projectFilter === 'all';
  }

  function renderProjects() {
    // 统一项目列表：视频与兴趣卡（以及以后更多内容）共用固定五步流程。
    return renderContentProjects();
  }

  function detailSkeleton() {
    return `<div class="detail-skeleton">
      <div class="skeleton skeleton--text" style="width:160px;height:14px"></div>
      <div class="detail-skeleton-grid"><div class="skeleton detail-skeleton-viewer"></div><div class="detail-skeleton-info"><div class="skeleton skeleton--pill" style="width:120px"></div><div class="skeleton skeleton--title" style="height:42px;width:80%"></div><div class="skeleton skeleton--text" style="width:56%"></div><div class="skeleton skeleton--text"></div><div class="skeleton skeleton--text" style="width:72%"></div><div class="skeleton" style="height:120px;border-radius:12px"></div></div></div>
      <div class="detail-skeleton-lower"><div class="skeleton detail-skeleton-panel"></div><div class="skeleton detail-skeleton-panel"></div></div>
    </div>`;
  }

  function workPanel(work) {
    const kind = typeof work === "string" ? work : work?.kind;
    if (kind === "generate") {
      return `<div class="work-panel work-panel--generate" role="status"><div class="work-panel-head"><span class="spinner"></span>正在重新生成脚本…</div><p>完成后，旧成片、审核与发布预审都会失效。</p></div>`;
    }
    if (kind === "review") {
      return `<div class="work-panel work-panel--generate" role="status"><div class="work-panel-head"><span class="spinner"></span>正在运行 AI 预审…</div><p>马上就好。</p></div>`;
    }
    if (kind === "rework-script" || kind === "rework-produce") {
      const first = kind === "rework-script";
      const steps = ["改写脚本", "配音与画面", "质检", "AI 预审"];
      return `<div class="work-panel ${first ? "work-panel--generate " : ""}rework-work" role="status" aria-live="polite">
        <div class="work-panel-head"><span class="spinner"></span>${first ? "AI 正在按你的退回意见改写脚本…" : "脚本已改写，正在重新制作成片…"}</div>
        <p>${first ? "会参考上一版脚本逐条落实退回意见；完成后自动进入下一步，请保持小芽打开。" : "正在重新配音、渲染画面、质检并生成新的 AI 预审。完成后会停下来等你审核，不会自动发布。"}</p>
        <div class="work-chain">${steps.map((step, i) => `<span class="work-chain-step${(first && i === 0) || (!first && i === 1) ? " is-flowing" : ""}${!first && i === 0 ? " is-done" : ""}">${step}</span>${i < steps.length - 1 ? `<span class="work-chain-arrow">${icon("arrow-right")}</span>` : ""}`).join("")}</div>
        <p class="work-elapsed" data-work-since="${esc(work?.startedAt || Date.now())}">已用时 <span class="work-clock">${esc(elapsedSince(work?.startedAt || Date.now()))}</span></p>
      </div>`;
    }
    const steps = ["生成脚本", "配音", "画面", "质检", "AI 预审", "交付包"];
    return `<div class="work-panel" role="status"><div class="work-panel-head"><span class="spinner"></span>正在制作成片…</div><p>本机处理中，请保持页面打开。完成后会自动进入人工审核。</p><div class="work-chain">${steps.map((step, i) => `<span class="work-chain-step${i === 0 ? " is-flowing" : ""}">${step}</span>${i < steps.length - 1 ? `<span class="work-chain-arrow">${icon("arrow-right")}</span>` : ""}`).join("")}</div></div>`;
  }

  function reviewItemHtml(item) {
    const cls = item.status === "fail" ? "is-fail" : item.status === "warn" ? "is-warn" : "is-pass";
    const ic = item.status === "fail" ? "alert-circle" : item.status === "warn" ? "alert-triangle" : "check-circle";
    return `<div class="review-item ${cls}"><span class="review-item-icon">${icon(ic)}</span><div class="review-item-main"><div class="review-item-head"><strong>${esc(item.label)}</strong><span class="review-item-status">${esc(REVIEW_ITEM_LABEL[item.status] || item.status)}</span></div><p>${esc(item.detail)}</p>${item.suggestion ? `<p class="review-suggestion">建议：${esc(item.suggestion)}</p>` : ""}</div></div>`;
  }

  function reviewPanel(project, readOnly = false) {
    const info = flowInfo(project, STATE.detail?.publications || STATE.publications);
    if (!info.produced) return "";
    const ai = info.ai;
    const human = info.human;
    const items = ai?.items || [];
    const warnings = items.filter((item) => item.status !== "pass");
    const passes = items.filter((item) => item.status === "pass");
    const counts = { pass: passes.length, warn: items.filter((item) => item.status === "warn").length, fail: items.filter((item) => item.status === "fail").length };
    const risk = ai?.risk_level || "medium";
    const riskIcon = risk === "high" ? "alert-circle" : risk === "medium" ? "alert-triangle" : "check-circle";
    let aiBody = "";
    if (ai) {
      const warningHtml = warnings.length
        ? `<div class="review-item-list">${warnings.map(reviewItemHtml).join("")}</div>`
        : `<div class="review-all-clear">${icon("check-circle")}没有需要处理的提醒</div>`;
      const passedHtml = passes.length
        ? `<details class="review-passed"><summary>${icon("check-circle")}<span>${counts.pass} 项已通过</span><small>展开查看</small></summary><div class="review-passed-list">${passes.map(reviewItemHtml).join("")}</div></details>`
        : "";
      aiBody = `<div class="review-ai review-ai--${risk}">
        <div class="review-block-head"><div class="review-ai-title"><span class="review-ai-badge">${icon(riskIcon)}</span><div><span class="overline">AI 预审 ${helpButton("ai-review")}</span><h3 class="review-block-title">${esc(RISK_LABEL[risk] || risk)}</h3></div></div><div class="review-counts">${counts.warn ? `<span class="review-count is-warn">${counts.warn} 项提醒</span>` : ""}${counts.fail ? `<span class="review-count is-fail">${counts.fail} 项未通过</span>` : ""}<span class="review-count is-pass">${counts.pass} 项通过</span></div></div>
        ${warningHtml}
        ${passedHtml}
        <p class="review-provider">${esc(ai.provider)} · ${esc(fmtDate(ai.completed_at))}</p>
      </div>`;
    } else {
      aiBody = `<div class="review-empty"><span class="review-empty-icon">${icon("shield")}</span><div><strong>尚未生成 AI 预审</strong><p>制作完成后会自动生成。</p></div><button class="btn btn-primary btn-sm" type="button" data-action="run-ai-review" data-id="${esc(project.id)}">${icon("refresh")}运行 AI 预审</button>${helpButton("ai-review")}</div>`;
    }
    if (readOnly) return ai ? `<section class="panel review-panel" aria-label="成片预审"><div class="panel-body review-stack">${aiBody}</div></section>` : '';
    let humanBody = "";
    if (!ai) {
      humanBody = `<div class="review-locked">${icon("shield")}<span>AI 预审完成后，再由你决定。</span></div>`;
    } else if (human.decision === "approved") {
      humanBody = `<div class="review-human review-human--approved"><span class="review-human-icon">${icon("check-circle")}</span><div><strong>人工审核通过</strong><p>${esc(human.reviewer || "本机操作者")} · ${esc(fmtDate(human.reviewed_at))}${human.note ? ` · ${esc(human.note)}` : ""}</p></div></div>`;
    } else if (human.decision === "rejected") {
      humanBody = `<div class="review-human review-human--rejected"><span class="review-human-icon">${icon("alert-triangle")}</span><div><strong>人工审核已退回</strong><p>${esc(human.reviewer || "本机操作者")} · ${esc(fmtDate(human.reviewed_at))}</p><p class="review-hint">AI 已停下，不会自动改稿。退回意见和下一步见页面顶部的「退回处理」卡。</p></div></div>`;
    } else {
      const high = risk === "high";
      humanBody = `<div class="review-human review-human--action">
        <div class="review-human-copy"><span class="overline">人工审核 ${helpButton("human-review")}</span><strong>${high ? "AI 预审有高风险项" : "轮到你确认"}</strong><p>${high ? "先修改内容并重新制作，再重新审核。" : "看过提醒后，由你决定是否通过。"}</p></div>
        <div class="review-actions"><button class="btn btn-primary" type="button" data-action="approve-review" data-id="${esc(project.id)}"${high ? " disabled" : ""}>${icon("check-circle")}人工审核通过</button><button class="btn btn-secondary" type="button" data-action="reject-review" data-id="${esc(project.id)}">${icon("alert-triangle")}退回修改</button></div>
        ${high ? `<p class="review-hint">${icon("alert-circle")}高风险项未通过前不能直接人工通过。</p>` : ""}
      </div>`;
    }
    const stageTag = info.rejected
      ? "已退回 · 等你修改"
      : human.decision === "approved" && info.humanCurrent
        ? "人工审核已通过"
        : ai ? (warnings.length ? `${warnings.length} 项待确认` : "全部为通过项") : "待 AI 预审";
    return `<section class="panel review-panel" aria-label="审核（AI+人工）"><div class="review-panel-head"><div><span class="panel-kicker">STEP 03 / 审核</span><h2 class="panel-title">AI 预审 + 人工确认</h2></div><span class="review-stage-tag${info.rejected ? " is-rejected" : ""}">${stageTag}</span></div><div class="panel-body review-stack">${aiBody}${humanBody}</div></section>`;
  }

  // The rejected state is a hand-off, not a dead end. This panel always states
  // truthfully whether any AI task is running and gives the operator the two
  // concrete ways forward.
  function reworkPanel(project, info) {
    const human = info.human || {};
    const note = String(human.note || "").trim();
    const aiReady = canAiRewrite();
    const provider = aiProviderLabel();
    return `<section class="rework-panel" id="rework-panel" data-rework="waiting" aria-labelledby="rework-title">
      <div class="rework-head">
        <div class="rework-handoff"><span class="rework-pulse" aria-hidden="true"></span><span>AI 已停下 · 等你修改</span></div>
        <h2 class="rework-title" id="rework-title">这条视频被退回了，下一步由你决定</h2>
        <p class="rework-lead">退回意见已经记录。AI 不会自动继续改稿、重做或投稿；现在没有任何 AI 任务在运行。你修改并重新制作后，它才会再次预审。</p>
      </div>
      <div class="rework-feedback">
        <div class="rework-feedback-head"><span>你的退回意见</span><small>${esc(human.reviewer || "本机操作者")} · ${esc(fmtDate(human.reviewed_at))}</small></div>
        ${note ? `<blockquote class="rework-note">${esc(note)}</blockquote>` : `<p class="rework-note rework-note--empty">退回时没有填写意见。你可以现在写下希望怎么改，再让 AI 动手；也可以自己编辑脚本。</p>`}
      </div>
      <ol class="rework-steps" aria-label="退回后的三步">
        <li class="is-current"><span class="rework-step-no">1</span><div><strong>你来决定怎么改</strong><p>让 AI 按意见重写，或自己编辑脚本与分镜</p></div></li>
        <li><span class="rework-step-no">2</span><div><strong>AI 重新制作并预审</strong><p>配音、画面、成片、质检和 AI 预审自动接着做</p></div></li>
        <li><span class="rework-step-no">3</span><div><strong>你再次审核</strong><p>AI 完成后会停下来，不会自动通过或发布</p></div></li>
      </ol>
      <div class="rework-actions">
        ${aiReady ? `<button class="btn btn-primary" type="button" data-action="ai-rewrite" data-id="${esc(project.id)}">${icon("refresh")}让 AI 按意见重写并重做</button>` : ""}
        <button class="btn ${aiReady ? "btn-secondary" : "btn-primary"}" type="button" data-action="edit-script" data-id="${esc(project.id)}">${icon("pen")}${aiReady ? "自己编辑脚本与分镜" : "编辑脚本与分镜"}</button>
        ${helpButton("rework")}
      </div>
      <p class="rework-foot">${aiReady
        ? `${icon("aperture")}<span>会调用「${esc(provider)}」参考上一版脚本改写，再重新配音与制作，可能产生模型和配音费用；完成后停下等你重新审核，不会自动发布。</span>`
        : `${icon("info")}<span>当前写作使用「${esc(provider)}」，它不会理解退回意见，所以这里不提供自动改写。要自动改写，请到 <a class="text-link" href="#/settings/channels">模型渠道</a> 启用大模型并切换脚本写作方式，或改用本机 Agent；也可以直接手动编辑脚本。</span>`}</p>
    </section>`;
  }

  function openRewriteDialog(id) {
    const detail = STATE.detail;
    const project = detail?.project;
    if (!project || project.id !== id) return;
    const info = flowInfo(project, detail.publications);
    if (!info.rejected) {
      toast("只有当前版本被人工退回后，才能让 AI 按退回意见改写。", "warning");
      return;
    }
    const draft = String(info.human.note || "").trim();
    const brandOnly = looksLikeBrandOnlyFeedback(draft);
    if (!canAiRewrite() && !brandOnly) {
      toast("当前是离线提纲生成器，不会理解这类退回意见。请手动编辑脚本，或先到「模型与配音」选择在线模型或本机 Agent；如果只是 LOGO/应用名等品牌标识问题，可直接填写后重新渲染。", "warning");
      return;
    }
    const provider = aiProviderLabel();
    const body = `<div class="modal-form-shell">
      <div class="rework-dialog-summary">
        <div class="rework-dialog-ai"><span class="rework-ai-mark">${icon("aperture")}</span><div><strong>${brandOnly ? "由渲染器重新制作，不把标识变更写进口播" : "AI 将按你的要求改稿并重做"}</strong><span>${brandOnly ? "保留原脚本与选题 · 用当前「小芽」品牌层重新渲染" : `${esc(provider)} · 会参考上一版脚本`}</span></div></div>
        <ol class="rework-dialog-flow">${brandOnly ? "<li><b>1</b>保留脚本，刷新品牌与画面</li><li><b>2</b>重新配音、制作并预审</li><li><b>3</b>停下，等你重新审核</li>" : "<li><b>1</b>重写脚本与分镜</li><li><b>2</b>重新配音、制作并预审</li><li><b>3</b>停下，等你重新审核</li>"}</ol>
      </div>
      <div class="field"><label class="field-label" for="rw-note">给 AI 的修改要求 <span class="field-opt">必填，可继续补充</span></label><textarea class="text-area" id="rw-note" maxlength="2000" rows="6" placeholder="例如：口播更像在和人聊天，开头三秒先给结论，画面不要像 PPT…">${esc(draft)}</textarea></div>
      <div class="modal-tip">${icon("shield")}<span>${brandOnly ? "这条意见只会触发重新渲染与制作：不改写脚本、不调用大模型，旧成片、旧配图和旧审核结论会失效（配乐设置保留）。重新配音可能产生费用；完成后不会自动通过审核或发布。" : "改写会替换当前脚本，并清空旧成片、旧配图和旧审核结论（配乐设置保留）。模型、配音和重新制作可能产生费用；完成后不会自动通过审核或发布。"}</span></div>
      <div class="form-alert" id="rw-alert" hidden></div>
    </div>`;
    openModal({
      eyebrow: "AI REWORK / 按退回意见重写",
      title: brandOnly ? "按这条意见重新制作？" : "让 AI 按退回意见重写并重做？",
      desc: brandOnly ? "品牌标识与画面由当前渲染器重新生成，不会把“LOGO 已换新”写进脚本；完成后仍然由你审核。" : "AI 会先改写脚本，再自动重新制作和预审；最后一步仍然由你审核。",
      size: "md",
      body,
      footer: `<button class="btn btn-secondary" type="button" data-action="close-modal">取消</button><button class="btn btn-primary" type="button" id="rw-submit">${icon("aperture")}${brandOnly ? "开始重新制作" : "开始重写并重做"}</button>`,
    });
    const submit = $("#rw-submit");
    submit?.addEventListener("click", async () => {
      const text = String($("#rw-note")?.value || "").trim();
      if (!text) {
        showFormAlert("rw-alert", "请先写清楚希望 AI 改什么，再开始重写。");
        $("#rw-note")?.focus();
        return;
      }
      submit.disabled = true;
      submit.innerHTML = `<span class="spinner"></span>正在启动 AI…`;
      closeModal();
      await runAiRework(id, text);
    });
  }

  function looksLikeBrandOnlyFeedback(note) {
    const text = String(note || "");
    const brand = /logo|标识|标志|应用名|应用名称|品牌名|页眉|页脚|角标|水印|图标/i.test(text);
    // Brand-only fast path is intentionally conservative: any copy, pacing,
    // style or explicit change request keeps the model rewrite path.
    const other = /口播|台词|文案|标题|简介|话题|tag|配音|声音|语气|语速|读错|念错|错别字|事实|来源|数据|数字|逻辑|开头|结尾|内容|太啰嗦|更直接|重写|删掉|增加|补充|换成|改成|ppt|幻灯片|课件|静态|单调|模板|版式|画面|美术|配色|颜色|字体|字号|字幕|排版|动画|动效|转场|封面|竖屏|横屏|比例|遮挡|重叠|裁切|节奏|太快|太慢|生动|变化|不动|很空|卡片/i.test(text);
    return brand && !other;
  }

  async function runAiRework(id, note) {
    if (STATE.working.has(id)) return;
    const brandOnly = looksLikeBrandOnlyFeedback(note);
    const revision = STATE.detail?.project?.id === id ? STATE.detail.revision : undefined;
    STATE.preflight = null;
    STATE.working.set(id, { kind: brandOnly ? "rework-produce" : "rework-script", startedAt: Date.now() });
    render();
    toast(brandOnly ? "这条意见属于品牌/标识层：将保留原脚本，由当前渲染器重新制作，不把标识变更写进口播。" : "AI 已开始按你的退回意见改写脚本。完成后会自动重新制作并预审；这期间不要关闭小芽。", "info", brandOnly ? "正在重新制作" : "AI 正在处理");
    let scriptSaved = false;
    try {
      await api(`/api/projects/${encodeURIComponent(id)}/rewrite`, { method: "POST", body: { revision, note } });
      scriptSaved = true;
      STATE.working.set(id, { kind: "rework-produce", startedAt: Date.now() });
      try { await loadCore(); } catch (_) {}
      if (STATE.route.view === "project" && STATE.route.id === id) await loadDetail(id, { keepPreflight: false, silent: true });
      const data = await api(`/api/projects/${encodeURIComponent(id)}/produce`, { method: "POST", body: { force: true } });
      const report = data.report || data;
      STATE.working.delete(id);
      await loadCore();
      await loadDetail(id, { keepPreflight: false });
      if (report.qa_passed && report.ai_review_ok) toast(brandOnly ? "已保留原脚本，并用当前「小芽」品牌层重新制作、生成新的 AI 预审。请重新审核；通过并确认发布前不会上传。" : "AI 已按退回意见重写脚本并重新制作，新的 AI 预审已生成。请重新审核；通过并确认发布前不会上传。", "success", brandOnly ? "已重新制作完成，等你重新审核" : "AI 已重做完成，等你重新审核");
      else if (report.qa_passed) toast("脚本已重写，成片已重新生成，但 AI 预审尚未完成。请在审核面板重试 AI 预审。", "warning", "AI 已重做，预审待重试");
      else toast(report.message || "脚本已按意见改写，但重新制作未通过质检。请查看质检报告处理。", "warning", "脚本已改写，制作需处理");
    } catch (error) {
      STATE.working.delete(id);
      try { await loadCore(); } catch (_) {}
      if (STATE.route.view === "project" && STATE.route.id === id) await loadDetail(id, { keepPreflight: true });
      if (scriptSaved) toast(`${error.message || String(error)}。新脚本已保存，可在项目页点「重新制作」重试。`, "error", "脚本已改写，重新制作未完成");
      else toast(error.message || String(error), "error", "AI 改写未完成");
    }
  }

  function visibilityOptions() {
    return [["public", "公开", "所有人可见"], ["private", "仅自己", "先私下核对"], ["friends", "好友", "仅互关朋友"]].map(([key, label, hint]) => `<label class="vis-option${STATE.previewVisibility === key ? " is-selected" : ""}"><input type="radio" name="visibility" value="${key}"${STATE.previewVisibility === key ? " checked" : ""}><span class="vis-radio"></span><span class="vis-text"><strong>${label}</strong><small>${hint}</small></span></label>`).join("");
  }

  function publishPanel(project, publications) {
    const info = flowInfo(project, publications);
    if (!info.approved || info.unknown || info.submitted) return "";
    const drafts = STATE.preflight?.projectId === project.id ? STATE.preflight.publications || [] : [];
    const sheets = drafts.filter(p => p.status !== "submitted").map(previewSheet).join("");
    const remaining = (project.target_account_ids || []).length - info.sentCount;
    const download = project.artifacts?.video ? `<button class="btn btn-secondary btn-sm" type="button" data-action="download-video" data-id="${esc(project.id)}">${icon('video')}下载成片</button>` : '';
    return `<section class="preflight-panel" aria-label="发布">
      <div class="preflight-head"><div class="preflight-title">发布到抖音${helpButton("publish-safety")}</div><span class="preflight-safe-tag">${icon("shield")}预览不会上传</span></div>
      <p class="preflight-desc">选好谁可以看，预览后逐个账号确认提交。</p>
      <div class="preflight-controls"><div class="visibility-options" role="radiogroup" aria-label="谁可以看">${visibilityOptions()}</div><button class="btn btn-primary" type="button" data-action="preview-publish" data-id="${esc(project.id)}"${remaining ? '' : ' disabled'}>${icon("publish")}发布预览${remaining > 1 ? ` · ${remaining} 个账号` : ''}</button>${download}</div>
      ${sheets}
    </section>`;
  }

  function previewSheet(pub) {
    if (!pub) return "";
    const [statusLabel] = STATUSES[pub.status] || [pub.status];
    const platform = platformForPublication(pub);
    const published = pub.status === "submitted";
    const unknown = pub.status === "outcome_unknown";
    const failed = pub.status === "failed" || pub.status === "needs_auth";
    const canReal = !published && !unknown;
    let notice = "";
    if (published) notice = `<div class="preview-notice preview-notice--success preview-notice--compact">${icon("check-circle")}<span>平台已受理；公开可见性请到平台核对。</span></div>`;
    else if (unknown) notice = `<div class="preview-notice preview-notice--warning preview-notice--compact">${icon("alert-triangle")}<span>上次写入结果未知；不会自动重试，请先到平台核对。</span></div>`;
    else if (failed) notice = `<div class="preview-notice preview-notice--error preview-notice--compact">${icon("alert-circle")}<span>${esc(pub.error || "上次发布未成功，请处理后重试。")}</span></div>`;
    else if (pub.status === "dry_run") notice = `<div class="preview-notice preview-notice--info preview-notice--compact">${icon("shield")}<span>已模拟提交，视频没有上传。</span></div>`;
    const account = accountName(pub.account_id);
    const actions = `<div class="action-bar preview-actions">
      ${published && pub.url ? `<a class="btn btn-primary btn-sm" href="${esc(pub.url)}" target="_blank" rel="noopener noreferrer">${icon("external")}打开作品</a>` : ""}
      ${!published && !unknown && pub.status !== 'dry_run' ? `<button class="btn btn-secondary btn-sm" type="button" data-action="dry-run-publish" data-id="${esc(pub.id)}">${icon("shield")}模拟提交（不上传）</button>` : ""}
      ${canReal ? `<button class="btn btn-primary btn-sm" type="button" data-action="real-publish" data-id="${esc(pub.id)}">${icon("publish")}发布到抖音…</button>` : `<span class="pub-safe-hint">${icon("shield")}${published ? "不会重复发送" : unknown ? "不会自动重发" : "仅限本地预览"}</span>`}
    </div>`;
    const copy = `<details class="preview-copy"><summary>查看文案与话题 <span>${esc(String(pub.description || "").length)} 字 · ${(pub.tags || []).length} 个话题</span></summary><p class="preview-copy-text">${esc(pub.description)}</p><div class="tag-row preview-tags">${(pub.tags || []).map((tag) => `<span class="tag">${esc(tag)}</span>`).join("")}</div></details>`;
    return `<div class="preview-sheet" aria-live="polite">
      <div class="preview-sheet-head"><div class="preview-title-wrap"><div class="preview-sheet-title">${esc(pub.title)}</div></div><span class="pub-status pub-status--${esc(pub.status)}">${esc(statusLabel)}</span></div>
      <div class="preview-meta">
        <div class="preview-meta-item"><dt>目标账号</dt><dd>${esc(account)}</dd></div>
        <div class="preview-meta-item"><dt>发布方式</dt><dd>${esc(platform.channel)}</dd></div>
        <div class="preview-meta-item"><dt>可见范围</dt><dd>${esc(VISIBILITY_LABEL[pub.visibility] || pub.visibility)}</dd></div>
      </div>
      ${copy}
      ${notice}
      <div class="preview-sheet-foot"><details class="preview-copy"><summary>记录编号</summary><code>${esc(pub.id)}</code></details>${actions}</div>
    </div>`;
  }

  function accountName(accountId) {
    if (!accountId) return "未关联账号";
    const account = accountById(accountId);
    return account ? account.display_name : accountId;
  }

  function qaCheckHtml(check) {
    const cls = check.passed ? "is-pass" : check.severity === "error" ? "is-fail" : check.severity === "warning" ? "is-warning" : "is-pass";
    const ic = check.passed ? "check-circle" : check.severity === "error" ? "alert-circle" : check.severity === "warning" ? "alert-triangle" : "info";
    const pill = check.passed ? `<span class="qa-mini-pill qa-mini-pill--pass">通过</span>` : `<span class="qa-mini-pill qa-mini-pill--fail">${check.severity === "error" ? "未通过" : "提醒"}</span>`;
    return `<div class="qa-check ${cls}"><span class="qa-check-icon">${icon(ic)}</span><div class="qa-check-main"><div class="qa-check-head"><span class="qa-check-label">${esc(check.label)}</span>${pill}</div><p class="qa-check-detail">${esc(check.detail)}</p></div></div>`;
  }

  // Cut-level QA failures may carry an explicit repair suggestion from the
  // producer. Keep this tolerant of older reports where the field is absent
  // (or where suggestions are returned as strings instead of objects).
  function qaRepairSuggestions(project, checks) {
    const reportSuggestions = project.qa?.repair_suggestions || project.repair_suggestions;
    const raw = Array.isArray(reportSuggestions) && reportSuggestions.length
      ? reportSuggestions
      : checks.filter(check => !check.passed && String(check.id || '').startsWith('cut_')).map(check=>({
          ...check,
          suggestion: check.suggestion || check.repair_suggestion || ({cut_black:'替换异常素材，或在对应时间检查画面后重新制作。',cut_motion:'给这一幕绑定相关素材，或缩短旁白并调整分镜；单独重做不会自动改变内容。',cut_audio:'检查配音配置和音量后重新制作，避免全片静音或爆音。'})[check.id]
        }));
    if (!raw.length) return '';
    const items = raw.map(item => {
      const text = typeof item === 'string' ? item : item?.suggestion || item?.repair_suggestion || item?.detail || item?.action;
      return text ? `<li>${esc(text)}</li>` : '';
    }).filter(Boolean).join('');
    if (!items) return '';
    return `<div class="qa-repair-box"><div class="qa-repair-copy"><strong>${icon('refresh')}建议动作</strong><ul>${items}</ul><p>试剪只改变镜头节奏，不修复配音或黑屏。修改原稿后需重新制作和审核。</p></div></div>`;
  }

  function visualCoverage(qa) {
    const spans = qa.visual_spans || [];
    if (!spans.length) return '';
    const labels = {video:'视频',freeze:'末帧定格',image:'图片',graphics:'文字或图形',spoken:'字幕口播',mascot:'小芽角色讲解',unknown:'视频时长未知'};
    const seconds = kind => spans.reduce((n,s)=>n+(s.kind===kind ? s.end_sec-s.start_sec : 0),0);
    const held = seconds('freeze');
    return `<details class="qa-details" ${held>=1.5?'open':''}><summary>画面来源 · 视频 ${seconds('video').toFixed(1)} 秒${seconds('mascot')>0?` · 角色 ${seconds('mascot').toFixed(1)} 秒`:''}${held>0?` · 定格 ${held.toFixed(1)} 秒`:''}</summary>
      <p class="field-hint">按剪辑时间轴和素材时长估算，不代表实拍或持续运动。点击时间段回看。</p>
      <div class="creative-summary">${spans.map(s=>`<button type="button" class="btn btn-secondary btn-sm" data-action="seek-visual" data-kind="${esc(s.kind)}" data-time="${Number(s.start_sec)}" data-end="${Number(s.end_sec)}">${labels[s.kind] || '未知'} · ${s.start_sec.toFixed(1)}–${s.end_sec.toFixed(1)} 秒</button>`).join('')}</div></details>`;
  }

  function qaPanel(project) {
    const qa = project.qa;
    if (!qa) {
      return `<section class="panel qa-panel"><div class="panel-head"><div><span class="panel-kicker">QUALITY GATE</span><h2 class="panel-title">质检报告</h2></div></div><div class="compact-empty">${icon("shield")}<div><strong>还没有质检报告</strong><p>制作完成后会自动检查。</p></div></div></section>`;
    }
    const probe = qa.video;
    const checks = qa.checks || [];
    const issues = checks.filter((check) => !check.passed);
    const issueHtml = issues.length
      ? `<div class="qa-check-list qa-issue-list">${issues.map(qaCheckHtml).join("")}</div>`
      : `<div class="review-all-clear">${icon("check-circle")}没有需要注意的检查项</div>`;
    const allDetails = `<details class="qa-details"><summary><span>全部 ${checks.length} 项质检</span><small>展开查看</small></summary><div class="qa-check-list">${checks.map(qaCheckHtml).join("")}</div></details>`;
    const repairSuggestions = qaRepairSuggestions(project, checks);
    return `<section class="panel qa-panel">
      <div class="panel-head"><div><span class="panel-kicker">QUALITY GATE</span><h2 class="panel-title">质检报告</h2></div></div>
      <div class="qa-overview"><div class="qa-verdict ${qa.passed ? "qa-verdict--pass" : "qa-verdict--fail"}"><span class="qa-verdict-icon">${icon(qa.passed ? "check-circle" : "alert-circle")}</span><div><strong>${qa.passed ? "质检通过" : "质检未通过"}</strong><small>${esc(fmtDate(qa.checked_at))}</small></div></div></div>
      ${probe ? `<div class="qa-probe"><span class="qa-probe-chip">${icon("video")}<strong>${probe.width}×${probe.height}</strong></span><span class="qa-probe-chip">${icon("clock")}<strong>${Number(probe.duration_sec || 0).toFixed(2)} 秒</strong></span><span class="qa-probe-chip">${icon("play")}<strong>${Number(probe.fps || 0).toFixed(2)} fps</strong></span><span class="qa-probe-chip">${icon("audio")}<strong>${esc(probe.audio_codec || "无音轨")}</strong></span><span class="qa-probe-chip">${icon("document")}<strong>${esc(probe.video_codec || "—")}</strong></span></div>` : ""}
       ${checks.some(c=>String(c.id || '').startsWith('cut_')) ? `<details class="qa-details" ${issues.some(c=>String(c.id || '').startsWith('cut_'))?'open':''}><summary>成片实测 · 画面与声音</summary><p class="field-hint">检测本地成片信号，不判断画面是否符合事实。点击镜头时间回看。</p><div class="creative-summary">${(qa.shot_starts || (project.timeline?.scenes||[]).map(s=>s.start_sec)).map((t,i)=>`<button type="button" class="btn btn-secondary btn-sm" data-action="seek-cut" data-time="${Number(t)}">${i+1} 镜 · ${Number(t).toFixed(1)} 秒</button>`).join('')}</div>${checks.filter(c=>String(c.id || '').startsWith('cut_')).map(qaCheckHtml).join('')}</details>` : ''}
       ${visualCoverage(qa)}
       ${repairSuggestions}
       ${qa.inspected_sha256 && project.artifacts?.video ? `<div class="qa-repair-box"><div class="qa-repair-copy"><strong>节奏试剪</strong><p>复用原配音，不改变成片和审核。各模式预览分开保存。</p><select class="select-input" aria-label="试剪方式" id="recut-mode"><option value="recut">常规 · 拆分长镜头</option><option value="fast_cut">快剪 · 按字幕和分句切镜</option><option value="spoken_fast">字幕口播 + 快剪</option></select></div><button class="btn btn-secondary btn-sm" data-action="recut" data-id="${esc(project.id)}" type="button">生成对照版</button></div><div id="recut-result" aria-live="polite"></div>`:''}
       ${issueHtml}
      ${allDetails}
    </section>`;
  }

  function artifactPanel(project) {
    const artifacts = project.artifacts || {};
    const id = encodeURIComponent(project.id);
    const version = encodeURIComponent(project.updated_at || "");
    const rows = [];
    const add = (exists, title, desc, path, href, iconName) => {
      if (!exists) return;
      rows.push(`<div class="artifact-row"><span class="artifact-icon">${icon(iconName)}</span><div class="artifact-copy"><span class="artifact-title">${esc(title)}</span><span class="artifact-desc">${esc(desc)}</span></div>${href ? `<a class="artifact-link" href="${href}" target="_blank" rel="noopener">打开 ${icon("arrow-up-right")}</a>` : ""}</div>`);
    };
    add(Boolean(artifacts.video), "成片", "MP4 视频", artifacts.video, `/api/projects/${id}/files/video?v=${version}`, "video");
    add(Boolean(artifacts.cover), "封面", "竖版图片", artifacts.cover, `/api/projects/${id}/files/cover?v=${version}`, "image");
    add(Boolean(artifacts.subtitles), "字幕", "SRT 时间轴", artifacts.subtitles, `/api/projects/${id}/files/subtitles?v=${version}`, "document");
    add(Boolean(artifacts.package), "发布交付包", "完整交付文件", artifacts.package, "", "folder");
    const root = STATE.summary?.workspace?.root || "";
    const fullRoot = root ? `${root.replace(/[\\/]$/, "")}\\projects\\${project.id}` : `projects/${project.id}`;
    return `<section class="panel"><div class="panel-head"><h2 class="panel-title">视频文件</h2></div>${rows.length ? `<div class="artifact-list">${rows.join("")}</div>` : `<div class="compact-empty compact-empty--small">${icon("folder")}<div><p>制作完成后，在这里打开视频、封面和字幕。</p></div></div>`}<details class="artifact-root-details"><summary>项目文件夹</summary><code>${esc(fullRoot)}</code></details></section>`;
  }

  function managedMaterials(project) {
    const scenes = project.script?.scenes || [];
    if (!scenes.length) return '';
    const allowed = new Map(assetsAvailableForProject(project).map(a => [a.id,a]));
    const bgm = project.style?.bgm_asset_id;
    const pictures = scenes.map((scene,i) => {
      const asset = allowed.get(scene.visual_asset);
      const name = scene.visual_asset ? asset?.name || '素材不可用' : '主题背景';
      return `<li>${asset?.kind === 'image' ? `<img loading="lazy" alt="${esc(name)}" src="${mediaUrl(`/api/assets/${encodeURIComponent(asset.id)}/thumbnail`)}">` : icon('image')}<span>第 ${i+1} 幕 · ${esc(name)}${asset ? `<small>${esc(asset.license || '未填写使用许可')}</small>` : ''}</span></li>`;
    }).join('');
    return `<div class="managed-materials"><strong>配乐 · ${esc(bgm ? allowed.get(bgm)?.name || '素材不可用' : '无')}</strong><ul>${pictures}</ul></div>`;
  }

  function scriptPanel(project) {
    const script = project.script;
    const scenes = script?.scenes || [];
    const assetNames = Object.fromEntries(STATE.assets.map((a) => [a.id, a.name]));
    const scenesHtml = scenes.length ? `<div class="scene-list">${scenes.map((scene, index) => `<div class="scene-item"><span class="scene-number">${String(index + 1).padStart(2, "0")}</span><div class="scene-content"><div class="scene-top"><div class="scene-headline">${esc(scene.headline)}</div>${scene.visual_asset ? `<span class="scene-asset has-asset">${icon("image")}<span class="scene-asset-name">${esc(assetNames[scene.visual_asset] || scene.visual_asset)}</span></span>` : `<span class="scene-asset">${icon("pen")}程序自绘背景</span>`}</div>${scene.subheadline ? `<p class="scene-subheadline">${esc(scene.subheadline)}</p>` : ""}<div class="scene-narration"><span class="scene-label">口播</span><p>${esc(scene.narration)}</p></div></div></div>`).join("")}</div>` : `<div class="compact-empty compact-empty--small">${icon("pen")}<div><p>还没有脚本。开始制作时，会先生成脚本。</p></div></div>`;
    return `<details class="panel script-panel"><summary class="script-summary"><div class="script-summary-copy"><span class="panel-kicker">SCRIPT / STORYBOARD</span><div class="script-summary-title-row"><h2 class="panel-title">脚本与分镜</h2>${script ? `<span class="script-count">${scenes.length} 幕</span>` : ""}</div></div><span class="collapse-hint">展开 / 收起<span class="collapse-icon">${icon("chevron-down")}</span></span></summary>${managedProject(project) ? managedMaterials(project) : ''}${scenesHtml}</details>`;
  }

  function accountChipsHtml(project) {
    const ids = project.target_account_ids || [];
    if (!ids.length) return `<div class="target-accounts-empty">${icon("alert-triangle")}还没有归属抖音号。</div>`;
    return `<div class="target-accounts-list">${ids.map((id) => {
      const account = accountById(id);
      const bridge = (STATE.summary?.bridge_accounts || []).includes(id);
      return `<span class="account-chip"><span class="account-chip-icon">${icon("video")}</span><span class="account-chip-copy"><strong>${esc(account?.display_name || id)}</strong><small>${bridge ? "其他发布工具" : esc(accountChannel(account))}</small></span></span>`;
    }).join("")}</div>`;
  }

  function managedDetails(project, info, operation) {
    const {m,mode,gate,stage,legacy} = operation;
    const action = (id, label, primary=false) => `<button type="button" class="btn btn-${primary?'primary':'secondary'} btn-sm" data-crew-action="${id}">${esc(label)}</button>`;
    const approval = ['materials','video','changes'].includes(stage) && !info.locked;
    // Recording a rejection itself changes the project revision. In the
    // rejected state, "modified" means the operator has actually changed the
    // content since (which clears the old cut), not merely that the review
    // decision was saved.
    const rejectedNow = stage === 'changes' && Boolean(gate.rejected || info.rejected);
    const artifactsCleared = !project.artifacts?.video;
    const changed = approval && (rejectedNow ? artifactsCleared : gate.revision !== STATE.detail.revision);
    const canResubmit = changed && !project.artifacts?.video;
    const canApprove = approval && !changed && !rejectedNow && (stage === 'materials' || (stage === 'video' && info.aiCurrent && info.produced && project.artifacts.video));
    const policy = {full:'素材与成片均需审批',video:'只审成片',auto:'低风险免审',legacy:'仅自动制作，审核和发布由你决定'}[mode];
    const note = changed ? (canResubmit ? '修改已保存。交回托管后，小芽会按当前方案重新安排制作与审批。' : '内容已变化，旧审批已失效。请检查分镜并保存修改。') : operation.note;
    const humanNote = stage === 'changes' ? String(project.review?.human?.note || project.review?.last_rejection?.note || '').trim() : '';
    const buttons = [];
    if (approval) {
      buttons.push(action('preview','查看分镜与素材'));
      buttons.push(action('edit',changed ? '继续修改' : stage === 'changes' ? '修改脚本与分镜' : '退回修改'));
      if (canResubmit) buttons.push(action('revise','重新交给托管',true));
      if (canApprove) buttons.push(action('approve',stage === 'materials' ? '批准素材并制作' : '批准成片并投稿',true));
    } else if (stage === 'blocked') {
      buttons.push('<a class="btn btn-secondary btn-sm" href="#/settings">检查设置</a>');
      if (!info.locked) buttons.push(action('resume','继续运营',true));
    }
    return `<section id="managed-project" class="managed-project" data-managed-stage="${changed?'edited':stage}" data-id="${esc(project.id)}">
      <div class="managed-caption">${icon('aperture')}AI 委托 · ${esc(policy)}${legacy?'':` · ${esc(VISIBILITY_LABEL[m.spec.visibility] || '请核对可见范围')}`}</div>
      <strong aria-live="polite">${esc(changed ? '等待重新送审' : operation.label)}</strong>
      <p>${esc(note)}</p>
      ${humanNote ? `<div class="managed-rejection"><span class="managed-rejection-label">你的退回意见</span><blockquote>${esc(humanNote)}</blockquote></div>` : ''}
      ${stage === 'blocked' ? '<p>重试可能再次产生费用，请先核对服务状态。</p>' : ''}
      <div class="managed-actions">${buttons.join('')}<a class="back-link" href="#/mandates">查看运营方案${icon('arrow-right')}</a></div>
    </section>`;
  }

  async function handleCrewAction(button) {
    const detail = STATE.detail;
    const project = detail?.project;
    if (!project || project.id !== button.closest('#managed-project')?.dataset.id) return;
    const operation = managedProject(project, flowInfo(project, detail.publications));
    if (!operation) return;
    const {m, gate, legacy} = operation;
    const command = button.dataset.crewAction;
    if (command === 'preview') {
      const board = $('.detail-main .script-panel');
      if (board) { board.open = true; board.scrollIntoView({block:'start'}); }
      return;
    }
    if (command === 'edit') return openScriptEditor(project.id);
    const body = command === 'approve' ? {revision:gate.revision,project_id:project.id,kind:gate.kind,confirmed:true}
      : command === 'revise' ? {project_id:project.id,revision:detail.revision,confirmed:true} : {retry:true,accept_config:true};
    const lead = command === 'resume' ? `将使用当前设置（${providerSummary()}）继续。重新调用配音、写作等在线服务可能产生额外费用。`
      : command === 'revise' ? '此前的审批会失效。小芽将按当前方案重新安排制作和审核，可能产生额外费用。'
      : gate.kind === 'materials' ? '请核对分镜、素材使用权和配乐。批准后将自动制作，可能产生配音费用。'
      : '请确认已看过成片和预审意见。批准后会按以下账号与可见范围自动投稿。';
    const rows = [['项目',projectTitle(project)], ['抖音账号',accountName(m.spec.account_id)]];
    if (!legacy) rows.push(['可见范围',VISIBILITY_LABEL[m.spec.visibility] || '请核对运营方案']);
    confirmDialog({title:button.textContent.trim() + '？',lead,rows,
      note:legacy ? '成片仍需你手动审核和发布。' : m.spec.approval === 'auto' ? '低风险视频可自动投稿。中风险需审批，高风险需修改。' : '成片批准后将自动投稿。',
      confirmLabel:button.textContent.trim(), onConfirm:()=>managedAction(m.id,command,body)});
  }

  // Jianying voice for formal production is deliberately per-scene and
  // persisted. This panel never submits raw MCP arguments; it only uses the
  // validated Xiaoya voice-job endpoints.
  const PRODUCTION_VOICE_STAGES = { starting:"正在创建/提交", running:"剪映处理中", accepted:"等待取回音频", needs_switch:"等待确认切换草稿", needs_confirmation:"等待你的确认", needs_reply:"等待你的回答", needs_export_open:"等待重新打开原工程", completed:"已完成", failed:"未完成", cancelled:"已取消" };
  function productionVoicePanel(project) {
    const pv = STATE.productionVoice;
    if (!pv || pv.projectId !== project.id || !pv.enabled || !project.script?.scenes?.length) return "";
    const scenes = pv.scenes || [];
    const scoped = (pv.jobs || []).filter(j => j.script_hash === pv.script_hash && j.kind === "production");
    const byScene = new Map();
    for (const job of scoped) { if (!byScene.has(job.scene_index)) byScene.set(job.scene_index, job); }
    const ready = scenes.filter((_,i) => { const j = byScene.get(i); return j?.job?.stage === "completed" && j.output?.path; }).length;
    const active = scenes.map((_,i) => byScene.get(i)).find(j => j && !["completed","failed","cancelled"].includes(j.job?.stage));
    const busy = Boolean(pv.busy);
    const rows = scenes.map((scene, i) => {
      const job = byScene.get(i); const st = job?.job?.stage;
      const readyOne = st === "completed" && Boolean(job.output?.path);
      const label = readyOne ? `已完成 · ${job.preview?.voice || job.job?.selected_voice_label || "剪映音色"} · ${Number(job.output?.duration_sec || 0).toFixed(1)} 秒` : st ? (PRODUCTION_VOICE_STAGES[st] || st) : "尚未开始";
      return `<div class="meta-item" data-production-scene="${i}" data-scene-state="${esc(st || "todo")}" style="align-items:flex-start;gap:8px"><span class="meta-label">第 ${i+1} 幕</span><span class="meta-value"><strong>${esc(scene.headline || "分镜 " + (i+1))}</strong><br><small>${esc(label)}</small></span></div>`;
    }).join("");
    let controls = "";
    let activeInfo = "";
    if (active) {
      const s = active.job || {}; const st = s.stage;
      activeInfo = `<p><strong>正在处理第 ${active.scene_index+1} 幕：${esc(PRODUCTION_VOICE_STAGES[st] || st)}</strong></p><p>${esc(s.message || "")}</p>`;
      const job = esc(active.job_id);
      if (!busy && st === "needs_switch") {
        controls = `<button class="btn btn-primary btn-sm" type="button" data-action="production-voice-choice" data-job="${job}" data-choice="confirm">切换草稿并继续配音</button><button class="btn btn-secondary btn-sm" type="button" data-action="production-voice-choice" data-job="${job}" data-choice="cancel">暂不切换</button>`;
      } else if (!busy && st === "needs_confirmation") {
        const items = (s.interactions || []).filter(i => i.can_confirm);
        if (items.length) {
          const item = items[0];
          if (item.kind === "script") {
            const voices = item.voices || [];
            controls = `${item.title ? `<p><strong>${esc(item.title)}</strong></p>` : ""}${item.text ? `<blockquote>${esc(item.text)}</blockquote>` : ""}${voices.length ? `<label class="field-label" for="production-voice-option">剪映本次给出的真实音色候选</label><select class="select-input" id="production-voice-option">${voices.map(v => `<option value="${esc(v.value)}"${v.value === item.selected_voice ? " selected" : ""}>${esc(v.label)}</option>`).join("")}</select>` : `<p class="field-hint">剪映没有给出可选音色，确认表示沿用其建议。</p>`}<button class="btn btn-primary btn-sm" type="button" data-action="production-voice-choice" data-job="${job}" data-choice="confirm">确认音色并继续原任务</button>`;
          } else if (item.kind === "commerce") {
            controls = `<p><strong>请确认本次剪映积分消耗</strong></p><p>${esc(item.description || "")} ${esc(item.amount || "")} ${esc(item.balance || "")}</p><p class="field-hint">仅确认这张回执列出的本次操作，不购买会员或充值。</p><button class="btn btn-primary btn-sm" type="button" data-action="production-voice-choice" data-job="${job}" data-choice="confirm">同意本次消耗并继续</button>`;
          } else if (item.kind === "questions" && item.questions?.[0]?.options?.length) {
            controls = `<label class="field-label" for="production-voice-option">${esc(item.questions[0].title || item.title || "请选择")}</label><select class="select-input" id="production-voice-option">${item.questions[0].options.map(v => `<option value="${esc(v.value)}">${esc(v.label || v.value)}</option>`).join("")}</select><button class="btn btn-primary btn-sm" type="button" data-action="production-voice-choice" data-job="${job}" data-choice="confirm">提交所选答案</button>`;
          }
        }
        if (!controls) controls = `<button class="btn btn-secondary btn-sm" type="button" data-action="production-voice-advance" data-job="${job}">继续查询原任务</button>`;
      } else if (!busy && st === "needs_reply") {
        controls = `<label class="field-label" for="production-voice-reply">回答剪映助手的音色/风格问题</label><textarea class="text-area" id="production-voice-reply" maxlength="500" rows="2" placeholder="例如：自然男声"></textarea><button class="btn btn-primary btn-sm" type="button" data-action="production-voice-choice" data-job="${job}" data-choice="reply">发送答复并继续原任务</button>`;
      } else if (!busy && st === "needs_export_open") {
        controls = `<button class="btn btn-primary btn-sm" type="button" data-action="production-voice-choice" data-job="${job}" data-choice="confirm">打开原工程并继续导出</button>`;
      } else if (!busy && ["running","accepted","starting"].includes(st)) {
        controls = st === "starting" ? "" : `<button class="btn btn-secondary btn-sm" type="button" data-action="production-voice-advance" data-job="${job}">继续查询原任务</button>`;
      }
    } else if (!busy) {
      const next = scenes.findIndex((_,i) => { const j = byScene.get(i); return !(j?.job?.stage === "completed" && j.output?.path); });
      if (next >= 0) {
        const old = byScene.get(next); const retry = old && ["failed","cancelled"].includes(old.job?.stage);
        controls = `<button class="btn btn-primary btn-sm" type="button" data-action="production-voice-start" data-project="${esc(project.id)}" data-index="${next}">${retry ? `重新请求第 ${next+1} 幕配音` : `为第 ${next+1} 幕生成剪映配音`}</button>`;
        if (retry) activeInfo += `<p class="field-hint">上一请求：${esc(old.job?.message || old.job?.code || "未完成")}。重试会新建一次配音请求，可能消耗积分。</p>`;
      }
    }
    if (busy) activeInfo += `<p class="field-hint">正在等待剪映原生回执或原任务处理，请保持页面打开…</p>`;
    const finished = Boolean(project.artifacts?.video);
    const heading = finished
      ? (ready >= scenes.length ? "全部幕已就绪；重新制作时会使用这些配音" : "如要更换正式配音，逐幕完成后重新制作成片")
      : "逐幕生成并确认，全部完成后制作成片";
    const section = `<section class="next-action production-voice" id="production-voice" data-project="${esc(project.id)}"><div class="next-action-copy"><span class="overline">剪映正式配音 · 逐幕真实回传 ${ready}/${scenes.length}</span><div class="next-action-title">${esc(heading)}</div><p class="next-action-desc">每幕独立创建剪映任务并保存到本项目；不会复用试听音频。确认音色、积分或重试可能产生剪映费用。</p><div class="story-body">${rows}</div>${activeInfo ? `<div class="field-hint">${activeInfo}</div>` : ""}${busy ? "" : `<div class="settings-job-actions" style="display:flex;flex-wrap:wrap;gap:8px;margin-top:8px">${controls}</div>`}</div></section>`;
    // An already-finished cut should not push the actual review / next step
    // below the fold. Keep this optional tool folded until someone needs it.
    if (finished && !active && !busy) {
      return `<details class="voice-fold" id="production-voice-fold"><summary><span class="voice-fold-title">${icon("audio")}剪映正式配音 <small>逐幕真实回传 ${ready}/${scenes.length} · 成片已就绪，可选重配</small></span><span class="collapse-hint">展开 / 收起<span class="collapse-icon">${icon("chevron-down")}</span></span></summary>${section}</details>`;
    }
    return section;
  }

  async function refreshProductionVoice(projectId) {
    const data = await api(`/api/projects/${encodeURIComponent(projectId)}/jianying-voices`);
    if (STATE.route.view === "project" && STATE.route.id === projectId) STATE.productionVoice = { projectId, ...data };
  }
  async function startProductionVoice(projectId, index) {
    if (!window.confirm(`确认让剪映为第 ${index+1} 幕创建独立配音草稿并生成真实配音？这次会提交本幕台词并可能消耗剪映积分；后续音色/费用确认仍在原任务中逐项确认。`)) return;
    STATE.productionVoice = { ...(STATE.productionVoice || {}), projectId, busy: true };
    render();
    try {
      const envelope = await api(`/api/projects/${encodeURIComponent(projectId)}/jianying-voices`, { method:"POST", body:{ scene_index:index, allow_jianying_write:true } });
      await refreshProductionVoice(projectId);
      const st = envelope?.job?.stage;
      toast(st === "completed" ? "这一幕的剪映配音已导出并保存到项目。" : (envelope?.job?.message || "已收到剪映回执，请按面板继续确认或查询。"), st === "completed" ? "success" : "info", `第 ${index+1} 幕剪映配音`);
    } catch (error) {
      try { await refreshProductionVoice(projectId); } catch (_) {}
      STATE.productionVoice = { ...(STATE.productionVoice || {}), projectId, busy:false };
      toast(error.message || String(error), "error", "本幕剪映配音未完成");
    }
    if (STATE.route.view === "project" && STATE.route.id === projectId) render();
  }
  async function productionVoiceDecision(button) {
    const projectId = STATE.route.id; const jobId = button.dataset.job; const choice = button.dataset.choice;
    const active = (STATE.productionVoice?.jobs || []).find(j => j.job_id === jobId);
    if (!active || !projectId) return;
    const stage = active.job?.stage;
    let option = null;
    if (stage === "needs_reply") option = ($("#production-voice-reply")?.value || "").trim();
    else if (stage === "needs_confirmation") option = $("#production-voice-option")?.value || null;
    if (stage === "needs_reply" && !option) { toast("请先填写要回答剪映助手的音色或风格要求。", "warning"); return; }
    const prompt = stage === "needs_export_open" ? "确认由小芽重新打开原配音工程并继续原导出？不会重新生成或再次消耗配音。" : choice === "cancel" ? "确认取消这条剪映原任务或放弃本次切换？已产生的效果或积分不退，以剪映最终回执为准。" : "确认将这次选择回传给剪映原任务并继续？可能产生积分消耗，具体以剪映回执为准。";
    if (!window.confirm(prompt)) return;
    STATE.productionVoice = { ...STATE.productionVoice, busy:true }; render();
    try {
      const envelope = await api(`/api/settings/tts/jobs/${encodeURIComponent(jobId)}/decision`, { method:"POST", body:{ choice, ...(option !== null ? { option } : {}) } });
      await refreshProductionVoice(projectId);
      toast(envelope?.job?.stage === "completed" ? "这一幕已真实导出并保存。" : (envelope?.job?.message || "已收到新的剪映回执。"), envelope?.job?.stage === "completed" ? "success" : "info");
    } catch (error) {
      try { await refreshProductionVoice(projectId); } catch (_) {}
      STATE.productionVoice = { ...(STATE.productionVoice || {}), busy:false };
      toast(error.message || String(error), "error", "剪映确认未完成");
    }
    if (STATE.route.view === "project" && STATE.route.id === projectId) render();
  }
  async function productionVoiceAdvance(jobId) {
    const projectId = STATE.route.id; if (!jobId || !projectId) return;
    STATE.productionVoice = { ...STATE.productionVoice, busy:true }; render();
    try {
      const envelope = await api(`/api/settings/tts/jobs/${encodeURIComponent(jobId)}/advance`, { method:"POST" });
      await refreshProductionVoice(projectId);
      toast(envelope?.job?.stage === "completed" ? "这一幕已真实导出并保存。" : (envelope?.job?.message || "已继续查询原任务。"), envelope?.job?.stage === "completed" ? "success" : "info");
    } catch (error) {
      try { await refreshProductionVoice(projectId); } catch (_) {}
      STATE.productionVoice = { ...(STATE.productionVoice || {}), busy:false };
      toast(error.message || String(error), "error", "继续查询未成功");
    }
    if (STATE.route.view === "project" && STATE.route.id === projectId) render();
  }

  function sourcesDetailsHtml(script) {
    const refs = Array.isArray(script?.sources) ? script.sources : [];
    if (!refs.length) return "";
    const items = refs.map(source => {
      const rawUrl = String(source.url || "").trim();
      const url = /^https?:\/\//i.test(rawUrl) ? rawUrl : "";
      const title = esc(source.title || rawUrl || "未命名来源");
      const link = url ? `<a class="source-link" href="${esc(url)}" target="_blank" rel="noopener noreferrer">${title}</a>` : title;
      return `<li style="line-height:1.65">${link}${source.note ? `<p class="field-hint">${esc(source.note)}</p>` : ""}</li>`;
    }).join("");
    return `<details class="story-details" id="project-sources"><summary>${icon("link")}参考资料 · ${refs.length} 条</summary><div class="story-body"><ol style="margin:10px 0 6px;padding-left:20px;display:grid;gap:8px">${items}</ol><p class="field-hint">只记录脚本来源，不代表系统已验证；发布前仍需人工核对每条资料是否支持口播与引用。</p></div></details>`;
  }

  function renderDetail() {
    const route = STATE.route;
    if (STATE.detailLoading && !STATE.detail) return detailSkeleton();
    if (STATE.detailError) {
      return `<div class="state-card"><div class="state-card-icon">${icon("alert-triangle")}</div><h2 class="state-card-title">无法打开这个项目</h2><p class="state-card-text">${esc(STATE.detailError)}</p><div class="state-card-actions"><a class="btn btn-secondary" href="#/projects">${icon("arrow-left")}返回项目列表</a><button class="btn btn-primary" type="button" data-action="reload-detail" data-id="${esc(route.id || "")}">${icon("refresh")}重试</button></div></div>`;
    }
    if (!STATE.detail?.project) return detailSkeleton();
    const project = STATE.detail.project;
    const publications = STATE.detail.publications || [];
    const script = project.script;
    const info = flowInfo(project, publications);
    const busy = workingEntry(project.id);
    const scripted = Boolean(script);
    const produced = info.produced;
    const flowK = flowKey(project, publications);
    const operation = managedProject(project,info);
    const attention = projectAttention(project, info, operation);
    const rejected = info.rejected;
    const flow = attention?.owner === "ai" && !operation
      ? (attention.label.startsWith("AI") ? attention.label : `AI ${attention.label}`)
      : flowLabel(project, publications);
    let nextArea = "";
    const edit = `<button class="btn btn-secondary btn-sm" type="button" data-action="edit-script" data-id="${esc(project.id)}">${icon("pen")}${scripted ? "编辑脚本与选材" : "手写脚本"}</button>`;
    if (operation) {
      nextArea = managedDetails(project,info,operation);
    } else if (info.locked) {
      nextArea = `<div class="next-action"><div class="next-action-copy"><div class="next-action-title">${info.unknown ? "暂时无法确认发布结果" : info.submitted ? "视频已提交给抖音" : "部分账号已提交"}</div><p class="next-action-desc">${info.unknown ? "请先到抖音核对作品，避免重复上传。" : "是否已公开请到抖音查看。已提交的账号不会重复发送。"}</p></div></div>`;
    } else if (busy) {
      nextArea = workPanel(busy);
    } else if (!produced && !rejected) {
      nextArea = `<div class="next-action"><div class="next-action-copy"><span class="overline">下一步</span><div class="next-action-title">${scripted ? "检查脚本后制作成片" : "先写脚本，或直接制作"}</div><p class="next-action-desc"><a class="text-link" href="#/settings">${esc(providerSummary())}</a>${helpButton("produce")}</p></div><div class="next-action-actions"><button class="btn btn-primary" type="button" data-action="produce-project" data-id="${esc(project.id)}" data-force="false">${icon("play")}开始制作</button><button class="btn btn-secondary btn-sm" type="button" data-action="generate-script" data-id="${esc(project.id)}">${scripted ? "重新生成脚本" : "只生成脚本"}</button>${edit}</div></div>`;
    }
    const quietActions = produced && !busy && !info.locked && !rejected && !operation ? `<div class="quiet-actions">${edit}<button class="btn btn-secondary btn-sm" type="button" data-action="produce-project" data-id="${esc(project.id)}" data-force="true">${icon("refresh")}重新制作</button><button class="btn btn-ghost btn-sm" type="button" data-action="generate-script" data-id="${esc(project.id)}">重新生成脚本</button>${helpButton("remake")}</div>` : "";
    const viewer = project.artifacts?.video
      ? `<video controls playsinline preload="metadata" poster="${mediaUrl(`/api/projects/${encodeURIComponent(project.id)}/files/cover?v=${encodeURIComponent(project.updated_at || "")}`)}"><source src="${mediaUrl(`/api/projects/${encodeURIComponent(project.id)}/files/video?v=${encodeURIComponent(project.updated_at || "")}`)}" type="video/mp4">你的浏览器无法播放这条视频。</video>`
      : coverHtml(project, { portrait: true });
    const making = Boolean(busy && /generate|produce|rework/.test(String(busy.kind || busy)));
    const viewerStatus = project.artifacts?.video ? `${icon("check-circle")}成片已就绪` : making ? `${icon("clock")}正在制作…` : `${icon("clock")}等待制作`;
    const viewerStatusCls = project.artifacts?.video ? "" : " is-waiting";
    const title = projectTitle(project);
    const description = script?.description || "项目已创建。开始制作后，会先生成脚本，再继续后续步骤。";
    const tags = (script?.tags || []).map((tag) => `<span class="tag">${esc(tag)}</span>`).join("");
    const generation = ({manual_import:"手动编辑",imported_script:"导入脚本"})[project.generation?.provider] || project.generation?.provider || "尚未生成";
    const numScenes = script?.scenes?.length || 0;
    const qaPill = project.qa ? `<span class="pill pill-qa ${project.qa.passed ? "pill-qa--pass" : "pill-qa--fail"}">${icon(project.qa.passed ? "check-circle" : "alert-circle")}${project.qa.passed ? "技术检查通过" : "技术检查未通过"}</span>` : `<span class="pill pill-qa pill-qa--pending">${icon("clock")}${making ? "制作中" : "待制作"}</span>`;
    const brief = project.creative;
    const isOutline = script?.cover?.eyebrow === '离线提纲 · 待补正文';
    const concerns = (project.qa?.checks || []).filter(c=>!c.passed && ['duration_target','product_evidence','missing_demo'].includes(c.id));
    // Lead with the decision / hand-off, then evidence, then optional tools.
    // An optional voice tool must never bury "what happened to my review".
    const reworkHtml = !operation && !busy && rejected ? reworkPanel(project, info) : "";
    const reviewHtml = operation
      ? reviewPanel(project, true)
      : (!busy && produced && !info.locked
        ? (info.approved ? `<details class="story-details" id="approved-review"><summary>${icon('check-circle')}审核已通过 · 查看详情</summary>${reviewPanel(project)}</details>` : reviewPanel(project))
        : "");
    const voiceHtml = !operation && !busy ? productionVoicePanel(project) : "";
    const dangerTone = rejected || attention?.tone === "danger";
    const workflowHtml = workflowStagesHtml(STATE.detail?.workflow, flow);
    const legacyFlowHtml = `<div class="stage-block stage-block--flow"><div class="overline">四阶段流程 <span class="stage-current-label">${esc(flow)}</span></div><div class="stage-track stage-track--four" aria-label="四阶段流程">${flowTrack(project, publications)}</div></div>`;
    return `<div class="detail-page">
      <div class="detail-topline"><a class="back-link" href="#/projects">${icon("arrow-left")}全部项目</a><span class="detail-updated">${icon("clock")}${esc(fmtDate(project.updated_at))}<span class="meta-dot">·</span><span class="code-chip">${esc(project.id)}</span></span></div>
      <div class="detail-workspace">
        <div class="viewer-card">
          ${viewerMarkup(project, viewer)}
          <div class="viewer-bar"><span class="viewer-bar-label">${icon("play")}视频预览</span><span class="viewer-bar-status${viewerStatusCls}">${viewerStatus}</span></div>
        </div>
        <div class="detail-info">
          <div class="detail-chips"><span class="pill pill-flow pill-flow--${flowK}${dangerTone ? " pill-flow--danger" : ""}">${esc(flow)}</span>${qaPill}<span class="theme-chip theme-chip--${safeTheme(project)}">${esc((THEME_INFO[safeTheme(project)] || [safeTheme(project)])[0])}</span></div>
          <h1 class="detail-title">${esc(title)}</h1>
          ${brief ? `<div class="creative-summary"><strong>${esc(creativeGenres[brief.genre]?.[0] || '自动判断')}</strong>${brief.presenter === 'mascot' ? `<span>角色讲解</span>` : ''}${brief.duration_secs ? `<span>目标 ${brief.duration_secs} 秒</span>` : ''}${brief.audience ? `<span>面向 ${esc(brief.audience)}</span>` : ''}${script ? `<span>${script.scenes.filter(s=>s.visual_asset).length} / ${numScenes} 幕已配素材</span>` : ''}</div>` : ''}
          ${isOutline ? '<div class="inline-alert inline-alert--warning">这是备稿提纲，不是成片正文。请编辑分镜、修改封面眉题，或在设置中启用模型后重新生成脚本。</div>' : ''}
          ${concerns.map(c=>`<div class="inline-alert inline-alert--warning">${esc(c.detail)}</div>`).join('')}
          ${project.visual_matches?.length ? `<details class="story-details"><summary>自动配入 ${project.visual_matches.length} 个镜头 · 核对匹配理由</summary>${project.visual_matches.map(m=>`<p>${esc(m.scene_id)} · ${esc(STATE.assets.find(a=>a.id===m.asset_id)?.name || m.asset_id)} — ${esc(m.reason)}</p>`).join('')}<small>依据标签匹配，未识别图像内容。可在编辑分镜中替换。</small></details>` : ''}
          <button type="button" class="supply-chip" data-action="show-team">${icon('projects')}项目创作组 · 查看分工与交接 ${icon('arrow-right')}</button>
          ${project.direction ? `<span class="detail-direction">${icon("check-circle")}${esc(directionForProject(project))}</span>` : ""}
      <button class="btn btn-ghost btn-sm detail-trash" type="button" data-action="trash-project" data-id="${esc(project.id)}"${busy || info.locked ? " disabled" : ""}>${icon("trash")}移入回收站</button>
          <div class="target-accounts"><div class="target-accounts-head"><span class="overline">发布到</span><span class="target-accounts-count">${(project.target_account_ids || []).length} 个抖音号 ${helpButton("project-accounts")}</span></div>${accountChipsHtml(project)}</div>
          <div id="project-publish">
            ${nextArea}
            ${reworkHtml}
            ${reviewHtml}
            ${voiceHtml}
            ${!operation && !busy && info.approved ? publishPanel(project, publications) : ''}
            ${info.own.length ? `<details class="story-details" id="project-receipts"${info.locked ? ' open' : ''}><summary>${icon('document')}本项目的发布记录 · ${info.own.length} 条 ${icon('chevron-down')}</summary><div class="pub-list">${info.own.slice().sort((a,b) => String(b.updated_at).localeCompare(String(a.updated_at))).map(pub => publicationCard(pub, true)).join('')}</div></details>` : ''}
          </div>
          <div class="meta-strip">
            <div class="meta-item"><span class="meta-label">画面</span><span class="meta-value">${project.style?.width || "—"}×${project.style?.height || "—"} · ${project.style?.fps || "—"} fps</span></div>
            <div class="meta-item"><span class="meta-label">分镜</span><span class="meta-value">${numScenes} 幕${project.timeline?.duration_sec ? ` · ${project.timeline.duration_sec.toFixed(1)} 秒` : ""}</span></div>
            <div class="meta-item"><span class="meta-label">脚本来源</span><span class="meta-value">${esc(generation)}</span></div>
          </div>
          <div class="project-supply">
            <button class="supply-chip" type="button" data-action="filter-assets-for-project" data-id="${esc(project.id)}">${icon("assets")}<span>本项目可用素材</span><strong>${assetsAvailableForProject(project).length}</strong>${icon("arrow-right")}</button>
            <button class="supply-chip" type="button" data-action="knowledge-for-project" data-id="${esc(project.id)}">${icon("document")}<span>适用知识卡片</span><strong>${knowledgeAvailableForProject(project).length}</strong>${icon("arrow-right")}</button>
          </div>
          ${workflowHtml || legacyFlowHtml}
          ${quietActions}
          <details class="story-details"><summary>${icon("document")}作品文案与制作参数</summary><div class="story-body"><p>${esc(description)}</p>${tags ? `<div class="tag-row">${tags}</div>` : ""}<div class="story-meta"><span>主题：${esc(project.topic || "未填写")}</span>${project.direction ? `<span>方向：${esc(directionForProject(project))}</span>` : ""}<span>脚本来源：${esc(generation)}</span><span>项目 ID：${esc(project.id)}</span></div></div></details>
          ${sourcesDetailsHtml(script)}
        </div>
      </div>
      <div class="detail-lower">
        <div class="detail-main">${teamBoard()}${scriptPanel(project)}${qaPanel(project)}</div>
        <div class="detail-aside">${artifactPanel(project)}</div>
      </div>
    </div>`;
  }

  // ------------------------------------------------------------------
  // Assets
  // ------------------------------------------------------------------

  function assetUsage(assetId) {
    const names = [];
    for (const project of STATE.projects) {
      const visual = (project.script?.scenes || []).some((scene) => scene.visual_asset === assetId);
      const bgm = project.style?.bgm_asset_id === assetId;
      if (visual || bgm) names.push(projectTitle(project));
    }
    return names;
  }

  function projectById(id) {
    return STATE.projects.find((project) => project.id === id) || null;
  }

  function scopeLabel(scope, scopeIds = [], { short = false } = {}) {
    const ids = scopeIds || [];
    if (!scope || scope === "global") return short ? "全部" : "全部项目";
    if (scope === "projects") {
      const names = ids.map((id) => projectById(id)?.name || id);
      if (short) return names.length ? `项目 · ${names[0]}${names.length > 1 ? ` +${names.length - 1}` : ""}` : "指定项目";
      return `指定项目：${names.join("、") || "未指定"}`;
    }
    if (scope === "accounts") {
      const names = ids.map((id) => accountById(id)?.display_name || id);
      if (short) return names.length ? `账号 · ${names[0]}${names.length > 1 ? ` +${names.length - 1}` : ""}` : "指定账号";
      return `指定账号：${names.join("、") || "未指定"}`;
    }
    return String(scope);
  }

  function scopeBadgeHtml(scope, scopeIds = []) {
    const key = scope || "global";
    const ic = key === "global" ? "projects" : key === "projects" ? "folder" : "key";
    return `<span class="scope-badge scope-badge--${esc(key)}" title="${esc(scopeLabel(key, scopeIds))}">${icon(ic)}${esc(scopeLabel(key, scopeIds, { short: true }))}</span>`;
  }

  function assetAllowedForProject(asset, project) {
    if (!project) return false;
    const scope = asset.scope || "global";
    if (scope === "global") return true;
    const ids = asset.scope_ids || [];
    if (scope === "projects") return ids.includes(project.id);
    if (scope === "accounts") return !!project.target_account_ids?.length && project.target_account_ids.every(id => ids.includes(id));
    return false;
  }

  function assetsAvailableForProject(project) {
    return STATE.assets.filter((asset) => assetAllowedForProject(asset, project));
  }

  function entryAllowedForProject(entry, project) {
    if (!project) return false;
    if (entry.linked_asset_id && !STATE.assets.some(a=>a.id===entry.linked_asset_id && assetAllowedForProject(a,project))) return false;
    return assetAllowedForProject(entry,project);
  }

  function knowledgeAvailableForProject(project) {
    return (STATE.knowledge || []).filter((entry) => entryAllowedForProject(entry, project));
  }

  function assetCard(asset) {
    const [kindLabel, kindIcon] = KIND_INFO[asset.kind] || [asset.kind || "其他", "other"];
    const kind = KIND_INFO[asset.kind] ? asset.kind : "other";
    const usedBy = assetUsage(asset.id);
    const specs = [];
    if (asset.width && asset.height) specs.push(`<span class="spec-chip">${icon("image")}${asset.width}×${asset.height}</span>`);
    if (asset.duration_ms != null) specs.push(`<span class="spec-chip">${icon("clock")}${esc(fmtDuration(asset.duration_ms))}</span>`);
    specs.push(`<span class="spec-chip">${icon("document")}${esc(fmtBytes(asset.bytes))}</span>`);
    const source = asset.source_url
      ? (/^https?:\/\//i.test(asset.source_url) ? `<a class="source-link" href="${esc(asset.source_url)}" target="_blank" rel="noopener noreferrer">${esc(asset.source_url)}</a>` : esc(asset.source_url))
      : `<span class="muted-dash">未填写</span>`;
    return `<article class="asset-card" data-find="${esc([asset.name,asset.id,asset.license,...(asset.tags||[])].join(' '))}" data-asset-id="${esc(asset.id)}">
      <div class="asset-cover asset-cover--${kind}"><span class="asset-cover-icon">${icon(kindIcon)}</span>${kind === "image" ? `<img class="asset-thumb" src="${mediaUrl(`/api/assets/${encodeURIComponent(asset.id)}/thumbnail`)}" loading="lazy" alt="${esc(asset.name)}" onerror="this.remove()">` : ""}<span class="asset-cover-ext">${esc(fileExt(asset.path || asset.name))}</span><span class="asset-cover-kind">${esc(kindLabel)}</span></div>
      <div class="asset-body">
        <div class="asset-title-row"><h3 class="asset-name">${esc(asset.name)}</h3><button class="icon-btn asset-delete" type="button" data-action="remove-asset" data-id="${esc(asset.id)}" aria-label="移除素材 ${esc(asset.name)}" title="${usedBy.length ? "正被项目引用，不能移除" : "从素材库移除"}">${icon("trash")}</button></div>
        <div class="asset-scope-line">${scopeBadgeHtml(asset.scope, asset.scope_ids)}<button class="btn btn-ghost btn-sm asset-scope-edit" type="button" data-action="edit-asset-scope" data-id="${esc(asset.id)}">${icon("pen")}调整范围</button></div>
        <div class="asset-specs">${specs.join("")}</div>
        ${usedBy.length ? `<span class="asset-used-note">${icon("link")}正被 ${usedBy.length} 个项目引用</span>` : ""}
        ${asset.tags?.length ? `<div class="asset-tags">${asset.tags.map((tag) => `<span class="tag">${esc(tag)}</span>`).join("")}</div>` : ""}
        <details class="asset-more"><summary>许可、来源与标识</summary>
          <dl class="asset-meta">
            <div class="asset-meta-row"><dt>许可</dt><dd>${asset.license ? esc(asset.license) : `<span class="muted-dash">未填写</span>`}</dd></div>
            <div class="asset-meta-row"><dt>来源</dt><dd>${source}</dd></div>
            <div class="asset-meta-row"><dt>SHA-256</dt><dd><code>${esc(String(asset.sha256 || "").slice(0, 16))}…</code></dd></div>
            <div class="asset-meta-row"><dt>登记于</dt><dd>${esc(fmtDate(asset.created_at))}</dd></div>
          </dl>
        </details>
      </div>
    </article>`;
  }

  function scopeSelectOptions(selected) {
    return [["global", "全部项目"], ["projects", "仅指定项目"], ["accounts", "仅指定抖音账号"]].map(([value, label]) => `<option value="${value}"${selected === value ? " selected" : ""}>${label}</option>`).join("");
  }

  function scopeFieldHtml(prefix, scope = "global", scopeIds = []) {
    return `<div class="field scope-field">
      <div class="field-label-row"><label class="field-label" for="${prefix}-scope">适用范围 ${helpButton("asset-scope")}</label><span class="field-opt">决定哪些项目可以用它</span></div>
      <div class="select-wrap"><select class="select-input" id="${prefix}-scope">${scopeSelectOptions(scope || "global")}</select><span class="select-chevron">${icon("chevron-down")}</span></div>
      <div class="scope-targets" id="${prefix}-targets" data-prefix="${prefix}"></div>
    </div>`;
  }

  function renderScopeTargets(prefix, selectedIds = []) {
    const select = document.getElementById(`${prefix}-scope`);
    const container = document.getElementById(`${prefix}-targets`);
    if (!select || !container) return;
    const scope = select.value;
    if (scope === "global") {
      container.hidden = true;
      container.innerHTML = "";
      return;
    }
    container.hidden = false;
    const selected = new Set(selectedIds || []);
    if (scope === "projects") {
      container.innerHTML = STATE.projects.length
        ? `<p class="scope-targets-hint">勾选可以使用它的项目（可多选）</p><div class="scope-options">${STATE.projects.map((project) => `<label class="scope-option"><input type="checkbox" name="${prefix}-target" value="${esc(project.id)}"${selected.has(project.id) ? " checked" : ""}><span><strong>${esc(projectTitle(project))}</strong><small>${esc(project.id)}</small></span></label>`).join("")}</div>`
        : `<p class="field-hint">还没有项目可选。先创建项目。</p>`;
    } else {
      const accounts = STATE.summary?.accounts || [];
      container.innerHTML = accounts.length
        ? `<p class="scope-targets-hint">同一成片发往多个账号时，必须全部勾选。</p><div class="scope-options">${accounts.map((account) => `<label class="scope-option"><input type="checkbox" name="${prefix}-target" value="${esc(account.id)}"${selected.has(account.id) ? " checked" : ""}><span><strong>${esc(account.display_name)}</strong><small>${esc(account.id)}</small></span></label>`).join("")}</div>`
        : `<p class="field-hint">还没有抖音账号可选。先去「抖音账号」添加。</p>`;
    }
  }

  function readScopeSelection(prefix) {
    const scope = document.getElementById(`${prefix}-scope`)?.value || "global";
    const scope_ids = $$(`input[name="${prefix}-target"]:checked`).map((el) => el.value);
    return { scope, scope_ids };
  }

  function assetForm() {
    return `<section class="panel" style="margin-bottom:18px"><div class="panel-head"><div><span class="panel-kicker">INGEST LOCAL FILE</span><h2 class="panel-title panel-title-sm">登记本机素材</h2><p class="panel-sub">原文件不会被修改；同一内容只保存一次。</p></div><button class="btn btn-secondary btn-sm" type="button" data-action="toggle-asset-form">收起</button></div><div class="panel-body">
      <form id="asset-form" class="form-stack" novalidate>
        <div class="form-alert" id="asset-alert" hidden></div>
        <div class="field-grid">
          <div class="field" style="grid-column:1/-1"><label class="field-label" for="asset-path">本机文件路径 <span class="field-req">必填</span></label><input class="text-input" id="asset-path" name="path" type="text" autocomplete="off" placeholder="例如 E:\\素材\\b-roll.png" required><p class="field-hint">支持图片、视频、音频、文档；文档/文本的内容会进入知识检索索引。</p></div>
          <div class="field"><label class="field-label" for="asset-name">名称 <span class="field-opt">可选</span></label><input class="text-input" id="asset-name" name="name" type="text" autocomplete="off" placeholder="默认使用文件名"></div>
          <div class="field"><label class="field-label" for="asset-kind">类型 <span class="field-opt">可选</span></label><div class="select-wrap"><select class="select-input" id="asset-kind" name="kind"><option value="">按扩展名自动识别</option><option value="image">图片</option><option value="video">视频</option><option value="audio">音频</option><option value="music">音乐</option><option value="document">文档</option><option value="other">其他</option></select><span class="select-chevron">${icon("chevron-down")}</span></div></div>
          <div class="field" style="grid-column:1/-1"><label class="field-label" for="asset-tags">画面标签 <span class="field-opt">用逗号分隔</span></label><input class="text-input" id="asset-tags" name="tags" type="text" autocomplete="off" placeholder="例如：公交站，蓝雨伞，雨天街道"><label><input type="checkbox" name="allow_matching"> 我有展示权，允许在适用范围内托管使用和自动配入画面</label><small>仅对图片和视频有效。请填写下方许可。勾选会添加两个授权标签；重复登记会合并到已有素材，不会撤销之前的授权。</small></div>
          ${scopeFieldHtml("asset", "global", [])}
          <details class="form-advanced" style="grid-column:1/-1"><summary>许可与来源 <span>可选</span></summary><div class="field-grid"><div class="field"><label class="field-label" for="asset-license">许可</label><input class="text-input" id="asset-license" name="license" type="text" autocomplete="off" placeholder="例如 自制 / 已购买商用授权"></div><div class="field"><label class="field-label" for="asset-source">来源链接</label><input class="text-input" id="asset-source" name="source_url" type="url" autocomplete="off" placeholder="https://…"></div></div></details>
        </div>
        <div class="action-bar"><button class="btn btn-primary" type="submit" id="asset-submit">${icon("plus")}登记到素材库</button><button class="btn btn-ghost" type="button" data-action="toggle-asset-form">取消</button></div>
      </form>
    </div></section>`;
  }

  function openAssetScopeModal(assetId) {
    const asset = STATE.assets.find((item) => item.id === assetId);
    if (!asset) return;
    openModal({
      eyebrow: "ASSET SCOPE / 适用范围",
      title: `调整「${asset.name}」的使用范围`,
      desc: "范围决定哪些项目可以使用这个素材；变更会立即影响可用素材列表与制作校验。",
      size: "md",
      body: `<div class="modal-form-shell"><form id="asset-scope-form" class="form-stack" novalidate><div class="form-alert" id="asset-scope-alert" hidden></div>${scopeFieldHtml("asset-scope-modal", asset.scope || "global", asset.scope_ids || [])}<div class="modal-tip">${icon("shield")}<span>缩小范围时，如果已有项目正在引用这个素材，会被拒绝；请先在项目里移除引用。${helpButton("asset-scope")}</span></div></form></div>`,
      footer: `<button class="btn btn-secondary" type="button" data-action="close-modal">取消</button><button class="btn btn-primary" type="button" id="asset-scope-submit">${icon("check")}保存范围</button>`,
    });
    renderScopeTargets("asset-scope-modal", asset.scope_ids || []);
    const submit = $("#asset-scope-submit");
    submit?.addEventListener("click", async () => {
      showFormAlert("asset-scope-alert", "");
      const scope = readScopeSelection("asset-scope-modal");
      if (scope.scope !== "global" && !scope.scope_ids.length) {
        showFormAlert("asset-scope-alert", scope.scope === "projects" ? "请至少选择一个项目。" : "请至少选择一个抖音账号。");
        return;
      }
      submit.disabled = true;
      const old = submit.innerHTML;
      submit.innerHTML = `<span class="spinner"></span>正在保存…`;
      try {
        await api(`/api/assets/${encodeURIComponent(assetId)}/scope`, { method: "PUT", body: scope });
        closeModal();
        await loadCore();
        render();
        toast(`「${asset.name}」的适用范围已更新为：${scopeLabel(scope.scope, scope.scope_ids)}`, "success", "适用范围已更新");
      } catch (error) {
        submit.disabled = false;
        submit.innerHTML = old;
        showFormAlert("asset-scope-alert", error.message || String(error));
      }
    });
  }

  function accountStatusView(account) {
    const status = account.credential_status || "unverified";
    if (["valid", "ready", "active"].includes(status)) return ["已授权", "status-ready"];
    if (status === "configured") return ["已保存", "status-unknown"];
    if (status === "expired") return ["登录已过期", "status-error"];
    if (status === "auth_required") return ["需重新授权", "status-warning"];
    if (status === "signed_out") return ["未登录", "status-unknown"];
    return ["已保存", "status-unknown"];
  }

  function renderAccounts() {
    const accounts = STATE.summary?.accounts || [];
    const bridgeIds = STATE.summary?.bridge_accounts || [];
    const currentOfficial = accounts.find(a => a.metadata?.source === "official_cli" && a.metadata?.current_official_login === true && a.credential_status === "active");
    const sync = `<button class="btn btn-secondary btn-sm" type="button" data-action="sync-douyin-account">${icon("refresh")}同步当前账号</button>`;
    const login = `<button class="btn btn-primary" type="button" data-action="${currentOfficial ? 'switch-douyin' : 'login-douyin'}">${icon('douyin')}${currentOfficial ? '切换账号' : '扫码登录抖音'}</button>`;
    const manual = `<details class="account-manual"><summary>其他添加方式</summary><p>暂时不方便扫码？可以先记下账号名称，创建项目时就能选它。${helpButton('account-channels')}</p><button class="btn btn-secondary btn-sm" type="button" data-action="add-account">${icon('plus')}手动添加账号</button></details>`;
    const header = `<div class="page-head"><div class="page-head-copy"><h1 class="page-title">抖音账号</h1><p class="page-desc">一次登录一个抖音号，切换后保留原来的项目和发布记录。${helpButton('account-channels')}</p></div>${accounts.length ? `<div class="page-actions">${sync}${login}</div>` : ''}</div>`;
    if (!accounts.length) {
      return `<div>${header}<section class="panel douyin-login-empty"><div class="douyin-login-copy"><h2>添加第一个抖音号</h2><p>用抖音 App 扫码后，小芽会读取昵称和近期作品。已经在这台电脑上登录过？直接同步就好。</p><div class="douyin-login-cta">${login}${sync}</div></div><div class="douyin-login-art" aria-hidden="true">${icon('douyin')}<span>在手机上确认登录</span></div></section>${manual}</div>`;
    }
    const ordered = currentOfficial ? [currentOfficial, ...accounts.filter(a => a !== currentOfficial)] : accounts;
    const cards = ordered.map((account) => {
      const [statusLabel, statusClass] = accountStatusView(account);
      const isBridge = bridgeIds.includes(account.id);
      const isOfficial = account.metadata?.source === "official_cli";
      const projects = STATE.projects.filter((project) => (project.target_account_ids || []).includes(account.id));
      const publications = STATE.publications.filter((publication) => publication.account_id === account.id);
      const published = publications.filter((publication) => publication.status === "submitted").length;
      const current = isOfficial && account.metadata?.current_official_login === true && account.credential_status === "active";
      const meta = account.metadata || {};
      const locked = projects.length || publications.length || isBridge;
      return `<article class="account-card${current ? ' is-current' : ''}">
        <div class="account-card-top">${profileAvatar(meta, account.display_name)}<div class="account-card-main"><h3 class="account-name">${esc(account.display_name)}</h3><span class="account-id">${profileNumber(meta) || (isOfficial ? '抖音暂未提供号码' : '手动添加')}</span></div><span class="status-badge ${statusClass}">${current ? '当前登录 · ' : ''}${esc(statusLabel)}</span></div>
        ${meta.signature ? `<p class="account-bio">${esc(meta.signature)}</p>` : ''}
        ${meta.category || meta.tags?.length ? `<div class="ff-profile-labels"><b>${esc(meta.category || '')}</b>${(meta.tags || []).map(t => `<span># ${esc(t)}</span>`).join('')}</div>` : ''}
        ${editorialSummary(account)}
        <div class="account-counts"><span>${projects.length} 个项目</span><span>已提交 ${published} 条视频</span>${isBridge ? `<span>${icon('link')}已设置发布工具</span>` : ''}</div>
        <div class="account-actions"><button class="btn btn-secondary btn-sm" type="button" data-action="edit-profile" data-id="${esc(account.id)}">${icon('pen')}编辑资料与定位</button>${current ? `<a class="btn btn-ghost btn-sm" href="#/douyin-data">我的数据 ${icon('arrow-right')}</a>` : ''}</div>
        <details class="account-details"><summary>账号详情</summary><p>本地编号 ${esc(account.id)} · ${publications.length} 条发布记录</p>${locked ? `<p>${projects.length || publications.length ? '已有项目或发布记录，需保留这个账号。' : '请先在发布工具中解除关联，再移除账号。'}</p>` : `<button class="btn btn-ghost btn-sm" type="button" data-action="remove-account" data-id="${esc(account.id)}">${icon('trash')}从小芽移除</button>`}</details>
      </article>`;
    }).join("");
    return `<div>${header}<div class="account-grid">${cards}</div>${manual}</div>`;
  }

  function tikhubOperationLabel(operation) {
    return (TIKHUB_OPS.find((item) => item[0] === operation) || [operation, operation])[1];
  }

  function tikhubOperationEndpoint(operation) {
    const endpoint = (TIKHUB_OPS.find((item) => item[0] === operation) || ["", "", ""])[2];
    return endpoint ? `/api/v1/douyin/app/v3/${endpoint}` : "";
  }

  function fmtAge(seconds) {
    if (seconds == null) return "未知";
    if (seconds < 60) return `${seconds} 秒`;
    if (seconds < 3600) return `${Math.floor(seconds / 60)} 分钟`;
    if (seconds < 86400) return `${Math.floor(seconds / 3600)} 小时`;
    return `${Math.floor(seconds / 86400)} 天`;
  }

  function tikhubTextField(id, label, value, placeholder, opts = {}) {
    return `<div class="field${opts.wide ? " tikhub-field-wide" : ""}"><label class="field-label" for="${id}">${esc(label)}${opts.req ? '<span class="field-req">必填</span>' : ""}</label><input class="text-input" id="${id}" type="${opts.type || "text"}" ${opts.min != null ? `min="${opts.min}"` : ""} ${opts.max != null ? `max="${opts.max}"` : ""} value="${esc(value ?? "")}" placeholder="${esc(placeholder || "")}" autocomplete="off"${opts.inputmode ? ` inputmode="${opts.inputmode}"` : ""}>${opts.hint ? `<p class="field-hint">${esc(opts.hint)}</p>` : ""}</div>`;
  }

  function tikhubSelect(id, label, value, options, hint = "") {
    return `<div class="field"><label class="field-label" for="${id}">${esc(label)}</label><div class="select-wrap"><select class="select-input" id="${id}">${options.map(([key, text]) => `<option value="${esc(key)}"${String(value) === String(key) ? " selected" : ""}>${esc(text)}</option>`).join("")}</select><span class="select-chevron">${icon("chevron-down")}</span></div>${hint ? `<p class="field-hint">${esc(hint)}</p>` : ""}</div>`;
  }

  function tikhubFormHtml() {
    const op = STATE.tikhubOperation;
    const f = STATE.tikhubForms[op] || {};
    const aweme = () => tikhubTextField("tikhub-aweme-id", "作品 ID", f.aweme_id, "例如 7720460393776287027", { req: true, wide: true, inputmode: "numeric", hint: "纯数字，来自作品链接 /video/<ID> 或发布记录。" });
    const secUser = () => tikhubTextField("tikhub-sec-user-id", "用户 sec_user_id", f.sec_user_id, "例如 MS4wLjABAAAA…", { req: true, wide: true, hint: "不是昵称或抖音号。" });
    if (op === "video") return aweme();
    if (op === "hot_search") return `<p class="field-hint">查看热榜线索。缓存命中时不会再次请求，勾选刷新可获取最新数据。</p>`;
    if (op === "user_profile") return secUser();
    if (op === "user_videos") {
      return `${secUser()}<div class="tikhub-form-grid tikhub-inner-grid">${tikhubTextField("tikhub-max-cursor", "翻页游标 max_cursor", f.max_cursor, "0", { type: "number", min: 0, hint: "第一页填 0。" })}${tikhubTextField("tikhub-count", "每页数量 count", f.count, "20", { type: "number", min: 1, max: 20, hint: "1–20，建议 20。" })}${tikhubSelect("tikhub-sort-type", "排序 sort_type", f.sort_type, [["0", "最新排序（默认）"], ["1", "最热排序"]])}${tikhubSelect("tikhub-channel", "渠道 channel", f.channel, [["normal", "正常版（默认）"], ["lite", "极速版"]])}</div>`;
    }
    return `${aweme()}<div class="tikhub-form-grid tikhub-inner-grid">${tikhubTextField("tikhub-cursor", "翻页游标 cursor", f.cursor, "0", { type: "number", min: 0, hint: "第一页填 0。" })}${tikhubTextField("tikhub-count", "每页数量 count", f.count, "20", { type: "number", min: 1, max: 20, hint: "1–20，建议 20。" })}</div>`;
  }

  function tikhubResultHtml(result) {
    const cached = Boolean(result.cached);
    const badge = cached
      ? `<span class="tikhub-hit-badge tikhub-hit-badge--cache">${icon("check-circle")}本地缓存命中</span>`
      : `<span class="tikhub-hit-badge tikhub-hit-badge--fetched">${icon("refresh")}已调用 TikHub 并缓存</span>`;
    const expires = result.expires_at ? `有效期至 ${esc(result.expires_at)}` : "不会自动过期";
    return `<section class="panel tikhub-result-panel" aria-live="polite">
      <div class="tikhub-result-head"><div><span class="panel-kicker">RESULT / ${esc(result.operation)}</span><h2 class="tikhub-result-title">${esc(result.display_name || tikhubOperationLabel(result.operation))}</h2></div>${badge}</div>
      <div class="tikhub-meta-grid">
        <div class="tikhub-meta-item"><span class="overline">接口</span><code>${esc(result.endpoint)}</code></div>
        <div class="tikhub-meta-item"><span class="overline">获取时间</span><span>${esc(fmtDate(result.fetched_at))} · ${esc(fmtAge(result.age_secs))}前</span></div>
        <div class="tikhub-meta-item"><span class="overline">缓存策略</span><span>${expires}</span></div>
        <div class="tikhub-meta-item"><span class="overline">查询参数</span><code class="tikhub-params">${esc(JSON.stringify(result.params || {}))}</code></div>
      </div>
      <details class="tikhub-raw"><summary>${icon("hash")}查看原始数据 <span class="tikhub-raw-hint">TikHub 返回的完整 JSON</span></summary><pre class="tikhub-json">${esc(JSON.stringify(result.response, null, 2))}</pre></details>
      <div class="tikhub-result-foot"><span>${cached ? "本次未调用 TikHub，不会产生新的调用费用。" : "结果已写入本地；相同查询下次直接复用。"}</span><span>缓存键 <code>${esc(String(result.cache_key || "").slice(0, 20))}…</code></span></div>
    </section>`;
  }

  function renderTikhub() {
    const t = STATE.summary?.tikhub || {
      enabled: false, configured: false, api_key_env: "TIKHUB_API_KEY", base_url: "https://api.tikhub.io",
      cache_ttl_secs: 0, cache_entries: 0, recent_cache: [], docs_url: "https://docs.tikhub.io/186826219e0",
    };
    const tikhubEnabled = t.enabled === true;
    const tikhubReady = tikhubEnabled && t.configured;
    const tikhubBadge = !tikhubEnabled
      ? `<span class="status-badge status-warning">${icon("alert-circle")}TikHub 数据源已关闭</span><span class="tikhub-config-detail">到「设置 → 渠道与数据源」开启后才会联网；默认使用免费内置选题</span>`
      : t.configured
        ? `<span class="status-badge status-ready">${icon("check-circle")}Token 已配置 · 数据源已开启</span><span class="tikhub-config-detail">来自 <code>${esc(t.api_key_env)}</code> · 不显示、不保存</span>`
        : `<span class="status-badge status-warning">${icon("key")}Token 未配置</span><span class="tikhub-config-detail">设置 <code>${esc(t.api_key_env)}</code> 后重启，或改用免费 RSS / 离线选题源</span>`;
    const tabs = TIKHUB_OPS.map(([key, label]) => `<button type="button" class="filter-pill${STATE.tikhubOperation === key ? " is-active" : ""}" data-action="set-tikhub-op" data-op="${key}" role="tab" aria-selected="${STATE.tikhubOperation === key}">${esc(label)}</button>`).join("");
    const form = STATE.tikhubForms[STATE.tikhubOperation] || {};
    const refresh = `<label class="tikhub-refresh"><input type="checkbox" id="tikhub-refresh"${form.refresh ? " checked" : ""}><span><strong>强制刷新（再次调用 TikHub）</strong><small>会增加一次请求，可能计费。平时不用勾选。</small></span></label>`;
    const alertHtml = STATE.tikhubError ? `<div class="form-alert tikhub-error" role="alert">${icon("alert-circle")}<span>${esc(STATE.tikhubError)}</span></div>` : "";
    const ttlLabel = Number(t.cache_ttl_secs) > 0 ? `${t.cache_ttl_secs} 秒后过期` : "永不过期";
    const resultHtml = STATE.tikhubResult ? tikhubResultHtml(STATE.tikhubResult) : "";
    const recent = (t.recent_cache || []).slice(0, 6);
    const cacheHtml = recent.length
      ? `<div class="tikhub-cache-list">${recent.map((entry) => `<div class="tikhub-cache-item"><div class="tikhub-cache-main"><span class="tikhub-cache-op">${esc(tikhubOperationLabel(entry.operation))}</span><code>${esc(JSON.stringify(entry.params || {}))}</code></div><div class="tikhub-cache-meta"><span>${esc(fmtDate(entry.fetched_at))} 获取</span><span>${fmtBytes(entry.bytes)}</span></div></div>`).join("")}</div>${t.cache_entries > recent.length ? `<p class="field-hint">显示最新 ${recent.length} / ${t.cache_entries} 条；CLI 可查看全部。</p>` : ""}`
      : `<div class="tikhub-cache-empty">${icon("hash")}<div><strong>还没有缓存</strong><p>查询成功后会保存在这里，下次相同查询直接复用。</p></div></div>`;
    return `<div class="tikhub-page">
      <div class="page-head"><div class="page-head-copy"><div class="page-kicker">DOUYIN DATA / TIKHUB EXTERNAL BENCHMARK</div><h2 class="page-title" style="font-size:22px">TikHub 外部查询</h2><p class="page-desc">只用于别的公开账号、公开评论与热榜；自己的数据请回到「我的数据」。</p></div></div>
      <div class="tikhub-status-line">
        <div class="tikhub-status-group">${tikhubBadge}${helpButton("tikhub-token")}</div>
        <div class="tikhub-status-group tikhub-status-group--right"><span class="tikhub-config-detail">${icon("hash")}缓存 <strong>${t.cache_entries || 0}</strong> 条</span><span class="tikhub-config-detail">${esc(ttlLabel)}</span>${helpButton("tikhub-cache")}</div>
      </div>
      <section class="panel tikhub-query-panel">
        <div class="panel-head"><div><span class="panel-kicker">EXTERNAL QUERY / DOUYIN APP V3</span><h2 class="panel-title panel-title-sm">查询外部公开数据 ${helpButton("tikhub-inputs")}</h2></div><span class="tikhub-billing-note">${icon("shield")}优先本地缓存 ${helpButton("tikhub-billing")}</span></div>
        <div class="panel-body">
          ${alertHtml}
          <div class="tikhub-tabs" role="tablist" aria-label="TikHub 查询类型">${tabs}</div>
          <div class="tikhub-form-grid">${tikhubFormHtml()}</div>
          ${refresh}
          <div class="tikhub-query-actions"><span class="tikhub-endpoint-chip">${icon("link")} <code>GET ${esc(tikhubOperationEndpoint(STATE.tikhubOperation))}</code></span><button class="btn btn-primary" type="button" id="tikhub-query" data-action="tikhub-query"${STATE.tikhubBusy || !tikhubReady ? " disabled" : ""}>${STATE.tikhubBusy ? `<span class="spinner"></span>正在读取…` : `${icon("hash")}查询（优先本地缓存）`}</button></div>
        </div>
      </section>
      ${resultHtml}
      <section class="panel tikhub-cache-panel">
        <div class="panel-head"><div><span class="panel-kicker">LOCAL CACHE / SQLITE</span><h2 class="panel-title panel-title-sm">本地缓存 ${helpButton("tikhub-cache")}</h2></div><div class="tikhub-cache-head-actions"><span class="tikhub-cache-count">${t.cache_entries || 0} 条</span><button class="btn btn-ghost btn-sm" type="button" data-action="clear-tikhub-cache"${Number(t.cache_entries) > 0 ? "" : " disabled"}>${icon("trash")}清空</button></div></div>
        <div class="panel-body">${cacheHtml}</div>
      </section>
    </div>`;
  }

  function switchTikhubOp(operation) {
    if (STATE.tikhubBusy || !TIKHUB_OPS.some(([key]) => key === operation)) return;
    STATE.tikhubOperation = operation;
    STATE.tikhubResult = null;
    STATE.tikhubError = null;
    render();
  }

  function openTikhubVideo(awemeId) {
    const id = String(awemeId || "").trim();
    if (!id) return;
    if (location.hash === "#/douyin-data") render();
    else location.hash = "#/douyin-data";
    ownDataUI.tab = "works";
    ownDataUI.kind = "works";
    if (!ownDataUI.data?.works) void loadOwnData();
    requestAnimationFrame(() => $(".own-works-panel")?.scrollIntoView({ block: "nearest" }));
    toast("自己的作品优先从官方 CLI 读取，不需要 TikHub。", "info", "已转到我的数据");
  }

  function readTikhubForm() {
    const op = STATE.tikhubOperation;
    const read = (id) => String($(id)?.value || "").trim();
    const form = { refresh: Boolean($("#tikhub-refresh")?.checked) };
    if (op === "video") form.aweme_id = read("#tikhub-aweme-id");
    if (op === "user_profile") form.sec_user_id = read("#tikhub-sec-user-id");
    if (op === "user_videos") {
      form.sec_user_id = read("#tikhub-sec-user-id");
      form.max_cursor = read("#tikhub-max-cursor");
      form.count = read("#tikhub-count");
      form.sort_type = read("#tikhub-sort-type");
      form.channel = read("#tikhub-channel");
    }
    if (op === "video_comments") {
      form.aweme_id = read("#tikhub-aweme-id");
      form.cursor = read("#tikhub-cursor");
      form.count = read("#tikhub-count");
    }
    STATE.tikhubForms[op] = form;
    return form;
  }

  async function runTikhubQuery() {
    if (STATE.tikhubBusy) return;
    const op = STATE.tikhubOperation;
    const form = readTikhubForm();
    const nonNegativeInt = (value, fallback) => {
      const text = String(value ?? "").trim();
      if (!text) return fallback;
      if (!/^\d+$/.test(text)) return null;
      return Number(text);
    };
    const payload = { operation: op, refresh: Boolean(form.refresh) };
    const fail = (message, focus) => {
      STATE.tikhubError = message;
      render();
      toast(message, "warning");
      if (focus) document.getElementById(focus)?.focus();
    };
    if (op === "video" || op === "video_comments") {
      if (!/^\d+$/.test(form.aweme_id || "")) { fail("作品 ID（aweme_id）必须是纯数字。", "tikhub-aweme-id"); return; }
      payload.aweme_id = form.aweme_id;
    }
    if (op === "user_profile" || op === "user_videos") {
      if (!form.sec_user_id || /\s/.test(form.sec_user_id)) { fail("请输入用户 sec_user_id（不是昵称或抖音号，也不能包含空白）。", "tikhub-sec-user-id"); return; }
      payload.sec_user_id = form.sec_user_id;
    }
    if (op === "user_videos") {
      const maxCursor = nonNegativeInt(form.max_cursor, 0);
      const count = nonNegativeInt(form.count, 20);
      const sortType = nonNegativeInt(form.sort_type, 0);
      if (maxCursor === null) { fail("max_cursor 必须是非负整数。", "tikhub-max-cursor"); return; }
      if (count === null || count < 1 || count > 20) { fail("count 必须是 1–20 的整数（建议保持 20）。", "tikhub-count"); return; }
      if (![0, 1].includes(sortType)) { fail("sort_type 只能是 0 或 1。", "tikhub-sort-type"); return; }
      payload.max_cursor = maxCursor;
      payload.count = count;
      payload.sort_type = sortType;
      payload.channel = form.channel || "normal";
    }
    if (op === "video_comments") {
      const cursor = nonNegativeInt(form.cursor, 0);
      const count = nonNegativeInt(form.count, 20);
      if (cursor === null) { fail("cursor 必须是非负整数。", "tikhub-cursor"); return; }
      if (count === null || count < 1 || count > 20) { fail("count 必须是 1–20 的整数（建议保持 20）。", "tikhub-count"); return; }
      payload.cursor = cursor;
      payload.count = count;
    }
    STATE.tikhubBusy = true;
    STATE.tikhubError = null;
    STATE.tikhubResult = null;
    render();
    try {
      const result = await api("/api/tikhub/query", { method: "POST", body: payload });
      STATE.tikhubBusy = false;
      STATE.tikhubResult = result;
      await loadCore();
      render();
      toast(
        result.cached ? "这次直接命中本地缓存，没有再次调用 TikHub。" : "已从 TikHub 获取并保存到本地缓存；相同查询下次不再请求。",
        result.cached ? "success" : "info",
        result.cached ? "本地缓存命中" : "TikHub 数据已缓存"
      );
    } catch (error) {
      STATE.tikhubBusy = false;
      STATE.tikhubError = error.message || String(error);
      render();
      toast(error.message || String(error), "error", "TikHub 查询失败");
    }
  }

  function clearTikhubCache() {
    const total = STATE.summary?.tikhub?.cache_entries || 0;
    if (!total) return;
    confirmDialog({
      eyebrow: "CLEAR TIKHUB CACHE",
      title: "清空本地 TikHub 缓存？",
      lead: "只删除本机的 TikHub 响应缓存，不会删除项目、账号、审核或发布记录，也不会请求 TikHub。",
      rows: [["本地缓存条数", `${total} 条`]],
      note: "清空后，相同查询会重新调用 TikHub 并可能再次计费。如果只是查看数据，请不要清空缓存。",
      confirmLabel: "清空缓存",
      danger: true,
      onConfirm: async () => {
        const data = await api("/api/tikhub/cache", { method: "DELETE" });
        STATE.tikhubResult = null;
        STATE.tikhubError = null;
        await loadCore();
        render();
        toast(`已清空 ${data.removed} 条本地 TikHub 缓存；后续相同查询会重新请求 TikHub。`, "success", "缓存已清空");
      },
    });
  }

  // ------------------------------------------------------------------
  // Knowledge base (Wiki cards + scope-aware local hybrid search)
  // ------------------------------------------------------------------

  function knowledgeKindLabel(entry) {
    return entry.source_type === "asset" ? "素材索引" : "知识卡片";
  }

  function knowledgeHitCard(hit, index) {
    const isAsset = hit.source_type === "asset";
    const assetId = isAsset ? String(hit.id || "").replace(/^asset:/, "") : hit.asset_id;
    const canEdit = !isAsset && STATE.knowledge.some((entry) => entry.id === hit.id);
    const source = hit.source_url ? (/^https?:\/\//i.test(hit.source_url) ? `<a class="source-link" href="${esc(hit.source_url)}" target="_blank" rel="noopener noreferrer">${icon("external")}${esc(hit.source_url)}</a>` : esc(hit.source_url)) : "";
    return `<article class="kb-hit">
      <div class="kb-hit-rank">${index + 1}</div>
      <div class="kb-hit-main">
        <div class="kb-hit-head"><h3 class="kb-hit-title">${esc(hit.title)}</h3><span class="kb-hit-kind ${isAsset ? "is-asset" : ""}">${knowledgeKindLabel(hit)}</span><span class="kb-score" title="本地混合检索相对分数">${Number(hit.score || 0).toFixed(2)}</span></div>
        <div class="kb-hit-scope">${scopeBadgeHtml(hit.scope, hit.scope_ids)}${hit.related_to ? `<span class="kb-related">${icon("link")}关联自「${esc(hit.related_to)}」</span>` : ""}${hit.asset_kind ? `<span class="kb-asset-kind">${esc((KIND_INFO[hit.asset_kind] || [hit.asset_kind])[0])}</span>` : ""}${hit.license ? `<span class="kb-asset-kind">许可：${esc(hit.license)}</span>` : ""}</div>
        <p class="kb-snippet">${esc(hit.snippet)}</p>
        ${hit.tags?.length ? `<div class="tag-row kb-tags">${hit.tags.map((tag) => `<span class="tag">${esc(tag)}</span>`).join("")}</div>` : ""}
        <div class="kb-hit-foot">${source}${hit.asset_id && !isAsset ? `<button class="btn btn-ghost btn-sm" type="button" data-action="open-knowledge-asset" data-id="${esc(hit.asset_id)}">${icon("assets")}关联素材</button>` : ""}${canEdit ? `<button class="btn btn-ghost btn-sm" type="button" data-action="edit-knowledge" data-id="${esc(hit.id)}">${icon("pen")}编辑卡片</button>` : ""}</div>
      </div>
    </article>`;
  }

  function libraryTabs(active) {
    return `<nav class="library-tabs" aria-label="资料库"><a href="#/assets" aria-current="${active === "assets" ? "page" : "false"}">${icon("assets")}素材 · ${STATE.assets.length}</a><a href="#/knowledge" aria-current="${active === "knowledge" ? "page" : "false"}">${icon("document")}知识卡片 · ${STATE.knowledge.length}</a></nav>`;
  }

  function renderKnowledge() {
    const entries = STATE.knowledgeProject ? knowledgeAvailableForProject(projectById(STATE.knowledgeProject)) : STATE.knowledge || [];
    const projectOptions = STATE.projects.map((project) => `<option value="${esc(project.id)}"${STATE.knowledgeProject === project.id ? " selected" : ""}>${esc(projectTitle(project))}</option>`).join("");
    const result = STATE.knowledgeResult;
    const hitHtml = result
      ? `<section class="panel kb-result-panel" aria-live="polite">
          <div class="kb-result-head"><div><span class="panel-kicker">RETRIEVAL RESULT / 本地混合检索</span><h2 class="panel-title">命中 ${result.hits.length} 条 <span class="kb-took">${result.took_ms} ms · ${result.total_candidates} 条候选</span></h2></div><button class="btn btn-secondary btn-sm" type="button" data-action="copy-knowledge-context"${result.hits.length ? "" : " disabled"}>${icon("document")}复制上下文</button></div>
          ${result.hits.length ? `<div class="kb-hits">${result.hits.map(knowledgeHitCard).join("")}</div>
            <details class="kb-context"><summary>${icon("terminal")}可引用的上下文文本 <span>编号与来源元数据，可直接粘贴给模型</span></summary><pre class="kb-context-text">${esc(result.context)}</pre></details>` : `<div class="compact-empty">${icon("info")}<div><strong>没有找到相关资料</strong><p>换一个关键词，或先补充知识卡片 / 给文档素材设定合适范围。</p></div></div>`}
          <p class="kb-strategy">${icon("shield")}${result.project_id ? `仅检索「${esc(projectLabel(result.project_id))}」可用资料` : "未选项目，仅检索全局资料"} · 本地检索</p>
        </section>`
      : "";
    const cards = entries.length
      ? `<div class="kb-grid">${entries.map((entry) => `<article class="kb-card">
          <div class="kb-card-top"><span class="kb-kind">${icon("document")}知识卡片</span>${scopeBadgeHtml(entry.scope, entry.scope_ids)}</div>
          <h3 class="kb-card-title">${esc(entry.title)}</h3>
          <p class="kb-card-body">${esc(entry.body.length > 140 ? entry.body.slice(0, 140) + "…" : entry.body)}</p>
          ${entry.tags?.length ? `<div class="tag-row">${entry.tags.map((tag) => `<span class="tag">${esc(tag)}</span>`).join("")}</div>` : ""}
          <div class="kb-card-foot"><span class="kb-updated">${icon("clock")}${esc(fmtDate(entry.updated_at))}${entry.source_url ? ` · ${icon("link")}有来源` : ""}</span><div class="kb-card-actions"><button class="btn btn-ghost btn-sm" type="button" data-action="edit-knowledge" data-id="${esc(entry.id)}">${icon("pen")}编辑</button><button class="btn btn-ghost btn-sm" type="button" data-action="delete-knowledge" data-id="${esc(entry.id)}">${icon("trash")}删除</button></div></div>
        </article>`).join("")}</div>`
      : `<section class="panel">${emptyStateHtml({ iconName: "document", kicker: "KNOWLEDGE BASE", title: "把可靠的知识收进知识库", text: "沉淀品牌口径、事实资料、产品要点与素材说明；做某个项目时，只检索该项目适用的部分。", actionsHtml: `<button class="btn btn-primary" type="button" data-action="new-knowledge">${icon("plus")}新建知识卡片</button><button class="btn btn-secondary" type="button" data-action="filter-assets-for-project" data-id="">${icon("assets")}看素材索引</button>`, tile: true })}</section>`;
    return `<div class="knowledge-page">
      <div class="page-head"><div class="page-head-copy"><div class="page-kicker">LIBRARY / 创作依据</div><h1 class="page-title">知识库</h1><p class="page-desc">记录事实、来源和品牌口径。已登记的文件也能在这里搜到。${helpButton("knowledge")}</p></div><div class="page-actions"><button class="btn btn-primary" type="button" data-action="new-knowledge">${icon("plus")}新建知识卡片</button></div></div>
      <section class="panel kb-search-panel">
        <div class="panel-head"><div><span class="panel-kicker">ASK YOUR KNOWLEDGE / 本地混合检索</span><h2 class="panel-title panel-title-sm">为哪个项目找资料？${helpButton("knowledge")}</h2></div><span class="kb-badge">${icon("shield")}离线 · 带引用 · 无外部调用</span></div>
        <div class="panel-body">
          ${STATE.knowledgeError ? `<div class="form-alert" role="alert">${icon("alert-circle")}<span>${esc(STATE.knowledgeError)}</span></div>` : ""}
          <div class="kb-search-row">
            <div class="field kb-query-field"><label class="field-label" for="knowledge-query">关键词或问题</label><input class="text-input" id="knowledge-query" type="text" maxlength="300" autocomplete="off" placeholder="例如：我们的品牌口吻是什么？" value="${esc(STATE.knowledgeQuery || "")}"></div>
            <div class="field kb-project-field"><label class="field-label" for="knowledge-project">项目范围</label><div class="select-wrap"><select class="select-input" id="knowledge-project"><option value="">仅全局资料</option>${projectOptions}</select><span class="select-chevron">${icon("chevron-down")}</span></div></div>
            <button class="btn btn-primary kb-search-btn" type="button" id="knowledge-search-btn" data-action="knowledge-search"${STATE.knowledgeBusy ? " disabled" : ""}>${STATE.knowledgeBusy ? `<span class="spinner"></span>检索中…` : `${icon("hash")}检索`}</button>
          </div>
          <p class="field-hint kb-search-hint">${icon("info")}选择项目，就能一起搜它可用的卡片、素材和文档正文。留空只搜所有项目共用的资料。</p>
        </div>
      </section>
      ${hitHtml}
      <div class="section-head kb-list-head"><div class="section-head-copy"><div class="section-kicker">ALL CARDS</div><h2 class="section-title">知识卡片 <span class="kb-count">${entries.length}</span></h2></div>${entries.length ? `<button class="btn btn-ghost btn-sm" type="button" data-action="new-knowledge">${icon("plus")}新建</button>` : ""}</div>
      ${cards}
    </div>`;
  }

  function projectLabel(id) {
    return projectById(id)?.name || id;
  }

  function openKnowledgeModal(id = "") {
    const entry = id ? STATE.knowledge.find((item) => item.id === id) : null;
    if (id && !entry) return;
    const selectedProject = projectById(STATE.knowledgeProject);
    const choices = selectedProject ? assetsAvailableForProject(selectedProject) : STATE.assets;
    const assetOptions = choices.map((asset) => `<option value="${esc(asset.id)}"${entry?.linked_asset_id === asset.id ? " selected" : ""}>${esc(asset.name)}（${esc((KIND_INFO[asset.kind] || [asset.kind])[0])}）</option>`).join("");
    const body = `<div class="modal-form-shell"><form id="knowledge-form" class="form-stack" novalidate>
      <div class="form-alert" id="knowledge-alert" hidden></div>
      <div class="field"><label class="field-label" for="kb-title">标题 <span class="field-req">必填</span></label><input class="text-input" id="kb-title" type="text" maxlength="120" autocomplete="off" placeholder="例如：品牌口吻与禁用词" value="${esc(entry?.title || "")}"></div>
      <div class="field"><label class="field-label" for="kb-body">正文 <span class="field-req">必填</span></label><textarea class="text-area kb-body-input" id="kb-body" maxlength="20000" placeholder="写下可复用的事实、口径、步骤或注意事项。">${esc(entry?.body || "")}</textarea><p class="field-hint">正文会被全文检索；写清楚事实与适用条件，避免把猜测写成知识。</p></div>
      <div class="field-grid"><div class="field"><label class="field-label" for="kb-tags">标签 <span class="field-opt">可选，逗号分隔</span></label><input class="text-input" id="kb-tags" type="text" autocomplete="off" placeholder="例如 品牌, 口播, 禁用词" value="${esc((entry?.tags || []).join(", "))}"></div><div class="field"><label class="field-label" for="kb-source">来源链接 <span class="field-opt">可选</span></label><input class="text-input" id="kb-source" type="url" autocomplete="off" placeholder="https://…" value="${esc(entry?.source_url || "")}"></div></div>
      <div class="field"><label class="field-label" for="kb-asset">关联素材 <span class="field-opt">可选</span></label><div class="select-wrap"><select class="select-input" id="kb-asset"><option value="">不关联</option>${assetOptions}</select><span class="select-chevron">${icon("chevron-down")}</span></div><p class="field-hint">关联后，检索命中素材或其相关卡片时会互相带出。</p></div>
      ${scopeFieldHtml("kb", entry?.scope || (selectedProject ? "projects" : "global"), entry?.scope_ids || [])}
      <div class="modal-tip">${icon("shield")}<span>检索和 AI 脚本生成只会使用当前项目适用的知识（全部 + 指定本项目 + 所属账号）。${helpButton("knowledge")}</span></div>
    </form></div>`;
    openModal({
      eyebrow: entry ? "EDIT KNOWLEDGE / 编辑知识卡片" : "NEW KNOWLEDGE / 新建知识卡片",
      title: entry ? "编辑知识卡片" : "新建知识卡片",
      desc: entry ? "更新后会立即影响之后的检索上下文。" : "沉淀可复用的可靠知识，并指定它对谁可用。",
      size: "lg",
      body,
      footer: `<button class="btn btn-secondary" type="button" data-action="close-modal">取消</button><button class="btn btn-primary" type="button" id="kb-submit">${icon("check")}${entry ? "保存修改" : "创建卡片"}</button>`,
    });
    renderScopeTargets("kb", entry?.scope_ids || (selectedProject ? [selectedProject.id] : []));
    const submit = $("#kb-submit");
    submit?.addEventListener("click", async () => {
      const title = String($("#kb-title")?.value || "").trim();
      const text = String($("#kb-body")?.value || "").trim();
      const tags = String($("#kb-tags")?.value || "").split(/[,，]/).map((item) => item.trim()).filter(Boolean);
      const source = String($("#kb-source")?.value || "").trim();
      const linked = String($("#kb-asset")?.value || "").trim();
      const scope = readScopeSelection("kb");
      showFormAlert("knowledge-alert", "");
      if (!title) { showFormAlert("knowledge-alert", "请填写标题。"); $("#kb-title")?.focus(); return; }
      if (!text) { showFormAlert("knowledge-alert", "请填写正文。"); $("#kb-body")?.focus(); return; }
      if (scope.scope !== "global" && !scope.scope_ids.length) {
        showFormAlert("knowledge-alert", scope.scope === "projects" ? "请至少选择一个项目。" : "请至少选择一个抖音账号。");
        return;
      }
      const payload = { title, body: text, tags, source_url: source || null, linked_asset_id: linked || null, ...scope };
      submit.disabled = true;
      const old = submit.innerHTML;
      submit.innerHTML = `<span class="spinner"></span>正在保存…`;
      try {
        const data = entry
          ? await api(`/api/knowledge/${encodeURIComponent(entry.id)}`, { method: "PUT", body: payload })
          : await api("/api/knowledge", { method: "POST", body: payload });
        closeModal();
        STATE.knowledgeResult = null;
        await loadCore();
        render();
        toast(entry ? `知识卡片「${data.entry.title}」已更新。` : `知识卡片「${data.entry.title}」已加入知识库。`, "success", entry ? "已更新" : "已创建");
      } catch (error) {
        submit.disabled = false;
        submit.innerHTML = old;
        showFormAlert("knowledge-alert", error.message || String(error));
      }
    });
  }

  function deleteKnowledge(id) {
    const entry = STATE.knowledge.find((item) => item.id === id);
    if (!entry) return;
    confirmDialog({
      eyebrow: "DELETE KNOWLEDGE",
      title: `删除知识卡片「${entry.title}」？`,
      lead: "只删除这张卡片，不会删除它关联的素材文件。",
      rows: [["标题", entry.title], ["范围", scopeLabel(entry.scope, entry.scope_ids)]],
      note: "删除后，之后的检索与 AI 脚本生成不会再使用这张卡片。",
      confirmLabel: "删除卡片",
      danger: true,
      onConfirm: async () => {
        await api(`/api/knowledge/${encodeURIComponent(id)}`, { method: "DELETE" });
        if (STATE.knowledgeResult) STATE.knowledgeResult = null;
        await loadCore();
        render();
        toast(`知识卡片「${entry.title}」已删除。`, "success", "已删除");
      },
    });
  }

  async function runKnowledgeSearch() {
    if (STATE.knowledgeBusy) return;
    const query = String($("#knowledge-query")?.value || "").trim();
    STATE.knowledgeQuery = query;
    STATE.knowledgeProject = String($("#knowledge-project")?.value || "");
    STATE.knowledgeError = null;
    if (!query) {
      STATE.knowledgeError = "请输入要检索的关键词或问题。";
      render();
      return;
    }
    STATE.knowledgeBusy = true;
    STATE.knowledgeResult = null;
    render();
    try {
      const result = await api("/api/knowledge/search", {
        method: "POST",
        body: { query, project_id: STATE.knowledgeProject || null, limit: 6 },
      });
      STATE.knowledgeBusy = false;
      if ((result.project_id || "") !== STATE.knowledgeProject) { render(); return; }
      STATE.knowledgeResult = result;
      render();
      toast(result.hits.length ? `找到 ${result.hits.length} 条相关资料（${result.total_candidates} 条候选中）。` : "没有命中相关资料，可以换个关键词或补充知识卡片。", result.hits.length ? "success" : "info", result.hits.length ? "检索完成" : "没有命中");
      requestAnimationFrame(() => $(".kb-result-panel")?.scrollIntoView({ behavior: "smooth", block: "nearest" }));
    } catch (error) {
      STATE.knowledgeBusy = false;
      STATE.knowledgeError = error.message || String(error);
      render();
      toast(error.message || String(error), "error", "检索失败");
    }
  }

  async function copyKnowledgeContext() {
    const context = STATE.knowledgeResult?.context || "";
    if (!context) return;
    let copied = false;
    try {
      if (navigator.clipboard?.writeText) { await navigator.clipboard.writeText(context); copied = true; }
    } catch (_) { copied = false; }
    if (!copied) {
      try {
        const area = document.createElement("textarea");
        area.value = context;
        area.style.position = "fixed";
        area.style.opacity = "0";
        document.body.appendChild(area);
        area.select();
        copied = document.execCommand("copy");
        area.remove();
      } catch (_) { copied = false; }
    }
    toast(copied ? "已复制编号上下文，可粘贴给 AI 作为参考资料。" : "浏览器不允许自动复制；可展开下方「可引用的上下文文本」手动复制。", copied ? "success" : "warning", copied ? "上下文已复制" : "请手动复制");
  }

  function openKnowledgeForProject(projectId) {
    const project = projectById(projectId);
    if (!project) return;
    STATE.knowledgeProject = project.id;
    STATE.knowledgeQuery = project.topic || projectTitle(project);
    STATE.knowledgeResult = null;
    STATE.knowledgeError = null;
    if (location.hash === "#/knowledge") render();
    else location.hash = "#/knowledge";
  }

  function filterAssetsForProject(projectId) {
    STATE.assetScopeFilter = projectId || "";
    STATE.searches.assets = "";
    STATE.assetFilter = "all";
    STATE.showAssetForm = false;
    if (location.hash === "#/assets") render();
    else location.hash = "#/assets";
  }

  function openKnowledgeAssetModal(assetId) {
    const asset = STATE.assets.find((item) => item.id === assetId);
    if (!asset) { toast("关联素材已不在素材库中。", "warning"); return; }
    openModal({
      eyebrow: "LINKED ASSET / 关联素材",
      title: asset.name,
      desc: `${asset.kind} · ${fmtBytes(asset.bytes)}`,
      size: "md",
      body: `<div class="modal-form-shell"><div class="kb-asset-view"><div class="kb-asset-scope">${scopeBadgeHtml(asset.scope, asset.scope_ids)}</div><dl class="asset-meta">${asset.license ? `<div class="asset-meta-row"><dt>许可</dt><dd>${esc(asset.license)}</dd></div>` : ""}${asset.source_url ? `<div class="asset-meta-row"><dt>来源</dt><dd>${esc(asset.source_url)}</dd></div>` : ""}<div class="asset-meta-row"><dt>文件</dt><dd><code>${esc(asset.path)}</code></dd></div></dl></div></div>`,
      footer: `<button class="btn btn-primary" type="button" data-action="close-modal">知道了</button>`,
    });
  }

  function renderAssets() {
    const scopeFilter = STATE.assetScopeFilter || "";
    const filterProject = scopeFilter ? projectById(scopeFilter) : null;
    const candidates = filterProject ? STATE.assets.filter((asset) => assetAllowedForProject(asset, filterProject)) : STATE.assets;
    const filters = [["all", "全部"], ["image", "图片"], ["video", "视频"], ["audio", "音频"], ["music", "音乐"], ["document", "文档"], ["other", "其他"]];
    const filtered = STATE.assetFilter === "all" ? candidates : candidates.filter((a) => a.kind === STATE.assetFilter);
    const pills = filters.map(([key, label]) => {
      const count = key === "all" ? candidates.length : candidates.filter((a) => a.kind === key).length;
      return `<button type="button" class="filter-pill${STATE.assetFilter === key ? " is-active" : ""}" data-action="filter-assets" data-filter="${key}">${label}<span class="pill-count">${count}</span></button>`;
    }).join("");
    const projectOptions = STATE.projects.map((project) => `<option value="${esc(project.id)}"${scopeFilter === project.id ? " selected" : ""}>${esc(projectTitle(project))}（可用 ${assetsAvailableForProject(project).length} 个）</option>`).join("");
    const scopeBar = `<div class="asset-scope-bar">
      <div class="asset-scope-filter"><label for="asset-scope-filter">${icon("shield")}可用范围</label><div class="select-wrap"><select id="asset-scope-filter" class="select-input" aria-label="按项目查看可用素材"><option value="">全部素材（管理视图）</option>${projectOptions}</select><span class="select-chevron">${icon("chevron-down")}</span></div></div>
      <span class="asset-scope-note">${filterProject ? `${icon("check-circle")}项目「${esc(projectTitle(filterProject))}」可使用 <strong>${candidates.length}</strong> / ${STATE.assets.length} 个素材（全部 + 指定本项目 + 指定所属账号）` : `共 ${STATE.assets.length} 个素材，按适用范围分别供给不同项目`}${helpButton("asset-scope")}</span>
    </div>`;
    const grid = filtered.length
      ? `<div class="asset-grid">${filtered.map(assetCard).join("")}</div>`
      : `<section class="panel">${emptyStateHtml({ iconName: "image", kicker: candidates.length ? "NO MATCH" : "YOUR ASSET LIBRARY", title: candidates.length ? "这个类型还没有素材" : filterProject ? "这个项目目前没有可用素材" : "把常用素材收进来", text: candidates.length ? "换一类看看。" : filterProject ? "为项目绑定素材：把范围设为全部项目、该项目或项目所属账号，也可以让项目归属对应账号。" : "登记本机图片、音乐、视频或文档，按内容哈希去重。", actionsHtml: `<button class="btn btn-primary" type="button" data-action="toggle-asset-form">${icon("plus")}登记第一个素材</button>`, tile: true })}</section>`;
    return `<div>
      <div class="page-head"><div class="page-head-copy"><div class="page-kicker">LIBRARY / 制作文件</div><h1 class="page-title">素材库</h1><p class="page-desc">登记图片、视频、配乐和文档，为项目指定可用文件。${helpButton("assets")}</p></div><div class="page-actions"><button class="btn btn-primary" type="button" data-action="toggle-asset-form">${icon(STATE.showAssetForm ? "close" : "plus")}${STATE.showAssetForm ? "收起表单" : "登记素材"}</button></div></div>
      ${STATE.showAssetForm ? assetForm() : ""}
      ${scopeBar}
      <div class="find-row">${findBox("assets", "搜索素材名称、标签或许可")}</div>
      <div class="filter-bar"><div class="filter-pills" role="group" aria-label="按类型筛选素材">${pills}</div><div class="filter-summary">显示 <strong>${filtered.length}</strong> / ${candidates.length} 个素材</div></div>
      <div id="find-empty" class="compact-empty" role="status" hidden>没有找到匹配的素材。<button type="button" class="btn btn-secondary btn-sm" data-action="search-library">在知识卡片和文档正文里搜</button></div>
      ${grid}
    </div>`;
  }

  // ------------------------------------------------------------------
  // Publications
  // ------------------------------------------------------------------

  function publicationCard(pub, inProject = false) {
    const [statusLabel] = STATUSES[pub.status] || [pub.status];
    const platform = platformForPublication(pub);
    const account = accountName(pub.account_id);
    const unknown = pub.status === "outcome_unknown";
    const submitted = pub.status === "submitted";
    let guard = "";
    if (unknown) guard = `<div class="pub-guard-note">${icon("alert-triangle")}<span>暂时无法确认提交结果，请到抖音核对。小芽不会自动重发。</span></div>`;
    else if (submitted) guard = `<div class="pub-guard-note">${icon("info")}<span>已提交，是否公开请到抖音查看。</span></div>`;
    else if (pub.status === "prepared" || pub.status === "dry_run") guard = `<div class="pub-guard-note">${icon("shield")}<span>${pub.status === 'prepared' ? '仅预览' : '仅模拟提交'}，没有上传。</span></div>`;
    let actions = !inProject && pub.project_id ? `<a class="btn btn-secondary btn-sm" href="#/projects/${encodeURIComponent(pub.project_id)}">打开项目${icon('arrow-right')}</a>` : '';
    if (pub.remote_id) actions += `<button class="btn btn-secondary btn-sm" type="button" data-action="own-video" data-id="${esc(pub.remote_id)}">${icon("douyin")}我的作品数据</button>`;
    const tags = (pub.tags || []).map((tag) => `<span class="tag">${esc(tag)}</span>`).join("");
    return `<article class="pub-card pub-card--${esc(pub.status)}">
      <div class="pub-topline"><div class="pub-platform"><span class="pub-platform-icon">${icon(platform.icon)}</span><span class="pub-platform-name">${esc(platform.name)}</span><span class="pub-platform-sep"></span><span class="pub-account">${esc(account)}</span><span class="pub-platform-sep"></span><span class="pub-channel">${esc(platform.channel)}</span></div><span class="pub-status pub-status--${esc(pub.status)}">${esc(statusLabel)}</span></div>
      <h2 class="pub-title">${esc(pub.title)}</h2>
      <details class="pub-copy"><summary>查看文案与话题 <span>${esc(String(pub.description || "").length)} 字 · ${(pub.tags || []).length} 个话题</span></summary><p class="pub-desc">${esc(pub.description)}</p>${tags ? `<div class="tag-row">${tags}</div>` : ""}</details>
      ${pub.error ? `<div class="pub-error">${icon("alert-circle")}<div><strong>${pub.status === "needs_auth" ? "需要重新授权" : "平台返回的错误"}</strong><p>${esc(pub.error)}</p></div></div>` : ""}
      ${pub.remote_id || pub.url ? `<div class="pub-remote"><span class="pub-remote-label">${icon("link")}平台回执</span>${pub.remote_id ? `<span>作品 ID <code>${esc(pub.remote_id)}</code></span>` : ""}${pub.url ? `<a class="pub-remote-link" href="${esc(pub.url)}" target="_blank" rel="noopener noreferrer">打开作品 ${icon("external")}</a>` : ""}</div>` : ""}
      ${guard}
      <div class="pub-card-foot"><div class="pub-identifiers" title="记录编号 ${esc(pub.id)}"><span>${esc(fmtDate(pub.updated_at || pub.created_at))}</span><span>${esc(VISIBILITY_LABEL[pub.visibility] || pub.visibility)}</span></div><div class="pub-actions">${actions}</div></div>
      <details class="pub-meta-details"><summary>查看记录详情</summary><div class="pub-meta-grid"><div class="pub-meta-item"><span class="pub-meta-label">可见范围</span><span class="pub-meta-value">${esc(VISIBILITY_LABEL[pub.visibility] || pub.visibility)}</span></div><div class="pub-meta-item"><span class="pub-meta-label">创建</span><span class="pub-meta-value">${esc(fmtDate(pub.created_at))}</span></div><div class="pub-meta-item"><span class="pub-meta-label">更新</span><span class="pub-meta-value">${esc(fmtDate(pub.updated_at))}</span></div>${pub.raw_response?.upstream_status ? `<div class="pub-meta-item"><span class="pub-meta-label">上游状态</span><span class="pub-meta-value">${esc(pub.raw_response.upstream_status)}</span></div>` : ""}</div></details>
    </article>`;
  }

  function renderPublications() {
    const pubList = STATE.publications.slice().sort((a, b) => String(b.created_at).localeCompare(String(a.created_at)));
    const policy = `<div class="policy-banner policy-banner--safe"><span class="policy-icon">${icon("shield")}</span><div class="policy-copy"><div class="policy-title">发布需要人工确认</div><p class="policy-text">真实提交只能在桌面应用中逐账号确认；MCP 的远程发布默认关闭。预览和模拟提交都不会上传。</p></div></div>`;
    const list = pubList.length
      ? `<div class="pub-list">${pubList.map(pub => publicationCard(pub)).join("")}</div>`
      : `<section class="panel">${emptyStateHtml({ iconName: "publish", kicker: "", title: "还没有发布记录", text: "等项目审核通过，点击「发布预览」就能在这里看到记录。", actionsHtml: `<a class="btn btn-primary" href="#/projects">${icon("projects")}查看项目</a>`, tile: true })}</section>`;
    return `<div>
      <div class="page-head"><div class="page-head-copy"><a class="back-link" href="#/projects">${icon('arrow-left')}全部项目</a><h1 class="page-title">发布记录${helpButton("publish-safety")}</h1></div><div class="page-actions"><button class="btn btn-secondary" type="button" data-action="refresh">${icon("refresh")}刷新记录</button></div></div>
      ${policy}
      <div class="pub-list-head"><h2 class="pub-list-title">全部项目</h2><span class="pub-list-count">共 <strong>${pubList.length}</strong> 条 · 已提交 <strong>${pubList.filter((p) => p.status === "submitted").length}</strong> 条</span></div>
      ${list}
    </div>`;
  }

  // ------------------------------------------------------------------
  // Modal flows
  // ------------------------------------------------------------------

  function openHealthModal() {
    openDiagnostics();
    if (!lastCheck || Date.now() - lastCheck > 30000) void refreshHealth();
  }

  const creativeGenres = {
    auto: ['自动判断','用一句话说清主题，再补充希望观众带走的结论。'],
    knowledge: ['知识解释','给一个能观察的现象、解释它的依据，以及结论不适用的情况。'],
    tutorial: ['实操教程','写下操作前的状态、关键动作、常见错误和成功标志。'],
    story: ['叙事故事','写明虚构或纪实，给人物一个愿望、阻碍和改变结局的选择。'],
    news: ['资讯核验','列出原始链接、发布主体、时间和未证实部分。仅有标题不能当成新闻。'],
    product: ['产品演示','说明实际操作和可见结果。生成后可在分镜里绑定授权截图。'],
    life: ['生活分享','从时间、地点、声音或触感开始，记录一次真实的小变化。'],
  };
  function syncNewProjectDirections() {
    const form = $("#new-project-form");
    if (!form) return;
    const chosen = Array.from(form.querySelectorAll("input[name=target_accounts]:checked")).map(x => accountById(x.value)).filter(Boolean);
    const configured = chosen.map(editorialFor).filter(e => e.positioning || e.directions.length || e.promo);
    const sets = configured.map(e => new Set(e.directions));
    const common = sets.length ? EDITORIAL_DIRECTIONS.filter(([key]) => sets.every(set => set.has(key))) : [];
    const box = $(".new-direction", form);
    if (box) {
      box.hidden = !configured.length;
      for (const input of box.querySelectorAll("input[name=direction]")) input.disabled = !common.some(([key]) => key === input.value);
      const untouched = box.querySelector("input[name=direction]:checked");
      if (!untouched || untouched.disabled) {
        const first = box.querySelector("input[name=direction]:not(:disabled)");
        for (const input of box.querySelectorAll("input[name=direction]")) input.checked = input === first;
      }
      const hint = $("[data-direction-hint]", box);
      if (hint) hint.textContent = common.length ? '账号方向优先。要自由选择题材，请在账号定位中允许「多题材创作」。' : '所选账号没有共同方向，请调整账号或定位。';
      const selected = box.querySelector('input[name=direction]:checked:not(:disabled)')?.value;
      const forced = {hot_news:'news', ai_tutorial:'tutorial', product_promo:'product'}[selected];
      const genre = $('#np-genre', form);
      if (forced) genre.value = forced;
      genre.disabled = Boolean(forced);
      $('#np-hint', form).textContent = creativeGenres[genre.value][1];
      const scope = { id: '', target_account_ids: chosen.map(a=>a.id) };
      for (const input of form.querySelectorAll('[name=visuals]')) {
        const asset = STATE.assets.find(a=>a.id===input.value);
        input.disabled = !asset || !assetAllowedForProject(asset,scope);
        if (input.disabled) input.checked = false;
        input.closest('label').hidden = input.disabled;
      }
    }
  }

  function openNewProjectModal() {
    const selectable = STATE.assets.filter(a=>['image','video'].includes(a.kind) && a.license?.trim() && a.scope !== 'projects');
    const accounts = STATE.summary?.accounts || [];
    const bridgeIds = STATE.summary?.bridge_accounts || [];
    const themes = Object.entries(THEME_INFO).map(([key, [name, desc]]) => `<label class="theme-option${key === "midnight" ? " is-selected" : ""}"><input type="radio" name="theme" value="${key}"${key === "midnight" ? " checked" : ""}><span class="theme-card"><span class="theme-swatch theme-swatch--${key}">Aa</span><span class="theme-info"><span class="theme-name-row"><span class="theme-name">${name}</span><span class="theme-dot">${icon("check")}</span></span><span class="theme-desc">${desc}</span></span></span></label>`).join("");
    const accountOptions = accounts.map((account) => `<label class="account-option"><input type="checkbox" name="target_accounts" value="${esc(account.id)}"><span class="account-option-check">${icon("check")}</span><span class="account-option-copy"><strong>${esc(account.display_name)}</strong><small>${accountChannel(account)}</small></span></label>`).join("");
    const accountField = accounts.length
      ? `<div class="field"><div class="field-label-row"><span class="field-label">发布到哪些抖音号？<span class="field-opt">可选 · 不选=仅本地导出</span></span>${helpButton("project-accounts")}</div><div class="account-options">${accountOptions}</div><p class="field-hint">不选账号也能创建和制作成片，只是不能在小芽内做发布预审；发布前再绑定即可。</p></div>`
      : `<div class="field"><span class="field-label">发布到哪些抖音号？<span class="field-opt">可选 · 不选=仅本地导出</span></span><div class="inline-alert inline-alert--warning form-account-empty">${icon("key")}<div class="inline-alert-copy"><strong class="inline-alert-title">还没有绑定抖音账号</strong><p class="inline-alert-msg">可以先不绑定，直接做本地成片并导出；需要发布时再到「抖音」绑定账号。</p></div><a class="btn btn-secondary btn-sm" href="#/accounts">去绑定 ${icon("arrow-right")}</a></div></div>`;
    const body = `<div class="modal-form-shell">
      <form id="new-project-form" class="form-stack" novalidate>
        <div class="field"><label class="field-label" for="np-topic">这条视频想讲什么？<span class="field-req">必填</span></label><textarea class="text-area text-area--compact" id="np-topic" name="topic" maxlength="300" placeholder="例如：逆光拍人像，为什么脸总是黑的？" required></textarea></div>
        <div class="creative-grid">
          <label class="field"><span class="field-label">创作类型</span><select class="select-input" id="np-genre" name="genre">${Object.entries(creativeGenres).map(([k,[v]]) => `<option value="${k}">${v}</option>`).join('')}</select></label>
          <label class="field"><span class="field-label">画面比例</span><select class="select-input" id="np-canvas" name="canvas"><option value="">沿用工作区尺寸</option><option value="portrait">竖版 9:16 · 720×1280</option><option value="landscape">横版 16:9 · 1280×720</option></select></label>
          <label class="field"><span class="field-label">成片节奏 <span class="field-opt">默认推荐</span></span><select class="select-input" id="np-edit-style" name="edit_style"><option value="fast_cut" selected>快剪（推荐）· 按字幕和分句切镜，不加速旁白</option><option value="standard">常规 · 保留分镜</option><option value="spoken">字幕口播 · 无素材时逐行强调，不生成真人</option><option value="spoken_fast">字幕口播 + 快剪 · 按分句换屏</option></select><p class="field-hint">默认使用快剪节奏，让短旁白在停顿处分镜，不会加速原旁白；需要更慢的留白可改回常规。</p></label>
          <label class="field"><span class="field-label">讲解方式 <span class="field-opt">默认推荐</span></span><select class="select-input" id="np-presenter" name="presenter"><option value="mascot" selected>小芽角色讲解 · 口型跟随旁白，无素材镜头出镜</option><option value="">沿用画面编排 · 纯图文或素材版式</option></select><p class="field-hint">有图片或视频素材的镜头仍优先使用素材；角色讲解不替代真实产品证据与来源核对。</p></label>
          <label class="field"><span class="field-label">目标时长</span><select class="select-input" name="duration_secs">${[15,30,45,60,90,120].map(t=>`<option value="${t}"${t===30?' selected':''}>约 ${t} 秒</option>`).join('')}</select><p class="field-hint">默认约 30 秒，更适合短旁白；实际时长以旁白为准，材料不够时不会用空话硬凑。</p></label>
          <label class="field"><span class="field-label">给谁看</span><input class="text-input" name="audience" maxlength="100" placeholder="例如：手机摄影新手"></label>
        </div>
        <div class="field"><label class="field-label" for="np-material">${canAiRewrite()?'创作材料':'逐行旁白'}<span class="field-opt">可选</span></label><p class="field-hint" id="np-hint"></p><textarea class="text-area" id="np-material" rows="4" name="material" maxlength="6000" placeholder="${canAiRewrite()?'粘贴已核实的资料、例子或原创故事设定':'每行一幕。这里的文字会直接朗读。'}"></textarea><p class="field-hint">${canAiRewrite()?'制作时会发送给配置的脚本模型。':'离线模式不调用模型。只填题目通常生成备稿提纲，不是完整正文；时长以实际旁白为准。'}资料会随项目保存，引用的内容会出现在成片中，请先脱敏。</p></div>
        ${accountField}
        <label class="field-hint"><input type="checkbox" name="auto_match" checked> 自动匹配已授权素材 · 仅按本地标签，保留指定镜头与步骤、对照等图解，不联网搜图。</label>
        ${selectable.length ? `<details class="form-advanced"><summary>指定镜头素材 · 可选</summary><p class="field-hint">首次生成按勾选顺序每幕一项。视频静音，从头截取，短片不足时定格。超出幕数的素材不入片。请确认展示权。</p><div class="account-options">${selectable.map(a=>`<label class="account-option"><input type="checkbox" name="visuals" value="${esc(a.id)}"><span class="account-option-check">${icon('check')}</span><span class="account-option-copy"><strong>${esc(a.name)}</strong><small>${a.kind==='video'?'视频':'图片'} <span data-rank></span></small></span></label>`).join('')}</div></details>` : '<p class="field-hint">想用实拍或录屏？在素材库登记视频或图片和许可，即可在新建项目时指定镜头。</p>'}
        <div class="field new-direction" hidden><span class="field-label">这个视频的方向</span><div class="new-direction">${EDITORIAL_DIRECTIONS.map(([key,label,hint],i)=>`<label><input type="radio" name="direction" value="${key}" ${i===0?"checked":""}><span><strong>${label}</strong><small>${hint}</small></span></label>`).join("")}</div><p class="field-hint" data-direction-hint></p></div>
        <div class="field"><span class="field-label">画面风格</span><div class="theme-grid theme-grid--compact">${themes}</div></div>
        <details class="form-advanced"><summary>高级设置 <span>项目 ID（可选）</span></summary><div class="field"><input class="text-input" id="np-slug" name="slug" type="text" autocomplete="off" maxlength="64" pattern="[A-Za-z0-9][A-Za-z0-9_-]{0,63}" placeholder="留空自动生成，例如 my-first-video"></div></details>
        <div class="modal-tip">${icon("shield")}<span>创建只建立项目；制作与审核由你决定。${helpButton("flow")}</span></div>
      </form>
    </div>`;
    openModal({
      eyebrow: "STEP 01 / 创建项目",
      title: "新建项目",
      desc: "先确定观众和题材，再选择画面风格。创建不会发布。",
      size: "lg",
      body,
      footer: `<button class="btn btn-secondary" type="button" data-action="close-modal">取消</button><button class="btn btn-primary" type="submit" form="new-project-form" id="np-submit">${icon("plus")}创建项目</button>`,
    });
    $('#np-submit').parentElement.insertAdjacentHTML('afterbegin','<div class="form-alert" id="np-alert" role="alert" style="flex:1 0 100%;max-height:15vh;overflow:auto" hidden></div>');
    $('#np-topic').focus();
    $('#new-project-form').addEventListener('input', () => showFormAlert('np-alert', ''));
    let seq = 0;
    $('#new-project-form').addEventListener('change', event => {
      if (['target_accounts','direction','genre'].includes(event.target.name)) syncNewProjectDirections();
      if(event.target.name === 'visuals') event.target.dataset.seq = ++seq;
      for (const rank of document.querySelectorAll('#new-project-form [data-rank]')) rank.textContent = '';
      selectedVisuals($('#new-project-form')).forEach((el,n)=>el.closest('label').querySelector('[data-rank]').textContent=`· 第 ${n+1} 幕`);
    });
    syncNewProjectDirections();
    $$("#new-project-form .theme-option input").forEach((input) => {
      input.addEventListener("change", () => {
        $$("#new-project-form .theme-option").forEach((label) => label.classList.toggle("is-selected", $("input", label)?.checked));
      });
    });
  }

  function showFormAlert(id, message) {
    const el = document.getElementById(id);
    if (!el) return;
    if (!message) {
      el.hidden = true;
      el.innerHTML = "";
    } else {
      el.hidden = false;
      el.innerHTML = `${icon("alert-circle")}<span>${esc(message)}</span>`;
    }
  }

  function selectedVisuals(form) {
    return Array.from(form.querySelectorAll('input[name=visuals]:checked:not(:disabled)')).sort((a,b)=>Number(a.dataset.seq)-Number(b.dataset.seq));
  }
  async function submitNewProject() {
    const form = $("#new-project-form");
    if (!form || $('#np-submit')?.disabled) return;
    const fd = new FormData(form);
    const topic = String(fd.get("topic") || "").trim();
    const slug = String(fd.get("slug") || "").trim();
    const theme = String(fd.get("theme") || "midnight");
    const targetAccountIds = fd.getAll("target_accounts").map(String).filter(Boolean);
    showFormAlert("np-alert", "");
    if (!topic) {
      showFormAlert("np-alert", "先写下这条视频想讲什么。");
      $("#np-topic")?.focus();
      return;
    }
    if (slug && !/^[A-Za-z0-9][A-Za-z0-9_-]{0,63}$/.test(slug)) {
      showFormAlert("np-alert", "项目 ID 只能包含英文字母、数字、连字符和下划线，且不能以符号开头。");
      $("#np-slug")?.focus();
      return;
    }
    const submit = $("#np-submit");
    if (submit) { submit.disabled = true; submit.innerHTML = `<span class="spinner"></span>正在创建…`; }
    form.dataset.autoId ||= 'video-' + Array.from(crypto.getRandomValues(new Uint8Array(10)), b=>b.toString(16).padStart(2,'0')).join('');
    const direction = String(fd.get("direction") || "");
    const creative = {genre: $('#np-genre',form).value, duration_secs:Number(fd.get('duration_secs')), audience:String(fd.get('audience')||'').trim(), material:String(fd.get('material')||'').trim()};
    const visuals = selectedVisuals(form).map(el=>el.value);
    creative.auto_match = fd.has('auto_match');
    if (fd.get('edit_style') !== 'standard') creative.edit_style = fd.get('edit_style');
    if (fd.get('presenter')) creative.presenter = fd.get('presenter');
    if (visuals.length) creative.visuals = visuals;
    const payload = { topic, theme, creative, target_account_ids: targetAccountIds, slug:slug || form.dataset.autoId, ...(direction ? { direction } : {}) };
    if (fd.get('canvas')) payload.canvas = fd.get('canvas');
    const controls = Array.from(form.elements).filter(el=>el !== submit && !el.disabled);
    controls.forEach(el=>el.disabled = true);
    let project;
    try {
      const data = await api('/api/projects', {method:'POST', body:payload, signal:AbortSignal.timeout(10000)});
      if (data?.project?.id !== payload.slug) throw Error('未收到有效的创建结果。');
      project = data.project;
    } catch (error) {
      const uncertain = !error.status || error.status >= 500;
      if (uncertain || (!slug && error.status === 409)) {
        try {
          const found = (await api(`/api/projects/${encodeURIComponent(payload.slug)}`, {signal:AbortSignal.timeout(3000)}))?.project;
          if (found?.id === payload.slug && found.topic === topic && found.style?.theme === theme && Object.keys(creative).every(k => JSON.stringify(found.creative?.[k]) === JSON.stringify(creative[k])) &&
              (!payload.canvas || `${found.style.width}x${found.style.height}` === (payload.canvas === 'landscape' ? '1280x720' : '720x1280')) &&
              JSON.stringify([...found.target_account_ids].sort()) === JSON.stringify([...targetAccountIds].sort())) project = found;
        } catch (_) { /* Keep the form open for retry. */ }
      }
      if (!project && form.isConnected) {
        controls.forEach(el=>el.disabled = false);
        submit.disabled = false;
        submit.innerHTML = `${icon('plus')}创建项目`;
        showFormAlert('np-alert', uncertain ? '暂时无法确认是否创建。内容已保留，请检查本地服务后在此重试。' : error.message || String(error));
      }
    }
    if (!project || !form.isConnected) return;
    closeModal();
    STATE.projects = [project, ...STATE.projects.filter(p=>p.id !== project.id)];
    STATE.projectFilter = 'all';
    STATE.projectAccount = STATE.searches.projects = '';
    toast('可以先写脚本、选择素材，也可以直接开始制作。', 'success', '项目已创建');
    const target = `#/projects/${encodeURIComponent(project.id)}`;
    if (location.hash === target) void loadDetail(project.id);
    else location.hash = target;
    void loadCore().catch(()=>toast('项目已保存，列表暂时无法刷新。', 'warning'));
  }

  function openSampleModal() {
    if (STATE.sampleRunning) {toast("示例仍在制作中，请稍后查看项目。", "info"); return;}
    const steps = [
      ["创建项目与示例脚本", "使用已有账号或示例账号"],
      ["制作 + AI 预审", "配音、画面、QA、交付包"],
      ["等待人工审核", "通过后才可进入发布"],
    ];
    const stepsHtml = steps.map(([label, hint], index) => `<div class="sample-step" data-sample-step="${index}"><span class="sample-step-dot">${icon("check")}</span><span>${label}</span><span class="sample-step-hint">${hint}</span></div>`).join("");
    const body = `<div class="sample-flow">
      <div class="sample-visual" aria-hidden="true"><span class="sample-ring"></span><span class="sample-ring sample-ring--outer"></span><span class="sample-core">${icon("aperture")}</span></div>
      <div class="sample-title">看一条示例如何诞生</div>
      <p class="sample-desc">用内置示例脚本，跑完制作与 AI 预审。完成后停在「审核（AI+人工）」等你决定。</p>
      <div class="sample-steps">${stepsHtml}</div>
      <div class="sample-foot"><span>已用时</span><span class="timer" id="sample-timer">00:00</span><span>· 首次渲染需要一些时间，请保持页面打开</span></div>
      <div class="form-alert sample-error" id="sample-error" hidden></div>
    </div>`;
    openModal({
      eyebrow: "SAMPLE FILM / 一键体验",
      title: "让小芽做一条示例视频",
      desc: "",
      size: "md",
      body,
      footer: `<button class="btn btn-secondary" type="button" data-action="close-modal">关闭</button>`,
    });
    runSampleFlow();
  }

  function setSampleStep(index, state) {
    const el = $(`[data-sample-step="${index}"]`);
    if (!el) return;
    el.classList.toggle("is-active", state === "active");
    el.classList.toggle("is-done", state === "done");
  }

  async function runSampleFlow() {
    if (STATE.sampleRunning) return;
    STATE.sampleRunning = true;
    const started = Date.now();
    const timer = setInterval(() => {
      const node = $("#sample-timer");
      if (node) node.textContent = fmtClock(Date.now() - started);
    }, 500);
    let projectId = null;
    try {
      setSampleStep(0, "active");
      const sample = await api("/api/sample", { method: "POST", body: { slug: null } });
      projectId = sample.project.id;
      STATE.working.set(projectId, { kind: "produce", startedAt: Date.now() });
      setSampleStep(0, "done");
      setSampleStep(1, "active");
      await loadCore();
      const produced = await api(`/api/projects/${encodeURIComponent(projectId)}/produce`, { method: "POST", body: { force: false } });
      const report = produced.report || produced;
      STATE.working.delete(projectId);
      if (!report.qa_passed) throw new Error(report.message || "制作完成，但质检没有通过。");
      setSampleStep(1, "done");
      setSampleStep(2, "done");
      await loadCore();
      clearInterval(timer);
      STATE.sampleRunning = false;
      toast(report.ai_review_ok ? "等待人工确认，不会自动发布。" : "请到项目中重试 AI 预审。", report.ai_review_ok ? "success" : "warning", "示例制作完成");
      if (!$("#sample-timer")) { if (STATE.route.id === projectId) await loadDetail(projectId); else render(); return; }
      closeModal();
      const target = `#/projects/${encodeURIComponent(projectId)}`;
      if (location.hash === target) await loadDetail(projectId);
      else location.hash = target;
    } catch (error) {
      STATE.working.delete(projectId);
      clearInterval(timer);
      STATE.sampleRunning = false;
      const alert = $("#sample-error");
      if (alert) {
        alert.hidden = false;
        alert.innerHTML = `${icon("alert-circle")}<span>${esc(error.message || String(error))}${projectId ? `<br><br>项目草稿已保留。` : ""}</span>`;
        if (projectId) {
          alert.insertAdjacentHTML("beforeend", `<div style="margin-top:8px"><a class="btn btn-secondary btn-sm" href="#/projects/${encodeURIComponent(projectId)}">打开这个项目</a></div>`);
        }
      } else {
        toast(error.message || String(error), "error", "示例成片未完成");
      }
      try { await loadCore(); } catch (_) {}
    }
  }

  async function generateScriptFor(id) {
    if (STATE.working.has(id)) return;
    STATE.working.set(id, { kind: "generate", startedAt: Date.now() });
    render();
    try {
      const data = await api(`/api/projects/${encodeURIComponent(id)}/generate`, { method: "POST" });
      STATE.working.delete(id);
      if (STATE.preflight?.projectId === id) STATE.preflight = null;
      await loadCore();
      await loadDetail(id, { keepPreflight: false });
      if (data.project?.script?.cover?.eyebrow === '离线提纲 · 待补正文') toast('请填写实际旁白，或切换脚本模型后重新生成。','warning','仅生成了提纲');
      else toast("可以编辑分镜、背景图和配乐，确认后再制作。", "success", "脚本已生成");
    } catch (error) {
      STATE.working.delete(id);
      await loadDetail(id, { keepPreflight: true });
      toast(error.message || String(error), "error", "脚本生成失败");
    }
  }

  async function produceFor(id, force) {
    if (STATE.working.has(id)) return;
    STATE.working.set(id, { kind: "produce", startedAt: Date.now() });
    STATE.preflight = null;
    render();
    try {
      const data = await api(`/api/projects/${encodeURIComponent(id)}/produce`, { method: "POST", body: { force: Boolean(force) } });
      const report = data.report || data;
      STATE.working.delete(id);
      await loadCore();
      await loadDetail(id, { keepPreflight: false });
      if (report.qa_passed && report.ai_review_ok) toast(report.message || "制作完成，AI 预审已生成。请阅读 AI 预审后由人工审核。", "success", "制作完成，等待人工审核");
      else if (report.qa_passed) toast(report.message || "成片与交付包已就绪，但 AI 预审尚未完成，请在审核面板重试。", "warning", "制作完成，AI 预审待重试");
      else toast(report.message || "质检未通过，请查看 QA 报告。", "error", "制作完成，但质检未通过");
    } catch (error) {
      STATE.working.delete(id);
      await loadDetail(id, { keepPreflight: true });
      toast(error.message || String(error), "error", "制作失败");
    }
  }

  async function runAiReviewFor(id) {
    if (STATE.working.has(id)) return;
    STATE.working.set(id, { kind: "review", startedAt: Date.now() });
    STATE.preflight = null;
    render();
    try {
      await api(`/api/projects/${encodeURIComponent(id)}/review/ai`, { method: "POST" });
      STATE.working.delete(id);
      await loadCore();
      await loadDetail(id, { keepPreflight: false });
      toast("AI 预审已生成。请阅读各项结论，再由你决定是否通过。", "success", "AI 预审完成");
    } catch (error) {
      STATE.working.delete(id);
      await loadDetail(id, { keepPreflight: true });
      toast(error.message || String(error), "error", "AI 预审失败");
    }
  }

  function openHumanReviewDialog(id, decision) {
    const project = STATE.detail?.project;
    const revision = STATE.detail?.revision;
    if (!project) return;
    const approved = decision === "approved";
    const ai = project.review?.ai;
    if (!ai) {
      toast("请先完成 AI 预审。", "warning");
      return;
    }
    const body = `<div class="modal-form-shell">
      <div class="review-dialog-summary ${ai.risk_level === "high" ? "is-high" : ""}">
        <div class="review-dialog-head">${icon(approved ? "check-circle" : "alert-triangle")}<div><strong>${approved ? "人工审核通过" : "退回修改"}</strong><span>${esc(ai.provider)} · ${esc(RISK_LABEL[ai.risk_level] || ai.risk_level)}</span></div></div>
        <div class="modal-tip">${icon(approved ? "shield" : "info")}<span>${approved ? "结论只对当前版本有效；改脚本、重新制作或换归属账号后需重新审核。" : "确认退回后，AI 会停下，不会自动改稿、重做或投稿；下一步由你决定。"}${helpButton("human-review")}</span></div>
      </div>
      <div class="field"><label class="field-label" for="hr-reviewer">审核人 <span class="field-opt">可选，默认“本机操作者”</span></label><input class="text-input" id="hr-reviewer" type="text" maxlength="40" placeholder="例如：张三（运营负责人）"></div>
      <div class="field"><label class="field-label" for="hr-note">审核意见 <span class="field-opt">${approved ? "可选备注" : "填写修改要求，越具体越好"}</span></label><textarea class="text-area" id="hr-note" maxlength="500" placeholder="${approved ? "例如：已核对 AI 预审提醒，封面、来源与账号归属无误" : "例如：1. 口播太机械，像在念稿\n2. 开头三秒先给结论\n3. 画面不要像 PPT"}"></textarea></div>
      <div class="form-alert" id="hr-alert" hidden></div>
    </div>`;
    openModal({
      eyebrow: approved ? "HUMAN APPROVAL / 人工审核通过" : "HUMAN REJECTION / 退回修改",
      title: approved ? "确认人工审核通过？" : "确认退回修改？",
      desc: approved ? "通过后进入发布阶段。" : "退回后 AI 会停下，等你修改；修改并重新制作后再重新审核。",
      size: "md",
      body,
      footer: `<button class="btn btn-secondary" type="button" data-action="close-modal">取消</button><button class="btn ${approved ? "btn-primary" : "btn-secondary"}" type="button" id="hr-submit"${approved && ai.risk_level === "high" ? " disabled" : ""}>${icon(approved ? "check-circle" : "alert-triangle")}${approved ? "确认人工审核通过" : "确认退回修改"}</button>`,
    });
    const submit = $("#hr-submit");
    submit?.addEventListener("click", async () => {
      const reviewer = String($("#hr-reviewer")?.value || "").trim();
      const note = String($("#hr-note")?.value || "").trim();
      submit.disabled = true;
      const old = submit.innerHTML;
      submit.innerHTML = `<span class="spinner"></span>正在记录审核结论…`;
      try {
        await api(`/api/projects/${encodeURIComponent(id)}/review/human`, {
          method: "POST",
          body: { revision, decision: approved ? "approved" : "rejected", reviewer: reviewer || null, note: note || null },
        });
        closeModal();
        STATE.preflight = null;
        await loadCore();
        await loadDetail(id, { keepPreflight: false });
        if (approved) toast("人工审核通过，可以进入发布。", "success", "人工审核通过");
        else toast("AI 已停下，不会自动继续。请在页面顶部的「退回处理」卡里选择：让 AI 按意见重写，或自己编辑脚本。", "warning", "已退回修改，等你处理");
      } catch (error) {
        submit.disabled = false;
        submit.innerHTML = old;
        showFormAlert("hr-alert", error.message || String(error));
      }
    });
  }

  function onGenerateClick(id) {
    const project = STATE.detail?.project;
    if (!project) return;
    if (!project.script) {
      void generateScriptFor(id);
      return;
    }
    confirmDialog({
      eyebrow: "REGENERATE SCRIPT",
      title: "重新生成脚本？",
      lead: "这会调用当前配置的 AI 提供方，并替换现在的脚本。",
      rows: [["项目", projectTitle(project)], ["影响", "旧配音、成片、封面、交付包与尚未执行的发布预审都会失效"]],
      note: "已提交的发布记录会保留在发布历史里，但新脚本需要重新制作和重新预审。AI 调用可能产生费用。",
      confirmLabel: "重新生成",
      danger: true,
      onConfirm: async () => generateScriptFor(id),
    });
  }

  async function recutPreview(button) {
    const id=button.dataset.id, result=$('#recut-result');
    if(!result || button.disabled) return;
    const selector=$('#recut-mode'), mode=selector.value;
    selector.disabled=button.disabled=true;result.textContent='本地试剪并检测中，请稍候…';
    try {
      const {plan}=await api(`/api/projects/${encodeURIComponent(id)}/repair`,{method:'POST',body:{actions:[mode]}});
      const p=plan.preview;
      const url=mediaUrl(`/api/projects/${encodeURIComponent(id)}/files/${mode}?v=${encodeURIComponent(p.sha256)}`);
      result.innerHTML=`<p>已试剪 ${esc(p.changed.join('、'))} · 共 ${p.shots} 个镜头。以下为独立预览，不进入发布。</p><video controls playsinline preload="metadata" style="display:block;max-height:54vh;max-width:100%;margin:12px auto" src="${esc(url)}"></video>${p.checks.map(qaCheckHtml).join('')}<p class="field-hint">本地文件：${esc(p.path)}</p>`;
    } catch(e) {result.textContent=e.message||String(e);} finally {selector.disabled=button.disabled=false;}
  }
  function onProduceClick(id, force) {
    const project = STATE.detail?.project;
    if (!project) return;
    if (!force) {
      void produceFor(id, false);
      return;
    }
    confirmDialog({
      eyebrow: "RE-RENDER",
      title: "重新制作这条视频？",
      lead: "当前已有成片和交付包。强制重做会重新配音并覆盖现有的成片、封面与交付包。",
      rows: [["项目", projectTitle(project)], ["将重新执行", "配音 → 时间轴 → 画面 → 封面 → 质检 → 打包"]],
      note: "如果当前成片已经用于发布，旧发布记录与平台上的作品不会被删除；同内容不会重复提交，但新成片会是新的发布快照。",
      confirmLabel: "重新制作",
      danger: true,
      onConfirm: async () => produceFor(id, true),
    });
  }

  async function previewPublicationFor(id) {
    const visibility = $("input[name='visibility']:checked")?.value || STATE.previewVisibility || "public";
    STATE.previewVisibility = visibility;
    try {
      const data = await api(`/api/projects/${encodeURIComponent(id)}/publish/preview`, { method: "POST", body: { visibility } });
      if (STATE.route.id !== id || visibility !== STATE.previewVisibility) return;
      STATE.preflight = { projectId: id, publications: data.publications || [] };
      await loadCore();
      await loadDetail(id, { silent:true, keepPreflight:true });
      if (STATE.route.id !== id || !STATE.preflight) return;
      toast("请核对账号、文案和可见范围。预览不会上传视频。", "success", "发布预览已生成");
      requestAnimationFrame(() => $(".preview-sheet")?.scrollIntoView({ behavior: "smooth", block: "nearest" }));
    } catch (error) {
      toast(error.message || String(error), "error", "无法生成发布预览");
    }
  }

  async function dryRunPublication(id) {
    try {
      const data = await api(`/api/publications/${encodeURIComponent(id)}/execute`, { method: "POST", body: { confirmed: false, dry_run: true } });
      const pub = data.publication;
      const index = (STATE.preflight?.publications || []).findIndex((item) => item.id === id);
      if (index >= 0) STATE.preflight.publications[index] = pub;
      await loadCore();
      if (STATE.route.view === "project") {
        await loadDetail(STATE.route.id, {silent:true,keepPreflight:true});
      }
      render();
      toast("视频仍在本地，没有上传。", "success", "模拟提交完成");
    } catch (error) {
      toast(error.message || String(error), "error", "预演失败");
    }
  }

  function findPublication(id) {
    const pending = (STATE.preflight?.publications || []).find((publication) => publication.id === id);
    if (pending) return pending;
    return (STATE.detail?.publications || []).find((publication) => publication.id === id) || STATE.publications.find((publication) => publication.id === id);
  }

  function openRealPublish(id) {
    const pub = findPublication(id);
    if (!pub) return;
    const platform = platformForPublication(pub);
    const account = accountById(pub.account_id);
    confirmDialog({
      eyebrow: "发布前确认",
      title: "确认上传到抖音？",
      lead: "确认后会向下方账号提交视频。其他账号需要单独确认。",
      rows: [
        ["目标抖音账号", accountName(pub.account_id)],
        ["发布方式", platform.channel],
        ["最终标题", pub.title],
        ["可见范围", VISIBILITY_LABEL[pub.visibility] || pub.visibility],
        ["账号状态", account ? accountStatusView(account)[0] : "未关联账号"],
        ["记录编号", pub.id],
      ],
      note: "抖音审核后才可能公开。若暂时无法确认结果，请先去抖音核对，小芽不会自动重发。",
      confirmLabel: "确认提交到抖音",
      danger: true,
      onConfirm: async () => {
        const data = await api(`/api/publications/${encodeURIComponent(id)}/execute`, { method: "POST", body: { confirmed: true, dry_run: false } });
        const updated = data.publication;
        const index = (STATE.preflight?.publications || []).findIndex((item) => item.id === id);
        if (index >= 0) STATE.preflight.publications[index] = updated;
        await loadCore();
        if (STATE.route.view === "project") await loadDetail(STATE.route.id, {silent:true,keepPreflight:true});
        render();
        if (updated.status === "submitted") toast(updated.url || "平台已受理投稿，请到平台核对审核与可见性。", "success", "已提交，待平台审核");
        else if (updated.status === "needs_auth") toast(updated.error || "需要重新授权。", "warning", "需要登录");
        else if (updated.status === "outcome_unknown") toast(updated.error || "结果未知，请先核对平台，应用不会自动重试。", "warning", "结果未知");
        else toast(updated.error || "发布没有完成，详情见发布记录。", "error", "发布未成功");
      },
    });
  }

  async function openAccountModal() {
    openModal({
      eyebrow: "抖音账号",
      title: "手动添加账号",
      desc: "先给账号起个容易识别的名字，方便创建项目时选择。之后可以扫码登录，关联到这条记录。",
      size: "md",
      body: `<div class="modal-form-shell"><form id="account-form" class="form-stack" novalidate>
        <div class="form-alert" id="account-alert" hidden></div>
        <div class="field"><label class="field-label" for="account-name">账号名称 <span class="field-req">必填</span></label><input class="text-input" id="account-name" name="display_name" type="text" maxlength="50" autocomplete="off" placeholder="例如：摄影日记" required></div>
        <details class="form-advanced"><summary>高级选项 <span>仅在接入发布工具时填写</span></summary>
          <div class="field"><label class="field-label" for="account-id">本地编号</label><input class="text-input" id="account-id" name="account_id" type="text" maxlength="48" autocomplete="off" placeholder="留空自动生成，例如 douyin-main"></div>
          <div class="field"><label class="field-label" for="account-external">平台账号标识</label><input class="text-input" id="account-external" name="external_id" type="text" maxlength="128" autocomplete="off" placeholder="仅填写工具提供的 open_id"><p class="field-hint">这里不要填抖音号。打算稍后扫码关联时，请留空。</p></div>
        </details></form></div>`,
      footer: `<button class="btn btn-secondary" type="button" data-action="close-modal">取消</button><button class="btn btn-primary" type="button" id="account-submit">${icon("plus")}添加账号</button>`,
    });
    const submit = $("#account-submit");
    submit?.addEventListener("click", async () => {
      const displayName = String($("#account-name")?.value || "").trim();
      const accountId = String($("#account-id")?.value || "").trim();
      const externalId = String($("#account-external")?.value || "").trim();
      showFormAlert("account-alert", "");
      if (!displayName) { showFormAlert("account-alert", "先填写抖音账号名称。"); $("#account-name")?.focus(); return; }
      if (accountId && !/^[a-z0-9][a-z0-9_-]{2,47}$/.test(accountId)) { $("#account-form details").open = true; showFormAlert("account-alert", "本地编号只能包含小写字母、数字、连字符或下划线，长度 3–48，且以字母或数字开头。"); $("#account-id")?.focus(); return; }
      submit.disabled = true;
      const old = submit.innerHTML;
      submit.innerHTML = `<span class="spinner"></span>正在添加…`;
      try {
        const payload = { display_name: displayName };
        if (accountId) payload.account_id = accountId;
        if (externalId) payload.external_id = externalId;
        const data = await api("/api/accounts", { method: "POST", body: payload });
        closeModal();
        await loadCore();
        render();
        toast(`创建项目时可以选择「${data.account.display_name}」。`, "success", "账号已添加");
      } catch (error) {
        submit.disabled = false;
        submit.innerHTML = old;
        showFormAlert("account-alert", error.message || String(error));
      }
    });
  }

  async function syncDouyinAccount() {
    loginReset('adopting');
    openModal({title:'同步当前账号', body:'<div id="login-dialog-body"></div>', footer:'<div id="login-dialog-footer"></div>'});
    await finishLogin();
  }

  function removeAccount(id) {
    const account = (STATE.summary?.accounts || []).find((item) => item.id === id);
    if (!account) return;
    confirmDialog({
      eyebrow: "抖音账号",
      title: "从小芽移除这个账号？",
      lead: "仅删除本地账号资料，不会退出抖音或删除抖音上的作品。",
      rows: [["显示名称", account.display_name], ["本地编号", account.id]],
      note: "已有项目、素材或发布记录等正在使用这个账号时，需保留账号资料。",
      confirmLabel: "移除账号",
      danger: true,
      onConfirm: async () => {
        await api(`/api/accounts/${encodeURIComponent(id)}`, { method: "DELETE" });
        await loadCore();
        render();
        toast(`抖音账号「${account.display_name}」已移除。`, "success", "已移除");
      },
    });
  }

  async function removeAsset(id, button) {
    const asset = STATE.assets.find((a) => a.id === id);
    if (!asset) return;
    const usedBy = assetUsage(id);
    if (usedBy.length) {
      openModal({
        eyebrow: "ASSET IN USE",
        title: "这个素材正在被使用",
        desc: "",
        size: "sm",
        body: `<p class="confirm-lead">素材 <strong>${esc(asset.name)}</strong> 被以下项目引用，所以不能直接移除。请先在脚本或项目风格中替换引用，再回来删除。</p><div class="asset-confirm-row"><span class="asset-confirm-icon">${icon("link")}</span><div><span class="asset-confirm-name">${esc(usedBy.join("、"))}</span><span class="asset-confirm-meta">删除保护会阻止破坏正在使用的项目</span></div></div>`,
        footer: `<button class="btn btn-primary" type="button" data-action="close-modal">知道了</button>`,
      });
      return;
    }
    confirmDialog({
      eyebrow: "REMOVE ASSET",
      title: "从素材库移除这个素材？",
      lead: "只会移除工作区里的素材副本与元数据，不会触碰你原来的文件。",
      rows: [["名称", asset.name], ["类型", (KIND_INFO[asset.kind] || [asset.kind])[0]], ["大小", fmtBytes(asset.bytes)], ["SHA-256", String(asset.sha256 || "").slice(0, 20) + "…"]],
      note: "移除后无法在工作台里恢复这个素材副本；下一步的目录清理不可撤销。",
      confirmLabel: "移除素材",
      danger: true,
      onConfirm: async () => {
        await api(`/api/assets/${encodeURIComponent(id)}`, { method: "DELETE" });
        await loadCore();
        render();
        toast("素材已从工作区素材库移除。", "success", "已移除");
      },
    });
  }

  async function submitAssetForm() {
    const form = $("#asset-form");
    if (!form) return;
    const fd = new FormData(form);
    const path = String(fd.get("path") || "").trim().replace(/^"(.+)"$/, "$1");
    showFormAlert("asset-alert", "");
    if (!path) {
      showFormAlert("asset-alert", "请填写本机文件的完整路径。");
      $("#asset-path")?.focus();
      return;
    }
    const payload = {
      path,
      tags: String(fd.get("tags") || "").split(/[,，]/).map((s) => s.trim()).filter(Boolean),
    };
    const name = String(fd.get("name") || "").trim();
    const kind = String(fd.get("kind") || "");
    const license = String(fd.get("license") || "").trim();
    if (fd.has('allow_matching')) {
      if (!license || !payload.tags.length || (kind && !['image','video'].includes(kind))) {
        $('#asset-license').closest('details').open = true;
        showFormAlert('asset-alert','自动配图或视频需要画面标签和许可。请核对类型、标签与许可。'); return;
      }
      payload.tags.push('允许托管使用','允许画面展示');
    }
    const source = String(fd.get("source_url") || "").trim();
    if (name) payload.name = name;
    if (kind) payload.kind = kind;
    if (license) payload.license = license;
    if (source) payload.source_url = source;
    const scope = readScopeSelection("asset");
    if (scope.scope !== "global" && !scope.scope_ids.length) {
      showFormAlert("asset-alert", scope.scope === "projects" ? "请至少选择一个可以使用它的项目。" : "请至少选择一个可以使用它的抖音账号。");
      return;
    }
    payload.scope = scope.scope;
    payload.scope_ids = scope.scope_ids;
    const submit = $("#asset-submit");
    if (submit) { submit.disabled = true; submit.innerHTML = `<span class="spinner"></span>正在登记…`; }
    try {
      const data = await api("/api/assets", { method: "POST", body: payload });
      STATE.showAssetForm = false;
      STATE.assetDraft = null;
      STATE.searches.assets = "";
      STATE.assetFilter = "all";
      await loadCore();
      render();
      toast(data.deduplicated ? `内容已存在，已合并标签与许可：${data.asset.name}` : `已登记并复制到素材库：${data.asset.name}`, "success", data.deduplicated ? "素材已去重合并" : "素材已入库");
    } catch (error) {
      showFormAlert("asset-alert", error.message || String(error));
      if (submit) { submit.disabled = false; submit.innerHTML = `${icon("plus")}登记到素材库`; }
    }
  }

  // ------------------------------------------------------------------
  // Events
  // ------------------------------------------------------------------

  async function onDocumentClick(event) {
    const imageTextAction = event.target.closest('[data-action^="image-text-"]');
    if (imageTextAction) {
      const action = imageTextAction.dataset.action === "image-text-review" ? "review" : "export";
      try { await api("/api/content/actions", { method: "POST", body: { kind: "image_text", project_id: imageTextAction.dataset.id, action, input: {} } }); await refreshContentProjects(); render(); toast(action === "review" ? "已记录审核通过" : "HTML 已导出", "success"); }
      catch (error) { toast(error.message || String(error), "error"); }
      return;
    }
    const crew = event.target.closest('[data-crew-action]');
    if (crew) {
      event.preventDefault();
      try { await handleCrewAction(crew); } catch (error) { toast(error.message, 'error'); }
      return;
    }
    const library = event.target.closest('.library-tabs[aria-label="资料库"] a');
    if (library && !event.ctrlKey && !event.metaKey && !event.shiftKey) {
      if (library.hash === '#/knowledge' && STATE.route.view === 'assets' && STATE.knowledgeProject !== STATE.assetScopeFilter) {
        STATE.knowledgeProject = STATE.assetScopeFilter || '';
        STATE.knowledgeResult = STATE.knowledgeError = null;
      } else if (library.hash === '#/assets' && STATE.route.view === 'knowledge') {
        STATE.assetScopeFilter = STATE.knowledgeProject || '';
      }
    }
    const stat = event.target.closest("[data-stat]")?.dataset.stat;
    if (stat === "projects" || stat === "films" || stat === 'ready') {
      STATE.projectFilter = stat === "films" ? "review" : stat === 'ready' ? 'publish' : "all";
      STATE.projectAccount = STATE.searches.projects = "";
    } else if (stat === "attention" || stat === "ai") {
      event.preventDefault();
      const inbox = $("#attention-inbox");
      if (inbox) inbox.scrollIntoView({ behavior: "smooth", block: "start" });
      else location.hash = "#/overview";
      return;
    } else if (stat === "assets") {
      STATE.assetScopeFilter = STATE.searches.assets = "";
      STATE.assetFilter = "all";
    }
    const modalBackdrop = event.target.closest("[data-modal-backdrop]");
    if (modalBackdrop && event.target === modalBackdrop) {
      requestClose();
      return;
    }
    if (event.target.closest("#modal-root a[href^='#/']")) {
      if (!requestClose()) event.preventDefault();
      return;
    }
    const actionEl = event.target.closest("[data-action]");
    if (!actionEl) return;
    const action = actionEl.dataset.action;
    if (action === "close-modal") {
      event.preventDefault();
      if ($("#login-dialog-body")) loginStop();
      requestClose();
      return;
    }
    if (action === "reload-detail") {
      event.preventDefault();
      if (actionEl.dataset.id) await loadDetail(actionEl.dataset.id);
      return;
    }
    // All remaining actions are button-like and should not navigate.
    event.preventDefault();
    try {
      switch (action) {
        case "ai-chip": {
          const href = actionEl.dataset.href;
          if (href) location.hash = href;
          else if (STATE.route.view === "overview") $("#attention-inbox")?.scrollIntoView({ behavior: "smooth", block: "start" });
          else location.hash = "#/overview";
          break;
        }
        case "ai-rewrite": openRewriteDialog(actionEl.dataset.id); break;
        case "new-project": openNewProjectModal(); break;
        case 'seek-visual':
        case 'seek-cut': {
          const video = document.querySelector('.viewer-card video');
          if (!video) { toast('请先打开成片预览。','info'); break; }
          const start = Number(actionEl.dataset.time);
          video.currentTime = start + (actionEl.dataset.end ? Math.min(0.08,(Number(actionEl.dataset.end)-start)/2) : 0.08);
          video.scrollIntoView({block:'center'});
          video.focus({preventScroll:true});
          break;
        }
        case "edit-script": await openScriptEditor(actionEl.dataset.id); break;
        case "sample-run": {
          const providers = STATE.summary?.providers;
          if (providers && (providers.ai !== "builtin" || ["openai","cli"].includes(providers.tts))) {
            confirmDialog({title:"使用当前服务制作示例？",lead:providerSummary(),note:"制作会使用当前配音与预审服务，可能计费。不会自动提交。",confirmLabel:"制作示例",onConfirm:openSampleModal});
          } else openSampleModal();
          break;
        }
        case "show-help": openHelpModal(actionEl.dataset.help || "quick-start"); break;
        case "health-details": openHealthModal(); break;
        case "install-ffmpeg": installFfmpeg(actionEl); break;
        case "add-account": openAccountModal(); break;
        case "sync-douyin-account": await syncDouyinAccount(); break;
        case "edit-profile": editProfile(actionEl.dataset.id); break;
        case "remove-account": removeAccount(actionEl.dataset.id); break;
        case "set-tikhub-op": switchTikhubOp(actionEl.dataset.op); break;
        case "tikhub-query": await runTikhubQuery(); break;
        case "clear-tikhub-cache": clearTikhubCache(); break;
        case "own-video": openTikhubVideo(actionEl.dataset.id); break;
        case "refresh": await refreshAll(true); break;
        case 'search-library':
          STATE.knowledgeQuery = STATE.searches.assets.trim().slice(0,300);
          STATE.knowledgeProject = STATE.assetScopeFilter || '';
          STATE.knowledgeResult = STATE.knowledgeError = null;
          location.hash = '#/knowledge';
          if (STATE.knowledgeQuery) await runKnowledgeSearch();
          break;
        case "reset-projects": STATE.projectAccount = STATE.searches.projects = ''; STATE.projectFilter = 'all'; render(); $('#find-field')?.focus(); break;
        case "filter-content-kind": STATE.contentKindFilter = actionEl.dataset.kind || "all"; render(); break;
        case "reset-content": STATE.contentKindFilter = "all"; STATE.searches.projects = ""; render(); $("#find-field")?.focus(); break;
        case "filter-projects": STATE.projectFilter = actionEl.dataset.filter || "all"; render(); break;
        case "filter-assets": STATE.assetFilter = actionEl.dataset.filter || "all"; render(); break;
        case "edit-asset-scope": openAssetScopeModal(actionEl.dataset.id); break;
        case "filter-assets-for-project": filterAssetsForProject(actionEl.dataset.id); break;
        case "knowledge-for-project": openKnowledgeForProject(actionEl.dataset.id); break;
        case "new-knowledge": openKnowledgeModal(""); break;
        case "edit-knowledge": openKnowledgeModal(actionEl.dataset.id); break;
        case "delete-knowledge": deleteKnowledge(actionEl.dataset.id); break;
        case "knowledge-search": await runKnowledgeSearch(); break;
        case "copy-knowledge-context": await copyKnowledgeContext(); break;
        case "open-knowledge-asset": openKnowledgeAssetModal(actionEl.dataset.id); break;
        case "toggle-asset-form": STATE.showAssetForm = !STATE.showAssetForm; render(); break;
        case "generate-script": onGenerateClick(actionEl.dataset.id); break;
        case "produce-project": onProduceClick(actionEl.dataset.id, actionEl.dataset.force === "true"); break;
        case 'recut': await recutPreview(actionEl); break;
        case "production-voice-start": await startProductionVoice(actionEl.dataset.project, Number(actionEl.dataset.index)); break;
        case "production-voice-choice": await productionVoiceDecision(actionEl); break;
        case "production-voice-advance": await productionVoiceAdvance(actionEl.dataset.job); break;
        case "run-ai-review": await runAiReviewFor(actionEl.dataset.id); break;
        case "approve-review": openHumanReviewDialog(actionEl.dataset.id, "approved"); break;
        case "reject-review": openHumanReviewDialog(actionEl.dataset.id, "rejected"); break;
        case "preview-publish": await previewPublicationFor(actionEl.dataset.id); break;
        case "download-video": {
          const saved = await window.__TAURI__.core.invoke("save_project_file", { projectId: actionEl.dataset.id, kind: "video" });
          if (saved) toast(`成片已保存到 ${saved}`, "success");
          break;
        }
        case "choose-workspace": await window.__TAURI__.core.invoke("choose_workspace"); break;
        case "dry-run-publish": await dryRunPublication(actionEl.dataset.id); break;
        case "real-publish": openRealPublish(actionEl.dataset.id); break;
        case "remove-asset": await removeAsset(actionEl.dataset.id, actionEl); break;
        case "trash-project": await trashProject(actionEl.dataset.id); break;
        case "restore-project": await restoreProject(actionEl.dataset.id); break;
        case "purge-project": purgeProject(actionEl.dataset.id); break;
        default: break;
      }
    } catch (error) {
      toast(error.message || String(error), "error");
    }
  }

  async function onDocumentSubmit(event) {
    if (event.target?.id === "image-text-form") {
      event.preventDefault();
      const form = event.target;
      try {
        const result = await api("/api/content/actions", { method: "POST", body: { kind: "image_text", action: "create", input: { id: form.dataset.id || undefined, title: form.elements.title.value, body: form.elements.body.value } } });
        const savedId = result.result?.id || result.project_id;
        toast("图文稿已保存", "success");
        if (savedId) location.hash = `#/image-text/${encodeURIComponent(savedId)}`;
        await refreshContentProjects(); render();
      } catch (error) { const status = $("#image-text-result"); if (status) status.textContent = error.message || String(error); }
    } else if (event.target?.id === "new-project-form") {
      event.preventDefault();
      await submitNewProject();
    } else if (event.target?.id === "asset-form") {
      event.preventDefault();
      await submitAssetForm();
    }
  }

  function onDocumentChange(event) {
    const target = event.target;
    if (target?.id === "project-account") {
      STATE.projectAccount = target.value;
      STATE.projectFilter = "all";
      render();
      return;
    }
    if (target?.id === "asset-scope-filter") {
      STATE.assetScopeFilter = target.value || "";
      STATE.assetFilter = "all";
      render();
      return;
    }
    if (target?.id === "knowledge-project") {
      STATE.knowledgeProject = target.value || "";
      STATE.knowledgeResult = null;
      STATE.knowledgeError = null;
      render();
      return;
    }
    if (target?.id === "knowledge-query") {
      STATE.knowledgeQuery = target.value || "";
      return;
    }
    if (target?.id === "asset-scope" || target?.id === "asset-scope-modal-scope" || target?.id === "kb-scope") {
      renderScopeTargets(target.id.replace(/-scope$/, ""), []);
      return;
    }
    if (event.target?.name === "visibility") {
      const selected = event.target.value;
      STATE.previewVisibility = selected;
      if (STATE.preflight) {
        STATE.preflight = null;
        $$(".preview-sheet").forEach(el => el.remove());
        toast("可见范围已更改，请重新生成发布预审。", "info");
      }
      $$(".vis-option").forEach((label) => {
        const input = $("input[type=radio]", label);
        label.classList.toggle("is-selected", Boolean(input?.checked));
      });
    }
  }

  // Poll read-only snapshots while a delegated project is open. Never run
  // another worker or replace a form/video that the operator is using.
  let watchingProjects = false;
  async function pollManagedProjects() {
    const route = STATE.route;
    const detailPage = route.view === 'project';
    const version = coreGeneration, detailVersion = detailGeneration;
    const idle = () => STATE.route === route && version === coreGeneration && detailVersion === detailGeneration &&
      !document.hidden && !document.fullscreenElement && !(detailPage && STATE.detailLoading) && !STATE.working.size && !teamUI.busy &&
      !$('#modal-root')?.childElementCount && !$('#refresh-btn.is-spinning') &&
      !document.activeElement?.matches('input,textarea,select,[contenteditable]') &&
      !$$('#view-root video, #view-root audio').some(media => !media.paused || media.seeking || media === document.pictureInPictureElement);
    if (watchingProjects || !STATE.summary || !idle()) return;
    if (detailPage) {
      const project = STATE.detail?.project;
      if (!project || project.id !== route.id || !managedProject(project)) return;
    } else if (!['overview','projects'].includes(route.view) || !STATE.mandates.some(m=>['active','paused'].includes(m.status) && (m.spec?.auto_produce || ['full','video','auto'].includes(m.spec?.approval)))) return;
    watchingProjects = true;
    try {
      const signal = AbortSignal.timeout(12000);
      const [orders,data,pubs] = await Promise.all([
        api('/api/mandates',{signal}),
        api(detailPage ? `/api/projects/${encodeURIComponent(route.id)}` : '/api/projects',{signal}),
        detailPage ? null : api('/api/publications',{signal}),
      ]);
      if (!idle()) return;
      const projects = detailPage ? STATE.projects.map(p=>p.id === route.id ? data.project : p) : data.projects;
      const publications = detailPage ? [...STATE.publications.filter(p=>p.project_id !== route.id),...data.publications] : pubs.publications;
      const mandates = orders.mandates;
      const same = (a,b) => JSON.stringify(a) === JSON.stringify(b);
      if (detailPage ? (data.revision === STATE.detail.revision && same(data.publications,STATE.detail.publications) && same(mandates,STATE.mandates)) :
          (same(projects,STATE.projects) && same(publications,STATE.publications) && same(mandates,STATE.mandates))) return;
      const old = STATE.detail?.project;
      const open = new Set($$('#view-root details[open]').map(el=>el.className));
      STATE.mandates = mandates;
      STATE.projects = projects;
      STATE.publications = publications;
      if (detailPage) {
        STATE.detail = data;
        STATE.preflight = null;
        loadTeam(route.id,data.revision);
        if (old.artifacts.video && data.project.artifacts.video && old.fingerprints?.render === data.project.fingerprints?.render) {
          const template = document.createElement('template');
          template.innerHTML = renderDetail();
          for (const selector of ['.detail-topline','.detail-info','.detail-lower']) {
            const fresh = $(selector,template.content);
            if (fresh) $(selector)?.replaceWith(fresh);
          }
        } else render();
        for (const el of $$('#view-root details')) if (open.has(el.className)) el.open = true;
      } else render();
    } catch (_) { /* Keep the last usable snapshot until the next poll. */ }
    finally { watchingProjects = false; }
  }

  // Global, lightweight liveness poll: keeps the top-bar AI indicator truthful
  // on every screen and notices when a background worker stops or finishes.
  let activityPolling = false;
  let lastActivityPollAt = 0;
  async function pollMandateActivity() {
    if (activityPolling || !STATE.summary || document.hidden) return;
    if (watchingProjects || STATE.route.view === "mandates") return; // those screens have their own watcher
    activityPolling = true;
    lastActivityPollAt = Date.now();
    try {
      const before = new Set((STATE.mandates || []).filter((m) => m.activity?.running).map((m) => m.id));
      const { mandates } = await api("/api/mandates", { signal: AbortSignal.timeout(10000) });
      STATE.mandates = mandates;
      const after = new Set(mandates.filter((m) => m.activity?.running).map((m) => m.id));
      const finished = [...before].filter((id) => !after.has(id));
      const started = [...after].filter((id) => !before.has(id));
      updateActivityChip();
      if (finished.length || started.length) {
        try { await loadCore(); } catch (_) {}
        if (finished.length) toast("AI 已完成这一步或停了下来。请查看最新状态，确认下一步。", "info", "AI 处理状态有更新");
        if (STATE.route.view === "overview" || STATE.route.view === "projects") render();
        else if (STATE.route.view === "project" && STATE.detail?.project && !STATE.working.size) await loadDetail(STATE.route.id, { silent: true });
      }
    } catch (_) { /* keep the last known state */ }
    finally { activityPolling = false; }
  }

  async function init() {
    function preserveInput(event) {
      if (event.target.id === "find-field") {
        STATE.searches[STATE.route.view] = event.target.value;
        applyFind();
      } else if (event.target.id === "knowledge-query") {
        STATE.knowledgeQuery = event.target.value;
      } else if (event.target.closest("#asset-form")) {
        STATE.assetDraft = {values:Object.fromEntries($$("#asset-form input[id], #asset-form select[id]").map(el=>[el.id,el.value])),ids:readScopeSelection("asset").scope_ids,advanced:$("#asset-form details").open};
      }
    }
    document.addEventListener("input", preserveInput);
    document.addEventListener("change", preserveInput);
    window.addEventListener("beforeunload", event => {
      if ($('.modal-panel[data-dirty="true"]')) { event.preventDefault(); event.returnValue = ""; }
    });
    document.addEventListener("keydown", event => {
      if (event.key === "Enter" && !event.isComposing && event.target.id === "knowledge-query") runKnowledgeSearch();
    });
    bindShell();
    setInterval(pollManagedProjects, 5000);
    setInterval(pollMandateActivity, 5000);
    setInterval(tickActivityClock, 1000);
    // Paint the branded loading state before waiting for IPC. Previously the
    // empty main area stayed blank until all seven workspace requests settled.
    render();
    try {
      await loadCore();
    } catch (_) {
      // loadCore recorded the error; the next render displays the retry card.
    }
    await onRoute();
  }

  // Desktop replacements for browser-only navigation: `target="_blank"`
  // links open in the system browser, artifact links open with the OS default
  // app, and `/api/.../files/...` downloads go through the save dialog.
  document.addEventListener("click", (event) => {
    const link = event.target?.closest?.("a");
    if (!link) return;
    const href = link.getAttribute("href") || "";
    if (/^https?:\/\//i.test(href)) {
      event.preventDefault();
      event.stopPropagation();
      window.__TAURI__?.core?.invoke("open_external", { url: link.href })
        .catch((error) => toast(error?.message || String(error), "error"));
      return;
    }
    const match = href.match(/^\/api\/projects\/([^/?#]+)\/files\/([^/?#]+)/);
    if (!match) return;
    event.preventDefault();
    event.stopPropagation();
    const projectId = decodeURIComponent(match[1]);
    const kind = decodeURIComponent(match[2]);
    const request = link.hasAttribute("download")
      ? window.__TAURI__.core.invoke("save_project_file", { projectId, kind })
          .then((saved) => { if (saved) toast(`已保存到 ${saved}`, "success"); })
      : window.__TAURI__.core.invoke("open_project_file", { projectId, kind });
    request.catch((error) => toast(error?.message || String(error), "error"));
  }, true);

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

  function legacyBlockReason(m) {
    return STATE.summary?.providers?.missing_voice_key ? '当前未检测到 OpenAI 配音密钥。请在设置中补齐密钥或换用系统配音，试听成功后继续运营。' : m.gate?.message || '旧方案自动制作未完成。请检查配音、模型余额和网络，处理后继续运营。';
  }
  // Shared with the project screen. The caller confirms the exact action first.
  async function managedAction(id, action, body) {
    const { mandate } = await api(`/api/mandates/${encodeURIComponent(id)}/${encodeURIComponent(action)}`, { method: 'POST', body });
    STATE.mandates = [mandate, ...STATE.mandates.filter(item => item.id !== mandate.id)];
    try {
      await loadCore();
      if (STATE.route.view === 'project') await loadDetail(STATE.route.id, { silent: true });
    } catch (error) {
      toast(`操作已保存，请刷新查看最新进度。${error.message}`, 'warning');
    }
    render();
    return mandate;
  }

  // Included inside the workbench IIFE. Keep drafts in memory, scoped to their account or project.
  const renderMandates = (() => {
    const drafts = new Map();
    const metrics = { followers: "粉丝数", views: "作品播放量", custom: "自定义指标" };
    const counts = { views: "播放", likes: "点赞", comments: "评论", follows: "涨粉" };
    const statuses = { pending: "待确认", active: "执行中", paused: "已暂停", stopped: "已停止", completed: "已达成", expired: "已到期" };
    const live = m => ["active", "paused", "pending"].includes(m.status);
    const num = n => Number(n).toLocaleString("zh-CN", { maximumFractionDigits: 2 });
    const ownCost = "每天从抖音读取自己的近期作品与互动，不需要 TikHub。官方未返回的播放量与涨粉留空。";
    const syncCost = "可选的 TikHub 外部对标：仅查询公开热榜与指定的外部账号（每天最多 3 次），按服务商规则计费。自己的作品不走这里。";
    const productionCost = "自动生成脚本、配音和成片并预审。模型、配音和重试可能分别计费。";
    const imageNote = '只自动使用本地可用、带“允许托管使用”标签的匹配图片。没有匹配时使用主题背景。';
    const modes = {
      video: ['审批成片（默认）', '小芽先制作。每条成片经你通过后，自动投稿到抖音。'],
      full: ['审批素材和成片', '先由你确认素材，再制作成片。成片经你通过后，自动投稿到抖音。'],
      auto: ['全自动 · 仅限低风险', '预审为低风险时，无需逐条确认，直接自动投稿到抖音。'],
      legacy: ['只建草稿', '仅创建项目草稿，由你决定何时制作和投稿。'],
    };
    const scopes = { private:'仅自己可见', friends:'好友可见', public:'公开' };
    const modeOf = s => Object.hasOwn(modes, s.approval) ? s.approval : 'legacy';
    const managed = s => modeOf(s) !== 'legacy';
    const modeTitle = s => !managed(s) && s.auto_produce ? '自动制作，手动投稿' : modes[modeOf(s)][0].replace('（默认）','');
    const scopeTitle = s => scopes[s.visibility || 'private'] || '可见范围未知';
    const modeDetail = s => !managed(s) && s.auto_produce ? '沿用原委托权限，自动制作成片，不会自动投稿。' : modes[modeOf(s)][1];
    const remoteNote = () => STATE.summary?.workspace?.remote_publish_allowed ? '' : '工作台尚未开启真实发布，任务会在投稿时暂停。';
    const retryNeeded = m => m.gate?.kind === 'blocked' || (m.spec.auto_produce && !!m.error && (m.status === 'paused' || !managed(m.spec)));
    const gateTitle = m => retryNeeded(m) ? '需要处理' : m.gate?.rejected ? '已退回 · 等你修改' : ({materials:'等你确认素材', video:'等你审核成片'})[m.gate?.kind];
    // `activity` is reported only while this process is actually executing the
    // worker. Everything else is idle and says who needs to act next.
    const isLiveRun = m => Boolean(m.activity && m.activity.running);
    const statusText = m => {
      if (m.status === 'pending') return statuses.pending;
      if (!live(m)) return statuses[m.status];
      if (retryNeeded(m)) return '需要处理';
      if (m.status === 'paused') return '已暂停';
      if (gateTitle(m)) return gateTitle(m);
      if (m.status === 'active') {
        if (isLiveRun(m)) return 'AI 正在处理';
        const today = m.days.find(d => d.date === localDay());
        if (!today) return '待命 · 等今日计划';
        if (!today.finished) return '已停下 · 等你继续';
        return '今日已完成';
      }
      return statuses[m.status];
    };
    const quotaNote = cap => `该账号当天的委托真实提交共用额度，当前上限 ${num(cap)} 次。预演不计，失败或结果未知也占名额。条数上限不限制费用金额。`;
    const pauseNote = "暂停或结束后，不再新建项目或发起提交，已开始的操作不会撤销。";
    const planner = a => a.provider === "offline" ? "离线规则 · 不调用语言模型" : `模型 · ${a.provider}`;
    const scopeNote = a => `每日规划检索全局及本账号资料，参考本委托近期作品与复盘。${a.provider === "offline" ? "按离线规则选题，不自动采用热榜。" : "这些内容与已启用的同步线索会交给所选模型，规划和重试可能计费。"}`;
    let selection = "", editing = "", busy = false;
    let timer;

    function localDay(offset = 0) {
      const d = new Date();
      d.setDate(d.getDate() + offset);
      return [d.getFullYear(), String(d.getMonth() + 1).padStart(2, "0"), String(d.getDate()).padStart(2, "0")].join("-");
    }

    function action(key, label, style = "secondary", glyph = "", project = "") {
      return `<button type="button" class="btn btn-sm btn-${style}" data-mandate-action="${key}" data-project="${esc(project)}" ${busy ? "disabled" : ""}>${glyph ? icon(glyph) : ""}${label}</button>`;
    }

    function field(label, control) {
      return `<label class="field"><span class="field-label">${esc(label)}</span>${control}</label>`;
    }

    function input(name, value, attrs, placeholder = "") {
      return `<input name="${name}" class="text-input" value="${esc(value)}" placeholder="${esc(placeholder)}" ${attrs}>`;
    }

    function number(name, value, attrs = "", placeholder = "") {
      return input(name, value, `type="number" min="0" step="1" max="9007199254740991" ${attrs}`, placeholder);
    }

    function select(name, items, selected) {
      return `<span class="select-wrap md-select"><select class="select-input" name="${name}" required>${items.map(([key, text]) => `<option value="${esc(key)}" ${key === selected ? "selected" : ""}>${esc(text)}</option>`).join("")}</select>${icon("chevron-down", "select-chevron")}</span>`;
    }

    function check(name, checked, title, text) {
      return `<label class="md-check"><input type="checkbox" name="${name}" ${checked ? "checked" : ""}><span><strong>${title}</strong><small>${text}</small></span></label>`;
    }

    function editor(account, m) {
      const data = drafts.get(selection) || m?.spec || { metric: 'followers', daily_cap: 1, deadline: localDay(29), approval: 'video', visibility: 'private' };
      const originalProduction = m && !managed(m.spec) && m.spec.auto_produce;
      const originalMode = managed(data) ? data : { ...data, auto_produce:!!originalProduction };
      const views = data.metric === "views";
      const editorial = editorialFor(account);
      const hasRules = editorial.positioning || editorial.directions.length || editorial.promo;
      const ruleFields = `<fieldset class="ff-editorial"><legend>账号创作定位 <span>决定每天的 AI 选题</span></legend><p class="field-hint">${hasRules ? `当前允许：${editorial.directions.map(k => esc(EDITORIAL_DIRECTIONS.find(d => d[0] === k)?.[1] || k)).join("、")}${editorial.promo ? " · 片尾加“本视频有小芽APP自动制作发出”" : ""}。` : "尚未给这个账号设置 AI 定位，规划仍会沿用通用模板。"} <a class="md-link" href="#/accounts">去抖音账号设置</a></p></fieldset>`;
      const evaluation = "离线评估使用本地规则。启用模型时，每次评估会发送目标、定位与指标，可能计费。";
      return `<form class="panel md-editor" data-mandate-form="evaluate" data-key="${esc(selection)}" data-id="${esc(m?.id)}" data-revision="${esc(data.revision ?? m?.revision)}" data-account="${esc(account)}">
        <div class="panel-head"><div><div class="panel-kicker">01 / 设定目标</div><h2 class="panel-title">${m ? "调整委托" : "你希望这个账号实现什么？"}</h2></div></div>
        <fieldset class="md-fields" ${busy ? "disabled" : ""}>
          <div class="form-stack">
            ${field("委托目标", input("goal", data.goal, 'maxlength="300" required', "例如：30 天涨粉 1W"))}
            <div class="field-grid">
              ${field("衡量指标", select("metric", Object.entries(metrics), data.metric))}
              ${field("目标增量", input("target", data.target, 'type="number" min="1" step="1" max="9007199254740991" required', "1W 或 1 万会自动填入 10000"))}
              <label class="field" data-baseline ${views ? "hidden" : ""}><span class="field-label">${data.metric === "followers" ? "当前粉丝数" : "指标初始值"}</span>${number("baseline", data.baseline, views ? "disabled" : "required", "填写实际数值")}</label>
              ${field("近期日均增量（选填）", input("recent_daily", data.recent_daily, 'type="number" step="any"', "用于判断目标难度"))}
              ${field("截止日期", input("deadline", data.deadline, `type="date" min="${localDay()}" max="${localDay(364)}" required`))}
              ${field("每日制作与发布上限（1–10 条）", input("daily_cap", data.daily_cap, 'type="number" min="1" max="10" step="1" required'))}
            </div>
            <p class="md-muted" data-quota ${managed(data) ? '' : 'hidden'}>${quotaNote(data.daily_cap || 1)}</p>
          </div>
          <div class="form-stack">
            ${ruleFields}
            ${field("本次委托补充要求（选填）", `<textarea class="text-area" name="brief" maxlength="1000" rows="3" placeholder="热点线索、这一期重点或需要避开的内容…">${esc(data.brief)}</textarea>`)}
            <div class="md-authority">
              ${field('需要我审批什么？', select('approval', Object.entries(modes).map(([key,[label]]) => [key, key === 'legacy' && originalProduction ? '保留原权限 · 自动制作，手动投稿' : label]), modeOf(data)))}
              <div data-visibility ${managed(data) ? '' : 'hidden'}>${field('投稿后谁能看？', select('visibility', Object.entries(scopes), data.visibility || 'private'))}</div>
              <p class="md-mode-note" data-approval-note aria-live="polite">${modeDetail(originalMode)}</p>
              <p class="md-muted" data-managed-note ${managed(data) ? '' : 'hidden'}>${imageNote}${productionCost}${remoteNote()}</p>
            </div>
            ${check("track_own", data.track_own !== false, "读取我的抖音数据", ownCost)}
            ${check("track_tikhub", data.track_tikhub, "额外查询 TikHub 外部对标（可选）", syncCost)}
            <div data-sync ${data.track_tikhub ? "" : "hidden"}>${field("外部对标账号的 sec_user_id（不是自己的账号）", input("sec_user_id", data.sec_user_id, data.track_tikhub ? "required" : "disabled", "请核对外部账号后填写；自己的数据无需填写"))}</div>
            <p class="form-note">${icon("shield")}评估只生成方案。核对账号、审批方式和每日上限后，再决定是否启动。</p>
          </div>
        </fieldset>
        <div class="panel-foot"><span>${evaluation} <a class="md-link" href="#/settings/channels">模型渠道设置</a></span><div class="md-actions">${m ? action("cancel", "返回原方案") : ""}<button class="btn btn-primary" type="submit" ${busy ? "disabled" : ""}>${m ? "重新评估" : "评估目标"}${icon("arrow-right")}</button></div></div>
      </form>`;
    }

    function assessment(m) {
      const a = m.assessment;
      const p = m.previous;
      return `<div class="md-assessment">
        ${p ? `<div class="md-muted">上次方案 · ${esc(metrics[p.metric])} +${num(p.target)}，截至 ${esc(p.deadline)}，每天上限 ${num(p.daily_cap)} 条<br>所需日均增量 ${num(p.required_daily)} → ${num(a.required_daily)}　${esc(p.risk)} → ${esc(a.risk)}</div>` : ""}
        <div class="md-row"><strong>${esc(a.risk)}</strong><span class="md-muted">${esc(m.evaluated_on)} · ${a.provider === "offline" ? "离线评估 · 本地规则" : esc(planner(a))} · 当时日均需 ${num(a.required_daily)}</span></div>
        <p>${esc(a.reason)}</p><p><b>建议</b>　${esc(a.suggestion)}</p>
        <p><b>策略</b>　${esc(a.strategy)}</p>
        ${a.topics?.length ? `<ul class="md-topics">${a.topics.map(topic => `<li>${esc(topic)}</li>`).join("")}</ul>` : ""}
        <p class="md-muted">目标达成受实际表现影响，评估仅供参考。</p>
      </div>`;
    }

    function dailyState(m, day) {
      if (retryNeeded(m)) return '等待处理后继续运营';
      if (m.status === "paused") return "已暂停";
      if (gateTitle(m)) return gateTitle(m);
      if (!day) return "等待安排";
      if (day.error) return "需要处理";
      if (day.finished) {
        if (managed(m.spec)) return '今日计划已完成，请核对投稿记录';
        if (!m.spec.auto_produce) return "草稿已就绪";
        const incomplete = day.production_started.some(id => !day.production_completed?.includes(id) && !projectById(id)?.qa?.passed);
        return incomplete ? "请核对未确认完成的制作" : "自动制作已完成";
      }
      if (!isLiveRun(m)) {
        return day.production_started.length
          ? `AI 已停下 · 已尝试 ${day.production_started.length}/${day.topics.length} 条，等你继续`
          : "AI 已停下 · 等你继续今日计划";
      }
      const liveLabel = m.activity?.label || "";
      if (liveLabel) return `AI 正在${liveLabel}`;
      if (day.production_started.length) return `自动制作 · 已尝试 ${day.production_started.length}/${day.topics.length} 条`;
      if (day.topics.length) return `创建项目 ${day.projects.length}/${day.topics.length}`;
      if (day.planning_started) return "已请求模型规划";
      return day.sync_started ? "同步数据与整理资料" : "整理资料与近期表现";
    }

    function gatePanel(m) {
      if (!live(m) || m.status === 'pending' || !gateTitle(m)) return '';
      const retry = retryNeeded(m);
      const rejected = Boolean(m.gate?.rejected);
      const id = m.gate?.project_id || m.current_project || m.days.at(-1)?.projects?.at(-1);
      const details = retry && !managed(m.spec) ? legacyBlockReason(m) : m.gate?.message || m.error || (retry ? '处理问题后从暂停处继续。' : '请在项目里查看内容并审批。');
      const destination = retry ? '查看项目' : rejected ? '去修改脚本与分镜' : m.gate?.kind === 'materials' ? '去审批素材' : '去审批成片';
      const extra = rejected
        ? (/AI 已停下/.test(details) ? '' : '<p>AI 已停下，不会自行改稿，也不会继续投稿。改好并保存后，回到项目页点「重新交给托管」，AI 才会重新制作与预审。</p>')
        : retry ? '<p>已生成的稿件会保留。请先解决问题，再继续运营。重试可能再次计费。</p>' : m.status === 'paused' ? '<p>请先恢复委托，再进入项目审批。</p>' : '';
      return `<div class="md-gate" role="status" data-gate="${retry ? 'blocked' : rejected ? 'rejected' : esc(m.gate.kind)}">
        <div><strong>${esc(gateTitle(m))}</strong><p>${esc(details)}</p>
        ${extra}</div>
        <div class="md-actions">${retry ? '<a class="md-link" href="#/settings">检查设置</a>' : ''}
        ${id && (retry || m.status === 'active') ? `<a class="btn btn-sm btn-${retry ? 'secondary':'primary'}" data-gate-project href="#/projects/${encodeURIComponent(id)}">${destination}${icon('arrow-right')}</a>` : ''}
        ${retry ? action('retry', '继续运营', 'primary', 'play') : ''}</div></div>`;
    }

    function mandateCard(m) {
      const { spec: s, assessment: a, status } = m;
      const pending = status === "pending", active = status === "active";
      const running = isLiveRun(m);
      const today = m.days.find(day => day.date === localDay());
      const remaining = Math.max(0, s.baseline + s.target - m.current);
      const days = Math.max(0, 1 + (Date.parse(s.deadline) - Date.parse(localDay())) / 86400000);
      const pace = live(m) && days ? remaining / days : null;
      const stale = pending && m.evaluated_on !== localDay();
      const blocked = today?.planning_started && !today.topics.length && today.error;
      const dailyAction = today?.finished || blocked || !days || gateTitle(m) || managed(s) || running ? "" : action("run", today ? (today.topics?.length || today.production_started?.length ? "继续今日计划" : "执行今日计划") : "执行今日计划", "primary", "play");
      const canRestart = !live(m) && accountById(s.account_id) && !STATE.mandates.some(item => live(item) && item.spec.account_id === s.account_id);
      const gained = m.current - s.baseline;
      const percent = Math.max(0, Math.min(100, Math.floor(gained * 100 / s.target)));
      const todayFinished = Boolean(active && today?.finished && !gateTitle(m));
      const stateStyle = status === 'completed' || (active && running && !gateTitle(m)) || todayFinished ? 'ready' : live(m) ? 'warning' : 'unknown';
      const policy = managed(s) ? `${modeTitle(s)} · 真实自动投稿 · ${scopeTitle(s)}` : `${modeTitle(s)} · 不自动投稿`;
      return `<section class="panel md-card">
        <div class="panel-head"><div><div class="panel-kicker">${pending ? '02 / 评估与确认' : '委托进度'}</div><h2 class="panel-title">${esc(s.goal)}</h2><p class="panel-sub">${esc(accountName(s.account_id))} · 截至 ${esc(s.deadline)} · ${s.track_own !== false ? '读取我的作品' : '手动记录'}${s.track_tikhub ? ' + TikHub 外部对标' : ''}</p>
          ${editorialFor(s.account_id).directions.length ? `<p class="md-muted">创作定位：${editorialFor(s.account_id).directions.map(k => esc(EDITORIAL_DIRECTIONS.find(d => d[0] === k)?.[1] || k)).join('、')}${editorialFor(s.account_id).promo ? ' · 片尾宣传语' : ''}</p>` : ''}</div><span class="status-badge status-${stateStyle}">${esc(statusText(m))}</span></div>
        <div class="panel-body">
          <div class="md-policy"><strong>${esc(policy)}</strong>${live(m) && managed(s) ? `<p>${modeDetail(s)}${remoteNote()}</p>` : ''}</div>
          ${gatePanel(m)}
          <dl class="md-stats">
            <div><dt>${metrics[s.metric]} · 目标增量</dt><dd>+${num(s.target)}</dd></div>
            <div><dt>${pending ? "起始值" : "当前值"}</dt><dd>${num(pending ? s.baseline : m.current)}</dd></div>
            <div><dt>${pace == null ? "距目标还差" : `日均还需 · 含今天 ${days} 天`}</dt><dd>${pace == null ? num(remaining) : pace > 0 && pace < 0.01 ? "&lt;0.01" : num(pace)}</dd></div>
            <div><dt>每日计划 / 制作与发布上限</dt><dd>${num(a.daily_count)} / ${num(s.daily_cap)} 条</dd></div>
          </dl>
          ${pending ? assessment(m) : `<div class="md-progress"><div class="md-row"><span>起始 ${num(s.baseline)} · 净增 ${num(gained)} · 还差 ${num(remaining)}</span><strong>${percent}%</strong></div><progress aria-label="目标完成度" max="100" value="${percent}"></progress></div>`}
          ${active || status === "paused" ? `<div class="md-row md-today${running ? " is-running" : ""}" role="status"><strong>${running ? `<span class="spinner cp-spinner" aria-hidden="true"></span>` : ""}今日 · ${esc(days ? dailyState(m, today) : "已过截止日")}</strong><span>${running ? `已用时 ${esc(elapsedSince(m.activity.since))} · ` : ""}${esc(planner(a))}</span></div>` : ""}
          ${pending ? "" : `<details class="md-details"><summary>查看评估与策略</summary>${assessment(m)}</details>`}
          <details class="md-details"><summary>资料范围、费用与发布规则</summary><p class="md-muted">${scopeNote(a)}${managed(s) ? imageNote : ''}${s.track_own !== false ? ownCost : ""}${s.track_tikhub ? syncCost : ""}${s.auto_produce ? productionCost : ""}${quotaNote(s.daily_cap)}${pauseNote}</p></details>
          ${stale ? `<p class="form-alert">评估已跨日，请修改目标并重新评估。</p>` : ""}
          ${m.error && (!live(m) || !gateTitle(m) || (m.gate?.message && m.gate.message !== m.error)) ? `<p class="form-alert">${esc(m.error)}</p>` : ""}
        </div>
        ${live(m) ? `<div class="panel-foot"><span>${pending ? (managed(s) ? '确认授权后，首日计划即可开始。' : '确认后即安排首日计划。') : active ? (running ? 'AI 正在处理，进度会自动更新。' : m.gate ? '工作台运行时按本机日期每日执行。' : 'AI 当前没有在运行；需要继续时点「继续今日计划」。') : '恢复后继续每日计划。'}${pending ? '' : pauseNote}</span><div class="md-actions">
          ${action("stop", "停止委托", "ghost")}
          ${pending ? action('edit', '修改方案', 'secondary', 'pen') + (stale ? '' : action('confirm', managed(s) ? '核对投稿授权' : '确认委托', 'primary', 'check')) : `${active ? action('pause', '暂停') + dailyAction : retryNeeded(m) ? '' : action('resume', '恢复执行', 'primary', 'play')}${action('record', '记录数据与热点', active && !gateTitle(m) ? 'primary' : 'secondary', 'plus')}`}
        </div></div>` : canRestart ? `<div class="panel-foot"><span>本次委托已结束，记录保留在这里。</span>${action("new", "为该账号设定新目标", "primary", "plus")}</div>` : ""}
      </section>`;
    }

    function projectLink(id) {
      const p = projectById(id);
      const trashed = (STATE.trash || []).find(item => item.id === id);
      return p ? `<a class="md-link" href="#/projects/${esc(encodeURIComponent(id))}">${esc(projectTitle(p))}${icon("arrow-up-right", "icon-sm")}</a>` : trashed ? `<a class="md-link" href="#/trash">${esc(projectTitle(trashed))} · 已移入回收站</a>` : `<span>${esc(id)}</span>`;
    }

    function dayPlan(day, canRecord) {
      return `<div class="md-plan">
        ${day.summary ? `<p>${esc(day.summary)}</p>` : ""}
        ${day.error ? `<p class="form-alert">${esc(day.error)}</p>` : ""}
        ${day.topics?.length ? `<ul class="md-topics">${day.topics.map(t => `<li>${esc(t)}</li>`).join("")}</ul>` : ""}
        ${(day.projects || []).map(id => {
          const project = projectById(id);
          const trashed = (STATE.trash || []).some(item => item.id === id);
          return `<div class="md-project">${projectLink(id)}<div class="md-actions"><span class="md-muted">${project ? esc(flowLabel(project)) : trashed ? "已移入回收站" : "项目未找到"}</span>${canRecord && project ? action("record", "记录表现", "secondary", "pen", id) : ""}</div></div>`;
        }).join("")}
        ${day.sources?.length ? `<p class="md-muted">参考来源 · ${esc(day.sources.join(" · "))}</p>` : ""}
        ${day.signals?.length ? `<details class="md-details"><summary>当日热点与近期作品 · ${day.signals.length} 条线索</summary><ul class="md-topics">${day.signals.map(s=>`<li>${esc(s)}</li>`).join("")}</ul></details>` : ""}
      </div>`;
    }

    function review(r, metric) {
      const values = Object.entries(counts).filter(([key]) => r[key] != null).map(([key, label]) => `${label} ${num(r[key])}`);
      if (r.current != null) values.unshift(`${metrics[metric]} ${num(r.current)}`);
      return `<article class="md-review">
        <strong>${r.project_id ? projectLink(r.project_id) : "账号复盘"}</strong>
        ${values.length ? `<p class="md-muted">${values.join("　")}</p>` : ""}
        ${r.trend ? `<p>热点 · ${esc(r.trend)}</p>` : ""}${r.note ? `<p>${esc(r.note)}</p>` : ""}
        ${r.insight ? `<p class="md-insight">${icon("aperture", "icon-sm")}<span>${esc(r.insight)}</span></p>` : ""}
      </article>`;
    }

    function journal(m) {
      const byDate = new Map();
      function entry(date) {
        if (!byDate.has(date)) byDate.set(date, { records: [] });
        return byDate.get(date);
      }
      for (const day of m.days) entry(day.date).day = day;
      for (const record of m.records) entry(record.date).records.push(record);
      return `<section class="panel md-journal">
        <div class="panel-head"><div><div class="panel-kicker">DAILY / 执行记录</div><h2 class="panel-title">每日计划与复盘</h2></div><button type="button" class="btn btn-secondary btn-sm" data-action="refresh">${icon("refresh")}刷新进度</button></div>
        <div class="panel-body">${byDate.size ? [...byDate.keys()].sort().reverse().map((date, i) => {
          const { day, records } = byDate.get(date);
          return `<details class="md-details" data-day="${esc(date)}" ${i === 0 ? "open" : ""}><summary>${esc(date)}${date === localDay() ? " · 今天" : ""}　<span class="md-muted">${day?.projects?.length || 0} 个项目 · ${records.length} 条记录</span></summary>
            ${day ? dayPlan(day, live(m)) : ""}${records.reverse().map(r => review(r, m.spec.metric)).join("")}
          </details>`;
        }).join("") : `<p class="md-muted">${m.status === "active" ? "首次计划已安排，项目将在这里自动显示。" : "暂无执行记录。"}</p>`}</div>
      </section>`;
    }

    // Confirm/resume queue work in the service. Read progress without running another job.
    function watch(m, date = localDay()) {
      clearTimeout(timer);
      timer = null;
      if (!m || !['active','paused'].includes(m.status)) return;
      const day = m.days.find(d => d.date === date);
      const interval = m.gate || retryNeeded(m) ? 5000 : m.status === 'paused' || day?.finished || day?.error || !isLiveRun(m) ? 15000 : 3000;
      const token = timer = setTimeout(async () => {
        const current = () => timer === token && STATE.route.view === "mandates" && selection === m.id;
        const idle = () => current() && !busy && !document.hidden && !$("#modal-root")?.childElementCount &&
          !$(".md-editor, #refresh-btn.is-spinning") && !document.activeElement?.matches("input, textarea, select, [contenteditable]");
        if (!current()) return;
        try {
          if (!idle()) return;
          const { mandates } = await api("/api/mandates");
          const next = mandates.find(item => item.id === m.id);
          if (!idle() || !next) return;
          const status = $(".md-today span");
          if (status && status.textContent !== planner(next.assessment)) status.textContent = planner(next.assessment);
          const changed = JSON.stringify(next) !== JSON.stringify(m);
          if (!changed && date === localDay() && !next.days.at(-1)?.projects.some(id => !projectById(id))) return;
          const { projects } = await api("/api/projects");
          if (!idle()) return;
          const stack = $(".md-stack");
          if (!stack) return;
          const open = new Map([...stack.querySelectorAll("details")].map((el, i) => [el.dataset.day || i, el.open]));
          STATE.mandates = mandates;
          STATE.projects = projects;
          if (next.status !== m.status || statusText(next) !== statusText(m)) return render();
          updateChrome();
          stack.innerHTML = mandateCard(next) + journal(next);
          stack.querySelectorAll("details").forEach((el, i) => {
            const key = el.dataset.day || i;
            if (open.has(key)) el.open = open.get(key);
          });
          watch(next);
        } catch {
          const status = $(".md-today span");
          if (idle() && status) status.textContent = "刷新失败，稍后自动重试";
        } finally {
          if (current()) watch(m, date);
        }
      }, interval);
    }

    function renderMandates() {
      const list = STATE.mandates || [];
      const accounts = STATE.summary?.accounts || [];
      const choices = [
        ...list.filter(live).map(m => [m.id, `${accountName(m.spec.account_id)} · ${statusText(m)} · ${m.spec.account_id}`]),
        ...accounts.filter(a => !list.some(m => live(m) && m.spec.account_id === a.id)).map(a => [`new:${a.id}`, `${a.display_name} · 新建委托 · ${a.id}`]),
        ...list.filter(m => !live(m)).map(m => [m.id, `${accountName(m.spec.account_id)} · ${statuses[m.status]} · ${m.spec.goal}`]),
      ];
      if (!choices.some(([key]) => key === selection)) selection = choices[0]?.[0] || "";
      const m = list.find(item => item.id === selection);
      watch(m);
      const header = `<div class="page-head"><div class="page-head-copy"><div class="page-kicker">MANDATES / 账号运营</div><h1 class="page-title">AI 委托</h1><p class="page-desc">每个账号同时委托一个目标。先评估，确认后再按天执行和复盘。${helpButton("mandates")}</p></div>
        ${choices.length ? `<label class="md-picker"><span class="field-label">切换账号或历史委托</span>${select("mandate_selection", choices, selection)}</label>` : ""}</div>`;
      if (!choices.length) return `${header}<section class="panel">${emptyStateHtml({ iconName: "video", kicker: "ACCOUNT", title: "先添加一个抖音号", text: "选择要运营的账号后，就可以为它设定目标。", actionsHtml: '<a class="btn btn-primary" href="#/accounts">管理抖音账号</a>', tile: true })}</section>`;
      const body = !m || (m.status === "pending" && editing === m.id) ? editor(m?.spec.account_id || selection.slice(4), m) : mandateCard(m) + (m.status === "pending" ? "" : journal(m));
      return `<div class="md-page">${header}<div class="md-stack" data-mandate-id="${esc(m?.id)}">${body}</div></div>`;
    }

    function openRecord(m, project) {
      const key = `record:${m.id}:${project}`;
      const data = drafts.get(key) || {};
      const p = project && projectById(project);
      const current = m.spec.metric === "views" ? "" : field(`当前${metrics[m.spec.metric]}（上次 ${num(m.current)}）`, number("current", data.current));
      openModal({
        eyebrow: "REVIEW / 运营复盘",
        title: project ? "记录作品表现" : "记录账号数据与热点",
        desc: `${accountName(m.spec.account_id)} · ${p ? projectTitle(p) : m.spec.goal}。填写最新累计值，未知项可留空。`,
        body: `<form id="md-record" class="form-stack" data-mandate-form="record" data-id="${esc(m.id)}" data-project="${esc(project)}" data-key="${esc(key)}">
          ${project ? `<div class="field-grid">${Object.entries(counts).map(([k, label]) => field(label, number(k, data[k]))).join("")}</div>` : current || '<p class="form-note">播放量按作品汇总。请在每日计划中为对应项目记录表现。</p>'}
          ${field("热点线索", input("trend", data.trend, 'maxlength="500"', "可用于后续选题的话题或评论"))}
          ${field("复盘备注", `<textarea class="text-area" name="note" maxlength="500" placeholder="哪些内容有效？下次想改什么？">${esc(data.note)}</textarea>`)}
        </form>`,
        footer: `<button class="btn btn-secondary" type="button" data-action="close-modal">取消</button><button type="submit" class="btn btn-primary" form="md-record">保存记录</button>`,
      });
    }

    function saveDraft(form) {
      const data = {};
      if (form.dataset.revision) data.revision = Number(form.dataset.revision);
      for (const control of form.elements) {
        if (control.name) data[control.name] = control.type === "checkbox" ? control.checked : control.value;
      }
      drafts.set(form.dataset.key, data);
      return data;
    }

    function updateDraft(e) {
      const el = e.target, form = el.form;
      if (!form?.dataset.mandateForm) return;
      const fields = form.elements;
      if (el.name === "goal") {
        const match = el.value.match(/(\d+(?:\.\d+)?)\s*[万w]/i);
        const n = match && Math.round(Number(match[1]) * 10000);
        if (n && (!fields.target.value || fields.target.value === form.dataset.suggested)) {
          fields.target.value = form.dataset.suggested = String(n);
        }
      } else if (el.name === "daily_cap" && el.validity.valid) {
        form.querySelector("[data-quota]").textContent = quotaNote(el.value);
      } else if (el.name === "metric") {
        const views = el.value === "views";
        const label = form.querySelector("[data-baseline]");
        label.hidden = fields.baseline.disabled = views;
        fields.baseline.required = !views;
        label.querySelector("span").textContent = el.value === "followers" ? "当前粉丝数" : "指标初始值";
      } else if (el.name === 'approval') {
        const original = STATE.mandates.find(m => m.id === form.dataset.id)?.spec;
        const choice = { approval:el.value, auto_produce:original && !managed(original) && original.auto_produce };
        for(const hint of form.querySelectorAll('[data-visibility],[data-managed-note],[data-quota]')) hint.hidden = !managed(choice);
        form.querySelector('[data-approval-note]').textContent = modeDetail(choice);
      } else if (el.name === "track_tikhub") {
        form.querySelector("[data-sync]").hidden = fields.sec_user_id.disabled = !el.checked;
        fields.sec_user_id.required = el.checked;
      }
      saveDraft(form);
    }

    function payload(form) {
      const d = saveDraft(form);
      const { id, account, project, mandateForm } = form.dataset;
      if (mandateForm === "record") {
        const record = {};
        for (const [key, value] of Object.entries(d)) {
          if (value.trim()) record[key] = key === "note" || key === "trend" ? value.trim() : Number(value);
        }
        if (!Object.keys(record).length) throw new Error("请至少填写一项数据、热点或备注。");
        if (project) record.project_id = project;
        return record;
      }
      if (!d.goal.trim()) throw new Error("请填写委托目标。");
      if (d.track_tikhub && !d.sec_user_id.trim()) throw new Error("请填写该账号的 sec_user_id。");
      const original = STATE.mandates.find(m => m.id === id)?.spec;
      const keepProduction = original && !managed(original) && original.auto_produce;
      return {
        ...(id ? { id, revision: d.revision } : {}), goal: d.goal.trim(), account_id: account, deadline: d.deadline,
        metric: d.metric, daily_cap: Number(d.daily_cap), target: Number(d.target),
        baseline: d.metric === "views" ? 0 : Number(d.baseline), recent_daily: d.recent_daily === "" ? null : Number(d.recent_daily),
        brief: d.brief.trim(), approval: modeOf(d), visibility: managed(d) ? d.visibility : 'private',
        auto_produce: managed(d) || !!keepProduction, track_own: d.track_own, track_tikhub: d.track_tikhub,
        sec_user_id: d.track_tikhub ? d.sec_user_id.trim() : "",
      };
    }

    async function post(id, command, body = {}, form = null) {
      if (busy) throw new Error("上一项操作还在进行，请稍候。");
      busy = true;
      const picker = $(".md-picker select");
      if (picker) picker.disabled = true;
      let saved = false;
      const key = form?.dataset.key;
      const button = form && [...form.elements].find(el => el.type === "submit");
      const original = button?.innerHTML;
      const controls = form ? [...form.elements].filter(el => !el.disabled) : [];
      controls.forEach(el => { el.disabled = true; });
      if (button) button.innerHTML = `<span class="spinner"></span>${command === "evaluate" ? "评估中…" : "保存中…"}`;
      const path = command === "evaluate" ? "evaluate" : `${encodeURIComponent(id)}/${command}`;
      try {
        const { mandate } = await api(`/api/mandates/${path}`, { method: "POST", body });
        saved = true;
        STATE.mandates = [mandate, ...STATE.mandates.filter(item => item.id !== mandate.id)];
        if (key) drafts.delete(key);
        if (command === "record" && form.isConnected) closeModal();
        if (command === "evaluate") {
          if (selection === key) selection = mandate.id;
          editing = "";
        }
        const messages = { evaluate: "已保存评估，请核对后确认。", confirm: "已确认委托，首日计划已安排。", pause: "委托已暂停。", resume: "委托已恢复。", stop: "委托已停止。", record: "已保存复盘记录。", run: "已交给 AI 执行，进度会自动更新。" };
        const result = mandate.status === "completed" ? "目标已达成，已结束委托。" : messages[command];
        toast(mandate.gate?.message || mandate.error || result, mandate.error || mandate.gate ? 'warning' : 'success');
        try { await loadCore(); } catch (error) { toast(`操作已保存，刷新失败：${error.message}`, "warning"); }
      } finally {
        busy = false;
        if (picker) picker.disabled = false;
        controls.forEach(el => { el.disabled = false; });
        if (button) button.innerHTML = original;
        if (STATE.route.view === "mandates" && (saved || !form?.isConnected)) render();
      }
    }

    function confirmAction(m, command) {
      const s = m.spec, stop = command === "stop";
      const resume = command === 'resume' || command === 'retry';
      const retry = command === 'retry';
      const publish = managed(s);
      const start = publish ? '授权自动投稿并启动' : '确认并启动';
      const resumeLabel = retry ? '确认重试并继续运营' : '确认恢复运营';
      const configNote = resume ? `将使用当前的模型、配音和同步设置（${providerSummary()}），包括暂停期间的更改。` : '';
      const retryNote = retry ? '沿用已有稿件，从暂停处继续。重试可能再次计费。' : '';
      const submitNote = publish ? `${modeDetail(s)}这是向抖音真实投稿，发布后${scopeTitle(s)}。${remoteNote()}` : '本次委托不会自动投稿。';
      confirmDialog({
        eyebrow: '委托确认', title: stop ? '停止这项委托？' : resume ? '确认使用当前设置继续运营？' : `${start}？`,
        lead: stop ? '停止后无法恢复。已创建的项目和历史记录会保留。' : `${retryNote}${submitNote}${configNote}`,
        rows: [["账号", `${accountName(s.account_id)} · ${s.account_id}`], ["目标", s.goal], ["截止日期", s.deadline], ...(stop ? [] : [
          ['权限', modeTitle(s)],
          ...(publish ? [['投稿可见性', scopeTitle(s)], ['配图', imageNote]] : []),
          ...(editorialFor(s.account_id).directions.length ? [["创作定位", editorialFor(s.account_id).directions.map(k => EDITORIAL_DIRECTIONS.find(d => d[0] === k)?.[1] || k).join("、") + (editorialFor(s.account_id).promo ? " · 片尾加入小芽宣传语" : "")]] : []),
          ["目标增量", `${metrics[s.metric]} +${num(s.target)}`],
          ["每日计划", `${planner(m.assessment)}，最多 ${m.assessment.daily_count} 条`],
          ['每日上限', publish ? quotaNote(s.daily_cap) : `最多 ${num(s.daily_cap)} 条，不自动投稿`],
          ["制作", s.auto_produce ? productionCost : "仅创建项目草稿"],
          ["自有数据", s.track_own !== false ? "官方 CLI 只读（不用 TikHub）" : "手动记录"],
          ["外部对标", s.track_tikhub ? `TikHub 外部账号：${s.sec_user_id}（可能计费）` : "未启用（只看自己的数据）"],
        ])],
        note: stop ? pauseNote : `${scopeNote(m.assessment)}${pauseNote}`,
        confirmLabel: stop ? '停止委托' : resume ? resumeLabel : start, danger: stop || publish,
        onConfirm: () => post(m.id, resume ? 'resume' : command, stop ? {} : resume
          ? { accept_config:true, ...(retry ? {retry:true} : {}) }
          : { revision:m.revision, confirmed:true, ...(publish ? {authorize_publish:true} : {}) }),
      });
    }

    document.addEventListener("input", updateDraft);
    document.addEventListener("change", e => {
      if (e.target.name === "mandate_selection") {
        selection = e.target.value;
        render();
      } else updateDraft(e);
    });
    document.addEventListener("submit", async e => {
      const form = e.target;
      if (!form.dataset.mandateForm) return;
      e.preventDefault();
      try { await post(form.dataset.id, form.dataset.mandateForm, payload(form), form); }
      catch (error) { toast(error.message, "error"); }
    });
    document.addEventListener("click", async e => {
      const button = e.target.closest("[data-mandate-action]");
      if (!button || busy) return;
      const id = button.closest("[data-mandate-id]")?.dataset.mandateId;
      const m = STATE.mandates.find(item => item.id === id);
      if (!m) return;
      const command = button.dataset.mandateAction;
      if (command === "new") {
        selection = `new:${m.spec.account_id}`;
        render();
      } else if (command === "edit" || command === "cancel") {
        editing = command === "edit" ? id : "";
        render();
      } else if (command === "record") openRecord(m, button.dataset.project);
      else if (['confirm','stop','retry'].includes(command) || (command === 'resume' && (managed(m.spec) || m.spec.auto_produce))) confirmAction(m, command);
      else if (["pause", "resume", "run"].includes(command)) {
        button.disabled = true;
        button.innerHTML = '<span class="spinner"></span>处理中…';
        try { await post(id, command); } catch (error) { toast(error.message, "error"); }
      }
    });
    return renderMandates;
  })();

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
    const SE_AI_STYLES = [["auto", "自动（随题材）"], ["photo", "纪实摄影"], ["illustration", "扁平编辑插画"], ["three_d", "柔和 3D 渲染"], ["cinematic", "电影感"]];
    const projectStyle = project.style?.visual_style || "auto";
    let jobs = [];
    try {
      const data = await api(`/api/generation-jobs?project=${encodeURIComponent(id)}`);
      jobs = Array.isArray(data.jobs) ? data.jobs : [];
    } catch (_) { jobs = []; }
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
            ${field(`${key}-source-refs`, '依据来源序号', (scene.source_refs || []).join(' '), { optional: true, hint: '可选：本幕事实/数字对应「参考资料」里的第几条（如 1 2）。只用于追溯，不代表已核实。' })}
            <div class="se-image">${assetField(`${key}-image`, "图片或视频", images, scene.visual_asset, "使用主题背景")}<div class="se-thumb" hidden></div></div>
            <div class="se-ai" data-se-ai>
              <div class="se-ai-head"><strong>${icon("aperture")}AI 生成这一幕画面</strong><span>调用「设置 → 模型渠道」里启用的生图 / 生视频能力，一次点击一次调用，可能计费。</span></div>
              <div class="field"><label class="field-label" for="se-${key}-ai-prompt">画面描述 <span class="field-opt">可选 · 留空则从旁白与要点推导</span></label>
                <textarea class="text-area" id="se-${key}-ai-prompt" data-se-ai-prompt rows="2" maxlength="600" placeholder="例如：雨天公交站台，一个人撑着蓝伞等车，暖色路灯">${esc(scene.image_prompt || "")}</textarea></div>
              <div class="se-ai-frames">
                <label class="field"><span class="field-label">首帧参考图 <span class="field-opt">视频可选 · 先出图再生视频，人物与场景更稳定</span></span>
                  <span class="select-wrap"><select class="select-input" data-se-ai-first-frame aria-label="首帧参考图"><option value="">不指定</option>${images.filter(asset => asset.kind === "image").map(asset => `<option value="${esc(asset.id)}">${esc(asset.name)}</option>`).join("")}</select><span class="select-chevron">${icon("chevron-down")}</span></span></label>
                <label class="field"><span class="field-label">尾帧参考图 <span class="field-opt">视频可选 · 结尾落在这张图上</span></span>
                  <span class="select-wrap"><select class="select-input" data-se-ai-last-frame aria-label="尾帧参考图"><option value="">不指定</option>${images.filter(asset => asset.kind === "image").map(asset => `<option value="${esc(asset.id)}">${esc(asset.name)}</option>`).join("")}</select><span class="select-chevron">${icon("chevron-down")}</span></span></label>
              </div>
              <div class="se-ai-row">
                <label class="se-ai-confirm"><input type="checkbox" data-se-ai-confirm> 我知道这会真实调用服务商并可能产生费用</label>
                <span class="se-ai-controls">
                  <select class="select-input" data-se-ai-kind aria-label="生成类型"><option value="image">图片</option><option value="video">视频片段</option></select>
                  <select class="select-input" data-se-ai-style aria-label="画面风格">${SE_AI_STYLES.map(([value, label]) => `<option value="${value}"${value === projectStyle ? " selected" : ""}>${label}</option>`).join("")}</select>
                  <button type="button" class="btn btn-secondary btn-sm" data-se-action="ai-generate">${icon("aperture")}生成并绑定到本镜</button>
                </span>
              </div>
              <p class="se-ai-status" data-se-ai-status role="status"></p>
            </div>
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
        <section class="se-jobs" id="se-jobs" aria-live="polite" hidden></section>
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
            image_prompt: value(`${key}-ai-prompt`) || null,
            source_refs: value(`${key}-source-refs`).split(/[\s,，、]+/).map(Number).filter(n => Number.isInteger(n) && n > 0),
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

    // ---- Per-scene AI generation jobs (persisted server-side; resumed by polling) ----
    const JOB_ACTIVE = new Set(["prepared", "submitting", "submitted", "running", "downloading"]);
    const JOB_LABELS = { prepared: "准备中", submitting: "提交中", submitted: "已提交", running: "生成中", downloading: "下载中", succeeded: "已完成", failed: "失败", timeout: "等待超时", cancelled: "已停止关注", outcome_unknown: "结果未知" };
    let jobTimer = null;
    function upsertJob(job) {
      if (!job || !job.id) return;
      const index = jobs.findIndex(item => item.id === job.id);
      if (index >= 0) jobs[index] = job; else jobs.unshift(job);
    }
    function jobSceneLabel(job) {
      const index = (original.scenes || []).findIndex(scene => scene.id === job.scene_id);
      return index >= 0 ? `第 ${index + 1} 幕` : "分镜";
    }
    function renderJobs() {
      const host = $("#se-jobs", form);
      if (!host) return;
      const visible = jobs.filter(job => JOB_ACTIVE.has(job.status) || (job.remote_id && job.status !== "succeeded" && job.status !== "cancelled")).slice(0, 6);
      host.hidden = !visible.length;
      if (!visible.length) { host.replaceChildren(); return; }
      host.innerHTML = `<h4>${icon("clock")}生成任务</h4>${visible.map(job => {
        const resumable = Boolean(job.remote_id) && job.status !== "succeeded" && job.status !== "cancelled";
        return `<div class="se-job">
          <div class="se-job-copy"><strong>${esc(jobSceneLabel(job))} · ${job.kind === "video" ? "视频" : "图片"} · ${esc(job.model || "")}</strong>
            <span class="se-job-status is-${esc(job.status)}">${esc(JOB_LABELS[job.status] || job.status)}</span>
            ${job.error ? `<small>${esc(String(job.error).slice(0, 180))}</small>` : ""}</div>
          <div class="se-job-actions">
            ${resumable ? `<button type="button" class="btn btn-secondary btn-sm" data-se-job="resume" data-job-id="${esc(job.id)}">继续查询</button>` : ""}
            ${JOB_ACTIVE.has(job.status) ? `<button type="button" class="btn btn-ghost btn-sm" data-se-job="cancel" data-job-id="${esc(job.id)}">停止关注</button>` : ""}
          </div></div>`;
      }).join("")}`;
    }
    function adoptJobAsset(job) {
      if (!job || !job.asset_id) return false;
      const row = $$(".se-scene", list).find(item => original.scenes[item.dataset.seKey]?.id === job.scene_id);
      if (!row) return false;
      const select = $('[name="visual_asset"]', row);
      if (!select) return false;
      if (!Array.from(select.options).some(option => option.value === job.asset_id)) {
        select.add(new Option(`AI 生成素材 · ${job.asset_id}`, job.asset_id, false, false));
        images.push({ id: job.asset_id, name: `AI 生成素材 · ${job.asset_id}`, kind: job.kind === "video" ? "video" : "image", license: "AI 生成" });
      }
      select.value = job.asset_id;
      select.dispatchEvent(new Event("change", { bubbles: true }));
      const kindSelect = $(`#se-${row.dataset.seKey}-kind`, form);
      if (kindSelect) kindSelect.value = "demo";
      const key = row.dataset.seKey;
      if (original.scenes[key]) { original.scenes[key].visual_asset = job.asset_id; original.scenes[key].visual_kind = "demo"; }
      return true;
    }
    async function refreshJobs() {
      jobTimer = null;
      if (!form.isConnected) return;
      let adopted = false;
      try {
        const data = await api(`/api/generation-jobs?project=${encodeURIComponent(id)}`);
        const fresh = Array.isArray(data.jobs) ? data.jobs : [];
        for (const job of fresh) {
          const before = jobs.find(item => item.id === job.id);
          if (job.status === "succeeded" && job.asset_id && (!before || before.status !== "succeeded")) {
            if (adoptJobAsset(job)) adopted = true;
          }
        }
        jobs = fresh;
        renderJobs();
      } catch (_) { /* keep polling; a transient API error must not hide the job */ }
      if (adopted) toast("AI 画面已生成并绑定到本镜。保存脚本后重新制作即可预览。", "success", "生成完成");
      schedulePoll();
    }
    function schedulePoll() {
      if (jobTimer) clearTimeout(jobTimer);
      jobTimer = null;
      if (!form.isConnected) return;
      if (!jobs.some(job => JOB_ACTIVE.has(job.status))) return;
      jobTimer = setTimeout(refreshJobs, 1500);
    }
    async function startAiGeneration(row) {
      const status = $("[data-se-ai-status]", row);
      const confirmBox = $("[data-se-ai-confirm]", row);
      const button = $('[data-se-action="ai-generate"]', row);
      if (button.disabled) return;
      const sceneId = original.scenes[row.dataset.seKey]?.id;
      if (!sceneId) { status.textContent = "请先保存脚本，再为这一幕生成画面。"; return; }
      if (!confirmBox.checked) { status.textContent = "请先勾选确认：这会真实调用服务商并可能产生费用。"; confirmBox.focus(); return; }
      const kind = $("[data-se-ai-kind]", row).value;
      const style = $("[data-se-ai-style]", row).value;
      const description = $("[data-se-ai-prompt]", row).value.trim();
      button.disabled = true;
      status.textContent = "正在提交生成任务…";
      try {
        const data = await api(`/api/projects/${encodeURIComponent(id)}/scenes/${encodeURIComponent(sceneId)}/visual/generate`, {
          method: "POST",
          body: {
            kind, scene_description: description || null, style, confirm_cost: true,
            first_frame_asset_id: $("[data-se-ai-first-frame]", row).value || null,
            last_frame_asset_id: $("[data-se-ai-last-frame]", row).value || null,
          },
        });
        upsertJob(data.job);
        status.textContent = "任务已创建，正在生成。可以继续编辑；完成后会自动绑定到这一镜。";
        renderJobs();
        schedulePoll();
      } catch (error) {
        status.textContent = error.message || String(error);
      } finally {
        button.disabled = false;
      }
    }
    async function jobAction(action, jobId) {
      try {
        const data = await api(`/api/generation-jobs/${encodeURIComponent(jobId)}/${action}`, { method: "POST", body: {} });
        upsertJob(data.job);
        renderJobs();
        if (action === "resume") schedulePoll();
      } catch (error) {
        toast(error.message || String(error), "error", action === "resume" ? "继续查询失败" : "停止关注失败");
      }
    }
    // Close the tiny race where a job finished between loading the project and
    // loading the job list: adopt a succeeded result only into an empty slot.
    for (const job of jobs.slice()) {
      if (job.status !== "succeeded" || !job.asset_id) continue;
      const row = $$(".se-scene", list).find(item => original.scenes[item.dataset.seKey]?.id === job.scene_id);
      const key = row?.dataset.seKey;
      if (row && key != null && !original.scenes[key]?.visual_asset) adoptJobAsset(job);
    }
    renderJobs();
    schedulePoll();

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
      const jobButton = event.target.closest("[data-se-job]");
      if (jobButton) {
        if (!jobButton.disabled) jobAction(jobButton.dataset.seJob, jobButton.dataset.jobId);
        return;
      }
      const button = event.target.closest("[data-se-action]");
      if (!button || button.disabled || save.disabled) return;
      const action = button.dataset.seAction;
      if (action === "ai-generate") { startAiGeneration(button.closest(".se-scene")); return; }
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

  // Project crew: the same declarative Agent Team as the 智能体 page. The
  // server derives every status from real artifacts; this panel can drive the
  // granular orchestrator (step / auto) and polls live runs without stealing
  // the project screen's scroll or form focus.
  const teamUI = { project: "", data: null, error: "", generation: 0, busy: false, pollTimer: null, wasRunning: false };

  const TEAM_STATUS = {
    done: ["已完成", "is-done"],
    ready: ["已就绪", "is-ready"],
    working: ["进行中", "is-working"],
    waiting: ["等前一步", "is-waiting"],
    blocked: ["需要处理", "is-blocked"],
    human: ["等你确认", "is-human"],
  };

  function teamAvatar(member) {
    const glyph = { director: "◆", writer: "✎", art: "▣", voice: "♪", qa: "✓", reviewer: "◎", editor: "✂", producer: "✦" }[member.id] || String(member.name || "•").slice(0, 1);
    return `<span class="team-avatar${member.role === "leader" ? " team-avatar--leader" : ""}" aria-hidden="true">${esc(glyph)}</span>`;
  }

  function teamIsLive(team) {
    return Boolean(team && (team.activity?.running || (team.run?.status === "running" && team.activity?.running)));
  }

  function teamMemberList(team) {
    if (Array.isArray(team.agents) && team.agents.length) {
      return team.agents.map((agent) => ({
        id: agent.id,
        name: agent.name,
        duty: agent.duty,
        role: agent.role,
        status: agent.status,
        detail: agent.detail,
        tasks: agent.tasks || [],
      }));
    }
    return (team.members || []).map((member) => ({
      id: member.id,
      name: member.name,
      duty: member.duty,
      role: member.role,
      status: member.status,
      detail: member.detail,
      tasks: (team.tasks || []).filter((task) => task.agent === member.id).map((task) => ({ id: task.id, label: task.label, status: task.status, summary: task.summary, error: task.error })),
    }));
  }

  function teamNextActions(team, projectId) {
    const next = team.next_task;
    const activity = team.activity;
    const disabled = teamUI.busy ? " disabled" : "";
    if (teamIsLive(team)) {
      const cancelling = Boolean(activity?.cancelling);
      return `${cancelling ? '<span class="team-cancel-note">当前步骤完成后停止</span>' : `<button class="btn btn-secondary btn-sm" type="button" data-action="team-cancel" data-id="${esc(projectId)}"${disabled}>${icon("close")}停止排队</button>`}`;
    }
    if (!next) return "";
    if (next.status === "blocked") {
      return `<button class="btn btn-primary btn-sm" type="button" data-action="team-step" data-id="${esc(projectId)}"${disabled}>${icon("refresh")}重试「${esc(next.label)}」</button>`;
    }
    if (next.status !== "ready" || next.mode === "human") return "";
    if (next.mode === "confirm") {
      return `<button class="btn btn-primary btn-sm" type="button" data-action="team-step" data-id="${esc(projectId)}"${disabled}>${icon("play")}确认并执行「${esc(next.label)}」</button>`;
    }
    return `<button class="btn btn-secondary btn-sm" type="button" data-action="team-step" data-id="${esc(projectId)}"${disabled}>${icon("arrow-right")}只执行「${esc(next.label)}」</button>
      <button class="btn btn-primary btn-sm" type="button" data-action="team-auto" data-id="${esc(projectId)}"${disabled}>${icon("play")}自动运行到关口</button>`;
  }

  function teamBoard() {
    const ui = teamUI;
    if (ui.error) return `<div id="project-team" class="team-panel"><p class="team-note team-note--error">${esc(ui.error)}</p><button class="btn btn-secondary" type="button" data-action="reload-detail" data-id="${esc(ui.project)}">重新读取</button></div>`;
    if (!ui.data || ui.project !== STATE.route.id) return `<div id="project-team" class="team-panel"><p class="team-note">正在读取项目分工…</p></div>`;
    const team = ui.data.team;
    const detail = STATE.detail;
    const managed = detail?.project && managedProject(detail.project, flowInfo(detail.project, detail.publications));
    const step = team.next_step;
    const activity = team.activity;
    const live = teamIsLive(team);
    const next = team.next_task;
    let members = teamMemberList(team);
    if (managed) {
      const { stage, label, gate, legacy } = managed;
      const managedLive = Boolean(stage && (managed.m.activity?.running || STATE.working.has(ui.project)));
      members = members.map((member) => {
        if (member.id === 'director') {
          const status = stage === 'sent' ? 'done'
            : stage === 'blocked' ? 'blocked'
              : ['paused','changes','video','materials','unknown'].includes(stage) ? 'human'
                : stage === 'running' ? (managedLive ? 'working' : 'human')
                  : stage === 'queued' ? (managedLive ? 'waiting' : 'human')
                    : gate ? 'human' : 'waiting';
          return { ...member, detail: label, status };
        }
        if (member.id === 'reviewer') {
          return { ...member, detail: legacy ? '制作后由你审核并发布' : ['video','changes','materials'].includes(stage) ? label : stage === 'sent' ? '已提交，等待平台处理' : '按运营方案预审与送审', status: ['changes','video','materials'].includes(stage) ? 'human' : stage === 'sent' ? 'done' : 'waiting' };
        }
        return member;
      });
    }
    const leader = team.leader || (team.agents || []).find((agent) => agent.role === "leader");
    const doneTasks = (team.tasks || []).filter((task) => ["done", "skipped"].includes(task.status)).length;
    const totalTasks = (team.tasks || []).length;
    const cards = members.map((member) => {
      const [baseLabel, cls] = TEAM_STATUS[member.status] || [member.status, ""];
      const waitingToRevise = member.status === 'human' && ((managed && managed.stage === 'changes') || (!managed && step === 'revise'));
      const label = waitingToRevise ? '等你修改' : (member.status === 'human' && managed && managed.stage === 'video') ? '等你审核' : baseLabel;
      const nextTask = next?.id;
      const taskChips = (member.tasks || []).map((task) => {
        const taskStatus = task.status === "running" ? "working" : task.status === "waiting_human" ? "human" : task.status === "blocked" || task.status === "failed" ? "blocked" : task.status === "done" ? "done" : task.status === "skipped" ? "done" : task.status === "ready" ? "ready" : "waiting";
        const title = task.summary || task.error || "";
        return `<span class="team-task-chip team-task-chip--${esc(taskStatus)}${task.id === nextTask ? " is-next" : ""}" title="${esc(title)}">${esc(task.label || task.id)}</span>`;
      }).join("");
      return `<li class="team-member ${cls}${member.role === "leader" ? " team-member--leader" : ""}">
        ${teamAvatar(member)}
        <div class="team-member-copy"><div class="team-member-head"><strong>${esc(member.name)}</strong>${member.role === "leader" ? '<span class="team-role">主 Agent</span>' : ""}<span class="team-status">${esc(label)}</span></div>
        <p class="team-duty">${esc(member.duty)}</p>
        <p class="team-detail">${esc(member.detail)}</p>
        ${taskChips ? `<div class="team-task-chips">${taskChips}</div>` : ""}</div>
      </li>`;
    }).join("");
    const taskTrack = (team.tasks || []).length ? `<ol class="team-task-track" aria-label="任务清单">${(team.tasks || []).map((task, index) => {
      const key = task.status === "running" ? "working" : task.status === "waiting_human" ? "human" : task.status === "blocked" || task.status === "failed" ? "blocked" : task.status === "done" || task.status === "skipped" ? "done" : task.status === "ready" ? "ready" : "waiting";
      const isNext = next && next.id === task.id && !live;
      return `<li class="team-task-step team-task-step--${esc(key)}${isNext ? " is-next" : ""}${task.mode === "human" ? " is-gate" : ""}" title="${esc(task.description || "")}"><span class="team-task-node">${task.status === "done" || task.status === "skipped" ? icon("check") : task.status === "blocked" || task.status === "failed" ? icon("alert-triangle") : task.status === "running" ? '<span class="spinner"></span>' : index + 1}</span><span class="team-task-label">${esc(task.label)}</span><small>${esc(task.agent_name || "")}</small></li>`;
    }).join("")}</ol>` : "";
    const handoffs = (team.handoffs || []).slice(-4).reverse();
    const log = handoffs.length ? `<details class="team-log"><summary>${icon("document")}最近交接 · ${handoffs.length} 条</summary><ol>${handoffs.map(item => {
      const from = members.find(m => m.id === item.from)?.name || item.from;
      const to = members.find(m => m.id === item.to)?.name || item.to;
      return `<li><span>${esc(from)} → ${esc(to)}</span><p>${esc(item.message)}</p><time>${esc(fmtDate(item.at))}</time></li>`;
    }).join("")}</ol></details>` : "";
    let footer;
    if (managed) {
      footer = `<div class="team-next">${icon('aperture')}<div><strong>${esc(managed.label)}</strong><p>${esc(managed.note)}</p></div><button class="btn btn-secondary btn-sm" type="button" data-action="show-operation">查看运营进度</button></div>`;
    } else if (live) {
      const elapsed = activity?.since ? `<span class="work-elapsed team-elapsed" data-work-since="${Number(Date.parse(activity.since)) || 0}"><span class="work-clock">${esc(elapsedSince(activity.since))}</span></span>` : "";
      footer = `<div class="team-next team-next--live" role="status"><span class="spinner" aria-hidden="true"></span><div><strong>${esc(activity?.agent_name || "智能体")} · ${esc(activity?.label || "正在执行")}</strong><p>${icon("shield")}自动运行会在需要确认、人工审核、发布或失败时停下；不会自动通过审核或发布。</p>${elapsed}</div><div class="team-next-actions">${teamNextActions(team, ui.project)}</div></div>`;
    } else if (next && next.status === "waiting_human") {
      footer = `<div class="team-next team-next--human">${icon("shield")}<div><strong>轮到你决定</strong><p>${esc(next.summary || team.next_label)}。代理只做准备，不会替你看片、通过审核或发布。</p></div><div class="team-next-actions">${teamNextActions(team, ui.project)}<a class="btn btn-secondary btn-sm" href="#/agents/projects/${encodeURIComponent(ui.project)}">${icon("team")}智能体编排</a></div></div>`;
    } else if (next && next.status === "blocked") {
      footer = `<div class="team-next team-next--blocked">${icon("alert-triangle")}<div><strong>「${esc(next.label)}」需要先处理</strong><p>${esc(next.error || next.summary || "请查看任务明细")}。处理后可在这里重试；失败不会自动重复计费。</p></div><div class="team-next-actions">${teamNextActions(team, ui.project)}<a class="btn btn-secondary btn-sm" href="#/agents/projects/${encodeURIComponent(ui.project)}">${icon("team")}智能体编排</a></div></div>`;
    } else if (next && next.status === "ready") {
      const confirmMode = next.mode === "confirm";
      footer = `<div class="team-next">${icon("aperture")}<div><strong>下一步 · ${esc(next.label)} · ${esc(next.agent_name || "")}</strong><p>${confirmMode ? "这一步设置为执行前确认，需要你确认后才执行。" : "每次执行一步，或自动运行到人工关口。完成后可在这里查看结果。"}${next.cost === "paid" ? " 这一步可能产生模型/配音费用。" : ""}</p></div><div class="team-next-actions">${teamNextActions(team, ui.project)}<a class="btn btn-secondary btn-sm" href="#/agents/projects/${encodeURIComponent(ui.project)}">${icon("team")}智能体编排</a></div></div>`;
    } else if (step === "revise") {
      footer = `<div class="team-next team-next--human">${icon("pen")}<div><strong>AI 已停下，等你修改</strong><p>${esc(team.next_label)}。改完并重新制作后，审核员会再检查一次；不会自动通过或发布。</p></div><button class="btn btn-secondary btn-sm" type="button" data-action="edit-script" data-id="${esc(ui.project)}">${icon("pen")}修改脚本</button></div>`;
    } else if (!next) {
      footer = `<div class="team-next team-next--done">${icon("check-circle")}<div><strong>任务清单已完成</strong><p>${esc(team.run?.summary || team.next_label || "所有步骤已完成。")}</p></div><a class="btn btn-secondary btn-sm" href="#/agents/projects/${encodeURIComponent(ui.project)}">${icon("team")}智能体编排</a></div>`;
    } else {
      footer = `<div class="team-next team-next--human">${icon("clock")}<div><strong>等前一步完成</strong><p>${esc(next.summary || "当前任务还在等待前置步骤。")}</p></div><a class="btn btn-secondary btn-sm" href="#/agents/projects/${encodeURIComponent(ui.project)}">${icon("team")}智能体编排</a></div>`;
    }
    const suggested = managed ? [] : ui.data.suggestions || [];
    const runStatus = team.run ? (team.run.status === "running" ? "运行中" : { ready: "可继续", waiting_human: "等你确认", waiting_confirm: "待你确认执行", completed: "已完成", failed: "已停下", cancelled: "已停止" }[team.run.status] || team.run.status) : "";
    return `<section class="team-panel" id="project-team" aria-label="项目创作组" data-step="${esc(step)}">
      <div class="team-head"><div><span class="overline">CREW / 项目创作组 · ${esc(team.blueprint?.name || "标准创作组")}</span><h2 class="team-title">${leader ? `主 Agent「${esc(leader.name)}」带 ${Math.max(0, members.length - 1)} 个子 Agent 协作` : `这个项目由 ${members.length} 个角色协作`}</h2>
        ${totalTasks ? `<p class="team-sub">${doneTasks}/${totalTasks} 个任务已完成${runStatus ? ` · 最近运行：${esc(runStatus)}` : ""}${team.next_task?.id ? ` · 下一步：${esc(team.next_task.label)}` : ""}</p>` : ""}</div><div class="team-head-side"><a class="team-open-agents" href="#/agents/projects/${encodeURIComponent(ui.project)}">${icon("team")}完整编排</a><span class="team-badge">${icon("shield")}${managed ? '按运营方案执行' : '关键决定由你把关'}</span></div></div>
      ${taskTrack}
      <ul class="team-grid">${cards}</ul>
      ${suggested.length && ['produce','revise'].includes(step) ? `<details class="team-log"><summary>${icon('image')}查看 ${suggested.length} 幕配图建议</summary><ol>${suggested.map(s=>`<li><span>第 ${s.scene + 1} 幕 · ${esc(s.headline)}</span><p>${esc(s.name)} · ${esc(s.license || '未标注许可，请核实使用权')}</p></li>`).join('')}</ol><button type="button" class="btn btn-secondary btn-sm" data-action="team-images">在分镜中预览，保存后生效</button></details>` : ''}
      ${log}
      ${footer}
    </section>`;
  }

  function teamSchedulePoll(projectId) {
    clearTimeout(teamUI.pollTimer);
    teamUI.pollTimer = null;
    if (!teamIsLive(teamUI.data?.team) || STATE.route.view !== "project" || STATE.route.id !== projectId) return;
    teamUI.pollTimer = setTimeout(async () => {
      if (STATE.route.view !== "project" || STATE.route.id !== projectId) return;
      await loadTeam(projectId, null, { silent: true });
    }, 1500);
  }

  async function loadTeam(projectId, revision, { silent = false } = {}) {
    const generation = ++teamUI.generation;
    if (!silent) Object.assign(teamUI, { project: projectId, data: null, error: '' });
    else teamUI.project = projectId;
    try {
      const result = await api(`/api/projects/${encodeURIComponent(projectId)}/team`);
      if (generation !== teamUI.generation) return;
      const previous = teamUI.data?.team;
      const wasLive = Boolean(previous && teamIsLive(previous));
      teamUI.data = result;
      teamUI.project = projectId;
      teamUI.error = '';
      const nowLive = teamIsLive(result.team);
      teamUI.wasRunning = nowLive;
      if (STATE.route.view === "project" && STATE.route.id === projectId) {
        const host = $("#project-team");
        if (host) host.outerHTML = teamBoard();
        if (wasLive && !nowLive) {
          try { await loadCore(); } catch (_) {}
          if (STATE.route.view === "project" && STATE.route.id === projectId) {
            teamUI.wasRunning = false;
            await loadDetail(projectId, { silent: true, keepPreflight: true });
          }
        } else if (nowLive) teamSchedulePoll(projectId);
      }
    } catch (error) {
      if (generation === teamUI.generation) {
        teamUI.error = error.message || String(error);
        if (STATE.route.view === "project" && STATE.route.id === projectId) {
          const host = $("#project-team");
          if (host) host.outerHTML = teamBoard();
        }
      }
    }
  }

  async function teamStartRun(projectId, mode) {
    if (teamUI.busy) return;
    const data = teamUI.data;
    if (!data) return;
    teamUI.busy = true;
    const host = $("#project-team");
    if (host) host.outerHTML = teamBoard();
    try {
      await api(`/api/projects/${encodeURIComponent(projectId)}/team/orchestrate`, { method: "POST", body: { mode, revision: data.revision } });
      toast(mode === "auto" ? "已开始自动运行；遇到人工关口或失败会停下。" : "已开始执行这一步。", "info", "智能体编排");
      teamUI.busy = false;
      await loadTeam(projectId, null, { silent: true });
    } catch (error) {
      teamUI.busy = false;
      toast(error.message || String(error), "error", "智能体编排");
      if (STATE.route.view === "project" && STATE.route.id === projectId) await loadTeam(projectId, null, { silent: true });
    }
  }

  document.addEventListener("click", async event => {
    const el = event.target.closest("[data-action=team-advance],[data-action=team-step],[data-action=team-auto],[data-action=team-cancel],[data-action=show-team],[data-action=team-images],[data-action=show-operation]");
    if (!el) return;
    event.preventDefault();
    event.stopPropagation();
    if (el.dataset.action === 'show-team') return $('#project-team')?.scrollIntoView({block:'center'});
    if (el.dataset.action === 'show-operation') return $('#managed-project')?.scrollIntoView({block:'center'});
    if (STATE.detail?.project && managedProject(STATE.detail.project, flowInfo(STATE.detail.project,STATE.detail.publications))) return;
    if (!teamUI.data || teamUI.project !== STATE.route.id) return;
    const projectId = el.dataset.id || teamUI.project;
    if (el.dataset.action === 'team-images') {
      try { await openScriptEditor(teamUI.project, teamUI.data); } catch(e) { toast(e.message, 'error'); }
      return;
    }
    const team = teamUI.data.team;
    if (el.dataset.action === 'team-cancel') {
      confirmDialog({
        eyebrow: "停止排队",
        title: "让智能体在当前步骤后停下？",
        lead: "已经完成的步骤和产物会保留；正在执行的那一步会先做完，不会中途打断渲染或配音。",
        note: "停止后不会自动继续后续任务，你可以稍后再点执行。",
        confirmLabel: "停止排队",
        onConfirm: async () => {
          await api(`/api/projects/${encodeURIComponent(projectId)}/team/cancel`, { method: "POST", body: {} });
          toast("已请求停止；当前步骤完成后会停下并保留结果。", "info");
          await loadTeam(projectId, null, { silent: true });
        },
      });
      return;
    }
    const next = team.next_task;
    if (!next || next.mode === "human") return;
    if (el.dataset.action === 'team-advance') {
      // Legacy action id kept as an alias for step mode.
    }
    const mode = el.dataset.action === 'team-auto' ? 'auto' : 'step';
    if (mode === 'auto' && next.mode === 'confirm') { toast('这一步需要你确认后执行。', 'info'); return; }
    confirmDialog({
      eyebrow: mode === 'auto' ? '自动运行' : '单步执行',
      title: mode === 'auto' ? '让智能体自动运行到关口？' : (next.mode === 'confirm' ? `确认并执行「${next.label}」？` : `执行「${next.label}」？`),
      lead: `使用「${team.blueprint?.name || "团队方案"}」的任务清单。`,
      rows: [
        ["项目", teamUI.data.project?.name || projectId],
        [mode === 'auto' ? '接下来执行' : '本次执行', `${next.label} · ${next.agent_name || ""}（${next.action_label || next.action}）`],
        ...(next.cost === 'paid' ? [['费用提示', '这一步可能调用在线模型或配音并产生费用。']] : []),
      ],
      note: mode === 'auto' ? '自动运行只执行自动任务；遇到需要确认的步骤、人工审核、发布或失败会停下。不会自动通过审核或发布，失败不会自动重试。' : '只执行当前这一步，完成后停下等你决定。不会自动通过审核或发布，失败不会自动重试。',
      confirmLabel: mode === 'auto' ? '开始自动运行' : (next.mode === 'confirm' ? '确认并执行' : '执行这一步'),
      onConfirm: () => teamStartRun(projectId, mode),
    });
  }, true);

  // Agent team orchestration page: declarative blueprints (OCCA-style agents
  // and tasks), a leader -> specialists tree, staged runs and a live board.
  // Everything shown here is derived from real project artifacts or persisted
  // run records; human review and publishing stay on the project page.
  const AGENTS_STATE = {
    overview: null,
    teamsView: null,
    error: "",
    projectId: "",
    teamData: null,
    teamProjectId: "",
    teamSig: "",
    teamError: "",
    teamLoading: false,
    busy: false,
    pollTimer: null,
    draft: null,
    draftKey: "",
    draftError: "",
    draftBusy: false,
    copiedFrom: "",
  };

  const AGENTS_STEP_STATUS = {
    done: "已完成",
    ready: "可执行",
    running: "进行中",
    pending: "等前一步",
    waiting_human: "等你确认",
    waiting: "待确认",
    blocked: "需要处理",
    failed: "失败",
    skipped: "已跳过",
  };

  const AGENTS_AGENT_STATUS = {
    working: "进行中",
    ready: "已就绪",
    done: "已完成",
    waiting: "等前一步",
    blocked: "需要处理",
    human: "等你确认",
  };

  const AGENTS_RUN_STATUS = {
    running: "运行中",
    ready: "可继续",
    waiting_human: "等你确认",
    waiting_confirm: "待你确认执行",
    completed: "已完成",
    failed: "已停下",
    cancelled: "已停止",
  };

  const AGENTS_STATUS_KEY = {
    running: "running",
    ready: "ready",
    waiting_human: "waiting_human",
    waiting_confirm: "human",
    completed: "done",
    failed: "failed",
    cancelled: "muted",
  };

  const AGENTS_COST_LABEL = {
    local: "本地 · 免费",
    paid: "可能计费",
    human: "人工关口",
  };

  function agentsGlyph(agent) {
    const map = {
      director: "◆",
      writer: "✎",
      art: "▣",
      voice: "♪",
      qa: "✓",
      editor: "✂",
      reviewer: "◎",
      producer: "✦",
      planner: "◈",
    };
    if (agent?.role === "leader") return "◆";
    return map[agent?.id] || String(agent?.name || "•").slice(0, 1);
  }

  function agentsAvatar(agent, extra = "") {
    return `<span class="ag-avatar${agent?.role === "leader" ? " ag-avatar--leader" : ""}${extra ? " " + extra : ""}" aria-hidden="true">${esc(agentsGlyph(agent))}</span>`;
  }

  function agentsStepLabel(status) {
    return AGENTS_STEP_STATUS[status] || status || "未开始";
  }

  function agentsRunStatusLabel(status) {
    return AGENTS_RUN_STATUS[status] || status || "";
  }

  function agentsStatusKey(status) {
    if (status in AGENTS_STATUS_KEY) return AGENTS_STATUS_KEY[status];
    return status || "muted";
  }

  function agentsActionInfo(actionId) {
    const actions = AGENTS_STATE.teamsView?.actions || [];
    return actions.find((action) => action.id === actionId) || null;
  }

  function agentsTeamById(id) {
    const teams = AGENTS_STATE.teamsView?.teams || [];
    return teams.find((team) => team.id === id) || null;
  }

  function agentsActionLabel(actionId) {
    return agentsActionInfo(actionId)?.label || actionId || "";
  }

  function agentsModeLabel(mode, actionId) {
    const info = agentsActionInfo(actionId);
    if (info?.human_gate || mode === "human") return "人工关口";
    if (mode === "confirm") return "执行前确认";
    return "自动执行";
  }

  function agentsAgentName(team, id) {
    if (!id) return "主 Agent";
    const agent = (team?.agents || []).find((item) => item.id === id);
    return agent?.name || id;
  }

  function agentsStatusBadge(status, label, cls = "") {
    return `<span class="ag-status ag-status--${esc(agentsStatusKey(status))}${cls ? " " + cls : ""}">${esc(label || agentsStepLabel(status))}</span>`;
  }

  function agentsSignature(data) {
    try {
      return JSON.stringify({ team: data?.team ?? null, suggestions: data?.suggestions || [] });
    } catch (_) {
      return "";
    }
  }

  async function agentsLoadLibrary() {
    const data = await api("/api/teams");
    AGENTS_STATE.teamsView = data;
    return data;
  }

  async function agentsLoadOverview() {
    const data = await api("/api/agents/overview");
    AGENTS_STATE.overview = data;
    return data;
  }

  function agentsPatchOverviewItem(projectId, data) {
    const overview = AGENTS_STATE.overview;
    if (!overview?.projects) return;
    const item = overview.projects.find((entry) => entry.id === projectId);
    if (!item || !data?.team) return;
    const team = data.team;
    const tasks = team.tasks || [];
    const done = tasks.filter((task) => ["done", "skipped"].includes(task.status)).length;
    const activity = team.activity || null;
    const running = Boolean(activity?.running);
    const next = team.next_task || null;
    let status = "pending";
    if (running) status = "running";
    else if (next) {
      if (next.status === "waiting_human") status = "waiting_human";
      else if (next.status === "blocked") status = "failed";
      else if (next.status === "ready" && next.mode === "confirm") status = "waiting_confirm";
      else if (next.status === "ready") status = "ready";
    } else status = "completed";
    item.title = data.project?.title || item.title;
    item.team_id = team.team_id || item.team_id;
    item.team_name = team.blueprint?.name || item.team_name;
    item.leader_name = team.leader?.name || item.leader_name;
    item.status = status;
    item.next_task = next;
    item.done_count = done;
    item.total_count = tasks.length;
    item.running = running;
    item.activity = activity;
    const stats = overview.stats || {};
    stats.running = overview.projects.filter((entry) => entry.running).length;
    stats.waiting = overview.projects.filter((entry) => {
      if (entry.running || !entry.next_task) return false;
      const task = entry.next_task;
      return ["waiting_human", "blocked"].includes(task.status) || (task.status === "ready" && task.mode === "confirm");
    }).length;
    stats.projects = overview.projects.length;
    overview.stats = stats;
  }

  async function agentsLoadTeamFor(projectId, { silent = false } = {}) {
    if (!projectId) {
      AGENTS_STATE.teamData = null;
      AGENTS_STATE.teamProjectId = "";
      AGENTS_STATE.teamSig = "";
      return;
    }
    if (!silent) {
      AGENTS_STATE.teamLoading = true;
      AGENTS_STATE.teamError = "";
      AGENTS_STATE.teamProjectId = projectId;
      render();
    }
    try {
      const data = await api(`/api/projects/${encodeURIComponent(projectId)}/team`);
      if (AGENTS_STATE.projectId !== projectId) return;
      AGENTS_STATE.teamData = data;
      AGENTS_STATE.teamSig = agentsSignature(data);
      AGENTS_STATE.teamError = "";
      agentsPatchOverviewItem(projectId, data);
    } catch (error) {
      if (AGENTS_STATE.projectId === projectId) {
        AGENTS_STATE.teamError = error.message || String(error);
      }
    } finally {
      if (AGENTS_STATE.teamProjectId === projectId) {
        AGENTS_STATE.teamLoading = false;
        if (STATE.route.view === "agents" && STATE.route.tab !== "teams") render();
        agentsSchedulePoll();
      }
    }
  }

  function agentsEnsureDraft(routeId) {
    const key = routeId || "__new__";
    if (routeId === "new") {
      if (AGENTS_STATE.draft && AGENTS_STATE.draftKey === "__new__") return;
      const standard = agentsTeamById("standard");
      const draft = standard ? JSON.parse(JSON.stringify(standard)) : null;
      if (!draft) return;
      draft.id = "";
      draft.name = AGENTS_STATE.copiedFrom ? `${standard.name} · 副本` : "新团队方案";
      draft.builtin = false;
      draft.description = AGENTS_STATE.copiedFrom ? `基于「${standard.name}」复制，可继续调整。` : draft.description;
      AGENTS_STATE.draft = draft;
      AGENTS_STATE.draftKey = "__new__";
      AGENTS_STATE.draftError = "";
      AGENTS_STATE.copiedFrom = "";
      return;
    }
    if (AGENTS_STATE.draft && AGENTS_STATE.draftKey === routeId) return;
    const team = agentsTeamById(routeId);
    if (!team) {
      AGENTS_STATE.draft = null;
      AGENTS_STATE.draftKey = "";
      return;
    }
    AGENTS_STATE.draft = JSON.parse(JSON.stringify(team));
    AGENTS_STATE.draftKey = routeId;
    AGENTS_STATE.draftError = "";
  }

  async function agentsRoute(route) {
    AGENTS_STATE.error = "";
    if (route.tab === "teams") {
      try {
        await agentsLoadLibrary();
        if (STATE.route !== route) return;
        if (!AGENTS_STATE.overview) {
          try {
            await agentsLoadOverview();
          } catch (_) {
            /* the teams tab still works without the project overview */
          }
        }
        if (STATE.route !== route) return;
        const projects = AGENTS_STATE.overview?.projects || [];
        if (!AGENTS_STATE.projectId || !projects.some((project) => project.id === AGENTS_STATE.projectId)) {
          AGENTS_STATE.projectId = projects[0]?.id || "";
        }
        if (route.id) agentsEnsureDraft(route.id);
        else {
          AGENTS_STATE.draft = null;
          AGENTS_STATE.draftKey = "";
        }
      } catch (error) {
        AGENTS_STATE.error = error.message || String(error);
      }
      render();
      window.scrollTo({ top: 0, behavior: "auto" });
      return;
    }
    AGENTS_STATE.teamError = "";
    try {
      await Promise.all([agentsLoadLibrary(), agentsLoadOverview()]);
      if (STATE.route !== route) return;
      const projects = AGENTS_STATE.overview?.projects || [];
      const wanted = route.id || AGENTS_STATE.projectId;
      const projectId = wanted && (projects.some((project) => project.id === wanted) || route.id) ? wanted : (projects[0]?.id || "");
      AGENTS_STATE.projectId = projectId;
      AGENTS_STATE.teamData = null;
      AGENTS_STATE.teamSig = "";
      if (projectId) {
        await agentsLoadTeamFor(projectId, { silent: false });
        if (STATE.route !== route) return;
      }
    } catch (error) {
      if (STATE.route === route) AGENTS_STATE.error = error.message || String(error);
    }
    render();
    window.scrollTo({ top: 0, behavior: "auto" });
  }

  async function agentsRefreshPage() {
    try {
      if (STATE.route.tab === "teams") {
        await agentsLoadLibrary();
        if (STATE.route.id) agentsEnsureDraft(STATE.route.id);
      } else {
        await Promise.all([agentsLoadLibrary(), agentsLoadOverview()]);
        if (AGENTS_STATE.projectId) {
          await agentsLoadTeamFor(AGENTS_STATE.projectId, { silent: true });
        }
      }
      render();
      toast("已刷新智能体编排数据。", "success");
    } catch (error) {
      toast(error.message || String(error), "error", "刷新失败");
    }
  }

  function agentsSchedulePoll() {
    clearTimeout(AGENTS_STATE.pollTimer);
    AGENTS_STATE.pollTimer = null;
    const route = STATE.route;
    if (route.view !== "agents" || route.tab === "teams") return;
    const data = AGENTS_STATE.teamData;
    const activity = data?.team?.activity;
    const run = data?.team?.run;
    const live = Boolean(activity?.running) || run?.status === "running" || AGENTS_STATE.busy;
    if (!live || !AGENTS_STATE.projectId) return;
    const projectId = AGENTS_STATE.projectId;
    AGENTS_STATE.pollTimer = setTimeout(async () => {
      if (STATE.route.view !== "agents" || STATE.route.tab === "teams" || AGENTS_STATE.projectId !== projectId) return;
      try {
        const next = await api(`/api/projects/${encodeURIComponent(projectId)}/team`);
        if (STATE.route.view !== "agents" || STATE.route.tab === "teams" || AGENTS_STATE.projectId !== projectId) return;
        const wasLive = Boolean(AGENTS_STATE.teamData?.team?.activity?.running || AGENTS_STATE.teamData?.team?.run?.status === "running");
        const nowLive = Boolean(next.team?.activity?.running || next.team?.run?.status === "running");
        const sig = agentsSignature(next);
        AGENTS_STATE.teamData = next;
        AGENTS_STATE.teamError = "";
        agentsPatchOverviewItem(projectId, next);
        if (sig !== AGENTS_STATE.teamSig) {
          AGENTS_STATE.teamSig = sig;
          if (!$("#modal-root")?.childElementCount) render();
        }
        if (wasLive && !nowLive) {
          await agentsLoadOverview().catch(() => {});
          await loadCore().catch(() => {});
          if (STATE.route.view === "agents" && STATE.route.tab !== "teams") render();
          const run = next.team?.run;
          if (run?.status === "failed") toast(run.error || run.summary || "智能体已停下，请查看原因。", "warning", "编排已停下");
          else if (run?.status === "waiting_human" || run?.status === "waiting_confirm") toast(run.summary || "轮到你确认下一步。", "info", "等你确认");
          else if (run?.status === "completed") toast("任务清单已全部完成。", "success", "编排完成");
        }
      } catch (_) {
        /* keep the last usable snapshot */
      }
      agentsSchedulePoll();
    }, 1500);
  }

  // ------------------------------------------------------------------
  // Board rendering
  // ------------------------------------------------------------------

  function agentsPageHead(activeTab) {
    return `<div class="page-head"><div class="page-head-copy">
        <div class="page-kicker">AGENT TEAM / 多智能体编排</div>
        <h1 class="page-title">智能体编排</h1>
        <p class="page-desc">主 Agent 拆解目标并把任务分派给子 Agent；任务清单是声明式蓝图，每一步状态都从真实产物推导。人工审核与发布永远由你把关。${helpButton("agents")}</p>
      </div>
      <div class="page-actions">
        <button class="btn btn-secondary btn-sm" type="button" data-agents-action="reload">${icon("refresh")}刷新</button>
        <a class="btn btn-primary btn-sm" href="#/agents/teams/new">${icon("plus")}新建团队方案</a>
      </div></div>
      <nav class="library-tabs ag-tabs" aria-label="智能体页面">
        <a href="#/agents" ${activeTab === "board" ? 'aria-current="page"' : ""}>编排台</a>
        <a href="#/agents/teams" ${activeTab === "teams" ? 'aria-current="page"' : ""}>团队方案</a>
      </nav>`;
  }

  function agentsStatTile(label, value, foot) {
    return `<div class="ag-stat"><span class="ag-stat-label">${esc(label)}</span><strong class="ag-stat-value">${esc(String(value ?? 0))}</strong><span class="ag-stat-foot">${esc(foot)}</span></div>`;
  }

  function agentsStatsStrip(stats) {
    const data = stats || {};
    return `<section class="ag-stats" aria-label="智能体概览">
      ${agentsStatTile("视频项目", data.projects, "可编排的项目数")}
      ${agentsStatTile("运行中", data.running, "正在执行的编排")}
      ${agentsStatTile("等你确认", data.waiting, "人工关口 / 待确认步骤")}
      ${agentsStatTile("团队方案", data.teams, "内置与自定义蓝图")}
    </section>`;
  }

  function agentsOverviewStatusText(item) {
    if (item?.running && item.activity) return item.activity.label || "正在处理";
    const next = item?.next_task;
    if (!next) return "任务已完成";
    if (next.status === "waiting_human") return next.action === "publish" ? "等你发布" : "等你审核";
    if (next.status === "blocked") return `需要处理：${next.label}`;
    if (next.status === "ready") return next.mode === "confirm" ? `等你确认：${next.label}` : `下一步：${next.label}`;
    return "等前一步";
  }

  function agentsProjectItem(project, active) {
    const done = Number(project.done_count || 0);
    const total = Number(project.total_count || 0);
    const percent = total ? Math.max(0, Math.min(100, Math.round(done * 100 / total))) : 0;
    const key = agentsStatusKey(project.status || (project.running ? "running" : "pending"));
    return `<li><a class="ag-project${active ? " is-active" : ""}" href="#/agents/projects/${encodeURIComponent(project.id)}"${active ? ' aria-current="page"' : ""}>
      <div class="ag-project-top"><span class="ag-dot ag-dot--${esc(key)}" aria-hidden="true"></span><strong>${esc(project.title || project.topic || project.id)}</strong></div>
      <p class="ag-project-team">${esc(project.team_name || "标准创作组")} · ${esc(project.leader_name || "流程主管")}</p>
      <div class="ag-project-foot"><span class="ag-project-status">${esc(agentsOverviewStatusText(project))}</span><span class="ag-project-progress">${done}/${total}</span></div>
      <div class="ag-progress" role="presentation"><span style="width:${percent}%"></span></div>
    </a></li>`;
  }

  function agentsLeaderStatus(team) {
    if (team.activity?.running) return ["running", "正在编排"];
    const next = team.next_task;
    if (!next) return ["completed", "全部完成"];
    if (next.status === "waiting_human") return ["waiting_human", next.action === "publish" ? "等你发布" : "等你审核"];
    if (next.status === "blocked") return ["failed", "需要处理"];
    if (next.status === "ready" && next.mode === "confirm") return ["waiting_confirm", "等你确认执行"];
    if (next.status === "ready") return ["ready", "待执行"];
    return ["pending", "等前一步"];
  }

  function agentsLeaderDetail(team) {
    const activity = team.activity;
    const next = team.next_task;
    const run = team.run;
    if (activity?.running) {
      return `${activity.agent_name || "子 Agent"} 正在${activity.label || activity.step_label || "执行任务"}…`;
    }
    if (next) {
      if (next.status === "waiting_human") return `下一步「${next.label}」需要你亲自确认：${next.summary || ""}`;
      if (next.status === "blocked") return `「${next.label}」需要先处理：${next.error || next.summary || "请查看任务明细"}`;
      if (next.status === "ready") {
        return next.mode === "confirm"
          ? `下一步「${next.label}」等你确认后执行（${next.agent_name}）。`
          : `下一步「${next.label}」交给 ${next.agent_name}（${next.action_label || next.action}）。`;
      }
    }
    if (run?.summary) return run.summary;
    return "还没有运行记录。点击「执行下一步」或「自动运行到关口」开始。";
  }

  function agentsLeaderActions(data, next, activity, busy) {
    const disabled = busy ? " disabled" : "";
    if (activity?.running) {
      if (activity.cancelling) return `<span class="ag-muted ag-wait-note">${icon("clock")}当前步骤完成后停止</span>`;
      return `<button class="btn btn-secondary btn-sm" type="button" data-agents-action="cancel"${disabled}>${icon("close")}停止排队</button>`;
    }
    if (!next) return `<span class="ag-done-note">${icon("check-circle")}所有任务已完成</span>`;
    if (next.status === "waiting_human") {
      const label = next.action === "publish" ? "去发布" : "去审核成片";
      return `<a class="btn btn-primary btn-sm" href="#/projects/${encodeURIComponent(data.project.id)}">${icon("arrow-right")}${label}</a>`;
    }
    if (next.status === "blocked") {
      return `<button class="btn btn-primary btn-sm" type="button" data-agents-action="step"${disabled}>${icon("refresh")}重试「${esc(next.label)}」</button>
        <button class="btn btn-secondary btn-sm" type="button" data-agents-action="auto"${disabled}>${icon("play")}自动运行到关口</button>`;
    }
    if (next.status === "ready") {
      if (next.mode === "confirm") {
        return `<button class="btn btn-primary btn-sm" type="button" data-agents-action="step"${disabled}>${icon("play")}确认并执行「${esc(next.label)}」</button>`;
      }
      return `<button class="btn btn-primary btn-sm" type="button" data-agents-action="auto"${disabled}>${icon("play")}自动运行到关口</button>
        <button class="btn btn-secondary btn-sm" type="button" data-agents-action="step"${disabled}>${icon("arrow-right")}只执行「${esc(next.label)}」</button>`;
    }
    return `<span class="ag-muted ag-wait-note">${icon("clock")}等前一步完成</span>`;
  }

  function agentsGateCallout(data, next) {
    if (!next || !["waiting_human", "blocked"].includes(next.status)) return "";
    const projectId = encodeURIComponent(data.project.id);
    if (next.status === "waiting_human") {
      const isPublish = next.action === "publish";
      return `<div class="ag-gate ag-gate--human" role="status">
        <span class="ag-gate-icon">${icon("shield")}</span>
        <div><strong>${isPublish ? "轮到你发布" : "轮到你确认"}</strong><p>${esc(next.summary || (isPublish ? "选择账号与可见范围后逐条确认提交。" : "看片并决定通过或退回。"))} Agent 不会替你通过审核或自动发布。</p></div>
        <a class="btn btn-primary btn-sm" href="#/projects/${projectId}">${icon("arrow-right")}${isPublish ? "打开项目发布" : "打开项目审核"}</a>
      </div>`;
    }
    return `<div class="ag-gate ag-gate--blocked" role="status">
      <span class="ag-gate-icon">${icon("alert-triangle")}</span>
      <div><strong>「${esc(next.label)}」需要先处理</strong><p>${esc(next.error || next.summary || "请查看任务明细")}</p></div>
      <a class="btn btn-secondary btn-sm" href="#/projects/${projectId}">${icon("arrow-right")}打开项目查看</a>
    </div>`;
  }

  function agentsTeamSelect(team) {
    const teams = AGENTS_STATE.teamsView?.teams || [];
    const selected = team.team_id || "standard";
    const options = teams.map((item) => `<option value="${esc(item.id)}" ${item.id === selected ? "selected" : ""}>${esc(item.name)}${item.builtin ? "" : " · 自定义"}</option>`).join("");
    return `<label class="field ag-bind-field"><span class="field-label">团队方案</span>
      <span class="select-wrap"><select class="select-input select-input--sm" id="agents-bind-team" ${team.activity?.running ? "disabled" : ""}>${options}</select><span class="select-chevron">${icon("chevron-down")}</span></span>
      <a class="btn btn-ghost btn-sm" href="#/agents/teams/${encodeURIComponent(team.team_id || "standard")}">${icon("pen")}查看方案</a>
    </label>`;
  }

  function agentsBoardMain(data, projectItem) {
    const team = data.team;
    const blueprint = team.blueprint || {};
    const tasks = team.tasks || [];
    const activity = team.activity || null;
    const next = team.next_task || null;
    const busy = Boolean(AGENTS_STATE.busy || activity?.running);
    const done = tasks.filter((task) => ["done", "skipped"].includes(task.status)).length;
    const total = tasks.length;
    const percent = total ? Math.round(done * 100 / total) : 0;
    const [leaderStatus, leaderLabel] = agentsLeaderStatus(team);
    const leader = team.leader || (team.agents || []).find((agent) => agent.role === "leader") || {};
    const elapsed = activity?.running
      ? `<span class="work-elapsed ag-elapsed" data-work-since="${Number(Date.parse(activity.since)) || 0}"><span class="work-clock">${esc(elapsedSince(activity.since))}</span></span>`
      : "";
    return `
      <section class="ag-leader panel" aria-label="主 Agent">
        <div class="ag-leader-main">
          ${agentsAvatar({ ...leader, role: "leader" }, "ag-avatar--xl")}
          <div class="ag-leader-copy">
            <span class="overline">MAIN AGENT / 主 Agent</span>
            <h2 class="ag-leader-name">${esc(leader.name || "流程主管")}<span class="ag-role-chip">${esc(blueprint.name || "标准创作组")}</span></h2>
            <p class="ag-leader-duty">${esc(leader.duty || "")}</p>
            <p class="ag-leader-detail">${esc(agentsLeaderDetail(team))}</p>
            <p class="ag-leader-target">项目：<a class="text-link" href="#/projects/${esc(encodeURIComponent(data.project.id))}">${esc(data.project.title || data.project.name || data.project.id)}</a><span class="ag-sep">·</span>${esc(data.project.topic || "")}</p>
          </div>
          <div class="ag-leader-side">
            ${agentsStatusBadge(leaderStatus, leaderLabel)}
            ${elapsed}
            <div class="ag-progress-block"><div class="ag-progress-head"><span>任务进度</span><strong>${done}/${total}</strong></div><div class="ag-progress" role="progressbar" aria-valuemin="0" aria-valuemax="100" aria-valuenow="${percent}"><span style="width:${percent}%"></span></div></div>
          </div>
        </div>
        <div class="ag-leader-bar">
          ${agentsTeamSelect(team)}
          <div class="ag-actions">${agentsLeaderActions(data, next, activity, AGENTS_STATE.busy)}</div>
        </div>
        ${activity?.running ? `<p class="ag-live-line" role="status"><span class="spinner" aria-hidden="true"></span><span><strong>${esc(activity.agent_name || "子 Agent")}</strong> · ${esc(activity.label || activity.step_label || "正在执行")}</span>${activity.cancelling ? '<span class="ag-cancel-note">收到停止请求：当前步骤完成后停止</span>' : ""}</p>` : ""}
      </section>
      ${agentsGateCallout(data, next)}
      ${agentsPlanPanel(data)}
      ${agentsOrgPanel(team)}
      ${agentsRunPanel(team)}
    `;
  }

  function agentsBoardPage() {
    if (AGENTS_STATE.error && !AGENTS_STATE.overview) {
      return `<div class="agents-page" id="agents-page">${agentsPageHead("board")}
        <section class="panel"><div class="state-card"><div class="state-card-icon">${icon("alert-triangle")}</div><h2 class="state-card-title">无法读取智能体编排</h2><p class="state-card-text">${esc(AGENTS_STATE.error)}</p><div class="state-card-actions"><button class="btn btn-primary" type="button" data-agents-action="reload">${icon("refresh")}重试</button></div></div></section></div>`;
    }
    if (!AGENTS_STATE.overview) {
      return `<div class="agents-page" id="agents-page">${agentsPageHead("board")}
        <div class="state-card"><div class="loader-visual" style="margin-bottom:8px"><span class="loader-orbit"></span><span class="loader-orbit loader-orbit--two"></span><span class="loader-core">${icon("team")}</span></div><h2 class="state-card-title">正在读取智能体编排</h2><p class="state-card-text">汇总团队方案、项目任务与运行记录…</p></div></div>`;
    }
    const projects = AGENTS_STATE.overview.projects || [];
    if (!projects.length) {
      return `<div class="agents-page" id="agents-page">${agentsPageHead("board")}${agentsStatsStrip(AGENTS_STATE.overview.stats)}
        <section class="panel">${emptyStateHtml({ iconName: "team", kicker: "AGENT TEAM", title: "还没有可以编排的视频项目", text: "先创建一个视频项目，智能体团队就会为它生成任务清单。", actionsHtml: `<a class="btn btn-primary" href="#/projects">${icon("projects")}去项目页</a><button class="btn btn-secondary" type="button" data-action="new-project">${icon("plus")}新建视频</button>`, tile: true })}</section></div>`;
    }
    const item = projects.find((project) => project.id === AGENTS_STATE.projectId) || projects[0];
    const data = AGENTS_STATE.teamData && AGENTS_STATE.teamProjectId === item.id ? AGENTS_STATE.teamData : null;
    let main;
    if (AGENTS_STATE.teamError) {
      main = `<section class="panel"><div class="state-card"><div class="state-card-icon">${icon("alert-triangle")}</div><h2 class="state-card-title">无法读取这个项目的智能体</h2><p class="state-card-text">${esc(AGENTS_STATE.teamError)}</p><div class="state-card-actions"><button class="btn btn-primary" type="button" data-agents-action="reload">${icon("refresh")}重试</button></div></div></section>`;
    } else if (!data) {
      main = `<section class="panel"><p class="ag-loading"><span class="spinner"></span>正在读取项目任务清单…</p></section>`;
    } else {
      main = agentsBoardMain(data, item);
    }
    return `<div class="agents-page" id="agents-page" data-agents-page="board">
      ${agentsPageHead("board")}
      ${agentsStatsStrip(AGENTS_STATE.overview.stats)}
      <div class="ag-layout">
        <aside class="ag-side panel" aria-label="选择项目">
          <div class="panel-head"><div><div class="panel-kicker">PROJECTS / 项目</div><h2 class="panel-title panel-title-sm">选择要编排的项目</h2></div></div>
          <div class="panel-body"><ul class="ag-project-list">${projects.map((project) => agentsProjectItem(project, project.id === item.id)).join("")}</ul></div>
        </aside>
        <main class="ag-main">${main}</main>
      </div>
    </div>`;
  }

  function agentsTaskCard(task, index, context) {
    const status = task.status === "running" || (context.activity?.running && context.activity.stage === task.id) ? "running" : task.status;
    const isNext = context.nextId === task.id && !["done", "skipped"].includes(status) && !context.activity?.running;
    const isRunning = status === "running";
    const deps = (task.depends_on || []).map((id) => context.labelOf.get(id) || id);
    const modeLabel = agentsModeLabel(task.mode, task.action);
    const costLabel = AGENTS_COST_LABEL[task.cost] || task.cost;
    let displayLabel = task.status_label || agentsStepLabel(status);
    if (task.mode === "confirm" && task.status === "ready" && isNext) displayLabel = "等你确认";
    if (task.mode === "human" && task.status === "waiting_human") displayLabel = "等你确认";
    return `<li class="ag-task ag-task--${esc(status)}${isNext ? " is-next" : ""}${isRunning ? " is-running" : ""}">
      <div class="ag-task-marker" aria-hidden="true">${status === "done" ? icon("check") : status === "blocked" || status === "failed" ? icon("alert-triangle") : isRunning ? '<span class="spinner"></span>' : String(index + 1)}</div>
      <div class="ag-task-body">
        <div class="ag-task-head">
          <strong>${esc(task.label)}</strong>
          <span class="ag-chip">${icon("pen")}${esc(task.agent_name)}</span>
          <span class="ag-chip ag-chip--mode">${esc(modeLabel)}</span>
          <span class="ag-chip ag-chip--cost-${esc(task.cost)}">${esc(costLabel)}</span>
          ${task.optional ? '<span class="ag-chip ag-chip--soft">可选</span>' : ""}
          ${isNext ? '<span class="ag-chip ag-chip--next">下一步</span>' : ""}
        </div>
        ${task.description ? `<p class="ag-task-desc">${esc(task.description)}</p>` : ""}
        <div class="ag-task-meta">
          <span>动作 · ${esc(task.action_label || task.action)}</span>
          <span>${deps.length ? `依赖 · ${esc(deps.join("、"))}` : "无前置依赖"}</span>
          ${task.attempts ? `<span>已尝试 ${esc(task.attempts)} 次</span>` : ""}
          <span class="ag-status ag-status--${esc(agentsStatusKey(status))}">${esc(displayLabel)}</span>
        </div>
        ${task.summary ? `<p class="ag-task-summary">${esc(task.summary)}</p>` : ""}
        ${task.error ? `<p class="ag-task-error">${icon("alert-circle")}<span>${esc(task.error)}</span></p>` : ""}
      </div>
    </li>`;
  }

  function agentsPlanPanel(data) {
    const team = data.team;
    const tasks = team.tasks || [];
    const activity = team.activity || null;
    const next = team.next_task || null;
    const done = tasks.filter((task) => ["done", "skipped"].includes(task.status)).length;
    const labelOf = new Map(tasks.map((task) => [task.id, task.label]));
    const context = { nextId: next?.id || "", activity, labelOf };
    const suggestions = data.suggestions || [];
    return `<section class="panel ag-plan" aria-label="任务编排清单">
      <div class="panel-head"><div>
          <div class="panel-kicker">TASK DAG / 声明式任务</div>
          <h2 class="panel-title panel-title-sm">任务编排清单</h2>
          <p class="panel-sub">任务来自「${esc(team.blueprint?.name || "团队方案")}」，按依赖拓扑排序；完成状态来自真实产物与运行记录，不单独保存一份状态。</p>
        </div><span class="ag-plan-count">${done}/${tasks.length} 已完成</span></div>
      <div class="panel-body">
        <ol class="ag-tasks">${tasks.map((task, index) => agentsTaskCard(task, index, context)).join("")}</ol>
        ${suggestions.length ? `<details class="ag-suggestions"><summary>${icon("image")}查看 ${suggestions.length} 幕配图建议 <span class="ag-muted">（只有带「允许托管使用」标签的图片会被自动绑定）</span></summary>
          <ul>${suggestions.map((item) => `<li><strong>第 ${Number(item.scene) + 1} 幕 · ${esc(item.headline || "")}</strong><span>${esc(item.name || item.asset_id)} · ${esc(item.license || "未标注许可，请核实使用权")}</span></li>`).join("")}</ul></details>` : ""}
      </div>
    </section>`;
  }

  function agentsAgentCard(agent) {
    const tasks = agent.tasks || [];
    const statusKey = agentsStatusKey(agent.status === "human" ? "waiting_human" : agent.status === "working" ? "running" : agent.status === "waiting" ? "pending" : agent.status === "ready" ? "ready" : agent.status === "blocked" ? "failed" : agent.status === "done" ? "done" : "pending");
    const taskChips = tasks.map((task) => {
      const key = agentsStatusKey(task.status === "waiting_human" ? "waiting_human" : task.status === "running" ? "running" : task.status === "blocked" ? "failed" : task.status === "done" ? "done" : task.status === "skipped" ? "done" : "pending");
      return `<span class="ag-task-chip ag-task-chip--${esc(key)}" title="${esc(task.summary || task.error || agentsStepLabel(task.status))}">${esc(task.label)}</span>`;
    }).join("");
    return `<article class="ag-agent ag-agent--${esc(agentsStatusKey(agent.status === "human" ? "waiting_human" : agent.status === "working" ? "running" : agent.status))}${agent.role === "leader" ? " ag-agent--leader" : ""}">
      <div class="ag-agent-head">
        ${agentsAvatar(agent)}
        <div class="ag-agent-title">
          <div class="ag-agent-name-row"><strong>${esc(agent.name)}</strong><span class="ag-role-chip ag-role-chip--${esc(agent.role || "specialist")}">${agent.role === "leader" ? "主 Agent" : "子 Agent"}</span></div>
          <span class="ag-status ag-status--${esc(statusKey)}">${esc(agent.status_label || AGENTS_AGENT_STATUS[agent.status] || agent.status)}</span>
        </div>
      </div>
      <p class="ag-agent-duty">${esc(agent.duty || "")}</p>
      <p class="ag-agent-detail">${esc(agent.detail || "")}</p>
      ${taskChips ? `<div class="ag-task-chips">${taskChips}</div>` : ""}
      ${agent.instructions ? `<details class="ag-agent-note"><summary>职责说明</summary><p>${esc(agent.instructions)}</p></details>` : ""}
    </article>`;
  }

  function agentsTreeHtml(team) {
    const agents = team.agents || [];
    const leader = agents.find((agent) => agent.role === "leader");
    const childrenOf = (id) => agents.filter((agent) => (agent.reports_to || "") === (id || ""));
    const renderNode = (agent, depth) => {
      const children = childrenOf(agent.id);
      return `<li class="ag-node" data-depth="${depth}">
        ${agentsAgentCard(agent)}
        ${children.length ? `<ul class="ag-children">${children.map((child) => renderNode(child, depth + 1)).join("")}</ul>` : ""}
      </li>`;
    };
    const roots = agents.filter((agent) => !agent.reports_to);
    const ordered = leader ? [leader, ...roots.filter((agent) => agent.id !== leader.id)] : roots;
    return `<ul class="ag-tree">${ordered.map((root) => renderNode(root, 0)).join("")}</ul>`;
  }

  function agentsOrgPanel(team) {
    const agents = team.agents || [];
    const leader = agents.find((agent) => agent.role === "leader");
    const descendants = agents.filter((agent) => agent.role !== "leader");
    return `<section class="panel ag-org" aria-label="主子 Agent 层级">
      <div class="panel-head"><div>
          <div class="panel-kicker">HIERARCHY / 主子 Agent</div>
          <h2 class="panel-title panel-title-sm">主 Agent 与子 Agent</h2>
          <p class="panel-sub">${leader ? `主 Agent「${esc(leader.name)}」负责分派与检查；` : ""}${descendants.length} 个子 Agent 按汇报关系组成层级，每个 Agent 只看到自己的任务与交接。</p>
        </div><a class="btn btn-secondary btn-sm" href="#/agents/teams/${encodeURIComponent(team.team_id || "standard")}">${icon("pen")}调整团队方案</a></div>
      <div class="panel-body">${agents.length ? agentsTreeHtml(team) : `<p class="ag-muted">这个团队方案还没有启用的 Agent。</p>`}</div>
    </section>`;
  }

  function agentsRunPanel(team) {
    const run = team.run;
    const history = team.history || [];
    const handoffs = (team.handoffs || []).slice(-12).reverse();
    const events = (run?.events || []).slice().reverse();
    const steps = run?.steps || [];
    return `<section class="panel ag-runs" aria-label="运行记录与交接">
      <div class="panel-head"><div>
          <div class="panel-kicker">RUNS / 可观察性</div>
          <h2 class="panel-title panel-title-sm">交接与运行日志</h2>
          <p class="panel-sub">每次编排都保存步骤快照与事件日志，便于回看「谁把什么交给了谁」；中断或失败后会停下等你处理。</p>
        </div>${run ? agentsStatusBadge(run.status, agentsRunStatusLabel(run.status)) : ""}</div>
      <div class="panel-body">
        ${run ? `<div class="ag-run-current">
          <div class="ag-run-head"><strong>最近一次运行</strong><span class="ag-muted">${esc(run.mode === "auto" ? "自动运行" : "单步执行")} · ${esc(fmtDate(run.created_at))}${run.finished_at ? ` → ${esc(fmtDate(run.finished_at))}` : ""}</span></div>
          <p class="ag-run-summary">${esc(run.summary || "")}</p>
          ${run.error ? `<p class="ag-task-error">${icon("alert-circle")}<span>${esc(run.error)}</span></p>` : ""}
          ${steps.length ? `<details class="ag-run-steps" ${["failed", "waiting_confirm"].includes(run.status) ? "open" : ""}><summary>步骤快照 · ${steps.length} 项</summary>
            <ol>${steps.map((step) => `<li><span class="ag-status ag-status--${esc(agentsStatusKey(step.status))}">${esc(step.status === "waiting_human" ? "等你确认" : agentsStepLabel(step.status))}</span><strong>${esc(step.label)}</strong><span class="ag-muted">${esc(step.agent_name || "")}${step.attempts ? ` · 第 ${step.attempts} 次` : ""}</span>${step.summary ? `<p>${esc(step.summary)}</p>` : ""}${step.error ? `<p class="ag-task-error">${icon("alert-circle")}<span>${esc(step.error)}</span></p>` : ""}</li>`).join("")}</ol>
          </details>` : ""}
          ${events.length ? `<details class="ag-run-events" ${["failed", "waiting_human", "waiting_confirm"].includes(run.status) ? "open" : ""}><summary>事件日志 · ${events.length} 条</summary>
            <ol>${events.map((event) => `<li class="ag-event ag-event--${esc(event.kind)}"><time>${esc(fmtDate(event.at))}</time><span class="ag-event-agent">${esc(event.agent_name || "主 Agent")}</span><p>${esc(event.message)}</p></li>`).join("")}</ol>
          </details>` : ""}
        </div>` : `<p class="ag-muted">还没有运行记录。点击「执行下一步」或「自动运行到关口」开始。</p>`}
        ${handoffs.length ? `<div class="ag-handoffs"><h3>最近交接</h3><ol>${handoffs.map((handoff) => `<li><span>${esc(agentsAgentName(team, handoff.from || "director"))} → ${esc(agentsAgentName(team, handoff.to))}</span><p>${esc(handoff.message)}</p><time>${esc(fmtDate(handoff.at))}</time></li>`).join("")}</ol></div>` : ""}
        ${history.length ? `<details class="ag-history"><summary>历史运行 · ${history.length} 次</summary><ol>${history.map((item) => `<li><div class="ag-history-head"><strong>${esc(agentsRunStatusLabel(item.status))}</strong><span class="ag-muted">${esc(item.mode === "auto" ? "自动运行" : "单步执行")} · ${esc(fmtDate(item.created_at))}</span></div><p>${esc(item.summary || item.error || "")}</p></li>`).join("")}</ol></details>` : ""}
      </div>
    </section>`;
  }

  // ------------------------------------------------------------------
  // Team blueprint list / detail / editor
  // ------------------------------------------------------------------

  function agentsTeamCard(team) {
    const agents = team.agents || [];
    const leader = agents.find((agent) => agent.role === "leader");
    const specialists = agents.filter((agent) => agent.role !== "leader" && agent.enabled !== false);
    const tasks = team.tasks || [];
    const enabledTasks = tasks.filter((task) => task.enabled !== false).length;
    const projectName = AGENTS_STATE.teamData?.project?.title || AGENTS_STATE.projectId || "";
    return `<article class="ag-team-card${team.builtin ? " is-builtin" : ""}">
      <div class="ag-team-card-head">
        <div>
          <div class="ag-team-badges"><span class="ag-chip ag-chip--${team.builtin ? "builtin" : "custom"}">${team.builtin ? "内置方案" : "自定义方案"}</span><span class="ag-chip ag-chip--soft">${team.pattern === "sequential" ? "顺序执行" : "主子层级"}</span></div>
          <h2 class="ag-team-card-title"><a href="#/agents/teams/${encodeURIComponent(team.id)}">${esc(team.name)}</a></h2>
        </div>
        <code class="code-chip">${esc(team.id)}</code>
      </div>
      <p class="ag-team-card-desc">${esc(team.description || "还没有说明。")}</p>
      <div class="ag-team-card-stats"><span>${icon("projects")}${agents.length} 个 Agent</span><span>${icon("check-circle")}${enabledTasks} / ${tasks.length} 个启用任务</span></div>
      <div class="ag-team-chain" aria-label="Agent 列表">${leader ? `${agentsAvatar(leader)}<strong>${esc(leader.name)}</strong>` : ""}${specialists.length ? `<span class="ag-chain-arrow">→</span>${specialists.map((agent) => `<span class="ag-chain-agent">${esc(agent.name)}</span>`).join("")}` : ""}</div>
      <div class="ag-team-card-actions">
        <a class="btn btn-secondary btn-sm" href="#/agents/teams/${encodeURIComponent(team.id)}">${icon(team.builtin ? "document" : "pen")}${team.builtin ? "查看方案" : "编辑方案"}</a>
        <button class="btn btn-secondary btn-sm" type="button" data-agents-action="copy-team" data-id="${esc(team.id)}">${icon("plus")}复制</button>
        ${AGENTS_STATE.projectId ? `<button class="btn btn-ghost btn-sm" type="button" data-agents-action="apply-team" data-id="${esc(team.id)}">${icon("arrow-right")}应用到${projectName ? `「${esc(projectName)}」` : "当前项目"}</button>` : ""}
        ${team.builtin ? "" : `<button class="btn btn-ghost btn-sm ag-danger" type="button" data-agents-action="delete-team" data-id="${esc(team.id)}">${icon("trash")}删除</button>`}
      </div>
    </article>`;
  }

  function agentsTeamReadOnlyPage(team) {
    const agents = team.agents || [];
    const tasks = team.tasks || [];
    const labelOf = new Map(tasks.map((task) => [task.id, task.label]));
    return `<div class="agents-page" id="agents-page" data-agents-page="teams">
      ${agentsPageHead("teams")}
      <div class="ag-team-detail">
        <a class="back-link" href="#/agents/teams">${icon("arrow-left")}全部团队方案</a>
        <section class="panel">
          <div class="panel-head"><div>
            <div class="ag-team-badges"><span class="ag-chip ag-chip--builtin">内置方案</span><span class="ag-chip ag-chip--soft">${team.pattern === "sequential" ? "顺序执行" : "主子层级"}</span><code class="code-chip">${esc(team.id)}</code></div>
            <h1 class="panel-title">${esc(team.name)}</h1>
            <p class="panel-sub">${esc(team.description || "")}</p>
          </div><div class="ag-actions">
            <button class="btn btn-primary btn-sm" type="button" data-agents-action="copy-team" data-id="${esc(team.id)}">${icon("plus")}复制并编辑</button>
            ${AGENTS_STATE.projectId ? `<button class="btn btn-secondary btn-sm" type="button" data-agents-action="apply-team" data-id="${esc(team.id)}">${icon("arrow-right")}应用到当前项目</button>` : ""}
          </div></div>
        </section>
        <section class="panel">
          <div class="panel-head"><div><div class="panel-kicker">AGENTS / 成员</div><h2 class="panel-title panel-title-sm">主 Agent 与子 Agent（${agents.length}）</h2></div></div>
          <div class="panel-body"><ul class="ag-readonly-list">${agents.map((agent) => `<li>
            <div class="ag-agent-head">${agentsAvatar(agent)}<div class="ag-agent-title"><div class="ag-agent-name-row"><strong>${esc(agent.name)}</strong><span class="ag-role-chip ag-role-chip--${esc(agent.role)}">${agent.role === "leader" ? "主 Agent" : "子 Agent"}</span><code class="code-chip">${esc(agent.id)}</code>${agent.enabled === false ? '<span class="ag-chip ag-chip--soft">已停用</span>' : ""}</div><span class="ag-muted">${agent.role === "leader" ? "编排与分派" : `汇报给 ${esc(agentsAgentName(team, agent.reports_to))}`}</span></div></div>
            <p class="ag-agent-duty">${esc(agent.duty || "")}</p>
            ${agent.instructions ? `<p class="ag-agent-detail">${esc(agent.instructions)}</p>` : ""}
          </li>`).join("")}</ul></div>
        </section>
        <section class="panel">
          <div class="panel-head"><div><div class="panel-kicker">TASKS / 声明式任务</div><h2 class="panel-title panel-title-sm">任务清单与依赖（${tasks.length}）</h2><p class="panel-sub">人工审核与发布固定为「人工关口」：Agent 不会替你通过审核或自动发布。</p></div></div>
          <div class="panel-body"><ol class="ag-readonly-tasks">${tasks.map((task, index) => {
            const info = agentsActionInfo(task.action);
            return `<li class="${task.enabled === false ? "is-disabled" : ""}">
              <span class="ag-task-order">${index + 1}</span>
              <div>
                <div class="ag-task-head"><strong>${esc(task.label)}</strong><span class="ag-chip">${icon("pen")}${esc(agentsAgentName(team, task.agent))}</span><span class="ag-chip ag-chip--mode">${esc(agentsModeLabel(task.mode, task.action))}</span><span class="ag-chip ag-chip--cost-${esc(info?.cost || "local")}">${esc(AGENTS_COST_LABEL[info?.cost] || "")}</span>${task.optional ? '<span class="ag-chip ag-chip--soft">可选</span>' : ""}${task.enabled === false ? '<span class="ag-chip ag-chip--soft">已停用</span>' : ""}</div>
                <p class="ag-task-desc">${esc(task.description || info?.description || "")}</p>
                <div class="ag-task-meta"><span>动作 · ${esc(agentsActionLabel(task.action))}</span><span>${(task.depends_on || []).length ? `依赖 · ${esc(task.depends_on.map((id) => labelOf.get(id) || id).join("、"))}` : "无前置依赖"}</span></div>
              </div>
            </li>`;
          }).join("")}</ol></div>
        </section>
      </div>
    </div>`;
  }

  function agentsEditorAgents(draft) {
    const agents = draft.agents || [];
    const leader = agents.find((agent) => agent.role === "leader");
    return agents.map((agent, index) => {
      const isLeader = agent.role === "leader";
      const reportsOptions = agents
        .filter((item) => item.id !== agent.id)
        .map((item) => `<option value="${esc(item.id)}" ${agent.reports_to === item.id ? "selected" : ""}>${esc(item.name || item.id)}${item.role === "leader" ? "（主 Agent）" : ""}</option>`)
        .join("");
      return `<li class="ag-edit-row" data-agent-index="${index}">
        <div class="ag-edit-row-head">
          ${agentsAvatar(agent)}
          <div class="ag-edit-row-title"><strong>${esc(agent.name || agent.id)}</strong><code class="code-chip">${esc(agent.id)}</code></div>
          <label class="ag-inline-check"><input type="checkbox" data-agent-field="enabled" ${agent.enabled !== false ? "checked" : ""} ${isLeader ? "disabled" : ""}><span>启用</span></label>
          ${isLeader ? '<span class="ag-role-chip ag-role-chip--leader">主 Agent</span>' : `<button class="btn btn-ghost btn-sm" type="button" data-agents-action="remove-agent" data-index="${index}">${icon("trash")}移除</button>`}
        </div>
        <div class="field-grid ag-edit-grid">
          <label class="field"><span class="field-label">名称</span><input class="text-input" type="text" data-agent-field="name" maxlength="24" value="${esc(agent.name || "")}" placeholder="例如：脚本分镜"></label>
          <label class="field"><span class="field-label">角色</span><span class="select-wrap"><select class="select-input" data-agent-field="role" ${isLeader ? "disabled" : ""}><option value="leader" ${isLeader ? "selected" : ""}>主 Agent（编排）</option><option value="specialist" ${!isLeader ? "selected" : ""}>子 Agent（执行）</option></select><span class="select-chevron">${icon("chevron-down")}</span></span></label>
          <label class="field"><span class="field-label">汇报对象</span><span class="select-wrap"><select class="select-input" data-agent-field="reports_to" ${isLeader ? "disabled" : ""}><option value="">${isLeader ? "无（团队主 Agent）" : "请选择汇报对象"}</option>${isLeader ? "" : reportsOptions}</select><span class="select-chevron">${icon("chevron-down")}</span></span></label>
          <label class="field"><span class="field-label">职责（一句话）</span><input class="text-input" type="text" data-agent-field="duty" maxlength="80" value="${esc(agent.duty || "")}" placeholder="决定这个 Agent 负责什么"></label>
        </div>
        <label class="field"><span class="field-label">工作指令（随任务一起交给 Agent）</span><textarea class="text-area ag-textarea-sm" data-agent-field="instructions" maxlength="2000" rows="2" placeholder="补充这个 Agent 的工作方式、边界与注意事项">${esc(agent.instructions || "")}</textarea></label>
      </li>`;
    }).join("");
  }

  function agentsEditorTasks(draft) {
    const actions = AGENTS_STATE.teamsView?.actions || [];
    const agents = draft.agents || [];
    const tasks = draft.tasks || [];
    const leader = agents.find((agent) => agent.role === "leader");
    return tasks.map((task, index) => {
      const info = agentsActionInfo(task.action);
      const actionOptions = actions.map((item) => `<option value="${esc(item.id)}" ${item.id === task.action ? "selected" : ""}>${esc(item.label)}${item.human_gate ? " · 人工关口" : item.cost === "paid" ? " · 可能计费" : " · 本地"}</option>`).join("");
      const agentOptions = agents.map((agent) => `<option value="${esc(agent.id)}" ${task.agent === agent.id ? "selected" : ""}>${esc(agent.name || agent.id)}${agent.role === "leader" ? "（主 Agent）" : ""}</option>`).join("");
      const modeSelect = info?.human_gate
        ? `<select class="select-input" data-task-field="mode" disabled><option value="human" selected>人工关口（只能由你操作）</option></select>`
        : `<select class="select-input" data-task-field="mode"><option value="auto" ${task.mode !== "confirm" ? "selected" : ""}>自动执行</option><option value="confirm" ${task.mode === "confirm" ? "selected" : ""}>执行前需要我确认</option></select>`;
      const deps = tasks.filter((item) => item.id !== task.id).map((item) => `<label class="ag-dep-check"><input type="checkbox" data-task-field="depends_on" data-dep="${esc(item.id)}" ${(task.depends_on || []).includes(item.id) ? "checked" : ""}><span>${esc(item.label || item.id)}</span></label>`).join("");
      return `<li class="ag-edit-row" data-task-index="${index}">
        <div class="ag-edit-row-head">
          <span class="ag-task-order">${index + 1}</span>
          <div class="ag-edit-row-title"><strong>${esc(task.label || "未命名任务")}</strong><code class="code-chip">${esc(task.id)}</code>${info ? `<span class="ag-chip ag-chip--cost-${esc(info.cost)}">${esc(AGENTS_COST_LABEL[info.cost] || info.cost)}</span>` : ""}</div>
          <div class="ag-edit-row-tools">
            <button class="btn btn-ghost btn-sm" type="button" data-agents-action="move-task" data-index="${index}" data-dir="-1" ${index === 0 ? "disabled" : ""} aria-label="上移任务">↑ 上移</button>
            <button class="btn btn-ghost btn-sm" type="button" data-agents-action="move-task" data-index="${index}" data-dir="1" ${index === tasks.length - 1 ? "disabled" : ""} aria-label="下移任务">↓ 下移</button>
            <button class="btn btn-ghost btn-sm" type="button" data-agents-action="remove-task" data-index="${index}">${icon("trash")}移除</button>
          </div>
        </div>
        <div class="field-grid ag-edit-grid">
          <label class="field"><span class="field-label">任务名称</span><input class="text-input" type="text" data-task-field="label" maxlength="24" value="${esc(task.label || "")}"></label>
          <label class="field"><span class="field-label">动作（真实能力）</span><span class="select-wrap"><select class="select-input" data-task-field="action">${actionOptions}</select><span class="select-chevron">${icon("chevron-down")}</span></span></label>
          <label class="field"><span class="field-label">负责 Agent</span><span class="select-wrap"><select class="select-input" data-task-field="agent">${agentOptions}</select><span class="select-chevron">${icon("chevron-down")}</span></span></label>
          <label class="field"><span class="field-label">执行方式</span><span class="select-wrap">${modeSelect}<span class="select-chevron">${icon("chevron-down")}</span></span></label>
        </div>
        <label class="field"><span class="field-label">任务说明</span><input class="text-input" type="text" data-task-field="description" maxlength="200" value="${esc(task.description || "")}"></label>
        <div class="ag-edit-deps"><span class="field-label">依赖任务（全部完成后才会执行；留空表示可立即开始）</span><div class="ag-dep-checks">${deps || '<span class="ag-muted">没有其他任务</span>'}</div></div>
        <div class="ag-edit-checkrow">
          <label class="ag-inline-check"><input type="checkbox" data-task-field="optional" ${task.optional ? "checked" : ""}><span>可选任务（失败时跳过，不阻塞后续）</span></label>
          <label class="ag-inline-check"><input type="checkbox" data-task-field="enabled" ${task.enabled !== false ? "checked" : ""}><span>启用</span></label>
        </div>
      </li>`;
    }).join("");
  }

  function agentsTeamEditorPage(draft, isNew) {
    const agents = draft.agents || [];
    const tasks = draft.tasks || [];
    return `<div class="agents-page" id="agents-page" data-agents-page="teams">
      ${agentsPageHead("teams")}
      <form class="ag-team-editor" data-agents-editor novalidate>
        <div class="ag-team-detail">
          <a class="back-link" href="#/agents/teams">${icon("arrow-left")}全部团队方案</a>
          <section class="panel">
            <div class="panel-head"><div>
              <div class="panel-kicker">${isNew ? "NEW TEAM / 新建团队方案" : "EDIT TEAM / 编辑团队方案"}</div>
              <h1 class="panel-title">${esc(isNew ? "设计你的 Agent Team" : draft.name || "团队方案")}</h1>
              <p class="panel-sub">声明式配置：先定义主 Agent 和子 Agent，再用任务与依赖描述工作流。人工审核与发布固定为人工关口，不能交给 Agent 自动执行。</p>
            </div><code class="code-chip">${esc(draft.id || "保存后生成 ID")}</code></div>
            <div class="panel-body">
              <div class="field-grid ag-edit-grid">
                <label class="field"><span class="field-label">方案名称</span><input class="text-input" type="text" maxlength="40" data-team-field="name" value="${esc(draft.name || "")}" placeholder="例如：标准创作组"></label>
                <label class="field"><span class="field-label">协作模式</span><span class="select-wrap"><select class="select-input" data-team-field="pattern"><option value="hierarchical" ${draft.pattern !== "sequential" ? "selected" : ""}>hierarchical · 主子层级（主 Agent 分派）</option><option value="sequential" ${draft.pattern === "sequential" ? "selected" : ""}>sequential · 顺序执行</option></select><span class="select-chevron">${icon("chevron-down")}</span></span></label>
              </div>
              <label class="field"><span class="field-label">方案说明</span><textarea class="text-area ag-textarea-sm" maxlength="300" rows="2" data-team-field="description" placeholder="这个团队适合什么场景、由谁负责什么">${esc(draft.description || "")}</textarea></label>
            </div>
          </section>
          <section class="panel">
            <div class="panel-head"><div><div class="panel-kicker">AGENTS / 成员</div><h2 class="panel-title panel-title-sm">主 Agent 与子 Agent（${agents.length}）</h2><p class="panel-sub">每个团队有且仅有 1 个主 Agent；子 Agent 通过「汇报对象」组成层级。</p></div><button class="btn btn-secondary btn-sm" type="button" data-agents-action="add-agent">${icon("plus")}添加 Agent</button></div>
            <div class="panel-body"><ol class="ag-edit-list">${agentsEditorAgents(draft)}</ol></div>
          </section>
          <section class="panel">
            <div class="panel-head"><div><div class="panel-kicker">TASKS / 任务与依赖</div><h2 class="panel-title panel-title-sm">任务编排（${tasks.length}）</h2><p class="panel-sub">每个任务绑定一个真实动作和负责 Agent；依赖全部完成后才会执行。人工关口只能设为「人工」。</p></div><button class="btn btn-secondary btn-sm" type="button" data-agents-action="add-task">${icon("plus")}添加任务</button></div>
            <div class="panel-body"><ol class="ag-edit-list">${agentsEditorTasks(draft)}</ol></div>
          </section>
          <div class="ag-editor-foot panel">
            <div id="agents-draft-error" class="form-alert" ${AGENTS_STATE.draftError ? "" : "hidden"}>${AGENTS_STATE.draftError ? `${icon("alert-circle")}<span>${esc(AGENTS_STATE.draftError)}</span>` : ""}</div>
            <div class="ag-editor-actions">
              <a class="btn btn-secondary" href="#/agents/teams">取消</a>
              <button class="btn btn-primary" type="button" data-agents-action="save-team" ${AGENTS_STATE.draftBusy ? "disabled" : ""}>${AGENTS_STATE.draftBusy ? '<span class="spinner"></span>保存中…' : `${icon("check")}保存方案`}</button>
            </div>
            <p class="ag-muted ag-editor-tip">${icon("shield")}保存只写入本地工作区。执行编排时才会调用已配置的模型、配音或渲染能力，可能产生费用；人工审核与发布始终需要你亲自操作。</p>
          </div>
        </div>
      </form>
    </div>`;
  }

  function agentsTeamsPage() {
    const route = STATE.route;
    const head = agentsPageHead("teams");
    if (AGENTS_STATE.error && !AGENTS_STATE.teamsView) {
      return `<div class="agents-page" id="agents-page">${head}<section class="panel"><div class="state-card"><div class="state-card-icon">${icon("alert-triangle")}</div><h2 class="state-card-title">无法读取团队方案</h2><p class="state-card-text">${esc(AGENTS_STATE.error)}</p><div class="state-card-actions"><button class="btn btn-primary" type="button" data-agents-action="reload">${icon("refresh")}重试</button></div></div></section></div>`;
    }
    if (!AGENTS_STATE.teamsView) {
      return `<div class="agents-page" id="agents-page">${head}<div class="state-card"><div class="loader-visual" style="margin-bottom:8px"><span class="loader-orbit"></span><span class="loader-orbit loader-orbit--two"></span><span class="loader-core">${icon("team")}</span></div><h2 class="state-card-title">正在读取团队方案</h2><p class="state-card-text">加载内置与自定义的 Agent Team 蓝图…</p></div></div>`;
    }
    if (route.id) {
      if (route.id === "new") {
        const draft = AGENTS_STATE.draft;
        if (!draft) {
          return `<div class="agents-page" id="agents-page">${head}<section class="panel"><div class="state-card"><h2 class="state-card-title">无法新建团队方案</h2><p class="state-card-text">没有找到可作为起点的内置团队方案。</p><div class="state-card-actions"><a class="btn btn-secondary" href="#/agents/teams">返回团队方案</a></div></div></section></div>`;
        }
        return agentsTeamEditorPage(draft, true);
      }
      const team = agentsTeamById(route.id);
      if (!team) {
        return `<div class="agents-page" id="agents-page">${head}<section class="panel"><div class="state-card"><h2 class="state-card-title">团队方案不存在</h2><p class="state-card-text">这个方案可能已被删除，或者链接已经过期。</p><div class="state-card-actions"><a class="btn btn-primary" href="#/agents/teams">${icon("arrow-left")}返回团队方案</a></div></div></section></div>`;
      }
      if (team.builtin) return agentsTeamReadOnlyPage(team);
      if (!AGENTS_STATE.draft || AGENTS_STATE.draftKey !== team.id) {
        AGENTS_STATE.draft = JSON.parse(JSON.stringify(team));
        AGENTS_STATE.draftKey = team.id;
        AGENTS_STATE.draftError = "";
      }
      return agentsTeamEditorPage(AGENTS_STATE.draft, false);
    }
    const teams = AGENTS_STATE.teamsView.teams || [];
    return `<div class="agents-page" id="agents-page" data-agents-page="teams">
      ${head}
      <p class="ag-team-intro">团队方案采用声明式蓝图：主 Agent 负责编排，子 Agent 各有职责，任务按依赖关系组合，人工审核与发布固定为人工关口。可以复制内置方案后按需调整，再应用到项目。</p>
      <div class="ag-team-grid">${teams.map(agentsTeamCard).join("")}</div>
    </div>`;
  }

  // ------------------------------------------------------------------
  // Editor state sync and actions
  // ------------------------------------------------------------------

  function agentsCollectEditor(root = document) {
    const form = root?.querySelector?.("[data-agents-editor]");
    const draft = AGENTS_STATE.draft;
    if (!form || !draft) return draft;
    for (const el of form.querySelectorAll("[data-team-field]")) {
      draft[el.dataset.teamField] = el.value;
    }
    const previousAgents = draft.agents || [];
    draft.agents = [...form.querySelectorAll("[data-agent-index]")].map((row) => {
      const index = Number(row.dataset.agentIndex);
      const base = previousAgents[index] || {};
      const next = { ...base };
      for (const el of row.querySelectorAll("[data-agent-field]")) {
        const field = el.dataset.agentField;
        if (field === "role") continue;
        if (field === "reports_to") {
          next.reports_to = el.value || undefined;
          continue;
        }
        next[field] = el.type === "checkbox" ? el.checked : el.value;
      }
      next.id = base.id;
      next.role = base.role;
      if (!next.reports_to) delete next.reports_to;
      return next;
    });
    const previousTasks = draft.tasks || [];
    draft.tasks = [...form.querySelectorAll("[data-task-index]")].map((row) => {
      const index = Number(row.dataset.taskIndex);
      const base = previousTasks[index] || {};
      const next = { ...base, depends_on: [] };
      for (const el of row.querySelectorAll("[data-task-field]")) {
        const field = el.dataset.taskField;
        if (field === "depends_on") {
          if (el.checked) next.depends_on.push(el.dataset.dep);
          continue;
        }
        if (field === "optional" || field === "enabled") {
          next[field] = el.checked;
          continue;
        }
        next[field] = el.value;
      }
      next.id = base.id;
      return next;
    });
    return draft;
  }

  function agentsUniqueId(prefix, existing, start) {
    const taken = new Set(existing || []);
    let n = start;
    let id = `${prefix}-${n}`;
    while (taken.has(id)) {
      n += 1;
      id = `${prefix}-${n}`;
    }
    return id;
  }

  function agentsEditorChange(event) {
    const target = event.target;
    if (!target?.closest?.("[data-agents-editor]")) return;
    agentsCollectEditor();
    const draft = AGENTS_STATE.draft;
    if (!draft) return;
    if (target.matches("[data-agent-field=role]")) {
      const index = Number(target.closest("[data-agent-index]")?.dataset.agentIndex);
      const agent = draft.agents?.[index];
      if (!agent) return;
      if (target.value === "leader") {
        draft.agents.forEach((item, i) => {
          if (i === index) {
            item.role = "leader";
            delete item.reports_to;
            item.enabled = true;
          } else {
            item.role = "specialist";
            if (!item.reports_to || item.reports_to === item.id) item.reports_to = agent.id;
          }
        });
      }
      AGENTS_STATE.draftError = "";
      render();
      return;
    }
    if (target.matches("[data-task-field=action]")) {
      const index = Number(target.closest("[data-task-index]")?.dataset.taskIndex);
      const task = draft.tasks?.[index];
      if (!task) return;
      const info = agentsActionInfo(target.value);
      if (info?.human_gate) task.mode = "human";
      else if (!["auto", "confirm"].includes(task.mode)) task.mode = "auto";
      AGENTS_STATE.draftError = "";
      render();
    }
  }

  async function agentsSaveDraft() {
    if (AGENTS_STATE.draftBusy) return;
    const draft = agentsCollectEditor();
    if (!draft) return;
    AGENTS_STATE.draftError = "";
    AGENTS_STATE.draftBusy = true;
    render();
    try {
      const response = await api("/api/teams", { method: "POST", body: draft });
      const team = response.team;
      AGENTS_STATE.draftBusy = false;
      AGENTS_STATE.teamsView = {
        ...(AGENTS_STATE.teamsView || { actions: [], default_team_id: "standard" }),
        teams: response.teams || AGENTS_STATE.teamsView?.teams || [],
      };
      AGENTS_STATE.draft = JSON.parse(JSON.stringify(team));
      AGENTS_STATE.draftKey = team.id;
      AGENTS_STATE.draftError = "";
      toast(`团队方案「${team.name}」已保存。`, "success", "已保存");
      const target = `#/agents/teams/${encodeURIComponent(team.id)}`;
      if (location.hash !== target) location.hash = target;
      else render();
    } catch (error) {
      AGENTS_STATE.draftBusy = false;
      AGENTS_STATE.draftError = error.message || String(error);
      render();
    }
  }

  function agentsCopyTeam(id) {
    const team = agentsTeamById(id);
    if (!team) return;
    const copy = JSON.parse(JSON.stringify(team));
    copy.id = "";
    copy.builtin = false;
    copy.name = `${team.name} · 副本`.slice(0, 40);
    copy.description = `基于「${team.name}」复制，可继续调整。`.slice(0, 300);
    AGENTS_STATE.draft = copy;
    AGENTS_STATE.draftKey = "__new__";
    AGENTS_STATE.draftError = "";
    if (location.hash === "#/agents/teams/new") render();
    else location.hash = "#/agents/teams/new";
  }

  async function agentsApplyTeam(teamId) {
    let projectId = AGENTS_STATE.projectId;
    if (!projectId && !AGENTS_STATE.overview) {
      try {
        await agentsLoadOverview();
      } catch (_) {
        /* handled below */
      }
    }
    projectId = projectId || AGENTS_STATE.overview?.projects?.[0]?.id || "";
    if (!projectId) {
      toast("还没有视频项目可以应用团队方案，请先创建项目。", "warning");
      return;
    }
    try {
      const data = await api(`/api/projects/${encodeURIComponent(projectId)}/team/bind`, {
        method: "POST",
        body: { team_id: teamId },
      });
      AGENTS_STATE.projectId = projectId;
      AGENTS_STATE.teamData = data;
      AGENTS_STATE.teamProjectId = projectId;
      AGENTS_STATE.teamSig = agentsSignature(data);
      agentsPatchOverviewItem(projectId, data);
      const team = agentsTeamById(teamId);
      toast(`已把「${team?.name || teamId}」应用到当前项目。`, "success", "已绑定");
      const target = `#/agents/projects/${encodeURIComponent(projectId)}`;
      if (location.hash !== target) location.hash = target;
      else render();
    } catch (error) {
      toast(error.message || String(error), "error", "应用失败");
    }
  }

  function agentsAskDeleteTeam(id) {
    const team = agentsTeamById(id);
    if (!team || team.builtin) return;
    confirmDialog({
      eyebrow: "团队方案",
      title: `删除「${team.name}」？`,
      lead: "删除后，绑定该方案的项目会自动回到「标准创作组」。已经产生的运行记录会保留在各自项目里。",
      note: "此操作只影响本地工作区里的自定义团队方案。",
      confirmLabel: "删除方案",
      danger: true,
      onConfirm: async () => {
        await api(`/api/teams/${encodeURIComponent(id)}`, { method: "DELETE" });
        try {
          await agentsLoadLibrary();
        } catch (_) {
          /* keep the local list below as fallback */
        }
        if (AGENTS_STATE.draftKey === id) {
          AGENTS_STATE.draft = null;
          AGENTS_STATE.draftKey = "";
        }
        toast(`已删除团队方案「${team.name}」。`, "success");
        if (location.hash !== "#/agents/teams") location.hash = "#/agents/teams";
        else render();
      },
    });
  }

  async function agentsBindTeam(teamId) {
    const projectId = AGENTS_STATE.projectId;
    if (!projectId) return;
    try {
      const data = await api(`/api/projects/${encodeURIComponent(projectId)}/team/bind`, {
        method: "POST",
        body: { team_id: teamId },
      });
      AGENTS_STATE.teamData = data;
      AGENTS_STATE.teamProjectId = projectId;
      AGENTS_STATE.teamSig = agentsSignature(data);
      AGENTS_STATE.teamError = "";
      agentsPatchOverviewItem(projectId, data);
      const team = agentsTeamById(teamId);
      toast(`已切换团队方案为「${team?.name || teamId}」。任务清单已刷新。`, "success", "已绑定");
      render();
    } catch (error) {
      toast(error.message || String(error), "error", "切换失败");
      render();
    }
  }

  function agentsConfirmRun(mode) {
    if (AGENTS_STATE.busy) return;
    const data = AGENTS_STATE.teamData;
    const team = data?.team;
    const next = team?.next_task;
    if (!data || !team) return;
    if (team.activity?.running) {
      toast("智能体正在运行，请等待当前任务完成。", "info");
      return;
    }
    if (!next) {
      toast("任务清单已全部完成，没有可执行的步骤。", "info");
      return;
    }
    if (!["ready", "blocked"].includes(next.status) || next.mode === "human") {
      toast("当前没有可以自动执行的步骤，请查看任务明细或到项目中处理。", "info");
      return;
    }
    if (mode === "auto" && next.mode === "confirm") {
      toast("下一步设置为执行前确认，请使用「确认并执行」。", "info");
      return;
    }
    const tasks = team.tasks || [];
    const startIndex = tasks.findIndex((task) => task.id === next.id);
    const laterAuto = [];
    for (const task of tasks.slice(startIndex + 1)) {
      if (task.mode !== "auto" || task.human_gate) break;
      if (["pending", "ready"].includes(task.status)) laterAuto.push(task.label);
    }
    const rows = [
      ["项目", data.project.title || data.project.name || data.project.id],
      ["团队方案", team.blueprint?.name || team.team_id],
      [mode === "auto" ? "接下来执行" : "本次执行", `${next.label} · ${next.agent_name}（${next.action_label || next.action}）`],
    ];
    if (mode === "auto") {
      rows.push(["随后自动执行", laterAuto.join(" → ") || "无，只执行当前这一步"]);
      rows.push(["何时停下", "需要你确认的步骤、人工审核、发布、失败或出错"]);
    }
    if (next.cost === "paid") rows.push(["费用提示", "这一步可能调用已配置的模型或配音服务并产生费用。"]);
    else if (next.cost === "local") rows.push(["费用提示", "这一步在本机完成，不调用在线模型或配音。"]);
    const title = mode === "auto"
      ? "让智能体自动运行到关口？"
      : (next.mode === "confirm" ? `确认并执行「${next.label}」？` : `执行「${next.label}」？`);
    const note = mode === "auto"
      ? "自动运行只执行团队方案里的自动任务；遇到需要确认的步骤、人工审核、发布会停下并交还给你，不会自动通过审核或发布。失败也会立刻停下，不会自动重复调用可能计费的服务。"
      : "只执行当前这一步；完成后会停下，等你决定下一步。Agent 不会替你通过审核或自动发布。失败不会自动重试。";
    confirmDialog({
      eyebrow: mode === "auto" ? "自动运行" : "单步执行",
      title,
      lead: `使用「${team.blueprint?.name || "当前团队"}」的任务清单，每一步都基于项目的真实产物推进。`,
      rows,
      note,
      confirmLabel: mode === "auto" ? "开始自动运行" : (next.mode === "confirm" ? "确认并执行" : "执行这一步"),
      onConfirm: () => agentsStartRun(mode),
    });
  }

  async function agentsStartRun(mode) {
    const projectId = AGENTS_STATE.projectId;
    const data = AGENTS_STATE.teamData;
    if (!projectId || !data || AGENTS_STATE.busy) return;
    AGENTS_STATE.busy = true;
    render();
    try {
      await api(`/api/projects/${encodeURIComponent(projectId)}/team/orchestrate`, {
        method: "POST",
        body: { mode, revision: data.revision },
      });
      toast(mode === "auto" ? "已开始自动运行；遇到人工关口或失败会停下。" : "已开始执行这一步。", "info", "智能体编排");
    } finally {
      AGENTS_STATE.busy = false;
      if (STATE.route.view === "agents" && STATE.route.tab !== "teams" && AGENTS_STATE.projectId === projectId) {
        await agentsLoadTeamFor(projectId, { silent: true });
      } else {
        render();
      }
    }
  }

  async function agentsCancelRun() {
    const projectId = AGENTS_STATE.projectId;
    if (!projectId) return;
    try {
      await api(`/api/projects/${encodeURIComponent(projectId)}/team/cancel`, { method: "POST", body: {} });
      if (AGENTS_STATE.teamData?.team) {
        const team = AGENTS_STATE.teamData.team;
        AGENTS_STATE.teamData = {
          ...AGENTS_STATE.teamData,
          team: {
            ...team,
            activity: team.activity ? { ...team.activity, cancelling: true } : team.activity,
          },
        };
        AGENTS_STATE.teamSig = agentsSignature(AGENTS_STATE.teamData);
      }
      toast("已请求停止排队；当前步骤完成后会停下并保留结果。", "info", "智能体编排");
      render();
      agentsSchedulePoll();
    } catch (error) {
      toast(error.message || String(error), "error");
    }
  }

  function agentsAskCancel() {
    confirmDialog({
      eyebrow: "停止排队",
      title: "让智能体在当前步骤后停下？",
      lead: "已经完成的步骤和产物会保留；正在执行的那一步会先做完，不会中途打断渲染或配音。",
      note: "停止后不会自动重试或继续后续任务，你可以稍后再点执行。",
      confirmLabel: "停止排队",
      onConfirm: () => agentsCancelRun(),
    });
  }

  function renderAgents() {
    if (STATE.route.view !== "agents") return "";
    if (STATE.route.tab === "teams") return agentsTeamsPage();
    return agentsBoardPage();
  }

  document.addEventListener("click", (event) => {
    const el = event.target?.closest?.("[data-agents-action]");
    if (!el) return;
    const action = el.dataset.agentsAction;
    const actions = ["reload", "step", "auto", "cancel", "copy-team", "apply-team", "delete-team", "add-agent", "remove-agent", "add-task", "remove-task", "move-task", "save-team"];
    if (!actions.includes(action)) return;
    event.preventDefault();
    event.stopPropagation();
    if (action === "reload") return void agentsRefreshPage();
    if (action === "step") return void agentsConfirmRun("step");
    if (action === "auto") return void agentsConfirmRun("auto");
    if (action === "cancel") return void agentsAskCancel();
    if (action === "copy-team") return void agentsCopyTeam(el.dataset.id);
    if (action === "apply-team") return void agentsApplyTeam(el.dataset.id);
    if (action === "delete-team") return void agentsAskDeleteTeam(el.dataset.id);
    if (action === "save-team") return void agentsSaveDraft();
    // Structural editor actions sync the form first so edits aren't lost.
    const draft = agentsCollectEditor();
    if (!draft) return;
    const index = Number(el.dataset.index);
    const leader = (draft.agents || []).find((agent) => agent.role === "leader");
    AGENTS_STATE.draftError = "";
    if (action === "add-agent") {
      if ((draft.agents || []).length >= 12) {
        toast("团队成员最多 12 个 Agent。", "warning");
        return;
      }
      const id = agentsUniqueId("agent", draft.agents.map((agent) => agent.id), draft.agents.length + 1);
      draft.agents.push({ id, name: "新 Agent", duty: "", instructions: "", role: "specialist", reports_to: leader?.id || "", enabled: true });
      render();
    } else if (action === "remove-agent") {
      const agent = draft.agents[index];
      if (!agent || agent.role === "leader") return;
      draft.agents.splice(index, 1);
      draft.agents.forEach((item) => {
        if (item.reports_to === agent.id) item.reports_to = leader?.id || "";
      });
      draft.tasks.forEach((task) => {
        if (task.agent === agent.id) task.agent = leader?.id || "";
      });
      render();
    } else if (action === "add-task") {
      if ((draft.tasks || []).length >= 24) {
        toast("任务最多 24 个。", "warning");
        return;
      }
      const firstAction = (AGENTS_STATE.teamsView?.actions || []).find((item) => !item.human_gate);
      const specialist = draft.agents.find((agent) => agent.role !== "leader" && agent.enabled !== false);
      const id = agentsUniqueId("task", draft.tasks.map((task) => task.id), draft.tasks.length + 1);
      draft.tasks.push({
        id,
        label: "新任务",
        description: "",
        agent: specialist?.id || leader?.id || draft.agents[0]?.id || "",
        action: firstAction?.id || "generate_script",
        mode: "auto",
        depends_on: [],
        optional: false,
        enabled: true,
      });
      render();
    } else if (action === "remove-task") {
      const removed = draft.tasks[index];
      if (!removed) return;
      draft.tasks.splice(index, 1);
      draft.tasks.forEach((task) => {
        task.depends_on = (task.depends_on || []).filter((dep) => dep !== removed.id);
      });
      render();
    } else if (action === "move-task") {
      const dir = Number(el.dataset.dir);
      const target = index + dir;
      if (target < 0 || target >= draft.tasks.length) return;
      const [item] = draft.tasks.splice(index, 1);
      draft.tasks.splice(target, 0, item);
      render();
    }
  }, true);

  document.addEventListener("change", (event) => {
    const bind = event.target?.closest?.("#agents-bind-team");
    if (bind) {
      void agentsBindTeam(bind.value);
      return;
    }
    agentsEditorChange(event);
  });

  document.addEventListener("input", (event) => {
    if (event.target?.closest?.("[data-agents-editor]")) agentsCollectEditor();
  });

  document.addEventListener("submit", (event) => {
    if (event.target?.matches?.("[data-agents-editor]")) {
      event.preventDefault();
      void agentsSaveDraft();
    }
  });


  // Account editorial rules and project recovery. Kept in a separate module
  // so the regular project workspace remains focused on making and review.
  function editorialFor(account) {
    const raw = account?.metadata?.editorial || {};
    return {
      positioning: String(raw.positioning || ""),
      directions: Array.isArray(raw.directions) ? raw.directions : [],
      promo: raw.promo === true,
    };
  }
  const EDITORIAL_DIRECTIONS = [
    ["general", "多题材创作", "按账号定位创作知识、教程、故事、资讯、产品或生活内容"],
    ["hot_news", "AI 热点资讯", "核实来源再讲，不把选题当已发生新闻"],
    ["ai_tutorial", "AI 实用教程", "用一个具体任务讲清怎么用 AI"],
    ["product_promo", "小芽产品宣传", "用真实功能与流程做演示"],
  ];
  function editorialFields(editorial = {}, prefix = "profile") {
    const e = { positioning: editorial.positioning || "", directions: editorial.directions || [], promo: editorial.promo === true };
    return `<fieldset class="ff-editorial"><legend>创作定位 <span>让选题不跑偏</span></legend>
      <div class="field"><label class="field-label" for="${prefix}-positioning">账号定位与受众</label><textarea class="text-area" id="${prefix}-positioning" name="positioning" rows="3" maxlength="1000" placeholder="例如：面向想学 AI 的普通人，用具体任务讲实操，不夸大收益；不选与 AI 无关的泛生活话题。">${esc(e.positioning)}</textarea><p class="field-hint">这是后续选题、脚本和制作的创作要求，不会改写抖音主页。</p></div>
      <div class="field"><span class="field-label">允许发布的方向 <span class="field-req">至少选一项</span></span><div class="ff-direction-options">${EDITORIAL_DIRECTIONS.map(([key, label, hint]) => `<label><input type="checkbox" name="${prefix}-direction" value="${key}" ${e.directions.includes(key) ? "checked" : ""}><span><strong>${label}</strong><small>${hint}</small></span></label>`).join("")}</div></div>
      <label class="md-check"><input type="checkbox" id="${prefix}-promo" ${e.promo ? "checked" : ""}><span><strong>片尾加一句宣传结束语</strong><small>最后独立一段配音并出字幕：“本视频有小芽APP自动制作发出”。只对启用后新生成的脚本生效。</small></span></label>
    </fieldset>`;
  }
  function readEditorialFields(root, prefix = "profile") {
    return {
      positioning: String(root.querySelector(`#${prefix}-positioning`)?.value || "").trim(),
      directions: Array.from(root.querySelectorAll(`input[name="${prefix}-direction"]:checked`)).map(x => x.value),
      promo: root.querySelector(`#${prefix}-promo`)?.checked === true,
    };
  }
  function editorialSummary(account) {
    const e = editorialFor(account);
    if (!e.positioning && !e.directions.length && !e.promo) {
      return `<div class="ff-positioning ff-positioning--empty"><strong>还没有设置内容定位</strong><span>选题仍沿用通用提纲；先设置 AI 方向，自动制作才有明确边界。</span></div>`;
    }
    return `<div class="ff-positioning"><div class="ff-positioning-head"><strong>${e.directions.length ? e.directions.map(k => esc(EDITORIAL_DIRECTIONS.find(d => d[0] === k)?.[1] || k)).join(" · ") : "未选择内容方向"}</strong><span>${e.promo ? "片尾启用小芽宣传语" : "不追加固定片尾"}</span></div>${e.positioning ? `<p>${esc(e.positioning)}</p>` : ""}</div>`;
  }
  function directionForProject(project) {
    return EDITORIAL_DIRECTIONS.find(([k]) => k === project?.direction)?.[1] || "AI 实用教程";
  }
  function projectTrashButton(project) {
    return `<button class="project-trash-btn" type="button" data-action="trash-project" data-id="${esc(project.id)}" title="移入回收站（可恢复）" aria-label="将「${esc(projectTitle(project))}」移入回收站">${icon("trash")}</button>`;
  }
  async function trashProject(id) {
    const project = STATE.projects.find(p => p.id === id);
    if (!project) return;
    confirmDialog({
      eyebrow: "项目回收站", title: "把这个项目移入回收站？",
      lead: `「${projectTitle(project)}」会从项目列表隐藏，但项目文件、脚本与成片都会保留。`,
      rows: [["项目", projectTitle(project)], ["保留位置", "回收站 · 可恢复"]],
      note: "回收站里再次删除才会彻底删除本机项目文件。抖音上已发布的作品不会因此被删除。",
      confirmLabel: "移入回收站", onConfirm: async () => {
        await api(`/api/projects/${encodeURIComponent(id)}/trash`, { method: "POST", body: {} });
        await loadCore();
        if (STATE.route.view === "project" && STATE.route.id === id) location.hash = "#/trash";
        else render();
        toast(`「${projectTitle(project)}」已移入回收站，可随时恢复。`, "success", "已移入回收站");
      },
    });
  }
  function renderTrash() {
    const items = STATE.trash || [];
    const cards = items.map(project => {
      const accounts = (project.target_account_ids || []).map(id => accountById(id)?.display_name || id).join("、") || "未选账号";
      const files = [project.artifacts?.video && "成片", project.artifacts?.voice && "配音", project.artifacts?.cover && "封面"].filter(Boolean);
      const receipts = (STATE.trashPublications || []).filter(p => p.project_id === project.id).length;
      return `<article class="trash-card" data-trash-project="${esc(project.id)}">
        <div class="trash-card-main"><span class="trash-kind">${icon("video")}已保留本地文件</span><h2>${esc(projectTitle(project))}</h2><p class="trash-topic">${esc(project.topic || "")}</p>
        <div class="trash-meta"><span>${icon("clock")}${esc(fmtDate(project.updated_at))}</span><span>${esc(accounts)}</span><span>${files.length ? esc(files.join(" / ")) : "尚无成片"}</span></div>
        ${receipts ? `<p class="trash-warning">${icon("alert-triangle")}保留 ${receipts} 条发布回执；若曾提交到平台，平台上的作品不会随本地删除而消失。</p>` : ""}</div>
        <div class="trash-actions"><button class="btn btn-secondary btn-sm" type="button" data-action="restore-project" data-id="${esc(project.id)}">${icon("refresh")}恢复项目</button><button class="btn btn-danger btn-sm" type="button" data-action="purge-project" data-id="${esc(project.id)}">${icon("trash")}彻底删除</button></div>
      </article>`;
    }).join("");
    return `<div class="trash-page"><div class="page-head"><div class="page-head-copy"><div class="page-kicker">RECOVERY / 本地回收站</div><h1 class="page-title">回收站</h1><p class="page-desc">移入这里不会丢失项目内容。只有在这里再次删除，才会永久移除本机项目文件。</p></div>${items.length ? `<div class="page-actions"><a class="btn btn-secondary btn-sm" href="#/projects">${icon("arrow-left")}返回项目</a></div>` : ""}</div>
      ${items.length ? `<div class="trash-note">${icon("shield")}<span>恢复会把项目放回原位置；彻底删除不撤销抖音上已经发布的内容。发布回执保留作审计记录，不会被伪装成已删除。</span></div><div class="trash-list">${cards}</div>` : `<section class="panel">${emptyStateHtml({ iconName: "trash", kicker: "TRASH", title: "回收站是空的", text: "在项目卡片或项目详情里选择“移入回收站”，内容会先保留在这里，之后仍可恢复。", actionsHtml: '<a class="btn btn-secondary" href="#/projects">返回项目</a>', tile: true })}</section>`}</div>`;
  }
  async function restoreProject(id) {
    await api(`/api/trash/${encodeURIComponent(id)}/restore`, { method: "POST", body: {} });
    await loadCore(); render();
    toast("项目已恢复到原来的项目列表。", "success", "已恢复");
  }
  function purgeProject(id) {
    const project = (STATE.trash || []).find(p => p.id === id);
    if (!project) return;
    confirmDialog({
      eyebrow: "永久删除", title: "彻底删除这个项目？",
      lead: `「${projectTitle(project)}」的本机文件会被永久移除：脚本、分镜、配音、成片、封面和交付包。`,
      rows: [["项目", projectTitle(project)], ["删除范围", "仅本机项目文件"], ["无法撤销", "回收站不再保留此项目"]],
      note: "已有发布回执会保留，不会删除抖音上已发布或审核中的作品。如果曾在其他位置手动复制过成片，那些副本不受影响。",
      confirmLabel: "永久删除项目", danger: true, onConfirm: async () => {
        await api(`/api/trash/${encodeURIComponent(id)}`, { method: "DELETE" });
        await loadCore(); render();
        toast("本机项目文件已彻底删除，平台发布回执仍保留。", "success", "已彻底删除");
      },
    });
  }
  function bindEditorialEditor(root, prefix = "profile") {
    root.querySelector(`#${prefix}-promo`)?.addEventListener("change", () => {
      const first = root.querySelector(`input[name="${prefix}-direction"]`);
      if (first) first.setCustomValidity("");
    });
  }
  function validateEditorialFields(root, prefix = "profile") {
    const e = readEditorialFields(root, prefix);
    if ((e.positioning || e.promo) && !e.directions.length) {
      return "请至少勾选一个允许的 AI 内容方向。";
    }
    return "";
  }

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

  // 统一项目视图：视频、兴趣卡（以及未来更多内容）都以「项目」呈现，共用固定五步流程。
  // 数据来自 /api/content/projects；每个项目由自己的内容策略给出阶段状态与工作台入口。
  const CONTENT_KIND_FALLBACK = { video: "视频", interest_card: "兴趣卡", image_text: "图文" };
  const CONTENT_STAGE_STATE_LABEL = { done: "已完成", current: "当前阶段", todo: "待开始", blocked: "需先处理" };

  function contentKindPill(kind, label) {
    return `<span class="cp-kind cp-kind--${esc(kind)}">${esc(label || CONTENT_KIND_FALLBACK[kind] || kind)}</span>`;
  }

  function contentPipelineBar(project, shortLabels) {
    const labels = shortLabels || ["热点与素材", "选题", "制作", "审核", "发布"];
    const states = Array.isArray(project.stage_states) ? project.stage_states : [];
    const steps = labels.map((label, index) => {
      const state = states[index] || "todo";
      const glyph = state === "done" ? icon("check") : state === "blocked" ? icon("alert-triangle") : String(index + 1);
      const title = `${label}：${CONTENT_STAGE_STATE_LABEL[state] || state}`;
      return `<li class="cp-flow-step cp-flow-step--${esc(state)}" title="${esc(title)}"${state === "current" ? ' aria-current="step"' : ""}>
        <span class="cp-flow-node">${glyph}</span><span class="cp-flow-label">${esc(label)}</span>
      </li>`;
    }).join("");
    return `<ol class="cp-flow" aria-label="五步流程（${esc(project.current_stage_label || "")}）">${steps}</ol>`;
  }

  function contentProjectCard(project, shortLabels) {
    const kind = project.kind || "video";
    const accounts = (project.account_ids || []).map((id) => (typeof accountName === "function" ? accountName(id) : id));
    const accountText = accounts.length === 1
      ? accounts[0]
      : accounts.length ? `${accounts.length} 个抖音号`
        : (kind === "interest_card" ? "创作者中心项目" : kind === "image_text" ? "本地图文稿" : "未选账号");
    const updated = project.updated_at && typeof fmtDate === "function" ? fmtDate(project.updated_at) : "时间未返回";
    const topicLine = project.topic && project.topic !== project.title ? `<p class="cp-card-topic">${esc(project.topic)}</p>` : "";
    const workbench = project.workbench || (kind === "video" ? `#/projects/${encodeURIComponent(project.id)}` : kind === "image_text" ? `#/image-text/${encodeURIComponent(project.id)}` : "#/interest-cards");
    const findText = [project.title, project.topic || "", project.id, project.status || "", project.current_stage_label || "", project.current_substep || "", kind, ...accounts].join(" ");
    // Video cards share the same "who acts next" model as the home inbox and
    // project page. Interest cards keep their strategy-provided status.
    const full = kind === "video" && typeof projectById === "function" ? projectById(project.id) : null;
    const info = full && typeof flowInfo === "function" ? flowInfo(full) : null;
    const operation = full && info && typeof managedProject === "function" ? managedProject(full, info) : null;
    const attention = full && info && typeof projectAttention === "function" ? projectAttention(full, info, operation) : null;
    const statusText = attention ? attention.label : (project.status || "");
    const live = attention?.owner === "ai";
    const statusClass = attention ? ` cp-status--${esc(attention.owner)}${live ? " is-live" : ""}${attention.tone === "danger" ? " is-danger" : ""}` : "";
    const nextText = attention
      ? (live ? "下一步：等 AI 处理完成，会自动更新" : `下一步：${attention.cta}`)
      : `当前：${project.current_stage_label || ""}`;
    const cta = attention ? attention.cta : "进入工作台";
    return `<article class="cp-card cp-card--${esc(kind)}${info?.rejected ? " cp-card--rejected" : ""}" data-find="${esc(findText)}">
      <div class="cp-card-head">${contentKindPill(kind, project.kind_label)}<span class="cp-status${statusClass}">${live ? '<span class="spinner cp-spinner" aria-hidden="true"></span>' : ""}${esc(statusText)}</span></div>
      <h3 class="cp-title"><a href="${esc(workbench)}">${esc(project.title || project.id)}</a></h3>
      ${topicLine}
      ${contentPipelineBar(project, shortLabels)}
      ${project.current_substep ? `<p class="cp-substep">${icon("arrow-right")}当前小步骤：${esc(project.current_substep)}</p>` : ""}
      <div class="cp-meta"><span>${icon("calendar")}${esc(updated)}</span><span>${icon(kind === "interest_card" ? "cards" : kind === "image_text" ? "assets" : "douyin")}${esc(accountText)}</span></div>
      <div class="cp-foot"><span class="cp-next${attention ? ` cp-next--${esc(attention.owner)}` : ""}">${esc(nextText)}</span><a class="btn ${attention && !live && attention.priority >= 70 ? "btn-primary" : "btn-secondary"} btn-sm" href="${esc(workbench)}">${esc(cta)}${icon("arrow-right")}</a></div>
    </article>`;
  }

  function renderContentProjects() {
    const data = STATE.contentList;
    const kinds = data?.kinds || [];
    const projects = data?.projects || [];
    const filter = STATE.contentKindFilter || "all";
    const pipeline = kinds[0]?.stages || [];
    const shortLabels = pipeline.length ? pipeline.map((stage) => stage.short_label || stage.label) : null;
    const counts = new Map(kinds.map((info) => [info.kind, info.project_count]));
    const allCount = projects.length || [...counts.values()].reduce((sum, value) => sum + value, 0);
    const filtered = filter === "all" ? projects : projects.filter((project) => project.kind === filter);
    const kindOrder = kinds.length ? kinds.map((info) => info.kind) : Object.keys(CONTENT_KIND_FALLBACK);

    const pills = [`<button type="button" class="filter-pill${filter === "all" ? " is-active" : ""}" data-action="filter-content-kind" data-kind="all">全部<span class="pill-count">${allCount}</span></button>`]
      .concat(kindOrder.map((kind) => {
        const info = kinds.find((item) => item.kind === kind);
        const count = counts.get(kind) ?? projects.filter((project) => project.kind === kind).length;
        return `<button type="button" class="filter-pill${filter === kind ? " is-active" : ""}" data-action="filter-content-kind" data-kind="${esc(kind)}">${esc(info?.label || CONTENT_KIND_FALLBACK[kind] || kind)}<span class="pill-count">${count}</span></button>`;
      }))
      .join("");

    const legend = pipeline.length
      ? `<ol class="cp-legend-steps">${pipeline.map((stage, index) => `<li><span class="cp-legend-index">${index + 1}</span>${esc(stage.label)}</li>`).join('<li class="cp-legend-arrow" aria-hidden="true">→</li>')}</ol>`
      : "";

    const error = STATE.contentError
      ? `<div class="form-alert" role="alert">${icon("alert-circle")}<span>统一项目列表读取失败：${esc(STATE.contentError)}</span></div>`
      : "";
    let body = "";
    if (!data && STATE.contentError) {
      body = `<section class="panel cp-empty">${icon("alert-triangle")}<h2>暂时读不到内容项目</h2><p>${esc(STATE.contentError)}</p><div class="cp-empty-actions"><button class="btn btn-primary" type="button" data-action="refresh">${icon("refresh")}重试</button></div></section>`;
    } else if (!data) {
      body = `<div class="state-card"><div class="loader-visual" style="margin-bottom:8px"><span class="loader-orbit"></span><span class="loader-orbit loader-orbit--two"></span><span class="loader-core">${icon("overview")}</span></div><h2 class="state-card-title">正在读取内容项目</h2><p class="state-card-text">汇总视频、兴趣卡与统一的五步流程…</p></div>`;
    } else if (filtered.length) {
      body = `<div class="cp-grid">${filtered.map((project) => contentProjectCard(project, shortLabels)).join("")}</div>`;
    } else {
      const anyProjects = projects.length > 0;
      body = `<section class="panel cp-empty">${icon("projects")}
        <h2>${anyProjects ? "这个类型还没有项目" : "还没有内容项目"}</h2>
        <p>${anyProjects ? "切换到「全部」或其他类型看看。" : "视频和兴趣卡都是项目；从一条视频开始，或者到兴趣卡工作区拉取 / 新建一张兴趣卡。"}</p>
        <div class="cp-empty-actions">
          <button class="btn btn-primary" type="button" data-action="new-project">${icon("plus")}新建视频</button>
          <a class="btn btn-secondary" href="#/interest-cards">${icon("cards")}打开兴趣卡工作区</a>
        </div>
      </section>`;
    }

    return `<div class="content-projects-page">
      <div class="page-head"><div class="page-head-copy"><div class="page-kicker">PROJECTS / 五步内容流水线</div>
        <h1 class="page-title">项目</h1>
        <p class="page-desc">从热点到发布，每条内容都走同一条五步流程。卡片上直接标出下一步由谁来做：AI 正在处理，还是等你决定。</p></div>
        <div class="page-actions">
          <a class="btn btn-secondary btn-sm" href="#/trash" aria-label="打开回收站，${STATE.trash.length} 个项目">${icon("trash")}回收站${STATE.trash.length ? ` <b>${STATE.trash.length}</b>` : ""}</a>
          <a class="btn btn-secondary btn-sm" href="#/interest-cards">${icon("cards")}兴趣卡工作区</a>
          <button class="btn btn-primary btn-sm" type="button" data-action="new-project">${icon("plus")}新建视频</button>
        </div>
      </div>
      ${legend ? `<section class="panel cp-legend" aria-label="所有内容类型共用的五步流程"><span class="overline">COMMON PIPELINE / 统一五步流程</span>${legend}</section>` : ""}
      ${error}
      <div class="find-row">${findBox("projects", "搜索项目、类型或当前阶段")}
        <div class="filter-pills" role="group" aria-label="按内容类型筛选项目">${pills}</div>
        <button id="content-filter-reset" type="button" data-action="reset-content" class="btn btn-secondary btn-sm">清除筛选</button>
      </div>
      <p id="find-empty" class="compact-empty" role="status" hidden>没有匹配的项目，试试其他关键词或类型。</p>
      ${body}
    </div>`;
  }

  // 项目页每次进入都重新读取统一列表，保证刚在兴趣卡工作区拉取 / 校验 / 提交后的状态立即可见。
  async function refreshContentProjects() {
    try {
      STATE.contentList = await api("/api/content/projects");
      STATE.contentError = null;
    } catch (error) {
      STATE.contentError = error.message || String(error);
    }
  }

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


  document.addEventListener("DOMContentLoaded", init);
})();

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

  /* WORKBENCH_MODULES */
  document.addEventListener("DOMContentLoaded", init);
})();

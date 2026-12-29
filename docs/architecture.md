# FrameFlow（小芽）架构设计

> 本文描述 2026-12-23 **桌面应用 + stdio MCP** 改造后的架构。CLI 与浏览器 HTTP 工作台已移除；为什么这样做、删除清单与验收记录见 [桌面 + MCP 改造方案](DESKTOP_MCP_MIGRATION.md)。

## 1. 目标与原则

小芽把“选题 → 脚本 → 配音 → 画面 → 质检 → 交付包 → 发布预审”固化成一条本地生产线：

- **应用拥有流程，Agent 可以替换**：不依赖某个 Agent 进程或提示词存活；人用桌面窗口、Agent 用 MCP，两条入口调用同一个业务内核。
- **本地优先、可诊断、可审计**：密钥读取环境变量或 Windows 凭据管理器（不写进工作区）；工作区在本地 SQLite + 文件中；审核、发布记录都留在工作区。
- **确定的流程 + 人的判断**：QA、AI 预审、人工审核、逐账号发布确认是硬闸门，不能被入口绕过。
- **四阶段对外一致**：创建项目 → 制作 → 审核（AI+人工）→ 发布。`Project.stage` 仍保留 `draft/scripted/voiced/rendered/packaged`，只作为制作内部的缓存/诊断字段。

## 2. Crate 边界

```text
frameflow-core         领域模型、配置、校验、SQLite、哈希与安全路径
   ├─ frameflow-media  自绘画面/封面/字体/PCM WAV/SRT/FFmpeg
   ├─ frameflow-adapters AI/TTS/审核、抖音官方 CLI、外部发布桥、剪映 MCP、TikHub
   └─ frameflow-app    StudioService：唯一业务入口（统一项目策略、审核、发布、素材范围、知识库、委托、团队）
          ├─ frameflow-bridge   与传输无关的操作层（原 64 个操作 + 兴趣卡 6 个 + 统一内容项目 4 个 + 文件 Range）
          │      └─ frameflow-desktop  Tauri 2 窗口、IPC、ff:// 自定义协议、工作区/文件对话框
          ├─ frameflow-mcp      stdio MCP 服务（28 个工具）
          └─ frameflow-testkit  仅测试用（账号/人工审核辅助，不随安装包发布）
```

- **`frameflow-app::StudioService` 是唯一业务入口**。桌面 IPC 与 MCP 都调用它；QA、人工审核、发布确认、幂等和远程发布策略不能被某个入口绕过。
- `frameflow-bridge` 只把参数转成 `StudioService` 调用并组装 JSON（或返回文件 payload）；它不依赖 axum 或 HTTP 类型。
- `frameflow-desktop` 是 Tauri 窗口与同一个 `frameflow.exe` 的入口；`frameflow-mcp` 只负责 MCP 协议。
- `frameflow-testkit` 不是产品入口：它只复现 `scripts/mcp_smoke.py` 需要的两条本地人工操作（添加账号、人工审核通过）。

## 3. 工作区与存储

一个工作区目录包含：

```text
config.toml
data/frameflow.db            SQLite（项目、账号、素材、知识卡片、发布记录、缓存等）
data/config.backup.toml      设置改动前的备份
data/tmp/                    临时文件与按项目的操作锁
projects/<id>/               项目脚本、素材引用、audio/、renders/、cover.png、subtitles.srt、package/
assets/                      内容寻址素材库
trash/                       回收站项目
```

- **数据库并发**：`store.rs` 打开 SQLite 时设置 `journal_mode=WAL`、`busy_timeout` 5 秒、外键；`StudioService` 对同一项目的写操作用文件锁（`data/tmp/project-<id>.lock`）。桌面窗口与 MCP 进程可以同时打开同一工作区。
- **配置快照**：`StudioService` 启动时读取 `config.toml` 并在内存里保存当前配置。桌面修改设置后立即生效于该进程；已运行的 MCP 进程需要重启才会看到新配置（无隐式热加载）。
- 数据库/工作区格式保持向后兼容；旧工作区直接打开即可，不需要迁移。
- 桌面默认工作区为 `%APPDATA%\top.pengtao666.xiaoya\workspace`（`top.pengtao666.xiaoya` 是应用包标识，不是网络服务器域名）。`FRAMEFLOW_WORKSPACE` 环境变量可临时覆盖；窗口左下角「更换工作区…」把选择写入应用配置并重启（此时若环境变量覆盖生效，会拒绝切换）。

## 4. 四阶段数据流

### 4.1 创建

`create_project` 只接受创建输入，不调用 AI、不生成成片。必须指定一个或多个归属抖音账号；没有目标账号会被拒绝。可以导入已有脚本，也可以让后续制作自动生成。归属账号变化会使已有审核失效。

### 4.2 制作

`produce_project` 依次完成：

1. 没有脚本时生成结构化脚本（内置提纲 / OpenAI 兼容 API / 本地 Agent CLI）。生成前按项目范围检索知识库，把带 `[n]` 编号的上下文注入提示词；
2. 配音（系统/OpenAI 兼容/火山豆包/本地命令/剪映实验性/静音），按真实语音长度生成时间轴；
3. 渲染 1080×1920 画面、封面、字幕（SRT）与 BGM；
4. QA（分辨率、时长、音频非静音、画面/文案等硬性检查）；
5. 打交付包（`video.mp4`、`cover.png`、`subtitles.srt`、`copy.md`、`metadata.json`、`project.json`）；
6. 生成 AI 预审（内置离线规则，或用户配置的 AI 模型/CLI）。AI 预审会被重置人工结论。

制作可先用 `generate_script` 单独生成脚本；脚本编辑会改变内容版本哈希，使旧的配音/成片/QA/AI 预审/人工审核/发布预审失效。

### 4.3 审核（硬闸门）

- AI 预审有提供方、逐项 status（pass/warn/fail）、风险等级与内容版本哈希。
- **人工结论只能由桌面窗口写入**（`review approve/reject` 的界面）；MCP 不提供人工通过/退回工具。
- 交付包、AI 预审、人工结论都绑定当前 `subject_hash`；脚本、素材、账号归属等影响内容的修改会使它们失效。
- 高风险 AI 项禁止直接人工通过；人工审核必须阅读 AI 预审后给出意见/审核人。

### 4.4 发布

- `preview_publication` 按每个归属账号分别冻结一条发布预审：冻结最终文件、标题、简介、可见范围、账号/通道；**预审不上传**。
- 真实执行需要：当前内容版本的人工审核通过 + `confirmed=true` + 冻结后内容未变化 + 既有幂等状态。第一次真正执行前会逐账号确认。
- **桌面**：确认弹窗（逐账号）就是操作者的人工确认，替代了旧 CLI 的 `publish execute --confirm`；不受 `policy.allow_remote_publish` 约束。
- **MCP**：`allow_remote_publish` 默认 `false`；不显式打开时 `execute_publication` 只允许 `dry_run=true`。
- 结果状态：`prepared` → `submitting` → `submitted` / `failed` / `needs_auth` / `outcome_unknown`；未知结果不自动重试。已提交 ≠ 平台公开可见，需要去平台核对。
- 发布通道：抖音官方 CLI（当前版本没有投稿命令，只能复用探测到的历史契约）、按账号配置的外部发布桥（用户自备合规实现）。不内置绕过授权的签名/抓取实现。

### 4.5 统一项目与内容策略（五步流程）

- `frameflow-core::content` 定义 `ContentKind`（目前 `video`、`interest_card`）、固定顺序的 `PipelineStage`（`research` → `topic` → `production` → `review` → `publish`）与 `StageState`（`todo` / `current` / `done` / `blocked`）。
- `crates/frameflow-app/src/pipeline.rs` 的 `ProjectStrategy` 是内容策略接口：`list`、`workflow`、`action`。`strategy_for(kind)` 的 `match` 穷尽：新增 `ContentKind` 而不实现策略会编译失败。流程层、bridge、MCP 不写按类型分支。
- `VideoStrategy` 复用原有 `Project` 的脚本、QA、交付包、AI 预审、人工结论与发布记录推导阶段；视频的五个大步骤还可继续拆成固定小步骤（`ContentStageView.substeps`，例如制作阶段 3.1 台本制作 → 3.2 配音 → 3.3 分镜 → 3.4 制作 → 3.5 检查 → 3.6 成片，审核 4.1 AI 预审 / 4.2 人工审核，发布 5.1 发布预览 / 5.2 逐账号提交）。项目摘要另带 `current_substep`（如 `3.2 配音`），由同一套真实数据推导，不单独持久化。`InterestCardStrategy` 复用官方兴趣卡 CLI 与本地版本哈希（`verify` / `precheck` / `submit` 成功记录与当前哈希比较，内容变化自动失效）。
- `StudioService::content_projects / content_workflow / content_action` 是统一入口。`/api/content/kinds`、`/api/content/projects`、`/api/content/projects/<kind>/<id>` 与 `POST /api/content/actions` 暴露同一抽象；MCP 增加只读的 `frameflow_content_projects` / `frameflow_content_workflow`。`content_action` 只供桌面进程内 bridge 使用，人工审核与真实发布仍走原确认流程。
- 桌面「项目」页（`ui/content_projects.js`）显示视频与兴趣卡的同一条五步流程条，视频卡片另标出当前小步骤（如 `3.2 配音`），并可筛选类型；视频进入原视频工作台（`GET /api/projects/<id>` 同时返回 `workflow`，工作台展示五步流程及 3.1–3.6 小步骤进度），兴趣卡进入兴趣卡工作页（`#/interest-cards/<id>`）。兴趣卡专用工作区（`ui/interest_cards.js`）仍负责授权、创作者中心列表与细项动作。
- 兴趣卡本身是独立体裁：官方 CLI（`@open-dy/interest-card-cli`）管理平台沙箱工程，本工作区保存拉取副本 `interest-cards/<id>` 与 `data/interest-cards.json` 登记；不读取/保存凭据。`create` 需 `confirmed`；`submit` 需 `confirmed` + `confirmed_revision` 与当前本地哈希一致。详见 [兴趣卡与统一项目](INTEREST_CARDS.md)。

### 4.6 智能体团队与声明式编排（OCCA 风格）

- `frameflow-core::agents` 定义声明式团队蓝图：`AgentTeam`（名称、协作模式 `hierarchical` / `sequential`）、`AgentSpec`（唯一 `leader` 主 Agent + 通过 `reports_to` 组成层级的子 Agent、职责、工作指令）与 `AgentTaskSpec`（任务名称、负责 Agent、动作、`depends_on` 依赖 DAG、`mode` = `auto` / `confirm` / `human`、`optional`、`enabled`）。`ACTIONS` 是固定能力目录：`generate_script`、`prepare_assets`、`synthesize_voice`、`render_video`、`ai_review`，以及两个 `human_gate` 动作 `human_review`、`publish`。`validate_team` 校验：唯一且启用的主 Agent、汇报关系无环并最终指向主 Agent、任务依赖无环且启用任务不依赖停用任务、人工关口只能设为 `human`、非人工动作不能设为 `human`。
- 内置方案 `standard`（沿用原 6 角色创作组）、`lean`（精简创作组）、`deep`（分层深度创作组）；用户方案保存在 SQLite `agent_teams` 表，`GET/POST /api/teams`、`DELETE /api/teams/<id>` 读写；内置方案不可修改或删除，只能复制。项目通过 `POST /api/projects/<id>/team/bind` 绑定方案（保存在 `Project.team.team_id`；方案被删除时自动回退 `standard`）。
- **状态来自真实产物**：`project_team` 的 `team.tasks` / `agents` / `next_task` 由脚本、配音时间轴、QA/交付包、AI 预审、人工结论与发布记录实时推导；只有失败/跳过与显式重试记录从运行快照叠加。`TeamState` 的 `team_id`、`run`、`history` 都属于团队簿记，`Project::content_revision()` 会清空整个 `team` 字段，因此切换方案、写运行日志或交接不会让审核/编辑版本失效。
- **分阶段编排**：`studio/production.rs` 把制作拆成 `voice_stage_locked`（配音+时间轴）与 `render_stage_locked`（渲染+QA+交付包），`produce_locked` 复用同一对函数保持原行为不变；编排动作对应：`generate_script` → 生成脚本，`prepare_assets` → 只自动绑定带「允许托管使用」标签的匹配图片（其余仅建议），`synthesize_voice` / `render_video` / `ai_review` → 独立阶段（缓存命中即复用）。
- **运行器（`frameflow-app/src/team.rs`）**：`POST /api/projects/<id>/team/orchestrate` 接受 `{mode: "step"|"auto", revision?}`，`prepare_team_run` 校验内容版本与发布状态并持久化运行快照（历史运行最多保留 10 条），随后 `tokio::spawn` 执行 `execute_team_run`；`GET /api/projects/<id>/team` 返回瞬态 `activity`（仅内存，重启不会伪装成运行中）。`step` 只执行一个任务后停下（`ready`）；`auto` 连续执行自动任务，遇到 `confirm` 任务停在 `waiting_confirm`、遇到人工关口停在 `waiting_human`、失败即停（不静默重试可能计费的调用）、可 `POST /api/projects/<id>/team/cancel` 在当前步骤完成后停止。每次运行保存 `steps` 快照与 `events` 日志，成功交接写入 `team.handoffs`。
- 旧接口 `POST /api/projects/<id>/team/advance` 与 `advance_team` 保留兼容（仍按 `script`/`produce`/`review` 旧步骤推进），桌面项目页改用粒度编排器。
- **桌面界面**：侧栏「智能体」入口（`#/agents`）提供编排台：项目列表、主 Agent 卡片（实时状态/进度/自动运行/单步/停止排队/切换团队方案）、任务 DAG 卡片、主子 Agent 层级树、运行与交接日志、历史运行；`#/agents/teams` 是团队方案库与可视化编辑器（成员/汇报对象/职责指令、任务/动作/依赖/执行方式/可选/启用/排序），支持复制内置方案、保存自定义方案、应用到项目。`GET /api/agents/overview` 为编排台与顶部 AI 指示器提供跨项目汇总。项目页创作组面板同步显示任务轨道、成员任务、运行状态，并轮询实时进度。

## 5. 桌面应用（Tauri 2）

- **静态界面**：`crates/frameflow-desktop/ui/` 是原中文界面。没有 Node 构建步骤；`build.rs` 把 14 个模块 JS 合并进 `app.bundle.js`，把 16 个 CSS 合并为 `app.bundle.css`，`index.html` 引用这两个文件。Tauri 以 `frontendDist` 提供静态资源；`withGlobalTauri=true` 暴露 `window.__TAURI__.core.invoke`。
- **IPC**：`api_call(method, path, body)` 是唯一的 JSON 命令入口；`path` 沿用原来的 `/api/...` 操作 ID（含查询串）。它调用 `frameflow_bridge::dispatch(service, method, path, body, None)`，返回 `Value`，失败时以 `{code, message}` 序列化给 JS。原 JS 的 `api()` 只把 `fetch` 换成 `invoke`，并保留 `AbortSignal` 超时语义与错误字段。
- **文件/图片/视频**：`ff://` 自定义协议（Windows 上层是 `http://ff.localhost/...`）经 `dispatch` 的 GET 分支读取项目文件、素材缩略图、TTS 试听 WAV。项目文件保留 Range 语义（200/206/416、`Content-Range`、`Accept-Ranges`）；视频 seek 依赖它。只允许经过项目/素材 ID 校验的已知文件，不暴露任意路径。
- **下载/打开**：`save_project_file(projectId, kind)` 先经 bridge 校验并取得字节，再用系统保存对话框选择目的路径写入；`open_project_file` 用系统默认程序打开视频/封面/字幕/包元数据；外部 http(s) 链接用 `open_external`（opener 插件）在系统浏览器打开。旧的 `<a download>` 与 `target="_blank"` 行为由 JS 捕获处理。
- **工作区**：`resolve_workspace` 的顺序是：`FRAMEFLOW_WORKSPACE` → 应用配置目录的 `workspace.txt` → 应用数据目录下的默认工作区。`choose_workspace` 打开目录选择器，校验可打开后写入 `workspace.txt` 并 `app.restart()`。
- **安全**：没有 HTTP 服务器与监听端口，也不再需要 localhost/Origin/CSRF 守卫。Tauri capabilities 只给 `core:default`；插件仅通过 Rust 调用（不向 JS 暴露任意文件系统/命令）。`tauri.conf.json` 的 `csp` 目前为 `null`（界面没有外部 CDN/脚本，资源全部本地）。后续若收紧 CSP，需同时放行 `ff://` 图片/媒体与内联 style。
- **同一个 exe**：无参数启动窗口；`--workspace <目录> mcp serve` 在 Tauri 初始化之前进入 MCP 模式（见下节）。

## 6. MCP（stdio）

- `crates/frameflow-mcp` 实现 `serve_mcp(service)`：从 stdin 逐行读 JSON-RPC 2.0，写回 stdout；stdout 只写协议，日志/tracing 去 stderr。
- 28 个 `frameflow_*` 工具：原 23 个工具与工具 schema 保持不变，新增兴趣卡 3 个（`frameflow_interest_card_status` / `frameflow_list_interest_cards` / `frameflow_interest_card_action`）与统一项目 2 个只读工具（`frameflow_content_projects` / `frameflow_content_workflow`）；`initialize` 协商协议版本。桌面与 MCP 共用同一个 `StudioService` 规则。
- **权限边界**：没有人工审核通过/退回工具、没有扫码登录确认、没有设置写入工具；`allow_remote_publish` 只约束 MCP 的 `execute_publication`（默认关闭），不约束桌面的人工确认。
- 同一 exe 双模式不依赖 clap；解析 `--workspace`（支持 `--workspace=路径`）、`mcp serve` 子串，在 Tauri 初始化前运行。`--workspace` 缺省时依次取 `FRAMEFLOW_WORKSPACE`、应用数据默认工作区。
- **Windows 注意**：发布版使用 `windows_subsystem = "windows"`。由 MCP 客户端通过管道拉起时仍需验证 stdin/stdout；若某客户端无法使用，退路是增加一个控制台子系统的 `frameflow-mcp.exe`（同一代码）。当前已用 debug 构建的 exe 通过管道验证。

## 7. `frameflow-bridge` 操作层

- `dispatch(service, method, path_and_query, body: Option<Value>, range: Option<&str>) -> Result<BridgeOutput, FrameError>`。
- 输出：`BridgeOutput::Json(Value)` 或 `BridgeOutput::File(FilePayload)`。`FilePayload` 包含状态码、content-type、content-range、accept-ranges、cache-control 与字节。
- 迁入旧 HTTP 的 64 个方法处理器：61 个 JSON 操作 + 3 个文件操作（项目文件、素材缩略图、TTS preview.wav）；另有兴趣卡 6 个（状态、whoami、本地登记、列表/登录/动作）与统一内容项目 4 个（类型、项目列表、项目流程、动作）。原来的 `byte_range` 及其测试随迁。
- 出错返回 `FrameError`，其 `code()` 是稳定错误码。只有桌面 Tauri 命令和 `ff://` 协议调用这个层；**没有 HTTP 路由**。
- 允许桌面发布：`execute_publication` 的 `allow_remote_publish` 检查只存在于 MCP 层。旧 HTTP/MCP 共同使用的策略检查已删除。

## 8. 外部能力与失败模型

### AI 脚本与 AI 预审

- 提供方：`builtin`（离线提纲/内置规则，不调用模型）、`openai`（OpenAI 兼容 Chat Completions）、`cli`（本地 Agent CLI，stdin 传提示词，解析 stdout 第一个 JSON 对象）。AI 审核要求结构化 JSON（summary + items），失败就是“AI 预审未完成”，不伪造通过。
- 默认 `builtin` 明确标注“内置规则预审（离线，非生成式模型）”。密钥按 `api_key_env` 名称解析：先读环境变量，再读 Windows 凭据管理器；不写配置/数据库/日志/项目。

### 配音

- 提供方：Windows SAPI、OpenAI 兼容、火山引擎豆包语音（2.0 WebSocket/3.0 HTTP 流式，可复用已有 `~/.config/auto-video-workflow/volc.env` 凭据，仅在内存）、本地 CLI、剪映实验性配音、静音测试。
- 剪映配音需要用户显式点击并确认写入与可能消耗积分；正式多幕制作仍走旧同步适配，不等同完整稳定 API。

### 抖音官方 CLI 与自己的数据

- `douyin-open-cli` 提供 `auth`、`self`、`user favorites`、`video list|parse|text`；当前 v1.0.12 **没有**上传/投稿命令，授权范围不含 `video.create`。
- 扫码登录优先：官方 CLI 同时只保留一个当前登录账号；切换前要确认，旧账号记录、项目、审核、发布记录保留。登录态 token 不进入小芽数据库/日志/页面。
- 自己的近期作品与收藏来自官方只读接口，缓存到 `douyin_own_cache`；未返回的播放量/净增保持 null。

### TikHub 外部对标（可选）

- 四个只读 GET（作品详情、用户资料、主页作品、评论），需要用户自己的 TikHub Token；按操作+参数哈希缓存到 `tikhub_cache`；缓存 TTL、显式刷新、并发单飞。未配置 Key 时联网前失败且不读旧缓存；Token 不进 DB/日志/响应。清缓存只经桌面或（原先 CLI，已删除）——当前桌面可清，MCP 不提供清缓存工具。

### 外部发布桥与剪映

- `[publishers.external]` / `[[publishers.external.accounts]]` 用固定 argv 执行用户自备的合规发布程序（支持 `{payload_file}` 等占位符）；应用只做逐账号预审、确认、幂等与未知结果保护。
- 剪映 MCP：固定版本 `@capcut/jianying-mcp@0.8.118` 的 stdio JSON-RPC 客户端；写工具默认禁用。MCP 只暴露只读发现/调用；桌面设置页的配音试听走受控写入流程。

## 9. 安全与隐私

- 应用是本地单机程序：没有 HTTP 端口、没有 CDN；桌面界面全部由 Tauri 打包；外部链接经系统浏览器打开。
- 领域校验（标题/标签/时长/账号归属/审核哈希）在 `frameflow-app`；桥接层和 MCP 不重复实现规则。
- 项目文件只通过 `ff://` 的已知 kind（cover/video/subtitles/package-metadata）读取；任意路径不暴露；下载/系统打开前再次经 bridge 校验。
- 发布安全：MCP 默认 `allow_remote_publish=false`；桌面真实提交逐账号确认；未知结果不重试；`confirmed=true` 不能绕过人工审核闸门。
- 密钥优先读环境变量，也可经 `PUT /api/secrets/{name}` 存入 Windows 凭据管理器（只写不读，响应只返回是否存在）；`config.toml` 的 `api_key_env` 只存变量名。自定义 AI/TTS 命令与命令参数只能直接编辑 `config.toml`（桌面设置 patch 会拒绝这些字段）。
- Tauri capabilities 仅 `core:default`；不向主窗口开放 shell/fs 通配权限；文件保存、打开、外链都经 Rust 命令。

## 10. 测试与验证

- `cargo test --workspace`：领域单测、`frameflow-app` 集成测试（真实 FFmpeg 流程/审核闸门/多账号路由/素材范围/知识检索/TikHub mock/账号状态机）、`frameflow-bridge` 的 Range 测试、MCP 协议测试。
- `scripts/mcp_smoke.py`：真实 stdio 子进程黑盒验收。账号绑定与人工审核通过由 `frameflow-testkit.exe`（仅测试用，**不是 MCP 工具，也不是产品 CLI**）完成；验证 28 工具、统一项目类型与五步阶段、制作、AI 预审、人工审核闸门、两账号发布预审、MCP 默认拒远程发布、知识库范围隔离。
- 内部桌面验收脚本（不随公开源码分发）：用 WebView2 调试端口（CDP）启动/检查桌面窗口：IPC 首页数据、`ff://` 封面与视频、视频 seek、`workspace_info`、错误结构；不依赖浏览器窗口截图工具。
- 旧浏览器+HTTP 的 UI 验收脚本已不适用于本架构并已移除。历史记录见 验证记录。

## 11. 明确未验证 / 不在范围

- 真实多账号在线发布、真实付费 OpenAI/TTS/TikHub 调用、真实剪映完整制作/导出。
- 真实抖音账号的兴趣卡授权、创建、拉取、同步、校验、预检、提交与平台审核（目前以本地假 CLI 与真实 CLI 的只读 version / 未登录回执验证）；图文类型尚未实现，仅保留策略扩展点。
- 系统保存/打开对话框、扫码登录与 AI 委托在桌面上的逐项人工验收（流程存在，自动验收有限）。
- 发布版 `windows_subsystem=windows` 下所有 MCP 客户端的 stdio 兼容性（debug 构建已通过；若需退路见第 6 节）。
- macOS/Linux 实机、自动更新、代码签名、安装包分发。

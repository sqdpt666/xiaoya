# 兴趣卡与统一项目

> 2026-12-24。兴趣卡（Douyin Interest Cards）是抖音的互动内容体裁：用户在信息流里直接点选、滑动、体验一张会回应的卡片。它不是视频，也不是「视频的另一种导出」，因此本项目把它建模为**另一种内容类型的项目**，而不是挂在视频项目上的导出步骤。

官方资料：

- [用 AI 创造兴趣卡，让创意成为新玩法（Beta 体验版）](https://developer.open-douyin.com/forum/share/post/6b13dc612b26efaf3dc88984)
- [兴趣卡 CLI 安装指南](https://lf3-static.bytednsdoc.com/obj/eden-cn/nuptubqnuhbo/interest-card-cli-installation-guide.md)
- 官方 npm 包：`@open-dy/interest-card-cli`（命令名 `interest-card-cli`，要求 Node.js 22+）

## 1. 所有内容都是项目，同一条五步流程

`frameflow-core::content` 定义了两个跨类型的概念：

- `ContentKind`：`video`（视频）、`interest_card`（兴趣卡）。以后可加 `image_text` 等。
- `PipelineStage::ORDER`：固定顺序的五步，不能被某个类型改写：

| # | 阶段 | 阶段 id | 视频项目 | 兴趣卡项目 |
| --- | --- | --- | --- | --- |
| 1 | 热点分析与素材收集 | `research` | 立项选题 + 可用素材 / 知识库 / 参考来源统计（资料库与知识库可继续补充） | 官方 CLI 拉取到本地的工程与素材（`interest-cards/<id>`） |
| 2 | 选题 | `topic` | 项目 `topic` / `direction` | 创作者中心的名称 / 选题 |
| 3 | 制作 | `production` | 生成脚本 → 配音 → 画面/封面 → QA → 交付包；小步骤：3.1 台本制作 → 3.2 配音 → 3.3 分镜 → 3.4 制作 → 3.5 检查 → 3.6 成片 | 修改卡片与落地页代码 → `push` 同步 → `verify` 校验 → `dev restart` 预览 |
| 4 | 审核 | `review` | AI 预审 + **桌面人工审核**（沿用原有硬闸门） | 当前版本 `precheck` 提交前预检；平台审核进度在发布阶段读取 |
| 5 | 发布 | `publish` | 逐账号发布预览 → 桌面确认 → 提交（沿用幂等/未知不重试） | 确认后 `publish submit` 送平台审核；回执只代表已提交，是否上线以创作者中心为准 |

阶段状态 `todo` / `current` / `done` / `blocked` 由各内容策略从**真实数据**推导，不保存一份可能漂移的副本：

- 视频：`Project` 的脚本、QA、交付包、AI 预审、人工结论、发布记录（与桌面原四阶段生产线的判定一致）。五个大步骤下还可拆分小步骤（`ContentStageView.substeps`）：信息采集 1.1 选题线索 / 1.2 参考来源 / 1.3 可用素材 / 1.4 适用知识，选题 2.1 选题确认 / 2.2 内容方向，制作 3.1 台本制作 / 3.2 配音 / 3.3 分镜 / 3.4 制作 / 3.5 检查 / 3.6 成片，审核 4.1 AI 预审 / 4.2 人工审核，发布 5.1 发布预览 / 5.2 逐账号提交。小步骤同样从 `script`、`timeline`、`artifacts`、`qa`、`review`、`publications` 推导；`ContentProjectSummary.current_substep` 给出当前阶段里正在进行（或需先处理）的小步骤，例如 `3.2 配音`。兴趣卡与图文暂未定义小步骤，`substeps` 为空数组。
- 兴趣卡：本地工程内容哈希与该哈希对应的 `verify` / `precheck` / `submit` 成功记录。任何本地文件改动都会改变哈希，旧的校验、预检、提交结论自动失效；无需手工「重置」。

## 2. 策略模式

统一流程在 `crates/frameflow-app/src/pipeline.rs`：

```rust
pub trait ProjectStrategy: Send + Sync {
    fn kind(&self) -> ContentKind;
    fn label(&self) -> &'static str;
    fn description(&self) -> &'static str;
    fn list(&self, service: &StudioService) -> Result<Vec<ContentProjectSummary>>;
    fn workflow(&self, service: &StudioService, id: &str) -> Result<ContentWorkflow>;
    fn action<'a>(&'a self, service: &'a StudioService, id: Option<&'a str>,
                  action: &'a str, input: &'a Value) -> StrategyFuture<'a, Value>;
}
```

- `VideoStrategy`：把现有视频生产、审核、发布能力映射为统一项目；`generate_script` / `produce` / `review_ai` / `publish_preview` 四个泛化动作委托回原 `StudioService`。**人工审核与真实发布不在泛化动作里**，仍只走桌面确认流程。
- `InterestCardStrategy`：把兴趣卡动作（`pull` / `status-detail` / `rename` / `push` / `verify` / `dev` / `publish-config` / `precheck` / `submit` / `review-status` / `open` / `create`）委托给 `StudioService::interest_card_action`，保留所有确认闸门。
- `strategy_for(kind)` 的 `match` 是穷尽的：给 `ContentKind` 加变体而不实现策略会直接编译失败。
- `StudioService::content_projects` / `content_workflow` / `content_action` 是统一入口；流程层、bridge 与 MCP 都不写 `if kind == ...`。`ContentKindInfo.stages` 由 `stage_labels()` 统一生成。

桌面「项目」页现在使用 `/api/content/projects`：每张项目卡带类型、当前阶段、当前小步骤和五步流程条；视频进入 `#/projects/<id>` 原项目工作台，兴趣卡进入 `#/interest-cards/<id>` 兴趣卡工作页。视频工作台通过 `GET /api/projects/<id>` 的 `workflow` 字段展示五步流程及全部小步骤（当前阶段默认展开），进入工作台即可看到 3.1–3.6 进度。左栏「兴趣卡」是兴趣卡专用工作区（授权、创作者中心列表、拉取 / 新建、各动作回执）；统一入口是「项目」。

## 3. 安装与授权（官方 CLI）

桌面与 MCP 都是调用本机官方 CLI，不直接访问平台 HTTP，也不读取或保存登录凭据。

**一键安装（推荐）**：打开桌面左栏「兴趣卡」。未检测到 CLI 时，状态卡上会显示「一键安装兴趣卡 CLI」按钮，点击后小芽会调用本机 npm，从官方源 `https://registry.npmjs.org/` 安装 `@open-dy/interest-card-cli@beta` 到当前工作区的 `tools/interest-card-cli`（npm 的 `--global --prefix` 布局，不需要管理员权限，也不改动系统全局 npm 目录或 PATH），随后用官方 `version --json` 复核版本并把记录写到 `data/interest-card-cli.json`。整个过程在应用内完成：已安装 / 正在安装 / 安装失败（显示 npm 的原始错误尾部）/ 安装成功（自动刷新状态，出现「连接抖音创作者中心」入口）都有明确状态；重复点击不会重复下载。安装 ≠ 授权，授权仍需你在官方页面确认。

- 前提：本机有 Node.js 22+ 与 npm。状态卡会显示本机 Node 版本和安装目录；Node 缺失或低于 22 时按钮不显示并给出明确提示，不会启动 npm。
- 安装请求：`POST /api/interest-cards/install`（仅桌面 bridge 内部接口，不暴露给 MCP 模型工具）。同一工作区同时只允许一个安装任务；超时 900 秒。若 CLI 已经可用（含手动安装 / 配置指定），接口直接返回 `already_installed: true`，不会重复下载。

也支持手动安装或其他路径：

```powershell
# Node.js 22+；官方源或已同步的镜像
npm install -g @open-dy/interest-card-cli@beta
interest-card-cli --version
```

- 发现顺序：有 `[publishers.interest_card].program` 或 `FRAMEFLOW_INTEREST_CARD_CLI` 时优先用显式指定的程序；没有显式指定时，先看一键安装的托管目录 `tools/interest-card-cli`，再看 PATH 中的 `interest-card-cli`（Windows 优先 `.exe` / `.cmd`，不会选中 npm 的无扩展名 POSIX 包装脚本）→ `%APPDATA%\npm\interest-card-cli.cmd`。`discover = false` 可关闭 PATH / 环境变量 / npm 前缀发现，只保留显式指定与托管安装（测试与受限环境使用）。
- 也可在 `config.toml` 用 `program = "node"` + `prefix_args = ["<cli.js 绝对路径>"]`（测试替身或非全局安装）。
- 授权：桌面「兴趣卡」页的「连接抖音创作者中心」调用官方 `interest-card-cli login --platform creator --json`，把原始 `userMessage`、`verifyUrl`（有则显示链接按钮）、有效期展示出来；用户必须在已登录抖音创作者中心的浏览器里确认。**小芽不会代替用户确认授权**，也不读取 Cookie / token 文件。若 CLI 回落到二维码，会把官方返回的本机 PNG 读成 data URL 在窗口中显示。
- 登录态由官方 CLI 自己保存；本应用不持久化它。

对应配置（完整说明见 [配置说明](CONFIGURATION.md)）：

```toml
[publishers.interest_card]
enabled = true
prefix_args = []
discover = true
# install_prefix = "tools/interest-card-cli"
timeout_secs = 300
create_timeout_secs = 330
# program = 'C:\Program Files\nodejs\interest-card-cli.cmd'
```

## 4. 桌面工作流

1. 打开左栏「兴趣卡」工作区。未检测到 CLI 时点击「一键安装兴趣卡 CLI」，等状态卡变为「兴趣卡 CLI 0.1.22 · CLI 可用」。也可用系统 `PATH` 中手动安装的 CLI，状态卡会自动识别。
2. 未连接时点「连接抖音创作者中心」，在已登录创作者中心的浏览器里完成官方授权。打开「项目」页可确认出现统一项目列表。
3. 从创作者中心列表选一张卡**拉取到本地**（或点「新建兴趣卡」创建一个新的空白平台项目，再拉取）。每张卡有独立目录 `interest-cards/<项目 ID>`；已登记的目录不会被再次 pull 覆盖。
4. 在本地目录里修改卡片/落地页代码与素材。可以交给本地 Agent，并读取官方随 CLI 分发的兴趣卡技能（`douyin-interest-card-cli` 等）。小芽本身不提供卡片代码编辑器。
5. 「同步改动到平台」→ `push` 到平台沙箱；「校验」/「完整校验」；「重启预览」可读取沙箱预览状态。预检 `precheck`、发布配置 `publish-config`、审核进度 `review-status`、本地状态 `status-detail` 均原样显示官方 JSON 回执。
6. 「提交平台审核…」先自动调用一次 `precheck`，再弹出确认框，**显示项目名称与当前本地版本哈希**；确认后才调用一次 `publish submit`。提交回执只说明平台是否接受提交或拒绝；是否通过、上线与流量以创作者中心为准。
7. 任何本地改动都会改变版本哈希，使之前的校验 / 预检 / 提交结论不再代表当前版本；统一项目卡的流程条会回到「制作」。

**边界**：平台对名称（最多 20 字）、简介、封面、可投放场景与每日提交次数等有自己的规则，由官方 CLI 与平台预检负责把关；小芽不绕过、不编造审核结果，也不自动重试结果未知的提交。真实账号的授权、创建、提交与发布均需要你本人在平台完成或确认。

## 5. MCP 工具

在原有 23 个工具基础上新增 5 个（共 28 个）：

| 工具 | 作用 |
| --- | --- |
| `frameflow_interest_card_status` | 本地 CLI 探测与版本；不联网、不读凭据 |
| `frameflow_list_interest_cards` | 只读列出创作者中心项目 + 本地已拉取登记（需要已有官方 CLI 授权） |
| `frameflow_interest_card_action` | `status` / `whoami` / `login` / `list` / `create` / `pull` / `status-detail` / `rename` / `push` / `verify` / `dev` / `publish-config` / `precheck` / `submit` / `review-status` / `open`；回执原样返回 |
| `frameflow_content_projects` | 统一项目列表：类型、每个类型的固定五步阶段、各项目当前阶段与状态（只读） |
| `frameflow_content_workflow` | 某个项目的五步流程、每阶段证据摘要与策略动作（只读；不执行动作） |

安全约束：

- `interest_card_action` 的 `create` 必须 `confirmed=true`（会在平台创建项目）；`submit` 必须 `confirmed=true` 且 `confirmed_revision` 等于当前本地版本哈希；否则在调用官方 CLI 之前返回拒绝。
- MCP 不公开泛化的 `content_action`（避免绕过桌面人工审核 / 发布确认）；泛化动作只接在 `frameflow-bridge` 的进程内 `POST /api/content/actions`。
- 真实账号授权链接、扫码确认、提交送审等仍需人操作或显式确认；不提供「确认授权」「通过审核」类自动闸门绕过。

## 6. 工作区与数据

- `interest-cards/<项目 ID>/`：官方 CLI 拉取的工程（本地副本；真正运行在平台沙箱）。
- `tools/interest-card-cli/`：一键安装的官方 npm 包（默认位置，`install_prefix` 可改）；`data/interest-card-cli.json`：最近一次一键安装的版本、程序、入口、源与时间（不含任何凭据）。删除 `tools/interest-card-cli/` 后状态卡会重新显示「一键安装」。
- `data/interest-cards.json`：仅本工作区的登记，含 `project_id`、`name`、`dir`、`url`、`pulled_at`、`last_action`、`last_result`、`preview_ready` 以及 `verified_revision` / `precheck_revision` / `submitted_revision` / `submitted_at`（均存哈希值，不存凭据）。旧登记缺少新字段时按空值读取。
- 本地工程哈希：对工程内常规文件（跳过 `node_modules`、`.tmp`、`.git`、`dist*`、`.env*` 与符号链接）排序后计算 SHA-256 的前 32 位十六进制。它与 `interest-card-cli` 的提交确认是两回事：小芽用它防止你确认后本地又改过内容。
- 没有改动视频项目的存储格式；旧的视频项目无需迁移。统一视图是读取两套真实数据后的策略视图，不复制、不双写。

## 7. 给未来图文（或更多类型）留的扩展点

1. 在 `ContentKind` 增加变体（如 `ImageText`），更新 `ALL`、`as_str`、`label`、`parse`。
2. 新建一个实现 `ProjectStrategy` 的策略：`list` 读该类型真实项目；`workflow` 从真实数据推导五步 `StageState`；`action` 委托该类型已有服务并保留确认闸门。
3. 在 `strategy_for` 的穷尽 `match` 里补上新分支；实现 `StudioService` 中该类型的项目存储/操作即可。
4. 统一项目列表、五步流程条、`/api/content/*`、`frameflow_content_projects`、`frameflow_content_workflow` 会自动包含——流程顺序与 UI 不需要按类型改。
5. 如果新类型有自己的登录/凭据，按兴趣卡的做法只调用官方 CLI 或官方授权流程，不保存 Cookie / token；不要为了「统一」而抽象掉人工审核、发布确认等安全语义。

## 8. 已验证与未验证

- 已验证（详见 验证记录）：适配层与本地 Node 测试替身的 JSON 契约、兴趣卡 14 项集成测试（含 4 项一键安装：真实参数与注册、npm 失败、缺少官方入口、Node < 22 前置检查）、统一项目 6 项测试、bridge/MCP 路由、桌面窗口内的拉取 / 校验 / 新建 / 确认提交（假 CLI）、统一项目页的视频 + 兴趣卡列表 / 类型筛选 / 进入各自工作台。
- 一键安装另做了真实 npm 验收：在隔离工作区、真实桌面窗口中点击按钮，npm 12 从官方源安装 0.1.22 成功（约 16 秒）；刷新页面、退出后重新打开工作区都能自动识别托管 CLI，独立执行 `version --json` 返回 `ok: true`。同时验证了未登录时官方 `whoami` 返回未授权（页面显示「未连接创作者中心」），未点击授权。
- 只读探测了真实官方 CLI 0.1.22 的 `version --json`（`ok: true`, `0.1.22`）与未登录 `list --json`（`CARD_AUTH_EXPIRED`）。没有执行真实账号的 `login` 确认、真实新建 / 拉取 / 同步 / 校验 / 预检 / 提交或平台审核，因此这些结果以实际平台回执为准。
- 没有实现图文类型；上述「新增策略」是扩展指引而非已完成能力。

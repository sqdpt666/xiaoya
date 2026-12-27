# 小芽：Tauri 桌面应用 + stdio MCP 改造方案

> 状态：**已实施**（2026-12-23）；本文保留为决策与迁移记录，实施结果见文末。
>
> 已确认的方向：桌面端用 **Tauri 窗口**、复用现有界面；MCP 用**独立 stdio 入口**；不保留面向用户的 **CLI** 和浏览器 **Web 工作台**。

## 1. 目标形态

改造完成后只有两个入口：

| 入口 | 给谁用 | 形态 |
| --- | --- | --- |
| 小芽桌面应用（Tauri） | 人 | 安装后的桌面窗口。界面仍是现有 HTML/CSS/JS，跑在 Tauri 的 WebView2 里；不再由浏览器打开，不再启动 HTTP 服务，也不监听端口。 |
| MCP（stdio） | Agent | 由 MCP 客户端拉起的无界面进程。仍是现有 JSON-RPC 2.0、换行分隔、23 个 `frameflow_*` 工具，协议不变。 |

两个入口共用 `frameflow-app::StudioService`（唯一业务入口）；`frameflow-core`、`frameflow-media`、`frameflow-adapters` 不动。人工审核、发布确认、登录确认等"人的动作"只在桌面窗口；MCP 继续保持现在的权限边界（没有人工审核通过工具、没有登录确认工具，`allow_remote_publish` 默认关闭）。

**不再保留：**

- `frameflow` 的 18 个 CLI 子命令（`init` … `studio`）；
- Axum HTTP 工作台、浏览器入口、`studio` 命令和本地端口；
- 只为浏览器访问服务的 localhost / Origin / CSRF 守卫。

**本次不做：** 业务功能改动、数据格式迁移、自动更新与代码签名、macOS/Linux 验收。已有工作区（数据库、项目、素材、配置、审核记录）必须原样可打开。

## 2. 为什么可以只剩这两个入口

- 人对小芽的操作已经全部有 Web 界面：扫码登录、设置、跑环境修复、AI 委托、人工审核、发布确认、素材与知识库、剪映配音试听。桌面窗口把这些**原样搬进应用**即可，不需要新增业务。
- Agent 需要的是可发现、有 schema 的工具，而不是终端文本；MCP 已经覆盖 23 个工具。
- 因此 CLI 只剩"开发和运维方便"的价值，不再是产品必需。删除后只维护"桌面 UI + MCP 工具"两条适配层，减少文档、参数和测试的三份重复。

## 3. 现状盘点（改造面）

### 3.1 规模与去向

| 位置 | 现状 | 去向 |
| --- | --- | --- |
| `crates/frameflow` | CLI 入口，`main.rs` 约 80 KB、clap、18 个顶层子命令；`mcp serve` 目前也挂在这个二进制下 | 删除 CLI 产品；把 `mcp serve` 入口挪到桌面可执行文件的无界面模式 |
| `crates/frameflow-server/src/http.rs` | 1,095 行：**57 条路由**（3 个静态资源 + 54 个 API 路由，后者含 **64 个方法处理器**）、项目文件 Range 响应、localhost 守卫 | handler 里的业务组装抽到与传输无关的桥接层后删除 HTTP 层 |
| `crates/frameflow-server/src/mcp.rs` | 812 行；23 个 MCP 工具；stdio JSON-RPC 2.0；stdout 只写协议 | 原样迁到独立 crate（建议 `frameflow-mcp`），工具与协议不动 |
| `crates/frameflow-server/web/` | 20 个文件、约 633 KB：中文界面 HTML/CSS/JS，无外部 CDN | 搬到 `crates/frameflow-desktop/ui/`，由 Tauri 打包进桌面窗口 |
| `crates/frameflow-{app,core,media,adapters}` | 业务编排、领域模型、渲染、外部适配器 | 不动 |
| `docs/`、`scripts/`、测试 | README/OPERATIONS/CONFIGURATION/VERIFICATION 中约 110 处含 `frameflow` 的引用（含大量命令示例）；2 个依赖 Chrome + HTTP 的 UI 验收脚本 | 分阶段重写；`mcp_smoke.py` 尽量保持不改 |

### 3.2 决定改造做法的四个现状细节

1. **界面请求高度集中。** 所有 JS 请求都经 `crates/frameflow-server/web/app.js:485` 的 `api(path, options)`，其他模块调用它；`http.rs:235-263` 在服务端把 8 个模块 JS 拼进 `app.js`。→ 只要换掉 `api()` 的实现（`fetch` → Tauri `invoke`），绝大多数界面代码不用动。
2. **不是所有资源都能走 JSON IPC。** 现有 3 类二进制响应：项目文件（`cover` / `video` / `subtitles` / `package-metadata`）、素材缩略图、TTS 试听 WAV；`project_file` 还实现了 **HTTP Range**（`http.rs:675-765`，含 `byte_range` 单测），视频拖动进度依赖它。→ 必须迁成 Tauri 自定义协议（带 Range），不能只换成普通 invoke 返回 JSON。
3. **桌面和 MCP 会同时打开同一个工作区。** 现在 SQLite 已设 `journal_mode=WAL` + 5 秒 `busy_timeout`（`crates/frameflow-core/src/store.rs:20-24`），`StudioService` 还有按项目的文件锁（`crates/frameflow-app/src/studio.rs:207-212`）。→ 有并发基础，但需要补桌面 + MCP 同时操作的回归测试。
4. `workbench_guard`（`http.rs:151` 起）只防浏览器跨站访问；HTTP 层删除后一起删。新的边界是 Tauri 窗口的 IPC：capabilities 最小化、不引入 shell/fs 宽权限、CSP 只允许本地资源。

### 3.3 CLI 的 18 个子命令去向

| CLI 子命令 | 桌面端去处（现有 Web 接口已有） | MCP 对应工具 |
| --- | --- | --- |
| `init` | 首次启动自动初始化 / 打开工作区 | — |
| `doctor` | 设置 → 运行环境（修复、复检） | `frameflow_run_doctor` |
| `sample` | 示例体验入口（现有 `/api/sample` 与 `runSampleFlow`） | — |
| `project` | 项目列表 / 新建 / 详情 / 回收站 | `frameflow_list_projects`、`frameflow_get_project`、`frameflow_create_video` |
| `generate` | 项目内"生成脚本" | `frameflow_generate_script` |
| `team` | 项目创作组 | — |
| `produce` | 项目内"制作" | `frameflow_produce_video` |
| `review` | AI 预审 + 人工审核面板 | `frameflow_run_ai_review`；**人工结论只在桌面** |
| `asset` | 资料库素材页 | `frameflow_list_assets`、`frameflow_ingest_asset`、`frameflow_set_asset_scope`（删除素材只在桌面） |
| `knowledge` | 知识库页 | `frameflow_list_knowledge`、`frameflow_search_knowledge`、`frameflow_save_knowledge`、`frameflow_delete_knowledge` |
| `account` | 抖音账号页、扫码登录、历史账号管理 | `frameflow_list_accounts`、`frameflow_douyin_account_status`；**登录只在桌面** |
| `settings` | 设置页（模型、配音、集成开关） | — |
| `publish` | 发布预审、逐账号确认执行 | `frameflow_preview_publication`、`frameflow_execute_publication`；**人工确认只在桌面** |
| `jianying` | 设置页的剪映配音试听 | `frameflow_jianying_list_tools`、`frameflow_jianying_read_tool`；`jianying call --write` 不保留 |
| `tikhub` | 抖音数据 → 外部对标 | `frameflow_tikhub_lookup`；清缓存只在桌面 |
| `douyin-data` | 抖音数据 → 我的数据 | `frameflow_douyin_own_data` |
| `mcp` | —（保留为无界面 stdio 模式，见 4.2） | 同左 |
| `studio` | 删除：由桌面窗口替代 | — |

核对结论：除 `jianying call --write` 这个高级桥接命令和 CLI 的 `--json` 文本输出外，其余 CLI 能力在现有 Web 接口或 MCP 中都有对应；`sample`、`team`、AI 委托、设置、扫码登录、人工审核都有现成 Web 路由，不需要新业务逻辑。

## 4. 目标结构

```text
┌──────────────────────── 小芽桌面应用（frameflow.exe，默认 GUI）────────────────────────┐
│  Tauri 2 窗口（WebView2）                                                              │
│    现有 HTML/CSS/JS 界面 —— api() 改为 invoke("api_call", {method, path, body})         │
│    <img>/<video>/<audio> → 自定义协议 ff://（封面、视频 Range、缩略图、试听 WAV）        │
│    下载 → 系统保存对话框；外部链接 → 系统浏览器                                         │
└───────────────────────────────┬────────────────────────────────────────────────────────┘
                                │ Arc<StudioService>（进程内）
        frameflow-bridge（64 个操作，传输无关）  ──▶  StudioService
                                                       │
        frameflow-app · frameflow-core · frameflow-media · frameflow-adapters（全部保留）
                                                       │
┌───────────────────────────────┴────────────────────────────────────────────────────────┐
│ 同一 exe 的无界面模式：frameflow.exe --workspace <dir> mcp serve                        │
│  stdio JSON-RPC 2.0 → 23 个 MCP 工具（代码从 mcp.rs 迁来，行为不变）                     │
└─────────────────────────────────────────────────────────────────────────────────────────┘
```

### 4.1 桌面壳：新增 `crates/frameflow-desktop`（Tauri 2）

- **界面**：把 `crates/frameflow-server/web/` 移到 `crates/frameflow-desktop/ui/`，作为 Tauri 的静态 `frontendDist`。没有 Node 前端构建；把原来的"服务端运行时拼接模块 JS"改成静态加载（按原顺序加载 8 个模块脚本，或在构建时合并）。窗口标题用「小芽」，**可执行文件名保留 `frameflow.exe`**（现有 MCP 挂载配置里的路径不用改）。
- **IPC**：新增 `#[tauri::command] async fn api_call(service, method, path, body) -> Result<Value, ApiError>`。`path` 沿用现有 64 个操作的路径（含查询串）作为进程内操作 ID，首版目标是**等价搬迁**而不是重设计 API；之后是否拆成强类型命令不影响上线。`api()` 只把 `fetch` 换成 `invoke`，保留 `{error:{code,message}}` 的错误形状和现在的 `err.code` 用法。
- **桥接层**：新增 `frameflow-bridge`（只依赖 `frameflow-app`/`frameflow-core` + serde）。把 `http.rs` 每个 handler 里"解析参数 → 调 StudioService → 拼 JSON"的部分搬进来；过渡期 Axum handler 只做提取和转发，桌面 `api_call` 直接调用同一份函数。这样回归面最小，也方便先写测试再删 HTTP。
- **二进制资源**：注册自定义协议（如 `ff://`；Tauri 在 Windows 上会以 `http://ff.localhost/…` 暴露，具体以所用 Tauri 版本为准）读当前工作区内、按项目/素材 ID 校验过的文件；保留 `project_file` 的 Range 语义（`206`/`416`、`Content-Range`、`Accept-Ranges`，复用 `byte_range` 单测）。覆盖：项目 cover / video / subtitles / package-metadata、素材缩略图、TTS 试听 WAV。`<video>` poster/source、`<img>`、`<audio>` 的写死 URL 改成统一 `mediaUrl()` 助手；避免整段视频读进内存（Range/分块返回）。
- **下载**：现在的 `<a download>` 改为按钮 → Tauri `dialog.save` 选目标 → Rust 端校验后复制文件；不放开 fs 的广泛权限。
- **外链与剪贴板**：TikHub 文档等外链用 `opener` 打开系统浏览器，不在 WebView 内导航；`navigator.clipboard` 的"复制上下文"在 WebView 里验证，不行则换 Tauri clipboard 插件。
- **工作区**：安装后的 exe 没有有意义的当前目录，不能沿用 CLI 的 `--workspace .`。建议：默认工作区放应用数据目录（Tauri path resolver），首次启动/菜单提供"打开已有工作区"（选 `demo-workspace` 或旧工作区即可直接读），记住上次路径；`FRAMEFLOW_WORKSPACE` 仅保留给开发和自动化测试。**这一点需确认**（见第 6 节）。
- **窗口与长任务**：`invoke` 异步等待现有长操作（制作、AI 预审），界面现有的 loading 状态照旧；`StudioService` 仍是 `Arc` 共享状态。按项目文件锁与 SQLite 并发设置保留。
- **打包**：`cargo tauri build` 产 Windows 安装包（NSIS/MSI）；WebView2 Runtime 由安装器处理（Win11 自带，Win10 需引导）。签名、自动更新本次不做。开发/构建依赖 Rust + Tauri CLI + WebView2；剪映接入的 Node 依赖不变。
- **安全**：去掉 `workbench_guard` 和端口监听；Tauri capabilities 只开主窗口必需项（dialog/opener），CSP 仅允许本地与自定义协议（现有大量内联 `style` 需显式允许）；不引入 shell/fs 通配权限。

### 4.2 MCP：独立 stdio 入口（同一个 exe 的无界面模式）

- **协议和工具不变**：23 个工具、`initialize / tools/list / tools/call`、换行分隔 JSON-RPC 2.0 全部保留。`mcp.rs` 整体迁到 `frameflow-mcp`（或桌面 crate 的 mcp 模块），只是换位置。
- **启动方式**：无参数 → 打开 Tauri 窗口；`frameflow.exe --workspace <目录> mcp serve` → 在 Tauri 初始化之前进入 stdio MCP 循环。**现有 MCP 挂载写法可以沿用**：command 指向可执行文件（按实际安装位置），args 不变。这不是给用户的 CLI：不提供 `--help`、没有 `init/doctor/...` 等其他子命令、不出现在产品文档的命令行教程里。
- **stdout 纪律**：stdout 只写 JSON-RPC；日志/tracing 只去 stderr（沿用现有做法）。
- **一个需要先验证的 Windows 细节**：Tauri 发布版窗口程序是 GUI 子系统（`windows_subsystem = "windows"`）。由 MCP 客户端用管道拉起时通常仍能读写 stdin/stdout，但必须在阶段 3 用真实 MCP 客户端验证。若不可用，退路是同 crate 再产一个控制台子系统的 `frameflow-mcp.exe`（代码共用，只换 MCP 客户端里的 command 路径）。
- **权限边界不扩大**：不新增人工审核通过、扫码登录确认、设置写入等"人"的工具；`allow_remote_publish` 默认关闭。桌面窗口是这些动作的唯一入口。
- **并发**：桌面和 MCP 可同时开同一工作区（WAL + busy_timeout + 项目锁）；补一个 "桌面打开时 MCP 创建/制作/预审" 的回归。MCP 进程不热加载桌面修改的配置（与现在一致）。

### 4.3 删除清单（完成迁移后）

- 删除 `crates/frameflow` 整个 CLI crate（`main.rs` 80 KB、clap 依赖、18 个子命令和打印函数）；先把 `mcp serve` 入口和 `--workspace` 解析挪走。
- 删除 `crates/frameflow-server/src/http.rs`（1,095 行）、静态资源嵌入、`serve_studio` / `bind_studio` / `workbench_guard`；删除 `frameflow-server` crate；workspace 依赖里的 `axum`、`tower-http` 一并移除（clap 同时移除）。
- `web/` 移入桌面 crate，不再有 `INDEX_HTML` / `APP_JS` / `APP_CSS` 的 `include_str!` 运行时分发。
- 文档：`README.md` 的快速开始、CLI 命令段、"给本地 Agent：CLI 或 MCP"；`docs/architecture.md` 的入口/架构图；`docs/OPERATIONS.md`、`docs/CONFIGURATION.md`、`docs/VERIFICATION.md` 中的 CLI 步骤；`docs/productization.md` 里的 CLI/HTTP 表述。改为"桌面应用 + MCP"两条路。
- `scripts/ui_v7.cjs`、`scripts/ui_editorial_recovery.cjs` 依赖 Chrome + 本地 HTTP，需要替换成 Tauri WebDriver 验收或重写；`scripts/mcp_smoke.py` 若保持上述启动方式则不用改；`legacy_douyin_bridge.py` 无关。

## 5. 阶段计划（每阶段可单独验收，未验收不删旧入口）

| 阶段 | 内容 | 完成判据 |
| --- | --- | --- |
| **M1 桥接层** | 新建 `frameflow-bridge`；把 64 个 API 操作从 Axum handler 抽出来；Axum handler 变薄；`byte_range` 测试随之迁移 | `cargo test --workspace` 全绿；Web 工作台行为不变 |
| **M2 Tauri 桌面壳** | 新建 `frameflow-desktop`；搬 UI 资源；`api()` 改 `invoke`；自定义协议 + Range；下载/外链/工作区/打包 | 窗口内跑通主链路（见 6 节），视频可拖动、封面/缩略图/试听/二维码/下载正常，进程不监听端口；Web 入口仍保留以便对照 |
| **M3 MCP 独立入口** | 迁 `mcp.rs` 到 `frameflow-mcp`；桌面 exe 无界面模式；验证 GUI 子系统 stdio | `scripts/mcp_smoke.py` 通过；23 工具不变；现有挂载 JSON 不改能启动；桌面打开时 MCP 可用 |
| **M4 删除旧入口** | 删 CLI crate、HTTP 层、`axum`/`tower-http`/`clap`；更新文档与脚本；清掉 `studio` 命令说明 | 仓库不再有 CLI/HTTP 入口；`cargo test --workspace`、`cargo tauri build` 通过 |
| **M5 验收打包** | Windows 安装包；干净环境安装启动；主链路 + MCP 联调验收；更新 `VERIFICATION.md` | 安装后无终端依赖可跑；验收清单全部通过并留证据 |

顺序的理由：先抽桥接层，把 64 个 handler 的回归风险控制在旧入口还能对照的时候；Tauri 壳先跑通再把 MCP 入口挪走；最后才删旧代码和文档。任何阶段失败都可以停在"仍有旧入口可用"的状态。

## 6. 验收清单与风险

**验收（Windows）：**

- 双击 exe → 出现「小芽」窗口，无控制台、无监听端口；能打开已有工作区并看到原有项目/账号/发布记录。
- 创建项目 → 制作（脚本、配音、画面、QA、AI 预审）→ 人工审核 → 发布预审 → dry-run；视频可播放与拖动；封面、素材缩略图、试听 WAV、下载成片、扫码登录（用现有替身）都正常。
- 设置 → 运行环境修复/复检；AI 委托；知识库与素材范围；TikHub 查询（mock）。
- 用现有 MCP JSON 配置启动：`tools/list` 23 个；Agent 能创建、制作、AI 预审、发布预审；人工审核工具仍不存在；远程发布默认仍被拒。
- 桌面打开时，MCP 同时创建/制作/预审不撞库（WAL/busy_timeout/项目锁回归）。
- 干净 Windows 机器安装包可启动（WebView2 已装或由安装器引导）。

**风险与对策：**

- **GUI 子系统 + stdio**（4.2）：先验证；失败则换独立控制台子系统 `frameflow-mcp.exe`。
- **64 个 handler 搬迁回归**：先桥接、旧 HTTP 对照、测试先行；JSON 形状与错误码保持。
- **视频 Range / 大文件**：自定义协议必须保留 206/416 与 `Accept-Ranges`，不要整段进内存；`video_seek_ranges` 单测跟着迁移。
- **WebView 差异**：`<a download>`、`navigator.clipboard`、外链跳转、CSP 与内联样式要逐项过；外链用系统浏览器。
- **工作区位置变化**：旧 `--workspace` 改为桌面"打开已有工作区"；默认路径与 `FRAMEFLOW_WORKSPACE` 规则要先定（见下）。
- **多进程一致性**：WAL/busy_timeout 已有，补并发测试；同工作区多开桌面实例可加单实例守卫。
- **验收脚本**：两个 Chrome UI 脚本不能直接用于 Tauri，需要 WebDriver（WebView2）或手工证据替代；不能算作"已验证"直到替换完成。
- **工作量大头在文档和验收**：约 110 处含 `frameflow` 的文档引用要逐段重写，别当成改代码的尾巴。

**需要你确认的默认项（不确认就按推荐值做）：**

1. 默认工作区放在应用数据目录、首次启动可"打开已有工作区"（推荐）；`demo-workspace` 可直接选。
2. 可执行文件名保留 `frameflow.exe`（推荐，现有 MCP 配置不用改）；窗口/安装名用「小芽」。
3. `jianying call --write` 不迁入桌面（推荐；只保留剪映配音试听和 MCP 的只读发现）。
4. 本轮只验收 Windows（推荐）。

确认后从 **M1 桥接层** 开始实现；到时再改代码，不在本方案阶段动业务。

---

## 7. 实施结果（2026-12-23）

M1–M5 已实施，验收见 验证记录。

- 删除 `crates/frameflow`（CLI）与 `crates/frameflow-server`（HTTP + web 副本）；新增 `frameflow-bridge`、`frameflow-mcp`、`frameflow-desktop`、`frameflow-testkit`。
- `frameflow-bridge::dispatch` 覆盖旧 HTTP 的 64 个 API 操作（脚本逐项比对旧路由表，无缺失/多余）；`byte_range` 测试随迁。
- Tauri 2.13.1 桌面窗口可运行；`api()` 改 invoke；`ff://` 自定义协议验证了封面与视频 Range（44.63 秒视频 seek 到 5 秒）；默认工作区在应用数据目录，新增「更换工作区…」；`save_project_file` / `open_project_file` / `open_external` 已注册。
- MCP 仍是 23 个工具；同一个 exe 的 `--workspace <目录> mcp serve` 在 debug 构建下通过管道实测；`scripts/mcp_smoke.py` 全流程 exit 0（用仅测试用的 `frameflow-testkit` 代替旧 CLI 的添加账号/人工审核步骤）。
- `cargo test --workspace --no-fail-fast`：166 通过 / 0 失败；真实桌面验收通过（验收脚本不随公开源码分发）。
- **偏差**：`allow_remote_publish` 收窄为只约束 MCP；桌面逐账号确认取代旧 CLI 的 `--confirm`，可真实发布。`tauri.conf.json` 的 `csp` 暂为 `null`（原计划写“CSP 仅允许本地”，尚未收紧）。原 Chrome+HTTP UI 验收脚本已移除，由 WebView2 CDP 的 `scripts/desktop_smoke.mjs` 取代。系统保存/打开对话框、桌面扫码登录与 TTS 试听等人工交互尚未自动验证。M5 已完成：release 与安装版 exe 的 MCP stdio/桌面 smoke 均通过；NSIS 安装包 `target/release/bundle/nsis/小芽_0.1.0_x64-setup.exe` 已生成并经本机静默安装/卸载验证（未签名、未在独立干净机器验收）。

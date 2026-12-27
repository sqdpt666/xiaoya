# 小芽 · 视频创作

小芽（FrameFlow）是一个面向 Windows 的本地视频创作工作台：从选题、脚本、配音、素材到画面、封面、字幕、检查与交付，尽量把一条短视频生产流程放在同一个桌面应用里。它不是自动发布机器人，也不会绕过人工审核与平台规则。

- 技术栈：Rust + [Tauri 2](https://v2.tauri.app/)（Windows WebView2），内置无框架的 HTML/CSS/JS 界面；媒体处理使用本机 FFmpeg/FFprobe。
- 当前版本：**v0.1.1**（Windows x64，NSIS 安装包，未做 Windows Authenticode 代码签名）。
- 公开仓库：<https://github.com/sqdpt666/xiaoya>
- 许可证：[MIT](LICENSE)

## 功能概览

- **本地工作区**：项目、素材、知识库、配置保存在你选择的本机目录；不依赖云端账号登录即可创建与管理项目。
- **AI 脚本与审查**：支持内置离线提纲、OpenAI 兼容 Chat Completions API、或本机 CLI 写作工具；API 密钥只保存环境变量名，不保存密钥值。
- **能力接入中心**：生图/生视频模型可配置为 OpenAI 兼容、MiniMax、字节 · 火山方舟（Seedream / Seedance）、千问 · 阿里云百炼万相；配置好后可手动试跑，也可在 **AI 策略生成** 中把生图/生视频作为工具交给支持 function calling 的 AI 调用。生成结果带「AI生成」标签进入素材库，不会自动剪入成片。
- **视频制作流水线**：脚本分镜、配音（系统语音 / 火山语音 / OpenAI 兼容 / 本机 CLI）、选材与成片渲染、封面/字幕、检查与交付包。质量和可用性取决于本机媒体工具与已配置的模型服务。
- **MCP**：同一可执行文件支持 `mcp serve` stdio MCP 服务，可供支持 MCP 的 AI 工具调用；也提供能力接入页的 stdio MCP 工具发现与 `frameflow_generate_image` / `frameflow_generate_video` 生成工具。

详细配置见 [配置说明](docs/CONFIGURATION.md)，生图/视频与 AI 工具接入见 [能力接入指南](docs/CAPABILITY_HUB.md)，架构见 [架构说明](docs/architecture.md)。

## 从源码构建（Windows）

前置条件：Windows 10/11 x64、Rust 稳定版工具链（MSVC）、Node.js 20+、Visual Studio C++ Build Tools/Windows SDK、WebView2 Runtime（Windows 11 通常已自带）。界面构建脚本为 Python 3。生成视频需要本机安装 FFmpeg 与 FFprobe。

```powershell
# 1. 获取源码
git clone https://github.com/sqdpt666/xiaoya.git
Set-Location xiaoya

# 2. 重建界面 bundle（修改 ui/*.js、ui/*.css 后必须执行；普通构建 build.rs 也会自动重建）
python scripts/build_ui.py

# 3. 运行单元测试（按需）
cargo test -p frameflow-core --lib
cargo test -p frameflow-media --lib
cargo test -p frameflow-app --lib

# 4. 构建 Windows NSIS 安装包（输出在 target/release/bundle/nsis/）
Push-Location crates/frameflow-desktop
npx --yes @tauri-apps/cli@2.13.1 build --bundles nsis --ci --no-binary-patching
Pop-Location
```

开发调试可直接运行桌面主程序（需要 WebView2 与图形桌面）：

```powershell
cargo run -p frameflow-desktop
```

可选：设置 `FRAMEFLOW_WORKSPACE=<目录>` 指定本机工作区；不带参数时会使用应用数据目录并记忆上次选择的工作区。不要把真实工作区、`config.toml`、数据库、生成素材或 API 密钥提交到公开仓库。

> 本仓库只提供源码与构建所需的许可资源；预编译安装包通过 [GitHub Releases](https://github.com/sqdpt666/xiaoya/releases) 发布。仓库不包含测试截图、验收日志、NASA 测试片段、用户生成资产或签名私钥。

## 应用内更新（GitHub Releases）

从 v0.1.1 起，应用可在 **设置 → 关于与更新** 中手动检查更新：访问 GitHub Releases 上 `latest.json` → 下载 NSIS 安装包 → 用内置公钥校验 Tauri Updater 签名 → 启动安装 → 自动重启。只配置了 GitHub 一个更新源，未配置 Gitee；Windows x64 优先。

发布新版本需要 GitHub Actions 中的 `TAURI_SIGNING_PRIVATE_KEY`（及可选密码）Secret；工作流自动构建、签名安装包、生成 `latest.json`/SHA-256，并先上传草稿 Release 全部资产再发布。完整步骤、密钥备份、故障排查与本地清单生成见 **[docs/UPDATES.md](docs/UPDATES.md)**。

> 更新包签名用于验证更新来源与完整性，不等同于 Windows Authenticode 代码签名；SmartScreen 仍可能提示。手动从 GitHub Releases 下载并安装第一个带更新模块的版本一次后，后续版本才可全流程应用内更新。

## 目录结构（公开源码）

| 路径 | 说明 |
|---|---|
| `crates/frameflow-core` | 数据模型、配置、脚本校验、排版估算等核心库 |
| `crates/frameflow-media` | 配音/音频、视频渲染、图片与字体等媒体能力 |
| `crates/frameflow-adapters` | AI/模型、TTS、发布、MCP 适配器 |
| `crates/frameflow-app` | 工作区服务：项目、素材、脚本、能力接入、更新相关业务 |
| `crates/frameflow-bridge` | 无传输依赖的 JSON API 路由（桌面与测试共用） |
| `crates/frameflow-mcp` | stdio MCP 服务（项目/素材/知识库/生成工具等） |
| `crates/frameflow-desktop` | Tauri 桌面程序：窗口、命令、更新、界面（`ui/`）、图标与许可资源 |
| `crates/frameflow-testkit` | 测试辅助程序，不随桌面安装包发布 |
| `.github/workflows/release.yml` | GitHub Actions：构建并发布带签名的 Windows 更新包 |
| `scripts/` | 公开的构建/许可/更新清单脚本（`build_ui.py`、`third_party_notices.py`、`make_update_manifest.py`） |
| `docs/` | 公开文档：能力接入、配置、架构、脚本格式、第三方许可、应用内更新 |
| `crates/frameflow-desktop/resources/third-party` | 桌面安装包随附的第三方许可文本与清单（由生成脚本产出） |
| `licenses-overrides/` | 个别 crate 缺少随包许可文本时的上游补充文本与来源记录 |

默认不公开：`target/`、`.research/`、`.tools/`、`.cargo/`、`.secrets/`、`dist/`、`data/`、`projects/`、`assets/`、`demo-workspace/`、本地 `config.toml`、`docs/evidence/`、`docs/images/`、`docs/research/` 以及内部验收记录；详见 [.gitignore](.gitignore)。

## 隐私与使用边界

- API 密钥只通过环境变量读取，配置只存变量名；不要把密钥粘贴到仓库、Issue、聊天记录或 `config.toml`。
- 应用不承诺自动发布到任何平台；抖音等平台的发布功能需要用户自己完成授权、审核与确认，请遵守平台服务条款、AI 生成内容标识、音乐/肖像/商标等法规与平台规则。
- 通过 AI 能力生成或调用第三方模型可能产生费用；生成内容需要人工核验事实、版权与合规性。项目不包含任何真实模型服务密钥，也不对第三方模型质量、可用性或计费作保证。
- 这是独立开源项目，与抖音、字节跳动、MiniMax、阿里云、OpenAI 等公司无隶属或背书关系；相关名称仅用于说明兼容接口。
- 本仓库公开源码中不包含签名私钥或真实用户数据；发布构建与版本标签由维护者在 GitHub 上管理。

## 第三方许可

Rust crates、字体、FFmpeg（如由用户单独安装）及其他第三方组件遵循各自许可证；安装包随附 `THIRD_PARTY_NOTICES.txt`、`licenses/` 与 `LICENSE`。生成脚本见 `scripts/third_party_notices.py`，补充文本与来源见 [licenses-overrides/manifest.json](licenses-overrides/manifest.json) 及 [第三方许可说明](docs/THIRD_PARTY.md)。第三方许可是对声明与随包文本的清单整理，不构成法律意见。

# 小芽 · 视频创作

小芽（FrameFlow）是一款面向 Windows 的本地视频创作工作台，把选题、脚本、配音、素材、画面、封面、字幕、检查与交付放在同一个桌面应用里，帮助你更专注地完成一条短视频。

- 技术栈：Rust、[Tauri 2](https://v2.tauri.app/)（Windows WebView2）、HTML/CSS/JS 界面；媒体处理使用本机 FFmpeg / FFprobe。
- 当前版本：**1.2.0**（Windows x64，NSIS 安装包；含模型渠道统一管理与自动降级、智能体团队编排、舞台分镜渲染与口型表现优化）。
- 下载：[GitHub Releases](https://github.com/sqdpt666/xiaoya/releases)
- 许可证：[MIT](LICENSE)

## 功能概览

- **本地工作区**：项目、素材、知识库、抖音账号资料与配置保存在你选择的本机目录；无需云端账号即可创建和管理项目。工作区入口在「设置 → 本机工作区」，一个工作区可保存多个抖音账号资料，不与某个抖音账号绑定。
- **模型渠道与自动降级**：在「设置 → 模型渠道」用统一的有序列表管理服务商接入；一个渠道可同时支持大模型、生图、生视频、语音合成四种能力，并可分别绑定模型与密钥。调用时按渠道顺序优先；当前渠道额度不足、限流、鉴权失败或无法连接时自动降级到下一个可用渠道（超时与已受理的视频任务不重试，避免重复计费）。大模型能力可配置上下文窗口与最大输出 token，上下文窗口会用于裁剪参考资料并预留输出空间。API 密钥优先从环境变量读取，也可在渠道编辑器中粘贴后写入 Windows 凭据管理器；工作区配置只保存变量名，不保存密钥值。旧工作区的单模型配置会自动迁移为默认渠道。
- **AI 脚本与审查**：支持内置离线提纲、模型渠道（OpenAI 兼容 Chat Completions API，支持渠道降级），或调用本机 CLI 写作工具。在「设置 → 脚本写作」可点 **测试连接与工具调用**，用当前配置发 1–2 个极小请求，确认模型能否写脚本、能否用于需要工具调用的 AI 策略生成（不会保存设置或回显密钥）。
- **生成与工具**：生图、生视频渠道可配置为 OpenAI 兼容、MiniMax、字节 · 火山方舟（Seedream / Seedance）、千问 · 阿里云百炼万相；在「设置 → 生成与工具」可手动试跑，也可在「AI 策略生成」中把生图/生视频作为工具交给支持 function calling 的模型调用。**分镜编辑器里可以为任意一幕按镜头生成图片或视频，成功后自动绑定到该幕**（不会改动其他幕，也不会自动重新配音）；长任务落库保存，重启应用后可继续查询已提交的远端任务，不会重复提交。生成结果带「AI生成」标签进入素材库。真实供应商兼容性仍需自备密钥实测，见下方说明。
- **视频制作**：脚本分镜、配音（Windows 系统语音 / 火山语音 / OpenAI 兼容 / 本机 CLI）、选材与成片渲染、封面与字幕、检查与交付包。实际效果取决于本机媒体环境和已配置的模型服务。
- **智能体团队编排**：侧栏「智能体」提供 OCCA 风格的多 Agent 编排台：声明式团队方案（唯一主 Agent + 按汇报关系组成的子 Agent 层级、任务依赖 DAG、动作目录、`auto` / `confirm` / `human` 执行方式）、任务级单步/自动运行、失败即停不重试、运行步骤与交接日志，以及可视化团队方案编辑器（可复制内置方案、增删成员与任务、调整依赖并应用到项目）。人工审核与发布固定为人工关口，Agent 不会代你通过或发布；任务状态始终从真实产物推导。
- **MCP**：同一可执行文件支持 `mcp serve` stdio MCP 服务，供支持 MCP 的 AI 工具调用；能力接入页也支持 stdio MCP 工具发现，以及 `frameflow_generate_image` / `frameflow_generate_video` 生成工具。

## 安装与开始使用

1. 从 [GitHub Releases](https://github.com/sqdpt666/xiaoya/releases) 下载最新版 Windows x64 安装包并安装。
2. 首次启动时，小芽会创建工作区并保存项目、素材与配置；也可以在左下角选择其他本机目录作为工作区。
3. 在「设置 → 模型渠道」添加模型服务（大模型 / 生图 / 生视频 / 语音合成按需勾选），在「设置 → 生成与工具」中按需配置 MCP 工具，然后创建项目开始创作。

**环境要求**：Windows 10/11 x64、WebView2 Runtime（Windows 11 通常已自带；旧版系统可从 Microsoft 官网安装 Evergreen Runtime）。生成或渲染视频需要 FFmpeg 与 FFprobe：可在首页「开始前检查」一键下载并校验到当前工作区（不写入系统 PATH），也可自行安装后加入 `PATH` 或在设置中指定路径。

> 安装包使用 Tauri Updater 签名保护应用内更新，尚未配置 Windows Authenticode 代码签名，Windows SmartScreen 可能显示提示。可从 Release 页面核对 `SHA256SUMS.txt` 后运行安装包。

## 应用内更新

在「设置 → 关于与更新」中点击「检查更新」，小芽会从 GitHub Releases 获取最新正式版本；发现新版后，确认即可下载、校验签名、启动安装并自动重启到新版本。

- 更新源只有 GitHub Releases。
- 更新不会删除工作区中的项目、素材和配置，升级前仍建议保存正在编辑的内容。
- 更新包签名用于验证来源与完整性，不等同于 Windows 代码签名。

发布流程、签名说明与故障排查见 [应用内更新说明](docs/UPDATES.md)。

## 文档

- [配置说明](docs/CONFIGURATION.md)：工作区、模型、配音、存储与外部命令配置
- [分镜级生成与返工粒度](docs/SCENE_GENERATION.md)：按镜头生成画面、任务恢复、不重复计费、密钥凭据库与提示词契约
- [能力接入指南](docs/CAPABILITY_HUB.md)：生图/生视频模型、MCP 工具与 AI 工具调用
- [脚本格式](docs/SCRIPT_FORMAT.md)：分镜脚本的数据结构与示例
- [兴趣卡](docs/INTEREST_CARDS.md)：兴趣卡创建、发布与本地管理
- [桌面 MCP](docs/DESKTOP_MCP_MIGRATION.md)：桌面应用与 MCP 的接入说明
- [架构说明](docs/architecture.md)：模块划分、数据流与本地安全边界
- [第三方许可](docs/THIRD_PARTY.md)：随包组件与许可文本说明
- [应用内更新](docs/UPDATES.md)：更新机制与版本发布

## 从源码构建

前置条件：

- Windows 10/11 x64
- Rust 稳定版工具链（MSVC）
- Node.js 20+ 与 npm/npx
- Visual Studio C++ Build Tools 与 Windows SDK
- WebView2 Runtime
- Python 3（用于界面构建及许可清单脚本）

```powershell
git clone https://github.com/sqdpt666/xiaoya.git
Set-Location xiaoya

# 仅构建桌面可执行文件（输出到 target/release/frameflow.exe）
cargo build --release -p frameflow-desktop
```

修改界面源码后，构建脚本会自动重建 bundle；也可以手动执行：

```powershell
python scripts/build_ui.py
```

制作带 Tauri Updater 签名的 Windows NSIS 发布安装包需要配置签名私钥，步骤见 [应用内更新说明](docs/UPDATES.md)。

## 项目结构

| 路径 | 说明 |
|---|---|
| `crates/frameflow-core` | 数据模型、配置、脚本校验、排版估算等核心库 |
| `crates/frameflow-media` | 配音/音频、视频渲染、图片与字体等媒体能力 |
| `crates/frameflow-adapters` | AI 模型、TTS、发布与 MCP 适配器 |
| `crates/frameflow-app` | 工作区服务：项目、素材、脚本、能力接入等业务 |
| `crates/frameflow-bridge` | 桌面与命令行共用的 JSON API 路由 |
| `crates/frameflow-mcp` | stdio MCP 服务 |
| `crates/frameflow-desktop` | Tauri 桌面程序：窗口、命令、更新、界面与许可资源 |
| `.github/workflows/release.yml` | GitHub Actions：构建并发布 Windows 安装包 |
| `scripts/` | 界面构建、第三方许可清单与更新清单脚本 |
| `docs/` | 产品文档 |
| `licenses-overrides/` | 部分第三方组件的上游补充许可文本与来源记录 |

## 隐私与使用边界

- API 密钥优先读取环境变量，也可在应用内保存到 Windows 凭据管理器（不会写进工作区配置、日志或接口响应）；不要把密钥、工作区数据或签名私钥提交到仓库、Issue 或公开对话中。
- 应用不自动发布到任何平台。抖音等平台的发布功能需要你自行完成授权、审核与确认，并遵守平台规则。
- AI 能力可能调用第三方模型并产生费用；生成内容需要人工核验事实、版权与合规性。项目不包含任何真实模型服务密钥，也不对第三方模型的质量、可用性或计费作保证。
- 小芽是独立开源项目，与抖音、字节跳动、MiniMax、阿里云、OpenAI 等公司无隶属或背书关系；相关名称仅用于说明兼容接口。

## 第三方许可

Rust crates、字体、FFmpeg（由用户单独安装）及其他第三方组件遵循各自许可证。安装包随附 `THIRD_PARTY_NOTICES.txt`、`licenses/` 与项目 `LICENSE`。补充文本与来源见 [licenses-overrides/manifest.json](licenses-overrides/manifest.json)，详见 [第三方许可说明](docs/THIRD_PARTY.md)。上述清单是许可信息整理，不构成法律意见。

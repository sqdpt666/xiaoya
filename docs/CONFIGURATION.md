# 配置说明

> 适用：桌面应用 + MCP（2026-12-23 接口收敛后）。旧 CLI 与 HTTP 工作台已移除；配置仍以工作区的 `config.toml` 为准，改完要重启桌面 / MCP 进程。

## 设置与诊断

「设置」页使用左侧分类菜单：**模型渠道、脚本写作、配音、生成与工具、渠道与数据源、本机工作区、视频工具与字体、关于与更新**。设置按区保存，当前桌面进程的后续任务立即读取，首次保存前备份到 `data/config.backup.toml`。直接修改 `config.toml` 或环境变量后，重启桌面应用（以及已运行的 MCP 进程）才会生效。桌面设置页面可选择已配置的本地 CLI，但不能设置命令或参数；自定义命令与参数请直接编辑 `config.toml`。「本机工作区」是这台电脑上保存项目、素材、知识库、抖音账号资料与配置的文件夹（默认 `%APPDATA%\top.pengtao666.xiaoya\workspace`），不需要云账号，也不与某个抖音账号绑定——一个工作区可以保存多个抖音账号资料；更换工作区的入口在「设置 → 本机工作区」。

## 模型渠道与自动降级

`[[channels.items]]` 是有序的渠道列表，一个渠道 = 一个服务商连接（`base_url` + 密钥环境变量 `api_key_env`），可以同时声明 `llm`（大模型）、`image`（生图）、`video`（生视频）、`speech`（语音合成）四种能力。每种能力都有独立的 `enabled`、模型与参数，以及可选的 `base_url` / `api_key_env` 覆盖（默认沿用渠道字段）。

- **调用顺序** = 渠道列表顺序。大模型按 `llm` 能力的启用渠道依次调用；生图 / 生视频 / 语音同理，只在声明了对应能力的渠道之间排队。
- **自动降级**（`[channels] fallback = true`，默认开启）：当前渠道明确拒绝（HTTP 401/402/403/429、额度/余额不足提示、鉴权失败、上下文超限、无法连接）且尚未产生结果时，自动尝试下一个可用渠道。**超时、连接中断等结果未知的情况、以及视频任务一旦提交（已有远端任务 id）后不会再换渠道或重复提交**，避免重复计费。每次生成任务会记录实际使用的渠道与是否降级。
- **大模型上下文**：`llm.context_tokens`（上下文窗口，token）用于估算并裁剪参考资料 / 本地素材清单、压缩工具对话中的旧消息，并给输出预留空间；`llm.max_output_tokens`（最大输出，token）在请求中作为 `max_tokens` 发送，留空则保持模型默认行为。两者都留空时行为与旧版一致。
- **模式开关**：`ai.provider = "openai"` 且存在启用的大模型渠道时，脚本写作 / 预审 / 委托使用渠道链；`tts.provider = "openai" | "volc"` 且存在启用的语音合成渠道时，配音使用渠道链。`builtin` / `cli` / `system` / `jianying` / `silence` 等本地方式不受渠道影响。在界面保存渠道时，若脚本写作仍是默认的 `builtin` 且首次启用大模型渠道，会自动切到 `openai`；若配音仍是默认系统语音，会切到首个启用的语音合成渠道。
- **旧配置兼容**：旧工作区只有 `[ai]` / `[tts]` / `[capabilities.image|video]` 单模型配置时，打开应用会在内存中迁移为一个 `id = "default"` 的渠道；在下一次保存时写入 `[[channels.items]]`。旧字段仍作为主渠道的镜像保留，因此旧版本或手工脚本读写这些字段依然有效。

```toml
[channels]
fallback = true

[[channels.items]]
id = "volc"
name = "火山方舟"
enabled = true
base_url = "https://ark.cn-beijing.volces.com/api/v3"
api_key_env = "ARK_API_KEY"
timeout_secs = 120

[channels.items.llm]
enabled = true
model = "doubao-seed-1-6-250615"
context_tokens = 128000
max_output_tokens = 4096
temperature = 0.6
reasoning_effort = "medium"
send_temperature = true

[channels.items.image]
enabled = true
protocol = "volc_image"
model = "doubao-seedream-4-0-260415"
size = "2048x2048"

[channels.items.speech]
enabled = true
protocol = "volc"
model = "seed-tts-3.0"
voice = "zh_female_vv_uranus_bigtts"
rate = 0
base_url = ""
api_key_env = "VOLC_TTS_API_KEY"

[[channels.items]]
id = "backup"
name = "备用渠道"
enabled = true
base_url = "https://api.openai.com/v1"
api_key_env = "OPENAI_API_KEY"

[channels.items.llm]
enabled = true
model = "gpt-4.1-mini"
context_tokens = 128000
max_output_tokens = 4096
```

脚本支持内置离线提纲、OpenAI 兼容聊天接口或本地 Agent CLI。OpenAI 兼容模式的请求支持以下参数：

- `temperature`（0–2）与 `send_temperature`：关闭发送开关时不携带温度，由模型默认决定。启用思考强度（非 `none`）时自动不发送温度，避免部分推理模型拒绝自定义温度。
- `reasoning_effort`：`none`、`minimal`、`low`、`medium`、`high`，留空时向模型默认行为。它通过 OpenAI Chat Completions 的顶层 `reasoning_effort` 字段发送，只对支持该参数的模型/网关生效；不支持时请明确设为“跟随模型”，或换用支持该参数的模型。脚本生成、AI 预审和委托的模型规划共用这套配置。
- `context_tokens`（上下文窗口，token）与 `max_output_tokens`（最大输出，token）：在「模型渠道 → 大模型能力」中配置（旧配置也可写在 `[ai]`）。设置上下文窗口后，小芽会按保守估算裁剪参考资料、素材清单与工具对话中的旧消息并预留输出空间；设置最大输出后会作为 `max_tokens` 发送，部分推理模型不支持该字段时可留空。留空表示跟随模型默认行为。
- 温度、思考强度与上下文窗口在「设置 → 模型渠道 → 编辑渠道 → 大模型」中配置；内置离线提纲不调用模型，因此不发送这些参数。

配音支持 **火山引擎豆包语音（原生 2.0 双向 WebSocket / 3.0 HTTP 流式）**、Windows 系统语音、OpenAI 兼容语音、本地 CLI、静音测试，以及实验性的**剪映配音**（见下节）。豆包语音的 `model` 填资源 ID（如 `seed-tts-2.0`、`seed-tts-3.0`），`voice` 填音色 ID，`api_key_env` 默认 `VOLC_TTS_API_KEY`。为兼容旧工作流，如果没有设置环境变量，会仅从 `~/.config/auto-video-workflow/volc.env` 读取 `VOLC_TTS_API_KEY`（或旧版 `VOLC_TTS_APP_ID` + `VOLC_TTS_ACCESS_TOKEN`）以及默认 `VOLC_TTS_RESOURCE_ID` / `VOLC_TTS_SPEAKER`；密钥不写入配置、不返回界面、不记录日志。豆包的 `rate` 档位为 -5 到 10，映射为原始 `speech_rate` 的 -50% 到 +100%；`tts.base_url` 留空使用官方服务。仍支持其他语音提供方：系统语音可在本机音色列表选择；第三方接口要求 HTTPS，本机回环允许 HTTP。在线试听会发送至多 200 字的文本并可能计费，设置页检测结果不代表上游授权、额度或实际音质有效。

「运行环境」可逐项修复、重新检测，涉及缺少软件、密钥或扫码授权时会给出操作引导。桌面窗口通过 Tauri IPC 读取/保存设置、试听与修复；应用不监听任何 HTTP 端口。修改模型不会重做已有作品。委托用量及启动条件见操作手册。

首次启动桌面应用时，工作区会生成 `<workspace>/config.toml`（桌面默认工作区是 `%APPDATA%\top.pengtao666.xiaoya\workspace`）。也可以复制下面的示例后修改。**密钥不要写进该文件**：配置只保存环境变量名，真实密钥放在启动进程的环境变量中。

当前默认值生成的完整形状如下（Toml 键顺序可能略有不同；某字段缺失时按默认值补齐）：

```toml
workspace_name = "我的视频工作室"

[ai]
provider = "builtin"                 # builtin | openai | cli
base_url = "https://api.openai.com/v1"
model = "gpt-4.1-mini"
api_key_env = "OPENAI_API_KEY"
timeout_secs = 120
temperature = 0.6
send_temperature = true              # false 时请求不发送 temperature
# reasoning_effort = "medium"        # none / minimal / low / medium / high；留空跟随模型
extra_instructions = ""

[ai.cli]
# command 未配置时不启用 CLI
args = []
timeout_secs = 300

[tts]
provider = "system"                  # Windows 默认；其他平台默认 silence
# voice = "Microsoft Huihui Desktop" # SAPI 音色名 / OpenAI voice 名
model = "tts-1"
base_url = "https://api.openai.com/v1"
api_key_env = "OPENAI_API_KEY"
timeout_secs = 90
rate = 0
trailing_silence_ms = 350
min_scene_secs = 1.8

# 豆包语音示例（切换 provider 后使用）：
# [tts]
# provider = "volc"
# voice = "zh_female_vv_uranus_bigtts"   # 或从旧工作流 VOLC_TTS_SPEAKER 读取
# model = "seed-tts-3.0"                 # 或 seed-tts-2.0 / 旧工作流 VOLC_TTS_RESOURCE_ID
# api_key_env = "VOLC_TTS_API_KEY"
# rate = 0                               # -5..=10，映射 -50%..+100%
# base_url = ""                          # 留空使用官方接口

[tts.cli]
args = []                            # 必须含 {out}；常用 {text_file}、{voice}
timeout_secs = 120

[video]
width = 1080
height = 1920
fps = 30
crf = 20
preset = "medium"
# font_bold = 'C:\Windows\Fonts\msyhbd.ttc'
# font_regular = 'C:\Windows\Fonts\msyh.ttc'
# ffmpeg_path = 'C:\tools\ffmpeg.exe'
# ffprobe_path = 'C:\tools\ffprobe.exe'

[publishers.douyin]
enabled = true
prefix_args = []
timeout_secs = 300
# program = 'C:\Users\me\AppData\Local\douyin-open-cli\bin\douyin-open-cli.exe'
# account_name = "我的抖音号"

[publishers.interest_card]
enabled = true
prefix_args = []
discover = true
# install_prefix = "tools/interest-card-cli"
timeout_secs = 300
create_timeout_secs = 330
# program = 'C:\Program Files\nodejs\interest-card-cli.cmd'

[publishers.external]
enabled = false
args = []
timeout_secs = 600
# program = "pwsh"

[jianying]
enabled = false                      # 可选剪辑入口，默认关闭；开启后才启动/连接剪映 MCP
program = "cmd.exe"
args = ["/d", "/c", "npx", "-y", "--registry=https://registry.npmjs.org/", "@capcut/jianying-mcp@0.8.118"]
startup_timeout_secs = 45
call_timeout_secs = 180
allow_write_tools = false

[tikhub]
enabled = false                      # 可选付费数据源；即使有 Token，也必须显式开启
base_url = "https://api.tikhub.io"
api_key_env = "TIKHUB_API_KEY"
timeout_secs = 45
cache_ttl_secs = 0

[research]
source = "builtin"                   # builtin（离线）| rss（自选免费 RSS/Atom）| tikhub（可选热榜）
rss_url = ""                         # 仅 source = "rss" 时必填；可用 {query} 代表 URL 编码后的关键词
timeout_secs = 20
max_items = 8

[policy]
max_title_chars = 20
min_tags = 3
max_tags = 5
min_video_secs = 8.0
max_video_secs = 180.0
require_qa = true
allow_remote_publish = false
```

非 Windows 平台 `[jianying]` 的默认 `program = "npx"`，`args` 为 `["-y", "--registry=https://registry.npmjs.org/", "@capcut/jianying-mcp@0.8.118"]`。macOS/Linux 也需在系统里有中文字体，或用 `video.font_bold` / `video.font_regular` 指向本地字体文件。

> 旧工作区里的 `[server]` 段已不再使用（应用不再监听 HTTP 端口）；保留在旧 `config.toml` 里不会影响启动。

## 1. 环境变量

| 变量 | 作用 |
| --- | --- |
| `FRAMEFLOW_WORKSPACE` | 临时覆盖桌面与 MCP 使用的工作区（优先级最高；此时桌面「更换工作区」会拒绝） |
| `FRAMEFLOW_LOG` | tracing 过滤器，如 `info`、`frameflow_app=debug`；默认 `warn`，日志只写 stderr |
| `OPENAI_API_KEY` | 默认 AI/TTS 的密钥变量名；可改成你自己的变量名（`api_key_env`） |
| `FRAMEFLOW_DOUYIN_CLI` | 抖音 CLI 可执行文件路径（优先级低于 `[publishers.douyin].program`，高于自动发现） |
| `FRAMEFLOW_INTEREST_CARD_CLI` | 兴趣卡 CLI 程序路径（优先级低于 `[publishers.interest_card].program`，高于自动发现） |

抖音 CLI 的 token 由 CLI 自己保存；FrameFlow 不读取、不复制 token 文件。使用 OpenAI 兼容服务时，把 `base_url` 改为服务商给出、且支持对应 `/chat/completions` 或 `/audio/speech` 的地址；不支持的接口不能仅靠改 URL 工作。

## 2. AI 提供方

同一份 `[ai]` 配置同时用于脚本生成与「审核（AI+人工）」阶段里的 AI 预审（`ReviewService`）。AI 预审只输出结构化报告，不会给出人工通过结论。

### builtin（默认）

不联网、不收费，生成一份五幕“可执行提纲”。它**不做事实调研**，不声称任何外部数据；适合离线体验和开发测试，不适合当作已完成调研的成品脚本直接发布。此模式下的 AI 预审是**内置离线规则预审**（QA 门禁、高风险用词扫描、来源记录、AI 声明、标题与封面一致性、目标账号数量等），会在桌面界面与 MCP 报告里明确标注“非生成式模型”，不会伪装成大模型审核。

### openai（OpenAI Chat Completions 兼容）

```toml
[ai]
provider = "openai"
base_url = "https://api.openai.com/v1"
model = "gpt-4.1-mini"
api_key_env = "OPENAI_API_KEY"
timeout_secs = 120
temperature = 0.6
extra_instructions = "面向第一次使用 AI 工具的自由职业者，少用术语。"
```

脚本生成请求 `POST {base_url}/chat/completions`，输出必须是一个 JSON 脚本书面。脚本解析或校验失败时在**同一次调用**里追加错误反馈重试一次；网络/HTTP 错误不重试，避免双倍计费。AI 预审会要求模型返回 `{summary, items:[{id,label,status,detail,suggestion}]}`；`status` 仅接受 pass/warn/fail，模型重新计算风险等级（任一 fail 为 high，任一 warn 为 medium，否则 low）。解析失败时该次 AI 预审失败，可在桌面窗口重试，不会伪造通过。

### cli（本地 Agent）

```toml
[ai]
provider = "cli"
[ai.cli]
command = "claude"
args = ["-p", "--output-format", "text"]
timeout_secs = 300
```

未在 `args` 中使用 `{prompt}` / `{prompt_file}` 时，完整提示词从 stdin 写入。也可以写：

```toml
args = ["run", "--prompt-file", "{prompt_file}"]
```

应用直接启动 `command`，不经过 shell。stdout 可以是 JSON，或带少量前后说明（取第一个完整 JSON 对象）。具体 CLI 参数因 Agent 产品/版本不同而异，请用该 CLI 的 `--help` 核对；应用不假定 Codex/Claude 等某一家存在。Windows 上若是 `.cmd`/`.ps1` 包装器，请把 `command` 设为实际可执行文件（例如 `cmd.exe` 并在 args 里 `/c ...`，或 `powershell.exe -File ...`）。

> `openai` / `cli` 两种 AI 预审调用已实现并有协议/解析测试；本机验收实际运行的是 `builtin` 规则预审，没有用真实第三方模型账号做付费端到端验证。

## 3. 配音

### system（Windows 默认）

用 Windows 内置 System.Speech（SAPI）合成，`voice` 为可选音色名（例如 `Microsoft Huihui Desktop`），`rate` 为 `-10..10`。不同系统的语音包不同；非 Windows 上会明确报不可用。它适合快速起步，不是专业音色服务。

### silence（测试）

生成静音音轨，供离线渲染、版式验收和前端测试。默认启动配置不会在 Windows 上选它；手动选它时 `doctor` 会显示提醒。

### openai

```toml
[tts]
provider = "openai"
base_url = "https://api.openai.com/v1"
model = "tts-1"
voice = "alloy"
api_key_env = "OPENAI_API_KEY"
timeout_secs = 90
```

按幕调用 `POST {base_url}/audio/speech`，`response_format="wav"`；返回的音频会交给 FFmpeg 解码为应用统一的 48 kHz 双声道 PCM。若服务返回 JSON 错误或空音频，会保留脱敏后的错误信息。`voice.model`、可用音色与计费以服务商为准。

### cli

```toml
[tts]
provider = "cli"
voice = ""
[tts.cli]
command = "python"
args = ["C:\\tools\\my_tts.py", "--text-file", "{text_file}", "--out", "{out}", "--voice", "{voice}"]
timeout_secs = 120
```

- `{text_file}`：本幕口播文本的 UTF-8 文件路径；
- `{out}`：**必须出现**，输出音频文件路径（WAV、MP3 等只要 FFmpeg 能解码）；
- `{voice}`：可选的音色参数。

命令成功退出后必须写出有效音频文件。这可用于接入你已有授权的本地/私有 TTS 服务。

### jianying（实验性，剪映桌面配音）

使用用户已登录的剪映桌面客户端及其官方 `@capcut/jianying-mcp@0.8.118` 连接器。先按 [剪映连接](#剪映连接与写入开关) 配置 `[jianying] enabled=true` 和 `allow_write_tools=true`，再在「模型与配音」把来源切换为“剪映配音 · 实验性（消耗剪映积分）”并保存。剪映官方要求剪映专业版 **≥12.0.0**；本次在 Windows 剪映 **12.0.0.15020** 验证，旧版被官方连接器拒绝。

- 每次试听或每幕配音会新建草稿，提交“用剪映内置文本朗读生成并加到当前时间线”的请求，经剪映客户端执行后由连接器导出音频，小芽再解码检查非静音并回传 WAV。实际音色、音质和是否完整读出由剪映助手决定，不是直连的确定性音色 API。
- `voice` 是给剪映助手的可选**音色偏好文本**（最多 80 字符，默认“自动选择”不发送偏好）。小芽与剪映助手之间的官方接口没有经小芽验证的完整音色库、音色 ID 参数或稳定选择协议；界面不声称列出全部音色，也不保证指定音色一定被采用。**候选开发版**在设置页试听中加入应用内切换草稿、稿子/真实候选音色确认、取消与继续原任务的界面；它只有 mock 协议测试，2026-12-23 真实首个请求未取得可查询任务编号，未完成真实验收，不能作为稳定能力承诺。正式多幕制作仍是旧的同步适配，未接入候选确认流。
- **积分与副作用**：试听及每幕制作可能消耗剪映积分；未核实实际扣除金额。一次正式多幕制作会为每幕各建一草稿并调用一次，耗时随幕数增长，没有自动合并成单次朗读。不会自动发布到抖音。制作时不要同时手动编辑剪映草稿。
- **前台门槛与失败保护**：防误触规则是只按官方回执继续原请求，不自动叠加付费确认或充值和不会拿旧文件冒充输出；真实回执缺少任务编号时任务会显示失败且不自动重提。候选应用内流程仍未通过真实端到端验收，**不能把它写成完整可用的免人工确认配音能力**；正式多幕制作未接入此流程。只有真实就绪的回执音频且本地解码非静音才成功，失败任务或界面残留的旧试听文件不作成功证据。
- **已验证范围**：2026-12-22 经真实小芽设置页点击试听，从剪映实际创建草稿、提交朗读并导出成功，页面返回 5.0 秒可播放 WAV（详见验证记录）。设置与诊断的“可用”仅表示连接配置及已授权写入，不等于登录态、音色库或积分已认证。**正式“制作”路径的逐幕调用已实现，但本次没有用真实剪映跑完整多幕制作、渲染或发布；指定音色也未实际验证。** 未人工听审；不要将其当作一键免确认的配音 API。

## 4. 外部发布桥

抖音官方 CLI 当前版本不含发布命令；`publishers.external` 是给有合规发布通道的团队预留的显式扩展点（默认关闭）。示例（TOML 单引号字符串避免 Windows 反斜杠转义）：

```toml
[publishers.external]
enabled = true
program = "node"
args = ['C:\tools\my-publish-bridge.cjs', '--request', '{payload_file}', '--project', '{project_id}']
timeout_secs = 600

# 多抖音账号：按账号绑定发布桥；account_id 必须与工作区中绑定的抖音账号 ID 一致。
# 只写 account_id/display_name 时沿用上面的默认 program/args；也可为每个账号单独覆盖。
[[publishers.external.accounts]]
account_id = "douyin-main"
display_name = "主账号"
# program = "node"
# args = ['C:\tools\publisher-main.cjs', '{payload_file}']
# timeout_secs = 900

[[publishers.external.accounts]]
account_id = "douyin-b"
display_name = "矩阵号 B"
program = "node"
args = ['C:\tools\publisher-b.cjs', '{payload_file}', '--account', 'b']
```

**按账号路由规则**：项目归属几个抖音账号，就为每个账号各生成一条发布预审。`account_id` 出现在 `publishers.external.accounts` 中的账号走外部发布桥；其他账号走 `[publishers.douyin]` 官方 CLI 适配器，应用会在真实提交前重新读取当前登录状态并核对账号 ID，不一致则拒绝。配置在 `accounts` 中列出的账号即使没有通过工作台手动添加，启动时也会自动登记为“发布桥已配置”的抖音账号（只保存归属/路由信息，不保存 token）。  
**重要边界**：绑定多个账号并不等于同时持有多个登录凭证；外部桥默认配置只有一个实例时，不要假设它能切号。没有发布通道的账号仍可作为项目归属，但真实提交会失败或要求授权，不会伪造成功。  
**账号归属**：在桌面「抖音账号 → 手动添加账号」里登记（MCP 不提供添加账号工具）。账号 ID 只接受小写字母、数字、`-`、`_`，3–48 位。被项目归属、发布记录或外部桥配置引用的账号不能删除。

支持的占位符：`{payload_file}`、`{video}`、`{cover}`（无封面时为空串）、`{title}`、`{description}`、`{tag}`（首标签）、`{tags}`（逗号分隔）、`{visibility}`、`{workspace}`、`{publication_id}`、`{project_id}`。请求 JSON 文件包含：

```json
{
  "publication_id": "pub-…",
  "project_id": "…",
  "platform": "command",
  "title": "…",
  "description": "…",
  "tags": ["…"],
  "visibility": "public",
  "video_path": "C:\\…\\renders\\video.mp4",
  "cover_path": "C:\\…\\cover.png",
  "video_media_id": null,
  "cover_media_id": null
}
```

桥接程序向 stdout 输出一个 JSON 对象（前后带少量日志也可以）。应用识别的字段：

| 字段 | 说明 |
| --- | --- |
| `status` | `submitted` / `published`（统一视为已提交，不等于公开可见）、`failed`、`needs_auth`、`unknown`、`dry_run` |
| `remote_id` 或 `id` | 平台作品 ID / 回执编号（没有就留空，不要编造） |
| `url` | 可核验的链接 |
| `video_media_id` / `cover_media_id` | 若桥接器做了分段上传，返回已获得的媒体 ID；下次重试/继续时以输入中的旧 ID 为准，不要重复上传 |
| `error` 或 `message` | 失败/需登录/未知原因 |
| `raw` | 原始业务回执（可省略） |

退出码非零时：明确 `status=needs_auth` → 需登录；`unknown` 或错误码含 `UNKNOWN`/`TIMEOUT` → 结果未知；明确 `submitted`/`published` 但退出码非零 → 结果未知（防重复）；其余 → 已确认失败。**超时始终记为结果未知**，不自动重发。退出码 0 且没有 `status` 视为已提交（纯文本 stdout 也接受）；显式 `failed` 始终失败。

> 请仅在你拥有合法发布权限、并遵守平台条款的前提下使用外部桥。本仓库不提供任何绕过授权、验证码或风控的发布器。

如果你封装的是旧版官方 CLI，可使用其历史命令契约（v1.0.5）：先 `video upload --file … --yes` 得 `video_id`，再 `video publish --data @file --yes`。该版本已不再由官方安装器分发，其服务端接口是否可用未知，因此不作为默认引擎。

## 5. 抖音官方 CLI 配置

- 默认在 PATH、`FRAMEFLOW_DOUYIN_CLI`、以及 Windows `%LOCALAPPDATA%\douyin-open-cli\bin\douyin-open-cli.exe` 中查找。
- `[publishers.douyin].program` 可指向自己安装的 CLI；`prefix_args` 为附加在前面的参数（主要用于测试替身）。
- `account_name` 仅用作本应用里的显示名；它**不会**被用来校验平台昵称（当前 `auth status` 不返回昵称）。应用用 `open_id` 的哈希比较发布时的登录账户是否变化。
- 登录：桌面「抖音账号 → 扫码登录抖音」是唯一入口；二维码由本机官方 CLI 生成，经检查并重新编码为像素后内嵌显示，不保存 Token。授权确认后自动登记官方账号的昵称、抖音号和平台标识，并读取一次自己的近期作品（只读）。
- 旧的两段式 `account login --begin/--complete` 命令已随 CLI 移除；桌面登录弹窗自动完成开始、轮询、确认与登记。手动添加账号只登记归属，不能代替登录。
- 官方接口未返回的可选字段（如粉丝数、播放量）不会编造。作品权限不足时会保留已确认的登录账号并提示需要重试，不会因此宣称账号登录失败。
- 登录态过期、缺失或没有 `video.create` 权限时，应用会如实返回 `NeedsAuth`/失败，不伪造成功。
- 官方 CLI 的登录态一次只对应一个当前账号。桌面登录完成新账号切换时，旧官方账号会标记为“非当前登录”，其本地归属、项目和历史发布记录均保留，不会删除。切换前页面会明确确认；普通开始登录不会强制替换已有有效授权。
- 桌面登录结果会列出可能属于同一人的已有手工账号。只有用户确认是同一个抖音号后才可关联到原记录，保留原 `account_id`、项目归属与发布桥配置；已关联其他平台账号、或已用于新项目/发布的临时记录不会被覆盖合并。
- 桌面「抖音账号」刷新状态只读取官方状态与已有自有缓存来刷新当前账号显示名，不额外发作品请求、不切换授权；「手动添加账号」可以登记多个归属账号，但不会切换官方 CLI 登录态。要在多个真实抖音账号上提交，请为每个账号配置合规的 `[[publishers.external.accounts]]` 通道。

### 兴趣卡官方 CLI（`publishers.interest_card`）

- 兴趣卡是独立互动内容体裁，使用独立官方 CLI `@open-dy/interest-card-cli`（命令 `interest-card-cli`，Node.js 22+），与上面的 `douyin-open-cli` 分开配置。桌面「兴趣卡」页在缺少 CLI 时显示「一键安装兴趣卡 CLI」按钮：小芽调用本机 npm，从官方源 `https://registry.npmjs.org/` 把 `@open-dy/interest-card-cli@beta` 安装到当前工作区（默认 `tools/interest-card-cli`，无需管理员权限），再用官方 `version --json` 复核，记录写到 `data/interest-card-cli.json`。需要本机已安装 Node.js 22+ 和 npm；Node 缺失或过旧时按钮不显示并给出提示。也可以手动 `npm install -g @open-dy/interest-card-cli@beta`，状态卡会自动识别。
- 发现顺序：显式 `[publishers.interest_card].program` 或 `FRAMEFLOW_INTEREST_CARD_CLI` 优先；未显式指定时先看一键安装的托管目录，再看 PATH 中的 `interest-card-cli`（Windows 下按 PATHEXT 优先 `.exe` / `.cmd`，不会选中 npm 的无扩展名 POSIX 包装脚本）→ `%APPDATA%\npm\interest-card-cli.cmd`。
- `discover = false` 关闭 PATH / 环境变量 / npm 前缀自动发现，只用 `program` 或托管安装（默认 `true`）；`install_prefix` 可改一键安装目录（相对路径相对工作区，默认 `tools/interest-card-cli`）；`npm_program` / `npm_prefix_args` 与 `node_program` / `node_prefix_args` 用于指定自定义 npm / Node（主要给测试替身或非标准 Node 安装）。
- `program` 可直接指向可执行文件/命令；也可 `program = "node"` + `prefix_args = ["<cli.js 绝对路径>"]`（测试替身或非全局安装）。`timeout_secs` 延迟常规命令（默认 300），`create_timeout_secs` 控制 `create --blank` 与 `create status --wait`（默认 330）。
- 应用不读取或复制官方 CLI 的登录凭据；「连接抖音创作者中心」只是调用官方 `login --platform creator --json` 并把原始返回展示给操作者，授权确认必须在浏览器由本人完成。未授权时 `whoami` 返回未登录，`list` 等命令返回官方 `CARD_AUTH_EXPIRED`，界面会显示连接入口。
- 配置修改后需重启桌面 / MCP。兴趣卡工程的本地目录（`interest-cards/<项目 ID>`）与登记（`data/interest-cards.json`）在打开的工作区内，无需迁移视频项目。
- 统一项目五步流程与兴趣卡操作见 [兴趣卡与统一项目](INTEREST_CARDS.md)。

## 6. 剪映 MCP 配置

默认固定版本，避免 `@latest` 漂移：

```toml
[jianying]
enabled = false
program = "cmd.exe"
args = ["/d", "/c", "npx", "-y", "--registry=https://registry.npmjs.org/", "@capcut/jianying-mcp@0.8.118"]
startup_timeout_secs = 45
call_timeout_secs = 180
allow_write_tools = false
```

如果你的 npx 安装位置特殊或使用本地已解包目录，把 `program` / `args` 改成对应的 `node` 入口即可。桌面「运行环境」可验证连接；MCP 的 `frameflow_jianying_list_tools` / `frameflow_jianying_read_tool` 只做只读发现与调用。写/制作/导出工具默认拒绝；`allow_write_tools=true` 后仍需从专用入口显式授权，原 `jianying call --write` 命令行桥已移除。剪映配音在设置页试听（已保存且已开写入许可）或制作时另需显式专用写入流程，不会因普通文案预览自动授权。

### 剪映连接与写入开关

- 剪映不再是默认剪辑入口：`[jianying] enabled` 与 `allow_write_tools` 默认均为 `false`。小芽设置页「设置 → 更多设置 → 渠道与数据源」有独立的“启用剪映 MCP（可选剪辑入口）”和“允许剪映配音写入”开关；关闭时内置脚本、配音与渲染完全不受影响。开启写入后允许小芽为已保存的剪映配音来源创建草稿、提交朗读、读取工具标注为写入的会话查询和导出音频；不会授权抖音远程发布。关闭后设置页试听按钮会提示原因，后续制作也应在写入前拒绝。只允许连接、未授权写入时仍可用 MCP 的 `frameflow_jianying_list_tools` 等只读发现，但不会用剪映生成音频。
- 写入许可仅是必要条件；还需剪映安装 ≥12.0.0、已登录、已按剪映要求接受任何积分条款、桌面可用且当前无其他需保护的草稿。没有账号密码录入、充值或绕过客户端登录/确认的步骤。真实试听可能等待约 10–60 秒；网络、积分、助手服务的限制可能使真实请求失败。
- 桌面「运行环境」的检查与设置页的配音就绪提示使用同一组本地条件（已启用且已允许写入）。剪映配音会显示“提醒/警告”而不是“已认证密钥”：真实调用成功只记在该次任务的音频与回执里，不会据此改写全局状态。旧版验证记录中的历史说法只描述当时。

## 7. 策略项

- `max_title_chars`（默认 20）：沿用旧流程的抖音标题约束；如你的发布渠道允许更长标题，可调高。
- `min_tags` / `max_tags`（默认 3–5，每个 ≤24 字、不含空白）。
- `min_video_secs` / `max_video_secs`（默认 8–180 秒）：QA 时长策略。
- `require_qa`（默认 true）：发布前必须有通过的 QA。
- `allow_remote_publish`（默认 false）：**只约束 MCP** 是否允许真实远程发布。真实写入仍需 `confirmed=true`，并且项目已取得当前内容版本的 AI 预审与人工审核通过。桌面窗口的逐账号确认弹窗（取代旧 CLI 的 `--confirm`）不受此开关限制。**只应在你信任调用方且已明确授权自动发布时开启**，修改后需要重启 MCP 进程。
- 除 `require_qa` 外，AI 预审与人工审核是**无法通过配置绕过的流程闸门**：没有“跳过审核直接发布”的开关。人工审核记录只能在桌面窗口生成，MCP 不暴露人工通过/退回工具。

## 8. 字体、FFmpeg 与路径

- `ffmpeg_path` / `ffprobe_path` 可以写绝对路径；`None` 时从 `PATH` 查找。
- `font_bold` / `font_regular` 指向本地字体文件；`None` 时按平台自动探测常见中文字体。字体文件不随仓库分发，见 [第三方与许可说明](THIRD_PARTY.md)。
- 修改 `config.toml` 后重启桌面应用 / MCP 进程即可生效；运行中的进程不会热重载配置。

## 9. 抖音数据：先读自己的官方数据，TikHub 仅用于可选外部对标

### 9.0 自己的数据：官方 CLI，无需 TikHub

自己的近期作品与收藏来自本机 `douyin-open-cli` 的只读接口，保存在工作区 SQLite 的 `douyin_own_cache` 表，与 TikHub 缓存完全分开。

桌面「抖音数据 → 我的数据」对应 `show`（只读本机快照）、`refresh`（刷新近期作品，默认最多 20 条，实际以官方返回为准）与 `favorites`（只读读取收藏快照）；MCP 的 `frameflow_douyin_own_data` 读同一份缓存。

- 桌面「抖音数据」默认打开「我的数据」；不需要配置 TikHub Key，也不会把自有作品 ID 送给 TikHub。
- 官方返回的标题、描述、封面、时间与互动数按原值规范化并去重；播放量、粉丝净增等未返回字段保持空值（页面显示“未返回”）。
- 一次失败不会清掉上次成功快照；清空 TikHub 缓存不影响自有数据；桌面「我的数据」的清空操作只清自有缓存。
- 作品读取只针对当前官方登录账号。自动读取仅发生在用户手动刷新、授权登记和委托当日复盘（`track_own`，默认开启）；不会自动发布，也不会读取其他账号。

### 9.1 可选的外部对标：自己的 TikHub Token

仅在需要对标外部账号或公开作品时，FrameFlow 才调用你**自己的 TikHub** 账号下的 Douyin App V3 只读接口。TikHub 不是读取自己数据的前置条件，外部对标结果也不会写入自己的账号表现。接口来自 TikHub 文档（示例页：[获取单个作品数据](https://docs.tikhub.io/186826219e0)）；使用前请阅读并遵守 TikHub 的服务条款与计费规则。

### 9.2 只需要配置自己的 TikHub Token

1. 在 TikHub 注册并登录，在用户中心创建 API Token（参考 [TikHub API 文档](https://docs.tikhub.io/186826219e0) 的 Bearer Token 说明）。
2. 把 Token 放进**环境变量**，默认变量名为 `TIKHUB_API_KEY`；然后重启桌面应用与 MCP 进程：

   ```powershell
   $env:TIKHUB_API_KEY = "你的 TikHub Token"   # 只放在当前会话环境；不要写进项目或提交到仓库
   ```

   也可以在你的 shell 配置或系统环境变量中设置；本应用不会把 Token 写入 `config.toml`、项目、SQLite、日志或 API/页面响应。
3. 可选 `[tikhub]` 配置（全部有默认值，通常无需改动）：

   ```toml
   [tikhub]
   enabled = false                     # 总开关：默认关闭；仅配置 Token 不会发起任何付费请求
   base_url = "https://api.tikhub.io"  # 兼容代理可改 origin；接口路径固定
   api_key_env = "TIKHUB_API_KEY"      # 指向保存 Token 的环境变量名
   timeout_secs = 45
   cache_ttl_secs = 0                  # 0 = 本地缓存永不过期，直到显式刷新/清空
   ```

   - `api_key_env` 只存变量名；不是 Token。页面只显示“已配置/未配置”，不显示 Token。
   - 修改配置/环境变量后需重启运行中的进程才生效。
   - `enabled = false` 时，即使环境变量里已有 Token、即使缓存里有旧结果，也拒绝查询且不联网；可在「设置 → 更多设置 → 渠道与数据源」开启。
   - 已开启但未配置 Token 时，外部查询同样在访问网络和缓存前被拒绝。

### 9.3 支持的四个 Douyin App V3 接口

只实现了以下固定 GET 路径（不接受调用方提供的任意 URL）：

| 操作 `operation` | 接口（基址 `base_url` + 路径） | 规范化参数 |
| --- | --- | --- |
| `video` | `/api/v1/douyin/app/v3/fetch_one_video` | `aweme_id`（纯数字作品 ID） |
| `user_profile` | `/api/v1/douyin/app/v3/handler_user_profile` | `sec_user_id`（不是昵称/抖音号） |
| `user_videos` | `/api/v1/douyin/app/v3/fetch_user_post_videos` | `sec_user_id`、`max_cursor`（默认 0）、`count`（默认 20，≤20）、`sort_type`（0 最新 / 1 最热）、`channel`（`normal` / `lite`） |
| `video_comments` | `/api/v1/douyin/app/v3/fetch_video_comments` | `aweme_id`、`cursor`（默认 0）、`count`（默认 20，≤20，建议保持默认） |
| `hot_search`（研究/委托可选） | `/api/v1/douyin/app/v3/fetch_hot_search_list` | 热榜线索；仅在 `research.source="tikhub"` 或用户显式调用时使用 |

鉴权请求头为 `Authorization: Bearer <你的 Token>`。上游返回的原始 JSON 完整保存在本地缓存并返回给调用方；应用不伪造不存在的字段。上游 HTTP/业务 `code != 200` 会作为错误返回，且**错误响应不写入缓存**（不会用坏结果占住缓存）。

### 9.4 本地缓存：同一信息不重复获取

- 存放位置：工作区 SQLite `data/frameflow.db` 的 `tikhub_cache` 表（自动建表，不影响旧库）。
- 缓存键：`sha256(stable_json({"operation": ..., "params": <规范化后的参数>}))`。默认值会被显式补齐，因此省略 `count` 与显式传 `count=20` 命中同一条缓存；`aweme_id` 会 trim；不同操作或不同参数（例如翻页 cursor、排序、渠道）各自独立。
- 每条保存：`cache_key`、`operation`、`endpoint`、`params_json`、`response_json`（完整原始响应）、`fetched_at`、`expires_at`。
- 行为：
   - **查询前先校验开关与 Key**：TikHub 必须是用户显式开启的数据源，并且有用户自己的 TikHub Key；任一条件不满足都在联网/读取旧缓存前拒绝；缓存列表仍可在本地查看或清除。
  - **命中未过期缓存**：已验证 Key 后直接返回本地内容，不发起 TikHub 请求（`cached=true, fetched_now=false`）。
  - **缓存缺失**：用已配置 Key 调用 TikHub 一次，成功后写入 SQLite；返回值 `cached=false, fetched_now=true`（本次可能计费）。
   - **默认永不自动过期**（`cache_ttl_secs=0`）：相同信息不会因为时间过去而被自动重新计费；需要最新数据时显式设置 `refresh=true`（MCP）/ 桌面勾选“忽略本地缓存”。
  - **TTL**：设置 `cache_ttl_secs > 0` 后，缓存到期后下一次相同查询自动重新请求一次；也可随时显式刷新。
  - **显式刷新**：绕过当前缓存重新调用 TikHub（`refresh=true`），成功后覆盖同一条缓存；失败时旧缓存保留。
  - **同进程并发单飞**：同一操作+参数同时被多处请求时，只允许一个请求真正访问 TikHub；其他并发调用等它完成后读取刚写入的缓存，不会产生双倍扣费。
   - **不同进程并发**：多个独立进程（例如桌面与 MCP 同时首次查询同一条冷门信息）没有跨进程锁；请避免并发冷启动。
   - **清空缓存**：桌面「清空本地缓存」会删除所有缓存条目；之后相同查询会重新请求并可能计费。清空只影响缓存，不影响项目/账号/审核/发布记录。
- 每次真正调用 TikHub 会写入审计事件 `tikhub.fetched`（操作、endpoint、参数、上游 `request_id`；不含 Token）；清空缓存写入 `tikhub.cache_cleared`。

### 9.5 查看配置与缓存状态

`frameflow_tikhub_lookup` 是 MCP 的专用查询入口；桌面「抖音数据 → 热门与对标」显示 `enabled` 与 `configured` 两个独立布尔值、变量名、基址、TTL 与缓存条数，不显示 Token。只有两者都为真时才展示查询按钮。`TIKHUB_API_KEY` 等环境变量不是 `FRAMEFLOW_*` 命名空间，但同样只在本机进程环境中使用。

### 9.6 选题/热点数据源：TikHub 只是可选的一项

`[research]` 决定 `frameflow_research_trends`（MCP）、`POST /api/research/trends`（桌面桥）与 `StudioService::research_trends` 使用哪个来源：

| `source` | 费用/联网 | 说明 |
| --- | --- | --- |
| `builtin`（默认） | 免费、离线 | 10 条常青 AI 实践选题 + 写法提示，不是实时热榜，不含外部事实数字 |
| `rss` | 免费、需联网，无需 Key | 读取操作者**自选**的 RSS/Atom 地址；`rss_url` 中的 `{query}` 会替换为 URL 编码后的搜索词，不含占位符则读固定源。请只选择你有权使用的官方/授权源（例如实验室、期刊或 arXiv）。Bing News RSS 的响应含个人非商业限制，**不是默认值** |
| `tikhub` | 需显式开启 `[tikhub].enabled=true` 和 Key，可能计费 | 读取抖音热榜 `word_list`，走已有缓存/单飞规则；返回标题、热度与来源提示 |

```toml
[research]
source = "builtin"
rss_url = ""          # 选择 rss 时必填，例如 https://export.arxiv.org/rss/cs.AI
timeout_secs = 20     # 5–120
max_items = 8         # 1–30
```

所有来源都返回 `source / source_label / fetched_at / note / items`。RSS 标题与热榜只是**未核实线索**，不能直接当作事实写入口播；写稿前请回到原始来源核对。

> 说明：TikHub 是第三方付费/计费数据服务，不是抖音官方开放接口；本应用只按 TikHub 的文档发送只读 GET 并缓存原始响应，不保证 TikHub 的数据完整性、实时性或接口长期稳定。本机验证使用本地 mock HTTP 服务（检查 Bearer 头、查询参数、缓存命中、单飞、刷新与错误），未使用真实 TikHub Token 做付费调用。自己的数据走官方 CLI，不经过 TikHub。


## 10. 素材适用范围与知识库（无需额外配置）

- 素材范围与知识卡片、索引、检索结果都保存在工作区数据库（`data/frameflow.db` 的 `asset_scopes` / `knowledge_entries` 表）与 `assets/blobs/`；没有外部服务、Embedding 模型、向量数据库或新密钥。
- `[ai]` 的提供方决定脚本生成是否使用 RAG 上下文：`openai` / `cli` 调用模型时会自动注入当前项目适用的检索结果；`builtin` 不调用模型。知识检索本身不受 `[ai]` 影响，始终可离线使用。
- 旧工作区自动建表；没有 `asset_scopes` 行的旧素材默认 `global`（全部项目可用）。若不想让旧素材全局可见，可在素材库逐个调整范围。

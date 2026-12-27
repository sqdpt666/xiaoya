# 能力接入中心（生图 / 视频模型与 MCP 工具）

入口：打开小芽 → 左侧导航 **能力接入**（`#/capabilities`）。配置保存在当前工作区的 `config.toml` 的 `[capabilities]` 段，不随项目或交付包外发。

## 当前版本能做什么

| 能力 | 已可用 | 尚未实现 / 边界 |
|---|---|---|
| 生图模型 | **供应商策略**：OpenAI Images 兼容、MiniMax（`/image_generation`）、字节 · 火山方舟 Seedream（`/images/generations`）、千问 · 阿里云百炼万相（DashScope 异步 `/text2image/image-synthesis`）。每个协议提供示例预设，可改地址/模型用于兼容网关；检测密钥环境变量；OpenAI 用 `/models` 鉴权检查，其余做本地配置检查（不联网）；**手动生成一张**并登记素材（AI生成标签/许可）与即时预览 | 生成素材**不会自动插入项目或成片**，需在素材库/项目中手动选用；参数按各供应商公开文生图接口映射；具体模型可用性、字段/费用与输出质量由你的账号和服务商决定，非 OpenAI 协议尚未用真实账号密钥验证 |
| 视频模型 | **供应商策略**：OpenAI Videos 兼容、MiniMax 海螺（`/video_generation` 查询/取文件）、字节 · 火山方舟 Seedance（`/contents/generations/tasks`）、千问 · 阿里云百炼万相（DashScope 异步 `/video-generation/video-synthesis`）。时长/尺寸配置；**手动提交一个异步视频任务**，只提交一次并轮询该任务，下载、校验、登记素材并可播放预览；失败/超时保留任务 id、不自动重试或重复提交 | 各协议字段/可用模型随供应商更新；真实账号额度、内容审核与计费未在本地验证；不会自动剪入成片；超时后可在服务商侧凭任务 id 查询 |
| 工具 / SKILL | 登记本机 stdio MCP 服务；添加/编辑/启停/移除；发现工具与提示模板；**小芽 MCP 服务也向外部 AI 暴露 `frameflow_generate_image` / `frameflow_generate_video` 两个生成工具** | 外部 MCP 的「发现工具」仍只发现，不调用任何工具；调用生成工具需要消费方 AI 主动发起（可能计费）；不会自动把 MCP 工具用于写稿、分镜或发布；暂不支持 HTTP/SSE MCP |

顶部「先接入，再手动试跑；不会自动花费或执行工具」会一直说明：保存配置/测试连接不生成内容；**只有点击「生成一张/一段并登记素材」才会调用一次生成接口**，可能产生服务商费用。

## 生图 / 视频模型怎么接

1. 在卡片上点一个示例（如 **OpenAI Images 示例** 或 **OpenAI Videos 示例**），或点“OpenAI 兼容 · 自填”。
2. 填 **服务地址（Base URL）**（通常以 `/v1` 结尾）、**模型 ID**、**API 密钥环境变量**名、尺寸/时长与超时。视频尺寸默认 `720x1280`（竖屏）。
3. 在系统里设置真正的密钥（**不要把密钥填到页面里**），然后重启小芽让新环境生效。例如在 PowerShell：

   ```powershell
   setx OPENAI_API_KEY "在这里填你的密钥"
   ```

   也可以使用服务商专用的变量名（例如 `IMAGE_API_KEY`），页面字段填同一个变量名即可。
4. 勾选启用，点 **保存并测试连接**。结果块会显示：缺少密钥、鉴权失败（401/403）、超时、无法连接、返回格式不符，或连接成功及前 12 个模型名。测试只请求 `/models`，不会生成内容。
5. **手动试跑**：在卡片下半部分「手动试跑」填写画面/视频提示词（最多 2000 字符），点 **生成一张并登记素材** 或 **生成一段视频并登记素材**。
   - 生图：一次点击发送一次 `POST {base}/images/generations`，请求体 `{model, prompt, n:1, size}`。小芽读取 `data[0].b64_json` 或下载 `data[0].url`（下载图片时不携带服务商密钥），确认是有效 PNG/JPEG/WebP 后登记素材。
   - 视频：一次点击发送一次 `POST {base}/videos`，请求体 `{model, prompt, seconds:"4", size:"720x1280"}`；随后只轮询这一个任务 `GET {base}/videos/{id}`，状态 `completed`/`succeeded` 后下载 `GET {base}/videos/{id}/content`。小芽不自动重试或重复提交；超时/失败会显示任务 id。
   - 成功后显示即时预览：图片用素材媒体地址显示，视频为可播放的 `<video>`；下方显示素材名称、尺寸/时长/大小、许可说明（AI 生成）与“到素材库查看”。生成文件先写工作区 `generated/`，校验后通过现有素材入库流程复制到 `assets/blobs/`（按 SHA-256 去重）并登记。
   - 生成素材自动带标签：`AI生成`、`能力接入`、`模型：<model>`；许可为「AI 生成（模型 …；请核对服务商条款与平台 AI 标识要求）」；来源为模型 Base URL。成片署名逻辑会把这类素材显示为「画面：AI 生成」。
   - 生成资产目前**不会自动改脚本或插入项目**，要到素材库/项目中由你手动选用。生成内容是否准确、合规、适合发布必须人工检查。
6. 连接成功只代表地址、鉴权和模型列表可用，不代表具体生成费用、配额或输出质量已验证；每次生成的费用与条款由你的服务商决定。

### 支持协议（供应商策略）

在每张模型卡的「供应商格式 / 策略」中选择，或点供应商示例快速填充。Base URL 请填包含版本路径的地址；示例参数基于各官方公开文档（2026-12-27 查阅），模型 ID 与可用参数以你的账号/服务商为准，可直接修改或填兼容网关。

| 格式 | 生图协议 | 视频协议 | 示例 Base URL（可改） |
|---|---|---|---|
| OpenAI 兼容 | `openai_images`：`POST /images/generations`，支持 `b64_json`/`url`；测试用 `GET /models` | `openai_videos`：`POST /videos` → 轮询 `GET /videos/{id}` → `GET /videos/{id}/content` | `https://api.openai.com/v1` |
| MiniMax | `minimax_image`：`POST /image_generation`，发送 `aspect_ratio`（由尺寸换算），解析 `data.image_urls[]` 或 `data.image_base64[]` | `minimax_video`：`POST /video_generation` → `GET /query/video_generation?task_id=…` → `GET /files/retrieve?file_id=…` → 下载 `file.download_url` | `https://api.minimaxi.com/v1`（国际站可用 `https://api.minimax.io/v1`） |
| 字节 · 火山方舟 | `volc_image`：`POST /images/generations`，请求 `model/prompt/size/response_format:"url"`，解析 `data[0].url` 或 `b64_json` | `volc_video`：`POST /contents/generations/tasks`（`content:[{type:"text",text}]`、`duration`、`ratio` 由尺寸换算、`resolution` 取短边档位）→ `GET /contents/generations/tasks/{id}` → `content.video_url` | `https://ark.cn-beijing.volces.com/api/v3` |
| 千问 · 阿里云百炼 | `qwen_image`：`POST /services/aigc/text2image/image-synthesis`，带 `X-DashScope-Async: enable`，请求 `input.prompt` 与 `parameters.size`（宽*高）→ `GET /tasks/{task_id}` → `output.results[0].url`（wan2.6 格式为 `output.choices[0].message.content[0].image`） | `qwen_video`：`POST /services/aigc/video-generation/video-synthesis`（带异步头）→ `GET /tasks/{task_id}` → `output.video_url` | `https://dashscope.aliyuncs.com/api/v1`（新百炼地域域名也可自填） |

补充说明：

- 每个供应商都会先校验提示词/启用状态/地址/模型/密钥环境变量，不满足就不联网。**原生协议测试只做本地配置与密钥环境变量检查（页面显示「配置完整（未联网验证）」）**，因为没有免费的 `/models` 列表接口；点击「生成」才会真实调用服务商并可能计费。
- 尺寸在视频中按短边换算清晰度档位：例如 `720x1280` 在方舟为 `720p`；MiniMax 短边 <1080 用 `768P`、≥1080 用 `1080P`。MiniMax 生图按比例表换算为 `aspect_ratio`。
- 所有生成文件都先校验魔数与尺寸，登记为带 `AI生成`、`能力接入`、`模型：<model>` 标签的素材；图片/视频下载链接默认不带服务商 Bearer 密钥。
- 其他协议（ComfyUI、可灵、即梦、Gemini、fal 等）尚未实现适配器；如供应商字段与文档有差异，需要按实际官方文档调整。

### AI 策略模式（在 AI 操作中提供生图/生视频工具）

入口：能力接入页模型卡下方的 **AI 策略生成**。相当于把生图/生视频变成 AI 可调用的工具：用户只需在设置里配置并启用模型，AI 在策略操作中自行决定是否生成、生成什么提示词、先图还是先视频。

1. 先在「能力接入」启用至少一个生图/生视频模型并配置对应环境变量密钥；再在「设置」的 AI 写作里选 **OpenAI 兼容 API**，填一个支持 `tools` / function calling 的模型与地址（与接入大模型相同的方式）。
2. 在 AI 策略面板写清创作目标（最多 4000 字符，如主题、数量、风格、用途），选择最多允许调用工具次数（1–6 次，默认 3；后端硬上限 8），勾选「我了解 AI 可能真实调用模型并产生费用」，点 **让 AI 规划并生成素材**。
3. 后端会把当前已启用且密钥环境变量存在的工具定义为原生函数：`generate_image(prompt, reason?)` 与 `generate_video(prompt, reason?)`；只把工具描述、模型名与默认尺寸/时长交给 AI，不发送密钥。模型通过 OpenAI 兼容 Chat Completions 的 `tool_calls` 调用工具；小芽执行后把素材 id、名称、类型、尺寸/时长、字节、许可作为 tool 结果回传给模型，模型可继续规划或给最终总结。
4. 页面显示 AI 规划说明、每次工具调用（成功/失败）、实际提示词、生成的素材预览、AI 生成的最终总结；最多有硬性调用预算，超出预算的调用会被拒绝且**不执行**，不消耗费用；每次调用都有记录，失败/超时不会自动重试。
5. 生成素材自动登记到素材库并标 `AI生成`，**不会自动插入项目或成片**；需人工核验与选用。若 AI 写作仍是内置提纲/本地 CLI，或没有任何可用工具，会明确拒绝且不发起 AI/工具网络请求。

外部 AI（通过小芽 MCP 服务）同样会看到两个工具：`frameflow_generate_image({prompt})` 与 `frameflow_generate_video({prompt})`，调用时使用用户在能力接入中保存的模型配置，返回与页面生成相同的素材结果；若模型未启用/缺密钥/配置不完整会返回 `ok:false`，不会联网。外部 AI 是否调用由它自身决定，同样可能产生费用；工具发现仍只列出、不执行。

## 工具与 SKILL 怎么接（MCP · stdio）

1. 点 **添加工具 / SKILL**。可以快速选：**文件系统**、**顺序思考**、**知识记忆** 或 **自定义**。
2. 按编辑器填写或修改：
   - 显示名称、说明（可选）；
   - 启动命令（如 `npx`、`node`、`python`，或可执行文件完整路径）；
   - 启动参数（**每行一个参数**；含空格的路径直接写一整行，不要再包引号）；
   - 发现超时（5–120 秒）、是否在列表中启用。
3. 保存。新工具出现在列表中；首次运行 npx 示例通常需要联网下载依赖，所以请留足发现超时（示例 45–60 秒）。
4. 点 **发现工具**。小芽只启动该服务一次并执行 MCP 标准握手与列出工具/提示模板，**不会调用任何工具**，完成后终止子进程。结果会显示工具名、说明、提示模板与耗时；错误时会给出可读原因（启动失败、提前退出、协议错误、超时等）。
5. “停用”只改变本列表的启用开关；“移除”只删除这条配置，不会卸载软件或删除工具数据。

示例：官方开源文件系统 MCP（`@modelcontextprotocol/server-filesystem`）用于验收的参数为：

```text
--yes
@modelcontextprotocol/server-filesystem
E:\某个你允许它访问的目录
```

本机如果 npm 版本/镜像策略拒绝远程 tarball（如 `EALLOWREMOTE`），请在参数中按自己的 npm 环境加 registry，例如在 `--yes` 后加一行：

```text
--registry=https://registry.npmjs.org
```

这是参数级的 registry 选择，不修改你的全局 npm 配置。不要把 API 密钥写进启动参数；工具子进程会继承当前系统环境变量，需要密钥的服务请先在系统环境变量中设置。

## 安全与隐私

- UI 和配置文件只保存**环境变量名**，不保存密钥值；把密钥粘贴到变量名字段会被校验拒绝。
- `config.toml` 是本地工作区文件；共享或外发工作区前请检查其中的 MCP 命令、目录与说明，以及生成的 AI 素材，不要附带你的环境变量或工具数据。
- 添加 MCP 工具等价于允许小芽在你点击“发现工具”时启动这条本机命令；只添加你信任的开源工具或自己的脚本。当前不会自动启动、自动调用工具或自动安装软件。
- 保存配置本身不联网；OpenAI 协议只有点击“保存并测试连接”才请求一次 `/models`，MiniMax/字节/千问在该步只做本地检查；只有点击“生成”、外部 AI 调用生成 MCP 工具，或确认后运行 AI 策略，才会真实调用生成接口。AI 策略有硬性工具调用预算；视频失败/超时不会自动重试，避免重复计费。
- 生成的图片/视频会在工作区和素材库里以「AI生成」标记保存；公开发布前请按平台规则核对 AI 合成标识、素材授权与内容准确性。

## 下一步接入具体供应商或 SKILL 时需要你提供的信息

如果你要我在现有入口上继续接具体供应商或工具，请按类目发我：

- **生图/视频模型**：供应商与模型名、官方 API 文档/协议（或兼容网关地址与协议类型）、鉴权方式与所需环境变量名、生成请求与响应格式（是否异步任务/轮询/下载）、支持的尺寸/时长/并发/计费注意事项、输出格式。
- **工具 / SKILL**：开源仓库或 npm/pip 包名、启动命令与参数、需要的环境变量、它提供的能力清单与是否允许工具执行、你希望它参与创作流程的哪一步（调研、写稿、分镜、生图/生视频、剪辑、审核中的哪些），以及调用与费用边界。

当前版本已能用 **OpenAI 兼容、MiniMax、字节方舟、千问百炼** 四类协议做单次手动试跑，并在 AI 策略模式中把生图/生视频作为原生工具交给工具调用型 AI；生成结果保存为 AI 素材。它不会自动把生成结果插入项目/成片，也不会自动调用外部 MCP 工具。所有验收使用的是本地 mock 提供方与确定性夹具，尚未用真实服务商密钥/付费模型验证字段兼容性与质量。

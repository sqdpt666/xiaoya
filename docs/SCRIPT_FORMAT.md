# 脚本 JSON 格式

桌面项目里的脚本编辑/导入与生成式 AI 输出都使用下面的格式。

```json
{
  "title": "视频自动出片，不靠某个智能体",
  "description": "第一句给结论。\n① 要点一\n② 要点二\n③ 要点三\n最后一句给观众的收获。",
  "tags": ["AI工具", "视频创作", "效率提升"],
  "cover": {
    "eyebrow": "从脚本到发布",
    "title": "把视频生产线\n装进一个应用",
    "subtitle": "一个人也能开视频工厂"
  },
  "scenes": [
    {
      "id": "S01",
      "headline": "别再换个智能体重来",
      "subheadline": "把稳定流程，做成自己的应用",
      "narration": "每次换一个智能体，整套视频流程就要重搭一遍？",
      "visual_asset": null,
      "accent": null,
      "visual_kind": "hook",
      "visual_points": ["换人重来？", "卡点在流程"],
      "b_roll_query": "ai workflow diagram"
    }
  ],
  "sources": [
    {
      "title": "可核查的来源标题",
      "url": "https://example.com/source",
      "note": "核对了什么（可选）"
    }
  ],
  "ai_generated": true,
  "language": "zh-CN"
}
```

## 字段约束

| 字段 | 说明 |
| --- | --- |
| `title` | 必填；1–`policy.max_title_chars` 字（默认 20）。标题过长在导入/生成时就会被拒绝 |
| `description` | 必填；非空，≤2000 字。用 `\n` 换行；不要重复堆话题标签 |
| `tags` | `policy.min_tags`–`policy.max_tags` 个（默认 3–5），每个 1–24 字，不含空白、不带 `#`；导入时会去掉开头的 `#` 并去重 |
| `cover.eyebrow` | 封面引导小字，非空 |
| `cover.title` | 封面主标题，非空，≤40 字；可用 `\n` 控制两行；渲染器会自动换行，但尽量保持在两行内 |
| `cover.subtitle` | 封面副标题/印章，非空 |
| `scenes` | 1–24 个（45–75 秒建议 6–9 个；≤40 秒建议 4–6 个）；`id` 会在标准化时重排为 `S01…`，不需要自己保证唯一 |
| `scenes[].headline` | 必填；屏幕大字，1–24 字，**不要手动换行**；渲染器会按画布宽度排版 |
| `scenes[].subheadline` | 可选；≤48 字，渲染器自动换行/截断保护 |
| `scenes[].narration` | 必填；口播稿，1–220 字。实际时长由 TTS 音频决定，不由模型估算决定 |
| `scenes[].visual_asset` | 可选；必须是素材库里存在的**图片**素材 ID（在桌面「资料库」导入图片素材） |
| `scenes[].accent` | 可选；`#RRGGBB`，覆盖本幕强调色 |
| `scenes[].visual_kind` | 可选；内置动效版式：`hook`（开场钩子）、`steps`（步骤拆解）、`compare`（对比反差）、`number`（关键数字）、`checklist`（核对清单）、`quote`（观点金句）、`diagram`（关系图谱）、`spotlight`（关键词聚焦）、`demo`（界面/图表实录，必须给该幕 `visual_asset` 真实图片素材 ID；无素材时会降级为关键词聚焦，不伪造界面）。旧脚本省略时由渲染器按位置自动轮换；AI 提示词会要求相邻幕不重复，首幕用 `hook`。 |
| `scenes[].visual_points` | 可选；1–3 个镜头焦点短词/数字/步骤/对照项（每项建议 1–12 字，标准化后每项最多 24 字）。焦点面板会随口播节拍逐个点亮，它们不是第二套字幕，不能编造数字或照抄标题。为 `compare` 提供恰好 2 项，为 `diagram`/`steps`/`checklist` 提供 2–3 项；只有 1 项时会自动降级为 `spotlight`。 |
| `scenes[].b_roll_query` | 可选；给人工搜图/视频素材的关键词方向（≤80 字），当前不会自动联网下载素材。 |
| `sources[]` | 可选；`title`、`url`，`note` 可选。AI 生成脚本若没有来源，QA 会给一条提醒；**不会**因为“有来源字段”就证明来源真实，请人工核对 |
| `ai_generated` | 布尔值；用于交付包的 AI 标识说明与 QA 信息，不代替平台声明 |
| `language` | 可选，默认 `zh-CN` |

## 发布文案的默认规则

- 标题、简介、标签在 `prepare_publication` 时会被冻结进 `PublishSnapshot`；修改脚本后需要重新预审。
- 话题上限可配置；默认沿用旧流程的 3–5 个，不要加与内容无关的热词。
- 抖音官方 CLI 的 `video publish` 历史契约只有一个 `text` 字段，因此适配器会把标题、简介、`#话题` 拼成 ≤1000 字的投稿文案（标题与话题优先保留，不足时裁剪简介）。
- 封面文字必须与成片内容一致；渲染器不调用生图模型，不会生成错字/幻觉文字，但也不会做事实核查。

## 最小示例

```json
{
  "title": "三分钟看懂自动出片",
  "description": "先跑通一条，再扩大产量。",
  "tags": ["视频创作", "AI工具", "效率"],
  "cover": {"eyebrow": "从想法到成片", "title": "先跑通\n再优化", "subtitle": "把流程变成作品"},
  "scenes": [
    {"headline": "先跑通一条", "narration": "先别追求完美，先让一条视频走完整条生产线。", "visual_kind": "hook", "visual_points": ["先跑通", "再优化"]},
    {"headline": "再逐步优化", "narration": "把每一步的结果留下来，下一次只改真正有问题的地方。", "visual_kind": "steps", "visual_points": ["先跑通", "记录结果", "只改问题"]},
    {"headline": "最后才是规模", "narration": "流程稳定之后，再考虑一次做十条。", "visual_kind": "quote", "visual_points": ["稳定", "再放大"]}
  ],
  "sources": [],
  "ai_generated": false,
  "language": "zh-CN"
}
```

发布策略默认要求成片 8–180 秒；上面这个短示例的 3 个分镜在默认配音下可能不足 8 秒，需要增加分镜或调整 `[policy].min_video_secs`。

## 章节与导演标注（可选）

以下字段都可以省略。不使用它们时，脚本、配音缓存与成片和以前完全一致。

- `chapters`（脚本顶层）：章节列表，每项 `{ "id": "c1", "title": "章节名" }`，最多 8 个。成片顶部会显示章节进度。
- 每个分镜可带 `directing` 对象：
  - `speaker`：`presenter`（主讲，默认）或 `buddy`（提问角色）。`buddy` 的分镜由提问角色讲述，可单独配置音色（`tts.partner_voice`）。
  - `chapter`：本幕所属的章节 `id`，必须在 `chapters` 中定义。
  - `stage`：2–8 个由程序绘制的讲解元素，按口播进度逐个出现。每项包含 `kind`、`text`、`x`、`y`、`w`、`show_at`，以及可选的 `hide_at`。
    - `kind`：`card` `chip` `app` `label` `arrow` `check` `gauge` `stack` `blob` `monitor`
    - `text` 中的 `*词语*` 会用强调色显示；这些文字原样出现在画面上，必须与旁白一致。
    - `x`、`y` 是元素在舞台区域中的位置（0–1），`w` 是宽度占比；`show_at`、`hide_at` 是它在整幕中的出现与消失时机（0–1）。
  - `shot`：为这一幕生成视频时的镜头约定：`shot_size`、`camera`、`lens`、`lighting`、`action_beats`、`end_state`、`seed`。
    - `shot_size`：`wide` `medium_wide` `medium` `medium_close` `close_up` `extreme_close` `insert` `over_shoulder`
    - `camera`：`static` `pan` `tilt` `push_in` `pull_out` `tracking` `orbit` `crane` `rise` `drop` `handheld`
    - 带镜头约定的分镜在生成视频时不会被快剪拆开。

```json
{
  "chapters": [{"id": "c1", "title": "为什么省事"}],
  "scenes": [
    {
      "headline": "只做一次", "narration": "十个软件各接一次要适配一百次，用同一种接口只做一次。",
      "visual_kind": "diagram", "visual_points": ["一百次", "只做一次"],
      "directing": {
        "speaker": "presenter", "chapter": "c1",
        "stage": [
          {"kind": "label", "text": "Agent", "x": 0, "y": 0, "w": 0.5, "show_at": 0},
          {"kind": "chip", "text": "*只做一次*", "x": 0.26, "y": 0.34, "w": 0.5, "show_at": 0.5}
        ]
      }
    },
    {
      "headline": "那为什么要统一？", "narration": "那为什么非得是统一接口呢？",
      "visual_kind": "hook", "visual_points": ["为什么统一"],
      "directing": {"speaker": "buddy", "chapter": "c1", "stage": []}
    }
  ]
}
```

生成视频时，还可以在请求里指定 `first_frame_asset_id` 与 `last_frame_asset_id`（素材库中的图片），让片段从指定画面开始、在指定画面结束。

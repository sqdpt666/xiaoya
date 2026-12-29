use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Genre {
    Auto,
    Knowledge,
    Tutorial,
    Story,
    News,
    Product,
    Life,
}

pub(super) fn split_style(style: &str) -> (&str, Genre) {
    let Some((style, name)) = style.trim().rsplit_once("创作类型：") else {
        return (style.trim(), Genre::Auto);
    };
    let genre = match name.trim() {
        "知识解释" => Genre::Knowledge,
        "实操教程" => Genre::Tutorial,
        "叙事故事" => Genre::Story,
        "资讯核验" => Genre::News,
        "产品演示" => Genre::Product,
        "生活分享" => Genre::Life,
        _ => Genre::Auto,
    };
    (style.trim(), genre)
}

impl Genre {
    pub(super) fn for_request(request: &ScriptRequest) -> Self {
        match request.brief.as_ref().map(|b| b.direction.as_str()) {
            Some(HOT_NEWS) => return Self::News,
            Some(AI_TUTORIAL) => return Self::Tutorial,
            Some(PRODUCT_PROMO) => return Self::Product,
            _ => {}
        }
        let (_, selected) = split_style(&request.style);
        if selected != Self::Auto {
            return selected;
        }
        let topic = request.topic.trim().lines().next().unwrap_or("");
        let has = |keys: &[&str]| keys.iter().any(|k| topic.contains(k));
        if has(&["故事", "短剧", "寓言", "小说", "童话"]) {
            Self::Story
        } else if has(&[
            "新闻", "通报", "公告", "热点", "传闻", "辟谣", "快讯", "资讯",
        ]) {
            Self::News
        } else if has(&["测评", "评测", "开箱", "产品演示", "功能演示", "试用"]) {
            Self::Product
        } else if has(&["日常", "日记", "随拍", "旅行记", "我的一天", "生活分享"])
            || topic.to_ascii_lowercase().contains("vlog")
        {
            Self::Life
        } else if has(&["为什么", "原理", "科普", "是什么", "知识", "区别"]) {
            Self::Knowledge
        } else if has(&["如何", "教程", "做法", "步骤", "怎么做", "手把手"]) {
            Self::Tutorial
        } else {
            Self::Auto
        }
    }

    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Auto => "自动判断",
            Self::Knowledge => "知识解释",
            Self::Tutorial => "实操教程",
            Self::Story => "叙事故事",
            Self::News => "资讯核验",
            Self::Product => "产品演示",
            Self::Life => "生活分享",
        }
    }

    pub(super) fn direction(self) -> &'static str {
        match self {
            Self::Auto => "按题意和材料选择自然表达，可以是观点、赏析、探访或其他体裁。找出最能支撑主题的具体细节和变化，不硬套教学步骤。",
            Self::Knowledge => "从能观察的现象提出问题，用同一例子解释因果链；区分类比和真实机制，给出一个不适用的条件或反例。",
            Self::Tutorial => "先让人看懂成品，再演示准备、关键动作、常见失败及补救，给一个能自己检查的完成标准。不限定工具。",
            Self::Story => "让人物带着愿望进入场景，阻碍迫使人物选择，用选择的后果回扣开头的物件或动作。用对白和动作替代说教。原创虚构在简介标明；纪实不补写心理、对白或结局。",
            Self::News => "从一条可查证的说法入手，交代发布主体、时间、原始出处与适用范围，分开已核实事实、转述和未确认项。证据不足就讲这条说法怎么查，不发布无来源快讯。",
            Self::Product => "围绕一个使用场景演示操作前、具体操作和可见结果，说明适用条件与限制。只讲材料支持的功能，缺实测就讲选购时如何验证，不编参数、价格、评价或竞品优劣。",
            Self::Life => "以一个地点或时间为线索，用声音、光线、物件或手上动作串起细微变化，落在具体感受。没有个人素材就用观察视角或假设场景，不虚构亲历、地点打卡和花费。",
        }
    }

    fn outline(self) -> [(&'static str, &'static str); 4] {
        match self {
            Self::Knowledge => [
                ("现象", "在什么条件下能看到这个现象？"),
                ("解释", "中间发生了什么变化？"),
                ("验证", "哪条观察能验证解释？"),
                ("反例", "换个条件，结论还成立吗？"),
            ],
            Self::Tutorial => [
                ("成品", "想做成什么样，手边需要什么？"),
                ("动作", "最关键的一步，手上是怎么做的？"),
                ("纠错", "哪里容易出错，怎样补救？"),
                ("验收", "看到什么状态就算完成？"),
            ],
            Self::Story => [
                ("出场", "谁在什么地方，想得到什么？"),
                ("阻碍", "什么意外打断了原来的计划？"),
                ("选择", "人物做了哪个改变局面的动作？"),
                ("回声", "开头出现的东西，到结尾有什么不同？"),
            ],
            Self::News => [
                ("出处", "谁最先发布，原始链接在哪里？"),
                ("时间", "发布、发生和生效是同一天吗？"),
                ("范围", "转述漏掉了哪些限定条件？"),
                ("待核实", "哪些说法还没有独立证据？"),
            ],
            Self::Product => [
                ("需求", "谁在什么场合会用它？"),
                ("演示", "从哪个状态开始，具体操作哪一步？"),
                ("效果", "前后有什么可以拍到的差别？"),
                ("限制", "哪些条件下不能达到这个效果？"),
            ],
            Self::Life => [
                ("地点", "一天里的哪个时刻，身在何处？"),
                ("细节", "当时最先注意到的声音或光线是什么？"),
                ("动作", "手边正在做的事发生了什么变化？"),
                ("感受", "哪一个瞬间最想留下来？"),
            ],
            Self::Auto => [
                ("切入点", "这件事最值得看的细节是什么？"),
                ("案例", "哪个具体场景能把它讲清楚？"),
                ("变化", "前后有什么差别，依据在哪里？"),
                ("落点", "希望观众记住哪个画面或判断？"),
            ],
        }
    }
}

// Only an explicit attribution introduces a verbatim claim. A neighboring
// label such as “待确认” and instructions such as “核对原话” aren't quotes.
pub(super) fn quote_supported(point: &str, narration: &str) -> bool {
    let markers = [
        "原话",
        "原句",
        "原文",
        "客户说",
        "客服说",
        "会里说",
        "通知里写",
        "原文写",
        "原文是",
        "原文为",
    ];
    let pairs = [
        ('“', '”'),
        ('「', '」'),
        ('‘', '’'),
        ('『', '』'),
        ('"', '"'),
    ];
    let Some(payload) = markers.iter().find_map(|m| {
        let rest = point.trim().strip_prefix(m)?.trim_start();
        rest.strip_prefix(['：', ':']).or_else(|| {
            pairs
                .iter()
                .any(|(open, _)| rest.starts_with(*open))
                .then_some(rest)
        })
    }) else {
        return true;
    };
    let clean = |c: char| c.is_whitespace() || "。！？!?，,；;".contains(c);
    let payload = payload
        .trim_matches(clean)
        .trim_matches(|c| pairs.iter().any(|&(a, b)| c == a || c == b))
        .trim_matches(clean);
    if payload.is_empty() {
        return true;
    }
    pairs.iter().any(|&(open, close)| {
        let mut text = narration;
        while let Some((_, after)) = text.split_once(open) {
            let Some((quoted, rest)) = after.split_once(close) else {
                break;
            };
            if quoted.contains(payload) {
                return true;
            }
            text = rest;
        }
        false
    })
}

fn scene(headline: &str, narration: String, kind: &str, points: Vec<String>) -> Scene {
    Scene {
        id: String::new(),
        headline: headline.into(),
        subheadline: None,
        narration,
        visual_asset: None,
        accent: None,
        visual_kind: Some(kind.into()),
        visual_points: points,
        b_roll_query: None,
        image_prompt: None,
        source_refs: Vec::new(),
        directing: None,
    }
}

// Respect the author's line breaks. Split long passages at speech pauses,
// falling back to a hard cut only at the actual scene limit.
fn passages(mut text: &str, target: usize) -> Vec<&str> {
    let mut parts = Vec::new();
    while !text.is_empty() {
        let mut pause = None;
        let mut end = text.len();
        for (n, (i, c)) in text.char_indices().enumerate() {
            if n == 220 {
                end = i;
                break;
            }
            if "。！？；，、,;!?".contains(c) {
                pause = Some(i + c.len_utf8());
            }
            if n + 1 >= target && i + c.len_utf8() < text.len() {
                if let Some(cut) = pause.filter(|&cut| text[..cut].chars().count() >= target / 2) {
                    end = cut;
                    break;
                }
            }
        }
        parts.push(text[..end].trim());
        text = text[end..].trim_start();
    }
    parts
}

// Choose the relationship between clauses, not a fixed template per genre.
// A single detail, caveat or conditional is not a numbered instruction.
fn clause_layout(text: &str, genre: Genre) -> &'static str {
    let has = |words: &[&str]| words.iter().any(|word| text.contains(word));
    if has(&["写着：", "说道：", "他说：", "她说：", "“", "「"]) {
        "quote"
    } else if !has(&["是不是", "不是吗"]) && has(&["相比之下", "相反，", "一边是", "并非", "不是"]) {
        "compare"
    } else if has(&["导致", "所以", "因此", "从而", "使得", "因为"])
        || (text.split_once("如果").is_some_and(|(_, rest)| rest.contains('就'))
            && !has(&["不能确认", "可能"]))
    {
        "diagram"
    } else if has(&["如果", "可能", "不能确认", "未必", "不一定", "请再", "务必"]) {
        "spotlight"
    } else if has(&["有没有", "是否", "检查", "再查", "核对", "确认", "核实"]) {
        "checklist"
    } else if has(&["然后", "接着", "先将", "先把", "按住", "第一步", "第二步", "最后一步"])
        || (genre == Genre::Tutorial && text.starts_with('先'))
    {
        "steps"
    } else if matches!(genre, Genre::Story | Genre::Life) && has(&["响起", "醒了", "终于", "原来", "却", "过了", "后来"]) {
        "quote"
    } else {
        "spotlight"
    }
}

fn material_scene(text: &str, genre: Genre, first: bool, subject: &str) -> Scene {
    let clauses: Vec<_> = text
        .split(['，', '。', '；', '！', '？', '：', ',', '、', ';', '!', '?'])
        .map(str::trim)
        .filter(|s| s.chars().any(char::is_alphanumeric))
        .collect();
    let mut points: Vec<String> = Vec::new();
    for clause in &clauses {
        let mut phrase = *clause;
        for intro in [
            "第一步",
            "第二步",
            "第三步",
            "接下来",
            "然后",
            "最后",
            "接着",
            "首先",
            "与此同时",
        ] {
            if let Some(rest) = phrase.strip_prefix(intro).filter(|s| !s.trim().is_empty()) {
                phrase = rest.trim();
                break;
            }
        }
        // Keep short clauses intact. For a long clause, prefer an object or
        // a setting already named in it over an arbitrary 12-character cut.
        if phrase.chars().count() > 12 {
            for (start, stop) in [
                ("把", "放"),
                ("把", "拿"),
                ("把", "切"),
                ("在", "里"),
                ("在", "上"),
                ("从", "到"),
                ("《", "》"),
                ("“", "”"),
            ] {
                if let Some((_, tail)) = phrase.split_once(start) {
                    if let Some((object, _)) = tail.split_once(stop) {
                        if (2..=12).contains(&object.chars().count()) {
                            phrase = object;
                            break;
                        }
                    }
                }
            }
        }
        if matches!(phrase, "写着" | "比如" | "例如" | "首先" | "然后" | "最后" | "接下来" | "他说" | "她说" | "举个例子" | "也就是说") { continue; }
        let max_chars = if !first && matches!(genre, Genre::Story | Genre::Life) { 14 } else { 12 };
        if phrase.chars().count() <= max_chars && !points.iter().any(|p| p == phrase) {
            points.push(phrase.to_string());
        }
    }
    let layout = if first { "hook" } else { clause_layout(text, genre) };
    // Use the work's title, not a genre/disclosure line, as the opening.
    // Keep the spoken disclosure and every subtitle intact. Select only
    // complete clauses, not isolated setting fragments or extracted nouns.
    if first && matches!(genre, Genre::Story | Genre::Life) && clauses.len() >= 3
        && !text.contains(['“', '”', '「', '」', '"'])
    {
        let mut events: Vec<_> = clauses.iter().copied()
            .filter(|s| (5..=12).contains(&s.chars().count()) && !s.contains("虚构")
                && !s.contains("纯属") && !s.contains("原创") && *s != subject)
            .rev().take(2).map(str::to_owned).collect();
        events.reverse();
        if events.len() == 2 && events[0] != events[1] {
            return scene(subject, text.into(), "hook", events);
        }
    }
    // A time jump is not a quotation. Establish the setting before revealing
    // the outcome, rather than showing the ending ahead of the narration.
    if layout == "quote" && points.len() >= 3 && matches!(genre, Genre::Story | Genre::Life)
        && ["过了", "后来", "终于"].iter().any(|prefix| text.starts_with(prefix))
        && !text.contains(['“', '”', '「', '」', '"', '：'])
    {
        let heading = points.remove(0);
        let outcome = points.pop().unwrap();
        return scene(&heading, text.into(), "spotlight", vec![heading.clone(), points.remove(0), outcome]);
    }
    if layout == "quote" && points.len() >= 2 {
        let main = points.pop().unwrap();
        return scene(&main, text.into(), "quote", vec![points.remove(0)]);
    }
    let heading = if points.len() >= 3 && layout != "diagram" {
        points.remove(0)
    } else {
        subject.to_owned()
    };
    let kind = if !first && points.len() < 2 {
        "spotlight"
    } else {
        layout
    };
    points.truncate(if kind == "quote" || first { 2 } else { 3 });
    if points.is_empty() {
        let phrase = clauses
            .iter()
            .filter(|s| s.chars().count() <= 24)
            .min_by_key(|s| s.chars().count());
        points.push(phrase.copied().unwrap_or(subject).to_string());
    }
    scene(&heading, text.into(), kind, points)
}

pub(super) fn builtin_script(request: &ScriptRequest, policy: &PolicyConfig) -> Script {
    let mut lines = request
        .topic
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let subject = lines.next().unwrap_or("一条新视频");
    let short: String = subject.chars().take(12).collect();
    let notes: Vec<_> = lines.collect();
    let genre = Genre::for_request(request);
    let mut tags = Vec::new();
    let topic_tag: String = subject
        .chars()
        .filter(|c| c.is_alphanumeric())
        .take(12)
        .collect();
    let route = genre.outline();
    for tag in [topic_tag.as_str(), genre.name()]
        .into_iter()
        .chain(route.iter().map(|p| p.0))
        .chain(["创作笔记", "观察记录", "短视频", "随手记"])
    {
        if !tag.is_empty() && tag != "自动判断" && !tags.iter().any(|t| t == tag) {
            tags.push(tag.to_string());
        }
    }
    tags.truncate(policy.min_tags.max(3).min(policy.max_tags));
    let mut scenes = Vec::new();
    let (eyebrow, subtitle, description) = if notes.is_empty() {
        scenes.push(scene(
            &short,
            format!("《{short}》还缺正文，以下是备稿问题。"),
            "hook",
            vec!["待补正文".into()],
        ));
        for (label, question) in route {
            scenes.push(scene(
                label,
                question.into(),
                "spotlight",
                vec![label.into()],
            ));
        }
        (
            "离线提纲 · 待补正文",
            "仅供结构预览".into(),
            format!("《{short}》离线备稿提纲，尚未回答原题。请补充正文与依据。"),
        )
    } else {
        let target = (request.duration_secs as usize * 4 / 5).clamp(32, 64);
        // Dense source material may need longer scenes. Never drop the tail
        // to meet the renderer limit; let validation reject true overflow.
        let limit = if request
            .brief
            .as_ref()
            .is_some_and(|b| b.promo_line.is_some())
        {
            23
        } else {
            24
        };
        for size in [target, 100, 160, 220] {
            scenes.clear();
            for part in notes.iter().flat_map(|line| passages(line, size)) {
                scenes.push(material_scene(part, genre, scenes.is_empty(), &short));
            }
            if scenes.len() <= limit {
                break;
            }
        }
        let eyebrow = if genre == Genre::Auto {
            "创作笔记"
        } else {
            genre.name()
        };
        let subtitle = scenes
            .iter()
            .flat_map(|s| &s.visual_points)
            .find(|p| *p != &short && p.chars().count() <= 12)
            .cloned()
            .unwrap_or_else(|| format!("{} 个片段", scenes.len()));
        (
            eyebrow,
            subtitle,
            notes.join("\n").chars().take(2000).collect(),
        )
    };
    for (i, s) in scenes.iter_mut().enumerate() {
        s.id = format!("S{:02}", i + 1);
    }
    Script {
    chapters: Vec::new(),
        title: subject
            .chars()
            .take(policy.max_title_chars.max(1))
            .collect(),
        description,
        tags,
        cover: CoverCopy {
            eyebrow: eyebrow.into(),
            title: subject.chars().take(16).collect(),
            subtitle,
        },
        scenes,
        sources: vec![],
        ai_generated: true,
        language: "zh-CN".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn request(topic: &str, mode: &str) -> ScriptRequest {
        ScriptRequest {
            topic: topic.into(),
            style: format!("轻声、克制\n创作类型：{mode}"),
            duration_secs: 45,
            brief: None,
            revision: None,
            asset_inventory: None,
        }
    }

    #[test]
    fn explicit_route_wins_and_material_is_not_a_style_instruction() {
        let req = request("新产品开箱\n客厅里只剩一只纸箱。", "叙事故事");
        assert_eq!(Genre::for_request(&req), Genre::Story);
        let prompt = user_prompt(&req, &PolicyConfig::default(), None);
        assert!(prompt.contains("口播风格：轻声、克制\n"));
        assert!(prompt.contains("180 个中文字"));
        assert!(prompt.contains("仅供取材"));
        assert_eq!(prompt.matches("只剩一只纸箱").count(), 1);
    }

    #[test]
    fn title_only_routes_are_distinct_unfinished_outlines() {
        let mut outlines = std::collections::HashSet::new();
        for (topic, genre) in [
            ("为什么海水是咸的", Genre::Knowledge),
            ("如何冲咖啡", Genre::Tutorial),
            ("一只猫的故事", Genre::Story),
            ("停水公告", Genre::News),
            ("耳机开箱", Genre::Product),
            ("厨房日常", Genre::Life),
        ] {
            let req = request(topic, "自动判断");
            assert_eq!(Genre::for_request(&req), genre);
            let s = builtin_script(&req, &PolicyConfig::default());
            assert!(is_outline(&s));
            assert!(outlines.insert(s.scenes[1].narration.clone()));
            assert!(s.sources.is_empty());
            assert!(!s.narration().contains("AI"));
        }
    }

    #[test]
    fn extracts_real_actions_and_splits_on_pauses_without_rewriting() {
        let line = "先拿出滤纸，然后沿接缝折好，最后放到滤杯里。";
        let req = request(&format!("手冲咖啡\n温热滤杯。\n{line}"), "实操教程");
        let s = builtin_script(&req, &PolicyConfig::default());
        assert_eq!(s.scenes[1].visual_kind.as_deref(), Some("steps"));
        assert_eq!(s.scenes[1].visual_points, ["沿接缝折好", "放到滤杯里"]);
        assert_eq!(s.scenes[1].narration, line);
        let paragraph = line.repeat(14);
        let parts = passages(&paragraph, 40);
        assert_eq!(parts.concat(), paragraph);
        assert!(parts
            .iter()
            .all(|p| p.ends_with(['，', '。']) && p.chars().count() <= 40));
    }

    #[test]
    fn opening_preserves_disclosure_and_orders_story_events() {
        let line = "本故事纯属虚构。天亮时，船长发现一封信，信封上没有名字。";
        let opening = material_scene(line, Genre::Story, true, "海上的信");
        assert_eq!(opening.headline, "海上的信");
        assert_eq!(opening.narration, line);
        assert_eq!(opening.visual_points, ["船长发现一封信", "信封上没有名字"]);
        let ending = material_scene("过了两天，码头边上，又来了一艘船。", Genre::Story, false, "海上的信");
        assert_eq!(ending.visual_points, ["过了两天", "码头边上", "又来了一艘船"]);
    }

    #[test]
    fn layout_tracks_clause_meaning_without_rewriting_or_inventing_pairs() {
        for (genre, line, expected) in [
            (Genre::Tutorial, "先把滤纸折好，然后放进滤杯。", "steps"),
            (Genre::Tutorial, "检查边缘，看看有没有缝隙。", "checklist"),
            (Genre::Knowledge, "温度降低，因此气压下降。", "diagram"),
            (Genre::Knowledge, "如果外界很干燥，可能看不到变化。", "spotlight"),
            (Genre::News, "核对日期，确认地点。", "checklist"),
            (Genre::Product, "这是使用说明，不是测评。", "compare"),
            (Genre::Life, "风掀开窗帘，阳光照进来。", "spotlight"),
            (Genre::Story, "她打开纸条，原来是一封信。", "quote"),
            (Genre::Product, "不是测评。", "spotlight"),
        ] {
            let shot = material_scene(line, genre, false, "主题");
            assert_eq!(shot.visual_kind.as_deref(), Some(expected), "{line}");
            assert_eq!(shot.narration, line);
            assert!(shot.visual_points.iter().all(|p| line.contains(p)));
            assert_eq!(material_scene(line, genre, true, "主题").visual_kind.as_deref(), Some("hook"));
        }
    }

    #[test]
    fn validate_only_attributed_points_and_not_neighboring_labels() {
        let mut script = frameflow_core::sample::sample_script();
        let scene = &mut script.scenes[0];
        scene.narration = "他说：「等下周再定。」另一个人只回了\"好\"。".into();
        scene.visual_points = vec![
            "原句：等下周再定".into(),
            "决定未作出".into(),
            "核对原话".into(),
        ];
        validate_draft(&script).unwrap();
        assert!(!quote_supported(
            "原句：好，已经定了",
            &script.scenes[0].narration
        ));
        assert!(!quote_supported(
            "原文：中间的转述",
            "\"开头\"中间的转述\"结尾\""
        ));
        assert!(quote_supported("原话与转述", "这段没有引语。"));
    }
}

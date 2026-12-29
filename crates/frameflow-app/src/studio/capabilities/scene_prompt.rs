//! Deterministic prompt building and provider parameter adaptation for
//! per-scene image/video generation. No LLM call and no ad-hoc wording: every
//! scene goes through the same house style, safe-area and prohibition rules,
//! so separately generated shots still look like one film.

use frameflow_core::config::{ImageProtocol, VideoProtocol};
use frameflow_core::models::{Project, Scene, VideoGenre, VisualStyle};

pub(super) const MAX_PROMPT_CHARS: usize = 2000;
pub(super) const MAX_DESCRIPTION_CHARS: usize = 600;

fn take_chars(text: &str, max: usize) -> String {
    let trimmed = text.trim();
    if trimmed.chars().count() <= max {
        trimmed.to_string()
    } else {
        trimmed.chars().take(max).collect::<String>() + "…"
    }
}

/// Estimated shot length used to pick a video duration before voice
/// synthesis exists. It is deliberately rough: the renderer copes with a
/// shorter clip by slowing or looping it (AI-generated clips only).
pub(super) fn estimate_scene_secs(project: &Project, scene: &Scene) -> f64 {
    if let Some(timeline) = &project.timeline {
        if let Some(timed) = timeline.scenes.iter().find(|item| item.id == scene.id || item.narration == scene.narration) {
            if timed.duration_sec > 0.0 {
                return timed.duration_sec;
            }
        }
    }
    let chars = scene.narration.chars().filter(|c| !c.is_whitespace()).count() as f64;
    (chars / 4.0 + 0.4).clamp(2.0, 30.0)
}

fn auto_style_for(project: &Project) -> VisualStyle {
    match project.creative.as_ref().map(|brief| brief.genre).unwrap_or(VideoGenre::Auto) {
        VideoGenre::Story | VideoGenre::Life => VisualStyle::Cinematic,
        VideoGenre::Tutorial | VideoGenre::Product | VideoGenre::News => VisualStyle::Photo,
        VideoGenre::Knowledge | VideoGenre::Auto => VisualStyle::Illustration,
    }
}

fn subject_block(project: &Project, scene: &Scene, description: Option<&str>) -> String {
    if let Some(description) = description.map(str::trim).filter(|text| !text.is_empty()) {
        return take_chars(description, MAX_DESCRIPTION_CHARS);
    }
    if let Some(prompt) = scene.image_prompt.as_deref().map(str::trim).filter(|text| !text.is_empty()) {
        return take_chars(prompt, MAX_DESCRIPTION_CHARS);
    }
    let mut parts: Vec<String> = Vec::new();
    if !scene.headline.trim().is_empty() {
        parts.push(format!("要表现的主题是「{}」", take_chars(&scene.headline, 40)));
    }
    if !project.topic.trim().is_empty() {
        let topic = project.topic.lines().next().unwrap_or("").trim();
        if !topic.is_empty() && !scene.headline.contains(topic) {
            parts.push(format!("所属选题：{}", take_chars(topic, 60)));
        }
    }
    if !scene.narration.trim().is_empty() {
        parts.push(format!("需要让人一眼看懂的画面内容：{}", take_chars(&scene.narration, 180)));
    }
    let mut elements: Vec<String> = scene
        .visual_points
        .iter()
        .map(|point| take_chars(point, 16))
        .filter(|point| !point.is_empty())
        .collect();
    if let Some(query) = scene.b_roll_query.as_deref().map(str::trim).filter(|q| !q.is_empty()) {
        elements.push(take_chars(query, 24));
    }
    if !elements.is_empty() {
        parts.push(format!("可出现在画面里的具体对象或动作：{}", elements.join("、")));
    }
    parts.join("；")
}

/// Build the final prompt sent to an image/video model for one scene.
/// The composition and prohibition blocks are always appended by the server;
/// a user-edited description only replaces the subject block.
pub(super) fn build_scene_visual_prompt(
    project: &Project,
    scene: &Scene,
    kind: &str,
    style: VisualStyle,
    description: Option<&str>,
    scene_secs: f64,
) -> String {
    let resolved_style = if style == VisualStyle::Auto { auto_style_for(project) } else { style };
    let anchor = resolved_style
        .prompt_anchor()
        .unwrap_or("清晰、克制、可读性优先的纪实画面");
    let width = project.style.width.max(1);
    let height = project.style.height.max(1);
    let portrait = height >= width;
    let composition = if portrait {
        format!(
            "画幅为竖屏 {width}×{height}。关键主体完整落在画面中部偏上的安全区（横向约 7%–80%、纵向约 12%–72%）；底部约 26% 和右侧约 18% 只放可以裁掉的背景或环境，便于后期叠加字幕与平台界面。单个主体、动作明确、焦点清楚。"
        )
    } else {
        format!(
            "画幅为横屏 {width}×{height}。关键主体距画面四边至少留 5% 安全边距；底部约 15% 只放可裁掉的背景，留给字幕。单个主体、动作明确、焦点清楚。"
        )
    };
    let motion = if kind == "video" {
        format!(
            "这是单独一个连续镜头：只表现一个动作或一次环境变化，镜头运动克制（固定机位或轻微推拉/平移），时长约 {:.0} 秒，动作在镜头时长内自然完成，不切镜。",
            scene_secs.max(2.0)
        )
    } else {
        "这是一张静态画面：相当于一条短视频里的一帧，不需要分镜格或拼贴。".to_string()
    };
    let subject = subject_block(project, scene, description);
    let subject = if subject.is_empty() { "与本条选题相关的具体场景，突出一个清晰主体".to_string() } else { subject };
    let fixed_tail = format!(
        "风格：{anchor}。构图与安全区：{composition}{motion}禁止：画面中不要出现任何文字、字幕、数字标注、水印、台标、logo 或界面按钮；不要模仿真实新闻/聊天/软件界面截图；不出现真实名人、真实未成年人或敏感身份信息；不出现夸大功效的商品特写。"
    );
    let head = format!("主体与内容：{subject}。");
    let budget = MAX_PROMPT_CHARS.saturating_sub(fixed_tail.chars().count() + 1);
    let head = take_chars(&head, budget.max(200));
    format!("{head}{fixed_tail}")
}

/// Pick the closest image size supported by the provider for the project's
/// canvas. The global `ImageModelConfig.size` stays the default for manual
/// capability-hub trials only.
pub(super) fn adapt_image_size(protocol: ImageProtocol, width: u32, height: u32) -> String {
    let wide = width > height;
    let square = width == height;
    match protocol {
        ImageProtocol::OpenAiImages => {
            if square { "1024x1024" } else if wide { "1536x1024" } else { "1024x1536" }
        }
        ImageProtocol::MiniMaxImage => {
            if square { "1024x1024" } else if wide { "1280x720" } else { "1024x1792" }
        }
        ImageProtocol::VolcImage => {
            if square { "1024x1024" } else if wide { "1280x720" } else { "720x1280" }
        }
        ImageProtocol::QwenImage => {
            if square { "1024x1024" } else if wide { "1920x1080" } else { "1080x1920" }
        }
    }
    .to_string()
}

/// Pick size and seconds for a video generation call. Duration buckets mirror
/// each protocol's documented tiers; `scene_secs` is the estimated or known
/// shot length. Returns `(size, seconds)`.
pub(super) fn adapt_video_params(protocol: VideoProtocol, width: u32, height: u32, scene_secs: f64, default_size: &str, default_seconds: u32) -> (String, u32) {
    // The global size is honoured only when it has the canvas orientation; a
    // portrait default must never be sent for a landscape film.
    let size = if size_matches_canvas(default_size, width, height) {
        default_size.trim().to_string()
    } else {
        canvas_video_size(protocol, width, height).to_string()
    };
    let wanted = scene_secs.ceil().max(1.0) as u32;
    let seconds = match protocol {
        VideoProtocol::OpenAiVideos => {
            let bucket = [4u32, 8, 12];
            *bucket.iter().find(|value| **value >= wanted).unwrap_or(&12)
        }
        VideoProtocol::MiniMaxVideo => {
            if wanted <= 6 { 6 } else { 10 }
        }
        VideoProtocol::VolcVideo => wanted.clamp(4, 12),
        VideoProtocol::QwenVideo => {
            if wanted <= 5 { 5 } else { 10 }
        }
    };
    let seconds = if default_seconds > 0 && default_size.trim().is_empty() { default_seconds } else { seconds };
    (size, seconds)
}

#[cfg(test)]
mod tests {
    use super::*;
    use frameflow_core::models::{
        Artifacts as ArtifactPaths, Fingerprints, ReviewState, Stage, StyleSettings, TeamState,
        SCHEMA_VERSION,
    };
    use frameflow_core::sample::sample_script;

    fn project(width: u32, height: u32, style: VisualStyle) -> Project {
        let now = "2026-12-27T00:00:00Z".to_string();
        Project {
            schema_version: SCHEMA_VERSION,
            id: "p".into(),
            name: "测试项目".into(),
            topic: "为什么天空是蓝色的".into(),
            creative: None,
            visual_matches: Vec::new(),
            created_at: now.clone(),
            updated_at: now,
            stage: Stage::Draft,
            script: Some(sample_script()),
            style: StyleSettings { width, height, visual_style: style, ..StyleSettings::default() },
            timeline: None,
            artifacts: ArtifactPaths::default(),
            qa: None,
            fingerprints: Fingerprints::default(),
            generation: None,
            target_account_ids: Vec::new(),
            direction: None,
            review: ReviewState::default(),
            team: TeamState::default(),
        }
    }

    #[test]
    fn scene_prompt_keeps_safe_area_and_prohibitions_even_with_user_description() {
        let project = project(1080, 1920, VisualStyle::Photo);
        let scene = sample_script().scenes.remove(0);
        let prompt = build_scene_visual_prompt(&project, &scene, "image", VisualStyle::Auto, Some("一个主播站在雨天的公交站"), 4.0);
        assert!(prompt.contains("一个主播站在雨天的公交站"));
        assert!(prompt.contains("7%–80%"));
        assert!(prompt.contains("不要出现任何文字、字幕"));
        assert!(prompt.len() <= MAX_PROMPT_CHARS * 4);
        assert!(prompt.chars().count() <= MAX_PROMPT_CHARS);
        assert!(!prompt.contains("镜头运动"));
    }

    #[test]
    fn scene_prompt_derives_subject_from_scene_and_handles_landscape_video() {
        let project = project(1920, 1080, VisualStyle::Cinematic);
        let scene = sample_script().scenes.remove(1);
        let prompt = build_scene_visual_prompt(&project, &scene, "video", VisualStyle::Cinematic, None, 6.2);
        assert!(prompt.contains("先写稿，再配音"));
        assert!(prompt.contains("横屏"));
        assert!(prompt.contains("15%"));
        assert!(prompt.contains("连续镜头"));
        assert!(prompt.contains("电影感"));
    }

    #[test]
    fn image_and_video_sizes_follow_canvas() {
        assert_eq!(adapt_image_size(ImageProtocol::OpenAiImages, 1080, 1920), "1024x1536");
        assert_eq!(adapt_image_size(ImageProtocol::OpenAiImages, 1920, 1080), "1536x1024");
        assert_eq!(adapt_image_size(ImageProtocol::VolcImage, 1080, 1080), "1024x1024");
        assert_eq!(adapt_video_params(VideoProtocol::OpenAiVideos, 1080, 1920, 5.2, "720x1280", 4).1, 8);
        assert_eq!(adapt_video_params(VideoProtocol::VolcVideo, 1080, 1920, 2.1, "720x1280", 4).1, 4);
        assert_eq!(adapt_video_params(VideoProtocol::MiniMaxVideo, 1080, 1920, 7.5, "720x1280", 4).1, 10);
    }
}

/// Base size each protocol is asked for when the project canvas is not a
/// portrait. A global `video.size` keeps being used only when it has the same
/// orientation as the canvas; a portrait default must never be sent for a
/// landscape film.
pub(super) fn canvas_video_size(protocol: VideoProtocol, width: u32, height: u32) -> &'static str {
    let wide = width > height;
    let square = width == height;
    match protocol {
        VideoProtocol::OpenAiVideos => {
            if square { "1024x1024" } else if wide { "1280x720" } else { "720x1280" }
        }
        VideoProtocol::MiniMaxVideo | VideoProtocol::VolcVideo | VideoProtocol::QwenVideo => {
            if wide { "1280x720" } else { "720x1280" }
        }
    }
}

/// Final prompt for a generated clip. A scene with a shot contract gets an
/// explicit cinematography block (size, camera, lens, light, ordered action
/// beats, end state) sized to the seconds the provider will actually render;
/// other scenes keep the legacy conservative prompt.
pub(super) fn build_scene_video_prompt(
    project: &Project,
    scene: &Scene,
    style: VisualStyle,
    description: Option<&str>,
    seconds: u32,
) -> String {
    match scene.directing.as_ref().and_then(|d| d.shot.as_ref()) {
        Some(shot) => build_shot_prompt(project, scene, style, description, shot, seconds),
        None => build_scene_visual_prompt(
            project,
            scene,
            "video",
            style,
            description,
            f64::from(seconds.max(2)),
        ),
    }
}

fn build_shot_prompt(
    project: &Project,
    scene: &Scene,
    style: VisualStyle,
    description: Option<&str>,
    shot: &frameflow_core::models::ShotSpec,
    seconds: u32,
) -> String {
    use frameflow_core::validation::{camera_phrase, shot_size_phrase};
    let resolved_style = if style == VisualStyle::Auto { auto_style_for(project) } else { style };
    let anchor = resolved_style
        .prompt_anchor()
        .unwrap_or("清晰、克制、可读性优先的纪实画面");
    let width = project.style.width.max(1);
    let height = project.style.height.max(1);
    let portrait = height >= width;
    let composition = if portrait {
        format!(
            "画幅为竖屏 {width}×{height}。关键主体完整落在画面中部偏上的安全区（横向约 7%–80%、纵向约 12%–72%）；底部约 26% 和右侧约 18% 只放可以裁掉的背景或环境，便于后期叠加字幕与平台界面。"
        )
    } else {
        format!(
            "画幅为横屏 {width}×{height}。关键主体距画面四边至少留 5% 安全边距；底部约 15% 只放可裁掉的背景，留给字幕。"
        )
    };
    let mut rules: Vec<String> = Vec::new();
    if let Some(size) = shot.shot_size.as_deref().and_then(shot_size_phrase) {
        rules.push(format!("景别为{size}"));
    }
    if let Some(camera) = shot.camera.as_deref().and_then(camera_phrase) {
        rules.push(format!("运镜为{camera}"));
    }
    if let Some(lens) = shot.lens.as_deref().map(str::trim).filter(|v| !v.is_empty()) {
        rules.push(format!("镜头与透视：{}", take_chars(lens, 60)));
    }
    if let Some(light) = shot.lighting.as_deref().map(str::trim).filter(|v| !v.is_empty()) {
        rules.push(format!("光线与色彩：{}", take_chars(light, 80)));
    }
    if !shot.action_beats.is_empty() {
        let beats = shot
            .action_beats
            .iter()
            .map(|beat| format!("「{}」", take_chars(beat.trim(), 60)))
            .collect::<Vec<_>>()
            .join("，然后");
        rules.push(format!(
            "动作按顺序发生：{beats}。全部动作在约 {seconds} 秒内完成，这是一个连续镜头，不切镜、不跳切、不出现转场"
        ));
    } else {
        rules.push(format!("这是单独一个连续镜头，只表现一个动作，时长约 {seconds} 秒，不切镜"));
    }
    if let Some(end) = shot.end_state.as_deref().map(str::trim).filter(|v| !v.is_empty()) {
        rules.push(format!("最后一帧的画面状态：{}", take_chars(end, 80)));
    }
    // The cinematography rules are the point of a shot plan, so they are never
    // what gets shortened. Only the free-text subject yields space.
    let rule_text = rules.join("；");
    let fixed_tail = format!(
        "风格：{anchor}。构图与安全区：{composition}禁止：画面中不要出现任何文字、字幕、数字标注、水印、台标、logo 或界面按钮；不要模仿真实新闻/聊天/软件界面截图；不出现真实名人、真实未成年人或敏感身份信息；不出现夸大功效的商品特写。"
    );
    let framing = fixed_tail.chars().count() + "主体与内容：。镜头要求：。".chars().count() + rule_text.chars().count() + 1;
    let subject_budget = MAX_PROMPT_CHARS.saturating_sub(framing).max(80);
    let subject = subject_block(project, scene, description);
    let subject = if subject.is_empty() { "与本条选题相关的具体场景，突出一个清晰主体".to_string() } else { subject };
    let subject = subject.trim_end_matches('。').to_string();
    let subject = take_chars(&subject, subject_budget);
    format!("主体与内容：{subject}。镜头要求：{rule_text}。{fixed_tail}")
}

/// True when `size` is a valid WxH pair with the same orientation as the canvas.
fn size_matches_canvas(size: &str, width: u32, height: u32) -> bool {
    let Some((w, h)) = size.trim().split_once('x') else {
        return false;
    };
    let (Ok(w), Ok(h)) = (w.parse::<u32>(), h.parse::<u32>()) else {
        return false;
    };
    if w == 0 || h == 0 {
        return false;
    }
    if width == height {
        w == h
    } else if width > height {
        w > h
    } else {
        w < h
    }
}

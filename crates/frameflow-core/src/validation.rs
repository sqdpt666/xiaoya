use crate::config::PolicyConfig;
use crate::error::{FrameError, Result};
use crate::models::Script;
use crate::util::validate_asset_id;
use std::collections::HashSet;

/// Canonicalize user/AI input before validation. Scene IDs are regenerated so
/// every downstream timeline has stable, unique IDs even if the model invents
/// duplicates.
pub fn normalize_script(script: &mut Script) {
    script.title = script.title.trim().to_string();
    script.description = script.description.trim().to_string();
    script.language = if script.language.trim().is_empty() {
        "zh-CN".into()
    } else {
        script.language.trim().to_string()
    };
    script.tags = normalize_tags(&script.tags);
    script.cover.eyebrow = script.cover.eyebrow.trim().to_string();
    script.cover.title = script.cover.title.trim().to_string();
    script.cover.subtitle = script.cover.subtitle.trim().to_string();
    for (index, scene) in script.scenes.iter_mut().enumerate() {
        scene.id = format!("S{:02}", index + 1);
        scene.headline = scene.headline.trim().to_string();
        scene.narration = scene.narration.trim().to_string();
        scene.subheadline = scene
            .subheadline
            .take()
            .map(|text| text.trim().to_string())
            .filter(|text| !text.is_empty());
        scene.visual_asset = scene
            .visual_asset
            .take()
            .map(|text| text.trim().to_string())
            .filter(|text| !text.is_empty());
        scene.accent = scene
            .accent
            .take()
            .map(|text| text.trim().to_string())
            .filter(|text| !text.is_empty());
        scene.visual_kind = scene
            .visual_kind
            .take()
            .and_then(|kind| canonical_visual_kind(&kind).map(str::to_string));
        let mut points: Vec<String> = Vec::new();
        for raw in scene.visual_points.drain(..) {
            let point: String = raw
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .trim_matches(|c: char| " ·•|｜/\\-—:：,，.。".contains(c))
                .chars()
                .take(24)
                .collect();
            if !point.is_empty() && !points.contains(&point) {
                points.push(point);
            }
            if points.len() == 3 {
                break;
            }
        }
        scene.visual_points = points;
        scene.b_roll_query = scene
            .b_roll_query
            .take()
            .map(|text| text.split_whitespace().collect::<Vec<_>>().join(" "))
            .filter(|text| !text.is_empty())
            .map(|text| text.chars().take(80).collect());
        scene.image_prompt = scene
            .image_prompt
            .take()
            .map(|text| text.split_whitespace().collect::<Vec<_>>().join(" "))
            .filter(|text| !text.is_empty())
            .map(|text| text.chars().take(400).collect());
        let mut refs: Vec<u32> = Vec::new();
        for reference in scene.source_refs.drain(..) {
            if !refs.contains(&reference) {
                refs.push(reference);
            }
        }
        scene.source_refs = refs;
        scene.directing = scene.directing.take().and_then(|mut directing| {
            directing.speaker = canonical_token(&directing.speaker, &SPEAKERS).unwrap_or("presenter").to_string();
            directing.chapter = directing
                .chapter
                .take()
                .map(|text| text.trim().to_string())
                .filter(|text| !text.is_empty());
            let mut stage: Vec<crate::models::StageElement> = Vec::new();
            for mut element in directing.stage.drain(..) {
                let Some(kind) = canonical_token(&element.kind, &STAGE_KINDS) else { continue };
                element.kind = kind.to_string();
                element.text = element.text.split_whitespace().collect::<Vec<_>>().join(" ").trim().to_string();
                element.text = element.text.chars().take(24).collect();
                if matches!(kind, "card" | "chip" | "app" | "check" | "counter") && element.text.is_empty() {
                    continue;
                }
                let unit = |value: f32, fallback: f32| {
                    if value.is_finite() { value.clamp(0.0, 1.0) } else { fallback }
                };
                element.x = unit(element.x, 0.0);
                element.y = unit(element.y, stage.len() as f32 * 0.2);
                element.w = unit(element.w, 0.5).max(0.12);
                element.show_at = unit(element.show_at, 0.0);
                element.hide_at = element.hide_at.filter(|v| v.is_finite()).map(|v| v.clamp(element.show_at, 1.0));
                if stage.len() == 8 {
                    break;
                }
                stage.push(element);
            }
            directing.stage = stage;
            directing.shot = directing.shot.take().map(|mut shot| {
                shot.shot_size = shot.shot_size.take().and_then(|v| canonical_token(&v, &SHOT_SIZES).map(str::to_string));
                shot.camera = shot.camera.take().and_then(|v| canonical_token(&v, &CAMERA_MOVES).map(str::to_string));
                shot.action_beats = shot
                    .action_beats
                    .iter()
                    .map(|beat| beat.split_whitespace().collect::<Vec<_>>().join(" "))
                    .filter(|beat| !beat.trim().is_empty())
                    .map(|beat| beat.trim().chars().take(60).collect::<String>())
                    .take(6)
                    .collect();
                shot
            });
            if directing == crate::models::SceneDirection::default() {
                None
            } else {
                Some(directing)
            }
        });
    }
    let mut chapters: Vec<crate::models::Chapter> = Vec::new();
    for mut chapter in script.chapters.drain(..) {
        chapter.id = chapter.id.trim().to_string();
        chapter.title = chapter.title.split_whitespace().collect::<Vec<_>>().join(" ").trim().to_string();
        chapter.title = chapter.title.chars().take(8).collect();
        if !chapter.id.is_empty() && !chapter.title.is_empty() && !chapters.iter().any(|c| c.id == chapter.id) {
            chapters.push(chapter);
        }
        if chapters.len() == 8 {
            break;
        }
    }
    script.chapters = chapters;
    for source in &mut script.sources {
        source.title = source.title.trim().to_string();
        source.url = source.url.trim().to_string();
        source.note = source
            .note
            .take()
            .map(|text| text.trim().to_string())
            .filter(|text| !text.is_empty());
    }
}

/// Canonical scene treatments understood by the built-in video renderer.
pub const VISUAL_KINDS: [&str; 9] = [
    "hook",
    "steps",
    "compare",
    "number",
    "checklist",
    "quote",
    "diagram",
    "spotlight",
    "demo",
];

fn canonical_visual_kind(raw: &str) -> Option<&'static str> {
    let normalized = raw.trim().to_ascii_lowercase();
    let key = match normalized.as_str() {
        "title" | "big_title" | "opening" => "hook",
        "point" | "points" | "list" | "step" => "steps",
        "versus" | "vs" | "contrast" | "before_after" => "compare",
        "stat" | "stats" | "data" | "metric" => "number",
        "check" | "summary" | "recap" | "takeaway" => "checklist",
        "pull_quote" | "insight" => "quote",
        "flow" | "graph" | "map" | "network" => "diagram",
        "keyword" | "focus" | "big" => "spotlight",
        "screenshot" | "screen" | "ui" | "screen_demo" | "b_roll" | "broll" | "footage" | "demo"
        => "demo",
        other => other,
    };
    VISUAL_KINDS.iter().copied().find(|known| *known == key)
}

fn canonical_token(raw: &str, vocabulary: &[&'static str]) -> Option<&'static str> {
    let normalized = raw.trim().to_ascii_lowercase().replace([' ', '-'], "_");
    vocabulary.iter().copied().find(|known| *known == normalized)
}

/// Characters allowed to narrate a scene.
pub const SPEAKERS: [&str; 2] = ["presenter", "buddy"];

/// Program-drawn objects for a scene stage.
pub const STAGE_KINDS: [&str; 11] = [
    "card", "chip", "app", "blob", "monitor", "arrow", "check", "gauge", "stack", "counter", "label",
];

/// Shot sizes a generated clip may be asked for.
pub const SHOT_SIZES: [&str; 9] = [
    "extreme_wide", "wide", "medium_wide", "medium", "medium_close", "close_up", "extreme_close", "insert",
    "over_shoulder",
];

/// Camera movements a generated clip may be asked for.
pub const CAMERA_MOVES: [&str; 11] = [
    "static", "pan", "tilt", "push_in", "pull_out", "tracking", "orbit", "crane", "rise", "drop", "handheld",
];

/// Plain-language camera description used by the shot prompt compiler.
pub fn camera_phrase(camera: &str) -> Option<&'static str> {
    Some(match camera {
        "static" => "固定机位，镜头不移动",
        "pan" => "镜头原地左右横摇",
        "tilt" => "镜头原地上下竖摇",
        "push_in" => "镜头缓慢向前推进",
        "pull_out" => "镜头缓慢向后拉远",
        "tracking" => "镜头跟随主体移动",
        "orbit" => "镜头围绕主体环绕运动",
        "crane" => "镜头升降运动",
        "rise" => "镜头上升",
        "drop" => "镜头快速下降",
        "handheld" => "手持镜头，轻微自然晃动",
        _ => return None,
    })
}

/// Plain-language shot size description used by the shot prompt compiler.
pub fn shot_size_phrase(shot_size: &str) -> Option<&'static str> {
    Some(match shot_size {
        "extreme_wide" => "大远景",
        "wide" => "远景",
        "medium_wide" => "全景",
        "medium" => "中景",
        "medium_close" => "近景",
        "close_up" => "特写",
        "extreme_close" => "大特写",
        "insert" => "插入镜头特写",
        "over_shoulder" => "过肩镜头",
        _ => return None,
    })
}

pub fn normalize_tags(tags: &[String]) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for raw in tags {
        let tag = raw.trim().trim_start_matches('#').trim();
        if tag.is_empty() {
            continue;
        }
        let key = tag.to_lowercase();
        if seen.insert(key) {
            out.push(tag.to_string());
        }
    }
    out
}

pub fn parse_hex_color(value: &str) -> Option<[u8; 3]> {
    let raw = value.trim().trim_start_matches('#');
    if raw.len() != 6 || !raw.chars().all(|ch| ch.is_ascii_hexdigit()) {
        return None;
    }
    Some([
        u8::from_str_radix(&raw[0..2], 16).ok()?,
        u8::from_str_radix(&raw[2..4], 16).ok()?,
        u8::from_str_radix(&raw[4..6], 16).ok()?,
    ])
}

pub fn validate_script(script: &Script, policy: &PolicyConfig) -> Result<()> {
    let title_len = script.title.chars().count();
    if title_len == 0 {
        return Err(FrameError::Validation("标题不能为空。".into()));
    }
    if title_len > policy.max_title_chars {
        return Err(FrameError::Validation(format!(
            "标题 {} 字，超过当前策略上限 {} 字；请缩短标题或调整 policy.max_title_chars。",
            title_len, policy.max_title_chars
        )));
    }
    if script.description.trim().is_empty() {
        return Err(FrameError::Validation("发布简介不能为空。".into()));
    }
    if script.description.chars().count() > 2000 {
        return Err(FrameError::Validation("发布简介不能超过 2000 字。".into()));
    }
    if script.tags.len() < policy.min_tags || script.tags.len() > policy.max_tags {
        return Err(FrameError::Validation(format!(
            "话题标签需要 {}–{} 个，当前 {} 个。",
            policy.min_tags,
            policy.max_tags,
            script.tags.len()
        )));
    }
    for tag in &script.tags {
        let len = tag.chars().count();
        if len == 0 || len > 24 || tag.chars().any(char::is_whitespace) {
            return Err(FrameError::Validation(format!(
                "话题标签“{tag}”无效：不能为空、不能含空白，且不超过 24 字。"
            )));
        }
    }
    if script.cover.eyebrow.is_empty()
        || script.cover.title.is_empty()
        || script.cover.subtitle.is_empty()
    {
        return Err(FrameError::Validation(
            "封面三要素（eyebrow / title / subtitle）均不能为空。".into(),
        ));
    }
    if script.cover.title.chars().count() > 40 {
        return Err(FrameError::Validation("封面主标题不能超过 40 字。".into()));
    }
    if script.scenes.is_empty() {
        return Err(FrameError::Validation("至少需要一个分镜。".into()));
    }
    if script.scenes.len() > 24 {
        return Err(FrameError::Validation(
            "分镜不能超过 24 个；信息过多请拆成多条视频。".into(),
        ));
    }
    let mut ids = HashSet::new();
    for (index, scene) in script.scenes.iter().enumerate() {
        if !ids.insert(scene.id.as_str()) {
            return Err(FrameError::Validation(format!(
                "分镜 ID 重复：{}",
                scene.id
            )));
        }
        let headline_len = scene.headline.chars().count();
        if headline_len == 0 || headline_len > 24 {
            return Err(FrameError::Validation(format!(
                "分镜 {} 的 headline 应为 1–24 字，当前 {} 字。",
                index + 1,
                headline_len
            )));
        }
        if scene.headline.contains('\n') {
            return Err(FrameError::Validation(format!(
                "分镜 {} 的 headline 不要手动换行，渲染器会自动排版。",
                index + 1
            )));
        }
        if let Some(sub) = &scene.subheadline {
            if sub.chars().count() > 48 {
                return Err(FrameError::Validation(format!(
                    "分镜 {} 的 subheadline 不能超过 48 字。",
                    index + 1
                )));
            }
        }
        let narration_len = scene.narration.chars().count();
        if narration_len == 0 || narration_len > 220 {
            return Err(FrameError::Validation(format!(
                "分镜 {} 的 narration 应为 1–220 字，当前 {} 字。",
                index + 1,
                narration_len
            )));
        }
        if let Some(asset_id) = &scene.visual_asset {
            validate_asset_id(asset_id)?;
        }
        if let Some(accent) = &scene.accent {
            if parse_hex_color(accent).is_none() {
                return Err(FrameError::Validation(format!(
                    "分镜 {} 的 accent 应为 #RRGGBB。",
                    index + 1
                )));
            }
        }
        if let Some(kind) = &scene.visual_kind {
            if canonical_visual_kind(kind).is_none() {
                return Err(FrameError::Validation(format!(
                    "分镜 {} 的 visual_kind 无效，可用：{}。",
                    index + 1,
                    VISUAL_KINDS.join("、")
                )));
            }
        }
        if scene.visual_points.len() > 3 {
            return Err(FrameError::Validation(format!(
                "分镜 {} 的 visual_points 最多 3 个，请只保留最关键的短标签。",
                index + 1
            )));
        }
        for point in &scene.visual_points {
            if point.trim().is_empty() || point.chars().count() > 28 {
                return Err(FrameError::Validation(format!(
                    "分镜 {} 的 visual_points 每项应为 1–28 字。",
                    index + 1
                )));
            }
        }
        if let Some(directing) = &scene.directing {
            if directing.stage.len() > 8 {
                return Err(FrameError::Validation(format!(
                    "分镜 {} 的舞台元素最多 8 个。",
                    index + 1
                )));
            }
            if let Some(chapter) = &directing.chapter {
                if !script.chapters.iter().any(|known| &known.id == chapter) {
                    return Err(FrameError::Validation(format!(
                        "分镜 {} 引用的章节「{}」未在脚本 chapters 中定义。",
                        index + 1,
                        chapter
                    )));
                }
            }
        }
    }
    Ok(())
}

/// Validate the author-facing publish fields again at prepare time. This makes
/// direct edits to project.json safe even if they bypass the project API.
pub fn validate_publish_fields(script: &Script, policy: &PolicyConfig) -> Result<()> {
    let mut copy = script.clone();
    normalize_script(&mut copy);
    validate_script(&copy, policy)
}

/// Build the single `text` field used by the Douyin CLI's v1.0.5 publish
/// contract. Douyin has no separate description field on that endpoint.
pub fn build_douyin_caption(
    title: &str,
    description: &str,
    tags: &[String],
    max_chars: usize,
) -> String {
    let mut caption = title.trim().to_string();
    let description = description.trim();
    if !description.is_empty() {
        caption.push('\n');
        caption.push_str(description);
    }
    if !tags.is_empty() {
        caption.push('\n');
        caption.push_str(
            &tags
                .iter()
                .map(|tag| format!("#{}", tag.trim().trim_start_matches('#')))
                .collect::<Vec<_>>()
                .join(" "),
        );
    }
    if caption.chars().count() <= max_chars {
        return caption;
    }
    // Prefer keeping the title and hashtags intact; only trim the description.
    let suffix = if tags.is_empty() {
        String::new()
    } else {
        format!(
            "\n{}",
            tags.iter()
                .map(|tag| format!("#{}", tag.trim().trim_start_matches('#')))
                .collect::<Vec<_>>()
                .join(" ")
        )
    };
    let title_block = format!("{}\n", title.trim());
    let available = max_chars
        .saturating_sub(title_block.chars().count())
        .saturating_sub(suffix.chars().count());
    let trimmed: String = description.chars().take(available).collect();
    format!("{title_block}{trimmed}{suffix}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample::sample_script;

    #[test]
    fn sample_script_is_valid_under_default_policy() {
        let mut script = sample_script();
        normalize_script(&mut script);
        validate_script(&script, &PolicyConfig::default()).unwrap();
        assert_eq!(script.scenes.len(), 5);
        assert_eq!(script.scenes[0].id, "S01");
    }

    #[test]
    fn normalizes_tags_and_ids() {
        let mut script = sample_script();
        script.tags = vec![
            " #AI工具 ".into(),
            "ai工具".into(),
            "视频创作".into(),
            "".into(),
        ];
        script.scenes[0].id = "duplicate".into();
        script.scenes[1].id = "duplicate".into();
        normalize_script(&mut script);
        assert_eq!(script.tags, vec!["AI工具", "视频创作"]);
        assert_eq!(script.scenes[1].id, "S02");
    }

    #[test]
    fn caption_stays_bounded() {
        let tags = vec!["工具".to_string(), "效率".to_string()];
        let caption = build_douyin_caption("标题", &"长".repeat(1200), &tags, 1000);
        assert!(caption.chars().count() <= 1000);
        assert!(caption.ends_with("#工具 #效率"));
    }

    #[test]
    fn visual_direction_is_normalized_for_old_and_new_scripts() {
        let mut script = sample_script();
        script.scenes[0].visual_kind = Some(" Title ".into());
        script.scenes[0].visual_points = vec![
            " · 先看结论， ".into(),
            "先看结论".into(),
            "x".repeat(40),
            "第四个会被丢弃".into(),
        ];
        script.scenes[0].b_roll_query = Some("  laptop   screen  ".into());
        normalize_script(&mut script);
        validate_script(&script, &PolicyConfig::default()).unwrap();
        assert_eq!(script.scenes[0].visual_kind.as_deref(), Some("hook"));
        assert_eq!(script.scenes[0].visual_points.len(), 3);
        assert_eq!(script.scenes[0].visual_points[0], "先看结论");
        assert_eq!(script.scenes[0].visual_points[1].chars().count(), 24);
        assert_eq!(script.scenes[0].visual_points[2], "第四个会被丢弃");
        assert_eq!(script.scenes[0].b_roll_query.as_deref(), Some("laptop screen"));
        let mut demo = sample_script();
        demo.scenes[0].visual_kind = Some(" Screenshot ".into());
        normalize_script(&mut demo);
        validate_script(&demo, &PolicyConfig::default()).unwrap();
        assert_eq!(demo.scenes[0].visual_kind.as_deref(), Some("demo"));

        // Invalid direction/point shapes are caught for direct callers that
        // bypass normalize_script; generated content is normalized first.
        let mut invalid = sample_script();
        invalid.scenes[0].visual_kind = Some("unknown_layout".into());
        assert!(validate_script(&invalid, &PolicyConfig::default()).is_err());
        let mut too_many = sample_script();
        too_many.scenes[0].visual_points = vec!["一".into(), "二".into(), "三".into(), "四".into()];
        assert!(validate_script(&too_many, &PolicyConfig::default()).is_err());
    }
}

#[cfg(test)]
mod directing_tests {
    use super::*;
    use crate::models::{SceneDirection, ShotSpec, StageElement};
    use crate::sample::sample_script;
    use crate::util::stable_json_hash;

    fn minimal_scene() -> crate::models::Scene {
        let mut script = sample_script();
        normalize_script(&mut script);
        script.scenes.remove(0)
    }

    fn script_with_scene(directing: SceneDirection) -> crate::models::Script {
        let mut script = sample_script();
        script.scenes[0].directing = Some(directing);
        script
    }

    #[test]
    fn legacy_scripts_keep_their_bytes_and_hash() {
        // A scene without directing notes must serialize exactly as before the
        // field existed, so cached voices, renders and review hashes survive.
        let scene = minimal_scene();
        let json = serde_json::to_string(&scene).unwrap();
        assert!(!json.contains("directing"));
        let script = sample_script();
        assert!(!serde_json::to_string(&script).unwrap().contains("chapters"));
        let again = serde_json::from_str::<crate::models::Scene>(&json).unwrap();
        assert_eq!(stable_json_hash(&scene).unwrap(), stable_json_hash(&again).unwrap());
    }

    #[test]
    fn directing_is_canonicalized_and_bounded() {
        let mut script = script_with_scene(SceneDirection {
            speaker: "alien".into(),
            chapter: None,
            stage: (0..12)
                .map(|i| StageElement {
                    kind: if i == 1 { "unknown".into() } else { "Card".into() },
                    text: if i == 2 { "   ".into() } else { format!("要点{i}") },
                    x: 9.0,
                    y: -1.0,
                    w: 0.0,
                    show_at: 2.0,
                    hide_at: Some(f32::NAN),
                })
                .collect(),
            shot: Some(ShotSpec {
                shot_size: Some("Close-Up".into()),
                camera: Some("push in".into()),
                lens: None,
                lighting: None,
                action_beats: vec!["  黑笔 落纸 ".into(), "".into()],
                end_state: None,
                seed: Some(7),
            }),
        });
        normalize_script(&mut script);
        let directing = script.scenes[0].directing.as_ref().unwrap();
        assert_eq!(directing.speaker, "presenter", "unknown speakers fall back to the presenter");
        assert_eq!(directing.stage.len(), 8);
        assert_eq!(directing.stage[0].kind, "card");
        assert_eq!(directing.stage[1].text, "要点3", "invalid kind and blank text are dropped");
        assert_eq!((directing.stage[0].x, directing.stage[0].y, directing.stage[0].w), (1.0, 0.0, 0.12));
        assert_eq!(directing.stage[0].show_at, 1.0);
        assert!(directing.stage[0].hide_at.is_none());
        let shot = directing.shot.as_ref().unwrap();
        assert_eq!(shot.shot_size.as_deref(), Some("close_up"));
        assert_eq!(shot.camera.as_deref(), Some("push_in"));
        assert_eq!(shot.action_beats, vec!["黑笔 落纸".to_string()]);
        assert_eq!(camera_phrase("push_in"), Some("镜头缓慢向前推进"));
        assert_eq!(shot_size_phrase("close_up"), Some("特写"));

        let mut buddy = script_with_scene(SceneDirection { speaker: "buddy".into(), ..Default::default() });
        normalize_script(&mut buddy);
        assert!(buddy.scenes[0].directing.as_ref().unwrap().buddy_speaks());
    }

    #[test]
    fn an_all_default_direction_is_dropped() {
        let mut script = script_with_scene(SceneDirection::default());
        normalize_script(&mut script);
        assert!(script.scenes[0].directing.is_none());
    }

    #[test]
    fn chapters_are_trimmed_and_scene_references_are_checked() {
        let mut script = sample_script();
        script.chapters = vec![
            crate::models::Chapter { id: "a".into(), title: " AI 是什么 ".into() },
            crate::models::Chapter { id: "a".into(), title: "重复".into() },
            crate::models::Chapter { id: "".into(), title: "无编号".into() },
        ];
        script.scenes[0].directing = Some(SceneDirection { chapter: Some("a".into()), ..Default::default() });
        script.scenes[1].directing = Some(SceneDirection { chapter: Some("zzz".into()), ..Default::default() });
        let policy = PolicyConfig::default();
        assert!(validate_script(&script, &policy).is_err(), "undefined chapter reference is rejected");
        normalize_script(&mut script);
        assert_eq!(script.chapters.len(), 1);
        assert_eq!(script.chapters[0].title, "AI 是什么");
        script.scenes[1].directing = None;
        validate_script(&script, &policy).unwrap();
    }
}

//! Conservative Douyin feed model shared by the renderer, review and monitor.
//! Rectangles are percentages of the video, measured from its top left. They
//! describe reserved layout slots, not OCR results or official device specs.

use crate::models::{Project, ReviewItem, Script};
use serde::Serialize;

/// Distinguish existing renders without rewriting their project or MP4.
pub const RENDER_PREFIX: &str = "feed-v2:";

#[derive(Debug, Clone, Copy, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CanvasPreset {
    Portrait,
    Landscape,
}

impl CanvasPreset {
    pub fn dimensions(self) -> (u32, u32) {
        match self {
            Self::Portrait => (720, 1280),
            Self::Landscape => (1280, 720),
        }
    }
}

pub fn landscape(w: u32, h: u32) -> bool {
    w > h && u64::from(w) * 9 == u64::from(h) * 16
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Rect {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Rect {
    const fn new(left: f32, top: f32, right: f32, bottom: f32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    fn intersects(self, other: Self) -> bool {
        self.left < other.right
            && self.right > other.left
            && self.top < other.bottom
            && self.bottom > other.top
    }
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Feed {
    pub zones: [(&'static str, Rect); 5],
    pub safe: Rect,
    pub brand: Rect,
    pub titles: Rect,
    pub subtitles: Rect,
}

pub const FEED: Feed = Feed {
    zones: [
        ("顶部导航", Rect::new(0., 0., 100., 10.)),
        ("底部文案和导航", Rect::new(0., 74., 100., 100.)),
        ("左侧边缘", Rect::new(0., 10., 5., 74.)),
        ("右侧边缘", Rect::new(95., 10., 100., 39.)),
        ("右侧互动栏", Rect::new(82., 39., 100., 93.)),
    ],
    safe: Rect::new(7., 12., 80., 72.),
    brand: Rect::new(7.5, 12.5, 79.5, 16.),
    titles: Rect::new(7.5, 25., 79.5, 56.),
    subtitles: Rect::new(7.5, 60., 79.5, 71.),
};

// Local widescreen playback margins, not a prediction of platform cropping.
pub fn slots(w: u32, h: u32) -> Feed {
    if !landscape(w, h) { return FEED; }
    Feed {
        zones: [
            ("顶部边缘", Rect::new(0., 0., 100., 4.)),
            ("底部播放控件", Rect::new(0., 93., 100., 100.)),
            ("左侧边缘", Rect::new(0., 4., 5., 93.)),
            ("右侧边缘", Rect::new(95., 4., 100., 93.)),
            ("字幕间隔", Rect::new(5., 73., 95., 75.)),
        ],
        safe: Rect::new(6., 5., 94., 92.),
        brand: Rect::new(7., 6., 93., 11.),
        titles: Rect::new(7., 17., 93., 72.),
        subtitles: Rect::new(7., 76., 93., 91.),
    }
}

#[derive(Debug, Serialize)]
pub struct SceneCheck<'a> {
    pub id: &'a str,
    pub headline: &'a str,
    pub subheadline: Option<&'a str>,
    pub longest_cue_chars: Option<usize>,
    pub warnings: Vec<&'static str>,
}

#[derive(Debug, Serialize)]
pub struct Assessment<'a> {
    pub method: &'static str,
    pub canvas: [u32; 2],
    pub legacy: bool,
    pub feed: Feed,
    pub overlaps: Vec<String>,
    pub scenes: Vec<SceneCheck<'a>>,
    pub warnings: Vec<&'static str>,
}

impl Assessment<'_> {
    pub fn review_item(&self) -> ReviewItem {
        let mut findings = self.overlaps.clone();
        findings.extend(self.warnings.iter().map(|s| s.to_string()));
        for scene in &self.scenes {
            if !scene.warnings.is_empty() {
                findings.push(format!("{}：{}", scene.id, scene.warnings.join("、")));
            }
        }
        let warning = !findings.is_empty();
        let summary = if warning {
            findings.join("；")
        } else {
            "未发现预留区重叠或文案过密".into()
        };
        ReviewItem {
            id: "layout_safety".into(),
            label: if landscape(self.canvas[0], self.canvas[1]) { "横版播放安全区" } else { "抖音遮挡安全区" }.into(),
            status: if warning { "warn" } else { "pass" }.into(),
            detail: format!(
                "按{}布局估算 {} 幕，{}。未做逐帧识别。",
                if self.legacy { "旧版" } else { "新版" },
                self.scenes.len(),
                summary
            ),
            suggestion: Some(
                if landscape(self.canvas[0], self.canvas[1]) {
                    "横版按本地播放器估算，请另行检查平台缩放、裁切与字幕。"
                } else if self.legacy {
                    "在播放器开启抖音遮挡预览，重点检查字幕。需要调整位置时，请重新制作。"
                } else {
                    "开启抖音遮挡预览逐幕检查标题、字幕与背景主体，必要时精简文案或调整素材。"
                }
                .into(),
            ),
        }
    }
}

pub fn assess(project: &Project) -> Assessment<'_> {
    let legacy = project.artifacts.video.is_some()
        && !project
            .fingerprints
            .render
            .as_deref()
            .is_some_and(|fp| fp.starts_with(RENDER_PREFIX));
    let mut feed = FEED;
    if legacy {
        // Original 1080x1920 template. The full column is an upper bound;
        // short lines may occupy only a small fraction of it.
        feed.brand = Rect::new(7.7, 4.7, 92.3, 7.2);
        feed.titles = Rect::new(7.7, 26.5, 92.3, 61.);
        feed.subtitles = Rect::new(7.7, 72., 92.3, 85.8);
    }
    let canvas = project
        .qa
        .as_ref()
        .and_then(|qa| qa.video.as_ref())
        .map(|v| [v.width, v.height])
        .unwrap_or([project.style.width, project.style.height]);
    let mut warnings = Vec::new();
    if landscape(canvas[0], canvas[1]) {
        feed = slots(canvas[0], canvas[1]);
        warnings.push("16:9 横版，发布前需确认目标平台裁切");
    } else if canvas[0] as u64 * 16 != canvas[1] as u64 * 9 || canvas[0] == 0 {
        warnings.push("非标准竖屏，需确认平台裁切");
    }
    if project.artifacts.video.is_some()
        && project
            .timeline
            .as_ref()
            .is_none_or(|t| t.subtitles.is_empty())
    {
        warnings.push("缺少字幕时间轴，需人工检查");
    }
    let mut overlaps = Vec::new();
    for (label, slot) in [
        ("页眉", feed.brand),
        ("标题", feed.titles),
        ("字幕", feed.subtitles),
    ] {
        for (name, area) in feed.zones {
            if slot.intersects(area) {
                overlaps.push(format!("{label}区可能与{name}重叠"));
            }
        }
    }
    let scenes = project
        .script
        .iter()
        .flat_map(|Script { scenes, .. }| scenes)
        .map(|scene| {
            let mut warnings = Vec::new();
            let longest_cue_chars = project
                .timeline
                .iter()
                .flat_map(|t| &t.subtitles)
                .filter(|cue| cue.scene_id == scene.id)
                .map(|cue| cue.text.chars().count())
                .max();
            if scene.headline.chars().count() > 15 {
                warnings.push("主标题超过 15 字，可能缩小字号");
            }
            if scene
                .subheadline
                .as_deref()
                .is_some_and(|s| s.chars().count() > 28 || s.lines().count() > 2)
            {
                warnings.push("副标题较密，建议压缩到两行内");
            }
            if longest_cue_chars.is_some_and(|n| n > 30) {
                warnings.push("单条字幕过长，建议拆句");
            }
            SceneCheck {
                id: &scene.id,
                headline: &scene.headline,
                subheadline: scene.subheadline.as_deref(),
                longest_cue_chars,
                warnings,
            }
        })
        .collect();
    Assessment {
        method: "estimated_slots_percent_xy_from_top_left",
        canvas,
        legacy,
        feed,
        overlaps,
        scenes,
        warnings,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn estimates_legacy_overlap_only_for_existing_unmarked_videos() {
        let mut project: Project = serde_json::from_value(serde_json::json!({
            "id":"demo", "name":"demo", "topic":"demo", "schema_version":2, "stage":"scripted",
            "created_at":"", "updated_at":"", "style":crate::models::StyleSettings::default(),
            "script":crate::sample::sample_script()
        }))
        .unwrap();
        assert_eq!(assess(&project).review_item().status, "pass");
        project.artifacts.video = Some("video.mp4".into());
        let old = assess(&project);
        assert!(old.legacy && old.review_item().detail.contains("字幕区可能与底部"));
        project.fingerprints.render = Some(format!("{RENDER_PREFIX}hash"));
        project.script.as_mut().unwrap().scenes[0].headline = "长".repeat(24);
        let new = assess(&project);
        assert!(!new.legacy && new.overlaps.is_empty());
        assert!(new.review_item().detail.contains("S01：主标题"));
        assert_eq!(new.scenes[0].headline, "长".repeat(24));
    }
}

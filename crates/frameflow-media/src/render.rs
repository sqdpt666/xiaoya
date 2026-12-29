//! Scene layout and per-frame video painting.
//!
//! A renderer is prepared once (fonts, text blocks, subtitle pills, per-scene
//! plates / decoded image backdrops and glow sprites), then asked for one
//! pixmap per frame. All per-frame work is integer-pixel copies or tiny-skia
//! primitives; glyph bitmaps are cached across frames.

use crate::color::Rgba;
use crate::engine::RenderVideoJob;
use crate::gfx::*;
use crate::text::{Line, TextBlock, TextEngine, Weight};
#[path = "shots.rs"]
mod shots;
#[path = "mascot.rs"]
mod mascot;
use crate::theme::Palette;
use frameflow_core::layout::{landscape, slots};
use frameflow_core::models::{PresenterKind, SubtitleCue, TimedScene, Timeline};
use frameflow_core::{FrameError, Result};
use image::imageops::{self, FilterType};
use shots::{draw_focus_stage, prepare_focus_stage, FocusStage};
use std::path::PathBuf;
use tiny_skia::{FilterQuality, Pixmap, PixmapPaint, Rect, Transform};

// ---------------------------------------------------------------------------
// Geometry
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub(crate) struct Geometry {
    pub w: u32,
    pub h: u32,
    pub wf: f32,
    pub hf: f32,
    pub u: f32,
    pub margin: f32,
    pub content_w: f32,
    pub disclosure_top: f32,
    pub rule_y: f32,
    pub headline_top: f32,
    pub pill_bottom: f32,
    pub pill_max_h: f32,
}

impl Geometry {
    pub fn new(w: u32, h: u32) -> Option<Self> {
        if w == 0 || h == 0 || w > 8192 || h > 8192 {
            return None;
        }
        let wf = w as f32;
        let hf = h as f32;
        // 1080x1920 is the design space. Keep the text scale based on the
        // smaller of the two ratios so unusual aspect ratios never overflow
        // horizontally.
        let feed = slots(w, h);
        let u = if landscape(w, h) { hf / 1280.0 } else { (wf / 1080.0).min(hf / 1920.0) };
        if u <= 0.0 {
            return None;
        }
        let margin = feed.titles.left * wf / 100.;
        let disclosure_top = feed.brand.top * hf / 100.;
        let rule_y = feed.brand.bottom * hf / 100.;
        let headline_top = feed.titles.top * hf / 100.;
        let pill_bottom = feed.subtitles.bottom * hf / 100.;
        let pill_max_h = pill_bottom - feed.subtitles.top * hf / 100.;
        Some(Self {
            w,
            h,
            wf,
            hf,
            u,
            margin,
            content_w: feed.titles.right * wf / 100. - margin,
            disclosure_top,
            rule_y,
            headline_top,
            pill_bottom,
            pill_max_h,
        })
    }
}

// ---------------------------------------------------------------------------
// Prepared scene data
// ---------------------------------------------------------------------------

struct SceneOrbs {
    a: Pixmap,
    b: Pixmap,
}

enum Backdrop {
    Footage,
    Plate(Pixmap),
    Image(ImageBackdrop),
}

struct ImageBackdrop {
    pixels: Vec<u8>,
    padded_w: usize,
    margin: i32,
    phase: f32,
    veil: Pixmap,
}

impl ImageBackdrop {
    fn load(
        path: &std::path::Path,
        geom: &Geometry,
        palette: &Palette,
        index: usize,
    ) -> Result<Self> {
        let reader = image::ImageReader::open(path)
            .map_err(|err| {
                FrameError::External(format!("无法打开背景图片 {}：{err}", path.display()))
            })?
            .with_guessed_format()
            .map_err(|err| {
                FrameError::External(format!("无法识别背景图片 {} 的格式：{err}", path.display()))
            })?;
        let decoded = reader.decode().map_err(|err| {
            FrameError::Validation(format!(
                "无法解码背景图片 {}（支持 PNG/JPEG/WebP）：{err}",
                path.display()
            ))
        })?;
        let rgb = decoded.to_rgb8();
        let (iw, ih) = rgb.dimensions();
        if iw == 0 || ih == 0 {
            return Err(FrameError::Validation(format!(
                "背景图片 {} 的尺寸为 0",
                path.display()
            )));
        }
        // Pan across overscan over the actual shot duration, not wall time.
        let margin = (0.065 * geom.wf).round().max(2.0) as i32;
        let padded_w = geom.w as i32 + margin * 2;
        let padded_h = geom.h as i32 + margin * 2;
        let pixels = resize_cover_crop(&rgb, padded_w as u32, padded_h as u32)?;
        let veil = build_veil(geom, palette)?;
        Ok(Self {
            pixels,
            padded_w: padded_w as usize,
            margin,
            phase: index as f32 * 1.7 + 0.35,
            veil,
        })
    }

    fn copy_base(&self, canvas: &mut Pixmap, progress: f32, geom: &Geometry) {
        let w = geom.w as usize;
        let h = geom.h as usize;
        let m = self.margin as f32;
        let travel = 2.0 * progress - 1.0;
        let shift_x = (m * (1.0 + travel * self.phase.cos())).round() as usize;
        let shift_y = (m * (1.0 + travel * self.phase.sin())).round() as usize;
        let data = canvas.data_mut();
        for y in 0..h {
            let src = ((y + shift_y) * self.padded_w + shift_x) * 4;
            let dst = y * w * 4;
            data[dst..dst + w * 4].copy_from_slice(&self.pixels[src..src + w * 4]);
        }
        canvas.draw_pixmap(
            0,
            0,
            self.veil.as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
    }
}

/// Evidence uses contain, never a centre crop. One premultiplied buffer for
/// the entire scene; camera motion is applied at composition time.
struct DemoShot(Pixmap);
impl DemoShot {
    fn load(path: &std::path::Path, w: u32, h: u32) -> Result<Self> {
        let reader = image::ImageReader::open(path)
            .map_err(|err| {
                FrameError::External(format!("无法打开演示图片 {}：{err}", path.display()))
            })?
            .with_guessed_format()
            .map_err(|err| {
                FrameError::External(format!("无法识别演示图片格式 {}：{err}", path.display()))
            })?;
        let decoded = reader.decode().map_err(|err| {
            FrameError::Validation(format!(
                "无法解码演示图片 {}（支持 PNG/JPEG/WebP）：{err}",
                path.display()
            ))
        })?;
        let mut rgba = decoded
            .resize(w.max(1), h.max(1), FilterType::Lanczos3)
            .to_rgba8();
        let mut shot = Pixmap::new(rgba.width(), rgba.height())
            .ok_or_else(|| FrameError::Validation("无法分配演示图片".into()))?;
        for pixel in rgba.pixels_mut() {
            let a = pixel[3] as u16;
            for c in &mut pixel.0[..3] {
                *c = ((*c as u16 * a + 127) / 255) as u8;
            }
        }
        shot.data_mut().copy_from_slice(rgba.as_raw());
        Ok(Self(shot))
    }
    fn draw(&self, canvas: &mut Pixmap, cx: f32, cy: f32, progress: f32) {
        let scale = 0.94 + 0.06 * ease_out_cubic(progress);
        let tx = cx - self.0.width() as f32 * scale * 0.5;
        let ty = cy - self.0.height() as f32 * scale * 0.5;
        canvas.draw_pixmap(
            0,
            0,
            self.0.as_ref(),
            &PixmapPaint {
                quality: FilterQuality::Bilinear,
                ..Default::default()
            },
            Transform::from_row(scale, 0., 0., scale, tx, ty),
            None,
        );
    }
}

fn resize_cover_crop(src: &image::RgbImage, tw: u32, th: u32) -> Result<Vec<u8>> {
    let (sw, sh) = src.dimensions();
    if sw == 0 || sh == 0 {
        return Err(FrameError::Validation("背景图片尺寸为 0".into()));
    }
    let scale = (tw as f32 / sw as f32).max(th as f32 / sh as f32);
    let rw = ((sw as f32 * scale).ceil() as u32).max(tw);
    let rh = ((sh as f32 * scale).ceil() as u32).max(th);
    let resized: image::RgbImage = if rw == sw && rh == sh {
        src.clone()
    } else {
        imageops::resize(src, rw, rh, FilterType::Lanczos3)
    };
    let x0 = (rw - tw) / 2;
    let y0 = (rh - th) / 2;
    let src_raw = resized.as_raw();
    let mut out = vec![0u8; tw as usize * th as usize * 4];
    let row_span = tw as usize * 4;
    for y in 0..th {
        let s = (((y + y0) as usize) * rw as usize + x0 as usize) * 3;
        let d = y as usize * row_span;
        let row = &src_raw[s..s + tw as usize * 3];
        let dst = &mut out[d..d + row_span];
        for (px, rgb) in dst.chunks_exact_mut(4).zip(row.chunks_exact(3)) {
            px[0] = rgb[0];
            px[1] = rgb[1];
            px[2] = rgb[2];
            px[3] = 255;
        }
    }
    Ok(out)
}

// Reserve contrast for disclosure and lower third only. Keep the subject clear.
fn build_veil(geom: &Geometry, palette: &Palette) -> Result<Pixmap> {
    let w = geom.wf;
    let h = geom.hf;
    let mut veil = Pixmap::new(geom.w, geom.h)
        .ok_or_else(|| FrameError::Validation("无法分配背景遮罩缓冲区".into()))?;
    let veil_rgb = palette.veil;
    let full = Rect::from_xywh(0.0, 0.0, w, h)
        .ok_or_else(|| FrameError::Validation("无效的画布尺寸".into()))?;
    let stops = vec![
        (0., veil_rgb.alpha(0.66)),
        (0.16, veil_rgb.alpha(0.72)),
        (0.29, veil_rgb.alpha(0.0)),
        (0.405, veil_rgb.alpha(0.0)),
        (0.49, veil_rgb.alpha(0.75)),
        (0.63, veil_rgb.alpha(0.72)),
        (1., veil_rgb.alpha(0.25)),
    ];
    if let Some(shader) = linear_shader(
        (0.0, 0.0),
        (0.0, h),
        stops.into_iter().map(|(p, c)| (p, c.color())).collect(),
    ) {
        let mut paint = tiny_skia::Paint::default();
        paint.shader = shader;
        veil.fill_rect(full, &paint, Transform::identity(), None);
    }
    Ok(veil)
}

struct SceneRender {
    spoken: bool,
    mascot: Option<mascot::PresenterScene>,
    index: usize,
    start: u64,
    end: u64,
    stage_top: f32,
    stage_bottom: f32,
    palette: Palette,
    stage: FocusStage,
    backdrop: Backdrop,
    orbs: Option<SceneOrbs>,
    demo: Option<DemoShot>,
    credit: Option<String>,
    beat_times: Vec<f32>,
    /// Director's notes (stage objects, speaker) for presenter scenes.
    directing: Option<frameflow_core::models::SceneDirection>,
    headline: String,
    chapters: Vec<frameflow_core::models::TimedChapter>,
}

struct Pill {
    spoken: Option<TextBlock>,
    block: TextBlock,
    pad_y: f32,
    w: f32,
    h: f32,
    top: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StageKind {
    Hook,
    Steps,
    StepFollow,
    Compare,
    Number,
    Checklist,
    Quote,
    Diagram,
    Spotlight,
    Demo,
}

impl StageKind {
    fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "hook" => Some(Self::Hook),
            "steps" => Some(Self::Steps),
            "step_follow" => Some(Self::StepFollow),
            "compare" => Some(Self::Compare),
            "number" => Some(Self::Number),
            "checklist" => Some(Self::Checklist),
            "quote" => Some(Self::Quote),
            "diagram" => Some(Self::Diagram),
            "spotlight" => Some(Self::Spotlight),
            "demo" | "screenshot" | "screen" | "ui" | "screen_demo" | "b_roll" | "broll"
            | "footage" => Some(Self::Demo),
            _ => None,
        }
    }

    /// Scripts created before visual direction existed still get varied,
    /// content-aware motion instead of a full-page static card.
    fn auto(index: usize, total: usize) -> Self {
        if index == 0 {
            Self::Hook
        } else if total > 1 && index + 1 == total {
            Self::Quote
        } else {
            match (index.saturating_sub(1)) % 4 {
                0 => Self::Steps,
                1 => Self::Compare,
                2 => Self::Diagram,
                _ => Self::Checklist,
            }
        }
    }
}

pub(crate) struct VideoRenderer {
    geom: Geometry,
    fps: u32,
    total_frames: u64,
    engine: TextEngine,
    scenes: Vec<SceneRender>,
    subtitles: Vec<SubtitleCue>,
    pills: Vec<Option<Pill>>,
    /// Per-frame mouth openness from the real narration PCM. Empty without
    /// the presenter.
    mouth: Vec<mascot::MouthShape>,
}

fn ease_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

fn clamp01(v: f32) -> f32 {
    v.clamp(0.0, 1.0)
}

pub(crate) fn total_frames(duration_sec: f64, fps: u32) -> Result<u64> {
    if fps == 0 || fps > 240 {
        return Err(FrameError::Validation(format!(
            "帧率 {fps} 无效（应为 1–240）"
        )));
    }
    if !duration_sec.is_finite() || duration_sec <= 0.0 {
        return Err(FrameError::Validation(format!(
            "时间轴总时长 {duration_sec} 无效"
        )));
    }
    let frames = (duration_sec * fps as f64).round();
    if !frames.is_finite() || frames < 1.0 {
        return Err(FrameError::Validation(format!(
            "时间轴总时长 {duration_sec} 秒不足一帧"
        )));
    }
    Ok(frames as u64)
}

/// Convert scene end times into cumulative frame boundaries. The last scene
/// always owns every remaining frame so audio, video and subtitles end on the
/// same timeline even after rounding.
pub(super) fn scene_ranges(scenes: &[TimedScene], fps: u32, total: u64) -> Result<Vec<(u64, u64)>> {
    let mut ranges = Vec::with_capacity(scenes.len());
    let mut prev: u64 = 0;
    for (i, scene) in scenes.iter().enumerate() {
        if !scene.end_sec.is_finite() {
            return Err(FrameError::Validation(format!(
                "分镜 {} 的结束时间无效",
                scene.id
            )));
        }
        let boundary = if i + 1 == scenes.len() {
            total
        } else {
            let rounded = (scene.end_sec * fps as f64).round();
            if rounded <= 0.0 {
                0
            } else {
                (rounded as u64).clamp(prev, total)
            }
        };
        ranges.push((prev, boundary));
        prev = boundary;
    }
    // If every earlier boundary collapsed to zero and the last scene got no
    // frames either (only possible for degenerate timelines), give the frames
    // to the first scene instead of producing an empty video.
    if total > 0 && ranges.iter().all(|(s, e)| s == e) {
        ranges[0] = (0, total);
    }
    Ok(ranges)
}

#[cfg(test)]
fn fit_shared_size(
    engine: &TextEngine,
    weight: Weight,
    tracking: f32,
    max_w: f32,
    max_lines: usize,
    base: f32,
    min: f32,
    texts: &[&str],
) -> f32 {
    let min = min.min(base).max(1.0);
    let mut size = base;
    loop {
        let fits = texts
            .iter()
            .all(|text| engine.wrap(text, weight, size, tracking, max_w).len() <= max_lines);
        if fits || size <= min + 0.001 {
            return size.max(min);
        }
        size = (size * 0.94).max(min);
    }
}

fn build_plate(geom: &Geometry, palette: &Palette, index: usize) -> Result<Pixmap> {
    let mut pix = Pixmap::new(geom.w, geom.h)
        .ok_or_else(|| FrameError::Validation("无法分配画面缓冲区".into()))?;
    paint_gradient_bg(&mut pix, palette);
    apply_grain(
        &mut pix,
        palette.grain_amp,
        0x51A7_0000 + index as u64 * 7919,
    );
    Ok(pix)
}

fn build_orbs(geom: &Geometry, palette: &Palette, index: usize) -> Option<SceneOrbs> {
    let seed = 0x0BADC0DE_u64 + index as u64 * 1013;
    let a = build_orb_sprite(
        geom.wf * 0.62,
        palette.orb_a_color,
        palette.orb_a_alpha,
        seed,
    )?;
    let b = build_orb_sprite(
        geom.wf * 0.55,
        palette.orb_b_color,
        palette.orb_b_alpha,
        seed ^ 0x55AA_55AA,
    )?;
    Some(SceneOrbs { a, b })
}

fn layout_pill(engine: &TextEngine, text: &str, geom: &Geometry) -> Option<Pill> {
    if text.trim().is_empty() {
        return None;
    }
    let pad_x = 40.0 * geom.u;
    let pad_y = 20.0 * geom.u;
    let max_w = (geom.content_w - 2.0 * pad_x).max(40.0 * geom.u);
    let base_px = 54.0 * geom.u;
    // Widescreen captions have more width; avoid dense three-line paragraphs.
    let wide = landscape(geom.w, geom.h);
    let max_lines = if wide { 2 } else { 3 };
    let base_px = ((geom.pill_max_h - 2.0 * pad_y) / max_lines as f32 / 1.34)
        .min(base_px)
        .max(1.0);
    let mut px = base_px;
    let min_px = if wide { 36.0 } else { 20.0 } * geom.u;
    loop {
        // A cue must remain verbatim. Preserve word/date boundaries and wrap
        // onto more lines rather than clipping its ending to an ellipsis.
        let lines = engine.wrap_cue(text, Weight::Bold, px, 0.0, max_w);
        let block = TextBlock {
            lines: lines
                .into_iter()
                .map(|text| Line {
                    width: engine.measure(&text, Weight::Bold, px, 0.0),
                    text,
                })
                .collect(),
            px,
            line_height: px * 1.34,
            tracking: 0.0,
            weight: Weight::Bold,
        };
        if block.is_empty() {
            return None;
        }
        let h = block.height() + 2.0 * pad_y;
        if block.lines.len() <= max_lines && h <= geom.pill_max_h && block.max_width() <= max_w + 0.01 {
            let w = (block.max_width() + 2.0 * pad_x).ceil().min(geom.content_w);
            return Some(Pill {
                spoken: None,
                pad_y,
                w,
                h,
                top: geom.pill_bottom - h,
                block,
            });
        }
        if px <= min_px + 0.001 {
            return None;
        }
        px = (px * 0.93).max(min_px);
    }
}

fn fitted_block(
    engine: &TextEngine,
    text: &str,
    weight: Weight,
    base_px: f32,
    min_px: f32,
    max_w: f32,
    line_ratio: f32,
    max_lines: usize,
) -> TextBlock {
    let min_px = min_px.min(base_px).max(1.0);
    let mut px = base_px.max(1.0);
    // Prefer an intact short phrase to a balanced split through a word.
    // Do not trade away more than 16% of the intended display size.
    if max_lines > 1 && !text.contains(['\n', '\r']) {
        let width = engine.measure(text, weight, px, 0.0);
        if width > max_w {
            let candidate = px * max_w / width * 0.995;
            if candidate >= min_px.max(px * 0.84) {
                let single = engine.layout(text, weight, candidate, 0., max_w, line_ratio);
                if single.lines.len() == 1 && single.max_width() <= max_w {
                    return single;
                }
            }
        }
    }
    loop {
        let block = engine.layout(text, weight, px, 0.0, max_w, line_ratio);
        if block.lines.len() <= max_lines {
            return block;
        }
        if px <= min_px + 0.01 {
            return block;
        }
        px = (px * 0.92).max(min_px);
    }
}

fn spoken_block(engine: &TextEngine, geom: &Geometry, text: &str) -> Result<TextBlock> {
    let height = slots(geom.w, geom.h).titles.bottom * geom.hf / 100. - geom.headline_top;
    let width = geom.content_w * 0.95;
    let min = 38. * geom.u;
    let mut px = 98. * geom.u;
    loop {
        let block = engine.layout(text, Weight::Bold, px, 0., width, 1.34);
        if !block.is_empty() && block.height() <= height && block.max_width() <= width + 0.01 {
            let split_pair = block.lines.windows(2).any(|pair| {
                let boundary = (pair[0].text.chars().last(), pair[1].text.chars().next());
                matches!(boundary, (Some('是'), Some('否')) | (Some('有'), Some('没'))
                    | (Some('可'), Some('以')) | (Some('因'), Some('为'))
                    | (Some('如'), Some('果')) | (Some('所'), Some('以')))
            });
            if split_pair && px > 78. * geom.u {
                px *= 0.94;
                continue;
            }
            return Ok(block);
        }
        if px <= min { return Err(FrameError::Validation("口播字幕过长，请拆分后制作。".into())); }
        px = (px * 0.94).max(min);
    }
}

fn clause_parts(text: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let flush = |current: &mut String, parts: &mut Vec<String>| {
        let cleaned = current
            .trim_matches(|c: char| {
                c.is_whitespace() || "，,。；;：:！!？?、|｜/—…·•'-—".contains(c)
            })
            .trim();
        if !cleaned.is_empty() {
            parts.push(cleaned.to_string());
        }
        current.clear();
    };
    for ch in text.chars() {
        if matches!(
            ch,
            '，' | ','
                | '。'
                | '；'
                | ';'
                | '：'
                | ':'
                | '！'
                | '!'
                | '？'
                | '?'
                | '、'
                | '|'
                | '｜'
                | '—'
        ) {
            flush(&mut current, &mut parts);
        } else if ch == '\n' || ch == '\r' {
            flush(&mut current, &mut parts);
        } else if !ch.is_control() {
            current.push(ch);
        }
    }
    flush(&mut current, &mut parts);
    parts
}

// For two events sharing a cue, estimate the pause by character position.
// Do not use a substring inside a word as a timing boundary.
fn clause_time(cue: &SubtitleCue, text: &str) -> Option<f64> {
    let (before, _) = cue.text.split_once(text)?;
    let duration = cue.end_sec - cue.start_sec;
    if !cue.start_sec.is_finite() || !duration.is_finite() || duration <= 0. || text.is_empty() {
        return None;
    }
    if !before.trim().is_empty() && !before.trim_end().ends_with(['，','。','；','！','？',',',';']) {
        return None;
    }
    Some(cue.start_sec + duration * before.chars().count() as f64 / cue.text.chars().count() as f64)
}

fn cue_beats(
    stage: &FocusStage,
    cues: &[SubtitleCue],
    id: &str,
    start: f64,
    duration: f64,
) -> Vec<f32> {
    if stage.points.len() < 2 || duration <= 0.0 {
        return Vec::new();
    }
    let mut beats = vec![0.0];
    for point in stage.points.iter().skip(1) {
        let Some(cue) = cues
            .iter()
            .find(|c| c.scene_id == id && c.text.contains(&point.raw))
        else {
            // No matching subtitle is common for offline drafts. Keep the
            // focus moving with a deliberate front-loaded rhythm instead of
            // leaving a long, evenly static dwell on the first point.
            return fallback_beats(stage.points.len());
        };
        let anchor = if matches!(stage.kind, StageKind::Hook | StageKind::Spotlight) && stage.points.len() == 3 {
            clause_time(cue, &point.raw).unwrap_or(cue.start_sec)
        } else { cue.start_sec };
        let t = ((anchor - start) / duration) as f32;
        if !t.is_finite() { return fallback_beats(stage.points.len()); }
        if t <= beats[beats.len() - 1] + 0.04 || t >= 0.96 {
            return fallback_beats(stage.points.len());
        }
        beats.push(t);
    }
    beats.push(1.0);
    beats
}

fn fallback_beats(count: usize) -> Vec<f32> {
    match count {
        0 | 1 => Vec::new(),
        2 => vec![0.0, 0.42, 1.0],
        3 => vec![0.0, 0.34, 0.68, 1.0],
        n => (0..=n)
            .map(|i| {
                let p = i as f32 / n as f32;
                // Reveal early points sooner, then leave a short readable
                // hold for the final claim.
                (p * 0.82 + p * p * 0.18).clamp(0.0, 1.0)
            })
            .collect(),
    }
}

fn beat_clock(progress: f32, beats: &[f32]) -> f32 {
    for (i, pair) in beats.windows(2).enumerate() {
        if progress <= pair[1] {
            return (i as f32 + (progress - pair[0]) / (pair[1] - pair[0]))
                / (beats.len() - 1) as f32;
        }
    }
    progress
}

#[cfg(test)]
mod pacing_tests {
    use super::*;

    #[test]
    fn clause_estimate_respects_punctuation_and_bad_times() {
        let mut cue = SubtitleCue { scene_id: "S1".into(), start_sec: 3., end_sec: 9., text: "天亮，船到。".into() };
        assert_eq!(clause_time(&cue, "船到"), Some(6.));
        assert_eq!(clause_time(&cue, "到"), None);
        cue.end_sec = f64::NAN;
        assert_eq!(clause_time(&cue, "船到"), None);
    }

    #[test]
    fn fallback_beats_front_load_focus_changes() {
        assert_eq!(fallback_beats(2), vec![0.0, 0.42, 1.0]);
        assert_eq!(fallback_beats(3), vec![0.0, 0.34, 0.68, 1.0]);
        let beats = fallback_beats(4);
        assert_eq!(beats.first(), Some(&0.0));
        assert_eq!(beats.last(), Some(&1.0));
        assert!(beats[1] < 0.25, "first focus should arrive promptly");
        assert!(beats.windows(2).all(|w| w[1] > w[0]));
    }

    #[test]
    fn beat_clock_holds_final_claim_without_stalling_first() {
        let beats = fallback_beats(3);
        let active = |p| (beat_clock(p, &beats) * 3.).floor() as usize;
        assert_eq!(active(0.33), 0);
        assert_eq!(active(0.34), 1);
        assert_eq!(active(0.68), 2);
        assert_eq!(active(0.9), 2);
    }
}

pub(crate) fn prepare_video(job: &RenderVideoJob<'_>) -> Result<VideoRenderer> {
    let style = &job.project.style;
    let (w, h, fps) = (style.width, style.height, style.fps);
    if w == 0 || h == 0 {
        return Err(FrameError::Validation(format!("项目画布尺寸 {w}×{h} 无效")));
    }
    if w % 2 != 0 || h % 2 != 0 {
        return Err(FrameError::Validation(format!(
            "H.264 yuv420p 需要偶数宽高，当前为 {w}×{h}；请把 style.width/height 调整为偶数。"
        )));
    }
    if w > 4096 || h > 4096 {
        return Err(FrameError::Validation(format!(
            "项目画布 {w}×{h} 过大（每边最多 4096）"
        )));
    }
    let geom = Geometry::new(w, h)
        .ok_or_else(|| FrameError::Validation(format!("无效的项目画布 {w}×{h}")))?;
    let total = total_frames(job.timeline.duration_sec, fps)?;
    let scenes_in = &job.timeline.scenes;
    if scenes_in.is_empty() {
        return Err(FrameError::Validation(
            "时间轴没有分镜，无法渲染视频。".into(),
        ));
    }
    let ranges = scene_ranges(scenes_in, fps, total)?;
    let engine = TextEngine::load(job.video)?;
    let presenter = job.project.creative.as_ref().and_then(|b| b.presenter);
    let needs_mascot = presenter == Some(PresenterKind::Mascot)
        && scenes_in.iter().any(|scene| scene.visual_asset.is_none());
    let mouth = if needs_mascot {
        let visemes = job
            .voice_wav
            .parent()
            .map(|dir| dir.join("visemes.json"))
            .unwrap_or_default();
        let envelope = mascot::mouth_track_with_visemes(job.voice_wav, &visemes, fps, total)?;
        if envelope.len() != total as usize {
            return Err(FrameError::External("角色口型轨道与视频帧数不一致。".into()));
        }
        envelope
    } else {
        Vec::new()
    };

    let theme = style.theme.as_str();
    let global_accent = style.accent.as_deref();
    let mut scenes: Vec<SceneRender> = Vec::with_capacity(scenes_in.len());
    for (index, timed) in scenes_in.iter().enumerate() {
        let scene_accent = timed.accent.as_deref().or(global_accent);
        let visual = timed
            .visual_asset
            .as_deref()
            .filter(|id| !id.trim().is_empty());
        let requested_kind = timed
            .visual_kind
            .as_deref()
            .and_then(StageKind::parse)
            .unwrap_or_else(|| StageKind::auto(index, scenes_in.len()));
        // `demo` is a framed evidence/UI shot inside the stage. It requires a
        // real image asset; without one it degrades to Spotlight instead of
        // pretending to show a screen that does not exist.
        let requested_kind = if requested_kind == StageKind::Demo && visual.is_none() {
            StageKind::Spotlight
        } else {
            requested_kind
        };
        let clip = visual.is_some_and(|id| job.clips.contains(id));
        let requested_kind = if clip { StageKind::Demo } else { requested_kind };
        let demo_present = requested_kind == StageKind::Demo;
        let palette = Palette::resolve(theme, scene_accent, visual.is_some() && !demo_present)
            .map_err(|err| match err {
                FrameError::Validation(message) => {
                    FrameError::Validation(format!("分镜 {}：{message}", timed.id))
                }
                other => other,
            })?;
        let mut visual_path: Option<PathBuf> = None;
        if let Some(asset_id) = visual {
            let path = job.assets.get(asset_id).ok_or_else(|| {
                FrameError::NotFound(format!(
                    "分镜 {}（{}）引用的图片素材 `{}` 未在 assets 映射中提供",
                    index + 1,
                    timed.id,
                    asset_id
                ))
            })?;
            if !path.is_file() {
                return Err(FrameError::NotFound(format!(
                    "分镜 {}（{}）引用的图片素材 `{}` 文件不存在：{}",
                    index + 1,
                    timed.id,
                    asset_id,
                    path.display()
                )));
            }
            visual_path = Some(path.clone());
        }
        let (backdrop, orbs) = match (visual, visual_path.as_deref(), demo_present) {
            _ if clip => (Backdrop::Footage, None),
            (Some(asset_id), Some(path), false) => {
                let image =
                    ImageBackdrop::load(path, &geom, &palette, index).map_err(|err| match err {
                        FrameError::External(message) => FrameError::External(format!(
                            "分镜 {} 的背景素材 `{}`：{message}",
                            timed.id, asset_id
                        )),
                        other => other,
                    })?;
                (Backdrop::Image(image), None)
            }
            _ => {
                let plate = build_plate(&geom, &palette, index)?;
                let orbs = build_orbs(&geom, &palette, index);
                (Backdrop::Plate(plate), orbs)
            }
        };

        let stage_top = geom.headline_top;
        let stage_bottom = slots(geom.w, geom.h).titles.bottom * geom.hf / 100.;
        let stage = prepare_focus_stage(&engine, requested_kind, timed, &geom)?;
        let mascot = if presenter == Some(PresenterKind::Mascot) && visual.is_none() && !clip {
            let texts: Vec<String> = stage.points.iter().map(|p| p.raw.clone()).collect();
            Some(mascot::prepare(&engine, &geom, &texts, requested_kind, index)?)
        } else {
            None
        };
        let demo = if demo_present && !clip {
            let path = visual_path.as_deref().ok_or_else(|| {
                FrameError::NotFound(format!("分镜 {} 的 demo 画面缺少图片素材", timed.id))
            })?;
            Some(DemoShot::load(
                path,
                geom.content_w.floor() as u32,
                (stage_bottom - geom.rule_y - 36.0 * geom.u).floor() as u32,
            )?)
        } else {
            None
        };
        scenes.push(SceneRender {
            mascot,
            spoken: visual.is_none() && timed.visual_kind.as_deref() == Some("spoken"),
            beat_times: cue_beats(
                &stage,
                &job.timeline.subtitles,
                &timed.id,
                timed.start_sec,
                timed.duration_sec,
            ),
            index,
            start: ranges[index].0,
            end: ranges[index].1,
            stage_top,
            stage_bottom,
            palette,
            stage,
            backdrop,
            orbs,
            demo,
            credit: visual.and_then(|id| job.asset_credits.get(id)).cloned(),
            directing: timed.directing.clone(),
            headline: timed.headline.clone(),
            chapters: job.timeline.chapters.clone(),
        });
    }

    let subtitles = job.timeline.subtitles.clone();
    let pills = subtitles
        .iter()
        .map(|cue| {
            let mut pill = layout_pill(&engine, &cue.text, &geom);
            // A clip can hand off to spoken text mid-cue, and split shots
            // have new IDs. Use the rendered frame interval, not the source ID.
            if scenes.iter().any(|r| r.spoken && (r.start as f64) < cue.end_sec * fps as f64
                && (r.end as f64) > cue.start_sec * fps as f64) {
                if let Some(p) = &mut pill { p.spoken = Some(spoken_block(&engine, &geom, &cue.text)?); }
            }
            if !cue.text.trim().is_empty() && pill.is_none() {
                return Err(FrameError::Validation(format!(
                    "分镜 {} 的字幕超出抖音安全区，请拆分过长的口播句。",
                    cue.scene_id
                )));
            }
            Ok(pill)
        })
        .collect::<Result<Vec<_>>>()?;

    Ok(VideoRenderer {
        geom,
        fps,
        total_frames: total,
        engine,
        scenes,
        subtitles,
        pills,
        mouth,
    })
}

/// Soft scene-change cues for presenter projects, synthesized without
/// external samples. Presentation only; narration PCM is never rewritten.
pub(crate) fn mascot_sfx_pcm(timeline: &Timeline, duration_secs: f64, internal_cues: &[f64]) -> Vec<u8> {
    mascot::sfx_pcm(timeline, duration_secs, internal_cues)
}

/// Warm illustrated key art for presenter covers. Text layout stays in the
/// cover module; this only paints the world and the original waving host.
pub(crate) fn paint_mascot_cover(canvas: &mut Pixmap) {
    if let Some(geom) = Geometry::new(canvas.width(), canvas.height()) {
        mascot::paint_cover(canvas, &geom);
    }
}

// ---------------------------------------------------------------------------
// Per-frame painting
// ---------------------------------------------------------------------------

// tiny-skia pixels are premultiplied. Convert only the transparent footage
// plane at the pipe boundary, after all glyphs and outlines are composited.
fn straight_alpha(bytes: &mut [u8]) {
    for pixel in bytes.chunks_exact_mut(4) {
        let a = u32::from(pixel[3]);
        if a == 0 || a == 255 { continue; }
        for channel in &mut pixel[..3] {
            *channel = ((u32::from(*channel) * 255 + a / 2) / a).min(255) as u8;
        }
    }
}

impl VideoRenderer {
    pub fn total_frames(&self) -> u64 {
        self.total_frames
    }

    /// Times (seconds from video start) of visual-point changes inside the
    /// presenter's shots, excluding each scene's first point. The engine uses
    /// these for soft audio ticks aligned with the character's beat reaction.
    pub fn mascot_beat_cues(&self) -> Vec<f64> {
        let mut cues = Vec::new();
        for scene in &self.scenes {
            if scene.mascot.is_none() {
                continue;
            }
            let from = scene.start as f64 / self.fps as f64;
            let to = scene.end as f64 / self.fps as f64;
            for beat in scene.beat_times.iter().skip(1) {
                if *beat > 0.0 && *beat < 0.995 {
                    let at = from + (to - from) * f64::from(*beat);
                    if at.is_finite() {
                        cues.push(at);
                    }
                }
            }
        }
        cues.sort_by(|a, b| a.total_cmp(b));
        cues.dedup_by(|a, b| (*a - *b).abs() < 0.025);
        cues
    }

    pub fn render_frame(&mut self, frame: u64, canvas: &mut Pixmap) {
        let Self {
            geom,
            fps,
            total_frames: _,
            engine,
            scenes,
            subtitles,
            pills,
            mouth,
        } = self;
        let time = frame as f64 / *fps as f64;
        let idx = scenes
            .iter()
            .position(|scene| frame >= scene.start && frame < scene.end)
            .unwrap_or(scenes.len() - 1);
        let scene = &scenes[idx];
        let local = (frame.saturating_sub(scene.start)) as f32 / *fps as f32;
        let duration = ((scene.end.saturating_sub(scene.start)) as f32 / *fps as f32).max(0.001);
        let pill = active_pill(subtitles, pills, time);
        let open = mouth.get(frame as usize).copied().unwrap_or_default();
        draw_scene(
            geom,
            engine,
            scene,
            time as f32,
            local,
            duration,
            pill,
            open,
            canvas,
        );
        if matches!(scene.backdrop, Backdrop::Footage) {
            straight_alpha(canvas.data_mut());
        }
    }
}

fn active_pill<'a>(
    subtitles: &[SubtitleCue],
    pills: &'a [Option<Pill>],
    time: f64,
) -> Option<(&'a Pill, f32)> {
    let mut best: Option<usize> = None;
    for (i, cue) in subtitles.iter().enumerate() {
        if time + 1e-9 >= cue.start_sec && time < cue.end_sec - 1e-9 {
            if best
                .map(|j| cue.start_sec >= subtitles[j].start_sec)
                .unwrap_or(true)
            {
                best = Some(i);
            }
        }
    }
    let i = best?;
    let pill = pills.get(i)?.as_ref()?;
    let cue = &subtitles[i];
    Some((pill, ((time - cue.start_sec) / (cue.end_sec - cue.start_sec)) as f32))
}

#[allow(clippy::too_many_arguments)]
fn draw_scene(
    geom: &Geometry,
    engine: &mut TextEngine,
    scene: &SceneRender,
    time: f32,
    local_t: f32,
    duration: f32,
    pill: Option<(&Pill, f32)>,
    mouth: mascot::MouthShape,
    canvas: &mut Pixmap,
) {
    let w = geom.wf;
    let h = geom.hf;
    let u = geom.u;
    let p = &scene.palette;
    let t = clamp01(local_t / duration);

    if let Some(presenter) = &scene.mascot {
        mascot::draw(
            geom, engine, scene, presenter, time, local_t, duration, pill, mouth, canvas,
        );
        draw_chapter_bar(engine, geom, scene, time as f64, canvas);
        return;
    }

    // 1. Background plate or panned image.
    match &scene.backdrop {
        Backdrop::Footage => {
            // The encoder places this transparent caption layer over the clip.
            canvas.data_mut().fill(0);
            let disclosure_px = 28. * u;
            let disclosure_x = geom.margin + geom.content_w
                - engine.measure("AI 辅助生成", Weight::Regular, disclosure_px, 0.);
            let mut label = |text: &str, x: f32, baseline: f32, px: f32, weight, opacity: f32| {
                let r = (px * 0.05).max(1.);
                for (dx, dy) in [(-r,0.),(r,0.),(0.,-r),(0.,r),(-r,r),(r,r),(-r,-r),(r,-r)] {
                    engine.draw_line(canvas,text,weight,px,x+dx,baseline+dy,crate::color::Rgb::BLACK,0.,0.84*opacity);
                }
                engine.draw_line(canvas,text,weight,px,x,baseline,crate::color::Rgb::WHITE,0.,opacity);
            };
            if let Some(credit) = scene.credit.as_deref() {
                let credit_px = 23.0 * u;
                label(credit, geom.margin + 4.0 * u, geom.disclosure_top + credit_px, credit_px, Weight::Regular, 0.94);
            }
            if time < 3. {
                label("AI 辅助生成",disclosure_x,geom.disclosure_top + disclosure_px,disclosure_px,Weight::Regular,((3.-time)*4.).min(1.));
            }
            if let Some((caption, _)) = pill {
                let block = &caption.block;
                for (i,line) in block.lines.iter().enumerate() {
                    let left = geom.margin + (geom.content_w - line.width)*0.5;
                    let baseline = caption.top + caption.pad_y + block.px * crate::text::BASELINE_RATIO + i as f32 * block.line_height;
                    label(&line.text,left,baseline,block.px,block.weight,1.);
                }
            }
            draw_chapter_bar(engine, geom, scene, time as f64, canvas);
            return;
        }
        Backdrop::Plate(plate) => {
            if canvas.data().len() == plate.data().len() {
                canvas.data_mut().copy_from_slice(plate.data());
            }
        }
        Backdrop::Image(image) => image.copy_base(canvas, t, geom),
    }

    // 2. Dynamic decoration (generated backgrounds only).
    if matches!(scene.backdrop, Backdrop::Plate(_)) {
        if let Some(orbs) = &scene.orbs {
            let phase = scene.index as f32 * 1.31;
            let ax = w * 0.86 + w * 0.06 * ((phase * 0.7 + time * 0.26).sin());
            let ay = h * 0.265 + h * 0.045 * ((phase * 0.4 + time * 0.21 + 1.1).cos());
            blit_orb(canvas, &orbs.a, ax, ay);
            let bx = w * 0.05 + w * 0.065 * ((phase + 0.8 + time * 0.19).sin());
            let by = h * 0.62 + h * 0.045 * ((phase * 0.8 + time * 0.17).cos());
            blit_orb(canvas, &orbs.b, bx, by);
        }
    }

    // Disclose AI assistance at the opening, without a persistent product header.
    if time < 3.0 {
        let px = 28. * u;
        let text = "AI 辅助生成";
        let x = geom.margin + geom.content_w - engine.measure(text, Weight::Regular, px, 0.);
        engine.draw_line(canvas, text, Weight::Regular, px, x, geom.disclosure_top + px,
            p.fg_muted, 0., ((3.0 - time) * 4.).min(1.));
    }
    if scene.spoken {
        // One caption layer only. Estimate line timing within the actual cue;
        // keep every line visible rather than pretending to know word times.
        if let Some((caption, progress)) = pill {
            let block = caption.spoken.as_ref().unwrap_or(&caption.block);
            let top = (scene.stage_top + scene.stage_bottom - block.height()) * 0.5;
            let total: usize = block.lines.iter().map(|l| l.text.chars().count()).sum();
            let position = progress * total as f32;
            let mut offset = 0;
            for (i, line) in block.lines.iter().enumerate() {
                let len = line.text.chars().count().max(1);
                let phase = (position - offset as f32) / len as f32;
                let active = (0.0..1.0).contains(&phase);
                let x = geom.margin + (geom.content_w - line.width) * 0.5;
                let baseline = top + i as f32 * block.line_height + block.px * crate::text::BASELINE_RATIO;
                engine.draw_line(canvas, &line.text, block.weight, block.px, x, baseline,
                    if active { p.accent_text } else { p.fg }, block.tracking, if active { 1. } else { 0.78 });
                if active {
                    fill_rect_rgba(canvas, x, baseline + block.px * 0.18,
                        line.width * phase, block.px * 0.065, p.accent_text.rgba(210));
                }
                offset += len;
            }
        }
        return;
    }
    draw_focus_stage(
        engine,
        geom,
        scene,
        beat_clock(t, &scene.beat_times),
        canvas,
    );
    // Provenance stays visible for real external media: a small credit on
    // contained demo shots (image assets with license+source), under the
    // caption layer and outside the subtitle pill. Generated plates and
    // mascot shots carry no source_url and therefore stay untouched.
    if scene.demo.is_some() {
        if let Some(credit) = scene.credit.as_deref() {
            let credit_px = 21.0 * geom.u;
            engine.draw_line(
                canvas,
                credit,
                Weight::Regular,
                credit_px,
                geom.margin + 2.0 * geom.u,
                geom.disclosure_top + credit_px + 2.0 * geom.u,
                p.fg_muted,
                0.0,
                0.92,
            );
        }
    }
    draw_chapter_bar(engine, geom, scene, time as f64, canvas);
    // Stable captions: no fade through black at cue boundaries, no excursion
    // below the reserved feed rectangle, including the first and last frames.
    if let Some(pill) = pill {
        draw_caption_pill(engine, geom, scene, pill, canvas);
    }
}

/// Chapter progress along the top edge: finished chapters are dim, the
/// active one fills with the accent colour as its narration plays, and its
/// short title stays readable. Nothing is drawn without a chapter outline.
fn draw_chapter_bar(
    engine: &mut TextEngine,
    geom: &Geometry,
    scene: &SceneRender,
    time: f64,
    canvas: &mut Pixmap,
) {
    let chapters = &scene.chapters;
    if chapters.is_empty() {
        return;
    }
    let p = &scene.palette;
    let u = geom.u;
    let (top, bottom) = (geom.disclosure_top, geom.rule_y);
    let height = (bottom - top).max(6.0);
    let gap = 5.0 * u;
    let seg = (geom.content_w - gap * (chapters.len() - 1) as f32) / chapters.len() as f32;
    let px = (height * 0.56).min(30.0 * u);
    let active = chapters
        .iter()
        .rposition(|chapter| time + 1e-9 >= chapter.start_sec)
        .unwrap_or(0);
    for (index, chapter) in chapters.iter().enumerate() {
        let x = geom.margin + index as f32 * (seg + gap);
        let radius = height * 0.22;
        let is_active = index == active;
        fill_round_rect(
            canvas,
            x,
            top,
            seg,
            height,
            radius,
            if is_active { p.fg.rgba(238) } else if index < active { p.fg_muted.rgba(170) } else { p.fg_muted.rgba(64) },
        );
        let done = if is_active {
            ((time - chapter.start_sec) / (chapter.end_sec - chapter.start_sec).max(0.001)) as f32
        } else if index < active {
            1.0
        } else {
            0.0
        }
        .clamp(0.0, 1.0);
        // A thin accent rail along the bottom shows progress inside the pill.
        let rail = (height * 0.14).max(2.0);
        fill_rect_rgba(canvas, x + radius, top + height - rail - radius * 0.5, seg - radius * 2.0, rail, p.accent.rgba(70));
        if done > 0.0 {
            fill_rect_rgba(
                canvas,
                x + radius,
                top + height - rail - radius * 0.5,
                ((seg - radius * 2.0) * done).max(2.0),
                rail,
                p.accent.rgba(255),
            );
        }
        if is_active {
            let title: String = chapter.title.chars().take(6).collect();
            let tw = engine.measure(&title, Weight::Bold, px, 0.0);
            if tw + 16.0 * u <= seg {
                engine.draw_line(
                    canvas,
                    &title,
                    Weight::Bold,
                    px,
                    x + (seg - tw) * 0.5,
                    top + (height - px) * 0.5 + px * crate::text::BASELINE_RATIO,
                    p.bg_mid,
                    0.0,
                    1.0,
                );
            }
        }
    }
}

fn draw_caption_pill(
    engine: &mut TextEngine,
    geom: &Geometry,
    scene: &SceneRender,
    pill: (&Pill, f32),
    canvas: &mut Pixmap,
) {
    let (pill, _) = pill;
    let center_x = geom.margin + geom.content_w * 0.5;
    fill_round_rect(
        canvas,
        center_x - pill.w * 0.5,
        pill.top,
        pill.w,
        pill.h,
        16.0 * geom.u,
        scene.palette.card,
    );
    engine.draw_block(
        canvas,
        &pill.block,
        0.0,
        pill.top + pill.pad_y,
        scene.palette.on_card,
        1.0,
        Some(center_x),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use frameflow_core::config::VideoConfig;

    #[test]
    fn feed_slots_hold_long_titles_and_subtitles_at_multiple_resolutions() {
        let engine = TextEngine::load(&VideoConfig::default()).unwrap();
        for (w, h) in [(360, 640), (720, 1280), (1080, 1920), (1080, 2340), (1280, 720), (1920, 1080)] {
            let geom = Geometry::new(w, h).unwrap();
            let u = geom.u;
            let feed = slots(w, h);
            let left = geom.wf * feed.safe.left / 100.;
            let right = geom.wf * feed.safe.right / 100.;
            assert!(geom.disclosure_top >= geom.hf * feed.safe.top / 100.);
            assert!(geom.margin >= left && geom.margin + geom.content_w <= right);

            let headline = "主".repeat(24);
            let sub = "副".repeat(48);
            let sub_w = geom.content_w - 26.0 * u;
            let headline_px = fit_shared_size(
                &engine,
                Weight::Bold,
                0.,
                geom.content_w,
                2,
                112. * u,
                42. * u,
                &[&headline],
            );
            let sub_px = fit_shared_size(
                &engine,
                Weight::Regular,
                0.,
                sub_w,
                2,
                50. * u,
                34. * u,
                &[&sub],
            );
            let title = engine.layout(
                &headline,
                Weight::Bold,
                headline_px,
                0.,
                geom.content_w,
                1.22,
            );
            assert!(title.lines.len() <= 2);
            let subtitle = engine.layout(&sub, Weight::Regular, sub_px, 0., sub_w, 1.46);
            assert!(
                title.max_width() <= geom.content_w + 0.01 && subtitle.max_width() <= sub_w + 0.01
            );
            let animated_bottom =
                geom.headline_top + title.height() + 49. * u + subtitle.height() + 18. * u;
            let pip_y = (feed.titles.bottom + 1.5) * geom.hf / 100.;
            assert!(animated_bottom < pip_y);

            for text in ["字幕".repeat(9), "字幕".repeat(18)] {
                let pill = layout_pill(&engine, &text, &geom).unwrap();
                let x = (geom.margin + (geom.content_w - pill.w) * 0.5).round();
                assert!(x >= left && x + pill.w <= right);
                assert!(pill.top > pip_y + 7.0 * u);
                assert!(pill.top >= geom.hf * feed.subtitles.top / 100. - 0.01);
                assert!(pill.top + pill.h <= geom.hf * feed.subtitles.bottom / 100. + 0.01);
                assert!(
                    pill.block.lines.len() <= 3,
                    "captions may use up to three lines"
                );
                assert_eq!(
                    pill.block
                        .lines
                        .iter()
                        .map(|l| l.text.as_str())
                        .collect::<String>(),
                    text
                );
            }
            // Extra text beyond the safe slot is rejected rather than clipped.
            assert!(layout_pill(&engine, &"长".repeat(200), &geom).is_none());
            let date = engine.wrap_cue(
                "据IT之家2026年12月23日报道，Vercel平台出现了约9100个恶意技能。",
                Weight::Bold,
                44.0 * u,
                0.,
                geom.content_w - 80.0 * u,
            );
            assert_eq!(
                date.concat(),
                "据IT之家2026年12月23日报道，Vercel平台出现了约9100个恶意技能。"
            );
            assert!(
                date.iter().any(|l| l.contains("9100")),
                "a number must not be split across caption lines"
            );
        }
    }

    #[test]
    fn caption_alpha_keeps_transparency_and_restores_edge_colors() {
        let mut data = [0,0,0,0, 128,64,0,128, 40,120,210,255, 1,1,1,1];
        straight_alpha(&mut data);
        assert_eq!(data, [0,0,0,0, 255,128,0,128, 40,120,210,255, 255,255,255,1]);
    }

    #[test]
    fn spoken_lines_preserve_text_and_safe_area() {
        let engine = TextEngine::load(&VideoConfig::default()).unwrap();
        for (w,h) in [(360,640), (720,1280), (1280,720)] {
            let g = Geometry::new(w,h).unwrap();
            let cue = "先对焦，再核对曝光。拍摄时间是2026年12月。";
            let block = spoken_block(&engine, &g, cue).unwrap();
            assert_eq!(block.lines.iter().map(|line| line.text.as_str()).collect::<String>(), cue);
            assert!(block.max_width() <= g.content_w);
            assert!(g.headline_top + block.height() < g.pill_bottom - g.pill_max_h);
            let question = spoken_block(&engine, &g, "运动停止后，检查画面是否仍然清晰。").unwrap();
            assert!(question.lines.iter().any(|line| line.text.contains("是否")));
            let short = spoken_block(&engine, &g, "检查画面是否仍然清晰。").unwrap();
            assert!(short.lines.iter().any(|line| line.text.contains("是否")));
        }
    }

    #[test]
    fn short_display_phrases_fit_without_shrinking_long_lines_or_erasing_breaks() {
        let engine = TextEngine::load(&VideoConfig::default()).unwrap();
        for (w,h) in [(360,640), (720,1280), (1080,1920)] {
            let g = Geometry::new(w,h).unwrap();
            let width = g.content_w * 0.91;
            let base = 98. * g.u;
            let fit = |s| fitted_block(&engine, s, Weight::Bold, base, 22. * g.u, width, 1.18, 3);
            let short = fit("请借给忘带伞的人");
            assert_eq!(short.lines.len(), 1);
            assert!(short.px >= base * 0.84 && short.max_width() <= width);
            assert_eq!(fit("请借给\n忘带伞的人").lines.len(), 2);
            let long = fit("在窗口旁边等待下一班公交车");
            assert!(long.lines.len() > 1 && long.px >= base * 0.84);
        }
    }

    #[test]
    fn stage_direction_auto_varies_and_splits_safe_clauses() {
        assert_eq!(beat_clock(0.75, &[]), 0.75);
        assert_eq!(beat_clock(0.75, &[0.0, 0.75, 1.0]), 0.5);
        assert_eq!(StageKind::auto(0, 7), StageKind::Hook);
        assert_eq!(StageKind::auto(1, 7), StageKind::Steps);
        assert_eq!(StageKind::auto(2, 7), StageKind::Compare);
        assert_eq!(StageKind::auto(3, 7), StageKind::Diagram);
        assert_eq!(StageKind::auto(4, 7), StageKind::Checklist);
        assert_eq!(StageKind::auto(6, 7), StageKind::Quote);
        assert_eq!(
            StageKind::parse("stat"),
            None,
            "canonicalization happens before validation"
        );
        assert_eq!(StageKind::parse("demo"), Some(StageKind::Demo));
        assert_eq!(StageKind::parse("screenshot"), Some(StageKind::Demo));
        assert_eq!(StageKind::parse("b_roll"), Some(StageKind::Demo));
        let parts = clause_parts("AI 写的引用，点开却是 404？先别急着转发。");
        assert_eq!(parts[0], "AI 写的引用");
        assert!(parts.iter().any(|part| part.contains("404")));
        assert!(parts.iter().all(|part| part.chars().count() <= 18));
    }
}

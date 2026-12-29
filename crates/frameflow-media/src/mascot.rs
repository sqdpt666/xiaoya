//! Original, unbranded sprout host for the optional presenter mode.
//!
//! This is a procedural cartoon presenter, not a generative video model. The
//! mouth envelope is measured from the real narration WAV; gestures, blinking
//! and speech notes are deterministic functions of narration timing and frame
//! time. Footage and image scenes are never replaced by this stage.

use super::*;
use crate::color::{Rgb, Rgba};
use crate::gfx::{fill_circle, fill_rect_rgba, fill_round_rect, linear_shader, stroke_round_rect};
use crate::text::{TextBlock, TextEngine, Weight, BASELINE_RATIO};
use frameflow_core::models::{Timeline, TimedScene};
use std::path::Path as FsPath;
use tiny_skia::{
    FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, Shader, Stroke, Transform,
};
use std::f32::consts::PI;

#[path = "mascot/stage.rs"]
mod stage;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Gesture {
    Wave,
    Explain,
    Cheer,
    Focus,
    Warm,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Mood {
    Happy,
    Curious,
    Focused,
    Gentle,
}

/// Pastel stage temperatures. They change ambience between shots without
/// changing the host's identity or introducing new image assets.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Tone {
    Sunrise,
    Garden,
    Apricot,
    Berry,
}

#[derive(Clone, Copy)]
struct ToneColors {
    top: Rgb,
    bottom: Rgb,
    glow: Rgb,
    glow_alpha: f32,
    sun: Rgb,
    hill_a: Rgb,
    hill_b: Rgb,
}

pub(super) struct PresenterScene {
    pub(super) blocks: Vec<TextBlock>,
    pub(super) gesture: Gesture,
    pub(super) mood: Mood,
    pub(super) tone: Tone,
    /// Reserved height of the tallest bubble (including vertical padding), so
    /// the host can grow into the leftover space without touching the copy.
    pub(super) bubble_h: f32,
}

fn mood_for(kind: StageKind, index: usize) -> Mood {
    match kind {
        StageKind::Hook | StageKind::Number | StageKind::Compare => Mood::Happy,
        StageKind::Quote => Mood::Gentle,
        StageKind::Steps
        | StageKind::StepFollow
        | StageKind::Checklist
        | StageKind::Diagram
        | StageKind::Demo => Mood::Focused,
        StageKind::Spotlight if index % 2 == 0 => Mood::Curious,
        StageKind::Spotlight => Mood::Gentle,
    }
}

fn tone_for(kind: StageKind, index: usize) -> Tone {
    match kind {
        StageKind::Hook => Tone::Sunrise,
        StageKind::Compare | StageKind::Number => Tone::Apricot,
        StageKind::Quote => Tone::Berry,
        StageKind::Steps
        | StageKind::StepFollow
        | StageKind::Checklist
        | StageKind::Diagram
        | StageKind::Demo => Tone::Garden,
        StageKind::Spotlight if index % 2 == 0 => Tone::Garden,
        StageKind::Spotlight => Tone::Berry,
    }
}

fn tone_colors(tone: Tone) -> ToneColors {
    match tone {
        Tone::Sunrise => ToneColors {
            top: Rgb(255, 249, 234),
            bottom: Rgb(255, 228, 196),
            glow: Rgb(255, 224, 171),
            glow_alpha: 0.48,
            sun: Rgb(251, 204, 159),
            hill_a: Rgb(235, 225, 178),
            hill_b: Rgb(214, 218, 167),
        },
        Tone::Garden => ToneColors {
            top: Rgb(255, 248, 233),
            bottom: Rgb(255, 230, 202),
            glow: Rgb(211, 235, 213),
            glow_alpha: 0.58,
            sun: Rgb(251, 213, 169),
            hill_a: Rgb(209, 234, 208),
            hill_b: Rgb(184, 224, 190),
        },
        Tone::Apricot => ToneColors {
            top: Rgb(255, 243, 233),
            bottom: Rgb(255, 222, 205),
            glow: Rgb(255, 211, 190),
            glow_alpha: 0.54,
            sun: Rgb(249, 198, 170),
            hill_a: Rgb(242, 222, 192),
            hill_b: Rgb(221, 214, 176),
        },
        Tone::Berry => ToneColors {
            top: Rgb(255, 245, 243),
            bottom: Rgb(249, 224, 228),
            glow: Rgb(247, 209, 224),
            glow_alpha: 0.52,
            sun: Rgb(250, 204, 202),
            hill_a: Rgb(233, 223, 204),
            hill_b: Rgb(209, 217, 179),
        },
    }
}

/// Per-frame mouth pose derived from the narration WAV. `open` follows vocal
/// energy. `spread` follows zero-crossing rate in voiced frames: brighter,
/// higher-frequency vowels/sibilants make the mouth wider and slightly
/// shorter. This is an audio-driven approximation, not phoneme recognition.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct MouthShape {
    pub(super) open: f32,
    pub(super) spread: f32,
}

const CREAM: Rgb = Rgb(255, 240, 216);
const CREAM_LINE: Rgb = Rgb(133, 108, 82);
const BODY: Rgb = Rgb(160, 216, 180);
const BODY_LINE: Rgb = Rgb(72, 121, 99);
const BELLY: Rgb = Rgb(255, 250, 234);
const HAND: Rgb = Rgb(255, 233, 207);
const EYE: Rgb = Rgb(60, 44, 48);
const CHEEK: Rgb = Rgb(244, 157, 147);
const MOUTH: Rgb = Rgb(116, 65, 62);
const TONGUE: Rgb = Rgb(243, 151, 149);
const STEM: Rgb = Rgb(54, 122, 88);
const LEAF: Rgb = Rgb(92, 171, 111);
const LEAF_LIGHT: Rgb = Rgb(128, 200, 134);
const BUBBLE: Rgb = Rgb(255, 254, 246);
const BUBBLE_LINE: Rgb = Rgb(227, 201, 164);
const INK: Rgb = Rgb(38, 56, 48);
const MUTED_INK: Rgb = Rgb(116, 102, 86);

fn ellipse_path(cx: f32, cy: f32, rx: f32, ry: f32) -> Option<Path> {
    if !(rx > 0.0 && ry > 0.0) || !cx.is_finite() || !cy.is_finite() {
        return None;
    }
    const K: f32 = 0.552_284_8;
    let mut pb = PathBuilder::new();
    pb.move_to(cx + rx, cy);
    pb.cubic_to(cx + rx, cy + ry * K, cx + rx * K, cy + ry, cx, cy + ry);
    pb.cubic_to(cx - rx * K, cy + ry, cx - rx, cy + ry * K, cx - rx, cy);
    pb.cubic_to(cx - rx, cy - ry * K, cx - rx * K, cy - ry, cx, cy - ry);
    pb.cubic_to(cx + rx * K, cy - ry, cx + rx, cy - ry * K, cx + rx, cy);
    pb.close();
    pb.finish()
}

fn solid(color: Rgba) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.anti_alias = true;
    paint.shader = Shader::SolidColor(color.color());
    paint
}

fn fill_path_px(pix: &mut Pixmap, path: &Path, color: Rgba) {
    if color.3 == 0 {
        return;
    }
    pix.fill_path(
        path,
        &solid(color),
        FillRule::Winding,
        Transform::identity(),
        None,
    );
}

fn stroke_path_px(pix: &mut Pixmap, path: &Path, color: Rgba, width: f32) {
    if color.3 == 0 || width <= 0.0 {
        return;
    }
    let stroke = Stroke {
        width,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Stroke::default()
    };
    pix.stroke_path(
        path,
        &solid(color),
        &stroke,
        Transform::identity(),
        None,
    );
}

fn fill_ellipse_px(pix: &mut Pixmap, cx: f32, cy: f32, rx: f32, ry: f32, color: Rgba) {
    if let Some(path) = ellipse_path(cx, cy, rx, ry) {
        fill_path_px(pix, &path, color);
    }
}

fn stroke_ellipse_px(pix: &mut Pixmap, cx: f32, cy: f32, rx: f32, ry: f32, color: Rgba, width: f32) {
    if let Some(path) = ellipse_path(cx, cy, rx, ry) {
        stroke_path_px(pix, &path, color, width);
    }
}

fn quad_stroke(pix: &mut Pixmap, a: (f32, f32), c: (f32, f32), b: (f32, f32), color: Rgba, width: f32) {
    if let Some(mut pb) = Some(PathBuilder::new()) {
        pb.move_to(a.0, a.1);
        pb.quad_to(c.0, c.1, b.0, b.1);
        if let Some(path) = pb.finish() {
            stroke_path_px(pix, &path, color, width);
        }
    }
}

fn fill_leaf_abs(pix: &mut Pixmap, cx: f32, cy: f32, length: f32, angle: f32, color: Rgba) {
    let (sn, cs) = angle.sin_cos();
    let (dx, dy) = (cs * length * 0.5, sn * length * 0.5);
    let (nx, ny) = (-sn * length * 0.34, cs * length * 0.34);
    let mut pb = PathBuilder::new();
    pb.move_to(cx - dx, cy - dy);
    pb.quad_to(cx + nx, cy + ny, cx + dx, cy + dy);
    pb.quad_to(cx - nx, cy - ny, cx - dx, cy - dy);
    pb.close();
    if let Some(path) = pb.finish() {
        fill_path_px(pix, &path, color);
    }
}

fn paint_world(canvas: &mut Pixmap, geom: &Geometry, time: f32, tone: Tone) {
    let w = geom.wf;
    let h = geom.hf;
    let u = geom.u;
    let colors = tone_colors(tone);
    let top = colors.top;
    let bottom = colors.bottom;
    if let Some(shader) = linear_shader(
        (0.0, 0.0),
        (w * 0.35, h),
        vec![(0.0, top.color()), (1.0, bottom.color())],
    ) {
        if let Some(rect) = Rect::from_xywh(0.0, 0.0, w, h) {
            let mut paint = Paint::default();
            paint.shader = shader;
            canvas.fill_rect(rect, &paint, Transform::identity(), None);
        }
    }
    // Soft world: a warm sun, two rolling hills and a slow halo behind the host.
    fill_circle(
        canvas,
        w * 0.5 + (time * 0.23).sin() * 4.0 * u,
        h * 0.43 + (time * 0.31).cos() * 3.0 * u,
        w * 0.40,
        colors.glow.alpha(colors.glow_alpha),
    );
    fill_circle(canvas, w * 0.16, h * 0.115, w * 0.105, colors.sun.alpha(0.28));
    fill_ellipse_px(canvas, w * 0.20, h * 0.675, w * 0.52, h * 0.115, colors.hill_a.alpha(0.66));
    fill_ellipse_px(canvas, w * 0.88, h * 0.69, w * 0.48, h * 0.10, colors.hill_b.alpha(0.46));

    // A few drifting leaves keep the poster world alive without a persistent
    // template bar or logo. Positions are clear of the central copy and host.
    let spots = [
        (0.115, 0.235, 20.0, -0.55, Rgb(111, 166, 112), 0.0),
        (0.875, 0.260, 17.0, 0.75, Rgb(224, 172, 111), 1.2),
        (0.080, 0.485, 15.0, 0.95, Rgb(111, 166, 112), 2.1),
        (0.915, 0.545, 18.0, -0.85, Rgb(224, 148, 127), 2.9),
        (0.205, 0.125, 12.0, 0.35, Rgb(224, 172, 111), 3.6),
        (0.805, 0.120, 13.0, -0.35, Rgb(111, 166, 112), 4.4),
    ];
    for (fx, fy, size, angle, color, phase) in spots {
        let x = w * fx + (time * 0.32 + phase).sin() * w * 0.012;
        let y = h * fy + (time * 0.44 + phase * 1.7).sin() * h * 0.008;
        fill_leaf_abs(
            canvas,
            x,
            y,
            size * u,
            angle + (time * 0.38 + phase).sin() * 0.24,
            color.alpha(0.46),
        );
    }
}

struct Layout {
    wide: bool,
    char_cx: f32,
    base_y: f32,
    char_h: f32,
    bubble_left: f32,
    bubble_max_w: f32,
    bubble_top: f32,
    pad_x: f32,
    pad_y: f32,
}

fn layout_for(geom: &Geometry, pill: Option<&Pill>, reserved_bubble_h: Option<f32>) -> Layout {
    let u = geom.u;
    let wide = landscape(geom.w, geom.h);
    let pad_x = 34.0 * u;
    let pad_y = 24.0 * u;
    if wide {
        let bubble_left = geom.wf * 0.47;
        let bubble_max_w = (geom.margin + geom.content_w - bubble_left).max(260.0 * u);
        let caption_top = pill
            .map(|p| p.top)
            .unwrap_or(geom.pill_bottom - 70.0 * u);
        let base_y = (caption_top - 8.0 * u)
            .min(geom.hf * 0.80)
            .max(geom.hf * 0.58);
        let char_h = (geom.hf * 0.70)
            .min((base_y - geom.hf * 0.095).max(geom.hf * 0.46));
        Layout {
            wide,
            char_cx: geom.wf * 0.275,
            base_y,
            char_h,
            bubble_left,
            bubble_max_w,
            bubble_top: geom.hf * 0.23,
            pad_x,
            pad_y,
        }
    } else {
        let bubble_max_w = geom.content_w * 0.88;
        let bubble_left = geom.margin + (geom.content_w - bubble_max_w) * 0.5;
        let bubble_top = geom.rule_y + 10.0 * u;
        let caption_top = pill
            .map(|p| p.top)
            .unwrap_or(geom.pill_bottom - 82.0 * u);
        let base_y = (caption_top - 8.0 * u).max(geom.hf * 0.52);
        let reserve = reserved_bubble_h
            .unwrap_or(geom.hf * 0.095)
            .clamp(geom.hf * 0.08, geom.hf * 0.17);
        let top_limit = bubble_top + reserve + 8.0 * u;
        let char_h = (geom.hf * 0.35).min((base_y - top_limit).max(geom.hf * 0.18));
        Layout {
            wide,
            char_cx: geom.margin + geom.content_w * 0.5,
            base_y,
            char_h,
            bubble_left,
            bubble_max_w,
            bubble_top,
            pad_x,
            pad_y,
        }
    }
}

pub(super) fn prepare(
    engine: &TextEngine,
    geom: &Geometry,
    points: &[String],
    kind: StageKind,
    index: usize,
) -> Result<PresenterScene> {
    let layout = layout_for(geom, None, None);
    let max_text_w = (layout.bubble_max_w - 2.0 * layout.pad_x).max(80.0 * geom.u);
    let mut blocks = Vec::new();
    let source: Vec<&str> = if points.is_empty() {
        vec![""]
    } else {
        points.iter().map(String::as_str).collect()
    };
    for raw in source {
        let text = raw.trim();
        if text.is_empty() {
            continue;
        }
        let block = fitted_block(
            engine,
            text,
            Weight::Bold,
            54.0 * geom.u,
            32.0 * geom.u,
            max_text_w,
            1.28,
            3,
        );
        if block.lines.len() > 3
            || block.max_width() > max_text_w + 0.01
            || block.height() > geom.hf * 0.16
        {
            return Err(FrameError::Validation(format!(
                "角色讲解的重点文字过长，请精简为不超过三行：{text}"
            )));
        }
        blocks.push(block);
    }
    if blocks.is_empty() {
        blocks.push(TextBlock {
            lines: Vec::new(),
            px: 48.0 * geom.u,
            line_height: 60.0 * geom.u,
            tracking: 0.0,
            weight: Weight::Bold,
        });
    }
    let gesture = match kind {
        StageKind::Hook => Gesture::Wave,
        StageKind::Number => Gesture::Cheer,
        StageKind::Steps | StageKind::StepFollow | StageKind::Checklist | StageKind::Diagram => {
            Gesture::Explain
        }
        StageKind::Compare => Gesture::Cheer,
        StageKind::Quote => Gesture::Warm,
        StageKind::Spotlight if index % 2 == 1 => Gesture::Focus,
        StageKind::Spotlight => Gesture::Warm,
        StageKind::Demo => Gesture::Explain,
    };
    let bubble_h = blocks
        .iter()
        .map(TextBlock::height)
        .fold(0.0f32, f32::max)
        + 2.0 * layout.pad_y;
    Ok(PresenterScene {
        blocks,
        gesture,
        mood: mood_for(kind, index),
        tone: tone_for(kind, index),
        bubble_h,
    })
}

/// Compute the per-frame mouth track from the real voice. Silence returns
/// closed mouths; voiced frames additionally carry a brightness proxy for
/// mouth width. Nothing here changes the narration itself.
pub(super) fn mouth_track(path: &FsPath, fps: u32, total_frames: u64) -> Result<Vec<MouthShape>> {
    if fps == 0 || fps > 240 {
        return Err(FrameError::Validation(format!("角色口型帧率 {fps} 无效")));
    }
    let bytes = std::fs::read(path).map_err(|err| {
        FrameError::Io(std::io::Error::new(
            err.kind(),
            format!("无法读取旁白用于角色口型（{}）：{err}", path.display()),
        ))
    })?;
    let (data, channels, rate) = pcm16_wav(&bytes)?;
    Ok(mouth_track_from_pcm(data, channels, rate, fps, total_frames))
}

/// Mouth pose for Microsoft SAPI viseme IDs (0–21). Values only describe the
/// visual aperture and width; the IDs themselves come from the TTS engine's
/// VisemeReached events, not from our audio heuristics or a language model.
fn viseme_pose(viseme: i64) -> MouthShape {
    let (open, spread) = match viseme {
        1 => (0.62, 0.68),  // ae, ax, ah
        2 => (0.92, 0.78),  // aa
        3 => (0.78, 0.32),  // ao
        4 => (0.58, 0.82),  // ey, eh, uh
        5 => (0.42, 0.42),  // er
        6 => (0.26, 0.92),  // y, iy, ih, ix
        7 => (0.30, 0.06),  // w, uw
        8 => (0.66, 0.16),  // ow
        9 => (0.88, 0.55),  // aw
        10 => (0.58, 0.22), // oy
        11 => (0.84, 0.76), // ay
        12 => (0.40, 0.50), // h
        13 => (0.34, 0.34), // r
        14 => (0.42, 0.70), // l
        15 => (0.14, 0.92), // s, z
        16 => (0.22, 0.28), // sh, ch, jh, zh
        17 => (0.28, 0.62), // th, dh
        18 => (0.12, 0.66), // f, v
        19 => (0.24, 0.60), // d, t, n, th
        20 => (0.44, 0.34), // k, g, ng
        21 => (0.03, 0.08), // p, b, m (lips closed)
        _ => (0.0, 0.0),    // 0 / silence
    };
    MouthShape { open, spread }
}

fn viseme_mouth_track(path: &FsPath, fps: u32, total_frames: u64) -> Option<Vec<MouthShape>> {
    if fps == 0 || fps > 240 {
        return None;
    }
    let raw = std::fs::read_to_string(path).ok()?;
    let root: serde_json::Value =
        serde_json::from_str(raw.trim_start_matches('\u{feff}')).ok()?;
    let events = root.get("events")?.as_array()?;
    let mut spans: Vec<(f64, f64, MouthShape)> = Vec::new();
    for event in events {
        let Some(viseme) = event.get("viseme").and_then(serde_json::Value::as_i64) else { continue };
        let Some(start_ms) = event.get("start_ms").and_then(serde_json::Value::as_f64) else { continue };
        let Some(duration_ms) = event.get("duration_ms").and_then(serde_json::Value::as_f64) else { continue };
        if (0..=21).contains(&viseme) && start_ms.is_finite() && duration_ms.is_finite() && duration_ms > 0.0 {
            spans.push((start_ms, duration_ms, viseme_pose(viseme)));
        }
    }
    if spans.is_empty() {
        return None;
    }
    let mut out = Vec::with_capacity(total_frames as usize);
    let mut previous = MouthShape::default();
    for frame in 0..total_frames {
        let center_ms = (frame as f64 + 0.5) * 1000.0 / f64::from(fps);
        let mut target = MouthShape::default();
        let mut latest_start = f64::NEG_INFINITY;
        for (start_ms, duration_ms, shape) in &spans {
            if center_ms >= *start_ms
                && center_ms < *start_ms + *duration_ms
                && *start_ms >= latest_start
            {
                latest_start = *start_ms;
                target = *shape;
            }
        }
        // Follow engine poses quickly on opening, release a little slower, so
        // 24 fps still reads as speech without snapping between shapes.
        let alpha_open = if target.open > previous.open { 0.82 } else { 0.58 };
        let next_open = previous.open + (target.open - previous.open) * alpha_open;
        let alpha_spread = if target.open > 0.06 { 0.72 } else { 0.55 };
        let next_spread = previous.spread + (target.spread - previous.spread) * alpha_spread;
        let shape = MouthShape {
            open: next_open,
            spread: if next_open > 0.04 { next_spread } else { 0.0 },
        };
        out.push(shape);
        previous = shape;
    }
    Some(out)
}

/// Prefer TTS-engine viseme events when the voice created them; media created
/// by providers without viseme events (or old cached voices) keeps the RMS /
/// brightness mouth track unchanged.
pub(super) fn mouth_track_with_visemes(
    voice_wav: &FsPath,
    viseme_json: &FsPath,
    fps: u32,
    total_frames: u64,
) -> Result<Vec<MouthShape>> {
    if let Some(track) = viseme_mouth_track(viseme_json, fps, total_frames) {
        return Ok(track);
    }
    mouth_track(voice_wav, fps, total_frames)
}

fn pcm16_wav(bytes: &[u8]) -> Result<(&[u8], usize, u32)> {
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err(FrameError::Validation(
            "角色口型需要 16 位 PCM WAV 旁白文件。".into(),
        ));
    }
    let mut pos = 12usize;
    let mut fmt: Option<(u16, usize, u32, u16)> = None;
    let mut data: Option<&[u8]> = None;
    while pos + 8 <= bytes.len() {
        let id = &bytes[pos..pos + 4];
        let size =
            u32::from_le_bytes([bytes[pos + 4], bytes[pos + 5], bytes[pos + 6], bytes[pos + 7]])
                as usize;
        let start = pos + 8;
        let end = start
            .checked_add(size)
            .filter(|end| *end <= bytes.len())
            .ok_or_else(|| FrameError::Validation("角色口型读取 WAV 分块越界。".into()))?;
        if id == b"fmt " && size >= 16 {
            let audio_format = u16::from_le_bytes([bytes[start], bytes[start + 1]]);
            let channels = u16::from_le_bytes([bytes[start + 2], bytes[start + 3]]) as usize;
            let rate = u32::from_le_bytes([
                bytes[start + 4],
                bytes[start + 5],
                bytes[start + 6],
                bytes[start + 7],
            ]);
            let bits = u16::from_le_bytes([bytes[start + 14], bytes[start + 15]]);
            fmt = Some((audio_format, channels, rate, bits));
        } else if id == b"data" {
            data = Some(&bytes[start..end]);
        }
        pos = end + (size & 1);
    }
    let (format, channels, rate, bits) = fmt
        .ok_or_else(|| FrameError::Validation("角色口型 WAV 缺少音频格式块。".into()))?;
    if format != 1 || bits != 16 || !(1..=8).contains(&channels) || rate == 0 {
        return Err(FrameError::Validation(
            "角色口型只支持 16 位 PCM WAV，且需要有效的声道与采样率。".into(),
        ));
    }
    let data = data.ok_or_else(|| FrameError::Validation("角色口型 WAV 缺少音频数据。".into()))?;
    Ok((data, channels, rate))
}

fn mouth_track_from_pcm(
    data: &[u8],
    channels: usize,
    rate: u32,
    fps: u32,
    total_frames: u64,
) -> Vec<MouthShape> {
    let stride = channels * 2;
    let frames = data.len() / stride;
    let mut raw = Vec::with_capacity(total_frames as usize);
    let mut crossing = Vec::with_capacity(total_frames as usize);
    for frame in 0..total_frames {
        let start = ((frame * u64::from(rate)) / u64::from(fps)) as usize;
        let end = (((frame + 1) * u64::from(rate)) / u64::from(fps)) as usize;
        let end = end.min(frames);
        let start = start.min(end);
        if start == end {
            raw.push(0.0);
            crossing.push(0.0);
            continue;
        }
        let mut sum = 0.0f64;
        let mut count = 0usize;
        let mut flips = 0usize;
        let mut previous = 0.0f64;
        for sample in start..end {
            let i = sample * stride;
            let value = i16::from_le_bytes([data[i], data[i + 1]]) as f64 / 32768.0;
            sum += value * value;
            count += 1;
            if count > 1 && (value >= 0.0) != (previous >= 0.0) && (value - previous).abs() > 0.002 {
                flips += 1;
            }
            previous = value;
        }
        raw.push((sum / count.max(1) as f64).sqrt() as f32);
        crossing.push(flips as f32 / count.max(1) as f32);
    }
    let peak = raw.iter().copied().fold(0.0f32, f32::max);
    if peak <= 0.004 {
        return vec![MouthShape::default(); total_frames as usize];
    }
    let floor = peak * 0.07;
    let span = (peak - floor).max(1e-6);
    // Find the brightness range only among clearly voiced frames so silence
    // cannot pin the minimum to zero.
    let mut low = f32::INFINITY;
    let mut high = 0.0f32;
    let mut voiced = 0usize;
    for (value, flips) in raw.iter().zip(&crossing) {
        if *value > peak * 0.12 {
            low = low.min(*flips);
            high = high.max(*flips);
            voiced += 1;
        }
    }
    let bright_range = high - low;
    let use_brightness = voiced > 0 && bright_range > 0.004;
    let mut out = Vec::with_capacity(raw.len());
    let mut current_open = 0.0f32;
    let mut current_spread = 0.0f32;
    for (value, flips) in raw.iter().zip(&crossing) {
        let target = ((value - floor) / span).clamp(0.0, 1.0).powf(0.62);
        current_open = if target > current_open {
            current_open * 0.30 + target * 0.70
        } else {
            current_open * 0.62 + target * 0.38
        };
        let target_spread = if use_brightness && *value > peak * 0.10 {
            ((*flips - low) / bright_range).clamp(0.0, 1.0)
        } else {
            0.0
        };
        // Mouth width relaxes more slowly than it opens; this avoids a jittery
        // shape on unvoiced gaps between syllables.
        current_spread += (target_spread - current_spread) * 0.34;
        out.push(MouthShape {
            open: current_open,
            spread: if current_open > 0.08 { current_spread } else { 0.0 },
        });
    }
    out
}

struct Art<'a> {
    canvas: &'a mut Pixmap,
    cx: f32,
    base: f32,
    k: f32,
    op: f32,
}

impl Art<'_> {
    fn p(&self, lx: f32, ly: f32) -> (f32, f32) {
        (self.cx + lx * self.k, self.base - ly * self.k)
    }
    fn c(&self, rgb: Rgb, alpha: f32) -> Rgba {
        rgb.alpha((alpha * self.op).clamp(0.0, 1.0))
    }
    fn ellipse(&mut self, lx: f32, ly: f32, rx: f32, ry: f32, color: Rgba) {
        let (cx, cy) = self.p(lx, ly);
        fill_ellipse_px(self.canvas, cx, cy, rx * self.k, ry * self.k, color);
    }
    fn outline(&mut self, lx: f32, ly: f32, rx: f32, ry: f32, color: Rgba, width: f32) {
        let (cx, cy) = self.p(lx, ly);
        stroke_ellipse_px(self.canvas, cx, cy, rx * self.k, ry * self.k, color, width * self.k);
    }
}

fn arm_pose(
    gesture: Gesture,
    time: f32,
    index: usize,
    openness: f32,
    beat: usize,
) -> ((f32, f32), (f32, f32)) {
    let t = time + index as f32 * 0.37;
    let rest_l = (-136.0, 122.0 + 2.0 * (t * 2.0).sin());
    let bounce = openness * 4.0;
    match gesture {
        Gesture::Wave => {
            let (height, amp) = match beat % 3 {
                0 => (296.0, 15.0),
                1 => (244.0, 11.0),
                _ => (286.0, 15.0),
            };
            (
                rest_l,
                (
                    180.0 + 5.0 * (t * (4.4 + (beat % 3) as f32 * 0.3)).sin(),
                    height + amp * (t * 5.6).sin() + bounce,
                ),
            )
        }
        Gesture::Explain => match beat % 3 {
            0 => (
                rest_l,
                (
                    174.0 + 8.0 * (t * 4.1).sin(),
                    202.0 + 8.0 * (t * 4.6 + 0.4).sin() + bounce,
                ),
            ),
            1 => (
                (
                    -148.0 + 3.0 * (t * 2.9).sin(),
                    144.0 + 5.0 * (t * 3.4).sin(),
                ),
                (
                    182.0 + 8.0 * (t * 4.1).sin(),
                    240.0 + 9.0 * (t * 4.7 + 0.4).sin() + bounce,
                ),
            ),
            _ => (
                (
                    -160.0 + 5.0 * (t * 4.0 + 1.0).sin(),
                    205.0 + 8.0 * (t * 4.3).sin() + bounce,
                ),
                (
                    160.0 + 5.0 * (t * 4.0).sin(),
                    205.0 + 8.0 * (t * 4.3 + 0.5).sin() + bounce,
                ),
            ),
        },
        Gesture::Cheer => {
            let high = if beat % 2 == 0 { 284.0 } else { 262.0 };
            (
                (
                    -178.0 + 5.0 * (t * 5.1).sin(),
                    high + 13.0 * (t * 5.8).sin() + bounce,
                ),
                (
                    178.0 + 5.0 * (t * 5.1 + 1.0).sin(),
                    high + 13.0 * (t * 5.8 + 0.6).sin() + bounce,
                ),
            )
        }
        Gesture::Focus => match beat % 3 {
            0 => (
                (-154.0, 154.0 + 5.0 * (t * 3.1).sin()),
                (154.0, 154.0 + 5.0 * (t * 3.1 + 0.8).sin()),
            ),
            1 => (
                rest_l,
                (
                    180.0 + 8.0 * (t * 3.9).sin(),
                    206.0 + 8.0 * (t * 4.2 + 0.2).sin() + bounce,
                ),
            ),
            _ => (
                (
                    -156.0,
                    174.0 + 6.0 * (t * 3.5).sin() + bounce,
                ),
                (
                    156.0,
                    174.0 + 6.0 * (t * 3.5 + 0.4).sin() + bounce,
                ),
            ),
        },
        Gesture::Warm => {
            let height = if beat % 2 == 0 { 150.0 } else { 162.0 };
            (
                (-50.0 + 2.0 * (t * 2.4).sin(), height + bounce),
                (50.0 + 2.0 * (t * 2.4 + 0.7).sin(), height + 2.0 + bounce),
            )
        }
    }
}

fn lerp_point(a: (f32, f32), b: (f32, f32), t: f32) -> (f32, f32) {
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
}

/// Blend from the previous visual-point pose to the new one over the first
/// part of a beat. Because the blend starts at 0, hands never teleport when
/// the highlighted keyword changes inside a shot.
fn arm_targets(
    gesture: Gesture,
    time: f32,
    index: usize,
    openness: f32,
    beat: usize,
    within: f32,
) -> ((f32, f32), (f32, f32)) {
    let p = (within / 0.24).clamp(0.0, 1.0);
    let x = p - 1.0;
    let eased = 1.0 + 2.15 * x * x * x + 1.15 * x * x;
    let previous = arm_pose(gesture, time, index, openness, beat.saturating_sub(1));
    let current = arm_pose(gesture, time, index, openness, beat);
    (
        lerp_point(previous.0, current.0, eased),
        lerp_point(previous.1, current.1, eased),
    )
}

fn draw_arm(art: &mut Art, shoulder: (f32, f32), hand: (f32, f32)) {
    let s = art.p(shoulder.0, shoulder.1);
    let h = art.p(hand.0, hand.1);
    let control = ((s.0 + h.0) * 0.5, (s.1 + h.1) * 0.5 + 7.0 * art.k);
    if let Some(mut pb) = Some(PathBuilder::new()) {
        pb.move_to(s.0, s.1);
        pb.quad_to(control.0, control.1, h.0, h.1);
        if let Some(path) = pb.finish() {
            stroke_path_px(art.canvas, &path, art.c(BODY_LINE, 0.42), 36.0 * art.k);
            stroke_path_px(art.canvas, &path, art.c(BODY, 1.0), 29.0 * art.k);
        }
    }
    art.ellipse(hand.0, hand.1, 23.0, 23.0, art.c(HAND, 1.0));
    art.outline(hand.0, hand.1, 23.0, 23.0, art.c(CREAM_LINE, 0.52), 3.0);
}

fn draw_sprout(
    art: &mut Art,
    hcx: f32,
    hcy: f32,
    time: f32,
    mouth: f32,
    index: usize,
) {
    let k = art.k;
    let sway = 0.050 * (time * 2.1 + index as f32 * 0.8).sin()
        + mouth * 0.030 * (time * 8.3).sin();
    let rotate = |x: f32, y: f32, angle: f32| {
        let (sn, cs) = angle.sin_cos();
        let (dx, dy) = (x, y - 132.0);
        (dx * cs - dy * sn, 132.0 + dx * sn + dy * cs)
    };
    let pixel = |x: f32, y: f32| (hcx + x * k, hcy - y * k);
    let stem_b = rotate(0.0, 104.0, sway * 0.4);
    let stem_t = rotate(0.0, 138.0, sway * 0.7);
    let stem_c = rotate(2.0, 121.0, sway);
    quad_stroke(
        art.canvas,
        pixel(stem_b.0, stem_b.1),
        pixel(stem_c.0, stem_c.1),
        pixel(stem_t.0, stem_t.1),
        art.c(STEM, 1.0),
        8.0 * k,
    );

    // Right, larger leaf.
    let (rb, rt, rc1, rc2) = (
        rotate(0.0, 127.0, sway),
        rotate(88.0, 166.0, sway),
        rotate(45.0, 192.0, sway),
        rotate(42.0, 141.0, sway),
    );
    let mut pb = PathBuilder::new();
    let b = pixel(rb.0, rb.1);
    let t = pixel(rt.0, rt.1);
    let c1 = pixel(rc1.0, rc1.1);
    let c2 = pixel(rc2.0, rc2.1);
    pb.move_to(b.0, b.1);
    pb.quad_to(c1.0, c1.1, t.0, t.1);
    pb.quad_to(c2.0, c2.1, b.0, b.1);
    pb.close();
    if let Some(path) = pb.finish() {
        fill_path_px(art.canvas, &path, art.c(LEAF_LIGHT, 0.98));
        stroke_path_px(art.canvas, &path, art.c(STEM, 0.32), 2.8 * k);
    }
    let vein_a = rotate(10.0, 135.0, sway);
    let vein_b = rotate(70.0, 164.0, sway);
    let v1 = pixel(vein_a.0, vein_a.1);
    let v2 = pixel(vein_b.0, vein_b.1);
    if let Some(mut pb) = Some(PathBuilder::new()) {
        pb.move_to(v1.0, v1.1);
        pb.line_to(v2.0, v2.1);
        if let Some(path) = pb.finish() {
            stroke_path_px(art.canvas, &path, art.c(BUBBLE, 0.56), 3.0 * k);
        }
    }

    // Left, smaller leaf leaning the other way.
    let a = -sway * 0.9;
    let (lb, lt, lc1, lc2) = (
        rotate(-2.0, 125.0, a),
        rotate(-82.0, 158.0, a),
        rotate(-42.0, 183.0, a),
        rotate(-39.0, 140.0, a),
    );
    let mut pb = PathBuilder::new();
    let b = pixel(lb.0, lb.1);
    let t = pixel(lt.0, lt.1);
    let c1 = pixel(lc1.0, lc1.1);
    let c2 = pixel(lc2.0, lc2.1);
    pb.move_to(b.0, b.1);
    pb.quad_to(c1.0, c1.1, t.0, t.1);
    pb.quad_to(c2.0, c2.1, b.0, b.1);
    pb.close();
    if let Some(path) = pb.finish() {
        fill_path_px(art.canvas, &path, art.c(LEAF, 0.98));
        stroke_path_px(art.canvas, &path, art.c(STEM, 0.28), 2.6 * k);
    }
    let vein_a = rotate(-12.0, 133.0, a);
    let vein_b = rotate(-65.0, 156.0, a);
    let v1 = pixel(vein_a.0, vein_a.1);
    let v2 = pixel(vein_b.0, vein_b.1);
    if let Some(mut pb) = Some(PathBuilder::new()) {
        pb.move_to(v1.0, v1.1);
        pb.line_to(v2.0, v2.1);
        if let Some(path) = pb.finish() {
            stroke_path_px(art.canvas, &path, art.c(BUBBLE, 0.48), 2.8 * k);
        }
    }
}

/// 小豆：芽芽原创的豆芽小跟班，坐在左下角用自己的小嘴形跟着旁白开合。
/// 它只是同一程序角色体系里的第二个角色，不引入外部 IP，不改变旁白或字幕。
fn draw_buddy(
    canvas: &mut Pixmap,
    cx: f32,
    base: f32,
    k: f32,
    time: f32,
    local_t: f32,
    mouth: MouthShape,
    mood: Mood,
    index: usize,
    accent: f32,
) {
    if local_t < 0.18 {
        return;
    }
    let enter = ((local_t - 0.18) / 0.38).clamp(0.0, 1.0);
    let x = enter - 1.0;
    let eased = 1.0 + 2.70158 * x * x * x + 1.70158 * x * x;
    let s = k * (0.78 + 0.22 * eased) * (1.0 + 0.025 * accent);
    let bob = (time * 2.15 + index as f32 * 0.8).sin() * 2.0 * k
        + mouth.open * 3.2 * k
        + accent * 2.6 * k;
    let bx = cx + (time + index as f32 * 0.43).sin() * 1.6 * k;
    let by = base - bob;
    let body_y = by - 41.0 * s;
    // Ground shadow, then a two-leaf sprout and a warm butter-bean body.
    fill_ellipse_px(canvas, bx, by - 1.0 * s, 48.0 * s, 7.5 * s, Rgb(104, 78, 56).alpha(0.13));
    let body = Rgb(255, 230, 178);
    let outline = Rgb(183, 139, 91);
    fill_ellipse_px(canvas, bx - 10.0 * s, by - 86.0 * s, 12.5 * s, 7.0 * s, LEAF.alpha(0.92));
    fill_ellipse_px(canvas, bx + 10.0 * s, by - 88.0 * s, 12.0 * s, 6.8 * s, LEAF.alpha(0.86));
    fill_ellipse_px(canvas, bx, by - 89.0 * s, 2.8 * s, 15.0 * s, Rgb(105, 156, 118).alpha(0.95));
    fill_ellipse_px(canvas, bx, body_y, 42.0 * s, 38.5 * s, body.alpha(1.0));
    stroke_ellipse_px(canvas, bx, body_y, 42.0 * s, 38.5 * s, outline.alpha(0.58), 2.4 * s);
    fill_ellipse_px(canvas, bx - 16.0 * s, by - 65.0 * s, 15.0 * s, 5.5 * s, Rgb(255, 255, 255).alpha(0.25));
    let blush = if matches!(mood, Mood::Happy | Mood::Gentle) { 0.62 } else { 0.48 } + accent * 0.06;
    fill_ellipse_px(canvas, bx - 27.0 * s, by - 32.0 * s, 7.5 * s, 4.0 * s, CHEEK.alpha(blush));
    fill_ellipse_px(canvas, bx + 27.0 * s, by - 32.0 * s, 7.5 * s, 4.0 * s, CHEEK.alpha(blush));
    let period = 3.9 + 0.17 * (index % 3) as f32;
    let phase = (time + index as f32 * 0.59 + 2.3) % period;
    let blink = if phase < 0.16 {
        (phase / 0.16 * PI).sin().clamp(0.0, 1.0)
    } else {
        0.0
    };
    let eye_open = 1.0 - 0.93 * blink;
    let eye_y = by - 49.0 * s;
    for side in [-1.0f32, 1.0] {
        fill_ellipse_px(canvas, bx + side * 16.5 * s, eye_y, 5.6 * s, (9.0 * eye_open).max(1.3) * s, EYE.alpha(1.0));
        if eye_open > 0.45 {
            fill_circle(canvas, bx + side * 16.5 * s - 1.6 * s, eye_y - 2.0 * s, 1.8 * s, Rgb::WHITE.alpha(0.92));
        }
    }
    let mouth_y = by - 30.0 * s;
    if mouth.open > 0.065 {
        let rx = (4.2 + 4.8 * mouth.open + 3.0 * mouth.spread) * s;
        let ry = (1.8 + 8.4 * mouth.open - 0.6 * mouth.spread * mouth.open).max(1.6) * s;
        fill_ellipse_px(canvas, bx, mouth_y, rx, ry, MOUTH.alpha(0.95));
    } else if let Some(mut pb) = Some(PathBuilder::new()) {
        pb.move_to(bx - 4.3 * s, mouth_y);
        pb.quad_to(bx, mouth_y + 3.0 * s, bx + 4.3 * s, mouth_y);
        if let Some(path) = pb.finish() {
            stroke_path_px(canvas, &path, MOUTH.darken(0.25).alpha(0.86), 2.2 * s);
        }
    }
}

fn draw_character(
    art: &mut Art,
    time: f32,
    local_t: f32,
    mouth: MouthShape,
    gesture: Gesture,
    mood: Mood,
    index: usize,
    beat: usize,
    within: f32,
) {
    let k = art.k;
    let openness = mouth.open;
    let spread = mouth.spread;
    let enter = (local_t / 0.34).clamp(0.0, 1.0);
    // A small overshoot settles the host onto the ground at each shot change.
    let x = enter - 1.0;
    let eased = 1.0 + 2.70158 * x * x * x + 1.70158 * x * x;
    // Each new highlighted point gets a short accent hop: anticipation-free
    // but responsive, decaying over the first fifth of that beat.
    let beat_accent = (1.0 - (within / 0.22).clamp(0.0, 1.0)).powi(2);
    let pop = (0.84 + 0.16 * eased) * (1.0 + 0.018 * beat_accent);
    art.k = k * pop;
    art.base -=
        (time * 2.4 + index as f32 * 0.6).sin() * 1.5 * art.k + (openness * 4.5 + beat_accent * 4.5) * art.k;

    let mood_shift = if mood == Mood::Curious { 3.0 } else { 0.0 };
    let head_dx = ((time * 1.4 + index as f32 * 0.8).sin() * 2.3
        + openness * 1.4 * (time * 7.0).sin()
        + mood_shift)
        * art.k;
    let head_lift = (openness * 4.2
        + ((time * 1.9 + index as f32).sin()) * 1.4
        + beat_accent * 3.2)
        * art.k;

    // Ground shadow.
    art.ellipse(0.0, 2.0, 134.0, 14.0, art.c(Rgb(104, 78, 56), 0.16));
    // Feet.
    for side in [-1.0f32, 1.0] {
        art.ellipse(side * 55.0, 17.0, 43.0, 24.0, art.c(BODY_LINE, 1.0).with_alpha(0.9));
        art.ellipse(side * 55.0, 18.0, 39.0, 21.0, art.c(Rgb(133, 199, 159), 1.0));
    }
    // Body and belly.
    art.ellipse(0.0, 112.0, 110.0, 104.0, art.c(BODY, 1.0));
    art.outline(0.0, 112.0, 110.0, 104.0, art.c(BODY_LINE, 0.45), 3.2);
    art.ellipse(0.0, 107.0, 68.0, 76.0, art.c(BELLY, 0.95));
    // A tiny leaf patch on the belly, original to this host.
    art.ellipse(-8.0, 100.0, 14.0, 7.0, art.c(LEAF, 0.42));
    art.ellipse(10.0, 91.0, 12.0, 6.0, art.c(LEAF, 0.32));

    // Arms are drawn after the body and before the head so raised hands peek
    // out from behind the cheek, like a layered puppet.
    let (left_hand, right_hand) = arm_targets(gesture, time, index, openness, beat, within);
    draw_arm(art, (-76.0, 174.0), left_hand);
    draw_arm(art, (76.0, 174.0), right_hand);

    // Head.
    let hcx = art.cx + head_dx;
    let hcy = art.p(0.0, 272.0).1 - head_lift;
    let k = art.k;
    let head_fill = art.c(CREAM, 1.0);
    let head_line = art.c(CREAM_LINE, 0.52);
    fill_ellipse_px(art.canvas, hcx, hcy, 150.0 * k, 126.0 * k, head_fill);
    stroke_ellipse_px(art.canvas, hcx, hcy, 150.0 * k, 126.0 * k, head_line, 3.3 * k);
    // Warm top highlight.
    fill_ellipse_px(
        art.canvas,
        hcx - 64.0 * k,
        hcy - 80.0 * k,
        45.0 * k,
        17.0 * k,
        Rgb(255, 255, 255).alpha(0.18 * art.op),
    );

    draw_sprout(art, hcx, hcy, time, openness, index);

    // Face is drawn relative to the head center, in the same design units.
    let fx = |v: f32| hcx + v * k;
    let fy = |v: f32| hcy - v * k;
    // Blush cheeks.
    let blush_alpha = match mood {
        Mood::Happy => 0.74,
        Mood::Gentle => 0.66,
        Mood::Curious => 0.56,
        Mood::Focused => 0.52,
    } + beat_accent * 0.06;
    let blush = art.c(CHEEK, blush_alpha);
    fill_ellipse_px(art.canvas, fx(-103.0), fy(-36.0), 24.0 * k, 12.0 * k, blush);
    fill_ellipse_px(art.canvas, fx(103.0), fy(-36.0), 24.0 * k, 12.0 * k, blush);
    // Blink every few seconds; different scene phases avoid a mechanical loop.
    let period = 3.35 + 0.18 * (index % 3) as f32;
    let phase = (time + index as f32 * 0.77 + 0.9) % period;
    let blink = if phase < 0.15 {
        (phase / 0.15 * PI).sin().clamp(0.0, 1.0)
    } else {
        0.0
    };
    let open = 1.0 - 0.94 * blink;
    let expression_open = match mood {
        Mood::Happy => 1.05,
        Mood::Curious => 1.02,
        Mood::Focused => 0.95,
        Mood::Gentle => 0.93,
    } + beat_accent * 0.04;
    let eye = art.c(EYE, 1.0);
    for side in [-1.0f32, 1.0] {
        let rx = 22.0 * k;
        let ry = (29.5 * open * expression_open).max(2.2) * k;
        fill_ellipse_px(art.canvas, fx(side * 56.0), fy(5.0), rx, ry, eye);
        if open > 0.45 {
            let sparkle = if matches!(mood, Mood::Happy | Mood::Curious) {
                7.0
            } else {
                6.3
            };
            fill_circle(
                art.canvas,
                fx(side * 56.0) - 6.5 * k,
                fy(5.0) - 9.0 * k,
                sparkle * k,
                Rgb::WHITE.alpha(0.94 * art.op),
            );
            fill_circle(
                art.canvas,
                fx(side * 56.0) + 7.0 * k,
                fy(5.0) + 8.0 * k,
                3.2 * k,
                Rgb::WHITE.alpha(0.70 * art.op),
            );
        }
        // Tiny brows carry the mood; curious raises the viewer-right brow,
        // while focused lowers both slightly. A new key point lifts them.
        let brow_base = match mood {
            Mood::Happy => 2.8,
            Mood::Curious => {
                if side > 0.0 {
                    5.5
                } else {
                    0.5
                }
            }
            Mood::Focused => -1.6,
            Mood::Gentle => -0.5,
        };
        let lift = openness * 4.5 + beat_accent * 4.0 + brow_base;
        let a = (fx(side * 56.0 - 15.0), fy(40.0 + lift));
        let b = (fx(side * 56.0), fy(44.0 + lift));
        let c = (fx(side * 56.0 + 15.0), fy(40.0 + lift));
        if let Some(mut pb) = Some(PathBuilder::new()) {
            pb.move_to(a.0, a.1);
            pb.quad_to(c.0, c.1, b.0, b.1);
            if let Some(path) = pb.finish() {
                stroke_path_px(art.canvas, &path, art.c(CREAM_LINE, 0.68), 4.0 * k);
            }
        }
    }
    // Nose.
    fill_ellipse_px(
        art.canvas,
        fx(0.0),
        fy(-20.0),
        4.2 * k,
        3.0 * k,
        Rgb(201, 146, 130).alpha(0.76 * art.op),
    );
    // Mouth: lip-synced open ellipse or a small closed smile.
    let mouth_y = fy(-42.0);
    if openness > 0.065 {
        // Louder speech opens the jaw; brighter/high-frequency voice widens
        // and slightly flattens the aperture, giving distinct "round" and
        // "wide" shapes without pretending to be phoneme-accurate lip-sync.
        let rx = (15.0 + 10.0 * openness + 10.0 * spread) * k;
        let ry = (5.0 + 29.0 * openness - 2.0 * spread * openness).max(4.5) * k;
        fill_ellipse_px(art.canvas, fx(0.0), mouth_y, rx, ry, art.c(MOUTH, 0.96));
        stroke_ellipse_px(art.canvas, fx(0.0), mouth_y, rx, ry, art.c(MOUTH.darken(0.2), 0.55), 2.2 * k);
        if openness > 0.22 {
            fill_ellipse_px(
                art.canvas,
                fx(0.0),
                mouth_y + ry * 0.34,
                rx * 0.52,
                ry * 0.29,
                art.c(TONGUE, 0.92),
            );
        }
    } else if mood == Mood::Curious {
        // A tiny silent "o" mouth reads as inquisitive wonder between phrases.
        let rx = 6.5 * k;
        let ry = 5.5 * k;
        fill_ellipse_px(art.canvas, fx(0.0), mouth_y + 1.0 * k, rx, ry, art.c(MOUTH, 0.92));
        stroke_ellipse_px(
            art.canvas,
            fx(0.0),
            mouth_y + 1.0 * k,
            rx,
            ry,
            art.c(MOUTH.darken(0.2), 0.5),
            2.0 * k,
        );
    } else {
        let half = 21.0
            + spread * 2.0
            + if mood == Mood::Happy {
                1.5 + beat_accent * 2.0
            } else {
                0.0
            };
        let depth = match mood {
            Mood::Happy => 13.0,
            Mood::Gentle => 11.5,
            Mood::Focused => 8.5,
            Mood::Curious => 10.0,
        };
        let a = (fx(-half), mouth_y);
        let c = (fx(0.0), fy(-42.0 - depth));
        let b = (fx(half), mouth_y);
        quad_stroke(
            art.canvas,
            a,
            c,
            b,
            art.c(MOUTH, 0.94),
            5.5 * k,
        );
    }
}

fn draw_notes(canvas: &mut Pixmap, x: f32, y: f32, k: f32, time: f32, mouth: f32) {
    if mouth < 0.12 {
        return;
    }
    for i in 0..2 {
        let phase = (time * 0.82 + i as f32 * 0.45) % 1.0;
        let alpha = ((mouth - 0.10) * 1.8).clamp(0.0, 0.85) * (1.0 - phase);
        let nx = x + (i as f32 * 16.0 + 4.0 * phase) * k;
        let ny = y - phase * 22.0 * k;
        let color = Rgb(222, 148, 99).alpha(alpha);
        fill_ellipse_px(canvas, nx, ny, 5.2 * k, 3.8 * k, color);
        quad_stroke(
            canvas,
            (nx + 4.4 * k, ny),
            (nx + 6.0 * k, ny - 7.0 * k),
            (nx + 9.0 * k, ny - 12.0 * k),
            color,
            2.2 * k,
        );
        quad_stroke(
            canvas,
            (nx + 9.0 * k, ny - 12.0 * k),
            (nx + 13.0 * k, ny - 9.0 * k),
            (nx + 12.5 * k, ny - 5.0 * k),
            color,
            2.0 * k,
        );
    }
}

/// Cover key art for presenter projects: same warm world and original host,
/// posed waving with an open mouth. Text is drawn by `cover.rs` over this
/// stage in a narrowed left column, so the host never sits behind the title.
pub(super) fn paint_cover(canvas: &mut Pixmap, geom: &Geometry) {
    paint_world(canvas, geom, 0.9, Tone::Garden);
    let host_h = geom.hf * 0.387;
    let mut art = Art {
        canvas,
        cx: geom.wf * 0.742,
        base: geom.hf * 0.932,
        k: host_h / 466.0,
        op: 1.0,
    };
    draw_character(
        &mut art,
        0.9,
        1.0,
        MouthShape {
            open: 0.42,
            spread: 0.62,
        },
        Gesture::Wave,
        Mood::Happy,
        0,
        0,
        1.0,
    );
    draw_notes(
        art.canvas,
        art.cx + host_h * 0.36,
        art.base - host_h * 0.48,
        art.k,
        0.9,
        0.42,
    );
}

fn draw_bubble(
    engine: &mut TextEngine,
    geom: &Geometry,
    layout: &Layout,
    presenter: &PresenterScene,
    beat: usize,
    local_t: f32,
    pill: Option<(&Pill, f32)>,
    canvas: &mut Pixmap,
) {
    let blocks = &presenter.blocks;
    let block = &blocks[beat.min(blocks.len() - 1)];
    if block.is_empty() {
        return;
    }
    // Redundancy principle: if the visual anchor is exactly the line already
    // read in the bottom caption, let the host carry the beat without printing
    // the same words twice in one frame.
    if let Some((caption, _)) = pill {
        let plain = |text: &str| -> String {
            text.chars()
                .filter(|c| !c.is_whitespace() && !"，。！？、；：,.!?;:".contains(*c))
                .collect()
        };
        let caption_text: String = caption.block.lines.iter().map(|l| l.text.as_str()).collect();
        let point_text: String = block.lines.iter().map(|l| l.text.as_str()).collect();
        if plain(&caption_text) == plain(&point_text) {
            return;
        }
    }
    let u = geom.u;
    let appear = (local_t / 0.22).clamp(0.0, 1.0);
    let eased = 1.0 - (1.0 - appear).powi(3);
    let opacity = 0.25 + 0.75 * eased;
    let slide = -(1.0 - eased) * 8.0 * u;
    let w = (block.max_width() + 2.0 * layout.pad_x)
        .min(layout.bubble_max_w)
        .max(block.max_width() + 2.0 * layout.pad_x);
    let h = block.height() + 2.0 * layout.pad_y;
    let left = if layout.wide {
        layout.bubble_left
    } else {
        layout.bubble_left + (layout.bubble_max_w - w) * 0.5
    };
    let top = layout.bubble_top + slide;
    let radius = 34.0 * u;

    // Soft shadow, then the tail, then the bubble so the seam stays clean.
    fill_round_rect(
        canvas,
        left,
        top + 5.0 * u,
        w,
        h,
        radius,
        Rgb(91, 63, 39).alpha(0.11 * opacity),
    );
    if layout.wide {
        let bx = (left + 72.0 * u).max(left + radius * 0.8);
        let mut pb = PathBuilder::new();
        pb.move_to(bx - 13.0 * u, top + h - 3.0 * u);
        pb.line_to(bx + 22.0 * u, top + h - 3.0 * u);
        pb.line_to(left - 4.0 * u, top + h + 18.0 * u);
        pb.close();
        if let Some(path) = pb.finish() {
            fill_path_px(canvas, &path, BUBBLE.alpha(0.995 * opacity));
            stroke_path_px(canvas, &path, BUBBLE_LINE.alpha(0.9 * opacity), 2.4 * u);
        }
    } else {
        let center = left + w * 0.5;
        let mut pb = PathBuilder::new();
        pb.move_to(center - 14.0 * u, top + h - 3.0 * u);
        pb.line_to(center + 14.0 * u, top + h - 3.0 * u);
        pb.line_to(center + 2.0 * u, top + h + 19.0 * u);
        pb.close();
        if let Some(path) = pb.finish() {
            fill_path_px(canvas, &path, BUBBLE.alpha(0.995 * opacity));
            stroke_path_px(canvas, &path, BUBBLE_LINE.alpha(0.9 * opacity), 2.4 * u);
        }
    }
    fill_round_rect(
        canvas,
        left,
        top,
        w,
        h,
        radius,
        BUBBLE.alpha(0.995 * opacity),
    );
    stroke_round_rect(
        canvas,
        left,
        top,
        w,
        h,
        radius,
        BUBBLE_LINE.alpha(0.94 * opacity),
        2.4 * u,
    );
    let text_top = top + layout.pad_y;
    if layout.wide {
        engine.draw_block(
            canvas,
            block,
            left + layout.pad_x,
            text_top,
            INK,
            opacity,
            None,
        );
    } else {
        engine.draw_block(
            canvas,
            block,
            0.0,
            text_top,
            INK,
            opacity,
            Some(left + w * 0.5),
        );
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw(
    geom: &Geometry,
    engine: &mut TextEngine,
    scene: &SceneRender,
    presenter: &PresenterScene,
    time: f32,
    local_t: f32,
    duration: f32,
    pill: Option<(&Pill, f32)>,
    mouth: MouthShape,
    canvas: &mut Pixmap,
) {
    if scene
        .directing
        .as_ref()
        .is_some_and(|d| !d.stage.is_empty() || d.buddy_speaks())
    {
        stage::draw(engine, geom, scene, presenter, time, local_t, duration, pill, mouth, canvas);
        return;
    }
    let t = clamp01(local_t / duration);
    paint_world(canvas, geom, time, presenter.tone);
    let layout = layout_for(
        geom,
        pill.as_ref().map(|(p, _)| *p),
        Some(presenter.bubble_h),
    );
    // The world is steady behind the presenter; only the host, small notes,
    // bubble and caption react to the narration.
    let mut art = Art {
        canvas,
        cx: layout.char_cx,
        base: layout.base_y,
        k: layout.char_h / 466.0,
        op: 1.0,
    };
    let blocks = presenter.blocks.len().max(1);
    let position = beat_clock(t, &scene.beat_times) * blocks as f32;
    let beat = (position.floor() as isize).clamp(0, blocks as isize - 1) as usize;
    let within = (position - beat as f32).clamp(0.0, 1.0);
    draw_character(
        &mut art,
        time,
        local_t,
        mouth,
        presenter.gesture,
        presenter.mood,
        scene.index,
        beat,
        within,
    );
    let accent = (1.0 - (within / 0.22).clamp(0.0, 1.0)).powi(2);
    draw_buddy(
        &mut *art.canvas,
        layout.char_cx - layout.char_h * 0.47,
        layout.base_y + 1.0,
        layout.char_h / 466.0 * 1.0,
        time,
        local_t,
        mouth,
        presenter.mood,
        scene.index,
        accent,
    );
    draw_notes(
        art.canvas,
        art.cx + layout.char_h * 0.36,
        art.base - layout.char_h * 0.48,
        art.k,
        time,
        mouth.open,
    );
    draw_bubble(engine, geom, &layout, presenter, beat, local_t, pill, art.canvas);

    // Disclosure sits above the warm world for the opening only, never as a
    // persistent product header.
    if time < 3.0 {
        let px = 28.0 * geom.u;
        let text = "AI 辅助生成";
        let x = geom.margin + geom.content_w - engine.measure(text, Weight::Regular, px, 0.0);
        engine.draw_line(
            canvas,
            text,
            Weight::Regular,
            px,
            x,
            geom.disclosure_top + px,
            MUTED_INK,
            0.0,
            ((3.0 - time) * 4.0).min(1.0),
        );
    }
    if let Some(pill) = pill {
        super::draw_caption_pill(engine, geom, scene, pill, canvas);
    }
}

/// Soft, code-synthesized transition cues for presenter shots. They live in a
/// separate bed so the narration stays intelligible and unmodified.
pub(crate) fn sfx_pcm(timeline: &Timeline, duration_secs: f64, internal_cues: &[f64]) -> Vec<u8> {
    const RATE: usize = 48_000;
    if !duration_secs.is_finite() || duration_secs <= 0.0 {
        return Vec::new();
    }
    let total = (duration_secs * RATE as f64).ceil() as usize;
    let mut mono = vec![0.0f32; total];
    for (i, scene) in timeline.scenes.iter().enumerate() {
        if !scene.start_sec.is_finite() || scene.start_sec < 0.0 {
            continue;
        }
        let start = (scene.start_sec * RATE as f64).round() as usize;
        if start >= total {
            continue;
        }
        let (f1, f2, dur, gain) = if i % 2 == 0 {
            (659.25, 987.77, 0.25, 0.058)
        } else {
            (783.99, 1046.50, 0.20, 0.043)
        };
        add_tone(&mut mono, start, f1, dur, gain);
        add_tone(&mut mono, start + (0.055 * RATE as f64) as usize, f2, dur * 0.82, gain * 0.72);
    }
    // Lighter ticks at emphasis changes *inside* a shot. Cue times come from
    // the renderer's prepared visual-point beats, so the hand gesture, bubble
    // and sound move together instead of only at scene boundaries.
    for at in internal_cues {
        if !at.is_finite() || *at < 0.0 {
            continue;
        }
        let start = (*at * RATE as f64).round() as usize;
        if start < total {
            add_tone(&mut mono, start, 1174.66, 0.085, 0.024);
        }
    }
    let mut out = Vec::with_capacity(total * 4);
    for value in mono {
        let sample = (value.clamp(-0.5, 0.5) * 32767.0) as i16;
        out.extend_from_slice(&sample.to_le_bytes());
        out.extend_from_slice(&sample.to_le_bytes());
    }
    out
}

fn add_tone(out: &mut [f32], start: usize, freq: f32, dur: f32, gain: f32) {
    let rate = 48_000.0f32;
    let count = (dur * rate) as usize;
    for i in 0..count {
        let at = start + i;
        if at >= out.len() {
            break;
        }
        let t = i as f32 / rate;
        let attack = (t / 0.006).min(1.0);
        let env = attack * (-t * 17.0).exp();
        let w = 2.0 * PI * freq * t;
        // A gentle second partial makes the cue feel like a soft chime rather
        // than a UI beep. Its peak stays well below the narration.
        out[at] += (w.sin() + 0.22 * (w * 2.01).sin()) * gain * env;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pcm16(samples: &[f32], channels: usize) -> Vec<u8> {
        let mut out = Vec::new();
        for sample in samples {
            let value = (sample.clamp(-1.0, 1.0) * 32767.0) as i16;
            for _ in 0..channels {
                out.extend_from_slice(&value.to_le_bytes());
            }
        }
        out
    }

    #[test]
    fn envelope_follows_real_voice_energy_and_stays_closed_in_silence() {
        let mut samples = vec![0.0f32; 48_000];
        for (i, sample) in samples.iter_mut().enumerate().skip(24_000) {
            *sample = (2.0 * PI * 220.0 * i as f32 / 48_000.0).sin() * 0.45;
        }
        let pcm = pcm16(&samples, 2);
        let env = mouth_track_from_pcm(&pcm, 2, 48_000, 24, 24);
        assert!(env[..11].iter().all(|v| v.open < 0.02));
        assert!(env[16..].iter().all(|v| v.open > 0.55));
        let quiet = mouth_track_from_pcm(&pcm16(&vec![0.0; 48_000], 2), 2, 48_000, 24, 24);
        assert!(quiet.iter().all(|v| v.open == 0.0 && v.spread == 0.0));
    }

    #[test]
    fn mouth_width_tracks_brightness_at_the_same_loudness() {
        let mut samples = vec![0.0f32; 96_000];
        for (i, sample) in samples.iter_mut().enumerate() {
            let freq = if i < 48_000 { 180.0 } else { 1800.0 };
            *sample = (2.0 * PI * freq * i as f32 / 48_000.0).sin() * 0.45;
        }
        let track = mouth_track_from_pcm(&pcm16(&samples, 2), 2, 48_000, 24, 48);
        let low_open = track[8..20].iter().map(|v| v.open).fold(0.0f32, f32::max);
        let high_open = track[32..46].iter().map(|v| v.open).fold(0.0f32, f32::max);
        assert!(low_open > 0.6 && high_open > 0.6);
        let low_spread = track[8..20].iter().map(|v| v.spread).sum::<f32>() / 12.0;
        let high_spread = track[32..46].iter().map(|v| v.spread).sum::<f32>() / 14.0;
        assert!(low_spread < 0.15, "low_spread={low_spread}");
        assert!(high_spread > 0.65, "high_spread={high_spread}");
    }

    #[test]
    fn rejects_non_wav_data_for_mouth_sync() {
        assert!(pcm16_wav(b"not a wave file").is_err());
        assert!(pcm16_wav(b"RIFF\x04\x00\x00\x00WAVE").is_err());
    }

    #[test]
    fn shots_vary_mood_and_warm_palette_while_ink_stays_readable() {
        assert_eq!(mood_for(StageKind::Hook, 0), Mood::Happy);
        assert_eq!(mood_for(StageKind::Compare, 1), Mood::Happy);
        assert_eq!(mood_for(StageKind::Steps, 1), Mood::Focused);
        assert_eq!(mood_for(StageKind::Spotlight, 2), Mood::Curious);
        assert_eq!(mood_for(StageKind::Spotlight, 3), Mood::Gentle);
        assert_eq!(mood_for(StageKind::Quote, 3), Mood::Gentle);
        assert_ne!(tone_for(StageKind::Hook, 0), tone_for(StageKind::Compare, 1));
        assert_ne!(tone_for(StageKind::Spotlight, 2), tone_for(StageKind::Spotlight, 3));
        for tone in [Tone::Sunrise, Tone::Garden, Tone::Apricot, Tone::Berry] {
            let colors = tone_colors(tone);
            assert!(INK.contrast(colors.top) > 9.0, "{tone:?} top contrast");
            assert!(INK.contrast(colors.bottom) > 7.0, "{tone:?} bottom contrast");
        }
    }

    #[test]
    fn transition_cues_are_bounded_and_leave_silent_space_between_shots() {
        let timeline: Timeline = serde_json::from_value(serde_json::json!({
            "script_hash": "x", "voice": "audio/voice.wav", "voice_fingerprint": "x",
            "duration_sec": 2.0, "width": 720, "height": 1280, "fps": 24, "subtitles": [],
            "scenes": [{
                "id":"S1","index":0,"headline":"一","narration":"一","visual_points":[],
                "start_sec":0.0,"end_sec":1.0,"speech_end_sec":1.0,"duration_sec":1.0
            }]
        })).unwrap();
        let pcm = sfx_pcm(&timeline, 2.0, &[0.5]);
        assert_eq!(pcm.len(), 2 * 48_000 * 4);
        let peak = pcm.chunks_exact(2).map(|p| i16::from_le_bytes([p[0], p[1]]) as i32).map(i32::abs).max().unwrap();
        assert!(peak > 500 && peak < 12_000, "peak={peak}");
        let peak_between = |a: f64, b: f64| {
            let start = (a * 48_000.0) as usize * 4;
            let end = (b * 48_000.0) as usize * 4;
            pcm[start..end]
                .chunks_exact(2)
                .map(|p| i16::from_le_bytes([p[0], p[1]]) as i32)
                .map(i32::abs)
                .max()
                .unwrap()
        };
        assert_eq!(peak_between(0.38, 0.48), 0);
        assert!(peak_between(0.50, 0.55) > 300, "internal beat tick missing");
        let tail = &pcm[48_000 * 4..];
        assert!(tail.chunks_exact(2).all(|p| i16::from_le_bytes([p[0], p[1]]) == 0));
    }

    #[test]
    fn sapi_viseme_events_shape_mouths_and_fall_back_when_missing_or_invalid() {
        let dir = tempfile::tempdir().unwrap();
        let viseme_path = dir.path().join("visemes.json");
        std::fs::write(
            &viseme_path,
            r#"{"events":[
                {"viseme":0,"start_ms":0,"duration_ms":100},
                {"viseme":2,"start_ms":100,"duration_ms":200},
                {"viseme":6,"start_ms":300,"duration_ms":120},
                {"viseme":21,"start_ms":420,"duration_ms":80}
            ]}"#,
        )
        .unwrap();
        let track = viseme_mouth_track(&viseme_path, 10, 10).expect("valid viseme track");
        // 50 ms: silence; 150/250 ms: open aa; 350 ms: narrow/wide iy; 450 ms: p/b/m closure.
        assert!(track[0].open < 0.05);
        assert!(track[1].open > 0.65 && track[2].open > 0.80);
        assert!(track[2].spread > 0.55);
        assert!(track[3].open < track[2].open, "iy closes more than aa");
        assert!(track[3].spread > track[2].spread, "iy widens more than aa");
        assert!(track[4].open < 0.30, "bilabial closure should close the jaw");
        assert!(track[9].open < 0.08, "trailing silence closes the mouth");

        let missing_wav = dir.path().join("missing.wav");
        let invalid_json = dir.path().join("invalid.json");
        std::fs::write(&invalid_json, "not json").unwrap();
        assert!(mouth_track_with_visemes(&missing_wav, &invalid_json, 24, 24).is_err());
        assert!(mouth_track_with_visemes(&missing_wav, &viseme_path, 24, 24).is_ok());
    }
}

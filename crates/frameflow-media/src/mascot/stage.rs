//! Stage scenes for the presenter: the host stands to one side while
//! program-drawn objects (cards, labels, app tiles, arrows, checklists...)
//! accumulate on the other side, one per narration beat. This is the
//! explainer grammar of a reference screencast: the picture changes every
//! couple of seconds without cutting, and no image model has to draw text.
//!
//! Objects are plain vector shapes and real type, so they are deterministic,
//! legible and never contain hallucinated wording. The asking companion
//! (`buddy`) only enters for the scenes it narrates, with its own mouth
//! track; the host listens with a closed mouth.

use super::*;
use frameflow_core::models::StageElement;

const PAPER: Rgb = Rgb(250, 246, 231);
const PAPER_LINE: Rgb = Rgb(208, 192, 158);
const PAPER_INK: Rgb = Rgb(40, 36, 32);
const HILITE: Rgb = Rgb(216, 70, 44);
const CHIP: Rgb = Rgb(243, 198, 62);
const TAB: Rgb = Rgb(150, 204, 84);
const TILE_INK: Rgb = Rgb(255, 255, 255);
const CHECK_GREEN: Rgb = Rgb(64, 158, 96);
const BLOB_PINK: Rgb = Rgb(243, 160, 180);
const BLOB_LINE: Rgb = Rgb(206, 112, 138);
const GAUGE_BG: Rgb = Rgb(34, 32, 30);
const MONITOR: Rgb = Rgb(46, 60, 74);

/// Split `*highlighted*` spans from plain text.
fn spans(text: &str) -> Vec<(String, bool)> {
    let mut out: Vec<(String, bool)> = Vec::new();
    let mut current = String::new();
    let mut highlighted = false;
    for ch in text.chars() {
        if ch == '*' {
            if !current.is_empty() {
                out.push((std::mem::take(&mut current), highlighted));
            }
            highlighted = !highlighted;
            continue;
        }
        current.push(ch);
    }
    if !current.is_empty() {
        out.push((current, highlighted));
    }
    out
}

fn side_min(e: f32) -> f32 {
    e * 0.9
}

fn plain(text: &str) -> String {
    text.chars().filter(|c| *c != '*').collect()
}

/// Draw one line, highlighting marked spans in the accent colour. Returns the
/// drawn width so callers can centre the line.
fn rich_line(
    engine: &mut TextEngine,
    canvas: &mut Pixmap,
    text: &str,
    weight: Weight,
    px: f32,
    left: f32,
    baseline: f32,
    ink: Rgb,
    opacity: f32,
) -> f32 {
    let parts = spans(text);
    let width: f32 = parts
        .iter()
        .map(|(part, _)| engine.measure(part, weight, px, 0.0))
        .sum();
    let mut x = left;
    for (part, highlighted) in parts {
        engine.draw_line(
            canvas,
            &part,
            weight,
            px,
            x,
            baseline,
            if highlighted { HILITE } else { ink },
            0.0,
            opacity,
        );
        x += engine.measure(&part, weight, px, 0.0);
    }
    width
}

fn ease_out_back(p: f32) -> f32 {
    let x = p.clamp(0.0, 1.0) - 1.0;
    1.0 + 2.70158 * x * x * x + 1.70158 * x * x
}

fn alpha_scale(local_t: f32, at: f32, duration: f32) -> Option<(f32, f32)> {
    if duration <= 0.0 {
        return None;
    }
    let appeared = local_t - at * duration;
    if appeared < 0.0 {
        return None;
    }
    let p = (appeared / 0.34).min(1.0);
    // 0.86 -> 1.0 with a small overshoot, fading in over the first half.
    Some(((p * 2.2).min(1.0), 0.86 + 0.14 * ease_out_back(p)))
}

/// Where the host and the stage area sit for a stage scene.
pub(super) struct StageLayout {
    pub wide: bool,
    pub host_cx: f32,
    pub base_y: f32,
    pub host_h: f32,
    pub stage_left: f32,
    pub stage_top: f32,
    pub stage_w: f32,
    pub stage_h: f32,
}

pub(super) fn stage_layout(geom: &Geometry, pill: Option<&Pill>) -> StageLayout {
    let u = geom.u;
    let wide = landscape(geom.w, geom.h);
    let caption_top = pill.map(|p| p.top).unwrap_or(geom.pill_bottom - 82.0 * u);
    let base_y = (caption_top - 8.0 * u).max(geom.hf * 0.52);
    if wide {
        let host_cx = geom.wf * 0.275;
        let stage_left = geom.wf * 0.47;
        let stage_w = (geom.margin + geom.content_w - stage_left).max(260.0 * u);
        let stage_top = geom.rule_y + 12.0 * u;
        let stage_h = (caption_top - 14.0 * u - stage_top).max(120.0 * u);
        StageLayout {
            wide,
            host_cx,
            base_y,
            host_h: (geom.hf * 0.62).min((base_y - stage_top).max(geom.hf * 0.30)),
            stage_left,
            stage_top,
            stage_w,
            stage_h,
        }
    } else {
        let host_cx = geom.margin + geom.content_w * 1.02;
        let stage_left = geom.margin;
        let stage_w = geom.content_w * 0.56;
        let stage_top = geom.rule_y + 12.0 * u;
        let stage_h = (caption_top - 14.0 * u - stage_top).max(240.0 * u);
        StageLayout {
            wide,
            host_cx,
            base_y,
            host_h: (geom.hf * 0.42).min((base_y - stage_top).max(geom.hf * 0.26)),
            stage_left,
            stage_top,
            stage_w,
            stage_h,
        }
    }
}

/// Draw one stage object. `(x, y)` is its top-left in the stage area.
fn draw_element(
    engine: &mut TextEngine,
    canvas: &mut Pixmap,
    element: &StageElement,
    x: f32,
    y: f32,
    w: f32,
    e: f32,
    opacity: f32,
    scale: f32,
) {
    let text = element.text.as_str();
    let (fill, line, ink) = (PAPER, PAPER_LINE, PAPER_INK);
    match element.kind.as_str() {
        "card" => {
            let px = e * 0.30 * scale;
            let inner = (w - e * 0.36).max(40.0) * scale;
            let block = engine.layout(&plain(text), Weight::Bold, px, 0.0, inner, 1.22);
            let h = block.height() + e * 0.36 * scale;
            fill_round_rect(canvas, x, y + 4.0 * scale, w * scale, h, e * 0.10 * scale, Rgb(91, 63, 39).alpha(0.10 * opacity));
            fill_round_rect(canvas, x, y, w * scale, h, e * 0.10 * scale, fill.rgba(252));
            stroke_round_rect(canvas, x, y, w * scale, h, e * 0.10 * scale, line.alpha(0.95 * opacity), 2.2 * scale);
            let top = y + (h - block.height()) * 0.5;
            for (i, line) in block.lines.iter().enumerate() {
                let baseline = top + i as f32 * block.line_height + block.px * BASELINE_RATIO;
                let left = x + (w * scale - line.width) * 0.5;
                rich_line(engine, canvas, &line.text, block.weight, block.px, left, baseline, ink, opacity);
            }
        }
        "chip" | "counter" => {
            let big = element.kind == "counter";
            let mut px = (if big { e * 0.62 } else { e * 0.40 }) * scale;
            let mut text_w = engine.measure(&plain(text), Weight::Bold, px, 0.0);
            while px > e * 0.18 && text_w > w * scale - e * 0.36 * scale {
                px *= 0.92;
                text_w = engine.measure(&plain(text), Weight::Bold, px, 0.0);
            }
            let tab = e * 0.10 * scale;
            let h = (if big { e * 0.95 } else { e * 0.72 }) * scale;
            let cw = (text_w + e * 0.42 * scale).min(w * scale).max(side_min(e));
            fill_round_rect(canvas, x, y, cw, h, e * 0.05 * scale, CHIP.rgba(250));
            fill_rect_rgba(canvas, x, y, tab, h, TAB.rgba(240));
            rich_line(
                engine,
                canvas,
                text,
                Weight::Bold,
                px,
                x + (cw - text_w) * 0.5 + tab * 0.3,
                y + (h - px) * 0.5 + px * BASELINE_RATIO,
                PAPER_INK,
                opacity,
            );
        }
        "app" => {
            let side = (e * 0.92).min(w) * scale;
            let colours: [(&str, Rgb); 5] = [
                ("ps", Rgb(12, 42, 110)),
                ("ai", Rgb(120, 60, 12)),
                ("ae", Rgb(58, 38, 120)),
                ("bl", Rgb(226, 112, 24)),
                ("pr", Rgb(110, 28, 40)),
            ];
            let key = plain(text).to_ascii_lowercase().replace([' ', '.'], "");
            let colour = colours
                .iter()
                .find(|(name, _)| key.starts_with(name))
                .map(|(_, colour)| *colour)
                .unwrap_or(Rgb(52, 74, 96));
            fill_round_rect(canvas, x, y, side, side, e * 0.12 * scale, colour.rgba(255));
            let px = side * 0.42;
            let label = plain(text);
            let label_w = engine.measure(&label, Weight::Bold, px, 0.0);
            engine.draw_line(
                canvas,
                &label,
                Weight::Bold,
                px,
                x + (side - label_w) * 0.5,
                y + side * 0.5 + px * BASELINE_RATIO * 0.8,
                TILE_INK,
                0.0,
                opacity,
            );
        }
        "blob" | "monitor" => {
            let side = (e * 1.05).min(w * 1.2) * scale;
            if element.kind == "blob" {
                let cx = x + side * 0.5;
                let cy = y + side * 0.5;
                fill_ellipse_px(canvas, cx - side * 0.18, cy, side * 0.34, side * 0.40, BLOB_PINK.rgba(250));
                fill_ellipse_px(canvas, cx + side * 0.18, cy, side * 0.34, side * 0.40, BLOB_PINK.rgba(250));
                stroke_ellipse_px(canvas, cx, cy, side * 0.5, side * 0.40, BLOB_LINE.alpha(0.8 * opacity), 2.0 * scale);
                for dx in [-0.16, 0.16] {
                    fill_ellipse_px(canvas, cx + side * dx, cy + side * 0.02, side * 0.035, side * 0.05, EYE.alpha(opacity));
                }
            } else {
                fill_round_rect(canvas, x + side * 0.08, y + side * 0.18, side * 0.84, side * 0.58, e * 0.06 * scale, MONITOR.rgba(255));
                fill_round_rect(canvas, x + side * 0.16, y + side * 0.26, side * 0.68, side * 0.40, e * 0.04 * scale, Rgb(36, 52, 66).rgba(255));
                fill_circle(canvas, x + side * 0.5, y + side * 0.46, side * 0.05, CHIP.alpha(opacity));
                fill_rect_rgba(canvas, x + side * 0.44, y + side * 0.76, side * 0.12, side * 0.10, MONITOR.rgba(255));
                fill_rect_rgba(canvas, x + side * 0.28, y + side * 0.86, side * 0.44, side * 0.06, MONITOR.rgba(255));
            }
        }
        "arrow" => {
            let cy = y + e * 0.32;
            let (x0, x1) = (x, x + w * scale);
            let color = CHIP.alpha(opacity);
            let (x0, x1) = (x0.min(x1), x0.max(x1));
            if let Some(mut pb) = Some(PathBuilder::new()) {
                pb.move_to(x0, cy);
                pb.line_to(x1 - e * 0.12, cy);
                if let Some(path) = pb.finish() {
                    stroke_path_px(canvas, &path, color, e * 0.05);
                }
                let mut head = PathBuilder::new();
                head.move_to(x1 - e * 0.16, cy - e * 0.12);
                head.line_to(x1, cy);
                head.line_to(x1 - e * 0.16, cy + e * 0.12);
                head.close();
                if let Some(path) = head.finish() {
                    fill_path_px(canvas, &path, color);
                }
            }
        }
        "check" => {
            let mut px = e * 0.36 * scale;
            while px > e * 0.18
                && engine.measure(&plain(text), Weight::Bold, px, 0.0) > w * scale - e * 0.5 * scale
            {
                px *= 0.92;
            }
            let label = plain(text);
            let label_w = engine.measure(&label, Weight::Bold, px, 0.0);
            let box_side = px * 0.95;
            let top = y + (px - box_side) * 0.5 + px * 0.1;
            stroke_round_rect(canvas, x, top, box_side, box_side, box_side * 0.2, CHECK_GREEN.alpha(opacity), 2.4 * scale);
            let mut tick = PathBuilder::new();
            let (tx, ty) = (x + box_side * 0.22, top + box_side * 0.52);
            tick.move_to(tx, ty);
            tick.line_to(tx + box_side * 0.24, ty + box_side * 0.26);
            tick.line_to(tx + box_side * 0.72, ty - box_side * 0.34);
            if let Some(path) = tick.finish() {
                stroke_path_px(canvas, &path, CHECK_GREEN.alpha(opacity), 3.0 * scale);
            }
            engine.draw_line(canvas, &label, Weight::Bold, px, x + box_side + e * 0.16, y + px * 0.5 + px * BASELINE_RATIO * 0.9, PAPER_INK, 0.0, opacity);
        }
        "gauge" => {
            let px = e * 0.32 * scale;
            let label = plain(text);
            let label_w = engine.measure(&label, Weight::Bold, px, 0.0);
            let bar_h = e * 0.34 * scale;
            let bar_w = w.min(label_w.max(e * 0.8)) * scale;
            fill_round_rect(canvas, x, y, bar_w, bar_h, e * 0.06 * scale, GAUGE_BG.rgba(235));
            let fill = (bar_w * 0.42).max(px);
            fill_round_rect(canvas, x + e * 0.04 * scale, y + e * 0.04 * scale, (fill - e * 0.08 * scale).max(1.0), bar_h - e * 0.08 * scale, e * 0.03 * scale, CHECK_GREEN.rgba(255));
            engine.draw_line(canvas, &label, Weight::Bold, px, x + (bar_w - label_w) * 0.5, y + bar_h + e * 0.30 * scale + px * BASELINE_RATIO, MUTED_INK, 0.0, opacity);
        }
        "stack" => {
            let side = (e * 0.95).min(w) * scale;
            for i in 0..3 {
                let offset = i as f32 * e * 0.10 * scale;
                fill_round_rect(canvas, x + offset, y + offset, side, side * 0.72, e * 0.04 * scale, PAPER.rgba(250));
                stroke_round_rect(canvas, x + offset, y + offset, side, side * 0.72, e * 0.04 * scale, PAPER_LINE.alpha(opacity), 1.8 * scale);
            }
        }
        _ => {
            // `label` and anything unknown: plain emphasized text.
            let mut px = e * 0.34 * scale;
            let mut tw = engine.measure(&plain(text), Weight::Bold, px, 0.0);
            while px > e * 0.18 && tw > w * scale {
                px *= 0.92;
                tw = engine.measure(&plain(text), Weight::Bold, px, 0.0);
            }
            let left = x;
            let _ = tw;
            rich_line(engine, canvas, text, Weight::Bold, px, left, y + px * BASELINE_RATIO, HILITE, opacity);
        }
    }
}
/// Paint a scene that carries stage objects and/or a companion question. The
/// host stands to one side, objects accumulate on the other, and the
/// companion only appears for the scenes it narrates.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw(
    engine: &mut TextEngine,
    geom: &Geometry,
    scene: &SceneRender,
    presenter: &PresenterScene,
    time: f32,
    local_t: f32,
    duration: f32,
    pill: Option<(&Pill, f32)>,
    mouth: MouthShape,
    canvas: &mut Pixmap,
) {
    let directing = scene
        .directing
        .as_ref()
        .expect("stage scenes carry directing");
    paint_world(canvas, geom, time, presenter.tone);
    let pill_ref = pill.as_ref().map(|(p, _)| *p);
    let layout = stage_layout(geom, pill_ref);
    let duration = duration.max(0.001);
    let t = (local_t / duration).clamp(0.0, 1.0);
    let buddy_speaks = directing.buddy_speaks();
    let closed = MouthShape { open: 0.0, spread: 0.0 };

    // 1. Stage objects, revealed one narration beat at a time.
    if !directing.stage.is_empty() {
        let e = layout.stage_h / 6.0;
        for element in &directing.stage {
            if element.hide_at.is_some_and(|hide| t >= hide) {
                continue;
            }
            let Some((alpha, scale)) = alpha_scale(local_t, element.show_at, duration) else {
                continue;
            };
            let x = layout.stage_left + element.x * layout.stage_w;
            let y = layout.stage_top + element.y * layout.stage_h;
            draw_element(engine, canvas, element, x, y, element.w * layout.stage_w, e, alpha, scale);
        }
    }

    // 2. The companion asks its question with its own mouth and a speech card.
    if buddy_speaks {
        let k = geom.hf * 1.05 / 466.0;
        let buddy_cx = if layout.wide { geom.wf * 0.46 } else { geom.margin + geom.content_w * 0.17 };
        let buddy_base = (layout.base_y - 4.0 * geom.u).max(layout.stage_top + 150.0 * k);
        let question = scene.headline.trim();
        if !question.is_empty() {
            let px = 42.0 * geom.u;
            let block = engine.layout(question, Weight::Bold, px, 0.0, layout.stage_w * 0.92, 1.2);
            let w = block.max_width() + 44.0 * geom.u;
            let h = block.height() + 26.0 * geom.u;
            let left = (buddy_cx - w * 0.5).clamp(geom.margin, geom.margin + geom.content_w - w);
            let top = (buddy_base - 120.0 * k - h - 10.0 * geom.u).max(layout.stage_top);
            fill_round_rect(canvas, left, top, w, h, 14.0 * geom.u, BUBBLE.rgba(252));
            stroke_round_rect(canvas, left, top, w, h, 14.0 * geom.u, BUBBLE_LINE.rgba(235), 2.2 * geom.u);
            engine.draw_block(canvas, &block, 0.0, top + 13.0 * geom.u, INK, 1.0, Some(left + w * 0.5));
            // A small tail points from the card down to the speaker.
            let mut tail = PathBuilder::new();
            tail.move_to(buddy_cx - 9.0 * geom.u, top + h - 1.0);
            tail.line_to(buddy_cx + 9.0 * geom.u, top + h - 1.0);
            tail.line_to(buddy_cx, top + h + 13.0 * geom.u);
            tail.close();
            if let Some(path) = tail.finish() {
                fill_path_px(canvas, &path, BUBBLE.rgba(252));
                stroke_path_px(canvas, &path, BUBBLE_LINE.rgba(235), 2.0 * geom.u);
            }
        }
        draw_buddy(canvas, buddy_cx, buddy_base, k, time, local_t, mouth, Mood::Curious, scene.index, 0.4);
    }

    // 3. The host: reacts to each reveal, listens while the companion asks.
    let since = directing
        .stage
        .iter()
        .filter(|element| element.show_at <= t)
        .map(|element| local_t - element.show_at * duration)
        .fold(f32::INFINITY, f32::min);
    let within = if buddy_speaks || since.is_infinite() { 1.0 } else { (since / 0.24).clamp(0.0, 1.0) };
    let mut art = Art {
        canvas,
        cx: layout.host_cx,
        base: layout.base_y,
        k: layout.host_h / 466.0,
        op: 1.0,
    };
    draw_character(
        &mut art,
        time,
        local_t,
        if buddy_speaks { closed } else { mouth },
        presenter.gesture,
        if buddy_speaks { Mood::Curious } else { presenter.mood },
        scene.index,
        0,
        within,
    );

    // 4. Disclosure and the shared caption.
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
            geom.rule_y + 6.0 * geom.u + px,
            MUTED_INK,
            0.0,
            ((3.0 - time) * 4.0).min(1.0),
        );
    }
    if let Some(pill) = pill {
        super::super::draw_caption_pill(engine, geom, scene, pill, canvas);
    }
}

//! Drawing primitives and procedural background art on top of tiny-skia.

use crate::color::{with_alpha, Rgb, Rgba};
use crate::theme::Palette;
use std::f32::consts::{PI, TAU};
use tiny_skia::{
    BlendMode, Color, FillRule, FilterQuality, GradientStop, IntSize, LineCap, LineJoin,
    LinearGradient, Paint, Path, PathBuilder, Pixmap, PixmapPaint, Point, Rect, Shader, SpreadMode,
    Stroke, Transform,
};

pub(crate) fn rounded_rect_path(x: f32, y: f32, w: f32, h: f32, radius: f32) -> Option<Path> {
    if !(w > 0.0 && h > 0.0) || !x.is_finite() || !y.is_finite() {
        return None;
    }
    let r = radius.max(0.0).min(w * 0.5).min(h * 0.5);
    let mut pb = PathBuilder::new();
    if r <= 0.01 {
        pb.push_rect(Rect::from_xywh(x, y, w, h)?);
        return pb.finish();
    }
    // Two mirrored cubics approximate CSS superellipse(1.5). The controls
    // at each straight edge are collinear (zero curvature), and reflection
    // across the diagonal matches both tangent and curvature at the join.
    let a = 0.66 * r;
    let b = 0.44 * r;
    let d = 0.22 * r;
    let right = x + w;
    let bottom = y + h;
    pb.move_to(x + r, y);
    pb.line_to(right - r, y);
    pb.cubic_to(right - a, y, right - b, y, right - d, y + d);
    pb.cubic_to(right, y + b, right, y + a, right, y + r);
    pb.line_to(right, bottom - r);
    pb.cubic_to(right, bottom - a, right, bottom - b, right - d, bottom - d);
    pb.cubic_to(right - b, bottom, right - a, bottom, right - r, bottom);
    pb.line_to(x + r, bottom);
    pb.cubic_to(x + a, bottom, x + b, bottom, x + d, bottom - d);
    pb.cubic_to(x, bottom - b, x, bottom - a, x, bottom - r);
    pb.line_to(x, y + r);
    pb.cubic_to(x, y + a, x, y + b, x + d, y + d);
    pb.cubic_to(x + b, y, x + a, y, x + r, y);
    pb.close();
    pb.finish()
}

/// Fit a single line to a measured box, using a real glyph boundary. Covers
/// both feed headlines and captions; no character-count approximation.
pub(crate) fn fit_line(
    engine: &crate::text::TextEngine,
    text: &str,
    weight: crate::text::Weight,
    px: f32,
    tracking: f32,
    max_width: f32,
) -> crate::text::Line {
    // Every caller has already removed content, so the visible ellipsis is
    // mandatory even when the surviving fragment itself fits.
    let suffix_width = engine.measure("…", weight, px, tracking);
    let chars: Vec<char> = text.chars().collect();
    let (mut low, mut high) = (0usize, chars.len());
    while low < high {
        let mid = (low + high + 1) / 2;
        let prefix: String = chars[..mid].iter().collect();
        if engine.measure(prefix.trim_end(), weight, px, tracking) + suffix_width
            <= max_width + 0.01
        {
            low = mid;
        } else {
            high = mid - 1;
        }
    }
    let mut out: String = chars[..low].iter().collect();
    if out.is_empty() && !chars.is_empty() {
        out.push(chars[0]);
    }
    out = out.trim_end().to_string();
    out.push('…');
    let width = engine.measure(&out, weight, px, tracking);
    crate::text::Line { text: out, width }
}

fn solid_paint(color: Rgba, anti_alias: bool) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.anti_alias = anti_alias;
    paint.shader = Shader::SolidColor(color.color());
    paint
}

pub(crate) fn linear_shader(
    start: (f32, f32),
    end: (f32, f32),
    stops: Vec<(f32, Color)>,
) -> Option<Shader<'static>> {
    let stops = stops
        .into_iter()
        .map(|(position, color)| GradientStop::new(position, color))
        .collect::<Vec<_>>();
    LinearGradient::new(
        Point::from_xy(start.0, start.1),
        Point::from_xy(end.0, end.1),
        stops,
        SpreadMode::Pad,
        Transform::identity(),
    )
}

pub(crate) fn radial_shader(
    cx: f32,
    cy: f32,
    radius: f32,
    stops: Vec<(f32, Color)>,
) -> Option<Shader<'static>> {
    let stops = stops
        .into_iter()
        .map(|(position, color)| GradientStop::new(position, color))
        .collect::<Vec<_>>();
    tiny_skia::RadialGradient::new(
        Point::from_xy(cx, cy),
        Point::from_xy(cx, cy),
        radius.max(0.01),
        stops,
        SpreadMode::Pad,
        Transform::identity(),
    )
}

/// Solid axis-aligned rectangle (no anti-aliasing needed for pixel-aligned
/// fills, and it is measurably faster for the top progress track).
pub(crate) fn fill_rect_rgba(pix: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, color: Rgba) {
    if color.3 == 0 || !(w > 0.0 && h > 0.0) {
        return;
    }
    if let Some(rect) = Rect::from_xywh(x, y, w, h) {
        let paint = solid_paint(color, false);
        pix.fill_rect(rect, &paint, Transform::identity(), None);
    }
}

pub(crate) fn fill_round_rect(
    pix: &mut Pixmap,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    radius: f32,
    color: Rgba,
) {
    if color.3 == 0 {
        return;
    }
    if let Some(path) = rounded_rect_path(x, y, w, h, radius) {
        let paint = solid_paint(color, true);
        pix.fill_path(
            &path,
            &paint,
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }
}

pub(crate) fn fill_round_rect_shader(
    pix: &mut Pixmap,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    radius: f32,
    shader: Shader<'static>,
) {
    if let Some(path) = rounded_rect_path(x, y, w, h, radius) {
        let mut paint = Paint::default();
        paint.anti_alias = true;
        paint.shader = shader;
        pix.fill_path(
            &path,
            &paint,
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }
}

pub(crate) fn stroke_round_rect(
    pix: &mut Pixmap,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    radius: f32,
    color: Rgba,
    width: f32,
) {
    if color.3 == 0 || width <= 0.0 {
        return;
    }
    if let Some(path) = rounded_rect_path(x, y, w, h, radius) {
        let paint = solid_paint(color, true);
        let stroke = Stroke {
            width,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Stroke::default()
        };
        pix.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
    }
}

pub(crate) fn fill_circle(pix: &mut Pixmap, cx: f32, cy: f32, radius: f32, color: Rgba) {
    if color.3 == 0 || !(radius > 0.0) {
        return;
    }
    if let Some(path) = PathBuilder::from_circle(cx, cy, radius) {
        let paint = solid_paint(color, true);
        pix.fill_path(
            &path,
            &paint,
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }
}

pub(crate) fn stroke_circle(
    pix: &mut Pixmap,
    cx: f32,
    cy: f32,
    radius: f32,
    color: Rgba,
    width: f32,
) {
    if color.3 == 0 || !(radius > 0.0) || width <= 0.0 {
        return;
    }
    if let Some(path) = PathBuilder::from_circle(cx, cy, radius) {
        let paint = solid_paint(color, true);
        let stroke = Stroke {
            width,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Stroke::default()
        };
        pix.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
    }
}

// ---------------------------------------------------------------------------
// Procedural background
// ---------------------------------------------------------------------------

/// Base theme gradient. The second stop is slightly off-center so no two
/// aspect ratios produce a flat, mechanical fill.
pub(crate) fn paint_gradient_bg(pix: &mut Pixmap, palette: &Palette) {
    let w = pix.width() as f32;
    let h = pix.height() as f32;
    let shader = linear_shader(
        (0.0, 0.0),
        (w * 0.42, h),
        vec![
            (0.0, palette.bg_top.color()),
            (0.50, palette.bg_mid.color()),
            (1.0, palette.bg_bottom.color()),
        ],
    );
    if let Some(rect) = Rect::from_xywh(0.0, 0.0, w, h) {
        let mut paint = Paint::default();
        paint.shader = shader.unwrap_or(Shader::SolidColor(palette.bg_mid.color()));
        pix.fill_rect(rect, &paint, Transform::identity(), None);
    }
    // A faint vertical lift at the very top adds depth without a visible seam.
    let sheen = linear_shader(
        (0.0, 0.0),
        (0.0, h * 0.35),
        vec![
            (
                0.0,
                with_alpha(
                    if palette.is_dark {
                        Rgb::WHITE
                    } else {
                        Rgb::WHITE
                    },
                    0.035,
                ),
            ),
            (1.0, with_alpha(Rgb::WHITE, 0.0)),
        ],
    );
    if let (Some(shader), Some(rect)) = (sheen, Rect::from_xywh(0.0, 0.0, w, h * 0.35)) {
        let mut paint = Paint::default();
        paint.shader = shader;
        pix.fill_rect(rect, &paint, Transform::identity(), None);
    }
}

/// Hairline grid aligned to the text margins. Only ever painted once per
/// scene plate, never per frame.
pub(crate) fn paint_fine_grid(
    pix: &mut Pixmap,
    palette: &Palette,
    u: f32,
    margin: f32,
    top: f32,
    bottom: f32,
) {
    if palette.grid.3 == 0 {
        return;
    }
    let w = pix.width() as f32;
    let step = 132.0 * u;
    if step < 16.0 || bottom <= top {
        return;
    }
    let line = (1.0 * u).max(0.65);
    let mut x = margin;
    while x < w - margin + 0.5 {
        fill_rect_rgba(pix, x.round(), top, line, bottom - top, palette.grid);
        x += step;
    }
    let mut y = top + step * 0.72;
    while y < bottom {
        fill_rect_rgba(pix, margin, y.round(), w - margin * 2.0, line, palette.grid);
        y += step;
    }
}

/// A small dot matrix in the top-right breathing space. `cols` x `rows` dots.
pub(crate) fn paint_dot_matrix(
    pix: &mut Pixmap,
    palette: &Palette,
    u: f32,
    right: f32,
    top: f32,
    cols: usize,
    rows: usize,
) {
    if palette.dot.3 == 0 {
        return;
    }
    let gap = 23.0 * u;
    let radius = (1.75 * u).max(0.75);
    for row in 0..rows {
        for col in 0..cols {
            let cx = right - (cols - 1 - col) as f32 * gap;
            let cy = top + row as f32 * gap;
            fill_circle(pix, cx, cy, radius, palette.dot);
        }
    }
}

/// Deterministic triangular-distribution film grain. Keeps large dark
/// gradients from looking like flat vector fills and dampens banding.
pub(crate) fn apply_grain(pix: &mut Pixmap, amplitude: f32, seed: u64) {
    if amplitude <= 0.05 {
        return;
    }
    let mut state = seed ^ 0xA076_1D64_78BD_642F;
    for px in pix.data_mut().chunks_exact_mut(4) {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        let a = ((state >> 40) & 0xFF) as f32 / 255.0;
        let b = ((state >> 16) & 0xFF) as f32 / 255.0;
        let n = (a + b - 1.0) * amplitude;
        px[0] = (px[0] as f32 + n).clamp(0.0, 255.0) as u8;
        px[1] = (px[1] as f32 + n).clamp(0.0, 255.0) as u8;
        px[2] = (px[2] as f32 + n).clamp(0.0, 255.0) as u8;
    }
}

// ---------------------------------------------------------------------------
// Animated glows and orbit line-work
// ---------------------------------------------------------------------------

/// Pre-render a soft radial glow sprite (premultiplied RGBA) with a tiny
/// amount of alpha dithering. Blitting this 1:1 each frame is much cheaper
/// than evaluating a large radial gradient per frame, and the bokeh can drift
/// by integer pixels without visible stepping.
pub(crate) fn build_orb_sprite(
    radius_px: f32,
    color: Rgb,
    alpha: f32,
    seed: u64,
) -> Option<Pixmap> {
    if alpha <= 0.002 || radius_px < 2.0 {
        return None;
    }
    let d = ((radius_px * 2.0).round() as u32).max(4);
    let mut data = vec![0u8; (d as usize) * (d as usize) * 4];
    let center = (d as f32 - 1.0) * 0.5;
    let radius = d as f32 * 0.5;
    let mut state = seed ^ 0x9E37_79B9_7F4A_7C15;
    for y in 0..d {
        for x in 0..d {
            let dx = (x as f32 + 0.5 - center) / radius;
            let dy = (y as f32 + 0.5 - center) / radius;
            let dist2 = dx * dx + dy * dy;
            if dist2 >= 1.0 {
                continue;
            }
            let falloff = (1.0 - dist2).powf(1.85);
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let jitter = ((state >> 40) as f32 / 16_777_216.0 - 0.5) * (0.9 / 255.0);
            let a = (alpha * falloff + jitter).clamp(0.0, 1.0);
            let aq = (a * 255.0).round() as f32 / 255.0;
            let idx = ((y as usize * d as usize + x as usize) * 4) as usize;
            data[idx] = (color.0 as f32 * aq).round() as u8;
            data[idx + 1] = (color.1 as f32 * aq).round() as u8;
            data[idx + 2] = (color.2 as f32 * aq).round() as u8;
            data[idx + 3] = (aq * 255.0).round() as u8;
        }
    }
    Pixmap::from_vec(data, IntSize::from_wh(d, d)?)
}

/// Blit an orb sprite so that its soft center lands on `(cx, cy)`.
pub(crate) fn blit_orb(pix: &mut Pixmap, sprite: &Pixmap, cx: f32, cy: f32) {
    let d = sprite.width() as f32;
    let x = (cx - d * 0.5).round() as i32;
    let y = (cy - d * 0.5).round() as i32;
    pix.draw_pixmap(
        x,
        y,
        sprite.as_ref(),
        &PixmapPaint {
            opacity: 1.0,
            blend_mode: BlendMode::SourceOver,
            quality: FilterQuality::Nearest,
        },
        Transform::identity(),
        None,
    );
}

pub(crate) fn arc_into(pb: &mut PathBuilder, cx: f32, cy: f32, r: f32, a0: f32, a1: f32, steps: usize) {
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let ang = a0 + (a1 - a0) * t;
        let (sin, cos) = ang.sin_cos();
        let x = cx + r * cos;
        let y = cy + r * sin;
        if i == 0 {
            pb.move_to(x, y);
        } else {
            pb.line_to(x, y);
        }
    }
}

pub(crate) fn stroke_path_aa(pix: &mut Pixmap, path: &Path, color: Rgba, width: f32, round_caps: bool) {
    let mut paint = Paint::default();
    paint.anti_alias = true;
    paint.shader = Shader::SolidColor(color.color());
    let stroke = Stroke {
        width,
        line_cap: if round_caps {
            LineCap::Round
        } else {
            LineCap::Butt
        },
        line_join: LineJoin::Round,
        ..Stroke::default()
    };
    pix.stroke_path(path, &paint, &stroke, Transform::identity(), None);
}

/// The slow orbital line-work: three dashed outer arcs, two hairline inner
/// rings and a bright planet dot. Rotation is driven by global time; each
/// scene offsets the phase so consecutive scenes feel related yet distinct.
pub(crate) fn draw_orbit(
    pix: &mut Pixmap,
    cx: f32,
    cy: f32,
    r: f32,
    rotation: f32,
    palette: &Palette,
    u: f32,
) {
    if r < 10.0 {
        return;
    }
    let stroke = (2.3 * u).max(1.1);
    let color = palette.ring_color;
    let mut pb = PathBuilder::new();
    for k in 0..3 {
        let a0 = rotation + k as f32 * TAU / 3.0;
        let a1 = a0 + TAU * 0.19;
        arc_into(&mut pb, cx, cy, r, a0, a1, 40);
    }
    if let Some(path) = pb.finish() {
        stroke_path_aa(
            pix,
            &path,
            color.rgba((palette.ring_alpha * 255.0).round() as u8),
            stroke,
            true,
        );
    }
    if let Some(path) = PathBuilder::from_circle(cx, cy, r * 0.64) {
        stroke_path_aa(
            pix,
            &path,
            color.rgba((palette.ring_alpha * 0.52 * 255.0).round() as u8),
            stroke * 0.8,
            false,
        );
    }
    if let Some(path) = PathBuilder::from_circle(cx, cy, r * 0.38) {
        stroke_path_aa(
            pix,
            &path,
            color.rgba((palette.ring_alpha * 0.26 * 255.0).round() as u8),
            stroke * 0.7,
            false,
        );
    }
    // Planet dot riding the outer ring.
    let dot_angle = rotation * 1.32 + 0.55;
    let (sn, cs) = dot_angle.sin_cos();
    let dx = cx + r * cs;
    let dy = cy + r * sn;
    let dot_r = (7.0 * u).max(2.0);
    fill_circle(
        pix,
        dx,
        dy,
        dot_r * 2.8,
        Rgba::from_rgb(palette.orbit_dot, 32),
    );
    fill_circle(pix, dx, dy, dot_r, Rgba::from_rgb(palette.orbit_dot, 242));
    // A quieter counterweight on the inner ring.
    let inner_angle = dot_angle + PI * 1.08;
    let (sn2, cs2) = inner_angle.sin_cos();
    fill_circle(
        pix,
        cx + r * 0.64 * cs2,
        cy + r * 0.64 * sn2,
        (3.2 * u).max(1.2),
        Rgba::from_rgb(palette.orbit_dot, 190),
    );
}

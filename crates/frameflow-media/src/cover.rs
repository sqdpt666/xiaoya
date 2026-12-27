//! Unbranded 1080×1440 cover using the project title and subtitle.

use crate::color::{best_text_on, Rgb};
use crate::gfx::*;
use crate::text::{emphasis_split, TextBlock, TextEngine, Weight, BASELINE_RATIO};
use crate::theme::Palette;
use frameflow_core::config::VideoConfig;
use frameflow_core::models::{PresenterKind, Project};
use frameflow_core::{FrameError, Result};
use std::path::Path;
use tiny_skia::Pixmap;

const W: u32 = 1080;
const H: u32 = 1440;
const U: f32 = 1.0;
const MARGIN: f32 = 84.0;
const CONTENT_W: f32 = 1080.0 - 2.0 * MARGIN;

struct EyebrowLayout {
    block: TextBlock,
    w: f32,
    h: f32,
    pad_x: f32,
    pad_y: f32,
    dot_d: f32,
    dot_gap: f32,
}

struct BadgeLayout {
    block: TextBlock,
    w: f32,
    h: f32,
    top: f32,
    pad_x: f32,
    pad_y: f32,
    dot_d: f32,
    dot_gap: f32,
}

pub(crate) fn render_cover(project: &Project, video: &VideoConfig, output: &Path) -> Result<()> {
    let script = project
        .script
        .as_ref()
        .ok_or_else(|| FrameError::Validation("项目还没有脚本，无法生成封面。".into()))?;
    let copy = &script.cover;
    if copy.eyebrow.trim().is_empty()
        || copy.title.trim().is_empty()
        || copy.subtitle.trim().is_empty()
    {
        return Err(FrameError::Validation(
            "封面三要素（eyebrow / title / subtitle）均不能为空，无法生成封面。".into(),
        ));
    }
    let mascot = project.creative.as_ref().and_then(|b| b.presenter) == Some(PresenterKind::Mascot);
    let palette = if mascot {
        // The warm illustrated world always uses ink-on-paper typography,
        // regardless of the project's dark video theme.
        Palette::resolve("paper", project.style.accent.as_deref(), false)?
    } else {
        Palette::resolve(&project.style.theme, project.style.accent.as_deref(), false)?
    };
    let mut engine = TextEngine::load(video)?;
    let mut canvas = Pixmap::new(W, H)
        .ok_or_else(|| FrameError::Validation("无法分配封面画布缓冲区。".into()))?;

    let badge_w = if mascot { 600.0 } else { CONTENT_W };

    // ---- Background: theme gradient, or warm presenter world with key art.
    if mascot {
        crate::render::paint_mascot_cover(&mut canvas);
    } else {
        paint_gradient_bg(&mut canvas, &palette);
        if let (Some(a), Some(b)) = (
            build_orb_sprite(
                W as f32 * 0.62,
                palette.orb_a_color,
                palette.orb_a_alpha * 1.05,
                0xC0FE_0001,
            ),
            build_orb_sprite(
                W as f32 * 0.55,
                palette.orb_b_color,
                palette.orb_b_alpha * 1.1,
                0xC0FE_0002,
            ),
        ) {
            blit_orb(&mut canvas, &a, W as f32 * 0.87, H as f32 * 0.27);
            blit_orb(&mut canvas, &b, W as f32 * 0.02, H as f32 * 0.72);
        }
        apply_grain(&mut canvas, palette.grain_amp, 0xC0FE_2026);
    }

    // ---- Eyebrow badge.
    let eyebrow_top = 224.0 * U;
    let eyebrow = layout_eyebrow(&engine, &copy.eyebrow, &palette, CONTENT_W)?;
    fill_round_rect(
        &mut canvas,
        MARGIN,
        eyebrow_top + 6.0 * U,
        eyebrow.w,
        eyebrow.h,
        eyebrow.h * 0.5,
        Rgb::BLACK.rgba(34),
    );
    fill_round_rect(
        &mut canvas,
        MARGIN,
        eyebrow_top,
        eyebrow.w,
        eyebrow.h,
        eyebrow.h * 0.5,
        palette.accent_fill.rgba(255),
    );
    let eyebrow_mid = eyebrow_top + eyebrow.h * 0.5;
    fill_circle(
        &mut canvas,
        MARGIN + eyebrow.pad_x + eyebrow.dot_d * 0.5,
        eyebrow_mid,
        eyebrow.dot_d * 0.5,
        palette.on_accent.rgba(235),
    );
    engine.draw_block(
        &mut canvas,
        &eyebrow.block,
        MARGIN + eyebrow.pad_x + eyebrow.dot_d + eyebrow.dot_gap,
        eyebrow_top + eyebrow.pad_y,
        palette.on_accent,
        1.0,
        None,
    );

    // ---- Subtitle badge is anchored to the bottom safe line first, so the
    // title can be sized against the remaining vertical budget.
    let badge = layout_badge(&engine, &copy.subtitle, H as f32 - 92.0 * U, badge_w);
    let title_top = eyebrow_top + eyebrow.h + 56.0 * U;
    // Presenter titles can span the full width above the host; reserve the
    // area where the mascot's leaf crown starts instead of squeezing the whole
    // headline into a narrow column that splits ordinary words.
    let mascot_top = if mascot {
        H as f32 * 0.932 - H as f32 * 0.387 - 48.0
    } else {
        f32::INFINITY
    };
    let title_bottom_limit = (badge.top - 64.0 * U).min(mascot_top);
    let available_title_h = (title_bottom_limit - title_top).max(60.0);
    let (title_block, title_px) = layout_title(&engine, &copy.title, available_title_h, CONTENT_W);
    // ---- Title: top lines in primary ink, last line in the accent ink.
    let n = title_block.lines.len();
    for (i, line) in title_block.lines.iter().enumerate() {
        if line.text.is_empty() {
            continue;
        }
        let baseline = title_top + i as f32 * title_block.line_height + title_px * BASELINE_RATIO;
        if n > 1 {
            let color = if i + 1 == n {
                palette.accent_text
            } else {
                palette.fg
            };
            engine.draw_line(
                &mut canvas,
                &line.text,
                Weight::Bold,
                title_px,
                MARGIN,
                baseline,
                color,
                0.0,
                1.0,
            );
        } else if let Some(split) = emphasis_split(&line.text) {
            let (head, tail) = line.text.split_at(split);
            engine.draw_line(
                &mut canvas,
                head,
                Weight::Bold,
                title_px,
                MARGIN,
                baseline,
                palette.fg,
                0.0,
                1.0,
            );
            let head_w = engine.measure(head, Weight::Bold, title_px, 0.0);
            engine.draw_line(
                &mut canvas,
                tail,
                Weight::Bold,
                title_px,
                MARGIN + head_w,
                baseline,
                palette.accent_text,
                0.0,
                1.0,
            );
        } else {
            engine.draw_line(
                &mut canvas,
                &line.text,
                Weight::Bold,
                title_px,
                MARGIN,
                baseline,
                palette.fg,
                0.0,
                1.0,
            );
        }
    }

    // ---- Subtitle / promise badge.
    draw_shadow_round(
        &mut canvas,
        MARGIN,
        badge.top + 8.0 * U,
        badge.w,
        badge.h,
        30.0 * U,
        44,
    );
    fill_round_rect(
        &mut canvas,
        MARGIN,
        badge.top,
        badge.w,
        badge.h,
        30.0 * U,
        palette.badge_fill.rgba(255),
    );
    let badge_mid_y = badge.top + badge.h * 0.5;
    let dot_color = if palette.is_dark {
        palette.accent_alt
    } else {
        palette.accent_fill
    };
    fill_circle(
        &mut canvas,
        MARGIN + badge.pad_x + badge.dot_d * 0.5,
        badge_mid_y,
        badge.dot_d * 0.5,
        dot_color.rgba(245),
    );
    engine.draw_block(
        &mut canvas,
        &badge.block,
        MARGIN + badge.pad_x + badge.dot_d + badge.dot_gap,
        badge.top + badge.pad_y,
        palette.badge_text,
        1.0,
        None,
    );

    engine.draw_line(&mut canvas, "AI 辅助生成", Weight::Regular, 26., MARGIN,
        H as f32 - 40., palette.fg_muted, 0., 1.);

    // ---- Encode PNG.
    if let Some(parent) = output.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|err| {
                FrameError::Io(std::io::Error::new(
                    err.kind(),
                    format!("无法创建封面输出目录 {}：{err}", parent.display()),
                ))
            })?;
        }
    }
    let raw = canvas.take();
    let image = image::RgbaImage::from_raw(W, H, raw)
        .ok_or_else(|| FrameError::External("封面画布转换为 RGBA 图像失败。".into()))?;
    image
        .save_with_format(output, image::ImageFormat::Png)
        .map_err(|err| {
            FrameError::External(format!("无法写入封面 PNG {}：{err}", output.display()))
        })?;
    Ok(())
}

fn layout_eyebrow(engine: &TextEngine, text: &str, _palette: &Palette, max_w: f32) -> Result<EyebrowLayout> {
    let pad_x = 28.0 * U;
    let pad_y = 17.0 * U;
    let dot_d = 8.0 * U;
    let dot_gap = 12.0 * U;
    let max_text_w = (max_w - 2.0 * pad_x - dot_d - dot_gap).max(120.0);
    let mut px = 30.0 * U;
    let min_px = 22.0 * U;
    loop {
        let block = engine.layout(text, Weight::Bold, px, 1.6 * U, max_text_w, 1.30);
        if block.is_empty() {
            return Err(FrameError::Validation(
                "封面 eyebrow 为空，无法生成封面。".into(),
            ));
        }
        if block.lines.len() <= 2 || px <= min_px + 0.001 {
            let h = block.height() + 2.0 * pad_y;
            let w = (block.max_width() + 2.0 * pad_x + dot_d + dot_gap)
                .ceil()
                .min(max_w);
            return Ok(EyebrowLayout {
                block,
                w,
                h,
                pad_x,
                pad_y,
                dot_d,
                dot_gap,
            });
        }
        px = (px * 0.94).max(min_px);
    }
}

fn layout_badge(engine: &TextEngine, text: &str, bottom: f32, max_w: f32) -> BadgeLayout {
    let pad_x = 32.0 * U;
    let pad_y = 21.0 * U;
    let dot_d = 10.0 * U;
    let dot_gap = 15.0 * U;
    let max_text_w = (max_w - 2.0 * pad_x - dot_d - dot_gap).max(120.0);
    let mut px = 44.0 * U;
    let min_px = 26.0 * U;
    loop {
        let block = engine.layout(text, Weight::Bold, px, 1.0 * U, max_text_w, 1.34);
        let h = block.height() + 2.0 * pad_y;
        if block.lines.len() <= 2 || px <= min_px + 0.001 {
            let w = (block.max_width() + 2.0 * pad_x + dot_d + dot_gap)
                .ceil()
                .min(max_w);
            return BadgeLayout {
                block,
                w,
                h,
                top: bottom - h,
                pad_x,
                pad_y,
                dot_d,
                dot_gap,
            };
        }
        px = (px * 0.93).max(min_px);
    }
}

fn layout_title(engine: &TextEngine, title: &str, available_h: f32, max_w: f32) -> (TextBlock, f32) {
    // 148px still dominates a 1080px cover but lets a six-character phrase fit
    // on one line, avoiding splits such as “杯壁上的小 / 水滴从哪来”.
    let mut px = 148.0 * U;
    let mut best: Option<(TextBlock, f32)> = None;
    let paragraphs = title.replace("\r\n", "\n").replace('\r', "\n");
    let paragraphs = paragraphs.trim();
    while px >= 1.0 {
        let block = engine.layout(paragraphs, Weight::Bold, px, 0.0, max_w, 1.16);
        let fits = block.height() <= available_h;
        // Keep every glyph. If an explicit two-line cover cannot fit at a
        // readable size, let the real measured glyphs grow to three lines
        // instead of silently replacing the promise with an ellipsis.
        if fits {
            let lines = block.lines.len();
            best = Some((block, px));
            // A single paragraph wraps naturally; prefer the large first fit.
            if !paragraphs.contains('\n') || lines <= 2 {
                break;
            }
        }
        px *= 0.95;
    }
    best.unwrap_or_else(|| {
        (
            TextBlock {
                lines: Vec::new(),
                px: 0.0,
                line_height: 0.0,
                tracking: 0.0,
                weight: Weight::Bold,
            },
            0.0,
        )
    })
}

fn draw_shadow_round(pix: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, radius: f32, alpha: u8) {
    fill_round_rect(pix, x, y, w, h, radius, Rgb::BLACK.rgba(alpha));
}

// `best_text_on` is used by the theme module; this anchor avoids an unused
// warning if the import list is refactored by rustfmt.
#[allow(dead_code)]
fn _contrast_anchor(rgb: Rgb) -> Rgb {
    best_text_on(rgb)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn longer_two_line_cover_keeps_every_glyph_at_a_readable_size() {
        let video = VideoConfig::default();
        let Ok(engine) = TextEngine::load(&video) else {
            return;
        };
        // The opening and the full second line must survive instead of
        // shrinking to an illegible size just to keep the default line count.
        let title = "热门AI技能\n装前先查两处";
        let (block, px) = layout_title(&engine, title, 650.0, CONTENT_W);
        assert!(px >= 90.0);
        assert!(block.lines.len() >= 2);
        assert!(block.height() <= 650.0);
        assert!(block
            .lines
            .iter()
            .all(|line| line.width <= CONTENT_W + 0.01));
        assert!(block.lines.iter().all(|line| !line.text.contains('…')));
        let plain: String = block
            .lines
            .iter()
            .map(|l| l.text.replace(' ', ""))
            .collect();
        assert!(plain.starts_with("热门AI技能"));
        assert!(plain.ends_with("装前先查两处"));
    }

    #[test]
    fn presenter_cover_keeps_natural_word_breaks_and_copy() {
        let video = VideoConfig::default();
        let Ok(engine) = TextEngine::load(&video) else {
            return;
        };
        let title = "冬天为什么一碰就被电";
        let (block, px) = layout_title(&engine, title, 407.0, CONTENT_W);
        assert!(px >= 70.0);
        assert!(block.lines.iter().all(|line| line.width <= CONTENT_W + 0.01));
        assert!(
            block.lines.iter().all(|line| !line.text.starts_with('么')),
            "{:?}",
            block.lines.iter().map(|l| l.text.clone()).collect::<Vec<_>>()
        );
        let plain: String = block.lines.iter().map(|l| l.text.replace(' ', "")).collect();
        assert_eq!(plain, title);
        let (drop_title, _) = layout_title(&engine, "杯壁上的小水滴从哪来", 407.0, CONTENT_W);
        assert!(
            drop_title.lines.iter().all(|line| !line.text.ends_with('小')),
            "{:?}",
            drop_title.lines.iter().map(|l| l.text.clone()).collect::<Vec<_>>()
        );
        let (story_title, _) = layout_title(&engine, "末班车上的蓝雨伞", 650.0, CONTENT_W);
        assert!(
            story_title.lines.iter().all(|line| !line.text.starts_with('上')),
            "{:?}",
            story_title.lines.iter().map(|l| l.text.clone()).collect::<Vec<_>>()
        );
        let subtitle = "摸门把手前先握一下钥匙，再用钥匙碰金属。";
        let badge = layout_badge(&engine, subtitle, 1348.0, 600.0);
        assert!(badge.w <= 600.0);
        assert!(badge.block.lines.len() <= 2);
        let kept: String = badge.block.lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("");
        assert_eq!(kept, subtitle);
    }
}

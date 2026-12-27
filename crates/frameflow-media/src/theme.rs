//! Theme palettes. Three deliberately different moods share one geometry:
//! `midnight` (deep blue-black with teal + lemon highlights), `paper` (warm
//! paper, vermilion and ink navy) and `ember` (warm black with amber).

use crate::color::{best_text_on, ensure_contrast, Rgb, Rgba};
use frameflow_core::{FrameError, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ThemeKind {
    Midnight,
    Paper,
    Ember,
}

impl ThemeKind {
    pub fn parse(name: &str) -> ThemeKind {
        match name.trim().to_ascii_lowercase().as_str() {
            "paper" | "light" => ThemeKind::Paper,
            "ember" | "warm" => ThemeKind::Ember,
            _ => ThemeKind::Midnight,
        }
    }
}

/// Fully resolved colors for one scene (or the cover). Keeping every derived
/// color here makes the frame painter branch only on geometry, not on theme
/// details.
#[derive(Debug, Clone)]
pub(crate) struct Palette {
    pub theme: ThemeKind,
    pub is_dark: bool,
    /// True when an image sits under the text. Text colors are then forced to
    /// light-on-dark and chips become frosted glass.
    pub image: bool,
    pub bg_top: Rgb,
    pub bg_mid: Rgb,
    pub bg_bottom: Rgb,
    pub fg: Rgb,
    pub fg_soft: Rgb,
    pub fg_muted: Rgb,
    pub accent: Rgb,
    pub accent_alt: Rgb,
    /// Accent color used for emphasis text (last headline line, punctuation
    /// clause, cover title tail), contrast-checked against the background.
    pub accent_text: Rgb,
    /// Solid accent fill used by chips / badges on light themes.
    pub accent_fill: Rgb,
    pub on_accent: Rgb,
    pub badge_fill: Rgb,
    pub badge_text: Rgb,
    pub chip_fill: Rgba,
    pub chip_border: Rgba,
    pub chip_text: Rgb,
    pub chip_dot: Rgb,
    pub card: Rgba,
    pub card_border: Rgba,
    pub on_card: Rgb,
    pub track: Rgba,
    pub rule: Rgba,
    pub grid: Rgba,
    pub dot: Rgba,
    pub numeral: Rgba,
    pub pip_done: Rgba,
    pub pip_active: Rgba,
    pub pip_future: Rgba,
    pub rail: Rgba,
    pub ring_color: Rgb,
    pub ring_alpha: f32,
    pub orbit_dot: Rgb,
    pub orb_a_color: Rgb,
    pub orb_b_color: Rgb,
    pub orb_a_alpha: f32,
    pub orb_b_alpha: f32,
    pub grain_amp: f32,
    /// Dark tint used by image veils and the "image" text style.
    pub veil: Rgb,
}

fn base(kind: ThemeKind) -> Palette {
    // Placeholder accent-dependent fields are recomputed in `resolve`.
    let midnight_accent = Rgb::new(110, 242, 208);
    let midnight_alt = Rgb::new(226, 255, 140);
    let paper_accent = Rgb::new(219, 74, 44);
    let paper_alt = Rgb::new(31, 58, 95);
    let ember_accent = Rgb::new(255, 180, 84);
    let ember_alt = Rgb::new(255, 225, 166);
    match kind {
        ThemeKind::Midnight => Palette {
            theme: kind,
            is_dark: true,
            image: false,
            bg_top: Rgb::new(6, 10, 19),
            bg_mid: Rgb::new(11, 22, 38),
            bg_bottom: Rgb::new(7, 17, 28),
            fg: Rgb::new(244, 247, 251),
            fg_soft: Rgb::new(201, 212, 227),
            fg_muted: Rgb::new(143, 161, 185),
            accent: midnight_accent,
            accent_alt: midnight_alt,
            accent_text: midnight_alt,
            accent_fill: midnight_accent,
            on_accent: Rgb::new(6, 19, 26),
            badge_fill: midnight_accent,
            badge_text: Rgb::new(6, 19, 26),
            chip_fill: midnight_accent.rgba(38),
            chip_border: midnight_accent.rgba(140),
            chip_text: midnight_accent,
            chip_dot: midnight_alt,
            card: Rgb::new(6, 11, 20).rgba(216),
            card_border: Rgb::new(255, 255, 255).rgba(28),
            on_card: Rgb::new(255, 255, 255),
            track: Rgb::new(244, 247, 251).rgba(26),
            rule: Rgb::new(244, 247, 251).rgba(30),
            grid: Rgb::new(214, 230, 255).rgba(12),
            dot: midnight_accent.rgba(42),
            numeral: Rgb::new(244, 247, 251).rgba(12),
            pip_done: midnight_accent.rgba(150),
            pip_active: midnight_alt.rgba(255),
            pip_future: Rgb::new(244, 247, 251).rgba(48),
            rail: Rgb::new(244, 247, 251).rgba(28),
            ring_color: midnight_accent,
            ring_alpha: 0.26,
            orbit_dot: midnight_alt,
            orb_a_color: midnight_accent,
            orb_b_color: midnight_alt,
            orb_a_alpha: 0.24,
            orb_b_alpha: 0.085,
            grain_amp: 3.2,
            veil: Rgb::new(4, 7, 14),
        },
        ThemeKind::Paper => Palette {
            theme: kind,
            is_dark: false,
            image: false,
            bg_top: Rgb::new(247, 242, 233),
            bg_mid: Rgb::new(241, 233, 219),
            bg_bottom: Rgb::new(233, 222, 204),
            fg: Rgb::new(21, 34, 56),
            fg_soft: Rgb::new(43, 58, 80),
            fg_muted: Rgb::new(85, 96, 113),
            accent: paper_accent,
            accent_alt: paper_alt,
            accent_text: paper_accent,
            accent_fill: paper_accent,
            on_accent: Rgb::new(255, 248, 238),
            badge_fill: paper_alt,
            badge_text: Rgb::new(255, 248, 238),
            chip_fill: paper_accent.rgba(255),
            chip_border: paper_accent.rgba(255),
            chip_text: Rgb::new(255, 248, 238),
            chip_dot: Rgb::new(255, 248, 238),
            card: Rgb::new(17, 29, 48).rgba(248),
            card_border: Rgb::new(255, 255, 255).rgba(30),
            on_card: Rgb::new(255, 252, 245),
            track: Rgb::new(21, 34, 56).rgba(26),
            rule: Rgb::new(21, 34, 56).rgba(30),
            grid: Rgb::new(21, 34, 56).rgba(11),
            dot: paper_accent.rgba(58),
            numeral: Rgb::new(21, 34, 56).rgba(11),
            pip_done: paper_accent.rgba(155),
            pip_active: paper_accent.rgba(255),
            pip_future: Rgb::new(21, 34, 56).rgba(44),
            rail: Rgb::new(21, 34, 56).rgba(30),
            ring_color: paper_alt,
            ring_alpha: 0.36,
            orbit_dot: paper_accent,
            orb_a_color: paper_accent,
            orb_b_color: paper_alt,
            orb_a_alpha: 0.13,
            orb_b_alpha: 0.07,
            grain_amp: 2.4,
            veil: Rgb::new(7, 14, 26),
        },
        ThemeKind::Ember => Palette {
            theme: kind,
            is_dark: true,
            image: false,
            bg_top: Rgb::new(17, 11, 9),
            bg_mid: Rgb::new(27, 17, 12),
            bg_bottom: Rgb::new(13, 8, 6),
            fg: Rgb::new(255, 245, 232),
            fg_soft: Rgb::new(227, 205, 180),
            fg_muted: Rgb::new(179, 155, 132),
            accent: ember_accent,
            accent_alt: ember_alt,
            accent_text: ember_accent,
            accent_fill: ember_accent,
            on_accent: Rgb::new(26, 15, 7),
            badge_fill: ember_accent,
            badge_text: Rgb::new(26, 15, 7),
            chip_fill: ember_accent.rgba(38),
            chip_border: ember_accent.rgba(140),
            chip_text: ember_accent,
            chip_dot: ember_alt,
            card: Rgb::new(16, 10, 7).rgba(220),
            card_border: Rgb::new(255, 225, 190).rgba(30),
            on_card: Rgb::new(255, 248, 238),
            track: Rgb::new(255, 245, 232).rgba(26),
            rule: Rgb::new(255, 245, 232).rgba(30),
            grid: Rgb::new(255, 236, 210).rgba(12),
            dot: ember_accent.rgba(42),
            numeral: Rgb::new(255, 245, 232).rgba(12),
            pip_done: ember_accent.rgba(150),
            pip_active: ember_alt.rgba(255),
            pip_future: Rgb::new(255, 245, 232).rgba(48),
            rail: Rgb::new(255, 245, 232).rgba(28),
            ring_color: ember_accent,
            ring_alpha: 0.24,
            orbit_dot: ember_alt,
            orb_a_color: ember_accent,
            orb_b_color: ember_alt,
            orb_a_alpha: 0.22,
            orb_b_alpha: 0.075,
            grain_amp: 3.6,
            veil: Rgb::new(9, 5, 3),
        },
    }
}

impl Palette {
    /// Resolve `theme` and the optional `#RRGGBB` accent override.
    ///
    /// Unknown theme names deliberately fall back to `midnight`; a malformed
    /// accent is a validation error rather than a silently ignored value.
    pub fn resolve(theme: &str, accent_override: Option<&str>, image: bool) -> Result<Palette> {
        let override_rgb = match accent_override {
            Some(raw) => Some(Rgb::parse_hex(raw).ok_or_else(|| {
                FrameError::Validation(format!("强调色 `{raw}` 无效，应为 #RRGGBB 格式"))
            })?),
            None => None,
        };
        let mut p = base(ThemeKind::parse(theme));
        let accent = override_rgb.unwrap_or(p.accent);
        let accent_alt = match override_rgb {
            Some(_) => accent.mix(p.accent_alt, 0.42),
            None => p.accent_alt,
        };
        p.accent = accent;
        p.accent_alt = accent_alt;

        let bg_ref = if image {
            Rgb::new(13, 17, 25)
        } else {
            p.bg_mid
        };
        p.accent_text = if image {
            ensure_contrast(accent_alt.lighten(0.18), bg_ref, 7.0)
        } else if p.is_dark {
            ensure_contrast(accent_alt, bg_ref, 7.0)
        } else {
            ensure_contrast(accent, bg_ref, 4.5)
        };
        p.accent_fill = if p.is_dark {
            accent
        } else {
            ensure_contrast(accent, bg_ref, 4.5)
        };
        p.on_accent = best_text_on(p.accent_fill);
        p.badge_fill = if p.is_dark {
            accent
        } else {
            ensure_contrast(accent_alt.mix(p.fg, 0.55), p.bg_top, 3.0)
        };
        p.badge_text = best_text_on(p.badge_fill);

        if image {
            p.image = true;
            p.fg = Rgb::new(255, 255, 255);
            p.fg_soft = Rgb::new(236, 241, 248);
            p.fg_muted = Rgb::new(205, 215, 229);
            p.chip_fill = Rgb::new(255, 255, 255).rgba(28);
            p.chip_border = Rgb::new(255, 255, 255).rgba(70);
            p.chip_text = Rgb::new(255, 255, 255);
            p.chip_dot = ensure_contrast(accent.lighten(0.18), bg_ref, 5.0);
            p.card = Rgb::new(4, 8, 15).rgba(226);
            p.card_border = Rgb::new(255, 255, 255).rgba(28);
            p.on_card = Rgb::new(255, 255, 255);
            p.track = Rgb::new(255, 255, 255).rgba(44);
            p.rule = Rgb::new(255, 255, 255).rgba(36);
            p.grid = Rgb::new(255, 255, 255).rgba(11);
            p.dot = Rgb::new(0, 0, 0).rgba(0);
            p.numeral = Rgb::new(0, 0, 0).rgba(0);
            p.pip_done = Rgb::new(255, 255, 255).rgba(140);
            p.pip_active = Rgb::new(255, 255, 255).rgba(246);
            p.pip_future = Rgb::new(255, 255, 255).rgba(56);
            p.rail = Rgb::new(255, 255, 255).rgba(34);
            p.ring_color = Rgb::new(255, 255, 255);
            p.ring_alpha = 0.18;
            p.orbit_dot = ensure_contrast(accent.lighten(0.25), bg_ref, 5.0);
            p.orb_a_alpha = 0.0;
            p.orb_b_alpha = 0.0;
            p.grain_amp = 0.0;
            return Ok(p);
        }

        if p.is_dark {
            p.chip_fill = Rgba::from_rgb(accent, 38);
            p.chip_border = Rgba::from_rgb(accent, 140);
            p.chip_text = ensure_contrast(accent, p.bg_mid, 7.0);
            p.chip_dot = accent_alt;
            p.pip_done = Rgba::from_rgb(accent, 150);
            p.pip_active = Rgba::from_rgb(accent_alt, 255);
            p.ring_color = accent;
            p.orbit_dot = accent_alt;
            p.orb_a_color = accent;
            p.orb_b_color = accent_alt;
            p.dot = Rgba::from_rgb(accent, 42);
        } else {
            p.chip_fill = Rgba::from_rgb(p.accent_fill, 255);
            p.chip_border = Rgba::from_rgb(p.accent_fill, 255);
            p.chip_text = p.on_accent;
            p.chip_dot = p.on_accent;
            p.pip_done = Rgba::from_rgb(p.accent_fill, 155);
            p.pip_active = Rgba::from_rgb(p.accent_fill, 255);
            p.ring_color = accent_alt;
            p.orbit_dot = p.accent_fill;
            p.orb_a_color = accent;
            p.orb_b_color = accent_alt;
            p.dot = Rgba::from_rgb(p.accent_fill, 58);
        }
        Ok(p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknowns_fall_back_to_midnight_and_accents_override() {
        let fallback = Palette::resolve("does-not-exist", None, false).unwrap();
        assert_eq!(fallback.theme, ThemeKind::Midnight);
        assert!(fallback.is_dark);

        let overridden = Palette::resolve("midnight", Some("#FF5A5F"), false).unwrap();
        assert_eq!(overridden.accent, Rgb::new(255, 90, 95));
        assert_ne!(
            overridden.accent_alt,
            Palette::resolve("midnight", None, false)
                .unwrap()
                .accent_alt
        );
        assert!(overridden.accent_text.contrast(overridden.bg_mid) >= 7.0);
        assert!(Palette::resolve("midnight", Some("red"), false).is_err());
    }

    #[test]
    fn paper_is_light_and_image_text_is_always_light() {
        let paper = Palette::resolve("paper", None, false).unwrap();
        assert!(!paper.is_dark);
        assert!(paper.accent_text.contrast(paper.bg_mid) >= 4.5);
        let image = Palette::resolve("paper", Some("#2F6BFF"), true).unwrap();
        assert!(image.image);
        assert_eq!(image.fg, Rgb::WHITE);
        assert!(image.fg.contrast(image.veil) > 10.0);
    }
}

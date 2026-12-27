//! Tiny color utilities shared by the themes and the painters.

use tiny_skia::Color;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Rgb(pub u8, pub u8, pub u8);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Rgba(pub u8, pub u8, pub u8, pub u8);

impl Rgb {
    pub const WHITE: Rgb = Rgb(255, 255, 255);
    pub const BLACK: Rgb = Rgb(0, 0, 0);

    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Rgb(r, g, b)
    }

    /// Parse an exact `#RRGGBB` color. Whitespace around the value is ignored.
    pub fn parse_hex(value: &str) -> Option<Rgb> {
        let raw = value.trim();
        let raw = raw.strip_prefix('#').unwrap_or(raw);
        if raw.len() != 6 || !raw.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let r = u8::from_str_radix(&raw[0..2], 16).ok()?;
        let g = u8::from_str_radix(&raw[2..4], 16).ok()?;
        let b = u8::from_str_radix(&raw[4..6], 16).ok()?;
        Some(Rgb(r, g, b))
    }

    pub fn mix(self, other: Rgb, t: f32) -> Rgb {
        let t = t.clamp(0.0, 1.0);
        let f = |a: u8, b: u8| -> u8 {
            (a as f32 + (b as f32 - a as f32) * t)
                .round()
                .clamp(0.0, 255.0) as u8
        };
        Rgb(f(self.0, other.0), f(self.1, other.1), f(self.2, other.2))
    }

    pub fn lighten(self, t: f32) -> Rgb {
        self.mix(Rgb::WHITE, t)
    }

    pub fn darken(self, t: f32) -> Rgb {
        self.mix(Rgb::BLACK, t)
    }

    pub fn rgba(self, alpha: u8) -> Rgba {
        Rgba(self.0, self.1, self.2, alpha)
    }

    pub fn alpha(self, alpha: f32) -> Rgba {
        Rgba(
            self.0,
            self.1,
            self.2,
            (alpha.clamp(0.0, 1.0) * 255.0).round() as u8,
        )
    }

    pub fn color(self) -> Color {
        Color::from_rgba8(self.0, self.1, self.2, 255)
    }

    fn linear_channel(v: u8) -> f32 {
        let c = v as f32 / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    }

    /// WCAG relative luminance.
    pub fn luminance(self) -> f32 {
        0.2126 * Self::linear_channel(self.0)
            + 0.7152 * Self::linear_channel(self.1)
            + 0.0722 * Self::linear_channel(self.2)
    }

    pub fn contrast(self, other: Rgb) -> f32 {
        let a = self.luminance();
        let b = other.luminance();
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }
}

impl Rgba {
    pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Rgba(r, g, b, a)
    }

    pub const fn from_rgb(rgb: Rgb, a: u8) -> Self {
        Rgba(rgb.0, rgb.1, rgb.2, a)
    }

    pub fn color(self) -> Color {
        Color::from_rgba8(self.0, self.1, self.2, self.3)
    }

    pub fn with_alpha(self, alpha: f32) -> Rgba {
        Rgba(
            self.0,
            self.1,
            self.2,
            (alpha.clamp(0.0, 1.0) * 255.0).round() as u8,
        )
    }
}

/// Push `color` toward black or white until it reaches `target` contrast
/// against `bg`. Used so dark themes stay luminous and the paper theme keeps
/// its reddish accent readable even after a user-supplied accent override.
pub(crate) fn ensure_contrast(color: Rgb, bg: Rgb, target: f32) -> Rgb {
    if color.contrast(bg) >= target {
        return color;
    }
    let toward = if bg.luminance() > 0.38 {
        Rgb::new(12, 18, 30)
    } else {
        Rgb::WHITE
    };
    let mut lo = 0.0f32;
    let mut hi = 1.0f32;
    for _ in 0..24 {
        let mid = (lo + hi) * 0.5;
        if color.mix(toward, mid).contrast(bg) >= target {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    color.mix(toward, hi)
}

/// Pick the more legible of a near-black ink and white for text sitting on a
/// solid fill (accent chips, badges and progress dots).
pub(crate) fn best_text_on(bg: Rgb) -> Rgb {
    let light = Rgb::new(255, 250, 242);
    let dark = Rgb::new(9, 14, 22);
    if light.contrast(bg) >= dark.contrast(bg) {
        light
    } else {
        dark
    }
}

pub(crate) fn with_alpha(color: Rgb, alpha: f32) -> Color {
    Color::from_rgba8(
        color.0,
        color.1,
        color.2,
        (alpha.clamp(0.0, 1.0) * 255.0).round() as u8,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hex_and_measures_contrast() {
        assert_eq!(Rgb::parse_hex(" #0aFf10 "), Some(Rgb(10, 255, 16)));
        assert_eq!(Rgb::parse_hex("ff0000"), Some(Rgb(255, 0, 0)));
        assert_eq!(Rgb::parse_hex("#ff00"), None);
        assert!(Rgb::WHITE.contrast(Rgb::BLACK) > 20.0);
        let lifted = ensure_contrast(Rgb::new(20, 30, 40), Rgb::new(8, 10, 14), 7.0);
        assert!(lifted.contrast(Rgb::new(8, 10, 14)) >= 7.0);
        let dark = best_text_on(Rgb::new(110, 240, 210));
        assert_eq!(dark, Rgb::new(9, 14, 22));
    }
}

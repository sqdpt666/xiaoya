//! Font discovery, cached glyph rasterization and pixel-accurate text layout.
//!
//! Text is laid out by advance width (not character count), wrapped with a
//! small kinsoku pass (closing punctuation never starts a line, opening
//! punctuation never ends one), and balanced with dynamic programming so a
//! headline folds into even lines instead of leaving a one-character orphan.

use crate::color::{with_alpha, Rgb};
use crate::gfx::rounded_rect_path;
use fontdue::{Font, FontSettings};
use frameflow_core::{config::VideoConfig, FrameError, Result};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use tiny_skia::{FillRule, Paint, Pixmap, Shader, Transform};

/// Baseline offset inside a line box, as a fraction of the font size. A fixed
/// optical ratio keeps mixed fallback faces on the same baseline.
pub(crate) const BASELINE_RATIO: f32 = 0.90;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Weight {
    Bold,
    Regular,
}

#[derive(Debug, Clone)]
pub(crate) struct Line {
    pub text: String,
    pub width: f32,
}

#[derive(Debug, Clone)]
pub(crate) struct TextBlock {
    pub lines: Vec<Line>,
    pub px: f32,
    pub line_height: f32,
    pub tracking: f32,
    pub weight: Weight,
}

impl TextBlock {
    pub fn height(&self) -> f32 {
        self.lines.len() as f32 * self.line_height
    }

    pub fn max_width(&self) -> f32 {
        self.lines.iter().map(|line| line.width).fold(0.0, f32::max)
    }

    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }
}

struct Face {
    font: Font,
    name: String,
    path: String,
}

#[derive(Hash, PartialEq, Eq, Clone, Copy)]
struct GlyphKey {
    face: u16,
    ch: char,
    px_bits: u32,
}

struct Glyph {
    bitmap: Vec<u8>,
    width: i32,
    height: i32,
    xmin: i32,
    ymin: i32,
    advance: f32,
}

pub(crate) struct TextEngine {
    faces: Vec<Face>,
    bold: u16,
    regular: u16,
    cache: HashMap<GlyphKey, Glyph>,
}

// ---------------------------------------------------------------------------
// Font discovery
// ---------------------------------------------------------------------------

#[cfg(windows)]
fn auto_candidates(weight: Weight) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Ok(windir) = std::env::var("WINDIR") {
        dirs.push(PathBuf::from(windir).join("Fonts"));
    }
    dirs.push(PathBuf::from(r"C:\Windows\Fonts"));
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        let p = PathBuf::from(local)
            .join("Microsoft")
            .join("Windows")
            .join("Fonts");
        if !dirs.contains(&p) {
            dirs.push(p);
        }
    }
    if let Ok(home) = std::env::var("USERPROFILE") {
        let p = PathBuf::from(home)
            .join("AppData")
            .join("Local")
            .join("Microsoft")
            .join("Windows")
            .join("Fonts");
        if !dirs.contains(&p) {
            dirs.push(p);
        }
    }
    let names: &[&str] = match weight {
        Weight::Bold => &[
            "msyhbd.ttc",
            "msyhbd.ttf",
            "msyh.ttc",
            "Dengb.ttf",
            "simhei.ttf",
            "msjhbd.ttc",
            "SourceHanSansSC-Bold.otf",
            "NotoSansCJKsc-Bold.otf",
            "NotoSansCJK-Bold.ttc",
            "simsun.ttc",
        ],
        Weight::Regular => &[
            "msyh.ttc",
            "msyh.ttf",
            "Deng.ttf",
            "simsun.ttc",
            "msjh.ttc",
            "msyhbd.ttc",
            "SourceHanSansSC-Regular.otf",
            "NotoSansCJKsc-Regular.otf",
            "NotoSansCJK-Regular.ttc",
            "simhei.ttf",
        ],
    };
    let mut out = Vec::new();
    for dir in &dirs {
        for name in names {
            let p = dir.join(name);
            if p.is_file() && !out.contains(&p) {
                out.push(p);
            }
        }
    }
    out
}

#[cfg(target_os = "macos")]
fn auto_candidates(weight: Weight) -> Vec<PathBuf> {
    let mut dirs = vec![
        PathBuf::from("/System/Library/Fonts"),
        PathBuf::from("/System/Library/Fonts/Supplemental"),
        PathBuf::from("/Library/Fonts"),
    ];
    if let Ok(home) = std::env::var("HOME") {
        dirs.push(PathBuf::from(home).join("Library").join("Fonts"));
    }
    let names: &[&str] = match weight {
        Weight::Bold => &[
            "PingFang.ttc",
            "Hiragino Sans GB.ttc",
            "STHeiti Medium.ttc",
            "STHeiti Light.ttc",
            "Songti.ttc",
            "Arial Unicode.ttf",
        ],
        Weight::Regular => &[
            "PingFang.ttc",
            "Hiragino Sans GB.ttc",
            "STHeiti Light.ttc",
            "STHeiti Medium.ttc",
            "Songti.ttc",
            "Arial Unicode.ttf",
        ],
    };
    let mut out = Vec::new();
    for dir in &dirs {
        for name in names {
            let p = dir.join(name);
            if p.is_file() && !out.contains(&p) {
                out.push(p);
            }
        }
    }
    out
}

#[cfg(all(unix, not(target_os = "macos")))]
fn auto_candidates(weight: Weight) -> Vec<PathBuf> {
    let mut dirs = vec![
        PathBuf::from("/usr/share/fonts/opentype/noto"),
        PathBuf::from("/usr/share/fonts/noto-cjk"),
        PathBuf::from("/usr/share/fonts/truetype/noto"),
        PathBuf::from("/usr/share/fonts/truetype/wqy"),
        PathBuf::from("/usr/share/fonts/wqy-zenhei"),
        PathBuf::from("/usr/share/fonts/truetype/arphic"),
        PathBuf::from("/usr/share/fonts/truetype/droid"),
        PathBuf::from("/usr/share/fonts/truetype"),
        PathBuf::from("/usr/local/share/fonts"),
    ];
    if let Ok(home) = std::env::var("HOME") {
        dirs.push(PathBuf::from(&home).join(".fonts"));
        dirs.push(
            PathBuf::from(home)
                .join(".local")
                .join("share")
                .join("fonts"),
        );
    }
    let names: &[&str] = match weight {
        Weight::Bold => &[
            "NotoSansCJK-Bold.ttc",
            "NotoSansCJKsc-Bold.otf",
            "NotoSansCJK-Regular.ttc",
            "NotoSansCJKsc-Regular.otf",
            "NotoSansSC-Bold.otf",
            "wqy-zenhei.ttc",
            "wqy-microhei.ttc",
            "SourceHanSansSC-Bold.otf",
            "SourceHanSansCN-Bold.otf",
            "DroidSansFallbackFull.ttf",
        ],
        Weight::Regular => &[
            "NotoSansCJK-Regular.ttc",
            "NotoSansCJKsc-Regular.otf",
            "NotoSansCJK-Bold.ttc",
            "NotoSansCJKsc-Bold.otf",
            "NotoSansSC-Regular.otf",
            "wqy-microhei.ttc",
            "wqy-zenhei.ttc",
            "SourceHanSansSC-Regular.otf",
            "DroidSansFallbackFull.ttf",
            "uming.ttc",
        ],
    };
    let mut out = Vec::new();
    for dir in &dirs {
        for name in names {
            let p = dir.join(name);
            if p.is_file() && !out.contains(&p) {
                out.push(p);
            }
        }
    }
    out
}

#[cfg(not(any(windows, target_os = "macos", unix)))]
fn auto_candidates(_weight: Weight) -> Vec<PathBuf> {
    Vec::new()
}

fn is_collection(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .as_deref(),
        Some("ttc") | Some("otc")
    )
}

/// Load one face from a font file. For `.ttc` collections every face is
/// parsed (index 0 first) and the face whose name matches the requested role
/// is preferred. This also makes us independent of the order inside e.g.
/// `PingFang.ttc`.
fn load_faces_from_file(path: &Path, role: Weight) -> std::result::Result<Face, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("无法读取字体文件：{e}"))?;
    let collection = is_collection(path);
    let max_index: u32 = if collection { 12 } else { 0 };
    let mut parsed: Vec<(u32, Font)> = Vec::new();
    let mut last_error: Option<String> = None;
    for idx in 0..=max_index {
        match Font::from_bytes(
            bytes.as_slice(),
            FontSettings {
                collection_index: idx,
                ..FontSettings::default()
            },
        ) {
            Ok(font) => {
                parsed.push((idx, font));
                if !collection {
                    break;
                }
            }
            Err(err) => {
                last_error = Some(err.to_string());
                if !collection {
                    break;
                }
            }
        }
    }
    if parsed.is_empty() {
        return Err(format!(
            "字体解析失败{}",
            last_error.map(|e| format!("：{e}")).unwrap_or_default()
        ));
    }
    let has_cjk = |font: &Font| font.has_glyph('中') && font.has_glyph('文');
    let is_bold_name = |font: &Font| {
        font.name()
            .map(|name| {
                let lower = name.to_ascii_lowercase();
                ["bold", "heavy", "black", "semibold", "demibold", "medium"]
                    .iter()
                    .any(|word| lower.contains(word))
            })
            .unwrap_or(false)
    };
    let chosen = if collection {
        let role_match = parsed.iter().position(|(_, font)| match role {
            Weight::Bold => is_bold_name(font),
            Weight::Regular => !is_bold_name(font),
        });
        let cjk_match = parsed.iter().position(|(_, font)| has_cjk(font));
        role_match
            .filter(|&i| has_cjk(&parsed[i].1))
            .or(cjk_match)
            .or(role_match)
            .unwrap_or(0)
    } else {
        0
    };
    let (idx, font) = parsed.swap_remove(chosen);
    let name = font.name().unwrap_or("").to_string();
    Ok(Face {
        font,
        name,
        path: format!("{}#{idx}", path.display()),
    })
}

fn auto_detect(weight: Weight) -> Option<Face> {
    for path in auto_candidates(weight) {
        if !path.is_file() {
            continue;
        }
        if let Ok(face) = load_faces_from_file(&path, weight) {
            if face.font.has_glyph('中') && face.font.has_glyph('文') {
                return Some(face);
            }
        }
    }
    None
}

fn load_required(path: &Path, role: Weight, field: &str) -> Result<Face> {
    if !path.is_file() {
        return Err(FrameError::Capability(format!(
            "字体配置 video.{field} 指向的文件不存在：{}",
            path.display()
        )));
    }
    load_faces_from_file(path, role).map_err(|reason| {
        FrameError::Capability(format!(
            "字体配置 video.{field} 无法加载（{}）：{reason}",
            path.display()
        ))
    })
}

fn missing_font_error() -> FrameError {
    let mut tried = auto_candidates(Weight::Bold);
    tried.extend(auto_candidates(Weight::Regular));
    let list = tried
        .iter()
        .take(8)
        .map(|p| p.display().to_string())
        .collect::<Vec<_>>()
        .join("、");
    FrameError::Capability(format!(
        "找不到可用的中文字体；已探测：{}。请在配置的 video.font_bold / video.font_regular 指定中文字体文件。",
        if list.is_empty() { "系统默认字体目录".to_string() } else { list }
    ))
}

// ---------------------------------------------------------------------------
// Layout helpers
// ---------------------------------------------------------------------------

const NO_LINE_START: &str = "，。、；：？！）】》」』〕〉〗〙〛”’…—～·,.;:?!)]}%‰°｡｣､";
const NO_LINE_END: &str = "（【《「『〔〈〖〘〚“‘([{￥$";

fn is_word_char(c: char) -> bool {
    c.is_ascii_alphanumeric()
        || matches!(
            c,
            '_' | '\'' | '+' | '-' | '.' | '/' | '%' | '#' | '@' | '&' | '=' | '~' | '^'
        )
}

/// Whether a line may break between `prev` and `cur`.
fn breakable_between(prev: char, cur: char) -> bool {
    if cur.is_whitespace() {
        // Spaces stay at the end of the previous token and are trimmed when
        // the line is measured.
        return false;
    }
    if prev.is_whitespace() {
        return true;
    }
    if NO_LINE_START.contains(cur) {
        return false;
    }
    if NO_LINE_END.contains(prev) {
        return false;
    }
    if is_word_char(prev) && is_word_char(cur) {
        return false;
    }
    true
}

fn clean_text(text: &str) -> String {
    text.replace("\r\n", "\n")
        .replace('\r', "\n")
        .replace('\t', "    ")
        .replace('\u{00A0}', " ")
}

fn blend_glyph(
    pix: &mut Pixmap,
    left: i32,
    top: i32,
    bitmap: &[u8],
    gw: i32,
    gh: i32,
    color: Rgb,
    opacity: f32,
) {
    if gw <= 0 || gh <= 0 || bitmap.is_empty() || opacity <= 0.002 {
        return;
    }
    let pw = pix.width() as i32;
    let ph = pix.height() as i32;
    let x0 = left.max(0);
    let y0 = top.max(0);
    let x1 = (left + gw).min(pw);
    let y1 = (top + gh).min(ph);
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    let op = (opacity.clamp(0.0, 1.0) * 255.0).round() as u32;
    if op == 0 {
        return;
    }
    let (sr, sg, sb) = (color.0 as u32, color.1 as u32, color.2 as u32);
    let stride = pw as usize * 4;
    let data = pix.data_mut();
    for y in y0..y1 {
        let gy = (y - top) as usize;
        let mut di = y as usize * stride + x0 as usize * 4;
        let mut gi = gy * gw as usize + (x0 - left) as usize;
        for _ in x0..x1 {
            let cov = bitmap[gi] as u32;
            if cov != 0 {
                let a = (cov * op + 127) / 255;
                if a != 0 {
                    let inv = 255 - a;
                    data[di] = ((data[di] as u32 * inv + sr * a + 127) / 255) as u8;
                    data[di + 1] = ((data[di + 1] as u32 * inv + sg * a + 127) / 255) as u8;
                    data[di + 2] = ((data[di + 2] as u32 * inv + sb * a + 127) / 255) as u8;
                    // Premultiplied source-over also applies to the transparent
                    // caption plane. Opaque plates stay at alpha 255.
                    data[di + 3] = (a + (data[di + 3] as u32 * inv + 127) / 255) as u8;
                }
            }
            di += 4;
            gi += 1;
        }
    }
}

impl TextEngine {
    /// Load the configured fonts (falling back to common CJK fonts on
    /// Windows, macOS and Linux). Explicitly configured font paths must load.
    pub fn load(video: &VideoConfig) -> Result<Self> {
        let mut faces: Vec<Face> = Vec::new();
        let push = |faces: &mut Vec<Face>, face: Face| -> u16 {
            let idx = faces.len() as u16;
            faces.push(face);
            idx
        };
        let mut bold_idx: Option<u16> = None;
        let mut regular_idx: Option<u16> = None;
        if let Some(path) = &video.font_bold {
            let face = load_required(path, Weight::Bold, "font_bold")?;
            bold_idx = Some(push(&mut faces, face));
        }
        if let Some(path) = &video.font_regular {
            let face = load_required(path, Weight::Regular, "font_regular")?;
            regular_idx = Some(push(&mut faces, face));
        }
        if bold_idx.is_none() {
            if let Some(face) = auto_detect(Weight::Bold) {
                bold_idx = Some(push(&mut faces, face));
            }
        }
        if regular_idx.is_none() {
            if let Some(face) = auto_detect(Weight::Regular) {
                regular_idx = Some(push(&mut faces, face));
            }
        }
        if bold_idx.is_none() {
            bold_idx = regular_idx;
        }
        if regular_idx.is_none() {
            regular_idx = bold_idx;
        }
        let (Some(bold), Some(regular)) = (bold_idx, regular_idx) else {
            return Err(missing_font_error());
        };
        let covers_cjk = |i: u16, faces: &[Face]| {
            faces[i as usize].font.has_glyph('中') || faces[i as usize].font.has_glyph('文')
        };
        if !covers_cjk(bold, &faces) && !covers_cjk(regular, &faces) {
            // A configured Latin-only font plus a system CJK fallback keeps
            // mixed Chinese/Latin typography working.
            let mut fallback: Option<Face> = None;
            for path in auto_candidates(Weight::Regular)
                .into_iter()
                .chain(auto_candidates(Weight::Bold))
            {
                if !path.is_file() {
                    continue;
                }
                if let Ok(face) = load_faces_from_file(&path, Weight::Regular) {
                    if face.font.has_glyph('中') || face.font.has_glyph('文') {
                        fallback = Some(face);
                        break;
                    }
                }
            }
            match fallback {
                Some(face) => {
                    faces.push(face);
                }
                None => {
                    let mut tried = auto_candidates(Weight::Bold);
                    tried.extend(auto_candidates(Weight::Regular));
                    let list = tried
                        .iter()
                        .take(8)
                        .map(|p| p.display().to_string())
                        .collect::<Vec<_>>()
                        .join("、");
                    return Err(FrameError::Capability(format!(
                        "配置的字体不包含中文字形，且未找到可用的系统中文字体（已探测：{}）。请在 video.font_bold / video.font_regular 指定中文字体文件。",
                        if list.is_empty() { "系统默认字体目录".to_string() } else { list }
                    )));
                }
            }
        }
        Ok(Self {
            faces,
            bold,
            regular,
            cache: HashMap::new(),
        })
    }

    /// Human readable summary used by the sample binary and diagnostics.
    pub fn describe(&self) -> String {
        let bold = &self.faces[self.bold as usize];
        let regular = &self.faces[self.regular as usize];
        format!(
            "bold={} ({}) | regular={} ({})",
            bold.name, bold.path, regular.name, regular.path
        )
    }

    fn face_for(&self, weight: Weight, ch: char) -> Option<u16> {
        let (first, second) = match weight {
            Weight::Bold => (self.bold, self.regular),
            Weight::Regular => (self.regular, self.bold),
        };
        if self.faces[first as usize].font.has_glyph(ch) {
            return Some(first);
        }
        if second != first && self.faces[second as usize].font.has_glyph(ch) {
            return Some(second);
        }
        for (i, face) in self.faces.iter().enumerate() {
            if i != first as usize && i != second as usize && face.font.has_glyph(ch) {
                return Some(i as u16);
            }
        }
        None
    }

    fn glyph_advance(&self, weight: Weight, ch: char, px: f32) -> f32 {
        if let Some(idx) = self.face_for(weight, ch) {
            self.faces[idx as usize].font.metrics(ch, px).advance_width
        } else if ch.is_whitespace() {
            px * 0.30
        } else {
            px * 0.80
        }
    }

    /// Advance width of a single line, including `tracking` between chars.
    pub fn measure(&self, text: &str, weight: Weight, px: f32, tracking: f32) -> f32 {
        let mut width = 0.0f32;
        let mut count = 0usize;
        for ch in text.chars() {
            if ch == '\r' || ch == '\n' {
                continue;
            }
            width += self.glyph_advance(weight, ch, px);
            count += 1;
        }
        if count > 1 {
            width += tracking * (count - 1) as f32;
        }
        width.max(0.0)
    }

    fn glyph(&mut self, face: u16, ch: char, px: f32) -> &Glyph {
        let key = GlyphKey {
            face,
            ch,
            px_bits: px.to_bits(),
        };
        if !self.cache.contains_key(&key) {
            let (metrics, bitmap) = self.faces[face as usize].font.rasterize(ch, px);
            let glyph = Glyph {
                bitmap,
                width: metrics.width as i32,
                height: metrics.height as i32,
                xmin: metrics.xmin,
                ymin: metrics.ymin,
                advance: metrics.advance_width,
            };
            self.cache.insert(key, glyph);
        }
        self.cache.get(&key).expect("glyph was just inserted")
    }

    /// Balanced wrap: the minimum number of lines is used, then line breaks
    /// are chosen to minimize the sum of squared raggedness. Explicit newlines
    /// are always respected and closing punctuation is kept off line starts.
    pub fn wrap(
        &self,
        text: &str,
        weight: Weight,
        px: f32,
        tracking: f32,
        max_width: f32,
    ) -> Vec<Line> {
        let clean = clean_text(text);
        if clean.trim().is_empty() || px <= 0.0 {
            return Vec::new();
        }
        let max_width = max_width.max(1.0);
        let mut out: Vec<Line> = Vec::new();
        for raw_para in clean.split('\n') {
            let para = raw_para.trim();
            if para.is_empty() {
                out.push(Line {
                    text: String::new(),
                    width: 0.0,
                });
                continue;
            }
            let tokens = self.tokenize(para, weight, px, tracking, max_width);
            if tokens.is_empty() {
                out.push(Line {
                    text: String::new(),
                    width: 0.0,
                });
                continue;
            }
            let n = tokens.len();
            // widths[i][j] = visual width of tokens[i..j] (trailing spaces trimmed).
            let mut widths = vec![vec![f32::INFINITY; n + 1]; n + 1];
            for i in 0..n {
                let mut joined = String::new();
                for j in (i + 1)..=n {
                    joined.push_str(&tokens[j - 1]);
                    widths[i][j] = self.measure(joined.trim_end(), weight, px, tracking);
                }
            }
            let mut chosen: Option<Vec<Line>> = None;
            // Prefer clause boundaries (CJK punctuation / whitespace) over
            // arbitrary mid-phrase CJK breaks when raggedness is comparable.
            // This keeps phrases such as “对不上，” together without letting a
            // badly unbalanced split win merely because a comma is present.
            let soft = |token: &str| {
                token
                    .chars()
                    .last()
                    .is_some_and(|c| c.is_whitespace() || "，。；：！？、,.!?;:".contains(c))
            };
            let non_clause_penalty = max_width * max_width * 0.35;
            // Soft constraints only: a tight column must still have a solution.
            // Avoid starting a line on a particle or stranding a preposition.
            let awkward: Vec<_> = tokens.windows(2).map(|pair| {
                matches!((pair[0].chars().last(), pair[1].chars().next()),
                    (Some('是'), Some('否')) | (Some('有'), Some('没')) | (Some('可'), Some('以'))
                    | (Some('因'), Some('为')) | (Some('如'), Some('果')) | (Some('所'), Some('以')))
                    || pair[1].starts_with(['的','了','着','吗','呢','吧','地','得','么','上'])
                    || pair[0].ends_with(['把','将','从','给','向','被','让','与','和','为','小','大','新','老','好','很','太','最','更'])
            }).collect();
            for k in 1..=n {
                let inf = f32::INFINITY;
                let mut dp = vec![vec![inf; n + 1]; k + 1];
                let mut prev = vec![vec![usize::MAX; n + 1]; k + 1];
                dp[0][0] = 0.0;
                for l in 1..=k {
                    for j in l..=n {
                        let mut best = inf;
                        let mut best_i = usize::MAX;
                        for i in (l - 1)..j {
                            if dp[l - 1][i].is_finite() && widths[i][j] <= max_width + 0.01 {
                                let slack = (max_width - widths[i][j]).max(0.0);
                                let mut cost = dp[l - 1][i] + slack * slack;
                                // `i` is the first token of line `l`; the
                                // boundary before it is a clause break when the
                                // previous token ends in punctuation/space.
                                if i > 0 && !soft(&tokens[i - 1]) {
                                    cost += non_clause_penalty;
                                    if awkward[i - 1] {
                                        cost += max_width * max_width * 0.16;
                                    }
                                }
                                if cost < best {
                                    best = cost;
                                    best_i = i;
                                }
                            }
                        }
                        dp[l][j] = best;
                        prev[l][j] = best_i;
                    }
                }
                if dp[k][n].is_finite() {
                    let mut ranges = Vec::with_capacity(k);
                    let mut j = n;
                    for l in (1..=k).rev() {
                        let i = prev[l][j];
                        ranges.push((i, j));
                        j = i;
                    }
                    ranges.reverse();
                    chosen = Some(
                        ranges
                            .into_iter()
                            .map(|(i, j)| Line {
                                text: tokens[i..j].concat().trim_end().to_string(),
                                width: widths[i][j],
                            })
                            .collect(),
                    );
                    break;
                }
            }
            let lines = chosen
                .unwrap_or_else(|| self.char_wrap_fallback(para, weight, px, tracking, max_width));
            out.extend(lines);
        }
        out
    }

    fn tokenize(
        &self,
        para: &str,
        weight: Weight,
        px: f32,
        tracking: f32,
        max_width: f32,
    ) -> Vec<String> {
        let mut raw: Vec<String> = Vec::new();
        let mut cur = String::new();
        let mut prev: Option<char> = None;
        for ch in para.chars() {
            if let Some(p) = prev {
                if !cur.is_empty() && breakable_between(p, ch) {
                    raw.push(std::mem::take(&mut cur));
                }
            }
            cur.push(ch);
            prev = Some(ch);
        }
        if !cur.is_empty() {
            raw.push(cur);
        }
        // A single Latin token (URL, long number) may be wider than the
        // column; split only those overlong tokens by character.
        let mut out: Vec<String> = Vec::with_capacity(raw.len());
        for token in raw {
            if token.chars().count() <= 1
                || self.measure(token.trim_end(), weight, px, tracking) <= max_width + 0.01
            {
                out.push(token);
                continue;
            }
            let mut chunk = String::new();
            for ch in token.chars() {
                let mut trial = chunk.clone();
                trial.push(ch);
                if !chunk.is_empty()
                    && self.measure(trial.trim_end(), weight, px, tracking) > max_width + 0.01
                {
                    out.push(std::mem::take(&mut chunk));
                    chunk.push(ch);
                } else {
                    chunk = trial;
                }
            }
            if !chunk.is_empty() {
                out.push(chunk);
            }
        }
        out
    }

    fn char_wrap_fallback(
        &self,
        para: &str,
        weight: Weight,
        px: f32,
        tracking: f32,
        max_width: f32,
    ) -> Vec<Line> {
        let mut lines: Vec<Line> = Vec::new();
        let mut cur = String::new();
        for ch in para.chars() {
            let mut trial = cur.clone();
            trial.push(ch);
            let w = self.measure(trial.trim_end(), weight, px, tracking);
            if !cur.is_empty() && w > max_width + 0.01 {
                let text = cur.trim_end().to_string();
                let width = self.measure(&text, weight, px, tracking);
                lines.push(Line { text, width });
                cur.clear();
            }
            cur.push(ch);
        }
        if !cur.trim().is_empty() {
            let text = cur.trim_end().to_string();
            let width = self.measure(&text, weight, px, tracking);
            lines.push(Line { text, width });
        }
        lines
    }

    /// Lay out a block of text. `line_height_ratio` is a multiple of `px`.
    pub fn layout(
        &self,
        text: &str,
        weight: Weight,
        px: f32,
        tracking: f32,
        max_width: f32,
        line_height_ratio: f32,
    ) -> TextBlock {
        let lines = self.wrap(text, weight, px, tracking, max_width);
        TextBlock {
            lines,
            px,
            line_height: px * line_height_ratio,
            tracking,
            weight,
        }
    }

    /// Break a single spoken cue only where its measured visual width requires
    /// it; prefer a nearby punctuation boundary instead of an arbitrary token
    /// split (for example, inside a date or a number).
    pub fn wrap_cue(
        &self,
        text: &str,
        weight: Weight,
        px: f32,
        tracking: f32,
        max_width: f32,
    ) -> Vec<String> {
        const SOFT: &str = "，。；：！？、,.!?;: ";
        let mut lines = Vec::new();
        let mut rest = text.trim();
        while !rest.is_empty() {
            if self.measure(rest, weight, px, tracking) <= max_width + 0.01 {
                lines.push(rest.to_string());
                break;
            }
            let mut extent = 0usize;
            let mut candidate = 0usize;
            for (i, c) in rest.char_indices() {
                let width = self.measure(&rest[..i + c.len_utf8()], weight, px, tracking);
                if width > max_width + 0.01 {
                    break;
                }
                extent = i + c.len_utf8();
                if SOFT.contains(c) {
                    candidate = extent;
                }
            }
            if extent == 0 {
                extent = rest
                    .chars()
                    .next()
                    .map(char::len_utf8)
                    .unwrap_or(rest.len());
            }
            // A boundary at the start is not a split. Keep some context on the
            // left so a terminal comma cannot leave a single glyph orphaned.
            let chosen = if candidate > 0
                && rest[..candidate]
                    .chars()
                    .filter(|c| !SOFT.contains(*c))
                    .count()
                    >= 4
            {
                candidate
            } else {
                extent
            };
            lines.push(rest[..chosen].trim().to_string());
            rest = rest[chosen..].trim_start();
        }
        lines.retain(|line| !line.is_empty());
        lines
    }

    /// Draw one line with its baseline at `baseline`. Returns the pen position
    /// after the line. `opacity` is applied to each glyph's coverage.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_line(
        &mut self,
        pix: &mut Pixmap,
        text: &str,
        weight: Weight,
        px: f32,
        x: f32,
        baseline: f32,
        color: Rgb,
        tracking: f32,
        opacity: f32,
    ) -> f32 {
        let mut pen = x;
        if opacity <= 0.002 || text.is_empty() || px <= 0.0 {
            return pen;
        }
        for (i, ch) in text.char_indices() {
            if ch == '\r' || ch == '\n' {
                continue;
            }
            if let Some(face) = self.face_for(weight, ch) {
                let (advance, xmin, ymin, gw, gh) = {
                    let glyph = self.glyph(face, ch, px);
                    (
                        glyph.advance,
                        glyph.xmin,
                        glyph.ymin,
                        glyph.width,
                        glyph.height,
                    )
                };
                if gw > 0 && gh > 0 {
                    let left = pen.round() as i32 + xmin;
                    let top = baseline.round() as i32 - ymin - gh;
                    // Re-borrow the bitmap after the short metric borrow above.
                    let key = GlyphKey {
                        face,
                        ch,
                        px_bits: px.to_bits(),
                    };
                    if let Some(glyph) = self.cache.get(&key) {
                        blend_glyph(pix, left, top, &glyph.bitmap, gw, gh, color, opacity);
                    }
                }
                pen += advance;
            } else if ch.is_whitespace() {
                pen += px * 0.30;
            } else {
                // Unsupported symbol: draw a quiet tofu block rather than
                // dropping the character silently.
                let side = px * 0.62;
                let left = pen + px * 0.09;
                let top = baseline - px * 0.78;
                if let Some(path) = rounded_rect_path(left, top, side, side, px * 0.08) {
                    let mut paint = Paint::default();
                    paint.anti_alias = true;
                    paint.shader = Shader::SolidColor(with_alpha(color, opacity * 0.52));
                    pix.fill_path(
                        &path,
                        &paint,
                        FillRule::Winding,
                        Transform::identity(),
                        None,
                    );
                }
                pen += px * 0.80;
            }
            if i + ch.len_utf8() < text.len() {
                pen += tracking;
            }
        }
        pen
    }

    /// Draw a laid-out block. Pass `center_x = Some(x)` for centered lines.
    pub fn draw_block(
        &mut self,
        pix: &mut Pixmap,
        block: &TextBlock,
        x: f32,
        top: f32,
        color: Rgb,
        opacity: f32,
        center_x: Option<f32>,
    ) {
        if opacity <= 0.002 {
            return;
        }
        for (i, line) in block.lines.iter().enumerate() {
            if line.text.is_empty() {
                continue;
            }
            let left = match center_x {
                Some(cx) => cx - line.width * 0.5,
                None => x,
            };
            let baseline = top + i as f32 * block.line_height + block.px * BASELINE_RATIO;
            self.draw_line(
                pix,
                &line.text,
                block.weight,
                block.px,
                left,
                baseline,
                color,
                block.tracking,
                opacity,
            );
        }
    }
}

/// Find the byte offset of a punctuation-delimited trailing clause that can be
/// colored as emphasis on a single-line headline. Returns `None` when the
/// headline should stay monochrome.
pub(crate) fn emphasis_split(line: &str) -> Option<usize> {
    let mut best: Option<usize> = None;
    for (idx, ch) in line.char_indices() {
        if matches!(ch, '，' | '：' | '；' | '—') {
            let tail = line[idx + ch.len_utf8()..].trim();
            let head = line[..idx].trim();
            if head.chars().count() >= 2 && tail.chars().count() >= 2 {
                best = Some(idx + ch.len_utf8());
            }
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    fn engine() -> TextEngine {
        TextEngine::load(&VideoConfig::default()).expect("system CJK font should be discoverable")
    }

    #[test]
    fn loads_cjk_font_and_describes_it() {
        let engine = engine();
        let text = engine.describe();
        assert!(!text.is_empty());
        assert!(engine.faces[engine.bold as usize].font.has_glyph('中'));
        assert!(engine.faces[engine.regular as usize].font.has_glyph('文'));
    }

    #[test]
    fn wraps_headlines_on_pixel_width_and_balances_lines() {
        let engine = engine();
        let block = engine.layout("别再换个智能体重来", Weight::Bold, 112.0, 0.0, 912.0, 1.22);
        assert_eq!(block.lines.len(), 2);
        assert!(block.lines.iter().all(|line| line.width <= 912.0));
        let counts: Vec<usize> = block
            .lines
            .iter()
            .map(|line| line.text.chars().count())
            .collect();
        assert_eq!(counts.iter().sum::<usize>(), 9);
        assert!(
            counts.iter().all(|count| *count >= 3 && *count <= 6),
            "unexpected balanced split: {counts:?}"
        );

        let long = engine.layout(
            "把重复的事交给流水线把重复的事交给流水线",
            Weight::Bold,
            112.0,
            0.0,
            912.0,
            1.22,
        );
        assert!(long.lines.len() <= 3);
        assert!(long.lines.iter().all(|line| line.width <= 912.0));
    }

    #[test]
    fn keeps_chinese_closing_punctuation_off_line_starts() {
        let engine = engine();
        let lines = engine.wrap(
            "先写稿，再配音。时间轴跟声音走，不靠猜。",
            Weight::Regular,
            50.0,
            0.0,
            300.0,
        );
        assert!(lines.len() >= 2);
        for line in &lines {
            let first = line.text.chars().next().unwrap();
            assert!(
                !"，。、；：？！）》」』".contains(first),
                "line starts with punctuation: {}",
                line.text
            );
            assert!(line.width <= 300.0 + 0.01);
        }
    }

    #[test]
    fn prefers_clause_break_at_punctuation_over_mid_phrase_split() {
        let engine = engine();
        let block = engine.layout(
            "一条对不上，就不能用",
            Weight::Bold,
            108.0,
            0.0,
            777.6,
            1.22,
        );
        assert_eq!(block.lines.len(), 2);
        assert_eq!(
            block.lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(),
            vec!["一条对不上，", "就不能用"]
        );
    }

    #[test]
    fn keeps_latin_words_together_when_they_fit() {
        let engine = engine();
        let lines = engine.wrap(
            "A stable pipeline for video production",
            Weight::Regular,
            48.0,
            0.0,
            420.0,
        );
        let joined = lines
            .iter()
            .map(|l| l.text.as_str())
            .collect::<Vec<_>>()
            .join(" | ");
        assert!(joined.contains("pipeline"), "unexpected breaks: {joined}");
        for line in &lines {
            assert!(line.width <= 420.0 + 0.01);
        }
    }

    #[test]
    fn rasterizes_without_panicking_and_increases_coverage() {
        let mut engine = engine();
        let mut pix = Pixmap::new(200, 100).unwrap();
        pix.fill(tiny_skia::Color::from_rgba8(10, 12, 20, 255));
        let before: u32 = pix.data().iter().map(|&b| b as u32).sum();
        engine.draw_line(
            &mut pix,
            "中文Ag",
            Weight::Bold,
            40.0,
            10.0,
            70.0,
            Rgb::WHITE,
            0.0,
            1.0,
        );
        let after: u32 = pix.data().iter().map(|&b| b as u32).sum();
        assert!(after > before + 1000);
        // Half opacity must produce fewer bright pixels than full opacity.
        let mut pix2 = Pixmap::new(200, 100).unwrap();
        pix2.fill(tiny_skia::Color::from_rgba8(10, 12, 20, 255));
        engine.draw_line(
            &mut pix2,
            "中文Ag",
            Weight::Bold,
            40.0,
            10.0,
            70.0,
            Rgb::WHITE,
            0.0,
            0.5,
        );
        let half: u32 = pix2.data().iter().map(|&b| b as u32).sum();
        assert!(half > before && half < after);
    }
}

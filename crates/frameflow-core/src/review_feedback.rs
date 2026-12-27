//! Route free-form human review notes to the part of the pipeline that can
//! actually act on them.
//!
//! A note such as “左上角 LOGO 不是最新小芽” is about the renderer/branding,
//! not a request to make the presenter say “LOGO 已换新”. Previously the note
//! was forwarded to the script model only, so the model dutifully wrote the
//! internal change into scene copy while the old renderer still emitted the
//! old logo. This classifier keeps visual/system feedback visual: brand-only
//! notes can be answered by re-rendering the same script on a renderer that
//! owns the brand, while content/style notes still go through script rewrite
//! with explicit guardrails.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct FeedbackScope {
    /// Logo, wordmark, app name, header/footer chrome, watermark, icon…
    pub brand: bool,
    /// “像 PPT / 静态 / 单调 / 节奏 / 字幕 / 排版 / 动效 / 封面 / 配色”…
    pub visual_style: bool,
    /// Subjective wording that may be about copy, voice or structure. We keep
    /// this deliberately broad because unknown feedback must reach the model,
    /// never be silently dropped.
    pub other: bool,
}

impl FeedbackScope {
    pub fn has_visual(&self) -> bool {
        self.brand || self.visual_style
    }

    /// True when the note asks only for a renderer/brand refresh and contains
    /// no copy or pacing ask for the model. Such a note does not justify
    /// rewriting the script (and must not burn a paid model call).
    pub fn brand_only(&self) -> bool {
        self.brand && !self.visual_style && !self.other
    }
}

const BRAND_WORDS: &[&str] = &[
    "logo",
    "标识",
    "标志",
    "应用名",
    "应用名称",
    "品牌名",
    "品牌",
    "页眉",
    "页脚",
    "角标",
    "水印",
    "图标",
];

const STYLE_WORDS: &[&str] = &[
    "ppt",
    "幻灯片",
    "课件",
    "静态",
    "太单调",
    "太素",
    "像文档",
    "模板",
    "版式",
    "画面",
    "美术",
    "配色",
    "颜色",
    "字体",
    "字号",
    "字幕",
    "排版",
    "动画",
    "动效",
    "转场",
    "封面",
    "竖屏",
    "横屏",
    "比例",
    "遮挡",
    "重叠",
    "裁切",
    "节奏",
    "太快",
    "太慢",
    "不够生动",
    "没有变化",
    "不动",
    "很空",
    "像卡片",
];

// Clearly non-visual asks. Even when a note also mentions the logo, these
// words mean the operator expects a script/voice edit as well.
const OTHER_WORDS: &[&str] = &[
    "口播",
    "台词",
    "文案",
    "文案稿",
    "标题",
    "简介",
    "话题",
    "tag",
    "配音",
    "声音",
    "语气",
    "语速",
    "读错",
    "念错",
    "错别字",
    "事实",
    "来源",
    "数据",
    "数字",
    "逻辑",
    "开头",
    "结尾",
    "内容",
    "太啰嗦",
    "更直接",
    "重写",
    "删掉",
    "增加",
    "补充",
    "换成",
    "改成",
];

/// Classify a review note without calling a model. Matching is ASCII
/// case-insensitive and otherwise substring-based, which is intentional for
/// short Chinese feedback such as “左上角LOGO还是旧版，而且像PPT”.
pub fn classify_review_feedback(note: &str) -> FeedbackScope {
    let lower = note.to_lowercase();
    let brand = BRAND_WORDS.iter().any(|word| lower.contains(word));
    let visual_style = STYLE_WORDS.iter().any(|word| lower.contains(word));
    // Words such as “标题/封面” can describe layout or copy. Treat any such
    // overlap as other so the model receives the note instead of us skipping
    // a legitimate writing request. Only brand words plus no other signal
    // qualifies as a deterministic brand-only refresh.
    // Anything that is not recognisably visual is kept on the model path.
    // This makes unknown feedback fail open (never silently skipped).
    let other = OTHER_WORDS.iter().any(|word| lower.contains(word))
        || (!brand && !visual_style);
    FeedbackScope {
        brand,
        visual_style,
        other,
    }
}

/// Additional system-prompt guardrails for the script model. The note itself
/// is still included verbatim by the caller; this text explains which part of
/// the pipeline owns which request and prevents writing implementation details
/// into the viewer-facing script.
pub fn revision_route_guidance(scope: &FeedbackScope) -> String {
    if !scope.has_visual() {
        return String::new();
    }
    let mut guidance = String::from("\n\n【退回意见的路由：画面/品牌类要求】\n");
    guidance.push_str("运营者的退回意见中有一部分属于成片品牌、版式或画面呈现，由小芽渲染器/项目样式负责，不是让口播把内部修改写成内容。\n");
    if scope.brand {
        guidance.push_str("品牌标识（LOGO、页眉、应用名称、角标）由渲染器的「小芽」品牌层统一绘制，当前版本已经更新。不要写“现在叫小芽，LOGO也换新”“页面已更新”这类制作过程说明；除非运营者明确要以品牌更名作为选题，否则不要在 headline、subheadline、narration、description、visual_points、cover 里描述或复述 logo/名称变更。\n");
    }
    if scope.visual_style {
        guidance.push_str("对“像 PPT / 静态 / 单调 / 节奏慢 / 画面没变化”的意见，必须真正改变分镜与导演设计，而不是只替换同义词：首幕用 hook；相邻幕使用不同的 visual_kind（至少 4 种）；每幕给出 2–3 个能在幕内逐拍出现的 visual_points；重排为 6–9 幕、2–3 个主体因果节拍并控制单幕节奏。不能把“画面更好/更有节奏”写成口播台词。\n");
    }
    guidance.push_str("画面呈现要求由渲染器执行；脚本只需保留原选题、事实与重点，并给出清晰的视觉导演字段。");
    guidance
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logo_note_is_brand_only_not_a_request_to_talk_about_the_logo() {
        let scope = classify_review_feedback("你的视频页面的LOGO都不是最新的小芽");
        assert!(scope.brand);
        assert!(!scope.visual_style);
        assert!(!scope.other);
        assert!(scope.brand_only());
    }

    #[test]
    fn ppt_note_is_visual_style_and_still_goes_to_script_model() {
        let scope = classify_review_feedback("视频很像ppt，都没有仔细分析并重做视频");
        assert!(scope.visual_style);
        assert!(!scope.brand_only());
        let guidance = revision_route_guidance(&scope);
        assert!(guidance.contains("visual_kind"));
        assert!(guidance.contains("visual_points"));
    }

    #[test]
    fn mixed_logo_and_copy_note_keeps_model_rewrite_enabled() {
        let scope = classify_review_feedback("左上角LOGO还是旧版，口播开头要更直接");
        assert!(scope.brand);
        assert!(!scope.brand_only());
        assert!(scope.other);
    }

    #[test]
    fn unknown_note_is_not_silently_treated_as_brand_only() {
        let scope = classify_review_feedback("再看看，重做一下");
        assert!(!scope.brand_only());
        assert!(!scope.has_visual());
        assert!(scope.other);
    }
}

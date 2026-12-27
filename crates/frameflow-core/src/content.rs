//! 统一内容项目模型：视频、兴趣卡、图文都是「项目」。
//!
//! 内容类型只决定每个阶段怎么满足；五种阶段及其顺序对所有类型固定不变：
//! 热点分析与素材收集 → 选题 → 制作 → 审核 → 发布。
//! 每个类型的差异由 `frameflow-app` 的 `ProjectStrategy` 实现，不在流程层写
//! `if kind == ...` 的分支。

use serde::{Deserialize, Serialize};

/// 项目的主类型；细分格式由内容项目的 subtype 声明。
#[derive(
    Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, PartialOrd, Ord, Default,
)]
#[serde(rename_all = "snake_case")]
pub enum ContentKind {
    #[default]
    Video,
    InterestCard,
    ImageText,
}

impl ContentKind {
    /// 已实现的内容类型；顺序也是统一项目列表里的类型顺序。
    pub const ALL: [Self; 3] = [Self::Video, Self::InterestCard, Self::ImageText];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Video => "video",
            Self::InterestCard => "interest_card",
            Self::ImageText => "image_text",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Video => "视频",
            Self::InterestCard => "兴趣卡",
            Self::ImageText => "图文",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "video" => Some(Self::Video),
            "interest_card" | "interest-card" | "card" => Some(Self::InterestCard),
            "image_text" | "image-text" | "article" => Some(Self::ImageText),
            _ => None,
        }
    }
}

/// 所有内容类型共用的五步流程。顺序固定，不能由策略改动。
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum PipelineStage {
    Research,
    Topic,
    Production,
    Review,
    Publish,
}

impl PipelineStage {
    pub const ORDER: [Self; 5] = [
        Self::Research,
        Self::Topic,
        Self::Production,
        Self::Review,
        Self::Publish,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Research => "research",
            Self::Topic => "topic",
            Self::Production => "production",
            Self::Review => "review",
            Self::Publish => "publish",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Research => "热点分析与素材收集",
            Self::Topic => "选题",
            Self::Production => "制作",
            Self::Review => "审核",
            Self::Publish => "发布",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::Research => "热点与素材",
            Self::Topic => "选题",
            Self::Production => "制作",
            Self::Review => "审核",
            Self::Publish => "发布",
        }
    }

    pub fn index(self) -> usize {
        Self::ORDER
            .iter()
            .position(|stage| *stage == self)
            .unwrap_or(0)
    }
}

/// 单个项目在一个阶段上的状态。由内容策略根据各自的真实数据推导。
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum StageState {
    /// 尚未开始。
    Todo,
    /// 当前应推进的阶段。
    Current,
    /// 已满足该阶段的完成条件。
    Done,
    /// 被驳回、存在高风险或失败，需要先处理。
    Blocked,
}

impl StageState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Todo => "todo",
            Self::Current => "current",
            Self::Done => "done",
            Self::Blocked => "blocked",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Todo => "待开始",
            Self::Current => "当前阶段",
            Self::Done => "已完成",
            Self::Blocked => "需先处理",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pipeline_order_and_labels_are_fixed() {
        assert_eq!(
            PipelineStage::ORDER.map(|stage| stage.label()),
            ["热点分析与素材收集", "选题", "制作", "审核", "发布"]
        );
        assert_eq!(
            PipelineStage::ORDER.map(|stage| stage.index()),
            [0, 1, 2, 3, 4]
        );
        for stage in PipelineStage::ORDER {
            let json = serde_json::to_string(&stage).unwrap();
            assert_eq!(json, format!("\"{}\"", stage.as_str()));
        }
    }

    #[test]
    fn content_kinds_are_extensible_and_round_trip() {
        for kind in ContentKind::ALL {
            let json = serde_json::to_string(&kind).unwrap();
            assert_eq!(json, format!("\"{}\"", kind.as_str()));
            assert_eq!(ContentKind::parse(kind.as_str()), Some(kind));
        }
        assert_eq!(
            ContentKind::parse("interest-card"),
            Some(ContentKind::InterestCard)
        );
        assert_eq!(ContentKind::parse("image_text"), Some(ContentKind::ImageText));
    }
}

//! Account-owned editorial rules. These are local configuration, not a claim
//! to understand or verify arbitrary text. The planner exposes only enabled
//! directions; the generator records a direction on each new project.
use crate::error::{FrameError, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const PROMO_LINE: &str = "本视频有小芽APP自动制作发出";
pub const HOT_NEWS: &str = "hot_news";
pub const AI_TUTORIAL: &str = "ai_tutorial";
pub const PRODUCT_PROMO: &str = "product_promo";
pub const GENERAL: &str = "general";
pub const DIRECTION_OPTIONS: [(&str, &str, &str); 4] = [
    (GENERAL, "多题材创作", "按账号定位创作知识、教程、故事、资讯、产品或生活内容"),
    (
        HOT_NEWS,
        "AI 热点资讯",
        "先核实来源再讲；没有可核实的新线索时，讲如何判断和验证",
    ),
    (
        AI_TUTORIAL,
        "AI 实用教程",
        "用一个具体任务演示如何用 AI 做成，讲清步骤、输入与边界",
    ),
    (
        PRODUCT_PROMO,
        "小芽产品宣传",
        "演示小芽的真实功能与制作流程，不夸大、不虚构用户反馈",
    ),
];

pub fn direction_label(key: &str) -> Option<&'static str> {
    DIRECTION_OPTIONS
        .iter()
        .find(|(id, _, _)| *id == key)
        .map(|(_, label, _)| *label)
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct EditorialProfile {
    /// Audience, point of view and topics to avoid.
    pub positioning: String,
    /// Enabled content directions. Empty means no editorial policy was saved.
    pub directions: Vec<String>,
    /// Append one short, spoken outro with the fixed product attribution.
    pub promo: bool,
}

impl EditorialProfile {
    pub fn normalized(mut self) -> Self {
        self.positioning = self.positioning.trim().chars().take(1000).collect();
        let mut directions = Vec::new();
        for key in self.directions {
            let key = key.trim().to_ascii_lowercase();
            if direction_label(&key).is_some() && !directions.contains(&key) {
                directions.push(key);
            }
        }
        self.directions = directions;
        self
    }

    pub fn is_configured(&self) -> bool {
        !self.positioning.is_empty() || !self.directions.is_empty() || self.promo
    }

    pub fn validate(&self) -> Result<()> {
        let p = self.clone().normalized();
        if p != *self {
            return Err(FrameError::Validation(
                "请使用有效的创作方向，并检查定位文字。".into(),
            ));
        }
        if p.positioning.chars().count() > 1000 {
            return Err(FrameError::Validation("账号定位最多 1000 字。".into()));
        }
        if p.directions.len() != self.directions.len()
            || p.directions.iter().any(|k| direction_label(k).is_none())
        {
            return Err(FrameError::Validation(
                "内容方向无效，请刷新后重选。".into(),
            ));
        }
        if p.is_configured() && p.directions.is_empty() {
            return Err(FrameError::Validation(
                "请至少选择一个允许的内容方向。".into(),
            ));
        }
        if p.promo && p.directions.is_empty() && p.positioning.is_empty() {
            return Err(FrameError::Validation(
                "启用片尾宣传前，请先选择内容方向。".into(),
            ));
        }
        Ok(())
    }

    pub fn allows(&self, key: &str) -> bool {
        self.directions.iter().any(|k| k == key)
    }

    pub fn direction_labels(&self) -> Vec<&'static str> {
        self.directions
            .iter()
            .filter_map(|k| direction_label(k))
            .collect()
    }

    pub fn direction_options(&self) -> Vec<&'static str> {
        self.directions
            .iter()
            .filter_map(|k| direction_label(k))
            .collect()
    }

    /// Concrete, bounded AI outlines derived from the account's chosen
    /// directions and positioning text. No live-news claim is fabricated.
    pub fn topics_for_day(&self, day_index: usize, count: usize) -> Vec<String> {
        let focus = if self.positioning.trim().is_empty() {
            "AI 实操".to_string()
        } else {
            self.positioning.trim().chars().take(24).collect::<String>()
        };
        let mut out = Vec::new();
        for d in 0..self.directions.len().max(1) {
            let key = self
                .directions
                .get((day_index + d) % self.directions.len().max(1))
                .map(String::as_str)
                .unwrap_or(AI_TUTORIAL);
            if key == GENERAL {
                for angle in ["一个容易误解的细节", "从准备到完成的一次操作", "一个选择改变结果的故事", "换个条件会怎样"] {
                    if out.len() == count { break; }
                    let title = format!("多题材创作：{focus} · {angle}");
                    if !out.contains(&title) { out.push(title); }
                }
                continue;
            }
            let (settled, rows): (&str, &[&str]) = match key {
                HOT_NEWS => (
                    "AI 热点核验",
                    &[
                        "热点该怎么核对：先找原始来源",
                        "一条 AI 新闻里，事实和推测怎么分",
                        "别急着转发：AI 消息三步核验",
                        "找不到出处时，这条 AI 热点怎么讲",
                    ],
                ),
                PRODUCT_PROMO => (
                    "小芽产品实录",
                    &[
                        "用小芽把选题做成一条视频",
                        "小芽怎么把脚本、配音和字幕接起来",
                        "成片发布前，小芽帮你检查什么",
                        "从草稿到成片：小芽的本地工作台演示",
                    ],
                ),
                _ => (
                    "AI 实用教程",
                    &[
                        "让 AI 改稿前，先把任务说清楚",
                        "给 AI 材料时，哪些信息必须标为待核实",
                        "检查 AI 输出：三步找出无依据的内容",
                        "用一个具体任务，演示人机协作流程",
                    ],
                ),
            };
            for row in rows {
                let title = if out.len() < count {
                    format!("{settled}：{row}")
                } else {
                    break;
                };
                if !out.contains(&title) {
                    out.push(title);
                }
            }
            if out.len() >= count {
                break;
            }
        }
        out.truncate(count);
        out
    }
}

pub fn editorial_from_metadata(metadata: &Value) -> EditorialProfile {
    metadata
        .get("editorial")
        .cloned()
        .and_then(|value| serde_json::from_value::<EditorialProfile>(value).ok())
        .map(EditorialProfile::normalized)
        .filter(|profile| !profile.is_configured() || profile.validate().is_ok())
        .unwrap_or_default()
}

/// Snapshot passed into one script request. The fixed attribution line is
/// never model-authored, so a planner cannot turn it into an invented claim.
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(default)]
pub struct ScriptBrief {
    pub direction: String,
    pub positioning: String,
    pub allowed_directions: Vec<String>,
    /// `Some(PROMO_LINE)` when the account has enabled the spoken outro.
    pub promo_line: Option<String>,
    /// Mandate-selected topic is an outline, not already verified news.
    #[serde(default)]
    pub ideation_only: bool,
}

impl ScriptBrief {
    pub fn direction_name(&self) -> &str {
        direction_label(&self.direction).unwrap_or("AI 内容")
    }
    pub fn validate(&self) -> Result<()> {
        if direction_label(&self.direction).is_none()
            || !self.allowed_directions.iter().any(|d| d == &self.direction)
        {
            return Err(crate::error::FrameError::Validation(
                "选题方向未被这个账号允许。请按账号定位重新选择。".into(),
            ));
        }
        if self.positioning.chars().count() > 1000
            || self
                .allowed_directions
                .iter()
                .any(|d| direction_label(d).is_none())
        {
            return Err(crate::error::FrameError::Validation(
                "账号创作要求无效，请更新定位后重试。".into(),
            ));
        }
        if self.promo_line.as_deref().is_some_and(|l| l != PROMO_LINE) {
            return Err(crate::error::FrameError::Validation(
                "片尾宣传语只能使用账号启用的固定文本。".into(),
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn editorial_profile_is_trimmed_bounded_and_round_trips_in_metadata() {
        let p = EditorialProfile {
            positioning: "  AI 实战 ".into(),
            directions: vec![AI_TUTORIAL.into(), AI_TUTORIAL.into(), "unknown".into()],
            promo: true,
        };
        let p = p.normalized();
        assert_eq!(p.directions, [AI_TUTORIAL]);
        let value = json!({"editorial": p});
        assert_eq!(editorial_from_metadata(&value), p);
        assert!(p.validate().is_ok());
        assert!(EditorialProfile {
            directions: vec![AI_TUTORIAL.into()],
            ..Default::default()
        }
        .validate()
        .is_ok());
        assert!(EditorialProfile {
            positioning: "AI".into(),
            ..Default::default()
        }
        .validate()
        .is_err());
        assert!(EditorialProfile {
            positioning: "x".repeat(1001),
            directions: vec![AI_TUTORIAL.into()],
            ..Default::default()
        }
        .validate()
        .is_err());
        assert_eq!(PROMO_LINE, "本视频有小芽APP自动制作发出");
    }
}

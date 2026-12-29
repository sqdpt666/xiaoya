//! 统一项目流水线（策略模式）。
//!
//! 视频、兴趣卡以及未来新增的图文都是同一个「项目」：类型只决定每一步怎么
//! 完成、状态怎么推导，五种阶段的顺序对所有类型固定不变：
//!
//! 1. 热点分析与素材收集（Research）
//! 2. 选题（Topic）
//! 3. 制作（Production）
//! 4. 审核（Review）
//! 5. 发布（Publish）
//!
//! 每种内容类型实现一个 [`ProjectStrategy`]。流程层、API 与 MCP 只依赖策略
//! 接口，不写 `if kind == ...` 的分支；新增类型只需要新增策略并加入注册表。

use crate::interest_card::{InterestCardActionRequest, InterestCardLocal};
use crate::StudioService;
use frameflow_core::content::{ContentKind, PipelineStage, StageState};
use frameflow_core::error::{FrameError, Result};
use frameflow_core::models::{
    AssetFilter, HumanDecision, Project, Publication, PublishStatus, Visibility,
};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::future::Future;
use std::pin::Pin;
use std::fs;

/// 策略动作返回的异步结果。用 boxed future 保持 trait object-safe。
pub type StrategyFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T>> + Send + 'a>>;

#[derive(Debug, Clone, Serialize)]
pub struct StageLabel {
    pub stage: PipelineStage,
    pub label: String,
    pub short_label: String,
}

/// 大步骤下的小步骤（例如「3.1 台本制作」「3.2 配音」）。
///
/// 小步骤同样由内容策略从真实项目数据推导，不单独持久化；顺序与编号固定，
/// 便于 UI、API 与 MCP 直接展示进度。
#[derive(Debug, Clone, Serialize)]
pub struct ContentSubstepView {
    pub id: String,
    /// 展示编号，例如 `3.1`。
    pub code: String,
    pub label: String,
    pub state: StageState,
    pub state_label: String,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ContentKindInfo {
    pub kind: ContentKind,
    pub label: String,
    pub description: String,
    /// 所有类型共用的五步流程（从策略注册表统一生成，不由单个类型定制）。
    pub stages: Vec<StageLabel>,
    pub project_count: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct ContentProjectSummary {
    pub kind: ContentKind,
    pub kind_label: String,
    pub id: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub topic: Option<String>,
    pub current_stage: PipelineStage,
    pub current_stage_label: String,
    /// 五个阶段的状态，按 `PipelineStage::ORDER` 排列；列表页可直接画流程条。
    pub stage_states: Vec<StageState>,
    /// 当前阶段里正在进行（或需先处理）的小步骤，例如 `3.2 配音`。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current_substep: Option<String>,
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub created_at: Option<String>,
    pub updated_at: String,
    pub account_ids: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// 桌面界面里该项目的工作台路由（视频工作台 / 兴趣卡工作区）。
    pub workbench: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ContentStageView {
    pub stage: PipelineStage,
    pub label: String,
    pub short_label: String,
    pub state: StageState,
    pub state_label: String,
    pub summary: String,
    /// 该大步骤下的小步骤（视频的「制作」拆成台本、配音、分镜、制作、检查、成片）。
    /// 尚未定义小步骤的内容类型为空数组。
    pub substeps: Vec<ContentSubstepView>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ContentActionView {
    pub id: String,
    pub label: String,
    pub stage: PipelineStage,
    pub description: String,
    pub enabled: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    pub requires_confirmation: bool,
    /// 仅提示影响范围（可能覆盖已有内容或进入平台审核）；不代替各策略的硬闸门。
    pub dangerous: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ContentWorkflow {
    pub project: ContentProjectSummary,
    pub stages: Vec<ContentStageView>,
    pub actions: Vec<ContentActionView>,
    /// 五步流程的固定顺序（给 UI 与 Agent 展示）。
    pub pipeline: Vec<StageLabel>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ContentKindList {
    pub kinds: Vec<ContentKindInfo>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ContentProjectList {
    pub kinds: Vec<ContentKindInfo>,
    pub projects: Vec<ContentProjectSummary>,
}

/// 内容类型策略。流程层只调用这些方法；具体数据、校验规则与安全闸门留在
/// 各策略及其底层服务里。
pub trait ProjectStrategy: Send + Sync {
    fn kind(&self) -> ContentKind;
    fn label(&self) -> &'static str;
    fn description(&self) -> &'static str;

    /// 本工作区里的该类型项目（统一摘要）。
    fn list(&self, service: &StudioService) -> Result<Vec<ContentProjectSummary>>;

    /// 一个项目的完整五步流程、证据摘要与可用动作。
    fn workflow(&self, service: &StudioService, id: &str) -> Result<ContentWorkflow>;

    /// 执行一个策略动作。`None` 表示需要该策略自行决定（例如新建项目）。
    fn action<'a>(
        &'a self,
        service: &'a StudioService,
        id: Option<&'a str>,
        action: &'a str,
        input: &'a Value,
    ) -> StrategyFuture<'a, Value>;
}

/// 五步流程的统一标签，所有类型共用。
pub fn stage_labels() -> Vec<StageLabel> {
    PipelineStage::ORDER
        .iter()
        .map(|stage| StageLabel {
            stage: *stage,
            label: stage.label().to_string(),
            short_label: stage.short_label().to_string(),
        })
        .collect()
}

/// 根据内容类型取得策略。新增 ContentKind 时这里的 match 会强制补上策略。
pub fn strategy_for(kind: ContentKind) -> &'static dyn ProjectStrategy {
    match kind {
        ContentKind::Video => &VideoStrategy,
        ContentKind::InterestCard => &InterestCardStrategy,
        ContentKind::ImageText => &ImageTextStrategy,
    }
}

fn finalize_stages(
    drafts: &[(PipelineStage, StageState, String)],
) -> (Vec<ContentStageView>, PipelineStage) {
    // 第一个未完成的阶段是当前阶段；若它被阻塞则保持 Blocked。
    let first_pending = drafts
        .iter()
        .position(|(_, state, _)| *state != StageState::Done);
    let current = first_pending
        .map(|index| drafts[index].0)
        .unwrap_or(PipelineStage::Publish);
    let stages = drafts
        .iter()
        .enumerate()
        .map(|(index, (stage, state, summary))| {
            let state = if Some(index) == first_pending && *state != StageState::Blocked {
                StageState::Current
            } else {
                *state
            };
            ContentStageView {
                stage: *stage,
                label: stage.label().to_string(),
                short_label: stage.short_label().to_string(),
                state,
                state_label: state.label().to_string(),
                summary: summary.clone(),
                substeps: Vec::new(),
            }
        })
        .collect();
    (stages, current)
}

/// 小步骤草稿；`state` 只描述小步骤自身是否完成 / 阻塞，未完成用 `Todo`。
#[derive(Debug, Clone)]
struct SubstepDraft {
    id: &'static str,
    label: &'static str,
    state: StageState,
    summary: String,
}

fn substep(
    id: &'static str,
    label: &'static str,
    state: StageState,
    summary: impl Into<String>,
) -> SubstepDraft {
    SubstepDraft {
        id,
        label,
        state,
        summary: summary.into(),
    }
}

/// 把草稿转成对外的小步骤视图，并按大步骤状态标出当前 / 阻塞小步骤：
/// - 大步骤为 Current 时，第一个未完成的小步骤标为 Current；
/// - 大步骤为 Blocked 时，若草稿没有显式阻塞项，则把第一个未完成项标为 Blocked；
/// - 遇到阻塞项时不再把后面未开始的小步骤标成 Current。
fn finalize_substeps(
    stage_index: usize,
    stage_state: StageState,
    drafts: Vec<SubstepDraft>,
) -> Vec<ContentSubstepView> {
    let mut states: Vec<StageState> = drafts.iter().map(|draft| draft.state).collect();
    if let Some(index) = states.iter().position(|state| *state != StageState::Done) {
        match stage_state {
            StageState::Current if states[index] == StageState::Todo => {
                states[index] = StageState::Current;
            }
            StageState::Blocked if !states.contains(&StageState::Blocked) => {
                states[index] = StageState::Blocked;
            }
            _ => {}
        }
    }
    drafts
        .into_iter()
        .zip(states)
        .enumerate()
        .map(|(offset, (draft, state))| ContentSubstepView {
            id: draft.id.to_string(),
            code: format!("{}.{}", stage_index + 1, offset + 1),
            label: draft.label.to_string(),
            state,
            state_label: state.label().to_string(),
            summary: draft.summary,
        })
        .collect()
}

/// 当前可行动的小步骤：只看处于 Current / Blocked 的阶段，避免把已完成阶段里
/// 可选但未收集的小步骤误报成“当前”。
fn active_substep_label(stages: &[ContentStageView]) -> Option<String> {
    let stage = stages
        .iter()
        .find(|stage| matches!(stage.state, StageState::Current | StageState::Blocked))?;
    let substep = stage
        .substeps
        .iter()
        .find(|substep| matches!(substep.state, StageState::Current | StageState::Blocked))
        .or_else(|| stage.substeps.iter().find(|substep| substep.state != StageState::Done))?;
    Some(format!("{} {}", substep.code, substep.label))
}

// ===========================================================================
// 视频策略：复用现有四阶段视频生产线；`Stage` 的配音/画面等细节归入「制作」。
// ===========================================================================

pub struct VideoStrategy;

struct VideoFacts {
    target_count: usize,
    sent_count: usize,
    any_sent: bool,
    submitted: bool,
    unknown: bool,
    preview_count: usize,
    produced: bool,
    ai_current: bool,
    approved: bool,
    rejected: bool,
    high_risk: bool,
}

fn video_facts(project: &Project, publications: &[Publication]) -> VideoFacts {
    let submitted_accounts: BTreeSet<&str> = publications
        .iter()
        .filter(|publication| publication.status == PublishStatus::Submitted)
        .filter_map(|publication| publication.account_id.as_deref())
        .collect();
    let target_count = project.target_account_ids.len();
    let sent_count = project
        .target_account_ids
        .iter()
        .filter(|id| submitted_accounts.contains(id.as_str()))
        .count();
    let any_sent = publications
        .iter()
        .any(|publication| publication.status == PublishStatus::Submitted);
    let submitted = if target_count == 0 {
        any_sent
    } else {
        sent_count == target_count
    };
    let produced =
        project.qa.as_ref().is_some_and(|qa| qa.passed) && project.artifacts.package.is_some();
    let review = &project.review;
    let ai_current = review
        .ai
        .as_ref()
        .is_some_and(|ai| Some(&ai.subject_hash) == review.subject_hash.as_ref());
    let human_current = review.human.subject_hash == review.subject_hash;
    let approved = produced
        && ai_current
        && human_current
        && review.human.decision == HumanDecision::Approved
        && !review.ai.as_ref().is_some_and(|ai| ai.risk_level == "high");
    VideoFacts {
        target_count,
        sent_count,
        any_sent,
        submitted,
        unknown: publications
            .iter()
            .any(|publication| publication.status == PublishStatus::OutcomeUnknown),
        preview_count: publications.len(),
        produced,
        ai_current,
        approved,
        rejected: human_current && review.human.decision == HumanDecision::Rejected,
        high_risk: ai_current && review.ai.as_ref().is_some_and(|ai| ai.risk_level == "high"),
    }
}

fn video_status(project: &Project, facts: &VideoFacts) -> String {
    if facts.unknown {
        return "提交结果待核对".into();
    }
    if facts.submitted {
        return if facts.target_count > 0 {
            format!("已提交 {} 个账号", facts.target_count)
        } else {
            "已提交".into()
        };
    }
    if facts.any_sent {
        return format!("已提交 {}/{} 个账号", facts.sent_count, facts.target_count);
    }
    if facts.approved {
        return "待发布".into();
    }
    if facts.produced {
        if !facts.ai_current {
            return "待 AI 预审".into();
        }
        if facts.rejected {
            return "已退回修改".into();
        }
        if facts.high_risk {
            return "高风险，需修改".into();
        }
        return "待人工审核".into();
    }
    if project.script.is_some() {
        "待制作".into()
    } else {
        "草稿".into()
    }
}

fn video_stage_drafts(
    project: &Project,
    facts: &VideoFacts,
    research_summary: String,
) -> Vec<(PipelineStage, StageState, String)> {
    let topic = project.topic.trim();
    let direction = project
        .direction
        .as_deref()
        .map(|value| {
            frameflow_core::editorial::direction_label(value)
                .unwrap_or(value)
                .to_string()
        })
        .unwrap_or_else(|| "未设置".to_string());

    // 研究/素材阶段：项目立项时已具备选题；这里只如实报告可用的资料。
    let research = (PipelineStage::Research, StageState::Done, research_summary);

    let topic_stage = if topic.is_empty() && project.script.is_none() {
        (
            PipelineStage::Topic,
            StageState::Todo,
            "还没有选题".to_string(),
        )
    } else {
        (
            PipelineStage::Topic,
            StageState::Done,
            format!(
                "选题：{} · 方向：{}",
                if topic.is_empty() { "见脚本" } else { topic },
                direction
            ),
        )
    };

    let production = match (facts.produced, project.script.is_some()) {
        (true, _) => (
            PipelineStage::Production,
            StageState::Done,
            "成片、质检与交付包已生成".to_string(),
        ),
        (false, true) => (
            PipelineStage::Production,
            StageState::Todo,
            "脚本已就绪；尚未完成配音、画面、质检与交付包".to_string(),
        ),
        (false, false) => (
            PipelineStage::Production,
            StageState::Todo,
            "还没有脚本；可先生成脚本并制作".to_string(),
        ),
    };

    let review = if facts.submitted {
        (
            PipelineStage::Review,
            StageState::Done,
            "已提交；审核结论按各账号的发布记录保留".to_string(),
        )
    } else if !facts.produced {
        (
            PipelineStage::Review,
            StageState::Todo,
            "制作完成后进行 AI 预审与人工审核".to_string(),
        )
    } else if !facts.ai_current {
        (
            PipelineStage::Review,
            StageState::Todo,
            "待运行当前版本的 AI 预审".to_string(),
        )
    } else if facts.high_risk {
        (
            PipelineStage::Review,
            StageState::Blocked,
            "AI 预审发现高风险项，需先修改并重新制作".to_string(),
        )
    } else if facts.rejected {
        (
            PipelineStage::Review,
            StageState::Blocked,
            "人工审核已退回，请按意见修改后重新制作".to_string(),
        )
    } else if facts.approved {
        (
            PipelineStage::Review,
            StageState::Done,
            "当前版本已通过 AI 预审与人工审核".to_string(),
        )
    } else {
        (
            PipelineStage::Review,
            StageState::Todo,
            "AI 预审已完成，等待人工审核".to_string(),
        )
    };

    let publish = if facts.submitted {
        (
            PipelineStage::Publish,
            StageState::Done,
            if facts.target_count > 0 {
                format!("已为 {} 个账号提交；是否公开以平台为准", facts.target_count)
            } else {
                "已提交；是否公开以平台为准".to_string()
            },
        )
    } else if facts.unknown {
        (
            PipelineStage::Publish,
            StageState::Blocked,
            "有账号的提交结果未知；先到抖音核对，不会自动重试".to_string(),
        )
    } else if facts.any_sent {
        (
            PipelineStage::Publish,
            StageState::Todo,
            format!(
                "已提交 {}/{} 个账号；剩余账号待逐条确认",
                facts.sent_count, facts.target_count
            ),
        )
    } else if facts.approved {
        (
            PipelineStage::Publish,
            StageState::Todo,
            "人工审核已通过；发布预览后逐账号确认".to_string(),
        )
    } else if facts.produced {
        (
            PipelineStage::Publish,
            StageState::Todo,
            "审核通过后才能进入发布".to_string(),
        )
    } else {
        (
            PipelineStage::Publish,
            StageState::Todo,
            "制作并审核通过后进入发布".to_string(),
        )
    };

    vec![research, topic_stage, production, review, publish]
}

#[derive(Debug, Clone, Copy, Default)]
struct VideoResearchCounts {
    sources: usize,
    assets: usize,
    knowledge: usize,
}

/// 视频五个大步骤下的小步骤。顺序固定：
/// 1 信息采集（1.1–1.4）→ 2 选题（2.1–2.2）→ 3 制作（3.1 台本制作、3.2 配音、
/// 3.3 分镜、3.4 制作、3.5 检查、3.6 成片）→ 4 审核（4.1 AI 预审、4.2 人工审核）
/// → 5 发布（5.1 发布预览、5.2 逐账号提交）。
fn video_substep_drafts(
    project: &Project,
    facts: &VideoFacts,
    counts: VideoResearchCounts,
) -> Vec<Vec<SubstepDraft>> {
    use StageState::{Blocked, Done, Todo};
    let script = project.script.as_ref();
    let timeline = project.timeline.as_ref();
    let qa = project.qa.as_ref();
    let topic = project.topic.trim();
    let direction = project.direction.as_deref().map(|value| {
        frameflow_core::editorial::direction_label(value)
            .unwrap_or(value)
            .to_string()
    });

    let research = vec![
        substep(
            "topic_clue",
            "选题线索",
            if !topic.is_empty() || script.is_some() { Done } else { Todo },
            if !topic.is_empty() {
                format!(
                    "选题：{topic} · 方向：{}",
                    direction.as_deref().unwrap_or("未设置")
                )
            } else if script.is_some() {
                "选题见脚本".to_string()
            } else {
                "还没有选题线索".to_string()
            },
        ),
        substep(
            "sources",
            "参考来源",
            Done,
            if counts.sources > 0 {
                format!("脚本引用来源 {} 条", counts.sources)
            } else {
                "暂无参考来源（可在脚本中补充）".to_string()
            },
        ),
        substep(
            "assets",
            "可用素材",
            Done,
            format!("可用素材 {} 个（可在资料库补充）", counts.assets),
        ),
        substep(
            "knowledge",
            "适用知识",
            Done,
            format!("适用知识 {} 条（可在知识库补充）", counts.knowledge),
        ),
    ];

    let topic_steps = vec![
        substep(
            "topic",
            "选题确认",
            if !topic.is_empty() || script.is_some() { Done } else { Todo },
            if !topic.is_empty() {
                format!("选题：{topic}")
            } else if script.is_some() {
                "选题见脚本".to_string()
            } else {
                "还没有选题".to_string()
            },
        ),
        substep(
            "direction",
            "内容方向",
            Done,
            match (direction.as_deref(), script.is_some()) {
                (Some(label), _) => format!("方向：{label}"),
                (None, true) => "未单独指定方向（按题材自动判断）".to_string(),
                (None, false) => "未设置方向（可选）".to_string(),
            },
        ),
    ];

    let production = vec![
        substep(
            "script",
            "台本制作",
            if script.is_some() { Done } else { Todo },
            match script {
                Some(script) => format!("台本《{}》· {} 个分镜", script.title, script.scenes.len()),
                None => "还没有台本，先生成或手写脚本".to_string(),
            },
        ),
        substep(
            "voice",
            "配音",
            if timeline.is_some() || project.artifacts.voice.is_some() {
                Done
            } else {
                Todo
            },
            match (timeline, script.is_some()) {
                (Some(timeline), _) => format!("配音已合成 · {:.1} 秒", timeline.duration_sec),
                (None, true) => "等待按台本合成配音".to_string(),
                (None, false) => "等待台本完成".to_string(),
            },
        ),
        substep(
            "storyboard",
            "分镜",
            if timeline.is_some_and(|timeline| !timeline.scenes.is_empty()) {
                Done
            } else {
                Todo
            },
            match timeline {
                Some(timeline) if !timeline.scenes.is_empty() => format!(
                    "分镜时间轴 {} 幕 · {:.1} 秒",
                    timeline.scenes.len(),
                    timeline.duration_sec
                ),
                _ => "等待配音后生成分镜时间轴".to_string(),
            },
        ),
        substep(
            "render",
            "制作",
            if project.artifacts.video.is_some() { Done } else { Todo },
            if project.artifacts.video.is_some() {
                "成片视频、封面与字幕已渲染".to_string()
            } else {
                "等待渲染画面、封面与字幕".to_string()
            },
        ),
        substep(
            "qa",
            "检查",
            match qa {
                Some(qa) if qa.passed => Done,
                Some(_) => Blocked,
                None => Todo,
            },
            match qa {
                Some(qa) if !qa.summary.trim().is_empty() => qa.summary.clone(),
                Some(qa) if qa.passed => "技术检查通过".to_string(),
                Some(_) => "技术检查未通过，请查看 QA 报告".to_string(),
                None => "等待渲染后运行技术检查".to_string(),
            },
        ),
        substep(
            "package",
            "成片",
            if project.artifacts.package.is_some() { Done } else { Todo },
            if project.artifacts.package.is_some() {
                "交付包已生成（成片、封面、字幕与发布文案）".to_string()
            } else if qa.is_some_and(|qa| !qa.passed) {
                "检查未通过，暂不能生成交付包".to_string()
            } else {
                "等待生成交付包".to_string()
            },
        ),
    ];

    let review = vec![
        substep(
            "ai_review",
            "AI 预审",
            if facts.submitted {
                Done
            } else if !facts.produced || !facts.ai_current {
                Todo
            } else if facts.high_risk {
                Blocked
            } else {
                Done
            },
            if facts.submitted {
                "已提交；AI 预审结论随发布记录保留".to_string()
            } else if !facts.produced {
                "制作完成后运行 AI 预审".to_string()
            } else if !facts.ai_current {
                "待运行当前版本的 AI 预审".to_string()
            } else if facts.high_risk {
                "AI 预审发现高风险项，需修改后重新制作".to_string()
            } else {
                let risk = match project.review.ai.as_ref().map(|ai| ai.risk_level.as_str()) {
                    Some("low") => "低风险",
                    Some("medium") => "需关注",
                    Some("high") => "高风险",
                    _ => "未分级",
                };
                format!("AI 预审已完成（{risk}）")
            },
        ),
        substep(
            "human_review",
            "人工审核",
            if facts.submitted {
                Done
            } else if facts.rejected {
                Blocked
            } else if facts.approved {
                Done
            } else {
                Todo
            },
            if facts.submitted {
                "已提交；人工审核结论随发布记录保留".to_string()
            } else if facts.rejected {
                "人工审核已退回，请按意见修改".to_string()
            } else if facts.approved {
                match project
                    .review
                    .human
                    .reviewer
                    .as_deref()
                    .map(str::trim)
                    .filter(|value| !value.is_empty())
                {
                    Some(reviewer) => format!("人工审核已通过（{reviewer}）"),
                    None => "人工审核已通过，等待发布".to_string(),
                }
            } else if facts.produced && facts.ai_current && !facts.high_risk {
                "AI 预审已完成，等待人工通过或退回".to_string()
            } else {
                "通过 AI 预审后进行人工审核".to_string()
            },
        ),
    ];

    let publish = vec![
        substep(
            "preview",
            "发布预览",
            if facts.preview_count > 0 || facts.submitted { Done } else { Todo },
            if facts.preview_count > 0 {
                format!("已冻结 {} 个账号的发布方案（未上传）", facts.preview_count)
            } else if facts.submitted {
                "已提交；发布方案已冻结".to_string()
            } else if facts.approved {
                "审核已通过；先生成发布预览（不会上传）".to_string()
            } else {
                "人工审核通过后生成发布预览".to_string()
            },
        ),
        substep(
            "submit",
            "逐账号提交",
            if facts.submitted {
                Done
            } else if facts.unknown {
                Blocked
            } else {
                Todo
            },
            if facts.submitted {
                if facts.target_count > 0 {
                    format!("已为 {} 个账号提交；是否公开以平台为准", facts.target_count)
                } else {
                    "已提交；是否公开以平台为准".to_string()
                }
            } else if facts.unknown {
                "有账号的提交结果未知；请到抖音核对，不会自动重试".to_string()
            } else if facts.any_sent {
                format!(
                    "已提交 {}/{} 个账号；剩余账号待逐条确认",
                    facts.sent_count, facts.target_count
                )
            } else if facts.preview_count > 0 {
                "待逐账号确认提交".to_string()
            } else {
                "先完成发布预览并逐账号确认".to_string()
            },
        ),
    ];

    vec![research, topic_steps, production, review, publish]
}

/// 推导视频五个阶段及其小步骤；`stages` 与 `PipelineStage::ORDER` 一对一。
fn video_stages_with_substeps(
    project: &Project,
    facts: &VideoFacts,
    research_summary: String,
    counts: VideoResearchCounts,
) -> (Vec<ContentStageView>, PipelineStage) {
    let drafts = video_stage_drafts(project, facts, research_summary);
    let (mut stages, current) = finalize_stages(&drafts);
    let groups = video_substep_drafts(project, facts, counts);
    for (index, (stage, group)) in stages.iter_mut().zip(groups).enumerate() {
        stage.substeps = finalize_substeps(index, stage.state, group);
    }
    (stages, current)
}

fn video_summary(project: &Project, publications: &[Publication]) -> ContentProjectSummary {
    let facts = video_facts(project, publications);
    let (stage_views, current) = video_stages_with_substeps(
        project,
        &facts,
        String::new(),
        VideoResearchCounts::default(),
    );
    ContentProjectSummary {
        kind: ContentKind::Video,
        kind_label: ContentKind::Video.label().to_string(),
        id: project.id.clone(),
        title: project.name.clone(),
        topic: Some(project.topic.clone()).filter(|topic| !topic.trim().is_empty()),
        current_stage: current,
        current_stage_label: current.label().to_string(),
        stage_states: stage_views.iter().map(|stage| stage.state).collect(),
        current_substep: active_substep_label(&stage_views),
        status: video_status(project, &facts),
        created_at: Some(project.created_at.clone()),
        updated_at: project.updated_at.clone(),
        account_ids: project.target_account_ids.clone(),
        url: None,
        workbench: format!("#/projects/{}", project.id),
    }
}

fn video_actions(project: &Project, facts: &VideoFacts) -> Vec<ContentActionView> {
    let has_script = project.script.is_some();
    let actions = vec![
        ContentActionView {
            id: "generate_script".into(),
            label: "生成脚本".into(),
            stage: PipelineStage::Topic,
            description:
                "按主题、方向和资料库生成结构化脚本与分镜。已有脚本会被重新生成，旧审核可能失效。"
                    .into(),
            enabled: true,
            reason: None,
            requires_confirmation: false,
            dangerous: has_script,
        },
        ContentActionView {
            id: "produce".into(),
            label: "制作成片".into(),
            stage: PipelineStage::Production,
            description: "生成配音、画面、质检与交付包，并运行 AI 预审。没有脚本时会先生成脚本。"
                .into(),
            enabled: true,
            reason: None,
            requires_confirmation: false,
            dangerous: facts.produced,
        },
        ContentActionView {
            id: "review_ai".into(),
            label: "运行 AI 预审".into(),
            stage: PipelineStage::Review,
            description: "对当前内容版本做 AI 预审；会重置旧的人工结论。".into(),
            enabled: facts.produced,
            reason: (!facts.produced).then(|| "需要先完成制作".to_string()),
            requires_confirmation: false,
            dangerous: false,
        },
        ContentActionView {
            id: "publish_preview".into(),
            label: "发布预览".into(),
            stage: PipelineStage::Publish,
            description: "按归属账号冻结发布预审；不会上传。人工审核仍只可在桌面窗口完成。".into(),
            enabled: facts.approved && !facts.submitted && !facts.unknown,
            reason: if facts.submitted {
                Some("当前版本已提交".to_string())
            } else if facts.unknown {
                Some("存在结果未知的账号，先到平台核对".to_string())
            } else if !facts.approved {
                Some("当前版本需要先通过 AI 预审与人工审核".to_string())
            } else {
                None
            },
            requires_confirmation: false,
            dangerous: false,
        },
    ];
    actions
}

impl ProjectStrategy for VideoStrategy {
    fn kind(&self) -> ContentKind {
        ContentKind::Video
    }

    fn label(&self) -> &'static str {
        "视频"
    }

    fn description(&self) -> &'static str {
        "写脚本、配音、自绘画面与封面，经 AI 预审和人工审核后逐账号发布。"
    }

    fn list(&self, service: &StudioService) -> Result<Vec<ContentProjectSummary>> {
        let projects = service.list_projects()?;
        let publications = service.list_publications(None)?;
        Ok(projects
            .iter()
            .map(|project| {
                let own: Vec<Publication> = publications
                    .iter()
                    .filter(|publication| publication.project_id == project.id)
                    .cloned()
                    .collect();
                video_summary(project, &own)
            })
            .collect())
    }

    fn workflow(&self, service: &StudioService, id: &str) -> Result<ContentWorkflow> {
        let project = service.load_project(id)?;
        let publications = service.list_publications(Some(id))?;
        let facts = video_facts(&project, &publications);
        let sources = project
            .script
            .as_ref()
            .map(|script| script.sources.len())
            .unwrap_or(0);
        let assets = service
            .list_assets(&AssetFilter {
                kind: None,
                tag: None,
                query: None,
                project_id: Some(project.id.clone()),
            })
            .map(|items| items.len())
            .unwrap_or(0);
        let knowledge = service
            .list_knowledge(Some(&project.id))
            .map(|items| items.len())
            .unwrap_or(0);
        let research_summary = format!(
            "已立项 · 参考来源 {sources} 条 · 可用素材 {assets} 个 · 适用知识 {knowledge} 条（可在资料库继续补充）"
        );
        let counts = VideoResearchCounts {
            sources,
            assets,
            knowledge,
        };
        let (stages, _) = video_stages_with_substeps(
            &project,
            &facts,
            research_summary,
            counts,
        );
        let actions = video_actions(&project, &facts);
        Ok(ContentWorkflow {
            project: video_summary(&project, &publications),
            stages,
            actions,
            pipeline: stage_labels(),
        })
    }

    fn action<'a>(
        &'a self,
        service: &'a StudioService,
        id: Option<&'a str>,
        action: &'a str,
        input: &'a Value,
    ) -> StrategyFuture<'a, Value> {
        Box::pin(async move {
            let id = id.ok_or_else(|| {
                FrameError::Validation(format!("视频动作 `{action}` 需要项目 ID。"))
            })?;
            match action {
                "generate_script" => Ok(serde_json::to_value(service.generate_script(id).await?)?),
                "produce" => {
                    let force = input.get("force").and_then(Value::as_bool).unwrap_or(false);
                    Ok(json!({"report": service.produce_project(id, force).await?}))
                }
                "review_ai" => Ok(json!({"project": service.run_ai_review(id).await?})),
                "publish_preview" => {
                    let visibility = match input
                        .get("visibility")
                        .and_then(Value::as_str)
                        .unwrap_or("public")
                    {
                        "public" => Visibility::Public,
                        "private" => Visibility::Private,
                        "friends" => Visibility::Friends,
                        other => {
                            return Err(FrameError::Validation(format!(
                                "未知可见范围 `{other}`，可用：public、private、friends。"
                            )))
                        }
                    };
                    let publications = service.prepare_project_publications(id, visibility).await?;
                    Ok(json!({
                        "publications": publications,
                        "requires_confirmation": true,
                        "note": "发布预审只是冻结方案，尚不上传。真实提交仍须在桌面窗口逐账号确认，或使用专门的发布接口。",
                    }))
                }
                other => Err(FrameError::Validation(format!(
                    "视频策略不支持动作 `{other}`。可用：generate_script、produce、review_ai、publish_preview。人工审核与真实发布仍走桌面确认流程。"
                ))),
            }
        })
    }
}

// ===========================================================================
// 兴趣卡策略：官方 interest-card-cli 管理沙箱工程；本地副本通过版本哈希推导
// 校验 / 预检 / 提交状态，任何改动都会让旧结论自动失效。
// ===========================================================================

pub struct InterestCardStrategy;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct ImageTextProject {
    id: String,
    title: String,
    body: String,
    created_at: String,
    updated_at: String,
    reviewed: bool,
    exported: bool,
}

pub struct ImageTextStrategy;

fn image_text_dir(service: &StudioService) -> std::path::PathBuf {
    service.root().join("image-text")
}

fn image_text_load(service: &StudioService, id: &str) -> Result<ImageTextProject> {
    frameflow_core::util::validate_project_id(id)?;
    let path = image_text_dir(service).join(format!("{id}.json"));
    let data = fs::read(path).map_err(|_| FrameError::NotFound(format!("图文项目 `{id}` 不存在。")))?;
    serde_json::from_slice(&data).map_err(Into::into)
}

fn image_text_save(service: &StudioService, project: &ImageTextProject) -> Result<()> {
    fs::create_dir_all(image_text_dir(service))?;
    frameflow_core::util::atomic_write_json(&image_text_dir(service).join(format!("{}.json", project.id)), project)
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&#39;")
}

struct InterestFacts {
    dir_missing: bool,
    revision: Option<String>,
    verified: bool,
    prechecked: bool,
    submitted: bool,
    precheck_failed: bool,
    submit_failed: bool,
}

fn last_result_ok(entry: &InterestCardLocal) -> Option<bool> {
    entry
        .last_result
        .as_ref()
        .and_then(|result| result.get("ok"))
        .and_then(Value::as_bool)
}

fn interest_facts(service: &StudioService, entry: &InterestCardLocal) -> InterestFacts {
    let dir = service.root().join(&entry.dir);
    let dir_missing = !dir.is_dir();
    let revision = if dir_missing {
        None
    } else {
        StudioService::interest_card_revision(&dir).ok()
    };
    let matches = |recorded: &Option<String>| {
        revision.is_some() && recorded.is_some() && recorded == &revision
    };
    let verified = matches(&entry.verified_revision);
    let prechecked = matches(&entry.precheck_revision);
    let submitted = matches(&entry.submitted_revision);
    let last_ok = last_result_ok(entry);
    InterestFacts {
        dir_missing,
        revision,
        verified,
        prechecked,
        submitted,
        precheck_failed: !prechecked && entry.last_action == "precheck" && last_ok == Some(false),
        submit_failed: !submitted && entry.last_action == "submit" && last_ok == Some(false),
    }
}

fn interest_card_status(facts: &InterestFacts) -> String {
    if facts.submitted {
        "已提交平台审核".into()
    } else if facts.submit_failed {
        "提交未成功".into()
    } else if facts.precheck_failed {
        "预检未通过".into()
    } else if facts.prechecked {
        "待提交送审".into()
    } else if facts.verified {
        "校验通过，待预检".into()
    } else if facts.dir_missing {
        "本地工程缺失".into()
    } else {
        "制作中".into()
    }
}

fn interest_stage_drafts(
    service: &StudioService,
    entry: &InterestCardLocal,
    facts: &InterestFacts,
) -> Vec<(PipelineStage, StageState, String)> {
    let short_revision = facts
        .revision
        .as_deref()
        .map(|revision| revision.chars().take(8).collect::<String>())
        .unwrap_or_else(|| "—".into());
    let name = entry.name.trim();
    let dir = service.root().join(&entry.dir);
    let research = (
        PipelineStage::Research,
        StageState::Done,
        if facts.dir_missing {
            format!("本地工程目录缺失：{}", dir.display())
        } else {
            format!("本地工程：{}（官方 CLI 拉取的沙箱副本）", entry.dir)
        },
    );
    let topic = if name.is_empty() {
        (
            PipelineStage::Topic,
            StageState::Todo,
            "还没有名称/选题".to_string(),
        )
    } else {
        (
            PipelineStage::Topic,
            StageState::Done,
            format!("选题/名称：{name}"),
        )
    };
    let production = if facts.dir_missing {
        (
            PipelineStage::Production,
            StageState::Blocked,
            format!("本地工程目录不存在：{}", dir.display()),
        )
    } else if facts.submitted {
        (
            PipelineStage::Production,
            StageState::Done,
            format!("当前版本 {short_revision} 已提交平台审核"),
        )
    } else if facts.prechecked {
        (
            PipelineStage::Production,
            StageState::Done,
            format!("当前版本 {short_revision} 已通过校验与提交前预检"),
        )
    } else if facts.verified {
        (
            PipelineStage::Production,
            StageState::Done,
            format!("当前版本 {short_revision} 已通过校验；等待提交前预检"),
        )
    } else {
        (
            PipelineStage::Production,
            StageState::Todo,
            "修改卡片与落地页代码，完成后同步到平台并运行校验".to_string(),
        )
    };
    let precheck_message = entry
        .last_result
        .as_ref()
        .and_then(|result| result.get("error"))
        .and_then(|error| error.get("message").or_else(|| error.get("code")))
        .and_then(Value::as_str)
        .unwrap_or("请查看最近回执");
    let review = if facts.submitted {
        (
            PipelineStage::Review,
            StageState::Done,
            "提交前预检已通过；平台审核进度请使用「审核进度」".to_string(),
        )
    } else if facts.prechecked {
        (
            PipelineStage::Review,
            StageState::Done,
            "当前版本已通过提交前预检".to_string(),
        )
    } else if facts.precheck_failed {
        (
            PipelineStage::Review,
            StageState::Blocked,
            format!("最近一次预检未通过：{precheck_message}"),
        )
    } else if facts.verified {
        (
            PipelineStage::Review,
            StageState::Todo,
            "校验通过；尚未做提交前预检".to_string(),
        )
    } else {
        (
            PipelineStage::Review,
            StageState::Todo,
            "制作完成并通过校验后，进入提交前预检".to_string(),
        )
    };
    let submit_message = entry
        .last_result
        .as_ref()
        .and_then(|result| result.get("error"))
        .and_then(|error| error.get("message").or_else(|| error.get("code")))
        .and_then(Value::as_str)
        .unwrap_or("请查看最近回执");
    let publish = if facts.submitted {
        (
            PipelineStage::Publish,
            StageState::Done,
            format!(
                "已于 {} 提交平台审核；是否通过、何时上线以创作者中心为准",
                entry
                    .submitted_at
                    .clone()
                    .unwrap_or_else(|| "最近一次提交".into())
            ),
        )
    } else if facts.submit_failed {
        (
            PipelineStage::Publish,
            StageState::Blocked,
            format!("最近一次提交未成功：{submit_message}"),
        )
    } else if facts.prechecked {
        (
            PipelineStage::Publish,
            StageState::Todo,
            "预检通过；核对名称与简介后确认提交平台审核".to_string(),
        )
    } else {
        (
            PipelineStage::Publish,
            StageState::Todo,
            "通过预检并确认后，提交抖音平台审核".to_string(),
        )
    };
    vec![research, topic, production, review, publish]
}

fn interest_summary(service: &StudioService, entry: &InterestCardLocal) -> ContentProjectSummary {
    let facts = interest_facts(service, entry);
    let drafts = interest_stage_drafts(service, entry, &facts);
    let (stage_views, current) = finalize_stages(&drafts);
    ContentProjectSummary {
        kind: ContentKind::InterestCard,
        kind_label: ContentKind::InterestCard.label().to_string(),
        id: entry.project_id.clone(),
        title: entry.name.clone(),
        topic: Some(entry.name.clone()).filter(|name| !name.trim().is_empty()),
        current_stage: current,
        current_stage_label: current.label().to_string(),
        stage_states: stage_views.iter().map(|stage| stage.state).collect(),
        current_substep: None,
        status: interest_card_status(&facts),
        created_at: Some(entry.pulled_at.clone()),
        updated_at: entry
            .last_action_at
            .clone()
            .unwrap_or_else(|| entry.pulled_at.clone()),
        account_ids: Vec::new(),
        url: entry.url.clone(),
        workbench: format!("#/interest-cards/{}", entry.project_id),
    }
}

fn interest_actions(facts: &InterestFacts) -> Vec<ContentActionView> {
    let has_dir = !facts.dir_missing;
    let reason_missing = (!has_dir).then(|| "本地工程目录不存在".to_string());
    let mut actions = vec![
        ContentActionView {
            id: "push".into(),
            label: "同步改动到平台".into(),
            stage: PipelineStage::Production,
            description: "把本地工程同步到抖音沙箱；不会提交审核或公开发布。".into(),
            enabled: has_dir,
            reason: reason_missing.clone(),
            requires_confirmation: false,
            dangerous: false,
        },
        ContentActionView {
            id: "verify".into(),
            label: "校验".into(),
            stage: PipelineStage::Production,
            description: "静态校验卡片与落地页；传入 full=true 运行完整校验。".into(),
            enabled: has_dir,
            reason: reason_missing.clone(),
            requires_confirmation: false,
            dangerous: false,
        },
        ContentActionView {
            id: "precheck".into(),
            label: "提交前预检".into(),
            stage: PipelineStage::Review,
            description: "检查版本、名称、简介与封面等是否满足送审条件。".into(),
            enabled: has_dir,
            reason: reason_missing.clone(),
            requires_confirmation: false,
            dangerous: false,
        },
        ContentActionView {
            id: "submit".into(),
            label: "提交平台审核".into(),
            stage: PipelineStage::Publish,
            description: "对外动作：提交抖音平台审核。需要 confirmed=true 且 confirmed_revision 等于当前本地版本哈希。".into(),
            enabled: has_dir,
            reason: reason_missing.clone(),
            requires_confirmation: true,
            dangerous: true,
        },
        ContentActionView {
            id: "review-status".into(),
            label: "查看审核进度".into(),
            stage: PipelineStage::Publish,
            description: "读取平台审核进度；是否通过、何时上线以创作者中心为准。".into(),
            enabled: has_dir,
            reason: reason_missing.clone(),
            requires_confirmation: false,
            dangerous: false,
        },
        ContentActionView {
            id: "dev".into(),
            label: "重启预览".into(),
            stage: PipelineStage::Production,
            description: "重启沙箱开发服务并读取预览就绪状态。".into(),
            enabled: has_dir,
            reason: reason_missing,
            requires_confirmation: false,
            dangerous: false,
        },
    ];
    // 仅做提示：未预检也允许用户直接提交（由平台预检把关），但状态栏会显示建议。
    if !facts.prechecked && has_dir {
        if let Some(action) = actions.iter_mut().find(|action| action.id == "submit") {
            action
                .description
                .push_str(" 当前版本尚未通过提交前预检，建议先预检。");
        }
    }
    actions
}

fn interest_action_request(
    action: &str,
    id: Option<&str>,
    input: &Value,
) -> Result<InterestCardActionRequest> {
    const PROJECT_ACTIONS: [&str; 12] = [
        "pull",
        "status-detail",
        "rename",
        "push",
        "verify",
        "dev",
        "publish-config",
        "precheck",
        "submit",
        "review-status",
        "open",
        "create",
    ];
    if !PROJECT_ACTIONS.contains(&action) {
        return Err(FrameError::Validation(format!(
            "兴趣卡策略不支持动作 `{action}`。可用：pull、status-detail、rename、push、verify、dev、publish-config、precheck、submit、review-status、open、create。"
        )));
    }
    if action != "create" && id.is_none() {
        return Err(FrameError::Validation(format!(
            "兴趣卡动作 `{action}` 需要项目 ID。"
        )));
    }
    let text = |key: &str| input.get(key).and_then(Value::as_str).map(str::to_string);
    Ok(InterestCardActionRequest {
        action: action.to_string(),
        project_id: id.map(str::to_string),
        name: text("name"),
        message: text("message"),
        confirmed: input
            .get("confirmed")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        confirmed_revision: text("confirmed_revision"),
        full: input.get("full").and_then(Value::as_bool).unwrap_or(false),
    })
}

impl ProjectStrategy for InterestCardStrategy {
    fn kind(&self) -> ContentKind {
        ContentKind::InterestCard
    }

    fn label(&self) -> &'static str {
        "兴趣卡"
    }

    fn description(&self) -> &'static str {
        "用官方兴趣卡 CLI 拉取、编辑、校验互动卡片工程，经提交前预检后送平台审核。"
    }

    fn list(&self, service: &StudioService) -> Result<Vec<ContentProjectSummary>> {
        Ok(service
            .interest_card_local()?
            .iter()
            .map(|entry| interest_summary(service, entry))
            .collect())
    }

    fn workflow(&self, service: &StudioService, id: &str) -> Result<ContentWorkflow> {
        let entries = service.interest_card_local()?;
        let entry = entries
            .iter()
            .find(|entry| entry.project_id == id)
            .ok_or_else(|| {
                FrameError::NotFound(format!(
                    "本工作区还没有拉取兴趣卡工程 `{id}`。请先在兴趣卡工作区拉取或新建。"
                ))
            })?;
        let facts = interest_facts(service, entry);
        let drafts = interest_stage_drafts(service, entry, &facts);
        let (stages, _) = finalize_stages(&drafts);
        Ok(ContentWorkflow {
            project: interest_summary(service, entry),
            stages,
            actions: interest_actions(&facts),
            pipeline: stage_labels(),
        })
    }

    fn action<'a>(
        &'a self,
        service: &'a StudioService,
        id: Option<&'a str>,
        action: &'a str,
        input: &'a Value,
    ) -> StrategyFuture<'a, Value> {
        Box::pin(async move {
            let request = interest_action_request(action, id, input)?;
            let value = service.interest_card_action(request).await?;
            Ok(value.get("result").cloned().unwrap_or(value))
        })
    }
}

impl ProjectStrategy for ImageTextStrategy {
    fn kind(&self) -> ContentKind { ContentKind::ImageText }
    fn label(&self) -> &'static str { "图文" }
    fn description(&self) -> &'static str { "创建可编辑的本地图文稿，预览、审核并导出 HTML。" }
    fn list(&self, service: &StudioService) -> Result<Vec<ContentProjectSummary>> {
        let dir = image_text_dir(service);
        if !dir.exists() { return Ok(Vec::new()); }
        let mut out = Vec::new();
        for entry in fs::read_dir(dir)? {
            let path = entry?.path();
            if path.extension().and_then(|s| s.to_str()) != Some("json") { continue; }
            let p: ImageTextProject = serde_json::from_slice(&fs::read(path)?)?;
            let stage = if p.exported { PipelineStage::Publish } else if p.reviewed { PipelineStage::Publish } else { PipelineStage::Production };
            out.push(ContentProjectSummary { kind: ContentKind::ImageText, kind_label: "图文".into(), id:p.id.clone(), title:p.title.clone(), topic:Some(p.title), current_stage:stage, current_stage_label:stage.label().into(), stage_states: vec![StageState::Done,StageState::Done,if p.exported {StageState::Done}else{StageState::Current},if p.reviewed {StageState::Done}else{StageState::Todo},if p.exported {StageState::Done}else{StageState::Todo}], current_substep: None, status:if p.exported {"已导出".into()} else if p.reviewed {"审核通过".into()} else {"待审核".into()}, created_at:Some(p.created_at), updated_at:p.updated_at, account_ids:vec![], url:None, workbench:format!("#/content/image_text/{}",p.id)});
        }
        Ok(out)
    }
    fn workflow(&self, service:&StudioService,id:&str)->Result<ContentWorkflow>{
        let p=image_text_load(service,id)?; let summary=self.list(service)?.into_iter().find(|x|x.id==id).ok_or_else(||FrameError::NotFound("图文项目不存在".into()))?;
        let states=&summary.stage_states; let labels=stage_labels();
        let stages=labels.into_iter().enumerate().map(|(i,l)|ContentStageView{stage:l.stage,label:l.label,short_label:l.short_label,state:states[i],state_label:states[i].label().into(),summary:match i {0=>"本地材料".into(),1=>p.title.clone(),2=>if p.exported{"HTML 已导出".into()}else{"等待导出".into()},3=>if p.reviewed{"人工已审核".into()}else{"待人工审核".into()},_=>"本地导出，不自动发布".into()},substeps:Vec::new()}).collect();
        Ok(ContentWorkflow{project:summary,stages,actions:vec![ContentActionView{id:"review".into(),label:"审核通过".into(),stage:PipelineStage::Review,description:"记录人工审核状态".into(),enabled:!p.reviewed,reason:None,requires_confirmation:false,dangerous:false},ContentActionView{id:"export".into(),label:"导出 HTML".into(),stage:PipelineStage::Production,description:"生成本地 HTML 文件".into(),enabled:true,reason:None,requires_confirmation:false,dangerous:false}],pipeline:stage_labels()})
    }
    fn action<'a>(&'a self,service:&'a StudioService,id:Option<&'a str>,action:&'a str,input:&'a Value)->StrategyFuture<'a,Value>{Box::pin(async move{
        if action=="create" { let title=input.get("title").and_then(Value::as_str).unwrap_or("").trim(); let body=input.get("body").and_then(Value::as_str).unwrap_or("").trim(); if title.is_empty()||body.is_empty(){return Err(FrameError::Validation("图文标题和正文不能为空".into()))}; if title.chars().count()>100||body.chars().count()>12000{return Err(FrameError::Validation("图文标题最多100字，正文最多12000字".into()))}; let id=input.get("id").and_then(Value::as_str).map(str::to_string).unwrap_or_else(||frameflow_core::util::new_short_id("post")); frameflow_core::util::validate_project_id(&id)?; if image_text_dir(service).join(format!("{id}.json")).exists(){return Err(FrameError::Conflict("图文项目 ID 已存在".into()))}; let now=frameflow_core::util::now_rfc3339(); let p=ImageTextProject{id,title:title.into(),body:body.into(),created_at:now.clone(),updated_at:now,reviewed:false,exported:false}; image_text_save(service,&p)?; return Ok(json!(p)); }
        let mut p=image_text_load(service,id.ok_or_else(||FrameError::Validation("图文动作需要项目 ID".into()))?)?;
        match action {"review"=>p.reviewed=true,"export"=>{if !p.reviewed{return Err(FrameError::Conflict("导出前请先完成审核".into()))}; fs::create_dir_all(service.root().join("image-text/exports"))?; let html=format!("<!doctype html><html lang=\"zh-CN\"><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>{}</title><style>body{{font:18px/1.8 system-ui;max-width:720px;margin:2rem auto;padding:0 1rem;color:#202124}}h1{{line-height:1.35}}p{{white-space:pre-wrap}}</style><article><h1>{}</h1><p>{}</p></article></html>",html_escape(&p.title),html_escape(&p.title),html_escape(&p.body)); fs::write(service.root().join("image-text/exports").join(format!("{}.html",p.id)),html)?;p.exported=true},_=>return Err(FrameError::Validation("图文支持 create、review、export".into()))}; p.updated_at=frameflow_core::util::now_rfc3339(); image_text_save(service,&p)?; Ok(json!(p))
    })}
}

// ===========================================================================
// StudioService 的统一项目入口。桌面 / MCP / 以后任何入口都调用这里。
// ===========================================================================

impl StudioService {
    pub fn content_kinds(&self) -> Result<Vec<ContentKindInfo>> {
        let mut kinds = Vec::new();
        for kind in ContentKind::ALL {
            let strategy = strategy_for(kind);
            let projects = strategy.list(self)?;
            kinds.push(ContentKindInfo {
                kind: strategy.kind(),
                label: strategy.label().to_string(),
                description: strategy.description().to_string(),
                stages: stage_labels(),
                project_count: projects.len(),
            });
        }
        Ok(kinds)
    }

    /// 统一项目列表：视频 + 兴趣卡（未来自动包含新策略）。
    pub fn content_projects(&self, kind: Option<ContentKind>) -> Result<ContentProjectList> {
        let mut kinds = Vec::new();
        let mut projects = Vec::new();
        for candidate in ContentKind::ALL {
            let strategy = strategy_for(candidate);
            let items = strategy.list(self)?;
            kinds.push(ContentKindInfo {
                kind: strategy.kind(),
                label: strategy.label().to_string(),
                description: strategy.description().to_string(),
                stages: stage_labels(),
                project_count: items.len(),
            });
            if kind.is_none_or(|wanted| wanted == candidate) {
                projects.extend(items);
            }
        }
        projects.sort_by(|left, right| right.updated_at.cmp(&left.updated_at));
        Ok(ContentProjectList { kinds, projects })
    }

    /// 一个项目的统一五步流程与证据摘要。
    pub fn content_workflow(&self, kind: ContentKind, id: &str) -> Result<ContentWorkflow> {
        strategy_for(kind).workflow(self, id)
    }

    pub fn image_text_project(&self, id: &str) -> Result<serde_json::Value> {
        Ok(serde_json::to_value(image_text_load(self, id)?)?)
    }

    /// 通过内容策略执行项目动作；各策略保留自己的确认与权限闸门。
    pub async fn content_action(
        &self,
        kind: ContentKind,
        id: Option<&str>,
        action: &str,
        input: Value,
    ) -> Result<Value> {
        let strategy = strategy_for(kind);
        strategy.action(self, id, action, &input).await
    }
}

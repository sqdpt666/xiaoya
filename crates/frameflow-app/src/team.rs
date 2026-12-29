//! Agent team blueprints, derived task plans and the orchestration runtime.
//!
//! The built-in crew is still derived from the project's real artifacts —
//! nothing is invented, every status comes from files that already exist,
//! and human approval / publishing are never delegated to an agent. On top of
//! that the team is now declarative (OCCA-style): a leader dispatches a DAG
//! of tasks to sub-agents, each task maps to a real capability, and runs keep
//! a step/event log so every hand-off is observable and resumable.
use crate::StudioService;
use frameflow_core::agents::{
    self, AgentSpec, AgentTaskSpec, AgentTeam, TeamRun, TeamRunEvent, TeamRunStep, DEFAULT_TEAM_ID,
};
use frameflow_core::error::{FrameError, Result};
use frameflow_core::models::{
    Asset, AssetKind, HumanDecision, Project, Publication, PublishStatus, QaSeverity, TeamHandoff,
    TeamMember, TeamState,
};
use frameflow_core::util::{new_short_id, now_rfc3339};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

const MAX_HANDOFFS: usize = 40;
const MAX_RUN_EVENTS: usize = 200;
const MAX_RUN_HISTORY: usize = 10;

/// Transient runtime state of one project's agent orchestrator. Kept in
/// memory only: a restarted app can never mistake an old checkpoint for a
/// live worker.
#[derive(Clone, Debug, Serialize)]
pub struct TeamActivity {
    pub running: bool,
    pub project_id: String,
    pub run_id: String,
    pub mode: String,
    /// Current task id (or `prepare` while the plan is being assembled).
    pub stage: String,
    pub step_label: String,
    pub agent: String,
    pub agent_name: String,
    pub label: String,
    pub since: String,
    pub updated_at: String,
    /// True once the operator asked the run to stop after the current step.
    pub cancelling: bool,
}

struct TeamActivityGuard<'a> {
    service: &'a StudioService,
    project_id: String,
    run_id: String,
}

impl Drop for TeamActivityGuard<'_> {
    fn drop(&mut self) {
        self.service
            .finish_team_activity(&self.project_id, &self.run_id);
    }
}

/// The fixed crew used by the legacy board. Duties are the ones the pipeline
/// actually performs; the blueprint supplies the richer names/instructions.
const CREW: [(&str, &str, &str); 6] = [
    ("director", "流程主管", "决定下一步，分派任务，检查交付"),
    ("writer", "脚本分镜", "写标题、文案和每一幕的画面"),
    ("art", "素材管理", "按分镜匹配本项目可用的图片"),
    ("voice", "配音", "按镜头生成旁白和时间轴"),
    ("qa", "质检", "检查时长、画面和声音是否可用"),
    ("reviewer", "审核员", "内容合规预审，交给人做最终决定"),
];

fn member(id: &str, status: &str, detail: String) -> TeamMember {
    let (_, name, duty) = CREW
        .iter()
        .find(|(key, _, _)| *key == id)
        .copied()
        .unwrap_or((id, id, ""));
    TeamMember {
        id: id.to_string(),
        name: name.to_string(),
        duty: duty.to_string(),
        status: status.to_string(),
        detail,
        updated_at: None,
        role: None,
        reports_to: None,
        tasks: Vec::new(),
        current_task: None,
        instructions: None,
    }
}

/// Which specialist step comes next, mirroring the four-phase flow.
fn next_step(project: &Project, submitted: bool) -> (&'static str, &'static str, bool) {
    if submitted {
        return ("done", "已完成提交，等待平台数据", false);
    }
    if project.script.is_none() {
        return ("script", "让脚本分镜写第一版", false);
    }
    let produced = project.qa.as_ref().map(|qa| qa.passed).unwrap_or(false)
        && project.artifacts.package.is_some();
    if !produced {
        return ("produce", "让素材、配音和质检做出成片", false);
    }
    let hash_ok = project
        .review
        .ai
        .as_ref()
        .is_some_and(|ai| Some(&ai.subject_hash) == project.review.subject_hash.as_ref());
    if !hash_ok {
        return ("review", "让审核员做内容预审", false);
    }
    if project
        .review
        .ai
        .as_ref()
        .is_some_and(|ai| ai.risk_level == "high")
    {
        return ("revise", "预审发现高风险，请先修改", true);
    }
    if project.review.human.subject_hash != project.review.subject_hash {
        return ("human_review", "等你看片并决定是否通过", true);
    }
    match project.review.human.decision {
        HumanDecision::Rejected => ("revise", "按退回意见修改，再重新制作", false),
        HumanDecision::Pending => ("human_review", "等你看片并决定是否通过", true),
        HumanDecision::Approved => ("publish", "可以发布，由你选择账号和可见范围", true),
    }
}

/// Derive the legacy six-role crew from the project. Called on every read so
/// the board can never drift from the real files.
pub fn build_team(project: &Project, submitted: bool) -> TeamState {
    let mut members = Vec::new();

    let (step, label, confirm) = next_step(project, submitted);
    members.push(member(
        "director",
        if submitted { "done" } else { "ready" },
        label.to_string(),
    ));

    // Writer
    match project.script.as_ref() {
        Some(script) => {
            let scenes = script.scenes.len();
            let words = script.narration().chars().count();
            members.push(member(
                "writer",
                "done",
                format!("《{}》· {scenes} 幕 · 约 {words} 字旁白", script.title),
            ));
        }
        None => members.push(member(
            "writer",
            "ready",
            "还没有脚本，等你给一个主题".into(),
        )),
    }

    // Art: how many scenes carry their own image, plus optional music.
    if let Some(script) = project.script.as_ref() {
        let visual = script
            .scenes
            .iter()
            .filter(|scene| scene.visual_asset.is_some())
            .count();
        let music = project.style.bgm_asset_id.is_some();
        let status = if project.artifacts.package.is_some() || visual > 0 || music {
            "done"
        } else {
            "ready"
        };
        members.push(member(
            "art",
            status,
            format!(
                "{visual}/{} 幕用了专属画面{}",
                script.scenes.len(),
                if music { " · 已选配乐" } else { "" }
            ),
        ));
    } else {
        members.push(member("art", "waiting", "等脚本确定画面需求".into()));
    }

    // Voice
    match project.artifacts.voice.as_ref() {
        Some(_) if project.timeline.is_some() => {
            members.push(member("voice", "done", "音轨和分镜时间轴已生成".into()))
        }
        _ => members.push(member("voice", "waiting", "等成片制作时合成".into())),
    }

    // QA
    match project.qa.as_ref() {
        Some(qa) => {
            let failed = qa.checks.iter().filter(|check| !check.passed).count();
            members.push(member(
                "qa",
                if qa.passed { "done" } else { "blocked" },
                if qa.passed {
                    "成片检查通过".to_string()
                } else {
                    format!("{failed} 项未通过，需要修复")
                },
            ));
        }
        None => members.push(member("qa", "waiting", "成片出来后自动检查".into())),
    }

    // Reviewer: AI pre-check plus the human gate.
    let ai_current = project
        .review
        .ai
        .as_ref()
        .is_some_and(|ai| Some(&ai.subject_hash) == project.review.subject_hash.as_ref());
    match (project.review.ai.as_ref(), ai_current) {
        (Some(ai), true) => {
            let risk = risk_label(&ai.risk_level);
            let human = match project.review.human.decision {
                HumanDecision::Approved => " · 你已通过",
                HumanDecision::Rejected => " · 你已退回",
                HumanDecision::Pending => " · 等你看片",
            };
            members.push(member(
                "reviewer",
                if step == "revise" {
                    "blocked"
                } else if step == "human_review" {
                    "human"
                } else {
                    "done"
                },
                format!("预审{risk}{human}"),
            ));
        }
        (Some(_), false) => {
            members.push(member("reviewer", "ready", "内容已变，预审需要重跑".into()))
        }
        (None, _) => members.push(member("reviewer", "waiting", "等成片出来再做预审".into())),
    }

    let mut handoffs = project.team.handoffs.clone();
    handoffs.retain(|h| CREW.iter().any(|(key, _, _)| *key == h.from));
    if handoffs.len() > MAX_HANDOFFS {
        handoffs.drain(0..handoffs.len() - MAX_HANDOFFS);
    }

    TeamState {
        members,
        handoffs,
        next_step: step.to_string(),
        next_label: label.to_string(),
        needs_confirmation: confirm,
        updated_at: project.team.updated_at.clone(),
        team_id: project.team.team_id.clone(),
        run: project.team.run.clone(),
        history: project.team.history.clone(),
    }
}
fn risk_label(level: &str) -> &'static str {
    match level {
        "low" => "低风险",
        "medium" => "中风险",
        _ => "高风险",
    }
}

fn step_status_label(status: &str) -> &'static str {
    match status {
        "done" => "已完成",
        "ready" => "可执行",
        "running" => "进行中",
        "pending" => "等前一步",
        "waiting_human" => "等你确认",
        "blocked" => "需要处理",
        "skipped" => "已跳过",
        _ => "未开始",
    }
}

#[derive(Clone, Debug, Default)]
struct PublishContext {
    submitted: bool,
    any_sent: bool,
    unknown: bool,
}

impl PublishContext {
    fn from(project: &Project, publications: &[Publication]) -> Self {
        let sent: Vec<&Publication> = publications
            .iter()
            .filter(|p| p.status == PublishStatus::Submitted)
            .collect();
        let submitted = !sent.is_empty()
            && !project.target_account_ids.is_empty()
            && project
                .target_account_ids
                .iter()
                .all(|account| sent.iter().any(|p| p.account_id.as_ref() == Some(account)));
        let unknown = publications
            .iter()
            .any(|p| p.status == PublishStatus::OutcomeUnknown);
        Self {
            submitted,
            any_sent: !sent.is_empty(),
            unknown,
        }
    }
}

/// Match project assets to scenes by tag/name text. This is the same
/// heuristic the original crew used: tag overlap only, never image analysis.
fn asset_suggestions(project: &Project, assets: &[Asset]) -> Vec<Value> {
    let mut suggestions = Vec::new();
    let Some(script) = project.script.as_ref() else {
        return suggestions;
    };
    for (i, scene) in script
        .scenes
        .iter()
        .enumerate()
        .filter(|(_, s)| s.visual_asset.is_none())
    {
        let text = format!(
            "{} {} {} {} {}",
            scene.headline,
            scene.narration,
            project.topic,
            scene.b_roll_query.as_deref().unwrap_or_default(),
            scene.visual_points.join(" ")
        )
        .to_lowercase();
        let best = assets
            .iter()
            .filter(|a| a.kind == AssetKind::Image)
            .filter_map(|a| {
                let score = a
                    .tags
                    .iter()
                    .chain(std::iter::once(&a.name))
                    .map(|s| s.trim().to_lowercase())
                    .filter(|s| !s.is_empty() && text.contains(s))
                    .count();
                (score > 0).then_some((score, a))
            })
            .max_by_key(|(score, _)| *score);
        if let Some((_, asset)) = best {
            suggestions.push(json!({
                "scene": i,
                "headline": scene.headline,
                "name": asset.name,
                "asset_id": asset.id,
                "license": asset.license,
            }));
        }
    }
    suggestions
}

fn auto_bindable_count(project: &Project, assets: &[Asset], suggestions: &[Value]) -> usize {
    let Some(script) = project.script.as_ref() else {
        return 0;
    };
    suggestions
        .iter()
        .filter(|item| {
            let Some(index) = item["scene"].as_u64() else {
                return false;
            };
            let Some(asset_id) = item["asset_id"].as_str() else {
                return false;
            };
            let unbound = script
                .scenes
                .get(index as usize)
                .is_some_and(|scene| scene.visual_asset.is_none());
            let reusable = assets
                .iter()
                .any(|a| a.id == asset_id && a.tags.iter().any(|t| t == "允许托管使用"));
            unbound && reusable
        })
        .count()
}

/// One planned step, derived from the project's real artifacts and overlaid
/// with the stored run's failure/retry bookkeeping.
#[derive(Clone)]
struct PlanStep {
    task: AgentTaskSpec,
    agent_name: String,
    action_label: String,
    cost: &'static str,
    human_gate: bool,
    status: String,
    summary: String,
    error: String,
    retryable: bool,
    attempts: u32,
    started_at: Option<String>,
    finished_at: Option<String>,
}

impl PlanStep {
    fn view(&self) -> Value {
        json!({
            "id": self.task.id,
            "label": self.task.label,
            "description": self.task.description,
            "agent": self.task.agent,
            "agent_name": self.agent_name,
            "action": self.task.action,
            "action_label": self.action_label,
            "cost": self.cost,
            "human_gate": self.human_gate,
            "mode": self.task.mode,
            "optional": self.task.optional,
            "depends_on": self.task.depends_on,
            "status": self.status,
            "status_label": step_status_label(&self.status),
            "summary": self.summary,
            "error": self.error,
            "retryable": self.retryable,
            "attempts": self.attempts,
            "started_at": self.started_at,
            "finished_at": self.finished_at,
        })
    }

    fn brief(&self) -> Value {
        json!({
            "id": self.task.id,
            "label": self.task.label,
            "agent": self.task.agent,
            "agent_name": self.agent_name,
            "action": self.task.action,
            "action_label": self.action_label,
            "cost": self.cost,
            "mode": self.task.mode,
            "status": self.status,
            "status_label": step_status_label(&self.status),
            "summary": self.summary,
            "error": self.error,
            "retryable": self.retryable,
        })
    }
}

/// Topologically order enabled tasks, keeping template order between
/// independent tasks. Validation already guarantees the graph is acyclic.
fn ordered_tasks(team: &AgentTeam) -> Vec<&AgentTaskSpec> {
    let enabled: Vec<&AgentTaskSpec> = team.tasks.iter().filter(|task| task.enabled).collect();
    let mut remaining = enabled.clone();
    let mut emitted: HashSet<&str> = HashSet::new();
    let mut out = Vec::new();
    while !remaining.is_empty() {
        let pos = remaining.iter().position(|task| {
            task.depends_on.iter().all(|dep| {
                emitted.contains(dep.as_str()) || !enabled.iter().any(|item| item.id == *dep)
            })
        });
        match pos {
            Some(index) => {
                let task = remaining.remove(index);
                emitted.insert(task.id.as_str());
                out.push(task);
            }
            None => {
                out.extend(remaining);
                break;
            }
        }
    }
    out
}
fn derive_step(
    project: &Project,
    task: &AgentTaskSpec,
    ctx: &PublishContext,
    assets: &[Asset],
    suggestions: &[Value],
) -> (String, String, String) {
    let ai_current = project
        .review
        .ai
        .as_ref()
        .filter(|ai| Some(&ai.subject_hash) == project.review.subject_hash.as_ref());
    let human_current = project.review.subject_hash.is_some()
        && project.review.human.subject_hash == project.review.subject_hash;
    match task.action.as_str() {
        "generate_script" => match &project.script {
            Some(script) => (
                "done".into(),
                format!(
                    "《{}》· {} 幕 · 约 {} 字旁白",
                    script.title,
                    script.scenes.len(),
                    script.narration().chars().count()
                ),
                String::new(),
            ),
            None => (
                "pending".into(),
                "还没有脚本，等主 Agent 分派".into(),
                String::new(),
            ),
        },
        "prepare_assets" => match &project.script {
            None => ("pending".into(), "等脚本确定画面需求".into(), String::new()),
            Some(script) => {
                let auto = auto_bindable_count(project, assets, suggestions);
                if auto > 0 {
                    (
                        "pending".into(),
                        format!(
                            "有 {auto} 幕可自动绑定带「允许托管使用」的图片（共 {} 条建议）",
                            suggestions.len()
                        ),
                        String::new(),
                    )
                } else {
                    let visual = script
                        .scenes
                        .iter()
                        .filter(|scene| scene.visual_asset.is_some())
                        .count();
                    (
                        "done".into(),
                        format!(
                            "{visual}/{} 幕已有专属画面；{} 条配图建议，没有新的可自动绑定素材",
                            script.scenes.len(),
                            suggestions.len()
                        ),
                        String::new(),
                    )
                }
            }
        },
        "synthesize_voice" => {
            if project.artifacts.voice.is_some() && project.timeline.is_some() {
                (
                    "done".into(),
                    "音轨和分镜时间轴已生成".into(),
                    String::new(),
                )
            } else {
                ("pending".into(), "等配音合成".into(), String::new())
            }
        }
        "render_video" => match project.qa.as_ref() {
            Some(qa) if qa.passed && project.artifacts.package.is_some() => (
                "done".into(),
                "成片检查通过，交付包已生成".into(),
                String::new(),
            ),
            Some(qa) if !qa.passed => {
                let failed: Vec<String> = qa
                    .checks
                    .iter()
                    .filter(|check| !check.passed && check.severity == QaSeverity::Error)
                    .map(|check| format!("{}：{}", check.label, check.detail))
                    .collect();
                let count = qa.checks.iter().filter(|check| !check.passed).count();
                (
                    "blocked".into(),
                    format!("{count} 项检查未通过，需要修复"),
                    if failed.is_empty() {
                        "请查看质检结果后重试或修改脚本与素材。".into()
                    } else {
                        failed.join("；")
                    },
                )
            }
            _ => (
                "pending".into(),
                "等渲染成片与质检".into(),
                String::new(),
            ),
        },
        "ai_review" => match (project.review.ai.as_ref(), ai_current) {
            (Some(ai), Some(_)) => (
                "done".into(),
                format!("预审完成：{}", risk_label(&ai.risk_level)),
                String::new(),
            ),
            (Some(_), None) => (
                "pending".into(),
                "内容已变，预审需要重跑".into(),
                String::new(),
            ),
            (None, _) => ("pending".into(), "等成片出来后再预审".into(), String::new()),
        },
        "human_review" => {
            if human_current {
                match project.review.human.decision {
                    HumanDecision::Approved => ("done".into(), "你已通过审核".into(), String::new()),
                    HumanDecision::Rejected => (
                        "waiting_human".into(),
                        "你已退回：请按意见修改后再制作".into(),
                        String::new(),
                    ),
                    HumanDecision::Pending => (
                        "waiting_human".into(),
                        "等你看片并决定是否通过".into(),
                        String::new(),
                    ),
                }
            } else if let Some(ai) = ai_current {
                if ai.risk_level == "high" {
                    (
                        "waiting_human".into(),
                        "预审发现高风险，必须先修改内容".into(),
                        String::new(),
                    )
                } else {
                    (
                        "waiting_human".into(),
                        format!(
                            "预审{}，等你看片并决定是否通过",
                            risk_label(&ai.risk_level)
                        ),
                        String::new(),
                    )
                }
            } else if project.review.ai.is_some() {
                (
                    "pending".into(),
                    "内容已更新，等 AI 预审重跑".into(),
                    String::new(),
                )
            } else {
                ("pending".into(), "等 AI 预审完成".into(), String::new())
            }
        }
        "publish" => {
            if ctx.submitted {
                (
                    "done".into(),
                    "已提交给抖音，等待平台数据".into(),
                    String::new(),
                )
            } else if ctx.unknown {
                (
                    "waiting_human".into(),
                    "提交结果待核对，请先到抖音检查".into(),
                    String::new(),
                )
            } else if ctx.any_sent {
                (
                    "waiting_human".into(),
                    "部分账号已提交，请核对发布记录".into(),
                    String::new(),
                )
            } else if human_current
                && project.review.human.decision == HumanDecision::Approved
                && ai_current.is_some_and(|ai| ai.risk_level != "high")
            {
                (
                    "waiting_human".into(),
                    "可以发布：由你选择账号与可见范围并逐条确认".into(),
                    String::new(),
                )
            } else if human_current && project.review.human.decision == HumanDecision::Rejected {
                (
                    "pending".into(),
                    "审核已退回，等你修改后重新审核".into(),
                    String::new(),
                )
            } else {
                ("pending".into(), "等人工审核通过".into(), String::new())
            }
        }
        _ => ("pending".into(), "未知动作".into(), String::new()),
    }
}

fn plan_steps(
    project: &Project,
    team: &AgentTeam,
    ctx: &PublishContext,
    stored_run: Option<&TeamRun>,
    activity: Option<&TeamActivity>,
    assets: &[Asset],
    suggestions: &[Value],
) -> Vec<PlanStep> {
    let mut steps: Vec<PlanStep> = Vec::new();
    for task in ordered_tasks(team) {
        let agent = team.agents.iter().find(|agent| agent.id == task.agent);
        let info = agents::action(&task.action);
        let (status, summary, error) = derive_step(project, task, ctx, assets, suggestions);
        steps.push(PlanStep {
            task: task.clone(),
            agent_name: agent
                .map(|agent| agent.name.clone())
                .unwrap_or_else(|| task.agent.clone()),
            action_label: info
                .map(|info| info.label.to_string())
                .unwrap_or_else(|| task.action.clone()),
            cost: info.map(|info| info.cost).unwrap_or("local"),
            human_gate: info.is_some_and(|info| info.human_gate),
            status,
            summary,
            error,
            retryable: false,
            attempts: 0,
            started_at: None,
            finished_at: None,
        });
    }
    // Overlay bookkeeping that artifacts alone cannot express: failures, skipped
    // optional steps, and an explicit retry requested by the operator.
    if let Some(run) = stored_run.filter(|run| run.team_id == team.id) {
        for step in steps.iter_mut() {
            let Some(saved) = run.steps.iter().find(|saved| saved.id == step.task.id) else {
                continue;
            };
            step.attempts = saved.attempts;
            step.started_at = saved.started_at.clone();
            step.finished_at = saved.finished_at.clone();
            match saved.status.as_str() {
                "failed" => {
                    if step.status != "done" {
                        step.status = "blocked".into();
                        step.retryable = true;
                        step.error = saved.error.clone();
                        if !saved.summary.is_empty() {
                            step.summary = saved.summary.clone();
                        }
                    }
                }
                "skipped" => {
                    if step.status != "done" {
                        step.status = "skipped".into();
                        step.summary = saved.summary.clone();
                        step.error = saved.error.clone();
                    }
                }
                "ready" => {
                    if matches!(step.status.as_str(), "blocked" | "pending" | "waiting_human") {
                        step.status = "ready".into();
                        step.error.clear();
                        step.retryable = false;
                    }
                }
                _ => {}
            }
        }
    }
    // Resolve dependencies after overlays: pending tasks with satisfied
    // dependencies become runnable, while gates with unmet deps wait.
    for index in 0..steps.len() {
        let deps_ok = {
            let statuses: HashMap<&str, &str> = steps
                .iter()
                .map(|step| (step.task.id.as_str(), step.status.as_str()))
                .collect();
            steps[index].task.depends_on.iter().all(|dep| {
                matches!(
                    statuses.get(dep.as_str()).copied(),
                    Some("done" | "skipped")
                )
            })
        };
        match steps[index].status.as_str() {
            "pending" => {
                if deps_ok && !steps[index].human_gate {
                    steps[index].status = "ready".into();
                }
            }
            "waiting_human" | "ready" => {
                if !deps_ok {
                    steps[index].status = "pending".into();
                }
            }
            _ => {}
        }
    }
    if let Some(activity) = activity.filter(|activity| activity.running) {
        if let Some(step) = steps
            .iter_mut()
            .find(|step| step.task.id == activity.stage)
        {
            if !matches!(step.status.as_str(), "done" | "skipped") {
                step.status = "running".into();
                step.summary = activity.label.clone();
            }
        }
    }
    steps
}
fn next_task_step<'a>(steps: &'a [PlanStep]) -> Option<&'a PlanStep> {
    steps
        .iter()
        .find(|step| {
            matches!(
                step.status.as_str(),
                "ready" | "running" | "waiting_human" | "blocked"
            )
        })
        .or_else(|| {
            steps
                .iter()
                .find(|step| !matches!(step.status.as_str(), "done" | "skipped"))
        })
}

fn agent_status(
    agent: &AgentSpec,
    steps: &[PlanStep],
    activity: Option<&TeamActivity>,
) -> (String, String, String) {
    let owned: Vec<&PlanStep> = steps
        .iter()
        .filter(|step| step.task.agent == agent.id)
        .collect();
    if let Some(activity) = activity.filter(|activity| activity.running) {
        if owned.iter().any(|step| step.task.id == activity.stage) {
            return ("working".into(), "进行中".into(), activity.label.clone());
        }
    }
    if let Some(step) = owned.iter().find(|step| step.status == "running") {
        return ("working".into(), "进行中".into(), step.summary.clone());
    }
    if let Some(step) = owned.iter().find(|step| step.status == "blocked") {
        let detail = if step.error.is_empty() {
            step.summary.clone()
        } else {
            step.error.clone()
        };
        return ("blocked".into(), "需要处理".into(), detail);
    }
    if let Some(step) = owned.iter().find(|step| step.status == "waiting_human") {
        return ("human".into(), "等你确认".into(), step.summary.clone());
    }
    if let Some(step) = owned.iter().find(|step| step.status == "ready") {
        let detail = if step.task.mode == "confirm" {
            format!("等你确认：{}", step.task.label)
        } else {
            format!("下一步：{}", step.task.label)
        };
        return ("ready".into(), "已就绪".into(), detail);
    }
    if !owned.is_empty()
        && owned
            .iter()
            .all(|step| matches!(step.status.as_str(), "done" | "skipped"))
    {
        let last = owned.last().expect("owned is not empty");
        return ("done".into(), "已完成".into(), last.summary.clone());
    }
    if owned.is_empty() {
        return (
            "waiting".into(),
            "待命".into(),
            "暂无分派任务，等主 Agent 调遣".into(),
        );
    }
    (
        "waiting".into(),
        "等前一步".into(),
        owned
            .iter()
            .find(|step| step.status == "pending")
            .map(|step| step.summary.clone())
            .unwrap_or_default(),
    )
}

fn build_agent_views(
    team: &AgentTeam,
    steps: &[PlanStep],
    activity: Option<&TeamActivity>,
) -> Vec<Value> {
    team.agents
        .iter()
        .filter(|agent| agent.enabled)
        .map(|agent| {
            let (status, status_label, detail) = agent_status(agent, steps, activity);
            let owned: Vec<Value> = steps
                .iter()
                .filter(|step| step.task.agent == agent.id)
                .map(|step| {
                    json!({
                        "id": step.task.id,
                        "label": step.task.label,
                        "status": step.status,
                        "status_label": step_status_label(&step.status),
                        "summary": step.summary,
                        "error": step.error,
                        "mode": step.task.mode,
                        "action": step.task.action,
                        "action_label": step.action_label,
                    })
                })
                .collect();
            let current_task = steps
                .iter()
                .find(|step| {
                    step.task.agent == agent.id
                        && !matches!(step.status.as_str(), "done" | "skipped")
                })
                .map(|step| step.task.id.clone());
            json!({
                "id": agent.id,
                "name": agent.name,
                "duty": agent.duty,
                "instructions": agent.instructions,
                "role": agent.role,
                "reports_to": agent.reports_to,
                "enabled": agent.enabled,
                "status": status,
                "status_label": status_label,
                "detail": detail,
                "tasks": owned,
                "current_task": current_task,
            })
        })
        .collect()
}

fn trim_handoffs(handoffs: &mut Vec<TeamHandoff>) {
    if handoffs.len() > MAX_HANDOFFS {
        handoffs.drain(0..handoffs.len() - MAX_HANDOFFS);
    }
}

fn trim_run_events(run: &mut TeamRun) {
    if run.events.len() > MAX_RUN_EVENTS {
        let excess = run.events.len() - MAX_RUN_EVENTS;
        run.events.drain(0..excess);
    }
}

fn push_history(history: &mut Vec<TeamRun>, run: TeamRun) {
    history.insert(0, run);
    if history.len() > MAX_RUN_HISTORY {
        history.truncate(MAX_RUN_HISTORY);
    }
}
impl StudioService {
    // ---- transient activity -------------------------------------------------

    pub(crate) fn note_team_activity_starting(
        &self,
        project_id: &str,
        run_id: &str,
        mode: &str,
        step_id: &str,
        step_label: &str,
        agent: &str,
        agent_name: &str,
    ) {
        let now = now_rfc3339();
        if let Ok(mut map) = self.team_runs.lock() {
            map.insert(
                project_id.to_string(),
                TeamActivity {
                    running: true,
                    project_id: project_id.to_string(),
                    run_id: run_id.to_string(),
                    mode: mode.to_string(),
                    stage: step_id.to_string(),
                    step_label: step_label.to_string(),
                    agent: agent.to_string(),
                    agent_name: agent_name.to_string(),
                    label: format!("准备执行「{step_label}」"),
                    since: now.clone(),
                    updated_at: now,
                    cancelling: false,
                },
            );
        }
    }

    pub(crate) fn touch_team_activity(
        &self,
        project_id: &str,
        run_id: &str,
        step_id: &str,
        step_label: &str,
        agent_name: &str,
        label: &str,
    ) {
        if let Ok(mut map) = self.team_runs.lock() {
            if let Some(entry) = map.get_mut(project_id) {
                if entry.run_id == run_id {
                    entry.stage = step_id.to_string();
                    entry.step_label = step_label.to_string();
                    entry.agent_name = agent_name.to_string();
                    entry.label = label.to_string();
                    entry.updated_at = now_rfc3339();
                }
            }
        }
    }

    pub(crate) fn finish_team_activity(&self, project_id: &str, run_id: &str) {
        if let Ok(mut map) = self.team_runs.lock() {
            if map
                .get(project_id)
                .is_some_and(|entry| entry.run_id == run_id)
            {
                map.remove(project_id);
            }
        }
    }

    pub fn team_activity(&self, project_id: &str) -> Option<TeamActivity> {
        self.team_runs
            .lock()
            .ok()
            .and_then(|map| map.get(project_id).cloned())
    }

    pub fn cancel_team_run(&self, project_id: &str) -> Result<TeamActivity> {
        if let Ok(mut map) = self.team_runs.lock() {
            if let Some(entry) = map.get_mut(project_id) {
                entry.cancelling = true;
                entry.updated_at = now_rfc3339();
                return Ok(entry.clone());
            }
        }
        Err(FrameError::Conflict(
            "当前没有正在运行的智能体编排。".into(),
        ))
    }

    fn team_cancel_requested(&self, project_id: &str) -> bool {
        self.team_runs.lock().ok().is_some_and(|map| {
            map.get(project_id)
                .is_some_and(|entry| entry.cancelling)
        })
    }

    // ---- blueprints ---------------------------------------------------------

    pub fn agent_team(&self, id: &str) -> Result<AgentTeam> {
        if let Some(builtin) = agents::builtin_team(id) {
            return Ok(builtin);
        }
        self.store
            .get_agent_team(id)?
            .ok_or_else(|| FrameError::NotFound(format!("团队方案 `{id}` 不存在。")))
    }

    fn project_blueprint(&self, project: &Project) -> Result<AgentTeam> {
        let bound = project
            .team
            .team_id
            .as_deref()
            .filter(|id| !id.trim().is_empty())
            .unwrap_or(DEFAULT_TEAM_ID);
        match self.agent_team(bound) {
            Ok(team) => Ok(team),
            Err(FrameError::NotFound(_)) => agents::builtin_team(DEFAULT_TEAM_ID)
                .ok_or_else(|| FrameError::External("内置团队方案缺失。".into())),
            Err(err) => Err(err),
        }
    }

    pub fn agent_teams_view(&self) -> Result<Value> {
        let mut teams = agents::builtin_teams();
        for team in self.store.list_agent_teams()? {
            if agents::builtin_team(&team.id).is_none() {
                teams.push(team);
            }
        }
        Ok(json!({
            "teams": teams,
            "actions": agents::ACTIONS,
            "default_team_id": DEFAULT_TEAM_ID,
        }))
    }

    pub fn save_agent_team(&self, input: Value) -> Result<AgentTeam> {
        let mut team: AgentTeam = serde_json::from_value(input)
            .map_err(|err| FrameError::Validation(format!("团队方案格式不正确：{err}")))?;
        agents::trim_team(&mut team);
        team.builtin = false;
        if team.id.is_empty() {
            team.id = new_short_id("team");
        }
        if agents::builtin_team(&team.id).is_some() {
            return Err(FrameError::Conflict(
                "内置团队方案不能修改，请先复制为新方案再保存。".into(),
            ));
        }
        if let Err(message) = agents::validate_team(&team) {
            return Err(FrameError::Validation(message));
        }
        team.updated_at = now_rfc3339();
        self.store.upsert_agent_team(&team)?;
        self.store.audit(
            "team.saved",
            "team",
            &team.id,
            json!({"name": team.name, "agents": team.agents.len(), "tasks": team.tasks.len()}),
        )?;
        Ok(team)
    }

    pub fn delete_agent_team(&self, id: &str) -> Result<()> {
        if agents::builtin_team(id).is_some() {
            return Err(FrameError::Conflict("内置团队方案不能删除。".into()));
        }
        if !self.store.delete_agent_team(id)? {
            return Err(FrameError::NotFound(format!("团队方案 `{id}` 不存在。")));
        }
        self.store.audit("team.deleted", "team", id, json!({}))?;
        Ok(())
    }

    pub fn bind_project_team(&self, project_id: &str, team_id: &str) -> Result<Value> {
        let team = self.agent_team(team_id.trim())?;
        let target = if team.id == DEFAULT_TEAM_ID {
            None
        } else {
            Some(team.id.clone())
        };
        {
            let _writer = self.project_writer(project_id, false)?;
            let mut project = self.load_project(project_id)?;
            if project.team.team_id != target {
                if let Some(previous) = project.team.run.take() {
                    push_history(&mut project.team.history, previous);
                }
                project.team.team_id = target;
                project.team.updated_at = Some(now_rfc3339());
                self.save_project_for_team(&project)?;
                self.store
                    .audit("team.bound", "project", project_id, json!({"team": team.id}))?;
            }
        }
        self.project_team(project_id)
    }

    // ---- overview -----------------------------------------------------------

    pub fn agents_overview(&self) -> Result<Value> {
        let mut projects = self.list_projects()?;
        projects.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        let mut items = Vec::new();
        let (mut running, mut waiting) = (0usize, 0usize);
        for project in &projects {
            let publications = self.list_publications(Some(&project.id))?;
            let ctx = PublishContext::from(project, &publications);
            let blueprint = self.project_blueprint(project)?;
            let activity = self.team_activity(&project.id);
            let assets = self.available_assets_for_project(&project.id)?;
            let suggestions = asset_suggestions(project, &assets);
            let steps = plan_steps(
                project,
                &blueprint,
                &ctx,
                project.team.run.as_ref(),
                activity.as_ref(),
                &assets,
                &suggestions,
            );
            let done_count = steps
                .iter()
                .filter(|step| matches!(step.status.as_str(), "done" | "skipped"))
                .count();
            let next = next_task_step(&steps);
            let is_running = activity.as_ref().is_some_and(|item| item.running);
            if is_running {
                running += 1;
            }
            let needs_human = !is_running
                && next.is_some_and(|step| {
                    matches!(step.status.as_str(), "waiting_human" | "blocked")
                        || (step.status == "ready" && step.task.mode == "confirm")
                });
            if needs_human {
                waiting += 1;
            }
            let status = if is_running {
                "running"
            } else if let Some(step) = next {
                match step.status.as_str() {
                    "waiting_human" => "waiting_human",
                    "blocked" => "failed",
                    "ready" if step.task.mode == "confirm" => "waiting_confirm",
                    "ready" => "ready",
                    _ => "pending",
                }
            } else {
                "completed"
            };
            items.push(json!({
                "id": project.id,
                "title": project.script.as_ref().map(|s| s.title.clone()).unwrap_or_else(|| project.name.clone()),
                "topic": project.topic,
                "team_id": blueprint.id,
                "team_name": blueprint.name,
                "leader_name": agents::leader(&blueprint).map(|a| a.name.clone()).unwrap_or_default(),
                "status": status,
                "next_task": next.map(|step| step.brief()),
                "done_count": done_count,
                "total_count": steps.len(),
                "running": is_running,
                "activity": activity,
                "updated_at": project.updated_at,
            }));
        }
        let team_count = agents::builtin_teams().len()
            + self
                .store
                .list_agent_teams()?
                .iter()
                .filter(|team| agents::builtin_team(&team.id).is_none())
                .count();
        Ok(json!({
            "projects": items,
            "stats": {
                "projects": items.len(),
                "running": running,
                "waiting": waiting,
                "teams": team_count,
            },
        }))
    }
}
impl StudioService {
    /// Build the current task plan for a project without mutating anything.
    /// Used by the orchestration worker so every loop reloads real artifacts.
    fn current_team_plan(
        &self,
        project_id: &str,
        project: &Project,
    ) -> Result<(AgentTeam, Vec<PlanStep>)> {
        let publications = self.list_publications(Some(project_id))?;
        let ctx = PublishContext::from(project, &publications);
        let blueprint = self.project_blueprint(project)?;
        let assets = self.available_assets_for_project(project_id)?;
        let suggestions = asset_suggestions(project, &assets);
        let steps = plan_steps(
            project,
            &blueprint,
            &ctx,
            project.team.run.as_ref(),
            None,
            &assets,
            &suggestions,
        );
        Ok((blueprint, steps))
    }

    pub fn project_team(&self, id: &str) -> Result<Value> {
        let project = self.load_project(id)?;
        let publications = self.list_publications(Some(id))?;
        let ctx = PublishContext::from(&project, &publications);
        let blueprint = self.project_blueprint(&project)?;
        let activity = self.team_activity(id);
        let assets = self.available_assets_for_project(id)?;
        let suggestions = asset_suggestions(&project, &assets);
        let steps = plan_steps(
            &project,
            &blueprint,
            &ctx,
            project.team.run.as_ref(),
            activity.as_ref(),
            &assets,
            &suggestions,
        );

        let mut team_state = build_team(&project, ctx.submitted);
        if blueprint.id != DEFAULT_TEAM_ID {
            team_state.members = blueprint
                .agents
                .iter()
                .filter(|agent| agent.enabled)
                .map(|agent| {
                    let (status, _, detail) = agent_status(agent, &steps, activity.as_ref());
                    TeamMember {
                        id: agent.id.clone(),
                        name: agent.name.clone(),
                        duty: agent.duty.clone(),
                        status,
                        detail,
                        updated_at: None,
                        role: Some(agent.role.clone()),
                        reports_to: agent.reports_to.clone(),
                        tasks: steps
                            .iter()
                            .filter(|step| step.task.agent == agent.id)
                            .map(|step| step.task.id.clone())
                            .collect(),
                        current_task: steps
                            .iter()
                            .find(|step| {
                                step.task.agent == agent.id
                                    && !matches!(step.status.as_str(), "done" | "skipped")
                            })
                            .map(|step| step.task.id.clone()),
                        instructions: Some(agent.instructions.clone()),
                    }
                })
                .collect();
        } else {
            for team_member in &mut team_state.members {
                if let Some(agent) = blueprint
                    .agents
                    .iter()
                    .find(|agent| agent.id == team_member.id)
                {
                    team_member.name = agent.name.clone();
                    team_member.duty = agent.duty.clone();
                    team_member.role = Some(agent.role.clone());
                    team_member.reports_to = agent.reports_to.clone();
                    team_member.instructions = Some(agent.instructions.clone());
                }
                team_member.tasks = steps
                    .iter()
                    .filter(|step| step.task.agent == team_member.id)
                    .map(|step| step.task.id.clone())
                    .collect();
                team_member.current_task = steps
                    .iter()
                    .find(|step| {
                        step.task.agent == team_member.id
                            && !matches!(step.status.as_str(), "done" | "skipped")
                    })
                    .map(|step| step.task.id.clone());
            }
        }
        if !suggestions.is_empty() {
            let asset_agents: Vec<String> = blueprint
                .tasks
                .iter()
                .filter(|task| task.action == "prepare_assets" && task.enabled)
                .map(|task| task.agent.clone())
                .collect();
            for team_member in team_state
                .members
                .iter_mut()
                .filter(|member| asset_agents.contains(&member.id))
            {
                team_member
                    .detail
                    .push_str(&format!(" · {} 幕有配图建议", suggestions.len()));
            }
        }
        if ctx.unknown || (!ctx.submitted && ctx.any_sent) {
            team_state.next_step = "check_receipts".into();
            team_state.next_label = if ctx.unknown {
                "提交结果待核对，请先到抖音检查".into()
            } else {
                "部分账号已提交，请核对发布记录".into()
            };
            team_state.needs_confirmation = true;
            if let Some(first) = team_state.members.first_mut() {
                first.detail = team_state.next_label.clone();
                first.status = "human".into();
            }
        }
        let agent_views = build_agent_views(&blueprint, &steps, activity.as_ref());
        let leader_view = agent_views
            .iter()
            .find(|view| view["role"] == "leader")
            .cloned()
            .unwrap_or(Value::Null);
        let next = next_task_step(&steps)
            .map(|step| step.brief())
            .unwrap_or(Value::Null);
        let tasks_json: Vec<Value> = steps.iter().map(|step| step.view()).collect();
        let mut team_json = serde_json::to_value(&team_state)?;
        if let Some(object) = team_json.as_object_mut() {
            object.insert("team_id".into(), json!(blueprint.id));
            object.insert("blueprint".into(), serde_json::to_value(&blueprint)?);
            object.insert("agents".into(), json!(agent_views));
            object.insert("leader".into(), leader_view);
            object.insert("tasks".into(), json!(tasks_json));
            object.insert("next_task".into(), next);
            object.insert(
                "activity".into(),
                activity
                    .as_ref()
                    .map(serde_json::to_value)
                    .transpose()?
                    .unwrap_or(Value::Null),
            );
            object.insert("submitted".into(), json!(ctx.submitted));
        }
        Ok(json!({
            "revision": project.content_revision()?,
            "suggestions": suggestions,
            "project": {
                "id": project.id,
                "name": project.name,
                "topic": project.topic,
                "title": project.script.as_ref().map(|script| script.title.clone()).unwrap_or_else(|| project.name.clone()),
            },
            "team": team_json,
        }))
    }
}
impl StudioService {
    fn update_project_team<F>(&self, project_id: &str, change: F) -> Result<Project>
    where
        F: FnOnce(&mut Project) -> Result<()>,
    {
        let _writer = self.project_writer(project_id, false)?;
        let mut project = self.load_project(project_id)?;
        change(&mut project)?;
        self.save_project_for_team(&project)?;
        Ok(project)
    }

    /// Validate and snapshot a new orchestration run. The heavy work happens
    /// in [`Self::execute_team_run`] (spawned by the bridge) so the IPC/HTTP
    /// call returns as soon as the plan is persisted.
    pub fn prepare_team_run(
        &self,
        id: &str,
        mode: &str,
        expected_revision: Option<&str>,
    ) -> Result<TeamRun> {
        if !matches!(mode, "step" | "auto") {
            return Err(FrameError::Validation(
                "编排模式只能是 step（单步）或 auto（自动运行）。".into(),
            ));
        }
        if self.team_activity(id).is_some() {
            return Err(FrameError::Conflict(
                "智能体编排正在执行，请等待当前任务完成。".into(),
            ));
        }
        let _writer = self.project_writer(id, true)?;
        let mut project = self.load_project(id)?;
        let revision = project.content_revision()?;
        if let Some(expected) = expected_revision
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            if expected != revision {
                return Err(FrameError::Conflict(
                    "项目内容已更新，请刷新智能体任务清单后再试。".into(),
                ));
            }
        }
        let publications = self.list_publications(Some(id))?;
        if publications.iter().any(|publication| {
            matches!(
                publication.status,
                PublishStatus::Submitted | PublishStatus::OutcomeUnknown
            )
        }) {
            return Err(FrameError::Conflict(
                "这个项目已有提交或待核对的发布记录，编排不会再改动它的内容。".into(),
            ));
        }
        let ctx = PublishContext::from(&project, &publications);
        let blueprint = self.project_blueprint(&project)?;
        let assets = self.available_assets_for_project(id)?;
        let suggestions = asset_suggestions(&project, &assets);
        let steps = plan_steps(
            &project,
            &blueprint,
            &ctx,
            project.team.run.as_ref(),
            None,
            &assets,
            &suggestions,
        );
        let Some(next) = steps
            .iter()
            .find(|step| !matches!(step.status.as_str(), "done" | "skipped"))
        else {
            return Err(FrameError::Conflict(
                "任务清单已全部完成，没有可执行的步骤。".into(),
            ));
        };
        match next.status.as_str() {
            "ready" | "running" => {}
            "blocked" => {
                // An explicit click may retry a blocked or failed task. The
                // new run snapshot marks it ready; a failure stops it again.
            }
            "waiting_human" => {
                let message = if next.task.action == "publish" {
                    "这一步需要你亲自操作：请在项目中预览并逐条确认发布，代理不会自动发布。"
                        .to_string()
                } else if next.task.action == "human_review" {
                    format!(
                        "这一步需要你亲自确认：{}。请在项目中看片并通过或退回审核，代理不会代你决定。",
                        next.summary
                    )
                } else {
                    format!("这一步需要你亲自处理：{}", next.summary)
                };
                return Err(FrameError::Conflict(message));
            }
            "pending" => {
                return Err(FrameError::Conflict(
                    "当前任务还在等前一步，没有可以立即执行的步骤，请查看任务清单。".into(),
                ));
            }
            other => {
                return Err(FrameError::Conflict(format!(
                    "当前步骤状态为 {other}，暂时不能执行。"
                )))
            }
        }
        let now = now_rfc3339();
        let mut run_steps: Vec<TeamRunStep> = Vec::new();
        for step in &steps {
            let status = if step.status == "done" {
                "done"
            } else if step.status == "skipped" {
                "skipped"
            } else if step.task.id == next.task.id {
                "ready"
            } else {
                "pending"
            };
            run_steps.push(TeamRunStep {
                id: step.task.id.clone(),
                label: step.task.label.clone(),
                description: step.task.description.clone(),
                agent: step.task.agent.clone(),
                agent_name: step.agent_name.clone(),
                action: step.task.action.clone(),
                mode: step.task.mode.clone(),
                optional: step.task.optional,
                depends_on: step.task.depends_on.clone(),
                status: status.into(),
                attempts: step.attempts,
                summary: if matches!(status, "done" | "skipped") {
                    step.summary.clone()
                } else {
                    String::new()
                },
                error: String::new(),
                started_at: None,
                finished_at: if matches!(status, "done" | "skipped") {
                    step.finished_at.clone()
                } else {
                    None
                },
            });
        }
        let done_count = run_steps
            .iter()
            .filter(|step| matches!(step.status.as_str(), "done" | "skipped"))
            .count();
        let run_id = new_short_id("run");
        let run = TeamRun {
            id: run_id.clone(),
            team_id: blueprint.id.clone(),
            team_name: blueprint.name.clone(),
            mode: mode.to_string(),
            status: "running".into(),
            created_at: now.clone(),
            updated_at: now.clone(),
            finished_at: None,
            summary: if mode == "step" {
                format!("准备执行「{}」", next.task.label)
            } else {
                format!("自动运行：下一步「{}」", next.task.label)
            },
            error: String::new(),
            revision,
            steps: run_steps,
            events: vec![TeamRunEvent {
                at: now.clone(),
                kind: "plan".into(),
                agent: None,
                agent_name: None,
                step: None,
                message: format!(
                    "按「{}」生成任务清单：{} 项，{} 项已完成；下一步「{}」交给 {}",
                    blueprint.name,
                    steps.len(),
                    done_count,
                    next.task.label,
                    next.agent_name
                ),
            }],
        };
        if let Some(previous) = project.team.run.take() {
            push_history(&mut project.team.history, previous);
        }
        project.team.team_id = if blueprint.id == DEFAULT_TEAM_ID {
            None
        } else {
            Some(blueprint.id.clone())
        };
        project.team.run = Some(run.clone());
        project.team.updated_at = Some(now);
        self.save_project_for_team(&project)?;
        drop(_writer);
        self.store.audit(
            "team.run_started",
            "project",
            id,
            json!({"run": run_id, "team": blueprint.id, "mode": mode, "next": next.task.id}),
        )?;
        self.note_team_activity_starting(
            id,
            &run.id,
            mode,
            &next.task.id,
            &next.task.label,
            &next.task.agent,
            &next.agent_name,
        );
        Ok(run)
    }

    /// Mirror artifact-derived step completion into the persisted run so the
    /// run log never lags behind the plan (e.g. a cheap local step that was
    /// already satisfied when its turn came).
    fn sync_done_run_steps(
        &self,
        project_id: &str,
        run_id: &str,
        steps: &[PlanStep],
    ) -> Result<()> {
        let now = now_rfc3339();
        self.update_project_team(project_id, |project| {
            let Some(run) = project
                .team
                .run
                .as_mut()
                .filter(|run| run.id == run_id)
            else {
                return Ok(());
            };
            for plan_step in steps {
                if !matches!(
                    plan_step.status.as_str(),
                    "done" | "skipped" | "waiting_human"
                ) {
                    continue;
                }
                if let Some(saved) = run
                    .steps
                    .iter_mut()
                    .find(|saved| saved.id == plan_step.task.id)
                {
                    if saved.status != plan_step.status {
                        saved.status = plan_step.status.clone();
                        saved.summary = plan_step.summary.clone();
                        saved.error = plan_step.error.clone();
                        if saved.finished_at.is_none() && plan_step.status == "done" {
                            saved.finished_at = Some(now.clone());
                        }
                        if plan_step.status == "done" {
                            saved.error.clear();
                        }
                    }
                }
            }
            Ok(())
        })?;
        Ok(())
    }

    fn finalize_team_run(
        &self,
        project_id: &str,
        run_id: &str,
        status: &str,
        summary: &str,
        error: &str,
        event_kind: &str,
        event_message: &str,
    ) -> Result<TeamRun> {
        // Keep the run's step snapshot in sync with real artifacts before
        // settling the final status.
        if let Ok(project) = self.load_project(project_id) {
            if let Ok((_, steps)) = self.current_team_plan(project_id, &project) {
                let _ = self.sync_done_run_steps(project_id, run_id, &steps);
            }
        }
        let now = now_rfc3339();
        let mut updated: Option<TeamRun> = None;
        self.update_project_team(project_id, |project| {
            let Some(run) = project.team.run.as_mut().filter(|run| run.id == run_id) else {
                return Err(FrameError::Conflict(
                    "编排运行记录不存在或已被新的运行替换。".into(),
                ));
            };
            run.status = status.into();
            run.summary = summary.into();
            run.error = error.into();
            run.updated_at = now.clone();
            if matches!(
                status,
                "completed" | "failed" | "cancelled" | "ready" | "waiting_human" | "waiting_confirm"
            ) {
                run.finished_at = Some(now.clone());
            }
            run.events.push(TeamRunEvent {
                at: now.clone(),
                kind: event_kind.into(),
                agent: None,
                agent_name: None,
                step: None,
                message: event_message.into(),
            });
            trim_run_events(run);
            project.team.updated_at = Some(now.clone());
            updated = Some(run.clone());
            Ok(())
        })?;
        let run =
            updated.ok_or_else(|| FrameError::External("编排运行记录更新失败。".into()))?;
        self.store.audit(
            "team.run_finished",
            "project",
            project_id,
            json!({"run": run_id, "status": status}),
        )?;
        Ok(run)
    }

    fn mark_team_step_running(
        &self,
        project_id: &str,
        run_id: &str,
        step_id: &str,
        at: &str,
        event_message: &str,
    ) -> Result<()> {
        self.update_project_team(project_id, |project| {
            let Some(run) = project.team.run.as_mut().filter(|run| run.id == run_id) else {
                return Err(FrameError::Conflict(
                    "编排运行记录不存在或已被新的运行替换。".into(),
                ));
            };
            let mut event_agent = None;
            let mut event_agent_name = None;
            let mut step_label = String::new();
            if let Some(step) = run.steps.iter_mut().find(|step| step.id == step_id) {
                step.status = "running".into();
                step.attempts += 1;
                step.started_at = Some(at.to_string());
                step.finished_at = None;
                step.error.clear();
                step.summary.clear();
                step_label = step.label.clone();
                event_agent = Some(step.agent.clone());
                event_agent_name = Some(step.agent_name.clone());
            }
            run.status = "running".into();
            run.summary = format!("正在执行「{step_label}」");
            run.error.clear();
            run.updated_at = at.to_string();
            run.events.push(TeamRunEvent {
                at: at.to_string(),
                kind: "dispatch".into(),
                agent: event_agent,
                agent_name: event_agent_name,
                step: Some(step_id.to_string()),
                message: event_message.to_string(),
            });
            trim_run_events(run);
            project.team.updated_at = Some(at.to_string());
            Ok(())
        })?;
        Ok(())
    }

    fn mark_team_step_done(
        &self,
        project_id: &str,
        run_id: &str,
        step_id: &str,
        at: &str,
        message: &str,
        leader_id: &str,
    ) -> Result<()> {
        self.update_project_team(project_id, |project| {
            let Some(run) = project.team.run.as_mut().filter(|run| run.id == run_id) else {
                return Err(FrameError::Conflict(
                    "编排运行记录不存在或已被新的运行替换。".into(),
                ));
            };
            let mut step_label = String::new();
            let mut agent_id = String::new();
            let mut agent_name = String::new();
            if let Some(step) = run.steps.iter_mut().find(|step| step.id == step_id) {
                step.status = "done".into();
                step.summary = message.to_string();
                step.error.clear();
                step.finished_at = Some(at.to_string());
                step_label = step.label.clone();
                agent_id = step.agent.clone();
                agent_name = step.agent_name.clone();
            }
            run.summary = format!("已完成「{step_label}」：{message}");
            run.updated_at = at.to_string();
            run.events.push(TeamRunEvent {
                at: at.to_string(),
                kind: "result".into(),
                agent: Some(agent_id.clone()),
                agent_name: Some(agent_name.clone()),
                step: Some(step_id.to_string()),
                message: format!("{agent_name} 交回「{step_label}」：{message}"),
            });
            trim_run_events(run);
            project.team.handoffs.push(TeamHandoff {
                from: leader_id.to_string(),
                to: agent_id,
                message: format!("{step_label}：{message}"),
                at: at.to_string(),
            });
            trim_handoffs(&mut project.team.handoffs);
            project.team.updated_at = Some(at.to_string());
            Ok(())
        })?;
        Ok(())
    }

    fn mark_team_step_skipped(
        &self,
        project_id: &str,
        run_id: &str,
        step_id: &str,
        at: &str,
        message: &str,
    ) -> Result<()> {
        self.update_project_team(project_id, |project| {
            let Some(run) = project.team.run.as_mut().filter(|run| run.id == run_id) else {
                return Err(FrameError::Conflict(
                    "编排运行记录不存在或已被新的运行替换。".into(),
                ));
            };
            let mut label = String::new();
            let mut agent = None;
            let mut agent_name = None;
            if let Some(step) = run.steps.iter_mut().find(|step| step.id == step_id) {
                step.status = "skipped".into();
                step.summary = format!("可选任务失败已跳过：{message}");
                step.error = message.to_string();
                step.finished_at = Some(at.to_string());
                label = step.label.clone();
                agent = Some(step.agent.clone());
                agent_name = Some(step.agent_name.clone());
            }
            run.summary = format!("可选任务「{label}」失败，已跳过。");
            run.updated_at = at.to_string();
            run.events.push(TeamRunEvent {
                at: at.to_string(),
                kind: "error".into(),
                agent,
                agent_name,
                step: Some(step_id.to_string()),
                message: format!("可选任务「{label}」失败，已跳过：{message}"),
            });
            trim_run_events(run);
            project.team.updated_at = Some(at.to_string());
            Ok(())
        })?;
        Ok(())
    }

    fn mark_team_step_failed(
        &self,
        project_id: &str,
        run_id: &str,
        step_id: &str,
        at: &str,
        message: &str,
    ) -> Result<()> {
        self.update_project_team(project_id, |project| {
            let Some(run) = project.team.run.as_mut().filter(|run| run.id == run_id) else {
                return Err(FrameError::Conflict(
                    "编排运行记录不存在或已被新的运行替换。".into(),
                ));
            };
            let mut label = String::new();
            let mut agent = None;
            let mut agent_name = None;
            if let Some(step) = run.steps.iter_mut().find(|step| step.id == step_id) {
                step.status = "failed".into();
                step.summary = "执行失败".into();
                step.error = message.to_string();
                step.finished_at = Some(at.to_string());
                label = step.label.clone();
                agent = Some(step.agent.clone());
                agent_name = Some(step.agent_name.clone());
            }
            run.updated_at = at.to_string();
            run.events.push(TeamRunEvent {
                at: at.to_string(),
                kind: "error".into(),
                agent,
                agent_name,
                step: Some(step_id.to_string()),
                message: format!("任务「{label}」失败：{message}"),
            });
            trim_run_events(run);
            project.team.updated_at = Some(at.to_string());
            Ok(())
        })?;
        Ok(())
    }
}
impl StudioService {
    /// Execute a prepared run. Spawned by the bridge so IPC/HTTP returns as
    /// soon as the plan is persisted; tests may await it directly.
    pub async fn execute_team_run(
        &self,
        project_id: &str,
        run_id: &str,
        mode: &str,
    ) -> Result<TeamRun> {
        let _guard = TeamActivityGuard {
            service: self,
            project_id: project_id.to_string(),
            run_id: run_id.to_string(),
        };
        match self.run_team_loop(project_id, run_id, mode).await {
            Ok(run) => Ok(run),
            Err(err) => {
                let message = friendly_error(&err);
                let _ = self.finalize_team_run(
                    project_id,
                    run_id,
                    "failed",
                    "编排中断，已停下等你处理。",
                    &message,
                    "error",
                    &format!("编排意外中断：{message}"),
                );
                Err(err)
            }
        }
    }

    async fn run_team_loop(
        &self,
        project_id: &str,
        run_id: &str,
        mode: &str,
    ) -> Result<TeamRun> {
        let max_rounds = agents::TASK_MAX * 2 + 2;
        for _round in 0..max_rounds {
            let project = self.load_project(project_id)?;
            let (blueprint, steps) = self.current_team_plan(project_id, &project)?;
            self.sync_done_run_steps(project_id, run_id, &steps)?;
            if self.team_cancel_requested(project_id) {
                return self.finalize_team_run(
                    project_id,
                    run_id,
                    "cancelled",
                    "已按你的要求停止排队；已完成的步骤结果保留。",
                    "",
                    "cancel",
                    "收到停止请求：当前步骤结束后不再继续，保留已完成的结果。",
                );
            }
            let leader_id = agents::leader(&blueprint)
                .map(|agent| agent.id.clone())
                .unwrap_or_else(|| "director".into());
            let Some(step) = steps.iter().find(|step| step.status == "ready") else {
                if let Some(waiting) = steps.iter().find(|step| step.status == "waiting_human") {
                    let summary = waiting.summary.clone();
                    let message = if waiting.task.action == "publish" {
                        format!("等你发布：{summary}")
                    } else {
                        format!("等你确认：{summary}")
                    };
                    return self.finalize_team_run(
                        project_id,
                        run_id,
                        "waiting_human",
                        &summary,
                        "",
                        "gate",
                        &message,
                    );
                }
                if let Some(blocked) = steps.iter().find(|step| step.status == "blocked") {
                    let error = if blocked.error.is_empty() {
                        blocked.summary.clone()
                    } else {
                        blocked.error.clone()
                    };
                    let summary = format!("任务「{}」未通过，需要先处理。", blocked.task.label);
                    return self.finalize_team_run(
                        project_id,
                        run_id,
                        "failed",
                        &summary,
                        &error,
                        "error",
                        &format!("任务「{}」未通过：{error}", blocked.task.label),
                    );
                }
                if steps
                    .iter()
                    .all(|step| matches!(step.status.as_str(), "done" | "skipped"))
                {
                    return self.finalize_team_run(
                        project_id,
                        run_id,
                        "completed",
                        "任务清单已全部完成。",
                        "",
                        "result",
                        "任务清单已全部完成。",
                    );
                }
                return self.finalize_team_run(
                    project_id,
                    run_id,
                    "waiting_human",
                    "没有可自动执行的步骤，请查看任务清单。",
                    "",
                    "gate",
                    "没有可自动执行的步骤，请查看任务清单。",
                );
            };
            let step_id = step.task.id.clone();
            let step_label = step.task.label.clone();
            let step_action = step.task.action.clone();
            let step_mode = step.task.mode.clone();
            let step_optional = step.task.optional;
            let human_gate = step.human_gate;
            let agent_name = step.agent_name.clone();
            if step_mode == "human" || human_gate {
                let summary = format!("人工关口「{step_label}」只能由你亲自完成。");
                return self.finalize_team_run(
                    project_id,
                    run_id,
                    "waiting_human",
                    &summary,
                    "",
                    "gate",
                    &summary,
                );
            }
            if step_mode == "confirm" && mode == "auto" {
                let summary =
                    format!("下一步「{step_label}」设置为执行前确认，等你确认后再执行。");
                return self.finalize_team_run(
                    project_id,
                    run_id,
                    "waiting_confirm",
                    &summary,
                    "",
                    "gate",
                    &summary,
                );
            }
            self.touch_team_activity(
                project_id,
                run_id,
                &step_id,
                &step_label,
                &agent_name,
                &format!("正在{step_label}"),
            );
            let started = now_rfc3339();
            self.mark_team_step_running(
                project_id,
                run_id,
                &step_id,
                &started,
                &format!("主 Agent 把「{step_label}」分派给 {agent_name}"),
            )?;
            let outcome = self.run_team_action(project_id, &step_action).await;
            let finished = now_rfc3339();
            match outcome {
                Ok(message) => {
                    self.mark_team_step_done(
                        project_id,
                        run_id,
                        &step_id,
                        &finished,
                        &message,
                        &leader_id,
                    )?;
                }
                Err(err) => {
                    let message = friendly_error(&err);
                    if step_optional {
                        self.mark_team_step_skipped(
                            project_id,
                            run_id,
                            &step_id,
                            &finished,
                            &message,
                        )?;
                        continue;
                    }
                    self.mark_team_step_failed(
                        project_id,
                        run_id,
                        &step_id,
                        &finished,
                        &message,
                    )?;
                    let summary = format!("任务「{step_label}」失败，已停下等你处理。");
                    return self.finalize_team_run(
                        project_id,
                        run_id,
                        "failed",
                        &summary,
                        &message,
                        "error",
                        &format!("任务「{step_label}」失败：{message}"),
                    );
                }
            }
            if mode == "step" {
                let project = self.load_project(project_id)?;
                let (_, steps) = self.current_team_plan(project_id, &project)?;
                if let Some(waiting) = steps.iter().find(|step| step.status == "waiting_human") {
                    let summary = waiting.summary.clone();
                    return self.finalize_team_run(
                        project_id,
                        run_id,
                        "waiting_human",
                        &summary,
                        "",
                        "gate",
                        &format!("等你确认：{summary}"),
                    );
                }
                if let Some(blocked) = steps.iter().find(|step| step.status == "blocked") {
                    let error = if blocked.error.is_empty() {
                        blocked.summary.clone()
                    } else {
                        blocked.error.clone()
                    };
                    let summary = format!("任务「{}」未通过，需要先处理。", blocked.task.label);
                    return self.finalize_team_run(
                        project_id,
                        run_id,
                        "failed",
                        &summary,
                        &error,
                        "error",
                        &format!("任务「{}」未通过：{error}", blocked.task.label),
                    );
                }
                if steps
                    .iter()
                    .all(|step| matches!(step.status.as_str(), "done" | "skipped"))
                {
                    return self.finalize_team_run(
                        project_id,
                        run_id,
                        "completed",
                        "任务清单已全部完成。",
                        "",
                        "result",
                        "任务清单已全部完成。",
                    );
                }
                let next_label = next_task_step(&steps)
                    .map(|step| step.task.label.clone())
                    .unwrap_or_else(|| "下一步".into());
                let summary = format!("已执行「{step_label}」，下一步：{next_label}");
                return self.finalize_team_run(
                    project_id,
                    run_id,
                    "ready",
                    &summary,
                    "",
                    "info",
                    &summary,
                );
            }
        }
        self.finalize_team_run(
            project_id,
            run_id,
            "failed",
            "达到单次运行的最大步数，已停止。",
            "请检查任务依赖后再继续。",
            "error",
            "达到单次运行的最大步数，已停止。",
        )
    }

    async fn run_team_action(&self, project_id: &str, action: &str) -> Result<String> {
        match action {
            "generate_script" => {
                let project = self.generate_script(project_id).await?;
                let script = project
                    .script
                    .as_ref()
                    .ok_or_else(|| FrameError::External("脚本生成后没有返回脚本。".into()))?;
                Ok(format!(
                    "《{}》· {} 幕 · 约 {} 字旁白",
                    script.title,
                    script.scenes.len(),
                    script.narration().chars().count()
                ))
            }
            "prepare_assets" => self.run_prepare_assets_action(project_id),
            "synthesize_voice" => {
                let outcome = self.synthesize_voice_stage(project_id).await?;
                Ok(if outcome.reused {
                    "配音缓存与当前旁白一致，已复用时间轴".into()
                } else {
                    "已合成配音并生成时间轴".into()
                })
            }
            "render_video" => {
                let outcome = self.render_video_stage(project_id).await?;
                if outcome.qa_passed {
                    Ok("成片与交付包已就绪，技术质检通过".into())
                } else {
                    let failed: Vec<String> = outcome
                        .project
                        .qa
                        .as_ref()
                        .map(|qa| {
                            qa.checks
                                .iter()
                                .filter(|check| {
                                    !check.passed && check.severity == QaSeverity::Error
                                })
                                .map(|check| format!("{}：{}", check.label, check.detail))
                                .collect()
                        })
                        .unwrap_or_default();
                    Err(FrameError::Conflict(format!(
                        "质检未通过{}",
                        if failed.is_empty() {
                            String::new()
                        } else {
                            format!("：{}", failed.join("；"))
                        }
                    )))
                }
            }
            "ai_review" => {
                let project = self.run_ai_review(project_id).await?;
                let risk = project
                    .review
                    .ai
                    .as_ref()
                    .map(|ai| ai.risk_level.as_str())
                    .unwrap_or("");
                match risk {
                    "low" => Ok("预审完成：低风险".into()),
                    "medium" => Ok("预审完成：中风险".into()),
                    _ => Ok("预审完成：高风险，需要修改后再审核".into()),
                }
            }
            "human_review" | "publish" => Err(FrameError::PermissionDenied(
                "人工审核与发布只能由你在桌面端完成。".into(),
            )),
            other => Err(FrameError::Capability(format!(
                "未知的智能体动作：{other}"
            ))),
        }
    }

    fn run_prepare_assets_action(&self, project_id: &str) -> Result<String> {
        let project = self.load_project(project_id)?;
        let Some(script) = project.script.clone() else {
            return Err(FrameError::Conflict("还没有脚本，不能匹配配图。".into()));
        };
        let assets = self.available_assets_for_project(project_id)?;
        let suggestions = asset_suggestions(&project, &assets);
        let mut updated = script.clone();
        let mut bound = 0usize;
        for item in &suggestions {
            let Some(index) = item["scene"].as_u64() else {
                continue;
            };
            let Some(asset_id) = item["asset_id"].as_str() else {
                continue;
            };
            let Some(asset) = assets.iter().find(|asset| {
                asset.id == asset_id && asset.tags.iter().any(|tag| tag == "允许托管使用")
            }) else {
                continue;
            };
            if let Some(scene) = updated.scenes.get_mut(index as usize) {
                if scene.visual_asset.is_none() {
                    scene.visual_asset = Some(asset.id.clone());
                    bound += 1;
                }
            }
        }
        if bound > 0 {
            let revision = project.content_revision()?;
            let bgm = project.style.bgm_asset_id.clone();
            self.edit_storyboard(project_id, updated, Some((&revision, bgm)))?;
            let current = self.load_project(project_id)?;
            let (visual, total) = current
                .script
                .as_ref()
                .map(|script| {
                    (
                        script
                            .scenes
                            .iter()
                            .filter(|scene| scene.visual_asset.is_some())
                            .count(),
                        script.scenes.len(),
                    )
                })
                .unwrap_or((0, 0));
            Ok(format!(
                "已自动绑定 {bound} 张带「允许托管使用」的图片；{visual}/{total} 幕有专属画面，共 {} 条配图建议",
                suggestions.len()
            ))
        } else {
            let visual = script
                .scenes
                .iter()
                .filter(|scene| scene.visual_asset.is_some())
                .count();
            Ok(format!(
                "没有可自动绑定的新素材；{visual}/{} 幕已有专属画面，共 {} 条配图建议",
                script.scenes.len(),
                suggestions.len()
            ))
        }
    }
}

fn redact_text(raw: &str) -> String {
    let mut out = String::new();
    for (index, token) in raw.split_whitespace().enumerate() {
        if index > 0 {
            out.push(' ');
        }
        let cleaned = if token.contains("://") {
            token.split('?').next().unwrap_or(token)
        } else {
            token
        };
        let cleaned = if cleaned.to_ascii_lowercase().starts_with("sk-") && cleaned.len() > 10 {
            "sk-***"
        } else {
            cleaned
        };
        out.push_str(cleaned);
        if out.chars().count() > 220 {
            break;
        }
    }
    out.chars().take(240).collect()
}

fn friendly_error(err: &FrameError) -> String {
    match err {
        FrameError::Validation(message)
        | FrameError::Conflict(message)
        | FrameError::Capability(message)
        | FrameError::PermissionDenied(message)
        | FrameError::NotFound(message) => message.clone(),
        FrameError::External(message) => {
            let raw = message.to_lowercase();
            if ["quota", "余额", "额度", "insufficient", "balance", "402"]
                .iter()
                .any(|word| raw.contains(word))
            {
                "模型或配音服务余额/额度不足，请检查设置后重试。".into()
            } else if ["api key", "api_key", "密钥", "unauthorized", "401", "403"]
                .iter()
                .any(|word| raw.contains(word))
            {
                "模型或配音服务未授权，请检查密钥与渠道设置后重试。".into()
            } else if ["429", "rate limit", "限流"]
                .iter()
                .any(|word| raw.contains(word))
            {
                "外部服务触发限流，请稍后手动重试。".into()
            } else if ["timeout", "timed out", "超时"]
                .iter()
                .any(|word| raw.contains(word))
            {
                "外部服务响应超时，结果可能未完成，请检查后手动重试。".into()
            } else {
                format!("外部服务调用失败：{}", redact_text(message))
            }
        }
        other => redact_text(&other.to_string()),
    }
}

impl StudioService {
    /// Let the director run the next specialist step. Only steps that are
    /// already safe to automate are dispatched; the human gate and publishing
    /// are always handed back to the operator. Kept for API compatibility;
    /// the agent team page drives the granular orchestrator instead.
    pub async fn advance_team(&self, id: &str) -> Result<Value> {
        self.advance_team_checked(id, None).await
    }

    pub async fn advance_team_checked(
        &self,
        id: &str,
        expected: Option<(&str, &str)>,
    ) -> Result<Value> {
        let _writer = self.project_writer(id, true)?;
        let project = self.load_project(id)?;
        let (step, _, confirm) = next_step(&project, false);
        if let Some((revision, action)) = expected {
            if revision != project.content_revision()? || action != step {
                return Err(FrameError::Conflict(
                    "项目已更新，请查看最新分工后重试。".into(),
                ));
            }
        }
        if confirm {
            return Err(FrameError::Conflict(
                "这一步需要你亲自确认：请在看片或发布区操作，代理不会替你通过审核或发布。".into(),
            ));
        }
        let from = "director";
        let (to, message) = match step {
            "script" => {
                self.generate_locked(id).await?;
                (
                    "writer",
                    "流程主管已分派脚本任务，脚本分镜交回初稿".to_string(),
                )
            }
            "produce" => {
                let report = self.produce_locked(id, false).await?;
                let seconds = report
                    .project
                    .qa
                    .as_ref()
                    .and_then(|qa| qa.video.as_ref())
                    .map(|video| video.duration_sec.round())
                    .unwrap_or_default();
                let result = if !report.qa_passed {
                    "质检未通过，请检查成片"
                } else if !report.ai_review_ok {
                    "质检通过，预审需重试"
                } else {
                    "质检与预审完成，请查看审核意见"
                };
                ("qa", format!("成片 {seconds} 秒 · {result}"))
            }
            "review" => {
                self.review_locked(id).await?;
                ("reviewer", "审核员完成内容预审，等你做最终决定".to_string())
            }
            "revise" => {
                return Err(FrameError::Conflict(
                    "请先按退回意见修改文案或画面，再让团队重新制作。".into(),
                ))
            }
            _ => return Err(FrameError::Conflict("当前没有可以自动执行的任务。".into())),
        };
        let mut updated = self.load_project(id)?;
        let at = now_rfc3339();
        updated.team.handoffs.push(TeamHandoff {
            from: from.into(),
            to: to.into(),
            message,
            at,
        });
        trim_handoffs(&mut updated.team.handoffs);
        updated.team.updated_at = Some(now_rfc3339());
        self.save_project_for_team(&updated)?;
        self.store()
            .audit("team.step", "project", id, json!({"step": step, "to": to}))?;
        self.project_team(id)
    }
}

//! The built-in crew for a project. A "super-agent" here is a director that
//! reads the project's real artifacts and dispatches the next specialist step.
//! Nothing is invented: every member's status is derived from files that
//! already exist, and human approval is never delegated to an agent.
use crate::StudioService;
use frameflow_core::error::{FrameError, Result};
use frameflow_core::models::{
    AssetKind, Project, PublishStatus, TeamHandoff, TeamMember, TeamState,
};
use frameflow_core::util::now_rfc3339;
use serde_json::{json, Value};

/// The fixed crew. Duties are the ones the pipeline actually performs.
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
        frameflow_core::models::HumanDecision::Rejected => {
            ("revise", "按退回意见修改，再重新制作", false)
        }
        frameflow_core::models::HumanDecision::Pending => {
            ("human_review", "等你看片并决定是否通过", true)
        }
        frameflow_core::models::HumanDecision::Approved => {
            ("publish", "可以发布，由你选择账号和可见范围", true)
        }
    }
}

/// Derive the whole crew from the project. Called on every read so the board
/// can never drift from the real files.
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
            let risk = match ai.risk_level.as_str() {
                "low" => "低风险",
                "medium" => "中风险",
                _ => "高风险",
            };
            let human = match project.review.human.decision {
                frameflow_core::models::HumanDecision::Approved => " · 你已通过",
                frameflow_core::models::HumanDecision::Rejected => " · 你已退回",
                frameflow_core::models::HumanDecision::Pending => " · 等你看片",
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
    if handoffs.len() > 40 {
        handoffs.drain(0..handoffs.len() - 40);
    }

    TeamState {
        members,
        handoffs,
        next_step: step.to_string(),
        next_label: label.to_string(),
        needs_confirmation: confirm,
        updated_at: project.team.updated_at.clone(),
    }
}

impl StudioService {
    pub fn project_team(&self, id: &str) -> Result<Value> {
        let project = self.load_project(id)?;
        let records = self.list_publications(Some(id))?;
        let sent: Vec<_> = records
            .iter()
            .filter(|p| p.status == PublishStatus::Submitted)
            .collect();
        let submitted = !sent.is_empty()
            && project
                .target_account_ids
                .iter()
                .all(|account| sent.iter().any(|p| p.account_id.as_ref() == Some(account)));
        let mut team = build_team(&project, submitted);
        let unknown = records
            .iter()
            .any(|p| p.status == PublishStatus::OutcomeUnknown);
        if unknown || (!submitted && !sent.is_empty()) {
            team.next_step = "check_receipts".into();
            team.next_label = if unknown {
                "提交结果待核对，请先到抖音检查"
            } else {
                "部分账号已提交，请核对发布记录"
            }
            .into();
            team.needs_confirmation = true;
            team.members[0].detail = team.next_label.clone();
            team.members[0].status = "human".into();
        }
        let mut suggestions = Vec::new();
        if let Some(script) = &project.script {
            let assets = self.available_assets_for_project(id)?;
            for (i, scene) in script
                .scenes
                .iter()
                .enumerate()
                .filter(|(_, s)| s.visual_asset.is_none())
            {
                let text = format!("{} {} {} {} {}", scene.headline, scene.narration, project.topic,
                    scene.b_roll_query.as_deref().unwrap_or_default(), scene.visual_points.join(" "))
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
                    suggestions.push(
                        json!({"scene": i, "headline": scene.headline, "name": asset.name,
                        "asset_id": asset.id, "license": asset.license}),
                    );
                }
            }
        }
        if !suggestions.is_empty() {
            team.members[2]
                .detail
                .push_str(&format!(" · {} 幕有配图建议", suggestions.len()));
        }
        Ok(json!({
            "revision": project.content_revision()?, "suggestions": suggestions,
            "project": {"id": project.id, "name": project.name, "topic": project.topic},
            "team": team,
        }))
    }

    /// Let the director run the next specialist step. Only steps that are
    /// already safe to automate are dispatched; the human gate and publishing
    /// are always handed back to the operator.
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
        if updated.team.handoffs.len() > 40 {
            let excess = updated.team.handoffs.len() - 40;
            updated.team.handoffs.drain(0..excess);
        }
        updated.team.updated_at = Some(now_rfc3339());
        self.save_project_for_team(&updated)?;
        self.store()
            .audit("team.step", "project", id, json!({"step": step, "to": to}))?;
        self.project_team(id)
    }
}

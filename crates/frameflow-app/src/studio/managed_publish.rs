//! Explicitly authorized work orders share the ordinary publication snapshot,
//! account checks and adapters. Only automatic low-risk work may skip the
//! human decision. Never write a human review on behalf of the scheduler.
use super::*;
use crate::mandates::Mandate;
use frameflow_core::models::AiReview;

fn visibility(m: &Mandate) -> Result<Visibility> {
    match m.spec.visibility.as_str() {
        "private" => Ok(Visibility::Private),
        "friends" => Ok(Visibility::Friends),
        "public" => Ok(Visibility::Public),
        _ => Err(FrameError::Conflict(
            "托管可见范围无效，请重新确认方案。".into(),
        )),
    }
}

fn authorize(m: &Mandate, project: &Project) -> Result<()> {
    if !matches!(m.spec.approval.as_str(), "full" | "video" | "auto")
        || !m.publish_authorized
        || m.confirmed_at.is_none()
        || m.status != "active"
        || m.gate.is_some()
        || m.checkpoint != "publish"
        || m.current_project != project.id
        || project.target_account_ids.as_slice() != [m.spec.account_id.as_str()]
    {
        return Err(FrameError::PermissionDenied(
            "请核对当前委托的项目、账号和自动投稿授权。".into(),
        ));
    }
    if m.spec.approval == "full"
        && m.material_approval
            != stable_json_hash(&(
                &project.id,
                &project.target_account_ids,
                &project.script,
                &project.style,
            ))?
    {
        return Err(FrameError::Conflict(
            "分镜或素材已更新，请重新审批。".into(),
        ));
    }
    Ok(())
}

pub(super) fn allows_pending_review(m: &Mandate, project: &Project, ai: &AiReview) -> Result<bool> {
    authorize(m, project)?;
    if !matches!(ai.risk_level.as_str(), "low" | "medium")
        || ai.items.iter().any(|i| i.status == "fail")
    {
        return Err(FrameError::Conflict(
            "预审存在未通过项目或风险等级无效，请修改后重新审核。".into(),
        ));
    }
    let auto_low = m.spec.approval == "auto" && ai.risk_level == "low";
    if !auto_low && m.video_approval != project.content_revision()? {
        return Err(FrameError::Conflict(
            "请先在托管方案中确认当前成片。".into(),
        ));
    }
    Ok(auto_low && project.review.human.decision == HumanDecision::Pending)
}

impl StudioService {
    pub(crate) async fn publish_managed(
        &self,
        mandate: &Mandate,
        project_id: &str,
        revision: &str,
    ) -> Result<()> {
        let _writer = self.project_writer(project_id, true)?;
        if !self.cfg().policy.allow_remote_publish {
            return Err(FrameError::PermissionDenied(
                "工作台未开启真实发布，托管投稿已暂停。".into(),
            ));
        }
        let project = self.load_project(project_id)?;
        if revision != project.content_revision()? {
            return Err(FrameError::Conflict(
                "成片或审核已更新，请重新核对后投稿。".into(),
            ));
        }
        authorize(mandate, &project)?;
        let scope = visibility(mandate)?;
        let prepared = self.prepare_publications_locked(&project, scope, Some(mandate))?;
        let [p] = prepared.as_slice() else {
            return Err(FrameError::Conflict(
                "每项托管投稿必须且只能对应一个账号。".into(),
            ));
        };
        if p.project_id != project_id
            || p.account_id.as_ref() != Some(&mandate.spec.account_id)
            || p.visibility != scope
        {
            return Err(FrameError::Conflict("投稿预览与授权范围不一致。".into()));
        }
        let result = self
            .execute_publication_locked(&p.id, false, false, Some(mandate))
            .await
            .map_err(|err| match err {
                FrameError::Conflict(_) | FrameError::PermissionDenied(_) => err,
                _ => FrameError::External(
                    "托管投稿未完成，请核对发布记录、账号授权和发布工具。".into(),
                ),
            })?;
        match result.status {
            PublishStatus::Submitted => Ok(()),
            PublishStatus::OutcomeUnknown => Err(FrameError::Conflict(UNKNOWN.into())),
            PublishStatus::NeedsAuth => Err(FrameError::Conflict(AUTH.into())),
            _ => Err(FrameError::Conflict(FAILED.into())),
        }
    }

    /// Reserve quota only after local checks and any authorization round-trip.
    /// Persist uncertainty before sending so cancellation cannot trigger a replay.
    pub(super) fn begin_managed_attempt(&self, m: &Mandate, p: &mut Publication) -> Result<()> {
        if !self.cfg().policy.allow_remote_publish
            || p.account_id.as_ref() != Some(&m.spec.account_id)
            || p.project_id != m.current_project
            || p.visibility != visibility(m)?
            || (p.platform == PublishPlatform::Command)
                != self.has_external_bridge(&m.spec.account_id)
        {
            return Err(FrameError::PermissionDenied(
                "投稿权限或发布工具发生变化，请重新确认。".into(),
            ));
        }
        self.reserve_managed_publication(p, m)?;
        p.status = PublishStatus::OutcomeUnknown;
        p.error = Some(UNKNOWN.into());
        p.updated_at = now_rfc3339();
        self.store.update_publication(p)?;
        self.store.audit(
            "publication.managed_attempt",
            "publication",
            &p.id,
            json!({"mandate": m.id, "approval": m.spec.approval, "visibility": p.visibility}),
        )?;
        Ok(())
    }
}

const UNKNOWN: &str = "投稿结果未知，自动重试已停止，请先到抖音核对。";
const AUTH: &str = "投稿账号需要重新授权，请检查当前登录。";
const FAILED: &str = "未成功投稿，请检查账号和发布工具后再继续。";

pub(super) fn sanitize_result(p: &mut Publication) {
    p.raw_response = None;
    p.error = match p.status {
        PublishStatus::Submitted => None,
        PublishStatus::OutcomeUnknown => Some(UNKNOWN.into()),
        PublishStatus::NeedsAuth => Some(AUTH.into()),
        _ => Some(FAILED.into()),
    };
}

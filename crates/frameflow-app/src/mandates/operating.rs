//! Persisted checkpoints for one account's operating plan. One worker owns
//! the mandate lock, but pause/stop must remain available during provider I/O.
use super::*;
use frameflow_core::models::{HumanDecision, Project, PublishStatus};
use frameflow_core::util::stable_json_hash;

fn material_revision(p: &Project) -> Result<String> {
    stable_json_hash(&(&p.id, &p.target_account_ids, &p.script, &p.style))
}

impl StudioService {
    pub(super) fn checkpoint(
        &self,
        id: &str,
        date: NaiveDate,
        step: &str,
        slug: &str,
    ) -> Result<Mandate> {
        let updated = self.change_mandate(id, |m, _| {
            m.active(date)?;
            if m.gate.is_some() {
                return Err(conflict("正在等待处理。"));
            }
            m.current_project = slug.into();
            m.checkpoint = step.into();
            Ok(())
        })?;
        // Mirror the persisted checkpoint into the transient live activity so
        // the UI can name the stage while the worker is actually running.
        self.touch_mandate_run(id, step, slug);
        Ok(updated)
    }

    pub(super) fn block_order(&self, id: &str, reason: &str) -> Result<Mandate> {
        self.change_mandate(id, |m, _| {
            if m.status != "active" || m.gate.is_some() {
                return Ok(());
            }
            m.status = "paused".into();
            m.error = reason.into();
            if let Some(day) = m.days.last_mut() {
                day.error = reason.into();
            }
            m.gate = Some(Gate {
                kind: "blocked".into(),
                project_id: m.current_project.clone(),
                revision: String::new(),
                message: reason.into(),
                rejected: false,
            });
            Ok(())
        })
    }

    pub(super) fn pause_after_error(&self, id: &str, error: &Error) -> Result<Mandate> {
        let m = read(&self.mandate_db()?, id)?;
        // Provider errors can contain full request URLs and credentials. Only
        // use them to classify the failure. Never persist the raw response.
        let raw = error.to_string().to_lowercase();
        let has = |words: &[&str]| words.iter().any(|s| raw.contains(s));
        let stage = match m.checkpoint.as_str() {
            "script" => "脚本生成",
            "produce" => "配音或视频制作",
            "review" => "成片预审",
            "plan" => "选题规划",
            "sync" => "作品同步",
            "publish" => "视频投稿",
            _ => "账号运营",
        };
        let reason = if has(&[
            "quota",
            "余额",
            "额度",
            "欠费",
            "insufficient",
            "402 payment",
            "balance",
        ]) {
            format!("{stage}受阻。请检查服务余额和可用额度，补充后继续运营。")
        } else if has(&["登录", "重新扫码", "作品读取", "托管账号作品"]) {
            "请在抖音账号页重新登录托管的账号，核对作品读取权限后继续运营。".into()
        } else if has(&["api key", "api_key", "密钥", "unauthorized", "401", "403"]) {
            format!("{stage}未获授权。请检查服务密钥和权限，再继续运营。")
        } else if has(&["429", "限流", "rate limit"]) {
            format!("{stage}触发服务限流。请稍后再继续运营。")
        } else if let Error::Conflict(msg) | Error::PermissionDenied(msg) | Error::Capability(msg) =
            error
        {
            short(msg, 180)
        } else {
            match m.checkpoint.as_str() {
                "produce" => "制作中断。请在设置里试听配音，检查额度、网络和视频工具，再继续运营。",
                "publish" => "投稿未完成，请先核对抖音发布结果和账号连接。",
                "sync" => "无法同步作品，请检查当前抖音登录和网络。",
                _ => "运营中断，请检查模型设置、网络和本地项目，再继续运营。",
            }
            .into()
        };
        self.block_order(id, &reason)
    }

    fn ask_for_approval(
        &self,
        id: &str,
        date: NaiveDate,
        p: &Project,
        kind: &str,
        message: &str,
    ) -> Result<Mandate> {
        self.change_mandate(id, |m, _| {
            m.active(date)?;
            m.checkpoint.clear();
            m.current_project = p.id.clone();
            m.gate = Some(Gate {
                kind: kind.into(),
                project_id: p.id.clone(),
                revision: p.content_revision()?,
                message: message.into(),
                rejected: false,
            });
            Ok(())
        })
    }

    pub(super) fn resolve_gate(&self, m: &mut Mandate, action: &str, body: &Value) -> Result<()> {
        let gate = m
            .gate
            .clone()
            .ok_or_else(|| conflict("当前没有待审批的项目。"))?;
        if !m.publish_authorized
            || m.spec.approval == "legacy"
            || body["confirmed"] != true
            || body["project_id"] != gate.project_id
            || !matches!(gate.kind.as_str(), "video" | "materials")
        {
            return Err(conflict("审批项目或权限已变化。"));
        }
        let p = self.load_project(&gate.project_id)?;
        let revision = p.content_revision()?;
        if p.target_account_ids != [m.spec.account_id.clone()] || body["revision"] != revision {
            return Err(conflict("项目已变化，请查看最新版本。"));
        }
        if action == "revise" {
            if gate.revision == revision || p.artifacts.video.is_some() {
                return Err(conflict("请先保存修改后的分镜或素材。"));
            }
            m.video_approval.clear();
            m.material_approval.clear();
        } else {
            if gate.revision != revision || body["kind"] != gate.kind {
                return Err(conflict("审批已过期，请将修改后的项目重新交给托管。"));
            }
            if gate.kind == "materials" {
                m.material_approval = material_revision(&p)?;
            } else {
                let hash = self.review_subject_hash(&p)?;
                if !p
                    .review
                    .ai
                    .as_ref()
                    .is_some_and(|a| a.subject_hash == hash && a.risk_level != "high")
                    || !p.qa.as_ref().is_some_and(|q| q.passed)
                {
                    return Err(conflict("成片预审未通过或已过期，请修改后重新托管。"));
                }
                // Record explicit consent in the mandate transaction. The worker
                // applies the human decision after commit under the project lock.
                m.video_approval = revision;
            }
        }
        m.gate = None;
        m.checkpoint.clear();
        Ok(())
    }

    // Resume from the actual artifacts, independent of the number of attempts.
    pub(super) async fn operate_project(
        &self,
        id: &str,
        slug: &str,
        date: NaiveDate,
    ) -> Result<Option<Mandate>> {
        let m = self.check_execution(id, date)?;
        let legacy = m.spec.approval == "legacy";
        let day = m.days.last().unwrap();
        if day.published.iter().any(|s| s == slug)
            || (legacy && day.production_completed.iter().any(|s| s == slug))
        {
            return Ok(None);
        }
        self.checkpoint(id, date, "script", slug)?;
        let mut p = self.load_project(slug)?;
        if p.target_account_ids != [m.spec.account_id.clone()] {
            return Err(conflict("项目账号已变化，请先核对归属。"));
        }
        let records = self.list_publications(Some(slug))?;
        if records
            .iter()
            .any(|r| r.status == PublishStatus::OutcomeUnknown)
        {
            return Err(conflict(
                "上次投稿结果未知，请先核对抖音，系统不会重复提交。",
            ));
        }
        if records.iter().any(|r| {
            r.status == PublishStatus::Submitted
                && r.account_id.as_ref() == Some(&m.spec.account_id)
        }) {
            self.complete_item(id, slug, true)?;
            return Ok(None);
        }
        if p.script.is_none() {
            p = self.generate_script(slug).await?;
            self.check_execution(id, date)?;
            // Only auto-select images explicitly marked for unattended reuse.
            if !legacy {
                let assets = self.available_assets_for_project(slug)?;
                let board = self.project_team(slug)?;
                let mut script = p.script.clone().ok_or_else(|| conflict("未生成脚本。"))?;
                for item in board["suggestions"].as_array().into_iter().flatten() {
                    let Some(index) = item["scene"].as_u64() else {
                        continue;
                    };
                    if let Some(a) = assets.iter().find(|a| {
                        item["asset_id"] == a.id && a.tags.iter().any(|t| t == "允许托管使用")
                    }) {
                        if let Some(scene) = script.scenes.get_mut(index as usize) {
                            scene.visual_asset = Some(a.id.clone());
                        }
                    }
                }
                if p.script.as_ref() != Some(&script) {
                    p = self.edit_storyboard(
                        slug,
                        script,
                        Some((&p.content_revision()?, p.style.bgm_asset_id.clone())),
                    )?;
                }
            }
        }
        if m.spec.approval == "full" && m.material_approval != material_revision(&p)? {
            return Ok(Some(self.ask_for_approval(
                id,
                date,
                &p,
                "materials",
                "请检查脚本、分镜配图和配乐，批准后自动制作。",
            )?));
        }
        if p.artifacts.package.is_none() || !p.qa.as_ref().is_some_and(|qa| qa.passed) {
            self.check_execution(id, date)?;
            self.checkpoint(id, date, "produce", slug)?;
            self.change_mandate(id, |m, _| {
                m.active(date)?;
                let started = &mut m.days.last_mut().unwrap().production_started;
                if !started.iter().any(|s| s == slug) {
                    started.push(slug.into());
                }
                Ok(())
            })?;
            let report = {
                let _guard = self.project_writer(slug, true)?;
                if self.load_project(slug)?.content_revision()? != p.content_revision()? {
                    return Err(conflict("分镜已更新，请核对后继续运营。"));
                }
                self.check_execution(id, date)?;
                self.produce_locked(slug, false).await?
            };
            p = report.project;
            if !report.qa_passed {
                return Err(conflict("成片质检未通过，请查看检查结果，处理后继续运营。"));
            }
            if !report.ai_review_ok {
                self.checkpoint(id, date, "review", slug)?;
                return Err(conflict(
                    "成片已保存。请检查预审模型的额度和连接，继续后只重试预审。",
                ));
            }
        }
        self.check_execution(id, date)?;
        let hash = self.review_subject_hash(&p)?;
        if !p.review.ai.as_ref().is_some_and(|a| a.subject_hash == hash) {
            self.checkpoint(id, date, "review", slug)?;
            p = self.run_ai_review(slug).await?;
        }
        if legacy {
            self.complete_item(id, slug, false)?;
            return Ok(None);
        }
        let ai = p
            .review
            .ai
            .as_ref()
            .ok_or_else(|| conflict("缺少预审结果。"))?;
        if ai.risk_level == "high" || p.review.human.decision == HumanDecision::Rejected {
            let human_rejected = p.review.human.decision == HumanDecision::Rejected
                && p.review.human.subject_hash.as_deref() == Some(hash.as_str());
            let gate = self.ask_for_approval(
                id,
                date,
                &p,
                "video",
                if human_rejected {
                    "你已退回修改，AI 已停下，不会自行改稿。请按退回意见编辑脚本并保存，再在项目页点「重新交给托管」重做与预审。"
                } else {
                    "成片需修改。请根据审核意见编辑并重新交给托管。"
                },
            )?;
            if human_rejected {
                // The gate was just created after the human had already
                // rejected: record the rejection flag immediately so neither
                // the mandate list nor the project panel says "等你审核".
                self.mark_mandate_gate_rejected(&p)?;
                return Ok(Some(read(&self.mandate_db()?, id)?));
            }
            return Ok(Some(gate));
        }
        if m.spec.approval != "auto" || ai.risk_level != "low" {
            let revision = p.content_revision()?;
            if m.video_approval != revision {
                return Ok(Some(self.ask_for_approval(
                    id,
                    date,
                    &p,
                    "video",
                    "请查看成片和预审意见，批准后将按方案自动投稿。",
                )?));
            }
            if p.review.human.decision != HumanDecision::Approved
                || p.review.human.subject_hash.as_ref() != Some(&hash)
            {
                self.check_execution(id, date)?;
                p = self.review_at_revision(
                    slug,
                    HumanDecision::Approved,
                    Some("托管成片审批人"),
                    None,
                    Some(&revision),
                )?;
                self.change_mandate(id, |m, _| {
                    m.video_approval = p.content_revision()?;
                    Ok(())
                })?;
            }
        }
        let current = self.checkpoint(id, date, "publish", slug)?;
        self.check_execution(id, date)?;
        self.publish_managed(&current, slug, &p.content_revision()?)
            .await?;
        self.complete_item(id, slug, true)?;
        Ok(None)
    }

    fn complete_item(&self, id: &str, slug: &str, sent: bool) -> Result<()> {
        self.change_mandate(id, |m, _| {
            let d = m.days.last_mut().unwrap();
            if !d.production_completed.iter().any(|s| s == slug) {
                d.production_completed.push(slug.into());
            }
            if sent && !d.published.iter().any(|s| s == slug) {
                d.published.push(slug.into());
            }
            m.checkpoint.clear();
            m.video_approval.clear();
            m.material_approval.clear();
            Ok(())
        })?;
        Ok(())
    }
}

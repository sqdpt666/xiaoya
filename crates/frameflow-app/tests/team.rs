//! Project crew: the director must derive work from real artifacts, and it
//! must never approve its own review or publish on the operator's behalf.
use frameflow_app::{AddAccountRequest, CreateProjectRequest, StudioService};
use frameflow_core::config::{AiProviderKind, AppConfig, TtsProviderKind};
use frameflow_core::error::FrameError;
use frameflow_core::models::HumanDecision;
use tempfile::TempDir;

fn test_config() -> AppConfig {
    let mut config = AppConfig::default();
    config.ai.provider = AiProviderKind::Builtin;
    config.tts.provider = TtsProviderKind::Silence;
    config.tts.min_scene_secs = 1.2;
    config.tts.trailing_silence_ms = 120;
    config.video.width = 360;
    config.video.height = 640;
    config.video.fps = 12;
    config.video.preset = "ultrafast".into();
    config.video.crf = 28;
    config.policy.min_video_secs = 4.0;
    config.policy.allow_remote_publish = false;
    config.publishers.douyin.enabled = false;
    config.jianying.enabled = false;
    config
}

fn open_workspace() -> (TempDir, StudioService) {
    let config = test_config();
    let dir = tempfile::tempdir().unwrap();
    config.save(&dir.path().join("config.toml")).unwrap();
    let service = StudioService::open(dir.path()).unwrap();
    (dir, service)
}

async fn bare_project(service: &StudioService) -> String {
    let account = service
        .add_account(AddAccountRequest {
            display_name: "测试抖音号".into(),
            external_id: None,
            account_id: Some("douyin-team".into()),
        })
        .unwrap();
    service
        .create_project(CreateProjectRequest {
            topic: "项目组测试主题".into(),
            slug: Some("team-test".into()),
            name: None,
            script: None,
            theme: None,
            width: None,
            height: None,
            fps: None,
            target_account_ids: vec![account.id],
            direction: None,
        })
        .await
        .unwrap();
    "team-test".into()
}

#[tokio::test]
async fn crew_is_derived_from_real_artifacts() {
    let (_dir, service) = open_workspace();
    let id = bare_project(&service).await;

    let first = service.project_team(&id).unwrap();
    let team = &first["team"];
    assert_eq!(team["members"].as_array().unwrap().len(), 6);
    assert_eq!(team["next_step"], "script");
    let writer = team["members"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["id"] == "writer")
        .unwrap();
    assert_eq!(writer["status"], "ready");
    assert!(!team["needs_confirmation"].as_bool().unwrap());

    // Letting the director write the script updates the writer's own record.
    let after = service.advance_team(&id).await.unwrap();
    let team = &after["team"];
    assert_eq!(team["next_step"], "produce");
    let writer = team["members"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["id"] == "writer")
        .unwrap();
    assert_eq!(writer["status"], "done");
    let handoffs = team["handoffs"].as_array().unwrap();
    assert_eq!(handoffs.len(), 1);
    assert_eq!(handoffs[0]["to"], "writer");
    assert!(service
        .advance_team_checked(&id, Some((first["revision"].as_str().unwrap(), "script")))
        .await
        .is_err());
    let mut saved = service.load_project(&id).unwrap();
    let revision = saved.content_revision().unwrap();
    saved.team.handoffs.clear();
    saved.team.updated_at = None;
    assert_eq!(saved.content_revision().unwrap(), revision);
    saved.topic.push_str("新内容");
    assert_ne!(saved.content_revision().unwrap(), revision);

    // Production includes the AI pre-review, so the crew stops at the human gate.
    let after = service.advance_team(&id).await.unwrap();
    assert_eq!(after["team"]["next_step"], "human_review");
    assert!(after["team"]["needs_confirmation"].as_bool().unwrap());
    let qa = after["team"]["members"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["id"] == "qa")
        .unwrap();
    assert_eq!(qa["status"], "done");

    // The director refuses to decide for the operator.
    let refused = service.advance_team(&id).await.unwrap_err();
    assert!(matches!(refused, FrameError::Conflict(_)));

    let project = service.load_project(&id).unwrap();
    assert_eq!(project.review.human.decision, HumanDecision::Pending);
    // Hand-offs survive a reload and stay in order.
    assert_eq!(project.team.handoffs.len(), 2);
    assert_eq!(project.team.handoffs[0].to, "writer");
    assert!(project.team.updated_at.is_some());
}

#[tokio::test]
async fn crew_never_marks_itself_done_without_a_human_decision() {
    let (_dir, service) = open_workspace();
    let id = bare_project(&service).await;
    for _ in 0..2 {
        service.advance_team(&id).await.unwrap();
    }
    let waiting = service.project_team(&id).unwrap();
    assert_eq!(waiting["team"]["next_step"], "human_review");
    let reviewer = waiting["team"]["members"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["id"] == "reviewer")
        .unwrap();
    assert!(reviewer["detail"].as_str().unwrap().contains("等你看片"));

    // A hand-off is bookkeeping, not content: the revision the operator saw
    // must still be valid after the crew wrote its log.
    let revision = service
        .load_project(&id)
        .unwrap()
        .content_revision()
        .unwrap();
    // A human rejection is reported as a revise step, not silently skipped.
    service
        .review_at_revision(
            &id,
            HumanDecision::Rejected,
            Some("验收人"),
            Some("改一下结尾"),
            Some(&revision),
        )
        .unwrap();
    let rejected = service.project_team(&id).unwrap();
    assert_eq!(rejected["team"]["next_step"], "revise");
    assert!(service.advance_team(&id).await.is_err());
}

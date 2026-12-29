//! Declarative agent-team orchestration: validation, binding, staged runs,
//! human gates and failure handling. Agents must never approve a review or
//! publish on the operator's behalf.
use frameflow_app::{AddAccountRequest, CreateProjectRequest, StudioService};
use frameflow_core::config::{AiProviderKind, AppConfig, TtsProviderKind};
use frameflow_core::error::FrameError;
use frameflow_core::models::HumanDecision;
use serde_json::{json, Value};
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
            account_id: Some("douyin-agents".into()),
        })
        .unwrap();
    service
        .create_project(CreateProjectRequest {
            topic: "智能体编排测试主题".into(),
            slug: Some("agents-test".into()),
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
    "agents-test".into()
}

fn standard_blueprint(service: &StudioService) -> Value {
    service.agent_teams_view().unwrap()["teams"]
        .as_array()
        .unwrap()
        .iter()
        .find(|team| team["id"] == "standard")
        .unwrap()
        .clone()
}

#[test]
fn builtin_teams_expose_agents_tasks_and_human_gates() {
    let (_dir, service) = open_workspace();
    let view = service.agent_teams_view().unwrap();
    let ids: Vec<&str> = view["teams"]
        .as_array()
        .unwrap()
        .iter()
        .map(|team| team["id"].as_str().unwrap())
        .collect();
    assert!(ids.contains(&"standard"));
    assert!(ids.contains(&"lean"));
    assert!(ids.contains(&"deep"));
    let actions = view["actions"].as_array().unwrap();
    assert!(actions.iter().any(|a| a["id"] == "render_video"));
    assert!(actions
        .iter()
        .any(|a| a["id"] == "human_review" && a["human_gate"] == true));
    assert!(actions
        .iter()
        .any(|a| a["id"] == "publish" && a["human_gate"] == true));
}

#[tokio::test]
async fn project_team_returns_hierarchy_dag_and_next_task() {
    let (_dir, service) = open_workspace();
    let id = bare_project(&service).await;
    let board = service.project_team(&id).unwrap();
    let team = &board["team"];
    assert_eq!(team["team_id"], "standard");
    assert_eq!(team["blueprint"]["pattern"], "hierarchical");
    assert_eq!(team["leader"]["id"], "director");
    assert_eq!(team["leader"]["role"], "leader");
    let agents = team["agents"].as_array().unwrap();
    assert_eq!(agents.len(), 6);
    assert!(agents
        .iter()
        .filter(|agent| agent["role"] == "specialist")
        .all(|agent| agent["reports_to"] == "director"));
    let tasks = team["tasks"].as_array().unwrap();
    assert_eq!(tasks.len(), 7);
    let script = tasks.iter().find(|task| task["id"] == "script").unwrap();
    assert_eq!(script["status"], "ready");
    assert_eq!(team["next_task"]["id"], "script");
    assert_eq!(team["next_task"]["agent"], "writer");
    // Legacy shape stays available for older clients and tests.
    assert_eq!(team["members"].as_array().unwrap().len(), 6);
    assert_eq!(team["next_step"], "script");
}

#[tokio::test]
async fn custom_teams_validate_persist_bind_and_delete() {
    let (_dir, service) = open_workspace();

    // A custom id is generated for new blueprints; built-ins stay immutable.
    let mut team = standard_blueprint(&service);
    team["id"] = json!("");
    team["name"] = json!("我的创作组");
    team["agents"][1]["name"] = json!("测试编剧");
    let saved = service.save_agent_team(team).unwrap();
    assert!(saved.id.starts_with("team-"));
    assert!(!saved.builtin);
    assert_eq!(service.agent_team(&saved.id).unwrap().name, "我的创作组");

    // Human gates cannot be downgraded to an automatic step.
    let mut bad = serde_json::to_value(&saved).unwrap();
    let review = bad["tasks"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|task| task["id"] == "human_review")
        .unwrap();
    review["mode"] = json!("auto");
    let err = service.save_agent_team(bad).unwrap_err();
    assert!(matches!(err, FrameError::Validation(_)));

    // Cycles are rejected.
    let mut cyclic = serde_json::to_value(&saved).unwrap();
    let script = cyclic["tasks"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|task| task["id"] == "script")
        .unwrap();
    script["depends_on"] = json!(["review"]);
    assert!(matches!(
        service.save_agent_team(cyclic).unwrap_err(),
        FrameError::Validation(_)
    ));

    // Built-in ids cannot be overwritten or deleted.
    let mut builtin = standard_blueprint(&service);
    builtin["name"] = json!("改名");
    assert!(matches!(
        service.save_agent_team(builtin).unwrap_err(),
        FrameError::Conflict(_)
    ));
    assert!(matches!(
        service.delete_agent_team("standard").unwrap_err(),
        FrameError::Conflict(_)
    ));

    // Binding never changes the content revision: team choice is bookkeeping.
    let account = service
        .add_account(AddAccountRequest {
            display_name: "绑定账号".into(),
            external_id: None,
            account_id: Some("douyin-bind".into()),
        })
        .unwrap();
    let project_id = "bind-test";
    service
        .create_project(CreateProjectRequest {
            topic: "绑定测试".into(),
            slug: Some(project_id.into()),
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
    let revision = service.load_project(project_id).unwrap().content_revision().unwrap();
    let bound = service.bind_project_team(project_id, &saved.id).unwrap();
    assert_eq!(bound["team"]["team_id"], saved.id);
    assert_eq!(
        bound["team"]["agents"][1]["name"],
        "测试编剧",
        "custom blueprint drives the board"
    );
    assert_eq!(
        service.load_project(project_id).unwrap().content_revision().unwrap(),
        revision
    );

    service.delete_agent_team(&saved.id).unwrap();
    assert!(matches!(
        service.agent_team(&saved.id).unwrap_err(),
        FrameError::NotFound(_)
    ));
    // A project bound to a deleted team falls back to the standard crew.
    let fallback = service.project_team(project_id).unwrap();
    assert_eq!(fallback["team"]["team_id"], "standard");
}

#[tokio::test]
async fn auto_orchestration_stops_at_human_gate_and_never_approves_or_publishes() {
    let (_dir, service) = open_workspace();
    let id = bare_project(&service).await;
    let board = service.project_team(&id).unwrap();
    let revision = board["revision"].as_str().unwrap().to_string();

    let run = service
        .prepare_team_run(&id, "auto", Some(&revision))
        .unwrap();
    assert_eq!(run.status, "running");
    assert!(service.team_activity(&id).is_some());
    let done = service
        .execute_team_run(&id, &run.id, "auto")
        .await
        .unwrap();
    assert_eq!(done.status, "waiting_human", "{}", done.summary);
    assert!(service.team_activity(&id).is_none());
    for task_id in ["script", "assets", "voice", "render", "review"] {
        let step = done
            .steps
            .iter()
            .find(|step| step.id == task_id)
            .unwrap_or_else(|| panic!("missing step {task_id}"));
        assert_eq!(step.status, "done", "{task_id}: {} / {}", step.summary, step.error);
    }
    // The run never executes human gates.
    let project = service.load_project(&id).unwrap();
    assert_eq!(project.review.human.decision, HumanDecision::Pending);
    assert!(project.review.ai.is_some());
    assert!(project.artifacts.package.is_some());
    assert!(service.list_publications(Some(&id)).unwrap().is_empty());

    let board = service.project_team(&id).unwrap();
    let tasks = board["team"]["tasks"].as_array().unwrap();
    let human = tasks
        .iter()
        .find(|task| task["id"] == "human_review")
        .unwrap();
    assert_eq!(human["status"], "waiting_human");
    assert_eq!(board["team"]["next_task"]["id"], "human_review");
    let publish = tasks.iter().find(|task| task["id"] == "publish").unwrap();
    assert_eq!(publish["status"], "pending");
    // Hand-offs are recorded for observability.
    let handoffs = board["team"]["handoffs"].as_array().unwrap();
    let targets: Vec<&str> = handoffs
        .iter()
        .map(|handoff| handoff["to"].as_str().unwrap())
        .collect();
    assert!(targets.contains(&"writer"));
    assert!(targets.contains(&"voice"));
    assert!(targets.contains(&"qa"));
    assert!(targets.contains(&"reviewer"));

    // A second prepare at the human gate is refused with guidance.
    let refused = service.prepare_team_run(&id, "auto", None).unwrap_err();
    assert!(
        matches!(refused, FrameError::Conflict(_)),
        "human gate must block automation"
    );
    assert!(service.team_activity(&id).is_none());

    // The operator approves manually; the publish step still stays human-only.
    let revision = board["revision"].as_str().unwrap().to_string();
    service
        .review_at_revision(
            &id,
            HumanDecision::Approved,
            Some("验收人"),
            Some("可以发布"),
            Some(&revision),
        )
        .unwrap();
    let board = service.project_team(&id).unwrap();
    let tasks = board["team"]["tasks"].as_array().unwrap();
    assert_eq!(
        tasks
            .iter()
            .find(|task| task["id"] == "human_review")
            .unwrap()["status"],
        "done"
    );
    let publish_task = tasks.iter().find(|task| task["id"] == "publish").unwrap();
    assert_eq!(publish_task["status"], "waiting_human");
    let refused = service.prepare_team_run(&id, "auto", None).unwrap_err();
    assert!(matches!(refused, FrameError::Conflict(_)));
    assert!(service.list_publications(Some(&id)).unwrap().is_empty());
}

#[tokio::test]
async fn confirm_mode_pauses_auto_and_step_mode_executes_it() {
    let (_dir, service) = open_workspace();
    let id = bare_project(&service).await;

    let mut team = standard_blueprint(&service);
    team["id"] = json!("");
    team["name"] = json!("确认模式组");
    let render = team["tasks"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|task| task["id"] == "render")
        .unwrap();
    render["mode"] = json!("confirm");
    let saved = service.save_agent_team(team).unwrap();
    service.bind_project_team(&id, &saved.id).unwrap();

    let run = service.prepare_team_run(&id, "auto", None).unwrap();
    let paused = service
        .execute_team_run(&id, &run.id, "auto")
        .await
        .unwrap();
    assert_eq!(paused.status, "waiting_confirm", "{}", paused.summary);
    assert!(paused.summary.contains("渲染与质检"));
    let project = service.load_project(&id).unwrap();
    assert!(project.artifacts.voice.is_some());
    assert!(project.artifacts.video.is_none(), "confirm task must not run");
    assert!(service.team_activity(&id).is_none());

    // The board shows the confirm task as the next actionable step.
    let board = service.project_team(&id).unwrap();
    let next = &board["team"]["next_task"];
    assert_eq!(next["id"], "render");
    assert_eq!(next["mode"], "confirm");
    assert_eq!(next["status"], "ready");

    // Step mode is the operator's explicit confirmation for this one task.
    let revision = board["revision"].as_str().unwrap().to_string();
    let step_run = service
        .prepare_team_run(&id, "step", Some(&revision))
        .unwrap();
    let stepped = service
        .execute_team_run(&id, &step_run.id, "step")
        .await
        .unwrap();
    assert_eq!(stepped.status, "ready", "{}", stepped.summary);
    assert!(stepped.summary.contains("渲染与质检"));
    let project = service.load_project(&id).unwrap();
    assert!(project.artifacts.video.is_some());

    // The previous run moved into history for replay/observability.
    let board = service.project_team(&id).unwrap();
    let history = board["team"]["history"].as_array().unwrap();
    assert!(history.iter().any(|saved| saved["id"] == run.id));

    // Continue automatically: review runs, then the human gate stops the run.
    let current = service
        .prepare_team_run(&id, "auto", board["revision"].as_str())
        .unwrap();
    let done = service
        .execute_team_run(&id, &current.id, "auto")
        .await
        .unwrap();
    assert_eq!(done.status, "waiting_human", "{}", done.summary);
}

#[tokio::test]
async fn failed_step_stops_without_retrying_and_can_be_retried_explicitly() {
    let (_dir, service) = open_workspace();
    let id = bare_project(&service).await;

    let mut team = standard_blueprint(&service);
    team["id"] = json!("");
    team["name"] = json!("缺少配音链路组");
    team["tasks"] = json!([
        {"id":"script","label":"写脚本","agent":"writer","action":"generate_script","mode":"auto","depends_on":[]},
        {"id":"render","label":"直接渲染","agent":"qa","action":"render_video","mode":"auto","depends_on":["script"]},
        {"id":"human_review","label":"人工审核","agent":"reviewer","action":"human_review","mode":"human","depends_on":["render"]},
        {"id":"publish","label":"发布","agent":"director","action":"publish","mode":"human","depends_on":["human_review"]}
    ]);
    let saved = service.save_agent_team(team).unwrap();
    service.bind_project_team(&id, &saved.id).unwrap();

    let run = service.prepare_team_run(&id, "auto", None).unwrap();
    let failed = service
        .execute_team_run(&id, &run.id, "auto")
        .await
        .unwrap();
    assert_eq!(failed.status, "failed");
    let render = failed
        .steps
        .iter()
        .find(|step| step.id == "render")
        .unwrap();
    assert_eq!(render.status, "failed");
    assert_eq!(render.attempts, 1, "a failing step must not be retried silently");
    assert!(!render.error.is_empty());
    assert!(!failed.error.is_empty());

    // The failure is visible and explicitly retryable, but nothing auto-resumes.
    let board = service.project_team(&id).unwrap();
    let next = &board["team"]["next_task"];
    assert_eq!(next["id"], "render");
    assert_eq!(next["status"], "blocked");
    assert_eq!(next["retryable"], true);
    assert!(service.team_activity(&id).is_none());

    // Starting a new run is an explicit retry action (still deterministic).
    let retry = service.prepare_team_run(&id, "step", None).unwrap();
    let retried = service
        .execute_team_run(&id, &retry.id, "step")
        .await
        .unwrap();
    assert_eq!(retried.status, "failed");
    let render = retried
        .steps
        .iter()
        .find(|step| step.id == "render")
        .unwrap();
    assert_eq!(render.attempts, 2);
}

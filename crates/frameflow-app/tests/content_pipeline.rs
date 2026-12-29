//! 统一「项目」抽象与内容策略契约测试。
//!
//! 视频与兴趣卡都以项目出现、都有固定的五步流程；差异只由各自的策略实现。
//! 测试使用临时工作区，不联网、不调用真实 CLI、不提交任何内容。
use frameflow_app::{AddAccountRequest, CreateProjectRequest, InterestCardLocal, StudioService};
use frameflow_core::config::{AiProviderKind, AppConfig, TtsProviderKind};
use frameflow_core::content::{ContentKind, PipelineStage, StageState};
use frameflow_core::error::FrameError;
use frameflow_core::models::{HumanDecision, PublishStatus, Visibility};
use serde_json::{json, Value};
use std::fs;
use std::path::Path;

fn config() -> AppConfig {
    let mut config = AppConfig::default();
    config.ai.provider = AiProviderKind::Builtin;
    config.tts.provider = TtsProviderKind::Silence;
    config.publishers.douyin.enabled = false;
    config.jianying.enabled = false;
    config.tikhub.api_key_env = "FRAMEFLOW_TEST_CONTENT_PIPELINE_NO_KEY".into();
    config
}

fn video_test_config() -> AppConfig {
    let mut config = config();
    config.tts.min_scene_secs = 1.2;
    config.tts.trailing_silence_ms = 120;
    config.video.width = 360;
    config.video.height = 640;
    config.video.fps = 12;
    config.video.preset = "ultrafast".into();
    config.video.crf = 28;
    config.policy.min_video_secs = 4.0;
    config
}

fn open_workspace() -> (tempfile::TempDir, StudioService) {
    let dir = tempfile::tempdir().unwrap();
    config().save(&dir.path().join("config.toml")).unwrap();
    let service = StudioService::open(dir.path()).unwrap();
    (dir, service)
}

async fn add_video(service: &StudioService) -> String {
    service
        .add_account(AddAccountRequest {
            display_name: "统一项目测试号".into(),
            external_id: None,
            account_id: Some("douyin-content-test".into()),
        })
        .unwrap();
    let project = service
        .create_project(CreateProjectRequest {
            topic: "统一项目测试选题".into(),
            slug: Some("unified-video".into()),
            name: Some("一个视频项目".into()),
            script: None,
            theme: None,
            width: None,
            height: None,
            fps: None,
            target_account_ids: vec!["douyin-content-test".into()],
            direction: None,
        })
        .await
        .unwrap();
    project.id
}

fn card(id: &str, name: &str) -> InterestCardLocal {
    InterestCardLocal {
        project_id: id.into(),
        name: name.into(),
        dir: format!("interest-cards/{id}"),
        url: None,
        pulled_at: "2026-12-24T00:00:00Z".into(),
        last_action: "pull".into(),
        preview_ready: None,
        last_result: None,
        last_action_at: None,
        verified_revision: None,
        precheck_revision: None,
        submitted_revision: None,
        submitted_at: None,
    }
}

fn write_registry(service: &StudioService, entries: &[InterestCardLocal]) {
    let path = service.root().join("data").join("interest-cards.json");
    fs::write(path, serde_json::to_string_pretty(entries).unwrap()).unwrap();
}

/// 创建一个最小本地兴趣卡工程并登记；返回当前版本哈希。
fn add_interest_card(service: &StudioService, id: &str, name: &str) -> String {
    let dir = service.root().join("interest-cards").join(id);
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::write(dir.join("package.json"), r#"{"name":"card-app"}"#).unwrap();
    fs::write(dir.join("src").join("index.js"), "console.log('card');\n").unwrap();
    write_registry(service, &[card(id, name)]);
    StudioService::interest_card_revision(&dir).unwrap()
}

fn full_workflow(service: &StudioService, kind: ContentKind, id: &str) -> Value {
    serde_json::to_value(service.content_workflow(kind, id).unwrap()).unwrap()
}

#[tokio::test]
async fn videos_and_interest_cards_are_both_projects_with_one_five_stage_pipeline() {
    let (_dir, service) = open_workspace();
    let video_id = add_video(&service).await;
    let card_id = "card-unified";
    add_interest_card(&service, card_id, "每日灵感签");

    let list = service.content_projects(None).unwrap();
    assert_eq!(list.kinds.len(), 3);
    assert_eq!(list.kinds[0].kind, ContentKind::Video);
    assert_eq!(list.kinds[1].kind, ContentKind::InterestCard);
    assert_eq!(list.kinds[2].kind, ContentKind::ImageText);
    for info in &list.kinds[..2] {
        assert_eq!(info.project_count, 1, "{} projects", info.label);
        let labels: Vec<_> = info.stages.iter().map(|stage| stage.stage).collect();
        assert_eq!(labels, PipelineStage::ORDER, "每个类型都使用同一固定流程");
        assert_eq!(
            info.stages
                .iter()
                .map(|stage| stage.label.as_str())
                .collect::<Vec<_>>(),
            ["热点分析与素材收集", "选题", "制作", "审核", "发布"]
        );
    }
    assert_eq!(list.projects.len(), 2);
    let video = list
        .projects
        .iter()
        .find(|p| p.kind == ContentKind::Video)
        .unwrap();
    assert_eq!(video.id, video_id);
    assert_eq!(video.kind_label, "视频");
    assert_eq!(video.current_stage, PipelineStage::Production);
    assert_eq!(video.current_substep.as_deref(), Some("3.1 台本制作"));
    assert_eq!(video.status, "草稿");
    assert_eq!(video.workbench, format!("#/projects/{video_id}"));
    let interest = list
        .projects
        .iter()
        .find(|p| p.kind == ContentKind::InterestCard)
        .unwrap();
    assert_eq!(interest.id, card_id);
    assert_eq!(interest.kind_label, "兴趣卡");
    assert_eq!(interest.current_stage, PipelineStage::Production);
    assert_eq!(interest.status, "制作中");
    assert_eq!(interest.workbench, format!("#/interest-cards/{card_id}"));
    assert!(interest.account_ids.is_empty());

    // 按类型过滤仍是同一个列表接口。
    let only_cards = service
        .content_projects(Some(ContentKind::InterestCard))
        .unwrap();
    assert_eq!(only_cards.projects.len(), 1);
    assert_eq!(only_cards.projects[0].kind, ContentKind::InterestCard);
    assert_eq!(only_cards.kinds.len(), 3, "类型统计仍返回全部类型");

    // 两个工作流结构一致：五个阶段 + 策略动作。
    let video_flow = full_workflow(&service, ContentKind::Video, &video_id);
    let stages = video_flow["stages"].as_array().unwrap();
    assert_eq!(stages.len(), 5);
    let states: Vec<_> = stages
        .iter()
        .map(|stage| stage["state"].as_str().unwrap())
        .collect();
    assert_eq!(states, ["done", "done", "current", "todo", "todo"]);
    // 视频「制作」拆成固定 6 个小步骤：3.1 台本制作 … 3.6 成片。
    let production = video_flow["stages"][2]["substeps"].as_array().unwrap();
    let production_steps: Vec<_> = production
        .iter()
        .map(|step| {
            (
                step["code"].as_str().unwrap(),
                step["label"].as_str().unwrap(),
                step["state"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        production_steps,
        vec![
            ("3.1", "台本制作", "current"),
            ("3.2", "配音", "todo"),
            ("3.3", "分镜", "todo"),
            ("3.4", "制作", "todo"),
            ("3.5", "检查", "todo"),
            ("3.6", "成片", "todo"),
        ]
    );
    assert_eq!(video_flow["project"]["current_substep"], "3.1 台本制作");
    assert_eq!(video_flow["project"]["kind"], "video");
    let action_ids: Vec<_> = video_flow["actions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|action| action["id"].as_str().unwrap())
        .collect();
    assert!(action_ids.contains(&"generate_script"));
    assert!(action_ids.contains(&"produce"));
    assert!(action_ids.contains(&"publish_preview"));
    let preview = video_flow["actions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["id"] == "publish_preview")
        .unwrap();
    assert_eq!(preview["enabled"], false);
    assert!(preview["reason"].as_str().unwrap().contains("审核"));

    let card_flow = full_workflow(&service, ContentKind::InterestCard, card_id);
    let stages = card_flow["stages"].as_array().unwrap();
    assert_eq!(stages.len(), 5);
    let states: Vec<_> = stages
        .iter()
        .map(|stage| stage["state"].as_str().unwrap())
        .collect();
    assert_eq!(states, ["done", "done", "current", "todo", "todo"]);
    assert_eq!(card_flow["project"]["kind"], "interest_card");
    assert!(card_flow["stages"][2]["substeps"].as_array().unwrap().is_empty());
    let submit = card_flow["actions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["id"] == "submit")
        .unwrap();
    assert_eq!(submit["requires_confirmation"], true);
    assert_eq!(submit["dangerous"], true);
    assert_eq!(card_flow["pipeline"].as_array().unwrap().len(), 5);
}

#[tokio::test]
async fn image_text_projects_share_pipeline_and_export_escaped_html_only_after_review() {
    let (_dir, service) = open_workspace();
    let created = service.content_action(ContentKind::ImageText,None,"create",json!({
        "id":"safe-post","title":"标题 <script>","body":"正文 & 细节\n第二段"
    })).await.unwrap();
    assert_eq!(created["id"],"safe-post");
    let workflow=service.content_workflow(ContentKind::ImageText,"safe-post").unwrap();
    assert_eq!(workflow.stages.len(),5);
    assert!(service.content_action(ContentKind::ImageText,Some("safe-post"),"export",json!({})).await.is_err());
    service.content_action(ContentKind::ImageText,Some("safe-post"),"review",json!({})).await.unwrap();
    service.content_action(ContentKind::ImageText,Some("safe-post"),"export",json!({})).await.unwrap();
    let exported=fs::read_to_string(service.root().join("image-text/exports/safe-post.html")).unwrap();
    assert!(exported.contains("&lt;script&gt;") && exported.contains("&amp;"),"{exported}");
    let listed=service.content_projects(Some(ContentKind::ImageText)).unwrap();
    assert_eq!(listed.projects.len(),1);
    assert_eq!(listed.projects[0].status,"已导出");
    assert!(service.content_action(ContentKind::ImageText,None,"create",json!({"id":"../bad","title":"x","body":"y"})).await.is_err());
}

#[tokio::test]
async fn interest_card_stages_follow_versioned_verify_precheck_submit_records() {
    let (_dir, service) = open_workspace();
    let id = "card-stages";
    let revision = add_interest_card(&service, id, "每日灵感签");

    let states = |service: &StudioService| -> Vec<String> {
        let workflow = full_workflow(service, ContentKind::InterestCard, id);
        workflow["stages"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["state"].as_str().unwrap().to_string())
            .collect()
    };
    assert_eq!(
        states(&service),
        ["done", "done", "current", "todo", "todo"]
    );

    let mut entry = service.interest_card_local().unwrap().pop().unwrap();
    entry.verified_revision = Some(revision.clone());
    write_registry(&service, &[entry.clone()]);
    assert_eq!(
        states(&service),
        ["done", "done", "done", "current", "todo"]
    );
    let workflow = full_workflow(&service, ContentKind::InterestCard, id);
    assert_eq!(workflow["project"]["status"], "校验通过，待预检");

    entry.precheck_revision = Some(revision.clone());
    write_registry(&service, &[entry.clone()]);
    assert_eq!(
        states(&service),
        ["done", "done", "done", "done", "current"]
    );
    let workflow = full_workflow(&service, ContentKind::InterestCard, id);
    assert_eq!(workflow["project"]["status"], "待提交送审");
    assert_eq!(workflow["project"]["current_stage"], "publish");

    entry.submitted_revision = Some(revision.clone());
    entry.submitted_at = Some("2026-12-24T02:00:00Z".into());
    entry.last_action = "submit".into();
    entry.last_result = Some(json!({"ok": true, "data": {"submitted": true}}));
    write_registry(&service, &[entry.clone()]);
    let workflow = full_workflow(&service, ContentKind::InterestCard, id);
    assert_eq!(
        workflow["stages"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["state"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["done", "done", "done", "done", "done"]
    );
    assert_eq!(workflow["project"]["status"], "已提交平台审核");
    assert_eq!(workflow["project"]["current_stage"], "publish");

    // 任何本地内容变化都会让校验、预检与提交结论失效。
    fs::write(
        service
            .root()
            .join("interest-cards/card-stages/src/index.js"),
        "console.log('changed');\n",
    )
    .unwrap();
    let workflow = full_workflow(&service, ContentKind::InterestCard, id);
    assert_eq!(
        workflow["stages"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["state"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["done", "done", "current", "todo", "todo"]
    );
    assert_eq!(workflow["project"]["status"], "制作中");
}

#[tokio::test]
async fn failed_precheck_or_submit_marks_the_stage_blocked() {
    let (_dir, service) = open_workspace();
    let id = "card-blocked";
    let revision = add_interest_card(&service, id, "每日灵感签");
    let mut entry = service.interest_card_local().unwrap().pop().unwrap();
    entry.verified_revision = Some(revision);
    entry.last_action = "precheck".into();
    entry.last_result =
        Some(json!({"ok": false, "error": {"code": "PRECHECK_FAILED", "message": "封面缺失"}}));
    write_registry(&service, &[entry]);
    let workflow = full_workflow(&service, ContentKind::InterestCard, id);
    let states: Vec<_> = workflow["stages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["state"].as_str().unwrap())
        .collect();
    assert_eq!(states[3], "blocked");
    assert!(workflow["stages"][3]["summary"]
        .as_str()
        .unwrap()
        .contains("封面缺失"));
    assert_eq!(workflow["project"]["status"], "预检未通过");
}

#[tokio::test]
async fn strategy_actions_dispatch_and_confirmation_gates_stay_enforced() {
    let (_dir, service) = open_workspace();
    let video_id = add_video(&service).await;
    let card_id = "card-action-test";
    add_interest_card(&service, card_id, "每日灵感签");

    // 泛化动作入口把视频动作交给 VideoStrategy：用内置脚本生成验证分派。
    let generated = service
        .content_action(
            ContentKind::Video,
            Some(&video_id),
            "generate_script",
            json!({}),
        )
        .await
        .unwrap();
    assert!(
        generated.get("script").is_some() || generated.get("title").is_some(),
        "{generated}"
    );
    let workflow = full_workflow(&service, ContentKind::Video, &video_id);
    assert!(workflow["stages"][2]["summary"]
        .as_str()
        .unwrap()
        .contains("脚本已就绪"));
    let production = workflow["stages"][2]["substeps"].as_array().unwrap();
    assert_eq!(production[0]["state"], "done");
    assert_eq!(production[1]["state"], "current");
    assert_eq!(workflow["project"]["current_substep"], "3.2 配音");

    let unknown = service
        .content_action(
            ContentKind::Video,
            Some(&video_id),
            "not-a-real-action",
            json!({}),
        )
        .await
        .unwrap_err();
    assert!(matches!(unknown, FrameError::Validation(_)), "{unknown}");
    assert!(
        unknown
            .to_string()
            .contains("generate_script|produce|review_ai")
            || unknown.to_string().contains("生成脚本")
            || unknown.to_string().contains("可用")
    );

    // 兴趣卡策略：缺少项目 ID 时在打开任何 CLI 之前拒绝。
    let missing = service
        .content_action(ContentKind::InterestCard, None, "verify", json!({}))
        .await
        .unwrap_err();
    assert!(matches!(missing, FrameError::Validation(_)), "{missing}");

    // 提交与新建的确认闸门经过策略后仍然生效（不会调用真实 CLI）。
    let submit = service
        .content_action(
            ContentKind::InterestCard,
            Some(card_id),
            "submit",
            json!({}),
        )
        .await
        .unwrap_err();
    assert!(
        matches!(submit, FrameError::PermissionDenied(_)),
        "{submit}"
    );
    let create = service
        .content_action(
            ContentKind::InterestCard,
            None,
            "create",
            json!({"name": "新卡"}),
        )
        .await
        .unwrap_err();
    assert!(
        matches!(create, FrameError::PermissionDenied(_)),
        "{create}"
    );

    // 统一入口传入未知 kind 时，由桥接层解析报错；这里验证策略动作名的大小写不做魔法兼容。
    let bogus = service
        .content_action(ContentKind::InterestCard, Some(card_id), "Login", json!({}))
        .await
        .unwrap_err();
    assert!(matches!(bogus, FrameError::Validation(_)), "{bogus}");
}

#[test]
fn missing_projects_are_reported_per_strategy() {
    let (_dir, service) = open_workspace();
    let video = service
        .content_workflow(ContentKind::Video, "does-not-exist")
        .unwrap_err();
    assert!(matches!(video, FrameError::NotFound(_)), "{video}");
    let card = service
        .content_workflow(ContentKind::InterestCard, "does-not-exist")
        .unwrap_err();
    assert!(matches!(card, FrameError::NotFound(_)), "{card}");
}

#[tokio::test]
async fn video_workflow_follows_real_production_review_and_publication_records() {
    let dir = tempfile::tempdir().unwrap();
    video_test_config()
        .save(&dir.path().join("config.toml"))
        .unwrap();
    let service = StudioService::open(dir.path()).unwrap();
    service
        .add_account(AddAccountRequest {
            display_name: "视频策略测试号".into(),
            external_id: None,
            account_id: Some("video-strategy-test".into()),
        })
        .unwrap();
    service
        .create_sample_project(Some("demo"), None)
        .await
        .unwrap();
    let report = service.produce_project("demo", false).await.unwrap();
    assert!(report.qa_passed, "sample production must pass QA");
    assert!(
        report.ai_review_ok,
        "production must generate the AI pre-review"
    );

    let states = |service: &StudioService| -> Vec<String> {
        let workflow = full_workflow(service, ContentKind::Video, "demo");
        workflow["stages"]
            .as_array()
            .unwrap()
            .iter()
            .map(|stage| stage["state"].as_str().unwrap().to_string())
            .collect()
    };
    let action = |service: &StudioService, id: &str| -> Value {
        full_workflow(service, ContentKind::Video, "demo")["actions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|action| action["id"] == id)
            .cloned()
            .unwrap()
    };
    let step_states = |service: &StudioService, stage: usize| -> Vec<String> {
        full_workflow(service, ContentKind::Video, "demo")["stages"][stage]["substeps"]
            .as_array()
            .unwrap()
            .iter()
            .map(|step| step["state"].as_str().unwrap().to_string())
            .collect()
    };

    // 制作完成 + 内置 AI 预审：制作阶段 Done，审核阶段 Current（等人）。
    assert_eq!(
        states(&service),
        ["done", "done", "done", "current", "todo"]
    );
    // 台本 → 配音 → 分镜 → 制作 → 检查 → 成片 全部完成，AI 预审已完成，等人工审核。
    assert_eq!(
        step_states(&service, 2),
        ["done", "done", "done", "done", "done", "done"]
    );
    assert_eq!(step_states(&service, 3), ["done", "current"]);
    assert_eq!(step_states(&service, 4), ["todo", "todo"]);
    let workflow = full_workflow(&service, ContentKind::Video, "demo");
    assert_eq!(workflow["project"]["current_substep"], "4.2 人工审核");
    assert_eq!(workflow["project"]["status"], "待人工审核");
    assert_eq!(workflow["project"]["current_stage"], "review");
    assert_eq!(
        workflow["stages"][3]["summary"],
        "AI 预审已完成，等待人工审核"
    );
    assert_eq!(action(&service, "review_ai")["enabled"], true);
    assert_eq!(action(&service, "publish_preview")["enabled"], false);
    assert!(action(&service, "publish_preview")["reason"]
        .as_str()
        .unwrap()
        .contains("审核"));

    // 人工通过：审核 Done，发布 Current；发布预览动作开放。
    let approved = service
        .submit_human_review(
            "demo",
            HumanDecision::Approved,
            Some("测试审核人"),
            Some("已核对 AI 预审"),
        )
        .unwrap();
    assert_eq!(approved.review.human.decision, HumanDecision::Approved);
    assert_eq!(
        states(&service),
        ["done", "done", "done", "done", "current"]
    );
    let workflow = full_workflow(&service, ContentKind::Video, "demo");
    assert_eq!(workflow["project"]["status"], "待发布");
    assert_eq!(workflow["project"]["current_stage"], "publish");
    assert_eq!(workflow["project"]["current_substep"], "5.1 发布预览");
    assert_eq!(step_states(&service, 3), ["done", "done"]);
    assert_eq!(step_states(&service, 4), ["current", "todo"]);
    assert_eq!(action(&service, "publish_preview")["enabled"], true);

    // 发布预审（尚未提交）仍然是发布 Current，不能误报为已完成。
    let previews = service
        .prepare_project_publications("demo", Visibility::Private)
        .await
        .unwrap();
    assert_eq!(previews.len(), 1);
    assert_eq!(
        states(&service),
        ["done", "done", "done", "done", "current"]
    );
    assert_eq!(
        full_workflow(&service, ContentKind::Video, "demo")["project"]["status"],
        "待发布"
    );
    assert_eq!(step_states(&service, 4), ["done", "current"]);
    assert_eq!(
        full_workflow(&service, ContentKind::Video, "demo")["project"]["current_substep"],
        "5.2 逐账号提交"
    );

    // 平台提交记录写入后（只改测试库中的发布记录模拟），五步才全部 Done。
    let mut publication = previews[0].clone();
    publication.status = PublishStatus::Submitted;
    publication.updated_at = "2026-12-24T03:00:00Z".into();
    service.store().update_publication(&publication).unwrap();
    let workflow = full_workflow(&service, ContentKind::Video, "demo");
    let states_now: Vec<_> = workflow["stages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|stage| stage["state"].as_str().unwrap())
        .collect();
    assert_eq!(states_now, ["done", "done", "done", "done", "done"]);
    assert_eq!(
        step_states(&service, 2),
        ["done", "done", "done", "done", "done", "done"]
    );
    assert_eq!(step_states(&service, 3), ["done", "done"]);
    assert_eq!(step_states(&service, 4), ["done", "done"]);
    assert!(workflow["project"].get("current_substep").is_none());
    assert_eq!(workflow["project"]["status"], "已提交 1 个账号");
    assert_eq!(workflow["project"]["current_stage"], "publish");

    // 结果未知时发布阶段 Blocked，不假装完成。
    publication.status = PublishStatus::OutcomeUnknown;
    service.store().update_publication(&publication).unwrap();
    let workflow = full_workflow(&service, ContentKind::Video, "demo");
    assert_eq!(workflow["stages"][4]["state"], "blocked");
    assert_eq!(workflow["stages"][4]["substeps"][1]["state"], "blocked");
    assert_eq!(workflow["project"]["current_substep"], "5.2 逐账号提交");
    assert_eq!(workflow["project"]["status"], "提交结果待核对");
}

#[tokio::test]
async fn failed_qa_blocks_check_and_keeps_package_substep_pending() {
    let dir = tempfile::tempdir().unwrap();
    let mut cfg = video_test_config();
    cfg.policy.min_video_secs = 9999.0;
    cfg.save(&dir.path().join("config.toml")).unwrap();
    let service = StudioService::open(dir.path()).unwrap();
    service
        .add_account(AddAccountRequest {
            display_name: "QA 小步骤测试号".into(),
            external_id: None,
            account_id: Some("qa-substep-test".into()),
        })
        .unwrap();
    service
        .create_sample_project(Some("demo"), None)
        .await
        .unwrap();
    let report = service.produce_project("demo", false).await.unwrap();
    assert!(!report.qa_passed, "成片时长低于策略下限时应失败");
    let workflow = full_workflow(&service, ContentKind::Video, "demo");
    let production = workflow["stages"][2]["substeps"].as_array().unwrap();
    let states: Vec<_> = production
        .iter()
        .map(|step| step["state"].as_str().unwrap())
        .collect();
    assert_eq!(states, ["done", "done", "done", "done", "blocked", "todo"]);
    assert_eq!(production[4]["code"], "3.5");
    assert_eq!(production[4]["label"], "检查");
    assert_eq!(production[5]["code"], "3.6");
    assert_eq!(production[5]["label"], "成片");
    assert_eq!(
        workflow["project"]["current_substep"],
        "3.5 检查"
    );
}

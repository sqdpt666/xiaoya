//! Human rejection → explicit AI rewrite of the rejected script.
//!
//! Covers the promises made by the rework panel: the rewrite only runs after a
//! current human rejection, uses the operator's feedback plus the previous
//! script, clears stale artifacts/review, and leaves the next human decision
//! (and any publish) to the operator.
use frameflow_app::{AddAccountRequest, StudioService};
use frameflow_core::config::{AiProviderKind, AppConfig, TtsProviderKind};
use frameflow_core::error::FrameError;
use frameflow_core::models::{HumanDecision, Script};
use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;
use tokio::sync::mpsc;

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

/// Minimal OpenAI-compatible endpoint. It records the chat messages and
/// answers with the provided script JSON, never touching the network.
async fn script_endpoint(answer: Script) -> (String, mpsc::UnboundedReceiver<Value>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let (tx, rx) = mpsc::unbounded_channel();
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let mut reader = BufReader::new(stream);
            let mut line = String::new();
            reader.read_line(&mut line).await.unwrap();
            let path = line.split_whitespace().nth(1).unwrap().to_owned();
            let mut len = 0usize;
            loop {
                line.clear();
                reader.read_line(&mut line).await.unwrap();
                if line.trim().is_empty() {
                    break;
                }
                if let Some(size) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    len = size.trim().parse().unwrap();
                }
            }
            if path != "/v1/chat/completions" {
                let out = "{}";
                let response = format!(
                    "HTTP/1.1 404 Not Found\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{out}",
                    out.len()
                );
                reader
                    .get_mut()
                    .write_all(response.as_bytes())
                    .await
                    .unwrap();
                continue;
            }
            let mut body = vec![0; len];
            reader.read_exact(&mut body).await.unwrap();
            let request: Value = serde_json::from_slice(&body).unwrap();
            tx.send(request).unwrap();
            let reply = json!({"choices":[{"message":{"content": serde_json::to_string(&answer).unwrap()}}]});
            let out = reply.to_string();
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{out}",
                out.len()
            );
            reader
                .get_mut()
                .write_all(response.as_bytes())
                .await
                .unwrap();
        }
    });
    (url, rx)
}

#[tokio::test]
async fn rejected_cut_is_rewritten_from_feedback_and_previous_script_then_waits_for_human() {
    let config = test_config();
    let dir = tempfile::tempdir().unwrap();
    config.save(&dir.path().join("config.toml")).unwrap();
    let service = StudioService::open(dir.path()).unwrap();
    service
        .add_account(AddAccountRequest {
            display_name: "测试抖音号".into(),
            external_id: None,
            account_id: Some("douyin-test".into()),
        })
        .unwrap();
    service
        .create_sample_project(Some("demo"), None)
        .await
        .unwrap();
    let report = service.produce_project("demo", false).await.unwrap();
    assert!(report.qa_passed && report.ai_review_ok, "{report:?}");
    let original = report.project.script.clone().unwrap();

    // A fresh, still-unreviewed cut cannot be AI-rewritten as if it was rejected.
    let not_rejected = service
        .rewrite_rejected_script("demo", None, None)
        .await
        .unwrap_err();
    assert!(
        matches!(not_rejected, FrameError::Conflict(_)),
        "{not_rejected:?}"
    );

    const NOTE: &str = "1. 配音太机械，口播要更像在和人说话\n2. 画面太像 PPT，开头三秒要更直接";
    let rejected = service
        .submit_human_review("demo", HumanDecision::Rejected, Some("审核人"), Some(NOTE))
        .unwrap();
    assert_eq!(rejected.review.human.decision, HumanDecision::Rejected);
    assert_eq!(
        rejected
            .review
            .last_rejection
            .as_ref()
            .and_then(|item| item.note.as_deref()),
        Some(NOTE)
    );
    // Recording the human decision is itself a new project revision.
    let rejected_revision = rejected.content_revision().unwrap();

    // The built-in offline outline generator cannot interpret feedback, and
    // says so without consuming or changing anything.
    let builtin = service
        .rewrite_rejected_script("demo", Some(&rejected_revision), None)
        .await
        .unwrap_err();
    assert!(matches!(builtin, FrameError::Capability(_)), "{builtin:?}");
    assert!(builtin.to_string().contains("内置离线提纲"), "{builtin}");
    assert_eq!(
        service.load_project("demo").unwrap().review.human.decision,
        HumanDecision::Rejected
    );

    // Switch the same workspace to a loopback OpenAI-compatible model.
    let mut rewritten_script = original.clone();
    rewritten_script.title = "改写后的口播".into();
    rewritten_script.scenes[0].narration =
        "先说结论：视频生产线不是换个更聪明的模型，而是把每一步留下来。".into();
    let (url, mut calls) = script_endpoint(rewritten_script.clone()).await;
    const KEY: &str = "FRAMEFLOW_TEST_REWORK_LOOPBACK_KEY";
    std::env::set_var(KEY, "mock-rework-token");
    let mut online = test_config();
    online.ai.provider = AiProviderKind::OpenAi;
    online.ai.base_url = format!("{url}/v1");
    online.ai.model = "mock-rewriter".into();
    online.ai.api_key_env = KEY.into();
    online.ai.timeout_secs = 10;
    online.save(&dir.path().join("config.toml")).unwrap();
    let service = StudioService::open(dir.path()).unwrap();

    // A stale revision is refused before any paid call.
    let stale = service
        .rewrite_rejected_script("demo", Some("stale-revision"), None)
        .await
        .unwrap_err();
    assert!(matches!(stale, FrameError::Conflict(_)), "{stale:?}");
    assert!(
        calls.try_recv().is_err(),
        "stale revision must not call the model"
    );

    let project = service
        .rewrite_rejected_script("demo", Some(&rejected_revision), None)
        .await
        .unwrap();
    std::env::remove_var(KEY);
    let request = calls.try_recv().expect("the model was called once");
    let system = request["messages"][0]["content"].as_str().unwrap();
    let user = request["messages"][1]["content"].as_str().unwrap();
    assert!(system.contains("按人工退回意见改写"), "{system}");
    assert!(
        system.contains(NOTE),
        "the human feedback was not sent: {system}"
    );
    assert!(user.contains("上一版脚本"), "{user}");
    assert!(
        user.contains(&original.title),
        "the previous script was not sent: {user}"
    );
    assert!(
        !user.contains("mock-rework-token"),
        "credentials must never appear in a prompt"
    );

    // The rewritten content is saved, but it is not produced, approved or
    // published automatically: all downstream state is invalidated.
    let script = project.script.clone().unwrap();
    assert_eq!(script.title, rewritten_script.title);
    assert_ne!(script.narration(), original.narration());
    assert!(project.artifacts.video.is_none());
    assert!(project.artifacts.package.is_none());
    assert!(project.qa.is_none());
    assert!(project.review.ai.is_none());
    assert_eq!(project.review.human.decision, HumanDecision::Pending);
    assert_eq!(
        project
            .review
            .last_rejection
            .as_ref()
            .and_then(|item| item.note.as_deref()),
        Some(NOTE),
        "the feedback history survives the rewrite it caused"
    );
    assert!(service.list_publications(None).unwrap().is_empty());

    // Once the rewrite happened the project is no longer in a rejected state;
    // a second rewrite cannot be triggered by a double click.
    let again = service
        .rewrite_rejected_script("demo", None, None)
        .await
        .unwrap_err();
    assert!(matches!(again, FrameError::Conflict(_)), "{again:?}");
}

#[tokio::test]
async fn rejection_without_feedback_asks_for_a_note_before_calling_ai() {
    let config = test_config();
    let dir = tempfile::tempdir().unwrap();
    config.save(&dir.path().join("config.toml")).unwrap();
    let service = StudioService::open(dir.path()).unwrap();
    service
        .add_account(AddAccountRequest {
            display_name: "测试抖音号".into(),
            external_id: None,
            account_id: Some("douyin-test".into()),
        })
        .unwrap();
    service
        .create_sample_project(Some("demo"), None)
        .await
        .unwrap();
    service.produce_project("demo", false).await.unwrap();
    service
        .submit_human_review("demo", HumanDecision::Rejected, Some("审核人"), None)
        .unwrap();
    let err = service
        .rewrite_rejected_script("demo", None, None)
        .await
        .unwrap_err();
    assert!(matches!(err, FrameError::Validation(_)), "{err:?}");
    assert!(err.to_string().contains("没有填写修改要求"), "{err}");
    // An operator-supplied note in the rework dialog is accepted instead.
    let mut online = test_config();
    online.ai.provider = AiProviderKind::Builtin;
    online.save(&dir.path().join("config.toml")).unwrap();
    let err = service
        .rewrite_rejected_script("demo", None, Some("开头更直接一点"))
        .await
        .unwrap_err();
    assert!(matches!(err, FrameError::Capability(_)), "{err:?}");
}

#[tokio::test]
async fn brand_only_logo_feedback_rerenders_without_rewriting_script_or_calling_model() {
    // Mirrors the real operator note: “你的视频页面的LOGO都不是最新的小芽”.
    // Brand chrome is owned by the renderer; the fix is a fresh render, not
    // asking a model to make the presenter say “LOGO 已换新”.
    let config = test_config();
    let dir = tempfile::tempdir().unwrap();
    config.save(&dir.path().join("config.toml")).unwrap();
    let service = StudioService::open(dir.path()).unwrap();
    service
        .add_account(AddAccountRequest {
            display_name: "测试抖音号".into(),
            external_id: None,
            account_id: Some("douyin-test".into()),
        })
        .unwrap();
    service
        .create_sample_project(Some("demo"), None)
        .await
        .unwrap();
    let report = service.produce_project("demo", false).await.unwrap();
    assert!(report.qa_passed && report.ai_review_ok, "{report:?}");
    let script_before = report.project.script.clone().unwrap();
    let rejected = service
        .submit_human_review(
            "demo",
            HumanDecision::Rejected,
            Some("审核人"),
            Some("你的视频页面的LOGO都不是最新的小芽"),
        )
        .unwrap();
    let revision = rejected.content_revision().unwrap();

    // Builtin/offline still succeeds: this route does not call a language model.
    let project = service
        .rewrite_rejected_script("demo", Some(&revision), None)
        .await
        .unwrap();
    assert_eq!(project.script.as_ref().unwrap(), &script_before, "brand-only feedback must not rewrite the script or write the logo into narration");
    assert!(project.artifacts.video.is_none());
    assert!(project.artifacts.package.is_none());
    assert!(project.qa.is_none());
    assert!(project.review.ai.is_none());
    assert_eq!(project.review.human.decision, HumanDecision::Pending);
    assert_eq!(
        project.review.last_rejection.as_ref().and_then(|item| item.note.as_deref()),
        Some("你的视频页面的LOGO都不是最新的小芽")
    );
    let conn = rusqlite::Connection::open(dir.path().join("data/frameflow.db")).unwrap();
    let actions: Vec<String> = conn
        .prepare("select action from audit_events where entity_id = 'demo' order by id")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<std::result::Result<_, _>>()
        .unwrap();
    assert!(actions.iter().any(|a| a == "review.feedback_routed"), "{actions:?}");
    assert!(actions.iter().any(|a| a == "script.rework_visual_only"), "{actions:?}");
    assert!(!actions.iter().any(|a| a == "script.rewritten_from_rejection"), "{actions:?}");
    // Re-rendering the unchanged script works and produces fresh artifacts
    // without a second human decision or any automatic approval.
    let produced = service.produce_project("demo", true).await.unwrap();
    assert!(produced.qa_passed && produced.ai_review_ok, "{produced:?}");
    assert_eq!(produced.project.script.as_ref().unwrap(), &script_before);
    assert_eq!(produced.project.review.human.decision, HumanDecision::Pending);
    assert!(service.list_publications(None).unwrap().is_empty());
}

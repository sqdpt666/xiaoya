//! Isolated work orders. Only the local publisher fixture may receive a submission.
use chrono::{Days, Local};
use frameflow_app::{mandates::Mandate, AddAccountRequest, KnowledgeWriteRequest, StudioService};
use frameflow_core::config::{AiProviderKind, AppConfig, TtsProviderKind};
use frameflow_core::models::{AssetScope, HumanDecision, Stage};
use serde_json::{json, Value};
use tempfile::TempDir;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;
use tokio::sync::mpsc;

const A: &str = "douyin-a";
const B: &str = "douyin-b";

fn config() -> AppConfig {
    let mut cfg = AppConfig::default();
    cfg.ai.provider = AiProviderKind::Builtin;
    cfg.tts.provider = TtsProviderKind::Silence;
    cfg.policy.allow_remote_publish = false;
    cfg.publishers.douyin.enabled = false;
    cfg.publishers.external.enabled = false;
    cfg.jianying.enabled = false;
    cfg.tikhub.api_key_env = "FRAMEFLOW_TEST_MANDATE_UNCONFIGURED".into();
    cfg.tikhub.base_url = "http://127.0.0.1:1".into();
    cfg
}

fn workspace(cfg: AppConfig) -> (TempDir, StudioService) {
    let dir = tempfile::tempdir().unwrap();
    cfg.save(&dir.path().join("config.toml")).unwrap();
    let studio = StudioService::open(dir.path()).unwrap();
    for id in [A, B] {
        studio
            .add_account(AddAccountRequest {
                account_id: Some(id.into()),
                display_name: id.into(),
                external_id: None,
            })
            .unwrap();
    }
    (dir, studio)
}

fn goal(account: &str) -> Value {
    json!({
        "goal": "给摄影入门账号涨粉", "brief": "手机摄影", "account_id": account,
        "deadline": Local::now().date_naive() + Days::new(6), "daily_cap": 1,
        "metric": "followers", "baseline": 100, "target": 70, "recent_daily": 2
    })
}

fn managed_config() -> AppConfig {
    let mut cfg = config();
    cfg.video.width = 360;
    cfg.video.height = 640;
    cfg.video.fps = 12;
    cfg.video.preset = "ultrafast".into();
    cfg.tts.min_scene_secs = 1.2;
    cfg.policy.min_video_secs = 4.0;
    cfg
}

async fn start_managed(s: &StudioService, mode: &str, sync: bool) -> Mandate {
    let mut data = goal(A);
    data["approval"] = json!(mode);
    data["track_own"] = json!(sync);
    let m = s.evaluate_mandate(data).await.unwrap();
    assert!(m.spec.auto_produce);
    assert!(s
        .mandate_action(&m.id, "confirm", json!({"revision":1,"confirmed":true}))
        .is_err());
    s.mandate_action(
        &m.id,
        "confirm",
        json!({"revision":1,"confirmed":true,"authorize_publish":true}),
    )
    .unwrap();
    s.run_mandate(&m.id).await.unwrap()
}

fn decision(m: &Mandate) -> Value {
    let g = m.gate.as_ref().unwrap();
    json!({"kind":g.kind,"revision":g.revision,"confirmed":true,"project_id":g.project_id})
}

#[tokio::test]
async fn managed_approvals_bind_to_content_and_resume_without_remaking_video() {
    let (dir, s) = workspace(managed_config());
    let m = start_managed(&s, "full", false).await;
    let mut approval = decision(&m);
    assert_eq!(approval["kind"], "materials");
    let id = m.current_project.clone();
    let p = s.load_project(&id).unwrap();
    assert!(p.artifacts.video.is_none());
    let mut script = p.script.unwrap();
    script.scenes[0].narration.push_str("这一幕需要重新审核。");
    let edited = s.update_script(&id, script).unwrap();
    assert!(s
        .mandate_action(&m.id, "approve", approval.clone())
        .is_err());
    approval["revision"] = json!(edited.content_revision().unwrap());
    s.mandate_action(&m.id, "revise", approval).unwrap();
    let again = s.run_mandate(&m.id).await.unwrap();
    s.mandate_action(&m.id, "approve", decision(&again))
        .unwrap();
    let video = s.run_mandate(&m.id).await.unwrap();
    assert_eq!(decision(&video)["kind"], "video");
    s.mandate_action(&m.id, "approve", decision(&video))
        .unwrap();
    let blocked = s.run_mandate(&m.id).await.unwrap();
    assert_eq!(blocked.status, "paused", "{:?}", blocked.gate);
    assert!(blocked.error.contains("真实发布"), "{}", blocked.error);
    let before = s.load_project(&id).unwrap().content_revision().unwrap();
    drop(s);
    let s = StudioService::open(dir.path()).unwrap();
    assert!(s.mandate_action(&m.id, "resume", json!({})).is_err());
    s.mandate_action(&m.id, "resume", json!({"retry":true}))
        .unwrap();
    let retry = s.run_mandate(&m.id).await.unwrap();
    assert_eq!(retry.checkpoint, "publish");
    assert_eq!(
        s.load_project(&id).unwrap().content_revision().unwrap(),
        before
    );
    assert_eq!(s.list_projects().unwrap().len(), 1);
    assert!(s.list_publications(None).unwrap().is_empty());
}

#[tokio::test]
async fn managed_account_sync_failure_blocks_before_paid_steps() {
    let (_dir, s) = workspace(config());
    let m = start_managed(&s, "auto", true).await;
    assert_eq!(m.status, "paused");
    assert_eq!(m.checkpoint, "sync");
    s.tick_mandates().await.unwrap();
    assert!(s.list_projects().unwrap().is_empty());
}

#[tokio::test]
async fn managed_submission_uses_isolated_bridge_once() {
    assert_bridge_once(false).await;
}

#[tokio::test]
async fn managed_lost_receipt_stops_replay() {
    assert_bridge_once(true).await;
}

async fn assert_bridge_once(lost: bool) {
    let dir = tempfile::tempdir().unwrap();
    let bridge = dir.path().join("publish.cjs");
    let log = dir.path().join("calls.txt");
    std::fs::write(&bridge, "const fs=require('fs');const p=JSON.parse(fs.readFileSync(process.argv[2],'utf8'));fs.appendFileSync(process.argv[3],p.visibility+'\\n');console.log(JSON.stringify({status:'submitted',remote_id:'local-fixture'}));").unwrap();
    if lost {
        std::fs::write(&bridge,"const fs=require('fs');const p=JSON.parse(fs.readFileSync(process.argv[2],'utf8'));fs.appendFileSync(process.argv[3],p.visibility+'\\n');console.log(JSON.stringify({status:'unknown'}));").unwrap();
    }
    let mut cfg = managed_config();
    cfg.policy.allow_remote_publish = true;
    cfg.publishers.external.accounts = vec![frameflow_core::config::ExternalAccountBridge {
        account_id: A.into(),
        display_name: Some(A.into()),
        program: Some("node".into()),
        args: vec![
            bridge.display().to_string(),
            "{payload_file}".into(),
            log.display().to_string(),
        ],
        timeout_secs: Some(10),
    }];
    cfg.save(&dir.path().join("config.toml")).unwrap();
    let s = StudioService::open(dir.path()).unwrap();
    let m = start_managed(&s, "video", false).await;
    assert!(!log.exists());
    s.mandate_action(&m.id, "approve", decision(&m)).unwrap();
    let result = s.run_mandate(&m.id).await.unwrap();
    if lost {
        assert_eq!(result.status, "paused");
        assert_eq!(
            s.list_publications(None).unwrap()[0].status,
            frameflow_core::models::PublishStatus::OutcomeUnknown
        );
        s.mandate_action(&m.id, "resume", json!({"retry":true}))
            .unwrap();
    } else {
        assert!(result.days[0].finished, "{:?}", result.gate);
    }
    s.run_mandate(&m.id).await.unwrap();
    s.tick_mandates().await.unwrap();
    assert_eq!(std::fs::read_to_string(log).unwrap(), "private\n");
    assert_eq!(s.list_publications(None).unwrap().len(), 1);
}

#[tokio::test]
async fn legacy_interrupted_voice_continues_same_draft_without_new_authority() {
    let mut cfg = managed_config();
    cfg.tts.provider = TtsProviderKind::OpenAi;
    cfg.tts.api_key_env = "FRAMEFLOW_TEST_NO_SUCH_VOICE_KEY".into();
    cfg.tts.base_url = "http://127.0.0.1:1".into();
    let (dir, s) = workspace(cfg);
    let mut data = goal(A);
    data["auto_produce"] = json!(true);
    data["track_own"] = json!(false);
    let order = s.evaluate_mandate(data).await.unwrap();
    confirm(&s, &order);
    let failed = s.run_mandate(&order.id).await.unwrap();
    assert!(!failed.error.is_empty());
    let id = &failed.days[0].projects[0];
    let draft = s.load_project(id).unwrap();
    assert!(draft.script.is_some());
    drop(s);
    managed_config()
        .save(&dir.path().join("config.toml"))
        .unwrap();
    let s = StudioService::open(dir.path()).unwrap();
    s.mandate_action(
        &order.id,
        "resume",
        json!({"retry":true,"accept_config":true}),
    )
    .unwrap();
    let done = s.run_mandate(&order.id).await.unwrap();
    assert!(
        done.days[0].finished && !done.publish_authorized,
        "{:?}",
        done.gate
    );
    let p = s.load_project(id).unwrap();
    assert_eq!(p.script, draft.script);
    assert!(p.artifacts.package.is_some());
    assert_eq!(p.review.human.decision, HumanDecision::Pending);
    assert!(s.list_publications(None).unwrap().is_empty());
}

fn confirm(studio: &StudioService, order: &Mandate) -> Mandate {
    studio
        .mandate_action(
            &order.id,
            "confirm",
            json!({
                "revision": order.revision, "confirmed": true
            }),
        )
        .unwrap()
}

#[tokio::test]
async fn revision_requires_fresh_consent_and_cannot_change_account() {
    let (_dir, studio) = workspace(config());
    let first = studio.evaluate_mandate(goal(A)).await.unwrap();
    assert_eq!(first.status, "pending");
    assert_eq!(first.revision, 1);
    assert!(first.confirmed_at.is_none());
    assert_eq!(first.assessment.required_daily, 10.0);
    assert_eq!(first.assessment.daily_count, 1);
    assert!(studio.evaluate_mandate(goal(A)).await.is_err());
    assert!(studio.remove_account(A).is_err());
    assert!(studio
        .mandate_action(&first.id, "record", json!({"current": 180}))
        .is_err());

    let mut edit = goal(B);
    edit["id"] = json!(first.id);
    edit["revision"] = json!(first.revision);
    edit["target"] = json!(14);
    assert!(studio.evaluate_mandate(edit.clone()).await.is_err());
    edit["account_id"] = json!(A);
    let revised = studio.evaluate_mandate(edit.clone()).await.unwrap();
    assert_eq!(revised.id, first.id);
    assert_eq!(revised.revision, 2);
    assert_eq!(revised.assessment.required_daily, 2.0);
    assert!(studio.evaluate_mandate(edit.clone()).await.is_err());
    for invalid in [
        json!({"revision": 1, "confirmed": true}),
        json!({"revision": 2, "confirmed": false}),
        json!({"confirmed": true}),
    ] {
        assert!(studio
            .mandate_action(&first.id, "confirm", invalid)
            .is_err());
    }
    let saved = studio.list_mandates().unwrap();
    assert_eq!(saved.len(), 1);
    assert!(saved[0].confirmed_at.is_none());
    assert_eq!(saved[0].status, "pending");
    assert!(studio.list_projects().unwrap().is_empty());

    let active = confirm(&studio, &revised);
    assert_eq!(active.status, "active");
    assert!(active.confirmed_at.is_some());
    edit["revision"] = json!(revised.revision);
    assert!(studio.evaluate_mandate(edit).await.is_err());
    let progress = studio
        .mandate_action(&active.id, "record", json!({"current": 113}))
        .unwrap();
    assert_eq!(progress.status, "active");
    let done = studio
        .mandate_action(&active.id, "record", json!({"current": 114}))
        .unwrap();
    assert_eq!(done.status, "completed");
    assert!(!studio.account_has_mandate(A).unwrap());
}

#[tokio::test]
async fn invalid_limits_and_missing_sync_credentials_fail_closed() {
    let (_dir, studio) = workspace(config());
    let today = Local::now().date_naive();
    for (key, value) in [
        ("account_id", json!("missing")),
        ("target", json!(0)),
        ("daily_cap", json!(0)),
        ("daily_cap", json!(11)),
        ("deadline", json!(today - Days::new(1))),
        ("deadline", json!(today + Days::new(365))),
        ("metric", json!("views")),
        ("target", json!(9_007_199_254_740_991_u64)),
    ] {
        let mut data = goal(A);
        data[key] = value;
        assert!(
            studio.evaluate_mandate(data.clone()).await.is_err(),
            "{data}"
        );
    }
    assert!(studio.list_mandates().unwrap().is_empty());
    let mut data = goal(A);
    data["track_tikhub"] = json!(true);
    assert!(
        studio.evaluate_mandate(data).await.is_err(),
        "external benchmarks need an explicit external account"
    );
    assert!(studio.list_mandates().unwrap().is_empty());
    // Own data now works without TikHub: own-only orders can be evaluated and
    // activated even when no external key or benchmark account exists.
    let own = studio.evaluate_mandate(goal(A)).await.unwrap();
    assert!(own.spec.track_own && !own.spec.track_tikhub);
    let active = confirm(&studio, &own);
    assert_eq!(active.status, "active");
    assert!(!active.spec.track_tikhub);
    studio
        .mandate_action(&active.id, "stop", json!({}))
        .unwrap();
    // Explicitly selected external benchmarks still fail closed without a Key
    // at confirmation; evaluation alone does not activate or spend anything.
    let mut benchmark = goal(A);
    benchmark["track_tikhub"] = json!(true);
    benchmark["sec_user_id"] = json!("MS4w_fixture_A");
    let order = studio.evaluate_mandate(benchmark).await.unwrap();
    assert!(order.spec.track_own && order.spec.track_tikhub);
    let consent = json!({"revision": order.revision, "confirmed": true});
    assert!(
        studio
            .mandate_action(&order.id, "confirm", consent)
            .is_err(),
        "external benchmark without key => no activation"
    );
    let pending = studio
        .list_mandates()
        .unwrap()
        .into_iter()
        .find(|m| m.id == order.id)
        .unwrap();
    assert!(pending.confirmed_at.is_none());
    assert_eq!(pending.status, "pending");
}

#[tokio::test]
async fn changed_model_invalidates_an_unconfirmed_plan_across_restart() {
    let (dir, studio) = workspace(config());
    let order = studio.evaluate_mandate(goal(A)).await.unwrap();
    drop(studio);
    let mut changed = config();
    changed.ai.model = "other-model".into();
    changed.save(&dir.path().join("config.toml")).unwrap();
    let reopened = StudioService::open(dir.path()).unwrap();
    let consent = json!({"revision": order.revision, "confirmed": true});
    assert!(reopened
        .mandate_action(&order.id, "confirm", consent)
        .is_err());
    let mut data = goal(A);
    data["id"] = json!(order.id);
    data["revision"] = json!(order.revision);
    let revised = reopened.evaluate_mandate(data).await.unwrap();
    assert_eq!(confirm(&reopened, &revised).status, "active");
}

#[tokio::test]
async fn only_active_orders_run_and_reopening_does_not_duplicate_a_day() {
    let (dir, studio) = workspace(config());
    let pending = studio.evaluate_mandate(goal(A)).await.unwrap();
    let id = &pending.id;
    assert!(studio.run_mandate(id).await.is_err());
    studio.tick_mandates().await.unwrap();
    assert!(studio.list_projects().unwrap().is_empty());
    confirm(&studio, &pending);
    let paused = studio.mandate_action(id, "pause", json!({})).unwrap();
    assert_eq!(paused.status, "paused");
    assert!(studio.evaluate_mandate(goal(A)).await.is_err());
    assert!(studio.run_mandate(id).await.is_err());
    studio.tick_mandates().await.unwrap();
    assert!(studio.list_projects().unwrap().is_empty());

    let resumed = studio.mandate_action(id, "resume", json!({})).unwrap();
    assert_eq!(resumed.status, "active");
    studio.tick_mandates().await.unwrap();
    let scheduled = studio.list_mandates().unwrap().pop().unwrap();
    assert_eq!(scheduled.days.len(), 1);
    let day = &scheduled.days[0];
    assert!(day.finished, "{day:?}");
    assert_eq!(day.projects.len(), 1);
    let draft = studio.load_project(&day.projects[0]).unwrap();
    assert_eq!(draft.stage, Stage::Draft);
    assert_eq!(draft.target_account_ids, [A]);
    drop(studio);

    let reopened = StudioService::open(dir.path()).unwrap();
    let repeated = reopened.run_mandate(id).await.unwrap();
    assert_eq!(repeated.days.len(), 1);
    assert_eq!(repeated.days[0].projects, day.projects);
    reopened.tick_mandates().await.unwrap();
    let stopped = reopened.mandate_action(id, "stop", json!({})).unwrap();
    assert_eq!(stopped.status, "stopped");
    assert!(reopened.mandate_action(id, "resume", json!({})).is_err());
    assert!(reopened
        .mandate_action(id, "record", json!({"current": 150}))
        .is_err());
    assert!(reopened.run_mandate(id).await.is_err());
    reopened.tick_mandates().await.unwrap();
    assert_eq!(reopened.list_projects().unwrap().len(), 1);
    assert!(reopened.list_publications(None).unwrap().is_empty());
    let fresh = reopened.evaluate_mandate(goal(A)).await.unwrap();
    assert_ne!(fresh.id, *id);
    assert_eq!(reopened.list_mandates().unwrap().len(), 2);
}

fn add_private_notes(studio: &StudioService) {
    for account in [A, B] {
        studio
            .create_knowledge(&KnowledgeWriteRequest {
                title: format!("{account} 专属资料"),
                body: format!("{account} 的手机摄影笔记"),
                tags: vec![],
                source_url: None,
                linked_asset_id: None,
                scope: AssetScope::Accounts,
                scope_ids: vec![account.into()],
            })
            .unwrap();
    }
}

#[tokio::test]
async fn views_use_latest_snapshot_per_owned_work_and_reject_other_accounts() {
    let (dir, studio) = workspace(config());
    add_private_notes(&studio);
    let mut data = goal(A);
    data["metric"] = json!("views");
    data["baseline"] = json!(0);
    data["target"] = json!(250);
    data["daily_cap"] = json!(2);
    let a = studio.evaluate_mandate(data).await.unwrap();
    let b = studio.evaluate_mandate(goal(B)).await.unwrap();
    confirm(&studio, &a);
    confirm(&studio, &b);
    let first = studio.run_mandate(&a.id).await.unwrap();
    let second = studio.run_mandate(&b.id).await.unwrap();
    let own = &first.days[0].projects;
    let other = &second.days[0].projects[0];
    for (order, expected) in [(&first, A), (&second, B)] {
        let sources = &order.days[0].sources;
        assert_eq!(sources.len(), 1, "{sources:?}");
        assert!(sources[0].contains(expected));
    }
    assert_eq!(own.len(), 2);
    assert_ne!(own[0], own[1]);
    for (project, account) in [(&own[0], A), (&own[1], A), (other, B)] {
        assert_eq!(
            studio.load_project(project).unwrap().target_account_ids,
            [account]
        );
        let entries = studio.list_knowledge(Some(project)).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].scope_ids, [account]);
    }

    let record = |body| studio.mandate_action(&a.id, "record", body);
    for invalid in [
        json!({"current": 250}),
        json!({"views": 250}),
        json!({"project_id": other, "views": 250}),
        json!({"project_id": own[0], "current": 250}),
    ] {
        assert!(record(invalid).is_err());
    }
    let baseline =
        json!({"project_id": own[0], "views": 100, "likes": 7, "comments": 3, "follows": 2});
    let first = record(baseline.clone()).unwrap();
    assert_eq!(first.records.len(), 1);
    assert_eq!(first.current, 100);
    assert!(first.records[0].insight.contains("10.00%"));
    assert_eq!(record(baseline).unwrap().current, 100);
    assert_eq!(
        record(json!({"project_id": own[1], "views": 120}))
            .unwrap()
            .current,
        220
    );
    assert_eq!(
        record(json!({"project_id": own[0], "likes": 11}))
            .unwrap()
            .current,
        220
    );
    drop(studio);

    let reopened = StudioService::open(dir.path()).unwrap();
    let done = reopened
        .mandate_action(
            &a.id,
            "record",
            json!({
                "project_id": own[0], "views": 130
            }),
        )
        .unwrap();
    assert_eq!(done.current, 250);
    assert_eq!(done.status, "completed");
    assert!(done.records.last().unwrap().insight.contains("+30"));
    let untouched = reopened
        .list_mandates()
        .unwrap()
        .into_iter()
        .find(|m| m.id == b.id)
        .unwrap();
    assert_eq!(untouched.current, 100);
    assert!(untouched.records.is_empty());
}

#[tokio::test]
async fn auto_production_creates_a_playable_video_without_approval_or_submission() {
    let mut cfg = config();
    cfg.video.width = 360;
    cfg.video.height = 640;
    cfg.video.fps = 12;
    cfg.video.preset = "ultrafast".into();
    cfg.tts.min_scene_secs = 1.2;
    cfg.tts.trailing_silence_ms = 120;
    cfg.policy.min_video_secs = 4.0;
    let (_dir, studio) = workspace(cfg);
    let mut data = goal(A);
    data["auto_produce"] = json!(true);
    let order = studio.evaluate_mandate(data).await.unwrap();
    confirm(&studio, &order);
    let run = studio.run_mandate(&order.id).await.unwrap();
    assert!(run.error.is_empty(), "{run:?}");
    let day = &run.days[0];
    assert_eq!(day.projects.len(), 1);
    assert_eq!(day.production_started, day.projects);
    assert_eq!(day.production_completed, day.projects);
    let id = &day.projects[0];
    let project = studio.load_project(id).unwrap();
    assert!(project.review.ai.is_some());
    assert_eq!(project.review.human.decision, HumanDecision::Pending);
    assert!(studio.list_publications(None).unwrap().is_empty());
    let path = studio
        .project_directory(id)
        .unwrap()
        .join("renders/video.mp4");
    let video = studio.media().probe_video(&path).unwrap();
    assert_eq!((video.width, video.height), (360, 640));
    assert!(video.duration_sec >= 4.0 && video.audio_codec.is_some());
}

/// Capture only the request path and the model's JSON input, never headers.
async fn providers() -> (String, mpsc::UnboundedReceiver<(String, Value)>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let (tx, rx) = mpsc::unbounded_channel();
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let mut reader = BufReader::new(stream);
            let mut line = String::new();
            reader.read_line(&mut line).await.unwrap();
            let path = line.split_whitespace().nth(1).unwrap().to_owned();
            let mut len = 0;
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
            let mut input = Value::Null;
            let out = if path == "/v1/chat/completions" {
                let mut body = vec![0; len];
                reader.read_exact(&mut body).await.unwrap();
                let request: Value = serde_json::from_slice(&body).unwrap();
                input = serde_json::from_str(request["messages"][1]["content"].as_str().unwrap())
                    .unwrap();
                let answer = if input.get("max_topics").is_some() && input["goal"] == "模拟无效选题"
                {
                    json!({"summary":"无效结果", "topics":[" ", "。"]})
                } else if input.get("max_topics").is_some() {
                    json!({"summary":"比较夜景构图的关注转化", "topics":["夜景构图", "额外选题"]})
                } else {
                    json!({"risk":"模拟评估", "reason":"日均偏低", "suggestion":"延长周期",
                        "strategy":"对比曝光", "daily_count": 99, "topics":["曝光", "曝光", " "]})
                };
                json!({"choices":[{"message":{"content":answer.to_string()}}]})
            } else {
                let data = match path.split('?').next().unwrap() {
                    "/api/v1/douyin/app/v3/handler_user_profile" => {
                        json!({"user":{"follower_count":"123"}})
                    }
                    "/api/v1/douyin/app/v3/fetch_hot_search_list" => {
                        json!({"data":{"word_list":[{"word":"灯会夜景"}]}})
                    }
                    "/api/v1/douyin/app/v3/fetch_user_post_videos" => {
                        json!({"aweme_list":[{"desc":"手机慢门"}]})
                    }
                    _ => panic!("unexpected path {path}"),
                };
                json!({"code":200, "data":data})
            }
            .to_string();
            tx.send((path, input)).unwrap();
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
async fn model_and_tikhub_sync_once_with_scoped_context_and_capped_topics() {
    const KEY: &str = "FRAMEFLOW_TEST_MANDATE_LOOPBACK_KEY";
    std::env::set_var(KEY, "mock-mandate-token");
    let (url, mut calls) = providers().await;
    let mut cfg = config();
    cfg.ai.provider = AiProviderKind::OpenAi;
    cfg.ai.model = "mock-planner".into();
    cfg.ai.base_url = format!("{url}/v1");
    cfg.ai.api_key_env = KEY.into();
    cfg.ai.timeout_secs = 5;
    cfg.tikhub.base_url = url;
    cfg.tikhub.api_key_env = KEY.into();
    cfg.tikhub.timeout_secs = 5;
    let (dir, studio) = workspace(cfg);
    add_private_notes(&studio);
    let mut data = goal(A);
    data["track_own"] = json!(true);
    data["track_tikhub"] = json!(false);
    data["sec_user_id"] = json!("MS4w_fixture_A");
    let order = studio.evaluate_mandate(data).await.unwrap();
    assert_eq!(order.assessment.risk, "模拟评估");
    assert_eq!(order.assessment.daily_count, 1);
    assert_eq!(order.assessment.topics, ["曝光"]);
    assert_eq!(calls.try_recv().unwrap().0, "/v1/chat/completions");
    assert!(calls.is_empty(), "no sync before explicit consent");
    confirm(&studio, &order);
    let other = StudioService::open(dir.path()).unwrap();
    let (manual, tick) = tokio::join!(studio.run_mandate(&order.id), other.tick_mandates());
    manual.unwrap();
    tick.unwrap();
    let result = other.run_mandate(&order.id).await.unwrap();
    std::env::remove_var(KEY);
    assert_eq!(result.current, 100, "{result:?}");
    assert!(result.records.is_empty());
    let day = &result.days[0];
    assert!(day.finished && day.sync_started, "{day:?}");
    assert!(day.summary.contains("比较夜景构图"));
    assert_eq!(day.topics, ["夜景构图"]);
    assert_eq!(studio.list_projects().unwrap().len(), 1);
    assert_eq!(
        studio.load_project(&day.projects[0]).unwrap().topic,
        "夜景构图"
    );
    assert_eq!(studio.tikhub_status().unwrap().cache_entries, 0);
    let mut endpoints = Vec::new();
    let mut plans = Vec::new();
    while let Ok((path, input)) = calls.try_recv() {
        if path == "/v1/chat/completions" {
            plans.push(input);
        } else {
            if !path.contains("hot_search") {
                assert!(path.contains("sec_user_id=MS4w_fixture_A"));
            }
            endpoints.push(path);
        }
    }
    assert!(endpoints.is_empty());
    assert_eq!(plans.len(), 1);
    let plan = &plans[0];
    assert_eq!(
        plan["remaining"], 70,
        "offline planning must not invent TikHub follower counts"
    );
    assert_eq!(plan["max_topics"], 1);
    let signals = plan["unverified_signals"].to_string();
    assert!(
        !signals.contains("灯会夜景") && !signals.contains("手机慢门"),
        "no TikHub signals were fetched: {signals}"
    );
    let reference = plan["reference"].as_str().unwrap();
    assert!(
        reference.contains(A) && !reference.contains(B),
        "{reference}"
    );
    assert!(!serde_json::to_string(&result)
        .unwrap()
        .contains("mock-mandate-token"));
}

#[tokio::test]
async fn invalid_paid_plan_is_not_repeated_after_resume_or_restart() {
    const KEY: &str = "FRAMEFLOW_TEST_MANDATE_EMPTY_PLAN_KEY";
    std::env::set_var(KEY, "mock-token");
    let (url, mut calls) = providers().await;
    let mut cfg = config();
    cfg.ai.provider = AiProviderKind::OpenAi;
    cfg.ai.base_url = format!("{url}/v1");
    cfg.ai.api_key_env = KEY.into();
    let (dir, studio) = workspace(cfg);
    let mut data = goal(A);
    data["goal"] = json!("模拟无效选题");
    let order = studio.evaluate_mandate(data).await.unwrap();
    confirm(&studio, &order);
    let failed = studio.run_mandate(&order.id).await.unwrap();
    assert!(failed.days[0].planning_started && failed.error.contains("重复计费"));
    assert!(calls.try_recv().unwrap().1.get("max_topics").is_none());
    assert_eq!(calls.try_recv().unwrap().1["max_topics"], 1);
    studio
        .mandate_action(&order.id, "pause", json!({}))
        .unwrap();
    drop(studio);
    let reopened = StudioService::open(dir.path()).unwrap();
    reopened
        .mandate_action(&order.id, "resume", json!({}))
        .unwrap();
    let continued = reopened.run_mandate(&order.id).await.unwrap();
    reopened.tick_mandates().await.unwrap();
    std::env::remove_var(KEY);
    assert_eq!(continued.error, failed.error);
    assert!(calls.is_empty() && reopened.list_projects().unwrap().is_empty());
}

#[tokio::test]
async fn human_rejection_stops_a_waiting_mandate_and_says_so() {
    let (_dir, s) = workspace(managed_config());
    let m = start_managed(&s, "video", false).await;
    let id = m.current_project.clone();
    assert_eq!(m.gate.as_ref().unwrap().kind, "video");
    assert!(!m.gate.as_ref().unwrap().rejected);

    // A completed run never leaves a live activity entry behind.
    assert!(s.mandate_activity(&m.id).is_none());

    // The operator rejects the cut from the project page instead of approving it.
    let rejected = s
        .submit_human_review(
            &id,
            HumanDecision::Rejected,
            Some("审核人"),
            Some("1. 口播太机械\n2. 画面像 PPT"),
        )
        .unwrap();
    assert_eq!(rejected.review.human.decision, HumanDecision::Rejected);
    assert_eq!(
        rejected
            .review
            .last_rejection
            .as_ref()
            .and_then(|item| item.note.as_deref()),
        Some("1. 口播太机械\n2. 画面像 PPT")
    );

    let saved = s
        .list_mandates()
        .unwrap()
        .into_iter()
        .find(|item| item.id == m.id)
        .unwrap();
    let gate = saved.gate.as_ref().unwrap();
    assert!(gate.rejected, "the gate must carry the human rejection");
    assert!(gate.message.contains("AI 已停下"), "{}", gate.message);
    assert!(gate.message.contains("退回意见"), "{}", gate.message);
    assert!(
        !saved.error.contains("AI 已停下"),
        "the mandate is idle, not blocked by an operational error"
    );

    // Asking the worker to continue cannot silently skip the human's rejection.
    let after = s.run_mandate(&m.id).await.unwrap();
    assert!(after.gate.as_ref().unwrap().rejected);
    let project = s.load_project(&id).unwrap();
    assert_eq!(project.review.human.decision, HumanDecision::Rejected);
    assert!(s.list_publications(None).unwrap().is_empty());
}

#[tokio::test]
async fn live_activity_exists_only_while_the_worker_is_actually_running() {
    use std::sync::Arc;
    use std::time::Duration;
    use tokio::sync::Notify;

    const KEY: &str = "FRAMEFLOW_TEST_MANDATE_ACTIVITY_KEY";
    std::env::set_var(KEY, "mock-activity-token");
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let (started_tx, mut started_rx) = mpsc::unbounded_channel::<()>();
    let release = Arc::new(Notify::new());
    let release_for_server = Arc::clone(&release);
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
            let mut body = vec![0; len];
            reader.read_exact(&mut body).await.unwrap();
            let request: Value = serde_json::from_slice(&body).unwrap();
            let input: Value =
                serde_json::from_str(request["messages"][1]["content"].as_str().unwrap_or("null"))
                    .unwrap_or(Value::Null);
            let answer = if input.get("max_topics").is_some() {
                // Hold the paid planning call open so the test can observe the
                // live activity entry while the worker is genuinely blocked.
                started_tx.send(()).unwrap();
                release_for_server.notified().await;
                json!({"summary":"等待放行后继续", "topics":["活动状态验证选题"]})
            } else if input.get("goal").is_some() {
                json!({"risk":"模拟评估", "reason":"日均偏低", "suggestion":"延长周期",
                    "strategy":"对比曝光", "daily_count":1, "topics":["活动状态验证选题"]})
            } else {
                json!({"title":"脚本不应在本次测试中生成"})
            };
            let out = json!({"choices":[{"message":{"content":answer.to_string()}}]}).to_string();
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
    let mut cfg = config();
    cfg.ai.provider = AiProviderKind::OpenAi;
    cfg.ai.base_url = format!("{url}/v1");
    cfg.ai.api_key_env = KEY.into();
    cfg.ai.model = "mock-activity".into();
    cfg.ai.timeout_secs = 10;
    let (_dir, studio) = workspace(cfg);
    let mut data = goal(A);
    data["approval"] = json!("auto");
    data["track_own"] = json!(false);
    let order = studio.evaluate_mandate(data).await.unwrap();
    studio
        .mandate_action(
            &order.id,
            "confirm",
            json!({"revision":1,"confirmed":true,"authorize_publish":true}),
        )
        .unwrap();
    assert!(
        studio.mandate_activity(&order.id).is_none(),
        "a confirmed plan is idle until its worker starts"
    );
    let studio = Arc::new(studio);
    let id = order.id.clone();
    let handle = {
        let worker = Arc::clone(&studio);
        let id = id.clone();
        tokio::spawn(async move { worker.run_mandate(&id).await })
    };
    tokio::time::timeout(Duration::from_secs(10), started_rx.recv())
        .await
        .expect("the planning call should start")
        .expect("the server should signal the planning call");
    let activity = studio
        .mandate_activity(&order.id)
        .expect("the worker must be visible while it is blocked on the model");
    assert!(activity.running);
    assert_eq!(activity.stage, "plan");
    assert_eq!(activity.label, "规划今日选题");
    assert!(activity.since.len() > 10);

    release.notify_waiters();
    let outcome = tokio::time::timeout(Duration::from_secs(20), handle)
        .await
        .expect("worker should return after release")
        .expect("worker task should not panic")
        .unwrap();
    // The script step may fail against this minimal mock; what matters here is
    // that once the worker has returned it is no longer reported as running.
    assert!(
        outcome.status == "active" || outcome.status == "paused",
        "{}",
        outcome.status
    );
    assert!(
        studio.mandate_activity(&order.id).is_none(),
        "activity must be cleared even when a step fails"
    );
    std::env::remove_var(KEY);
}

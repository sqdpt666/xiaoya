use frameflow_app::{AddAccountRequest, CreateProjectRequest, IngestAssetRequest, StudioService};
use frameflow_core::config::{AiProviderKind, AppConfig, ExternalAccountBridge, TtsProviderKind};
use frameflow_core::error::FrameError;
use frameflow_core::models::{HumanDecision, PublishPlatform, PublishStatus, Stage, Visibility};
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

fn open_workspace(config: &AppConfig) -> (TempDir, std::sync::Arc<StudioService>) {
    let dir = tempfile::tempdir().unwrap();
    config.save(&dir.path().join("config.toml")).unwrap();
    let service = StudioService::open(dir.path()).unwrap();
    (dir, std::sync::Arc::new(service))
}

async fn produce_sample(service: &StudioService) -> frameflow_app::ProduceReport {
    if service.list_accounts().unwrap().is_empty() {
        service
            .add_account(AddAccountRequest {
                display_name: "测试抖音号".into(),
                external_id: None,
                account_id: Some("douyin-test".into()),
            })
            .unwrap();
    }
    service
        .create_sample_project(Some("demo"), None)
        .await
        .unwrap();
    let report = service.produce_project("demo", false).await.unwrap();
    if !report.qa_passed {
        let qa = report.project.qa.as_ref().unwrap();
        panic!(
            "sample failed QA: {}",
            serde_json::to_string_pretty(qa).unwrap()
        );
    }
    assert!(
        report.ai_review_ok,
        "production must produce the AI pre-review"
    );
    report
}

#[tokio::test]
async fn creates_sample_renders_real_video_and_reuses_cache() {
    let config = test_config();
    let (_dir, service) = open_workspace(&config);
    let first = produce_sample(&service).await;
    assert!(!first.voice_reused);
    assert!(!first.video_reused);
    assert!(first.package_created);
    assert_eq!(first.project.stage, Stage::Packaged);
    assert!(first.ai_review_ok);
    assert!(first.project.review.ai.is_some());
    assert_eq!(first.project.review.human.decision, HumanDecision::Pending);
    assert_eq!(
        first.project.target_account_ids,
        vec!["douyin-test".to_string()]
    );

    // Review gate: done with production + AI review, but no human approval yet.
    let gate = service
        .prepare_project_publications("demo", Visibility::Private)
        .await
        .unwrap_err();
    assert!(matches!(gate, FrameError::Conflict(_)));
    assert!(
        gate.to_string().contains("人工审核"),
        "unexpected gate message: {gate}"
    );
    assert!(matches!(
        service.submit_human_review("demo", HumanDecision::Pending, None, None),
        Err(FrameError::Validation(_))
    ));
    let approved = service
        .submit_human_review(
            "demo",
            HumanDecision::Approved,
            Some("测试审核人"),
            Some("已核对 AI 预审"),
        )
        .unwrap();
    assert_eq!(approved.review.human.decision, HumanDecision::Approved);
    let previews = service
        .prepare_project_publications("demo", Visibility::Private)
        .await
        .unwrap();
    assert_eq!(previews.len(), 1);
    assert_eq!(previews[0].account_id.as_deref(), Some("douyin-test"));

    let directory = service.project_directory("demo").unwrap();
    for relative in [
        "renders/video.mp4",
        "cover.png",
        "subtitles.srt",
        "package/video.mp4",
        "package/cover.png",
        "package/copy.md",
        "package/metadata.json",
        "audio/voice.wav",
    ] {
        assert!(directory.join(relative).is_file(), "missing {relative}");
    }
    let probe = service
        .media()
        .probe_video(&directory.join("renders/video.mp4"))
        .unwrap();
    assert_eq!((probe.width, probe.height), (360, 640));
    assert!((probe.fps - 12.0).abs() < 0.05, "fps={}", probe.fps);
    assert!(probe.duration_sec > 4.0);
    assert!(probe.audio_codec.is_some());
    // The PCM payload must match the timeline duration at 48 kHz stereo s16le.
    // (Regression: padding used video-frame counts instead of audio samples.)
    let voice = std::fs::read(directory.join("audio").join("voice.wav")).unwrap();
    assert_eq!(&voice[0..4], b"RIFF");
    let data_len = u32::from_le_bytes(voice[40..44].try_into().unwrap()) as f64;
    let expected = first.project.timeline.as_ref().unwrap().duration_sec * 48_000.0 * 4.0;
    assert!(
        (data_len - expected).abs() <= 4.0,
        "voice data_len={data_len}, expected≈{expected}"
    );
    assert!(
        voice.len() as f64 >= expected,
        "WAV payload must cover the whole timeline"
    );

    let second = service.produce_project("demo", false).await.unwrap();
    assert!(
        second.voice_reused,
        "unchanged narration should reuse audio"
    );
    assert!(second.video_reused, "unchanged inputs should reuse render");
    assert!(second.package_created);
    assert!(second.ai_review_ok);
    assert_eq!(
        second.project.review.human.decision,
        HumanDecision::Pending,
        "re-producing must reset human approval"
    );
    let gate_again = service
        .prepare_project_publications("demo", Visibility::Private)
        .await
        .unwrap_err();
    assert!(gate_again.to_string().contains("人工审核"));

    // Editing the script invalidates both the voice timeline and the render.
    let mut script = service.load_project("demo").unwrap().script.unwrap();
    script.title = "一条更新后的标题".into();
    script.scenes[0].narration = "换一句口播，时间轴就必须重新生成。".into();
    let updated = service.update_script("demo", script).unwrap();
    assert_eq!(updated.stage, Stage::Scripted);
    assert!(updated.timeline.is_none());
    let third = service.produce_project("demo", false).await.unwrap();
    assert!(!third.voice_reused);
    assert!(!third.video_reused);
    assert!(third.qa_passed);
    assert!(third.ai_review_ok);
    assert_eq!(third.project.review.human.decision, HumanDecision::Pending);
    assert_eq!(
        updated.review,
        frameflow_core::models::ReviewState::default()
    );
}

#[tokio::test]
async fn clip_is_visible_only_during_its_shot_and_holds_last_frame() {
    let (dir, service) = open_workspace(&test_config());
    let mut script = produce_sample(&service).await.project.script.unwrap();
    let video = dir.path().join("test.mp4");
    let ff = || std::process::Command::new("ffmpeg");
    assert!(ff().args(["-v","error","-f","lavfi","-i","color=c=red:s=320x180:r=12:d=0.5","-f","lavfi","-i","color=c=blue:s=320x180:r=12:d=0.5","-filter_complex","[0:v][1:v]concat=n=2:v=1:a=0[v]","-map","[v]"]).arg(&video).status().unwrap().success());
    let ingest = |license| service.ingest_asset(IngestAssetRequest {
        path:video.clone(),name:None,kind:None,tags:vec![],license,source_url:None,scope:None,scope_ids:None
    }).unwrap().asset;
    script.scenes[1].visual_asset = Some(ingest(None).id);
    assert!(service.update_script("demo",script.clone()).unwrap_err().to_string().contains("许可"));
    ingest(Some("自制测试".into()));
    service.update_script("demo",script).unwrap();
    let result = service.produce_project("demo",false).await.unwrap();
    assert!(result.qa_passed);
    let timeline=result.project.timeline.unwrap();
    let scene=&timeline.scenes[1];
    let sample = |sec:f64| {
        let data=ff().args(["-v","error","-ss", &sec.to_string(),"-i"]).arg(dir.path().join("projects/demo/renders/video.mp4"))
            .args(["-frames:v","1","-vf","crop=8:8:150:240,scale=1:1","-f","rawvideo","-pix_fmt","rgb24","-"]).output().unwrap();
        assert_eq!(data.stdout.len(),3,"{}",String::from_utf8_lossy(&data.stderr));data.stdout
    };
    let a=sample(scene.start_sec+0.2);
    let b=sample(scene.end_sec-0.2);
    let c=sample(scene.end_sec+0.2);
    assert!(a[0]>190 && a[2]<60 && b[2]>190 && b[0]<60 && (c[2]<190 || c[0]>60),"{a:?} {b:?} {c:?}");
}

#[tokio::test]
async fn asset_library_deduplicates_and_blocks_referenced_deletes() {
    let config = test_config();
    let (_dir, service) = open_workspace(&config);
    produce_sample(&service).await;
    let cover = service.project_directory("demo").unwrap().join("cover.png");

    let added = service
        .ingest_asset(IngestAssetRequest {
            path: cover.clone(),
            name: Some("样片封面".into()),
            kind: None,
            tags: vec!["封面".into(), "#演示".into(), "封面".into()],
            license: Some("自制".into()),
            source_url: None,
            scope: None,
            scope_ids: None,
        })
        .unwrap();
    assert!(!added.deduplicated);
    assert_eq!(added.asset.kind, frameflow_core::models::AssetKind::Image);
    assert_eq!(added.asset.tags, vec!["封面", "演示"]);
    let asset_id = added.asset.id.clone();

    let again = service
        .ingest_asset(IngestAssetRequest {
            path: cover,
            name: None,
            kind: None,
            tags: vec!["第二次导入".into()],
            license: None,
            source_url: Some("https://example.invalid/source".into()),
            scope: None,
            scope_ids: None,
        })
        .unwrap();
    assert!(again.deduplicated);
    assert_eq!(again.asset.id, asset_id);
    assert!(again.asset.tags.contains(&"第二次导入".to_string()));
    assert_eq!(again.asset.license.as_deref(), Some("自制"));
    assert_eq!(service.list_assets(&Default::default()).unwrap().len(), 1);

    // Once a script references the asset, removal must be refused.
    let mut script = service.load_project("demo").unwrap().script.unwrap();
    script.scenes[0].visual_asset = Some(asset_id.clone());
    service.update_script("demo", script).unwrap();
    let rendered = service.produce_project("demo", false).await.unwrap();
    assert!(rendered.qa_passed, "asset background should render cleanly");
    let err = service.remove_asset(&asset_id).unwrap_err();
    assert!(
        matches!(err, FrameError::Conflict(_)),
        "unexpected error: {err}"
    );

    // Remove the reference, re-render, then deletion is allowed.
    let mut script = service.load_project("demo").unwrap().script.unwrap();
    script.scenes[0].visual_asset = None;
    service.update_script("demo", script).unwrap();
    service.produce_project("demo", false).await.unwrap();
    service.remove_asset(&asset_id).unwrap();
    assert!(service.list_assets(&Default::default()).unwrap().is_empty());
}

#[tokio::test]
async fn external_publish_bridge_is_idempotent_and_requires_confirmation() {
    if std::process::Command::new("node")
        .arg("--version")
        .output()
        .is_err()
    {
        eprintln!("skipping external publisher test: node is not installed");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let bridge = dir.path().join("mock-publisher.cjs");
    let calls = dir.path().join("calls.jsonl");
    std::fs::write(
        &bridge,
        r#"const fs = require('fs');
const payload = JSON.parse(fs.readFileSync(process.argv[2], 'utf8'));
fs.appendFileSync(process.argv[3], JSON.stringify({
  title: payload.title, tags: payload.tags, visibility: payload.visibility,
  video: payload.video_path, cover: payload.cover_path
}) + '\n');
console.log(JSON.stringify({
  status: 'submitted', remote_id: 'mock-42',
  url: 'https://example.invalid/video/mock-42', raw: { echo: payload.title }
}));
"#,
    )
    .unwrap();
    let mut config = test_config();
    config.publishers.external.accounts = vec![ExternalAccountBridge {
        account_id: "douyin-test".into(),
        display_name: Some("测试抖音号".into()),
        program: Some("node".into()),
        args: vec![
            bridge.to_string_lossy().to_string(),
            "{payload_file}".into(),
            calls.to_string_lossy().to_string(),
        ],
        timeout_secs: Some(30),
    }];
    config.save(&dir.path().join("config.toml")).unwrap();
    let service = StudioService::open(dir.path()).unwrap();
    assert_eq!(
        service.list_accounts().unwrap().len(),
        1,
        "configured bridge account should be synced"
    );
    produce_sample(&service).await;
    service
        .submit_human_review("demo", HumanDecision::Approved, Some("测试审核人"), None)
        .unwrap();

    let prepared = service
        .prepare_project_publications("demo", Visibility::Private)
        .await
        .unwrap();
    assert_eq!(prepared.len(), 1);
    let publication = prepared[0].clone();
    assert_eq!(publication.status, PublishStatus::Prepared);
    assert_eq!(publication.platform, PublishPlatform::Command);
    assert_eq!(publication.account_id.as_deref(), Some("douyin-test"));
    assert!(!calls.exists(), "preview must never invoke the publisher");

    let denied = service
        .execute_publication(&publication.id, false, false)
        .await
        .unwrap_err();
    assert!(matches!(denied, FrameError::PermissionDenied(_)));
    assert!(!calls.exists());

    let dry = service
        .execute_publication(&publication.id, false, true)
        .await
        .unwrap();
    assert_eq!(dry.status, PublishStatus::DryRun);
    assert!(!calls.exists(), "dry-run must never invoke the publisher");

    let submitted = service
        .execute_publication(&publication.id, true, false)
        .await
        .unwrap();
    assert_eq!(submitted.status, PublishStatus::Submitted);
    assert_eq!(submitted.remote_id.as_deref(), Some("mock-42"));
    let frozen = service.load_project("demo").unwrap();
    assert!(matches!(
        service.produce_project("demo", true).await,
        Err(FrameError::Conflict(_))
    ));
    assert!(matches!(
        service.generate_script("demo").await,
        Err(FrameError::Conflict(_))
    ));
    assert!(matches!(
        service.update_script("demo", frozen.script.clone().unwrap()),
        Err(FrameError::Conflict(_))
    ));
    assert_eq!(frozen, service.load_project("demo").unwrap());
    assert_eq!(
        submitted.url.as_deref(),
        Some("https://example.invalid/video/mock-42")
    );
    let lines: Vec<String> = std::fs::read_to_string(&calls)
        .unwrap()
        .lines()
        .map(str::to_string)
        .collect();
    assert_eq!(lines.len(), 1, "publisher should be called exactly once");
    let received: serde_json::Value = serde_json::from_str(&lines[0]).unwrap();
    assert_eq!(received["visibility"], "private");
    assert_eq!(received["tags"].as_array().unwrap().len(), 3);
    assert!(received["video"].as_str().unwrap().ends_with("video.mp4"));
    assert!(received["cover"].as_str().unwrap().ends_with("cover.png"));

    // Same snapshot + same platform returns the same preview, and a terminal
    // successful submission is never sent a second time.
    let same = service
        .prepare_project_publications("demo", Visibility::Private)
        .await
        .unwrap();
    assert_eq!(same.len(), 1);
    assert_eq!(same[0].id, publication.id);
    let again = service
        .execute_publication(&publication.id, true, false)
        .await
        .unwrap();
    assert_eq!(again.status, PublishStatus::Submitted);
    assert_eq!(
        std::fs::read_to_string(&calls).unwrap().lines().count(),
        1,
        "a submitted publication must not be resent"
    );
}

#[tokio::test]
async fn project_targets_multiple_accounts_and_publishes_per_account() {
    if std::process::Command::new("node")
        .arg("--version")
        .output()
        .is_err()
    {
        eprintln!("skipping multi-account test: node is not installed");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let bridge = dir.path().join("mock-publisher.cjs");
    let calls_a = dir.path().join("calls-a.jsonl");
    let calls_b = dir.path().join("calls-b.jsonl");
    std::fs::write(
        &bridge,
        r#"const fs = require('fs');
const payload = JSON.parse(fs.readFileSync(process.argv[2], 'utf8'));
fs.appendFileSync(process.argv[3], JSON.stringify({ title: payload.title, visibility: payload.visibility }) + '\n');
console.log(JSON.stringify({ status: 'submitted', remote_id: 'mock-multi', url: 'https://example.invalid/video/mock-multi' }));
"#,
    )
    .unwrap();
    let mut config = test_config();
    let bridge_config =
        |account_id: &str, name: &str, log: &std::path::Path| ExternalAccountBridge {
            account_id: account_id.into(),
            display_name: Some(name.into()),
            program: Some("node".into()),
            args: vec![
                bridge.to_string_lossy().to_string(),
                "{payload_file}".into(),
                log.to_string_lossy().to_string(),
            ],
            timeout_secs: Some(30),
        };
    config.publishers.external.accounts = vec![
        bridge_config("douyin-a", "矩阵号 A", &calls_a),
        bridge_config("douyin-b", "矩阵号 B", &calls_b),
    ];
    config.save(&dir.path().join("config.toml")).unwrap();
    let service = StudioService::open(dir.path()).unwrap();
    assert_eq!(
        service.list_accounts().unwrap().len(),
        2,
        "both configured accounts should be auto-registered"
    );

    // Creation without a Douyin account is allowed: the project is local-only
    // (produce + export). Publishing still requires binding an account first
    // (`prepare_publications_locked` rejects an empty target list).
    let local_only = service
        .create_project(CreateProjectRequest {
            topic: "无归属账号".into(),
            slug: Some("no-account".into()),
            name: None,
            script: None,
            theme: None,
            width: None,
            height: None,
            fps: None,
            target_account_ids: vec![],
            direction: None,
        })
        .await
        .unwrap();
    assert!(local_only.target_account_ids.is_empty());
    assert!(service.project_directory("no-account").unwrap().exists());

    let project = service
        .create_project(CreateProjectRequest {
            topic: "同一成片发布到两个抖音号".into(),
            slug: Some("multi".into()),
            name: None,
            script: Some(frameflow_core::sample::sample_script()),
            theme: None,
            width: None,
            height: None,
            fps: None,
            target_account_ids: vec!["douyin-a".into(), "douyin-b".into()],
            direction: None,
        })
        .await
        .unwrap();
    assert_eq!(
        project.target_account_ids,
        vec!["douyin-a".to_string(), "douyin-b".to_string()]
    );
    let produced = service.produce_project("multi", false).await.unwrap();
    assert!(produced.ai_review_ok);
    let gate = service
        .prepare_project_publications("multi", Visibility::Public)
        .await
        .unwrap_err();
    assert!(gate.to_string().contains("人工审核"));
    service
        .submit_human_review("multi", HumanDecision::Approved, Some("测试审核人"), None)
        .unwrap();
    let publications = service
        .prepare_project_publications("multi", Visibility::Public)
        .await
        .unwrap();
    assert_eq!(publications.len(), 2);
    let mut accounts: Vec<String> = publications
        .iter()
        .filter_map(|publication| publication.account_id.clone())
        .collect();
    accounts.sort();
    assert_eq!(
        accounts,
        vec!["douyin-a".to_string(), "douyin-b".to_string()]
    );
    assert!(publications
        .iter()
        .all(|publication| publication.platform == PublishPlatform::Command));
    assert_ne!(publications[0].id, publications[1].id);
    assert!(
        !calls_a.exists() && !calls_b.exists(),
        "prepare must not invoke any publisher"
    );

    for publication in &publications {
        let executed = service
            .execute_publication(&publication.id, true, false)
            .await
            .unwrap();
        assert_eq!(executed.status, PublishStatus::Submitted);
        assert_eq!(executed.remote_id.as_deref(), Some("mock-multi"));
    }
    assert_eq!(
        std::fs::read_to_string(&calls_a).unwrap().lines().count(),
        1
    );
    assert_eq!(
        std::fs::read_to_string(&calls_b).unwrap().lines().count(),
        1
    );
    // Idempotent preview: same content + same accounts returns the same two records.
    let again = service
        .prepare_project_publications("multi", Visibility::Public)
        .await
        .unwrap();
    let mut old_ids: Vec<&str> = publications
        .iter()
        .map(|publication| publication.id.as_str())
        .collect();
    let mut new_ids: Vec<&str> = again
        .iter()
        .map(|publication| publication.id.as_str())
        .collect();
    old_ids.sort();
    new_ids.sort();
    assert_eq!(old_ids, new_ids);

    // Accounts referenced by a project cannot be removed.
    let refused = service.remove_account("douyin-a").unwrap_err();
    assert!(matches!(refused, FrameError::Conflict(_)));
}

#[tokio::test]
async fn project_export_import_and_stage_rules() {
    let config = test_config();
    let (_dir, service) = open_workspace(&config);
    let account = service
        .add_account(AddAccountRequest {
            display_name: "测试抖音号".into(),
            external_id: None,
            account_id: Some("douyin-outline".into()),
        })
        .unwrap();
    let created = service
        .create_project(CreateProjectRequest {
            topic: "测试内置提纲".into(),
            slug: Some("outline-test".into()),
            name: None,
            script: None,
            theme: Some("paper".into()),
            width: None,
            height: None,
            fps: None,
            target_account_ids: vec![account.id.clone()],
            direction: None,
        })
        .await
        .unwrap();
    assert_eq!(created.stage, Stage::Draft);
    assert!(created.script.is_none());

    // "制作" generates the script when needed, renders, packages and runs AI review.
    let produced = service
        .produce_project("outline-test", false)
        .await
        .unwrap();
    assert!(produced.qa_passed);
    assert!(produced.ai_review_ok);
    let generated = produced.project;
    assert_eq!(generated.script.as_ref().unwrap().scenes.len(), 5);
    assert_eq!(generated.style.theme, "paper");
    assert_eq!(generated.review.human.decision, HumanDecision::Pending);

    let duplicate = service
        .create_project(CreateProjectRequest {
            topic: "重复".into(),
            slug: Some("outline-test".into()),
            name: None,
            script: None,
            theme: None,
            width: None,
            height: None,
            fps: None,
            target_account_ids: vec![account.id.clone()],
            direction: None,
        })
        .await;
    assert!(matches!(duplicate, Err(FrameError::Conflict(_))));
    let projects = service.list_projects().unwrap();
    assert_eq!(projects.len(), 1);

    // Invalid manifests are rejected before touching the filesystem.
    let mut bad_config = test_config();
    bad_config.policy.min_tags = 4;
    let (bad_dir, bad_service) = open_workspace(&bad_config);
    bad_service
        .add_account(AddAccountRequest {
            display_name: "测试抖音号".into(),
            external_id: None,
            account_id: Some("douyin-bad".into()),
        })
        .unwrap();
    let bad = bad_service
        .create_project(CreateProjectRequest {
            topic: "标签不足".into(),
            slug: Some("bad-tags".into()),
            name: None,
            script: Some(frameflow_core::sample::sample_script()),
            theme: None,
            width: None,
            height: None,
            fps: None,
            target_account_ids: vec!["douyin-bad".into()],
            direction: None,
        })
        .await;
    assert!(matches!(bad, Err(FrameError::Validation(_))));
    assert!(!bad_service.project_directory("bad-tags").unwrap().exists());
    drop(bad_dir);
}

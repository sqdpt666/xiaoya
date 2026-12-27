//! Account editorial rules and recoverable project deletion. All media work
//! uses local FFmpeg and the silence TTS provider; no external provider is called.
use frameflow_app::{AddAccountRequest, CreateProjectRequest, StudioService};
use frameflow_core::config::{AiProviderKind, AppConfig, TtsProviderKind};
use frameflow_core::editorial::{
    EditorialProfile, AI_TUTORIAL, HOT_NEWS, PRODUCT_PROMO, PROMO_LINE,
};
use frameflow_core::error::FrameError;
use frameflow_core::models::{Project, Publication};
use serde_json::json;
use std::fs;

fn config() -> AppConfig {
    let mut cfg = AppConfig::default();
    cfg.ai.provider = AiProviderKind::Builtin;
    cfg.tts.provider = TtsProviderKind::Silence;
    cfg.tts.min_scene_secs = 1.2;
    cfg.tts.trailing_silence_ms = 100;
    cfg.video.width = 360;
    cfg.video.height = 640;
    cfg.video.fps = 12;
    cfg.video.preset = "ultrafast".into();
    cfg.video.crf = 32;
    cfg.policy.min_video_secs = 4.0;
    cfg.policy.allow_remote_publish = false;
    cfg.publishers.douyin.enabled = false;
    cfg.publishers.external.enabled = false;
    cfg.jianying.enabled = false;
    cfg
}

fn workspace(cfg: &AppConfig) -> (tempfile::TempDir, StudioService) {
    let dir = tempfile::tempdir().unwrap();
    cfg.save(&dir.path().join("config.toml")).unwrap();
    let studio = StudioService::open(dir.path()).unwrap();
    studio
        .add_account(AddAccountRequest {
            account_id: Some("douyin-ai".into()),
            display_name: "AI 实战号".into(),
            external_id: None,
        })
        .unwrap();
    (dir, studio)
}

fn profile(studio: &StudioService, directions: &[&str], promo: bool) {
    studio
        .edit_account_profile_with_editorial(
            "douyin-ai",
            "AI 工具",
            vec!["AI".into()],
            "",
            Some(EditorialProfile {
                positioning: "面向想学 AI 的普通人，讲实操和热点核验，不夸大收益".into(),
                directions: directions.iter().map(|s| s.to_string()).collect(),
                promo,
            }),
        )
        .unwrap();
}

fn request(topic: &str, slug: &str, direction: Option<&str>) -> CreateProjectRequest {
    CreateProjectRequest {
        topic: topic.into(),
        slug: Some(slug.into()),
        name: None,
        script: None,
        theme: None,
        width: None,
        height: None,
        fps: None,
        target_account_ids: vec!["douyin-ai".into()],
        direction: direction.map(str::to_string),
    }
}

#[tokio::test]
async fn saved_ai_positioning_constrains_project_creation_and_old_profile_clients_preserve_it() {
    let cfg = config();
    let (_dir, studio) = workspace(&cfg);
    profile(&studio, &[AI_TUTORIAL, PRODUCT_PROMO], true);
    let saved = studio.list_accounts().unwrap().remove(0);
    assert_eq!(saved.metadata["editorial"]["promo"], json!(true));
    assert!(saved.metadata["editorial"]["positioning"]
        .as_str()
        .unwrap()
        .contains("普通人"));
    // Older clients only send category/tags/avatar; they must not erase rules.
    studio
        .edit_account_profile("douyin-ai", "AI 学习", vec!["AI".into()], "")
        .unwrap();
    let again = studio.list_accounts().unwrap().remove(0);
    assert_eq!(again.metadata["editorial"], saved.metadata["editorial"]);

    let refused = studio
        .create_project(request("摄影入门", "off-direction", Some(HOT_NEWS)))
        .await
        .unwrap_err();
    assert!(matches!(refused, FrameError::Validation(_)));
    assert!(studio.list_projects().unwrap().is_empty());
    let defaulted = studio
        .create_project(request("让 AI 帮我改稿", "default-direction", None))
        .await
        .unwrap();
    assert_eq!(defaulted.direction.as_deref(), Some(AI_TUTORIAL));
    let product = studio
        .create_project(request(
            "演示小芽的脚本分镜",
            "product",
            Some(PRODUCT_PROMO),
        ))
        .await
        .unwrap();
    assert_eq!(product.direction.as_deref(), Some(PRODUCT_PROMO));
}

#[tokio::test]
async fn invalid_editorial_profile_is_rejected_and_profile_change_stops_unstarted_orders() {
    let cfg = config();
    let (_dir, studio) = workspace(&cfg);
    let invalid = studio.edit_account_profile_with_editorial(
        "douyin-ai",
        "",
        vec![],
        "",
        Some(EditorialProfile {
            positioning: "AI".into(),
            directions: vec![],
            promo: false,
        }),
    );
    assert!(matches!(invalid, Err(FrameError::Validation(_))));
    let invalid = studio.edit_account_profile_with_editorial(
        "douyin-ai",
        "",
        vec![],
        "",
        Some(EditorialProfile {
            positioning: "AI".into(),
            directions: vec!["photography".into()],
            promo: true,
        }),
    );
    assert!(matches!(invalid, Err(FrameError::Validation(_))));

    profile(&studio, &[AI_TUTORIAL], true);
    let order = studio
        .evaluate_mandate(json!({
            "account_id": "douyin-ai", "goal": "分享 AI 实操", "brief": "",
            "metric": "followers", "baseline": 0, "target": 100,
            "deadline": chrono::Local::now().date_naive() + chrono::Days::new(6), "daily_cap": 1
        }))
        .await
        .unwrap();
    assert!(order
        .assessment
        .topics
        .iter()
        .all(|t| t.starts_with("AI 实用教程")));
    assert!(!order.assessment.topics.iter().any(|t| t.contains("摄影")));
    profile(&studio, &[HOT_NEWS], true);
    let after = studio.list_mandates().unwrap().remove(0);
    assert_eq!(after.status, "stopped");
    assert!(after.error.contains("重新评估"));
    assert!(studio.run_mandate(&order.id).await.is_err());
    assert!(studio.list_projects().unwrap().is_empty());
}

#[tokio::test]
async fn generated_ai_script_has_exact_spoken_end_card_and_is_rendered_into_voice_and_subtitles() {
    let cfg = config();
    let (_dir, studio) = workspace(&cfg);
    profile(&studio, &[AI_TUTORIAL, PRODUCT_PROMO, HOT_NEWS], true);
    for (slug, direction) in [
        ("tutorial", AI_TUTORIAL),
        ("product", PRODUCT_PROMO),
        ("news", HOT_NEWS),
    ] {
        let p = studio
            .create_project(request("让 AI 帮我完成一个具体任务", slug, Some(direction)))
            .await
            .unwrap();
        let p = studio.generate_script(&p.id).await.unwrap();
        let script = p.script.unwrap();
        let last = script.scenes.last().unwrap();
        assert_eq!(last.narration, PROMO_LINE, "{slug}");
        assert!(last.visual_asset.is_none());
        assert_eq!(
            script
                .scenes
                .iter()
                .filter(|s| s.narration.contains(PROMO_LINE))
                .count(),
            1
        );
        assert!(
            script.title.contains(direction_name(direction)),
            "{slug}: {}",
            script.title
        );
        assert!(!script.narration().contains("窗边人像"));
        assert!(!script.narration().contains("零基础入门"));
    }
    let p = studio.load_project("product").unwrap();
    let mut missing = p.script.clone().unwrap();
    missing.scenes.pop();
    studio.edit_storyboard("product", missing, None).unwrap();
    let refused = studio.produce_project("product", false).await.unwrap_err();
    assert!(matches!(refused, FrameError::Validation(_)));
    assert!(refused.to_string().contains("片尾"));

    // The restored final scene is actually voiced and timed, not just painted.
    studio
        .edit_storyboard("product", p.script.clone().unwrap(), None)
        .unwrap();
    let report = studio.produce_project("product", false).await.unwrap();
    assert!(report.qa_passed, "{:?}", report.project.qa);
    let project = studio.load_project("product").unwrap();
    let timeline = project.timeline.as_ref().unwrap();
    let last = timeline.scenes.last().unwrap();
    assert_eq!(last.narration, PROMO_LINE);
    assert!(
        last.duration_sec >= 1.2,
        "fixed line has its own measured scene: {last:?}"
    );
    assert!(timeline
        .subtitles
        .iter()
        .any(|cue| cue.scene_id == last.id && cue.text == PROMO_LINE));
    assert!(
        (timeline.duration_sec - timeline.scenes.iter().map(|s| s.duration_sec).sum::<f64>()).abs()
            < 1e-9
    );
    assert!(project.artifacts.video.is_some());
    let dir = studio.project_directory("product").unwrap();
    assert!(fs::read_to_string(dir.join("subtitles.srt"))
        .unwrap()
        .contains(PROMO_LINE));
    assert!(fs::read_to_string(dir.join("package/copy.md"))
        .unwrap()
        .contains(PROMO_LINE));
}

fn direction_name(key: &str) -> &'static str {
    frameflow_core::editorial::direction_label(key).unwrap()
}

fn copy_tree(from: &std::path::Path, to: &std::path::Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

fn tree_bytes(root: &std::path::Path) -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(dir).unwrap() {
            let entry = entry.unwrap();
            if entry.file_type().unwrap().is_dir() {
                stack.push(entry.path());
            } else {
                out.push((
                    entry
                        .path()
                        .strip_prefix(root)
                        .unwrap()
                        .to_string_lossy()
                        .into_owned(),
                    fs::read(entry.path()).unwrap(),
                ));
            }
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

#[tokio::test]
async fn trash_is_recoverable_until_purged_and_receipts_remain_auditable() {
    let cfg = config();
    let (_dir, studio) = workspace(&cfg);
    profile(&studio, &[AI_TUTORIAL, HOT_NEWS], true);
    let p = studio
        .create_project(request(
            "用 AI 梳理会议要点",
            "recover-me",
            Some(AI_TUTORIAL),
        ))
        .await
        .unwrap();
    let p = studio.generate_script(&p.id).await.unwrap();
    let dir = studio.project_directory(&p.id).unwrap();
    fs::create_dir_all(dir.join("renders")).unwrap();
    fs::write(dir.join("renders/video.mp4"), b"fixture video bytes").unwrap();
    fs::write(dir.join("cover.png"), b"fixture cover bytes").unwrap();
    let original = tree_bytes(&dir);
    let manifest = fs::read(dir.join("project.json")).unwrap();

    // Purging an active project is never allowed, even when called directly.
    assert!(matches!(
        studio.purge_project(&p.id),
        Err(FrameError::NotFound(_))
    ));
    assert!(dir.is_dir());

    studio.trash_project(&p.id).unwrap();
    assert!(studio.list_projects().unwrap().is_empty());
    assert_eq!(studio.list_trash().unwrap().len(), 1);
    assert_eq!(studio.stats().unwrap().trashed_projects, 1);
    assert!(matches!(
        studio.load_project(&p.id),
        Err(FrameError::NotFound(_))
    ));
    assert!(!dir.exists());
    assert_eq!(
        tree_bytes(&studio.root().join("trash/projects").join(&p.id)),
        original
    );
    assert!(
        studio.generate_script(&p.id).await.is_err(),
        "trash is not an editing shortcut"
    );
    // Recoverable projects still own their account references.
    assert!(matches!(
        studio.remove_account("douyin-ai"),
        Err(FrameError::Conflict(_))
    ));

    studio.restore_project(&p.id).unwrap();
    assert_eq!(studio.list_projects().unwrap().len(), 1);
    assert!(studio.list_trash().unwrap().is_empty());
    assert_eq!(tree_bytes(&dir), original);
    assert_eq!(fs::read(dir.join("project.json")).unwrap(), manifest);

    studio.trash_project(&p.id).unwrap();
    studio.purge_project(&p.id).unwrap();
    assert!(studio.list_trash().unwrap().is_empty());
    assert!(studio.list_projects().unwrap().is_empty());
    assert!(!dir.exists());
    assert!(!studio.root().join("trash/projects").join(&p.id).exists());
    assert!(matches!(
        studio.restore_project(&p.id),
        Err(FrameError::NotFound(_))
    ));
    assert!(matches!(
        studio.purge_project(&p.id),
        Err(FrameError::NotFound(_))
    ));

    // Even a submitted project can be binned. Its receipt is retained through
    // purge; deleting local files never claims to remove a platform post.
    let published = studio
        .create_project(request("AI 热点怎么核验", "published", Some(AI_TUTORIAL)))
        .await
        .unwrap();
    let mut receipt: Publication = serde_json::from_value(json!({
        "id":"pub-keep", "project_id":published.id, "platform":"command", "account_id":"douyin-ai",
        "title":"已提交的测试作品", "description":"receipt fixture", "tags":[], "visibility":"private",
        "status":"submitted", "idempotency_key":"fixture-keep", "snapshot_hash":"hash",
        "remote_id":"remote-keep", "url":"https://example.invalid/post", "created_at":"", "updated_at":""
    })).unwrap();
    studio.store().insert_publication(&receipt).unwrap();
    studio.trash_project(&published.id).unwrap();
    let listed = studio.list_trash().unwrap();
    assert!(listed.iter().any(|x| x.id == published.id));
    studio.purge_project(&published.id).unwrap();
    receipt.updated_at = "retained".into();
    let receipts = studio.list_publications(Some(&published.id)).unwrap();
    assert_eq!(receipts.len(), 1);
    assert_eq!(receipts[0].remote_id.as_deref(), Some("remote-keep"));
    assert_eq!(
        receipts[0].url.as_deref(),
        Some("https://example.invalid/post")
    );
}

#[tokio::test]
async fn offline_managed_plan_creates_ai_directional_projects_with_spoken_end_card() {
    let cfg = config();
    let (_dir, studio) = workspace(&cfg);
    profile(&studio, &[AI_TUTORIAL], true);
    let mut data = json!({
        "account_id":"douyin-ai", "goal":"分享 AI 实操", "brief":"",
        "metric":"followers", "baseline":0, "target":100, "daily_cap":1,
        "deadline": chrono::Local::now().date_naive() + chrono::Days::new(6)
    });
    data["auto_produce"] = json!(true);
    data["track_own"] = json!(false);
    let order = studio.evaluate_mandate(data).await.unwrap();
    studio
        .mandate_action(
            &order.id,
            "confirm",
            json!({"revision":order.revision,"confirmed":true}),
        )
        .unwrap();
    let result = studio.run_mandate(&order.id).await.unwrap();
    assert!(result.error.is_empty(), "{}", result.error);
    let day = result.days.last().unwrap();
    assert_eq!(day.topics.len(), 1);
    assert!(
        day.topics[0].starts_with("AI 实用教程："),
        "{}",
        day.topics[0]
    );
    let project: Project = studio.load_project(&day.projects[0]).unwrap();
    assert_eq!(project.direction.as_deref(), Some(AI_TUTORIAL));
    let script = project.script.unwrap();
    assert_eq!(script.scenes.last().unwrap().narration, PROMO_LINE);
    assert!(project.artifacts.video.is_some());
    assert!(day.production_completed.contains(&project.id));
}

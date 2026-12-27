//! Asset scope enforcement and local knowledge retrieval tests.
//! These are deterministic and never call an external network or model.

use frameflow_app::{
    AddAccountRequest, CreateProjectRequest, IngestAssetRequest, KnowledgeSearchRequest,
    KnowledgeWriteRequest, StudioService, UpdateAssetScopeRequest,
};
use frameflow_core::config::{AiProviderKind, AppConfig, TtsProviderKind};
use frameflow_core::error::FrameError;
use frameflow_core::models::{AssetFilter, AssetScope};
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
    config.publishers.douyin.enabled = false;
    config.jianying.enabled = false;
    config
}

fn open_workspace(config: &AppConfig) -> (TempDir, StudioService) {
    let dir = tempfile::tempdir().unwrap();
    config.save(&dir.path().join("config.toml")).unwrap();
    let service = StudioService::open(dir.path()).unwrap();
    (dir, service)
}

fn add_account(service: &StudioService, id: &str, name: &str) {
    service
        .add_account(AddAccountRequest {
            display_name: name.into(),
            external_id: None,
            account_id: Some(id.into()),
        })
        .unwrap();
}

async fn create_project(
    service: &StudioService,
    slug: &str,
    accounts: &[&str],
) -> frameflow_core::models::Project {
    service
        .create_project(CreateProjectRequest {
            topic: format!("测试项目 {slug}"),
            slug: Some(slug.into()),
            name: None,
            script: None,
            theme: None,
            width: None,
            height: None,
            fps: None,
            target_account_ids: accounts.iter().map(|id| id.to_string()).collect(),
            direction: None,
        })
        .await
        .unwrap()
}

fn write_text(dir: &TempDir, name: &str, content: &str) -> std::path::PathBuf {
    let path = dir.path().join(name);
    std::fs::write(&path, content).unwrap();
    path
}

fn write_png(dir: &TempDir, name: &str, rgb: [u8; 3]) -> std::path::PathBuf {
    let path = dir.path().join(name);
    let image = image::RgbImage::from_pixel(96, 128, image::Rgb(rgb));
    image.save(&path).unwrap();
    path
}

fn ingest(
    service: &StudioService,
    path: &std::path::Path,
    name: &str,
    kind: Option<frameflow_core::models::AssetKind>,
    tags: &[&str],
    scope: Option<AssetScope>,
    scope_ids: &[&str],
) -> frameflow_core::models::Asset {
    service
        .ingest_asset(IngestAssetRequest {
            path: path.to_path_buf(),
            name: Some(name.into()),
            kind,
            tags: tags.iter().map(|tag| tag.to_string()).collect(),
            license: Some("自制".into()),
            source_url: None,
            scope,
            scope_ids: Some(scope_ids.iter().map(|id| id.to_string()).collect()),
        })
        .unwrap()
        .asset
}

#[tokio::test]
async fn storyboard_binding_is_atomic_and_requires_the_entire_audience() {
    let (dir, service) = open_workspace(&test_config());
    add_account(&service, "douyin-a", "矩阵号 A");
    add_account(&service, "douyin-b", "矩阵号 B");
    let p = create_project(&service, "multi", &["douyin-a", "douyin-b"]).await;
    let file = write_png(&dir, "private.png", [22, 44, 118]);
    let asset = ingest(
        &service,
        &file,
        "仅 A 使用",
        None,
        &[],
        Some(AssetScope::Accounts),
        &["douyin-a"],
    );
    assert!(service
        .available_assets_for_project(&p.id)
        .unwrap()
        .is_empty());
    let duplicate = service.ingest_asset(IngestAssetRequest {
        path: file,
        name: None,
        kind: None,
        tags: vec![],
        license: None,
        source_url: None,
        scope: Some(AssetScope::Global),
        scope_ids: None,
    });
    assert!(matches!(duplicate, Err(FrameError::Conflict(_))));
    assert_eq!(
        service.store().get_asset(&asset.id).unwrap().unwrap().scope,
        AssetScope::Accounts
    );
    let key = frameflow_core::util::stable_json_hash(&p).unwrap();
    let mut script = frameflow_core::sample::sample_script();
    script.scenes[0].visual_asset = Some(asset.id.clone());
    assert!(service
        .edit_storyboard(&p.id, script.clone(), Some((&key, None)))
        .is_err());
    service
        .update_asset_scope(
            &asset.id,
            &UpdateAssetScopeRequest {
                scope: AssetScope::Accounts,
                scope_ids: p.target_account_ids.clone(),
            },
        )
        .unwrap();
    assert!(service
        .edit_storyboard(&p.id, script.clone(), Some((&key, Some(asset.id.clone()))))
        .is_err());
    assert_eq!(service.load_project(&p.id).unwrap(), p);
    let audio = dir.path().join("track.wav");
    frameflow_adapters::tts::write_silent_wav(&audio, 1.0).unwrap();
    let track = ingest(
        &service,
        &audio,
        "测试配乐",
        Some(frameflow_core::models::AssetKind::Music),
        &[],
        None,
        &[],
    );
    let edit = service
        .edit_storyboard(&p.id, script.clone(), Some((&key, Some(track.id.clone()))))
        .unwrap();
    assert_eq!(edit.style.bgm_asset_id, Some(track.id));
    assert!(service
        .edit_storyboard(&p.id, script.clone(), Some((&key, None)))
        .is_err());
    let revision = frameflow_core::util::stable_json_hash(&edit).unwrap();
    let report = service.produce_project(&p.id, false).await.unwrap();
    assert!(report.qa_passed && report.ai_review_ok);
    assert!(report.project.qa.as_ref().unwrap().checks.iter().any(|c| c.id == "cut_audio" && !c.passed && c.severity == frameflow_core::models::QaSeverity::Warning));
    assert!(service
        .review_at_revision(
            &p.id,
            frameflow_core::models::HumanDecision::Approved,
            None,
            None,
            Some(&revision)
        )
        .is_err());
    let same = service.update_script(&p.id, script).unwrap();
    assert!(same.review.ai.is_some() && same.artifacts.video.is_some());
    assert_eq!(
        service.asset_thumbnail(&asset.id).unwrap()[..8],
        *b"\x89PNG\r\n\x1a\n"
    );
}

#[tokio::test]
async fn asset_scope_is_enforced_for_listing_editing_accounts_and_rendering() {
    let config = test_config();
    let (dir, service) = open_workspace(&config);
    add_account(&service, "douyin-a", "矩阵号 A");
    add_account(&service, "douyin-b", "矩阵号 B");
    let p1 = create_project(&service, "p1", &["douyin-a"]).await;
    let p2 = create_project(&service, "p2", &["douyin-b"]).await;
    assert_eq!(p1.id, "p1");
    assert_eq!(p2.id, "p2");

    let source = write_text(&dir, "brand-cover.txt", "品牌色卡：暖纸色与朱砂红。");
    let source_p1 = write_png(&dir, "p1-only.png", [244, 240, 232]);
    let source_p2 = write_png(&dir, "p2-only.png", [227, 93, 63]);
    let source_b = write_text(&dir, "b-only.txt", "B 号专用素材内容");
    let global = ingest(
        &service,
        &source,
        "全局素材",
        None,
        &["品牌"],
        Some(AssetScope::Global),
        &[],
    );
    let only_p1 = ingest(
        &service,
        &source_p1,
        "P1 专用",
        None,
        &["项目"],
        Some(AssetScope::Projects),
        &["p1"],
    );
    let only_p2 = ingest(
        &service,
        &source_p2,
        "P2 专用",
        None,
        &["项目"],
        Some(AssetScope::Projects),
        &["p2"],
    );
    let only_b = ingest(
        &service,
        &source_b,
        "B 号专用",
        None,
        &["账号"],
        Some(AssetScope::Accounts),
        &["douyin-b"],
    );

    let ids = |assets: Vec<frameflow_core::models::Asset>| -> Vec<String> {
        let mut ids: Vec<String> = assets.into_iter().map(|asset| asset.id).collect();
        ids.sort();
        ids
    };
    let mut expected_p1 = vec![global.id.clone(), only_p1.id.clone()];
    expected_p1.sort();
    assert_eq!(
        ids(service
            .list_assets(&AssetFilter {
                project_id: Some("p1".into()),
                ..Default::default()
            })
            .unwrap()),
        expected_p1,
        "p1 sees global + p1-scoped only"
    );
    let mut expected_p2 = vec![global.id.clone(), only_p2.id.clone(), only_b.id.clone()];
    expected_p2.sort();
    assert_eq!(
        ids(service
            .list_assets(&AssetFilter {
                project_id: Some("p2".into()),
                ..Default::default()
            })
            .unwrap()),
        expected_p2,
        "p2 sees global + p2-scoped + its account's assets"
    );
    // Unfiltered listing is the management view and still returns everything.
    assert_eq!(
        service.list_assets(&AssetFilter::default()).unwrap().len(),
        4
    );
    assert_eq!(service.available_assets_for_project("p1").unwrap().len(), 2);

    // Unknown scope targets are rejected at ingestion time.
    let bad_file = write_text(&dir, "bad-scope.txt", "用于测试无效范围的文件");
    let bad_scope = service.ingest_asset(IngestAssetRequest {
        path: bad_file,
        name: None,
        kind: None,
        tags: vec![],
        license: None,
        source_url: None,
        scope: Some(AssetScope::Projects),
        scope_ids: Some(vec!["no-such-project".into()]),
    });
    assert!(
        matches!(bad_scope, Err(FrameError::Validation(_))),
        "unexpected: {bad_scope:?}"
    );
    let bad_scope2 = service.ingest_asset(IngestAssetRequest {
        path: source.clone(),
        name: None,
        kind: None,
        tags: vec![],
        license: None,
        source_url: None,
        scope: Some(AssetScope::Accounts),
        scope_ids: Some(vec![]),
    });
    assert!(matches!(bad_scope2, Err(FrameError::Validation(_))));

    // A project script may only reference assets in its scope.
    let mut script = frameflow_core::sample::sample_script();
    script.scenes[0].visual_asset = Some(only_p2.id.clone());
    let err = service.update_script("p1", script).unwrap_err();
    assert!(matches!(err, FrameError::Conflict(_)), "unexpected: {err}");
    assert!(err.to_string().contains("适用范围"), "{err}");

    // Creating a project with an imported script referencing an out-of-scope asset fails before writing files.
    let mut bad_script = frameflow_core::sample::sample_script();
    bad_script.scenes[0].visual_asset = Some(only_p2.id.clone());
    let created = service
        .create_project(CreateProjectRequest {
            topic: "越权素材".into(),
            slug: Some("p3".into()),
            name: None,
            script: Some(bad_script),
            theme: None,
            width: None,
            height: None,
            fps: None,
            target_account_ids: vec!["douyin-a".into()],
            direction: None,
        })
        .await;
    assert!(
        matches!(created, Err(FrameError::Conflict(_))),
        "unexpected: {created:?}"
    );
    assert!(!service.project_directory("p3").unwrap().exists());

    // Valid asset: p1 references only_p1 and produces a real video.
    let mut script = frameflow_core::sample::sample_script();
    script.scenes[0].visual_asset = Some(only_p1.id.clone());
    service.update_script("p1", script).unwrap();
    let report = service.produce_project("p1", false).await.unwrap();
    assert!(report.qa_passed, "asset-backed sample should pass QA");
    assert!(report.project.artifacts.video.is_some());

    // Narrowing a scope that would orphan an existing reference is refused.
    let narrow = service.update_asset_scope(
        &only_p1.id,
        &UpdateAssetScopeRequest {
            scope: AssetScope::Projects,
            scope_ids: vec!["p2".into()],
        },
    );
    assert!(
        matches!(narrow, Err(FrameError::Conflict(_))),
        "unexpected: {narrow:?}"
    );
    // Changing target accounts can also invalidate account-scoped assets.
    let source_a = write_png(&dir, "a-only.png", [16, 35, 51]);
    let account_asset_for_a = ingest(
        &service,
        &source_a,
        "仅 A 号",
        None,
        &["账号"],
        Some(AssetScope::Accounts),
        &["douyin-a"],
    );
    let mut script = service.load_project("p1").unwrap().script.unwrap();
    script.scenes[0].visual_asset = Some(account_asset_for_a.id.clone());
    service.update_script("p1", script).unwrap();
    let changed = service.set_project_accounts("p1", &["douyin-b".into()]);
    assert!(
        matches!(changed, Err(FrameError::Conflict(_))),
        "unexpected: {changed:?}"
    );
    // Removing the reference lets the scope change succeed.
    let mut script = service.load_project("p1").unwrap().script.unwrap();
    script.scenes[0].visual_asset = None;
    service.update_script("p1", script).unwrap();
    let changed = service
        .set_project_accounts("p1", &["douyin-b".into()])
        .unwrap();
    assert_eq!(changed.target_account_ids, vec!["douyin-b".to_string()]);
    let updated = service
        .update_asset_scope(
            &only_p1.id,
            &UpdateAssetScopeRequest {
                scope: AssetScope::Projects,
                scope_ids: vec!["p2".into()],
            },
        )
        .unwrap();
    assert_eq!(updated.scope_ids, vec!["p2".to_string()]);

    // Accounts referenced only by an asset scope cannot be removed.
    let removed = service.remove_account("douyin-a");
    assert!(
        matches!(removed, Err(FrameError::Conflict(_))),
        "unexpected: {removed:?}"
    );
    assert!(removed.unwrap_err().to_string().contains("素材"));
}

#[tokio::test]
async fn legacy_assets_without_scope_rows_default_to_global() {
    let config = test_config();
    let (dir, service) = open_workspace(&config);
    let source = write_text(&dir, "legacy.txt", "legacy content");
    let asset = ingest(&service, &source, "旧素材", None, &[], None, &[]);
    assert_eq!(asset.scope, AssetScope::Global);
    drop(service);
    // Simulate an old workspace created before asset_scopes existed.
    let db = rusqlite::Connection::open(dir.path().join("data").join("frameflow.db")).unwrap();
    db.execute("DELETE FROM asset_scopes", []).unwrap();
    drop(db);
    let reopened = StudioService::open(dir.path()).unwrap();
    let loaded = reopened.store().get_asset(&asset.id).unwrap().unwrap();
    assert_eq!(loaded.scope, AssetScope::Global);
    assert!(loaded.scope_ids.is_empty());
    assert_eq!(
        reopened
            .available_assets_for_project("anything")
            .unwrap_err()
            .code(),
        "NOT_FOUND"
    );
}

#[tokio::test]
async fn knowledge_cards_are_scoped_searchable_and_citable() {
    let config = test_config();
    let (dir, service) = open_workspace(&config);
    add_account(&service, "douyin-a", "矩阵号 A");
    add_account(&service, "douyin-b", "矩阵号 B");
    create_project(&service, "p1", &["douyin-a"]).await;
    create_project(&service, "p2", &["douyin-b"]).await;

    let brand = service
        .create_knowledge(&KnowledgeWriteRequest {
            title: "品牌口吻".into(),
            body: "先给结论，再给依据。语气克制，少用形容词，不承诺收益。".into(),
            tags: vec!["品牌".into(), "口播".into()],
            source_url: Some("https://example.invalid/brand-guide".into()),
            linked_asset_id: None,
            scope: AssetScope::Global,
            scope_ids: vec![],
        })
        .unwrap();
    let p1_card = service
        .create_knowledge(&KnowledgeWriteRequest {
            title: "P1 产品参数".into(),
            body: "本项目产品主打三分钟自动成片，支持多账号审核流程。".into(),
            tags: vec!["产品".into()],
            source_url: None,
            linked_asset_id: None,
            scope: AssetScope::Projects,
            scope_ids: vec!["p1".into()],
        })
        .unwrap();
    let b_card = service
        .create_knowledge(&KnowledgeWriteRequest {
            title: "B 号人设".into(),
            body: "B 号面向本地生活商家，口播更短更直接。".into(),
            tags: vec!["人设".into()],
            source_url: None,
            linked_asset_id: None,
            scope: AssetScope::Accounts,
            scope_ids: vec!["douyin-b".into()],
        })
        .unwrap();
    let guide = write_text(
        &dir,
        "visual-guide.md",
        "# 主视觉规范\n\n品牌色卡使用暖纸色 #f4f0e8 与朱砂红 #e35d3f。\n\n所有封面保留充足留白，主标题最多两行。",
    );
    let guide_asset = ingest(
        &service,
        &guide,
        "主视觉规范文档",
        None,
        &["品牌", "视觉"],
        Some(AssetScope::Global),
        &[],
    );
    let linked_card = service
        .create_knowledge(&KnowledgeWriteRequest {
            title: "封面留白规则".into(),
            body: "标题最多两行，四周保留安全边距。".into(),
            tags: vec!["视觉".into()],
            source_url: None,
            linked_asset_id: Some(guide_asset.id.clone()),
            scope: AssetScope::Global,
            scope_ids: vec![],
        })
        .unwrap();

    // Without a project only global material is searched.
    let global_hits = service
        .search_knowledge(&KnowledgeSearchRequest {
            query: "口播 品牌".into(),
            project_id: None,
            limit: Some(20),
        })
        .unwrap();
    let global_ids: Vec<&str> = global_hits.hits.iter().map(|hit| hit.id.as_str()).collect();
    assert!(global_ids.contains(&brand.id.as_str()), "{global_ids:?}");
    assert!(
        !global_ids
            .iter()
            .any(|id| id.contains(&p1_card.id) || id.contains(&b_card.id)),
        "scoped cards leaked into unscoped search: {global_ids:?}"
    );
    // Graph expansion may surface the global visual guide via the shared tag
    // "品牌"; regardless, nothing project/account scoped may appear.
    let allowed_global: Vec<String> = vec![
        brand.id.clone(),
        guide_asset.id.clone(),
        format!("asset:{}", guide_asset.id),
        linked_card.id.clone(),
    ];
    assert!(
        global_ids
            .iter()
            .all(|id| allowed_global.iter().any(|allowed| allowed == id)),
        "unexpected global-scope hits: {global_ids:?}"
    );
    assert!(global_hits
        .hits
        .iter()
        .all(|hit| hit.scope == AssetScope::Global));

    // Project p1 sees global + p1-scoped, not p2/B-scoped.
    let p1_hits = service
        .search_knowledge(&KnowledgeSearchRequest {
            query: "产品参数 三分钟自动成片".into(),
            project_id: Some("p1".into()),
            limit: Some(20),
        })
        .unwrap();
    assert_eq!(
        p1_hits.hits.first().map(|hit| hit.id.as_str()),
        Some(p1_card.id.as_str())
    );
    assert!(p1_hits.hits.iter().all(|hit| hit.id != b_card.id));
    // Project p2 sees the account-scoped B card and not the p1-scoped card.
    let p2_hits = service
        .search_knowledge(&KnowledgeSearchRequest {
            query: "本地生活商家 人设".into(),
            project_id: Some("p2".into()),
            limit: Some(20),
        })
        .unwrap();
    assert_eq!(
        p2_hits.hits.first().map(|hit| hit.id.as_str()),
        Some(b_card.id.as_str())
    );
    assert!(p2_hits.hits.iter().all(|hit| hit.id != p1_card.id));
    // A project without matching scoped cards still gets global knowledge.
    let brand_hits = service
        .search_knowledge(&KnowledgeSearchRequest {
            query: "口播 语气 结论".into(),
            project_id: Some("p1".into()),
            limit: Some(20),
        })
        .unwrap();
    assert!(brand_hits.hits.iter().any(|hit| hit.id == brand.id));

    // Asset text content is indexed: a query on the markdown body finds the asset document.
    let doc_hits = service
        .search_knowledge(&KnowledgeSearchRequest {
            query: "暖纸色 朱砂红 安全边距".into(),
            project_id: Some("p1".into()),
            limit: Some(10),
        })
        .unwrap();
    assert!(
        doc_hits
            .hits
            .iter()
            .any(|hit| hit.id == format!("asset:{}", guide_asset.id)),
        "asset document text should be searchable"
    );
    let asset_hit = doc_hits
        .hits
        .iter()
        .find(|hit| hit.id == format!("asset:{}", guide_asset.id))
        .unwrap();
    assert_eq!(asset_hit.source_type, "asset");
    assert_eq!(asset_hit.asset_id.as_deref(), Some(guide_asset.id.as_str()));
    // Graph expansion: a card linked to the matched asset can surface with related_to.
    assert!(
        doc_hits.hits.iter().any(|hit| hit.id == linked_card.id),
        "linked card should be expanded from the asset seed"
    );

    // Context bundle is numbered, citable and carries scope/source metadata.
    assert!(p1_hits.context.starts_with("[1] "));
    assert!(p1_hits.context.contains("摘录："));
    assert!(!p1_hits.context.contains(&b_card.body));
    assert!(brand_hits
        .context
        .contains("https://example.invalid/brand-guide"));

    // Update, validation and delete.
    let updated = service
        .update_knowledge(
            &p1_card.id,
            &KnowledgeWriteRequest {
                title: "P1 产品参数（更新）".into(),
                body: "更新后的正文：支持本地混合检索。".into(),
                tags: vec!["产品".into()],
                source_url: None,
                linked_asset_id: None,
                scope: AssetScope::Projects,
                scope_ids: vec!["p1".into()],
            },
        )
        .unwrap();
    assert_eq!(updated.title, "P1 产品参数（更新）");
    assert_eq!(updated.created_at, p1_card.created_at);
    let empty = service.create_knowledge(&KnowledgeWriteRequest {
        title: " ".into(),
        body: "x".into(),
        tags: vec![],
        source_url: None,
        linked_asset_id: None,
        scope: AssetScope::Global,
        scope_ids: vec![],
    });
    assert!(matches!(empty, Err(FrameError::Validation(_))));
    let missing_asset = service.create_knowledge(&KnowledgeWriteRequest {
        title: "t".into(),
        body: "b".into(),
        tags: vec![],
        source_url: None,
        linked_asset_id: Some("asset-nope".into()),
        scope: AssetScope::Global,
        scope_ids: vec![],
    });
    assert!(matches!(missing_asset, Err(FrameError::Validation(_))));
    let missing_scope = service.create_knowledge(&KnowledgeWriteRequest {
        title: "t".into(),
        body: "b".into(),
        tags: vec![],
        source_url: None,
        linked_asset_id: None,
        scope: AssetScope::Projects,
        scope_ids: vec!["nope".into()],
    });
    assert!(matches!(missing_scope, Err(FrameError::Validation(_))));
    service.delete_knowledge(&p1_card.id).unwrap();
    assert!(service
        .list_knowledge(Some("p1"))
        .unwrap()
        .iter()
        .all(|entry| entry.id != p1_card.id));
    // Deleting a linked asset clears the card link but keeps the card.
    service.remove_asset(&guide_asset.id).unwrap();
    assert_eq!(
        service
            .get_knowledge(&linked_card.id)
            .unwrap()
            .linked_asset_id,
        None
    );
    let _ = dir;
}

#[tokio::test]
async fn script_generation_uses_project_scoped_knowledge_for_llm_providers() {
    // The built-in outline provider ignores knowledge (no LLM call), but the
    // retrieval step must not fail and must not leak scoped data across projects.
    let config = test_config();
    let (_dir, service) = open_workspace(&config);
    add_account(&service, "douyin-a", "矩阵号 A");
    create_project(&service, "p1", &["douyin-a"]).await;
    service
        .create_knowledge(&KnowledgeWriteRequest {
            title: "产品卖点".into(),
            body: "三分钟自动成片，多账号独立发布回执。".into(),
            tags: vec!["产品".into()],
            source_url: None,
            linked_asset_id: None,
            scope: AssetScope::Projects,
            scope_ids: vec!["p1".into()],
        })
        .unwrap();
    let project = service.load_project("p1").unwrap();
    let context = service
        .knowledge_context_for_project(&project, "三分钟 自动成片", 6)
        .unwrap();
    assert!(context.as_deref().unwrap_or("").contains("产品卖点"));
    let generated = service.generate_script("p1").await.unwrap();
    assert!(generated.script.is_some());
    assert_eq!(generated.stage, frameflow_core::models::Stage::Scripted);
}

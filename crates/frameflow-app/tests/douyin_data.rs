//! Official CLI data contract. Every CLI here is a local fixture process;
//! no installed account is touched and no TikHub or model HTTP endpoint is called.
use frameflow_app::{StudioService, TikhubQueryRequest};
use frameflow_core::config::{AiProviderKind, AppConfig, TtsProviderKind};
use frameflow_core::error::FrameError;
use serde_json::{json, Value};
use std::fs;

fn config() -> AppConfig {
    let mut cfg = AppConfig::default();
    cfg.ai.provider = AiProviderKind::Builtin;
    cfg.tts.provider = TtsProviderKind::Silence;
    cfg.publishers.douyin.enabled = false;
    cfg.publishers.external.enabled = false;
    cfg.jianying.enabled = false;
    cfg.tikhub.api_key_env = "FRAMEFLOW_TEST_OWN_NO_TIKHUB_KEY".into();
    cfg.tikhub.base_url = "http://127.0.0.1:1".into();
    cfg
}

fn fixture(response: Value) -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let script = dir.path().join("fake-douyin.cjs");
    let reply = dir.path().join("reply.json");
    let calls = dir.path().join("calls.txt");
    fs::write(&reply, response.to_string()).unwrap();
    let lines = [
        "const fs = require('node:fs');",
        "fs.appendFileSync(process.argv[2], process.argv.slice(4).join(' ') + '\\n');",
        "const r = JSON.parse(fs.readFileSync(process.argv[3], 'utf8'));",
        "if (r.stderr) process.stderr.write(r.stderr);",
        "process.stdout.write(JSON.stringify(r));",
    ];
    fs::write(&script, lines.join("\n")).unwrap();
    let mut cfg = config();
    cfg.publishers.douyin.program =
        Some(std::env::var("FRAMEFLOW_TEST_NODE").unwrap_or_else(|_| "node.exe".into()));
    cfg.publishers.douyin.prefix_args = vec![
        script.to_string_lossy().to_string(),
        calls.to_string_lossy().to_string(),
        reply.to_string_lossy().to_string(),
    ];
    cfg.publishers.douyin.timeout_secs = 8;
    cfg.save(&dir.path().join("config.toml")).unwrap();
    (dir, calls)
}

fn own_reply(items: Value, more: bool) -> Value {
    json!({"ok":true,"data":{"err_no":0,"data":{"AwemeList":items,"HasMore":more,"FilterReason":{}}}})
}

fn work(id: &str, title: &str) -> Value {
    json!({"ItemInfo":{"BaseInfo":{"Id":id,"ItemTitle":title,"Desc":format!("{title} 的完整文案"),"CreateTime":1797559769_i64},
        "StatisticsInfo":{"DiggCountI64":6,"CommentCountI64":1,"ShareCountI64":2,"CollectCountI64":3},
        "VideoInfo":{"Cover":{"UrlList":["https://example.test/cover.jpg"]}}},
        "RelatedUserInfo":{"x":{"BaseInfo":{"OpenId":"_000_owner","Nickname":"自有账号"}}}})
}

fn service_at(dir: &tempfile::TempDir) -> StudioService {
    StudioService::open(dir.path()).unwrap()
}

#[tokio::test]
async fn own_works_and_favorites_use_official_cli_without_tikhub_or_network() {
    let (dir, calls) = fixture(own_reply(
        json!([work("7720460393776287027", "自有标题")]),
        false,
    ));
    let service = service_at(&dir);
    assert!(!service.tikhub_status().unwrap().configured);
    let view = service.refresh_own_data("works", 20).await.unwrap();
    assert_eq!(view.works.as_ref().unwrap().items[0].title, "自有标题");
    assert_eq!(view.status.work_count, 1);
    assert_eq!(view.works.as_ref().unwrap().items[0].likes, Some(6));
    assert_eq!(view.works.as_ref().unwrap().items[0].views, None);
    assert_eq!(view.status.missing_metrics, vec!["播放量", "粉丝净增"]);
    assert_eq!(service.tikhub_status().unwrap().cache_entries, 0);
    // Reopen reads cache; no second CLI invocation until explicit refresh.
    drop(service);
    let service = service_at(&dir);
    let saved = service.own_data().unwrap();
    assert_eq!(saved.works.as_ref().unwrap().items.len(), 1);
    assert_eq!(saved.status.work_count, 1);
    let logged = fs::read_to_string(&calls).unwrap();
    assert!(
        logged.contains("video list --count 20"),
        "logged: {logged:?}"
    );
    assert_eq!(service.clear_own_data().unwrap(), 1);
    assert!(service.own_data().unwrap().works.is_none());
}

#[tokio::test]
async fn tikhub_never_enables_without_key_even_with_cached_external_results() {
    let (dir, _) = fixture(own_reply(json!([]), false));
    let service = service_at(&dir);
    let request = TikhubQueryRequest {
        operation: "video".into(),
        aweme_id: Some("7448118827402972455".into()),
        refresh: false,
        ..Default::default()
    };
    // Missing key must fail closed; the same contract is also covered with a
    // real seeded cache in the dedicated TikHub tests.
    let env = "FRAMEFLOW_TEST_OWN_NO_TIKHUB_KEY";
    std::env::set_var(env, "local-fixture");
    let status = service.tikhub_status().unwrap();
    assert!(status.configured);
    std::env::remove_var(env);
    assert!(!service.tikhub_status().unwrap().configured);
    assert!(matches!(
        service.tikhub_lookup(request.clone()).await.unwrap_err(),
        FrameError::Capability(_)
    ));
    assert!(matches!(
        service.external_lookup(request).await.unwrap_err(),
        FrameError::Capability(_)
    ));
}

#[tokio::test]
async fn own_favorites_are_a_separate_read_and_failed_refresh_preserves_snapshot() {
    let (dir, _) = fixture(json!({"ok":true,"data":{"data":{"Items":[
        {"ItemInfo":{"BaseInfo":{"Id":7719122650081152283_i64,"ItemTitle":"收藏的公开作品","Desc":"学习参考","CreateTime":1797248304_i64},
         "StatisticsInfo":{"DiggCountI64":11,"CommentCountI64":2},"VideoInfo":{"Cover":{"UrlList":["https://example.test/f.jpg"]}}},
         "RelatedUserInfo":{"x":{"BaseInfo":{"OpenId":"other","Nickname":"别的作者"}}}}
    ]}}}));
    let service = service_at(&dir);
    let view = service.refresh_own_data("favorites", 10).await.unwrap();
    assert_eq!(
        view.favorites.as_ref().unwrap().items[0].title,
        "收藏的公开作品"
    );
    assert!(
        view.works.is_none(),
        "favorites must not be presented as your own works"
    );
    let previous = service.own_data().unwrap().favorites.unwrap();
    fs::write(
        dir.path().join("reply.json"),
        r#"{"ok":false,"error":{"message":"insufficient scope"}}"#,
    )
    .unwrap();
    assert!(service.refresh_own_data("favorites", 10).await.is_err());
    let retained = service.own_data().unwrap().favorites.unwrap();
    assert_eq!(retained.items[0].title, previous.items[0].title);
    assert_eq!(retained.fetched_at, previous.fetched_at);
}

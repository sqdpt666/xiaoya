//! Real local HTTP mock tests for TikHub Douyin App V3 integration.
//! No request ever leaves the loopback interface and no real TikHub token is used.

use frameflow_app::{StudioService, TikhubQueryRequest};
use frameflow_core::config::{AiProviderKind, AppConfig, TtsProviderKind};
use frameflow_core::error::FrameError;
use serde_json::json;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

struct MockTikhub {
    base_url: String,
    requests: Arc<AtomicUsize>,
    raw_requests: Arc<Mutex<Vec<String>>>,
}

async fn start_mock(delay_ms: u64) -> MockTikhub {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let requests = Arc::new(AtomicUsize::new(0));
    let raw_requests = Arc::new(Mutex::new(Vec::new()));
    let server_requests = requests.clone();
    let server_raw = raw_requests.clone();
    tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                break;
            };
            let requests = server_requests.clone();
            let raw = server_raw.clone();
            tokio::spawn(async move {
                let mut buffer = Vec::new();
                let mut chunk = [0_u8; 2048];
                loop {
                    match socket.read(&mut chunk).await {
                        Ok(0) => break,
                        Ok(n) => {
                            buffer.extend_from_slice(&chunk[..n]);
                            if buffer.windows(4).any(|window| window == b"\r\n\r\n") {
                                break;
                            }
                        }
                        Err(_) => break,
                    }
                }
                let text = String::from_utf8_lossy(&buffer).to_string();
                raw.lock().unwrap().push(text);
                let sequence = requests.fetch_add(1, Ordering::SeqCst) + 1;
                if delay_ms > 0 {
                    tokio::time::sleep(Duration::from_millis(delay_ms)).await;
                }
                let body = serde_json::to_string(&json!({
                    "code": 200,
                    "request_id": format!("mock-request-{sequence}"),
                    "message": "Request successful. This request will incur a charge.",
                    "message_zh": "请求成功，本次请求将被计费。",
                    "data": {
                        "aweme_detail": {
                            "aweme_id": "7448118827402972455",
                            "desc": "mock tik-tok data for local cache test"
                        },
                        "sequence": sequence
                    }
                }))
                .unwrap();
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.as_bytes().len(),
                    body
                );
                let _ = socket.write_all(response.as_bytes()).await;
            });
        }
    });
    MockTikhub {
        base_url: format!("http://{address}"),
        requests,
        raw_requests,
    }
}

fn tikhub_config(env_name: &str, base_url: &str, ttl_secs: u64) -> AppConfig {
    let mut config = AppConfig::default();
    config.workspace_name = "TikHub 缓存测试".into();
    config.ai.provider = AiProviderKind::Builtin;
    config.tts.provider = TtsProviderKind::Silence;
    config.publishers.douyin.enabled = false;
    config.jianying.enabled = false;
    config.tikhub.enabled = true;
    config.tikhub.base_url = base_url.into();
    config.tikhub.api_key_env = env_name.into();
    config.tikhub.timeout_secs = 5;
    config.tikhub.cache_ttl_secs = ttl_secs;
    config
}

#[tokio::test]
async fn disabled_datasource_fails_closed_even_with_key_and_never_hits_upstream() {
    let mock = start_mock(0).await;
    let env_name = "FRAMEFLOW_TEST_TIKHUB_DISABLED_SWITCH_KEY";
    std::env::set_var(env_name, "mock-tikhub-token-disabled-switch");
    let dir = tempfile::tempdir().unwrap();
    let mut config = tikhub_config(env_name, &mock.base_url, 0);
    config.tikhub.enabled = false;
    config.save(&dir.path().join("config.toml")).unwrap();
    let service = StudioService::open(dir.path()).unwrap();
    let status = service.tikhub_status().unwrap();
    assert!(status.configured, "key detection is separate from consent");
    assert!(!status.enabled, "master switch must stay off by default");
    let error = service
        .tikhub_lookup(video_request("7448118827402972455", false))
        .await
        .unwrap_err();
    assert!(matches!(error, FrameError::Capability(_)), "{error}");
    assert!(error.to_string().contains("未开启"), "{error}");
    assert_eq!(mock.requests.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn default_app_config_keeps_paid_and_editor_channels_opt_in() {
    let config = AppConfig::default();
    assert!(!config.tikhub.enabled);
    assert!(!config.jianying.enabled);
    assert!(!config.jianying.allow_write_tools);
    assert!(!config.publishers.external.enabled);
    assert_eq!(
        config.research.source,
        frameflow_core::config::ResearchSourceKind::Builtin
    );
}

fn video_request(aweme_id: &str, refresh: bool) -> TikhubQueryRequest {
    TikhubQueryRequest {
        operation: "video".into(),
        aweme_id: Some(aweme_id.into()),
        refresh,
        ..Default::default()
    }
}

#[tokio::test]
async fn caches_locally_persists_across_reopen_and_only_refresh_calls_upstream() {
    let mock = start_mock(0).await;
    let env_name = "FRAMEFLOW_TEST_TIKHUB_CACHE_PERSIST_KEY";
    let token = "mock-tikhub-token-cache-persist";
    std::env::set_var(env_name, token);
    let dir = tempfile::tempdir().unwrap();
    let config = tikhub_config(env_name, &mock.base_url, 0);
    config.save(&dir.path().join("config.toml")).unwrap();
    let service = StudioService::open(dir.path()).unwrap();
    let status = service.tikhub_status().unwrap();
    assert!(status.configured);
    assert_eq!(status.cache_entries, 0);
    assert!(!serde_json::to_string(&status).unwrap().contains(token));

    let first = service
        .tikhub_lookup(video_request("7448118827402972455", false))
        .await
        .unwrap();
    assert!(!first.cached && first.fetched_now);
    assert_eq!(first.response["request_id"], "mock-request-1");
    assert_eq!(first.endpoint, "/api/v1/douyin/app/v3/fetch_one_video");
    assert!(first.age_secs.is_some());
    assert!(
        first.expires_at.is_none(),
        "TTL 0 means no automatic expiry"
    );
    assert_eq!(mock.requests.load(Ordering::SeqCst), 1);
    assert!(!serde_json::to_string(&first).unwrap().contains(token));
    // Authorization uses only the user's own env token; all App V3 calls are GET.
    let raw = mock.raw_requests.lock().unwrap()[0].to_lowercase();
    assert!(
        raw.starts_with("get /api/v1/douyin/app/v3/fetch_one_video?aweme_id=7448118827402972455 "),
        "{raw}"
    );
    assert!(
        raw.contains(&format!("authorization: bearer {}", token.to_lowercase())),
        "{raw}"
    );

    let second = service
        .tikhub_lookup(video_request("7448118827402972455", false))
        .await
        .unwrap();
    assert!(second.cached && !second.fetched_now);
    assert_eq!(second.response["request_id"], "mock-request-1");
    assert_eq!(second.fetched_at, first.fetched_at);
    assert_eq!(
        mock.requests.load(Ordering::SeqCst),
        1,
        "cache hit must not call TikHub again"
    );
    // Whitespace normalization shares the same cache entry.
    let normalized = service
        .tikhub_lookup(video_request(" 7448118827402972455 ", false))
        .await
        .unwrap();
    assert!(normalized.cached);
    assert_eq!(normalized.cache_key, first.cache_key);
    assert_eq!(mock.requests.load(Ordering::SeqCst), 1);

    // The cache is in SQLite, not in memory: a freshly opened service reuses it.
    drop(service);
    let reopened = StudioService::open(dir.path()).unwrap();
    let status = reopened.tikhub_status().unwrap();
    assert_eq!(status.cache_entries, 1);
    assert_eq!(status.recent_cache[0].operation, "video");
    let persisted = reopened
        .tikhub_lookup(video_request("7448118827402972455", false))
        .await
        .unwrap();
    assert!(persisted.cached);
    assert_eq!(persisted.response["request_id"], "mock-request-1");
    assert_eq!(mock.requests.load(Ordering::SeqCst), 1);

    // Explicit refresh is the only way to pay for the same info again.
    let refreshed = reopened
        .tikhub_lookup(video_request("7448118827402972455", true))
        .await
        .unwrap();
    assert!(!refreshed.cached && refreshed.fetched_now);
    assert_eq!(refreshed.response["request_id"], "mock-request-2");
    assert_eq!(mock.requests.load(Ordering::SeqCst), 2);
    let after_refresh = reopened
        .tikhub_lookup(video_request("7448118827402972455", false))
        .await
        .unwrap();
    assert!(after_refresh.cached);
    assert_eq!(after_refresh.response["request_id"], "mock-request-2");
    assert_eq!(mock.requests.load(Ordering::SeqCst), 2);

    // A different parameter/operation is a different cache key and allowed one fetch.
    let profile = reopened
        .tikhub_lookup(TikhubQueryRequest {
            operation: "user_profile".into(),
            sec_user_id: Some("MS4wLjABAAAA_cache_test_user".into()),
            ..Default::default()
        })
        .await
        .unwrap();
    assert!(!profile.cached && profile.fetched_now);
    assert_eq!(profile.response["request_id"], "mock-request-3");
    assert_eq!(
        profile.endpoint,
        "/api/v1/douyin/app/v3/handler_user_profile"
    );
    assert_eq!(reopened.tikhub_status().unwrap().cache_entries, 2);
    let requests = mock.raw_requests.lock().unwrap();
    assert!(requests[2]
        .to_lowercase()
        .starts_with("get /api/v1/douyin/app/v3/handler_user_profile?sec_user_id="));
    drop(requests);

    // Cache is explicit and observable; clearing it is audited and local-only.
    assert_eq!(reopened.tikhub_clear_cache().unwrap(), 2);
    assert_eq!(reopened.tikhub_cache_entries(20).unwrap().len(), 0);
    assert_eq!(
        mock.requests.load(Ordering::SeqCst),
        3,
        "clearing cache never calls upstream"
    );
    std::env::remove_var(env_name);
}

#[tokio::test]
async fn concurrent_identical_lookups_make_only_one_paid_request() {
    let mock = start_mock(250).await;
    let env_name = "FRAMEFLOW_TEST_TIKHUB_SINGLEFLIGHT_KEY";
    std::env::set_var(env_name, "mock-tikhub-token-singleflight");
    let dir = tempfile::tempdir().unwrap();
    let config = tikhub_config(env_name, &mock.base_url, 0);
    config.save(&dir.path().join("config.toml")).unwrap();
    let service = Arc::new(StudioService::open(dir.path()).unwrap());
    let request = video_request("7448118827402972455", false);
    let (first, second) = tokio::join!(
        service.tikhub_lookup(request.clone()),
        service.tikhub_lookup(request.clone())
    );
    let (first, second) = (first.unwrap(), second.unwrap());
    assert_eq!(
        mock.requests.load(Ordering::SeqCst),
        1,
        "two concurrent identical requests must share one fetch"
    );
    assert_eq!(first.response["request_id"], "mock-request-1");
    assert_eq!(second.response["request_id"], "mock-request-1");
    assert!(
        first.fetched_now ^ second.fetched_now,
        "exactly one caller performed the network fetch"
    );
    assert!(
        first.cached ^ second.cached,
        "the other caller reused the just-written cache"
    );
    assert_eq!(first.cache_key, second.cache_key);
    assert_eq!(service.tikhub_status().unwrap().cache_entries, 1);
    std::env::remove_var(env_name);
}

#[tokio::test]
async fn missing_token_fails_closed_without_network_but_cached_data_stays_readable() {
    let mock = start_mock(0).await;
    let env_name = "FRAMEFLOW_TEST_TIKHUB_MISSING_KEY_CASE";
    std::env::remove_var(env_name);
    let dir = tempfile::tempdir().unwrap();
    let config = tikhub_config(env_name, &mock.base_url, 0);
    config.save(&dir.path().join("config.toml")).unwrap();
    let service = StudioService::open(dir.path()).unwrap();
    assert!(!service.tikhub_status().unwrap().configured);
    let error = service
        .tikhub_lookup(video_request("7448118827402972455", false))
        .await
        .unwrap_err();
    assert!(matches!(error, FrameError::Capability(_)), "{error}");
    assert!(error.to_string().contains(env_name));
    assert_eq!(
        mock.requests.load(Ordering::SeqCst),
        0,
        "missing token must fail before network"
    );

    std::env::set_var(env_name, "mock-tikhub-token-missing");
    let fetched = service
        .tikhub_lookup(video_request("7448118827402972455", false))
        .await
        .unwrap();
    assert!(fetched.fetched_now);
    assert_eq!(mock.requests.load(Ordering::SeqCst), 1);
    std::env::remove_var(env_name);

    // Even previously cached paid data is not queryable once the user removes
    // their own Key. This makes TikHub strictly opt-in rather than implicit.
    let blocked = service
        .tikhub_lookup(video_request("7448118827402972455", false))
        .await
        .unwrap_err();
    assert!(matches!(blocked, FrameError::Capability(_)), "{blocked}");
    let uncached = service
        .tikhub_lookup(video_request("7448118827402999999", false))
        .await
        .unwrap_err();
    assert!(matches!(uncached, FrameError::Capability(_)));
    assert_eq!(
        mock.requests.load(Ordering::SeqCst),
        1,
        "missing-token queries must not hit upstream"
    );
}

#[tokio::test]
async fn configured_ttl_expires_cache_but_default_never_does() {
    let mock = start_mock(0).await;
    let env_name = "FRAMEFLOW_TEST_TIKHUB_TTL_KEY";
    std::env::set_var(env_name, "mock-tikhub-token-ttl");
    let dir = tempfile::tempdir().unwrap();
    let config = tikhub_config(env_name, &mock.base_url, 1);
    config.save(&dir.path().join("config.toml")).unwrap();
    let service = StudioService::open(dir.path()).unwrap();
    let first = service
        .tikhub_lookup(video_request("7448118827402972455", false))
        .await
        .unwrap();
    assert!(first.expires_at.is_some());
    let immediate = service
        .tikhub_lookup(video_request("7448118827402972455", false))
        .await
        .unwrap();
    assert!(immediate.cached);
    assert_eq!(mock.requests.load(Ordering::SeqCst), 1);
    tokio::time::sleep(Duration::from_millis(1200)).await;
    let expired = service
        .tikhub_lookup(video_request("7448118827402972455", false))
        .await
        .unwrap();
    assert!(
        !expired.cached && expired.fetched_now,
        "TTL=1 should trigger exactly one automatic refresh"
    );
    assert_eq!(expired.response["request_id"], "mock-request-2");
    assert_eq!(mock.requests.load(Ordering::SeqCst), 2);
    // Once refreshed, the fresh copy is reused again.
    let again = service
        .tikhub_lookup(video_request("7448118827402972455", false))
        .await
        .unwrap();
    assert!(again.cached);
    assert_eq!(mock.requests.load(Ordering::SeqCst), 2);
    std::env::remove_var(env_name);
}

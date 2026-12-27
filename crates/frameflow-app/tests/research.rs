//! Free-first research source selection. All HTTP goes to loopback mocks.

use frameflow_app::{ResearchTrendRequest, StudioService};
use frameflow_core::config::{AppConfig, ResearchSourceKind, TtsProviderKind};
use serde_json::json;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

struct MockFeed {
    base_url: String,
    requests: Arc<AtomicUsize>,
    paths: Arc<Mutex<Vec<String>>>,
}

async fn start_feed(body: String, content_type: &'static str) -> MockFeed {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let requests = Arc::new(AtomicUsize::new(0));
    let paths = Arc::new(Mutex::new(Vec::new()));
    let server_requests = requests.clone();
    let server_paths = paths.clone();
    tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                break;
            };
            let requests = server_requests.clone();
            let paths = server_paths.clone();
            let body = body.clone();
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
                paths.lock().unwrap().push(text.lines().next().unwrap_or("").to_string());
                requests.fetch_add(1, Ordering::SeqCst);
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.as_bytes().len(),
                    body
                );
                let _ = socket.write_all(response.as_bytes()).await;
            });
        }
    });
    MockFeed {
        base_url: format!("http://{address}"),
        requests,
        paths,
    }
}

fn workspace_config() -> AppConfig {
    let mut cfg = AppConfig::default();
    cfg.publishers.douyin.enabled = false;
    cfg.publishers.external.enabled = false;
    cfg.publishers.interest_card.enabled = false;
    cfg.jianying.enabled = false;
    cfg.tts.provider = TtsProviderKind::Silence;
    cfg
}

#[tokio::test]
async fn builtin_source_returns_leads_without_network_or_key() {
    let dir = tempfile::tempdir().unwrap();
    workspace_config().save(&dir.path().join("config.toml")).unwrap();
    let service = StudioService::open(dir.path()).unwrap();
    let digest = service
        .research_trends(&ResearchTrendRequest {
            query: "AI 核验".into(),
            refresh: false,
        })
        .await
        .unwrap();
    assert_eq!(digest.source, ResearchSourceKind::Builtin);
    assert!(!digest.items.is_empty());
    assert!(digest.note.contains("不代表实时热点"));
}

#[tokio::test]
async fn selected_rss_source_fetches_configured_feed_and_encodes_query() {
    let rss = r#"<?xml version="1.0"?><rss><channel>
      <item><title>AI 核验：一条可追溯的线索</title>
      <link>https://example.org/article?id=1&amp;ref=rss</link>
      <description>&lt;p&gt;只作线索，写稿前回到原文。&lt;/p&gt;</description></item>
    </channel></rss>"#;
    let mock = start_feed(rss.into(), "application/rss+xml").await;
    let dir = tempfile::tempdir().unwrap();
    let mut cfg = workspace_config();
    cfg.research.source = ResearchSourceKind::Rss;
    cfg.research.rss_url = format!("{}/feed?q={{query}}&format=rss", mock.base_url);
    cfg.save(&dir.path().join("config.toml")).unwrap();
    let service = StudioService::open(dir.path()).unwrap();
    let digest = service
        .research_trends(&ResearchTrendRequest {
            query: "AI 科普".into(),
            refresh: false,
        })
        .await
        .unwrap();
    assert_eq!(digest.source, ResearchSourceKind::Rss);
    assert_eq!(digest.items.len(), 1);
    assert_eq!(digest.items[0].title, "AI 核验：一条可追溯的线索");
    assert_eq!(
        digest.items[0].url.as_deref(),
        Some("https://example.org/article?id=1&ref=rss")
    );
    assert!(digest.note.contains("未经核实"));
    let paths = mock.paths.lock().unwrap().clone();
    assert!(paths[0].contains("q=AI%20%E7%A7%91%E6%99%AE"), "{paths:?}");
    assert_eq!(mock.requests.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn tikhub_research_respects_switch_and_key_before_network() {
    let payload = json!({
        "code": 200,
        "data": {"word_list": [
            {"word": "AI 教育", "hot_value": 12345},
            {"word": "AI 视频工具"}
        ]}
    });
    let mock = start_feed(payload.to_string(), "application/json").await;
    let env_name = "FRAMEFLOW_TEST_RESEARCH_TIKHUB_KEY";
    std::env::set_var(env_name, "mock-token-not-logged");

    // Token present but the source switch off: no network and a clear error.
    let dir = tempfile::tempdir().unwrap();
    let mut cfg = workspace_config();
    cfg.research.source = ResearchSourceKind::Tikhub;
    cfg.tikhub.enabled = false;
    cfg.tikhub.api_key_env = env_name.into();
    cfg.tikhub.base_url = mock.base_url.clone();
    cfg.save(&dir.path().join("config.toml")).unwrap();
    let disabled = StudioService::open(dir.path()).unwrap();
    let err = disabled
        .research_trends(&ResearchTrendRequest::default())
        .await
        .unwrap_err();
    assert!(err.to_string().contains("未开启"), "{err}");
    assert_eq!(mock.requests.load(Ordering::SeqCst), 0);

    // Explicitly enabled: hits hot_search, normalizes titles, labels the note.
    cfg.tikhub.enabled = true;
    let dir2 = tempfile::tempdir().unwrap();
    cfg.save(&dir2.path().join("config.toml")).unwrap();
    let enabled = StudioService::open(dir2.path()).unwrap();
    let digest = enabled
        .research_trends(&ResearchTrendRequest {
            query: "".into(),
            refresh: true,
        })
        .await
        .unwrap();
    assert_eq!(digest.source, ResearchSourceKind::Tikhub);
    assert_eq!(digest.items.len(), 2);
    assert_eq!(digest.items[0].title, "AI 教育");
    assert_eq!(digest.items[0].hot_value, Some(12345));
    assert!(mock.paths.lock().unwrap()[0].contains("fetch_hot_search_list"));
    assert_eq!(mock.requests.load(Ordering::SeqCst), 1);
}

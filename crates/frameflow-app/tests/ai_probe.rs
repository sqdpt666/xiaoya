//! Offline tests for POST /api/settings/ai/test (StudioService::probe_ai_settings).
//! The probe tests the *unsaved draft* against a local mock OpenAI-compatible
//! server: it must never persist anything, never echo the key, and must clearly
//! distinguish "chat works + tools called" from "chat works, tools not called".
use frameflow_app::{AiProbeRequest, StudioService};
use frameflow_core::config::{AiProviderKind, AppConfig};
use serde_json::{json, Value};
use std::fs;
use tempfile::TempDir;

fn workspace(cfg: AppConfig) -> (TempDir, StudioService) {
    let tmp = tempfile::tempdir().unwrap();
    cfg.save(&tmp.path().join("config.toml")).unwrap();
    let service = StudioService::open(tmp.path()).unwrap();
    (tmp, service)
}

async fn spawn_probe_server(responses: Vec<(u16, String)>) -> (u16, tokio::task::JoinHandle<Vec<String>>) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let handle = tokio::spawn(async move {
        let mut requests = Vec::new();
        for (status, body) in responses {
            let Ok((mut stream, _)) = listener.accept().await else { break };
            let mut request = Vec::new();
            let mut buf = [0u8; 4096];
            let mut body_at = None;
            let mut content_len = 0usize;
            loop {
                let n = stream.read(&mut buf).await.unwrap();
                if n == 0 {
                    break;
                }
                request.extend_from_slice(&buf[..n]);
                if body_at.is_none() {
                    if let Some(pos) = request.windows(4).position(|w| w == b"\r\n\r\n") {
                        let headers = String::from_utf8_lossy(&request[..pos]).to_lowercase();
                        content_len = headers
                            .lines()
                            .find_map(|line| line.strip_prefix("content-length:"))
                            .and_then(|v| v.trim().parse().ok())
                            .unwrap_or(0);
                        body_at = Some(pos + 4);
                    }
                }
                if let Some(pos) = body_at {
                    if request.len() >= pos + content_len {
                        break;
                    }
                }
            }
            requests.push(String::from_utf8_lossy(&request).to_string());
            let reason = match status {
                200 => "OK",
                400 => "Bad Request",
                401 => "Unauthorized",
                _ => "Error",
            };
            let response = format!(
                "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = stream.write_all(response.as_bytes()).await;
            let _ = stream.shutdown().await;
        }
        requests
    });
    (port, handle)
}

fn probe_request(value: Value) -> AiProbeRequest {
    serde_json::from_value(value).expect("AiProbeRequest")
}

#[tokio::test]
async fn probe_uses_unsaved_draft_saves_nothing_and_reports_tool_calling() {
    let key_env = "FRAMEFLOW_TEST_APP_PROBE_KEY";
    std::env::set_var(key_env, "app-probe-secret-value");
    let chat = json!({"choices": [{"message": {"role": "assistant", "content": "OK"}}]}).to_string();
    let tool = json!({"choices": [{"message": {"role": "assistant", "content": null, "tool_calls": [
        {"id": "call_1", "type": "function", "function": {"name": "xiaoya_probe", "arguments": "{\"echo\":\"pong\"}"}}
    ]}}]}).to_string();
    let (port, server) = spawn_probe_server(vec![(200, chat), (200, tool)]).await;
    let (tmp, service) = workspace(AppConfig::default());
    let path = tmp.path().join("config.toml");
    let before = fs::read(&path).unwrap();

    // Saved config is still the built-in outline; the probe tests a draft only.
    assert_eq!(service.config().ai.provider, AiProviderKind::Builtin);
    let request = probe_request(json!({
        "provider": "openai",
        "base_url": format!("http://127.0.0.1:{port}/v1"),
        "model": "draft-probe-model",
        "api_key_env": key_env,
        "timeout_secs": 15,
        "temperature": 0.2,
        "reasoning_effort": "",
        "send_temperature": false
    }));
    let result = service.probe_ai_settings(&request).await;
    let requests = server.await.unwrap();
    std::env::remove_var(key_env);

    assert!(result.ok);
    assert_eq!(result.status, "connected_tools");
    assert!(result.chat_ok && result.tools_ok);
    assert_eq!(result.tools_status, "called");
    assert_eq!(result.reply_preview, "OK");
    assert_eq!(result.model, "draft-probe-model");
    assert_eq!(requests.len(), 2);
    assert!(requests[0].to_ascii_lowercase().contains("authorization: bearer app-probe-secret-value"));
    let second: Value = serde_json::from_str(requests[1].split("\r\n\r\n").nth(1).unwrap()).unwrap();
    assert_eq!(second["tools"][0]["function"]["name"], "xiaoya_probe");
    assert_eq!(second["tool_choice"], "auto");

    // Nothing was saved: memory, disk, and the serialized result are clean.
    assert_eq!(service.config().ai.provider, AiProviderKind::Builtin);
    assert_ne!(service.config().ai.model, "draft-probe-model");
    assert_eq!(fs::read(&path).unwrap(), before);
    let text = fs::read_to_string(&path).unwrap();
    assert!(!text.contains("draft-probe-model") && !text.contains("app-probe-secret-value"));
    let serialized = serde_json::to_string(&result).unwrap();
    assert!(!serialized.contains("app-probe-secret-value"));
}

#[tokio::test]
async fn probe_reports_invalid_draft_as_readable_result_without_saving() {
    let (tmp, service) = workspace(AppConfig::default());
    let before = fs::read(tmp.path().join("config.toml")).unwrap();
    // Non-loopback plain HTTP is rejected by the same validator settings use.
    let bad_url = probe_request(json!({
        "provider": "openai",
        "base_url": "http://example.invalid/v1",
        "model": "draft-probe-model",
        "api_key_env": "FRAMEFLOW_TEST_APP_PROBE_KEY_UNUSED"
    }));
    let result = service.probe_ai_settings(&bad_url).await;
    assert!(!result.ok);
    assert_eq!(result.status, "invalid_config");
    assert!(!result.detail.is_empty());
    assert_eq!(result.tools_status, "skipped");

    // Missing model name is also an invalid draft, not a panic or HTTP call.
    let no_model = probe_request(json!({
        "provider": "openai",
        "base_url": "https://api.example.invalid/v1",
        "model": "",
        "api_key_env": "FRAMEFLOW_TEST_APP_PROBE_KEY_UNUSED"
    }));
    let result = service.probe_ai_settings(&no_model).await;
    assert_eq!(result.status, "invalid_config");
    assert!(result.detail.contains("模型名称"));
    assert!(!result.ok);

    assert_eq!(fs::read(tmp.path().join("config.toml")).unwrap(), before);
    assert_eq!(service.config().ai.provider, AiProviderKind::Builtin);
}

#[tokio::test]
async fn probe_explains_builtin_cli_and_missing_key_without_network() {
    std::env::remove_var("FRAMEFLOW_TEST_APP_PROBE_KEY_ABSENT");
    let (_tmp, service) = workspace(AppConfig::default());

    // No draft fields -> saved provider (builtin): no network, clear explanation.
    let builtin = service.probe_ai_settings(&probe_request(json!({}))).await;
    assert!(!builtin.ok);
    assert_eq!(builtin.status, "not_openai");
    assert!(builtin.detail.contains("离线提纲") && builtin.detail.contains("AI 策略"));

    // CLI draft is not validated (no cli.command configured) and still answers not_openai.
    let cli = service
        .probe_ai_settings(&probe_request(json!({"provider": "cli"})))
        .await;
    assert_eq!(cli.status, "not_openai");
    assert!(cli.detail.contains("OpenAI 兼容"));

    // OpenAI draft without any stored/env key: missing_key and no request sent.
    let missing = service
        .probe_ai_settings(&probe_request(json!({
            "provider": "openai",
            "base_url": "https://api.example.invalid/v1",
            "model": "draft-probe-model",
            "api_key_env": "FRAMEFLOW_TEST_APP_PROBE_KEY_ABSENT"
        })))
        .await;
    assert!(!missing.ok);
    assert_eq!(missing.status, "missing_key");
    assert!(missing.detail.contains("FRAMEFLOW_TEST_APP_PROBE_KEY_ABSENT"));
    assert_eq!(missing.tools_status, "skipped");
    // Still nothing saved.
    assert_eq!(service.config().ai.provider, AiProviderKind::Builtin);
}

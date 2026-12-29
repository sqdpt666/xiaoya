//! Channel management and automatic fallback tests. All provider traffic goes
//! to local mock HTTP servers; no paid calls are made.

use base64::Engine;
use frameflow_app::{
    ChannelTestView, ChannelsUpdateRequest, GenerateMediaRequest, StudioService,
};
use frameflow_core::config::{
    AiProviderKind, AppConfig, ChannelConfig, ChannelImageConfig, ChannelLlmConfig,
    ChannelSpeechConfig, ImageProtocol, SpeechProtocol, TtsProviderKind,
};
use serde_json::json;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

const TINY_PNG_B64: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+/p9sAAAAASUVORK5CYII=";

fn base_config() -> AppConfig {
    let mut cfg = AppConfig::default();
    cfg.publishers.douyin.enabled = false;
    cfg.jianying.enabled = false;
    cfg.tts.provider = TtsProviderKind::Silence;
    cfg
}

fn workspace(cfg: AppConfig) -> (tempfile::TempDir, StudioService) {
    let tmp = tempfile::tempdir().unwrap();
    cfg.save(&tmp.path().join("config.toml")).unwrap();
    let service = StudioService::open(tmp.path()).unwrap();
    (tmp, service)
}

fn channel(id: &str) -> ChannelConfig {
    ChannelConfig {
        id: id.into(),
        name: format!("渠道 {id}"),
        enabled: true,
        base_url: "https://api.example.invalid/v1".into(),
        api_key_env: "FRAMEFLOW_TEST_CHANNEL_KEY".into(),
        timeout_secs: 30,
        ..ChannelConfig::default()
    }
}

fn llm(model: &str) -> ChannelLlmConfig {
    ChannelLlmConfig {
        enabled: true,
        model: model.into(),
        context_tokens: Some(128_000),
        max_output_tokens: Some(4_096),
        ..ChannelLlmConfig::default()
    }
}

fn image_channel(id: &str, base_url: &str, key_env: &str) -> ChannelConfig {
    ChannelConfig {
        id: id.into(),
        name: format!("图片渠道 {id}"),
        enabled: true,
        base_url: base_url.into(),
        api_key_env: key_env.into(),
        timeout_secs: 30,
        image: Some(ChannelImageConfig {
            enabled: true,
            protocol: ImageProtocol::OpenAiImages,
            model: format!("img-{id}"),
            size: "1024x1024".into(),
            ..ChannelImageConfig::default()
        }),
        ..ChannelConfig::default()
    }
}

/// Minimal one-shot HTTP mock: responds with the same status/body to every
/// request and counts requests.
async fn mock_server(
    status: u16,
    content_type: &'static str,
    body: Vec<u8>,
    counter: Arc<AtomicUsize>,
) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                break;
            };
            let counter = Arc::clone(&counter);
            let body = body.clone();
            tokio::spawn(async move {
                let mut buffer = vec![0u8; 65536];
                let mut filled = 0usize;
                loop {
                    let Ok(n) = socket.read(&mut buffer[filled..]).await else {
                        return;
                    };
                    if n == 0 {
                        break;
                    }
                    filled += n;
                    let text = String::from_utf8_lossy(&buffer[..filled]).to_string();
                    if let Some(pos) = text.find("\r\n\r\n") {
                        let content_length = text[..pos]
                            .lines()
                            .find_map(|line| {
                                let lower = line.to_ascii_lowercase();
                                lower
                                    .strip_prefix("content-length:")
                                    .map(|value| value.trim().parse::<usize>().unwrap_or(0))
                            })
                            .unwrap_or(0);
                        if filled >= pos + 4 + content_length {
                            break;
                        }
                    }
                }
                counter.fetch_add(1, Ordering::SeqCst);
                let reason = match status {
                    200 => "OK",
                    402 => "Payment Required",
                    429 => "Too Many Requests",
                    _ => "Error",
                };
                let head = format!(
                    "HTTP/1.1 {status} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = socket.write_all(head.as_bytes()).await;
                let _ = socket.write_all(&body).await;
                let _ = socket.shutdown().await;
            });
        }
    });
    format!("http://{addr}/v1")
}

#[test]
fn channel_management_mirrors_legacy_section_and_switches_mode() {
    let (tmp, service) = workspace(base_config());
    let request = ChannelsUpdateRequest {
        channels: vec![ChannelConfig {
            llm: Some(llm("primary-llm")),
            speech: Some(ChannelSpeechConfig {
                enabled: true,
                protocol: SpeechProtocol::OpenAi,
                model: "tts-1".into(),
                voice: Some("nova".into()),
                rate: 0,
                ..ChannelSpeechConfig::default()
            }),
            ..channel("alpha")
        }],
        fallback: true,
    };
    let view = service.update_channels(&request).unwrap();
    assert_eq!(view.channels.len(), 1);
    assert_eq!(view.channels[0].summary, vec!["大模型", "语音合成"]);
    assert!(view.ai_channel_mode && view.speech_channel_mode);
    assert_eq!(view.llm_order, vec!["渠道 alpha"]);
    assert_eq!(view.speech_order, vec!["渠道 alpha"]);

    // Legacy single-model sections are kept in sync so old code paths and
    // views keep working.
    let cfg = service.config();
    assert_eq!(cfg.ai.provider, AiProviderKind::OpenAi);
    assert_eq!(cfg.ai.model, "primary-llm");
    assert_eq!(cfg.ai.context_tokens, Some(128_000));
    assert_eq!(cfg.ai.max_output_tokens, Some(4_096));
    assert_eq!(cfg.tts.provider, TtsProviderKind::OpenAi);
    assert_eq!(cfg.tts.voice.as_deref(), Some("nova"));

    let saved = std::fs::read_to_string(tmp.path().join("config.toml")).unwrap();
    assert!(saved.contains("[[channels.items]]"));
    assert!(saved.contains("primary-llm"));
    assert!(!saved.contains("sk-"));
    let reloaded = AppConfig::load(&tmp.path().join("config.toml")).unwrap();
    assert_eq!(reloaded.channels.items.len(), 1);
    assert_eq!(reloaded.channels.items[0].llm.as_ref().unwrap().model, "primary-llm");
}

#[test]
fn channel_order_is_call_priority_and_validation_rejects_bad_input() {
    let (_tmp, service) = workspace(base_config());
    let make = |id: &str, model: &str| ChannelConfig {
        llm: Some(llm(model)),
        ..channel(id)
    };
    let saved = service
        .update_channels(&ChannelsUpdateRequest {
            channels: vec![make("first", "model-first"), make("second", "model-second")],
            fallback: true,
        })
        .unwrap();
    assert_eq!(saved.llm_order, vec!["渠道 first", "渠道 second"]);
    assert_eq!(service.config().ai.model, "model-first");

    let reordered = service
        .update_channels(&ChannelsUpdateRequest {
            channels: vec![make("second", "model-second"), make("first", "model-first")],
            fallback: false,
        })
        .unwrap();
    assert_eq!(reordered.llm_order, vec!["渠道 second", "渠道 first"]);
    assert_eq!(service.config().ai.model, "model-second");
    assert!(!service.channels_view().fallback);

    let before = std::fs::read(_tmp.path().join("config.toml")).unwrap();
    // Duplicate ids.
    assert!(service
        .update_channels(&ChannelsUpdateRequest {
            channels: vec![make("dup", "a"), make("dup", "b")],
            fallback: true,
        })
        .is_err());
    // Invalid URL on an enabled LLM capability.
    let mut bad = make("bad", "model");
    bad.base_url = "ftp://example.invalid/v1".into();
    assert!(service
        .update_channels(&ChannelsUpdateRequest {
            channels: vec![bad],
            fallback: true,
        })
        .is_err());
    // No capability at all.
    assert!(service
        .update_channels(&ChannelsUpdateRequest {
            channels: vec![channel("empty")],
            fallback: true,
        })
        .is_err());
    // Max output must be smaller than the context window.
    let mut bad_tokens = make("tokens", "model");
    bad_tokens.llm.as_mut().unwrap().context_tokens = Some(4096);
    bad_tokens.llm.as_mut().unwrap().max_output_tokens = Some(8192);
    assert!(service
        .update_channels(&ChannelsUpdateRequest {
            channels: vec![bad_tokens],
            fallback: true,
        })
        .is_err());
    assert_eq!(std::fs::read(_tmp.path().join("config.toml")).unwrap(), before);
}

#[test]
fn legacy_single_model_config_migrates_into_one_multi_capability_channel() {
    let mut cfg = base_config();
    cfg.ai.provider = AiProviderKind::OpenAi;
    cfg.ai.base_url = "https://llm.example.invalid/v1".into();
    cfg.ai.model = "legacy-model".into();
    cfg.ai.context_tokens = Some(64_000);
    cfg.ai.max_output_tokens = Some(2_000);
    cfg.capabilities.image.enabled = true;
    cfg.capabilities.image.model = "legacy-img".into();
    cfg.capabilities.image.base_url = "https://img.example.invalid/v1".into();
    let (_tmp, service) = workspace(cfg);
    let cfg = service.config();
    assert_eq!(cfg.channels.items.len(), 1);
    let migrated = &cfg.channels.items[0];
    assert_eq!(migrated.id, "default");
    assert!(migrated.llm.is_some() && migrated.image.is_some());
    assert!(migrated.speech.is_none() && migrated.video.is_none());
    assert_eq!(migrated.llm.as_ref().unwrap().context_tokens, Some(64_000));
    let view = service.channels_view();
    assert_eq!(view.channels[0].summary, vec!["大模型", "生图"]);
    assert_eq!(view.llm_order, vec!["默认渠道"]);
    assert_eq!(view.image_order, vec!["默认渠道"]);
}

#[tokio::test]
async fn image_generation_falls_back_to_next_channel_when_quota_is_exhausted() {
    let key_a = "FRAMEFLOW_TEST_CH_IMG_A";
    let key_b = "FRAMEFLOW_TEST_CH_IMG_B";
    std::env::set_var(key_a, "test-key-a");
    std::env::set_var(key_b, "test-key-b");
    let count_a = Arc::new(AtomicUsize::new(0));
    let count_b = Arc::new(AtomicUsize::new(0));
    let url_a = mock_server(
        402,
        "application/json",
        br#"{"error":{"message":"insufficient quota: balance is zero"}}"#.to_vec(),
        Arc::clone(&count_a),
    )
    .await;
    let ok_body = json!({"data": [{"b64_json": TINY_PNG_B64}]}).to_string().into_bytes();
    let url_b = mock_server(200, "application/json", ok_body, Arc::clone(&count_b)).await;

    let (_tmp, service) = workspace(base_config());
    let saved = service
        .update_channels(&ChannelsUpdateRequest {
            channels: vec![
                image_channel("primary", &url_a, key_a),
                image_channel("backup", &url_b, key_b),
            ],
            fallback: true,
        })
        .unwrap();
    assert_eq!(saved.image_order, vec!["图片渠道 primary", "图片渠道 backup"]);

    let result = service
        .generate_capability_image(&GenerateMediaRequest {
            prompt: "一只戴草帽的豆芽在清晨市场挑蔬菜".into(),
        })
        .await;
    assert!(result.ok, "fallback should succeed: {}", result.detail);
    assert_eq!(result.channel_id.as_deref(), Some("backup"));
    assert_eq!(result.channel_name.as_deref(), Some("图片渠道 backup"));
    assert!(result.fallback_used);
    assert!(result.detail.contains("已自动降级"));
    assert!(result.asset.is_some());
    assert_eq!(count_a.load(Ordering::SeqCst), 1);
    assert_eq!(count_b.load(Ordering::SeqCst), 1);

    // With fallback switched off, the primary refusal is returned and the
    // backup channel is never called.
    service
        .update_channels(&ChannelsUpdateRequest {
            channels: vec![
                image_channel("primary", &url_a, key_a),
                image_channel("backup", &url_b, key_b),
            ],
            fallback: false,
        })
        .unwrap();
    let before_b = count_b.load(Ordering::SeqCst);
    let result = service
        .generate_capability_image(&GenerateMediaRequest {
            prompt: "再来一张，但这次关闭自动降级".into(),
        })
        .await;
    assert!(!result.ok);
    assert_eq!(result.channel_id.as_deref(), Some("primary"));
    assert!(!result.fallback_used);
    assert_eq!(count_b.load(Ordering::SeqCst), before_b);
    std::env::remove_var(key_a);
    std::env::remove_var(key_b);
}

#[tokio::test]
async fn channel_test_reports_missing_key_without_network_and_never_echoes_secret() {
    let key_env = "FRAMEFLOW_TEST_CHANNEL_TEST_MISSING";
    std::env::remove_var(key_env);
    let (_tmp, service) = workspace(base_config());
    let draft = ChannelConfig {
        llm: Some(llm("probe-model")),
        ..channel("probe")
    };
    let mut draft = draft;
    draft.api_key_env = key_env.into();
    let result: ChannelTestView = service.test_channel(&draft).await;
    assert!(!result.ok);
    let llm = result.llm.unwrap();
    assert_eq!(llm.status, "missing_key");
    assert!(!llm.detail.contains("sk-"));
}

#[test]
fn speech_channel_mode_can_switch_to_system_voice_and_back() {
    let (_tmp, service) = workspace(base_config());
    service
        .update_channels(&ChannelsUpdateRequest {
            channels: vec![ChannelConfig {
                speech: Some(ChannelSpeechConfig {
                    enabled: true,
                    protocol: SpeechProtocol::OpenAi,
                    model: "tts-1".into(),
                    voice: Some("nova".into()),
                    rate: 0,
                    ..ChannelSpeechConfig::default()
                }),
                ..channel("speech-only")
            }],
            fallback: true,
        })
        .unwrap();
    assert_eq!(service.config().tts.provider, TtsProviderKind::OpenAi);
    assert_eq!(service.config().tts.voice.as_deref(), Some("nova"));

    // Local voice mode must not be overwritten by the speech channel.
    let patch: frameflow_app::SettingsPatch = serde_json::from_value(json!({
        "tts": { "provider": "system", "voice": "" }
    }))
    .unwrap();
    service.update_settings(&patch).unwrap();
    assert_eq!(service.config().tts.provider, TtsProviderKind::System);
    assert!(service.config().tts.voice.is_none());
    assert!(!service.channels_view().speech_channel_mode);

    // Switching back to channel mode restores the channel's model and voice.
    let patch: frameflow_app::SettingsPatch = serde_json::from_value(json!({
        "tts": { "provider": "openai" }
    }))
    .unwrap();
    let view = service.update_settings(&patch).unwrap();
    assert_eq!(view.tts.provider, TtsProviderKind::OpenAi);
    assert_eq!(view.tts.voice.as_deref(), Some("nova"));
    assert_eq!(view.tts.model, "tts-1");
    assert!(service.channels_view().speech_channel_mode);
    assert_eq!(service.channels_view().speech_order, vec!["渠道 speech-only"]);
}

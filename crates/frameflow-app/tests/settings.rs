//! Offline settings and diagnostic regressions. Never invoke the installed
//! Douyin/Jianying clients, submit requests, or open an existing workspace.
use base64::Engine;
use frameflow_app::{SettingsPatch, StudioService};
use frameflow_core::config::{AppConfig, TtsProviderKind};
use serde_json::{json, Value};
use std::{fs, sync::Arc};
use tempfile::TempDir;

fn config() -> AppConfig {
    let mut cfg = AppConfig::default();
    cfg.publishers.douyin.enabled = false;
    cfg.jianying.enabled = false;
    cfg.tts.provider = TtsProviderKind::Silence;
    cfg
}

fn workspace(cfg: AppConfig) -> (TempDir, StudioService) {
    let tmp = tempfile::tempdir().unwrap();
    cfg.save(&tmp.path().join("config.toml")).unwrap();
    let service = StudioService::open(tmp.path()).unwrap();
    (tmp, service)
}

fn patch(value: Value) -> SettingsPatch {
    serde_json::from_value(value).unwrap()
}

fn status<'a>(repair: &'a Value, id: &str) -> &'a str {
    // `repair_check` wraps the report under `doctor`; raw `DoctorReport` JSON
    // (from `service.doctor`) has `checks` at the top level. Accept both.
    let report = repair.get("doctor").unwrap_or(repair);
    report["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["id"] == id)
        .unwrap()["status"]
        .as_str()
        .unwrap()
}

#[tokio::test]
async fn broken_engine_can_open_save_other_sections_and_recover_independently() {
    let mut cfg = config();
    cfg.video.ffprobe_path = Some("missing-ffprobe-for-repair-test".into());
    cfg.video.font_regular = Some("missing-font-for-repair-test.ttf".into());
    cfg.tikhub.cache_ttl_secs = 9843;
    let (tmp, service) = workspace(cfg);
    assert!(service.media().ffmpeg_version().is_err());
    let view = service.update_settings(&patch(json!({
        "ai": {"provider":"openai", "model":"fixture", "api_key_env":"FRAMEFLOW_TEST_NONEXISTENT_KEY"},
        "tts": {"provider":"openai", "model":"gpt-4o-mini-tts", "voice":"coral", "api_key_env":"FRAMEFLOW_TEST_NONEXISTENT_KEY"}
    }))).unwrap();
    assert!(view.engine_warning.is_some());
    assert!(!view.ai_ready && !view.tts_ready);
    assert_eq!(service.config().tts.voice.as_deref(), Some("coral"));
    let report = service.repair_check("ffmpeg").await.unwrap();
    assert_eq!(report["outcome"], "fixed");
    assert_eq!(status(&report, "ffmpeg"), "ready");
    assert_eq!(status(&report, "fonts"), "error");
    assert!(service.media().ffmpeg_version().is_ok());
    let report = service.repair_check("fonts").await.unwrap();
    assert_eq!(report["outcome"], "fixed");
    assert_eq!(status(&report, "fonts"), "ready");
    let saved = StudioService::open(tmp.path()).unwrap().config();
    assert_eq!(saved.tikhub.cache_ttl_secs, 9843);
    assert_eq!(saved.ai.model, "fixture");
    assert_eq!(saved.tts.model, "gpt-4o-mini-tts");
    assert!(saved.video.ffprobe_path.is_none() && saved.video.font_regular.is_none());
    let backup = AppConfig::load(&tmp.path().join("data/config.backup.toml")).unwrap();
    assert_eq!(
        backup.video.ffprobe_path.as_deref(),
        Some("missing-ffprobe-for-repair-test")
    );
}

#[test]
fn invalid_edits_are_rejected_before_disk_or_live_changes() {
    let (tmp, service) = workspace(config());
    let path = tmp.path().join("config.toml");
    let original = fs::read(&path).unwrap();
    let invalid_font = tmp.path().join("fake.ttf");
    fs::write(&invalid_font, b"not a real font").unwrap();
    for update in [
        json!({"ai":{"model":"changed"}, "tts":{"rate":11}}),
        json!({"ai":{"temperature":2.1}}),
        json!({"tts":{"min_scene_secs":0.1}}),
        json!({"tts":{"timeout_secs":0}}),
        json!({"tts":{"api_key_env":"sk-not_an_env_var"}}),
        json!({"ai":{"base_url":"https://name:secret@example.invalid/v1"}}),
        json!({"tts":{"base_url":"https://example.invalid/v1?key=secret"}}),
        json!({"ai":{"base_url":"http:///bad"}}),
        json!({"tts":{"base_url":"http://example.invalid/v1"}}),
        json!({"ai":{"provider":"cli"}}),
        json!({"tts":{"provider":"openai","voice":""}}),
        json!({"video":{"ffmpeg_path":"powershell.exe"}}),
        json!({"video":{"ffprobe_path":std::env::current_exe().unwrap()}}),
        json!({"video":{"font_regular":invalid_font}}),
        json!({"video":{"font_bold":"relative.ttf"}}),
    ] {
        assert!(
            service.update_settings(&patch(update.clone())).is_err(),
            "{update}"
        );
        assert_eq!(fs::read(&path).unwrap(), original);
        assert_eq!(service.config().ai.model, config().ai.model);
    }
    assert!(serde_json::from_value::<SettingsPatch>(json!({"ai":{"api_key":"secret"}})).is_err());
    assert!(!tmp.path().join("data/config.backup.toml").exists());
    let mut external = config();
    external.tts.rate = 2;
    external.save(&path).unwrap();
    assert!(service
        .update_settings(&patch(json!({"ai":{"model":"changed"}})))
        .is_err());
    assert_eq!(AppConfig::load(&path).unwrap().tts.rate, 2);
}

#[test]
fn switching_voice_sources_never_reuses_another_providers_voice() {
    let mut cfg = config();
    cfg.tts.provider = TtsProviderKind::System;
    cfg.tts.voice = Some("Fixture SAPI voice".into());
    let (tmp, service) = workspace(cfg);
    let switch = patch(json!({"tts":{"provider":"openai"}}));
    assert!(service.update_settings(&switch).is_err());
    assert_eq!(
        service.config().tts.voice.as_deref(),
        Some("Fixture SAPI voice")
    );
    let cloud = service
        .update_settings(&patch(json!({"tts":{
            "provider":"openai", "voice":"nova", "api_key_env":"FRAMEFLOW_TEST_NONEXISTENT_KEY"
        }})))
        .unwrap();
    assert_eq!(cloud.tts.voice.as_deref(), Some("nova"));
    assert!(!cloud.tts_ready);
    let local = service
        .update_settings(&patch(json!({"tts":{"provider":"system"}})))
        .unwrap();
    assert!(local.tts.voice.is_none());
    assert_eq!(local.tts_ready, !local.tts.system_voices.is_empty());
    assert!(AppConfig::load(&tmp.path().join("config.toml"))
        .unwrap()
        .tts
        .voice
        .is_none());
}

#[test]
fn script_reasoning_effort_and_temperature_controls_are_validated_and_saved() {
    let (tmp, service) = workspace(config());
    let view = service
        .update_settings(&patch(json!({
            "ai": {"temperature": 0.25, "reasoning_effort": " HIGH ", "send_temperature": false}
        })))
        .unwrap();
    assert_eq!(view.ai.reasoning_effort.as_deref(), Some("high"));
    assert_eq!(view.ai.temperature, 0.25);
    assert!(!view.ai.send_temperature);
    let disk = AppConfig::load(&tmp.path().join("config.toml")).unwrap();
    assert_eq!(disk.ai.reasoning_effort.as_deref(), Some("high"));
    assert!(!disk.ai.send_temperature);
    let restored = service
        .update_settings(&patch(json!({
            "ai": {"reasoning_effort": "", "send_temperature": true, "temperature": 0.9}
        })))
        .unwrap();
    assert!(restored.ai.reasoning_effort.is_none());
    assert!(restored.ai.send_temperature && restored.ai.temperature == 0.9);
    for invalid in [
        json!({"ai":{"reasoning_effort":"max"}}),
        json!({"ai":{"temperature":-0.01}}),
    ] {
        assert!(service.update_settings(&patch(invalid)).is_err());
    }
    assert!(
        serde_json::from_value::<SettingsPatch>(json!({"ai":{"send_temperature":"yes"}})).is_err()
    );
    assert_eq!(service.config().ai.reasoning_effort, None);
}

#[test]
fn doubao_voice_can_be_configured_without_persisting_or_exposing_keys() {
    let key = "FRAMEFLOW_TEST_VOLC_TTS_KEY";
    std::env::set_var(key, "local-test-only-secret");
    let (tmp, service) = workspace(config());
    let view = service
        .update_settings(&patch(json!({"tts": {
            "provider":"volc", "model":"seed-tts-2.0", "voice":"unit_test_voice",
            "api_key_env":key, "rate":2
        }})))
        .unwrap();
    assert_eq!(view.tts.provider, TtsProviderKind::Volc);
    assert!(view.tts_ready && view.tts.key_present);
    assert_eq!(view.tts.model, "seed-tts-2.0");
    assert_eq!(view.tts.voice.as_deref(), Some("unit_test_voice"));
    assert_eq!(view.tts.rate, 2);
    assert!(
        view.tts.volc_defaults.resource_id.len() > 2 && !view.tts.volc_defaults.speaker.is_empty()
    );
    let serialized = serde_json::to_string(&view).unwrap();
    assert!(!serialized.contains("local-test-only-secret"));
    let disk = fs::read_to_string(tmp.path().join("config.toml")).unwrap();
    assert!(!disk.contains("local-test-only-secret"));
    assert_eq!(
        AppConfig::load(&tmp.path().join("config.toml"))
            .unwrap()
            .tts
            .provider,
        TtsProviderKind::Volc
    );
    assert!(service
        .update_settings(&patch(json!({"tts":{"rate":-6}})))
        .is_err());
    assert_eq!(service.config().tts.rate, 2);
    std::env::remove_var(key);
}

#[test]
fn parallel_section_updates_merge() {
    let (tmp, studio) = workspace(config());
    let service = Arc::new(studio);
    let mut joins = Vec::new();
    for edit in [
        json!({"ai":{"model":"updated"}}),
        json!({"tts":{"rate":-3}}),
    ] {
        let service = service.clone();
        joins.push(std::thread::spawn(move || {
            service.update_settings(&patch(edit)).unwrap()
        }));
    }
    for join in joins {
        join.join().unwrap();
    }
    let saved = AppConfig::load(&tmp.path().join("config.toml")).unwrap();
    assert_eq!(saved.ai.model, "updated");
    assert_eq!(saved.tts.rate, -3);
    assert_eq!(service.config().ai.model, saved.ai.model);
    assert_eq!(service.config().tts.rate, saved.tts.rate);
}

#[tokio::test]
async fn command_configuration_is_local_only_and_never_echoed() {
    let mut cfg = config();
    cfg.ai.base_url = "https://private-marker@example.invalid/v1".into();
    cfg.tts.api_key_env = "sk-private-marker".into();
    let (tmp, service) = workspace(cfg);
    let cli =
        json!({"command":"private-marker-command", "args":["private-marker-argument", "{out}"]});
    let view = service
        .update_settings(&patch(json!({
            "ai":{"provider":"cli", "cli":cli}, "tts":{"provider":"cli", "cli":cli}
        })))
        .unwrap();
    assert_eq!(
        service.config().ai.cli.command.as_deref(),
        Some("private-marker-command")
    );
    assert!(view.ai.cli.configured && view.tts.cli.configured);
    assert!(!view.ai_ready && !view.tts_ready);
    let public = json!(view);
    assert!(public["ai"]["cli"].get("command").is_none());
    assert!(public["tts"]["cli"].get("args").is_none());
    assert!(!public.to_string().contains("private-marker"));
    let report = service.repair_check("douyin").await.unwrap();
    assert!(!report.to_string().contains("private-marker"));
    assert_eq!(report["outcome"], "needs_input");
    assert!(!service.config().publishers.douyin.enabled);
    assert_eq!(status(&report, "jianying"), "warning");
    assert_eq!(status(&report, "ai"), "error");
    let db = rusqlite::Connection::open(tmp.path().join("data/frameflow.db")).unwrap();
    let detail: String = db
        .query_row(
            "SELECT detail FROM audit_events WHERE action='settings.updated'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert!(!detail.contains("private-marker"));
}

#[tokio::test]
async fn silence_and_bad_samples_are_not_successful_auditions() {
    let (_tmp, service) = workspace(config());
    assert!(service.preview_tts(Some(&"汉".repeat(201))).await.is_err());
    assert!(service.preview_tts(None).await.is_err());
    assert!(!service.tts_preview_path().exists());
    let report = service.repair_check("ai").await.unwrap();
    assert_eq!(report["outcome"], "needs_input");
    assert_eq!(status(&report, "ai"), "warning");
    assert_eq!(status(&report, "tts"), "warning");
    assert!(service.repair_check("unknown").await.is_err());
}

#[cfg(windows)]
#[tokio::test]
async fn windows_sapi_produces_a_non_silent_wav_for_preview() {
    let (_tmp, service) = workspace(config());
    let voices = service.settings_view().tts.system_voices;
    assert!(!voices.is_empty(), "Windows SAPI voice required");
    let report = service.repair_check("tts").await.unwrap();
    assert_eq!(report["outcome"], "fixed");
    let default = service.preview_tts(Some("你好，系统语音。")).await.unwrap();
    assert_eq!(default["provider"], "system");
    let name = voices
        .iter()
        .find(|v| v.contains("Huihui"))
        .unwrap_or(&voices[0]);
    service
        .update_settings(&patch(
            json!({"tts":{"provider":"system","voice":name,"rate":1}}),
        ))
        .unwrap();
    let sample = service
        .preview_tts(Some("这是本机配音试听。Hello."))
        .await
        .unwrap();
    assert_eq!(sample["voice"], *name);
    assert!(sample["seconds"].as_f64().unwrap() > 0.1);
    let bytes = fs::read(service.tts_preview_path()).unwrap();
    assert_eq!(&bytes[..4], b"RIFF");
    assert_eq!(&bytes[8..12], b"WAVE");
    assert!(bytes[44..].iter().any(|v| *v != 0));
}

#[tokio::test]
async fn login_and_diagnostics_only_return_allowlisted_fields() {
    let tmp = tempfile::tempdir().unwrap();
    let qr = tmp.path().join("qr.png");
    image::GrayImage::new(100, 100).save(&qr).unwrap();
    let mut image = fs::read(&qr).unwrap();
    image.extend_from_slice(b"private-marker-trailer");
    fs::write(&qr, image).unwrap();
    let script = tmp.path().join("mock.cjs");
    fs::write(&script, r#"
        const fs = require('fs'), path = require('path');
        const args = process.argv.slice(2);
        const secret = 'private-marker';
        if (args.includes('--version')) console.log('douyin-open-cli version 1.0.12 ' + secret);
        else if (args.includes('--help')) console.log('Available Commands:\n  list        list\n\nFlags:');
        else if (fs.existsSync(path.join(__dirname, 'fail'))) { console.error(secret); process.exit(1); }
        else console.log(JSON.stringify({ok:true, data:{key:secret, token:secret,
            logged_in:fs.existsSync(path.join(__dirname,'ok')), open_id:'open-settings-test', credential_status:secret,
            scope_verification:{access_token:secret}, expires_at:secret,
            qr_image_path:path.join(__dirname,'qr.png')}}));
    "#).unwrap();
    let mut cfg = config();
    cfg.publishers.douyin.enabled = true;
    cfg.publishers.douyin.program = Some("node".into());
    cfg.publishers.douyin.prefix_args = vec![script.to_string_lossy().into_owned()];
    let (_workspace, service) = workspace(cfg);
    let repair = service.repair_check("douyin").await.unwrap();
    assert_eq!(repair["outcome"], "needs_input", "{repair}");
    assert_eq!(status(&repair, "douyin"), "auth_required");
    assert!(!repair.to_string().contains("private-marker"));
    assert!(!repair.to_string().contains("qr.png"));
    let inline = repair
        .pointer("/login/payload/data/qr_image_url")
        .unwrap()
        .as_str()
        .unwrap();
    let png = base64::engine::general_purpose::STANDARD
        .decode(inline.strip_prefix("data:image/png;base64,").unwrap())
        .unwrap();
    assert!(!String::from_utf8_lossy(&png).contains("private-marker"));
    assert!(
        service.refresh_douyin_account().await.is_err(),
        "invalid login must not create a placeholder account"
    );
    assert!(service.list_accounts().unwrap().is_empty());
    assert!(service.douyin_login_complete().await.is_err());
    fs::write(tmp.path().join("ok"), "ok").unwrap();
    assert_eq!(
        service.douyin_login_complete().await.unwrap(),
        json!({"data":{"logged_in":true}})
    );
    assert!(!json!(service.refresh_douyin_account().await.unwrap())
        .to_string()
        .contains("private-marker"));
    fs::write(tmp.path().join("fail"), "fail").unwrap();
    assert!(!service
        .douyin_login_begin()
        .await
        .unwrap_err()
        .to_string()
        .contains("private-marker"));
    assert!(!service
        .douyin_login_complete()
        .await
        .unwrap_err()
        .to_string()
        .contains("private-marker"));
}

#[tokio::test]
async fn jianying_voice_uses_explicit_bridge_permissions_not_an_api_key() {
    let mut cfg = config();
    cfg.tts.provider = TtsProviderKind::Jianying;
    cfg.jianying.enabled = true;
    cfg.jianying.allow_write_tools = false;
    // Deliberately points nowhere. This is purely a local settings check, and
    // neither preview nor production should launch the connector.
    cfg.jianying.program = Some("missing-jianying-mcp-for-settings-test".into());
    cfg.jianying.args.clear();
    let (_workspace, service) = workspace(cfg);
    let view = service.settings_view();
    assert!(
        !view.tts_ready && view.tts_detail.contains("允许剪映配音写入"),
        "{}",
        view.tts_detail
    );
    assert!(service
        .preview_jianying_tts("测试台词", None, true)
        .await
        .is_err());
    assert!(!service.tts_preview_path().exists());
    let report = service.doctor(false).await;
    assert_eq!(status(&json!(report), "tts"), "error");
    // Ordinary TTS paths must not silently launch the native application.
    assert!(service.preview_tts(Some("测试台词")).await.is_err());
    let mut patch_value =
        patch(json!({"tts":{"provider":"jianying", "voice":"这是一段仅用于测试的音色偏好"}}));
    patch_value.tts.as_mut().unwrap().voice = Some("x".repeat(81));
    assert!(
        service.update_settings(&patch_value).is_err(),
        "80-char preference ceiling"
    );
    let saved = service
        .update_settings(&patch(json!({
            "tts":{"provider":"jianying", "voice":"自定义偏好"},
            "integrations":{"jianying_allow_write_tools":true}
        })))
        .unwrap();
    assert!(
        saved.tts_ready && saved.tts_detail.contains("以剪映回执为准"),
        "{}",
        saved.tts_detail
    );
    assert_eq!(saved.tts.voice.as_deref(), Some("自定义偏好"));
    let report = service.doctor(false).await;
    assert_eq!(status(&json!(report), "tts"), "warning");
    assert!(report.ready);
    assert!(service
        .preview_jianying_tts("测试台词", None, false)
        .await
        .is_err());
    assert!(!service.tts_preview_path().exists());
    // Disabling either the bridge or its write permission closes readiness
    // again. Config alone never acts as evidence that this request succeeded.
    let disabled = service
        .update_settings(&patch(
            json!({"integrations":{"jianying_allow_write_tools":false}}),
        ))
        .unwrap();
    assert!(!disabled.tts_ready);
    assert_eq!(status(&json!(service.doctor(false).await), "tts"), "error");
    let disconnected = service
        .update_settings(&patch(
            json!({"integrations":{"jianying_enabled":false, "jianying_allow_write_tools":true}}),
        ))
        .unwrap();
    assert!(!disconnected.tts_ready);
    assert!(service
        .preview_jianying_tts("测试台词", None, true)
        .await
        .is_err());
    assert!(!service.tts_preview_path().exists());
}

#[tokio::test]
async fn channels_and_research_source_are_independently_toggleable() {
    let (tmp, service) = workspace(config());
    let initial = service.settings_view();
    assert!(!initial.integrations.jianying_enabled);
    assert!(!initial.integrations.tikhub_enabled);
    assert!(!initial.integrations.external_bridge_enabled);
    assert_eq!(
        initial.integrations.research_source,
        frameflow_core::config::ResearchSourceKind::Builtin
    );

    // Turning an optional channel on or off is persisted, and does not turn
    // another optional channel on as a side effect.
    let view = service
        .update_settings(&patch(json!({
            "integrations": {
                "jianying_enabled": true,
                "tikhub_enabled": false,
                "external_bridge_enabled": true,
                "interest_card_enabled": false,
                "research_source": "rss",
                "research_rss_url": "https://example.com/feed.xml"
            }
        })))
        .unwrap();
    assert!(view.integrations.jianying_enabled);
    assert!(!view.integrations.tikhub_enabled);
    assert!(view.integrations.external_bridge_enabled);
    assert!(!view.integrations.interest_card_enabled);
    assert_eq!(
        view.integrations.research_source,
        frameflow_core::config::ResearchSourceKind::Rss
    );
    assert_eq!(view.integrations.research_rss_url, "https://example.com/feed.xml");
    let reopened = StudioService::open(tmp.path()).unwrap();
    assert!(reopened.config().jianying.enabled);
    assert!(!reopened.config().tikhub.enabled);
    assert!(reopened.config().publishers.external.enabled);
    assert!(!reopened.config().publishers.interest_card.enabled);
    assert_eq!(
        reopened.config().research.source,
        frameflow_core::config::ResearchSourceKind::Rss
    );

    // Later toggles don't reset unrelated choices.
    let view = reopened
        .update_settings(&patch(json!({"integrations": {"jianying_enabled": false}})))
        .unwrap();
    assert!(!view.integrations.jianying_enabled);
    assert!(view.integrations.external_bridge_enabled);
    assert!(!view.integrations.interest_card_enabled);
    assert_eq!(
        view.integrations.research_source,
        frameflow_core::config::ResearchSourceKind::Rss
    );

    // Invalid RSS endpoints are rejected before writing anything.
    let error = reopened
        .update_settings(&patch(json!({
            "integrations": {
                "research_source": "rss",
                "research_rss_url": "file:///C:/secret"
            }
        })))
        .unwrap_err();
    assert!(error.to_string().contains("RSS"), "{error}");
    assert_eq!(
        reopened.config().research.rss_url,
        "https://example.com/feed.xml"
    );
}

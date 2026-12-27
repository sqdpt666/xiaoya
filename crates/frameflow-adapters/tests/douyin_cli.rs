//! Integration tests for `DouyinClient` using a temporary Node.js mock of the
//! `douyin-open-cli` command tree. No network, accounts, or user config are
//! touched: every scenario lives in its own temp directory.

use frameflow_adapters::douyin::DouyinClient;
use frameflow_adapters::publish::{PublishAttempt, PublishInput};
use frameflow_core::config::DouyinConfig;
use frameflow_core::models::Visibility;
use frameflow_core::validation::build_douyin_caption;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tempfile::TempDir;

const SCRIPT: &str = r##"'use strict';
const fs = require('fs');
const rawArgs = process.argv.slice(2);
const scenarioPath = rawArgs.shift();
const s = JSON.parse(fs.readFileSync(scenarioPath, 'utf8'));
const args = rawArgs;
function log(entry) {
  if (s.log) fs.appendFileSync(s.log, JSON.stringify(entry) + '\n');
}
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const out = (text) => process.stdout.write(text);
function emit(text) {
  if (s.upgrade_notice) {
    process.stdout.write('升级提示：发现新版本，请运行 douyin-open-cli self update（不影响当前命令）。\n');
  }
  process.stdout.write(text);
}

const ROOT_HELP = `Douyin OpenAPI command line

Usage:
  douyin-open-cli [flags]
  douyin-open-cli [command]

Available Commands:
  auth             登录、授权状态与退出
  help             Help about any command
  self             检查版本更新与升级
  user             查询用户资料、收藏与喜欢
  video            查询作品、上传视频与投稿

Flags:
  -h, --help      help for douyin-open-cli
  -v, --version   version for douyin-open-cli
`;

const VIDEO_HELP_NEW = `查询作品与文本

Usage:
  douyin-open-cli video [flags]
  douyin-open-cli video [command]

Available Commands:
  list        List published videos
  parse       Get video text
  text        Get video text

Flags:
  -h, --help   help for video

Use "douyin-open-cli video [command] --help" for more information about a command.
`;

const VIDEO_HELP_OLD = `查询作品、上传视频与投稿

Usage:
  douyin-open-cli video [flags]
  douyin-open-cli video [command]

Available Commands:
  get          Get video details
  list         List published videos
  parse        Get video text
  publish      Publish video
  text         Get video text
  upload       Upload video
  upload-image Upload an image for a video cover

Flags:
  -h, --help   help for video

Use "douyin-open-cli video [command] --help" for more information about a command.
`;

const VIDEO_HELP_NO_COVER = VIDEO_HELP_OLD.replace('  upload-image Upload an image for a video cover\n', '');

const LEAF_UPLOAD = `Upload video

Usage:
  douyin-open-cli video upload [flags]

Flags:
      --data string     OpenAPI parameters (JSON, @FILE or -)
      --file string     Video file
      --yes             Confirm write operation
`;

const LEAF_UPLOAD_IMAGE = `Upload an image for a video cover

Usage:
  douyin-open-cli video upload-image [flags]

Flags:
      --data string     Image parameters (JSON, @FILE or -)
      --file string     Local image file (up to 300 MiB)
      --yes             Confirm write operation
`;

const LEAF_PUBLISH = `Publish video

Usage:
  douyin-open-cli video publish [flags]

Flags:
      --data string       OpenAPI parameters (JSON, @FILE or -)
      --file string       Video file
      --title string      Video title
      --video-id string   Uploaded encrypted video ID
      --yes               Confirm write operation
`;

async function main() {
  log({ kind: 'invoke', args: args });
  if (s.mode === 'broken') {
    process.stderr.write('mock douyin CLI is broken\n');
    process.exitCode = 2;
    return;
  }
  const mode = s.mode || 'readonly';
  const publishable = mode === 'full' || mode === 'publish_no_cover';
  const videoHelp = mode === 'full' ? VIDEO_HELP_OLD : mode === 'publish_no_cover' ? VIDEO_HELP_NO_COVER : VIDEO_HELP_NEW;

  if (args.length === 1 && args[0] === '--version') {
    emit(`douyin-open-cli version ${publishable ? '1.0.5' : '1.0.12'}\n`);
    return;
  }
  if (args.length === 1 && args[0] === '--help') {
    out(ROOT_HELP);
    return;
  }
  if (args[0] === 'video' && args[1] === '--help') {
    out(videoHelp);
    return;
  }
  if (args[0] === 'video' && ['upload', 'upload-image', 'publish'].includes(args[1]) && args[2] === '--help') {
    if (!publishable) {
      // v1.0.12: unknown leaf help silently falls back to the parent help, exit 0.
      out(VIDEO_HELP_NEW);
      return;
    }
    if (args[1] === 'upload') {
      out(LEAF_UPLOAD);
      return;
    }
    if (args[1] === 'upload-image') {
      out(mode === 'publish_no_cover' ? videoHelp : LEAF_UPLOAD_IMAGE);
      return;
    }
    out(LEAF_PUBLISH);
    return;
  }
  if (args[0] === 'auth' && args[1] === 'status') {
    const logged = !!s.logged_in;
    const data = {
      credential_status: logged ? 'active' : 'expired',
      expires_at: '2026-12-08T07:04:13.780633+08:00',
      logged_in: logged,
      missing_scopes: [],
      open_id: 'open-id-mock-123',
      reauthorization_reason: logged ? null : 'token_expired',
      reauthorization_required: !logged,
      requested_scopes: ['user_info'],
    };
    out(JSON.stringify({ ok: true, data: data, meta: { schema_version: '1' } }) + '\n');
    return;
  }
  if (args[0] === 'auth' && args[1] === 'login') {
    if (args[2] === '--begin') {
      out(JSON.stringify({ ok: true, data: { key: 'mock-login-key', expires_in: 300 } }) + '\n');
      return;
    }
    if (args[2] === '--complete') {
      out(JSON.stringify({ ok: true, data: { logged_in: true } }) + '\n');
      return;
    }
  }
  if (args[0] === 'video' && args[1] === 'list') {
    const index = args.indexOf('--count');
    const count = index >= 0 ? Number(args[index + 1]) : 20;
    out(JSON.stringify({ ok: true, data: { items: [], count: count } }) + '\n');
    return;
  }
  if (args[0] === 'video' && args[1] === 'upload') {
    if (s.upload_delay_ms) await sleep(s.upload_delay_ms);
    if (s.upload_error) {
      emit(JSON.stringify({ ok: false, error: s.upload_error, meta: { schema_version: '1' } }) + '\n');
      process.exitCode = 1;
      return;
    }
    const id = s.video_id === undefined ? 'mock-video-id' : s.video_id;
    const data = s.upload_missing_id
      ? { status: 'done' }
      : { video_id: id, http_responses: [JSON.stringify({ response: { video: { video_id: id } } })] };
    emit(JSON.stringify({ ok: true, data: data, meta: { schema_version: '1' } }) + '\n');
    return;
  }
  if (args[0] === 'video' && args[1] === 'upload-image') {
    if (s.cover_delay_ms) await sleep(s.cover_delay_ms);
    if (s.cover_error) {
      emit(JSON.stringify({ ok: false, error: s.cover_error, meta: { schema_version: '1' } }) + '\n');
      process.exitCode = 1;
      return;
    }
    const id = s.image_id === undefined ? 'mock-image-id' : s.image_id;
    emit(JSON.stringify({ ok: true, data: { image: { image_id: id, width: 1080, height: 1920 } }, meta: { schema_version: '1' } }) + '\n');
    return;
  }
  if (args[0] === 'video' && args[1] === 'publish') {
    const dataIndex = args.indexOf('--data');
    const dataArg = dataIndex >= 0 ? args[dataIndex + 1] : null;
    let payload = null;
    let payloadPath = null;
    if (dataArg && dataArg.startsWith('@')) {
      payloadPath = dataArg.slice(1);
      try {
        payload = JSON.parse(fs.readFileSync(payloadPath, 'utf8'));
      } catch (err) {
        payload = { __read_error: String(err) };
      }
    }
    log({ kind: 'publish_payload', data_arg: dataArg, payload_path: payloadPath, payload: payload, payload_exists: payloadPath ? fs.existsSync(payloadPath) : false });
    if (s.publish_delay_ms) await sleep(s.publish_delay_ms);
    if (s.publish_raw !== undefined) {
      emit(s.publish_raw);
      process.exitCode = s.publish_exit_code || 0;
      return;
    }
    if (s.publish_error) {
      emit(JSON.stringify({ ok: false, error: s.publish_error, meta: { schema_version: '1' } }) + '\n');
      process.exitCode = 1;
      return;
    }
    const item = s.item_id === undefined ? 'mock-item-id' : s.item_id;
    const data = {};
    if (item !== null) {
      data.item_id = item;
      data.aweme_id = item;
    }
    if (s.share_url !== null) {
      data.share_url = s.share_url || ('https://www.douyin.com/video/' + item);
    }
    emit(JSON.stringify({ ok: true, data: data, meta: { schema_version: '1' } }) + '\n');
    return;
  }
  process.stderr.write('unknown command "' + args.join(' ') + '"\n');
  process.exitCode = 1;
}
main().catch((err) => {
  process.stderr.write('mock failure: ' + String(err) + '\n');
  process.exitCode = 2;
});
"##;

struct Env {
    _dir: TempDir,
    script: PathBuf,
    scenario: PathBuf,
    log: PathBuf,
    video: PathBuf,
    cover: PathBuf,
}

fn setup(mut scenario: Value) -> Env {
    let dir = tempfile::tempdir().unwrap();
    let script = dir.path().join("mock_douyin.js");
    std::fs::write(&script, SCRIPT).unwrap();
    let log = dir.path().join("calls.jsonl");
    scenario["log"] = json!(log.to_string_lossy().to_string());
    let scenario_path = dir.path().join("scenario.json");
    std::fs::write(&scenario_path, serde_json::to_vec(&scenario).unwrap()).unwrap();
    let video = dir.path().join("video.mp4");
    std::fs::write(&video, b"fake video bytes for mock only").unwrap();
    let cover = dir.path().join("cover.png");
    std::fs::write(&cover, b"fake cover bytes for mock only").unwrap();
    Env {
        _dir: dir,
        script,
        scenario: scenario_path,
        log,
        video,
        cover,
    }
}

fn client(env: &Env, timeout_secs: u64) -> DouyinClient {
    let config = DouyinConfig {
        enabled: true,
        program: Some("node".to_string()),
        prefix_args: vec![
            env.script.to_string_lossy().to_string(),
            env.scenario.to_string_lossy().to_string(),
        ],
        account_name: None,
        timeout_secs,
    };
    DouyinClient::new(&config).expect("mock node program resolves")
}

fn entries(env: &Env) -> Vec<Value> {
    std::fs::read_to_string(&env.log)
        .unwrap_or_default()
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .collect()
}

fn invocations(env: &Env) -> Vec<Vec<String>> {
    entries(env)
        .into_iter()
        .filter(|entry| entry["kind"] == "invoke")
        .map(|entry| {
            entry["args"]
                .as_array()
                .map(|items| {
                    items
                        .iter()
                        .map(|item| item.as_str().unwrap_or("").to_string())
                        .collect()
                })
                .unwrap_or_default()
        })
        .collect()
}

fn has_prefix(invocations: &[Vec<String>], prefix: &[&str]) -> bool {
    invocations.iter().any(|args| {
        args.len() >= prefix.len()
            && args
                .iter()
                .zip(prefix.iter())
                .all(|(arg, expected)| arg == expected)
    })
}

fn any_write(invocations: &[Vec<String>]) -> bool {
    invocations
        .iter()
        .any(|args| args.iter().any(|arg| arg == "--yes"))
}

/// Count real write invocations for a video subcommand (ignoring `--help`).
fn write_calls(invocations: &[Vec<String>], subcommand: &str) -> usize {
    invocations
        .iter()
        .filter(|args| {
            args.get(0).map(String::as_str) == Some("video")
                && args.get(1).map(String::as_str) == Some(subcommand)
                && args.iter().any(|arg| arg == "--yes")
        })
        .count()
}

fn publish_payload(env: &Env) -> Value {
    entries(env)
        .into_iter()
        .find(|entry| entry["kind"] == "publish_payload")
        .expect("publish payload was logged")
}

fn base_input(env: &Env, cover: bool) -> PublishInput {
    PublishInput {
        video: env.video.clone(),
        cover: if cover { Some(env.cover.clone()) } else { None },
        title: "测试标题".to_string(),
        description: "测试描述".to_string(),
        tags: vec!["工具".to_string(), "效率".to_string()],
        visibility: Visibility::Private,
        video_media_id: None,
        cover_media_id: None,
    }
}

#[tokio::test]
async fn probe_distinguishes_readonly_and_publish_contracts() {
    let env = setup(json!({"mode": "readonly"}));
    let caps = client(&env, 10).probe().await.unwrap();
    assert!(caps.available, "detail: {}", caps.detail);
    assert_eq!(caps.version.as_deref(), Some("1.0.12"));
    assert_eq!(caps.commands, vec!["list", "parse", "text"]);
    assert!(!caps.publish);
    assert!(!caps.upload_image);
    assert!(caps.detail.contains("不支持视频发布"), "{}", caps.detail);
    assert!(caps.detail.contains("退出码"), "{}", caps.detail);
    let calls = invocations(&env);
    assert!(has_prefix(&calls, &["--version"]));
    assert!(has_prefix(&calls, &["--help"]));
    assert!(has_prefix(&calls, &["video", "--help"]));
    assert!(!any_write(&calls), "probe must never pass --yes: {calls:?}");
    assert!(!has_prefix(&calls, &["auth"]), "probe is help/version only");

    let env = setup(json!({"mode": "full"}));
    let caps = client(&env, 10).probe().await.unwrap();
    assert!(caps.available, "detail: {}", caps.detail);
    assert_eq!(caps.version.as_deref(), Some("1.0.5"));
    assert!(caps.publish);
    assert!(caps.upload_image);
    for expected in [
        "get",
        "list",
        "parse",
        "publish",
        "text",
        "upload",
        "upload-image",
    ] {
        assert!(
            caps.commands.iter().any(|command| command == expected),
            "missing {expected}: {:?}",
            caps.commands
        );
    }
    assert!(caps.detail.contains("video publish"), "{}", caps.detail);
    let calls = invocations(&env);
    for leaf in ["upload", "publish", "upload-image"] {
        assert!(
            has_prefix(&calls, &["video", leaf, "--help"]),
            "leaf help for {leaf} should be confirmed"
        );
    }
    assert!(!any_write(&calls));

    // Publish + upload are declared, cover upload is not.
    let env = setup(json!({"mode": "publish_no_cover"}));
    let caps = client(&env, 10).probe().await.unwrap();
    assert!(caps.publish);
    assert!(!caps.upload_image);
    assert!(caps.detail.contains("cover_tsp"), "{}", caps.detail);
}

#[tokio::test]
async fn probe_failures_are_ok_unavailable() {
    let env = setup(json!({"mode": "broken"}));
    let caps = client(&env, 10).probe().await.unwrap();
    assert!(!caps.available);
    assert!(!caps.publish);
    assert!(!caps.upload_image);
    assert!(caps.commands.is_empty());
    assert!(
        caps.detail.contains("未能探测到可用的抖音 CLI"),
        "{}",
        caps.detail
    );

    // Publish must fail safely without auth/upload/publish writes.
    let mut input = base_input(&env, false);
    input.video_media_id = Some("vid-old".into());
    match client(&env, 10).publish(&input).await {
        PublishAttempt::Failed {
            message,
            raw,
            video_media_id,
            cover_media_id,
        } => {
            assert!(raw.is_none());
            assert_eq!(video_media_id.as_deref(), Some("vid-old"));
            assert_eq!(cover_media_id, None);
            assert!(message.contains("外部发布器"), "{}", message);
        }
        other => panic!("expected Failed, got {other:?}"),
    }
    let calls = invocations(&env);
    assert!(!any_write(&calls), "no write step may run: {calls:?}");
    assert!(!has_prefix(&calls, &["auth"]));
}

#[tokio::test]
async fn readonly_cli_publish_fails_safely_and_keeps_input_ids() {
    let env = setup(json!({"mode": "readonly", "logged_in": true}));
    let mut input = base_input(&env, true);
    input.video_media_id = Some("vid-from-earlier".into());
    input.cover_media_id = Some("img-from-earlier".into());
    match client(&env, 10).publish(&input).await {
        PublishAttempt::Failed {
            message,
            raw,
            video_media_id,
            cover_media_id,
        } => {
            assert!(raw.is_none());
            assert_eq!(video_media_id.as_deref(), Some("vid-from-earlier"));
            assert_eq!(cover_media_id.as_deref(), Some("img-from-earlier"));
            assert!(message.contains("不支持 video publish"), "{}", message);
            assert!(message.contains("退出码"), "{}", message);
            assert!(message.contains("外部发布器"), "{}", message);
        }
        other => panic!("expected Failed, got {other:?}"),
    }
    let calls = invocations(&env);
    assert!(
        !any_write(&calls),
        "unsupported CLI must not be asked to upload: {calls:?}"
    );
    assert!(
        !has_prefix(&calls, &["auth"]),
        "capability check fails before auth/upload"
    );
}

#[tokio::test]
async fn publish_success_uploads_then_submits_expected_payload() {
    let env = setup(json!({
        "mode": "full",
        "logged_in": true,
        "video_id": "vid-123",
        "image_id": "img-456",
        "item_id": "item-789",
        "upgrade_notice": true
    }));
    let input = base_input(&env, true);
    let attempt = client(&env, 20).publish(&input).await;
    let (remote_id, url, raw, video_id, cover_id) = match attempt {
        PublishAttempt::Submitted {
            remote_id,
            url,
            raw,
            video_media_id,
            cover_media_id,
        } => (remote_id, url, raw, video_media_id, cover_media_id),
        other => panic!("expected Submitted, got {other:?}"),
    };
    assert_eq!(remote_id.as_deref(), Some("item-789"));
    assert_eq!(
        url.as_deref(),
        Some("https://www.douyin.com/video/item-789")
    );
    assert_eq!(video_id.as_deref(), Some("vid-123"));
    assert_eq!(cover_id.as_deref(), Some("img-456"));
    assert_eq!(raw["ok"], true);
    assert_eq!(raw["data"]["item_id"], "item-789");

    let calls = invocations(&env);
    let video_arg = env.video.to_string_lossy().to_string();
    let cover_arg = env.cover.to_string_lossy().to_string();
    let expected_upload = vec![
        "video".to_string(),
        "upload".into(),
        "--file".into(),
        video_arg,
        "--yes".into(),
    ];
    let expected_cover = vec![
        "video".to_string(),
        "upload-image".into(),
        "--file".into(),
        cover_arg,
        "--yes".into(),
    ];
    assert!(
        calls.iter().any(|args| *args == expected_upload),
        "calls: {calls:?}"
    );
    assert!(
        calls.iter().any(|args| *args == expected_cover),
        "calls: {calls:?}"
    );
    let upload_pos = calls
        .iter()
        .position(|args| *args == expected_upload)
        .unwrap();
    let cover_pos = calls
        .iter()
        .position(|args| *args == expected_cover)
        .unwrap();
    let publish_pos = calls
        .iter()
        .position(|args| {
            args.len() == 5
                && args[0] == "video"
                && args[1] == "publish"
                && args[2] == "--data"
                && args[4] == "--yes"
        })
        .expect("publish invocation");
    assert!(
        upload_pos < cover_pos && cover_pos < publish_pos,
        "upload → cover → publish order"
    );

    let entry = publish_payload(&env);
    let payload = &entry["payload"];
    assert_eq!(payload["video_id"], "vid-123");
    assert_eq!(
        payload["text"],
        build_douyin_caption(&input.title, &input.description, &input.tags, 1000)
    );
    assert_eq!(payload["private_status"], 1);
    assert_eq!(payload["publish_way"], 0);
    assert_eq!(payload["download_type"], 0);
    assert_eq!(payload["custom_cover_image_url"], "img-456");
    assert!(payload.get("cover_tsp").is_none());
    // `--data` is one argv item beginning with `@`, not a shell command line.
    let data_arg = entry["data_arg"].as_str().unwrap();
    assert!(data_arg.starts_with('@'), "{data_arg}");
    let payload_path = PathBuf::from(entry["payload_path"].as_str().unwrap());
    assert!(
        payload_path != env.video && payload_path.exists() == false,
        "temp payload must be removed after publish"
    );
    assert_eq!(entry["payload_exists"], true);
    // The publish invocation itself happened exactly once.
    assert_eq!(
        calls
            .iter()
            .filter(|args| args.get(1).map(String::as_str) == Some("publish")
                && args.iter().any(|a| a == "--yes"))
            .count(),
        1
    );
}

#[tokio::test]
async fn publish_reuses_existing_media_ids_without_reuploading() {
    let env = setup(json!({"mode": "full", "logged_in": true}));
    let mut input = base_input(&env, true);
    input.video_media_id = Some("vid-existing".into());
    input.cover_media_id = Some("img-existing".into());
    match client(&env, 20).publish(&input).await {
        PublishAttempt::Submitted {
            video_media_id,
            cover_media_id,
            raw,
            remote_id,
            ..
        } => {
            assert_eq!(video_media_id.as_deref(), Some("vid-existing"));
            assert_eq!(cover_media_id.as_deref(), Some("img-existing"));
            assert_eq!(raw["ok"], true);
            assert_eq!(remote_id.as_deref(), Some("mock-item-id"));
        }
        other => panic!("expected Submitted, got {other:?}"),
    }
    let calls = invocations(&env);
    assert!(!any_write(
        &calls
            .iter()
            .filter(|args| args.get(1).map(String::as_str) != Some("publish"))
            .cloned()
            .collect::<Vec<_>>()
    ));
    assert!(
        !has_prefix(&calls, &["video", "upload", "--file"]),
        "must not re-upload the video"
    );
    assert!(
        !has_prefix(&calls, &["video", "upload-image", "--file"]),
        "must not re-upload the cover"
    );
    assert!(has_prefix(&calls, &["video", "publish", "--data"]));
    let payload = publish_payload(&env)["payload"].clone();
    assert_eq!(payload["video_id"], "vid-existing");
    assert_eq!(payload["custom_cover_image_url"], "img-existing");
    assert!(payload.get("cover_tsp").is_none());
}

#[tokio::test]
async fn publish_timeout_is_outcome_unknown_and_keeps_media_ids() {
    let env = setup(json!({
        "mode": "full",
        "logged_in": true,
        "video_id": "vid-timeout",
        "image_id": "img-timeout",
        // 探针本身会依次启动多个 mock 进程；并行测试时耗时可能超过 4 秒。
        // 把 mock 的投稿延迟拉大，断言“2 秒超时先于 mock 完成”才不受并行负载影响。
        "publish_delay_ms": 30000
    }));
    let input = base_input(&env, true);
    let started = Instant::now();
    let attempt = client(&env, 2).publish(&input).await;
    let elapsed = started.elapsed();
    // `publish` first probes the CLI with several short child processes; the wall
    // clock therefore exceeds the 2 s request timeout by the probe time. The mock
    // holds the publish request for 30 s, so this still proves the timeout fired
    // before the mock could finish, without making the assertion depend on how
    // many tests are running in parallel.
    assert!(
        elapsed < Duration::from_secs(20),
        "timeout must fire before the mock finishes, took {elapsed:?}"
    );
    match attempt {
        PublishAttempt::OutcomeUnknown {
            message,
            raw,
            video_media_id,
            cover_media_id,
        } => {
            assert!(raw.is_none());
            assert_eq!(video_media_id.as_deref(), Some("vid-timeout"));
            assert_eq!(cover_media_id.as_deref(), Some("img-timeout"));
            assert!(message.contains("超时"), "{}", message);
            assert!(message.contains("不要自动重试"), "{}", message);
        }
        other => panic!("expected OutcomeUnknown, got {other:?}"),
    }
    let calls = invocations(&env);
    assert_eq!(
        write_calls(&calls, "publish"),
        1,
        "a timed-out publish must not be retried: {calls:?}"
    );
    let entry = publish_payload(&env);
    let payload_path = PathBuf::from(entry["payload_path"].as_str().unwrap());
    assert!(
        !payload_path.exists(),
        "temp payload must be cleaned after a timeout too"
    );
    assert_eq!(
        entry["payload_exists"], true,
        "the mock could read the payload before sleeping"
    );
}

#[tokio::test]
async fn publish_not_logged_in_needs_auth_without_uploading() {
    let env = setup(json!({"mode": "full", "logged_in": false}));
    let input = base_input(&env, true);
    match client(&env, 10).publish(&input).await {
        PublishAttempt::NeedsAuth { message } => {
            assert!(message.contains("未上传任何素材"), "{}", message);
            assert!(message.contains("auth login"), "{}", message);
        }
        other => panic!("expected NeedsAuth, got {other:?}"),
    }
    let calls = invocations(&env);
    assert!(
        !any_write(&calls),
        "no write may run when logged out: {calls:?}"
    );
    assert!(has_prefix(&calls, &["auth", "status", "--output", "json"]));
    assert!(
        !has_prefix(&calls, &["auth", "login"]),
        "publish must never start login implicitly"
    );
}

#[tokio::test]
async fn auth_state_and_read_only_helpers_parse_cli_json() {
    let env = setup(json!({"mode": "readonly", "logged_in": true}));
    let client = client(&env, 10);
    let state = client.auth_state().await.unwrap();
    assert!(state.logged_in);
    assert_eq!(state.credential_status, "active");
    assert_eq!(state.open_id.as_deref(), Some("open-id-mock-123"));
    assert_eq!(
        state.expires_at.as_deref(),
        Some("2026-12-08T07:04:13.780633+08:00")
    );
    assert!(!state.reauthorization_required);
    assert_eq!(state.raw["ok"], true);

    assert_eq!(client.list_videos(0).await.unwrap()["data"]["count"], 1);
    assert_eq!(client.list_videos(99).await.unwrap()["data"]["count"], 30);
    assert_eq!(
        client.begin_login().await.unwrap()["data"]["key"],
        "mock-login-key"
    );
    assert_eq!(
        client.complete_login().await.unwrap()["data"]["logged_in"],
        true
    );
    let calls = invocations(&env);
    assert!(has_prefix(&calls, &["auth", "login", "--begin"]));
    assert!(has_prefix(&calls, &["auth", "login", "--complete"]));
    assert!(!any_write(&calls));
}

#[tokio::test]
async fn upload_success_without_video_id_is_unknown_and_never_publishes() {
    let env = setup(json!({"mode": "full", "logged_in": true, "upload_missing_id": true}));
    let input = base_input(&env, true);
    match client(&env, 10).publish(&input).await {
        PublishAttempt::OutcomeUnknown {
            message,
            raw,
            video_media_id,
            cover_media_id,
        } => {
            assert!(message.contains("找不到 video_id"), "{}", message);
            assert!(message.contains("不要自动重传"), "{}", message);
            assert_eq!(raw.as_ref().unwrap()["ok"], true);
            assert_eq!(video_media_id, None);
            assert_eq!(cover_media_id, None);
        }
        other => panic!("expected OutcomeUnknown, got {other:?}"),
    }
    let calls = invocations(&env);
    assert_eq!(write_calls(&calls, "upload"), 1);
    assert_eq!(
        write_calls(&calls, "upload-image"),
        0,
        "must stop after unknown upload"
    );
    assert_eq!(
        write_calls(&calls, "publish"),
        0,
        "must not submit without a video_id"
    );
}

#[tokio::test]
async fn upload_definite_error_fails_and_preserves_previous_ids() {
    let env = setup(json!({
        "mode": "full",
        "logged_in": true,
        "upload_error": {"code": "INVALID_ARGUMENT", "message": "video file was rejected", "retryable": false}
    }));
    let mut input = base_input(&env, true);
    input.cover_media_id = Some("img-from-earlier".into());
    match client(&env, 10).publish(&input).await {
        PublishAttempt::Failed {
            message,
            raw,
            video_media_id,
            cover_media_id,
        } => {
            assert!(message.contains("video file was rejected"), "{}", message);
            assert_eq!(raw.as_ref().unwrap()["ok"], false);
            assert_eq!(raw.as_ref().unwrap()["error"]["code"], "INVALID_ARGUMENT");
            assert_eq!(video_media_id, None);
            assert_eq!(cover_media_id.as_deref(), Some("img-from-earlier"));
        }
        other => panic!("expected Failed, got {other:?}"),
    }
    let calls = invocations(&env);
    assert_eq!(write_calls(&calls, "upload"), 1);
    assert_eq!(write_calls(&calls, "upload-image"), 0);
    assert_eq!(write_calls(&calls, "publish"), 0);

    // A timeout/unknown-classified upload error is OutcomeUnknown instead.
    let env = setup(json!({
        "mode": "full",
        "logged_in": true,
        "upload_error": {"code": "WRITE_OUTCOME_UNKNOWN", "message": "upload outcome unknown after send"}
    }));
    match client(&env, 10).publish(&base_input(&env, true)).await {
        PublishAttempt::OutcomeUnknown { message, raw, .. } => {
            assert!(message.contains("不确定"), "{}", message);
            assert_eq!(
                raw.as_ref().unwrap()["error"]["code"],
                "WRITE_OUTCOME_UNKNOWN"
            );
        }
        other => panic!("expected OutcomeUnknown, got {other:?}"),
    }
    assert_eq!(write_calls(&invocations(&env), "publish"), 0);
}

#[tokio::test]
async fn cover_fallback_uses_cover_tsp_and_records_the_limitation() {
    let env =
        setup(json!({"mode": "publish_no_cover", "logged_in": true, "video_id": "vid-fallback"}));
    let input = base_input(&env, true);
    let attempt = client(&env, 10).publish(&input).await;
    let (raw, video_id, cover_id) = match attempt {
        PublishAttempt::Submitted {
            raw,
            video_media_id,
            cover_media_id,
            ..
        } => (raw, video_media_id, cover_media_id),
        other => panic!("expected Submitted, got {other:?}"),
    };
    assert_eq!(video_id.as_deref(), Some("vid-fallback"));
    assert_eq!(cover_id, None);
    let notes = raw["_frameflow"]["notes"]
        .as_array()
        .expect("fallback note recorded in raw");
    assert!(notes
        .iter()
        .any(|note| note.as_str().unwrap_or("").contains("cover_tsp=1.0")));
    let payload = publish_payload(&env)["payload"].clone();
    assert_eq!(payload["cover_tsp"], 1.0);
    assert!(payload.get("custom_cover_image_url").is_none());
    let calls = invocations(&env);
    assert_eq!(
        write_calls(&calls, "upload-image"),
        0,
        "unavailable cover leaf must not be called"
    );
    assert!(has_prefix(&calls, &["video", "publish", "--data"]));
}

#[tokio::test]
async fn publish_error_replies_are_classified_and_keep_ids() {
    // Definite server-side rejection → Failed with raw and both uploaded IDs.
    let env = setup(json!({
        "mode": "full",
        "logged_in": true,
        "video_id": "vid-err",
        "image_id": "img-err",
        "publish_error": {"code": "INVALID_ARGUMENT", "message": "title was rejected by the server", "retryable": false}
    }));
    match client(&env, 10).publish(&base_input(&env, true)).await {
        PublishAttempt::Failed {
            message,
            raw,
            video_media_id,
            cover_media_id,
        } => {
            assert!(
                message.contains("title was rejected by the server"),
                "{}",
                message
            );
            let raw = raw.expect("raw error JSON preserved");
            assert_eq!(raw["ok"], false);
            assert_eq!(raw["error"]["code"], "INVALID_ARGUMENT");
            assert_eq!(video_media_id.as_deref(), Some("vid-err"));
            assert_eq!(cover_media_id.as_deref(), Some("img-err"));
        }
        other => panic!("expected Failed, got {other:?}"),
    }

    // Unknown-classified server error → OutcomeUnknown with raw and IDs.
    let env = setup(json!({
        "mode": "full",
        "logged_in": true,
        "video_id": "vid-unk",
        "image_id": "img-unk",
        "publish_error": {"code": "WRITE_OUTCOME_UNKNOWN", "message": "publish response was lost", "retryable": false}
    }));
    match client(&env, 10).publish(&base_input(&env, true)).await {
        PublishAttempt::OutcomeUnknown {
            message,
            raw,
            video_media_id,
            cover_media_id,
        } => {
            assert!(message.contains("不确定"), "{}", message);
            let raw = raw.expect("raw error JSON preserved");
            assert_eq!(raw["error"]["code"], "WRITE_OUTCOME_UNKNOWN");
            assert_eq!(video_media_id.as_deref(), Some("vid-unk"));
            assert_eq!(cover_media_id.as_deref(), Some("img-unk"));
        }
        other => panic!("expected OutcomeUnknown, got {other:?}"),
    }
    assert_eq!(
        write_calls(&invocations(&env), "publish"),
        1,
        "unknown publish results are never retried automatically"
    );

    // ok:true without any item id is still Submitted (submission accepted), with remote_id None.
    let env = setup(json!({"mode": "full", "logged_in": true, "item_id": null, "share_url": null}));
    match client(&env, 10).publish(&base_input(&env, false)).await {
        PublishAttempt::Submitted {
            remote_id,
            url,
            video_media_id,
            cover_media_id,
            raw,
        } => {
            assert_eq!(remote_id, None);
            assert_eq!(url, None);
            assert_eq!(video_media_id.as_deref(), Some("mock-video-id"));
            assert_eq!(cover_media_id, None);
            assert_eq!(raw["ok"], true);
        }
        other => panic!("expected Submitted, got {other:?}"),
    }
}

#[test]
fn capability_errors_explain_installation_and_configuration() {
    let disabled = DouyinConfig {
        enabled: false,
        ..DouyinConfig::default()
    };
    match DouyinClient::new(&disabled) {
        Err(frameflow_core::FrameError::Capability(message)) => {
            assert!(message.contains("douyin-open-cli"));
            assert!(message.contains("FRAMEFLOW_DOUYIN_CLI"));
            assert!(message.contains("publishers.douyin.program"));
        }
        other => panic!("expected Capability, got {other:?}"),
    }

    let temp = tempfile::tempdir().unwrap();
    let missing = temp.path().join("definitely-not-a-douyin-cli.exe");
    let bad_program = DouyinConfig {
        enabled: true,
        program: Some(missing.to_string_lossy().to_string()),
        ..DouyinConfig::default()
    };
    match DouyinClient::new(&bad_program) {
        Err(frameflow_core::FrameError::Capability(message)) => {
            assert!(message.contains("找不到配置的抖音 CLI 程序"), "{message}");
            assert!(message.contains("外部发布器"));
        }
        other => panic!("expected Capability, got {other:?}"),
    }
}

#[test]
fn helper_absolute_path_keeps_absolute_input() {
    let env = setup(json!({"mode": "readonly"}));
    let input = base_input(&env, false);
    assert!(input.video.is_absolute());
    assert_eq!(input.video.file_name().unwrap(), "video.mp4");
    assert!(!Path::new("relative").is_absolute());
}

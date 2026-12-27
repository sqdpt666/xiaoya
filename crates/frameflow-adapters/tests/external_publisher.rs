//! Integration tests for the user-configured external publishing bridge,
//! driven by a temporary Node.js mock program. Nothing leaves the machine and
//! no real publisher is contacted.

use frameflow_adapters::external_publisher::ExternalPublisher;
use frameflow_adapters::publish::{PublishAttempt, PublishContext, PublishInput};
use frameflow_core::config::ExternalPublisherConfig;
use frameflow_core::models::Visibility;
use frameflow_core::FrameError;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tempfile::TempDir;

const SCRIPT: &str = r##"'use strict';
const fs = require('fs');
const raw = process.argv.slice(2);
const scenarioPath = raw.shift();
const s = JSON.parse(fs.readFileSync(scenarioPath, 'utf8'));
const args = raw;
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
function log(entry) {
  if (s.log) fs.appendFileSync(s.log, JSON.stringify(entry) + '\n');
}
async function main() {
  const payloadPath = args[0];
  let payload = null;
  let exists = false;
  try {
    payload = JSON.parse(fs.readFileSync(payloadPath, 'utf8'));
    exists = true;
  } catch (err) {
    payload = { __read_error: String(err) };
  }
  log({ kind: 'invoke', argv: args, payload: payload, payload_path: payloadPath, payload_exists: exists });
  if (s.stderr) process.stderr.write(s.stderr);
  if (s.delay_ms) await sleep(s.delay_ms);
  if (s.stdout_before !== undefined) process.stdout.write(s.stdout_before);
  if (s.stdout !== undefined) process.stdout.write(s.stdout);
  if (s.stdout_after !== undefined) process.stdout.write(s.stdout_after);
  process.exitCode = s.exit_code || 0;
}
main().catch((err) => {
  process.stderr.write('mock external publisher failure: ' + String(err) + '\n');
  process.exitCode = 2;
});
"##;

struct Env {
    _dir: TempDir,
    script: PathBuf,
    scenario: PathBuf,
    log: PathBuf,
    workspace: PathBuf,
    video: PathBuf,
    cover: PathBuf,
}

fn setup(mut scenario: Value) -> Env {
    let dir = tempfile::tempdir().unwrap();
    let script = dir.path().join("mock_external.js");
    std::fs::write(&script, SCRIPT).unwrap();
    let log = dir.path().join("calls.jsonl");
    scenario["log"] = json!(log.to_string_lossy().to_string());
    let scenario_path = dir.path().join("scenario.json");
    std::fs::write(&scenario_path, serde_json::to_vec(&scenario).unwrap()).unwrap();
    let workspace = dir.path().join("workspace");
    std::fs::create_dir_all(workspace.join("renders")).unwrap();
    let video = workspace.join("renders").join("video with spaces.mp4");
    std::fs::write(&video, b"fake video bytes for mock only").unwrap();
    let cover = workspace.join("renders").join("cover.png");
    std::fs::write(&cover, b"fake cover bytes for mock only").unwrap();
    Env {
        _dir: dir,
        script,
        scenario: scenario_path,
        log,
        workspace,
        video,
        cover,
    }
}

fn publisher(env: &Env, timeout_secs: u64) -> ExternalPublisher {
    let config = ExternalPublisherConfig {
        enabled: true,
        program: Some("node".to_string()),
        args: vec![
            env.script.to_string_lossy().to_string(),
            env.scenario.to_string_lossy().to_string(),
            "{payload_file}".to_string(),
            "{video}".to_string(),
            "{cover}".to_string(),
            "{title}".to_string(),
            "{description}".to_string(),
            "{tag}".to_string(),
            "{tags}".to_string(),
            "{visibility}".to_string(),
            "{workspace}".to_string(),
            "{publication_id}".to_string(),
            "{project_id}".to_string(),
        ],
        timeout_secs,
        accounts: Vec::new(),
    };
    ExternalPublisher::new(&config).expect("mock bridge configuration")
}

fn entries(env: &Env) -> Vec<Value> {
    std::fs::read_to_string(&env.log)
        .unwrap_or_default()
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .collect()
}

fn invoke_entry(env: &Env) -> Value {
    entries(env)
        .into_iter()
        .find(|entry| entry["kind"] == "invoke")
        .expect("mock bridge was invoked and logged its argv")
}

fn payload_files(env: &Env) -> Vec<PathBuf> {
    let directory = env.workspace.join("data").join("tmp");
    match std::fs::read_dir(&directory) {
        Ok(items) => items
            .filter_map(|item| item.ok().map(|entry| entry.path()))
            .filter(|path| {
                path.file_name()
                    .and_then(|name| name.to_str())
                    .map(|name| name.starts_with("publish-"))
                    .unwrap_or(false)
            })
            .collect(),
        Err(_) => Vec::new(),
    }
}

async fn run_bridge(
    scenario: Value,
    timeout_secs: u64,
    tweak: impl FnOnce(&mut PublishInput),
) -> (Env, PublishAttempt) {
    let env = setup(scenario);
    let mut input = PublishInput {
        video: env.video.clone(),
        cover: Some(env.cover.clone()),
        title: "测试标题".to_string(),
        description: "测试描述".to_string(),
        tags: vec!["工具".to_string(), "效率".to_string()],
        visibility: Visibility::Private,
        video_media_id: None,
        cover_media_id: None,
    };
    tweak(&mut input);
    let publisher = publisher(&env, timeout_secs);
    let context = PublishContext {
        publication_id: "pub-123",
        project_id: "proj-456",
        workspace_root: &env.workspace,
    };
    let attempt = publisher.publish(&input, &context).await;
    (env, attempt)
}

#[tokio::test]
async fn submitted_success_substitutes_placeholders_and_cleans_payload() {
    let response = json!({
        "status": "published",
        "remote_id": "remote-1",
        "url": "https://platform.example.test/post/1",
        "video_media_id": "new-video-id",
        "cover_media_id": "new-cover-id"
    })
    .to_string();
    let scenario = json!({
        "stdout_before": "{\"status\":\"failed\",\"error\":\"an earlier log-shaped object must not win\"}\nbridge starting…\n",
        "stdout": response,
        "stdout_after": "\nbridge finished\n"
    });
    let title = "标题 {video} & $(echo not-a-shell) \"quoted\"";
    let (env, attempt) = run_bridge(scenario, 10, |input| {
        input.title = title.to_string();
        input.description = "描述含 {cover} 与 %PATH%".to_string();
        input.video_media_id = Some("old-video-id".to_string());
        input.cover_media_id = Some("old-cover-id".to_string());
    })
    .await;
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
    assert_eq!(remote_id.as_deref(), Some("remote-1"));
    assert_eq!(url.as_deref(), Some("https://platform.example.test/post/1"));
    assert_eq!(
        video_id.as_deref(),
        Some("new-video-id"),
        "output overrides the old video media id"
    );
    assert_eq!(
        cover_id.as_deref(),
        Some("new-cover-id"),
        "output overrides the old cover media id"
    );
    assert_eq!(raw["status"], "published");
    assert_eq!(raw["remote_id"], "remote-1");

    let entry = invoke_entry(&env);
    let argv: Vec<String> = entry["argv"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item.as_str().unwrap().to_string())
        .collect();
    assert_eq!(argv.len(), 11, "argv: {argv:?}");
    let payload_path = PathBuf::from(&argv[0]);
    assert_eq!(
        payload_path,
        PathBuf::from(entry["payload_path"].as_str().unwrap())
    );
    assert!(payload_path.starts_with(env.workspace.join("data").join("tmp")));
    let file_name = payload_path
        .file_name()
        .unwrap()
        .to_string_lossy()
        .to_string();
    assert!(
        file_name.starts_with("publish-") && file_name.ends_with(".json"),
        "{file_name}"
    );
    assert_eq!(
        entry["payload_exists"], true,
        "payload must exist while the bridge runs"
    );
    assert!(
        !payload_path.exists(),
        "payload must be deleted after the bridge finishes"
    );
    assert!(
        payload_files(&env).is_empty(),
        "no publish-*.json should remain"
    );

    assert_eq!(argv[1], env.video.to_string_lossy());
    assert_eq!(argv[2], env.cover.to_string_lossy());
    // Values are inserted literally in a single pass: embedded placeholders and
    // shell metacharacters are not re-expanded or interpreted.
    assert_eq!(argv[3], title);
    assert_eq!(argv[4], "描述含 {cover} 与 %PATH%");
    assert_eq!(argv[5], "工具", "first tag only");
    assert_eq!(argv[6], "工具,效率");
    assert_eq!(argv[7], "private");
    assert_eq!(argv[8], env.workspace.to_string_lossy());
    assert_eq!(argv[9], "pub-123");
    assert_eq!(argv[10], "proj-456");

    let payload = &entry["payload"];
    assert_eq!(payload["publication_id"], "pub-123");
    assert_eq!(payload["project_id"], "proj-456");
    assert_eq!(payload["platform"], "command");
    assert_eq!(payload["title"], title);
    assert_eq!(payload["description"], "描述含 {cover} 与 %PATH%");
    assert_eq!(payload["tags"], json!(["工具", "效率"]));
    assert_eq!(payload["visibility"], "private");
    assert_eq!(
        payload["video_path"],
        env.video.to_string_lossy().to_string()
    );
    assert_eq!(
        payload["cover_path"],
        env.cover.to_string_lossy().to_string()
    );
    assert_eq!(payload["video_media_id"], "old-video-id");
    assert_eq!(payload["cover_media_id"], "old-cover-id");
}

#[tokio::test]
async fn non_json_success_is_submitted_with_stdout_raw_and_empty_cover_placeholder() {
    let scenario = json!({"stdout": "published ok; no json here\n"});
    let (env, attempt) = run_bridge(scenario, 10, |input| {
        input.cover = None;
        input.video_media_id = Some("keep-video".to_string());
        input.cover_media_id = None;
        input.title = "A title with spaces & symbols | > out.txt".to_string();
        input.tags = vec!["solo".to_string()];
    })
    .await;
    match attempt {
        PublishAttempt::Submitted {
            remote_id,
            url,
            raw,
            video_media_id,
            cover_media_id,
        } => {
            assert_eq!(remote_id, None);
            assert_eq!(url, None);
            assert_eq!(raw, json!({"stdout": "published ok; no json here\n"}));
            assert_eq!(video_media_id.as_deref(), Some("keep-video"));
            assert_eq!(cover_media_id, None);
        }
        other => panic!("expected Submitted, got {other:?}"),
    }
    let entry = invoke_entry(&env);
    let argv = entry["argv"].as_array().unwrap();
    assert_eq!(
        argv[2], "",
        "{{cover}} must be the empty string when there is no cover"
    );
    assert_eq!(argv[3], "A title with spaces & symbols | > out.txt");
    assert_eq!(argv[5], "solo");
    assert_eq!(argv[6], "solo");
    assert_eq!(entry["payload"]["cover_path"], Value::Null);
    assert_eq!(entry["payload"]["video_media_id"], "keep-video");
    assert_eq!(entry["payload"]["cover_media_id"], Value::Null);
    assert!(payload_files(&env).is_empty());
}

#[tokio::test]
async fn missing_status_exit_zero_is_submitted_with_ids_from_json() {
    let scenario = json!({
        "stdout": "{\"remote_id\":12345,\"url\":\"https://platform.example.test/p/9\",\"media_id\":\"m-9\",\"cover_media_id\":\"c-9\",\"message\":\"ok\"}\n"
    });
    let (env, attempt) = run_bridge(scenario, 10, |input| {
        input.video_media_id = Some("old-video".to_string());
        input.cover_media_id = Some("old-cover".to_string());
    })
    .await;
    match attempt {
        PublishAttempt::Submitted {
            remote_id,
            url,
            raw,
            video_media_id,
            cover_media_id,
        } => {
            assert_eq!(remote_id.as_deref(), Some("12345"));
            assert_eq!(url.as_deref(), Some("https://platform.example.test/p/9"));
            assert_eq!(
                video_media_id.as_deref(),
                Some("m-9"),
                "media_id may override video_media_id"
            );
            assert_eq!(cover_media_id.as_deref(), Some("c-9"));
            assert_eq!(raw["message"], "ok");
        }
        other => panic!("expected Submitted, got {other:?}"),
    }
    assert!(payload_files(&env).is_empty());
}

#[tokio::test]
async fn failed_bridge_with_explicit_status_is_failed_and_keeps_ids() {
    let scenario = json!({
        "exit_code": 0,
        "stdout": "{\"status\":\"failed\",\"error\":{\"code\":\"E_REJECT\",\"message\":\"caption rejected by bridge\"},\"message\":\"see error\"}"
    });
    let (env, attempt) = run_bridge(scenario, 10, |input| {
        input.video_media_id = Some("old-video".to_string());
        input.cover_media_id = Some("old-cover".to_string());
    })
    .await;
    match attempt {
        PublishAttempt::Failed {
            message,
            raw,
            video_media_id,
            cover_media_id,
        } => {
            assert!(message.contains("caption rejected by bridge"), "{message}");
            let raw = raw.expect("raw JSON kept");
            assert_eq!(raw["status"], "failed");
            assert_eq!(raw["error"]["code"], "E_REJECT");
            assert_eq!(video_media_id.as_deref(), Some("old-video"));
            assert_eq!(cover_media_id.as_deref(), Some("old-cover"));
        }
        other => panic!("expected Failed, got {other:?}"),
    }
    assert!(payload_files(&env).is_empty());

    // With a non-zero exit code and no unknown marker, a plain error is Failed.
    let scenario = json!({"exit_code": 3, "stderr": "bridge crashed: disk full\n", "stdout": ""});
    let (env, attempt) = run_bridge(scenario, 10, |input| {
        input.video_media_id = Some("old-video".to_string());
    })
    .await;
    match attempt {
        PublishAttempt::Failed {
            message,
            raw,
            video_media_id,
            cover_media_id,
        } => {
            assert!(message.contains("bridge crashed: disk full"), "{message}");
            assert!(message.contains("退出码 3"), "{message}");
            let raw = raw.expect("non-JSON failure evidence");
            assert_eq!(raw["exit_code"], 3);
            assert_eq!(raw["stderr"], "bridge crashed: disk full\n");
            assert_eq!(video_media_id.as_deref(), Some("old-video"));
            assert_eq!(cover_media_id, None);
        }
        other => panic!("expected Failed, got {other:?}"),
    }
    assert!(payload_files(&env).is_empty());
}

#[tokio::test]
async fn missing_status_exit_zero_with_error_is_failed() {
    let scenario =
        json!({"exit_code": 0, "stdout": json!({"error": "bad bridge config"}).to_string()});
    let (env, attempt) = run_bridge(scenario, 10, |_| {}).await;
    match attempt {
        PublishAttempt::Failed { message, raw, .. } => {
            assert!(message.contains("bad bridge config"), "{message}");
            assert_eq!(raw.unwrap()["error"], "bad bridge config");
        }
        other => panic!("expected Failed, got {other:?}"),
    }
    assert!(payload_files(&env).is_empty());
}

#[tokio::test]
async fn invalid_status_exit_zero_is_failed() {
    let scenario = json!({"exit_code": 0, "stdout": json!({"status": "banana", "remote_id": "should-not-be-trusted"}).to_string()});
    let (env, attempt) = run_bridge(scenario, 10, |input| {
        input.video_media_id = Some("old-video".to_string());
        input.cover_media_id = Some("old-cover".to_string());
    })
    .await;
    match attempt {
        PublishAttempt::Failed {
            message,
            raw,
            video_media_id,
            cover_media_id,
        } => {
            assert!(message.contains("无法识别"), "{message}");
            assert!(message.contains("banana"), "{message}");
            let raw = raw.unwrap();
            assert_eq!(raw["status"], "banana");
            assert_eq!(video_media_id.as_deref(), Some("old-video"));
            assert_eq!(cover_media_id.as_deref(), Some("old-cover"));
        }
        other => panic!("expected Failed, got {other:?}"),
    }
    assert!(payload_files(&env).is_empty());
}

#[tokio::test]
async fn needs_auth_unknown_and_dry_run_statuses_are_mapped() {
    // needs_auth on exit 0
    let scenario = json!({"exit_code": 0, "stdout": json!({"status": "needs_auth", "message": "token expired"}).to_string()});
    let (env, attempt) = run_bridge(scenario, 10, |_| {}).await;
    match attempt {
        PublishAttempt::NeedsAuth { message } => {
            assert!(message.contains("token expired"), "{message}")
        }
        other => panic!("expected NeedsAuth, got {other:?}"),
    }
    assert!(payload_files(&env).is_empty());

    // needs_auth with a non-zero exit is still NeedsAuth (lead-confirmed rule).
    let scenario = json!({"exit_code": 5, "stdout": json!({"status": "needs_auth", "error": "expired token"}).to_string()});
    let (env, attempt) = run_bridge(scenario, 10, |_| {}).await;
    match attempt {
        PublishAttempt::NeedsAuth { message } => {
            assert!(message.contains("expired token"), "{message}")
        }
        other => panic!("expected NeedsAuth, got {other:?}"),
    }
    assert!(payload_files(&env).is_empty());

    // unknown on exit 0 → OutcomeUnknown with raw and old IDs.
    let scenario = json!({"exit_code": 0, "stdout": json!({"status": "unknown", "message": "site dropped the connection", "video_media_id": "seen-video"}).to_string()});
    let (env, attempt) = run_bridge(scenario, 10, |input| {
        input.video_media_id = Some("old-video".to_string());
        input.cover_media_id = Some("old-cover".to_string());
    })
    .await;
    match attempt {
        PublishAttempt::OutcomeUnknown {
            message,
            raw,
            video_media_id,
            cover_media_id,
        } => {
            assert!(message.contains("site dropped the connection"), "{message}");
            let raw = raw.expect("raw kept");
            assert_eq!(raw["status"], "unknown");
            assert_eq!(
                video_media_id.as_deref(),
                Some("seen-video"),
                "output can override old id"
            );
            assert_eq!(cover_media_id.as_deref(), Some("old-cover"));
        }
        other => panic!("expected OutcomeUnknown, got {other:?}"),
    }
    assert!(payload_files(&env).is_empty());

    // unknown with non-zero exit → OutcomeUnknown.
    let scenario = json!({"exit_code": 4, "stdout": json!({"status": "unknown"}).to_string()});
    let (env, attempt) = run_bridge(scenario, 10, |input| {
        input.video_media_id = Some("old-video".to_string());
    })
    .await;
    match attempt {
        PublishAttempt::OutcomeUnknown {
            raw,
            video_media_id,
            cover_media_id,
            message,
        } => {
            assert!(raw.is_some());
            assert!(message.contains("不要自动重试"), "{message}");
            assert_eq!(video_media_id.as_deref(), Some("old-video"));
            assert_eq!(cover_media_id, None);
        }
        other => panic!("expected OutcomeUnknown, got {other:?}"),
    }
    assert!(payload_files(&env).is_empty());

    // dry_run on exit 0 → DryRun summary.
    let scenario = json!({"exit_code": 0, "stdout": json!({"status": "dry_run", "summary": "would publish 1 video"}).to_string()});
    let (env, attempt) = run_bridge(scenario, 10, |_| {}).await;
    match attempt {
        PublishAttempt::DryRun { summary } => assert_eq!(summary, "would publish 1 video"),
        other => panic!("expected DryRun, got {other:?}"),
    }
    assert!(payload_files(&env).is_empty());
}

#[tokio::test]
async fn non_zero_exit_edge_cases_follow_the_agreed_protocol() {
    // error code TIMEOUT on a non-zero exit → OutcomeUnknown (never Failed).
    let scenario = json!({
        "exit_code": 1,
        "stdout": json!({"status": "failed", "error": {"code": "E_TIMEOUT", "message": "request timed out"}, "video_media_id": "v-after" }).to_string()
    });
    let (env, attempt) = run_bridge(scenario, 10, |input| {
        input.video_media_id = Some("old-video".to_string());
        input.cover_media_id = Some("old-cover".to_string());
    })
    .await;
    match attempt {
        PublishAttempt::OutcomeUnknown {
            raw,
            video_media_id,
            cover_media_id,
            message,
        } => {
            assert!(raw.unwrap()["error"]["code"] == "E_TIMEOUT");
            assert!(
                message.contains("timed out")
                    || message.contains("E_TIMEOUT")
                    || message.contains("未知"),
                "{message}"
            );
            assert_eq!(video_media_id.as_deref(), Some("v-after"));
            assert_eq!(cover_media_id.as_deref(), Some("old-cover"));
        }
        other => panic!("expected OutcomeUnknown, got {other:?}"),
    }
    assert!(payload_files(&env).is_empty());

    // Explicit submitted/published with a non-zero exit → OutcomeUnknown to
    // avoid duplicate writes on retry.
    let scenario = json!({
        "exit_code": 3,
        "stdout": json!({"status": "submitted", "remote_id": "r-maybe", "url": "https://platform.example.test/p/maybe", "video_media_id": "mv"}).to_string()
    });
    let (env, attempt) = run_bridge(scenario, 10, |input| {
        input.video_media_id = Some("old-video".to_string());
        input.cover_media_id = Some("old-cover".to_string());
    })
    .await;
    match attempt {
        PublishAttempt::OutcomeUnknown {
            raw,
            video_media_id,
            cover_media_id,
            message,
        } => {
            let raw = raw.unwrap();
            assert_eq!(raw["status"], "submitted");
            assert_eq!(raw["remote_id"], "r-maybe");
            assert!(message.contains("非零退出码"), "{message}");
            assert_eq!(video_media_id.as_deref(), Some("mv"));
            assert_eq!(cover_media_id.as_deref(), Some("old-cover"));
        }
        other => panic!("expected OutcomeUnknown, got {other:?}"),
    }
    assert!(payload_files(&env).is_empty());

    // Non-zero exit with a dry_run status → Failed (not a successful dry run).
    let scenario = json!({"exit_code": 2, "stdout": json!({"status": "dry_run", "summary": "preview failed"}).to_string()});
    let (env, attempt) = run_bridge(scenario, 10, |_| {}).await;
    match attempt {
        PublishAttempt::Failed { message, raw, .. } => {
            assert!(message.contains("dry_run"), "{message}");
            assert_eq!(raw.unwrap()["status"], "dry_run");
        }
        other => panic!("expected Failed, got {other:?}"),
    }
    assert!(payload_files(&env).is_empty());

    // Missing status, non-zero exit, error code containing UNKNOWN → OutcomeUnknown.
    let scenario = json!({
        "exit_code": 1,
        "stdout": json!({"error_code": "WRITE_OUTCOME_UNKNOWN", "message": "lost reply"}).to_string()
    });
    let (env, attempt) = run_bridge(scenario, 10, |_| {}).await;
    match attempt {
        PublishAttempt::OutcomeUnknown { raw, .. } => {
            assert_eq!(raw.unwrap()["error_code"], "WRITE_OUTCOME_UNKNOWN");
        }
        other => panic!("expected OutcomeUnknown, got {other:?}"),
    }
    assert!(payload_files(&env).is_empty());

    // Missing status, non-zero exit, ordinary message → Failed.
    let scenario = json!({"exit_code": 1, "stdout": json!({"message": "invalid input for bridge"}).to_string()});
    let (env, attempt) = run_bridge(scenario, 10, |_| {}).await;
    match attempt {
        PublishAttempt::Failed { message, raw, .. } => {
            assert!(message.contains("invalid input for bridge"), "{message}");
            assert!(raw.is_some());
        }
        other => panic!("expected Failed, got {other:?}"),
    }
    assert!(payload_files(&env).is_empty());
}

#[tokio::test]
async fn timeout_is_outcome_unknown_and_payload_is_cleaned() {
    let scenario = json!({
        "delay_ms": 6000,
        "stdout": json!({"status": "submitted", "remote_id": "too-late"}).to_string()
    });
    let started = Instant::now();
    let (env, attempt) = run_bridge(scenario, 2, |input| {
        input.video_media_id = Some("old-video".to_string());
        input.cover_media_id = Some("old-cover".to_string());
    })
    .await;
    let elapsed = started.elapsed();
    assert!(
        elapsed < Duration::from_secs(6),
        "timeout must fire before the mock prints, took {elapsed:?}"
    );
    match attempt {
        PublishAttempt::OutcomeUnknown {
            message,
            raw,
            video_media_id,
            cover_media_id,
        } => {
            assert!(raw.is_none());
            assert!(message.contains("超时"), "{message}");
            assert!(message.contains("不要自动重试"), "{message}");
            assert_eq!(video_media_id.as_deref(), Some("old-video"));
            assert_eq!(cover_media_id.as_deref(), Some("old-cover"));
        }
        other => panic!("expected OutcomeUnknown, got {other:?}"),
    }
    let entry = invoke_entry(&env);
    assert_eq!(
        entry["payload_exists"], true,
        "the mock read the payload before sleeping"
    );
    let payload_path = PathBuf::from(entry["payload_path"].as_str().unwrap());
    assert!(
        !payload_path.exists(),
        "payload must be removed when the command times out"
    );
    assert!(payload_files(&env).is_empty());
}

#[tokio::test]
async fn spawn_failure_is_failed_and_cleans_payload() {
    let env = setup(json!({}));
    let missing = env._dir.path().join("no-such-external-publisher.exe");
    let config = ExternalPublisherConfig {
        enabled: true,
        program: Some(missing.to_string_lossy().to_string()),
        args: vec!["{payload_file}".to_string()],
        timeout_secs: 10,
        accounts: Vec::new(),
    };
    let publisher = ExternalPublisher::new(&config).unwrap();
    let input = PublishInput {
        video: env.video.clone(),
        cover: None,
        title: "t".into(),
        description: "d".into(),
        tags: vec![],
        visibility: Visibility::Public,
        video_media_id: Some("old-video".to_string()),
        cover_media_id: Some("old-cover".to_string()),
    };
    let context = PublishContext {
        publication_id: "pub-spawn",
        project_id: "proj-spawn",
        workspace_root: &env.workspace,
    };
    match publisher.publish(&input, &context).await {
        PublishAttempt::Failed {
            message,
            raw,
            video_media_id,
            cover_media_id,
        } => {
            assert!(message.contains("无法启动外部发布器"), "{message}");
            assert!(raw.is_none());
            assert_eq!(video_media_id.as_deref(), Some("old-video"));
            assert_eq!(cover_media_id.as_deref(), Some("old-cover"));
        }
        other => panic!("expected Failed, got {other:?}"),
    }
    assert!(
        payload_files(&env).is_empty(),
        "payload must be removed when spawn fails"
    );
    assert!(!env
        .workspace
        .join("data")
        .join("tmp")
        .join("publish-missing")
        .exists());
}

#[test]
fn configuration_errors_are_capability_errors_with_hints() {
    let disabled = ExternalPublisherConfig {
        enabled: false,
        program: Some("anything".into()),
        args: vec![],
        timeout_secs: 10,
        accounts: Vec::new(),
    };
    match ExternalPublisher::new(&disabled) {
        Err(FrameError::Capability(message)) => {
            assert!(message.contains("enabled = true"), "{message}");
            assert!(message.contains("{payload_file}"), "{message}");
        }
        other => panic!("expected Capability, got {other:?}"),
    }

    let no_program = ExternalPublisherConfig {
        enabled: true,
        program: None,
        args: vec![],
        timeout_secs: 10,
        accounts: Vec::new(),
    };
    match ExternalPublisher::new(&no_program) {
        Err(FrameError::Capability(message)) => {
            assert!(message.contains("program"), "{message}");
            assert!(message.contains("{payload_file}"), "{message}");
        }
        other => panic!("expected Capability, got {other:?}"),
    }

    let blank_program = ExternalPublisherConfig {
        enabled: true,
        program: Some("   ".into()),
        args: vec![],
        timeout_secs: 10,
        accounts: Vec::new(),
    };
    assert!(matches!(
        ExternalPublisher::new(&blank_program),
        Err(FrameError::Capability(_))
    ));

    let ok = ExternalPublisherConfig {
        enabled: true,
        program: Some("my-bridge".into()),
        args: vec!["{payload_file}".into()],
        timeout_secs: 10,
        accounts: Vec::new(),
    };
    assert!(ExternalPublisher::new(&ok).is_ok());
}

#[test]
fn absolute_workspace_and_input_paths_are_preserved() {
    let env = setup(json!({}));
    let context = PublishContext {
        publication_id: "p",
        project_id: "q",
        workspace_root: &env.workspace,
    };
    assert!(Path::new(context.workspace_root).is_absolute());
    assert!(env.video.is_absolute());
    assert!(env.cover.is_absolute());
}

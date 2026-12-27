//! User-configured external publishing bridge.
//!
//! The bridge is an arbitrary local program configured by the user (for
//! example a wrapper around their own compliant publisher, an old CLI, or a
//! hand-off script). This module never builds in any private/unsigned Douyin
//! publishing API. The program is executed directly with substituted argv
//! placeholders; no shell is involved.

use crate::process::run_command;
use crate::publish::{PublishAttempt, PublishContext, PublishInput};
use frameflow_core::config::ExternalPublisherConfig;
use frameflow_core::error::{FrameError, Result};
use frameflow_core::util::tail;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::Duration;
use uuid::Uuid;

const DEFAULT_TIMEOUT_SECS: u64 = 600;

/// Client for the user's external publishing program.
#[derive(Debug, Clone)]
pub struct ExternalPublisher {
    program: String,
    args: Vec<String>,
    timeout: Duration,
    timeout_secs: u64,
}

impl ExternalPublisher {
    /// Validate the bridge configuration. A disabled bridge or a missing
    /// program yields `FrameError::Capability` explaining how to configure it.
    pub fn new(config: &ExternalPublisherConfig) -> Result<Self> {
        if !config.enabled {
            return Err(FrameError::Capability(
                "外部发布器未启用。请在配置中设置 [publishers.external] enabled = true，并配置 program 与 args（可用占位符：{payload_file} {video} {cover} {title} {description} {tag} {tags} {visibility} {workspace} {publication_id} {project_id}）。".into(),
            ));
        }
        let program = config
            .program
            .as_deref()
            .map(str::trim)
            .filter(|program| !program.is_empty())
            .ok_or_else(|| {
                FrameError::Capability(
                    "未配置外部发布器程序。请在配置中设置 [publishers.external] program = \"<可执行文件或命令>\"（例如你自有的合规发布器），并按需在 args 中使用 {payload_file}、{video}、{title} 等占位符。".into(),
                )
            })?
            .to_string();
        // A zero timeout comes from `ExternalPublisherConfig::default()` when a
        // partial config section omits the field; treat it as "use the default"
        // rather than timing out immediately.
        let timeout_secs = if config.timeout_secs == 0 {
            DEFAULT_TIMEOUT_SECS
        } else {
            config.timeout_secs
        };
        Ok(Self {
            program,
            args: config.args.clone(),
            timeout: Duration::from_secs(timeout_secs),
            timeout_secs,
        })
    }

    /// Run the configured bridge once for one publication attempt.
    ///
    /// The full request JSON is written to
    /// `<workspace_root>/data/tmp/publish-<uuid>.json` and removed when the
    /// command finishes (including on timeout). The timeout outcome is always
    /// `OutcomeUnknown` because the external program has already been invoked.
    pub async fn publish(
        &self,
        input: &PublishInput,
        context: &PublishContext<'_>,
    ) -> PublishAttempt {
        let video_path = absolute_path(&input.video).to_string_lossy().to_string();
        let cover_path = input
            .cover
            .as_ref()
            .map(|cover| absolute_path(cover).to_string_lossy().to_string());

        let payload = json!({
            "publication_id": context.publication_id,
            "project_id": context.project_id,
            "platform": "command",
            "title": &input.title,
            "description": &input.description,
            "tags": &input.tags,
            "visibility": input.visibility.as_str(),
            "video_path": &video_path,
            "cover_path": &cover_path,
            "video_media_id": &input.video_media_id,
            "cover_media_id": &input.cover_media_id,
        });
        let payload_bytes = match serde_json::to_vec_pretty(&payload) {
            Ok(mut bytes) => {
                bytes.push(b'\n');
                bytes
            }
            Err(err) => {
                return PublishAttempt::Failed {
                    message: format!("无法序列化外部发布器请求 JSON：{err}"),
                    raw: None,
                    video_media_id: input.video_media_id.clone(),
                    cover_media_id: input.cover_media_id.clone(),
                }
            }
        };

        let directory = context.workspace_root.join("data").join("tmp");
        let payload_path = directory.join(format!("publish-{}.json", Uuid::new_v4().simple()));
        if let Err(err) = std::fs::create_dir_all(&directory) {
            return PublishAttempt::Failed {
                message: format!("无法创建外部发布器临时目录 {}：{err}", directory.display()),
                raw: None,
                video_media_id: input.video_media_id.clone(),
                cover_media_id: input.cover_media_id.clone(),
            };
        }
        // Removes the payload file on every return path (and on unwind).
        let _guard = PayloadGuard(payload_path.clone());
        if let Err(err) = std::fs::write(&payload_path, &payload_bytes) {
            return PublishAttempt::Failed {
                message: format!(
                    "无法写入外部发布器请求 JSON {}：{err}",
                    payload_path.display()
                ),
                raw: None,
                video_media_id: input.video_media_id.clone(),
                cover_media_id: input.cover_media_id.clone(),
            };
        }

        let payload_file = payload_path.to_string_lossy().to_string();
        let values: [(&str, String); 11] = [
            ("payload_file", payload_file),
            ("video", video_path),
            ("cover", cover_path.clone().unwrap_or_default()),
            ("title", input.title.clone()),
            ("description", input.description.clone()),
            ("tag", input.tags.first().cloned().unwrap_or_default()),
            ("tags", input.tags.join(",")),
            ("visibility", input.visibility.as_str().to_string()),
            (
                "workspace",
                context.workspace_root.to_string_lossy().to_string(),
            ),
            ("publication_id", context.publication_id.to_string()),
            ("project_id", context.project_id.to_string()),
        ];

        // Single-pass substitution: values that happen to contain "{video}" or
        // another token are inserted literally, never re-expanded.
        let program = substitute_placeholders(&self.program, &values);
        let args: Vec<String> = self
            .args
            .iter()
            .map(|arg| substitute_placeholders(arg, &values))
            .collect();

        let output = match run_command(&program, &args, None, self.timeout).await {
            Ok(output) => output,
            Err(err) => {
                return PublishAttempt::Failed {
                    message: format!(
                        "无法启动外部发布器 `{program}`：{err}。请检查 publishers.external.program 与 args 配置。"
                    ),
                    raw: None,
                    video_media_id: input.video_media_id.clone(),
                    cover_media_id: input.cover_media_id.clone(),
                }
            }
        };
        if output.timed_out {
            return PublishAttempt::OutcomeUnknown {
                message: format!(
                    "外部发布器执行超时（{} 秒）：写请求已发出，无法确认是否已提交；请先到平台核对，不要自动重试写入。",
                    self.timeout_secs
                ),
                raw: None,
                video_media_id: input.video_media_id.clone(),
                cover_media_id: input.cover_media_id.clone(),
            };
        }

        let attempt = classify_bridge_output(
            &output,
            input.video_media_id.clone(),
            input.cover_media_id.clone(),
        );
        // Explicitly drop before returning so the payload is gone by the time
        // the caller observes the result.
        drop(_guard);
        attempt
    }
}

struct PayloadGuard(PathBuf);

impl Drop for PayloadGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn absolute_path(path: &Path) -> PathBuf {
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf())
    }
}

/// Replace `{name}` tokens in one pass. Unknown tokens are left untouched.
fn substitute_placeholders(template: &str, values: &[(&str, String)]) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        if let Some(close) = after.find('}') {
            let key = &after[..close];
            if let Some((_, value)) = values.iter().find(|(name, _)| *name == key) {
                out.push_str(value);
                rest = &after[close + 1..];
                continue;
            }
        }
        // Not a known placeholder: keep the `{` literally and continue scanning
        // after it so a later valid placeholder is still substituted.
        out.push('{');
        rest = after;
    }
    out.push_str(rest);
    out
}

// -------------------------------------------------------------------------
// external bridge output protocol
// -------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum KnownStatus {
    Submitted,
    Failed,
    NeedsAuth,
    Unknown,
    DryRun,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StatusField {
    Missing,
    Known(KnownStatus),
    Invalid,
}

fn parse_status(value: &Value) -> StatusField {
    match value.get("status") {
        None | Some(Value::Null) => StatusField::Missing,
        Some(Value::String(text)) => match text.trim().to_ascii_lowercase().as_str() {
            "submitted" | "published" => StatusField::Known(KnownStatus::Submitted),
            "failed" => StatusField::Known(KnownStatus::Failed),
            "needs_auth" => StatusField::Known(KnownStatus::NeedsAuth),
            "unknown" => StatusField::Known(KnownStatus::Unknown),
            "dry_run" => StatusField::Known(KnownStatus::DryRun),
            _ => StatusField::Invalid,
        },
        Some(_) => StatusField::Invalid,
    }
}

fn last_json_object(text: &str) -> Option<Value> {
    let mut last = None;
    let bytes = text.as_bytes();
    let mut index = 0usize;
    while index < bytes.len() {
        if bytes[index] == b'{' {
            let mut stream =
                serde_json::Deserializer::from_str(&text[index..]).into_iter::<Value>();
            if let Some(Ok(value)) = stream.next() {
                let consumed = stream.byte_offset();
                if value.is_object() {
                    last = Some(value);
                }
                index += consumed.max(1);
                continue;
            }
        }
        index += 1;
    }
    last
}

fn bridge_scalar(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => {
            let trimmed = text.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            }
        }
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

fn bridge_id(value: &Value, keys: &[&str]) -> Option<String> {
    keys.iter()
        .find_map(|key| value.get(*key).and_then(bridge_scalar))
}

/// A root `code` that is not a success code (0/"0"/"ok"/"success").
fn root_code_signal(value: &Value) -> Option<String> {
    match value.get("code") {
        Some(Value::String(text)) => {
            let trimmed = text.trim();
            if trimmed.is_empty()
                || matches!(
                    trimmed.to_ascii_lowercase().as_str(),
                    "0" | "ok" | "success" | "succeeded"
                )
            {
                None
            } else {
                Some(trimmed.to_string())
            }
        }
        Some(Value::Number(number)) => {
            if number.as_f64() == Some(0.0) {
                None
            } else {
                Some(number.to_string())
            }
        }
        _ => None,
    }
}

fn error_present(value: &Value) -> bool {
    match value.get("error") {
        None | Some(Value::Null) | Some(Value::Bool(false)) => {}
        Some(Value::String(text)) if text.trim().is_empty() => {}
        Some(Value::Object(map)) if map.is_empty() => {}
        Some(Value::Array(items)) if items.is_empty() => {}
        Some(_) => return true,
    }
    if let Some(text) = value.get("error_code").and_then(Value::as_str) {
        if !text.trim().is_empty() {
            return true;
        }
    }
    if value.get("ok").and_then(Value::as_bool) == Some(false) {
        return true;
    }
    root_code_signal(value).is_some()
}

/// Human-readable error detail from `error`, `message`, and error-code fields.
fn bridge_error_text(value: &Value) -> String {
    let mut parts: Vec<String> = Vec::new();
    let mut push = |text: &str| {
        let trimmed = text.trim();
        if !trimmed.is_empty() && !parts.iter().any(|existing| existing == trimmed) {
            parts.push(trimmed.to_string());
        }
    };
    match value.get("error") {
        Some(Value::String(text)) => push(text),
        Some(Value::Object(error)) => {
            for key in [
                "code",
                "error_code",
                "type",
                "message",
                "msg",
                "detail",
                "details",
            ] {
                if let Some(field) = error.get(key) {
                    match field {
                        Value::Null => {}
                        Value::String(text) => push(text),
                        other => push(&other.to_string()),
                    }
                }
            }
        }
        Some(other) if !other.is_null() && *other != Value::Bool(false) => push(&other.to_string()),
        _ => {}
    }
    for key in ["error_code", "message", "msg", "detail"] {
        if let Some(Value::String(text)) = value.get(key) {
            push(text);
        }
    }
    if let Some(signal) = root_code_signal(value) {
        push(&signal);
    }
    parts.join(" | ")
}

/// Signal used for the UNKNOWN/TIMEOUT classification: error text, error
/// codes, and the root code (not unrelated success payload fields).
fn bridge_error_signal(value: &Value) -> String {
    let mut parts: Vec<String> = Vec::new();
    let mut push = |text: &str| {
        let trimmed = text.trim();
        if !trimmed.is_empty() && !parts.iter().any(|existing| existing == trimmed) {
            parts.push(trimmed.to_string());
        }
    };
    match value.get("error") {
        Some(Value::String(text)) => push(text),
        Some(Value::Object(error)) => {
            for key in [
                "code",
                "error_code",
                "type",
                "message",
                "msg",
                "detail",
                "details",
            ] {
                if let Some(field) = error.get(key) {
                    if let Some(text) = field.as_str() {
                        push(text);
                    } else if !field.is_null() {
                        push(&field.to_string());
                    }
                }
            }
        }
        Some(other) if !other.is_null() => push(&other.to_string()),
        _ => {}
    }
    for key in ["error_code", "message", "msg"] {
        if let Some(Value::String(text)) = value.get(key) {
            push(text);
        }
    }
    if let Some(signal) = root_code_signal(value) {
        push(&signal);
    }
    parts.join(" | ")
}

fn unknown_marker(text: &str) -> bool {
    let upper = text.to_uppercase();
    const MARKERS: [&str; 4] = ["UNKNOWN", "TIMEOUT", "TIMEDOUT", "TIMED_OUT"];
    MARKERS.iter().any(|marker| upper.contains(marker))
}

fn failure_message(value: &Value, output: &crate::process::CommandOutput) -> String {
    let detail = bridge_error_text(value);
    if !detail.is_empty() {
        return format!("外部发布器报告失败：{detail}");
    }
    let diagnostic = tail(output.stderr.trim(), 1200);
    let fallback = if diagnostic.is_empty() {
        tail(output.stdout.trim(), 1200).to_string()
    } else {
        diagnostic.to_string()
    };
    if fallback.is_empty() {
        format!(
            "外部发布器执行失败（退出码 {}，未提供错误说明）。",
            output
                .code
                .map(|code| code.to_string())
                .unwrap_or_else(|| "未知".into())
        )
    } else {
        format!(
            "外部发布器执行失败（退出码 {}）：{fallback}",
            output
                .code
                .map(|code| code.to_string())
                .unwrap_or_else(|| "未知".into())
        )
    }
}

fn success_message_prefix(value: &Value) -> String {
    let detail = bridge_error_text(value);
    if detail.is_empty() {
        String::new()
    } else {
        format!("（{detail}）")
    }
}

fn classify_bridge_output(
    output: &crate::process::CommandOutput,
    input_video_id: Option<String>,
    input_cover_id: Option<String>,
) -> PublishAttempt {
    let exit_success = output.success;

    let Some(value) = last_json_object(&output.stdout) else {
        if exit_success {
            // Non-JSON stdout with exit 0 is treated as a successful submission
            // with no structured receipt (per the bridge protocol).
            return PublishAttempt::Submitted {
                remote_id: None,
                url: None,
                raw: json!({ "stdout": output.stdout }),
                video_media_id: input_video_id,
                cover_media_id: input_cover_id,
            };
        }
        let raw = json!({
            "stdout": output.stdout,
            "stderr": output.stderr,
            "exit_code": output.code,
        });
        let detail = tail(output.stderr.trim(), 1200);
        let message = if detail.is_empty() {
            format!(
                "外部发布器执行失败（退出码 {}），stdout 不是可解析的 JSON。",
                output
                    .code
                    .map(|code| code.to_string())
                    .unwrap_or_else(|| "未知".into())
            )
        } else {
            format!(
                "外部发布器执行失败（退出码 {}）：{detail}",
                output
                    .code
                    .map(|code| code.to_string())
                    .unwrap_or_else(|| "未知".into())
            )
        };
        return PublishAttempt::Failed {
            message,
            raw: Some(raw),
            video_media_id: input_video_id,
            cover_media_id: input_cover_id,
        };
    };

    // Output IDs override the incoming IDs; incoming IDs are kept by default.
    let video_media_id = bridge_id(&value, &["video_media_id", "media_id"]).or(input_video_id);
    let cover_media_id = bridge_id(&value, &["cover_media_id"]).or(input_cover_id);
    let remote_id = bridge_id(&value, &["remote_id", "id"]);
    let url = bridge_id(&value, &["url"]);

    let status = parse_status(&value);
    let signal = bridge_error_signal(&value);
    let marker = unknown_marker(&signal);

    if !exit_success {
        // Non-zero exit: the exit code is authoritative unless the JSON gives
        // a more specific safe classification.
        return match status {
            StatusField::Known(KnownStatus::NeedsAuth) => {
                let detail = bridge_error_text(&value);
                PublishAttempt::NeedsAuth {
                    message: if detail.is_empty() {
                        "外部发布器需要授权或登录（needs_auth）；请完成授权后重试，未确认写入。".to_string()
                    } else {
                        format!("外部发布器需要授权或登录（needs_auth）：{detail}")
                    },
                }
            }
            _ if marker || status == StatusField::Known(KnownStatus::Unknown) => {
                let detail = bridge_error_text(&value);
                PublishAttempt::OutcomeUnknown {
                    message: format!(
                        "外部发布器执行失败且无法确认是否已提交（{}）；请先到平台核对，不要自动重试写入。",
                        if detail.is_empty() {
                            "错误码指示结果未知/超时".to_string()
                        } else {
                            detail
                        }
                    ),
                    raw: Some(value),
                    video_media_id,
                    cover_media_id,
                }
            }
            StatusField::Known(KnownStatus::Submitted) => PublishAttempt::OutcomeUnknown {
                message: "外部发布器声明 submitted/published，但进程以非零退出码结束；写请求可能已送达平台，无法确认结果。请先到平台核对，不要自动重试写入。".to_string(),
                raw: Some(value),
                video_media_id,
                cover_media_id,
            },
            StatusField::Known(KnownStatus::DryRun) => PublishAttempt::Failed {
                message: format!(
                    "外部发布器以非零退出码结束，dry_run 预演未成功：{}",
                    bridge_error_text(&value)
                ),
                raw: Some(value),
                video_media_id,
                cover_media_id,
            },
            _ => PublishAttempt::Failed {
                message: failure_message(&value, output),
                raw: Some(value),
                video_media_id,
                cover_media_id,
            },
        };
    }

    // Exit 0: an explicit valid status is authoritative.
    match status {
        StatusField::Known(KnownStatus::Submitted) => PublishAttempt::Submitted {
            remote_id,
            url,
            raw: value,
            video_media_id,
            cover_media_id,
        },
        StatusField::Known(KnownStatus::Failed) => PublishAttempt::Failed {
            message: failure_message(&value, output),
            raw: Some(value),
            video_media_id,
            cover_media_id,
        },
        StatusField::Known(KnownStatus::NeedsAuth) => {
            let detail = bridge_error_text(&value);
            PublishAttempt::NeedsAuth {
                message: if detail.is_empty() {
                    "外部发布器需要授权或登录（needs_auth）；请完成授权后重试。".to_string()
                } else {
                    format!("外部发布器需要授权或登录（needs_auth）：{detail}")
                },
            }
        }
        StatusField::Known(KnownStatus::Unknown) => PublishAttempt::OutcomeUnknown {
            message: format!(
                "外部发布器报告写入结果未知（status=unknown）{}；请先到平台核对，不要自动重试写入。",
                success_message_prefix(&value)
            ),
            raw: Some(value),
            video_media_id,
            cover_media_id,
        },
        StatusField::Known(KnownStatus::DryRun) => {
            let summary = value
                .get("summary")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|text| !text.is_empty())
                .map(str::to_string)
                .or_else(|| {
                    let detail = bridge_error_text(&value);
                    if detail.is_empty() {
                        None
                    } else {
                        Some(detail)
                    }
                })
                .unwrap_or_else(|| "外部发布器预演完成（dry_run，未执行写入）。".to_string());
            PublishAttempt::DryRun { summary }
        }
        StatusField::Invalid => {
            let raw_status = value.get("status").cloned().unwrap_or(Value::Null);
            PublishAttempt::Failed {
                message: format!(
                    "外部发布器返回了无法识别的 status：{}。已按失败处理，未确认任何写入。",
                    tail(&raw_status.to_string(), 200)
                ),
                raw: Some(value),
                video_media_id,
                cover_media_id,
            }
        }
        StatusField::Missing => {
            if error_present(&value) {
                if marker {
                    PublishAttempt::OutcomeUnknown {
                        message: format!(
                            "外部发布器报告错误且结果可能未知（{}）；请先到平台核对，不要自动重试写入。",
                            bridge_error_text(&value)
                        ),
                        raw: Some(value),
                        video_media_id,
                        cover_media_id,
                    }
                } else {
                    PublishAttempt::Failed {
                        message: failure_message(&value, output),
                        raw: Some(value),
                        video_media_id,
                        cover_media_id,
                    }
                }
            } else {
                // Exit 0, no status and no error: treat as a submitted receipt.
                PublishAttempt::Submitted {
                    remote_id,
                    url,
                    raw: value,
                    video_media_id,
                    cover_media_id,
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholder_substitution_is_single_pass() {
        let values = vec![
            ("video", "C:\\videos\\a.mp4".to_string()),
            ("cover", String::new()),
            ("title", "标题含 {video} 与 {unknown}".to_string()),
            ("tag", "first".to_string()),
            ("tags", "first,second".to_string()),
        ];
        let out = substitute_placeholders(
            "{title}|{video}|{cover}|{tag}|{tags}|{unknown}|{video}",
            &values,
        );
        assert_eq!(
            out,
            "标题含 {video} 与 {unknown}|C:\\videos\\a.mp4||first|first,second|{unknown}|C:\\videos\\a.mp4"
        );
    }

    #[test]
    fn parses_last_json_object_among_logs() {
        let text = "log line\n{\"status\":\"submitted\",\"remote_id\":\"a\"}\ntrailing {\"status\":\"failed\"}\n";
        let value = last_json_object(text).unwrap();
        assert_eq!(value["status"], "failed");
        assert!(last_json_object("plain stdout").is_none());
    }

    #[test]
    fn status_parsing() {
        assert_eq!(
            parse_status(&json!({"status": "published"})),
            StatusField::Known(KnownStatus::Submitted)
        );
        assert_eq!(
            parse_status(&json!({"status": "NEEDS_AUTH"})),
            StatusField::Known(KnownStatus::NeedsAuth)
        );
        assert_eq!(parse_status(&json!({})), StatusField::Missing);
        assert_eq!(parse_status(&json!({"status": null})), StatusField::Missing);
        assert_eq!(
            parse_status(&json!({"status": "weird"})),
            StatusField::Invalid
        );
        assert_eq!(parse_status(&json!({"status": 3})), StatusField::Invalid);
    }
}

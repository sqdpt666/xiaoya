//! Adapter for the official Douyin OpenAPI command line tool (`douyin-open-cli`).
//!
//! Only the CLI is invoked: no private/reverse-engineered API and no login
//! token files are read or written here. Capability detection is based on the
//! `Available Commands:` section of `video --help` plus confirmation from the
//! leaf help, never on the exit code of `--help` alone: current releases exit 0
//! for unknown leaf names and silently print the parent help.

use crate::process::{find_executable, run_command, CommandOutput};
use crate::publish::{PublishAttempt, PublishInput};
use frameflow_core::config::DouyinConfig;
use frameflow_core::error::{FrameError, Result};
use frameflow_core::validation::build_douyin_caption;
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use std::time::Duration;
use uuid::Uuid;

const INSTALL_HINT: &str = "请安装官方 douyin-open-cli（Windows 默认位于 %LOCALAPPDATA%\\douyin-open-cli\\bin\\douyin-open-cli.exe），在配置 publishers.douyin.program 中指定程序路径，或设置环境变量 FRAMEFLOW_DOUYIN_CLI。若当前官方 CLI 已移除发布命令，请更新到声明支持 video publish 的版本，或改用外部发布器（external publisher，publishers.external）。";

/// Result of probing the installed CLI. Capabilities only mean "the CLI
/// declares and confirms these commands"; they do not prove that the account
/// is authorized to publish.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct DouyinCapabilities {
    pub available: bool,
    pub program: String,
    pub version: Option<String>,
    /// Subcommands declared under `video` in `video --help`.
    pub commands: Vec<String>,
    pub publish: bool,
    pub upload_image: bool,
    pub detail: String,
}

/// Local authorization state reported by `auth status`. No tokens are stored
/// in this struct; `raw` is the full (already redacted by the CLI) JSON reply.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct DouyinAuthState {
    pub logged_in: bool,
    pub credential_status: String,
    pub expires_at: Option<String>,
    pub open_id: Option<String>,
    pub reauthorization_required: bool,
    pub raw: Value,
}

/// Client for one resolved `douyin-open-cli` program.
#[derive(Debug, Clone)]
pub struct DouyinClient {
    program: String,
    prefix_args: Vec<String>,
    timeout: Duration,
    timeout_secs: u64,
}

impl DouyinClient {
    /// Resolve the CLI program and build a client.
    ///
    /// Resolution order: `config.program`, the `FRAMEFLOW_DOUYIN_CLI`
    /// environment variable, `%LOCALAPPDATA%\douyin-open-cli\bin\douyin-open-cli.exe`,
    /// then `douyin-open-cli` on `PATH`. A disabled configuration or a program
    /// that cannot be found yields `FrameError::Capability` with install hints.
    pub fn new(config: &DouyinConfig) -> Result<Self> {
        if !config.enabled {
            return Err(FrameError::Capability(format!(
                "抖音 CLI 未启用（publishers.douyin.enabled=false）。{INSTALL_HINT}"
            )));
        }
        let prefix_args = config.prefix_args.clone();
        let timeout_secs = config.timeout_secs;
        let timeout = Duration::from_secs(timeout_secs);

        let explicit = config
            .program
            .as_deref()
            .map(str::trim)
            .filter(|program| !program.is_empty());
        if let Some(program) = explicit {
            let resolved = resolve_program(program).ok_or_else(|| {
                FrameError::Capability(format!(
                    "找不到配置的抖音 CLI 程序 `{program}`（publishers.douyin.program）。{INSTALL_HINT}"
                ))
            })?;
            return Ok(Self {
                program: resolved.to_string_lossy().to_string(),
                prefix_args,
                timeout,
                timeout_secs,
            });
        }

        let from_env = std::env::var("FRAMEFLOW_DOUYIN_CLI")
            .ok()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty());
        if let Some(program) = from_env {
            let resolved = resolve_program(&program).ok_or_else(|| {
                FrameError::Capability(format!(
                    "环境变量 FRAMEFLOW_DOUYIN_CLI 指向的抖音 CLI 不存在或不可执行：`{program}`。{INSTALL_HINT}"
                ))
            })?;
            return Ok(Self {
                program: resolved.to_string_lossy().to_string(),
                prefix_args,
                timeout,
                timeout_secs,
            });
        }

        if let Some(local) = local_app_data_candidate() {
            if local.is_file() {
                return Ok(Self {
                    program: local.to_string_lossy().to_string(),
                    prefix_args,
                    timeout,
                    timeout_secs,
                });
            }
        }

        if let Some(found) = find_executable("douyin-open-cli") {
            return Ok(Self {
                program: found.to_string_lossy().to_string(),
                prefix_args,
                timeout,
                timeout_secs,
            });
        }

        Err(FrameError::Capability(format!(
            "找不到抖音 CLI（douyin-open-cli）。{INSTALL_HINT}"
        )))
    }

    /// The resolved program path or command name.
    pub fn program(&self) -> &str {
        &self.program
    }

    /// Probe version and help output. Failures and timeouts are reported as
    /// `Ok(DouyinCapabilities { available: false, .. })`, never as panics.
    pub async fn probe(&self) -> Result<DouyinCapabilities> {
        let mut problems: Vec<String> = Vec::new();

        // --- version -------------------------------------------------------
        let raw_version = self.run(&["--version"]).await;
        let (version, version_ok) = match &raw_version {
            Ok(out) if !out.timed_out => {
                let parsed = parse_version(&out.stdout, &out.stderr);
                if parsed.is_some() || (out.success && !out.stdout.trim().is_empty()) {
                    (parsed, true)
                } else {
                    problems.push(format!("`--version`：{}", out.diagnostic(&self.program)));
                    (parsed, false)
                }
            }
            Ok(out) => {
                problems.push(format!("`--version`：{}", out.diagnostic(&self.program)));
                (None, false)
            }
            Err(err) => {
                problems.push(format!("`--version`：{err}"));
                (None, false)
            }
        };

        // --- root help (diagnostic context) --------------------------------
        let raw_root_help = self.run(&["--help"]).await;
        let (root_commands, root_help_ok) = match &raw_root_help {
            Ok(out) if !out.timed_out => {
                let text = help_text(out);
                let commands = parse_available_commands(text);
                if help_looks_valid(text) {
                    (commands, true)
                } else {
                    problems.push(format!("`--help`：{}", out.diagnostic(&self.program)));
                    (commands, false)
                }
            }
            Ok(out) => {
                problems.push(format!("`--help`：{}", out.diagnostic(&self.program)));
                (Vec::new(), false)
            }
            Err(err) => {
                problems.push(format!("`--help`：{err}"));
                (Vec::new(), false)
            }
        };

        // --- video help: the only source of declared video subcommands ------
        let raw_video_help = self.run(&["video", "--help"]).await;
        let (video_commands, video_help_ok) = match &raw_video_help {
            Ok(out) if !out.timed_out => {
                let text = help_text(out);
                let commands = parse_available_commands(text);
                if help_looks_valid(text) {
                    (commands, true)
                } else {
                    problems.push(format!("`video --help`：{}", out.diagnostic(&self.program)));
                    (commands, false)
                }
            }
            Ok(out) => {
                problems.push(format!("`video --help`：{}", out.diagnostic(&self.program)));
                (Vec::new(), false)
            }
            Err(err) => {
                problems.push(format!("`video --help`：{err}"));
                (Vec::new(), false)
            }
        };

        let available = version_ok || root_help_ok || video_help_ok;
        let declared = |name: &str| video_commands.iter().any(|command| command == name);

        // Candidate leaves are confirmed by their own help: current CLIs print
        // the parent help for unknown leaves and still exit 0.
        let mut upload_confirmed = false;
        let mut publish_confirmed = false;
        let mut cover_confirmed = false;
        if available {
            if declared("upload") {
                match self.confirm_leaf("upload").await {
                    Ok(true) => upload_confirmed = true,
                    Ok(false) => problems.push(
                        "`video --help` 列出了 upload，但 `video upload --help` 未出现该叶子的独立 Usage，按未确认处理"
                            .to_string(),
                    ),
                    Err(detail) => problems.push(format!("`video upload --help` 未能确认：{detail}")),
                }
            }
            if declared("publish") {
                match self.confirm_leaf("publish").await {
                    Ok(true) => publish_confirmed = true,
                    Ok(false) => problems.push(
                        "`video --help` 列出了 publish，但 `video publish --help` 未出现该叶子的独立 Usage，按未确认处理"
                            .to_string(),
                    ),
                    Err(detail) => problems.push(format!("`video publish --help` 未能确认：{detail}")),
                }
            }
            if declared("upload-image") {
                match self.confirm_leaf("upload-image").await {
                    Ok(true) => cover_confirmed = true,
                    Ok(false) => problems.push(
                        "`video --help` 列出了 upload-image，但 `video upload-image --help` 未出现该叶子的独立 Usage，按未确认处理"
                            .to_string(),
                    ),
                    Err(detail) => problems.push(format!("`video upload-image --help` 未能确认：{detail}")),
                }
            }
        }

        let publish = upload_confirmed && publish_confirmed;
        let upload_image = cover_confirmed;

        let mut parts: Vec<String> = Vec::new();
        if !available {
            parts.push(format!("未能探测到可用的抖音 CLI。{INSTALL_HINT}"));
        }
        let version_text = version
            .as_ref()
            .map(|value| format!("，版本 {value}"))
            .unwrap_or_default();
        parts.push(format!("程序 {}{}", self.program, version_text));
        if !video_commands.is_empty() {
            parts.push(format!("video 子命令：{}", video_commands.join(", ")));
        }
        if !root_commands.is_empty() {
            parts.push(format!("根命令：{}", root_commands.join(", ")));
        }
        if publish {
            parts.push(format!(
                "CLI 声明并确认支持 video upload 与 video publish；自定义封面上传（video upload-image）：{}。",
                if upload_image {
                    "可用"
                } else {
                    "不可用（投稿将回退为 cover_tsp=1.0，无法保证自定义封面）"
                }
            ));
        } else if available {
            let mut missing: Vec<&str> = Vec::new();
            if !declared("upload") || !upload_confirmed {
                missing.push("video upload");
            }
            if !declared("publish") || !publish_confirmed {
                missing.push("video publish");
            }
            parts.push(format!(
                "当前 CLI 版本不支持视频发布：缺少或未确认 {}。能力判断来自 `video --help` 的 Available Commands 段及叶子帮助，不依据 `--help` 的退出码（新版本对未知子命令的 --help 会静默回退到父帮助并退出 0）。",
                missing.join("、")
            ));
            if !upload_image {
                parts.push("自定义封面：video upload-image 不可用或未确认".to_string());
            }
        }
        parts.extend(problems);

        Ok(DouyinCapabilities {
            available,
            program: self.program.clone(),
            version,
            commands: video_commands,
            publish,
            upload_image,
            detail: parts.join("；"),
        })
    }

    /// Query local authorization state via `auth status --output json`.
    pub async fn auth_state(&self) -> Result<DouyinAuthState> {
        let value = self
            .run_read_json(&["auth", "status", "--output", "json"], "查询抖音授权状态")
            .await?;
        let data: Value = match value.get("data") {
            Some(Value::Object(_)) => value["data"].clone(),
            Some(Value::String(text)) => serde_json::from_str::<Value>(text.trim())
                .ok()
                .filter(Value::is_object)
                .unwrap_or_else(|| value.clone()),
            _ => value.clone(),
        };
        let logged_in = data
            .get("logged_in")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let credential_status = data
            .get("credential_status")
            .and_then(Value::as_str)
            .unwrap_or("unknown")
            .to_string();
        let expires_at = data.get("expires_at").and_then(scalar_to_string);
        let open_id = data.get("open_id").and_then(scalar_to_string);
        let reauthorization_required = data
            .get("reauthorization_required")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        Ok(DouyinAuthState {
            logged_in,
            credential_status,
            expires_at,
            open_id,
            reauthorization_required,
            raw: value,
        })
    }

    /// Begin the QR-code login flow (`auth login --begin`). Never called
    /// implicitly by `publish`.
    pub async fn begin_login(&self) -> Result<Value> {
        self.run_read_json(&["auth", "login", "--begin"], "发起抖音扫码登录")
            .await
    }

    /// Start a fresh authorization. `force=true` is only used after explicit
    /// user confirmation to replace the CLI's single current login.
    pub async fn begin_login_with(&self, force: bool) -> Result<Value> {
        let mut args = vec!["auth", "login", "--begin"];
        if force {
            args.push("--force");
        }
        args.extend(["--output", "json"]);
        self.run_read_json(
            &args,
            if force {
                "请求切换抖音账号"
            } else {
                "发起抖音扫码登录"
            },
        )
        .await
    }

    /// Check a pending login once, without exposing backend error text or keys.
    /// AUTH_NO_PENDING is a normal idle state (e.g. the CLI already reused an
    /// existing valid authorization), not an error to display to the user.
    pub async fn poll_login(&self) -> Result<DouyinLoginPoll> {
        let output = self
            .run(&["auth", "login", "--complete", "--output", "json"])
            .await?;
        if output.timed_out {
            return Ok(DouyinLoginPoll {
                state: "pending".into(),
                authorized: false,
                message: "正在等待官方 CLI 确认扫码结果。".into(),
            });
        }
        let parsed =
            parse_douyin_response(&output.stdout).or_else(|| parse_douyin_response(&output.stderr));
        let Some(value) = parsed else {
            return Err(FrameError::External(
                "未能读取官方登录结果，请重新获取二维码或检查 CLI。".into(),
            ));
        };
        if value.get("ok").and_then(Value::as_bool) == Some(true) {
            let data = &value["data"];
            if data["logged_in"].as_bool() == Some(true) {
                return Ok(DouyinLoginPoll {
                    state: "authorized".into(),
                    authorized: true,
                    message: "已确认抖音授权。".into(),
                });
            }
            let state = match data["status"]
                .as_str()
                .unwrap_or("pending")
                .to_ascii_lowercase()
                .as_str()
            {
                "expired" => "expired",
                "denied" | "rejected" | "canceled" | "cancelled" => "denied",
                "scanned" | "confirmed" => "scanned",
                _ => "pending",
            };
            let message = match state {
                "expired" => "二维码已过期，请重新获取。",
                "denied" => "授权未通过，请重新获取二维码后再确认。",
                "scanned" => "已扫码，请在抖音 App 中确认授权。",
                _ => "请用抖音 App 扫描二维码并确认授权。",
            };
            return Ok(DouyinLoginPoll {
                state: state.into(),
                authorized: false,
                message: message.into(),
            });
        }
        let code = value
            .pointer("/error/code")
            .and_then(Value::as_str)
            .unwrap_or("");
        let state = match code {
            "AUTH_NO_PENDING" => "idle",
            "AUTH_EXPIRED" => "expired",
            "AUTH_DENIED" => "denied",
            _ => {
                return Err(FrameError::External(
                    "官方 CLI 返回了登录失败，请重新获取二维码或检查授权环境。".into(),
                ));
            }
        };
        let message = match state {
            "expired" => "二维码已过期，请重新获取。",
            "denied" => "授权未通过，请重新获取二维码后再确认。",
            _ => "暂无待确认的扫码授权。",
        };
        Ok(DouyinLoginPoll {
            state: state.into(),
            authorized: false,
            message: message.into(),
        })
    }

    /// Complete the QR-code login flow (`auth login --complete`).
    pub async fn complete_login(&self) -> Result<Value> {
        self.run_read_json(&["auth", "login", "--complete"], "完成抖音扫码登录")
            .await
    }

    /// List published videos. `count` is clamped to the CLI's documented
    /// 1..=30 range. Read-only.
    pub async fn list_videos(&self, count: u32) -> Result<Value> {
        let count = count.clamp(1, 30).to_string();
        self.run_read_json(&["video", "list", "--count", &count], "查询抖音作品列表")
            .await
    }

    /// List works the current user has favorited. Read-only and never part of
    /// publishing. Availability depends on the scopes granted to the CLI.
    pub async fn list_favorites(&self, count: u32) -> Result<Value> {
        let count = count.clamp(1, 30).to_string();
        self.run_read_json(
            &["user", "favorites", "--count", &count, "--output", "json"],
            "查询抖音收藏",
        )
        .await
    }

    /// Read the official text/ASR result for a work when the CLI exposes
    /// `video parse`. This can consume the user's own engagement-record scope;
    /// it is therefore not invoked implicitly by the data page.
    pub async fn video_text(&self, video_id: &str) -> Result<Value> {
        let video_id = video_id.trim();
        if video_id.is_empty()
            || video_id.len() > 32
            || !video_id.bytes().all(|b| b.is_ascii_digit())
        {
            return Err(FrameError::Validation(
                "官方视频文本读取需要纯数字的作品 ID。".into(),
            ));
        }
        self.run_read_json(
            &["video", "parse", "--video-id", video_id, "--output", "json"],
            "读取官方视频文本",
        )
        .await
    }

    /// Publish one video through the CLI's historical v1.0.5 contract.
    ///
    /// Safety rules:
    /// * no write is attempted when the CLI does not declare and confirm
    ///   `video upload` + `video publish`, or when the account is not logged in;
    /// * every write step is idempotent through the media IDs in `input` and
    ///   those IDs are returned in every failure/unknown variant that carries
    ///   them;
    /// * timeouts and indeterminate responses are `OutcomeUnknown`, never a
    ///   fabricated success, and are never retried automatically.
    pub async fn publish(&self, input: &PublishInput) -> PublishAttempt {
        let input_video_id = non_empty(input.video_media_id.as_deref());
        let input_cover_id = non_empty(input.cover_media_id.as_deref());

        let caps = match self.probe().await {
            Ok(caps) => caps,
            Err(err) => {
                return PublishAttempt::Failed {
                    message: format!("无法探测抖音 CLI：{err}"),
                    raw: None,
                    video_media_id: input_video_id,
                    cover_media_id: input_cover_id,
                }
            }
        };
        if !caps.publish {
            let message = if caps.available {
                format!(
                    "当前抖音 CLI 版本不支持 video publish（不能仅凭 --help 退出码判断：新版本对未知子命令的 --help 会回退父帮助并退出 0）。{}。请更新到声明支持 video upload / video publish 的版本，或配置外部发布器（external publisher，publishers.external）完成发布。",
                    caps.detail
                )
            } else {
                format!(
                    "抖音 CLI 当前不可用，无法发布：{}。请检查安装与 publishers.douyin.program / FRAMEFLOW_DOUYIN_CLI 配置；也可以改用外部发布器（external publisher，publishers.external）。",
                    caps.detail
                )
            };
            return PublishAttempt::Failed {
                message,
                raw: None,
                video_media_id: input_video_id,
                cover_media_id: input_cover_id,
            };
        }

        let auth = match self.auth_state().await {
            Ok(auth) => auth,
            Err(err) => {
                return PublishAttempt::Failed {
                    message: format!("无法确认抖音授权状态，未上传任何素材：{err}"),
                    raw: None,
                    video_media_id: input_video_id,
                    cover_media_id: input_cover_id,
                }
            }
        };
        if !auth.logged_in || auth.reauthorization_required {
            return PublishAttempt::NeedsAuth {
                message: format!(
                    "抖音授权不可用（logged_in={}，credential_status={}，reauthorization_required={}）；未上传任何素材。请先运行 `douyin-open-cli auth login --begin` 并用抖音扫码后运行 `auth login --complete` 完成授权再重试。",
                    auth.logged_in, auth.credential_status, auth.reauthorization_required
                ),
            };
        }

        let mut video_media_id = input_video_id.clone();
        let mut cover_media_id = input_cover_id.clone();

        // --- 1. upload the video (unless a previous attempt already gave an ID)
        if video_media_id.is_none() {
            let video_arg = absolute_path(&input.video).to_string_lossy().to_string();
            let output = match self
                .run(&["video", "upload", "--file", &video_arg, "--yes"])
                .await
            {
                Ok(output) => output,
                Err(err) => {
                    return PublishAttempt::Failed {
                        message: format!("无法启动抖音 CLI 上传视频，未上传素材：{err}"),
                        raw: None,
                        video_media_id,
                        cover_media_id,
                    }
                }
            };
            match classify_media_upload(&output, &["video_id"], "上传视频", &self.program) {
                MediaUpload::Uploaded { id, .. } => video_media_id = Some(id),
                MediaUpload::Failed { message, raw } => {
                    return PublishAttempt::Failed {
                        message,
                        raw,
                        video_media_id,
                        cover_media_id,
                    }
                }
                MediaUpload::Unknown { message, raw } => {
                    return PublishAttempt::OutcomeUnknown {
                        message,
                        raw,
                        video_media_id,
                        cover_media_id,
                    }
                }
            }
        }

        // --- 2. upload the cover when the CLI declares cover support ---------
        let mut notes: Vec<String> = Vec::new();
        if cover_media_id.is_none() {
            if let Some(cover) = &input.cover {
                if caps.upload_image {
                    let cover_arg = absolute_path(cover).to_string_lossy().to_string();
                    let output = match self
                        .run(&["video", "upload-image", "--file", &cover_arg, "--yes"])
                        .await
                    {
                        Ok(output) => output,
                        Err(err) => {
                            return PublishAttempt::Failed {
                                message: format!(
                                "无法启动抖音 CLI 上传封面；视频媒体 ID 已保留，未提交投稿：{err}"
                            ),
                                raw: None,
                                video_media_id,
                                cover_media_id,
                            }
                        }
                    };
                    match classify_media_upload(
                        &output,
                        &["image_id"],
                        "上传封面图片",
                        &self.program,
                    ) {
                        MediaUpload::Uploaded { id, .. } => cover_media_id = Some(id),
                        MediaUpload::Failed { message, raw } => {
                            return PublishAttempt::Failed {
                                message: format!("{message}；视频媒体 ID 已保留，未提交投稿"),
                                raw,
                                video_media_id,
                                cover_media_id,
                            }
                        }
                        MediaUpload::Unknown { message, raw } => {
                            return PublishAttempt::OutcomeUnknown {
                                message: format!("{message}；视频媒体 ID 已保留，未提交投稿"),
                                raw,
                                video_media_id,
                                cover_media_id,
                            }
                        }
                    }
                } else {
                    notes.push(
                        "当前抖音 CLI 不支持 video upload-image，未上传自定义封面；投稿改用 cover_tsp=1.0 指定第 1 秒画面为封面，无法保证封面为提供的图片。"
                            .to_string(),
                    );
                }
            }
        }

        // --- 3. build and submit the publish payload --------------------------
        let Some(video_id) = video_media_id.clone() else {
            return PublishAttempt::Failed {
                message: "内部状态异常：缺少已上传的视频媒体 ID，未提交投稿。".to_string(),
                raw: None,
                video_media_id: None,
                cover_media_id,
            };
        };
        let caption = build_douyin_caption(&input.title, &input.description, &input.tags, 1000);
        let mut payload = Map::new();
        payload.insert("video_id".into(), json!(video_id));
        payload.insert("text".into(), json!(caption));
        payload.insert(
            "private_status".into(),
            json!(input.visibility.douyin_private_status()),
        );
        payload.insert("publish_way".into(), json!(0));
        payload.insert("download_type".into(), json!(0));
        if let Some(cover_id) = &cover_media_id {
            payload.insert("custom_cover_image_url".into(), json!(cover_id));
        } else {
            payload.insert("cover_tsp".into(), json!(1.0));
        }
        let payload_value = Value::Object(payload);
        let payload_bytes = match serde_json::to_vec(&payload_value) {
            Ok(bytes) => bytes,
            Err(err) => {
                return PublishAttempt::Failed {
                    message: format!("无法序列化抖音投稿 JSON，未提交投稿：{err}"),
                    raw: None,
                    video_media_id,
                    cover_media_id,
                }
            }
        };

        let temp_path = std::env::temp_dir().join(format!(
            "frameflow-douyin-publish-{}.json",
            Uuid::new_v4().simple()
        ));
        // The guard removes the payload file on every return path.
        let _temp_guard = TempFileGuard(temp_path.clone());
        if let Err(err) = std::fs::write(&temp_path, &payload_bytes) {
            return PublishAttempt::Failed {
                message: format!("无法写入抖音投稿临时 JSON，未提交投稿：{err}"),
                raw: None,
                video_media_id,
                cover_media_id,
            };
        }
        // One argv item: the CLI itself parses the leading `@`; no shell is involved.
        let data_arg = format!("@{}", temp_path.to_string_lossy());
        let output = match self
            .run(&["video", "publish", "--data", &data_arg, "--yes"])
            .await
        {
            Ok(output) => output,
            Err(err) => {
                return PublishAttempt::Failed {
                    message: format!("无法启动抖音 CLI 投稿命令：{err}{}", notes_suffix(&notes)),
                    raw: notes_raw(&notes),
                    video_media_id,
                    cover_media_id,
                }
            }
        };
        // Explicitly clean up even though the guard would also do so on return.
        drop(_temp_guard);

        classify_publish_output(
            &output,
            &self.program,
            &video_media_id,
            &cover_media_id,
            &notes,
        )
    }

    // ---------------------------------------------------------------------
    // internals
    // ---------------------------------------------------------------------

    fn args_for(&self, tail: &[&str]) -> Vec<String> {
        let mut args = self.prefix_args.clone();
        args.extend(tail.iter().map(|arg| (*arg).to_string()));
        args
    }

    async fn run(&self, tail: &[&str]) -> Result<CommandOutput> {
        let args = self.args_for(tail);
        run_command(&self.program, &args, None, self.timeout).await
    }

    async fn confirm_leaf(&self, leaf: &str) -> std::result::Result<bool, String> {
        match self.run(&["video", leaf, "--help"]).await {
            Ok(out) if !out.timed_out => Ok(leaf_help_confirms(help_text(&out), leaf)),
            Ok(out) => Err(out.diagnostic(&self.program)),
            Err(err) => Err(err.to_string()),
        }
    }

    /// Run a read-only JSON command. A timed-out or unparseable read is an
    /// error; no writes happen through this helper.
    async fn run_read_json(&self, tail: &[&str], what: &str) -> Result<Value> {
        let output = self
            .run(tail)
            .await
            .map_err(|err| FrameError::External(format!("{what}失败：{err}")))?;
        if output.timed_out {
            return Err(FrameError::External(format!(
                "{what}超时（{} 秒）。",
                self.timeout_secs
            )));
        }
        let parsed =
            parse_douyin_response(&output.stdout).or_else(|| parse_douyin_response(&output.stderr));
        let Some(value) = parsed else {
            return Err(FrameError::External(format!(
                "{what}失败：{}",
                output.diagnostic(&self.program)
            )));
        };
        match value.get("ok").and_then(Value::as_bool) {
            Some(false) => {
                let detail = collect_error_text(&value);
                Err(FrameError::External(format!(
                    "{what}失败：{}",
                    if detail.is_empty() {
                        "CLI 返回 ok=false".to_string()
                    } else {
                        detail
                    }
                )))
            }
            Some(true) => Ok(value),
            None => {
                if output.success {
                    Ok(value)
                } else {
                    let detail = collect_error_text(&value);
                    Err(FrameError::External(format!(
                        "{what}失败（退出码 {}）：{}",
                        output
                            .code
                            .map(|code| code.to_string())
                            .unwrap_or_else(|| "未知".into()),
                        if detail.is_empty() {
                            "CLI 返回了无法识别的响应".to_string()
                        } else {
                            detail
                        }
                    )))
                }
            }
        }
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct DouyinLoginPoll {
    /// pending | scanned | authorized | idle | expired | denied
    pub state: String,
    pub authorized: bool,
    pub message: String,
}

// -------------------------------------------------------------------------
// program discovery
// -------------------------------------------------------------------------

fn resolve_program(program: &str) -> Option<PathBuf> {
    let path = Path::new(program);
    if path.is_file() {
        return Some(path.to_path_buf());
    }
    find_executable(program)
}

#[cfg(windows)]
fn local_app_data_candidate() -> Option<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA")?;
    Some(
        PathBuf::from(base)
            .join("douyin-open-cli")
            .join("bin")
            .join("douyin-open-cli.exe"),
    )
}

#[cfg(not(windows))]
fn local_app_data_candidate() -> Option<PathBuf> {
    None
}

// -------------------------------------------------------------------------
// help / version parsing
// -------------------------------------------------------------------------

fn help_text(output: &CommandOutput) -> &str {
    if !output.stdout.trim().is_empty() {
        &output.stdout
    } else {
        &output.stderr
    }
}

fn help_looks_valid(text: &str) -> bool {
    text.contains("Available Commands:") || text.contains("Usage:")
}

/// Extract the direct subcommands listed in the `Available Commands:` section.
fn parse_available_commands(help: &str) -> Vec<String> {
    let mut commands: Vec<String> = Vec::new();
    let mut in_section = false;
    for raw in help.lines() {
        let line = raw.trim_end_matches('\r');
        let trimmed = line.trim();
        if !in_section {
            if trimmed == "Available Commands:" || trimmed == "可用命令:" || trimmed == "可用命令："
            {
                in_section = true;
            }
            continue;
        }
        if trimmed.is_empty() {
            break;
        }
        let indented = line.starts_with(' ') || line.starts_with('\t');
        if !indented {
            break;
        }
        let name_end = trimmed.find(char::is_whitespace).unwrap_or(trimmed.len());
        let name = &trimmed[..name_end];
        if name.is_empty() {
            continue;
        }
        // Command names are the first column; accept the Cobra tabwriter
        // layout where the longest name is followed by a single space.
        if !name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | ':'))
        {
            continue;
        }
        if !commands.iter().any(|existing| existing == name) {
            commands.push(name.to_string());
        }
    }
    commands
}

/// Confirm the leaf's own help shows its own usage line. v1.0.12 prints the
/// parent `video --help` (exit 0) for unknown leaves, which fails this check.
fn leaf_help_confirms(help: &str, leaf: &str) -> bool {
    let mut in_usage = false;
    let mut saw_usage_line = false;
    for raw in help.lines() {
        let line = raw.trim_end_matches('\r');
        let trimmed = line.trim();
        if !in_usage {
            if trimmed.eq_ignore_ascii_case("Usage:") {
                in_usage = true;
            }
            continue;
        }
        if trimmed.is_empty() {
            if saw_usage_line {
                break;
            }
            continue;
        }
        let indented = line.starts_with(' ') || line.starts_with('\t');
        if !indented {
            break;
        }
        saw_usage_line = true;
        let tokens: Vec<&str> = trimmed.split_whitespace().collect();
        if tokens
            .windows(2)
            .any(|window| window[0] == "video" && window[1] == leaf)
        {
            return true;
        }
    }
    false
}

fn parse_version(stdout: &str, stderr: &str) -> Option<String> {
    for text in [stdout, stderr] {
        for raw in text.split_whitespace() {
            let token = raw.trim_matches(|ch: char| {
                !(ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | '+'))
            });
            let token = token
                .strip_prefix('v')
                .or_else(|| token.strip_prefix('V'))
                .unwrap_or(token);
            let core = token.split(['-', '+']).next().unwrap_or(token);
            let parts: Vec<&str> = core.split('.').collect();
            if parts.len() == 3
                && parts
                    .iter()
                    .all(|part| !part.is_empty() && part.chars().all(|ch| ch.is_ascii_digit()))
            {
                return Some(token.to_string());
            }
        }
    }
    None
}

// -------------------------------------------------------------------------
// JSON parsing helpers
// -------------------------------------------------------------------------

/// Collect every complete, top-level JSON object embedded in `text` (objects
/// nested inside an already-consumed object are not returned separately).
fn json_objects_in(text: &str) -> Vec<Value> {
    let mut out = Vec::new();
    let bytes = text.as_bytes();
    let mut index = 0usize;
    while index < bytes.len() {
        if bytes[index] == b'{' {
            let mut stream =
                serde_json::Deserializer::from_str(&text[index..]).into_iter::<Value>();
            if let Some(Ok(value)) = stream.next() {
                let consumed = stream.byte_offset();
                if value.is_object() {
                    out.push(value);
                }
                index += consumed.max(1);
                continue;
            }
        }
        index += 1;
    }
    out
}

#[cfg(test)]
/// Last JSON object in text (test helper).
fn last_json_object(text: &str) -> Option<Value> {
    json_objects_in(text).into_iter().last()
}

/// The CLI wraps replies in an envelope with a boolean `ok`. Prefer the last
/// such object so a trailing upgrade-notice object cannot shadow the reply.
fn parse_douyin_response(text: &str) -> Option<Value> {
    let mut last_any: Option<Value> = None;
    let mut last_with_ok: Option<Value> = None;
    for value in json_objects_in(text) {
        if value.get("ok").map(Value::is_boolean).unwrap_or(false) {
            last_with_ok = Some(value.clone());
        }
        last_any = Some(value);
    }
    last_with_ok.or(last_any)
}

fn scalar_to_string(value: &Value) -> Option<String> {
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

fn scalar_to_id(value: &Value) -> Option<String> {
    scalar_to_string(value)
}

/// Depth-first search for `key`, also descending into strings that contain
/// nested/encoded JSON. Direct keys win over nested occurrences.
fn find_key_in_value(value: &Value, key: &str, depth: usize) -> Option<String> {
    if depth > 32 {
        return None;
    }
    match value {
        Value::Object(map) => {
            if let Some(found) = map.get(key).and_then(scalar_to_id) {
                return Some(found);
            }
            for child in map.values() {
                if let Some(found) = find_key_in_value(child, key, depth + 1) {
                    return Some(found);
                }
            }
            None
        }
        Value::Array(items) => {
            for child in items {
                if let Some(found) = find_key_in_value(child, key, depth + 1) {
                    return Some(found);
                }
            }
            None
        }
        Value::String(text) => {
            let trimmed = text.trim();
            if trimmed.starts_with('{') || trimmed.starts_with('[') {
                if let Ok(parsed) = serde_json::from_str::<Value>(trimmed) {
                    return find_key_in_value(&parsed, key, depth + 1);
                }
            } else if trimmed.starts_with('"') {
                if let Ok(Value::String(inner)) = serde_json::from_str::<Value>(trimmed) {
                    if inner != *text {
                        return find_key_in_value(&Value::String(inner), key, depth + 1);
                    }
                }
            }
            None
        }
        _ => None,
    }
}

fn find_first_key(value: &Value, keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|key| find_key_in_value(value, key, 0))
}

fn collect_error_text(value: &Value) -> String {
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
        Some(other) if !other.is_null() => push(&other.to_string()),
        _ => {}
    }
    for key in ["message", "msg", "error_message", "error_code", "code"] {
        if let Some(Value::String(text)) = value.get(key) {
            push(text);
        }
    }
    parts.join(" | ")
}

/// Error codes/messages that mean the write may or may not have reached the
/// server. Definite argument errors (e.g. "unknown command") are not unknown
/// outcomes even though they contain the word "unknown".
fn is_uncertain_error(text: &str) -> bool {
    let lower = text.to_lowercase();
    const DEFINITE: [&str; 6] = [
        "unknown command",
        "unknown flag",
        "unknown shorthand",
        "invalid argument",
        "required flag",
        "flag needs an argument",
    ];
    if DEFINITE.iter().any(|marker| lower.contains(marker)) {
        return false;
    }
    let upper = text.to_uppercase();
    const MARKERS: [&str; 7] = [
        "UNKNOWN",
        "TIMEOUT",
        "TIMEDOUT",
        "TIMED_OUT",
        "CANCELED",
        "CANCELLED",
        "WRITE_OUTCOME_UNKNOWN",
    ];
    MARKERS.iter().any(|marker| upper.contains(marker))
        || text.contains("超时")
        || text.contains("未知")
        || text.contains("取消")
}

fn absolute_path(path: &Path) -> PathBuf {
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf())
    }
}

fn non_empty(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_string)
}

struct TempFileGuard(PathBuf);

impl Drop for TempFileGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

// -------------------------------------------------------------------------
// write outcome classification
// -------------------------------------------------------------------------

enum MediaUpload {
    Uploaded {
        id: String,
        #[allow(dead_code)]
        raw: Value,
    },
    Failed {
        message: String,
        raw: Option<Value>,
    },
    Unknown {
        message: String,
        raw: Option<Value>,
    },
}

fn definite_cli_rejection(stderr: &str) -> bool {
    let lower = stderr.to_lowercase();
    const MARKERS: [&str; 7] = [
        "unknown command",
        "unknown flag",
        "required flag",
        "flag needs an argument",
        "invalid argument",
        "no such file",
        "file not found",
    ];
    MARKERS.iter().any(|marker| lower.contains(marker))
}

/// Interpret an upload/upload-image reply. Only `ok:true` plus a found media
/// ID is success; a successful reply without an ID is deliberately
/// `OutcomeUnknown` because the file may already be on the server.
fn classify_media_upload(
    output: &CommandOutput,
    id_keys: &[&str],
    what: &str,
    program: &str,
) -> MediaUpload {
    if output.timed_out {
        return MediaUpload::Unknown {
            message: format!(
                "{what}超时：命令在超时前可能已把素材发送到服务端，无法确认是否上传成功；请先核对平台媒体列表，不要自动重传。"
            ),
            raw: None,
        };
    }
    let parsed =
        parse_douyin_response(&output.stdout).or_else(|| parse_douyin_response(&output.stderr));
    if let Some(value) = parsed {
        match value.get("ok").and_then(Value::as_bool) {
            Some(true) => match find_first_key(&value, id_keys) {
                Some(id) => MediaUpload::Uploaded { id, raw: value },
                None => MediaUpload::Unknown {
                    message: format!(
                        "{what}命令报告成功（ok=true），但响应中找不到 {}；文件可能已上传，结果未知，请先核对，不要自动重传。",
                        id_keys.join("/")
                    ),
                    raw: Some(value),
                },
            },
            Some(false) => {
                let detail = collect_error_text(&value);
                let base = if detail.is_empty() {
                    format!("{what}失败（CLI 返回 ok=false，未提供错误码/消息）")
                } else {
                    format!("{what}失败：{detail}")
                };
                if is_uncertain_error(&detail) {
                    MediaUpload::Unknown {
                        message: format!(
                            "{base}；该错误表示{what}结果不确定，请先核对平台媒体列表，不要自动重传。"
                        ),
                        raw: Some(value),
                    }
                } else {
                    MediaUpload::Failed {
                        message: base,
                        raw: Some(value),
                    }
                }
            }
            None => {
                let detail = collect_error_text(&value);
                if detail.is_empty() {
                    MediaUpload::Unknown {
                        message: format!(
                            "{what}命令已执行，但输出缺少 ok 字段，无法确认是否成功；请先核对，不要自动重传。"
                        ),
                        raw: Some(value),
                    }
                } else {
                    let base = format!("{what}失败：{detail}");
                    if is_uncertain_error(&detail) {
                        MediaUpload::Unknown {
                            message: format!(
                                "{base}；该错误表示{what}结果不确定，请先核对平台媒体列表，不要自动重传。"
                            ),
                            raw: Some(value),
                        }
                    } else {
                        MediaUpload::Failed {
                            message: base,
                            raw: Some(value),
                        }
                    }
                }
            }
        }
    } else {
        let diagnostic = output.diagnostic(program);
        if definite_cli_rejection(&output.stderr) && !output.success {
            MediaUpload::Failed {
                message: format!("{what}命令被 CLI 在发送前拒绝：{diagnostic}"),
                raw: None,
            }
        } else {
            MediaUpload::Unknown {
                message: format!(
                    "{what}命令已执行，但没有可解析的 JSON 回执（{diagnostic}）；结果不确定，请先核对平台媒体列表，不要自动重传。"
                ),
                raw: None,
            }
        }
    }
}

fn attach_notes(value: &mut Value, notes: &[String]) {
    if notes.is_empty() {
        return;
    }
    if let Value::Object(map) = value {
        map.insert("_frameflow".into(), json!({ "notes": notes }));
    }
}

fn notes_raw(notes: &[String]) -> Option<Value> {
    if notes.is_empty() {
        None
    } else {
        Some(json!({ "_frameflow": { "notes": notes } }))
    }
}

fn notes_suffix(notes: &[String]) -> String {
    if notes.is_empty() {
        String::new()
    } else {
        format!("（备注：{}）", notes.join("；"))
    }
}

fn classify_publish_output(
    output: &CommandOutput,
    program: &str,
    video_media_id: &Option<String>,
    cover_media_id: &Option<String>,
    notes: &[String],
) -> PublishAttempt {
    let suffix = notes_suffix(notes);
    if output.timed_out {
        return PublishAttempt::OutcomeUnknown {
            message: format!(
                "投稿命令超时：请求可能已送达平台，无法确认是否提交成功；请先在抖音作品列表核对，不要自动重试投稿。{suffix}"
            ),
            raw: notes_raw(notes),
            video_media_id: video_media_id.clone(),
            cover_media_id: cover_media_id.clone(),
        };
    }
    let parsed =
        parse_douyin_response(&output.stdout).or_else(|| parse_douyin_response(&output.stderr));
    match parsed {
        Some(mut value) => match value.get("ok").and_then(Value::as_bool) {
            Some(true) => {
                let remote_id = find_first_key(&value, &["item_id", "aweme_id"]);
                let url = find_first_key(&value, &["share_url", "url"]);
                attach_notes(&mut value, notes);
                PublishAttempt::Submitted {
                    remote_id,
                    url,
                    raw: value,
                    video_media_id: video_media_id.clone(),
                    cover_media_id: cover_media_id.clone(),
                }
            }
            Some(false) => {
                let detail = collect_error_text(&value);
                attach_notes(&mut value, notes);
                let base = if detail.is_empty() {
                    "抖音 CLI 返回 ok=false（未提供错误码/消息）".to_string()
                } else {
                    format!("抖音投稿失败：{detail}")
                };
                if is_uncertain_error(&detail) {
                    PublishAttempt::OutcomeUnknown {
                        message: format!(
                            "{base}；错误指示投稿结果不确定，请求可能已送达平台，请先在作品列表核对，不要自动重试。{suffix}"
                        ),
                        raw: Some(value),
                        video_media_id: video_media_id.clone(),
                        cover_media_id: cover_media_id.clone(),
                    }
                } else {
                    PublishAttempt::Failed {
                        message: format!("{base}{suffix}"),
                        raw: Some(value),
                        video_media_id: video_media_id.clone(),
                        cover_media_id: cover_media_id.clone(),
                    }
                }
            }
            None => {
                let detail = collect_error_text(&value);
                if detail.is_empty() {
                    attach_notes(&mut value, notes);
                    PublishAttempt::OutcomeUnknown {
                        message: format!(
                            "投稿命令已执行，但响应缺少 ok 字段，无法确认是否提交（{}）；请先在作品列表核对，不要自动重试。{suffix}",
                            output.diagnostic(program)
                        ),
                        raw: Some(value),
                        video_media_id: video_media_id.clone(),
                        cover_media_id: cover_media_id.clone(),
                    }
                } else {
                    attach_notes(&mut value, notes);
                    let base = format!("抖音投稿失败：{detail}");
                    if is_uncertain_error(&detail) {
                        PublishAttempt::OutcomeUnknown {
                            message: format!(
                                "{base}；错误指示投稿结果不确定，请求可能已送达平台，请先在作品列表核对，不要自动重试。{suffix}"
                            ),
                            raw: Some(value),
                            video_media_id: video_media_id.clone(),
                            cover_media_id: cover_media_id.clone(),
                        }
                    } else {
                        PublishAttempt::Failed {
                            message: format!("{base}{suffix}"),
                            raw: Some(value),
                            video_media_id: video_media_id.clone(),
                            cover_media_id: cover_media_id.clone(),
                        }
                    }
                }
            }
        },
        None => {
            let diagnostic = output.diagnostic(program);
            if definite_cli_rejection(&output.stderr) && !output.success {
                PublishAttempt::Failed {
                    message: format!("投稿命令被 CLI 在发送前拒绝：{diagnostic}{suffix}"),
                    raw: notes_raw(notes),
                    video_media_id: video_media_id.clone(),
                    cover_media_id: cover_media_id.clone(),
                }
            } else {
                PublishAttempt::OutcomeUnknown {
                    message: format!(
                        "投稿命令已执行，但没有可解析的 JSON 回执（{diagnostic}），无法确认是否提交；请先在抖音作品列表核对，不要自动重试投稿。{suffix}"
                    ),
                    raw: notes_raw(notes),
                    video_media_id: video_media_id.clone(),
                    cover_media_id: cover_media_id.clone(),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIDEO_HELP_105: &str = r#"查询作品、上传视频与投稿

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
"#;

    const VIDEO_HELP_1012: &str = r#"查询作品与文本

Usage:
  douyin-open-cli video [flags]
  douyin-open-cli video [command]

Available Commands:
  list        List published videos
  parse       Get video text
  text        Get video text

Flags:
  -h, --help   help for video
"#;

    const LEAF_PUBLISH_105: &str = r#"Publish video

Usage:
  douyin-open-cli video publish [flags]

Flags:
      --data string       OpenAPI parameters (JSON, @FILE or -)
      --yes               Confirm write operation
"#;

    #[test]
    fn parses_available_commands_for_both_contracts() {
        let old = parse_available_commands(VIDEO_HELP_105);
        assert_eq!(
            old,
            vec![
                "get",
                "list",
                "parse",
                "publish",
                "text",
                "upload",
                "upload-image"
            ]
        );
        let new = parse_available_commands(VIDEO_HELP_1012);
        assert_eq!(new, vec!["list", "parse", "text"]);
        assert!(!new.iter().any(|command| command == "publish"));
        assert!(!new.iter().any(|command| command == "upload"));
    }

    #[test]
    fn leaf_help_rejects_parent_fallback() {
        assert!(leaf_help_confirms(LEAF_PUBLISH_105, "publish"));
        assert!(!leaf_help_confirms(VIDEO_HELP_1012, "publish"));
        assert!(!leaf_help_confirms(VIDEO_HELP_105, "publish"));
        assert!(leaf_help_confirms(LEAF_PUBLISH_105, "publish"));
        assert!(!leaf_help_confirms(LEAF_PUBLISH_105, "upload"));
    }

    #[test]
    fn version_parsing() {
        assert_eq!(
            parse_version("douyin-open-cli version 1.0.12\n", ""),
            Some("1.0.12".into())
        );
        assert_eq!(
            parse_version("v2.3.4-beta.1", ""),
            Some("2.3.4-beta.1".into())
        );
        assert_eq!(parse_version("no version here", ""), None);
    }

    #[test]
    fn finds_nested_and_encoded_ids() {
        let value = json!({
            "ok": true,
            "data": {
                "http_responses": [
                    "{\"response\":{\"video\":{\"video_id\":\"vid-from-string\"}}}"
                ]
            }
        });
        assert_eq!(
            find_first_key(&value, &["video_id"]).as_deref(),
            Some("vid-from-string")
        );
        let encoded = json!({"data": "{\"image\":{\"image_id\":\"img-9\"}}"});
        assert_eq!(
            find_first_key(&encoded, &["image_id"]).as_deref(),
            Some("img-9")
        );
        let double = json!({"data": "\"{\\\"item_id\\\":\\\"item-7\\\"}\""});
        assert_eq!(
            find_first_key(&double, &["item_id"]).as_deref(),
            Some("item-7")
        );
        // Direct fields win over nested ones.
        let direct = json!({"video_id": "top", "data": {"video_id": "nested"}});
        assert_eq!(
            find_first_key(&direct, &["video_id"]).as_deref(),
            Some("top")
        );
    }

    #[test]
    fn parses_response_among_notices() {
        let text = "升级提示：有新版本可用\n{\"ok\":true,\"data\":{\"item_id\":\"i-1\"}}\n请执行 self update\n{\"upgrade\":{\"version\":\"1.0.13\"}}\n";
        let value = parse_douyin_response(text).unwrap();
        assert_eq!(value["ok"], true);
        assert_eq!(value["data"]["item_id"], "i-1");
        let noisy = "notice\n{\"ok\":false,\"error\":{\"code\":\"WRITE_OUTCOME_UNKNOWN\",\"message\":\"timeout after send\"}}";
        let value = parse_douyin_response(noisy).unwrap();
        assert_eq!(value["ok"], false);
        assert!(last_json_object("a {\"x\":1} b {\"y\":2}")
            .unwrap()
            .get("y")
            .is_some());
    }

    #[test]
    fn error_classification() {
        assert!(is_uncertain_error("WRITE_OUTCOME_UNKNOWN"));
        assert!(is_uncertain_error("{\"code\":\"REQUEST_TIMEOUT\"}"));
        assert!(is_uncertain_error("operation canceled"));
        assert!(!is_uncertain_error("INVALID_ARGUMENT"));
        assert!(!is_uncertain_error("unknown command \"upload\""));
    }
}

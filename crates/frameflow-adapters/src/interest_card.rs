//! Adapter for the official Douyin Interest Card CLI
//! (`@open-dy/interest-card-cli`, command `interest-card-cli`).
//!
//! Interest cards are an interactive content format distributed by Douyin:
//! the source of truth is the platform sandbox, and this CLI pulls it into a
//! local directory, pushes edits back, verifies, previews and submits for
//! platform review. Nothing here reads or stores login credentials: the
//! official CLI keeps its own login state and performs its own authorization.
//!
//! Every command is launched directly with `--json`; the JSON receipt is kept
//! verbatim so the caller never has to parse prose.

use crate::process::{find_executable, run_command, CommandOutput};
use frameflow_core::config::InterestCardConfig;
use frameflow_core::error::{FrameError, Result};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Environment variable overriding the CLI program path.
pub const CLI_ENV: &str = "FRAMEFLOW_INTEREST_CARD_CLI";
/// Official npm package installed by the one-click installer.
pub const CLI_PACKAGE: &str = "@open-dy/interest-card-cli@beta";
/// Official npm registry used for the installer; never a third-party mirror.
pub const CLI_NPM_REGISTRY: &str = "https://registry.npmjs.org/";
/// Entrypoint of the official npm package, relative to the install prefix.
pub const CLI_SCRIPT_RELATIVE: &str =
    "node_modules/@open-dy/interest-card-cli/dist/bin/interest-card-cli.js";
/// Minimum Node.js major version supported by the official CLI.
pub const MIN_NODE_MAJOR: u32 = 22;
const INSTALL_HINT: &str = "请安装官方兴趣卡 CLI：npm install -g @open-dy/interest-card-cli@beta（需要 Node.js 22+），在配置 publishers.interest_card 中指定 program/prefix_args，或设置环境变量 FRAMEFLOW_INTEREST_CARD_CLI。";
/// Identifies this product in the CLI's optional caller statistics.
pub const CALLER_AGENT: &str = "xiaoya";

/// Result of a CLI call: the parsed JSON receipt and whether the CLI exited 0.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct CardReceipt {
    pub ok: bool,
    pub command: String,
    pub exit_code: Option<i32>,
    pub timed_out: bool,
    pub data: Value,
    pub error: Option<Value>,
    pub stderr_excerpt: Option<String>,
}

/// Client bound to one resolved `interest-card-cli` program.
#[derive(Debug, Clone)]
pub struct InterestCardClient {
    program: String,
    program_label: String,
    prefix_args: Vec<String>,
    timeout_secs: u64,
    create_timeout_secs: u64,
}

impl InterestCardClient {
    pub fn new(config: &InterestCardConfig) -> Result<Self> {
        if !config.enabled {
            return Err(FrameError::Capability(format!(
                "兴趣卡 CLI 未启用（publishers.interest_card.enabled=false）。{INSTALL_HINT}"
            )));
        }
        let explicit = config
            .program
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string);
        let from_env = if config.discover {
            std::env::var(CLI_ENV)
                .ok()
                .map(|value| value.trim().to_string())
                .filter(|value| !value.is_empty())
        } else {
            None
        };
        let label = explicit.clone().or_else(|| from_env.clone());
        if let Some(requested) = label.as_deref() {
            let resolved = resolve_program(requested).ok_or_else(|| {
                FrameError::Capability(format!(
                    "找不到配置的兴趣卡 CLI 程序 `{requested}`（publishers.interest_card.program）。{INSTALL_HINT}"
                ))
            })?;
            return Ok(Self::assemble(resolved, config));
        }
        if !config.discover {
            return Err(FrameError::Capability(format!(
                "未在工作区找到兴趣卡 CLI（已关闭自动发现）。可点击桌面「兴趣卡」页的「一键安装兴趣卡 CLI」。{INSTALL_HINT}"
            )));
        }
        if let Some(found) = find_executable("interest-card-cli") {
            return Ok(Self::assemble(found, config));
        }
        if let Some(found) = npm_prefix_shim() {
            return Ok(Self::assemble(found, config));
        }
        Err(FrameError::Capability(format!(
            "找不到兴趣卡 CLI（interest-card-cli）。{INSTALL_HINT}"
        )))
    }

    fn assemble(program: PathBuf, config: &InterestCardConfig) -> Self {
        let program = program.to_string_lossy().to_string();
        Self {
            program_label: program.clone(),
            program,
            prefix_args: config.prefix_args.clone(),
            timeout_secs: config.timeout_secs.max(1),
            create_timeout_secs: config.create_timeout_secs.max(1),
        }
    }

    /// Resolved program path or command name.
    pub fn program(&self) -> &str {
        &self.program_label
    }

    fn with_json(mut args: Vec<String>) -> Vec<String> {
        args.push("--json".to_string());
        args
    }

    async fn invoke(&self, args: Vec<String>, timeout_secs: u64) -> Result<CardReceipt> {
        let mut argv = self.prefix_args.clone();
        argv.extend(Self::with_json(args));
        let output = run_command(
            &self.program,
            &argv,
            None,
            Duration::from_secs(timeout_secs),
        )
        .await?;
        Ok(Self::parse_output(output, &self.program))
    }

    /// Turn raw CLI output into a receipt without inventing a successful result.
    fn parse_output(output: CommandOutput, program: &str) -> CardReceipt {
        let stderr_excerpt = {
            let trimmed = output.stderr.trim();
            (!trimmed.is_empty()).then(|| trimmed.chars().take(800).collect::<String>())
        };
        if output.timed_out {
            return CardReceipt {
                ok: false,
                command: String::new(),
                exit_code: None,
                timed_out: true,
                data: Value::Null,
                error: Some(serde_json::json!({
                    "code": "CLI_TIMEOUT",
                    "message": format!("`{program}` 执行超时；远端是否已生效未知，请先核对平台状态再决定是否重试。"),
                })),
                stderr_excerpt,
            };
        }
        if let Some(value) = parse_json_object(&output.stdout) {
            let ok_flag = value.get("ok").and_then(Value::as_bool);
            let error = value.get("error").filter(|v| !v.is_null()).cloned();
            let ok = ok_flag.unwrap_or(output.success) && output.success;
            return CardReceipt {
                ok,
                command: value
                    .get("command")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                exit_code: output.code,
                timed_out: false,
                data: value.get("data").cloned().unwrap_or(Value::Null),
                error: if ok {
                    error
                } else {
                    error.or_else(|| {
                        Some(serde_json::json!({
                            "code": "CLI_NO_JSON",
                            "message": output.diagnostic(program),
                        }))
                    })
                },
                stderr_excerpt,
            };
        }
        CardReceipt {
            ok: false,
            command: String::new(),
            exit_code: output.code,
            timed_out: false,
            data: Value::Null,
            error: Some(serde_json::json!({
                "code": "CLI_NO_JSON",
                "message": output.diagnostic(program),
            })),
            stderr_excerpt,
        }
    }

    /// Installed CLI version, read through the official `version --json`.
    pub async fn version(&self) -> Result<String> {
        let receipt = self.invoke(vec!["version".into()], 30).await?;
        receipt
            .data
            .get("version")
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| {
                FrameError::External(format!(
                    "兴趣卡 CLI 未返回版本：{}",
                    receipt.error.map(|v| v.to_string()).unwrap_or_default()
                ))
            })
    }

    /// List the creator's interest card projects (newest first).
    pub async fn list(
        &self,
        keyword: Option<&str>,
        page: Option<u32>,
        page_size: Option<u32>,
    ) -> Result<CardReceipt> {
        let mut args: Vec<String> = vec!["list".into()];
        if let Some(keyword) = keyword.map(str::trim).filter(|v| !v.is_empty()) {
            args.push("--keyword".into());
            args.push(keyword.to_string());
        }
        if let Some(page) = page {
            args.push("--page".into());
            args.push(page.to_string());
        }
        if let Some(size) = page_size {
            args.push("--page-size".into());
            args.push(size.to_string());
        }
        self.invoke(args, self.timeout_secs).await
    }

    /// Create a fresh blank project on the platform. Requires explicit user intent.
    pub async fn create_blank(&self, name: Option<&str>) -> Result<CardReceipt> {
        let mut args = vec![
            "create".to_string(),
            "--blank".to_string(),
            format!("--caller-agent={CALLER_AGENT}"),
        ];
        if let Some(name) = name.map(str::trim).filter(|v| !v.is_empty()) {
            args.push("--name".into());
            args.push(name.to_string());
        }
        self.invoke(args, self.create_timeout_secs).await
    }

    /// Continue status polling of a `create --blank` task that returned `running`.
    pub async fn create_status(&self, project: &str) -> Result<CardReceipt> {
        self.invoke(
            vec![
                "create".into(),
                "status".into(),
                "--project".into(),
                project.to_string(),
                "--wait".into(),
                "--timeout".into(),
                self.create_timeout_secs.to_string(),
            ],
            self.create_timeout_secs + 15,
        )
        .await
    }

    /// Check whether the local CLI is logged in, without opening a browser.
    /// Uses `whoami --json`, which only resolves the current authorized UID.
    pub async fn whoami(&self) -> Result<CardReceipt> {
        self.invoke(vec!["whoami".into()], 45).await
    }

    /// Start the official link authorization. The CLI returns immediately with
    /// `status=awaiting_authorization` and `userMessage` for the creator.
    pub async fn login_begin(&self) -> Result<CardReceipt> {
        self.invoke(
            vec!["login".into(), "--platform".into(), "creator".into()],
            60,
        )
        .await
    }

    /// Pull a project's sandbox files into an empty local directory.
    pub async fn pull(&self, project: &str, target_dir: &Path) -> Result<CardReceipt> {
        self.invoke(
            vec![
                "pull".into(),
                project.to_string(),
                target_dir.to_string_lossy().to_string(),
                format!("--caller-agent={CALLER_AGENT}"),
            ],
            self.timeout_secs,
        )
        .await
    }

    /// Local status of a pulled project: unsynced files, conflicts, sandbox.
    pub async fn status(&self, dir: &Path) -> Result<CardReceipt> {
        self.invoke(
            vec![
                "status".into(),
                "--dir".into(),
                dir.to_string_lossy().to_string(),
            ],
            self.timeout_secs,
        )
        .await
    }

    pub async fn rename(&self, dir: &Path, name: &str) -> Result<CardReceipt> {
        self.invoke(
            vec![
                "rename".into(),
                "--name".into(),
                name.to_string(),
                "--dir".into(),
                dir.to_string_lossy().to_string(),
            ],
            self.timeout_secs,
        )
        .await
    }

    /// Push local edits in `dir` to the platform sandbox.
    pub async fn push(&self, dir: &Path, message: Option<&str>) -> Result<CardReceipt> {
        let mut args = vec![
            "push".to_string(),
            "--dir".into(),
            dir.to_string_lossy().to_string(),
            format!("--caller-agent={CALLER_AGENT}"),
        ];
        if let Some(message) = message.map(str::trim).filter(|v| !v.is_empty()) {
            args.push("--message".into());
            args.push(message.to_string());
        }
        self.invoke(args, self.timeout_secs).await
    }

    /// Static/full verification of the pulled project.
    pub async fn verify(&self, dir: &Path, full: bool) -> Result<CardReceipt> {
        let mut args: Vec<String> = vec![
            "verify".into(),
            "--dir".into(),
            dir.to_string_lossy().to_string(),
        ];
        if full {
            args.push("--full".into());
        }
        self.invoke(args, self.timeout_secs).await
    }

    /// Restart the sandbox development service for the pulled project.
    pub async fn dev_restart(&self, dir: &Path) -> Result<CardReceipt> {
        self.invoke(
            vec![
                "dev".into(),
                "restart".into(),
                "--dir".into(),
                dir.to_string_lossy().to_string(),
            ],
            self.timeout_secs,
        )
        .await
    }

    /// Sandbox development service status for the pulled project.
    pub async fn dev_status(&self, dir: &Path) -> Result<CardReceipt> {
        self.invoke(
            vec![
                "dev".into(),
                "status".into(),
                "--dir".into(),
                dir.to_string_lossy().to_string(),
            ],
            self.timeout_secs,
        )
        .await
    }

    /// Publish precheck / config / submit for the platform.
    pub async fn publish_config(&self, dir: &Path) -> Result<CardReceipt> {
        self.invoke(
            vec![
                "publish".into(),
                "config".into(),
                "--dir".into(),
                dir.to_string_lossy().to_string(),
            ],
            self.timeout_secs,
        )
        .await
    }

    pub async fn precheck(&self, dir: &Path) -> Result<CardReceipt> {
        self.invoke(
            vec![
                "precheck".into(),
                "--dir".into(),
                dir.to_string_lossy().to_string(),
            ],
            self.timeout_secs,
        )
        .await
    }

    pub async fn publish_submit(&self, dir: &Path) -> Result<CardReceipt> {
        self.invoke(
            vec![
                "publish".into(),
                "submit".into(),
                "--dir".into(),
                dir.to_string_lossy().to_string(),
            ],
            self.timeout_secs,
        )
        .await
    }

    pub async fn review_status(&self, dir: &Path) -> Result<CardReceipt> {
        self.invoke(
            vec![
                "review".into(),
                "status".into(),
                "--dir".into(),
                dir.to_string_lossy().to_string(),
            ],
            self.timeout_secs,
        )
        .await
    }

    /// The project page URL when the receipt carries one (for opening in the gallery).
    pub async fn open_url(&self, dir: &Path) -> Result<String> {
        let receipt = self
            .invoke(
                vec![
                    "open".into(),
                    "--print-only".into(),
                    "--dir".into(),
                    dir.to_string_lossy().to_string(),
                ],
                30,
            )
            .await?;
        receipt
            .data
            .get("url")
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| {
                FrameError::External(
                    "兴趣卡 CLI 未返回项目链接；请先在创作者中心打开该项目。".into(),
                )
            })
    }
}

fn resolve_program(program: &str) -> Option<PathBuf> {
    let path = Path::new(program);
    if path.is_file() {
        Some(path.to_path_buf())
    } else {
        find_on_path(program)
    }
}

/// Node executable used to launch the installed CLI and to check its version.
pub fn node_program(config: &InterestCardConfig) -> Option<String> {
    if let Some(program) = config
        .node_program
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        return resolve_program(program).map(|path| path.to_string_lossy().to_string());
    }
    find_on_path("node").map(|path| path.to_string_lossy().to_string())
}

/// npm executable used by the one-click installer.
pub fn npm_program(config: &InterestCardConfig) -> Option<String> {
    if let Some(program) = config
        .npm_program
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        return resolve_program(program).map(|path| path.to_string_lossy().to_string());
    }
    find_on_path("npm").map(|path| path.to_string_lossy().to_string())
}

/// The official CLI's JavaScript entrypoint inside an install prefix.
pub fn installed_script(prefix: &Path) -> Option<PathBuf> {
    let script = prefix.join(CLI_SCRIPT_RELATIVE);
    script.is_file().then_some(script)
}

/// Parse `node --version` (for example `v24.22.1`) into its major number.
pub fn parse_node_major(output: &str) -> Option<u32> {
    output
        .trim()
        .trim_start_matches('v')
        .split('.')
        .next()?
        .parse()
        .ok()
}

/// Run `node --version` through the configured Node executable.
pub async fn node_version(config: &InterestCardConfig) -> Option<String> {
    let program = node_program(config)?;
    let mut args = config.node_prefix_args.clone();
    args.push("--version".into());
    let output = run_command(&program, &args, None, Duration::from_secs(15))
        .await
        .ok()?;
    output
        .success
        .then(|| output.stdout.trim().to_string())
        .filter(|value| !value.is_empty())
}

/// Install the official CLI into `prefix` with npm's global layout. The caller
/// is responsible for the surrounding lock and for verifying the installed
/// entrypoint afterwards; a zero exit code alone is not treated as success.
pub async fn npm_install_official_cli(
    config: &InterestCardConfig,
    npm: &str,
    prefix: &Path,
    timeout: Duration,
) -> Result<CommandOutput> {
    let mut args = config.npm_prefix_args.clone();
    args.extend([
        "install".to_string(),
        "--global".to_string(),
        "--prefix".to_string(),
        prefix.to_string_lossy().to_string(),
        // npm 12 requires scoped registry options in `--flag=value` form; a
        // separate value is parsed as a positional package (EALLOWREMOTE).
        format!("--registry={CLI_NPM_REGISTRY}"),
        format!("--@open-dy:registry={CLI_NPM_REGISTRY}"),
        CLI_PACKAGE.to_string(),
        "--no-audit".to_string(),
        "--no-fund".to_string(),
    ]);
    run_command(npm, &args, None, timeout).await
}

/// Resolve a bare command on PATH, preferring real Windows executables and
/// cmd shims over npm's extension-less POSIX shell wrapper. npm installs both
/// `<name>` and `<name>.cmd`; the POSIX wrapper cannot be started directly on
/// Windows. `find_executable` checks the extension-less name first, so the
/// interest-card CLI uses this PATHEXT-aware lookup instead.
fn find_on_path(program: &str) -> Option<PathBuf> {
    #[cfg(windows)]
    {
        if program.contains('/') || program.contains('\\') {
            return find_executable(program);
        }
        let path_var = std::env::var_os("PATH")?;
        let extensions: Vec<String> = std::env::var("PATHEXT")
            .unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".into())
            .split(';')
            .filter(|ext| !ext.is_empty())
            .map(|ext| ext.to_ascii_lowercase())
            .collect();
        let has_extension = Path::new(program).extension().is_some();
        for directory in std::env::split_paths(&path_var) {
            if has_extension {
                let candidate = directory.join(program);
                if candidate.is_file() {
                    return Some(candidate);
                }
                continue;
            }
            for ext in &extensions {
                let candidate = directory.join(format!("{program}{ext}"));
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
        None
    }
    #[cfg(not(windows))]
    {
        find_executable(program)
    }
}

/// Standard Windows npm global prefix (`%APPDATA%\npm\interest-card-cli.cmd`).
/// Only used when PATH lookup failed; never reads any file inside the prefix.
fn npm_prefix_shim() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        let appdata = std::env::var_os("APPDATA")?;
        for ext in [".exe", ".cmd", ".bat"] {
            let candidate = PathBuf::from(&appdata)
                .join("npm")
                .join(format!("interest-card-cli{ext}"));
            if candidate.is_file() {
                return Some(candidate);
            }
        }
        None
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Parse the CLI's JSON receipt even when notices were printed before or after it.
fn parse_json_object(text: &str) -> Option<Value> {
    let trimmed = text.trim();
    if let Ok(value) = serde_json::from_str::<Value>(trimmed) {
        return value.is_object().then_some(value);
    }
    // Fall back to scanning top-level objects (e.g. an update notice line first).
    let bytes = text.as_bytes();
    let mut depth = 0usize;
    let mut in_string = false;
    let mut escaped = false;
    let mut start = None;
    for (index, &byte) in bytes.iter().enumerate() {
        if in_string {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                in_string = false;
            }
            continue;
        }
        match byte {
            b'"' => in_string = true,
            b'{' => {
                if depth == 0 {
                    start = Some(index);
                }
                depth += 1;
            }
            b'}' if depth > 0 => {
                depth -= 1;
                if depth == 0 {
                    if let Some(begin) = start.take() {
                        if let Ok(value) = serde_json::from_str::<Value>(&text[begin..=index]) {
                            if value.get("ok").is_some() {
                                return Some(value);
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_receipt_with_trailing_or_leading_notices() {
        let wrapped = "interest-card-cli 0.1.22 available\n{\"ok\":true,\"command\":\"card-list\",\"data\":{\"projects\":[]}}\n";
        let value = parse_json_object(wrapped).expect("receipt");
        assert_eq!(value["command"], "card-list");
        assert!(parse_json_object("plain text only").is_none());
    }

    #[test]
    fn failure_receipt_keeps_error_payload() {
        let output = CommandOutput {
            success: true,
            code: Some(0),
            stdout: json!({"ok": false, "error": {"code": "CARD_AUTH_EXPIRED", "message": "login expired"}}).to_string(),
            stderr: String::new(),
            timed_out: false,
        };
        let receipt = InterestCardClient::parse_output(output, "interest-card-cli");
        assert!(!receipt.ok);
        assert_eq!(receipt.error.as_ref().unwrap()["code"], "CARD_AUTH_EXPIRED");
    }

    #[test]
    fn timeout_is_reported_as_unknown_remote_outcome() {
        let output = CommandOutput {
            success: false,
            code: None,
            stdout: String::new(),
            stderr: String::new(),
            timed_out: true,
        };
        let receipt = InterestCardClient::parse_output(output, "interest-card-cli");
        assert!(!receipt.ok && receipt.timed_out);
        assert!(receipt.error.unwrap()["message"]
            .as_str()
            .unwrap()
            .contains("未知"));
    }
}

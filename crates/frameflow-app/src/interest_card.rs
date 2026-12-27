//! 兴趣卡（Douyin Interest Cards）：独立于视频成片流程的互动内容创作模块。
//!
//! 官方 CLI `interest-card-cli` 负责与抖音创作者中心通信：工程真实源码在
//! 平台沙箱里，本地目录只是拉取副本。本模块把官方 CLI 的 JSON 回执原样
//! 作为结果暴露给桌面界面与 MCP，不自行解析或写入登录凭据。
//!
//! 发布边界：`publish submit` 会进入平台审核，属于对外动作。调用方必须
//! 显式传入 `confirmed=true` 并携带其刚刚核对过的本地工程版本哈希；本地
//! 文件在核对后发生变化会被拒绝。平台审核结果以官方回执为准。

use crate::StudioService;
use frameflow_adapters::interest_card::{
    installed_script, node_program, node_version, npm_install_official_cli, npm_program,
    parse_node_major, CardReceipt, InterestCardClient, CLI_ENV, CLI_NPM_REGISTRY, CLI_PACKAGE,
    CLI_SCRIPT_RELATIVE, MIN_NODE_MAJOR,
};
use frameflow_core::config::InterestCardConfig;
use frameflow_core::error::{FrameError, Result};
use frameflow_core::util::{now_rfc3339, tail};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// 截取 npm 诊断的最后若干字符，避免把整段安装日志塞进错误信息。
fn short_output(text: &str) -> String {
    tail(text.trim(), 600)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// 读取 CLI 返回的 `ok` 之外，把硬失败转换成稳定的 FrameError。
fn ensure_ok(receipt: CardReceipt, what: &str) -> Result<CardReceipt> {
    if receipt.ok {
        return Ok(receipt);
    }
    let code = receipt
        .error
        .as_ref()
        .and_then(|error| error.get("code"))
        .and_then(Value::as_str)
        .unwrap_or("CARD_CLI_FAILED");
    let message = receipt
        .error
        .as_ref()
        .and_then(|error| error.get("message").or_else(|| error.get("hint")))
        .and_then(Value::as_str)
        .map(str::to_string)
        .or_else(|| receipt.stderr_excerpt.clone())
        .unwrap_or_else(|| "兴趣卡 CLI 未返回错误说明。".to_string());
    let text = format!("{what}失败（{code}）：{message}");
    Err(match code {
        "CARD_AUTH_EXPIRED" | "AUTH_REQUIRED" => FrameError::External(text),
        "CARD_INVALID_ARGS" | "INVALID_ARGUMENT" | "INVALID_APP_NAME" | "INVALID_SUMMARY" => {
            FrameError::Validation(text)
        }
        "CARD_RATE_LIMITED" => FrameError::External(text),
        _ => FrameError::External(text),
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InterestCardProject {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub updated_at: Option<String>,
    #[serde(default)]
    pub updated_at_text: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct InterestCardList {
    pub projects: Vec<InterestCardProject>,
    pub total: usize,
    pub page: u32,
    pub page_size: u32,
    /// 本工作区已拉取并登记在册的工程（按项目 ID）。
    pub local: Vec<InterestCardLocal>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InterestCardLocal {
    pub project_id: String,
    pub name: String,
    /// 相对工作区根目录的路径（`interest-cards/<slug>`）。
    pub dir: String,
    pub url: Option<String>,
    pub pulled_at: String,
    pub last_action: String,
    #[serde(default)]
    pub preview_ready: Option<bool>,
    #[serde(default)]
    pub last_result: Option<Value>,
    #[serde(default)]
    pub last_action_at: Option<String>,
    /// 最近一次 `verify` 通过时的本地工程版本哈希。
    #[serde(default)]
    pub verified_revision: Option<String>,
    /// 最近一次 `precheck` 通过时的本地工程版本哈希。
    #[serde(default)]
    pub precheck_revision: Option<String>,
    /// 最近一次 `publish submit` 成功时的本地工程版本哈希。
    #[serde(default)]
    pub submitted_revision: Option<String>,
    #[serde(default)]
    pub submitted_at: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct InterestCardStatus {
    pub cli_available: bool,
    pub cli_program: Option<String>,
    pub cli_version: Option<String>,
    pub enabled: bool,
    pub detail: String,
    pub projects: usize,
    pub local_projects: usize,
    pub docs_url: String,
    /// What the one-click installer needs on this machine, shown next to the
    /// install button when the CLI is missing.
    pub installer: InterestCardInstallerView,
}

/// Read-only readiness of the one-click installer (no network, no writes).
#[derive(Debug, Clone, Serialize)]
pub struct InterestCardInstallerView {
    pub node_available: bool,
    pub node_version: Option<String>,
    pub node_supported: bool,
    pub npm_available: bool,
    /// True when clicking "一键安装" can proceed right now.
    pub can_install: bool,
    pub install_prefix: String,
    pub detail: String,
}

/// What was actually installed, persisted in `data/interest-card-cli.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InterestCardInstallRecord {
    pub version: String,
    pub program: String,
    pub script: String,
    pub install_prefix: String,
    pub package: String,
    pub registry: String,
    pub installed_at: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct InterestCardInstallOutcome {
    pub already_installed: bool,
    pub installed_now: bool,
    pub version: String,
    pub install_prefix: String,
    pub registry: String,
    pub package: String,
    pub receipt: Option<Value>,
    pub status: InterestCardStatus,
}

#[derive(Debug, Clone, Serialize)]
pub struct InterestCardLocalView {
    pub local: InterestCardLocal,
    /// 官方 `status --dir <dir> --json` 回执的原始 data。
    pub status: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct InterestCardActionRequest {
    /// list / create / pull / status / rename / push / verify / dev / publish-config /
    /// precheck / submit / review-status / open
    pub action: String,
    #[serde(default)]
    pub project_id: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub message: Option<String>,
    /// `create` 时必须显式确认：会在平台创建一个新的空兴趣卡工程。
    #[serde(default)]
    pub confirmed: bool,
    /// `submit` 必须携带与当前本地文件一致的版本哈希。
    #[serde(default)]
    pub confirmed_revision: Option<String>,
    /// `verify` 是否运行完整校验（`--full`）。
    #[serde(default)]
    pub full: bool,
}

impl StudioService {
    fn interest_card_config(&self) -> InterestCardConfig {
        self.cfg().publishers.interest_card
    }

    /// Workspace-managed npm prefix for the one-click installation.
    fn interest_card_install_prefix(&self, config: &InterestCardConfig) -> PathBuf {
        let prefix = match config
            .install_prefix
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            Some(relative) => {
                let path = Path::new(relative);
                if path.is_absolute() {
                    path.to_path_buf()
                } else {
                    self.root.join(path)
                }
            }
            None => self.root.join("tools").join("interest-card-cli"),
        };
        // Normalize separators so logs and receipts show one consistent path.
        prefix.components().collect()
    }

    fn interest_card_install_record_path(&self) -> PathBuf {
        self.root.join("data").join("interest-card-cli.json")
    }

    /// 读取一键安装记录（不存在或损坏时返回 None；状态判定只看真实探测）。
    #[allow(dead_code)]
    fn read_interest_card_install_record(&self) -> Option<InterestCardInstallRecord> {
        let text = fs::read_to_string(self.interest_card_install_record_path()).ok()?;
        serde_json::from_str(&text).ok()
    }

    /// A CLI installed by the one-click button, launched through Node.
    fn managed_interest_card_config(
        &self,
        config: &InterestCardConfig,
    ) -> Option<InterestCardConfig> {
        let script = installed_script(&self.interest_card_install_prefix(config))?;
        let node = node_program(config)?;
        let mut managed = config.clone();
        managed.program = Some(node);
        managed.prefix_args = vec![script.to_string_lossy().to_string()];
        Some(managed)
    }

    pub fn interest_card_client(&self) -> Result<InterestCardClient> {
        let config = self.interest_card_config();
        // An existing workspace-managed installation wins over host discovery,
        // so a one-click install is used immediately even without a restart.
        let managed_ok = config
            .program
            .as_deref()
            .map(str::trim)
            .unwrap_or("")
            .is_empty()
            && std::env::var(CLI_ENV)
                .map(|value| value.trim().is_empty())
                .unwrap_or(true);
        if managed_ok {
            if let Some(managed) = self.managed_interest_card_config(&config) {
                return InterestCardClient::new(&managed);
            }
        }
        InterestCardClient::new(&config)
    }

    async fn interest_card_installer_view(
        &self,
        config: &InterestCardConfig,
    ) -> InterestCardInstallerView {
        let prefix = self.interest_card_install_prefix(config);
        let npm = npm_program(config);
        let version = node_version(config).await;
        let node_available = version.is_some();
        let node_supported = version
            .as_deref()
            .and_then(parse_node_major)
            .map(|major| major >= MIN_NODE_MAJOR)
            .unwrap_or(false);
        let npm_available = npm.is_some();
        let can_install = config.enabled && node_supported && npm_available;
        let detail = if !config.enabled {
            "兴趣卡 CLI 已在配置中停用（publishers.interest_card.enabled=false），无法一键安装。"
                .to_string()
        } else if !node_available {
            format!(
                "一键安装需要 Node.js {MIN_NODE_MAJOR}+（含 npm）。请先安装 Node.js，然后回到这里点击「一键安装兴趣卡 CLI」。"
            )
        } else if !node_supported {
            format!(
                "检测到 Node.js {}，但官方兴趣卡 CLI 需要 Node.js {MIN_NODE_MAJOR}+。请升级 Node.js 后回到这里点击「一键安装兴趣卡 CLI」。",
                version.as_deref().unwrap_or("未知")
            )
        } else if !npm_available {
            "未找到 npm；请安装带 npm 的 Node.js 后重试。".to_string()
        } else {
            format!(
                "将使用 npm 从官方源 {} 安装 {} 到当前工作区的 tools 目录，不需要全局权限。",
                CLI_NPM_REGISTRY, CLI_PACKAGE
            )
        };
        InterestCardInstallerView {
            node_available,
            node_version: version,
            node_supported,
            npm_available,
            can_install,
            install_prefix: prefix.to_string_lossy().to_string(),
            detail,
        }
    }

    fn interest_cards_root(&self) -> PathBuf {
        self.root.join("interest-cards")
    }

    fn registry_path(&self) -> PathBuf {
        self.root.join("data").join("interest-cards.json")
    }

    fn read_registry(&self) -> Result<Vec<InterestCardLocal>> {
        let path = self.registry_path();
        if !path.is_file() {
            return Ok(Vec::new());
        }
        let text = fs::read_to_string(&path)?;
        if text.trim().is_empty() {
            return Ok(Vec::new());
        }
        serde_json::from_str(&text).map_err(|err| {
            FrameError::Validation(format!(
                "兴趣卡工程登记文件 {} 无法解析：{err}。请修复或移走该文件后重试。",
                path.display()
            ))
        })
    }

    fn write_registry(&self, entries: &[InterestCardLocal]) -> Result<()> {
        let path = self.registry_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let text = serde_json::to_string_pretty(entries)?;
        frameflow_core::util::atomic_write(&path, text.as_bytes())
    }

    /// 本工作区已拉取登记的兴趣卡工程（纯本地读取，不调用 CLI、不联网）。
    pub fn interest_card_local(&self) -> Result<Vec<InterestCardLocal>> {
        self.read_registry()
    }

    fn find_local(
        &self,
        entries: &[InterestCardLocal],
        project_id: &str,
    ) -> Result<InterestCardLocal> {
        entries
            .iter()
            .find(|entry| entry.project_id == project_id)
            .cloned()
            .ok_or_else(|| {
                FrameError::NotFound(format!(
                    "本工作区还没有拉取兴趣卡工程 `{project_id}`。请先调用 pull；已拉取的工程会登记在册。"
                ))
            })
    }

    fn safe_slug_id(project_id: &str) -> Result<&str> {
        let trimmed = project_id.trim();
        if trimmed.is_empty()
            || trimmed.len() > 120
            || trimmed.starts_with('.')
            || !trimmed
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        {
            return Err(FrameError::Validation(format!(
                "兴趣卡项目 ID `{project_id}` 格式无效。"
            )));
        }
        Ok(trimmed)
    }

    /// Compute a content revision over the pulled project's tracked files.
    /// Only regular non-empty-relative files are hashed; directories that the
    /// official CLI ignores (node_modules, dist*, .env*, .tmp) are skipped so
    /// the revision matches what `push` uploads.
    pub fn interest_card_revision(dir: &Path) -> Result<String> {
        fn collect(root: &Path, current: &Path, files: &mut Vec<(String, PathBuf)>) -> Result<()> {
            let mut entries: Vec<_> = fs::read_dir(current)?.filter_map(|e| e.ok()).collect();
            entries.sort_by_key(|entry| entry.file_name());
            for entry in entries {
                let name = entry.file_name();
                let name = name.to_string_lossy();
                if name == "node_modules"
                    || name == ".tmp"
                    || name == ".git"
                    || name.starts_with("dist")
                    || name.starts_with(".env")
                {
                    continue;
                }
                let path = entry.path();
                let metadata = fs::symlink_metadata(&path)?;
                if metadata.file_type().is_symlink() {
                    continue;
                }
                if metadata.is_dir() {
                    collect(root, &path, files)?;
                } else if metadata.is_file() {
                    let relative = path
                        .strip_prefix(root)
                        .unwrap_or(&path)
                        .to_string_lossy()
                        .replace('\\', "/");
                    files.push((relative, path));
                }
            }
            Ok(())
        }
        let mut files = Vec::new();
        collect(dir, dir, &mut files)?;
        files.sort_by(|a, b| a.0.cmp(&b.0));
        let mut hasher = Sha256::new();
        for (relative, path) in &files {
            hasher.update(relative.as_bytes());
            hasher.update([0]);
            let bytes = fs::read(path)?;
            hasher.update(Sha256::digest(&bytes));
            hasher.update([0]);
        }
        Ok(hex::encode(hasher.finalize())[..32].to_string())
    }

    /// List the creator's interest card projects directly from the official CLI.
    pub async fn interest_card_list(
        &self,
        keyword: Option<&str>,
        page: Option<u32>,
        page_size: Option<u32>,
    ) -> Result<InterestCardList> {
        let client = self.interest_card_client()?;
        let receipt = ensure_ok(
            client.list(keyword, page, page_size).await?,
            "读取兴趣卡列表",
        )?;
        let projects: Vec<InterestCardProject> = serde_json::from_value(
            receipt
                .data
                .get("projects")
                .cloned()
                .unwrap_or(Value::Array(Vec::new())),
        )
        .map_err(|err| FrameError::External(format!("兴趣卡 CLI 返回的项目列表无法解析：{err}")))?;
        let total = receipt
            .data
            .get("total")
            .and_then(Value::as_u64)
            .map(|v| v as usize)
            .unwrap_or(projects.len());
        Ok(InterestCardList {
            projects,
            total,
            page: receipt
                .data
                .get("page")
                .and_then(Value::as_u64)
                .unwrap_or(1) as u32,
            page_size: receipt
                .data
                .get("pageSize")
                .and_then(Value::as_u64)
                .unwrap_or(20) as u32,
            local: self.read_registry()?,
        })
    }

    /// Liveness of the interest card capability without any network request.
    pub async fn interest_card_status(&self) -> InterestCardStatus {
        let cfg = self.cfg().publishers.interest_card;
        let installer = self.interest_card_installer_view(&cfg).await;
        let base = InterestCardStatus {
            cli_available: false,
            cli_program: None,
            cli_version: None,
            enabled: cfg.enabled,
            detail: String::new(),
            projects: self.list_projects().map(|p| p.len()).unwrap_or(0),
            local_projects: self.read_registry().map(|r| r.len()).unwrap_or(0),
            docs_url: "https://developer.open-douyin.com/forum/share/post/6b13dc612b26efaf3dc88984"
                .into(),
            installer,
        };
        let can_install = base.installer.can_install;
        let Ok(client) = self.interest_card_client() else {
            return InterestCardStatus {
                detail: if cfg.enabled {
                    if can_install {
                        "未检测到兴趣卡 CLI（interest-card-cli）。点击「一键安装兴趣卡 CLI」，小芽会从官方 npm 源自动安装到当前工作区。".into()
                    } else {
                        "未检测到兴趣卡 CLI（interest-card-cli）。".into()
                    }
                } else {
                    "兴趣卡 CLI 已在配置中停用（publishers.interest_card.enabled=false）。"
                        .to_string()
                },
                ..base
            };
        };
        let program = client.program().to_string();
        match client.version().await {
            Ok(version) => InterestCardStatus {
                cli_available: true,
                cli_program: Some(program),
                cli_version: Some(version.clone()),
                detail: format!(
                    "兴趣卡 CLI {version} 就绪；授权状态由官方 CLI 管理，未读取任何凭据。"
                ),
                ..base
            },
            Err(err) => InterestCardStatus {
                cli_program: Some(program),
                detail: format!("已找到兴趣卡 CLI，但版本探测失败：{err}"),
                ..base
            },
        }
    }

    /// 一键安装官方兴趣卡 CLI：npm 从官方源把 `@open-dy/interest-card-cli@beta`
    /// 安装到当前工作区的 `tools/interest-card-cli`（无需管理员权限），随后用
    /// 官方 `version --json` 复核。不获取创作者中心授权、不写入任何凭据。
    pub async fn interest_card_install(&self) -> Result<InterestCardInstallOutcome> {
        let _guard = self.interest_card_install_lock.try_lock().map_err(|_| {
            FrameError::Conflict("兴趣卡 CLI 正在安装中，请等待当前安装完成。".into())
        })?;
        let cfg = self.interest_card_config();
        if !cfg.enabled {
            return Err(FrameError::Capability(
                "兴趣卡 CLI 已在配置中停用（publishers.interest_card.enabled=false），无法安装。"
                    .into(),
            ));
        }
        let prefix = self.interest_card_install_prefix(&cfg);
        let prefix_text = prefix.to_string_lossy().to_string();

        // 已可用（手动安装、配置指定或已一键安装）时不重复下载。
        if let Ok(client) = self.interest_card_client() {
            if let Ok(version) = client.version().await {
                let status = self.interest_card_status().await;
                return Ok(InterestCardInstallOutcome {
                    already_installed: true,
                    installed_now: false,
                    version,
                    install_prefix: prefix_text,
                    registry: CLI_NPM_REGISTRY.to_string(),
                    package: CLI_PACKAGE.to_string(),
                    receipt: None,
                    status,
                });
            }
        }

        let installer = self.interest_card_installer_view(&cfg).await;
        if !installer.can_install {
            return Err(FrameError::Capability(format!(
                "无法一键安装兴趣卡 CLI：{}",
                installer.detail
            )));
        }
        let npm = npm_program(&cfg)
            .ok_or_else(|| FrameError::Capability("未找到 npm，无法一键安装兴趣卡 CLI。".into()))?;
        fs::create_dir_all(&prefix)?;
        let output =
            npm_install_official_cli(&cfg, &npm, &prefix, Duration::from_secs(900)).await?;
        if output.timed_out {
            return Err(FrameError::External(format!(
                "安装兴趣卡 CLI 超时（`{npm}`）；安装目录 {prefix_text} 可能不完整，请关闭占用该目录的程序后重试。{}",
                short_output(&output.stderr)
            )));
        }
        if !output.success {
            let detail = short_output(&output.stderr);
            let code = output
                .code
                .map(|c| c.to_string())
                .unwrap_or_else(|| "未知".into());
            return Err(FrameError::External(format!(
                "兴趣卡 CLI 安装失败（npm 退出码 {code}）：{}。请检查网络是否能访问 {} 或稍后重试。",
                if detail.is_empty() { "npm 没有返回错误说明" } else { &detail },
                CLI_NPM_REGISTRY
            )));
        }
        // 不只看退出码：必须找到包入口，并用官方 version 命令复核版本。
        let Some(script) = installed_script(&prefix) else {
            return Err(FrameError::External(format!(
                "npm 报告安装完成，但未在 {prefix_text} 找到兴趣卡 CLI 入口（{CLI_SCRIPT_RELATIVE}）。请重试或检查 npm prefix 权限。"
            )));
        };
        let node =
            node_program(&cfg).ok_or_else(|| FrameError::Capability("未找到 Node.js。".into()))?;
        let mut managed = cfg.clone();
        managed.program = Some(node.clone());
        managed.prefix_args = vec![script.to_string_lossy().to_string()];
        let client = InterestCardClient::new(&managed)?;
        let version = client.version().await.map_err(|err| {
            FrameError::External(format!("已安装兴趣卡 CLI，但版本探测失败：{err}"))
        })?;
        let record = InterestCardInstallRecord {
            version: version.clone(),
            program: node,
            script: script.to_string_lossy().to_string(),
            install_prefix: prefix_text.clone(),
            package: CLI_PACKAGE.to_string(),
            registry: CLI_NPM_REGISTRY.to_string(),
            installed_at: now_rfc3339(),
        };
        let record_path = self.interest_card_install_record_path();
        if let Some(parent) = record_path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&record_path, serde_json::to_string_pretty(&record)?)?;
        self.store.audit(
            "interest_card.cli_installed",
            "workspace",
            "interest-card-cli",
            json!({
                "version": version,
                "install_prefix": prefix_text,
                "package": CLI_PACKAGE,
                "registry": CLI_NPM_REGISTRY,
                "npm": npm,
            }),
        )?;
        let status = self.interest_card_status().await;
        Ok(InterestCardInstallOutcome {
            already_installed: false,
            installed_now: true,
            version,
            install_prefix: prefix_text,
            registry: CLI_NPM_REGISTRY.to_string(),
            package: CLI_PACKAGE.to_string(),
            receipt: Some(json!({
                "exit_code": output.code,
                "stdout_excerpt": tail(output.stdout.trim(), 800),
                "stderr_excerpt": tail(output.stderr.trim(), 800),
            })),
            status,
        })
    }

    /// 检查官方 CLI 是否已登录（`whoami --json`，不打开浏览器，不发起授权）。
    pub async fn interest_card_whoami(&self) -> Result<Value> {
        let client = self.interest_card_client()?;
        let receipt = client.whoami().await?;
        if receipt.ok {
            Ok(
                json!({"logged_in": true, "uid": receipt.data.get("uid").cloned().unwrap_or(Value::Null)}),
            )
        } else {
            let code = receipt
                .error
                .as_ref()
                .and_then(|e| e.get("code"))
                .and_then(Value::as_str)
                .unwrap_or("");
            if matches!(code, "CARD_AUTH_EXPIRED" | "AUTH_REQUIRED") {
                Ok(json!({"logged_in": false, "reason": receipt.error}))
            } else {
                ensure_ok(receipt, "检查兴趣卡登录状态")?;
                unreachable!()
            }
        }
    }

    /// 返回官方链接授权的结果。若 CLI 要求等待用户确认，只返回其原始提示，
    /// 不阻塞、不代替用户确认。
    pub async fn interest_card_login_begin(&self) -> Result<Value> {
        let client = self.interest_card_client()?;
        let receipt = ensure_ok(client.login_begin().await?, "发起兴趣卡授权")?;
        self.store.audit(
            "interest_card.login_begin",
            "interest_card_cli",
            "creator",
            json!({"ok": receipt.ok, "command": receipt.command}),
        )?;
        let data = &receipt.data;
        let verify_url = data
            .get("verifyUrl")
            .or_else(|| data.get("url"))
            .and_then(Value::as_str)
            .map(str::to_string);
        let mut payload = json!({
            "ok": true,
            "status": data.get("status").cloned().unwrap_or(Value::Null),
            "user_message": data.get("userMessage").cloned().unwrap_or(Value::Null),
            "expires_at_text": data.get("expiresAtText").cloned().unwrap_or(Value::Null),
            "expires_in_seconds": data.get("expiresInSeconds").cloned().unwrap_or(Value::Null),
            "verify_url": verify_url.clone(),
            "url": verify_url,
            "qr_image_path": data.get("qrImagePath").cloned().unwrap_or(Value::Null),
            "previous_attempt": data.get("previousAttempt").cloned().unwrap_or(Value::Null),
        });
        // 二维码回落：官方 CLI 给的是本机 PNG 路径；读成 data URL 以在窗口内展示，
        // 不把本机路径交给 WebView 做文件访问。
        if let Some(path) = data.get("qrImagePath").and_then(Value::as_str) {
            if let Ok(bytes) = std::fs::read(path) {
                if bytes.len() <= 2 * 1024 * 1024 && bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
                    use base64::Engine;
                    payload["qr_image_data_url"] = json!(format!(
                        "data:image/png;base64,{}",
                        base64::engine::general_purpose::STANDARD.encode(bytes)
                    ));
                }
            }
        }
        Ok(payload)
    }

    async fn run_interest_card(
        &self,
        request: &InterestCardActionRequest,
    ) -> Result<(String, Value)> {
        let action = request.action.trim().to_ascii_lowercase();
        match action.as_str() {
            "list" => {
                let list = self.interest_card_list(None, None, None).await?;
                Ok((action, json!(list)))
            }
            "status" => Ok((action, json!(self.interest_card_status().await))),
            "whoami" => Ok((action, self.interest_card_whoami().await?)),
            "login" => Ok((action, self.interest_card_login_begin().await?)),
            "create" => {
                if !request.confirmed {
                    return Err(FrameError::PermissionDenied(
                        "新建兴趣卡会在抖音创作者中心创建一个新的空项目。请在核对名称后传 confirmed=true 再调用。".into(),
                    ));
                }
                let name = request
                    .name
                    .as_deref()
                    .map(str::trim)
                    .filter(|v| !v.is_empty());
                if let Some(name) = name {
                    if name.chars().count() > 20 {
                        return Err(FrameError::Validation("兴趣卡名称最多 20 个字。".into()));
                    }
                }
                let client = self.interest_card_client()?;
                let receipt = client.create_blank(name).await?;
                if !receipt.ok {
                    return Ok((action, json!({"ok": false, "error": receipt.error, "timed_out": receipt.timed_out})));
                }
                let status = receipt.data.get("status").and_then(Value::as_str).unwrap_or("");
                let project_id = receipt
                    .data
                    .get("projectId")
                    .or_else(|| receipt.data.get("project_id"))
                    .and_then(Value::as_str)
                    .map(str::to_string);
                let mut payload = json!({
                    "ok": true,
                    "status": status,
                    "project_id": project_id,
                    "project_name": receipt.data.get("projectName").cloned().unwrap_or(Value::Null),
                    "raw": receipt.data,
                });
                // 若返回 running，继续用同一 projectId 做只读状态等待，避免重复创建。
                if status == "running" {
                    if let Some(id) = project_id.clone() {
                        let follow = client.create_status(&id).await?;
                        payload["follow_up"] = json!({
                            "ok": follow.ok,
                            "status": follow.data.get("status").cloned().unwrap_or(Value::Null),
                            "raw": follow.data,
                            "error": follow.error,
                        });
                    }
                }
                self.store.audit(
                    "interest_card.create",
                    "interest_card_project",
                    project_id.as_deref().unwrap_or("unknown"),
                    json!({"status": status, "name": name}),
                )?;
                Ok((action, payload))
            }
            "pull" => {
                let project_id = request
                    .project_id
                    .as_deref()
                    .map(str::trim)
                    .filter(|v| !v.is_empty())
                    .ok_or_else(|| FrameError::Validation("拉取兴趣卡需要 project_id（项目 ID 或项目链接中的 ID）。".into()))?;
                let id = Self::safe_slug_id(project_id)?.to_string();
                let root = self.interest_cards_root();
                fs::create_dir_all(&root)?;
                let target = root.join(&id);
                if target.exists() {
                    let mut entries = target.read_dir()?.filter_map(|e| e.ok());
                    let is_empty = entries.next().is_none();
                    let known = self.read_registry()?.iter().any(|entry| entry.project_id == id);
                    if !is_empty || known {
                        return Err(FrameError::Conflict(format!(
                            "兴趣卡工程 `{id}` 已拉取到 {}。直接对它执行 status / push / verify，不要覆盖本地工程。",
                            target.display()
                        )));
                    }
                }
                let client = self.interest_card_client()?;
                let receipt = ensure_ok(client.pull(&id, &target).await?, "拉取兴趣卡工程")?;
                let name = receipt
                    .data
                    .get("projectName")
                    .and_then(Value::as_str)
                    .map(str::to_string)
                    .or_else(|| {
                        receipt
                            .data
                            .get("project")
                            .and_then(|p| p.get("name"))
                            .and_then(Value::as_str)
                            .map(str::to_string)
                    })
                    .unwrap_or_else(|| id.clone());
                let url = receipt
                    .data
                    .get("projectUrl")
                    .and_then(Value::as_str)
                    .map(str::to_string);
                let entry = InterestCardLocal {
                    project_id: id.clone(),
                    name: name.clone(),
                    dir: format!("interest-cards/{id}"),
                    url: url.clone(),
                    pulled_at: now_rfc3339(),
                    last_action: "pull".into(),
                    preview_ready: None,
                    last_result: None,
                    last_action_at: Some(now_rfc3339()),
                    verified_revision: None,
                    precheck_revision: None,
                    submitted_revision: None,
                    submitted_at: None,
                };
                let mut entries = self.read_registry()?;
                entries.retain(|current| current.project_id != id);
                entries.push(entry.clone());
                self.write_registry(&entries)?;
                let revision = Self::interest_card_revision(&target).ok();
                self.store.audit(
                    "interest_card.pull",
                    "interest_card_project",
                    &id,
                    json!({"name": name, "revision": revision}),
                )?;
                Ok((
                    action,
                    json!({
                        "project": entry,
                        "revision": revision,
                        "raw": receipt.data,
                    }),
                ))
            }
            "push" | "verify" | "dev" | "publish-config" | "precheck" | "review-status" | "rebuild" => {
                let project_id = request
                    .project_id
                    .as_deref()
                    .map(str::trim)
                    .filter(|v| !v.is_empty())
                    .ok_or_else(|| FrameError::Validation(format!("`{action}` 需要 project_id。")))?;
                let entries = self.read_registry()?;
                let entry = self.find_local(&entries, project_id)?;
                let dir = self.root.join(&entry.dir);
                if !dir.is_dir() {
                    return Err(FrameError::NotFound(format!(
                        "兴趣卡工程 `{project_id}` 的本地目录 {} 不存在。请检查工作区是否被移动或删除。",
                        dir.display()
                    )));
                }
                let client = self.interest_card_client()?;
                let receipt = match action.as_str() {
                    "push" => client.push(&dir, request.message.as_deref()).await?,
                    "verify" => client.verify(&dir, request.full).await?,
                    "dev" => {
                        // 先 `dev restart` 再 `dev status`，两步都原样回传。
                        let restart = client.dev_restart(&dir).await?;
                        let receipt = ensure_ok(restart, "重启兴趣卡沙箱开发服务")?;
                        let status = client.dev_status(&dir).await?;
                        let preview_ready = dev_preview_ready(&receipt.data).or_else(|| dev_preview_ready(&status.data));
                        let payload = json!({
                            "restart": receipt.data,
                            "status": status.data,
                            "ok": true,
                        });
                        let mut entries = entries;
                        self.touch_local(&mut entries, project_id, "dev restart", preview_ready, Some(payload.clone()))?;
                        let revision = Self::interest_card_revision(&dir).ok();
                        self.store.audit(
                            "interest_card.dev",
                            "interest_card_project",
                            project_id,
                            json!({"preview_ready": preview_ready}),
                        )?;
                        return Ok((
                            action.clone(),
                            json!({
                                "project_id": project_id,
                                "revision": revision,
                                "restart": payload["restart"],
                                "status": payload["status"],
                                "ok": true,
                            }),
                        ));
                    }
                    "publish-config" => client.publish_config(&dir).await?,
                    "precheck" => client.precheck(&dir).await?,
                    "review-status" => client.review_status(&dir).await?,
                    _ => return Err(FrameError::Validation(format!("未知兴趣卡动作 `{action}`。"))),
                };
                self.record_action(project_id, &action, &receipt)?;
                if !receipt.ok {
                    return Ok((
                        action.clone(),
                        json!({
                            "ok": false,
                            "project_id": project_id,
                            "data": receipt.data,
                            "error": receipt.error,
                            "timed_out": receipt.timed_out,
                            "revision": Self::interest_card_revision(&dir).ok(),
                        }),
                    ));
                }
                Ok((action.clone(), json!({
                    "ok": true,
                    "project_id": project_id,
                    "data": receipt.data,
                    "revision": Self::interest_card_revision(&dir).ok(),
                    "raw": receipt_meta(&receipt),
                })))
            }
            "status-detail" | "local" => {
                let project_id = request
                    .project_id
                    .as_deref()
                    .map(str::trim)
                    .filter(|v| !v.is_empty())
                    .ok_or_else(|| FrameError::Validation("查询本地兴趣卡需要 project_id。".into()))?;
                let entries = self.read_registry()?;
                let entry = self.find_local(&entries, project_id)?;
                let dir = self.root.join(&entry.dir);
                if !dir.is_dir() {
                    return Err(FrameError::NotFound(format!("本地目录 {} 不存在。", dir.display())));
                }
                let client = self.interest_card_client()?;
                let receipt = client.status(&dir).await?;
                Ok((
                    action,
                    json!({
                        "ok": receipt.ok,
                        "status": receipt.data,
                        "error": receipt.error,
                        "local": entry,
                        "revision": Self::interest_card_revision(&dir).ok(),
                    }),
                ))
            }
            "rename" => {
                let project_id = request
                    .project_id
                    .as_deref()
                    .map(str::trim)
                    .filter(|v| !v.is_empty())
                    .ok_or_else(|| FrameError::Validation("改名需要 project_id。".into()))?;
                let name = request
                    .name
                    .as_deref()
                    .map(str::trim)
                    .filter(|v| !v.is_empty())
                    .ok_or_else(|| FrameError::Validation("兴趣卡名称不能为空。".into()))?;
                if name.chars().count() > 20 {
                    return Err(FrameError::Validation("兴趣卡名称最多 20 个字。".into()));
                }
                let entries = self.read_registry()?;
                let entry = self.find_local(&entries, project_id)?;
                let dir = self.root.join(&entry.dir);
                let client = self.interest_card_client()?;
                let receipt = ensure_ok(client.rename(&dir, name).await?, "兴趣卡改名")?;
                let mut entries = entries;
                if let Some(item) = entries.iter_mut().find(|item| item.project_id == project_id) {
                    item.name = name.to_string();
                    item.last_action = "rename".into();
                    item.last_action_at = Some(now_rfc3339());
                    item.last_result = Some(receipt.data.clone());
                }
                self.write_registry(&entries)?;
                Ok((action, json!({"ok": true, "project_id": project_id, "data": receipt.data})))
            }
            "submit" => {
                let project_id = request
                    .project_id
                    .as_deref()
                    .map(str::trim)
                    .filter(|v| !v.is_empty())
                    .ok_or_else(|| FrameError::Validation("提交送审需要 project_id。".into()))?;
                if !request.confirmed {
                    return Err(FrameError::PermissionDenied(
                        "提交送审会把它送往抖音平台审核（对外动作）。请先核对版本、名称和简介，再传 confirmed=true 并附上已核对的 confirmed_revision。".into(),
                    ));
                }
                let entries = self.read_registry()?;
                let entry = self.find_local(&entries, project_id)?;
                let dir = self.root.join(&entry.dir);
                if !dir.is_dir() {
                    return Err(FrameError::NotFound(format!("本地目录 {} 不存在。", dir.display())));
                }
                let revision = Self::interest_card_revision(&dir)?;
                let supplied = request.confirmed_revision.as_deref().unwrap_or("");
                if supplied.trim().is_empty() {
                    return Err(FrameError::Validation(
                        "提交送审需要 confirmed_revision，值为你已核对的本地工程版本哈希。".into(),
                    ));
                }
                if supplied != revision {
                    return Err(FrameError::Conflict(format!(
                        "本地兴趣卡工程在核对后已变化（当前版本 {revision}，确认版本 {supplied}）。请重新核对后再提交。"
                    )));
                }
                let client = self.interest_card_client()?;
                let receipt = client.publish_submit(&dir).await?;
                self.record_action(project_id, "submit", &receipt)?;
                self.store.audit(
                    "interest_card.submit",
                    "interest_card_project",
                    project_id,
                    json!({"ok": receipt.ok, "revision": revision, "error": receipt.error}),
                )?;
                Ok((
                    action,
                    json!({
                        "ok": receipt.ok,
                        "project_id": project_id,
                        "confirmed_revision": revision,
                        "data": receipt.data,
                        "error": receipt.error,
                        "timed_out": receipt.timed_out,
                        "note": "回执只代表已向平台提交或由平台拒绝；是否通过审核、何时上线以创作者中心为准。",
                    }),
                ))
            }
            "open" => {
                let project_id = request
                    .project_id
                    .as_deref()
                    .map(str::trim)
                    .filter(|v| !v.is_empty())
                    .ok_or_else(|| FrameError::Validation("打开项目链接需要 project_id。".into()))?;
                let entries = self.read_registry()?;
                let entry = self.find_local(&entries, project_id)?;
                let dir = self.root.join(&entry.dir);
                let client = self.interest_card_client()?;
                let url = client.open_url(&dir).await?;
                Ok((action, json!({"url": url})))
            }
            other => Err(FrameError::Validation(format!(
                "未知兴趣卡动作 `{other}`。可用：list、create、pull、status、rename、push、verify、dev、publish-config、precheck、submit、review-status、open。"
            ))),
        }
    }

    fn touch_local(
        &self,
        entries: &mut Vec<InterestCardLocal>,
        project_id: &str,
        action: &str,
        preview_ready: Option<bool>,
        result: Option<Value>,
    ) -> Result<()> {
        if let Some(item) = entries
            .iter_mut()
            .find(|item| item.project_id == project_id)
        {
            item.last_action = action.to_string();
            item.last_action_at = Some(now_rfc3339());
            if preview_ready.is_some() {
                item.preview_ready = preview_ready;
            }
            item.last_result = result;
        }
        self.write_registry(entries)
    }

    fn record_action(&self, project_id: &str, action: &str, receipt: &CardReceipt) -> Result<()> {
        let mut entries = self.read_registry()?;
        // 记录动作时的本地版本；后续内容变化后，旧的校验/预检/提交结论自动失效。
        let revision = entries
            .iter()
            .find(|item| item.project_id == project_id)
            .map(|item| self.root.join(&item.dir))
            .filter(|dir| dir.is_dir())
            .and_then(|dir| Self::interest_card_revision(&dir).ok());
        if let Some(item) = entries
            .iter_mut()
            .find(|item| item.project_id == project_id)
        {
            item.last_action = action.to_string();
            item.last_action_at = Some(now_rfc3339());
            item.last_result = Some(json!({
                "ok": receipt.ok,
                "data": receipt.data,
                "error": receipt.error,
                "timed_out": receipt.timed_out,
            }));
            if receipt.ok {
                match action {
                    "verify" if revision.is_some() => item.verified_revision = revision,
                    "precheck" if revision.is_some() => item.precheck_revision = revision,
                    "submit" if revision.is_some() => {
                        item.submitted_revision = revision;
                        item.submitted_at = Some(now_rfc3339());
                    }
                    _ => {}
                }
            }
        }
        self.write_registry(&entries)
    }

    /// 统一入口：按 action 分派兴趣卡操作，不经过视频项目模型。
    pub async fn interest_card_action(&self, request: InterestCardActionRequest) -> Result<Value> {
        let (action, payload) = self.run_interest_card(&request).await?;
        Ok(json!({"action": action, "result": payload}))
    }
}

fn receipt_meta(receipt: &CardReceipt) -> Value {
    json!({"command": receipt.command, "exit_code": receipt.exit_code})
}

fn dev_preview_ready(data: &Value) -> Option<bool> {
    data.get("previewReady")
        .or_else(|| data.get("preview_ready"))
        .and_then(Value::as_bool)
        .or_else(|| {
            data.get("response")
                .and_then(|response| {
                    response
                        .get("previewReady")
                        .or_else(|| response.get("preview_ready"))
                })
                .and_then(Value::as_bool)
        })
}

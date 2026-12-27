//! Protocol client for the Jianying (剪映) MCP server, e.g. the official
//! `@capcut/jianying-mcp@0.8.118` package launched through the configured
//! program and args.
//!
//! This module only speaks MCP discovery (`initialize` /
//! `notifications/initialized` / `tools/list`) and, when explicitly requested,
//! an allow-listed `tools/call`. It never invents business calls, and write /
//! paid tools require both `request_write = true` and
//! `jianying.allow_write_tools = true` in configuration.
//!
//! Transport is STDIO with newline-delimited JSON-RPC (not Content-Length).
//! stderr is drained continuously into a bounded tail buffer so a chatty child
//! can never block on a full pipe and its last diagnostics can be included in
//! errors.

use frameflow_core::config::JianyingConfig;
use frameflow_core::error::{FrameError, Result};
use frameflow_core::util::{head, tail};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::process::ExitStatus;
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, ChildStdout};
use tokio::task::JoinHandle;
use tokio::time::Instant;

/// MCP protocol revision requested during `initialize`.
const PROTOCOL_VERSION: &str = "2025-06-18";
/// Keep at most this many characters of stderr in memory.
const STDERR_KEEP_CHARS: usize = 32 * 1024;
/// How much stderr to attach to error messages.
const STDERR_REPORT_CHARS: usize = 4000;
/// How long to wait for the server to exit after stdin EOF before forcing it.
const GRACEFUL_CLOSE: Duration = Duration::from_secs(3);
const DEFAULT_STARTUP_TIMEOUT_SECS: u64 = 45;
const DEFAULT_CALL_TIMEOUT_SECS: u64 = 180;
const MAX_TOOL_PAGES: usize = 1024;

/// One tool described by the server's `tools/list` response.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct JianyingTool {
    pub name: String,
    pub description: String,
    /// From `annotations.readOnlyHint`; missing annotations mean "not read-only".
    pub read_only_hint: bool,
    pub input_schema: Value,
}

/// Result of an MCP discovery handshake. Only tool metadata is returned; no
/// business tool is invoked to produce it.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct JianyingDiscovery {
    pub server_info: Value,
    pub protocol_version: String,
    pub tools: Vec<JianyingTool>,
}

/// MCP STDIO client for one configured program + args pair.
#[derive(Debug, Clone)]
pub struct JianyingClient {
    program: String,
    args: Vec<String>,
    allow_write: bool,
    startup_timeout: Duration,
    startup_timeout_secs: u64,
    call_timeout: Duration,
    call_timeout_secs: u64,
}

impl JianyingClient {
    /// Build a client from configuration. A disabled integration or a missing
    /// program yields `FrameError::Capability`.
    pub fn new(config: &JianyingConfig) -> Result<Self> {
        if !config.enabled {
            return Err(FrameError::Capability(
                "剪映 MCP 未启用（jianying.enabled=false）。如需仅做只读发现，请设置 jianying.enabled=true，并配置 jianying.program / jianying.args（官方包：@capcut/jianying-mcp@0.8.118，通过 npx 启动）。".into(),
            ));
        }
        let program = config
            .program
            .as_deref()
            .map(str::trim)
            .filter(|program| !program.is_empty())
            .ok_or_else(|| {
                FrameError::Capability(
                    "未配置剪映 MCP 启动程序。请设置 jianying.program 与 jianying.args（例如 program=\"npx\"，args=[\"-y\",\"--registry=https://registry.npmjs.org/\",\"@capcut/jianying-mcp@0.8.118\"]；Windows 默认经 cmd.exe /d /c 启动）。".into(),
                )
            })?
            .to_string();
        // Zero values come from a partially deserialized config section; fall
        // back to the documented defaults instead of timing out immediately.
        let startup_timeout_secs = if config.startup_timeout_secs == 0 {
            DEFAULT_STARTUP_TIMEOUT_SECS
        } else {
            config.startup_timeout_secs
        };
        let call_timeout_secs = if config.call_timeout_secs == 0 {
            DEFAULT_CALL_TIMEOUT_SECS
        } else {
            config.call_timeout_secs
        };
        Ok(Self {
            program,
            args: config.args.clone(),
            allow_write: config.allow_write_tools,
            startup_timeout: Duration::from_secs(startup_timeout_secs),
            startup_timeout_secs,
            call_timeout: Duration::from_secs(call_timeout_secs),
            call_timeout_secs,
        })
    }

    /// Whether configuration explicitly allows non-read-only tools.
    pub fn allow_write_tools(&self) -> bool {
        self.allow_write
    }

    /// Open one handshaked session for a multi-call workflow (for example a
    /// Jianying speech task plus its progress checks and export). Closing a
    /// one-shot client between those calls used to interrupt the remote job.
    pub async fn open(&self) -> Result<JianyingSession> {
        let mut session = self.spawn_session()?;
        let deadline = Instant::now() + self.startup_timeout;
        let startup_secs = self.startup_timeout_secs;
        let ready: Result<Vec<JianyingTool>> = async {
            session.initialize(deadline, startup_secs).await?;
            session.list_tools(deadline, startup_secs).await
        }
        .await;
        match ready {
            Ok(tools) => Ok(JianyingSession {
                session,
                tools,
                allow_write: self.allow_write,
                call_timeout: self.call_timeout,
                call_timeout_secs: self.call_timeout_secs,
            }),
            Err(err) => {
                session.shutdown(false).await;
                Err(err)
            }
        }
    }

    /// Start the configured server and perform `initialize` →
    /// `notifications/initialized` → `tools/list` (following `nextCursor`).
    /// The child process is closed when discovery finishes. No business tool
    /// is ever called here.
    pub async fn discover(&self) -> Result<JianyingDiscovery> {
        let mut session = self.spawn_session()?;
        let deadline = Instant::now() + self.startup_timeout;
        let startup_secs = self.startup_timeout_secs;
        let outcome: Result<JianyingDiscovery> = async {
            let init = session.initialize(deadline, startup_secs).await?;
            let protocol_version = init
                .get("protocolVersion")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|version| !version.is_empty())
                .ok_or_else(|| {
                    FrameError::External(format!(
                        "剪映 MCP initialize 响应缺少 protocolVersion（收到：{}）。",
                        head(&init.to_string(), 300)
                    ))
                })?
                .to_string();
            let tools = session.list_tools(deadline, startup_secs).await?;
            let server_info = init.get("serverInfo").cloned().unwrap_or(Value::Null);
            Ok(JianyingDiscovery {
                server_info,
                protocol_version,
                tools,
            })
        }
        .await;
        session.shutdown(outcome.is_ok()).await;
        outcome
    }

    /// Perform a fresh handshake, look the tool up in `tools/list`, enforce
    /// read-only annotations, then send exactly one `tools/call`.
    ///
    /// A non-read-only tool is only callable when `request_write = true` AND
    /// `config.allow_write_tools = true`; otherwise `PermissionDenied` is
    /// returned without ever sending the call. The complete JSON-RPC `result`
    /// is returned on success; `result.isError = true` becomes
    /// `FrameError::External` with a summary of the content texts.
    pub async fn call_tool(
        &self,
        tool: &str,
        arguments: Value,
        request_write: bool,
    ) -> Result<Value> {
        let mut session = self.spawn_session()?;
        let startup_deadline = Instant::now() + self.startup_timeout;
        let startup_secs = self.startup_timeout_secs;
        let call_timeout = self.call_timeout;
        let call_secs = self.call_timeout_secs;
        let allow_write = self.allow_write;
        let outcome: Result<Value> = async {
            // A fresh session for every call; initialize first so the server
            // reaches the initialized state before any request.
            let _ = session.initialize(startup_deadline, startup_secs).await?;
            let tools = session.list_tools(startup_deadline, startup_secs).await?;
            let entry = tools.iter().find(|candidate| candidate.name == tool).ok_or_else(|| {
                FrameError::NotFound(format!(
                    "剪映 MCP 未提供工具 `{tool}`（tools/list 共发现 {} 个工具）。",
                    tools.len()
                ))
            })?;
            if !entry.read_only_hint && !(request_write && allow_write) {
                return Err(FrameError::PermissionDenied(format!(
                    "剪映 MCP 工具 `{tool}` 不是只读工具，已拒绝调用且未发送 tools/call。写/消耗型工具需要调用方 request_write=true 且配置 jianying.allow_write_tools=true（当前 request_write={request_write}，allow_write_tools={allow_write}）。"
                )));
            }
            let call_deadline = Instant::now() + call_timeout;
            let result = session
                .request(
                    "tools/call",
                    json!({ "name": tool, "arguments": arguments }),
                    call_deadline,
                    call_secs,
                )
                .await
                .map_err(|err| match err {
                    // Preserve the typed variant while adding which tool the
                    // failed/timed-out call belonged to.
                    FrameError::External(message) => {
                        FrameError::External(format!("剪映 MCP 工具 `{tool}` 调用失败：{message}"))
                    }
                    other => other,
                })?;
            if result.get("isError").and_then(Value::as_bool) == Some(true) {
                return Err(FrameError::External(format!(
                    "剪映 MCP 工具 `{tool}` 返回工具级错误（isError=true）：{}",
                    summarize_tool_error(&result)
                )));
            }
            Ok(result)
        }
        .await;
        session.shutdown(outcome.is_ok()).await;
        outcome
    }

    fn spawn_session(&self) -> Result<Session> {
        let mut command = crate::process::hidden_command(&self.program);
        command
            .args(&self.args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        let mut child = command.spawn().map_err(|err| {
            FrameError::External(format!(
                "无法启动剪映 MCP 程序 `{}`：{err}。请检查 jianying.program / jianying.args 配置以及 Node.js/npx 是否可用。",
                self.program
            ))
        })?;

        let stdin: Option<ChildStdin> = child.stdin.take();
        let stdout: Option<ChildStdout> = child.stdout.take();
        let stderr = child.stderr.take();
        let (Some(stdin), Some(stdout), Some(stderr)) = (stdin, stdout, stderr) else {
            // `spawn_session` is synchronous; start_kill is the non-async
            // variant, and kill_on_drop covers reaping.
            let _ = child.start_kill();
            return Err(FrameError::External(
                "无法为剪映 MCP 子进程建立 stdin/stdout/stderr 管道。".into(),
            ));
        };

        // Continuously drain stderr on a background task; keep only a bounded
        // tail so the pipe never fills and memory stays bounded.
        let stderr_buffer: Arc<Mutex<String>> = Arc::new(Mutex::new(String::new()));
        let buffer_for_task = Arc::clone(&stderr_buffer);
        let stderr_task: JoinHandle<()> = tokio::spawn(async move {
            let mut reader = BufReader::new(stderr);
            let mut line: Vec<u8> = Vec::new();
            loop {
                line.clear();
                match reader.read_until(b'\n', &mut line).await {
                    Ok(0) => break,
                    Ok(_) => {
                        let chunk = String::from_utf8_lossy(&line);
                        let mut guard = buffer_for_task
                            .lock()
                            .unwrap_or_else(|poisoned| poisoned.into_inner());
                        guard.push_str(&chunk);
                        let count = guard.chars().count();
                        if count > STDERR_KEEP_CHARS {
                            let skip = count - STDERR_KEEP_CHARS;
                            *guard = guard.chars().skip(skip).collect();
                        }
                    }
                    Err(_) => break,
                }
            }
        });

        Ok(Session {
            child,
            stdin: Some(stdin),
            stdout: BufReader::new(stdout),
            stderr_buffer,
            stderr_task: Some(stderr_task),
            next_id: 1,
            exit_status: None,
            terminated: false,
        })
    }
}

/// One live MCP STDIO session. Requests are strictly serial: send one request,
/// then read stdout lines until its response arrives (notifications and
/// unrelated response IDs are ignored).
struct Session {
    child: Child,
    stdin: Option<ChildStdin>,
    stdout: BufReader<ChildStdout>,
    stderr_buffer: Arc<Mutex<String>>,
    stderr_task: Option<JoinHandle<()>>,
    next_id: u64,
    exit_status: Option<ExitStatus>,
    terminated: bool,
}

/// A live, validated MCP connection. Requests are serial; callers must not
/// issue a replacement write after a timeout or an outcome-unknown receipt.
pub struct JianyingSession {
    session: Session,
    tools: Vec<JianyingTool>,
    allow_write: bool,
    call_timeout: Duration,
    call_timeout_secs: u64,
}

impl JianyingSession {
    pub fn allows_write(&self) -> bool {
        self.allow_write
    }
    pub fn has_tool(&self, name: &str) -> bool {
        self.tools.iter().any(|tool| tool.name == name)
    }
    /// Send one permitted MCP tool call and preserve tool-level receipts.
    /// Dialogue workflows must inspect structured refusals (for example a
    /// `resumeAction` for a switch confirmation); `call` keeps its legacy
    /// isError-as-Err contract for simple callers.
    pub async fn call_raw(
        &mut self,
        tool: &str,
        arguments: Value,
        request_write: bool,
    ) -> Result<Value> {
        if !arguments.is_object() {
            return Err(FrameError::Validation(
                "剪映工具参数必须是 JSON 对象。".into(),
            ));
        }
        let entry = self
            .tools
            .iter()
            .find(|item| item.name == tool)
            .ok_or_else(|| FrameError::NotFound(format!("剪映 MCP 未提供工具 `{tool}`。")))?;
        if !entry.read_only_hint && !(request_write && self.allow_write) {
            return Err(FrameError::PermissionDenied(format!(
                "剪映 MCP 工具 `{tool}` 是写入/消耗型工具，需要配置 jianying.allow_write_tools=true 并明确允许本次写入。"
            )));
        }
        let deadline = Instant::now() + self.call_timeout;
        let result = self
            .session
            .request(
                "tools/call",
                json!({"name": tool, "arguments": arguments}),
                deadline,
                self.call_timeout_secs,
            )
            .await
            .map_err(|err| match err {
                FrameError::External(message) => {
                    FrameError::External(format!("剪映 MCP 工具 `{tool}` 调用失败：{message}"))
                }
                other => other,
            })?;
        Ok(result)
    }

    pub async fn call(
        &mut self,
        tool: &str,
        arguments: Value,
        request_write: bool,
    ) -> Result<Value> {
        let result = self.call_raw(tool, arguments, request_write).await?;
        if result.get("isError").and_then(Value::as_bool) == Some(true) {
            return Err(FrameError::External(format!(
                "剪映 MCP 工具 `{tool}` 返回错误：{}",
                summarize_tool_error(&result)
            )));
        }
        Ok(result)
    }
    pub async fn close(mut self) {
        self.session.shutdown(true).await;
    }
}

impl Session {
    fn stderr_tail(&self) -> String {
        let guard = self
            .stderr_buffer
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        tail(guard.trim(), STDERR_REPORT_CHARS).to_string()
    }

    fn stderr_suffix(&self) -> String {
        let text = self.stderr_tail();
        if text.is_empty() {
            "；stderr 无输出".to_string()
        } else {
            format!("；stderr 尾段：{text}")
        }
    }

    fn exit_code(&self) -> Option<i32> {
        self.exit_status.as_ref().and_then(|status| status.code())
    }

    async fn send_value(
        &mut self,
        message: &Value,
        deadline: Instant,
        method: &str,
        timeout_secs: u64,
    ) -> Result<()> {
        let mut line = serde_json::to_string(message).map_err(|err| {
            FrameError::External(format!(
                "无法序列化剪映 MCP JSON-RPC 消息 `{method}`：{err}"
            ))
        })?;
        line.push('\n');
        if self.stdin.is_none() {
            let suffix = self.stderr_suffix();
            return Err(FrameError::External(format!(
                "剪映 MCP 的 stdin 已关闭，无法发送 `{method}`{suffix}"
            )));
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        let write_result = {
            let stdin = self.stdin.as_mut().expect("stdin checked above");
            let bytes = line.as_bytes();
            tokio::time::timeout(remaining, async move {
                stdin.write_all(bytes).await?;
                stdin.flush().await?;
                Ok::<(), std::io::Error>(())
            })
            .await
        };
        match write_result {
            Ok(Ok(())) => Ok(()),
            Ok(Err(err)) => {
                self.terminate().await;
                let suffix = self.stderr_suffix();
                Err(FrameError::External(format!(
                    "向剪映 MCP 发送 `{method}` 失败（stdin 可能已断开）：{err}{suffix}"
                )))
            }
            Err(_) => Err(self.timeout_error(method, timeout_secs).await),
        }
    }

    async fn request(
        &mut self,
        method: &str,
        params: Value,
        deadline: Instant,
        timeout_secs: u64,
    ) -> Result<Value> {
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1);
        let message = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params,
        });
        self.send_value(&message, deadline, method, timeout_secs)
            .await?;
        self.read_response(id, method, deadline, timeout_secs).await
    }

    async fn notify(&mut self, method: &str, deadline: Instant, timeout_secs: u64) -> Result<()> {
        let message = json!({ "jsonrpc": "2.0", "method": method });
        self.send_value(&message, deadline, method, timeout_secs)
            .await
    }

    async fn initialize(&mut self, deadline: Instant, timeout_secs: u64) -> Result<Value> {
        let params = json!({
            "protocolVersion": PROTOCOL_VERSION,
            "capabilities": {},
            "clientInfo": {
                "name": "frameflow",
                "version": env!("CARGO_PKG_VERSION"),
            },
        });
        let result = self
            .request("initialize", params, deadline, timeout_secs)
            .await?;
        // Notification: no id, no response expected.
        self.notify("notifications/initialized", deadline, timeout_secs)
            .await?;
        Ok(result)
    }

    async fn list_tools(
        &mut self,
        deadline: Instant,
        timeout_secs: u64,
    ) -> Result<Vec<JianyingTool>> {
        let mut tools: Vec<JianyingTool> = Vec::new();
        let mut cursor: Option<String> = None;
        let mut seen_cursors: HashSet<String> = HashSet::new();
        for _page in 0..MAX_TOOL_PAGES {
            let params = match &cursor {
                Some(cursor) => json!({ "cursor": cursor }),
                None => json!({}),
            };
            let result = self
                .request("tools/list", params, deadline, timeout_secs)
                .await?;
            let Some(items) = result.get("tools").and_then(Value::as_array) else {
                let suffix = self.stderr_suffix();
                return Err(FrameError::External(format!(
                    "剪映 MCP tools/list 响应缺少 result.tools 数组{suffix}"
                )));
            };
            for item in items {
                tools.push(parse_tool(item)?);
            }
            let next = result
                .get("nextCursor")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|cursor| !cursor.is_empty())
                .map(str::to_string);
            match next {
                Some(next) => {
                    if !seen_cursors.insert(next.clone()) {
                        return Err(FrameError::External(format!(
                            "剪映 MCP tools/list 返回了重复的 nextCursor `{next}`，已停止分页。"
                        )));
                    }
                    cursor = Some(next);
                }
                None => return Ok(tools),
            }
        }
        Err(FrameError::External(format!(
            "剪映 MCP tools/list 分页超过 {MAX_TOOL_PAGES} 页，已停止。"
        )))
    }

    async fn read_response(
        &mut self,
        expected_id: u64,
        method: &str,
        deadline: Instant,
        timeout_secs: u64,
    ) -> Result<Value> {
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(self.timeout_error(method, timeout_secs).await);
            }
            let mut buffer: Vec<u8> = Vec::new();
            let read =
                tokio::time::timeout(remaining, self.stdout.read_until(b'\n', &mut buffer)).await;
            let count = match read {
                Err(_) => return Err(self.timeout_error(method, timeout_secs).await),
                Ok(Err(err)) => {
                    self.terminate().await;
                    let suffix = self.stderr_suffix();
                    return Err(FrameError::External(format!(
                        "读取剪映 MCP stdout 失败（等待 `{method}` 响应）：{err}{suffix}"
                    )));
                }
                Ok(Ok(count)) => count,
            };
            if count == 0 {
                return Err(self.eof_error(method).await);
            }
            let text = String::from_utf8_lossy(&buffer);
            let line = text.trim();
            if line.is_empty() {
                continue;
            }
            let value: Value = match serde_json::from_str(line) {
                Ok(value) => value,
                Err(err) => {
                    self.terminate().await;
                    let suffix = self.stderr_suffix();
                    return Err(FrameError::External(format!(
                        "剪映 MCP stdout 出现非 JSON-RPC 行（等待 `{method}` 响应，解析失败：{err}）：{}{suffix}",
                        head(line, 300)
                    )));
                }
            };
            let Some(object) = value.as_object() else {
                self.terminate().await;
                let suffix = self.stderr_suffix();
                return Err(FrameError::External(format!(
                    "剪映 MCP stdout 的 JSON 行不是 JSON-RPC 对象（等待 `{method}` 响应）：{}{suffix}",
                    head(line, 300)
                )));
            };
            match object.get("id") {
                // No id: a notification (e.g. notifications/message or
                // notifications/tools/list_changed). Ignore while waiting.
                None => continue,
                Some(Value::Null) => {
                    // id:null responses are protocol-level errors (for example
                    // parse errors with no matching request id).
                    if let Some(error) = object.get("error") {
                        if !error.is_null() {
                            return Err(jsonrpc_error(method, error));
                        }
                    }
                    continue;
                }
                Some(id_value) => {
                    if id_value.as_u64() != Some(expected_id) {
                        // Response to some other/unexpected id: ignore.
                        continue;
                    }
                    if let Some(error) = object.get("error") {
                        if !error.is_null() {
                            return Err(jsonrpc_error(method, error));
                        }
                    }
                    return match object.get("result") {
                        Some(result) => Ok(result.clone()),
                        None => {
                            let suffix = self.stderr_suffix();
                            Err(FrameError::External(format!(
                                "剪映 MCP 对 `{method}` 的响应既没有 result 也没有 error{suffix}"
                            )))
                        }
                    };
                }
            }
        }
    }

    async fn timeout_error(&mut self, method: &str, timeout_secs: u64) -> FrameError {
        self.terminate().await;
        let suffix = self.stderr_suffix();
        let guidance = if method == "tools/call" {
            "已终止剪映 MCP 子进程；若这是写操作或消耗积分的调用，结果可能未知，请先核对原任务/工程，不要自动重试。"
        } else {
            "已终止剪映 MCP 子进程。"
        };
        FrameError::External(format!(
            "剪映 MCP 请求 `{method}` 超时（{timeout_secs} 秒）。{guidance}{suffix}"
        ))
    }

    async fn eof_error(&mut self, method: &str) -> FrameError {
        self.terminate().await;
        let code = self
            .exit_code()
            .map(|code| code.to_string())
            .unwrap_or_else(|| "未知".to_string());
        let suffix = self.stderr_suffix();
        FrameError::External(format!(
            "剪映 MCP 进程在等待 `{method}` 响应时提前退出或关闭了 stdout（退出码 {code}）。{suffix}"
        ))
    }

    /// Best-effort graceful exit: close stdin, wait a few seconds, then force
    /// terminate the process (and its tree on Windows).
    async fn shutdown(&mut self, graceful: bool) {
        if graceful {
            // Dropping ChildStdin closes the pipe and sends EOF to the server.
            self.stdin = None;
            if !self.terminated && self.exit_status.is_none() {
                match tokio::time::timeout(GRACEFUL_CLOSE, self.child.wait()).await {
                    Ok(Ok(status)) => {
                        self.exit_status = Some(status);
                        self.terminated = true;
                    }
                    _ => self.terminate().await,
                }
            } else {
                self.terminated = true;
            }
        } else {
            self.terminate().await;
        }
        if let Some(mut task) = self.stderr_task.take() {
            if tokio::time::timeout(Duration::from_millis(1000), &mut task)
                .await
                .is_err()
            {
                task.abort();
                let _ = task.await;
            }
        }
    }

    /// Kill the child process (and, on Windows, its whole process tree) and
    /// reap it so no orphan holds pipes open.
    async fn terminate(&mut self) {
        if self.terminated {
            return;
        }
        self.stdin = None;
        #[cfg(windows)]
        {
            if let Some(pid) = self.child.id() {
                let pid_text = pid.to_string();
                // Direct spawn of the system utility; never a shell string.
                let mut command = crate::process::hidden_command("taskkill");
                let _ = command
                    .args(["/PID", pid_text.as_str(), "/T", "/F"])
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status()
                    .await;
            }
        }
        let _ = self.child.kill().await;
        if self.exit_status.is_none() {
            if let Ok(Ok(status)) =
                tokio::time::timeout(Duration::from_secs(2), self.child.wait()).await
            {
                self.exit_status = Some(status);
            }
        }
        self.terminated = true;
    }
}

fn jsonrpc_error(method: &str, error: &Value) -> FrameError {
    let code = error
        .get("code")
        .map(|code| code.to_string())
        .unwrap_or_else(|| "未知".to_string());
    let message = error
        .get("message")
        .and_then(Value::as_str)
        .unwrap_or("未提供错误消息");
    let data = error
        .get("data")
        .filter(|data| !data.is_null())
        .map(|data| format!("；data：{}", tail(&data.to_string(), 600)))
        .unwrap_or_default();
    FrameError::External(format!(
        "剪映 MCP JSON-RPC 错误（请求 `{method}`）：code {code}，message：{message}{data}"
    ))
}

fn parse_tool(item: &Value) -> Result<JianyingTool> {
    let name = item
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .ok_or_else(|| {
            FrameError::External(format!(
                "剪映 MCP tools/list 返回了缺少 name 的工具项：{}",
                head(&item.to_string(), 200)
            ))
        })?
        .to_string();
    let description = item
        .get("description")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let input_schema = item.get("inputSchema").cloned().unwrap_or(Value::Null);
    let read_only_hint = item
        .pointer("/annotations/readOnlyHint")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    Ok(JianyingTool {
        name,
        description,
        read_only_hint,
        input_schema,
    })
}

/// Short, bounded summary of a tool-level error (`result.isError = true`):
/// concatenate content text items, falling back to structuredContent.
fn summarize_tool_error(result: &Value) -> String {
    let mut pieces: Vec<String> = Vec::new();
    if let Some(items) = result.get("content").and_then(Value::as_array) {
        for item in items {
            if let Some(text) = item.get("text").and_then(Value::as_str) {
                let trimmed = text.trim();
                if !trimmed.is_empty() {
                    pieces.push(trimmed.to_string());
                }
            }
        }
    }
    if pieces.is_empty() {
        if let Some(structured) = result.get("structuredContent") {
            if !structured.is_null() {
                let detail = structured
                    .get("error")
                    .or_else(|| structured.get("message"))
                    .map(|value| value.to_string())
                    .unwrap_or_else(|| structured.to_string());
                if !detail.trim().is_empty() {
                    pieces.push(detail);
                }
            }
        }
    }
    if pieces.is_empty() {
        return "工具未返回错误详情（isError=true）。".to_string();
    }
    let joined = pieces.join("\n");
    tail(&joined, 1500).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_tool_annotations_and_defaults() {
        let tool = parse_tool(&json!({
            "name": "list_projects",
            "description": "List projects",
            "inputSchema": {"type": "object"},
            "annotations": {"readOnlyHint": true}
        }))
        .unwrap();
        assert_eq!(tool.name, "list_projects");
        assert_eq!(tool.description, "List projects");
        assert!(tool.read_only_hint);
        assert_eq!(tool.input_schema["type"], "object");

        let write =
            parse_tool(&json!({"name": "create_project", "annotations": {"readOnlyHint": false}}))
                .unwrap();
        assert!(!write.read_only_hint);
        assert_eq!(write.description, "");
        assert!(write.input_schema.is_null());

        // Missing annotations must default to non-read-only.
        let unknown = parse_tool(&json!({"name": "mystery"})).unwrap();
        assert!(!unknown.read_only_hint);
    }

    #[test]
    fn summarises_tool_error_content_text() {
        let result = json!({
            "isError": true,
            "content": [{"type": "text", "text": "something failed"}, {"type": "text", "text": "second line"}],
            "structuredContent": {"error": "ignored when text exists"}
        });
        let summary = summarize_tool_error(&result);
        assert!(summary.contains("something failed"));
        assert!(summary.contains("second line"));
        let structured_only =
            json!({"isError": true, "structuredContent": {"error": "structured boom"}});
        assert!(summarize_tool_error(&structured_only).contains("structured boom"));
    }
}

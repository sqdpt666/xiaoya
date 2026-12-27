//! Protocol-level tests for `JianyingClient` against a temporary fake
//! JSON-RPC STDIO server (Node.js). No real Jianying MCP package, client,
//! project, draft, account or points are touched.

use frameflow_adapters::jianying::JianyingClient;
use frameflow_core::config::JianyingConfig;
use frameflow_core::FrameError;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use tempfile::TempDir;

const SCRIPT: &str = r##"'use strict';
const fs = require('fs');
const readline = require('readline');
const logPath = process.argv[2];
const mode = process.argv[3] || 'normal';
function log(entry) {
  try { fs.appendFileSync(logPath, JSON.stringify(entry) + '\n'); } catch (_) {}
}
log({ event: 'started', pid: process.pid, mode: mode });
process.stderr.write('mock-jianying stderr: diagnostic-tail-marker\n');
const send = (obj) => process.stdout.write(JSON.stringify(obj) + '\n');
const rl = readline.createInterface({ input: process.stdin, crlfDelay: Infinity });
let initialized = false;
rl.on('line', (line) => {
  const trimmed = line.trim();
  if (!trimmed) return;
  let msg;
  try {
    msg = JSON.parse(trimmed);
  } catch (err) {
    log({ event: 'bad_line', line: trimmed });
    return;
  }
  log({ event: 'recv', message: msg });
  if (msg.method === 'initialize') {
    if (mode === 'hang_init') {
      process.stderr.write('mock startup is hanging\n');
      return;
    }
    // A notification before the response must be ignored by the client.
    send({ jsonrpc: '2.0', method: 'notifications/message', params: { level: 'info', data: 'mock hello' } });
    send({
      jsonrpc: '2.0',
      id: msg.id,
      result: {
        protocolVersion: '2025-06-18',
        capabilities: { tools: { listChanged: true } },
        serverInfo: { name: 'mock-jianying', version: '0.0.1' },
        instructions: 'mock instructions'
      }
    });
    return;
  }
  if (msg.method === 'notifications/initialized') {
    initialized = true;
    log({ event: 'initialized' });
    return;
  }
  if (msg.method === 'tools/list') {
    const cursor = msg.params && msg.params.cursor;
    let result;
    if (!cursor) {
      result = {
        tools: [
          {
            name: 'list_projects',
            description: 'List local projects',
            inputSchema: { type: 'object', properties: { query: { type: 'string' } } },
            annotations: { readOnlyHint: true }
          },
          {
            name: 'create_project',
            description: 'Create a blank project',
            inputSchema: { type: 'object', properties: { kind: { type: 'string' } } },
            annotations: { readOnlyHint: false, destructiveHint: false }
          }
        ],
        nextCursor: 'page-2'
      };
    } else if (cursor === 'page-2') {
      result = {
        tools: [
          { name: 'export_video', description: 'Export video', inputSchema: { type: 'object' }, annotations: { readOnlyHint: false } },
          { name: 'mystery_tool', description: 'No annotations at all', inputSchema: { type: 'object' } },
          { name: 'fail_tool', description: 'Always tool-error', inputSchema: { type: 'object' }, annotations: { readOnlyHint: true } },
          { name: 'slow_tool', description: 'Never answers', inputSchema: { type: 'object' }, annotations: { readOnlyHint: true } },
          { name: 'exit_tool', description: 'Exits mid call', inputSchema: { type: 'object' }, annotations: { readOnlyHint: true } }
        ]
      };
    } else {
      result = { tools: [] };
    }
    // Notification before the response must be ignored by the client.
    send({ jsonrpc: '2.0', method: 'notifications/tools/list_changed' });
    send({ jsonrpc: '2.0', id: msg.id, result: result });
    return;
  }
  if (msg.method === 'tools/call') {
    const name = msg.params && msg.params.name;
    const args = msg.params && msg.params.arguments;
    if (name === 'fail_tool') {
      send({
        jsonrpc: '2.0',
        id: msg.id,
        result: {
          isError: true,
          content: [{ type: 'text', text: 'mock tool failure: quota exceeded' }],
          structuredContent: { error: 'quota exceeded' }
        }
      });
      return;
    }
    if (name === 'slow_tool') {
      process.stderr.write('slow_tool is now hanging\n');
      send({ jsonrpc: '2.0', method: 'notifications/progress', params: { progress: 1 } });
      return;
    }
    if (name === 'exit_tool') {
      process.stderr.write('fatal-mock-detail: backend exploded\n');
      setTimeout(() => process.exit(3), 80);
      return;
    }
    send({ jsonrpc: '2.0', method: 'notifications/progress', params: { progress: 1 } });
    send({
      jsonrpc: '2.0',
      id: msg.id,
      result: {
        content: [{ type: 'text', text: 'called ' + name }],
        structuredContent: { echo: args, tool: name },
        isError: false
      }
    });
    return;
  }
  if (msg.id !== undefined) {
    send({ jsonrpc: '2.0', id: msg.id, error: { code: -32601, message: 'Method not found: ' + msg.method } });
  }
});
rl.on('close', () => {
  log({ event: 'eof', initialized: initialized });
  setTimeout(() => process.exit(0), 5);
});
"##;

struct Env {
    _dir: TempDir,
    script: PathBuf,
    log: PathBuf,
    mode: String,
}

fn setup(mode: &str) -> Env {
    let dir = tempfile::tempdir().unwrap();
    let script = dir.path().join("mock_jianying_mcp.js");
    std::fs::write(&script, SCRIPT).unwrap();
    let log = dir.path().join("rpc.jsonl");
    Env {
        _dir: dir,
        script,
        log,
        mode: mode.to_string(),
    }
}

fn client(env: &Env, allow_write: bool, startup_secs: u64, call_secs: u64) -> JianyingClient {
    let config = JianyingConfig {
        enabled: true,
        program: Some("node".to_string()),
        args: vec![
            env.script.to_string_lossy().to_string(),
            env.log.to_string_lossy().to_string(),
            env.mode.clone(),
        ],
        startup_timeout_secs: startup_secs,
        call_timeout_secs: call_secs,
        allow_write_tools: allow_write,
    };
    JianyingClient::new(&config).expect("mock node program configuration is valid")
}

fn entries(env: &Env) -> Vec<Value> {
    std::fs::read_to_string(&env.log)
        .unwrap_or_default()
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .collect()
}

fn messages(env: &Env) -> Vec<Value> {
    entries(env)
        .into_iter()
        .filter(|entry| entry["event"] == "recv")
        .map(|entry| entry["message"].clone())
        .collect()
}

fn tool_calls(env: &Env) -> Vec<Value> {
    messages(env)
        .into_iter()
        .filter(|message| message["method"] == "tools/call")
        .collect()
}

fn started_pid(env: &Env) -> u64 {
    entries(env)
        .into_iter()
        .find(|entry| entry["event"] == "started")
        .and_then(|entry| entry["pid"].as_u64())
        .expect("mock server logged its pid")
}

fn pid_alive(pid: u64) -> bool {
    let probe = format!(
        "try {{ process.kill({pid}, 0); console.log('ALIVE'); }} catch (err) {{ console.log('DEAD'); }}"
    );
    let output = std::process::Command::new("node")
        .args(["-e", &probe])
        .output()
        .expect("node can run a process-existence probe");
    String::from_utf8_lossy(&output.stdout).contains("ALIVE")
}

#[tokio::test]
async fn discover_performs_handshake_paginates_and_closes_cleanly() {
    let env = setup("normal");
    let discovery = client(&env, false, 10, 10).discover().await.unwrap();
    assert_eq!(discovery.protocol_version, "2025-06-18");
    assert_eq!(discovery.server_info["name"], "mock-jianying");
    assert_eq!(discovery.server_info["version"], "0.0.1");
    let names: Vec<&str> = discovery
        .tools
        .iter()
        .map(|tool| tool.name.as_str())
        .collect();
    assert_eq!(
        names,
        vec![
            "list_projects",
            "create_project",
            "export_video",
            "mystery_tool",
            "fail_tool",
            "slow_tool",
            "exit_tool"
        ]
    );
    let list = &discovery.tools[0];
    assert_eq!(list.description, "List local projects");
    assert!(list.read_only_hint);
    assert_eq!(list.input_schema["properties"]["query"]["type"], "string");
    let create = &discovery.tools[1];
    assert_eq!(create.description, "Create a blank project");
    assert!(!create.read_only_hint);
    let mystery = discovery
        .tools
        .iter()
        .find(|tool| tool.name == "mystery_tool")
        .unwrap();
    assert!(
        !mystery.read_only_hint,
        "missing annotations must default to false"
    );
    let export = discovery
        .tools
        .iter()
        .find(|tool| tool.name == "export_video")
        .unwrap();
    assert!(!export.read_only_hint);
    assert_eq!(export.input_schema["type"], "object");

    let msgs = messages(&env);
    assert_eq!(
        msgs.len(),
        4,
        "initialize, initialized, two tools/list pages: {msgs:?}"
    );
    let init = &msgs[0];
    assert_eq!(init["jsonrpc"], "2.0");
    assert_eq!(init["id"], 1);
    assert_eq!(init["method"], "initialize");
    assert_eq!(init["params"]["protocolVersion"], "2025-06-18");
    assert_eq!(init["params"]["clientInfo"]["name"], "frameflow");
    assert_eq!(
        init["params"]["clientInfo"]["version"],
        env!("CARGO_PKG_VERSION")
    );
    assert_eq!(init["params"]["capabilities"], json!({}));

    let initialized_notification = &msgs[1];
    assert_eq!(
        initialized_notification["method"],
        "notifications/initialized"
    );
    assert!(
        initialized_notification.get("id").is_none(),
        "initialized is a notification without id"
    );
    assert_eq!(initialized_notification["jsonrpc"], "2.0");

    let first_page = &msgs[2];
    assert_eq!(first_page["id"], 2);
    assert_eq!(first_page["method"], "tools/list");
    assert_eq!(first_page["params"], json!({}));
    let second_page = &msgs[3];
    assert_eq!(second_page["id"], 3);
    assert_eq!(second_page["method"], "tools/list");
    assert_eq!(second_page["params"], json!({"cursor": "page-2"}));

    assert!(
        tool_calls(&env).is_empty(),
        "discovery must not call business tools"
    );
    let log = entries(&env);
    assert_eq!(
        log.last().unwrap()["event"],
        "eof",
        "stdin was closed and the server saw EOF"
    );
    assert_eq!(log.last().unwrap()["initialized"], true);
    assert!(!pid_alive(started_pid(&env)), "server exited after EOF");
}

#[tokio::test]
async fn read_only_tool_call_returns_full_result_and_passes_arguments() {
    let env = setup("normal");
    let result = client(&env, false, 10, 10)
        .call_tool(
            "list_projects",
            json!({"query": "demo", "pageSize": 5}),
            false,
        )
        .await
        .expect("read-only tool is allowed without the write switch");
    assert_eq!(result["isError"], false);
    assert_eq!(result["content"][0]["text"], "called list_projects");
    assert_eq!(result["structuredContent"]["tool"], "list_projects");
    assert_eq!(
        result["structuredContent"]["echo"],
        json!({"query": "demo", "pageSize": 5})
    );

    let msgs = messages(&env);
    let methods: Vec<&str> = msgs
        .iter()
        .map(|message| message["method"].as_str().unwrap_or(""))
        .collect();
    assert_eq!(
        methods,
        vec![
            "initialize",
            "notifications/initialized",
            "tools/list",
            "tools/list",
            "tools/call"
        ]
    );
    let ids: Vec<u64> = msgs
        .iter()
        .filter_map(|message| message.get("id").and_then(Value::as_u64))
        .collect();
    assert_eq!(
        ids,
        vec![1, 2, 3, 4],
        "JSON-RPC ids are monotonic and unique"
    );
    let call = &tool_calls(&env)[0];
    assert_eq!(call["params"]["name"], "list_projects");
    assert_eq!(
        call["params"]["arguments"],
        json!({"query": "demo", "pageSize": 5})
    );
    let log = entries(&env);
    assert_eq!(log.last().unwrap()["event"], "eof");
    assert!(!pid_alive(started_pid(&env)));
}

#[tokio::test]
async fn write_tools_are_denied_by_default_and_never_sent() {
    // Default config: request_write=true alone is not enough.
    let env = setup("normal");
    let error = client(&env, false, 10, 10)
        .call_tool("create_project", json!({"kind": "editor"}), true)
        .await
        .expect_err("write tool must be denied while allow_write_tools=false");
    match &error {
        FrameError::PermissionDenied(message) => {
            assert!(message.contains("create_project"), "{message}");
            assert!(message.contains("request_write=true"), "{message}");
            assert!(message.contains("allow_write_tools=true"), "{message}");
        }
        other => panic!("expected PermissionDenied, got {other:?}"),
    }
    assert!(
        tool_calls(&env).is_empty(),
        "a denied call must never reach tools/call"
    );
    let msgs = messages(&env);
    assert_eq!(
        msgs.iter()
            .filter(|message| message["method"] == "tools/list")
            .count(),
        2,
        "the handshake ran and validated annotations"
    );

    // Even with the config switch on, request_write=false still denies writes.
    let env = setup("normal");
    let error = client(&env, true, 10, 10)
        .call_tool("create_project", json!({"kind": "editor"}), false)
        .await
        .expect_err("request_write=false must deny write tools even when config allows them");
    assert!(
        matches!(error, FrameError::PermissionDenied(_)),
        "got {error:?}"
    );
    assert!(tool_calls(&env).is_empty());

    // Both switches off for a write tool.
    let env2 = setup("normal");
    let error = client(&env2, false, 10, 10)
        .call_tool("export_video", json!({}), false)
        .await
        .expect_err("write tools with both switches off must be denied");
    assert!(
        matches!(error, FrameError::PermissionDenied(_)),
        "got {error:?}"
    );
    assert!(tool_calls(&env2).is_empty());

    // Tools without annotations are treated as non-read-only.
    let env = setup("normal");
    let error = client(&env, false, 10, 10)
        .call_tool("mystery_tool", json!({}), true)
        .await
        .expect_err("missing readOnlyHint defaults to false and is denied");
    assert!(
        matches!(error, FrameError::PermissionDenied(_)),
        "got {error:?}"
    );
    assert!(tool_calls(&env).is_empty());
}

#[tokio::test]
async fn write_tool_is_allowed_only_with_config_switch_and_request_write() {
    let env = setup("normal");
    let result = client(&env, true, 10, 10)
        .call_tool(
            "create_project",
            json!({"kind": "editor", "name": "mock"}),
            true,
        )
        .await
        .expect("both switches on allows the write tool");
    assert_eq!(result["content"][0]["text"], "called create_project");
    assert_eq!(result["structuredContent"]["tool"], "create_project");
    assert_eq!(result["structuredContent"]["echo"]["kind"], "editor");
    assert_eq!(result["structuredContent"]["echo"]["name"], "mock");
    let calls = tool_calls(&env);
    assert_eq!(calls.len(), 1, "exactly one tools/call is sent");
    assert_eq!(calls[0]["params"]["name"], "create_project");
    assert_eq!(
        calls[0]["params"]["arguments"],
        json!({"kind": "editor", "name": "mock"})
    );
    assert_eq!(entries(&env).last().unwrap()["event"], "eof");

    // Missing annotations also become callable only with both switches on.
    let env = setup("normal");
    let result = client(&env, true, 10, 10)
        .call_tool("mystery_tool", json!({"anything": true}), true)
        .await
        .expect("unannotated tool is non-read-only but allowed with both switches");
    assert_eq!(result["structuredContent"]["tool"], "mystery_tool");
    assert_eq!(tool_calls(&env).len(), 1);
    assert_eq!(entries(&env).last().unwrap()["event"], "eof");
}

#[tokio::test]
async fn unknown_tool_is_rejected_without_any_tools_call() {
    let env = setup("normal");
    let error = client(&env, true, 10, 10)
        .call_tool("does_not_exist", json!({}), true)
        .await
        .expect_err("unknown tools must not be invoked");
    match &error {
        FrameError::NotFound(message) => {
            assert!(message.contains("does_not_exist"), "{message}");
            assert!(
                message.contains("7"),
                "reports how many tools were discovered: {message}"
            );
        }
        other => panic!("expected NotFound, got {other:?}"),
    }
    assert!(tool_calls(&env).is_empty());
}

#[tokio::test]
async fn tool_level_is_error_becomes_external_error_with_content_summary() {
    let env = setup("normal");
    let error = client(&env, false, 10, 10)
        .call_tool("fail_tool", json!({"x": 1}), false)
        .await
        .expect_err("result.isError=true must not be returned as success");
    match &error {
        FrameError::External(message) => {
            assert!(message.contains("fail_tool"), "{message}");
            assert!(message.contains("isError=true"), "{message}");
            assert!(
                message.contains("mock tool failure: quota exceeded"),
                "{message}"
            );
        }
        other => panic!("expected External, got {other:?}"),
    }
    let calls = tool_calls(&env);
    assert_eq!(calls.len(), 1, "tool-level errors are not retried");
    assert_eq!(calls[0]["params"]["name"], "fail_tool");
}

#[tokio::test]
async fn call_timeout_kills_the_server_and_reports_diagnostics() {
    let env = setup("normal");
    let pid = {
        // The server logs its pid as soon as it starts; give the spawn a
        // moment by running the timeout call and inspecting the log after.
        let client = client(&env, false, 10, 1);
        let started = Instant::now();
        let error = client
            .call_tool("slow_tool", json!({}), false)
            .await
            .expect_err("a hanging tools/call must time out");
        let elapsed = started.elapsed();
        assert!(
            elapsed >= Duration::from_millis(800),
            "should wait for the call timeout, took {elapsed:?}"
        );
        assert!(
            elapsed < Duration::from_secs(6),
            "the hang must be cut short, took {elapsed:?}"
        );
        match &error {
            FrameError::External(message) => {
                assert!(
                    message.contains("slow_tool"),
                    "error names the tool: {message}"
                );
                assert!(message.contains("超时"), "{message}");
                assert!(message.contains("tools/call"), "{message}");
                assert!(message.contains("stderr 尾段"), "{message}");
                assert!(message.contains("diagnostic-tail-marker"), "{message}");
                assert!(message.contains("slow_tool is now hanging"), "{message}");
                assert!(message.contains("不要自动重试"), "{message}");
            }
            other => panic!("expected External timeout error, got {other:?}"),
        }
        started_pid(&env)
    };
    // The fake server would otherwise hang forever: it must be dead now.
    assert!(!pid_alive(pid), "timed-out server process was terminated");
    let calls = tool_calls(&env);
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0]["params"]["name"], "slow_tool");
}

#[tokio::test]
async fn startup_timeout_kills_a_hanging_initialize() {
    let env = setup("hang_init");
    let client = client(&env, false, 1, 10);
    let started = Instant::now();
    let error = client
        .discover()
        .await
        .expect_err("hanging initialize must time out");
    let elapsed = started.elapsed();
    assert!(
        elapsed >= Duration::from_millis(800),
        "waited for startup timeout, took {elapsed:?}"
    );
    assert!(
        elapsed < Duration::from_secs(6),
        "startup timeout must cut the hang short, took {elapsed:?}"
    );
    match &error {
        FrameError::External(message) => {
            assert!(message.contains("initialize"), "{message}");
            assert!(message.contains("超时"), "{message}");
            assert!(message.contains("diagnostic-tail-marker"), "{message}");
            assert!(message.contains("mock startup is hanging"), "{message}");
        }
        other => panic!("expected External startup timeout, got {other:?}"),
    }
    let pid = started_pid(&env);
    assert!(
        !pid_alive(pid),
        "server hung during initialize was terminated"
    );
    let msgs = messages(&env);
    assert_eq!(msgs.len(), 1);
    assert_eq!(msgs[0]["method"], "initialize");
}

#[tokio::test]
async fn server_exit_during_call_reports_stderr_tail_and_exit_code() {
    let env = setup("normal");
    let client = client(&env, false, 10, 10);
    let started = Instant::now();
    let error = client
        .call_tool("exit_tool", json!({}), false)
        .await
        .expect_err("EOF before a response must be an error");
    let elapsed = started.elapsed();
    assert!(
        elapsed < Duration::from_secs(5),
        "EOF is detected promptly, took {elapsed:?}"
    );
    match &error {
        FrameError::External(message) => {
            assert!(message.contains("exit_tool"), "{message}");
            assert!(
                message.contains("fatal-mock-detail: backend exploded"),
                "{message}"
            );
            assert!(message.contains("退出码 3"), "{message}");
        }
        other => panic!("expected External EOF error, got {other:?}"),
    }
    assert!(!pid_alive(started_pid(&env)));
    assert_eq!(tool_calls(&env).len(), 1);
}

#[test]
fn configuration_errors_and_spawn_failure_are_diagnostic() {
    let disabled = JianyingConfig {
        enabled: false,
        ..JianyingConfig::default()
    };
    match JianyingClient::new(&disabled) {
        Err(FrameError::Capability(message)) => {
            assert!(message.contains("jianying.enabled=true"), "{message}");
            assert!(message.contains("jianying.program"), "{message}");
        }
        other => panic!("expected Capability, got {other:?}"),
    }
    let no_program = JianyingConfig {
        enabled: true,
        program: None,
        ..JianyingConfig::default()
    };
    match JianyingClient::new(&no_program) {
        Err(FrameError::Capability(message)) => {
            assert!(message.contains("jianying.program"), "{message}");
            assert!(message.contains("@capcut/jianying-mcp"), "{message}");
        }
        other => panic!("expected Capability, got {other:?}"),
    }
    let blank_program = JianyingConfig {
        enabled: true,
        program: Some("  ".into()),
        ..JianyingConfig::default()
    };
    assert!(matches!(
        JianyingClient::new(&blank_program),
        Err(FrameError::Capability(_))
    ));

    let temp = tempfile::tempdir().unwrap();
    let missing = temp.path().join("definitely-not-a-real-mcp-program.exe");
    let config = JianyingConfig {
        enabled: true,
        program: Some(missing.to_string_lossy().to_string()),
        args: vec![],
        startup_timeout_secs: 2,
        call_timeout_secs: 2,
        allow_write_tools: false,
    };
    let client = JianyingClient::new(&config).unwrap();
    assert!(!client.allow_write_tools());
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let error = runtime
        .block_on(client.discover())
        .expect_err("spawn failure must be an error");
    match error {
        FrameError::External(message) => {
            assert!(message.contains("无法启动剪映 MCP 程序"), "{message}");
            assert!(message.contains("jianying.program"), "{message}");
        }
        other => panic!("expected External, got {other:?}"),
    }
}

#[test]
fn allow_write_tools_reflects_configuration() {
    let env = setup("normal");
    assert!(!client(&env, false, 10, 10).allow_write_tools());
    assert!(client(&env, true, 10, 10).allow_write_tools());
    // Defaults used by the application keep write tools disabled.
    let default = JianyingConfig::default();
    assert!(!default.allow_write_tools);
}

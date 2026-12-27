//! Protocol-level checks against a local Node MCP double. No real client,
//! Jianying account or points are involved. The native PATH is deliberately
//! reduced to the test program so a missed approval/poll cannot leak outside.
use frameflow_adapters::{
    jianying::JianyingClient,
    jianying_tts::{receipt, synthesize_voice},
};
use frameflow_core::config::JianyingConfig;
use serde_json::{json, Value};

const SCRIPT: &str = r#"
const fs = require('fs'), rl = require('readline');
const log = process.argv[2], mode = process.argv[3] || 'ok';
const send = x => process.stdout.write(JSON.stringify(x) + '\n');
const append = x => fs.appendFileSync(log, JSON.stringify(x) + '\n');
const tools = ['create_project','open_project','get_agent_sessions','submit_task','get_task','export_video'];
let created = false, submitted = false, gotTask = 0, exported = false;
let sessionReads = 0;
rl.createInterface({input: process.stdin}).on('line', line => {
  if (!line.trim()) return;
  const m = JSON.parse(line); append({method: m.method, params: m.params});
  if (m.method === 'initialize') { send({jsonrpc:'2.0', id:m.id, result:{protocolVersion:'2025-06-18',capabilities:{},serverInfo:{name:'mock'}}}); return; }
  if (m.method === 'notifications/initialized') return;
  if (m.method === 'tools/list') { send({jsonrpc:'2.0',id:m.id,result:{tools:tools.map(name => ({name,description:'',inputSchema:{type:'object'},annotations:{readOnlyHint:name==='get_task'}}))}}); return; }
  if (m.method !== 'tools/call') return;
  const {name, arguments: a} = m.params;
  const result = v => ({content:[{type:'text',text:JSON.stringify(v)}],structuredContent:v,isError:false});
  if (name === 'create_project') { created = true; send({jsonrpc:'2.0',id:m.id,result:result(mode==='login'?{accepted:false,code:'login_required',message:'请登录'} : {status:'created',projectId:'mock-project'})}); return; }
  if (name === 'open_project') { send({jsonrpc:'2.0',id:m.id,result:result(mode==='switch'?{accepted:false,code:'project_switch_required',userGuidance:{message:'切草稿需要同意'}}:{ready:true,projectId:a.projectId})}); return; }
  if (name === 'get_agent_sessions') { sessionReads++; if (mode==='session-warmup' && sessionReads < 3) { send({jsonrpc:'2.0',id:m.id,result:{isError:true,content:[{type:'text',text:'Jianying PC HTTP 409: agent_sessions_unavailable'}]}}); return; } if (mode==='session-refused') { send({jsonrpc:'2.0',id:m.id,result:{isError:true,content:[{type:'text',text:'session query rejected permanently'}]}}); return; } send({jsonrpc:'2.0',id:m.id,result:result({context:{contextVersion:'v1'},boundAgentSessionId:'session-1'})}); return; }
  if (name === 'submit_task') { if (mode==='submit-timeout') return; if (submitted) append({duplicateSubmit: true}); submitted = true; send({jsonrpc:'2.0',id:m.id,result:result({status:'running',terminal:false,taskId:'task-1'})}); return; }
  if (name === 'get_task') {
    gotTask++; const pending = mode==='silent' || (mode==='pending' && gotTask < 3);
    const state = pending ? {status:'running',terminal:false,events:[{message:'生成中'}]} : mode==='failed' ? {status:'failed',terminal:true,failure:{message:'未生成'}} : mode==='script' ? {status:'needs_input',terminal:false,interactions:[{kind:'script',voices:[{value:'v1',label:'女声'}],interactionId:'i1'}]} : {status:'completed',terminal:true,lastMessage:'完成'};
    send({jsonrpc:'2.0',id:m.id,result:result({taskId:'task-1',...state})}); return;
  }
  if (name === 'export_video') {
    if (created && submitted && !exported) { exported = true; if (mode==='keep') return; }
    if (mode === 'export-reject') { send({jsonrpc:'2.0',id:m.id,result:result({accepted:false,code:'export_audio_unavailable',message:'不支持音频导出'})}); return; }
    const file = a.directory + '/speech.mp3'; fs.writeFileSync(file, Buffer.from('ID3mock-audio'));
    send({jsonrpc:'2.0',id:m.id,result:result({status:'completed',terminal:true,projectId:a.projectId,artifacts:[{kind:'audio',status:'ready',path:file,mimeType:'audio/mpeg',bytes:14}]})}); return;
  }
});
"#;

fn setup(mode: &str) -> (tempfile::TempDir, JianyingConfig, std::path::PathBuf) {
    let d = tempfile::tempdir().unwrap();
    let script = d.path().join("mock.cjs");
    std::fs::write(&script, SCRIPT).unwrap();
    let log = d.path().join("rpc.jsonl");
    let cfg = JianyingConfig {
        enabled: true,
        program: Some("node".into()),
        args: vec![
            script.to_string_lossy().into(),
            log.to_string_lossy().into(),
            mode.into(),
        ],
        startup_timeout_secs: 10,
        call_timeout_secs: 30,
        allow_write_tools: true,
    };
    (d, cfg, log)
}

fn calls(log: &std::path::Path, tool: &str) -> Vec<Value> {
    std::fs::read_to_string(log)
        .unwrap_or_default()
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|m| m["method"] == "tools/call" && m["params"]["name"] == tool)
        .map(|m| m["params"]["arguments"].clone())
        .collect()
}

#[tokio::test]
async fn persistent_session_polls_pending_task_and_exports_one_audio() {
    let (d, cfg, log) = setup("pending");
    let output = d.path().join("output.audio");
    let value = synthesize_voice(&cfg, "你好，世界。", &output, Some("温柔女声"))
        .await
        .unwrap();
    assert_eq!(value["task_id"], "task-1");
    assert_eq!(value["voice"], "温柔女声");
    assert_eq!(std::fs::read(&output).unwrap(), b"ID3mock-audio");
    assert_eq!(calls(&log, "submit_task").len(), 1);
    assert_eq!(calls(&log, "get_task").len(), 3);
    let submit = &calls(&log, "submit_task")[0];
    assert!(submit["user_request"]
        .as_str()
        .unwrap()
        .contains("你好，世界。"));
    assert_eq!(submit["projectId"], "mock-project");
    assert_eq!(submit["contextVersion"], "v1");
    assert_eq!(calls(&log, "export_video").len(), 1);
    let ex = &calls(&log, "export_video")[0];
    assert_eq!(ex["outputs"], json!(["audio"]));
    assert_eq!(ex["confirmed"], true);
    assert!(!calls(&log, "create_project").is_empty() && calls(&log, "open_project").len() == 1);
    assert!(!std::fs::read_to_string(&log)
        .unwrap()
        .contains("duplicateSubmit"));
}

#[tokio::test]
async fn session_warmup_retries_same_project_then_generates() {
    let (d, cfg, log) = setup("session-warmup");
    let output = d.path().join("output.audio");
    let value = synthesize_voice(&cfg, "唤醒后配音。", &output, None)
        .await
        .unwrap();
    assert_eq!(value["task_id"], "task-1");
    assert_eq!(calls(&log, "create_project").len(), 1);
    assert_eq!(calls(&log, "open_project").len(), 1);
    assert_eq!(calls(&log, "get_agent_sessions").len(), 3);
    let sessions = calls(&log, "get_agent_sessions");
    assert!(sessions.iter().all(|v| v["projectId"] == "mock-project"
        && v["hostConversationId"] == sessions[0]["hostConversationId"]));
    assert_eq!(calls(&log, "submit_task").len(), 1);
    assert_eq!(calls(&log, "export_video").len(), 1);
    assert_eq!(std::fs::read(&output).unwrap(), b"ID3mock-audio");
}

#[tokio::test]
async fn refused_or_pending_generation_never_exports() {
    for mode in [
        "login",
        "switch",
        "script",
        "failed",
        "export-reject",
        "session-refused",
    ] {
        let (d, cfg, log) = setup(mode);
        assert!(
            synthesize_voice(&cfg, "测试", &d.path().join("o.audio"), None)
                .await
                .is_err(),
            "{mode}"
        );
        assert_eq!(
            calls(&log, "submit_task").len(),
            if ["login", "switch", "session-refused"].contains(&mode) {
                0
            } else {
                1
            },
            "{mode}"
        );
        if ["login", "switch", "script", "failed", "session-refused"].contains(&mode) {
            assert!(calls(&log, "export_video").is_empty());
        }
        assert_eq!(calls(&log, "create_project").len(), 1, "{mode}");
    }
}

#[tokio::test]
async fn write_switch_and_explicit_request_guard_remain_required() {
    let (d, mut cfg, log) = setup("ok");
    cfg.allow_write_tools = false;
    assert!(
        synthesize_voice(&cfg, "测试", &d.path().join("o.audio"), None)
            .await
            .is_err()
    );
    assert!(!log.exists());
    let (_d, cfg, log) = setup("ok");
    let mut live = JianyingClient::new(&cfg).unwrap().open().await.unwrap();
    assert!(live.call("create_project", json!({}), false).await.is_err());
    assert!(calls(&log, "create_project").is_empty());
    live.close().await;
}

#[test]
fn receipts_never_treat_saved_paths_as_audio_proof() {
    let v = receipt(json!({"structuredContent":{"status":"completed","terminal":true, "artifacts":[{"kind":"audio","status":"failed","path":"C:/missing.mp3","message":"导出失败"}]}}), None).unwrap();
    assert!(v.audio_path().is_none());
    assert!(v.message.contains("没有可交付的音频"));
    let v = receipt(json!({"structuredContent":{"status":"needs_input", "interactions":[{"kind":"script","voices":[{"label":"清新女声","value":"voice-id"}]}]}}), None).unwrap();
    assert_eq!(v.voices[0]["label"], "清新女声");
    assert_eq!(v.status, "needs_user");
}

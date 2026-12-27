//! Official-contract doubles for the re-entrant confirmation workflow. No
//! signed-in desktop, paid generation, or human UI input is involved here.
use frameflow_adapters::{
    jianying::JianyingClient,
    jianying_voice_job::{advance, after_export_open, normalize, public_view, response},
};
use frameflow_core::{config::JianyingConfig, error::FrameError};
use serde_json::{json, Value};
use std::{path::Path, time::Duration};

const MOCK: &str = r#"
const fs = require('fs'), rl = require('readline');
const log=process.argv[2], mode=process.argv[3]; const send=x=>process.stdout.write(JSON.stringify(x)+'\n'); const calls=[];
let submitted=0, exportCount=0, answers=0, switches=0, queries=0;
const evidence=()=>fs.writeFileSync(log,JSON.stringify({calls,switches,answers,exports:exportCount}));
const result=v=>({content:[{type:'text',text:JSON.stringify(v)}],structuredContent:v,isError:false});
const tools=['create_and_submit_task','get_task','export_video','respond_interaction','open_project','cancel_task','get_jianying_state'];
rl.createInterface({input:process.stdin}).on('line',line=>{
 if(!line.trim())return; const m=JSON.parse(line);
 if(m.method==='initialize'){send({jsonrpc:'2.0',id:m.id,result:{protocolVersion:'2025-06-18',capabilities:{},serverInfo:{name:'mock'}}});return;}
 if(m.method==='notifications/initialized')return;
  if(m.method==='tools/list'){send({jsonrpc:'2.0',id:m.id,result:{tools:tools.map(n=>({name:n,description:'',inputSchema:{type:'object'},annotations:{readOnlyHint:n==='get_task'||n==='get_jianying_state'}}))}});return;}
  if(m.method!=='tools/call')return; const n=m.params.name,a=m.params.arguments; calls.push({name:n,args:a}); evidence();
  const ok=v=>send({jsonrpc:'2.0',id:m.id,result:result(v)});
  if(n==='get_jianying_state')return ok({kind:'editor',ready:true,projectId:'other-draft'});
 if(n==='create_and_submit_task'){
   if(mode==='switch'||mode==='cancel-switch'){
     if(switches===0)return ok({accepted:false,code:'project_switch_required',projectId:'new-draft',resumeAction:{tool:'open_project',arguments:{kind:'editor',projectId:'new-draft',hostConversationId:a.hostConversationId,confirmed:true,switchFromProjectId:'old-draft'}},blockedRequest:{tool:'create_and_submit_task',arguments:a},userGuidance:{code:'project_switch_required',message:'需要确认切换'}});
     return ok({status:'running',taskId:'task-switch',projectId:'new-draft'});
   }
   if(mode==='script'||mode==='script-null'||mode==='charge-no-output'){
     submitted++; return ok({status:'needs_input',taskId:'task-script',projectId:'new-draft',terminal:false,cardPresentation:{arguments:{cardId:'12345678-1234-1234-1234-123456789012'}},interactions:[{kind:'script',interactionId:'script-1',canConfirm:true,canCancel:true,scriptTitle:'稿',text:'这是一段口播稿。',voice:mode==='script-null'?null:'voice-a',voices:mode==='script-null'?[]:[{value:'voice-a',label:'女声 A'},{value:'voice-b',label:'男声 B'}]}]});
   }
   if(mode==='failed')return ok({status:'failed',taskId:'task-failed',terminal:true,failure:{code:'no_audio',message:'剪映朗读失败'}});
   submitted++; return ok({status:'running',taskId:'task-ok',projectId:'new-draft'});
 }
 if(n==='open_project'){
   if(a.confirmed===true){
     switches++;
     if(mode==='cancel-switch'||mode==='switch-fail')return ok({ready:false,status:'failed',error:{code:'switch_failed',message:'切换失败'},terminal:true});
     if(mode==='switch')return ok({status:'running',taskId:'task-switch',projectId:'new-draft',terminal:false});
   }
   return ok({ready:true,projectId:a.projectId});
 }
 if(n==='respond_interaction'){
   answers++;
   if(a.interactionType==='script' && a.voice==='voice-b')return ok({accepted:true,taskId:'task-script'});
   if(a.interactionType==='commerce')return ok({accepted:true,taskId:'task-script',projectId:'new-draft'});
   if(a.interactionType==='question')return ok({status:'running',taskId:'task-question',projectId:'new-draft'});
   return ok({status:'running',taskId:'task-script',projectId:'new-draft'});
 }
 if(n==='get_task'){
   queries++; if(queries<=1 || (mode==='charge-no-output' && !answers))return ok({status:'running',terminal:false,taskId:a.taskId,heartbeat:{tool:'get_task',arguments:{kind:'editor',taskId:a.taskId,cursor:queries,syncToken:'origin'}}});
   if(mode==='script'||mode==='script-null'||mode==='charge-no-output') {
     if(!answers)return ok({status:'needs_input',terminal:false,taskId:a.taskId,projectId:'new-draft',cardPresentation:{arguments:{cardId:'12345678-1234-1234-1234-123456789012'}},interactions:[{kind:'script',interactionId:'script-1',canConfirm:true,canCancel:true,scriptTitle:'稿',text:'这是一段口播稿。',voice:'voice-a',voices:[{value:'voice-a',label:'女声 A'},{value:'voice-b',label:'男声 B'}]}]});
     if(answers===1)return ok({status:'needs_input',terminal:false,taskId:a.taskId,projectId:'new-draft',cardPresentation:{arguments:{cardId:'12345678-1234-1234-1234-123456789012'}},interactions:[{kind:'commerce',interactionId:'charge-1',title:'确认积分',description:'本次朗读需积分',commerce:{action:'confirm',canConfirm:true,confirmationRevision:'a'.repeat(64),amountText:'本次 3 积分',balanceText:'余额足够',reminderPending:false}}]});
   }
   if(mode==='charge-no-output')return ok({status:'failed',terminal:true,taskId:a.taskId,projectId:'new-draft',failure:{message:'积分确认后生成失败'}});
   if(mode==='export-pending-no-file')return ok({status:'completed',terminal:true,taskId:a.taskId,projectId:'new-draft',lastMessage:'看起来朗读工具未运行'});
   return ok({status:'completed',terminal:true,taskId:a.taskId,projectId:'new-draft',lastMessage:'朗读完成'});
 }
  if(n==='export_video'){
    if(mode==='export-requires-open' && exportCount++===0){
      return ok({code:'project_switch_required',phase:'export',status:'waiting_user',terminal:false,projectId:a.projectId,message:'请先在剪映打开要导出的原工程，不会关闭其他工程。',heartbeat:{tool:'export_video',arguments:{...a,exportJobId:'11111111-1111-1111-1111-111111111111'}}});
    }
   if(exportCount++===0)return ok({status:'running',terminal:false,projectId:a.projectId,heartbeat:{tool:'export_video',arguments:{...a,exportJobId:'11111111-1111-1111-1111-111111111111'}}});
   if(mode==='no-audio')return ok({status:'completed',terminal:true,projectId:a.projectId,artifacts:[{kind:'audio',status:'failed',path:a.directory+'/missing.mp3',mimeType:'audio/mpeg'}]});
   if(mode==='export-pending-no-file')return ok({status:'completed',terminal:true,projectId:a.projectId,lastMessage:'朗读完成',artifacts:[]});
   fs.writeFileSync(a.directory+'/voice.mp3',Buffer.from([0xff,0xfb,0x90,0x64]));
   return ok({status:'completed',terminal:true,projectId:a.projectId,artifacts:[{kind:'audio',status:'ready',path:a.directory+'/voice.mp3',mimeType:'audio/mpeg',bytes:4}]});
 }
 if(n==='cancel_task'){evidence();return ok({status:'cancel-requested',taskId:a.taskId,terminal:false});}
});
"#;

fn setup(mode: &str) -> (tempfile::TempDir, JianyingConfig, std::path::PathBuf) {
    let d = tempfile::tempdir().unwrap();
    let script = d.path().join("mock.cjs");
    std::fs::write(&script, MOCK).unwrap();
    let log = d.path().join("calls.json");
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
async fn start(cfg: &JianyingConfig) -> (frameflow_adapters::jianying::JianyingSession, Value) {
    let mut s = JianyingClient::new(cfg).unwrap().open().await.unwrap();
    let v=s.call_raw("create_and_submit_task",json!({"kind":"editor","name":"小芽配音-test","requestId":"original-request","hostConversationId":"session-host","user_request":"用剪映文本朗读，原文：测试。"}),true).await.unwrap();
    let state = normalize(&v, None).unwrap();
    (s, state)
}
fn calls(log: &Path) -> Value {
    serde_json::from_slice(&std::fs::read(log).unwrap()).unwrap()
}
fn names(log: &Path, name: &str) -> usize {
    calls(log)["calls"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|x| x["name"] == name)
        .count()
}

#[tokio::test]
async fn switch_is_replayed_only_after_decision_then_polls_original_request_and_exports() {
    let (_d, cfg, log) = setup("switch");
    let (mut s, mut state) = start(&cfg).await;
    assert_eq!(state["stage"], "needs_switch");
    assert_eq!(state["code"], "project_switch_required");
    assert_eq!(public_view(&state).get("resume"), None);
    assert_eq!(names(&log, "open_project"), 0);
    let resume = response(&state, "confirm", None).unwrap();
    let raw = s
        .call_raw(
            resume["tool"].as_str().unwrap(),
            resume["arguments"].clone(),
            true,
        )
        .await
        .unwrap();
    let mut state = normalize(&raw, Some(&state)).unwrap();
    assert_eq!(state["stage"], "running");
    advance(&mut s, &mut state, None, Duration::from_secs(25), true)
        .await
        .unwrap();
    assert_eq!(state["stage"], "completed");
    // Even if a later switch refusal remains in old state, no stale code can
    // be replayed after success. New task is the exact original request ID.
    let c = calls(&log);
    let blocked = c["calls"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|x| x["name"] == "create_and_submit_task")
        .collect::<Vec<_>>();
    assert_eq!(blocked.len(), 1);
    assert_eq!(blocked[0]["args"]["requestId"], "original-request");
    // Verify no extra create is made by the continued driving.
    s.close().await;
}

#[tokio::test]
async fn workflow_exports_once_with_original_args_and_returns_real_ready_artifact() {
    let (_d, cfg, log) = setup("ok");
    let (mut s, mut state) = start(&cfg).await;
    advance(&mut s, &mut state, None, Duration::from_secs(30), true)
        .await
        .unwrap();
    assert_eq!(state["stage"], "completed");
    assert_eq!(names(&log, "export_video"), 2);
    let c = calls(&log);
    let exports = c["calls"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|x| x["name"] == "export_video")
        .collect::<Vec<_>>();
    assert_eq!(
        exports[0]["args"]["requestId"],
        exports[1]["args"]["requestId"]
    );
    assert_eq!(
        exports[0]["args"]["directory"],
        exports[1]["args"]["directory"]
    );
    assert_eq!(public_view(&state).pointer("/artifacts/0/path"), None);
    assert!(state["artifacts"][0]["path"]
        .as_str()
        .unwrap()
        .ends_with("voice.mp3"));
    assert!(state["message"].as_str().unwrap().contains("核验"));
    s.close().await;
}

#[tokio::test]
async fn completed_audio_recovers_after_restart_by_opening_original_draft_then_same_export() {
    let (_d, cfg, log) = setup("export-requires-open");
    let (mut s, mut state) = start(&cfg).await;
    advance(&mut s, &mut state, None, Duration::from_secs(30), true)
        .await
        .unwrap();
    assert_eq!(state["stage"], "needs_export_open");
    let original = state["export_action"].clone();
    let old = state["export_heartbeat"].clone();
    let before = names(&log, "export_video");
    let open = response(&state, "confirm", None).unwrap();
    assert_eq!(open["tool"], "open_project");
    assert_eq!(open["arguments"]["projectId"], "new-draft");
    assert_eq!(
        open["arguments"].get("confirmed"),
        Some(&json!(true)),
        "Jianying is already showing another draft; switching needs explicit confirmation"
    );
    let raw = s
        .call_raw("open_project", open["arguments"].clone(), true)
        .await
        .unwrap();
    let mut state = after_export_open(&state, &raw).unwrap();
    advance(&mut s, &mut state, None, Duration::from_secs(30), true)
        .await
        .unwrap();
    assert_eq!(state["stage"], "completed");
    assert_eq!(state["export_action"], original);
    assert_eq!(state["export_heartbeat"], old);
    assert_eq!(names(&log, "create_and_submit_task"), 1);
    assert_eq!(
        names(&log, "get_task"),
        2,
        "no old task replay after restart"
    );
    assert_eq!(
        names(&log, "export_video"),
        before + 1,
        "one resumed export, no blind retry"
    );
    let c = calls(&log);
    let exports = c["calls"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|x| x["name"] == "export_video")
        .collect::<Vec<_>>();
    assert_eq!(
        exports[0]["args"]["requestId"],
        exports[1]["args"]["requestId"]
    );
    assert_eq!(
        exports[0]["args"]["directory"],
        exports[1]["args"]["directory"]
    );
    s.close().await;
}

#[tokio::test]
async fn cancel_switch_never_opens_or_submits_anything() {
    let (_d, cfg, log) = setup("cancel-switch");
    let (mut s, state) = start(&cfg).await;
    assert_eq!(state["stage"], "needs_switch");
    assert!(
        response(&state, "cancel", None).is_err(),
        "only app layer owns switch cancellation semantics"
    );
    assert_eq!(names(&log, "open_project"), 0);
    assert_eq!(names(&log, "create_and_submit_task"), 1);
    s.close().await;
}

#[tokio::test]
async fn script_waits_for_ui_then_resubmits_only_listed_voice_and_original_task() {
    let (_d, cfg, log) = setup("script");
    let (mut s, state) = start(&cfg).await;
    assert_eq!(state["stage"], "needs_confirmation");
    assert_eq!(state["interactions"][0]["voices"][1]["label"], "男声 B");
    assert_eq!(public_view(&state).get("_observed"), None);
    for option in ["made-up-voice", "voice-b; whatever"] {
        let r = response(&state, "confirm", Some(option)).unwrap_err();
        assert!(matches!(r, FrameError::Validation(_)));
    }
    assert_eq!(names(&log, "respond_interaction"), 0);
    let rr = response(&state, "confirm", Some("voice-b")).unwrap();
    assert_eq!(rr["arguments"]["taskId"], "task-script");
    assert_eq!(rr["arguments"]["interactionId"], "script-1");
    assert_eq!(rr["arguments"]["voice"], "voice-b");
    let raw = s
        .call_raw(rr["tool"].as_str().unwrap(), rr["arguments"].clone(), true)
        .await
        .unwrap();
    let mut state = normalize(&raw, Some(&state)).unwrap();
    assert_eq!(state["stage"], "running");
    advance(&mut s, &mut state, None, Duration::from_secs(20), true)
        .await
        .unwrap();
    assert_eq!(state["stage"], "needs_confirmation");
    assert_eq!(state["interactions"][0]["kind"], "commerce");
    assert_eq!(state["interactions"][0]["amount"], "本次 3 积分");
    assert_eq!(
        names(&log, "respond_interaction"),
        1,
        "confirmation ack alone must not return to human before reading the original task"
    );
    // Confirming the script did not auto-confirm the credit charge.
    assert_eq!(names(&log, "respond_interaction"), 1);
    assert_eq!(names(&log, "create_and_submit_task"), 1);
    s.close().await;
}

#[tokio::test]
async fn credit_confirmation_uses_live_revision_and_timeout_never_restarts_paid_task() {
    let (_d, cfg, log) = setup("charge-no-output");
    let (mut s, state) = start(&cfg).await;
    let rr = response(&state, "confirm", Some("voice-b")).unwrap();
    let raw = s
        .call_raw(rr["tool"].as_str().unwrap(), rr["arguments"].clone(), true)
        .await
        .unwrap();
    let mut state = normalize(&raw, Some(&state)).unwrap();
    advance(&mut s, &mut state, None, Duration::from_secs(20), true)
        .await
        .unwrap();
    let charge = response(&state, "confirm", None).unwrap();
    assert_eq!(charge["arguments"]["confirmationRevision"], "a".repeat(64));
    assert_eq!(charge["arguments"]["taskId"], "task-script");
    assert_eq!(charge["arguments"]["confirmed"], json!(true));
    let raw = s
        .call_raw(
            charge["tool"].as_str().unwrap(),
            charge["arguments"].clone(),
            true,
        )
        .await
        .unwrap();
    let mut state = normalize(&raw, Some(&state)).unwrap();
    assert_eq!(state["stage"], "running");
    advance(&mut s, &mut state, None, Duration::from_secs(20), true)
        .await
        .unwrap();
    assert_eq!(state["stage"], "failed");
    let c = calls(&log);
    assert_eq!(names(&log, "create_and_submit_task"), 1);
    assert_eq!(names(&log, "respond_interaction"), 2);
    let checks = c["calls"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|x| x["name"] == "get_task")
        .collect::<Vec<_>>();
    assert!(checks.len() >= 2);
    assert!(checks.iter().all(|x| x["args"]["taskId"] == "task-script"));
    assert_eq!(
        names(&log, "export_video"),
        0,
        "failed native task must not export"
    );
    s.close().await;
}

#[tokio::test]
async fn missing_audio_evidence_is_failure_not_ready() {
    for mode in ["no-audio", "export-pending-no-file"] {
        let (_d, cfg, log) = setup(mode);
        let (mut s, mut state) = start(&cfg).await;
        advance(&mut s, &mut state, None, Duration::from_secs(25), true)
            .await
            .unwrap();
        assert_eq!(state["stage"], "failed", "{mode}");
        assert!(state.get("artifacts").is_none(), "{mode}");
        assert_eq!(names(&log, "create_and_submit_task"), 1);
        s.close().await;
    }
}

#[tokio::test]
async fn no_script_candidates_is_still_human_confirmation_without_fabricating_voice() {
    let (_d, cfg, _log) = setup("script-null");
    let (mut s, state) = start(&cfg).await;
    assert_eq!(state["stage"], "needs_confirmation");
    assert_eq!(state["interactions"][0]["voices"], json!([]));
    let a = response(&state, "confirm", Some("invented")).unwrap();
    assert!(a["arguments"].get("voice").is_none());
    assert!(response(&state, "cancel", None).unwrap()["tool"] == "cancel_task");
    s.close().await;
}

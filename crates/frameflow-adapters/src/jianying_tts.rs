//! Single-operation Jianying boundary for speech generated inside the desktop
//! assistant. This is intentionally NOT an HTTP TTS API: the clip is only
//! usable after a user-readable task has produced a real audio asset and that
//! asset has been exported to the workspace. No hand-written draft files.

use crate::jianying::JianyingClient;
use frameflow_core::config::JianyingConfig;
use frameflow_core::error::{FrameError, Result};
use serde_json::{json, Value};
use std::path::Path;

fn value(result: &Value) -> &Value {
    result
        .get("structuredContent")
        .filter(|v| v.is_object())
        .unwrap_or(result)
}
fn hint(v: &Value) -> Option<&str> {
    v.get("userGuidance")
        .and_then(|g| g.get("message"))
        .or_else(|| v.get("message"))
        .or_else(|| v.get("error"))
        .and_then(Value::as_str)
}

/// One editor-generation conversation. A single MCP process is kept alive for
/// the entire conversation; task polling is read-only and must never issue a
/// second write or create a replacement project after a timeout / lost reply.
#[derive(Clone)]
pub struct JianyingSpeech {
    pub task_id: String,
    pub project_id: String,
    pub host_id: String,
    pub session_id: String,
    pub context_version: String,
    pub status: String,
    pub terminal: bool,
    pub message: String,
    pub voices: Vec<Value>,
    pub interactions: Vec<Value>,
    pub exports: Vec<Value>,
    pub cursor: u64,
}

/// Translate an MCP receipt into stable, UI-readable state. A transport success
/// is not a successful generation and an assistant reply is not audio proof.
pub fn receipt(receipt: Value, old: Option<&JianyingSpeech>) -> Result<JianyingSpeech> {
    let mut state = old.cloned().unwrap_or(JianyingSpeech {
        task_id: String::new(),
        project_id: String::new(),
        host_id: String::new(),
        session_id: String::new(),
        context_version: String::new(),
        status: "starting".into(),
        terminal: false,
        message: String::new(),
        voices: vec![],
        interactions: vec![],
        exports: vec![],
        cursor: 0,
    });
    /*
    let mut state = old.map(|s| JianyingSpeech {
        task_id: s.task_id.clone(), project_id: s.project_id.clone(), host_id: s.host_id.clone(),
        session_id: s.session_id.clone(), context_version: s.context_version.clone(), status: s.status.clone(),
        terminal: s.terminal, message: s.message.clone(), voices: s.voices.clone(), interactions: s.interactions.clone(),
        exports: s.exports.clone(), cursor: s.cursor,
    }).unwrap_or(JianyingSpeech {
        task_id: String::new(), project_id: String::new(), host_id: String::new(), session_id: String::new(),
        context_version: String::new(), status: "starting".into(), terminal: false, message: String::new(),
        voices: vec![], interactions: vec![], exports: vec![], cursor: 0,
    });
    */
    let value = value(&receipt);
    if value.get("accepted") == Some(&json!(false)) || value.get("isError") == Some(&json!(true)) {
        let code = value
            .get("code")
            .and_then(Value::as_str)
            .unwrap_or("not_completed");
        state.status = if [
            "login_required",
            "project_switch_required",
            "client_upgrade_required",
        ]
        .contains(&code)
        {
            "needs_user".into()
        } else {
            "blocked".into()
        };
        state.terminal = true;
        state.message = blocked_message(value).unwrap_or_else(|| {
            hint(value)
                .unwrap_or("剪映未受理本次操作，详情以原始回执为准。")
                .to_string()
        });
        return Ok(state);
    }
    for key in ["projectId", "workspaceId"] {
        if let Some(id) = value.get(key).and_then(Value::as_str) {
            state.project_id = id.into();
        }
    }
    if let Some(project) = value
        .get("project")
        .and_then(|v| v.get("projectId"))
        .and_then(Value::as_str)
        .or_else(|| {
            value
                .get("projects")
                .and_then(Value::as_array)
                .and_then(|a| a.first())
                .and_then(|v| v.get("project_id"))
                .and_then(Value::as_str)
        })
    {
        state.project_id = project.into();
    }
    if let Some(id) = value.get("taskId").and_then(Value::as_str) {
        state.task_id = id.into();
    }
    if let Some(session) = value.get("boundAgentSessionId").and_then(Value::as_str) {
        state.session_id = session.into();
    }
    if let Some(version) = value
        .pointer("/context/contextVersion")
        .and_then(Value::as_str)
    {
        state.context_version = version.into();
    }
    if let Some(cursor) = value.get("cursor").and_then(Value::as_u64) {
        state.cursor = cursor;
    }
    if value.get("ready") == Some(&json!(true)) {
        state.status = "ready".into();
    }
    if let Some(status) = value.get("status").and_then(Value::as_str) {
        state.status = status.into();
    }
    if value.get("terminal") == Some(&json!(true)) || value.get("ready") == Some(&json!(true)) {
        state.terminal = true;
    }
    if let Some(events) = value.get("events").and_then(Value::as_array) {
        for event in events {
            if let Some(message) = event.get("message").and_then(Value::as_str) {
                if !message.trim().is_empty() {
                    state.message = message.into();
                }
            }
            if event.get("status") == Some(&json!("failed")) && state.status == "completed" {
                state.status = "failed".into();
                if let Some(message) = event.get("message").and_then(Value::as_str) {
                    state.message = message.into();
                }
            }
        }
    }
    if let Some(answer) = value
        .get("lastMessage")
        .and_then(Value::as_str)
        .or_else(|| value.get("answer").and_then(Value::as_str))
    {
        if !answer.trim().is_empty() {
            state.message = answer.into();
        }
    }
    if let Some(failure) = value.get("failure").filter(|f| !f.is_null()) {
        state.status = "failed".into();
        state.terminal = true;
        state.message = hint(failure)
            .unwrap_or("剪映任务失败，原任务保留待核对。")
            .into();
    }
    if let Some(items) = value.get("interactions").and_then(Value::as_array) {
        state.interactions.clear();
        for item in items {
            let kind = item.get("kind").and_then(Value::as_str).unwrap_or("");
            match kind {
                "script" => {
                    state.voices.clear();
                    if let Some(options) = item.get("voices").and_then(Value::as_array) {
                        for option in options {
                            if option.get("value").and_then(Value::as_str).is_some() {
                                state.voices.push(json!({"value": option["value"], "label": option.get("label").and_then(Value::as_str).unwrap_or_else(|| option["value"].as_str().unwrap_or(""))}));
                            }
                        }
                    }
                    state.interactions.push(json!({"kind": "script", "id": item.get("interactionId"), "revision": item.get("expectedRevision"), "text": item.get("text"), "can_confirm": item.get("canConfirm") == Some(&json!(true)), "can_cancel": item.get("canCancel") == Some(&json!(true))}));
                }
                "commerce_paywall" | "questions" => {
                    state.interactions.push(item.clone());
                    state.message =
                        "请在剪映客户端处理登录、权益或待确认问题后继续查询原任务。".into();
                }
                _ => {}
            }
        }
        if !state.interactions.is_empty() && !state.terminal {
            state.status = "needs_user".into();
        }
    }
    if let Some(artifacts) = value.get("artifacts").and_then(Value::as_array) {
        for item in artifacts {
            if item.get("status") != Some(&json!("ready")) {
                continue;
            }
            let Some(mime) = item.get("mimeType").and_then(Value::as_str) else {
                continue;
            };
            if !matches!(
                mime,
                "audio/wav"
                    | "audio/x-wav"
                    | "audio/mpeg"
                    | "audio/mp3"
                    | "audio/mp4"
                    | "audio/aac"
                    | "audio/ogg"
                    | "audio/flac"
            ) {
                continue;
            }
            let Some(path) = item
                .get("path")
                .and_then(Value::as_str)
                .filter(|p| Path::new(p).is_file())
            else {
                continue;
            };
            let path = std::fs::canonicalize(path)?;
            if let Some(existing) = state
                .exports
                .iter_mut()
                .find(|e| e.get("path").and_then(Value::as_str) == Some(&path.to_string_lossy()))
            {
                if let Some(value) = item.get("bytes") {
                    existing["bytes"] = value.clone();
                }
            } else {
                state
                    .exports
                    .push(json!({"path": path, "bytes": item.get("bytes"), "kind": "audio"}));
            }
        }
    }
    if value.get("artifacts").is_some() && state.exports.is_empty() {
        if state.message.is_empty() {
            state.message = "本次回执没有可交付的音频文件（未核验到 ready 音频产物）。".into();
        }
    }
    Ok(state)
}

impl JianyingSpeech {
    pub fn audio_path(&self) -> Option<&Path> {
        self.exports
            .first()
            .and_then(|e| e.get("path"))
            .and_then(Value::as_str)
            .map(Path::new)
    }
}

fn blocked_message(v: &Value) -> Option<String> {
    v.get("userGuidance")?;
    let code = v.get("code").and_then(Value::as_str).unwrap_or("");
    Some(match code {
        "project_switch_required" => "剪映当前打开着其他草稿。小芽没有自动切换，以免打断你的编辑。请在剪映保存并关闭当前草稿、返回首页，再从小芽重试。".into(),
        "login_required" => "剪映需要登录。打开剪映并完成登录后，再在小芽重试剪映配音。".into(),
        "client_upgrade_required" | "mcp_upgrade_required" => format!("剪映连接器版本或客户端不兼容：{}", hint(v).unwrap_or("请在剪映中确认可用的官方版本")),
        _ => format!("剪映未受理本次配音：{}", hint(v).unwrap_or("请查看剪映原任务")),
    })
}

/// Generate one narration clip using Jianying's own editor assistant, then
/// retrieve the actual exported audio. A request id is reused only while
/// checking the same task; neither creation, generation, nor export is retried
/// after an ambiguous reply. Each call uses a new independently named draft.
pub async fn synthesize_voice(
    config: &JianyingConfig,
    text: &str,
    output: &Path,
    voice_preference: Option<&str>,
) -> Result<Value> {
    if text.trim().is_empty() {
        return Err(FrameError::Validation("配音文案不能为空。".into()));
    }
    if !config.allow_write_tools {
        return Err(FrameError::Capability(
            "剪映配音需要创建草稿并导出音频。请在剪映集成设置中允许写入工具，再重试。".into(),
        ));
    }
    let mut session = JianyingClient::new(config)?.open().await?;
    let outcome = async {
        for tool in ["create_project", "open_project", "get_agent_sessions", "submit_task", "get_task", "export_video"] {
            if !session.has_tool(tool) {
                return Err(FrameError::Capability(format!("当前剪映连接器没有 `{tool}`，无法生成并取回配音。")));
            }
        }
        let id = uuid::Uuid::new_v4().simple().to_string();
        let host = format!("xiaoya_{id}");
        let created = receipt(session.call("create_project", json!({
            "kind": "editor", "requestId": id, "name": format!("小芽配音-{}", &id[..8]),
        }), true).await?, None)?;
        if created.status != "created" || created.project_id.is_empty() {
            return Err(FrameError::Conflict(format!("剪映未创建配音草稿：{}；{}", created.message, created.project_id)));
        }
        let opened = receipt(session.call("open_project", json!({
            "kind": "editor", "projectId": created.project_id, "hostConversationId": host,
        }), true).await?, Some(&created))?;
        if opened.status != "ready" || !opened.terminal {
            return Err(FrameError::Conflict(if !opened.message.is_empty() { opened.message } else { "剪映配音草稿尚未就绪，请稍后重试。".into() }));
        }
        let mut meta = opened.clone();
        let mut context_version = String::new();
        for attempt in 0..30 {
            let query = session.call("get_agent_sessions", json!({
                "kind": "editor", "projectId": created.project_id, "hostConversationId": host,
                "resumeBoundSession": false, "pageSize": 10,
            }), true).await;
            // A freshly opened draft is immediately ready for editing, but its
            // assistant session may still be starting. The connector asks us
            // to query the same project/host again, never to recreate it.
            let result = match query {
                Ok(value) => value,
                Err(FrameError::External(message))
                    if message.contains("agent_sessions_unavailable") || message.contains("target_project_not_ready") =>
                {
                    if attempt == 29 {
                        return Err(FrameError::External(format!("剪映已创建草稿 {}, 但助手会话初始化超时（尚未提交配音任务）。请稍后在同一稿中重试；{}", created.project_id, message)));
                    }
                    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                    continue;
                }
                Err(other) => return Err(other),
            };
            let receipt = result.get("structuredContent").filter(|v| v.is_object()).unwrap_or(&result);
            if let Some(v) = receipt.get("context").and_then(|c| c.get("contextVersion")).and_then(Value::as_str) {
                context_version = v.to_string();
            }
            if let Some(s) = receipt.get("boundAgentSessionId").and_then(Value::as_str).or_else(|| receipt.get("agentSessionId").and_then(Value::as_str)) {
                meta.session_id = s.to_string();
            }
            if !context_version.is_empty() && !meta.session_id.is_empty() { break; }
            if receipt.get("accepted") == Some(&json!(false)) {
                return Err(FrameError::Conflict(hint(receipt).unwrap_or("剪映助手会话尚未就绪，原请求未提交。").into()));
            }
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
        }
        let prompt = match voice_preference.map(str::trim).filter(|v| !v.is_empty()) {
            Some(preference) => format!("请用剪映内置的文本朗读为下面台词生成真实配音并加到当前时间线。音色偏好：{preference}。台词：{}", text.trim()),
            None => format!("请用剪映内置的文本朗读为下面台词生成真实配音并加到当前时间线。台词：{}", text.trim()),
        };
        let submitted = receipt(session.call("submit_task", json!({
            "kind": "editor", "projectId": created.project_id, "hostConversationId": host,
            "requestId": uuid::Uuid::new_v4().to_string(), "agentSessionId": meta.session_id,
            "contextVersion": context_version, "user_request": prompt,
        }), true).await?, None)?;
        if submitted.task_id.is_empty() {
            return Err(FrameError::External(format!("剪映未返回配音任务编号，结果需在剪映核对：{}", submitted.message)));
        }
        let mut state = submitted;
        let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(config.call_timeout_secs.max(180));
        let heartbeat_args = json!({"kind": "editor", "taskId": state.task_id});
        while !state.terminal {
            if tokio::time::Instant::now() >= deadline { return Err(FrameError::External(format!("剪映配音任务 {} 仍在执行，暂未完成。请到剪映查看原草稿，不要重复提交。", state.task_id))); }
            let delay = tokio::time::sleep(std::time::Duration::from_secs(3));
            tokio::pin!(delay);
            tokio::select! { _ = &mut delay => {},
                _ = tokio::signal::ctrl_c() => { return Err(FrameError::External("已停止等待剪映配音；剪映原任务可能仍在执行，请到剪映核对。".into())); } }
            let result = session.call("get_task", heartbeat_args.clone(), false).await?;
            state = receipt(result, Some(&state))?;
            if !state.terminal && state.interactions.iter().any(|v| v["kind"] == "script") {
                return Err(FrameError::Capability(format!("剪映助手需要确认口播稿或音色后才能继续配音。请到剪映草稿核对；候选：{}。", state.voices.iter().filter_map(|v| v["label"].as_str()).collect::<Vec<_>>().join("、"))));
            }
        }
        if state.status != "completed" {
            return Err(FrameError::External(format!("剪映配音任务未完成：{}", state.message)));
        }
        let dir = std::env::temp_dir().join(format!("xiaoya-jianying-export-{id}"));
        std::fs::create_dir_all(&dir)?;
        let export_base = json!({"projectId": created.project_id, "requestId": uuid::Uuid::new_v4().to_string(),
            "confirmed": true, "outputs": ["audio"], "directory": dir, "title": "xiaoya"});
        let mut exported = session.call("export_video", export_base.clone(), true).await?;
        // Export polling uses exactly the original export arguments, including
        // its requestId and directory. Never call export_video with new options.
        loop {
            let (done, first_failure) = {
                let value = exported.get("structuredContent").filter(|v| v.is_object()).unwrap_or(&exported);
                let failure = if value.get("accepted") == Some(&json!(false)) || value.get("error").is_some() {
                    Some(format!("剪映未受理音频导出：{}{}", hint(value).unwrap_or("原导出结果未知，请在剪映核对"), blocked_message(value).map(|m| format!(" {m}")).unwrap_or_default()))
                } else if matches!(value.get("status").and_then(Value::as_str), Some("failed" | "cancelled" | "canceled")) {
                    Some(format!("剪映音频导出失败：{}", hint(value).unwrap_or("请查看剪映导出任务")))
                } else { None };
                (value.get("terminal") == Some(&json!(true)) && matches!(value.get("status").and_then(Value::as_str), Some("completed" | "partial" | "failed")), failure)
            };
            if let Some(failure) = first_failure {
                return Err(FrameError::External(failure));
            }
            if done { break; }
            if tokio::time::Instant::now() >= deadline { return Err(FrameError::External("剪映仍在导出音频；结果未知。请到剪映核对，不要重复导出。".into())); }
            tokio::time::sleep(std::time::Duration::from_secs(3)).await;
            exported = session.call("export_video", export_base.clone(), true).await?;
        }
        let final_value = exported.get("structuredContent").filter(|v| v.is_object()).unwrap_or(&exported);
        let speech = receipt(exported.clone(), Some(&state))?;
        let Some(audio) = speech.audio_path() else {
            return Err(FrameError::External(format!("剪映未返回可交付的音频文件：{}", hint(final_value).unwrap_or("请查看剪映导出任务"))));
        };
        if let Some(parent) = output.parent() { std::fs::create_dir_all(parent)?; }
        std::fs::copy(audio, output)?;
        let _ = std::fs::remove_dir_all(&dir);
        Ok(json!({"provider": "jianying", "task_id": state.task_id, "project_id": created.project_id,
            "voice": voice_preference.filter(|v| !v.trim().is_empty()).unwrap_or("剪映自动音色"),
            "message": state.message, "bytes": std::fs::metadata(output)?.len()}))
    }.await;
    session.close().await;
    outcome
}

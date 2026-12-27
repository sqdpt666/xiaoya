//! Re-entrant Jianying dialogue. The application persists the receipt/card and
//! decides when to call `advance`; nothing here auto-confirms spending or a
//! draft switch. Continuation arguments come from official receipts, never
//! from browser-supplied tool names, tokens, revisions or project ids.
use crate::jianying::JianyingSession;
use frameflow_core::error::{FrameError, Result};
use serde_json::{json, Value};
use std::borrow::Cow;
use std::time::Duration;

fn body(raw: &Value) -> Cow<'_, Value> {
    if let Some(value) = raw
        .get("structuredContent")
        .filter(|x| x.is_object() && !x.as_object().is_some_and(|m| m.is_empty()))
    {
        return Cow::Borrowed(value);
    }
    // The official MCP connector normally includes structuredContent, but
    // some tool-level failures only return a JSON object inside content[].text.
    // Never turn such a failure into an empty "running" receipt with no task.
    if let Some(blocks) = raw.get("content").and_then(Value::as_array) {
        for block in blocks {
            if block.get("type").and_then(Value::as_str).unwrap_or("text") != "text" {
                continue;
            }
            let Some(text) = block.get("text").and_then(Value::as_str) else {
                continue;
            };
            if let Ok(value) = serde_json::from_str::<Value>(text) {
                if value.is_object() {
                    return Cow::Owned(value);
                }
            }
        }
    }
    Cow::Borrowed(raw)
}
fn msg(v: &Value) -> String {
    // Guidance can be a generic "see the returned error" wrapper. In that
    // case, hide neither layer: return the specific message plus the code.
    // This is important for project_switch_cancelled, where the generic
    // guidance alone does not tell the user why their confirmed switch failed.
    let raw_error = v.get("error");
    let error_text = raw_error.and_then(|e| {
        e.as_str()
            .or_else(|| e.get("message").and_then(Value::as_str))
    });
    let direct = v
        .get("lastMessage")
        .and_then(Value::as_str)
        .or_else(|| v.get("message").and_then(Value::as_str))
        .or_else(|| {
            v.get("failure")
                .and_then(|x| x.get("message"))
                .and_then(Value::as_str)
        })
        .or(error_text);
    let generic = v
        .get("userGuidance")
        .and_then(|x| x.get("message"))
        .and_then(Value::as_str)
        .is_some_and(|m| m.contains("具体原因见返回的错误") || m.contains("见返回的错误"));
    let text = if generic {
        error_text
            .filter(|m| !m.contains("具体原因见返回的错误"))
            .or_else(|| {
                direct
                    .into_iter()
                    .find(|m| !m.contains("具体原因见返回的错误"))
            })
            .map(str::to_string)
    } else {
        v.get("userGuidance")
            .and_then(|x| x.get("message"))
            .and_then(Value::as_str)
            .map(str::to_string)
            .or_else(|| direct.map(str::to_string))
    };
    let text = text.or_else(|| {
        if generic {
            None
        } else {
            v.get("content")
                .and_then(Value::as_array)
                .and_then(|blocks| {
                    blocks
                        .iter()
                        .find_map(|b| b.get("text").and_then(Value::as_str))
                })
                .map(str::to_string)
        }
    });
    let fallback = serde_json::to_string(v).unwrap_or_default();
    let mut message = text.unwrap_or_else(|| {
        if generic {
            "剪映未返回具体说明。".to_string()
        } else {
            format!(
                "剪映未返回可识别的说明（字段：{}）",
                fallback.chars().take(420).collect::<String>()
            )
        }
    });
    let code = v.get("code").and_then(Value::as_str).or_else(|| {
        raw_error
            .and_then(|e| e.get("code"))
            .and_then(Value::as_str)
            .or_else(|| {
                v.get("userGuidance")
                    .and_then(|g| g.get("code"))
                    .and_then(Value::as_str)
            })
    });
    if let Some(code) = code.filter(|c| !c.is_empty() && !message.contains(c)) {
        message.push_str(&format!("（{code}）"));
    }
    message.chars().take(1200).collect()
}

fn audio_artifacts(v: &Value) -> Vec<Value> {
    v.get("artifacts")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|x| {
            let mime = x.get("mimeType")?.as_str()?;
            if x.get("status") != Some(&json!("ready"))
                || !matches!(
                    mime,
                    "audio/wav"
                        | "audio/x-wav"
                        | "audio/mpeg"
                        | "audio/mp3"
                        | "audio/mp4"
                        | "audio/aac"
                        | "audio/ogg"
                        | "audio/flac"
                )
            {
                return None;
            }
            let real = std::fs::canonicalize(x.get("path")?.as_str()?).ok()?;
            real.is_file()
                .then(|| json!({"path":real, "bytes":x.get("bytes"), "kind":"audio"}))
        })
        .collect()
}

/// Build a UI-safe receipt plus private continuation data. No unrestricted
/// raw blob is exposed by `public_view`.
pub fn normalize(raw: &Value, prior: Option<&Value>) -> Result<Value> {
    let unpacked = body(raw);
    let v = unpacked.as_ref();
    let mut out = json!({});
    for k in [
        "task_id",
        "project_id",
        "host_id",
        "session_id",
        "export_action",
        "continuation",
        "_followup_context",
        "_session_context",
    ] {
        if let Some(x) = prior.and_then(|p| p.get(k)).filter(|x| !x.is_null()) {
            out[k] = x.clone();
        }
    }
    if raw.get("isError") == Some(&json!(true)) {
        // A failed poll is not proof that the already accepted native task
        // failed. Retain its identifiers and keep observing the original task.
        let still_running = prior.and_then(|p| p.get("stage")).and_then(Value::as_str)
            == Some("running")
            && out.get("task_id").is_some();
        out["stage"] = json!(if still_running { "running" } else { "failed" });
        out["is_error"] = json!(true);
        out["poll_error"] = json!(true);
        if let Some(c) = v.get("code").and_then(Value::as_str) {
            out["code"] = json!(c);
        }
        out["message"] = json!(msg(v));
        return Ok(out);
    }
    // A switch refusal's resume action, code and next action are valid only
    // for that exact receipt. Never replay them after a later successful poll.
    for k in [
        "code",
        "resume",
        "next",
        "interactions",
        "_observed",
        "artifacts",
        "stage",
        "ready",
        "terminal",
    ] {
        out.as_object_mut().unwrap().remove(k);
    }
    if let Some(x) = v.get("taskId").and_then(Value::as_str) {
        out["task_id"] = json!(x);
    }
    if let Some(x) = v
        .get("projectId")
        .or_else(|| v.pointer("/startup/projectId"))
        .and_then(Value::as_str)
    {
        out["project_id"] = json!(x);
    }
    if let Some(x) = v
        .get("hostConversationId")
        .and_then(Value::as_str)
        .or_else(|| prior.and_then(|p| p.get("host_id")).and_then(Value::as_str))
    {
        out["host_id"] = json!(x);
    }
    if let (Some(sid), Some(cv)) = (
        v.get("activeAgentSessionId")
            .or_else(|| v.get("agentSessionId"))
            .and_then(Value::as_str),
        v.pointer("/context/contextVersion").and_then(Value::as_str),
    ) {
        if !sid.is_empty() && !cv.is_empty() {
            out["_session_context"] = json!({"agent_session_id":sid,"context_version":cv});
        }
    }
    if let Some(x) = v.get("isError").and_then(Value::as_bool) {
        out["is_error"] = json!(x);
    }
    if let Some(x) = raw.get("isError").and_then(Value::as_bool) {
        out["is_error"] = json!(x);
    }
    if let Some(x) = v.get("status").and_then(Value::as_str) {
        out["status"] = json!(x);
    }
    out["message"] = json!(msg(v));
    // Save only sanitized native instructions as private data. These are
    // replayed verbatim, including original request ids and opaque tokens.
    let valid_action = |a: &Value| {
        matches!(
            a.get("tool").and_then(Value::as_str),
            Some(
                "open_project"
                    | "create_and_submit_task"
                    | "open_and_submit_task"
                    | "submit_task"
                    | "respond_interaction"
                    | "cancel_task"
                    | "get_task"
            )
        ) && a.get("arguments").is_some_and(Value::is_object)
    };
    let resume = v.get("resumeAction").filter(|a| valid_action(a));
    if let Some(a) = resume {
        out["resume"] = a.clone();
    }
    if let Some(a) = v.get("blockedRequest").filter(|a| valid_action(a)) {
        out["continuation"] = a.clone();
    }
    if let Some(h) = v.get("heartbeat").filter(|h| {
        h.get("tool") == Some(&json!("get_task"))
            && h.get("arguments").is_some_and(Value::is_object)
    }) {
        out["heartbeat"] = h["arguments"].clone();
    }
    if let Some(n) = v.get("nextAction").filter(|x| valid_action(x)) {
        out["next"] = n.clone();
    }
    let observed: Vec<Value> = v
        .get("interactions")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut shown = vec![];
    for item in &observed {
        match item.get("kind").and_then(Value::as_str).unwrap_or("") {
            "script" => {
                let mut voices: Vec<Value> = item
                    .get("voices")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(|x| {
                        let (val, label) = if let Some(s) = x.as_str() {
                            (s, s)
                        } else {
                            (
                                x.get("value")?.as_str()?,
                                x.get("label").and_then(Value::as_str).unwrap_or(""),
                            )
                        };
                        Some(json!({"value":val,"label":if label.is_empty(){val}else{label}}))
                    })
                    .collect();
                // A response may carry a single voice entry while the card
                // carries `voices`; both are candidate data from the receipt.
                if let Some(v) = item.get("voice").filter(|v| !v.is_null()) {
                    let (val, label) = if let Some(s) = v.as_str() {
                        (s, s)
                    } else {
                        (
                            v.get("value").and_then(Value::as_str).unwrap_or(""),
                            v.get("label").and_then(Value::as_str).unwrap_or(""),
                        )
                    };
                    if !val.is_empty() && !voices.iter().any(|x| x["value"] == json!(val)) {
                        voices
                            .push(json!({"value":val,"label":if label.is_empty(){val}else{label}}));
                    }
                }
                shown.push(json!({"kind":"script","id":item.get("interactionId"),"title":item.get("scriptTitle"),
                    "text":item.get("text"),"selected_voice":item.get("voice"),"voices":voices,
                    "can_confirm":item.get("canConfirm")==Some(&json!(true)),"revision":item.get("expectedRevision")}));
            }
            "commerce" => {
                let c = item.get("commerce").unwrap_or(&Value::Null);
                let okay = c.get("action") == Some(&json!("confirm"))
                    && c.get("canConfirm") == Some(&json!(true))
                    && c.get("reminderPending") != Some(&json!(true))
                    && c.get("confirmationRevision")
                        .and_then(Value::as_str)
                        .is_some();
                shown.push(json!({"kind":"commerce","id":item.get("interactionId"),"title":item.get("title"),"description":item.get("description"),
                    "amount":c.get("amountText"),"original_amount":c.get("originalAmountText"),"balance":c.get("balanceText"),"can_confirm":okay}));
            }
            "questions" => {
                let qs: Vec<Value> = item.get("questions").and_then(Value::as_array).into_iter().flatten().map(|q| {
                    let options: Vec<Value> = q.get("options").or_else(||q.get("choices")).and_then(Value::as_array).into_iter().flatten().filter_map(|o| {
                        if let Some(s)=o.as_str(){ Some(json!({"value":s,"label":s})) } else { Some(json!({"value":o.get("id").or_else(||o.get("value"))?,"label":o.get("label").or_else(||o.get("title")).or_else(||o.get("text")).and_then(Value::as_str).unwrap_or("")})) }
                    }).collect();
                    json!({"id":q.get("id"),"title":q.get("question").or_else(||q.get("title")),"options":options})
                }).collect();
                shown.push(json!({"kind":"questions","id":item.get("interactionId"),"title":item.get("title"),"questions":qs,"can_confirm":item.get("canConfirm")==Some(&json!(true)),"revision":item.get("expectedRevision")}));
            }
            _ => {}
        }
    }
    out["interactions"] = json!(shown);
    out["_observed"] = json!(observed);
    let code = v.get("code").and_then(Value::as_str).or_else(|| {
        v.get("error")
            .and_then(|e| e.get("code"))
            .and_then(Value::as_str)
    });
    let has_error = raw.get("isError") == Some(&json!(true))
        || v.get("error").is_some_and(|e| !e.is_null())
        || v.get("ok") == Some(&json!(false));
    if let Some(c) = code {
        out["code"] = json!(c);
    }
    let a = audio_artifacts(v);
    let has_audio = !a.is_empty();
    if has_audio {
        out["artifacts"] = json!(a);
    }
    let last_reply = v
        .get("lastMessage")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let asks_user = v.get("status").and_then(Value::as_str) == Some("completed")
        && v.get("outcome").and_then(Value::as_str) == Some("unverified")
        && !has_audio
        && last_reply.is_some_and(|m| {
            m.contains("请确认")
                || m.contains("请选择")
                || m.contains("请告知")
                || m.contains("请问")
                || m.ends_with('？')
                || m.ends_with('?')
        });
    // The native card's actionable list can differ from the receipt's raw
    // items (for example, raw API `interactions` are re-labelled). Only a
    // received card is proof that a one-time confirmation is currently open.
    let has_card = v
        .get("cardPresentation")
        .is_some_and(|c| c.is_object() || c.is_string());
    if has_card
        && shown.is_empty()
        && !v
            .get("interactions")
            .and_then(Value::as_array)
            .is_some_and(|a| !a.is_empty())
    {
        // Do not invent a choice when the connector only says a card exists.
        out["stage"] = json!("needs_confirmation");
        out["message"]=json!("剪映返回了需要确认的卡片，但本次回执未包含可操作的原生候选项。小芽不会猜测确认内容，请刷新原任务或核对剪映草稿。");
    }
    out["stage"] = if has_error || v.get("accepted") == Some(&json!(false)) || code.is_some() {
        if v.get("code").and_then(Value::as_str) == Some("project_switch_required")
            && resume.is_some()
        {
            json!("needs_switch")
        } else if code.is_some_and(|c| c.starts_with("mcp_")) {
            json!("failed")
        } else if resume.is_some() {
            json!("needs_switch")
        } else {
            json!("failed")
        }
    } else if shown.iter().any(|x| x["can_confirm"] == json!(true))
        && v.get("terminal") != Some(&json!(true))
    {
        json!("needs_confirmation")
    }
    // A receipt can repeat the just-answered interaction with canConfirm=false
    // while the native agent is processing. It is not another user decision:
    // keep polling the original task until a new actionable card or a terminal
    // result arrives. Never resubmit the response or create another task.
    else if matches!(
        v.get("status").and_then(Value::as_str),
        Some("failed" | "cancelled" | "canceled")
    ) || v.get("failure").is_some_and(|f| !f.is_null())
    {
        json!("failed")
    } else if asks_user {
        json!("needs_reply")
    } else if matches!(
        v.get("status").and_then(Value::as_str),
        Some("completed" | "partial")
    ) {
        json!("accepted")
    } else if v.get("status").and_then(Value::as_str) == Some("created")
        || v.get("ready") == Some(&json!(true))
        || v.get("ok") == Some(&json!(true))
    {
        json!("accepted")
    } else if v.get("status").is_none() && v.get("accepted") == Some(&json!(true)) {
        json!("accepted")
    } else {
        json!("running")
    };
    if out["stage"] == "accepted" && v.get("status").and_then(Value::as_str) == Some("created") {
        out["ready"] = json!(true);
    }
    if out["stage"] == "accepted"
        && v.get("status").is_none()
        && v.get("accepted") == Some(&json!(true))
    {
        out["stage"] = json!("running");
    }
    if asks_user {
        // The assistant ended its turn with a plain-text question. Unlike a
        // structured script/commerce card, there is no interactionId; the
        // only supported continuation is a new user turn in the same bound
        // editor session. Keep the exact receipt values privately.
        let answer = last_reply.unwrap_or_default();
        if let (Some(sid), Some(cv)) = (
            v.get("activeAgentSessionId")
                .or_else(|| v.get("agentSessionId"))
                .and_then(Value::as_str),
            v.pointer("/context/contextVersion").and_then(Value::as_str),
        ) {
            if !sid.is_empty() && !cv.is_empty() {
                out["message"] = json!(answer);
                out["terminal"] = json!(true);
                out["reply"] = json!({"text":answer,"task_id":out.get("task_id")});
                out["_followup_context"] = json!({"agent_session_id":sid,"context_version":cv,"task_id":out.get("task_id"),"cursor":v.get("cursor")});
            }
        }
    }
    if out["stage"] == "running" && out.get("task_id").is_none() && out.get("heartbeat").is_none() {
        // Keep the unexpected receipt private for diagnosis. It is removed
        // from the UI projection and contains no credentials.
        let mut raw_keys: Vec<_> = raw
            .as_object()
            .map(|o| o.keys().cloned().collect())
            .unwrap_or_default();
        raw_keys.sort();
        let mut payload_keys: Vec<_> = v
            .as_object()
            .map(|o| o.keys().cloned().collect())
            .unwrap_or_default();
        payload_keys.sort();
        out["_diagnostic"] = json!({
            "raw_keys": raw_keys, "payload_keys": payload_keys,
            "raw_is_error": raw.get("isError"), "payload": v.to_string().chars().take(2600).collect::<String>()
        });
    }
    Ok(out)
}

pub fn public_view(card: &Value) -> Value {
    let mut out = card.clone();
    if let Some(o) = out.as_object_mut() {
        for k in [
            "resume",
            "continuation",
            "heartbeat",
            "next",
            "_observed",
            "export_action",
            "_diagnostic",
            "_followup_context",
            "_session_context",
        ] {
            o.remove(k);
        }
    }
    if let Some(a) = out.get_mut("artifacts").and_then(Value::as_array_mut) {
        for x in a {
            if let Some(o) = x.as_object_mut() {
                o.remove("path");
            }
        }
    }
    out
}
pub fn artifact_path(card: &Value) -> Option<std::path::PathBuf> {
    card.pointer("/artifacts/0/path")
        .and_then(Value::as_str)
        .map(Into::into)
}

/// Advance only receipts belonging to this job. Returns at a human decision,
/// a terminal result, or unknown outcome. Polls reuse the original heartbeat;
/// exports reuse their original request id and directory on every poll.
pub async fn advance(
    session: &mut JianyingSession,
    card: &mut Value,
    first: Option<Value>,
    timeout: Duration,
    export_audio: bool,
) -> Result<()> {
    if card["stage"] == "needs_confirmation"
        && card.get("task_id").is_some()
        && !card
            .get("interactions")
            .and_then(Value::as_array)
            .is_some_and(|a| a.iter().any(|x| x["can_confirm"] == json!(true)))
    {
        // Recovery for older job files written before the actionable-card fix.
        card["stage"] = json!("running");
        card["message"] = json!("已回传选择，正在继续查询原剪映任务。");
    }
    if card["stage"] == "failed"
        && card.get("status").and_then(Value::as_str) == Some("completed")
        && card.get("task_id").is_some()
        && card.get("export_action").is_some()
        && card.get("ready") != Some(&json!(true))
    {
        // A previous export call failed after the native voice was already
        // completed. Retry only the recorded export id/directory; never
        // regenerate audio or create another task.
        card["stage"] = json!("accepted");
        card["message"] = json!("剪映任务已完成，正在继续原导出。");
    }
    let deadline = tokio::time::Instant::now() + timeout;
    let mut next = first;
    let mut acknowledged = false;
    loop {
        if let Some(raw) = next.take() {
            let was_switch = card["stage"] == "needs_switch"
                && !raw.get("isError").and_then(Value::as_bool).unwrap_or(false)
                && raw.get("accepted") != Some(&json!(false));
            let updated = normalize(&raw, Some(card))?;
            *card = updated;
            if card.get("cancelling") == Some(&json!(true))
                && card["stage"] == "accepted"
                && card["status"] != "completed"
                && card["status"] != "cancelled"
            {
                // cancel_task acknowledgement is not the stop terminal state.
                card["stage"] = json!("running");
                card["message"] = json!("原任务正在停止，返回停止终态前不会报告已取消。");
            }
            acknowledged = {
                let unpacked = body(&raw);
                let v = unpacked.as_ref();
                let projection = v.get("status").is_some()
                    || v.get("heartbeat").is_some()
                    || v.get("interactions").is_some()
                    || v.get("artifacts").is_some();
                !projection
                    && (card.get("accepted") == Some(&json!(true))
                        || card.get("ready") == Some(&json!(true)))
            };
            // respond_interaction/common drafts may acknowledge the decision
            // without returning the task projection. An acknowledgement is
            // not evidence that generation started or completed. Read the
            // same original task, never submit another one.
            if card["stage"] == "accepted"
                && card.get("ready") != Some(&json!(true))
                && card.get("status").and_then(Value::as_str) != Some("completed")
                && card.get("task_id").is_some()
            {
                card["stage"] = json!("running");
            }
            if card["stage"] == "accepted"
                && card.get("ready") == Some(&json!(true))
                && card.get("task_id").is_none()
                && card.get("continuation").is_some()
            {
                let cont = card["continuation"].clone();
                next = Some(
                    session
                        .call_raw(
                            cont["tool"].as_str().unwrap_or(""),
                            cont["arguments"].clone(),
                            true,
                        )
                        .await?,
                );
                continue;
            }
            if was_switch && card["stage"] == "accepted" {
                if card.get("task_id").is_none() {
                    if let Some(cont) = card.get("continuation").cloned() {
                        let name = cont["tool"]
                            .as_str()
                            .ok_or_else(|| FrameError::External("剪映原请求缺失。".into()))?;
                        next = Some(
                            session
                                .call_raw(name, cont["arguments"].clone(), true)
                                .await?,
                        );
                        continue;
                    }
                }
            }
        }
        if card["stage"] == "running" {
            if tokio::time::Instant::now() >= deadline {
                card["stage"] = json!("failed");
                card["message"]=json!(format!("剪映仍在处理原任务（{}）。结果尚未核实，小芽不会重复新建或提交。请稍后在原任务处继续查询。",card["task_id"].as_str().unwrap_or("未返回编号")));
                return Ok(());
            }
            let args = if acknowledged {
                json!({"kind":"editor","taskId":card["task_id"]})
            } else if let Some(h) = card.get("heartbeat") {
                let mut a = h.clone();
                if let Some(t) = card.get("task_id").and_then(Value::as_str) {
                    a["taskId"] = json!(t);
                }
                a
            } else if let Some(t) = card.get("task_id").and_then(Value::as_str) {
                json!({"kind":"editor","taskId":t})
            } else {
                card["stage"] = json!("failed");
                card["message"] = json!(format!(
                    "剪映回执没有任务编号或查询动作；结果待核对。回执说明：{}",
                    card["message"].as_str().unwrap_or("未返回说明")
                ));
                return Ok(());
            };
            tokio::time::sleep(Duration::from_millis(2500)).await;
            match session.call_raw("get_task", args, true).await {
                Ok(raw) => next = Some(raw),
                Err(FrameError::External(m))
                    if m.contains("agent_sessions_unavailable")
                        || m.contains("target_project_not_ready") =>
                {
                    if tokio::time::Instant::now() >= deadline {
                        card["stage"] = json!("failed");
                        card["message"] =
                            json!("剪映会话准备超时，原任务已保存，请稍后查询；不会重新提交。");
                    }
                }
                Err(e) => return Err(e),
            }
            continue;
        }
        break;
    }
    if card["stage"] == "accepted"
        && card.get("ready") != Some(&json!(true))
        && card.get("status").and_then(Value::as_str) == Some("completed")
        && export_audio
    {
        let pid = card["project_id"]
            .as_str()
            .ok_or_else(|| {
                FrameError::External("剪映已完成但没有返回草稿编号，无法核验导出。".into())
            })?
            .to_string();
        if card.get("export_action").is_none() {
            let dir = std::env::temp_dir().join(format!(
                "xiaoya-jianying-export-{}",
                uuid::Uuid::new_v4().simple()
            ));
            std::fs::create_dir_all(&dir)?;
            card["export_action"] = json!({"projectId":pid,"requestId":uuid::Uuid::new_v4().to_string(),"confirmed":true,"outputs":["audio"],"directory":dir,"title":"xiaoya"});
        }
        // Older failed jobs may contain the never-valid `kind` field. Strip it
        // before reusing the exact same export requestId and directory.
        if let Some(action) = card.get_mut("export_action").and_then(Value::as_object_mut) {
            action.remove("kind");
        }
        if let Some(previous) = card.get("export_heartbeat") {
            card["export_action"] = previous.clone();
        }
        loop {
            if tokio::time::Instant::now() >= deadline {
                card["stage"] = json!("failed");
                card["message"] =
                    json!("剪映导出结果尚未确认；保留原导出，请稍后查询，不重复导出。");
                return Ok(());
            }
            let raw = match session
                .call_raw("export_video", card["export_action"].clone(), true)
                .await
            {
                Ok(v) => v,
                Err(e) => {
                    card["stage"] = json!("failed");
                    card["message"] = json!(e.to_string());
                    return Ok(());
                }
            };
            let unpacked = body(&raw);
            let v = unpacked.as_ref();
            if v.get("accepted") == Some(&json!(false)) || v.get("error").is_some() {
                card["stage"] = json!("failed");
                card["message"] = json!(msg(v));
                return Ok(());
            }
            let a = audio_artifacts(v);
            if !a.is_empty() {
                card["artifacts"] = json!(a);
            }
            if let Some(m) = v.get("lastMessage").and_then(Value::as_str) {
                if !m.is_empty() {
                    card["message"] = json!(m);
                }
            }
            let s = v.get("status").and_then(Value::as_str).unwrap_or("");
            if s == "waiting_user"
                && v.get("phase").and_then(Value::as_str) == Some("export")
                && v.get("code").and_then(Value::as_str) == Some("project_switch_required")
            {
                // The voice is already generated and exported state survives
                // Jianying restarts. If another/no draft is open, the official
                // exporter asks the user to bring back the original draft. Ask
                // in Xiaoya; do not create/resubmit the TTS task, and do not
                // blindly retry an export that requires confirmation.
                if let Some(a) = v
                    .get("heartbeat")
                    .and_then(|h| h.get("arguments"))
                    .filter(|a| a.is_object())
                {
                    card["export_action"] = a.clone();
                    card["export_heartbeat"] = a.clone();
                }
                let pid = card
                    .get("project_id")
                    .and_then(Value::as_str)
                    .ok_or_else(|| {
                        FrameError::Conflict("原配音工程编号缺失，无法恢复导出。".into())
                    })?;
                let current = session
                    .call_raw("get_jianying_state", json!({"kind":"editor"}), false)
                    .await;
                let current_pid = current.ok().and_then(|raw| {
                    body(&raw)
                        .get("projectId")
                        .and_then(Value::as_str)
                        .filter(|x| !x.is_empty())
                        .map(str::to_string)
                });
                let host = card.get("host_id").and_then(Value::as_str).unwrap_or("");
                let mut open = json!({"kind":"editor","projectId":pid});
                if !host.is_empty() {
                    open["hostConversationId"] = json!(host);
                }
                if let Some(cur) = current_pid.filter(|cur| cur != pid) {
                    open["confirmed"] = json!(true);
                    open["switchFromProjectId"] = json!(cur);
                }
                card["resume"] = json!({"tool":"open_project","arguments":open});
                card["stage"] = json!("needs_export_open");
                // The native audio task remains completed. The pending action
                // is only an export precondition, not a new TTS round.
                card["status"] = json!("completed");
                card["terminal"] = json!(false);
                card["code"] = json!("project_switch_required");
                card["message"]=json!("剪映已完成原配音，但当前没有打开原工程。请确认由小芽打开原工程并继续取回这一次的音频；不会重新生成配音。");
                return Ok(());
            }
            if matches!(s, "completed" | "partial") {
                if card
                    .get("artifacts")
                    .and_then(Value::as_array)
                    .is_some_and(|a| !a.is_empty())
                {
                    card["stage"] = json!("completed");
                    card["terminal"] = json!(true);
                    card["message"] = json!("剪映已导出音频，等待小芽核验声音。");
                } else {
                    card["stage"] = json!("failed");
                    card["message"]=json!("剪映导出声称结束，但没有可核验的本地音频产物；文字回复不能当成功，也不会自动重新提交。");
                }
                return Ok(());
            }
            if matches!(s, "failed" | "cancelled" | "canceled") {
                card["stage"] = json!("failed");
                card["message"] = json!(msg(v));
                return Ok(());
            }
            if let Some(h) = v.get("heartbeat") {
                if let Some(a) = h.get("arguments").filter(|a| a.is_object()) {
                    card["export_heartbeat"] = a.clone();
                }
            }
            tokio::time::sleep(Duration::from_millis(1500)).await;
        }
    }
    Ok(())
}

/// After the user confirms opening the original generated-audio draft, keep
/// the saved export request and resume it. This deliberately does not call
/// get_task again: older native task objects can be gone after a client
/// restart even though the already-generated audio is still exportable.
pub fn after_export_open(card: &Value, raw: &Value) -> Result<Value> {
    let unpacked = body(raw);
    let v = unpacked.as_ref();
    let opened = v.get("projectId").and_then(Value::as_str)
        == card.get("project_id").and_then(Value::as_str)
        && v.get("ready") == Some(&json!(true))
        && v.get("error").is_none()
        && raw.get("isError") != Some(&json!(true));
    if !opened {
        return Err(FrameError::Conflict(format!(
            "原工程尚未就绪，未继续导出；原配音保留。剪映说明：{}",
            msg(v)
        )));
    }
    let mut next = card.clone();
    next["stage"] = json!("accepted");
    next["status"] = json!("completed");
    next["message"] = json!("原工程已打开，正在继续原导出。");
    if let Some(o) = next.as_object_mut() {
        o.remove("ready");
        o.remove("resume");
        o.remove("code");
        o.remove("interactions");
        o.remove("_observed");
        o.remove("terminal");
    }
    Ok(next)
}

/// User decision: inputs are only a choice and a real candidate id. False/None
/// cancel is handled by the caller without invoking another tool. On cancel of
/// a submitted task we explicitly request cancellation of the original task
/// only after the click, then continue observing its heartbeat.
pub fn response(card: &Value, choice: &str, option: Option<&str>) -> Result<Value> {
    let kind = card["stage"].as_str().unwrap_or("");
    if kind == "needs_export_open" {
        if choice != "confirm" {
            return Err(FrameError::Conflict(
                "恢复音频导出只需确认是否打开原工程。".into(),
            ));
        }
        let a = card
            .get("resume")
            .filter(|a| {
                a.get("tool") == Some(&json!("open_project"))
                    && a.get("arguments")
                        .and_then(|x| x.get("projectId"))
                        .and_then(Value::as_str)
                        == card.get("project_id").and_then(Value::as_str)
            })
            .ok_or_else(|| {
                FrameError::Conflict("没有可确认的原工程恢复动作，请刷新原导出。".into())
            })?;
        return Ok(a.clone());
    }
    if kind == "needs_reply" {
        if choice != "reply" {
            return Err(FrameError::Validation(
                "剪映助手在等你的回答，请填写答复后再继续原任务。".into(),
            ));
        }
        let reply = option
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                FrameError::Validation("请先填写要回传给剪映的语音要求，例如自然男声。".into())
            })?;
        if reply.chars().count() > 500
            || reply
                .chars()
                .any(|c| c.is_control() && c != '\n' && c != '\t')
        {
            return Err(FrameError::Validation("答复应为 1–500 个普通字符。".into()));
        }
        let ctx = card
            .get("_followup_context")
            .filter(|x| x.is_object())
            .ok_or_else(|| {
                FrameError::Conflict(
                    "原任务缺少可验证的续聊会话，请先点“继续查询”重新读取原任务。".into(),
                )
            })?;
        let tid = card
            .get("task_id")
            .and_then(Value::as_str)
            .ok_or_else(|| FrameError::Conflict("原任务编号缺失。".into()))?;
        if ctx.get("task_id").and_then(Value::as_str) != Some(tid) {
            return Err(FrameError::Conflict(
                "续聊上下文不属于当前原任务，已拒绝发送。".into(),
            ));
        }
        let pid = card
            .get("project_id")
            .and_then(Value::as_str)
            .ok_or_else(|| FrameError::Conflict("原草稿编号缺失。".into()))?;
        let host = card
            .get("host_id")
            .and_then(Value::as_str)
            .ok_or_else(|| FrameError::Conflict("原会话标识缺失。".into()))?;
        let sid = ctx
            .get("agent_session_id")
            .and_then(Value::as_str)
            .ok_or_else(|| FrameError::Conflict("原会话绑定缺失，请刷新原任务。".into()))?;
        let cv = ctx
            .get("context_version")
            .and_then(Value::as_str)
            .ok_or_else(|| FrameError::Conflict("原上下文版本缺失，请刷新原任务。".into()))?;
        return Ok(
            json!({"tool":"submit_task","arguments":{"kind":"editor","projectId":pid,"requestId":uuid::Uuid::new_v4().to_string(),"hostConversationId":host,"agentSessionId":sid,"contextVersion":cv,"user_request":reply}}),
        );
    }
    if choice == "cancel" {
        let tid = card.get("task_id").and_then(Value::as_str).ok_or_else(|| {
            FrameError::Conflict("该草稿切换尚未提交任务，取消不会调用剪映。".into())
        })?;
        if kind == "needs_switch" && card.get("task_id").is_none() {
            return Err(FrameError::Conflict("取消切换即可保留原草稿。".into()));
        }
        return Ok(
            json!({"tool":"cancel_task","arguments":{"kind":"editor","taskId":tid,"confirmed":true},"cancelled":true}),
        );
    }
    if choice != "confirm" {
        return Err(FrameError::Validation("未知的确认选择。".into()));
    }
    if kind == "needs_switch" {
        let a = card
            .get("resume")
            .filter(|_| {
                matches!(
                    card.get("code").and_then(Value::as_str),
                    Some("project_switch_required")
                )
            })
            .or_else(|| card.get("next").filter(|a| a["tool"] == "open_project"))
            .ok_or_else(|| FrameError::Conflict("原回执没有可确认的切换动作。".into()))?;
        return Ok(a.clone());
    }
    let observed = card
        .get("_observed")
        .and_then(Value::as_array)
        .ok_or_else(|| FrameError::Conflict("没有待回传的剪映选择。".into()))?;
    let tid = card
        .get("task_id")
        .and_then(Value::as_str)
        .ok_or_else(|| FrameError::Conflict("原任务编号缺失。".into()))?;
    let request_id = uuid::Uuid::new_v4().to_string();
    if let Some(item) = observed
        .iter()
        .find(|x| x["kind"] == json!("script") && x["canConfirm"] == json!(true))
    {
        let mut args = json!({"kind":"editor","interactionType":"script","taskId":tid,"interactionId":item.get("interactionId"),"requestId":request_id});
        if let Some(v) = option.filter(|v| !v.is_empty()) {
            if let Some(voices) = item
                .get("voices")
                .and_then(Value::as_array)
                .filter(|a| !a.is_empty())
            {
                if !voices.iter().any(|x| x.get("value") == Some(&json!(v))) {
                    return Err(FrameError::Validation(
                        "请选择本次剪映回执列出的音色。".into(),
                    ));
                }
                args["voice"] = json!(v);
            }
        }
        return Ok(json!({"tool":"respond_interaction","arguments":args}));
    }
    if let Some(item) = observed.iter().find(|x| {
        x["kind"] == "commerce"
            && x.get("commerce").and_then(|c| c.get("canConfirm")) == Some(&json!(true))
    }) {
        let c = &item["commerce"];
        let rev = c
            .get("confirmationRevision")
            .and_then(Value::as_str)
            .filter(|v| v.len() == 64)
            .ok_or_else(|| FrameError::Conflict("积分确认已变化，请查询原任务。".into()))?;
        return Ok(
            json!({"tool":"respond_interaction","arguments":{"kind":"editor","interactionType":"commerce","taskId":tid,"interactionId":item.get("interactionId"),"requestId":request_id,"confirmed":true,"confirmationRevision":rev}}),
        );
    }
    if let Some(item) = observed
        .iter()
        .find(|x| x["kind"] == json!("questions") && x["canConfirm"] == json!(true))
    {
        let q = item
            .get("questions")
            .and_then(Value::as_array)
            .and_then(|a| a.first())
            .ok_or_else(|| FrameError::Conflict("当前问询没有可回答的选项。".into()))?;
        let opt = option.ok_or_else(|| FrameError::Validation("请先选择候选选项。".into()))?;
        let valid = q
            .get("options")
            .or_else(|| q.get("choices"))
            .and_then(Value::as_array)
            .is_some_and(|a| {
                a.iter().any(|x| {
                    x.as_str() == Some(opt)
                        || x.get("id").and_then(Value::as_str) == Some(opt)
                        || x.get("value").and_then(Value::as_str) == Some(opt)
                })
            });
        if !valid {
            return Err(FrameError::Validation("请选择剪映回执列出的选项。".into()));
        }
        return Ok(
            json!({"tool":"respond_interaction","arguments":{"kind":"editor","interactionType":"questions","taskId":tid,"interactionId":item.get("interactionId"),"requestId":request_id,"expectedRevision":item.get("expectedRevision"),"actionId":"submit","answers":[{"id":q.get("id"),"selected":[opt]}]}}),
        );
    }
    Err(FrameError::Conflict(
        "当前没有可由小芽回传的确认，请先查询原任务。".into(),
    ))
}

#[cfg(test)]
mod receipt_tests {
    use super::*;

    #[test]
    fn completed_task_preserves_private_context_for_same_draft_continuation() {
        let raw = json!({
            "taskId":"task-one","projectId":"draft-one","hostConversationId":"host-one",
            "status":"completed","terminal":true,"outcome":"verified",
            "lastMessage":"已完成第一幕配音。",
            "activeAgentSessionId":"session-one",
            "context":{"contextVersion":"context:7"}
        });
        let card = normalize(&raw, None).unwrap();
        assert_eq!(card["stage"], "accepted");
        assert_eq!(card["_session_context"]["agent_session_id"], "session-one");
        assert_eq!(card["_session_context"]["context_version"], "context:7");
        assert_eq!(card["host_id"], "host-one");
        let public = public_view(&card);
        assert!(public.get("_session_context").is_none());
        assert_eq!(public["host_id"], "host-one");
    }

    #[test]
    fn content_only_error_is_unwrapped_and_never_becomes_a_running_task() {
        let raw = json!({
            "content": [{"type": "text", "text": r#"{"error":"Invalid tool or arguments","status":"not_submitted","accepted":false,"userGuidance":{"code":"request_failed","message":"本次操作未成功，具体原因见返回的错误。"}}"#}],
            "isError": false
        });
        let card = normalize(&raw, None).unwrap();
        assert_eq!(card["stage"], "failed");
        assert!(card["message"]
            .as_str()
            .unwrap()
            .contains("Invalid tool or arguments"));
        assert!(card["message"].as_str().unwrap().contains("request_failed"));
        assert_eq!(card["is_error"], false);
        assert_eq!(public_view(&card).get("_diagnostic"), None);
    }

    #[test]
    fn content_only_success_ack_is_visible_for_diagnosis_but_never_invents_a_task_id() {
        let raw = json!({
            "content": [{"type": "text", "text": r#"{"accepted":true,"status":"starting","message":"正在打开草稿"}"#}],
            "isError": false
        });
        let card = normalize(&raw, None).unwrap();
        assert_eq!(card["stage"], "running");
        assert!(card.get("task_id").is_none());
        assert_eq!(card["message"], "正在打开草稿");
        assert!(card["_diagnostic"]["payload_keys"]
            .as_array()
            .unwrap()
            .iter()
            .any(|k| k == "accepted"));
        assert_eq!(public_view(&card).get("_diagnostic"), None);
    }

    #[test]
    fn accepted_voice_response_without_actionable_card_keeps_polling_original_task() {
        let prior = json!({
            "task_id": "task-1", "project_id": "draft-1", "host_id": "host-1",
            "stage": "needs_confirmation",
            "interactions": [{"id": "ask", "kind": "script", "can_confirm": true}],
            "_observed": [{"kind": "script", "interactionId": "ask", "canConfirm": true}]
        });
        let raw = json!({
            "taskId": "task-1", "projectId": "draft-1", "status": "waiting_user",
            "terminal": false, "message": "正在处理",
            "interactions": [{"interactionId": "ask", "kind": "script", "canConfirm": false}]
        });
        let card = normalize(&raw, Some(&prior)).unwrap();
        assert_eq!(card["stage"], "running");
        assert_eq!(card["task_id"], "task-1");
        assert_eq!(card["project_id"], "draft-1");
        assert_eq!(card["interactions"][0]["can_confirm"], false);
        assert_eq!(public_view(&card).get("_observed"), None);
    }

    #[test]
    fn cancelled_switch_keeps_specific_native_reason_and_code_not_generic_guidance() {
        let raw = json!({
            "code": "project_switch_cancelled",
            "userGuidance": {"code":"request_failed","message":"本次操作未成功，具体原因见返回的错误。"}
        });
        let card = normalize(&raw, None).unwrap();
        assert_eq!(card["stage"], "failed");
        let m = card["message"].as_str().unwrap();
        assert!(m.contains("project_switch_cancelled"));
        assert!(!m.contains("具体原因见返回的错误"));
    }

    #[test]
    fn specific_error_with_generic_guidance_keeps_both_facts() {
        let raw = json!({"error":"已取消关闭当前草稿，未切换草稿或开始预览。","code":"project_switch_cancelled","userGuidance":{"message":"本次操作未成功，具体原因见返回的错误。"}});
        let card = normalize(&raw, None).unwrap();
        assert_eq!(card["stage"], "failed");
        let m = card["message"].as_str().unwrap();
        assert!(m.contains("已取消关闭当前草稿"));
        assert!(m.contains("project_switch_cancelled"));
    }
}

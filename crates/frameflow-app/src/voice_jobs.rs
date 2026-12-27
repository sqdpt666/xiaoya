//! Durable application-level Jianying voice jobs. They survive a closed popup,
//! page reload and app restart. HTTP only advances a job; browser input never
//! supplies native MCP arguments, tokens or revisions.
use crate::StudioService;
use frameflow_adapters::jianying::JianyingClient;
use frameflow_adapters::jianying_voice_job::{
    advance, after_export_open, artifact_path, normalize, public_view, response,
};
use frameflow_core::config::{AppConfig, JianyingConfig, TtsProviderKind};
use frameflow_core::error::{FrameError, Result};
use frameflow_core::util::{atomic_write_json, now_rfc3339};
use frameflow_media::MediaEngine;
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;

const VOICE_JOB_TOOLS: [&str; 7] = [
    "create_and_submit_task",
    "get_task",
    "export_video",
    "respond_interaction",
    "open_project",
    "cancel_task",
    "submit_task",
];

fn validate_job_id(id: &str) -> Result<()> {
    uuid::Uuid::parse_str(id).map_err(|_| FrameError::Validation("配音任务编号无效。".into()))?;
    Ok(())
}

impl StudioService {
    fn voice_job_path(&self, id: &str) -> Result<PathBuf> {
        validate_job_id(id)?;
        Ok(self.root.join("data/voice-jobs").join(format!("{id}.json")))
    }
    fn load_voice_job(&self, id: &str) -> Result<Value> {
        let raw = fs::read(self.voice_job_path(id)?).map_err(|err| {
            if err.kind() == std::io::ErrorKind::NotFound {
                FrameError::NotFound("没有找到这条剪映配音任务。".into())
            } else {
                FrameError::Io(err)
            }
        })?;
        Ok(serde_json::from_slice(&raw)?)
    }
    fn save_voice_job(&self, job: &Value) -> Result<()> {
        let path = self.voice_job_path(job["id"].as_str().unwrap_or(""))?;
        atomic_write_json(&path, job)?;
        Ok(())
    }
    fn voice_job_envelope(&self, job: &Value) -> Value {
        let state = public_view(&job["state"]);
        let mut out = json!({"job_id":job["id"], "kind":job["kind"], "created_at":job["created_at"], "job": state,
            "preview":job.get("preview").filter(|v|!v.is_null())});
        for key in [
            "project_id",
            "scene_index",
            "scene_id",
            "script_hash",
            "output",
        ] {
            if let Some(value) = job.get(key).filter(|v| !v.is_null()) {
                out[key] = value.clone();
            }
        }
        out
    }
    fn jianying_job_config(&self) -> Result<(AppConfig, MediaEngine)> {
        let (cfg, media) = self.live.read().unwrap_or_else(|e| e.into_inner()).clone();
        if cfg.tts.provider != TtsProviderKind::Jianying {
            return Err(FrameError::Capability(
                "当前保存的配音来源不是剪映，请先保存并选择剪映配音。".into(),
            ));
        }
        if !cfg.jianying.enabled {
            return Err(FrameError::Capability(
                "剪映连接已停用，请先在应用连接中开启。".into(),
            ));
        }
        if !cfg.jianying.allow_write_tools {
            return Err(FrameError::Capability(
                "剪映配音需要读取助手会话、创建草稿和导出音频。请先允许剪映配音写入。".into(),
            ));
        }
        if let Err(err) = media.ffmpeg_version() {
            return Err(FrameError::Capability(format!("剪映配音暂不可用：{err}")));
        }
        Ok((cfg, media))
    }
    async fn open_voice_job_session(
        &self,
        config: &JianyingConfig,
    ) -> Result<frameflow_adapters::jianying::JianyingSession> {
        let session = JianyingClient::new(config)?.open().await?;
        // We can detect missing support before starting a new paid request.
        // Existing jobs may still query original tasks even if the connector
        // dropped an optional confirmation tool.
        Ok(session)
    }
    async fn unlock_voice_job(&self, initial: Option<Value>, mut job: Value) -> Result<Value> {
        let (cfg, _) = self.jianying_job_config()?;
        let mut session = self.open_voice_job_session(&cfg.jianying).await?;
        if initial.is_some() {
            for tool in VOICE_JOB_TOOLS {
                if !session.has_tool(tool) {
                    session.close().await;
                    return Err(FrameError::Capability(format!("当前剪映连接器没有 `{tool}`，无法完成应用内配音确认流程。请更新官方剪映连接器后重试；尚未提交新的配音任务。")));
                }
            }
        }
        let outcome: Result<()> = async {
            if initial.is_none() {
                // Preserve the user's explicit first action receipt across a
                // restart. Never infer a paid request from just opening a file.
                if job.pointer("/state/stage").and_then(Value::as_str)==Some("starting") {
                    return Err(FrameError::Conflict("原配音请求尚未确认是否提交。请核对剪映草稿，小芽不会凭已丢失的响应自动重试提交。".into()));
                }
            }
            let mut state=job["state"].clone();
            // `initial` is the internal action envelope built above, not a
            // response. Execute that original tool exactly once before handing
            // its real official receipt to the state machine. Passing the
            // envelope straight to advance() would echo our own arguments and
            // never reach the native connector.
            let first=match initial {
                Some(action)=>{
                    let tool=action.get("tool").and_then(Value::as_str)
                        .ok_or_else(||FrameError::Validation("初始剪映动作缺少工具名。".into()))?;
                    let arguments=action.get("arguments").cloned()
                        .ok_or_else(||FrameError::Validation("初始剪映动作缺少参数对象。".into()))?;
                    Some(session.call_raw(tool,arguments,true).await?)
                }
                None=>None,
            };
            advance(&mut session,&mut state,first,std::time::Duration::from_secs(cfg.jianying.call_timeout_secs.max(180)),true).await?;
            job["state"]=state;
            if job.pointer("/state/stage").and_then(Value::as_str)==Some("completed") {
                let path=artifact_path(&job["state"]).ok_or_else(||FrameError::External("剪映回执缺少可核验的音频文件。".into()))?;
                let imported=self.import_voice_wav(&path,"剪映配音")?;
                let mut preview=imported;
                preview["provider"]=json!("jianying");
                preview["text"]=job["text"].clone();
                preview["task_id"]=job["state"]["task_id"].clone();
                preview["project_id"]=job["state"]["project_id"].clone();
                preview["message"]=job["state"]["message"].clone();
                let label=if let Some(choice)=job.get("selected_voice_label").and_then(Value::as_str) {
                    choice.to_string()
                } else if let Some(p)=job.get("voice_preference").and_then(Value::as_str).filter(|v|!v.is_empty()) {
                    format!("剪映配音 · 偏好“{p}”（实际以剪映为准）")
                } else { "剪映自动音色".to_string() };
                preview["voice"]=json!(label);
                job["preview"]=preview;
                self.record_production_audio(&mut job)?;
                self.save_voice_job(&job)?;
                // Only files exported by this job into our own temp output
                // directory are cleaned. Never touch a user's project asset.
                let own_temp = std::env::temp_dir().join(format!("xiaoya-jianying-export-{}", job["id"].as_str().unwrap_or("")));
                // Connector-generated export directory uses its own UUID when
                // called from the app; keep the small receipt file for audit.
                let _=own_temp;
            }
            Ok(())
        }.await;
        session.close().await;
        if let Err(err) = outcome {
            job["state"]["stage"] = json!("failed");
            job["state"]["message"] = json!(err.to_string());
            let _ = self.save_voice_job(&job);
            return Err(err);
        }
        self.save_voice_job(&job)?;
        Ok(job)
    }

    /// Starting MCP happens before a task exists. If it fails, record that
    /// fact without claiming either that no draft or no cost was incurred.
    async fn run_new_voice_job(&self, initial: Value, mut job: Value) -> Result<Value> {
        if let Err(err) = self.jianying_job_config() {
            job["state"]["stage"] = json!("failed");
            job["state"]["message"] = json!(err.to_string());
            self.save_voice_job(&job)?;
            return Err(err);
        }
        let cfg = self.jianying_job_config()?.0;
        let session = match self.open_voice_job_session(&cfg.jianying).await {
            Ok(session) => session,
            Err(err) => {
                job["state"]["stage"] = json!("failed");
                job["state"]["message"] = json!(format!(
                    "未能启动剪映连接器；这条请求是否触及剪映尚未核实，不能视为成功。原因：{err}"
                ));
                self.save_voice_job(&job)?;
                return Err(err);
            }
        };
        session.close().await;
        self.unlock_voice_job(Some(initial), job).await
    }
    /// Start a new preview only after an explicit click. The initial call uses
    /// the official combined entry; no confirmation is fabricated or bypassed.
    pub async fn start_jianying_preview_job(
        &self,
        text: &str,
        preference: Option<&str>,
        request_write: bool,
    ) -> Result<Value> {
        if !request_write {
            return Err(FrameError::PermissionDenied(
                "本次试听需要创建剪映草稿、提交朗读和导出音频；请明确允许本次写入。".into(),
            ));
        }
        let (cfg, _) = self.jianying_job_config()?;
        let text = text.trim();
        if text.is_empty() || text.chars().count() > 200 {
            return Err(FrameError::Validation("试听文案应为 1–200 个字符。".into()));
        }
        let pref = preference
            .map(str::trim)
            .filter(|p| !p.is_empty() && *p != "自动选择")
            .map(str::to_string)
            .or_else(|| {
                cfg.tts
                    .voice
                    .clone()
                    .filter(|p| !p.trim().is_empty() && p != "自动选择")
            });
        if pref
            .as_deref()
            .is_some_and(|p| p.chars().count() > 80 || p.chars().any(char::is_control))
        {
            return Err(FrameError::Validation(
                "剪映音色偏好应为不超过 80 个字符的普通文字。".into(),
            ));
        }
        let _guard = self.preview_lock.try_lock().map_err(|_| {
            FrameError::Conflict("正在处理一项剪映配音；请等待当前试听结束或先暂不切换。".into())
        })?;
        let id = uuid::Uuid::new_v4().to_string();
        let host = format!("xiaoya-voice-{id}");
        let request_id = uuid::Uuid::new_v4().to_string();
        let prompt=match pref.as_deref() {
            Some(p)=>format!("请用剪映内置的文本朗读把下面台词生成真实配音，加到这条草稿的时间线上。若剪映的文本朗读工具需要指定音色，可以优先尝试音色偏好“{p}”；若需要我确认实际音色或口播稿，请先向我确认，不要自行更改台词。台词原文：{text}"),
            None=>format!("请用剪映内置的文本朗读把下面台词生成真实配音，加到这条草稿的时间线上。若剪映的文本朗读工具需要确认音色或口播稿，请先向我确认，不要自行更改台词。台词原文：{text}"),
        };
        let initial = json!({"tool":"create_and_submit_task","arguments":{"kind":"editor","requestId":request_id,"hostConversationId":host,"name":format!("小芽配音-{}",&id[..8]),"user_request":prompt}});
        let mut job = json!({"id":id,"kind":"preview","created_at":now_rfc3339(),"text":text,"voice_preference":pref,
            "state":{"stage":"starting","message":format!("正在创建剪映配音草稿。本次会向剪映提交 {text_len} 个字符，并使用剪映内置文本朗读；可能消耗积分。",text_len=text.chars().count())}});
        self.save_voice_job(&job)?;
        job = self.run_new_voice_job(initial, job).await?;
        Ok(self.voice_job_envelope(&job))
    }
    pub async fn get_jianying_voice_job(&self, id: &str) -> Result<Value> {
        let job = self.load_voice_job(id)?;
        Ok(self.voice_job_envelope(&job))
    }
    pub async fn latest_jianying_voice_job(&self, kind: Option<&str>) -> Result<Value> {
        let dir = self.root.join("data/voice-jobs");
        let mut latest: Option<(std::time::SystemTime, Value)> = None;
        if let Ok(entries) = fs::read_dir(dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|s| s.to_str()) != Some("json") {
                    continue;
                }
                let Ok(raw) = fs::read(&path) else {
                    continue;
                };
                let Ok(job) = serde_json::from_slice::<Value>(&raw) else {
                    continue;
                };
                if kind.is_some_and(|k| job["kind"].as_str() != Some(k)) {
                    continue;
                }
                let modified = entry
                    .metadata()
                    .and_then(|m| m.modified())
                    .unwrap_or(std::time::UNIX_EPOCH);
                if latest.as_ref().is_none_or(|(t, _)| modified > *t) {
                    latest = Some((modified, job));
                }
            }
        }
        Ok(json!({"job":latest.map(|(_,j)|self.voice_job_envelope(&j))}))
    }
    /// Advance an existing job. This only polls its original task / export;
    /// a new request or switch cannot be started here.
    pub async fn advance_jianying_voice_job(&self, id: &str) -> Result<Value> {
        let _guard = self
            .preview_lock
            .try_lock()
            .map_err(|_| FrameError::Conflict("正在处理这条配音任务，请稍后刷新。".into()))?;
        let job = self.load_voice_job(id)?;
        if matches!(
            job.pointer("/state/stage").and_then(Value::as_str),
            Some("running") | Some("starting")
        ) {
            // starting means the first response was lost. Do not unknowingly
            // submit a second request. Unlock only resumes that original job
            // when its continuation is present.
            if job.pointer("/state/stage").and_then(Value::as_str) == Some("starting") {
                return Err(FrameError::Conflict("原请求的提交结果不明确，小芽不会重新建稿或重复提交。请先在剪映草稿中核对原任务。".into()));
            }
        }
        let job = self.unlock_voice_job(None, job).await?;
        Ok(self.voice_job_envelope(&job))
    }
    /// Apply a click from our UI. Only a real current option is accepted.
    /// Cancelling a switch leaves the already-open draft untouched.
    pub async fn decide_jianying_voice_job(
        &self,
        id: &str,
        choice: &str,
        option: Option<&str>,
    ) -> Result<Value> {
        let _guard = self
            .preview_lock
            .try_lock()
            .map_err(|_| FrameError::Conflict("正在处理这条配音任务，请稍后再确认。".into()))?;
        let mut job = self.load_voice_job(id)?;
        if !matches!(
            job.pointer("/state/stage").and_then(Value::as_str),
            Some("needs_switch")
                | Some("needs_confirmation")
                | Some("needs_reply")
                | Some("needs_export_open")
        ) {
            return Err(FrameError::Conflict(
                "当前不需要确认；如果页面较旧，请刷新任务状态。".into(),
            ));
        }
        let action = response(&job["state"], choice, option)?;
        if job["state"]["stage"] == json!("needs_export_open") {
            if choice != "confirm" {
                return Err(FrameError::Conflict(
                    "请确认是否重新打开原配音工程。".into(),
                ));
            }
            let (cfg, _) = self.jianying_job_config()?;
            let mut session = self.open_voice_job_session(&cfg.jianying).await?;
            let opened = match session
                .call_raw("open_project", action["arguments"].clone(), true)
                .await
            {
                Ok(v) => v,
                Err(e) => {
                    session.close().await;
                    return Err(e);
                }
            };
            let resumed = match after_export_open(&job["state"], &opened) {
                Ok(next) => next,
                Err(e) => {
                    session.close().await;
                    return Err(e);
                }
            };
            job["state"] = resumed;
            job["state"]["message"] = json!("原工程已打开，正在继续原导出；不会重新生成配音。");
            self.save_voice_job(&job)?;
            let outcome: Result<()> = async {
                let mut state = job["state"].clone();
                advance(
                    &mut session,
                    &mut state,
                    None,
                    std::time::Duration::from_secs(cfg.jianying.call_timeout_secs.max(180)),
                    true,
                )
                .await?;
                job["state"] = state;
                if job.pointer("/state/stage").and_then(Value::as_str) == Some("completed") {
                    let path = artifact_path(&job["state"]).ok_or_else(|| {
                        FrameError::External("剪映回执缺少可核验的音频文件。".into())
                    })?;
                    let mut preview = self.import_voice_wav(&path, "剪映配音")?;
                    preview["provider"] = json!("jianying");
                    preview["text"] = job["text"].clone();
                    preview["task_id"] = job["state"]["task_id"].clone();
                    preview["project_id"] = job["state"]["project_id"].clone();
                    preview["message"] = job["state"]["message"].clone();
                    preview["voice"] = job
                        .get("selected_voice_label")
                        .cloned()
                        .unwrap_or_else(|| json!("剪映自动音色"));
                    job["preview"] = preview;
                    self.record_production_audio(&mut job)?;
                }
                Ok(())
            }
            .await;
            session.close().await;
            if let Err(err) = outcome {
                job["state"]["message"] = json!(err.to_string());
                let _ = self.save_voice_job(&job);
                return Err(err);
            }
            self.save_voice_job(&job)?;
            return Ok(self.voice_job_envelope(&job));
        }
        if choice == "cancel" && job["state"]["code"].as_str() == Some("project_switch_required") {
            job["state"]["stage"] = json!("cancelled");
            job["state"]["message"] =
                json!("你没有切换草稿。原草稿保持打开，本次没有提交剪映配音任务。");
            job["state"]["interactions"] = json!([]);
            self.save_voice_job(&job)?;
            return Ok(self.voice_job_envelope(&job));
        }
        if choice == "cancel" && job["state"]["code"].as_str() == Some("commerce_confirmation") {
            // Declining a charge is not cancelling an in-flight task. Leave
            // the original task untouched and wait for a later explicit choice.
            job["state"]["message"]=json!("尚未同意本次积分消耗，没有回传确认，也没有停止原任务。可稍后重新确认；若要停止，请在剪映确认停止原任务。");
            self.save_voice_job(&job)?;
            return Ok(self.voice_job_envelope(&job));
        }
        if choice == "confirm" {
            if let Some(v) = option.filter(|v| !v.is_empty()) {
                let label = job["state"]["interactions"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .flat_map(|i| i["voices"].as_array().into_iter().flatten())
                    .find(|x| x["value"] == json!(v))
                    .and_then(|x| x["label"].as_str())
                    .unwrap_or(v);
                job["selected_voice_label"] = json!(label);
            }
        }
        if choice == "reply" {
            // This is the user's requested voice/style, not proof of what the
            // native assistant finally chose. Keep it separate from the final
            // voice label until a real audio receipt is available.
            job["user_reply"] = json!(option.unwrap_or("").trim());
        }
        // Keep the original private card before execute; the response carries
        // only a fully validated, current receipt instruction.
        let (cfg, _) = self.jianying_job_config()?;
        let mut session = self.open_voice_job_session(&cfg.jianying).await?;
        let name = action["tool"]
            .as_str()
            .ok_or_else(|| FrameError::External("剪映决策回执无效。".into()))?
            .to_string();
        let arguments = action["arguments"].clone();
        if !session.has_tool(&name) {
            session.close().await;
            return Err(FrameError::Capability(format!(
                "剪映连接器没有 `{name}`，原任务保留，尚未回传你的选择。"
            )));
        }
        let first = session.call_raw(&name, arguments, true).await;
        let next = match first {
            Ok(raw) => {
                if name == "cancel_task" {
                    job["state"]["cancelling"] = json!(true);
                }
                Some(raw)
            }
            Err(e) => {
                session.close().await;
                job["state"]["stage"] = json!("failed");
                job["state"]["message"] = json!(e.to_string());
                let _ = self.save_voice_job(&job);
                return Err(e);
            }
        };
        // Save the label/decision state before polling so it survives a crash
        // after the native acknowledgement too.
        job["state"]["message"] = json!("正在继续处理原剪映任务…");
        self.save_voice_job(&job)?;
        // Continue with the same session, including the original poll/export.
        let outcome: Result<()> = async {
            let mut state = job["state"].clone();
            advance(
                &mut session,
                &mut state,
                next,
                std::time::Duration::from_secs(cfg.jianying.call_timeout_secs.max(180)),
                true,
            )
            .await?;
            job["state"] = state;
            if job.pointer("/state/stage").and_then(Value::as_str) == Some("completed") {
                let path = artifact_path(&job["state"])
                    .ok_or_else(|| FrameError::External("剪映回执缺少可核验的音频文件。".into()))?;
                let mut preview = self.import_voice_wav(&path, "剪映配音")?;
                preview["provider"] = json!("jianying");
                preview["text"] = job["text"].clone();
                preview["task_id"] = job["state"]["task_id"].clone();
                preview["project_id"] = job["state"]["project_id"].clone();
                preview["message"] = job["state"]["message"].clone();
                preview["voice"] = job
                    .get("selected_voice_label")
                    .cloned()
                    .unwrap_or_else(|| json!("剪映自动音色"));
                job["preview"] = preview;
                self.record_production_audio(&mut job)?;
            }
            Ok(())
        }
        .await;
        session.close().await;
        if let Err(err) = outcome {
            job["state"]["stage"] = json!("failed");
            job["state"]["message"] = json!(err.to_string());
            let _ = self.save_voice_job(&job);
            return Err(err);
        }
        self.save_voice_job(&job)?;
        Ok(self.voice_job_envelope(&job))
    }

    /// Persist a completed production voice into the project's own immutable
    /// per-scene audio directory. The global preview file may be replaced by
    /// another audition; a production scene must never depend on it.
    pub(crate) fn record_production_audio(&self, job: &mut Value) -> Result<()> {
        if job.get("kind").and_then(Value::as_str) != Some("production")
            || job.pointer("/state/stage").and_then(Value::as_str) != Some("completed")
        {
            return Ok(());
        }
        if job
            .get("output")
            .and_then(|o| o.get("path"))
            .and_then(Value::as_str)
            .is_some()
        {
            return Ok(());
        }
        let project_id = job
            .get("project_id")
            .and_then(Value::as_str)
            .ok_or_else(|| FrameError::External("正式配音任务缺少项目编号。".into()))?;
        let index = job
            .get("scene_index")
            .and_then(Value::as_u64)
            .ok_or_else(|| FrameError::External("正式配音任务缺少分镜编号。".into()))?
            as usize;
        let script_hash = job
            .get("script_hash")
            .and_then(Value::as_str)
            .filter(|s| s.len() == 64)
            .ok_or_else(|| FrameError::External("正式配音任务缺少脚本指纹。".into()))?;
        let text = job
            .get("text")
            .and_then(Value::as_str)
            .ok_or_else(|| FrameError::External("正式配音任务缺少台词。".into()))?;
        let project = self.load_project(project_id)?;
        let script = project.script.as_ref().ok_or_else(|| {
            FrameError::Conflict("项目脚本已被移除，不能保存这条正式配音。".into())
        })?;
        if frameflow_core::util::stable_json_hash(script)? != script_hash {
            return Err(FrameError::Conflict(
                "项目脚本已变化，这条配音属于旧版本，不能作为当前正式配音。".into(),
            ));
        }
        let scene = script
            .scenes
            .get(index)
            .ok_or_else(|| FrameError::Conflict("项目分镜已变化，不能保存这条正式配音。".into()))?;
        if scene.narration != text {
            return Err(FrameError::Conflict(
                "这一幕的台词已变化，原配音不能用于当前脚本。".into(),
            ));
        }
        let source = artifact_path(&job["state"])
            .ok_or_else(|| FrameError::External("剪映完成回执没有可核验的音频路径。".into()))?;
        let media = self.media();
        let pcm = media
            .normalize_pcm(&source)
            .map_err(|_| FrameError::External("剪映导出的正式配音无法解码。".into()))?;
        if pcm.len() < 8
            || !pcm
                .chunks_exact(2)
                .any(|b| i16::from_le_bytes([b[0], b[1]]).unsigned_abs() > 16)
        {
            return Err(FrameError::External(
                "剪映导出的正式配音为静音或空音频，不能用于成片。".into(),
            ));
        }
        let relative = format!(
            "audio/jianying-production/scene-{index:03}-{}.wav",
            &script_hash[..16]
        );
        let dest = self.project_directory(project_id)?.join(&relative);
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent)?;
        }
        let temp = dest.with_extension(format!("tmp-{}", uuid::Uuid::new_v4().simple()));
        media.write_wav(&temp, &pcm)?;
        if dest.exists() {
            fs::remove_file(&dest)?;
        }
        fs::rename(&temp, &dest)?;
        let sha256 = frameflow_core::util::sha256_file(&dest)?;
        let seconds = pcm.len() as f64 / (48_000.0 * 4.0);
        job["output"] = json!({"path":relative,"bytes":fs::metadata(&dest)?.len(),"sha256":sha256,"duration_sec":seconds,"task_id":job.pointer("/state/task_id").cloned().unwrap_or(Value::Null),"project_id":job.pointer("/state/project_id").cloned().unwrap_or(Value::Null)});
        Ok(())
    }

    /// Start one explicitly requested scene of a formal production. Every
    /// scene is its own persisted Jianying request; no batch auto-confirms
    /// voice choices or charges. Existing active or completed work for the
    /// same project/script/scene is returned rather than submitted twice.
    pub async fn start_jianying_production_job(
        &self,
        project_id: &str,
        scene_index: usize,
        request_write: bool,
    ) -> Result<Value> {
        if !request_write {
            return Err(FrameError::PermissionDenied(
                "生成正式剪映配音会创建草稿并可能消耗积分，请明确允许这一次写入。".into(),
            ));
        }
        let (cfg, _) = self.jianying_job_config()?;
        let project = self.load_project(project_id)?;
        self.editorial_ready(&project)?;
        let script = project
            .script
            .as_ref()
            .ok_or_else(|| FrameError::Conflict("项目还没有脚本，请先生成或编辑脚本。".into()))?;
        let scene = script
            .scenes
            .get(scene_index)
            .ok_or_else(|| FrameError::Validation("指定的分镜不存在。".into()))?;
        let text = scene.narration.trim();
        if text.is_empty() {
            return Err(FrameError::Validation(
                "这一幕没有说话内容，无法生成配音。".into(),
            ));
        }
        if text.chars().count() > 1800 {
            return Err(FrameError::Validation(
                "单幕台词超过安全长度 1800 字，请先拆分为较短分镜，避免官方请求超长。".into(),
            ));
        }
        let script_hash = frameflow_core::util::stable_json_hash(script)?;
        let _guard = self.preview_lock.try_lock().map_err(|_| {
            FrameError::Conflict("正在处理一项剪映配音；请等待当前任务完成或确认。".into())
        })?;
        // Subsequent scenes use the official same-session continuation
        // `submit_task` in the already bound draft from the previous scene.
        // This avoids closing/reopening drafts for every scene. If the old
        // receipt lacks a recoverable binding, the caller still explicitly
        // starts a new draft through the existing confirmation flow.
        let mut followup = None;
        if scene_index > 0 {
            let prev_scene = &script.scenes[scene_index - 1];
            if let Some(mut prev) = self
                .find_production_job(
                    project_id,
                    scene_index - 1,
                    &script_hash,
                    &prev_scene.narration,
                )?
                .filter(|p| {
                    p.pointer("/state/stage").and_then(Value::as_str) == Some("completed")
                        && p.get("output").is_some()
                })
            {
                // Always refresh the bound session through official MCP.
                // Export/continuation adds messages, so the contextVersion in
                // the previous task receipt is stale for the next submit_task.
                let host = prev
                    .pointer("/state/host_id")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                let draft_id = prev
                    .pointer("/state/project_id")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                let refreshed = if host.is_empty() || draft_id.is_empty() {
                    None
                } else {
                    let mut session = self.open_voice_job_session(&cfg.jianying).await?;
                    let result = session
                        .call_raw(
                            "get_agent_sessions",
                            json!({"kind":"editor","hostConversationId":host,"projectId":draft_id}),
                            true,
                        )
                        .await
                        .ok();
                    session.close().await;
                    result
                };
                if let Some(raw) = refreshed {
                    if let Ok(next) = normalize(&raw, None) {
                        if let Some(ctx) = next.get("_session_context") {
                            prev["state"]["_session_context"] = ctx.clone();
                            self.save_voice_job(&prev)?;
                        }
                    }
                }
                if let Some(ctx) = prev.pointer("/state/_session_context").cloned() {
                    if ctx
                        .get("agent_session_id")
                        .and_then(Value::as_str)
                        .is_some()
                        && ctx.get("context_version").and_then(Value::as_str).is_some()
                    {
                        if let (Some(draft), Some(host)) = (
                            prev.pointer("/state/project_id").and_then(Value::as_str),
                            prev.pointer("/state/host_id").and_then(Value::as_str),
                        ) {
                            followup = Some((draft.to_string(), host.to_string(), ctx));
                        }
                    }
                }
            }
        }
        if let Some(existing) =
            self.find_production_job(project_id, scene_index, &script_hash, text)?
        {
            let stage = existing
                .pointer("/state/stage")
                .and_then(Value::as_str)
                .unwrap_or("");
            let is_followup =
                existing.get("transport").and_then(Value::as_str) == Some("submit_task");
            let same_strategy = followup.is_some() == is_followup;
            if same_strategy
                && matches!(
                    stage,
                    "starting"
                        | "running"
                        | "accepted"
                        | "needs_switch"
                        | "needs_confirmation"
                        | "needs_reply"
                        | "needs_export_open"
                )
            {
                return Ok(self.voice_job_envelope(&existing));
            }
            if stage == "completed" && existing.get("output").is_some() {
                return Ok(self.voice_job_envelope(&existing));
            }
        }
        let id = uuid::Uuid::new_v4().to_string();
        let request_id = uuid::Uuid::new_v4().to_string();
        let preference = cfg
            .tts
            .voice
            .clone()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty() && v != "自动选择");
        let pref_note=preference.as_deref().map(|p|format!("。如果可以，优先尝试音色偏好“{p}”；仍需我确认实际音色或稿子时请先询问，不要改写台词")).unwrap_or_default();
        let prompt=format!("请用剪映内置的文本朗读，把这一幕的台词生成真实配音并导出音频，供小芽正式视频制作使用。不要添加其他口播、音乐或改写台词{pref_note}。台词原文：{text}");
        if prompt.chars().count() > 2999 {
            return Err(FrameError::Validation(
                "这一幕的配音请求超过剪映官方单轮长度上限，请先拆分脚本。".into(),
            ));
        }
        let (host, transport, initial, starting_message) = if let Some((draft_id, prev_host, ctx)) =
            followup
        {
            let host = prev_host;
            let initial = json!({"tool":"submit_task","arguments":{"kind":"editor","projectId":draft_id,"requestId":request_id,"hostConversationId":host,
                "agentSessionId":ctx.get("agent_session_id"),"contextVersion":ctx.get("context_version"),"user_request":prompt}});
            (host, "submit_task", initial, format!("正在为正式制作第 {} 幕在已绑定的剪映草稿中续接配音，本幕 {} 个字符；可能消耗积分。",scene_index+1,text.chars().count()))
        } else {
            let host = format!("xiaoya-voice-{id}");
            let initial = json!({"tool":"create_and_submit_task","arguments":{"kind":"editor","requestId":request_id,"hostConversationId":host,"name":format!("小芽正式配音-{}-{:02}",&id[..8],scene_index+1),"user_request":prompt}});
            (
                host,
                "create_and_submit_task",
                initial,
                format!(
                    "正在为正式制作第 {} 幕创建剪映配音草稿，本幕 {} 个字符；可能消耗积分。",
                    scene_index + 1,
                    text.chars().count()
                ),
            )
        };
        let mut job = json!({"id":id,"kind":"production","created_at":now_rfc3339(),"project_id":project_id,"scene_index":scene_index,"scene_id":scene.id,"script_hash":script_hash,"text":text,"voice_preference":preference,"transport":transport,
            "state":{"stage":"starting","host_id":host,"message":starting_message}});
        self.save_voice_job(&job)?;
        job = self.run_new_voice_job(initial, job).await?;
        self.record_production_audio(&mut job)?;
        self.save_voice_job(&job)?;
        Ok(self.voice_job_envelope(&job))
    }

    fn find_production_job(
        &self,
        project_id: &str,
        scene_index: usize,
        script_hash: &str,
        text: &str,
    ) -> Result<Option<Value>> {
        let dir = self.root.join("data/voice-jobs");
        let mut found: Option<(std::time::SystemTime, Value)> = None;
        let entries = match fs::read_dir(dir) {
            Ok(e) => e,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e.into()),
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) != Some("json") {
                continue;
            }
            let Ok(raw) = fs::read(&path) else {
                continue;
            };
            let Ok(job) = serde_json::from_slice::<Value>(&raw) else {
                continue;
            };
            if job["kind"] != json!("production")
                || job["project_id"] != json!(project_id)
                || job["scene_index"] != json!(scene_index)
                || job["script_hash"] != json!(script_hash)
                || job["text"] != json!(text)
            {
                continue;
            }
            let modified = entry
                .metadata()
                .and_then(|m| m.modified())
                .unwrap_or(std::time::UNIX_EPOCH);
            if found.as_ref().is_none_or(|(t, _)| modified > *t) {
                found = Some((modified, job));
            }
        }
        Ok(found.map(|(_, j)| j))
    }

    /// Project-scoped job listing for restarting the UI after a page reload
    /// or closing Xiaoya. Only public receipts are returned.
    pub fn list_jianying_production_jobs(&self, project_id: &str) -> Result<Value> {
        let _ = self.project_directory(project_id)?;
        let project = self.load_project(project_id)?;
        let script_hash = project
            .script
            .as_ref()
            .map(frameflow_core::util::stable_json_hash)
            .transpose()?
            .unwrap_or_default();
        let dir = self.root.join("data/voice-jobs");
        let mut jobs: Vec<(std::time::SystemTime, Value)> = Vec::new();
        if let Ok(entries) = fs::read_dir(dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|s| s.to_str()) != Some("json") {
                    continue;
                }
                let Ok(raw) = fs::read(&path) else {
                    continue;
                };
                let Ok(job) = serde_json::from_slice::<Value>(&raw) else {
                    continue;
                };
                if job["kind"] == json!("production") && job["project_id"] == json!(project_id) {
                    jobs.push((
                        entry
                            .metadata()
                            .and_then(|m| m.modified())
                            .unwrap_or(std::time::UNIX_EPOCH),
                        job,
                    ));
                }
            }
        }
        jobs.sort_by(|a, b| b.0.cmp(&a.0));
        Ok(
            json!({"enabled":self.cfg().tts.provider==TtsProviderKind::Jianying,"project_id":project_id,"script_hash":script_hash,
            "scenes":project.script.as_ref().map(|s|s.scenes.iter().enumerate().map(|(index,scene)|json!({"index":index,"id":scene.id,"headline":scene.headline,"narration":scene.narration})).collect::<Vec<_>>()).unwrap_or_default(),
            "jobs":jobs.into_iter().map(|(_,j)|self.voice_job_envelope(&j)).collect::<Vec<_>>()}),
        )
    }

    /// Find an already exported, audible and integrity-checked WAV for exactly
    /// this project, script hash, scene index and narration. Only a real
    /// completed production job qualifies; preview audio never does.
    pub fn ready_production_voice_path(
        &self,
        project_id: &str,
        scene_index: usize,
        script_hash: &str,
        text: &str,
    ) -> Result<PathBuf> {
        let job=self.find_production_job(project_id,scene_index,script_hash,text)?.ok_or_else(||FrameError::Conflict(format!("剪映正式配音第 {} 幕尚未开始。请在项目页逐幕生成并确认；小芽不会改用旧的同步剪映调用。",scene_index+1)))?;
        if job.pointer("/state/stage").and_then(Value::as_str) != Some("completed") {
            let state = job
                .pointer("/state/stage")
                .and_then(Value::as_str)
                .unwrap_or("未知");
            return Err(FrameError::Conflict(format!(
                "剪映正式配音第 {} 幕尚未完成（{}）。请先在小芽项目页处理该幕确认或恢复。",
                scene_index + 1,
                state
            )));
        }
        let relative = job
            .pointer("/output/path")
            .and_then(Value::as_str)
            .ok_or_else(|| {
                FrameError::Conflict(format!(
                    "剪映正式配音第 {} 幕尚未回传完成，请在小芽继续原任务。",
                    scene_index + 1
                ))
            })?;
        let path = self.project_directory(project_id)?.join(relative);
        if !path.is_file() {
            return Err(FrameError::Conflict(format!(
                "剪映正式配音第 {} 幕的本地音频缺失，请从原任务重新导出；不会重复生成配音。",
                scene_index + 1
            )));
        }
        let expected = job
            .pointer("/output/sha256")
            .and_then(Value::as_str)
            .ok_or_else(|| {
                FrameError::Conflict(format!(
                    "剪映正式配音第 {} 幕缺少音频指纹，请重新完成导出。",
                    scene_index + 1
                ))
            })?;
        if frameflow_core::util::sha256_file(&path)? != expected {
            return Err(FrameError::Conflict(format!(
                "剪映正式配音第 {} 幕的音频校验失败，不能用于成片。",
                scene_index + 1
            )));
        }
        Ok(path)
    }
}

#[cfg(test)]
mod production_voice_tests {
    use super::*;
    use frameflow_core::config::AiProviderKind;

    fn workspace() -> (tempfile::TempDir, StudioService) {
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = AppConfig::default();
        cfg.ai.provider = AiProviderKind::Builtin;
        cfg.tts.provider = TtsProviderKind::Jianying;
        cfg.tts.min_scene_secs = 1.2;
        cfg.tts.trailing_silence_ms = 120;
        cfg.video.width = 360;
        cfg.video.height = 640;
        cfg.video.fps = 12;
        cfg.video.preset = "ultrafast".into();
        cfg.video.crf = 28;
        cfg.policy.min_video_secs = 4.0;
        cfg.publishers.douyin.enabled = false;
        cfg.jianying.enabled = true;
        cfg.jianying.allow_write_tools = true;
        cfg.jianying.program = Some("missing-jianying-for-production-test".into());
        cfg.jianying.args.clear();
        cfg.save(&dir.path().join("config.toml")).unwrap();
        let service = StudioService::open(dir.path()).unwrap();
        (dir, service)
    }
    async fn sample(service: &StudioService) {
        service
            .add_account(crate::types::AddAccountRequest {
                display_name: "测试账号".into(),
                external_id: None,
                account_id: Some("douyin-test".into()),
            })
            .unwrap();
        service
            .create_sample_project(Some("demo"), None)
            .await
            .unwrap();
    }
    fn pcm_fixture(service: &StudioService, hz: u32) -> PathBuf {
        let media = service.media();
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("source.wav");
        let frames = (48_000 * hz / 4) as usize;
        let mut pcm = vec![0u8; frames * 4];
        for i in 0..frames {
            let v =
                ((i as f64 * 440.0 * 2.0 * std::f64::consts::PI / 48_000.0).sin() * 12000.0) as i16;
            pcm[i * 4..i * 4 + 2].copy_from_slice(&v.to_le_bytes());
            pcm[i * 4 + 2..i * 4 + 4].copy_from_slice(&v.to_le_bytes());
        }
        media.write_wav(&src, &pcm).unwrap();
        let out = service.root.join(format!("data/tmp/test-source-{hz}.wav"));
        fs::create_dir_all(out.parent().unwrap()).unwrap();
        fs::copy(src, &out).unwrap();
        out
    }
    fn completed_job(
        id: &str,
        project_id: &str,
        index: usize,
        script_hash: &str,
        text: &str,
        source: &PathBuf,
    ) -> Value {
        json!({"id":id,"kind":"production","created_at":now_rfc3339(),"project_id":project_id,"scene_index":index,"scene_id":format!("s{}",index+1),"script_hash":script_hash,"text":text,"voice_preference":null,
            "state":{"stage":"completed","status":"completed","task_id":format!("native-{index}"),"project_id":format!("draft-{index}"),"artifacts":[{"path":source,"kind":"audio"}]}})
    }

    #[tokio::test]
    async fn production_audio_is_project_scoped_integrity_checked_and_never_uses_preview() {
        let (dir, service) = workspace();
        sample(&service).await;
        let project = service.load_project("demo").unwrap();
        let script = project.script.as_ref().unwrap();
        let hash = frameflow_core::util::stable_json_hash(script).unwrap();
        let first = script.scenes[0].narration.clone();
        let second = script.scenes[1].narration.clone();
        let src = pcm_fixture(&service, 1);
        // A completed audition cannot be used as a formal scene voice.
        let preview = json!({"id":"11111111-1111-4111-8111-111111111111","kind":"preview","created_at":now_rfc3339(),"text":first,"state":{"stage":"completed","task_id":"p","project_id":"d","artifacts":[{"path":src,"kind":"audio"}]}});
        service.save_voice_job(&preview).unwrap();
        assert!(service
            .ready_production_voice_path("demo", 0, &hash, &first)
            .is_err());
        let mut job = completed_job(
            "22222222-2222-4222-8222-222222222222",
            "demo",
            0,
            &hash,
            &first,
            &src,
        );
        service.save_voice_job(&job).unwrap();
        service.record_production_audio(&mut job).unwrap();
        service.save_voice_job(&job).unwrap();
        assert_eq!(job["kind"], "production");
        let out = job
            .pointer("/output/path")
            .unwrap()
            .as_str()
            .unwrap()
            .to_owned();
        assert!(out.starts_with("audio/jianying-production/scene-000-"));
        let dest = service.project_directory("demo").unwrap().join(&out);
        assert!(dest.is_file());
        assert_eq!(
            job.pointer("/output/sha256").unwrap().as_str().unwrap(),
            frameflow_core::util::sha256_file(&dest).unwrap()
        );
        assert_ne!(dest, service.tts_preview_path());
        // Existing real output is reused on repeated finalization.
        let before = frameflow_core::util::sha256_file(&dest).unwrap();
        let mut again = job.clone();
        service.record_production_audio(&mut again).unwrap();
        assert_eq!(before, frameflow_core::util::sha256_file(&dest).unwrap());
        // The next scene is still missing and must not silently copy scene 1.
        let err = service
            .ready_production_voice_path("demo", 1, &hash, &second)
            .unwrap_err();
        assert!(err.to_string().contains("第 2 幕"));
        assert!(service
            .ready_production_voice_path("demo", 0, &hash, "被改写的台词")
            .is_err());
        // A changed byte invalidates the project's formal audio.
        let mut bytes = fs::read(&dest).unwrap();
        let last = bytes.len() - 1;
        bytes[last] ^= 0x01;
        fs::write(&dest, &bytes).unwrap();
        let err = service
            .ready_production_voice_path("demo", 0, &hash, &first)
            .unwrap_err();
        assert!(err.to_string().contains("校验失败"));
        drop(dir);
    }

    #[tokio::test]
    async fn production_rejects_missing_scenes_then_renders_from_all_real_scene_wavs() {
        let (dir, service) = workspace();
        sample(&service).await;
        let project = service.load_project("demo").unwrap();
        let script = project.script.as_ref().unwrap();
        let hash = frameflow_core::util::stable_json_hash(script).unwrap();
        let src = pcm_fixture(&service, 1);
        // First scene only: produce must stop with a clear missing-scene error.
        let mut first = completed_job(
            "33333333-3333-4333-8333-333333333333",
            "demo",
            0,
            &hash,
            &script.scenes[0].narration,
            &src,
        );
        service.record_production_audio(&mut first).unwrap();
        service.save_voice_job(&first).unwrap();
        let err = service.produce_project("demo", false).await.unwrap_err();
        assert!(err.to_string().contains("第 2 幕"), "{err}");
        assert!(!service
            .project_directory("demo")
            .unwrap()
            .join("audio/voice.wav")
            .exists());
        // Complete every remaining scene with real decoded PCM WAV fixtures.
        for index in 1..script.scenes.len() {
            let id = format!("{:08x}-3333-4333-8333-333333333333", index + 1);
            let mut job = completed_job(
                &id,
                "demo",
                index,
                &hash,
                &script.scenes[index].narration,
                &src,
            );
            service.record_production_audio(&mut job).unwrap();
            service.save_voice_job(&job).unwrap();
        }
        let listing = service.list_jianying_production_jobs("demo").unwrap();
        assert_eq!(listing["enabled"], true);
        assert_eq!(
            listing["jobs"].as_array().unwrap().len(),
            script.scenes.len()
        );
        assert!(listing["jobs"]
            .as_array()
            .unwrap()
            .iter()
            .all(|j| j.get("_observed").is_none() && j.get("output").is_some()));
        let report = service.produce_project("demo", false).await.unwrap();
        let timeline = report
            .project
            .timeline
            .as_ref()
            .expect("assembled production timeline");
        assert_eq!(timeline.scenes.len(), script.scenes.len());
        assert_eq!(
            timeline
                .scenes
                .iter()
                .map(|s| s.narration.clone())
                .collect::<Vec<_>>(),
            script
                .scenes
                .iter()
                .map(|s| s.narration.clone())
                .collect::<Vec<_>>()
        );
        assert!(timeline.duration_sec >= script.scenes.len() as f64 * 1.2);
        assert!(service
            .project_directory("demo")
            .unwrap()
            .join("audio/voice.wav")
            .is_file());
        assert!(
            report.project.artifacts.video.is_some(),
            "{}",
            report.message
        );
        assert!(!report.voice_reused);
        drop(dir);
    }
}

//! Persistent per-scene generation jobs.
//!
//! One explicit user click creates one job row before any network call. Images
//! finish in the same worker run (their provider call is synchronous). Videos
//! are submitted exactly once; the remote task id is persisted before polling
//! and a restarted app continues polling by id — it never re-submits a paid
//! task automatically.

use super::*;
use crate::types::{IngestAssetRequest, SceneGenerateRequest};
use frameflow_core::config::{AppConfig, ImageModelConfig, ImageProtocol, VideoModelConfig};
use frameflow_core::models::{AssetScope, GenerationJob};
use std::sync::Arc;
use std::time::{Duration as StdDuration, Instant};

fn provider_key(env_name: &str) -> Option<String> {
    let name = env_name.trim();
    if !valid_env_name(name) {
        return None;
    }
    frameflow_core::secrets::resolve(name)
}

fn protocol_key<T: serde::Serialize>(protocol: &T) -> String {
    serde_json::to_value(protocol)
        .ok()
        .and_then(|value| value.as_str().map(str::to_string))
        .unwrap_or_default()
}

fn touch(job: &mut GenerationJob) {
    job.updated_at = now_rfc3339();
}

/// Rebuild the ordered image candidate chain snapshotted when the job was
/// created. Jobs created before channels existed fall back to the single
/// config stored in their params.
fn image_job_candidates(job: &GenerationJob, cfg: &AppConfig) -> Vec<(String, String, ImageModelConfig)> {
    if let Some(list) = job.params.get("candidates").and_then(Value::as_array) {
        let mut out = Vec::new();
        for (index, item) in list.iter().enumerate() {
            let Some(protocol) = item
                .get("protocol")
                .cloned()
                .and_then(|value| serde_json::from_value::<ImageProtocol>(value).ok())
            else {
                continue;
            };
            let mut image = ImageModelConfig::default();
            image.enabled = true;
            image.protocol = protocol;
            image.model = item.get("model").and_then(Value::as_str).unwrap_or("").to_string();
            image.size = item.get("size").and_then(Value::as_str).unwrap_or("1024x1024").to_string();
            image.base_url = item.get("base_url").and_then(Value::as_str).unwrap_or("").to_string();
            image.api_key_env = item.get("api_key_env").and_then(Value::as_str).unwrap_or("").to_string();
            image.timeout_secs = item.get("timeout_secs").and_then(Value::as_u64).unwrap_or(180);
            out.push((
                item.get("channel_id").and_then(Value::as_str).unwrap_or("default").to_string(),
                item.get("channel_name")
                    .and_then(Value::as_str)
                    .map(str::to_string)
                    .unwrap_or_else(|| format!("渠道 {}", index + 1)),
                image,
            ));
        }
        return out;
    }
    let mut image = cfg.capabilities.image.clone();
    if let Some(size) = job.params.get("size").and_then(Value::as_str) {
        image.size = size.to_string();
    }
    if let Some(base) = job.params.get("base_url").and_then(Value::as_str) {
        image.base_url = base.to_string();
    }
    if let Some(env) = job.params.get("api_key_env").and_then(Value::as_str) {
        image.api_key_env = env.to_string();
    }
    if let Some(timeout) = job.params.get("timeout_secs").and_then(Value::as_u64) {
        image.timeout_secs = timeout;
    }
    if let Ok(protocol) = serde_json::from_value::<ImageProtocol>(Value::String(job.protocol.clone())) {
        image.protocol = protocol;
    }
    if !job.model.is_empty() {
        image.model = job.model.clone();
    }
    vec![("default".into(), "默认渠道".into(), image)]
}

/// Rebuild the ordered video candidate chain snapshotted at job creation:
/// (channel id, channel name, config, size, seconds).
fn video_job_candidates(
    job: &GenerationJob,
    cfg: &AppConfig,
) -> Vec<(String, String, VideoModelConfig, String, u32)> {
    if let Some(list) = job.params.get("candidates").and_then(Value::as_array) {
        let mut out = Vec::new();
        for (index, item) in list.iter().enumerate() {
            let Some(protocol) = item
                .get("protocol")
                .and_then(Value::as_str)
                .and_then(job_providers::parse_video_protocol)
            else {
                continue;
            };
            let mut video = VideoModelConfig::default();
            video.enabled = true;
            video.protocol = protocol;
            video.model = item.get("model").and_then(Value::as_str).unwrap_or("").to_string();
            video.size = item.get("size").and_then(Value::as_str).unwrap_or("720x1280").to_string();
            video.seconds = item.get("seconds").and_then(Value::as_u64).unwrap_or(4) as u32;
            video.base_url = item.get("base_url").and_then(Value::as_str).unwrap_or("").to_string();
            video.api_key_env = item.get("api_key_env").and_then(Value::as_str).unwrap_or("").to_string();
            video.timeout_secs = item.get("timeout_secs").and_then(Value::as_u64).unwrap_or(600);
            out.push((
                item.get("channel_id").and_then(Value::as_str).unwrap_or("default").to_string(),
                item.get("channel_name")
                    .and_then(Value::as_str)
                    .map(str::to_string)
                    .unwrap_or_else(|| format!("渠道 {}", index + 1)),
                video,
                item.get("size").and_then(Value::as_str).unwrap_or("720x1280").to_string(),
                item.get("seconds").and_then(Value::as_u64).unwrap_or(4) as u32,
            ));
        }
        return out;
    }
    let Some(protocol) = job_providers::parse_video_protocol(&job.protocol) else {
        return Vec::new();
    };
    let mut video = cfg.capabilities.video.clone();
    video.protocol = protocol;
    video.model = job.model.clone();
    if let Some(base) = job.params.get("base_url").and_then(Value::as_str) {
        video.base_url = base.to_string();
    }
    if let Some(env) = job.params.get("api_key_env").and_then(Value::as_str) {
        video.api_key_env = env.to_string();
    }
    if let Some(timeout) = job.params.get("timeout_secs").and_then(Value::as_u64) {
        video.timeout_secs = timeout;
    }
    let size = job.params.get("size").and_then(Value::as_str).unwrap_or("720x1280").to_string();
    let seconds = job.params.get("seconds").and_then(Value::as_u64).unwrap_or(4) as u32;
    vec![("default".into(), "默认渠道".into(), video, size, seconds)]
}

/// Provider data of an already-submitted video job, used to keep polling the
/// same channel after an app restart.
fn persisted_video_config(job: &GenerationJob, base: &VideoModelConfig) -> Option<VideoModelConfig> {
    let protocol = job_providers::parse_video_protocol(&job.protocol)?;
    let mut video = base.clone();
    video.enabled = true;
    video.protocol = protocol;
    video.model = job.model.clone();
    if let Some(base) = job.params.get("base_url").and_then(Value::as_str) {
        video.base_url = base.to_string();
    }
    if let Some(env) = job.params.get("api_key_env").and_then(Value::as_str) {
        video.api_key_env = env.to_string();
    }
    if let Some(timeout) = job.params.get("timeout_secs").and_then(Value::as_u64) {
        video.timeout_secs = timeout;
    }
    if let Some(size) = job.params.get("size").and_then(Value::as_str) {
        video.size = size.to_string();
    }
    if let Some(seconds) = job.params.get("seconds").and_then(Value::as_u64) {
        video.seconds = seconds as u32;
    }
    Some(video)
}

/// Validate, build the prompt, adapt provider parameters and persist a job in
/// `prepared` state. No network call happens here.
fn prepare_scene_generation(
    service: &StudioService,
    project_id: &str,
    scene_id: &str,
    request: &SceneGenerateRequest,
) -> Result<GenerationJob> {
    if !request.confirm_cost {
        return Err(FrameError::Validation(
            "生成会真实调用服务商并可能产生费用，请先勾选确认再开始。".into(),
        ));
    }
    let kind = request.kind.trim().to_ascii_lowercase();
    if kind != "image" && kind != "video" {
        return Err(FrameError::Validation("kind 只能是 image 或 video。".into()));
    }
    let description = request
        .scene_description
        .as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty());
    if let Some(text) = description {
        if text.chars().count() > scene_prompt::MAX_DESCRIPTION_CHARS {
            return Err(FrameError::Validation(format!(
                "画面描述请控制在 {} 字以内。",
                scene_prompt::MAX_DESCRIPTION_CHARS
            )));
        }
    }
    let mut project = service.load_project(project_id)?;
    let scene = project
        .script
        .as_ref()
        .and_then(|script| script.scenes.iter().find(|scene| scene.id == scene_id))
        .cloned()
        .ok_or_else(|| FrameError::NotFound(format!("项目里没有分镜 `{scene_id}`。")))?;
    let cfg = service.cfg();
    // One active job per (scene, kind): double clicks / retries must not
    // create two paid provider tasks for the same shot.
    let active = service.store.list_generation_jobs(Some(project_id), true)?;
    if let Some(existing) = active
        .iter()
        .find(|job| job.scene_id == scene_id && job.kind == kind)
    {
        return Err(FrameError::Conflict(format!(
            "这一幕已有进行中的{}生成任务（{}，状态：{}）。请等待完成，或先停止关注再重新发起。",
            if kind == "image" { "图片" } else { "视频" },
            existing.id,
            existing.status
        )));
    }
    let style = request.style.unwrap_or(project.style.visual_style);
    if style != project.style.visual_style {
        project.style.visual_style = style;
        service.save_project(&mut project)?;
    }
    let scene_secs = scene_prompt::estimate_scene_secs(&project, &scene);
    let (protocol, model, prompt, params) = if kind == "image" {
        let candidates = cfg.image_candidates();
        let prompt = scene_prompt::build_scene_visual_prompt(&project, &scene, "image", style, description, scene_secs);
        let mut chain = Vec::new();
        let mut any_key = false;
        for candidate in &candidates {
            let image = &candidate.config;
            if !image.enabled
                || image.model.trim().is_empty()
                || !valid_http_url(&image.base_url)
                || !valid_env_name(&image.api_key_env)
            {
                continue;
            }
            any_key |= provider_key(&image.api_key_env).is_some();
            let size = scene_prompt::adapt_image_size(image.protocol, project.style.width, project.style.height);
            chain.push(json!({
                "channel_id": candidate.channel_id,
                "channel_name": candidate.channel_name,
                "protocol": protocol_key(&image.protocol),
                "model": image.model.trim(),
                "size": size,
                "base_url": image.base_url.trim().trim_end_matches('/'),
                "api_key_env": image.api_key_env.trim(),
                "timeout_secs": image.timeout_secs,
            }));
        }
        let Some(first) = chain.first() else {
            return Err(FrameError::Capability(
                "没有可用的生图渠道。请先到「设置 → 模型渠道」启用一个生图能力，并填写完整的服务地址、模型名与密钥环境变量。".into(),
            ));
        };
        if !any_key {
            return Err(FrameError::Capability(format!(
                "未检测到可用的生图密钥（例如 {}），未发起生成。请到「设置 → 模型渠道」配置密钥后再试。",
                first["api_key_env"].as_str().unwrap_or("OPENAI_API_KEY")
            )));
        }
        let params = json!({
            "size": first["size"],
            "base_url": first["base_url"],
            "api_key_env": first["api_key_env"],
            "timeout_secs": first["timeout_secs"],
            "candidates": chain,
        });
        (
            first["protocol"].as_str().unwrap_or("openai_images").to_string(),
            first["model"].as_str().unwrap_or("").to_string(),
            prompt,
            params,
        )
    } else {
        let candidates = cfg.video_candidates();
        let usable = |video: &VideoModelConfig| {
            video.enabled
                && !video.model.trim().is_empty()
                && valid_http_url(&video.base_url)
                && valid_env_name(&video.api_key_env)
        };
        let planned_seconds = candidates
            .iter()
            .map(|candidate| &candidate.config)
            .filter(|video| usable(video))
            .map(|video| {
                scene_prompt::adapt_video_params(
                    video.protocol,
                    project.style.width,
                    project.style.height,
                    scene_secs,
                    &video.size,
                    video.seconds,
                )
                .1
            })
            .min();
        let prompt = scene_prompt::build_scene_video_prompt(
            &project,
            &scene,
            style,
            description,
            planned_seconds.unwrap_or_else(|| (scene_secs.ceil().max(2.0)) as u32),
        );
        // Keyframes and the shot plan travel with the job so a restart never
        // has to rebuild them from a possibly edited scene.
        for (_slot, request_id) in [
            ("first_frame_asset_id", &request.first_frame_asset_id),
            ("last_frame_asset_id", &request.last_frame_asset_id),
        ] {
            if let Some(id) = request_id {
                let asset = service
                    .store
                    .get_asset(id)?
                    .ok_or_else(|| FrameError::NotFound(format!("首帧/尾帧素材 `{id}` 不存在。")))?;
                if asset.kind != AssetKind::Image {
                    return Err(FrameError::Validation(format!(
                        "首帧/尾帧必须是图片素材，`{id}` 是{}。",
                        asset.kind.label()
                    )));
                }
                if !frame_scope_allows(service, &asset, &project) {
                    return Err(FrameError::Conflict(format!(
                        "首帧/尾帧素材「{}」的适用范围不包含当前项目。",
                        asset.name
                    )));
                }
            }
        }
        let shot_plan = scene.directing.as_ref().and_then(|d| d.shot.as_ref());
        let precise_prompt = shot_plan.is_some()
            || request.first_frame_asset_id.is_some()
            || request.last_frame_asset_id.is_some();
        let mut chain = Vec::new();
        let mut any_key = false;
        for candidate in &candidates {
            let video = &candidate.config;
            if !video.enabled
                || video.model.trim().is_empty()
                || !valid_http_url(&video.base_url)
                || !valid_env_name(&video.api_key_env)
            {
                continue;
            }
            any_key |= provider_key(&video.api_key_env).is_some();
            let (size, seconds) = scene_prompt::adapt_video_params(
                video.protocol,
                project.style.width,
                project.style.height,
                scene_secs,
                &video.size,
                video.seconds,
            );
            chain.push(json!({
                "channel_id": candidate.channel_id,
                "channel_name": candidate.channel_name,
                "protocol": protocol_key(&video.protocol),
                "model": video.model.trim(),
                "size": size,
                "seconds": seconds,
                "base_url": video.base_url.trim().trim_end_matches('/'),
                "api_key_env": video.api_key_env.trim(),
                "timeout_secs": video.timeout_secs,
            }));
        }
        let Some(first) = chain.first() else {
            return Err(FrameError::Capability(
                "没有可用的生视频渠道。请先到「设置 → 模型渠道」启用一个生视频能力，并填写完整的服务地址、模型名与密钥环境变量。".into(),
            ));
        };
        if !any_key {
            return Err(FrameError::Capability(format!(
                "未检测到可用的生视频密钥（例如 {}），未发起生成。请到「设置 → 模型渠道」配置密钥后再试。",
                first["api_key_env"].as_str().unwrap_or("OPENAI_API_KEY")
            )));
        }
        let mut params = json!({
            "size": first["size"],
            "seconds": first["seconds"],
            "base_url": first["base_url"],
            "api_key_env": first["api_key_env"],
            "timeout_secs": first["timeout_secs"],
            "candidates": chain,
            "precise_prompt": precise_prompt,
            "seed": shot_plan.and_then(|shot| shot.seed),
            "first_frame_asset_id": request.first_frame_asset_id,
            "last_frame_asset_id": request.last_frame_asset_id,
            // Narrow binding guard: the result may still be bound while other
            // scenes, QA or review state change, but not after this scene's
            // narration or picture binding was edited.
            "bind_guard": {"narration": scene.narration.trim(), "visual_asset": scene.visual_asset},
        });
        if let Some(seed) = shot_plan.and_then(|shot| shot.seed) {
            params["seed"] = json!(seed);
        }
        (
            first["protocol"].as_str().unwrap_or("openai_videos").to_string(),
            first["model"].as_str().unwrap_or("").to_string(),
            prompt,
            params,
        )
    };
    let now = now_rfc3339();
    let job = GenerationJob {
        id: format!("gen-{}", &uuid::Uuid::new_v4().simple().to_string()[..12]),
        project_id: project.id.clone(),
        scene_id: scene_id.to_string(),
        kind: kind.clone(),
        protocol,
        model,
        prompt,
        params,
        style: style.as_str().to_string(),
        base_revision: project.content_revision()?,
        status: "prepared".into(),
        remote_id: None,
        asset_id: None,
        error: None,
        created_at: now.clone(),
        updated_at: now,
    };
    service.store.upsert_generation_job(&job)?;
    service.store.audit(
        "generation.job.created",
        "generation_job",
        &job.id,
        json!({"project_id": job.project_id, "scene_id": job.scene_id, "kind": job.kind, "protocol": job.protocol, "model": job.model, "style": job.style, "params": job.params}),
    )?;
    Ok(job)
}

struct GenerationRunGuard<'a> {
    service: &'a StudioService,
    id: String,
}

impl Drop for GenerationRunGuard<'_> {
    fn drop(&mut self) {
        if let Ok(mut runs) = self.service.generation_runs.lock() {
            runs.remove(&self.id);
        }
    }
}

impl StudioService {
    /// Explicit user action: create one job and start its worker. Returns
    /// immediately; the UI polls `generation_job` for progress.
    pub async fn start_scene_generation(
        self: &Arc<Self>,
        project_id: &str,
        scene_id: &str,
        request: &SceneGenerateRequest,
    ) -> Result<GenerationJob> {
        let job = prepare_scene_generation(self, project_id, scene_id, request)?;
        let worker = Arc::clone(self);
        let job_id = job.id.clone();
        tokio::spawn(async move {
            worker.run_generation_job(&job_id).await;
        });
        Ok(job)
    }

    /// Continue an existing job. Never submits a new remote task: if a remote
    /// id exists the worker only polls/downloads; if the outcome is unknown a
    /// new explicit "generate" click is required.
    pub async fn resume_generation_job(self: &Arc<Self>, job_id: &str) -> Result<GenerationJob> {
        let job = self
            .store
            .get_generation_job(job_id)?
            .ok_or_else(|| FrameError::NotFound(format!("生成任务 `{job_id}` 不存在。")))?;
        match job.status.as_str() {
            "succeeded" => return Err(FrameError::Conflict("这个任务已经完成，素材已登记。".into())),
            "outcome_unknown" => {
                return Err(FrameError::Conflict(
                    "上次提交的结果未知，系统不会自动重提。请先到服务商控制台核对，再决定是否重新生成。".into(),
                ))
            }
            "failed" | "cancelled" if job.remote_id.is_none() => {
                return Err(FrameError::Conflict(
                    "这个任务没有可继续查询的远端任务 id，请重新点击生成。".into(),
                ))
            }
            "prepared" => {
                return Err(FrameError::Conflict(
                    "这个任务还没有发起，请稍候或重新点击生成。".into(),
                ))
            }
            "submitting" if job.remote_id.is_none() => {
                return Err(FrameError::Conflict(
                    "上一次提交没有收到服务商确认，为避免重复计费不会重提；请先到服务商控制台核对。".into(),
                ))
            }
            _ => {}
        }
        let mut job = job;
        if job.remote_id.is_some() && matches!(job.status.as_str(), "timeout" | "failed" | "cancelled") {
            job.status = "submitted".into();
            job.error = None;
            touch(&mut job);
            self.store.upsert_generation_job(&job)?;
        }
        let worker = Arc::clone(self);
        let id = job_id.to_string();
        tokio::spawn(async move {
            worker.run_generation_job(&id).await;
        });
        Ok(job)
    }

    /// Stop following a job on this machine. Provider-side tasks may keep
    /// running and billing; this only ends local polling/binding.
    pub async fn cancel_generation_job(&self, job_id: &str) -> Result<GenerationJob> {
        let mut job = self
            .store
            .get_generation_job(job_id)?
            .ok_or_else(|| FrameError::NotFound(format!("生成任务 `{job_id}` 不存在。")))?;
        if matches!(job.status.as_str(), "succeeded" | "failed" | "outcome_unknown" | "cancelled") {
            return Ok(job);
        }
        job.status = "cancelled".into();
        job.error = Some("已停止本机关注；服务商侧任务可能仍在运行并计费。".into());
        touch(&mut job);
        self.store.upsert_generation_job(&job)?;
        self.store.audit(
            "generation.job.cancelled",
            "generation_job",
            &job.id,
            json!({"remote_id": job.remote_id}),
        )?;
        Ok(job)
    }

    /// Startup / periodic recovery. Orphaned `prepared` jobs never reached the
    /// network and fail safely; orphaned `submitting` jobs may have reached
    /// the provider and become `outcome_unknown` (never auto-resubmitted).
    /// Jobs with a persisted remote id are resumed by polling only.
    pub fn tick_generation_jobs(self: &Arc<Self>) {
        let Ok(jobs) = self.store.list_generation_jobs(None, true) else {
            return;
        };
        for job in jobs {
            let in_process = self
                .generation_runs
                .lock()
                .map(|runs| runs.contains(&job.id))
                .unwrap_or(false);
            if in_process {
                continue;
            }
            if job.remote_id.is_none() {
                let mut updated = job.clone();
                if job.status == "prepared" {
                    updated.status = "failed".into();
                    updated.error = Some("应用在提交前关闭，任务未发起；可重新点击生成。".into());
                } else {
                    updated.status = "outcome_unknown".into();
                    updated.error = Some(
                        "提交请求可能已发送，但结果未知；为避免重复计费不会自动重提，请到服务商控制台核对。"
                            .into(),
                    );
                }
                touch(&mut updated);
                let _ = self.store.upsert_generation_job(&updated);
                let _ = self.store.audit(
                    "generation.job.recovered",
                    "generation_job",
                    &updated.id,
                    json!({"status": updated.status, "detail": updated.error}),
                );
                continue;
            }
            let worker = Arc::clone(self);
            let id = job.id.clone();
            tokio::spawn(async move {
                worker.run_generation_job(&id).await;
            });
        }
    }

    pub(crate) async fn run_generation_job(self: &Arc<Self>, job_id: &str) {
        {
            let Ok(mut runs) = self.generation_runs.lock() else {
                return;
            };
            if !runs.insert(job_id.to_string()) {
                return;
            }
        }
        let _guard = GenerationRunGuard {
            service: self,
            id: job_id.to_string(),
        };
        let job = match self.store.get_generation_job(job_id) {
            Ok(Some(job)) => job,
            _ => return,
        };
        if matches!(job.status.as_str(), "succeeded" | "failed" | "timeout" | "cancelled" | "outcome_unknown")
            && job.remote_id.is_none()
        {
            return;
        }
        let result = match job.kind.as_str() {
            "image" => self.run_image_job(job).await,
            "video" => self.run_video_job(job).await,
            _ => return,
        };
        if let Err(err) = result {
            tracing::warn!(job = %job_id, error = %err, "生成任务执行出错");
            if let Ok(Some(mut current)) = self.store.get_generation_job(job_id) {
                if !matches!(current.status.as_str(), "succeeded" | "cancelled") {
                    current.status = "failed".into();
                    current.error = Some(format!("生成任务执行出错：{err}"));
                    touch(&mut current);
                    let _ = self.store.upsert_generation_job(&current);
                    let _ = self.store.audit(
                        "generation.job.failed",
                        "generation_job",
                        job_id,
                        json!({"detail": current.error, "remote_id": current.remote_id}),
                    );
                }
            }
        }
    }

    async fn run_image_job(&self, mut job: GenerationJob) -> Result<()> {
        // Orphaned image jobs without a remote id are handled by the tick; a
        // fresh job only reaches here from `prepared`.
        if job.status != "prepared" {
            return Ok(());
        }
        let cfg = self.cfg();
        let fallback_enabled = cfg.channels.fallback;
        let candidates = image_job_candidates(&job, &cfg);
        if candidates.is_empty() {
            job.status = "failed".into();
            job.error = Some(
                "没有可用的生图渠道。请到「设置 → 模型渠道」启用生图能力并填写完整配置后再试。"
                    .into(),
            );
            touch(&mut job);
            self.store.upsert_generation_job(&job)?;
            self.audit_job(&job, "generation.job.failed", json!({"detail": job.error.clone()}));
            return Ok(());
        }
        job.status = "submitting".into();
        touch(&mut job);
        self.store.upsert_generation_job(&job)?;
        let total = candidates.len();
        let mut attempts: Vec<String> = Vec::new();
        for (index, (channel_id, channel_name, image_cfg)) in candidates.iter().enumerate() {
            let has_next = index + 1 < total;
            let result = self
                .generate_image_with_config(
                    image_cfg,
                    &GenerateMediaRequest { prompt: job.prompt.clone() },
                )
                .await;
            if result.ok {
                if let Some(asset) = result.asset {
                    let asset_id = asset.id.clone();
                    self.tag_scene_asset(&asset_id)?;
                    let fallback_used = !attempts.is_empty();
                    job.asset_id = Some(asset_id.clone());
                    job.status = "succeeded".into();
                    job.error = None;
                    job.protocol = protocol_key(&image_cfg.protocol);
                    job.model = image_cfg.model.clone();
                    job.params["size"] = json!(image_cfg.size);
                    job.params["channel_id"] = json!(channel_id);
                    job.params["channel_name"] = json!(channel_name);
                    job.params["fallback_used"] = json!(fallback_used);
                    touch(&mut job);
                    self.store.upsert_generation_job(&job)?;
                    self.audit_job(
                        &job,
                        "generation.job.succeeded",
                        json!({
                            "asset_id": asset_id,
                            "channel_id": channel_id,
                            "fallback_used": fallback_used,
                            "attempts": attempts,
                        }),
                    );
                    self.finish_bind(&job, &asset_id);
                } else {
                    job.status = "failed".into();
                    job.error = Some("生图返回成功但没有素材信息。".into());
                    touch(&mut job);
                    self.store.upsert_generation_job(&job)?;
                    self.audit_job(&job, "generation.job.failed", json!({"detail": job.error.clone()}));
                }
                return Ok(());
            }
            let eligible = media_fallback_eligible("image", &result);
            if fallback_enabled && eligible && has_next {
                attempts.push(format!("{}：{}", channel_name, result.detail));
                continue;
            }
            let detail = if attempts.is_empty() {
                result.detail.clone()
            } else {
                format!("{}（此前已尝试：{}）", result.detail, attempts.join("；"))
            };
            job.status = "failed".into();
            job.error = Some(format!("{}：{}", result.status, detail));
            touch(&mut job);
            self.store.upsert_generation_job(&job)?;
            self.audit_job(
                &job,
                "generation.job.failed",
                json!({"status": result.status, "detail": detail, "channel_id": channel_id, "attempts": attempts}),
            );
            return Ok(());
        }
        Ok(())
    }

    async fn run_video_job(&self, mut job: GenerationJob) -> Result<()> {
        let base_cfg = self.cfg();
        let fallback_enabled = base_cfg.channels.fallback;
        // `active` is the provider that submitted (or will submit) this job.
        // It is persisted into the job before polling so a restarted app polls
        // the same provider, never another channel.
        let mut active: Option<VideoModelConfig> = None;
        let mut active_size = job
            .params
            .get("size")
            .and_then(Value::as_str)
            .unwrap_or("720x1280")
            .to_string();
        let mut active_seconds = job
            .params
            .get("seconds")
            .and_then(Value::as_u64)
            .unwrap_or(4) as u32;
        if job.remote_id.is_some() {
            // Resuming a submitted task: use only the persisted provider data.
            let Some(cfg) = persisted_video_config(&job, &base_cfg.capabilities.video) else {
                job.status = "failed".into();
                job.error = Some(format!("未知的视频协议 `{}`。", job.protocol));
                touch(&mut job);
                self.store.upsert_generation_job(&job)?;
                self.audit_job(&job, "generation.job.failed", json!({"detail": job.error.clone()}));
                return Ok(());
            };
            active = Some(cfg);
        } else {
            if job.status != "prepared" && job.status != "submitting" {
                return Ok(());
            }
            let candidates = video_job_candidates(&job, &base_cfg);
            if candidates.is_empty() {
                job.status = "failed".into();
                job.error = Some(
                    "没有可用的生视频渠道。请到「设置 → 模型渠道」启用生视频能力并填写完整配置后再试。"
                        .into(),
                );
                touch(&mut job);
                self.store.upsert_generation_job(&job)?;
                self.audit_job(&job, "generation.job.failed", json!({"detail": job.error.clone()}));
                return Ok(());
            }
            job.status = "submitting".into();
            touch(&mut job);
            self.store.upsert_generation_job(&job)?;
            let total = candidates.len();
            let mut attempts: Vec<String> = Vec::new();
            for (index, (channel_id, channel_name, cfg, size, seconds)) in candidates.iter().enumerate() {
                let has_next = index + 1 < total;
                let Some(key) = provider_key(&cfg.api_key_env) else {
                    let detail = format!("未检测到密钥 {}，无法提交任务", cfg.api_key_env);
                    if fallback_enabled && has_next {
                        attempts.push(format!("{}：{detail}", channel_name));
                        continue;
                    }
                    job.status = "failed".into();
                    job.error = Some(format!("{detail}。请到「设置 → 模型渠道」配置密钥后再试。"));
                    touch(&mut job);
                    self.store.upsert_generation_job(&job)?;
                    self.audit_job(&job, "generation.job.failed", json!({"detail": job.error.clone(), "attempts": attempts}));
                    return Ok(());
                };
                let timeout = cfg.timeout_secs.clamp(10, 3600);
                let client = match media_client(timeout.min(90)) {
                    Ok(client) => client,
                    Err((status, detail)) => {
                        job.status = "failed".into();
                        job.error = Some(format!("{status}：{detail}"));
                        touch(&mut job);
                        self.store.upsert_generation_job(&job)?;
                        self.audit_job(&job, "generation.job.failed", json!({"detail": job.error.clone()}));
                        return Ok(());
                    }
                };
                let options = match self.video_submit_options(&job) {
                    Ok(options) => options,
                    Err((status, detail)) => {
                        job.status = "failed".into();
                        job.error = Some(format!("{status}：{detail}"));
                        touch(&mut job);
                        self.store.upsert_generation_job(&job)?;
                        self.audit_job(&job, "generation.job.failed", json!({"detail": job.error.clone()}));
                        return Ok(());
                    }
                };
                match job_providers::submit_video(&client, cfg, &key, &job.prompt, size, *seconds, &options).await {
                    Ok(remote_id) => {
                        let fallback_used = !attempts.is_empty();
                        job.remote_id = Some(remote_id.clone());
                        job.status = "submitted".into();
                        job.error = None;
                        // Persist the accepting channel so resume polls the same provider.
                        job.protocol = protocol_key(&cfg.protocol);
                        job.model = cfg.model.clone();
                        job.params["base_url"] = json!(cfg.base_url.trim().trim_end_matches('/'));
                        job.params["api_key_env"] = json!(cfg.api_key_env.trim());
                        job.params["timeout_secs"] = json!(cfg.timeout_secs);
                        job.params["size"] = json!(size);
                        job.params["seconds"] = json!(seconds);
                        job.params["channel_id"] = json!(channel_id);
                        job.params["channel_name"] = json!(channel_name);
                        job.params["fallback_used"] = json!(fallback_used);
                        touch(&mut job);
                        self.store.upsert_generation_job(&job)?;
                        self.audit_job(
                            &job,
                            "generation.job.submitted",
                            json!({
                                "remote_id": remote_id,
                                "channel_id": channel_id,
                                "fallback_used": fallback_used,
                                "attempts": attempts,
                            }),
                        );
                        active = Some(cfg.clone());
                        active_size = size.clone();
                        active_seconds = *seconds;
                        break;
                    }
                    Err((status, detail)) => {
                        // Only a clear refusal before any remote task exists can
                        // safely move on to the next channel. Timeouts and
                        // ambiguous connection losses are never re-submitted.
                        let eligible = matches!(
                            status.as_str(),
                            "unauthorized" | "invalid_config" | "missing_key" | "rate_limited" | "insufficient_balance"
                        ) || (status == "http_error"
                            && detail_looks_like_refusal(&detail)
                            && !detail_is_server_error(&detail));
                        if fallback_enabled && eligible && has_next {
                            attempts.push(format!("{}：{status}：{detail}", channel_name));
                            continue;
                        }
                        // A clear 429 refusal created no task, so it is a
                        // plain failure the user may retry; only a lost
                        // response leaves the outcome unknown.
                        let ambiguous = matches!(status.as_str(), "timeout" | "unreachable")
                            || (status == "http_error" && detail_is_server_error(&detail));
                        job.status = if ambiguous { "outcome_unknown".into() } else { "failed".into() };
                        job.error = Some(if ambiguous {
                            format!("提交结果未知（{status}）：{detail}。为避免重复计费不会自动重提，请到服务商控制台核对。")
                        } else if attempts.is_empty() {
                            format!("{status}：{detail}")
                        } else {
                            format!("{status}：{detail}（此前已尝试：{}）", attempts.join("；"))
                        });
                        touch(&mut job);
                        self.store.upsert_generation_job(&job)?;
                        self.audit_job(&job, "generation.job.failed", json!({"status": status, "detail": detail, "ambiguous": ambiguous, "attempts": attempts}));
                        return Ok(());
                    }
                }
            }
        }
        let Some(cfg) = active else {
            return Ok(());
        };
        let _ = (&active_size, active_seconds);
        let timeout = cfg.timeout_secs.clamp(10, 3600);
        let Some(key) = provider_key(&cfg.api_key_env) else {
            job.error = Some(format!(
                "未检测到环境变量 {}，无法{}。已保留远端任务 id，配置密钥后可继续查询。",
                cfg.api_key_env,
                if job.remote_id.is_some() { "查询/下载" } else { "提交任务" }
            ));
            if job.remote_id.is_some() {
                // Keep the job resumable: do not mark a submitted task failed.
                job.status = "running".into();
            } else {
                job.status = "failed".into();
            }
            touch(&mut job);
            self.store.upsert_generation_job(&job)?;
            self.audit_job(&job, "generation.job.failed", json!({"detail": job.error.clone()}));
            return Ok(());
        };
        let client = match media_client(timeout.min(90)) {
            Ok(client) => client,
            Err((status, detail)) => {
                job.status = "failed".into();
                job.error = Some(format!("{status}：{detail}"));
                touch(&mut job);
                self.store.upsert_generation_job(&job)?;
                self.audit_job(&job, "generation.job.failed", json!({"detail": job.error.clone()}));
                return Ok(());
            }
        };
        let Some(remote_id) = job.remote_id.clone() else {
            return Ok(());
        };
        let started = Instant::now();
        let deadline = started + StdDuration::from_secs(timeout);
        loop {
            // The user may have pressed "停止关注" while we were polling.
            if let Ok(Some(latest)) = self.store.get_generation_job(&job.id) {
                if latest.status == "cancelled" {
                    return Ok(());
                }
            }
            match job_providers::poll_video(&client, &cfg, &key, &remote_id).await {
                job_providers::VideoPoll::Pending { state } => {
                    if job.status != "running" {
                        job.status = "running".into();
                        touch(&mut job);
                        self.store.upsert_generation_job(&job)?;
                    }
                    if Instant::now() >= deadline {
                        job.status = "timeout".into();
                        job.error = Some(format!(
                            "视频任务 {remote_id} 在 {timeout} 秒内未完成（最后状态：{}）。任务可能仍在服务商侧运行；可点「继续查询」，不会重新提交或重复计费。",
                            if state.is_empty() { "未知" } else { state.as_str() }
                        ));
                        touch(&mut job);
                        self.store.upsert_generation_job(&job)?;
                        self.audit_job(&job, "generation.job.timeout", json!({"remote_id": remote_id, "state": state}));
                        return Ok(());
                    }
                    let delay = if started.elapsed() < StdDuration::from_secs(3) { 600 } else { 1500 };
                    tokio::time::sleep(StdDuration::from_millis(delay)).await;
                }
                job_providers::VideoPoll::Failed { status, detail } => {
                    if matches!(status.as_str(), "timeout" | "unreachable" | "rate_limited") {
                        // Transient polling error: keep the same task and retry
                        // until this run's deadline; never resubmit.
                        if Instant::now() >= deadline {
                            job.status = "timeout".into();
                            job.error = Some(format!(
                                "查询视频任务 {remote_id} 时暂时失败（{detail}），已到本轮查询时限；可点「继续查询」，不会重新提交。"
                            ));
                            touch(&mut job);
                            self.store.upsert_generation_job(&job)?;
                            self.audit_job(&job, "generation.job.timeout", json!({"remote_id": remote_id, "detail": detail}));
                            return Ok(());
                        }
                        tokio::time::sleep(StdDuration::from_millis(1800)).await;
                        continue;
                    }
                    job.status = "failed".into();
                    job.error = Some(format!("{status}：{detail}"));
                    touch(&mut job);
                    self.store.upsert_generation_job(&job)?;
                    self.audit_job(&job, "generation.job.failed", json!({"status": status, "detail": detail}));
                    return Ok(());
                }
                job_providers::VideoPoll::Ready { url, auth } => {
                    job.status = "downloading".into();
                    touch(&mut job);
                    self.store.upsert_generation_job(&job)?;
                    match job_providers::download_video(&client, &cfg, &key, &remote_id, url.as_deref(), auth, timeout).await {
                        Ok(bytes) => return self.complete_video_job(job, &cfg, bytes, &remote_id).await,
                        Err((status, detail)) => {
                            job.status = "failed".into();
                            job.error = Some(format!(
                                "视频已生成，但下载/入库失败（{status}）：{detail}。任务 id 已保留，可点「继续查询」重试取回，不会重新提交。"
                            ));
                            touch(&mut job);
                            self.store.upsert_generation_job(&job)?;
                            self.audit_job(&job, "generation.job.failed", json!({"status": status, "detail": detail, "remote_id": remote_id}));
                            return Ok(());
                        }
                    }
                }
            }
        }
    }

    async fn complete_video_job(
        &self,
        mut job: GenerationJob,
        cfg: &VideoModelConfig,
        bytes: Vec<u8>,
        remote_id: &str,
    ) -> Result<()> {
        if let Ok(Some(latest)) = self.store.get_generation_job(&job.id) {
            if latest.status == "cancelled" {
                return Ok(());
            }
        }
        if bytes.is_empty() || bytes.len() > MAX_GENERATED_MEDIA_BYTES {
            return self.fail_video_after_download(&mut job, "下载到的视频为空或超过 192MB 上限。");
        }
        let Some(ext) = inspect_generated_video(&bytes) else {
            return self.fail_video_after_download(&mut job, "下载内容不是可识别的 MP4 / WebM 视频。");
        };
        let folder = self.root.join("generated");
        if let Err(err) = fs::create_dir_all(&folder) {
            return self.fail_video_after_download(&mut job, &format!("无法创建生成文件目录：{err}"));
        }
        let temp_path = folder.join(format!("video-{}.{}", uuid::Uuid::new_v4().simple(), ext));
        if let Err(err) = fs::write(&temp_path, &bytes) {
            return self.fail_video_after_download(&mut job, &format!("无法保存生成视频到工作区：{err}"));
        }
        // A container header alone proves nothing: accept only a clip that
        // really decodes, and keep its measured facts with the job.
        match self.media().probe_video(&temp_path) {
            Ok(probe) if probe.duration_sec > 0.0 && probe.fps > 0.0 => {
                job.params["probe"] = json!({
                    "width": probe.width, "height": probe.height,
                    "duration_sec": probe.duration_sec, "fps": probe.fps,
                    "video_codec": probe.video_codec,
                });
            }
            Ok(_) => return self.fail_video_after_download(&mut job, "下载到的视频没有可用的画面时长或帧率。"),
            Err(err) => {
                return self.fail_video_after_download(&mut job, &format!("下载到的视频无法解码（{err}）"));
            }
        }
        let license = format!("AI 生成（模型 {}；请核对服务商条款与平台 AI 标识要求）", cfg.model.trim());
        let name = format!("AI 生视频 · {}", clean_text(&job.prompt, 20));
        let tags = vec![
            "AI生成".to_string(),
            "能力接入".to_string(),
            format!("模型：{}", cfg.model.trim()),
            "场景生成".to_string(),
        ];
        let base = cfg.base_url.trim().trim_end_matches('/').to_string();
        let scoped = self.ingest_asset(IngestAssetRequest {
            path: temp_path.clone(),
            name: Some(name.clone()),
            kind: Some(AssetKind::Video),
            tags: tags.clone(),
            license: Some(license.clone()),
            source_url: Some(base.clone()),
            scope: Some(AssetScope::Projects),
            scope_ids: Some(vec![job.project_id.clone()]),
        });
        // The same bytes may already exist as a user asset under another
        // scope. Ingesting unscoped merges tags and keeps the existing scope.
        let ingested = match scoped {
            Ok(ingested) => Ok(ingested),
            Err(_) => self.ingest_asset(IngestAssetRequest {
                path: temp_path.clone(),
                name: Some(name),
                kind: Some(AssetKind::Video),
                tags,
                license: Some(license),
                source_url: Some(base),
                scope: None,
                scope_ids: None,
            }),
        };
        let _ = fs::remove_file(&temp_path);
        match ingested {
            Ok(ingested) => {
                let asset = ingested.asset;
                job.asset_id = Some(asset.id.clone());
                job.status = "succeeded".into();
                job.error = None;
                touch(&mut job);
                self.store.upsert_generation_job(&job)?;
                self.audit_job(&job, "generation.job.succeeded", json!({"asset_id": asset.id, "remote_id": remote_id, "deduplicated": ingested.deduplicated, "bytes": asset.bytes}));
                self.finish_bind(&job, &asset.id);
                Ok(())
            }
            Err(err) => self.fail_video_after_download(&mut job, &format!("已下载视频但登记素材失败：{err}")),
        }
    }

    fn fail_video_after_download(&self, job: &mut GenerationJob, detail: &str) -> Result<()> {
        job.status = "failed".into();
        job.error = Some(format!("{detail}。任务 id 已保留，可点「继续查询」重试取回，不会重新提交。"));
        touch(job);
        self.store.upsert_generation_job(job)?;
        self.audit_job(job, "generation.job.failed", json!({"detail": detail, "remote_id": job.remote_id}));
        Ok(())
    }

    fn tag_scene_asset(&self, asset_id: &str) -> Result<()> {
        if let Some(mut asset) = self.store.get_asset(asset_id)? {
            if !asset.tags.iter().any(|tag| tag == "场景生成") {
                asset.tags.push("场景生成".into());
                self.store.upsert_asset(&asset)?;
            }
        }
        Ok(())
    }

    fn audit_job(&self, job: &GenerationJob, action: &str, detail: Value) {
        let _ = self.store.audit(
            action,
            "generation_job",
            &job.id,
            json!({
                "project_id": job.project_id,
                "scene_id": job.scene_id,
                "kind": job.kind,
                "protocol": job.protocol,
                "model": job.model,
                "remote_id": job.remote_id,
                "status": job.status,
                "detail": detail,
            }),
        );
    }

    /// Bind a successful result to its scene when the script has not changed
    /// since the click. Otherwise the asset stays in the library and the job
    /// records why it was not bound.
    fn finish_bind(&self, job: &GenerationJob, asset_id: &str) {
        let guard = job.params.get("bind_guard").and_then(|guard| {
            Some((
                guard.get("narration")?.as_str()?,
                guard.get("visual_asset").and_then(Value::as_str),
            ))
        });
        let (bound, reason) = match self.bind_scene_visual(
            &job.project_id,
            &job.scene_id,
            asset_id,
            &job.base_revision,
            guard,
        ) {
            Ok(true) => (true, None),
            Ok(false) => (false, Some("脚本已变化或分镜不存在；素材已入库，可手动选用")),
            Err(err) => {
                tracing::warn!(job = %job.id, error = %err, "生成素材绑定失败");
                (false, Some("绑定失败，素材已入库，可手动选用"))
            }
        };
        // The job record itself says whether the result reached its scene, so
        // callers never have to guess from a silent `succeeded`.
        if let Ok(Some(mut current)) = self.store.get_generation_job(&job.id) {
            current.params["bind_status"] = json!(if bound { "bound" } else { "skipped" });
            if let Some(reason) = reason {
                current.params["bind_reason"] = json!(reason);
            }
            let _ = self.store.upsert_generation_job(&current);
        }
        self.audit_job(
            job,
            if bound { "generation.job.bound" } else { "generation.job.bind_skipped" },
            json!({"asset_id": asset_id, "reason": reason}),
        );
    }

    /// Read keyframe images into data URLs and collect the plan options for a
    /// video submission. Fails before any network call when a keyframe is
    /// missing or unreadable.
    fn video_submit_options(&self, job: &GenerationJob) -> std::result::Result<job_providers::VideoSubmitOptions, (String, String)> {
        use base64::Engine as _;
        let read = |slot: &str| -> std::result::Result<Option<String>, (String, String)> {
            let Some(id) = job.params.get(slot).and_then(Value::as_str) else {
                return Ok(None);
            };
            let asset = self
                .store
                .get_asset(id)
                .map_err(|err| ("invalid_response".to_string(), format!("读取首帧/尾帧素材失败：{err}")))?
                .ok_or_else(|| ("invalid_response".to_string(), format!("首帧/尾帧素材 `{id}` 不存在。")))?;
            if asset.kind != AssetKind::Image {
                return Err(("invalid_config".to_string(), format!("首帧/尾帧素材 `{id}` 不是图片。")));
            }
            let path = self.root.join(&asset.path);
            let bytes = std::fs::read(&path)
                .map_err(|err| ("invalid_response".to_string(), format!("无法读取首帧/尾帧素材：{err}")))?;
            if bytes.is_empty() || bytes.len() > MAX_GENERATED_MEDIA_BYTES {
                return Err(("invalid_response".to_string(), "首帧/尾帧图片为空或过大。".to_string()));
            }
            let mime = match std::path::Path::new(&asset.path).extension().and_then(|v| v.to_str()) {
                Some("jpg") | Some("jpeg") => "image/jpeg",
                Some("webp") => "image/webp",
                _ => "image/png",
            };
            Ok(Some(format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes))))
        };
        Ok(job_providers::VideoSubmitOptions {
            seed: job.params.get("seed").and_then(Value::as_u64),
            first_frame: read("first_frame_asset_id")?,
            last_frame: read("last_frame_asset_id")?,
            negative_prompt: None,
            precise: job.params.get("precise_prompt").and_then(Value::as_bool).unwrap_or(false),
        })
    }
}

fn frame_scope_allows(service: &StudioService, asset: &frameflow_core::models::Asset, project: &frameflow_core::models::Project) -> bool {
    service
        .store
        .get_asset(&asset.id)
        .ok()
        .flatten()
        .is_some_and(|asset| {
            asset.scope == AssetScope::Global
                || asset.scope == AssetScope::Projects && asset.scope_ids.iter().any(|id| *id == project.id)
                || asset.scope == AssetScope::Accounts
                    && !project.target_account_ids.is_empty()
                    && project.target_account_ids.iter().all(|id| asset.scope_ids.contains(id))
        })
}

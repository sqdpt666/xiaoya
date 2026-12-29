use super::*;
use crate::types::{
    CapabilitiesView, DiscoveredMcpPrompt, DiscoveredMcpTool, GenerateMediaRequest,
    GeneratedMediaResult, ImageModelPatch, ImageModelView, IngestAssetRequest, McpTestResult,
    McpToolPatch, McpToolView, ModelTestResult, StrategyRunRequest, StrategyRunResult,
    StrategyStep, VideoModelPatch, VideoModelView,
};
use frameflow_core::config::{
    AppConfig, CapabilitiesConfig, ImageModelConfig, ImageProtocol, McpToolConfig,
    ModelCandidate, VideoModelConfig, VideoProtocol,
};
use frameflow_core::models::AssetKind;
use std::time::{Duration, Instant};

mod providers;
mod strategy;
mod jobs;
mod job_providers;
mod scene_prompt;

fn valid_http_url(value: &str) -> bool {
    reqwest::Url::parse(value.trim())
        .ok()
        .is_some_and(|url| matches!(url.scheme(), "http" | "https") && url.host_str().is_some())
}

fn valid_env_name(name: &str) -> bool {
    let name = name.trim();
    !name.is_empty()
        && name.len() <= 128
        && name
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn env_present(name: &str) -> bool {
    valid_env_name(name) && frameflow_core::secrets::resolve(name).is_some()
}

fn valid_size(value: &str) -> bool {
    let Some((w, h)) = value.trim().split_once('x') else {
        return false;
    };
    matches!((w.parse::<u32>(), h.parse::<u32>()), (Ok(w), Ok(h)) if (64..=8192).contains(&w) && (64..=8192).contains(&h))
}

fn validate_image_config(cfg: &ImageModelConfig) -> Result<()> {
    if cfg.base_url.trim().is_empty() {
        return Err(FrameError::Validation("生图模型的服务地址不能为空。".into()));
    }
    if !valid_http_url(&cfg.base_url) {
        return Err(FrameError::Validation(
            "生图模型服务地址必须是 http(s) URL（例如 https://api.openai.com/v1）。".into(),
        ));
    }
    if !valid_env_name(&cfg.api_key_env) {
        return Err(FrameError::Validation(
            "生图模型密钥只能填写环境变量名（如 OPENAI_API_KEY），不要粘贴密钥本身。".into(),
        ));
    }
    if cfg.enabled && cfg.model.trim().is_empty() {
        return Err(FrameError::Validation("启用了生图模型，就需要填写模型名。".into()));
    }
    if cfg.model.chars().count() > 200 || cfg.model.chars().any(char::is_control) {
        return Err(FrameError::Validation("生图模型名应为不超过 200 个字符的普通文字。".into()));
    }
    if !valid_size(&cfg.size) {
        return Err(FrameError::Validation(
            "生图默认尺寸应形如 1024x1024，宽高在 64–8192 之间。".into(),
        ));
    }
    if !(1..=3600).contains(&cfg.timeout_secs) {
        return Err(FrameError::Validation("生图超时应在 1–3600 秒之间。".into()));
    }
    Ok(())
}

fn validate_video_config(cfg: &VideoModelConfig) -> Result<()> {
    if cfg.base_url.trim().is_empty() {
        return Err(FrameError::Validation("视频模型的服务地址不能为空。".into()));
    }
    if !valid_http_url(&cfg.base_url) {
        return Err(FrameError::Validation(
            "视频模型服务地址必须是 http(s) URL（例如 https://api.openai.com/v1）。".into(),
        ));
    }
    if !valid_env_name(&cfg.api_key_env) {
        return Err(FrameError::Validation(
            "视频模型密钥只能填写环境变量名（如 OPENAI_API_KEY），不要粘贴密钥本身。".into(),
        ));
    }
    if cfg.enabled && cfg.model.trim().is_empty() {
        return Err(FrameError::Validation("启用了视频模型，就需要填写模型名。".into()));
    }
    if cfg.model.chars().count() > 200 || cfg.model.chars().any(char::is_control) {
        return Err(FrameError::Validation("视频模型名应为不超过 200 个字符的普通文字。".into()));
    }
    if !(1..=60).contains(&cfg.seconds) {
        return Err(FrameError::Validation("视频默认时长应在 1–60 秒之间。".into()));
    }
    if !valid_size(&cfg.size) {
        return Err(FrameError::Validation(
            "视频默认尺寸应形如 720x1280（竖屏）或 1280x720（横屏），宽高在 64–8192 之间。".into(),
        ));
    }
    if !(1..=3600).contains(&cfg.timeout_secs) {
        return Err(FrameError::Validation("视频超时应在 1–3600 秒之间。".into()));
    }
    Ok(())
}

fn clean_text(value: &str, max_chars: usize) -> String {
    let text = value.trim().replace(['\r', '\n', '\t'], " ");
    if text.chars().count() > max_chars {
        text.chars().take(max_chars).collect::<String>() + "…"
    } else {
        text
    }
}

fn validate_mcp_tool(tool: &McpToolConfig) -> Result<()> {
    let id = tool.id.trim();
    if id.is_empty()
        || id.len() > 64
        || !id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
    {
        return Err(FrameError::Validation("工具 ID 只能包含字母、数字、短横线与下划线。".into()));
    }
    let name = tool.name.trim();
    if name.is_empty() || name.chars().count() > 80 || name.chars().any(char::is_control) {
        return Err(FrameError::Validation("工具名称不能为空，且不超过 80 个字符。".into()));
    }
    if tool.description.chars().count() > 400 || tool.description.chars().any(char::is_control) {
        return Err(FrameError::Validation("工具说明不超过 400 个字符，且不能包含控制字符。".into()));
    }
    let command = tool.command.trim();
    if command.is_empty() || command.chars().count() > 512 || command.chars().any(char::is_control) {
        return Err(FrameError::Validation(
            "工具启动命令不能为空，且应为不超过 512 个字符的普通文字（如 npx、node 或可执行文件路径）。".into(),
        ));
    }
    if tool.args.len() > 40
        || tool.args.iter().any(|arg| arg.chars().count() > 500 || arg.chars().any(char::is_control))
    {
        return Err(FrameError::Validation("工具参数最多 40 个，每个不超过 500 个字符，且不能包含换行或控制字符。".into()));
    }
    if !(5..=120).contains(&tool.timeout_secs) {
        return Err(FrameError::Validation("工具发现超时应在 5–120 秒之间。".into()));
    }
    Ok(())
}

fn apply_image_patch(cfg: &mut ImageModelConfig, patch: &ImageModelPatch) -> Result<()> {
    if let Some(value) = patch.enabled {
        cfg.enabled = value;
    }
    if let Some(value) = patch.protocol {
        cfg.protocol = value;
    }
    if let Some(value) = &patch.base_url {
        cfg.base_url = value.trim().to_string();
    }
    if let Some(value) = &patch.model {
        cfg.model = value.trim().to_string();
    }
    if let Some(value) = &patch.api_key_env {
        cfg.api_key_env = value.trim().to_string();
    }
    if let Some(value) = &patch.size {
        cfg.size = value.trim().to_lowercase();
    }
    if let Some(value) = patch.timeout_secs {
        cfg.timeout_secs = value;
    }
    validate_image_config(cfg)
}

fn apply_video_patch(cfg: &mut VideoModelConfig, patch: &VideoModelPatch) -> Result<()> {
    if let Some(value) = patch.enabled {
        cfg.enabled = value;
    }
    if let Some(value) = patch.protocol {
        cfg.protocol = value;
    }
    if let Some(value) = &patch.base_url {
        cfg.base_url = value.trim().to_string();
    }
    if let Some(value) = &patch.model {
        cfg.model = value.trim().to_string();
    }
    if let Some(value) = &patch.api_key_env {
        cfg.api_key_env = value.trim().to_string();
    }
    if let Some(value) = patch.seconds {
        cfg.seconds = value;
    }
    if let Some(value) = &patch.size {
        cfg.size = value.trim().to_lowercase();
    }
    if let Some(value) = patch.timeout_secs {
        cfg.timeout_secs = value;
    }
    validate_video_config(cfg)
}

fn apply_mcp_patch(tools: &mut Vec<McpToolConfig>, patch: &McpToolPatch) -> Result<McpToolConfig> {
    let requested_id = patch.id.as_deref().map(str::trim).filter(|id| !id.is_empty());
    let mut tool = if let Some(id) = requested_id {
        tools
            .iter()
            .find(|tool| tool.id == id)
            .cloned()
            .ok_or_else(|| FrameError::NotFound(format!("找不到 MCP 工具 `{id}`。")))?
    } else {
        let mut fresh = McpToolConfig::default();
        fresh.id = format!("mcp-{}", uuid::Uuid::new_v4().simple().to_string().chars().take(10).collect::<String>());
        fresh
    };
    if let Some(value) = &patch.name {
        tool.name = value.trim().to_string();
    }
    if let Some(value) = &patch.description {
        tool.description = value.trim().to_string();
    }
    if let Some(value) = patch.enabled {
        tool.enabled = value;
    }
    if let Some(value) = &patch.command {
        tool.command = value.trim().to_string();
    }
    if let Some(value) = &patch.args {
        tool.args = value.iter().map(|arg| arg.trim().to_string()).filter(|arg| !arg.is_empty()).collect();
    }
    if let Some(value) = patch.timeout_secs {
        tool.timeout_secs = value;
    }
    validate_mcp_tool(&tool)?;
    if let Some(index) = tools.iter().position(|existing| existing.id == tool.id) {
        tools[index] = tool.clone();
    } else {
        if tools.len() >= 30 {
            return Err(FrameError::Validation("最多登记 30 个 MCP 工具。".into()));
        }
        tools.push(tool.clone());
    }
    Ok(tool)
}

fn image_view(cfg: &ImageModelConfig) -> ImageModelView {
    let key_present = env_present(&cfg.api_key_env);
    let fields_ok = valid_http_url(&cfg.base_url)
        && valid_env_name(&cfg.api_key_env)
        && !cfg.model.trim().is_empty()
        && valid_size(&cfg.size);
    let ready = cfg.enabled && fields_ok && key_present;
    let detail = if !cfg.enabled {
        "未启用。填写并保存后可点击「保存并测试连接」；测试只检查 /models 与鉴权，不发起生图计费请求。".into()
    } else if cfg.model.trim().is_empty() {
        "已启用，但还缺模型名。".into()
    } else if !valid_http_url(&cfg.base_url) {
        "已启用，但服务地址不是有效的 http(s) URL。".into()
    } else if !key_present {
        format!("已启用；没有检测到环境变量 {}，尚未联网验证。", cfg.api_key_env)
    } else {
        format!("配置就绪：已检测到环境变量 {}（尚未联网验证）。", cfg.api_key_env)
    };
    ImageModelView {
        enabled: cfg.enabled,
        protocol: cfg.protocol,
        base_url: cfg.base_url.clone(),
        model: cfg.model.clone(),
        api_key_env: cfg.api_key_env.clone(),
        key_present,
        size: cfg.size.clone(),
        timeout_secs: cfg.timeout_secs,
        ready,
        detail,
    }
}

fn video_view(cfg: &VideoModelConfig) -> VideoModelView {
    let key_present = env_present(&cfg.api_key_env);
    let fields_ok = valid_http_url(&cfg.base_url)
        && valid_env_name(&cfg.api_key_env)
        && !cfg.model.trim().is_empty();
    let ready = cfg.enabled && fields_ok && key_present;
    let detail = if !cfg.enabled {
        "未启用。填写并保存后可点击「保存并测试连接」；测试只检查 /models 与鉴权，不发起视频生成计费请求。".into()
    } else if cfg.model.trim().is_empty() {
        "已启用，但还缺模型名。".into()
    } else if !valid_http_url(&cfg.base_url) {
        "已启用，但服务地址不是有效的 http(s) URL。".into()
    } else if !key_present {
        format!("已启用；没有检测到环境变量 {}，尚未联网验证。", cfg.api_key_env)
    } else {
        format!("配置就绪：已检测到环境变量 {}（尚未联网验证）。", cfg.api_key_env)
    };
    VideoModelView {
        enabled: cfg.enabled,
        protocol: cfg.protocol,
        base_url: cfg.base_url.clone(),
        model: cfg.model.clone(),
        api_key_env: cfg.api_key_env.clone(),
        key_present,
        seconds: cfg.seconds,
        size: cfg.size.clone(),
        timeout_secs: cfg.timeout_secs,
        ready,
        detail,
    }
}

fn mcp_view(cfg: &McpToolConfig) -> McpToolView {
    McpToolView {
        id: cfg.id.clone(),
        name: cfg.name.clone(),
        description: cfg.description.clone(),
        enabled: cfg.enabled,
        command: cfg.command.clone(),
        args: cfg.args.clone(),
        timeout_secs: cfg.timeout_secs,
    }
}

impl StudioService {
    pub fn capabilities_view(&self) -> CapabilitiesView {
        let cfg = self.cfg();
        CapabilitiesView {
            config_path: self.config_path.to_string_lossy().to_string(),
            image: image_view(&cfg.capabilities.image),
            video: video_view(&cfg.capabilities.video),
            mcp_tools: cfg.capabilities.mcp_tools.iter().map(mcp_view).collect(),
        }
    }

    fn update_capabilities<F>(&self, mutate: F, section: &str) -> Result<()>
    where
        F: FnOnce(&mut CapabilitiesConfig) -> Result<()>,
    {
        let mut live = self.live.write().unwrap_or_else(|err| err.into_inner());
        let mut candidate = live.0.clone();
        let engine = live.1.clone();
        mutate(&mut candidate.capabilities)?;
        candidate.sync_legacy_image_into_channels();
        candidate.sync_legacy_video_into_channels();
        candidate.refresh_legacy_mirror();
        super::channels::validate_channels(&candidate.channels)?;
        let disk = AppConfig::load(&self.config_path).map_err(|_| {
            FrameError::Conflict("配置文件已损坏或不可读，请检查并重新启动工作台。".into())
        })?;
        if stable_json_hash(&disk)? != stable_json_hash(&live.0)? {
            return Err(FrameError::Conflict(
                "配置文件已从外部更改，请重启工作台以加载新设置。".into(),
            ));
        }
        let backup = self.root.join("data/config.backup.toml");
        if !backup.exists() {
            if let Some(parent) = backup.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::copy(&self.config_path, &backup)?;
        }
        candidate.save(&self.config_path)?;
        *live = (candidate, engine);
        drop(live);
        self.store.audit("capabilities.updated", "workspace", "config", json!({"section": section}))?;
        Ok(())
    }

    pub fn update_capability_image(&self, patch: &ImageModelPatch) -> Result<CapabilitiesView> {
        self.update_capabilities(|cfg| apply_image_patch(&mut cfg.image, patch), "image")?;
        Ok(self.capabilities_view())
    }

    pub fn update_capability_video(&self, patch: &VideoModelPatch) -> Result<CapabilitiesView> {
        self.update_capabilities(|cfg| apply_video_patch(&mut cfg.video, patch), "video")?;
        Ok(self.capabilities_view())
    }

    pub fn upsert_mcp_tool(&self, patch: &McpToolPatch) -> Result<CapabilitiesView> {
        self.update_capabilities(|cfg| apply_mcp_patch(&mut cfg.mcp_tools, patch).map(|_| ()), "mcp_tool")?;
        Ok(self.capabilities_view())
    }

    pub fn remove_mcp_tool(&self, id: &str) -> Result<CapabilitiesView> {
        let id = id.trim();
        self.update_capabilities(|cfg| {
            let before = cfg.mcp_tools.len();
            cfg.mcp_tools.retain(|tool| tool.id != id);
            if cfg.mcp_tools.len() == before {
                return Err(FrameError::NotFound(format!("找不到 MCP 工具 `{id}`。")));
            }
            Ok(())
        }, "mcp_tool")?;
        Ok(self.capabilities_view())
    }

    pub async fn test_capability_image(&self) -> ModelTestResult {
        let cfg = self.cfg().capabilities.image;
        test_image_config_draft(&cfg).await
    }

    pub async fn test_capability_video(&self) -> ModelTestResult {
        let cfg = self.cfg().capabilities.video;
        test_video_config_draft(&cfg).await
    }

    pub async fn test_mcp_tool(&self, id: &str) -> Result<McpTestResult> {
        let cfg = self.cfg();
        let tool = cfg
            .capabilities
            .mcp_tools
            .iter()
            .find(|tool| tool.id == id.trim())
            .cloned()
            .ok_or_else(|| FrameError::NotFound(format!("找不到 MCP 工具 `{id}`。")))?;
        Ok(discover_mcp_tools(&tool).await)
    }

    /// Resolve an asset blob for the local preview endpoint. Only files under
    /// the workspace's own content-addressed asset directory are served.
    pub fn asset_media_path(&self, id: &str) -> Result<(PathBuf, &'static str)> {
        let asset = self
            .store
            .get_asset(id)?
            .ok_or_else(|| FrameError::NotFound("素材不存在。".into()))?;
        let path = self.root.join(&asset.path).canonicalize()?;
        let blobs = self.root.join("assets/blobs").canonicalize()?;
        if !path.starts_with(&blobs) {
            return Err(FrameError::PermissionDenied("素材不在当前工作区。".into()));
        }
        let ext = path
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let content_type = match ext.as_str() {
            "png" => "image/png",
            "jpg" | "jpeg" => "image/jpeg",
            "webp" => "image/webp",
            "gif" => "image/gif",
            "mp4" | "m4v" => "video/mp4",
            "webm" => "video/webm",
            "mov" => "video/quicktime",
            _ => "application/octet-stream",
        };
        Ok((path, content_type))
    }

    /// Explicit, user-triggered image generation. No background calls, no
    /// automatic retries: one click sends at most one paid generation request.
    pub async fn generate_capability_image(
        &self,
        request: &GenerateMediaRequest,
    ) -> GeneratedMediaResult {
        let cfg = self.cfg();
        let candidates = cfg.image_candidates();
        self.generate_image_with_fallback(&candidates, cfg.channels.fallback, request)
            .await
    }

    /// Try image channels in priority order. Image generation is synchronous:
    /// an explicit refusal (quota / rate limit / auth / unreachable) means no
    /// image was produced, so trying the next channel cannot double-bill.
    pub(super) async fn generate_image_with_fallback(
        &self,
        candidates: &[ModelCandidate<ImageModelConfig>],
        fallback_enabled: bool,
        request: &GenerateMediaRequest,
    ) -> GeneratedMediaResult {
        if candidates.is_empty() {
            return GeneratedMediaResult {
                ok: false,
                status: "disabled".into(),
                detail: "没有可用的生图渠道。请在「设置 → 模型渠道」启用至少一个生图能力并配置密钥。"
                    .into(),
                asset: None,
                remote_id: None,
                elapsed_ms: 0,
                channel_id: None,
                channel_name: None,
                fallback_used: false,
            };
        }
        let mut attempts: Vec<String> = Vec::new();
        for (index, candidate) in candidates.iter().enumerate() {
            let mut result = self
                .generate_image_with_config(&candidate.config, request)
                .await;
            result.channel_id = Some(candidate.channel_id.clone());
            result.channel_name = Some(candidate.channel_name.clone());
            result.fallback_used = index > 0;
            let has_next = index + 1 < candidates.len();
            if result.ok {
                if !attempts.is_empty() {
                    result.detail = format!(
                        "{}（已自动降级到渠道「{}」；此前：{}）",
                        result.detail,
                        candidate.channel_name,
                        attempts.join("；")
                    );
                }
                return result;
            }
            let eligible = media_fallback_eligible("image", &result);
            if fallback_enabled && eligible && has_next {
                attempts.push(format!("{}：{}", candidate.channel_name, result.detail));
                continue;
            }
            if !attempts.is_empty() {
                result.detail = format!(
                    "{}。此前已尝试：{}",
                    result.detail,
                    attempts.join("；")
                );
            }
            return result;
        }
        unreachable!("candidates is not empty and the loop returns on the last item")
    }

    /// Same single-shot image generation path as the capability hub, with an
    /// explicit model configuration (used by per-scene jobs that override the
    /// size to match the project's canvas).
    pub(super) async fn generate_image_with_config(
        &self,
        cfg: &ImageModelConfig,
        request: &GenerateMediaRequest,
    ) -> GeneratedMediaResult {
        if cfg.protocol != ImageProtocol::OpenAiImages {
            return providers::generate_provider_image(self, cfg, request).await;
        }
        generate_image_impl(self, cfg, request).await
    }

    /// Explicit, user-triggered video generation. Submits once, polls that
    /// remote job and downloads its content; never submits a duplicate job on
    /// timeout or polling errors.
    pub async fn generate_capability_video(
        &self,
        request: &GenerateMediaRequest,
    ) -> GeneratedMediaResult {
        let cfg = self.cfg();
        let candidates = cfg.video_candidates();
        self.generate_video_with_fallback(&candidates, cfg.channels.fallback, request)
            .await
    }

    /// Try video channels in priority order. Only a clear rejection before a
    /// remote task exists is retried on the next channel; once a provider has
    /// accepted a task (remote_id present) or the outcome is ambiguous
    /// (timeout / connection lost / 5xx), the call never re-submits to avoid
    /// duplicate billing.
    pub(super) async fn generate_video_with_fallback(
        &self,
        candidates: &[ModelCandidate<VideoModelConfig>],
        fallback_enabled: bool,
        request: &GenerateMediaRequest,
    ) -> GeneratedMediaResult {
        if candidates.is_empty() {
            return GeneratedMediaResult {
                ok: false,
                status: "disabled".into(),
                detail: "没有可用的生视频渠道。请在「设置 → 模型渠道」启用至少一个生视频能力并配置密钥。"
                    .into(),
                asset: None,
                remote_id: None,
                elapsed_ms: 0,
                channel_id: None,
                channel_name: None,
                fallback_used: false,
            };
        }
        let mut attempts: Vec<String> = Vec::new();
        for (index, candidate) in candidates.iter().enumerate() {
            let cfg = &candidate.config;
            let mut result = if cfg.protocol != VideoProtocol::OpenAiVideos {
                providers::generate_provider_video(self, cfg, request).await
            } else {
                generate_video_impl(self, cfg, request).await
            };
            result.channel_id = Some(candidate.channel_id.clone());
            result.channel_name = Some(candidate.channel_name.clone());
            result.fallback_used = index > 0;
            let has_next = index + 1 < candidates.len();
            if result.ok {
                if !attempts.is_empty() {
                    result.detail = format!(
                        "{}（已自动降级到渠道「{}」；此前：{}）",
                        result.detail,
                        candidate.channel_name,
                        attempts.join("；")
                    );
                }
                return result;
            }
            let eligible = result.remote_id.is_none() && media_fallback_eligible("video", &result);
            if fallback_enabled && eligible && has_next {
                attempts.push(format!("{}：{}", candidate.channel_name, result.detail));
                continue;
            }
            if !attempts.is_empty() {
                result.detail = format!(
                    "{}。此前已尝试：{}",
                    result.detail,
                    attempts.join("；")
                );
            }
            return result;
        }
        unreachable!("candidates is not empty and the loop returns on the last item")
    }

    /// AI strategy mode: one OpenAI-compatible chat operation with native
    /// function tools for the user's enabled image/video providers. The model
    /// decides when to call a tool; every call has a hard budget and produces
    /// an AI-labelled asset in the library (never auto-inserted into projects).
    pub async fn run_capability_strategy(&self, request: &StrategyRunRequest) -> StrategyRunResult {
        strategy::run_strategy(self, request).await
    }
}

const MAX_GENERATED_MEDIA_BYTES: usize = 192 * 1024 * 1024;

fn media_precheck(
    prompt: &str,
    enabled: bool,
    base_url: &str,
    model: &str,
    key_env: &str,
    label: &str,
) -> std::result::Result<String, (String, String)> {
    let prompt = prompt.trim();
    if prompt.is_empty() {
        return Err(("invalid_prompt".into(), "请先填写画面提示词，再点击生成。".into()));
    }
    if prompt.chars().count() > 2000 {
        return Err(("invalid_prompt".into(), "画面提示词请控制在 2000 个字符以内。".into()));
    }
    if !enabled {
        return Err((
            "disabled".into(),
            format!("{label}尚未启用。请先在卡片里勾选启用并保存配置，再生成。"),
        ));
    }
    if model.trim().is_empty() || !valid_http_url(base_url) || !valid_env_name(key_env) {
        return Err((
            "invalid_config".into(),
            format!("{label}配置不完整或格式无效，请先修正并保存。"),
        ));
    }
    let Some(key) = frameflow_core::secrets::resolve(key_env) else {
        return Err((
            "missing_key".into(),
            format!("未检测到密钥 {key_env}（环境变量或内置凭据库均无），未发起生成。可在设置页填写密钥，或设置环境变量后重试。"),
        ));
    };
    Ok(key)
}

fn media_client(timeout_secs: u64) -> std::result::Result<reqwest::Client, (String, String)> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(timeout_secs.clamp(5, 900)))
        .build()
        .map_err(|err| ("unreachable".into(), format!("无法创建 HTTP 客户端：{err}")))
}

fn media_request_failure(err: reqwest::Error, label: &str, timeout_secs: u64) -> (String, String) {
    if err.is_timeout() {
        ("timeout".into(), format!("{label}请求超过 {timeout_secs} 秒未完成。"))
    } else {
        (
            "unreachable".into(),
            format!("无法连接{label}服务：{}", clean_text(&err.without_url().to_string(), 160)),
        )
    }
}

fn remote_error_message(body: &str) -> Option<String> {
    let value: Value = serde_json::from_str(body).ok()?;
    let message = value
        .pointer("/error/message")
        .and_then(Value::as_str)
        .or_else(|| value.get("message").and_then(Value::as_str))
        .or_else(|| value.get("error").and_then(Value::as_str))?;
    let cleaned = clean_text(message, 180);
    if cleaned.is_empty() { None } else { Some(format!("服务返回：{cleaned}")) }
}

async fn media_http_failure(response: reqwest::Response, label: &str) -> (String, String) {
    let code = response.status().as_u16();
    let body = response.text().await.unwrap_or_default();
    let detail = remote_error_message(&body).unwrap_or_else(|| format!("{label}服务返回错误。"));
    let status = if code == 401 || code == 403 {
        "unauthorized"
    } else if code == 429 {
        "rate_limited"
    } else {
        "http_error"
    };
    (status.into(), format!("{detail}（HTTP {code}）"))
}

fn inspect_generated_image(bytes: &[u8]) -> Option<(&'static str, u32, u32)> {
    use image::ImageFormat;
    let format = image::guess_format(bytes).ok()?;
    let ext = match format {
        ImageFormat::Png => "png",
        ImageFormat::Jpeg => "jpg",
        ImageFormat::WebP => "webp",
        _ => return None,
    };
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let (width, height) = reader.into_dimensions().ok()?;
    if width == 0 || height == 0 || width > 16_384 || height > 16_384 {
        return None;
    }
    Some((ext, width, height))
}

fn inspect_generated_video(bytes: &[u8]) -> Option<&'static str> {
    if bytes.len() < 12 {
        return None;
    }
    if bytes[4..8] == *b"ftyp" {
        return Some("mp4");
    }
    if bytes.starts_with(&[0x1a, 0x45, 0xdf, 0xa3]) {
        return Some("webm");
    }
    None
}

fn generation_failure(mut result: GeneratedMediaResult, started: Instant, status: String, detail: String) -> GeneratedMediaResult {
    result.ok = false;
    result.status = status;
    result.detail = detail;
    result.elapsed_ms = started.elapsed().as_millis() as u64;
    result
}

/// The server failed while handling the request; it does not say whether a
/// task was created.
pub(super) fn detail_is_server_error(detail: &str) -> bool {
    let lower = detail.to_lowercase();
    ["http 500", "http 502", "http 503", "http 504", "http 520", "http 522", "http 524"]
        .iter()
        .any(|keyword| lower.contains(keyword))
}

fn detail_looks_like_refusal(detail: &str) -> bool {
    let lower = detail.to_lowercase();
    [
        "quota",
        "insufficient",
        "balance",
        "余额",
        "额度",
        "欠费",
        "billing",
        "credit",
        "rate limit",
        "too many requests",
        "exceeded",
        "unauthorized",
        "invalid api key",
        "http 401",
        "http 402",
        "http 403",
        "http 404",
        "http 429",
        "http 500",
        "http 502",
        "http 503",
        "http 504",
    ]
    .iter()
    .any(|keyword| lower.contains(keyword))
}

/// Whether a failed media call may safely be retried on the next channel.
/// A timeout or ambiguous connection loss is never eligible: the provider may
/// have accepted (and billed) the request even though no response arrived.
pub(super) fn media_fallback_eligible(kind: &str, result: &GeneratedMediaResult) -> bool {
    if result.ok {
        return false;
    }
    match result.status.as_str() {
        "disabled" | "missing_key" | "invalid_config" | "unauthorized" | "rate_limited"
        | "insufficient_balance" => true,
        // For video, a 5xx answer to the create request is ambiguous: the
        // provider may have accepted (and billed) the task. Never re-submit.
        "http_error" => {
            detail_looks_like_refusal(&result.detail)
                && (kind == "image" || !detail_is_server_error(&result.detail))
        }
        "unreachable" => kind == "image",
        _ => false,
    }
}

async fn generate_image_impl(
    service: &StudioService,
    cfg: &ImageModelConfig,
    request: &GenerateMediaRequest,
) -> GeneratedMediaResult {
    use base64::Engine as _;
    let started = Instant::now();
    let empty = || GeneratedMediaResult {
        ok: false, status: String::new(), detail: String::new(), asset: None, remote_id: None, elapsed_ms: 0,
        channel_id: None, channel_name: None, fallback_used: false,
    };
    let label = "生图模型";
    let key = match media_precheck(&request.prompt, cfg.enabled, &cfg.base_url, &cfg.model, &cfg.api_key_env, label) {
        Ok(key) => key,
        Err((status, detail)) => return generation_failure(empty(), started, status, detail),
    };
    let timeout_secs = cfg.timeout_secs.clamp(10, 900);
    let client = match media_client(timeout_secs) {
        Ok(client) => client,
        Err((status, detail)) => return generation_failure(empty(), started, status, detail),
    };
    let base = cfg.base_url.trim().trim_end_matches('/');
    let url = format!("{base}/images/generations");
    let body = json!({
        "model": cfg.model.trim(), "prompt": request.prompt.trim(), "n": 1, "size": cfg.size.trim(),
    });
    let response = match client.post(&url).bearer_auth(&key).header("Accept", "application/json").json(&body).send().await {
        Ok(response) => response,
        Err(err) => {
            let (status, detail) = media_request_failure(err, label, timeout_secs);
            return generation_failure(empty(), started, status, detail);
        }
    };
    if !response.status().is_success() {
        let (status, detail) = media_http_failure(response, label).await;
        return generation_failure(empty(), started, status, detail);
    }
    let payload: Value = match response.json().await {
        Ok(value) => value,
        Err(_) => return generation_failure(empty(), started, "invalid_response".into(), "生图服务返回成功状态，但不是可解析的 JSON。".into()),
    };
    let Some(item) = payload.get("data").and_then(Value::as_array).and_then(|items| items.first()) else {
        return generation_failure(empty(), started, "invalid_response".into(), "生图响应缺少 data[0]，无法取得图片。".into());
    };
    let bytes: Vec<u8>;
    if let Some(encoded) = item.get("b64_json").and_then(Value::as_str) {
        let raw = encoded.trim();
        let raw = raw.strip_prefix("data:").and_then(|rest| rest.split_once("base64,").map(|(_, b)| b)).unwrap_or(raw);
        match base64::engine::general_purpose::STANDARD.decode(raw) {
            Ok(decoded) => bytes = decoded,
            Err(_) => return generation_failure(empty(), started, "invalid_response".into(), "生图响应里的 b64_json 无法解码为图片。".into()),
        }
    } else if let Some(image_url) = item.get("url").and_then(Value::as_str) {
        if !valid_http_url(image_url) {
            return generation_failure(empty(), started, "invalid_response".into(), "生图响应里的图片 URL 不是有效的 http(s) 地址。".into());
        }
        // Never attach the provider key to a possibly third-party download URL.
        let download = match client.get(image_url).header("Accept", "image/*").send().await {
            Ok(response) => response,
            Err(err) => {
                let (status, detail) = media_request_failure(err, "生成图片下载", timeout_secs);
                return generation_failure(empty(), started, status, detail);
            }
        };
        if !download.status().is_success() {
            let (status, detail) = media_http_failure(download, "生成图片下载").await;
            return generation_failure(empty(), started, status, detail);
        }
        if download.content_length().is_some_and(|len| len as usize > MAX_GENERATED_MEDIA_BYTES) {
            return generation_failure(empty(), started, "invalid_response".into(), "生成图片超过 192MB 上限，已拒绝保存。".into());
        }
        match download.bytes().await {
            Ok(downloaded) if !downloaded.is_empty() && downloaded.len() <= MAX_GENERATED_MEDIA_BYTES => bytes = downloaded.to_vec(),
            Ok(_) => return generation_failure(empty(), started, "invalid_response".into(), "下载到的生成图片为空或超过 192MB 上限。".into()),
            Err(err) => {
                let (status, detail) = media_request_failure(err, "生成图片下载", timeout_secs);
                return generation_failure(empty(), started, status, detail);
            }
        }
    } else {
        return generation_failure(empty(), started, "invalid_response".into(), "生图响应没有 b64_json 或 url。".into());
    }
    if bytes.is_empty() || bytes.len() > MAX_GENERATED_MEDIA_BYTES {
        return generation_failure(empty(), started, "invalid_response".into(), "生成图片为空或超过 192MB 上限。".into());
    }
    let Some((ext, width, height)) = inspect_generated_image(&bytes) else {
        return generation_failure(empty(), started, "invalid_response".into(), "返回内容不是可识别的 PNG / JPEG / WebP 图片。".into());
    };
    let folder = service.root.join("generated");
    if let Err(err) = fs::create_dir_all(&folder) {
        return generation_failure(empty(), started, "save_failed".into(), format!("无法创建生成文件目录：{err}"));
    }
    let temp_path = folder.join(format!("image-{}.{}", uuid::Uuid::new_v4().simple(), ext));
    if let Err(err) = fs::write(&temp_path, &bytes) {
        return generation_failure(empty(), started, "save_failed".into(), format!("无法保存生成图片到工作区：{err}"));
    }
    let base_meta = base.to_string();
    let license = format!("AI 生成（模型 {}；请核对服务商条款与平台 AI 标识要求）", cfg.model.trim());
    let name = format!("AI 生图 · {}", clean_text(&request.prompt, 20));
    let ingested = service.ingest_asset(IngestAssetRequest {
        path: temp_path.clone(),
        name: Some(name),
        kind: Some(AssetKind::Image),
        tags: vec!["AI生成".into(), "能力接入".into(), format!("模型：{}", cfg.model.trim())],
        license: Some(license),
        source_url: Some(base_meta),
        scope: None,
        scope_ids: None,
    });
    let _ = fs::remove_file(&temp_path);
    match ingested {
        Ok(ingested) => {
            let asset = ingested.asset;
            let elapsed_ms = started.elapsed().as_millis() as u64;
            let _ = service.store.audit(
                "capabilities.image.generated",
                "asset",
                &asset.id,
                json!({"protocol": "openai_images", "model": cfg.model.trim(), "size": cfg.size, "bytes": asset.bytes, "elapsed_ms": elapsed_ms}),
            );
            let mut result = empty();
            result.ok = true;
            result.status = "generated".into();
            result.detail = format!(
                "已生成并登记到素材库：{}×{}，{} 字节{}。素材带有「AI生成」标签与许可说明；请人工检查内容、服务商条款与平台 AI 标识要求。",
                width,
                height,
                asset.bytes,
                if ingested.deduplicated { "（与已有素材相同，沿用原素材）" } else { "" }
            );
            result.asset = Some(asset);
            result.elapsed_ms = elapsed_ms;
            result
        }
        Err(err) => generation_failure(empty(), started, "save_failed".into(), format!("收到生成图片，但登记到素材库失败：{err}")),
    }
}

async fn generate_video_impl(
    service: &StudioService,
    cfg: &VideoModelConfig,
    request: &GenerateMediaRequest,
) -> GeneratedMediaResult {
    let started = Instant::now();
    let empty = || GeneratedMediaResult {
        ok: false, status: String::new(), detail: String::new(), asset: None, remote_id: None, elapsed_ms: 0,
        channel_id: None, channel_name: None, fallback_used: false,
    };
    let label = "视频模型";
    let key = match media_precheck(&request.prompt, cfg.enabled, &cfg.base_url, &cfg.model, &cfg.api_key_env, label) {
        Ok(key) => key,
        Err((status, detail)) => return generation_failure(empty(), started, status, detail),
    };
    let timeout_secs = cfg.timeout_secs.clamp(10, 3600);
    // Each individual HTTP request is bounded; the overall job deadline below
    // is what decides whether we keep polling.
    let client = match media_client(timeout_secs.min(90)) {
        Ok(client) => client,
        Err((status, detail)) => return generation_failure(empty(), started, status, detail),
    };
    let base = cfg.base_url.trim().trim_end_matches('/');
    let create_url = format!("{base}/videos");
    let body = json!({
        "model": cfg.model.trim(), "prompt": request.prompt.trim(),
        "seconds": cfg.seconds.to_string(), "size": cfg.size.trim(),
    });
    let response = match client.post(&create_url).bearer_auth(&key).header("Accept", "application/json").json(&body).send().await {
        Ok(response) => response,
        Err(err) => {
            let (status, detail) = media_request_failure(err, label, timeout_secs);
            return generation_failure(empty(), started, status, detail);
        }
    };
    if !response.status().is_success() {
        let (status, detail) = media_http_failure(response, label).await;
        return generation_failure(empty(), started, status, detail);
    }
    let mut payload: Value = match response.json().await {
        Ok(value) => value,
        Err(_) => return generation_failure(empty(), started, "invalid_response".into(), "视频服务返回成功状态，但不是可解析的 JSON。".into()),
    };
    let Some(remote_id) = payload.get("id").and_then(Value::as_str).map(str::trim).filter(|id| !id.is_empty()).map(str::to_string) else {
        return generation_failure(empty(), started, "invalid_response".into(), "视频任务响应缺少 id，无法轮询结果。".into());
    };
    let mut result = empty();
    result.remote_id = Some(remote_id.clone());
    let deadline = started + Duration::from_secs(timeout_secs);
    let mut status_text = payload.get("status").and_then(Value::as_str).unwrap_or("queued").to_ascii_lowercase();
    let mut last_message = payload.pointer("/error/message").and_then(Value::as_str).map(|m| clean_text(m, 160));
    loop {
        match status_text.as_str() {
            "completed" | "succeeded" | "done" => break,
            "failed" | "error" | "cancelled" | "canceled" | "expired" => {
                let detail = format!(
                    "视频任务 {remote_id} 未成功（状态：{}）。{}",
                    if status_text.is_empty() { "unknown" } else { status_text.as_str() },
                    last_message.map(|m| format!("服务信息：{m}")).unwrap_or_default()
                );
                result.detail = detail.clone();
                return generation_failure(result, started, "generation_failed".into(), detail);
            }
            _ => {}
        }
        if Instant::now() >= deadline {
            let detail = format!(
                "视频任务 {remote_id} 在 {timeout_secs} 秒内未完成（最后状态：{}）。任务可能仍在服务商侧运行；没有自动重试或重复提交。可稍后用任务 id 查询。",
                if status_text.is_empty() { "unknown" } else { status_text.as_str() }
            );
            result.detail = detail.clone();
            return generation_failure(result, started, "timeout".into(), detail);
        }
        let delay_ms = if started.elapsed() < Duration::from_secs(3) { 600 } else { 1800 };
        tokio::time::sleep(Duration::from_millis(delay_ms)).await;
        let poll_url = format!("{base}/videos/{remote_id}");
        let poll_response = match client.get(&poll_url).bearer_auth(&key).header("Accept", "application/json").send().await {
            Ok(response) => response,
            Err(err) => {
                let (status, detail) = media_request_failure(err, "视频任务查询", timeout_secs);
                return generation_failure(result, started, status, detail);
            }
        };
        if !poll_response.status().is_success() {
            let (status, detail) = media_http_failure(poll_response, "视频任务查询").await;
            return generation_failure(result, started, status, detail);
        }
        payload = match poll_response.json().await {
            Ok(value) => value,
            Err(_) => return generation_failure(result, started, "invalid_response".into(), "视频任务查询返回了无法解析的 JSON。".into()),
        };
        status_text = payload.get("status").and_then(Value::as_str).unwrap_or("").to_ascii_lowercase();
        if let Some(message) = payload.pointer("/error/message").and_then(Value::as_str) {
            last_message = Some(clean_text(message, 160));
        }
    }
    let content_url = format!("{base}/videos/{remote_id}/content");
    let download = match client.get(&content_url).bearer_auth(&key).send().await {
        Ok(response) => response,
        Err(err) => {
            let (status, detail) = media_request_failure(err, "视频下载", timeout_secs);
            return generation_failure(result, started, status, detail);
        }
    };
    if !download.status().is_success() {
        let (status, detail) = media_http_failure(download, "视频下载").await;
        return generation_failure(result, started, status, detail);
    }
    if download.content_length().is_some_and(|len| len as usize > MAX_GENERATED_MEDIA_BYTES) {
        return generation_failure(result, started, "invalid_response".into(), "生成视频超过 192MB 上限，已拒绝保存。".into());
    }
    let bytes = match download.bytes().await {
        Ok(bytes) => bytes.to_vec(),
        Err(err) => {
            let (status, detail) = media_request_failure(err, "视频下载", timeout_secs);
            return generation_failure(result, started, status, detail);
        }
    };
    if bytes.is_empty() || bytes.len() > MAX_GENERATED_MEDIA_BYTES {
        return generation_failure(result, started, "invalid_response".into(), "生成的视频为空或超过 192MB 上限。".into());
    }
    let Some(ext) = inspect_generated_video(&bytes) else {
        return generation_failure(result, started, "invalid_response".into(), "下载内容不是可识别的 MP4 / WebM 视频。".into());
    };
    let folder = service.root.join("generated");
    if let Err(err) = fs::create_dir_all(&folder) {
        return generation_failure(result, started, "save_failed".into(), format!("无法创建生成文件目录：{err}"));
    }
    let temp_path = folder.join(format!("video-{}.{}", uuid::Uuid::new_v4().simple(), ext));
    if let Err(err) = fs::write(&temp_path, &bytes) {
        return generation_failure(result, started, "save_failed".into(), format!("无法保存生成视频到工作区：{err}"));
    }
    let base_meta = base.to_string();
    let license = format!("AI 生成（模型 {}；请核对服务商条款与平台 AI 标识要求）", cfg.model.trim());
    let name = format!("AI 生视频 · {}", clean_text(&request.prompt, 20));
    let ingested = service.ingest_asset(IngestAssetRequest {
        path: temp_path.clone(),
        name: Some(name),
        kind: Some(AssetKind::Video),
        tags: vec!["AI生成".into(), "能力接入".into(), format!("模型：{}", cfg.model.trim())],
        license: Some(license),
        source_url: Some(base_meta),
        scope: None,
        scope_ids: None,
    });
    let _ = fs::remove_file(&temp_path);
    match ingested {
        Ok(ingested) => {
            let asset = ingested.asset;
            let elapsed_ms = started.elapsed().as_millis() as u64;
            let _ = service.store.audit(
                "capabilities.video.generated",
                "asset",
                &asset.id,
                json!({"protocol": "openai_videos", "model": cfg.model.trim(), "seconds": cfg.seconds, "size": cfg.size, "remote_id": remote_id, "bytes": asset.bytes, "elapsed_ms": elapsed_ms}),
            );
            result.ok = true;
            result.status = "generated".into();
            result.detail = format!(
                "已生成视频并登记到素材库：{}，{} 字节{}。任务 id：{remote_id}；素材带有「AI生成」标签与许可说明，请人工检查内容、服务商条款与平台 AI 标识要求。",
                asset.duration_ms.map(|ms| format!("{:.1} 秒", ms as f64 / 1000.0)).unwrap_or_else(|| "时长未探测".into()),
                asset.bytes,
                if ingested.deduplicated { "（与已有素材相同，沿用原素材）" } else { "" }
            );
            result.asset = Some(asset);
            result.elapsed_ms = elapsed_ms;
            result
        }
        Err(err) => generation_failure(result, started, "save_failed".into(), format!("收到生成视频，但登记到素材库失败：{err}")),
    }
}

async fn test_openai_compatible_models(
    label: &str,
    base_url: &str,
    configured_model: &str,
    key_env: &str,
    timeout_secs: u64,
    enabled: bool,
) -> ModelTestResult {
    let started = Instant::now();
    let mut result = ModelTestResult { ok: false, status: String::new(), detail: String::new(), models: vec![], elapsed_ms: 0 };
    if !valid_http_url(base_url) {
        result.status = "unreachable".into();
        result.detail = format!("{label}服务地址不是有效的 http(s) URL，未发起网络请求。");
        return result;
    }
    if !valid_env_name(key_env) {
        result.status = "missing_key".into();
        result.detail = "密钥环境变量名格式无效，未发起网络请求。".into();
        return result;
    }
    let Some(key) = std::env::var(key_env.trim()).ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty()) else {
        result.status = "missing_key".into();
        result.detail = format!("未检测到环境变量 {key_env}，未发起网络请求。请先在系统中设置该环境变量并重启小芽。");
        return result;
    };
    let url = format!("{}/models", base_url.trim().trim_end_matches('/'));
    let client = match reqwest::Client::builder().timeout(Duration::from_secs(timeout_secs.clamp(1, 25))).build() {
        Ok(client) => client,
        Err(err) => {
            result.status = "unreachable".into();
            result.detail = format!("无法创建 HTTP 客户端：{err}");
            return result;
        }
    };
    let response = match client.get(&url).bearer_auth(key).header("Accept", "application/json").send().await {
        Ok(response) => response,
        Err(err) => {
            result.elapsed_ms = started.elapsed().as_millis() as u64;
            result.status = if err.is_timeout() { "timeout".into() } else { "unreachable".into() };
            result.detail = if err.is_timeout() {
                format!("连接 {label}超时（{} 秒），未完成 /models 检查。", timeout_secs.clamp(1, 25))
            } else {
                format!("无法连接到 {url}：{}", clean_text(&err.without_url().to_string(), 160))
            };
            return result;
        }
    };
    result.elapsed_ms = started.elapsed().as_millis() as u64;
    let status_code = response.status();
    if !status_code.is_success() {
        result.status = if status_code.as_u16() == 401 || status_code.as_u16() == 403 {
            "unauthorized".into()
        } else {
            "http_error".into()
        };
        result.detail = format!("服务返回 HTTP {}；请检查服务地址、密钥权限以及兼容协议。", status_code.as_u16());
        return result;
    }
    let body: Value = match response.json().await {
        Ok(value) => value,
        Err(_) => {
            result.status = "invalid_response".into();
            result.detail = "服务返回 200，但不是可解析的 JSON 模型列表；可能不是 OpenAI 兼容接口。".into();
            return result;
        }
    };
    let list = body.get("data").and_then(Value::as_array).or_else(|| body.get("models").and_then(Value::as_array));
    let mut models = Vec::new();
    for item in list.into_iter().flatten() {
        let id = item.get("id").and_then(Value::as_str).or_else(|| item.get("name").and_then(Value::as_str));
        if let Some(id) = id {
            let id = clean_text(id, 120);
            if !id.is_empty() && !models.contains(&id) {
                models.push(id);
                if models.len() >= 12 {
                    break;
                }
            }
        }
    }
    result.ok = true;
    result.status = "connected".into();
    let prefix = if enabled { "" } else { "当前未启用；" };
    let model_note = if configured_model.trim().is_empty() {
        "尚未填写模型名。".to_string()
    } else if !models.is_empty() && models.iter().any(|m| m.contains(configured_model.trim()) || configured_model.trim().contains(m.as_str())) {
        format!("列表中找到与「{}」相近的模型。", clean_text(configured_model, 80))
    } else if models.is_empty() {
        format!("已填写模型「{}」，但服务未返回可解析的模型列表。", clean_text(configured_model, 80))
    } else {
        format!("已填写模型「{}」，但返回的前 12 个模型名中没有完全相同项，请确认模型 ID。", clean_text(configured_model, 80))
    };
    result.models = models;
    result.detail = format!("{prefix}已连接并验证鉴权；{model_note} 本测试只检查 /models，不发起生图或视频生成计费请求。");
    result
}

/// Test a draft image model config (used by the channel editor and the
/// legacy capability endpoint). Never generates media or bills a request.
pub(super) async fn test_image_config_draft(cfg: &ImageModelConfig) -> ModelTestResult {
    if cfg.protocol != ImageProtocol::OpenAiImages {
        return providers::offline_config_check(
            "生图模型",
            providers::image_protocol_label(cfg.protocol),
            cfg.enabled,
            &cfg.base_url,
            &cfg.model,
            &cfg.api_key_env,
        );
    }
    test_openai_compatible_models("图像生成模型", &cfg.base_url, &cfg.model, &cfg.api_key_env, cfg.timeout_secs.min(25), cfg.enabled).await
}

/// Test a draft video model config. Never submits a paid video task.
pub(super) async fn test_video_config_draft(cfg: &VideoModelConfig) -> ModelTestResult {
    if cfg.protocol != VideoProtocol::OpenAiVideos {
        return providers::offline_config_check(
            "视频模型",
            providers::video_protocol_label(cfg.protocol),
            cfg.enabled,
            &cfg.base_url,
            &cfg.model,
            &cfg.api_key_env,
        );
    }
    test_openai_compatible_models("视频生成模型", &cfg.base_url, &cfg.model, &cfg.api_key_env, cfg.timeout_secs.min(25), cfg.enabled).await
}

#[derive(Debug)]
struct McpDiscovery {
    protocol_version: String,
    tools: Vec<DiscoveredMcpTool>,
    prompts: Vec<DiscoveredMcpPrompt>,
}

#[derive(Debug)]
struct McpDiscoveryError {
    status: &'static str,
    detail: String,
}

fn mcp_error(status: &'static str, detail: impl Into<String>) -> McpDiscoveryError {
    McpDiscoveryError { status, detail: detail.into() }
}

#[cfg(windows)]
fn windows_arg(arg: &str) -> String {
    if arg.is_empty() {
        return "\"\"".into();
    }
    if arg.chars().any(|c| c.is_whitespace() || matches!(c, '"' | '&' | '|' | '<' | '>' | '^' | '(' | ')' | '%' | '!')) {
        format!("\"{}\"", arg.replace('"', "\\\""))
    } else {
        arg.to_string()
    }
}

#[cfg(windows)]
fn resolve_windows_command(command: &str) -> String {
    let command = command.trim();
    if command.contains('\\') || command.contains('/') {
        return command.to_string();
    }
    // `npx` / `npm` are .cmd shims on Windows. CreateProcess cannot launch a
    // batch shim directly, so resolve the real shim first and let cmd.exe run
    // that quoted path (which also keeps paths with spaces as single argv).
    if let Ok(output) = std::process::Command::new("where.exe").arg(command).output() {
        let candidates: Vec<String> = String::from_utf8_lossy(&output.stdout)
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(str::to_string)
            .collect();
        for ext in [".exe", ".cmd", ".bat", ".com"] {
            if let Some(found) = candidates.iter().find(|candidate| candidate.to_ascii_lowercase().ends_with(ext)) {
                return found.clone();
            }
        }
    }
    command.to_string()
}

#[cfg(windows)]
fn windows_raw_command(command: &str, args: &[String]) -> String {
    let resolved = resolve_windows_command(command).replace('"', "\\\"");
    let mut line = format!("\"{resolved}\"");
    for arg in args {
        line.push(' ');
        line.push_str(&windows_arg(arg));
    }
    line
}

fn mcp_command(tool: &McpToolConfig) -> tokio::process::Command {
    #[cfg(windows)]
    {
        // cmd /S /C "..." with one outer quote around a quoted executable is
        // the form batch shims accept, including arguments containing spaces.
        let mut command = tokio::process::Command::new("cmd.exe");
        let inner = windows_raw_command(&tool.command, &tool.args);
        command.raw_arg(format!("/D /S /C \"{inner}\""));
        command.creation_flags(0x08000000);
        command
    }
    #[cfg(not(windows))]
    {
        let mut command = tokio::process::Command::new(&tool.command);
        command.args(&tool.args);
        command
    }
}

async fn send_mcp(stdin: &mut tokio::process::ChildStdin, value: &Value) -> std::result::Result<(), McpDiscoveryError> {
    use tokio::io::AsyncWriteExt;
    let mut line = serde_json::to_string(value).map_err(|err| mcp_error("protocol_error", format!("无法序列化 MCP 请求：{err}")))?;
    line.push('\n');
    stdin.write_all(line.as_bytes()).await.map_err(|err| mcp_error("protocol_error", format!("写入 MCP 标准输入失败：{err}")))?;
    stdin.flush().await.map_err(|err| mcp_error("protocol_error", format!("刷新 MCP 标准输入失败：{err}")))?;
    std::result::Result::Ok(())
}

async fn read_mcp_reply(
    lines: &mut tokio::io::Lines<tokio::io::BufReader<tokio::process::ChildStdout>>,
    stdin: &mut tokio::process::ChildStdin,
    wanted_id: u64,
) -> std::result::Result<Value, McpDiscoveryError> {
    use tokio::io::AsyncBufReadExt;
    let mut ignored = 0usize;
    loop {
        let Some(line) = lines.next_line().await.map_err(|err| mcp_error("protocol_error", format!("读取 MCP 输出失败：{err}")))? else {
            return Err(mcp_error("protocol_error", "工具在返回响应前退出了；请检查启动命令、依赖与运行日志。"));
        };
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let Ok(message) = serde_json::from_str::<Value>(line) else {
            ignored += 1;
            if ignored > 30 {
                return Err(mcp_error("protocol_error", "工具连续输出非 JSON-RPC 文本；它可能不是 stdio MCP 服务。"));
            }
            continue;
        };
        if message.get("id").and_then(Value::as_u64) == Some(wanted_id) {
            return Ok(message);
        }
        // Some servers ask the client for roots/sampling. Reply method-not-found
        // so a polite server can continue without us pretending to support it.
        if let (Some(id), Some(_method)) = (message.get("id").cloned(), message.get("method").and_then(Value::as_str)) {
            if message.get("result").is_none() && message.get("error").is_none() {
                let reply = json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "error": {"code": -32601, "message": "Method not supported by Xiaoya capability probe"}
                });
                send_mcp(stdin, &reply).await?;
            }
        }
    }
}

async fn run_mcp_discovery(tool: &McpToolConfig) -> std::result::Result<McpDiscovery, McpDiscoveryError> {
    use tokio::io::{AsyncBufReadExt, BufReader};
    use std::process::Stdio;
    let mut command = mcp_command(tool);
    command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).kill_on_drop(true);
    let mut child = command.spawn().map_err(|err| mcp_error("spawn_failed", format!("无法启动 `{}`：{err}", tool.command)))?;
    let mut stdin = child.stdin.take().ok_or_else(|| mcp_error("spawn_failed", "无法打开工具的标准输入。"))?;
    let stdout = child.stdout.take().ok_or_else(|| mcp_error("spawn_failed", "无法打开工具的标准输出。"))?;
    let mut lines = BufReader::new(stdout).lines();
    let outcome = async {
        send_mcp(&mut stdin, &json!({
            "jsonrpc": "2.0", "id": 1, "method": "initialize",
            "params": {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "xiaoya-capabilities", "version": env!("CARGO_PKG_VERSION")}}
        })).await?;
        let init = read_mcp_reply(&mut lines, &mut stdin, 1).await?;
        if let Some(error) = init.get("error") {
            return Err(mcp_error("rpc_error", format!("MCP initialize 失败：{}", clean_text(error.get("message").and_then(Value::as_str).unwrap_or("未知错误"), 180))));
        }
        let init_result = init.get("result").cloned().ok_or_else(|| mcp_error("protocol_error", "MCP initialize 响应缺少 result。"))?;
        let protocol_version = init_result.get("protocolVersion").and_then(Value::as_str).unwrap_or("").to_string();
        let has_prompts = init_result.get("capabilities").and_then(|c| c.get("prompts")).is_some();
        send_mcp(&mut stdin, &json!({"jsonrpc": "2.0", "method": "notifications/initialized"})).await?;
        send_mcp(&mut stdin, &json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": {}})).await?;
        let tools_reply = read_mcp_reply(&mut lines, &mut stdin, 2).await?;
        if let Some(error) = tools_reply.get("error") {
            return Err(mcp_error("rpc_error", format!("tools/list 失败：{}", clean_text(error.get("message").and_then(Value::as_str).unwrap_or("未知错误"), 180))));
        }
        let mut tools = Vec::new();
        for item in tools_reply.pointer("/result/tools").and_then(Value::as_array).into_iter().flatten() {
            let Some(name) = item.get("name").and_then(Value::as_str) else { continue };
            let description = item.get("description").and_then(Value::as_str).map(|s| clean_text(s, 160)).unwrap_or_default();
            tools.push(DiscoveredMcpTool { name: clean_text(name, 100), description });
            if tools.len() >= 60 { break; }
        }
        let mut prompts = Vec::new();
        if has_prompts {
            send_mcp(&mut stdin, &json!({"jsonrpc": "2.0", "id": 3, "method": "prompts/list", "params": {}})).await?;
            let prompts_reply = read_mcp_reply(&mut lines, &mut stdin, 3).await?;
            if prompts_reply.get("error").is_none() {
                for item in prompts_reply.pointer("/result/prompts").and_then(Value::as_array).into_iter().flatten() {
                    let Some(name) = item.get("name").and_then(Value::as_str) else { continue };
                    let description = item.get("description").and_then(Value::as_str).map(|s| clean_text(s, 160)).unwrap_or_default();
                    prompts.push(DiscoveredMcpPrompt { name: clean_text(name, 100), description });
                    if prompts.len() >= 30 { break; }
                }
            }
        }
        std::result::Result::Ok(McpDiscovery { protocol_version, tools, prompts })
    }.await;
    let _ = child.start_kill();
    let _ = child.wait().await;
    outcome
}

async fn discover_mcp_tools(tool: &McpToolConfig) -> McpTestResult {
    let started = Instant::now();
    let secs = tool.timeout_secs.clamp(5, 60);
    let outcome = tokio::time::timeout(Duration::from_secs(secs), run_mcp_discovery(tool)).await;
    let elapsed_ms = started.elapsed().as_millis() as u64;
    match outcome {
        Ok(Ok(found)) => McpTestResult {
            ok: true,
            status: "connected".into(),
            detail: format!("已连接并完成 initialize；发现 {} 个工具、{} 个提示模板。这里只发现能力，不执行任何工具。", found.tools.len(), found.prompts.len()),
            tools: found.tools,
            prompts: found.prompts,
            protocol_version: found.protocol_version,
            elapsed_ms,
        },
        Ok(Err(err)) => McpTestResult { ok: false, status: err.status.into(), detail: err.detail, tools: vec![], prompts: vec![], protocol_version: String::new(), elapsed_ms },
        Err(_) => McpTestResult {
            ok: false,
            status: "timeout".into(),
            detail: format!("{secs} 秒内未完成 initialize / tools/list；已终止工具子进程。请检查命令是否需要首次安装依赖，或是否需要网络。"),
            tools: vec![], prompts: vec![], protocol_version: String::new(), elapsed_ms,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_config_validation_and_env_names() {
        assert!(valid_http_url("https://api.openai.com/v1"));
        assert!(valid_http_url("http://127.0.0.1:8188/v1"));
        assert!(!valid_http_url("ftp://example.com"));
        assert!(!valid_http_url("file:///C:/secret"));
        assert!(valid_env_name("OPENAI_API_KEY"));
        assert!(!valid_env_name("sk-live-secret"));
        assert!(!valid_env_name("1BAD"));
        assert!(valid_size("1024x1024"));
        assert!(!valid_size("1024"));
        let mut image = ImageModelConfig::default();
        image.enabled = true;
        assert!(validate_image_config(&image).is_err(), "enabled without a model must fail");
        image.model = "example-image-model".into();
        assert!(validate_image_config(&image).is_ok());
        let mut video = VideoModelConfig::default();
        video.enabled = true;
        video.model = "example-video-model".into();
        assert!(validate_video_config(&video).is_ok());
        video.seconds = 0;
        assert!(validate_video_config(&video).is_err());
    }

    #[test]
    fn image_and_video_patches_preserve_credentials_as_env_names_only() {
        let mut image = ImageModelConfig::default();
        apply_image_patch(&mut image, &ImageModelPatch {
            enabled: Some(true),
            model: Some(" demo-image ".into()),
            api_key_env: Some("MY_IMAGE_KEY".into()),
            size: Some("768X1280".into()),
            ..Default::default()
        }).unwrap();
        assert_eq!(image.model, "demo-image");
        assert_eq!(image.api_key_env, "MY_IMAGE_KEY");
        assert_eq!(image.size, "768x1280");
        assert!(apply_image_patch(&mut image, &ImageModelPatch { api_key_env: Some("sk-pasted-secret".into()), ..Default::default() }).is_err());
        let mut video = VideoModelConfig::default();
        apply_video_patch(&mut video, &VideoModelPatch { enabled: Some(true), model: Some(" demo-video ".into()), seconds: Some(8), ..Default::default() }).unwrap();
        assert_eq!(video.seconds, 8);
        assert_eq!(video.model, "demo-video");
    }

    #[test]
    fn mcp_tool_patch_adds_updates_validates_and_rejects_bad_commands() {
        let mut tools = Vec::new();
        assert!(apply_mcp_patch(&mut tools, &McpToolPatch { name: Some("空命令".into()), ..Default::default() }).is_err());
        let added = apply_mcp_patch(&mut tools, &McpToolPatch {
            name: Some("文件系统".into()), description: Some("只读查看允许目录".into()),
            command: Some("npx".into()), args: Some(vec!["-y".into(), "@modelcontextprotocol/server-filesystem".into(), "C:\\demo".into()]),
            ..Default::default()
        }).unwrap();
        assert!(added.id.starts_with("mcp-"));
        assert_eq!(tools.len(), 1);
        let updated = apply_mcp_patch(&mut tools, &McpToolPatch { id: Some(added.id.clone()), enabled: Some(false), name: Some("文件工具".into()), ..Default::default() }).unwrap();
        assert!(!updated.enabled);
        assert_eq!(updated.command, "npx");
        assert!(apply_mcp_patch(&mut tools, &McpToolPatch { id: Some(added.id.clone()), args: Some(vec!["bad\narg".into()]), ..Default::default() }).is_err());
        assert!(apply_mcp_patch(&mut tools, &McpToolPatch { id: Some("missing".into()), name: Some("x".into()), ..Default::default() }).is_err());
        assert_eq!(mcp_view(&updated).name, "文件工具");
    }
}

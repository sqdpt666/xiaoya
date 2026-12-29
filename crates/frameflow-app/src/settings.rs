use super::*;
use crate::types::*;
use base64::Engine;
use frameflow_adapters::process::find_executable;
use frameflow_core::config::{AiConfig, CliToolConfig, TtsConfig, VideoConfig};

impl StudioService {
    pub fn settings_view(&self) -> SettingsView {
        let cfg = self.cfg();
        let system_voices = installed_voices(false);
        let (ai_ready, ai_detail) = ai_candidates_readiness(&cfg);
        let (tts_ready, tts_detail) = if cfg.tts.provider == TtsProviderKind::Jianying {
            jianying_tts_readiness(cfg.jianying.enabled, cfg.jianying.allow_write_tools)
        } else if matches!(cfg.tts.provider, TtsProviderKind::OpenAi | TtsProviderKind::Volc)
            && cfg.channels.items.iter().any(|channel| channel.speech.is_some())
        {
            tts_candidates_readiness(&cfg, &system_voices)
        } else {
            tts_readiness(&cfg.tts, &system_voices)
        };
        let engine_warning = discover_engine(&cfg.video).err().map(|err| err.to_string());
        SettingsView {
            config_path: self.config_path.to_string_lossy().to_string(),
            ai: AiSettingsView {
                provider: cfg.ai.provider,
                base_url: public_url(&cfg.ai.base_url),
                model: cfg.ai.model.clone(),
                api_key_env: public_env(&cfg.ai.api_key_env),
                key_present: env_present(&cfg.ai.api_key_env),
                timeout_secs: cfg.ai.timeout_secs,
                temperature: cfg.ai.temperature,
                reasoning_effort: cfg.ai.reasoning_effort.clone(),
                context_tokens: cfg.ai.context_tokens,
                max_output_tokens: cfg.ai.max_output_tokens,
                send_temperature: cfg.ai.send_temperature,
                extra_instructions: cfg.ai.extra_instructions.clone(),
                cli: cli_settings_view(&cfg.ai.cli),
            },
            tts: TtsSettingsView {
                provider: cfg.tts.provider,
                voice: cfg.tts.voice.clone(),
                system_voices,
                model: cfg.tts.model.clone(),
                base_url: public_url(&cfg.tts.base_url),
                api_key_env: public_env(&cfg.tts.api_key_env),
                key_present: if cfg.tts.provider == TtsProviderKind::Volc {
                    frameflow_adapters::volc_tts::load_credentials(&cfg.tts.api_key_env).is_some()
                } else {
                    env_present(&cfg.tts.api_key_env)
                },
                volc_defaults: {
                    let (resource_id, speaker) = frameflow_adapters::volc_tts::suggested_defaults();
                    VolcDefaultsView {
                        legacy_available: frameflow_adapters::volc_tts::legacy_config_present(),
                        resource_id,
                        speaker,
                    }
                },
                timeout_secs: cfg.tts.timeout_secs,
                rate: cfg.tts.rate,
                trailing_silence_ms: cfg.tts.trailing_silence_ms,
                min_scene_secs: cfg.tts.min_scene_secs,
                partner_voice: cfg.tts.partner_voice.clone(),
                cli: cli_settings_view(&cfg.tts.cli),
            },
            video: VideoSettingsView {
                ffmpeg_path: cfg.video.ffmpeg_path.clone(),
                ffprobe_path: cfg.video.ffprobe_path.clone(),
                font_bold: cfg
                    .video
                    .font_bold
                    .as_ref()
                    .map(|path| path.to_string_lossy().to_string()),
                font_regular: cfg
                    .video
                    .font_regular
                    .as_ref()
                    .map(|path| path.to_string_lossy().to_string()),
            },
            integrations: IntegrationsSettingsView {
                douyin_enabled: cfg.publishers.douyin.enabled,
                jianying_enabled: cfg.jianying.enabled,
                jianying_allow_write_tools: cfg.jianying.allow_write_tools,
                external_bridge_enabled: cfg.publishers.external.enabled,
                external_bridge_accounts: cfg.publishers.external.accounts.len(),
                interest_card_enabled: cfg.publishers.interest_card.enabled,
                tikhub_enabled: cfg.tikhub.enabled,
                research_source: cfg.research.source,
                research_rss_url: cfg.research.rss_url.clone(),
            },
            ai_ready,
            ai_detail,
            tts_ready,
            tts_detail,
            remote_publish_allowed: cfg.policy.allow_remote_publish,
            engine_warning,
        }
    }

    fn apply_ai_patch(ai: &mut AiConfig, patch: &AiSettingsPatch) -> Result<()> {
        if let Some(provider) = patch.provider {
            ai.provider = provider;
        }
        if let Some(value) = &patch.base_url {
            ai.base_url = value.trim().to_string();
        }
        if let Some(value) = &patch.model {
            ai.model = value.trim().to_string();
        }
        if let Some(value) = &patch.api_key_env {
            ai.api_key_env = value.trim().to_string();
        }
        if let Some(value) = patch.timeout_secs {
            ai.timeout_secs = value;
        }
        if let Some(value) = patch.temperature {
            ai.temperature = value;
        }
        if let Some(value) = &patch.reasoning_effort {
            let normalized = value.trim().to_ascii_lowercase();
            if normalized.is_empty() {
                ai.reasoning_effort = None;
            } else if matches!(
                normalized.as_str(),
                "none" | "minimal" | "low" | "medium" | "high"
            ) {
                ai.reasoning_effort = Some(normalized);
            } else {
                return Err(FrameError::Validation(
                    "思考强度只能是跟随模型、none、minimal、low、medium 或 high。".into(),
                ));
            }
        }
        if let Some(value) = patch.send_temperature {
            ai.send_temperature = value;
        }
        if let Some(value) = patch.context_tokens {
            if value == 0 {
                ai.context_tokens = None;
            } else if (1024..=10_000_000).contains(&value) {
                ai.context_tokens = Some(value);
            } else {
                return Err(FrameError::Validation(
                    "大模型上下文窗口应在 1024–10000000 token 之间（留空表示跟随模型）。".into(),
                ));
            }
        }
        if let Some(value) = patch.max_output_tokens {
            if value == 0 {
                ai.max_output_tokens = None;
            } else if (1..=1_000_000).contains(&value) {
                ai.max_output_tokens = Some(value);
            } else {
                return Err(FrameError::Validation(
                    "大模型最大输出 token 应在 1–1000000 之间（留空表示不指定）。".into(),
                ));
            }
        }
        if let (Some(context), Some(output)) = (ai.context_tokens, ai.max_output_tokens) {
            if output >= context {
                return Err(FrameError::Validation(
                    "最大输出 token 必须小于上下文窗口，否则没有给输入留出空间。".into(),
                ));
            }
        }
        if let Some(value) = &patch.extra_instructions {
            ai.extra_instructions = value.trim().to_string();
        }
        if let Some(cli) = &patch.cli {
            apply_cli_patch(&mut ai.cli, cli)?;
        }
        if patch.base_url.is_some() || ai.provider == AiProviderKind::OpenAi {
            validate_http_url(&ai.base_url, "AI base_url")?;
        }
        if ai.provider == AiProviderKind::OpenAi && ai.model.trim().is_empty() {
            return Err(FrameError::Validation("AI 模型名称不能为空。".into()));
        }
        if patch.api_key_env.is_some() || ai.provider == AiProviderKind::OpenAi {
            validate_env_name(&ai.api_key_env, "AI api_key_env")?;
        }
        if ai.provider == AiProviderKind::Cli
            && ai
                .cli
                .command
                .as_deref()
                .map(str::trim)
                .unwrap_or("")
                .is_empty()
        {
            return Err(FrameError::Validation(
                "本地 Agent CLI 模式需要填写 cli.command，例如 claude 或 codex。".into(),
            ));
        }
        validate_timeout(ai.timeout_secs)?;
        if !(0.0..=2.0).contains(&ai.temperature) {
            return Err(FrameError::Validation(
                "AI temperature 应在 0–2 之间。".into(),
            ));
        }
        Ok(())
    }

    fn apply_tts_patch(tts: &mut TtsConfig, patch: &TtsSettingsPatch) -> Result<()> {
        let previous = tts.provider;
        if let Some(provider) = patch.provider {
            if tts.provider != provider {
                tts.voice = None;
                if provider == TtsProviderKind::Volc {
                    let (resource, speaker) = frameflow_adapters::volc_tts::suggested_defaults();
                    tts.model = resource;
                    tts.voice = Some(speaker);
                    tts.api_key_env = frameflow_adapters::volc_tts::DEFAULT_API_ENV.into();
                    tts.base_url = String::new();
                    tts.rate = 0;
                } else if provider == TtsProviderKind::Jianying {
                    tts.voice = Some("自动选择".into());
                } else {
                    if previous == TtsProviderKind::Volc {
                        if provider == TtsProviderKind::OpenAi {
                            tts.model = "tts-1".into();
                            tts.api_key_env = "OPENAI_API_KEY".into();
                            tts.base_url = "https://api.openai.com/v1".into();
                            tts.rate = 0;
                        } else if tts.base_url.trim().is_empty() {
                            tts.base_url = "https://api.openai.com/v1".into();
                        }
                    }
                }
            }
            tts.provider = provider;
        }
        if let Some(value) = &patch.voice {
            let trimmed = value.trim();
            tts.voice = if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            };
        }
        if let Some(value) = &patch.model {
            tts.model = value.trim().to_string();
        }
        if let Some(value) = &patch.base_url {
            tts.base_url = value.trim().to_string();
        }
        if let Some(value) = &patch.api_key_env {
            tts.api_key_env = value.trim().to_string();
        }
        if let Some(value) = patch.timeout_secs {
            tts.timeout_secs = value;
        }
        if let Some(value) = patch.rate {
            tts.rate = value;
        }
        if let Some(value) = patch.trailing_silence_ms {
            tts.trailing_silence_ms = value;
        }
        if let Some(value) = patch.min_scene_secs {
            tts.min_scene_secs = value;
        }
        if let Some(value) = patch.partner_voice.as_deref() {
            let value = value.trim().to_string();
            if value.chars().count() > 120 || value.chars().any(char::is_control) {
                return Err(FrameError::Validation(
                    "提问角色音色应为不超过 120 个字符的音色名称。".into(),
                ));
            }
            tts.partner_voice = if value.is_empty() { None } else { Some(value) };
        }
        if let Some(cli) = &patch.cli {
            apply_cli_patch(&mut tts.cli, cli)?;
        }
        if tts.provider == TtsProviderKind::Volc {
            if !(-5..=10).contains(&tts.rate) {
                return Err(FrameError::Validation(
                    "豆包语音语速应在 -5 到 10 之间（对应 −50% 到 +100%）。".into(),
                ));
            }
        } else if !(-10..=10).contains(&tts.rate) {
            return Err(FrameError::Validation(
                "配音语速 rate 应在 -10 到 10 之间。".into(),
            ));
        }
        if !(0.5..=30.0).contains(&tts.min_scene_secs) {
            return Err(FrameError::Validation(
                "单幕最短时长 min_scene_secs 应在 0.5–30 秒之间。".into(),
            ));
        }
        if tts.trailing_silence_ms > 5000 {
            return Err(FrameError::Validation(
                "末尾留白 trailing_silence_ms 不能超过 5000 毫秒。".into(),
            ));
        }
        if tts.provider == TtsProviderKind::Unset {
            return Err(FrameError::Validation("请选择配音提供方。".into()));
        }
        if patch.base_url.is_some() || tts.provider == TtsProviderKind::OpenAi {
            validate_http_url(&tts.base_url, "TTS base_url")?;
        }
        if tts.provider == TtsProviderKind::Volc {
            if tts.model.trim().is_empty() {
                return Err(FrameError::Validation(
                    "豆包语音资源 ID 不能为空（例如 seed-tts-3.0）。".into(),
                ));
            }
            if !tts
                .model
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
            {
                return Err(FrameError::Validation(
                    "豆包语音资源 ID 含有无效字符。".into(),
                ));
            }
            if tts.voice.as_deref().map(str::trim).unwrap_or("").is_empty() {
                return Err(FrameError::Validation("请选择或填写豆包音色 ID。".into()));
            }
            if !tts.base_url.trim().is_empty() {
                validate_http_url(&tts.base_url, "豆包语音 gateway")?;
            }
        }
        if patch.api_key_env.is_some() || tts.provider == TtsProviderKind::Volc {
            validate_env_name(&tts.api_key_env, "TTS api_key_env")?;
        }
        if tts.provider == TtsProviderKind::OpenAi {
            if tts.model.trim().is_empty() {
                return Err(FrameError::Validation("TTS 模型名称不能为空。".into()));
            }
            if tts.voice.as_deref().map(str::trim).unwrap_or("").is_empty() {
                return Err(FrameError::Validation(
                    "OpenAI 兼容 TTS 需要填写 voice（例如 alloy / nova）。".into(),
                ));
            }
        }
        if patch.api_key_env.is_some() || tts.provider == TtsProviderKind::OpenAi {
            validate_env_name(&tts.api_key_env, "TTS api_key_env")?;
        }
        if tts.provider == TtsProviderKind::Cli
            && tts
                .cli
                .command
                .as_deref()
                .map(str::trim)
                .unwrap_or("")
                .is_empty()
        {
            return Err(FrameError::Validation(
                "本地命令配音需要填写 tts.cli.command。".into(),
            ));
        }
        if tts.provider == TtsProviderKind::Cli
            && !tts.cli.args.iter().any(|arg| arg.contains("{out}"))
        {
            return Err(FrameError::Validation(
                "本地配音参数必须包含 {out} 输出占位符。".into(),
            ));
        }
        validate_timeout(tts.timeout_secs)
    }

    /// Apply a partial settings update live and persist it to config.toml.
    /// Secrets are never accepted as values here — only the env var name.
    pub fn update_settings(&self, patch: &SettingsPatch) -> Result<SettingsView> {
        self.save_patch(patch, None)?;
        Ok(self.settings_view())
    }

    /// Test the *current draft* script-model settings without saving them:
    /// one tiny chat completion, then (if that works) one tiny tool-calling
    /// probe for AI strategy mode. Invalid drafts come back as
    /// `invalid_config` with a readable reason instead of an error.
    pub async fn probe_ai_settings(
        &self,
        request: &AiProbeRequest,
    ) -> frameflow_adapters::ai::AiProbeResult {
        let mut candidate = self.cfg();
        let provider = request.provider.unwrap_or(candidate.ai.provider);
        candidate.ai.provider = provider;
        if provider != AiProviderKind::OpenAi {
            // Builtin/CLI: no external call; explain why AI strategy needs an
            // OpenAI-compatible model. Do not run unrelated CLI validation.
            return probe_ai_config(&candidate.ai).await;
        }
        let patch = AiSettingsPatch {
            provider: Some(provider),
            base_url: request.base_url.clone(),
            model: request.model.clone(),
            api_key_env: request.api_key_env.clone(),
            timeout_secs: request.timeout_secs,
            temperature: request.temperature,
            reasoning_effort: request.reasoning_effort.clone(),
            context_tokens: None,
            max_output_tokens: None,
            send_temperature: request.send_temperature,
            extra_instructions: None,
            cli: None,
        };
        if let Err(err) = Self::apply_ai_patch(&mut candidate.ai, &patch) {
            return probe_invalid(err.to_string(), &candidate.ai);
        }
        probe_ai_config(&candidate.ai).await
    }

    /// Serialize read-modify-write. Repairs based on a stale snapshot must
    /// never undo settings saved while the diagnostic was running.
    fn save_patch(&self, patch: &SettingsPatch, expected: Option<&AppConfig>) -> Result<()> {
        let mut live = self.live.write().unwrap_or_else(|err| err.into_inner());
        let mut candidate = live.0.clone();
        if let Some(expected) = expected {
            if stable_json_hash(expected)? != stable_json_hash(&candidate)? {
                return Err(FrameError::Conflict(
                    "设置已更改，请重新诊断后再修复。".into(),
                ));
            }
        }
        let mut engine = live.1.clone();
        if let Some(ai) = &patch.ai {
            Self::apply_ai_patch(&mut candidate.ai, ai)?;
        }
        if let Some(tts) = &patch.tts {
            // Switching from a local voice mode back to channel mode restores
            // the primary speech channel's model/voice instead of asking for
            // legacy per-field input.
            if let Some(provider) = tts.provider {
                let to_channel = matches!(
                    provider,
                    TtsProviderKind::OpenAi | TtsProviderKind::Volc
                ) && !matches!(
                    candidate.tts.provider,
                    TtsProviderKind::OpenAi | TtsProviderKind::Volc
                );
                if to_channel {
                    if let Some(restored) = candidate
                        .channels
                        .items
                        .iter()
                        .find(|channel| {
                            channel.enabled
                                && channel
                                    .speech
                                    .as_ref()
                                    .is_some_and(|speech| speech.enabled)
                        })
                        .and_then(|channel| channel.tts_config(&candidate.tts))
                        .filter(|restored| restored.provider == provider)
                    {
                        candidate.tts = restored;
                    }
                }
            }
            Self::apply_tts_patch(&mut candidate.tts, tts)?;
            if candidate.tts.provider == TtsProviderKind::Jianying {
                if let Some(voice) = candidate.tts.voice.as_deref() {
                    if voice.chars().count() > 80 || voice.chars().any(char::is_control) {
                        return Err(FrameError::Validation("剪映音色偏好应为不超过 80 个字符的普通文字，留空或填「自动选择」由剪映挑选。".into()));
                    }
                }
                if !patch.tts.as_ref().is_some_and(|t| t.voice.is_some()) {
                    candidate.tts.voice = Some("自动选择".into());
                }
            }
            if candidate.tts.provider == TtsProviderKind::System && candidate.tts.voice.is_some() {
                let (ok, message) = tts_readiness(&candidate.tts, &installed_voices(true));
                if !ok {
                    return Err(FrameError::Validation(message));
                }
            }
        }
        if let Some(video) = &patch.video {
            if let Some(value) = &video.ffmpeg_path {
                candidate.video.ffmpeg_path = non_empty(value);
                validate_binary(candidate.video.ffmpeg_path.as_deref(), "ffmpeg")?;
            }
            if let Some(value) = &video.ffprobe_path {
                candidate.video.ffprobe_path = non_empty(value);
                validate_binary(candidate.video.ffprobe_path.as_deref(), "ffprobe")?;
            }
            if video.ffmpeg_path.is_some() || video.ffprobe_path.is_some() {
                engine = discover_engine(&candidate.video)?;
            }
            if let Some(value) = &video.font_bold {
                candidate.video.font_bold = non_empty(value).map(PathBuf::from);
            }
            if let Some(value) = &video.font_regular {
                candidate.video.font_regular = non_empty(value).map(PathBuf::from);
            }
            if video.font_bold.is_some() || video.font_regular.is_some() {
                validate_fonts(&candidate.video)?;
            }
        }
        if let Some(integrations) = &patch.integrations {
            if let Some(enabled) = integrations.douyin_enabled {
                candidate.publishers.douyin.enabled = enabled;
            }
            if let Some(enabled) = integrations.jianying_enabled {
                candidate.jianying.enabled = enabled;
            }
            if let Some(enabled) = integrations.jianying_allow_write_tools {
                candidate.jianying.allow_write_tools = enabled;
            }
            if let Some(enabled) = integrations.external_bridge_enabled {
                candidate.publishers.external.enabled = enabled;
            }
            if let Some(enabled) = integrations.interest_card_enabled {
                candidate.publishers.interest_card.enabled = enabled;
            }
            if let Some(enabled) = integrations.tikhub_enabled {
                candidate.tikhub.enabled = enabled;
            }
            if let Some(source) = integrations.research_source {
                candidate.research.source = source;
            }
            if let Some(url) = &integrations.research_rss_url {
                candidate.research.rss_url = url.trim().to_string();
            }
        }
        if patch.ai.is_some() {
            candidate.sync_legacy_ai_into_channels();
        }
        if patch.tts.is_some() {
            candidate.sync_legacy_tts_into_channels();
        }
        crate::studio::channels::validate_channels(&candidate.channels)?;
        validate_config(&candidate)?;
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
            fs::copy(&self.config_path, &backup)?;
        }
        candidate.save(&self.config_path)?;
        *live = (candidate, engine);
        drop(live);
        self.store.audit(
            "settings.updated",
            "workspace",
            "config",
            json!({
                "ai": patch.ai.is_some(),
                "tts": patch.tts.is_some(),
                "video": patch.video.is_some(),
                "integrations": patch.integrations.is_some(),
            }),
        )?;
        Ok(())
    }

    pub(crate) fn douyin_client(&self) -> Result<DouyinClient> {
        DouyinClient::new(&self.cfg().publishers.douyin).map_err(|_| {
            FrameError::Capability("抖音官方 CLI 未启用或不可用，请检查安装和集成设置。".into())
        })
    }

    // Do not relay the adapter's JSON, logs or stderr. A login key is not a
    // display field, and the web client must never choose a local file to read.
    async fn login_qr_path(&self) -> Result<Option<PathBuf>> {
        let reply = self.douyin_client()?.begin_login().await.map_err(|_| {
            FrameError::External("抖音扫码登录未能启动，请检查官方 CLI 后重新获取二维码。".into())
        })?;
        let path = reply
            .pointer("/data/qr_image_path")
            .or_else(|| reply.get("qr_image_path"))
            .and_then(Value::as_str)
            .map(PathBuf::from)
            .filter(|path| {
                local_path(path)
                    && path
                        .extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("png"))
                    && path
                        .symlink_metadata()
                        .is_ok_and(|meta| meta.is_file() && meta.len() <= 1024 * 1024)
            });
        Ok(path)
    }

    pub async fn douyin_login_begin_local(&self) -> Result<Value> {
        let path = self.login_qr_path().await?;
        Ok(json!({"data": {"qr_image_path": path}}))
    }

    pub async fn douyin_login_begin(&self) -> Result<Value> {
        self.begin_douyin_login(false).await
    }

    pub async fn douyin_login_complete(&self) -> Result<Value> {
        let poll = self.douyin_client()?.poll_login().await.map_err(|_| {
            FrameError::External(
                "抖音登录尚未完成，请在 App 确认扫码；二维码过期时需重新获取。".into(),
            )
        })?;
        if !poll.authorized {
            return Err(FrameError::Conflict(
                "未确认有效的抖音登录态，请重新扫码。".into(),
            ));
        }
        Ok(json!({"data": {"logged_in": true}}))
    }

    pub fn tts_preview_path(&self) -> PathBuf {
        self.root.join("data/tmp/tts-preview.wav")
    }

    /// Generate one draft, keep its receipt for honest failure reporting, and
    /// only publish the preview WAV after decoding and checking non-silence.
    pub async fn preview_jianying_tts(
        &self,
        text: &str,
        voice: Option<&str>,
        request_write: bool,
    ) -> Result<Value> {
        if !request_write {
            return Err(FrameError::PermissionDenied(
                "本次试听需要调用剪映创建草稿和导出音频；请明确允许剪映写入。".into(),
            ));
        }
        let ready = {
            let (cfg, media) = self
                .live
                .read()
                .unwrap_or_else(|err| err.into_inner())
                .clone();
            if !cfg.jianying.enabled {
                return Err(FrameError::Capability(
                    "剪映连接已停用，请先在应用连接中开启。".into(),
                ));
            }
            if !cfg.jianying.allow_write_tools {
                return Err(FrameError::Capability(
                    "剪映配音需要创建草稿并导出音频，请先允许剪映配音写入。".into(),
                ));
            }
            if let Err(err) = media.ffmpeg_version() {
                return Err(FrameError::Capability(format!("剪映试听暂不可用：{err}")));
            }
            cfg
        };
        let text = text.trim();
        if text.is_empty() || text.chars().count() > 200 {
            return Err(FrameError::Validation("试听文案应为 1–200 个字符。".into()));
        }
        let _guard = self
            .preview_lock
            .try_lock()
            .map_err(|_| FrameError::Conflict("正在生成试听，请稍后再试。".into()))?;
        let cfg = ready;
        let raw = self.root.join("data/tmp/jianying-native-speech.audio");
        let voice = voice
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .map(str::to_string)
            .or_else(|| cfg.tts.voice.clone().filter(|v| v != "自动选择"));
        let receipt = frameflow_adapters::jianying_tts::synthesize_voice(
            &cfg.jianying,
            text,
            &raw,
            voice.as_deref(),
        )
        .await?;
        let saved = self.import_voice_wav(&raw, "剪映配音");
        let _ = fs::remove_file(&raw);
        let mut view = saved?;
        view["voice"] = json!(voice.unwrap_or_else(|| "剪映自动音色".into()));
        view["text"] = json!(text);
        view["task_id"] = receipt["task_id"].clone();
        view["project_id"] = receipt["project_id"].clone();
        view["message"] = receipt["message"].clone();
        view["provider"] = json!("jianying");
        Ok(view)
    }

    /// Use exactly the saved provider, without producing or modifying a project.
    pub async fn preview_tts(&self, text: Option<&str>) -> Result<Value> {
        let text = text
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .unwrap_or("你好，这是 FrameFlow 的配音试听。先给结论，再给依据。");
        if text.chars().count() > 200 {
            return Err(FrameError::Validation("试听文本不能超过 200 字。".into()));
        }
        let _guard = self
            .preview_lock
            .try_lock()
            .map_err(|_| FrameError::Conflict("正在生成试听，请稍后再试。".into()))?;
        let (cfg, media) = self
            .live
            .read()
            .unwrap_or_else(|err| err.into_inner())
            .clone();
        let tts = cfg.tts.clone();
        if tts.provider == TtsProviderKind::Jianying {
            return Err(FrameError::Capability(
                "剪映配音需要剪映客户端的会话与明确写入授权，请使用剪映配音试听入口。".into(),
            ));
        }
        if tts.provider == TtsProviderKind::Silence {
            return Err(FrameError::Validation(
                "静音测试不会产生人声，请切换配音提供方后试听。".into(),
            ));
        }
        let candidates = cfg.tts_candidates();
        if candidates.is_empty() {
            return Err(FrameError::Capability(
                "没有可用的配音渠道。请在「设置 → 模型渠道」启用一个语音合成能力，或改用系统语音。"
                    .into(),
            ));
        }
        let (ready, message) = if matches!(tts.provider, TtsProviderKind::OpenAi | TtsProviderKind::Volc)
            && cfg.channels.items.iter().any(|channel| channel.speech.is_some())
        {
            tts_candidates_readiness(&cfg, &[])
        } else {
            current_tts_readiness(&tts, true)
        };
        if !ready {
            return Err(FrameError::Capability(message));
        }
        // Never send a potentially paid request if we cannot decode the reply.
        media.ffmpeg_version().map_err(|_| {
            FrameError::Capability("试听需要 FFmpeg，请先在「诊断」中修复引擎。".into())
        })?;
        let tmp = self.root.join("data/tmp");
        fs::create_dir_all(&tmp)?;
        let work = tempfile::tempdir_in(&tmp)?;
        let raw = work.path().join("speech.wav");
        TtsService::from_candidates(&candidates)?
            .synthesize_to_file(text, &raw)
            .await
            .map_err(|_| {
                FrameError::External(
                    match tts.provider {
                        TtsProviderKind::OpenAi | TtsProviderKind::Volc => {
                            "语音合成失败：所有可用渠道均未成功，请检查地址、密钥权限、额度、模型与音色。"
                        }
                        TtsProviderKind::Cli => "本地配音命令失败，请在终端检查命令与输出文件。",
                        _ => "系统语音合成失败，请检查 Windows 语音包，或改用默认音色。",
                    }
                    .into(),
                )
            })?;
        let mut view = self.import_voice_wav(&raw, "配音试听")?;
        view["provider"] = json!(tts.provider);
        view["voice"] = json!(tts.voice);
        view["text"] = json!(text);
        Ok(view)
    }

    /// Decode, check for audible samples, and atomically replace only the
    /// synthesized preview. No source asset or existing project is modified.
    pub(crate) fn import_voice_wav(&self, raw: &Path, label: &str) -> Result<Value> {
        let media = self.media();
        let tmp = self.root.join("data/tmp");
        fs::create_dir_all(&tmp)?;
        let pcm = media.normalize_pcm(raw).map_err(|_| {
            FrameError::External(format!(
                "{label}音频解码失败，请检查提供方是否返回了有效音频。"
            ))
        })?;
        if pcm.len() < 8
            || !pcm
                .chunks_exact(2)
                .any(|b| i16::from_le_bytes([b[0], b[1]]).unsigned_abs() > 16)
        {
            return Err(FrameError::External(format!(
                "{label}没有产生可听的音频，不能作为配音。"
            )));
        }
        let wav = tmp.join(format!(
            "voice-preview-{}.wav",
            uuid::Uuid::new_v4().simple()
        ));
        media.write_wav(&wav, &pcm)?;
        fs::rename(&wav, self.tts_preview_path())?;
        let seconds = pcm.len() as f64 / f64::from(PCM_SAMPLE_RATE * PCM_BYTES_PER_FRAME);
        Ok(json!({
            "audio_url": "/api/settings/tts/preview.wav",
            "seconds": (seconds * 10.0).round() / 10.0,
            "seconds_text": format!("{seconds:.1} 秒"),
        }))
    }

    pub async fn doctor(&self, deep: bool) -> DoctorReport {
        let cfg = self.cfg();
        let mut checks = Vec::new();
        let result = discover_engine(&cfg.video);
        let (status, detail) = match result {
            Ok(engine) => {
                // A user may just have installed FFmpeg. Keep rediscovery live
                // but never overwrite an engine from a newer settings update.
                let mut live = self.live.write().unwrap_or_else(|err| err.into_inner());
                if live.0.video.ffmpeg_path == cfg.video.ffmpeg_path
                    && live.0.video.ffprobe_path == cfg.video.ffprobe_path
                {
                    live.1 = engine;
                }
                ("ready", "已分别运行 FFmpeg 与 FFprobe 并验证版本。".into())
            }
            Err(err) => ("error", err.to_string()),
        };
        checks.push(check("ffmpeg", "FFmpeg / FFprobe", status, detail));
        checks.push(match validate_fonts(&cfg.video) {
            Ok(()) => check(
                "fonts",
                "中文字体",
                "ready",
                "渲染器已成功加载字体和中文字形。".into(),
            ),
            Err(err) => check("fonts", "中文字体", "error", err.to_string()),
        });
        let (ready, detail) = ai_readiness(&cfg.ai);
        let status = if !ready {
            "error"
        } else if cfg.ai.provider == AiProviderKind::Builtin {
            "warning"
        } else {
            "ready"
        };
        checks.push(check("ai", "AI 脚本提供方", status, detail));
        let (ready, detail) = if cfg.tts.provider == TtsProviderKind::Jianying {
            jianying_tts_readiness(cfg.jianying.enabled, cfg.jianying.allow_write_tools)
        } else {
            current_tts_readiness(&cfg.tts, deep)
        };
        let status = if !ready {
            "error"
        } else if matches!(
            cfg.tts.provider,
            TtsProviderKind::Silence | TtsProviderKind::Jianying
        ) {
            "warning"
        } else {
            "ready"
        };
        checks.push(check("tts", "配音提供方", status, detail));
        let (status, detail) = douyin_status(&cfg).await;
        checks.push(check("douyin", "抖音开放 CLI", status, detail.into()));
        let (status, detail) = jianying_status(&cfg, deep).await;
        checks.push(check("jianying", "剪映 MCP", status, detail));
        let writable =
            self.config_path.is_file() && tempfile::tempfile_in(self.root.join("data/tmp")).is_ok();
        checks.push(if writable {
            check(
                "workspace",
                "本地工作区",
                "ready",
                format!(
                    "工作区 {} · 临时目录可写 · HTTP/MCP 远程发布{}。",
                    self.root.display(),
                    if cfg.policy.allow_remote_publish {
                        "允许"
                    } else {
                        "禁止"
                    }
                ),
            )
        } else {
            check(
                "workspace",
                "本地工作区",
                "error",
                "请检查配置文件和工作区临时目录的写权限。".into(),
            )
        });
        DoctorReport {
            ready: !checks
                .iter()
                .any(|c| matches!(c.status.as_str(), "error" | "auth_required")),
            generated_at: now_rfc3339(),
            checks,
        }
    }

    /// Only commit repairs with a validated local fallback. The returned
    /// outcome always reflects the subsequent check, not the attempted action.
    pub async fn repair_check(&self, id: &str) -> Result<Value> {
        let cfg = self.cfg();
        let mut login = None;
        let mut changed = false;
        let section = match id {
            "ffmpeg" | "fonts" => {
                if let Some(video) = repair_paths(&cfg.video, id == "fonts") {
                    self.save_patch(
                        &SettingsPatch {
                            video: Some(video),
                            ..Default::default()
                        },
                        Some(&cfg),
                    )?;
                    changed = true;
                }
                Some("engine")
            }
            "tts" => {
                if matches!(
                    cfg.tts.provider,
                    TtsProviderKind::System | TtsProviderKind::Silence | TtsProviderKind::Unset
                ) {
                    let voices = installed_voices(true);
                    if !voices.is_empty()
                        && (cfg.tts.provider != TtsProviderKind::System
                            || !tts_readiness(&cfg.tts, &voices).0)
                    {
                        let tts = TtsSettingsPatch {
                            provider: Some(TtsProviderKind::System),
                            voice: Some(String::new()),
                            ..Default::default()
                        };
                        self.save_patch(
                            &SettingsPatch {
                                tts: Some(tts),
                                ..Default::default()
                            },
                            Some(&cfg),
                        )?;
                        changed = true;
                    }
                }
                Some("tts")
            }
            "ai" => Some("ai"),
            "douyin" | "jianying" => Some("integrations"),
            "workspace" => {
                for name in ["data/tmp", "projects", "assets/blobs"] {
                    let path = self.root.join(name);
                    if !path.is_dir() {
                        fs::create_dir_all(path)?;
                        changed = true;
                    }
                }
                None
            }
            _ => return Err(FrameError::NotFound("未知诊断项。".into())),
        };
        let doctor = self.doctor(id == "jianying").await;
        let item = doctor
            .checks
            .iter()
            .find(|item| item.id == id)
            .ok_or_else(|| FrameError::NotFound("找不到复检结果。".into()))?;
        let (outcome, message) = match item.status.as_str() {
            "ready" => (
                "fixed",
                format!(
                    "{}{}",
                    if changed {
                        "已修复并复检。"
                    } else {
                        "复检通过。"
                    },
                    item.detail
                ),
            ),
            "auth_required" if id == "douyin" => match self.douyin_login_begin().await {
                Ok(payload) if payload["data"]["qr_image_url"].is_string() => {
                    login = Some(json!({"step":"begin", "payload":payload}));
                    (
                        "needs_input",
                        format!("{} 请用抖音 App 扫码并确认后完成登录。", item.detail),
                    )
                }
                _ => (
                    "manual",
                    "未获取到有效二维码。请在终端使用 frameflow account login --begin，扫码后再使用 --complete。"
                        .into(),
                ),
            },
            "warning" | "auth_required" => ("needs_input", item.detail.clone()),
            _ => ("manual", item.detail.clone()),
        };
        Ok(
            json!({"id":id, "outcome":outcome, "message":message, "section":section, "login":login, "doctor":doctor}),
        )
    }
}

fn check(id: &str, label: &str, status: &str, detail: String) -> DoctorCheck {
    DoctorCheck {
        id: id.into(),
        label: label.into(),
        status: status.into(),
        detail,
    }
}

pub(crate) fn local_path(path: &Path) -> bool {
    #[cfg(windows)]
    if !matches!(path.components().next(), Some(std::path::Component::Prefix(p))
        if matches!(p.kind(), std::path::Prefix::Disk(_)))
    {
        return false;
    }
    path.is_absolute() && !path.to_string_lossy().starts_with("//")
}

pub(crate) fn valid_qr_file(path: &Path) -> bool {
    local_path(path)
        && path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("png"))
        && path
            .symlink_metadata()
            .is_ok_and(|meta| meta.is_file() && meta.len() <= 1024 * 1024)
}

pub(crate) fn qr_data_url(path: &Path) -> Option<String> {
    // Re-encode only display pixels; never serve a CLI-chosen file verbatim
    // (PNG metadata or trailing bytes could themselves contain credentials).
    let file = fs::File::open(path).ok()?;
    let mut reader =
        image::ImageReader::with_format(std::io::BufReader::new(file), image::ImageFormat::Png);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(1536);
    limits.max_image_height = Some(1536);
    limits.max_alloc = Some(32 * 1024 * 1024);
    reader.limits(limits);
    let pixels = reader.decode().ok()?;
    if pixels.width() != pixels.height() || pixels.width() < 21 {
        return None;
    }
    let mut output = std::io::Cursor::new(Vec::new());
    pixels
        .to_luma_alpha8()
        .write_to(&mut output, image::ImageFormat::Png)
        .ok()?;
    let png = base64::engine::general_purpose::STANDARD.encode(output.get_ref());
    Some(format!("data:image/png;base64,{png}"))
}

fn validate_binary(value: Option<&str>, program: &str) -> Result<()> {
    let Some(value) = value else { return Ok(()) };
    let path = Path::new(value);
    let name = format!("{program}{}", std::env::consts::EXE_SUFFIX);
    if !local_path(path)
        || !path
            .file_name()
            .is_some_and(|file| file.eq_ignore_ascii_case(name.as_str()))
        || !path.symlink_metadata().is_ok_and(|meta| meta.is_file())
    {
        return Err(FrameError::Validation(format!(
            "请选择本地 {name} 可执行文件的绝对路径，或留空自动探测。"
        )));
    }
    Ok(())
}

pub(super) fn discover_engine(video: &VideoConfig) -> Result<MediaEngine> {
    MediaEngine::discover(video.ffmpeg_path.as_deref(), video.ffprobe_path.as_deref()).map_err(|_| {
        FrameError::Validation(
            "无法验证 FFmpeg / FFprobe。请安装两者并加入 PATH，或在「引擎与字体」指定对应的绝对路径。".into(),
        )
    })
}

fn validate_fonts(video: &VideoConfig) -> Result<()> {
    for path in [&video.font_bold, &video.font_regular]
        .into_iter()
        .flatten()
    {
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !local_path(path)
            || !matches!(ext.as_str(), "ttf" | "otf" | "ttc" | "otc")
            || !path
                .metadata()
                .is_ok_and(|m| m.is_file() && m.len() <= 128 * 1024 * 1024)
        {
            return Err(FrameError::Validation(
                "请选择本地中文字体文件的绝对路径（TTF、OTF 或字体集合），或留空自动探测。".into(),
            ));
        }
    }
    frameflow_media::validate_fonts(video).map_err(|_| {
        FrameError::Validation(
            "渲染器无法加载中文字体，请安装中文字体或选择可用的字体文件。".into(),
        )
    })
}

/// Test one override at a time first: an invalid regular font must not discard
/// a valid custom bold font; the same holds for an FFmpeg / FFprobe pair.
fn repair_paths(video: &VideoConfig, fonts: bool) -> Option<VideoSettingsPatch> {
    let usable = |v: &VideoConfig| {
        if fonts {
            validate_fonts(v).is_ok()
        } else {
            discover_engine(v).is_ok()
        }
    };
    if usable(video) {
        return None;
    }
    for (first, second) in [(true, false), (false, true), (true, true)] {
        let mut candidate = video.clone();
        let mut patch = VideoSettingsPatch::default();
        if fonts {
            if first && candidate.font_bold.take().is_some() {
                patch.font_bold = Some(String::new());
            }
            if second && candidate.font_regular.take().is_some() {
                patch.font_regular = Some(String::new());
            }
            if patch.font_bold.is_none() && patch.font_regular.is_none() {
                continue;
            }
        } else {
            if first && candidate.ffmpeg_path.take().is_some() {
                patch.ffmpeg_path = Some(String::new());
            }
            if second && candidate.ffprobe_path.take().is_some() {
                patch.ffprobe_path = Some(String::new());
            }
            if patch.ffmpeg_path.is_none() && patch.ffprobe_path.is_none() {
                continue;
            }
        }
        if usable(&candidate) {
            return Some(patch);
        }
    }
    None
}

#[cfg(windows)]
fn installed_voices(refresh: bool) -> Vec<String> {
    use std::sync::Mutex;
    use std::time::{Duration, Instant};

    // /summary runs a quick doctor on every refresh. Share only the local
    // SAPI inventory, never a workspace's readiness, credentials or choices.
    static CACHE: Mutex<Option<(Instant, Vec<String>)>> = Mutex::new(None);
    let mut cache = CACHE.lock().unwrap_or_else(|err| err.into_inner());
    if !refresh {
        if let Some((_, voices)) = cache
            .as_ref()
            .filter(|(at, _)| at.elapsed() < Duration::from_secs(15))
        {
            return voices.clone();
        }
    }
    let voices = enumerate_voices();
    *cache = (!voices.is_empty()).then(|| (Instant::now(), voices.clone()));
    voices
}

#[cfg(windows)]
fn enumerate_voices() -> Vec<String> {
    use std::os::windows::process::CommandExt;
    // Match the SAPI adapter, not OneCore/WinRT: voices visible to Windows
    // Settings aren't necessarily selectable by System.Speech.
    const LIST: &str = r#"
        $ErrorActionPreference = 'Stop'
        [Console]::OutputEncoding = [System.Text.Encoding]::UTF8
        Add-Type -AssemblyName System.Speech
        $s = New-Object System.Speech.Synthesis.SpeechSynthesizer
        try { $s.GetInstalledVoices() | Where-Object Enabled | ForEach-Object { $_.VoiceInfo.Name } }
        finally { $s.Dispose() }
    "#;
    std::process::Command::new("powershell.exe")
        .creation_flags(0x08000000) // CREATE_NO_WINDOW
        .args(["-NoProfile", "-NonInteractive", "-Command", LIST])
        .output()
        .ok()
        .filter(|out| out.status.success())
        .map(|out| {
            String::from_utf8_lossy(&out.stdout)
                .trim_start_matches('\u{feff}')
                .lines()
                .filter_map(non_empty)
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(not(windows))]
fn installed_voices(_refresh: bool) -> Vec<String> {
    Vec::new()
}

fn cli_readiness(cli: &CliToolConfig) -> (bool, String) {
    if cli.command.as_deref().and_then(find_executable).is_some() {
        (
            true,
            "已找到本地命令，尚未执行；参数和输出需实际调用验证。".into(),
        )
    } else {
        (
            false,
            "未找到本地命令，请在终端检查安装和 PATH，或通过 settings set 配置。".into(),
        )
    }
}

fn api_readiness(env: &str) -> (bool, String) {
    if env_present(env) {
        (
            true,
            "已检测到密钥（环境变量或内置凭据库），未联网验证模型、权限或配额。".into(),
        )
    } else {
        (
            false,
            format!("未找到密钥。请在启动工作台的终端设置环境变量 {env}，然后重启工作台。"),
        )
    }
}

fn probe_invalid(detail: String, ai: &AiConfig) -> frameflow_adapters::ai::AiProbeResult {
    frameflow_adapters::ai::AiProbeResult {
        ok: false,
        status: "invalid_config".into(),
        detail,
        model: ai.model.clone(),
        base_url: ai.base_url.clone(),
        latency_ms: 0,
        chat_ok: false,
        tools_ok: false,
        tools_status: "skipped".into(),
        tools_detail: String::new(),
        reply_preview: String::new(),
    }
}

async fn probe_ai_config(ai: &AiConfig) -> frameflow_adapters::ai::AiProbeResult {
    match frameflow_adapters::ai::ScriptService::new(ai) {
        Ok(service) => service.probe_openai().await,
        Err(err) => probe_invalid(err.to_string(), ai),
    }
}

fn ai_readiness(ai: &AiConfig) -> (bool, String) {
    if let Err(err) = StudioService::apply_ai_patch(&mut ai.clone(), &AiSettingsPatch::default()) {
        return (false, err.to_string());
    }
    match ai.provider {
        AiProviderKind::OpenAi => api_readiness(&ai.api_key_env),
        AiProviderKind::Cli => cli_readiness(&ai.cli),
        AiProviderKind::Builtin => (
            true,
            "当前为离线提纲和规则预审，并非语言模型。可选择 OpenAI 兼容接口或本地 Agent。".into(),
        ),
    }
}

/// Readiness of the AI writing mode. When channel models are active, any
/// ready channel makes the mode usable; detail lists the call order.
fn ai_candidates_readiness(cfg: &AppConfig) -> (bool, String) {
    if cfg.ai.provider != AiProviderKind::OpenAi
        || !cfg.channels.items.iter().any(|channel| channel.llm.is_some())
    {
        return ai_readiness(&cfg.ai);
    }
    let candidates = cfg.ai_candidates();
    if candidates.is_empty() {
        return (
            false,
            "没有启用的大模型渠道。请在「设置 → 模型渠道」启用至少一个渠道，或把脚本写作改回离线提纲。"
                .into(),
        );
    }
    let mut ready_names = Vec::new();
    let mut problems = Vec::new();
    for candidate in &candidates {
        let (ready, detail) = ai_readiness(&candidate.config);
        if ready {
            ready_names.push(format!("{}（{}）", candidate.channel_name, candidate.config.model));
        } else {
            problems.push(format!("{}：{}", candidate.channel_name, detail));
        }
    }
    if !ready_names.is_empty() {
        let order = if candidates.len() > 1 && cfg.channels.fallback {
            "；额度不足/限流等情况下按顺序自动降级"
        } else {
            ""
        };
        return (
            true,
            format!("可用大模型渠道：{}{order}。", ready_names.join(" → ")),
        );
    }
    (false, problems.join("；"))
}

fn tts_candidates_readiness(cfg: &AppConfig, voices: &[String]) -> (bool, String) {
    let candidates = cfg.tts_candidates();
    if candidates.is_empty() {
        return (
            false,
            "没有启用的语音合成渠道。请在「设置 → 模型渠道」启用语音合成能力，或改用系统语音。"
                .into(),
        );
    }
    let mut ready_names = Vec::new();
    let mut problems = Vec::new();
    for candidate in &candidates {
        let (ready, detail) = tts_readiness(&candidate.config, voices);
        if ready {
            ready_names.push(candidate.channel_name.clone());
        } else {
            problems.push(format!("{}：{}", candidate.channel_name, detail));
        }
    }
    if !ready_names.is_empty() {
        return (
            true,
            format!("可用配音渠道：{}。", ready_names.join(" → ")),
        );
    }
    (false, problems.join("；"))
}

fn current_tts_readiness(tts: &TtsConfig, refresh: bool) -> (bool, String) {
    if tts.provider == TtsProviderKind::System {
        tts_readiness(tts, &installed_voices(refresh))
    } else {
        tts_readiness(tts, &[])
    }
}

/// Jianying is not an API-key TTS provider. Capability is the local bridge
/// plus explicit write permission; only a task receipt and a decoded audible
/// file prove actual generation. Never label this as a verified service key.
fn jianying_tts_readiness(enabled: bool, allow_write: bool) -> (bool, String) {
    if !enabled {
        return (false, "剪映连接已停用，请在「应用连接」中开启。".into());
    }
    if !allow_write {
        return (
            false,
            "剪映配音需要创建草稿与导出音频。请先在「应用连接」开启「允许剪映配音写入」。".into(),
        );
    }
    (true, "已允许使用剪映桌面助手试听与制作，可能消耗剪映积分。实际音色、登录及积分以剪映回执为准；不出声或权益不足时会明确报错。".into())
}

fn tts_readiness(tts: &TtsConfig, voices: &[String]) -> (bool, String) {
    if let Err(err) = StudioService::apply_tts_patch(&mut tts.clone(), &TtsSettingsPatch::default())
    {
        return (false, err.to_string());
    }
    match tts.provider {
        TtsProviderKind::System if voices.is_empty() => (
            false,
            "未检测到 Windows 系统语音。请安装语音包或选择在线配音。".into(),
        ),
        TtsProviderKind::System if tts.voice.as_ref().is_some_and(|v| !voices.contains(v)) => (
            false,
            "当前音色未安装，请选择已安装的系统语音或留空使用默认音色。".into(),
        ),
        TtsProviderKind::System => (
            true,
            format!(
                "已检测到 {} 个 Windows 系统音色，可试听确认。",
                voices.len()
            ),
        ),
        TtsProviderKind::Silence => (
            true,
            "静音仅用于测试，不会生成人声。请选择系统语音或在线配音。".into(),
        ),
        TtsProviderKind::Jianying => (
            false,
            "剪映配音需要剪映客户端的会话与写入授权，请从剪映配音入口试听。".into(),
        ),
        TtsProviderKind::OpenAi => api_readiness(&tts.api_key_env),
        TtsProviderKind::Volc => {
            let ready = frameflow_adapters::volc_tts::load_credentials(&tts.api_key_env).is_some();
            (
                ready,
                frameflow_adapters::volc_tts::credential_hint(&tts.api_key_env),
            )
        }
        TtsProviderKind::Cli => cli_readiness(&tts.cli),
        TtsProviderKind::Unset => (false, "请选择配音提供方。".into()),
    }
}

async fn douyin_status(cfg: &AppConfig) -> (&'static str, &'static str) {
    let config = &cfg.publishers.douyin;
    if !config.enabled {
        return (
            "warning",
            "官方 CLI 已停用；如需使用请先在集成设置启用。未自动发起登录。",
        );
    }
    let Ok(client) = DouyinClient::new(config) else {
        return (
            "error",
            "找不到抖音官方 CLI，请安装后检查 PATH 或在集成设置中停用。",
        );
    };
    let Ok(caps) = client.probe().await else {
        return ("error", "抖音官方 CLI 检测失败，请检查安装。");
    };
    if !caps.available {
        return ("error", "抖音官方 CLI 不可用，请检查安装与版本。");
    }
    let Ok(state) = client.auth_state().await else {
        return (
            "error",
            "无法查询登录状态，请在终端检查官方 CLI 的授权状态。",
        );
    };
    match (
        state.logged_in && !state.reauthorization_required,
        caps.publish,
    ) {
        (true, true) => (
            "ready",
            "登录态有效，CLI 提供发布命令；账号权限仍以平台为准。",
        ),
        (true, false) => (
            "warning",
            "已登录；当前 CLI 不支持发布，仅可查询。发布可另配合规的外部发布桥。",
        ),
        (false, true) => ("auth_required", "登录态缺失或已过期，请扫码授权。"),
        (false, false) => (
            "auth_required",
            "需要扫码授权。当前 CLI 不支持发布，授权后也仅可查询。",
        ),
    }
}

async fn jianying_status(cfg: &AppConfig, deep: bool) -> (&'static str, String) {
    if !cfg.jianying.enabled {
        return (
            "warning",
            "剪映 MCP 已停用；如需使用请先在集成设置启用。".into(),
        );
    }
    let Ok(client) = JianyingClient::new(&cfg.jianying) else {
        return (
            "error",
            "剪映 MCP 配置无效，请检查本机安装和启动命令。".into(),
        );
    };
    if !deep {
        return (
            "warning",
            "已启用，尚未握手。深度检测可能联网启动 MCP，仅获取工具列表。".into(),
        );
    }
    match client.discover().await {
        Ok(d) if !d.tools.is_empty() => (
            "ready",
            format!(
                "握手成功，发现 {} 个工具。写工具{}；未调用业务工具。",
                d.tools.len(),
                if client.allow_write_tools() {
                    "已在配置中允许"
                } else {
                    "已禁用"
                }
            ),
        ),
        _ => (
            "error",
            "未取得剪映工具列表，请检查剪映、npx、网络或在集成设置停用。".into(),
        ),
    }
}

fn public_url(value: &str) -> String {
    if validate_http_url(value, "base_url").is_ok() {
        value.into()
    } else {
        String::new()
    }
}

fn public_env(value: &str) -> String {
    if validate_env_name(value, "api_key_env").is_ok() {
        value.into()
    } else {
        String::new()
    }
}

fn env_present(name: &str) -> bool {
    let name = name.trim();
    validate_env_name(name, "api_key_env").is_ok() && frameflow_core::secrets::resolve(name).is_some()
}

fn cli_settings_view(cli: &CliToolConfig) -> CliSettingsView {
    CliSettingsView {
        configured: cli.command.as_deref().and_then(non_empty).is_some(),
        timeout_secs: cli.timeout_secs,
    }
}

fn apply_cli_patch(cli: &mut CliToolConfig, patch: &CliSettingsPatch) -> Result<()> {
    if let Some(command) = &patch.command {
        cli.command = non_empty(command);
    }
    if let Some(args) = &patch.args {
        cli.args = args.clone();
    }
    if let Some(timeout_secs) = patch.timeout_secs {
        validate_timeout(timeout_secs)?;
        cli.timeout_secs = timeout_secs;
    }
    Ok(())
}

fn validate_timeout(seconds: u64) -> Result<()> {
    if !(1..=3600).contains(&seconds) {
        return Err(FrameError::Validation(
            "请求超时应在 1–3600 秒之间。".into(),
        ));
    }
    Ok(())
}

fn non_empty(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn validate_http_url(value: &str, label: &str) -> Result<()> {
    let valid = reqwest::Url::parse(value).is_ok_and(|url| {
        let loopback = url.host_str().is_some_and(|host| {
            host == "localhost"
                || host
                    .trim_matches(['[', ']'])
                    .parse::<std::net::IpAddr>()
                    .is_ok_and(|ip| ip.is_loopback())
        });
        (url.scheme() == "https" || (url.scheme() == "http" && loopback))
            && url.has_host()
            && url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none()
            && url.fragment().is_none()
            && !value.contains(['@', '\\'])
            && !value.chars().any(|c| c.is_control() || c.is_whitespace())
            && value
                .split_once("://")
                .is_some_and(|(_, rest)| !rest.starts_with('/'))
    });
    if !valid {
        return Err(FrameError::Validation(format!(
            "{label} 仅允许 HTTPS 或本机回环 HTTP 地址，不能含凭据、查询或片段。"
        )));
    }
    Ok(())
}

fn validate_env_name(value: &str, label: &str) -> Result<()> {
    let name = value.trim();
    if name.is_empty() {
        return Err(FrameError::Validation(format!(
            "{label} 不能为空：填写保存 API Key 的环境变量名，而不是密钥本身。"
        )));
    }
    if !name
        .chars()
        .all(|ch| ch.is_ascii_uppercase() || ch.is_ascii_digit() || ch == '_')
        || !name
            .chars()
            .next()
            .map(|ch| ch.is_ascii_uppercase() || ch == '_')
            .unwrap_or(false)
    {
        return Err(FrameError::Validation(format!(
            "{label} 应只包含大写字母、数字与下划线（例如 OPENAI_API_KEY）。"
        )));
    }
    Ok(())
}

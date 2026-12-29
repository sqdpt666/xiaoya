//! Model channel management: one channel can expose LLM, image, video and
//! speech capabilities at the same time. Channel order is call priority;
//! calls fall back down the list when a channel is unavailable.
//!
//! Secrets are never stored or returned here: only the name of the
//! environment variable / OS credential entry is persisted.

use super::*;
use crate::types::{
    ChannelCapabilityTest, ChannelCapabilityView, ChannelTestView, ChannelView, ChannelsUpdateRequest,
    ChannelsView,
};
use frameflow_core::config::{
    ChannelConfig, ChannelSpeechConfig, ChannelsConfig, SpeechProtocol, TtsProviderKind,
};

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

fn valid_size(value: &str) -> bool {
    let Some((w, h)) = value.trim().split_once('x') else {
        return false;
    };
    matches!(
        (w.parse::<u32>(), h.parse::<u32>()),
        (Ok(w), Ok(h)) if (64..=8192).contains(&w) && (64..=8192).contains(&h)
    )
}

fn env_present(name: &str) -> bool {
    valid_env_name(name) && frameflow_core::secrets::resolve(name.trim()).is_some()
}

fn clean_model(value: &str) -> String {
    value.trim().to_string()
}

fn opt_trim(value: &Option<String>) -> Option<String> {
    value
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
}

/// Normalize user-entered strings and defaults before validation/storage.
fn normalize_channel(channel: &ChannelConfig, index: usize) -> ChannelConfig {
    let mut next = channel.clone();
    next.id = next.id.trim().to_string();
    if next.id.is_empty() {
        next.id = format!("ch-{:02}", index + 1);
    }
    next.name = next.name.trim().to_string();
    if next.name.is_empty() {
        next.name = next.id.clone();
    }
    next.base_url = next.base_url.trim().to_string();
    next.api_key_env = next.api_key_env.trim().to_string();
    if let Some(llm) = &mut next.llm {
        llm.model = clean_model(&llm.model);
        if let Some(effort) = &llm.reasoning_effort {
            let normalized = effort.trim().to_ascii_lowercase();
            llm.reasoning_effort = if normalized.is_empty() {
                None
            } else {
                Some(normalized)
            };
        }
        llm.base_url = opt_trim(&llm.base_url);
        llm.api_key_env = opt_trim(&llm.api_key_env);
        if llm.context_tokens == Some(0) {
            llm.context_tokens = None;
        }
        if llm.max_output_tokens == Some(0) {
            llm.max_output_tokens = None;
        }
    }
    if let Some(image) = &mut next.image {
        image.model = clean_model(&image.model);
        image.size = image.size.trim().to_lowercase();
        image.base_url = opt_trim(&image.base_url);
        image.api_key_env = opt_trim(&image.api_key_env);
    }
    if let Some(video) = &mut next.video {
        video.model = clean_model(&video.model);
        video.size = video.size.trim().to_lowercase();
        video.base_url = opt_trim(&video.base_url);
        video.api_key_env = opt_trim(&video.api_key_env);
    }
    if let Some(speech) = &mut next.speech {
        speech.model = clean_model(&speech.model);
        speech.voice = opt_trim(&speech.voice);
        speech.base_url = opt_trim(&speech.base_url);
        speech.api_key_env = opt_trim(&speech.api_key_env);
    }
    next
}

fn capability_present(channel: &ChannelConfig) -> bool {
    channel.llm.is_some() || channel.image.is_some() || channel.video.is_some() || channel.speech.is_some()
}

pub(crate) fn validate_channels(config: &ChannelsConfig) -> Result<()> {
    if config.items.len() > 50 {
        return Err(FrameError::Validation("最多可以配置 50 个模型渠道。".into()));
    }
    let mut seen = std::collections::BTreeSet::new();
    for (index, channel) in config.items.iter().enumerate() {
        let label = if channel.name.trim().is_empty() {
            format!("渠道 {}", index + 1)
        } else {
            channel.name.trim().to_string()
        };
        let id = channel.id.trim();
        if id.is_empty()
            || id.len() > 48
            || !id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        {
            return Err(FrameError::Validation(format!(
                "{label} 的 ID 只能包含字母、数字、短横线与下划线（不超过 48 个字符）。"
            )));
        }
        if !seen.insert(id.to_string()) {
            return Err(FrameError::Validation(format!("渠道 ID `{id}` 重复，请保持唯一。")));
        }
        if channel.name.chars().count() > 60 || channel.name.chars().any(char::is_control) {
            return Err(FrameError::Validation(format!(
                "{label} 的名称应为不超过 60 个字符的普通文字。"
            )));
        }
        if !(1..=3600).contains(&channel.timeout_secs) {
            return Err(FrameError::Validation(format!(
                "{label} 的默认超时应在 1–3600 秒之间。"
            )));
        }
        if !capability_present(channel) {
            return Err(FrameError::Validation(format!(
                "{label} 至少需要启用一种能力（大模型 / 生图 / 生视频 / 语音合成）。"
            )));
        }
        if !channel.enabled {
            // Disabled channels are kept as drafts: only basic formats are checked.
            if !channel.base_url.trim().is_empty() && !valid_http_url(&channel.base_url) {
                return Err(FrameError::Validation(format!(
                    "{label} 的服务地址必须是有效的 http(s) URL。"
                )));
            }
            if !channel.api_key_env.trim().is_empty() && !valid_env_name(&channel.api_key_env) {
                return Err(FrameError::Validation(format!(
                    "{label} 的密钥变量名格式无效。"
                )));
            }
            continue;
        }
        if let Some(llm) = &channel.llm {
            if llm.enabled {
                let base_url = channel.effective_base_url(llm.base_url.as_ref());
                let key_env = channel.effective_key_env(llm.api_key_env.as_ref());
                if !valid_http_url(base_url) {
                    return Err(FrameError::Validation(format!(
                        "{label} 的大模型服务地址必须是有效的 http(s) URL。"
                    )));
                }
                if !valid_env_name(key_env) {
                    return Err(FrameError::Validation(format!(
                        "{label} 的大模型密钥只能填写环境变量名（如 OPENAI_API_KEY），不要粘贴密钥本身。"
                    )));
                }
                if llm.model.is_empty() || llm.model.chars().count() > 200 || llm.model.chars().any(char::is_control) {
                    return Err(FrameError::Validation(format!(
                        "{label} 的大模型名称不能为空，且不超过 200 个字符。"
                    )));
                }
                if !(0.0..=2.0).contains(&llm.temperature) {
                    return Err(FrameError::Validation(format!(
                        "{label} 的大模型温度应在 0–2 之间。"
                    )));
                }
                if let Some(effort) = &llm.reasoning_effort {
                    if !matches!(effort.as_str(), "none" | "minimal" | "low" | "medium" | "high") {
                        return Err(FrameError::Validation(format!(
                            "{label} 的思考强度只能是 none、minimal、low、medium 或 high。"
                        )));
                    }
                }
                if let Some(context) = llm.context_tokens {
                    if !(1024..=10_000_000).contains(&context) {
                        return Err(FrameError::Validation(format!(
                            "{label} 的上下文窗口应在 1024–10000000 token 之间（留空跟随模型）。"
                        )));
                    }
                }
                if let Some(output) = llm.max_output_tokens {
                    if !(1..=1_000_000).contains(&output) {
                        return Err(FrameError::Validation(format!(
                            "{label} 的最大输出 token 应在 1–1000000 之间（留空不指定）。"
                        )));
                    }
                }
                if let (Some(context), Some(output)) = (llm.context_tokens, llm.max_output_tokens) {
                    if output >= context {
                        return Err(FrameError::Validation(format!(
                            "{label} 的最大输出 token 必须小于上下文窗口。"
                        )));
                    }
                }
                if let Some(timeout) = llm.timeout_secs {
                    if !(1..=3600).contains(&timeout) {
                        return Err(FrameError::Validation(format!(
                            "{label} 的大模型超时应在 1–3600 秒之间。"
                        )));
                    }
                }
            }
        }
        if let Some(image) = &channel.image {
            if image.enabled {
                let base_url = channel.effective_base_url(image.base_url.as_ref());
                let key_env = channel.effective_key_env(image.api_key_env.as_ref());
                if !valid_http_url(base_url) {
                    return Err(FrameError::Validation(format!(
                        "{label} 的生图服务地址必须是有效的 http(s) URL。"
                    )));
                }
                if !valid_env_name(key_env) {
                    return Err(FrameError::Validation(format!(
                        "{label} 的生图密钥只能填写环境变量名（如 OPENAI_API_KEY），不要粘贴密钥本身。"
                    )));
                }
                if image.model.is_empty() || image.model.chars().count() > 200 {
                    return Err(FrameError::Validation(format!(
                        "{label} 启用了生图能力，需要填写不超过 200 个字符的模型名。"
                    )));
                }
                if !valid_size(&image.size) {
                    return Err(FrameError::Validation(format!(
                        "{label} 的生图默认尺寸应形如 1024x1024，宽高在 64–8192 之间。"
                    )));
                }
                if let Some(timeout) = image.timeout_secs {
                    if !(1..=3600).contains(&timeout) {
                        return Err(FrameError::Validation(format!(
                            "{label} 的生图超时应在 1–3600 秒之间。"
                        )));
                    }
                }
            }
        }
        if let Some(video) = &channel.video {
            if video.enabled {
                let base_url = channel.effective_base_url(video.base_url.as_ref());
                let key_env = channel.effective_key_env(video.api_key_env.as_ref());
                if !valid_http_url(base_url) {
                    return Err(FrameError::Validation(format!(
                        "{label} 的生视频服务地址必须是有效的 http(s) URL。"
                    )));
                }
                if !valid_env_name(key_env) {
                    return Err(FrameError::Validation(format!(
                        "{label} 的生视频密钥只能填写环境变量名（如 OPENAI_API_KEY），不要粘贴密钥本身。"
                    )));
                }
                if video.model.is_empty() || video.model.chars().count() > 200 {
                    return Err(FrameError::Validation(format!(
                        "{label} 启用了生视频能力，需要填写不超过 200 个字符的模型名。"
                    )));
                }
                if !(1..=60).contains(&video.seconds) {
                    return Err(FrameError::Validation(format!(
                        "{label} 的视频默认时长应在 1–60 秒之间。"
                    )));
                }
                if !valid_size(&video.size) {
                    return Err(FrameError::Validation(format!(
                        "{label} 的视频默认尺寸应形如 720x1280，宽高在 64–8192 之间。"
                    )));
                }
                if let Some(timeout) = video.timeout_secs {
                    if !(1..=3600).contains(&timeout) {
                        return Err(FrameError::Validation(format!(
                            "{label} 的生视频超时应在 1–3600 秒之间。"
                        )));
                    }
                }
            }
        }
        if let Some(speech) = &channel.speech {
            if speech.enabled {
                let key_env = channel.effective_key_env(speech.api_key_env.as_ref());
                if !valid_env_name(key_env) {
                    return Err(FrameError::Validation(format!(
                        "{label} 的语音合成密钥只能填写环境变量名（如 OPENAI_API_KEY），不要粘贴密钥本身。"
                    )));
                }
                match speech.protocol {
                    SpeechProtocol::OpenAi => {
                        if !valid_http_url(channel.effective_base_url(speech.base_url.as_ref())) {
                            return Err(FrameError::Validation(format!(
                                "{label} 的在线语音服务地址必须是有效的 http(s) URL。"
                            )));
                        }
                        if speech.model.is_empty() {
                            return Err(FrameError::Validation(format!(
                                "{label} 的语音合成模型名称不能为空。"
                            )));
                        }
                        if speech.voice.as_deref().map(str::trim).unwrap_or("").is_empty() {
                            return Err(FrameError::Validation(format!(
                                "{label} 的在线语音需要填写音色（例如 alloy / nova）。"
                            )));
                        }
                        if !(-10..=10).contains(&speech.rate) {
                            return Err(FrameError::Validation(format!(
                                "{label} 的语音语速应在 -10 到 10 之间。"
                            )));
                        }
                    }
                    SpeechProtocol::Volc => {
                        if !channel.effective_base_url(speech.base_url.as_ref()).is_empty()
                            && !valid_http_url(channel.effective_base_url(speech.base_url.as_ref()))
                        {
                            return Err(FrameError::Validation(format!(
                                "{label} 的豆包语音网关必须是有效的 http(s) URL（留空使用官方接口）。"
                            )));
                        }
                        if speech.model.is_empty()
                            || !speech
                                .model
                                .chars()
                                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
                        {
                            return Err(FrameError::Validation(format!(
                                "{label} 的豆包语音资源 ID 不能为空（例如 seed-tts-3.0）。"
                            )));
                        }
                        if speech.voice.as_deref().map(str::trim).unwrap_or("").is_empty() {
                            return Err(FrameError::Validation(format!(
                                "{label} 的豆包语音需要填写音色 ID。"
                            )));
                        }
                        if !(-5..=10).contains(&speech.rate) {
                            return Err(FrameError::Validation(format!(
                                "{label} 的豆包语音语速应在 -5 到 10 之间。"
                            )));
                        }
                    }
                }
                if let Some(timeout) = speech.timeout_secs {
                    if !(1..=3600).contains(&timeout) {
                        return Err(FrameError::Validation(format!(
                            "{label} 的语音合成超时应在 1–3600 秒之间。"
                        )));
                    }
                }
            }
        }
    }
    Ok(())
}

fn capability_status(
    channel: &ChannelConfig,
    cap_enabled: bool,
    configured: bool,
    key_env: &str,
    detail: &str,
    hint: &str,
) -> ChannelCapabilityView {
    let key_present = env_present(key_env);
    let ready = channel.enabled && cap_enabled && configured && key_present;
    let message = if !configured {
        hint.to_string()
    } else if !key_present {
        format!("配置完整，但未检测到密钥 {key_env}（环境变量或 Windows 凭据库）。")
    } else if !channel.enabled {
        "渠道已停用。".to_string()
    } else if !cap_enabled {
        "该能力已关闭。".to_string()
    } else {
        detail.to_string()
    };
    ChannelCapabilityView {
        configured,
        key_present,
        ready,
        detail: message,
    }
}

fn channel_view(channel: &ChannelConfig) -> ChannelView {
    let key_present = env_present(&channel.api_key_env);
    let mut summary = Vec::new();
    let mut ready = false;

    let llm_status = channel.llm.as_ref().map(|llm| {
        if llm.enabled {
            summary.push("大模型".to_string());
        }
        let base_url = channel.effective_base_url(llm.base_url.as_ref());
        let key_env = channel.effective_key_env(llm.api_key_env.as_ref());
        let configured = valid_http_url(base_url)
            && valid_env_name(key_env)
            && !llm.model.is_empty()
            && (0.0..=2.0).contains(&llm.temperature);
        let status = capability_status(
            channel,
            llm.enabled,
            configured,
            key_env,
            &format!(
                "{} · 上下文 {} · 最大输出 {}",
                llm.model,
                if llm.context_tokens.is_some() {
                    format!("{} token", llm.context_tokens.unwrap_or_default())
                } else {
                    "跟随模型".into()
                },
                if llm.max_output_tokens.is_some() {
                    format!("{} token", llm.max_output_tokens.unwrap_or_default())
                } else {
                    "未指定".into()
                },
            ),
            "大模型配置不完整：需要服务地址、模型名与密钥环境变量名。",
        );
        ready |= status.ready;
        status
    });

    let image_status = channel.image.as_ref().map(|image| {
        if image.enabled {
            summary.push("生图".to_string());
        }
        let base_url = channel.effective_base_url(image.base_url.as_ref());
        let key_env = channel.effective_key_env(image.api_key_env.as_ref());
        let configured = valid_http_url(base_url)
            && valid_env_name(key_env)
            && !image.model.is_empty()
            && valid_size(&image.size);
        let status = capability_status(
            channel,
            image.enabled,
            configured,
            key_env,
            &format!("{} · {}", image.model, image.size),
            "生图配置不完整：需要服务地址、模型名、密钥环境变量名与有效尺寸。",
        );
        ready |= status.ready;
        status
    });

    let video_status = channel.video.as_ref().map(|video| {
        if video.enabled {
            summary.push("生视频".to_string());
        }
        let base_url = channel.effective_base_url(video.base_url.as_ref());
        let key_env = channel.effective_key_env(video.api_key_env.as_ref());
        let configured = valid_http_url(base_url)
            && valid_env_name(key_env)
            && !video.model.is_empty()
            && valid_size(&video.size)
            && (1..=60).contains(&video.seconds);
        let status = capability_status(
            channel,
            video.enabled,
            configured,
            key_env,
            &format!("{} · {} 秒 · {}", video.model, video.seconds, video.size),
            "生视频配置不完整：需要服务地址、模型名、密钥环境变量名、时长与有效尺寸。",
        );
        ready |= status.ready;
        status
    });

    let speech_status = channel.speech.as_ref().map(|speech| {
        if speech.enabled {
            summary.push("语音合成".to_string());
        }
        let key_env = channel.effective_key_env(speech.api_key_env.as_ref());
        let base_url = channel.effective_base_url(speech.base_url.as_ref());
        let configured = match speech.protocol {
            SpeechProtocol::OpenAi => {
                valid_http_url(base_url)
                    && valid_env_name(key_env)
                    && !speech.model.is_empty()
                    && speech.voice.as_deref().map(str::trim).is_some_and(|v| !v.is_empty())
            }
            SpeechProtocol::Volc => {
                (base_url.is_empty() || valid_http_url(base_url))
                    && valid_env_name(key_env)
                    && !speech.model.is_empty()
                    && speech.voice.as_deref().map(str::trim).is_some_and(|v| !v.is_empty())
            }
        };
        let status = capability_status(
            channel,
            speech.enabled,
            configured,
            key_env,
            &format!(
                "{} · {} · {}",
                speech.model,
                speech.voice.as_deref().unwrap_or("未填写音色"),
                if speech.protocol == SpeechProtocol::Volc {
                    "火山豆包语音"
                } else {
                    "OpenAI 兼容语音"
                }
            ),
            "语音合成配置不完整：需要模型、音色、服务地址（火山可留空）与密钥环境变量名。",
        );
        ready |= status.ready;
        status
    });

    ChannelView {
        config: channel.clone(),
        key_present,
        llm_status,
        image_status,
        video_status,
        speech_status,
        summary,
        ready,
    }
}

/// One-line readiness test for a command's speech candidate (no network).
fn speech_config_check(channel: &ChannelConfig, speech: &ChannelSpeechConfig) -> ChannelCapabilityTest {
    let started = std::time::Instant::now();
    let key_env = channel.effective_key_env(speech.api_key_env.as_ref());
    let mut test = ChannelCapabilityTest {
        ok: false,
        status: String::new(),
        detail: String::new(),
        elapsed_ms: 0,
    };
    if speech.model.trim().is_empty()
        || speech.voice.as_deref().map(str::trim).unwrap_or("").is_empty()
    {
        test.status = "invalid_config".into();
        test.detail = "语音合成需要填写模型与音色。".into();
        return test;
    }
    if !valid_env_name(key_env) {
        test.status = "missing_key".into();
        test.detail = "语音合成的密钥环境变量名格式无效。".into();
        return test;
    }
    let present = if speech.protocol == SpeechProtocol::Volc {
        frameflow_adapters::volc_tts::load_credentials(key_env).is_some()
    } else {
        env_present(key_env)
    };
    if !present {
        test.status = "missing_key".into();
        test.detail = format!("未检测到密钥 {key_env}（环境变量或 Windows 凭据库）。");
        test.elapsed_ms = started.elapsed().as_millis() as u64;
        return test;
    }
    test.ok = true;
    test.status = "configured".into();
    test.detail = if speech.protocol == SpeechProtocol::Volc {
        format!(
            "豆包语音配置检查通过（{}，音色 {}）。该检查不联网，试听或制作时才会真实请求服务商。",
            speech.model,
            speech.voice.as_deref().unwrap_or("")
        )
    } else {
        format!(
            "语音合成配置检查通过（{}，音色 {}）。该检查不联网，试听或制作时才会真实请求服务商。",
            speech.model,
            speech.voice.as_deref().unwrap_or("")
        )
    };
    test.elapsed_ms = started.elapsed().as_millis() as u64;
    test
}

impl StudioService {
    pub fn channels_view(&self) -> ChannelsView {
        let cfg = self.cfg();
        let ai_channel_mode = cfg.ai.provider == frameflow_core::config::AiProviderKind::OpenAi
            && cfg.channels.items.iter().any(|channel| channel.llm.is_some());
        let speech_channel_mode = matches!(
            cfg.tts.provider,
            TtsProviderKind::OpenAi | TtsProviderKind::Volc
        ) && cfg.channels.items.iter().any(|channel| channel.speech.is_some());
        ChannelsView {
            config_path: self.config_path.to_string_lossy().to_string(),
            channels: cfg.channels.items.iter().map(channel_view).collect(),
            fallback: cfg.channels.fallback,
            ai_channel_mode,
            speech_channel_mode,
            llm_order: cfg
                .ai_candidates()
                .into_iter()
                .filter(|candidate| candidate.channel_id != "local")
                .map(|candidate| candidate.channel_name)
                .collect(),
            image_order: cfg
                .image_candidates()
                .into_iter()
                .filter(|candidate| candidate.config.enabled)
                .map(|candidate| candidate.channel_name)
                .collect(),
            video_order: cfg
                .video_candidates()
                .into_iter()
                .filter(|candidate| candidate.config.enabled)
                .map(|candidate| candidate.channel_name)
                .collect(),
            speech_order: cfg
                .tts_candidates()
                .into_iter()
                .filter(|candidate| candidate.channel_id != "local")
                .map(|candidate| candidate.channel_name)
                .collect(),
        }
    }

    /// Save the full ordered channel list. This is a read-modify-write with
    /// the same conflict checks as other settings endpoints.
    pub fn update_channels(&self, request: &ChannelsUpdateRequest) -> Result<ChannelsView> {
        let mut live = self.live.write().unwrap_or_else(|err| err.into_inner());
        let mut candidate = live.0.clone();
        let engine = live.1.clone();
        let mut items = Vec::with_capacity(request.channels.len());
        for (index, channel) in request.channels.iter().enumerate() {
            items.push(normalize_channel(channel, index));
        }
        let mut channels = ChannelsConfig {
            items,
            fallback: request.fallback,
        };
        validate_channels(&channels)?;
        let had_enabled_llm = candidate
            .channels
            .items
            .iter()
            .any(|channel| channel.enabled && channel.llm.as_ref().is_some_and(|llm| llm.enabled));
        let has_enabled_llm = channels
            .items
            .iter()
            .any(|channel| channel.enabled && channel.llm.as_ref().is_some_and(|llm| llm.enabled));
        let primary_speech_protocol = channels
            .items
            .iter()
            .find(|channel| channel.enabled && channel.speech.as_ref().is_some_and(|s| s.enabled))
            .and_then(|channel| channel.speech.as_ref())
            .map(|speech| speech.protocol);
        candidate.channels = std::mem::take(&mut channels);
        // Enabling the first LLM channel turns on channel mode for script
        // writing; an explicit offline choice is left alone unless it was the
        // untouched default (`builtin`).
        if has_enabled_llm
            && candidate.ai.provider == frameflow_core::config::AiProviderKind::Builtin
            && !had_enabled_llm
        {
            candidate.ai.provider = frameflow_core::config::AiProviderKind::OpenAi;
        }
        // Default local speech modes follow the first enabled speech channel;
        // an explicit system/Jianying/CLI choice is preserved.
        if let Some(protocol) = primary_speech_protocol {
            if matches!(
                candidate.tts.provider,
                TtsProviderKind::System | TtsProviderKind::Silence | TtsProviderKind::Unset
            ) {
                candidate.tts.provider = match protocol {
                    SpeechProtocol::OpenAi => TtsProviderKind::OpenAi,
                    SpeechProtocol::Volc => TtsProviderKind::Volc,
                };
            }
        }
        candidate.refresh_legacy_mirror();
        // Removing the last channel that provided a capability turns that
        // capability's mode back to its local default (offline outline, system
        // voice, image/video disabled) so nothing stale keeps calling out.
        if !candidate.channels.items.iter().any(|c| c.llm.is_some())
            && candidate.ai.provider == frameflow_core::config::AiProviderKind::OpenAi
        {
            candidate.ai.provider = frameflow_core::config::AiProviderKind::Builtin;
        }
        if !candidate.channels.items.iter().any(|c| c.speech.is_some())
            && matches!(
                candidate.tts.provider,
                TtsProviderKind::OpenAi | TtsProviderKind::Volc
            )
        {
            candidate.tts.provider = if cfg!(windows) {
                TtsProviderKind::System
            } else {
                TtsProviderKind::Silence
            };
            candidate.tts.voice = None;
            candidate.tts.rate = 0;
        }
        if !candidate.channels.items.iter().any(|c| c.image.is_some()) {
            candidate.capabilities.image.enabled = false;
        }
        if !candidate.channels.items.iter().any(|c| c.video.is_some()) {
            candidate.capabilities.video.enabled = false;
        }
        validate_channels(&candidate.channels)?;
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
            if let Some(parent) = backup.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::copy(&self.config_path, &backup)?;
        }
        candidate.save(&self.config_path)?;
        *live = (candidate, engine);
        drop(live);
        self.store.audit(
            "channels.updated",
            "workspace",
            "config",
            json!({"count": request.channels.len(), "fallback": request.fallback}),
        )?;
        Ok(self.channels_view())
    }

    /// Test a draft channel without saving it. At most one chat request per
    /// LLM capability, one `/models` request per OpenAI-compatible media
    /// capability, and local checks for native protocols/speech. Never echoes
    /// a key value.
    pub async fn test_channel(&self, draft: &ChannelConfig) -> ChannelTestView {
        let channel = normalize_channel(draft, 0);
        let key_present = env_present(&channel.api_key_env)
            || channel.llm.as_ref().is_some_and(|cap| {
                env_present(channel.effective_key_env(cap.api_key_env.as_ref()))
            })
            || channel.image.as_ref().is_some_and(|cap| {
                env_present(channel.effective_key_env(cap.api_key_env.as_ref()))
            })
            || channel.video.as_ref().is_some_and(|cap| {
                env_present(channel.effective_key_env(cap.api_key_env.as_ref()))
            })
            || channel.speech.as_ref().is_some_and(|cap| {
                env_present(channel.effective_key_env(cap.api_key_env.as_ref()))
            });
        let mut view = ChannelTestView {
            ok: false,
            key_present,
            ..ChannelTestView::default()
        };
        if let Some(cap) = &channel.llm {
            let mut test = ChannelCapabilityTest::default();
            if !cap.enabled {
                test.status = "disabled".into();
                test.detail = "大模型能力未启用。".into();
            } else {
                match channel.ai_config("") {
                    Some(ai) => {
                        if !valid_http_url(&ai.base_url) || !valid_env_name(&ai.api_key_env) || ai.model.is_empty() {
                            test.status = "invalid_config".into();
                            test.detail = "大模型配置不完整：需要服务地址、模型名与密钥环境变量名。".into();
                        } else if !env_present(&ai.api_key_env) {
                            test.status = "missing_key".into();
                            test.detail = format!("未检测到密钥 {}（环境变量或 Windows 凭据库）。", ai.api_key_env);
                        } else {
                            let result = match frameflow_adapters::ai::ScriptService::new(&ai) {
                                Ok(service) => service.probe_openai().await,
                                Err(err) => {
                                    let mut failed = frameflow_adapters::ai::AiProbeResult {
                                        ok: false,
                                        status: "invalid_config".into(),
                                        detail: err.to_string(),
                                        model: ai.model.clone(),
                                        base_url: ai.base_url.clone(),
                                        latency_ms: 0,
                                        chat_ok: false,
                                        tools_ok: false,
                                        tools_status: "skipped".into(),
                                        tools_detail: String::new(),
                                        reply_preview: String::new(),
                                    };
                                    failed.status = "invalid_config".into();
                                    failed
                                }
                            };
                            test.ok = result.ok;
                            test.status = result.status.clone();
                            test.detail = format!(
                                "{}{}",
                                result.detail,
                                if result.chat_ok && result.tools_ok {
                                    " 已确认支持工具调用。"
                                } else if result.chat_ok {
                                    " 对话可用，但工具调用探测未通过。"
                                } else {
                                    ""
                                }
                            );
                            test.elapsed_ms = result.latency_ms;
                        }
                    }
                    None => {
                        test.status = "invalid_config".into();
                        test.detail = "大模型配置不完整。".into();
                    }
                }
            }
            view.ok |= test.ok;
            view.llm = Some(test);
        }
        if let Some(cap) = &channel.image {
            let mut test = ChannelCapabilityTest::default();
            if !cap.enabled {
                test.status = "disabled".into();
                test.detail = "生图能力未启用。".into();
            } else if let Some(image) = channel.image_config() {
                if !valid_http_url(&image.base_url) || !valid_env_name(&image.api_key_env) || image.model.is_empty() || !valid_size(&image.size) {
                    test.status = "invalid_config".into();
                    test.detail = "生图配置不完整：需要服务地址、模型名、密钥环境变量名与有效尺寸。".into();
                } else {
                    let result = super::capabilities::test_image_config_draft(&image).await;
                    test.ok = result.ok;
                    test.status = result.status;
                    test.detail = result.detail;
                    test.elapsed_ms = result.elapsed_ms;
                }
            }
            view.ok |= test.ok;
            view.image = Some(test);
        }
        if let Some(cap) = &channel.video {
            let mut test = ChannelCapabilityTest::default();
            if !cap.enabled {
                test.status = "disabled".into();
                test.detail = "生视频能力未启用。".into();
            } else if let Some(video) = channel.video_config() {
                if !valid_http_url(&video.base_url) || !valid_env_name(&video.api_key_env) || video.model.is_empty() || !valid_size(&video.size) {
                    test.status = "invalid_config".into();
                    test.detail = "生视频配置不完整：需要服务地址、模型名、密钥环境变量名、时长与有效尺寸。".into();
                } else {
                    let result = super::capabilities::test_video_config_draft(&video).await;
                    test.ok = result.ok;
                    test.status = result.status;
                    test.detail = result.detail;
                    test.elapsed_ms = result.elapsed_ms;
                }
            }
            view.ok |= test.ok;
            view.video = Some(test);
        }
        if let Some(cap) = &channel.speech {
            let test = if cap.enabled {
                speech_config_check(&channel, cap)
            } else {
                ChannelCapabilityTest {
                    ok: false,
                    status: "disabled".into(),
                    detail: "语音合成能力未启用。".into(),
                    elapsed_ms: 0,
                }
            };
            view.ok |= test.ok;
            view.speech = Some(test);
        }
        view
    }
}

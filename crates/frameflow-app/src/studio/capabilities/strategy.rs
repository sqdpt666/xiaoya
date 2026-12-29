//! AI "strategy mode": give a tool-capable chat model native function tools
//! for the configured image/video providers, execute its calls with a hard
//! budget, and feed normalized asset results back into the conversation.

use super::*;
use frameflow_adapters::ai::ScriptService;
use frameflow_core::config::{AiProviderKind, ImageModelConfig, VideoModelConfig};
use serde_json::{json, Value};
use std::time::Instant;

fn image_tool_definition(cfg: &ImageModelConfig) -> Value {
    json!({
        "type": "function",
        "function": {
            "name": "generate_image",
            "description": format!(
                "调用用户已配置的{}（模型 {}，默认尺寸 {}）生成一张图片，并自动登记到小芽素材库（带 AI生成 标签）。只在确实需要新的图片素材时调用；每次调用都会真实请求服务商并可能产生费用。不要用它生成身份证件、隐私信息或违规内容。",
                providers::image_protocol_label(cfg.protocol), cfg.model.trim(), cfg.size
            ),
            "parameters": {
                "type": "object",
                "properties": {
                    "prompt": {"type": "string", "description": "完整、具体的画面提示词，可直接用于生图模型。"},
                    "reason": {"type": "string", "description": "为什么需要这张素材（一句简短说明，可选）"}
                },
                "required": ["prompt"],
                "additionalProperties": false
            }
        }
    })
}

fn video_tool_definition(cfg: &VideoModelConfig) -> Value {
    json!({
        "type": "function",
        "function": {
            "name": "generate_video",
            "description": format!(
                "调用用户已配置的{}（模型 {}，默认 {} 秒，{}）生成一段视频片段，并自动登记到小芽素材库（带 AI生成 标签）。只在确实需要新的视频素材时调用；每次调用都会真实请求服务商并可能产生费用。",
                providers::video_protocol_label(cfg.protocol), cfg.model.trim(), cfg.seconds, cfg.size
            ),
            "parameters": {
                "type": "object",
                "properties": {
                    "prompt": {"type": "string", "description": "完整、具体的视频内容/镜头提示词，可直接用于视频模型。"},
                    "reason": {"type": "string", "description": "为什么需要这段素材（一句简短说明，可选）"}
                },
                "required": ["prompt"],
                "additionalProperties": false
            }
        }
    })
}

fn model_ready(enabled: bool, base_url: &str, model: &str, key_env: &str) -> bool {
    enabled
        && !model.trim().is_empty()
        && valid_http_url(base_url)
        && valid_env_name(key_env)
        && env_present(key_env)
}

fn base_failure(status: &str, detail: String, steps: Vec<StrategyStep>, ai_model: String, started: Instant) -> StrategyRunResult {
    StrategyRunResult {
        ok: false,
        status: status.into(),
        detail,
        summary: String::new(),
        steps,
        tool_calls: 0,
        ai_model,
        elapsed_ms: started.elapsed().as_millis() as u64,
    }
}

fn message_text(message: &Value) -> String {
    match message.get("content") {
        Some(Value::String(text)) => text.trim().to_string(),
        Some(Value::Array(parts)) => parts
            .iter()
            .filter_map(|part| part.get("text").and_then(Value::as_str).or_else(|| part.as_str()))
            .collect::<Vec<_>>()
            .join("\n")
            .trim()
            .to_string(),
        _ => String::new(),
    }
}

pub(super) async fn run_strategy(service: &StudioService, request: &StrategyRunRequest) -> StrategyRunResult {
    let started = Instant::now();
    let cfg = service.cfg();
    let ai_candidates = cfg.ai_candidates();
    let ai_model = ai_candidates
        .first()
        .map(|candidate| candidate.config.model.clone())
        .filter(|model| !model.trim().is_empty())
        .unwrap_or_else(|| "未设置".into());
    let goal = request.goal.trim();
    if goal.is_empty() {
        return base_failure("invalid_goal", "请先写清楚这次要让 AI 完成的创作目标，再开始策略生成。".into(), vec![], ai_model, started);
    }
    if goal.chars().count() > 4000 {
        return base_failure("invalid_goal", "创作目标请控制在 4000 个字符以内。".into(), vec![], ai_model, started);
    }
    if cfg.ai.provider != AiProviderKind::OpenAi {
        return base_failure(
            "ai_unavailable",
            "AI 策略模式需要原生工具调用：请先在「设置 → 脚本写作」中选择 OpenAI 兼容 API 并填写支持 tools/function calling 的模型；内置提纲和本地 CLI 暂不支持。".into(),
            vec![],
            ai_model,
            started,
        );
    }
    let mut tools = Vec::new();
    let mut tool_labels = Vec::new();
    let image = cfg
        .image_candidates()
        .into_iter()
        .map(|candidate| candidate.config)
        .find(|image| model_ready(image.enabled, &image.base_url, &image.model, &image.api_key_env));
    let video = cfg
        .video_candidates()
        .into_iter()
        .map(|candidate| candidate.config)
        .find(|video| model_ready(video.enabled, &video.base_url, &video.model, &video.api_key_env));
    if let Some(image) = &image {
        tools.push(image_tool_definition(image));
        tool_labels.push(format!(
            "generate_image — 生图：{}，模型 {}，默认尺寸 {}",
            providers::image_protocol_label(image.protocol), image.model.trim(), image.size
        ));
    }
    if let Some(video) = &video {
        tools.push(video_tool_definition(video));
        tool_labels.push(format!(
            "generate_video — 生视频：{}，模型 {}，默认 {} 秒，{}",
            providers::video_protocol_label(video.protocol), video.model.trim(), video.seconds, video.size
        ));
    }
    if tools.is_empty() {
        return base_failure(
            "no_tools",
            "还没有对 AI 可用的生图/生视频工具。请先在「设置 → 模型渠道」启用并配置至少一个生图或生视频能力。".into(),
            vec![],
            ai_model,
            started,
        );
    }
    let max_calls = request.max_tool_calls.unwrap_or(3).clamp(1, 8);
    let script = match ScriptService::from_candidates(&ai_candidates) {
        Ok(service) => service,
        Err(err) => return base_failure("ai_unavailable", format!("无法初始化 AI：{err}"), vec![], ai_model, started),
    };
    let system = format!(
        "你是小芽视频创作工作台的 AI 策略助手。你可以通过函数工具真实调用用户已配置的生图/生视频模型，帮用户产出素材。\n\
         规则：\n\
         1. 只在创作目标确实需要新的图片或视频素材时调用工具；不要为了寒暄或解释而调用。\n\
         2. 本轮最多允许 {max_calls} 次工具调用（无论成功或失败都计数）。每次调用都会真实请求服务商并可能计费，因此提示词要具体、一次到位，避免重复尝试相同内容。\n\
         3. 工具返回素材 id、尺寸/时长与许可；不要编造没有返回过的素材 id，也不要声称工具已经生成但实际没有返回。\n\
         4. 生成素材已自动登记到素材库并带「AI生成」标签，但不会自动插入项目或成片；是否使用由用户决定。\n\
         5. 若用户目标不必调用工具，或工具失败且已无预算，请直接给出简洁、诚实的中文总结（说明做了什么、结果或失败原因、下一步建议）。\n\
         6. 不生成违法、欺骗、侵权或泄露隐私的内容；对真实人物、商标与敏感题材保持克制。"
    );
    let user = format!(
        "我的创作目标：{goal}\n\n当前已就绪且可提供给 AI 的工具：\n- {}\n\n请先判断需要哪些素材，再按需调用工具；最多调用 {max_calls} 次。完成后给出中文总结。",
        tool_labels.join("\n- ")
    );
    let mut messages = vec![json!({"role": "system", "content": system}), json!({"role": "user", "content": user})];
    let mut steps: Vec<StrategyStep> = Vec::new();
    let mut tool_calls = 0u32;
    let max_rounds = (max_calls as usize + 2).min(12);
    for _ in 0..max_rounds {
        let message = match script.chat_with_tools(&messages, &tools).await {
            Ok(message) => message,
            Err(err) => {
                let detail = err.to_string();
                steps.push(StrategyStep {
                    kind: "error".into(), tool: None, args_preview: String::new(), ok: Some(false),
                    status: "ai_call_failed".into(), detail: detail.clone(), asset: None, remote_id: None,
                });
                let mut failure = base_failure("ai_unavailable", detail, steps, ai_model, started);
                failure.tool_calls = tool_calls;
                return failure;
            }
        };
        let content = message_text(&message);
        let calls = message.get("tool_calls").and_then(Value::as_array).cloned().unwrap_or_default();
        if calls.is_empty() {
            if content.is_empty() {
                let detail = "AI 没有返回最终文本或工具调用，无法完成本次策略操作。".to_string();
                steps.push(StrategyStep {
                    kind: "error".into(), tool: None, args_preview: String::new(), ok: Some(false),
                    status: "invalid_ai_response".into(), detail: detail.clone(), asset: None, remote_id: None,
                });
                let mut failure = base_failure("ai_unavailable", detail, steps, ai_model, started);
                failure.tool_calls = tool_calls;
                return failure;
            }
            return StrategyRunResult {
                ok: true,
                status: "completed".into(),
                detail: format!("AI 已完成策略操作，共调用工具 {tool_calls} 次。"),
                summary: content,
                steps,
                tool_calls,
                ai_model,
                elapsed_ms: started.elapsed().as_millis() as u64,
            };
        }
        messages.push(message.clone());
        if !content.is_empty() {
            steps.push(StrategyStep {
                kind: "assistant".into(), tool: None, args_preview: String::new(), ok: None,
                status: "plan".into(), detail: content.clone(), asset: None, remote_id: None,
            });
        }
        for call in calls {
            let call_id = call.get("id").and_then(Value::as_str).unwrap_or("").to_string();
            let function = call.get("function").cloned().unwrap_or_else(|| json!({}));
            let name = function.get("name").and_then(Value::as_str).unwrap_or("").to_string();
            let raw_arguments = function.get("arguments").and_then(Value::as_str).unwrap_or("");
            let parsed_arguments: Value = serde_json::from_str(raw_arguments).unwrap_or(Value::Null);
            let prompt = parsed_arguments.get("prompt").and_then(Value::as_str).unwrap_or("").trim().to_string();
            let reason = parsed_arguments.get("reason").and_then(Value::as_str).map(|value| clean_text(value, 120)).unwrap_or_default();
            let args_preview = if reason.is_empty() { clean_text(&prompt, 120) } else { format!("{}（原因：{reason}）", clean_text(&prompt, 100)) };
            let reply = |value: Value| json!({"role": "tool", "tool_call_id": call_id.clone(), "content": value.to_string()});
            if name != "generate_image" && name != "generate_video" {
                let detail = format!("AI 请求了不可用的工具 `{name}`，已拒绝。");
                messages.push(reply(json!({"ok": false, "status": "unknown_tool", "detail": detail})));
                steps.push(StrategyStep { kind: "tool".into(), tool: Some(name), args_preview, ok: Some(false), status: "unknown_tool".into(), detail, asset: None, remote_id: None });
                continue;
            }
            if tool_calls >= max_calls {
                let detail = format!("已达到本轮最多 {max_calls} 次工具调用上限，本次未执行。请基于已有结果给出最终总结，不要再调用工具。");
                messages.push(reply(json!({"ok": false, "status": "tool_budget_exceeded", "detail": detail})));
                steps.push(StrategyStep { kind: "tool".into(), tool: Some(name), args_preview, ok: Some(false), status: "tool_budget_exceeded".into(), detail, asset: None, remote_id: None });
                continue;
            }
            if prompt.is_empty() {
                let detail = "工具调用缺少 prompt，未执行。".to_string();
                messages.push(reply(json!({"ok": false, "status": "invalid_arguments", "detail": detail})));
                steps.push(StrategyStep { kind: "tool".into(), tool: Some(name), args_preview, ok: Some(false), status: "invalid_arguments".into(), detail, asset: None, remote_id: None });
                continue;
            }
            tool_calls += 1;
            let media = if name == "generate_image" {
                service.generate_capability_image(&GenerateMediaRequest { prompt: prompt.clone() }).await
            } else {
                service.generate_capability_video(&GenerateMediaRequest { prompt: prompt.clone() }).await
            };
            let tool_payload = if media.ok {
                let asset = media.asset.as_ref();
                json!({
                    "ok": true,
                    "status": media.status,
                    "asset_id": asset.map(|a| a.id.clone()),
                    "name": asset.map(|a| a.name.clone()),
                    "kind": asset.map(|a| a.kind.clone()),
                    "width": asset.and_then(|a| a.width),
                    "height": asset.and_then(|a| a.height),
                    "duration_ms": asset.and_then(|a| a.duration_ms),
                    "bytes": asset.map(|a| a.bytes),
                    "license": asset.and_then(|a| a.license.clone()),
                    "note": "已登记到小芽素材库并带 AI生成 标签；不会自动插入项目或成片。"
                })
            } else {
                json!({"ok": false, "status": media.status, "detail": media.detail, "remote_id": media.remote_id})
            };
            messages.push(reply(tool_payload));
            steps.push(StrategyStep {
                kind: "tool".into(), tool: Some(name), args_preview, ok: Some(media.ok), status: media.status.clone(),
                detail: media.detail.clone(), asset: media.asset.clone(), remote_id: media.remote_id.clone(),
            });
        }
    }
    let mut failure = base_failure(
        "max_rounds",
        format!("达到最大轮次（{} 轮），已停止继续调用模型；已完成的工具结果仍保留在下方。", max_rounds),
        steps,
        ai_model,
        started,
    );
    failure.tool_calls = tool_calls;
    failure
}

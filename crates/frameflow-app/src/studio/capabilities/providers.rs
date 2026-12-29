//! Provider-specific adapters for image/video generation strategies.
//!
//! Every provider is normalized to the same explicit, single-shot media result
//! path used by the capability hub: validate prompt/key, submit once, download
//! or decode the media, validate the bytes, then register an AI-generated asset.

use super::*;
use frameflow_core::config::{ImageProtocol, VideoProtocol};
use serde::Serialize;
use std::time::{Duration, Instant};

fn blank_generated() -> GeneratedMediaResult {
    GeneratedMediaResult {
        ok: false,
        status: String::new(),
        detail: String::new(),
        asset: None,
        remote_id: None,
        elapsed_ms: 0,
        channel_id: None,
        channel_name: None,
        fallback_used: false,
    }
}

fn protocol_name<T: Serialize>(value: &T) -> String {
    serde_json::to_value(value)
        .ok()
        .and_then(|value| value.as_str().map(str::to_string))
        .unwrap_or_default()
}

pub(super) fn image_protocol_label(protocol: ImageProtocol) -> &'static str {
    match protocol {
        ImageProtocol::OpenAiImages => "OpenAI Images 兼容",
        ImageProtocol::MiniMaxImage => "MiniMax 图像生成",
        ImageProtocol::VolcImage => "字节 · 火山方舟 Seedream",
        ImageProtocol::QwenImage => "千问 · 阿里云百炼万相",
    }
}

pub(super) fn video_protocol_label(protocol: VideoProtocol) -> &'static str {
    match protocol {
        VideoProtocol::OpenAiVideos => "OpenAI Videos 兼容",
        VideoProtocol::MiniMaxVideo => "MiniMax 海螺视频",
        VideoProtocol::VolcVideo => "字节 · 火山方舟 Seedance",
        VideoProtocol::QwenVideo => "千问 · 阿里云百炼万相",
    }
}

/// For provider-native protocols there is no free `/models` endpoint. Be
/// explicit: this is a local configuration/env readiness check, not a network
/// connection test and never a generation request.
pub(super) fn offline_config_check(
    label: &str,
    protocol_label: &str,
    enabled: bool,
    base_url: &str,
    model: &str,
    key_env: &str,
) -> ModelTestResult {
    let mut result = ModelTestResult {
        ok: false,
        status: String::new(),
        detail: String::new(),
        models: Vec::new(),
        elapsed_ms: 0,
    };
    if !valid_http_url(base_url) || model.trim().is_empty() || !valid_env_name(key_env) {
        result.status = "invalid_config".into();
        result.detail = format!("{label}配置不完整或格式无效，请检查服务地址、模型名与密钥环境变量名。");
        return result;
    }
    if !env_present(key_env) {
        result.status = "missing_key".into();
        result.detail = format!("未检测到环境变量 {key_env}，请设置后重启小芽。");
        return result;
    }
    result.ok = true;
    result.status = "configured".into();
    result.detail = format!(
        "{}服务地址、模型与密钥环境变量检查通过。{protocol_label} 没有免费的 /models 检查，本测试不联网、不生成内容；点击下方「生成」试跑才会调用服务商并可能产生费用。",
        if enabled { "" } else { "当前未启用；" }
    );
    result
}

pub(super) fn value_id(value: &Value) -> Option<String> {
    value
        .as_str()
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .map(str::to_string)
        .or_else(|| value.as_i64().map(|id| id.to_string()))
        .or_else(|| value.as_u64().map(|id| id.to_string()))
}

fn poll_delay(started: Instant) -> Duration {
    if started.elapsed() < Duration::from_secs(3) {
        Duration::from_millis(600)
    } else {
        Duration::from_millis(1800)
    }
}

pub(super) fn aspect_ratio_from_size(size: &str) -> &'static str {
    let Some((w, h)) = size.trim().split_once('x') else {
        return "1:1";
    };
    let (Ok(w), Ok(h)) = (w.parse::<f64>(), h.parse::<f64>()) else {
        return "1:1";
    };
    if w <= 0.0 || h <= 0.0 {
        return "1:1";
    }
    let target = w / h;
    let ratios = [
        ("1:1", 1.0f64),
        ("16:9", 16.0 / 9.0),
        ("4:3", 4.0 / 3.0),
        ("3:2", 1.5),
        ("2:3", 2.0 / 3.0),
        ("3:4", 0.75),
        ("9:16", 9.0 / 16.0),
        ("21:9", 21.0 / 9.0),
    ];
    ratios
        .into_iter()
        .min_by(|(_, a), (_, b)| ((*a - target).abs()).partial_cmp(&((*b - target).abs())).unwrap_or(std::cmp::Ordering::Equal))
        .map(|(label, _)| label)
        .unwrap_or("1:1")
}

fn size_short_side(size: &str) -> Option<u32> {
    // Video resolution tiers are named after the short side: 720x1280 is
    // 720p, 1080x1920 is 1080p. Using the height would mislabel vertical clips.
    let (w, h) = size.trim().split_once('x')?;
    Some(w.parse::<u32>().ok()?.min(h.parse::<u32>().ok()?))
}

pub(super) fn minimax_resolution_for_size(size: &str) -> &'static str {
    if size_short_side(size).is_some_and(|side| side >= 1080) { "1080P" } else { "768P" }
}

pub(super) fn volc_resolution_for_size(size: &str) -> &'static str {
    match size_short_side(size) {
        Some(side) if side >= 1080 => "1080p",
        Some(side) if side >= 720 => "720p",
        _ => "480p",
    }
}

pub(super) fn minimax_error(payload: &Value, label: &str) -> Option<(String, String)> {
    let raw = payload.pointer("/base_resp/status_code")?;
    let code = raw.as_i64().or_else(|| raw.as_str().and_then(|value| value.parse().ok()))?;
    if code == 0 {
        return None;
    }
    let message = payload.pointer("/base_resp/status_msg").and_then(Value::as_str).unwrap_or("未知错误");
    let status = match code {
        1004 | 2049 => "unauthorized",
        1002 => "rate_limited",
        1008 => "insufficient_balance",
        1026 | 1027 => "content_blocked",
        _ => "http_error",
    };
    Some((status.into(), format!("MiniMax {label}返回错误 {code}：{}", clean_text(message, 160))))
}

pub(super) async fn download_generated_url(
    client: &reqwest::Client,
    url: &str,
    label: &str,
    timeout_secs: u64,
) -> std::result::Result<Vec<u8>, (String, String)> {
    if !valid_http_url(url) {
        return Err(("invalid_response".into(), format!("{label}的 URL 不是有效的 http(s) 地址。")));
    }
    // Generated-file URLs are provider-hosted (often presigned). Do not leak
    // the API key to a download URL by attaching Authorization here.
    let response = match client.get(url).header("Accept", "*/*").send().await {
        Ok(response) => response,
        Err(err) => return Err(media_request_failure(err, label, timeout_secs)),
    };
    if !response.status().is_success() {
        return Err(media_http_failure(response, label).await);
    }
    if response.content_length().is_some_and(|len| len as usize > MAX_GENERATED_MEDIA_BYTES) {
        return Err(("invalid_response".into(), format!("{label}内容超过 192MB 上限，已拒绝保存。")));
    }
    match response.bytes().await {
        Ok(bytes) if !bytes.is_empty() && bytes.len() <= MAX_GENERATED_MEDIA_BYTES => Ok(bytes.to_vec()),
        Ok(_) => Err(("invalid_response".into(), format!("{label}内容为空或超过 192MB 上限。"))),
        Err(err) => Err(media_request_failure(err, label, timeout_secs)),
    }
}

fn decode_base64_image(encoded: &str) -> std::result::Result<Vec<u8>, (String, String)> {
    use base64::Engine as _;
    let raw = encoded.trim();
    let raw = raw.strip_prefix("data:").and_then(|rest| rest.split_once("base64,").map(|(_, body)| body)).unwrap_or(raw);
    base64::engine::general_purpose::STANDARD
        .decode(raw)
        .map_err(|_| ("invalid_response".into(), "响应里的 base64 图片无法解码。".into()))
}

async fn bytes_from_image_item(
    item: &Value,
    client: &reqwest::Client,
    label: &str,
    timeout_secs: u64,
) -> std::result::Result<Vec<u8>, (String, String)> {
    if let Some(encoded) = item
        .get("b64_json")
        .or_else(|| item.get("image_base64"))
        .and_then(Value::as_str)
    {
        return decode_base64_image(encoded);
    }
    if let Some(url) = item
        .get("url")
        .or_else(|| item.get("image_url"))
        .and_then(Value::as_str)
    {
        return download_generated_url(client, url, label, timeout_secs).await;
    }
    Err(("invalid_response".into(), "响应条目没有 b64_json / image_base64 / url。".into()))
}

async fn finish_generated_image(
    service: &StudioService,
    cfg: &ImageModelConfig,
    bytes: Vec<u8>,
    started: Instant,
    prompt: &str,
) -> GeneratedMediaResult {
    if bytes.is_empty() || bytes.len() > MAX_GENERATED_MEDIA_BYTES {
        return generation_failure(blank_generated(), started, "invalid_response".into(), "生成图片为空或超过 192MB 上限。".into());
    }
    let Some((ext, width, height)) = inspect_generated_image(&bytes) else {
        return generation_failure(blank_generated(), started, "invalid_response".into(), "返回内容不是可识别的 PNG / JPEG / WebP 图片。".into());
    };
    let folder = service.root.join("generated");
    if let Err(err) = fs::create_dir_all(&folder) {
        return generation_failure(blank_generated(), started, "save_failed".into(), format!("无法创建生成文件目录：{err}"));
    }
    let temp_path = folder.join(format!("image-{}.{}", uuid::Uuid::new_v4().simple(), ext));
    if let Err(err) = fs::write(&temp_path, &bytes) {
        return generation_failure(blank_generated(), started, "save_failed".into(), format!("无法保存生成图片到工作区：{err}"));
    }
    let base_meta = cfg.base_url.trim().trim_end_matches('/').to_string();
    let license = format!("AI 生成（模型 {}；请核对服务商条款与平台 AI 标识要求）", cfg.model.trim());
    let ingested = service.ingest_asset(IngestAssetRequest {
        path: temp_path.clone(),
        name: Some(format!("AI 生图 · {}", clean_text(prompt, 20))),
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
                json!({"protocol": protocol_name(&cfg.protocol), "model": cfg.model.trim(), "size": cfg.size, "bytes": asset.bytes, "elapsed_ms": elapsed_ms}),
            );
            let mut result = blank_generated();
            result.ok = true;
            result.status = "generated".into();
            result.detail = format!(
                "已生成并登记到素材库：{}×{}，{} 字节{}。素材带有「AI生成」标签与许可说明；请人工检查内容、服务商条款与平台 AI 标识要求。",
                width, height, asset.bytes,
                if ingested.deduplicated { "（与已有素材相同，沿用原素材）" } else { "" }
            );
            result.asset = Some(asset);
            result.elapsed_ms = elapsed_ms;
            result
        }
        Err(err) => generation_failure(blank_generated(), started, "save_failed".into(), format!("收到生成图片，但登记到素材库失败：{err}")),
    }
}

async fn finish_generated_video(
    service: &StudioService,
    cfg: &VideoModelConfig,
    bytes: Vec<u8>,
    remote_id: String,
    started: Instant,
    prompt: &str,
) -> GeneratedMediaResult {
    let mut result = blank_generated();
    result.remote_id = Some(remote_id.clone());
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
    let base_meta = cfg.base_url.trim().trim_end_matches('/').to_string();
    let license = format!("AI 生成（模型 {}；请核对服务商条款与平台 AI 标识要求）", cfg.model.trim());
    let ingested = service.ingest_asset(IngestAssetRequest {
        path: temp_path.clone(),
        name: Some(format!("AI 生视频 · {}", clean_text(prompt, 20))),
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
                json!({"protocol": protocol_name(&cfg.protocol), "model": cfg.model.trim(), "seconds": cfg.seconds, "size": cfg.size, "remote_id": remote_id, "bytes": asset.bytes, "elapsed_ms": elapsed_ms}),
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

fn failure_with_remote(started: Instant, remote_id: Option<String>, status: String, detail: String) -> GeneratedMediaResult {
    let mut result = blank_generated();
    result.remote_id = remote_id;
    generation_failure(result, started, status, detail)
}

pub(super) async fn generate_provider_image(
    service: &StudioService,
    cfg: &ImageModelConfig,
    request: &GenerateMediaRequest,
) -> GeneratedMediaResult {
    let started = Instant::now();
    let label = "生图模型";
    let key = match media_precheck(&request.prompt, cfg.enabled, &cfg.base_url, &cfg.model, &cfg.api_key_env, label) {
        Ok(key) => key,
        Err((status, detail)) => return generation_failure(blank_generated(), started, status, detail),
    };
    let timeout = cfg.timeout_secs.clamp(10, 900);
    let client = match media_client(timeout) {
        Ok(client) => client,
        Err((status, detail)) => return generation_failure(blank_generated(), started, status, detail),
    };
    let base = cfg.base_url.trim().trim_end_matches('/');
    let prompt = request.prompt.trim();
    match cfg.protocol {
        ImageProtocol::MiniMaxImage => {
            let url = format!("{base}/image_generation");
            let body = json!({
                "model": cfg.model.trim(), "prompt": prompt, "aspect_ratio": aspect_ratio_from_size(&cfg.size),
                "n": 1, "response_format": "url", "prompt_optimizer": true,
            });
            let response = match client.post(&url).bearer_auth(&key).header("Accept", "application/json").json(&body).send().await {
                Ok(response) => response,
                Err(err) => { let (s, d) = media_request_failure(err, label, timeout); return generation_failure(blank_generated(), started, s, d); }
            };
            if !response.status().is_success() {
                let (s, d) = media_http_failure(response, label).await;
                return generation_failure(blank_generated(), started, s, d);
            }
            let payload: Value = match response.json().await {
                Ok(value) => value,
                Err(_) => return generation_failure(blank_generated(), started, "invalid_response".into(), "MiniMax 生图响应不是可解析的 JSON。".into()),
            };
            if let Some((s, d)) = minimax_error(&payload, label) {
                return generation_failure(blank_generated(), started, s, d);
            }
            let item = if let Some(url) = payload.pointer("/data/image_urls/0").and_then(Value::as_str) {
                json!({"url": url})
            } else if let Some(b64) = payload.pointer("/data/image_base64/0").and_then(Value::as_str) {
                json!({"b64_json": b64})
            } else {
                return generation_failure(blank_generated(), started, "invalid_response".into(), "MiniMax 图像响应缺少 data.image_urls / data.image_base64。".into());
            };
            match bytes_from_image_item(&item, &client, "生成图片下载", timeout).await {
                Ok(bytes) => finish_generated_image(service, cfg, bytes, started, prompt).await,
                Err((s, d)) => generation_failure(blank_generated(), started, s, d),
            }
        }
        ImageProtocol::VolcImage => {
            let url = format!("{base}/images/generations");
            let body = json!({
                "model": cfg.model.trim(), "prompt": prompt, "size": cfg.size.trim(), "response_format": "url",
            });
            let response = match client.post(&url).bearer_auth(&key).header("Accept", "application/json").json(&body).send().await {
                Ok(response) => response,
                Err(err) => { let (s, d) = media_request_failure(err, label, timeout); return generation_failure(blank_generated(), started, s, d); }
            };
            if !response.status().is_success() {
                let (s, d) = media_http_failure(response, label).await;
                return generation_failure(blank_generated(), started, s, d);
            }
            let payload: Value = match response.json().await {
                Ok(value) => value,
                Err(_) => return generation_failure(blank_generated(), started, "invalid_response".into(), "方舟生图响应不是可解析的 JSON。".into()),
            };
            let Some(item) = payload.get("data").and_then(Value::as_array).and_then(|items| items.first()) else {
                if let Some(message) = payload.pointer("/error/message").and_then(Value::as_str) {
                    return generation_failure(blank_generated(), started, "http_error".into(), format!("服务返回：{}", clean_text(message, 180)));
                }
                return generation_failure(blank_generated(), started, "invalid_response".into(), "方舟生图响应缺少 data[0]。".into());
            };
            match bytes_from_image_item(item, &client, "生成图片下载", timeout).await {
                Ok(bytes) => finish_generated_image(service, cfg, bytes, started, prompt).await,
                Err((s, d)) => generation_failure(blank_generated(), started, s, d),
            }
        }
        ImageProtocol::QwenImage => {
            let url = format!("{base}/services/aigc/text2image/image-synthesis");
            let body = json!({
                "model": cfg.model.trim(), "input": {"prompt": prompt},
                "parameters": {"size": cfg.size.trim().replace('x', "*"), "n": 1},
            });
            let response = match client.post(&url).bearer_auth(&key).header("X-DashScope-Async", "enable").header("Accept", "application/json").json(&body).send().await {
                Ok(response) => response,
                Err(err) => { let (s, d) = media_request_failure(err, "千问生图", timeout); return generation_failure(blank_generated(), started, s, d); }
            };
            if !response.status().is_success() {
                let (s, d) = media_http_failure(response, "千问生图").await;
                return generation_failure(blank_generated(), started, s, d);
            }
            let mut payload: Value = match response.json().await {
                Ok(value) => value,
                Err(_) => return generation_failure(blank_generated(), started, "invalid_response".into(), "千问生图响应不是可解析的 JSON。".into()),
            };
            let Some(task_id) = payload.pointer("/output/task_id").and_then(value_id) else {
                let message = payload.get("message").and_then(Value::as_str).or_else(|| payload.pointer("/output/message").and_then(Value::as_str));
                return generation_failure(blank_generated(), started, "invalid_response".into(), format!("千问生图响应缺少 output.task_id。{}", message.map(|m| format!("服务信息：{}", clean_text(m, 160))).unwrap_or_default()));
            };
            let deadline = started + Duration::from_secs(timeout);
            let poll_url = format!("{base}/tasks/{task_id}");
            let mut last_status = payload.pointer("/output/task_status").and_then(Value::as_str).unwrap_or("PENDING").to_string();
            loop {
                match last_status.to_ascii_uppercase().as_str() {
                    "SUCCEEDED" => {
                        let image_url = payload.pointer("/output/results/0/url").and_then(Value::as_str)
                            .or_else(|| payload.pointer("/output/choices/0/message/content/0/image").and_then(Value::as_str));
                        let Some(image_url) = image_url else {
                            return generation_failure(blank_generated(), started, "invalid_response".into(), "千问生图任务已成功，但响应里没有图片 URL。".into());
                        };
                        return match download_generated_url(&client, image_url, "生成图片下载", timeout).await {
                            Ok(bytes) => finish_generated_image(service, cfg, bytes, started, prompt).await,
                            Err((s, d)) => generation_failure(blank_generated(), started, s, d),
                        };
                    }
                    "FAILED" | "CANCELLED" | "CANCELED" | "UNKNOWN" => {
                        let message = payload.pointer("/output/message").and_then(Value::as_str).or_else(|| payload.get("message").and_then(Value::as_str)).map(|m| clean_text(m, 160)).unwrap_or_default();
                        return generation_failure(blank_generated(), started, "generation_failed".into(), format!("千问生图任务 {task_id} 未成功（{last_status}）。{message}"));
                    }
                    _ => {}
                }
                if Instant::now() >= deadline {
                    return generation_failure(blank_generated(), started, "timeout".into(), format!("千问生图任务 {task_id} 在 {timeout} 秒内未完成（最后状态：{last_status}）；没有自动重试或重复提交。"));
                }
                tokio::time::sleep(poll_delay(started)).await;
                let poll = match client.get(&poll_url).bearer_auth(&key).header("Accept", "application/json").send().await {
                    Ok(response) => response,
                    Err(err) => { let (s, d) = media_request_failure(err, "千问生图任务查询", timeout); return generation_failure(blank_generated(), started, s, d); }
                };
                if !poll.status().is_success() {
                    let (s, d) = media_http_failure(poll, "千问生图任务查询").await;
                    return generation_failure(blank_generated(), started, s, d);
                }
                payload = match poll.json().await {
                    Ok(value) => value,
                    Err(_) => return generation_failure(blank_generated(), started, "invalid_response".into(), "千问生图任务查询返回了无法解析的 JSON。".into()),
                };
                last_status = payload.pointer("/output/task_status").and_then(Value::as_str).unwrap_or("").to_string();
            }
        }
        ImageProtocol::OpenAiImages => generate_image_impl(service, cfg, request).await,
    }
}

pub(super) async fn generate_provider_video(
    service: &StudioService,
    cfg: &VideoModelConfig,
    request: &GenerateMediaRequest,
) -> GeneratedMediaResult {
    let started = Instant::now();
    let label = "视频模型";
    let key = match media_precheck(&request.prompt, cfg.enabled, &cfg.base_url, &cfg.model, &cfg.api_key_env, label) {
        Ok(key) => key,
        Err((status, detail)) => return generation_failure(blank_generated(), started, status, detail),
    };
    let timeout = cfg.timeout_secs.clamp(10, 3600);
    let client = match media_client(timeout.min(90)) {
        Ok(client) => client,
        Err((status, detail)) => return generation_failure(blank_generated(), started, status, detail),
    };
    let base = cfg.base_url.trim().trim_end_matches('/');
    let prompt = request.prompt.trim();
    match cfg.protocol {
        VideoProtocol::MiniMaxVideo => {
            let create_url = format!("{base}/video_generation");
            let body = json!({
                "model": cfg.model.trim(), "prompt": prompt, "duration": cfg.seconds,
                "resolution": minimax_resolution_for_size(&cfg.size), "prompt_optimizer": true,
            });
            let response = match client.post(&create_url).bearer_auth(&key).header("Accept", "application/json").json(&body).send().await {
                Ok(response) => response,
                Err(err) => { let (s, d) = media_request_failure(err, "MiniMax 视频", timeout); return generation_failure(blank_generated(), started, s, d); }
            };
            if !response.status().is_success() {
                let (s, d) = media_http_failure(response, "MiniMax 视频").await;
                return generation_failure(blank_generated(), started, s, d);
            }
            let payload: Value = match response.json().await {
                Ok(value) => value,
                Err(_) => return generation_failure(blank_generated(), started, "invalid_response".into(), "MiniMax 视频响应不是可解析的 JSON。".into()),
            };
            if let Some((s, d)) = minimax_error(&payload, "视频") {
                return generation_failure(blank_generated(), started, s, d);
            }
            let Some(task_id) = payload.get("task_id").and_then(value_id) else {
                return generation_failure(blank_generated(), started, "invalid_response".into(), "MiniMax 视频响应缺少 task_id。".into());
            };
            let deadline = started + Duration::from_secs(timeout);
            let poll_url = format!("{base}/query/video_generation");
            loop {
                if Instant::now() >= deadline {
                    return failure_with_remote(started, Some(task_id.clone()), "timeout".into(), format!("MiniMax 视频任务 {task_id} 在 {timeout} 秒内未完成；未自动重试或重复提交。"));
                }
                tokio::time::sleep(poll_delay(started)).await;
                let poll = match client.get(&poll_url).query(&[("task_id", task_id.as_str())]).bearer_auth(&key).header("Accept", "application/json").send().await {
                    Ok(response) => response,
                    Err(err) => { let (s, d) = media_request_failure(err, "MiniMax 视频任务查询", timeout); return failure_with_remote(started, Some(task_id), s, d); }
                };
                if !poll.status().is_success() {
                    let (s, d) = media_http_failure(poll, "MiniMax 视频任务查询").await;
                    return failure_with_remote(started, Some(task_id), s, d);
                }
                let state: Value = match poll.json().await {
                    Ok(value) => value,
                    Err(_) => return failure_with_remote(started, Some(task_id), "invalid_response".into(), "MiniMax 任务查询返回了无法解析的 JSON。".into()),
                };
                if let Some((s, d)) = minimax_error(&state, "视频任务查询") {
                    return failure_with_remote(started, Some(task_id), s, d);
                }
                let status = state.get("status").and_then(Value::as_str).unwrap_or("").to_ascii_lowercase();
                match status.as_str() {
                    "success" => {
                        let Some(file_id) = state.get("file_id").and_then(value_id) else {
                            return failure_with_remote(started, Some(task_id), "invalid_response".into(), "MiniMax 任务成功但缺少 file_id。".into());
                        };
                        let retrieve = match client.get(format!("{base}/files/retrieve")).query(&[("file_id", file_id.as_str())]).bearer_auth(&key).header("Accept", "application/json").send().await {
                            Ok(response) => response,
                            Err(err) => { let (s, d) = media_request_failure(err, "MiniMax 文件获取", timeout); return failure_with_remote(started, Some(task_id), s, d); }
                        };
                        if !retrieve.status().is_success() {
                            let (s, d) = media_http_failure(retrieve, "MiniMax 文件获取").await;
                            return failure_with_remote(started, Some(task_id), s, d);
                        }
                        let file: Value = match retrieve.json().await {
                            Ok(value) => value,
                            Err(_) => return failure_with_remote(started, Some(task_id), "invalid_response".into(), "MiniMax 文件响应不是可解析的 JSON。".into()),
                        };
                        if let Some((s, d)) = minimax_error(&file, "文件获取") {
                            return failure_with_remote(started, Some(task_id), s, d);
                        }
                        let Some(download_url) = file.pointer("/file/download_url").and_then(Value::as_str) else {
                            return failure_with_remote(started, Some(task_id), "invalid_response".into(), "MiniMax 文件响应缺少 file.download_url。".into());
                        };
                        return match download_generated_url(&client, download_url, "视频下载", timeout).await {
                            Ok(bytes) => finish_generated_video(service, cfg, bytes, task_id, started, prompt).await,
                            Err((s, d)) => failure_with_remote(started, Some(task_id), s, d),
                        };
                    }
                    "fail" => {
                        let msg = state.pointer("/base_resp/status_msg").and_then(Value::as_str).map(|m| clean_text(m, 160)).unwrap_or_default();
                        return failure_with_remote(started, Some(task_id.clone()), "generation_failed".into(), format!("MiniMax 视频任务 {task_id} 未成功（Fail）。{msg}"));
                    }
                    _ => {}
                }
            }
        }
        VideoProtocol::VolcVideo => {
            let create_url = format!("{base}/contents/generations/tasks");
            let body = json!({
                "model": cfg.model.trim(), "content": [{"type": "text", "text": prompt}],
                "duration": cfg.seconds, "ratio": aspect_ratio_from_size(&cfg.size), "resolution": volc_resolution_for_size(&cfg.size),
            });
            let response = match client.post(&create_url).bearer_auth(&key).header("Accept", "application/json").json(&body).send().await {
                Ok(response) => response,
                Err(err) => { let (s, d) = media_request_failure(err, "方舟视频", timeout); return generation_failure(blank_generated(), started, s, d); }
            };
            if !response.status().is_success() {
                let (s, d) = media_http_failure(response, "方舟视频").await;
                return generation_failure(blank_generated(), started, s, d);
            }
            let payload: Value = match response.json().await {
                Ok(value) => value,
                Err(_) => return generation_failure(blank_generated(), started, "invalid_response".into(), "方舟视频响应不是可解析的 JSON。".into()),
            };
            let Some(remote_id) = payload.get("id").and_then(value_id) else {
                return generation_failure(blank_generated(), started, "invalid_response".into(), "方舟视频响应缺少任务 id。".into());
            };
            let deadline = started + Duration::from_secs(timeout);
            let poll_url = format!("{base}/contents/generations/tasks/{remote_id}");
            loop {
                if Instant::now() >= deadline {
                    return failure_with_remote(started, Some(remote_id.clone()), "timeout".into(), format!("视频任务 {remote_id} 在 {timeout} 秒内未完成；未自动重试或重复提交。"));
                }
                tokio::time::sleep(poll_delay(started)).await;
                let poll = match client.get(&poll_url).bearer_auth(&key).header("Accept", "application/json").send().await {
                    Ok(response) => response,
                    Err(err) => { let (s, d) = media_request_failure(err, "视频任务查询", timeout); return failure_with_remote(started, Some(remote_id), s, d); }
                };
                if !poll.status().is_success() {
                    let (s, d) = media_http_failure(poll, "视频任务查询").await;
                    return failure_with_remote(started, Some(remote_id), s, d);
                }
                let state: Value = match poll.json().await {
                    Ok(value) => value,
                    Err(_) => return failure_with_remote(started, Some(remote_id), "invalid_response".into(), "方舟任务查询返回了无法解析的 JSON。".into()),
                };
                let status = state.get("status").and_then(Value::as_str).unwrap_or("").to_ascii_lowercase();
                match status.as_str() {
                    "succeeded" | "completed" | "success" => {
                        let video_url = state.pointer("/content/video_url").and_then(Value::as_str).or_else(|| state.get("video_url").and_then(Value::as_str));
                        let Some(video_url) = video_url else {
                            return failure_with_remote(started, Some(remote_id), "invalid_response".into(), "视频任务已成功但响应缺少 content.video_url。".into());
                        };
                        return match download_generated_url(&client, video_url, "视频下载", timeout).await {
                            Ok(bytes) => finish_generated_video(service, cfg, bytes, remote_id, started, prompt).await,
                            Err((s, d)) => failure_with_remote(started, Some(remote_id), s, d),
                        };
                    }
                    "failed" | "cancelled" | "canceled" | "expired" => {
                        let msg = state.pointer("/error/message").and_then(Value::as_str).or_else(|| state.get("error").and_then(Value::as_str)).map(|m| clean_text(m, 160)).unwrap_or_default();
                        return failure_with_remote(started, Some(remote_id), "generation_failed".into(), format!("方舟视频任务未成功（{status}）。{msg}"));
                    }
                    _ => {}
                }
            }
        }
        VideoProtocol::QwenVideo => {
            let create_url = format!("{base}/services/aigc/video-generation/video-synthesis");
            let body = json!({
                "model": cfg.model.trim(), "input": {"prompt": prompt},
                "parameters": {"size": cfg.size.trim().replace('x', "*"), "duration": cfg.seconds},
            });
            let response = match client.post(&create_url).bearer_auth(&key).header("X-DashScope-Async", "enable").header("Accept", "application/json").json(&body).send().await {
                Ok(response) => response,
                Err(err) => { let (s, d) = media_request_failure(err, "千问视频", timeout); return generation_failure(blank_generated(), started, s, d); }
            };
            if !response.status().is_success() {
                let (s, d) = media_http_failure(response, "千问视频").await;
                return generation_failure(blank_generated(), started, s, d);
            }
            let payload: Value = match response.json().await {
                Ok(value) => value,
                Err(_) => return generation_failure(blank_generated(), started, "invalid_response".into(), "千问视频响应不是可解析的 JSON。".into()),
            };
            let Some(task_id) = payload.pointer("/output/task_id").and_then(value_id) else {
                return generation_failure(blank_generated(), started, "invalid_response".into(), "千问视频响应缺少 output.task_id。".into());
            };
            let deadline = started + Duration::from_secs(timeout);
            let poll_url = format!("{base}/tasks/{task_id}");
            loop {
                if Instant::now() >= deadline {
                    return failure_with_remote(started, Some(task_id.clone()), "timeout".into(), format!("千问视频任务 {task_id} 在 {timeout} 秒内未完成；未自动重试或重复提交。"));
                }
                tokio::time::sleep(poll_delay(started)).await;
                let poll = match client.get(&poll_url).bearer_auth(&key).header("Accept", "application/json").send().await {
                    Ok(response) => response,
                    Err(err) => { let (s, d) = media_request_failure(err, "千问视频任务查询", timeout); return failure_with_remote(started, Some(task_id), s, d); }
                };
                if !poll.status().is_success() {
                    let (s, d) = media_http_failure(poll, "千问视频任务查询").await;
                    return failure_with_remote(started, Some(task_id), s, d);
                }
                let state: Value = match poll.json().await {
                    Ok(value) => value,
                    Err(_) => return failure_with_remote(started, Some(task_id), "invalid_response".into(), "千问任务查询返回了无法解析的 JSON。".into()),
                };
                let status = state.pointer("/output/task_status").and_then(Value::as_str).unwrap_or("").to_ascii_uppercase();
                match status.as_str() {
                    "SUCCEEDED" => {
                        let video_url = state.pointer("/output/video_url").and_then(Value::as_str).or_else(|| state.pointer("/output/video_urls/0").and_then(Value::as_str));
                        let Some(video_url) = video_url else {
                            return failure_with_remote(started, Some(task_id), "invalid_response".into(), "千问视频任务已成功但响应缺少 output.video_url。".into());
                        };
                        return match download_generated_url(&client, video_url, "视频下载", timeout).await {
                            Ok(bytes) => finish_generated_video(service, cfg, bytes, task_id, started, prompt).await,
                            Err((s, d)) => failure_with_remote(started, Some(task_id), s, d),
                        };
                    }
                    "FAILED" | "CANCELLED" | "CANCELED" | "UNKNOWN" => {
                        let msg = state.pointer("/output/message").and_then(Value::as_str).or_else(|| state.get("message").and_then(Value::as_str)).map(|m| clean_text(m, 160)).unwrap_or_default();
                        return failure_with_remote(started, Some(task_id.clone()), "generation_failed".into(), format!("千问视频任务 {task_id} 未成功（{status}）。{msg}"));
                    }
                    _ => {}
                }
            }
        }
        VideoProtocol::OpenAiVideos => generate_video_impl(service, cfg, request).await,
    }
}

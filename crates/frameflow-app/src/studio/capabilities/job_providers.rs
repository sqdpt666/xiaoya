//! Resumable video-generation protocol operations used by the persistent job
//! runner (`jobs.rs`): submit once, then poll a known remote task id and
//! download the finished file. Each poll step is a single HTTP round-trip so a
//! process restart can continue where it stopped, without re-submitting.

use super::*;
use frameflow_core::config::VideoProtocol;
use providers::{
    aspect_ratio_from_size, download_generated_url, minimax_error, minimax_resolution_for_size,
    value_id, volc_resolution_for_size,
};

pub(super) fn video_protocol_key(protocol: VideoProtocol) -> &'static str {
    match protocol {
        VideoProtocol::OpenAiVideos => "openai_videos",
        VideoProtocol::MiniMaxVideo => "minimax_video",
        VideoProtocol::VolcVideo => "volc_video",
        VideoProtocol::QwenVideo => "qwen_video",
    }
}

pub(super) fn parse_video_protocol(key: &str) -> Option<VideoProtocol> {
    serde_json::from_value(Value::String(key.to_string())).ok()
}

pub(super) enum VideoPoll {
    Pending { state: String },
    /// The remote task finished. `url` is a provider-hosted download URL that
    /// must NOT receive the API key; `auth` means the content endpoint on the
    /// configured base URL (OpenAI Videos) needs the bearer key.
    Ready { url: Option<String>, auth: bool },
    Failed { status: String, detail: String },
}

fn invalid_response(detail: &str) -> (String, String) {
    ("invalid_response".into(), detail.to_string())
}

fn parse_json(payload: String, label: &str) -> std::result::Result<Value, (String, String)> {
    serde_json::from_str(&payload)
        .map_err(|_| invalid_response(&format!("{label}返回了无法解析的 JSON。")))
}

/// Options that make a generated clip follow a plan instead of leaving it
/// to chance. Every field is optional; a protocol only sends the ones it
/// supports natively, and nothing is silently added to protocols without them.
pub(super) struct VideoSubmitOptions {
    /// Fixed seed (Volcengine / Qwen gateways that accept it).
    pub seed: Option<u64>,
    /// First frame as a data URL (image-to-video).
    pub first_frame: Option<String>,
    /// Last frame as a data URL (first/last-frame generation).
    pub last_frame: Option<String>,
    /// Negative prompt for protocols with a native field.
    pub negative_prompt: Option<String>,
    /// Keep the prompt exactly as written: disables the provider's prompt
    /// rewriting so shot size, camera and action beats survive.
    pub precise: bool,
}

impl Default for VideoSubmitOptions {
    fn default() -> Self {
        Self {
            seed: None,
            first_frame: None,
            last_frame: None,
            negative_prompt: None,
            precise: false,
        }
    }
}

/// Submit exactly one remote video task. The returned id must be persisted by
/// the caller before polling; the caller never calls this again for the same
/// job once an id (or unknown outcome) exists.
pub(super) async fn submit_video(
    client: &reqwest::Client,
    cfg: &VideoModelConfig,
    key: &str,
    prompt: &str,
    size: &str,
    seconds: u32,
    options: &VideoSubmitOptions,
) -> std::result::Result<String, (String, String)> {
    let base = cfg.base_url.trim().trim_end_matches('/');
    let timeout = cfg.timeout_secs.clamp(10, 3600);
    match cfg.protocol {
        VideoProtocol::OpenAiVideos => {
            let body = json!({
                "model": cfg.model.trim(), "prompt": prompt,
                "seconds": seconds.to_string(), "size": size,
            });
            let response = client
                .post(format!("{base}/videos"))
                .bearer_auth(key)
                .header("Accept", "application/json")
                .json(&body)
                .send()
                .await
                .map_err(|err| media_request_failure(err, "视频模型", timeout))?;
            if !response.status().is_success() {
                return Err(media_http_failure(response, "视频模型").await);
            }
            let payload = parse_json(response.text().await.unwrap_or_default(), "视频服务")?;
            payload
                .get("id")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|id| !id.is_empty())
                .map(str::to_string)
                .ok_or_else(|| invalid_response("视频任务响应缺少 id，无法轮询结果。"))
        }
        VideoProtocol::MiniMaxVideo => {
            let mut body = json!({
                "model": cfg.model.trim(), "prompt": prompt, "duration": seconds,
                "resolution": minimax_resolution_for_size(size),
                // The optimizer rewrites the prompt; keep it only when no shot
                // plan was given so camera/action instructions stay intact.
                "prompt_optimizer": !options.precise,
            });
            if let Some(first) = &options.first_frame {
                body["first_frame_image"] = json!(first);
            }
            if let Some(last) = &options.last_frame {
                body["last_frame_image"] = json!(last);
            }
            let response = client
                .post(format!("{base}/video_generation"))
                .bearer_auth(key)
                .header("Accept", "application/json")
                .json(&body)
                .send()
                .await
                .map_err(|err| media_request_failure(err, "MiniMax 视频", timeout))?;
            if !response.status().is_success() {
                return Err(media_http_failure(response, "MiniMax 视频").await);
            }
            let payload = parse_json(response.text().await.unwrap_or_default(), "MiniMax 视频")?;
            if let Some(err) = minimax_error(&payload, "视频") {
                return Err(err);
            }
            payload
                .get("task_id")
                .and_then(value_id)
                .ok_or_else(|| invalid_response("MiniMax 视频响应缺少 task_id。"))
        }
        VideoProtocol::VolcVideo => {
            let mut content = Vec::new();
            // Keyframes are exclusive with reference images on this protocol;
            // when frames are given the ratio follows the first frame.
            if let Some(first) = &options.first_frame {
                content.push(json!({"type": "image_url", "image_url": {"url": first}, "role": "first_frame"}));
            }
            if let Some(last) = &options.last_frame {
                content.push(json!({"type": "image_url", "image_url": {"url": last}, "role": "last_frame"}));
            }
            content.push(json!({"type": "text", "text": prompt}));
            let mut body = json!({
                "model": cfg.model.trim(), "content": content,
                "duration": seconds,
                "ratio": if options.first_frame.is_some() { "adaptive" } else { aspect_ratio_from_size(size) },
                "resolution": volc_resolution_for_size(size),
                "watermark": false,
            });
            if let Some(seed) = options.seed {
                body["seed"] = json!(seed);
            }
            let response = client
                .post(format!("{base}/contents/generations/tasks"))
                .bearer_auth(key)
                .header("Accept", "application/json")
                .json(&body)
                .send()
                .await
                .map_err(|err| media_request_failure(err, "方舟视频", timeout))?;
            if !response.status().is_success() {
                return Err(media_http_failure(response, "方舟视频").await);
            }
            let payload = parse_json(response.text().await.unwrap_or_default(), "方舟视频")?;
            payload
                .get("id")
                .and_then(value_id)
                .ok_or_else(|| invalid_response("方舟视频响应缺少任务 id。"))
        }
        VideoProtocol::QwenVideo => {
            // Wan 3.x takes frames in `input.media`; Wan 2.x uses dedicated
            // first/last frame fields and `img_url` for a single first frame.
            let modern = {
                let model = cfg.model.trim().to_ascii_lowercase();
                model.starts_with("wan3") || model.starts_with("happywan")
            };
            let mut input = json!({"prompt": prompt});
            let mut media = Vec::new();
            match (&options.first_frame, &options.last_frame) {
                (Some(first), Some(last)) if modern => {
                    media.push(json!({"type": "first_frame", "url": first}));
                    media.push(json!({"type": "last_frame", "url": last}));
                }
                (Some(first), Some(last)) => {
                    input["first_frame_url"] = json!(first);
                    input["last_frame_url"] = json!(last);
                }
                (Some(first), None) => {
                    if modern {
                        media.push(json!({"type": "first_frame", "url": first}));
                    } else {
                        input["img_url"] = json!(first);
                    }
                }
                _ => {}
            }
            if !media.is_empty() {
                input["media"] = json!(media);
            }
            if let Some(negative) = &options.negative_prompt {
                input["negative_prompt"] = json!(negative);
            }
            let mut parameters = json!({"size": size.trim().replace('x', "*"), "duration": seconds});
            parameters["watermark"] = json!(false);
            if !modern {
                parameters["prompt_extend"] = json!(!options.precise);
            }
            if let Some(seed) = options.seed {
                parameters["seed"] = json!(seed);
            }
            let body = json!({
                "model": cfg.model.trim(), "input": input, "parameters": parameters,
            });
            let response = client
                .post(format!("{base}/services/aigc/video-generation/video-synthesis"))
                .bearer_auth(key)
                .header("X-DashScope-Async", "enable")
                .header("Accept", "application/json")
                .json(&body)
                .send()
                .await
                .map_err(|err| media_request_failure(err, "千问视频", timeout))?;
            if !response.status().is_success() {
                return Err(media_http_failure(response, "千问视频").await);
            }
            let payload = parse_json(response.text().await.unwrap_or_default(), "千问视频")?;
            payload
                .pointer("/output/task_id")
                .and_then(value_id)
                .ok_or_else(|| invalid_response("千问视频响应缺少 output.task_id。"))
        }
    }
}

/// One poll round-trip for a previously submitted remote task.
pub(super) async fn poll_video(
    client: &reqwest::Client,
    cfg: &VideoModelConfig,
    key: &str,
    remote_id: &str,
) -> VideoPoll {
    let base = cfg.base_url.trim().trim_end_matches('/');
    let timeout = cfg.timeout_secs.clamp(10, 3600);
    match cfg.protocol {
        VideoProtocol::OpenAiVideos => {
            let response = match client
                .get(format!("{base}/videos/{remote_id}"))
                .bearer_auth(key)
                .header("Accept", "application/json")
                .send()
                .await
            {
                Ok(response) => response,
                Err(err) => {
                    let (status, detail) = media_request_failure(err, "视频任务查询", timeout);
                    return VideoPoll::Failed { status, detail };
                }
            };
            if !response.status().is_success() {
                let (status, detail) = media_http_failure(response, "视频任务查询").await;
                return VideoPoll::Failed { status, detail };
            }
            let payload = match parse_json(response.text().await.unwrap_or_default(), "视频任务查询") {
                Ok(value) => value,
                Err((status, detail)) => return VideoPoll::Failed { status, detail },
            };
            let state = payload.get("status").and_then(Value::as_str).unwrap_or("").to_ascii_lowercase();
            match state.as_str() {
                "completed" | "succeeded" | "done" => VideoPoll::Ready { url: None, auth: true },
                "failed" | "error" | "cancelled" | "canceled" | "expired" => {
                    let message = payload
                        .pointer("/error/message")
                        .and_then(Value::as_str)
                        .map(|m| clean_text(m, 160))
                        .unwrap_or_default();
                    VideoPoll::Failed {
                        status: "generation_failed".into(),
                        detail: format!("视频任务 {remote_id} 未成功（{}）。{message}", if state.is_empty() { "unknown" } else { state.as_str() }),
                    }
                }
                _ => VideoPoll::Pending { state },
            }
        }
        VideoProtocol::MiniMaxVideo => {
            let response = match client
                .get(format!("{base}/query/video_generation"))
                .query(&[("task_id", remote_id)])
                .bearer_auth(key)
                .header("Accept", "application/json")
                .send()
                .await
            {
                Ok(response) => response,
                Err(err) => {
                    let (status, detail) = media_request_failure(err, "MiniMax 视频任务查询", timeout);
                    return VideoPoll::Failed { status, detail };
                }
            };
            if !response.status().is_success() {
                let (status, detail) = media_http_failure(response, "MiniMax 视频任务查询").await;
                return VideoPoll::Failed { status, detail };
            }
            let state = match parse_json(response.text().await.unwrap_or_default(), "MiniMax 任务查询") {
                Ok(value) => value,
                Err((status, detail)) => return VideoPoll::Failed { status, detail },
            };
            if let Some((status, detail)) = minimax_error(&state, "视频任务查询") {
                return VideoPoll::Failed { status, detail };
            }
            let status = state.get("status").and_then(Value::as_str).unwrap_or("").to_ascii_lowercase();
            match status.as_str() {
                "success" => {
                    let Some(file_id) = state.get("file_id").and_then(value_id) else {
                        return VideoPoll::Failed {
                            status: "invalid_response".into(),
                            detail: "MiniMax 任务成功但缺少 file_id。".into(),
                        };
                    };
                    let retrieve = match client
                        .get(format!("{base}/files/retrieve"))
                        .query(&[("file_id", file_id.as_str())])
                        .bearer_auth(key)
                        .header("Accept", "application/json")
                        .send()
                        .await
                    {
                        Ok(response) => response,
                        Err(err) => {
                            let (status, detail) = media_request_failure(err, "MiniMax 文件获取", timeout);
                            return VideoPoll::Failed { status, detail };
                        }
                    };
                    if !retrieve.status().is_success() {
                        let (status, detail) = media_http_failure(retrieve, "MiniMax 文件获取").await;
                        return VideoPoll::Failed { status, detail };
                    }
                    let file = match parse_json(retrieve.text().await.unwrap_or_default(), "MiniMax 文件响应") {
                        Ok(value) => value,
                        Err((status, detail)) => return VideoPoll::Failed { status, detail },
                    };
                    if let Some((status, detail)) = minimax_error(&file, "文件获取") {
                        return VideoPoll::Failed { status, detail };
                    }
                    match file.pointer("/file/download_url").and_then(Value::as_str) {
                        Some(url) => VideoPoll::Ready { url: Some(url.to_string()), auth: false },
                        None => VideoPoll::Failed {
                            status: "invalid_response".into(),
                            detail: "MiniMax 文件响应缺少 file.download_url。".into(),
                        },
                    }
                }
                "fail" => {
                    let message = state
                        .pointer("/base_resp/status_msg")
                        .and_then(Value::as_str)
                        .map(|m| clean_text(m, 160))
                        .unwrap_or_default();
                    VideoPoll::Failed {
                        status: "generation_failed".into(),
                        detail: format!("MiniMax 视频任务 {remote_id} 未成功（Fail）。{message}"),
                    }
                }
                _ => VideoPoll::Pending { state: status },
            }
        }
        VideoProtocol::VolcVideo => {
            let response = match client
                .get(format!("{base}/contents/generations/tasks/{remote_id}"))
                .bearer_auth(key)
                .header("Accept", "application/json")
                .send()
                .await
            {
                Ok(response) => response,
                Err(err) => {
                    let (status, detail) = media_request_failure(err, "视频任务查询", timeout);
                    return VideoPoll::Failed { status, detail };
                }
            };
            if !response.status().is_success() {
                let (status, detail) = media_http_failure(response, "视频任务查询").await;
                return VideoPoll::Failed { status, detail };
            }
            let state = match parse_json(response.text().await.unwrap_or_default(), "方舟任务查询") {
                Ok(value) => value,
                Err((status, detail)) => return VideoPoll::Failed { status, detail },
            };
            let status = state.get("status").and_then(Value::as_str).unwrap_or("").to_ascii_lowercase();
            match status.as_str() {
                "succeeded" | "completed" | "success" => {
                    let url = state
                        .pointer("/content/video_url")
                        .and_then(Value::as_str)
                        .or_else(|| state.get("video_url").and_then(Value::as_str));
                    match url {
                        Some(url) => VideoPoll::Ready { url: Some(url.to_string()), auth: false },
                        None => VideoPoll::Failed {
                            status: "invalid_response".into(),
                            detail: "视频任务已成功但响应缺少 content.video_url。".into(),
                        },
                    }
                }
                "failed" | "cancelled" | "canceled" | "expired" => {
                    let message = state
                        .pointer("/error/message")
                        .and_then(Value::as_str)
                        .or_else(|| state.get("error").and_then(Value::as_str))
                        .map(|m| clean_text(m, 160))
                        .unwrap_or_default();
                    VideoPoll::Failed {
                        status: "generation_failed".into(),
                        detail: format!("方舟视频任务未成功（{status}）。{message}"),
                    }
                }
                _ => VideoPoll::Pending { state: status },
            }
        }
        VideoProtocol::QwenVideo => {
            let response = match client
                .get(format!("{base}/tasks/{remote_id}"))
                .bearer_auth(key)
                .header("Accept", "application/json")
                .send()
                .await
            {
                Ok(response) => response,
                Err(err) => {
                    let (status, detail) = media_request_failure(err, "千问视频任务查询", timeout);
                    return VideoPoll::Failed { status, detail };
                }
            };
            if !response.status().is_success() {
                let (status, detail) = media_http_failure(response, "千问视频任务查询").await;
                return VideoPoll::Failed { status, detail };
            }
            let state = match parse_json(response.text().await.unwrap_or_default(), "千问任务查询") {
                Ok(value) => value,
                Err((status, detail)) => return VideoPoll::Failed { status, detail },
            };
            let status = state
                .pointer("/output/task_status")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_ascii_uppercase();
            match status.as_str() {
                "SUCCEEDED" => {
                    let url = state
                        .pointer("/output/video_url")
                        .and_then(Value::as_str)
                        .or_else(|| state.pointer("/output/video_urls/0").and_then(Value::as_str));
                    match url {
                        Some(url) => VideoPoll::Ready { url: Some(url.to_string()), auth: false },
                        None => VideoPoll::Failed {
                            status: "invalid_response".into(),
                            detail: "千问视频任务已成功但响应缺少 output.video_url。".into(),
                        },
                    }
                }
                "FAILED" | "CANCELLED" | "CANCELED" | "UNKNOWN" => {
                    let message = state
                        .pointer("/output/message")
                        .and_then(Value::as_str)
                        .or_else(|| state.get("message").and_then(Value::as_str))
                        .map(|m| clean_text(m, 160))
                        .unwrap_or_default();
                    VideoPoll::Failed {
                        status: "generation_failed".into(),
                        detail: format!("千问视频任务 {remote_id} 未成功（{status}）。{message}"),
                    }
                }
                _ => VideoPoll::Pending { state: status },
            }
        }
    }
}

pub(super) async fn download_video(
    client: &reqwest::Client,
    cfg: &VideoModelConfig,
    key: &str,
    remote_id: &str,
    url: Option<&str>,
    auth: bool,
    timeout: u64,
) -> std::result::Result<Vec<u8>, (String, String)> {
    if !auth {
        let Some(url) = url else {
            return Err(invalid_response("视频任务已成功但缺少下载地址。"));
        };
        return download_generated_url(client, url, "视频下载", timeout).await;
    }
    // OpenAI Videos content endpoint: same origin as the configured base URL,
    // so the bearer key is attached here (never to a third-party URL).
    let base = cfg.base_url.trim().trim_end_matches('/');
    let response = client
        .get(format!("{base}/videos/{remote_id}/content"))
        .bearer_auth(key)
        .send()
        .await
        .map_err(|err| media_request_failure(err, "视频下载", timeout))?;
    if !response.status().is_success() {
        return Err(media_http_failure(response, "视频下载").await);
    }
    if response.content_length().is_some_and(|len| len as usize > MAX_GENERATED_MEDIA_BYTES) {
        return Err(invalid_response("生成视频超过 192MB 上限，已拒绝保存。"));
    }
    match response.bytes().await {
        Ok(bytes) if !bytes.is_empty() && bytes.len() <= MAX_GENERATED_MEDIA_BYTES => Ok(bytes.to_vec()),
        Ok(_) => Err(invalid_response("生成的视频为空或超过 192MB 上限。")),
        Err(err) => Err(media_request_failure(err, "视频下载", timeout)),
    }
}

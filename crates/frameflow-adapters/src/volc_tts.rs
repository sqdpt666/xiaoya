//! Native 火山引擎 / 豆包语音 adapter, ported from auto-video-workflow's
//! `volc-tts.mjs`. Supports both the 3.0 HTTP streaming JSONL protocol and
//! the 2.0 bidirectional WebSocket protocol (API key or App ID + access token).
//! Secrets are read from the configured environment variable, with a fallback
//! to the legacy workflow's local `volc.env`; they never enter config, logs,
//! error text or returned settings.

use base64::Engine as _;
use flate2::read::GzDecoder;
use frameflow_core::config::TtsConfig;
use frameflow_core::error::{FrameError, Result};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::HeaderValue;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{connect_async, MaybeTlsStream, WebSocketStream};

pub const OFFICIAL_HTTP: &str = "https://openspeech.bytedance.com";
pub const OFFICIAL_WS: &str = "wss://openspeech.bytedance.com";
pub const DEFAULT_SPEAKER: &str = "zh_female_vv_uranus_bigtts";
pub const DEFAULT_RESOURCE: &str = "seed-tts-2.0";
pub const DEFAULT_API_ENV: &str = "VOLC_TTS_API_KEY";
pub const SAMPLE_RATE: u32 = 48_000;

pub fn legacy_config_present() -> bool {
    !legacy_values().is_empty()
}

type Ws = WebSocketStream<MaybeTlsStream<TcpStream>>;

const EV_START_CONN: i32 = 1;
const EV_CONNECTION_STARTED: i32 = 50;
const EV_CONNECTION_FAILED: i32 = 51;
const EV_START_SESSION: i32 = 100;
const EV_FINISH_SESSION: i32 = 102;
const EV_SESSION_STARTED: i32 = 150;
const EV_SESSION_CANCELED: i32 = 151;
const EV_SESSION_FINISHED: i32 = 152;
const EV_SESSION_FAILED: i32 = 153;
const EV_TASK_REQUEST: i32 = 200;
const EV_AUDIO: i32 = 352;

fn no_session(event: i32) -> bool {
    matches!(event, 1 | 2 | 50 | 51 | 52)
}

fn has_connect_id(event: i32) -> bool {
    matches!(event, 50 | 51 | 52)
}

#[derive(Clone, Default)]
pub struct VolcCredentials {
    api_key: Option<String>,
    app_id: Option<String>,
    access_token: Option<String>,
    legacy: bool,
}

impl VolcCredentials {
    fn available(&self) -> bool {
        self.api_key.as_deref().is_some_and(|v| !v.is_empty())
            || (self.app_id.as_deref().is_some_and(|v| !v.is_empty())
                && self.access_token.as_deref().is_some_and(|v| !v.is_empty()))
    }

    fn redact(&self, text: &str) -> String {
        let mut out = text.to_string();
        for secret in [&self.api_key, &self.access_token] {
            if let Some(secret) = secret.as_deref().filter(|v| v.len() >= 4) {
                out = out.replace(secret, "***");
            }
        }
        out
    }
}

fn home_config_path() -> Option<PathBuf> {
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .filter(|v| !v.is_empty())?;
    Some(
        PathBuf::from(home)
            .join(".config")
            .join("auto-video-workflow")
            .join("volc.env"),
    )
}

fn parse_env_file(text: &str) -> HashMap<String, String> {
    let mut values = HashMap::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let line = line.strip_prefix("export ").unwrap_or(line).trim();
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        if !matches!(
            key,
            "VOLC_TTS_API_KEY"
                | "VOLC_TTS_APP_ID"
                | "VOLC_TTS_ACCESS_TOKEN"
                | "VOLC_TTS_RESOURCE_ID"
                | "VOLC_TTS_SPEAKER"
        ) {
            continue;
        }
        let value = value.trim().trim_matches(['"', '\'']);
        if !value.is_empty() {
            values.insert(key.to_string(), value.to_string());
        }
    }
    values
}

fn legacy_values() -> HashMap<String, String> {
    let Some(path) = home_config_path() else {
        return HashMap::new();
    };
    let Ok(meta) = std::fs::metadata(&path) else {
        return HashMap::new();
    };
    if !meta.is_file() || meta.len() > 64 * 1024 {
        return HashMap::new();
    }
    let Ok(text) = std::fs::read_to_string(path) else {
        return HashMap::new();
    };
    parse_env_file(&text)
}

fn env_nonempty(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

fn lookup(key: &str, legacy: &HashMap<String, String>) -> Option<String> {
    env_nonempty(key).or_else(|| legacy.get(key).cloned())
}

pub fn load_credentials(api_key_env: &str) -> Option<VolcCredentials> {
    let legacy_values = legacy_values();
    let env_name = api_key_env.trim();
    let env_key = if env_name.is_empty() {
        env_nonempty(DEFAULT_API_ENV)
    } else {
        env_nonempty(env_name)
    };
    let (api_key, legacy_key) = match env_key {
        Some(key) => (Some(key), false),
        None if env_name.is_empty() || env_name == DEFAULT_API_ENV => {
            (legacy_values.get("VOLC_TTS_API_KEY").cloned(), true)
        }
        None => (None, false),
    };
    let app_id = lookup("VOLC_TTS_APP_ID", &legacy_values);
    let access_token = lookup("VOLC_TTS_ACCESS_TOKEN", &legacy_values);
    let cred = VolcCredentials {
        api_key,
        app_id,
        access_token,
        legacy: legacy_key,
    };
    cred.available().then_some(cred)
}

pub fn credential_hint(api_key_env: &str) -> String {
    match load_credentials(api_key_env) {
        Some(cred) if cred.legacy => {
            "已从旧工作流本地配置检测到火山引擎豆包语音密钥，尚未联网验证音色、权限或额度。".into()
        }
        Some(_) => "已检测到火山引擎豆包语音密钥环境变量，尚未联网验证音色、权限或额度。".into(),
        None => format!(
            "未检测到火山引擎豆包语音凭据。请设置环境变量 {}，或保留旧工作流 ~/.config/auto-video-workflow/volc.env 中的同名变量。",
            if api_key_env.trim().is_empty() {
                DEFAULT_API_ENV
            } else {
                api_key_env.trim()
            }
        ),
    }
}

/// Non-secret defaults from the legacy workflow's configuration.
pub fn suggested_defaults() -> (String, String) {
    let legacy = legacy_values();
    let resource = lookup("VOLC_TTS_RESOURCE_ID", &legacy)
        .filter(|v| valid_resource(v))
        .unwrap_or_else(|| DEFAULT_RESOURCE.into());
    let speaker = lookup("VOLC_TTS_SPEAKER", &legacy)
        .filter(|v| valid_speaker(v).is_ok())
        .unwrap_or_else(|| DEFAULT_SPEAKER.into());
    (resource, speaker)
}

fn valid_resource(value: &str) -> bool {
    let len = value.len();
    len > 0
        && len <= 128
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

fn valid_speaker(value: &str) -> Result<()> {
    if value.is_empty()
        || value.len() > 160
        || !value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    {
        return Err(FrameError::Validation(
            "豆包音色 ID 只能包含字母、数字、点、下划线和连字符。".into(),
        ));
    }
    Ok(())
}

fn is_v3(resource: &str) -> bool {
    let lower = resource.to_ascii_lowercase();
    lower.contains("3.0") || lower.contains("seedtts3")
}

fn speech_rate(config: &TtsConfig) -> i32 {
    (config.rate.clamp(-5, 10) * 10).clamp(-50, 100)
}

fn v3_speed(config: &TtsConfig) -> f64 {
    (1.0 + speech_rate(config) as f64 / 100.0).clamp(0.5, 2.0)
}

fn configured_gateway(config: &TtsConfig) -> Option<&str> {
    let value = config.base_url.trim();
    (!value.is_empty()
        && !value.contains("api.openai.com")
        && (value.starts_with("https://")
            || value.starts_with("http://127.0.0.1")
            || value.starts_with("http://localhost")
            || value.starts_with("http://[::1]")))
    .then_some(value)
}

fn http_root(config: &TtsConfig) -> String {
    configured_gateway(config)
        .unwrap_or(OFFICIAL_HTTP)
        .trim_end_matches('/')
        .to_string()
}

fn ws_endpoint(config: &TtsConfig) -> String {
    let root = configured_gateway(config).unwrap_or(OFFICIAL_WS);
    let root = root.trim_end_matches('/');
    let ws_root = if let Some(rest) = root.strip_prefix("https://") {
        format!("wss://{rest}")
    } else if let Some(rest) = root.strip_prefix("http://") {
        format!("ws://{rest}")
    } else {
        root.to_string()
    };
    format!("{ws_root}/api/v3/tts/bidirection")
}

fn effective_speaker(config: &TtsConfig) -> Result<String> {
    let voice = config
        .voice
        .clone()
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| suggested_defaults().1);
    valid_speaker(&voice)?;
    Ok(voice)
}

fn effective_resource(config: &TtsConfig) -> String {
    let model = config.model.trim();
    if model.is_empty() || model == "tts-1" {
        suggested_defaults().0
    } else {
        model.to_string()
    }
}

fn model_id_for(resource: &str) -> String {
    if resource.starts_with("doubao-") {
        resource.to_string()
    } else {
        "doubao-seed-tts-3.0".into()
    }
}

/// Write raw little-endian signed 16-bit mono PCM as a WAV container.
pub fn write_pcm_mono_wav(path: &Path, pcm: &[u8]) -> Result<()> {
    if pcm.len() < 2 {
        return Err(FrameError::External("豆包语音返回了空音频。".into()));
    }
    let data_len = pcm.len() - (pcm.len() % 2);
    if data_len > u32::MAX as usize - 64 {
        return Err(FrameError::External("豆包语音返回的音频过长。".into()));
    }
    let channels: u16 = 1;
    let bits: u16 = 16;
    let block_align: u16 = channels * (bits / 8);
    let mut bytes = Vec::with_capacity(44 + data_len);
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&((36 + data_len) as u32).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16_u32.to_le_bytes());
    bytes.extend_from_slice(&1_u16.to_le_bytes());
    bytes.extend_from_slice(&channels.to_le_bytes());
    bytes.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    bytes.extend_from_slice(&(SAMPLE_RATE * block_align as u32).to_le_bytes());
    bytes.extend_from_slice(&block_align.to_le_bytes());
    bytes.extend_from_slice(&bits.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&(data_len as u32).to_le_bytes());
    bytes.extend_from_slice(&pcm[..data_len]);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let temp = path.with_extension(format!(
        "wav-tmp-{}",
        &uuid::Uuid::new_v4().simple().to_string()[..8]
    ));
    std::fs::write(&temp, bytes)?;
    if std::fs::rename(&temp, path).is_err() {
        let _ = std::fs::remove_file(&temp);
        return Err(FrameError::External("无法写入豆包语音生成的 WAV。".into()));
    }
    Ok(())
}

fn upstream_summary(value: &Value) -> String {
    let parts: Vec<String> = ["message", "error", "msg", "status_text"]
        .into_iter()
        .filter_map(|key| value.get(key).and_then(Value::as_str))
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(240).collect())
        .collect();
    if !parts.is_empty() {
        return parts.join(" / ");
    }
    for key in ["status_code", "code", "error_code"] {
        if let Some(code) = value.get(key) {
            if !code.is_null() {
                return format!("状态码 {code}");
            }
        }
    }
    "未知错误".into()
}

fn parse_v3_jsonl(raw: &str, creds: &VolcCredentials) -> Result<Vec<u8>> {
    let mut pcm = Vec::new();
    let mut saw_json = false;
    let mut error = None;
    for line in raw.lines() {
        let line = line.trim().trim_start_matches("data:").trim();
        if line.is_empty() {
            continue;
        }
        let Ok(value) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        saw_json = true;
        if value.get("event").and_then(Value::as_str) == Some("error")
            || value.get("error").is_some_and(|v| !v.is_null())
        {
            error = Some(upstream_summary(&value));
            continue;
        }
        if let Some(encoded) = value
            .get("audio")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
        {
            let chunk = base64::engine::general_purpose::STANDARD
                .decode(encoded)
                .map_err(|_| FrameError::External("豆包语音返回的音频编码无效。".into()))?;
            pcm.extend(chunk);
        }
    }
    if let Some(error) = error {
        return Err(FrameError::External(format!(
            "豆包语音合成失败：{}",
            creds.redact(&error)
        )));
    }
    if pcm.is_empty() {
        let suffix = if saw_json {
            "服务返回了 JSON，但没有音频。"
        } else {
            "响应不是预期的 JSONL 音频流。"
        };
        return Err(FrameError::External(format!(
            "豆包语音没有返回音频：{suffix}"
        )));
    }
    Ok(pcm)
}

async fn synth_v3(
    config: &TtsConfig,
    client: &reqwest::Client,
    creds: &VolcCredentials,
    speaker: &str,
    resource: &str,
    text: &str,
) -> Result<Vec<u8>> {
    let api_key = creds.api_key.as_deref().filter(|s| !s.is_empty()).ok_or_else(|| {
        FrameError::Capability(
            "豆包语音 3.0 只支持新版控制台的 API Key（VOLC_TTS_API_KEY）；当前仅检测到旧版 App ID + Access Token。".into(),
        )
    })?;
    let url = format!(
        "{}/api/v3/text-to-speech/{}/streaming",
        http_root(config),
        speaker
    );
    let body = json!({
        "model_id": model_id_for(resource),
        "text": text,
        "enable_subtitle": true,
        "text_normalization": true,
        "output_format": {"format": "pcm", "sample_rate": SAMPLE_RATE},
        "voice_settings": {"speed": v3_speed(config), "pitch": 0, "volume": 1}
    });
    let response = client
        .post(url)
        .header("X-Api-Key", api_key)
        .header("Content-Type", "application/json")
        .json(&body)
        .send()
        .await
        .map_err(|err| {
            FrameError::External(format!(
                "豆包语音 3.0 请求失败：{}",
                creds.redact(&short_error(&err.to_string()))
            ))
        })?;
    let status = response.status();
    let raw = response
        .text()
        .await
        .map_err(|_| FrameError::External("读取豆包语音 3.0 响应失败。".into()))?;
    if !status.is_success() {
        let message = raw
            .lines()
            .find_map(|line| serde_json::from_str::<Value>(line).ok())
            .map(|value| upstream_summary(&value))
            .unwrap_or_else(|| short_error(&raw));
        return Err(FrameError::External(format!(
            "豆包语音 3.0 合成失败（HTTP {}）：{}",
            status.as_u16(),
            creds.redact(&message)
        )));
    }
    parse_v3_jsonl(&raw, creds)
}

fn short_error(text: &str) -> String {
    text.trim()
        .replace(['\r', '\n'], " ")
        .chars()
        .take(240)
        .collect()
}

#[derive(Debug)]
struct Frame {
    msg_type: u8,
    event: Option<i32>,
    session_id: Option<String>,
    connect_id: Option<String>,
    error_code: Option<u32>,
    audio: Option<Vec<u8>>,
    json: Option<Value>,
    text: Option<String>,
}

fn read_u32(data: &[u8], offset: &mut usize) -> Result<u32> {
    let end = offset
        .checked_add(4)
        .filter(|end| *end <= data.len())
        .ok_or_else(|| FrameError::External("豆包语音返回了截断的协议帧。".into()))?;
    let value = u32::from_be_bytes(data[*offset..end].try_into().unwrap());
    *offset = end;
    Ok(value)
}

fn read_i32(data: &[u8], offset: &mut usize) -> Result<i32> {
    Ok(read_u32(data, offset)? as i32)
}

fn read_string(data: &[u8], offset: &mut usize) -> Result<String> {
    let len = read_u32(data, offset)? as usize;
    let end = offset
        .checked_add(len)
        .filter(|end| *end <= data.len())
        .ok_or_else(|| FrameError::External("豆包语音返回了截断的协议文本。".into()))?;
    let value = String::from_utf8_lossy(&data[*offset..end]).to_string();
    *offset = end;
    Ok(value)
}

fn decode_frame(bytes: &[u8]) -> Result<Frame> {
    if bytes.len() < 4 {
        return Err(FrameError::External("豆包语音返回了无效的短帧。".into()));
    }
    let header_len = ((bytes[0] & 0x0f) as usize) * 4;
    if header_len < 4 || header_len > bytes.len() {
        return Err(FrameError::External("豆包语音协议头无效。".into()));
    }
    let msg_type = bytes[1] >> 4;
    let flags = bytes[1] & 0x0f;
    let serialization = bytes[2] >> 4;
    let compression = bytes[2] & 0x0f;
    let mut offset = header_len;
    let mut frame = Frame {
        msg_type,
        event: None,
        session_id: None,
        connect_id: None,
        error_code: None,
        audio: None,
        json: None,
        text: None,
    };
    if msg_type == 15 {
        frame.error_code = Some(read_u32(bytes, &mut offset)?);
    } else if matches!(flags, 0x1 | 0x2 | 0x3) {
        let _ = read_u32(bytes, &mut offset)?;
    }
    if flags & 0x4 != 0 {
        let event = read_i32(bytes, &mut offset)?;
        frame.event = Some(event);
        if !no_session(event) {
            frame.session_id = Some(read_string(bytes, &mut offset)?);
        }
        if has_connect_id(event) {
            frame.connect_id = Some(read_string(bytes, &mut offset)?);
        }
    }
    if offset >= bytes.len() {
        return Ok(frame);
    }
    let size = read_u32(bytes, &mut offset)? as usize;
    if offset.checked_add(size).is_none_or(|end| end > bytes.len()) {
        return Err(FrameError::External("豆包语音协议载荷长度无效。".into()));
    }
    let mut payload = bytes[offset..offset + size].to_vec();
    if compression == 1 && !payload.is_empty() {
        let mut decoded = Vec::new();
        GzDecoder::new(payload.as_slice())
            .read_to_end(&mut decoded)
            .map_err(|_| FrameError::External("豆包语音返回了无法解压的载荷。".into()))?;
        payload = decoded;
    }
    if msg_type == 11 {
        frame.audio = Some(payload);
    } else if serialization == 1 || payload.first() == Some(&b'{') {
        match serde_json::from_slice::<Value>(&payload) {
            Ok(value) => frame.json = Some(value),
            Err(_) => frame.text = Some(String::from_utf8_lossy(&payload).to_string()),
        }
    } else {
        frame.text = Some(String::from_utf8_lossy(&payload).to_string());
    }
    Ok(frame)
}

fn encode_client(event: i32, session_id: Option<&str>, payload: &Value) -> Vec<u8> {
    let body = serde_json::to_vec(payload).unwrap_or_else(|_| b"{}".to_vec());
    let mut out = vec![0x11, 0x14, 0x10, 0x00];
    out.extend_from_slice(&event.to_be_bytes());
    if !no_session(event) {
        let sid = session_id.unwrap_or("").as_bytes();
        out.extend_from_slice(&(sid.len() as u32).to_be_bytes());
        out.extend_from_slice(sid);
    }
    out.extend_from_slice(&(body.len() as u32).to_be_bytes());
    out.extend_from_slice(&body);
    out
}

fn frame_error(frame: &Frame, creds: &VolcCredentials) -> Option<String> {
    if frame.msg_type == 15
        || frame.event == Some(EV_CONNECTION_FAILED)
        || frame.event == Some(EV_SESSION_FAILED)
        || frame.event == Some(EV_SESSION_CANCELED)
    {
        let detail = frame
            .json
            .as_ref()
            .map(upstream_summary)
            .or_else(|| frame.text.clone().map(|v| short_error(&v)))
            .unwrap_or_else(|| {
                frame
                    .error_code
                    .map(|code| format!("错误码 {code}"))
                    .unwrap_or_else(|| "未知错误".into())
            });
        return Some(creds.redact(&detail));
    }
    None
}

pub struct WsSession {
    ws: Ws,
}

impl WsSession {
    async fn next(&mut self, wait: Duration, creds: &VolcCredentials) -> Result<Frame> {
        loop {
            let next = tokio::time::timeout(wait, self.ws.next())
                .await
                .map_err(|_| FrameError::External("等待豆包语音服务响应超时。".into()))?;
            match next {
                Some(Ok(Message::Binary(data))) => {
                    let frame = decode_frame(&data)?;
                    if let Some(error) = frame_error(&frame, creds) {
                        return Err(FrameError::External(format!("豆包语音合成失败：{error}")));
                    }
                    return Ok(frame);
                }
                Some(Ok(Message::Close(_))) => {
                    return Err(FrameError::External("豆包语音连接已关闭。".into()));
                }
                Some(Ok(Message::Ping(payload))) => {
                    let _ = self.ws.send(Message::Pong(payload)).await;
                }
                Some(Ok(Message::Pong(_))) | Some(Ok(Message::Frame(_))) => {}
                Some(Ok(_)) => {}
                Some(Err(err)) => {
                    return Err(FrameError::External(format!(
                        "读取豆包语音响应失败：{}",
                        creds.redact(&short_error(&err.to_string()))
                    )));
                }
                None => return Err(FrameError::External("豆包语音连接提前结束。".into())),
            }
        }
    }

    async fn send(&mut self, event: i32, session: Option<&str>, payload: &Value) -> Result<()> {
        self.ws
            .send(Message::Binary(
                encode_client(event, session, payload).into(),
            ))
            .await
            .map_err(|_| FrameError::External("无法向豆包语音发送请求。".into()))
    }

    async fn connect(
        config: &TtsConfig,
        creds: &VolcCredentials,
        resource: &str,
        wait: Duration,
    ) -> Result<Self> {
        let mut request = ws_endpoint(config)
            .into_client_request()
            .map_err(|_| FrameError::External("豆包语音服务地址无效。".into()))?;
        let headers = request.headers_mut();
        let add = |headers: &mut tokio_tungstenite::tungstenite::http::HeaderMap,
                   key: &'static str,
                   value: &str|
         -> Result<()> {
            headers.insert(
                key,
                HeaderValue::from_str(value).map_err(|_| {
                    FrameError::Validation("豆包语音音色或资源 ID 含有不允许的字符。".into())
                })?,
            );
            Ok(())
        };
        add(headers, "X-Api-Resource-Id", resource)?;
        add(
            headers,
            "X-Api-Connect-Id",
            &uuid::Uuid::new_v4().to_string(),
        )?;
        if let Some(api_key) = creds.api_key.as_deref().filter(|v| !v.is_empty()) {
            add(headers, "X-Api-Key", api_key)?;
        } else {
            add(
                headers,
                "X-Api-App-Key",
                creds.app_id.as_deref().unwrap_or(""),
            )?;
            add(
                headers,
                "X-Api-Access-Key",
                creds.access_token.as_deref().unwrap_or(""),
            )?;
        }
        let connected = tokio::time::timeout(wait, connect_async(request))
            .await
            .map_err(|_| FrameError::External("连接豆包语音超时。".into()))?
            .map_err(|_| {
                FrameError::External("连接豆包语音失败，请检查网络、密钥与资源 ID。".into())
            })?;
        let mut session = Self { ws: connected.0 };
        session.send(EV_START_CONN, None, &json!({})).await?;
        let hello = session.next(wait, creds).await?;
        if hello.msg_type == 15 || hello.event != Some(EV_CONNECTION_STARTED) {
            return Err(FrameError::External(format!(
                "建立豆包语音连接失败：{}",
                frame_error(&hello, creds).unwrap_or_else(|| "未收到连接确认。".into())
            )));
        }
        Ok(session)
    }

    async fn synthesize(
        &mut self,
        config: &TtsConfig,
        creds: &VolcCredentials,
        speaker: &str,
        text: &str,
        wait: Duration,
    ) -> Result<Vec<u8>> {
        let sid = uuid::Uuid::new_v4().to_string();
        let params = json!({
            "speaker": speaker,
            "audio_params": {
                "format": "pcm",
                "sample_rate": SAMPLE_RATE,
                "speech_rate": speech_rate(config),
                "loudness_rate": 0,
                "enable_subtitle": true
            },
            "additions": "{\"disable_markdown_filter\":true}"
        });
        let event_payload = |event: i32, params: Value| {
            json!({
                "user": {"uid": "frameflow"},
                "namespace": "BidirectionalTTS",
                "event": event,
                "req_params": params
            })
        };
        self.send(
            EV_START_SESSION,
            Some(&sid),
            &event_payload(EV_START_SESSION, params.clone()),
        )
        .await?;
        loop {
            let frame = self.next(wait, creds).await?;
            if frame.event == Some(EV_SESSION_STARTED) {
                break;
            }
        }
        let mut task_params = params;
        task_params["text"] = json!(text);
        self.send(
            EV_TASK_REQUEST,
            Some(&sid),
            &event_payload(EV_TASK_REQUEST, task_params),
        )
        .await?;
        self.send(EV_FINISH_SESSION, Some(&sid), &json!({})).await?;
        let mut pcm = Vec::new();
        loop {
            let frame = self.next(wait, creds).await?;
            if let Some(audio) = frame.audio {
                pcm.extend_from_slice(&audio);
            } else if let Some(value) = &frame.json {
                if frame.event == Some(EV_AUDIO) || value.get("audio").is_some() {
                    if let Some(encoded) = value
                        .get("audio")
                        .and_then(Value::as_str)
                        .filter(|v| !v.is_empty())
                    {
                        let chunk = base64::engine::general_purpose::STANDARD
                            .decode(encoded)
                            .map_err(|_| {
                                FrameError::External("豆包语音返回的音频编码无效。".into())
                            })?;
                        pcm.extend_from_slice(&chunk);
                    }
                }
            }
            if frame.event == Some(EV_SESSION_FINISHED) {
                break;
            }
        }
        if pcm.is_empty() {
            return Err(FrameError::External(
                "豆包语音已结束，但没有返回音频。".into(),
            ));
        }
        Ok(pcm)
    }
}

pub async fn synthesize(
    config: &TtsConfig,
    client: &reqwest::Client,
    text: &str,
    output: &Path,
    session: &mut Option<WsSession>,
) -> Result<()> {
    let creds = load_credentials(&config.api_key_env)
        .ok_or_else(|| FrameError::Capability(credential_hint(&config.api_key_env)))?;
    let speaker = effective_speaker(config)?;
    let resource = effective_resource(config);
    if !valid_resource(&resource) {
        return Err(FrameError::Validation(
            "豆包语音资源 ID 只能包含字母、数字、点、下划线和连字符。".into(),
        ));
    }
    let pcm = if is_v3(&resource) {
        synth_v3(config, client, &creds, &speaker, &resource, text).await?
    } else {
        let wait = Duration::from_secs(config.timeout_secs.clamp(5, 300));
        if session.is_none() {
            *session = Some(
                WsSession::connect(config, &creds, &resource, wait.min(Duration::from_secs(25)))
                    .await?,
            );
        }
        let socket = session.as_mut().unwrap();
        match socket
            .synthesize(config, &creds, &speaker, text, wait)
            .await
        {
            Ok(pcm) => pcm,
            Err(err) => {
                *session = None;
                return Err(err);
            }
        }
    };
    write_pcm_mono_wav(output, &pcm)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_v3_audio_jsonl_and_rejects_empty_responses() {
        let creds = VolcCredentials::default();
        let raw = "{\"event\":\"audio\",\"audio\":\"AQIDBA==\"}\n{\"event\":\"alignment\",\"words\":[]}\n{\"event\":\"final\"}\n";
        assert_eq!(parse_v3_jsonl(raw, &creds).unwrap(), vec![1, 2, 3, 4]);
        let error = parse_v3_jsonl(
            "{\"event\":\"error\",\"message\":\"bad key secret\"}\n",
            &creds,
        )
        .unwrap_err();
        assert!(error.to_string().contains("bad key"));
        assert!(parse_v3_jsonl("{\"event\":\"final\"}\n", &creds).is_err());
        let multiplied = parse_v3_jsonl(
            "{\"event\":\"audio\",\"audio\":\"AQ==\"}\n{\"event\":\"audio\",\"audio\":\"Ag==\"}\n",
            &creds,
        )
        .unwrap();
        assert_eq!(multiplied, vec![1, 2]);
    }

    #[test]
    fn protocol_frame_roundtrip_and_redaction() {
        let body = json!({"event":100,"req_params":{"text":"你好"}});
        let encoded = encode_client(EV_START_SESSION, Some("sid-1"), &body);
        // Client serialization is the same header layout the mock server uses.
        let frame = decode_frame(&encoded).unwrap();
        assert_eq!(frame.event, Some(100));
        assert_eq!(frame.session_id.as_deref(), Some("sid-1"));
        assert_eq!(frame.json.unwrap()["req_params"]["text"], "你好");
        let creds = VolcCredentials {
            api_key: Some("super-secret-key".into()),
            ..Default::default()
        };
        assert!(!creds
            .redact("bad super-secret-key")
            .contains("super-secret-key"));
        assert_eq!(
            v3_speed(&TtsConfig {
                partner_voice: None,
                rate: 10,
                ..Default::default()
            }),
            2.0
        );
        assert_eq!(
            v3_speed(&TtsConfig {
                partner_voice: None,
                rate: -10,
                ..Default::default()
            }),
            0.5
        );
        assert_eq!(
            speech_rate(&TtsConfig {
                partner_voice: None,
                rate: 1,
                ..Default::default()
            }),
            10
        );
        let (resource, speaker) = suggested_defaults();
        assert!(valid_resource(&resource));
        assert!(valid_speaker(&speaker).is_ok());
    }

    #[test]
    fn parses_legacy_env_without_accepting_arbitrary_keys() {
        let parsed = parse_env_file(
            "# private\nVOLC_TTS_API_KEY=\"abc\"\nexport VOLC_TTS_SPEAKER=zh_voice\nUNRELATED=no\n",
        );
        assert_eq!(parsed.get("VOLC_TTS_API_KEY").unwrap(), "abc");
        assert_eq!(parsed.get("VOLC_TTS_SPEAKER").unwrap(), "zh_voice");
        assert!(!parsed.contains_key("UNRELATED"));
        let bytes = vec![0u8, 1, 2, 3, 255, 127];
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("voice.wav");
        write_pcm_mono_wav(&path, &bytes).unwrap();
        let wav = std::fs::read(&path).unwrap();
        assert_eq!(&wav[..4], b"RIFF");
        assert_eq!(u32::from_le_bytes(wav[24..28].try_into().unwrap()), 48000);
        assert_eq!(&wav[44..], &bytes[..]);
    }

    #[test]
    fn gzip_frame_decode() {
        use flate2::write::GzEncoder;
        use flate2::Compression;
        use std::io::Write;
        let plain = json!({"event":50,"connect_id":"a"}).to_string();
        let mut enc = GzEncoder::new(Vec::new(), Compression::default());
        enc.write_all(plain.as_bytes()).unwrap();
        let compressed = enc.finish().unwrap();
        let mut frame = vec![0x11, 0x94, 0x11, 0x0]; // full server + event flag, JSON + gzip
        frame.extend_from_slice(&50_i32.to_be_bytes());
        frame.extend_from_slice(&1_u32.to_be_bytes());
        frame.push(b'a');
        frame.extend_from_slice(&(compressed.len() as u32).to_be_bytes());
        frame.extend_from_slice(&compressed);
        let f = decode_frame(&frame).unwrap();
        assert_eq!(f.event, Some(50));
        assert_eq!(f.connect_id.as_deref(), Some("a"));
        assert_eq!(f.json.unwrap()["event"], 50);
        assert!(decode_frame(&[0x11, 0x94]).is_err());
    }

    fn mock_config(base_url: String, model: &str, env: &str) -> TtsConfig {
        TtsConfig {
            partner_voice: None,
            provider: frameflow_core::config::TtsProviderKind::Volc,
            voice: Some("unit_voice".into()),
            model: model.into(),
            base_url,
            api_key_env: env.into(),
            timeout_secs: 8,
            ..Default::default()
        }
    }

    #[tokio::test]
    async fn v3_http_streaming_sends_selected_voice_and_writes_wav_without_leaking_key() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let key_env = "FRAMEFLOW_TEST_VOLC_V3_KEY";
        std::env::set_var(key_env, "local-test-v3-key");
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut request = Vec::new();
            let mut buf = [0u8; 4096];
            let mut body_at = None;
            let mut content_len = 0usize;
            loop {
                let n = stream.read(&mut buf).await.unwrap();
                if n == 0 {
                    break;
                }
                request.extend_from_slice(&buf[..n]);
                if body_at.is_none() {
                    if let Some(pos) = request.windows(4).position(|w| w == b"\r\n\r\n") {
                        let headers = String::from_utf8_lossy(&request[..pos]).to_lowercase();
                        content_len = headers
                            .lines()
                            .find_map(|line| line.strip_prefix("content-length:"))
                            .and_then(|v| v.trim().parse().ok())
                            .unwrap_or(0);
                        body_at = Some(pos + 4);
                    }
                }
                if let Some(pos) = body_at {
                    if request.len() >= pos + content_len {
                        break;
                    }
                }
            }
            let pcm = vec![1u8, 0, 0xff, 0, 2, 0];
            let encoded = base64::engine::general_purpose::STANDARD.encode(&pcm);
            let body = format!(
                "{{\"event\":\"audio\",\"audio\":\"{encoded}\"}}\n{{\"event\":\"final\"}}\n"
            );
            let response = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
            stream.write_all(response.as_bytes()).await.unwrap();
            String::from_utf8_lossy(&request).to_string()
        });
        let cfg = mock_config(
            format!("http://127.0.0.1:{port}"),
            "doubao-seed-tts-3.0",
            key_env,
        );
        let service = crate::tts::TtsService::new(&cfg).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let output = dir.path().join("v3.wav");
        let result = service.synthesize_to_file("第一句试听", &output).await;
        let request = server.await.unwrap();
        std::env::remove_var(key_env);
        result.unwrap();
        assert!(request.starts_with("POST /api/v3/text-to-speech/unit_voice/streaming "));
        assert!(request
            .to_ascii_lowercase()
            .contains("x-api-key: local-test-v3-key"));
        assert!(request.contains("\"model_id\":\"doubao-seed-tts-3.0\""));
        assert!(request.contains("\"speed\":1.0"));
        let wav = std::fs::read(output).unwrap();
        assert_eq!(&wav[..4], b"RIFF");
        assert_eq!(wav.len(), 44 + 6);
    }

    fn server_event(
        event: i32,
        session: Option<&str>,
        connect: Option<&str>,
        payload: &Value,
    ) -> Vec<u8> {
        let body = serde_json::to_vec(payload).unwrap();
        let mut out = vec![0x11, 0x94, 0x10, 0x00];
        out.extend_from_slice(&event.to_be_bytes());
        if !no_session(event) {
            let sid = session.unwrap_or("").as_bytes();
            out.extend_from_slice(&(sid.len() as u32).to_be_bytes());
            out.extend_from_slice(sid);
        }
        if has_connect_id(event) {
            let cid = connect.unwrap_or("").as_bytes();
            out.extend_from_slice(&(cid.len() as u32).to_be_bytes());
            out.extend_from_slice(cid);
        }
        out.extend_from_slice(&(body.len() as u32).to_be_bytes());
        out.extend_from_slice(&body);
        out
    }

    #[tokio::test]
    async fn v2_websocket_matches_legacy_frame_protocol_and_returns_audio() {
        let key_env = "FRAMEFLOW_TEST_VOLC_V2_KEY";
        std::env::set_var(key_env, "local-test-v2-key");
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            let mut ws = tokio_tungstenite::accept_async(stream).await.unwrap();
            let mut tasks = 0usize;
            let mut speaker_seen = String::new();
            while let Some(Ok(message)) = ws.next().await {
                let Message::Binary(data) = message else {
                    continue;
                };
                let frame = decode_frame(&data).unwrap();
                match frame.event {
                    Some(EV_START_CONN) => {
                        ws.send(Message::Binary(
                            server_event(
                                EV_CONNECTION_STARTED,
                                None,
                                Some("connect-test"),
                                &json!({"status_code":200}),
                            )
                            .into(),
                        ))
                        .await
                        .unwrap();
                    }
                    Some(EV_START_SESSION) => {
                        let p = &frame.json.as_ref().unwrap()["req_params"];
                        speaker_seen = p["speaker"].as_str().unwrap_or("").into();
                        let sid = frame.session_id.as_deref();
                        ws.send(Message::Binary(
                            server_event(
                                EV_SESSION_STARTED,
                                sid,
                                None,
                                &json!({"status_code":200}),
                            )
                            .into(),
                        ))
                        .await
                        .unwrap();
                    }
                    Some(EV_TASK_REQUEST) => tasks += 1,
                    Some(EV_FINISH_SESSION) => {
                        let sid = frame.session_id.as_deref();
                        let pcm = vec![0x11u8, 0x00, 0xff, 0x00, (tasks as u8), 0];
                        let mut audio = vec![0x11, 0xb0, 0x00, 0x00];
                        audio.extend_from_slice(&(pcm.len() as u32).to_be_bytes());
                        audio.extend_from_slice(&pcm);
                        ws.send(Message::Binary(audio.into())).await.unwrap();
                        ws.send(Message::Binary(
                            server_event(
                                EV_SESSION_FINISHED,
                                sid,
                                None,
                                &json!({"status_code":200}),
                            )
                            .into(),
                        ))
                        .await
                        .unwrap();
                    }
                    _ => {}
                }
            }
            (tasks, speaker_seen)
        });
        let cfg = mock_config(format!("http://127.0.0.1:{port}"), "seed-tts-2.0", key_env);
        let service = crate::tts::TtsService::new(&cfg).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let first = dir.path().join("one.wav");
        let second = dir.path().join("two.wav");
        tokio::time::timeout(
            Duration::from_secs(10),
            service.synthesize_to_file("第一句", &first),
        )
        .await
        .unwrap()
        .unwrap();
        tokio::time::timeout(
            Duration::from_secs(10),
            service.synthesize_to_file("第二句", &second),
        )
        .await
        .unwrap()
        .unwrap();
        drop(service);
        let (tasks, speaker) = tokio::time::timeout(Duration::from_secs(2), server)
            .await
            .unwrap()
            .unwrap();
        std::env::remove_var(key_env);
        assert_eq!(
            tasks, 2,
            "two scenes must reuse the same WebSocket connection"
        );
        assert_eq!(speaker, "unit_voice");
        let one = std::fs::read(first).unwrap();
        let two = std::fs::read(second).unwrap();
        assert_eq!(one.len(), 44 + 6);
        assert_eq!(&one[44..], &[0x11, 0x00, 0xff, 0x00, 1, 0]);
        assert_eq!(&two[44..], &[0x11, 0x00, 0xff, 0x00, 2, 0]);
    }
}

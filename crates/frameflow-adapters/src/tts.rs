use crate::process::{args_with_placeholders, find_executable, run_command};
use frameflow_core::config::{ModelCandidate, TtsConfig, TtsProviderKind};
use frameflow_core::error::{FrameError, Result};
use serde_json::json;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const PCM_SAMPLE_RATE: u32 = 48_000;
pub const PCM_CHANNELS: u16 = 2;
pub const PCM_BYTES_PER_FRAME: u32 = 4;

/// One adapter for all speech providers. It writes a playable audio file for
/// each scene; `MediaEngine::normalize_pcm` turns it into the app's fixed
/// 48 kHz/stereo timeline format.
pub struct TtsService {
    config: TtsConfig,
    candidates: Vec<(String, TtsConfig)>,
    /// One HTTP client and one reusable Volc WebSocket session per candidate,
    /// aligned with `candidates` by index.
    clients: Vec<reqwest::Client>,
    sessions: Vec<tokio::sync::Mutex<Option<crate::volc_tts::WsSession>>>,
}

impl TtsService {
    pub fn new(config: &TtsConfig) -> Result<Self> {
        Self::build(vec![("默认渠道".to_string(), config.clone())])
    }

    fn build(candidates: Vec<(String, TtsConfig)>) -> Result<Self> {
        let Some(first) = candidates.first().map(|(_, config)| config.clone()) else {
            return Err(FrameError::Capability(
                "没有可用的语音合成渠道。请在设置 → 模型渠道启用语音合成能力，或改用系统语音。"
                    .into(),
            ));
        };
        let mut clients = Vec::with_capacity(candidates.len());
        for (_, config) in &candidates {
            let client = reqwest::Client::builder()
                .timeout(Duration::from_secs(config.timeout_secs.max(1)))
                .build()
                .map_err(|err| FrameError::External(format!("无法初始化配音 HTTP 客户端：{err}")))?;
            clients.push(client);
        }
        let sessions = (0..candidates.len())
            .map(|_| tokio::sync::Mutex::new(None))
            .collect();
        Ok(Self {
            config: first,
            candidates,
            clients,
            sessions,
        })
    }

    /// Build a speech service from ordered channel candidates. The first
    /// candidate is primary; when it is unavailable (quota, rate limit, auth,
    /// connect failure) synthesis falls back down the list.
    pub fn from_candidates(candidates: &[ModelCandidate<TtsConfig>]) -> Result<Self> {
        Self::build(
            candidates
                .iter()
                .map(|candidate| (candidate.channel_name.clone(), candidate.config.clone()))
                .collect(),
        )
    }

    pub fn provider_label(&self) -> String {
        match self.config.provider {
            TtsProviderKind::System => format!(
                "Windows 本机语音{}",
                self.config
                    .voice
                    .as_ref()
                    .map(|voice| format!(" · {voice}"))
                    .unwrap_or_default()
            ),
            TtsProviderKind::Silence => "静音轨（技术演示 / 测试）".into(),
            TtsProviderKind::OpenAi => format!(
                "OpenAI 兼容语音 · {}",
                self.config.voice.as_deref().unwrap_or("alloy")
            ),
            TtsProviderKind::Volc => format!(
                "火山引擎豆包语音 · {}",
                self.config
                    .voice
                    .as_deref()
                    .unwrap_or(crate::volc_tts::DEFAULT_SPEAKER)
            ),
            TtsProviderKind::Jianying => "剪映配音（使用剪映客户端，可能消耗积分）".into(),
            TtsProviderKind::Cli => format!(
                "本地配音命令 · {}",
                self.config
                    .cli
                    .command
                    .clone()
                    .unwrap_or_else(|| "未配置".into())
            ),
            TtsProviderKind::Unset => "未配置".into(),
        }
    }

    pub fn readiness(&self) -> (bool, String) {
        match self.config.provider {
            TtsProviderKind::System => {
                if cfg!(windows) {
                    (true, "使用 Windows 自带语音合成（SAPI）；不同系统语音包音色不同。".into())
                } else {
                    (false, "system 配音仅支持 Windows；请改用 openai 或 cli。".into())
                }
            }
            TtsProviderKind::Silence => (true, "仅用于测试/视觉预演，成片不会有人声。".into()),
            TtsProviderKind::Jianying => (false, "剪映配音通过剪映桌面助手生成；需要客户端已登录、已启用写入工具，并由剪映实际合成和导出，不能仅凭连接成功判断可用。".into()),
            TtsProviderKind::Volc => {
                let hint = crate::volc_tts::credential_hint(&self.config.api_key_env);
                let ready = crate::volc_tts::load_credentials(&self.config.api_key_env).is_some();
                (ready, hint)
            }
            TtsProviderKind::OpenAi => {
                let ready = frameflow_core::secrets::resolve(&self.config.api_key_env).is_some();
                if ready {
                    (true, format!("已找到密钥 {}（环境变量或内置凭据库）。", self.config.api_key_env))
                } else {
                    (false, format!("缺少密钥 {}。", self.config.api_key_env))
                }
            }
            TtsProviderKind::Cli => match &self.config.cli.command {
                None => (false, "未配置 tts.cli.command。".into()),
                Some(command) => {
                    let args_have_out = self.config.cli.args.iter().any(|arg| arg.contains("{out}"));
                    if !args_have_out {
                        (false, "tts.cli.args 必须包含 {out} 占位符。".into())
                    } else if find_executable(command).is_some() {
                        (true, format!("已配置 `{command}`，将等待它写出 WAV/MP3 等可解码音频。"))
                    } else {
                        (false, format!("找不到配音命令 `{command}`。"))
                    }
                }
            },
            TtsProviderKind::Unset => (false, "配音提供方未设置。".into()),
        }
    }

    pub async fn synthesize_to_file(&self, text: &str, output: &Path) -> Result<()> {
        self.synthesize_to_file_with_visemes(text, output, None).await
    }

    /// Synthesize narration and, when the selected provider exposes mouth
    /// poses (Windows SAPI System voice), also record its VisemeReached events
    /// as JSON keyframes. Other providers simply ignore the optional path;
    /// the renderer then falls back to its audio-envelope mouth track.
    pub async fn synthesize_to_file_with_visemes(
        &self,
        text: &str,
        output: &Path,
        viseme_output: Option<&Path>,
    ) -> Result<()> {
        if text.trim().is_empty() {
            return Err(FrameError::Validation("配音文本不能为空。".into()));
        }
        if let Some(parent) = output.parent() {
            std::fs::create_dir_all(parent)?;
        }
        if let Some(path) = viseme_output {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)?;
            }
        }
        let total = self.candidates.len();
        let mut failures: Vec<String> = Vec::new();
        let mut last_error: Option<FrameError> = None;
        for (index, (label, config)) in self.candidates.iter().enumerate() {
            if output.exists() {
                let _ = std::fs::remove_file(output);
            }
            if let Some(path) = viseme_output {
                let _ = std::fs::remove_file(path);
            }
            let client = &self.clients[index];
            let session = &self.sessions[index];
            match synthesize_with(config, client, session, text, output, viseme_output).await {
                Ok(()) => {
                    if !failures.is_empty() {
                        tracing::info!(channel = %label, "配音已自动降级到备用渠道");
                    }
                    return Ok(());
                }
                Err(err) => {
                    let has_next = index + 1 < total;
                    if has_next && tts_fallback_eligible(&err) {
                        tracing::warn!(channel = %label, error = %err, "配音渠道不可用，尝试下一个渠道");
                        failures.push(format!("{label}：{err}"));
                        last_error = Some(err);
                        continue;
                    }
                    if failures.is_empty() {
                        return Err(err);
                    }
                    return Err(FrameError::External(format!(
                        "{err}（此前已尝试：{}）",
                        failures.join("；")
                    )));
                }
            }
        }
        match last_error {
            Some(_err) if failures.len() > 1 => Err(FrameError::External(format!(
                "所有可用配音渠道均未成功：{}",
                failures.join("；")
            ))),
            Some(err) => Err(err),
            None => Err(FrameError::External("没有可用的大模型渠道。".into())),
        }
    }

    async fn synthesize_sapi(
        config: &TtsConfig,
        text: &str,
        output: &Path,
        viseme_output: Option<&Path>,
    ) -> Result<()> {
        if !cfg!(windows) {
            return Err(FrameError::Capability(
                "system 配音使用 Windows SAPI，仅支持 Windows；请改用 openai 或 cli。".into(),
            ));
        }
        let id = uuid::Uuid::new_v4().simple().to_string();
        let temp = std::env::temp_dir();
        let script_path = temp.join(format!("frameflow-sapi-{id}.ps1"));
        let text_path = temp.join(format!("frameflow-sapi-{id}.txt"));
        let output = absolute_path(output);
        std::fs::write(&script_path, SAPI_SCRIPT.as_bytes())?;
        std::fs::write(&text_path, text.as_bytes())?;
        let mut args = vec![
            "-NoProfile".to_string(),
            "-NonInteractive".to_string(),
            "-ExecutionPolicy".to_string(),
            "Bypass".to_string(),
            "-File".to_string(),
            script_path.to_string_lossy().to_string(),
            "-TextFile".to_string(),
            text_path.to_string_lossy().to_string(),
            "-OutputFile".to_string(),
            output.to_string_lossy().to_string(),
            "-Voice".to_string(),
            config.voice.clone().unwrap_or_default(),
            "-Rate".to_string(),
            config.rate.clamp(-10, 10).to_string(),
        ];
        if let Some(path) = viseme_output {
            args.push("-VisemeFile".to_string());
            args.push(absolute_path(path).to_string_lossy().to_string());
        }
        let result = run_command(
            "powershell.exe",
            &args,
            None,
            Duration::from_secs(config.timeout_secs.max(1)),
        )
        .await;
        let _ = std::fs::remove_file(&script_path);
        let _ = std::fs::remove_file(&text_path);
        let output_result = result?;
        if output_result.timed_out {
            return Err(FrameError::External(
                output_result.diagnostic("powershell.exe"),
            ));
        }
        if !output_result.success {
            return Err(FrameError::External(format!(
                "Windows 语音合成失败：{}",
                output_result.diagnostic("powershell.exe")
            )));
        }
        ensure_audio_written(&output)?;
        Ok(())
    }

    async fn synthesize_openai(
        config: &TtsConfig,
        client: &reqwest::Client,
        text: &str,
        output: &Path,
    ) -> Result<()> {
        let api_key = frameflow_core::secrets::resolve(&config.api_key_env).ok_or_else(|| {
            FrameError::Capability(format!(
                "未找到密钥 {}，无法调用配音接口。请在设置页填写密钥，或设置同名环境变量后重试。",
                config.api_key_env
            ))
        })?;
        let url = format!(
            "{}/audio/speech",
            config.base_url.trim_end_matches('/')
        );
        let body = json!({
            "model": config.model,
            "voice": config.voice.clone().unwrap_or_else(|| "alloy".into()),
            "input": text,
            "response_format": "wav"
        });
        let response = client
            .post(&url)
            .bearer_auth(api_key)
            .json(&body)
            .send()
            .await
            .map_err(|err| FrameError::External(format!("配音接口请求失败：{err}")))?;
        let status = response.status();
        let content_type = response
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .unwrap_or("")
            .to_string();
        let bytes = response
            .bytes()
            .await
            .map_err(|err| FrameError::External(format!("读取配音接口响应失败：{err}")))?;
        if !status.is_success() {
            return Err(FrameError::External(format!(
                "配音接口返回 HTTP {}：{}",
                status.as_u16(),
                tail_text(&String::from_utf8_lossy(&bytes), 700)
            )));
        }
        if bytes.is_empty() {
            return Err(FrameError::External("配音接口返回了空音频。".into()));
        }
        if content_type.to_lowercase().contains("json") {
            return Err(FrameError::External(format!(
                "配音接口返回 JSON 而非音频：{}",
                tail_text(&String::from_utf8_lossy(&bytes), 700)
            )));
        }
        write_bytes_atomic(output, &bytes)?;
        ensure_audio_written(output)?;
        Ok(())
    }

    async fn synthesize_cli(config: &TtsConfig, text: &str, output: &Path) -> Result<()> {
        let command = config.cli.command.clone().ok_or_else(|| {
            FrameError::Capability("配音提供方设为 cli，但未配置 tts.cli.command。".into())
        })?;
        if !config.cli.args.iter().any(|arg| arg.contains("{out}")) {
            return Err(FrameError::Capability(
                "tts.cli.args 至少需要一个 {out} 占位符来接收输出文件路径。".into(),
            ));
        }
        let id = uuid::Uuid::new_v4().simple().to_string();
        let text_file = std::env::temp_dir().join(format!("frameflow-tts-{id}.txt"));
        std::fs::write(&text_file, text.as_bytes())?;
        let output = absolute_path(output);
        let args = args_with_placeholders(
            &config.cli.args,
            &[
                ("text_file", text_file.to_string_lossy().to_string()),
                ("out", output.to_string_lossy().to_string()),
                ("voice", config.voice.clone().unwrap_or_default()),
            ],
        );
        let result = run_command(
            &command,
            &args,
            None,
            Duration::from_secs(config.cli.timeout_secs.max(1)),
        )
        .await;
        let _ = std::fs::remove_file(&text_file);
        let run = result?;
        if run.timed_out || !run.success {
            return Err(FrameError::External(format!(
                "本地配音命令失败：{}",
                run.diagnostic(&command)
            )));
        }
        ensure_audio_written(&output)?;
        Ok(())
    }
}

async fn synthesize_with(
    config: &TtsConfig,
    client: &reqwest::Client,
    session: &tokio::sync::Mutex<Option<crate::volc_tts::WsSession>>,
    text: &str,
    output: &Path,
    viseme_output: Option<&Path>,
) -> Result<()> {
    match config.provider {
            TtsProviderKind::Silence => {
                let seconds = config.min_scene_secs.clamp(0.5, 8.0) as f64;
                write_silent_wav(output, seconds)?;
                Ok(())
            }
            TtsProviderKind::System => TtsService::synthesize_sapi(config, text, output, viseme_output).await,
            TtsProviderKind::OpenAi => TtsService::synthesize_openai(config, client, text, output).await,
            TtsProviderKind::Volc => {
                let mut guard = session.lock().await;
                crate::volc_tts::synthesize(config, client, text, output, &mut guard).await
            }
            TtsProviderKind::Jianying => Err(FrameError::Capability(
                "剪映配音需要由小芽的剪映会话生成并导出，不能直接作为逐幕 TTS 调用。".into(),
            )),
            TtsProviderKind::Cli => TtsService::synthesize_cli(config, text, output).await,
            TtsProviderKind::Unset => Err(FrameError::Capability("配音提供方未设置。".into())),
    }
}

/// Whether a speech failure may safely be retried on the next channel.
/// Only clear refusals / unreachable channels qualify; timeouts never do.
fn tts_fallback_eligible(err: &FrameError) -> bool {
    match err {
        FrameError::Capability(_) => true,
        FrameError::External(message) => {
            let lower = message.to_lowercase();
            if lower.contains("超时") || lower.contains("timed out") || lower.contains("timeout") {
                return false;
            }
            if lower.contains("本地配音命令失败") || lower.contains("windows 语音合成失败") {
                return false;
            }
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
                "http 401",
                "http 402",
                "http 403",
                "http 404",
                "http 429",
                "http 500",
                "http 502",
                "http 503",
                "http 504",
                "未找到密钥",
                "请求失败",
                "error sending request",
                "connection",
                "connect",
                "unreachable",
            ]
            .iter()
            .any(|keyword| lower.contains(keyword))
        }
        _ => false,
    }
}

fn absolute_path(path: &Path) -> PathBuf {
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map(|cwd| cwd.join(path))
            .unwrap_or_else(|_| path.to_path_buf())
    }
}

fn ensure_audio_written(path: &Path) -> Result<()> {
    match std::fs::metadata(path) {
        Ok(meta) if meta.is_file() && meta.len() > 44 => Ok(()),
        _ => Err(FrameError::External(format!(
            "配音提供方没有写出有效音频文件：{}",
            path.display()
        ))),
    }
}

fn tail_text(text: &str, max_chars: usize) -> String {
    let trimmed = text.trim();
    let chars: Vec<char> = trimmed.chars().collect();
    if chars.len() <= max_chars {
        trimmed.to_string()
    } else {
        chars[chars.len() - max_chars..].iter().collect()
    }
}

fn write_bytes_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(parent)?;
    let temp = parent.join(format!(
        ".tts-{}.tmp",
        &uuid::Uuid::new_v4().simple().to_string()[..8]
    ));
    std::fs::write(&temp, bytes)?;
    if path.exists() {
        std::fs::remove_file(path)?;
    }
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// A valid silent WAV used by the `silence` provider (tests and visual previews).
pub fn write_silent_wav(path: &Path, seconds: f64) -> Result<()> {
    let frames = (seconds.max(0.05) * PCM_SAMPLE_RATE as f64).round() as usize;
    let data_len = frames * PCM_BYTES_PER_FRAME as usize;
    let mut bytes = Vec::with_capacity(44 + data_len);
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&((36 + data_len) as u32).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16_u32.to_le_bytes());
    bytes.extend_from_slice(&1_u16.to_le_bytes());
    bytes.extend_from_slice(&PCM_CHANNELS.to_le_bytes());
    bytes.extend_from_slice(&PCM_SAMPLE_RATE.to_le_bytes());
    bytes.extend_from_slice(&(PCM_SAMPLE_RATE * PCM_BYTES_PER_FRAME).to_le_bytes());
    bytes.extend_from_slice(&(PCM_CHANNELS * 2).to_le_bytes());
    bytes.extend_from_slice(&16_u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&(data_len as u32).to_le_bytes());
    bytes.resize(44 + data_len, 0);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, bytes)?;
    Ok(())
}

const SAPI_SCRIPT: &str = r#"param(
    [Parameter(Mandatory=$true)][string]$TextFile,
    [Parameter(Mandatory=$true)][string]$OutputFile,
    [string]$Voice = '',
    [int]$Rate = 0,
    [string]$VisemeFile = ''
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Speech
$text = [IO.File]::ReadAllText($TextFile, [Text.Encoding]::UTF8)
$synth = New-Object System.Speech.Synthesis.SpeechSynthesizer
$events = New-Object System.Collections.ArrayList
$handler = $null
try {
    if ($Voice -and $Voice.Trim().Length -gt 0) { $synth.SelectVoice($Voice.Trim()) }
    if ($Rate -lt -10) { $Rate = -10 }
    if ($Rate -gt 10) { $Rate = 10 }
    $synth.Rate = $Rate
    $dir = [IO.Path]::GetDirectoryName($OutputFile)
    if ($dir) { [IO.Directory]::CreateDirectory($dir) | Out-Null }
    if ($VisemeFile -and $VisemeFile.Trim().Length -gt 0) {
        $visemeDir = [IO.Path]::GetDirectoryName($VisemeFile)
        if ($visemeDir) { [IO.Directory]::CreateDirectory($visemeDir) | Out-Null }
        $handler = [System.EventHandler[System.Speech.Synthesis.VisemeReachedEventArgs]]{
            param($sender, $e)
            [void]$events.Add([pscustomobject]@{
                viseme = [int]$e.Viseme
                start_ms = [math]::Round($e.AudioPosition.TotalMilliseconds, 3)
                duration_ms = [math]::Round($e.Duration.TotalMilliseconds, 3)
            })
        }
        $synth.add_VisemeReached($handler)
    }
    $synth.SetOutputToWaveFile($OutputFile)
    $synth.Speak($text)
    if ($handler) {
        $synth.remove_VisemeReached($handler)
        $visemeFileDir = [IO.Path]::GetDirectoryName($VisemeFile)
        if ($visemeFileDir) { [IO.Directory]::CreateDirectory($visemeFileDir) | Out-Null }
        $json = ConvertTo-Json -InputObject @($events) -Depth 3 -Compress
        [IO.File]::WriteAllText($VisemeFile, $json, (New-Object System.Text.UTF8Encoding($false)))
    }
} finally {
    $synth.Dispose()
}
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silent_wav_has_riff_header() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("silence.wav");
        write_silent_wav(&path, 1.0).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(&bytes[0..4], b"RIFF");
        assert_eq!(&bytes[8..12], b"WAVE");
        assert_eq!(bytes.len(), 44 + 48_000 * 4);
    }

    #[tokio::test]
    async fn speech_falls_back_to_next_channel_on_quota_refusal() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::sync::Arc;
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use tokio::net::TcpListener;

        async fn serve(
            status: u16,
            content_type: &'static str,
            body: Vec<u8>,
        ) -> (String, Arc<AtomicUsize>) {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let addr = listener.local_addr().unwrap();
            let count = Arc::new(AtomicUsize::new(0));
            let counter = Arc::clone(&count);
            tokio::spawn(async move {
                loop {
                    let Ok((mut socket, _)) = listener.accept().await else {
                        break;
                    };
                    let body = body.clone();
                    let counter = Arc::clone(&counter);
                    tokio::spawn(async move {
                        let mut buf = vec![0u8; 65536];
                        let mut filled = 0usize;
                        loop {
                            let Ok(n) = socket.read(&mut buf[filled..]).await else {
                                return;
                            };
                            if n == 0 {
                                break;
                            }
                            filled += n;
                            let text = String::from_utf8_lossy(&buf[..filled]).to_string();
                            if let Some(pos) = text.find("\r\n\r\n") {
                                let len = text[..pos]
                                    .lines()
                                    .find_map(|line| {
                                        line.to_ascii_lowercase()
                                            .strip_prefix("content-length:")
                                            .map(|v| v.trim().parse::<usize>().unwrap_or(0))
                                    })
                                    .unwrap_or(0);
                                if filled >= pos + 4 + len {
                                    break;
                                }
                            }
                        }
                        counter.fetch_add(1, Ordering::SeqCst);
                        let head = format!(
                            "HTTP/1.1 {status} X\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            body.len()
                        );
                        let _ = socket.write_all(head.as_bytes()).await;
                        let _ = socket.write_all(&body).await;
                        let _ = socket.shutdown().await;
                    });
                }
            });
            (format!("http://{addr}/v1"), count)
        }

        let key_a = "FRAMEFLOW_TEST_TTS_FALLBACK_A";
        let key_b = "FRAMEFLOW_TEST_TTS_FALLBACK_B";
        std::env::set_var(key_a, "tts-key-a");
        std::env::set_var(key_b, "tts-key-b");
        let dir = tempfile::tempdir().unwrap();
        let sample_wav = dir.path().join("sample.wav");
        write_silent_wav(&sample_wav, 0.2).unwrap();
        let wav = std::fs::read(&sample_wav).unwrap();
        let (url_a, count_a) = serve(
            402,
            "application/json",
            br#"{"error":{"message":"insufficient quota"}}"#.to_vec(),
        )
        .await;
        let (url_b, count_b) = serve(200, "audio/wav", wav).await;

        let make = |url: String, key: &str| TtsConfig {
            partner_voice: None,
            provider: TtsProviderKind::OpenAi,
            voice: Some("nova".into()),
            model: "tts-1".into(),
            base_url: url,
            api_key_env: key.into(),
            timeout_secs: 10,
            ..TtsConfig::default()
        };
        let candidates = vec![
            ModelCandidate {
                channel_id: "a".into(),
                channel_name: "主语音渠道".into(),
                config: make(url_a, key_a),
            },
            ModelCandidate {
                channel_id: "b".into(),
                channel_name: "备用语音渠道".into(),
                config: make(url_b, key_b),
            },
        ];
        let service = TtsService::from_candidates(&candidates).unwrap();
        let output = dir.path().join("out.wav");
        service.synthesize_to_file("你好，这是降级测试。", &output).await.unwrap();
        assert!(output.is_file() && std::fs::metadata(&output).unwrap().len() > 44);
        assert_eq!(count_a.load(Ordering::SeqCst), 1);
        assert_eq!(count_b.load(Ordering::SeqCst), 1);
        std::env::remove_var(key_a);
        std::env::remove_var(key_b);
    }
}

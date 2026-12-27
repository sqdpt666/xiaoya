use crate::process::{args_with_placeholders, find_executable, run_command};
use frameflow_core::config::{TtsConfig, TtsProviderKind};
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
    client: reqwest::Client,
    volc_session: tokio::sync::Mutex<Option<crate::volc_tts::WsSession>>,
}

impl TtsService {
    pub fn new(config: &TtsConfig) -> Result<Self> {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(config.timeout_secs.max(1)))
            .build()
            .map_err(|err| FrameError::External(format!("无法初始化配音 HTTP 客户端：{err}")))?;
        Ok(Self {
            config: config.clone(),
            client,
            volc_session: tokio::sync::Mutex::new(None),
        })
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
                let ready = std::env::var(&self.config.api_key_env)
                    .map(|value| !value.trim().is_empty())
                    .unwrap_or(false);
                if ready {
                    (true, format!("已从环境变量 {} 读取密钥。", self.config.api_key_env))
                } else {
                    (false, format!("缺少环境变量 {}。", self.config.api_key_env))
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
        if output.exists() {
            let _ = std::fs::remove_file(output);
        }
        if let Some(path) = viseme_output {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let _ = std::fs::remove_file(path);
        }
        match self.config.provider {
            TtsProviderKind::Silence => {
                let seconds = self.config.min_scene_secs.clamp(0.5, 8.0) as f64;
                write_silent_wav(output, seconds)?;
                Ok(())
            }
            TtsProviderKind::System => self.synthesize_sapi(text, output, viseme_output).await,
            TtsProviderKind::OpenAi => self.synthesize_openai(text, output).await,
            TtsProviderKind::Volc => {
                let mut session = self.volc_session.lock().await;
                crate::volc_tts::synthesize(&self.config, &self.client, text, output, &mut session)
                    .await
            }
            TtsProviderKind::Jianying => Err(FrameError::Capability(
                "剪映配音需要由小芽的剪映会话生成并导出，不能直接作为逐幕 TTS 调用。".into(),
            )),
            TtsProviderKind::Cli => self.synthesize_cli(text, output).await,
            TtsProviderKind::Unset => Err(FrameError::Capability("配音提供方未设置。".into())),
        }
    }

    async fn synthesize_sapi(
        &self,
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
            self.config.voice.clone().unwrap_or_default(),
            "-Rate".to_string(),
            self.config.rate.clamp(-10, 10).to_string(),
        ];
        if let Some(path) = viseme_output {
            args.push("-VisemeFile".to_string());
            args.push(absolute_path(path).to_string_lossy().to_string());
        }
        let result = run_command(
            "powershell.exe",
            &args,
            None,
            Duration::from_secs(self.config.timeout_secs.max(1)),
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

    async fn synthesize_openai(&self, text: &str, output: &Path) -> Result<()> {
        let api_key = std::env::var(&self.config.api_key_env)
            .ok()
            .filter(|value| !value.trim().is_empty())
            .ok_or_else(|| {
                FrameError::Capability(format!(
                    "未设置环境变量 {}，无法调用配音接口。",
                    self.config.api_key_env
                ))
            })?;
        let url = format!(
            "{}/audio/speech",
            self.config.base_url.trim_end_matches('/')
        );
        let body = json!({
            "model": self.config.model,
            "voice": self.config.voice.clone().unwrap_or_else(|| "alloy".into()),
            "input": text,
            "response_format": "wav"
        });
        let response = self
            .client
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
        crate::tts::write_bytes_atomic(output, &bytes)?;
        ensure_audio_written(output)?;
        Ok(())
    }

    async fn synthesize_cli(&self, text: &str, output: &Path) -> Result<()> {
        let command = self.config.cli.command.clone().ok_or_else(|| {
            FrameError::Capability("配音提供方设为 cli，但未配置 tts.cli.command。".into())
        })?;
        if !self.config.cli.args.iter().any(|arg| arg.contains("{out}")) {
            return Err(FrameError::Capability(
                "tts.cli.args 至少需要一个 {out} 占位符来接收输出文件路径。".into(),
            ));
        }
        let id = uuid::Uuid::new_v4().simple().to_string();
        let text_file = std::env::temp_dir().join(format!("frameflow-tts-{id}.txt"));
        std::fs::write(&text_file, text.as_bytes())?;
        let output = absolute_path(output);
        let args = args_with_placeholders(
            &self.config.cli.args,
            &[
                ("text_file", text_file.to_string_lossy().to_string()),
                ("out", output.to_string_lossy().to_string()),
                ("voice", self.config.voice.clone().unwrap_or_default()),
            ],
        );
        let result = run_command(
            &command,
            &args,
            None,
            Duration::from_secs(self.config.cli.timeout_secs.max(1)),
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
}

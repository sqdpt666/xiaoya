//! The public media engine: ffmpeg/ffprobe discovery, probing, PCM/WAV I/O,
//! video rendering orchestration and cover delegation.

use crate::cover;
use crate::render;
use frameflow_core::config::VideoConfig;
use frameflow_core::models::{AssetKind, PresenterKind, Project, Timeline, VideoProbe};
use frameflow_core::{FrameError, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tiny_skia::Pixmap;

#[path = "inspection.rs"]
mod inspection;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssetMetadata {
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub duration_ms: Option<u64>,
    pub mime: Option<String>,
    pub stream_kind: Option<String>,
}

pub struct RenderVideoJob<'a> {
    pub project: &'a Project,
    pub timeline: &'a Timeline,
    pub output: &'a Path,
    pub voice_wav: &'a Path,
    pub bgm: Option<&'a Path>,
    pub assets: &'a HashMap<String, PathBuf>,
    /// Short on-screen credit labels keyed by asset id. Only assets with both
    /// a license and a source URL should have an entry.
    pub asset_credits: &'a HashMap<String, String>,
    pub clips: &'a std::collections::HashSet<String>,
    /// Subset of `clips` that are AI-generated. These are looped to fill their
    /// scene instead of freeze-framing the last frame. Manually supplied clips
    /// keep the existing "trim, then hold last frame" behaviour.
    pub ai_clips: &'a std::collections::HashSet<String>,
    pub video: &'a VideoConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RenderReport {
    pub video: VideoProbe,
    pub frames: u64,
    pub elapsed_ms: u64,
}

/// A discovered ffmpeg/ffprobe pair. Building an engine validates that both
/// programs can actually run; failures are reported as typed `FrameError`s.
#[derive(Debug, Clone)]
pub struct MediaEngine {
    ffmpeg: PathBuf,
    ffprobe: PathBuf,
}

// ---------------------------------------------------------------------------
// Process helpers
// ---------------------------------------------------------------------------

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// The desktop app is a GUI-subsystem process: console children launched
/// without this flag receive their own visible console window. Every media
/// helper talks through pipes/files, so none of them need a visible console.
fn hidden_command(program: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut command = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

fn tail_text(bytes: &[u8], max_chars: usize) -> String {
    let text = String::from_utf8_lossy(bytes);
    let trimmed = text.trim();
    let count = trimmed.chars().count();
    if count <= max_chars {
        trimmed.to_string()
    } else {
        trimmed.chars().skip(count - max_chars).collect::<String>()
    }
}

fn find_in_path(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    let has_ext = Path::new(name).extension().is_some();
    for dir in std::env::split_paths(&path) {
        let dir = if dir.as_os_str().is_empty() {
            PathBuf::from(".")
        } else {
            dir
        };
        let candidate = dir.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
        #[cfg(windows)]
        if !has_ext {
            for ext in ["exe", "cmd", "bat", "com"] {
                let candidate = dir.join(format!("{name}.{ext}"));
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }
    None
}

fn resolve_program(override_value: Option<&str>, default_name: &str) -> Option<PathBuf> {
    match override_value {
        Some(raw) => {
            let raw = raw.trim();
            if raw.is_empty() {
                return None;
            }
            let p = PathBuf::from(raw);
            if p.is_absolute() || p.components().count() > 1 {
                if p.is_file() {
                    Some(p)
                } else {
                    None
                }
            } else {
                find_in_path(raw).or_else(|| if p.is_file() { Some(p) } else { None })
            }
        }
        None => find_in_path(default_name),
    }
}

static LOG_COUNTER: AtomicU64 = AtomicU64::new(0);

/// ffmpeg's stderr is redirected to this owned temp file; reading it after the
/// process exits avoids pipe-buffer deadlocks on long encodes.
struct TempLog {
    path: PathBuf,
}

/// Owned temporary media input, removed when the render call leaves scope.
struct TempFile {
    path: PathBuf,
}

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

fn create_temp_sfx() -> Result<(TempFile, PathBuf)> {
    let dir = std::env::temp_dir();
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    for _ in 0..16 {
        let seq = LOG_COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = dir.join(format!(
            "frameflow-sfx-{}-{nanos}-{seq}.wav",
            std::process::id()
        ));
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(file) => {
                drop(file);
                return Ok((TempFile { path: path.clone() }, path));
            }
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(err) => {
                return Err(FrameError::Io(std::io::Error::new(
                    err.kind(),
                    format!("无法创建角色音效临时文件（{}）：{err}", dir.display()),
                )));
            }
        }
    }
    Err(FrameError::Io(std::io::Error::new(
        std::io::ErrorKind::AlreadyExists,
        "无法创建唯一的角色音效临时文件",
    )))
}

impl Drop for TempLog {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

fn create_log_file() -> Result<(TempLog, File)> {
    let dir = std::env::temp_dir();
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    for _ in 0..16 {
        let seq = LOG_COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = dir.join(format!(
            "frameflow-media-{}-{nanos}-{seq}.log",
            std::process::id()
        ));
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(file) => return Ok((TempLog { path }, file)),
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(err) => {
                return Err(FrameError::Io(std::io::Error::new(
                    err.kind(),
                    format!("无法创建 ffmpeg 日志临时文件（{}）：{err}", dir.display()),
                )));
            }
        }
    }
    Err(FrameError::Io(std::io::Error::new(
        std::io::ErrorKind::AlreadyExists,
        "无法创建唯一的 ffmpeg 日志临时文件",
    )))
}

fn read_log_tail(path: &Path, max_chars: usize) -> String {
    match fs::read(path) {
        Ok(bytes) => tail_text(&bytes, max_chars),
        Err(_) => String::new(),
    }
}

fn exit_description(status: std::process::ExitStatus) -> String {
    match status.code() {
        Some(code) => format!("退出码 {code}"),
        None => "进程被信号终止".to_string(),
    }
}

// ---------------------------------------------------------------------------
// ffprobe JSON parsing helpers
// ---------------------------------------------------------------------------

fn parse_number(value: Option<&Value>) -> Option<f64> {
    match value? {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse::<f64>().ok(),
        _ => None,
    }
}

fn parse_positive_number(value: Option<&Value>) -> Option<f64> {
    parse_number(value).filter(|v| v.is_finite() && *v > 0.0)
}

fn parse_rate(value: Option<&Value>) -> Option<f64> {
    let raw = value?.as_str()?.trim();
    if let Some((num, den)) = raw.split_once('/') {
        let num = num.trim().parse::<f64>().ok()?;
        let den = den.trim().parse::<f64>().ok()?;
        if num > 0.0 && den > 0.0 && num.is_finite() && den.is_finite() {
            return Some(num / den);
        }
        return None;
    }
    raw.parse::<f64>()
        .ok()
        .filter(|v| v.is_finite() && *v > 0.0)
}

fn streams_of(value: &Value) -> &[Value] {
    value
        .get("streams")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[])
}

fn codec_type(stream: &Value) -> &str {
    stream
        .get("codec_type")
        .and_then(Value::as_str)
        .unwrap_or("")
}

fn stream_codec(stream: &Value) -> String {
    stream
        .get("codec_name")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

fn format_field<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    value.get("format").and_then(|format| format.get(key))
}

fn format_name(value: &Value) -> String {
    format_field(value, "format_name")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_ascii_lowercase()
}

/// Read duration from format first, then from the longest stream.
fn probe_duration(value: &Value) -> Option<f64> {
    if let Some(d) = parse_positive_number(format_field(value, "duration")) {
        return Some(d);
    }
    streams_of(value)
        .iter()
        .filter_map(|stream| parse_positive_number(stream.get("duration")))
        .fold(None, |acc: Option<f64>, d| {
            Some(acc.map_or(d, |a| a.max(d)))
        })
}

fn tags_mime(value: &Value) -> Option<String> {
    let tags = format_field(value, "tags")?.as_object()?;
    for (key, val) in tags {
        if key.eq_ignore_ascii_case("mime_type") || key.eq_ignore_ascii_case("mimetype") {
            if let Some(text) = val.as_str() {
                let text = text.trim();
                if text.contains('/') {
                    return Some(text.to_string());
                }
            }
        }
    }
    None
}

fn mime_from_extension(ext: &str) -> Option<&'static str> {
    Some(match ext {
        "png" | "apng" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "bmp" => "image/bmp",
        "tif" | "tiff" => "image/tiff",
        "wav" => "audio/wav",
        "mp3" => "audio/mpeg",
        "flac" => "audio/flac",
        "ogg" | "oga" | "opus" => "audio/ogg",
        "aac" => "audio/aac",
        "m4a" => "audio/mp4",
        "wma" => "audio/x-ms-wma",
        "amr" => "audio/amr",
        "mp4" | "m4v" => "video/mp4",
        "mov" => "video/quicktime",
        "webm" => "video/webm",
        "mkv" => "video/x-matroska",
        "avi" => "video/x-msvideo",
        "flv" => "video/x-flv",
        "ts" => "video/mp2t",
        "3gp" => "video/3gpp",
        "mpg" | "mpeg" => "video/mpeg",
        _ => return None,
    })
}

fn guess_mime(kind: &str, fmt: &str, codec: &str, ext: &str) -> Option<String> {
    let from_ext = mime_from_extension(ext).filter(|mime| mime.starts_with(&format!("{kind}/")));
    if let Some(mime) = from_ext {
        return Some(mime.to_string());
    }
    let guessed = match kind {
        "image" => {
            if fmt.contains("png") || codec == "png" || codec == "apng" {
                Some("image/png")
            } else if fmt.contains("jpeg")
                || fmt.contains("mjpeg")
                || codec == "mjpeg"
                || codec == "jpeg"
            {
                Some("image/jpeg")
            } else if fmt.contains("webp") || codec == "webp" {
                Some("image/webp")
            } else if fmt.contains("gif") || codec == "gif" {
                Some("image/gif")
            } else if fmt.contains("bmp") || codec == "bmp" {
                Some("image/bmp")
            } else if fmt.contains("tiff") || codec == "tiff" {
                Some("image/tiff")
            } else {
                None
            }
        }
        "audio" => {
            if fmt.contains("wav") || codec.starts_with("pcm_") {
                Some("audio/wav")
            } else if fmt.contains("mp3") || codec == "mp3" {
                Some("audio/mpeg")
            } else if fmt.contains("flac") || codec == "flac" {
                Some("audio/flac")
            } else if fmt.contains("ogg")
                || fmt.contains("opus")
                || codec == "opus"
                || codec == "vorbis"
            {
                Some("audio/ogg")
            } else if fmt.contains("aac") || codec == "aac" {
                Some("audio/aac")
            } else if fmt.contains("mp4") || fmt.contains("mov") || fmt.contains("m4a") {
                Some("audio/mp4")
            } else if fmt.contains("matroska") || fmt.contains("webm") {
                Some("audio/webm")
            } else {
                None
            }
        }
        "video" => {
            if fmt.contains("mp4") || fmt.contains("mov") || fmt.contains("3gp") {
                if fmt.contains("3gp") {
                    Some("video/3gpp")
                } else if fmt.contains("mov") && !fmt.contains("mp4") {
                    Some("video/quicktime")
                } else {
                    Some("video/mp4")
                }
            } else if fmt.contains("webm") || fmt.contains("matroska") {
                if matches!(codec, "vp8" | "vp9" | "av1") || fmt.contains("webm") {
                    Some("video/webm")
                } else {
                    Some("video/x-matroska")
                }
            } else if fmt.contains("avi") {
                Some("video/x-msvideo")
            } else if fmt.contains("flv") {
                Some("video/x-flv")
            } else if fmt.contains("mpegts") {
                Some("video/mp2t")
            } else if fmt.contains("mpeg") {
                Some("video/mpeg")
            } else {
                None
            }
        }
        _ => None,
    };
    guessed.map(str::to_string)
}

impl MediaEngine {
    /// Non-executable placeholder for a workspace opened in repair mode.
    /// An empty path cannot resolve to a different binary through PATH.
    pub fn unavailable() -> Self {
        Self {
            ffmpeg: PathBuf::new(),
            ffprobe: PathBuf::new(),
        }
    }

    /// Discover `ffmpeg` / `ffprobe`. With `None` overrides both are searched
    /// on `PATH`; explicit overrides may be an absolute path or a command name.
    /// Both programs are executed with `-version` before this returns so a
    /// non-runnable binary fails here instead of mid-render.
    pub fn discover(ffmpeg_override: Option<&str>, ffprobe_override: Option<&str>) -> Result<Self> {
        let ffmpeg = resolve_program(ffmpeg_override, "ffmpeg").ok_or_else(|| {
            FrameError::Capability(match ffmpeg_override {
                Some(raw) if !raw.trim().is_empty() => {
                    format!("找不到 ffmpeg 可执行文件：`{}`", raw.trim())
                }
                _ => "找不到 ffmpeg；请安装 ffmpeg 并加入 PATH，或设置 ffmpeg 路径。".to_string(),
            })
        })?;
        let ffprobe = resolve_program(ffprobe_override, "ffprobe").ok_or_else(|| {
            FrameError::Capability(match ffprobe_override {
                Some(raw) if !raw.trim().is_empty() => {
                    format!("找不到 ffprobe 可执行文件：`{}`", raw.trim())
                }
                _ => {
                    "找不到 ffprobe；请安装 ffprobe 并加入 PATH，或设置 ffprobe 路径。".to_string()
                }
            })
        })?;
        let engine = Self { ffmpeg, ffprobe };
        engine.verify_program(&engine.ffmpeg, "ffmpeg")?;
        engine.verify_program(&engine.ffprobe, "ffprobe")?;
        Ok(engine)
    }

    fn verify_program(&self, program: &Path, label: &str) -> Result<()> {
        let output = hidden_command(program)
            .arg("-version")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .map_err(|err| {
                FrameError::Capability(format!("{label}（{}）无法运行：{err}", program.display()))
            })?;
        let expected = format!("{label} version ");
        let version = String::from_utf8_lossy(&output.stdout);
        if !output.status.success()
            || !version
                .trim_start()
                .to_ascii_lowercase()
                .starts_with(&expected)
        {
            return Err(FrameError::Capability(format!(
                "{label} 无法运行或版本信息不匹配。"
            )));
        }
        Ok(())
    }

    /// First line of `ffmpeg -version` (contains the version number).
    pub fn ffmpeg_version(&self) -> Result<String> {
        let output = hidden_command(&self.ffmpeg)
            .arg("-version")
            .stdin(Stdio::null())
            .output()
            .map_err(|err| {
                FrameError::External(format!(
                    "无法运行 ffmpeg（{}）：{err}",
                    self.ffmpeg.display()
                ))
            })?;
        if !output.status.success() {
            return Err(FrameError::External(format!(
                "ffmpeg -version 失败（{}）：{}",
                exit_description(output.status),
                tail_text(&output.stderr, 1200)
            )));
        }
        let text = String::from_utf8_lossy(&output.stdout);
        let line = text
            .lines()
            .map(str::trim)
            .find(|line| !line.is_empty())
            .unwrap_or("ffmpeg (version unknown)");
        Ok(line.to_string())
    }

    fn ffprobe_json(&self, path: &Path) -> Result<Value> {
        let output = hidden_command(&self.ffprobe)
            .args([
                "-v",
                "error",
                "-print_format",
                "json",
                "-show_format",
                "-show_streams",
            ])
            .arg(path)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .map_err(|err| {
                FrameError::External(format!(
                    "无法运行 ffprobe（{}）：{err}",
                    self.ffprobe.display()
                ))
            })?;
        if !output.status.success() {
            let tail = tail_text(&output.stderr, 2000);
            return Err(FrameError::External(format!(
                "ffprobe 无法读取 {}（{}）：{}",
                path.display(),
                exit_description(output.status),
                if tail.is_empty() {
                    "没有错误输出".to_string()
                } else {
                    tail
                }
            )));
        }
        serde_json::from_slice::<Value>(&output.stdout).map_err(|err| {
            FrameError::External(format!(
                "ffprobe 返回的 JSON 无法解析（{}）：{err}",
                path.display()
            ))
        })
    }

    /// Probe a rendered or user-supplied video file. Width/height/fps/duration
    /// and codec names come from the real container streams.
    pub fn probe_video(&self, path: &Path) -> Result<VideoProbe> {
        if !path.is_file() {
            return Err(FrameError::NotFound(format!(
                "视频文件不存在：{}",
                path.display()
            )));
        }
        let value = self.ffprobe_json(path)?;
        let streams = streams_of(&value);
        let video = streams
            .iter()
            .find(|stream| codec_type(stream) == "video")
            .ok_or_else(|| {
                FrameError::Validation(format!(
                    "{} 中没有视频流，无法作为成片探测。",
                    path.display()
                ))
            })?;
        let width = video.get("width").and_then(Value::as_u64).unwrap_or(0) as u32;
        let height = video.get("height").and_then(Value::as_u64).unwrap_or(0) as u32;
        if width == 0 || height == 0 {
            return Err(FrameError::External(format!(
                "ffprobe 未返回 {} 的有效视频宽高。",
                path.display()
            )));
        }
        let fps = parse_rate(video.get("avg_frame_rate"))
            .or_else(|| parse_rate(video.get("r_frame_rate")))
            .unwrap_or(0.0);
        let duration_sec = probe_duration(&value).unwrap_or(0.0);
        let video_codec = stream_codec(video);
        let audio_codec = streams
            .iter()
            .find(|stream| codec_type(stream) == "audio")
            .map(|stream| {
                let codec = stream_codec(stream);
                if codec.is_empty() {
                    "unknown".to_string()
                } else {
                    codec
                }
            });
        let size_bytes = parse_number(format_field(&value, "size"))
            .filter(|v| v.is_finite() && *v >= 0.0)
            .map(|v| v.round() as u64)
            .or_else(|| fs::metadata(path).ok().map(|meta| meta.len()))
            .unwrap_or(0);
        Ok(VideoProbe {
            width,
            height,
            fps,
            duration_sec,
            video_codec,
            audio_codec,
            size_bytes,
        })
    }

    /// Probe any asset ffprobe understands. Images, audio-only files (even
    /// with embedded cover art) and videos are classified into `image`,
    /// `audio`, `video` or `other`.
    pub fn probe_asset(&self, path: &Path) -> Result<AssetMetadata> {
        if !path.is_file() {
            return Err(FrameError::NotFound(format!(
                "素材文件不存在：{}",
                path.display()
            )));
        }
        let value = self.ffprobe_json(path)?;
        let streams = streams_of(&value);
        let fmt = format_name(&value);
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let audio_streams: Vec<&Value> = streams
            .iter()
            .filter(|stream| codec_type(stream) == "audio")
            .collect();
        let video_streams: Vec<&Value> = streams
            .iter()
            .filter(|stream| codec_type(stream) == "video")
            .collect();
        let main_video = video_streams.iter().copied().find(|stream| {
            stream
                .pointer("/disposition/attached_pic")
                .and_then(Value::as_u64)
                .unwrap_or(0)
                == 0
        });
        let has_audio = !audio_streams.is_empty();
        let image_format = [
            "png_pipe",
            "jpeg_pipe",
            "mjpeg_pipe",
            "webp_pipe",
            "bmp_pipe",
            "tiff_pipe",
            "ppm_pipe",
            "pam_pipe",
            "svg_pipe",
            "gif",
            "image2",
            "image2pipe",
            "ico",
            "apng",
        ]
        .iter()
        .any(|needle| fmt.contains(needle));
        let duration = probe_duration(&value);
        let kind: &str = if image_format {
            "image"
        } else if has_audio && main_video.is_some() {
            "video"
        } else if has_audio {
            "audio"
        } else if main_video.is_some() {
            if duration.is_some() {
                "video"
            } else {
                "image"
            }
        } else if !video_streams.is_empty() {
            "image"
        } else {
            "other"
        };
        let chosen = match kind {
            "image" => video_streams.first().copied(),
            "video" => main_video.or_else(|| video_streams.first().copied()),
            _ => None,
        };
        let width = chosen
            .and_then(|s| s.get("width"))
            .and_then(Value::as_u64)
            .filter(|v| *v > 0)
            .map(|v| v as u32);
        let height = chosen
            .and_then(|s| s.get("height"))
            .and_then(Value::as_u64)
            .filter(|v| *v > 0)
            .map(|v| v as u32);
        let duration_ms = duration.map(|secs| (secs.max(0.0) * 1000.0).round() as u64);
        let codec = chosen.map(stream_codec).unwrap_or_else(|| {
            audio_streams
                .first()
                .map(|s| stream_codec(s))
                .unwrap_or_default()
        });
        let tag_mime = tags_mime(&value);
        let mime = match tag_mime {
            Some(tag) if tag.starts_with(&format!("{kind}/")) || kind == "other" => Some(tag),
            _ => guess_mime(kind, &fmt, &codec, &ext),
        };
        Ok(AssetMetadata {
            width,
            height,
            duration_ms,
            mime,
            stream_kind: Some(kind.to_string()),
        })
    }

    /// Decode any audio input to raw 48 kHz stereo interleaved signed 16-bit
    /// little-endian PCM via ffmpeg stdout.
    pub fn normalize_pcm(&self, input: &Path) -> Result<Vec<u8>> {
        if !input.is_file() {
            return Err(FrameError::NotFound(format!(
                "音频文件不存在：{}",
                input.display()
            )));
        }
        let output = hidden_command(&self.ffmpeg)
            .args(["-hide_banner", "-loglevel", "error", "-nostdin", "-i"])
            .arg(input)
            .args([
                "-vn",
                "-map",
                "0:a:0",
                "-ac",
                "2",
                "-ar",
                "48000",
                "-f",
                "s16le",
                "-acodec",
                "pcm_s16le",
                "pipe:1",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .map_err(|err| {
                FrameError::External(format!(
                    "无法运行 ffmpeg（{}）：{err}",
                    self.ffmpeg.display()
                ))
            })?;
        if !output.status.success() {
            let tail = tail_text(&output.stderr, 2000);
            return Err(FrameError::External(format!(
                "ffmpeg 音频规范化失败（{}，{}）：{}",
                input.display(),
                exit_description(output.status),
                if tail.is_empty() {
                    "没有错误输出".to_string()
                } else {
                    tail
                }
            )));
        }
        let mut pcm = output.stdout;
        // Keep only whole stereo frames (4 bytes each).
        let aligned = pcm.len() - pcm.len() % 4;
        pcm.truncate(aligned);
        Ok(pcm)
    }

    /// Write a canonical 44-byte RIFF/WAVE header for 48 kHz stereo s16le PCM.
    pub fn write_wav(&self, path: &Path, pcm: &[u8]) -> Result<()> {
        if pcm.len() > (u32::MAX - 36) as usize {
            return Err(FrameError::Validation(
                "PCM 数据过大，超出 WAV (RIFF 32-bit) 可表示的 4 GiB 限制。".into(),
            ));
        }
        let data_len = pcm.len() as u32;
        let mut bytes = Vec::with_capacity(44 + pcm.len());
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&(36u32 + data_len).to_le_bytes());
        bytes.extend_from_slice(b"WAVE");
        bytes.extend_from_slice(b"fmt ");
        bytes.extend_from_slice(&16u32.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes()); // PCM
        bytes.extend_from_slice(&2u16.to_le_bytes()); // channels
        bytes.extend_from_slice(&48_000u32.to_le_bytes()); // sample rate
        bytes.extend_from_slice(&192_000u32.to_le_bytes()); // byte rate = 48000 * 2 * 2
        bytes.extend_from_slice(&4u16.to_le_bytes()); // block align
        bytes.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&data_len.to_le_bytes());
        bytes.extend_from_slice(pcm);
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent).map_err(|err| {
                    FrameError::Io(std::io::Error::new(
                        err.kind(),
                        format!("无法创建 WAV 输出目录 {}：{err}", parent.display()),
                    ))
                })?;
            }
        }
        fs::write(path, &bytes).map_err(|err| {
            FrameError::Io(std::io::Error::new(
                err.kind(),
                format!("无法写入 WAV 文件 {}：{err}", path.display()),
            ))
        })?;
        Ok(())
    }

    /// Render the full vertical video: custom-painted frames streamed to
    /// ffmpeg stdin as RGBA, H.264/yuv420p + AAC, faststart MP4.
    pub fn render_video(&self, job: &RenderVideoJob<'_>) -> Result<RenderReport> {
        let started = Instant::now();
        let style = &job.project.style;
        let (w, h, fps) = (style.width, style.height, style.fps);
        if job.output.as_os_str().is_empty() {
            return Err(FrameError::Validation(
                "输出路径为空，无法渲染视频。".into(),
            ));
        }
        if !job.voice_wav.is_file() {
            return Err(FrameError::NotFound(format!(
                "配音文件不存在：{}",
                job.voice_wav.display()
            )));
        }
        if let Some(bgm) = job.bgm {
            if !bgm.is_file() {
                return Err(FrameError::NotFound(format!(
                    "背景音乐文件不存在：{}",
                    bgm.display()
                )));
            }
        }
        let preset = job.video.preset.trim();
        if preset.is_empty() {
            return Err(FrameError::Validation("video.preset 不能为空。".into()));
        }
        if job.video.crf > 51 {
            return Err(FrameError::Validation(format!(
                "video.crf={} 超出 H.264 范围 0–51。",
                job.video.crf
            )));
        }

        // Build every scene, font, plate and image backdrop before spawning
        // ffmpeg, so input mistakes never leave a half-encoded file or child.
        let mut renderer = render::prepare_video(job)?;
        let total_frames = renderer.total_frames();
        let total_secs = total_frames as f64 / fps as f64;
        let mascot = job.project.creative.as_ref().and_then(|b| b.presenter)
            == Some(PresenterKind::Mascot)
            && job.timeline.scenes.iter().any(|scene| scene.visual_asset.is_none());
        let mut sfx_guard: Option<TempFile> = None;
        let sfx_path = if mascot {
            let (guard, path) = create_temp_sfx()?;
            self.write_wav(
                &path,
                &render::mascot_sfx_pcm(job.timeline, total_secs, &renderer.mascot_beat_cues()),
            )?;
            sfx_guard = Some(guard);
            Some(path)
        } else {
            None
        };

        if let Some(parent) = job.output.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent).map_err(|err| {
                    FrameError::Io(std::io::Error::new(
                        err.kind(),
                        format!("无法创建输出目录 {}：{err}", parent.display()),
                    ))
                })?;
            }
        }
        let (log, log_file) = create_log_file()?;
        let has_sfx = sfx_path.is_some();
        let mut graph = build_filter_graph(total_secs, job.bgm.is_some(), has_sfx);
        let mut cmd = hidden_command(&self.ffmpeg);
        cmd.arg("-hide_banner")
            .args(["-loglevel", "error", "-y", "-nostats"])
            .args(["-f", "rawvideo", "-pixel_format", "rgba", "-video_size"])
            .arg(format!("{w}x{h}"))
            .args(["-framerate", &fps.to_string(), "-i", "pipe:0"])
            .arg("-i")
            .arg(job.voice_wav);
        if let Some(bgm) = job.bgm {
            cmd.args(["-stream_loop", "-1", "-i"]).arg(bgm);
        }
        if let Some(path) = &sfx_path {
            cmd.arg("-i").arg(path);
        }
        // Preserve the entire source over a soft same-source extension. Never
        // use its audio. Composite captions last, not underneath the footage.
        if !job.clips.is_empty() {
            let ranges = render::scene_ranges(&job.timeline.scenes, fps, total_frames)?;
            graph = graph.replacen("[0:v]scale=", "[composite]scale=", 1);
            graph.push_str(&format!(";color=black:s={w}x{h}:r={fps},trim=end_frame={total_frames}[base0]"));
            let mut n = 0;
            for (scene,(start,end)) in job.timeline.scenes.iter().zip(ranges) {
                let Some(id) = scene.visual_asset.as_ref().filter(|id| job.clips.contains(*id)) else { continue };
                if start >= end { continue; }
                let input = n + 2 + usize::from(job.bgm.is_some()) + usize::from(has_sfx);
                let frames = end - start;
                let loops = job.ai_clips.contains(id);
                if loops {
                    // A generated clip is often shorter than the narrated
                    // scene. Loop it instead of freezing its last frame.
                    cmd.args(["-stream_loop", "-1"]);
                }
                cmd.args(["-protocol_whitelist", "file", "-format_whitelist", "mov,matroska,webm,avi", "-threads", "1", "-i"]).arg(&job.assets[id]);
                let next = n + 1;
                let (bw,bh) = ((w/6).max(32)&!1,(h/6).max(32)&!1);
                let fill = if loops {
                    format!("trim=end_frame={frames}")
                } else {
                    format!("tpad=stop_mode=clone:stop={frames},trim=end_frame={frames}")
                };
                graph.push_str(&format!(";[{input}:v:0]setpts=PTS-STARTPTS,fps={fps}:start_time=0,{fill},split=2[sharp{n}][soft{n}];\
                    [soft{n}]scale={bw}:{bh}:force_original_aspect_ratio=increase,crop={bw}:{bh},setsar=1,boxblur=10:2:5:2,eq=brightness=-0.14:saturation=0.65,scale={w}:{h}[wash{n}];\
                    [sharp{n}]scale={w}:{h}:force_original_aspect_ratio=decrease:force_divisible_by=2,setsar=1[fg{n}];\
                    [wash{n}][fg{n}]overlay=(W-w)/2:(H-h)/2:shortest=1,setpts=PTS+{start}/({fps}*TB)[clip{n}];\
                    [base{n}][clip{n}]overlay=enable='gte(n,{start})*lt(n,{end})':eof_action=pass:repeatlast=0[base{next}]"));
                n = next;
            }
            graph.push_str(&format!(";[base{n}]scale=in_range=tv:out_range=full,format=rgb24[rgbbase];[rgbbase][0:v]overlay=format=rgb:alpha=straight:shortest=1[composite]"));
        }
        cmd.args(["-filter_complex", &graph])
            .args(["-map", "[vout]", "-map", "[timed_audio]"])
            // The raw input ends exactly at total_frames. An output frame
            // limit can stop AAC before its last packet has been flushed.
            .args(["-r", &fps.to_string()])
            .args([
                "-c:v",
                "libx264",
                "-preset",
                preset,
                "-crf",
                &job.video.crf.to_string(),
                "-pix_fmt",
                "yuv420p",
            ])
            .args(["-c:a", "aac", "-b:a", "192k", "-ar", "48000", "-ac", "2"])
            .args(["-movflags", "+faststart"])
            .args([
                "-color_primaries",
                "bt709",
                "-color_trc",
                "bt709",
                "-colorspace",
                "bt709",
                "-color_range",
                "tv",
            ])
            .arg(job.output)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::from(log_file));

        let mut child = cmd.spawn().map_err(|err| {
            FrameError::External(format!(
                "无法启动 ffmpeg（{}）：{err}；日志：{}",
                self.ffmpeg.display(),
                read_log_tail(&log.path, 1500)
            ))
        })?;
        let mut stdin = child.stdin.take().ok_or_else(|| {
            let _ = child.kill();
            let _ = child.wait();
            FrameError::External("无法打开 ffmpeg 的标准输入管道。".into())
        })?;
        let mut canvas = Pixmap::new(w, h).ok_or_else(|| {
            let _ = child.kill();
            let _ = child.wait();
            FrameError::Validation(format!("无法分配 {w}×{h} 的画布缓冲区。"))
        })?;

        let mut write_error: Option<std::io::Error> = None;
        for frame in 0..total_frames {
            renderer.render_frame(frame, &mut canvas);
            if let Err(err) = stdin.write_all(canvas.data()) {
                write_error = Some(err);
                break;
            }
        }
        // Closing stdin sends EOF; frames are not accepted beyond total_frames.
        drop(stdin);

        let mut failure_status: Option<String> = None;
        let mut timed_out = false;
        let timeout = Duration::from_secs((240.0 + total_secs * 14.0).clamp(300.0, 3600.0) as u64);
        let deadline = Instant::now() + timeout;
        if write_error.is_some() {
            let _ = child.kill();
            let _ = child.wait();
        }
        let status = if write_error.is_some() {
            None
        } else {
            loop {
                match child.try_wait() {
                    Ok(Some(status)) => break Some(status),
                    Ok(None) => {
                        if Instant::now() >= deadline {
                            let _ = child.kill();
                            let _ = child.wait();
                            timed_out = true;
                            break None;
                        }
                        std::thread::sleep(Duration::from_millis(25));
                    }
                    Err(err) => {
                        let _ = child.kill();
                        let _ = child.wait();
                        failure_status = Some(format!("等待 ffmpeg 退出时出错：{err}"));
                        break None;
                    }
                }
            }
        };
        if let Some(err) = &write_error {
            failure_status = Some(format!("向 ffmpeg 写入帧数据失败：{err}"));
        }
        if timed_out {
            failure_status = Some(format!(
                "ffmpeg 渲染超时（超过 {} 秒），已终止子进程",
                timeout.as_secs()
            ));
        }
        let log_tail = read_log_tail(&log.path, 4000);
        if failure_status.is_none() {
            if let Some(status) = status {
                if !status.success() {
                    failure_status =
                        Some(format!("ffmpeg 渲染失败（{}）", exit_description(status)));
                }
            }
        }
        if let Some(failure) = failure_status {
            let _ = fs::remove_file(job.output);
            return Err(FrameError::External(format!(
                "{failure}{}",
                if log_tail.is_empty() {
                    "；ffmpeg 没有输出错误信息。".to_string()
                } else {
                    format!("：\n{log_tail}")
                }
            )));
        }
        drop(log);

        let video = self.probe_video(job.output).map_err(|err| {
            FrameError::External(format!(
                "ffmpeg 已结束，但成片探测失败（{}）：{err}",
                job.output.display()
            ))
        })?;
        let elapsed_ms = started.elapsed().as_millis() as u64;
        Ok(RenderReport {
            video,
            frames: total_frames,
            elapsed_ms,
        })
    }

    /// Render the 1080×1440 cover PNG from `script.cover`.
    pub fn render_cover(
        &self,
        project: &Project,
        video: &VideoConfig,
        output: &Path,
    ) -> Result<()> {
        cover::render_cover(project, video, output)
    }
}

/// Build the single ffmpeg filter graph. The video branch converts the raw
/// full-range RGBA frames to limited-range BT.709 yuv420p. The audio branch
/// pads the voice to the video length, fades the BGM, ducks it under the voice
/// with `sidechaincompress`, mixes without auto-normalisation, and limits the
/// sum to avoid clipping. The voice always stays the primary input.
fn build_filter_graph(total_secs: f64, has_bgm: bool, has_sfx: bool) -> String {
    let pad_dur = total_secs + 0.35;
    let mut graph = format!(
        "[0:v]scale=in_range=full:out_range=tv:out_color_matrix=bt709:flags=bicubic+accurate_rnd+full_chroma_int,format=yuv420p[vout];\
         [1:a]aresample=48000:async=1:first_pts=0,aformat=sample_fmts=fltp:sample_rates=48000:channel_layouts=stereo,apad=whole_dur={pad_dur:.6}[voice]"
    );
    if has_bgm {
        let fade = (total_secs * 0.20)
            .clamp(0.30, 1.20)
            .min(total_secs.max(0.10));
        let fade_start = (total_secs - fade).max(0.0);
        graph.push_str(&format!(
            ";[voice]asplit=2[voice_mix][voice_key];\
             [2:a]aresample=48000:async=1:first_pts=0,aformat=sample_fmts=fltp:sample_rates=48000:channel_layouts=stereo,\
             volume=0.16,afade=t=in:st=0:d=0.35,afade=t=out:st={fade_start:.3}:d={fade:.3}[bgm];\
             [bgm][voice_key]sidechaincompress=threshold=0.045:ratio=8:attack=20:release=380[bgmduck];\
             [voice_mix][bgmduck]amix=inputs=2:duration=first:dropout_transition=0:normalize=0[mixed];\
             [mixed]alimiter=limit=0.95:level=false:attack=5:release=60[aout]"
        ));
    } else {
        graph.push_str(";[voice]anull[aout]");
    }
    if has_sfx {
        let sfx_input = 2 + usize::from(has_bgm);
        graph.push_str(&format!(
            ";[{sfx_input}:a]aresample=48000:async=1:first_pts=0,aformat=sample_fmts=fltp:sample_rates=48000:channel_layouts=stereo,volume=0.40[sfx];\
             [aout][sfx]amix=inputs=2:duration=first:dropout_transition=0:normalize=0[sfxmix];\
             [sfxmix]alimiter=limit=0.95:level=false:attack=5:release=60[aoutfx]"
        ));
    }
    let samples = (total_secs * 48000.).round() as u64;
    let tail = if has_sfx { "aoutfx" } else { "aout" };
    graph.push_str(&format!(";[{tail}]atrim=end_sample={samples}[timed_audio]"));
    graph
}

// Keep AssetKind referenced for downstream callers that deserialize metadata
// alongside asset kinds.
#[allow(dead_code)]
fn _asset_kind_label(kind: AssetKind) -> &'static str {
    kind.label()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn graph_always_contains_voice_and_short_friendly_fades() {
        let without = build_filter_graph(4.0, false, false);
        assert!(without.contains("apad=whole_dur=4.350000"));
        assert!(without.contains("[voice]anull[aout]"));
        for bgm in [false, true] {
            assert!(build_filter_graph(478. / 24., bgm, false).ends_with("atrim=end_sample=956000[timed_audio]"));
        }
        assert!(!without.contains("libx264"));
        let with = build_filter_graph(4.0, true, false);
        assert!(with.contains("volume=0.16"));
        assert!(with.contains("afade=t=out:st=3.200:d=0.800"));
        assert!(with.contains("sidechaincompress=threshold=0.045:ratio=8"));
        assert!(with.contains("[voice]asplit=2[voice_mix][voice_key]"));
        assert!(with.contains("amix=inputs=2:duration=first"));
        assert!(with.contains("normalize=0"));
        assert!(with.contains("alimiter=limit=0.95"));
        let tiny = build_filter_graph(0.2, true, false);
        assert!(tiny.contains("afade=t=out:st=0.000:d=0.200"));
        let plain_fx = build_filter_graph(4.0, false, true);
        assert!(plain_fx.contains("[2:a]aresample=48000"));
        assert!(plain_fx.contains("[aout][sfx]amix=inputs=2:duration=first"));
        assert!(plain_fx.contains("volume=0.40[sfx]"));
        assert!(plain_fx.ends_with("[aoutfx]atrim=end_sample=192000[timed_audio]"));
        let ducked_fx = build_filter_graph(4.0, true, true);
        assert!(ducked_fx.contains("[3:a]aresample=48000"));
        assert!(ducked_fx.contains("[aout][sfx]amix=inputs=2"));
    }

    #[test]
    fn parses_rational_rates() {
        assert!(
            (parse_rate(Some(&Value::String("30000/1001".into()))).unwrap() - 29.97002997).abs()
                < 1e-5
        );
        assert_eq!(parse_rate(Some(&Value::String("0/0".into()))), None);
        assert_eq!(parse_rate(Some(&Value::String("12".into()))), Some(12.0));
        assert_eq!(parse_rate(None), None);
    }

    #[cfg(windows)]
    #[test]
    fn media_helper_has_no_console_window() {
        let probe = r#"
$ErrorActionPreference = 'Stop'
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class ConsoleWindowProbe {
    [DllImport("kernel32.dll")]
    public static extern IntPtr GetConsoleWindow();
}
'@
[ConsoleWindowProbe]::GetConsoleWindow().ToInt64()
"#;
        let output = hidden_command("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", probe])
            .stdin(Stdio::null())
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "console window probe failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(
            String::from_utf8_lossy(&output.stdout).trim(),
            "0",
            "media helper unexpectedly received a console window: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

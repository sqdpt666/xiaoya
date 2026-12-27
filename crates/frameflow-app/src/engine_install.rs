//! Optional, user-confirmed download of FFmpeg/FFprobe into the workspace.
//!
//! The app does not redistribute FFmpeg. On an explicit click it fetches the
//! upstream FFmpeg-Builds GitHub release metadata, downloads the Windows x64
//! LGPL static build, verifies the SHA-256 digest published by GitHub for that
//! asset, extracts it with the OS tar, validates both binaries, and stores
//! their absolute paths in the workspace config. No system PATH is modified.

use frameflow_core::error::{FrameError, Result};
use frameflow_core::util::sha256_hex;
use crate::types::{SettingsPatch, VideoSettingsPatch};
use serde::Serialize;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::StudioService;

pub(crate) const RELEASE_API: &str =
    "https://api.github.com/repos/FFmpeg-Builds/FFmpeg-Builds/releases/latest";
const DOWNLOAD_PREFIX: &str = "https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/download/";
const MAX_ARCHIVE_BYTES: u64 = 600 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct EngineInstallReport {
    pub ok: bool,
    pub detail: String,
    pub asset: String,
    pub sha256: String,
    pub bytes: u64,
    pub version: String,
    pub ffmpeg_path: String,
    pub ffprobe_path: String,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ReleaseAsset {
    pub name: String,
    pub url: String,
    pub sha256: String,
    pub size: u64,
}

/// Pick the Windows x64 LGPL *static* build (single exe files, no DLLs) from a
/// GitHub release payload. The asset must carry a `sha256:` digest; assets
/// without one are refused rather than downloaded unverified.
pub(crate) fn pick_release_asset(release: &Value) -> Option<ReleaseAsset> {
    let assets = release.get("assets")?.as_array()?;
    let candidates: Vec<&Value> = assets
        .iter()
        .filter(|asset| {
            let name = asset.get("name").and_then(Value::as_str).unwrap_or("");
            name.starts_with("ffmpeg-")
                && name.contains("-win64-lgpl")
                && name.ends_with(".zip")
                && !name.contains("-shared")
        })
        .collect();
    // Prefer a versioned release build (e.g. ffmpeg-n9.1-latest-...) over the
    // rolling master build; fall back to master when only that exists.
    let chosen = candidates
        .iter()
        .find(|asset| {
            let name = asset.get("name").and_then(Value::as_str).unwrap_or("");
            !name.contains("master")
        })
        .or_else(|| candidates.first())?;
    let name = chosen.get("name")?.as_str()?.to_string();
    let url = chosen.get("browser_download_url")?.as_str()?.to_string();
    if !url.starts_with(DOWNLOAD_PREFIX) {
        return None;
    }
    let digest = chosen.get("digest").and_then(Value::as_str)?.trim();
    let sha256 = digest.strip_prefix("sha256:")?.to_ascii_lowercase();
    if sha256.len() != 64 || !sha256.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let size = chosen.get("size").and_then(Value::as_u64).unwrap_or(0);
    if size > MAX_ARCHIVE_BYTES {
        return None;
    }
    Some(ReleaseAsset { name, url, sha256, size })
}

fn hidden_command(program: &Path) -> std::process::Command {
    let mut command = std::process::Command::new(program);
    command.stdin(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    command
}

fn first_line(output: &std::process::Output) -> String {
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .next()
        .unwrap_or("")
        .trim()
        .to_string()
}

fn check_binary(path: &Path) -> std::result::Result<String, String> {
    let output = hidden_command(path)
        .arg("-version")
        .output()
        .map_err(|err| format!("无法运行 {}：{err}", path.display()))?;
    if !output.status.success() {
        return Err(format!("{} -version 返回失败状态。", path.display()));
    }
    let line = first_line(&output);
    if line.is_empty() {
        return Err(format!("{} -version 没有输出版本信息。", path.display()));
    }
    Ok(line)
}

fn find_binary(root: &Path, file_name: &str, depth: usize) -> Option<PathBuf> {
    if depth > 8 {
        return None;
    }
    let entries = std::fs::read_dir(root).ok()?;
    let mut dirs = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let file_type = entry.file_type().ok()?;
        if file_type.is_file() {
            if entry
                .file_name()
                .to_string_lossy()
                .eq_ignore_ascii_case(file_name)
            {
                return Some(path);
            }
        } else if file_type.is_dir() {
            dirs.push(path);
        }
    }
    for dir in dirs {
        if let Some(found) = find_binary(&dir, file_name, depth + 1) {
            return Some(found);
        }
    }
    None
}

fn tar_program() -> PathBuf {
    #[cfg(windows)]
    {
        if let Ok(root) = std::env::var("SystemRoot") {
            let candidate = Path::new(&root).join("System32").join("tar.exe");
            if candidate.is_file() {
                return candidate;
            }
        }
        PathBuf::from("tar.exe")
    }
    #[cfg(not(windows))]
    {
        PathBuf::from("tar")
    }
}

async fn download_bytes(client: &reqwest::Client, asset: &ReleaseAsset) -> Result<Vec<u8>> {
    let response = client
        .get(&asset.url)
        .header("User-Agent", "xiaoya-ffmpeg-installer/1.1")
        .header("Accept", "application/octet-stream")
        .send()
        .await
        .map_err(|err| FrameError::External(format!("下载 FFmpeg 失败：{err}")))?;
    if !response.status().is_success() {
        return Err(FrameError::External(format!(
            "下载 FFmpeg 失败（HTTP {}）。",
            response.status().as_u16()
        )));
    }
    if response
        .content_length()
        .is_some_and(|len| len > MAX_ARCHIVE_BYTES)
    {
        return Err(FrameError::External("FFmpeg 安装包超过大小上限，已拒绝下载。".into()));
    }
    let bytes = response
        .bytes()
        .await
        .map_err(|err| FrameError::External(format!("读取 FFmpeg 安装包失败：{err}")))?;
    if bytes.is_empty() || bytes.len() as u64 > MAX_ARCHIVE_BYTES {
        return Err(FrameError::External("FFmpeg 安装包为空或超过大小上限。".into()));
    }
    Ok(bytes.to_vec())
}

impl StudioService {
    /// Download, verify, extract and configure FFmpeg/FFprobe for this
    /// workspace. Only runs when the user explicitly calls it; never invoked
    /// automatically on startup.
    pub async fn install_ffmpeg_engine(&self) -> Result<EngineInstallReport> {
        let _guard = self.engine_install_lock.try_lock().map_err(|_| {
            FrameError::Conflict("正在下载或安装 FFmpeg，请等待当前任务结束。".into())
        })?;
        let client = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(20))
            .timeout(Duration::from_secs(900))
            .build()
            .map_err(|err| FrameError::External(format!("无法创建下载客户端：{err}")))?;
        let release: Value = client
            .get(RELEASE_API)
            .header("User-Agent", "xiaoya-ffmpeg-installer/1.1")
            .header("Accept", "application/vnd.github+json")
            .send()
            .await
            .map_err(|err| FrameError::External(format!("无法连接 GitHub 获取 FFmpeg 构建信息：{err}")))?
            .error_for_status()
            .map_err(|err| FrameError::External(format!("获取 FFmpeg 构建信息失败：{err}")))?
            .json::<Value>()
            .await
            .map_err(|err| FrameError::External(format!("FFmpeg 构建信息无法解析：{err}")))?;
        let asset = pick_release_asset(&release).ok_or_else(|| {
            FrameError::External(
                "上游 Release 里没有带 SHA-256 摘要的 Windows x64 LGPL 静态构建，已取消下载；请手动安装 FFmpeg 并在设置里指定路径。"
                    .into(),
            )
        })?;
        let bytes = download_bytes(&client, &asset).await?;
        let actual = sha256_hex(&bytes);
        if !actual.eq_ignore_ascii_case(&asset.sha256) {
            return Err(FrameError::External(format!(
                "FFmpeg 安装包校验失败（期望 {}，实际 {actual}），已丢弃，未做任何安装。",
                asset.sha256
            )));
        }
        let tools_dir = self.root().join("tools").join("ffmpeg");
        let extract_dir = tools_dir.join("extract");
        let zip_path = tools_dir.join("download.zip");
        let bin_dir = tools_dir.join("bin");
        std::fs::create_dir_all(&tools_dir)?;
        if extract_dir.exists() {
            std::fs::remove_dir_all(&extract_dir)?;
        }
        std::fs::create_dir_all(&extract_dir)?;
        std::fs::write(&zip_path, &bytes)?;
        let extracted = hidden_command(&tar_program())
            .arg("-xf")
            .arg(&zip_path)
            .arg("-C")
            .arg(&extract_dir)
            .output()
            .map_err(|err| FrameError::External(format!("无法启动系统解压工具：{err}")))?;
        if !extracted.status.success() {
            let _ = std::fs::remove_dir_all(&extract_dir);
            let _ = std::fs::remove_file(&zip_path);
            return Err(FrameError::External(format!(
                "解压 FFmpeg 安装包失败：{}",
                String::from_utf8_lossy(&extracted.stderr).lines().next().unwrap_or("tar 返回错误")
            )));
        }
        let ffmpeg_name = if cfg!(windows) { "ffmpeg.exe" } else { "ffmpeg" };
        let ffprobe_name = if cfg!(windows) { "ffprobe.exe" } else { "ffprobe" };
        let Some(found_ffmpeg) = find_binary(&extract_dir, ffmpeg_name, 0) else {
            let _ = std::fs::remove_dir_all(&extract_dir);
            let _ = std::fs::remove_file(&zip_path);
            return Err(FrameError::External("解压后没有找到 ffmpeg 可执行文件。".into()));
        };
        let Some(found_ffprobe) = find_binary(&extract_dir, ffprobe_name, 0) else {
            let _ = std::fs::remove_dir_all(&extract_dir);
            let _ = std::fs::remove_file(&zip_path);
            return Err(FrameError::External("解压后没有找到 ffprobe 可执行文件。".into()));
        };
        std::fs::create_dir_all(&bin_dir)?;
        let ffmpeg_target = bin_dir.join(ffmpeg_name);
        let ffprobe_target = bin_dir.join(ffprobe_name);
        std::fs::copy(&found_ffmpeg, &ffmpeg_target)?;
        std::fs::copy(&found_ffprobe, &ffprobe_target)?;
        let _ = std::fs::remove_dir_all(&extract_dir);
        let _ = std::fs::remove_file(&zip_path);
        let ffmpeg_version = check_binary(&ffmpeg_target).map_err(FrameError::External)?;
        check_binary(&ffprobe_target).map_err(FrameError::External)?;
        let ffmpeg_path = ffmpeg_target.to_string_lossy().into_owned();
        let ffprobe_path = ffprobe_target.to_string_lossy().into_owned();
        self.update_settings(&SettingsPatch {
            video: Some(VideoSettingsPatch {
                ffmpeg_path: Some(ffmpeg_path.clone()),
                ffprobe_path: Some(ffprobe_path.clone()),
                ..Default::default()
            }),
            ..Default::default()
        })?;
        let _ = self.store.audit(
            "engine.ffmpeg.installed",
            "engine",
            "ffmpeg",
            serde_json::json!({"asset": asset.name, "sha256": actual, "bytes": bytes.len(), "version": ffmpeg_version}),
        );
        Ok(EngineInstallReport {
            ok: true,
            detail: format!(
                "已下载并校验 {}（{} MB），解压到工作区 tools/ffmpeg/bin 并完成配置。FFmpeg 来自 FFmpeg-Builds 上游 LGPL 构建，未修改系统 PATH。",
                asset.name,
                bytes.len() / (1024 * 1024)
            ),
            asset: asset.name,
            sha256: actual,
            bytes: bytes.len() as u64,
            version: ffmpeg_version,
            ffmpeg_path,
            ffprobe_path,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn asset(name: &str, digest: &str) -> Value {
        json!({
            "name": name,
            "browser_download_url": format!("https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/download/latest/{name}"),
            "digest": digest,
            "size": 1000
        })
    }

    #[test]
    fn picks_versioned_lgpl_static_asset_and_refuses_missing_digest() {
        let good = format!("sha256:{}", "a".repeat(64));
        let release = json!({"assets": [
            asset("ffmpeg-n9.1-latest-win64-gpl-9.1.zip", &good),
            asset("ffmpeg-n9.1-latest-win64-lgpl-shared-9.1.zip", &good),
            asset("ffmpeg-n9.1-latest-win64-lgpl-9.1.zip", &good),
            asset("ffmpeg-master-latest-win64-lgpl.zip", &good),
            asset("ffmpeg-master-latest-linux64-lgpl.tar.xz", &good),
        ]});
        let picked = pick_release_asset(&release).expect("asset");
        assert_eq!(picked.name, "ffmpeg-n9.1-latest-win64-lgpl-9.1.zip");
        assert_eq!(picked.sha256, "a".repeat(64));
        assert!(picked.url.starts_with(DOWNLOAD_PREFIX));

        let no_digest = json!({"assets": [asset("ffmpeg-n9.1-latest-win64-lgpl-9.1.zip", "")]});
        assert!(pick_release_asset(&no_digest).is_none());
        let wrong_host = json!({"assets": [{
            "name": "ffmpeg-n9.1-latest-win64-lgpl-9.1.zip",
            "browser_download_url": "https://evil.example/ffmpeg.zip",
            "digest": good,
            "size": 1000
        }]});
        assert!(pick_release_asset(&wrong_host).is_none());
    }

    /// Real network end-to-end install of FFmpeg into a throwaway workspace.
    /// Ignored by default (downloads ~180 MB from GitHub); run explicitly with
    /// `XYA_REAL_FFMPEG_INSTALL=1 cargo test -p frameflow-app --test engine_install -- --ignored`.
    #[tokio::test]
    #[ignore]
    async fn real_download_verify_extract_and_configure() {
        if std::env::var("XYA_REAL_FFMPEG_INSTALL").ok().as_deref() != Some("1") {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let service = StudioService::open(dir.path().join("ws")).unwrap();
        let report = service.install_ffmpeg_engine().await.expect("install ffmpeg");
        assert!(report.ok);
        assert!(Path::new(&report.ffmpeg_path).is_file());
        assert!(Path::new(&report.ffprobe_path).is_file());
        assert!(report.version.to_lowercase().contains("ffmpeg version"));
        assert!(service.media().ffmpeg_version().is_ok());
    }
}

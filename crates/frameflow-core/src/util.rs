use crate::error::{FrameError, Result};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use uuid::Uuid;

pub fn now_rfc3339() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

pub fn new_short_id(prefix: &str) -> String {
    let id = Uuid::new_v4().simple().to_string();
    format!("{prefix}-{}", &id[..8])
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

pub fn sha256_file(path: &Path) -> Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 128 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hex::encode(hasher.finalize()))
}

pub fn stable_json_hash<T: Serialize>(value: &T) -> Result<String> {
    let bytes = serde_json::to_vec(value)?;
    Ok(sha256_hex(&bytes))
}

/// Validate a slug before using it in a filesystem path.
pub fn validate_project_id(id: &str) -> Result<()> {
    if id.is_empty()
        || id.len() > 64
        || !id
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
        || id.starts_with('-')
        || id.starts_with('_')
    {
        return Err(FrameError::Validation(
            "项目 ID 只能包含 ASCII 字母、数字、连字符或下划线，长度 1–64，且不能以符号开头。"
                .into(),
        ));
    }
    Ok(())
}

pub fn validate_asset_id(id: &str) -> Result<()> {
    if !id.starts_with("asset-")
        || id.len() > 48
        || !id.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '-')
    {
        return Err(FrameError::Validation(format!("素材 ID 无效：{id}")));
    }
    Ok(())
}

/// Write a file in the destination directory first, then replace the target.
/// This avoids exposing partially written project manifests to readers.
pub fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| FrameError::Validation(format!("路径没有父目录：{}", path.display())))?;
    fs::create_dir_all(parent)?;
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("file");
    let temp = parent.join(format!(
        ".{name}.tmp-{}",
        &Uuid::new_v4().simple().to_string()[..8]
    ));
    {
        let mut file = File::create(&temp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
    }
    // std::fs::rename replaces an existing file on Windows too. Never unlink
    // the last good version before the replacement succeeds.
    if let Err(err) = fs::rename(&temp, path) {
        let _ = fs::remove_file(&temp);
        return Err(err.into());
    }
    Ok(())
}

pub fn atomic_write_json<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    let mut bytes = serde_json::to_vec_pretty(value)?;
    bytes.push(b'\n');
    atomic_write(path, &bytes)
}

/// Models sometimes wrap JSON in prose or a Markdown fence. Parse the first
/// complete JSON value instead of relying on a brittle string trim.
pub fn extract_json_value(text: &str) -> Result<serde_json::Value> {
    let trimmed = text.trim();
    if let Ok(value) = serde_json::from_str::<serde_json::Value>(trimmed) {
        return Ok(value);
    }
    let start = trimmed
        .find(['{', '['])
        .ok_or_else(|| FrameError::External("输出中没有找到 JSON 对象或数组。".into()))?;
    let mut stream =
        serde_json::Deserializer::from_str(&trimmed[start..]).into_iter::<serde_json::Value>();
    if let Some(value) = stream.next() {
        return value.map_err(|err| FrameError::External(format!("JSON 解析失败：{err}")));
    }
    Err(FrameError::External("输出中的 JSON 不完整。".into()))
}

pub fn extract_json_object(text: &str) -> Result<serde_json::Value> {
    match extract_json_value(text)? {
        value @ serde_json::Value::Object(_) => Ok(value),
        _ => Err(FrameError::External("期望得到 JSON 对象。".into())),
    }
}

pub fn tail(text: &str, max_chars: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= max_chars {
        return text.to_string();
    }
    chars[chars.len() - max_chars..].iter().collect()
}

pub fn head(text: &str, max_chars: usize) -> String {
    let mut out: String = text.chars().take(max_chars).collect();
    if text.chars().count() > max_chars {
        out.push('…');
    }
    out
}

pub fn copy_dir_files(source: &Path, destination: &Path, names: &[&str]) -> Result<()> {
    fs::create_dir_all(destination)?;
    for name in names {
        let from = source.join(name);
        if from.is_file() {
            fs::copy(&from, destination.join(name))?;
        }
    }
    Ok(())
}

/// Resolve a path relative to a base directory and ensure it stays below it.
pub fn safe_join(base: &Path, relative: &str) -> Result<PathBuf> {
    let rel = Path::new(relative);
    if rel.is_absolute()
        || rel
            .components()
            .any(|part| matches!(part, std::path::Component::ParentDir))
    {
        return Err(FrameError::PermissionDenied(format!(
            "不允许访问工作区之外的路径：{relative}"
        )));
    }
    Ok(base.join(rel))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_json_from_markdown() {
        let value = extract_json_object("结果如下：\n```json\n{\"ok\":true}\n```\n").unwrap();
        assert_eq!(value["ok"], true);
    }

    #[test]
    fn rejects_traversal_project_ids() {
        assert!(validate_project_id("../bad").is_err());
        assert!(validate_project_id("good-slug_1").is_ok());
    }

    #[test]
    fn safe_join_blocks_parent() {
        assert!(safe_join(Path::new("C:/workspace"), "../secret").is_err());
        assert!(safe_join(Path::new("C:/workspace"), "renders/video.mp4").is_ok());
    }
}

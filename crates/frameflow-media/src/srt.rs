//! SubRip (SRT) export for the timeline subtitle cues.

use frameflow_core::{models::Timeline, FrameError, Result};
use std::fmt::Write as _;
use std::path::Path;

fn format_timestamp(seconds: f64) -> String {
    let safe = if seconds.is_finite() && seconds > 0.0 {
        seconds
    } else {
        0.0
    };
    let total_ms = (safe * 1000.0).round().max(0.0) as u64;
    let ms = total_ms % 1000;
    let total_secs = total_ms / 1000;
    let secs = total_secs % 60;
    let total_mins = total_secs / 60;
    let mins = total_mins % 60;
    let hours = total_mins / 60;
    format!("{hours:02}:{mins:02}:{secs:02},{ms:03}")
}

/// Serialize all cues to the SRT text format. Cues are emitted in timeline
/// order; a defensive stable sort by start time keeps edited timelines valid.
pub fn srt_text(timeline: &Timeline) -> String {
    let mut cues: Vec<&frameflow_core::models::SubtitleCue> = timeline.subtitles.iter().collect();
    cues.sort_by(|a, b| a.start_sec.total_cmp(&b.start_sec));
    let mut out = String::new();
    for (i, cue) in cues.iter().enumerate() {
        let text = cue.text.replace("\r\n", "\n").replace('\r', "\n");
        let text = text.trim();
        if text.is_empty() {
            continue;
        }
        // 1-based index over emitted cues only.
        let _ = writeln!(out, "{}", i + 1);
        let _ = writeln!(
            out,
            "{} --> {}",
            format_timestamp(cue.start_sec),
            format_timestamp(cue.end_sec)
        );
        let _ = writeln!(out, "{text}");
        out.push('\n');
    }
    out
}

/// Write the timeline's subtitles as UTF-8 SRT (`HH:MM:SS,mmm`). The parent
/// directory is created when missing. Writing to an existing file replaces it.
pub fn write_srt(timeline: &Timeline, path: &Path) -> Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|err| {
                FrameError::Io(std::io::Error::new(
                    err.kind(),
                    format!("无法创建字幕目录 {}：{err}", parent.display()),
                ))
            })?;
        }
    }
    std::fs::write(path, srt_text(timeline).as_bytes()).map_err(|err| {
        FrameError::Io(std::io::Error::new(
            err.kind(),
            format!("无法写入字幕文件 {}：{err}", path.display()),
        ))
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timestamp_format_handles_hours_and_rounding() {
        assert_eq!(format_timestamp(0.0), "00:00:00,000");
        assert_eq!(format_timestamp(1.25), "00:00:01,250");
        assert_eq!(format_timestamp(3661.234), "01:01:01,234");
        assert_eq!(format_timestamp(3723.456), "01:02:03,456");
        assert_eq!(format_timestamp(-3.0), "00:00:00,000");
        assert_eq!(format_timestamp(f64::NAN), "00:00:00,000");
    }
}

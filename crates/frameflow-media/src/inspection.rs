//! Decode the delivered file, not the renderer's input frames or voice WAV.
use super::{hidden_command, tail_text, MediaEngine};
use frameflow_core::models::{QaCheck, QaSeverity, Timeline};
use frameflow_core::{FrameError, Result};
use std::path::Path;

const FPS: usize = 4;
const PIXELS: usize = 96 * 96;
const RATE: usize = 24000;
const WINDOW: f64 = 20.0;

fn windows(duration: f64) -> Vec<(f64, f64)> {
    if duration <= 0.0 || !duration.is_finite() {
        return Vec::new();
    }
    let count = (duration / WINDOW).ceil().max(1.0) as usize;
    (0..count)
        .map(|i| {
            let start = i as f64 * WINDOW;
            (start, (duration - start).min(WINDOW))
        })
        .collect()
}

#[derive(Default)]
struct Span {
    start: f64,
    seconds: f64,
    next: f64,
    trailing: usize,
}

impl Span {
    // Only join runs when decoded samples actually touch on the 4 Hz grid.
    fn record(&mut self, offset: f64, flags: impl Iterator<Item = bool>) {
        if self.next != offset {
            self.trailing = 0;
        }
        self.next = offset;
        for hit in flags {
            self.next += 1.0 / FPS as f64;
            self.trailing = if hit { self.trailing + 1 } else { 0 };
            let seconds = self.trailing as f64 / FPS as f64;
            if seconds > self.seconds {
                self.start = self.next - seconds;
                self.seconds = seconds;
            }
        }
    }

    fn location(&self) -> String {
        format!("约 {:.2}–{:.2} 秒", self.start, self.start + self.seconds)
    }
}

#[derive(Default)]
struct Signals {
    last_frame: Option<Vec<u8>>,
    black: Span,
    still: Span,
    quiet: Span,
    hot: Span,
    peak: u16,
}

impl Signals {
    fn video(&mut self, start: f64, bytes: &[u8]) {
        let frames = bytes.chunks_exact(PIXELS);
        let previous = self
            .last_frame
            .as_deref()
            .filter(|_| self.black.next == start);
        // Full-range gray. Require 99.5% near zero, not just low average light.
        self.black.record(
            start,
            frames
                .clone()
                .map(|frame| frame.iter().filter(|&&v| v > 8).count() * 200 <= PIXELS),
        );
        // Motion measures intervals between frames, including the seam pair.
        let offset = if previous.is_some() {
            start - 1.0 / FPS as f64
        } else {
            start
        };
        let sequence = previous.into_iter().chain(frames.clone());
        self.still.record(
            offset,
            sequence.clone().zip(sequence.skip(1)).map(|(a, b)| {
                let delta: usize = a.iter().zip(b).map(|(&x, &y)| x.abs_diff(y) as usize).sum();
                delta * 2 <= PIXELS
            }),
        );
        self.last_frame = frames.last().map(<[u8]>::to_vec);
    }

    fn audio(&mut self, start: f64, bytes: &[u8]) {
        // Stereo avoids cancellation of opposite-phase channels. Use peak for
        // silence and repeated near-rail samples for possible overload.
        let blocks = bytes
            .chunks(RATE * 4 / FPS)
            .map(|block| {
                let mut peak = 0;
                let mut rails = 0;
                for pair in block.chunks_exact(2) {
                    let level = i16::from_le_bytes([pair[0], pair[1]]).unsigned_abs();
                    peak = peak.max(level);
                    rails += usize::from(level >= 32700);
                }
                self.peak = self.peak.max(peak);
                (peak <= 32, rails * 200 >= block.len())
            })
            .collect::<Vec<_>>();
        self.quiet.record(start, blocks.iter().map(|b| b.0));
        self.hot.record(start, blocks.iter().map(|b| b.1));
    }
}

fn check(id: &str, label: &str, passed: bool, severity: QaSeverity, detail: String) -> QaCheck {
    QaCheck {
        id: format!("cut_{id}"),
        label: label.into(),
        passed,
        severity,
        detail,
    }
}

impl MediaEngine {
    fn decode_sample(
        &self,
        path: &Path,
        start: f64,
        duration: f64,
        audio: bool,
    ) -> Result<Vec<u8>> {
        let mut cmd = hidden_command(&self.ffmpeg);
        cmd.args([
            "-nostdin",
            "-v",
            "error",
            "-xerror",
            "-ss",
            &format!("{start:.6}"),
            "-t",
            &format!("{duration:.6}"),
            "-i",
        ])
        .arg(path)
        .args(["-t", &format!("{duration:.6}")]);
        if audio {
            cmd.args([
                "-map",
                "0:a:0",
                "-ac",
                "2",
                "-ar",
                &RATE.to_string(),
                "-f",
                "s16le",
            ]);
        } else {
            cmd.args([
                "-map",
                "0:v:0",
                "-vf",
                &format!("fps={FPS}:round=up,scale=96:96:flags=area,format=gray"),
                "-frames:v",
                &((duration * FPS as f64).ceil() as usize).to_string(),
                "-f",
                "rawvideo",
            ]);
        }
        let out = cmd.arg("pipe:1").output()?;
        if !out.status.success() {
            return Err(FrameError::External(format!(
                "成片 {:.2} 秒处解码失败：{}",
                start,
                tail_text(&out.stderr, 400)
            )));
        }
        Ok(out.stdout)
    }

    /// Decode the complete cut in consecutive windows of at most 20 seconds.
    pub fn inspect_cut(
        &self,
        path: &Path,
        timeline: &Timeline,
        intentional_silence: bool,
    ) -> Result<Vec<QaCheck>> {
        use QaSeverity::{Error, Info, Warning};
        let probe = self.probe_video(path)?;
        let duration = if probe.duration_sec > 0.0 {
            probe.duration_sec
        } else {
            timeline.duration_sec
        };
        if !duration.is_finite() || duration <= 0.0 {
            return Err(FrameError::Validation("无法确定成片检测时长".into()));
        }
        let ranges = windows(duration);
        let single_window = ranges.len() == 1;
        let mut s = Signals::default();
        let mut short_audio = None;
        for &(start, len) in &ranges {
            let video = self.decode_sample(path, start, len, false)?;
            if video.len() < PIXELS {
                return Err(FrameError::External(format!(
                    "成片 {start:.2} 秒处未解码出画面"
                )));
            }
            s.video(start, &video);
            if !intentional_silence && probe.audio_codec.is_some() {
                let pcm = self.decode_sample(path, start, len, true)?;
                s.audio(start, &pcm);
                let decoded = pcm.len() as f64 / (RATE * 4) as f64;
                if decoded + 1.0 < len {
                    short_audio.get_or_insert(start + decoded);
                }
            }
        }
        let scope = if single_window {
            "全片"
        } else {
            "全片按 20 秒分段检测"
        };
        let mut checks = vec![
            check(
                "black",
                "成片黑屏",
                s.black.seconds < 1.0,
                Error,
                if s.black.seconds >= 1.0 {
                    format!("{}画面接近全黑，请检查素材或转场。", s.black.location())
                } else {
                    format!("{scope}，每秒取 4 帧，未发现连续 1 秒黑屏。")
                },
            ),
            check(
                "motion",
                "画面变化",
                s.still.seconds < 4.0,
                Warning,
                if s.still.seconds >= 4.0 {
                    format!("{}画面几乎静止，请确认是否有意停留。", s.still.location())
                } else {
                    format!("{scope}，未发现连续 4 秒近静止画面。")
                },
            ),
        ];
        let audio = if intentional_silence {
            check(
                "audio",
                "成片声音",
                true,
                Info,
                "按静音设置跳过声音检测。".into(),
            )
        } else if probe.audio_codec.is_none() {
            check(
                "audio",
                "成片声音",
                false,
                Error,
                format!("0–{duration:.2} 秒缺少音轨，请重新混音。"),
            )
        } else if s.peak <= 10 {
            check(
                "audio",
                "成片声音",
                false,
                Error,
                format!(
                    "{scope}峰值低于 -70 dBFS，疑似无声（{}）。",
                    s.quiet.location()
                ),
            )
        } else {
            let peak = 20.0 * (s.peak as f64 / 32768.0).log10();
            let mut issues = vec![];
            if peak < -35.0 {
                issues.push("整体音量偏低".to_owned());
            }
            if s.hot.seconds >= 0.5 {
                issues.push(format!("{}持续接近满幅，注意爆音", s.hot.location()));
            }
            if s.quiet.seconds >= 3.0 {
                issues.push(format!("{}持续静音", s.quiet.location()));
            }
            if let Some(at) = short_audio {
                issues.push(format!("约 {at:.2} 秒处音轨可能提前结束"));
            }
            check(
                "audio",
                "成片声音",
                issues.is_empty(),
                Warning,
                format!("{scope}峰值 {peak:.1} dBFS。{}", issues.join("；")),
            )
        };
        checks.push(audio);
        Ok(checks)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn budget_and_gap_boundaries() {
        assert_eq!(windows(60.0), vec![(0.0, 20.0), (20.0, 20.0), (40.0, 20.0)]);
        assert_eq!(
            windows(61.0),
            vec![(0.0, 20.0), (20.0, 20.0), (40.0, 20.0), (60.0, 1.0)]
        );
        assert_eq!(windows(180.0).len(), 9);
        assert_eq!(windows(180.0).last(), Some(&(160.0, 20.0)));
        let mut s = Signals::default();
        s.video(0.0, &vec![0; PIXELS * 3]);
        s.video(20.0, &vec![0; PIXELS * 3]);
        assert_eq!(s.black.seconds, 0.75);
        s.video(40.0, &vec![12; PIXELS * 20]);
        assert_eq!(s.black.seconds, 0.75);
        assert_eq!(s.still.start, 40.0);
        assert_eq!(s.still.seconds, 4.75);
    }

    #[test]
    fn contiguous_samples_join_across_seams_but_gaps_reset() {
        let mut s = Signals::default();
        s.video(18.0, &vec![0; PIXELS * 8]);
        s.video(20.0, &vec![0; PIXELS * 9]);
        assert_eq!(s.black.location(), "约 18.00–22.25 秒");
        assert_eq!(s.still.location(), "约 18.00–22.00 秒");
        s.video(40.0, &vec![0; PIXELS * 4]);
        assert_eq!(s.still.seconds, 4.0);
        let silent = vec![0; RATE * 6];
        s.audio(18.5, &silent);
        s.audio(20.0, &silent);
        assert_eq!(s.quiet.location(), "约 18.50–21.50 秒");
        let hot = i16::MAX.to_le_bytes().repeat(RATE / 2);
        s.audio(39.75, &hot);
        s.audio(40.0, &hot);
        assert_eq!(s.hot.location(), "约 39.75–40.25 秒");
    }

    #[test]
    fn sustained_overload_not_one_transient() {
        let mut s = Signals::default();
        let mut pcm = vec![0; RATE * 4];
        pcm[..2].copy_from_slice(&i16::MAX.to_le_bytes());
        s.audio(0.0, &pcm);
        assert_eq!(s.hot.seconds, 0.0);
        s.audio(3.0, &i16::MIN.to_le_bytes().repeat(RATE));
        assert_eq!(s.hot.location(), "约 3.00–3.50 秒");
    }

    #[test]
    fn encoded_cut_diagnostics() {
        let Ok(engine) = MediaEngine::discover(None, None) else {
            eprintln!("skipping: ffmpeg and ffprobe not on PATH");
            return;
        };
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("验收.mp4");
        let timeline = Timeline {
        chapters: Vec::new(),
            duration_sec: 6.0,
            width: 160,
            height: 90,
            fps: 12,
            voice: String::new(),
            voice_fingerprint: String::new(),
            script_hash: String::new(),
            scenes: vec![],
            subtitles: vec![],
        };
        let encode = |video: &str, audio: Option<&str>| {
            let mut cmd = hidden_command(&engine.ffmpeg);
            cmd.args(["-nostdin", "-y", "-v", "error", "-f", "lavfi", "-i", video]);
            if let Some(audio) = audio {
                cmd.args(["-f", "lavfi", "-i", audio, "-c:a", "aac"]);
            }
            let out = cmd
                .args(["-t", "6", "-c:v", "mpeg4"])
                .arg(&path)
                .output()
                .unwrap();
            assert!(
                out.status.success(),
                "{}",
                String::from_utf8_lossy(&out.stderr)
            );
            engine.inspect_cut(&path, &timeline, false).unwrap()
        };
        let checks = encode(
            "color=white:s=160x90:r=12,drawbox=color=black:t=fill:enable='gte(t,1)'",
            Some("anullsrc"),
        );
        assert!(checks.iter().all(|c| !c.passed), "{checks:?}");
        assert!(checks[0].detail.contains("1.00–6.00"), "{checks:?}");
        assert_eq!(checks[1].severity, QaSeverity::Warning);
        assert_eq!(checks[2].severity, QaSeverity::Error);
        assert!(engine.inspect_cut(&path, &timeline, true).unwrap()[2].passed);
        let moving = "testsrc2=s=160x90:r=12";
        let checks = encode(moving, Some("sine=frequency=440"));
        assert!(checks.iter().all(|c| c.passed), "{checks:?}");
        let checks = encode(moving, None);
        assert!(!checks[2].passed && checks[2].detail.contains("缺少音轨"));
        assert!(engine.inspect_cut(&path, &timeline, true).unwrap()[2].passed);
    }

    #[test]
    fn encoded_long_cut_finds_black_frame_in_middle_window() {
        let Ok(engine) = MediaEngine::discover(None, None) else {
            eprintln!("skipping: ffmpeg and ffprobe not on PATH");
            return;
        };
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("long-middle-black.mp4");
        let mut cmd = hidden_command(&engine.ffmpeg);
        cmd.args([
            "-nostdin",
            "-y",
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "color=white:s=160x90:r=6,drawbox=color=black:t=fill:enable='between(t,31,33)'",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440",
            "-t",
            "61",
            "-c:v",
            "mpeg4",
            "-c:a",
            "aac",
        ])
        .arg(&path);
        let out = cmd.output().unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let timeline = Timeline {
        chapters: Vec::new(),
            duration_sec: 61.0,
            width: 160,
            height: 90,
            fps: 6,
            voice: String::new(),
            voice_fingerprint: String::new(),
            script_hash: String::new(),
            scenes: vec![],
            subtitles: vec![],
        };
        let checks = engine.inspect_cut(&path, &timeline, false).unwrap();
        assert!(
            !checks[0].passed,
            "middle-window black interval was missed: {checks:?}"
        );
        assert!(
            checks[0].detail.contains("31.00") || checks[0].detail.contains("31.25"),
            "unexpected black interval: {checks:?}"
        );
        assert!(
            checks[2].detail.contains("全片按 20 秒分段检测"),
            "missing full-scan scope: {checks:?}"
        );

        let out = hidden_command(&engine.ffmpeg)
            .args(["-nostdin", "-y", "-v", "error", "-f", "lavfi", "-i",
                "color=white:s=160x90:r=8,drawbox=color=black:t=fill:enable='gte(t,19.5)*lt(t,20.5)'",
                "-f", "lavfi", "-i", "anullsrc", "-t", "23", "-c:v", "mpeg4", "-c:a", "aac"])
            .arg(&path).output().unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let checks = engine.inspect_cut(&path, &timeline, false).unwrap();
        assert!(
            !checks[0].passed && checks[0].detail.contains("19.50–20.50"),
            "{checks:?}"
        );
        assert!(
            !checks[2].passed && checks[2].severity == QaSeverity::Error,
            "{checks:?}"
        );
        assert!(engine.inspect_cut(&path, &timeline, true).unwrap()[2].passed);
    }
}

//! Renders a presenter script that uses chapters, stage objects and the
//! asking companion, then checks the result is a real, decodable video whose
//! picture changes between narration beats. With `FF_STAGE_SHOTS=<dir>` the
//! rendered video is copied there for visual review.

use frameflow_core::config::VideoConfig;
use frameflow_core::models::{Project, Timeline};
use frameflow_media::{MediaEngine, RenderVideoJob};
use std::collections::HashMap;
use std::path::PathBuf;

const TIMELINE: &str = r##"{
  "duration_sec": 8.0, "width": 720, "height": 1280, "fps": 12, "voice": "audio/voice.wav",
  "voice_fingerprint": "x", "script_hash": "x",
  "chapters": [
    {"id": "c1", "title": "AI 为什么只会动嘴", "start_sec": 0.0, "end_sec": 4.0},
    {"id": "c2", "title": "MCP 是什么", "start_sec": 4.0, "end_sec": 8.0}
  ],
  "scenes": [
    {"id": "S01", "index": 0, "headline": "只做一次", "narration": "装十个软件要适配一百次", "start_sec": 0.0,
     "end_sec": 4.0, "speech_end_sec": 3.6, "duration_sec": 4.0, "visual_kind": "diagram",
     "visual_points": ["装十个软件", "只做一次"],
     "directing": {"speaker": "presenter", "chapter": "c1", "stage": [
       {"kind": "label", "text": "Agent", "x": 0.0, "y": 0.0, "w": 0.5, "show_at": 0.0},
       {"kind": "chip", "text": "*只做一次*", "x": 0.26, "y": 0.34, "w": 0.5, "show_at": 0.25},
       {"kind": "app", "text": "Ps", "x": 0.72, "y": 0.02, "w": 0.22, "show_at": 0.45},
       {"kind": "app", "text": "Ae", "x": 0.72, "y": 0.18, "w": 0.22, "show_at": 0.55},
       {"kind": "blob", "text": "", "x": 0.02, "y": 0.62, "w": 0.3, "show_at": 0.7},
       {"kind": "monitor", "text": "", "x": 0.62, "y": 0.78, "w": 0.3, "show_at": 0.8},
       {"kind": "card", "text": "MCP 是统一接口", "x": 0.3, "y": 0.9, "w": 0.62, "show_at": 0.9}
     ]}},
    {"id": "S02", "index": 1, "headline": "那为什么要统一接口？", "narration": "那为什么非得是统一接口呢", "start_sec": 4.0,
     "end_sec": 8.0, "speech_end_sec": 6.4, "duration_sec": 4.0, "visual_kind": "hook",
     "visual_points": ["为什么统一"],
     "directing": {"speaker": "buddy", "chapter": "c2", "stage": [
       {"kind": "card", "text": "每个软件*单独接*？", "x": 0.4, "y": 0.12, "w": 0.6, "show_at": 0.2}
     ]}}
  ],
  "subtitles": [
    {"start_sec": 0.2, "end_sec": 2.0, "text": "装十个软件要适配一百次", "scene_id": "S01"},
    {"start_sec": 2.0, "end_sec": 3.8, "text": "但用同一种接口只做一次", "scene_id": "S01"},
    {"start_sec": 4.2, "end_sec": 6.6, "text": "那为什么非得是统一接口呢", "scene_id": "S02"}
  ]
}"##;

const PROJECT: &str = r##"{
  "schema_version": 2, "id": "p1", "name": "舞台测试", "topic": "MCP 是什么",
  "created_at": "2026-12-28T00:00:00Z", "updated_at": "2026-12-28T00:00:00Z", "stage": "voiced",
  "style": {"theme": "paper", "width": 720, "height": 1280, "fps": 12},
  "creative": {"presenter": "mascot", "edit_style": "standard"},
  "script": {"title": "MCP 是什么", "description": "测试", "tags": ["a", "b", "c"],
    "cover": {"eyebrow": "AI", "title": "MCP 是什么", "subtitle": "三分钟"},
    "scenes": [{"id": "S01", "headline": "MCP", "narration": "模型像大脑"}]}
}"##;

fn render(width: u32, height: u32) -> (PathBuf, MediaEngine) {
    let dir = std::env::temp_dir().join(format!("frameflow-stage-{}-{}", std::process::id(), width));
    std::fs::create_dir_all(dir.join("audio")).unwrap();
    let media = MediaEngine::discover(None, None).expect("ffmpeg/ffprobe on PATH");
    let voice = dir.join("audio").join("voice.wav");
    // Two seconds of silence per canvas is not enough for 8 s of video: pad.
    let mut pcm = Vec::new();
    for _ in 0..48_000 * 8 {
        pcm.extend_from_slice(&0i16.to_le_bytes());
        pcm.extend_from_slice(&0i16.to_le_bytes());
    }
    media.write_wav(&voice, &pcm).unwrap();
    let project: Project = serde_json::from_str(
        &PROJECT
            .replace("\"width\": 720", &format!("\"width\": {width}"))
            .replace("\"height\": 1280", &format!("\"height\": {height}")),
    )
    .unwrap();
    let mut timeline: Timeline = serde_json::from_str(
        &TIMELINE
            .replace("\"width\": 720", &format!("\"width\": {width}"))
            .replace("\"height\": 1280", &format!("\"height\": {height}")),
    )
    .unwrap();
    timeline.width = width;
    timeline.height = height;
    let empty: HashMap<String, PathBuf> = HashMap::new();
    let credits: HashMap<String, String> = HashMap::new();
    let no_clips = std::collections::HashSet::new();
    let output = dir.join("video.mp4");
    let video = VideoConfig { width, height, fps: 12, ..VideoConfig::default() };
    media
        .render_video(&RenderVideoJob {
            project: &project,
            timeline: &timeline,
            output: &output,
            voice_wav: &voice,
            bgm: None,
            assets: &empty,
            asset_credits: &credits,
            clips: &no_clips,
            ai_clips: &no_clips,
            video: &video,
        })
        .expect("stage scene renders");
    (output, media)
}

/// Mean absolute luma difference between two frames of the rendered video.
fn frame_difference(media: &MediaEngine, video: &std::path::Path, a: f64, b: f64) -> f64 {
    let grab = |at: f64| -> Vec<u8> {
        let out = std::env::temp_dir().join(format!("frameflow-stage-{}-{at}.gray", std::process::id()));
        let status = std::process::Command::new("ffmpeg")
            .args(["-hide_banner", "-loglevel", "error", "-y", "-ss", &at.to_string(), "-i"])
            .arg(video)
            .args(["-frames:v", "1", "-vf", "scale=90:160,format=gray", "-f", "rawvideo"])
            .arg(&out)
            .status()
            .expect("ffmpeg runs");
        assert!(status.success());
        std::fs::read(&out).unwrap()
    };
    let (a, b) = (grab(a), grab(b));
    let _ = media;
    a.iter().zip(&b).map(|(x, y)| x.abs_diff(*y) as f64).sum::<f64>() / a.len() as f64
}

#[test]
fn stage_scene_renders_and_changes_between_beats() {
    let (video, media) = render(720, 1280);
    let probe = media.probe_video(&video).unwrap();
    assert_eq!((probe.width, probe.height), (720, 1280));
    assert!(probe.duration_sec >= 7.9, "duration {}", probe.duration_sec);
    // Early vs. late in the first scene: objects were added.
    let grew = frame_difference(&media, &video, 0.4, 3.9);
    assert!(grew > 1.0, "stage objects must become visible, difference {grew}");
    // The companion's scene differs from the host's stage scene.
    let switched = frame_difference(&media, &video, 3.9, 5.0);
    assert!(switched > 2.0, "chapter switch must be visible, difference {switched}");
    if let Ok(dir) = std::env::var("FF_STAGE_SHOTS") {
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::copy(&video, PathBuf::from(&dir).join("stage.mp4")).unwrap();
    }
}

#[test]
fn stage_scene_renders_in_landscape() {
    let (video, media) = render(1280, 720);
    let probe = media.probe_video(&video).unwrap();
    assert_eq!((probe.width, probe.height), (1280, 720));
    if let Ok(dir) = std::env::var("FF_STAGE_SHOTS") {
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::copy(&video, PathBuf::from(&dir).join("stage-wide.mp4")).unwrap();
    }
}

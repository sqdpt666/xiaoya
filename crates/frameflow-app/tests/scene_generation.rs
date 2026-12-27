//! Integration tests for per-scene AI generation jobs and rework granularity.
//! All provider traffic goes to a local mock HTTP server; no paid calls.

use frameflow_app::{
    CreateProjectRequest, SceneGenerateRequest, SettingsPatch, StudioService,
    TtsSettingsPatch, VideoModelPatch,
};
use frameflow_core::config::{TtsProviderKind, VideoProtocol};
use frameflow_core::error::FrameError;
use frameflow_core::models::{GenerationJob, Script};
use serde_json::json;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

#[derive(Default)]
struct MockState {
    creates: usize,
    polls: usize,
    downloads: usize,
}

fn minimal_mp4() -> Vec<u8> {
    let mut bytes = vec![0u8, 0, 0, 0x18];
    bytes.extend_from_slice(b"ftypmp42");
    bytes.extend_from_slice(&[0, 0, 0, 0]);
    bytes.extend_from_slice(b"mp42isom");
    bytes.extend_from_slice(&[0u8; 32]);
    bytes
}

async fn start_mock(state: Arc<Mutex<MockState>>) -> (String, tokio::task::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else { break };
            let state = Arc::clone(&state);
            tokio::spawn(async move {
                let mut buffer = vec![0u8; 65536];
                let mut filled = 0usize;
                let request = loop {
                    let Ok(n) = socket.read(&mut buffer[filled..]).await else { return };
                    if n == 0 {
                        break String::new();
                    }
                    filled += n;
                    let text = String::from_utf8_lossy(&buffer[..filled]).to_string();
                    if let Some(pos) = text.find("\r\n\r\n") {
                        let headers = &text[..pos];
                        let content_length = headers
                            .lines()
                            .find_map(|line| {
                                let lower = line.to_ascii_lowercase();
                                lower.strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap_or(0))
                            })
                            .unwrap_or(0);
                        if filled >= pos + 4 + content_length {
                            break text;
                        }
                    }
                };
                let first = request.lines().next().unwrap_or("").to_string();
                let parts: Vec<&str> = first.split_whitespace().collect();
                let method = parts.first().copied().unwrap_or("");
                let path = parts.get(1).copied().unwrap_or("");
                let (status, content_type, body): (&str, &str, Vec<u8>) = if method == "POST" && path == "/v1/videos" {
                    state.lock().unwrap().creates += 1;
                    ("200 OK", "application/json", br#"{"id":"vid-test-1"}"#.to_vec())
                } else if method == "GET" && path.starts_with("/v1/videos/") && path.ends_with("/content") {
                    state.lock().unwrap().downloads += 1;
                    ("200 OK", "video/mp4", minimal_mp4())
                } else if method == "GET" && path.starts_with("/v1/videos/") {
                    state.lock().unwrap().polls += 1;
                    ("200 OK", "application/json", br#"{"status":"completed"}"#.to_vec())
                } else {
                    ("404 Not Found", "application/json", br#"{"error":{"message":"not found"}}"#.to_vec())
                };
                let head = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = socket.write_all(head.as_bytes()).await;
                let _ = socket.write_all(&body).await;
                let _ = socket.shutdown().await;
            });
        }
    });
    (format!("http://{addr}/v1"), handle)
}

fn tiny_script() -> Script {
    serde_json::from_value(json!({
        "title": "分镜生成闭环测试",
        "description": "用于验证分镜级生成、绑定和返工粒度。",
        "tags": ["测试", "AI工具", "视频创作"],
        "cover": {"eyebrow": "开始前检查", "title": "在分镜里生成画面", "subtitle": "一次点击一次调用"},
        "scenes": [
            {"headline": "第一镜", "narration": "第一镜的旁白内容足够长一些，用于配音。"},
            {"headline": "第二镜", "narration": "第二镜的旁白内容足够长一些，用于配音。"},
            {"headline": "第三镜", "narration": "第三镜的旁白内容足够长一些，用于配音。"},
            {"headline": "第四镜", "narration": "第四镜的旁白内容足够长一些，用于配音。"}
        ],
        "sources": [],
        "ai_generated": true,
        "language": "zh-CN"
    }))
    .unwrap()
}

async fn new_project(service: &Arc<StudioService>, width: u32, height: u32) -> String {
    let request: CreateProjectRequest = serde_json::from_value(json!({
        "topic": "测试分镜生成闭环",
        "script": tiny_script(),
        "target_account_ids": [],
        "width": width,
        "height": height,
    }))
    .unwrap();
    service.create_project(request).await.unwrap().id
}

async fn configure_video(service: &Arc<StudioService>, base_url: &str, key_env: &str) {
    service
        .update_capability_video(&VideoModelPatch {
            enabled: Some(true),
            protocol: Some(VideoProtocol::OpenAiVideos),
            base_url: Some(base_url.to_string()),
            model: Some("mock-video".into()),
            api_key_env: Some(key_env.to_string()),
            seconds: Some(4),
            size: Some("720x1280".into()),
            timeout_secs: Some(15),
        })
        .unwrap();
}

async fn wait_job(service: &Arc<StudioService>, id: &str, timeout: Duration) -> GenerationJob {
    let start = Instant::now();
    loop {
        let job = service.store().get_generation_job(id).unwrap().unwrap();
        if matches!(job.status.as_str(), "succeeded" | "failed" | "timeout" | "outcome_unknown") {
            return job;
        }
        if start.elapsed() > timeout {
            panic!("任务 {id} 未在 {timeout:?} 内结束，当前状态：{}", job.status);
        }
        tokio::time::sleep(Duration::from_millis(80)).await;
    }
}

#[tokio::test]
async fn scene_video_generation_binds_asset_and_never_resubmits_after_restart() {
    let key_env = "XYA_TEST_SCENE_VIDEO_KEY_A";
    std::env::set_var(key_env, "test-key");
    let state = Arc::new(Mutex::new(MockState::default()));
    let (base_url, server) = start_mock(Arc::clone(&state)).await;
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("ws");
    let service = Arc::new(StudioService::open(&root).unwrap());
    configure_video(&service, &base_url, key_env).await;
    let project_id = new_project(&service, 360, 640).await;

    // Explicit cost confirmation is enforced before any network call.
    let unconfirmed = service
        .start_scene_generation(
            &project_id,
            "S01",
            &SceneGenerateRequest { kind: "video".into(), scene_description: None, style: None, confirm_cost: false },
        )
        .await;
    assert!(matches!(unconfirmed, Err(FrameError::Validation(_))));
    assert_eq!(state.lock().unwrap().creates, 0);

    let job = service
        .start_scene_generation(
            &project_id,
            "S01",
            &SceneGenerateRequest {
                kind: "video".into(),
                scene_description: Some("雨天的公交站台，一个人撑着蓝伞等车".into()),
                style: None,
                confirm_cost: true,
            },
        )
        .await
        .unwrap();
    assert_eq!(job.prompt.contains("雨天的公交站台"), true);
    // The server-side constraints are always appended, even when the user
    // edits the description.
    assert!(job.prompt.contains("不要出现任何文字、字幕"));
    assert!(job.prompt.contains("7%–80%"));
    // Video duration is derived from the estimated scene length, not the global 4s default.
    assert!(job.params["seconds"].as_u64().unwrap() >= 4);
    assert_eq!(job.params["size"], "720x1280");

    // While this job is active, a second click for the same scene must not
    // create a second paid task.
    let duplicate = service
        .start_scene_generation(
            &project_id,
            "S01",
            &SceneGenerateRequest { kind: "video".into(), scene_description: None, style: None, confirm_cost: true },
        )
        .await;
    assert!(matches!(duplicate, Err(FrameError::Conflict(_))), "duplicate click must be rejected");

    let done = wait_job(&service, &job.id, Duration::from_secs(20)).await;
    assert_eq!(done.status, "succeeded", "job error: {:?}", done.error);
    let asset_id = done.asset_id.clone().expect("asset id");
    {
        let guard = state.lock().unwrap();
        assert_eq!(guard.creates, 1, "exactly one paid task may be submitted");
        assert!(guard.polls >= 1);
        assert_eq!(guard.downloads, 1);
    }
    let asset = service.store().get_asset(&asset_id).unwrap().unwrap();
    assert!(asset.tags.iter().any(|tag| tag == "AI生成"));
    assert!(asset.tags.iter().any(|tag| tag == "场景生成"));
    let project = service.load_project(&project_id).unwrap();
    let scene = &project.script.as_ref().unwrap().scenes[0];
    assert_eq!(scene.visual_asset.as_deref(), Some(asset_id.as_str()));
    assert_eq!(scene.visual_kind.as_deref(), Some("demo"));

    // Simulate a restart in the middle of a submitted task: only a row with a
    // persisted remote id exists. A fresh service instance must poll that id
    // and download the result without sending a new POST /videos.
    let project = service.load_project(&project_id).unwrap();
    let now = frameflow_core::util::now_rfc3339();
    let resume_job = GenerationJob {
        id: "gen-resume-test".into(),
        project_id: project_id.clone(),
        scene_id: "S02".into(),
        kind: "video".into(),
        protocol: "openai_videos".into(),
        model: "mock-video".into(),
        prompt: "断点续查的镜头".into(),
        params: json!({
            "size": "720x1280", "seconds": 4, "base_url": base_url,
            "api_key_env": key_env, "timeout_secs": 15
        }),
        style: "auto".into(),
        base_revision: project.content_revision().unwrap(),
        status: "submitted".into(),
        remote_id: Some("vid-resume-2".into()),
        asset_id: None,
        error: None,
        created_at: now.clone(),
        updated_at: now,
    };
    service.store().upsert_generation_job(&resume_job).unwrap();
    drop(service);

    let reopened = Arc::new(StudioService::open(&root).unwrap());
    reopened.tick_generation_jobs();
    let resumed = wait_job(&reopened, "gen-resume-test", Duration::from_secs(20)).await;
    assert_eq!(resumed.status, "succeeded", "resume error: {:?}", resumed.error);
    assert!(resumed.asset_id.is_some());
    {
        let guard = state.lock().unwrap();
        assert_eq!(guard.creates, 1, "resume must never re-submit a remote task");
        assert!(guard.polls >= 2);
    }
    let project = reopened.load_project(&project_id).unwrap();
    assert_eq!(
        project.script.as_ref().unwrap().scenes[1].visual_asset.as_deref(),
        resumed.asset_id.as_deref(),
        "resumed result should bind to the scene when the script is unchanged"
    );
    server.abort();
}

#[tokio::test]
async fn visual_only_edit_keeps_voice_and_narration_edit_revoices() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("ws");
    let service = Arc::new(StudioService::open(&root).unwrap());
    if service.media().ffmpeg_version().is_err() {
        return; // Rendering is covered by the release gate; nothing to test without FFmpeg.
    }
    service
        .update_settings(&SettingsPatch {
            tts: Some(TtsSettingsPatch { provider: Some(TtsProviderKind::Silence), ..Default::default() }),
            ..Default::default()
        })
        .unwrap();
    let project_id = new_project(&service, 360, 640).await;
    let first = service.produce_project(&project_id, false).await.unwrap();
    assert!(first.qa_passed, "first produce must pass QA: {}", first.message);
    let voice_path = service.project_directory(&project_id).unwrap().join("audio/voice.wav");
    let voice_before = frameflow_core::util::sha256_file(&voice_path).unwrap();
    let project = service.load_project(&project_id).unwrap();
    let revision = project.content_revision().unwrap();
    let mut script = project.script.clone().unwrap();
    script.scenes[0].headline = "只改画面标题".into();
    script.scenes[0].visual_points = vec!["改过的要点".into()];
    let edited = service
        .edit_storyboard(&project_id, script.clone(), Some((&revision, None)))
        .unwrap();
    assert!(edited.timeline.is_some(), "visual-only edit must keep the voice timeline");
    assert!(edited.artifacts.video.is_none(), "render must be invalidated");
    assert!(edited.qa.is_none(), "QA must be invalidated");
    assert!(edited.artifacts.voice.is_some());
    let second = service.produce_project(&project_id, false).await.unwrap();
    assert!(second.qa_passed, "second produce must pass QA: {}", second.message);
    assert!(second.voice_reused, "presentation-only edit must reuse the voice track");
    let voice_after_visual = frameflow_core::util::sha256_file(&voice_path).unwrap();
    assert_eq!(voice_before, voice_after_visual, "voice file must not be re-synthesized");
    assert!(!second.video_reused, "picture must be re-rendered");

    // Changing what is spoken invalidates the voice and re-synthesizes it.
    let project = service.load_project(&project_id).unwrap();
    let revision = project.content_revision().unwrap();
    let mut script = project.script.clone().unwrap();
    script.scenes[0].narration = "旁白已经被改写，这句需要重新配音。".into();
    let edited = service
        .edit_storyboard(&project_id, script, Some((&revision, None)))
        .unwrap();
    assert!(edited.timeline.is_none(), "narration edit must invalidate the timeline");
    let third = service.produce_project(&project_id, false).await.unwrap();
    assert!(third.qa_passed, "third produce must pass QA: {}", third.message);
    assert!(!third.voice_reused);
    // (The silence preview provider writes pure silence, so two similar-length
    // scenes can hash identically; `voice_reused == false` above is the proof
    // that synthesis actually ran again.)
    let timeline = service.load_project(&project_id).unwrap().timeline.unwrap();
    assert_eq!(timeline.scenes[0].narration, "旁白已经被改写，这句需要重新配音。");
}

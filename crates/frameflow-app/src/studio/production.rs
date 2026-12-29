//! Production stages shared by one-shot production and agent orchestration.
//!
//! `produce_locked` used to run voice, render, QA, package and review in one
//! call. Splitting the picture stage (voice -> render/QA/package) into pure
//! helpers keeps the one-shot entry point byte-for-byte identical while the
//! agent orchestrator can run each step on its own and persist checkpoints.

use super::*;

pub struct RenderStageOutcome {
    pub project: Project,
    pub qa_passed: bool,
    pub video_reused: bool,
    pub package_created: bool,
}

pub(crate) struct VoiceStageOutcome {
    pub reused: bool,
}

impl StudioService {
    /// Synthesize (or reuse) the voice track and timeline. Caller holds the
    /// project writer lock and the project already has a script.
    pub(crate) async fn voice_stage_locked(&self, id: &str, force: bool) -> Result<VoiceStageOutcome> {
        let mut project = self.load_project(id)?;
        // Hold one snapshot across synthesis and rendering so a concurrent
        // settings change cannot poison the cache fingerprints of this run.
        let (cfg, media) = self
            .live
            .read()
            .unwrap_or_else(|err| err.into_inner())
            .clone();
        media.ffmpeg_version().map_err(|_| {
            FrameError::Capability("视频引擎不可用，请先在「诊断」修复 FFmpeg / FFprobe。".into())
        })?;
        let script = project
            .script
            .clone()
            .ok_or_else(|| FrameError::Conflict("项目还没有脚本，请先生成或导入脚本。".into()))?;
        self.editorial_ready(&project)?;
        // Producing a new voice invalidates previous review decisions on the
        // current version. Keep only the feedback history so the operator can
        // still see which rejection a rework answered.
        project.review = review_after_content_change(&project.review);
        validate_script(&script, &cfg.policy)?;
        self.validate_asset_references(
            &project.id,
            &project.target_account_ids,
            &script,
            project.style.bgm_asset_id.as_deref(),
        )?;
        let directory = self.project_directory(id)?;
        let script_hash = stable_json_hash(&script)?;
        // Voice identity covers only what is actually spoken. Title, cover,
        // visual binding and other presentation edits must not re-synthesize
        // (and re-pay for) the whole narration.
        let voice_text_hash = voice_script_hash(&script)?;
        let voice_fp = stable_json_hash(&voice_fingerprint_input(
            &voice_text_hash,
            &cfg.tts,
            project.style.fps,
        ))?;
        let voice_path = directory.join("audio").join("voice.wav");
        let viseme_path = directory.join("audio").join("visemes.json");
        let voice_cache_ok = project
            .timeline
            .as_ref()
            .map(|timeline| {
                timeline.voice_fingerprint == voice_fp
                    && timeline.script_hash == voice_text_hash
                    && timeline.fps == project.style.fps
                    && timeline.width == project.style.width
                    && timeline.height == project.style.height
            })
            .unwrap_or(false)
            && project.fingerprints.voice.as_deref() == Some(voice_fp.as_str())
            && voice_path.is_file()
            && voice_cache_sidecar_ready(cfg.tts.provider, &viseme_path);
        let voice_reused = !force && voice_cache_ok;
        if !voice_reused {
            let mut timeline = if cfg.tts.provider == TtsProviderKind::Jianying {
                self.assemble_jianying_production_timeline(
                    &project,
                    &script,
                    // Jianying production jobs are registered under the full
                    // script hash (one confirmation per scene); keep that key
                    // for lookup, then store the narration-only hash below.
                    &script_hash,
                    &voice_fp,
                    &cfg.tts,
                    &media,
                )?
            } else {
                self.synthesize_voice(
                    &project,
                    &script,
                    &voice_text_hash,
                    &voice_fp,
                    &cfg.tts,
                    &cfg.tts_candidates(),
                    &media,
                )
                .await?
            };
            timeline.script_hash = voice_text_hash.clone();
            project.timeline = Some(timeline);
            project.artifacts = ArtifactPaths {
                voice: Some("audio/voice.wav".into()),
                ..ArtifactPaths::default()
            };
            project.qa = None;
            project.stage = Stage::Voiced;
            project.fingerprints = Fingerprints {
                voice: Some(voice_fp.clone()),
                render: None,
            };
            self.save_project(&mut project)?;
            self.store.audit(
                "voice.synthesized",
                "project",
                id,
                json!({"provider": cfg.tts.provider}),
            )?;
        }
        Ok(VoiceStageOutcome {
            reused: voice_reused,
        })
    }

    /// Render picture, cover and subtitles, run QA and write the delivery
    /// package when QA passes. Caller holds the project writer lock.
    pub(crate) async fn render_stage_locked(
        &self,
        id: &str,
        force: bool,
    ) -> Result<RenderStageOutcome> {
        let mut project = self.load_project(id)?;
        let (cfg, media) = self
            .live
            .read()
            .unwrap_or_else(|err| err.into_inner())
            .clone();
        media.ffmpeg_version().map_err(|_| {
            FrameError::Capability("视频引擎不可用，请先在「诊断」修复 FFmpeg / FFprobe。".into())
        })?;
        let script = project
            .script
            .clone()
            .ok_or_else(|| FrameError::Conflict("项目还没有脚本，请先生成或导入脚本。".into()))?;
        self.editorial_ready(&project)?;
        project.review = review_after_content_change(&project.review);
        validate_script(&script, &cfg.policy)?;
        self.validate_asset_references(
            &project.id,
            &project.target_account_ids,
            &script,
            project.style.bgm_asset_id.as_deref(),
        )?;
        let directory = self.project_directory(id)?;
        let script_hash = stable_json_hash(&script)?;
        let voice_text_hash = voice_script_hash(&script)?;
        let voice_fp = stable_json_hash(&voice_fingerprint_input(
            &voice_text_hash,
            &cfg.tts,
            project.style.fps,
        ))?;
        let voice_path = directory.join("audio").join("voice.wav");
        let mut timeline = project
            .timeline
            .clone()
            .ok_or_else(|| FrameError::Conflict("缺少配音时间轴，请重新执行制作。".into()))?;
        if timeline.script_hash != voice_text_hash {
            return Err(FrameError::Conflict(
                "时间轴与当前脚本不一致，请重新执行制作以刷新配音。".into(),
            ));
        }
        // The cached timeline still carries the previous scene presentation.
        // Refresh headline/visual fields from the current script; timings and
        // subtitle cues stay valid because the narration did not change.
        refresh_timeline_presentation(&mut timeline, &script);
        if !voice_path.is_file() {
            return Err(FrameError::Conflict(
                "配音文件不存在，请使用 --force 重新生成配音。".into(),
            ));
        }
        let (assets, clips) = self.resolve_scene_assets(&project, &timeline)?;
        let asset_credits = self.resolve_asset_credits(&timeline)?;
        // AI-generated clips are looped by the renderer to fill their scene;
        // manually supplied footage keeps the trim-then-hold behaviour.
        let ai_clips: HashSet<String> = clips
            .iter()
            .filter(|id| {
                self.store
                    .get_asset(id)
                    .ok()
                    .flatten()
                    .is_some_and(|asset| asset.tags.iter().any(|tag| tag == "AI生成"))
            })
            .cloned()
            .collect();
        let bgm = self.resolve_bgm(&project)?;
        let edit = project.creative.as_ref().and_then(|b| b.edit_style);
        let presenter = project.creative.as_ref().and_then(|b| b.presenter);
        let fast = edit.is_some_and(|style| style.fast());
        let mut picture = timeline.clone();
        if fast {
            self.cut_visuals(&mut picture, &clips, true, edit.is_some_and(|style| style.spoken()))?;
        }
        let mut render_inputs = json!({
            "version": RENDERER_FINGERPRINT_VERSION,
            "script_hash": &script_hash,
            "voice_fingerprint": &voice_fp,
            "style": &project.style,
            "video": &cfg.video,
            "bgm": &project.style.bgm_asset_id,
            "asset_credits": &asset_credits,
        });
        if fast {
            render_inputs["fast_cut_v1"] = json!(&picture.scenes);
        }
        if let Some(kind) = presenter {
            render_inputs["presenter_v1"] = json!(kind);
        }
        // Chapter timing and stage direction change the picture only when a
        // script uses them; legacy projects keep their previous fingerprint.
        if !picture.chapters.is_empty() || picture.scenes.iter().any(|scene| scene.directing.is_some()) {
            render_inputs["directing_v1"] = json!({
                "chapters": &picture.chapters,
                "scenes": picture.scenes.iter().map(|scene| &scene.directing).collect::<Vec<_>>(),
            });
        }
        // A mascot hosts the shot; overwriting every scene with visual_kind
        // "spoken" would hide that direction from QA (and turn the host into
        // the default spotlight pose). Keep the presenter's own visual kinds.
        if edit.is_some_and(|style| style.spoken())
            && presenter != Some(frameflow_core::models::PresenterKind::Mascot)
        {
            recut::spoken_picture(&mut picture, fast);
            render_inputs["spoken_v2"] = json!(&picture.subtitles);
        }
        let render_fp = stable_json_hash(&render_inputs)?;
        let render_fp = format!("{}{}", frameflow_core::layout::RENDER_PREFIX, render_fp);
        let video_path = directory.join("renders").join("video.mp4");
        let video_cache_ok = project.fingerprints.render.as_deref() == Some(render_fp.as_str())
            && project.artifacts.video.is_some()
            && video_path.is_file()
            && project.qa.as_ref().and_then(|qa| qa.inspected_sha256.as_ref()).is_some_and(|hash| {
                sha256_file(&video_path).is_ok_and(|actual| &actual == hash)
            });
        tracing::debug!(
            project = %id,
            current_fingerprint = %render_fp,
            stored_fingerprint = ?project.fingerprints.render,
            has_video_artifact = project.artifacts.video.is_some(),
            has_qa = project.qa.is_some(),
            video_exists = video_path.is_file(),
            cache_ok = video_cache_ok,
            "checking render cache"
        );
        let video_reused = !force && video_cache_ok;
        if !video_reused {
            fs::create_dir_all(directory.join("renders"))?;
            let report = media.render_video(&RenderVideoJob {
                project: &project,
                timeline: &picture,
                output: &video_path,
                voice_wav: &voice_path,
                bgm: bgm.as_deref(),
                assets: &assets,
                asset_credits: &asset_credits,
                clips: &clips,
                ai_clips: &ai_clips,
                video: &cfg.video,
            })?;
            let cover_path = directory.join("cover.png");
            media.render_cover(&project, &cfg.video, &cover_path)?;
            write_srt(&timeline, &directory.join("subtitles.srt"))?;
            project.artifacts.video = Some("renders/video.mp4".into());
            project.artifacts.cover = Some("cover.png".into());
            project.artifacts.subtitles = Some("subtitles.srt".into());
            project.artifacts.package = None;
            let inspected = sha256_file(&video_path)?;
            let mut signal_checks = media.inspect_cut(&video_path, &timeline,
                cfg.tts.provider == TtsProviderKind::Silence && bgm.is_none())?;
            // Muted narration with a silent music bed can be deliberate. Still
            // surface the measured level, but do not reject this preview.
            if cfg.tts.provider == TtsProviderKind::Silence && bgm.is_some() && report.video.audio_codec.is_some() {
                for c in signal_checks.iter_mut().filter(|c| c.id == "cut_audio" && !c.passed) {
                    c.severity = QaSeverity::Warning;
                    c.detail.push_str(" 当前选择了静音旁白，请确认配乐是否符合预期。");
                }
            }
            let spans = visual_spans(&picture.scenes, &clips, &ai_clips, &self.clip_lengths(&clips)?, presenter);
            let frozen: f64 = spans.iter().filter(|s| s.kind == "freeze").map(|s| s.end_sec - s.start_sec).sum();
            if frozen >= 1.5 {
                signal_checks.push(QaCheck {
                    id: "clip_hold".into(), label: "素材尾帧停留".into(), passed: false,
                    severity: QaSeverity::Warning,
                    detail: format!("按素材时长估计，约 {frozen:.1} 秒使用末帧定格。请补充对应动作的素材，或试剪后回看。"),
                });
            }
            let looped: f64 = spans.iter().filter(|s| s.kind == "video_loop").map(|s| s.end_sec - s.start_sec).sum();
            if looped > 0.5 {
                signal_checks.push(QaCheck {
                    id: "ai_clip_loop".into(), label: "AI 视频循环使用".into(), passed: true,
                    severity: QaSeverity::Info,
                    detail: format!("约 {looped:.1} 秒由 AI 生成视频循环补齐（不再定格末帧）。请回看循环接缝是否自然；如明显，可在分镜里缩短这一幕或重新生成更长的镜头。"),
                });
            }
            if presenter == Some(frameflow_core::models::PresenterKind::Mascot) {
                let mascot_secs: f64 = spans.iter().filter(|s| s.kind == "mascot")
                    .map(|s| s.end_sec - s.start_sec).sum();
                let viseme_events = viseme_event_count(&directory.join("audio").join("visemes.json"));
                let mouth_detail = if viseme_events > 0 {
                    format!("嘴型优先跟随实际旁白音量与 Windows TTS Viseme 口型事件（{viseme_events} 个），缺失事件时回退音量/亮度估计")
                } else {
                    "嘴型由实际旁白音量与声音亮度估计驱动（本次未提供 TTS 口型事件）".to_string()
                };
                signal_checks.push(QaCheck {
                    id: "mascot_voice".into(), label: "角色讲解".into(), passed: true,
                    severity: QaSeverity::Info,
                    detail: if mascot_secs > 0.0 {
                        format!("角色讲解约 {mascot_secs:.1} 秒：{mouth_detail}；芽芽与小豆同屏，眨眼、手势与轻柔音效随分镜变化。原创程序角色，不是生成式 AI 视频或真人。")
                    } else {
                        "已选择角色讲解，但各镜头均已有图片或视频素材，沿用素材画面。".into()
                    },
                });
            }
            let mut qa = evaluate_qa(
                &project,
                &script,
                &timeline,
                &picture,
                &report.video,
                &cfg.policy,
                &directory,
                inspected,
                signal_checks,
            )?;
            qa.visual_spans = spans;
            project.qa = Some(qa);
            project.stage = Stage::Rendered;
            project.fingerprints.voice = Some(voice_fp.clone());
            project.fingerprints.render = Some(render_fp.clone());
            self.save_project(&mut project)?;
            self.store.audit(
                "video.rendered",
                "project",
                id,
                json!({"qa_passed": project.qa.as_ref().map(|qa| qa.passed).unwrap_or(false), "video": &report.video}),
            )?;
        }
        let qa_passed = project.qa.as_ref().map(|qa| qa.passed).unwrap_or(false);
        let mut package_created = false;
        if qa_passed {
            self.write_package(&mut project, &script, &timeline)?;
            package_created = true;
        }
        Ok(RenderStageOutcome {
            project,
            qa_passed,
            video_reused,
            package_created,
        })
    }

    /// Standalone voice stage used by agent orchestration. Takes the writer
    /// lock itself so callers never hold it across provider I/O.
    pub(crate) async fn synthesize_voice_stage(&self, id: &str) -> Result<VoiceStageOutcome> {
        let _writer = self.project_writer(id, true)?;
        self.voice_stage_locked(id, false).await
    }

    /// Standalone render + QA + package stage used by agent orchestration.
    pub(crate) async fn render_video_stage(&self, id: &str) -> Result<RenderStageOutcome> {
        let _writer = self.project_writer(id, true)?;
        self.render_stage_locked(id, false).await
    }
}

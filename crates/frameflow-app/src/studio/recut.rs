use super::*;

// A subtitle may contain several ideas. Pick only intact clauses, not a
// substring of a number or a word. Timings stay within this cue.
fn clause_turn(cue: &SubtitleCue, from: f64, to: f64) -> Option<(f64, String, String)> {
    let duration = cue.end_sec - cue.start_sec;
    if !duration.is_finite()
        || duration < 4.0
        || cue.text.contains(['“', '”', '「', '」', '‘', '’'])
    {
        return None;
    }
    let n = cue.text.chars().count() as f64;
    if n == 0.0 || !from.is_finite() || !to.is_finite() || to <= from {
        return None;
    }
    cue.text
        .match_indices(['，', '；', '。', '！', '？'])
        .filter_map(|(i, sep)| {
            let (a, b) = cue.text.split_at(i + sep.len());
            let at = cue.start_sec + duration * a.chars().count() as f64 / n;
            let clean = |v: &str| {
                v.trim()
                    .trim_end_matches(['，', '；', '。', '！', '？'])
                    .to_owned()
            };
            let left = clean(a);
            let right = clean(b);
            (at.is_finite()
                && at - from >= 1.65
                && to - at >= 1.55
                && (3..=14).contains(&left.chars().count())
                && (3..=14).contains(&right.chars().count()))
            .then_some((at, left, right))
        })
        .min_by(|a, b| {
            (a.0 - (from + to) / 2.)
                .abs()
                .total_cmp(&(b.0 - (from + to) / 2.).abs())
        })
}

// Fast previews use whole clauses only. Keep quoted speech and paired
// comparisons intact; a short clip may still hand off to text at its end.
fn fast_turns(cues: &[&SubtitleCue], start: f64, end: f64) -> Vec<(f64, String, String)> {
    let mut turns = Vec::new();
    let mut last = start;
    for cue in cues {
        if !cue.start_sec.is_finite()
            || !cue.end_sec.is_finite()
            || cue.start_sec < last
            || cue.end_sec <= cue.start_sec
            || cue.end_sec > end
            || cue
                .text
                .contains(['“', '”', '「', '」', '‘', '’', '"', '：'])
        {
            return Vec::new();
        }
        last = cue.end_sec;
        let n = cue.text.chars().count();
        if n == 0 {
            continue;
        }
        let mut consumed = 0;
        for (i, part) in cue
            .text
            .split_inclusive(['，', '；', '。', '！', '？'])
            .enumerate()
        {
            let offset = consumed;
            consumed += part.len();
            let text = part.trim().trim_end_matches(['，', '；', '。', '！', '？']);
            if text.chars().count() < 3 {
                continue;
            }
            let at = cue.start_sec
                + (cue.end_sec - cue.start_sec) * cue.text[..offset].chars().count() as f64
                    / n as f64;
            let previous = turns.last().map_or(start, |t: &(f64, String, String)| t.0);
            if at - previous < 1.25 || end - at < 1.25 || turns.len() >= 6 {
                continue;
            }
            let left = if i == 0 {
                ""
            } else {
                cue.text[..offset]
                    .trim_end_matches(['，', '；', '。', '！', '？'])
                    .rsplit(['，', '；', '。', '！', '？'])
                    .next()
                    .unwrap_or("")
                    .trim()
            };
            if text.chars().count() <= 14 && (i == 0 || (3..=14).contains(&left.chars().count())) {
                turns.push((at, left.to_owned(), text.to_owned()));
            }
        }
    }
    turns
}

// Split a render-only copy. Never replace the authored speech timeline.
fn recut(t: &mut Timeline, clips: &HashMap<String, f64>, fast: bool, spoken: bool) -> Vec<String> {
    let mut changed = Vec::new();
    let mut shots = Vec::new();
    for s in &t.scenes {
        // A scene with explicit direction keeps its own window: its stage
        // objects reveal on the narration beats and a generated clip was
        // planned for exactly this shot, so cutting it up would discard both.
        if s.directing.as_ref().is_some_and(|d| !d.stage.is_empty() || d.shot.is_some()) {
            shots.push(s.clone());
            continue;
        }
        let clip = s
            .visual_asset
            .as_ref()
            .and_then(|id| clips.get(id))
            .copied();
        let text_only = s.visual_asset.is_none()
            && !matches!(
                s.visual_kind.as_deref(),
                Some("compare" | "number" | "steps" | "checklist")
            )
            && s.narration.trim() != frameflow_core::editorial::PROMO_LINE;
        let mut cuts = vec![s.start_sec];
        let mut turns = Vec::new();
        if let Some(len) = clip.filter(|v| *v >= 1.0 && s.duration_sec - *v >= 1.6) {
            // Leave the source unlooped; cut from its end to the spoken point.
            let end = s.start_sec + len;
            let handoff = if spoken && fast {
                let cues: Vec<_> = t.subtitles.iter().filter(|c| c.scene_id == s.id).collect();
                fast_turns(&cues, s.start_sec, s.end_sec)
                    .into_iter()
                    .map(|turn| turn.0)
                    .find(|at| *at >= end && *at - end <= 0.5)
                    .unwrap_or(end)
            } else {
                end
            };
            cuts.push(handoff);
        } else if fast {
            if s.visual_asset.is_none()
                && !matches!(
                    s.visual_kind.as_deref(),
                    Some("compare" | "number" | "quote")
                )
                && (spoken || s.visual_kind.as_deref() != Some("checklist"))
                && s.narration.trim() != frameflow_core::editorial::PROMO_LINE
                && !s
                    .narration
                    .contains(['“', '”', '「', '」', '‘', '’', '"', '：'])
            {
                let cues: Vec<_> = t.subtitles.iter().filter(|c| c.scene_id == s.id).collect();
                turns = fast_turns(&cues, s.start_sec, s.end_sec);
                cuts.extend(turns.iter().map(|turn| turn.0));
            }
        } else if text_only && s.duration_sec >= 4.0 {
            for cue in t.subtitles.iter().filter(|c| c.scene_id == s.id) {
                if cue.start_sec - cuts.last().unwrap() >= 1.65
                    && s.end_sec - cue.start_sec >= 1.55
                    && cuts.len() < 4
                {
                    cuts.push(cue.start_sec);
                }
            }
            for cue in t.subtitles.iter().filter(|c| c.scene_id == s.id) {
                if cuts.len() >= 4 {
                    break;
                }
                let from = cuts
                    .iter()
                    .copied()
                    .filter(|v| *v <= cue.start_sec)
                    .next_back()
                    .unwrap_or(s.start_sec);
                let to = cuts
                    .iter()
                    .copied()
                    .find(|v| *v > cue.start_sec)
                    .unwrap_or(s.end_sec);
                if let Some(turn) = clause_turn(cue, from, to) {
                    cuts.push(turn.0);
                    cuts.sort_by(f64::total_cmp);
                    turns.push(turn);
                }
            }
            if cuts.len() == 1 && s.visual_points.len() >= 2 {
                cuts.push(s.start_sec + s.duration_sec * 0.48);
            }
        }
        cuts.push(s.end_sec);
        if cuts.len() > 2 {
            changed.push(s.id.clone());
        }
        for (i, pair) in cuts.windows(2).enumerate() {
            let mut shot = s.clone();
            shot.start_sec = pair[0];
            shot.end_sec = pair[1];
            shot.duration_sec = pair[1] - pair[0];
            shot.speech_end_sec = s.speech_end_sec.clamp(pair[0], pair[1]);
            if i > 0 {
                let cue = t.subtitles.iter().find(|c| {
                    c.scene_id == s.id && c.start_sec <= pair[0] + 0.01 && c.end_sec > pair[0]
                });
                let focus = cue
                    .map(|c| c.text.as_str())
                    .and_then(|text| {
                        text.split(['，', '。', '；', '！', '？'])
                            .map(str::trim)
                            .filter(|s| (3..=14).contains(&s.chars().count()))
                            .max_by_key(|s| s.chars().count())
                    })
                    .or_else(|| s.visual_points.get(i).map(String::as_str))
                    .unwrap_or(&s.headline);
                shot.visual_asset = None;
                shot.visual_kind = Some("spotlight".into());
                shot.visual_points = vec![focus.to_owned()];
                shot.headline = focus.to_owned();
                shot.id = format!("{}-cut{i}", s.id);
            } else if cuts.len() > 2 && text_only && s.visual_points.len() > 1 {
                shot.visual_points.truncate(1);
            }
            if let Some((at, left, right)) = turns
                .iter()
                .find(|(at, left, _)| *at == pair[0] || (*at == pair[1] && !left.is_empty()))
            {
                let focus = if *at == pair[0] { right } else { left };
                let opening = fast && i == 0 && s.visual_kind.as_deref() == Some("hook");
                shot.headline = focus.clone();
                shot.visual_kind = Some(if opening { "hook" } else { "spotlight" }.into());
                shot.visual_points = vec![focus.clone()];
                // Keep the last visible action as context, not a new numbered
                // instruction. Never imply sequence for an unrelated pair.
                if fast
                    && *at == pair[0]
                    && s.visual_kind.as_deref() == Some("steps")
                    && !left.is_empty()
                    && left != right
                    && s.narration.contains(left)
                    && s.narration.contains(right)
                {
                    shot.visual_kind = Some("step_follow".into());
                    shot.visual_points.insert(0, left.clone());
                }
            }
            shots.push(shot);
        }
    }
    t.scenes = shots;
    changed
}

#[test]
fn fast_cut_preserves_short_phrases_quotes_and_bad_timings() {
    let mut cue = SubtitleCue {
        start_sec: 0.,
        end_sec: 4.8,
        scene_id: "S1".into(),
        text: "打开盒盖，取出滤纸，折好边缘。".into(),
    };
    let turns = fast_turns(&[&cue], 0., 5.);
    assert_eq!(turns.len(), 2);
    assert_eq!(turns[0].2, "取出滤纸");
    assert_eq!(turns[1].2, "折好边缘");
    assert!(fast_turns(&[&cue, &cue], 0., 5.).is_empty());
    cue.end_sec = 2.;
    assert!(fast_turns(&[&cue], 0., 2.).is_empty());
    cue.end_sec = 4.8;
    cue.text = "“打开盒盖，取出滤纸。”".into();
    assert!(fast_turns(&[&cue], 0., 5.).is_empty());
}

#[test]
fn recut_respects_clause_and_quoted_speech() {
    let mut cue = SubtitleCue {
        start_sec: 20.,
        end_sec: 26.,
        scene_id: "S1".into(),
        text: "过了一周，公交站的长椅旁，多了三把伞。".into(),
    };
    let (at, left, right) = clause_turn(&cue, 20., 26.).unwrap();
    assert!(at > 21.6 && at < 24.5);
    assert_eq!(format!("{left}，{right}。"), cue.text);
    cue.text = "她说：“过了一周，椅子旁边多了三把伞。”".into();
    assert!(clause_turn(&cue, 20., 26.).is_none());
    cue.text = "过了一周，公交站的长椅旁，多了三把伞。".into();
    cue.start_sec = f64::NAN;
    assert!(clause_turn(&cue, 20., 26.).is_none());
    cue.start_sec = 20.;
    cue.end_sec = 20.;
    assert!(clause_turn(&cue, 20., 26.).is_none());
}

// Split only the painted copy at matching punctuation, never the delivered
// transcript. A clip end inside a word must not truncate the active cue.
fn split_spoken(cue: &SubtitleCue, cuts: &[f64]) -> Vec<SubtitleCue> {
    let mut out = Vec::new();
    let mut start = cue.start_sec;
    let mut offset = 0;
    let count = cue.text.chars().count();
    for (index, (byte, ch)) in cue.text.char_indices().enumerate() {
        if index + 1 == count || !"，；。！？".contains(ch) {
            continue;
        }
        let at = cue.start_sec + (cue.end_sec - cue.start_sec) * (index + 1) as f64 / count as f64;
        if cuts.iter().any(|cut| (cut - at).abs() < 1e-6) {
            let end = byte + ch.len_utf8();
            out.push(SubtitleCue {
                start_sec: start,
                end_sec: at,
                text: cue.text[offset..end].into(),
                scene_id: cue.scene_id.clone(),
            });
            start = at;
            offset = end;
        }
    }
    out.push(SubtitleCue {
        start_sec: start,
        text: cue.text[offset..].into(),
        ..cue.clone()
    });
    out
}

pub(super) fn spoken_picture(timeline: &mut Timeline, fast: bool) {
    let mut cuts = Vec::new();
    for shot in &mut timeline.scenes {
        if shot.visual_asset.is_none() {
            shot.visual_kind = Some("spoken".into());
            cuts.push(shot.start_sec);
        }
    }
    if fast {
        timeline.subtitles = timeline
            .subtitles
            .iter()
            .flat_map(|cue| split_spoken(cue, &cuts))
            .collect();
    }
}

#[test]
fn spoken_split_preserves_punctuation_times_and_unsplit_words() {
    let cue = SubtitleCue {
        start_sec: 2.,
        end_sec: 8.,
        scene_id: "s".into(),
        text: "天亮，船到。".into(),
    };
    assert_eq!(split_spoken(&cue, &[3., 6.]), vec![cue.clone()]);
    let parts = split_spoken(&cue, &[3., 5., 6.]);
    assert_eq!(parts.len(), 2);
    assert_eq!(
        (
            parts[0].start_sec,
            parts[0].end_sec,
            parts[1].start_sec,
            parts[1].end_sec
        ),
        (2., 5., 5., 8.)
    );
    assert_eq!(format!("{}{}", parts[0].text, parts[1].text), cue.text);
}

impl StudioService {
    pub(super) fn clip_lengths(&self, clips: &HashSet<String>) -> Result<HashMap<String, f64>> {
        let mut lengths = HashMap::new();
        for key in clips {
            if let Some(ms) = self.store.get_asset(key)?.and_then(|a| a.duration_ms).filter(|v| *v > 0) {
                lengths.insert(key.clone(), ms as f64 / 1000.);
            }
        }
        Ok(lengths)
    }

    pub(super) fn cut_visuals(
        &self,
        timeline: &mut Timeline,
        clips: &HashSet<String>,
        fast: bool,
        spoken: bool,
    ) -> Result<Vec<String>> {
        let lengths = self.clip_lengths(clips)?;
        Ok(recut(timeline, &lengths, fast, spoken))
    }

    pub async fn repair_project(
        &self,
        id: &str,
        actions: Option<Vec<String>>,
    ) -> Result<RepairPlan> {
        let actions = actions.unwrap_or_default();
        let fast = actions == ["fast_cut"] || actions == ["spoken_fast"];
        if !actions.is_empty() && actions != ["recut"] && !fast {
            return Err(FrameError::Validation(
                "仅支持 recut、fast_cut 或 spoken_fast 独立试剪，省略动作只读建议。".into(),
            ));
        }
        let _lock = if actions.is_empty() {
            None
        } else {
            Some(self.project_writer(id, true)?)
        };
        let project = self.load_project(id)?;
        let suggestions = project
            .qa
            .as_ref()
            .map(|q| repair_suggestions(&q.checks))
            .unwrap_or_default();
        let mut plan = RepairPlan {
            project_id: id.into(),
            suggestions,
            applied: false,
            preview: None,
        };
        if actions.is_empty() {
            return Ok(plan);
        }
        let dir = self.project_directory(id)?;
        let mut timeline = project
            .timeline
            .clone()
            .ok_or_else(|| FrameError::Conflict("请先制作成片。".into()))?;
        let script = project
            .script
            .as_ref()
            .ok_or_else(|| FrameError::Conflict("缺少脚本。".into()))?;
        self.validate_asset_references(
            id,
            &project.target_account_ids,
            script,
            project.style.bgm_asset_id.as_deref(),
        )?;
        let original = sha256_file(&dir.join("renders/video.mp4"))?;
        if project
            .qa
            .as_ref()
            .and_then(|q| q.inspected_sha256.as_ref())
            != Some(&original)
            || timeline.script_hash != super::voice_script_hash(script)?
        {
            return Err(FrameError::Conflict(
                "原片或稿件与质检记录不符，请重新制作。".into(),
            ));
        }
        let (assets, clips) = self.resolve_scene_assets(&project, &timeline)?;
        let asset_credits = self.resolve_asset_credits(&timeline)?;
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
        let changed = self.cut_visuals(&mut timeline, &clips, fast, actions == ["spoken_fast"])?;
        let mascot_presenter = project
            .creative
            .as_ref()
            .and_then(|b| b.presenter)
            == Some(frameflow_core::models::PresenterKind::Mascot);
        if !mascot_presenter
            && (actions == ["spoken_fast"]
            || (actions == ["recut"]
                && project
                    .creative
                    .as_ref()
                    .and_then(|b| b.edit_style)
                    .is_some_and(|s| s.spoken())))
        {
            spoken_picture(&mut timeline, fast);
        }
        if changed.is_empty() {
            return Err(FrameError::Conflict(
                "没有适合切开的长文字镜头或短素材，请先手动调整分镜。".into(),
            ));
        }
        let bgm = self.resolve_bgm(&project)?;
        let (cfg, media) = self.live.read().unwrap_or_else(|e| e.into_inner()).clone();
        let tmp = tempfile::Builder::new()
            .suffix(".mp4")
            .tempfile_in(dir.join("renders"))?
            .into_temp_path();
        media.render_video(&RenderVideoJob {
            project: &project,
            timeline: &timeline,
            output: &tmp,
            voice_wav: &dir.join("audio/voice.wav"),
            bgm: bgm.as_deref(),
            assets: &assets,
            asset_credits: &asset_credits,
            clips: &clips,
            ai_clips: &ai_clips,
            video: &cfg.video,
        })?;
        let muted = project.qa.as_ref().is_some_and(|q| {
            q.checks
                .iter()
                .any(|c| c.id == "cut_audio" && c.severity == QaSeverity::Info)
        });
        let checks = media.inspect_cut(&tmp, &timeline, muted)?;
        let hash = sha256_file(&tmp)?;
        let mode = &actions[0];
        let path = dir.join("renders").join(format!("{mode}-{original}.mp4"));
        let starts: Vec<_> = timeline.scenes.iter().map(|s| s.start_sec).collect();
        tmp.persist(&path).map_err(|e| FrameError::Io(e.error))?;
        plan.preview = Some(
            json!({"mode":mode,"starts":starts,"path":path,"original":original,"sha256":hash,"checks":checks,"changed":changed,"shots":timeline.scenes.len()}),
        );
        plan.applied = true;
        Ok(plan)
    }
}

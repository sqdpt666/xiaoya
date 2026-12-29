use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const SCHEMA_VERSION: u32 = 2;

fn default_language() -> String {
    "zh-CN".into()
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    #[default]
    Draft,
    Scripted,
    Voiced,
    Rendered,
    Packaged,
}

impl Stage {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Scripted => "scripted",
            Self::Voiced => "voiced",
            Self::Rendered => "rendered",
            Self::Packaged => "packaged",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Draft => "草稿",
            Self::Scripted => "脚本就绪",
            Self::Voiced => "配音完成",
            Self::Rendered => "成片已渲染",
            Self::Packaged => "交付包已生成",
        }
    }

    pub fn index(self) -> u8 {
        match self {
            Self::Draft => 0,
            Self::Scripted => 1,
            Self::Voiced => 2,
            Self::Rendered => 3,
            Self::Packaged => 4,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CoverCopy {
    /// Short lead-in above the title.
    pub eyebrow: String,
    /// Main poster title. Explicit newlines are respected by the renderer.
    pub title: String,
    /// Short promise / stamp under the title.
    pub subtitle: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Scene {
    #[serde(default)]
    pub id: String,
    /// Large on-screen headline (not the spoken narration).
    pub headline: String,
    #[serde(default)]
    pub subheadline: Option<String>,
    /// Spoken text for this scene.
    pub narration: String,
    /// Optional asset ID used as an image background.
    #[serde(default)]
    pub visual_asset: Option<String>,
    /// Optional `#RRGGBB` accent override for this scene.
    #[serde(default)]
    pub accent: Option<String>,
    /// Director's visual treatment for this scene: `hook`, `steps`,
    /// `compare`, `number`, `checklist`, `quote`, `diagram`, or `spotlight`.
    /// Older scripts omit it; the renderer then derives a treatment from the
    /// scene position and copy. This is presentation direction, never a fact.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visual_kind: Option<String>,
    /// 1–3 very short on-screen labels/numbers that the animated focal panel
    /// reveals one beat at a time. Not shown as duplicate subtitles.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub visual_points: Vec<String>,
    /// Optional search phrase for B-roll / illustration material. It is a
    /// direction only and is never fetched automatically without an asset
    /// source configured by the operator.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub b_roll_query: Option<String>,
    /// Optional visual brief for an image/video generation model: subject,
    /// action and setting for this particular shot. It is direction, never a
    /// fact, and is never spoken or shown as a caption.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_prompt: Option<String>,
    /// 1-based indexes into `Script.sources` for the external claims made in
    /// this scene. Empty for personal experience or opinion. Traceability
    /// only: it does not mean the source was independently verified.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub source_refs: Vec<u32>,
    /// Optional director's notes for a scene: who speaks, which chapter it
    /// belongs to, program-drawn stage objects and the cinematography contract
    /// for a generated clip. Omit it entirely for legacy scripts so their
    /// hashes, cached voices and renders stay byte-identical.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub directing: Option<SceneDirection>,
}

/// Chapter outline of a script. Chapters are titles only; their on-screen
/// timing is derived from the real narration after voice synthesis.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Chapter {
    pub id: String,
    /// Short tab label, ideally 3–6 Chinese characters.
    pub title: String,
}

/// One object on a scene's stage, drawn by the renderer (never by an image
/// model). Objects stay on screen and accumulate from beat to beat, which is
/// how an explainer keeps changing every 1–2 seconds without cutting.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct StageElement {
    /// `card` `chip` `app` `blob` `monitor` `arrow` `check` `gauge` `stack`
    /// `counter` (see `validation::STAGE_KINDS`).
    pub kind: String,
    /// Label or, for `app`, the tile letters (e.g. `Ps`). `*word*` is
    /// highlighted in the accent colour.
    #[serde(default)]
    pub text: String,
    /// Top-left position as a fraction of the stage area (0..1).
    #[serde(default)]
    pub x: f32,
    #[serde(default)]
    pub y: f32,
    /// Width as a fraction of the stage area width (0..1).
    #[serde(default = "default_stage_width")]
    pub w: f32,
    /// Fraction of the scene (0..1) at which the object pops in.
    #[serde(default)]
    pub show_at: f32,
    /// Fraction of the scene at which the object leaves; it stays until the
    /// end of the scene when omitted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hide_at: Option<f32>,
}

fn default_stage_width() -> f32 {
    0.5
}

/// Cinematography contract handed to a video generation model. Every field is
/// optional; each one that is present is compiled into an explicit prompt
/// instruction (and, where the provider supports it, a native parameter)
/// instead of being left to chance.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ShotSpec {
    /// See `validation::SHOT_SIZES`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shot_size: Option<String>,
    /// See `validation::CAMERA_MOVES`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub camera: Option<String>,
    /// Lens / perspective note, e.g. `24mm 超广角` or `85mm 长焦浅景深`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lens: Option<String>,
    /// Light and colour note, e.g. `室内暖白炽灯，窗外深蓝夜色`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lighting: Option<String>,
    /// Action beats in order, one short clause each. The clip must complete
    /// them within its duration.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub action_beats: Vec<String>,
    /// What the last frame must look like, used as the bridge into the next
    /// shot (a wipe, a flash, an occlusion...).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_state: Option<String>,
    /// Fixed seed for reproducible retries.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct SceneDirection {
    /// `presenter` (default) or `buddy`: who narrates this scene.
    pub speaker: String,
    /// Id of a `Script.chapters` entry.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chapter: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub stage: Vec<StageElement>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shot: Option<ShotSpec>,
}

impl Default for SceneDirection {
    fn default() -> Self {
        Self {
            speaker: "presenter".into(),
            chapter: None,
            stage: Vec::new(),
            shot: None,
        }
    }
}

impl SceneDirection {
    pub fn buddy_speaks(&self) -> bool {
        self.speaker == "buddy"
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Source {
    pub title: String,
    pub url: String,
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Script {
    pub title: String,
    pub description: String,
    pub tags: Vec<String>,
    pub cover: CoverCopy,
    pub scenes: Vec<Scene>,
    #[serde(default)]
    pub sources: Vec<Source>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub chapters: Vec<Chapter>,
    #[serde(default)]
    pub ai_generated: bool,
    #[serde(default = "default_language")]
    pub language: String,
}

impl Script {
    pub fn narration(&self) -> String {
        self.scenes
            .iter()
            .map(|scene| scene.narration.trim())
            .collect::<Vec<_>>()
            .join("\n")
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct StyleSettings {
    pub theme: String,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub accent: Option<String>,
    pub bgm_asset_id: Option<String>,
    /// House style anchor shared by every generated shot of this project, so
    /// separately generated images/videos still look like one film.
    pub visual_style: VisualStyle,
}

impl Default for StyleSettings {
    fn default() -> Self {
        Self {
            theme: "midnight".into(),
            width: 1080,
            height: 1920,
            fps: 30,
            accent: None,
            bgm_asset_id: None,
            visual_style: VisualStyle::Auto,
        }
    }
}

/// Fixed set of visual styles handed to image/video generation models. A
/// closed enum keeps prompts reproducible and testable.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum VisualStyle {
    #[default]
    Auto,
    Photo,
    Illustration,
    ThreeD,
    Cinematic,
}

impl VisualStyle {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "" | "auto" => Some(Self::Auto),
            "photo" => Some(Self::Photo),
            "illustration" => Some(Self::Illustration),
            "three_d" | "3d" => Some(Self::ThreeD),
            "cinematic" => Some(Self::Cinematic),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Photo => "photo",
            Self::Illustration => "illustration",
            Self::ThreeD => "three_d",
            Self::Cinematic => "cinematic",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "自动（随题材）",
            Self::Photo => "纪实摄影",
            Self::Illustration => "扁平编辑插画",
            Self::ThreeD => "柔和 3D 渲染",
            Self::Cinematic => "电影感",
        }
    }

    /// One fixed short anchor sentence per style. `None` means the caller
    /// derives a style from the genre instead of adding an anchor.
    pub fn prompt_anchor(self) -> Option<&'static str> {
        match self {
            Self::Auto => None,
            Self::Photo => Some("纪实摄影质感，自然光，真实材质与景深，克制调色，非夸张商业棚拍"),
            Self::Illustration => Some("现代扁平编辑插画，干净色块与清晰轮廓，克制的双色/三色配色，非写实照片"),
            Self::ThreeD => Some("柔和 3D 渲染，圆润造型与细腻材质，柔光棚景，非像素风"),
            Self::Cinematic => Some("电影感画面，层次分明的光影，轻微胶片颗粒与宽银幕构图感，非动画"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SubtitleCue {
    pub start_sec: f64,
    pub end_sec: f64,
    pub text: String,
    pub scene_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TimedScene {
    pub id: String,
    pub index: usize,
    pub headline: String,
    #[serde(default)]
    pub subheadline: Option<String>,
    pub narration: String,
    #[serde(default)]
    pub visual_asset: Option<String>,
    #[serde(default)]
    pub accent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visual_kind: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub visual_points: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub b_roll_query: Option<String>,
    pub start_sec: f64,
    /// End of the scene's audio, including the configured tail silence.
    pub end_sec: f64,
    /// End of audible narration (subtitle timing is calculated inside this).
    pub speech_end_sec: f64,
    pub duration_sec: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub directing: Option<SceneDirection>,
}

/// Chapter timing measured from the synthesized narration.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TimedChapter {
    pub id: String,
    pub title: String,
    pub start_sec: f64,
    pub end_sec: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Timeline {
    pub duration_sec: f64,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    /// Project-relative path to the assembled narration WAV.
    pub voice: String,
    pub voice_fingerprint: String,
    pub script_hash: String,
    pub scenes: Vec<TimedScene>,
    pub subtitles: Vec<SubtitleCue>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub chapters: Vec<TimedChapter>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct Artifacts {
    pub voice: Option<String>,
    pub video: Option<String>,
    pub cover: Option<String>,
    pub subtitles: Option<String>,
    /// Project-relative directory containing the publish-ready package.
    pub package: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct VideoProbe {
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub duration_sec: f64,
    pub video_codec: String,
    pub audio_codec: Option<String>,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum QaSeverity {
    Error,
    Warning,
    Info,
}

impl QaSeverity {
    pub fn label(self) -> &'static str {
        match self {
            Self::Error => "错误",
            Self::Warning => "提醒",
            Self::Info => "信息",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct QaCheck {
    pub id: String,
    pub label: String,
    pub passed: bool,
    pub severity: QaSeverity,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct VisualSpan {
    pub start_sec: f64,
    pub end_sec: f64,
    pub kind: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct QaReport {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub visual_spans: Vec<VisualSpan>,
    /// Visual edits only; narration and caption cues retain their source scene IDs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shot_starts: Vec<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inspected_sha256: Option<String>,
    pub passed: bool,
    pub checked_at: String,
    pub checks: Vec<QaCheck>,
    pub video: Option<VideoProbe>,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct Fingerprints {
    pub voice: Option<String>,
    pub render: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GenerationInfo {
    pub provider: String,
    #[serde(default)]
    pub model: Option<String>,
    pub created_at: String,
}

/// One item in the AI pre-publication review.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ReviewItem {
    pub id: String,
    pub label: String,
    /// `pass`, `warn`, or `fail`.
    pub status: String,
    pub detail: String,
    #[serde(default)]
    pub suggestion: Option<String>,
}

/// Result of the AI review step. `subject_hash` binds the review to one exact
/// project content version (script + rendered assets + target accounts).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AiReview {
    pub provider: String,
    #[serde(default)]
    pub model: Option<String>,
    pub completed_at: String,
    pub summary: String,
    /// `low`, `medium`, or `high` (high blocks human approval until fixed).
    pub risk_level: String,
    pub items: Vec<ReviewItem>,
    pub subject_hash: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum HumanDecision {
    #[default]
    Pending,
    Approved,
    Rejected,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct HumanReview {
    pub decision: HumanDecision,
    pub reviewer: Option<String>,
    pub note: Option<String>,
    pub reviewed_at: Option<String>,
    pub subject_hash: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct ReviewState {
    pub subject_hash: Option<String>,
    pub ai: Option<AiReview>,
    pub human: HumanReview,
    /// The latest human rejection, kept across the content change it caused.
    /// It lets the operator see which feedback a rewrite was based on, while
    /// `human` above always describes only the current content version.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_rejection: Option<HumanReview>,
}

/// One built-in specialist on a project's crew. Roles are fixed by the
/// pipeline, so an old project gains a crew without any migration.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TeamMember {
    pub id: String,
    pub name: String,
    pub duty: String,
    /// `waiting`, `ready`, `working`, `done`, `blocked`, or `human`.
    pub status: String,
    pub detail: String,
    #[serde(default)]
    pub updated_at: Option<String>,
    /// `leader` or `specialist` when the member comes from a team blueprint.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    /// Id of the agent this member reports to (absent for the leader).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reports_to: Option<String>,
    /// Ids of the team tasks assigned to this agent.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tasks: Vec<String>,
    /// The task this agent is working on or waiting to run next.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_task: Option<String>,
    /// Standing instructions shown in the agent team editor/board.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instructions: Option<String>,
}

/// A recorded hand-off between two roles, newest last.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TeamHandoff {
    pub from: String,
    pub to: String,
    pub message: String,
    pub at: String,
}

/// The crew assigned to one project, plus what the director proposes next.
/// This is derived from the project's real artifacts, never a parallel state.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct TeamState {
    pub members: Vec<TeamMember>,
    /// Bookkeeping only. The edit-conflict revision hash deliberately leaves
    /// this out, so a hand-off never looks like a content change.
    pub handoffs: Vec<TeamHandoff>,
    /// The step the director would take next: `script`, `produce`, `review`,
    /// `human_review`, `publish`, or `done`.
    pub next_step: String,
    pub next_label: String,
    /// True when the step needs the operator to confirm before it runs.
    pub needs_confirmation: bool,
    pub updated_at: Option<String>,
    /// Bound team blueprint id. `None` means the built-in standard team.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team_id: Option<String>,
    /// Latest orchestration run. Bookkeeping only: excluded from
    /// `content_revision`, so writing run logs never invalidates a review.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<crate::agents::TeamRun>,
    /// Earlier runs, newest first, capped by the service.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub history: Vec<crate::agents::TeamRun>,
}

/// A locally persisted TikHub (Douyin App V3) response. The cache key is
/// derived from the operation and its normalized parameters, so asking for the
/// same information again never calls the paid upstream unless the caller
/// explicitly refreshes it (or a configured TTL has elapsed).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TikhubCacheEntry {
    pub cache_key: String,
    pub operation: String,
    pub endpoint: String,
    pub params: Value,
    /// Raw TikHub JSON response, preserved in full for traceability.
    pub response: Value,
    pub fetched_at: String,
    #[serde(default)]
    pub expires_at: Option<String>,
}

/// Author intent, separate from account policy and from published copy.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default, deny_unknown_fields)]
pub struct CreativeBrief {
    pub genre: VideoGenre,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edit_style: Option<EditStyle>,
    /// Optional on-screen presenter. Absent keeps the existing scene layouts.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub presenter: Option<PresenterKind>,
    pub duration_secs: Option<u32>,
    pub audience: String,
    pub material: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub visuals: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub auto_match: Option<bool>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum EditStyle {
    Standard,
    FastCut,
    Spoken,
    SpokenFast,
}

impl EditStyle {
    pub fn fast(self) -> bool { matches!(self, Self::FastCut | Self::SpokenFast) }
    pub fn spoken(self) -> bool { matches!(self, Self::Spoken | Self::SpokenFast) }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PresenterKind {
    /// Original procedural sprout host on scenes without image or video assets.
    Mascot,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum VideoGenre {
    #[default]
    Auto,
    Knowledge,
    Tutorial,
    Story,
    News,
    Product,
    Life,
}

impl VideoGenre {
    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "自动判断", Self::Knowledge => "知识解释", Self::Tutorial => "实操教程",
            Self::Story => "叙事故事", Self::News => "资讯核验", Self::Product => "产品演示", Self::Life => "生活分享",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Project {
    pub schema_version: u32,
    pub id: String,
    pub name: String,
    pub topic: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub creative: Option<CreativeBrief>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub visual_matches: Vec<VisualMatch>,
    pub created_at: String,
    pub updated_at: String,
    pub stage: Stage,
    #[serde(default)]
    pub script: Option<Script>,
    pub style: StyleSettings,
    #[serde(default)]
    pub timeline: Option<Timeline>,
    #[serde(default)]
    pub artifacts: Artifacts,
    #[serde(default)]
    pub qa: Option<QaReport>,
    #[serde(default)]
    pub fingerprints: Fingerprints,
    #[serde(default)]
    pub generation: Option<GenerationInfo>,
    /// Douyin accounts this project belongs to. New projects must select at
    /// least one; old schema-v1 projects may have an empty list.
    #[serde(default)]
    pub target_account_ids: Vec<String>,
    /// Direction chosen when this project was created. Absent on older drafts;
    /// generating a direction requires it to be enabled by the owning account.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direction: Option<String>,
    /// AI + human publication review. Any content change resets/invalidates it.
    #[serde(default)]
    pub review: ReviewState,
    /// Built-in crew for this project. Absent on older projects.
    #[serde(default)]
    pub team: TeamState,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct VisualMatch {
    pub scene_id: String,
    pub asset_id: String,
    pub reason: String,
}

impl Project {
    /// Revision used for optimistic edit and review checks. Crew bookkeeping
    /// (hand-off log, crew timestamp) is not content: recording that a
    /// colleague handed work over must never invalidate the operator's edit or
    /// a pending review.
    pub fn content_revision(&self) -> crate::Result<String> {
        let mut copy = self.clone();
        // Team bookkeeping (hand-offs, run logs, bound blueprint) is not
        // content: recording a hand-off or an orchestration run must never
        // invalidate the operator's edit or a pending review.
        copy.team = TeamState::default();
        crate::util::stable_json_hash(&copy)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ScriptRevision {
    /// Operator feedback from the manual review that rejected the previous cut.
    pub note: String,
    /// The previous script, so the model can revise instead of starting over.
    pub previous_script: Script,
}

#[derive(Debug, Clone, Serialize)]
pub struct ScriptRequest {
    pub topic: String,
    pub style: String,
    pub duration_secs: u32,
    /// Account editorial snapshot for this generation only.
    #[serde(default)]
    pub brief: Option<crate::editorial::ScriptBrief>,
    /// Present only when the operator asked for a rewrite of a rejected script.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<ScriptRevision>,
    /// Bounded summary (kind, name, tags) of images/videos the project may
    /// actually use, so `b_roll_query` is written against real local stock.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asset_inventory: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PublishPlatform {
    Douyin,
    Command,
}

impl PublishPlatform {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Douyin => "douyin",
            Self::Command => "command",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Douyin => "抖音",
            Self::Command => "外部发布命令",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Visibility {
    #[default]
    Public,
    Private,
    Friends,
}

impl Visibility {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Public => "public",
            Self::Private => "private",
            Self::Friends => "friends",
        }
    }

    /// Douyin publish API `private_status` values.
    pub fn douyin_private_status(self) -> u8 {
        match self {
            Self::Public => 0,
            Self::Private => 1,
            Self::Friends => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PublishStatus {
    Prepared,
    DryRun,
    Submitted,
    Failed,
    NeedsAuth,
    OutcomeUnknown,
}

impl PublishStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Prepared => "prepared",
            Self::DryRun => "dry_run",
            Self::Submitted => "submitted",
            Self::Failed => "failed",
            Self::NeedsAuth => "needs_auth",
            Self::OutcomeUnknown => "outcome_unknown",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "prepared" => Self::Prepared,
            "dry_run" => Self::DryRun,
            "submitted" => Self::Submitted,
            "failed" => Self::Failed,
            "needs_auth" => Self::NeedsAuth,
            "outcome_unknown" => Self::OutcomeUnknown,
            _ => return None,
        })
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Prepared => "待确认",
            Self::DryRun => "已预演",
            Self::Submitted => "已提交，待平台审核",
            Self::Failed => "发布失败",
            Self::NeedsAuth => "需要重新授权",
            Self::OutcomeUnknown => "结果未知，需人工核对",
        }
    }
}

/// A frozen description of exactly what would be published. Its hash is both
/// the human-review boundary and the upload idempotency key.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PublishSnapshot {
    pub platform: PublishPlatform,
    pub title: String,
    pub description: String,
    pub tags: Vec<String>,
    pub visibility: Visibility,
    pub video_sha256: String,
    pub cover_sha256: Option<String>,
    pub ai_generated: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Publication {
    pub id: String,
    pub project_id: String,
    pub platform: PublishPlatform,
    #[serde(default)]
    pub account_id: Option<String>,
    pub title: String,
    pub description: String,
    pub tags: Vec<String>,
    pub visibility: Visibility,
    pub status: PublishStatus,
    pub idempotency_key: String,
    pub snapshot_hash: String,
    #[serde(default)]
    pub remote_id: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub video_media_id: Option<String>,
    #[serde(default)]
    pub cover_media_id: Option<String>,
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default)]
    pub raw_response: Option<Value>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Account {
    pub id: String,
    pub platform: String,
    pub display_name: String,
    #[serde(default)]
    pub external_id: Option<String>,
    pub credential_status: String,
    pub active: bool,
    #[serde(default)]
    pub metadata: Value,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AssetKind {
    Image,
    Video,
    Audio,
    Music,
    Document,
    Other,
}

impl AssetKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Image => "image",
            Self::Video => "video",
            Self::Audio => "audio",
            Self::Music => "music",
            Self::Document => "document",
            Self::Other => "other",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Image => "图片",
            Self::Video => "视频",
            Self::Audio => "音频",
            Self::Music => "音乐",
            Self::Document => "文档",
            Self::Other => "其他",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct KnowledgeEntry {
    pub id: String,
    pub title: String,
    pub body: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub source_url: Option<String>,
    /// Optional asset this knowledge card describes or cites.
    #[serde(default)]
    pub linked_asset_id: Option<String>,
    #[serde(default)]
    pub scope: AssetScope,
    #[serde(default)]
    pub scope_ids: Vec<String>,
    pub created_at: String,
    pub updated_at: String,
}

impl KnowledgeEntry {
    pub fn allows_project(&self, project_id: &str, target_account_ids: &[String]) -> bool {
        scope_allows_project(&self.scope, &self.scope_ids, project_id, target_account_ids)
    }
}

/// Where an asset or knowledge card may be used. `Global` is available to every
/// project, `Projects` only to the listed project ids, and `Accounts` to any
/// project whose entire audience is covered by the listed Douyin accounts.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum AssetScope {
    #[default]
    Global,
    Projects,
    Accounts,
}

impl AssetScope {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Global => "global",
            Self::Projects => "projects",
            Self::Accounts => "accounts",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Global => "全部项目",
            Self::Projects => "指定项目",
            Self::Accounts => "指定账号",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Some(match value.trim() {
            "global" => Self::Global,
            "projects" => Self::Projects,
            "accounts" => Self::Accounts,
            _ => return None,
        })
    }
}

pub fn scope_allows_project(
    scope: &AssetScope,
    scope_ids: &[String],
    project_id: &str,
    target_account_ids: &[String],
) -> bool {
    match scope {
        AssetScope::Global => true,
        AssetScope::Projects => scope_ids.iter().any(|id| id == project_id),
        AssetScope::Accounts => {
            !target_account_ids.is_empty()
                && target_account_ids.iter().all(|id| scope_ids.contains(id))
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Asset {
    pub id: String,
    pub name: String,
    pub kind: AssetKind,
    /// Workspace-relative content-addressed path.
    pub path: String,
    pub sha256: String,
    pub bytes: u64,
    #[serde(default)]
    pub mime: Option<String>,
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
    #[serde(default)]
    pub duration_ms: Option<u64>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub license: Option<String>,
    #[serde(default)]
    pub source_url: Option<String>,
    #[serde(default)]
    pub scope: AssetScope,
    #[serde(default)]
    pub scope_ids: Vec<String>,
    pub created_at: String,
}

impl Asset {
    pub fn allows_project(&self, project_id: &str, target_account_ids: &[String]) -> bool {
        scope_allows_project(&self.scope, &self.scope_ids, project_id, target_account_ids)
    }
}

#[derive(Debug, Clone, Default)]
pub struct AssetFilter {
    pub kind: Option<AssetKind>,
    pub tag: Option<String>,
    pub query: Option<String>,
    /// When set, callers (StudioService::list_assets) keep only assets allowed
    /// for this project. Store::list_assets itself ignores this field.
    pub project_id: Option<String>,
}

/// A persisted image/video generation task. Long-running video jobs are
/// resumed by polling `remote_id`; a task is never re-submitted automatically
/// once the create request may have reached the provider.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GenerationJob {
    pub id: String,
    pub project_id: String,
    pub scene_id: String,
    /// `image` or `video`.
    pub kind: String,
    /// Provider protocol key, e.g. `openai_videos`.
    pub protocol: String,
    pub model: String,
    /// Final prompt actually sent (or to be sent) to the provider.
    pub prompt: String,
    /// Effective provider parameters (`size`, `seconds`, ...), as requested.
    pub params: Value,
    /// House style chosen for this shot.
    pub style: String,
    /// Project content revision when the user clicked generate. A result is
    /// only auto-bound when the script is still at this revision.
    pub base_revision: String,
    /// prepared | submitting | submitted | running | downloading | succeeded
    /// | failed | timeout | cancelled | outcome_unknown
    pub status: String,
    pub remote_id: Option<String>,
    pub asset_id: Option<String>,
    pub error: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

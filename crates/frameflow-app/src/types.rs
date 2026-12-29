use frameflow_core::config::{
    AiProviderKind, ChannelConfig, ImageProtocol, ResearchSourceKind, TtsProviderKind, VideoProtocol,
};
use frameflow_core::models::{Asset, AssetKind, AssetScope, GenerationJob, Project, Script, Stage, VisualStyle};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateProjectRequest {
    pub topic: String,
    #[serde(default)]
    pub slug: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub script: Option<Script>,
    #[serde(default)]
    pub theme: Option<String>,
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
    #[serde(default)]
    pub fps: Option<u32>,
    /// At least one Douyin account id is required by `StudioService::create_project`.
    #[serde(default)]
    pub target_account_ids: Vec<String>,
    /// One of the owning account's enabled AI content directions.
    #[serde(default)]
    pub direction: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AddAccountRequest {
    pub display_name: String,
    #[serde(default)]
    pub external_id: Option<String>,
    /// Optional stable id (letters/digits/-/_, 3–48 chars). Leave empty to generate.
    #[serde(default)]
    pub account_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IngestAssetRequest {
    /// Local path to a regular file. The workbench is local-first.
    pub path: PathBuf,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub kind: Option<AssetKind>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub license: Option<String>,
    #[serde(default)]
    pub source_url: Option<String>,
    /// Optional scope. New assets default to `global`; when ingesting an
    /// existing content hash, omitting it preserves the existing scope.
    #[serde(default)]
    pub scope: Option<AssetScope>,
    #[serde(default)]
    pub scope_ids: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateAssetScopeRequest {
    pub scope: AssetScope,
    #[serde(default)]
    pub scope_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KnowledgeWriteRequest {
    pub title: String,
    pub body: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub source_url: Option<String>,
    #[serde(default)]
    pub linked_asset_id: Option<String>,
    #[serde(default)]
    pub scope: AssetScope,
    #[serde(default)]
    pub scope_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct KnowledgeSearchRequest {
    pub query: String,
    #[serde(default)]
    pub project_id: Option<String>,
    #[serde(default)]
    pub limit: Option<usize>,
}

#[derive(Debug, Clone, Serialize)]
pub struct KnowledgeHit {
    pub id: String,
    /// `knowledge` for a wiki card, `asset` for an asset index entry.
    pub source_type: String,
    pub title: String,
    pub snippet: String,
    pub tags: Vec<String>,
    pub source_url: Option<String>,
    /// Related asset id (the linked asset for a knowledge card, or the asset itself).
    pub asset_id: Option<String>,
    pub asset_kind: Option<String>,
    pub license: Option<String>,
    pub scope: AssetScope,
    pub scope_ids: Vec<String>,
    /// Local hybrid retrieval score (relative, for ordering/debugging).
    pub score: f64,
    /// When graph expansion added this hit, the seed item's title that related to it.
    pub related_to: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct KnowledgeSearchResult {
    pub query: String,
    pub project_id: Option<String>,
    pub total_candidates: usize,
    pub took_ms: u64,
    pub strategy: String,
    pub hits: Vec<KnowledgeHit>,
    /// Copy-ready, numbered context with source/citation metadata for RAG use.
    pub context: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssetIngestResult {
    pub asset: Asset,
    pub deduplicated: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ProduceReport {
    pub project: Project,
    pub voice_reused: bool,
    pub video_reused: bool,
    pub package_created: bool,
    pub qa_passed: bool,
    /// Structured, non-destructive suggestions derived from failed cut QA checks.
    #[serde(default)]
    pub repair_suggestions: Vec<RepairSuggestion>,
    #[serde(default)]
    pub ai_review_ok: bool,
    pub message: String,
}

/// One proposed remediation for a failed cut QA check. Suggestions are plans
/// only; auditioning a cut never changes the script or the published master.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RepairSuggestion {
    pub check_id: String,
    pub action: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RepairPlan {
    pub project_id: String,
    pub suggestions: Vec<RepairSuggestion>,
    pub applied: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preview: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TikhubQueryRequest {
    /// `video` | `user_profile` | `user_videos` | `video_comments`
    pub operation: String,
    #[serde(default)]
    pub aweme_id: Option<String>,
    #[serde(default)]
    pub sec_user_id: Option<String>,
    #[serde(default)]
    pub cursor: Option<u64>,
    #[serde(default)]
    pub max_cursor: Option<u64>,
    #[serde(default)]
    pub count: Option<u32>,
    #[serde(default)]
    pub sort_type: Option<u32>,
    #[serde(default)]
    pub channel: Option<String>,
    /// Explicitly bypass the local cache. Without this flag identical requests
    /// are served locally and never call TikHub again.
    #[serde(default)]
    pub refresh: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ResearchTrendRequest {
    /// Optional topic or keywords. `{query}` in an RSS URL receives this
    /// percent-encoded phrase; empty uses the source's default stream.
    pub query: String,
    /// Forwarded to TikHub only. Free sources are always fetched live.
    pub refresh: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct TikhubCacheSummary {
    pub cache_key: String,
    pub operation: String,
    pub endpoint: String,
    pub params: serde_json::Value,
    pub fetched_at: String,
    pub expires_at: Option<String>,
    pub bytes: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct TikhubStatus {
    /// Operator master switch. A token alone never enables paid requests.
    pub enabled: bool,
    pub configured: bool,
    pub api_key_env: String,
    pub base_url: String,
    pub timeout_secs: u64,
    pub cache_ttl_secs: u64,
    pub cache_entries: u64,
    pub recent_cache: Vec<TikhubCacheSummary>,
    pub docs_url: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct TikhubResult {
    pub cache_key: String,
    pub operation: String,
    pub display_name: String,
    pub endpoint: String,
    pub params: serde_json::Value,
    /// True when this call was served from the local SQLite cache.
    pub cached: bool,
    /// True when this call actually called TikHub (and may have incurred a charge).
    pub fetched_now: bool,
    pub fetched_at: String,
    pub expires_at: Option<String>,
    pub age_secs: Option<u64>,
    /// Raw TikHub response, preserved in full.
    pub response: serde_json::Value,
}

/// Partial update accepted by the settings workbench. Only provided fields
/// change; secrets are never fields here (only the name of the env var).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct SettingsPatch {
    pub ai: Option<AiSettingsPatch>,
    pub tts: Option<TtsSettingsPatch>,
    pub video: Option<VideoSettingsPatch>,
    pub integrations: Option<IntegrationsSettingsPatch>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct CliSettingsPatch {
    pub command: Option<String>,
    pub args: Option<Vec<String>>,
    pub timeout_secs: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct AiSettingsPatch {
    pub provider: Option<AiProviderKind>,
    pub base_url: Option<String>,
    pub model: Option<String>,
    pub api_key_env: Option<String>,
    pub timeout_secs: Option<u64>,
    pub temperature: Option<f32>,
    pub reasoning_effort: Option<String>,
    /// 0 clears the override (follow the model); a positive value is tokens.
    pub context_tokens: Option<u32>,
    pub max_output_tokens: Option<u32>,
    pub send_temperature: Option<bool>,
    pub extra_instructions: Option<String>,
    pub cli: Option<CliSettingsPatch>,
}

/// Draft values for the user-triggered "test connection & tool calls" probe in
/// 设置 → 脚本写作. Nothing is saved; secrets are never part of this struct
/// (only the env/credential name).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct AiProbeRequest {
    pub provider: Option<AiProviderKind>,
    pub base_url: Option<String>,
    pub model: Option<String>,
    pub api_key_env: Option<String>,
    pub timeout_secs: Option<u64>,
    pub temperature: Option<f32>,
    pub reasoning_effort: Option<String>,
    pub send_temperature: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct TtsSettingsPatch {
    pub provider: Option<TtsProviderKind>,
    pub voice: Option<String>,
    pub model: Option<String>,
    pub base_url: Option<String>,
    pub api_key_env: Option<String>,
    pub timeout_secs: Option<u64>,
    pub rate: Option<i32>,
    pub trailing_silence_ms: Option<u32>,
    pub min_scene_secs: Option<f32>,
    /// Voice for scenes the asking companion narrates; `""` clears it.
    pub partner_voice: Option<String>,
    pub cli: Option<CliSettingsPatch>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct VideoSettingsPatch {
    pub ffmpeg_path: Option<String>,
    pub ffprobe_path: Option<String>,
    pub font_bold: Option<String>,
    pub font_regular: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct IntegrationsSettingsPatch {
    pub douyin_enabled: Option<bool>,
    pub jianying_enabled: Option<bool>,
    pub jianying_allow_write_tools: Option<bool>,
    pub external_bridge_enabled: Option<bool>,
    pub interest_card_enabled: Option<bool>,
    pub tikhub_enabled: Option<bool>,
    pub research_source: Option<ResearchSourceKind>,
    pub research_rss_url: Option<String>,
}

// ---------------------------------------------------------------------------
// Capability connections: image/video generation models and local MCP tools.
// Only environment-variable names and non-secret tool definitions are stored.
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct ImageModelPatch {
    pub enabled: Option<bool>,
    pub protocol: Option<ImageProtocol>,
    pub base_url: Option<String>,
    pub model: Option<String>,
    pub api_key_env: Option<String>,
    pub size: Option<String>,
    pub timeout_secs: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct VideoModelPatch {
    pub enabled: Option<bool>,
    pub protocol: Option<VideoProtocol>,
    pub base_url: Option<String>,
    pub model: Option<String>,
    pub api_key_env: Option<String>,
    pub seconds: Option<u32>,
    pub size: Option<String>,
    pub timeout_secs: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct McpToolPatch {
    pub id: Option<String>,
    pub name: Option<String>,
    pub description: Option<String>,
    pub enabled: Option<bool>,
    pub command: Option<String>,
    pub args: Option<Vec<String>>,
    pub timeout_secs: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ImageModelView {
    pub enabled: bool,
    pub protocol: ImageProtocol,
    pub base_url: String,
    pub model: String,
    pub api_key_env: String,
    pub key_present: bool,
    pub size: String,
    pub timeout_secs: u64,
    pub ready: bool,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct VideoModelView {
    pub enabled: bool,
    pub protocol: VideoProtocol,
    pub base_url: String,
    pub model: String,
    pub api_key_env: String,
    pub key_present: bool,
    pub seconds: u32,
    pub size: String,
    pub timeout_secs: u64,
    pub ready: bool,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct McpToolView {
    pub id: String,
    pub name: String,
    pub description: String,
    pub enabled: bool,
    pub command: String,
    pub args: Vec<String>,
    pub timeout_secs: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct CapabilitiesView {
    pub config_path: String,
    pub image: ImageModelView,
    pub video: VideoModelView,
    pub mcp_tools: Vec<McpToolView>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ModelTestResult {
    pub ok: bool,
    /// connected | missing_key | unauthorized | unreachable | timeout | http_error | invalid_response
    pub status: String,
    pub detail: String,
    pub models: Vec<String>,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct DiscoveredMcpTool {
    pub name: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct DiscoveredMcpPrompt {
    pub name: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct GenerateMediaRequest {
    pub prompt: String,
}

/// Explicit, user-confirmed generation of one image/video for one scene.
/// `scene_description` replaces only the subject block of the deterministic
/// prompt; style/composition/prohibition rules are always appended server-side.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct SceneGenerateRequest {
    /// `image` or `video`.
    pub kind: String,
    pub scene_description: Option<String>,
    pub style: Option<VisualStyle>,
    /// Must be true: the API refuses to start a paid call without it.
    pub confirm_cost: bool,
    /// Image asset used as the first frame of the clip (image-to-video).
    pub first_frame_asset_id: Option<String>,
    /// Image asset the clip must end on (first/last-frame generation).
    pub last_frame_asset_id: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct GenerationJobView {
    pub job: GenerationJob,
}

#[derive(Debug, Clone, Serialize)]
pub struct GeneratedMediaResult {
    pub ok: bool,
    /// generated | disabled | missing_key | invalid_prompt | invalid_config | unauthorized |
    /// rate_limited | timeout | generation_failed | http_error | invalid_response | save_failed
    pub status: String,
    pub detail: String,
    /// Full workspace asset metadata when generation succeeded and was registered.
    pub asset: Option<Asset>,
    /// Provider-side video job id when available (also reported on timeout/failure).
    pub remote_id: Option<String>,
    pub elapsed_ms: u64,
    /// Channel that actually produced the result, and whether a fallback
    /// channel was used after the primary channel failed.
    #[serde(default)]
    pub channel_id: Option<String>,
    #[serde(default)]
    pub channel_name: Option<String>,
    #[serde(default)]
    pub fallback_used: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct StrategyRunRequest {
    pub goal: String,
    /// Upper bound on paid image/video tool calls the AI may perform.
    pub max_tool_calls: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct StrategyStep {
    /// tool | assistant | error
    pub kind: String,
    pub tool: Option<String>,
    pub args_preview: String,
    pub ok: Option<bool>,
    pub status: String,
    pub detail: String,
    pub asset: Option<Asset>,
    pub remote_id: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct StrategyRunResult {
    pub ok: bool,
    /// completed | no_tools | ai_unavailable | invalid_goal | max_rounds | tool_failed
    pub status: String,
    pub detail: String,
    pub summary: String,
    pub steps: Vec<StrategyStep>,
    pub tool_calls: u32,
    pub ai_model: String,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct McpTestResult {
    pub ok: bool,
    /// connected | spawn_failed | timeout | protocol_error | rpc_error
    pub status: String,
    pub detail: String,
    pub tools: Vec<DiscoveredMcpTool>,
    pub prompts: Vec<DiscoveredMcpPrompt>,
    pub protocol_version: String,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct SettingsView {
    pub config_path: String,
    pub ai: AiSettingsView,
    pub tts: TtsSettingsView,
    pub video: VideoSettingsView,
    pub integrations: IntegrationsSettingsView,
    pub ai_ready: bool,
    pub ai_detail: String,
    pub tts_ready: bool,
    pub tts_detail: String,
    pub remote_publish_allowed: bool,
    pub engine_warning: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CliSettingsView {
    pub configured: bool,
    pub timeout_secs: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct AiSettingsView {
    pub provider: AiProviderKind,
    pub base_url: String,
    pub model: String,
    pub api_key_env: String,
    pub key_present: bool,
    pub timeout_secs: u64,
    pub temperature: f32,
    pub reasoning_effort: Option<String>,
    pub context_tokens: Option<u32>,
    pub max_output_tokens: Option<u32>,
    pub send_temperature: bool,
    pub extra_instructions: String,
    pub cli: CliSettingsView,
}

/// Readiness of one capability declared by a channel.
#[derive(Debug, Clone, Serialize)]
pub struct ChannelCapabilityView {
    pub configured: bool,
    pub key_present: bool,
    pub ready: bool,
    pub detail: String,
}

/// A channel as shown to the settings UI: the persisted config plus derived
/// readiness information and inherited defaults for each capability.
#[derive(Debug, Clone, Serialize)]
pub struct ChannelView {
    #[serde(flatten)]
    pub config: ChannelConfig,
    pub key_present: bool,
    pub llm_status: Option<ChannelCapabilityView>,
    pub image_status: Option<ChannelCapabilityView>,
    pub video_status: Option<ChannelCapabilityView>,
    pub speech_status: Option<ChannelCapabilityView>,
    /// Capability labels in fixed order, e.g. ["大模型", "生图"].
    pub summary: Vec<String>,
    /// True when at least one enabled capability has all fields and its key.
    pub ready: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ChannelsView {
    pub config_path: String,
    pub channels: Vec<ChannelView>,
    pub fallback: bool,
    /// Whether the workspace AI mode currently calls channel models.
    pub ai_channel_mode: bool,
    /// Whether the workspace TTS mode currently calls channel models.
    pub speech_channel_mode: bool,
    /// Ordered candidates for each capability (disabled / incomplete channels
    /// are excluded). Useful for showing the actual fallback order.
    pub llm_order: Vec<String>,
    pub image_order: Vec<String>,
    pub video_order: Vec<String>,
    pub speech_order: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ChannelsUpdateRequest {
    pub channels: Vec<ChannelConfig>,
    pub fallback: bool,
}

impl Default for ChannelsUpdateRequest {
    fn default() -> Self {
        Self {
            channels: Vec::new(),
            fallback: true,
        }
    }
}

/// Result of testing one draft channel (never persisted, never echoes keys).
#[derive(Debug, Clone, Serialize, Default)]
pub struct ChannelCapabilityTest {
    pub ok: bool,
    pub status: String,
    pub detail: String,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct ChannelTestView {
    pub ok: bool,
    pub key_present: bool,
    pub llm: Option<ChannelCapabilityTest>,
    pub image: Option<ChannelCapabilityTest>,
    pub video: Option<ChannelCapabilityTest>,
    pub speech: Option<ChannelCapabilityTest>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TtsSettingsView {
    pub provider: TtsProviderKind,
    pub voice: Option<String>,
    pub system_voices: Vec<String>,
    pub model: String,
    pub base_url: String,
    pub api_key_env: String,
    pub key_present: bool,
    pub volc_defaults: VolcDefaultsView,
    pub timeout_secs: u64,
    pub rate: i32,
    pub trailing_silence_ms: u32,
    pub min_scene_secs: f32,
    pub partner_voice: Option<String>,
    pub cli: CliSettingsView,
}

#[derive(Debug, Clone, Serialize)]
pub struct VolcDefaultsView {
    pub legacy_available: bool,
    pub resource_id: String,
    pub speaker: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct VideoSettingsView {
    pub ffmpeg_path: Option<String>,
    pub ffprobe_path: Option<String>,
    pub font_bold: Option<String>,
    pub font_regular: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct IntegrationsSettingsView {
    pub douyin_enabled: bool,
    pub jianying_enabled: bool,
    pub jianying_allow_write_tools: bool,
    pub external_bridge_enabled: bool,
    pub external_bridge_accounts: usize,
    pub interest_card_enabled: bool,
    pub tikhub_enabled: bool,
    pub research_source: ResearchSourceKind,
    pub research_rss_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DoctorCheck {
    pub id: String,
    pub label: String,
    /// `ready`, `warning`, `error` or `auth_required`.
    pub status: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DoctorReport {
    pub ready: bool,
    pub generated_at: String,
    pub checks: Vec<DoctorCheck>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceStats {
    pub projects: usize,
    pub assets: usize,
    pub accounts: usize,
    pub publications: usize,
    pub by_stage: BTreeMap<String, usize>,
    pub submitted_publications: usize,
    pub failed_publications: usize,
    pub pending_publications: usize,
    #[serde(default)]
    pub trashed_projects: usize,
}

impl WorkspaceStats {
    pub fn empty() -> Self {
        let mut by_stage = BTreeMap::new();
        for stage in [
            Stage::Draft,
            Stage::Scripted,
            Stage::Voiced,
            Stage::Rendered,
            Stage::Packaged,
        ] {
            by_stage.insert(stage.as_str().to_string(), 0);
        }
        Self {
            projects: 0,
            assets: 0,
            accounts: 0,
            publications: 0,
            by_stage,
            submitted_publications: 0,
            failed_publications: 0,
            pending_publications: 0,
            trashed_projects: 0,
        }
    }
}

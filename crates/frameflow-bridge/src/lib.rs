//! 小芽应用的传输无关操作层。
//!
//! 原来的 `frameflow-server/src/http.rs` 把「解析参数 → 调 `StudioService` → 拼 JSON」
//! 与 Axum 的提取器混在一起。这里把这些操作收敛为普通 Rust 函数与 [`dispatch`]：
//! 过渡期由 Axum 的 catch-all 路由调用，之后由 Tauri 的 `api_call` 命令调用。
//! 本 crate 不依赖 axum 或任何 HTTP 类型。

use frameflow_app::{
    AddAccountRequest, AiProbeRequest, ChannelsUpdateRequest, CreateProjectRequest, IngestAssetRequest, InterestCardActionRequest,
    GenerateMediaRequest, ImageModelPatch, KnowledgeSearchRequest, KnowledgeWriteRequest,
    McpToolPatch, ResearchTrendRequest, SceneGenerateRequest, SettingsPatch, StrategyRunRequest, StudioService,
    TikhubQueryRequest, UpdateAssetScopeRequest, VideoModelPatch,
};
use frameflow_core::config::TtsProviderKind;
use frameflow_core::content::ContentKind;
use frameflow_core::editorial::EditorialProfile;
use frameflow_core::error::FrameError;
use frameflow_core::models::{AssetFilter, AssetKind, HumanDecision, Script, Visibility};
use frameflow_core::VERSION;
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;

/// 一次进程内调用的结果。JSON 操作返回 `Json`；项目文件、素材缩略图与试听 WAV
/// 返回 `File`，由调用方映射成 HTTP 响应或 Tauri 自定义协议响应。
#[derive(Debug)]
pub enum BridgeOutput {
    Json(Value),
    File(FilePayload),
}

#[derive(Debug, Clone)]
pub struct FilePayload {
    pub status: u16,
    pub content_type: Option<&'static str>,
    pub content_range: Option<String>,
    pub accept_ranges: bool,
    pub cache_control: Option<&'static str>,
    pub body: Vec<u8>,
}

fn ok_json(value: Value) -> Result<BridgeOutput, FrameError> {
    Ok(BridgeOutput::Json(value))
}

fn ok_file(payload: FilePayload) -> Result<BridgeOutput, FrameError> {
    Ok(BridgeOutput::File(payload))
}

fn parse_query<T: DeserializeOwned>(query: &str) -> Result<T, FrameError> {
    serde_urlencoded::from_str(query)
        .map_err(|err| FrameError::Validation(format!("查询参数无效：{err}")))
}

fn parse_body<T: DeserializeOwned>(body: Option<Value>) -> Result<T, FrameError> {
    serde_json::from_value(body.unwrap_or_else(|| json!({}))).map_err(FrameError::from)
}

// ---------------------------------------------------------------------------
// 查询 / 请求体类型（从 http.rs 原样搬来）
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize, Default)]
struct SummaryQuery {
    #[serde(default)]
    fast: bool,
}

#[derive(Debug, Deserialize, Default)]
struct DoctorQuery {
    #[serde(default)]
    deep: Option<String>,
}

#[derive(Debug, Deserialize)]
struct DoctorFixBody {
    id: String,
}

#[derive(Debug, Deserialize, Default)]
struct TtsPreviewBody {
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    voice: Option<String>,
    /// The dedicated Jianying button explicitly authorizes the draft/export
    /// calls it performs. Saving settings alone does not carry that consent.
    #[serde(default)]
    allow_jianying_write: bool,
}

#[derive(Debug, Deserialize)]
struct ProductionVoiceBody {
    scene_index: usize,
    #[serde(default)]
    allow_jianying_write: bool,
}

#[derive(Debug, Deserialize)]
struct VoiceDecisionBody {
    choice: String,
    #[serde(default)]
    option: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
struct LoginControl {
    #[serde(default)]
    force: bool,
    #[serde(default)]
    confirmed: bool,
}

#[derive(Debug, Deserialize, Default)]
struct LoginLink {
    #[serde(default)]
    account_id: String,
    #[serde(default)]
    confirmed: bool,
}

#[derive(Debug, Deserialize)]
struct CreateProjectBody {
    topic: String,
    canvas: Option<frameflow_core::layout::CanvasPreset>,
    #[serde(default)]
    creative: Option<frameflow_core::models::CreativeBrief>,
    /// Required: one or more registered Douyin accounts this project belongs to.
    target_account_ids: Vec<String>,
    #[serde(default)]
    slug: Option<String>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    theme: Option<String>,
    #[serde(default)]
    direction: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
struct SampleBody {
    #[serde(default)]
    slug: Option<String>,
    #[serde(default)]
    account_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StoryboardEdit {
    revision: String,
    script: Script,
    bgm_asset_id: Option<String>,
}

#[derive(Debug, Deserialize)]
struct HumanReviewBody {
    decision: String,
    revision: Option<String>,
    #[serde(default)]
    reviewer: Option<String>,
    #[serde(default)]
    note: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TeamAction {
    revision: String,
    step: String,
}

#[derive(Debug, Deserialize)]
struct TeamBindBody {
    team_id: String,
}

#[derive(Debug, Deserialize, Default)]
struct TeamOrchestrateBody {
    #[serde(default)]
    mode: Option<String>,
    #[serde(default)]
    revision: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
struct ProduceBody {
    #[serde(default)]
    force: bool,
}

#[derive(Debug, Deserialize, Default)]
struct RewriteBody {
    /// Content revision the operator was looking at when rejecting.
    #[serde(default)]
    revision: Option<String>,
    /// Optional edited/extended feedback. Falls back to the recorded rejection note.
    #[serde(default)]
    note: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
struct PreviewBody {
    #[serde(default)]
    visibility: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
struct PublicationQuery {
    #[serde(default)]
    project: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
struct ExecuteBody {
    #[serde(default)]
    confirmed: bool,
    #[serde(default)]
    dry_run: bool,
}

#[derive(Debug, Deserialize, Default)]
struct SecretBody {
    #[serde(default)]
    value: String,
}

#[derive(Debug, Deserialize, Default)]
struct AssetQuery {
    #[serde(default)]
    kind: Option<String>,
    #[serde(default)]
    tag: Option<String>,
    #[serde(default)]
    q: Option<String>,
    /// Only return assets applicable to this project (global + this project +
    /// its target accounts).
    #[serde(default)]
    project: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
struct KnowledgeQuery {
    #[serde(default)]
    project: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
struct GenerationJobsQuery {
    #[serde(default)]
    project: Option<String>,
    /// `true` keeps only jobs that are still prepared/submitting/polling/downloading.
    #[serde(default)]
    active: Option<String>,
}

#[derive(Debug, Deserialize)]
struct AddAccountBody {
    display_name: String,
    #[serde(default)]
    external_id: Option<String>,
    #[serde(default)]
    account_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LocalProfile {
    category: String,
    tags: Vec<String>,
    local_avatar: String,
    #[serde(default)]
    editorial: Option<EditorialProfile>,
}

#[derive(Debug, Deserialize, Default)]
struct OwnDataQuery {
    #[serde(default)]
    kind: Option<String>,
    #[serde(default)]
    count: Option<u32>,
}

#[derive(Debug, Deserialize, Default)]
struct InterestCardListQuery {
    #[serde(default)]
    keyword: Option<String>,
    #[serde(default)]
    page: Option<u32>,
    #[serde(default)]
    page_size: Option<u32>,
}

#[derive(Debug, Deserialize, Default)]
struct ContentQuery {
    #[serde(default)]
    kind: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ContentActionBody {
    kind: String,
    #[serde(default)]
    project_id: Option<String>,
    action: String,
    #[serde(default)]
    input: Value,
}

#[derive(Debug, Deserialize, Default)]
struct TikhubCacheQuery {
    #[serde(default)]
    limit: Option<usize>,
}

fn parse_visibility(value: &str) -> Result<Visibility, FrameError> {
    match value {
        "public" => Ok(Visibility::Public),
        "private" => Ok(Visibility::Private),
        "friends" => Ok(Visibility::Friends),
        other => Err(FrameError::Validation(format!(
            "未知可见范围 `{other}`，可用：public、private、friends。"
        ))),
    }
}

fn parse_content_kind(value: Option<&str>) -> Result<Option<ContentKind>, FrameError> {
    match value.map(str::trim).filter(|value| !value.is_empty()) {
        None => Ok(None),
        Some(name) => ContentKind::parse(name).map(Some).ok_or_else(|| {
            FrameError::Validation(format!(
                "未知内容类型 `{name}`。可用：video、interest_card、image_text。"
            ))
        }),
    }
}

fn parse_asset_kind(value: &str) -> Result<AssetKind, FrameError> {
    Ok(match value {
        "image" => AssetKind::Image,
        "video" => AssetKind::Video,
        "audio" => AssetKind::Audio,
        "music" => AssetKind::Music,
        "document" => AssetKind::Document,
        "other" => AssetKind::Other,
        other => return Err(FrameError::Validation(format!("未知素材类型 `{other}`。"))),
    })
}

fn byte_range(value: &str, len: u64) -> Option<(u64, u64)> {
    let (left, right) = value.strip_prefix("bytes=")?.split_once('-')?;
    let last = len.checked_sub(1)?;
    let (start, end) = if left.is_empty() {
        (len.saturating_sub(right.parse().ok()?), last)
    } else {
        (
            left.parse().ok()?,
            if right.is_empty() {
                last
            } else {
                last.min(right.parse().ok()?)
            },
        )
    };
    (start <= end).then_some((start, end))
}

/// 把 `method + path_and_query + JSON body + Range` 分发到具体的操作函数。
///
/// 路径沿用原来 HTTP API 的形式（`/api/...`）作为进程内操作 ID；返回的 JSON
/// 形状与原先 `Json(...)` 的响应一致。`range` 只对项目文件读取有意义。
pub async fn dispatch(
    service: &Arc<StudioService>,
    method: &str,
    path_and_query: &str,
    body: Option<Value>,
    range: Option<&str>,
) -> Result<BridgeOutput, FrameError> {
    let method_owned = method.to_ascii_uppercase();
    let method = method_owned.as_str();
    let (path, query_string) = path_and_query
        .split_once('?')
        .unwrap_or((path_and_query, ""));
    let mut owned: Vec<String> = Vec::new();
    for raw in path.split('/').filter(|part| !part.is_empty()) {
        let decoded = percent_encoding::percent_decode_str(raw)
            .decode_utf8()
            .map_err(|_| FrameError::Validation(format!("路径包含无效的 UTF-8：{raw}")))?;
        owned.push(decoded.into_owned());
    }
    let segs: Vec<&str> = owned.iter().map(String::as_str).collect();

    match (method, segs.as_slice()) {
        // ---- 总览 / 环境 / 设置 / 试听 -------------------------------------------------
        ("GET", ["api", "summary"]) => {
            let q: SummaryQuery = parse_query(query_string)?;
            let stats = service.stats()?;
            let checks = if q.fast {
                None
            } else {
                Some(service.doctor(false).await.checks)
            };
            let config = service.config();
            let accounts = service.list_accounts()?;
            let publications = service.list_publications(None)?;
            ok_json(json!({
                "product": {"name": "FrameFlow", "version": VERSION},
                "workspace": {
                    "name": service.config().workspace_name,
                    "root": service.root(),
                    "remote_publish_allowed": service.config().policy.allow_remote_publish,
                },
                "stats": stats,
                "integrations": checks,
                "providers": {
                    "ai": config.ai.provider,
                    "tts": config.tts.provider,
                    "missing_voice_key": config.tts.provider == TtsProviderKind::OpenAi
                        && frameflow_core::secrets::resolve(&config.tts.api_key_env).is_none(),
                },
                "accounts": accounts,
                "bridge_accounts": service.config().publishers.external.accounts.iter()
                    .map(|bridge| bridge.account_id.clone()).collect::<Vec<_>>(),
                "tikhub": service.tikhub_status()?,
                "knowledge_count": service.list_knowledge(None)?.len(),
                "recent_publications": publications.into_iter().take(6).collect::<Vec<_>>(),
                "generated_at": frameflow_core::util::now_rfc3339(),
            }))
        }
        ("GET", ["api", "doctor"]) => {
            let q: DoctorQuery = parse_query(query_string)?;
            let deep = matches!(q.deep.as_deref(), Some("true" | "1" | "yes"));
            Ok(BridgeOutput::Json(serde_json::to_value(
                service.doctor(deep).await,
            )?))
        }
        ("POST", ["api", "doctor", "fix"]) => {
            let b: DoctorFixBody = parse_body(body)?;
            Ok(BridgeOutput::Json(service.repair_check(b.id.trim()).await?))
        }
        ("GET", ["api", "settings"]) => ok_json(json!(service.settings_view())),
        ("GET", ["api", "channels"]) => ok_json(json!(service.channels_view())),
        ("PUT", ["api", "channels"]) => {
            let request: ChannelsUpdateRequest = parse_body(body)?;
            ok_json(json!(service.update_channels(&request)?))
        }
        ("POST", ["api", "channels", "test"]) => {
            let draft: frameflow_core::config::ChannelConfig = parse_body(body)?;
            ok_json(json!(service.test_channel(&draft).await))
        }
        ("GET", ["api", "capabilities"]) => ok_json(json!(service.capabilities_view())),
        ("PUT", ["api", "capabilities", "image"]) => {
            let patch: ImageModelPatch = parse_body(body)?;
            ok_json(json!(service.update_capability_image(&patch)?))
        }
        ("PUT", ["api", "capabilities", "video"]) => {
            let patch: VideoModelPatch = parse_body(body)?;
            ok_json(json!(service.update_capability_video(&patch)?))
        }
        ("POST", ["api", "capabilities", "image", "test"]) => {
            ok_json(json!(service.test_capability_image().await))
        }
        ("POST", ["api", "capabilities", "video", "test"]) => {
            ok_json(json!(service.test_capability_video().await))
        }
        ("POST", ["api", "capabilities", "image", "generate"]) => {
            let request: GenerateMediaRequest = parse_body(body)?;
            ok_json(json!(service.generate_capability_image(&request).await))
        }
        ("POST", ["api", "capabilities", "video", "generate"]) => {
            let request: GenerateMediaRequest = parse_body(body)?;
            ok_json(json!(service.generate_capability_video(&request).await))
        }
        ("POST", ["api", "capabilities", "strategy", "run"]) => {
            let request: StrategyRunRequest = parse_body(body)?;
            ok_json(json!(service.run_capability_strategy(&request).await))
        }
        ("PUT", ["api", "capabilities", "mcp"]) => {
            let patch: McpToolPatch = parse_body(body)?;
            ok_json(json!(service.upsert_mcp_tool(&patch)?))
        }
        ("DELETE", ["api", "capabilities", "mcp", id]) => {
            ok_json(json!(service.remove_mcp_tool(id)?))
        }
        ("POST", ["api", "capabilities", "mcp", id, "test"]) => {
            ok_json(json!(service.test_mcp_tool(id).await?))
        }
        // Secrets written from the settings page go to the OS credential vault
        // (environment variables still win). Values are write-only: no API
        // response, audit detail or workspace file ever contains them.
        ("PUT", ["api", "secrets", name]) => {
            let name: &str = name;
            let b: SecretBody = parse_body(body)?;
            frameflow_core::secrets::store(name, &b.value)?;
            service.store().audit("secret.stored", "secret", name, json!({"present": true}))?;
            ok_json(json!({"name": name, "present": true}))
        }
        ("DELETE", ["api", "secrets", name]) => {
            let name: &str = name;
            frameflow_core::secrets::remove(name)?;
            let present = frameflow_core::secrets::resolve(name).is_some();
            service.store().audit("secret.removed", "secret", name, json!({"present": present}))?;
            ok_json(json!({"name": name, "present": present}))
        }
        ("POST", ["api", "engine", "install"]) => {
            // Explicit user action: download FFmpeg/FFprobe into the workspace
            // from the upstream LGPL build, verify GitHub's SHA-256 digest,
            // extract, validate and save the paths. Never runs automatically.
            let report = service.install_ffmpeg_engine().await?;
            ok_json(json!({"report": report}))
        }
        ("POST", ["api", "settings", "ai", "test"]) => {
            // Test the unsaved draft AI settings: user-triggered, at most two
            // tiny chat requests, nothing saved, key never echoed.
            let request: AiProbeRequest = parse_body(body)?;
            let result = service.probe_ai_settings(&request).await;
            ok_json(json!(result))
        }
        ("PUT", ["api", "settings"]) => {
            let patch: SettingsPatch = parse_body(body)?;
            if patch.ai.as_ref().is_some_and(|a| a.cli.is_some())
                || patch.tts.as_ref().is_some_and(|t| {
                    t.cli.is_some()
                        || (t.voice.is_some()
                            && t.provider.unwrap_or(service.config().tts.provider)
                                == TtsProviderKind::Cli)
                })
            {
                return Err(FrameError::PermissionDenied(
                    "自定义命令和命令参数请直接在工作区的 config.toml 中设置。".into(),
                ));
            }
            if let Some(video) = &patch.video {
                for (path, name) in [
                    (&video.ffmpeg_path, "ffmpeg"),
                    (&video.ffprobe_path, "ffprobe"),
                ] {
                    if let Some(v) = path.as_deref().map(str::trim).filter(|v| !v.is_empty()) {
                        let p = std::path::Path::new(v);
                        if !p.is_absolute()
                            || v.starts_with("\\\\")
                            || v.starts_with("//")
                            || !p.file_name().and_then(|n| n.to_str()).is_some_and(|s| {
                                s.eq_ignore_ascii_case(&format!(
                                    "{name}{}",
                                    std::env::consts::EXE_SUFFIX
                                ))
                            })
                        {
                            return Err(FrameError::Validation(format!(
                                "请使用本机 {name} 可执行文件的完整路径。"
                            )));
                        }
                    }
                }
            }
            ok_json(json!(service.update_settings(&patch)?))
        }
        ("POST", ["api", "settings", "tts", "preview"]) => {
            let b: TtsPreviewBody = parse_body(body)?;
            if service.config().tts.provider == TtsProviderKind::Jianying {
                if !b.allow_jianying_write {
                    return Err(FrameError::Capability(
                        "剪映配音会创建草稿并导出音频。请点击「让剪映生成并试听」，并确认本次写入及可能消耗的剪映积分。".into(),
                    ));
                }
                return ok_json(json!(
                    service
                        .preview_jianying_tts(
                            b.text.as_deref().unwrap_or(""),
                            b.voice.as_deref(),
                            b.allow_jianying_write,
                        )
                        .await?
                ));
            }
            ok_json(json!(service.preview_tts(b.text.as_deref()).await?))
        }
        ("GET", ["api", "settings", "tts", "preview.wav"]) => {
            let path = service.tts_preview_path();
            if !path.is_file() {
                return Err(FrameError::NotFound(
                    "还没有试听音频，请先点击「试听当前配音」。".into(),
                ));
            }
            let bytes = tokio::fs::read(&path).await?;
            ok_file(FilePayload {
                status: 200,
                content_type: Some("audio/wav"),
                content_range: None,
                accept_ranges: false,
                cache_control: Some("no-store"),
                body: bytes,
            })
        }
        ("GET", ["api", "settings", "tts", "jobs"]) => ok_json(json!(
            service.latest_jianying_voice_job(Some("preview")).await?
        )),
        ("POST", ["api", "settings", "tts", "jobs"]) => {
            let b: TtsPreviewBody = parse_body(body)?;
            ok_json(json!(
                service
                    .start_jianying_preview_job(
                        b.text.as_deref().unwrap_or(""),
                        b.voice.as_deref(),
                        b.allow_jianying_write,
                    )
                    .await?
            ))
        }
        ("GET", ["api", "settings", "tts", "jobs", id]) => {
            let id: &str = id;
            ok_json(json!(service.get_jianying_voice_job(id).await?))
        }
        ("POST", ["api", "settings", "tts", "jobs", id, "advance"]) => {
            let id: &str = id;
            ok_json(json!(service.advance_jianying_voice_job(id).await?))
        }
        ("POST", ["api", "settings", "tts", "jobs", id, "decision"]) => {
            let id: &str = id;
            let b: VoiceDecisionBody = parse_body(body)?;
            ok_json(json!(
                service
                    .decide_jianying_voice_job(id, &b.choice, b.option.as_deref())
                    .await?
            ))
        }
        ("GET", ["api", "projects", id, "jianying-voices"]) => {
            let id: &str = id;
            ok_json(json!(service.list_jianying_production_jobs(id)?))
        }
        ("POST", ["api", "projects", id, "jianying-voices"]) => {
            let id: &str = id;
            let b: ProductionVoiceBody = parse_body(body)?;
            ok_json(json!(
                service
                    .start_jianying_production_job(id, b.scene_index, b.allow_jianying_write)
                    .await?
            ))
        }

        // ---- AI 委托 --------------------------------------------------------------------
        ("GET", ["api", "mandates"]) => {
            // `activity` is transient runtime state: true only while this
            // process is actually running the mandate's worker. A stale
            // checkpoint left by a previous run never claims to be live.
            let mut mandates = Vec::new();
            for mandate in service.list_mandates()? {
                let mut value = serde_json::to_value(&mandate)?;
                // Gates saved before this release may not carry `rejected`.
                // Reconcile from the project's current human review so the
                // mandate list can never say "等你审核成片" for a cut the
                // operator has already rejected.
                if value["gate"]["kind"] == "video" && value["gate"]["rejected"] != true {
                    let already_rejected = value["gate"]["project_id"]
                        .as_str()
                        .and_then(|pid| service.load_project(pid).ok())
                        .is_some_and(|project| {
                            let human = &project.review.human;
                            human.decision == HumanDecision::Rejected
                                && human.subject_hash.is_some()
                                && human.subject_hash == project.review.subject_hash
                        });
                    if already_rejected {
                        value["gate"]["rejected"] = json!(true);
                        if value["gate"]["message"]
                            .as_str()
                            .is_none_or(|message| !message.contains("AI 已停下"))
                        {
                            value["gate"]["message"] = json!(
                                "你已退回修改，AI 已停下，不会自行改稿。请按退回意见编辑脚本并保存，再在项目页点「重新交给托管」重做与预审。"
                            );
                        }
                    }
                }
                if let Some(activity) = service.mandate_activity(&mandate.id) {
                    value["activity"] = serde_json::to_value(activity)?;
                }
                mandates.push(value);
            }
            ok_json(json!({"mandates": mandates}))
        }
        ("POST", ["api", "mandates", "evaluate"]) => ok_json(
            json!({"mandate": service.evaluate_mandate(body.unwrap_or(Value::Null)).await?}),
        ),
        ("POST", ["api", "mandates", id, action]) => {
            let id: &str = id;
            let action: &str = action;
            let body = body.unwrap_or(Value::Null);
            let m = if action == "run" {
                // Accept the run immediately and let the UI watch the
                // transient `activity` field. Long-running planning,
                // production and review must not look like a hung click.
                let current = service
                    .list_mandates()?
                    .into_iter()
                    .find(|item| item.id == id)
                    .ok_or_else(|| FrameError::NotFound("委托不存在。".into()))?;
                if current.status != "active" {
                    return Err(FrameError::Conflict(
                        "委托当前不在执行状态，请刷新查看最新进度。".into(),
                    ));
                }
                if current.gate.is_some() {
                    return Err(FrameError::Conflict(
                        "当前有待处理事项，请先处理后再继续运营。".into(),
                    ));
                }
                if service.mandate_activity(id).is_some() {
                    return Err(FrameError::Conflict(
                        "AI 正在处理这项委托，请等待当前步骤结束。".into(),
                    ));
                }
                current
            } else {
                service.mandate_action(id, action, body)?
            };
            if matches!(action, "confirm" | "resume" | "approve" | "revise" | "run") {
                // Mark as starting before returning, so an immediate poll never
                // sees an accepted task as idle. The worker's guard clears it.
                service.note_mandate_starting(id, &m.current_project);
                let worker = service.clone();
                let id = id.to_string();
                tokio::spawn(async move {
                    if let Err(err) = worker.run_mandate(&id).await {
                        tracing::warn!(code = err.code(), "委托计划未启动");
                    }
                });
            }
            ok_json(json!({"mandate": m}))
        }

        // ---- 项目 / 生产 / 审核 / 发布预审 -----------------------------------------------
        ("GET", ["api", "projects"]) => ok_json(json!({"projects": service.list_projects()?})),
        ("POST", ["api", "projects"]) => {
            let b: CreateProjectBody = parse_body(body)?;
            let size = b.canvas.map(|preset| preset.dimensions());
            let project = service
                .create_with_brief(CreateProjectRequest {
                    topic: b.topic,
                    slug: b.slug,
                    name: b.name,
                    script: None,
                    theme: b.theme,
                    width: size.map(|s| s.0),
                    height: size.map(|s| s.1),
                    fps: None,
                    target_account_ids: b.target_account_ids,
                    direction: b.direction,
                }, b.creative)
                .await?;
            ok_json(json!({"project": project}))
        }
        ("GET", ["api", "trash"]) => {
            let projects = service.list_trash()?;
            let ids: Vec<&str> = projects.iter().map(|p| p.id.as_str()).collect();
            let receipts = service
                .store()
                .list_publications(None)?
                .into_iter()
                .filter(|p| ids.contains(&p.project_id.as_str()))
                .collect::<Vec<_>>();
            ok_json(json!({"projects": projects, "publications": receipts}))
        }
        ("POST", ["api", "trash", id, "restore"]) => {
            let id: &str = id;
            service.restore_project(id)?;
            ok_json(json!({"restored": true, "id": id}))
        }
        ("DELETE", ["api", "trash", id]) => {
            let id: &str = id;
            service.purge_project(id)?;
            ok_json(json!({"purged": true, "id": id}))
        }
        ("POST", ["api", "sample"]) => {
            let b: SampleBody = parse_body(body)?;
            let project = service
                .create_sample_project(b.slug.as_deref(), b.account_id.as_deref())
                .await?;
            ok_json(json!({"project": project}))
        }
        ("GET", ["api", "projects", id]) => {
            let id: &str = id;
            let project = service.load_project(id)?;
            let publications = service.list_publications(Some(id))?;
            let workflow = service.content_workflow(ContentKind::Video, id)?;
            let policy = service.config().policy;
            ok_json(json!({
                "project": project,
                "publications": publications,
                // 统一五步流程与小步骤：工作台直接用它画流程条和 3.1–3.6 子步骤。
                "workflow": workflow,
                "layout": frameflow_core::layout::assess(&project),
                "revision": project.content_revision()?,
                "policy": {
                    "min_tags": policy.min_tags,
                    "max_tags": policy.max_tags,
                    "max_title_chars": policy.max_title_chars,
                },
            }))
        }
        ("POST", ["api", "projects", id, "trash"]) => {
            let id: &str = id;
            service.trash_project(id)?;
            ok_json(json!({"trashed": true, "id": id}))
        }
        ("PUT", ["api", "projects", id, "script"]) => {
            let id: &str = id;
            let b: StoryboardEdit = parse_body(body)?;
            let project =
                service.edit_storyboard(id, b.script, Some((&b.revision, b.bgm_asset_id)))?;
            ok_json(json!({"project": project, "revision": project.content_revision()?}))
        }
        ("POST", ["api", "projects", id, "generate"]) => {
            let id: &str = id;
            let project = service.generate_script(id).await?;
            ok_json(json!({"project": project}))
        }
        ("POST", ["api", "projects", id, "rewrite"]) => {
            let id: &str = id;
            let b: RewriteBody = parse_body(body)?;
            let project = service
                .rewrite_rejected_script(id, b.revision.as_deref(), b.note.as_deref())
                .await?;
            ok_json(json!({"project": project, "revision": project.content_revision()?}))
        }
        ("POST", ["api", "projects", id, "produce"]) => {
            let id: &str = id;
            let b: ProduceBody = parse_body(body)?;
            let report = service.produce_project(id, b.force).await?;
            ok_json(json!({"report": report}))
        }
        ("POST", ["api", "projects", id, "scenes", scene_id, "visual", "generate"]) => {
            let id: &str = id;
            let scene_id: &str = scene_id;
            let request: SceneGenerateRequest = parse_body(body)?;
            let job = service.start_scene_generation(id, scene_id, &request).await?;
            ok_json(json!({"job": job}))
        }
        ("POST", ["api", "projects", id, "repair"]) => {
            #[derive(Deserialize, Default)] struct RepairBody { #[serde(default)] actions: Option<Vec<String>> }
            let b: RepairBody = parse_body(body)?;
            ok_json(json!({"plan": service.repair_project(id, b.actions).await?}))
        }
        ("POST", ["api", "projects", id, "review", "ai"]) => {
            let id: &str = id;
            let project = service.run_ai_review(id).await?;
            ok_json(json!({"project": project}))
        }
        ("POST", ["api", "projects", id, "review", "human"]) => {
            let id: &str = id;
            let b: HumanReviewBody = parse_body(body)?;
            let decision = match b.decision.as_str() {
                "approved" => HumanDecision::Approved,
                "rejected" => HumanDecision::Rejected,
                other => {
                    return Err(FrameError::Validation(format!(
                        "未知人工审核决定 `{other}`，可用：approved、rejected。"
                    )))
                }
            };
            let project = service.review_at_revision(
                id,
                decision,
                b.reviewer.as_deref(),
                b.note.as_deref(),
                b.revision.as_deref(),
            )?;
            ok_json(json!({"project": project}))
        }
        ("GET", ["api", "projects", id, "team"]) => {
            let id: &str = id;
            ok_json(service.project_team(id)?)
        }
        ("POST", ["api", "projects", id, "team", "advance"]) => {
            let id: &str = id;
            let action: TeamAction = parse_body(body)?;
            ok_json(
                service
                    .advance_team_checked(id, Some((&action.revision, &action.step)))
                    .await?,
            )
        }
        // ---- 智能体团队 / 声明式编排（OCCA 风格） ----------------------------------------
        ("GET", ["api", "teams"]) => ok_json(service.agent_teams_view()?),
        ("POST", ["api", "teams"]) => {
            let team = service.save_agent_team(body.unwrap_or(Value::Null))?;
            ok_json(json!({"team": team, "teams": service.agent_teams_view()?["teams"]}))
        }
        ("DELETE", ["api", "teams", id]) => {
            let id: &str = id;
            service.delete_agent_team(id)?;
            ok_json(json!({"deleted": id, "teams": service.agent_teams_view()?["teams"]}))
        }
        ("GET", ["api", "agents", "overview"]) => ok_json(service.agents_overview()?),
        ("POST", ["api", "projects", id, "team", "bind"]) => {
            let id: &str = id;
            let action: TeamBindBody = parse_body(body)?;
            ok_json(service.bind_project_team(id, &action.team_id)?)
        }
        ("POST", ["api", "projects", id, "team", "orchestrate"]) => {
            let id: &str = id;
            let action: TeamOrchestrateBody = parse_body(body)?;
            let mode = action.mode.as_deref().unwrap_or("auto");
            let run = service.prepare_team_run(id, mode, action.revision.as_deref())?;
            // Return immediately; the UI watches the transient `activity` and
            // the persisted run steps instead of blocking on provider I/O.
            let worker = service.clone();
            let project_id = id.to_string();
            let run_id = run.id.clone();
            let run_mode = mode.to_string();
            tokio::spawn(async move {
                if let Err(err) = worker.execute_team_run(&project_id, &run_id, &run_mode).await {
                    tracing::warn!(code = err.code(), "智能体编排未完成");
                }
            });
            ok_json(json!({"run": run, "activity": service.team_activity(id)}))
        }
        ("POST", ["api", "projects", id, "team", "cancel"]) => {
            let id: &str = id;
            ok_json(json!({"activity": service.cancel_team_run(id)?}))
        }
        ("GET", ["api", "projects", id, "files", kind]) => {
            let id: &str = id;
            let kind: &str = kind;
            project_file(service, id, kind, range).await
        }
        ("POST", ["api", "projects", id, "publish", "preview"]) => {
            let id: &str = id;
            let b: PreviewBody = parse_body(body)?;
            let visibility = parse_visibility(b.visibility.as_deref().unwrap_or("public"))?;
            let publications = service.prepare_project_publications(id, visibility).await?;
            ok_json(json!({
                "publications": publications,
                "requires_confirmation": true,
                "note": "已为每个归属抖音账号冻结一条发布预审，尚未上传。真实执行需要逐条确认，并受 remote publish 策略控制。",
            }))
        }
        ("GET", ["api", "publications"]) => {
            let q: PublicationQuery = parse_query(query_string)?;
            let publications = service.list_publications(q.project.as_deref())?;
            ok_json(json!({"publications": publications}))
        }
        ("POST", ["api", "publications", id, "execute"]) => {
            let id: &str = id;
            let b: ExecuteBody = parse_body(body)?;
            // The desktop confirmation dialog is the operator's explicit
            // confirmation (the old CLI `--confirm`). Only the MCP handler
            // enforces `policy.allow_remote_publish`; there is no HTTP surface
            // left to protect.
            let publication = service
                .execute_publication(id, b.confirmed, b.dry_run)
                .await?;
            ok_json(json!({"publication": publication}))
        }

        // ---- 素材 ------------------------------------------------------------------------
        ("GET", ["api", "assets"]) => {
            let q: AssetQuery = parse_query(query_string)?;
            let kind = match q.kind.as_deref() {
                None | Some("") => None,
                Some(value) => Some(parse_asset_kind(value)?),
            };
            let filter = AssetFilter {
                kind,
                tag: q.tag,
                query: q.q,
                project_id: q.project.clone().filter(|value| !value.trim().is_empty()),
            };
            let assets = service.list_assets(&filter)?;
            ok_json(json!({"assets": assets, "project": q.project}))
        }
        ("GET", ["api", "generation-jobs"]) => {
            let q: GenerationJobsQuery = parse_query(query_string)?;
            let project = q.project.as_deref().map(str::trim).filter(|value| !value.is_empty());
            let active = matches!(q.active.as_deref(), Some("true" | "1" | "yes"));
            let jobs = service.store().list_generation_jobs(project, active)?;
            ok_json(json!({"jobs": jobs}))
        }
        ("GET", ["api", "generation-jobs", id]) => {
            let id: &str = id;
            let job = service
                .store()
                .get_generation_job(id)?
                .ok_or_else(|| FrameError::NotFound(format!("生成任务 `{id}` 不存在。")))?;
            ok_json(json!({"job": job}))
        }
        ("POST", ["api", "generation-jobs", id, "resume"]) => {
            let id: &str = id;
            let job = service.resume_generation_job(id).await?;
            ok_json(json!({"job": job}))
        }
        ("POST", ["api", "generation-jobs", id, "cancel"]) => {
            let id: &str = id;
            let job = service.cancel_generation_job(id).await?;
            ok_json(json!({"job": job}))
        }
        ("POST", ["api", "assets"]) => {
            let request: IngestAssetRequest = parse_body(body)?;
            let result = service.ingest_asset(request)?;
            ok_json(json!({"asset": result.asset, "deduplicated": result.deduplicated}))
        }
        ("GET", ["api", "assets", id, "thumbnail"]) => {
            let id: &str = id;
            let worker = service.clone();
            let id = id.to_string();
            let png = tokio::task::spawn_blocking(move || worker.asset_thumbnail(&id))
                .await
                .map_err(|_| FrameError::External("缩略图生成失败。".into()))??;
            ok_file(FilePayload {
                status: 200,
                content_type: Some("image/png"),
                content_range: None,
                accept_ranges: false,
                cache_control: Some("private, max-age=600"),
                body: png,
            })
        }
        ("GET", ["api", "assets", id, "media"]) => asset_media(service, id, range).await,
        ("DELETE", ["api", "assets", id]) => {
            let id: &str = id;
            service.remove_asset(id)?;
            ok_json(json!({"removed": true, "id": id}))
        }
        ("PUT", ["api", "assets", id, "scope"]) => {
            let id: &str = id;
            let request: UpdateAssetScopeRequest = parse_body(body)?;
            let asset = service.update_asset_scope(id, &request)?;
            ok_json(json!({"asset": asset}))
        }

        // ---- 知识库 ----------------------------------------------------------------------
        ("GET", ["api", "knowledge"]) => {
            let q: KnowledgeQuery = parse_query(query_string)?;
            let project_id = q.project.filter(|value| !value.trim().is_empty());
            let entries = service.list_knowledge(project_id.as_deref())?;
            ok_json(json!({"entries": entries, "project": project_id}))
        }
        ("POST", ["api", "knowledge"]) => {
            let request: KnowledgeWriteRequest = parse_body(body)?;
            let entry = service.create_knowledge(&request)?;
            ok_json(json!({"entry": entry}))
        }
        ("POST", ["api", "knowledge", "search"]) => {
            let request: KnowledgeSearchRequest = parse_body(body)?;
            let result = service.search_knowledge(&request)?;
            ok_json(json!(result))
        }
        ("GET", ["api", "knowledge", id]) => {
            let id: &str = id;
            ok_json(json!({"entry": service.get_knowledge(id)?}))
        }
        ("PUT", ["api", "knowledge", id]) => {
            let id: &str = id;
            let request: KnowledgeWriteRequest = parse_body(body)?;
            let entry = service.update_knowledge(id, &request)?;
            ok_json(json!({"entry": entry}))
        }
        ("DELETE", ["api", "knowledge", id]) => {
            let id: &str = id;
            service.delete_knowledge(id)?;
            ok_json(json!({"removed": true, "id": id}))
        }

        // ---- 抖音账号与登录 ---------------------------------------------------------------
        ("GET", ["api", "accounts"]) => ok_json(json!({"accounts": service.list_accounts()?})),
        ("POST", ["api", "accounts"]) => {
            let b: AddAccountBody = parse_body(body)?;
            let account = service.add_account(AddAccountRequest {
                display_name: b.display_name,
                external_id: b.external_id,
                account_id: b.account_id,
            })?;
            ok_json(json!({"account": account}))
        }
        ("POST", ["api", "accounts", "douyin", "refresh"]) => {
            let account = service.refresh_douyin_account().await?;
            ok_json(json!({"account": account}))
        }
        ("POST", ["api", "accounts", "douyin", "login", "begin"]) => {
            ok_json(json!({"login": service.douyin_login_begin().await?}))
        }
        ("POST", ["api", "accounts", "douyin", "login", "complete"]) => {
            ok_json(json!({"login": service.douyin_login_complete().await?}))
        }
        ("POST", ["api", "accounts", "douyin", "login", "start"]) => {
            let b: LoginControl = parse_body(body)?;
            let login = if b.force {
                if !b.confirmed {
                    return Err(FrameError::Validation(
                        "切换当前官方登录账号前需要明确确认。".into(),
                    ));
                }
                service.begin_douyin_login(true).await?
            } else {
                service.begin_douyin_login(false).await?
            };
            ok_json(json!({"login": login}))
        }
        ("POST", ["api", "accounts", "douyin", "login", "poll"]) => {
            ok_json(json!({"poll": service.poll_douyin_login().await?}))
        }
        ("POST", ["api", "accounts", "douyin", "login", "finish"]) => {
            ok_json(json!(service.finish_douyin_login().await?))
        }
        ("POST", ["api", "accounts", "douyin", "login", "force"]) => {
            let b: LoginControl = parse_body(body)?;
            if !b.confirmed {
                return Err(FrameError::Validation(
                    "切换当前官方登录账号前需要明确确认。".into(),
                ));
            }
            ok_json(json!({"login": service.begin_douyin_login(true).await?}))
        }
        ("POST", ["api", "accounts", "douyin", "login", "link"]) => {
            let b: LoginLink = parse_body(body)?;
            if !b.confirmed {
                return Err(FrameError::Validation(
                    "关联到已有账号前需要确认它们属于同一个抖音号。".into(),
                ));
            }
            ok_json(json!(
                service.link_official_account(b.account_id.trim()).await?
            ))
        }
        ("POST", ["api", "accounts", id, "profile"]) => {
            let id: &str = id;
            let b: LocalProfile = parse_body(body)?;
            service.edit_account_profile_with_editorial(
                id,
                &b.category,
                b.tags,
                &b.local_avatar,
                b.editorial,
            )?;
            ok_json(json!({"saved": true}))
        }
        ("DELETE", ["api", "accounts", id]) => {
            let id: &str = id;
            service.remove_account(id)?;
            ok_json(json!({"removed": true, "id": id}))
        }

        // ---- 自己的抖音数据 ---------------------------------------------------------------
        ("GET", ["api", "douyin", "own"]) => ok_json(json!(service.own_data()?)),
        ("DELETE", ["api", "douyin", "own"]) => {
            ok_json(json!({"removed": service.clear_own_data()?}))
        }
        ("POST", ["api", "douyin", "own", "refresh"]) => {
            let b: OwnDataQuery = parse_body(body)?;
            let kind = b.kind.as_deref().unwrap_or("works");
            ok_json(json!(
                service
                    .refresh_own_data(kind, b.count.unwrap_or(20))
                    .await?
            ))
        }

        ("POST", ["api", "interest-cards", "creator"]) => {
            ok_json(service.card_creator(parse_body(body)?).await?)
        }
        // ---- 兴趣卡（独立互动内容体裁，官方 interest-card-cli） ---------------------------
        ("GET", ["api", "interest-cards"]) => {
            let q: InterestCardListQuery = parse_query(query_string)?;
            ok_json(json!(
                service
                    .interest_card_list(q.keyword.as_deref(), q.page, q.page_size)
                    .await?
            ))
        }
        ("GET", ["api", "interest-cards", "status"]) => {
            ok_json(json!(service.interest_card_status().await))
        }
        ("GET", ["api", "interest-cards", "whoami"]) => {
            ok_json(json!(service.interest_card_whoami().await?))
        }
        ("GET", ["api", "interest-cards", "local"]) => {
            ok_json(json!({"projects": service.interest_card_local()?}))
        }
        ("POST", ["api", "interest-cards", "install"]) => {
            ok_json(json!(service.interest_card_install().await?))
        }
        ("POST", ["api", "interest-cards", "login"]) => {
            ok_json(json!(service.interest_card_login_begin().await?))
        }
        ("POST", ["api", "interest-cards", "actions"]) => {
            let request: InterestCardActionRequest = parse_body(body)?;
            ok_json(service.interest_card_action(request).await?)
        }

        // ---- 统一内容项目（视频 / 兴趣卡 / 未来图文）：一致的五步流程 -------------------------
        ("GET", ["api", "content", "kinds"]) => ok_json(json!({"kinds": service.content_kinds()?})),
        ("GET", ["api", "content", "projects"]) => {
            let q: ContentQuery = parse_query(query_string)?;
            let kind = parse_content_kind(q.kind.as_deref())?;
            ok_json(json!(service.content_projects(kind)?))
        }
        ("GET", ["api", "content", "projects", kind, id]) => {
            let kind = parse_content_kind(Some(kind))?
                .ok_or_else(|| FrameError::Validation("内容类型不能为空。".into()))?;
            if kind == frameflow_core::content::ContentKind::ImageText {
                return ok_json(service.image_text_project(id)?);
            }
            ok_json(json!(service.content_workflow(kind, id)?))
        }
        ("POST", ["api", "content", "actions"]) => {
            let body: ContentActionBody = parse_body(body)?;
            let kind = parse_content_kind(Some(&body.kind))?
                .ok_or_else(|| FrameError::Validation("内容类型不能为空。".into()))?;
            let result = service
                .content_action(kind, body.project_id.as_deref(), &body.action, body.input)
                .await?;
            ok_json(json!({
                "kind": kind,
                "project_id": body.project_id,
                "action": body.action,
                "result": result,
            }))
        }

        // ---- TikHub 外部对标 -------------------------------------------------------------
        ("GET", ["api", "tikhub", "status"]) => {
            ok_json(json!({"tikhub": service.tikhub_status()?}))
        }
        ("POST", ["api", "tikhub", "query"]) => {
            let request: TikhubQueryRequest = parse_body(body)?;
            let result = service.external_lookup(request).await?;
            ok_json(json!(result))
        }
        ("GET", ["api", "tikhub", "cache"]) => {
            let q: TikhubCacheQuery = parse_query(query_string)?;
            let limit = q.limit.unwrap_or(50).clamp(1, 500);
            let entries = service.tikhub_cache_entries(limit)?;
            let status = service.tikhub_status()?;
            ok_json(json!({"entries": entries, "total": status.cache_entries}))
        }
        ("DELETE", ["api", "tikhub", "cache"]) => {
            let removed = service.tikhub_clear_cache()?;
            ok_json(json!({"removed": removed, "total": 0}))
        }
        ("POST", ["api", "research", "trends"]) => {
            let request: ResearchTrendRequest = parse_body(body)?;
            ok_json(json!(service.research_trends(&request).await?))
        }

        _ => Err(FrameError::NotFound(format!("未知操作 {method} {path}"))),
    }
}

/// Validate a project artifact and return its on-disk path plus MIME type.
/// Shared by the `ff://` reader and the desktop "open with system default"
/// command; callers must not skip the artifact-existence checks.
pub fn project_file_path(
    service: &StudioService,
    id: &str,
    kind: &str,
) -> Result<(std::path::PathBuf, &'static str), FrameError> {
    let project = service.load_project(id)?;
    let valid = match kind {
        "recut" | "fast_cut" | "spoken_fast" => project.artifacts.video.is_some() && project.qa.as_ref().and_then(|q|q.inspected_sha256.as_ref()).is_some_and(|h|h.len()==64 && h.bytes().all(|b|b.is_ascii_hexdigit())),
        "cover" => project.artifacts.cover.is_some(),
        "video" => project.artifacts.video.is_some(),
        "subtitles" => project.artifacts.subtitles.is_some(),
        "package-metadata" => project.artifacts.package.is_some(),
        _ => false,
    };
    if !valid {
        return Err(FrameError::NotFound(
            "当前版本还没有此文件，请完成制作后再查看。".into(),
        ));
    }
    let directory = service.project_directory(id)?;
    let (path, content_type) = match kind {
        "recut" | "fast_cut" | "spoken_fast" => {
            let hash=project.qa.as_ref().unwrap().inspected_sha256.as_deref().unwrap();
            (directory.join("renders").join(format!("{kind}-{hash}.mp4")),"video/mp4")
        },
        "video" => (directory.join("renders").join("video.mp4"), "video/mp4"),
        "cover" => (directory.join("cover.png"), "image/png"),
        "subtitles" => (directory.join("subtitles.srt"), "text/plain; charset=utf-8"),
        "package-metadata" => (
            directory.join("package").join("metadata.json"),
            "application/json",
        ),
        _ => {
            return Err(FrameError::NotFound(format!("未知的文件类型 `{kind}`。")));
        }
    };
    if !path.is_file() {
        return Err(FrameError::NotFound(format!(
            "项目 `{id}` 还没有生成该文件。"
        )));
    }
    Ok((path, content_type))
}

async fn project_file(
    service: &Arc<StudioService>,
    id: &str,
    kind: &str,
    range: Option<&str>,
) -> Result<BridgeOutput, FrameError> {
    let (path, content_type) = project_file_path(service, id, kind)?;
    if let Some(range) = range {
        use tokio::io::{AsyncReadExt, AsyncSeekExt};
        let mut file = tokio::fs::File::open(&path).await?;
        let len = file.metadata().await?.len();
        let Some((start, end)) = byte_range(range, len) else {
            return ok_file(FilePayload {
                status: 416,
                content_type: None,
                content_range: Some(format!("bytes */{len}")),
                accept_ranges: false,
                cache_control: None,
                body: Vec::new(),
            });
        };
        file.seek(std::io::SeekFrom::Start(start)).await?;
        let mut bytes = Vec::new();
        file.take(end - start + 1).read_to_end(&mut bytes).await?;
        return ok_file(FilePayload {
            status: 206,
            content_type: Some(content_type),
            content_range: Some(format!("bytes {start}-{end}/{len}")),
            accept_ranges: true,
            cache_control: Some("no-store"),
            body: bytes,
        });
    }
    let bytes = tokio::fs::read(&path).await?;
    ok_file(FilePayload {
        status: 200,
        content_type: Some(content_type),
        content_range: None,
        accept_ranges: true,
        cache_control: Some("no-store"),
        body: bytes,
    })
}

/// Serve a workspace asset (generated stills, uploaded photos, clips) for the
/// desktop's `ff://` preview with byte-range support for video scrubbing.
async fn asset_media(
    service: &Arc<StudioService>,
    id: &str,
    range: Option<&str>,
) -> Result<BridgeOutput, FrameError> {
    let (path, content_type) = service.asset_media_path(id)?;
    if let Some(range) = range {
        use tokio::io::{AsyncReadExt, AsyncSeekExt};
        let mut file = tokio::fs::File::open(&path).await?;
        let len = file.metadata().await?.len();
        let Some((start, end)) = byte_range(range, len) else {
            return ok_file(FilePayload {
                status: 416, content_type: None, content_range: Some(format!("bytes */{len}")),
                accept_ranges: false, cache_control: None, body: Vec::new(),
            });
        };
        file.seek(std::io::SeekFrom::Start(start)).await?;
        let mut bytes = Vec::new();
        file.take(end - start + 1).read_to_end(&mut bytes).await?;
        return ok_file(FilePayload {
            status: 206, content_type: Some(content_type), content_range: Some(format!("bytes {start}-{end}/{len}")),
            accept_ranges: true, cache_control: Some("no-store"), body: bytes,
        });
    }
    let bytes = tokio::fs::read(&path).await?;
    ok_file(FilePayload {
        status: 200, content_type: Some(content_type), content_range: None, accept_ranges: true,
        cache_control: Some("no-store"), body: bytes,
    })
}

#[test]
fn video_seek_ranges() {
    assert_eq!(byte_range("bytes=8-", 12), Some((8, 11)));
    assert_eq!(byte_range("bytes=-4", 12), Some((8, 11)));
    assert_eq!(byte_range("bytes=2-3", 12), Some((2, 3)));
    assert_eq!(byte_range("bytes=12-", 12), None);
    assert_eq!(byte_range("bytes=-0", 12), None);
}

#[test]
fn local_card_creator_is_independent_of_platform_actions() {
    let workspace = tempfile_dir();
    let service = Arc::new(StudioService::open(&workspace).unwrap());
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let call = |body| {
        runtime.block_on(dispatch(
            &service,
            "POST",
            "/api/interest-cards/creator",
            Some(body),
            None,
        ))
    };
    let BridgeOutput::Json(data) = call(json!({
        "action": "generate", "kind": "quiz", "topic": "摄影"
    }))
    .unwrap() else {
        panic!("expected card JSON")
    };
    assert_eq!(data["source"], "offline");
    let BridgeOutput::Json(preview) =
        call(json!({"action":"preview","card":data["card"]})).unwrap()
    else {
        panic!("expected HTML preview")
    };
    assert!(preview["html"].as_str().unwrap().contains("<!doctype html>"));
    assert!(call(json!({"action":"submit","confirmed":true})).is_err());
}

#[test]
fn interest_card_routes_exist_and_reject_bad_payloads() {
    // 不需要真实 CLI：未配置 CLI 时 status 路由仍应返回可解析的状态，说明路由已接线。
    let workspace = tempfile_dir();
    let service = Arc::new(StudioService::open(&workspace).unwrap());
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let status = runtime
        .block_on(dispatch(
            &service,
            "GET",
            "/api/interest-cards/status",
            None,
            None,
        ))
        .unwrap();
    let BridgeOutput::Json(status) = status else {
        panic!("expected JSON")
    };
    assert_eq!(status["enabled"], true);
    assert!(status.get("cli_available").is_some());
    let ok = runtime
        .block_on(dispatch(
            &service,
            "POST",
            "/api/interest-cards/actions",
            Some(json!({"action": "status"})),
            None,
        ))
        .unwrap();
    let BridgeOutput::Json(payload) = ok else {
        panic!("expected JSON")
    };
    assert_eq!(payload["action"], "status");
    let denied = runtime
        .block_on(dispatch(
            &service,
            "POST",
            "/api/interest-cards/actions",
            Some(json!({"action": "create"})),
            None,
        ))
        .unwrap_err();
    assert!(
        matches!(denied, FrameError::PermissionDenied(_)),
        "{denied}"
    );
    let missing = runtime
        .block_on(dispatch(
            &service,
            "POST",
            "/api/interest-cards/actions",
            Some(json!({"action": "pull"})),
            None,
        ))
        .unwrap_err();
    assert!(matches!(missing, FrameError::Validation(_)), "{missing}");
    let bad = runtime
        .block_on(dispatch(
            &service,
            "POST",
            "/api/interest-cards/actions",
            Some(json!({"action": "does-not-exist"})),
            None,
        ))
        .unwrap_err();
    assert!(matches!(bad, FrameError::Validation(_)), "{bad}");
}

#[test]
fn content_routes_expose_the_same_five_stage_pipeline_for_every_kind() {
    let workspace = tempfile_dir();
    let service = Arc::new(StudioService::open(&workspace).unwrap());
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let list = runtime
        .block_on(dispatch(
            &service,
            "GET",
            "/api/content/projects",
            None,
            None,
        ))
        .unwrap();
    let BridgeOutput::Json(list) = list else {
        panic!("expected JSON")
    };
    let kinds = list["kinds"].as_array().unwrap();
    assert_eq!(kinds.len(), 3);
    assert_eq!(kinds[0]["kind"], "video");
    assert_eq!(kinds[1]["kind"], "interest_card");
    assert_eq!(kinds[2]["kind"], "image_text");
    for kind in kinds {
        let stages = kind["stages"].as_array().unwrap();
        assert_eq!(stages.len(), 5);
        assert_eq!(
            stages
                .iter()
                .map(|stage| stage["label"].as_str().unwrap())
                .collect::<Vec<_>>(),
            ["热点分析与素材收集", "选题", "制作", "审核", "发布"]
        );
    }
    assert!(list["projects"].as_array().unwrap().is_empty());

    let filtered = runtime
        .block_on(dispatch(
            &service,
            "GET",
            "/api/content/projects?kind=interest_card",
            None,
            None,
        ))
        .unwrap();
    let BridgeOutput::Json(filtered) = filtered else {
        panic!("expected JSON")
    };
    assert_eq!(filtered["kinds"].as_array().unwrap().len(), 3);
    assert!(filtered["projects"].as_array().unwrap().is_empty());

    let bad_kind = runtime
        .block_on(dispatch(
            &service,
            "GET",
            "/api/content/projects?kind=unknown",
            None,
            None,
        ))
        .unwrap_err();
    assert!(matches!(bad_kind, FrameError::Validation(_)), "{bad_kind}");

    let missing = runtime
        .block_on(dispatch(
            &service,
            "GET",
            "/api/content/projects/interest_card/missing",
            None,
            None,
        ))
        .unwrap_err();
    assert!(matches!(missing, FrameError::NotFound(_)), "{missing}");

    let bad_action = runtime
        .block_on(dispatch(
            &service,
            "POST",
            "/api/content/actions",
            Some(json!({"kind": "not_a_kind", "action": "generate_script"})),
            None,
        ))
        .unwrap_err();
    assert!(
        matches!(bad_action, FrameError::Validation(_)),
        "{bad_action}"
    );

    let denied = runtime
        .block_on(dispatch(
            &service,
            "POST",
            "/api/content/actions",
            Some(json!({"kind": "interest_card", "action": "create", "input": {"name": "新卡"}})),
            None,
        ))
        .unwrap_err();
    assert!(
        matches!(denied, FrameError::PermissionDenied(_)),
        "{denied}"
    );

    // 视频工作台读取项目详情时一并拿到五步流程与小步骤（3.1 台本制作 … 3.6 成片）。
    let created = runtime
        .block_on(dispatch(
            &service,
            "POST",
            "/api/projects",
            Some(json!({
                "topic": "桥接小步骤测试",
                "slug": "bridge-substeps",
                "target_account_ids": []
            })),
            None,
        ))
        .unwrap();
    let BridgeOutput::Json(created) = created else {
        panic!("expected JSON")
    };
    assert_eq!(created["project"]["id"], "bridge-substeps");
    let detail = runtime
        .block_on(dispatch(
            &service,
            "GET",
            "/api/projects/bridge-substeps",
            None,
            None,
        ))
        .unwrap();
    let BridgeOutput::Json(detail) = detail else {
        panic!("expected JSON")
    };
    let production = detail["workflow"]["stages"][2]["substeps"]
        .as_array()
        .unwrap();
    assert_eq!(production.len(), 6);
    assert_eq!(production[0]["code"], "3.1");
    assert_eq!(production[0]["label"], "台本制作");
    assert_eq!(production[5]["code"], "3.6");
    assert_eq!(production[5]["label"], "成片");
    assert_eq!(
        detail["workflow"]["project"]["current_substep"],
        "3.1 台本制作"
    );
    let _ = std::fs::remove_dir_all(&workspace);
}

#[cfg(test)]
fn tempfile_dir() -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("frameflow-bridge-ic-{}", uuid_like()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[cfg(test)]
fn uuid_like() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    format!("{}-{}", std::process::id(), nanos)
}

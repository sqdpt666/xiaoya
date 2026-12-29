use frameflow_app::{
    CreateProjectRequest, GenerateMediaRequest, IngestAssetRequest, InterestCardActionRequest,
    KnowledgeSearchRequest, KnowledgeWriteRequest, ResearchTrendRequest, StudioService,
    TikhubQueryRequest, UpdateAssetScopeRequest,
};
use frameflow_core::content::ContentKind;
use frameflow_core::error::{FrameError, Result};
use frameflow_core::models::{AssetFilter, AssetKind, AssetScope, Visibility};
use frameflow_core::VERSION;
use serde_json::{json, Value};
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

/// MCP server over stdin/stdout using newline-delimited JSON-RPC 2.0.
/// Nothing except protocol messages is ever written to stdout.
pub async fn serve_mcp(service: Arc<StudioService>) -> Result<()> {
    let stdin = tokio::io::stdin();
    let mut lines = BufReader::new(stdin).lines();
    let stdout = tokio::io::stdout();
    let mut out = tokio::io::BufWriter::new(stdout);
    loop {
        let Some(line) = lines.next_line().await? else {
            break;
        };
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let response = if trimmed.len() > 2 * 1024 * 1024 {
            Some(error_response(Value::Null, -32600, "请求超过 2 MiB 限制。"))
        } else {
            handle_line(&service, trimmed).await
        };
        if let Some(response) = response {
            let text = serde_json::to_string(&response)?;
            out.write_all(text.as_bytes()).await?;
            out.write_all(b"\n").await?;
            out.flush().await?;
        }
    }
    Ok(())
}

fn error_response(id: Value, code: i64, message: impl Into<String>) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": {"code": code, "message": message.into()}
    })
}

async fn handle_line(service: &Arc<StudioService>, line: &str) -> Option<Value> {
    let request: Value = match serde_json::from_str(line) {
        Ok(value) => value,
        Err(err) => {
            return Some(error_response(
                Value::Null,
                -32700,
                format!("Parse error: {err}"),
            ))
        }
    };
    let Some(id) = request.get("id").cloned() else {
        // Notifications (including notifications/initialized) never get a reply.
        return None;
    };
    let method = request.get("method").and_then(Value::as_str).unwrap_or("");
    let result: std::result::Result<Value, (i64, String)> = match method {
        "initialize" => Ok(initialize_result(&request)),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({"tools": tool_definitions()})),
        "tools/call" => {
            let name = request
                .pointer("/params/name")
                .and_then(Value::as_str)
                .unwrap_or("");
            let arguments = request
                .pointer("/params/arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            match call_tool(service, name, arguments).await {
                Ok(value) => Ok(tool_ok(value)),
                Err(err) => Ok(tool_error(&err)),
            }
        }
        _ => Err((-32601, format!("Method not found: {method}"))),
    };
    Some(match result {
        Ok(value) => json!({"jsonrpc": "2.0", "id": id, "result": value}),
        Err((code, message)) => error_response(id, code, message),
    })
}

fn initialize_result(request: &Value) -> Value {
    const SUPPORTED: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
    let requested = request
        .pointer("/params/protocolVersion")
        .and_then(Value::as_str)
        .unwrap_or("2025-06-18");
    let version = if SUPPORTED.contains(&requested) {
        requested
    } else {
        "2025-06-18"
    };
    json!({
        "protocolVersion": version,
        "capabilities": {"tools": {"listChanged": false}},
        "serverInfo": {"name": "frameflow", "version": VERSION},
        "instructions": "FrameFlow（帧序）是本地优先的短视频生产工作站。主流程固定为：创建项目 → 制作 → 审核（AI+人工）→ 发布。创建项目必须通过 target_account_ids 选择一个或多个归属抖音账号。可用 frameflow_create_video(produce=true) 一步创建并制作，或分步调用。制作会自动生成脚本、配音、画面、QA、交付包与 AI 预审；人工审核必须在桌面应用中由操作者完成，MCP 不提供人工通过工具。未取得人工审核通过时 preview 与 execute 都会被拒绝。发布先 preview（按每个归属账号返回 publication），再在策略允许且明确确认后 execute。自己的近期作品和收藏用 frameflow_douyin_own_data 读取本机官方 CLI；refresh=false 不发网络请求。frameflow_tikhub_lookup 仅用于可选的外部账号或作品对标，通过 TikHub Douyin App V3 查询作品/用户/主页作品/评论；需用户自己的 Key，请求优先读本地缓存，仅在缓存缺失/过期或 refresh=true 时调用付费接口，未配置 Key 时即使有旧缓存也拒绝查询。"
    })
}

fn tool_ok(value: Value) -> Value {
    let value = if value.is_object() {
        value
    } else {
        json!({"result": value})
    };
    let text = serde_json::to_string_pretty(&value).unwrap_or_else(|_| "{}".into());
    json!({
        "content": [{"type": "text", "text": text}],
        "structuredContent": value,
        "isError": false
    })
}

fn tool_error(err: &FrameError) -> Value {
    json!({
        "content": [{"type": "text", "text": format!("[{}] {err}", err.code())}],
        "isError": true
    })
}

fn required_string(args: &Value, key: &str) -> Result<String> {
    args.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .ok_or_else(|| FrameError::Validation(format!("缺少必填字符串参数 `{key}`。")))
}

fn optional_string(args: &Value, key: &str) -> Result<Option<String>> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(value)) => Ok(Some(value.trim().to_string())),
        _ => Err(FrameError::Validation(format!(
            "参数 `{key}` 必须是字符串。"
        ))),
    }
}

fn optional_bool(args: &Value, key: &str, default: bool) -> Result<bool> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(Value::Bool(value)) => Ok(*value),
        _ => Err(FrameError::Validation(format!(
            "参数 `{key}` 必须是布尔值。"
        ))),
    }
}

fn optional_u64(args: &Value, key: &str) -> Result<Option<u64>> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(number)) => number
            .as_u64()
            .map(Some)
            .ok_or_else(|| FrameError::Validation(format!("参数 `{key}` 必须是非负整数。"))),
        Some(Value::String(text)) => text
            .trim()
            .parse::<u64>()
            .map(Some)
            .map_err(|_| FrameError::Validation(format!("参数 `{key}` 必须是非负整数。"))),
        _ => Err(FrameError::Validation(format!(
            "参数 `{key}` 必须是非负整数。"
        ))),
    }
}

fn string_array(args: &Value, key: &str) -> Result<Vec<String>> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(items)) => items
            .iter()
            .map(|item| {
                item.as_str().map(str::to_string).ok_or_else(|| {
                    FrameError::Validation(format!("参数 `{key}` 必须是字符串数组。"))
                })
            })
            .collect(),
        _ => Err(FrameError::Validation(format!(
            "参数 `{key}` 必须是字符串数组。"
        ))),
    }
}

fn optional_kind(args: &Value, key: &str) -> Result<Option<AssetKind>> {
    let Some(value) = optional_string(args, key)? else {
        return Ok(None);
    };
    if value.is_empty() {
        return Ok(None);
    }
    Ok(Some(match value.as_str() {
        "image" => AssetKind::Image,
        "video" => AssetKind::Video,
        "audio" => AssetKind::Audio,
        "music" => AssetKind::Music,
        "document" => AssetKind::Document,
        "other" => AssetKind::Other,
        other => {
            return Err(FrameError::Validation(format!(
                "未知素材类型 `{other}`，可用：image、video、audio、music、document、other。"
            )))
        }
    }))
}

fn optional_scope(args: &Value, key: &str) -> Result<Option<AssetScope>> {
    let Some(value) = optional_string(args, key)? else {
        return Ok(None);
    };
    if value.is_empty() {
        return Ok(None);
    }
    AssetScope::parse(&value).map(Some).ok_or_else(|| {
        FrameError::Validation(format!(
            "未知范围 `{value}`，可用：global（全部）、projects（指定项目）、accounts（指定抖音账号）。"
        ))
    })
}

async fn call_tool(service: &Arc<StudioService>, name: &str, args: Value) -> Result<Value> {
    if !args.is_object() {
        return Err(FrameError::Validation(
            "工具 arguments 必须是 JSON 对象。".into(),
        ));
    }
    match name {
        "frameflow_workspace_summary" => {
            let stats = service.stats()?;
            let report = service.doctor(false).await;
            let accounts = service.list_accounts()?;
            Ok(json!({
                "workspace": {
                    "name": service.config().workspace_name,
                    "root": service.root(),
                    "remote_publish_allowed": service.config().policy.allow_remote_publish,
                },
                "stats": stats,
                "integrations": report.checks,
                "accounts": accounts,
                "tikhub": service.tikhub_status()?,
                "bridge_accounts": service.config().publishers.external.accounts.iter().map(|bridge| bridge.account_id.clone()).collect::<Vec<_>>(),
            }))
        }
        "frameflow_list_projects" => {
            let projects = service.list_projects()?;
            let compact: Vec<Value> = projects
                .into_iter()
                .map(|project| {
                    json!({
                        "id": project.id,
                        "name": project.name,
                        "topic": project.topic,
                        "stage": project.stage,
                        "title": project.script.as_ref().map(|script| script.title.clone()),
                        "updated_at": project.updated_at,
                        "qa_passed": project.qa.as_ref().map(|qa| qa.passed),
                        "video_ready": project.artifacts.video.is_some(),
                        "package_ready": project.artifacts.package.is_some(),
                        "target_account_ids": project.target_account_ids,
                        "ai_reviewed": project.review.ai.is_some(),
                        "human_review": project.review.human.decision,
                    })
                })
                .collect();
            Ok(json!({"projects": compact}))
        }
        "frameflow_get_project" => {
            let project_id = required_string(&args, "project_id")?;
            let project = service.load_project(&project_id)?;
            let publications = service.list_publications(Some(&project_id))?;
            Ok(
                json!({"project": project, "publications": publications,"layout":frameflow_core::layout::assess(&project)}),
            )
        }
        "frameflow_create_video" => {
            let topic = required_string(&args, "topic")?;
            let target_account_ids = string_array(&args, "target_account_ids")?;
            if target_account_ids.is_empty() {
                return Err(FrameError::Validation(
                    "必须通过 target_account_ids 至少选择一个归属抖音账号。可先调用 frameflow_list_accounts 查看可用账号。".into(),
                ));
            }
            let slug = optional_string(&args, "slug")?.filter(|value| !value.is_empty());
            let name = optional_string(&args, "name")?.filter(|value| !value.is_empty());
            let theme = optional_string(&args, "theme")?.filter(|value| !value.is_empty());
            let produce = optional_bool(&args, "produce", false)?;
            let size = args.get("canvas").cloned()
                .map(serde_json::from_value::<frameflow_core::layout::CanvasPreset>).transpose()
                .map_err(|_| FrameError::Validation("canvas 需为 portrait 或 landscape".into()))?
                .map(|preset| preset.dimensions());
            let creative = args.get("creative").cloned().map(serde_json::from_value).transpose()
                .map_err(|e| FrameError::Validation(format!("视频创作要求无效：{e}")))?;
            let project = service
                .create_with_brief(CreateProjectRequest {
                    topic,
                    slug,
                    name,
                    script: None,
                    theme,
                    width: size.map(|s| s.0),
                    height: size.map(|s| s.1),
                    fps: None,
                    target_account_ids,
                    direction: optional_string(&args, "direction")?,
                }, creative)
                .await?;
            let report = if produce {
                match service.produce_project(&project.id, false).await {
                    Ok(report) => Some(report),
                    Err(err) => {
                        return Err(FrameError::External(format!(
                            "项目 `{}` 已创建，但制作失败：{err}。可调用 frameflow_produce_video 重试。",
                            project.id
                        )))
                    }
                }
            } else {
                None
            };
            let latest = report
                .as_ref()
                .map(|report| report.project.clone())
                .unwrap_or(project);
            Ok(json!({"project": latest, "produce": report}))
        }
        "frameflow_generate_script" => {
            let project_id = required_string(&args, "project_id")?;
            let project = service.generate_script(&project_id).await?;
            Ok(
                json!({"project": project, "note": "脚本已更新，旧配音、成片、AI/人工审核与发布预审都会失效。"}),
            )
        }
        "frameflow_produce_video" => {
            let project_id = required_string(&args, "project_id")?;
            let force = optional_bool(&args, "force", false)?;
            let report = service.produce_project(&project_id, force).await?;
            Ok(json!({"report": report}))
        }
        "frameflow_repair_video" => {
            let id = required_string(&args, "project_id")?;
            let actions = args.get("actions").map(|v| serde_json::from_value(v.clone())).transpose()
                .map_err(|e| FrameError::Validation(format!("actions 无效：{e}")))?;
            Ok(json!({"plan": service.repair_project(&id, actions).await?}))
        }
        "frameflow_list_accounts" => {
            let accounts = service.list_accounts()?;
            Ok(json!({
                "accounts": accounts,
                "bridge_accounts": service.config().publishers.external.accounts.iter().map(|bridge| bridge.account_id.clone()).collect::<Vec<_>>(),
            }))
        }
        "frameflow_run_ai_review" => {
            let project_id = required_string(&args, "project_id")?;
            let project = service.run_ai_review(&project_id).await?;
            Ok(
                json!({"project": project, "note": "AI 预审已生成，人工审核仍需操作者在桌面应用中明确给出结论。"}),
            )
        }
        "frameflow_list_assets" => {
            let filter = AssetFilter {
                kind: optional_kind(&args, "kind")?,
                tag: optional_string(&args, "tag")?.filter(|value| !value.is_empty()),
                query: optional_string(&args, "query")?.filter(|value| !value.is_empty()),
                project_id: optional_string(&args, "project_id")?.filter(|value| !value.is_empty()),
            };
            let assets = service.list_assets(&filter)?;
            Ok(json!({"assets": assets, "project_id": filter.project_id}))
        }
        "frameflow_generate_image" => {
            let prompt = required_string(&args, "prompt")?;
            Ok(json!(service.generate_capability_image(&GenerateMediaRequest { prompt }).await))
        }
        "frameflow_generate_video" => {
            let prompt = required_string(&args, "prompt")?;
            Ok(json!(service.generate_capability_video(&GenerateMediaRequest { prompt }).await))
        }
        "frameflow_ingest_asset" => {
            let path = required_string(&args, "path")?;
            let request = IngestAssetRequest {
                path: path.into(),
                name: optional_string(&args, "name")?.filter(|value| !value.is_empty()),
                kind: optional_kind(&args, "kind")?,
                tags: string_array(&args, "tags")?,
                license: optional_string(&args, "license")?.filter(|value| !value.is_empty()),
                source_url: optional_string(&args, "source_url")?.filter(|value| !value.is_empty()),
                scope: optional_scope(&args, "scope")?,
                scope_ids: match args.get("scope_ids") {
                    None | Some(Value::Null) => None,
                    Some(_) => Some(string_array(&args, "scope_ids")?),
                },
            };
            let result = service.ingest_asset(request)?;
            Ok(json!({"asset": result.asset, "deduplicated": result.deduplicated}))
        }
        "frameflow_set_asset_scope" => {
            let asset_id = required_string(&args, "asset_id")?;
            let scope = optional_scope(&args, "scope")?.ok_or_else(|| {
                FrameError::Validation(
                    "缺少必填参数 `scope`（global / projects / accounts）。".into(),
                )
            })?;
            let scope_ids = string_array(&args, "scope_ids")?;
            let asset = service
                .update_asset_scope(&asset_id, &UpdateAssetScopeRequest { scope, scope_ids })?;
            Ok(json!({"asset": asset}))
        }
        "frameflow_list_knowledge" => {
            let project_id =
                optional_string(&args, "project_id")?.filter(|value| !value.is_empty());
            let entries = service.list_knowledge(project_id.as_deref())?;
            Ok(json!({"entries": entries, "project_id": project_id}))
        }
        "frameflow_search_knowledge" => {
            let query = required_string(&args, "query")?;
            let project_id =
                optional_string(&args, "project_id")?.filter(|value| !value.is_empty());
            let limit = optional_u64(&args, "limit")?.map(|value| value as usize);
            let result = service.search_knowledge(&KnowledgeSearchRequest {
                query,
                project_id,
                limit,
            })?;
            Ok(json!(result))
        }
        "frameflow_save_knowledge" => {
            let id = optional_string(&args, "id")?.filter(|value| !value.is_empty());
            let old = id
                .as_deref()
                .map(|id| service.get_knowledge(id))
                .transpose()?;
            let scope = optional_scope(&args, "scope")?
                .or_else(|| old.as_ref().map(|e| e.scope))
                .unwrap_or_default();
            let existing = old.as_ref();
            let request = KnowledgeWriteRequest {
                title: required_string(&args, "title")?,
                body: required_string(&args, "body")?,
                tags: if args.get("tags").is_none() {
                    existing.map(|e| e.tags.clone()).unwrap_or_default()
                } else {
                    string_array(&args, "tags")?
                },
                source_url: if args.get("source_url").is_none() {
                    existing.and_then(|e| e.source_url.clone())
                } else {
                    optional_string(&args, "source_url")?
                },
                linked_asset_id: if args.get("linked_asset_id").is_none() {
                    existing.and_then(|e| e.linked_asset_id.clone())
                } else {
                    optional_string(&args, "linked_asset_id")?
                },
                scope,
                scope_ids: if args.get("scope_ids").is_none() {
                    existing
                        .filter(|e| e.scope == scope)
                        .map(|e| e.scope_ids.clone())
                        .unwrap_or_default()
                } else {
                    string_array(&args, "scope_ids")?
                },
            };
            let entry = match id {
                Some(id) => service.update_knowledge(&id, &request)?,
                None => service.create_knowledge(&request)?,
            };
            Ok(json!({"entry": entry}))
        }
        "frameflow_delete_knowledge" => {
            let id = required_string(&args, "id")?;
            service.delete_knowledge(&id)?;
            Ok(json!({"removed": true, "id": id}))
        }
        "frameflow_douyin_account_status" => {
            let refresh = optional_bool(&args, "refresh", true)?;
            if refresh {
                service.refresh_douyin_account().await?;
            }
            let accounts = service.list_accounts()?;
            Ok(json!({"accounts": accounts, "refreshed": refresh}))
        }
        "frameflow_douyin_own_data" => {
            let refresh = optional_bool(&args, "refresh", false)?;
            let kind = optional_string(&args, "kind")?.unwrap_or_else(|| "works".into());
            if refresh {
                service.refresh_own_data(&kind, 20).await
            } else {
                service.own_data()
            }
            .map(|view| json!(view))
        }
        "frameflow_interest_card_status" => Ok(json!(service.interest_card_status().await)),
        "frameflow_list_interest_cards" => {
            let keyword = optional_string(&args, "keyword")?;
            let page = optional_u64(&args, "page")?
                .map(|v| {
                    u32::try_from(v).map_err(|_| FrameError::Validation("page 超出范围。".into()))
                })
                .transpose()?;
            let page_size = optional_u64(&args, "page_size")?
                .map(|v| {
                    u32::try_from(v)
                        .map_err(|_| FrameError::Validation("page_size 超出范围。".into()))
                })
                .transpose()?;
            let list = service
                .interest_card_list(keyword.as_deref(), page, page_size)
                .await?;
            Ok(json!(list))
        }
        "frameflow_card_creator" => {
            let request: frameflow_app::CardCreatorRequest = serde_json::from_value(args)
                .map_err(|err| FrameError::Validation(format!("兴趣卡参数无效：{err}")))?;
            service.card_creator(request).await
        }
        "frameflow_interest_card_action" => {
            let request = InterestCardActionRequest {
                action: required_string(&args, "action")?,
                project_id: optional_string(&args, "project_id")?,
                name: optional_string(&args, "name")?,
                message: optional_string(&args, "message")?,
                confirmed: optional_bool(&args, "confirmed", false)?,
                confirmed_revision: optional_string(&args, "confirmed_revision")?,
                full: optional_bool(&args, "full", false)?,
            };
            // 与桌面相同的业务入口：create / submit 的确认要求由 StudioService 强制。
            service.interest_card_action(request).await
        }
        "frameflow_content_projects" => {
            let kind = optional_string(&args, "kind")?;
            let kind = match kind
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
            {
                None => None,
                Some(value) => Some(ContentKind::parse(value).ok_or_else(|| {
                    FrameError::Validation(format!(
                        "未知内容类型 `{value}`。可用：video、interest_card、image_text。"
                    ))
                })?),
            };
            Ok(json!(service.content_projects(kind)?))
        }
        "frameflow_content_workflow" => {
            let kind_name = required_string(&args, "kind")?;
            let kind = ContentKind::parse(&kind_name).ok_or_else(|| {
                FrameError::Validation(format!(
                    "未知内容类型 `{kind_name}`。可用：video、interest_card、image_text。"
                ))
            })?;
            let project_id = required_string(&args, "project_id")?;
            Ok(json!(service.content_workflow(kind, &project_id)?))
        }
        "frameflow_preview_publication" => {
            let project_id = required_string(&args, "project_id")?;
            let visibility = parse_visibility(
                optional_string(&args, "visibility")?
                    .as_deref()
                    .unwrap_or("public"),
            )?;
            let publications = service
                .prepare_project_publications(&project_id, visibility)
                .await?;
            Ok(json!({
                "publications": publications,
                "requires_confirmation": true,
                "note": "项目必须先完成 AI 预审并取得人工审核通过。现在会为每个归属抖音账号冻结一条预审，不会上传；真实执行还需要确认，并受 policy.allow_remote_publish 开关控制。"
            }))
        }
        "frameflow_execute_publication" => {
            let publication_id = required_string(&args, "publication_id")?;
            let confirmed = optional_bool(&args, "confirmed", false)?;
            let dry_run = optional_bool(&args, "dry_run", false)?;
            if !dry_run && !service.config().policy.allow_remote_publish {
                return Err(FrameError::PermissionDenied(
                    "MCP 的远程发布默认关闭。请让操作者在桌面应用中逐条确认发布，或在 config.toml 显式设置 policy.allow_remote_publish = true 并重启 MCP 服务。dry_run=true 仍可用于预演。".into(),
                ));
            }
            let publication = service
                .execute_publication(&publication_id, confirmed, dry_run)
                .await?;
            Ok(json!({"publication": publication}))
        }
        "frameflow_tikhub_lookup" => {
            let count = optional_u64(&args, "count")?
                .map(|value| {
                    u32::try_from(value)
                        .map_err(|_| FrameError::Validation("参数 `count` 超出范围。".into()))
                })
                .transpose()?;
            let sort_type = optional_u64(&args, "sort_type")?
                .map(|value| {
                    u32::try_from(value)
                        .map_err(|_| FrameError::Validation("参数 `sort_type` 超出范围。".into()))
                })
                .transpose()?;
            let request = TikhubQueryRequest {
                operation: required_string(&args, "operation")?,
                aweme_id: optional_string(&args, "aweme_id")?,
                sec_user_id: optional_string(&args, "sec_user_id")?,
                cursor: optional_u64(&args, "cursor")?,
                max_cursor: optional_u64(&args, "max_cursor")?,
                count,
                sort_type,
                channel: optional_string(&args, "channel")?,
                refresh: optional_bool(&args, "refresh", false)?,
            };
            let result = service.external_lookup(request).await?;
            Ok(json!(result))
        }
        "frameflow_research_trends" => {
            let request = ResearchTrendRequest {
                query: optional_string(&args, "query")?.unwrap_or_default(),
                refresh: optional_bool(&args, "refresh", false)?,
            };
            Ok(json!(service.research_trends(&request).await?))
        }
        "frameflow_jianying_list_tools" => {
            let discovery = service.jianying_tools().await?;
            Ok(json!({"discovery": discovery}))
        }
        "frameflow_jianying_read_tool" => {
            let tool = required_string(&args, "tool")?;
            let tool_args = args.get("arguments").cloned().unwrap_or_else(|| json!({}));
            if !tool_args.is_object() {
                return Err(FrameError::Validation(
                    "arguments 必须是 JSON 对象。".into(),
                ));
            }
            let result = service.jianying_call(&tool, tool_args, false).await?;
            Ok(json!({"tool": tool, "result": result}))
        }
        "frameflow_run_doctor" => {
            let deep = optional_bool(&args, "deep", false)?;
            let report = service.doctor(deep).await;
            Ok(serde_json::to_value(report)?)
        }
        other => Err(FrameError::NotFound(format!(
            "未知工具 `{other}`；请先调用 tools/list。"
        ))),
    }
}

fn parse_visibility(value: &str) -> Result<Visibility> {
    match value {
        "public" => Ok(Visibility::Public),
        "private" => Ok(Visibility::Private),
        "friends" => Ok(Visibility::Friends),
        other => Err(FrameError::Validation(format!(
            "未知可见范围 `{other}`，可用：public、private、friends。"
        ))),
    }
}

fn tool_definitions() -> Vec<Value> {
    let empty = json!({"type": "object", "properties": {}, "additionalProperties": false});
    vec![
        json!({
            "name":"frameflow_repair_video",
            "description":"默认只读成片返工建议。actions 选 recut（常规）、fast_cut（分句快剪）或 spoken_fast（字幕口播快剪），分别生成独立预览并复测，不改原稿、正片或审核，不上传。",
            "inputSchema":{"type":"object","required":["project_id"],"additionalProperties":false,"properties":{"project_id":{"type":"string"},"actions":{"type":"array","maxItems":1,"items":{"type":"string","enum":["recut","fast_cut","spoken_fast"]}}}}
        }),
        json!({
            "name": "frameflow_workspace_summary",
            "description": "只读查看 FrameFlow 工作区统计、账号和集成就绪状态。不触发制作或发布。",
            "inputSchema": empty
        }),
        json!({
            "name": "frameflow_list_projects",
            "description": "列出视频项目及其阶段、质检、成片/交付包是否就绪。",
            "inputSchema": empty
        }),
        json!({
            "name": "frameflow_get_project",
            "description": "读取项目完整脚本、时间轴、质检报告、产物路径与该项目的发布记录。",
            "inputSchema": {
                "type": "object",
                "properties": {"project_id": {"type": "string"}},
                "required": ["project_id"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "frameflow_create_video",
            "description": "创建项目并必须指定一个或多个归属抖音账号（target_account_ids）。设计上创建阶段只建立项目；若显式 produce=true，会继续完成「制作」：自动生成脚本、配音、时间轴、画面、QA、交付包与 AI 预审（可能产生 API 费用与数分钟耗时）。不会发布，人工审核需由操作者在本地完成。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "topic": {"type": "string", "description": "视频主题或选题"},
                    "canvas": {"type":"string", "enum":["portrait","landscape"], "description":"竖版 720×1280 或横版 1280×720，省略则沿用工作区尺寸。"},
                    "direction": {"type":"string", "enum":["general","hot_news","ai_tutorial","product_promo"], "description":"仅限已设置方向的账号"},
                    "creative": {"type":"object", "additionalProperties":false,"properties":{
                        "genre":{"type":"string","enum":["auto","knowledge","tutorial","story","news","product","life"]},
                        "edit_style":{"type":"string","enum":["standard","fast_cut","spoken","spoken_fast"],"description":"常规、分句快剪、字幕口播或字幕口播快剪。口播在无素材镜头按字幕时间逐行强调，不生成真人；快剪不加速配音。"},
                        "presenter":{"type":"string","enum":["mascot"],"description":"可选的角色讲解模式。无素材镜头由小芽原创角色用实际旁白音量驱动口型、眨眼和手势，并加入轻柔转场音效；不代表生成式 AI 视频或真人，有实拍素材的镜头仍以素材为主。"},
                        "duration_secs":{"type":"integer","minimum":15,"maximum":180},
                        "audience":{"type":"string","maxLength":100},
                        "auto_match":{"type":"boolean","default":true,"description":"从本项目允许托管及画面展示、已登记许可的本地素材中匹配；不联网。"},
                        "visuals":{"type":"array","maxItems":24,"items":{"type":"string"},"description":"首次生成按顺序绑定有许可的图或视频素材 ID，超出幕数不使用；视频从头截取、静音，不足定格。"},
                        "material":{"type":"string","maxLength":6000,"description":"模型模式为参考资料；离线模式每行直接作为旁白，不要填写私密信息。"}
                    }},
                    "target_account_ids": {"type": "array", "items": {"type": "string"}, "minItems": 1, "description": "归属抖音账号 ID，可多选；可用 frameflow_list_accounts 获取"},
                    "slug": {"type": "string", "description": "可选 ASCII 项目 ID（a-z、0-9、-）"},
                    "name": {"type": "string"},
                    "theme": {"type": "string", "enum": ["midnight", "paper", "ember"]},
                    "produce": {"type": "boolean", "default": false}
                },
                "required": ["topic", "target_account_ids"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "frameflow_generate_script",
            "description": "在「制作」阶段为已有项目重新生成脚本。会替换旧脚本并使旧配音、成片、AI 与人工审核、发布预审全部失效（可能产生 AI API 费用）。",
            "inputSchema": {
                "type": "object",
                "properties": {"project_id": {"type": "string"}},
                "required": ["project_id"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "frameflow_produce_video",
            "description": "执行「制作」阶段：如项目尚无脚本会先调用已配置的 AI 生成脚本，再完成配音、时间轴、自绘画面、QA、交付包与 AI 预审。完成后进入「审核（AI+人工）」阶段，人工审核必须由操作者完成，不能通过本 MCP 自批。force=true 忽略缓存强制重做。不会上传到任何平台。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project_id": {"type": "string"},
                    "force": {"type": "boolean", "default": false}
                },
                "required": ["project_id"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "frameflow_list_accounts",
            "description": "列出已绑定的抖音账号及其发布通道配置（bridge_accounts 表示使用按账号外部发布桥）。供创建项目时选择 target_account_ids。",
            "inputSchema": empty
        }),
        json!({
            "name": "frameflow_run_ai_review",
            "description": "对已制作并打包的项目运行「AI 预审」，生成审核项与风险等级。会重置之前的人工审核结论，但不会生成人工通过；人工审核仍需操作者在桌面应用中完成。",
            "inputSchema": {
                "type": "object",
                "properties": {"project_id": {"type": "string"}},
                "required": ["project_id"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "frameflow_list_assets",
            "description": "列出素材库，可按类型、标签或关键词筛选。传 project_id 时只返回该项目可用的素材（全部项目 + 指定本项目 + 指定本项目所属抖音账号的素材）。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "kind": {"type": "string", "enum": ["image", "video", "audio", "music", "document", "other"]},
                    "tag": {"type": "string"},
                    "query": {"type": "string"},
                    "project_id": {"type": "string", "description": "只看这个项目可用的素材"}
                },
                "additionalProperties": false
            }
        }),
        json!({
            "name": "frameflow_generate_image",
            "description": "用用户在「能力接入」中配置并启用的生图模型生成一张图片，并自动登记到工作区素材库（带 AI生成 标签与许可）。每次调用都会真实请求服务商并可能产生费用；未启用、缺模型或密钥环境变量时返回 ok:false 而不联网。生成素材不会自动插入项目或成片，仍需人工选用与核验。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "prompt": {"type": "string", "description": "完整、具体的画面提示词（最多 2000 字符）"}
                },
                "required": ["prompt"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "frameflow_generate_video",
            "description": "用用户在「能力接入」中配置并启用的视频模型提交一个异步视频生成任务，轮询该任务一次、下载并登记到工作区素材库（带 AI生成 标签与许可）。每次调用都会真实请求服务商并可能产生费用；未启用、缺模型或密钥环境变量时返回 ok:false 而不联网。失败或超时不自动重试；生成素材不会自动插入项目或成片。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "prompt": {"type": "string", "description": "完整、具体的视频内容与镜头提示词（最多 2000 字符）"}
                },
                "required": ["prompt"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "frameflow_ingest_asset",
            "description": "把本机文件登记到工作区素材库（按内容哈希去重，复制进素材库）。只接受已存在的本地文件路径。可记录许可与来源，并设置适用范围：scope=global（全部项目，默认）/ projects（scope_ids=项目ID列表）/ accounts（scope_ids=抖音账号ID列表）。重复登记时省略 scope 会保留原范围。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": {"type": "string"},
                    "name": {"type": "string"},
                    "kind": {"type": "string", "enum": ["image", "video", "audio", "music", "document", "other"]},
                    "tags": {"type": "array", "items": {"type": "string"}},
                    "license": {"type": "string"},
                    "source_url": {"type": "string"},
                    "scope": {"type": "string", "enum": ["global", "projects", "accounts"], "default": "global"},
                    "scope_ids": {"type": "array", "items": {"type": "string"}}
                },
                "required": ["path"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "frameflow_set_asset_scope",
            "description": "修改素材的适用范围。global=全部项目；projects=仅 scope_ids 中的项目；accounts=仅 scope_ids 中抖音账号归属的项目。若缩小范围会导致正在引用它的项目不可用，会被拒绝，需先在项目里移除引用。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "asset_id": {"type": "string"},
                    "scope": {"type": "string", "enum": ["global", "projects", "accounts"]},
                    "scope_ids": {"type": "array", "items": {"type": "string"}}
                },
                "required": ["asset_id", "scope"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "frameflow_list_knowledge",
            "description": "列出本地知识库卡片（Wiki 风格：标题、正文、标签、来源链接、可选关联素材、适用范围）。传 project_id 时只返回该项目可用的卡片；不传则返回全部（管理视图）。",
            "inputSchema": {
                "type": "object",
                "properties": {"project_id": {"type": "string"}},
                "additionalProperties": false
            }
        }),
        json!({
            "name": "frameflow_search_knowledge",
            "description": "范围感知的本地混合检索（离线，无需向量库或外部模型）：中文 bigram/英文词加权 BM25 + 精确短语加权 + 标签/关联素材一跳图扩展，返回可追溯命中（知识卡片 + 素材索引）与编号上下文。传 project_id 时只检索该项目适用的资料（全部 + 本项目 + 本项目所属账号）；不传时只检索全局资料。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": {"type": "string"},
                    "project_id": {"type": "string", "description": "按项目适用范围过滤；强烈建议传入"},
                    "limit": {"type": "integer", "minimum": 1, "maximum": 20, "default": 6}
                },
                "required": ["query"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "frameflow_save_knowledge",
            "description": "创建或更新一张本地知识卡片（Wiki）。不传 id 新建；传 id 更新。正文是唯一真相，会被本地检索索引；scope/scope_ids 规则与素材一致。不调用外部 AI 或网络。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "id": {"type": "string", "description": "更新已有卡片时传；不传为新建"},
                    "title": {"type": "string"},
                    "body": {"type": "string"},
                    "tags": {"type": "array", "items": {"type": "string"}},
                    "source_url": {"type": "string"},
                    "linked_asset_id": {"type": "string"},
                    "scope": {"type": "string", "enum": ["global", "projects", "accounts"], "default": "global"},
                    "scope_ids": {"type": "array", "items": {"type": "string"}}
                },
                "required": ["title", "body"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "frameflow_delete_knowledge",
            "description": "删除一张本地知识卡片。不会删除它关联的素材文件。",
            "inputSchema": {
                "type": "object",
                "properties": {"id": {"type": "string"}},
                "required": ["id"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "frameflow_douyin_account_status",
            "description": "查看抖音官方 CLI 的账号登录状态；refresh 默认 true，会调用本机 douyin-open-cli auth status（不显示或保存 token）。",
            "inputSchema": {
                "type": "object",
                "properties": {"refresh": {"type": "boolean", "default": true}},
                "additionalProperties": false
            }
        }),
        json!({
            "name": "frameflow_douyin_own_data",
            "description": "读取用户自己的抖音作品与收藏（只读）。数据来自本机官方 douyin-open-cli，不需要 TikHub，也不查询别的账号。refresh=false 只读本机快照；refresh=true 才调用官方 CLI。kind=works（默认）或 favorites。官方未返回的播放量、净增等保持 null，不猜 0。不会发布或改动收藏。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "refresh": {"type": "boolean", "default": false},
                    "kind": {"type": "string", "enum": ["works", "favorites"], "default": "works"}
                },
                "additionalProperties": false
            }
        }),
        json!({
            "name": "frameflow_interest_card_status",
            "description": "检查抖音「兴趣卡」CLI 是否可用及版本（本地 version --json，不联网、不读取凭据）。兴趣卡是独立的互动内容体裁，不是视频。",
            "inputSchema": empty
        }),
        json!({
            "name": "frameflow_list_interest_cards",
            "description": "只读列出创作者中心的兴趣卡项目（经官方 interest-card-cli 的 list --json），并返回本工作区已拉取登记的工程。不创建、不改动平台内容。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "keyword": {"type": "string", "description": "按名称筛选（可选）"},
                    "page": {"type": "integer", "minimum": 1},
                    "page_size": {"type": "integer", "minimum": 1, "maximum": 50}
                },
                "additionalProperties": false
            }
        }),
        json!({
            "name":"frameflow_card_creator",
            "description":"本地互动卡：generate 提供 kind、topic、可选 material（离线每行 名称 | 反馈，测验正确行前加 *），use_ai=true 才调用已配置的写作模型，可能计费。预览 preview、保存 save、导出独立 HTML export 传 card；list 列草稿，load 用 id。不会提交平台。",
            "inputSchema":{"type":"object","additionalProperties":false,"required":["action"],"properties":{
                "action":{"type":"string","enum":["generate","preview","save","export","list","load"]},
                "id":{"type":"string"},"kind":{"enum":["quiz","checklist","choice"],"type":"string"},
                "topic":{"type":"string","maxLength":60},"material":{"type":"string","maxLength":6000},"use_ai":{"type":"boolean","default":false},
                "card":{"type":"object","required":["kind","title","intro","items"],"additionalProperties":false,"properties":{
                    "kind":{"enum":["quiz","checklist","choice"],"type":"string"},"title":{"type":"string","maxLength":60},"intro":{"type":"string","maxLength":240},
                    "answer":{"type":"integer","minimum":0,"description":"仅测验，正确项从0计数"},
                    "items":{"type":"array","minItems":2,"maxItems":8,"items":{"type":"object","required":["label","detail"],"additionalProperties":false,"properties":{"label":{"type":"string","maxLength":80},"detail":{"type":"string","maxLength":200}}}}
                }}
            }}
        }),
        json!({
            "name": "frameflow_interest_card_action",
            "description": "兴趣卡创作动作（官方 interest-card-cli 封装，回执原样返回）：status=CLI 状态；whoami=检查授权；login=发起创作者中心链接授权（返回原样 userMessage）；list=列出项目；create=新建空白卡（需 confirmed=true，会创建平台项目）；pull=拉取工程到 interest-cards/<project_id>（需 project_id，不覆盖已登记目录）；status-detail=本地冲突与未同步文件；rename=改名（name≤20字）；push=把本地改动同步到平台沙箱；verify=静态/完整校验；dev=重启沙箱并读预览状态；publish-config=读取名称/简介/封面是否可改；precheck=提交前预检；submit=提交送审（必须 confirmed=true 且 confirmed_revision 等于当前本地版本哈希）；review-status=平台审核进度；open=返回创作者中心项目链接。不读取或写入任何登录 Cookie。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "action": {"type": "string", "enum": ["status", "whoami", "login", "list", "create", "pull", "status-detail", "rename", "push", "verify", "dev", "publish-config", "precheck", "submit", "review-status", "open"]},
                    "project_id": {"type": "string", "description": "项目 ID（list 返回的 id）或拉取后的本地工程 ID"},
                    "name": {"type": "string", "description": "兴趣卡名称（create/rename，最多 20 字）"},
                    "message": {"type": "string", "description": "push 的改动摘要（可选）"},
                    "full": {"type": "boolean", "default": false, "description": "verify 时运行完整校验"},
                    "confirmed": {"type": "boolean", "default": false, "description": "create 或 submit 必须显式为 true"},
                    "confirmed_revision": {"type": "string", "description": "submit 必须提供：已核对版本的本地工程哈希"}
                },
                "required": ["action"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "frameflow_content_projects",
            "description": "只读「统一项目」视图：视频、兴趣卡、图文都是项目，共用同一固定五步流程。返回类型、阶段、状态和工作台链接；不触发制作或发布。kind 可选 video、interest_card 或 image_text。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "kind": {"type": "string", "enum": ["video", "interest_card", "image_text"], "description": "只看某一种内容类型（可选）"}
                },
                "additionalProperties": false
            }
        }),
        json!({
            "name": "frameflow_content_workflow",
            "description": "读取一个项目的统一五步流程：各阶段状态（done/current/todo/blocked）、推导依据摘要，以及该内容策略提供的动作（视频：generate_script、produce、review_ai、publish_preview；兴趣卡：push、verify、precheck、submit 等）。视频阶段还带有 substeps 小步骤（如 3.1 台本制作、3.2 配音、3.3 分镜、3.4 制作、3.5 检查、3.6 成片）。只读；不执行动作。人工审核仍在桌面完成。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "kind": {"type": "string", "enum": ["video", "interest_card", "image_text"]},
                    "project_id": {"type": "string", "description": "统一项目列表里该项目的 id"}
                },
                "required": ["kind", "project_id"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "frameflow_preview_publication",
            "description": "进入「发布」阶段前为每个归属抖音账号生成发布预审记录，冻结当前成片、封面、文案与可见范围，返回 publications（每条含 publication_id 与 account_id）。必须先完成制作、AI 预审并取得人工审核通过，否则被拒绝。不会上传或发布；同内容同账号可幂等复用。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project_id": {"type": "string"},
                    "visibility": {"type": "string", "enum": ["public", "private", "friends"], "default": "public"}
                },
                "required": ["project_id"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "frameflow_execute_publication",
            "description": "执行某一条账号专属的发布预审。真实远程写入必须同时满足：项目已取得当前内容版本的人工审核通过、调用方 confirmed=true、发布内容自预审后未变化、工作区 policy.allow_remote_publish=true；否则会被拒绝。dry_run=true 只记录预演，不调用发布器。提交成功后状态仅代表已提交，不代表平台上已公开可见。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "publication_id": {"type": "string"},
                    "confirmed": {"type": "boolean", "default": false},
                    "dry_run": {"type": "boolean", "default": false}
                },
                "required": ["publication_id"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "frameflow_tikhub_lookup",
            "description": "通过 TikHub Douyin App V3 API 查询可选的外部账号/作品对标信息（只读，第三方计费），不是读取自己数据的默认方式；自己的作品与收藏请用 frameflow_douyin_own_data 走官方 CLI。operation: video=fetch_one_video（需 aweme_id）；user_profile=handler_user_profile（需 sec_user_id）；user_videos=fetch_user_post_videos（需 sec_user_id，可选 max_cursor/count/sort_type/channel）；video_comments=fetch_video_comments（需 aweme_id，可选 cursor/count）。相同 operation + 规范化参数优先返回本地 SQLite 缓存；只有缓存不存在/过期或 refresh=true 时才调用 TikHub（可能计费）。必须配置用户自己的 TIKHUB_API_KEY（或 [tikhub].api_key_env），缺失时联网前失败且不返回旧缓存；Token 不出现在工具参数/响应中。返回结果包含 cached、fetched_now、fetched_at、cache_key、params 与完整原始 response。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "operation": {"type": "string", "enum": ["video", "user_profile", "user_videos", "video_comments", "hot_search"]},
                    "aweme_id": {"type": "string", "description": "抖音作品 ID（纯数字）"},
                    "sec_user_id": {"type": "string", "description": "用户 sec_user_id（不是昵称/抖音号）"},
                    "cursor": {"type": "integer", "minimum": 0},
                    "max_cursor": {"type": "integer", "minimum": 0},
                    "count": {"type": "integer", "minimum": 1, "maximum": 20, "default": 20},
                    "sort_type": {"type": "integer", "enum": [0, 1], "default": 0},
                    "channel": {"type": "string", "enum": ["normal", "lite"], "default": "normal"},
                    "refresh": {"type": "boolean", "default": false, "description": "显式忽略本地缓存并重新调用 TikHub；会再次计费"}
                },
                "required": ["operation"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "frameflow_research_trends",
            "description": "按用户在设置中选择的数据源获取选题/热点线索。可选：内置离线选题池（默认，免费，无网络）、RSS/Bing News（免费，无 Key）、TikHub 抖音热榜（仅当用户开启 TikHub 并配置自己的 Key 时可用，可能计费且优先本地缓存）。返回结果带 source、source_label、note；RSS 与热榜只是未核实线索，写稿前必须打开原始来源核对，不能把标题当作事实。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": {"type": "string", "description": "选题关键词或方向；RSS 模板中的 {query} 会接收它"},
                    "refresh": {"type": "boolean", "default": false, "description": "仅对 TikHub 生效：忽略本地缓存重新请求热榜"}
                },
                "additionalProperties": false
            }
        }),
        json!({
            "name": "frameflow_jianying_list_tools",
            "description": "连接配置好的剪映 MCP 并做 initialize + tools/list，返回服务信息与工具列表。不会调用业务工具、不会创建草稿或消耗积分。",
            "inputSchema": empty
        }),
        json!({
            "name": "frameflow_jianying_read_tool",
            "description": "对剪映 MCP 发起只读工具调用（如 list_projects、get_task、find_nodes）；非只读工具一律拒绝。只读工具如 get_jianying_state 也可能唤起剪映客户端，调用方应确认可以启动它。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "tool": {"type": "string"},
                    "arguments": {"type": "object", "default": {}}
                },
                "required": ["tool"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "frameflow_run_doctor",
            "description": "运行环境诊断：FFmpeg、字体、AI/TTS、抖音 CLI 与可选的剪映 MCP 深度握手。deep=true 会启动剪映 MCP 子进程，可能耗时数秒。",
            "inputSchema": {
                "type": "object",
                "properties": {"deep": {"type": "boolean", "default": false}},
                "additionalProperties": false
            }
        }),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tool_schemas_are_objects_and_unique() {
        let tools = tool_definitions();
        let mut names = std::collections::HashSet::new();
        for tool in tools {
            assert_eq!(tool["inputSchema"]["type"], "object");
            assert!(names.insert(tool["name"].as_str().unwrap().to_string()));
        }
        assert!(names.contains("frameflow_create_video"));
        assert!(names.contains("frameflow_execute_publication"));
        assert!(names.contains("frameflow_generate_image"));
        assert!(names.contains("frameflow_generate_video"));
    }

    #[test]
    fn initialize_negotiates_protocol() {
        let result = initialize_result(&json!({"params": {"protocolVersion": "2025-06-18"}}));
        assert_eq!(result["protocolVersion"], "2025-06-18");
        let fallback = initialize_result(&json!({"params": {"protocolVersion": "1900-01-01"}}));
        assert_eq!(fallback["protocolVersion"], "2025-06-18");
    }
}

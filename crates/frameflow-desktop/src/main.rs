#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use frameflow_app::StudioService;
use frameflow_bridge::{BridgeOutput, FilePayload};
use frameflow_core::error::FrameError;
use serde::Serialize;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Arc;
use tauri::http::{header, HeaderValue, StatusCode};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

mod updates;

struct AppState {
    /// Opened once, off the UI thread. The window can load immediately while
    /// the workspace database and media tools are still being discovered.
    service: Arc<tokio::sync::OnceCell<Arc<StudioService>>>,
    workspace: PathBuf,
}

async fn ensure_service(
    cell: &tokio::sync::OnceCell<Arc<StudioService>>,
    workspace: &std::path::Path,
) -> Result<Arc<StudioService>, FrameError> {
    if let Some(service) = cell.get() {
        return Ok(Arc::clone(service));
    }
    let root = workspace.to_path_buf();
    let opened = cell
        .get_or_try_init(|| async move {
            tokio::task::spawn_blocking(move || StudioService::open(&root).map(Arc::new))
                .await
                .map_err(|err| FrameError::External(format!("打开工作区任务异常：{err}")))?
        })
        .await?;
    Ok(Arc::clone(opened))
}

#[derive(Debug, Serialize)]
struct ApiCommandError {
    code: String,
    message: String,
}

impl ApiCommandError {
    fn new(code: &str, message: impl Into<String>) -> Self {
        Self {
            code: code.to_string(),
            message: message.into(),
        }
    }
}

impl From<FrameError> for ApiCommandError {
    fn from(value: FrameError) -> Self {
        Self::new(value.code(), value.to_string())
    }
}

impl From<std::io::Error> for ApiCommandError {
    fn from(value: std::io::Error) -> Self {
        Self::new("IO_ERROR", value.to_string())
    }
}

#[derive(Serialize)]
struct WorkspaceInfo {
    root: String,
    name: String,
}

/// `api_call` replaces the old HTTP JSON API for the desktop window. The
/// operation id and JSON shapes are unchanged (see `frameflow-bridge`).
#[tauri::command]
async fn api_call(
    state: State<'_, AppState>,
    method: String,
    path: String,
    body: Option<Value>,
) -> Result<Value, ApiCommandError> {
    let service = ensure_service(&state.service, &state.workspace).await?;
    match frameflow_bridge::dispatch(&service, &method, &path, body, None).await {
        Ok(BridgeOutput::Json(value)) => Ok(value),
        Ok(BridgeOutput::File(_)) => Err(ApiCommandError::new(
            "VALIDATION_ERROR",
            "二进制资源应通过 ff:// 协议读取。",
        )),
        Err(err) => Err(err.into()),
    }
}

#[tauri::command]
async fn workspace_info(state: State<'_, AppState>) -> Result<WorkspaceInfo, ApiCommandError> {
    let service = ensure_service(&state.service, &state.workspace).await?;
    Ok(WorkspaceInfo {
        root: state.workspace.to_string_lossy().to_string(),
        name: service.config().workspace_name.clone(),
    })
}

#[tauri::command]
async fn choose_workspace(app: AppHandle) -> Result<Option<String>, ApiCommandError> {
    if std::env::var("FRAMEFLOW_WORKSPACE")
        .map(|value| !value.trim().is_empty())
        .unwrap_or(false)
    {
        return Err(ApiCommandError::new(
            "VALIDATION_ERROR",
            "当前工作区由 FRAMEFLOW_WORKSPACE 环境变量指定，不能在这里切换。",
        ));
    }
    let Some(chosen) = app.dialog().file().blocking_pick_folder() else {
        return Ok(None);
    };
    let path = chosen
        .into_path()
        .map_err(|err| ApiCommandError::new("IO_ERROR", err.to_string()))?;
    if let Err(err) = prepare_workspace(&path) {
        return Err(ApiCommandError::new(
            "IO_ERROR",
            format!("无法打开该工作区：{err}"),
        ));
    }
    // Check it is a workspace we can actually open before remembering it.
    if let Err(err) = StudioService::open(&path) {
        return Err(ApiCommandError::from(err));
    }
    let config_dir = app
        .path()
        .app_config_dir()
        .map_err(|err| ApiCommandError::new("IO_ERROR", err.to_string()))?;
    std::fs::create_dir_all(&config_dir)?;
    std::fs::write(
        config_dir.join("workspace.txt"),
        path.to_string_lossy().as_bytes(),
    )?;
    app.restart()
}

/// The video/cover/subtitle download used to be an `<a download>` link to the
/// local HTTP server. Tauri windows do not inherit the browser download UX, so
/// ask the operating system where to save and write the file in Rust.
#[tauri::command]
async fn save_project_file(
    app: AppHandle,
    state: State<'_, AppState>,
    project_id: String,
    kind: String,
) -> Result<Option<String>, ApiCommandError> {
    if !matches!(
        kind.as_str(),
        "video" | "cover" | "subtitles" | "package-metadata"
    ) {
        return Err(ApiCommandError::new(
            "VALIDATION_ERROR",
            "不支持下载这种文件。",
        ));
    }
    let encoded_id: String =
        percent_encoding::utf8_percent_encode(&project_id, percent_encoding::NON_ALPHANUMERIC)
            .to_string();
    let encoded_kind: String =
        percent_encoding::utf8_percent_encode(&kind, percent_encoding::NON_ALPHANUMERIC)
            .to_string();
    let op = format!("/api/projects/{encoded_id}/files/{encoded_kind}");
    let service = ensure_service(&state.service, &state.workspace).await?;
    let output = frameflow_bridge::dispatch(&service, "GET", &op, None, None)
        .await
        .map_err(ApiCommandError::from)?;
    let BridgeOutput::File(file) = output else {
        return Err(ApiCommandError::new(
            "VALIDATION_ERROR",
            "这个项目没有可下载的文件。",
        ));
    };
    let filename = match kind.as_str() {
        "video" => format!("{project_id}.mp4"),
        "cover" => format!("{project_id}-cover.png"),
        "subtitles" => format!("{project_id}.srt"),
        _ => format!("{project_id}-metadata.json"),
    };
    let Some(chosen) = app
        .dialog()
        .file()
        .set_file_name(&filename)
        .blocking_save_file()
    else {
        return Ok(None);
    };
    let destination = chosen
        .into_path()
        .map_err(|err| ApiCommandError::new("IO_ERROR", err.to_string()))?;
    tokio::fs::write(&destination, &file.body).await?;
    Ok(Some(destination.to_string_lossy().to_string()))
}

#[tauri::command]
fn open_external(app: AppHandle, url: String) -> Result<(), ApiCommandError> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err(ApiCommandError::new(
            "VALIDATION_ERROR",
            "只能打开 http(s) 链接。",
        ));
    }
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|err| ApiCommandError::new("EXTERNAL_ERROR", format!("无法打开链接：{err}")))
}

/// Open a validated project artifact (video, cover, subtitles or metadata) in
/// the operating system's default application. The old workbench linked to the
/// HTTP endpoint with `target="_blank"`, which no longer exists in the window.
#[tauri::command]
async fn open_project_file(
    app: AppHandle,
    state: State<'_, AppState>,
    project_id: String,
    kind: String,
) -> Result<(), ApiCommandError> {
    let service = ensure_service(&state.service, &state.workspace).await?;
    let (path, _) = frameflow_bridge::project_file_path(&service, &project_id, &kind)
        .map_err(ApiCommandError::from)?;
    app.opener()
        .open_path(path.to_string_lossy().to_string(), None::<&str>)
        .map_err(|err| ApiCommandError::new("EXTERNAL_ERROR", format!("无法打开文件：{err}")))
}

fn protocol_response(file: FilePayload) -> tauri::http::Response<Vec<u8>> {
    let status = StatusCode::from_u16(file.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    let mut response = tauri::http::Response::new(file.body);
    *response.status_mut() = status;
    let headers = response.headers_mut();
    if let Some(content_type) = file.content_type {
        headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    }
    if file.accept_ranges {
        headers.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    }
    if let Some(content_range) = file.content_range {
        if let Ok(value) = HeaderValue::from_str(&content_range) {
            headers.insert(header::CONTENT_RANGE, value);
        }
    }
    if let Some(cache_control) = file.cache_control {
        headers.insert(
            header::CACHE_CONTROL,
            HeaderValue::from_static(cache_control),
        );
    }
    response
}

fn protocol_error(err: &FrameError) -> tauri::http::Response<Vec<u8>> {
    let status = match err {
        FrameError::Validation(_) | FrameError::Json(_) => StatusCode::BAD_REQUEST,
        FrameError::PermissionDenied(_) => StatusCode::FORBIDDEN,
        FrameError::NotFound(_) => StatusCode::NOT_FOUND,
        FrameError::Conflict(_) => StatusCode::CONFLICT,
        FrameError::Capability(_) => StatusCode::NOT_IMPLEMENTED,
        FrameError::External(_) => StatusCode::BAD_GATEWAY,
        FrameError::Io(_) | FrameError::Database(_) => StatusCode::INTERNAL_SERVER_ERROR,
    };
    let body = serde_json::to_vec(&json!({
        "error": {"code": err.code(), "message": err.to_string()}
    }))
    .unwrap_or_default();
    let mut response = tauri::http::Response::new(body);
    *response.status_mut() = status;
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/json; charset=utf-8"),
    );
    response
}

/// Resolve the workspace before opening the service. There is no meaningful
/// "current directory" for an installed Windows app, so the default lives in
/// the app data directory; `FRAMEFLOW_WORKSPACE` overrides it for dev/tests and
/// a previously chosen workspace is remembered in the app config directory.
fn resolve_workspace(app: &AppHandle) -> PathBuf {
    if let Ok(raw) = std::env::var("FRAMEFLOW_WORKSPACE") {
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    if let Ok(config_dir) = app.path().app_config_dir() {
        if let Ok(raw) = std::fs::read_to_string(config_dir.join("workspace.txt")) {
            let candidate = PathBuf::from(raw.trim());
            if candidate.is_dir() {
                return candidate;
            }
        }
    }
    // Legacy placeholder identifier was com.frameflow.desktop. Keep existing
    // local workspaces/config choices reachable after switching the package
    // identifier to top.pengtao666.xiaoya.
    if let Some(legacy) = legacy_app_dir() {
        if let Ok(raw) = std::fs::read_to_string(legacy.join("workspace.txt")) {
            let candidate = PathBuf::from(raw.trim());
            if candidate.is_dir() {
                return candidate;
            }
        }
    }
    let default_dir = app.path()
        .app_data_dir()
        .map(|dir| dir.join("workspace"))
        .unwrap_or_else(|_| std::env::temp_dir().join("frameflow-workspace"));
    if !default_dir.exists() {
        if let Some(legacy_workspace) = legacy_app_dir().map(|dir| dir.join("workspace")) {
            if legacy_workspace.is_dir() {
                return legacy_workspace;
            }
        }
    }
    default_dir
}

fn prepare_workspace(root: &std::path::Path) -> Result<(), Box<dyn std::error::Error>> {
    std::fs::create_dir_all(root)?;
    let config_path = root.join("config.toml");
    if !config_path.exists() {
        frameflow_core::config::AppConfig::default().save(&config_path)?;
    }
    Ok(())
}

fn is_mcp_serve(args: &[String]) -> bool {
    args.windows(2)
        .any(|pair| pair[0] == "mcp" && pair[1] == "serve")
}

/// Legacy app-data directory used before the package identifier changed to
/// top.pengtao666.xiaoya. Only read for migration; new data uses the new id.
fn legacy_app_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        return std::env::var("APPDATA").ok().map(|appdata| PathBuf::from(appdata).join("com.frameflow.desktop"));
    }
    #[cfg(not(windows))]
    {
        None
    }
}

fn default_app_workspace() -> PathBuf {
    #[cfg(windows)]
    {
        if let Ok(appdata) = std::env::var("APPDATA") {
            let new_workspace = PathBuf::from(&appdata).join("top.pengtao666.xiaoya").join("workspace");
            if !new_workspace.exists() {
                let legacy_workspace = PathBuf::from(&appdata).join("com.frameflow.desktop").join("workspace");
                if legacy_workspace.is_dir() {
                    return legacy_workspace;
                }
            }
            return new_workspace;
        }
    }
    std::env::current_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("frameflow-workspace")
}

fn mcp_workspace(args: &[String]) -> Result<PathBuf, String> {
    let mut index = 0;
    while index < args.len() {
        if args[index] == "--workspace" {
            let value = args
                .get(index + 1)
                .ok_or_else(|| "--workspace 缺少目录参数".to_string())?;
            return Ok(PathBuf::from(value));
        }
        if let Some(value) = args[index].strip_prefix("--workspace=") {
            if value.is_empty() {
                return Err("--workspace 缺少目录参数".to_string());
            }
            return Ok(PathBuf::from(value));
        }
        index += 1;
    }
    if let Ok(raw) = std::env::var("FRAMEFLOW_WORKSPACE") {
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            return Ok(PathBuf::from(trimmed));
        }
    }
    Ok(default_app_workspace())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let _ = tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("warn")),
        )
        .with_writer(std::io::stderr)
        .try_init();

    // Headless stdio MCP mode for MCP clients. This is the same executable as
    // the desktop window, but no window or webview is created in this branch.
    if is_mcp_serve(&args) {
        let workspace = match mcp_workspace(&args) {
            Ok(path) => path,
            Err(err) => {
                eprintln!("{err}");
                std::process::exit(2);
            }
        };
        if let Err(err) = prepare_workspace(&workspace) {
            eprintln!("无法准备工作区 {}：{err}", workspace.display());
            std::process::exit(2);
        }
        let service = match StudioService::open(&workspace) {
            Ok(service) => Arc::new(service),
            Err(err) => {
                eprintln!("无法打开工作区 {}：{err}", workspace.display());
                std::process::exit(2);
            }
        };
        if let Err(err) = tauri::async_runtime::block_on(frameflow_mcp::serve_mcp(service)) {
            eprintln!("MCP 服务出错：{err}");
            std::process::exit(1);
        }
        return;
    }

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let handle = app.handle().clone();
            app.manage(updates::UpdateRuntime::default());
            let root = resolve_workspace(&handle);
            if let Err(err) = prepare_workspace(&root) {
                eprintln!("无法准备工作区 {}：{err}", root.display());
                return Err(err);
            }
            let service = Arc::new(tokio::sync::OnceCell::new());
            let service_for_init = Arc::clone(&service);
            let workspace_for_init = root.clone();
            app.manage(AppState {
                service,
                workspace: root,
            });
            // Start loading the workspace before the frontend asks for data,
            // without making the webview wait for FFmpeg/FFprobe discovery.
            tauri::async_runtime::spawn(async move {
                match ensure_service(&service_for_init, &workspace_for_init).await {
                    Ok(service) => {
                        // Keep the promise made by the AI 委托 screen: while the
                        // desktop app is running, active mandates advance on a
                        // new local day and recover interrupted work. The tick
                        // never retries a failed step or a gate; those still
                        // require an explicit operator decision.
                        tokio::time::sleep(std::time::Duration::from_secs(3)).await;
                        loop {
                            if let Err(err) = service.tick_mandates().await {
                                tracing::warn!(code = err.code(), "后台委托检查未完成");
                            }
                            // Resume persisted generation jobs by polling their
                            // remote task id only (never re-submitting a paid
                            // task). Orphaned submissions become outcome_unknown.
                            service.tick_generation_jobs();
                            tokio::time::sleep(std::time::Duration::from_secs(30)).await;
                        }
                    }
                    Err(err) => tracing::error!(error = %err, "打开工作区失败"),
                }
            });
            Ok(())
        })
        .register_uri_scheme_protocol("ff", |ctx, request| {
            let state = ctx.app_handle().state::<AppState>();
            let method = request.method().as_str().to_string();
            let path_and_query = request
                .uri()
                .path_and_query()
                .map(|pq| pq.as_str().to_string())
                .unwrap_or_else(|| "/".to_string());
            let range = request
                .headers()
                .get(header::RANGE)
                .and_then(|value| value.to_str().ok())
                .map(str::to_string);
            let service = match tauri::async_runtime::block_on(ensure_service(
                &state.service,
                &state.workspace,
            )) {
                Ok(service) => service,
                Err(err) => return protocol_error(&err),
            };
            let result = tauri::async_runtime::block_on(frameflow_bridge::dispatch(
                &service,
                &method,
                &path_and_query,
                None,
                range.as_deref(),
            ));
            match result {
                Ok(BridgeOutput::File(file)) => protocol_response(file),
                Ok(BridgeOutput::Json(_)) => protocol_error(&FrameError::NotFound(
                    "ff:// 只提供项目文件、素材缩略图和试听音频。".into(),
                )),
                Err(err) => protocol_error(&err),
            }
        })
        .invoke_handler(tauri::generate_handler![
            api_call,
            workspace_info,
            choose_workspace,
            save_project_file,
            open_external,
            open_project_file,
            updates::update_current,
            updates::update_check,
            updates::update_progress,
            updates::update_install
        ])
        .run(tauri::generate_context!())
        .expect("error while running 小芽");
}

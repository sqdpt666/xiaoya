//! Test-only helper for `scripts/mcp_smoke.py`.
//!
//! Account registration and human review are deliberately *not* MCP tools.
//! Before the desktop-only refactor the smoke test borrowed the old CLI for
//! those two local-operator steps. This tiny binary keeps that black-box test
//! runnable without restoring a product CLI: it is not bundled by Tauri and is
//! not documented as a user-facing entry point.

use frameflow_app::{AddAccountRequest, StudioService};
use frameflow_core::config::AppConfig;
use frameflow_core::models::{HumanDecision, Source};
use serde_json::json;
use std::path::PathBuf;
use std::sync::Arc;

fn usage() -> ! {
    eprintln!(
        "test-only helper for scripts/mcp_smoke.py:\n  \
         frameflow-testkit [--workspace DIR] account add <name> [--id ID] [--external-id ID]\n  \
         frameflow-testkit [--workspace DIR] review approve <project> [--reviewer NAME] [--note TEXT]\n  \
         frameflow-testkit [--workspace DIR] script set-sources <project> <sources.json>\n  \
         frameflow-testkit [--workspace DIR] api <METHOD> <PATH> [JSON_BODY]"
    );
    std::process::exit(2);
}

fn option_value(args: &[&str], name: &str) -> Option<String> {
    let mut index = 0;
    while index < args.len() {
        if args[index] == name {
            return args.get(index + 1).map(|value| value.to_string());
        }
        index += 1;
    }
    None
}

fn open_service(workspace: Option<PathBuf>) -> Arc<StudioService> {
    let root = workspace
        .or_else(|| std::env::var("FRAMEFLOW_WORKSPACE").ok().map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("."));
    if let Err(err) = std::fs::create_dir_all(&root) {
        eprintln!("cannot create workspace {}: {err}", root.display());
        std::process::exit(1);
    }
    let config = root.join("config.toml");
    if !config.exists() {
        if let Err(err) = AppConfig::default().save(&config) {
            eprintln!("cannot initialize workspace {}: {err}", root.display());
            std::process::exit(1);
        }
    }
    match StudioService::open(&root) {
        Ok(service) => Arc::new(service),
        Err(err) => {
            eprintln!("cannot open workspace {}: {err}", root.display());
            std::process::exit(1);
        }
    }
}

/// Test-only bridge for sourced fixtures: replace script.sources with a JSON
/// array of Source objects, using the same validation as a manual script edit.
fn set_script_sources(
    service: &StudioService,
    project_id: &str,
    sources_file: &str,
) -> Result<frameflow_core::models::Project, String> {
    let mut project = service.load_project(project_id).map_err(|e| e.to_string())?;
    let mut script = project
        .script
        .take()
        .ok_or_else(|| "project has no script yet".to_string())?;
    let raw = std::fs::read_to_string(sources_file).map_err(|e| e.to_string())?;
    script.sources = serde_json::from_str::<Vec<Source>>(&raw).map_err(|e| e.to_string())?;
    service.update_script(project_id, script).map_err(|e| e.to_string())
}

#[tokio::main]
async fn main() {
    let raw: Vec<String> = std::env::args().skip(1).collect();
    let mut workspace: Option<PathBuf> = None;
    let mut args: Vec<String> = Vec::new();
    let mut index = 0;
    while index < raw.len() {
        match raw[index].as_str() {
            "--workspace" => {
                let Some(value) = raw.get(index + 1) else {
                    usage()
                };
                workspace = Some(PathBuf::from(value));
                index += 2;
            }
            "--json" => index += 1,
            _ => {
                args.push(raw[index].clone());
                index += 1;
            }
        }
    }
    if args.is_empty() {
        usage();
    }

    let service = open_service(workspace);
    let output = match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["account", "add", name, rest @ ..] => {
            let request = AddAccountRequest {
                display_name: name.to_string(),
                external_id: option_value(rest, "--external-id"),
                account_id: option_value(rest, "--id"),
            };
            match service.add_account(request) {
                Ok(account) => json!({"account": account}),
                Err(err) => {
                    eprintln!("account add failed: {err}");
                    std::process::exit(1);
                }
            }
        }
        ["review", "approve", project, rest @ ..] => {
            let reviewer = option_value(rest, "--reviewer");
            let note = option_value(rest, "--note");
            match service.submit_human_review(
                project,
                HumanDecision::Approved,
                reviewer.as_deref(),
                note.as_deref(),
            ) {
                Ok(project) => json!({"project": project}),
                Err(err) => {
                    eprintln!("review approve failed: {err}");
                    std::process::exit(1);
                }
            }
        }
        ["script", "set-sources", project, sources_file] => {
            match set_script_sources(&service, project, sources_file) {
                Ok(project) => json!({"project": project}),
                Err(err) => {
                    eprintln!("script set-sources failed: {err}");
                    std::process::exit(1);
                }
            }
        }
        ["api", method, path, rest @ ..] => {
            // Test-only generic bridge call. This keeps black-box tests at the
            // same transport-neutral operation layer the desktop window uses;
            // it is not shipped by Tauri and is not a product CLI.
            let body = match rest {
                [] => None,
                [raw] => match serde_json::from_str::<serde_json::Value>(raw) {
                    Ok(value) => Some(value),
                    Err(err) => {
                        eprintln!("api body is not valid JSON: {err}");
                        std::process::exit(2);
                    }
                },
                _ => usage(),
            };
            match frameflow_bridge::dispatch(&service, &method.to_ascii_uppercase(), path, body, None).await {
                Ok(frameflow_bridge::BridgeOutput::Json(value)) => value,
                Ok(frameflow_bridge::BridgeOutput::File(_)) => {
                    eprintln!("api returned binary output; use a file-aware client for this endpoint");
                    std::process::exit(2);
                }
                Err(err) => {
                    // Keep the machine-readable error shape used by the desktop bridge.
                    let value = json!({"error": {"code": err.code(), "message": err.to_string()}});
                    println!("{value}");
                    std::process::exit(1);
                }
            }
        }
        _ => usage(),
    };
    println!("{}", output);
}

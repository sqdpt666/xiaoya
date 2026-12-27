use frameflow_core::models::Visibility;
use serde_json::Value;
use std::path::{Path, PathBuf};

/// The frozen input handed to one publishing attempt.
#[derive(Debug, Clone)]
pub struct PublishInput {
    pub video: PathBuf,
    pub cover: Option<PathBuf>,
    pub title: String,
    pub description: String,
    pub tags: Vec<String>,
    pub visibility: Visibility,
    /// IDs returned by an earlier upload attempt. Adapters must reuse them
    /// instead of uploading the same media again.
    pub video_media_id: Option<String>,
    pub cover_media_id: Option<String>,
}

/// Invocation context for bridges that need stable IDs or the workspace path.
pub struct PublishContext<'a> {
    pub publication_id: &'a str,
    pub project_id: &'a str,
    pub workspace_root: &'a Path,
}

/// A normalized result. `Submitted` never means "publicly visible"; it means
/// the platform accepted the submission. Visibility must be checked later.
#[derive(Debug, Clone)]
pub enum PublishAttempt {
    DryRun {
        summary: String,
    },
    Submitted {
        remote_id: Option<String>,
        url: Option<String>,
        raw: Value,
        video_media_id: Option<String>,
        cover_media_id: Option<String>,
    },
    Failed {
        message: String,
        raw: Option<Value>,
        video_media_id: Option<String>,
        cover_media_id: Option<String>,
    },
    NeedsAuth {
        message: String,
    },
    OutcomeUnknown {
        message: String,
        raw: Option<Value>,
        video_media_id: Option<String>,
        cover_media_id: Option<String>,
    },
}

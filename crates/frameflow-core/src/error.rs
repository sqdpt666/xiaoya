use std::fmt;

/// One error type crosses every layer. The `code()` values are stable enough for
/// CLI/API/MCP clients to branch on without parsing human-readable messages.
#[derive(Debug, thiserror::Error)]
pub enum FrameError {
    #[error("I/O 错误：{0}")]
    Io(#[from] std::io::Error),

    #[error("JSON 错误：{0}")]
    Json(#[from] serde_json::Error),

    #[error("数据库错误：{0}")]
    Database(#[from] rusqlite::Error),

    #[error("输入无效：{0}")]
    Validation(String),

    #[error("找不到：{0}")]
    NotFound(String),

    #[error("状态冲突：{0}")]
    Conflict(String),

    #[error("能力不可用：{0}")]
    Capability(String),

    #[error("操作被策略阻止：{0}")]
    PermissionDenied(String),

    #[error("外部服务错误：{0}")]
    External(String),
}

pub type Result<T> = std::result::Result<T, FrameError>;

impl FrameError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Io(_) => "IO_ERROR",
            Self::Json(_) => "JSON_ERROR",
            Self::Database(_) => "DATABASE_ERROR",
            Self::Validation(_) => "VALIDATION_ERROR",
            Self::NotFound(_) => "NOT_FOUND",
            Self::Conflict(_) => "CONFLICT",
            Self::Capability(_) => "CAPABILITY_UNAVAILABLE",
            Self::PermissionDenied(_) => "PERMISSION_DENIED",
            Self::External(_) => "EXTERNAL_ERROR",
        }
    }
}

/// Add context without losing the typed error code of the original failure.
pub trait ResultExt<T> {
    fn context(self, context: impl fmt::Display) -> Result<T>;
}

impl<T> ResultExt<T> for Result<T> {
    fn context(self, context: impl fmt::Display) -> Result<T> {
        self.map_err(|err| match err {
            FrameError::Io(message) => FrameError::Io(std::io::Error::new(
                message.kind(),
                format!("{context}：{message}"),
            )),
            FrameError::Validation(message) => {
                FrameError::Validation(format!("{context}：{message}"))
            }
            FrameError::NotFound(message) => FrameError::NotFound(format!("{context}：{message}")),
            FrameError::Conflict(message) => FrameError::Conflict(format!("{context}：{message}")),
            FrameError::Capability(message) => {
                FrameError::Capability(format!("{context}：{message}"))
            }
            FrameError::PermissionDenied(message) => {
                FrameError::PermissionDenied(format!("{context}：{message}"))
            }
            FrameError::External(message) => FrameError::External(format!("{context}：{message}")),
            other => other,
        })
    }
}

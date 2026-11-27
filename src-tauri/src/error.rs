use serde::Serialize;
use thiserror::Error;

/// Typed application error returned across services, repositories, and Tauri IPC commands.
#[derive(Debug, Error)]
pub enum AppError {
    #[error("Validation error: {0}")]
    Validation(String),

    #[error("Not found: {0}")]
    NotFound(String),

    #[error("Conflict: {0}")]
    Conflict(String),

    #[error("Category has assigned agents: {0}")]
    CategoryInUse(String),

    #[error("Database error: {0}")]
    Database(#[from] rusqlite::Error),

    #[error("Filesystem error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Browser engine error: {0}")]
    Browser(String),

    #[error("Security policy violation: {0}")]
    Security(String),

    #[error("Internal error: {0}")]
    Internal(String),
}

/// Serialized IPC error payload exposed to the trusted frontend.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SerializableError {
    pub code: &'static str,
    pub message: String,
}

impl AppError {
    pub fn code(&self) -> &'static str {
        match self {
            AppError::Validation(_) => "VALIDATION_ERROR",
            AppError::NotFound(_) => "NOT_FOUND",
            AppError::Conflict(_) => "CONFLICT",
            AppError::CategoryInUse(_) => "CATEGORY_IN_USE",
            AppError::Database(_) => "DATABASE_ERROR",
            AppError::Io(_) => "IO_ERROR",
            AppError::Browser(_) => "BROWSER_ERROR",
            AppError::Security(_) => "SECURITY_ERROR",
            AppError::Internal(_) => "INTERNAL_ERROR",
        }
    }
}

impl Serialize for AppError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        SerializableError {
            code: self.code(),
            message: self.to_string(),
        }
        .serialize(serializer)
    }
}

pub type AppResult<T> = Result<T, AppError>;

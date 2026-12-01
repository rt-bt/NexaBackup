use thiserror::Error;

#[derive(Debug, Error)]
pub enum NexaError {
    #[error("Database error: {0}")]
    Database(String),

    #[error("I/O error on '{path}': {message}")]
    Io { path: String, message: String },

    #[error("Permission denied for '{0}'")]
    PermissionDenied(String),

    #[error("Source not found: '{0}'")]
    SourceNotFound(String),

    #[error("Destination unavailable: '{0}'")]
    DestinationUnavailable(String),

    #[error("Hash verification mismatch for '{path}': expected {expected}, got {actual}")]
    HashMismatch {
        path: String,
        expected: String,
        actual: String,
    },

    #[error("Job '{0}' was cancelled")]
    Cancelled(String),

    #[error("Job '{0}' not found")]
    JobNotFound(String),

    #[error("Invalid configuration: {0}")]
    InvalidConfig(String),

    #[error("Platform error: {0}")]
    Platform(String),
}

pub type Result<T> = std::result::Result<T, NexaError>;

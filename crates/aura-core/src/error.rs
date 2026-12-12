use thiserror::Error;

/// Core domain and infrastructure errors for AURA Desktop.
#[derive(Debug, Error)]
pub enum AuraError {
    #[error("configuration error: {0}")]
    Config(String),

    #[error("invalid path: {0}")]
    InvalidPath(String),

    #[error("serialization error: {0}")]
    Serialization(String),

    #[error("i/o error: {0}")]
    Io(#[from] std::io::Error),

    #[error("platform error: {0}")]
    Platform(String),

    #[error("launch error: {0}")]
    Launch(String),
}

pub type Result<T> = std::result::Result<T, AuraError>;

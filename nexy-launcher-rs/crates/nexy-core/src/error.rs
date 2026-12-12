//! Error types for NexyLauncher.

use thiserror::Error;

#[derive(Error, Debug)]
pub enum NexyError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Serialization error: {0}")]
    Serde(#[from] serde_json::Error),

    #[error("HTTP error: {0}")]
    Http(String),

    #[error("Invalid UUID: {0}")]
    Uuid(#[from] uuid::Error),

    #[error("Java not found: {0}")]
    JavaNotFound(String),

    #[error("Invalid version manifest: {0}")]
    VersionManifest(String),

    #[error("Instance not found: {0}")]
    InstanceNotFound(String),

    #[error("Account not found: {0}")]
    AccountNotFound(String),

    #[error("Mod not found: {0}")]
    ModNotFound(String),

    #[error("Server not found: {0}")]
    ServerNotFound(String),

    #[error("Authentication failed: {0}")]
    AuthFailed(String),

    #[error("Download failed: {0}")]
    DownloadFailed(String),

    #[error("Integrity check failed: {0}")]
    IntegrityCheckFailed(String),

    #[error("Process launch failed: {0}")]
    LaunchFailed(String),

    #[error("Invalid configuration: {0}")]
    InvalidConfig(String),

    #[error("Modrinth API error: {0}")]
    ModrinthApi(String),

    #[error("CurseForge API error: {0}")]
    CurseForgeApi(String),

    #[error("Microsoft auth error: {0}")]
    MicrosoftAuth(String),

    #[error("File system watch error: {0}")]
    WatchError(String),

    #[error("Other: {0}")]
    Other(String),
}

pub type Result<T> = std::result::Result<T, NexyError>;

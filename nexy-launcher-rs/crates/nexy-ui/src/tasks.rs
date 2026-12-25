//! Messages sent from background tasks back to the UI.

use nexy_accounts::DeviceCode;
use nexy_core::account::Account;
use nexy_core::instance::Instance;
use nexy_core::mod_::{Mod, ModSearchResult};
use nexy_core::server::ServerStatus;
use nexy_core::JavaInstallation;
use nexy_minecraft::version::VersionManifestEntry;
use nexy_mods::ModrinthProjectType;
use std::path::PathBuf;
use uuid::Uuid;

/// Result of a background operation.
pub enum TaskResult {
    Status(String),
    Progress(String),
    Error(String),
    Accounts(Vec<Account>),
    AccountUpdated(Box<Account>),
    DeviceCode(DeviceCode),
    LoginOk(Box<Account>),
    LoginFailed(String),
    JavaDetected(Option<JavaInstallation>),
    ServersPinged(Vec<(Uuid, ServerStatus)>),
    ModsScanned(Vec<Mod>),
    ModSearch {
        request_id: u64,
        project_type: ModrinthProjectType,
        results: Vec<ModSearchResult>,
    },
    ModInstalled(String),
    ContentPackInstalled(String),
    PerformanceBundleInstalled(String),
    LoaderVersion {
        request_id: u64,
        version: String,
    },
    LoaderVersions {
        request_id: u64,
        versions: Vec<String>,
    },
    LoaderVersionsFailed {
        request_id: u64,
        message: String,
    },
    InstanceLoaderVersion {
        instance_id: Uuid,
        loader_version: String,
    },
    ConsoleLine(String),
    LogUploaded(String),
    AiReply(String),
    ModUpdates(std::collections::HashMap<String, String>),
    SkinLoaded(Uuid, Vec<u8>),
    RemoteImageLoaded(String, Option<Vec<u8>>),
    UpdateAvailable(String),
    InstanceImported(Box<Instance>),
    DataDirChanged(Result<(), String>),
    WorldsBackedUp(Option<PathBuf>),
    Versions(Vec<VersionManifestEntry>),
    LaunchFinished {
        success: bool,
        message: String,
        elapsed_seconds: u64,
    },
    LocalJarDownloaded(String),
    LocalServerStarted(String),
    LocalServerStopped(String),
}

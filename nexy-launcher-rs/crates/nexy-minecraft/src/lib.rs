//! Minecraft version management and launching.

pub mod arguments;
pub mod assets;
pub mod backup;
pub mod install;
pub mod java_resolver;
pub mod launcher;
pub mod loader;
pub mod version;

pub use arguments::{ArgumentContext, ArgumentParser};
pub use assets::AssetIndex;
pub use backup::backup_worlds;
pub use install::{safe_version_id, PreparedVersion, VersionInstaller};
pub use java_resolver::{download_jre, JavaResolution, JavaResolver};
pub use launcher::{launch_minecraft, launch_minecraft_sync, LaunchConfig, LaunchResult};
pub use loader::{
    available_loader_versions, latest_loader_version, loader_version_id, LoaderInstallOutcome,
    LoaderInstaller,
};
pub use version::{Version, VersionLibrary, VersionLogging, VersionManifest, VersionType};

use nexy_core::error::Result;
use nexy_core::{
    account::PublicAccount, Instance, JavaArchitecture, JavaInstallation, JavaVersion,
};

/// High-level function to prepare and launch a Minecraft instance.
pub async fn prepare_and_launch(
    instance: &Instance,
    java: &JavaInstallation,
    settings: &nexy_core::Settings,
    account: &PublicAccount,
) -> Result<LaunchResult> {
    let config = LaunchConfig::prepare(instance, java, settings, account, |_| {}).await?;
    launch_minecraft(config).await
}

/// Resolves the best Java installation for an instance.
pub fn resolve_java_for_instance<'a>(
    instance: &'a Instance,
    available_java: &'a [JavaInstallation],
) -> Option<&'a JavaInstallation> {
    let required = JavaVersion::recommended_for_minecraft(&instance.version);
    available_java
        .iter()
        .find(|j| j.version == required && j.architecture == JavaArchitecture::X64)
        .or_else(|| {
            available_java
                .iter()
                .find(|j| j.version.major() >= required.major())
        })
}

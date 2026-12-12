//! Mod management for NexyLauncher.
//!
//! Covers searching and downloading from Modrinth and CurseForge, reading
//! metadata out of `.jar` files, scanning an instance's `mods/` folder and
//! installing files with hash verification.

pub mod content;
pub mod curseforge;
pub mod installer;
pub mod jar;
pub mod modrinth;
pub mod scanner;

pub use content::{ContentPackManager, ContentPackType, InstalledContentPack};
pub use curseforge::CurseForgeClient;
pub use installer::{InstalledMod, ModInstaller};
pub use jar::{read_mod_metadata, JarMetadata};
pub use modrinth::{ModrinthClient, ModrinthProjectType, ModrinthSort};
pub use scanner::{ModScanner, ScanSummary};

use nexy_core::error::NexyError;

/// Maps a `reqwest` transport error into the launcher error type.
pub(crate) fn http_error(context: &str, error: reqwest::Error) -> NexyError {
    NexyError::Http(format!("{context}: {error}"))
}

/// Maps a response body failure into the launcher error type.
pub(crate) fn body_error(context: &str, error: reqwest::Error) -> NexyError {
    NexyError::Other(format!("{context}: respuesta inválida ({error})"))
}

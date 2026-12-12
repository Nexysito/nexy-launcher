//! Core domain types for NexyLauncher.

pub mod account;
pub mod error;
pub mod instance;
pub mod java;
pub mod mod_;
pub mod server;
pub mod settings;

pub use account::{Account, AccountType, MicrosoftAccount, OfflineAccount};
pub use instance::{
    Instance, InstanceIcon, InstanceLoader, InstanceSettings, MemorySettings, ResolutionSettings,
};
pub use java::{JavaArchitecture, JavaInstallation, JavaVersion};
pub use mod_::{Mod, ModLoader, ModMetadata, ModSide, ModSource};
pub use server::{Server, ServerStatus, ServerType};
pub use settings::Settings;

use directories::ProjectDirs;
use once_cell::sync::Lazy;
use std::path::{Path, PathBuf};

/// Stable per-user configuration directory.
///
/// This location never changes, even when the user moves the data directory,
/// so it is safe to store the pointer to the selected data folder here.
pub fn config_dir() -> Option<PathBuf> {
    ProjectDirs::from("com", "nexysito", "NexyLauncher").map(|dirs| dirs.config_dir().to_path_buf())
}

/// File that remembers the data directory chosen by the user.
pub fn data_location_file() -> Option<PathBuf> {
    config_dir().map(|dir| dir.join("data-location.txt"))
}

/// Returns the data directory explicitly saved by the user, if any.
pub fn saved_data_location() -> Option<PathBuf> {
    let raw = std::fs::read_to_string(data_location_file()?).ok()?;
    let path = raw.trim();
    if path.is_empty() {
        None
    } else {
        Some(PathBuf::from(path))
    }
}

/// Persists the data directory chosen by the user.
///
/// Passing `None` removes the override and restores the default location.
pub fn set_data_location(path: Option<&Path>) -> std::io::Result<()> {
    let file = data_location_file().ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "no se pudo resolver el directorio de configuración",
        )
    })?;
    match path {
        Some(path) => {
            std::fs::create_dir_all(path)?;
            if let Some(parent) = file.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(file, path.display().to_string())
        }
        None => match std::fs::remove_file(file) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(error),
        },
    }
}

/// Platform default data directory used when no override is configured.
pub fn default_data_dir() -> PathBuf {
    ProjectDirs::from("com", "nexysito", "NexyLauncher")
        .map(|dirs| dirs.data_dir().to_path_buf())
        .unwrap_or_else(|| PathBuf::from("data"))
}

/// Global data directory for the application.
///
/// Resolution order:
/// 1. `NEXY_USER_DATA` environment variable (tests / advanced overrides).
/// 2. The directory saved from the launcher settings (survives updates).
/// 3. A portable `data/` folder next to the executable or working directory.
/// 4. The platform default data directory.
pub static DATA_DIR: Lazy<PathBuf> = Lazy::new(|| {
    if let Ok(dir) = std::env::var("NEXY_USER_DATA") {
        if !dir.trim().is_empty() {
            return PathBuf::from(dir);
        }
    }

    if let Some(saved) = saved_data_location() {
        match std::fs::create_dir_all(&saved) {
            Ok(()) => return saved,
            Err(error) => {
                eprintln!(
                    "No se pudo usar la carpeta de datos configurada ({}): {error}. Se usará la predeterminada.",
                    saved.display()
                );
            }
        }
    }

    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            let portable = parent.join("data");
            if portable.is_dir() {
                return portable;
            }
        }
    }

    if let Ok(cwd) = std::env::current_dir() {
        let portable = cwd.join("data");
        if portable.is_dir() {
            return portable;
        }
    }

    default_data_dir()
});

/// Returns the path to the instances directory.
pub fn instances_dir() -> PathBuf {
    DATA_DIR.join("instances")
}

/// Returns the path to the Java installations directory.
pub fn java_dir() -> PathBuf {
    DATA_DIR.join("java")
}

/// Returns the path to the mods cache directory.
pub fn mods_cache_dir() -> PathBuf {
    DATA_DIR.join("mods-cache")
}

/// Returns the path to the versions cache directory.
pub fn versions_cache_dir() -> PathBuf {
    DATA_DIR.join("versions-cache")
}

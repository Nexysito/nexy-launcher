//! Filesystem paths used by the launcher.

use std::path::{Path, PathBuf};

/// Directory layout of the launcher data.
#[derive(Debug, Clone)]
pub struct DataPaths {
    pub root: PathBuf,
}

impl DataPaths {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn settings(&self) -> PathBuf {
        self.root.join("settings.json")
    }

    pub fn accounts(&self) -> PathBuf {
        self.root.join("accounts.json")
    }

    pub fn servers(&self) -> PathBuf {
        self.root.join("servers.json")
    }

    pub fn local_servers(&self) -> PathBuf {
        self.root.join("local-servers.json")
    }

    pub fn window_state(&self) -> PathBuf {
        self.root.join("window-state.json")
    }

    pub fn instances(&self) -> PathBuf {
        self.root.join("instances")
    }

    pub fn java(&self) -> PathBuf {
        self.root.join("java")
    }

    pub fn assets(&self) -> PathBuf {
        self.root.join("assets")
    }

    pub fn libraries(&self) -> PathBuf {
        self.root.join("libraries")
    }

    pub fn versions(&self) -> PathBuf {
        self.root.join("versions")
    }

    pub fn logs(&self) -> PathBuf {
        self.root.join("logs")
    }

    pub fn backups(&self) -> PathBuf {
        self.root.join("backups")
    }

    pub fn ensure(&self) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.root)?;
        std::fs::create_dir_all(self.instances())?;
        std::fs::create_dir_all(self.java())?;
        std::fs::create_dir_all(self.logs())?;
        Ok(())
    }
}

/// Resolves the data directory.
///
/// Priority:
/// 1. The explicit path passed by the caller.
/// 2. `NEXY_USER_DATA` environment variable.
/// 3. The folder selected by the user in Settings (persisted outside the data
///    folder, so it survives launcher updates).
/// 4. Portable `data/` folder next to the executable, if it exists.
/// 5. The platform data directory (`%APPDATA%\NexyLauncher` on Windows).
pub fn resolve_data_directory(explicit: Option<&Path>) -> DataPaths {
    if let Some(dir) = explicit {
        return DataPaths::new(dir);
    }

    DataPaths::new(nexy_core::DATA_DIR.clone())
}

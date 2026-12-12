//! JSON persistence with atomic writes.

use crate::paths::DataPaths;
use crate::LoadedState;
use nexy_core::{Account, Instance, Server, Settings};
use std::path::Path;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum StoreError {
    #[error("No se pudo leer {path}: {source}")]
    Read {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("No se pudo escribir {path}: {source}")]
    Write {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("JSON inválido en {path}: {source}")]
    Parse {
        path: String,
        #[source]
        source: serde_json::Error,
    },
    #[error("JSON inválido al serializar {path}: {source}")]
    Serialize {
        path: String,
        #[source]
        source: serde_json::Error,
    },
}

pub type Result<T> = std::result::Result<T, StoreError>;

/// Reads and writes the launcher's JSON files.
#[derive(Debug, Clone)]
pub struct DataStore {
    pub paths: DataPaths,
}

impl DataStore {
    pub fn new(paths: DataPaths) -> Self {
        Self { paths }
    }

    /// Loads every known file, falling back to defaults when a file is missing.
    pub fn load_all(&self) -> LoadedState {
        let settings = self.load_settings();
        let accounts = self.load_accounts();
        let servers = self.load_servers();
        let instances = settings.instances.clone();
        LoadedState {
            settings,
            accounts,
            servers,
            instances,
        }
    }

    pub fn load_settings(&self) -> Settings {
        self.read_json(&self.paths.settings()).unwrap_or_default()
    }

    pub fn save_settings(&self, settings: &Settings) -> Result<()> {
        self.write_json(&self.paths.settings(), settings)
    }

    pub fn load_accounts(&self) -> Vec<Account> {
        self.read_json(&self.paths.accounts()).unwrap_or_default()
    }

    pub fn save_accounts(&self, accounts: &[Account]) -> Result<()> {
        self.write_json(&self.paths.accounts(), accounts)
    }

    pub fn load_servers(&self) -> Vec<Server> {
        let mut servers: Vec<Server> = self.read_json(&self.paths.servers()).unwrap_or_default();
        for server in &mut servers {
            server.normalize();
        }
        servers
    }

    pub fn save_servers(&self, servers: &[Server]) -> Result<()> {
        self.write_json(&self.paths.servers(), servers)
    }

    pub fn load_instances(&self) -> Vec<Instance> {
        self.load_settings().instances
    }

    pub fn save_instances(&self, instances: &[Instance]) -> Result<()> {
        let mut settings = self.load_settings();
        settings.instances = instances.to_vec();
        self.save_settings(&settings)
    }

    fn read_json<T: serde::de::DeserializeOwned>(&self, path: &Path) -> Option<T> {
        let text = std::fs::read_to_string(path).ok()?;
        serde_json::from_str(&text).ok()
    }

    /// Writes JSON through a temporary file so a crash never leaves a
    /// half-written settings file behind.
    fn write_json<T: serde::Serialize + ?Sized>(&self, path: &Path, value: &T) -> Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|source| StoreError::Write {
                path: parent.display().to_string(),
                source,
            })?;
        }

        let json = serde_json::to_string_pretty(value).map_err(|source| StoreError::Serialize {
            path: path.display().to_string(),
            source,
        })?;

        let temp = path.with_extension("json.tmp");
        std::fs::write(&temp, json).map_err(|source| StoreError::Write {
            path: temp.display().to_string(),
            source,
        })?;

        // On Windows rename fails when the target exists, so remove it first.
        if path.exists() {
            std::fs::remove_file(path).map_err(|source| StoreError::Write {
                path: path.display().to_string(),
                source,
            })?;
        }

        std::fs::rename(&temp, path).map_err(|source| StoreError::Write {
            path: path.display().to_string(),
            source,
        })
    }
}

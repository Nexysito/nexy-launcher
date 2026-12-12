//! Persists the user's favourite servers.

use nexy_core::error::Result;
use nexy_core::server::Server;
use std::path::PathBuf;
use uuid::Uuid;

/// JSON-backed store for the server list.
#[derive(Debug, Clone)]
pub struct FavoriteStore {
    path: PathBuf,
}

impl FavoriteStore {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub fn path(&self) -> &PathBuf {
        &self.path
    }

    pub fn load(&self) -> Vec<Server> {
        std::fs::read_to_string(&self.path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, servers: &[Server]) -> Result<()> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let json = serde_json::to_string_pretty(servers)?;
        let temp = self.path.with_extension("json.tmp");
        std::fs::write(&temp, json)?;

        if self.path.exists() {
            std::fs::remove_file(&self.path)?;
        }
        std::fs::rename(&temp, &self.path)?;
        Ok(())
    }

    /// Adds a server, replacing an existing entry with the same address.
    pub fn add(&self, server: Server) -> Result<Vec<Server>> {
        let mut servers = self.load();
        servers.retain(|existing| {
            !(existing.address.eq_ignore_ascii_case(&server.address)
                && existing.port == server.port)
        });
        servers.push(server);
        self.save(&servers)?;
        Ok(servers)
    }

    pub fn remove(&self, id: &Uuid) -> Result<Vec<Server>> {
        let mut servers = self.load();
        servers.retain(|server| server.id != *id);
        self.save(&servers)?;
        Ok(servers)
    }

    pub fn rename(&self, id: &Uuid, name: impl Into<String>) -> Result<Vec<Server>> {
        let mut servers = self.load();
        let name = name.into();
        if let Some(server) = servers.iter_mut().find(|server| server.id == *id) {
            server.name = name;
        }
        self.save(&servers)?;
        Ok(servers)
    }
}

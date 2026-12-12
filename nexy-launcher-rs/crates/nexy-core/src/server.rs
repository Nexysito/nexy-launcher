//! Server management types.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::net::SocketAddr;
use std::path::PathBuf;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Server {
    pub id: Uuid,
    pub name: String,
    pub address: String,
    #[serde(default = "default_port")]
    pub port: u16,
    #[serde(default)]
    pub created_at: DateTime<Utc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>, // base64 encoded
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
}

fn default_port() -> u16 {
    25565
}

impl Server {
    pub fn new(name: String, address: String, port: u16) -> Self {
        Self {
            id: Uuid::new_v4(),
            name,
            address,
            port,
            created_at: Utc::now(),
            icon: None,
            group: None,
        }
    }

    /// Splits an `host:port` address produced by older versions of the
    /// launcher into the separate `address`/`port` fields.
    pub fn normalize(&mut self) {
        if let Some((host, port)) = self.address.rsplit_once(':') {
            if let Ok(port) = port.parse::<u16>() {
                if !host.is_empty() {
                    self.address = host.to_string();
                    self.port = port;
                    return;
                }
            }
        }

        if self.port == 0 {
            self.port = 25565;
        }
    }

    pub fn socket_addr(&self) -> Result<SocketAddr, std::net::AddrParseError> {
        format!("{}:{}", self.address, self.port).parse()
    }

    pub fn display_address(&self) -> String {
        if self.port == 25565 {
            self.address.clone()
        } else {
            format!("{}:{}", self.address, self.port)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerStatus {
    pub online: bool,
    pub motd: Option<String>,
    pub players_online: u32,
    pub players_max: u32,
    pub player_samples: Vec<ServerPlayerSample>,
    pub version: Option<String>,
    pub protocol_version: Option<i32>,
    pub favicon: Option<String>, // base64 encoded
    pub latency_ms: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    pub last_checked: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ServerPlayerSample {
    pub name: String,
    pub uuid: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum ServerType {
    External(ExternalServer),
    Local(LocalServer),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExternalServer {
    pub server: Server,
    #[serde(skip)]
    pub status: Option<ServerStatus>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalServer {
    pub id: Uuid,
    pub name: String,
    pub directory: PathBuf,
    pub version: String,
    pub loader: String,
    pub port: u16,
    pub max_players: u32,
    pub online_mode: bool,
    pub motd: String,
    #[serde(default)]
    pub created_at: DateTime<Utc>,
    #[serde(skip)]
    pub status: Option<LocalServerStatus>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalServerStatus {
    pub running: bool,
    pub pid: Option<u32>,
    pub players_online: u32,
    pub uptime_seconds: Option<u64>,
}

impl LocalServer {
    pub fn new(name: String, directory: PathBuf, version: String, loader: String) -> Self {
        Self {
            id: Uuid::new_v4(),
            name,
            directory,
            version,
            loader,
            port: 25565,
            max_players: 20,
            online_mode: true,
            motd: "A Minecraft Server".to_string(),
            created_at: Utc::now(),
            status: None,
        }
    }

    pub fn server_properties_path(&self) -> PathBuf {
        self.directory.join("server.properties")
    }

    pub fn jar_path(&self) -> PathBuf {
        self.directory.join("server.jar")
    }

    pub fn eula_path(&self) -> PathBuf {
        self.directory.join("eula.txt")
    }
}

pub fn normalize_address(address: &str) -> Option<(String, u16)> {
    let address = address.trim();
    if address.is_empty() {
        return None;
    }

    if let Some((host, port_str)) = address.rsplit_once(':') {
        if let Ok(port) = port_str.parse::<u16>() {
            return Some((host.to_string(), port));
        }
    }

    Some((address.to_string(), 25565))
}

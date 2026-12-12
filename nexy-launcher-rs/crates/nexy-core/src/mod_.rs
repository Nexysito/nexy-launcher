//! Mod management types.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Mod {
    pub file: String,
    pub enabled: bool,
    pub folder: ModFolder,
    pub size: u64,
    pub modified: DateTime<Utc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version_number: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<ModMetadata>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ModFolder {
    Mods,
    Disabled,
}

impl ModFolder {
    pub fn as_str(&self) -> &str {
        match self {
            ModFolder::Mods => "mods",
            ModFolder::Disabled => "desactivados",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModMetadata {
    pub id: String,
    pub name: String,
    pub version: String,
    pub loader: ModLoader,
    pub dependencies: Vec<ModDependency>,
    pub description: Option<String>,
    pub authors: Vec<String>,
    pub license: Option<String>,
    pub client_side: ModSide,
    pub server_side: ModSide,
    pub project_url: Option<String>,
    pub icon_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModDependency {
    pub project_id: String,
    pub version_id: Option<String>,
    pub dependency_type: DependencyType,
    pub version_range: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DependencyType {
    Required,
    Optional,
    Embedded,
    Incompatible,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ModSide {
    Both,
    Client,
    Server,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ModLoader {
    Fabric,
    Forge,
    NeoForge,
    Quilt,
    #[serde(untagged)]
    Other(String),
}

impl ModLoader {
    pub fn as_str(&self) -> &str {
        match self {
            ModLoader::Fabric => "fabric",
            ModLoader::Forge => "forge",
            ModLoader::NeoForge => "neoforge",
            ModLoader::Quilt => "quilt",
            ModLoader::Other(s) => s,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ModSource {
    Modrinth,
    CurseForge,
    Local,
    #[serde(untagged)]
    Other(String),
}

impl ModSource {
    pub fn as_str(&self) -> &str {
        match self {
            ModSource::Modrinth => "modrinth",
            ModSource::CurseForge => "curseforge",
            ModSource::Local => "local",
            ModSource::Other(s) => s,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModSearchResult {
    pub project_id: String,
    pub name: String,
    pub summary: String,
    pub author: String,
    pub categories: Vec<String>,
    pub client_side: ModSide,
    pub server_side: ModSide,
    pub downloads: u64,
    pub follows: u64,
    pub icon_url: Option<String>,
    pub versions: Vec<ModVersionSummary>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModVersionSummary {
    pub version_id: String,
    pub version_number: String,
    pub loaders: Vec<ModLoader>,
    pub game_versions: Vec<String>,
    pub file_name: String,
    pub file_size: u64,
    pub file_url: String,
    pub file_hashes: ModFileHashes,
    pub release_type: ReleaseType,
    pub released_at: DateTime<Utc>,
    pub dependencies: Vec<ModDependency>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModFileHashes {
    pub sha1: Option<String>,
    pub sha256: Option<String>,
    pub sha512: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReleaseType {
    Release,
    Beta,
    Alpha,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModUpdateInfo {
    pub current_file: String,
    pub current_version: String,
    pub new_version: ModVersionSummary,
    pub is_required_dependency: bool,
}

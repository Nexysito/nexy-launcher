//! Instance management types.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum InstanceLoader {
    Vanilla,
    Fabric,
    Forge,
    NeoForge,
    Quilt,
    #[serde(untagged)]
    Custom(String),
}

impl InstanceLoader {
    pub fn as_str(&self) -> &str {
        match self {
            InstanceLoader::Vanilla => "vanilla",
            InstanceLoader::Fabric => "fabric",
            InstanceLoader::Forge => "forge",
            InstanceLoader::NeoForge => "neoforge",
            InstanceLoader::Quilt => "quilt",
            InstanceLoader::Custom(s) => s,
        }
    }

    pub fn display_name(&self) -> &str {
        match self {
            InstanceLoader::Vanilla => "Vanilla",
            InstanceLoader::Fabric => "Fabric",
            InstanceLoader::Forge => "Forge",
            InstanceLoader::NeoForge => "NeoForge",
            InstanceLoader::Quilt => "Quilt",
            InstanceLoader::Custom(s) => s,
        }
    }

    pub fn requires_loader_version(&self) -> bool {
        !matches!(self, InstanceLoader::Vanilla)
    }
}

impl std::fmt::Display for InstanceLoader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

impl std::str::FromStr for InstanceLoader {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(match s.to_lowercase().as_str() {
            "vanilla" => InstanceLoader::Vanilla,
            "fabric" => InstanceLoader::Fabric,
            "forge" => InstanceLoader::Forge,
            "neoforge" => InstanceLoader::NeoForge,
            "quilt" => InstanceLoader::Quilt,
            _ => InstanceLoader::Custom(s.to_string()),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstanceSettings {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub memory: Option<MemorySettings>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resolution: Option<ResolutionSettings>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub java_path: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub jvm_args: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub game_args: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub minimize_on_launch: Option<bool>,
}

impl Default for InstanceSettings {
    fn default() -> Self {
        Self {
            memory: None,
            resolution: None,
            java_path: None,
            jvm_args: None,
            game_args: None,
            minimize_on_launch: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MemorySettings {
    pub min: u32,
    pub max: u32,
}

impl Default for MemorySettings {
    fn default() -> Self {
        Self { min: 2, max: 4 }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResolutionSettings {
    pub width: u32,
    pub height: u32,
    pub fullscreen: bool,
}

impl Default for ResolutionSettings {
    fn default() -> Self {
        Self {
            width: 1280,
            height: 720,
            fullscreen: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InstanceIcon {
    pub path: PathBuf,
    pub auto: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Instance {
    pub id: Uuid,
    pub name: String,
    pub game_root: PathBuf,
    pub created_at: DateTime<Utc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_played_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub total_playtime_seconds: u64,
    pub version: String,
    pub loader: InstanceLoader,
    #[serde(skip_serializing_if = "String::is_empty", default)]
    pub loader_version: String,
    #[serde(skip_serializing_if = "String::is_empty", default)]
    pub description: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<InstanceIcon>,
    #[serde(skip_serializing_if = "String::is_empty", default)]
    pub cover: String,
    #[serde(default)]
    pub icon_auto: bool,
    #[serde(default)]
    pub updated_at: DateTime<Utc>,
    #[serde(default)]
    pub settings: InstanceSettings,
}

impl Instance {
    pub fn new(name: String, game_root: PathBuf, version: String, loader: InstanceLoader) -> Self {
        let now = Utc::now();
        Self {
            id: Uuid::new_v4(),
            name,
            game_root,
            created_at: now,
            last_played_at: None,
            total_playtime_seconds: 0,
            version,
            loader,
            loader_version: String::new(),
            description: String::new(),
            icon: None,
            cover: String::new(),
            icon_auto: false,
            updated_at: now,
            settings: InstanceSettings::default(),
        }
    }

    pub fn mods_dir(&self) -> PathBuf {
        self.game_root.join("mods")
    }

    pub fn saves_dir(&self) -> PathBuf {
        self.game_root.join("saves")
    }

    pub fn logs_dir(&self) -> PathBuf {
        self.game_root.join("logs")
    }

    pub fn versions_dir(&self) -> PathBuf {
        self.game_root.join("versions")
    }

    pub fn resource_packs_dir(&self) -> PathBuf {
        self.game_root.join("resourcepacks")
    }

    pub fn shader_packs_dir(&self) -> PathBuf {
        self.game_root.join("shaderpacks")
    }

    pub fn screenshots_dir(&self) -> PathBuf {
        self.game_root.join("screenshots")
    }

    pub fn metadata_file(&self) -> PathBuf {
        self.game_root.join(".nexy-instance.json")
    }

    pub fn mod_index_file(&self) -> PathBuf {
        self.game_root.join(".nexy").join("mods.json")
    }

    pub fn is_valid(&self) -> bool {
        self.game_root.exists() && self.game_root.is_dir()
    }
}

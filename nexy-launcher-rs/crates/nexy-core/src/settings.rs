use crate::instance::{Instance, MemorySettings, ResolutionSettings};
/// Application settings.
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use uuid::Uuid;

/// Theme enum for NexyLauncher appearance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Theme {
    Violet,
    Emerald,
    Amber,
    Azure,
    Rose,
    Dark,
    Light,
    Custom(String),
}

/// Language enum for NexyLauncher localization.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    Spanish,
    English,
    Other(String),
}

/// Mod provider enum (Modrinth/CurseForge).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ModProvider {
    Modrinth,
    CurseForge,
}

/// Window state for remembering window position/size.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct WindowState {
    pub width: u32,
    pub height: u32,
    pub x: i32,
    pub y: i32,
    pub maximized: bool,
}

/// Application settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    #[serde(default = "default_schema")]
    pub schema: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active_account_id: Option<Uuid>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub game_root: Option<PathBuf>,
    #[serde(default)]
    pub java_path: String,
    #[serde(default)]
    pub java_paths: std::collections::HashMap<String, String>,
    #[serde(default = "default_memory")]
    pub memory: MemorySettings,
    #[serde(default = "default_resolution")]
    pub resolution: ResolutionSettings,
    #[serde(default)]
    pub jvm_args: String,
    #[serde(default)]
    pub game_args: String,
    #[serde(default = "default_true")]
    pub minimize_on_launch: bool,
    #[serde(default = "default_true")]
    pub auto_login: bool,
    #[serde(default = "default_true")]
    pub auto_backup_worlds: bool,
    #[serde(default = "default_backup_keep")]
    pub backup_keep: u32,
    #[serde(default)]
    pub show_snapshots: bool,
    #[serde(default)]
    pub auto_apply_global_templates: bool,
    #[serde(default = "default_theme")]
    pub theme: Theme,
    #[serde(default)]
    pub last_version: String,
    #[serde(default)]
    pub last_loader: String,
    #[serde(default)]
    pub last_loader_version: String,
    #[serde(default)]
    pub curseforge_api_key: String,
    #[serde(default = "default_mod_provider")]
    pub mod_provider: ModProvider,
    #[serde(default)]
    pub ai_api_key: String,
    #[serde(default = "default_ai_base_url")]
    pub ai_base_url: String,
    #[serde(default = "default_ai_model")]
    pub ai_model: String,
    #[serde(default)]
    pub ai_auto_read_crash: bool,
    #[serde(default = "default_language")]
    pub language: Language,
    #[serde(default)]
    pub dismissed_update_version: String,
    #[serde(default = "default_true")]
    pub seen_welcome: bool,
    #[serde(default)]
    pub instances: Vec<Instance>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active_instance_id: Option<Uuid>,
    #[serde(default)]
    pub window_state: WindowState,
}

fn default_schema() -> u32 {
    2
}

fn default_memory() -> MemorySettings {
    MemorySettings { min: 2, max: 6 }
}

fn default_resolution() -> ResolutionSettings {
    ResolutionSettings {
        width: 1920,
        height: 1080,
        fullscreen: false,
    }
}

fn default_true() -> bool {
    true
}

fn default_backup_keep() -> u32 {
    6
}

fn default_theme() -> Theme {
    Theme::Violet
}

fn default_mod_provider() -> ModProvider {
    ModProvider::Modrinth
}

fn default_ai_base_url() -> String {
    "https://api.openai.com/v1".to_string()
}

fn default_ai_model() -> String {
    "gpt-4o-mini".to_string()
}

fn default_language() -> Language {
    Language::Spanish
}

impl Language {
    /// Human-readable name shown in the language picker.
    pub fn native_name(&self) -> &str {
        match self {
            Language::Spanish => "Español",
            Language::English => "English",
            Language::Other(name) => name.as_str(),
        }
    }
}

impl ModProvider {
    /// Human-readable name shown in the mod provider picker.
    pub fn display_name(&self) -> &str {
        match self {
            ModProvider::Modrinth => "Modrinth",
            ModProvider::CurseForge => "CurseForge",
        }
    }
}

impl Theme {
    /// RGB accent used by swatches and the active palette.
    pub fn accent_color(&self) -> [u8; 3] {
        match self {
            Theme::Violet => [0xa7, 0x8b, 0xfa],
            Theme::Emerald => [0x34, 0xd3, 0x99],
            Theme::Amber => [0xfb, 0xbf, 0x24],
            Theme::Azure => [0x38, 0xbd, 0xf8],
            Theme::Rose => [0xfb, 0x71, 0x85],
            Theme::Dark => [0xa7, 0x8b, 0xfa],
            Theme::Light => [0x7c, 0x3a, 0xed],
            Theme::Custom(_) => [0xa7, 0x8b, 0xfa],
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            schema: default_schema(),
            active_account_id: None,
            game_root: None,
            java_path: String::new(),
            java_paths: Default::default(),
            memory: default_memory(),
            resolution: default_resolution(),
            jvm_args: String::new(),
            game_args: String::new(),
            minimize_on_launch: true,
            auto_login: true,
            auto_backup_worlds: true,
            backup_keep: default_backup_keep(),
            show_snapshots: false,
            auto_apply_global_templates: false,
            theme: default_theme(),
            last_version: String::new(),
            last_loader: String::new(),
            last_loader_version: String::new(),
            curseforge_api_key: String::new(),
            mod_provider: default_mod_provider(),
            ai_api_key: String::new(),
            ai_base_url: default_ai_base_url(),
            ai_model: default_ai_model(),
            ai_auto_read_crash: false,
            language: default_language(),
            dismissed_update_version: String::new(),
            seen_welcome: true,
            instances: Vec::new(),
            active_instance_id: None,
            window_state: WindowState::default(),
        }
    }
}

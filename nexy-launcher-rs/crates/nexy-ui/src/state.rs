//! UI state: everything the interface reads and mutates.

use nexy_accounts::DeviceCode;
use nexy_core::account::{Account, PublicAccount};
use nexy_core::instance::Instance;
use nexy_core::mod_::{Mod, ModSearchResult};
use nexy_core::server::{Server, ServerStatus};
use nexy_core::settings::{Settings, Theme};
use nexy_core::{JavaInstallation, JavaVersion};
use nexy_minecraft::version::VersionManifestEntry;
use nexy_mods::{ModrinthProjectType, ModrinthSort};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use uuid::Uuid;

use crate::widgets::Glyph;

/// Sections shown in the navigation rail.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Home,
    Instances,
    Mods,
    Servers,
    Content,
    Console,
    Assistant,
    Settings,
    Accounts,
}

impl Page {
    pub const ALL: [Page; 9] = [
        Page::Home,
        Page::Instances,
        Page::Mods,
        Page::Servers,
        Page::Content,
        Page::Console,
        Page::Assistant,
        Page::Settings,
        Page::Accounts,
    ];

    pub fn label_key(self) -> &'static str {
        match self {
            Page::Home => "nav.home",
            Page::Instances => "nav.instances",
            Page::Mods => "nav.mods",
            Page::Servers => "nav.servers",
            Page::Content => "nav.content",
            Page::Console => "nav.console",
            Page::Assistant => "nav.assistant",
            Page::Settings => "nav.settings",
            Page::Accounts => "nav.accounts",
        }
    }

    pub fn glyph(self) -> Glyph {
        match self {
            Page::Home => Glyph::Home,
            Page::Instances => Glyph::Instances,
            Page::Mods => Glyph::Mods,
            Page::Servers => Glyph::Servers,
            Page::Content => Glyph::Content,
            Page::Console => Glyph::Console,
            Page::Assistant => Glyph::Chat,
            Page::Settings => Glyph::Settings,
            Page::Accounts => Glyph::Accounts,
        }
    }
}

/// Pending confirmation for destructive actions.
#[derive(Debug, Clone)]
pub enum Confirm {
    DeleteInstance(Uuid),
    DeleteServer(Uuid),
    DeleteMod(String),
}

/// Loaders offered when creating an instance.
pub const LOADERS: [&str; 5] = ["vanilla", "fabric", "forge", "neoforge", "quilt"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum InstanceDetailTab {
    #[default]
    Content,
    Worlds,
    Logs,
    Settings,
}

/// All mutable UI data.
pub struct UiState {
    pub settings: Settings,
    pub accounts: Vec<Account>,
    pub servers: Vec<Server>,
    pub statuses: HashMap<Uuid, ServerStatus>,

    pub page: Page,
    pub status: String,

    // Instances
    pub selected_instance: Option<Uuid>,
    pub instance_detail: Option<Uuid>,
    pub instance_detail_tab: InstanceDetailTab,

    // Mods
    pub mods: Vec<Mod>,
    pub mods_instance: Option<Uuid>,
    pub mods_loaded: bool,
    pub mod_query: String,
    pub mod_search: Vec<ModSearchResult>,
    pub modrinth_project_type: ModrinthProjectType,
    pub modrinth_sort: ModrinthSort,
    pub modrinth_categories: Vec<String>,
    pub modrinth_filter_instance_version: bool,
    pub modrinth_game_version: String,
    pub modrinth_loader: String,
    pub modrinth_filters_open: bool,
    pub mod_search_generation: u64,
    pub installing_project: Option<String>,
    pub installing_performance_bundle: bool,
    pub new_instance_optimize_fps: bool,
    pub new_instance_install_performance_bundle: bool,

    // Servers / content
    pub versions: Vec<VersionManifestEntry>,

    // Java
    pub java: Option<JavaInstallation>,
    pub java_checked: bool,

    // Busy flags
    pub mods_loading: bool,
    pub search_loading: bool,
    pub ping_loading: bool,
    pub versions_loading: bool,
    pub launching: bool,
    pub loader_version_loading: bool,
    pub loader_versions_request: u64,
    pub java_downloading: bool,
    pub checking_updates: bool,
    pub uploading_log: bool,
    pub ai_loading: bool,

    // Dialogs
    pub show_new_instance: bool,
    pub show_add_server: bool,
    pub show_add_account: bool,
    pub show_new_local: bool,
    pub confirm: Option<Confirm>,
    pub device_code: Option<DeviceCode>,
    pub show_instance_edit: Option<Uuid>,
    pub show_import_instances: bool,
    /// Destination chosen for the data directory, pending confirmation.
    pub pending_data_dir: Option<PathBuf>,
    /// True when the data location changed and a restart is required.
    pub data_dir_restart: bool,

    // Console / crash diagnostics
    pub console_lines: Vec<String>,
    pub crash_analysis: String,
    pub crash_context: String,
    pub ai_context_extra: String,
    pub log_url: Option<String>,

    // Sidebar
    pub sidebar_collapsed: bool,

    // AI assistant chat: (role, text) pairs, role is "user" or "assistant".
    pub ai_messages: Vec<(String, String)>,
    pub ai_input: String,

    // Launcher update banner
    pub update_available: Option<String>,

    // Mod updates: installed file name -> latest available version number.
    pub mod_updates: HashMap<String, String>,
    pub selected_mod_file: Option<String>,

    // Import / export forms
    pub modpack_path: String,
    pub export_instance_path: String,
    pub other_instances: Vec<(String, PathBuf, String)>,

    // Decoded textures (skins, covers, screenshots): cache key -> texture.
    pub textures: HashMap<String, egui::TextureHandle>,
    pub texture_failed: HashSet<String>,
    pub skins_requested: HashSet<Uuid>,
    pub remote_images_requested: HashSet<String>,

    // Instance editor form
    pub edit_name: String,
    pub edit_description: String,
    pub edit_override_memory: bool,
    pub edit_memory_min: u32,
    pub edit_memory_max: u32,
    pub edit_override_resolution: bool,
    pub edit_resolution_width: u32,
    pub edit_resolution_height: u32,
    pub edit_fullscreen: bool,
    pub edit_override_java: bool,
    pub edit_java_path: String,
    pub edit_jvm_args: String,
    pub edit_game_args: String,
    pub edit_cover: String,

    // Forms
    pub new_instance_name: String,
    pub new_instance_version: String,
    pub new_instance_loader: usize,
    pub new_instance_loader_version: String,
    pub new_instance_loader_versions: Vec<String>,
    pub new_instance_loader_requested: bool,
    pub new_instance_version_query: String,
    pub new_instance_description: String,
    pub new_server_name: String,
    pub new_server_address: String,
    pub offline_name: String,
    pub local_name: String,
    pub local_version: String,
    pub local_port: String,
    pub local_memory: u32,
}

impl UiState {
    pub fn new(settings: Settings, accounts: Vec<Account>, servers: Vec<Server>) -> Self {
        let selected_instance = settings.active_instance_id;
        let mods_instance = selected_instance;
        let new_instance_version = if settings.last_version.is_empty() {
            "1.21.4".to_string()
        } else {
            settings.last_version.clone()
        };
        let new_instance_loader = LOADERS
            .iter()
            .position(|loader| *loader == settings.last_loader)
            .unwrap_or(0);
        let new_instance_loader_version = settings.last_loader_version.clone();

        Self {
            settings,
            accounts,
            servers,
            statuses: HashMap::new(),
            page: Page::Home,
            status: String::new(),
            selected_instance,
            instance_detail: None,
            instance_detail_tab: InstanceDetailTab::Content,
            mods: Vec::new(),
            mods_instance,
            mods_loaded: false,
            mod_query: String::new(),
            mod_search: Vec::new(),
            modrinth_project_type: ModrinthProjectType::Mod,
            modrinth_sort: ModrinthSort::Relevance,
            modrinth_categories: Vec::new(),
            modrinth_filter_instance_version: true,
            modrinth_game_version: String::new(),
            modrinth_loader: String::new(),
            modrinth_filters_open: false,
            mod_search_generation: 0,
            installing_project: None,
            installing_performance_bundle: false,
            new_instance_optimize_fps: false,
            new_instance_install_performance_bundle: false,
            versions: Vec::new(),
            java: None,
            java_checked: false,
            mods_loading: false,
            search_loading: false,
            ping_loading: false,
            versions_loading: false,
            launching: false,
            loader_version_loading: false,
            loader_versions_request: 0,
            java_downloading: false,
            checking_updates: false,
            uploading_log: false,
            ai_loading: false,
            show_new_instance: false,
            show_add_server: false,
            show_add_account: false,
            show_new_local: false,
            confirm: None,
            device_code: None,
            show_instance_edit: None,
            show_import_instances: false,
            pending_data_dir: None,
            data_dir_restart: false,
            console_lines: Vec::new(),
            crash_analysis: String::new(),
            crash_context: String::new(),
            ai_context_extra: String::new(),
            log_url: None,
            sidebar_collapsed: false,
            ai_messages: Vec::new(),
            ai_input: String::new(),
            update_available: None,
            mod_updates: HashMap::new(),
            selected_mod_file: None,
            modpack_path: String::new(),
            export_instance_path: String::new(),
            other_instances: Vec::new(),
            textures: HashMap::new(),
            texture_failed: HashSet::new(),
            skins_requested: HashSet::new(),
            remote_images_requested: HashSet::new(),
            edit_name: String::new(),
            edit_description: String::new(),
            edit_override_memory: false,
            edit_memory_min: 2,
            edit_memory_max: 4,
            edit_override_resolution: false,
            edit_resolution_width: 1920,
            edit_resolution_height: 1080,
            edit_fullscreen: false,
            edit_override_java: false,
            edit_java_path: String::new(),
            edit_jvm_args: String::new(),
            edit_game_args: String::new(),
            edit_cover: String::new(),
            new_instance_name: String::new(),
            new_instance_version,
            new_instance_loader,
            new_instance_loader_version,
            new_instance_description: String::new(),
            new_server_name: String::new(),
            new_server_address: String::new(),
            offline_name: String::new(),
            local_name: String::new(),
            local_version: "1.21.4".to_string(),
            local_port: "25565".to_string(),
            local_memory: 2048,
            new_instance_loader_versions: Vec::new(),
            new_instance_loader_requested: false,
            new_instance_version_query: String::new(),
        }
    }

    pub fn language(&self) -> &nexy_core::settings::Language {
        &self.settings.language
    }

    pub fn theme(&self) -> Theme {
        self.settings.theme.clone()
    }

    /// The instance used by Home, Mods and Content.
    pub fn active_instance(&self) -> Option<&Instance> {
        let id = self
            .selected_instance
            .or(self.settings.active_instance_id)?;
        self.settings.instances.iter().find(|i| i.id == id)
    }

    pub fn active_instance_mut(&mut self) -> Option<&mut Instance> {
        let id = self
            .selected_instance
            .or(self.settings.active_instance_id)?;
        self.settings.instances.iter_mut().find(|i| i.id == id)
    }

    pub fn active_account(&self) -> Option<&Account> {
        let id = self.settings.active_account_id?;
        self.accounts.iter().find(|a| a.id() == id)
    }

    pub fn active_account_public(&self) -> Option<PublicAccount> {
        self.active_account().map(Account::to_public)
    }

    pub fn set_active_instance(&mut self, id: Uuid) {
        self.selected_instance = Some(id);
        self.settings.active_instance_id = Some(id);
        self.mods_instance = Some(id);
    }

    pub fn set_active_account(&mut self, id: Uuid) {
        self.settings.active_account_id = Some(id);
        if let Some(account) = self.accounts.iter_mut().find(|a| a.id() == id) {
            account.set_last_used(chrono::Utc::now());
        }
    }

    pub fn required_java(&self) -> JavaVersion {
        self.active_instance()
            .map(|instance| JavaVersion::recommended_for_minecraft(&instance.version))
            .unwrap_or(JavaVersion::V21)
    }

    pub fn mods_target(&self) -> Option<&Instance> {
        let id = self.mods_instance.or(self.selected_instance)?;
        self.settings.instances.iter().find(|i| i.id == id)
    }
}

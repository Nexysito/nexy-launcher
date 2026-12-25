//! The eframe application: navigation rail, top bar, pages and dialogs.

use crate::i18n::t;
use crate::pages;
use crate::state::{Confirm, Page, UiState, LOADERS};
use crate::tasks::TaskResult;
use crate::theme::{self, Palette};
use crate::widgets::*;
use chrono::Utc;
use eframe::egui;
use egui::RichText;
use nexy_accounts::{offline, MicrosoftAuth, DEFAULT_CLIENT_ID};
use nexy_core::account::Account;
use nexy_core::instance::{Instance, InstanceLoader, MemorySettings, ResolutionSettings};
use nexy_core::server::{normalize_address, Server};
use nexy_core::settings::{Language, ModProvider, Theme};
use nexy_core::{JavaInstallation, JavaVersion};
use nexy_minecraft::java_resolver::JavaResolver;
use nexy_minecraft::launcher::{launch_minecraft_sync, LaunchConfig};
use nexy_minecraft::version::{VersionManifest, VersionType};
use nexy_minecraft::{backup_worlds, LoaderInstaller};
use nexy_mods::{CurseForgeClient, ModInstaller, ModScanner, ModrinthClient};
use nexy_servers::favorites::FavoriteStore;
use nexy_servers::local::{LocalServerConfig, LocalServerManager};
use nexy_servers::ping;
use nexy_settings::store::DataStore;
use nexy_settings::{apply_global_templates, has_global_templates};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use uuid::Uuid;

/// Visual tone of a toast.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Error,
}

pub struct Toast {
    pub text: String,
    pub kind: ToastKind,
    pub born: Instant,
}

/// Root application object.
pub struct NexyApp {
    pub(crate) ctx: egui::Context,
    pub(crate) store: DataStore,
    pub(crate) state: UiState,
    pub(crate) runtime: tokio::runtime::Runtime,
    pub(crate) tx: Sender<TaskResult>,
    pub(crate) rx: Receiver<TaskResult>,
    pub(crate) toasts: Vec<Toast>,
    pub(crate) active_theme: Theme,
    pub(crate) local_servers: Vec<LocalServerManager>,
    pub(crate) current_page: Page,
    pub(crate) page_changed: Instant,
    pub(crate) minimize_pending: bool,
    pub(crate) panorama: Option<egui::TextureHandle>,
    pub(crate) logo: Option<egui::TextureHandle>,
    pub(crate) game_stop_signal: Option<Arc<AtomicBool>>,
    pub(crate) launch_instance_id: Option<Uuid>,
}

impl NexyApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let paths = nexy_settings::resolve_data_directory(None);
        let _ = paths.ensure();
        let store = DataStore::new(paths);
        let loaded = store.load_all();

        let state = UiState::new(loaded.settings, loaded.accounts, loaded.servers);
        theme::apply(&cc.egui_ctx, state.settings.theme.clone());

        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("no se pudo crear el runtime de Tokio");

        let (tx, rx) = channel();

        let mut app = Self {
            ctx: cc.egui_ctx.clone(),
            store,
            state,
            runtime,
            tx,
            rx,
            toasts: Vec::new(),
            active_theme: Theme::Violet,
            local_servers: Vec::new(),
            current_page: Page::Home,
            page_changed: Instant::now(),
            minimize_pending: false,
            panorama: load_panorama(&cc.egui_ctx),
            logo: load_logo(&cc.egui_ctx),
            game_stop_signal: None,
            launch_instance_id: None,
        };

        app.active_theme = app.state.settings.theme.clone();

        if let Ok(page) = std::env::var("NEXY_START_PAGE") {
            app.state.page = match page.as_str() {
                "instances" => Page::Instances,
                "mods" => Page::Mods,
                "servers" => Page::Servers,
                "content" => Page::Content,
                "console" => Page::Console,
                "assistant" => Page::Assistant,
                "settings" => Page::Settings,
                "accounts" => Page::Accounts,
                _ => Page::Home,
            };
            app.current_page = app.state.page;
        }
        match std::env::var("NEXY_OPEN_DIALOG").as_deref() {
            Ok("new_instance") => app.state.show_new_instance = true,
            Ok("add_account") => app.state.show_add_account = true,
            Ok("add_server") => app.state.show_add_server = true,
            Ok("new_local") => app.state.show_new_local = true,
            Ok("edit") => {
                if let Some(instance) = app.state.settings.instances.first() {
                    app.open_instance_editor(instance.id);
                }
            }
            _ => {}
        }

        app.load_versions();
        app.detect_java();
        app.auto_login();
        app.check_for_updates();
        app
    }

    /// Refreshes the stored Microsoft session at startup (the `auto_login`
    /// setting), so the saved account is ready without opening Accounts first.
    fn auto_login(&mut self) {
        if !self.state.settings.auto_login {
            return;
        }
        let Some(active_id) = self.state.settings.active_account_id else {
            return;
        };
        let refresh = self
            .state
            .accounts
            .iter()
            .find_map(|candidate| match candidate {
                Account::Microsoft(microsoft) if microsoft.id == active_id => microsoft
                    .needs_refresh()
                    .then(|| (microsoft.id, microsoft.refresh_token.clone())),
                _ => None,
            });
        let Some((id, refresh_token)) = refresh else {
            return;
        };
        let tx = self.tx.clone();
        self.runtime.spawn(async move {
            let auth = MicrosoftAuth::new(DEFAULT_CLIENT_ID);
            if let Ok(profile) = auth.refresh(&refresh_token).await {
                let mut microsoft = profile.into_account();
                microsoft.id = id;
                let _ = tx.send(TaskResult::AccountUpdated(Box::new(Account::Microsoft(
                    microsoft,
                ))));
            }
        });
    }

    /// Checks GitHub Releases for a newer launcher build in the background.
    pub(crate) fn check_for_updates(&mut self) {
        let dismissed = self.state.settings.dismissed_update_version.clone();
        let tx = self.tx.clone();
        self.runtime.spawn(async move {
            let client = match reqwest::Client::builder()
                .user_agent("Nexysito/NexyLauncher")
                .build()
            {
                Ok(client) => client,
                Err(_) => return,
            };
            let Ok(response) = client
                .get("https://api.github.com/repos/Nexysito/nexy-launcher/releases/latest")
                .header("Accept", "application/vnd.github+json")
                .send()
                .await
            else {
                return;
            };
            if !response.status().is_success() {
                return;
            }
            let Ok(payload) = response.json::<serde_json::Value>().await else {
                return;
            };
            let Some(tag) = payload.get("tag_name").and_then(|v| v.as_str()) else {
                return;
            };
            let version = tag.trim_start_matches(['v', 'V']).to_string();
            let current = env!("CARGO_PKG_VERSION");
            if is_newer_version(&version, current) && version != dismissed {
                let _ = tx.send(TaskResult::UpdateAvailable(version));
            }
        });
    }

    pub(crate) fn lang(&self) -> Language {
        self.state.settings.language.clone()
    }

    pub(crate) fn tr(&self, key: &'static str) -> &'static str {
        t(&self.lang(), key)
    }

    pub(crate) fn toast(&mut self, kind: ToastKind, text: impl Into<String>) {
        self.toasts.push(Toast {
            text: text.into(),
            kind,
            born: Instant::now(),
        });
        while self.toasts.len() > 4 {
            self.toasts.remove(0);
        }
    }

    pub(crate) fn is_busy(&self) -> bool {
        self.state.mods_loading
            || self.state.search_loading
            || self.state.ping_loading
            || self.state.versions_loading
            || self.state.loader_version_loading
            || self.state.installing_project.is_some()
            || self.state.installing_performance_bundle
            || self.state.launching
            || self.state.java_downloading
            || self.state.ai_loading
            || self.state.checking_updates
            || self.state.uploading_log
    }

    // ---------------------------------------------------------------- persist

    pub(crate) fn persist_settings(&mut self) {
        if let Err(error) = self.store.save_settings(&self.state.settings) {
            self.toast(ToastKind::Error, error.to_string());
        }
    }

    pub(crate) fn persist_accounts(&mut self) {
        if let Err(error) = self.store.save_accounts(&self.state.accounts) {
            self.toast(ToastKind::Error, error.to_string());
        }
    }

    pub(crate) fn open_path(path: &Path) {
        #[cfg(target_os = "windows")]
        {
            let _ = std::process::Command::new("explorer").arg(path).spawn();
        }
        #[cfg(target_os = "macos")]
        {
            let _ = std::process::Command::new("open").arg(path).spawn();
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            let _ = std::process::Command::new("xdg-open").arg(path).spawn();
        }
    }

    /// Opens a native folder picker and stores the selected folder as pending.
    pub(crate) fn choose_data_directory(&mut self) {
        let current = self.store.paths.root.clone();
        let Some(path) = pick_folder(&current) else {
            return;
        };
        if path == current {
            self.toast(ToastKind::Info, self.tr("toast.data_same"));
            return;
        }
        if let Ok(exe) = std::env::current_exe() {
            if let Some(install_dir) = exe.parent() {
                let selected = path.canonicalize().unwrap_or_else(|_| path.clone());
                let install = install_dir
                    .canonicalize()
                    .unwrap_or_else(|_| install_dir.to_path_buf());
                if selected.starts_with(&install) {
                    self.toast(ToastKind::Error, self.tr("settings.data_install_dir"));
                    return;
                }
            }
        }
        self.state.pending_data_dir = Some(path);
    }

    /// Applies the new data directory. When `move_data` is set, the current
    /// contents are copied first so nothing is lost.
    pub(crate) fn apply_data_directory(&mut self, path: PathBuf, move_data: bool) {
        if !move_data {
            match nexy_core::set_data_location(Some(&path)) {
                Ok(()) => {
                    self.state.data_dir_restart = true;
                    self.toast(ToastKind::Success, self.tr("toast.data_location_set"));
                }
                Err(error) => self.toast(ToastKind::Error, error.to_string()),
            }
            return;
        }

        let source = self.store.paths.root.clone();
        if path == source || path.starts_with(&source) || source.starts_with(&path) {
            self.toast(ToastKind::Error, self.tr("settings.data_move_nested"));
            return;
        }

        let target = path.clone();
        let tx = self.tx.clone();
        self.toast(ToastKind::Info, self.tr("toast.data_copying"));
        self.runtime.spawn(async move {
            let result = tokio::task::spawn_blocking(move || -> Result<(), String> {
                copy_folder(&source, &target).map_err(|error| error.to_string())?;
                nexy_core::set_data_location(Some(&target)).map_err(|error| error.to_string())
            })
            .await
            .map_err(|error| error.to_string())
            .and_then(|result| result);
            let _ = tx.send(TaskResult::DataDirChanged(result));
        });
    }

    /// Removes the override and restores the default data directory.
    pub(crate) fn reset_data_directory(&mut self) {
        match nexy_core::set_data_location(None) {
            Ok(()) => {
                self.state.data_dir_restart = true;
                self.toast(ToastKind::Success, self.tr("toast.data_location_reset"));
            }
            Err(error) => self.toast(ToastKind::Error, error.to_string()),
        }
    }

    /// Relaunches the launcher so the new data directory takes effect.
    pub(crate) fn restart_app(&mut self, ctx: &egui::Context) {
        let exe = match std::env::current_exe() {
            Ok(exe) => exe,
            Err(error) => {
                self.toast(ToastKind::Error, error.to_string());
                return;
            }
        };
        let args = std::env::args_os().skip(1).collect::<Vec<_>>();
        match std::process::Command::new(exe).args(args).spawn() {
            Ok(_) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            Err(error) => self.toast(ToastKind::Error, error.to_string()),
        }
    }

    // ------------------------------------------------------------- background

    pub(crate) fn load_versions(&mut self) {
        if self.state.versions_loading {
            return;
        }
        self.state.versions_loading = true;
        let tx = self.tx.clone();
        self.runtime.spawn(async move {
            match VersionManifest::fetch().await {
                Ok(manifest) => {
                    let _ = tx.send(TaskResult::Versions(manifest.versions));
                }
                Err(error) => {
                    let _ = tx.send(TaskResult::Error(format!("versiones: {error}")));
                }
            }
        });
    }

    pub(crate) fn detect_java(&mut self) {
        let tx = self.tx.clone();
        let mut candidates = vec![self.state.settings.java_path.clone()];
        candidates.extend(self.state.settings.java_paths.values().cloned());
        self.runtime.spawn_blocking(move || {
            let resolver = JavaResolver::new();
            let mut found: Option<JavaInstallation> = None;

            for candidate in candidates.iter().map(|path| path.trim()) {
                if candidate.is_empty() {
                    continue;
                }
                if let Some(java) = resolver.detect_at(candidate) {
                    if found
                        .as_ref()
                        .map(|current| java.version.major() > current.version.major())
                        .unwrap_or(true)
                    {
                        found = Some(java);
                    }
                }
            }

            if found.is_none() {
                found = resolver
                    .find_all()
                    .into_iter()
                    .max_by_key(|java| java.version.major());
            }

            let _ = tx.send(TaskResult::JavaDetected(found));
        });
    }

    pub(crate) fn refresh_mods(&mut self) {
        let Some(instance) = self.state.mods_target().cloned() else {
            self.toast(ToastKind::Error, self.tr("mods.requires_instance"));
            return;
        };
        self.state.mods_loading = true;
        self.state.mods_loaded = false;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let scanner = ModScanner::for_instance(&instance);
            match scanner.scan() {
                Ok(mods) => {
                    let _ = tx.send(TaskResult::ModsScanned(mods));
                }
                Err(error) => {
                    let _ = tx.send(TaskResult::Error(error.to_string()));
                }
            }
        });
    }

    pub(crate) fn search_mods(&mut self) {
        if self.state.search_loading {
            return;
        }
        let query = self.state.mod_query.trim().to_string();
        let project_type = self.state.modrinth_project_type;
        let selected = self.state.mods_target();
        let version = if self.state.modrinth_filter_instance_version {
            selected.map(|instance| instance.version.clone())
        } else {
            Some(self.state.modrinth_game_version.trim().to_string())
                .filter(|version| !version.is_empty())
        };
        let loader = if self.state.modrinth_filter_instance_version {
            selected.map(|instance| instance.loader.as_str().to_string())
        } else {
            Some(self.state.modrinth_loader.clone()).filter(|loader| !loader.is_empty())
        };
        let categories = self.state.modrinth_categories.clone();
        let sort = self.state.modrinth_sort;
        let provider = if project_type == nexy_mods::ModrinthProjectType::Mod {
            self.state.settings.mod_provider.clone()
        } else {
            ModProvider::Modrinth
        };
        let curseforge_key = self.state.settings.curseforge_api_key.clone();

        self.state.mod_search_generation = self.state.mod_search_generation.wrapping_add(1);
        let request_id = self.state.mod_search_generation;
        self.state.search_loading = true;
        let tx = self.tx.clone();
        self.runtime.spawn(async move {
            let result = match provider {
                ModProvider::Modrinth => {
                    let client = ModrinthClient::new();
                    client
                        .search_filtered(
                            &query,
                            version.as_deref(),
                            loader.as_deref(),
                            project_type,
                            &categories,
                            sort,
                            40,
                            0,
                        )
                        .await
                }
                ModProvider::CurseForge if project_type == nexy_mods::ModrinthProjectType::Mod => {
                    if curseforge_key.trim().is_empty() {
                        let _ = tx.send(TaskResult::Error(
                            "Añade tu API key de CurseForge en Ajustes para buscar mods."
                                .to_string(),
                        ));
                        return;
                    }
                    let client = CurseForgeClient::new(curseforge_key);
                    client
                        .search(&query, version.as_deref(), loader.as_deref(), 40, 0)
                        .await
                }
                ModProvider::CurseForge => {
                    let _ = tx.send(TaskResult::Error(
                        "Los modpacks, shaders y paquetes de recursos se buscan en Modrinth."
                            .to_string(),
                    ));
                    return;
                }
            };

            match result {
                Ok(results) => {
                    let _ = tx.send(TaskResult::ModSearch {
                        request_id,
                        project_type,
                        results,
                    });
                }
                Err(error) => {
                    let _ = tx.send(TaskResult::Error(error.to_string()));
                }
            }
        });
    }

    /// Resolves the newest compatible version of a project and installs it.
    pub(crate) fn install_project(&mut self, project_id: String) {
        let Some(instance) = self.state.mods_target().cloned() else {
            self.toast(ToastKind::Error, self.tr("mods.requires_instance"));
            return;
        };
        if self.state.installing_project.is_some() {
            return;
        }

        let game_version = instance.version.clone();
        let loader = instance.loader.as_str().to_string();
        let project_type = self.state.modrinth_project_type;
        if project_type == nexy_mods::ModrinthProjectType::Modpack {
            let tx = self.tx.clone();
            let instances_dir = self.store.paths.instances();
            let temporary_dir = std::env::temp_dir()
                .join("NexyLauncher")
                .join("modrinth-downloads")
                .join(Uuid::new_v4().to_string());
            self.state.installing_project = Some(project_id.clone());
            self.runtime.spawn(async move {
                let result = async {
                    let client = ModrinthClient::new();
                    let installer = ModInstaller::new();
                    let versions = client
                        .versions(&project_id, None, None)
                        .await
                        .map_err(|error| error.to_string())?;
                    let version = versions.into_iter().next().ok_or_else(|| {
                        "Este modpack no tiene archivos descargables publicados.".to_string()
                    })?;
                    let downloaded = installer
                        .install_content(&version, &temporary_dir)
                        .await
                        .map_err(|error| error.to_string())?;
                    let source = downloaded.path;
                    let import_source = source.clone();
                    let imported = tokio::task::spawn_blocking(move || {
                        import_archive(&import_source, &instances_dir)
                    })
                    .await
                    .map_err(|error| error.to_string())??;
                    let _ = std::fs::remove_file(source);
                    let _ = std::fs::remove_dir_all(&temporary_dir);
                    Ok::<_, String>(imported)
                }
                .await;
                match result {
                    Ok(instance) => {
                        let _ = tx.send(TaskResult::InstanceImported(Box::new(instance)));
                    }
                    Err(error) => {
                        let _ = std::fs::remove_dir_all(&temporary_dir);
                        let _ = tx.send(TaskResult::Error(error));
                    }
                }
            });
            return;
        }
        let target_dir = match project_type {
            nexy_mods::ModrinthProjectType::Mod => instance.mods_dir(),
            nexy_mods::ModrinthProjectType::Shader => instance.shader_packs_dir(),
            nexy_mods::ModrinthProjectType::ResourcePack => instance.resource_packs_dir(),
            nexy_mods::ModrinthProjectType::Modpack => unreachable!("handled above"),
        };
        let provider = if project_type == nexy_mods::ModrinthProjectType::Mod {
            self.state.settings.mod_provider.clone()
        } else {
            ModProvider::Modrinth
        };
        let curseforge_key = self.state.settings.curseforge_api_key.clone();
        let tx = self.tx.clone();

        self.state.installing_project = Some(project_id.clone());

        self.runtime.spawn(async move {
            let client = ModrinthClient::new();
            let installer = ModInstaller::new();

            let installed: Result<usize, String> = if project_type
                != nexy_mods::ModrinthProjectType::Mod
            {
                match client
                    .versions(&project_id, Some(&game_version), None)
                    .await
                {
                    Ok(versions) => match versions.into_iter().next() {
                        Some(version) => installer
                            .install_content(&version, &target_dir)
                            .await
                            .map(|_| 1usize)
                            .map_err(|error| error.to_string()),
                        None => Err("No hay una versión compatible con esta instancia".to_string()),
                    },
                    Err(error) => Err(error.to_string()),
                }
            } else {
                match provider {
                    ModProvider::Modrinth => match client
                        .versions(&project_id, Some(&game_version), Some(&loader))
                        .await
                    {
                        Ok(versions) => match versions.into_iter().next() {
                            Some(version) => installer
                                .install_with_dependencies(
                                    &client,
                                    version,
                                    &target_dir,
                                    &game_version,
                                    &loader,
                                )
                                .await
                                .map(|installed| installed.len())
                                .map_err(|error| error.to_string()),
                            None => {
                                Err("No hay una versión compatible con esta instancia".to_string())
                            }
                        },
                        Err(error) => Err(error.to_string()),
                    },
                    ModProvider::CurseForge => {
                        let Ok(mod_id) = project_id.parse::<u64>() else {
                            let _ = tx.send(TaskResult::Error(
                                "Identificador de CurseForge no válido".to_string(),
                            ));
                            return;
                        };
                        let cf = CurseForgeClient::new(curseforge_key);
                        match cf.files(mod_id, Some(&game_version), Some(&loader)).await {
                            Ok(files) => {
                                match files.into_iter().next() {
                                    Some(version) => installer
                                        .install(&version, &target_dir)
                                        .await
                                        .map(|_| 1usize)
                                        .map_err(|error| error.to_string()),
                                    None => Err("No hay un archivo compatible con esta instancia"
                                        .to_string()),
                                }
                            }
                            Err(error) => Err(error.to_string()),
                        }
                    }
                }
            };

            match installed {
                Ok(count) if project_type == nexy_mods::ModrinthProjectType::Mod => {
                    let _ = tx.send(TaskResult::ModInstalled(count.to_string()));
                }
                Ok(count) => {
                    let _ = tx.send(TaskResult::ContentPackInstalled(count.to_string()));
                }
                Err(error) => {
                    let _ = tx.send(TaskResult::Error(error));
                }
            }
        });
    }

    /// Applies heap-aware G1GC flags to one instance without discarding its other JVM options.
    pub(crate) fn optimize_instance_fps(&mut self, id: Uuid) {
        let global_args = self.state.settings.jvm_args.clone();
        let Some(instance) = self
            .state
            .settings
            .instances
            .iter_mut()
            .find(|instance| instance.id == id)
        else {
            return;
        };
        let max_memory = instance
            .settings
            .memory
            .as_ref()
            .map(|memory| memory.max)
            .unwrap_or(self.state.settings.memory.max);
        let base = instance
            .settings
            .jvm_args
            .as_deref()
            .unwrap_or(&global_args);
        let mut args = nexy_minecraft::arguments::split_arguments(base);
        args.retain(|arg| !is_g1gc_tuning_arg(arg));
        args.extend(nexy_minecraft::arguments::optimized_g1gc_args(max_memory));
        instance.settings.jvm_args = Some(args.join(" "));
        self.persist_settings();
    }

    /// Installs the recommended Modrinth client-performance trio for the instance loader.
    pub(crate) fn install_performance_bundle(&mut self, id: Uuid) {
        if self.state.installing_performance_bundle {
            return;
        }
        let Some(instance) = self
            .state
            .settings
            .instances
            .iter()
            .find(|instance| instance.id == id)
            .cloned()
        else {
            return;
        };
        let loader = instance.loader.as_str().to_ascii_lowercase();
        let project_ids: &[&str] = match loader.as_str() {
            "fabric" | "quilt" => &["AANobbMI", "gvQqBUqZ", "uXXizFIs"],
            "forge" | "neoforge" => &["3qsfQtE9", "nmDcB62a", "uXXizFIs"],
            _ => {
                self.toast(
                    ToastKind::Info,
                    self.tr("instances.performance_loader_required"),
                );
                return;
            }
        };
        let project_ids = project_ids.to_vec();
        let game_version = instance.version.clone();
        let mods_dir = instance.mods_dir();
        let loader_for_versions = loader;
        let tx = self.tx.clone();
        self.state.installing_performance_bundle = true;

        self.runtime.spawn(async move {
            let client = ModrinthClient::new();
            let installer = ModInstaller::new();
            let mut installed = 0usize;
            let outcome: Result<(), String> = async {
                for project_id in project_ids {
                    let versions = client
                        .versions(&project_id, Some(&game_version), Some(&loader_for_versions))
                        .await
                        .map_err(|error| error.to_string())?;
                    let version = versions.into_iter().next().ok_or_else(|| {
                        format!("No hay versión compatible de {project_id} para Minecraft {game_version}")
                    })?;
                    installed += installer
                        .install_with_dependencies(
                            &client,
                            version,
                            &mods_dir,
                            &game_version,
                            &loader_for_versions,
                        )
                        .await
                        .map_err(|error| error.to_string())?
                        .len();
                }
                Ok(())
            }
            .await;

            match outcome {
                Ok(()) => {
                    let _ = tx.send(TaskResult::PerformanceBundleInstalled(installed.to_string()));
                }
                Err(error) => {
                    let _ = tx.send(TaskResult::Error(error));
                }
            }
        });
    }

    /// Looks up the newest loader version for the instance dialog.
    pub(crate) fn detect_loader_version(&mut self) {
        let loader_name = LOADERS
            .get(self.state.new_instance_loader)
            .copied()
            .unwrap_or("vanilla");
        let loader = loader_name
            .parse::<InstanceLoader>()
            .unwrap_or(InstanceLoader::Vanilla);
        if loader == InstanceLoader::Vanilla {
            self.toast(ToastKind::Info, self.tr("instances.loader_not_needed"));
            return;
        }

        let game_version = self.state.new_instance_version.trim().to_string();
        if game_version.is_empty() {
            return;
        }

        self.state.loader_versions_request = self.state.loader_versions_request.wrapping_add(1);
        let request_id = self.state.loader_versions_request;
        self.state.loader_version_loading = true;
        let tx = self.tx.clone();
        self.runtime.spawn(async move {
            match nexy_minecraft::latest_loader_version(&loader, &game_version).await {
                Ok(version) => {
                    let _ = tx.send(TaskResult::LoaderVersion {
                        request_id,
                        version,
                    });
                }
                Err(error) => {
                    let _ = tx.send(TaskResult::LoaderVersionsFailed {
                        request_id,
                        message: format!("cargador: {error}"),
                    });
                }
            }
        });
    }

    /// Invalidates any in-flight loader version request.
    pub(crate) fn cancel_loader_version_request(&mut self) {
        self.state.loader_versions_request = self.state.loader_versions_request.wrapping_add(1);
        self.state.loader_version_loading = false;
    }

    pub(crate) fn load_loader_versions(&mut self) {
        if self.state.new_instance_loader == 0 {
            return;
        }
        let loader_name = LOADERS
            .get(self.state.new_instance_loader)
            .copied()
            .unwrap_or("vanilla");
        let loader = loader_name
            .parse::<InstanceLoader>()
            .unwrap_or(InstanceLoader::Vanilla);
        if loader == InstanceLoader::Vanilla {
            return;
        }

        let game_version = self.state.new_instance_version.trim().to_string();
        if game_version.is_empty() {
            return;
        }

        self.state.loader_versions_request = self.state.loader_versions_request.wrapping_add(1);
        let request_id = self.state.loader_versions_request;
        self.state.loader_version_loading = true;
        let tx = self.tx.clone();
        self.runtime.spawn(async move {
            match LoaderInstaller::available_versions(&loader, &game_version).await {
                Ok(versions) => {
                    let _ = tx.send(TaskResult::LoaderVersions {
                        request_id,
                        versions,
                    });
                }
                Err(error) => {
                    let _ = tx.send(TaskResult::LoaderVersionsFailed {
                        request_id,
                        message: format!("cargador: {error}"),
                    });
                }
            }
        });
    }

    /// Backs up the active instance's worlds in the background.
    pub(crate) fn backup_worlds(&mut self) {
        let Some(instance) = self.state.active_instance().cloned() else {
            self.toast(ToastKind::Error, self.tr("app.no_instance"));
            return;
        };
        let keep = self.state.settings.backup_keep.max(1);
        let tx = self.tx.clone();
        self.state.status = self.tr("content.backing_up").to_string();
        std::thread::spawn(move || {
            let result = backup_worlds(&instance, keep);
            match result {
                Ok(path) => {
                    let _ = tx.send(TaskResult::WorldsBackedUp(path));
                }
                Err(error) => {
                    let _ = tx.send(TaskResult::Error(error.to_string()));
                }
            }
        });
    }

    // ------------------------------------------------- console / diagnostics

    /// Uploads the active instance's latest.log to mclo.gs and shares the link.
    pub(crate) fn upload_log(&mut self) {
        if self.state.uploading_log {
            return;
        }
        let content = self
            .state
            .active_instance()
            .and_then(|instance| {
                std::fs::read_to_string(instance.logs_dir().join("latest.log")).ok()
            })
            .filter(|text| !text.trim().is_empty())
            .unwrap_or_else(|| self.state.console_lines.join("\n"));
        if content.trim().is_empty() {
            self.toast(ToastKind::Error, self.tr("console.no_log"));
            return;
        }
        self.state.uploading_log = true;
        let tx = self.tx.clone();
        self.runtime.spawn(async move {
            let client = reqwest::Client::builder()
                .user_agent("Nexysito/NexyLauncher")
                .build();
            let result = async {
                let client = client.map_err(|error| error.to_string())?;
                let response = client
                    .post("https://api.mclo.gs/1/log")
                    .form(&[("content", content.as_str())])
                    .send()
                    .await
                    .map_err(|error| error.to_string())?;
                if !response.status().is_success() {
                    return Err(format!("mclo.gs devolvió {}", response.status()));
                }
                let payload = response
                    .json::<serde_json::Value>()
                    .await
                    .map_err(|error| error.to_string())?;
                payload
                    .get("url")
                    .and_then(|value| value.as_str())
                    .map(str::to_string)
                    .ok_or_else(|| "respuesta sin URL".to_string())
            }
            .await;
            match result {
                Ok(url) => {
                    let _ = tx.send(TaskResult::LogUploaded(url));
                }
                Err(error) => {
                    let _ = tx.send(TaskResult::Error(format!("mclo.gs: {error}")));
                }
            }
        });
    }

    /// Sends the chat input to the configured OpenAI-compatible endpoint with
    /// the console/crash context attached.
    pub(crate) fn send_ai_message(&mut self) {
        if self.state.ai_loading {
            return;
        }
        let input = self.state.ai_input.trim().to_string();
        if input.is_empty() {
            return;
        }
        if self.state.settings.ai_api_key.trim().is_empty() {
            self.toast(ToastKind::Error, self.tr("assistant.no_key"));
            return;
        }
        self.state.ai_input.clear();
        self.state.ai_messages.push(("user".to_string(), input));

        let mut context_lines: Vec<String> = Vec::new();
        if !self.state.crash_analysis.trim().is_empty() {
            context_lines.push(format!("Análisis de crash:\n{}", self.state.crash_analysis));
        }
        if !self.state.crash_context.trim().is_empty() {
            context_lines.push(format!("Instancia y mods:\n{}", self.state.crash_context));
        }
        if !self.state.ai_context_extra.trim().is_empty() {
            context_lines.push(self.state.ai_context_extra.clone());
            self.state.ai_context_extra.clear();
        }
        let tail: Vec<String> = self
            .state
            .console_lines
            .iter()
            .rev()
            .take(80)
            .cloned()
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        if !tail.is_empty() {
            context_lines.push(format!(
                "Últimas líneas de la consola:\n{}",
                tail.join("\n")
            ));
        }
        let context = context_lines.join("\n\n");
        let system = if context.is_empty() {
            "Eres el asistente de NexyLauncher, un launcher de Minecraft Java. \
             Responde en español, de forma clara y breve, con pasos concretos."
                .to_string()
        } else {
            format!(
                "Eres el asistente de NexyLauncher, un launcher de Minecraft Java. \
                 Responde en español, de forma clara y breve, usando este contexto del juego:\n\n{context}"
            )
        };

        let mut history: Vec<serde_json::Value> = self
            .state
            .ai_messages
            .iter()
            .rev()
            .take(12)
            .map(|(role, text)| serde_json::json!({ "role": role, "content": text }))
            .collect();
        history.reverse();
        let mut messages: Vec<serde_json::Value> = vec![serde_json::json!({
            "role": "system",
            "content": system,
        })];
        messages.extend(history);

        let base = self
            .state
            .settings
            .ai_base_url
            .trim()
            .trim_end_matches('/')
            .to_string();
        let model = self.state.settings.ai_model.trim().to_string();
        let api_key = self.state.settings.ai_api_key.trim().to_string();

        self.state.ai_loading = true;
        let tx = self.tx.clone();
        self.runtime.spawn(async move {
            let client = match reqwest::Client::builder()
                .user_agent("Nexysito/NexyLauncher")
                .build()
            {
                Ok(client) => client,
                Err(error) => {
                    let _ = tx.send(TaskResult::Error(error.to_string()));
                    return;
                }
            };
            let body = serde_json::json!({ "model": model, "messages": messages });
            let response = client
                .post(format!("{base}/chat/completions"))
                .bearer_auth(&api_key)
                .json(&body)
                .send()
                .await;
            match response {
                Ok(response) if response.status().is_success() => {
                    match response.json::<serde_json::Value>().await {
                        Ok(payload) => {
                            let text = payload
                                .get("choices")
                                .and_then(|v| v.as_array())
                                .and_then(|choices| choices.first())
                                .and_then(|choice| choice.get("message"))
                                .and_then(|message| message.get("content"))
                                .and_then(|content| content.as_str())
                                .unwrap_or("Sin respuesta del modelo.")
                                .to_string();
                            let _ = tx.send(TaskResult::AiReply(text));
                        }
                        Err(error) => {
                            let _ = tx.send(TaskResult::Error(error.to_string()));
                        }
                    }
                }
                Ok(response) => {
                    let status = response.status();
                    let _ = tx.send(TaskResult::Error(format!(
                        "el servicio de IA devolvió {status}"
                    )));
                }
                Err(error) => {
                    let _ = tx.send(TaskResult::Error(error.to_string()));
                }
            }
        });
    }

    /// Compares every installed Modrinth mod against the latest compatible
    /// release and reports the ones with an update available.
    pub(crate) fn check_mod_updates(&mut self) {
        if self.state.checking_updates {
            return;
        }
        let Some(instance) = self.state.mods_target().cloned() else {
            self.toast(ToastKind::Error, self.tr("mods.requires_instance"));
            return;
        };
        let candidates: Vec<(String, String, Option<String>)> = self
            .state
            .mods
            .iter()
            .filter(|m| m.enabled)
            .filter_map(|m| {
                m.project_id
                    .as_ref()
                    .map(|project| (m.file.clone(), project.clone(), m.version_number.clone()))
            })
            .collect();
        if candidates.is_empty() {
            self.toast(ToastKind::Info, self.tr("mods.no_updates"));
            return;
        }
        self.state.checking_updates = true;
        let game_version = instance.version.clone();
        let loader = instance.loader.as_str().to_string();
        let tx = self.tx.clone();
        self.runtime.spawn(async move {
            let client = ModrinthClient::new();
            let mut updates = std::collections::HashMap::new();
            for (file, project_id, current) in candidates {
                if let Ok(versions) = client
                    .versions(&project_id, Some(&game_version), Some(&loader))
                    .await
                {
                    if let Some(latest) = versions.first() {
                        let latest_number = latest.version_number.clone();
                        if current.as_deref() != Some(latest_number.as_str()) {
                            updates.insert(file, latest_number);
                        }
                    }
                }
            }
            let _ = tx.send(TaskResult::ModUpdates(updates));
        });
    }

    // ------------------------------------------------------------ textures

    /// Schedules the avatar skin download for a Microsoft account (once).
    pub(crate) fn ensure_skin(&mut self, username: &str, id: Uuid) {
        let key = format!("skin:{id}");
        if self.state.textures.contains_key(&key)
            || self.state.texture_failed.contains(&key)
            || self.state.skins_requested.contains(&id)
        {
            return;
        }
        self.state.skins_requested.insert(id);
        let username = username.to_string();
        let tx = self.tx.clone();
        self.runtime.spawn(async move {
            let client = reqwest::Client::builder()
                .user_agent("Nexysito/NexyLauncher")
                .build();
            let Ok(client) = client else { return };
            let Ok(response) = client
                .get(format!("https://minotar.net/helm/{username}/64.png"))
                .send()
                .await
            else {
                return;
            };
            if !response.status().is_success() {
                return;
            }
            if let Ok(bytes) = response.bytes().await {
                let _ = tx.send(TaskResult::SkinLoaded(id, bytes.to_vec()));
            }
        });
    }

    /// Returns the cached skin texture for an account id, if downloaded.
    pub(crate) fn skin_texture(&self, id: Uuid) -> Option<egui::TextureHandle> {
        self.state.textures.get(&format!("skin:{id}")).cloned()
    }

    /// Loads (once) and returns the cover texture for an instance: the custom
    /// cover path when set, otherwise `icono.png`/`icon.png`/`cover.png` in
    /// the instance folder.
    pub(crate) fn cover_texture(&mut self, instance: &Instance) -> Option<egui::TextureHandle> {
        let key = format!("cover:{}", instance.id);
        if let Some(texture) = self.state.textures.get(&key) {
            return Some(texture.clone());
        }
        if self.state.texture_failed.contains(&key) {
            return None;
        }
        let path = if !instance.cover.trim().is_empty() {
            Some(PathBuf::from(instance.cover.trim()))
        } else {
            [
                "icono.png",
                "icon.png",
                "cover.png",
                "icono.jpg",
                "cover.jpg",
            ]
            .iter()
            .map(|name| instance.game_root.join(name))
            .find(|candidate| candidate.is_file())
        };
        let Some(path) = path else {
            self.state.texture_failed.insert(key);
            return None;
        };
        match load_texture_file(&self.ctx, &key, &path) {
            Some(texture) => {
                self.state.textures.insert(key, texture.clone());
                Some(texture)
            }
            None => {
                self.state.texture_failed.insert(key);
                None
            }
        }
    }

    /// Loads (once) and returns the texture for an arbitrary image file.
    pub(crate) fn file_texture(&mut self, path: &Path) -> Option<egui::TextureHandle> {
        let key = format!("file:{}", path.display());
        if let Some(texture) = self.state.textures.get(&key) {
            return Some(texture.clone());
        }
        if self.state.texture_failed.contains(&key) {
            return None;
        }
        match load_texture_file(&self.ctx, &key, path) {
            Some(texture) => {
                self.state.textures.insert(key, texture.clone());
                Some(texture)
            }
            None => {
                self.state.texture_failed.insert(key);
                None
            }
        }
    }

    pub(crate) fn ensure_remote_image(&mut self, url: &str) {
        if self.state.textures.contains_key(&format!("remote:{url}"))
            || self.state.texture_failed.contains(&format!("remote:{url}"))
            || !self.state.remote_images_requested.insert(url.to_string())
        {
            return;
        }
        let url = url.to_string();
        let tx = self.tx.clone();
        self.runtime.spawn(async move {
            let bytes = async {
                let client = reqwest::Client::builder()
                    .user_agent("Nexysito/NexyLauncher")
                    .timeout(Duration::from_secs(8))
                    .build()
                    .map_err(|error| error.to_string())?;
                let response = client
                    .get(&url)
                    .send()
                    .await
                    .map_err(|error| error.to_string())?;
                if !response.status().is_success()
                    || response
                        .content_length()
                        .is_some_and(|length| length > 4 * 1024 * 1024)
                {
                    return Err("respuesta de imagen inválida o demasiado grande".to_string());
                }
                let bytes = response.bytes().await.map_err(|error| error.to_string())?;
                if bytes.len() > 4 * 1024 * 1024 {
                    return Err("imagen demasiado grande".to_string());
                }
                Ok::<_, String>(bytes.to_vec())
            }
            .await
            .ok();
            let _ = tx.send(TaskResult::RemoteImageLoaded(url, bytes));
        });
    }

    pub(crate) fn remote_texture(&self, url: &str) -> Option<egui::TextureHandle> {
        self.state.textures.get(&format!("remote:{url}")).cloned()
    }

    // ---------------------------------------------------------- instance edit

    pub(crate) fn open_instance_editor(&mut self, id: Uuid) {
        let Some(instance) = self
            .state
            .settings
            .instances
            .iter()
            .find(|instance| instance.id == id)
            .cloned()
        else {
            return;
        };

        self.state.edit_name = instance.name.clone();
        self.state.edit_description = instance.description.clone();
        let memory = instance
            .settings
            .memory
            .clone()
            .unwrap_or_else(|| self.state.settings.memory.clone());
        self.state.edit_override_memory = instance.settings.memory.is_some();
        self.state.edit_memory_min = memory.min;
        self.state.edit_memory_max = memory.max;
        let resolution = instance
            .settings
            .resolution
            .clone()
            .unwrap_or_else(|| self.state.settings.resolution.clone());
        self.state.edit_override_resolution = instance.settings.resolution.is_some();
        self.state.edit_resolution_width = resolution.width;
        self.state.edit_resolution_height = resolution.height;
        self.state.edit_fullscreen = resolution.fullscreen;
        self.state.edit_override_java = instance.settings.java_path.is_some();
        self.state.edit_java_path = instance
            .settings
            .java_path
            .as_ref()
            .map(|path| path.display().to_string())
            .unwrap_or_default();
        self.state.edit_jvm_args = instance.settings.jvm_args.clone().unwrap_or_default();
        self.state.edit_game_args = instance.settings.game_args.clone().unwrap_or_default();
        self.state.edit_cover = instance.cover.clone();
        self.state.show_instance_edit = Some(id);
    }

    pub(crate) fn save_instance_edit(&mut self) {
        let Some(id) = self.state.show_instance_edit else {
            return;
        };
        let name = self.state.edit_name.trim().to_string();
        if name.is_empty() {
            return;
        }

        let memory = self.state.edit_override_memory.then(|| {
            let min = self.state.edit_memory_min.min(self.state.edit_memory_max);
            MemorySettings {
                min: min.max(1),
                max: self.state.edit_memory_max.max(1),
            }
        });
        let resolution = self
            .state
            .edit_override_resolution
            .then(|| ResolutionSettings {
                width: self.state.edit_resolution_width.max(320),
                height: self.state.edit_resolution_height.max(240),
                fullscreen: self.state.edit_fullscreen,
            });
        let java_path = self
            .state
            .edit_override_java
            .then(|| self.state.edit_java_path.trim().to_string())
            .filter(|path| !path.is_empty())
            .map(PathBuf::from);
        let jvm_args =
            Some(self.state.edit_jvm_args.trim().to_string()).filter(|args| !args.is_empty());
        let game_args =
            Some(self.state.edit_game_args.trim().to_string()).filter(|args| !args.is_empty());

        if let Some(instance) = self
            .state
            .settings
            .instances
            .iter_mut()
            .find(|instance| instance.id == id)
        {
            instance.name = name;
            instance.description = self.state.edit_description.trim().to_string();
            instance.updated_at = Utc::now();
            instance.settings.memory = memory;
            instance.settings.resolution = resolution;
            instance.settings.java_path = java_path;
            instance.settings.jvm_args = jvm_args;
            instance.settings.game_args = game_args;
            instance.cover = self.state.edit_cover.trim().to_string();
            // Invalidate cached cover texture so the new image shows up.
            self.state.textures.remove(&format!("cover:{id}"));
            self.state.texture_failed.remove(&format!("cover:{id}"));
        }

        self.state.show_instance_edit = None;
        self.persist_settings();
        self.toast(ToastKind::Success, self.tr("toast.instance_saved"));
    }

    pub(crate) fn ping_servers(&mut self) {
        if self.state.ping_loading || self.state.servers.is_empty() {
            return;
        }
        self.state.ping_loading = true;
        let servers = self.state.servers.clone();
        let tx = self.tx.clone();

        self.runtime.spawn_blocking(move || {
            let results = servers
                .iter()
                .map(|server| {
                    let status = ping::ping_server(server, Duration::from_secs(4)).status;
                    (server.id, status)
                })
                .collect();
            let _ = tx.send(TaskResult::ServersPinged(results));
        });
    }

    pub(crate) fn start_microsoft_login(&mut self) {
        let tx = self.tx.clone();
        self.runtime.spawn(async move {
            let auth = MicrosoftAuth::new(DEFAULT_CLIENT_ID);
            match auth.start_device_code().await {
                Ok(code) => {
                    let _ = tx.send(TaskResult::DeviceCode(code));
                }
                Err(error) => {
                    let _ = tx.send(TaskResult::Error(error.to_string()));
                }
            }
        });
    }

    // ------------------------------------------------------------------ launch

    pub(crate) fn launch(&mut self) {
        self.launch_inner(None);
    }

    /// Launches the active instance connected straight to a saved server
    /// (Quick Play via the classic `--server`/`--port` game arguments).
    pub(crate) fn launch_on_server(&mut self, server: &Server) {
        self.launch_inner(Some(server.clone()));
    }

    pub(crate) fn stop_launch(&mut self) {
        if let Some(signal) = &self.game_stop_signal {
            signal.store(true, Ordering::Release);
            self.toast(ToastKind::Info, self.tr("app.stopping"));
        }
    }

    pub(crate) fn analyze_crash_with_ai(&mut self) {
        let tail = self
            .state
            .console_lines
            .iter()
            .rev()
            .take(100)
            .cloned()
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect::<Vec<_>>()
            .join("\n");
        self.state.ai_input = format!(
            "Analiza este cierre inesperado de Minecraft y explica la causa más probable. Indica qué mod conviene quitar o actualizar y pasos concretos para corregirlo.\n\nDiagnóstico automático:\n{}\n\nInstancia y mods:\n{}\n\nÚltimas líneas relevantes del log:\n{}",
            self.state.crash_analysis,
            self.state.crash_context,
            tail
        );
        self.state.page = Page::Assistant;
        self.send_ai_message();
    }

    fn launch_inner(&mut self, server: Option<Server>) {
        if self.state.launching {
            return;
        }

        let Some(mut instance) = self.state.active_instance().cloned() else {
            self.toast(ToastKind::Error, self.tr("app.no_instance"));
            return;
        };
        let Some(account) = self.state.active_account_public() else {
            self.toast(ToastKind::Error, self.tr("app.no_account"));
            return;
        };

        // Microsoft sessions expire after a few hours; refresh them before
        // preparing the launch so the game receives a valid access token.
        let refresh = self
            .state
            .accounts
            .iter()
            .find_map(|candidate| match candidate {
                Account::Microsoft(microsoft) if microsoft.id == account.id => microsoft
                    .needs_refresh()
                    .then(|| (microsoft.id, microsoft.refresh_token.clone())),
                _ => None,
            });

        let mut settings = self.state.settings.clone();
        if let Some(server) = &server {
            let extra = format!("--server {} --port {}", server.address, server.port);
            settings.game_args = if settings.game_args.trim().is_empty() {
                extra
            } else {
                format!("{} {extra}", settings.game_args.trim())
            };
        }
        let required = JavaVersion::recommended_for_minecraft(&instance.version);
        let resolver = JavaResolver::new();

        let java = if !settings.java_path.trim().is_empty() {
            resolver
                .detect_at(settings.java_path.trim())
                .or_else(|| resolver.find_best(required))
        } else {
            let configured = settings
                .java_paths
                .values()
                .map(|path| path.trim())
                .filter(|path| !path.is_empty())
                .filter_map(|path| resolver.detect_at(path))
                .filter(|java| java.version.major() >= required.major())
                .min_by_key(|java| java.version.major());

            configured
                .or_else(|| resolver.find_best(required))
                .or_else(|| self.state.java.clone())
        };

        // When no compatible Java is installed we no longer abort: the
        // background task downloads Temurin from Adoptium and continues.
        let java_missing = java.is_none();
        let java = java;

        // Record the play session before handing control to the background task.
        if let Some(active) = self
            .state
            .settings
            .instances
            .iter_mut()
            .find(|candidate| candidate.id == instance.id)
        {
            active.last_played_at = Some(Utc::now());
        }
        self.persist_settings();

        let stop_signal = Arc::new(AtomicBool::new(false));
        self.game_stop_signal = Some(stop_signal.clone());
        self.launch_instance_id = Some(instance.id);
        self.state.launching = true;
        self.state.java_downloading = java_missing;
        self.state.console_lines.clear();
        self.state.crash_analysis.clear();
        self.state.crash_context.clear();
        self.state.log_url = None;
        let minimize = instance
            .settings
            .minimize_on_launch
            .unwrap_or(settings.minimize_on_launch);
        if minimize {
            self.minimize_pending = true;
        }
        self.state.status = self.tr("toast.launch_started").to_string();
        self.toast(ToastKind::Info, self.tr("toast.launch_started"));

        let tx = self.tx.clone();
        let progress_tx = self.tx.clone();
        self.runtime.spawn(async move {
            let progress = move |message: String| {
                let _ = progress_tx.send(TaskResult::Progress(message));
            };

            let mut account = account;

            if let Some((id, refresh_token)) = refresh {
                let _ = tx.send(TaskResult::Progress(
                    "Renovando la sesión de Microsoft…".to_string(),
                ));
                let auth = MicrosoftAuth::new(DEFAULT_CLIENT_ID);
                match auth.refresh(&refresh_token).await {
                    Ok(profile) => {
                        let mut microsoft = profile.into_account();
                        microsoft.id = id;
                        account = Account::Microsoft(microsoft.clone()).to_public();
                        let _ = tx.send(TaskResult::AccountUpdated(Box::new(Account::Microsoft(
                            microsoft,
                        ))));
                    }
                    Err(error) => {
                        let _ = tx.send(TaskResult::LaunchFinished {
                            success: false,
                            message: format!("No se pudo renovar la sesión de Microsoft: {error}"),
                            elapsed_seconds: 0,
                        });
                        return;
                    }
                }
            }

            // Automatic Java: download Temurin via Adoptium when missing.
            let java = match java {
                Some(java) => java,
                None => match nexy_minecraft::download_jre(required, &progress).await {
                    Ok(java) => java,
                    Err(error) => {
                        let _ = tx.send(TaskResult::LaunchFinished {
                            success: false,
                            message: format!("No se pudo descargar Java: {error}"),
                            elapsed_seconds: 0,
                        });
                        return;
                    }
                },
            };

            // Optional world backup before the game touches the save files.
            if settings.auto_backup_worlds {
                let backup_instance = instance.clone();
                let keep = settings.backup_keep.max(1);
                progress("Creando copia de seguridad de los mundos…".to_string());
                let backup =
                    tokio::task::spawn_blocking(move || backup_worlds(&backup_instance, keep))
                        .await;
                if let Ok(Ok(Some(path))) = backup {
                    if let Some(name) = path.file_name() {
                        progress(format!("Copia de mundos: {}", name.to_string_lossy()));
                    }
                }
            }

            // Loader instances need their loader installed (or repaired) before
            // the version chain can be resolved and launched. Empty or invalid
            // versions (for example migrated from Electron) are replaced with
            // the newest compatible loader version and persisted.
            if instance.loader != InstanceLoader::Vanilla {
                let installer = LoaderInstaller::new(instance.game_root.clone());
                match installer
                    .install_or_repair(&instance, &java, &progress)
                    .await
                {
                    Ok(outcome) => {
                        if outcome.repaired || outcome.loader_version != instance.loader_version {
                            instance.loader_version = outcome.loader_version.clone();
                            if let Some(entry) = settings
                                .instances
                                .iter_mut()
                                .find(|candidate| candidate.id == instance.id)
                            {
                                entry.loader_version = outcome.loader_version.clone();
                            }
                            settings.last_loader_version = outcome.loader_version.clone();
                            let _ = tx.send(TaskResult::InstanceLoaderVersion {
                                instance_id: instance.id,
                                loader_version: outcome.loader_version,
                            });
                        }
                    }
                    Err(error) => {
                        let _ = tx.send(TaskResult::LaunchFinished {
                            success: false,
                            message: error.to_string(),
                            elapsed_seconds: 0,
                        });
                        return;
                    }
                }
            }

            let mut config = match LaunchConfig::prepare(
                &instance, &java, &settings, &account, progress,
            )
            .await
            {
                Ok(config) => config,
                Err(error) => {
                    let _ = tx.send(TaskResult::LaunchFinished {
                        success: false,
                        message: error.to_string(),
                        elapsed_seconds: 0,
                    });
                    return;
                }
            };

            config.stop_signal = Some(stop_signal.clone());

            // Stream the game output into the live console page.
            // LaunchConfig speaks std::mpsc<String>; bridge it into TaskResult.
            {
                let (line_tx, line_rx) = std::sync::mpsc::channel::<String>();
                let forward_tx = tx.clone();
                std::thread::spawn(move || {
                    while let Ok(line) = line_rx.recv() {
                        let _ = forward_tx.send(TaskResult::ConsoleLine(line));
                    }
                });
                config.log_tx = Some(line_tx);
            }

            let result = tokio::task::spawn_blocking(move || launch_minecraft_sync(config)).await;
            let (message, elapsed_seconds) = match result {
                Ok(Ok(outcome)) => (
                    if outcome.success {
                        String::new()
                    } else {
                        outcome.error.unwrap_or_default()
                    },
                    outcome.elapsed_seconds,
                ),
                Ok(Err(error)) => (error.to_string(), 0),
                Err(error) => (error.to_string(), 0),
            };

            let _ = tx.send(TaskResult::LaunchFinished {
                success: message.is_empty(),
                message,
                elapsed_seconds,
            });
        });
    }

    // --------------------------------------------------------------- mutations

    // ------------------------------------------------------- import / export

    /// Restores a worlds backup zip (entries are `saves/...`) over the instance.
    pub(crate) fn restore_backup(&mut self, file_name: String) {
        let Some(instance) = self.state.active_instance().cloned() else {
            return;
        };
        let archive = instance.game_root.join("backups").join(&file_name);
        let root = instance.game_root.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || match extract_zip_to(&archive, &root) {
            Ok(()) => {
                let _ = tx.send(TaskResult::Status("Copia restaurada.".to_string()));
            }
            Err(error) => {
                let _ = tx.send(TaskResult::Error(format!("restaurar copia: {error}")));
            }
        });
    }

    /// Exports the active instance folder as a `.zip` modpack archive.
    pub(crate) fn export_active_instance(&mut self) {
        let Some(instance) = self.state.active_instance().cloned() else {
            self.toast(ToastKind::Error, self.tr("app.no_instance"));
            return;
        };
        let dest_raw = self.state.export_instance_path.trim().to_string();
        let dest = if dest_raw.is_empty() {
            let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
            instance
                .game_root
                .parent()
                .map(|p| p.to_path_buf())
                .unwrap_or_else(|| PathBuf::from("."))
                .join(format!("{}-{stamp}.zip", slugify(&instance.name)))
        } else {
            PathBuf::from(dest_raw)
        };
        self.state.export_instance_path = dest.display().to_string();
        let root = instance.game_root.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || match zip_dir_to(&root, &dest) {
            Ok(()) => {
                let _ = tx.send(TaskResult::Status(format!(
                    "Modpack exportado: {}",
                    dest.display()
                )));
            }
            Err(error) => {
                let _ = tx.send(TaskResult::Error(format!("exportar: {error}")));
            }
        });
    }

    /// Imports a `.mrpack` (Modrinth) or plain instance `.zip`.
    pub(crate) fn import_modpack(&mut self) {
        let raw = self.state.modpack_path.trim().to_string();
        if raw.is_empty() {
            return;
        }
        let source = PathBuf::from(&raw);
        if !source.is_file() {
            self.toast(
                ToastKind::Error,
                format!("No se encuentra el archivo: {raw}"),
            );
            return;
        }
        let instances_dir = self.store.paths.instances();
        let tx = self.tx.clone();
        std::thread::spawn(move || match import_archive(&source, &instances_dir) {
            Ok(instance) => {
                let _ = tx.send(TaskResult::InstanceImported(Box::new(instance)));
            }
            Err(error) => {
                let _ = tx.send(TaskResult::Error(format!("importar modpack: {error}")));
            }
        });
    }

    /// Scans well-known folders of other launchers for existing instances.
    pub(crate) fn scan_other_launchers(&mut self) {
        self.state.other_instances = scan_other_launcher_instances();
        if self.state.other_instances.is_empty() {
            self.toast(ToastKind::Info, self.tr("instances.no_others"));
        } else {
            let count = self.state.other_instances.len();
            self.toast(
                ToastKind::Success,
                format!("{count} {}", self.tr("instances.import")),
            );
        }
    }

    /// Creates a full independent copy of an existing instance in the launcher directory.
    pub(crate) fn duplicate_instance(&mut self, id: Uuid) {
        let Some(source) = self
            .state
            .settings
            .instances
            .iter()
            .find(|instance| instance.id == id)
            .cloned()
        else {
            return;
        };
        let new_id = Uuid::new_v4();
        let new_name = format!("{} ({})", source.name, self.tr("instances.copy_suffix"));
        let target_root = self.store.paths.instances().join(format!(
            "{}-{}",
            slugify(&new_name),
            &new_id.to_string()[..8]
        ));
        let mut duplicate = source.clone();
        duplicate.id = new_id;
        duplicate.name = new_name;
        duplicate.game_root = target_root.clone();
        duplicate.created_at = Utc::now();
        duplicate.updated_at = duplicate.created_at;
        duplicate.last_played_at = None;
        duplicate.total_playtime_seconds = 0;

        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let result = (|| -> Result<(), String> {
                std::fs::create_dir_all(&target_root).map_err(|error| error.to_string())?;
                for entry in walkdir::WalkDir::new(&source.game_root)
                    .into_iter()
                    .filter_map(Result::ok)
                {
                    let relative = entry
                        .path()
                        .strip_prefix(&source.game_root)
                        .map_err(|error| error.to_string())?;
                    if relative.as_os_str().is_empty() {
                        continue;
                    }
                    let destination = target_root.join(relative);
                    if entry.file_type().is_dir() {
                        std::fs::create_dir_all(&destination).map_err(|error| error.to_string())?;
                    } else if entry.file_type().is_file() {
                        if let Some(parent) = destination.parent() {
                            std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
                        }
                        std::fs::copy(entry.path(), &destination)
                            .map_err(|error| error.to_string())?;
                    }
                }
                Ok(())
            })();

            match result {
                Ok(()) => {
                    let _ = tx.send(TaskResult::InstanceImported(Box::new(duplicate)));
                }
                Err(error) => {
                    let _ = std::fs::remove_dir_all(&target_root);
                    let _ = tx.send(TaskResult::Error(format!("duplicar instancia: {error}")));
                }
            }
        });
    }

    /// Registers an instance found in another launcher without copying its files.
    pub(crate) fn import_other_instance(&mut self, name: String, root: PathBuf, _source: String) {
        if self
            .state
            .settings
            .instances
            .iter()
            .any(|i| i.game_root == root)
        {
            self.toast(ToastKind::Info, self.tr("toast.saved"));
            return;
        }
        let version = self.state.settings.last_version.clone();
        let version = if version.is_empty() {
            "1.21.4".to_string()
        } else {
            version
        };
        let mut instance = Instance::new(name, root, version, InstanceLoader::Vanilla);
        instance.id = Uuid::new_v4();
        let id = instance.id;
        self.state.settings.instances.push(instance);
        self.state.set_active_instance(id);
        self.persist_settings();
        self.state.show_import_instances = false;
        self.toast(ToastKind::Success, self.tr("toast.instance_created"));
    }

    pub(crate) fn create_instance(&mut self) {
        let name = self.state.new_instance_name.trim().to_string();
        if name.is_empty() {
            return;
        }

        let version = self.state.new_instance_version.trim().to_string();
        let loader_name = LOADERS
            .get(self.state.new_instance_loader)
            .copied()
            .unwrap_or("vanilla");
        let loader = loader_name
            .parse::<InstanceLoader>()
            .unwrap_or(InstanceLoader::Vanilla);

        if loader.requires_loader_version()
            && self.state.new_instance_loader_version.trim().is_empty()
        {
            self.toast(
                ToastKind::Error,
                self.tr("instances.loader_version_required"),
            );
            return;
        }

        let slug = slugify(&name);
        let id = Uuid::new_v4();
        let root = self
            .store
            .paths
            .instances()
            .join(format!("{slug}-{}", &id.to_string()[..8]));
        let _ = std::fs::create_dir_all(root.join("mods"));
        let _ = std::fs::create_dir_all(root.join("saves"));

        let install_bundle_after_create =
            self.state.new_instance_install_performance_bundle && loader.requires_loader_version();
        let mut instance = Instance::new(name, root, version.clone(), loader);
        instance.id = id;
        instance.loader_version = self.state.new_instance_loader_version.trim().to_string();
        instance.description = self.state.new_instance_description.trim().to_string();
        if self.state.new_instance_optimize_fps {
            instance.settings.jvm_args = Some(merge_optimized_jvm_args(
                &self.state.settings.jvm_args,
                self.state.settings.memory.max,
            ));
        }
        if self.state.settings.auto_apply_global_templates
            && has_global_templates(&self.store.paths)
        {
            if let Err(error) = apply_global_templates(&self.store.paths, &instance.game_root) {
                self.toast(ToastKind::Error, error.to_string());
            }
        }

        self.state.settings.last_version = version;
        self.state.settings.last_loader = loader_name.to_string();
        self.state.settings.last_loader_version = instance.loader_version.clone();
        self.state.settings.instances.push(instance);
        self.state.set_active_instance(id);

        self.state.show_new_instance = false;
        self.state.new_instance_name.clear();
        self.state.new_instance_description.clear();
        self.state.new_instance_optimize_fps = false;
        self.state.new_instance_install_performance_bundle = false;

        self.persist_settings();
        self.toast(ToastKind::Success, self.tr("toast.instance_created"));
        if install_bundle_after_create {
            self.install_performance_bundle(id);
        }
    }

    pub(crate) fn delete_instance(&mut self, id: Uuid) {
        if self.state.instance_detail == Some(id) {
            self.state.instance_detail = None;
        }
        self.state
            .settings
            .instances
            .retain(|instance| instance.id != id);
        if self.state.selected_instance == Some(id) {
            self.state.selected_instance = self
                .state
                .settings
                .instances
                .first()
                .map(|instance| instance.id);
        }
        if self.state.settings.active_instance_id == Some(id) {
            self.state.settings.active_instance_id = self.state.selected_instance;
        }
        if self.state.mods_instance == Some(id) {
            self.state.mods_instance = self.state.selected_instance;
            self.state.mods.clear();
        }
        self.persist_settings();
    }

    pub(crate) fn add_server(&mut self) {
        let raw = self.state.new_server_address.trim().to_string();
        let Some((host, port)) = normalize_address(&raw) else {
            return;
        };
        let name = if self.state.new_server_name.trim().is_empty() {
            host.clone()
        } else {
            self.state.new_server_name.trim().to_string()
        };

        let server = Server::new(name, host, port);
        let store = FavoriteStore::new(self.store.paths.servers());
        match store.add(server) {
            Ok(servers) => {
                self.state.servers = servers;
                self.state.show_add_server = false;
                self.state.new_server_name.clear();
                self.state.new_server_address.clear();
                self.toast(ToastKind::Success, self.tr("toast.server_added"));
                self.ping_servers();
            }
            Err(error) => self.toast(ToastKind::Error, error.to_string()),
        }
    }

    pub(crate) fn delete_server(&mut self, id: Uuid) {
        let store = FavoriteStore::new(self.store.paths.servers());
        match store.remove(&id) {
            Ok(servers) => {
                self.state.servers = servers;
                self.state.statuses.remove(&id);
                self.toast(ToastKind::Info, self.tr("toast.removed"));
            }
            Err(error) => self.toast(ToastKind::Error, error.to_string()),
        }
    }

    pub(crate) fn add_offline_account(&mut self) {
        match offline::create_offline(&self.state.offline_name) {
            Some((account, _uuid)) => {
                let account = Account::Offline(account);
                let id = account.id();
                self.state.accounts.push(account);
                self.state.set_active_account(id);
                self.state.offline_name.clear();
                self.state.show_add_account = false;
                self.persist_accounts();
                self.persist_settings();
                self.toast(ToastKind::Success, self.tr("accounts.added"));
            }
            None => {
                self.toast(ToastKind::Error, self.tr("accounts.invalid_username"));
            }
        }
    }

    pub(crate) fn remove_account(&mut self, id: Uuid) {
        self.state.accounts.retain(|account| account.id() != id);
        if self.state.settings.active_account_id == Some(id) {
            self.state.settings.active_account_id =
                self.state.accounts.first().map(|account| account.id());
        }
        self.persist_accounts();
        self.persist_settings();
        self.toast(ToastKind::Info, self.tr("accounts.removed"));
    }

    pub(crate) fn create_local_server(&mut self) {
        let name = if self.state.local_name.trim().is_empty() {
            "Servidor local".to_string()
        } else {
            self.state.local_name.trim().to_string()
        };
        let port = self.state.local_port.trim().parse::<u16>().unwrap_or(25565);

        let directory = self
            .store
            .paths
            .root
            .join("local-servers")
            .join(slugify(&name));

        let config = LocalServerConfig {
            name,
            directory,
            version: self.state.local_version.trim().to_string(),
            port,
            max_players: 20,
            online_mode: true,
            motd: "Servidor de NexyLauncher".to_string(),
            memory_mb: self.state.local_memory,
            java_path: self.state.java.as_ref().map(|java| java.java_exe()),
        };

        let manager = LocalServerManager::new(config);
        let _ = manager.prepare();
        self.local_servers.push(manager);
        self.state.show_new_local = false;
        self.state.local_name.clear();
    }

    // ------------------------------------------------------------------- tasks

    fn poll_tasks(&mut self) {
        while let Ok(result) = self.rx.try_recv() {
            match result {
                TaskResult::Status(message) => {
                    self.state.status = message.clone();
                    self.toast(ToastKind::Success, message);
                }
                TaskResult::Progress(message) => {
                    self.state.status = message;
                }
                TaskResult::Error(message) => {
                    self.state.loader_version_loading = false;
                    self.state.installing_project = None;
                    self.state.installing_performance_bundle = false;
                    self.state.java_downloading = false;
                    self.state.ai_loading = false;
                    self.state.checking_updates = false;
                    self.state.search_loading = false;
                    self.state.installing_performance_bundle = false;
                    self.state.uploading_log = false;
                    self.state.status = message.clone();
                    self.toast(ToastKind::Error, message);
                }
                TaskResult::ConsoleLine(line) => {
                    self.state.console_lines.push(line);
                    if self.state.console_lines.len() > 800 {
                        self.state.console_lines.remove(0);
                    }
                }
                TaskResult::LogUploaded(url) => {
                    self.state.uploading_log = false;
                    self.state.log_url = Some(url.clone());
                    self.ctx.copy_text(url.clone());
                    self.toast(ToastKind::Success, format!("mclo.gs: {url}"));
                }
                TaskResult::AiReply(text) => {
                    self.state.ai_loading = false;
                    self.state.ai_messages.push(("assistant".to_string(), text));
                }
                TaskResult::ModUpdates(updates) => {
                    self.state.checking_updates = false;
                    let count = updates.len();
                    self.state.mod_updates = updates;
                    if count == 0 {
                        self.toast(ToastKind::Info, self.tr("mods.no_updates"));
                    } else {
                        self.toast(
                            ToastKind::Success,
                            format!("{count} {}", self.tr("mods.updates_available")),
                        );
                    }
                }
                TaskResult::SkinLoaded(id, bytes) => {
                    let key = format!("skin:{id}");
                    if let Ok(decoded) = image::load_from_memory(&bytes) {
                        let decoded = decoded.to_rgba8();
                        let size = [decoded.width() as usize, decoded.height() as usize];
                        let pixels =
                            egui::ColorImage::from_rgba_unmultiplied(size, decoded.as_raw());
                        let texture =
                            self.ctx
                                .load_texture(&key, pixels, egui::TextureOptions::LINEAR);
                        self.state.textures.insert(key, texture);
                    } else {
                        self.state.texture_failed.insert(key);
                    }
                }
                TaskResult::RemoteImageLoaded(url, bytes) => {
                    self.state.remote_images_requested.remove(&url);
                    let key = format!("remote:{url}");
                    if let Some(bytes) = bytes {
                        if let Ok(decoded) = image::load_from_memory(&bytes) {
                            let decoded = decoded.to_rgba8();
                            let size = [decoded.width() as usize, decoded.height() as usize];
                            let pixels =
                                egui::ColorImage::from_rgba_unmultiplied(size, decoded.as_raw());
                            let texture =
                                self.ctx
                                    .load_texture(&key, pixels, egui::TextureOptions::LINEAR);
                            self.state.textures.insert(key, texture);
                        } else {
                            self.state.texture_failed.insert(key);
                        }
                    } else {
                        self.state.texture_failed.insert(key);
                    }
                }
                TaskResult::UpdateAvailable(version) => {
                    self.state.update_available = Some(version);
                }
                TaskResult::InstanceImported(instance) => {
                    self.state.installing_project = None;
                    let id = instance.id;
                    if !self
                        .state
                        .settings
                        .instances
                        .iter()
                        .any(|existing| existing.game_root == instance.game_root)
                    {
                        self.state.settings.instances.push(*instance);
                    }
                    self.state.set_active_instance(id);
                    self.state.instance_detail = Some(id);
                    self.state.page = Page::Instances;
                    self.persist_settings();
                    self.state.mods_loaded = false;
                    self.toast(ToastKind::Success, self.tr("toast.instance_created"));
                }
                TaskResult::DataDirChanged(result) => match result {
                    Ok(()) => {
                        self.state.data_dir_restart = true;
                        self.toast(ToastKind::Success, self.tr("toast.data_copied"));
                    }
                    Err(error) => {
                        self.toast(
                            ToastKind::Error,
                            format!("{}: {error}", self.tr("toast.data_copy_failed")),
                        );
                    }
                },
                TaskResult::Accounts(accounts) => {
                    self.state.accounts = accounts;
                }
                TaskResult::AccountUpdated(account) => {
                    let id = account.id();
                    if let Some(existing) = self
                        .state
                        .accounts
                        .iter_mut()
                        .find(|candidate| candidate.id() == id)
                    {
                        *existing = *account;
                    } else {
                        self.state.accounts.push(*account);
                    }
                    self.persist_accounts();
                }
                TaskResult::DeviceCode(code) => {
                    self.state.device_code = Some(code.clone());
                    let tx = self.tx.clone();
                    self.runtime.spawn(async move {
                        let auth = MicrosoftAuth::new(DEFAULT_CLIENT_ID);
                        match auth.poll_device_code(&code).await {
                            Ok(profile) => {
                                let account = Account::Microsoft(profile.into_account());
                                let _ = tx.send(TaskResult::LoginOk(Box::new(account)));
                            }
                            Err(error) => {
                                let _ = tx.send(TaskResult::LoginFailed(error.to_string()));
                            }
                        }
                    });
                }
                TaskResult::LoginOk(account) => {
                    let id = account.id();
                    let exists = self
                        .state
                        .accounts
                        .iter()
                        .any(|existing| existing.uuid() == account.uuid());
                    if !exists {
                        self.state.accounts.push(*account);
                    }
                    self.state.set_active_account(id);
                    self.state.device_code = None;
                    self.state.show_add_account = false;
                    self.persist_accounts();
                    self.persist_settings();
                    self.toast(ToastKind::Success, self.tr("accounts.added"));
                }
                TaskResult::LoginFailed(message) => {
                    let truncated = message.chars().take(200).collect::<String>().to_string()
                        + if message.len() > 200 { "..." } else { "" };
                    self.state.device_code = None;
                    self.toast(ToastKind::Error, truncated);
                }
                TaskResult::JavaDetected(java) => {
                    self.state.java_checked = true;
                    if let Some(java) = &java {
                        self.state.status = format!("Java {}", java.version);
                    }
                    self.state.java = java;
                }
                TaskResult::ServersPinged(results) => {
                    self.state.ping_loading = false;
                    for (id, status) in results {
                        self.state.statuses.insert(id, status);
                    }
                }
                TaskResult::ModsScanned(mods) => {
                    self.state.mods_loading = false;
                    self.state.mods_loaded = true;
                    self.state.mods = mods;
                }
                TaskResult::ModSearch {
                    request_id,
                    project_type,
                    results,
                } => {
                    if request_id == self.state.mod_search_generation
                        && project_type == self.state.modrinth_project_type
                    {
                        self.state.search_loading = false;
                        self.state.mod_search = results;
                    }
                }
                TaskResult::ModInstalled(count) => {
                    self.state.installing_project = None;
                    self.toast(
                        ToastKind::Success,
                        format!("{} ({count})", self.tr("toast.mod_installed")),
                    );
                    self.refresh_mods();
                }
                TaskResult::ContentPackInstalled(count) => {
                    self.state.installing_project = None;
                    self.toast(
                        ToastKind::Success,
                        format!("{} ({count})", self.tr("mods.content_installed")),
                    );
                }
                TaskResult::PerformanceBundleInstalled(count) => {
                    self.state.installing_performance_bundle = false;
                    self.toast(
                        ToastKind::Success,
                        format!("{} ({count})", self.tr("instances.performance_bundle")),
                    );
                    self.refresh_mods();
                }
                TaskResult::LoaderVersion {
                    request_id,
                    version,
                } => {
                    if request_id == self.state.loader_versions_request {
                        self.state.loader_version_loading = false;
                        self.state.new_instance_loader_version = version.clone();
                        if !self
                            .state
                            .new_instance_loader_versions
                            .iter()
                            .any(|candidate| candidate == &version)
                        {
                            self.state
                                .new_instance_loader_versions
                                .insert(0, version.clone());
                        }
                        self.toast(
                            ToastKind::Success,
                            format!("Cargador más reciente: {version}"),
                        );
                    }
                }
                TaskResult::LoaderVersions {
                    request_id,
                    versions,
                } => {
                    if request_id == self.state.loader_versions_request {
                        self.state.loader_version_loading = false;
                        let current = self.state.new_instance_loader_version.trim().to_string();
                        let current_is_valid =
                            !current.is_empty() && versions.iter().any(|v| v == &current);
                        let first = versions.first().cloned();
                        self.state.new_instance_loader_versions = versions;
                        if !current_is_valid {
                            if let Some(first) = first {
                                self.state.new_instance_loader_version = first;
                            }
                        }
                        self.toast(ToastKind::Success, self.tr("toast.versions_loaded"));
                    }
                }
                TaskResult::LoaderVersionsFailed {
                    request_id,
                    message,
                } => {
                    if request_id == self.state.loader_versions_request {
                        self.state.loader_version_loading = false;
                        self.toast(ToastKind::Error, message);
                    }
                }
                TaskResult::InstanceLoaderVersion {
                    instance_id,
                    loader_version,
                } => {
                    if let Some(instance) = self
                        .state
                        .settings
                        .instances
                        .iter_mut()
                        .find(|instance| instance.id == instance_id)
                    {
                        instance.loader_version = loader_version.clone();
                    }
                    self.state.settings.last_loader_version = loader_version;
                    self.persist_settings();
                }
                TaskResult::WorldsBackedUp(path) => match path {
                    Some(path) => {
                        let name = path
                            .file_name()
                            .map(|name| name.to_string_lossy().to_string())
                            .unwrap_or_else(|| path.display().to_string());
                        self.toast(ToastKind::Success, format!("Copia de mundos: {name}"));
                    }
                    None => self.toast(ToastKind::Info, self.tr("content.no_worlds")),
                },
                TaskResult::Versions(versions) => {
                    self.state.versions_loading = false;
                    self.state.versions = versions;
                }
                TaskResult::LaunchFinished {
                    success,
                    message,
                    elapsed_seconds,
                } => {
                    self.state.launching = false;
                    self.state.java_downloading = false;
                    self.game_stop_signal = None;
                    if let Some(instance_id) = self.launch_instance_id.take() {
                        if elapsed_seconds > 0 {
                            if let Some(instance) = self
                                .state
                                .settings
                                .instances
                                .iter_mut()
                                .find(|instance| instance.id == instance_id)
                            {
                                instance.total_playtime_seconds = instance
                                    .total_playtime_seconds
                                    .saturating_add(elapsed_seconds);
                                self.persist_settings();
                            }
                        }
                        if !success {
                            if let Some(instance) = self
                                .state
                                .settings
                                .instances
                                .iter()
                                .find(|instance| instance.id == instance_id)
                            {
                                self.state.crash_context = instance_crash_context(instance);
                            }
                        }
                    }
                    if success {
                        self.toast(ToastKind::Info, self.tr("app.stopped"));
                    } else if message.is_empty() {
                        self.toast(ToastKind::Error, self.tr("toast.launch_failed"));
                    } else {
                        let joined = self.state.console_lines.join("\n");
                        let crash_input = if joined.trim().is_empty() {
                            message.clone()
                        } else {
                            format!("{joined}\n{message}")
                        };
                        self.state.crash_analysis = analyze_crash_log(&crash_input);
                        self.toast(ToastKind::Error, message);
                    }
                }
                TaskResult::LocalJarDownloaded(message) => {
                    self.toast(ToastKind::Success, message);
                }
                TaskResult::LocalServerStarted(message) => {
                    self.toast(ToastKind::Success, message);
                }
                TaskResult::LocalServerStopped(message) => {
                    self.toast(ToastKind::Info, message);
                }
            }
        }
    }

    // -------------------------------------------------------------------- draw

    fn nav(&mut self, ui: &mut egui::Ui) {
        let rail = ui.max_rect();
        glow(
            ui,
            egui::pos2(rail.left() + 30.0, rail.top()),
            280.0,
            theme::with_alpha(Palette::accent(), 26),
        );

        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(36.0, 36.0), egui::Sense::hover());
            if let Some(logo) = &self.logo {
                ui.painter().image(
                    logo.id(),
                    rect,
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    egui::Color32::WHITE,
                );
            } else {
                ui.painter().rect_filled(rect, 11.0, Palette::accent());
                ui.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    "N",
                    egui::FontId::proportional(20.0),
                    Palette::on_accent(),
                );
            }
            ui.add_space(2.0);
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("NexyLauncher")
                        .size(16.0)
                        .strong()
                        .color(Palette::text()),
                );
                ui.label(
                    RichText::new(self.tr("app.tagline"))
                        .size(10.0)
                        .color(Palette::muted_text()),
                );
            });
        });

        ui.add_space(24.0);

        for page in Page::ALL {
            let selected = self.state.page == page;
            if nav_item(ui, page.glyph(), self.tr(page.label_key()), selected).clicked() {
                self.state.page = page;
            }
            ui.add_space(3.0);
        }

        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            // Java status
            ui.horizontal(|ui| {
                let (color, text) = match &self.state.java {
                    Some(java) => (Palette::GREEN, format!("Java {}", java.version)),
                    None if self.state.java_checked => (Palette::YELLOW, "Java —".to_string()),
                    None => (Palette::muted_text(), self.tr("common.loading").to_string()),
                };
                let (rect, _) = ui.allocate_exact_size(egui::vec2(9.0, 9.0), egui::Sense::hover());
                ui.painter().circle_filled(rect.center(), 3.5, color);
                ui.label(RichText::new(text).size(10.5).color(Palette::dim()));
            });

            ui.add_space(8.0);

            // Language + theme quick switches
            ui.horizontal(|ui| {
                let language = self.lang();
                let code = if matches!(language, Language::English) {
                    "EN"
                } else {
                    "ES"
                };
                if ghost_button(ui, code)
                    .on_hover_text(t(&language, "common.language"))
                    .clicked()
                {
                    self.state.settings.language = if matches!(language, Language::English) {
                        Language::Spanish
                    } else {
                        Language::English
                    };
                    self.persist_settings();
                }
                ui.label(
                    RichText::new(language.native_name())
                        .size(11.0)
                        .color(Palette::muted_text()),
                );

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if theme_button(ui)
                        .on_hover_text(t(&language, "common.theme"))
                        .clicked()
                    {
                        const THEMES: [Theme; 7] = [
                            Theme::Violet,
                            Theme::Emerald,
                            Theme::Amber,
                            Theme::Azure,
                            Theme::Rose,
                            Theme::Dark,
                            Theme::Light,
                        ];
                        let index = THEMES
                            .iter()
                            .position(|theme| theme == &self.state.settings.theme)
                            .unwrap_or(0);
                        self.state.settings.theme = THEMES[(index + 1) % THEMES.len()].clone();
                        self.persist_settings();
                    }
                });
            });

            ui.add_space(10.0);

            // Account card
            let account = self.state.active_account().cloned();
            let account_name = account
                .as_ref()
                .map(|account| account.name().to_string())
                .unwrap_or_else(|| self.tr("common.guest").to_string());
            let account_kind = match &account {
                Some(account) if account.is_microsoft() => t(&self.lang(), "accounts.microsoft"),
                Some(_) => t(&self.lang(), "accounts.offline"),
                None => self.tr("home.add_account"),
            };

            let response = egui::Frame::none()
                .fill(Palette::panel())
                .stroke(egui::Stroke::new(1.0_f32, Palette::panel_hover()))
                .rounding(12.0)
                .inner_margin(egui::Margin::symmetric(10.0, 9.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        avatar(ui, &account_name, 30.0);
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(&account_name)
                                    .size(12.5)
                                    .strong()
                                    .color(Palette::text()),
                            );
                            ui.label(
                                RichText::new(account_kind)
                                    .size(10.0)
                                    .color(Palette::muted_text()),
                            );
                        });
                    });
                })
                .response
                .interact(egui::Sense::click());

            if response.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if response.clicked() {
                self.state.page = Page::Accounts;
            }
        });
    }

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("NexyLauncher")
                    .size(12.0)
                    .strong()
                    .color(Palette::text_soft()),
            );
            ui.label(RichText::new("/").size(12.0).color(Palette::dim()));
            ui.label(
                RichText::new(self.tr(self.state.page.label_key()))
                    .size(12.0)
                    .color(Palette::accent()),
            );

            // Quick selectors ------------------------------------------------
            ui.add_space(10.0);
            let instances_q: Vec<(Uuid, String)> = self
                .state
                .settings
                .instances
                .iter()
                .map(|i| (i.id, format!("{} · {}", i.name, i.version)))
                .collect();
            let selected_instance_name = self
                .state
                .active_instance()
                .map(|i| format!("{} · {}", i.name, i.version))
                .unwrap_or_else(|| self.tr("home.no_selection").to_string());
            ui.label(
                RichText::new(self.tr("mods.instance"))
                    .size(11.0)
                    .color(Palette::muted_text()),
            );
            egui::ComboBox::from_id_salt("top-instance")
                .selected_text(selected_instance_name)
                .width(190.0)
                .show_ui(ui, |ui| {
                    for (id, label) in &instances_q {
                        let mut sel = self.state.selected_instance;
                        if ui
                            .selectable_value(&mut sel, Some(*id), label.clone())
                            .clicked()
                        {
                            self.state.set_active_instance(*id);
                            self.persist_settings();
                            self.state.mods_loaded = false;
                        }
                    }
                });

            ui.add_space(6.0);
            let accounts_q: Vec<(Uuid, String)> = self
                .state
                .accounts
                .iter()
                .map(|a| (a.id(), a.name().to_string()))
                .collect();
            let selected_account_name = self
                .state
                .active_account()
                .map(|a| a.name().to_string())
                .unwrap_or_else(|| self.tr("common.guest").to_string());
            ui.label(
                RichText::new(self.tr("common.account"))
                    .size(11.0)
                    .color(Palette::muted_text()),
            );
            egui::ComboBox::from_id_salt("top-account")
                .selected_text(selected_account_name)
                .width(150.0)
                .show_ui(ui, |ui| {
                    for (id, label) in &accounts_q {
                        let mut sel = self.state.settings.active_account_id;
                        if ui
                            .selectable_value(&mut sel, Some(*id), label.clone())
                            .clicked()
                        {
                            self.state.set_active_account(*id);
                            self.persist_settings();
                            self.persist_accounts();
                        }
                    }
                });

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let account_name = self
                    .state
                    .active_account()
                    .map(|account| account.name().to_string())
                    .unwrap_or_else(|| self.tr("common.guest").to_string());
                avatar(ui, &account_name, 30.0);
                ui.add_space(2.0);
                ui.label(
                    RichText::new(&account_name)
                        .size(12.5)
                        .color(Palette::text_soft()),
                );

                ui.add_space(14.0);

                // Minimize sidebar button
                let _rect = ui.allocate_exact_size(egui::vec2(28.0, 28.0), egui::Sense::click());
                if ui
                    .button(if self.state.sidebar_collapsed {
                        "▶"
                    } else {
                        "◀"
                    })
                    .on_hover_text(self.tr("common.toggle_sidebar"))
                    .clicked()
                {
                    self.state.sidebar_collapsed = !self.state.sidebar_collapsed;
                    // No need to persist, just update state
                }

                if self.is_busy() {
                    ui.spinner();
                    ui.label(
                        RichText::new(self.tr("app.busy"))
                            .size(11.5)
                            .color(Palette::muted_text()),
                    );
                } else if !self.state.status.is_empty() {
                    ui.add(
                        egui::Label::new(
                            RichText::new(&self.state.status)
                                .size(11.5)
                                .color(Palette::muted_text()),
                        )
                        .truncate(),
                    );
                }
            });
        });
    }

    fn central(&mut self, ui: &mut egui::Ui) {
        let rect = ui.max_rect();
        glow(
            ui,
            egui::pos2(rect.right() - 80.0, rect.top() + 40.0),
            420.0,
            theme::with_alpha(Palette::accent(), 18),
        );
        glow(
            ui,
            egui::pos2(rect.left() + 60.0, rect.bottom() - 40.0),
            360.0,
            theme::with_alpha(Palette::accent(), 10),
        );

        if let Some(version) = self.state.update_available.clone() {
            let lang = self.lang();
            card(ui, Palette::panel(), |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("{}: v{version}", t(&lang, "app.update_available")))
                            .size(12.5)
                            .strong()
                            .color(Palette::accent()),
                    );
                    if primary_button(ui, t(&lang, "app.update_download")).clicked() {
                        let _ = std::process::Command::new("cmd")
                            .args([
                                "/C",
                                "start",
                                "",
                                "https://github.com/Nexysito/nexy-launcher/releases/latest",
                            ])
                            .spawn();
                    }
                    if ghost_button(ui, t(&lang, "app.update_dismiss")).clicked() {
                        self.state.settings.dismissed_update_version = version.clone();
                        self.state.update_available = None;
                        self.persist_settings();
                    }
                });
            });
            ui.add_space(10.0);
        }

        egui::ScrollArea::vertical()
            .auto_shrink([false; 2])
            .show(ui, |ui| {
                let elapsed = self.page_changed.elapsed().as_secs_f32();
                let t = ease_out_cubic((elapsed / 0.24).min(1.0));
                ui.add_space((1.0 - t) * 14.0);
                ui.scope(|ui| {
                    ui.multiply_opacity(0.15 + 0.85 * t);
                    match self.state.page {
                        Page::Home => pages::home::show(self, ui),
                        Page::Instances => pages::instances::show(self, ui),
                        Page::Mods => pages::mods::show(self, ui),
                        Page::Servers => pages::servers::show(self, ui),
                        Page::Content => pages::content::show(self, ui),
                        Page::Console => pages::console::show(self, ui),
                        Page::Assistant => pages::assistant::show(self, ui),
                        Page::Settings => pages::settings::show(self, ui),
                        Page::Accounts => pages::accounts::show(self, ui),
                    }
                });
                if t < 1.0 {
                    ui.ctx().request_repaint_after(Duration::from_millis(16));
                }
            });
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        // Each dialog has its own close button, no full-screen backdrop
        // to avoid blocking interaction with the dialogs
        if self.state.show_new_instance {
            self.new_instance_dialog(ctx);
        }
        if self.state.show_add_server {
            self.add_server_dialog(ctx);
        }
        if self.state.show_add_account {
            self.add_account_dialog(ctx);
        }
        if self.state.show_new_local {
            self.new_local_dialog(ctx);
        }
        if self.state.show_instance_edit.is_some() {
            self.instance_edit_dialog(ctx);
        }
        if self.state.device_code.is_some() {
            self.device_code_dialog(ctx);
        }
        if self.state.confirm.is_some() {
            self.confirm_dialog(ctx);
        }
        if self.state.show_import_instances {
            self.import_instances_dialog(ctx);
        }
    }

    fn window(title: &str) -> egui::Window<'static> {
        egui::Window::new(title.to_string())
            .collapsible(false)
            .resizable(false)
            // Bound the auto-sizing window: unbounded content would stretch it
            // over the whole viewport and block the UI behind it.
            .min_width(360.0)
            .max_width(560.0)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
    }

    fn new_instance_dialog(&mut self, ctx: &egui::Context) {
        let lang = self.lang();
        let show_snapshots = self.state.settings.show_snapshots;
        let query = self.state.new_instance_version_query.trim().to_lowercase();
        let versions: Vec<_> = self
            .state
            .versions
            .iter()
            .filter(|e| show_snapshots || matches!(e.version_type, VersionType::Release))
            .filter(|e| query.is_empty() || e.id.to_lowercase().contains(&query))
            .cloned()
            .collect();
        let mut open = true;
        Self::window(t(&lang, "dialog.new_instance")).show(ctx, |ui| {
            ui.set_min_width(430.0);

            // Preload the loader version list for the preselected
            // loader + Minecraft version once per dialog session.
            if self.state.new_instance_loader != 0
                && !self.state.new_instance_loader_requested
                && !self.state.loader_version_loading
                && self.state.new_instance_loader_versions.is_empty()
            {
                self.state.new_instance_loader_requested = true;
                self.load_loader_versions();
            }

            text_field(
                ui,
                &lang,
                "instances.name",
                &mut self.state.new_instance_name,
            );

            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(t(&lang, "common.search"))
                        .size(11.5)
                        .color(Palette::muted_text()),
                );
                ui.add(
                    egui::TextEdit::singleline(&mut self.state.new_instance_version_query)
                        .hint_text("1.21")
                        .desired_width(220.0)
                        .margin(egui::vec2(8.0, 6.0)),
                );
                let mut ss = self.state.settings.show_snapshots;
                if ui
                    .checkbox(&mut ss, t(&lang, "settings.show_snapshots"))
                    .changed()
                {
                    self.state.settings.show_snapshots = ss;
                    self.persist_settings();
                }
            });
            ui.add_space(4.0);

            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(t(&lang, "instances.loader"))
                            .size(12.0)
                            .color(Palette::muted_text()),
                    );
                    let before_loader = self.state.new_instance_loader;
                    egui::ComboBox::from_id_salt("new-loader")
                        .selected_text(loader_label(self.state.new_instance_loader))
                        .width(150.0)
                        .show_ui(ui, |ui| {
                            for (index, _) in LOADERS.iter().enumerate() {
                                ui.selectable_value(
                                    &mut self.state.new_instance_loader,
                                    index,
                                    loader_label(index),
                                );
                            }
                        });
                    if self.state.new_instance_loader != before_loader {
                        self.state.new_instance_loader_version.clear();
                        self.state.new_instance_loader_versions.clear();
                        self.state.new_instance_loader_requested = false;
                        self.cancel_loader_version_request();
                        self.state.new_instance_loader_requested =
                            self.state.new_instance_loader != 0;
                        self.load_loader_versions();
                    }
                });

                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(t(&lang, "instances.game_version"))
                            .size(12.0)
                            .color(Palette::muted_text()),
                    );
                    let before_version = self.state.new_instance_version.clone();
                    egui::ComboBox::from_id_salt("new-version")
                        .selected_text(self.state.new_instance_version.clone())
                        .width(190.0)
                        .show_ui(ui, |ui| {
                            for entry in versions.iter().take(60) {
                                ui.selectable_value(
                                    &mut self.state.new_instance_version,
                                    entry.id.clone(),
                                    entry.id.clone(),
                                );
                            }
                        });
                    if self.state.new_instance_version != before_version
                        && self.state.new_instance_loader != 0
                    {
                        self.state.new_instance_loader_version.clear();
                        self.state.new_instance_loader_versions.clear();
                        self.state.new_instance_loader_requested = false;
                        self.cancel_loader_version_request();
                        self.state.new_instance_loader_requested = true;
                        self.load_loader_versions();
                    }
                });
            });

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(t(&lang, "instances.loader_version"))
                            .size(12.0)
                            .color(Palette::muted_text()),
                    );
                    let selected = if self.state.new_instance_loader_version.is_empty() {
                        t(&lang, "instances.loader_versions_placeholder").to_string()
                    } else {
                        self.state.new_instance_loader_version.clone()
                    };
                    let versions_list = self.state.new_instance_loader_versions.clone();
                    egui::ComboBox::from_id_salt("new-loader-version")
                        .selected_text(selected)
                        .width(240.0)
                        .show_ui(ui, |ui| {
                            if versions_list.is_empty() {
                                ui.label(
                                    RichText::new(t(&lang, "instances.loader_versions_empty"))
                                        .size(11.0)
                                        .color(Palette::muted_text()),
                                );
                            } else {
                                for v in versions_list.iter().take(120) {
                                    ui.selectable_value(
                                        &mut self.state.new_instance_loader_version,
                                        v.clone(),
                                        v.clone(),
                                    );
                                }
                            }
                        });
                });
                if self.state.new_instance_loader != 0 {
                    if soft_button(ui, t(&lang, "common.auto")).clicked() {
                        self.detect_loader_version();
                    }
                    if self.state.loader_version_loading {
                        ui.spinner();
                    }
                }
            });
            ui.add_space(4.0);
            text_field(
                ui,
                &lang,
                "instances.description",
                &mut self.state.new_instance_description,
            );
            ui.checkbox(
                &mut self.state.new_instance_optimize_fps,
                t(&lang, "instances.optimize_on_create"),
            );
            if soft_button(ui, t(&lang, "instances.optimize_fps")).clicked() {
                self.state.new_instance_optimize_fps = true;
            }
            if self.state.new_instance_loader != 0 {
                ui.checkbox(
                    &mut self.state.new_instance_install_performance_bundle,
                    t(&lang, "instances.performance_bundle_on_create"),
                );
            }

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if primary_button(ui, t(&lang, "common.create")).clicked() {
                    self.create_instance();
                    open = false;
                }
                if soft_button(ui, t(&lang, "common.cancel")).clicked() {
                    self.state.show_new_instance = false;
                    open = false;
                }
            });
        });
        if !open {
            self.state.show_new_instance = false;
        }
    }

    fn import_instances_dialog(&mut self, ctx: &egui::Context) {
        let lang = self.lang();
        let mut open = true;
        Self::window(t(&lang, "instances.import")).show(ctx, |ui| {
            ui.set_min_width(470.0);

            section(ui, t(&lang, "instances.import_modpack"));
            text_field(ui, &lang, "common.path", &mut self.state.modpack_path);
            muted(ui, ".mrpack / .zip");
            if primary_button(ui, t(&lang, "instances.import_modpack")).clicked() {
                self.import_modpack();
                open = false;
            }

            divider(ui);
            section(ui, t(&lang, "instances.export"));
            text_field(
                ui,
                &lang,
                "common.path",
                &mut self.state.export_instance_path,
            );
            muted(ui, ".zip");
            if soft_button(ui, t(&lang, "instances.export")).clicked() {
                self.export_active_instance();
            }

            divider(ui);
            section(ui, t(&lang, "instances.scan_others"));
            if soft_button(ui, t(&lang, "instances.scan_others")).clicked() {
                self.scan_other_launchers();
            }
            if self.state.other_instances.is_empty() {
                muted(ui, t(&lang, "instances.no_others"));
            } else {
                let others = self.state.other_instances.clone();
                egui::ScrollArea::vertical()
                    .max_height(180.0)
                    .show(ui, |ui| {
                        for (name, path, source) in &others {
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(
                                        RichText::new(name.clone())
                                            .size(12.5)
                                            .strong()
                                            .color(Palette::text()),
                                    );
                                    ui.label(
                                        RichText::new(format!("{source} · {}", path.display()))
                                            .size(10.0)
                                            .color(Palette::muted_text()),
                                    );
                                });
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if primary_button(ui, t(&lang, "common.add")).clicked() {
                                            self.import_other_instance(
                                                name.clone(),
                                                path.clone(),
                                                source.clone(),
                                            );
                                        }
                                    },
                                );
                            });
                            ui.separator();
                        }
                    });
            }

            ui.add_space(10.0);
            if soft_button(ui, t(&lang, "common.close")).clicked() {
                open = false;
            }
        });
        if !open {
            self.state.show_import_instances = false;
        }
    }

    fn instance_edit_dialog(&mut self, ctx: &egui::Context) {
        let lang = self.lang();
        let mut open = true;

        Self::window(t(&lang, "instances.edit")).show(ctx, |ui| {
            ui.set_min_width(470.0);

            text_field(ui, &lang, "instances.name", &mut self.state.edit_name);
            text_field(
                ui,
                &lang,
                "instances.description",
                &mut self.state.edit_description,
            );

            divider(ui);
            section(ui, t(&lang, "common.memory"));
            ui.checkbox(
                &mut self.state.edit_override_memory,
                t(&lang, "instances.override_memory"),
            );
            ui.add_enabled_ui(self.state.edit_override_memory, |ui| {
                if !self.state.edit_override_memory {
                    muted(ui, t(&lang, "instances.use_global"));
                }
                ui.horizontal(|ui| {
                    ui.add(
                        egui::DragValue::new(&mut self.state.edit_memory_min)
                            .range(1..=64)
                            .suffix(" GB"),
                    );
                    ui.label("—");
                    ui.add(
                        egui::DragValue::new(&mut self.state.edit_memory_max)
                            .range(1..=64)
                            .suffix(" GB"),
                    );
                });
            });

            divider(ui);
            section(ui, t(&lang, "settings.resolution"));
            ui.checkbox(
                &mut self.state.edit_override_resolution,
                t(&lang, "instances.override_resolution"),
            );
            ui.add_enabled_ui(self.state.edit_override_resolution, |ui| {
                ui.horizontal(|ui| {
                    ui.add(
                        egui::DragValue::new(&mut self.state.edit_resolution_width)
                            .range(320..=7680)
                            .suffix(" px"),
                    );
                    ui.label("×");
                    ui.add(
                        egui::DragValue::new(&mut self.state.edit_resolution_height)
                            .range(240..=4320)
                            .suffix(" px"),
                    );
                    ui.checkbox(
                        &mut self.state.edit_fullscreen,
                        t(&lang, "settings.fullscreen"),
                    );
                });
            });

            divider(ui);
            section(ui, "Java");
            ui.checkbox(
                &mut self.state.edit_override_java,
                t(&lang, "instances.override_java"),
            );
            ui.add_enabled_ui(self.state.edit_override_java, |ui| {
                text_field(
                    ui,
                    &lang,
                    "settings.java_path",
                    &mut self.state.edit_java_path,
                );
            });
            text_field(
                ui,
                &lang,
                "settings.jvm_args",
                &mut self.state.edit_jvm_args,
            );
            if soft_button(ui, t(&lang, "instances.optimize_fps")).clicked() {
                let heap = if self.state.edit_override_memory {
                    self.state.edit_memory_max
                } else {
                    self.state.settings.memory.max
                };
                let base_args = if self.state.edit_jvm_args.trim().is_empty() {
                    self.state.settings.jvm_args.clone()
                } else {
                    self.state.edit_jvm_args.clone()
                };
                self.state.edit_jvm_args = merge_optimized_jvm_args(&base_args, heap);
            }
            text_field(
                ui,
                &lang,
                "settings.game_args",
                &mut self.state.edit_game_args,
            );
            text_field(ui, &lang, "instances.cover", &mut self.state.edit_cover);
            muted(
                ui,
                "icono.png / cover.png en la carpeta, o una ruta completa",
            );

            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if primary_button(ui, t(&lang, "common.save")).clicked() {
                    self.save_instance_edit();
                    open = false;
                }
                if soft_button(ui, t(&lang, "common.cancel")).clicked() {
                    open = false;
                }
            });
        });

        if !open {
            self.state.show_instance_edit = None;
        }
    }

    fn add_server_dialog(&mut self, ctx: &egui::Context) {
        let lang = self.lang();
        Self::window(t(&lang, "dialog.add_server")).show(ctx, |ui| {
            ui.set_min_width(400.0);
            text_field(ui, &lang, "common.name", &mut self.state.new_server_name);
            text_field(
                ui,
                &lang,
                "servers.address",
                &mut self.state.new_server_address,
            );
            muted(ui, "play.example.com:25565");
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if primary_button(ui, t(&lang, "common.add")).clicked() {
                    self.add_server();
                }
                if soft_button(ui, t(&lang, "common.cancel")).clicked() {
                    self.state.show_add_server = false;
                }
            });
        });
    }

    fn add_account_dialog(&mut self, ctx: &egui::Context) {
        let lang = self.lang();
        Self::window(t(&lang, "dialog.add_account")).show(ctx, |ui| {
            ui.set_min_width(400.0);

            section(ui, t(&lang, "accounts.offline"));
            text_field(
                ui,
                &lang,
                "accounts.offline_username",
                &mut self.state.offline_name,
            );
            if primary_button(ui, t(&lang, "accounts.add_offline")).clicked() {
                self.add_offline_account();
            }

            divider(ui);

            section(ui, t(&lang, "accounts.microsoft"));
            muted(ui, t(&lang, "accounts.login_hint"));
            ui.add_space(6.0);
            if soft_button(ui, t(&lang, "accounts.microsoft_login")).clicked() {
                self.start_microsoft_login();
            }

            ui.add_space(10.0);
            if soft_button(ui, t(&lang, "common.close")).clicked() {
                self.state.show_add_account = false;
            }
        });
    }

    fn device_code_dialog(&mut self, ctx: &egui::Context) {
        let lang = self.lang();
        let Some(code) = self.state.device_code.clone() else {
            return;
        };

        Self::window(t(&lang, "accounts.microsoft_login")).show(ctx, |ui| {
            ui.set_min_width(430.0);
            ui.label(RichText::new(t(&lang, "accounts.login_hint")).color(Palette::text_soft()));
            ui.add_space(12.0);

            ui.label(
                RichText::new(t(&lang, "accounts.device_code"))
                    .size(11.5)
                    .color(Palette::muted_text()),
            );
            ui.label(
                RichText::new(&code.user_code)
                    .size(30.0)
                    .strong()
                    .monospace()
                    .color(Palette::accent_strong()),
            );

            ui.add_space(6.0);
            ui.hyperlink_to(
                format!("{}  →", code.verification_uri),
                &code.verification_uri,
            );

            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if soft_button(ui, t(&lang, "accounts.copy_code")).clicked() {
                    ui.output_mut(|output| output.copied_text = code.user_code.clone());
                }
                ui.spinner();
                ui.label(
                    RichText::new(t(&lang, "accounts.waiting"))
                        .size(12.0)
                        .color(Palette::muted_text()),
                );
            });

            ui.add_space(10.0);
            if soft_button(ui, t(&lang, "common.cancel")).clicked() {
                self.state.device_code = None;
            }
        });
    }

    fn new_local_dialog(&mut self, ctx: &egui::Context) {
        let lang = self.lang();
        Self::window(t(&lang, "dialog.new_local_server")).show(ctx, |ui| {
            ui.set_min_width(420.0);
            text_field(ui, &lang, "common.name", &mut self.state.local_name);
            text_field(ui, &lang, "common.version", &mut self.state.local_version);
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(t(&lang, "common.port"))
                            .size(12.0)
                            .color(Palette::muted_text()),
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut self.state.local_port).desired_width(90.0),
                    );
                });
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(t(&lang, "common.memory"))
                            .size(12.0)
                            .color(Palette::muted_text()),
                    );
                    ui.add(egui::DragValue::new(&mut self.state.local_memory).range(512..=16384));
                });
            });
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if primary_button(ui, t(&lang, "common.create")).clicked() {
                    self.create_local_server();
                }
                if soft_button(ui, t(&lang, "common.cancel")).clicked() {
                    self.state.show_new_local = false;
                }
            });
        });
    }

    fn confirm_dialog(&mut self, ctx: &egui::Context) {
        let lang = self.lang();
        let Some(confirm) = self.state.confirm.clone() else {
            return;
        };

        let (title, body) = match &confirm {
            Confirm::DeleteInstance(_) => (
                t(&lang, "dialog.delete_instance"),
                t(&lang, "instances.delete_confirm"),
            ),
            Confirm::DeleteServer(_) => (
                t(&lang, "dialog.delete_server"),
                t(&lang, "servers.delete_confirm"),
            ),
            Confirm::DeleteMod(_) => (
                t(&lang, "dialog.delete_mod"),
                t(&lang, "mods.delete_confirm"),
            ),
        };

        Self::window(title).show(ctx, |ui| {
            ui.set_min_width(380.0);
            ui.label(RichText::new(body).color(Palette::text_soft()));
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if danger_button(ui, t(&lang, "common.delete")).clicked() {
                    match confirm.clone() {
                        Confirm::DeleteInstance(id) => self.delete_instance(id),
                        Confirm::DeleteServer(id) => self.delete_server(id),
                        Confirm::DeleteMod(file) => {
                            if let Some(instance) = self.state.mods_target().cloned() {
                                let scanner = ModScanner::for_instance(&instance);
                                match scanner.delete(&file) {
                                    Ok(()) => {
                                        self.toast(ToastKind::Info, self.tr("toast.removed"));
                                        self.refresh_mods();
                                    }
                                    Err(error) => self.toast(ToastKind::Error, error.to_string()),
                                }
                            }
                        }
                    }
                    self.state.confirm = None;
                }
                if soft_button(ui, t(&lang, "common.cancel")).clicked() {
                    self.state.confirm = None;
                }
            });
        });
    }

    /// Temporary framebuffer capture used to verify the rendered UI.
    fn debug_capture(&mut self, ctx: &egui::Context) {
        use std::sync::atomic::{AtomicU32, Ordering};
        static FRAMES: AtomicU32 = AtomicU32::new(0);
        let frame = FRAMES.fetch_add(1, Ordering::Relaxed);

        if frame == 3 || ctx.input(|input| input.key_pressed(egui::Key::F2)) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
        }

        for event in ctx.input(|input| input.events.clone()) {
            if let egui::Event::Screenshot { image, .. } = event {
                let [width, height] = image.size;
                let mut data = format!("P6\n{width} {height}\n255\n").into_bytes();
                for pixel in &image.pixels {
                    data.extend_from_slice(&[pixel.r(), pixel.g(), pixel.b()]);
                }
                let path = "C:/Users/david/AppData/Local/Temp/opencode/nexy-fb.ppm";
                if std::fs::write(path, data).is_ok() {
                    eprintln!("framebuffer saved: {path} ({width}x{height})");
                }
            }
        }
    }

    fn toasts(&mut self, ctx: &egui::Context) {
        const LIFE: f32 = 5.0;
        self.toasts
            .retain(|toast| toast.born.elapsed().as_secs_f32() < LIFE);
        if self.toasts.is_empty() {
            return;
        }

        egui::Area::new(egui::Id::new("nexy-toasts"))
            .anchor(egui::Align2::RIGHT_BOTTOM, [-22.0, -22.0])
            .show(ctx, |ui| {
                ui.vertical(|ui| {
                    for toast in &self.toasts {
                        let age = toast.born.elapsed().as_secs_f32();
                        let enter = ease_out_cubic((age / 0.22).min(1.0));
                        let leave = ease_out_cubic(((LIFE - age) / 0.4).clamp(0.0, 1.0));
                        let alpha = enter.min(leave);

                        let (color, icon) = match toast.kind {
                            ToastKind::Info => (Palette::accent(), None),
                            ToastKind::Success => (Palette::GREEN, Some(Glyph::Check)),
                            ToastKind::Error => (Palette::RED, Some(Glyph::Warning)),
                        };

                        ui.add_space((1.0 - enter) * 10.0);
                        ui.scope(|ui| {
                            ui.multiply_opacity(alpha);
                            ui.set_max_width(400.0);
                            let response = egui::Frame::none()
                                .fill(Palette::panel())
                                .rounding(12.0)
                                .stroke(egui::Stroke::new(1.0_f32, theme::with_alpha(color, 90)))
                                .inner_margin(egui::Margin::symmetric(14.0, 11.0))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        let (rect, _) = ui.allocate_exact_size(
                                            egui::vec2(22.0, 22.0),
                                            egui::Sense::hover(),
                                        );
                                        ui.painter().circle_filled(
                                            rect.center(),
                                            11.0,
                                            theme::with_alpha(color, 34),
                                        );
                                        if let Some(icon) = icon {
                                            paint_glyph(
                                                ui.painter(),
                                                egui::Rect::from_center_size(
                                                    rect.center(),
                                                    egui::vec2(12.0, 12.0),
                                                ),
                                                icon,
                                                color,
                                            );
                                        } else {
                                            ui.painter().text(
                                                rect.center(),
                                                egui::Align2::CENTER_CENTER,
                                                "i",
                                                egui::FontId::proportional(12.0),
                                                color,
                                            );
                                        }
                                        ui.add_space(4.0);
                                        ui.label(
                                            RichText::new(&toast.text)
                                                .size(12.5)
                                                .color(Palette::text_soft()),
                                        );
                                    });
                                })
                                .response;

                            let rect = response.rect;
                            let remaining = (1.0 - age / LIFE).clamp(0.0, 1.0);
                            let y = rect.bottom() - 4.0;
                            ui.painter().line_segment(
                                [
                                    egui::pos2(rect.left() + 12.0, y),
                                    egui::pos2(
                                        rect.left() + 12.0 + (rect.width() - 24.0) * remaining,
                                        y,
                                    ),
                                ],
                                egui::Stroke::new(2.0_f32, theme::with_alpha(color, 150)),
                            );
                        });
                    }
                });
            });
    }
}

impl eframe::App for NexyApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.debug_capture(ctx);
        if self.minimize_pending {
            self.minimize_pending = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
        }
        self.poll_tasks();

        if self.state.page != self.current_page {
            self.current_page = self.state.page;
            self.page_changed = Instant::now();
        }

        if self.state.settings.theme != self.active_theme {
            theme::apply(ctx, self.state.settings.theme.clone());
            self.active_theme = self.state.settings.theme.clone();
        }

        egui::SidePanel::left("nexy-rail")
            .resizable(false)
            .exact_width(if self.state.sidebar_collapsed {
                50.0
            } else {
                236.0
            })
            .frame(
                egui::Frame::none()
                    .fill(Palette::bg_soft())
                    .stroke(egui::Stroke::new(1.0_f32, Palette::panel_hover()))
                    .inner_margin(egui::Margin::symmetric(16.0, 18.0)),
            )
            .show(ctx, |ui| self.nav(ui));

        egui::TopBottomPanel::top("nexy-top")
            .frame(
                egui::Frame::none()
                    .fill(Palette::bg())
                    .inner_margin(egui::Margin::symmetric(26.0, 10.0)),
            )
            .show(ctx, |ui| self.top_bar(ui));

        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(Palette::bg())
                    .inner_margin(egui::Margin::symmetric(26.0, 18.0)),
            )
            .show(ctx, |ui| self.central(ui));

        self.dialogs(ctx);
        self.toasts(ctx);

        if !self.toasts.is_empty() || self.is_busy() {
            ctx.request_repaint_after(Duration::from_millis(33));
        } else if self.state.device_code.is_some() {
            ctx.request_repaint_after(Duration::from_millis(200));
        } else if self.page_changed.elapsed() < Duration::from_millis(260) {
            ctx.request_repaint_after(Duration::from_millis(16));
        }
    }
}

/// Opens the native Windows folder picker (WinForms) without extra crates.
#[cfg(target_os = "windows")]
fn pick_folder(initial: &Path) -> Option<PathBuf> {
    let initial = initial.display().to_string().replace('\'', "''");
    let script = format!(
        "Add-Type -AssemblyName System.Windows.Forms; \
         $dialog = New-Object System.Windows.Forms.FolderBrowserDialog; \
         $dialog.Description = 'Selecciona la carpeta de datos de NexyLauncher'; \
         $dialog.SelectedPath = '{initial}'; \
         if ($dialog.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) {{ \
             [Console]::Out.Write($dialog.SelectedPath) \
         }}"
    );
    let output = std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-STA",
            "-WindowStyle",
            "Hidden",
            "-Command",
            script.as_str(),
        ])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if path.is_empty() {
        None
    } else {
        Some(PathBuf::from(path))
    }
}

#[cfg(not(target_os = "windows"))]
fn pick_folder(_initial: &Path) -> Option<PathBuf> {
    None
}

/// Recursively copies a folder, overwriting existing files.
fn copy_folder(source: &Path, destination: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(destination)?;
    for entry in std::fs::read_dir(source)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let target = destination.join(entry.file_name());
        if file_type.is_dir() {
            copy_folder(&entry.path(), &target)?;
        } else if file_type.is_file() {
            std::fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

/// Decodes the embedded welcome panorama once, at startup.
fn load_panorama(ctx: &egui::Context) -> Option<egui::TextureHandle> {
    const BYTES: &[u8] = include_bytes!("../assets/panorama.png");
    let decoded = image::load_from_memory(BYTES).ok()?.to_rgba8();
    let size = [decoded.width() as usize, decoded.height() as usize];
    let pixels = egui::ColorImage::from_rgba_unmultiplied(size, decoded.as_raw());
    Some(ctx.load_texture("panorama", pixels, egui::TextureOptions::LINEAR))
}

/// Decodes the embedded NexyLauncher logo once, at startup.
fn load_logo(ctx: &egui::Context) -> Option<egui::TextureHandle> {
    const BYTES: &[u8] = include_bytes!("../assets/logo.png");
    let decoded = image::load_from_memory(BYTES).ok()?.to_rgba8();
    let size = [decoded.width() as usize, decoded.height() as usize];
    let pixels = egui::ColorImage::from_rgba_unmultiplied(size, decoded.as_raw());
    Some(ctx.load_texture("logo", pixels, egui::TextureOptions::LINEAR))
}

/// Human-readable name for a loader entry.
fn loader_label(index: usize) -> &'static str {
    match LOADERS.get(index).copied().unwrap_or("vanilla") {
        "fabric" => "Fabric",
        "forge" => "Forge",
        "neoforge" => "NeoForge",
        "quilt" => "Quilt",
        _ => "Vanilla",
    }
}

/// Decodes an image file into an egui texture (skins, covers, screenshots).
fn load_texture_file(ctx: &egui::Context, name: &str, path: &Path) -> Option<egui::TextureHandle> {
    let bytes = std::fs::read(path).ok()?;
    let decoded = image::load_from_memory(&bytes).ok()?.to_rgba8();
    let size = [decoded.width() as usize, decoded.height() as usize];
    let pixels = egui::ColorImage::from_rgba_unmultiplied(size, decoded.as_raw());
    Some(ctx.load_texture(name, pixels, egui::TextureOptions::LINEAR))
}

fn instance_crash_context(instance: &Instance) -> String {
    let mut mods: Vec<String> = std::fs::read_dir(instance.mods_dir())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            (path.is_file()
                && path
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("jar")))
            .then(|| entry.file_name().to_string_lossy().to_string())
        })
        .take(100)
        .collect();
    mods.sort_unstable();
    format!(
        "Instancia: {}\nMinecraft: {}\nLoader: {} {}\nMods instalados ({}): {}",
        instance.name,
        instance.version,
        instance.loader.display_name(),
        instance.loader_version,
        mods.len(),
        if mods.is_empty() {
            "ninguno".to_string()
        } else {
            mods.join(", ")
        },
    )
}

/// Lightweight crash analysis over the captured console output: matches the
/// most common failure patterns and suggests the usual fix.
pub(crate) fn analyze_crash_log(text: &str) -> String {
    let lower = text.to_lowercase();
    let mut findings: Vec<String> = Vec::new();

    let check = |needle: &str, message: &str, findings: &mut Vec<String>| {
        if lower.contains(needle) && !findings.iter().any(|f| f == message) {
            findings.push(message.to_string());
        }
    };

    check(
        "outofmemoryerror",
        "Sin memoria: sube la memoria máxima de la instancia en Ajustes (o baja los shaders/paquetes de recursos).",
        &mut findings,
    );
    check(
        "java heap space",
        "Sin memoria: sube la memoria máxima de la instancia en Ajustes.",
        &mut findings,
    );
    check(
        "could not find required mod",
        "Falta una dependencia obligatoria: instala el mod que pide el error desde la pestaña Mods.",
        &mut findings,
    );
    check(
        "missing dependency",
        "Falta una dependencia de un mod: instálala desde la pestaña Mods.",
        &mut findings,
    );
    check(
        "modresolutionexception",
        "Conflicto de dependencias entre mods: revisa versiones incompatibles en la pestaña Mods.",
        &mut findings,
    );
    check(
        "unsupportedclassversionerror",
        "Java demasiado antiguo para esta versión: NexyLauncher puede descargar el Java correcto automáticamente al lanzar.",
        &mut findings,
    );
    check(
        "has been compiled by a more recent version",
        "Java demasiado antiguo: usa una versión de Java más reciente.",
        &mut findings,
    );
    check(
        "mixin apply failed",
        "Un mixin de un mod falló: suele ser un mod incompatible con esta versión de Minecraft o del cargador.",
        &mut findings,
    );
    check(
        "noclassdeffounderror",
        "Falta una clase necesaria: probablemente un mod incompatible o una librería dañada; repara la instancia.",
        &mut findings,
    );
    check(
        "classnotfoundexception",
        "Falta una clase necesaria: revisa mods incompatibles o librerías dañadas.",
        &mut findings,
    );
    check(
        "failed to create window",
        "Problema de gráficos/ventana: actualiza los drivers de la GPU.",
        &mut findings,
    );
    check(
        "glfw error",
        "Problema de gráficos (GLFW): actualiza los drivers de la GPU o cierra otros juegos en pantalla completa.",
        &mut findings,
    );
    check(
        "session has expired",
        "La sesión caducó: vuelve a iniciar sesión con Microsoft o cambia de cuenta.",
        &mut findings,
    );
    check(
        "invalid session",
        "La sesión no es válida: vuelve a iniciar sesión con Microsoft.",
        &mut findings,
    );
    check(
        "failed to download file",
        "Error de red al descargar archivos: comprueba tu conexión y vuelve a intentarlo.",
        &mut findings,
    );
    check(
        "unknownhostexception",
        "Sin conexión a internet para descargar archivos: comprueba tu red.",
        &mut findings,
    );
    check(
        "exit code: -1073741819",
        "Crash nativo (access violation): suele ser de drivers gráficos o un mod con código nativo.",
        &mut findings,
    );

    if findings.is_empty() {
        let errors: Vec<&str> = text
            .lines()
            .filter(|line| {
                let l = line.to_lowercase();
                l.contains("[error]") || l.contains("exception") || l.contains("fatal")
            })
            .rev()
            .take(5)
            .collect();
        if errors.is_empty() {
            return "Sin errores evidentes en la salida capturada.".to_string();
        }
        let mut report = String::from("No se reconoció un patrón conocido. Últimos errores:\n");
        for line in errors.iter().rev() {
            report.push_str(&format!("- {}\n", line.trim()));
        }
        return report.trim().to_string();
    }

    let mut report = String::from("Posibles causas detectadas:\n");
    for finding in &findings {
        report.push_str(&format!("- {finding}\n"));
    }
    report.trim().to_string()
}

/// Turns a name into a filesystem-friendly slug.
pub(crate) fn slugify(name: &str) -> String {
    let mut slug = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            slug.push(c.to_ascii_lowercase());
        } else if (c.is_whitespace() || c == '-' || c == '_') && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug = slug.trim_matches('-').to_string();
    if slug.is_empty() {
        "instancia".to_string()
    } else {
        slug
    }
}

/// Extracts every entry of `archive` into `dest` (zip-slip guarded).
fn extract_zip_to(archive: &Path, dest: &Path) -> Result<(), String> {
    use std::io::Read as _;
    let file = std::fs::File::open(archive).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(dest).map_err(|e| e.to_string())?;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).map_err(|e| e.to_string())?;
        let name = entry.name().replace('\\', "/");
        if name.contains("..") || name.starts_with('/') {
            continue;
        }
        let out = dest.join(&name);
        if entry.is_dir() || name.ends_with('/') {
            std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
        } else {
            if let Some(parent) = out.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            let mut buf = Vec::new();
            entry.read_to_end(&mut buf).map_err(|e| e.to_string())?;
            std::fs::write(&out, buf).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// Zips a whole directory tree into `dest`.
fn zip_dir_to(root: &Path, dest: &Path) -> Result<(), String> {
    use std::io::Write as _;
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let file = std::fs::File::create(dest).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for entry in walkdir::WalkDir::new(root)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.path();
        let rel = path
            .strip_prefix(root)
            .unwrap_or(path)
            .to_string_lossy()
            .replace('\\', "/");
        zip.start_file(rel, options).map_err(|e| e.to_string())?;
        let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
        zip.write_all(&bytes).map_err(|e| e.to_string())?;
    }
    zip.finish().map_err(|e| e.to_string())?;
    Ok(())
}

/// Imports a `.mrpack` or plain instance `.zip` into `instances_dir`.
fn import_archive(source: &Path, instances_dir: &Path) -> Result<Instance, String> {
    use std::io::Read as _;
    let file = std::fs::File::open(source).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;

    // Peek at modrinth.index.json for name/version/loader when present.
    let mut pack_name: Option<String> = None;
    let mut mc_version: Option<String> = None;
    let mut loader = InstanceLoader::Vanilla;
    let mut loader_version = String::new();
    let mut downloads: Vec<(String, String)> = Vec::new();
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).map_err(|e| e.to_string())?;
        if entry.name() == "modrinth.index.json" {
            let mut text = String::new();
            entry.read_to_string(&mut text).map_err(|e| e.to_string())?;
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) {
                pack_name = v.get("name").and_then(|x| x.as_str()).map(str::to_string);
                if let Some(deps) = v.get("dependencies").and_then(|d| d.as_object()) {
                    mc_version = deps
                        .get("minecraft")
                        .and_then(|x| x.as_str())
                        .map(str::to_string);
                    for (key, val) in deps {
                        let ver = val.as_str().unwrap_or("").to_string();
                        match key.as_str() {
                            "fabric-loader" => {
                                loader = InstanceLoader::Fabric;
                                loader_version = ver;
                            }
                            "quilt-loader" => {
                                loader = InstanceLoader::Quilt;
                                loader_version = ver;
                            }
                            "forge" => {
                                loader = InstanceLoader::Forge;
                                loader_version = ver;
                            }
                            "neoforge" => {
                                loader = InstanceLoader::NeoForge;
                                loader_version = ver;
                            }
                            _ => {}
                        }
                    }
                }
                if let Some(files) = v.get("files").and_then(|f| f.as_array()) {
                    for f in files {
                        let path = f.get("path").and_then(|x| x.as_str()).unwrap_or("");
                        if let Some(urls) = f.get("downloads").and_then(|d| d.as_array()) {
                            if let Some(url) = urls.first().and_then(|u| u.as_str()) {
                                downloads.push((path.to_string(), url.to_string()));
                            }
                        }
                    }
                }
            }
        }
    }
    drop(zip);

    let name = pack_name.unwrap_or_else(|| {
        source
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "Modpack".to_string())
    });
    let id = Uuid::new_v4();
    let root = instances_dir.join(format!("{}-{}", slugify(&name), &id.to_string()[..8]));
    std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;

    let is_mrpack =
        mc_version.is_some() || source.extension().map(|e| e == "mrpack").unwrap_or(false);
    if is_mrpack {
        // Extract only overrides/ into the instance root.
        let file = std::fs::File::open(source).map_err(|e| e.to_string())?;
        let mut zip = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
        for i in 0..zip.len() {
            let mut entry = zip.by_index(i).map_err(|e| e.to_string())?;
            let entry_name = entry.name().replace('\\', "/");
            let Some(rel) = entry_name.strip_prefix("overrides/") else {
                continue;
            };
            if rel.is_empty() || rel.contains("..") {
                continue;
            }
            let out = root.join(rel);
            if entry.is_dir() || rel.ends_with('/') {
                std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
            } else {
                if let Some(parent) = out.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
                let mut buf = Vec::new();
                entry.read_to_end(&mut buf).map_err(|e| e.to_string())?;
                std::fs::write(&out, buf).map_err(|e| e.to_string())?;
            }
        }
        drop(zip);
        // Best-effort download of the pack's mod files.
        if !downloads.is_empty() {
            if let Ok(client) = reqwest::blocking::Client::builder()
                .user_agent("Nexysito/NexyLauncher/0.1.0")
                .build()
            {
                for (path, url) in &downloads {
                    let out = root.join(path);
                    if let Some(parent) = out.parent() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                    if let Ok(resp) = client.get(url).send() {
                        if let Ok(bytes) = resp.bytes() {
                            let _ = std::fs::write(&out, bytes);
                        }
                    }
                }
            }
        }
    } else {
        extract_zip_to(source, &root)?;
    }

    let mut instance = Instance::new(
        name,
        root,
        mc_version.unwrap_or_else(|| "1.21.4".to_string()),
        loader,
    );
    instance.id = id;
    instance.loader_version = loader_version;
    Ok(instance)
}

/// Finds instances left behind by other popular launchers.
fn scan_other_launcher_instances() -> Vec<(String, PathBuf, String)> {
    let mut found: Vec<(String, PathBuf, String)> = Vec::new();
    let appdata = std::env::var_os("APPDATA").map(PathBuf::from);
    let localappdata = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);

    let mut candidates: Vec<(PathBuf, &'static str)> = Vec::new();
    if let Some(base) = &appdata {
        // Vanilla / official launcher profile root
        let vanilla = base.join(".minecraft");
        if vanilla.join("launcher_profiles.json").exists() {
            candidates.push((vanilla, "Minecraft Launcher"));
        }
        for (dir, label) in [
            ("PrismLauncher/instances", "Prism Launcher"),
            ("MultiMC/instances", "MultiMC"),
            ("ATLauncher/instances", "ATLauncher"),
        ] {
            candidates.push((base.join(dir), label));
        }
    }
    if let Some(base) = &localappdata {
        candidates.push((base.join("ModrinthApp/profiles"), "Modrinth App"));
        candidates.push((base.join("PrismLauncher/instances"), "Prism Launcher"));
    }

    for (root, label) in candidates {
        if label == "Minecraft Launcher" {
            if root.is_dir() {
                found.push((
                    "Minecraft (.minecraft)".to_string(),
                    root,
                    label.to_string(),
                ));
            }
            continue;
        }
        let Ok(entries) = std::fs::read_dir(&root) else {
            continue;
        };
        for entry in entries.flatten() {
            let directory = entry.path();
            if !directory.is_dir() {
                continue;
            }
            let game_root = if directory.join(".minecraft").is_dir() {
                directory.join(".minecraft")
            } else {
                directory.clone()
            };
            let has_game_data = [
                "options.txt",
                "mods",
                "saves",
                "resourcepacks",
                "shaderpacks",
                "versions",
            ]
            .iter()
            .any(|name| game_root.join(name).exists());
            if has_game_data {
                let name = entry.file_name().to_string_lossy().to_string();
                found.push((name, game_root, label.to_string()));
            }
        }
    }

    found.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
    found
}

fn is_g1gc_tuning_arg(argument: &str) -> bool {
    argument == "-XX:+UseG1GC"
        || argument.starts_with("-XX:G1")
        || argument.starts_with("-XX:MaxGCPauseMillis=")
        || matches!(
            argument,
            "-XX:+ParallelRefProcEnabled"
                | "-XX:+DisableExplicitGC"
                | "-XX:+UnlockExperimentalVMOptions"
        )
}

/// Returns `true` when `remote` is strictly newer than `current`.
///
/// Used before offering a launcher update so an older (or equal) release tag
/// is never shown as an available update. Pre-release/build suffixes are
/// ignored when comparing the numeric components.
fn is_newer_version(remote: &str, current: &str) -> bool {
    fn parse(version: &str) -> Option<Vec<u64>> {
        let raw = version.trim().trim_start_matches(['v', 'V']);
        let core = raw.split(['-', '+']).next().unwrap_or(raw);
        let parts: Option<Vec<u64>> = core
            .split('.')
            .map(|part| part.trim().parse::<u64>().ok())
            .collect();
        parts.filter(|parts| !parts.is_empty())
    }

    let Some(remote) = parse(remote) else {
        return false;
    };
    let Some(current) = parse(current) else {
        return false;
    };
    for index in 0..remote.len().max(current.len()) {
        let left = remote.get(index).copied().unwrap_or(0);
        let right = current.get(index).copied().unwrap_or(0);
        if left != right {
            return left > right;
        }
    }
    false
}

fn merge_optimized_jvm_args(current: &str, max_memory_gb: u32) -> String {
    let mut args = nexy_minecraft::arguments::split_arguments(current);
    args.retain(|argument| !is_g1gc_tuning_arg(argument));
    args.extend(nexy_minecraft::arguments::optimized_g1gc_args(
        max_memory_gb,
    ));
    args.join(" ")
}

#[cfg(test)]
mod tests {
    use super::is_newer_version;

    #[test]
    fn update_check_never_offers_older_or_equal_versions() {
        assert!(!is_newer_version("1.1.0", "2.0.0"));
        assert!(!is_newer_version("2.0.0", "2.0.0"));
        assert!(!is_newer_version("v2.0.0", "2.0.0"));
        assert!(!is_newer_version("", "2.0.0"));
        assert!(!is_newer_version("not-a-version", "2.0.0"));
    }

    #[test]
    fn update_check_offers_newer_versions() {
        assert!(is_newer_version("2.0.1", "2.0.0"));
        assert!(is_newer_version("2.1.0", "2.0.9"));
        assert!(is_newer_version("v3.0.0", "2.0.0"));
        assert!(is_newer_version("2.0.0.1", "2.0.0"));
    }
}

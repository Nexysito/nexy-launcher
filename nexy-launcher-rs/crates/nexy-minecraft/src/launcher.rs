//! Minecraft process launching.
//!
//! [`LaunchConfig::prepare`] downloads everything the selected version needs,
//! builds the command line from the official metadata and then
//! [`launch_minecraft_sync`] spawns Java with its output redirected to
//! `logs/latest.log`.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use nexy_core::account::PublicAccount;
use nexy_core::error::{NexyError, Result};
use nexy_core::instance::{Instance, InstanceLoader, MemorySettings, ResolutionSettings};
use nexy_core::settings::Settings;
use nexy_core::JavaInstallation;

use crate::arguments::{split_arguments, ArgumentContext, ArgumentParser};
use crate::install::{safe_version_id, PreparedVersion, VersionInstaller};
use crate::loader::loader_version_id;
use crate::version::{ArgumentValue, Version};

const MAIN_CLASS_FALLBACK: &str = "net.minecraft.client.main.Main";
const LAUNCHER_NAME: &str = "NexyLauncher";

/// A fully resolved launch: Java binary, classpath, arguments and directories.
#[derive(Debug, Clone)]
pub struct LaunchConfig {
    pub instance: Instance,
    pub java: JavaInstallation,
    pub account: PublicAccount,
    pub main_class: String,
    pub classpath: Vec<PathBuf>,
    pub jvm_args: Vec<String>,
    pub game_args: Vec<String>,
    pub working_dir: PathBuf,
    pub version_name: String,
    pub game_dir: PathBuf,
    pub asset_dir: PathBuf,
    pub natives_dir: PathBuf,
    pub client_jar: PathBuf,
    pub logging_path: Option<PathBuf>,
    pub java_major: Option<u32>,
    /// When set, every line of game output is also sent through this channel
    /// so the UI can show a live console while the file log keeps recording.
    pub log_tx: Option<std::sync::mpsc::Sender<String>>,
    /// Set to request a graceful launcher-controlled stop of the game process.
    pub stop_signal: Option<Arc<AtomicBool>>,
}

impl LaunchConfig {
    /// Resolves the version chain, downloads missing files and builds the
    /// command line. The `progress` callback receives human-readable updates.
    pub async fn prepare(
        instance: &Instance,
        java: &JavaInstallation,
        settings: &Settings,
        account: &PublicAccount,
        progress: impl Fn(String) + Send + Sync,
    ) -> Result<Self> {
        let game_dir = instance.game_root.clone();
        let installer = VersionInstaller::new(game_dir.clone());
        let version_id = launch_version_id(instance, &installer)?;
        let prepared = installer.ensure(&version_id, &progress).await?;

        let memory = effective_memory(instance, settings);
        let resolution = effective_resolution(instance, settings);

        let mut classpath = prepared.classpath.clone();
        classpath.push(prepared.client_jar.clone());
        let classpath_string = join_paths(&classpath);

        let asset_index_id = prepared
            .asset_index
            .as_ref()
            .map(|index| index.id.clone())
            .filter(|id| !id.trim().is_empty())
            .unwrap_or_else(|| version_id.clone());

        let mut features = HashMap::new();
        features.insert("has_custom_resolution".to_string(), true);
        features.insert("is_demo_user".to_string(), false);
        features.insert("has_quick_plays_support".to_string(), false);

        let assets_root = game_dir.join("assets");
        let libraries_dir = installer.libraries_dir();

        let context = ArgumentContext {
            account,
            version_name: &prepared.version_id,
            version_type: prepared.version.version_type.as_str(),
            game_dir: &game_dir,
            assets_root: &assets_root,
            game_assets: &prepared.game_assets_dir,
            assets_index: &asset_index_id,
            natives_dir: &prepared.natives_dir,
            library_dir: &libraries_dir,
            classpath: &classpath_string,
            classpath_separator: if cfg!(windows) { ";" } else { ":" },
            launcher_name: LAUNCHER_NAME,
            launcher_version: env!("CARGO_PKG_VERSION"),
            resolution_width: resolution.width,
            resolution_height: resolution.height,
            features,
        };

        let jvm_args = build_jvm_args(
            instance,
            settings,
            &prepared,
            &context,
            &classpath_string,
            memory,
        );
        let game_args =
            build_game_args(instance, settings, &prepared.version, &context, resolution);

        let main_class = if prepared.version.main_class.trim().is_empty() {
            MAIN_CLASS_FALLBACK.to_string()
        } else {
            prepared.version.main_class.clone()
        };

        Ok(Self {
            instance: instance.clone(),
            java: java.clone(),
            account: account.clone(),
            main_class,
            classpath,
            jvm_args,
            game_args,
            working_dir: game_dir.clone(),
            version_name: prepared.version_id.clone(),
            game_dir,
            asset_dir: prepared.game_assets_dir.clone(),
            natives_dir: prepared.natives_dir.clone(),
            client_jar: prepared.client_jar.clone(),
            logging_path: prepared.logging_path.clone(),
            java_major: prepared.java_major,
            log_tx: None,
            stop_signal: None,
        })
    }
}

#[derive(Debug, Clone)]
pub struct LaunchResult {
    pub process_id: Option<u32>,
    pub success: bool,
    pub error: Option<String>,
    pub log_path: PathBuf,
    pub elapsed_seconds: u64,
}

/// Async wrapper around the blocking launcher.
pub async fn launch_minecraft(config: LaunchConfig) -> Result<LaunchResult> {
    tokio::task::spawn_blocking(move || launch_minecraft_sync(config))
        .await
        .map_err(|error| NexyError::Other(format!("tarea de lanzamiento: {error}")))?
}

/// Spawns Java, waits for it to exit and keeps `logs/latest.log` up to date.
pub fn launch_minecraft_sync(mut config: LaunchConfig) -> Result<LaunchResult> {
    let java_exe = config.java.java_exe();
    if !java_exe.exists() {
        return Err(NexyError::JavaNotFound(format!(
            "no se encontró «{}»",
            java_exe.display()
        )));
    }

    let logs_dir = config.game_dir.join("logs");
    std::fs::create_dir_all(&logs_dir)?;
    let log_path = logs_dir.join("latest.log");

    let mut log = std::fs::File::create(&log_path)?;
    let _ = writeln!(
        log,
        "[{}] Iniciando {} ({})",
        LAUNCHER_NAME, config.version_name, config.instance.name
    );
    let _ = writeln!(log, "[{}] Java: {}", LAUNCHER_NAME, java_exe.display());
    let _ = writeln!(
        log,
        "[{}] Línea de comandos: {} {} {}",
        LAUNCHER_NAME,
        java_exe.display(),
        config.jvm_args.join(" "),
        config.main_class
    );
    let _ = writeln!(
        log,
        "------------------------------------------------------------"
    );

    // Aplicar restricciones basadas en tipo de cuenta antes de lanzar
    let account = config.account.clone();
    apply_account_restrictions(&mut config, &account);

    let mut command = Command::new(&java_exe);
    command.current_dir(&config.working_dir);
    command.stdin(Stdio::null());
    let log_clone = log.try_clone()?;
    let live_console = config.log_tx.is_some();
    if live_console {
        command.stdout(Stdio::piped());
        command.stderr(Stdio::piped());
    } else {
        command.stdout(Stdio::from(log.try_clone()?));
        command.stderr(Stdio::from(log));
    }
    command.args(&config.jvm_args);
    command.arg(&config.main_class);
    command.args(&config.game_args);

    let mut child = command.spawn().map_err(|error| {
        NexyError::Other(format!(
            "no se pudo iniciar Minecraft con «{}»: {error}",
            java_exe.display()
        ))
    })?;
    let process_id = child.id();

    // Live console: forward both streams line by line to the UI channel while
    // still appending everything to latest.log.
    let mut readers = Vec::new();
    if let Some(tx) = config.log_tx.clone() {
        let shared_log = std::sync::Arc::new(std::sync::Mutex::new(log_clone));
        if let Some(stream) = child.stdout.take() {
            readers.push(forward_stream(stream, tx.clone(), shared_log.clone()));
        }
        if let Some(stream) = child.stderr.take() {
            readers.push(forward_stream(stream, tx, shared_log));
        }
    }

    let started_at = Instant::now();
    let mut was_stopped = false;
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if config
            .stop_signal
            .as_ref()
            .is_some_and(|signal| signal.load(Ordering::Acquire))
        {
            was_stopped = true;
            let _ = child.kill();
            break child.wait()?;
        }
        std::thread::sleep(Duration::from_millis(200));
    };
    for reader in readers {
        let _ = reader.join();
    }
    let success = status.success() || was_stopped;
    Ok(LaunchResult {
        process_id: Some(process_id),
        success,
        error: if success {
            None
        } else {
            Some(format!("Minecraft terminó con {status}"))
        },
        log_path,
        elapsed_seconds: started_at.elapsed().as_secs(),
    })
}

/// Forwards one game output stream to the log file and the live console channel.
fn forward_stream<S>(
    stream: S,
    tx: std::sync::mpsc::Sender<String>,
    shared_log: std::sync::Arc<std::sync::Mutex<std::fs::File>>,
) -> std::thread::JoinHandle<()>
where
    S: std::io::Read + Send + 'static,
{
    std::thread::spawn(move || {
        let reader = BufReader::new(stream);
        for line in reader.lines() {
            let Ok(line) = line else { break };
            if let Ok(mut file) = shared_log.lock() {
                let _ = writeln!(file, "{line}");
            }
            let _ = tx.send(line);
        }
    })
}

/// Restricciones basadas en tipo de cuenta (premium/non-premium)
fn apply_account_restrictions(config: &mut LaunchConfig, account: &PublicAccount) {
    // Cuentas non-premium (offline) tienen limitaciones respecto a cuentas premium
    if !account.is_premium() {
        // Offline/demo profiles do not send a premium player argument.
        config.game_args.retain(|arg| !arg.starts_with("--player"));
    }
}

// --------------------------------------------------------------------- helpers

fn effective_memory(instance: &Instance, settings: &Settings) -> MemorySettings {
    instance
        .settings
        .memory
        .clone()
        .unwrap_or_else(|| settings.memory.clone())
}

fn effective_resolution(instance: &Instance, settings: &Settings) -> ResolutionSettings {
    instance
        .settings
        .resolution
        .clone()
        .unwrap_or_else(|| settings.resolution.clone())
}

fn effective_jvm_args(instance: &Instance, settings: &Settings) -> String {
    instance
        .settings
        .jvm_args
        .clone()
        .unwrap_or_else(|| settings.jvm_args.clone())
}

fn effective_game_args(instance: &Instance, settings: &Settings) -> String {
    instance
        .settings
        .game_args
        .clone()
        .unwrap_or_else(|| settings.game_args.clone())
}

fn build_jvm_args(
    instance: &Instance,
    settings: &Settings,
    prepared: &PreparedVersion,
    context: &ArgumentContext<'_>,
    classpath: &str,
    memory: MemorySettings,
) -> Vec<String> {
    let mut args = Vec::new();

    let max = memory.max.max(1);
    let min = memory.min.clamp(1, max);
    args.push(format!("-Xmx{max}G"));
    args.push(format!("-Xms{min}G"));
    args.push(format!("-Dminecraft.launcher.brand={LAUNCHER_NAME}"));
    args.push(format!(
        "-Dminecraft.launcher.version={}",
        env!("CARGO_PKG_VERSION")
    ));

    for token in split_arguments(&effective_jvm_args(instance, settings)) {
        if !token.trim().is_empty() {
            args.push(token);
        }
    }

    let mut version_args = prepared
        .version
        .arguments
        .as_ref()
        .map(|arguments| ArgumentParser::build_jvm_args(&arguments.jvm, context))
        .unwrap_or_default();

    // The log4j configuration is published separately from `arguments.jvm`;
    // its `${path}` placeholder points at the downloaded logging file.
    if let (Some(logging), Some(path)) = (&prepared.version.logging, &prepared.logging_path) {
        let argument = logging
            .client
            .argument
            .replace("${path}", &path.display().to_string());
        if !argument.trim().is_empty() {
            version_args.push(argument);
        }
    }

    let has_library_path = version_args
        .iter()
        .any(|arg| arg.starts_with("-Djava.library.path"));
    if !has_library_path {
        args.push(format!(
            "-Djava.library.path={}",
            prepared.natives_dir.display()
        ));
    }

    let has_classpath = version_args
        .iter()
        .any(|arg| arg == "-cp" || arg == "-classpath" || arg.starts_with("-cp="));
    if !has_classpath {
        args.push("-cp".to_string());
        args.push(classpath.to_string());
    }

    args.append(&mut version_args);
    args
}

fn build_game_args(
    instance: &Instance,
    settings: &Settings,
    version: &Version,
    context: &ArgumentContext<'_>,
    resolution: ResolutionSettings,
) -> Vec<String> {
    let mut args = version
        .arguments
        .as_ref()
        .map(|arguments| ArgumentParser::build_game_args(&arguments.game, context))
        .unwrap_or_default();

    if args.is_empty() {
        if let Some(legacy) = &version.minecraft_arguments {
            let values: Vec<ArgumentValue> = split_arguments(legacy)
                .into_iter()
                .map(ArgumentValue::Simple)
                .collect();
            args = ArgumentParser::build_game_args(&values, context);
        }
    }

    if !args.iter().any(|arg| arg == "--width") {
        args.push("--width".to_string());
        args.push(resolution.width.to_string());
        args.push("--height".to_string());
        args.push(resolution.height.to_string());
    }

    if resolution.fullscreen && !args.iter().any(|arg| arg == "--fullscreen") {
        args.push("--fullscreen".to_string());
    }

    for token in split_arguments(&effective_game_args(instance, settings)) {
        if !token.trim().is_empty() {
            args.push(token);
        }
    }

    args
}

/// Resolves the id that should be launched for an instance.
///
/// Vanilla instances launch their version directly. Loader instances must have
/// their loader profile installed; falling back to the vanilla version here
/// would silently launch the wrong game.
fn launch_version_id(instance: &Instance, installer: &VersionInstaller) -> Result<String> {
    if instance.loader == InstanceLoader::Vanilla {
        return Ok(instance.version.clone());
    }

    let loader_version = instance.loader_version.trim();
    if loader_version.is_empty() {
        return Err(NexyError::Other(format!(
            "falta la versión del cargador {} para Minecraft {}",
            instance.loader.display_name(),
            instance.version
        )));
    }
    let mut candidates: Vec<String> =
        loader_version_id(instance.loader.clone(), &instance.version, loader_version)
            .into_iter()
            .collect();
    match &instance.loader {
        InstanceLoader::Forge => candidates.push(format!("forge-{loader_version}")),
        InstanceLoader::NeoForge => {
            candidates.push(format!("{}-neoforge-{loader_version}", instance.version));
            candidates.push(format!("neoforge-{loader_version}"));
        }
        _ => {}
    }

    for candidate in candidates {
        let safe = safe_version_id(&candidate);
        let path = installer
            .versions_dir()
            .join(&safe)
            .join(format!("{safe}.json"));
        if path.exists() {
            return Ok(candidate);
        }
    }

    Err(NexyError::Other(format!(
        "no se encontró el perfil del cargador {} {} instalado para Minecraft {}",
        instance.loader.display_name(),
        loader_version,
        instance.version
    )))
}

fn join_paths(paths: &[PathBuf]) -> String {
    paths
        .iter()
        .map(|path| path.display().to_string())
        .collect::<Vec<_>>()
        .join(if cfg!(windows) { ";" } else { ":" })
}

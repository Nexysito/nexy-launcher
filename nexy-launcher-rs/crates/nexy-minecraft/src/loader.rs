//! Loader installation (Fabric, Quilt, Forge and NeoForge).
//!
//! Fabric and Quilt publish a ready-to-use version profile that only needs to
//! be written to `versions/<id>/<id>.json`. Forge and NeoForge ship an official
//! installer jar which is executed in headless mode
//! (`java -jar installer.jar --installClient <game_dir>`) so it can run its
//! processors and generate the deobfuscated client jar the loader needs.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use nexy_core::error::{NexyError, Result};
use nexy_core::instance::{Instance, InstanceLoader};
use nexy_core::{JavaInstallation, DATA_DIR};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;

use crate::install::safe_version_id;

const INSTALL_TIMEOUT: Duration = Duration::from_secs(15 * 60);

/// Installs loaders into a game directory.
#[derive(Debug, Clone)]
pub struct LoaderInstaller {
    game_root: PathBuf,
    http: reqwest::Client,
}

/// Result of resolving and installing the loader for an instance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoaderInstallOutcome {
    /// Version id that should be launched.
    pub version_id: String,
    /// Loader version actually installed. May differ from the value stored on
    /// the instance when an empty or incompatible version was repaired.
    pub loader_version: String,
    /// Whether the stored loader version changed and should be persisted.
    pub repaired: bool,
}

impl LoaderInstaller {
    pub fn new(game_root: impl Into<PathBuf>) -> Self {
        let http = reqwest::Client::builder()
            .user_agent("Nexysito/NexyLauncher/0.1.0")
            .build()
            .unwrap_or_default();
        Self {
            game_root: game_root.into(),
            http,
        }
    }

    pub fn versions_dir(&self) -> PathBuf {
        self.game_root.join("versions")
    }

    /// Installs the loader configured on `instance` and returns the version id
    /// that should be launched. Vanilla instances return their version as-is.
    pub async fn install(
        &self,
        instance: &Instance,
        java: &JavaInstallation,
        progress: impl Fn(String) + Send + Sync,
    ) -> Result<String> {
        let loader_version = instance.loader_version.trim();
        if instance.loader == InstanceLoader::Vanilla {
            return Ok(instance.version.clone());
        }
        if loader_version.is_empty() {
            return Err(NexyError::Other(format!(
                "falta la versión del cargador {} para Minecraft {}",
                instance.loader.display_name(),
                instance.version
            )));
        }

        match &instance.loader {
            InstanceLoader::Fabric => {
                self.install_fabric_like(
                    "https://meta.fabricmc.net/v2/versions/loader",
                    &instance.version,
                    loader_version,
                    &progress,
                )
                .await
            }
            InstanceLoader::Quilt => {
                self.install_fabric_like(
                    "https://meta.quiltmc.org/v3/versions/loader",
                    &instance.version,
                    loader_version,
                    &progress,
                )
                .await
            }
            InstanceLoader::Forge | InstanceLoader::NeoForge => {
                self.install_forge_like(instance, java, &progress).await
            }
            InstanceLoader::Vanilla => Ok(instance.version.clone()),
            InstanceLoader::Custom(name) => {
                Err(NexyError::Other(format!("cargador desconocido: {name}")))
            }
        }
    }

    /// Installs the loader configured on `instance`, automatically repairing an
    /// empty or incompatible stored loader version.
    ///
    /// Loader versions imported from older launcher versions (or left empty)
    /// used to make launches fail with a 4xx response from the loader metadata
    /// service. This resolves a compatible version first and retries once.
    pub async fn install_or_repair(
        &self,
        instance: &Instance,
        java: &JavaInstallation,
        progress: impl Fn(String) + Send + Sync,
    ) -> Result<LoaderInstallOutcome> {
        if instance.loader == InstanceLoader::Vanilla {
            return Ok(LoaderInstallOutcome {
                version_id: instance.version.clone(),
                loader_version: instance.loader_version.trim().to_string(),
                repaired: false,
            });
        }

        let stored = instance.loader_version.trim().to_string();
        let mut target = stored.clone();
        let mut repaired = false;

        if target.is_empty() {
            target = latest_loader_version(&instance.loader, &instance.version).await?;
            repaired = true;
        } else if matches!(
            instance.loader,
            InstanceLoader::Fabric | InstanceLoader::Quilt | InstanceLoader::NeoForge
        ) {
            // These loaders expose their complete list of compatible
            // versions. If the stored one is absent (for example an invalid
            // version migrated from Electron), move to the newest supported.
            if let Ok(available) =
                available_loader_versions(&instance.loader, &instance.version).await
            {
                if !available.is_empty() && !available.iter().any(|version| version == &target) {
                    let latest = latest_loader_version(&instance.loader, &instance.version)
                        .await
                        .unwrap_or_else(|_| available[0].clone());
                    progress(format!(
                        "La versión «{target}» de {} no es compatible con Minecraft {}; usando {latest}.",
                        instance.loader.display_name(),
                        instance.version
                    ));
                    target = latest;
                    repaired = true;
                }
            }
        }

        let mut candidate = instance.clone();
        candidate.loader_version = target.clone();
        match self.install(&candidate, java, &progress).await {
            Ok(version_id) => Ok(LoaderInstallOutcome {
                version_id,
                loader_version: target.clone(),
                repaired: repaired || target != stored,
            }),
            Err(first_error) => {
                // Forge has no complete version listing, so an invalid stored
                // version only surfaces when installing it fails. Retry once
                // with the newest version in that case.
                if let Ok(latest) = latest_loader_version(&instance.loader, &instance.version).await
                {
                    if latest != target {
                        progress(format!(
                            "La versión «{target}» de {} no está disponible; probando con {latest}.",
                            instance.loader.display_name()
                        ));
                        candidate.loader_version = latest.clone();
                        let version_id = self.install(&candidate, java, &progress).await?;
                        return Ok(LoaderInstallOutcome {
                            version_id,
                            loader_version: latest,
                            repaired: true,
                        });
                    }
                }
                Err(first_error)
            }
        }
    }

    // ------------------------------------------------------------ fabric/quilt

    async fn install_fabric_like(
        &self,
        base: &str,
        mc_version: &str,
        loader_version: &str,
        progress: &(impl Fn(String) + Send + Sync),
    ) -> Result<String> {
        let prefix = if base.contains("quilt") {
            "quilt"
        } else {
            "fabric"
        };
        let expected_id = format!("{prefix}-loader-{loader_version}-{mc_version}");
        let expected_safe = safe_version_id(&expected_id);
        let expected_path = self
            .versions_dir()
            .join(&expected_safe)
            .join(format!("{expected_safe}.json"));
        if let Ok(text) = std::fs::read_to_string(&expected_path) {
            if let Ok(existing) = serde_json::from_str::<serde_json::Value>(&text) {
                let has_main_class = existing
                    .get("mainClass")
                    .and_then(|value| value.as_str())
                    .is_some_and(|value| !value.trim().is_empty());
                if has_main_class {
                    progress(format!("Cargador ya instalado: {expected_id}"));
                    return Ok(expected_id);
                }
            }
        }

        progress(format!(
            "Descargando el perfil del cargador para Minecraft {mc_version}…"
        ));

        let url = format!("{base}/{mc_version}/{loader_version}/profile/json");
        let response = self
            .http
            .get(&url)
            .send()
            .await
            .map_err(|error| NexyError::Http(format!("perfil del cargador: {error}")))?;

        if !response.status().is_success() {
            return Err(NexyError::Http(format!(
                "el cargador devolvió {} para Minecraft {mc_version}",
                response.status()
            )));
        }

        let profile: serde_json::Value = response
            .json()
            .await
            .map_err(|error| NexyError::Other(format!("perfil del cargador inválido: {error}")))?;

        let id = profile
            .get("id")
            .and_then(|value| value.as_str())
            .map(str::to_string)
            .unwrap_or_else(|| expected_id.clone());

        let safe = safe_version_id(&id);
        let dir = self.versions_dir().join(&safe);
        std::fs::create_dir_all(&dir)?;
        let path = dir.join(format!("{safe}.json"));
        let json = serde_json::to_string_pretty(&profile)
            .map_err(|error| NexyError::Other(format!("perfil del cargador: {error}")))?;
        std::fs::write(&path, json)?;

        progress(format!("Cargador instalado: {id}"));
        Ok(id)
    }

    // ----------------------------------------------------------- forge family

    async fn install_forge_like(
        &self,
        instance: &Instance,
        java: &JavaInstallation,
        progress: &(impl Fn(String) + Send + Sync),
    ) -> Result<String> {
        let loader_version = instance.loader_version.trim();
        let mc_version = instance.version.trim();

        if let Some(existing) = self.find_installed(instance) {
            progress(format!("El cargador ya está instalado: {existing}"));
            return Ok(existing);
        }

        let url = installer_url(&instance.loader, mc_version, loader_version);
        let installer_name = url.rsplit('/').next().unwrap_or("installer.jar");
        let cache = DATA_DIR.join("cache").join("installers");
        std::fs::create_dir_all(&cache)?;
        let installer_path = cache.join(installer_name);

        let needs_download = match std::fs::metadata(&installer_path) {
            Ok(meta) => meta.len() < 50 * 1024,
            Err(_) => true,
        };

        if needs_download {
            progress(format!(
                "Descargando el instalador de {} {loader_version}…",
                instance.loader.display_name()
            ));
            self.download(&url, &installer_path).await?;
        }

        std::fs::create_dir_all(&self.game_root)?;
        std::fs::create_dir_all(self.game_root.join("versions"))?;

        progress(format!(
            "Ejecutando el instalador de {}… esto puede tardar unos minutos.",
            instance.loader.display_name()
        ));

        let mut command = Command::new(java.java_exe());
        command
            .arg("-jar")
            .arg(&installer_path)
            .arg("--installClient")
            .arg(&self.game_root)
            .current_dir(&self.game_root)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        let mut child = command.spawn().map_err(|error| {
            NexyError::Other(format!(
                "no se pudo ejecutar el instalador con «{}»: {error}",
                java.java_exe().display()
            ))
        })?;

        let stdout = child.stdout.take();
        let stderr = child.stderr.take();

        let mut lines: Vec<String> = Vec::new();
        let mut readers = Vec::new();

        if let Some(stream) = stdout {
            readers.push(tokio::spawn(read_lines(stream)));
        }
        if let Some(stream) = stderr {
            readers.push(tokio::spawn(read_lines(stream)));
        }

        let status = match tokio::time::timeout(INSTALL_TIMEOUT, child.wait()).await {
            Ok(result) => result?,
            Err(_) => {
                let _ = child.kill().await;
                return Err(NexyError::Other(
                    "el instalador tardó demasiado; comprueba tu conexión e inténtalo de nuevo"
                        .into(),
                ));
            }
        };

        for reader in readers {
            if let Ok(collected) = reader.await {
                lines.extend(collected);
            }
        }

        // Forward the installer output so the UI shows real progress.
        for line in lines.iter().take(400) {
            let trimmed = line.trim();
            if !trimmed.is_empty() {
                progress(trimmed.chars().take(160).collect());
            }
        }

        if !status.success() {
            let tail = lines
                .iter()
                .rev()
                .find(|line| !line.trim().is_empty())
                .map(|line| line.trim().to_string())
                .unwrap_or_else(|| format!("el instalador terminó con {status}"));
            return Err(NexyError::Other(format!(
                "el instalador de {} falló: {tail}",
                instance.loader.display_name()
            )));
        }

        if let Some(id) = self.find_installed(instance) {
            progress(format!("Cargador instalado: {id}"));
            Ok(id)
        } else {
            Err(NexyError::Other(format!(
                "el instalador de {} terminó pero no se encontró la versión creada",
                instance.loader.display_name()
            )))
        }
    }

    fn has_deobfuscated_client(&self) -> bool {
        let client_dir = self
            .game_root
            .join("libraries")
            .join("net")
            .join("minecraft")
            .join("client");
        let Ok(entries) = std::fs::read_dir(&client_dir) else {
            return false;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if let Ok(files) = std::fs::read_dir(&path) {
                    if files
                        .flatten()
                        .any(|file| file.file_name().to_string_lossy().ends_with("-extra.jar"))
                    {
                        return true;
                    }
                }
            }
        }
        false
    }

    fn find_installed(&self, instance: &Instance) -> Option<String> {
        // Forge-family installers generate a deobfuscated `client-extra` jar.
        // Without it the version metadata exists but the game cannot start, so
        // treat such a half-installed loader as missing and run the installer.
        if matches!(
            instance.loader,
            InstanceLoader::Forge | InstanceLoader::NeoForge
        ) && !self.has_deobfuscated_client()
        {
            return None;
        }

        let expected = loader_version_id(
            instance.loader.clone(),
            &instance.version,
            &instance.loader_version,
        );
        let versions = self.versions_dir();

        if let Some(expected) = &expected {
            let safe = safe_version_id(expected);
            if versions.join(&safe).join(format!("{safe}.json")).is_file() {
                return Some(expected.clone());
            }
        }

        // The installer may choose a slightly different id; pick the newest
        // version that inherits from this Minecraft version and looks like the
        // expected loader.
        let entries = std::fs::read_dir(&versions).ok()?;
        let mut best: Option<(String, std::time::SystemTime)> = None;

        for entry in entries.flatten() {
            if !entry.file_type().ok()?.is_dir() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            let json_path = entry.path().join(format!("{name}.json"));
            let Ok(text) = std::fs::read_to_string(&json_path) else {
                continue;
            };
            let Ok(json) = serde_json::from_str::<serde_json::Value>(&text) else {
                continue;
            };

            let inherits = json.get("inheritsFrom").and_then(|value| value.as_str());
            if inherits != Some(instance.version.as_str()) {
                continue;
            }

            let text = format!(
                "{} {}",
                name,
                json.get("mainClass")
                    .and_then(|value| value.as_str())
                    .unwrap_or("")
            )
            .to_lowercase();
            let matches = match instance.loader {
                InstanceLoader::Forge => text.contains("forge"),
                InstanceLoader::NeoForge => text.contains("neoforge"),
                _ => false,
            };
            if !matches {
                continue;
            }

            let modified = entry
                .metadata()
                .and_then(|meta| meta.modified())
                .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
            if best
                .as_ref()
                .map(|(_, time)| modified > *time)
                .unwrap_or(true)
            {
                best = Some((name, modified));
            }
        }

        best.map(|(name, _)| name)
    }

    async fn download(&self, url: &str, destination: &Path) -> Result<()> {
        let response = self
            .http
            .get(url)
            .send()
            .await
            .map_err(|error| NexyError::Http(format!("instalador del cargador: {error}")))?;

        if !response.status().is_success() {
            return Err(NexyError::Http(format!(
                "el instalador del cargador devolvió {}",
                response.status()
            )));
        }

        let bytes = response
            .bytes()
            .await
            .map_err(|error| NexyError::Http(format!("instalador del cargador: {error}")))?;

        if let Some(parent) = destination.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let temp = destination.with_extension("jar.tmp");
        std::fs::write(&temp, &bytes)?;
        if destination.exists() {
            std::fs::remove_file(destination)?;
        }
        std::fs::rename(&temp, destination)?;
        Ok(())
    }
}

impl LoaderInstaller {
    /// Resolves the newest loader version compatible with `mc_version`.
    ///
    /// Used by the instance dialog so users do not have to know loader version
    /// numbers by heart.
    pub async fn available_versions(
        loader: &InstanceLoader,
        mc_version: &str,
    ) -> Result<Vec<String>> {
        available_loader_versions(loader, mc_version).await
    }
}

/// Returns all loader versions known to publish for `mc_version`, ordered
/// newest first. Used to fill the instance dialog's version picker instead of
/// asking the user to type a version number by hand.
pub async fn available_loader_versions(
    loader: &InstanceLoader,
    mc_version: &str,
) -> Result<Vec<String>> {
    let http = reqwest::Client::builder()
        .user_agent("Nexysito/NexyLauncher/0.1.0")
        .build()
        .map_err(|error| NexyError::Http(format!("cliente HTTP: {error}")))?;

    match loader {
        InstanceLoader::Fabric => {
            let url = format!("https://meta.fabricmc.net/v2/versions/loader/{mc_version}");
            let entries: Vec<LoaderEntry> = fetch_json(&http, &url).await?;
            let mut versions: Vec<String> = entries
                .into_iter()
                .map(|entry| entry.loader.version)
                .filter(|v| !v.trim().is_empty())
                .collect();
            versions.sort_by(|a, b| version_key(b).cmp(&version_key(a)));
            if versions.is_empty() {
                return Err(NexyError::Other(format!(
                    "Fabric no publica cargadores para Minecraft {mc_version}"
                )));
            }
            Ok(versions)
        }
        InstanceLoader::Quilt => {
            let url = format!("https://meta.quiltmc.org/v3/versions/loader/{mc_version}");
            let entries: Vec<LoaderEntry> = fetch_json(&http, &url).await?;
            let mut versions: Vec<String> = entries
                .into_iter()
                .map(|entry| entry.loader.version)
                .filter(|v| !v.trim().is_empty())
                .collect();
            versions.sort_by(|a, b| version_key(b).cmp(&version_key(a)));
            if versions.is_empty() {
                return Err(NexyError::Other(format!(
                    "Quilt no publica cargadores para Minecraft {mc_version}"
                )));
            }
            Ok(versions)
        }
        InstanceLoader::Forge => {
            let url =
                "https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json";
            let promotions: Promotions = fetch_json(&http, url).await?;
            let mut versions: Vec<String> = promotions
                .promos
                .keys()
                .filter(|key| key.starts_with(&format!("{mc_version}-")))
                .filter(|key| key.ends_with("-recommended") || key.ends_with("-latest"))
                .map(|key| {
                    key.strip_suffix("-recommended")
                        .or_else(|| key.strip_suffix("-latest"))
                        .unwrap_or(key)
                        .strip_prefix(&format!("{mc_version}-"))
                        .unwrap_or(key)
                        .to_string()
                })
                .collect();
            versions.sort_by(|a, b| version_key(b).cmp(&version_key(a)));
            versions.dedup();
            if versions.is_empty() {
                return Err(NexyError::Other(format!(
                    "Forge no publica versiones para Minecraft {mc_version}"
                )));
            }
            Ok(versions)
        }
        InstanceLoader::NeoForge if mc_version == "1.20.1" => {
            let url = "https://maven.neoforged.net/releases/net/neoforged/forge/maven-metadata.xml";
            let xml = fetch_text(&http, url).await?;
            let mut versions: Vec<String> = xml_versions(&xml)
                .into_iter()
                .filter_map(|version| version.strip_prefix("1.20.1-").map(str::to_string))
                .filter(|version| !version.contains('-'))
                .collect();
            versions.sort_by(|a, b| version_key(b).cmp(&version_key(a)));
            versions.dedup();
            Ok(versions)
        }
        InstanceLoader::NeoForge => {
            let prefix = neoforge_prefix(mc_version).ok_or_else(|| {
                NexyError::Other(format!("versión de Minecraft no válida: {mc_version}"))
            })?;
            let url =
                "https://maven.neoforged.net/releases/net/neoforged/neoforge/maven-metadata.xml";
            let xml = fetch_text(&http, url).await?;
            let mut versions: Vec<String> = xml_versions(&xml)
                .into_iter()
                .filter(|version| version.starts_with(&prefix))
                .map(|version| {
                    version
                        .strip_prefix(prefix.as_str())
                        .unwrap_or(version.as_str())
                        .to_string()
                })
                .filter(|version| !version.contains('-'))
                .collect();
            versions.sort_by(|a, b| version_key(b).cmp(&version_key(a)));
            versions.dedup();
            Ok(versions)
        }
        InstanceLoader::Vanilla => Ok(Vec::new()),
        InstanceLoader::Custom(name) => {
            Err(NexyError::Other(format!("cargador desconocido: {name}")))
        }
    }
}

pub async fn latest_loader_version(loader: &InstanceLoader, mc_version: &str) -> Result<String> {
    let http = reqwest::Client::builder()
        .user_agent("Nexysito/NexyLauncher/0.1.0")
        .build()
        .map_err(|error| NexyError::Http(format!("cliente HTTP: {error}")))?;

    match loader {
        InstanceLoader::Fabric => {
            let url = format!("https://meta.fabricmc.net/v2/versions/loader/{mc_version}");
            let entries: Vec<LoaderEntry> = fetch_json(&http, &url).await?;
            loader_version_from_entries("Fabric", mc_version, entries)
        }
        InstanceLoader::Quilt => {
            let url = format!("https://meta.quiltmc.org/v3/versions/loader/{mc_version}");
            let entries: Vec<LoaderEntry> = fetch_json(&http, &url).await?;
            entries
                .into_iter()
                .map(|entry| entry.loader.version)
                .find(|version| !version.trim().is_empty())
                .ok_or_else(|| {
                    NexyError::Other(format!(
                        "Quilt no publica cargadores para Minecraft {mc_version}"
                    ))
                })
        }
        InstanceLoader::Forge => {
            let url =
                "https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json";
            let promotions: Promotions = fetch_json(&http, url).await?;
            promotions
                .promos
                .get(&format!("{mc_version}-recommended"))
                .or_else(|| promotions.promos.get(&format!("{mc_version}-latest")))
                .cloned()
                .ok_or_else(|| {
                    NexyError::Other(format!(
                        "Forge no publica versiones para Minecraft {mc_version}"
                    ))
                })
        }
        InstanceLoader::NeoForge if mc_version == "1.20.1" => {
            let url = "https://maven.neoforged.net/releases/net/neoforged/forge/maven-metadata.xml";
            let xml = fetch_text(&http, url).await?;
            let mut versions: Vec<String> = xml_versions(&xml)
                .into_iter()
                .filter_map(|version| version.strip_prefix("1.20.1-").map(str::to_string))
                .filter(|version| !version.contains('-'))
                .collect();
            versions.sort_by_key(|version| version_key(version));
            versions.pop().ok_or_else(|| {
                NexyError::Other("NeoForge no publica versiones para Minecraft 1.20.1".to_string())
            })
        }
        InstanceLoader::NeoForge => {
            let prefix = neoforge_prefix(mc_version).ok_or_else(|| {
                NexyError::Other(format!("versión de Minecraft no válida: {mc_version}"))
            })?;
            let url =
                "https://maven.neoforged.net/releases/net/neoforged/neoforge/maven-metadata.xml";
            let xml = fetch_text(&http, url).await?;
            let mut versions: Vec<String> = xml_versions(&xml)
                .into_iter()
                .filter(|version| version.starts_with(&prefix))
                .collect();
            let stable: Vec<String> = versions
                .iter()
                .filter(|version| !version.contains('-'))
                .cloned()
                .collect();
            if !stable.is_empty() {
                versions = stable;
            }
            versions.sort_by_key(|version| version_key(version));
            versions.pop().ok_or_else(|| {
                NexyError::Other(format!(
                    "NeoForge no publica versiones para Minecraft {mc_version}"
                ))
            })
        }
        InstanceLoader::Vanilla => Err(NexyError::Other(
            "Vanilla no necesita una versión de cargador".to_string(),
        )),
        InstanceLoader::Custom(name) => {
            Err(NexyError::Other(format!("cargador desconocido: {name}")))
        }
    }
}

#[derive(Debug, serde::Deserialize)]
struct LoaderEntry {
    #[serde(default)]
    loader: LoaderInfo,
}

#[derive(Debug, Default, serde::Deserialize)]
struct LoaderInfo {
    #[serde(default)]
    version: String,
    #[serde(default)]
    stable: bool,
}

/// Meta endpoints nest the loader build under `loader`; prefer the newest
/// stable release and fall back to the first published build.
fn loader_version_from_entries(
    loader_name: &str,
    mc_version: &str,
    entries: Vec<LoaderEntry>,
) -> Result<String> {
    let mut fallback: Option<String> = None;
    for entry in entries {
        let version = entry.loader.version;
        if version.trim().is_empty() {
            continue;
        }
        if entry.loader.stable {
            return Ok(version);
        }
        if fallback.is_none() {
            fallback = Some(version);
        }
    }
    fallback.ok_or_else(|| {
        NexyError::Other(format!(
            "{loader_name} no publica cargadores para Minecraft {mc_version}"
        ))
    })
}

#[derive(Debug, serde::Deserialize)]
struct Promotions {
    #[serde(default)]
    promos: std::collections::HashMap<String, String>,
}

async fn fetch_json<T: serde::de::DeserializeOwned>(
    http: &reqwest::Client,
    url: &str,
) -> Result<T> {
    let response = http
        .get(url)
        .send()
        .await
        .map_err(|error| NexyError::Http(format!("versiones del cargador: {error}")))?;
    if !response.status().is_success() {
        return Err(NexyError::Http(format!(
            "el servicio de cargadores devolvió {}",
            response.status()
        )));
    }
    response
        .json()
        .await
        .map_err(|error| NexyError::Other(format!("respuesta del cargador inválida: {error}")))
}

async fn fetch_text(http: &reqwest::Client, url: &str) -> Result<String> {
    let response = http
        .get(url)
        .send()
        .await
        .map_err(|error| NexyError::Http(format!("versiones del cargador: {error}")))?;
    if !response.status().is_success() {
        return Err(NexyError::Http(format!(
            "el servicio de cargadores devolvió {}",
            response.status()
        )));
    }
    response
        .text()
        .await
        .map_err(|error| NexyError::Http(format!("respuesta del cargador: {error}")))
}

fn xml_versions(xml: &str) -> Vec<String> {
    let mut versions = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find("<version>") {
        let after = &rest[start + "<version>".len()..];
        let Some(end) = after.find("</version>") else {
            break;
        };
        versions.push(after[..end].trim().to_string());
        rest = &after[end + "</version>".len()..];
    }
    versions
}

fn version_key(version: &str) -> Vec<u32> {
    version
        .split(|c: char| !c.is_ascii_digit())
        .filter(|part| !part.is_empty())
        .map(|part| part.parse::<u32>().unwrap_or(0))
        .collect()
}

fn neoforge_prefix(mc_version: &str) -> Option<String> {
    let mut parts = mc_version.split('.');
    let major = parts.next()?;
    let minor = parts.next()?;
    let patch = parts.next().unwrap_or("0");
    if major != "1" {
        return None;
    }
    Some(format!("{minor}.{patch}."))
}

/// Returns the id the official installer uses for a loader, when known.
pub fn loader_version_id(
    loader: InstanceLoader,
    mc_version: &str,
    loader_version: &str,
) -> Option<String> {
    let loader_version = loader_version.trim();
    if loader_version.is_empty() {
        return None;
    }

    Some(match loader {
        InstanceLoader::Fabric => format!("fabric-loader-{loader_version}-{mc_version}"),
        InstanceLoader::Quilt => format!("quilt-loader-{loader_version}-{mc_version}"),
        InstanceLoader::Forge => format!("{mc_version}-forge-{loader_version}"),
        InstanceLoader::NeoForge => {
            if mc_version == "1.20.1" {
                format!("{mc_version}-forge-{loader_version}")
            } else {
                format!("neoforge-{loader_version}")
            }
        }
        InstanceLoader::Vanilla => return None,
        InstanceLoader::Custom(_) => return None,
    })
}

fn installer_url(loader: &InstanceLoader, mc_version: &str, loader_version: &str) -> String {
    match loader {
        InstanceLoader::NeoForge if mc_version == "1.20.1" => format!(
            "https://maven.neoforged.net/releases/net/neoforged/forge/{mc_version}-{loader_version}/forge-{mc_version}-{loader_version}-installer.jar"
        ),
        InstanceLoader::NeoForge => format!(
            "https://maven.neoforged.net/releases/net/neoforged/neoforge/{loader_version}/neoforge-{loader_version}-installer.jar"
        ),
        _ => format!(
            "https://maven.minecraftforge.net/net/minecraftforge/forge/{mc_version}-{loader_version}/forge-{mc_version}-{loader_version}-installer.jar"
        ),
    }
}

async fn read_lines<R>(stream: R) -> Vec<String>
where
    R: tokio::io::AsyncRead + Unpin,
{
    let mut lines = Vec::new();
    let mut reader = BufReader::new(stream).lines();
    while let Ok(Some(line)) = reader.next_line().await {
        lines.push(line);
        if lines.len() > 600 {
            lines.remove(0);
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_nested_fabric_loader_entries() {
        let json = r#"[
            {"loader":{"version":"0.21.0-beta.1","stable":false}},
            {"loader":{"version":"0.20.1","stable":true}},
            {"loader":{"version":"0.20.0","stable":true}}
        ]"#;
        let entries: Vec<LoaderEntry> = serde_json::from_str(json).expect("valid entries");
        assert_eq!(entries[0].loader.version, "0.21.0-beta.1");
        assert!(!entries[0].loader.stable);
        assert_eq!(
            loader_version_from_entries("Fabric", "1.21.4", entries).expect("version"),
            "0.20.1"
        );
    }

    #[test]
    fn falls_back_when_no_stable_loader_entry() {
        let json = r#"[{"loader":{"version":"0.21.0-beta.1","stable":false}}]"#;
        let entries: Vec<LoaderEntry> = serde_json::from_str(json).expect("valid entries");
        assert_eq!(
            loader_version_from_entries("Fabric", "1.21.4", entries).expect("version"),
            "0.21.0-beta.1"
        );
    }
}

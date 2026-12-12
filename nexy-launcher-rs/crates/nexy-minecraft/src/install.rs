//! Downloads and prepares every file Minecraft needs before launching.
//!
//! The installer resolves the version chain (including loader versions that use
//! `inheritsFrom`), downloads the client jar, libraries, natives and assets, and
//! extracts legacy native jars.

use sha1::{Digest, Sha1};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::Semaphore;
use tokio::task::JoinSet;

use nexy_core::error::{NexyError, Result};

use crate::assets::AssetIndex;
use crate::version::{AssetIndexRef, Version, VersionArguments, VersionLibrary, VersionLogging};

const ASSET_BASE_URL: &str = "https://resources.download.minecraft.net";
const MAX_VERSION_DEPTH: usize = 12;

/// Callback used to report human-readable progress to the UI.
pub type ProgressFn<'a> = &'a (dyn Fn(String) + Send + Sync);

/// Everything needed to build the command line for a version.
#[derive(Debug, Clone)]
pub struct PreparedVersion {
    /// Merged version metadata (parents applied, loaders overlaid).
    pub version: Version,
    /// Version actually launched (leaf of the inheritance chain).
    pub version_id: String,
    /// Version whose client jar is used.
    pub jar_version: String,
    pub client_jar: PathBuf,
    pub classpath: Vec<PathBuf>,
    pub natives_dir: PathBuf,
    pub asset_index: Option<AssetIndexRef>,
    pub game_assets_dir: PathBuf,
    pub logging_path: Option<PathBuf>,
    pub uses_legacy_natives: bool,
    pub java_major: Option<u32>,
}

/// Resolves and downloads a Minecraft version into a game root.
#[derive(Debug, Clone)]
pub struct VersionInstaller {
    http: reqwest::Client,
    game_root: PathBuf,
}

impl VersionInstaller {
    pub fn new(game_root: impl Into<PathBuf>) -> Self {
        Self {
            http: reqwest::Client::builder()
                .user_agent("Nexysito/NexyLauncher/0.1.0")
                .build()
                .unwrap_or_default(),
            game_root: game_root.into(),
        }
    }

    pub fn game_root(&self) -> &Path {
        &self.game_root
    }

    pub fn versions_dir(&self) -> PathBuf {
        self.game_root.join("versions")
    }

    pub fn libraries_dir(&self) -> PathBuf {
        self.game_root.join("libraries")
    }

    pub fn assets_dir(&self) -> PathBuf {
        self.game_root.join("assets")
    }

    pub fn natives_dir(&self, version_id: &str) -> PathBuf {
        self.game_root
            .join("natives")
            .join(safe_version_id(version_id))
    }

    /// Prepares a version, downloading anything that is missing.
    pub async fn ensure(
        &self,
        version_id: &str,
        progress: ProgressFn<'_>,
    ) -> Result<PreparedVersion> {
        let mut features = HashMap::new();
        features.insert("is_demo_user".to_string(), false);
        features.insert("has_custom_resolution".to_string(), true);
        features.insert("has_quick_plays_support".to_string(), false);
        features.insert("is_quick_play_singleplayer".to_string(), false);
        features.insert("is_quick_play_multiplayer".to_string(), false);
        features.insert("is_quick_play_realms".to_string(), false);

        progress(format!("Comprobando la versión {version_id}…"));
        let raw = self.load_version_chain(version_id).await?;

        // The client jar normally lives in the base version of the chain; a
        // loader may override it with an explicit `jar` field.
        let explicit_jar = raw
            .iter()
            .rev()
            .find_map(|version| version.jar.clone().filter(|jar| !jar.trim().is_empty()));
        let base_jar_version = raw
            .iter()
            .rev()
            .find(|version| version.downloads.client.is_some())
            .map(|version| version.id.clone());

        let version = merge_chain(raw);
        let leaf_id = version.id.clone();
        let jar_version = explicit_jar
            .or(base_jar_version)
            .unwrap_or_else(|| leaf_id.clone());

        let uses_legacy_natives = base_uses_legacy_natives(&jar_version);

        // Client jar -----------------------------------------------------
        progress("Comprobando el cliente de Minecraft…".to_string());
        let mut client_jar = self.ensure_client_jar(&jar_version, &version).await?;

        // Libraries ------------------------------------------------------
        progress("Comprobando librerías…".to_string());
        let libraries = version.resolve_libraries(&features);
        let (mut classpath, native_jars) = self
            .ensure_libraries(&libraries, uses_legacy_natives, progress)
            .await?;

        // Forge-family installers generate a deobfuscated `client-extra` jar and
        // a `universal` loader jar. They replace the obfuscated vanilla client
        // on the classpath and are not listed in the version metadata.
        if leaf_id.to_lowercase().contains("forge") {
            if let Some(extra) =
                self.find_generated_jar(&["net", "minecraft", "client"], "-extra.jar")
            {
                client_jar = extra;

                if let Some(universal) = self
                    .find_generated_jar(&["net", "neoforged", "neoforge"], "-universal.jar")
                    .or_else(|| {
                        self.find_generated_jar(
                            &["net", "minecraftforge", "forge"],
                            "-universal.jar",
                        )
                    })
                {
                    let safe_leaf = safe_version_id(&leaf_id);
                    let directory = self.versions_dir().join(&safe_leaf);
                    let destination = directory.join(format!("{safe_leaf}.jar"));
                    if !destination.exists() {
                        std::fs::create_dir_all(&directory)?;
                        std::fs::copy(&universal, &destination)?;
                    }
                    classpath.push(destination);
                }
            }
        }

        // Natives --------------------------------------------------------
        let natives_dir = self.natives_dir(&leaf_id);
        if uses_legacy_natives {
            progress("Extrayendo librerías nativas…".to_string());
            self.extract_natives(&native_jars, &natives_dir)?;
        } else {
            std::fs::create_dir_all(&natives_dir)?;
        }

        // Assets ---------------------------------------------------------
        let (asset_index, game_assets_dir) = self.ensure_assets(&version, progress).await?;

        // Logging --------------------------------------------------------
        let logging_path = self.ensure_logging(&version).await?;

        let java_major = version
            .java_version
            .as_ref()
            .map(|java| java.major_version)
            .filter(|major| *major > 0);

        Ok(PreparedVersion {
            version,
            version_id: leaf_id,
            jar_version,
            client_jar,
            classpath,
            natives_dir,
            asset_index,
            game_assets_dir,
            logging_path,
            uses_legacy_natives,
            java_major,
        })
    }

    // ------------------------------------------------------------- versions

    async fn load_version_chain(&self, version_id: &str) -> Result<Vec<Version>> {
        let mut chain = Vec::new();
        let mut seen = HashSet::new();
        let mut current = version_id.to_string();

        loop {
            let safe = safe_version_id(&current);
            if safe.is_empty() {
                return Err(NexyError::VersionManifest(format!(
                    "El identificador de versión «{current}» no es válido"
                )));
            }
            if chain.len() >= MAX_VERSION_DEPTH {
                return Err(NexyError::VersionManifest(
                    "La cadena de versiones heredadas es demasiado larga".into(),
                ));
            }
            if !seen.insert(safe.clone()) {
                return Err(NexyError::VersionManifest(
                    "La cadena de versiones heredadas contiene un ciclo".into(),
                ));
            }

            let version = self.load_version_json(&current).await?;
            let parent = version
                .inherits_from
                .clone()
                .filter(|parent| !parent.trim().is_empty());
            chain.push(version);

            match parent {
                Some(parent) => current = parent,
                None => break,
            }
        }

        chain.reverse();
        Ok(chain)
    }

    async fn load_version_json(&self, version_id: &str) -> Result<Version> {
        let safe = safe_version_id(version_id);
        let directory = self.versions_dir().join(&safe);
        let path = directory.join(format!("{safe}.json"));

        if let Ok(text) = std::fs::read_to_string(&path) {
            if !text.trim().is_empty() {
                if let Ok(version) = serde_json::from_str::<Version>(&text) {
                    return Ok(version);
                }
            }
        }

        let manifest = crate::version::VersionManifest::fetch().await?;
        let entry = manifest.find_version(version_id).ok_or_else(|| {
            NexyError::VersionManifest(format!(
                "La versión «{version_id}» no existe en el manifiesto"
            ))
        })?;

        let text = self.fetch_text(&entry.url, "version.json").await?;
        if let Some(expected) = entry.sha1.as_deref().filter(|sha| !sha.is_empty()) {
            let actual = hex::encode(Sha1::digest(text.as_bytes()));
            if !actual.eq_ignore_ascii_case(expected) {
                return Err(NexyError::IntegrityCheckFailed(format!(
                    "version.json de {version_id} no coincide con su SHA-1"
                )));
            }
        }

        let version: Version = serde_json::from_str(&text)
            .map_err(|e| NexyError::VersionManifest(format!("version.json inválido: {e}")))?;

        std::fs::create_dir_all(&directory)?;
        let temp = path.with_extension("json.tmp");
        std::fs::write(&temp, text.as_bytes())?;
        if path.exists() {
            let _ = std::fs::remove_file(&path);
        }
        std::fs::rename(&temp, &path)?;

        Ok(version)
    }

    async fn ensure_client_jar(&self, jar_version: &str, merged: &Version) -> Result<PathBuf> {
        let safe = safe_version_id(jar_version);
        let directory = self.versions_dir().join(&safe);
        let path = directory.join(format!("{safe}.jar"));
        std::fs::create_dir_all(&directory)?;

        let client = merged.downloads.client.clone();

        if file_ready(&path, client.as_ref().map(|c| c.size).unwrap_or(0)) {
            return Ok(path);
        }

        let client = match client {
            Some(client) => client,
            None => {
                let base = self.load_version_json(jar_version).await?;
                base.downloads.client.ok_or_else(|| {
                    NexyError::DownloadFailed(format!(
                        "La versión {jar_version} no publica un cliente descargable"
                    ))
                })?
            }
        };

        self.download(&client.url, &path, Some(client.sha1.as_str()), client.size)
            .await?;

        Ok(path)
    }

    /// Searches `libraries/<segments…>` recursively for a jar ending in
    /// `suffix`. Loader installers put generated artifacts in versioned
    /// subfolders that are not part of the version metadata.
    fn find_generated_jar(&self, segments: &[&str], suffix: &str) -> Option<PathBuf> {
        let mut root = self.libraries_dir();
        for segment in segments {
            root = root.join(segment);
        }
        find_file_with_suffix(&root, suffix)
    }

    // ------------------------------------------------------------ libraries

    async fn ensure_libraries(
        &self,
        libraries: &[&VersionLibrary],
        legacy_natives: bool,
        progress: ProgressFn<'_>,
    ) -> Result<(Vec<PathBuf>, Vec<NativeJar>)> {
        let libraries_dir = self.libraries_dir();
        std::fs::create_dir_all(&libraries_dir)?;

        let mut classpath = Vec::new();
        let mut native_jars = Vec::new();
        let total = libraries.len();
        let mut done = 0usize;

        for library in libraries {
            if let Some(artifact) = artifact_for(library, None) {
                let path = libraries_dir.join(&artifact.relative);
                if !file_ready(&path, artifact.size) {
                    if let Err(error) = self
                        .download(
                            &artifact.url,
                            &path,
                            artifact.sha1.as_deref(),
                            artifact.size,
                        )
                        .await
                    {
                        return Err(NexyError::DownloadFailed(format!(
                            "No se pudo descargar la librería «{}»: {error}",
                            library.name
                        )));
                    }
                }
                if path.exists() {
                    classpath.push(path);
                }
            }

            if legacy_natives {
                if let Some(classifier) = native_classifier(library) {
                    if let Some(artifact) = artifact_for(library, Some(&classifier)) {
                        let path = libraries_dir.join(&artifact.relative);
                        if !file_ready(&path, artifact.size) {
                            if let Err(error) = self
                                .download(
                                    &artifact.url,
                                    &path,
                                    artifact.sha1.as_deref(),
                                    artifact.size,
                                )
                                .await
                            {
                                return Err(NexyError::DownloadFailed(format!(
                                    "No se pudo descargar los nativos de «{}»: {error}",
                                    library.name
                                )));
                            }
                        }
                        if path.exists() {
                            let exclude = library
                                .extract
                                .as_ref()
                                .map(|extract| extract.exclude.clone())
                                .unwrap_or_default();
                            native_jars.push(NativeJar { path, exclude });
                        }
                    }
                }
            }

            done += 1;
            if done % 12 == 0 || done == total {
                progress(format!("Librerías: {done}/{total}"));
            }
        }

        Ok((classpath, native_jars))
    }

    fn extract_natives(&self, native_jars: &[NativeJar], natives_dir: &Path) -> Result<()> {
        if natives_dir.exists() {
            let _ = std::fs::remove_dir_all(natives_dir);
        }
        std::fs::create_dir_all(natives_dir)?;

        for jar in native_jars {
            let file = std::fs::File::open(&jar.path)?;
            let mut archive = zip::ZipArchive::new(file)
                .map_err(|e| NexyError::Other(format!("nativos inválidos: {e}")))?;

            for index in 0..archive.len() {
                let mut entry = archive
                    .by_index(index)
                    .map_err(|e| NexyError::Other(format!("entrada nativa inválida: {e}")))?;

                if entry.is_dir() {
                    continue;
                }

                let name = entry.name().to_string();
                if name.starts_with("META-INF/") || name.ends_with(".git") {
                    continue;
                }
                if jar
                    .exclude
                    .iter()
                    .any(|pattern| !pattern.is_empty() && name.starts_with(pattern))
                {
                    continue;
                }

                let destination = natives_dir.join(&name);
                if let Some(parent) = destination.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                let mut output = std::fs::File::create(&destination)?;
                std::io::copy(&mut entry, &mut output)?;
            }
        }

        Ok(())
    }

    // --------------------------------------------------------------- assets

    async fn ensure_assets(
        &self,
        version: &Version,
        progress: ProgressFn<'_>,
    ) -> Result<(Option<AssetIndexRef>, PathBuf)> {
        let assets_dir = self.assets_dir();
        std::fs::create_dir_all(&assets_dir)?;

        let Some(index_ref) = version.asset_index.clone() else {
            return Ok((None, assets_dir));
        };
        if index_ref.id.is_empty() || index_ref.url.is_empty() {
            return Ok((None, assets_dir));
        }

        let index_path = assets_dir
            .join("indexes")
            .join(format!("{}.json", safe_version_id(&index_ref.id)));

        if !file_ready(&index_path, index_ref.size) {
            progress("Descargando el índice de recursos…".to_string());
            self.download(
                &index_ref.url,
                &index_path,
                Some(index_ref.sha1.as_str()),
                index_ref.size,
            )
            .await?;
        }

        let text = std::fs::read_to_string(&index_path)?;
        let index: AssetIndex = serde_json::from_str(&text)
            .map_err(|e| NexyError::Other(format!("índice de assets inválido: {e}")))?;

        let game_assets_dir = if index.is_virtual {
            assets_dir
                .join("virtual")
                .join(safe_version_id(&index_ref.id))
        } else {
            assets_dir.clone()
        };

        progress("Comprobando recursos del juego…".to_string());

        let mut missing = Vec::new();
        for (name, object) in &index.objects {
            if object.hash.len() < 4 {
                continue;
            }
            let path = index.object_path(&assets_dir, &object.hash);
            if !path.exists() {
                missing.push((name.clone(), object.hash.clone(), object.size, path));
            }
        }

        let total = missing.len();
        if total > 0 {
            progress(format!("Descargando {total} recursos del juego…"));
            let client = self.http.clone();
            let semaphore = Arc::new(Semaphore::new(32));
            let mut set: JoinSet<Result<()>> = JoinSet::new();

            for (_, hash, size, path) in missing {
                let permit = semaphore
                    .clone()
                    .acquire_owned()
                    .await
                    .map_err(|_| NexyError::Other("descarga de assets cancelada".into()))?;
                let client = client.clone();
                set.spawn(async move {
                    let _permit = permit;
                    let url = format!("{ASSET_BASE_URL}/{}/{}", &hash[..2], hash);
                    download_with(&client, &url, &path, None, size).await
                });
            }

            let mut done = 0usize;
            while let Some(result) = set.join_next().await {
                match result {
                    Ok(Ok(())) => {}
                    Ok(Err(error)) => return Err(error),
                    Err(error) => {
                        return Err(NexyError::Other(format!(
                            "descarga de assets interrumpida: {error}"
                        )))
                    }
                }
                done += 1;
                if done % 200 == 0 || done == total {
                    progress(format!("Recursos: {done}/{total}"));
                }
            }
        }

        // Legacy versions read assets from a virtual folder or `resources/`.
        if index.is_virtual || index.map_to_resources {
            let virtual_root = if index.is_virtual {
                Some(
                    assets_dir
                        .join("virtual")
                        .join(safe_version_id(&index_ref.id)),
                )
            } else {
                None
            };
            let resources_root = if index.map_to_resources {
                Some(self.game_root.join("resources"))
            } else {
                None
            };

            for (name, object) in &index.objects {
                if object.hash.len() < 4 {
                    continue;
                }
                let source = index.object_path(&assets_dir, &object.hash);
                if !source.exists() {
                    continue;
                }

                if let Some(root) = &virtual_root {
                    let destination = root.join(name);
                    if !destination.exists() {
                        if let Some(parent) = destination.parent() {
                            std::fs::create_dir_all(parent)?;
                        }
                        copy_or_link(&source, &destination);
                    }
                }
                if let Some(root) = &resources_root {
                    let destination = root.join(name);
                    if !destination.exists() {
                        if let Some(parent) = destination.parent() {
                            std::fs::create_dir_all(parent)?;
                        }
                        copy_or_link(&source, &destination);
                    }
                }
            }
        }

        Ok((Some(index_ref), game_assets_dir))
    }

    // -------------------------------------------------------------- logging

    async fn ensure_logging(&self, version: &Version) -> Result<Option<PathBuf>> {
        let Some(logging) = &version.logging else {
            return Ok(None);
        };
        let VersionLogging { client } = logging;
        if client.file.url.is_empty() {
            return Ok(None);
        }

        let directory = self.assets_dir().join("log_configs");
        std::fs::create_dir_all(&directory)?;
        let name = if client.file.id.is_empty() {
            "client-log4j.xml".to_string()
        } else {
            safe_version_id(&client.file.id)
        };
        let path = directory.join(name);

        if !file_ready(&path, client.file.size) {
            self.download(
                &client.file.url,
                &path,
                Some(client.file.sha1.as_str()),
                client.file.size,
            )
            .await?;
        }

        Ok(Some(path))
    }

    // ------------------------------------------------------------ downloads

    async fn fetch_text(&self, url: &str, context: &str) -> Result<String> {
        let response = self
            .http
            .get(url)
            .send()
            .await
            .map_err(|e| NexyError::Http(format!("{context}: {e}")))?;

        if !response.status().is_success() {
            return Err(NexyError::Http(format!(
                "{context} devolvió {}",
                response.status()
            )));
        }

        response
            .text()
            .await
            .map_err(|e| NexyError::Http(format!("{context}: respuesta inválida ({e})")))
    }

    async fn download(
        &self,
        url: &str,
        destination: &Path,
        sha1: Option<&str>,
        size: u64,
    ) -> Result<()> {
        download_with(&self.http, url, destination, sha1, size).await
    }
}

struct NativeJar {
    path: PathBuf,
    exclude: Vec<String>,
}

struct ArtifactFile {
    relative: PathBuf,
    url: String,
    sha1: Option<String>,
    size: u64,
}

fn artifact_for(library: &VersionLibrary, classifier: Option<&str>) -> Option<ArtifactFile> {
    let downloads = library.downloads.as_ref();

    if let Some(classifier) = classifier {
        let info = downloads
            .and_then(|d| d.classifiers.as_ref().and_then(|map| map.get(classifier)))
            .or_else(|| {
                downloads.and_then(|d| d.natives.as_ref().and_then(|map| map.get(classifier)))
            });

        if let Some(info) = info {
            let relative = info
                .path
                .clone()
                .map(PathBuf::from)
                .or_else(|| maven_path(&library.name, Some(classifier)))?;
            return Some(ArtifactFile {
                relative,
                url: info.url.clone(),
                sha1: non_empty(&info.sha1),
                size: info.size,
            });
        }

        // Maven-only loader library with a native classifier.
        let base = library.url.as_deref()?;
        let relative = maven_path(&library.name, Some(classifier))?;
        return Some(ArtifactFile {
            url: join_url(base, &relative),
            relative,
            sha1: None,
            size: 0,
        });
    }

    if let Some(artifact) = downloads.and_then(|d| d.artifact.as_ref()) {
        let relative = artifact
            .path
            .clone()
            .map(PathBuf::from)
            .or_else(|| maven_path(&library.name, None))?;
        return Some(ArtifactFile {
            relative,
            url: artifact.url.clone(),
            sha1: non_empty(&artifact.sha1),
            size: artifact.size,
        });
    }

    let base = library.url.as_deref()?;
    let relative = maven_path(&library.name, None)?;
    Some(ArtifactFile {
        url: join_url(base, &relative),
        relative,
        sha1: None,
        size: 0,
    })
}

fn native_classifier(library: &VersionLibrary) -> Option<String> {
    let natives = library.natives.as_ref()?;
    let os = match std::env::consts::OS {
        "windows" => "windows",
        "macos" => "osx",
        "linux" => "linux",
        _ => return None,
    };
    natives.get(os).cloned()
}

fn maven_path(name: &str, classifier_override: Option<&str>) -> Option<PathBuf> {
    let (coordinates, extension) = match name.split_once('@') {
        Some((coordinates, extension)) => (coordinates, extension),
        None => (name, "jar"),
    };
    let parts: Vec<&str> = coordinates.split(':').collect();
    if parts.len() < 3 {
        return None;
    }

    let group = parts[0];
    let artifact = parts[1];
    let version = parts[2];
    let classifier = classifier_override.or_else(|| parts.get(3).copied());

    let mut filename = format!("{artifact}-{version}");
    if let Some(classifier) = classifier.filter(|value| !value.is_empty()) {
        filename.push('-');
        filename.push_str(classifier);
    }
    filename.push('.');
    filename.push_str(if extension.is_empty() {
        "jar"
    } else {
        extension
    });

    let mut path = PathBuf::new();
    for part in group.split('.') {
        path.push(part);
    }
    path.push(artifact);
    path.push(version);
    path.push(filename);
    Some(path)
}

fn join_url(base: &str, relative: &Path) -> String {
    let relative = relative.to_string_lossy().replace('\\', "/");
    format!(
        "{}/{}",
        base.trim_end_matches('/'),
        relative.trim_start_matches('/')
    )
}

fn non_empty(value: &str) -> Option<String> {
    if value.trim().is_empty() {
        None
    } else {
        Some(value.to_string())
    }
}

fn find_file_with_suffix(root: &Path, suffix: &str) -> Option<PathBuf> {
    let entries = std::fs::read_dir(root).ok()?;
    let mut directories = Vec::new();

    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            directories.push(path);
        } else if path
            .file_name()
            .map(|name| name.to_string_lossy().ends_with(suffix))
            .unwrap_or(false)
        {
            return Some(path);
        }
    }

    for directory in directories {
        if let Some(found) = find_file_with_suffix(&directory, suffix) {
            return Some(found);
        }
    }

    None
}

fn file_ready(path: &Path, expected_size: u64) -> bool {
    let Ok(metadata) = std::fs::metadata(path) else {
        return false;
    };
    if !metadata.is_file() || metadata.len() == 0 {
        return false;
    }
    if expected_size > 0 && metadata.len() != expected_size {
        return false;
    }
    true
}

async fn download_with(
    client: &reqwest::Client,
    url: &str,
    destination: &Path,
    sha1: Option<&str>,
    size: u64,
) -> Result<()> {
    if let Some(parent) = destination.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }

    let response = client
        .get(url)
        .send()
        .await
        .map_err(|e| NexyError::Http(format!("descarga {url}: {e}")))?;

    if !response.status().is_success() {
        return Err(NexyError::DownloadFailed(format!(
            "{url} devolvió {}",
            response.status()
        )));
    }

    let bytes = response
        .bytes()
        .await
        .map_err(|e| NexyError::DownloadFailed(format!("{url}: {e}")))?;

    if size > 0 && bytes.len() as u64 != size {
        return Err(NexyError::IntegrityCheckFailed(format!(
            "{url}: se esperaban {size} bytes y llegaron {}",
            bytes.len()
        )));
    }

    if let Some(expected) = sha1.filter(|value| !value.is_empty()) {
        let actual = hex::encode(Sha1::digest(&bytes));
        if !actual.eq_ignore_ascii_case(expected) {
            return Err(NexyError::IntegrityCheckFailed(format!(
                "{url}: SHA-1 no coincide"
            )));
        }
    }

    let temp = destination.with_extension(format!(
        "{}.tmp",
        destination
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or("download")
    ));
    tokio::fs::write(&temp, &bytes).await?;

    if destination.exists() {
        tokio::fs::remove_file(destination).await?;
    }
    tokio::fs::rename(&temp, destination).await?;
    Ok(())
}

fn copy_or_link(source: &Path, destination: &Path) {
    if std::fs::hard_link(source, destination).is_err() {
        let _ = std::fs::copy(source, destination);
    }
}

/// Merges a parent-to-child version chain into a single launchable version.
fn merge_chain(chain: Vec<Version>) -> Version {
    let mut iter = chain.into_iter();
    let Some(mut merged) = iter.next() else {
        return Version {
            id: String::new(),
            version_type: crate::version::VersionType::Release,
            inherits_from: None,
            main_class: String::new(),
            arguments: None,
            minecraft_arguments: None,
            libraries: Vec::new(),
            logging: None,
            asset_index: None,
            assets: None,
            downloads: Default::default(),
            java_version: None,
            release_time: String::new(),
            time: String::new(),
            minimum_launcher_version: 0,
            compliance_level: None,
            jar: None,
        };
    };

    for child in iter {
        if !child.main_class.is_empty() {
            merged.main_class = child.main_class.clone();
        }
        if child.assets.is_some() {
            merged.assets = child.assets.clone();
        }
        if child.asset_index.is_some() {
            merged.asset_index = child.asset_index.clone();
        }
        if child.downloads.client.is_some() {
            merged.downloads.client = child.downloads.client.clone();
        }
        if child.java_version.is_some() {
            merged.java_version = child.java_version.clone();
        }
        if child.logging.is_some() {
            merged.logging = child.logging.clone();
        }
        if !child.release_time.is_empty() {
            merged.release_time = child.release_time.clone();
        }
        if !child.time.is_empty() {
            merged.time = child.time.clone();
        }
        if child.compliance_level.is_some() {
            merged.compliance_level = child.compliance_level;
        }
        if child.jar.is_some() {
            merged.jar = child.jar.clone();
        }

        merged.libraries = merge_libraries(&merged.libraries, &child.libraries);
        merged.arguments = merge_arguments(&merged, &child);
        if merged.arguments.is_none() {
            if let Some(child_legacy) = &child.minecraft_arguments {
                let parent = merged.minecraft_arguments.clone().unwrap_or_default();
                merged.minecraft_arguments = Some(merge_legacy_arguments(&parent, child_legacy));
            }
        }

        merged.id = child.id.clone();
        merged.version_type = child.version_type;
        merged.inherits_from = None;
    }

    merged
}

fn merge_arguments(parent: &Version, child: &Version) -> Option<VersionArguments> {
    if parent.arguments.is_none() && child.arguments.is_none() {
        return None;
    }

    let mut game = parent
        .arguments
        .as_ref()
        .map(|args| args.game.clone())
        .unwrap_or_default();
    let mut jvm = parent
        .arguments
        .as_ref()
        .map(|args| args.jvm.clone())
        .unwrap_or_default();

    if let Some(child_args) = &child.arguments {
        game.extend(child_args.game.iter().cloned());
        jvm.extend(child_args.jvm.iter().cloned());
    }

    // A legacy parent may only expose `minecraftArguments`; convert it so the
    // merged version can always be launched through the modern path.
    if game.is_empty() {
        if let Some(legacy) = &parent.minecraft_arguments {
            game.extend(
                split_arguments(legacy)
                    .into_iter()
                    .map(crate::version::ArgumentValue::Simple),
            );
        }
    }
    if let Some(legacy) = &child.minecraft_arguments {
        game.extend(
            split_arguments(legacy)
                .into_iter()
                .map(crate::version::ArgumentValue::Simple),
        );
    }

    Some(VersionArguments { game, jvm })
}

fn merge_libraries(parent: &[VersionLibrary], child: &[VersionLibrary]) -> Vec<VersionLibrary> {
    if child.is_empty() {
        return parent.to_vec();
    }

    let overrides: HashSet<String> = child.iter().map(library_key).collect();
    let mut merged: Vec<VersionLibrary> = parent
        .iter()
        .filter(|library| !overrides.contains(&library_key(library)))
        .cloned()
        .collect();

    merged.extend(child.iter().cloned());
    merged
}

fn library_key(library: &VersionLibrary) -> String {
    let parts: Vec<&str> = library.name.split(':').collect();
    match parts.len() {
        0 => String::new(),
        1 | 2 => parts[0..parts.len()].join(":"),
        _ => format!(
            "{}:{}:{}",
            parts[0],
            parts[1],
            parts.get(3).copied().unwrap_or("")
        ),
    }
}

fn merge_legacy_arguments(parent: &str, child: &str) -> String {
    let mut tokens = split_arguments(parent);
    for token in split_arguments(child) {
        if !tokens.contains(&token) {
            tokens.push(token);
        }
    }
    tokens.join(" ")
}

fn split_arguments(value: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;

    for c in value.chars() {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => current.push(c),
            None if c == '"' || c == '\'' => quote = Some(c),
            None if c.is_whitespace() => {
                if !current.is_empty() {
                    tokens.push(std::mem::take(&mut current));
                }
            }
            None => current.push(c),
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    tokens
}

fn base_uses_legacy_natives(version: &str) -> bool {
    match version.strip_prefix("1.") {
        Some(rest) => rest
            .split(['.', '-'])
            .next()
            .and_then(|minor| minor.parse::<u32>().ok())
            .map(|minor| minor < 19)
            .unwrap_or(false),
        None => false,
    }
}

pub fn safe_version_id(id: &str) -> String {
    let mut safe = String::with_capacity(id.len());
    for c in id.chars() {
        if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '+') {
            safe.push(c);
        } else {
            safe.push('_');
        }
    }
    safe.trim_matches('.').to_string()
}

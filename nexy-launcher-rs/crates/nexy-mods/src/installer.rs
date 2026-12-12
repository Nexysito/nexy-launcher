//! Downloads and installs mod files into an instance.
//!
//! Every download is verified against the hashes published by the provider
//! before it is written to the `mods/` folder.

use nexy_core::error::{NexyError, Result};
use nexy_core::mod_::{DependencyType, ModVersionSummary};
use sha1::Sha1;
use sha2::{Digest, Sha256};
use std::collections::{HashSet, VecDeque};
use std::path::{Path, PathBuf};

use crate::modrinth::ModrinthClient;
use crate::{body_error, http_error};

/// Result of installing one mod file.
#[derive(Debug, Clone)]
pub struct InstalledMod {
    pub path: PathBuf,
    pub file_name: String,
    pub project_id: String,
    pub version_id: String,
}

/// Downloads and writes mod files.
#[derive(Debug, Clone)]
pub struct ModInstaller {
    http: reqwest::Client,
}

impl Default for ModInstaller {
    fn default() -> Self {
        Self::new()
    }
}

impl ModInstaller {
    pub fn new() -> Self {
        Self {
            http: reqwest::Client::builder()
                .user_agent("Nexysito/NexyLauncher/0.1.0")
                .build()
                .unwrap_or_default(),
        }
    }

    /// Downloads a version into `target_dir`, verifying its hash.
    pub async fn install(
        &self,
        version: &ModVersionSummary,
        target_dir: &Path,
    ) -> Result<InstalledMod> {
        if version.file_url.trim().is_empty() {
            return Err(NexyError::DownloadFailed(format!(
                "{} no tiene URL de descarga",
                version.file_name
            )));
        }

        let response = self
            .http
            .get(&version.file_url)
            .send()
            .await
            .map_err(|e| http_error("mod download", e))?;

        if !response.status().is_success() {
            return Err(NexyError::DownloadFailed(format!(
                "{} devolvió {}",
                version.file_name,
                response.status()
            )));
        }

        let bytes = response
            .bytes()
            .await
            .map_err(|e| body_error("mod download", e))?;

        self.verify(version, &bytes)?;

        std::fs::create_dir_all(target_dir)?;
        let file_name = sanitize_file_name(&version.file_name, &version.version_id);
        let path = target_dir.join(&file_name);
        std::fs::write(&path, &bytes)?;

        Ok(InstalledMod {
            path,
            file_name,
            project_id: version.version_id.clone(),
            version_id: version.version_id.clone(),
        })
    }

    /// Downloads a shader/resource pack version into its content directory, verifying hashes.
    pub async fn install_content(
        &self,
        version: &ModVersionSummary,
        target_dir: &Path,
    ) -> Result<InstalledMod> {
        if version.file_url.trim().is_empty() {
            return Err(NexyError::DownloadFailed(format!(
                "{} no tiene URL de descarga",
                version.file_name
            )));
        }

        let response = self
            .http
            .get(&version.file_url)
            .send()
            .await
            .map_err(|e| http_error("content pack download", e))?;
        if !response.status().is_success() {
            return Err(NexyError::DownloadFailed(format!(
                "{} devolvió {}",
                version.file_name,
                response.status()
            )));
        }
        let bytes = response
            .bytes()
            .await
            .map_err(|e| body_error("content pack download", e))?;
        self.verify(version, &bytes)?;

        std::fs::create_dir_all(target_dir)?;
        let file_name = sanitize_content_file_name(&version.file_name, &version.version_id);
        let path = target_dir.join(&file_name);
        std::fs::write(&path, &bytes)?;
        Ok(InstalledMod {
            path,
            file_name,
            project_id: version.version_id.clone(),
            version_id: version.version_id.clone(),
        })
    }

    /// Installs a mod and every required dependency Modrinth knows about.
    ///
    /// Dependencies already present in `visited` are skipped, and the walk is
    /// breadth-first so shared libraries are only downloaded once.
    pub async fn install_with_dependencies(
        &self,
        client: &ModrinthClient,
        root: ModVersionSummary,
        target_dir: &Path,
        game_version: &str,
        loader: &str,
    ) -> Result<Vec<InstalledMod>> {
        let mut queue: VecDeque<ModVersionSummary> = VecDeque::new();
        let mut visited: HashSet<String> = HashSet::new();
        let mut installed = Vec::new();

        queue.push_back(root);

        while let Some(version) = queue.pop_front() {
            if !visited.insert(version.version_id.clone()) {
                continue;
            }

            installed.push(self.install(&version, target_dir).await?);

            for dependency in &version.dependencies {
                if dependency.dependency_type != DependencyType::Required {
                    continue;
                }
                if dependency.project_id.is_empty() {
                    continue;
                }

                // A failure to resolve a dependency should not abort the whole
                // install: the main mod is already on disk.
                if let Ok(versions) = client
                    .versions(&dependency.project_id, Some(game_version), Some(loader))
                    .await
                {
                    if let Some(first) = versions.into_iter().next() {
                        if !visited.contains(&first.version_id) {
                            queue.push_back(first);
                        }
                    }
                }
            }
        }

        Ok(installed)
    }

    fn verify(&self, version: &ModVersionSummary, bytes: &[u8]) -> Result<()> {
        if let Some(expected) = &version.file_hashes.sha1 {
            let actual = hex::encode(Sha1::digest(bytes));
            if !actual.eq_ignore_ascii_case(expected) {
                return Err(NexyError::IntegrityCheckFailed(format!(
                    "SHA-1 no coincide para {}",
                    version.file_name
                )));
            }
        }

        if let Some(expected) = &version.file_hashes.sha256 {
            let actual = hex::encode(Sha256::digest(bytes));
            if !actual.eq_ignore_ascii_case(expected) {
                return Err(NexyError::IntegrityCheckFailed(format!(
                    "SHA-256 no coincide para {}",
                    version.file_name
                )));
            }
        }

        Ok(())
    }
}

/// Makes a downloaded archive name safe while preserving its original extension.
fn sanitize_content_file_name(name: &str, fallback: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    let trimmed = cleaned.trim().trim_matches('.').to_string();
    if trimmed.is_empty() {
        format!("{fallback}.zip")
    } else {
        trimmed
    }
}

/// Makes a file name safe for the filesystem, keeping the `.jar` extension.
fn sanitize_file_name(name: &str, fallback: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();

    let trimmed = cleaned.trim().trim_matches('.').to_string();
    if trimmed.is_empty() {
        format!("{fallback}.jar")
    } else if trimmed.to_ascii_lowercase().ends_with(".jar") {
        trimmed
    } else {
        format!("{trimmed}.jar")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_jar_extension() {
        assert_eq!(sanitize_file_name("sodium.jar", "x"), "sodium.jar");
        assert_eq!(sanitize_file_name("sodium", "x"), "sodium.jar");
        assert_eq!(sanitize_file_name("a/b:c", "x"), "a_b_c.jar");
        assert_eq!(sanitize_file_name("", "fallback"), "fallback.jar");
    }

    #[test]
    fn content_installs_preserve_archive_extension() {
        assert_eq!(sanitize_content_file_name("pack.zip", "x"), "pack.zip");
        assert_eq!(
            sanitize_content_file_name("pack.mcpack", "x"),
            "pack.mcpack"
        );
        assert_eq!(sanitize_content_file_name("../pack.zip", "x"), "_pack.zip");
        assert_eq!(sanitize_content_file_name("", "fallback"), "fallback.zip");
    }
}

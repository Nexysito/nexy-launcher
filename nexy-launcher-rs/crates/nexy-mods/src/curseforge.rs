//! CurseForge API client (`https://api.curseforge.com/v1`).
//!
//! CurseForge requires an API key. Users can create one at
//! <https://console.curseforge.com/> and paste it in Settings.

use chrono::{DateTime, Utc};
use nexy_core::error::{NexyError, Result};
use nexy_core::mod_::{
    DependencyType, ModDependency, ModFileHashes, ModLoader, ModSearchResult, ModSide,
    ModVersionSummary, ReleaseType,
};
use serde::Deserialize;

use crate::{body_error, http_error};

const BASE: &str = "https://api.curseforge.com/v1";
const MINECRAFT_GAME_ID: u32 = 432;
const MODS_CLASS_ID: u32 = 6;

/// Client for the CurseForge v1 API.
#[derive(Debug, Clone)]
pub struct CurseForgeClient {
    http: reqwest::Client,
    api_key: String,
    base: String,
}

impl CurseForgeClient {
    pub fn new(api_key: impl Into<String>) -> Self {
        Self {
            http: reqwest::Client::new(),
            api_key: api_key.into(),
            base: BASE.to_string(),
        }
    }

    pub fn with_base(api_key: impl Into<String>, base: impl Into<String>) -> Self {
        let mut client = Self::new(api_key);
        client.base = base.into();
        client
    }

    pub fn has_key(&self) -> bool {
        !self.api_key.trim().is_empty()
    }

    /// Searches mods by text, optionally filtered by version and loader.
    pub async fn search(
        &self,
        query: &str,
        game_version: Option<&str>,
        loader: Option<&str>,
        limit: usize,
        offset: usize,
    ) -> Result<Vec<ModSearchResult>> {
        self.require_key()?;

        let page_size = limit.clamp(1, 50);
        let mut request = self
            .http
            .get(format!("{}/mods/search", self.base))
            .header("x-api-key", &self.api_key)
            .query(&[
                ("gameId", MINECRAFT_GAME_ID.to_string()),
                ("classId", MODS_CLASS_ID.to_string()),
                ("searchFilter", query.to_string()),
                ("sortField", "2".to_string()),
                ("sortOrder", "desc".to_string()),
                ("index", offset.to_string()),
                ("pageSize", page_size.to_string()),
            ]);

        if let Some(version) = game_version {
            request = request.query(&[("gameVersion", version)]);
        }
        if let Some(loader) = loader {
            if let Some(id) = loader_id(loader) {
                request = request.query(&[("modLoaderType", id.to_string())]);
            }
        }

        let response = request
            .send()
            .await
            .map_err(|e| http_error("curseforge search", e))?;

        self.check_status(&response, "La búsqueda")?;

        let body: Envelope<Vec<CfMod>> = response
            .json()
            .await
            .map_err(|e| body_error("curseforge search", e))?;

        Ok(body.data.into_iter().map(CfMod::into_result).collect())
    }

    /// Lists the files of a mod, newest first.
    pub async fn files(
        &self,
        mod_id: u64,
        game_version: Option<&str>,
        loader: Option<&str>,
    ) -> Result<Vec<ModVersionSummary>> {
        self.require_key()?;

        let mut request = self
            .http
            .get(format!("{}/mods/{mod_id}/files", self.base))
            .header("x-api-key", &self.api_key)
            .query(&[("pageSize", "50".to_string())]);

        if let Some(version) = game_version {
            request = request.query(&[("gameVersion", version)]);
        }
        if let Some(loader) = loader {
            if let Some(id) = loader_id(loader) {
                request = request.query(&[("modLoaderType", id.to_string())]);
            }
        }

        let response = request
            .send()
            .await
            .map_err(|e| http_error("curseforge files", e))?;

        self.check_status(&response, "La lista de archivos")?;

        let body: Envelope<Vec<CfFile>> = response
            .json()
            .await
            .map_err(|e| body_error("curseforge files", e))?;

        Ok(body.data.into_iter().map(CfFile::into_summary).collect())
    }

    fn require_key(&self) -> Result<()> {
        if self.has_key() {
            Ok(())
        } else {
            Err(NexyError::CurseForgeApi(
                "Falta la API key de CurseForge. Añádela en Ajustes.".into(),
            ))
        }
    }

    fn check_status(&self, response: &reqwest::Response, action: &str) -> Result<()> {
        if response.status().is_success() {
            return Ok(());
        }
        let status = response.status();
        let message = if status == reqwest::StatusCode::FORBIDDEN {
            "CurseForge rechazó la API key".to_string()
        } else {
            format!("{action} devolvió {status}")
        };
        Err(NexyError::CurseForgeApi(message))
    }
}

#[derive(Debug, Deserialize)]
struct Envelope<T> {
    data: T,
}

#[derive(Debug, Deserialize)]
struct CfMod {
    id: u64,
    #[serde(default)]
    name: String,
    #[serde(default)]
    slug: String,
    #[serde(default)]
    summary: String,
    #[serde(default)]
    download_count: f64,
    #[serde(default)]
    thumbs_up_count: f64,
    #[serde(default)]
    logo: Option<CfLogo>,
    #[serde(default)]
    authors: Vec<CfAuthor>,
    #[serde(default)]
    categories: Vec<CfCategory>,
    #[serde(default)]
    links: CfLinks,
    #[serde(default)]
    latest_files: Vec<CfFile>,
}

impl CfMod {
    fn into_result(self) -> ModSearchResult {
        ModSearchResult {
            project_id: self.id.to_string(),
            name: self.name,
            summary: self.summary,
            author: self
                .authors
                .first()
                .map(|a| a.name.clone())
                .unwrap_or_default(),
            categories: self.categories.into_iter().map(|c| c.name).collect(),
            client_side: ModSide::Both,
            server_side: ModSide::Both,
            downloads: self.download_count as u64,
            follows: self.thumbs_up_count as u64,
            icon_url: self.logo.and_then(|logo| logo.thumbnail_url.or(logo.url)),
            versions: self
                .latest_files
                .into_iter()
                .map(CfFile::into_summary)
                .collect(),
        }
    }

    #[allow(dead_code)]
    fn website(&self) -> Option<String> {
        self.links.website_url.clone()
    }

    #[allow(dead_code)]
    fn slug(&self) -> &str {
        &self.slug
    }
}

#[derive(Debug, Default, Deserialize)]
struct CfLinks {
    #[serde(default, rename = "websiteUrl")]
    website_url: Option<String>,
}

#[derive(Debug, Deserialize)]
struct CfLogo {
    #[serde(default)]
    url: Option<String>,
    #[serde(default, rename = "thumbnailUrl")]
    thumbnail_url: Option<String>,
}

#[derive(Debug, Deserialize)]
struct CfAuthor {
    #[serde(default)]
    name: String,
}

#[derive(Debug, Deserialize)]
struct CfCategory {
    #[serde(default)]
    name: String,
}

#[derive(Debug, Deserialize)]
struct CfFile {
    #[serde(default)]
    id: u64,
    #[serde(default)]
    mod_id: u64,
    #[serde(default)]
    display_name: String,
    #[serde(default)]
    file_name: String,
    #[serde(default, rename = "releaseType")]
    release_type: u8,
    #[serde(default, rename = "fileDate")]
    file_date: Option<String>,
    #[serde(default, rename = "fileLength")]
    file_length: u64,
    #[serde(default, rename = "downloadUrl")]
    download_url: Option<String>,
    #[serde(default, rename = "gameVersions")]
    game_versions: Vec<String>,
    #[serde(default)]
    hashes: Vec<CfHash>,
    #[serde(default)]
    dependencies: Vec<CfDependency>,
}

impl CfFile {
    fn into_summary(self) -> ModVersionSummary {
        let sha1 = self
            .hashes
            .iter()
            .find(|h| h.algo == 1)
            .map(|h| h.value.clone());
        let sha256 = None;

        let file_url = self
            .download_url
            .unwrap_or_else(|| cdn_url(self.id, &self.file_name));

        let released_at = self
            .file_date
            .as_deref()
            .and_then(|value| DateTime::parse_from_rfc3339(value).ok())
            .map(|value| value.with_timezone(&Utc))
            .unwrap_or_else(Utc::now);

        ModVersionSummary {
            version_id: self.id.to_string(),
            version_number: if self.display_name.is_empty() {
                self.file_name.clone()
            } else {
                self.display_name
            },
            loaders: Vec::new(),
            game_versions: self.game_versions,
            file_name: self.file_name,
            file_size: self.file_length,
            file_url,
            file_hashes: ModFileHashes {
                sha1,
                sha256,
                sha512: None,
            },
            release_type: match self.release_type {
                2 => ReleaseType::Beta,
                3 => ReleaseType::Alpha,
                _ => ReleaseType::Release,
            },
            released_at,
            dependencies: self
                .dependencies
                .into_iter()
                .map(CfDependency::into_dependency)
                .collect(),
        }
    }

    #[allow(dead_code)]
    fn mod_id(&self) -> u64 {
        self.mod_id
    }
}

#[derive(Debug, Deserialize)]
struct CfHash {
    #[serde(default)]
    value: String,
    #[serde(default)]
    algo: u8,
}

#[derive(Debug, Deserialize)]
struct CfDependency {
    #[serde(default, rename = "modId")]
    mod_id: u64,
    #[serde(default, rename = "relationType")]
    relation_type: u8,
}

impl CfDependency {
    fn into_dependency(self) -> ModDependency {
        let dependency_type = match self.relation_type {
            1 => DependencyType::Embedded,
            2 => DependencyType::Optional,
            3 => DependencyType::Required,
            5 => DependencyType::Incompatible,
            _ => DependencyType::Optional,
        };
        ModDependency {
            project_id: self.mod_id.to_string(),
            version_id: None,
            dependency_type,
            version_range: None,
        }
    }
}

/// Builds the Forge CDN URL for a file whose `downloadUrl` is missing.
fn cdn_url(file_id: u64, file_name: &str) -> String {
    format!(
        "https://edge.forgecdn.net/files/{}/{:03}/{}",
        file_id / 1000,
        file_id % 1000,
        file_name
    )
}

/// Maps a loader name to CurseForge's `modLoaderType` id.
pub(crate) fn loader_id(loader: &str) -> Option<u32> {
    match loader.to_ascii_lowercase().as_str() {
        "forge" => Some(1),
        "fabric" => Some(4),
        "quilt" => Some(5),
        "neoforge" => Some(6),
        _ => None,
    }
}

/// Keeps the module's public surface stable even when callers pass loaders.
#[allow(dead_code)]
fn _loader_name(loader: &ModLoader) -> &str {
    loader.as_str()
}

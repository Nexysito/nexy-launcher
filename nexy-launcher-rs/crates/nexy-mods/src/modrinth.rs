//! Modrinth API client (`https://api.modrinth.com/v2`).
//!
//! Modrinth requires a descriptive `User-Agent` on every request; requests
//! without one may be throttled or rejected.

use chrono::{DateTime, Utc};
use nexy_core::error::{NexyError, Result};
use nexy_core::mod_::{
    DependencyType, ModDependency, ModFileHashes, ModLoader, ModSearchResult, ModSide,
    ModVersionSummary, ReleaseType,
};
use serde::Deserialize;
use std::collections::HashMap;

use crate::{body_error, http_error};

const BASE: &str = "https://api.modrinth.com/v2";
const USER_AGENT: &str = "Nexysito/NexyLauncher/0.1.0 (contact: github.com/Nexysito)";

/// Modrinth project categories supported by the launcher search/install UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ModrinthProjectType {
    #[default]
    Mod,
    Modpack,
    ResourcePack,
    Shader,
}

impl ModrinthProjectType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Mod => "mod",
            Self::Modpack => "modpack",
            Self::ResourcePack => "resourcepack",
            Self::Shader => "shader",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ModrinthSort {
    #[default]
    Relevance,
    Downloads,
    Newest,
    Updated,
}

impl ModrinthSort {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Relevance => "relevance",
            Self::Downloads => "downloads",
            Self::Newest => "newest",
            Self::Updated => "updated",
        }
    }
}

/// Client for the Modrinth v2 API.
#[derive(Debug, Clone)]
pub struct ModrinthClient {
    http: reqwest::Client,
    base: String,
}

impl Default for ModrinthClient {
    fn default() -> Self {
        Self::new()
    }
}

impl ModrinthClient {
    pub fn new() -> Self {
        Self {
            http: reqwest::Client::builder()
                .user_agent(USER_AGENT)
                .build()
                .unwrap_or_default(),
            base: BASE.to_string(),
        }
    }

    pub fn with_base(base: impl Into<String>) -> Self {
        let mut client = Self::new();
        client.base = base.into();
        client
    }

    /// Searches mods, optionally filtered by game version and loader.
    pub async fn search(
        &self,
        query: &str,
        game_version: Option<&str>,
        loader: Option<&str>,
        limit: usize,
        offset: usize,
    ) -> Result<Vec<ModSearchResult>> {
        self.search_by_type(
            query,
            game_version,
            loader,
            ModrinthProjectType::Mod,
            limit,
            offset,
        )
        .await
    }

    /// Searches a Modrinth project type, optionally filtered by game version and loader.
    pub async fn search_by_type(
        &self,
        query: &str,
        game_version: Option<&str>,
        loader: Option<&str>,
        project_type: ModrinthProjectType,
        limit: usize,
        offset: usize,
    ) -> Result<Vec<ModSearchResult>> {
        self.search_filtered(
            query,
            game_version,
            loader,
            project_type,
            &[],
            ModrinthSort::Relevance,
            limit,
            offset,
        )
        .await
    }

    /// Searches and filters any Modrinth project category.
    pub async fn search_filtered(
        &self,
        query: &str,
        game_version: Option<&str>,
        loader: Option<&str>,
        project_type: ModrinthProjectType,
        categories: &[String],
        sort: ModrinthSort,
        limit: usize,
        offset: usize,
    ) -> Result<Vec<ModSearchResult>> {
        let mut facets = vec![vec![format!("project_type:{}", project_type.as_str())]];
        if let Some(version) = game_version {
            facets.push(vec![format!("versions:{version}")]);
        }
        // Loader categories apply to mods. Shader/resource-pack compatibility is
        // expressed by Modrinth's project/version metadata, not Minecraft mod loaders.
        if project_type == ModrinthProjectType::Mod {
            if let Some(loader) = loader.filter(|loader| !loader.is_empty()) {
                facets.push(vec![format!("categories:{loader}")]);
            }
        }
        if !categories.is_empty() {
            facets.push(
                categories
                    .iter()
                    .map(|category| format!("categories:{category}"))
                    .collect(),
            );
        }
        let facets = serde_json::to_string(&facets)
            .map_err(|error| NexyError::ModrinthApi(error.to_string()))?;

        let response = self
            .http
            .get(format!("{}/search", self.base))
            .query(&[
                ("query", query.to_string()),
                ("facets", facets),
                ("limit", limit.clamp(1, 100).to_string()),
                ("offset", offset.to_string()),
                ("index", sort.as_str().to_string()),
            ])
            .send()
            .await
            .map_err(|e| http_error("modrinth search", e))?;

        if !response.status().is_success() {
            return Err(NexyError::ModrinthApi(format!(
                "La búsqueda devolvió {}",
                response.status()
            )));
        }

        let body: SearchResponse = response
            .json()
            .await
            .map_err(|e| body_error("modrinth search", e))?;

        Ok(body.hits.into_iter().map(SearchHit::into_result).collect())
    }

    /// Lists the versions of a project, newest first.
    pub async fn versions(
        &self,
        project_id: &str,
        game_version: Option<&str>,
        loader: Option<&str>,
    ) -> Result<Vec<ModVersionSummary>> {
        let mut request = self
            .http
            .get(format!("{}/project/{project_id}/version", self.base));

        if let Some(version) = game_version {
            request = request.query(&[("game_versions", format!(r#"["{version}"]"#))]);
        }
        if let Some(loader) = loader {
            request = request.query(&[("loaders", format!(r#"["{loader}"]"#))]);
        }

        let response = request
            .send()
            .await
            .map_err(|e| http_error("modrinth versions", e))?;

        if !response.status().is_success() {
            return Err(NexyError::ModrinthApi(format!(
                "Las versiones devolvieron {}",
                response.status()
            )));
        }

        let body: Vec<VersionResponse> = response
            .json()
            .await
            .map_err(|e| body_error("modrinth versions", e))?;

        Ok(body
            .into_iter()
            .map(VersionResponse::into_summary)
            .collect())
    }

    /// Fetches a single version by id.
    pub async fn version(&self, version_id: &str) -> Result<ModVersionSummary> {
        let response = self
            .http
            .get(format!("{}/version/{version_id}", self.base))
            .send()
            .await
            .map_err(|e| http_error("modrinth version", e))?;

        if !response.status().is_success() {
            return Err(NexyError::ModNotFound(version_id.to_string()));
        }

        let body: VersionResponse = response
            .json()
            .await
            .map_err(|e| body_error("modrinth version", e))?;

        Ok(body.into_summary())
    }

    /// Returns the full description of a project as Markdown.
    pub async fn project_body(&self, project_id: &str) -> Result<String> {
        let response = self
            .http
            .get(format!("{}/project/{project_id}", self.base))
            .send()
            .await
            .map_err(|e| http_error("modrinth project", e))?;

        if !response.status().is_success() {
            return Err(NexyError::ModNotFound(project_id.to_string()));
        }

        let body: ProjectResponse = response
            .json()
            .await
            .map_err(|e| body_error("modrinth project", e))?;

        Ok(body.body.unwrap_or_default())
    }
}

#[derive(Debug, Deserialize)]
struct SearchResponse {
    #[serde(default)]
    hits: Vec<SearchHit>,
}

#[derive(Debug, Deserialize)]
struct SearchHit {
    project_id: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    author: String,
    #[serde(default)]
    categories: Vec<String>,
    #[serde(default)]
    client_side: String,
    #[serde(default)]
    server_side: String,
    #[serde(default)]
    downloads: u64,
    #[serde(default)]
    follows: u64,
    #[serde(default)]
    icon_url: Option<String>,
}

impl SearchHit {
    fn into_result(self) -> ModSearchResult {
        ModSearchResult {
            project_id: self.project_id,
            name: self.title,
            summary: self.description,
            author: self.author,
            categories: self.categories,
            client_side: parse_side(&self.client_side),
            server_side: parse_side(&self.server_side),
            downloads: self.downloads,
            follows: self.follows,
            icon_url: self.icon_url,
            versions: Vec::new(),
        }
    }
}

#[derive(Debug, Deserialize)]
struct ProjectResponse {
    #[serde(default)]
    body: Option<String>,
}

#[derive(Debug, Deserialize)]
struct VersionResponse {
    id: String,
    #[serde(default)]
    #[allow(dead_code)]
    project_id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    version_number: String,
    #[serde(default)]
    loaders: Vec<String>,
    #[serde(default)]
    game_versions: Vec<String>,
    #[serde(default)]
    version_type: String,
    #[serde(default)]
    date_published: Option<String>,
    #[serde(default)]
    files: Vec<VersionFile>,
    #[serde(default)]
    dependencies: Vec<VersionDependency>,
}

impl VersionResponse {
    fn into_summary(self) -> ModVersionSummary {
        let primary = self
            .files
            .iter()
            .find(|f| f.primary)
            .or_else(|| self.files.first());

        let (file_name, file_size, file_url, file_hashes) = match primary {
            Some(file) => (
                file.filename.clone(),
                file.size,
                file.url.clone(),
                ModFileHashes {
                    sha1: file.hashes.get("sha1").cloned(),
                    sha256: file.hashes.get("sha256").cloned(),
                    sha512: file.hashes.get("sha512").cloned(),
                },
            ),
            None => (
                format!("{}.jar", self.version_number),
                0,
                String::new(),
                ModFileHashes {
                    sha1: None,
                    sha256: None,
                    sha512: None,
                },
            ),
        };

        let released_at = self
            .date_published
            .as_deref()
            .and_then(|value| DateTime::parse_from_rfc3339(value).ok())
            .map(|value| value.with_timezone(&Utc))
            .unwrap_or_else(Utc::now);

        ModVersionSummary {
            version_id: self.id,
            version_number: if self.name.is_empty() {
                self.version_number
            } else {
                self.name
            },
            loaders: self.loaders.iter().map(|l| parse_loader(l)).collect(),
            game_versions: self.game_versions,
            file_name,
            file_size,
            file_url,
            file_hashes,
            release_type: parse_release(&self.version_type),
            released_at,
            dependencies: self
                .dependencies
                .into_iter()
                .map(VersionDependency::into_dependency)
                .collect(),
        }
    }
}

#[derive(Debug, Deserialize)]
struct VersionFile {
    #[serde(default)]
    hashes: HashMap<String, String>,
    #[serde(default)]
    url: String,
    #[serde(default)]
    filename: String,
    #[serde(default)]
    primary: bool,
    #[serde(default)]
    size: u64,
}

#[derive(Debug, Deserialize)]
struct VersionDependency {
    #[serde(default)]
    project_id: Option<String>,
    #[serde(default)]
    version_id: Option<String>,
    #[serde(default)]
    dependency_type: String,
}

impl VersionDependency {
    fn into_dependency(self) -> ModDependency {
        let dependency_type = match self.dependency_type.as_str() {
            "required" => DependencyType::Required,
            "optional" => DependencyType::Optional,
            "embedded" => DependencyType::Embedded,
            "incompatible" => DependencyType::Incompatible,
            _ => DependencyType::Optional,
        };
        ModDependency {
            project_id: self.project_id.unwrap_or_default(),
            version_id: self.version_id,
            dependency_type,
            version_range: None,
        }
    }
}

pub(crate) fn parse_side(value: &str) -> ModSide {
    match value {
        "client" | "required" => ModSide::Client,
        "server" => ModSide::Server,
        _ => ModSide::Both,
    }
}

pub(crate) fn parse_loader(value: &str) -> ModLoader {
    match value.to_ascii_lowercase().as_str() {
        "fabric" => ModLoader::Fabric,
        "forge" => ModLoader::Forge,
        "neoforge" => ModLoader::NeoForge,
        "quilt" => ModLoader::Quilt,
        other => ModLoader::Other(other.to_string()),
    }
}

fn parse_release(value: &str) -> ReleaseType {
    match value.to_ascii_lowercase().as_str() {
        "beta" => ReleaseType::Beta,
        "alpha" => ReleaseType::Alpha,
        _ => ReleaseType::Release,
    }
}

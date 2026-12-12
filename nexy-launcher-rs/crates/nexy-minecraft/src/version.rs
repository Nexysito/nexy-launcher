//! Minecraft version manifest and `version.json` parsing.
//!
//! The structures mirror the official metadata closely enough to deserialize
//! every version from the manifest, including the conditional argument format
//! introduced in 1.13.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use nexy_core::error::{NexyError, Result};

const USER_AGENT: &str = "Nexysito/NexyLauncher/0.1.0";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionManifest {
    pub latest: VersionManifestLatest,
    pub versions: Vec<VersionManifestEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionManifestLatest {
    pub release: String,
    pub snapshot: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionManifestEntry {
    pub id: String,
    #[serde(rename = "type")]
    pub version_type: VersionType,
    pub url: String,
    pub time: String,
    #[serde(rename = "releaseTime")]
    pub release_time: String,
    #[serde(rename = "sha1", default)]
    pub sha1: Option<String>,
    #[serde(rename = "complianceLevel", default)]
    pub compliance_level: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VersionType {
    #[serde(rename = "release")]
    Release,
    #[serde(rename = "snapshot")]
    Snapshot,
    #[serde(rename = "old_beta")]
    OldBeta,
    #[serde(rename = "old_alpha")]
    OldAlpha,
}

impl VersionType {
    pub fn as_str(&self) -> &'static str {
        match self {
            VersionType::Release => "release",
            VersionType::Snapshot => "snapshot",
            VersionType::OldBeta => "old_beta",
            VersionType::OldAlpha => "old_alpha",
        }
    }
}

impl VersionManifest {
    pub async fn fetch() -> Result<Self> {
        const MANIFEST_URL: &str =
            "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";
        fetch_json(MANIFEST_URL, "manifiesto de versiones").await
    }

    pub fn find_version(&self, id: &str) -> Option<&VersionManifestEntry> {
        self.versions.iter().find(|v| v.id == id)
    }

    pub fn latest_release(&self) -> Option<&VersionManifestEntry> {
        self.versions.iter().find(|v| v.id == self.latest.release)
    }

    pub fn latest_snapshot(&self) -> Option<&VersionManifestEntry> {
        self.versions.iter().find(|v| v.id == self.latest.snapshot)
    }

    pub fn filter_by_type(&self, version_type: VersionType) -> Vec<&VersionManifestEntry> {
        self.versions
            .iter()
            .filter(|v| v.version_type == version_type)
            .collect()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Version {
    pub id: String,
    #[serde(rename = "type")]
    pub version_type: VersionType,
    #[serde(default, rename = "inheritsFrom")]
    pub inherits_from: Option<String>,
    #[serde(default, rename = "mainClass")]
    pub main_class: String,
    #[serde(default)]
    pub arguments: Option<VersionArguments>,
    #[serde(default, rename = "minecraftArguments")]
    pub minecraft_arguments: Option<String>,
    #[serde(default)]
    pub libraries: Vec<VersionLibrary>,
    #[serde(default)]
    pub logging: Option<VersionLogging>,
    #[serde(default, rename = "assetIndex")]
    pub asset_index: Option<AssetIndexRef>,
    #[serde(default)]
    pub assets: Option<String>,
    #[serde(default)]
    pub downloads: VersionDownloads,
    #[serde(default, rename = "javaVersion")]
    pub java_version: Option<JavaVersionRequirement>,
    #[serde(default, rename = "releaseTime")]
    pub release_time: String,
    #[serde(default)]
    pub time: String,
    #[serde(default, rename = "minimumLauncherVersion")]
    pub minimum_launcher_version: u32,
    #[serde(default, rename = "complianceLevel")]
    pub compliance_level: Option<u32>,
    /// Base version whose client jar should be used (loaders set this).
    #[serde(default)]
    pub jar: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VersionArguments {
    #[serde(default)]
    pub game: Vec<ArgumentValue>,
    #[serde(default)]
    pub jvm: Vec<ArgumentValue>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ArgumentValue {
    Simple(String),
    Conditional(ConditionalArgument),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConditionalArgument {
    #[serde(default)]
    pub rules: Vec<Rule>,
    pub value: ArgumentValues,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ArgumentValues {
    Single(String),
    Multiple(Vec<String>),
}

impl ArgumentValues {
    pub fn iter(&self) -> std::slice::Iter<'_, String> {
        match self {
            ArgumentValues::Single(value) => std::slice::from_ref(value).iter(),
            ArgumentValues::Multiple(values) => values.iter(),
        }
    }
}

/// A rule controlling whether a library or argument applies on this machine.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Rule {
    pub action: RuleAction,
    #[serde(default)]
    pub os: Option<OsCondition>,
    #[serde(default)]
    pub features: Option<HashMap<String, bool>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OsCondition {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub arch: Option<String>,
    #[serde(default)]
    pub version: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RuleAction {
    Allow,
    Disallow,
}

impl Rule {
    /// Returns whether this individual rule matches the current platform.
    pub fn applies(&self, features: &HashMap<String, bool>) -> bool {
        if let Some(os) = &self.os {
            if let Some(name) = &os.name {
                let target = match name.as_str() {
                    "windows" => "windows",
                    "osx" | "macos" => "macos",
                    "linux" => "linux",
                    _ => return false,
                };
                if std::env::consts::OS != target {
                    return false;
                }
            }

            if let Some(arch) = &os.arch {
                let target = match arch.as_str() {
                    "x86" => "x86",
                    "x64" | "x86_64" | "amd64" => "x86_64",
                    "arm64" | "aarch64" => "aarch64",
                    _ => return false,
                };
                if std::env::consts::ARCH != target {
                    return false;
                }
            }

            // `os.version` uses a regex against the kernel version; it is rare
            // and not worth evaluating for the supported platforms.
        }

        if let Some(required) = &self.features {
            for (key, expected) in required {
                let actual = features.get(key).copied().unwrap_or(false);
                if actual != *expected {
                    return false;
                }
            }
        }

        true
    }
}

/// Evaluates a Mojang rule list: rules are applied in order and the last
/// matching rule wins. An empty list means "allowed".
pub fn rules_allow(rules: &[Rule], features: &HashMap<String, bool>) -> bool {
    if rules.is_empty() {
        return true;
    }

    let mut allowed = false;
    for rule in rules {
        if rule.applies(features) {
            allowed = matches!(rule.action, RuleAction::Allow);
        }
    }
    allowed
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionLibrary {
    pub name: String,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub downloads: Option<LibraryDownloads>,
    #[serde(default)]
    pub natives: Option<HashMap<String, String>>,
    #[serde(default)]
    pub rules: Vec<Rule>,
    #[serde(default)]
    pub extract: Option<LibraryExtract>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LibraryDownloads {
    #[serde(default)]
    pub artifact: Option<ArtifactInfo>,
    #[serde(default)]
    pub classifiers: Option<HashMap<String, ArtifactInfo>>,
    #[serde(default)]
    pub natives: Option<HashMap<String, ArtifactInfo>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArtifactInfo {
    #[serde(default)]
    pub path: Option<String>,
    pub url: String,
    #[serde(default)]
    pub sha1: String,
    #[serde(default)]
    pub size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryExtract {
    #[serde(default)]
    pub exclude: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VersionDownloads {
    #[serde(default)]
    pub client: Option<ArtifactInfo>,
    #[serde(default)]
    #[serde(rename = "client_mappings")]
    pub client_mappings: Option<ArtifactInfo>,
    #[serde(default)]
    pub server: Option<ArtifactInfo>,
    #[serde(default)]
    #[serde(rename = "server_mappings")]
    pub server_mappings: Option<ArtifactInfo>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AssetIndexRef {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub sha1: String,
    #[serde(default)]
    pub size: u64,
    #[serde(default, rename = "totalSize")]
    pub total_size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionLogging {
    pub client: LoggingConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoggingConfig {
    pub argument: String,
    #[serde(default)]
    pub file: LoggingFile,
    #[serde(rename = "type")]
    pub log_type: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LoggingFile {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub sha1: String,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub url: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct JavaVersionRequirement {
    #[serde(default, rename = "majorVersion")]
    pub major_version: u32,
    #[serde(default)]
    pub component: String,
}

impl Version {
    pub async fn fetch(url: &str) -> Result<Self> {
        fetch_json(url, "version.json").await
    }

    /// Libraries that apply to this machine, in metadata order.
    pub fn resolve_libraries(&self, features: &HashMap<String, bool>) -> Vec<&VersionLibrary> {
        self.libraries
            .iter()
            .filter(|library| rules_allow(&library.rules, features))
            .collect()
    }

    /// Whether this version still needs native jars extracted (pre-1.19).
    pub fn uses_legacy_natives(&self) -> bool {
        match self.id.strip_prefix("1.") {
            Some(rest) => rest
                .split(['.', '-'])
                .next()
                .and_then(|minor| minor.parse::<u32>().ok())
                .map(|minor| minor < 19)
                .unwrap_or(false),
            None => false,
        }
    }
}

async fn fetch_json<T: for<'de> Deserialize<'de>>(url: &str, context: &str) -> Result<T> {
    let client = reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .build()
        .unwrap_or_default();

    let response = client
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
        .json()
        .await
        .map_err(|e| NexyError::Other(format!("{context}: JSON inválido ({e})")))
}

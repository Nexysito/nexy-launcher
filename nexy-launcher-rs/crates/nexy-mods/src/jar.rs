//! Reads mod metadata straight out of `.jar` files.
//!
//! Supports the three formats used in practice:
//! * `fabric.mod.json` (Fabric)
//! * `quilt.mod.json` (Quilt)
//! * `META-INF/mods.toml` (Forge / NeoForge)

use nexy_core::mod_::{DependencyType, ModDependency, ModLoader, ModMetadata, ModSide};
use serde_json::Value as Json;
use std::io::Read;
use std::path::Path;

/// Metadata extracted from a jar, plus the embedded icon when present.
#[derive(Debug, Clone)]
pub struct JarMetadata {
    pub metadata: ModMetadata,
    pub icon: Option<Vec<u8>>,
}

/// Reads metadata from a mod jar, returning `None` when the file is not a
/// recognisable mod.
pub fn read_mod_metadata(path: &Path) -> Option<JarMetadata> {
    let file = std::fs::File::open(path).ok()?;
    let mut archive = zip::ZipArchive::new(file).ok()?;

    let icon = read_entry(&mut archive, "icon.png")
        .or_else(|| read_entry(&mut archive, "assets/icon.png"))
        .or_else(|| read_entry(&mut archive, "logo.png"));

    if let Some(text) = read_text(&mut archive, "fabric.mod.json") {
        if let Some(metadata) = parse_fabric(&text, ModLoader::Fabric) {
            return Some(JarMetadata { metadata, icon });
        }
    }

    if let Some(text) = read_text(&mut archive, "quilt.mod.json") {
        if let Some(metadata) = parse_fabric(&text, ModLoader::Quilt) {
            return Some(JarMetadata { metadata, icon });
        }
    }

    if let Some(text) = read_text(&mut archive, "META-INF/mods.toml") {
        let loader = if text.to_ascii_lowercase().contains("neoforge") {
            ModLoader::NeoForge
        } else {
            ModLoader::Forge
        };
        if let Some(metadata) = parse_forge(&text, loader) {
            return Some(JarMetadata { metadata, icon });
        }
    }

    None
}

fn read_entry(archive: &mut zip::ZipArchive<std::fs::File>, name: &str) -> Option<Vec<u8>> {
    let mut entry = archive.by_name(name).ok()?;
    let mut buffer = Vec::new();
    entry.read_to_end(&mut buffer).ok()?;
    Some(buffer)
}

fn read_text(archive: &mut zip::ZipArchive<std::fs::File>, name: &str) -> Option<String> {
    let bytes = read_entry(archive, name)?;
    String::from_utf8(bytes).ok()
}

fn parse_fabric(text: &str, loader: ModLoader) -> Option<ModMetadata> {
    let json: Json = serde_json::from_str(text).ok()?;

    let id = json.get("id")?.as_str()?.to_string();
    let name = json
        .get("name")
        .and_then(Json::as_str)
        .unwrap_or(&id)
        .to_string();
    let version = json
        .get("version")
        .and_then(Json::as_str)
        .unwrap_or("desconocida")
        .to_string();

    let authors = json
        .get("authors")
        .and_then(Json::as_array)
        .map(|list| {
            list.iter()
                .filter_map(|author| match author {
                    Json::String(name) => Some(name.clone()),
                    Json::Object(map) => map.get("name").and_then(Json::as_str).map(str::to_string),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default();

    let description = json
        .get("description")
        .and_then(Json::as_str)
        .map(str::to_string);
    let license = json
        .get("license")
        .and_then(Json::as_str)
        .map(str::to_string);

    let environment = json
        .get("environment")
        .and_then(Json::as_str)
        .unwrap_or("*");
    let (client_side, server_side) = match environment {
        "client" => (ModSide::Client, ModSide::Server),
        "server" => (ModSide::Server, ModSide::Client),
        _ => (ModSide::Both, ModSide::Both),
    };

    let dependencies = json
        .get("depends")
        .and_then(Json::as_object)
        .map(|map| {
            map.iter()
                .filter(|(key, _)| key.as_str() != "minecraft" && key.as_str() != "fabricloader")
                .map(|(key, value)| ModDependency {
                    project_id: key.clone(),
                    version_id: None,
                    dependency_type: DependencyType::Required,
                    version_range: value.as_str().map(str::to_string),
                })
                .collect()
        })
        .unwrap_or_default();

    Some(ModMetadata {
        id,
        name,
        version,
        loader,
        dependencies,
        description,
        authors,
        license,
        client_side,
        server_side,
        project_url: None,
        icon_url: None,
    })
}

fn parse_forge(text: &str, loader: ModLoader) -> Option<ModMetadata> {
    let value: toml::Value = toml::from_str(text).ok()?;

    let mods = value.get("mods")?.as_array()?;
    let first = mods.first()?.as_table()?;

    let id = first.get("modId")?.as_str()?.to_string();
    let name = first
        .get("displayName")
        .and_then(toml::Value::as_str)
        .unwrap_or(&id)
        .to_string();
    let version = first
        .get("version")
        .and_then(toml::Value::as_str)
        .unwrap_or("desconocida")
        .to_string();
    let description = first
        .get("description")
        .and_then(toml::Value::as_str)
        .map(str::to_string);
    let authors = first
        .get("authors")
        .and_then(toml::Value::as_str)
        .map(|raw| {
            raw.split(',')
                .map(|name| name.trim().to_string())
                .filter(|name| !name.is_empty())
                .collect()
        })
        .unwrap_or_default();
    let license = value
        .get("license")
        .and_then(toml::Value::as_str)
        .map(str::to_string);

    Some(ModMetadata {
        id,
        name,
        version,
        loader,
        dependencies: Vec::new(),
        description,
        authors,
        license,
        client_side: ModSide::Both,
        server_side: ModSide::Both,
        project_url: None,
        icon_url: None,
    })
}

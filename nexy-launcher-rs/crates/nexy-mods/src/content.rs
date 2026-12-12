//! Shader and resource-pack inventory and activation for Minecraft instances.

use nexy_core::instance::Instance;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContentPackType {
    Shader,
    ResourcePack,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledContentPack {
    pub file: String,
    pub size: u64,
    pub enabled: bool,
    pub is_directory: bool,
}

#[derive(Debug, Clone)]
pub struct ContentPackManager {
    directory: PathBuf,
    options_file: PathBuf,
    kind: ContentPackType,
}

impl ContentPackManager {
    pub fn for_instance(instance: &Instance, kind: ContentPackType) -> Self {
        let directory = match kind {
            ContentPackType::Shader => instance.shader_packs_dir(),
            ContentPackType::ResourcePack => instance.resource_packs_dir(),
        };
        Self {
            directory,
            options_file: instance.game_root.join("options.txt"),
            kind,
        }
    }

    pub fn scan(&self) -> io::Result<Vec<InstalledContentPack>> {
        if !self.directory.is_dir() {
            return Ok(Vec::new());
        }

        let mut packs = Vec::new();
        for entry in std::fs::read_dir(&self.directory)? {
            let entry = entry?;
            let path = entry.path();
            let file = entry.file_name().to_string_lossy().to_string();
            if file.starts_with('.')
                || file.ends_with(".disabled")
                || !(path.is_file() || path.is_dir())
            {
                continue;
            }
            let is_directory = path.is_dir();
            let size = if is_directory {
                0
            } else {
                entry.metadata().map(|metadata| metadata.len()).unwrap_or(0)
            };
            packs.push(InstalledContentPack {
                enabled: self.is_enabled(&file)?,
                file,
                size,
                is_directory,
            });
        }
        packs.sort_by(|a, b| a.file.to_lowercase().cmp(&b.file.to_lowercase()));
        Ok(packs)
    }

    pub fn set_enabled(&self, file: &str, enabled: bool) -> io::Result<()> {
        let path = self.pack_path(file)?;
        if !path.exists() {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "El paquete ya no existe",
            ));
        }

        match self.kind {
            ContentPackType::ResourcePack => {
                let mut packs = self.resource_packs()?;
                let identifier = resource_pack_identifier(file);
                packs.retain(|entry| entry != &identifier);
                if enabled {
                    packs.push(identifier);
                }
                self.write_option("resourcePacks", &serde_json::to_string(&packs)?)
            }
            ContentPackType::Shader => {
                let current = self.option_value("shaderPack")?;
                let next = if enabled {
                    file.to_string()
                } else if current.as_deref() == Some(file) {
                    String::new()
                } else {
                    return Ok(());
                };
                self.write_option("shaderPack", &next)
            }
        }
    }

    pub fn delete(&self, file: &str) -> io::Result<()> {
        let path = self.pack_path(file)?;
        if !path.exists() {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "El paquete ya no existe",
            ));
        }

        match self.kind {
            ContentPackType::ResourcePack => {
                let mut packs = self.resource_packs()?;
                let identifier = resource_pack_identifier(file);
                packs.retain(|entry| entry != &identifier);
                self.write_option("resourcePacks", &serde_json::to_string(&packs)?)?;
            }
            ContentPackType::Shader => {
                if self.option_value("shaderPack")?.as_deref() == Some(file) {
                    self.write_option("shaderPack", "")?;
                }
            }
        }

        if path.is_dir() {
            std::fs::remove_dir_all(path)
        } else {
            std::fs::remove_file(path)
        }
    }

    fn is_enabled(&self, file: &str) -> io::Result<bool> {
        match self.kind {
            ContentPackType::ResourcePack => Ok(self
                .resource_packs()?
                .iter()
                .any(|entry| entry == &resource_pack_identifier(file))),
            ContentPackType::Shader => {
                Ok(self.option_value("shaderPack")?.as_deref() == Some(file))
            }
        }
    }

    fn resource_packs(&self) -> io::Result<Vec<String>> {
        let Some(value) = self.option_value("resourcePacks")? else {
            return Ok(vec!["vanilla".to_string()]);
        };
        serde_json::from_str(&value)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
    }

    fn option_value(&self, key: &str) -> io::Result<Option<String>> {
        let content = match std::fs::read_to_string(&self.options_file) {
            Ok(content) => content,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        };
        let prefix = format!("{key}:");
        Ok(content.lines().find_map(|line| {
            line.strip_prefix(&prefix)
                .map(|value| value.trim().to_string())
        }))
    }

    fn write_option(&self, key: &str, value: &str) -> io::Result<()> {
        if let Some(parent) = self.options_file.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let content = match std::fs::read_to_string(&self.options_file) {
            Ok(content) => content,
            Err(error) if error.kind() == io::ErrorKind::NotFound => String::new(),
            Err(error) => return Err(error),
        };
        let prefix = format!("{key}:");
        let mut lines = Vec::new();
        let mut replaced = false;
        for line in content.lines() {
            if line.starts_with(&prefix) {
                if !replaced {
                    lines.push(format!("{key}:{value}"));
                    replaced = true;
                }
            } else {
                lines.push(line.to_string());
            }
        }
        if !replaced {
            lines.push(format!("{key}:{value}"));
        }
        std::fs::write(&self.options_file, format!("{}\n", lines.join("\n")))
    }

    fn pack_path(&self, file: &str) -> io::Result<PathBuf> {
        let name = Path::new(file).file_name().and_then(|name| name.to_str());
        if name != Some(file) || file.is_empty() || file == "." || file == ".." {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Nombre de paquete no válido",
            ));
        }
        Ok(self.directory.join(file))
    }
}

fn resource_pack_identifier(file: &str) -> String {
    format!("file/{file}")
}

#[cfg(test)]
mod tests {
    use super::{resource_pack_identifier, ContentPackManager, ContentPackType};
    use std::path::PathBuf;

    fn test_paths(name: &str) -> (PathBuf, PathBuf) {
        let root =
            std::env::temp_dir().join(format!("nexy-content-{name}-{}", uuid::Uuid::new_v4()));
        (root.join("packs"), root.join("options.txt"))
    }

    #[test]
    fn resource_pack_ids_use_minecraft_file_prefix() {
        assert_eq!(
            resource_pack_identifier("faithful.zip"),
            "file/faithful.zip"
        );
    }

    #[test]
    fn resource_packs_toggle_and_delete_through_options_txt() -> std::io::Result<()> {
        let (directory, options_file) = test_paths("resource");
        std::fs::create_dir_all(&directory)?;
        let file = directory.join("faithful.zip");
        std::fs::write(&file, b"pack")?;
        std::fs::write(&options_file, "resourcePacks:[\"vanilla\"]\n")?;
        let manager = ContentPackManager {
            directory: directory.clone(),
            options_file: options_file.clone(),
            kind: ContentPackType::ResourcePack,
        };

        manager.set_enabled("faithful.zip", true)?;
        assert!(manager
            .scan()?
            .iter()
            .any(|pack| pack.file == "faithful.zip" && pack.enabled));
        manager.set_enabled("faithful.zip", false)?;
        assert!(!manager.scan()?.iter().any(|pack| pack.enabled));
        manager.delete("faithful.zip")?;
        assert!(!file.exists());

        let _ = std::fs::remove_dir_all(directory.parent().expect("test root"));
        Ok(())
    }

    #[test]
    fn shader_pack_selection_is_reflected_in_enabled_state() -> std::io::Result<()> {
        let (directory, options_file) = test_paths("shader");
        std::fs::create_dir_all(&directory)?;
        std::fs::write(directory.join("shader.zip"), b"shader")?;
        let manager = ContentPackManager {
            directory: directory.clone(),
            options_file: options_file.clone(),
            kind: ContentPackType::Shader,
        };

        manager.set_enabled("shader.zip", true)?;
        assert!(manager.scan()?.first().is_some_and(|pack| pack.enabled));
        manager.set_enabled("shader.zip", false)?;
        assert!(manager.scan()?.first().is_some_and(|pack| !pack.enabled));

        let _ = std::fs::remove_dir_all(directory.parent().expect("test root"));
        Ok(())
    }
}

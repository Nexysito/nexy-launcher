//! Scans an instance's `mods/` folder.
//!
//! Active mods live in `mods/`; disabled ones are moved to `mods/.desactivados/`
//! (the same layout as the original launcher). Legacy `.jar.disabled` files are
//! still read so old installs keep working.

use chrono::{DateTime, Utc};
use nexy_core::error::Result;
use nexy_core::instance::Instance;
use nexy_core::mod_::{Mod, ModFolder};
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

use crate::jar::read_mod_metadata;

/// Summary of a folder scan.
#[derive(Debug, Clone, Default)]
pub struct ScanSummary {
    pub active: usize,
    pub disabled: usize,
    pub invalid: usize,
}

/// Scans and mutates the mod folders of an instance.
#[derive(Debug, Clone)]
pub struct ModScanner {
    pub mods_dir: PathBuf,
    pub disabled_dir: PathBuf,
}

impl ModScanner {
    pub fn new(mods_dir: impl Into<PathBuf>) -> Self {
        let mods_dir = mods_dir.into();
        let disabled_dir = mods_dir.join(".desactivados");
        Self {
            mods_dir,
            disabled_dir,
        }
    }

    pub fn for_instance(instance: &Instance) -> Self {
        Self::new(instance.mods_dir())
    }

    pub fn ensure_dirs(&self) -> Result<()> {
        std::fs::create_dir_all(&self.mods_dir)?;
        std::fs::create_dir_all(&self.disabled_dir)?;
        Ok(())
    }

    /// Lists every mod, active and disabled.
    pub fn scan(&self) -> Result<Vec<Mod>> {
        let mut mods = Vec::new();
        mods.extend(self.scan_dir(&self.mods_dir, ModFolder::Mods)?);
        mods.extend(self.scan_dir(&self.disabled_dir, ModFolder::Disabled)?);
        mods.sort_by(|a, b| a.file.to_lowercase().cmp(&b.file.to_lowercase()));
        Ok(mods)
    }

    /// Scans and reports how many mods are in each state.
    pub fn scan_summary(&self) -> Result<(Vec<Mod>, ScanSummary)> {
        let mods = self.scan()?;
        let mut summary = ScanSummary::default();
        for item in &mods {
            match item.folder {
                ModFolder::Mods => summary.active += 1,
                ModFolder::Disabled => summary.disabled += 1,
            }
            if item.metadata.is_none() {
                summary.invalid += 1;
            }
        }
        Ok((mods, summary))
    }

    fn scan_dir(&self, dir: &Path, folder: ModFolder) -> Result<Vec<Mod>> {
        if !dir.is_dir() {
            return Ok(Vec::new());
        }

        let mut result = Vec::new();
        for entry in WalkDir::new(dir).max_depth(1).into_iter().flatten() {
            if !entry.file_type().is_file() {
                continue;
            }
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if !is_mod_file(&name) {
                continue;
            }

            let metadata = std::fs::metadata(path).ok();
            let size = metadata.as_ref().map(|m| m.len()).unwrap_or(0);
            let modified = metadata
                .and_then(|m| m.modified().ok())
                .map(DateTime::<Utc>::from)
                .unwrap_or_else(Utc::now);

            let jar_meta = read_mod_metadata(path);
            let (display_name, version_number) = match &jar_meta {
                Some(meta) => (
                    Some(meta.metadata.name.clone()),
                    Some(meta.metadata.version.clone()),
                ),
                None => (None, None),
            };

            result.push(Mod {
                file: name,
                enabled: matches!(folder, ModFolder::Mods),
                folder,
                size,
                modified,
                project_id: None,
                version_id: None,
                name: display_name,
                version_number,
                metadata: jar_meta.map(|m| m.metadata),
            });
        }
        Ok(result)
    }

    /// Moves a mod between the active and disabled folders.
    pub fn set_enabled(&self, file: &str, enabled: bool) -> Result<()> {
        self.ensure_dirs()?;

        let (from_dir, to_dir) = if enabled {
            (&self.disabled_dir, &self.mods_dir)
        } else {
            (&self.mods_dir, &self.disabled_dir)
        };

        let source = from_dir.join(file);
        let mut destination = to_dir.join(file);

        // Legacy `.jar.disabled` files lose the suffix when enabled again.
        if enabled && file.ends_with(".jar.disabled") {
            destination = to_dir.join(file.trim_end_matches(".disabled"));
        }

        if !source.exists() {
            return Err(nexy_core::error::NexyError::ModNotFound(file.to_string()));
        }

        if destination.exists() {
            std::fs::remove_file(&destination)?;
        }

        std::fs::rename(&source, &destination)?;
        Ok(())
    }

    /// Deletes a mod from whichever folder holds it.
    pub fn delete(&self, file: &str) -> Result<()> {
        for dir in [&self.mods_dir, &self.disabled_dir] {
            let path = dir.join(file);
            if path.exists() {
                std::fs::remove_file(path)?;
                return Ok(());
            }
        }
        Err(nexy_core::error::NexyError::ModNotFound(file.to_string()))
    }

    /// Removes every `.jar` from both folders (used by "vaciar mods").
    pub fn clear(&self) -> Result<usize> {
        let mut removed = 0;
        for dir in [&self.mods_dir, &self.disabled_dir] {
            if !dir.is_dir() {
                continue;
            }
            for entry in std::fs::read_dir(dir)?.flatten() {
                let path = entry.path();
                if path.is_file() && is_mod_file(&entry.file_name().to_string_lossy()) {
                    if std::fs::remove_file(&path).is_ok() {
                        removed += 1;
                    }
                }
            }
        }
        Ok(removed)
    }
}

fn is_mod_file(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.ends_with(".jar") || lower.ends_with(".jar.disabled")
}

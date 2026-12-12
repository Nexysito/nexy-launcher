//! World backups.
//!
//! Zips the `saves/` folder of an instance into `backups/worlds-<timestamp>.zip`
//! and keeps only the newest `keep` archives.

use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};

use chrono::Local;
use nexy_core::error::{NexyError, Result};
use nexy_core::instance::Instance;
use walkdir::WalkDir;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

const BACKUP_PREFIX: &str = "worlds-";

/// Creates a zip archive of `instance`'s worlds.
///
/// Returns `Ok(None)` when there is nothing to back up yet, and otherwise the
/// path of the archive that was written.
pub fn backup_worlds(instance: &Instance, keep: u32) -> Result<Option<PathBuf>> {
    let saves = instance.saves_dir();
    if !saves.is_dir() || !has_entries(&saves) {
        return Ok(None);
    }

    let backups = instance.game_root.join("backups");
    std::fs::create_dir_all(&backups)?;

    let stamp = Local::now().format("%Y%m%d-%H%M%S");
    let mut destination = backups.join(format!("{BACKUP_PREFIX}{stamp}.zip"));
    let mut counter = 1;
    while destination.exists() {
        destination = backups.join(format!("{BACKUP_PREFIX}{stamp}-{counter}.zip"));
        counter += 1;
    }

    write_archive(instance, &saves, &destination)?;
    prune(&backups, keep.max(1));

    Ok(Some(destination))
}

fn has_entries(path: &Path) -> bool {
    std::fs::read_dir(path)
        .map(|entries| entries.flatten().next().is_some())
        .unwrap_or(false)
}

fn write_archive(instance: &Instance, saves: &Path, destination: &Path) -> Result<()> {
    let file = File::create(destination)?;
    let mut zip = ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

    for entry in WalkDir::new(saves)
        .into_iter()
        .filter_map(|entry| entry.ok())
    {
        if !entry.file_type().is_file() {
            continue;
        }

        let path = entry.path();
        let relative = path
            .strip_prefix(&instance.game_root)
            .unwrap_or(path)
            .to_string_lossy()
            .replace('\\', "/");

        zip.start_file(relative, options)
            .map_err(|error| NexyError::Other(format!("no se pudo añadir {path:?}: {error}")))?;

        let bytes = std::fs::read(path)?;
        zip.write_all(&bytes)?;
    }

    zip.finish()
        .map_err(|error| NexyError::Other(format!("no se pudo cerrar la copia: {error}")))?;

    Ok(())
}

fn prune(directory: &Path, keep: u32) {
    let Ok(entries) = std::fs::read_dir(directory) else {
        return;
    };

    let mut archives: Vec<(PathBuf, std::time::SystemTime)> = entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let name = path.file_name()?.to_string_lossy().to_string();
            if !name.starts_with(BACKUP_PREFIX) || !name.ends_with(".zip") {
                return None;
            }
            let modified = entry
                .metadata()
                .and_then(|meta| meta.modified())
                .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
            Some((path, modified))
        })
        .collect();

    if archives.len() <= keep as usize {
        return;
    }

    archives.sort_by(|left, right| right.1.cmp(&left.1));
    for (path, _) in archives.into_iter().skip(keep as usize) {
        let _ = std::fs::remove_file(path);
    }
}

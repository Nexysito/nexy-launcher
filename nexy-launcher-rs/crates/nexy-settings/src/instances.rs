//! Global options and server-list templates shared between instances.

use crate::paths::DataPaths;
use nexy_core::Instance;
use std::io;
use std::path::Path;
use uuid::Uuid;

const TEMPLATE_FILES: [&str; 2] = ["options.txt", "servers.dat"];

fn template_dir(paths: &DataPaths) -> std::path::PathBuf {
    paths.root.join("templates")
}

/// Copies the selected instance's `options.txt` and `servers.dat` to the global template.
/// Missing source files clear any stale counterpart, so a saved template reflects the source.
pub fn save_global_templates(paths: &DataPaths, source_root: &Path) -> io::Result<usize> {
    if !TEMPLATE_FILES
        .iter()
        .any(|name| source_root.join(name).is_file())
    {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "La instancia no tiene options.txt ni servers.dat para guardar",
        ));
    }

    let directory = template_dir(paths);
    std::fs::create_dir_all(&directory)?;
    let mut copied = 0;

    for name in TEMPLATE_FILES {
        let source = source_root.join(name);
        let target = directory.join(name);
        if source.is_file() {
            std::fs::copy(source, target)?;
            copied += 1;
        } else if target.exists() {
            std::fs::remove_file(target)?;
        }
    }

    if copied == 0 {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "La instancia no tiene options.txt ni servers.dat para guardar",
        ));
    }
    Ok(copied)
}

/// Applies whichever global files exist to a target instance, replacing its local files.
pub fn apply_global_templates(paths: &DataPaths, target_root: &Path) -> io::Result<usize> {
    let directory = template_dir(paths);
    let mut copied = 0;
    for name in TEMPLATE_FILES {
        let source = directory.join(name);
        if source.is_file() {
            std::fs::create_dir_all(target_root)?;
            std::fs::copy(source, target_root.join(name))?;
            copied += 1;
        }
    }
    Ok(copied)
}

/// Applies the global template to every instance except the selected source instance.
pub fn apply_global_templates_to_instances(
    paths: &DataPaths,
    instances: &[Instance],
    except: Option<Uuid>,
) -> io::Result<usize> {
    let mut updated = 0;
    for instance in instances
        .iter()
        .filter(|instance| Some(instance.id) != except)
    {
        if apply_global_templates(paths, &instance.game_root)? > 0 {
            updated += 1;
        }
    }
    Ok(updated)
}

/// Returns true when either file is available to apply.
pub fn has_global_templates(paths: &DataPaths) -> bool {
    let directory = template_dir(paths);
    TEMPLATE_FILES
        .iter()
        .any(|name| directory.join(name).is_file())
}

#[cfg(test)]
mod tests {
    use super::{
        apply_global_templates, apply_global_templates_to_instances, save_global_templates,
    };
    use crate::paths::DataPaths;
    use nexy_core::{Instance, InstanceLoader};
    use std::path::PathBuf;
    use uuid::Uuid;

    #[test]
    fn global_template_copies_options_and_servers_to_other_instances() -> std::io::Result<()> {
        let root = std::env::temp_dir().join(format!("nexy-settings-{}", Uuid::new_v4()));
        let paths = DataPaths::new(root.join("data"));
        let source_root = root.join("source");
        let target_root = root.join("target");
        std::fs::create_dir_all(&source_root)?;
        std::fs::write(
            source_root.join("options.txt"),
            b"key_key.forward:key.keyboard.w\n",
        )?;
        std::fs::write(source_root.join("servers.dat"), [0, 1, 2, 255])?;

        assert_eq!(save_global_templates(&paths, &source_root)?, 2);
        assert_eq!(apply_global_templates(&paths, &target_root)?, 2);
        assert_eq!(
            std::fs::read(target_root.join("options.txt"))?,
            std::fs::read(source_root.join("options.txt"))?
        );
        assert_eq!(
            std::fs::read(target_root.join("servers.dat"))?,
            std::fs::read(source_root.join("servers.dat"))?
        );

        let mut instance = Instance::new(
            "Target".to_string(),
            PathBuf::from(&target_root),
            "1.21.4".to_string(),
            InstanceLoader::Vanilla,
        );
        instance.id = Uuid::new_v4();
        assert_eq!(
            apply_global_templates_to_instances(&paths, &[instance], None)?,
            1
        );

        let _ = std::fs::remove_dir_all(root);
        Ok(())
    }

    #[test]
    fn refusing_empty_source_does_not_replace_a_saved_template() -> std::io::Result<()> {
        let root = std::env::temp_dir().join(format!("nexy-settings-{}", Uuid::new_v4()));
        let paths = DataPaths::new(root.join("data"));
        let source_root = root.join("source");
        std::fs::create_dir_all(&source_root)?;
        std::fs::create_dir_all(paths.root.join("templates"))?;
        std::fs::write(paths.root.join("templates/options.txt"), b"saved")?;

        assert!(save_global_templates(&paths, &source_root).is_err());
        assert_eq!(
            std::fs::read(paths.root.join("templates/options.txt"))?,
            b"saved"
        );

        let _ = std::fs::remove_dir_all(root);
        Ok(())
    }
}

//! build.rs: incrusta el icono y los metadatos de Windows con windres.
//!
//! Se usa windres directamente (en vez de winres) porque winres no funciona
//! de forma fiable con la toolchain GNU/MinGW. Si windres no está disponible
//! el build continúa sin recursos, para no bloquear otras plataformas.

use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/logo.ico");
    println!("cargo:rerun-if-changed=assets/icon.rc");
    println!("cargo:rerun-if-changed=build.rs");

    #[cfg(windows)]
    {
        let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR no definido"));
        let assets = manifest.join("assets");
        let object = out_dir.join("nexy-app-resources.o");

        let Some(windres) = find_windres() else {
            println!("cargo:warning=windres no encontrado; el .exe se generará sin icono");
            return;
        };

        // windres reenvía `--include-dir` a cc1 sin comillas, así que si la ruta
        // contiene espacios falla. Ejecutamos desde `assets` y usamos rutas
        // relativas para evitarlo.
        let status = Command::new(&windres)
            .current_dir(&assets)
            .arg("--input-format=rc")
            .arg("--output-format=coff")
            .arg("-i")
            .arg("icon.rc")
            .arg("-o")
            .arg(&object)
            .status();

        match status {
            Ok(status) if status.success() => {
                println!("cargo:rustc-link-arg={}", object.display());
            }
            _ => println!("cargo:warning=no se pudieron compilar los recursos de Windows"),
        }
    }
}

/// Busca `windres` en el PATH, en `MINGW_BIN` o en la toolchain portable.
#[cfg(windows)]
fn find_windres() -> Option<PathBuf> {
    if Command::new("windres")
        .arg("--version")
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
    {
        return Some(PathBuf::from("windres"));
    }

    let mut candidates = Vec::new();
    if let Ok(mingw_bin) = std::env::var("MINGW_BIN") {
        candidates.push(Path::new(&mingw_bin).join("windres.exe"));
    }
    candidates.push(
        Path::new("C:/Users/david/AppData/Local/Temp/opencode/mingw/mingw64/bin")
            .join("windres.exe"),
    );

    candidates.into_iter().find(|candidate| candidate.exists())
}

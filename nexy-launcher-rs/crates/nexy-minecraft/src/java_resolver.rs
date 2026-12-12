//! Java installation resolution.

use nexy_core::error::{NexyError, Result};
use nexy_core::{java::JavaVendor, java_dir, JavaArchitecture, JavaInstallation, JavaVersion};
use std::path::PathBuf;

pub struct JavaResolver {
    java_dir: PathBuf,
}

#[derive(Debug, Clone)]
pub struct JavaResolution {
    pub installation: JavaInstallation,
    pub is_auto_downloaded: bool,
}

impl JavaResolver {
    pub fn new() -> Self {
        Self {
            java_dir: java_dir(),
        }
    }

    pub fn with_custom_dir(java_dir: PathBuf) -> Self {
        Self { java_dir }
    }

    pub fn find_all(&self) -> Vec<JavaInstallation> {
        let mut installations = Vec::new();

        if self.java_dir.exists() {
            self.scan_dir(&self.java_dir, 3, &mut installations);
        }

        // Also check system Java
        if let Some(system) = self.detect_system_java() {
            installations.push(system);
        }

        installations
    }

    fn scan_dir(&self, dir: &PathBuf, depth: usize, out: &mut Vec<JavaInstallation>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };

        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }

            if let Ok(install) = self.detect_java(&path) {
                out.push(install);
                continue;
            }

            if depth > 0 {
                self.scan_dir(&path, depth - 1, out);
            }
        }
    }
}

/// Downloads a Temurin JDK of the requested major version from the official
/// Adoptium API into `<data>/java/temurin-<major>` and returns the detected
/// installation. Used when no suitable Java is present on the machine.
pub async fn download_jre(
    required: JavaVersion,
    progress: &(impl Fn(String) + Send + Sync),
) -> Result<JavaInstallation> {
    let major = required.major();
    let os_name = std::env::consts::OS;
    let (os_part, arch_part) = match (os_name, camp_arch()) {
        ("windows", AARCH64) => ("windows", AARCH64),
        ("windows", _) => ("windows", "x64"),
        ("macos", AARCH64) => ("mac", AARCH64),
        ("macos", _) => ("mac", "x64"),
        (_, AARCH64) => ("linux", AARCH64),
        _ => ("linux", "x64"),
    };
    let _ = (os_part, arch_part);

    let url = format!(
        "https://api.adoptium.net/v3/binary/latest/{major}/ga/{os_part}/{arch_part}/jdk/hotspot/normal/eclipse"
    );

    let base = java_dir().join(format!("temurin-{major}"));
    let downloads = java_dir().join("downloads");
    std::fs::create_dir_all(&downloads)?;
    let archive = downloads.join(format!("temurin-{major}.zip"));

    progress(format!(
        "Descargando Java {major} (Adoptium)… puede tardar unos minutos."
    ));
    let client = reqwest::Client::builder()
        .user_agent("Nexysito/NexyLauncher/0.1.0")
        .build()
        .map_err(|error| NexyError::Http(format!("cliente HTTP: {error}")))?;
    let mut response = client
        .get(&url)
        .send()
        .await
        .map_err(|error| NexyError::Http(format!("descarga de Java: {error}")))?;
    if !response.status().is_success() {
        return Err(NexyError::Http(format!(
            "el servicio de Adoptium devolvió {}",
            response.status()
        )));
    }

    let total = response.content_length().unwrap_or(0);
    let mut file = tokio::fs::File::create(&archive).await.map_err(|error| {
        NexyError::Other(format!("no se pudo crear el archivo de Java: {error}"))
    })?;
    let mut downloaded: u64 = 0;
    let mut last_reported = 0_u64;
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| NexyError::Http(format!("descarga de Java: {error}")))?
    {
        use tokio::io::AsyncWriteExt;
        file.write_all(&chunk)
            .await
            .map_err(|error| NexyError::Other(format!("escribiendo Java: {error}")))?;
        downloaded += chunk.len() as u64;
        if total > 0 && downloaded - last_reported > 8 * 1024 * 1024 {
            last_reported = downloaded;
            progress(format!(
                "Descargando Java {major}: {} MB de {} MB…",
                downloaded / (1024 * 1024),
                total / (1024 * 1024)
            ));
        }
    }
    drop(file);

    progress(format!("Extrayendo Java {major}…"));
    let target = base.clone();
    let archive_path = archive.clone();
    tokio::task::spawn_blocking(move || extract_jdk_zip(&archive_path, &target))
        .await
        .map_err(|error| NexyError::Other(format!("tarea de extracción: {error}")))?
        .map_err(|error| NexyError::Other(format!("no se pudo extraer Java: {error}")))?;

    let _ = std::fs::remove_file(&archive);

    let resolver = JavaResolver::new();
    resolver.detect_at(&base).ok_or_else(|| {
        NexyError::JavaNotFound("la descarga de Java no produjo una instalación válida".into())
    })
}

fn camp_arch() -> &'static str {
    match std::env::consts::ARCH {
        "AARCH64" => "AARCH64",
        _ => "x64",
    }
}

const AARCH64: &str = "AARCH64";

/// Extracts a JDK zip (Adoptium archives wrap everything in a top folder)
/// into `destination`, stripping that first path component.
fn extract_jdk_zip(
    archive: &std::path::Path,
    destination: &std::path::Path,
) -> std::io::Result<()> {
    let file = std::fs::File::open(archive)?;
    let mut zip = zip::ZipArchive::new(file)
        .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidData, error.to_string()))?;
    std::fs::create_dir_all(destination)?;
    for index in 0..zip.len() {
        let mut entry = zip.by_index(index).map_err(|error| {
            std::io::Error::new(std::io::ErrorKind::InvalidData, error.to_string())
        })?;
        let Some(raw_name) = entry
            .name()
            .strip_prefix(entry.name().split('/').next().unwrap_or(""))
        else {
            continue;
        };
        let rel = raw_name.trim_start_matches('/');
        if rel.is_empty() || rel.contains("..") {
            continue;
        }
        let out_path = destination.join(rel);
        if entry.is_dir() {
            std::fs::create_dir_all(&out_path)?;
        } else {
            if let Some(parent) = out_path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let mut out = std::fs::File::create(&out_path)?;
            std::io::copy(&mut entry, &mut out)?;
        }
    }
    Ok(())
}

impl JavaResolver {
    pub fn find_best(&self, required: JavaVersion) -> Option<JavaInstallation> {
        let all = self.find_all();
        all.into_iter()
            .filter(|j| {
                j.version.major() >= required.major() && j.architecture == JavaArchitecture::X64
            })
            .min_by_key(|j| j.version.major())
    }

    /// Inspects a specific Java home directory or a path to `java.exe`.
    pub fn detect_at(&self, path: impl AsRef<std::path::Path>) -> Option<JavaInstallation> {
        let path = path.as_ref();
        let home = if path.is_file() {
            path.parent().and_then(|bin| bin.parent()).unwrap_or(path)
        } else {
            path
        };
        self.detect_java(&home.to_path_buf()).ok()
    }

    fn detect_java(&self, path: &PathBuf) -> Result<JavaInstallation> {
        let java_exe = path
            .join("bin")
            .join(if cfg!(windows) { "java.exe" } else { "java" });
        if !java_exe.exists() {
            return Err(nexy_core::error::NexyError::JavaNotFound(
                "java executable not found".to_string(),
            ));
        }

        // Run java -version to detect version
        let output = std::process::Command::new(&java_exe)
            .arg("-version")
            .output()?;

        let version_str = String::from_utf8_lossy(&output.stderr);
        let version = parse_java_version(&version_str);
        let architecture = detect_architecture(&version_str);

        Ok(JavaInstallation {
            version,
            path: path.clone(),
            architecture,
            vendor: detect_vendor(&version_str),
            java_home: Some(path.clone()),
        })
    }

    fn detect_system_java(&self) -> Option<JavaInstallation> {
        std::env::var("JAVA_HOME").ok().and_then(|path| {
            let path = PathBuf::from(path);
            self.detect_java(&path).ok()
        })
    }
}

fn parse_java_version(output: &str) -> JavaVersion {
    // Parse output like: "openjdk version "21.0.1" 2023-10-17" or "1.8.0_392".
    for line in output.lines() {
        if line.contains("version") {
            if let Some(start) = line.find('"') {
                if let Some(end) = line[start + 1..].find('"') {
                    let version_str = &line[start + 1..start + 1 + end];
                    let mut parts = version_str.split('.');
                    let first = parts.next().unwrap_or_default();
                    let major_str = if first == "1" {
                        parts.next().unwrap_or_default()
                    } else {
                        first
                    };
                    if let Ok(major) = major_str.parse::<u8>() {
                        return match major {
                            8 => JavaVersion::V8,
                            11 => JavaVersion::V11,
                            17 => JavaVersion::V17,
                            21 => JavaVersion::V21,
                            22 => JavaVersion::V22,
                            23 => JavaVersion::V23,
                            24 => JavaVersion::V24,
                            25 => JavaVersion::V25,
                            v => JavaVersion::Other(v),
                        };
                    }
                }
            }
        }
    }
    JavaVersion::V8
}

fn detect_architecture(output: &str) -> JavaArchitecture {
    let lower = output.to_lowercase();
    if lower.contains("AARCH64") || lower.contains("arm64") {
        JavaArchitecture::Arm64
    } else if lower.contains("64-bit") || lower.contains("x86_64") || lower.contains("amd64") {
        JavaArchitecture::X64
    } else {
        JavaArchitecture::X86
    }
}

fn detect_vendor(output: &str) -> JavaVendor {
    let lower = output.to_lowercase();
    if lower.contains("eclipse adoptium") || lower.contains("temurin") {
        JavaVendor::EclipseAdoptium
    } else if lower.contains("oracle") {
        JavaVendor::Oracle
    } else if lower.contains("azul") || lower.contains("zulu") {
        JavaVendor::Azul
    } else if lower.contains("microsoft") {
        JavaVendor::Microsoft
    } else if lower.contains("bellsoft") || lower.contains("liberica") {
        JavaVendor::BellSoft
    } else if lower.contains("red hat") {
        JavaVendor::RedHat
    } else if lower.contains("amazon") || lower.contains("corretto") {
        JavaVendor::Amazon
    } else {
        JavaVendor::Other
    }
}

//! Java installation management.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JavaInstallation {
    pub version: JavaVersion,
    pub path: PathBuf,
    pub architecture: JavaArchitecture,
    pub vendor: JavaVendor,
    pub java_home: Option<PathBuf>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Hash)]
pub enum JavaVersion {
    #[serde(rename = "8")]
    V8,
    #[serde(rename = "11")]
    V11,
    #[serde(rename = "17")]
    V17,
    #[serde(rename = "21")]
    V21,
    #[serde(rename = "22")]
    V22,
    #[serde(rename = "23")]
    V23,
    #[serde(rename = "24")]
    V24,
    #[serde(rename = "25")]
    V25,
    #[serde(untagged)]
    Other(u8),
}

impl JavaVersion {
    pub fn major(&self) -> u8 {
        match self {
            JavaVersion::V8 => 8,
            JavaVersion::V11 => 11,
            JavaVersion::V17 => 17,
            JavaVersion::V21 => 21,
            JavaVersion::V22 => 22,
            JavaVersion::V23 => 23,
            JavaVersion::V24 => 24,
            JavaVersion::V25 => 25,
            JavaVersion::Other(v) => *v,
        }
    }

    pub fn is_supported_for_minecraft(&self, mc_version: &str) -> bool {
        let version = self.major();
        // Simplified version mapping
        if mc_version.starts_with("1.21.")
            || mc_version.starts_with("1.20.5")
            || mc_version.starts_with("1.20.6")
        {
            version >= 21
        } else if mc_version.starts_with("1.20.")
            || mc_version.starts_with("1.19.")
            || mc_version.starts_with("1.18.")
        {
            version >= 17
        } else if mc_version.starts_with("1.17.") || mc_version.starts_with("1.16.5") {
            version >= 16
        } else {
            version >= 8
        }
    }

    pub fn recommended_for_minecraft(mc_version: &str) -> JavaVersion {
        if mc_version.starts_with("1.21.")
            || mc_version.starts_with("1.20.5")
            || mc_version.starts_with("1.20.6")
        {
            JavaVersion::V21
        } else if mc_version.starts_with("1.20.")
            || mc_version.starts_with("1.19.")
            || mc_version.starts_with("1.18.")
        {
            JavaVersion::V17
        } else if mc_version.starts_with("1.17.") || mc_version.starts_with("1.16.5") {
            JavaVersion::V11
        } else {
            JavaVersion::V8
        }
    }
}

impl std::fmt::Display for JavaVersion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.major())
    }
}

impl std::str::FromStr for JavaVersion {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        let v = s
            .parse::<u8>()
            .map_err(|_| format!("Invalid Java version: {s}"))?;
        Ok(match v {
            8 => JavaVersion::V8,
            11 => JavaVersion::V11,
            17 => JavaVersion::V17,
            21 => JavaVersion::V21,
            22 => JavaVersion::V22,
            23 => JavaVersion::V23,
            24 => JavaVersion::V24,
            25 => JavaVersion::V25,
            v => JavaVersion::Other(v),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum JavaArchitecture {
    X64,
    Arm64,
    X86,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum JavaVendor {
    EclipseAdoptium,
    Oracle,
    Azul,
    Microsoft,
    BellSoft,
    RedHat,
    Amazon,
    Other,
}

impl JavaInstallation {
    pub fn java_exe(&self) -> PathBuf {
        self.path
            .join("bin")
            .join(if cfg!(windows) { "java.exe" } else { "java" })
    }

    pub fn javaw_exe(&self) -> PathBuf {
        self.path
            .join("bin")
            .join(if cfg!(windows) { "javaw.exe" } else { "java" })
    }

    pub fn is_valid(&self) -> bool {
        self.java_exe().exists()
    }

    pub fn matches(&self, version: JavaVersion, arch: JavaArchitecture) -> bool {
        self.version == version && self.architecture == arch
    }
}

/// Known Java download URLs (Eclipse Adoptium / Temurin)
pub mod downloads {
    use crate::java::{JavaArchitecture, JavaVersion};

    pub const TEMURIN_BASE: &str = "https://github.com/adoptium/temurin{}builds/releases/download";

    pub fn temurin_url(version: JavaVersion, arch: JavaArchitecture, os: &str) -> Option<String> {
        let (major, arch_str, os_str) = match (version.major(), arch, os) {
            (21, JavaArchitecture::X64, "windows") => (21, "x64", "windows"),
            (21, JavaArchitecture::Arm64, "windows") => (21, "aarch64", "windows"),
            (17, JavaArchitecture::X64, "windows") => (17, "x64", "windows"),
            (17, JavaArchitecture::Arm64, "windows") => (17, "aarch64", "windows"),
            (21, JavaArchitecture::X64, "linux") => (21, "x64", "linux"),
            (17, JavaArchitecture::X64, "linux") => (17, "x64", "linux"),
            (21, JavaArchitecture::X64, "macos") => (21, "x64", "mac"),
            (17, JavaArchitecture::X64, "macos") => (17, "x64", "mac"),
            (21, JavaArchitecture::Arm64, "macos") => (21, "aarch64", "mac"),
            (17, JavaArchitecture::Arm64, "macos") => (17, "aarch64", "mac"),
            _ => return None,
        };

        // These URLs would need to be updated with actual release versions
        Some(format!(
            "https://github.com/adoptium/temurin{major}-binaries/releases/download/jdk-{major}%2B12/OpenJDK{major}U-jdk_{arch_str}_{os_str}_hotspot_{major}.0.1_12.zip",
            major = major,
            arch_str = arch_str,
            os_str = os_str
        ))
    }
}

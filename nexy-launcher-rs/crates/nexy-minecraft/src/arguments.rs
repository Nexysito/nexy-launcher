//! Expansion of the argument lists published in `version.json`.
//!
//! Mojang stores launch arguments as a mix of plain strings and conditional
//! entries guarded by rules. The parser keeps the metadata untouched and only
//! expands the placeholders when building the final command line.

use std::collections::HashMap;
use std::path::Path;

use nexy_core::account::PublicAccount;
use nexy_core::AccountType;

use crate::version::{rules_allow, ArgumentValue};

/// Everything the placeholders in `version.json` may refer to.
pub struct ArgumentContext<'a> {
    pub account: &'a PublicAccount,
    pub version_name: &'a str,
    pub version_type: &'a str,
    pub game_dir: &'a Path,
    pub assets_root: &'a Path,
    pub game_assets: &'a Path,
    pub assets_index: &'a str,
    pub natives_dir: &'a Path,
    pub library_dir: &'a Path,
    pub classpath: &'a str,
    pub classpath_separator: &'a str,
    pub launcher_name: &'a str,
    pub launcher_version: &'a str,
    pub resolution_width: u32,
    pub resolution_height: u32,
    pub features: HashMap<String, bool>,
}

impl ArgumentContext<'_> {
    fn access_token(&self) -> &str {
        self.account
            .access_token
            .as_deref()
            .filter(|token| !token.trim().is_empty())
            .unwrap_or("0")
    }

    fn user_type(&self) -> &'static str {
        match self.account.account_type {
            AccountType::Microsoft => "msa",
            AccountType::Offline | AccountType::Demo => "legacy",
        }
    }

    fn expand(&self, value: &str) -> String {
        let uuid = self
            .account
            .uuid
            .as_deref()
            .unwrap_or("00000000-0000-0000-0000-000000000000");
        let xuid = self.account.xuid.as_deref().unwrap_or("0");
        let token = self.access_token();

        let mut result = value
            .replace("${auth_player_name}", &self.account.name)
            .replace("${auth_uuid}", uuid)
            .replace("${auth_access_token}", token)
            .replace("${auth_session}", token)
            .replace("${auth_xuid}", xuid)
            .replace("${user_type}", self.user_type())
            .replace("${user_properties}", "{}")
            .replace("${clientid}", "")
            .replace("${version_name}", self.version_name)
            .replace("${version_type}", self.version_type)
            .replace("${game_directory}", &path_string(self.game_dir))
            .replace("${assets_root}", &path_string(self.assets_root))
            .replace("${game_assets}", &path_string(self.game_assets))
            .replace("${assets_index_name}", self.assets_index)
            .replace("${natives_directory}", &path_string(self.natives_dir))
            .replace("${library_directory}", &path_string(self.library_dir))
            .replace("${classpath}", self.classpath)
            .replace("${classpath_separator}", self.classpath_separator)
            .replace("${launcher_name}", self.launcher_name)
            .replace("${launcher_version}", self.launcher_version)
            .replace("${resolution_width}", &self.resolution_width.to_string())
            .replace("${resolution_height}", &self.resolution_height.to_string());

        // Quick Play placeholders are only present in modern metadata and are
        // never enabled by this launcher.
        result = result
            .replace("${quickPlayPath}", "")
            .replace("${quickPlaySingleplayer}", "")
            .replace("${quickPlayMultiplayer}", "")
            .replace("${quickPlayRealms}", "");

        result
    }
}

pub struct ArgumentParser;

impl ArgumentParser {
    /// Expands the `arguments.game` list for the current account and machine.
    pub fn build_game_args(args: &[ArgumentValue], context: &ArgumentContext<'_>) -> Vec<String> {
        expand_list(args, context)
    }

    /// Expands the `arguments.jvm` list for the current machine.
    pub fn build_jvm_args(args: &[ArgumentValue], context: &ArgumentContext<'_>) -> Vec<String> {
        expand_list(args, context)
    }
}

fn expand_list(args: &[ArgumentValue], context: &ArgumentContext<'_>) -> Vec<String> {
    let mut result = Vec::new();

    for arg in args {
        match arg {
            ArgumentValue::Simple(value) => {
                let expanded = context.expand(value);
                if !expanded.is_empty() {
                    result.push(expanded);
                }
            }
            ArgumentValue::Conditional(conditional) => {
                if !rules_allow(&conditional.rules, &context.features) {
                    continue;
                }
                for value in conditional.value.iter() {
                    let expanded = context.expand(value);
                    if !expanded.is_empty() {
                        result.push(expanded);
                    }
                }
            }
        }
    }

    result
}

fn path_string(path: &Path) -> String {
    path.display().to_string()
}

/// Returns conservative G1GC flags tuned to the instance's maximum heap.
/// The region size and pause target are adjusted for low-, mid- and high-memory heaps.
pub fn optimized_g1gc_args(max_memory_gb: u32) -> Vec<String> {
    let (region_size, pause_target) = match max_memory_gb {
        0..=4 => ("4M", 100),
        5..=8 => ("8M", 75),
        _ => ("16M", 50),
    };

    vec![
        "-XX:+UseG1GC".to_string(),
        "-XX:+ParallelRefProcEnabled".to_string(),
        "-XX:+DisableExplicitGC".to_string(),
        "-XX:+UnlockExperimentalVMOptions".to_string(),
        format!("-XX:MaxGCPauseMillis={pause_target}"),
        "-XX:G1NewSizePercent=20".to_string(),
        "-XX:G1ReservePercent=20".to_string(),
        "-XX:InitiatingHeapOccupancyPercent=15".to_string(),
        format!("-XX:G1HeapRegionSize={region_size}"),
    ]
}

/// Splits a free-form argument string, honouring single and double quotes.
pub fn split_arguments(value: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;

    for c in value.chars() {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => current.push(c),
            None if c == '"' || c == '\'' => quote = Some(c),
            None if c.is_whitespace() => {
                if !current.is_empty() {
                    tokens.push(std::mem::take(&mut current));
                }
            }
            None => current.push(c),
        }
    }

    if !current.is_empty() {
        tokens.push(current);
    }

    tokens
}

#[cfg(test)]
mod tests {
    use super::{optimized_g1gc_args, split_arguments};

    #[test]
    fn g1gc_tuning_scales_with_heap_size() {
        assert!(optimized_g1gc_args(4).contains(&"-XX:G1HeapRegionSize=4M".to_string()));
        assert!(optimized_g1gc_args(6).contains(&"-XX:G1HeapRegionSize=8M".to_string()));
        assert!(optimized_g1gc_args(12).contains(&"-XX:G1HeapRegionSize=16M".to_string()));
    }

    #[test]
    fn split_arguments_preserves_quoted_values() {
        assert_eq!(
            split_arguments("-Xmx4G -Dname=\"hello world\""),
            vec!["-Xmx4G", "-Dname=hello world"]
        );
    }
}

//! Asset index management.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use nexy_core::error::Result;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AssetIndex {
    #[serde(default)]
    pub objects: HashMap<String, AssetObject>,
    #[serde(default, rename = "map_to_resources")]
    pub map_to_resources: bool,
    #[serde(default, rename = "virtual")]
    pub is_virtual: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssetObject {
    pub hash: String,
    #[serde(default)]
    pub size: u64,
}

impl AssetIndex {
    pub async fn fetch(url: &str) -> Result<Self> {
        let client = reqwest::Client::builder()
            .user_agent("Nexysito/NexyLauncher/0.1.0")
            .build()
            .unwrap_or_default();

        let response = client
            .get(url)
            .send()
            .await
            .map_err(|e| nexy_core::error::NexyError::Http(format!("índice de assets: {e}")))?;

        if !response.status().is_success() {
            return Err(nexy_core::error::NexyError::Http(format!(
                "índice de assets devolvió {}",
                response.status()
            )));
        }

        response
            .json()
            .await
            .map_err(|e| nexy_core::error::NexyError::Other(format!("assets JSON: {e}")))
    }

    pub fn get_object(&self, name: &str) -> Option<&AssetObject> {
        self.objects.get(name)
    }

    pub fn object_url(&self, hash: &str, base_url: &str) -> String {
        format!(
            "{}/objects/{}/{}",
            base_url.trim_end_matches('/'),
            &hash[..2],
            hash
        )
    }

    pub fn object_path(&self, asset_dir: &Path, hash: &str) -> PathBuf {
        asset_dir.join("objects").join(&hash[..2]).join(hash)
    }
}

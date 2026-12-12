//! Runtime session information passed to the game process.

use nexy_core::account::PublicAccount;

/// Everything the game needs to authenticate the player.
#[derive(Debug, Clone)]
pub struct MinecraftSession {
    pub username: String,
    pub uuid: String,
    pub access_token: String,
    pub user_type: String,
    pub xuid: Option<String>,
}

impl MinecraftSession {
    pub fn from_public(account: &PublicAccount, access_token: impl Into<String>) -> Self {
        let user_type = match account.account_type {
            nexy_core::AccountType::Microsoft => "msa",
            nexy_core::AccountType::Offline | nexy_core::AccountType::Demo => "legacy",
        };
        Self {
            username: account.name.clone(),
            uuid: account
                .uuid
                .clone()
                .unwrap_or_else(|| "00000000-0000-0000-0000-000000000000".to_string()),
            access_token: access_token.into(),
            user_type: user_type.to_string(),
            xuid: account.xuid.clone(),
        }
    }

    pub fn offline(name: &str) -> Self {
        Self {
            username: name.to_string(),
            uuid: crate::offline::offline_uuid(name).to_string(),
            access_token: "0".to_string(),
            user_type: "legacy".to_string(),
            xuid: None,
        }
    }
}

//! Account management types.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Account {
    Microsoft(MicrosoftAccount),
    Offline(OfflineAccount),
}

impl Account {
    pub fn id(&self) -> Uuid {
        match self {
            Account::Microsoft(acc) => acc.id,
            Account::Offline(acc) => acc.id,
        }
    }

    pub fn name(&self) -> &str {
        match self {
            Account::Microsoft(acc) => &acc.name,
            Account::Offline(acc) => &acc.name,
        }
    }

    pub fn account_type(&self) -> AccountType {
        match self {
            Account::Microsoft(_) => AccountType::Microsoft,
            Account::Offline(_) => AccountType::Offline,
        }
    }

    pub fn is_premium(&self) -> bool {
        matches!(self, Account::Microsoft(_))
    }

    pub fn is_non_premium(&self) -> bool {
        matches!(self, Account::Offline(_))
    }

    pub fn uuid(&self) -> Option<&str> {
        match self {
            Account::Microsoft(acc) => Some(&acc.uuid),
            Account::Offline(_) => None,
        }
    }

    pub fn is_microsoft(&self) -> bool {
        matches!(self, Account::Microsoft(_))
    }

    pub fn last_used(&self) -> DateTime<Utc> {
        match self {
            Account::Microsoft(acc) => acc.last_used,
            Account::Offline(acc) => acc.last_used,
        }
    }

    pub fn set_last_used(&mut self, time: DateTime<Utc>) {
        match self {
            Account::Microsoft(acc) => acc.last_used = time,
            Account::Offline(acc) => acc.last_used = time,
        }
    }

    pub fn to_public(&self) -> PublicAccount {
        match self {
            Account::Microsoft(acc) => PublicAccount {
                id: acc.id,
                name: acc.name.clone(),
                account_type: AccountType::Microsoft,
                uuid: Some(acc.uuid.clone()),
                xuid: Some(acc.xuid.clone()),
                access_token: Some(acc.access_token.clone()),
                last_used: acc.last_used,
                session_active: acc.session_active,
            },
            Account::Offline(acc) => PublicAccount {
                id: acc.id,
                name: acc.name.clone(),
                account_type: AccountType::Offline,
                uuid: Some(offline_uuid(&acc.name).to_string()),
                xuid: None,
                access_token: None,
                last_used: acc.last_used,
                session_active: false,
            },
        }
    }
}

/// Computes the deterministic UUID Minecraft uses for offline players.
///
/// The game hashes `OfflinePlayer:<name>` with MD5 and sets the version/variant
/// bits, so the same name always maps to the same UUID on every launcher.
pub fn offline_uuid(name: &str) -> Uuid {
    let digest = md5::compute(format!("OfflinePlayer:{name}").as_bytes());
    let mut bytes = digest.0;
    bytes[6] = (bytes[6] & 0x0f) | 0x30;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    Uuid::from_bytes(bytes)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AccountType {
    Microsoft, // Premium (Microsoft/Mojang account with Minecraft ownership)
    Offline,   // Non-premium (cracked/offline account)
    Demo,      // Demo account (limited functionality)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MicrosoftAccount {
    pub id: Uuid,
    pub name: String,
    pub uuid: String,
    pub xuid: String,
    pub access_token: String,
    pub refresh_token: String,
    pub expires_at: DateTime<Utc>,
    pub session_active: bool,
    pub created_at: DateTime<Utc>,
    pub last_used: DateTime<Utc>,
}

impl MicrosoftAccount {
    pub fn is_expired(&self) -> bool {
        Utc::now() >= self.expires_at
    }

    pub fn needs_refresh(&self) -> bool {
        Utc::now() >= self.expires_at - chrono::Duration::minutes(5)
    }

    /// Verifica si esta cuenta premium tiene Minecraft Java Edition propiedad
    pub fn has_minecraft_ownership(&self) -> bool {
        // En un setup real, esto consultaría la API de Microsoft/Mojang
        // Por ahora retornamos true si el access_token está presente
        // y la cuenta fue verificada exitosamente
        !self.access_token.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OfflineAccount {
    pub id: Uuid,
    pub name: String,
    pub created_at: DateTime<Utc>,
    pub last_used: DateTime<Utc>,
}

impl OfflineAccount {
    pub fn new(name: String) -> Self {
        let now = Utc::now();
        Self {
            id: Uuid::new_v4(),
            name,
            created_at: now,
            last_used: now,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublicAccount {
    pub id: Uuid,
    pub name: String,
    pub account_type: AccountType,
    pub uuid: Option<String>,
    pub xuid: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub access_token: Option<String>,
    pub last_used: DateTime<Utc>,
    pub session_active: bool,
}

impl PublicAccount {
    /// Premium accounts are authenticated through Microsoft.
    pub fn is_premium(&self) -> bool {
        matches!(self.account_type, AccountType::Microsoft)
    }

    /// Offline and demo profiles cannot join online-mode servers.
    pub fn is_non_premium(&self) -> bool {
        !self.is_premium()
    }
}

/// Microsoft OAuth endpoints.
pub mod microsoft {
    pub const AUTH_URL: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/authorize";
    pub const TOKEN_URL: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/token";
    pub const SCOPES: &str = "XboxLive.signin offline_access";
    pub const REDIRECT_URI: &str = "https://login.microsoftonline.com/common/oauth2/nativeclient";
    pub const CLIENT_ID: &str = "your-client-id-here"; // Must be configured by user
}

/// Xbox Live authentication endpoints.
pub mod xbox {
    pub const USER_AUTH_URL: &str = "https://user.auth.xboxlive.com/user/authenticate";
    pub const XSTS_AUTH_URL: &str = "https://xsts.auth.xboxlive.com/xsts/authorize";
}

/// Minecraft services endpoints.
pub mod minecraft {
    pub const LOGIN_URL: &str = "https://api.minecraftservices.com/authentication/login_with_xbox";
    pub const PROFILE_URL: &str = "https://api.minecraftservices.com/minecraft/profile";
    pub const OWNERSHIP_URL: &str = "https://api.minecraftservices.com/entitlements/mcstore";
}

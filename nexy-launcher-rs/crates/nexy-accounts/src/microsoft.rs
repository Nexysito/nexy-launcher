//! Microsoft / Xbox Live / Minecraft authentication.

use chrono::{DateTime, Duration, Utc};
use nexy_core::account::{minecraft as mc_endpoints, xbox, MicrosoftAccount};
use nexy_core::error::{NexyError, Result};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::http_error;

// The modern `login.microsoftonline.com/consumers` endpoint rejects the public
// client ids commonly used by third-party launchers (`AADSTS700016`), so the
// legacy Live Connect endpoints are used instead. They still support the
// device-code flow for Xbox Live sign-in without a client secret.
const DEVICE_CODE_URL: &str = "https://login.live.com/oauth20_connect.srf";
const TOKEN_URL: &str = "https://login.live.com/oauth20_token.srf";
const SCOPE: &str = "service::user.auth.xboxlive.com::MBI_SSL";

/// Device-code response shown to the user while logging in.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceCode {
    pub device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    #[serde(default)]
    pub expires_in: u64,
    #[serde(default)]
    pub interval: u64,
    #[serde(default)]
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct TokenResponse {
    #[serde(default)]
    access_token: String,
    #[serde(default)]
    refresh_token: String,
    #[serde(default)]
    expires_in: u64,
    #[serde(default)]
    error: Option<String>,
    #[serde(default)]
    error_description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MicrosoftProfile {
    pub id: String,
    pub name: String,
    pub access_token: String,
    pub refresh_token: String,
    pub expires_at: DateTime<Utc>,
    pub xuid: String,
}

pub struct MicrosoftAuth {
    client: reqwest::Client,
    client_id: String,
}

impl MicrosoftAuth {
    pub fn new(client_id: impl Into<String>) -> Self {
        Self {
            client: reqwest::Client::new(),
            client_id: client_id.into(),
        }
    }

    /// Starts the device-code flow. The caller shows `user_code` and
    /// `verification_uri` to the user and then calls [`poll_device_code`].
    pub async fn start_device_code(&self) -> Result<DeviceCode> {
        let response = self
            .client
            .post(DEVICE_CODE_URL)
            .form(&[
                ("client_id", self.client_id.as_str()),
                ("scope", SCOPE),
                ("response_type", "device_code"),
            ])
            .send()
            .await
            .map_err(|e| http_error("device code", e))?;

        if !response.status().is_success() {
            let text = response.text().await.unwrap_or_default();
            return Err(NexyError::MicrosoftAuth(format!(
                "No se pudo iniciar el flujo de dispositivo: {text}"
            )));
        }

        response
            .json()
            .await
            .map_err(|e| NexyError::MicrosoftAuth(format!("Respuesta inválida: {e}")))
    }

    /// Waits for the user to finish the device-code flow.
    ///
    /// Polls at the interval requested by Microsoft and returns the complete
    /// Minecraft session once the user authenticates.
    pub async fn poll_device_code(&self, device: &DeviceCode) -> Result<MicrosoftProfile> {
        let deadline = Utc::now() + Duration::seconds(device.expires_in as i64);
        let interval = Duration::seconds(device.interval.max(1) as i64)
            .to_std()
            .unwrap();

        loop {
            if Utc::now() > deadline {
                return Err(NexyError::MicrosoftAuth(
                    "El código de dispositivo caducó. Inicia sesión de nuevo.".into(),
                ));
            }

            tokio::time::sleep(interval).await;

            let response = self
                .client
                .post(TOKEN_URL)
                .form(&[
                    ("client_id", self.client_id.as_str()),
                    ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
                    ("device_code", device.device_code.as_str()),
                ])
                .send()
                .await
                .map_err(|e| http_error("device token", e))?;

            let token: TokenResponse = response
                .json()
                .await
                .map_err(|e| NexyError::MicrosoftAuth(format!("Respuesta inválida: {e}")))?;

            if let Some(error) = token.error.as_deref() {
                match error {
                    "authorization_pending" => continue,
                    "slow_down" => {
                        tokio::time::sleep(interval).await;
                        continue;
                    }
                    "expired_token" => {
                        return Err(NexyError::MicrosoftAuth(
                            "El código de dispositivo caducó.".into(),
                        ))
                    }
                    "access_denied" => {
                        return Err(NexyError::MicrosoftAuth(
                            "El usuario canceló el inicio de sesión.".into(),
                        ))
                    }
                    other => {
                        return Err(NexyError::MicrosoftAuth(format!(
                            "{other}: {}",
                            token.error_description.unwrap_or_default()
                        )))
                    }
                }
            }

            let expires_at = Utc::now() + Duration::seconds(token.expires_in as i64);
            return self
                .complete_login(&token.access_token, &token.refresh_token, expires_at)
                .await;
        }
    }

    /// Refreshes an expired session without user interaction.
    pub async fn refresh(&self, refresh_token: &str) -> Result<MicrosoftProfile> {
        let response = self
            .client
            .post(TOKEN_URL)
            .form(&[
                ("client_id", self.client_id.as_str()),
                ("grant_type", "refresh_token"),
                ("refresh_token", refresh_token),
                ("scope", SCOPE),
            ])
            .send()
            .await
            .map_err(|e| http_error("refresh", e))?;

        let token: TokenResponse = response
            .json()
            .await
            .map_err(|e| NexyError::MicrosoftAuth(format!("Respuesta inválida: {e}")))?;

        if let Some(error) = token.error {
            return Err(NexyError::MicrosoftAuth(format!(
                "No se pudo renovar la sesión: {error} {}",
                token.error_description.unwrap_or_default()
            )));
        }

        let expires_at = Utc::now() + Duration::seconds(token.expires_in as i64);
        self.complete_login(&token.access_token, &token.refresh_token, expires_at)
            .await
    }

    /// Converts a Microsoft access token into a Minecraft session.
    async fn complete_login(
        &self,
        ms_access_token: &str,
        ms_refresh_token: &str,
        expires_at: DateTime<Utc>,
    ) -> Result<MicrosoftProfile> {
        let (xbl_token, user_hash) = self.xbox_live_auth(ms_access_token).await?;
        let (xsts_token, xuid) = self.xsts_auth(&xbl_token).await?;
        let mc_token = self.minecraft_login(&xsts_token, &user_hash).await?;
        let profile = self.minecraft_profile(&mc_token).await?;

        Ok(MicrosoftProfile {
            id: profile.0,
            name: profile.1,
            access_token: mc_token,
            refresh_token: ms_refresh_token.to_string(),
            expires_at,
            xuid,
        })
    }

    async fn xbox_live_auth(&self, access_token: &str) -> Result<(String, String)> {
        #[derive(Serialize)]
        struct Properties<'a> {
            #[serde(rename = "AuthMethod")]
            auth_method: &'a str,
            #[serde(rename = "SiteName")]
            site_name: &'a str,
            #[serde(rename = "RpsTicket")]
            rps_ticket: String,
        }
        #[derive(Serialize)]
        struct Payload<'a> {
            #[serde(rename = "Properties")]
            properties: Properties<'a>,
            #[serde(rename = "RelyingParty")]
            relying_party: &'a str,
            #[serde(rename = "TokenType")]
            token_type: &'a str,
        }

        let payload = Payload {
            properties: Properties {
                auth_method: "RPS",
                site_name: "user.auth.xboxlive.com",
                rps_ticket: format!("d={access_token}"),
            },
            relying_party: "http://auth.xboxlive.com",
            token_type: "JWT",
        };

        let response = self
            .client
            .post(xbox::USER_AUTH_URL)
            .header("Accept", "application/json")
            .json(&payload)
            .send()
            .await
            .map_err(|e| http_error("xbox live", e))?;

        if !response.status().is_success() {
            return Err(NexyError::MicrosoftAuth(
                "Xbox Live rechazó el token de Microsoft.".into(),
            ));
        }

        let value: serde_json::Value = response
            .json()
            .await
            .map_err(|e| NexyError::MicrosoftAuth(format!("Respuesta inválida: {e}")))?;

        let token = value["Token"]
            .as_str()
            .ok_or_else(|| NexyError::MicrosoftAuth("Xbox Live sin token.".into()))?
            .to_string();
        let hash = value["DisplayClaims"]["xui"][0]["uhs"]
            .as_str()
            .ok_or_else(|| NexyError::MicrosoftAuth("Xbox Live sin hash de usuario.".into()))?
            .to_string();

        Ok((token, hash))
    }

    async fn xsts_auth(&self, xbl_token: &str) -> Result<(String, String)> {
        let payload = serde_json::json!({
            "Properties": { "SandboxId": "RETAIL", "UserTokens": [xbl_token] },
            "RelyingParty": "rp://api.minecraftservices.com/",
            "TokenType": "JWT"
        });

        let response = self
            .client
            .post(xbox::XSTS_AUTH_URL)
            .header("Accept", "application/json")
            .json(&payload)
            .send()
            .await
            .map_err(|e| http_error("xsts", e))?;

        let status = response.status();
        let value: serde_json::Value = response
            .json()
            .await
            .map_err(|e| NexyError::MicrosoftAuth(format!("Respuesta inválida: {e}")))?;

        if !status.is_success() {
            let xerr = value["XErr"].as_u64().unwrap_or(0);
            let message = match xerr {
                2148916233 => "Esta cuenta de Microsoft no tiene una cuenta de Xbox.",
                2148916235 => "Xbox Live no está disponible en tu país.",
                2148916238 => "La cuenta es de un menor y necesita aprobación familiar.",
                _ => "XSTS rechazó la autenticación.",
            };
            return Err(NexyError::MicrosoftAuth(message.to_string()));
        }

        let token = value["Token"]
            .as_str()
            .ok_or_else(|| NexyError::MicrosoftAuth("XSTS sin token.".into()))?
            .to_string();
        let xuid = value["DisplayClaims"]["xui"][0]["xid"]
            .as_str()
            .unwrap_or_default()
            .to_string();

        Ok((token, xuid))
    }

    async fn minecraft_login(&self, xsts_token: &str, user_hash: &str) -> Result<String> {
        let payload = serde_json::json!({
            "identityToken": format!("XBL3.0 x={user_hash};{xsts_token}")
        });

        let response = self
            .client
            .post(mc_endpoints::LOGIN_URL)
            .json(&payload)
            .send()
            .await
            .map_err(|e| http_error("minecraft login", e))?;

        if !response.status().is_success() {
            return Err(NexyError::MicrosoftAuth(
                "Minecraft rechazó la sesión de Xbox Live.".into(),
            ));
        }

        let value: serde_json::Value = response
            .json()
            .await
            .map_err(|e| NexyError::MicrosoftAuth(format!("Respuesta inválida: {e}")))?;

        value["access_token"]
            .as_str()
            .map(str::to_string)
            .ok_or_else(|| NexyError::MicrosoftAuth("Minecraft sin token de acceso.".into()))
    }

    async fn minecraft_profile(&self, access_token: &str) -> Result<(String, String)> {
        let response = self
            .client
            .get(mc_endpoints::PROFILE_URL)
            .bearer_auth(access_token)
            .send()
            .await
            .map_err(|e| http_error("minecraft profile", e))?;

        if response.status() == reqwest::StatusCode::NOT_FOUND {
            return Err(NexyError::MicrosoftAuth(
                "Esta cuenta no tiene Minecraft Java Edition.".into(),
            ));
        }

        if !response.status().is_success() {
            return Err(NexyError::MicrosoftAuth(
                "No se pudo leer el perfil de Minecraft.".into(),
            ));
        }

        let value: serde_json::Value = response
            .json()
            .await
            .map_err(|e| NexyError::MicrosoftAuth(format!("Respuesta inválida: {e}")))?;

        let id = value["id"]
            .as_str()
            .ok_or_else(|| NexyError::MicrosoftAuth("Perfil sin id.".into()))?
            .to_string();
        let name = value["name"]
            .as_str()
            .ok_or_else(|| NexyError::MicrosoftAuth("Perfil sin nombre.".into()))?
            .to_string();

        Ok((id, name))
    }
}

impl MicrosoftProfile {
    /// Converts the login result into a stored account.
    pub fn into_account(self) -> MicrosoftAccount {
        let now = Utc::now();
        MicrosoftAccount {
            id: Uuid::new_v4(),
            name: self.name,
            uuid: self.id,
            xuid: self.xuid,
            access_token: self.access_token,
            refresh_token: self.refresh_token,
            expires_at: self.expires_at,
            session_active: true,
            created_at: now,
            last_used: now,
        }
    }
}

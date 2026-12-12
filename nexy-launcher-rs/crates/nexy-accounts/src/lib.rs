//! Account authentication for NexyLauncher.
//!
//! Implements the Microsoft OAuth device-code flow, the Xbox Live / XSTS
//! handshake and the Minecraft services login, plus offline accounts.

pub mod microsoft;
pub mod offline;
pub mod session;

pub use microsoft::{DeviceCode, MicrosoftAuth, MicrosoftProfile};
pub use offline::offline_uuid;
pub use session::MinecraftSession;

use nexy_core::error::NexyError;

/// Default public client id used for device-code login.
///
/// This is a public Live Connect client: the device-code flow needs no secret,
/// and the legacy `login.live.com` endpoints still accept it for Xbox Live
/// sign-in. The modern `login.microsoftonline.com/consumers` endpoint rejects
/// ids that are not registered in the project owner's tenant (`AADSTS700016`).
pub const DEFAULT_CLIENT_ID: &str = "00000000402b5328";

/// Maps a transport failure to the launcher error type.
pub(crate) fn http_error(context: &str, error: reqwest::Error) -> NexyError {
    NexyError::Http(format!("{context}: {error}"))
}

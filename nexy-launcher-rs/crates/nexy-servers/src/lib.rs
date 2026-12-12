//! Server management for NexyLauncher.
//!
//! * [`ping`] implements the modern Server List Ping protocol (1.7+).
//! * [`favorites`] persists the user's server list.
//! * [`local`] creates and runs a vanilla server on the machine.

pub mod favorites;
pub mod local;
pub mod ping;

pub use favorites::FavoriteStore;
pub use local::{LocalServerConfig, LocalServerManager, LocalServerState};
pub use ping::{ping, ping_server, PingResult};

use nexy_core::error::NexyError;

/// Maps a transport failure to the launcher error type.
pub(crate) fn io_error(context: &str, error: std::io::Error) -> NexyError {
    NexyError::Other(format!("{context}: {error}"))
}

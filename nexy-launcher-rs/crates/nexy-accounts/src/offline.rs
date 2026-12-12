//! Offline accounts.

pub use nexy_core::account::offline_uuid;
use nexy_core::account::OfflineAccount;
use uuid::Uuid;

/// Validates a Minecraft username: 3-16 chars, letters, digits and underscore.
pub fn sanitize_username(name: &str) -> Option<String> {
    let trimmed = name.trim();
    if !(3..=16).contains(&trimmed.len()) {
        return None;
    }
    if !trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        return None;
    }
    Some(trimmed.to_string())
}

/// Creates an offline account with its deterministic UUID stored alongside.
pub fn create_offline(name: &str) -> Option<(OfflineAccount, Uuid)> {
    let clean = sanitize_username(name)?;
    Some((OfflineAccount::new(clean.clone()), offline_uuid(&clean)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uuid_is_deterministic() {
        assert_eq!(offline_uuid("Notch"), offline_uuid("Notch"));
        assert_ne!(offline_uuid("Notch"), offline_uuid("Jeb"));
    }

    #[test]
    fn username_rules() {
        assert!(sanitize_username("Steve").is_some());
        assert!(sanitize_username("ab").is_none());
        assert!(sanitize_username("bad name").is_none());
        assert!(sanitize_username("12345678901234567").is_none());
    }
}

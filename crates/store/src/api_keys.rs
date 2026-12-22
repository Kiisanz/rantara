//! API key format and hashing: `rnt_<prefix>_<secret>`.
//!
//! The prefix (12 hex chars) is public and indexes the client; the secret (64 hex chars, from two
//! random UUIDv4s, 244 random bits) never leaves the issuing command. Keys are random and long,
//! so a plain SHA-256 digest is sufficient; slow password hashes are for low-entropy secrets.

use sha2::{Digest, Sha256};
use uuid::Uuid;

const SCHEME: &str = "rnt";
const PREFIX_LEN: usize = 12;
const SECRET_LEN: usize = 64;

/// A newly issued key. `plaintext` must be shown to the operator once and never stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IssuedApiKey {
    pub prefix: String,
    pub plaintext: String,
    pub sha256: String,
}

impl IssuedApiKey {
    pub fn generate() -> Self {
        let prefix = Uuid::new_v4().simple().to_string()[..PREFIX_LEN].to_string();
        let secret = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
        let plaintext = format!("{SCHEME}_{prefix}_{secret}");
        Self {
            sha256: digest(&plaintext),
            prefix,
            plaintext,
        }
    }
}

/// The public prefix of a well-formed key, or `None` when the key cannot be one of ours.
pub fn key_prefix(key: &str) -> Option<&str> {
    let mut parts = key.splitn(3, '_');
    let (scheme, prefix, secret) = (parts.next()?, parts.next()?, parts.next()?);
    let hex = |s: &str| {
        s.bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
    };
    (scheme == SCHEME
        && prefix.len() == PREFIX_LEN
        && secret.len() == SECRET_LEN
        && hex(prefix)
        && hex(secret))
    .then_some(prefix)
}

/// Hex SHA-256 of a key.
pub fn digest(key: &str) -> String {
    Sha256::digest(key.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Whether `key` matches `stored_sha256`, compared in constant time.
pub fn matches(key: &str, stored_sha256: &str) -> bool {
    let computed = digest(key);
    let (a, b) = (computed.as_bytes(), stored_sha256.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let diff = a.iter().zip(b).fold(0_u8, |acc, (x, y)| acc | (x ^ y));
    std::hint::black_box(diff) == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn issued_key_round_trips() {
        let key = IssuedApiKey::generate();
        assert_eq!(key_prefix(&key.plaintext), Some(key.prefix.as_str()));
        assert!(matches(&key.plaintext, &key.sha256));
        assert_eq!(key.plaintext.len(), 3 + 1 + PREFIX_LEN + 1 + SECRET_LEN);
    }

    #[test]
    fn rejects_malformed_and_wrong_keys() {
        let key = IssuedApiKey::generate();
        let other = IssuedApiKey::generate();
        assert!(!matches(&other.plaintext, &key.sha256));
        assert_eq!(key_prefix("rnt_short_abc"), None);
        assert_eq!(key_prefix(&key.plaintext.replace("rnt_", "xyz_")), None);
        assert_eq!(key_prefix(&key.plaintext.to_uppercase()), None);
        assert_eq!(key_prefix(""), None);
    }

    #[test]
    fn keys_are_unique() {
        assert_ne!(
            IssuedApiKey::generate().plaintext,
            IssuedApiKey::generate().plaintext
        );
    }
}

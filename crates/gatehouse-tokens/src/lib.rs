//! Per-client bearer token store: one salted SHA-256 hash per client,
//! owner-only atomic file, prefixes only in output. Phase 1 loads and
//! validates the store and verifies tokens; the token CLI (mint,
//! rotate, revoke, list, status) lands in Phase 2.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use webstack_core::constant_time_eq;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TokenEntry {
    pub client: String,
    pub label: String,
    pub prefix: String,
    pub salt: String,
    pub hash: String,
    #[serde(rename = "createdAt")]
    pub created_at: String,
    #[serde(rename = "lastUsedAt")]
    pub last_used_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TokenStore {
    pub v: u32,
    pub tokens: Vec<TokenEntry>,
}

impl Default for TokenStore {
    fn default() -> Self {
        Self {
            v: 1,
            tokens: Vec::new(),
        }
    }
}

impl TokenStore {
    /// Load the store at `path`. A missing store starts empty; the first
    /// token mint creates it. Unknown fields, duplicate client ids, and
    /// a store that is not owner-only on Unix are errors.
    pub fn load(path: &Path) -> Result<Self, String> {
        let text = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Self::default())
            }
            Err(e) => return Err(format!("cannot read token store {}: {e}", path.display())),
        };
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if let Ok(meta) = std::fs::metadata(path) {
                if meta.permissions().mode() & 0o077 != 0 {
                    return Err(format!(
                        "token store {} is group or world accessible (mode {:o})",
                        path.display(),
                        meta.permissions().mode() & 0o777
                    ));
                }
            }
        }
        let store: TokenStore = serde_json::from_str(&text)
            .map_err(|e| format!("token store {} is invalid: {e}", path.display()))?;
        if store.v != 1 {
            return Err(format!("token store {} has unknown version {}", path.display(), store.v));
        }
        let mut seen = std::collections::HashSet::new();
        for entry in &store.tokens {
            if !seen.insert(entry.client.clone()) {
                return Err(format!(
                    "token store {} has a duplicate client {}",
                    path.display(),
                    entry.client
                ));
            }
        }
        Ok(store)
    }

    pub fn entry_for_client(&self, client: &str) -> Option<&TokenEntry> {
        self.tokens.iter().find(|e| e.client == client)
    }

    pub fn clients(&self) -> usize {
        self.tokens.len()
    }
}

pub fn store_path(root: &Path, file: &str) -> PathBuf {
    root.join(file)
}

/// Map a raw bearer token to its client id. The token is `gh_` plus 32
/// lowercase hex characters; the hash is SHA-256 over the 16 salt bytes
/// followed by the UTF-8 token string, compared in constant time.
pub fn verify_token(store: &TokenStore, raw: &str) -> Option<String> {
    if !is_token_shape(raw) {
        return None;
    }
    let prefix = &raw[..11.min(raw.len())];
    let entry = store.tokens.iter().find(|e| e.prefix == prefix)?;
    let salt = decode_hex(&entry.salt)?;
    if salt.len() != 16 {
        return None;
    }
    let mut hasher = Sha256::new();
    hasher.update(&salt);
    hasher.update(raw.as_bytes());
    let digest = hasher.finalize();
    let given = webstack_core::hex(&digest);
    if constant_time_eq(given.as_bytes(), entry.hash.as_bytes()) {
        Some(entry.client.clone())
    } else {
        None
    }
}

pub fn is_token_shape(raw: &str) -> bool {
    raw.len() == 35
        && raw.starts_with("gh_")
        && raw[3..]
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

pub fn token_prefix(raw: &str) -> String {
    raw.chars().take(11).collect()
}

fn decode_hex(text: &str) -> Option<Vec<u8>> {
    if text.len() % 2 != 0 || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut out = Vec::with_capacity(text.len() / 2);
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let hi = (bytes[i] as char).to_digit(16)? as u8;
        let lo = (bytes[i + 1] as char).to_digit(16)? as u8;
        out.push((hi << 4) | lo);
        i += 2;
    }
    Some(out)
}

/// Hash a raw token under a hex salt, for store writes and tests.
pub fn hash_token(raw: &str, salt_hex: &str) -> Option<String> {
    let salt = decode_hex(salt_hex)?;
    let mut hasher = Sha256::new();
    hasher.update(&salt);
    hasher.update(raw.as_bytes());
    Some(webstack_core::hex(&hasher.finalize()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_store() -> TokenStore {
        let raw = "gh_0123456789abcdef0123456789abcdef";
        let salt = "000102030405060708090a0b0c0d0e0f";
        TokenStore {
            v: 1,
            tokens: vec![TokenEntry {
                client: "local".to_string(),
                label: "test".to_string(),
                prefix: token_prefix(raw),
                salt: salt.to_string(),
                hash: hash_token(raw, salt).unwrap(),
                created_at: "2026-01-01T00:00:00.000Z".to_string(),
                last_used_at: None,
            }],
        }
    }

    #[test]
    fn valid_token_maps_to_client_and_others_do_not() {
        let store = sample_store();
        assert_eq!(
            verify_token(&store, "gh_0123456789abcdef0123456789abcdef").as_deref(),
            Some("local")
        );
        assert_eq!(verify_token(&store, "gh_0123456789abcdef0123456789abcde0"), None);
        assert_eq!(verify_token(&store, "gh_short"), None);
        assert_eq!(verify_token(&store, ""), None);
    }

    #[test]
    fn duplicate_clients_fail_and_missing_store_is_empty() {
        let dir = std::env::temp_dir().join(format!("gh-tokens-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let missing = dir.join("tokens.json");
        assert_eq!(TokenStore::load(&missing).unwrap().clients(), 0);
        let mut store = sample_store();
        store.tokens.push(store.tokens[0].clone());
        let path = dir.join("dup.json");
        std::fs::write(&path, serde_json::to_string(&store).unwrap()).unwrap();
        assert!(TokenStore::load(&path).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

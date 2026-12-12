//! Per-client bearer token store: one salted SHA-256 hash per client,
//! owner-only atomic file, prefixes only in output. The store loads,
//! validates, verifies tokens, and applies the mint, rotate, and
//! revoke writes the token CLI drives (spec 03 section 5).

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

    /// Write the store through a temp sibling and a rename, owner-only
    /// on Unix. The parent directory is created when missing, so the
    /// first mint creates the store.
    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() && !parent.exists() {
                webstack_core::create_dir_private(parent).map_err(|e| {
                    format!("cannot create token store directory {}: {e}", parent.display())
                })?;
            }
        }
        let text = serde_json::to_string_pretty(self)
            .map_err(|e| format!("cannot encode token store: {e}"))?;
        webstack_core::write_atomic(path, format!("{text}\n").as_bytes())
            .map_err(|e| format!("cannot write token store {}: {e}", path.display()))
    }

    /// Mint a new token for a client that has none. Returns the raw
    /// token (printed once by the CLI) and the stored entry. A client
    /// that already has a token is a conflict; use rotate.
    pub fn mint_new(
        &mut self,
        client: &str,
        label: &str,
        now_iso: &str,
    ) -> Result<(String, TokenEntry), TokenOpError> {
        if !valid_client_id(client) {
            return Err(TokenOpError::Invalid(format!("{client} is not a valid client id")));
        }
        if self.entry_for_client(client).is_some() {
            return Err(TokenOpError::Conflict(format!(
                "client {client} already has a token; use rotate"
            )));
        }
        let (raw, entry) = make_entry(client, label, now_iso)?;
        self.tokens.push(entry.clone());
        Ok((raw, entry))
    }

    /// Rotate a client's token: new raw token and salt replace the
    /// entry, keeping its label; the old token fails at once.
    pub fn rotate_new(
        &mut self,
        client: &str,
        now_iso: &str,
    ) -> Result<(String, TokenEntry), TokenOpError> {
        if !valid_client_id(client) {
            return Err(TokenOpError::Invalid(format!("{client} is not a valid client id")));
        }
        let Some(index) = self.tokens.iter().position(|e| e.client == client) else {
            return Err(TokenOpError::NotFound(format!("client {client} has no token")));
        };
        let label = self.tokens[index].label.clone();
        let (raw, entry) = make_entry(client, &label, now_iso)?;
        self.tokens[index] = entry.clone();
        Ok((raw, entry))
    }

    /// Revoke a client's token by deleting its entry.
    pub fn revoke(&mut self, client: &str) -> Result<(), TokenOpError> {
        if !valid_client_id(client) {
            return Err(TokenOpError::Invalid(format!("{client} is not a valid client id")));
        }
        let Some(index) = self.tokens.iter().position(|e| e.client == client) else {
            return Err(TokenOpError::NotFound(format!("client {client} has no token")));
        };
        self.tokens.remove(index);
        Ok(())
    }

    /// Copy last-used stamps from a running process store into this
    /// store where client and prefix still match. The stop-time flush
    /// merges instead of replacing the file, so a CLI write made after
    /// the running store was loaded is never overwritten.
    pub fn merge_last_used(&mut self, used: &TokenStore) {
        for entry in &mut self.tokens {
            if let Some(other) = used
                .tokens
                .iter()
                .find(|o| o.client == entry.client && o.prefix == entry.prefix)
            {
                if other.last_used_at.is_some() {
                    entry.last_used_at = other.last_used_at.clone();
                }
            }
        }
    }
}

/// Why a token write was refused. The CLI maps these to its exit
/// table: conflict and invalid input are refused writes, a missing
/// client is not found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenOpError {
    Conflict(String),
    NotFound(String),
    Invalid(String),
}

impl std::fmt::Display for TokenOpError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TokenOpError::Conflict(m) | TokenOpError::NotFound(m) | TokenOpError::Invalid(m) => {
                write!(f, "{m}")
            }
        }
    }
}

impl std::error::Error for TokenOpError {}

/// A client id is `^[a-z0-9][a-z0-9_-]{0,63}$` (spec 03 section 5).
pub fn valid_client_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id.bytes()
            .next()
            .map(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
            .unwrap_or(false)
        && id.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

fn make_entry(
    client: &str,
    label: &str,
    now_iso: &str,
) -> Result<(String, TokenEntry), TokenOpError> {
    let raw = format!(
        "gh_{}",
        webstack_core::random_hex(16).map_err(TokenOpError::Invalid)?
    );
    let salt = webstack_core::random_hex(16).map_err(TokenOpError::Invalid)?;
    let hash = hash_token(&raw, &salt).ok_or_else(|| TokenOpError::Invalid("salt encode".into()))?;
    Ok((
        raw.clone(),
        TokenEntry {
            client: client.to_string(),
            label: label.to_string(),
            prefix: token_prefix(&raw),
            salt,
            hash,
            created_at: now_iso.to_string(),
            last_used_at: None,
        },
    ))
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

    #[test]
    fn mint_rotate_revoke_and_save_round_trip() {
        let dir = std::env::temp_dir().join(format!("gh-tokens-write-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("tokens.json");
        let mut store = TokenStore::default();
        let (raw, entry) = store
            .mint_new("local", "test", "2026-01-01T00:00:00.000Z")
            .unwrap();
        assert!(is_token_shape(&raw));
        assert_eq!(entry.prefix, token_prefix(&raw));
        assert_eq!(verify_token(&store, &raw).as_deref(), Some("local"));
        assert!(matches!(
            store.mint_new("local", "", "2026-01-01T00:00:00.000Z"),
            Err(TokenOpError::Conflict(_))
        ));
        assert!(matches!(
            store.mint_new("Bad Client", "", "2026-01-01T00:00:00.000Z"),
            Err(TokenOpError::Invalid(_))
        ));
        store.save(&path).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains(&raw), "store file must hold no raw token");
        assert_eq!(TokenStore::load(&path).unwrap().clients(), 1);

        let (raw2, entry2) = store.rotate_new("local", "2026-01-02T00:00:00.000Z").unwrap();
        assert_eq!(entry2.label, "test");
        assert_eq!(verify_token(&store, &raw), None);
        assert_eq!(verify_token(&store, &raw2).as_deref(), Some("local"));
        assert!(matches!(
            store.rotate_new("ghost", "2026-01-02T00:00:00.000Z"),
            Err(TokenOpError::NotFound(_))
        ));

        // The stop-time merge moves last-used stamps only where the
        // prefix still matches: a rotated entry keeps a null stamp.
        let mut used = store.clone();
        used.tokens[0].last_used_at = Some("2026-01-03T00:00:00.000Z".to_string());
        let mut file_store = store.clone();
        file_store.merge_last_used(&used);
        assert_eq!(
            file_store.tokens[0].last_used_at.as_deref(),
            Some("2026-01-03T00:00:00.000Z")
        );
        let (raw3, _) = file_store.rotate_new("local", "2026-01-04T00:00:00.000Z").unwrap();
        file_store.merge_last_used(&used);
        assert_eq!(file_store.tokens[0].last_used_at, None);
        assert_eq!(verify_token(&file_store, &raw3).as_deref(), Some("local"));

        store.revoke("local").unwrap();
        assert_eq!(store.clients(), 0);
        assert!(matches!(
            store.revoke("local"),
            Err(TokenOpError::NotFound(_))
        ));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

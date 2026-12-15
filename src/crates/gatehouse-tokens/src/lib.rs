//! Per-client bearer token store: one salted SHA-256 hash per client,
//! owner-only atomic file, prefixes only in output. The store loads,
//! validates, verifies tokens, and applies the mint, rotate, and
//! revoke writes the token CLI drives (spec 03 section 5).

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};
use webstack_core::constant_time_eq;

/// Exclusive lock guard for a token store path. The lock is held on a
/// sibling `<store>.lock` file so an atomic rename of the store never
/// changes the locked file. Dropping the guard releases the lock.
pub struct StoreLock {
    file: File,
}

impl StoreLock {
    pub fn acquire(path: &Path) -> Result<Self, String> {
        let lock_path = lock_path_for(path);
        if let Some(parent) = lock_path.parent() {
            if !parent.as_os_str().is_empty() && !parent.exists() {
                webstack_core::create_dir_private(parent).map_err(|e| {
                    format!(
                        "cannot create token store directory {}: {e}",
                        parent.display()
                    )
                })?;
            }
        }
        let mut opts = OpenOptions::new();
        opts.read(true).write(true).create(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let file = opts.open(&lock_path).map_err(|e| {
            format!(
                "cannot open token store lock {}: {e}",
                lock_path.display()
            )
        })?;
        file.lock().map_err(|e| {
            format!("cannot lock token store {}: {e}", lock_path.display())
        })?;
        Ok(Self { file })
    }
}

impl Drop for StoreLock {
    fn drop(&mut self) {
        let _ = self.file.unlock();
    }
}

fn lock_path_for(path: &Path) -> PathBuf {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "tokens".to_string());
    path.with_file_name(format!("{name}.lock"))
}

/// Re-read the store under the store lock, apply only last-used stamps
/// to entries that still exist with the same client and prefix, and
/// save. A concurrent mint, rotate or revoke that landed before the
/// lock is preserved because the file is loaded fresh under the lock.
pub fn apply_last_used(path: &Path, used: &TokenStore) -> Result<(), String> {
    let _lock = StoreLock::acquire(path)?;
    let mut store = TokenStore::load(path)?;
    store.merge_last_used(used);
    store.save(path)
}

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
    /// first mint creates the store. A load-modify-save caller must hold
    /// `StoreLock` for the store path across load and save.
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
    /// reloads under the store lock and merges instead of replacing the
    /// file, so a concurrent CLI write is never overwritten and no entry
    /// is added or removed by a stamp merge.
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

    #[test]
    fn store_lock_serializes_writers_and_last_used_preserves_writes() {
        use std::sync::mpsc;
        use std::time::Duration;
        let dir = std::env::temp_dir().join(format!("gh-tokens-lock-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("tokens.json");
        {
            let _lock = StoreLock::acquire(&path).unwrap();
            let mut store = TokenStore::default();
            store
                .mint_new("local", "test", "2026-01-01T00:00:00.000Z")
                .unwrap();
            store.save(&path).unwrap();
        }
        // Hold the lock while a second writer tries to mint: it must wait
        // and then reload the store under the lock so neither write is lost.
        let held = StoreLock::acquire(&path).unwrap();
        let worker_path = path.clone();
        let (tx, rx) = mpsc::channel();
        let worker = std::thread::spawn(move || {
            let result = (|| -> Result<(), String> {
                let _lock = StoreLock::acquire(&worker_path)?;
                let mut store = TokenStore::load(&worker_path)?;
                store
                    .mint_new("worker", "test", "2026-01-01T00:00:01.000Z")
                    .map_err(|e| e.to_string())?;
                store.save(&worker_path)
            })();
            let _ = tx.send(result);
        });
        std::thread::sleep(Duration::from_millis(150));
        assert!(
            matches!(rx.try_recv(), Err(mpsc::TryRecvError::Empty)),
            "second writer must wait for the store lock"
        );
        let mut store = TokenStore::load(&path).unwrap();
        store
            .mint_new("main", "test", "2026-01-01T00:00:02.000Z")
            .unwrap();
        store.save(&path).unwrap();
        drop(held);
        rx.recv_timeout(Duration::from_secs(5))
            .unwrap()
            .unwrap();
        worker.join().unwrap();
        let store = TokenStore::load(&path).unwrap();
        assert!(store.entry_for_client("local").is_some());
        assert!(store.entry_for_client("main").is_some());
        assert!(store.entry_for_client("worker").is_some());

        // Memory stamps include a ghost entry that must not be added.
        let mut memory = store.clone();
        memory
            .tokens
            .iter_mut()
            .find(|e| e.client == "local")
            .unwrap()
            .last_used_at = Some("2026-01-02T00:00:00.000Z".to_string());
        memory
            .mint_new("ghost", "test", "2026-01-02T00:00:00.000Z")
            .unwrap();
        // A CLI write under the lock rotates local and revokes worker.
        {
            let _lock = StoreLock::acquire(&path).unwrap();
            let mut disk = TokenStore::load(&path).unwrap();
            disk.rotate_new("local", "2026-01-03T00:00:00.000Z").unwrap();
            disk.revoke("worker").unwrap();
            disk.save(&path).unwrap();
        }
        apply_last_used(&path, &memory).unwrap();
        let merged = TokenStore::load(&path).unwrap();
        assert!(merged.entry_for_client("main").is_some());
        assert!(merged.entry_for_client("worker").is_none());
        assert!(merged.entry_for_client("ghost").is_none());
        let local = merged.entry_for_client("local").unwrap();
        let memory_local = memory.entry_for_client("local").unwrap();
        assert_ne!(local.prefix, memory_local.prefix);
        assert_eq!(local.last_used_at, None);

        // A stamp on a surviving matching entry is applied.
        let mut stamped = merged.clone();
        stamped
            .tokens
            .iter_mut()
            .find(|e| e.client == "main")
            .unwrap()
            .last_used_at = Some("2026-01-04T00:00:00.000Z".to_string());
        apply_last_used(&path, &stamped).unwrap();
        let final_store = TokenStore::load(&path).unwrap();
        assert_eq!(
            final_store
                .entry_for_client("main")
                .unwrap()
                .last_used_at
                .as_deref(),
            Some("2026-01-04T00:00:00.000Z")
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn concurrent_locked_mints_and_last_used_keep_every_entry() {
        let dir = std::env::temp_dir().join(format!("gh-tokens-conc-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("tokens.json");
        {
            let _lock = StoreLock::acquire(&path).unwrap();
            let mut store = TokenStore::default();
            store
                .mint_new("local", "test", "2026-01-01T00:00:00.000Z")
                .unwrap();
            store.save(&path).unwrap();
        }
        let mut handles = Vec::new();
        for worker in 0..4 {
            let path = path.clone();
            handles.push(std::thread::spawn(move || {
                for i in 0..8 {
                    let client = format!("c{worker}-{i}");
                    let _lock = StoreLock::acquire(&path).unwrap();
                    let mut store = TokenStore::load(&path).unwrap();
                    store
                        .mint_new(&client, "test", "2026-01-01T00:00:01.000Z")
                        .unwrap();
                    store.save(&path).unwrap();
                }
            }));
        }
        let flush_path = path.clone();
        let mut memory = {
            let _lock = StoreLock::acquire(&path).unwrap();
            TokenStore::load(&path).unwrap()
        };
        memory.tokens[0].last_used_at = Some("2026-01-05T00:00:00.000Z".to_string());
        handles.push(std::thread::spawn(move || {
            for _ in 0..16 {
                apply_last_used(&flush_path, &memory).unwrap();
            }
        }));
        for handle in handles {
            handle.join().unwrap();
        }
        let final_store = TokenStore::load(&path).unwrap();
        assert_eq!(final_store.clients(), 1 + 4 * 8);
        assert_eq!(
            final_store
                .entry_for_client("local")
                .unwrap()
                .last_used_at
                .as_deref(),
            Some("2026-01-05T00:00:00.000Z")
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}

//! Operator blocklist CLI and feed loading (spec 02 section 8).
//! Policy lives outside `config.json` in `blocklist.json` plus the
//! fetched feed texts under `blocklists/`. The running process never
//! fetches on a timer; fetches happen only inside the operator-run
//! `enable` and `update` verbs, over HTTPS only with redirects refused,
//! under a 16 MiB cap. A failed refresh keeps a prior feed text and its
//! index entry only when the prior text exists; a fresh enable that
//! fails saves no index entry and exits 3.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use webmoat_blocklist::{Blocklist, Stats};
use webstack_core::{now_iso, resolve_root, write_atomic};

pub const BIN: &str = "webmoat";
pub const LOCK_NAME: &str = "webmoat.lock";
const HOME_VAR: &str = "WEBMOAT_HOME";
const FEED_CAP: usize = 16 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FeedFormat {
    Easylist,
    Hosts,
}

impl FeedFormat {
    fn as_str(&self) -> &'static str {
        match self {
            FeedFormat::Easylist => "easylist",
            FeedFormat::Hosts => "hosts",
        }
    }

}

#[derive(Debug, Clone)]
pub struct Provider {
    pub name: &'static str,
    pub url: &'static str,
    pub licence: &'static str,
    pub description: &'static str,
    pub format: FeedFormat,
}

pub const PROVIDERS: &[Provider] = &[
    Provider {
        name: "easylist",
        url: "https://easylist.to/easylist/easylist.txt",
        licence: "GPLv3+ or CC BY-SA 3.0 (EasyList licence page)",
        description: "EasyList filter list, domain network rules",
        format: FeedFormat::Easylist,
    },
    Provider {
        name: "easyprivacy",
        url: "https://easylist.to/easylist/easyprivacy.txt",
        licence: "GPLv3+ or CC BY-SA 3.0 (EasyList licence page)",
        description: "EasyPrivacy filter list, domain network rules",
        format: FeedFormat::Easylist,
    },
    Provider {
        name: "stevenblack",
        url: "https://raw.githubusercontent.com/StevenBlack/hosts/master/hosts",
        licence: "MIT licence (license.txt in the StevenBlack hosts repository)",
        description: "StevenBlack unified hosts file, adware and malware domains",
        format: FeedFormat::Hosts,
    },
    Provider {
        name: "hagezi-tif-medium",
        url: "https://raw.githubusercontent.com/hagezi/dns-blocklists/main/adblock/tif.medium.txt",
        licence: "GPL-3.0 licence for the lists (HaGeZi repository LICENSE)",
        description: "HaGeZi Threat Intelligence Feeds medium, malware phishing and C2 domains",
        format: FeedFormat::Easylist,
    },
    Provider {
        name: "peter-lowe",
        url: "https://pgl.yoyo.org/adservers/serverlist.php?hostformat=nohtml&mimetype=plaintext",
        licence: "pgl.yoyo.org terms; check before enabling",
        description: "Peter Lowe ad-server list, hosts format",
        format: FeedFormat::Hosts,
    },
];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FeedEntry {
    pub name: String,
    pub url: String,
    #[serde(default = "default_format")]
    pub format: String,
    #[serde(default)]
    pub file: String,
    #[serde(default)]
    pub entries: usize,
    #[serde(default)]
    pub hash_prefix: String,
    #[serde(default)]
    pub last_fetch_at: String,
    #[serde(default)]
    pub stats: StatsEntry,
}

fn default_format() -> String {
    "easylist".to_string()
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatsEntry {
    pub lines: usize,
    pub accepted: usize,
    pub skipped_exception: usize,
    pub skipped_cosmetic: usize,
    pub skipped_unsupported: usize,
    pub skipped_malformed: usize,
}

impl From<&Stats> for StatsEntry {
    fn from(stats: &Stats) -> Self {
        StatsEntry {
            lines: stats.lines,
            accepted: stats.accepted,
            skipped_exception: stats.skipped_exception,
            skipped_cosmetic: stats.skipped_cosmetic,
            skipped_unsupported: stats.skipped_unsupported,
            skipped_malformed: stats.skipped_malformed,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BlocklistIndex {
    pub v: u32,
    #[serde(default)]
    pub feeds: Vec<FeedEntry>,
}

pub fn index_path(root: &Path) -> PathBuf {
    root.join("blocklist.json")
}

pub fn feeds_dir(root: &Path) -> PathBuf {
    root.join("blocklists")
}

pub fn load_index(root: &Path) -> BlocklistIndex {
    let Ok(text) = std::fs::read_to_string(index_path(root)) else {
        return BlocklistIndex { v: 1, feeds: Vec::new() };
    };
    serde_json::from_str(&text).unwrap_or(BlocklistIndex {
        v: 1,
        feeds: Vec::new(),
    })
}

/// Build the matcher from the index and the stored feed texts. A
/// missing or unreadable feed contributes nothing (reload keeps the
/// previous snapshot when the caller replaces it only on success;
/// startup with a broken feed starts with what parses).
pub fn load_blocklist(root: &Path) -> Blocklist {
    let index = load_index(root);
    let mut list = Blocklist::new();
    for entry in &index.feeds {
        let path = feeds_dir(root).join(&entry.file);
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        match entry.format.as_str() {
            "hosts" => {
                list.add_hosts_text(&text);
            }
            _ => {
                list.add_easylist_text(&text);
            }
        }
    }
    list
}

fn save_index(root: &Path, index: &BlocklistIndex) -> Result<(), String> {
    let text = serde_json::to_string_pretty(index).map_err(|e| e.to_string())?;
    write_atomic(&index_path(root), text.as_bytes()).map_err(|e| e.to_string())
}

fn hash_prefix(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest[..4]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>()
}

fn feed_file_name(name: &str) -> String {
    let clean: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect();
    format!("{clean}.txt")
}

fn feed_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .map_err(|e| e.to_string())
}

async fn fetch_feed(url: &str) -> Result<String, String> {
    if !url.starts_with("https://") {
        return Err("feed address must be https".to_string());
    }
    let client = feed_client()?;
    fetch_feed_with(&client, url).await
}

async fn fetch_feed_with(client: &reqwest::Client, url: &str) -> Result<String, String> {
    let mut response = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("fetch failed: {e}"))?;
    if response.status().is_redirection() {
        return Err(format!("redirect refused (status {})", response.status().as_u16()));
    }
    if !response.status().is_success() {
        return Err(format!("fetch answered status {}", response.status().as_u16()));
    }
    let mut bytes: Vec<u8> = Vec::new();
    loop {
        match response.chunk().await {
            Ok(Some(chunk)) => {
                if bytes.len() + chunk.len() > FEED_CAP {
                    return Err("feed exceeds the 16 MiB cap".to_string());
                }
                bytes.extend_from_slice(&chunk);
            }
            Ok(None) => break,
            Err(e) => return Err(format!("fetch read failed: {e}")),
        }
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

fn parse_with(format: FeedFormat, text: &str) -> Stats {
    let mut list = Blocklist::new();
    match format {
        FeedFormat::Easylist => list.add_easylist_text(text),
        FeedFormat::Hosts => list.add_hosts_text(text),
    }
}

fn parse_feed(format: FeedFormat, text: &str) -> (FeedFormat, Stats) {
    let first = parse_with(format, text);
    if first.accepted > 0 {
        return (format, first);
    }
    let other = match format {
        FeedFormat::Easylist => FeedFormat::Hosts,
        FeedFormat::Hosts => FeedFormat::Easylist,
    };
    let second = parse_with(other, text);
    if second.accepted > first.accepted {
        (other, second)
    } else {
        (format, first)
    }
}

struct FeedOutcome {
    name: String,
    ok: bool,
    prior_kept: bool,
    message: String,
}

fn prior_feed_exists(root: &Path, entry: &FeedEntry) -> bool {
    std::fs::read_to_string(feeds_dir(root).join(&entry.file)).is_ok()
}

async fn refresh_feed(root: &Path, index: &mut BlocklistIndex, entry: &FeedEntry) -> FeedOutcome {
    let format = match entry.format.as_str() {
        "hosts" => FeedFormat::Hosts,
        _ => FeedFormat::Easylist,
    };
    let prior_exists = prior_feed_exists(root, entry);
    match fetch_feed(&entry.url).await {
        Ok(text) => apply_feed_text(root, index, entry, format, &text, prior_exists),
        Err(e) => FeedOutcome {
            name: entry.name.clone(),
            ok: false,
            prior_kept: prior_exists,
            message: e,
        },
    }
}

fn apply_feed_text(
    root: &Path,
    index: &mut BlocklistIndex,
    entry: &FeedEntry,
    format: FeedFormat,
    text: &str,
    prior_exists: bool,
) -> FeedOutcome {
    let (used_format, stats) = parse_feed(format, text);
    if stats.accepted == 0 {
        return FeedOutcome {
            name: entry.name.clone(),
            ok: false,
            prior_kept: prior_exists,
            message: "no domains parsed from the feed".to_string(),
        };
    }
    let file = entry.file.clone();
    let path = feeds_dir(root).join(&file);
    if let Err(e) = std::fs::create_dir_all(feeds_dir(root))
        .and_then(|()| write_atomic(&path, text.as_bytes()))
    {
        return FeedOutcome {
            name: entry.name.clone(),
            ok: false,
            prior_kept: prior_exists,
            message: format!("write failed: {e}"),
        };
    }
    let updated = FeedEntry {
        name: entry.name.clone(),
        url: entry.url.clone(),
        format: used_format.as_str().to_string(),
        file,
        entries: stats.accepted,
        hash_prefix: hash_prefix(text.as_bytes()),
        last_fetch_at: now_iso(),
        stats: StatsEntry::from(&stats),
    };
    if let Some(existing) = index.feeds.iter_mut().find(|f| f.name == entry.name) {
        *existing = updated;
    } else {
        index.feeds.push(updated);
    }
    FeedOutcome {
        name: entry.name.clone(),
        ok: true,
        prior_kept: false,
        message: format!(
            "entries={} lines={} unsupported={} malformed={}",
            stats.accepted, stats.lines, stats.skipped_unsupported, stats.skipped_malformed
        ),
    }
}

async fn refresh_entries(root: &Path, index: &mut BlocklistIndex, entries: &[FeedEntry]) -> i32 {
    let mut outcomes = Vec::new();
    for entry in entries {
        outcomes.push(refresh_feed(root, index, entry).await);
    }
    if outcomes.iter().any(|outcome| outcome.ok) && save_index(root, index).is_err() {
        eprintln!("FAIL write blocklist index");
        return 4;
    }
    let mut fatal = false;
    for outcome in &outcomes {
        if outcome.ok {
            println!("{} {}", outcome.name, outcome.message);
        } else {
            println!("FAIL {} {}", outcome.name, outcome.message);
            if !outcome.prior_kept {
                fatal = true;
            }
        }
    }
    if fatal {
        return 3;
    }
    best_effort_reload(root).await;
    0
}

async fn best_effort_reload(root: &Path) {
    match webstack_control::reload_instance(root, LOCK_NAME, BIN).await {
        0 => println!("reload: applied"),
        3 => println!("reload: skipped"),
        _ => println!("FAIL reload"),
    }
}

pub async fn run(args: &[String]) -> i32 {
    // args are everything after `webmoat blocklist`.
    let Some(verb) = args.first() else {
        eprintln!("usage: webmoat blocklist providers|enable|disable|update|status [--config <path>] [name ...]");
        return 2;
    };
    let mut config: Option<PathBuf> = None;
    let mut names: Vec<String> = Vec::new();
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--config" => {
                i += 1;
                let Some(value) = args.get(i) else {
                    eprintln!("usage: webmoat blocklist providers|enable|disable|update|status [--config <path>] [name ...]");
                    return 2;
                };
                config = Some(PathBuf::from(value));
            }
            other if other.starts_with("--") => {
                eprintln!("usage: webmoat blocklist providers|enable|disable|update|status [--config <path>] [name ...]");
                return 2;
            }
            other => names.push(other.to_string()),
        }
        i += 1;
    }
    let root = resolve_root(HOME_VAR, BIN, config.as_deref());
    match verb.as_str() {
        "providers" => {
            if !names.is_empty() {
                eprintln!("usage: webmoat blocklist providers");
                return 2;
            }
            for provider in PROVIDERS {
                println!(
                    "{} {} {} [{}] {}",
                    provider.name, provider.url, provider.licence, provider.format.as_str(),
                    provider.description
                );
            }
            0
        }
        "enable" => {
            if names.is_empty() {
                eprintln!("usage: webmoat blocklist enable <name>...");
                return 2;
            }
            let mut index = load_index(&root);
            let mut entries: Vec<FeedEntry> = Vec::new();
            for name in &names {
                if let Some(provider) = PROVIDERS.iter().find(|p| p.name == name) {
                    entries.push(FeedEntry {
                        name: provider.name.to_string(),
                        url: provider.url.to_string(),
                        format: provider.format.as_str().to_string(),
                        file: feed_file_name(provider.name),
                        entries: 0,
                        hash_prefix: String::new(),
                        last_fetch_at: String::new(),
                        stats: StatsEntry::default(),
                    });
                } else if let Some(existing) = index.feeds.iter().find(|f| &f.name == name) {
                    entries.push(existing.clone());
                } else {
                    eprintln!("FAIL {name}: unknown feed");
                    return 3;
                }
            }
            refresh_entries(&root, &mut index, &entries).await
        }
        "disable" => {
            if names.is_empty() {
                eprintln!("usage: webmoat blocklist disable <name>...");
                return 2;
            }
            let mut index = load_index(&root);
            for name in &names {
                index.feeds.retain(|f| &f.name != name);
                println!("disabled {name}");
            }
            if save_index(&root, &index).is_err() {
                eprintln!("FAIL write blocklist index");
                return 4;
            }
            best_effort_reload(&root).await;
            0
        }
        "update" => {
            if !names.is_empty() {
                eprintln!("usage: webmoat blocklist update");
                return 2;
            }
            let mut index = load_index(&root);
            if index.feeds.is_empty() {
                println!("blocklists none enabled");
                return 0;
            }
            let entries = index.feeds.clone();
            refresh_entries(&root, &mut index, &entries).await
        }
        "status" => {
            if !names.is_empty() {
                eprintln!("usage: webmoat blocklist status");
                return 2;
            }
            let index = load_index(&root);
            if index.feeds.is_empty() {
                println!("blocklists none enabled");
                return 0;
            }
            for feed in &index.feeds {
                println!(
                    "feed {} entries={} hash={} fetched={} skipped lines={} exception={} cosmetic={} unsupported={} malformed={}",
                    feed.name,
                    feed.entries,
                    feed.hash_prefix,
                    feed.last_fetch_at,
                    feed.stats.lines,
                    feed.stats.skipped_exception,
                    feed.stats.skipped_cosmetic,
                    feed.stats.skipped_unsupported,
                    feed.stats.skipped_malformed
                );
            }
            0
        }
        _ => {
            eprintln!("usage: webmoat blocklist providers|enable|disable|update|status [--config <path>] [name ...]");
            2
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn index_round_trip_and_loader() {
        let dir = std::env::temp_dir().join(format!("webmoat-blocklist-cli-{}", std::process::id()));
        std::fs::create_dir_all(feeds_dir(&dir)).unwrap();
        std::fs::write(
            feeds_dir(&dir).join("easylist.txt"),
            "||ads.example.com^\n||track.example.net$third-party\n",
        )
        .unwrap();
        let index = BlocklistIndex {
            v: 1,
            feeds: vec![FeedEntry {
                name: "easylist".to_string(),
                url: "https://easylist.to/easylist/easylist.txt".to_string(),
                format: "easylist".to_string(),
                file: "easylist.txt".to_string(),
                entries: 2,
                hash_prefix: "abcd1234".to_string(),
                last_fetch_at: "2026-01-01T00:00:00.000Z".to_string(),
                stats: StatsEntry::default(),
            }],
        };
        save_index(&dir, &index).unwrap();
        let loaded = load_blocklist(&dir);
        assert!(loaded.contains("ads.example.com"));
        assert!(loaded.contains("sub.track.example.net"));
        assert_eq!(load_index(&dir).feeds.len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn registry_uses_https_only() {
        for provider in PROVIDERS {
            assert!(provider.url.starts_with("https://"), "{}", provider.name);
            assert!(!provider.url.contains(' '));
        }
    }

    fn test_root(label: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "webmoat-blocklist-cli-{}-{label}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    fn test_entry(name: &str, url: &str, file: &str) -> FeedEntry {
        FeedEntry {
            name: name.to_string(),
            url: url.to_string(),
            format: "easylist".to_string(),
            file: file.to_string(),
            entries: 0,
            hash_prefix: String::new(),
            last_fetch_at: String::new(),
            stats: StatsEntry::default(),
        }
    }

    #[tokio::test]
    async fn fetch_feed_refuses_redirects() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::sync::Arc;
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let err = fetch_feed("http://127.0.0.1:1/feed").await.unwrap_err();
        assert_eq!(err, "feed address must be https");

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let hits = Arc::new(AtomicUsize::new(0));
        let server_hits = hits.clone();
        let server = tokio::spawn(async move {
            loop {
                let Ok((mut socket, _)) = listener.accept().await else {
                    break;
                };
                server_hits.fetch_add(1, Ordering::SeqCst);
                let mut request = [0u8; 1024];
                let _ = socket.read(&mut request).await;
                let response = format!(
                    "HTTP/1.1 302 Found\r\nLocation: http://{addr}/downgraded\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                );
                let _ = socket.write_all(response.as_bytes()).await;
            }
        });

        let client = feed_client().unwrap();
        let err = fetch_feed_with(&client, &format!("http://{addr}/feed"))
            .await
            .unwrap_err();
        assert!(err.contains("redirect refused"), "{err}");
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        assert_eq!(hits.load(Ordering::SeqCst), 1, "redirect target was fetched");
        server.abort();
        let _ = server.await;
    }

    #[tokio::test]
    async fn fresh_failed_enable_exits_3_without_index_entry() {
        let root = test_root("fresh-fail");
        let mut index = load_index(&root);
        let entry = test_entry("fresh", "http://127.0.0.1:1/feed", "fresh.txt");
        let code = refresh_entries(&root, &mut index, &[entry.clone()]).await;
        assert_eq!(code, 3);
        assert!(load_index(&root).feeds.is_empty(), "failed fresh enable saved an index entry");
        assert!(!index_path(&root).exists(), "failed fresh enable wrote an index");
        assert!(index.feeds.is_empty());
        assert!(!feeds_dir(&root).join(&entry.file).exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn failed_update_keeps_prior_feed_text() {
        let root = test_root("update-prior");
        std::fs::create_dir_all(feeds_dir(&root)).unwrap();
        let feed_text = "||ads.example.com^\n";
        std::fs::write(feeds_dir(&root).join("existing.txt"), feed_text).unwrap();
        let entry = test_entry("existing", "http://127.0.0.1:1/feed", "existing.txt");
        let mut index = BlocklistIndex { v: 1, feeds: vec![entry.clone()] };
        save_index(&root, &index).unwrap();
        let entries = index.feeds.clone();
        let code = refresh_entries(&root, &mut index, &entries).await;
        assert_eq!(code, 0);
        let loaded = load_index(&root);
        assert_eq!(loaded.feeds.len(), 1);
        assert_eq!(loaded.feeds[0].file, "existing.txt");
        assert_eq!(
            std::fs::read_to_string(feeds_dir(&root).join("existing.txt")).unwrap(),
            feed_text
        );
        assert!(load_blocklist(&root).contains("ads.example.com"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn failed_parse_sets_prior_kept_only_when_prior_text_exists() {
        let root = test_root("prior-flag");
        let entry = test_entry("feed", "https://example.test/feed", "feed.txt");
        let mut index = BlocklistIndex { v: 1, feeds: vec![entry.clone()] };
        let outcome = apply_feed_text(
            &root,
            &mut index,
            &entry,
            FeedFormat::Easylist,
            "! comment only\n",
            false,
        );
        assert!(!outcome.ok);
        assert!(!outcome.prior_kept);
        let outcome = apply_feed_text(
            &root,
            &mut index,
            &entry,
            FeedFormat::Easylist,
            "! comment only\n",
            true,
        );
        assert!(!outcome.ok);
        assert!(outcome.prior_kept);
        assert_eq!(index.feeds.len(), 1);
        let _ = std::fs::remove_dir_all(&root);
    }
}

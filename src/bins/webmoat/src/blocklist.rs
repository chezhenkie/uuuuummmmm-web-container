//! Operator blocklist CLI and feed loading (spec 02 section 8).
//! Policy lives outside `config.json` in `blocklist.json` plus the
//! fetched feed texts under `blocklists/`. The running process never
//! fetches on a timer; fetches happen only inside the operator-run
//! `enable` and `update` verbs, over HTTPS only, under a 16 MiB cap.
//! A failed fetch keeps the last good feed text and its index entry.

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

async fn fetch_feed(url: &str) -> Result<String, String> {
    if !url.starts_with("https://") {
        return Err("feed address must be https".to_string());
    }
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .map_err(|e| e.to_string())?;
    let mut response = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("fetch failed: {e}"))?;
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

async fn refresh_feed(root: &Path, index: &mut BlocklistIndex, entry: &FeedEntry) -> FeedOutcome {
    let format = match entry.format.as_str() {
        "hosts" => FeedFormat::Hosts,
        _ => FeedFormat::Easylist,
    };
    match fetch_feed(&entry.url).await {
        Ok(text) => {
            let (used_format, stats) = parse_feed(format, &text);
            if stats.accepted == 0 {
                return FeedOutcome {
                    name: entry.name.clone(),
                    ok: false,
                    prior_kept: true,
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
                    prior_kept: true,
                    message: format!("write failed: {e}"),
                };
            }
            if let Some(existing) = index.feeds.iter_mut().find(|f| f.name == entry.name) {
                existing.format = used_format.as_str().to_string();
                existing.file = file;
                existing.entries = stats.accepted;
                existing.hash_prefix = hash_prefix(text.as_bytes());
                existing.last_fetch_at = now_iso();
                existing.stats = StatsEntry::from(&stats);
            }
            FeedOutcome {
                name: entry.name.clone(),
                ok: true,
                prior_kept: true,
                message: format!(
                    "entries={} lines={} unsupported={} malformed={}",
                    stats.accepted, stats.lines, stats.skipped_unsupported, stats.skipped_malformed
                ),
            }
        }
        Err(e) => FeedOutcome {
            name: entry.name.clone(),
            ok: false,
            prior_kept: std::fs::read_to_string(feeds_dir(root).join(&entry.file)).is_ok(),
            message: e,
        },
    }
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
            let mut outcomes = Vec::new();
            for entry in &entries {
                if !index.feeds.iter().any(|f| f.name == entry.name) {
                    index.feeds.push(entry.clone());
                }
                outcomes.push(refresh_feed(&root, &mut index, entry).await);
            }
            if save_index(&root, &index).is_err() {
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
            best_effort_reload(&root).await;
            0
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
            let mut outcomes = Vec::new();
            for entry in &entries {
                outcomes.push(refresh_feed(&root, &mut index, entry).await);
            }
            if save_index(&root, &index).is_err() {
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
            best_effort_reload(&root).await;
            0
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
}

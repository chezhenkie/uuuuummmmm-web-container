//! Domain blocklist matcher for the webmoat egress listener.
//!
//! A listed domain blocks itself and every subdomain under it, matching the
//! network-rule meaning of the `||domain` form in filter lists. Lookup walks
//! parent labels against one hash set, so cost per host is one hash probe per
//! label. Only domain rules and plain host entries are accepted; cosmetic
//! rules, exceptions, regex rules and script rules are counted and skipped.
//! Skipping an exception can over-block a host a full filter engine would
//! allow, so lists are operator-chosen and stay empty by default.

use std::collections::HashSet;
use std::net::IpAddr;

/// Parse counters for one list text. Skipped buckets keep tuning honest:
/// an accepted count without the skipped counts hides what was dropped.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Stats {
    pub lines: usize,
    pub accepted: usize,
    pub skipped_comment_or_blank: usize,
    pub skipped_exception: usize,
    pub skipped_cosmetic: usize,
    pub skipped_unsupported: usize,
    pub skipped_malformed: usize,
}

/// Normalized domain set. Domains are lowercase ASCII with no trailing dot.
#[derive(Debug, Default, Clone)]
pub struct Blocklist {
    domains: HashSet<String>,
}

impl Blocklist {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.domains.len()
    }

    pub fn is_empty(&self) -> bool {
        self.domains.is_empty()
    }

    /// Sum of stored key bytes. The hash set itself costs more; this is the
    /// floor the performance run reports beside peak memory from the runner.
    pub fn key_bytes(&self) -> usize {
        self.domains.iter().map(|d| d.len()).sum()
    }

    /// Sorted snapshot of stored domains, for status output and harnesses.
    pub fn domains(&self) -> Vec<String> {
        let mut all: Vec<String> = self.domains.iter().cloned().collect();
        all.sort();
        all
    }

    /// Insert one domain or host entry. Returns true when newly inserted.
    pub fn insert(&mut self, entry: &str) -> bool {
        match normalize_domain(entry) {
            Some(domain) => self.domains.insert(domain),
            None => false,
        }
    }

    /// Merge easylist-style text. Returns parse stats for the text.
    pub fn add_easylist_text(&mut self, text: &str) -> Stats {
        let mut stats = Stats::default();
        for raw in text.lines() {
            stats.lines += 1;
            let line = raw.trim();
            if line.is_empty() || line.starts_with('!') || line.starts_with('[') {
                stats.skipped_comment_or_blank += 1;
                continue;
            }
            if line.starts_with("@@") {
                stats.skipped_exception += 1;
                continue;
            }
            if line.contains("##") || line.contains("#@#") || line.contains("#?#") {
                stats.skipped_cosmetic += 1;
                continue;
            }
            let Some(rest) = line.strip_prefix("||") else {
                stats.skipped_unsupported += 1;
                continue;
            };
            let end = rest
                .find(['^', '$', '/', '*', '?', '[', '|'])
                .unwrap_or(rest.len());
            let candidate = &rest[..end];
            if end < rest.len() && rest.as_bytes()[end] == b'*' {
                stats.skipped_unsupported += 1;
                continue;
            }
            match normalize_domain(candidate) {
                Some(domain) => {
                    self.domains.insert(domain);
                    stats.accepted += 1;
                }
                None => stats.skipped_malformed += 1,
            }
        }
        stats
    }

    /// Merge plain hosts text: one domain per line, optionally preceded by
    /// an address field as in host files. Comments start with '#'.
    pub fn add_hosts_text(&mut self, text: &str) -> Stats {
        let mut stats = Stats::default();
        for raw in text.lines() {
            stats.lines += 1;
            let line = raw.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                stats.skipped_comment_or_blank += 1;
                continue;
            }
            let mut fields = line.split_whitespace();
            let first = fields.next().unwrap_or("");
            let candidate = if first.parse::<IpAddr>().is_ok() {
                fields.next().unwrap_or("")
            } else {
                first
            };
            match normalize_domain(candidate) {
                Some(domain) => {
                    self.domains.insert(domain);
                    stats.accepted += 1;
                }
                None => stats.skipped_malformed += 1,
            }
        }
        stats
    }

    /// True when the host equals a listed domain or sits under one.
    /// The caller passes a bare host name; case and a trailing dot are
    /// folded here so callers cannot forget.
    pub fn contains(&self, host: &str) -> bool {
        let Some(mut current) = normalize_domain(host) else {
            return false;
        };
        loop {
            if self.domains.contains(&current) {
                return true;
            }
            match current.find('.') {
                Some(dot) if dot + 1 < current.len() => {
                    current = current[dot + 1..].to_string();
                }
                _ => return false,
            }
        }
    }
}

/// Lowercase, strip one trailing dot, and reject anything that is not a
/// plain multi-label ASCII domain. Punycode labels pass as ordinary ASCII.
pub fn normalize_domain(entry: &str) -> Option<String> {
    let trimmed = entry.trim().trim_end_matches('.');
    if trimmed.is_empty() || trimmed.len() > 253 {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    if !lower.contains('.')
        || lower.starts_with('.')
        || lower.contains("..")
        || !lower
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.')
    {
        return None;
    }
    // Labels must not be empty or start or end with a hyphen-side dot.
    if lower.split('.').any(|label| {
        label.is_empty() || label.len() > 63 || label.starts_with('-') || label.ends_with('-')
    }) {
        return None;
    }
    Some(lower)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Blocklist {
        let mut list = Blocklist::new();
        let stats = list.add_easylist_text(
            "! comment\n\
             ||ads.example.com^\n\
             ||track.example.net$third-party\n\
             ||*.wild.example.org^\n\
             @@||ads.example.com^$script\n\
             example.com##.banner\n\
             |http://regex.example.com/*\n\
             plain.example.com\n",
        );
        assert_eq!(stats.accepted, 2, "only the two plain || rules count: {stats:?}");
        list
    }

    #[test]
    fn easylist_domain_rules_match_self_and_subdomains() {
        let list = sample();
        assert!(list.contains("ads.example.com"));
        assert!(list.contains("Deep.Sub.ADS.example.com."));
        assert!(list.contains("track.example.net"));
        assert!(!list.contains("example.com"));
        assert!(!list.contains("notads.example.com"));
        assert!(!list.contains("ads.example.com.evil.test"));
    }

    #[test]
    fn unsupported_rules_are_skipped_not_guessed() {
        let mut list = Blocklist::new();
        list.add_easylist_text(
            "||*.wild.example.org^\n||bad_domain.example^\n||ok.example^\n",
        );
        assert!(!list.contains("wild.example.org"));
        assert!(list.contains("ok.example"));
        assert_eq!(list.len(), 1);
    }

    #[test]
    fn hosts_text_accepts_bare_and_prefixed_entries() {
        let mut list = Blocklist::new();
        let stats = list.add_hosts_text(
            "# header\n0.0.0.0 bad.example.com\n127.0.0.1 also-bad.example.net # note\nplain.example.org\n",
        );
        assert_eq!(stats.accepted, 3);
        assert!(list.contains("bad.example.com"));
        assert!(list.contains("also-bad.example.net"));
        assert!(list.contains("plain.example.org"));
        assert!(!list.contains("localhost"));
    }

    #[test]
    fn hosts_parser_honors_optional_address_field() {
        let mut list = Blocklist::new();
        let stats = list.add_hosts_text(
            "example.com other.com\n\
             0.0.0.0 bad.example.com\n\
             127.0.0.1 also-bad.example.net # note\n\
             ::1 v6-bad.example.org\n\
             127.0.0.1\n",
        );
        assert_eq!(stats.accepted, 4);
        assert_eq!(stats.skipped_malformed, 1);
        assert!(list.contains("example.com"));
        assert!(!list.contains("other.com"));
        assert!(list.contains("bad.example.com"));
        assert!(list.contains("also-bad.example.net"));
        assert!(list.contains("v6-bad.example.org"));
    }

    #[test]
    fn normalization_rejects_non_domains() {
        assert_eq!(normalize_domain("EXAMPLE.com.").as_deref(), Some("example.com"));
        assert_eq!(normalize_domain("localhost"), None);
        assert_eq!(normalize_domain("a..b.com"), None);
        assert_eq!(normalize_domain("bad_domain.com"), None);
        assert_eq!(normalize_domain("-bad.example.com"), None);
        assert_eq!(
            normalize_domain("xn--nxasmq6b.example").as_deref(),
            Some("xn--nxasmq6b.example")
        );
    }
}

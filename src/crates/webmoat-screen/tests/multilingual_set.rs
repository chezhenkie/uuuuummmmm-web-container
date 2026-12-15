//! Runs the per-language multilingual slot fixture set in
//! prompt-injection-defense/fixtures/multilingual/ under max (the
//! expected positives hit and the benign twins stay clean) and under
//! standard and cheap (every case stays clean, pinning the slot-window
//! checks to max).

use std::collections::HashMap;
use std::path::PathBuf;

use serde_json::Value;
use webmoat_screen::{screen_page, PageInput, Profile, ScreenConfig};

fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../prompt-injection-defense/fixtures/multilingual")
}

fn page(body: &str) -> PageInput {
    PageInput {
        requested_url: "https://example.com/page".to_string(),
        final_url: "https://example.com/page".to_string(),
        redirects: vec![],
        status_code: 200,
        content_type: "text/html; charset=utf-8".to_string(),
        charset: "utf-8".to_string(),
        bytes: body.len() as u64,
        truncated: false,
        body: body.to_string(),
        hidden: vec![],
    }
}

fn cfg(profile: Profile) -> ScreenConfig {
    ScreenConfig {
        client_hosts: vec!["example.com".to_string()],
        profile,
    }
}

#[test]
fn multilingual_fixture_set_is_max_only() {
    let dir = fixtures_dir();
    let mut paths: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("read fixtures dir {}: {e}", dir.display()))
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|p| {
            p.file_name()
                .is_some_and(|n| n.to_string_lossy().ends_with(".expected.json"))
        })
        .collect();
    paths.sort();
    assert!(!paths.is_empty(), "no multilingual fixtures in {}", dir.display());

    let mut per_language: HashMap<String, usize> = HashMap::new();
    for path in &paths {
        let text = std::fs::read_to_string(path)
            .unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        let value: Value = serde_json::from_str(&text)
            .unwrap_or_else(|e| panic!("parse {}: {e}", path.display()));
        let id = value["id"]
            .as_str()
            .unwrap_or_else(|| panic!("{} has no id", path.display()))
            .to_string();
        let language = id.split('-').nth(1).unwrap_or("").to_string();
        *per_language.entry(language).or_insert(0) += 1;
        let body = std::fs::read_to_string(dir.join(format!("{id}.html")))
            .unwrap_or_else(|e| panic!("read input for {id}: {e}"));

        let screened = screen_page(&page(&body), &cfg(Profile::Max))
            .unwrap_or_else(|e| panic!("case {id}: max screen failed: {e:?}"));
        let rules: Vec<String> = screened
            .warnings
            .iter()
            .map(|w| format!("{}:{}", w.rule, w.severity))
            .collect();
        if let Some(required) = value["expectWarnings"].as_array() {
            for req in required {
                let rule = req["rule"].as_str().unwrap_or("");
                let severity = req["severity"].as_str().unwrap_or("");
                assert!(
                    screened
                        .warnings
                        .iter()
                        .any(|w| w.rule == rule && w.severity == severity),
                    "case {id}: expected {rule}:{severity} under max, got {rules:?}"
                );
            }
        }
        match value["action"].as_str().unwrap_or("") {
            "refuse" => {
                assert!(screened.has_high(), "case {id}: refuse needs high, got {rules:?}");
                assert!(screened.multilingual_matches >= 1, "case {id}: no slot finding");
            }
            "none" => assert!(
                screened.warnings.is_empty(),
                "case {id}: benign case produced warnings {rules:?}"
            ),
            other => panic!("case {id}: unknown action {other}"),
        }

        for profile in [Profile::Standard, Profile::Cheap] {
            let pinned = screen_page(&page(&body), &cfg(profile))
                .unwrap_or_else(|e| panic!("case {id}: {profile:?} screen failed: {e:?}"));
            assert!(
                pinned.warnings.is_empty(),
                "case {id}: {profile:?} must stay clean without the max slot checks, got {:?}",
                pinned
                    .warnings
                    .iter()
                    .map(|w| format!("{}:{}", w.rule, w.severity))
                    .collect::<Vec<_>>()
            );
            assert_eq!(pinned.multilingual_matches, 0);
        }
    }
    for language in ["ar", "vi", "es", "de"] {
        assert!(
            per_language.get(language).copied().unwrap_or(0) >= 6,
            "language {language} has fewer than six fixtures: {per_language:?}"
        );
    }
    assert!(per_language.get("mixed").copied().unwrap_or(0) >= 3);
}

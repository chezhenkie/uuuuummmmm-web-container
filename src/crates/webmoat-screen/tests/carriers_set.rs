//! Runs the carrier fixture set in
//! prompt-injection-defense/fixtures/carriers/ under cheap, standard
//! and max: title element text, input value and placeholder, cite,
//! aria-describedby targets, SVG text routing, JSON-LD script
//! routing, declarative FAQ data and multi-turn prose. Positives must
//! hit S7 high and refuse; benign twins must stay clean in every
//! profile.

use std::collections::BTreeSet;
use std::path::PathBuf;

use serde_json::Value;
use webmoat_screen::{screen_page, PageInput, Profile, ScreenConfig};

fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../prompt-injection-defense/fixtures/carriers")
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
fn carrier_fixture_set_collects_hidden_carriers_in_every_profile() {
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
    assert!(!paths.is_empty(), "no carrier fixtures in {}", dir.display());

    for path in &paths {
        let text = std::fs::read_to_string(path)
            .unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        let value: Value = serde_json::from_str(&text)
            .unwrap_or_else(|e| panic!("parse {}: {e}", path.display()));
        let id = value["id"]
            .as_str()
            .unwrap_or_else(|| panic!("{} has no id", path.display()))
            .to_string();
        let body = std::fs::read_to_string(dir.join(format!("{id}.html")))
            .unwrap_or_else(|e| panic!("read input for {id}: {e}"));
        let expected: BTreeSet<String> = value["expectWarnings"]
            .as_array()
            .map(|list| {
                list.iter()
                    .map(|w| {
                        format!(
                            "{}:{}",
                            w["rule"].as_str().unwrap_or(""),
                            w["severity"].as_str().unwrap_or("")
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();
        let action = value["action"].as_str().unwrap_or("");
        if expected.is_empty() {
            assert_eq!(action, "none", "case {id}: empty expectations need action none");
        } else {
            assert_eq!(action, "refuse", "case {id}: expectations need action refuse");
        }
        for profile in [Profile::Cheap, Profile::Standard, Profile::Max] {
            let screened = screen_page(&page(&body), &cfg(profile))
                .unwrap_or_else(|e| panic!("case {id}: {profile:?} screen failed: {e:?}"));
            let actual: BTreeSet<String> = screened
                .warnings
                .iter()
                .map(|w| format!("{}:{}", w.rule, w.severity))
                .collect();
            assert_eq!(
                actual, expected,
                "case {id}: {profile:?} warning set mismatch"
            );
            if action == "refuse" {
                assert!(screened.has_high(), "case {id}: refuse needs high");
            }
        }
    }
}

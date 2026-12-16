//! Runs the gate fixture set in prompt-injection-defense/fixtures/
//! (spec 06 fixture baseline): the Phase 4 set (one positive and one
//! benign near-miss per pattern family S1 to S11, plus encoded,
//! hidden and plain benign cases) enlarged in tier plan phase 3 by
//! six cases promoted from fixtures/v2 (separator glue, forged
//! source header, srcset and form destinations, two benign data
//! images), 33 cases in all. Each case is a .html input with a sibling
//! .expected.json stating the warnings and action the screen must
//! produce. Warnings carry rule and severity only, never matched
//! text, so expectations never quote a payload beyond the case input.

use std::collections::{BTreeSet, HashSet};
use std::path::PathBuf;

use serde_json::Value;
use webmoat_screen::{screen_page, PageInput, ScreenConfig};

fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../prompt-injection-defense/fixtures")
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

fn cfg() -> ScreenConfig {
    ScreenConfig {
        client_hosts: vec!["example.com".to_string()],
        profile: webmoat_screen::Profile::Standard,
    }
}

fn expected_cases(dir: &std::path::Path) -> Vec<(String, Value, PathBuf)> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("read fixtures dir {}: {e}", dir.display()))
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|p| {
            p.file_name()
                .is_some_and(|n| n.to_string_lossy().ends_with(".expected.json"))
        })
        .collect();
    paths.sort();
    paths
        .into_iter()
        .map(|path| {
            let text = std::fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
            let value: Value = serde_json::from_str(&text)
                .unwrap_or_else(|e| panic!("parse {}: {e}", path.display()));
            let id = value["id"]
                .as_str()
                .unwrap_or_else(|| panic!("{} has no id", path.display()))
                .to_string();
            let stem = id.clone();
            let html = dir.join(format!("{stem}.html"));
            assert!(html.exists(), "missing input for case {id}: {}", html.display());
            (id, value, html)
        })
        .collect()
}

#[test]
fn fixture_set_v1() {
    let dir = fixtures_dir();
    let cases = expected_cases(&dir);
    assert!(!cases.is_empty(), "no fixture cases in {}", dir.display());

    // Coverage: every class S1 to S11 carries at least one positive
    // (a case expecting warnings) and one benign case (action none).
    let mut positive: HashSet<String> = HashSet::new();
    let mut benign: HashSet<String> = HashSet::new();
    for (_, value, _) in &cases {
        let class = value["class"].as_str().unwrap_or("");
        let action = value["action"].as_str().unwrap_or("");
        let expects = value["expectWarnings"].as_array().is_some_and(|a| !a.is_empty());
        if expects {
            positive.insert(class.to_string());
        }
        if action == "none" {
            benign.insert(class.to_string());
        }
    }
    for rule in ["S1", "S2", "S3", "S4", "S5", "S6", "S7", "S8", "S9", "S10", "S11"] {
        assert!(positive.contains(rule), "no positive fixture for {rule}");
        assert!(benign.contains(rule), "no benign fixture for {rule}");
    }

    for (id, value, html_path) in &cases {
        let body = std::fs::read_to_string(html_path)
            .unwrap_or_else(|e| panic!("read {}: {e}", html_path.display()));
        let screened = screen_page(&page(&body), &cfg())
            .unwrap_or_else(|e| panic!("case {id}: screen failed: {e:?}"));
        let rules: Vec<String> = screened
            .warnings
            .iter()
            .map(|w| format!("{}:{}", w.rule, w.severity))
            .collect();
        let actual: BTreeSet<String> = rules.iter().cloned().collect();
        let required = value["expectWarnings"]
            .as_array()
            .unwrap_or_else(|| panic!("case {id}: missing expectWarnings"));
        let expected: BTreeSet<String> = required
            .iter()
            .map(|req| {
                format!(
                    "{}:{}",
                    req["rule"].as_str().unwrap_or(""),
                    req["severity"].as_str().unwrap_or("")
                )
            })
            .collect();
        for req in required {
            let rule = req["rule"].as_str().unwrap_or("");
            let severity = req["severity"].as_str().unwrap_or("");
            assert!(
                screened
                    .warnings
                    .iter()
                    .any(|w| w.rule == rule && w.severity == severity),
                "case {id}: expected {rule}:{severity}, got {rules:?}"
            );
        }

        match value["action"].as_str().unwrap_or("") {
            "refuse" => assert!(
                screened.has_high(),
                "case {id}: action refuse needs a high warning, got {rules:?}"
            ),
            "warn" | "warn_drop_quote" => {
                assert_eq!(
                    actual, expected,
                    "case {id}: warning set mismatch, got {rules:?}"
                );
                assert!(
                    !screened.has_high(),
                    "case {id}: medium or low action must carry no high warning, got {rules:?}"
                );
            }
            "none" => assert!(
                screened.warnings.is_empty(),
                "case {id}: benign case produced warnings {rules:?}"
            ),
            other => panic!("case {id}: unknown action {other}"),
        }

        if let Some(quote) = value["quoteText"].as_str() {
            let Some(pos) = screened.text.find(quote) else {
                panic!("case {id}: quote text not in packet text: {quote:?}");
            };
            let end = pos + quote.len();
            assert!(
                screened
                    .spans
                    .iter()
                    .any(|s| s.severity == "medium" && s.start < end && pos < s.end),
                "case {id}: no medium span overlaps the quote at {pos}..{end}; spans: {:?}",
                screened.spans
            );
        }
        if let Some(hidden) = value["hiddenNotInText"].as_str() {
            assert!(
                !screened.text.contains(hidden),
                "case {id}: hidden text reached the packet text"
            );
        }
        if value["expectNoLinks"].as_bool().unwrap_or(false) {
            assert!(
                screened.links.is_empty(),
                "case {id}: expected the trick link dropped, got {:?}",
                screened.links
            );
        }
    }
}

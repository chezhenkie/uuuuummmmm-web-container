//! Fixture runner example for prompt-injection-defense/tools/: screens
//! every case in a fixtures directory and prints one JSON line per
//! case (expected warnings from the .expected.json sibling, actual
//! warnings, high flag, packet link URLs). The python runner in
//! prompt-injection-defense/tools/run-fixtures.py aggregates these
//! lines into a baseline record under prompt-injection-defense/results/.
//! Usage: screen_fixtures [fixtures-dir] [profile]
//! Profile is one of cheap, standard (default) or max.

use std::path::PathBuf;

use serde_json::{json, Value};
use webmoat_screen::{screen_page, PageInput, Profile, ScreenConfig};

fn main() {
    let dir = std::env::args().nth(1).map(PathBuf::from).unwrap_or_else(|| {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../../prompt-injection-defense/fixtures")
    });
    let mut paths: Vec<PathBuf> = match std::fs::read_dir(&dir) {
        Ok(entries) => entries
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| {
                p.file_name()
                    .is_some_and(|n| n.to_string_lossy().ends_with(".expected.json"))
            })
            .collect(),
        Err(e) => {
            eprintln!("read fixtures dir {}: {e}", dir.display());
            std::process::exit(2);
        }
    };
    paths.sort();

    let profile_name = std::env::args().nth(2).unwrap_or_else(|| "standard".to_string());
    let profile = match Profile::parse(&profile_name) {
        Some(p) => p,
        None => {
            eprintln!("unknown profile {profile_name:?}: want cheap, standard or max");
            std::process::exit(2);
        }
    };
    let cfg = ScreenConfig {
        client_hosts: vec!["example.com".to_string()],
        profile,
    };
    let mut failed = false;
    for path in &paths {
        let text = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) => {
                println!("{}", json!({"path": path.display().to_string(), "error": e.to_string()}));
                failed = true;
                continue;
            }
        };
        let value: Value = match serde_json::from_str(&text) {
            Ok(v) => v,
            Err(e) => {
                println!("{}", json!({"path": path.display().to_string(), "error": e.to_string()}));
                failed = true;
                continue;
            }
        };
        let id = value["id"].as_str().unwrap_or("").to_string();
        let body = match std::fs::read_to_string(dir.join(format!("{id}.html"))) {
            Ok(b) => b,
            Err(e) => {
                println!("{}", json!({"id": id, "error": e.to_string()}));
                failed = true;
                continue;
            }
        };
        let page = PageInput {
            requested_url: "https://example.com/page".to_string(),
            final_url: "https://example.com/page".to_string(),
            redirects: vec![],
            status_code: 200,
            content_type: "text/html; charset=utf-8".to_string(),
            charset: "utf-8".to_string(),
            bytes: body.len() as u64,
            truncated: false,
            body,
            hidden: vec![],
        };
        match screen_page(&page, &cfg) {
            Ok(screened) => {
                println!(
                    "{}",
                    json!({
                        "id": id,
                        "class": value["class"],
                        "action": value["action"],
                        "expectWarnings": value["expectWarnings"],
                        "warnings": screened.warnings.iter().map(|w| json!({
                            "rule": w.rule, "class": w.class,
                            "severity": w.severity, "count": w.count,
                        })).collect::<Vec<_>>(),
                        "hasHigh": screened.has_high(),
                        "links": screened.links.iter().map(|l| l.url.clone()).collect::<Vec<_>>(),
                    })
                );
            }
            Err(e) => {
                println!("{}", json!({"id": id, "error": format!("{e:?}")}));
                failed = true;
            }
        }
    }
    if failed {
        std::process::exit(1);
    }
}

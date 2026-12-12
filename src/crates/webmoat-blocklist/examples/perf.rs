//! Single-thread performance harness for the blocklist matcher.
//! Usage: perf <list-file> <easylist|hosts> [iterations]
//! Run pinned to one core (taskset on Linux, processor affinity on Windows)
//! so the numbers answer the limited-core question with one thread by
//! construction. Prints parse stats, memory floor and lookup cost lines.

use std::env;
use std::fs;
use std::time::Instant;
use webmoat_blocklist::Blocklist;

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 3 {
        eprintln!("FAIL usage: perf <list-file> <easylist|hosts> [iterations]");
        std::process::exit(2);
    }
    let path = &args[1];
    let format = &args[2];
    let iterations: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(300_000);

    let started = Instant::now();
    let text = fs::read_to_string(path).expect("read list file");
    let read_ms = started.elapsed().as_secs_f64() * 1e3;

    let mut list = Blocklist::new();
    let parse_started = Instant::now();
    let stats = if format == "hosts" {
        list.add_hosts_text(&text)
    } else {
        list.add_easylist_text(&text)
    };
    let parse_ms = parse_started.elapsed().as_secs_f64() * 1e3;

    let domains = list.domains();
    if domains.is_empty() {
        eprintln!("FAIL no domains parsed from {path}");
        std::process::exit(1);
    }
    // Deterministic mix: exact hit, subdomain hit, miss, repeated.
    let step = (domains.len() / 1024).max(1);
    let mut probes: Vec<String> = Vec::new();
    let mut idx = 0;
    while probes.len() < 4096 {
        let d = &domains[idx % domains.len()];
        probes.push(d.clone());
        probes.push(format!("sub.{d}"));
        probes.push(format!("miss-{}ug.invalid", idx % 1000));
        idx += step;
    }
    let hits: usize = probes.iter().filter(|p| list.contains(p.as_str())).count();

    let run_started = Instant::now();
    let mut blocked = 0usize;
    for i in 0..iterations {
        if list.contains(&probes[i % probes.len()]) {
            blocked += 1;
        }
    }
    let elapsed = run_started.elapsed().as_secs_f64();
    let ns_per = elapsed * 1e9 / iterations as f64;

    println!("PASS file={path} format={format} bytes={}", text.len());
    println!("PASS read_ms={read_ms:.1} parse_ms={parse_ms:.1}");
    println!(
        "PASS lines={} accepted={} exception={} cosmetic={} unsupported={} malformed={}",
        stats.lines, stats.accepted, stats.skipped_exception, stats.skipped_cosmetic,
        stats.skipped_unsupported, stats.skipped_malformed
    );
    println!("PASS domains={} key_bytes={}", list.len(), list.key_bytes());
    println!("PASS probe_hits={hits}/{}", probes.len());
    println!(
        "PASS lookups={iterations} blocked={blocked} seconds={elapsed:.3} ns_per_lookup={ns_per:.1} lookups_per_sec={:.0}",
        iterations as f64 / elapsed
    );
}

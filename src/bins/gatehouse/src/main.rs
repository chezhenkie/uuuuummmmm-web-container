//! gatehouse binary: run, status, stop, ensure, reload, cancel, check,
//! install, remove, mcp (the stdio shim in this binary, not a third
//! binary), token verbs, and version. gatehouse is a managed
//! service process and the MCP server: it authenticates clients,
//! admits and tracks tasks, and forwards directly to webmoat over
//! loopback in both modes. It never calls the bridge and reads no
//! bridge endpoint.

mod config;
mod server;

use config::{host_port, load_config, validate, GatehouseConfig};
use serde_json::json;
use std::path::{Path, PathBuf};
use std::io::BufRead;
use webstack_control::{fetch_snapshot, read_endpoint, InstallerSpec};
use webstack_core::{
    count_residue, current_exe, display, exe_matches_instance, last_log_line, managed_marker_present,
    pid_alive, resolve_root,
};

const BIN: &str = "gatehouse";
const LOCK_NAME: &str = "gatehouse.lock";
const MARKER: &str = "gatehouse-managed.json";
const HOME_VAR: &str = "GATEHOUSE_HOME";
const USAGE: &str = "usage: gatehouse run|status|stop|ensure|reload|cancel|check|install|remove|mcp|token|version [--config <path>] [--no-autostart] [--dry-run]";

#[derive(Default)]
struct Parsed {
    config: Option<PathBuf>,
    no_autostart: bool,
    dry_run: bool,
    positionals: Vec<String>,
}

fn parse_flags(args: &[String]) -> Result<Parsed, ()> {
    let mut out = Parsed::default();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--config" => {
                i += 1;
                out.config = Some(PathBuf::from(args.get(i).ok_or(())?));
            }
            "--no-autostart" => out.no_autostart = true,
            "--dry-run" => out.dry_run = true,
            other if other.starts_with("--") => return Err(()),
            other => out.positionals.push(other.to_string()),
        }
        i += 1;
    }
    Ok(out)
}

fn usage_err() -> i32 {
    eprintln!("{USAGE}");
    2
}

fn main() {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("runtime");
    let code = runtime.block_on(async_main());
    std::process::exit(code);
}

async fn async_main() -> i32 {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(verb) = args.first() else {
        return usage_err();
    };
    let rest = &args[1..];
    if verb == "token" {
        return token_main(rest).await;
    }
    let parsed = match parse_flags(rest) {
        Ok(p) => p,
        Err(()) => return usage_err(),
    };
    if verb == "version" {
        if parsed.config.is_some() || !parsed.positionals.is_empty() || parsed.no_autostart || parsed.dry_run {
            return usage_err();
        }
        println!("gatehouse {}", env!("CARGO_PKG_VERSION"));
        return 0;
    }
    let (root, config_path) = webstack_core::fsx::resolve_paths(
        HOME_VAR,
        BIN,
        parsed.config.as_deref(),
    );
    match verb.as_str() {
        "run" => {
            if parsed.no_autostart || parsed.dry_run || !parsed.positionals.is_empty() {
                return usage_err();
            }
            server::run_main(root, config_path).await
        }
        "status" => {
            if parsed.no_autostart || parsed.dry_run || !parsed.positionals.is_empty() {
                return usage_err();
            }
            print_status(&root, &config_path).await
        }
        "stop" => {
            if parsed.no_autostart || parsed.dry_run || !parsed.positionals.is_empty() {
                return usage_err();
            }
            webstack_control::stop_instance(&root, LOCK_NAME, BIN).await
        }
        "ensure" => {
            if parsed.no_autostart || parsed.dry_run || !parsed.positionals.is_empty() {
                return usage_err();
            }
            webstack_control::ensure_instance(&root, BIN, LOCK_NAME, MARKER, &config_path).await
        }
        "reload" => {
            if parsed.no_autostart || parsed.dry_run || !parsed.positionals.is_empty() {
                return usage_err();
            }
            webstack_control::reload_instance(&root, LOCK_NAME, BIN).await
        }
        "cancel" => {
            if parsed.no_autostart || parsed.dry_run || parsed.positionals.len() != 1 {
                return usage_err();
            }
            cancel_task(&root, &parsed.positionals[0]).await
        }
        "check" => {
            if parsed.no_autostart || parsed.dry_run || !parsed.positionals.is_empty() {
                return usage_err();
            }
            do_check(&root, &config_path)
        }
        "install" => {
            if !parsed.positionals.is_empty() {
                return usage_err();
            }
            let spec = installer_spec();
            webstack_control::run_install(&spec, &root, &config_path, parsed.no_autostart, parsed.dry_run).await
        }
        "remove" => {
            if parsed.no_autostart || !parsed.positionals.is_empty() {
                return usage_err();
            }
            let spec = installer_spec();
            webstack_control::run_remove(&spec, &root, &config_path, parsed.dry_run).await
        }
        "mcp" => {
            if parsed.no_autostart || parsed.dry_run || !parsed.positionals.is_empty() {
                return usage_err();
            }
            shim_main(&root, &config_path).await
        }
        _ => usage_err(),
    }
}

fn load_validated(config_path: &Path) -> Result<GatehouseConfig, webstack_core::FieldError> {
    load_config(config_path).and_then(|c| validate(&c).map(|()| c))
}

/// Shim token state against the store, without printing either value:
/// present when the file token verifies, stale when it does not,
/// missing when the file is absent, unreadable on another read error.
fn shim_state(root: &Path, cfg: &GatehouseConfig, store: &gatehouse_tokens::TokenStore) -> &'static str {
    let path = cfg.shim_abs(root);
    match std::fs::read_to_string(&path) {
        Ok(text) => {
            let raw = text.trim_end_matches(['\r', '\n']);
            if gatehouse_tokens::verify_token(store, raw).is_some() {
                "present"
            } else {
                "stale"
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => "missing",
        Err(_) => "unreadable",
    }
}

/// Shim file state when the store is unreadable: the file can only be
/// checked for presence. Present but unverifiable reports stale.
fn shim_state_unverified(root: &Path, cfg: &GatehouseConfig) -> &'static str {
    match std::fs::read_to_string(cfg.shim_abs(root)) {
        Ok(_) => "stale",
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => "missing",
        Err(_) => "unreadable",
    }
}

fn do_check(root: &Path, config_path: &Path) -> i32 {
    let cfg = match load_validated(config_path) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("FAIL {e}");
            return 2;
        }
    };
    let store = match gatehouse_tokens::TokenStore::load(&cfg.tokens_abs(root)) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("FAIL tokens.file: {e}");
            return 2;
        }
    };
    if let Err(e) = gatehouse_tasks::RecordsFile::load(&cfg.records_abs(root)) {
        eprintln!("FAIL records.file: {e}");
        return 2;
    }
    if root_outside_localappdata(root) {
        eprintln!("WARN root {} is outside LOCALAPPDATA", display(root));
    }
    let mode = if managed_marker_present(root, MARKER) { "managed" } else { "standalone" };
    println!("root {}", display(root));
    println!("mode {mode}");
    println!("config {} ok", display(config_path));
    println!("mcp {}", cfg.mcp_addr());
    println!("forward {}", display(&cfg.webmoat_endpoint_abs(root)));
    println!("clients {}", store.clients());
    println!("shim {}", shim_state(root, &cfg, &store));
    0
}

fn root_outside_localappdata(root: &Path) -> bool {
    if !cfg!(windows) {
        return false;
    }
    let Ok(local) = std::env::var("LOCALAPPDATA") else {
        return false;
    };
    !path_within(root, Path::new(&local))
}

fn path_within(child: &Path, base: &Path) -> bool {
    let child_s = child.display().to_string().to_lowercase();
    let base_s = base.display().to_string().to_lowercase();
    Path::new(&child_s).starts_with(Path::new(&base_s))
}

async fn print_status(root: &Path, config_path: &Path) -> i32 {
    let mut resolved = true;
    let mut rows: Vec<String> = Vec::new();
    rows.push(format!(
        "binary {} {}",
        display(&current_exe()),
        env!("CARGO_PKG_VERSION")
    ));
    rows.push(format!("root {}", display(root)));

    let cfg: Option<GatehouseConfig> = match load_validated(config_path) {
        Ok(c) => {
            rows.push(format!("config {} ok", display(config_path)));
            Some(c)
        }
        Err(e) => {
            if config_path.exists() {
                rows.push(format!("config {} invalid {}", display(config_path), e.field));
            } else {
                rows.push(format!("config {} missing", display(config_path)));
            }
            resolved = false;
            None
        }
    };

    let lock_path = root.join(LOCK_NAME);
    let mut lock_live_now = false;
    match webstack_control::read_lock(&lock_path) {
        Ok(lock) => {
            if pid_alive(lock.pid) && exe_matches_instance(lock.pid, Path::new(&lock.exe), root, BIN) {
                lock_live_now = true;
                rows.push(format!(
                    "lock {} pid={} alive phase={}",
                    display(&lock_path),
                    lock.pid,
                    lock.phase
                ));
            } else {
                rows.push(format!("lock {} stale pid={}", display(&lock_path), lock.pid));
                resolved = false;
            }
        }
        Err(_) => {
            if lock_path.exists() {
                rows.push(format!("lock {} stale", display(&lock_path)));
                resolved = false;
            } else {
                rows.push(format!("lock {} absent", display(&lock_path)));
            }
        }
    }

    let endpoint_path = webstack_control::endpoint_path(root);
    let mut snapshot: Option<serde_json::Value> = None;
    match read_endpoint(root) {
        Some(endpoint) => {
            snapshot = fetch_snapshot(&root, &endpoint, 500).await;
            if snapshot.is_some() {
                rows.push(format!(
                    "endpoint {} port={} listening",
                    display(&endpoint_path),
                    endpoint.port
                ));
            } else {
                rows.push(format!(
                    "endpoint {} port={} unreachable",
                    display(&endpoint_path),
                    endpoint.port
                ));
                if lock_live_now {
                    resolved = false;
                }
            }
        }
        None => {
            rows.push(format!("endpoint {} missing", display(&endpoint_path)));
            if lock_live_now {
                resolved = false;
            }
        }
    }

    // MCP row.
    match &cfg {
        Some(c) => {
            let bound = snapshot.is_some();
            rows.push(format!(
                "mcp {} {}",
                c.mcp_addr(),
                if bound { "bound" } else { "unbound" }
            ));
        }
        None => {
            rows.push("mcp unknown".to_string());
            resolved = false;
        }
    }

    // Forward row: display only, 500 ms TCP connect.
    match &cfg {
        Some(c) => {
            let target = c.webmoat_endpoint_abs(root);
            if !target.exists() {
                rows.push(format!("forward webmoat {} missing", display(&target)));
            } else if gatehouse_forward::reachable(&target, 500).await {
                rows.push(format!("forward webmoat {} reachable", display(&target)));
            } else {
                rows.push(format!("forward webmoat {} unreachable", display(&target)));
            }
        }
        None => rows.push("forward unknown".to_string()),
    }

    // Tasks row from the records file (snapshot counts agree when live).
    let records = cfg.as_ref().and_then(|c| {
        gatehouse_tasks::RecordsFile::load(&c.records_abs(root)).ok()
    });
    match &records {
        Some(r) => rows.push(format!(
            "tasks pending={} done={} lost={}",
            r.pending(),
            r.done(),
            r.lost()
        )),
        None => rows.push("tasks pending=0 done=0 lost=0".to_string()),
    }

    // Clients and tokens rows.
    let store_result = cfg.as_ref().map(|c| {
        let path = c.tokens_abs(root);
        (path.clone(), gatehouse_tokens::TokenStore::load(&path))
    });
    match &store_result {
        Some((_path, Ok(store))) => {
            rows.push(format!("clients {}", store.clients()));
        }
        Some((path, Err(_))) => {
            if path.exists() {
                rows.push("clients 0".to_string());
                resolved = false;
            } else {
                rows.push("clients 0".to_string());
            }
        }
        None => rows.push("clients 0".to_string()),
    }

    // Last task row.
    match records.as_ref().and_then(|r| r.last()) {
        Some(last) => rows.push(format!(
            "last task {} {} {} {}",
            last.task_id,
            last.state,
            last.outcome.as_deref().unwrap_or("-"),
            last.updated_at
        )),
        None => rows.push("last task none".to_string()),
    }

    match (&cfg, &records) {
        (Some(c), _) => {
            let store_state = match &store_result {
                Some((_path, Ok(_))) => "ok",
                Some((path, Err(_))) => {
                    if path.exists() { "unreadable" } else { "absent" }
                }
                _ => "absent",
            };
            let shim = match &store_result {
                Some((_, Ok(store))) => shim_state(root, c, store),
                _ => shim_state_unverified(root, c),
            };
            if store_state == "unreadable" {
                resolved = false;
            }
            rows.push(format!("tokens store={store_state} shim={shim}"));
        }
        _ => rows.push("tokens store=unreadable shim=missing".to_string()),
    }

    let residue = count_residue(root);
    if residue == 0 {
        rows.push("root clean".to_string());
    } else {
        rows.push(format!("root residue={residue}"));
    }

    let log_path = cfg
        .as_ref()
        .map(|c| c.log_abs(root))
        .unwrap_or_else(|| root.join("gatehouse.log"));
    match last_log_line(&log_path) {
        Some(line) => rows.push(format!("log {line}")),
        None => {
            rows.push("log missing".to_string());
            if lock_live_now {
                resolved = false;
            }
        }
    }

    rows.push(if resolved { "result: ok" } else { "result: incomplete" }.to_string());
    for row in rows {
        println!("{row}");
    }
    0
}

async fn cancel_task(root: &Path, task_id: &str) -> i32 {
    if webstack_control::verify_instance(root, LOCK_NAME, BIN).is_err() {
        return 3;
    }
    let client = match reqwest::Client::builder()
        .no_proxy()
        .timeout(std::time::Duration::from_secs(5))
        .build()
    {
        Ok(c) => c,
        Err(_) => return 4,
    };
    for _attempt in 0..2 {
        let Some(endpoint) = read_endpoint(root) else {
            return 3;
        };
        let url = format!("http://127.0.0.1:{}/v1/cancel", endpoint.port);
        let sent = client
            .post(&url)
            .bearer_auth(&endpoint.token)
            .json(&json!({"taskId": task_id}))
            .send()
            .await;
        match sent {
            Ok(resp) => {
                let status = resp.status().as_u16();
                if status == 401 {
                    continue;
                }
                let value = resp.json::<serde_json::Value>().await.unwrap_or(serde_json::Value::Null);
                return match status {
                    200 => {
                        let word = value
                            .pointer("/data/result")
                            .and_then(serde_json::Value::as_str)
                            .unwrap_or("cancelled");
                        println!("{word}");
                        0
                    }
                    409 => {
                        println!("done");
                        1
                    }
                    404 => {
                        println!("not found");
                        4
                    }
                    _ => 4,
                };
            }
            Err(_) => return 4,
        }
    }
    4
}

/// Build one JSON-RPC error response for a failed shim request. The id
/// is echoed when the request carried one, else null.
fn jsonrpc_error(
    id: Option<&serde_json::Value>,
    code: i64,
    message: &str,
    data: Option<serde_json::Value>,
) -> String {
    let mut error = json!({"code": code, "message": message});
    if let Some(data) = data {
        error["data"] = data;
    }
    json!({
        "jsonrpc": "2.0",
        "id": id.cloned().unwrap_or(serde_json::Value::Null),
        "error": error,
    })
    .to_string()
}

async fn send_shim_request(
    client: &reqwest::Client,
    cfg: &GatehouseConfig,
    token: &str,
    value: &serde_json::Value,
    is_ask: bool,
) -> Result<reqwest::Response, String> {
    let timeout = if is_ask {
        std::time::Duration::from_millis(cfg.task.ask_wait_ms + 10_000)
    } else {
        std::time::Duration::from_secs(10)
    };
    let host = if cfg.mcp.bind == "0.0.0.0" || cfg.mcp.bind == "::" {
        "127.0.0.1".to_string()
    } else {
        cfg.mcp.bind.clone()
    };
    let url = format!("http://{}:{}/mcp", host_port_host(&host), cfg.mcp.port);
    client
        .post(&url)
        .bearer_auth(token)
        .header("Accept", "application/json, text/event-stream")
        .timeout(timeout)
        .json(value)
        .send()
        .await
        .map_err(|_| url)
}

/// The stdio shim: newline-delimited JSON-RPC on stdin proxied to
/// POST /mcp on loopback. Config and the shim token file are re-read
/// on every request and reloaded again before one retry after a 401,
/// so a rotated shim token applies without restarting the shim. A
/// transient reload failure keeps the last good config and token.
/// Stdout carries protocol messages only.
async fn shim_main(root: &Path, config_path: &Path) -> i32 {
    let (mut cfg, mut token) = match load_shim(root, config_path) {
        Ok(v) => v,
        Err(msg) => {
            eprintln!("FAIL {msg}");
            return 3;
        }
    };
    let client = match reqwest::Client::builder().no_proxy().build() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("FAIL unavailable: {e}");
            return 1;
        }
    };
    let stdin = std::io::stdin();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        let line = line.trim().to_string();
        if line.is_empty() {
            continue;
        }
        let value: serde_json::Value = match serde_json::from_str(&line) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("FAIL invalid: {e}");
                let reply = jsonrpc_error(None, -32700, "parse error", None);
                println!("{reply}");
                continue;
            }
        };
        if let Ok((fresh_cfg, fresh_token)) = load_shim(root, config_path) {
            cfg = fresh_cfg;
            token = fresh_token;
        }
        let is_tools_call =
            value.get("method").and_then(serde_json::Value::as_str) == Some("tools/call");
        let is_ask = is_tools_call
            && value
                .pointer("/params/name")
                .and_then(serde_json::Value::as_str)
                == Some("ask");
        let id = value.get("id").cloned();
        let mut sent = send_shim_request(&client, &cfg, &token, &value, is_ask).await;
        let mut reloaded_on_401 = false;
        if matches!(&sent, Ok(resp) if resp.status().as_u16() == 401) {
            if let Ok((fresh_cfg, fresh_token)) = load_shim(root, config_path) {
                cfg = fresh_cfg;
                token = fresh_token;
                reloaded_on_401 = true;
            }
            sent = send_shim_request(&client, &cfg, &token, &value, is_ask).await;
        }
        match sent {
            Ok(resp) => {
                let status = resp.status().as_u16();
                if status == 202 {
                    continue;
                }
                if status == 401 && reloaded_on_401 {
                    eprintln!("FAIL unauthorized");
                    return 1;
                }
                let text = match resp.text().await {
                    Ok(t) => t,
                    Err(e) => {
                        eprintln!("FAIL unavailable: {e}");
                        return 1;
                    }
                };
                let trimmed = text.trim();
                if status == 200 && !trimmed.is_empty() {
                    println!("{trimmed}");
                    continue;
                }
                if status != 200 && !trimmed.is_empty() {
                    if let Ok(parsed) =
                        serde_json::from_str::<serde_json::Value>(trimmed)
                    {
                        if parsed.get("jsonrpc").is_some()
                            && (parsed.get("error").is_some()
                                || parsed.get("result").is_some())
                        {
                            println!("{}", parsed.to_string());
                            continue;
                        }
                    }
                }
                let (code, message) = if status == 401 {
                    (-32001, "unauthorized".to_string())
                } else if status == 200 {
                    (-32000, "empty response".to_string())
                } else {
                    (-32000, format!("HTTP {status}"))
                };
                let line = jsonrpc_error(
                    id.as_ref(),
                    code,
                    &message,
                    Some(json!({"status": status})),
                );
                println!("{line}");
            }
            Err(url) => {
                eprintln!("FAIL unavailable: {url}");
                return 1;
            }
        }
    }
    0
}

fn host_port_host(host: &str) -> String {
    if host.contains(':') && !host.starts_with('[') {
        format!("[{host}]")
    } else {
        host.to_string()
    }
}

fn load_shim(
    root: &Path,
    config_path: &Path,
) -> Result<(GatehouseConfig, String), String> {
    let cfg = load_validated(config_path).map_err(|e| e.to_string())?;
    let shim_path = cfg.shim_abs(root);
    let text = match std::fs::read_to_string(&shim_path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(format!("shim token missing: {}", display(&shim_path)));
        }
        Err(e) => {
            return Err(format!(
                "shim token unreadable: {}: {e}",
                display(&shim_path)
            ));
        }
    };
    let raw = text.trim_end_matches(['\r', '\n']).to_string();
    if raw.is_empty() {
        return Err(format!("shim token missing: {}", display(&shim_path)));
    }
    Ok((cfg, raw))
}

#[derive(Default)]
struct TokenArgs {
    config: Option<PathBuf>,
    client: Option<String>,
    label: Option<String>,
    out: Option<PathBuf>,
    dry_run: bool,
    json: bool,
}

fn parse_token_args(args: &[String]) -> Result<TokenArgs, ()> {
    let mut out = TokenArgs::default();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--config" => {
                i += 1;
                out.config = Some(PathBuf::from(args.get(i).ok_or(())?));
            }
            "--client" => {
                i += 1;
                out.client = Some(args.get(i).ok_or(())?.clone());
            }
            "--label" => {
                i += 1;
                out.label = Some(args.get(i).ok_or(())?.clone());
            }
            "--out" => {
                i += 1;
                out.out = Some(PathBuf::from(args.get(i).ok_or(())?));
            }
            "--dry-run" => out.dry_run = true,
            "--json" => out.json = true,
            other if other.starts_with("--") => return Err(()),
            _ => return Err(()),
        }
        i += 1;
    }
    Ok(out)
}

/// Best-effort reload after a store write (spec 03 section 5): no
/// running instance prints `reload: skipped`, a refused reload
/// prints `FAIL reload`, and the write stands either way.
async fn best_effort_reload(root: &Path) {
    match webstack_control::reload_instance(root, LOCK_NAME, BIN).await {
        0 => {}
        3 => println!("reload: skipped"),
        _ => println!("FAIL reload"),
    }
}

fn write_token_file(path: &Path, raw: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
        }
    }
    webstack_core::write_atomic(path, format!("{raw}\n").as_bytes())
        .map_err(|e| format!("cannot write {}: {e}", path.display()))
}

fn token_mode(path: &Path) -> String {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(meta) = std::fs::metadata(path) {
            return format!("{:o}", meta.permissions().mode() & 0o777);
        }
    }
    #[cfg(not(unix))]
    let _ = path;
    "owner-only".to_string()
}

/// Token CLI (spec 03 section 5): mint, rotate, revoke, list,
/// status. Exits 0 ok, 2 usage or config, 3 not found or incomplete,
/// 4 refused, conflict, or write failure. Printed output carries
/// client, label, and prefix only; the raw token prints once on
/// mint and rotate without --out.
async fn token_main(args: &[String]) -> i32 {
    let Some(sub) = args.first() else {
        return usage_err();
    };
    if !matches!(sub.as_str(), "mint" | "rotate" | "revoke" | "list" | "status") {
        return usage_err();
    }
    let parsed = match parse_token_args(&args[1..]) {
        Ok(p) => p,
        Err(()) => return usage_err(),
    };
    if (sub == "list" || sub == "status")
        && (parsed.client.is_some() || parsed.label.is_some() || parsed.out.is_some() || parsed.dry_run)
    {
        return usage_err();
    }
    if sub == "status" && parsed.json {
        return usage_err();
    }
    let (root, config_path) = webstack_core::fsx::resolve_paths(
        HOME_VAR,
        BIN,
        parsed.config.as_deref(),
    );
    let cfg = match load_validated(&config_path) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("FAIL {e}");
            return 2;
        }
    };
    let store_path = cfg.tokens_abs(&root);
    let mut store = match gatehouse_tokens::TokenStore::load(&store_path) {
        Ok(s) => s,
        Err(e) => {
            if sub == "status" {
                println!("store {} mode={}", display(&store_path), token_mode(&store_path));
                println!("entries unreadable");
                let shim = shim_state_unverified(&root, &cfg);
                println!("shim {shim}");
                println!("result: incomplete");
                eprintln!("FAIL tokens.file: {e}");
                return 3;
            }
            eprintln!("FAIL tokens.file: {e}");
            return 2;
        }
    };
    let now = webstack_core::now_iso();
    match sub.as_str() {
        "list" => {
            if parsed.json {
                let items: Vec<_> = store
                    .tokens
                    .iter()
                    .map(|e| {
                        json!({
                            "client": e.client, "label": e.label, "prefix": e.prefix,
                            "createdAt": e.created_at, "lastUsedAt": e.last_used_at,
                        })
                    })
                    .collect();
                println!("{}", serde_json::to_string(&items).unwrap_or_default());
            } else {
                for e in &store.tokens {
                    println!(
                        "{} {} {} {} {}",
                        e.client,
                        e.label,
                        e.prefix,
                        e.created_at,
                        e.last_used_at.as_deref().unwrap_or("-")
                    );
                }
            }
            0
        }
        "status" => {
            let shim = shim_state(&root, &cfg, &store);
            println!("store {} mode={}", display(&store_path), token_mode(&store_path));
            println!("entries {}", store.clients());
            println!("shim {shim}");
            println!("result: ok");
            0
        }
        "mint" | "rotate" | "revoke" => {
            let Some(client) = parsed.client.as_deref() else {
                return usage_err();
            };
            if !gatehouse_tokens::valid_client_id(client) {
                eprintln!("FAIL {client} is not a valid client id");
                return 2;
            }
            token_write(sub, &mut store, &store_path, &root, &cfg, &parsed, &now).await
        }
        _ => usage_err(),
    }
}

async fn token_write(
    sub: &str,
    loaded: &mut gatehouse_tokens::TokenStore,
    store_path: &Path,
    root: &Path,
    cfg: &GatehouseConfig,
    parsed: &TokenArgs,
    now: &str,
) -> i32 {
    let client = parsed.client.as_deref().unwrap_or("");
    use gatehouse_tokens::TokenOpError::*;
    if parsed.dry_run {
        let plan_ok = match sub {
            "mint" => loaded.entry_for_client(client).is_none(),
            "rotate" | "revoke" => loaded.entry_for_client(client).is_some(),
            _ => false,
        };
        if !plan_ok {
            eprintln!("FAIL {client}: {} refused", sub);
            return if sub == "mint" { 4 } else { 3 };
        }
        println!("dry-run {sub} client={client}");
        return 0;
    }
    let lock = match gatehouse_tokens::StoreLock::acquire(store_path) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("FAIL {e}");
            return 4;
        }
    };
    let mut store = match gatehouse_tokens::TokenStore::load(store_path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("FAIL tokens.file: {e}");
            return 2;
        }
    };
    if sub == "revoke" {
        if let Err(e) = store.revoke(client) {
            eprintln!("FAIL {e}");
            return match e {
                Invalid(_) => 2,
                NotFound(_) => 3,
                Conflict(_) => 4,
            };
        }
        if let Err(e) = store.save(store_path) {
            eprintln!("FAIL {e}");
            return 4;
        }
        if client == cfg.tokens.shim_client {
            let _ = std::fs::remove_file(cfg.shim_abs(root));
        }
        drop(lock);
        println!("revoked {client}");
        best_effort_reload(root).await;
        return 0;
    }
    let minted = match sub {
        "mint" => store.mint_new(client, parsed.label.as_deref().unwrap_or(""), now),
        "rotate" => store.rotate_new(client, now),
        _ => unreachable!(),
    };
    let (raw, entry) = match minted {
        Ok(v) => v,
        Err(Conflict(m)) => {
            eprintln!("FAIL {m}");
            return 4;
        }
        Err(NotFound(m)) => {
            eprintln!("FAIL {m}");
            return 3;
        }
        Err(Invalid(m)) => {
            eprintln!("FAIL {m}");
            return 2;
        }
    };
    // Write --out before saving the store so a failed token-file write
    // leaves the old token and store valid. If saving the store then
    // fails, restore the old token file so the shim file never points
    // at a token the store does not accept.
    let previous = match &parsed.out {
        Some(path) => std::fs::read(path).ok(),
        None => None,
    };
    if let Some(path) = &parsed.out {
        if let Err(e) = write_token_file(path, &raw) {
            eprintln!("FAIL {e}");
            return 4;
        }
    }
    if let Err(e) = store.save(store_path) {
        if let Some(path) = &parsed.out {
            match &previous {
                Some(bytes) => {
                    let _ = webstack_core::write_atomic(path, bytes);
                }
                None => {
                    let _ = std::fs::remove_file(path);
                }
            }
        }
        eprintln!("FAIL {e}");
        return 4;
    }
    match &parsed.out {
        Some(path) => println!("token file {} prefix {}", display(path), entry.prefix),
        None => println!("{raw}"),
    }
    drop(lock);
    best_effort_reload(root).await;
    0
}

fn installer_spec() -> InstallerSpec {
    InstallerSpec {
        binary: BIN.to_string(),
        lock_name: LOCK_NAME.to_string(),
        marker_name: MARKER.to_string(),
        subdirs: vec!["tokens".to_string(), "bridge".to_string(), "logs".to_string()],
        config_template: Box::new(|_root| {
            // forward.webmoatEndpoint is the absolute resolved webmoat
            // endpoint.json path under the resolved webmoat root.
            let webmoat_root = resolve_root("WEBMOAT_HOME", "webmoat", None);
            let endpoint = display(&webmoat_root.join("endpoint.json"));
            template_config(&endpoint)
        }),
        definitions: Box::new(|root, config_path| {
            vec![(
                PathBuf::from("bridge/gatehouse.json"),
                serde_json::to_string_pretty(
                    &webstack_definition::gatehouse_definition(root, config_path),
                )
                .unwrap_or_default(),
            )]
        }),
        validate: Box::new(|root, config_path, _definitions| {
            let cfg = load_validated(config_path)?;
            gatehouse_tokens::TokenStore::load(&cfg.tokens_abs(root)).map_err(|e| {
                webstack_core::FieldError::new("tokens.file", e)
            })?;
            gatehouse_tasks::RecordsFile::load(&cfg.records_abs(root)).map_err(|e| {
                webstack_core::FieldError::new("records.file", e)
            })?;
            Ok(())
        }),
        notes: vec![
            "note set forward.webmoatEndpoint if webmoat lives outside its default root".to_string(),
        ],
    }
}

fn template_config(webmoat_endpoint: &str) -> String {
    let value = json!({
        "v": 1,
        "mcp": {
            "bind": "127.0.0.1",
            "port": 8898,
            "maxBodyBytes": 32768,
            "maxInFlightPerClient": 4,
            "requestsPerMinutePerClient": 60,
            "maxConnections": 64,
            "requireHashClients": [],
        },
        "forward": {"webmoatEndpoint": webmoat_endpoint},
        "task": {
            "askWaitMs": 60000,
            "pollMs": 500,
            "deadlineMs": 60000,
            "bodyBytes": 4194304,
            "answerTokens": 512,
            "maxUrls": 5,
            "maxQueryChars": 2000,
        },
        "tokens": {"file": "tokens.json", "shimClient": "local", "shimFile": "tokens/local.token"},
        "records": {"file": "tasks.json", "maxRecords": 1000},
        "results": {"retentionMs": 300000, "maxRecords": 512},
        "logging": {"file": "gatehouse.log", "maxBytes": 5242880},
    });
    format!("{}\n", serde_json::to_string_pretty(&value).unwrap_or_default())
}

// host_port is re-exported through config for status rows; keep the
// import list honest for the mcp row.
#[allow(dead_code)]
fn _addr(cfg: &GatehouseConfig) -> String {
    host_port(&cfg.mcp.bind, cfg.mcp.port)
}

#[cfg(test)]
mod tests {
    use super::path_within;
    use std::path::Path;

    #[test]
    fn path_within_uses_path_component_boundary_and_case() {
        assert!(path_within(
            Path::new("/home/user/AppData/Local/gatehouse"),
            Path::new("/home/user/AppData/Local")
        ));
        assert!(path_within(
            Path::new("/home/user/appdata/local/gatehouse"),
            Path::new("/home/user/AppData/Local")
        ));
        assert!(!path_within(
            Path::new("/home/user/AppData/Local2"),
            Path::new("/home/user/AppData/Local")
        ));
        assert!(!path_within(
            Path::new("/home/user/AppData/Local-other/gatehouse"),
            Path::new("/home/user/AppData/Local")
        ));
    }
}

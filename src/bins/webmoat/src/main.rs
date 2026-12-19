//! webmoat binary: run, status, stop, ensure, reload, cancel, check,
//! install, remove, version. webmoat holds the model keys, screens
//! returned bytes, makes model calls, owns the spool, and runs the
//! container only route out (features land in Phase 2). The bridge is
//! its only correspondent in bridged mode; this binary never reads a
//! sibling project file and carries no sibling interface.

mod blocklist;
mod config;
mod server;

use config::{cross_check, load_config, resolve_key, validate, WebmoatConfig};
use serde_json::json;
use std::path::{Path, PathBuf};
use std::time::Duration;
use webmoat_runner::ContainerRuntime;
use webstack_control::{read_endpoint, InstallerSpec};
use webstack_core::fsx::resolve_paths;
use webstack_types::EndpointBody;
use webstack_core::{
    count_residue, current_exe, display, exe_matches_instance, last_log_line, pid_alive,
};

const BIN: &str = "webmoat";
const LOCK_NAME: &str = "webmoat.lock";
const MARKER: &str = "webmoat-managed.json";
const HOME_VAR: &str = "WEBMOAT_HOME";
const USAGE: &str = "usage: webmoat run|status|stop|ensure|reload|cancel|check|install|remove|version [--config <path>] [--bridge-endpoint <path>] [--no-autostart] [--dry-run]";

#[derive(Default)]
struct Parsed {
    config: Option<PathBuf>,
    bridge_endpoint: Option<PathBuf>,
    no_autostart: bool,
    dry_run: bool,
    positionals: Vec<String>,
}

fn parse_flags(args: &[String], allow_bridge: bool) -> Result<Parsed, ()> {
    let mut out = Parsed::default();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--config" => {
                i += 1;
                let v = args.get(i).ok_or(())?;
                out.config = Some(PathBuf::from(v));
            }
            "--bridge-endpoint" if allow_bridge => {
                i += 1;
                let v = args.get(i).ok_or(())?;
                out.bridge_endpoint = Some(PathBuf::from(v));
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
    if verb == "blocklist" {
        return blocklist::run(rest).await;
    }
    let allow_bridge = verb == "run";
    let parsed = match parse_flags(rest, allow_bridge) {
        Ok(p) => p,
        Err(()) => return usage_err(),
    };
    if verb == "version" {
        if parsed.config.is_some() || !parsed.positionals.is_empty() || parsed.no_autostart || parsed.dry_run {
            return usage_err();
        }
        println!("webmoat {}", env!("CARGO_PKG_VERSION"));
        return 0;
    }
    let (root, config_path) = resolve_paths(HOME_VAR, BIN, parsed.config.as_deref());
    match verb.as_str() {
        "run" => {
            if parsed.no_autostart || parsed.dry_run || !parsed.positionals.is_empty() {
                return usage_err();
            }
            server::run_main(root, config_path, parsed.bridge_endpoint).await
        }
        "status" => {
            if parsed.no_autostart || parsed.dry_run || parsed.bridge_endpoint.is_some() || !parsed.positionals.is_empty() {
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
        _ => usage_err(),
    }
}

async fn cancel_task(root: &Path, task_id: &str) -> i32 {
    let endpoint = match webstack_control::verify_instance(root, LOCK_NAME, BIN) {
        Ok(e) => e,
        Err(code) => return code,
    };
    let url = format!(
        "http://127.0.0.1:{}/v1/tasks/{task_id}/cancel",
        endpoint.port
    );
    let client = match reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(5))
        .build()
    {
        Ok(c) => c,
        Err(_) => return 4,
    };
    match client.post(&url).json(&json!({})).send().await {
        Ok(resp) => match resp.status().as_u16() {
            200 => 0,
            409 => 1,
            _ => 4,
        },
        Err(_) => 4,
    }
}

fn load_validated(config_path: &Path) -> Result<WebmoatConfig, webstack_core::FieldError> {
    load_config(config_path).and_then(|c| validate(&c).map(|()| c))
}

fn do_check(root: &Path, config_path: &Path) -> i32 {
    let cfg = match load_validated(config_path) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("FAIL {e}");
            return 2;
        }
    };
    if let Err(e) = cross_check(&cfg, root) {
        eprintln!("FAIL {e}");
        return 2;
    }
    let spool = cfg.spool_abs(root);
    if !webmoat_spool::layout_writable(&spool) {
        eprintln!("FAIL spool.path: spool {} is missing or unwritable", display(&spool));
        return 2;
    }
    let config_dir = config_path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    let key = match resolve_key(&cfg, &config_dir) {
        Ok(k) => if k.is_some() { "present" } else { "missing" },
        Err(e) => {
            eprintln!("FAIL {e}");
            return 2;
        }
    };
    if root_outside_localappdata(root) {
        eprintln!("WARN root {} is outside LOCALAPPDATA", display(root));
    }
    println!("root {}", display(root));
    println!("config {} ok", display(config_path));
    println!("spool {}", display(&spool));
    println!("definition {}", display(&cfg.definition_abs(root)));
    println!("clients {}", cfg.clients.len());
    println!("egress {} advertise {}", cfg.egress.bind, cfg.egress.advertise);
    println!("model {} key={key}", cfg.model.name);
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

fn bridge_row(path: &str, entry: Option<&webmoat_bridge::ServiceEntry>, timed_out: bool) -> String {
    if timed_out {
        return format!("bridge {path} phase=timeout reason=timeout retries=timeout");
    }
    match entry {
        Some(entry) => format!(
            "bridge {path} phase={} reason={} retries={}",
            entry.phase,
            entry.reason.as_deref().unwrap_or("none"),
            entry
                .retries
                .map(|n| n.to_string())
                .unwrap_or_else(|| "none".to_string())
        ),
        None => format!("bridge {path} phase=none reason=none retries=none"),
    }
}

async fn poll_bridge_row(path: &str, budget: Duration) -> String {
    let client = match webmoat_bridge::BridgeClient::new(PathBuf::from(path)) {
        Ok(client) => client,
        Err(_) => return bridge_row(path, None, true),
    };
    let polled = tokio::time::timeout(budget, client.status_entry("webmoat")).await;
    match polled {
        Ok(Ok(entry)) => bridge_row(path, entry.as_ref(), false),
        _ => bridge_row(path, None, true),
    }
}

fn probe_budget(deadline: tokio::time::Instant) -> Duration {
    let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
    let cap = Duration::from_millis(500);
    if remaining < cap {
        remaining
    } else {
        cap
    }
}

enum StatusProbe {
    Ready(serde_json::Value),
    Timeout,
    Unreachable,
}

async fn fetch_status_snapshot(endpoint: &EndpointBody, budget: Duration) -> StatusProbe {
    let client = match reqwest::Client::builder()
        .no_proxy()
        .timeout(budget.max(Duration::from_millis(1)))
        .build()
    {
        Ok(c) => c,
        Err(_) => return StatusProbe::Unreachable,
    };
    let url = format!("http://127.0.0.1:{}/v1/status", endpoint.port);
    let resp = match client.get(&url).bearer_auth(&endpoint.token).send().await {
        Ok(r) => r,
        Err(e) => {
            return if e.is_timeout() {
                StatusProbe::Timeout
            } else {
                StatusProbe::Unreachable
            };
        }
    };
    if !resp.status().is_success() {
        return StatusProbe::Unreachable;
    }
    match resp.json::<serde_json::Value>().await {
        Ok(value) => match value.get("data").cloned() {
            Some(data) => StatusProbe::Ready(data),
            None => StatusProbe::Unreachable,
        },
        Err(e) => {
            if e.is_timeout() {
                StatusProbe::Timeout
            } else {
                StatusProbe::Unreachable
            }
        }
    }
}

fn format_container_row(health: &str, state: &str, code: Option<i64>) -> String {
    let health = match health.trim() {
        "healthy" | "starting" | "unhealthy" => health.trim(),
        _ => "unknown",
    };
    let state = match state.trim() {
        "running" | "exited" | "dead" => state.trim(),
        _ => "unknown",
    };
    let code = code
        .map(|n| n.to_string())
        .unwrap_or_else(|| "null".to_string());
    format!("container present health={health} state={state} code={code}")
}

async fn container_probe_row(definition: &Path, budget: Duration) -> Option<String> {
    let runtime = webmoat_runner::StandaloneRuntime::new(definition).ok()?;
    let probed = tokio::time::timeout(budget, async {
        let health = runtime.probe().await;
        let state = runtime.state().await;
        (health, state)
    })
    .await;
    match probed {
        Err(_) => Some("container timeout".to_string()),
        Ok((Ok(health), Ok(state))) => {
            if state.status == "absent" {
                return Some("container absent".to_string());
            }
            Some(format_container_row(&health, &state.status, state.exit_code))
        }
        Ok(_) => Some("container absent".to_string()),
    }
}

async fn print_status(root: &Path, config_path: &Path) -> i32 {
    let deadline = tokio::time::Instant::now() + Duration::from_millis(1800);
    let mut resolved = true;
    let mut rows: Vec<String> = Vec::new();
    rows.push(format!(
        "binary {} {}",
        display(&current_exe()),
        env!("CARGO_PKG_VERSION")
    ));
    rows.push(format!("root {}", display(root)));

    let cfg_result = load_validated(config_path).and_then(|c| {
        cross_check(&c, root).map(|()| c)
    });
    let cfg: Option<WebmoatConfig> = match &cfg_result {
        Ok(c) => {
            rows.push(format!("config {} ok", display(config_path)));
            Some(c.clone())
        }
        Err(e) => {
            rows.push(format!("config {} invalid {}", display(config_path), e.field));
            resolved = false;
            None
        }
    };
    if cfg_result.is_err() && !config_path.exists() {
        // load_validated already reported the field; keep the row shape
        // counted incomplete through resolved=false above.
        rows.pop();
        rows.push(format!("config {} missing", display(config_path)));
    }

    // Lock row.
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

    // Endpoint and snapshot.
    let endpoint_path = webstack_control::endpoint_path(root);
    let mut snapshot: Option<serde_json::Value> = None;
    match read_endpoint(root) {
        Some(endpoint) => {
            match fetch_status_snapshot(&endpoint, probe_budget(deadline)).await {
                StatusProbe::Ready(value) => {
                    snapshot = Some(value);
                    rows.push(format!(
                        "endpoint {} port={} listening",
                        display(&endpoint_path),
                        endpoint.port
                    ));
                }
                StatusProbe::Timeout => {
                    rows.push(format!(
                        "endpoint {} port={} timeout",
                        display(&endpoint_path),
                        endpoint.port
                    ));
                    if lock_live_now {
                        resolved = false;
                    }
                }
                StatusProbe::Unreachable => {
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
        }
        None => {
            rows.push(format!("endpoint {} missing", display(&endpoint_path)));
            if lock_live_now {
                resolved = false;
            }
        }
    }

    // Listener row.
    match &cfg {
        Some(c) => {
            if snapshot.is_some() {
                rows.push(format!("listener {} bound", c.egress.bind));
            } else {
                rows.push(format!("listener {} unbound", c.egress.bind));
            }
        }
        None => {
            rows.push("listener unknown".to_string());
            resolved = false;
        }
    }

    // Spool row.
    match &cfg {
        Some(c) => {
            let spool = c.spool_abs(root);
            let writable = webmoat_spool::in_dir(&spool).is_dir()
                && webmoat_spool::out_dir(&spool).is_dir();
            rows.push(format!(
                "spool {} in={} out={} {}",
                display(&spool),
                webmoat_spool::count_entries(&webmoat_spool::in_dir(&spool)),
                webmoat_spool::count_entries(&webmoat_spool::out_dir(&spool)),
                if writable { "writable" } else { "unwritable" }
            ));
            if !writable {
                resolved = false;
            }
        }
        None => rows.push("spool unknown".to_string()),
    }

    // Queue row.
    let (pending, clients) = match &snapshot {
        Some(s) => (
            s.pointer("/queue/pending").and_then(serde_json::Value::as_u64).unwrap_or(0),
            s.pointer("/queue/clients").and_then(serde_json::Value::as_u64).unwrap_or(0),
        ),
        None => (0, cfg.as_ref().map(|c| c.clients.len() as u64).unwrap_or(0)),
    };
    let batch_label = snapshot
        .as_ref()
        .and_then(|s| s.pointer("/batch/id"))
        .and_then(serde_json::Value::as_str)
        .unwrap_or("none");
    rows.push(format!("queue pending={pending} clients={clients} batch={batch_label}"));

    // Container row from the declared container probe; the snapshot
    // fields are only a fallback when the definition cannot be read.
    let snapshot_container_row = snapshot.as_ref().and_then(|s| {
        let present = s.pointer("/container/present")?.as_bool()?;
        if present {
            let health = s.pointer("/container/health")?.as_str().unwrap_or("unknown");
            let state = s.pointer("/container/state")?.as_str().unwrap_or("unknown");
            let code = s
                .pointer("/container/code")
                .and_then(serde_json::Value::as_i64);
            Some(format_container_row(health, state, code))
        } else {
            Some("container absent".to_string())
        }
    });
    let container_row = match &cfg {
        Some(c) => match container_probe_row(&c.definition_abs(root), probe_budget(deadline)).await {
            Some(row) => Some(row),
            None => snapshot_container_row,
        },
        None => snapshot_container_row,
    };
    rows.push(container_row.unwrap_or_else(|| "container absent".to_string()));

    // Bridge row.
    let bridge = snapshot
        .as_ref()
        .and_then(|s| s.get("bridgeEndpoint"))
        .and_then(serde_json::Value::as_str)
        .map(str::to_string);
    match bridge {
        Some(p) => rows.push(poll_bridge_row(&p, probe_budget(deadline)).await),
        None => rows.push("bridge none".to_string()),
    }

    // Model row.
    match &cfg {
        Some(c) => {
            let config_dir = config_path
                .parent()
                .map(|p| p.to_path_buf())
                .unwrap_or_else(|| PathBuf::from("."));
            match resolve_key(c, &config_dir) {
                Ok(Some(_)) => rows.push(format!("model {} key=present", c.model.name)),
                Ok(None) => rows.push(format!("model {} key=missing", c.model.name)),
                Err(_) => {
                    rows.push(format!("model {} key=invalid", c.model.name));
                    resolved = false;
                }
            }
        }
        None => {
            rows.push("model unknown key=unknown".to_string());
            resolved = false;
        }
    }

    if webstack_definition::runtime_present() {
        rows.push("runtime present".to_string());
    } else {
        rows.push("runtime missing".to_string());
        resolved = false;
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
        .unwrap_or_else(|| root.join("webmoat.log"));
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

fn installer_spec() -> InstallerSpec {
    InstallerSpec {
        binary: BIN.to_string(),
        lock_name: LOCK_NAME.to_string(),
        marker_name: MARKER.to_string(),
        subdirs: vec![
            "spool/in".to_string(),
            "spool/out".to_string(),
            "keys".to_string(),
            "blocklists".to_string(),
            "bridge".to_string(),
            "logs".to_string(),
        ],
        config_template: Box::new(|_root| template_config()),
        definitions: Box::new(|root, config_path| {
            let (spool_abs, advertise, memory_mib) =
                existing_definition_inputs(root, config_path);
            vec![
                (
                    PathBuf::from("bridge/webmoat.json"),
                    serde_json::to_string_pretty(
                        &webstack_definition::webmoat_definition(root, config_path),
                    )
                    .unwrap_or_default(),
                ),
                (
                    PathBuf::from("bridge/webmoat-container.json"),
                    serde_json::to_string_pretty(&webstack_definition::container_definition(
                        &spool_abs,
                        &advertise,
                        memory_mib,
                    ))
                    .unwrap_or_default(),
                ),
            ]
        }),
        validate: Box::new(|root, config_path, definitions| {
            let cfg = load_validated(config_path)?;
            let definition_abs = cfg.definition_abs(root);
            let planned = definitions
                .iter()
                .find(|(rel, _)| root.join(rel) == definition_abs)
                .map(|(_, text)| text.as_str());
            match planned {
                Some(text) => {
                    webstack_definition::validate_container_definition_content(
                        text,
                        &cfg.spool_abs(root),
                        &cfg.egress.advertise,
                        cfg.container.memory_mib,
                    )?;
                }
                None => {
                    webstack_definition::validate_container_definition(
                        &definition_abs,
                        &cfg.spool_abs(root),
                        &cfg.egress.advertise,
                        cfg.container.memory_mib,
                    )?;
                }
            }
            if cfg.batch.max_ms + 60_000 > 900_000 {
                return Err(webstack_core::FieldError::new(
                    "batch.maxMs",
                    "batch.maxMs plus 60000 must stay within the container maxLifetimeMs 900000",
                ));
            }
            Ok(())
        }),
        notes: vec![
            "note set egress.advertise and egress.allowedSources for the container network before the first batch".to_string(),
        ],
    }
}

fn template_config() -> String {
    let value = json!({
        "v": 1,
        "spool": {"path": "spool", "perFileBytes": 16777216},
        "egress": {
            "bind": "127.0.0.1:8899",
            "advertise": "http://host.docker.internal:8899",
            "allowedSources": ["127.0.0.1/32"],
            "maxTunnels": 64,
            "connectTimeoutMs": 10000,
            "idleTimeoutMs": 60000,
        },
        "queue": {"maxPending": 64},
        "clients": {},
        "batch": {"maxTasks": 8, "maxMs": 600000},
        "task": {
            "defaultDeadlineMs": 60000,
            "minDeadlineMs": 5000,
            "maxDeadlineMs": 300000,
            "maxUrls": 5,
            "maxQueryChars": 2000,
            "defaultBodyBytes": 4194304,
            "minBodyBytes": 1048576,
            "maxBodyBytes": 8388608,
        },
        "model": {
            "endpoint": "https://api.example.com/v1/chat/completions",
            "name": "model-name",
            "key": {"file": "keys/model.key"},
            "timeoutMs": 30000,
            "maxOutputTokens": 700,
            "maxInputChars": 24000,
        },
        "container": {"definition": "bridge/webmoat-container.json", "memoryMiB": 4096},
        "screen": {"profile": "standard"},
        "logging": {"file": "webmoat.log", "maxBytes": 5242880},
    });
    format!("{}\n", serde_json::to_string_pretty(&value).unwrap_or_default())
}

/// Read spool path, advertise and container memory from the active
/// config for definition rewriting; fall back to the template values
/// on a fresh root. The template is the only place a starting memory
/// value lives: it is config text the operator edits, never a code
/// default applied at load.
fn existing_definition_inputs(root: &Path, config_path: &Path) -> (PathBuf, String, u64) {
    let template: serde_json::Value =
        serde_json::from_str(&template_config()).unwrap_or_default();
    let template_memory = template
        .pointer("/container/memoryMiB")
        .and_then(serde_json::Value::as_u64)
        .unwrap_or(0);
    if let Ok(text) = std::fs::read_to_string(config_path) {
        if let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) {
            let spool_rel = value
                .pointer("/spool/path")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("spool");
            let advertise = value
                .pointer("/egress/advertise")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("http://host.docker.internal:8899");
            let memory_mib = value
                .pointer("/container/memoryMiB")
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(template_memory);
            return (root.join(spool_rel), advertise.to_string(), memory_mib);
        }
    }
    (root.join("spool"), "http://host.docker.internal:8899".to_string(), template_memory)
}

#[cfg(test)]
mod tests {
    use super::{
        bridge_row, container_probe_row, existing_definition_inputs, format_container_row,
        installer_spec, path_within, template_config,
    };
    use serde_json::{json, Value};
    use std::path::{Path, PathBuf};

    fn entry(phase: &str, reason: Option<&str>, retries: Option<u64>) -> webmoat_bridge::ServiceEntry {
        webmoat_bridge::ServiceEntry {
            id: "webmoat".to_string(),
            phase: phase.to_string(),
            reason: reason.map(str::to_string),
            expires_at: None,
            retries,
            instance: None,
            forced: false,
            probe: None,
            observed_state: None,
            exit_code: None,
        }
    }

    #[test]
    fn bridge_row_shows_phase_reason_and_retries() {
        let row = bridge_row("state/endpoint", Some(&entry("ready", Some("launch"), Some(2))), false);
        assert_eq!(row, "bridge state/endpoint phase=ready reason=launch retries=2");
    }

    #[test]
    fn bridge_row_missing_values_print_none() {
        let row = bridge_row("state/endpoint", Some(&entry("ready", None, None)), false);
        assert_eq!(row, "bridge state/endpoint phase=ready reason=none retries=none");
        assert_eq!(
            bridge_row("state/endpoint", None, false),
            "bridge state/endpoint phase=none reason=none retries=none"
        );
    }

    #[test]
    fn bridge_row_timeout_prints_timeout_thrice() {
        assert_eq!(
            bridge_row("state/endpoint", None, true),
            "bridge state/endpoint phase=timeout reason=timeout retries=timeout"
        );
    }

    fn temp_root(label: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "webmoat-main-{label}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn template_value() -> Value {
        serde_json::from_str(&template_config()).unwrap()
    }

    #[test]
    fn existing_definition_inputs_reads_explicit_config_path() {
        let root = temp_root("inputs");
        let custom = root.join("custom.json");
        let mut cfg = template_value();
        cfg["container"]["memoryMiB"] = json!(2048);
        cfg["spool"]["path"] = json!("spool-custom");
        cfg["egress"]["advertise"] = json!("http://127.0.0.1:9001");
        std::fs::write(&custom, cfg.to_string()).unwrap();
        let mut other = template_value();
        other["container"]["memoryMiB"] = json!(4096);
        std::fs::write(root.join("config.json"), other.to_string()).unwrap();
        let (spool, advertise, memory) = existing_definition_inputs(&root, &custom);
        assert_eq!(spool, root.join("spool-custom"));
        assert_eq!(advertise, "http://127.0.0.1:9001");
        assert_eq!(memory, 2048);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn installer_spec_definitions_and_validation_use_custom_config() {
        let root = temp_root("spec");
        let custom = root.join("custom.json");
        let mut cfg = template_value();
        cfg["container"]["memoryMiB"] = json!(2048);
        std::fs::write(&custom, cfg.to_string()).unwrap();
        let spec = installer_spec();
        let defs = (spec.definitions)(&root, &custom);
        assert_eq!(defs.len(), 2);
        let container_text = defs
            .iter()
            .find(|(rel, _)| rel == &PathBuf::from("bridge/webmoat-container.json"))
            .map(|(_, text)| text.clone())
            .expect("container definition planned");
        let container: Value = serde_json::from_str(&container_text).unwrap();
        let args: Vec<String> = container["commands"]["start"]["args"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap().to_string())
            .collect();
        assert!(args
            .windows(2)
            .any(|w| w[0] == "--memory" && w[1] == "2048m"));
        let webmoat_text = defs
            .iter()
            .find(|(rel, _)| rel == &PathBuf::from("bridge/webmoat.json"))
            .map(|(_, text)| text.clone())
            .expect("webmoat definition planned");
        let webmoat: Value = serde_json::from_str(&webmoat_text).unwrap();
        let config_s = custom.display().to_string();
        assert_eq!(
            webmoat["observe"]["status"]["args"],
            json!(["status", "--config", config_s])
        );
        assert_eq!(
            webmoat["commands"]["stop"]["args"],
            json!(["stop", "--config", config_s])
        );
        (spec.validate)(&root, &custom, &defs).unwrap();
        let mut changed = cfg;
        changed["container"]["memoryMiB"] = json!(4096);
        std::fs::write(&custom, changed.to_string()).unwrap();
        let err = (spec.validate)(&root, &custom, &defs).unwrap_err();
        assert_eq!(err.field, "container.definition");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn path_within_uses_path_component_boundary_and_case() {
        assert!(path_within(
            Path::new("/home/user/AppData/Local/webmoat"),
            Path::new("/home/user/AppData/Local")
        ));
        assert!(path_within(
            Path::new("/home/user/appdata/local/webmoat"),
            Path::new("/home/user/AppData/Local")
        ));
        assert!(!path_within(
            Path::new("/home/user/AppData/Local2"),
            Path::new("/home/user/AppData/Local")
        ));
        assert!(!path_within(
            Path::new("/home/user/AppData/Local-other/webmoat"),
            Path::new("/home/user/AppData/Local")
        ));
    }

    #[test]
    fn container_row_formats_health_state_and_code() {
        assert_eq!(
            format_container_row("healthy", "running", None),
            "container present health=healthy state=running code=null"
        );
        assert_eq!(
            format_container_row("weird", "created", Some(3)),
            "container present health=unknown state=unknown code=3"
        );
    }

    #[tokio::test]
    async fn container_probe_timeout_prints_timeout() {
        let root = temp_root("probe");
        let def = json!({
            "commands": {
                "start": {"program": "true", "args": [], "timeoutMs": 2000},
                "remove": {"program": "true", "args": [], "timeoutMs": 2000},
                "stop": {"program": "true", "args": [], "timeoutMs": 2000}
            },
            "probe": {"program": "sleep", "args": ["5"], "timeoutMs": 5000, "expectExit": 0, "expectOutput": "healthy"},
            "state": {"program": "true", "args": [], "timeoutMs": 2000},
            "policy": {"readyTimeoutMs": 15000}
        });
        let path = root.join("container.json");
        std::fs::write(&path, def.to_string()).unwrap();
        let row = container_probe_row(&path, std::time::Duration::from_millis(50)).await;
        assert_eq!(row.as_deref(), Some("container timeout"));
        let _ = std::fs::remove_dir_all(&root);
    }
}

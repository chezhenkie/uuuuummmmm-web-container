//! Bridge definition builders and the container definition checks.
//! The installer writes the three definitions (`webmoat`,
//! `webmoat-container`, `gatehouse`) under each root's `bridge/`
//! directory with resolved absolute paths for the program, config,
//! lock and log, except the intentional `<state>/endpoint` placeholder
//! in the webmoat launch bridge-endpoint argument, which keeps the
//! bridge spec example form. No definition carries a secret, a host
//! list, or task data. The container definition carries the full
//! Docker argv; the bridge runs it unchanged.
//!
//! The image reference is digest-pinned: two builds from
//! container/build.lock gave this one digest.

use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use webstack_core::binary_file_name;
use webstack_core::FieldError;

/// Digest-pinned image reference written into the container
/// definition. Rebuilds from container/build.lock reproduce it.
pub const CONTAINER_IMAGE: &str =
    "webmoat-container@sha256:167c2a9659855b13a1ea6a75ee9c0946f051c5e1000c844db4f97d46e7f026b6";
pub const CONTAINER_NAME: &str = "webmoat-container";
pub const CONTAINER_NETWORK: &str = "webmoat-net";

fn bin_path(root: &Path, binary: &str) -> String {
    root.join(binary_file_name(binary)).display().to_string()
}

fn policy(ready: u64, grace: u64, restart: u64, max_lifetime: Option<u64>, idle_after: Option<u64>) -> Value {
    json!({
        "readyTimeoutMs": ready,
        "stopGraceMs": grace,
        "restartLimit": restart,
        "backoffMs": 1000,
        "backoffCapMs": 4000,
        "maxLifetimeMs": max_lifetime,
        "idleAfterMs": idle_after,
    })
}

/// The webmoat managed definition. The bridge-endpoint argument keeps the
/// bridge spec example form; the bridge line client reads that path in
/// bridged mode and demands the container through it.
pub fn webmoat_definition(root: &Path, config_path: &Path) -> Value {
    let program = bin_path(root, "webmoat");
    let config = config_path.display().to_string();
    json!({
        "v": 1,
        "id": "webmoat",
        "kind": "managed",
        "launch": {
            "program": program,
            "args": ["run", "--config", config, "--bridge-endpoint", "<state>/endpoint"],
        },
        "observe": {
            "status": {"program": program, "args": ["status", "--config", config], "timeoutMs": 2000},
            "lock": root.join("webmoat.lock").display().to_string(),
            "log": root.join("webmoat.log").display().to_string(),
            "ready": {"lockPhase": "ready"},
            "staleAfterMs": 5000,
        },
        "commands": {
            "stop": {"program": program, "args": ["stop", "--config", config], "timeoutMs": 20000},
        },
        "demand": ["webmoat-container"],
        "dependencies": [],
        "policy": policy(10000, 10000, 2, None, None),
    })
}

/// The gatehouse managed definition. Gatehouse idleAfterMs 900000 is the
/// whole-stack TTL in bridged mode. It carries no dependencies: it calls
/// webmoat over loopback at task time.
pub fn gatehouse_definition(root: &Path, config_path: &Path) -> Value {
    let program = bin_path(root, "gatehouse");
    let config = config_path.display().to_string();
    json!({
        "v": 1,
        "id": "gatehouse",
        "kind": "managed",
        "launch": {
            "program": program,
            "args": ["run", "--config", config],
        },
        "observe": {
            "status": {"program": program, "args": ["status", "--config", config], "timeoutMs": 2000},
            "lock": root.join("gatehouse.lock").display().to_string(),
            "log": root.join("gatehouse.log").display().to_string(),
            "ready": {"lockPhase": "ready"},
            "staleAfterMs": 5000,
        },
        "commands": {
            "stop": {"program": program, "args": ["stop", "--config", config], "timeoutMs": 20000},
        },
        "dependencies": [],
        "policy": policy(5000, 10000, 2, None, Some(900000)),
    })
}

/// The delegated container definition. The start argv carries the
/// spool mounts, the container network, the proxy environment from
/// the advertise value, and the runtime isolation flags.
/// `memory_mib` is the operator's configured container memory limit
/// from webmoat config `container.memoryMiB`; this builder holds no
/// value of its own and no fallback.
pub fn container_definition(spool_abs: &Path, advertise: &str, memory_mib: u64) -> Value {
    let in_mount = format!(
        "type=bind,src={},dst=/spool/in,readonly",
        spool_abs.join("in").display()
    );
    let out_mount = format!(
        "type=bind,src={},dst=/spool/out",
        spool_abs.join("out").display()
    );
    // No usable nameserver in the container: the image ships an
    // empty resolv.conf (spec 04) and Docker must not write host
    // nameservers into it, so dns is the loopback address, where
    // nothing listens.
    json!({
        "v": 1,
        "id": "webmoat-container",
        "kind": "delegated",
        "commands": {
            "start": {
                "program": "docker",
                "args": [
                    "run", "-d", "--name", CONTAINER_NAME,
                    "--network", CONTAINER_NETWORK,
                    "--add-host", "host.docker.internal:host-gateway",
                    "--dns", "127.0.0.1",
                    "--read-only",
                    "--cap-drop", "ALL",
                    "--cap-add", "SETUID",
                    "--cap-add", "SETGID",
                    "--cap-add", "KILL",
                    "--security-opt", "no-new-privileges",
                    "--mount", in_mount,
                    "--mount", out_mount,
                    "--tmpfs", "/run:exec",
                    "--tmpfs", "/tmp:exec",
                    "--env", format!("HTTP_PROXY={advertise}"),
                    "--env", format!("HTTPS_PROXY={advertise}"),
                    "--env", format!("http_proxy={advertise}"),
                    "--env", format!("https_proxy={advertise}"),
                    "--env", "NO_PROXY=localhost,127.0.0.1",
                    "--env", "no_proxy=localhost,127.0.0.1",
                    "--memory", format!("{memory_mib}m"),
                    "--cpus", "2",
                    "--pids-limit", "512",
                    CONTAINER_IMAGE,
                ],
                "timeoutMs": 30000,
            },
            "remove": {"program": "docker", "args": ["rm", CONTAINER_NAME], "timeoutMs": 30000},
            "stop": {"program": "docker", "args": ["rm", "--force", CONTAINER_NAME], "timeoutMs": 30000},
            "repair": {"program": "docker", "args": ["stop", CONTAINER_NAME], "timeoutMs": 30000},
        },
        "probe": {"program": "docker", "args": ["inspect", "--format", "{{.State.Health.Status}}", CONTAINER_NAME], "timeoutMs": 2000, "expectExit": 0, "expectOutput": "healthy"},
        "state": {"program": "docker", "args": ["inspect", "--format", "{{.State.Status}} {{.State.ExitCode}}", CONTAINER_NAME], "timeoutMs": 2000, "format": ["status", "exitCode"]},
        "dependencies": [],
        "policy": policy(15000, 10000, 0, Some(900000), None),
    })
}

fn on_path(program: &str) -> bool {
    let Some(path_var) = std::env::var_os("PATH") else {
        return false;
    };
    let exe = binary_file_name(program);
    for dir in std::env::split_paths(&path_var) {
        if dir.join(&exe).is_file() || dir.join(program).is_file() {
            return true;
        }
    }
    false
}

pub fn runtime_present() -> bool {
    on_path("docker")
}

/// Result of the container network check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetworkState {
    Present,
    Missing,
    RuntimeUnavailable,
}

/// One network check result: the classification and, on a failure,
/// Docker's first stderr line or the spawn error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetworkCheck {
    pub state: NetworkState,
    pub detail: Option<String>,
}

/// Classify a `docker network inspect` outcome: a successful exit is
/// present, a failed exit is missing, and no runnable command is an
/// unavailable runtime.
pub fn network_state(exit_ok: Option<bool>) -> NetworkState {
    match exit_ok {
        Some(true) => NetworkState::Present,
        Some(false) => NetworkState::Missing,
        None => NetworkState::RuntimeUnavailable,
    }
}

const NETWORK_INSPECT_TIMEOUT_MS: u64 = 5_000;
const NETWORK_INSPECT_OUTPUT_CAP: u64 = 64 * 1024;
const NETWORK_INSPECT_COLLECT_MS: u64 = 500;

#[derive(Debug)]
struct NetworkInspectOutcome {
    success: bool,
    stderr: Vec<u8>,
}

/// Check that the container network exists. Read-only: the operator
/// creates the network (spec 01, Deployment modes). The inspect call
/// is bounded in time and output size so a hung Docker CLI or daemon
/// cannot block the batch start indefinitely.
pub fn container_network_check(network: &str) -> NetworkCheck {
    match network_inspect("docker", network, NETWORK_INSPECT_TIMEOUT_MS) {
        Ok(outcome) if outcome.success => NetworkCheck {
            state: NetworkState::Present,
            detail: None,
        },
        Ok(outcome) => NetworkCheck {
            state: NetworkState::Missing,
            detail: Some(first_line(&String::from_utf8_lossy(&outcome.stderr))),
        },
        Err(detail) => NetworkCheck {
            state: NetworkState::RuntimeUnavailable,
            detail: Some(detail),
        },
    }
}

fn network_inspect(
    program: &str,
    network: &str,
    timeout_ms: u64,
) -> Result<NetworkInspectOutcome, String> {
    use std::io::Read;
    use std::process::{Command, Stdio};
    use std::sync::mpsc;
    use std::time::{Duration, Instant};
    let mut child = Command::new(program)
        .args(["network", "inspect", network])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    let (tx, rx) = mpsc::channel::<(u8, Vec<u8>)>();
    let mut readers = 0usize;
    if let Some(stdout) = child.stdout.take() {
        let tx = tx.clone();
        readers += 1;
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = stdout
                .take(NETWORK_INSPECT_OUTPUT_CAP)
                .read_to_end(&mut buf);
            let _ = tx.send((1, buf));
        });
    }
    if let Some(stderr) = child.stderr.take() {
        let tx = tx.clone();
        readers += 1;
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = stderr
                .take(NETWORK_INSPECT_OUTPUT_CAP)
                .read_to_end(&mut buf);
            let _ = tx.send((2, buf));
        });
    }
    drop(tx);
    let deadline = Instant::now() + Duration::from_millis(timeout_ms.max(1));
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(format!("{program} network inspect timed out"));
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(e.to_string());
            }
        }
    };
    let mut stderr_buf = Vec::new();
    let collect_deadline =
        Instant::now() + Duration::from_millis(NETWORK_INSPECT_COLLECT_MS);
    let mut received = 0usize;
    while received < readers {
        let remaining = collect_deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            break;
        }
        match rx.recv_timeout(remaining) {
            Ok((2, buf)) => {
                stderr_buf = buf;
                received += 1;
            }
            Ok(_) => received += 1,
            Err(_) => break,
        }
    }
    Ok(NetworkInspectOutcome {
        success: status.success(),
        stderr: stderr_buf,
    })
}

fn first_line(text: &str) -> String {
    text.lines().next().unwrap_or("").trim().to_string()
}

/// Load and check the container definition for webmoat config load:
/// id `webmoat-container`, kind delegated, commands start, remove, stop
/// and repair, top-level probe and state, policy.maxLifetimeMs 900000,
/// and a start argv carrying both spool volume sources, the advertise
/// host and port, the configured `--memory` limit, a dns setting with
/// no usable server, and the container network name. Failures name
/// the container.definition field, or the specific missing piece
/// beside it.
pub fn validate_container_definition(
    definition_path: &Path,
    spool_abs: &Path,
    advertise: &str,
    memory_mib: u64,
) -> Result<(), FieldError> {
    let field = "container.definition";
    let text = std::fs::read_to_string(definition_path).map_err(|e| {
        FieldError::new(
            field,
            format!("cannot read {}: {e}", definition_path.display()),
        )
    })?;
    validate_container_definition_text(
        &text,
        &definition_path.display().to_string(),
        spool_abs,
        advertise,
        memory_mib,
    )
}

/// Check container definition text without writing it to disk, used by
/// installer pre-validation before replacing any file.
pub fn validate_container_definition_content(
    text: &str,
    spool_abs: &Path,
    advertise: &str,
    memory_mib: u64,
) -> Result<(), FieldError> {
    validate_container_definition_text(
        text,
        "container definition",
        spool_abs,
        advertise,
        memory_mib,
    )
}

fn validate_container_definition_text(
    text: &str,
    label: &str,
    spool_abs: &Path,
    advertise: &str,
    memory_mib: u64,
) -> Result<(), FieldError> {
    let field = "container.definition";
    let def: Value = serde_json::from_str(text).map_err(|e| {
        FieldError::new(field, format!("invalid JSON in {label}: {e}"))
    })?;
    let obj = def.as_object().ok_or_else(|| {
        FieldError::new(field, "container definition must be a JSON object")
    })?;
    let check = |cond: bool, msg: &str| -> Result<(), FieldError> {
        if cond {
            Ok(())
        } else {
            Err(FieldError::new(field, msg.to_string()))
        }
    };
    check(
        def.get("id").and_then(Value::as_str) == Some("webmoat-container"),
        "container definition id must be webmoat-container",
    )?;
    check(
        def.get("kind").and_then(Value::as_str) == Some("delegated"),
        "container definition kind must be delegated",
    )?;
    let commands = def
        .get("commands")
        .and_then(Value::as_object)
        .ok_or_else(|| FieldError::new(field, "container definition commands missing"))?;
    for name in ["start", "remove", "stop", "repair"] {
        check(
            commands.contains_key(name),
            &format!("container definition command {name} missing"),
        )?;
    }
    check(obj.contains_key("probe"), "container definition probe missing")?;
    check(obj.contains_key("state"), "container definition state missing")?;
    let max_lifetime = def
        .get("policy")
        .and_then(|p| p.get("maxLifetimeMs"))
        .and_then(Value::as_u64);
    check(
        max_lifetime == Some(900000),
        "container definition policy.maxLifetimeMs must be 900000",
    )?;
    let args: Vec<String> = commands
        .get("start")
        .and_then(|s| s.get("args"))
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    let joined = args.join(" ");
    let in_src = spool_abs.join("in").display().to_string();
    let out_src = spool_abs.join("out").display().to_string();
    check(
        joined.contains(&in_src),
        &format!("container start argv lacks the spool in path {in_src}"),
    )?;
    check(
        joined.contains(&out_src),
        &format!("container start argv lacks the spool out path {out_src}"),
    )?;
    check(
        joined.contains(advertise),
        &format!("container start argv lacks the advertise address {advertise}"),
    )?;
    check(
        joined.contains(&format!("--memory {memory_mib}m")),
        &format!(
            "container start argv lacks the configured memory limit {memory_mib}m"
        ),
    )?;
    check(
        joined.contains("--dns 127.0.0.1"),
        "container start argv lacks the dns setting with no usable server",
    )?;
    check(
        joined.contains(&format!("--network {CONTAINER_NETWORK}")),
        "container start argv lacks the container network name",
    )?;
    check(
        joined.contains("--add-host host.docker.internal:host-gateway"),
        "container start argv lacks the host.docker.internal add-host",
    )?;
    Ok(())
}

pub fn definition_path(root: &Path, file: &str) -> PathBuf {
    root.join("bridge").join(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    // A concurrent fork can inherit an open write handle and make exec of the
    // script fail with ETXTBSY, so the two script-spawning tests run one at a time.
    #[cfg(unix)]
    static NETWORK_INSPECT_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    fn built_container_definition_passes_webmoat_checks() {
        let root = Path::new("/tmp/webstack-test-root");
        let spool = root.join("spool");
        let advertise = "http://127.0.0.1:8899";
        let def = container_definition(&spool, advertise, 4096);
        assert_eq!(def["commands"]["start"]["program"], "docker");
        let dir = std::env::temp_dir().join(format!("webstack-def-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("webmoat-container.json");
        std::fs::write(&path, serde_json::to_string_pretty(&def).unwrap()).unwrap();
        validate_container_definition(&path, &spool, advertise, 4096).unwrap();
        let start_args: Vec<String> = def["commands"]["start"]["args"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap().to_string())
            .collect();
        assert!(start_args.windows(2).any(|w| w[0] == "--dns" && w[1] == "127.0.0.1"));
        assert!(start_args
            .windows(2)
            .any(|w| w[0] == "--network" && w[1] == CONTAINER_NETWORK));
        assert!(start_args
            .windows(2)
            .any(|w| w[0] == "--add-host" && w[1] == "host.docker.internal:host-gateway"));
        assert!(start_args.windows(2).any(|w| w[0] == "--cap-drop" && w[1] == "ALL"));
        assert!(start_args.windows(2).any(|w| w[0] == "--cap-add" && w[1] == "SETUID"));
        assert!(start_args.windows(2).any(|w| w[0] == "--cap-add" && w[1] == "SETGID"));
        assert!(start_args.windows(2).any(|w| w[0] == "--cap-add" && w[1] == "KILL"));
        // A different spool path must fail with the field name.
        let err = validate_container_definition(&path, &root.join("elsewhere"), advertise, 4096)
            .unwrap_err();
        assert_eq!(err.field, "container.definition");
        // A missing dns setting must fail the same way.
        let mut stripped = def.clone();
        let args = stripped["commands"]["start"]["args"].as_array_mut().unwrap();
        args.retain(|a| a.as_str() != Some("--dns"));
        std::fs::write(&path, serde_json::to_string_pretty(&stripped).unwrap()).unwrap();
        let err = validate_container_definition(&path, &spool, advertise, 4096).unwrap_err();
        assert_eq!(err.field, "container.definition");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn managed_definitions_carry_policy_values() {
        let root = Path::new("/tmp/webstack-test-root");
        let config = root.join("custom.json");
        let config_s = config.display().to_string();
        let w = webmoat_definition(root, &config);
        assert_eq!(w["id"], "webmoat");
        assert_eq!(w["policy"]["idleAfterMs"], Value::Null);
        assert_eq!(w["demand"][0], "webmoat-container");
        assert_eq!(w["launch"]["args"][0], "run");
        assert_eq!(w["launch"]["args"][1], "--config");
        assert_eq!(w["launch"]["args"][2], config_s);
        assert_eq!(w["launch"]["args"][3], "--bridge-endpoint");
        assert_eq!(w["launch"]["args"][4], "<state>/endpoint");
        assert_eq!(
            w["observe"]["status"]["args"],
            json!(["status", "--config", config_s])
        );
        assert_eq!(
            w["commands"]["stop"]["args"],
            json!(["stop", "--config", config_s])
        );
        let g = gatehouse_definition(root, &config);
        assert_eq!(g["id"], "gatehouse");
        assert_eq!(g["policy"]["idleAfterMs"], 900000);
        assert_eq!(g["dependencies"].as_array().unwrap().len(), 0);
        assert_eq!(
            g["launch"]["args"],
            json!(["run", "--config", config_s])
        );
        assert_eq!(
            g["observe"]["status"]["args"],
            json!(["status", "--config", config_s])
        );
        assert_eq!(
            g["commands"]["stop"]["args"],
            json!(["stop", "--config", config_s])
        );
    }

    #[test]
    fn network_state_maps_inspect_outcomes() {
        assert_eq!(network_state(Some(true)), NetworkState::Present);
        assert_eq!(network_state(Some(false)), NetworkState::Missing);
        assert_eq!(network_state(None), NetworkState::RuntimeUnavailable);
    }

    #[test]
    fn first_line_takes_one_trimmed_line() {
        assert_eq!(first_line("a\nb\n"), "a");
        assert_eq!(first_line("  spaced  \nnext"), "spaced");
        assert_eq!(first_line(""), "");
    }

    #[test]
    fn container_image_constant_is_generic_and_pinned_by_digest() {
        let prefix = "webmoat-container@sha256:";
        assert!(
            CONTAINER_IMAGE.starts_with(prefix),
            "image must use the generic product name: {CONTAINER_IMAGE}"
        );
        let digest = &CONTAINER_IMAGE[prefix.len()..];
        assert_eq!(digest.len(), 64, "digest must be 64 hex characters");
        assert!(
            digest
                .chars()
                .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c)),
            "digest must be lowercase hex: {digest}"
        );
        assert!(
            !CONTAINER_IMAGE.to_ascii_lowercase().contains("firecrawl"),
            "external component name must not be a code entity"
        );
        let root = Path::new("/tmp/webstack-test-root");
        let spool = root.join("spool");
        let def = container_definition(&spool, "http://127.0.0.1:8899", 4096);
        let args = def["commands"]["start"]["args"]
            .as_array()
            .expect("start args");
        assert_eq!(
            args.last().and_then(Value::as_str),
            Some(CONTAINER_IMAGE),
            "container start argv must end with CONTAINER_IMAGE"
        );
    }

    #[cfg(unix)]
    #[test]
    fn network_inspect_times_out_hung_command() {
        use std::os::unix::fs::PermissionsExt;
        let _guard = NETWORK_INSPECT_TEST_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!(
            "webstack-def-timeout-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let script = dir.join("hang.sh");
        std::fs::write(&script, "#!/bin/sh\nexec sleep 5\n").unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        let started = std::time::Instant::now();
        let err = network_inspect(&script.display().to_string(), "webmoat-net", 150)
            .unwrap_err();
        assert!(err.contains("timed out"), "err: {err}");
        assert!(
            started.elapsed() < std::time::Duration::from_secs(3),
            "hung inspect blocked for {:?}",
            started.elapsed()
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn network_inspect_maps_exit_and_stderr() {
        use std::os::unix::fs::PermissionsExt;
        let _guard = NETWORK_INSPECT_TEST_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!(
            "webstack-def-outcome-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let ok = dir.join("ok.sh");
        std::fs::write(&ok, "#!/bin/sh\nexit 0\n").unwrap();
        std::fs::set_permissions(&ok, std::fs::Permissions::from_mode(0o755)).unwrap();
        let outcome = network_inspect(&ok.display().to_string(), "webmoat-net", 2000).unwrap();
        assert!(outcome.success);
        let missing = dir.join("missing.sh");
        std::fs::write(&missing, "#!/bin/sh\necho 'network webmoat-net not found' >&2\nexit 1\n")
            .unwrap();
        std::fs::set_permissions(&missing, std::fs::Permissions::from_mode(0o755)).unwrap();
        let outcome = network_inspect(&missing.display().to_string(), "webmoat-net", 2000).unwrap();
        assert!(!outcome.success);
        assert!(
            String::from_utf8_lossy(&outcome.stderr).contains("not found"),
            "stderr missing"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}

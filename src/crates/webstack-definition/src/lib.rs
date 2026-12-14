//! Bridge definition builders and the container definition checks.
//! The installer writes the three definitions (`webmoat`,
//! `webmoat-container`, `gatehouse`) with resolved absolute paths under
//! each root's `bridge/` directory. No definition carries a secret, a
//! host list, or task data. The container definition carries the full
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
    "webmoat-firecrawl@sha256:d83f28a284e78c79e78d3ee5c31cf2595961c6272c863938d8ef0da6d1fb4bfb";
pub const CONTAINER_NAME: &str = "webmoat-container";
pub const CONTAINER_NETWORK: &str = "webmoat-net";

fn root_string(root: &Path) -> String {
    root.display().to_string()
}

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
pub fn webmoat_definition(root: &Path) -> Value {
    let program = bin_path(root, "webmoat");
    json!({
        "v": 1,
        "id": "webmoat",
        "kind": "managed",
        "launch": {
            "program": program,
            "args": ["run", "--config", format!("{}/config.json", root_string(root)), "--bridge-endpoint", "<state>/endpoint"],
        },
        "observe": {
            "status": {"program": program, "args": ["status"], "timeoutMs": 2000},
            "lock": format!("{}/webmoat.lock", root_string(root)),
            "log": format!("{}/webmoat.log", root_string(root)),
            "ready": {"lockPhase": "ready"},
            "staleAfterMs": 5000,
        },
        "commands": {
            "stop": {"program": program, "args": ["stop"], "timeoutMs": 20000},
        },
        "demand": ["webmoat-container"],
        "dependencies": [],
        "policy": policy(10000, 10000, 2, None, None),
    })
}

/// The gatehouse managed definition. Gatehouse idleAfterMs 900000 is the
/// whole-stack TTL in bridged mode. It carries no dependencies: it calls
/// webmoat over loopback at task time.
pub fn gatehouse_definition(root: &Path) -> Value {
    let program = bin_path(root, "gatehouse");
    json!({
        "v": 1,
        "id": "gatehouse",
        "kind": "managed",
        "launch": {
            "program": program,
            "args": ["run", "--config", format!("{}/config.json", root_string(root))],
        },
        "observe": {
            "status": {"program": program, "args": ["status"], "timeoutMs": 2000},
            "lock": format!("{}/gatehouse.lock", root_string(root)),
            "log": format!("{}/gatehouse.log", root_string(root)),
            "ready": {"lockPhase": "ready"},
            "staleAfterMs": 5000,
        },
        "commands": {
            "stop": {"program": program, "args": ["stop"], "timeoutMs": 20000},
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

/// Check that the container network exists. Read-only: the operator
/// creates the network (spec 01, Deployment modes).
pub fn container_network_check(network: &str) -> NetworkCheck {
    match std::process::Command::new("docker")
        .args(["network", "inspect", network])
        .stdin(std::process::Stdio::null())
        .output()
    {
        Ok(out) if out.status.success() => NetworkCheck {
            state: NetworkState::Present,
            detail: None,
        },
        Ok(out) => NetworkCheck {
            state: NetworkState::Missing,
            detail: Some(first_line(&String::from_utf8_lossy(&out.stderr))),
        },
        Err(e) => NetworkCheck {
            state: NetworkState::RuntimeUnavailable,
            detail: Some(e.to_string()),
        },
    }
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
    let def: Value = serde_json::from_str(&text).map_err(|e| {
        FieldError::new(
            field,
            format!("invalid JSON in {}: {e}", definition_path.display()),
        )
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
        let w = webmoat_definition(root);
        assert_eq!(w["id"], "webmoat");
        assert_eq!(w["policy"]["idleAfterMs"], Value::Null);
        assert_eq!(w["demand"][0], "webmoat-container");
        let g = gatehouse_definition(root);
        assert_eq!(g["id"], "gatehouse");
        assert_eq!(g["policy"]["idleAfterMs"], 900000);
        assert_eq!(g["dependencies"].as_array().unwrap().len(), 0);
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

}

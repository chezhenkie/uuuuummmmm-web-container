//! Bridge definition builders and the container definition checks.
//! The installer writes the three definitions (`webmoat`,
//! `webmoat-container`, `gatehouse`) with resolved absolute paths under
//! each root's `bridge/` directory. No definition carries a secret, a
//! host list, or task data. The container definition carries the full
//! Docker or Podman argv; the bridge runs it unchanged.
//!
//! The image reference is digest-pinned to the Phase 3 build: two
//! builds from container/build.lock gave this one digest.

use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use webstack_core::binary_file_name;
use webstack_core::FieldError;

/// Digest-pinned image reference written into the container
/// definition. Rebuilds from container/build.lock reproduce it.
pub const CONTAINER_IMAGE: &str =
    "webmoat-firecrawl@sha256:581627c785e4efc3daa5a8b59412bea9e5c1664b92d20d08167b168f7a382419";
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

/// The delegated container definition. `runtime` is `podman` or `docker`
/// as written by the installer. The start argv carries the spool mounts,
/// the container network, the proxy environment from the advertise value,
/// and the runtime isolation flags. It is proved at the Phase 3 build.
/// `memory_mib` is the operator's configured container memory limit
/// from webmoat config `container.memoryMiB`; this builder holds no
/// value of its own and no fallback.
pub fn container_definition(
    spool_abs: &Path,
    advertise: &str,
    runtime: &str,
    memory_mib: u64,
) -> Value {
    let in_mount = format!(
        "type=bind,src={},dst=/spool/in,readonly",
        spool_abs.join("in").display()
    );
    let out_mount = format!(
        "type=bind,src={},dst=/spool/out",
        spool_abs.join("out").display()
    );
    // No usable nameserver in the container: the image ships an
    // empty resolv.conf (spec 04) and the runtime must not write
    // host nameservers into it. Podman accepts a none dns value;
    // Docker gets the loopback address, where nothing listens.
    let dns_value = if runtime == "docker" { "127.0.0.1" } else { "none" };
    json!({
        "v": 1,
        "id": "webmoat-container",
        "kind": "delegated",
        "commands": {
            "start": {
                "program": runtime,
                "args": [
                    "run", "-d", "--name", CONTAINER_NAME,
                    "--network", CONTAINER_NETWORK,
                    "--annotation", EGRESS_LOCK_ANNOTATION,
                    "--dns", dns_value,
                    "--read-only",
                    "--cap-drop", "ALL",
                    "--security-opt", "no-new-privileges",
                    "--mount", in_mount,
                    "--mount", out_mount,
                    "--tmpfs", "/run",
                    "--tmpfs", "/tmp",
                    "--env", format!("HTTP_PROXY={advertise}"),
                    "--env", format!("HTTPS_PROXY={advertise}"),
                    "--env", format!("http_proxy={advertise}"),
                    "--env", format!("https_proxy={advertise}"),
                    "--env", "NO_PROXY=localhost,127.0.0.1",
                    "--env", "no_proxy=localhost,127.0.0.1",
                    "--memory", format!("{memory_mib}m"),
                    "--cpus", "4",
                    "--pids-limit", "512",
                    CONTAINER_IMAGE,
                ],
                "timeoutMs": 30000,
            },
            "remove": {"program": runtime, "args": ["rm", "--ignore", CONTAINER_NAME], "timeoutMs": 30000},
            "stop": {"program": runtime, "args": ["rm", "--force", "--ignore", CONTAINER_NAME], "timeoutMs": 30000},
            "repair": {"program": runtime, "args": ["stop", CONTAINER_NAME], "timeoutMs": 30000},
        },
        "probe": {"program": runtime, "args": ["inspect", "--format", "{{.State.Health.Status}}", CONTAINER_NAME], "timeoutMs": 2000, "expectExit": 0, "expectOutput": "healthy"},
        "state": {"program": runtime, "args": ["inspect", "--format", "{{.State.Status}} {{.State.ExitCode}}", CONTAINER_NAME], "timeoutMs": 2000, "format": ["status", "exitCode"]},
        "dependencies": [],
        "policy": policy(15000, 10000, 0, Some(900000), None),
    })
}

/// Choose the runtime program name for a fresh definition: podman when
/// found on PATH, else docker when found, else podman as the default
/// with `found` false so the installer can warn.
pub fn detect_runtime() -> (String, bool) {
    for candidate in ["podman", "docker"] {
        if on_path(candidate) {
            return (candidate.to_string(), true);
        }
    }
    ("podman".to_string(), false)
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
    on_path("podman") || on_path("docker")
}

/// Load and check the container definition for webmoat config load:
/// id `webmoat-container`, kind delegated, commands start, remove, stop
/// and repair, top-level probe and state, policy.maxLifetimeMs 900000,
/// and a start argv carrying both spool volume sources, the advertise
/// host and port, and the configured `--memory` limit. Failures name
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
        joined.contains(EGRESS_LOCK_ANNOTATION),
        "container start argv lacks the egress lock annotation",
    )?;
    Ok(())
}

/// The annotation value the egress route-lock hook matches on.
pub const EGRESS_LOCK_ANNOTATION: &str = "webmoat.egress.lock=true";

/// Path form a container runtime inside a virtual machine sees for a
/// host root path. A Windows drive path maps to its /mnt/<drive>
/// mount; any other path is returned with forward slashes.
pub fn guest_visible_path(path: &Path) -> String {
    let text = path.display().to_string().replace('\\', "/");
    let bytes = text.as_bytes();
    if bytes.len() >= 2 && bytes[1] == b':' && bytes[0].is_ascii_alphabetic() {
        let drive = (bytes[0] as char).to_ascii_lowercase();
        return format!("/mnt/{}{}", drive, &text[2..]);
    }
    text
}

/// The egress route-lock hook script with the proxy host baked in.
/// It runs in the container network namespace at createContainer,
/// before container processes start. It deletes the default routes
/// and keeps only a route to the proxy host, so direct egress has
/// no route; the container runs cap-dropped and cannot restore one.
pub fn egress_hook_script(proxy_host: &str) -> String {
    let host: String = proxy_host.chars().filter(|c| *c != '\'').collect();
    format!(
        "#!/bin/sh\n\
         # Egress route lock. Deletes the default routes and keeps only\n\
         # the proxy host route, so direct egress has no route.\n\
         proxy_host='{host}'\n\
         gw4=$(ip route show default 2>/dev/null | awk '{{print $3; exit}}')\n\
         gw6=$(ip -6 route show default 2>/dev/null | awk '{{print $3; exit}}')\n\
         sysctl -w net.ipv6.conf.all.accept_ra=0 >/dev/null 2>&1 || true\n\
         if [ -z \"$gw4\" ] && [ -z \"$gw6\" ]; then exit 1; fi\n\
         if [ -n \"$gw4\" ]; then ip route del default || exit 1; fi\n\
         if [ -n \"$gw6\" ]; then ip -6 route del default || exit 1; fi\n\
         case \"$proxy_host\" in\n\
         *:*) if [ -n \"$gw6\" ]; then ip -6 route add \"$proxy_host\" via \"$gw6\" 2>/dev/null || true; fi ;;\n\
         *) if [ -n \"$gw4\" ]; then ip route add \"$proxy_host\" via \"$gw4\" 2>/dev/null || true; fi ;;\n\
         esac\n\
         exit 0\n"
    )
}

/// The OCI hook configuration for the egress route lock. It fires at
/// createContainer on containers carrying the lock annotation.
pub fn egress_hook_json(script_path: &str) -> String {
    let value = json!({
        "version": "1.0.0",
        "hook": {"path": script_path},
        "when": {"annotations": {"^webmoat\\.egress\\.lock$": ".+"}},
        "stages": ["createContainer"],
    });
    format!("{}\n", serde_json::to_string_pretty(&value).unwrap_or_default())
}

/// The containers.conf.d snippet that registers the hooks directory
/// holding the egress route-lock hook configuration.
pub fn egress_hooks_conf(hooks_dir: &str) -> String {
    format!("[engine]\nhooks_dir=[\"{hooks_dir}\"]\n")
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
        let def = container_definition(&spool, advertise, "podman", 4096);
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
        assert!(start_args.windows(2).any(|w| w[0] == "--dns" && w[1] == "none"));
        assert!(start_args
            .windows(2)
            .any(|w| w[0] == "--annotation" && w[1] == EGRESS_LOCK_ANNOTATION));
        // A different spool path must fail with the field name.
        let err = validate_container_definition(&path, &root.join("elsewhere"), advertise, 4096)
            .unwrap_err();
        assert_eq!(err.field, "container.definition");
        // A missing egress lock annotation must fail the same way.
        let mut stripped = def.clone();
        let args = stripped["commands"]["start"]["args"].as_array_mut().unwrap();
        args.retain(|a| a.as_str() != Some(EGRESS_LOCK_ANNOTATION));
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
    fn egress_hook_files_carry_proxy_and_annotation() {
        let script = egress_hook_script("172.27.128.1");
        assert!(script.starts_with("#!/bin/sh"));
        assert!(script.contains("proxy_host='172.27.128.1'"));
        assert!(script.contains("ip route del default"));
        assert!(script.contains("accept_ra=0"));
        let hook: Value =
            serde_json::from_str(&egress_hook_json("/mnt/c/root/bridge/hooks/route-lock.sh"))
                .unwrap();
        assert_eq!(hook["hook"]["path"], "/mnt/c/root/bridge/hooks/route-lock.sh");
        assert_eq!(hook["stages"][0], "createContainer");
        let annotations = hook["when"]["annotations"].as_object().unwrap();
        assert!(annotations.contains_key("^webmoat\\.egress\\.lock$"));
        assert_eq!(
            egress_hooks_conf("/mnt/c/root/bridge/hooks"),
            "[engine]\nhooks_dir=[\"/mnt/c/root/bridge/hooks\"]\n"
        );
    }

    #[test]
    fn guest_visible_path_maps_windows_drives_only() {
        if cfg!(windows) {
            assert_eq!(
                guest_visible_path(Path::new("C:\\roots\\webmoat")),
                "/mnt/c/roots/webmoat"
            );
        } else {
            assert_eq!(
                guest_visible_path(Path::new("/mnt/c/roots/webmoat")),
                "/mnt/c/roots/webmoat"
            );
            assert_eq!(
                guest_visible_path(Path::new("/srv/webmoat")),
                "/srv/webmoat"
            );
        }
    }
}

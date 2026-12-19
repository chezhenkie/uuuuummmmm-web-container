//! Phase 1 process-form evidence for webmoat: install with the managed
//! marker, run to ready in the lock, second run exits 4, wrong token
//! gets 401, plain status exits 0, stop removes lock and endpoint.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

fn exe_name() -> &'static str {
    if cfg!(windows) { "webmoat.exe" } else { "webmoat" }
}

fn temp_root() -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!("webmoat-process-test-{}-{nanos}", std::process::id()))
}

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_webmoat")
}

fn run_output(program: &Path, args: &[&str]) -> std::process::Output {
    Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .expect("run binary")
}

fn wait_ready(lock_path: &Path) -> bool {
    let deadline = Instant::now() + Duration::from_secs(20);
    while Instant::now() < deadline {
        if let Ok(text) = std::fs::read_to_string(lock_path) {
            if text.contains("\"phase\":\"ready\"") {
                return true;
            }
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    false
}

fn raw_get(port: u16, path: &str) -> String {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect control");
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .expect("read timeout");
    write!(
        stream,
        "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
    )
    .expect("write request");
    let mut buf = String::new();
    let _ = stream.read_to_string(&mut buf);
    buf
}

fn endpoint_token(root: &Path) -> String {
    let text = std::fs::read_to_string(root.join("endpoint.json")).expect("endpoint file");
    let marker = "\"token\":\"";
    let start = text.find(marker).expect("token field") + marker.len();
    text[start..].chars().take_while(|c| c.is_ascii_hexdigit()).collect()
}

fn raw_get_auth(port: u16, path: &str, token: &str) -> String {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect control");
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .expect("read timeout");
    write!(
        stream,
        "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAuthorization: Bearer {token}\r\nConnection: close\r\n\r\n"
    )
    .expect("write request");
    let mut buf = String::new();
    let _ = stream.read_to_string(&mut buf);
    buf
}

fn endpoint_port(root: &Path) -> u16 {
    let text = std::fs::read_to_string(root.join("endpoint.json")).expect("endpoint file");
    let marker = "\"port\":";
    let start = text.find(marker).expect("port field") + marker.len();
    let digits: String = text[start..]
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    digits.parse().expect("port number")
}

#[test]
fn process_form_install_run_status_stop() {
    let root = temp_root();
    let config = root.join("config.json");
    let built = PathBuf::from(bin());

    let install = run_output(
        &built,
        &[
            "install",
            "--config",
            config.to_str().unwrap(),
            "--no-autostart",
        ],
    );
    assert!(install.status.success(), "install failed: {install:?}");
    assert!(root.join("webmoat-managed.json").exists());
    assert!(root.join("bridge/webmoat.json").exists());
    assert!(root.join("bridge/webmoat-container.json").exists());
    assert!(root.join("spool/in").is_dir());
    let installed = root.join(exe_name());
    assert!(installed.is_file(), "installed exe missing");

    let mut child = Command::new(&installed)
        .args(["run", "--config", config.to_str().unwrap()])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn run");
    let ready = wait_ready(&root.join("webmoat.lock"));
    if !ready {
        let _ = child.kill();
        panic!("webmoat did not reach ready");
    }

    let second = run_output(
        &installed,
        &["run", "--config", config.to_str().unwrap()],
    );
    assert_eq!(second.status.code(), Some(4), "second run must exit 4");

    let port = endpoint_port(&root);
    let response = raw_get(port, "/v1/status");
    assert!(response.contains("401"), "no-token status must be 401: {response}");
    let token = endpoint_token(&root);
    let authed = raw_get_auth(port, "/v1/status", &token);
    assert!(
        authed.contains("\"code\":null"),
        "status container code null without a batch: {authed}"
    );

    let status = run_output(
        &installed,
        &["status", "--config", config.to_str().unwrap()],
    );
    assert!(status.status.success(), "status must exit 0");
    let text = String::from_utf8_lossy(&status.stdout);
    assert!(text.starts_with("binary "), "status first row: {text}");
    assert!(
        text.lines()
            .next()
            .unwrap_or("")
            .ends_with(&format!(" {}", env!("CARGO_PKG_VERSION"))),
        "status binary row carries package version: {text}"
    );
    assert!(text.contains("\nresult: "), "status result row: {text}");

    let stop = run_output(
        &installed,
        &["stop", "--config", config.to_str().unwrap()],
    );
    assert!(stop.status.success(), "stop failed: {stop:?}");
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(100));
            }
            _ => {
                let _ = child.kill();
                panic!("webmoat did not exit after stop");
            }
        }
    }
    assert!(!root.join("webmoat.lock").exists());
    assert!(!root.join("endpoint.json").exists());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn version_cli_matches_package_version() {
    let output = run_output(Path::new(bin()), &["version"]);
    assert!(output.status.success(), "version failed: {output:?}");
    let text = String::from_utf8_lossy(&output.stdout);
    assert_eq!(
        text.trim(),
        format!("webmoat {}", env!("CARGO_PKG_VERSION"))
    );
}

fn raw_request(port: u16, method: &str, path: &str, body: &str) -> String {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect");
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .expect("read timeout");
    write!(
        stream,
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .expect("write request");
    let mut buf = String::new();
    let _ = stream.read_to_string(&mut buf);
    buf
}

fn raw_request_auth(port: u16, method: &str, path: &str, body: &str, token: &str) -> String {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect");
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .expect("read timeout");
    write!(
        stream,
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAuthorization: Bearer {token}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )
    .expect("write request");
    let mut buf = String::new();
    let _ = stream.read_to_string(&mut buf);
    buf
}

fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0")
        .expect("bind probe")
        .local_addr()
        .expect("probe addr")
        .port()
}

#[test]
fn control_body_caps_and_close() {
    let root = temp_root();
    let config = root.join("config.json");
    let built = PathBuf::from(bin());
    let install = run_output(
        &built,
        &[
            "install",
            "--config",
            config.to_str().unwrap(),
            "--no-autostart",
        ],
    );
    assert!(install.status.success(), "install failed: {install:?}");
    let text = std::fs::read_to_string(&config).expect("config");
    let text = text.replace(
        "\"bind\": \"127.0.0.1:8899\"",
        &format!("\"bind\": \"127.0.0.1:{}\"", free_port()),
    );
    std::fs::write(&config, text).expect("write config");

    let installed = root.join(exe_name());
    let mut child = Command::new(&installed)
        .args(["run", "--config", config.to_str().unwrap()])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn run");
    if !wait_ready(&root.join("webmoat.lock")) {
        let _ = child.kill();
        panic!("webmoat did not reach ready");
    }
    let port = endpoint_port(&root);
    let token = endpoint_token(&root);

    // 4 KiB cap on the control routes.
    let body = "x".repeat(5 * 1024);
    let resp = raw_request_auth(port, "POST", "/v1/reload", &body, &token);
    assert!(resp.contains("413"), "reload cap: {resp}");
    assert!(resp.contains("oversize"), "reload cap body: {resp}");

    // 32 KiB cap on task submit.
    let body = "x".repeat(33 * 1024);
    let resp = raw_request(port, "POST", "/v1/tasks", &body);
    assert!(resp.contains("413"), "task cap: {resp}");
    let body = "x".repeat(31 * 1024);
    let resp = raw_request(port, "POST", "/v1/tasks", &body);
    assert!(!resp.contains("413"), "task route takes 31 KiB: {resp}");

    // Every response closes the connection.
    let resp = raw_request_auth(port, "GET", "/v1/status", "", &token);
    assert!(
        resp.to_lowercase().contains("connection: close"),
        "close header: {resp}"
    );

    let stop = run_output(
        &installed,
        &["stop", "--config", config.to_str().unwrap()],
    );
    assert!(stop.status.success(), "stop failed: {stop:?}");
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(100));
            }
            _ => {
                let _ = child.kill();
                panic!("webmoat did not stop");
            }
        }
    }
    let _ = std::fs::remove_dir_all(&root);
}

fn envelope(task_id: &str, client: &str, urls: &[&str]) -> String {
    let urls_json = urls
        .iter()
        .map(|u| format!("\"{u}\""))
        .collect::<Vec<_>>()
        .join(",");
    format!(
        "{{\"v\":1,\"taskId\":\"{task_id}\",\"client\":\"{client}\",\"query\":\"when?\",\"urls\":[{urls_json}],\"engine\":\"chromium\",\"budget\":{{\"bodyBytes\":4194304,\"answerTokens\":512}},\"deadlineMs\":60000,\"schema\":\"record-v1\",\"createdAt\":\"2026-01-01T00:00:00.000Z\"}}"
    )
}

#[test]
fn task_admission_and_container_start_failure() {
    let root = temp_root();
    let config = root.join("config.json");
    let built = PathBuf::from(bin());
    let install = run_output(
        &built,
        &[
            "install",
            "--config",
            config.to_str().unwrap(),
            "--no-autostart",
        ],
    );
    assert!(install.status.success(), "install failed: {install:?}");
    // Add one client and move the egress bind off the shared default
    // port so this test can run beside the process-form test.
    let mut text = std::fs::read_to_string(&config).expect("config");
    assert!(text.contains("\"clients\": {}"), "template clients row missing");
    assert!(
        text.contains("\"profile\": \"standard\""),
        "template screen profile row missing"
    );
    text = text.replace(
        "\"clients\": {}",
        "\"clients\": {\"proj-a\": {\"hosts\": [\"example.com\"], \"pendingMax\": 16}}",
    );
    text = text.replace(
        "\"bind\": \"127.0.0.1:8899\"",
        &format!("\"bind\": \"127.0.0.1:{}\"", free_port()),
    );
    std::fs::write(&config, text).expect("write config");

    let installed = root.join(exe_name());
    let mut child = Command::new(&installed)
        .args(["run", "--config", config.to_str().unwrap()])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn run");
    let ready = wait_ready(&root.join("webmoat.lock"));
    if !ready {
        let _ = child.kill();
        panic!("webmoat did not reach ready");
    }
    let port = endpoint_port(&root);

    // Unknown client: 403 unknown_client.
    let resp = raw_request(
        port,
        "POST",
        "/v1/tasks",
        &envelope("task-adm01", "nobody", &["https://example.com/"]),
    );
    assert!(resp.contains("403"), "unknown client status: {resp}");
    assert!(resp.contains("unknown_client"), "resp: {resp}");

    // Denied host: 403 host_denied naming the host.
    let resp = raw_request(
        port,
        "POST",
        "/v1/tasks",
        &envelope("task-adm02", "proj-a", &["https://other.test/page"]),
    );
    assert!(resp.contains("403"), "denied host status: {resp}");
    assert!(resp.contains("host_denied"), "resp: {resp}");
    assert!(resp.contains("other.test"), "resp: {resp}");

    // Bad schema: 400 invalid.
    let resp = raw_request(
        port,
        "POST",
        "/v1/tasks",
        &envelope("task-adm03", "proj-a", &["https://example.com/"]).replace("record-v1", "record-v9"),
    );
    assert!(resp.contains("400"), "bad schema status: {resp}");

    // Get and cancel of an unknown task: 404.
    let resp = raw_request(port, "GET", "/v1/tasks/task-none1", "");
    assert!(resp.contains("404"), "get unknown: {resp}");
    let resp = raw_request(port, "POST", "/v1/tasks/task-none1/cancel", "{}");
    assert!(resp.contains("404"), "cancel unknown: {resp}");

    // Valid task: 202 queued, then the standalone container start
    // fails (no image is built yet) and the task completes failed
    // with container_start.
    let body = envelope("task-adm04", "proj-a", &["https://example.com/page"]);
    let resp = raw_request(port, "POST", "/v1/tasks", &body);
    assert!(resp.contains("202"), "accepted status: {resp}");
    assert!(resp.contains("\"task-adm04\""), "resp: {resp}");
    let deadline = Instant::now() + Duration::from_secs(30);
    let final_resp = loop {
        let resp = raw_request(port, "GET", "/v1/tasks/task-adm04", "");
        if resp.contains("\"done\"") {
            break resp;
        }
        assert!(Instant::now() < deadline, "task never completed: {resp}");
        std::thread::sleep(Duration::from_millis(250));
    };
    assert!(final_resp.contains("container_start"), "resp: {final_resp}");

    // Idempotent replay of the same canonical body after completion.
    let resp = raw_request(port, "POST", "/v1/tasks", &body);
    assert!(resp.contains("202"), "replay status: {resp}");

    // Cancelling a done task conflicts.
    let resp = raw_request(port, "POST", "/v1/tasks/task-adm04/cancel", "{}");
    assert!(resp.contains("409"), "cancel done: {resp}");

    let stop = run_output(
        &installed,
        &["stop", "--config", config.to_str().unwrap()],
    );
    assert!(stop.status.success(), "stop failed: {stop:?}");
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(100));
            }
            _ => {
                let _ = child.kill();
                panic!("webmoat did not exit after stop");
            }
        }
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn bridged_run_held_demand_maps_to_busy_record() {
    use webmoat_bridge::fake::{FakeBridge, Reply};

    let root = temp_root();
    let config = root.join("config.json");
    let built = PathBuf::from(bin());
    let install = run_output(
        &built,
        &[
            "install",
            "--config",
            config.to_str().unwrap(),
            "--no-autostart",
        ],
    );
    assert!(install.status.success(), "install failed: {install:?}");
    let mut text = std::fs::read_to_string(&config).expect("config");
    text = text.replace(
        "\"clients\": {}",
        "\"clients\": {\"proj-a\": {\"hosts\": [\"example.com\"], \"pendingMax\": 16}}",
    );
    text = text.replace(
        "\"bind\": \"127.0.0.1:8899\"",
        &format!("\"bind\": \"127.0.0.1:{}\"", free_port()),
    );
    std::fs::write(&config, text).expect("write config");

    // Fake bridge scripted to hold the demand. The run passes the
    // fake discovery file as --bridge-endpoint, so the bridged
    // runtime (not the standalone commands) must own the batch.
    let state_dir = root.join("bridge-state");
    std::fs::create_dir_all(&state_dir).expect("state dir");
    let mut fake = FakeBridge::start(&state_dir).await;
    fake.script_demand(Reply::Json(serde_json::json!({
        "v":1,"ok":false,"error":"refused","reason":"held",
        "service":"webmoat-container","phase":"held","retries":1,"expiresAt":null
    })));

    let installed = root.join(exe_name());
    let mut child = Command::new(&installed)
        .args([
            "run",
            "--config",
            config.to_str().unwrap(),
            "--bridge-endpoint",
            fake.discovery_path().to_str().unwrap(),
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn run");
    let ready = wait_ready(&root.join("webmoat.lock"));
    if !ready {
        let _ = child.kill();
        panic!("webmoat did not reach ready");
    }
    let port = endpoint_port(&root);

    let body = envelope("task-brdg01", "proj-a", &["https://example.com/page"]);
    let resp = raw_request(port, "POST", "/v1/tasks", &body);
    assert!(resp.contains("202"), "accepted status: {resp}");
    let deadline = Instant::now() + Duration::from_secs(30);
    let final_resp = loop {
        let resp = raw_request(port, "GET", "/v1/tasks/task-brdg01", "");
        if resp.contains("\"done\"") {
            break resp;
        }
        assert!(Instant::now() < deadline, "task never completed: {resp}");
        tokio::time::sleep(Duration::from_millis(250)).await;
    };
    assert!(final_resp.contains("\"busy\""), "resp: {final_resp}");
    assert!(final_resp.contains("bridge_held"), "resp: {final_resp}");
    assert!(fake.demand_count() >= 1, "fake saw no demand");

    // Plain status polls the bridge for the webmoat entry row. The
    // fake holds no webmoat entry while idle, so the row prints
    // none values instead of the old path-only row.
    let status = run_output(
        &installed,
        &["status", "--config", config.to_str().unwrap()],
    );
    assert!(status.status.success(), "status must exit 0");
    let text = String::from_utf8_lossy(&status.stdout);
    assert!(
        text.contains("phase=none reason=none retries=none"),
        "bridge row must come from the poll: {text}"
    );

    let stop = run_output(
        &installed,
        &["stop", "--config", config.to_str().unwrap()],
    );
    assert!(stop.status.success(), "stop failed: {stop:?}");
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if Instant::now() < deadline => {
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
            _ => {
                let _ = child.kill();
                panic!("webmoat did not exit after stop");
            }
        }
    }
    let _ = std::fs::remove_dir_all(&root);
}

fn raw_request_hash(port: u16, method: &str, path: &str, body: &str, hash: Option<&str>) -> String {
    let head = match hash {
        Some(h) => format!("bodyHash: {h}\r\n"),
        None => String::new(),
    };
    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect");
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .expect("read timeout");
    write!(
        stream,
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\n{head}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .expect("write request");
    let mut buf = String::new();
    let _ = stream.read_to_string(&mut buf);
    buf
}

fn head_field(response: &str, name: &str) -> Option<String> {
    response
        .split("\r\n\r\n")
        .next()
        .unwrap_or("")
        .lines()
        .filter_map(|line| line.split_once(':'))
        .find(|(k, _)| k.eq_ignore_ascii_case(name))
        .map(|(_, v)| v.trim().to_string())
}

#[test]
fn body_hash_carrier_verifies_and_fails_closed() {
    let root = temp_root();
    let config = root.join("config.json");
    let built = PathBuf::from(bin());
    let install = run_output(
        &built,
        &[
            "install",
            "--config",
            config.to_str().unwrap(),
            "--no-autostart",
        ],
    );
    assert!(install.status.success(), "install failed: {install:?}");
    let mut text = std::fs::read_to_string(&config).expect("config");
    assert!(text.contains("\"clients\": {}"), "template clients row missing");
    assert!(
        text.contains("\"profile\": \"standard\""),
        "template screen profile row missing"
    );
    text = text.replace(
        "\"clients\": {}",
        "\"clients\": {\"proj-a\": {\"hosts\": [\"example.com\"], \"pendingMax\": 16}}",
    );
    text = text.replace(
        "\"bind\": \"127.0.0.1:8899\"",
        &format!("\"bind\": \"127.0.0.1:{}\"", free_port()),
    );
    std::fs::write(&config, text).expect("write config");

    let installed = root.join(exe_name());
    let mut child = Command::new(&installed)
        .args(["run", "--config", config.to_str().unwrap()])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn run");
    if !wait_ready(&root.join("webmoat.lock")) {
        let _ = child.kill();
        panic!("webmoat did not reach ready");
    }
    let port = endpoint_port(&root);
    let body = envelope("task-hash1", "proj-a", &["https://example.com/page"]);

    // A wrong carried hash fails closed before parsing, with no body bytes.
    let wrong = format!("blake3:{}", "0".repeat(64));
    let resp = raw_request_hash(port, "POST", "/v1/tasks", &body, Some(&wrong));
    assert!(resp.contains("400"), "wrong hash status: {resp}");
    assert!(resp.contains("hash-mismatch"), "wrong hash code: {resp}");
    assert!(!resp.contains("when?"), "error carries the body: {resp}");

    // A malformed carrier fails closed the same way.
    let resp = raw_request_hash(port, "POST", "/v1/tasks", &body, Some("not-a-hash"));
    assert!(resp.contains("hash-mismatch"), "malformed code: {resp}");

    // The exact bytes carry and verify.
    let good = webstack_hash::digest(body.as_bytes());
    let resp = raw_request_hash(port, "POST", "/v1/tasks", &body, Some(&good));
    assert!(resp.contains("202"), "correct hash status: {resp}");

    // The state reply carries its own hash beside the body.
    let resp = raw_request(port, "GET", "/v1/tasks/task-hash1", "");
    let carried = head_field(&resp, "bodyHash").expect("state bodyHash head field");
    let reply_body = resp.split("\r\n\r\n").nth(1).unwrap_or("");
    assert_eq!(carried, webstack_hash::digest(reply_body.as_bytes()));

    // Absent is accepted in v1.
    let resp = raw_request(
        port,
        "POST",
        "/v1/tasks",
        &envelope("task-hash2", "proj-a", &["https://example.com/page"]),
    );
    assert!(resp.contains("202"), "absent hash status: {resp}");

    let stop = run_output(&installed, &["stop", "--config", config.to_str().unwrap()]);
    assert!(stop.status.success(), "stop failed: {stop:?}");
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(100));
            }
            _ => {
                let _ = child.kill();
                panic!("webmoat did not exit after stop");
            }
        }
    }
    let _ = std::fs::remove_dir_all(&root);
}

fn write_lock_and_endpoint(root: &Path, lock: Option<(u32, &str)>, endpoint: (u32, u16)) {
    if let Some((pid, exe)) = lock {
        let body = serde_json::json!({
            "v": 1,
            "pid": pid,
            "started": "2026-01-01T00:00:00.000Z",
            "phase": "ready",
            "exe": exe,
        });
        std::fs::write(root.join("webmoat.lock"), body.to_string()).expect("write lock");
    }
    let body = serde_json::json!({
        "v": 1,
        "pid": endpoint.0,
        "port": endpoint.1,
        "token": "0123456789abcdef0123456789abcdef",
        "started": "2026-01-01T00:00:00.000Z",
    });
    std::fs::write(root.join("endpoint.json"), body.to_string()).expect("write endpoint");
}

#[test]
fn cancel_verifies_endpoint_owner_and_sends_nothing_on_mismatch() {
    let root = temp_root();
    std::fs::create_dir_all(&root).expect("root");
    let config = root.join("config.json");
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind listener");
    listener.set_nonblocking(true).expect("nonblocking");
    let port = listener.local_addr().expect("addr").port();
    let me = std::process::id();
    let run = |label: &str| {
        let out = run_output(
            &PathBuf::from(bin()),
            &["cancel", "task-one", "--config", config.to_str().unwrap()],
        );
        assert_eq!(out.status.code(), Some(3), "{label}: {out:?}");
        assert!(
            matches!(listener.accept(), Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock),
            "{label}: a request was sent"
        );
    };

    // Stale endpoint with a live pid and no lock.
    write_lock_and_endpoint(&root, None, (me, port));
    run("no lock");

    // Lock exe does not match the running or installed webmoat binary.
    let foreign = root.join("foreign-binary");
    write_lock_and_endpoint(&root, Some((me, foreign.to_str().unwrap())), (me, port));
    run("foreign exe");

    // Endpoint pid differs from the live lock pid.
    let other = if me == 1 { 2 } else { 1 };
    write_lock_and_endpoint(&root, Some((me, bin())), (other, port));
    run("pid mismatch");

    let _ = std::fs::remove_dir_all(&root);
}

fn custom_config_json(port: u16, memory_mib: u64) -> String {
    let value = serde_json::json!({
        "v": 1,
        "spool": {"path": "spool", "perFileBytes": 16777216},
        "egress": {
            "bind": format!("127.0.0.1:{port}"),
            "advertise": "http://host.docker.internal:8899",
            "allowedSources": ["127.0.0.1/32"],
            "maxTunnels": 64,
            "connectTimeoutMs": 10000,
            "idleTimeoutMs": 60000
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
            "maxBodyBytes": 8388608
        },
        "model": {
            "endpoint": "https://api.example.com/v1/chat/completions",
            "name": "model-name",
            "key": {"file": "keys/model.key"},
            "timeoutMs": 30000,
            "maxOutputTokens": 700,
            "maxInputChars": 24000
        },
        "container": {
            "definition": "bridge/webmoat-container.json",
            "memoryMiB": memory_mib
        },
        "screen": {"profile": "standard"},
        "logging": {"file": "webmoat.log", "maxBytes": 5242880}
    });
    format!("{value}\n")
}

#[test]
fn custom_config_relative_path_definitions_and_ensure_installed_binary() {
    let parent = temp_root();
    std::fs::create_dir_all(&parent).expect("parent");
    let dir_name = "root dir %srv";
    let root = parent.join(dir_name);
    std::fs::create_dir_all(&root).expect("root");
    let config = root.join("custom.json");
    let port = free_port();
    std::fs::write(&config, custom_config_json(port, 2048)).expect("custom config");
    let relative_config = format!("{dir_name}/custom.json");
    let built = PathBuf::from(bin());
    let install = Command::new(&built)
        .current_dir(&parent)
        .args([
            "install",
            "--config",
            &relative_config,
            "--no-autostart",
        ])
        .stdin(Stdio::null())
        .output()
        .expect("run install");
    assert!(
        install.status.success(),
        "relative custom install failed: {}",
        String::from_utf8_lossy(&install.stderr)
    );
    assert!(config.is_file(), "custom config kept");
    assert!(!root.join("config.json").exists(), "no default config created");
    let config_abs = std::path::absolute(&config).unwrap();
    let config_display = config_abs.display().to_string();
    let webmoat_def: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(root.join("bridge/webmoat.json")).expect("webmoat def"),
    )
    .expect("webmoat def json");
    assert_eq!(webmoat_def["launch"]["args"][2], config_display);
    assert_eq!(
        webmoat_def["observe"]["status"]["args"],
        serde_json::json!(["status", "--config", config_display])
    );
    assert_eq!(
        webmoat_def["commands"]["stop"]["args"],
        serde_json::json!(["stop", "--config", config_display])
    );
    let container_def: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(root.join("bridge/webmoat-container.json"))
            .expect("container def"),
    )
    .expect("container def json");
    let start_args = container_def["commands"]["start"]["args"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|v| v.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        start_args.contains("--memory 2048m"),
        "changed memory must apply: {start_args}"
    );
    // The installed target exists and differs from the built source path.
    let installed = root.join(exe_name());
    assert!(installed.is_file(), "installed binary missing");
    // Plain ensure is tested without the managed marker.
    std::fs::remove_file(root.join("webmoat-managed.json")).expect("remove marker");
    let ensured = Command::new(&built)
        .current_dir(&parent)
        .args(["ensure", "--config", &relative_config])
        .stdin(Stdio::null())
        .output()
        .expect("run ensure");
    assert!(
        ensured.status.success(),
        "ensure failed: {} stdout={} stderr={}",
        ensured.status,
        String::from_utf8_lossy(&ensured.stdout),
        String::from_utf8_lossy(&ensured.stderr)
    );
    assert!(
        String::from_utf8_lossy(&ensured.stdout).contains("started pid="),
        "ensure output: {}",
        String::from_utf8_lossy(&ensured.stdout)
    );
    if !wait_ready(&root.join("webmoat.lock")) {
        let _ = run_output(
            &installed,
            &["stop", "--config", config_abs.to_str().unwrap()],
        );
        panic!("ensured instance did not reach ready");
    }
    let lock_text = std::fs::read_to_string(root.join("webmoat.lock")).expect("lock");
    let lock_body: serde_json::Value = serde_json::from_str(&lock_text).expect("lock json");
    let recorded_exe = lock_body["exe"].as_str().unwrap_or("");
    let installed_canon = std::fs::canonicalize(&installed).unwrap_or(installed.clone());
    assert_eq!(
        recorded_exe,
        installed_canon.display().to_string(),
        "ensure must spawn the installed binary, not the installer source"
    );
    let status = run_output(
        &installed,
        &["status", "--config", config_abs.to_str().unwrap()],
    );
    assert!(status.status.success());
    let status_text = String::from_utf8_lossy(&status.stdout);
    assert!(
        status_text.contains(&format!("config {config_display} ok")),
        "status config row: {status_text}"
    );
    assert!(
        status_text.contains("alive phase=ready"),
        "status lock row: {status_text}"
    );
    let stop = run_output(
        &installed,
        &["stop", "--config", config_abs.to_str().unwrap()],
    );
    assert!(stop.status.success(), "stop failed: {stop:?}");
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if !root.join("webmoat.lock").exists() && !root.join("endpoint.json").exists() {
            break;
        }
        assert!(Instant::now() < deadline, "instance did not clean up");
        std::thread::sleep(Duration::from_millis(100));
    }
    let _ = std::fs::remove_dir_all(&parent);
}

#[cfg(unix)]
#[test]
fn unreadable_source_executable_refused_before_changes() {
    use std::os::unix::fs::PermissionsExt;
    let parent = temp_root();
    std::fs::create_dir_all(&parent).expect("parent");
    let source = parent.join("installer-source");
    std::fs::copy(bin(), &source).expect("copy binary");
    std::fs::set_permissions(&source, std::fs::Permissions::from_mode(0o100))
        .expect("chmod source");
    if std::fs::File::open(&source).is_ok() {
        let _ = std::fs::remove_dir_all(&parent);
        return;
    }
    let root = parent.join("root");
    let config = root.join("config.json");
    let out = run_output(
        &source,
        &[
            "install",
            "--config",
            config.to_str().unwrap(),
            "--no-autostart",
        ],
    );
    assert_eq!(out.status.code(), Some(2), "unreadable source: {out:?}");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("unreadable"), "stderr: {stderr}");
    assert!(!root.exists(), "install made changes before refusing");
    let _ = std::fs::set_permissions(&source, std::fs::Permissions::from_mode(0o700));
    let _ = std::fs::remove_dir_all(&parent);
}

#[cfg(unix)]
#[test]
fn second_run_during_active_batch_keeps_live_spool() {
    use std::os::unix::fs::PermissionsExt;
    let root = temp_root();
    let config = root.join("config.json");
    let built = PathBuf::from(bin());
    let install = run_output(
        &built,
        &[
            "install",
            "--config",
            config.to_str().unwrap(),
            "--no-autostart",
        ],
    );
    assert!(install.status.success(), "install failed: {install:?}");
    let mut text = std::fs::read_to_string(&config).expect("config");
    text = text.replace(
        "\"clients\": {}",
        "\"clients\": {\"proj-a\": {\"hosts\": [\"example.com\"], \"pendingMax\": 16}}",
    );
    text = text.replace(
        "\"bind\": \"127.0.0.1:8899\"",
        &format!("\"bind\": \"127.0.0.1:{}\"", free_port()),
    );
    std::fs::write(&config, text).expect("write config");

    // Fake docker: network inspect succeeds, container start blocks so
    // the batch stays active with its spool files in place.
    let fakebin = root.join("fakebin");
    std::fs::create_dir_all(&fakebin).expect("fakebin");
    let fake = fakebin.join("docker");
    std::fs::write(
        &fake,
        "#!/bin/sh\nif [ \"$1\" = \"network\" ]; then exit 0; fi\nif [ \"$1\" = \"run\" ]; then sleep 30; exit 1; fi\nexit 0\n",
    )
    .expect("write fake docker");
    std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755))
        .expect("chmod fake docker");
    let path = format!(
        "{}:{}",
        fakebin.display(),
        std::env::var("PATH").unwrap_or_default()
    );

    let installed = root.join(exe_name());
    let mut child = Command::new(&installed)
        .args(["run", "--config", config.to_str().unwrap()])
        .env("PATH", &path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn run");
    if !wait_ready(&root.join("webmoat.lock")) {
        let _ = child.kill();
        panic!("webmoat did not reach ready");
    }
    let port = endpoint_port(&root);
    let body = envelope("task-live1", "proj-a", &["https://example.com/page"]);
    let resp = raw_request(port, "POST", "/v1/tasks", &body);
    assert!(resp.contains("202"), "accepted status: {resp}");

    // Wait until the runner has written the live batch files.
    let batch = root.join("spool/in/batch.json");
    let task_file = root.join("spool/in/task-live1.json");
    let deadline = Instant::now() + Duration::from_secs(10);
    while !(batch.is_file() && task_file.is_file()) {
        if Instant::now() >= deadline {
            let _ = child.kill();
            panic!("batch spool files never appeared");
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    std::fs::write(root.join("spool/out/task-live1.json"), b"{\"live\":true}").expect("out file");
    let batch_before = std::fs::read(&batch).expect("read batch");
    let task_before = std::fs::read(&task_file).expect("read task");

    let second = Command::new(&installed)
        .args(["run", "--config", config.to_str().unwrap()])
        .env("PATH", &path)
        .stdin(Stdio::null())
        .output()
        .expect("run second");
    assert_eq!(second.status.code(), Some(4), "second run must exit 4: {second:?}");
    assert_eq!(std::fs::read(&batch).ok().as_deref(), Some(batch_before.as_slice()), "in/batch.json survived");
    assert_eq!(std::fs::read(&task_file).ok().as_deref(), Some(task_before.as_slice()), "in task survived");
    assert!(root.join("spool/out/task-live1.json").is_file(), "out result survived");

    let _ = child.kill();
    let _ = child.wait();
    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(unix)]
#[test]
fn cancel_running_task_completes_cancelled_running() {
    use std::os::unix::fs::PermissionsExt;
    let root = temp_root();
    let config = root.join("config.json");
    let built = PathBuf::from(bin());
    let install = run_output(
        &built,
        &[
            "install",
            "--config",
            config.to_str().unwrap(),
            "--no-autostart",
        ],
    );
    assert!(install.status.success(), "install failed: {install:?}");
    let mut text = std::fs::read_to_string(&config).expect("config");
    text = text.replace(
        "\"clients\": {}",
        "\"clients\": {\"proj-a\": {\"hosts\": [\"example.com\"], \"pendingMax\": 16}}",
    );
    text = text.replace(
        "\"bind\": \"127.0.0.1:8899\"",
        &format!("\"bind\": \"127.0.0.1:{}\"", free_port()),
    );
    text = text.replace("\"defaultDeadlineMs\": 60000", "\"defaultDeadlineMs\": 1000");
    text = text.replace("\"minDeadlineMs\": 5000", "\"minDeadlineMs\": 1000");
    text = text.replace("\"maxDeadlineMs\": 300000", "\"maxDeadlineMs\": 1000");
    std::fs::write(&config, text).expect("write config");

    let fakebin = root.join("fakebin");
    std::fs::create_dir_all(&fakebin).expect("fakebin");
    let fake = fakebin.join("docker");
    let end_marker = root.join("spool/in/end");
    let script = format!(
        "#!/bin/sh\nif [ \"$1\" = \"network\" ]; then exit 0; fi\nif [ \"$1\" = \"run\" ]; then exit 0; fi\nif [ \"$1\" = \"inspect\" ]; then\n  case \"$3\" in\n    *Health*) echo healthy ;;\n    *) if [ -f \"{}\" ]; then echo \"exited 0\"; else echo \"running 0\"; fi ;;\n  esac\n  exit 0\nfi\nexit 0\n",
        end_marker.display()
    );
    std::fs::write(&fake, script).expect("write fake docker");
    std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755))
        .expect("chmod fake docker");
    let path = format!(
        "{}:{}",
        fakebin.display(),
        std::env::var("PATH").unwrap_or_default()
    );

    let installed = root.join(exe_name());
    let mut child = Command::new(&installed)
        .args(["run", "--config", config.to_str().unwrap()])
        .env("PATH", &path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn run");
    if !wait_ready(&root.join("webmoat.lock")) {
        let _ = child.kill();
        panic!("webmoat did not reach ready");
    }
    let port = endpoint_port(&root);

    let body = envelope("task-canc1", "proj-a", &["https://example.com/page"])
        .replace("\"deadlineMs\":60000", "\"deadlineMs\":1000");
    let resp = raw_request(port, "POST", "/v1/tasks", &body);
    assert!(resp.contains("202"), "accepted status: {resp}");
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let resp = raw_request(port, "GET", "/v1/tasks/task-canc1", "");
        if resp.contains("\"running\"") {
            break;
        }
        assert!(Instant::now() < deadline, "task never became running: {resp}");
        std::thread::sleep(Duration::from_millis(50));
    }
    let cancel = raw_request(port, "POST", "/v1/tasks/task-canc1/cancel", "{}");
    assert!(cancel.contains("200"), "cancel status: {cancel}");
    assert!(cancel.contains("\"running\""), "cancel state: {cancel}");
    let deadline = Instant::now() + Duration::from_secs(10);
    let final_resp = loop {
        let resp = raw_request(port, "GET", "/v1/tasks/task-canc1", "");
        if resp.contains("\"done\"") {
            break resp;
        }
        assert!(Instant::now() < deadline, "cancelled task never completed: {resp}");
        std::thread::sleep(Duration::from_millis(100));
    };
    assert!(final_resp.contains("\"cancelled\""), "resp: {final_resp}");
    assert!(
        final_resp.contains("cancelled_running"),
        "resp: {final_resp}"
    );

    let stop = run_output(
        &installed,
        &["stop", "--config", config.to_str().unwrap()],
    );
    assert!(stop.status.success(), "stop failed: {stop:?}");
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(100));
            }
            _ => {
                let _ = child.kill();
                panic!("webmoat did not exit after stop");
            }
        }
    }
    let _ = std::fs::remove_dir_all(&root);
}

//! Process-form evidence for gatehouse: install with the
//! managed marker, run to ready in the lock with the MCP listener
//! bound, second run exits 4, unauthenticated MCP and control calls
//! are refused, plain status exits 0, stop removes lock and endpoint.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

fn exe_name() -> &'static str {
    if cfg!(windows) { "gatehouse.exe" } else { "gatehouse" }
}

fn temp_root() -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!("gatehouse-process-test-{}-{nanos}", std::process::id()))
}

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_gatehouse")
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

fn raw_request(port: u16, request: &str) -> String {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect");
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .expect("read timeout");
    write!(stream, "{request}").expect("write request");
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
    assert!(root.join("gatehouse-managed.json").exists());
    assert!(root.join("bridge/gatehouse.json").exists());
    assert!(root.join("tokens").is_dir());
    let installed = root.join(exe_name());
    assert!(installed.is_file(), "installed exe missing");

    let mut child = Command::new(&installed)
        .args(["run", "--config", config.to_str().unwrap()])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn run");
    let ready = wait_ready(&root.join("gatehouse.lock"));
    if !ready {
        let _ = child.kill();
        panic!("gatehouse did not reach ready");
    }

    let second = run_output(
        &installed,
        &["run", "--config", config.to_str().unwrap()],
    );
    assert_eq!(second.status.code(), Some(4), "second run must exit 4");

    // Control endpoint without the token refuses.
    let port = endpoint_port(&root);
    let control = raw_request(
        port,
        &format!("GET /v1/status HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"),
    );
    assert!(control.contains("401"), "no-token control must be 401: {control}");

    // MCP listener on the fixed port refuses without a bearer token.
    let body = "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\"}";
    let mcp = raw_request(
        8898,
        &format!(
            "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:8898\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        ),
    );
    assert!(mcp.contains("401"), "no-token MCP must be 401: {mcp}");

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
    assert!(text.contains("mcp 127.0.0.1:8898 bound"), "status mcp row: {text}");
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
                panic!("gatehouse did not exit after stop");
            }
        }
    }
    assert!(!root.join("gatehouse.lock").exists());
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
        format!("gatehouse {}", env!("CARGO_PKG_VERSION"))
    );
}

#[cfg(unix)]
#[test]
fn signal_shutdown_returns_stopping_for_in_flight_ask() {
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{mpsc, Arc, Mutex};

    struct ChildGuard(Option<std::process::Child>);
    impl Drop for ChildGuard {
        fn drop(&mut self) {
            if let Some(mut child) = self.0.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
    }

    let base = temp_root();
    let root = base.join("gatehouse");
    std::fs::create_dir_all(&root).unwrap();
    let fake_root = base.join("webmoat");
    std::fs::create_dir_all(&fake_root).unwrap();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("fake webmoat bind");
    let fake_port = listener.local_addr().unwrap().port();
    let endpoint = fake_root.join("endpoint.json");
    std::fs::write(
        &endpoint,
        format!(
            r#"{{"v":1,"pid":{},"port":{fake_port},"token":"unused","started":"2026-01-01T00:00:00.000Z"}}"#,
            std::process::id()
        ),
    )
    .unwrap();
    let submitted = Arc::new(AtomicBool::new(false));
    let submitted_thread = submitted.clone();
    std::thread::spawn(move || {
        let clients: Arc<Mutex<HashMap<String, String>>> = Arc::new(Mutex::new(HashMap::new()));
        for stream in listener.incoming().flatten() {
            let submitted = submitted_thread.clone();
            let clients = clients.clone();
            std::thread::spawn(move || {
                let mut stream = stream;
                let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                let mut buf: Vec<u8> = Vec::new();
                let mut chunk = [0u8; 4096];
                let header_end = loop {
                    match stream.read(&mut chunk) {
                        Ok(0) | Err(_) => break buf.len(),
                        Ok(n) => {
                            buf.extend_from_slice(&chunk[..n]);
                            if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                                break pos + 4;
                            }
                        }
                    }
                };
                let head = String::from_utf8_lossy(&buf[..header_end.min(buf.len())]).into_owned();
                let request_line = head.lines().next().unwrap_or("").to_string();
                let mut parts = request_line.split_whitespace();
                let method = parts.next().unwrap_or("").to_string();
                let path = parts.next().unwrap_or("/").to_string();
                let len: usize = head
                    .lines()
                    .find_map(|l| {
                        l.to_ascii_lowercase()
                            .strip_prefix("content-length:")
                            .map(|v| v.trim().parse().unwrap_or(0))
                    })
                    .unwrap_or(0);
                while buf.len() < header_end + len {
                    match stream.read(&mut chunk) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => buf.extend_from_slice(&chunk[..n]),
                    }
                }
                let body_text =
                    String::from_utf8_lossy(&buf[header_end.min(buf.len())..]).into_owned();
                let (status, text) = if method == "POST" && path == "/v1/tasks" {
                    let value: serde_json::Value =
                        serde_json::from_str(&body_text).unwrap_or(serde_json::Value::Null);
                    let task_id = value
                        .get("taskId")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    let client = value
                        .get("client")
                        .and_then(|v| v.as_str())
                        .unwrap_or("local")
                        .to_string();
                    clients.lock().unwrap().insert(task_id.clone(), client);
                    submitted.store(true, Ordering::SeqCst);
                    (
                        202,
                        format!(
                            r#"{{"ok":true,"data":{{"taskId":"{task_id}","state":"queued","queuedAt":"2026-01-01T00:00:00.000Z"}}}}"#
                        ),
                    )
                } else if method == "GET" && path.starts_with("/v1/tasks/") {
                    let task_id = path.trim_start_matches("/v1/tasks/").to_string();
                    if clients.lock().unwrap().get(&task_id).is_some() {
                        (
                            200,
                            format!(
                                r#"{{"ok":true,"data":{{"taskId":"{task_id}","state":"running","record":null}}}}"#
                            ),
                        )
                    } else {
                        (
                            404,
                            r#"{"ok":false,"error":{"code":"not_found","message":"nope"}}"#
                                .to_string(),
                        )
                    }
                } else {
                    (
                        404,
                        r#"{"ok":false,"error":{"code":"not_found","message":"nope"}}"#
                            .to_string(),
                    )
                };
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
                    text.len()
                );
            });
        }
    });
    let probe = std::net::TcpListener::bind("127.0.0.1:0").expect("probe bind");
    let mcp_port = probe.local_addr().unwrap().port();
    drop(probe);
    let config = root.join("config.json");
    let value = serde_json::json!({
        "v": 1,
        "mcp": {"bind": "127.0.0.1", "port": mcp_port},
        "forward": {"webmoatEndpoint": endpoint.to_str().unwrap()},
        "task": {"askWaitMs": 5000, "pollMs": 100},
        "logging": {"file": "gatehouse.log"}
    });
    std::fs::write(&config, serde_json::to_string_pretty(&value).unwrap()).unwrap();
    let built = PathBuf::from(bin());
    let mint = run_output(
        &built,
        &[
            "token",
            "mint",
            "--client",
            "local",
            "--config",
            config.to_str().unwrap(),
        ],
    );
    assert!(mint.status.success(), "mint failed: {mint:?}");
    let token = String::from_utf8_lossy(&mint.stdout)
        .lines()
        .next()
        .unwrap_or("")
        .trim()
        .to_string();
    let child = Command::new(&built)
        .args(["run", "--config", config.to_str().unwrap()])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn gatehouse");
    let mut guard = ChildGuard(Some(child));
    if !wait_ready(&root.join("gatehouse.lock")) {
        panic!("gatehouse did not reach ready");
    }
    let ask = r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"ask","arguments":{"query":"what?","urls":["https://example.com/"]}}}"#;
    let request = format!(
        "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:{mcp_port}\r\nContent-Type: application/json\r\nAccept: application/json, text/event-stream\r\nAuthorization: Bearer {token}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{ask}",
        ask.len()
    );
    let (tx, rx) = mpsc::channel::<String>();
    std::thread::spawn(move || {
        let response = raw_request(mcp_port, &request);
        let _ = tx.send(response);
    });
    let deadline = Instant::now() + Duration::from_secs(5);
    while !submitted.load(Ordering::SeqCst) {
        assert!(Instant::now() < deadline, "ask was not submitted");
        std::thread::sleep(Duration::from_millis(20));
    }
    std::thread::sleep(Duration::from_millis(200));
    let pid = guard.0.as_ref().unwrap().id().to_string();
    let kill = Command::new("kill")
        .args(["-TERM", &pid])
        .status()
        .expect("send SIGTERM");
    assert!(kill.success(), "kill -TERM failed: {kill:?}");
    let response = rx
        .recv_timeout(Duration::from_secs(5))
        .expect("in-flight ask must get a response before exit");
    assert!(response.contains("HTTP/1.1 200"), "ask status: {response}");
    assert!(response.contains("\"isError\":true"), "ask response: {response}");
    assert!(response.contains("unavailable"), "ask response: {response}");
    assert!(response.contains("stopping"), "ask response: {response}");
    let deadline = Instant::now() + Duration::from_secs(10);
    let status = loop {
        match guard.0.as_mut().unwrap().try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(100));
            }
            _ => panic!("gatehouse did not exit after SIGTERM"),
        }
    };
    assert_eq!(status.code(), Some(0), "SIGTERM exit: {status:?}");
    guard.0 = None;
    assert!(!root.join("gatehouse.lock").exists());
    assert!(!root.join("endpoint.json").exists());
    let _ = std::fs::remove_dir_all(&base);
}

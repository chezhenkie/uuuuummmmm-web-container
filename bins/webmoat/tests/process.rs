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

    let status = run_output(
        &installed,
        &["status", "--config", config.to_str().unwrap()],
    );
    assert!(status.status.success(), "status must exit 0");
    let text = String::from_utf8_lossy(&status.stdout);
    assert!(text.starts_with("binary "), "status first row: {text}");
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

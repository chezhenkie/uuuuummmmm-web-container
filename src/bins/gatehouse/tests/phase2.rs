//! Gatehouse evidence: token CLI writes (mint, rotate,
//! revoke, list, status), MCP ask and result over rmcp against a
//! scripted fake webmoat, per-client ownership, the cancel CLI, and
//! the stdio shim re-reading its token file on every tools/call.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

fn exe_name() -> &'static str {
    if cfg!(windows) { "gatehouse.exe" } else { "gatehouse" }
}

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_gatehouse")
}

fn temp_dir(tag: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!("gatehouse-{tag}-{}-{nanos}", std::process::id()))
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

fn raw_request(port: u16, token: Option<&str>, body: &str) -> (u16, String) {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect mcp");
    stream.set_read_timeout(Some(Duration::from_secs(5))).expect("read timeout");
    let mut request = format!(
        "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\nAccept: application/json, text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n",
        body.len()
    );
    if let Some(t) = token {
        request.push_str(&format!("Authorization: Bearer {t}\r\n"));
    }
    request.push_str("\r\n");
    request.push_str(body);
    stream.write_all(request.as_bytes()).expect("write request");
    let mut buf: Vec<u8> = Vec::new();
    let mut chunk = [0u8; 8192];
    loop {
        match stream.read(&mut chunk) {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                buf.extend_from_slice(&chunk[..n]);
                let text = String::from_utf8_lossy(&buf).into_owned();
                if let Some(pos) = text.find("\r\n\r\n") {
                    let len: usize = text[..pos]
                        .lines()
                        .find_map(|l| {
                            l.to_ascii_lowercase()
                                .strip_prefix("content-length:")
                                .map(|v| v.trim().parse().unwrap_or(0))
                        })
                        .unwrap_or(0);
                    if buf.len() >= pos + 4 + len {
                        break;
                    }
                }
            }
        }
    }
    let text = String::from_utf8_lossy(&buf).into_owned();
    let status: u16 = text.split_whitespace().nth(1).unwrap_or("0").parse().unwrap_or(0);
    (status, text)
}

fn extract_task_id(body: &str) -> String {
    let start = body.find("taskId\\\":\\\"").expect("taskId in body") + "taskId\\\":\\\"".len();
    let mut id = String::new();
    for c in body[start..].chars() {
        if c.is_ascii_hexdigit() {
            id.push(c);
            if id.len() == 16 {
                break;
            }
        } else if !id.is_empty() {
            break;
        }
    }
    assert_eq!(id.len(), 16, "task id in body: {body}");
    id
}

struct FakeState {
    clients: HashMap<String, String>,
    cancelled: std::collections::HashSet<String>,
}

fn fake_record(client: &str, task_id: &str, outcome: &str) -> String {
    format!(
        r#"{{"v":1,"taskId":"{task_id}","client":"{client}","outcome":"{outcome}","reason":null,"answer":"yes","quotes":[],"sources":[{{"url":"https://example.com/","finalUrl":"https://example.com/","redirects":[],"status":200}}],"warnings":[],"partial":false,"createdAt":"2026-01-01T00:00:00.000Z","elapsedMs":5}}"#
    )
}

fn start_fake_webmoat(dir: &Path) -> PathBuf {
    let listener = TcpListener::bind("127.0.0.1:0").expect("fake webmoat bind");
    let port = listener.local_addr().unwrap().port();
    std::fs::create_dir_all(dir).unwrap();
    let endpoint = dir.join("endpoint.json");
    std::fs::write(
        &endpoint,
        format!(r#"{{"v":1,"pid":{},"port":{port},"token":"unused","started":"2026-01-01T00:00:00.000Z"}}"#, std::process::id()),
    )
    .unwrap();
    let state = Arc::new(Mutex::new(FakeState {
        clients: HashMap::new(),
        cancelled: std::collections::HashSet::new(),
    }));
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let state = state.clone();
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
                let mut first = head.lines();
                let request_line = first.next().unwrap_or("").to_string();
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
                let body = String::from_utf8_lossy(&buf[header_end.min(buf.len())..]).into_owned();
                let (status, text) = route(&state, &method, &path, &body);
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
                    text.len()
                );
            });
        }
    });
    endpoint
}

fn route(state: &Arc<Mutex<FakeState>>, method: &str, path: &str, body: &str) -> (u16, String) {
    let mut guard = state.lock().unwrap();
    if method == "POST" && path == "/v1/tasks" {
        let value: serde_json::Value = serde_json::from_str(body).unwrap_or(serde_json::Value::Null);
        let task_id = value.get("taskId").and_then(serde_json::Value::as_str).unwrap_or("").to_string();
        let client = value.get("client").and_then(serde_json::Value::as_str).unwrap_or("local").to_string();
        guard.clients.insert(task_id.clone(), client);
        return (202, format!(r#"{{"ok":true,"data":{{"taskId":"{task_id}","state":"queued","queuedAt":"2026-01-01T00:00:00.000Z"}}}}"#));
    }
    if method == "POST" && path.ends_with("/cancel") {
        let task_id = path.trim_start_matches("/v1/tasks/").trim_end_matches("/cancel").to_string();
        guard.cancelled.insert(task_id.clone());
        return (200, format!(r#"{{"ok":true,"data":{{"taskId":"{task_id}","state":"done"}}}}"#));
    }
    if method == "GET" && path.starts_with("/v1/tasks/") {
        let task_id = path.trim_start_matches("/v1/tasks/").to_string();
        let Some(client) = guard.clients.get(&task_id).cloned() else {
            return (404, r#"{"ok":false,"error":{"code":"not_found","message":"nope"}}"#.to_string());
        };
        let outcome = if guard.cancelled.contains(&task_id) { "cancelled" } else { "answered" };
        let record = fake_record(&client, &task_id, outcome);
        return (200, format!(r#"{{"ok":true,"data":{{"taskId":"{task_id}","state":"done","record":{record}}}}}"#));
    }
    (404, r#"{"ok":false,"error":{"code":"not_found","message":"nope"}}"#.to_string())
}

fn mint_token(installed: &Path, config: &Path, client: &str) -> String {
    let out = run_output(
        installed,
        &["token", "mint", "--client", client, "--label", "test", "--config", config.to_str().unwrap()],
    );
    assert!(out.status.success(), "mint {client} failed: {out:?}");
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let raw = text.lines().next().unwrap_or("").trim().to_string();
    assert!(raw.starts_with("gh_") && raw.len() == 35, "mint output: {text}");
    raw
}

#[test]
fn phase2_token_mcp_shim_and_cancel() {
    let base = temp_dir("phase2");
    let fake_root = base.join("webmoat");
    let _endpoint = start_fake_webmoat(&fake_root);
    let root = base.join("gatehouse");
    std::fs::create_dir_all(&root).unwrap();
    let config = root.join("config.json");
    let built = PathBuf::from(bin());

    let install = Command::new(&built)
        .args(["install", "--config", config.to_str().unwrap(), "--no-autostart"])
        .env("WEBMOAT_HOME", &fake_root)
        .stdin(Stdio::null())
        .output()
        .expect("install");
    assert!(install.status.success(), "install failed: {install:?}");
    let installed = root.join(exe_name());
    assert!(installed.is_file());

    // Token CLI: mint prints the raw token once; the store holds none.
    let raw_local = mint_token(&installed, &config, "local");
    let store_text = std::fs::read_to_string(root.join("tokens.json")).expect("store");
    assert!(!store_text.contains(&raw_local), "store holds a raw token");
    assert!(store_text.contains(&raw_local[..11]), "store prefix missing");

    let remint = run_output(
        &installed,
        &["token", "mint", "--client", "local", "--config", config.to_str().unwrap()],
    );
    assert_eq!(remint.status.code(), Some(4), "remint must conflict");

    let dry = run_output(
        &installed,
        &["token", "mint", "--client", "dryclient", "--config", config.to_str().unwrap(), "--dry-run"],
    );
    assert!(dry.status.success(), "dry mint: {dry:?}");
    assert!(!String::from_utf8_lossy(&dry.stdout).contains("gh_"), "dry run prints no token");

    let raw_b = mint_token(&installed, &config, "proj-b");
    let list = run_output(
        &installed,
        &["token", "list", "--json", "--config", config.to_str().unwrap()],
    );
    assert!(list.status.success());
    let list_text = String::from_utf8_lossy(&list.stdout).into_owned();
    assert!(list_text.contains("\"client\":\"local\""), "{list_text}");
    assert!(list_text.contains(&raw_local[..11]), "{list_text}");
    assert!(!list_text.contains(&raw_local) && !list_text.contains(&raw_b), "list leaks a token");
    assert!(!list_text.contains("\"hash\"") && !list_text.contains("\"salt\""), "list leaks secrets");

    let tok_status = run_output(
        &installed,
        &["token", "status", "--config", config.to_str().unwrap()],
    );
    assert!(tok_status.status.success(), "token status: {tok_status:?}");
    let status_text = String::from_utf8_lossy(&tok_status.stdout).into_owned();
    assert!(status_text.contains("entries 2"), "{status_text}");
    assert!(status_text.contains("shim missing"), "{status_text}");
    assert!(status_text.contains("result: ok"), "{status_text}");

    // Run gatehouse and drive MCP against the fake webmoat.
    let mut child = Command::new(&installed)
        .args(["run", "--config", config.to_str().unwrap()])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn run");
    if !wait_ready(&root.join("gatehouse.lock")) {
        let _ = child.kill();
        panic!("gatehouse did not reach ready");
    }

    let init = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26","capabilities":{},"clientInfo":{"name":"probe","version":"0"}}}"#;
    let (status, body) = raw_request(8898, Some(&raw_local), init);
    assert_eq!(status, 200, "{body}");
    assert!(body.contains("\"name\":\"gatehouse\""), "{body}");

    let ask = r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"ask","arguments":{"query":"what?","urls":["https://example.com/"]}}}"#;
    let (status, body) = raw_request(8898, Some(&raw_local), ask);
    assert_eq!(status, 200, "{body}");
    assert!(body.contains("\"isError\":false") && body.contains("answered"), "{body}");
    let task_id = extract_task_id(&body);

    // Another client cannot read the first client's task outcome.
    let result_b = format!(r#"{{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{{"name":"result","arguments":{{"taskId":"{task_id}"}}}}}}"#);
    let (_, body_b) = raw_request(8898, Some(&raw_b), &result_b);
    assert!(body_b.contains("not_found"), "other client must not read task: {body_b}");

    // Owner already consumed the record through ask.
    let (status, body) = raw_request(8898, Some(&raw_local), &result_b);
    assert_eq!(status, 200, "{body}");
    assert!(body.contains("consumed"), "{body}");

    // Cancel CLI on a done task exits 1 and prints done; unknown is 4.
    let cancel_done = run_output(
        &installed,
        &["cancel", &task_id, "--config", config.to_str().unwrap()],
    );
    assert_eq!(cancel_done.status.code(), Some(1), "cancel done: {cancel_done:?}");
    assert!(String::from_utf8_lossy(&cancel_done.stdout).contains("done"));
    let cancel_missing = run_output(
        &installed,
        &["cancel", "nosuchtask1", "--config", config.to_str().unwrap()],
    );
    assert_eq!(cancel_missing.status.code(), Some(4), "cancel missing: {cancel_missing:?}");
    assert!(String::from_utf8_lossy(&cancel_missing.stdout).contains("not found"));

    // Rotate the shim token into its file; the old token dies at once
    // because the write reloads the running gatehouse.
    let shim_file = root.join("tokens/local.token");
    let rotate = run_output(
        &installed,
        &["token", "rotate", "--client", "local", "--out", shim_file.to_str().unwrap(), "--config", config.to_str().unwrap()],
    );
    assert!(rotate.status.success(), "rotate: {rotate:?}");
    let rotate_text = String::from_utf8_lossy(&rotate.stdout).into_owned();
    assert!(rotate_text.contains("token file"), "{rotate_text}");
    assert!(!rotate_text.contains("gh_0123"), "rotate with --out prints no raw token");
    let (status, _) = raw_request(8898, Some(&raw_local), r#"{"jsonrpc":"2.0","id":9,"method":"ping"}"#);
    assert_eq!(status, 401, "rotated-out token must fail");

    // Stdio shim: initialize, tools/list, ask; then rotate the shim
    // file under the running shim and confirm the next tools/call
    // uses the new token without restarting the shim.
    let shim_token = std::fs::read_to_string(&shim_file).expect("shim token file").trim().to_string();
    let mut shim: Child = Command::new(&installed)
        .args(["mcp", "--config", config.to_str().unwrap()])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn shim");
    let mut shim_in = shim.stdin.take().expect("shim stdin");
    let shim_out = shim.stdout.take().expect("shim stdout");
    let (tx, rx) = mpsc::channel::<String>();
    std::thread::spawn(move || {
        for line in BufReader::new(shim_out).lines().flatten() {
            let _ = tx.send(line);
        }
    });
    let mut send_line = |line: &str| {
        writeln!(shim_in, "{line}").expect("write shim line");
    };
    let read_line = |what: &str| -> String {
        rx.recv_timeout(Duration::from_secs(15))
            .unwrap_or_else(|_| panic!("shim gave no {what} line"))
    };
    send_line(init);
    let line = read_line("initialize");
    assert!(line.contains("\"name\":\"gatehouse\""), "shim initialize: {line}");
    send_line(r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#);
    let line = read_line("tools/list");
    assert!(line.contains("\"name\":\"ask\""), "shim tools/list: {line}");
    send_line(ask);
    let line = read_line("ask");
    assert!(line.contains("answered"), "shim ask: {line}");

    let rotate2 = run_output(
        &installed,
        &["token", "rotate", "--client", "local", "--out", shim_file.to_str().unwrap(), "--config", config.to_str().unwrap()],
    );
    assert!(rotate2.status.success(), "rotate2: {rotate2:?}");
    send_line(r#"{"jsonrpc":"2.0","id":6,"method":"tools/list"}"#);
    let line = read_line("tools/list after rotation");
    assert!(line.contains("\"name\":\"ask\""), "shim must re-read token on non-tools/call after rotation: {line}");
    send_line(r#"{"jsonrpc":"2.0","id":7,"method":"ping"}"#);
    let line = read_line("ping after rotation");
    assert!(line.contains("\"result\":{}"), "shim ping after rotation: {line}");
    let consumed_call = format!(r#"{{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{{"name":"result","arguments":{{"taskId":"{task_id}"}}}}}}"#);
    send_line(&consumed_call);
    let line = read_line("result after rotation");
    assert!(line.contains("consumed"), "shim must re-read token on every request: {line}");

    drop(shim_in);
    let shim_exit = shim.wait().expect("shim exit");
    assert!(shim_exit.success(), "shim exit: {shim_exit:?}");

    // Stop, revoke the second client, confirm the store state.
    let stop = run_output(&installed, &["stop", "--config", config.to_str().unwrap()]);
    assert!(stop.status.success(), "stop: {stop:?}");
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(100)),
            _ => {
                let _ = child.kill();
                panic!("gatehouse did not exit after stop");
            }
        }
    }
    let final_store = std::fs::read_to_string(root.join("tokens.json")).expect("final store");
    assert!(!final_store.contains(&raw_b), "store still holds revoked marker token");
    let shim_now = std::fs::read_to_string(&shim_file).expect("shim file").trim().to_string();
    assert!(!final_store.contains(&shim_now), "store holds the shim raw token");
    assert!(!final_store.contains(&shim_token), "store holds a rotated raw token");
    let _ = shim_token;

    let revoke = run_output(
        &installed,
        &["token", "revoke", "--client", "proj-b", "--config", config.to_str().unwrap()],
    );
    assert!(revoke.status.success(), "revoke: {revoke:?}");
    assert!(String::from_utf8_lossy(&revoke.stdout).contains("revoked proj-b"));
    let list2 = run_output(
        &installed,
        &["token", "list", "--json", "--config", config.to_str().unwrap()],
    );
    let list2_text = String::from_utf8_lossy(&list2.stdout).into_owned();
    assert!(!list2_text.contains("proj-b"), "{list2_text}");
    let tok_status2 = run_output(
        &installed,
        &["token", "status", "--config", config.to_str().unwrap()],
    );
    let status2_text = String::from_utf8_lossy(&tok_status2.stdout).into_owned();
    assert!(status2_text.contains("shim present"), "{status2_text}");
    assert!(status2_text.contains("entries 1"), "{status2_text}");

    let _ = std::fs::remove_dir_all(&base);
}

fn minimal_config(root: &Path, port: u16) -> PathBuf {
    std::fs::create_dir_all(root).unwrap();
    let config = root.join("config.json");
    let endpoint = root.join("webmoat-endpoint.json");
    let value = serde_json::json!({
        "v": 1,
        "mcp": {"bind": "127.0.0.1", "port": port},
        "forward": {"webmoatEndpoint": endpoint.to_str().unwrap()},
        "task": {"askWaitMs": 5000, "pollMs": 100},
        "logging": {"file": "gatehouse.log"}
    });
    std::fs::write(&config, serde_json::to_string_pretty(&value).unwrap()).unwrap();
    config
}

#[test]
fn token_rotate_out_failure_keeps_old_store_and_rotate_without_out_prints_raw() {
    let base = temp_dir("tokenout");
    let root = base.join("gatehouse");
    let config = minimal_config(&root, 8898);
    let built = PathBuf::from(bin());
    let out_file = root.join("tokens/local.token");
    let mint = run_output(
        &built,
        &[
            "token",
            "mint",
            "--client",
            "local",
            "--out",
            out_file.to_str().unwrap(),
            "--config",
            config.to_str().unwrap(),
        ],
    );
    assert!(mint.status.success(), "mint --out: {mint:?}");
    let old_raw = std::fs::read_to_string(&out_file)
        .unwrap()
        .trim()
        .to_string();
    let old_store = std::fs::read_to_string(root.join("tokens.json")).unwrap();
    let blocker = root.join("blocker");
    std::fs::write(&blocker, b"x").unwrap();
    let bad_out = blocker.join("local.token");
    let fail = run_output(
        &built,
        &[
            "token",
            "rotate",
            "--client",
            "local",
            "--out",
            bad_out.to_str().unwrap(),
            "--config",
            config.to_str().unwrap(),
        ],
    );
    assert_eq!(
        fail.status.code(),
        Some(4),
        "rotate --out failure exit: {fail:?}"
    );
    assert!(
        String::from_utf8_lossy(&fail.stderr).contains("FAIL"),
        "{fail:?}"
    );
    assert!(
        !String::from_utf8_lossy(&fail.stdout).contains("gh_"),
        "failed rotate prints no raw token: {fail:?}"
    );
    assert_eq!(
        std::fs::read_to_string(root.join("tokens.json")).unwrap(),
        old_store,
        "store changed on failed --out"
    );
    assert_eq!(
        std::fs::read_to_string(&out_file).unwrap().trim(),
        old_raw,
        "shim token changed on failed --out"
    );
    let store = gatehouse_tokens::TokenStore::load(&root.join("tokens.json")).unwrap();
    assert_eq!(
        gatehouse_tokens::verify_token(&store, &old_raw).as_deref(),
        Some("local")
    );
    let fail_mint = run_output(
        &built,
        &[
            "token",
            "mint",
            "--client",
            "fresh",
            "--out",
            bad_out.to_str().unwrap(),
            "--config",
            config.to_str().unwrap(),
        ],
    );
    assert_eq!(
        fail_mint.status.code(),
        Some(4),
        "mint --out failure exit: {fail_mint:?}"
    );
    let store = gatehouse_tokens::TokenStore::load(&root.join("tokens.json")).unwrap();
    assert!(
        store.entry_for_client("fresh").is_none(),
        "failed mint saved a store entry"
    );
    let rotate = run_output(
        &built,
        &[
            "token",
            "rotate",
            "--client",
            "local",
            "--config",
            config.to_str().unwrap(),
        ],
    );
    assert!(rotate.status.success(), "rotate without --out: {rotate:?}");
    let rotate_text = String::from_utf8_lossy(&rotate.stdout).into_owned();
    let raw_new = rotate_text.lines().next().unwrap_or("").trim().to_string();
    assert!(
        gatehouse_tokens::is_token_shape(&raw_new),
        "rotate without --out must print the raw token: {rotate_text}"
    );
    assert_eq!(
        std::fs::read_to_string(&out_file).unwrap().trim(),
        old_raw,
        "rotate without --out rewrote the shim file"
    );
    let store = gatehouse_tokens::TokenStore::load(&root.join("tokens.json")).unwrap();
    assert_eq!(
        gatehouse_tokens::verify_token(&store, &raw_new).as_deref(),
        Some("local")
    );
    assert!(gatehouse_tokens::verify_token(&store, &old_raw).is_none());
    let rotate_out = run_output(
        &built,
        &[
            "token",
            "rotate",
            "--client",
            "local",
            "--out",
            out_file.to_str().unwrap(),
            "--config",
            config.to_str().unwrap(),
        ],
    );
    assert!(rotate_out.status.success(), "rotate --out: {rotate_out:?}");
    let raw_out = std::fs::read_to_string(&out_file)
        .unwrap()
        .trim()
        .to_string();
    let store = gatehouse_tokens::TokenStore::load(&root.join("tokens.json")).unwrap();
    assert_eq!(
        gatehouse_tokens::verify_token(&store, &raw_out).as_deref(),
        Some("local")
    );
    let _ = std::fs::remove_dir_all(&base);
}

#[derive(Clone)]
struct ShimFakeCall {
    auth: Option<String>,
    body: serde_json::Value,
}

fn start_shim_fake(
    token_path: PathBuf,
    old_token: String,
    new_token: String,
) -> (u16, Arc<Mutex<Vec<ShimFakeCall>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("shim fake bind");
    let port = listener.local_addr().unwrap().port();
    let calls = Arc::new(Mutex::new(Vec::new()));
    let calls_thread = calls.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let token_path = token_path.clone();
            let old_token = old_token.clone();
            let new_token = new_token.clone();
            let calls = calls_thread.clone();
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
                let auth = head.lines().find_map(|line| {
                    let lower = line.to_ascii_lowercase();
                    if lower.starts_with("authorization:") {
                        line.split_once(':').map(|(_, v)| v.trim().to_string())
                    } else {
                        None
                    }
                });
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
                let body_text = String::from_utf8_lossy(&buf[header_end.min(buf.len())..]).into_owned();
                let body: serde_json::Value =
                    serde_json::from_str(&body_text).unwrap_or(serde_json::Value::Null);
                let index = {
                    let mut guard = calls.lock().unwrap();
                    let index = guard.len();
                    guard.push(ShimFakeCall {
                        auth: auth.clone(),
                        body: body.clone(),
                    });
                    index
                };
                let id = body.get("id").and_then(|v| v.as_i64());
                let method = body.get("method").and_then(|v| v.as_str()).unwrap_or("");
                let new_auth = format!("Bearer {new_token}");
                let old_auth = format!("Bearer {old_token}");
                let (status, text) = if id.is_none() && method == "notifications/initialized" {
                    (202, String::new())
                } else {
                    match id {
                        Some(1) if index == 0 => {
                            assert_eq!(auth.as_deref(), Some(old_auth.as_str()));
                            std::fs::write(&token_path, format!("{new_token}\n")).unwrap();
                            (401, String::new())
                        }
                        Some(1) => {
                            assert_eq!(auth.as_deref(), Some(new_auth.as_str()));
                            (200, r#"{"jsonrpc":"2.0","id":1,"result":{}}"#.to_string())
                        }
                        Some(3) => (429, String::new()),
                        Some(4) => (200, String::new()),
                        Some(5) => (200, r#"{"jsonrpc":"2.0","id":5,"result":{}}"#.to_string()),
                        Some(6) => (503, String::new()),
                        Some(7) => {
                            assert_eq!(auth.as_deref(), Some(new_auth.as_str()));
                            (200, r#"{"jsonrpc":"2.0","id":7,"result":{}}"#.to_string())
                        }
                        Some(8) => {
                            assert_eq!(auth.as_deref(), Some(new_auth.as_str()));
                            (200, r#"{"jsonrpc":"2.0","id":8,"result":{}}"#.to_string())
                        }
                        Some(9) => (401, String::new()),
                        _ => (404, String::new()),
                    }
                };
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
                    text.len()
                );
            });
        }
    });
    (port, calls)
}

#[test]
fn shim_reloads_on_401_errors_and_malformed_lines_stay_alive() {
    let base = temp_dir("shimrobust");
    let root = base.join("gatehouse");
    let old_token = format!("gh_{}", "1".repeat(32));
    let new_token = format!("gh_{}", "2".repeat(32));
    let token_path = root.join("tokens/local.token");
    std::fs::create_dir_all(token_path.parent().unwrap()).unwrap();
    std::fs::write(&token_path, format!("{old_token}\n")).unwrap();
    let (port, calls) = start_shim_fake(token_path.clone(), old_token.clone(), new_token.clone());
    let config = minimal_config(&root, port);
    let mut shim = Command::new(bin())
        .args(["mcp", "--config", config.to_str().unwrap()])
        .env("HTTP_PROXY", "http://127.0.0.1:9")
        .env("http_proxy", "http://127.0.0.1:9")
        .env("ALL_PROXY", "http://127.0.0.1:9")
        .env("all_proxy", "http://127.0.0.1:9")
        .env_remove("NO_PROXY")
        .env_remove("no_proxy")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn shim");
    let mut shim_in = shim.stdin.take().expect("shim stdin");
    let shim_out = shim.stdout.take().expect("shim stdout");
    let mut shim_err = shim.stderr.take().expect("shim stderr");
    let (tx, rx) = mpsc::channel::<String>();
    std::thread::spawn(move || {
        for line in BufReader::new(shim_out).lines().flatten() {
            let _ = tx.send(line);
        }
    });
    let mut send_line = |line: &str| {
        writeln!(shim_in, "{line}").expect("write shim line");
    };
    let read_json = |what: &str| -> serde_json::Value {
        let line = rx
            .recv_timeout(Duration::from_secs(10))
            .unwrap_or_else(|_| panic!("shim gave no {what} line"));
        assert!(!line.trim().is_empty(), "blank stdout line for {what}");
        serde_json::from_str(&line)
            .unwrap_or_else(|e| panic!("{what} is not JSON-RPC ({e}): {line}"))
    };
    send_line(r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#);
    let reply = read_json("ping after 401 retry");
    assert_eq!(reply.get("id"), Some(&serde_json::json!(1)));
    assert!(reply.get("result").is_some(), "401 retry ping: {reply}");
    send_line(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#);
    send_line(r#"{"jsonrpc":"2.0","id":3,"method":"ping"}"#);
    let reply = read_json("429 empty body");
    assert_eq!(reply.get("id"), Some(&serde_json::json!(3)));
    assert_eq!(
        reply.pointer("/error/code").and_then(|v| v.as_i64()),
        Some(-32000)
    );
    assert_eq!(
        reply.pointer("/error/data/status").and_then(|v| v.as_i64()),
        Some(429)
    );
    send_line(r#"{"jsonrpc":"2.0","id":4,"method":"ping"}"#);
    let reply = read_json("200 empty body");
    assert_eq!(reply.get("id"), Some(&serde_json::json!(4)));
    assert_eq!(
        reply.pointer("/error/message").and_then(|v| v.as_str()),
        Some("empty response")
    );
    send_line(r#"{"jsonrpc":"2.0","id":5,"method":"ping"}"#);
    let reply = read_json("normal ping");
    assert_eq!(reply.get("id"), Some(&serde_json::json!(5)));
    assert!(reply.get("result").is_some(), "normal ping: {reply}");
    send_line("{not json");
    let reply = read_json("malformed line");
    assert_eq!(reply.get("id"), Some(&serde_json::Value::Null));
    assert_eq!(
        reply.pointer("/error/code").and_then(|v| v.as_i64()),
        Some(-32700)
    );
    send_line(r#"{"jsonrpc":"2.0","id":6,"method":"ping"}"#);
    let reply = read_json("503 empty body");
    assert_eq!(
        reply.pointer("/error/data/status").and_then(|v| v.as_i64()),
        Some(503)
    );
    // A transient reload failure keeps the last good config and token.
    std::fs::remove_file(&token_path).unwrap();
    send_line(r#"{"jsonrpc":"2.0","id":8,"method":"ping"}"#);
    let reply = read_json("ping with transient reload failure");
    assert_eq!(reply.get("id"), Some(&serde_json::json!(8)));
    assert!(reply.get("result").is_some(), "transient reload ping: {reply}");
    std::fs::write(&token_path, format!("{new_token}\n")).unwrap();
    send_line(r#"{"jsonrpc":"2.0","id":7,"method":"ping"}"#);
    let reply = read_json("ping after errors");
    assert_eq!(reply.get("id"), Some(&serde_json::json!(7)));
    assert!(reply.get("result").is_some(), "ping after errors: {reply}");
    // A persistent 401 after a successful reload still exits 1.
    send_line(r#"{"jsonrpc":"2.0","id":9,"method":"ping"}"#);
    drop(send_line);
    drop(shim_in);
    let shim_exit = shim.wait().expect("shim exit");
    assert_eq!(shim_exit.code(), Some(1), "persistent 401 exit: {shim_exit:?}");
    let mut stderr_text = String::new();
    let _ = shim_err.read_to_string(&mut stderr_text);
    assert!(stderr_text.contains("FAIL unauthorized"), "{stderr_text}");
    assert!(rx.try_recv().is_err(), "shim wrote an unexpected stdout line");
    let guard = calls.lock().unwrap();
    assert_eq!(guard.len(), 11, "unexpected shim request count");
    assert_eq!(guard[0].auth.as_deref(), Some(format!("Bearer {old_token}").as_str()));
    assert_eq!(guard[1].auth.as_deref(), Some(format!("Bearer {new_token}").as_str()));
    assert_eq!(
        guard[2].body.get("method").and_then(|v| v.as_str()),
        Some("notifications/initialized")
    );
    for call in guard.iter().skip(1) {
        assert_eq!(
            call.auth.as_deref(),
            Some(format!("Bearer {new_token}").as_str())
        );
    }
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn shim_status_and_check_distinguish_unreadable_token_file() {
    let base = temp_dir("shimread");
    let root = base.join("gatehouse");
    let config = minimal_config(&root, 8898);
    let built = PathBuf::from(bin());
    let token_path = root.join("tokens/local.token");
    std::fs::create_dir_all(&token_path).unwrap();
    let check = run_output(&built, &["check", "--config", config.to_str().unwrap()]);
    assert!(check.status.success(), "check unreadable: {check:?}");
    let check_text = String::from_utf8_lossy(&check.stdout).into_owned();
    assert!(check_text.contains("shim unreadable"), "{check_text}");
    assert!(!check_text.contains("shim missing"), "{check_text}");
    let status = run_output(&built, &["status", "--config", config.to_str().unwrap()]);
    assert!(status.status.success(), "status unreadable: {status:?}");
    let status_text = String::from_utf8_lossy(&status.stdout).into_owned();
    assert!(status_text.contains("shim=unreadable"), "{status_text}");
    let tok_status = run_output(
        &built,
        &["token", "status", "--config", config.to_str().unwrap()],
    );
    assert!(tok_status.status.success(), "token status unreadable: {tok_status:?}");
    let tok_text = String::from_utf8_lossy(&tok_status.stdout).into_owned();
    assert!(tok_text.contains("shim unreadable"), "{tok_text}");
    let mcp = Command::new(bin())
        .args(["mcp", "--config", config.to_str().unwrap()])
        .stdin(Stdio::null())
        .output()
        .expect("run mcp unreadable");
    assert_eq!(mcp.status.code(), Some(3), "mcp unreadable: {mcp:?}");
    let stderr = String::from_utf8_lossy(&mcp.stderr).into_owned();
    assert!(stderr.contains("unreadable"), "{stderr}");
    assert!(!stderr.contains("missing"), "{stderr}");
    std::fs::remove_dir_all(&token_path).unwrap();
    let check_missing = run_output(&built, &["check", "--config", config.to_str().unwrap()]);
    let missing_text = String::from_utf8_lossy(&check_missing.stdout).into_owned();
    assert!(missing_text.contains("shim missing"), "{missing_text}");
    let mcp_missing = Command::new(bin())
        .args(["mcp", "--config", config.to_str().unwrap()])
        .stdin(Stdio::null())
        .output()
        .expect("run mcp missing");
    assert_eq!(mcp_missing.status.code(), Some(3), "mcp missing: {mcp_missing:?}");
    assert!(String::from_utf8_lossy(&mcp_missing.stderr).contains("missing"));
    let _ = std::fs::remove_dir_all(&base);
}

fn raw_control(port: u16, token: &str, route: &str) -> (u16, String) {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect control");
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .expect("control read timeout");
    let body = "{}";
    let request = format!(
        "POST {route} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAuthorization: Bearer {token}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(request.as_bytes()).expect("write control");
    let mut buf = String::new();
    let _ = stream.read_to_string(&mut buf);
    let status = buf
        .split_whitespace()
        .nth(1)
        .unwrap_or("0")
        .parse()
        .unwrap_or(0);
    (status, buf)
}

#[test]
fn reload_tokens_file_switch_updates_flush_path() {
    let base = temp_dir("reloadstore");
    let root = base.join("gatehouse");
    std::fs::create_dir_all(&root).unwrap();
    let probe = TcpListener::bind("127.0.0.1:0").expect("probe bind");
    let mcp_port = probe.local_addr().unwrap().port();
    drop(probe);
    let config = root.join("config.json");
    let endpoint_path = root.join("webmoat-endpoint.json");
    let render = |tokens_file: &str| {
        serde_json::json!({
            "v": 1,
            "mcp": {"bind": "127.0.0.1", "port": mcp_port},
            "forward": {"webmoatEndpoint": endpoint_path.to_str().unwrap()},
            "task": {"askWaitMs": 5000, "pollMs": 100},
            "tokens": {
                "file": tokens_file,
                "shimClient": "local",
                "shimFile": "tokens/local.token"
            },
            "logging": {"file": "gatehouse.log"}
        })
    };
    std::fs::write(&config, serde_json::to_string_pretty(&render("tokens-a.json")).unwrap()).unwrap();

    let make_store = |name: &str| {
        let path = root.join(name);
        let mut store = gatehouse_tokens::TokenStore::default();
        let (raw, _) = store
            .mint_new("local", "test", "2026-01-01T00:00:00.000Z")
            .unwrap();
        store.save(&path).unwrap();
        raw
    };
    let raw_a = make_store("tokens-a.json");
    let raw_b = make_store("tokens-b.json");

    let mut child = Command::new(bin())
        .args(["run", "--config", config.to_str().unwrap()])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn gatehouse");
    if !wait_ready(&root.join("gatehouse.lock")) {
        let _ = child.kill();
        panic!("gatehouse did not reach ready");
    }
    let ping = r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#;
    let (status, _) = raw_request(mcp_port, Some(&raw_a), ping);
    assert_eq!(status, 200, "token A must authenticate before reload");

    std::fs::write(&config, serde_json::to_string_pretty(&render("tokens-b.json")).unwrap()).unwrap();
    let endpoint_text = std::fs::read_to_string(root.join("endpoint.json")).expect("endpoint");
    let endpoint_value: serde_json::Value = serde_json::from_str(&endpoint_text).unwrap();
    let control_port = endpoint_value["port"].as_u64().unwrap() as u16;
    let control_token = endpoint_value["token"].as_str().unwrap().to_string();
    let (reload_status, reload_body) = raw_control(control_port, &control_token, "/v1/reload");
    assert_eq!(reload_status, 200, "reload failed: {reload_body}");
    assert!(reload_body.contains("\"applied\":true"), "{reload_body}");

    let (status_a, _) = raw_request(mcp_port, Some(&raw_a), ping);
    assert_eq!(status_a, 401, "old token file token must fail after reload");
    let (status_b, _) = raw_request(mcp_port, Some(&raw_b), ping);
    assert_eq!(status_b, 200, "new token file token must authenticate after reload");

    let stop = run_output(
        Path::new(bin()),
        &["stop", "--config", config.to_str().unwrap()],
    );
    assert!(stop.status.success(), "stop: {stop:?}");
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
    let old_disk = gatehouse_tokens::TokenStore::load(&root.join("tokens-a.json")).unwrap();
    assert_eq!(
        old_disk.entry_for_client("local").unwrap().last_used_at,
        None,
        "old token file must not receive last-used stamps after reload"
    );
    let new_disk = gatehouse_tokens::TokenStore::load(&root.join("tokens-b.json")).unwrap();
    assert!(
        new_disk
            .entry_for_client("local")
            .unwrap()
            .last_used_at
            .is_some(),
        "new token file must receive last-used stamps after reload"
    );
    let _ = std::fs::remove_dir_all(&base);
}

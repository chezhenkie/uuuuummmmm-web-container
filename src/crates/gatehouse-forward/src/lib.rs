//! Forward client to webmoat over loopback (spec 03 section 7):
//! submit, get, and cancel against the task routes, reading webmoat's
//! endpoint file for pid and port only, never the control token, in
//! both modes. Submit times out at 5 s, get and cancel at 2 s, and a
//! refused connection re-reads the endpoint file and retries once.
//! Gatehouse validates envelope shape and caps only; URL
//! normalization and host rejection are webmoat intake rules.

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Read (pid, port) from a webmoat endpoint file without touching the
/// token field.
pub fn read_webmoat_target(endpoint_path: &Path) -> Option<(u32, u16)> {
    let text = std::fs::read_to_string(endpoint_path).ok()?;
    let value: serde_json::Value = serde_json::from_str(&text).ok()?;
    let pid = value.get("pid")?.as_u64()? as u32;
    let port = value.get("port")?.as_u64()? as u16;
    Some((pid, port))
}

/// Display-only reachability probe for the status forward row: one TCP
/// connect with a short timeout. Never changes readiness.
pub async fn reachable(endpoint_path: &Path, timeout_ms: u64) -> bool {
    let Some((_pid, port)) = read_webmoat_target(endpoint_path) else {
        return false;
    };
    let addr = format!("127.0.0.1:{port}");
    matches!(
        tokio::time::timeout(
            Duration::from_millis(timeout_ms),
            tokio::net::TcpStream::connect(&addr),
        )
        .await,
        Ok(Ok(_))
    )
}

/// Record cap in serialized bytes (spec 02 section 10). A record over
/// the cap is not cached or delivered.
pub const RECORD_MAX_BYTES: usize = 32_768;
/// Response body cap for one forward call. The record cap inside the
/// envelope is the tighter bound for a done record.
const RESPONSE_MAX_BYTES: usize = 65_536;

const SUBMIT_TIMEOUT_MS: u64 = 5_000;
const GET_TIMEOUT_MS: u64 = 2_000;
const CANCEL_TIMEOUT_MS: u64 = 2_000;

#[derive(Debug, Clone, PartialEq)]
pub enum SubmitOutcome {
    Accepted { state: String },
    Refused {
        status: u16,
        code: String,
        message: String,
        details: Option<Value>,
    },
    Transport(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum GetOutcome {
    Running { state: String },
    Done(Value),
    NotFound,
    Transport(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum CancelOutcome {
    /// The task completed as cancelled; its record can be fetched.
    Done,
    /// A running task took the cancel mark.
    CancelPending,
    NotFound,
    Conflict,
    Transport(String),
}

struct Reply {
    status: u16,
    body: Value,
}

#[derive(Debug, Clone)]
pub struct ForwardClient {
    endpoint_path: PathBuf,
    client: reqwest::Client,
}

impl ForwardClient {
    pub fn new(endpoint_path: PathBuf) -> Self {
        let client = reqwest::Client::builder()
            .no_proxy()
            .build()
            .expect("build forward client");
        Self {
            endpoint_path,
            client,
        }
    }

    pub fn endpoint_path(&self) -> &Path {
        &self.endpoint_path
    }

    /// POST /v1/tasks with the envelope. The task id in an accepted
    /// reply must name the submitted task.
    pub async fn submit(&self, envelope: &Value) -> SubmitOutcome {
        let task_id = envelope
            .get("taskId")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        match self.call("POST", "/v1/tasks", Some(envelope.clone()), SUBMIT_TIMEOUT_MS).await {
            Ok(reply) if reply.status == 202 && reply.body.get("ok") == Some(&Value::Bool(true)) => {
                let data = reply.body.get("data");
                let state = data
                    .and_then(|d| d.get("state"))
                    .and_then(Value::as_str)
                    .unwrap_or("queued")
                    .to_string();
                match data.and_then(|d| d.get("taskId")).and_then(Value::as_str) {
                    Some(id) if id == task_id => SubmitOutcome::Accepted { state },
                    _ => SubmitOutcome::Transport("submit reply task id mismatch".to_string()),
                }
            }
            Ok(reply) => match refusal(&reply) {
                Some(r) => r,
                None => SubmitOutcome::Transport(format!("submit status {}", reply.status)),
            },
            Err(e) => SubmitOutcome::Transport(e),
        }
    }

    /// GET /v1/tasks/{id}. A done record is validated for shape and
    /// caps against the expected task and client before it counts as
    /// done; anything else is a transport outcome for the caller.
    pub async fn get(&self, task_id: &str, expected_client: &str) -> GetOutcome {
        let path = format!("/v1/tasks/{task_id}");
        match self.call("GET", &path, None, GET_TIMEOUT_MS).await {
            Ok(reply) if reply.status == 200 && reply.body.get("ok") == Some(&Value::Bool(true)) => {
                let Some(data) = reply.body.get("data") else {
                    return GetOutcome::Transport("get reply has no data".to_string());
                };
                if data.get("taskId").and_then(Value::as_str) != Some(task_id) {
                    return GetOutcome::Transport("get reply task id mismatch".to_string());
                }
                let state = data.get("state").and_then(Value::as_str).unwrap_or("");
                match (state, data.get("record")) {
                    ("done", Some(record)) if !record.is_null() => {
                        match validate_record(record, task_id, expected_client) {
                            Ok(()) => GetOutcome::Done(record.clone()),
                            Err(e) => GetOutcome::Transport(format!("invalid record: {e}")),
                        }
                    }
                    ("queued", _) | ("running", _) => {
                        GetOutcome::Running { state: state.to_string() }
                    }
                    _ => GetOutcome::Transport(format!("get reply state {state:?}")),
                }
            }
            Ok(reply) if reply.status == 404 => GetOutcome::NotFound,
            Ok(reply) => match reply.body.get("error") {
                Some(_) => GetOutcome::Transport(format!("get status {}", reply.status)),
                None => GetOutcome::Transport(format!("get status {}", reply.status)),
            },
            Err(e) => GetOutcome::Transport(e),
        }
    }

    /// POST /v1/tasks/{id}/cancel. A done reply means the cancelled
    /// record is ready to fetch; a running reply means the cancel
    /// mark was taken on a running task.
    pub async fn cancel(&self, task_id: &str) -> CancelOutcome {
        let path = format!("/v1/tasks/{task_id}/cancel");
        match self.call("POST", &path, Some(serde_json::json!({})), CANCEL_TIMEOUT_MS).await {
            Ok(reply) if reply.status == 200 && reply.body.get("ok") == Some(&Value::Bool(true)) => {
                let data = reply.body.get("data");
                if data.and_then(|d| d.get("taskId")).and_then(Value::as_str) != Some(task_id) {
                    return CancelOutcome::Transport("cancel reply task id mismatch".to_string());
                }
                match data.and_then(|d| d.get("state")).and_then(Value::as_str) {
                    Some("running") => CancelOutcome::CancelPending,
                    Some("done") | Some("queued") => CancelOutcome::Done,
                    other => CancelOutcome::Transport(format!("cancel reply state {other:?}")),
                }
            }
            Ok(reply) if reply.status == 404 => CancelOutcome::NotFound,
            Ok(reply) if reply.status == 409 => CancelOutcome::Conflict,
            Ok(reply) => CancelOutcome::Transport(format!("cancel status {}", reply.status)),
            Err(e) => CancelOutcome::Transport(e),
        }
    }

    /// One HTTP call with the endpoint re-read retry: the target is
    /// read fresh per attempt, a refused connection or timeout counts
    /// as the retryable failure, and exactly one retry follows.
    async fn call(
        &self,
        method: &str,
        route: &str,
        body: Option<Value>,
        timeout_ms: u64,
    ) -> Result<Reply, String> {
        let mut last_err = String::new();
        for _attempt in 0..2 {
            let Some((_pid, port)) = read_webmoat_target(&self.endpoint_path) else {
                last_err = format!("webmoat endpoint missing: {}", self.endpoint_path.display());
                continue;
            };
            let url = format!("http://127.0.0.1:{port}{route}");
            let request = match method {
                "POST" => self.client.post(&url),
                _ => self.client.get(&url),
            };
            let request = match &body {
                Some(b) => {
                    let bytes = serde_json::to_vec(b)
                        .map_err(|e| format!("request body is not JSON: {e}"))?;
                    request
                        .header("content-type", "application/json")
                        .header(webstack_hash::HEADER, webstack_hash::digest(&bytes))
                        .body(bytes)
                }
                None => request,
            };
            let request = request.timeout(Duration::from_millis(timeout_ms));
            match request.send().await {
                Ok(resp) => {
                    let status = resp.status().as_u16();
                    let carried = resp.headers().get(webstack_hash::HEADER).cloned();
                    let bytes = match resp.bytes().await {
                        Ok(b) => b,
                        Err(e) => {
                            last_err = e.to_string();
                            continue;
                        }
                    };
                    if bytes.len() > RESPONSE_MAX_BYTES {
                        return Err(format!("response exceeds {RESPONSE_MAX_BYTES} bytes"));
                    }
                    // Verified over the exact bytes as received and before
                    // parsing: a wrong hash is a fail-closed transport error.
                    if let Some(value) = carried {
                        let given = value.to_str().unwrap_or("");
                        webstack_hash::verify(&bytes, given).map_err(|m| m.to_string())?;
                    }
                    let value: Value = serde_json::from_slice(&bytes)
                        .map_err(|e| format!("response is not JSON: {e}"))?;
                    return Ok(Reply { status, body: value });
                }
                Err(e) => {
                    last_err = e.to_string();
                    continue;
                }
            }
        }
        Err(last_err)
    }
}

fn refusal(reply: &Reply) -> Option<SubmitOutcome> {
    let error = reply.body.get("error")?;
    Some(SubmitOutcome::Refused {
        status: reply.status,
        code: error.get("code").and_then(Value::as_str).unwrap_or("").to_string(),
        message: error
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        details: error.get("details").cloned(),
    })
}

const OUTCOMES: [&str; 8] = [
    "answered",
    "refused_screen",
    "host_denied",
    "busy",
    "expired",
    "container_expired",
    "cancelled",
    "failed",
];

/// Shape and cap validation for one record-v1 value (spec 02 section
/// 10 caps). Gatehouse applies no host list and no screening; this is
/// the envelope contract only.
pub fn validate_record(record: &Value, task_id: &str, expected_client: &str) -> Result<(), String> {
    let obj = record.as_object().ok_or("record is not an object")?;
    if obj.get("v").and_then(Value::as_u64) != Some(1) {
        return Err("record v is not 1".to_string());
    }
    if obj.get("taskId").and_then(Value::as_str) != Some(task_id) {
        return Err("record taskId mismatch".to_string());
    }
    if obj.get("client").and_then(Value::as_str) != Some(expected_client) {
        return Err("record client mismatch".to_string());
    }
    let outcome = obj
        .get("outcome")
        .and_then(Value::as_str)
        .ok_or("record outcome missing")?;
    if !OUTCOMES.contains(&outcome) {
        return Err(format!("record outcome {outcome:?} unknown"));
    }
    if let Some(reason) = obj.get("reason") {
        if !reason.is_null() && !reason.is_string() {
            return Err("record reason is not a string".to_string());
        }
    }
    let answer = obj
        .get("answer")
        .and_then(Value::as_str)
        .ok_or("record answer missing")?;
    if answer.chars().count() > 1200 {
        return Err("record answer over 1200 characters".to_string());
    }
    let quotes = obj
        .get("quotes")
        .and_then(Value::as_array)
        .ok_or("record quotes missing")?;
    if quotes.len() > 5 {
        return Err("record quotes over 5".to_string());
    }
    for q in quotes {
        let text = q.get("text").and_then(Value::as_str).ok_or("quote text missing")?;
        if text.chars().count() > 400 {
            return Err("quote text over 400 characters".to_string());
        }
        check_url(q.get("url").and_then(Value::as_str).ok_or("quote url missing")?)?;
        if q.get("source").and_then(Value::as_u64).is_none() {
            return Err("quote source missing".to_string());
        }
    }
    let sources = obj
        .get("sources")
        .and_then(Value::as_array)
        .ok_or("record sources missing")?;
    if sources.len() > 10 {
        return Err("record sources over 10".to_string());
    }
    for s in sources {
        check_url(s.get("url").and_then(Value::as_str).ok_or("source url missing")?)?;
        if let Some(final_url) = s.get("finalUrl").and_then(Value::as_str) {
            check_url(final_url)?;
        }
        let redirects = s
            .get("redirects")
            .and_then(Value::as_array)
            .ok_or("source redirects missing")?;
        if redirects.len() > 5 {
            return Err("source redirects over 5".to_string());
        }
    }
    let warnings = obj
        .get("warnings")
        .and_then(Value::as_array)
        .ok_or("record warnings missing")?;
    if warnings.len() > 32 {
        return Err("record warnings over 32".to_string());
    }
    if !matches!(obj.get("partial"), Some(Value::Bool(_))) {
        return Err("record partial missing".to_string());
    }
    if obj.get("createdAt").and_then(Value::as_str).is_none() {
        return Err("record createdAt missing".to_string());
    }
    if obj.get("elapsedMs").and_then(Value::as_u64).is_none() {
        return Err("record elapsedMs missing".to_string());
    }
    if record.to_string().len() > RECORD_MAX_BYTES {
        return Err("record over 32768 serialized bytes".to_string());
    }
    Ok(())
}

fn check_url(url: &str) -> Result<(), String> {
    if url.chars().count() > 2048 {
        return Err("url over 2048 characters".to_string());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::collections::VecDeque;
    use std::io::{Read, Write};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    fn record(client: &str, task_id: &str) -> Value {
        json!({
            "v": 1, "taskId": task_id, "client": client, "outcome": "answered",
            "reason": null, "answer": "yes", "quotes": [],
            "sources": [{"url": "https://example.com/", "finalUrl": "https://example.com/",
                          "redirects": [], "status": 200}],
            "warnings": [], "partial": false,
            "createdAt": "2026-01-01T00:00:00.000Z", "elapsedMs": 5
        })
    }

    #[test]
    fn target_reads_pid_and_port_only() {
        let dir = std::env::temp_dir().join(format!("gh-forward-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("endpoint.json");
        std::fs::write(
            &path,
            r#"{"v":1,"pid":42,"port":51234,"token":"secret-token-value","started":"2026-01-01T00:00:00.000Z"}"#,
        )
        .unwrap();
        assert_eq!(read_webmoat_target(&path), Some((42, 51234)));
        assert_eq!(read_webmoat_target(&dir.join("missing.json")), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn record_shape_and_caps() {
        assert!(validate_record(&record("local", "task-1"), "task-1", "local").is_ok());
        assert!(validate_record(&record("other", "task-1"), "task-1", "local").is_err());
        let mut big = record("local", "task-1");
        big["answer"] = json!("x".repeat(1201));
        assert!(validate_record(&big, "task-1", "local").is_err());
        let mut bad_outcome = record("local", "task-1");
        bad_outcome["outcome"] = json!("mystery");
        assert!(validate_record(&bad_outcome, "task-1", "local").is_err());
        let src = record("local", "task-1")["sources"][0].clone();
        let mut ten = record("local", "task-1");
        ten["sources"] = Value::Array((0..10).map(|_| src.clone()).collect());
        assert!(validate_record(&ten, "task-1", "local").is_ok());
        let mut eleven = record("local", "task-1");
        eleven["sources"] = Value::Array((0..11).map(|_| src.clone()).collect());
        assert!(validate_record(&eleven, "task-1", "local").is_err());
    }

    /// One-shot scripted HTTP server: each queued reply answers one
    /// connection, in order, with the requested hash carrier.
    #[derive(Clone, Copy)]
    enum Carrier {
        Absent,
        Correct,
        Wrong,
    }

    fn scripted_server(replies: Vec<(u16, Value, Carrier)>) -> (u16, Arc<Mutex<Vec<String>>>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let seen2 = seen.clone();
        let replies = Arc::new(Mutex::new(replies.into_iter().rev().collect::<Vec<_>>()));
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let mut buf = vec![0u8; 8192];
                let n = stream.read(&mut buf).unwrap_or(0);
                seen2.lock().unwrap().push(String::from_utf8_lossy(&buf[..n]).into_owned());
                let Some((status, body, carrier)) = replies.lock().unwrap().pop() else {
                    break;
                };
                let text = body.to_string();
                let hash_head = match carrier {
                    Carrier::Absent => String::new(),
                    Carrier::Correct => {
                        format!("bodyHash: {}\r\n", webstack_hash::digest(text.as_bytes()))
                    }
                    Carrier::Wrong => format!("bodyHash: blake3:{}\r\n", "0".repeat(64)),
                };
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\n{hash_head}Content-Length: {}\r\nConnection: close\r\n\r\n{text}",
                    text.len()
                );
            }
        });
        (port, seen)
    }

    fn carried_hash(request: &str) -> Option<String> {
        request
            .split("\r\n\r\n")
            .next()
            .unwrap_or("")
            .lines()
            .find(|line| line.to_ascii_lowercase().starts_with("bodyhash:"))
            .map(|line| line["bodyhash:".len()..].trim().to_string())
    }

    fn endpoint_file(dir: &Path, port: u16) -> PathBuf {
        let path = dir.join("endpoint.json");
        std::fs::write(
            &path,
            format!(r#"{{"v":1,"pid":1,"port":{port},"token":"do-not-read","started":"2026-01-01T00:00:00.000Z"}}"#),
        )
        .unwrap();
        path
    }

    #[tokio::test]
    async fn submit_get_cancel_against_scripted_webmoat() {
        let dir = std::env::temp_dir().join(format!("gh-forward-it-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let rec = record("local", "task-1");
        let (port, seen) = scripted_server(vec![
            (202, json!({"ok": true, "data": {"taskId": "task-1", "state": "queued", "queuedAt": "2026-01-01T00:00:00.000Z"}}), Carrier::Absent),
            (200, json!({"ok": true, "data": {"taskId": "task-1", "state": "running", "record": null}}), Carrier::Absent),
            (200, json!({"ok": true, "data": {"taskId": "task-1", "state": "done", "record": rec}}), Carrier::Absent),
            (403, json!({"ok": false, "error": {"code": "host_denied", "message": "denied", "details": {"deniedHosts": ["x.example"]}}}), Carrier::Absent),
        ]);
        let client = ForwardClient::new(endpoint_file(&dir, port));
        let envelope = json!({"v": 1, "taskId": "task-1", "client": "local"});
        assert_eq!(
            client.submit(&envelope).await,
            SubmitOutcome::Accepted { state: "queued".to_string() }
        );
        assert_eq!(
            client.get("task-1", "local").await,
            GetOutcome::Running { state: "running".to_string() }
        );
        assert!(matches!(client.get("task-1", "local").await, GetOutcome::Done(_)));
        assert!(matches!(
            client.submit(&envelope).await,
            SubmitOutcome::Refused { status: 403, ref code, .. } if code == "host_denied"
        ));
        let requests = seen.lock().unwrap();
        assert!(requests[0].contains("\"taskId\":\"task-1\""), "submit body: {}", requests[0]);
        assert!(!requests.iter().any(|r| r.contains("do-not-read")), "control token leaked");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn body_hash_is_carried_and_a_wrong_one_fails_closed() {
        let dir = std::env::temp_dir().join(format!("gh-forward-hash-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (port, seen) = scripted_server(vec![
            (202, json!({"ok": true, "data": {"taskId": "task-1", "state": "queued", "queuedAt": "2026-01-01T00:00:00.000Z"}}), Carrier::Correct),
            (200, json!({"ok": true, "data": {"taskId": "task-1", "state": "running", "record": null}}), Carrier::Wrong),
        ]);
        let client = ForwardClient::new(endpoint_file(&dir, port));
        let envelope = json!({"v": 1, "taskId": "task-1", "client": "local"});
        assert_eq!(
            client.submit(&envelope).await,
            SubmitOutcome::Accepted { state: "queued".to_string() }
        );
        {
            let requests = seen.lock().unwrap();
            let request = &requests[0];
            let body = request.split("\r\n\r\n").nth(1).expect("request body");
            let carried = carried_hash(request).expect("bodyHash head field");
            assert_eq!(carried, webstack_hash::digest(body.as_bytes()));
        }
        match client.get("task-1", "local").await {
            GetOutcome::Transport(message) => {
                assert!(message.contains("hash-mismatch"), "message: {message}");
                assert!(!message.contains("ok"), "message carries the body: {message}");
            }
            other => panic!("expected a fail-closed transport error, got {other:?}"),
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn missing_endpoint_is_transport_after_retry() {
        let dir = std::env::temp_dir().join(format!("gh-forward-missing-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let client = ForwardClient::new(dir.join("endpoint.json"));
        assert!(matches!(
            client.get("task-1", "local").await,
            GetOutcome::Transport(_)
        ));
        let _ = std::fs::remove_dir_all(&dir);
    }

    static ENV_LOCK: Mutex<()> = Mutex::new(());

    struct EnvGuard(Vec<(&'static str, Option<std::ffi::OsString>)>);

    impl EnvGuard {
        fn bogus_proxy(proxy_url: &str) -> Self {
            let keys = [
                "HTTP_PROXY",
                "http_proxy",
                "HTTPS_PROXY",
                "https_proxy",
                "ALL_PROXY",
                "all_proxy",
                "NO_PROXY",
                "no_proxy",
            ];
            let mut saved = Vec::with_capacity(keys.len());
            for key in keys {
                saved.push((key, std::env::var_os(key)));
            }
            let saved_guard = Self(saved);
            for key in [
                "HTTP_PROXY",
                "http_proxy",
                "HTTPS_PROXY",
                "https_proxy",
                "ALL_PROXY",
                "all_proxy",
            ] {
                std::env::set_var(key, proxy_url);
            }
            std::env::remove_var("NO_PROXY");
            std::env::remove_var("no_proxy");
            saved_guard
        }
    }

    impl Drop for EnvGuard {
        fn drop(&mut self) {
            for (key, value) in self.0.drain(..) {
                match value {
                    Some(v) => std::env::set_var(key, v),
                    None => std::env::remove_var(key),
                }
            }
        }
    }

    fn read_keepalive_request(stream: &mut std::net::TcpStream) -> Option<String> {
        let mut buf: Vec<u8> = Vec::new();
        let mut chunk = [0u8; 4096];
        loop {
            if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                let head = String::from_utf8_lossy(&buf[..pos]).into_owned();
                let len: usize = head
                    .lines()
                    .find_map(|l| {
                        l.to_ascii_lowercase()
                            .strip_prefix("content-length:")
                            .map(|v| v.trim().parse().unwrap_or(0))
                    })
                    .unwrap_or(0);
                while buf.len() < pos + 4 + len {
                    let n = stream.read(&mut chunk).ok()?;
                    if n == 0 {
                        return None;
                    }
                    buf.extend_from_slice(&chunk[..n]);
                }
                return Some(head);
            }
            let n = stream.read(&mut chunk).ok()?;
            if n == 0 {
                return None;
            }
            buf.extend_from_slice(&chunk[..n]);
        }
    }

    fn keepalive_server(
        replies: Vec<(u16, Value)>,
    ) -> (u16, Arc<AtomicUsize>, Arc<Mutex<Vec<String>>>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let connections = Arc::new(AtomicUsize::new(0));
        let seen = Arc::new(Mutex::new(Vec::new()));
        let replies = Arc::new(Mutex::new(replies.into_iter().collect::<VecDeque<_>>()));
        let connections_thread = connections.clone();
        let seen_thread = seen.clone();
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                connections_thread.fetch_add(1, Ordering::SeqCst);
                let replies = replies.clone();
                let seen = seen_thread.clone();
                std::thread::spawn(move || {
                    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                    loop {
                        let Some(head) = read_keepalive_request(&mut stream) else {
                            break;
                        };
                        seen.lock().unwrap().push(head);
                        let reply = replies.lock().unwrap().pop_front();
                        let Some((status, body)) = reply else {
                            break;
                        };
                        let text = body.to_string();
                        let keep = !replies.lock().unwrap().is_empty();
                        let connection = if keep { "keep-alive" } else { "close" };
                        let _ = write!(
                            stream,
                            "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: {connection}\r\n\r\n{text}",
                            text.len()
                        );
                        let _ = stream.flush();
                        if !keep {
                            break;
                        }
                    }
                });
            }
        });
        (port, connections, seen)
    }

    #[tokio::test]
    async fn shared_client_reuses_loopback_connection() {
        let dir = std::env::temp_dir().join(format!("gh-forward-reuse-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let running = json!({"ok": true, "data": {"taskId": "task-1", "state": "running", "record": null}});
        let (port, connections, seen) = keepalive_server(vec![(200, running.clone()), (200, running)]);
        let client = ForwardClient::new(endpoint_file(&dir, port));
        assert_eq!(
            client.get("task-1", "local").await,
            GetOutcome::Running { state: "running".to_string() }
        );
        assert_eq!(
            client.get("task-1", "local").await,
            GetOutcome::Running { state: "running".to_string() }
        );
        assert_eq!(seen.lock().unwrap().len(), 2, "two requests must reach webmoat");
        assert_eq!(
            connections.load(Ordering::SeqCst),
            1,
            "shared forward client must reuse one keep-alive connection"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn forward_bypasses_bogus_proxy_for_loopback() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let proxy = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let proxy_port = proxy.local_addr().unwrap().port();
        let proxy_hits = Arc::new(AtomicUsize::new(0));
        let hits_thread = proxy_hits.clone();
        std::thread::spawn(move || {
            for mut stream in proxy.incoming().flatten() {
                hits_thread.fetch_add(1, Ordering::SeqCst);
                let _ = stream.write_all(
                    b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                );
            }
        });
        let proxy_url = format!("http://127.0.0.1:{proxy_port}");
        let _guard = EnvGuard::bogus_proxy(&proxy_url);
        let dir = std::env::temp_dir().join(format!("gh-forward-proxy-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let running = json!({"ok": true, "data": {"taskId": "task-1", "state": "running", "record": null}});
        let (port, _seen) = scripted_server(vec![(200, running, Carrier::Absent)]);
        let client = ForwardClient::new(endpoint_file(&dir, port));
        assert_eq!(
            client.get("task-1", "local").await,
            GetOutcome::Running { state: "running".to_string() }
        );
        assert_eq!(
            proxy_hits.load(Ordering::SeqCst),
            0,
            "loopback forward request must not use HTTP_PROXY or ALL_PROXY"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}

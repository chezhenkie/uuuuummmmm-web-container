//! Control endpoint helpers: endpoint file IO, bearer token checks for
//! servers, and the CLI client calls (status fetch, stop, reload) with
//! the one 401 re-read and retry over direct loopback. The bridge never
//! reads the token; it may read the endpoint pid and presence only.

use std::path::{Path, PathBuf};
use std::time::Duration;
use webstack_core::{constant_time_eq, exe_matches_instance, pid_alive, write_atomic};
use webstack_types::{EndpointBody, ErrorEnvelope};
use crate::lock::read_lock;

pub fn endpoint_path(root: &Path) -> PathBuf {
    root.join("endpoint.json")
}

pub fn write_endpoint(root: &Path, body: &EndpointBody) -> std::io::Result<()> {
    let text = serde_json::to_string(body).unwrap_or_default();
    write_atomic(&endpoint_path(root), text.as_bytes())
}

pub fn read_endpoint(root: &Path) -> Option<EndpointBody> {
    let text = std::fs::read_to_string(endpoint_path(root)).ok()?;
    serde_json::from_str(&text).ok()
}

pub fn remove_endpoint(root: &Path) {
    let _ = std::fs::remove_file(endpoint_path(root));
}

/// True when the Authorization header carries exactly `Bearer <token>`.
pub fn token_ok(headers: &axum::http::HeaderMap, token: &str) -> bool {
    let Some(value) = headers.get(axum::http::header::AUTHORIZATION) else {
        return false;
    };
    let Ok(value) = value.to_str() else {
        return false;
    };
    let Some(given) = value.strip_prefix("Bearer ") else {
        return false;
    };
    constant_time_eq(given.as_bytes(), token.as_bytes())
}

pub fn unauthorized() -> (axum::http::StatusCode, axum::Json<ErrorEnvelope>) {
    (
        axum::http::StatusCode::UNAUTHORIZED,
        axum::Json(webstack_types::err("unauthorized", "unauthorized")),
    )
}

/// Verify stop preconditions: endpoint pid equals lock pid, the pid is
/// alive, and the lock exe matches this binary in its root or running
/// now. Any mismatch is exit 3 and nothing is sent.
pub fn verify_instance(root: &Path, lock_name: &str, binary: &str) -> Result<EndpointBody, i32> {
    let lock = read_lock(&root.join(lock_name)).map_err(|_| 3)?;
    let endpoint = read_endpoint(root).ok_or(3)?;
    if endpoint.pid != lock.pid || !pid_alive(lock.pid) {
        return Err(3);
    }
    if !exe_matches_instance(lock.pid, Path::new(&lock.exe), root, binary) {
        return Err(3);
    }
    Ok(endpoint)
}

async fn post_with_retry(
    root: &Path,
    route: &str,
    body: serde_json::Value,
    timeout: Duration,
) -> Result<(u16, serde_json::Value), String> {
    let client = reqwest::Client::builder()
        .no_proxy()
        .timeout(timeout)
        .build()
        .map_err(|e| e.to_string())?;
    let mut last_err = String::new();
    for _attempt in 0..2 {
        let endpoint = read_endpoint(root).ok_or_else(|| "no endpoint file".to_string())?;
        let url = format!("http://127.0.0.1:{}{route}", endpoint.port);
        let sent = client
            .post(&url)
            .bearer_auth(&endpoint.token)
            .json(&body)
            .send()
            .await;
        match sent {
            Ok(resp) => {
                let status = resp.status().as_u16();
                if status == 401 {
                    // A restart writes a new token; re-read and retry once.
                    last_err = "unauthorized".to_string();
                    continue;
                }
                let value = resp
                    .json::<serde_json::Value>()
                    .await
                    .unwrap_or(serde_json::Value::Null);
                return Ok((status, value));
            }
            Err(e) => last_err = e.to_string(),
        }
    }
    Err(last_err)
}

/// GET /v1/status with a short timeout for the plain status command.
/// A 401 re-reads the endpoint file once and retries once, because a
/// restart writes a new port and token.
pub async fn fetch_snapshot(
    root: &Path,
    endpoint: &EndpointBody,
    timeout_ms: u64,
) -> Option<serde_json::Value> {
    let client = reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_millis(timeout_ms))
        .build()
        .ok()?;
    let mut current = endpoint.clone();
    for attempt in 0..2 {
        let url = format!("http://127.0.0.1:{}/v1/status", current.port);
        let resp = client
            .get(&url)
            .bearer_auth(&current.token)
            .send()
            .await
            .ok()?;
        let status = resp.status();
        if status.as_u16() == 401 && attempt == 0 {
            current = read_endpoint(root)?;
            continue;
        }
        if !status.is_success() {
            return None;
        }
        let value: serde_json::Value = resp.json().await.ok()?;
        return value.get("data").cloned();
    }
    None
}

pub async fn wait_pid_exit(pid: u32, within: Duration) -> bool {
    let deadline = tokio::time::Instant::now() + within;
    loop {
        if !pid_alive(pid) {
            return true;
        }
        if tokio::time::Instant::now() >= deadline {
            return false;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// `stop` CLI semantics: 0 stopped, 1 still running, 3 no instance,
/// 4 a failed request.
pub async fn stop_instance(root: &Path, lock_name: &str, binary: &str) -> i32 {
    let endpoint = match verify_instance(root, lock_name, binary) {
        Ok(e) => e,
        Err(code) => return code,
    };
    match post_with_retry(
        root,
        "/v1/stop",
        serde_json::json!({}),
        Duration::from_secs(5),
    )
    .await
    {
        Ok((status, _)) if status == 200 => {
            if wait_pid_exit(endpoint.pid, Duration::from_secs(10)).await {
                0
            } else {
                1
            }
        }
        Ok(_) => 4,
        Err(_) => {
            if pid_alive(endpoint.pid) {
                4
            } else {
                0
            }
        }
    }
}

/// `reload` CLI semantics: 0 applied, 1 refused, 3 no instance.
pub async fn reload_instance(root: &Path, lock_name: &str, binary: &str) -> i32 {
    if verify_instance(root, lock_name, binary).is_err() {
        return 3;
    }
    match post_with_retry(
        root,
        "/v1/reload",
        serde_json::json!({}),
        Duration::from_secs(5),
    )
    .await
    {
        Ok((status, _)) if status == 200 => 0,
        Ok(_) => 1,
        Err(_) => 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::ffi::OsString;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    fn temp_root(tag: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let root = std::env::temp_dir().join(format!(
            "webstack-control-{tag}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    fn test_endpoint(port: u16, pid: u32, token: &str) -> EndpointBody {
        EndpointBody {
            v: 1,
            pid,
            port,
            token: token.to_string(),
            started: "2026-01-01T00:00:00.000Z".to_string(),
        }
    }

    async fn read_http_request(stream: &mut tokio::net::TcpStream) -> Option<String> {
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
                    let n = stream.read(&mut chunk).await.ok()?;
                    if n == 0 {
                        return None;
                    }
                    buf.extend_from_slice(&chunk[..n]);
                }
                return Some(head);
            }
            let n = stream.read(&mut chunk).await.ok()?;
            if n == 0 {
                return None;
            }
            buf.extend_from_slice(&chunk[..n]);
        }
    }

    fn auth_header(head: &str) -> Option<String> {
        head.lines().find_map(|line| {
            let (name, value) = line.split_once(':')?;
            if name.eq_ignore_ascii_case("authorization") {
                Some(value.trim().to_string())
            } else {
                None
            }
        })
    }

    async fn respond_json(stream: &mut tokio::net::TcpStream, status: u16, body: &serde_json::Value) {
        let text = body.to_string();
        let _ = stream
            .write_all(
                format!(
                    "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
                    text.len()
                )
                .as_bytes(),
            )
            .await;
    }

    static ENV_LOCK: Mutex<()> = Mutex::new(());

    struct EnvGuard(Vec<(&'static str, Option<OsString>)>);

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
            let guard = Self(saved);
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
            guard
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

    #[tokio::test]
    async fn fetch_snapshot_retries_once_after_401_rereading_endpoint() {
        let root = temp_root("retry");
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let root_server = root.clone();
        let auths = Arc::new(Mutex::new(Vec::new()));
        let auths_server = auths.clone();
        let server = tokio::spawn(async move {
            for _ in 0..2 {
                let Ok((mut stream, _)) = listener.accept().await else {
                    break;
                };
                let Some(head) = read_http_request(&mut stream).await else {
                    break;
                };
                let first = {
                    let mut guard = auths_server.lock().unwrap();
                    guard.push(auth_header(&head).unwrap_or_default());
                    guard.len() == 1
                };
                if first {
                    write_endpoint(&root_server, &test_endpoint(port, 2, "new-token")).unwrap();
                    respond_json(
                        &mut stream,
                        401,
                        &json!({"ok": false, "error": {"code": "unauthorized", "message": "unauthorized"}}),
                    )
                    .await;
                } else {
                    respond_json(
                        &mut stream,
                        200,
                        &json!({"ok": true, "data": {"phase": "ready"}}),
                    )
                    .await;
                }
            }
        });
        write_endpoint(&root, &test_endpoint(port, 1, "old-token")).unwrap();
        let endpoint = read_endpoint(&root).unwrap();
        let snapshot = fetch_snapshot(&root, &endpoint, 1000).await;
        assert_eq!(snapshot, Some(json!({"phase": "ready"})));
        assert_eq!(
            *auths.lock().unwrap(),
            vec!["Bearer old-token".to_string(), "Bearer new-token".to_string()]
        );
        server.abort();
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn fetch_snapshot_gives_up_after_second_401() {
        let root = temp_root("retry2");
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let seen = Arc::new(AtomicUsize::new(0));
        let seen_server = seen.clone();
        let server = tokio::spawn(async move {
            loop {
                let Ok((mut stream, _)) = listener.accept().await else {
                    break;
                };
                let Some(_head) = read_http_request(&mut stream).await else {
                    break;
                };
                seen_server.fetch_add(1, Ordering::SeqCst);
                respond_json(
                    &mut stream,
                    401,
                    &json!({"ok": false, "error": {"code": "unauthorized", "message": "unauthorized"}}),
                )
                .await;
            }
        });
        write_endpoint(&root, &test_endpoint(port, 1, "old-token")).unwrap();
        let endpoint = read_endpoint(&root).unwrap();
        assert_eq!(fetch_snapshot(&root, &endpoint, 1000).await, None);
        assert_eq!(seen.load(Ordering::SeqCst), 2, "must retry exactly once");
        server.abort();
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn control_clients_bypass_bogus_proxy_for_loopback() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let proxy = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let proxy_port = proxy.local_addr().unwrap().port();
        let proxy_hits = Arc::new(AtomicUsize::new(0));
        let hits_proxy = proxy_hits.clone();
        let proxy_task = tokio::spawn(async move {
            loop {
                let Ok((mut stream, _)) = proxy.accept().await else {
                    break;
                };
                hits_proxy.fetch_add(1, Ordering::SeqCst);
                let _ = stream
                    .write_all(
                        b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                    )
                    .await;
            }
        });
        let proxy_url = format!("http://127.0.0.1:{proxy_port}");
        let _guard = EnvGuard::bogus_proxy(&proxy_url);

        let root = temp_root("proxy");
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = tokio::spawn(async move {
            for _ in 0..2 {
                let Ok((mut stream, _)) = listener.accept().await else {
                    break;
                };
                let Some(_head) = read_http_request(&mut stream).await else {
                    break;
                };
                respond_json(&mut stream, 200, &json!({"ok": true, "data": {}})).await;
            }
        });
        write_endpoint(&root, &test_endpoint(port, 1, "token")).unwrap();
        let endpoint = read_endpoint(&root).unwrap();
        assert_eq!(
            fetch_snapshot(&root, &endpoint, 1000).await,
            Some(json!({}))
        );
        assert!(
            post_with_retry(&root, "/v1/stop", json!({}), Duration::from_secs(1))
                .await
                .is_ok()
        );
        assert_eq!(
            proxy_hits.load(Ordering::SeqCst),
            0,
            "control loopback calls must not use HTTP_PROXY or ALL_PROXY"
        );
        server.abort();
        proxy_task.abort();
        let _ = std::fs::remove_dir_all(&root);
    }
}

//! Control endpoint helpers: endpoint file IO, bearer token checks for
//! servers, and the CLI client calls (status fetch, stop, reload) with
//! the one 401 re-read and retry. The bridge never reads the token; it
//! may read the endpoint pid and presence only.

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
pub async fn fetch_snapshot(
    endpoint: &EndpointBody,
    timeout_ms: u64,
) -> Option<serde_json::Value> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_millis(timeout_ms))
        .build()
        .ok()?;
    let url = format!("http://127.0.0.1:{}/v1/status", endpoint.port);
    let resp = client
        .get(&url)
        .bearer_auth(&endpoint.token)
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let value: serde_json::Value = resp.json().await.ok()?;
    value.get("data").cloned()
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

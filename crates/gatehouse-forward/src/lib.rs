//! Forward target reading: gatehouse reads webmoat's endpoint file for
//! pid and port only, never the control token, in both modes. The task
//! forward client (submit, get, cancel with the one re-read retry)
//! lands in Phase 2 with the task flow.

use std::path::Path;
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

#[cfg(test)]
mod tests {
    use super::*;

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
}

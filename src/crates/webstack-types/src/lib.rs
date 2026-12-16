//! Shared JSON types: the response envelope, lock body, and endpoint
//! body. Field order in serialized output follows the spec examples.
//! No executables live here.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fmt;

/// `{"ok":true,"data":{...}}` success envelope.
#[derive(Debug, Clone, Serialize)]
pub struct OkEnvelope<T> {
    pub ok: bool,
    pub data: T,
}

/// `{"ok":false,"error":{"code":"...","message":"...","details":{...}}}`.
#[derive(Debug, Clone, Serialize)]
pub struct ErrorEnvelope {
    pub ok: bool,
    pub error: ErrorBody,
}

#[derive(Debug, Clone, Serialize)]
pub struct ErrorBody {
    pub code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<Value>,
}

pub fn ok<T>(data: T) -> OkEnvelope<T> {
    OkEnvelope { ok: true, data }
}

pub fn err(code: &str, message: &str) -> ErrorEnvelope {
    err_with(code, message, None)
}

pub fn err_with(code: &str, message: &str, details: Option<Value>) -> ErrorEnvelope {
    ErrorEnvelope {
        ok: false,
        error: ErrorBody {
            code: code.to_string(),
            message: message.to_string(),
            details,
        },
    }
}

/// Lock body. A body without a phase reads as starting.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LockBody {
    pub v: u32,
    pub pid: u32,
    pub started: String,
    #[serde(default = "default_phase")]
    pub phase: String,
    pub exe: String,
}

fn default_phase() -> String {
    "starting".to_string()
}

impl Default for LockBody {
    fn default() -> Self {
        Self {
            v: 1,
            pid: 0,
            started: String::new(),
            phase: default_phase(),
            exe: String::new(),
        }
    }
}

/// Control endpoint body: pid, port, per-process token, started.
#[derive(Clone, Serialize, Deserialize)]
pub struct EndpointBody {
    pub v: u32,
    pub pid: u32,
    pub port: u16,
    pub token: String,
    pub started: String,
}

impl fmt::Debug for EndpointBody {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EndpointBody")
            .field("v", &self.v)
            .field("pid", &self.pid)
            .field("port", &self.port)
            .field("token", &"<redacted>")
            .field("started", &self.started)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn envelopes_match_spec_shape() {
        assert_eq!(
            serde_json::to_value(ok(json!({"a": 1}))).unwrap(),
            json!({"ok": true, "data": {"a": 1}})
        );
        assert_eq!(
            serde_json::to_value(err("invalid", "bad field")).unwrap(),
            json!({"ok": false, "error": {"code": "invalid", "message": "bad field"}})
        );
        let with_details = err_with(
            "host_denied",
            "denied",
            Some(json!({"deniedHosts": ["x.example"]})),
        );
        let v = serde_json::to_value(with_details).unwrap();
        assert_eq!(v["error"]["details"]["deniedHosts"][0], "x.example");
    }

    #[test]
    fn lock_without_phase_reads_starting() {
        let body: LockBody = serde_json::from_str(
            r#"{"v":1,"pid":7,"started":"2026-01-01T00:00:00.000Z","exe":"/bin/x"}"#,
        )
        .unwrap();
        assert_eq!(body.phase, "starting");
    }

    #[test]
    fn endpoint_debug_redacts_token() {
        let body = EndpointBody {
            v: 1,
            pid: 42,
            port: 51234,
            token: "super-secret-control-token".to_string(),
            started: "2026-01-01T00:00:00.000Z".to_string(),
        };
        let rendered = format!("{body:?}");
        assert!(!rendered.contains("super-secret-control-token"), "{rendered}");
        assert!(rendered.contains("<redacted>"), "{rendered}");
        assert!(rendered.contains("51234"), "{rendered}");
    }
}

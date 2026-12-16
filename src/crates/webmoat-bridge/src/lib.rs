//! Bridge line client per spec 02 section 6 and bridge spec 03:
//! demand and release carry the 16-hex process instance, status
//! reads poll the container entry, and a refused connection or a
//! generation mismatch re-reads the discovery file and retries
//! once. Version mismatch, malformed JSON and unknown errors are
//! typed failures and are never retried blindly. The gate decision
//! point is built only when the bridge settles its form (Phase 6);
//! this crate sends no content, URLs or tokens, only the demand,
//! release and status lines.

#[cfg(any(feature = "test-support", test))]
pub mod fake;

use serde_json::Value;
use std::fmt;
use std::path::PathBuf;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use webstack_core::random_hex;

const DEMAND_TIMEOUT: Duration = Duration::from_secs(5);
const RELEASE_TIMEOUT: Duration = Duration::from_secs(5);
const STATUS_TIMEOUT: Duration = Duration::from_secs(2);
const MAX_LINE_BYTES: usize = 64 * 1024;

/// One failed bridge line call. The caller maps these onto task
/// outcomes; nothing here retries beyond the discovery re-read
/// rule in bridge spec 03.
#[derive(Debug, Clone, PartialEq)]
pub enum LineError {
    /// The bridge could not be reached after the one discovery
    /// re-read retry: connect refused, an IO error, or a timeout.
    Unreachable(String),
    /// The discovery file, a response line, or the reply JSON did
    /// not parse, or the connection closed with no reply.
    Malformed(String),
    /// The bridge answered a version error.
    Version(String),
    /// The bridge answered an error this client does not name.
    Unknown(String),
    /// The bridge refused the call. `error` is the reply error
    /// value (`refused`, `exhausted`, `duplicate`, `unowned`);
    /// `reason` is the reply reason when one is present.
    Refused {
        error: String,
        reason: Option<String>,
    },
}

impl LineError {
    pub fn is_unreachable(&self) -> bool {
        matches!(self, LineError::Unreachable(_))
    }
}

impl fmt::Display for LineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LineError::Unreachable(m) => write!(f, "bridge unreachable: {m}"),
            LineError::Malformed(m) => write!(f, "bridge reply malformed: {m}"),
            LineError::Version(m) => write!(f, "bridge version mismatch: {m}"),
            LineError::Unknown(m) => write!(f, "bridge reply unknown error: {m}"),
            LineError::Refused { error, reason } => match reason {
                Some(r) => write!(f, "bridge refused ({error}): {r}"),
                None => write!(f, "bridge refused ({error})"),
            },
        }
    }
}

impl std::error::Error for LineError {}

/// One service entry from a status reply.
#[derive(Debug, Clone, PartialEq)]
pub struct ServiceEntry {
    pub id: String,
    pub phase: String,
    pub reason: Option<String>,
    pub expires_at: Option<i64>,
    pub retries: Option<u64>,
    pub instance: Option<String>,
    pub forced: bool,
    pub probe: Option<String>,
    pub observed_state: Option<String>,
    pub exit_code: Option<i64>,
}

struct Discovery {
    version: String,
    port: u16,
    generation: String,
}

enum AttemptError {
    StaleGeneration,
    RefusedConnect(String),
    Failed(LineError),
}

/// The webmoat side of the bridge line protocol. One client per
/// process: the instance is made here at construction and sent on
/// every demand and release.
pub struct BridgeClient {
    discovery_path: PathBuf,
    instance: String,
}

impl BridgeClient {
    pub fn new(discovery_path: PathBuf) -> Result<BridgeClient, String> {
        let instance = random_hex(8)?;
        Ok(BridgeClient {
            discovery_path,
            instance,
        })
    }

    /// Test construction with a caller-chosen instance.
    pub fn with_instance(discovery_path: PathBuf, instance: String) -> BridgeClient {
        BridgeClient {
            discovery_path,
            instance,
        }
    }

    pub fn instance(&self) -> &str {
        &self.instance
    }

    pub async fn demand(&self, service: &str) -> Result<Value, LineError> {
        let line = format!("demand {service} {}", self.instance);
        self.call(&line, DEMAND_TIMEOUT).await
    }

    pub async fn release(&self, service: &str) -> Result<Value, LineError> {
        let line = format!("release {service} {}", self.instance);
        self.call(&line, RELEASE_TIMEOUT).await
    }

    pub async fn status(&self) -> Result<Vec<ServiceEntry>, LineError> {
        let value = self.call("status", STATUS_TIMEOUT).await?;
        let services = value
            .get("services")
            .and_then(Value::as_array)
            .ok_or_else(|| {
                LineError::Malformed("status reply has no services array".to_string())
            })?;
        let mut entries = Vec::with_capacity(services.len());
        for value in services {
            let entry = entry_from(value).map_err(|message| {
                LineError::Malformed(format!("status reply service entry: {message}"))
            })?;
            entries.push(entry);
        }
        Ok(entries)
    }

    pub async fn status_entry(&self, service: &str) -> Result<Option<ServiceEntry>, LineError> {
        Ok(self
            .status()
            .await?
            .into_iter()
            .find(|e| e.id == service))
    }

    async fn call(&self, action: &str, timeout: Duration) -> Result<Value, LineError> {
        for attempt in 0..2 {
            let discovery = self.read_discovery().await?;
            match self.attempt(&discovery, action, timeout).await {
                Ok(value) => return Ok(value),
                Err(AttemptError::StaleGeneration) if attempt == 0 => continue,
                Err(AttemptError::RefusedConnect(_)) if attempt == 0 => continue,
                Err(AttemptError::StaleGeneration) => {
                    return Err(LineError::Malformed(
                        "bridge generation still stale after one retry".to_string(),
                    ))
                }
                Err(AttemptError::RefusedConnect(m)) => {
                    return Err(LineError::Unreachable(m))
                }
                Err(AttemptError::Failed(e)) => return Err(e),
            }
        }
        Err(LineError::Unreachable(
            "bridge call exhausted its retry".to_string(),
        ))
    }

    async fn read_discovery(&self) -> Result<Discovery, LineError> {
        let text = tokio::fs::read_to_string(&self.discovery_path)
            .await
            .map_err(|e| {
                LineError::Malformed(format!(
                    "cannot read bridge discovery {}: {e}",
                    self.discovery_path.display()
                ))
            })?;
        let mut parts = text.split_whitespace();
        let version = parts.next().unwrap_or_default().to_string();
        let port_text = parts.next().unwrap_or_default();
        let generation = parts.next().unwrap_or_default().to_string();
        let port: u16 = port_text.parse().map_err(|_| {
            LineError::Malformed(format!(
                "bridge discovery port {port_text:?} is not a port number"
            ))
        })?;
        if version.is_empty() || generation.is_empty() || port == 0 {
            return Err(LineError::Malformed(
                "bridge discovery needs <version> <port> <generation>".to_string(),
            ));
        }
        Ok(Discovery {
            version,
            port,
            generation,
        })
    }

    async fn attempt(
        &self,
        discovery: &Discovery,
        action: &str,
        timeout: Duration,
    ) -> Result<Value, AttemptError> {
        let addr = ("127.0.0.1", discovery.port);
        let mut stream = match tokio::time::timeout(timeout, TcpStream::connect(addr)).await {
            Ok(Ok(s)) => s,
            Ok(Err(e)) => return Err(AttemptError::RefusedConnect(e.to_string())),
            Err(_) => {
                return Err(AttemptError::Failed(LineError::Unreachable(
                    "connect timed out".to_string(),
                )))
            }
        };
        let line = format!("{} {} {action}\n", discovery.version, discovery.generation);
        let write = async {
            stream.write_all(line.as_bytes()).await?;
            stream.flush().await
        };
        if let Err(e) = timeout_or_io(write, timeout).await {
            return Err(AttemptError::Failed(unreachable_io("write", &e)));
        }
        let reply = match read_line(&mut stream, timeout).await {
            Ok(r) => r,
            Err(e) => return Err(AttemptError::Failed(e)),
        };
        let text = reply.trim_end_matches(['\r', '\n']);
        let (generation, json_text) = match text.split_once(' ') {
            Some(pair) => pair,
            None => {
                return Err(AttemptError::Failed(LineError::Malformed(format!(
                    "bridge reply has no generation field: {text:?}"
                ))))
            }
        };
        if generation != discovery.generation {
            return Err(AttemptError::StaleGeneration);
        }
        let value: Value = match serde_json::from_str(json_text) {
            Ok(v) => v,
            Err(e) => {
                return Err(AttemptError::Failed(LineError::Malformed(format!(
                    "bridge reply JSON: {e}"
                ))))
            }
        };
        let require_ok = matches!(
            action.split_whitespace().next(),
            Some("demand") | Some("release")
        );
        reply_value(value, require_ok).map_err(AttemptError::Failed)
    }
}

async fn timeout_or_io(
    fut: impl std::future::Future<Output = std::io::Result<()>>,
    timeout: Duration,
) -> Result<(), String> {
    match tokio::time::timeout(timeout, fut).await {
        Ok(Ok(())) => Ok(()),
        Ok(Err(e)) => Err(e.to_string()),
        Err(_) => Err("timed out".to_string()),
    }
}

fn unreachable_io(what: &str, message: &str) -> LineError {
    LineError::Unreachable(format!("{what} failed: {message}"))
}

async fn read_line(stream: &mut TcpStream, timeout: Duration) -> Result<String, LineError> {
    let read = async {
        let mut buf: Vec<u8> = Vec::with_capacity(1024);
        let mut chunk = [0u8; 4096];
        loop {
            let n = stream.read(&mut chunk).await?;
            if n == 0 {
                break;
            }
            buf.extend_from_slice(&chunk[..n]);
            if buf.len() > MAX_LINE_BYTES {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "bridge reply line over the size cap",
                ));
            }
            if buf.contains(&b'\n') {
                break;
            }
        }
        Ok(buf)
    };
    let bytes = match tokio::time::timeout(timeout, read).await {
        Ok(Ok(bytes)) => bytes,
        Ok(Err(e)) if e.kind() == std::io::ErrorKind::InvalidData => {
            return Err(LineError::Malformed(e.to_string()))
        }
        Ok(Err(e)) => {
            return Err(LineError::Unreachable(format!("read failed: {e}")))
        }
        Err(_) => {
            return Err(LineError::Unreachable(
                "read failed: read timed out".to_string(),
            ))
        }
    };
    if bytes.is_empty() {
        return Err(LineError::Malformed(
            "bridge closed the connection with no reply".to_string(),
        ));
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// Map a parsed reply onto a value or a typed failure. Demand and
/// release replies must carry an explicit boolean `ok`; status replies
/// have no `ok` field and pass through as status-shaped successes.
fn reply_value(value: Value, require_ok: bool) -> Result<Value, LineError> {
    if let Some(v) = value.get("v") {
        if v.as_i64() != Some(1) {
            return Err(LineError::Version(format!(
                "reply v is {v}, supported [1]"
            )));
        }
    }
    match value.get("ok") {
        Some(Value::Bool(true)) => Ok(value),
        Some(Value::Bool(false)) => {
            let error = value
                .get("error")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            match error.as_str() {
                "version" => Err(LineError::Version(format!(
                    "supported {} offered {}",
                    value.get("supported").map(Value::to_string).unwrap_or_default(),
                    value.get("offered").map(Value::to_string).unwrap_or_default()
                ))),
                "refused" | "exhausted" | "duplicate" | "unowned" => {
                    Err(LineError::Refused {
                        reason: value
                            .get("reason")
                            .and_then(Value::as_str)
                            .map(str::to_string),
                        error,
                    })
                }
                "" => Err(LineError::Unknown(
                    "refusal reply carries no error value".to_string(),
                )),
                other => Err(LineError::Unknown(format!(
                    "bridge error value {other:?}"
                ))),
            }
        }
        Some(_) => Err(LineError::Malformed(
            "reply ok field is not a boolean".to_string(),
        )),
        None if require_ok => Err(LineError::Malformed(
            "reply has no ok field".to_string(),
        )),
        None => Ok(value),
    }
}

fn entry_from(value: &Value) -> Result<ServiceEntry, String> {
    let obj = value
        .as_object()
        .ok_or_else(|| "entry is not an object".to_string())?;
    let id = obj
        .get("id")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "entry id missing".to_string())?
        .to_string();
    let phase = obj
        .get("phase")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("entry {id} phase missing"))?
        .to_string();
    let optional_str = |field: &str| -> Result<Option<String>, String> {
        match obj.get(field) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::String(s)) => Ok(Some(s.clone())),
            Some(_) => Err(format!("entry {id} field {field} is not a string")),
        }
    };
    let reason = optional_str("reason")?;
    let instance = optional_str("instance")?;
    let expires_at = match obj.get("expiresAt") {
        None | Some(Value::Null) => None,
        Some(v) => Some(v.as_i64().ok_or_else(|| {
            format!("entry {id} field expiresAt is not an integer")
        })?),
    };
    let retries = match obj.get("retries") {
        None | Some(Value::Null) => None,
        Some(v) => Some(v.as_u64().ok_or_else(|| {
            format!("entry {id} field retries is not an integer")
        })?),
    };
    let forced_field = match obj.get("forced") {
        None | Some(Value::Null) => false,
        Some(Value::Bool(flag)) => *flag,
        Some(_) => return Err(format!("entry {id} field forced is not a boolean")),
    };
    let observed = match obj.get("observed") {
        None | Some(Value::Null) => None,
        Some(Value::Object(observed)) => Some(observed),
        Some(_) => return Err(format!("entry {id} field observed is not an object")),
    };
    let observed_str = |field: &str| -> Result<Option<String>, String> {
        match observed.and_then(|o| o.get(field)) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::String(s)) => Ok(Some(s.clone())),
            Some(_) => Err(format!("entry {id} observed.{field} is not a string")),
        }
    };
    let probe = observed_str("probe")?;
    let observed_state = observed_str("state")?;
    let exit_code = match observed.and_then(|o| o.get("exitCode")) {
        None | Some(Value::Null) => None,
        Some(v) => Some(v.as_i64().ok_or_else(|| {
            format!("entry {id} observed.exitCode is not an integer")
        })?),
    };
    let observed_forced = match observed.and_then(|o| o.get("forced")) {
        None | Some(Value::Null) => false,
        Some(Value::Bool(flag)) => *flag,
        Some(_) => {
            return Err(format!("entry {id} observed.forced is not a boolean"))
        }
    };
    let forced = forced_field
        || observed_forced
        || reason.as_deref() == Some("forced")
        || (phase == "exited" && reason.as_deref() == Some("expired"));
    Ok(ServiceEntry {
        id,
        phase,
        expires_at,
        retries,
        instance,
        reason,
        forced,
        probe,
        observed_state,
        exit_code,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use fake::{FakeBridge, Reply};
    use serde_json::json;
    use std::path::PathBuf;

    fn test_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "webmoat-bridge-test-{}-{name}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn client(fake: &FakeBridge) -> BridgeClient {
        BridgeClient::with_instance(
            fake.discovery_path(),
            "a1b2c3d4e5f60718".to_string(),
        )
    }

    #[tokio::test]
    async fn demand_status_release_flow() {
        let dir = test_dir("flow");
        let mut fake = FakeBridge::start(&dir).await;
        fake.set_polls_to_ready(1);
        let c = client(&fake);
        let reply = c.demand("webmoat-container").await.unwrap();
        assert_eq!(reply["phase"], "starting");
        assert_eq!(
            fake.requests()[0],
            "test-bridge-1 1234-5678 demand webmoat-container a1b2c3d4e5f60718"
        );
        let first = c.status_entry("webmoat-container").await.unwrap().unwrap();
        assert_eq!(first.phase, "starting");
        let ready = c.status_entry("webmoat-container").await.unwrap().unwrap();
        assert_eq!(ready.phase, "ready");
        assert_eq!(ready.probe.as_deref(), Some("healthy"));
        assert_eq!(ready.observed_state.as_deref(), Some("running"));
        assert_eq!(ready.instance.as_deref(), Some("a1b2c3d4e5f60718"));
        let release = c.release("webmoat-container").await.unwrap();
        assert_eq!(release["phase"], "stopping");
        let exited = c.status_entry("webmoat-container").await.unwrap().unwrap();
        assert_eq!(exited.phase, "exited");
        assert_eq!(exited.exit_code, Some(0));
        assert!(!exited.forced);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn held_and_exhausted_are_typed_refusals() {
        let dir = test_dir("refused");
        let mut fake = FakeBridge::start(&dir).await;
        fake.script_demand(Reply::Json(json!({
            "v":1,"ok":false,"error":"refused","reason":"held",
            "service":"webmoat-container","phase":"held","retries":1,"expiresAt":null
        })));
        fake.script_demand(Reply::Json(json!({
            "v":1,"ok":false,"error":"exhausted",
            "service":"webmoat-container","phase":"held","retries":2,"expiresAt":null
        })));
        let c = client(&fake);
        let held = c.demand("webmoat-container").await.unwrap_err();
        assert_eq!(
            held,
            LineError::Refused {
                error: "refused".to_string(),
                reason: Some("held".to_string())
            }
        );
        let exhausted = c.demand("webmoat-container").await.unwrap_err();
        assert_eq!(
            exhausted,
            LineError::Refused {
                error: "exhausted".to_string(),
                reason: None
            }
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn generation_mismatch_rereads_and_retries_once() {
        let dir = test_dir("generation");
        let mut fake = FakeBridge::start(&dir).await;
        fake.set_wrong_generation_once();
        let c = client(&fake);
        c.demand("webmoat-container").await.unwrap();
        assert_eq!(fake.demand_count(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn malformed_and_version_replies_are_typed() {
        let dir = test_dir("typed");
        let mut fake = FakeBridge::start(&dir).await;
        let generation = fake.generation().to_string();
        fake.script_demand(Reply::Raw(format!("{generation} not-json")));
        fake.script_demand(Reply::Json(json!({
            "v":1,"ok":false,"error":"version","supported":[1],"offered":2
        })));
        let c = client(&fake);
        let malformed = c.demand("webmoat-container").await.unwrap_err();
        assert!(matches!(malformed, LineError::Malformed(_)), "{malformed:?}");
        let version = c.demand("webmoat-container").await.unwrap_err();
        assert!(matches!(version, LineError::Version(_)), "{version:?}");
        assert_eq!(fake.demand_count(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn closed_port_is_unreachable() {
        let dir = test_dir("closed");
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        drop(listener);
        let discovery = dir.join("endpoint");
        std::fs::write(&discovery, format!("test-bridge-1 {port} 1234-5678\n")).unwrap();
        let c = BridgeClient::with_instance(
            discovery,
            "a1b2c3d4e5f60718".to_string(),
        );
        let err = c.demand("webmoat-container").await.unwrap_err();
        assert!(err.is_unreachable(), "{err:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn status_entry_absent_when_idle() {
        let dir = test_dir("idle");
        let fake = FakeBridge::start(&dir).await;
        let c = client(&fake);
        assert!(c.status_entry("webmoat-container").await.unwrap().is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn eof_reply_is_malformed_not_unreachable() {
        let dir = test_dir("eof");
        let mut fake = FakeBridge::start(&dir).await;
        fake.script_demand(Reply::Drop);
        let c = client(&fake);
        let err = c.demand("webmoat-container").await.unwrap_err();
        assert!(matches!(err, LineError::Malformed(_)), "{err:?}");
        assert!(!err.is_unreachable());
        assert_eq!(fake.demand_count(), 1, "malformed reply must not retry");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn oversized_reply_line_is_malformed() {
        let dir = test_dir("oversize");
        let mut fake = FakeBridge::start(&dir).await;
        fake.script_demand(Reply::Raw("x".repeat(MAX_LINE_BYTES + 16)));
        let c = client(&fake);
        let err = c.demand("webmoat-container").await.unwrap_err();
        assert!(matches!(err, LineError::Malformed(_)), "{err:?}");
        assert!(!err.is_unreachable());
        assert_eq!(fake.demand_count(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn missing_ok_is_malformed_for_demand_and_release() {
        let dir = test_dir("missingok");
        let mut fake = FakeBridge::start(&dir).await;
        fake.script_demand(Reply::Json(json!({
            "v":1,"service":"webmoat-container","phase":"starting"
        })));
        fake.script_release(Reply::Json(json!({
            "v":1,"service":"webmoat-container","phase":"stopping"
        })));
        let c = client(&fake);
        let demand = c.demand("webmoat-container").await.unwrap_err();
        assert!(matches!(demand, LineError::Malformed(_)), "{demand:?}");
        let release = c.release("webmoat-container").await.unwrap_err();
        assert!(matches!(release, LineError::Malformed(_)), "{release:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn malformed_status_entry_is_rejected() {
        let dir = test_dir("badstatus");
        let mut fake = FakeBridge::start(&dir).await;
        fake.script_status(Reply::Json(json!({
            "v":1,"pid":4242,"generation":"1234-5678",
            "services":[{"phase":"ready"}]
        })));
        fake.script_status(Reply::Json(json!({
            "v":1,"pid":4242,"generation":"1234-5678",
            "services":[{"id":"webmoat-container"}]
        })));
        let c = client(&fake);
        let first = c.status().await.unwrap_err();
        assert!(matches!(first, LineError::Malformed(_)), "{first:?}");
        let second = c.status_entry("webmoat-container").await.unwrap_err();
        assert!(matches!(second, LineError::Malformed(_)), "{second:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

//! gatehouse strict config (spec 03 section 4): unknown fields fail,
//! version 1 required, forward.webmoatEndpoint required in both modes.
//! Paths are root-relative unless absolute.

use serde::{Deserialize, Serialize};
use std::path::{Component, Path, PathBuf};
use webstack_core::FieldError;

pub const CONFIG_CAP: usize = 8 * 1_048_576;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct GatehouseConfig {
    pub v: u32,
    pub mcp: McpCfg,
    pub forward: ForwardCfg,
    pub task: TaskCfg,
    #[serde(default)]
    pub tokens: TokensCfg,
    #[serde(default)]
    pub records: RecordsCfg,
    #[serde(default)]
    pub results: ResultsCfg,
    pub logging: LoggingCfg,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct McpCfg {
    pub bind: String,
    pub port: u64,
    #[serde(default = "d_body")]
    pub max_body_bytes: u64,
    #[serde(default = "d_inflight")]
    pub max_in_flight_per_client: u64,
    #[serde(default = "d_rpm")]
    pub requests_per_minute_per_client: u64,
    #[serde(default = "d_conn")]
    pub max_connections: u64,
    #[serde(default)]
    pub require_hash_clients: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ForwardCfg {
    pub webmoat_endpoint: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct TaskCfg {
    #[serde(default = "d_ask_wait")]
    pub ask_wait_ms: u64,
    #[serde(default = "d_poll")]
    pub poll_ms: u64,
    #[serde(default = "d_deadline")]
    pub deadline_ms: u64,
    #[serde(default = "d_task_body")]
    pub body_bytes: u64,
    #[serde(default = "d_tokens")]
    pub answer_tokens: u64,
    #[serde(default = "d5")]
    pub max_urls: u64,
    #[serde(default = "d_query")]
    pub max_query_chars: u64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct TokensCfg {
    #[serde(default = "d_tokens_file")]
    pub file: String,
    #[serde(default = "d_shim_client")]
    pub shim_client: String,
    #[serde(default = "d_shim_file")]
    pub shim_file: String,
}

impl Default for TokensCfg {
    fn default() -> Self {
        Self {
            file: d_tokens_file(),
            shim_client: d_shim_client(),
            shim_file: d_shim_file(),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct RecordsCfg {
    #[serde(default = "d_records_file")]
    pub file: String,
    #[serde(default = "d_records_max")]
    pub max_records: u64,
}

impl Default for RecordsCfg {
    fn default() -> Self {
        Self {
            file: d_records_file(),
            max_records: d_records_max(),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ResultsCfg {
    #[serde(default = "d_retention")]
    pub retention_ms: u64,
    #[serde(default = "d_results_max")]
    pub max_records: u64,
}

impl Default for ResultsCfg {
    fn default() -> Self {
        Self {
            retention_ms: d_retention(),
            max_records: d_results_max(),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct LoggingCfg {
    pub file: String,
    #[serde(default = "d_log_bytes")]
    pub max_bytes: u64,
}

fn d5() -> u64 { 5 }
fn d_body() -> u64 { 32_768 }
fn d_inflight() -> u64 { 4 }
fn d_rpm() -> u64 { 60 }
fn d_conn() -> u64 { 64 }
fn d_ask_wait() -> u64 { 60_000 }
fn d_poll() -> u64 { 500 }
fn d_deadline() -> u64 { 60_000 }
fn d_task_body() -> u64 { 4_194_304 }
fn d_tokens() -> u64 { 512 }
fn d_query() -> u64 { 2000 }
fn d_tokens_file() -> String { "tokens.json".to_string() }
fn d_shim_client() -> String { "local".to_string() }
fn d_shim_file() -> String { "tokens/local.token".to_string() }
fn d_records_file() -> String { "tasks.json".to_string() }
fn d_records_max() -> u64 { 1000 }
fn d_retention() -> u64 { 300_000 }
fn d_results_max() -> u64 { 512 }
fn d_log_bytes() -> u64 { 5_242_880 }

impl GatehouseConfig {
    pub fn tokens_abs(&self, root: &Path) -> PathBuf {
        root.join(&self.tokens.file)
    }

    pub fn shim_abs(&self, root: &Path) -> PathBuf {
        root.join(&self.tokens.shim_file)
    }

    pub fn records_abs(&self, root: &Path) -> PathBuf {
        root.join(&self.records.file)
    }

    pub fn webmoat_endpoint_abs(&self, root: &Path) -> PathBuf {
        root.join(&self.forward.webmoat_endpoint)
    }

    pub fn log_abs(&self, root: &Path) -> PathBuf {
        root.join(&self.logging.file)
    }

    pub fn mcp_addr(&self) -> String {
        host_port(&self.mcp.bind, self.mcp.port)
    }
}

pub fn host_port(host: &str, port: u64) -> String {
    if host.contains(':') && !host.starts_with('[') {
        format!("[{host}]:{port}")
    } else {
        format!("{host}:{port}")
    }
}

pub fn load_config(config_path: &Path) -> Result<GatehouseConfig, FieldError> {
    let bytes = std::fs::read(config_path).map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            FieldError::new("config", format!("missing {}", config_path.display()))
        } else {
            FieldError::new("config", format!("cannot read {}: {e}", config_path.display()))
        }
    })?;
    if bytes.len() > CONFIG_CAP {
        return Err(FieldError::new(
            "config",
            format!("{} exceeds the {CONFIG_CAP} byte document cap", config_path.display()),
        ));
    }
    serde_json::from_slice(&bytes)
        .map_err(|e| FieldError::new("config", format!("invalid config: {e}")))
}

fn range(field: &str, value: u64, min: u64, max: u64) -> Result<(), FieldError> {
    if (min..=max).contains(&value) {
        Ok(())
    } else {
        Err(FieldError::new(field, format!("value {value} outside {min} to {max}")))
    }
}

fn rejects_parent_escape(field: &str, rel: &str) -> Result<(), FieldError> {
    let path = Path::new(rel);
    let bad = rel.is_empty()
        || path.is_absolute()
        || path
            .components()
            .any(|c| matches!(c, Component::ParentDir));
    if bad {
        return Err(FieldError::new(field, format!("path {rel} escapes the root")));
    }
    Ok(())
}

pub fn validate(cfg: &GatehouseConfig) -> Result<(), FieldError> {
    if cfg.v != 1 {
        return Err(FieldError::new("v", format!("unknown config version {}", cfg.v)));
    }
    if cfg.mcp.bind.trim().is_empty() {
        return Err(FieldError::new("mcp.bind", "bind must not be empty"));
    }
    range("mcp.port", cfg.mcp.port, 1024, 65_535)?;
    range("mcp.maxBodyBytes", cfg.mcp.max_body_bytes, 8192, 1_048_576)?;
    range("mcp.maxInFlightPerClient", cfg.mcp.max_in_flight_per_client, 1, 16)?;
    range(
        "mcp.requestsPerMinutePerClient",
        cfg.mcp.requests_per_minute_per_client,
        10,
        600,
    )?;
    range("mcp.maxConnections", cfg.mcp.max_connections, 1, 10_000)?;
    for id in &cfg.mcp.require_hash_clients {
        if !valid_client_id(id) {
            return Err(FieldError::new(
                "mcp.requireHashClients",
                format!("{id} is not a valid client id"),
            ));
        }
    }
    if cfg.forward.webmoat_endpoint.trim().is_empty() {
        return Err(FieldError::new(
            "forward.webmoatEndpoint",
            "forward.webmoatEndpoint is required in both modes",
        ));
    }
    range("task.askWaitMs", cfg.task.ask_wait_ms, 5000, 300_000)?;
    range("task.pollMs", cfg.task.poll_ms, 100, 5000)?;
    range("task.deadlineMs", cfg.task.deadline_ms, 5000, 300_000)?;
    range("task.bodyBytes", cfg.task.body_bytes, 1_048_576, 8_388_608)?;
    range("task.answerTokens", cfg.task.answer_tokens, 128, 1024)?;
    range("task.maxUrls", cfg.task.max_urls, 1, 10)?;
    range("task.maxQueryChars", cfg.task.max_query_chars, 1, 4000)?;
    rejects_parent_escape("tokens.file", &cfg.tokens.file)?;
    if !valid_client_id(&cfg.tokens.shim_client) {
        return Err(FieldError::new(
            "tokens.shimClient",
            format!("{} is not a valid client id", cfg.tokens.shim_client),
        ));
    }
    rejects_parent_escape("tokens.shimFile", &cfg.tokens.shim_file)?;
    rejects_parent_escape("records.file", &cfg.records.file)?;
    range("records.maxRecords", cfg.records.max_records, 100, 10_000)?;
    range("results.retentionMs", cfg.results.retention_ms, 60_000, 900_000)?;
    range("results.maxRecords", cfg.results.max_records, 32, 4096)?;
    range("logging.maxBytes", cfg.logging.max_bytes, 1_048_576, 33_554_432)?;
    Ok(())
}

pub fn valid_client_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id.bytes()
            .next()
            .map(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
            .unwrap_or(false)
        && id.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_rules_and_addrs() {
        assert!(rejects_parent_escape("tokens.file", "../x.json").is_err());
        assert!(rejects_parent_escape("tokens.file", "tokens.json").is_ok());
        assert_eq!(host_port("127.0.0.1", 8898), "127.0.0.1:8898");
        assert_eq!(host_port("::1", 8898), "[::1]:8898");
    }

    #[test]
    fn require_hash_clients_defaults_empty_and_requires_valid_ids() {
        let base = r#"{"v":1,"mcp":{"bind":"127.0.0.1","port":8898},"forward":{"webmoatEndpoint":"webmoat/endpoint.json"},"task":{},"logging":{"file":"gatehouse.log"}}"#;
        let cfg: GatehouseConfig = serde_json::from_str(base).unwrap();
        assert!(cfg.mcp.require_hash_clients.is_empty());
        assert!(validate(&cfg).is_ok());
        let bad = r#"{"v":1,"mcp":{"bind":"127.0.0.1","port":8898,"requireHashClients":["Bad Id"]},"forward":{"webmoatEndpoint":"webmoat/endpoint.json"},"task":{},"logging":{"file":"gatehouse.log"}}"#;
        let cfg: GatehouseConfig = serde_json::from_str(bad).unwrap();
        let err = validate(&cfg).unwrap_err();
        assert_eq!(err.field, "mcp.requireHashClients");
        let good = r#"{"v":1,"mcp":{"bind":"127.0.0.1","port":8898,"requireHashClients":["relay"]},"forward":{"webmoatEndpoint":"webmoat/endpoint.json"},"task":{},"logging":{"file":"gatehouse.log"}}"#;
        let cfg: GatehouseConfig = serde_json::from_str(good).unwrap();
        assert!(validate(&cfg).is_ok());
    }
}

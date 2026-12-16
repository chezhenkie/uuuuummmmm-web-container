//! webmoat strict config (spec 02 section 3): unknown fields, unknown
//! version, and missing required fields fail with the field named.
//! Cross-checks cover the container definition and the batch lifetime.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use webstack_core::{FieldError, SecretRef};

pub const CONFIG_CAP: usize = 8 * 1_048_576;
/// Upper bound on task deadline values so `received_at_ms + deadline_ms`
/// stays within i64 with room for the current epoch.
const MAX_DEADLINE_MS: u64 = 86_400_000;

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct WebmoatConfig {
    pub v: u32,
    pub spool: SpoolCfg,
    pub egress: EgressCfg,
    pub queue: QueueCfg,
    #[serde(default)]
    pub clients: BTreeMap<String, ClientCfg>,
    pub batch: BatchCfg,
    pub task: TaskCfg,
    pub model: ModelCfg,
    pub container: ContainerCfg,
    #[serde(default)]
    pub screen: ScreenCfg,
    pub logging: LoggingCfg,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct SpoolCfg {
    pub path: String,
    #[serde(default = "d_per_file")]
    pub per_file_bytes: u64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct EgressCfg {
    pub bind: String,
    pub advertise: String,
    pub allowed_sources: Vec<String>,
    #[serde(default = "d64")]
    pub max_tunnels: u64,
    #[serde(default = "d_connect_ms")]
    pub connect_timeout_ms: u64,
    #[serde(default = "d_idle_ms")]
    pub idle_timeout_ms: u64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct QueueCfg {
    #[serde(default = "d64")]
    pub max_pending: u64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ClientCfg {
    #[serde(default)]
    pub hosts: Vec<String>,
    #[serde(default = "d16")]
    pub pending_max: u64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct BatchCfg {
    #[serde(default = "d8")]
    pub max_tasks: u64,
    #[serde(default = "d_batch_ms")]
    pub max_ms: u64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct TaskCfg {
    #[serde(default = "d_deadline")]
    pub default_deadline_ms: u64,
    #[serde(default = "d_min_deadline")]
    pub min_deadline_ms: u64,
    #[serde(default = "d_max_deadline")]
    pub max_deadline_ms: u64,
    #[serde(default = "d5")]
    pub max_urls: u64,
    #[serde(default = "d_query")]
    pub max_query_chars: u64,
    #[serde(default = "d_body")]
    pub default_body_bytes: u64,
    #[serde(default = "d_min_body")]
    pub min_body_bytes: u64,
    #[serde(default = "d_max_body")]
    pub max_body_bytes: u64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ModelCfg {
    pub endpoint: String,
    pub name: String,
    pub key: Value,
    #[serde(default = "d_model_ms")]
    pub timeout_ms: u64,
    #[serde(default = "d_tokens")]
    pub max_output_tokens: u64,
    #[serde(default = "d_input_chars")]
    pub max_input_chars: u64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ContainerCfg {
    pub definition: String,
    // Required, no serde default: the operator's container memory
    // limit in MiB. The installer template ships a value to edit;
    // the code never supplies one.
    #[serde(rename = "memoryMiB")]
    pub memory_mib: u64,
}

/// Screen defence tier selection (spec 06, defence tiers). The
/// section is optional in existing configs and defaults to the
/// standard profile, so a pre-tier config loads unchanged. Values
/// are the canonical lowercase profile names the screen crate parses.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ScreenCfg {
    #[serde(default = "d_profile")]
    pub profile: String,
}

impl Default for ScreenCfg {
    fn default() -> Self {
        Self { profile: d_profile() }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct LoggingCfg {
    pub file: String,
    #[serde(default = "d_log_bytes")]
    pub max_bytes: u64,
}

fn d5() -> u64 { 5 }
fn d8() -> u64 { 8 }
fn d16() -> u64 { 16 }
fn d64() -> u64 { 64 }
fn d_per_file() -> u64 { 16_777_216 }
fn d_connect_ms() -> u64 { 10_000 }
fn d_idle_ms() -> u64 { 60_000 }
fn d_batch_ms() -> u64 { 600_000 }
fn d_deadline() -> u64 { 60_000 }
fn d_min_deadline() -> u64 { 5_000 }
fn d_max_deadline() -> u64 { 300_000 }
fn d_query() -> u64 { 2000 }
fn d_body() -> u64 { 4_194_304 }
fn d_min_body() -> u64 { 1_048_576 }
fn d_max_body() -> u64 { 8_388_608 }
fn d_model_ms() -> u64 { 30_000 }
fn d_tokens() -> u64 { 700 }
fn d_input_chars() -> u64 { 24_000 }
fn d_log_bytes() -> u64 { 5_242_880 }
fn d_profile() -> String { "standard".to_string() }

impl WebmoatConfig {
    pub fn spool_abs(&self, root: &Path) -> PathBuf {
        root.join(&self.spool.path)
    }

    pub fn definition_abs(&self, root: &Path) -> PathBuf {
        root.join(&self.container.definition)
    }

    pub fn log_abs(&self, root: &Path) -> PathBuf {
        root.join(&self.logging.file)
    }
}

pub fn load_config(config_path: &Path) -> Result<WebmoatConfig, FieldError> {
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

/// `spool.perFileBytes` must hold the largest configured body
/// (`task.maxBodyBytes`) plus the result JSON body allowance.
fn per_file_holds_largest_body(per_file_bytes: u64, max_body_bytes: u64) -> bool {
    per_file_bytes >= max_body_bytes + 4096
}

pub fn validate(cfg: &WebmoatConfig) -> Result<(), FieldError> {
    if cfg.v != 1 {
        return Err(FieldError::new("v", format!("unknown config version {}", cfg.v)));
    }
    range("spool.perFileBytes", cfg.spool.per_file_bytes, 1_048_576, 67_108_864)?;
    if cfg.spool.path.trim().is_empty() {
        return Err(FieldError::new("spool.path", "path must not be empty"));
    }
    // egress.bind is host:port.
    let bind_ok = match cfg.egress.bind.rsplit_once(':') {
        Some((host, port)) => {
            !host.trim().is_empty()
                && port.parse::<u16>().map(|p| p > 0).unwrap_or(false)
        }
        None => false,
    };
    if !bind_ok {
        return Err(FieldError::new("egress.bind", "bind must be host:port"));
    }
    let adv = cfg.egress.advertise.strip_prefix("http://").ok_or_else(|| {
        FieldError::new("egress.advertise", "advertise must be http://host:port")
    })?;
    if adv.is_empty() || adv.contains('/') || adv.contains('@') || adv.contains('?') {
        return Err(FieldError::new(
            "egress.advertise",
            "advertise must be http://host:port with no path or credentials",
        ));
    }
    if !(1..=8).contains(&cfg.egress.allowed_sources.len()) {
        return Err(FieldError::new(
            "egress.allowedSources",
            "allowedSources must hold 1 to 8 CIDRs",
        ));
    }
    for cidr in &cfg.egress.allowed_sources {
        if !valid_cidr(cidr) {
            return Err(FieldError::new(
                "egress.allowedSources",
                format!("{cidr} is not a CIDR"),
            ));
        }
    }
    range("queue.maxPending", cfg.queue.max_pending, 1, 256)?;
    for (client, entry) in &cfg.clients {
        if !valid_client_id(client) {
            return Err(FieldError::new(
                "clients",
                format!("client id {client} is not a valid client id"),
            ));
        }
        if !(1..=64).contains(&entry.hosts.len()) {
            return Err(FieldError::new(
                "clients",
                format!("client {client} must hold 1 to 64 host entries"),
            ));
        }
        for host in &entry.hosts {
            if !valid_host_entry(host) {
                return Err(FieldError::new(
                    "clients",
                    format!("client {client} host entry {host} is not a bare lowercase host"),
                ));
            }
        }
        range("clients.pendingMax", entry.pending_max, 1, 64)?;
    }
    range("batch.maxTasks", cfg.batch.max_tasks, 1, 32)?;
    range("batch.maxMs", cfg.batch.max_ms, 60_000, 600_000)?;
    range("task.maxUrls", cfg.task.max_urls, 1, 10)?;
    range("task.maxQueryChars", cfg.task.max_query_chars, 1, 10_000)?;
    range("task.minDeadlineMs", cfg.task.min_deadline_ms, 1, MAX_DEADLINE_MS)?;
    range(
        "task.defaultDeadlineMs",
        cfg.task.default_deadline_ms,
        1,
        MAX_DEADLINE_MS,
    )?;
    range("task.maxDeadlineMs", cfg.task.max_deadline_ms, 1, MAX_DEADLINE_MS)?;
    if !(cfg.task.min_deadline_ms <= cfg.task.default_deadline_ms
        && cfg.task.default_deadline_ms <= cfg.task.max_deadline_ms)
    {
        return Err(FieldError::new(
            "task.defaultDeadlineMs",
            "deadline default must sit within min and max",
        ));
    }
    if !(cfg.task.min_body_bytes <= cfg.task.default_body_bytes
        && cfg.task.default_body_bytes <= cfg.task.max_body_bytes)
    {
        return Err(FieldError::new(
            "task.defaultBodyBytes",
            "body default must sit within min and max",
        ));
    }
    if cfg.task.max_body_bytes > 16_777_216 {
        return Err(FieldError::new("task.maxBodyBytes", "value above 16777216"));
    }
    if !per_file_holds_largest_body(cfg.spool.per_file_bytes, cfg.task.max_body_bytes) {
        return Err(FieldError::new(
            "spool.perFileBytes",
            "perFileBytes must hold the largest configured body plus the result JSON body",
        ));
    }
    let endpoint_ok = cfg
        .model
        .endpoint
        .strip_prefix("https://")
        .map(|rest| {
            let host = rest.split('/').next().unwrap_or("");
            !host.is_empty() && !host.contains('@') && !host.contains(' ')
        })
        .unwrap_or(false);
    if !endpoint_ok {
        return Err(FieldError::new(
            "model.endpoint",
            "endpoint must be an absolute https URL",
        ));
    }
    if cfg.model.name.trim().is_empty() || cfg.model.name.len() > 128 {
        return Err(FieldError::new("model.name", "name must be 1 to 128 characters"));
    }
    range("model.timeoutMs", cfg.model.timeout_ms, 1, 300_000)?;
    range("model.maxOutputTokens", cfg.model.max_output_tokens, 1, 32_768)?;
    range("model.maxInputChars", cfg.model.max_input_chars, 4096, 65_536)?;
    // Secret reference shape only here; resolution treats a missing
    // value as an absent key, never an error.
    SecretRef::parse(&cfg.model.key, "model.key")?;
    if cfg.container.definition.trim().is_empty() {
        return Err(FieldError::new("container.definition", "path must not be empty"));
    }
    range("container.memoryMiB", cfg.container.memory_mib, 512, 16_384)?;
    if !matches!(cfg.screen.profile.as_str(), "cheap" | "standard" | "max") {
        return Err(FieldError::new(
            "screen.profile",
            format!(
                "unknown screen profile {}: want cheap, standard or max",
                cfg.screen.profile
            ),
        ));
    }
    if cfg.logging.file.trim().is_empty() {
        return Err(FieldError::new("logging.file", "path must not be empty"));
    }
    range("logging.maxBytes", cfg.logging.max_bytes, 1_048_576, 33_554_432)?;
    Ok(())
}

/// Definition cross-checks plus the batch lifetime bound.
pub fn cross_check(cfg: &WebmoatConfig, root: &Path) -> Result<(), FieldError> {
    webstack_definition::validate_container_definition(
        &cfg.definition_abs(root),
        &cfg.spool_abs(root),
        &cfg.egress.advertise,
        cfg.container.memory_mib,
    )?;
    if cfg.batch.max_ms.saturating_add(60_000) > 900_000 {
        return Err(FieldError::new(
            "batch.maxMs",
            "batch.maxMs plus 60000 must stay within the container maxLifetimeMs 900000",
        ));
    }
    Ok(())
}

/// Resolve the model key for presence. Shape errors name model.key; a
/// missing file or unset variable resolves to a missing key.
pub fn resolve_key(
    cfg: &WebmoatConfig,
    config_dir: &Path,
) -> Result<Option<String>, FieldError> {
    let reference = SecretRef::parse(&cfg.model.key, "model.key")?;
    reference.resolve(config_dir, "model.key")
}

pub fn valid_client_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id.bytes().next().map(|b| b.is_ascii_lowercase() || b.is_ascii_digit()).unwrap_or(false)
        && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

pub fn valid_host_entry(entry: &str) -> bool {
    if entry != entry.to_ascii_lowercase() {
        return false;
    }
    let bare = entry.strip_prefix("*.").unwrap_or(entry);
    // Exact entry or *.suffix for subdomains only; bare lowercase
    // punycode host, no scheme, path, port, or userinfo by charset.
    bare.contains('.')
        && bare.len() <= 253
        && bare.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.')
        && bare.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
        })
}

fn valid_cidr(cidr: &str) -> bool {
    let Some((addr, prefix)) = cidr.rsplit_once('/') else {
        return false;
    };
    let Ok(ip) = addr.parse::<std::net::IpAddr>() else {
        return false;
    };
    let Ok(bits) = prefix.parse::<u32>() else {
        return false;
    };
    match ip {
        std::net::IpAddr::V4(_) => bits <= 32,
        std::net::IpAddr::V6(_) => bits <= 128,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn client_and_host_rules() {
        assert!(valid_client_id("proj-a"));
        assert!(valid_client_id("local"));
        assert!(!valid_client_id("Proj-A"));
        assert!(!valid_client_id("-bad"));
        assert!(valid_host_entry("example.com"));
        assert!(valid_host_entry("*.example.org"));
        assert!(!valid_host_entry("Example.com"));
        assert!(!valid_host_entry("https://example.com"));
        assert!(!valid_host_entry("example.com:8080"));
        assert!(!valid_host_entry("user@example.com"));
        assert!(!valid_host_entry("*.com"));
        assert!(valid_cidr("192.168.127.0/24"));
        assert!(valid_cidr("127.0.0.1/32"));
        assert!(!valid_cidr("192.168.1.1/33"));
        assert!(!valid_cidr("example.com/24"));
    }

    #[test]
    fn screen_profile_defaults_and_validates() {
        // Missing section (pre-tier config shape) defaults to standard.
        let mut text = crate::template_config();
        let mut value: serde_json::Value = serde_json::from_str(&text).unwrap();
        value.as_object_mut().unwrap().remove("screen");
        text = value.to_string();
        let cfg: WebmoatConfig = serde_json::from_str(&text).unwrap();
        assert_eq!(cfg.screen.profile, "standard");
        assert!(validate(&cfg).is_ok(), "template without screen must validate");
        // Every canonical value validates; anything else names the field.
        for good in ["cheap", "standard", "max"] {
            let mut cfg = cfg.clone();
            cfg.screen.profile = good.to_string();
            assert!(validate(&cfg).is_ok(), "{good} must validate");
        }
        let mut bad = cfg.clone();
        bad.screen.profile = "luxe".to_string();
        let err = validate(&bad).unwrap_err();
        assert_eq!(err.field, "screen.profile");
        // Unknown keys inside the section are rejected like everywhere.
        assert!(serde_json::from_str::<ScreenCfg>(r#"{"profile":"cheap","bogus":1}"#).is_err());
        assert_eq!(
            serde_json::from_str::<ScreenCfg>(r#"{}"#).unwrap().profile,
            "standard"
        );
    }

    #[test]
    fn per_file_must_hold_largest_body() {
        assert!(per_file_holds_largest_body(16_777_216, 8_388_608));
        assert!(per_file_holds_largest_body(8_392_704, 8_388_608));
        assert!(!per_file_holds_largest_body(8_388_608, 8_388_608));
        assert!(!per_file_holds_largest_body(1_048_576, 8_388_608));
    }

    #[test]
    fn deadline_values_are_range_bounded() {
        let cfg: WebmoatConfig =
            serde_json::from_str(&crate::template_config()).unwrap();
        assert!(validate(&cfg).is_ok(), "template must validate");

        let mut huge_max = cfg.clone();
        huge_max.task.max_deadline_ms = u64::MAX;
        let err = validate(&huge_max).unwrap_err();
        assert_eq!(err.field, "task.maxDeadlineMs");

        let mut huge_default = cfg.clone();
        huge_default.task.default_deadline_ms = i64::MAX as u64 + 1;
        let err = validate(&huge_default).unwrap_err();
        assert_eq!(err.field, "task.defaultDeadlineMs");

        let mut zero_min = cfg.clone();
        zero_min.task.min_deadline_ms = 0;
        zero_min.task.default_deadline_ms = 0;
        let err = validate(&zero_min).unwrap_err();
        assert_eq!(err.field, "task.minDeadlineMs");

        let mut overflow_max = cfg;
        overflow_max.task.max_deadline_ms = MAX_DEADLINE_MS + 1;
        let err = validate(&overflow_max).unwrap_err();
        assert_eq!(err.field, "task.maxDeadlineMs");
    }
}

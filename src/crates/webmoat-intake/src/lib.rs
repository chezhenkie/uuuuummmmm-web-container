//! Task intake per spec 02 section 5: envelope validation, URL
//! normalization and host rejection at webmoat, budget and deadline
//! clamps, and the canonical envelope used for idempotency. Admission
//! order is parse and size, resolve the client, normalize URLs, then
//! check every host against the client's list. Quotas and idempotent
//! replay live in the queue crate against this normalized shape.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use url::Url;

/// Intake limits taken from webmoat config at submit time.
#[derive(Debug, Clone)]
pub struct IntakeConfig {
    pub max_urls: usize,
    pub max_query_chars: usize,
    pub default_deadline_ms: u64,
    pub min_deadline_ms: u64,
    pub max_deadline_ms: u64,
    pub default_body_bytes: u64,
    pub min_body_bytes: u64,
    pub max_body_bytes: u64,
    /// Client id to host entries (exact or `*.suffix` subdomains only).
    pub clients: BTreeMap<String, Vec<String>>,
}

/// The normalized, clamped envelope. Its serialization is the canonical
/// body for idempotency: a repeated task id with an equal canonical
/// body replays, a different one conflicts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskSpec {
    pub v: u32,
    pub task_id: String,
    pub client: String,
    pub query: String,
    pub urls: Vec<String>,
    pub engine: String,
    pub budget: Budget,
    pub deadline_ms: u64,
    pub schema: String,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Budget {
    pub body_bytes: u64,
    pub answer_tokens: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum AdmissionError {
    Invalid { field: String, message: String },
    UnknownClient { client: String },
    HostDenied { denied_hosts: Vec<String> },
}

impl AdmissionError {
    fn invalid(field: &str, message: &str) -> Self {
        AdmissionError::Invalid {
            field: field.to_string(),
            message: message.to_string(),
        }
    }
}

const ENVELOPE_FIELDS: [&str; 10] = [
    "v", "taskId", "client", "query", "urls", "engine", "budget", "deadlineMs", "schema",
    "createdAt",
];

/// Validate and normalize one envelope value. Pure: no clock, no queue.
pub fn validate_envelope(value: &Value, cfg: &IntakeConfig) -> Result<TaskSpec, AdmissionError> {
    let obj = value
        .as_object()
        .ok_or_else(|| AdmissionError::invalid("envelope", "envelope must be a JSON object"))?;
    for key in obj.keys() {
        if !ENVELOPE_FIELDS.contains(&key.as_str()) {
            return Err(AdmissionError::invalid(key, "unknown envelope field"));
        }
    }
    // Stage 1: parse and size checks, in field order.
    if obj.get("v").and_then(Value::as_u64) != Some(1) {
        return Err(AdmissionError::invalid("v", "v must be 1"));
    }
    let task_id = required_str(obj, "taskId")?;
    if !valid_task_id(&task_id) {
        return Err(AdmissionError::invalid(
            "taskId",
            "taskId must match ^[A-Za-z0-9_-]{8,64}$",
        ));
    }
    let client = required_str(obj, "client")?;
    let query = required_str(obj, "query")?;
    if query.is_empty()
        || query.chars().count() > cfg.max_query_chars
        || query.contains('\0')
    {
        return Err(AdmissionError::invalid(
            "query",
            "query must be 1 to maxQueryChars characters with no NUL",
        ));
    }
    let raw_urls = obj
        .get("urls")
        .and_then(Value::as_array)
        .ok_or_else(|| AdmissionError::invalid("urls", "urls must be an array"))?;
    if raw_urls.is_empty() || raw_urls.len() > cfg.max_urls {
        return Err(AdmissionError::invalid(
            "urls",
            "urls must hold between 1 and maxUrls entries",
        ));
    }
    let mut url_strings: Vec<String> = Vec::with_capacity(raw_urls.len());
    for entry in raw_urls {
        let raw = entry
            .as_str()
            .ok_or_else(|| AdmissionError::invalid("urls", "each url must be a string"))?;
        if raw.is_empty() || raw.chars().count() > 2048 {
            return Err(AdmissionError::invalid(
                "urls",
                "each url must be 1 to 2048 characters",
            ));
        }
        url_strings.push(raw.to_string());
    }
    let engine = match obj.get("engine") {
        None => "chromium".to_string(),
        Some(Value::String(s)) if s == "chromium" || s == "firefox" => s.clone(),
        Some(_) => {
            return Err(AdmissionError::invalid(
                "engine",
                "engine must be chromium or firefox",
            ))
        }
    };
    let (body_bytes, answer_tokens) = budget_fields(obj, cfg)?;
    let deadline_ms = match obj.get("deadlineMs") {
        None => cfg.default_deadline_ms,
        Some(v) => {
            let n = v.as_u64().ok_or_else(|| {
                AdmissionError::invalid("deadlineMs", "deadlineMs must be a number")
            })?;
            n.clamp(cfg.min_deadline_ms, cfg.max_deadline_ms)
        }
    };
    if obj.get("schema").and_then(Value::as_str) != Some("record-v1") {
        return Err(AdmissionError::invalid(
            "schema",
            "schema must be record-v1",
        ));
    }
    let created_at = required_str(obj, "createdAt")?;
    if !valid_iso_utc(&created_at) {
        return Err(AdmissionError::invalid(
            "createdAt",
            "createdAt must be ISO UTC",
        ));
    }

    // Stage 2: resolve the client.
    let Some(hosts) = cfg.clients.get(&client) else {
        return Err(AdmissionError::UnknownClient { client });
    };

    // Stage 3: normalize each URL.
    let mut urls: Vec<String> = Vec::with_capacity(url_strings.len());
    let mut hosts_seen: Vec<String> = Vec::new();
    for raw in &url_strings {
        let normalized = normalize_url(raw)?;
        if let Some(host) = url_host(&normalized) {
            hosts_seen.push(host);
        }
        urls.push(normalized);
    }

    // Stage 4: every host against the client's list.
    let mut denied: Vec<String> = Vec::new();
    for host in &hosts_seen {
        if !host_matches(host, hosts) && !denied.contains(host) {
            denied.push(host.clone());
        }
    }
    if !denied.is_empty() {
        return Err(AdmissionError::HostDenied { denied_hosts: denied });
    }

    Ok(TaskSpec {
        v: 1,
        task_id,
        client,
        query,
        urls,
        engine,
        budget: Budget {
            body_bytes,
            answer_tokens,
        },
        deadline_ms,
        schema: "record-v1".to_string(),
        created_at,
    })
}

fn budget_fields(
    obj: &serde_json::Map<String, Value>,
    cfg: &IntakeConfig,
) -> Result<(u64, u64), AdmissionError> {
    let Some(raw) = obj.get("budget") else {
        return Ok((cfg.default_body_bytes, 512));
    };
    let budget = raw
        .as_object()
        .ok_or_else(|| AdmissionError::invalid("budget", "budget must be an object"))?;
    for key in budget.keys() {
        if key != "bodyBytes" && key != "answerTokens" {
            return Err(AdmissionError::invalid(key, "unknown budget field"));
        }
    }
    let body_bytes = match budget.get("bodyBytes") {
        None => cfg.default_body_bytes,
        Some(v) => {
            let n = v.as_u64().ok_or_else(|| {
                AdmissionError::invalid("budget.bodyBytes", "bodyBytes must be a number")
            })?;
            n.clamp(cfg.min_body_bytes, cfg.max_body_bytes)
        }
    };
    let answer_tokens = match budget.get("answerTokens") {
        None => 512,
        Some(v) => {
            let n = v.as_u64().ok_or_else(|| {
                AdmissionError::invalid("budget.answerTokens", "answerTokens must be a number")
            })?;
            n.clamp(128, 1024)
        }
    };
    Ok((body_bytes, answer_tokens))
}

fn required_str(
    obj: &serde_json::Map<String, Value>,
    field: &str,
) -> Result<String, AdmissionError> {
    obj.get(field)
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| AdmissionError::invalid(field, "field is required and must be a string"))
}

/// Lowercase scheme and host, strip a default port and the fragment,
/// convert an IDN host to punycode, reject userinfo and non-http(s).
pub fn normalize_url(raw: &str) -> Result<String, AdmissionError> {
    let mut parsed = Url::parse(raw)
        .map_err(|_| AdmissionError::invalid("urls", "url does not parse"))?;
    match parsed.scheme() {
        "http" | "https" => {}
        _ => return Err(AdmissionError::invalid("urls", "url scheme must be http or https")),
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(AdmissionError::invalid("urls", "url must not carry userinfo"));
    }
    if parsed.host_str().is_none() {
        return Err(AdmissionError::invalid("urls", "url host is missing"));
    }
    parsed.set_fragment(None);
    Ok(parsed.to_string())
}

/// Host of a normalized URL (punycode, lowercase), if any.
pub fn url_host(url: &str) -> Option<String> {
    Url::parse(url).ok()?.host_str().map(normalize_host)
}

/// Lowercase and strip one trailing dot. Input hosts from the url
/// crate are already punycode; config entries are validated bare
/// lowercase punycode, so no IDN conversion happens here.
pub fn normalize_host(host: &str) -> String {
    let lower = host.trim().to_ascii_lowercase();
    lower.strip_suffix('.').unwrap_or(&lower).to_string()
}

/// Exact entry, or `*.suffix` for subdomains only, never the apex.
pub fn host_matches(host: &str, entries: &[String]) -> bool {
    let host = normalize_host(host);
    entries.iter().any(|entry| match entry.strip_prefix("*.") {
        Some(suffix) => {
            let suffix = normalize_host(suffix);
            host.len() > suffix.len() + 1 && host.ends_with(&format!(".{suffix}"))
        }
        None => host == normalize_host(entry),
    })
}

pub fn valid_task_id(id: &str) -> bool {
    (8..=64).contains(&id.len())
        && id.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// Strict ISO UTC shape: `YYYY-MM-DDTHH:MM:SS(.fff)?Z` with valid
/// calendar and clock ranges and no trailing characters.
pub fn valid_iso_utc(text: &str) -> bool {
    let bytes = text.as_bytes();
    let fractional = match bytes.len() {
        20 => false,
        24 if bytes[19] == b'.' => true,
        _ => return false,
    };
    if bytes[4] != b'-'
        || bytes[7] != b'-'
        || bytes[10] != b'T'
        || bytes[13] != b':'
        || bytes[16] != b':'
        || bytes[bytes.len() - 1] != b'Z'
    {
        return false;
    }
    let digit = |i: usize| bytes.get(i).is_some_and(|b| b.is_ascii_digit());
    let positions = [
        0, 1, 2, 3, 5, 6, 8, 9, 11, 12, 14, 15, 17, 18,
    ];
    if !positions.iter().all(|&i| digit(i)) {
        return false;
    }
    if fractional && !(digit(20) && digit(21) && digit(22)) {
        return false;
    }
    let num = |start: usize| -> u32 {
        (bytes[start] - b'0') as u32 * 10 + (bytes[start + 1] - b'0') as u32
    };
    let year = (bytes[0] - b'0') as u32 * 1000
        + (bytes[1] - b'0') as u32 * 100
        + (bytes[2] - b'0') as u32 * 10
        + (bytes[3] - b'0') as u32;
    let month = num(5);
    let day = num(8);
    let hour = num(11);
    let minute = num(14);
    let second = num(17);
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let days_in_month = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    (1..=days_in_month).contains(&day)
        && hour <= 23
        && minute <= 59
        && second <= 59
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn cfg() -> IntakeConfig {
        IntakeConfig {
            max_urls: 5,
            max_query_chars: 2000,
            default_deadline_ms: 60_000,
            min_deadline_ms: 5_000,
            max_deadline_ms: 300_000,
            default_body_bytes: 4_194_304,
            min_body_bytes: 1_048_576,
            max_body_bytes: 8_388_608,
            clients: BTreeMap::from([(
                "proj-a".to_string(),
                vec!["example.com".to_string(), "*.example.org".to_string()],
            )]),
        }
    }

    fn envelope() -> Value {
        json!({
            "v": 1, "taskId": "task-1234", "client": "proj-a",
            "query": "when?", "urls": ["HTTPS://EXAMPLE.com:443/page#frag"],
            "engine": "chromium",
            "budget": {"bodyBytes": 99999999, "answerTokens": 1},
            "deadlineMs": 10, "schema": "record-v1",
            "createdAt": "2026-01-01T10:00:00.000Z"
        })
    }

    #[test]
    fn normalize_clamp_and_defaults() {
        let spec = validate_envelope(&envelope(), &cfg()).unwrap();
        assert_eq!(spec.urls, ["https://example.com/page"]);
        assert_eq!(spec.budget.body_bytes, 8_388_608);
        assert_eq!(spec.budget.answer_tokens, 128);
        assert_eq!(spec.deadline_ms, 5_000);
        let mut minimal = envelope();
        minimal.as_object_mut().unwrap().remove("engine");
        minimal.as_object_mut().unwrap().remove("budget");
        minimal.as_object_mut().unwrap().remove("deadlineMs");
        let spec = validate_envelope(&minimal, &cfg()).unwrap();
        assert_eq!(spec.engine, "chromium");
        assert_eq!(spec.budget.body_bytes, 4_194_304);
        assert_eq!(spec.deadline_ms, 60_000);
    }

    #[test]
    fn host_rules() {
        assert!(host_matches("example.com", &["example.com".to_string()]));
        assert!(host_matches("deep.sub.example.org", &["*.example.org".to_string()]));
        assert!(!host_matches("example.org", &["*.example.org".to_string()]));
        assert!(!host_matches("example.com.evil.test", &["example.com".to_string()]));
        let mut denied = envelope();
        denied["urls"] = json!(["https://other.test/page"]);
        assert_eq!(
            validate_envelope(&denied, &cfg()),
            Err(AdmissionError::HostDenied {
                denied_hosts: vec!["other.test".to_string()]
            })
        );
    }

    #[test]
    fn refusals() {
        let mut unknown = envelope();
        unknown["client"] = json!("nobody");
        assert!(matches!(
            validate_envelope(&unknown, &cfg()),
            Err(AdmissionError::UnknownClient { .. })
        ));
        let mut userinfo = envelope();
        userinfo["urls"] = json!(["https://user@example.com/"]);
        assert!(matches!(
            validate_envelope(&userinfo, &cfg()),
            Err(AdmissionError::Invalid { .. })
        ));
        let mut extra = envelope();
        extra["surprise"] = json!(1);
        assert!(matches!(
            validate_envelope(&extra, &cfg()),
            Err(AdmissionError::Invalid { ref field, .. }) if field == "surprise"
        ));
        let mut bad_schema = envelope();
        bad_schema["schema"] = json!("record-v2");
        assert!(validate_envelope(&bad_schema, &cfg()).is_err());
    }

    #[test]
    fn idn_becomes_punycode() {
        assert_eq!(
            normalize_url("https://münchen.de/page").unwrap(),
            "https://xn--mnchen-3ya.de/page"
        );
    }

    #[test]
    fn iso_utc_validation_is_strict() {
        assert!(valid_iso_utc("2026-01-01T10:00:00Z"));
        assert!(valid_iso_utc("2026-01-01T10:00:00.000Z"));
        assert!(valid_iso_utc("2024-02-29T23:59:59.999Z"));
        for bad in [
            "2026-01-01T10:00:00junkZ",
            "2026-01-01T10:00:00.0000Z",
            "2026-01-01T10:00:00.00Z",
            "2026-01-01T10:00:00.00xZ",
            "2026-01-01T10:00:00Zx",
            "2026-01-01T10:00:00+00:00",
            "2026-13-01T10:00:00.000Z",
            "2026-00-01T10:00:00.000Z",
            "2026-01-00T10:00:00.000Z",
            "2026-01-32T10:00:00.000Z",
            "2026-02-29T10:00:00.000Z",
            "2026-04-31T10:00:00.000Z",
            "2026-01-01T24:00:00.000Z",
            "2026-01-01T10:60:00.000Z",
            "2026-01-01T10:00:60.000Z",
            "2026-01-01 10:00:00Z",
            "2026-1-01T10:00:00Z",
            "2026-01-01T10:00:00",
            "",
        ] {
            assert!(!valid_iso_utc(bad), "accepted {bad:?}");
        }
        let mut bad_env = envelope();
        bad_env["createdAt"] = json!("2026-01-01T10:00:00junkZ");
        assert!(matches!(
            validate_envelope(&bad_env, &cfg()),
            Err(AdmissionError::Invalid { ref field, .. }) if field == "createdAt"
        ));
    }
}

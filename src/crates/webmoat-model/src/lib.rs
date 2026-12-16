//! Model adapter per spec 02 section 10: one OpenAI-compatible chat
//! completions client over reqwest with rustls, no provider SDK.
//! Request build, timeout, response cap, and JSON parse to answer and
//! quotes live here, one attempt per call; the one-retry policy,
//! temperature 0, quotation verification, and record caps stay in the
//! runner record code. The key travels only in the Authorization
//! header, never in a log field this crate writes (it writes none).

use serde_json::{json, Value};
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct ModelSettings {
    pub endpoint: String,
    pub name: String,
    pub timeout_ms: u64,
    pub max_output_tokens: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ModelErrorKind {
    Timeout,
    HttpStatus(u16),
    Transport,
    BadOutput,
}

#[derive(Debug, Clone)]
pub struct ModelError {
    pub kind: ModelErrorKind,
    pub message: String,
}

impl ModelError {
    pub fn is_retryable(&self) -> bool {
        match self.kind {
            ModelErrorKind::Timeout | ModelErrorKind::BadOutput => true,
            ModelErrorKind::HttpStatus(s) => s == 429 || s >= 500,
            ModelErrorKind::Transport => false,
        }
    }

    /// HTTP status of a provider error, when the provider answered.
    pub fn status(&self) -> Option<u16> {
        match self.kind {
            ModelErrorKind::HttpStatus(status) => Some(status),
            _ => None,
        }
    }

    /// Short diagnostic code for logs; never carries key or body text.
    pub fn short_code(&self) -> String {
        match self.kind {
            ModelErrorKind::Timeout => "timeout".to_string(),
            ModelErrorKind::HttpStatus(status) => format!("http_{status}"),
            ModelErrorKind::Transport => "transport".to_string(),
            ModelErrorKind::BadOutput => "bad_output".to_string(),
        }
    }

    /// Record reason code for this error class.
    pub fn reason_code(&self) -> &'static str {
        match self.kind {
            ModelErrorKind::BadOutput => "model_output",
            _ => "model_http",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RawQuote {
    pub source: u64,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModelReply {
    pub answer: String,
    pub quotes: Vec<RawQuote>,
}

/// Response body cap. Answers are clamped to 1200 characters by the
/// caller; this bounds one call's memory well above any valid reply.
const RESPONSE_CAP: usize = 256 * 1024;

/// Reusable model client: one reqwest connection pool shared across
/// every model call and retry in a runner. Per-request timeout comes
/// from `ModelSettings.timeout_ms` on each attempt.
pub struct ModelClient {
    inner: Result<reqwest::Client, String>,
}

impl ModelClient {
    pub fn new() -> ModelClient {
        let inner = reqwest::Client::builder()
            .build()
            .map_err(|e| e.to_string());
        ModelClient { inner }
    }

    /// One chat completions attempt. `max_tokens` is the caller-computed
    /// smaller of the task budget and the configured provider cap.
    /// Non-2xx status is classified before reading any response body.
    pub async fn complete(
        &self,
        settings: &ModelSettings,
        key: &str,
        system: &str,
        user: &str,
        max_tokens: u64,
    ) -> Result<ModelReply, ModelError> {
        let client = match &self.inner {
            Ok(client) => client,
            Err(e) => {
                return Err(ModelError {
                    kind: ModelErrorKind::Transport,
                    message: format!("client build failed: {e}"),
                })
            }
        };
        let body = json!({
            "model": settings.name,
            "temperature": 0,
            "max_tokens": max_tokens,
            "messages": [
                {"role": "system", "content": system},
                {"role": "user", "content": user},
            ],
        });
        let response = client
            .post(&settings.endpoint)
            .timeout(Duration::from_millis(settings.timeout_ms.max(1)))
            .bearer_auth(key)
            .json(&body)
            .send()
            .await
            .map_err(|e| ModelError {
                kind: if e.is_timeout() {
                    ModelErrorKind::Timeout
                } else {
                    ModelErrorKind::Transport
                },
                message: format!("model request failed: {e}"),
            })?;
        let status = response.status().as_u16();
        if !(200..300).contains(&status) {
            return Err(ModelError {
                kind: ModelErrorKind::HttpStatus(status),
                message: format!("model endpoint answered status {status}"),
            });
        }
        if let Some(len) = response.content_length() {
            if len > RESPONSE_CAP as u64 {
                return Err(ModelError {
                    kind: ModelErrorKind::BadOutput,
                    message: "model response over the size cap".to_string(),
                });
            }
        }
        let mut bytes: Vec<u8> = Vec::new();
        let mut response = response;
        loop {
            match response.chunk().await {
                Ok(Some(chunk)) => {
                    if bytes.len() + chunk.len() > RESPONSE_CAP {
                        return Err(ModelError {
                            kind: ModelErrorKind::BadOutput,
                            message: "model response over the size cap".to_string(),
                        });
                    }
                    bytes.extend_from_slice(&chunk);
                }
                Ok(None) => break,
                Err(e) => {
                    return Err(ModelError {
                        kind: if e.is_timeout() {
                            ModelErrorKind::Timeout
                        } else {
                            ModelErrorKind::Transport
                        },
                        message: format!("model response read failed: {e}"),
                    })
                }
            }
        }
        parse_reply(&bytes)
    }
}

impl Default for ModelClient {
    fn default() -> ModelClient {
        ModelClient::new()
    }
}

/// Convenience wrapper over one shared process-wide client. Callers
/// that own a runner keep their own `ModelClient` across attempts.
pub async fn complete(
    settings: &ModelSettings,
    key: &str,
    system: &str,
    user: &str,
    max_tokens: u64,
) -> Result<ModelReply, ModelError> {
    static SHARED: std::sync::OnceLock<ModelClient> = std::sync::OnceLock::new();
    SHARED
        .get_or_init(ModelClient::new)
        .complete(settings, key, system, user, max_tokens)
        .await
}

/// Parse `{choices:[{message:{content}}]}` down to the expected
/// `{"answer","quotes"}` object. Code fences around the JSON are
/// tolerated; anything else malformed is a bad-output error.
pub fn parse_reply(bytes: &[u8]) -> Result<ModelReply, ModelError> {
    let bad = |message: &str| ModelError {
        kind: ModelErrorKind::BadOutput,
        message: message.to_string(),
    };
    let top: Value =
        serde_json::from_slice(bytes).map_err(|e| bad(&format!("model body is not JSON: {e}")))?;
    let content = top
        .get("choices")
        .and_then(Value::as_array)
        .and_then(|a| a.first())
        .and_then(|c| c.get("message"))
        .and_then(|m| m.get("content"))
        .ok_or_else(|| bad("model body has no choices[0].message.content"))?;
    let text = match content {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    };
    let stripped = strip_fences(text.trim());
    let parsed: Value =
        serde_json::from_str(stripped).map_err(|e| bad(&format!("model content is not JSON: {e}")))?;
    let answer = parsed
        .get("answer")
        .and_then(Value::as_str)
        .ok_or_else(|| bad("model content has no answer string"))?
        .to_string();
    if answer.trim().is_empty() {
        return Err(bad("model answer is empty"));
    }
    let mut quotes = Vec::new();
    if let Some(list) = parsed.get("quotes").and_then(Value::as_array) {
        for entry in list {
            let (Some(source), Some(text)) = (
                entry.get("source").and_then(Value::as_u64),
                entry.get("text").and_then(Value::as_str),
            ) else {
                continue;
            };
            quotes.push(RawQuote {
                source,
                text: text.to_string(),
            });
        }
    }
    Ok(ModelReply { answer, quotes })
}

fn strip_fences(text: &str) -> &str {
    let trimmed = text.trim();
    let Some(rest) = trimmed.strip_prefix("```") else {
        return trimmed;
    };
    let rest = match rest.find('\n') {
        Some(pos) => &rest[pos + 1..],
        None => rest,
    };
    rest.strip_suffix("```").unwrap_or(rest).trim()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::Arc;

    fn settings_for(port: u16, timeout_ms: u64) -> ModelSettings {
        ModelSettings {
            endpoint: format!("http://127.0.0.1:{port}/v1/chat/completions"),
            name: "test-model".to_string(),
            timeout_ms,
            max_output_tokens: 700,
        }
    }

    fn good_chat_body() -> String {
        let content = json!({"answer": "yes", "quotes": []}).to_string();
        json!({"choices": [{"message": {"content": content}}]}).to_string()
    }

    fn read_request(stream: &mut TcpStream, stop: &AtomicBool) -> bool {
        let mut buf: Vec<u8> = Vec::new();
        let mut chunk = [0u8; 4096];
        stream
            .set_read_timeout(Some(Duration::from_millis(50)))
            .ok();
        let header_end = loop {
            if let Some(pos) = buf
                .windows(4)
                .position(|w| w == &b"\r\n\r\n"[..])
            {
                break pos;
            }
            match stream.read(&mut chunk) {
                Ok(0) => return false,
                Ok(n) => buf.extend_from_slice(&chunk[..n]),
                Err(e)
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    ) =>
                {
                    if stop.load(Ordering::SeqCst) {
                        return false;
                    }
                }
                Err(_) => return false,
            }
        };
        let headers = String::from_utf8_lossy(&buf[..header_end]).to_string();
        let content_length = headers
            .lines()
            .find_map(|line| {
                let (name, value) = line.split_once(':')?;
                if name.eq_ignore_ascii_case("content-length") {
                    value.trim().parse::<usize>().ok()
                } else {
                    None
                }
            })
            .unwrap_or(0);
        let body_end = header_end + 4 + content_length;
        while buf.len() < body_end {
            match stream.read(&mut chunk) {
                Ok(0) => return false,
                Ok(n) => buf.extend_from_slice(&chunk[..n]),
                Err(e)
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    ) =>
                {
                    if stop.load(Ordering::SeqCst) {
                        return false;
                    }
                }
                Err(_) => return false,
            }
        }
        true
    }

    #[test]
    fn parses_answer_and_quotes() {
        let body = br#"{"choices":[{"message":{"content":"{\"answer\":\"yes\",\"quotes\":[{\"source\":1,\"text\":\"hi\"}]}"}}]}"#;
        let reply = parse_reply(body).unwrap();
        assert_eq!(reply.answer, "yes");
        assert_eq!(reply.quotes.len(), 1);
        assert_eq!(reply.quotes[0].source, 1);
    }

    #[test]
    fn fenced_content_parses() {
        let inner = "```json\n{\"answer\":\"ok\",\"quotes\":[]}\n```";
        let body = json!({"choices": [{"message": {"content": inner}}]});
        let reply = parse_reply(body.to_string().as_bytes()).unwrap();
        assert_eq!(reply.answer, "ok");
    }

    #[test]
    fn junk_is_bad_output_and_retryable() {
        let err = parse_reply(b"not json").unwrap_err();
        assert_eq!(err.kind, ModelErrorKind::BadOutput);
        assert!(err.is_retryable());
        assert!(!ModelError {
            kind: ModelErrorKind::HttpStatus(400),
            message: String::new()
        }
        .is_retryable());
        assert!(ModelError {
            kind: ModelErrorKind::HttpStatus(503),
            message: String::new()
        }
        .is_retryable());
    }

    #[test]
    fn retry_policy_matches_spec() {
        let error = |kind: ModelErrorKind| ModelError {
            kind,
            message: String::new(),
        };
        assert!(error(ModelErrorKind::Timeout).is_retryable());
        assert!(error(ModelErrorKind::BadOutput).is_retryable());
        assert!(error(ModelErrorKind::HttpStatus(429)).is_retryable());
        assert!(error(ModelErrorKind::HttpStatus(500)).is_retryable());
        assert!(!error(ModelErrorKind::HttpStatus(401)).is_retryable());
        assert!(!error(ModelErrorKind::HttpStatus(403)).is_retryable());
        assert!(!error(ModelErrorKind::Transport).is_retryable());
    }

    #[tokio::test]
    async fn non_2xx_status_is_checked_before_oversized_error_body() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let handle = std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut buf = [0u8; 8192];
                let _ = stream.read(&mut buf);
                let _ = stream.set_write_timeout(Some(Duration::from_millis(500)));
                let big = vec![b'x'; RESPONSE_CAP + 1024];
                let _ = stream.write_all(
                    format!(
                        "HTTP/1.1 401 Unauthorized\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        big.len()
                    )
                    .as_bytes(),
                );
                let _ = stream.write_all(&big);
            }
        });
        let client = ModelClient::new();
        let err = client
            .complete(&settings_for(port, 2_000), "secret-key", "sys", "user", 64)
            .await
            .unwrap_err();
        assert_eq!(err.kind, ModelErrorKind::HttpStatus(401));
        assert_eq!(err.status(), Some(401));
        assert!(!err.is_retryable());
        assert_eq!(err.short_code(), "http_401");
        assert_eq!(err.reason_code(), "model_http");
        let _ = handle.join();
    }

    #[tokio::test]
    async fn one_client_reuses_connection_across_calls() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        listener.set_nonblocking(true).unwrap();
        let connections = Arc::new(AtomicUsize::new(0));
        let requests = Arc::new(AtomicUsize::new(0));
        let stop = Arc::new(AtomicBool::new(false));
        let server = {
            let connections = connections.clone();
            let requests = requests.clone();
            let stop = stop.clone();
            std::thread::spawn(move || {
                let body = good_chat_body();
                while !stop.load(Ordering::SeqCst) {
                    match listener.accept() {
                        Ok((mut stream, _)) => {
                            connections.fetch_add(1, Ordering::SeqCst);
                            stream.set_nonblocking(false).ok();
                            while !stop.load(Ordering::SeqCst) {
                                if !read_request(&mut stream, &stop) {
                                    break;
                                }
                                requests.fetch_add(1, Ordering::SeqCst);
                                let response = format!(
                                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: keep-alive\r\n\r\n{}",
                                    body.len(),
                                    body
                                );
                                if stream.write_all(response.as_bytes()).is_err() {
                                    break;
                                }
                                let _ = stream.flush();
                            }
                        }
                        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                            std::thread::sleep(Duration::from_millis(5));
                        }
                        Err(_) => break,
                    }
                }
            })
        };
        let client = ModelClient::new();
        let settings = settings_for(port, 2_000);
        let first = client
            .complete(&settings, "k", "s", "u", 16)
            .await
            .unwrap();
        let second = client
            .complete(&settings, "k", "s", "u", 16)
            .await
            .unwrap();
        assert_eq!(first.answer, "yes");
        assert_eq!(second.answer, "yes");
        assert_eq!(requests.load(Ordering::SeqCst), 2);
        assert_eq!(
            connections.load(Ordering::SeqCst),
            1,
            "one client must reuse its connection"
        );
        stop.store(true, Ordering::SeqCst);
        let _ = server.join();
    }
}

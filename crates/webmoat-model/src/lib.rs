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

/// One chat completions attempt. `max_tokens` is the caller-computed
/// smaller of the task budget and the configured provider cap.
pub async fn complete(
    settings: &ModelSettings,
    key: &str,
    system: &str,
    user: &str,
    max_tokens: u64,
) -> Result<ModelReply, ModelError> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_millis(settings.timeout_ms.max(1)))
        .build()
        .map_err(|e| ModelError {
            kind: ModelErrorKind::Transport,
            message: format!("client build failed: {e}"),
        })?;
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
    if !(200..300).contains(&status) {
        return Err(ModelError {
            kind: ModelErrorKind::HttpStatus(status),
            message: format!("model endpoint answered status {status}"),
        });
    }
    parse_reply(&bytes)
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
}

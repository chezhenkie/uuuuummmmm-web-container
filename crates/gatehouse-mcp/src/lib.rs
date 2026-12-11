//! The MCP surface at POST /mcp. Phase 1 carries the wire skeleton:
//! bearer token check before JSON-RPC parsing, initialize, ping,
//! notifications, and tools/list with the ask and result schemas.
//! tools/call answers a tool error unavailable in Phase 1.
//!
//! Phase 2 replaces the handler with the rmcp SDK server transport in
//! stateless JSON response mode; tool names and schemas do not change,
//! and bearer check, body cap, and rate limits stay in middleware
//! before the SDK handler.

use axum::body::Body;
use axum::extract::State;
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::post;
use axum::Router;
use serde_json::{json, Value};
use std::sync::Arc;
use tokio::sync::RwLock;

pub struct McpState {
    pub store: Arc<RwLock<gatehouse_tokens::TokenStore>>,
}

pub fn router(state: McpState, max_body_bytes: usize) -> Router {
    Router::new()
        .route("/mcp", post(handle_post))
        .route(
            "/mcp",
            axum::routing::get(|| async { StatusCode::METHOD_NOT_ALLOWED }),
        )
        .route(
            "/mcp",
            axum::routing::delete(|| async { StatusCode::METHOD_NOT_ALLOWED }),
        )
        .layer(axum::extract::DefaultBodyLimit::max(max_body_bytes))
        .with_state(Arc::new(state))
}

async fn handle_post(
    State(state): State<Arc<McpState>>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> Response {
    let token = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "));
    let client = match token {
        Some(raw) => {
            let store = state.store.read().await;
            gatehouse_tokens::verify_token(&store, raw)
        }
        None => None,
    };
    if client.is_none() {
        let mut resp = Response::new(Body::empty());
        *resp.status_mut() = StatusCode::UNAUTHORIZED;
        resp.headers_mut()
            .insert(header::WWW_AUTHENTICATE, header::HeaderValue::from_static("Bearer"));
        return resp;
    }
    let request: Value = match serde_json::from_slice(&body) {
        Ok(v) => v,
        Err(_) => {
            return json_response(
                StatusCode::BAD_REQUEST,
                json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": "parse error"}}),
            )
        }
    };
    let id = request.get("id").cloned().unwrap_or(Value::Null);
    let method = request.get("method").and_then(Value::as_str).unwrap_or("");
    let is_notification = request.get("id").is_none();
    match method {
        "initialize" => {
            let protocol = request
                .get("params")
                .and_then(|p| p.get("protocolVersion"))
                .and_then(Value::as_str)
                .unwrap_or("2024-11-05")
                .to_string();
            json_response(
                StatusCode::OK,
                json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": {
                        "protocolVersion": protocol,
                        "capabilities": {"tools": {}},
                        "serverInfo": {"name": "gatehouse", "version": "0.1.0"},
                    },
                }),
            )
        }
        "ping" => json_response(
            StatusCode::OK,
            json!({"jsonrpc": "2.0", "id": id, "result": {}}),
        ),
        "tools/list" => json_response(
            StatusCode::OK,
            json!({"jsonrpc": "2.0", "id": id, "result": {"tools": tool_schemas()}}),
        ),
        "tools/call" => {
            let text = json!({"error": {"code": "unavailable", "message": "task tools are not available yet"}})
                .to_string();
            json_response(
                StatusCode::OK,
                json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": {"content": [{"type": "text", "text": text}], "isError": true},
                }),
            )
        }
        _ if is_notification && method.starts_with("notifications/") => {
            let mut resp = Response::new(Body::empty());
            *resp.status_mut() = StatusCode::ACCEPTED;
            resp
        }
        _ if is_notification => {
            let mut resp = Response::new(Body::empty());
            *resp.status_mut() = StatusCode::ACCEPTED;
            resp
        }
        _ => json_response(
            StatusCode::OK,
            json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": "method not found"}}),
        ),
    }
}

fn json_response(status: StatusCode, value: Value) -> Response {
    let mut resp = Response::new(Body::from(value.to_string()));
    *resp.status_mut() = status;
    resp.headers_mut().insert(
        header::CONTENT_TYPE,
        header::HeaderValue::from_static("application/json"),
    );
    resp
}

/// The two tool schemas, fixed by spec 03 section 6.
pub fn tool_schemas() -> Value {
    json!([
        {
            "name": "ask",
            "description": "Fetch the given pages, screen them and answer the query from their text. Returns the record, or a task id and state when it is not done within the wait.",
            "inputSchema": {
                "type": "object",
                "required": ["query", "urls"],
                "additionalProperties": false,
                "properties": {
                    "query": {"type": "string", "minLength": 1, "maxLength": 2000},
                    "urls": {"type": "array", "minItems": 1, "maxItems": 5, "items": {"type": "string"}},
                    "engine": {"type": "string", "enum": ["chromium", "firefox"], "default": "chromium"},
                },
            },
        },
        {
            "name": "result",
            "description": "Read the record for a task id returned by ask. A record is returned once.",
            "inputSchema": {
                "type": "object",
                "required": ["taskId"],
                "additionalProperties": false,
                "properties": {
                    "taskId": {"type": "string", "pattern": "^[A-Za-z0-9_-]{8,64}$"},
                },
            },
        },
    ])
}

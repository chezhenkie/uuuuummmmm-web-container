//! gatehouse run process form: config before the lock, lock before
//! the endpoint, MCP listener bound, control listener bound, then
//! lock phase ready. A fresh root reaches ready with an empty token
//! store. Stop closes MCP intake (in-flight ask calls answer
//! unavailable), flushes records and token last-used stamps, removes
//! the endpoint, sets phase draining, removes the lock, and exits 0.
//! Forwarded tasks are not cancelled and no container is touched.

use crate::config::{load_config, validate, GatehouseConfig};
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, post};
use axum::Router;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::{watch, RwLock};
use webstack_control::{remove_endpoint, token_ok, unauthorized, write_endpoint, LockError, LockGuard};
use webstack_core::{now_iso, now_ms, random_hex, Logger};
use webstack_types::{EndpointBody, ErrorEnvelope};

pub const LOCK_NAME: &str = "gatehouse.lock";
const CONTROL_BODY_BYTES: usize = 16 * 1024;

async fn body_cap(
    req: axum::extract::Request,
    next: axum::middleware::Next,
) -> axum::response::Response {
    webstack_control::transport::oversize_guard(req, next, CONTROL_BODY_BYTES).await
}

struct AppState {
    root: PathBuf,
    config_path: PathBuf,
    cfg: RwLock<GatehouseConfig>,
    store: Arc<RwLock<gatehouse_tokens::TokenStore>>,
    records: Arc<RwLock<gatehouse_tasks::RecordsFile>>,
    flow: Arc<gatehouse_mcp::TaskFlow>,
    mcp: Arc<gatehouse_mcp::McpState>,
    token: String,
    started_ms: i64,
    phase: RwLock<String>,
    shutdown: watch::Sender<bool>,
}

fn flow_config(cfg: &GatehouseConfig, root: &std::path::Path) -> gatehouse_mcp::FlowConfig {
    gatehouse_mcp::FlowConfig {
        ask_wait_ms: cfg.task.ask_wait_ms,
        poll_ms: cfg.task.poll_ms,
        deadline_ms: cfg.task.deadline_ms,
        body_bytes: cfg.task.body_bytes,
        answer_tokens: cfg.task.answer_tokens,
        max_urls: cfg.task.max_urls,
        max_query_chars: cfg.task.max_query_chars,
        max_records: cfg.records.max_records as usize,
        retention_ms: cfg.results.retention_ms as i64,
        results_max: cfg.results.max_records as usize,
        records_path: cfg.records_abs(root),
    }
}

fn mcp_limits(cfg: &GatehouseConfig) -> gatehouse_mcp::Limits {
    gatehouse_mcp::Limits {
        max_in_flight_per_client: cfg.mcp.max_in_flight_per_client as usize,
        requests_per_minute_per_client: cfg.mcp.requests_per_minute_per_client as usize,
        max_connections: cfg.mcp.max_connections as usize,
    }
}

pub async fn run_main(root: PathBuf, config_path: PathBuf) -> i32 {
    let cfg = match load_config(&config_path).and_then(|c| validate(&c).map(|()| c)) {
        Ok(c) => c,
        Err(_) => return 2,
    };
    let logger = match Logger::new(&cfg.log_abs(&root), cfg.logging.max_bytes) {
        Ok(l) => Arc::new(l),
        Err(_) => return 3,
    };
    let mut lock = match LockGuard::acquire(&root, LOCK_NAME, "gatehouse") {
        Ok(g) => g,
        Err(LockError::Held(pid)) => {
            logger.warn("lock held by a live instance", &[("pid", pid.to_string())]);
            return 4;
        }
        Err(LockError::Unreadable(msg)) => {
            logger.error("lock unreadable", &[("reason", msg)]);
            return 4;
        }
        Err(LockError::Io(msg)) => {
            logger.error("lock create failed", &[("reason", msg)]);
            return 3;
        }
    };
    // Token store: invalid is a startup failure; missing starts empty.
    let store = match gatehouse_tokens::TokenStore::load(&cfg.tokens_abs(&root)) {
        Ok(s) => s,
        Err(e) => {
            logger.error("token store invalid", &[("reason", e)]);
            return 3;
        }
    };
    let records_path = cfg.records_abs(&root);
    let mut records = match gatehouse_tasks::RecordsFile::load(&records_path) {
        Ok(r) => r,
        Err(e) => {
            logger.error("records invalid", &[("reason", e)]);
            return 3;
        }
    };
    if records.mark_restart_lost(&now_iso()) {
        if let Err(e) = records.save(&records_path) {
            logger.warn("records save failed", &[("reason", e)]);
        }
    }
    let records = Arc::new(RwLock::new(records));
    let store = Arc::new(RwLock::new(store));

    let (shutdown_tx, mut shutdown_rx) = watch::channel(false);
    // MCP listener on its fixed port, separate from the control endpoint.
    let mcp_listener = match tokio::net::TcpListener::bind(cfg.mcp_addr()).await {
        Ok(l) => l,
        Err(e) => {
            logger.error("mcp bind failed", &[("reason", e.to_string())]);
            return 3;
        }
    };
    let flow = Arc::new(gatehouse_mcp::TaskFlow::new(
        flow_config(&cfg, &root),
        records.clone(),
        gatehouse_forward::ForwardClient::new(cfg.webmoat_endpoint_abs(&root)),
        Some(logger.clone()),
    ));
    let mcp_state = Arc::new(
        gatehouse_mcp::McpState::new(
            store.clone(),
            flow.clone(),
            mcp_limits(&cfg),
            cfg.tokens_abs(&root),
            cfg.mcp.max_body_bytes as usize,
            cfg.mcp.bind.clone(),
        )
        .with_require_hash_clients(cfg.mcp.require_hash_clients.clone()),
    );
    let mcp_app = gatehouse_mcp::router(mcp_state.clone());
    let mut mcp_rx = shutdown_tx.subscribe();
    let mcp_task = tokio::spawn(async move {
        let _ = axum::serve(mcp_listener, mcp_app)
            .with_graceful_shutdown(async move {
                loop {
                    if *mcp_rx.borrow() {
                        break;
                    }
                    if mcp_rx.changed().await.is_err() {
                        break;
                    }
                }
            })
            .await;
    });

    let listener = match tokio::net::TcpListener::bind("127.0.0.1:0").await {
        Ok(l) => l,
        Err(e) => {
            logger.error("control bind failed", &[("reason", e.to_string())]);
            shutdown_tx.send(true).ok();
            mcp_task.abort();
            return 3;
        }
    };
    let port = listener.local_addr().map(|a| a.port()).unwrap_or(0);
    let token = match random_hex(16) {
        Ok(t) => t,
        Err(e) => {
            logger.error("token generation failed", &[("reason", e)]);
            shutdown_tx.send(true).ok();
            mcp_task.abort();
            return 3;
        }
    };
    let endpoint = EndpointBody {
        v: 1,
        pid: std::process::id(),
        port,
        token: token.clone(),
        started: now_iso(),
    };
    if let Err(e) = write_endpoint(&root, &endpoint) {
        logger.error("endpoint write failed", &[("reason", e.to_string())]);
        shutdown_tx.send(true).ok();
        mcp_task.abort();
        return 3;
    }

    let state = Arc::new(AppState {
        root: root.clone(),
        config_path: config_path.clone(),
        cfg: RwLock::new(cfg.clone()),
        store: store.clone(),
        records: records.clone(),
        flow: flow.clone(),
        mcp: mcp_state.clone(),
        token,
        started_ms: now_ms(),
        phase: RwLock::new("starting".to_string()),
        shutdown: shutdown_tx.clone(),
    });
    let app = Router::new()
        .route("/v1/status", get(handle_status))
        .route("/v1/stop", post(handle_stop))
        .route("/v1/reload", post(handle_reload))
        .route("/v1/cancel", post(handle_cancel))
        .layer(axum::extract::DefaultBodyLimit::max(CONTROL_BODY_BYTES))
        .layer(axum::middleware::from_fn(body_cap))
        .layer(axum::middleware::from_fn(webstack_control::transport::single_request))
        .with_state(state.clone());

    *state.phase.write().await = "ready".to_string();
    if let Err(e) = lock.set_phase("ready") {
        logger.error("lock phase write failed", &[("reason", e)]);
        shutdown_tx.send(true).ok();
        mcp_task.abort();
        remove_endpoint(&root);
        lock.release();
        return 3;
    }
    logger.info("ready", &[("pid", std::process::id().to_string())]);

    let shutdown_flow = flow.clone();
    let serve_result = axum::serve(listener, app)
        .with_graceful_shutdown(async move {
            let stopped = async {
                loop {
                    if *shutdown_rx.borrow() {
                        break;
                    }
                    if shutdown_rx.changed().await.is_err() {
                        break;
                    }
                }
            };
            tokio::select! {
                _ = stopped => {}
                _ = tokio::signal::ctrl_c() => {}
                _ = sigterm() => {}
            }
            // Ctrl+C and SIGTERM take the same stopping path as /v1/stop
            // before the server drains, so an in-flight ask can answer.
            shutdown_flow.set_stopping();
        })
        .await;

    shutdown_tx.send(true).ok();
    let _ = tokio::time::timeout(std::time::Duration::from_secs(5), mcp_task).await;
    state.flow.flush_records().await;
    gatehouse_mcp::flush_store_last_used(&state.mcp).await;
    *state.phase.write().await = "draining".to_string();
    if let Err(e) = lock.set_phase("draining") {
        logger.error("lock phase write failed", &[("reason", e)]);
    }
    remove_endpoint(&root);
    lock.release();
    match serve_result {
        Ok(()) => {
            logger.info("stopped", &[("pid", std::process::id().to_string())]);
            0
        }
        Err(e) => {
            logger.error("serve failed", &[("reason", e.to_string())]);
            3
        }
    }
}

async fn sigterm() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{signal, SignalKind};
        if let Ok(mut s) = signal(SignalKind::terminate()) {
            s.recv().await;
        }
    }
    #[cfg(not(unix))]
    {
        std::future::pending::<()>().await;
    }
}

fn json_ok(data: Value) -> (StatusCode, axum::Json<Value>) {
    (StatusCode::OK, axum::Json(serde_json::to_value(webstack_types::ok(data)).unwrap()))
}

fn json_err(status: StatusCode, code: &str, message: &str, details: Option<Value>) -> (StatusCode, axum::Json<Value>) {
    (
        status,
        axum::Json(serde_json::to_value(webstack_types::err_with(code, message, details)).unwrap()),
    )
}

fn unauthorized_typed() -> (StatusCode, axum::Json<ErrorEnvelope>) {
    unauthorized()
}

async fn handle_status(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<(StatusCode, axum::Json<Value>), (StatusCode, axum::Json<ErrorEnvelope>)> {
    if !token_ok(&headers, &state.token) {
        return Err(unauthorized_typed());
    }
    let cfg = state.cfg.read().await;
    let phase = state.phase.read().await.clone();
    let reachable = gatehouse_forward::reachable(&cfg.webmoat_endpoint_abs(&state.root), 500).await;
    let records = state.records.read().await;
    let store = state.store.read().await;
    Ok(json_ok(json!({
        "v": 1,
        "pid": std::process::id(),
        "phase": phase,
        "uptimeMs": now_ms() - state.started_ms,
        "mcp": {"bind": cfg.mcp.bind, "port": cfg.mcp.port},
        "forward": {"reachable": reachable},
        "tasks": {"pending": records.pending(), "done": records.done(), "lost": records.lost()},
        "clients": store.clients(),
    })))
}

async fn handle_stop(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<(StatusCode, axum::Json<Value>), (StatusCode, axum::Json<ErrorEnvelope>)> {
    if !token_ok(&headers, &state.token) {
        return Err(unauthorized_typed());
    }
    state.flow.set_stopping();
    state.shutdown.send(true).ok();
    Ok(json_ok(json!({"stopping": true})))
}

async fn handle_reload(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<(StatusCode, axum::Json<Value>), (StatusCode, axum::Json<ErrorEnvelope>)> {
    if !token_ok(&headers, &state.token) {
        return Err(unauthorized_typed());
    }
    let new_cfg = match load_config(&state.config_path).and_then(|c| validate(&c).map(|()| c)) {
        Ok(c) => c,
        Err(e) => {
            return Ok(json_err(
                StatusCode::BAD_REQUEST,
                "invalid",
                &format!("{e}"),
                Some(json!({"field": e.field})),
            ))
        }
    };
    {
        let current = state.cfg.read().await;
        let structural = |c: &GatehouseConfig| {
            json!({
                "mcp": serde_json::to_value(&c.mcp).unwrap_or(Value::Null),
                "forward": c.forward.webmoat_endpoint,
                "recordsFile": c.records.file,
                "loggingFile": c.logging.file,
                "loggingMaxBytes": c.logging.max_bytes,
            })
        };
        if structural(&current) != structural(&new_cfg) {
            return Ok(json_err(
                StatusCode::BAD_REQUEST,
                "restart_required",
                "structural config change requires a restart",
                None,
            ));
        }
    }
    let new_store_path = new_cfg.tokens_abs(&state.root);
    match gatehouse_tokens::TokenStore::load(&new_store_path) {
        Ok(store) => {
            state.mcp.update_store(store, new_store_path).await;
        }
        Err(e) => {
            return Ok(json_err(
                StatusCode::BAD_REQUEST,
                "invalid",
                &e,
                Some(json!({"field": "tokens.file"})),
            ))
        }
    }
    state.flow.update_config(flow_config(&new_cfg, &state.root)).await;
    state.mcp.update_limits(mcp_limits(&new_cfg)).await;
    *state.cfg.write().await = new_cfg;
    Ok(json_ok(json!({"applied": true})))
}

async fn handle_cancel(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<(StatusCode, axum::Json<Value>), (StatusCode, axum::Json<ErrorEnvelope>)> {
    if !token_ok(&headers, &state.token) {
        return Err(unauthorized_typed());
    }
    let value: Value = match serde_json::from_slice(&body) {
        Ok(v) => v,
        Err(_) => {
            return Ok(json_err(StatusCode::BAD_REQUEST, "invalid", "body must be JSON", None))
        }
    };
    let Some(task_id) = value.get("taskId").and_then(Value::as_str) else {
        return Ok(json_err(
            StatusCode::BAD_REQUEST,
            "invalid",
            "taskId is required",
            Some(json!({"field": "taskId"})),
        ));
    };
    use gatehouse_mcp::CancelFlowOutcome;
    Ok(match state.flow.cancel(task_id).await {
        CancelFlowOutcome::Cancelled => json_ok(json!({
            "taskId": task_id, "result": "cancelled"
        })),
        CancelFlowOutcome::CancelPending => json_ok(json!({
            "taskId": task_id, "result": "cancel_pending"
        })),
        CancelFlowOutcome::DoneConflict => json_err(
            StatusCode::CONFLICT,
            "conflict",
            "task already done",
            None,
        ),
        CancelFlowOutcome::NotFound => json_err(
            StatusCode::NOT_FOUND,
            "not_found",
            "task not found",
            None,
        ),
        CancelFlowOutcome::Unavailable => json_err(
            StatusCode::SERVICE_UNAVAILABLE,
            "unavailable",
            "webmoat unavailable",
            None,
        ),
    })
}

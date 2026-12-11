//! webmoat run process form: config before the lock, lock before the
//! endpoint, egress listener bound, control and task listener bound,
//! spool writable, then lock phase ready. A missing model key never
//! blocks ready. Stop (route, SIGTERM, Ctrl+C) runs one sequence:
//! intake closes, endpoint removed, phase draining, spool swept,
//! lock removed, exit 0.

use crate::config::{cross_check, load_config, resolve_key, validate, WebmoatConfig};
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, post};
use axum::Router;
use serde_json::{json, Value};
use std::path::{PathBuf};
use std::sync::Arc;
use tokio::sync::{watch, RwLock};
use webstack_control::{remove_endpoint, token_ok, unauthorized, write_endpoint, LockError, LockGuard};
use webstack_core::{now_iso, now_ms, random_hex, Logger};
use webstack_wire::{EndpointBody, ErrorEnvelope};

pub const LOCK_NAME: &str = "webmoat.lock";

struct AppState {
    root: PathBuf,
    config_path: PathBuf,
    cfg: RwLock<WebmoatConfig>,
    key_present: RwLock<bool>,
    token: String,
    started_ms: i64,
    phase: RwLock<String>,
    bridge_endpoint: Option<PathBuf>,
    shutdown: watch::Sender<bool>,
}

pub async fn run_main(
    root: PathBuf,
    config_path: PathBuf,
    bridge_endpoint: Option<PathBuf>,
) -> i32 {
    let config_dir = config_path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    // Config before the lock: parse, ranges, secret shape.
    let cfg = match load_config(&config_path).and_then(|c| validate(&c).map(|()| c)) {
        Ok(c) => c,
        Err(_) => return 2,
    };
    let logger = match Logger::new(&cfg.log_abs(&root), cfg.logging.max_bytes) {
        Ok(l) => Arc::new(l),
        Err(_) => return 3,
    };
    let key_present = match resolve_key(&cfg, &config_dir) {
        Ok(v) => v.is_some(),
        Err(e) => {
            logger.error("config secret reference invalid", &[("field", e.field.as_str().to_string())]);
            return 2;
        }
    };
    // Definition cross-checks are startup failures for run.
    if let Err(e) = cross_check(&cfg, &root) {
        logger.error(
            "definition check failed",
            &[("field", e.field.clone()), ("reason", e.message.clone())],
        );
        return 3;
    }
    let spool = cfg.spool_abs(&root);
    if !webmoat_spool::layout_writable(&spool) {
        logger.error("spool is missing or unwritable", &[("spool", spool.display().to_string())]);
        return 3;
    }
    webmoat_spool::sweep(&spool);

    let mut lock = match LockGuard::acquire(&root, LOCK_NAME, "webmoat") {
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

    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let egress = match webmoat_egress::bind(&cfg.egress.bind).await {
        Ok(l) => l,
        Err(e) => {
            logger.error("egress bind failed", &[("reason", e.to_string())]);
            return 3;
        }
    };
    let egress_shutdown = shutdown_tx.clone();
    let egress_task = tokio::spawn(async move {
        let mut rx = egress_shutdown.subscribe();
        webmoat_egress::run_deny_loop(egress, rx.clone()).await;
        let _ = &mut rx;
    });

    let listener = match tokio::net::TcpListener::bind("127.0.0.1:0").await {
        Ok(l) => l,
        Err(e) => {
            logger.error("control bind failed", &[("reason", e.to_string())]);
            shutdown_tx.send(true).ok();
            egress_task.abort();
            return 3;
        }
    };
    let port = listener.local_addr().map(|a| a.port()).unwrap_or(0);
    let token = match random_hex(16) {
        Ok(t) => t,
        Err(e) => {
            logger.error("token generation failed", &[("reason", e)]);
            shutdown_tx.send(true).ok();
            egress_task.abort();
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
        egress_task.abort();
        return 3;
    }

    let state = Arc::new(AppState {
        root: root.clone(),
        config_path: config_path.clone(),
        cfg: RwLock::new(cfg.clone()),
        key_present: RwLock::new(key_present),
        token,
        started_ms: now_ms(),
        phase: RwLock::new("starting".to_string()),
        bridge_endpoint,
        shutdown: shutdown_tx.clone(),
    });
    let app = Router::new()
        .route("/v1/status", get(handle_status))
        .route("/v1/stop", post(handle_stop))
        .route("/v1/reload", post(handle_reload))
        .route("/v1/tasks", post(handle_tasks_unavailable))
        .route("/v1/tasks/{id}", get(handle_task_unavailable))
        .route("/v1/tasks/{id}/cancel", post(handle_task_unavailable))
        .layer(axum::extract::DefaultBodyLimit::max(32 * 1024))
        .with_state(state.clone());

    // Phase moves to ready once, after every listener is bound.
    *state.phase.write().await = "ready".to_string();
    lock.set_phase("ready");
    logger.info("ready", &[("pid", std::process::id().to_string())]);

    let mut rx = shutdown_rx;
    let serve_result = axum::serve(listener, app)
        .with_graceful_shutdown(async move {
            let stopped = async {
                loop {
                    if *rx.borrow() {
                        break;
                    }
                    if rx.changed().await.is_err() {
                        break;
                    }
                }
            };
            tokio::select! {
                _ = stopped => {}
                _ = tokio::signal::ctrl_c() => {}
                _ = sigterm() => {}
            }
        })
        .await;

    shutdown_tx.send(true).ok();
    egress_task.abort();
    *state.phase.write().await = "draining".to_string();
    lock.set_phase("draining");
    remove_endpoint(&root);
    webmoat_spool::sweep(&spool);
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
    (StatusCode::OK, axum::Json(serde_json::to_value(webstack_wire::ok(data)).unwrap()))
}

fn json_err(status: StatusCode, code: &str, message: &str, details: Option<Value>) -> (StatusCode, axum::Json<Value>) {
    (
        status,
        axum::Json(serde_json::to_value(webstack_wire::err_with(code, message, details)).unwrap()),
    )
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
    Ok(json_ok(json!({
        "v": 1,
        "pid": std::process::id(),
        "phase": phase,
        "uptimeMs": now_ms() - state.started_ms,
        "queue": {"pending": 0, "clients": cfg.clients.len()},
        "batch": null,
        "container": {"present": false, "health": "unknown", "state": "unknown"},
        "model": {"key": if *state.key_present.read().await { "present" } else { "missing" }},
        "lastError": null,
        "bridgeEndpoint": state.bridge_endpoint.as_ref().map(|p| p.display().to_string()),
    })))
}

async fn handle_stop(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<(StatusCode, axum::Json<Value>), (StatusCode, axum::Json<ErrorEnvelope>)> {
    if !token_ok(&headers, &state.token) {
        return Err(unauthorized_typed());
    }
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
    let loaded = load_config(&state.config_path).and_then(|c| validate(&c).map(|()| c));
    let new_cfg = match loaded {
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
    if let Err(e) = cross_check(&new_cfg, &state.root) {
        return Ok(json_err(
            StatusCode::BAD_REQUEST,
            "invalid",
            &format!("{e}"),
            Some(json!({"field": e.field})),
        ));
    }
    let structural = |c: &WebmoatConfig| {
        json!({
            "spool": serde_json::to_value(&c.spool).unwrap_or(Value::Null),
            "egress": serde_json::to_value(&c.egress).unwrap_or(Value::Null),
            "container": serde_json::to_value(&c.container).unwrap_or(Value::Null),
            "logging": serde_json::to_value(&c.logging).unwrap_or(Value::Null),
        })
    };
    {
        let current = state.cfg.read().await;
        if structural(&current) != structural(&new_cfg) {
            return Ok(json_err(
                StatusCode::BAD_REQUEST,
                "restart_required",
                "structural config change requires a restart",
                None,
            ));
        }
    }
    let config_dir = state
        .config_path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    let key = match resolve_key(&new_cfg, &config_dir) {
        Ok(k) => k,
        Err(e) => {
            return Ok(json_err(
                StatusCode::BAD_REQUEST,
                "invalid",
                &format!("{e}"),
                Some(json!({"field": e.field})),
            ))
        }
    };
    *state.key_present.write().await = key.is_some();
    *state.cfg.write().await = new_cfg;
    Ok(json_ok(json!({"applied": true})))
}

async fn handle_tasks_unavailable(
    _headers: HeaderMap,
) -> (StatusCode, axum::Json<Value>) {
    json_err(
        StatusCode::SERVICE_UNAVAILABLE,
        "unavailable",
        "task intake is not available yet",
        Some(json!({"retryAfterMs": 5000})),
    )
}

async fn handle_task_unavailable(
    Path(_id): Path<String>,
) -> (StatusCode, axum::Json<Value>) {
    json_err(
        StatusCode::SERVICE_UNAVAILABLE,
        "unavailable",
        "task intake is not available yet",
        Some(json!({"retryAfterMs": 5000})),
    )
}

fn unauthorized_typed() -> (StatusCode, axum::Json<ErrorEnvelope>) {
    unauthorized()
}

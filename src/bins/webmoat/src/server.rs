//! webmoat run process and task surfaces (spec 02 sections 4 to 6):
//! config before the lock, lock before the spool sweep and endpoint,
//! egress listener bound with the Phase 2 protocol, control and task
//! listener bound, spool writable, runner spawned, then lock phase
//! ready. A missing model key never blocks ready. Task routes are
//! loopback-trusted in v1 per spec 02 section 4; the queue, batch
//! runner, screen and model live in their
//! crates behind this handler layer. Stop (route, SIGTERM, Ctrl+C)
//! runs one sequence: intake closes, queued tasks complete
//! cancelled/stopped, the runner writes the end marker and ends the
//! container inside the stop grace, endpoint removed, phase
//! draining, spool swept, lock removed, exit 0.

use crate::config::{cross_check, load_config, resolve_key, validate, WebmoatConfig};
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::{watch, RwLock};
use webmoat_blocklist::Blocklist;
use webmoat_intake::{AdmissionError, IntakeConfig};
use webmoat_model::ModelSettings;
use webmoat_queue::{CancelView, EnqueueError, Queue};
use webmoat_runner::{BatchSnapshot, ClientSettings, RunnerDeps, RunnerSettings};
use webstack_control::{remove_endpoint, token_ok, unauthorized, write_endpoint, LockError, LockGuard};
use webstack_core::{now_iso, now_ms, random_hex, Logger};
use webstack_types::{EndpointBody, ErrorEnvelope};

pub const LOCK_NAME: &str = "webmoat.lock";
const CONTROL_BODY_BYTES: usize = 4 * 1024;
const TASK_BODY_BYTES: usize = 32 * 1024;

async fn body_cap(
    req: axum::extract::Request,
    next: axum::middleware::Next,
) -> axum::response::Response {
    let cap = if req.method() == axum::http::Method::POST && req.uri().path() == "/v1/tasks" {
        TASK_BODY_BYTES
    } else {
        CONTROL_BODY_BYTES
    };
    webstack_control::transport::oversize_guard(req, next, cap).await
}

struct AppState {
    root: PathBuf,
    config_path: PathBuf,
    cfg: std::sync::RwLock<WebmoatConfig>,
    model_key: std::sync::RwLock<Option<String>>,
    blocklist: std::sync::RwLock<Arc<Blocklist>>,
    batch: std::sync::RwLock<Option<BatchSnapshot>>,
    last_error: std::sync::RwLock<Option<String>>,
    token: String,
    started_ms: i64,
    phase: RwLock<String>,
    bridge_endpoint: Option<PathBuf>,
    shutdown: watch::Sender<bool>,
    queue: Arc<Queue>,
    logger: Arc<Logger>,
}

fn intake_config(cfg: &WebmoatConfig) -> IntakeConfig {
    IntakeConfig {
        max_urls: cfg.task.max_urls as usize,
        max_query_chars: cfg.task.max_query_chars as usize,
        default_deadline_ms: cfg.task.default_deadline_ms,
        min_deadline_ms: cfg.task.min_deadline_ms,
        max_deadline_ms: cfg.task.max_deadline_ms,
        default_body_bytes: cfg.task.default_body_bytes,
        min_body_bytes: cfg.task.min_body_bytes,
        max_body_bytes: cfg.task.max_body_bytes,
        clients: cfg
            .clients
            .iter()
            .map(|(id, c)| (id.clone(), c.hosts.clone()))
            .collect::<BTreeMap<_, _>>(),
    }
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
    let model_key = match resolve_key(&cfg, &config_dir) {
        Ok(v) => v,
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
    // Lock before the spool sweep: a second run for the same root
    // exits 4 without touching the live instance's spool files.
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
    let spool = cfg.spool_abs(&root);
    if !webmoat_spool::layout_writable(&spool) {
        logger.error("spool is missing or unwritable", &[("spool", spool.display().to_string())]);
        return 3;
    }
    webmoat_spool::sweep(&spool);
    // The container runtime reads the declared definition once;
    // reload of the container block is restart_required, so the
    // parsed commands stay valid for the process life. Bridged mode
    // (a bridge endpoint was passed) demands the container from the
    // bridge; standalone runs the declared commands itself.
    let definition_path = cfg.definition_abs(&root);
    let (standalone_runtime, bridged_runtime) = if let Some(endpoint) = &bridge_endpoint {
        match webmoat_runner::BridgedRuntime::new(endpoint.clone(), &definition_path, logger.clone()) {
            Ok(r) => (None, Some(Arc::new(r))),
            Err(e) => {
                logger.error("container definition parse failed", &[("reason", e)]);
                return 3;
            }
        }
    } else {
        match webmoat_runner::StandaloneRuntime::new(&definition_path) {
            Ok(r) => (Some(Arc::new(r)), None),
            Err(e) => {
                logger.error("container definition parse failed", &[("reason", e)]);
                return 3;
            }
        }
    };
    let blocklist = Arc::new(crate::blocklist::load_blocklist(&root));

    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let egress = match webmoat_egress::bind(&cfg.egress.bind).await {
        Ok(l) => l,
        Err(e) => {
            logger.error("egress bind failed", &[("reason", e.to_string())]);
            return 3;
        }
    };
    let egress_policy = webmoat_egress::shared_policy();
    let egress_settings = webmoat_egress::EgressSettings {
        allowed_sources: cfg.egress.allowed_sources.clone(),
        max_tunnels: cfg.egress.max_tunnels as usize,
        connect_timeout_ms: cfg.egress.connect_timeout_ms,
        idle_timeout_ms: cfg.egress.idle_timeout_ms,
    };
    let egress_task = tokio::spawn(webmoat_egress::run_egress(
        egress,
        egress_settings,
        egress_policy.clone(),
        logger.clone(),
        shutdown_tx.subscribe(),
    ));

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

    let queue = Arc::new(Queue::new());
    let state = Arc::new(AppState {
        root: root.clone(),
        config_path: config_path.clone(),
        cfg: std::sync::RwLock::new(cfg.clone()),
        model_key: std::sync::RwLock::new(model_key),
        blocklist: std::sync::RwLock::new(blocklist),
        batch: std::sync::RwLock::new(None),
        last_error: std::sync::RwLock::new(None),
        token,
        started_ms: now_ms(),
        phase: RwLock::new("starting".to_string()),
        bridge_endpoint,
        shutdown: shutdown_tx.clone(),
        queue: queue.clone(),
        logger: logger.clone(),
    });

    // Runner: host lists, quotas and batch caps keep the batch snapshot;
    // the runner re-reads model settings and key per task so reload
    // model values apply at the next task.
    let provider_state = state.clone();
    let settings_provider: Arc<dyn Fn() -> RunnerSettings + Send + Sync> = Arc::new(move || {
        let cfg = provider_state.cfg.read().unwrap().clone();
        RunnerSettings {
            spool_path: cfg.spool_abs(&provider_state.root),
            per_file_bytes: cfg.spool.per_file_bytes,
            batch_max_tasks: cfg.batch.max_tasks as usize,
            batch_max_ms: cfg.batch.max_ms,
            clients: cfg
                .clients
                .iter()
                .map(|(id, c)| {
                    (
                        id.clone(),
                        ClientSettings {
                            hosts: c.hosts.clone(),
                            pending_max: c.pending_max,
                        },
                    )
                })
                .collect(),
            model: ModelSettings {
                endpoint: cfg.model.endpoint.clone(),
                name: cfg.model.name.clone(),
                timeout_ms: cfg.model.timeout_ms,
                max_output_tokens: cfg.model.max_output_tokens,
            },
            model_key: provider_state.model_key.read().unwrap().clone(),
            max_input_chars: cfg.model.max_input_chars as usize,
            screen_profile: webmoat_runner::Profile::parse(&cfg.screen.profile)
                .unwrap_or(webmoat_runner::Profile::Standard),
            blocklist: provider_state.blocklist.read().unwrap().clone(),
        }
    });
    let batch_state = state.clone();
    let on_batch: Arc<dyn Fn(Option<BatchSnapshot>) + Send + Sync> = Arc::new(move |snapshot| {
        *batch_state.batch.write().unwrap() = snapshot;
    });
    let error_state = state.clone();
    let on_error: Arc<dyn Fn(String) + Send + Sync> = Arc::new(move |message| {
        let logger = error_state.logger.clone();
        logger.error("runner", &[("reason", message.clone())]);
        *error_state.last_error.write().unwrap() = Some(message);
    });
    let mut runner_task = if let Some(bridged) = bridged_runtime {
        tokio::spawn(webmoat_runner::run_loop(RunnerDeps {
            queue: queue.clone(),
            settings: settings_provider.clone(),
            egress_policy: egress_policy.clone(),
            logger: logger.clone(),
            container: bridged,
            on_batch: on_batch.clone(),
            on_error: on_error.clone(),
            shutdown: shutdown_tx.subscribe(),
        }))
    } else {
        tokio::spawn(webmoat_runner::run_loop(RunnerDeps {
            queue: queue.clone(),
            settings: settings_provider.clone(),
            egress_policy: egress_policy.clone(),
            logger: logger.clone(),
            container: standalone_runtime.expect("standalone runtime without a bridge endpoint"),
            on_batch: on_batch.clone(),
            on_error: on_error.clone(),
            shutdown: shutdown_tx.subscribe(),
        }))
    };

    let app = Router::new()
        .route("/v1/status", get(handle_status))
        .route("/v1/stop", post(handle_stop))
        .route("/v1/reload", post(handle_reload))
        .route(
            "/v1/tasks",
            post(handle_submit).layer(axum::extract::DefaultBodyLimit::max(TASK_BODY_BYTES)),
        )
        .route("/v1/tasks/{id}", get(handle_get))
        .route("/v1/tasks/{id}/cancel", post(handle_cancel))
        // 32 KiB on task submit and 4 KiB on the other routes
        // (spec 02 section 4). The route layer above overrides the
        // router-wide limit, so the other routes stay at 4 KiB.
        .layer(axum::extract::DefaultBodyLimit::max(CONTROL_BODY_BYTES))
        .layer(axum::middleware::from_fn(body_cap))
        .layer(axum::middleware::from_fn(webstack_control::transport::single_request))
        .with_state(state.clone());

    // Phase moves to ready once, after every listener is bound.
    *state.phase.write().await = "ready".to_string();
    if let Err(e) = lock.set_phase("ready") {
        logger.error("lock phase write failed", &[("reason", e)]);
        shutdown_tx.send(true).ok();
        state.queue.close_intake();
        let _ = tokio::time::timeout(std::time::Duration::from_secs(10), &mut runner_task).await;
        runner_task.abort();
        egress_task.abort();
        remove_endpoint(&root);
        webmoat_spool::sweep(&spool);
        lock.release();
        return 3;
    }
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
    state.queue.close_intake();
    // The runner writes the end marker, ends the container and finishes
    // the running task inside the stop grace; the wait is bounded by
    // stopGraceMs 10 s and only then is the task dropped.
    let _ = tokio::time::timeout(std::time::Duration::from_secs(10), &mut runner_task).await;
    runner_task.abort();
    egress_task.abort();
    *state.phase.write().await = "draining".to_string();
    if let Err(e) = lock.set_phase("draining") {
        logger.error("lock phase write failed", &[("reason", e)]);
    }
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
    (StatusCode::OK, axum::Json(serde_json::to_value(webstack_types::ok(data)).unwrap()))
}

fn json_err(status: StatusCode, code: &str, message: &str, details: Option<Value>) -> (StatusCode, axum::Json<Value>) {
    (
        status,
        axum::Json(serde_json::to_value(webstack_types::err_with(code, message, details)).unwrap()),
    )
}

fn stopping_err() -> (StatusCode, axum::Json<Value>) {
    json_err(
        StatusCode::SERVICE_UNAVAILABLE,
        "internal",
        "webmoat is stopping",
        Some(json!({"reason": "stopping"})),
    )
}

async fn handle_status(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<(StatusCode, axum::Json<Value>), (StatusCode, axum::Json<ErrorEnvelope>)> {
    if !token_ok(&headers, &state.token) {
        return Err(unauthorized_typed());
    }
    let phase = state.phase.read().await.clone();
    let (pending, clients) = state.queue.pending_summary();
    let batch = state.batch.read().unwrap().clone();
    let (batch_json, container_json) = match &batch {
        Some(snapshot) => (
            json!({
                "id": snapshot.id,
                "client": snapshot.client,
                "state": snapshot.state,
                "tasks": snapshot.tasks,
            }),
            json!({
                "present": snapshot.container_present,
                "health": snapshot.container_health,
                "state": snapshot.container_state,
                "code": snapshot.container_code,
            }),
        ),
        None => (
            Value::Null,
            json!({"present": false, "health": "unknown", "state": "unknown", "code": Value::Null}),
        ),
    };
    Ok(json_ok(json!({
        "v": 1,
        "pid": std::process::id(),
        "phase": phase,
        "uptimeMs": now_ms() - state.started_ms,
        "queue": {"pending": pending, "clients": clients},
        "batch": batch_json,
        "container": container_json,
        "model": {"key": if state.model_key.read().unwrap().is_some() { "present" } else { "missing" }},
        "lastError": state.last_error.read().unwrap().clone(),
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
    state.queue.close_intake();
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
            "screen": serde_json::to_value(&c.screen).unwrap_or(Value::Null),
            "logging": serde_json::to_value(&c.logging).unwrap_or(Value::Null),
        })
    };
    {
        let current = state.cfg.read().unwrap();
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
    *state.model_key.write().unwrap() = key;
    *state.blocklist.write().unwrap() = Arc::new(crate::blocklist::load_blocklist(&state.root));
    *state.cfg.write().unwrap() = new_cfg;
    Ok(json_ok(json!({"applied": true})))
}

async fn handle_submit(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> (StatusCode, axum::Json<Value>) {
    if state.queue.is_closed() || *state.shutdown.borrow() {
        return stopping_err();
    }
    // A carried hash is verified over the exact received bytes before
    // parsing; absent is accepted in v1, present but wrong fails closed.
    if let Some(given) = headers.get(webstack_hash::HEADER) {
        let text = given.to_str().unwrap_or("");
        if let Err(m) = webstack_hash::verify(&body, text) {
            return json_err(
                StatusCode::BAD_REQUEST,
                "hash-mismatch",
                "request body does not match its bodyHash",
                Some(json!({"length": m.body_len, "expected": m.expected, "actual": m.actual})),
            );
        }
    }
    let value: Value = match serde_json::from_slice(&body) {
        Ok(v) => v,
        Err(_) => {
            return json_err(
                StatusCode::BAD_REQUEST,
                "invalid",
                "request body is not JSON",
                Some(json!({"field": "envelope"})),
            )
        }
    };
    let cfg = state.cfg.read().unwrap().clone();
    let spec = match webmoat_intake::validate_envelope(&value, &intake_config(&cfg)) {
        Ok(s) => s,
        Err(AdmissionError::Invalid { field, message }) => {
            return json_err(
                StatusCode::BAD_REQUEST,
                "invalid",
                &message,
                Some(json!({"field": field})),
            )
        }
        Err(AdmissionError::UnknownClient { .. }) => {
            return json_err(
                StatusCode::FORBIDDEN,
                "unknown_client",
                "client is not configured",
                None,
            )
        }
        Err(AdmissionError::HostDenied { denied_hosts }) => {
            return json_err(
                StatusCode::FORBIDDEN,
                "host_denied",
                "url host is not on the client list",
                Some(json!({"deniedHosts": denied_hosts})),
            )
        }
    };
    let pending_max = cfg
        .clients
        .get(&spec.client)
        .map(|c| c.pending_max)
        .unwrap_or(16);
    let received_at = now_ms();
    match state
        .queue
        .enqueue(spec.clone(), received_at, pending_max, cfg.queue.max_pending)
    {
        Ok(webmoat_queue::EnqueueOutcome::Accepted { state: task_state, queued_at })
        | Ok(webmoat_queue::EnqueueOutcome::Replay { state: task_state, queued_at }) => (
            StatusCode::ACCEPTED,
            axum::Json(serde_json::to_value(webstack_types::ok(json!({
                "taskId": spec.task_id,
                "state": task_state,
                "queuedAt": queued_at,
            })))
            .unwrap()),
        ),
        Err(EnqueueError::Conflict) => json_err(
            StatusCode::CONFLICT,
            "conflict",
            "task id was already used with a different body",
            None,
        ),
        Err(EnqueueError::ClientPending) => json_err(
            StatusCode::TOO_MANY_REQUESTS,
            "busy",
            "client pending limit reached",
            Some(json!({"reason": "client_pending", "retryAfterMs": 5000})),
        ),
        Err(EnqueueError::QueueFull) => json_err(
            StatusCode::TOO_MANY_REQUESTS,
            "busy",
            "queue is full",
            Some(json!({"reason": "queue_full", "retryAfterMs": 5000})),
        ),
        Err(EnqueueError::Closed) => stopping_err(),
    }
}

async fn handle_get(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Response {
    match state.queue.get(&id) {
        Some(view) => hashed_json(json!({
            "taskId": id,
            "state": view.state,
            "record": view.record,
        })),
        None => json_err(
            StatusCode::NOT_FOUND,
            "not_found",
            "task not found",
            None,
        )
        .into_response(),
    }
}

/// A JSON body with `bodyHash` in the head beside it: serialized once,
/// hashed as written, sent unchanged, so the receiver verifies the exact
/// bytes without reserializing them.
fn hashed_json(data: Value) -> Response {
    let value = serde_json::to_value(webstack_types::ok(data)).unwrap_or_else(|_| {
        serde_json::to_value(webstack_types::err_with("internal", "ok envelope", None))
            .unwrap_or_else(|_| json!({"ok": false}))
    });
    let bytes = serde_json::to_vec(&value).unwrap_or_else(|_| b"{}".to_vec());
    let hash = webstack_hash::digest(&bytes);
    (
        [
            (axum::http::header::CONTENT_TYPE.as_str(), "application/json"),
            (webstack_hash::HEADER, hash.as_str()),
        ],
        bytes,
    )
        .into_response()
}

async fn handle_cancel(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> (StatusCode, axum::Json<Value>) {
    match state.queue.cancel(&id) {
        CancelView::QueuedDone => json_ok(json!({"taskId": id, "state": "done"})),
        CancelView::RunningPending => json_ok(json!({"taskId": id, "state": "running"})),
        CancelView::DoneConflict => json_err(
            StatusCode::CONFLICT,
            "conflict",
            "task is already done",
            None,
        ),
        CancelView::NotFound => json_err(
            StatusCode::NOT_FOUND,
            "not_found",
            "task not found",
            None,
        ),
    }
}

fn unauthorized_typed() -> (StatusCode, axum::Json<ErrorEnvelope>) {
    unauthorized()
}

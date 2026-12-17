//! The MCP surface at POST /mcp (spec 03 sections 6 to 9): rmcp
//! Streamable HTTP in stateless JSON response mode, with bearer
//! token check, body cap, and per-client rate limits in middleware
//! before the SDK handler. The handler serves the `ask` and `result`
//! tools over the task flow: admission, forward to webmoat, polling,
//! the read-once result cache, and operator cancel. Gatehouse
//! validates envelope shape and caps only and never calls the
//! bridge.

use axum::body::Body;
use axum::extract::{Request, State};
use axum::http::{header, StatusCode};
use axum::middleware::{from_fn_with_state, Next};
use axum::response::Response;
use axum::Router;
use serde_json::{json, Value};
use std::borrow::Cow;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::{Duration, Instant};
use tokio::sync::{oneshot, Mutex, RwLock, Semaphore};
use webstack_core::{now_iso, now_ms, random_hex, Logger};

use gatehouse_tasks::{RecordsFile, ResultCache, TakeOutcome, TaskRecord};

// ---------------------------------------------------------------------
// Task flow

const EVICTED_TOMBSTONES: usize = 1024;
const FORWARD_POLL_LOG_INTERVAL_MS: i64 = 60_000;

struct WriterState {
    next_gen: u64,
    pending: Option<(u64, PathBuf, RecordsFile)>,
    worker_active: bool,
    waiters: Vec<(u64, oneshot::Sender<Result<(), String>>)>,
}

/// Offloads records serialization and atomic writes to a blocking
/// worker. Pending snapshots coalesce to the newest one; ordered
/// generations make every transition await a durable snapshot that
/// includes its mutation.
struct RecordsWriter {
    state: StdMutex<WriterState>,
}

impl RecordsWriter {
    fn new() -> Self {
        Self {
            state: StdMutex::new(WriterState {
                next_gen: 0,
                pending: None,
                worker_active: false,
                waiters: Vec::new(),
            }),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, WriterState> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn enqueue(
        self: &Arc<Self>,
        snapshot: RecordsFile,
        path: PathBuf,
    ) -> oneshot::Receiver<Result<(), String>> {
        let (tx, rx) = oneshot::channel();
        let spawn = {
            let mut state = self.lock();
            state.next_gen += 1;
            let gen = state.next_gen;
            state.pending = Some((gen, path, snapshot));
            state.waiters.push((gen, tx));
            if state.worker_active {
                false
            } else {
                state.worker_active = true;
                true
            }
        };
        if spawn {
            let writer = self.clone();
            tokio::spawn(async move { writer.run_worker().await; });
        }
        rx
    }

    async fn run_worker(self: Arc<Self>) {
        loop {
            let job = {
                let mut state = self.lock();
                match state.pending.take() {
                    Some(job) => Some(job),
                    None => {
                        state.worker_active = false;
                        None
                    }
                }
            };
            let Some((gen, path, snapshot)) = job else {
                return;
            };
            let outcome = match tokio::task::spawn_blocking(move || snapshot.save(&path)).await {
                Ok(result) => result,
                Err(e) => Err(format!("records save task failed: {e}")),
            };
            let mut state = self.lock();
            let mut remaining = Vec::with_capacity(state.waiters.len());
            for (waiting_gen, tx) in state.waiters.drain(..) {
                if waiting_gen <= gen {
                    let _ = tx.send(outcome.clone());
                } else {
                    remaining.push((waiting_gen, tx));
                }
            }
            state.waiters = remaining;
        }
    }
}

/// Task-flow settings the flow reads live, so a reload applies the
/// `task` and `results` limits without a restart.
#[derive(Debug, Clone)]
pub struct FlowConfig {
    pub ask_wait_ms: u64,
    pub poll_ms: u64,
    pub deadline_ms: u64,
    pub body_bytes: u64,
    pub answer_tokens: u64,
    pub max_urls: u64,
    pub max_query_chars: u64,
    pub max_records: usize,
    pub retention_ms: i64,
    pub results_max: usize,
    pub records_path: PathBuf,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ToolReply {
    Success(Value),
    Error {
        code: String,
        message: String,
        details: Option<Value>,
    },
}

impl ToolReply {
    fn error(code: &str, message: &str, details: Option<Value>) -> Self {
        ToolReply::Error {
            code: code.to_string(),
            message: message.to_string(),
            details,
        }
    }

    fn invalid(message: &str) -> Self {
        Self::error("invalid", message, None)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CancelFlowOutcome {
    Cancelled,
    CancelPending,
    DoneConflict,
    NotFound,
    Unavailable,
}

enum PollState {
    Done(Value),
    Running(String),
    NotFound,
    Retry(String),
}

enum FinishOutcome {
    Consumed(Value),
    Cached,
    AlreadyConsumed,
    Lost(String),
}

enum ResultStep {
    Reply(ToolReply),
    Poll,
}

pub struct TaskFlow {
    cfg: RwLock<FlowConfig>,
    records: Arc<RwLock<RecordsFile>>,
    cache: Arc<RwLock<ResultCache>>,
    writer: Arc<RecordsWriter>,
    metadata_evicted: StdMutex<VecDeque<(String, String)>>,
    forward: gatehouse_forward::ForwardClient,
    logger: Option<Arc<Logger>>,
    stopping: AtomicBool,
    polling: Mutex<HashSet<String>>,
    transitions: Mutex<()>,
}

impl TaskFlow {
    pub fn new(
        cfg: FlowConfig,
        records: Arc<RwLock<RecordsFile>>,
        forward: gatehouse_forward::ForwardClient,
        logger: Option<Arc<Logger>>,
    ) -> Self {
        Self {
            cfg: RwLock::new(cfg),
            records,
            cache: Arc::new(RwLock::new(ResultCache::new())),
            writer: Arc::new(RecordsWriter::new()),
            metadata_evicted: StdMutex::new(VecDeque::new()),
            forward,
            logger,
            stopping: AtomicBool::new(false),
            polling: Mutex::new(HashSet::new()),
            transitions: Mutex::new(()),
        }
    }

    pub async fn update_config(&self, cfg: FlowConfig) {
        *self.cfg.write().await = cfg;
    }

    pub async fn config(&self) -> FlowConfig {
        self.cfg.read().await.clone()
    }

    pub fn set_stopping(&self) {
        self.stopping.store(true, Ordering::SeqCst);
    }

    pub fn stopping(&self) -> bool {
        self.stopping.load(Ordering::SeqCst)
    }

    /// Persist the in-memory records as they stand (stop flush).
    pub async fn flush_records(&self) {
        let cfg = self.config().await;
        let _transition = self.transitions.lock().await;
        let rx = {
            let records = self.records.read().await;
            self.enqueue_save(&records, &cfg.records_path)
        };
        drop(_transition);
        self.await_save(rx).await;
    }

    fn enqueue_save(
        &self,
        records: &RecordsFile,
        path: &Path,
    ) -> oneshot::Receiver<Result<(), String>> {
        self.writer.enqueue(records.clone(), path.to_path_buf())
    }

    async fn await_save(&self, rx: oneshot::Receiver<Result<(), String>>) {
        match rx.await {
            Ok(Ok(())) => {}
            Ok(Err(e)) => self.log_warn("records save failed", &e),
            Err(_) => self.log_warn("records save failed", "records writer stopped"),
        }
    }

    fn take_metadata_evicted(&self, task_id: &str, client: &str) -> bool {
        let mut queue = self
            .metadata_evicted
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if let Some(pos) = queue
            .iter()
            .position(|(id, owner)| id.as_str() == task_id && owner.as_str() == client)
        {
            queue.remove(pos);
            true
        } else {
            false
        }
    }

    fn log_warn(&self, msg: &str, reason: &str) {
        if let Some(logger) = &self.logger {
            logger.warn(msg, &[("reason", reason.to_string())]);
        }
    }

    fn log_poll_failure(&self, reason: &str, suppressed: u64) {
        if let Some(logger) = &self.logger {
            logger.warn(
                "forward get failed",
                &[
                    ("reason", reason.to_string()),
                    ("suppressed", suppressed.to_string()),
                ],
            );
        }
    }

    fn log_unknown_client(&self, client: &str) {
        if let Some(logger) = &self.logger {
            logger.warn(
                "unknown_client configuration mismatch",
                &[
                    ("client", client.to_string()),
                    ("reason", "unknown_client".to_string()),
                ],
            );
        }
    }

    fn log_task(&self, task_id: &str, client: &str, state: &str, outcome: &str) {
        if let Some(logger) = &self.logger {
            logger.info(
                "task",
                &[
                    ("task", task_id.to_string()),
                    ("client", client.to_string()),
                    ("state", state.to_string()),
                    ("outcome", outcome.to_string()),
                ],
            );
        }
    }

    async fn save_record(&self, record: TaskRecord) {
        let cfg = self.config().await;
        let _transition = self.transitions.lock().await;
        let rx = {
            let mut records = self.records.write().await;
            let evicted = records.put_evicting(record, cfg.max_records);
            if !evicted.is_empty() {
                let mut cache = self.cache.write().await;
                let mut tombstones = self
                    .metadata_evicted
                    .lock()
                    .unwrap_or_else(|e| e.into_inner());
                for gone in evicted {
                    cache.remove(&gone.task_id);
                    tombstones.push_back((gone.task_id, gone.client));
                }
                while tombstones.len() > EVICTED_TOMBSTONES {
                    tombstones.pop_front();
                }
            }
            self.enqueue_save(&records, &cfg.records_path)
        };
        drop(_transition);
        self.await_save(rx).await;
    }

    /// Apply one metadata change and persist it. Returns false when
    /// the task is unknown. The transition lock orders metadata writes
    /// with cache completion and result consumption.
    async fn update_record(
        &self,
        task_id: &str,
        change: impl FnOnce(&mut TaskRecord),
    ) -> bool {
        let cfg = self.config().await;
        let _transition = self.transitions.lock().await;
        let rx = {
            let mut records = self.records.write().await;
            let Some(record) = records.record_mut(task_id) else {
                return false;
            };
            change(record);
            record.updated_at = now_iso();
            self.enqueue_save(&records, &cfg.records_path)
        };
        drop(_transition);
        self.await_save(rx).await;
        true
    }

    /// Mark an active task lost. A consumed or already done task is
    /// never changed to lost, so a late background poll or cache drop
    /// cannot clobber a read-once result.
    async fn mark_active_lost(&self, task_id: &str, reason: &str) -> bool {
        let cfg = self.config().await;
        let _transition = self.transitions.lock().await;
        let rx = {
            let mut records = self.records.write().await;
            let Some(record) = records.record_mut(task_id) else {
                return false;
            };
            if record.state != "queued" && record.state != "running" {
                return false;
            }
            record.state = "lost".to_string();
            record.outcome = None;
            record.reason = Some(reason.to_string());
            record.updated_at = now_iso();
            self.enqueue_save(&records, &cfg.records_path)
        };
        drop(_transition);
        self.await_save(rx).await;
        true
    }

    /// ask and result and cancel share the one forward GET reading.
    async fn poll_once(&self, task_id: &str, client: &str) -> PollState {
        match self.forward.get(task_id, client).await {
            gatehouse_forward::GetOutcome::Done(record) => PollState::Done(record),
            gatehouse_forward::GetOutcome::Running { state } => PollState::Running(state),
            gatehouse_forward::GetOutcome::NotFound => PollState::NotFound,
            gatehouse_forward::GetOutcome::Transport(e) => PollState::Retry(e),
        }
    }

    /// Cache or consume one fetched record and mark its metadata done
    /// under the single transition lock. With `consume`, the record is
    /// handed to the caller and its metadata is marked read at once.
    /// Without, it is cached unread for a later result call; an already
    /// consumed task is never cached again and a lost task stays lost.
    async fn finish_record(
        &self,
        task_id: &str,
        client: &str,
        record: Value,
        consume: bool,
    ) -> FinishOutcome {
        let cfg = self.config().await;
        let outcome = record
            .get("outcome")
            .and_then(Value::as_str)
            .unwrap_or("failed")
            .to_string();
        let reason = record
            .get("reason")
            .and_then(Value::as_str)
            .map(str::to_string);
        let now = now_ms();
        let _transition = self.transitions.lock().await;
        let mut records = self.records.write().await;
        let (state, read, lost_reason) = match records.record(task_id) {
            Some(meta) => (
                meta.state.clone(),
                meta.read,
                meta.reason.clone(),
            ),
            None => return FinishOutcome::Lost("evicted".to_string()),
        };
        if state == "lost" {
            return FinishOutcome::Lost(
                lost_reason.unwrap_or_else(|| "retention".to_string()),
            );
        }
        if consume {
            if state == "done" && read {
                return FinishOutcome::AlreadyConsumed;
            }
            {
                let mut cache = self.cache.write().await;
                let _ = cache.take(task_id, now, cfg.retention_ms);
            }
            if let Some(meta) = records.record_mut(task_id) {
                meta.state = "done".to_string();
                meta.outcome = Some(outcome.clone());
                meta.reason = reason;
                meta.read = true;
                meta.updated_at = now_iso();
            }
            let rx = self.enqueue_save(&records, &cfg.records_path);
            drop(records);
            drop(_transition);
            self.await_save(rx).await;
            self.log_task(task_id, client, "done", &outcome);
            return FinishOutcome::Consumed(record);
        }
        if state == "done" {
            if read {
                return FinishOutcome::AlreadyConsumed;
            }
            return FinishOutcome::Cached;
        }
        if let Some(meta) = records.record_mut(task_id) {
            meta.state = "done".to_string();
            meta.outcome = Some(outcome.clone());
            meta.reason = reason;
            meta.read = false;
            meta.updated_at = now_iso();
        }
        let put_outcome = {
            let mut cache = self.cache.write().await;
            cache.put(task_id, record, now, cfg.results_max, cfg.retention_ms)
        };
        for id in &put_outcome.expired {
            mark_unread_done_lost(&mut records, id, "retention");
        }
        for id in &put_outcome.evicted {
            mark_unread_done_lost(&mut records, id, "evicted");
        }
        let rx = self.enqueue_save(&records, &cfg.records_path);
        drop(records);
        drop(_transition);
        self.await_save(rx).await;
        self.log_task(task_id, client, "done", &outcome);
        FinishOutcome::Cached
    }

    /// Decide result consumption from one atomic cache and metadata
    /// check under the transition lock.
    async fn result_step(
        &self,
        task_id: &str,
        client: &str,
        cfg: &FlowConfig,
    ) -> ResultStep {
        let _transition = self.transitions.lock().await;
        let mut records = self.records.write().await;
        let Some(meta) = records.record(task_id).cloned() else {
            let reply = if self.take_metadata_evicted(task_id, client) {
                ToolReply::error(
                    "lost",
                    "task record lost",
                    Some(json!({"reason": "evicted"})),
                )
            } else {
                ToolReply::error("not_found", "task not found", None)
            };
            return ResultStep::Reply(reply);
        };
        if meta.client != client {
            return ResultStep::Reply(ToolReply::error(
                "not_found",
                "task not found",
                None,
            ));
        }
        let taken = {
            let mut cache = self.cache.write().await;
            cache.take(task_id, now_ms(), cfg.retention_ms)
        };
        match taken {
            TakeOutcome::Hit(record) => {
                if let Some(entry) = records.record_mut(task_id) {
                    entry.read = true;
                    entry.updated_at = now_iso();
                }
                let rx = self.enqueue_save(&records, &cfg.records_path);
                drop(records);
                drop(_transition);
                self.await_save(rx).await;
                return ResultStep::Reply(ToolReply::Success(record));
            }
            TakeOutcome::Expired => {
                if mark_unread_done_lost(&mut records, task_id, "retention") {
                    let rx = self.enqueue_save(&records, &cfg.records_path);
                    drop(records);
                    drop(_transition);
                    self.await_save(rx).await;
                    return ResultStep::Reply(ToolReply::error(
                        "lost",
                        "task record lost",
                        Some(json!({"reason": "retention"})),
                    ));
                }
            }
            TakeOutcome::Miss => {}
        }
        let Some(current) = records.record(task_id).cloned() else {
            return ResultStep::Reply(ToolReply::error(
                "not_found",
                "task not found",
                None,
            ));
        };
        match current.state.as_str() {
            "lost" => ResultStep::Reply(ToolReply::error(
                "lost",
                "task record lost",
                Some(json!({
                    "reason": current.reason.unwrap_or_else(|| "restart".to_string())
                })),
            )),
            "done" if current.read => ResultStep::Reply(ToolReply::error(
                "not_found",
                "task not found",
                Some(json!({"reason": "consumed"})),
            )),
            "done" => {
                let rx = if mark_unread_done_lost(&mut records, task_id, "evicted") {
                    Some(self.enqueue_save(&records, &cfg.records_path))
                } else {
                    None
                };
                if let Some(rx) = rx {
                    drop(records);
                    drop(_transition);
                    self.await_save(rx).await;
                }
                ResultStep::Reply(ToolReply::error(
                    "lost",
                    "task record lost",
                    Some(json!({"reason": "evicted"})),
                ))
            }
            _ => ResultStep::Poll,
        }
    }

    fn finish_reply(outcome: FinishOutcome) -> ToolReply {
        match outcome {
            FinishOutcome::Consumed(record) => ToolReply::Success(record),
            FinishOutcome::Cached => ToolReply::error(
                "internal",
                "task completion failed",
                None,
            ),
            FinishOutcome::AlreadyConsumed => ToolReply::error(
                "not_found",
                "task not found",
                Some(json!({"reason": "consumed"})),
            ),
            FinishOutcome::Lost(reason) => ToolReply::error(
                "lost",
                "task record lost",
                Some(json!({"reason": reason})),
            ),
        }
    }

    fn spawn_background(self: &Arc<Self>, task_id: String, client: String, bound_ms: i64) {
        let flow = self.clone();
        tokio::spawn(async move {
            {
                let mut polling = flow.polling.lock().await;
                if !polling.insert(task_id.clone()) {
                    return;
                }
            }
            flow.poll_background(&task_id, &client, bound_ms).await;
            flow.polling.lock().await.remove(&task_id);
        });
    }

    async fn poll_background(&self, task_id: &str, client: &str, bound_ms: i64) {
        let mut last_fail_log_ms: Option<i64> = None;
        let mut suppressed_failures: u64 = 0;
        loop {
            if self.stopping() {
                return;
            }
            match self.poll_once(task_id, client).await {
                PollState::Done(record) => {
                    self.finish_record(task_id, client, record, false).await;
                    return;
                }
                PollState::NotFound => {
                    self.mark_active_lost(task_id, "retention").await;
                    return;
                }
                PollState::Running(_) => {}
                PollState::Retry(e) => {
                    let now = now_ms();
                    let due = last_fail_log_ms
                        .map_or(true, |t| now.saturating_sub(t) >= FORWARD_POLL_LOG_INTERVAL_MS);
                    if due {
                        self.log_poll_failure(&e, suppressed_failures);
                        last_fail_log_ms = Some(now);
                        suppressed_failures = 0;
                    } else {
                        suppressed_failures = suppressed_failures.saturating_add(1);
                    }
                }
            }
            if now_ms() >= bound_ms {
                self.mark_active_lost(task_id, "expired").await;
                return;
            }
            let wait = self.config().await.poll_ms;
            tokio::time::sleep(Duration::from_millis(wait.max(1))).await;
        }
    }

    pub async fn ask(self: &Arc<Self>, client: &str, args: &Value) -> ToolReply {
        let cfg = self.config().await;
        let (query, urls, engine) = match validate_ask_args(args, &cfg) {
            Ok(v) => v,
            Err(message) => return ToolReply::invalid(&message),
        };
        // Mint a task id checked against the metadata for a collision.
        let task_id = {
            let records = self.records.read().await;
            let mut minted = None;
            for _ in 0..8 {
                match random_hex(8) {
                    Ok(candidate) if records.record(&candidate).is_none() => {
                        minted = Some(candidate);
                        break;
                    }
                    _ => {}
                }
            }
            minted
        };
        let Some(task_id) = task_id else {
            return ToolReply::error("internal", "task id generation failed", None);
        };
        let created_ms = now_ms();
        let envelope = json!({
            "v": 1,
            "taskId": task_id,
            "client": client,
            "query": query,
            "urls": urls,
            "engine": engine,
            "budget": {"bodyBytes": cfg.body_bytes, "answerTokens": cfg.answer_tokens},
            "deadlineMs": cfg.deadline_ms,
            "schema": "record-v1",
            "createdAt": webstack_core::format_iso(created_ms),
        });
        let now = now_iso();
        self.save_record(TaskRecord {
            task_id: task_id.clone(),
            client: client.to_string(),
            state: "queued".to_string(),
            outcome: None,
            reason: None,
            created_at: now.clone(),
            updated_at: now,
            cancel_requested: false,
            read: false,
        })
        .await;

        use gatehouse_forward::SubmitOutcome;
        match self.forward.submit(&envelope).await {
            SubmitOutcome::Accepted { .. } => {
                self.update_record(&task_id, |r| r.state = "running".to_string())
                    .await;
            }
            SubmitOutcome::Transport(e) => {
                self.log_warn("forward submit failed", &e);
                self.mark_active_lost(&task_id, "forward").await;
                return ToolReply::error(
                    "unavailable",
                    "webmoat unavailable",
                    Some(json!({"reason": "forward"})),
                );
            }
            SubmitOutcome::Refused { status, code, message, details } => {
                let message = if message.is_empty() { code.clone() } else { message };
                return match (status, code.as_str()) {
                    (403, "host_denied") => {
                        self.update_record(&task_id, |r| {
                            r.state = "done".to_string();
                            r.outcome = Some("host_denied".to_string());
                            r.read = true;
                        })
                        .await;
                        ToolReply::error("host_denied", &message, details)
                    }
                    (403, "unknown_client") => {
                        self.log_unknown_client(client);
                        self.mark_active_lost(&task_id, "auth").await;
                        ToolReply::error(
                            "internal",
                            "unknown client",
                            Some(json!({"reason": "config"})),
                        )
                    }
                    (429, _) => {
                        self.update_record(&task_id, |r| {
                            r.state = "done".to_string();
                            r.outcome = Some("busy".to_string());
                            r.read = true;
                        })
                        .await;
                        ToolReply::error("busy", &message, details)
                    }
                    (401, _) => {
                        self.mark_active_lost(&task_id, "auth").await;
                        ToolReply::error("internal", "forward unauthorized", None)
                    }
                    (400, _) => {
                        self.mark_active_lost(&task_id, "forward").await;
                        ToolReply::error("internal", &message, details)
                    }
                    _ => {
                        self.mark_active_lost(&task_id, "forward").await;
                        ToolReply::error(
                            "unavailable",
                            "webmoat unavailable",
                            Some(json!({"reason": "forward"})),
                        )
                    }
                };
            }
        }

        let wait_deadline = now_ms() + cfg.ask_wait_ms as i64;
        let bound_ms = created_ms + cfg.deadline_ms as i64 + 5_000;
        loop {
            if self.stopping() {
                return ToolReply::error(
                    "unavailable",
                    "stopping",
                    Some(json!({"reason": "stopping"})),
                );
            }
            match self.poll_once(&task_id, client).await {
                PollState::Done(record) => {
                    let outcome = self.finish_record(&task_id, client, record, true).await;
                    return Self::finish_reply(outcome);
                }
                PollState::NotFound => {
                    self.mark_active_lost(&task_id, "retention").await;
                    return ToolReply::error(
                        "lost",
                        "task record lost",
                        Some(json!({"reason": "retention"})),
                    );
                }
                PollState::Running(_) | PollState::Retry(_) => {}
            }
            if now_ms() >= wait_deadline {
                self.spawn_background(task_id.clone(), client.to_string(), bound_ms);
                return ToolReply::Success(json!({"taskId": task_id, "state": "running"}));
            }
            tokio::time::sleep(Duration::from_millis(cfg.poll_ms.max(1))).await;
        }
    }

    pub async fn result(self: &Arc<Self>, client: &str, args: &Value) -> ToolReply {
        let task_id = match args.get("taskId").and_then(Value::as_str) {
            Some(id) if valid_task_id(id) => id.to_string(),
            _ => {
                return ToolReply::error(
                    "invalid",
                    "taskId is invalid",
                    Some(json!({"field": "taskId"})),
                )
            }
        };
        let cfg = self.config().await;
        if let ResultStep::Reply(reply) = self.result_step(&task_id, client, &cfg).await {
            return reply;
        }
        match self.poll_once(&task_id, client).await {
            PollState::Done(record) => {
                let outcome = self.finish_record(&task_id, client, record, true).await;
                Self::finish_reply(outcome)
            }
            PollState::Running(state) => {
                ToolReply::Success(json!({"taskId": task_id, "state": state}))
            }
            PollState::NotFound => {
                if self.mark_active_lost(&task_id, "retention").await {
                    return ToolReply::error(
                        "lost",
                        "task record lost",
                        Some(json!({"reason": "retention"})),
                    );
                }
                match self.result_step(&task_id, client, &cfg).await {
                    ResultStep::Reply(reply) => reply,
                    ResultStep::Poll => ToolReply::error(
                        "lost",
                        "task record lost",
                        Some(json!({"reason": "retention"})),
                    ),
                }
            }
            PollState::Retry(e) => {
                self.log_warn("forward get failed", &e);
                ToolReply::error(
                    "unavailable",
                    "webmoat unavailable",
                    Some(json!({"reason": "forward"})),
                )
            }
        }
    }

    /// Operator cancel through the control endpoint (spec 03 section
    /// 7): a queued task completes cancelled and its record is cached
    /// unread; a running task takes the cancel mark and the
    /// background poll fetches the eventual record.
    pub async fn cancel(self: &Arc<Self>, task_id: &str) -> CancelFlowOutcome {
        let cfg = self.config().await;
        let meta = {
            let records = self.records.read().await;
            records.record(task_id).cloned()
        };
        let Some(meta) = meta else {
            return CancelFlowOutcome::NotFound;
        };
        if meta.state == "done" || meta.state == "lost" {
            return CancelFlowOutcome::DoneConflict;
        }
        let client = meta.client.clone();
        match self.forward.cancel(task_id).await {
            gatehouse_forward::CancelOutcome::Done => match self.poll_once(task_id, &client).await {
                PollState::Done(record) => {
                    self.finish_record(task_id, &client, record, false).await;
                    self.update_record(task_id, |r| r.cancel_requested = true).await;
                    CancelFlowOutcome::Cancelled
                }
                PollState::Running(_) => {
                    self.update_record(task_id, |r| r.cancel_requested = true).await;
                    self.spawn_background(
                        task_id.to_string(),
                        client,
                        now_ms() + cfg.deadline_ms as i64 + 5_000,
                    );
                    CancelFlowOutcome::CancelPending
                }
                PollState::NotFound => {
                    self.mark_active_lost(task_id, "retention").await;
                    CancelFlowOutcome::NotFound
                }
                PollState::Retry(e) => {
                    self.log_warn("forward get failed", &e);
                    CancelFlowOutcome::Unavailable
                }
            },
            gatehouse_forward::CancelOutcome::CancelPending => {
                self.update_record(task_id, |r| r.cancel_requested = true).await;
                self.spawn_background(
                    task_id.to_string(),
                    client,
                    now_ms() + cfg.deadline_ms as i64 + 5_000,
                );
                CancelFlowOutcome::CancelPending
            }
            gatehouse_forward::CancelOutcome::NotFound => {
                self.mark_active_lost(task_id, "retention").await;
                CancelFlowOutcome::NotFound
            }
            gatehouse_forward::CancelOutcome::Conflict => CancelFlowOutcome::DoneConflict,
            gatehouse_forward::CancelOutcome::Transport(e) => {
                self.log_warn("forward cancel failed", &e);
                CancelFlowOutcome::Unavailable
            }
        }
    }
}

fn mark_unread_done_lost(records: &mut RecordsFile, task_id: &str, reason: &str) -> bool {
    let Some(record) = records.record_mut(task_id) else {
        return false;
    };
    if record.state != "done" || record.read {
        return false;
    }
    record.state = "lost".to_string();
    record.outcome = None;
    record.reason = Some(reason.to_string());
    record.updated_at = now_iso();
    true
}

fn valid_task_id(id: &str) -> bool {
    (8..=64).contains(&id.len())
        && id.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn validate_ask_args(
    args: &Value,
    cfg: &FlowConfig,
) -> Result<(String, Vec<String>, String), String> {
    let obj = args.as_object().ok_or("arguments must be an object")?;
    for key in obj.keys() {
        if !matches!(key.as_str(), "query" | "urls" | "engine") {
            return Err(format!("unknown argument {key}"));
        }
    }
    let query = obj
        .get("query")
        .and_then(Value::as_str)
        .ok_or("query is required")?;
    if query.is_empty() || query.contains('\0') {
        return Err("query must be non-empty".to_string());
    }
    if query.chars().count() as u64 > cfg.max_query_chars {
        return Err("query exceeds the character cap".to_string());
    }
    let urls_value = obj.get("urls").ok_or("urls is required")?;
    let urls_array = urls_value.as_array().ok_or("urls must be an array")?;
    if urls_array.is_empty() || urls_array.len() as u64 > cfg.max_urls {
        return Err("urls count is outside the cap".to_string());
    }
    let mut urls = Vec::with_capacity(urls_array.len());
    for item in urls_array {
        let url = item.as_str().ok_or("each url must be a string")?;
        if url.is_empty() || url.chars().count() > 2048 {
            return Err("url length is outside the cap".to_string());
        }
        urls.push(url.to_string());
    }
    let engine = match obj.get("engine") {
        None | Some(Value::Null) => "chromium".to_string(),
        Some(Value::String(s)) if s == "chromium" || s == "firefox" => s.clone(),
        Some(_) => return Err("engine must be chromium or firefox".to_string()),
    };
    Ok((query.to_string(), urls, engine))
}

// ---------------------------------------------------------------------
// MCP gate: auth, rate limits, connection cap, before the SDK handler

/// Client identity inserted by the gate middleware for the tool
/// handler. Supplied session ids never take this role.
#[derive(Debug, Clone)]
pub struct ClientId(pub String);

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub max_in_flight_per_client: usize,
    pub requests_per_minute_per_client: usize,
    pub max_connections: usize,
}

struct ClientGateState {
    window: VecDeque<Instant>,
    last_flush: Instant,
}

struct ClientGate {
    in_flight: Arc<Semaphore>,
    state: Mutex<ClientGateState>,
}

struct ConnectionLimiterState {
    limit: usize,
    active: usize,
}

struct ConnectionLimiter {
    state: StdMutex<ConnectionLimiterState>,
}

struct ConnectionPermit(Arc<ConnectionLimiter>);

impl ConnectionLimiter {
    fn new(limit: usize) -> Self {
        Self {
            state: StdMutex::new(ConnectionLimiterState {
                limit: limit.max(1),
                active: 0,
            }),
        }
    }

    fn set_limit(&self, limit: usize) {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        state.limit = limit.max(1);
    }

    fn try_acquire(self: &Arc<Self>) -> Option<ConnectionPermit> {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if state.active >= state.limit {
            return None;
        }
        state.active += 1;
        Some(ConnectionPermit(self.clone()))
    }

    fn release(&self) {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        state.active = state.active.saturating_sub(1);
    }
}

impl Drop for ConnectionPermit {
    fn drop(&mut self) {
        self.0.release();
    }
}

pub struct McpState {
    pub store: Arc<RwLock<gatehouse_tokens::TokenStore>>,
    pub flow: Arc<TaskFlow>,
    limits: RwLock<Limits>,
    connections: Arc<ConnectionLimiter>,
    gates: Mutex<HashMap<String, Arc<ClientGate>>>,
    store_path: RwLock<PathBuf>,
    max_body_bytes: usize,
    bind: String,
    require_hash_clients: Vec<String>,
}

impl McpState {
    pub fn new(
        store: Arc<RwLock<gatehouse_tokens::TokenStore>>,
        flow: Arc<TaskFlow>,
        limits: Limits,
        store_path: PathBuf,
        max_body_bytes: usize,
        bind: String,
    ) -> Self {
        Self {
            store,
            flow,
            limits: RwLock::new(limits),
            connections: Arc::new(ConnectionLimiter::new(limits.max_connections.max(1))),
            gates: Mutex::new(HashMap::new()),
            store_path: RwLock::new(store_path),
            max_body_bytes,
            bind,
            require_hash_clients: Vec::new(),
        }
    }

    /// Client ids whose `/mcp` POSTs must carry a valid `bodyHash` head
    /// field; other clients keep the absent-accepted v1 form.
    pub fn with_require_hash_clients(mut self, clients: Vec<String>) -> Self {
        self.require_hash_clients = clients;
        self
    }

    pub async fn update_limits(&self, limits: Limits) {
        let mut current = self.limits.write().await;
        let connections_changed = current.max_connections != limits.max_connections;
        *current = limits;
        if connections_changed {
            self.connections.set_limit(limits.max_connections.max(1));
        }
    }

    /// Swap the shared token store and its flush path together, holding
    /// the store write lock so a concurrent flush sees one consistent pair.
    pub async fn update_store(&self, store: gatehouse_tokens::TokenStore, path: PathBuf) {
        let mut current = self.store.write().await;
        *current = store;
        *self.store_path.write().await = path;
    }

    fn try_acquire_connection(&self) -> Option<ConnectionPermit> {
        self.connections.try_acquire()
    }

    async fn gate_for(&self, client: &str, max_in_flight: usize) -> Arc<ClientGate> {
        let mut gates = self.gates.lock().await;
        gates
            .entry(client.to_string())
            .or_insert_with(|| {
                Arc::new(ClientGate {
                    in_flight: Arc::new(Semaphore::new(max_in_flight.max(1))),
                    state: Mutex::new(ClientGateState {
                        window: VecDeque::new(),
                        last_flush: Instant::now(),
                    }),
                })
            })
            .clone()
    }
}

fn too_many() -> Response {
    let mut resp = Response::new(Body::empty());
    *resp.status_mut() = StatusCode::TOO_MANY_REQUESTS;
    resp.headers_mut()
        .insert(header::RETRY_AFTER, header::HeaderValue::from_static("1"));
    resp
}

/// Fail-closed answer to a `/mcp` bodyHash mismatch, absent required field
/// or malformed value: a JSON-RPC error body carrying only the body length
/// and short forms, with its own `bodyHash` head field over those bytes.
fn hash_error_response(mismatch: webstack_hash::Mismatch) -> Response {
    let text = json!({
        "jsonrpc": "2.0",
        "id": null,
        "error": {
            "code": -32600,
            "message": "hash-mismatch",
            "data": {
                "length": mismatch.body_len,
                "expected": mismatch.expected,
                "actual": mismatch.actual,
            }
        }
    })
    .to_string();
    let bytes = text.into_bytes();
    let digest = webstack_hash::digest(&bytes);
    let mut resp = Response::new(Body::from(bytes));
    *resp.status_mut() = StatusCode::BAD_REQUEST;
    resp.headers_mut().insert(
        header::CONTENT_TYPE,
        header::HeaderValue::from_static("application/json"),
    );
    if let Ok(value) = header::HeaderValue::from_str(&digest) {
        resp.headers_mut().insert(webstack_hash::HEADER, value);
    }
    resp
}

/// Attach `bodyHash` over the exact reply bytes to every `/mcp` response
/// that carries a body; empty status-only replies stay untouched.
async fn seal_mcp_response(response: Response) -> Response {
    let (mut parts, body) = response.into_parts();
    let bytes = match axum::body::to_bytes(body, usize::MAX).await {
        Ok(bytes) => bytes,
        Err(_) => {
            let mut resp = Response::new(Body::empty());
            *resp.status_mut() = StatusCode::INTERNAL_SERVER_ERROR;
            return resp;
        }
    };
    if !bytes.is_empty() {
        let digest = webstack_hash::digest(&bytes);
        if let Ok(value) = header::HeaderValue::from_str(&digest) {
            parts.headers.insert(webstack_hash::HEADER, value);
        }
    }
    Response::from_parts(parts, Body::from(bytes))
}

async fn gate(
    State(state): State<Arc<McpState>>,
    mut req: Request,
    next: Next,
) -> Response {
    if req.method() != axum::http::Method::POST {
        let mut resp = Response::new(Body::empty());
        *resp.status_mut() = StatusCode::METHOD_NOT_ALLOWED;
        return resp;
    }
    if state.flow.stopping() {
        let mut resp = Response::new(Body::empty());
        *resp.status_mut() = StatusCode::SERVICE_UNAVAILABLE;
        return resp;
    }
    let Some(connection_permit) = state.try_acquire_connection() else {
        return too_many();
    };
    let _connection_permit = connection_permit;
    let token = req
        .headers()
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
    let Some(client) = client else {
        let mut resp = Response::new(Body::empty());
        *resp.status_mut() = StatusCode::UNAUTHORIZED;
        resp.headers_mut()
            .insert(header::WWW_AUTHENTICATE, header::HeaderValue::from_static("Bearer"));
        return resp;
    };
    let limits = *state.limits.read().await;
    let gate = state.gate_for(&client, limits.max_in_flight_per_client).await;
    let in_flight = match gate.in_flight.clone().try_acquire_owned() {
        Ok(p) => p,
        Err(_) => return too_many(),
    };
    let _in_flight = in_flight;
    let should_flush = {
        let mut gate_state = gate.state.lock().await;
        let cutoff = Instant::now() - Duration::from_secs(60);
        while gate_state.window.front().is_some_and(|t| *t < cutoff) {
            gate_state.window.pop_front();
        }
        if gate_state.window.len() >= limits.requests_per_minute_per_client {
            return too_many();
        }
        gate_state.window.push_back(Instant::now());
        let flush = gate_state.last_flush.elapsed() >= Duration::from_secs(60);
        if flush {
            gate_state.last_flush = Instant::now();
        }
        flush
    };
    // Record last use in memory; flush the merged store at most once
    // a minute per client. A flush failure never stops a call.
    {
        let stamp = now_iso();
        let mut store = state.store.write().await;
        if let Some(entry) = store.tokens.iter_mut().find(|e| e.client == client) {
            entry.last_used_at = Some(stamp);
        }
    }
    if should_flush {
        flush_last_used(&state).await;
    }
    let require_hash = state.require_hash_clients.iter().any(|id| id == &client);
    req.extensions_mut().insert(ClientId(client));
    // Spec 03 lets the client omit Accept; rmcp answers 406 without
    // one, so a missing header defaults to JSON here in the gate.
    if !req.headers().contains_key(header::ACCEPT) {
        req.headers_mut().insert(
            header::ACCEPT,
            header::HeaderValue::from_static("application/json, text/event-stream"),
        );
    }
    // Verify a carried bodyHash over the exact received bytes before the
    // rmcp handler parses them. Clients configured strict must carry one;
    // other clients keep the absent-accepted v1 form, but a present wrong
    // or malformed field always fails closed.
    let (parts, body) = req.into_parts();
    let bytes = match axum::body::to_bytes(body, state.max_body_bytes).await {
        Ok(bytes) => bytes,
        Err(_) => {
            let mut resp = Response::new(Body::empty());
            *resp.status_mut() = StatusCode::PAYLOAD_TOO_LARGE;
            return resp;
        }
    };
    match parts.headers.get(webstack_hash::HEADER) {
        Some(value) => {
            let given = value.to_str().unwrap_or("");
            if let Err(mismatch) = webstack_hash::verify(&bytes, given) {
                return hash_error_response(mismatch);
            }
        }
        None if require_hash => {
            if let Err(mismatch) = webstack_hash::verify(&bytes, "") {
                return hash_error_response(mismatch);
            }
        }
        None => {}
    }
    let req = Request::from_parts(parts, Body::from(bytes));
    let response = next.run(req).await;
    seal_mcp_response(response).await
}

async fn flush_last_used(state: &Arc<McpState>) {
    let (memory, path) = {
        let store = state.store.read().await;
        let path = state.store_path.read().await.clone();
        (store.clone(), path)
    };
    if let Err(e) = gatehouse_tokens::apply_last_used(&path, &memory) {
        state.flow.log_warn("token store flush failed", &e);
    }
}

/// Flush the in-memory last-used stamps merged into the file store.
/// Used at stop and by the per-minute flush in the gate.
pub async fn flush_store_last_used(state: &Arc<McpState>) {
    flush_last_used(state).await;
}

// ---------------------------------------------------------------------
// rmcp handler

#[derive(Clone)]
struct GatehouseHandler {
    flow: Arc<TaskFlow>,
}

fn client_of(
    context: &rmcp::service::RequestContext<rmcp::RoleServer>,
) -> Option<String> {
    let parts = context
        .extensions
        .get::<axum::http::request::Parts>()?;
    parts.extensions.get::<ClientId>().map(|c| c.0.clone())
}

fn tool_result(reply: ToolReply) -> rmcp::model::CallToolResult {
    match reply {
        ToolReply::Success(value) => {
            rmcp::model::CallToolResult::success(vec![rmcp::model::ContentBlock::text(
                value.to_string(),
            )])
        }
        ToolReply::Error { code, message, details } => {
            let mut error = json!({"code": code, "message": message});
            if let Some(details) = details {
                error["details"] = details;
            }
            let text = json!({"error": error}).to_string();
            rmcp::model::CallToolResult::error(vec![rmcp::model::ContentBlock::text(text)])
        }
    }
}

impl rmcp::ServerHandler for GatehouseHandler {
    fn get_info(&self) -> rmcp::model::InitializeResult {
        let mut info = rmcp::model::InitializeResult::new(
            rmcp::model::ServerCapabilities::builder().enable_tools().build(),
        );
        info.protocol_version = rmcp::model::ProtocolVersion::V_2025_06_18;
        info.server_info =
            rmcp::model::Implementation::new("gatehouse", env!("CARGO_PKG_VERSION"));
        info
    }

    fn supported_protocol_versions(&self) -> Cow<'static, [rmcp::model::ProtocolVersion]> {
        Cow::Borrowed(rmcp::model::ProtocolVersion::known_up_to(
            &rmcp::model::ProtocolVersion::V_2025_06_18,
        ))
    }

    async fn list_tools(
        &self,
        _request: Option<rmcp::model::PaginatedRequestParams>,
        _context: rmcp::service::RequestContext<rmcp::RoleServer>,
    ) -> Result<rmcp::model::ListToolsResult, rmcp::ErrorData> {
        let schemas = tool_schemas();
        let tools = schemas
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|tool| {
                        let name = tool.get("name")?.as_str()?;
                        let description = tool.get("description")?.as_str()?;
                        let schema = tool.get("inputSchema")?.as_object()?.clone();
                        Some(rmcp::model::Tool::new(
                            name.to_string(),
                            description.to_string(),
                            schema,
                        ))
                    })
                    .collect()
            })
            .unwrap_or_default();
        Ok(rmcp::model::ListToolsResult {
            tools,
            meta: None,
            next_cursor: None,
            cache_scope: None,
            result_type: None,
            ttl_ms: None,
        })
    }

    async fn call_tool(
        &self,
        request: rmcp::model::CallToolRequestParams,
        context: rmcp::service::RequestContext<rmcp::RoleServer>,
    ) -> Result<rmcp::model::CallToolResponse, rmcp::ErrorData> {
        let name = request.name.to_string();
        if name != "ask" && name != "result" {
            return Err(rmcp::ErrorData::invalid_params(
                format!("unknown tool {name}"),
                None,
            ));
        }
        let Some(client) = client_of(&context) else {
            return Ok(tool_result(ToolReply::error(
                "internal",
                "unauthorized",
                None,
            ))
            .into());
        };
        let args = match &request.arguments {
            Some(map) => Value::Object(map.clone()),
            None => Value::Null,
        };
        let reply = if name == "ask" {
            self.flow.ask(&client, &args).await
        } else {
            self.flow.result(&client, &args).await
        };
        Ok(tool_result(reply).into())
    }
}

/// Build the MCP router: bearer check, body cap, bodyHash carrier, and
/// rate limits run in the gate middleware before the rmcp handler.
pub fn router(state: Arc<McpState>) -> Router {
    use rmcp::transport::streamable_http_server::{
        session::never::NeverSessionManager, StreamableHttpServerConfig, StreamableHttpService,
    };
    let mut config = StreamableHttpServerConfig::default()
        .with_json_response(true)
        .with_max_request_body_bytes(state.max_body_bytes);
    config.legacy_session_mode = false;
    let bind_host = state.bind.trim_start_matches('[').trim_end_matches(']');
    if !matches!(bind_host, "127.0.0.1" | "::1" | "localhost") {
        // A non-loopback bind is the operator's remote-client choice;
        // the SDK loopback host allowlist would refuse it outright.
        config = config.disable_allowed_hosts();
    }
    let flow = state.flow.clone();
    let service = StreamableHttpService::new(
        move || Ok(GatehouseHandler { flow: flow.clone() }),
        Arc::new(NeverSessionManager::default()),
        config,
    );
    Router::new()
        .nest_service("/mcp", service)
        .layer(from_fn_with_state(state, gate))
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap as StdHashMap;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::{TcpListener, TcpStream};

    #[derive(Debug, Clone, Copy, PartialEq)]
    enum Mode {
        DoneNow,
        RunningUntilFlip,
        HostDenied,
        Busy,
        UnknownClient,
        GetFail,
    }

    #[derive(Default)]
    struct FakeState {
        mode: Option<Mode>,
        flipped: bool,
        clients: StdHashMap<String, String>,
        cancelled: HashSet<String>,
    }

    fn fake_record(client: &str, task_id: &str, outcome: &str) -> Value {
        json!({
            "v": 1, "taskId": task_id, "client": client, "outcome": outcome,
            "reason": null, "answer": "yes", "quotes": [],
            "sources": [{"url": "https://example.com/", "finalUrl": "https://example.com/",
                          "redirects": [], "status": 200}],
            "warnings": [], "partial": false,
            "createdAt": "2026-01-01T00:00:00.000Z", "elapsedMs": 5
        })
    }

    fn fake_reply(state: &FakeState, method: &str, path: &str, body: &Value) -> (u16, Value) {
        let mode = state.mode.unwrap_or(Mode::DoneNow);
        let done = mode == Mode::DoneNow || (mode == Mode::RunningUntilFlip && state.flipped);
        if method == "POST" && path == "/v1/tasks" {
            let task_id = body.get("taskId").and_then(Value::as_str).unwrap_or("").to_string();
            return match mode {
                Mode::HostDenied => (403, json!({"ok": false, "error": {"code": "host_denied", "message": "denied", "details": {"deniedHosts": ["bad.example"]}}})),
                Mode::UnknownClient => (403, json!({"ok": false, "error": {"code": "unknown_client", "message": "unknown"}})),
                Mode::Busy => (429, json!({"ok": false, "error": {"code": "busy", "message": "full", "details": {"reason": "queue_full", "retryAfterMs": 5000}}})),
                _ => (202, json!({"ok": true, "data": {"taskId": task_id, "state": "queued", "queuedAt": "2026-01-01T00:00:00.000Z"}})),
            };
        }
        if method == "POST" && path.ends_with("/cancel") {
            let task_id = path.trim_start_matches("/v1/tasks/").trim_end_matches("/cancel").to_string();
            return if done {
                (200, json!({"ok": true, "data": {"taskId": task_id, "state": "done"}}))
            } else {
                (200, json!({"ok": true, "data": {"taskId": task_id, "state": "running"}}))
            };
        }
        if method == "GET" && path.starts_with("/v1/tasks/") {
            if mode == Mode::GetFail {
                return (500, json!({"ok": false, "error": {"code": "internal", "message": "boom"}}));
            }
            let task_id = path.trim_start_matches("/v1/tasks/").to_string();
            let Some(client) = state.clients.get(&task_id) else {
                return (404, json!({"ok": false, "error": {"code": "not_found", "message": "nope"}}));
            };
            if !done {
                return (200, json!({"ok": true, "data": {"taskId": task_id, "state": "running", "record": null}}));
            }
            let outcome = if state.cancelled.contains(&task_id) { "cancelled" } else { "answered" };
            return (200, json!({"ok": true, "data": {"taskId": task_id, "state": "done", "record": fake_record(client, &task_id, outcome)}}));
        }
        (404, json!({"ok": false, "error": {"code": "not_found", "message": "nope"}}))
    }

    async fn read_request(stream: &mut tokio::net::TcpStream) -> (String, String, Value) {
        let mut buf: Vec<u8> = Vec::new();
        let mut chunk = [0u8; 4096];
        let header_end = loop {
            let n = stream.read(&mut chunk).await.unwrap_or(0);
            if n == 0 {
                break buf.len();
            }
            buf.extend_from_slice(&chunk[..n]);
            if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                break pos + 4;
            }
        };
        let head = String::from_utf8_lossy(&buf[..header_end.min(buf.len())]).into_owned();
        let mut lines = head.lines();
        let first = lines.next().unwrap_or("");
        let mut parts = first.split_whitespace();
        let method = parts.next().unwrap_or("").to_string();
        let path = parts.next().unwrap_or("/").to_string();
        let len: usize = head
            .lines()
            .find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse().unwrap_or(0)))
            .unwrap_or(0);
        while buf.len() < header_end + len {
            let n = stream.read(&mut chunk).await.unwrap_or(0);
            if n == 0 {
                break;
            }
            buf.extend_from_slice(&chunk[..n]);
        }
        let body_text = String::from_utf8_lossy(&buf[header_end.min(buf.len())..]).into_owned();
        let body: Value = serde_json::from_str(&body_text).unwrap_or(Value::Null);
        (method, path, body)
    }

    async fn start_fake(mode: Mode, dir: &std::path::Path) -> (Arc<Mutex<FakeState>>, PathBuf) {
        let state = Arc::new(Mutex::new(FakeState { mode: Some(mode), ..Default::default() }));
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let endpoint = dir.join("endpoint.json");
        std::fs::write(
            &endpoint,
            format!(r#"{{"v":1,"pid":1,"port":{port},"token":"unused","started":"2026-01-01T00:00:00.000Z"}}"#),
        )
        .unwrap();
        let shared = state.clone();
        tokio::spawn(async move {
            loop {
                let Ok((mut stream, _)) = listener.accept().await else {
                    break;
                };
                let shared = shared.clone();
                tokio::spawn(async move {
                    let (method, path, body) = read_request(&mut stream).await;
                    let (status, value) = {
                        let mut guard = shared.lock().await;
                        if method == "POST" && path == "/v1/tasks" {
                            if let Some(id) = body.get("taskId").and_then(Value::as_str) {
                                guard.clients.insert(
                                    id.to_string(),
                                    body.get("client").and_then(Value::as_str).unwrap_or("").to_string(),
                                );
                            }
                        }
                        if method == "POST" && path.ends_with("/cancel") {
                            let id = path.trim_start_matches("/v1/tasks/").trim_end_matches("/cancel").to_string();
                            guard.cancelled.insert(id);
                        }
                        fake_reply(&guard, &method, &path, &body)
                    };
                    let text = value.to_string();
                    let _ = stream
                        .write_all(format!("HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}", text.len()).as_bytes())
                        .await;
                });
            }
        });
        (state, endpoint)
    }

    async fn make_flow_inner(
        mode: Mode,
        tag: &str,
        with_logger: bool,
    ) -> (Arc<TaskFlow>, Arc<Mutex<FakeState>>, PathBuf) {
        let dir = std::env::temp_dir().join(format!("gatehouse-mcp-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (fake, endpoint) = start_fake(mode, &dir).await;
        let logger = if with_logger {
            Some(Arc::new(
                Logger::new(&dir.join("gatehouse.log"), 1_048_576).unwrap(),
            ))
        } else {
            None
        };
        let cfg = FlowConfig {
            ask_wait_ms: 300,
            poll_ms: 20,
            deadline_ms: 60_000,
            body_bytes: 4_194_304,
            answer_tokens: 512,
            max_urls: 5,
            max_query_chars: 2000,
            max_records: 100,
            retention_ms: 60_000,
            results_max: 512,
            records_path: dir.join("tasks.json"),
        };
        let flow = Arc::new(TaskFlow::new(
            cfg,
            Arc::new(RwLock::new(RecordsFile::default())),
            gatehouse_forward::ForwardClient::new(endpoint),
            logger,
        ));
        (flow, fake, dir)
    }

    async fn make_flow(mode: Mode, tag: &str) -> (Arc<TaskFlow>, Arc<Mutex<FakeState>>, PathBuf) {
        make_flow_inner(mode, tag, false).await
    }

    async fn make_flow_logged(
        mode: Mode,
        tag: &str,
    ) -> (Arc<TaskFlow>, Arc<Mutex<FakeState>>, PathBuf) {
        make_flow_inner(mode, tag, true).await
    }

    fn ask_args() -> Value {
        json!({"query": "what?", "urls": ["https://example.com/"]})
    }

    fn error_code(reply: &ToolReply) -> (&str, Option<Value>) {
        match reply {
            ToolReply::Error { code, details, .. } => (code.as_str(), details.clone()),
            ToolReply::Success(v) => panic!("expected error, got success {v}"),
        }
    }

    async fn wait_done(flow: &TaskFlow, task_id: &str) {
        for _ in 0..150 {
            {
                let records = flow.records.read().await;
                if records.record(task_id).map(|r| r.state.as_str()) == Some("done") {
                    return;
                }
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("task {task_id} never reached done");
    }

    #[tokio::test]
    async fn ask_returns_record_once_then_consumed() {
        let (flow, _fake, dir) = make_flow(Mode::DoneNow, "done").await;
        assert_eq!(error_code(&flow.ask("local", &json!({"query": "q", "urls": []})).await).0, "invalid");
        assert_eq!(
            error_code(&flow.ask("local", &json!({"query": "q", "urls": ["https://x.example/"], "extra": 1})).await).0,
            "invalid"
        );
        assert_eq!(
            error_code(&flow.ask("local", &json!({"query": "q", "urls": ["https://x.example/"], "engine": "safari"})).await).0,
            "invalid"
        );
        let reply = flow.ask("local", &ask_args()).await;
        let ToolReply::Success(record) = reply else {
            panic!("ask reply {reply:?}");
        };
        assert_eq!(record.get("outcome").and_then(Value::as_str), Some("answered"));
        let task_id = record.get("taskId").and_then(Value::as_str).unwrap().to_string();
        let again = flow.result("local", &json!({"taskId": task_id})).await;
        let (code, details) = error_code(&again);
        assert_eq!(code, "not_found");
        assert_eq!(details.unwrap().get("reason").and_then(Value::as_str), Some("consumed"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn ask_running_background_caches_for_result() {
        let (flow, fake, dir) = make_flow(Mode::RunningUntilFlip, "bg").await;
        let reply = flow.ask("local", &ask_args()).await;
        let ToolReply::Success(state) = reply else {
            panic!("ask reply {reply:?}");
        };
        assert_eq!(state.get("state").and_then(Value::as_str), Some("running"));
        let task_id = state.get("taskId").and_then(Value::as_str).unwrap().to_string();
        let running = flow.result("local", &json!({"taskId": task_id.clone()})).await;
        assert!(matches!(running, ToolReply::Success(_)));
        fake.lock().await.flipped = true;
        wait_done(&flow, &task_id).await;
        // Another client cannot read the cached record.
        let other = flow.result("proj-b", &json!({"taskId": task_id.clone()})).await;
        assert_eq!(error_code(&other).0, "not_found");
        let got = flow.result("local", &json!({"taskId": task_id.clone()})).await;
        let ToolReply::Success(record) = got else {
            panic!("result reply {got:?}");
        };
        assert_eq!(record.get("outcome").and_then(Value::as_str), Some("answered"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn admission_mapping_host_denied_and_busy() {
        let (flow, _fake, dir) = make_flow(Mode::HostDenied, "denied").await;
        let reply = flow.ask("local", &ask_args()).await;
        let (code, details) = error_code(&reply);
        assert_eq!(code, "host_denied");
        assert!(details.unwrap().get("deniedHosts").is_some());
        let _ = std::fs::remove_dir_all(dir);

        let (flow, _fake, dir) = make_flow(Mode::Busy, "busy").await;
        let reply = flow.ask("local", &ask_args()).await;
        let (code, details) = error_code(&reply);
        assert_eq!(code, "busy");
        assert_eq!(details.unwrap().get("retryAfterMs").and_then(Value::as_u64), Some(5000));
        let _ = std::fs::remove_dir_all(dir);

        let (flow, _fake, dir) = make_flow(Mode::UnknownClient, "unknown").await;
        let reply = flow.ask("ghost", &ask_args()).await;
        assert_eq!(error_code(&reply).0, "internal");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn cancel_pending_then_cancelled_record() {
        let (flow, fake, dir) = make_flow(Mode::RunningUntilFlip, "cancel").await;
        let reply = flow.ask("local", &ask_args()).await;
        let ToolReply::Success(state) = reply else {
            panic!("ask reply {reply:?}");
        };
        let task_id = state.get("taskId").and_then(Value::as_str).unwrap().to_string();
        assert_eq!(flow.cancel(&task_id).await, CancelFlowOutcome::CancelPending);
        {
            let records = flow.records.read().await;
            assert!(records.record(&task_id).unwrap().cancel_requested);
        }
        fake.lock().await.flipped = true;
        wait_done(&flow, &task_id).await;
        let got = flow.result("local", &json!({"taskId": task_id.clone()})).await;
        let ToolReply::Success(record) = got else {
            panic!("result reply {got:?}");
        };
        assert_eq!(record.get("outcome").and_then(Value::as_str), Some("cancelled"));
        assert_eq!(flow.cancel(&task_id).await, CancelFlowOutcome::DoneConflict);
        assert_eq!(flow.cancel("nosuchtask1").await, CancelFlowOutcome::NotFound);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn cancel_queued_caches_unread_record() {
        let (flow, _fake, dir) = make_flow(Mode::DoneNow, "cancelq").await;
        let task_id = "task-queued-1".to_string();
        flow.save_record(TaskRecord {
            task_id: task_id.clone(),
            client: "local".to_string(),
            state: "queued".to_string(),
            outcome: None,
            reason: None,
            created_at: now_iso(),
            updated_at: now_iso(),
            cancel_requested: false,
            read: false,
        })
        .await;
        let envelope = json!({"v": 1, "taskId": task_id, "client": "local", "query": "q",
            "urls": ["https://example.com/"], "engine": "chromium",
            "budget": {"bodyBytes": 4194304, "answerTokens": 512},
            "deadlineMs": 60000, "schema": "record-v1", "createdAt": now_iso()});
        assert!(matches!(
            flow.forward.submit(&envelope).await,
            gatehouse_forward::SubmitOutcome::Accepted { .. }
        ));
        assert_eq!(flow.cancel(&task_id).await, CancelFlowOutcome::Cancelled);
        let got = flow.result("local", &json!({"taskId": task_id})).await;
        let ToolReply::Success(record) = got else {
            panic!("result reply {got:?}");
        };
        assert_eq!(record.get("outcome").and_then(Value::as_str), Some("cancelled"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    async fn raw_http(
        port: u16,
        method: &str,
        token: Option<&str>,
        body: Option<&str>,
    ) -> (u16, String, String) {
        raw_http_with_hash(port, method, token, body, None).await
    }

    async fn raw_http_with_hash(
        port: u16,
        method: &str,
        token: Option<&str>,
        body: Option<&str>,
        body_hash: Option<&str>,
    ) -> (u16, String, String) {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        let mut request = format!("{method} /mcp HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n");
        if let Some(t) = token {
            request.push_str(&format!("Authorization: Bearer {t}\r\n"));
        }
        if let Some(h) = body_hash {
            request.push_str(&format!("bodyHash: {h}\r\n"));
        }
        if let Some(b) = body {
            request.push_str(&format!("Content-Type: application/json\r\nContent-Length: {}\r\n", b.len()));
        }
        request.push_str("\r\n");
        if let Some(b) = body {
            request.push_str(b);
        }
        stream.write_all(request.as_bytes()).await.unwrap();
        let mut buf: Vec<u8> = Vec::new();
        let mut chunk = [0u8; 8192];
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let tmp = tokio::time::timeout(
                Duration::from_secs(2),
                stream.read(&mut chunk),
            )
            .await;
            match tmp {
                Ok(Ok(0)) | Err(_) => break,
                Ok(Ok(n)) => buf.extend_from_slice(&chunk[..n]),
                Ok(Err(_)) => break,
            }
            let text = String::from_utf8_lossy(&buf).into_owned();
            if let Some(pos) = text.find("\r\n\r\n") {
                let len: usize = text[..pos]
                    .lines()
                    .find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse().unwrap_or(0)))
                    .unwrap_or(0);
                if buf.len() >= pos + 4 + len {
                    break;
                }
            }
            if Instant::now() > deadline {
                break;
            }
        }
        let text = String::from_utf8_lossy(&buf).into_owned();
        let status: u16 = text.split_whitespace().nth(1).unwrap_or("0").parse().unwrap_or(0);
        let (head, body_text) = match text.find("\r\n\r\n") {
            Some(pos) => (text[..pos].to_string(), text[pos + 4..].to_string()),
            None => (text.clone(), String::new()),
        };
        (status, head, body_text)
    }

    fn response_header(head: &str, name: &str) -> Option<String> {
        head.lines().skip(1).find_map(|line| {
            let (key, value) = line.split_once(':')?;
            key.trim()
                .eq_ignore_ascii_case(name)
                .then(|| value.trim().to_string())
        })
    }

    #[tokio::test]
    async fn mcp_body_hash_carrier_strict_for_configured_client() {
        let (flow, _fake, dir) = make_flow(Mode::DoneNow, "mcphash").await;
        let mut store = gatehouse_tokens::TokenStore::default();
        let (raw_local, _) = store.mint_new("local", "test", "2026-01-01T00:00:00.000Z").unwrap();
        let (raw_relay, _) = store.mint_new("relay", "test", "2026-01-01T00:00:00.000Z").unwrap();
        let state = Arc::new(
            McpState::new(
                Arc::new(RwLock::new(store)),
                flow,
                Limits { max_in_flight_per_client: 4, requests_per_minute_per_client: 10, max_connections: 64 },
                dir.join("tokens.json"),
                32768,
                "127.0.0.1".to_string(),
            )
            .with_require_hash_clients(vec!["relay".to_string()]),
        );
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = tokio::spawn(async move {
            let _ = axum::serve(listener, router(state)).await;
        });

        let ping = r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#;
        let ping_hash = webstack_hash::digest(ping.as_bytes());
        let ping_short = &ping_hash[..15];

        // Relay client: missing field refused before the rmcp handler.
        let (status, head, body) =
            raw_http_with_hash(port, "POST", Some(&raw_relay), Some(ping), None).await;
        assert_eq!(status, 400, "{body}");
        assert!(body.contains("\"code\":-32600"), "{body}");
        assert!(body.contains("\"message\":\"hash-mismatch\""), "{body}");
        assert!(body.contains("\"expected\":\"invalid\""), "{body}");
        assert!(body.contains(&format!("\"actual\":\"{ping_short}\"")), "{body}");
        assert_eq!(
            response_header(&head, "bodyHash").as_deref(),
            Some(webstack_hash::digest(body.as_bytes()).as_str())
        );

        // Relay client: correct field passes and the reply verifies.
        let (status, head, body) =
            raw_http_with_hash(port, "POST", Some(&raw_relay), Some(ping), Some(&ping_hash)).await;
        assert_eq!(status, 200, "{body}");
        assert!(body.contains("\"result\":{}"), "{body}");
        assert_eq!(
            response_header(&head, "bodyHash").as_deref(),
            Some(webstack_hash::digest(body.as_bytes()).as_str())
        );

        // Relay client: tampered body with the original field refused.
        let tampered = r#"{"jsonrpc":"2.0","id":1,"method":"pings"}"#;
        let (status, head, body) =
            raw_http_with_hash(port, "POST", Some(&raw_relay), Some(tampered), Some(&ping_hash)).await;
        assert_eq!(status, 400, "{body}");
        assert!(body.contains(&format!("\"length\":{}", tampered.len())), "{body}");
        assert!(body.contains(&format!("\"expected\":\"{ping_short}\"")), "{body}");
        assert!(body.contains(&format!("\"actual\":\"{}\"", &webstack_hash::digest(tampered.as_bytes())[..15])), "{body}");
        assert_eq!(
            response_header(&head, "bodyHash").as_deref(),
            Some(webstack_hash::digest(body.as_bytes()).as_str())
        );

        // Relay client: malformed and wrong values fail closed.
        let (status, _, body) =
            raw_http_with_hash(port, "POST", Some(&raw_relay), Some(ping), Some("not-a-hash")).await;
        assert_eq!(status, 400, "{body}");
        assert!(body.contains("\"expected\":\"invalid\""), "{body}");
        let wrong = format!("blake3:{}", "0".repeat(64));
        let (status, _, body) =
            raw_http_with_hash(port, "POST", Some(&raw_relay), Some(ping), Some(&wrong)).await;
        assert_eq!(status, 400, "{body}");
        assert!(body.contains("\"expected\":\"blake3:00000000\""), "{body}");

        // Relay client: tool success and tool error replies both carry a
        // verifying head field; empty 202 notification stays empty.
        let ask = r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"ask","arguments":{"query":"q","urls":["https://example.com/"]}}}"#;
        let ask_hash = webstack_hash::digest(ask.as_bytes());
        let (status, head, body) =
            raw_http_with_hash(port, "POST", Some(&raw_relay), Some(ask), Some(&ask_hash)).await;
        assert_eq!(status, 200, "{body}");
        assert!(body.contains("\"isError\":false"), "{body}");
        assert_eq!(
            response_header(&head, "bodyHash").as_deref(),
            Some(webstack_hash::digest(body.as_bytes()).as_str())
        );
        let bad = r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"ask","arguments":{"query":"q","urls":[]}}}"#;
        let bad_hash = webstack_hash::digest(bad.as_bytes());
        let (status, head, body) =
            raw_http_with_hash(port, "POST", Some(&raw_relay), Some(bad), Some(&bad_hash)).await;
        assert_eq!(status, 200, "{body}");
        assert!(body.contains("\"isError\":true"), "{body}");
        assert_eq!(
            response_header(&head, "bodyHash").as_deref(),
            Some(webstack_hash::digest(body.as_bytes()).as_str())
        );
        let note = r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#;
        let note_hash = webstack_hash::digest(note.as_bytes());
        let (status, head, body) =
            raw_http_with_hash(port, "POST", Some(&raw_relay), Some(note), Some(&note_hash)).await;
        assert_eq!(status, 202, "{body}");
        assert!(body.is_empty());
        assert!(response_header(&head, "bodyHash").is_none(), "{head}");

        // Non-relay client: absent field stays accepted (direct shim path),
        // but a present wrong field still fails closed.
        let (status, head, body) =
            raw_http_with_hash(port, "POST", Some(&raw_local), Some(ping), None).await;
        assert_eq!(status, 200, "{body}");
        assert!(body.contains("\"result\":{}"), "{body}");
        assert_eq!(
            response_header(&head, "bodyHash").as_deref(),
            Some(webstack_hash::digest(body.as_bytes()).as_str())
        );
        let (status, _, body) =
            raw_http_with_hash(port, "POST", Some(&raw_local), Some(ping), Some(&wrong)).await;
        assert_eq!(status, 400, "{body}");
        assert!(body.contains("\"message\":\"hash-mismatch\""), "{body}");
        let (status, head, body) =
            raw_http_with_hash(port, "POST", Some(&raw_local), Some(note), None).await;
        assert_eq!(status, 202, "{body}");
        assert!(body.is_empty());
        assert!(response_header(&head, "bodyHash").is_none(), "{head}");

        server.abort();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn http_surface_auth_schemas_and_limits() {
        let (flow, _fake, dir) = make_flow(Mode::DoneNow, "http").await;
        let mut store = gatehouse_tokens::TokenStore::default();
        let (raw_a, _) = store.mint_new("local", "test", "2026-01-01T00:00:00.000Z").unwrap();
        let (raw_b, _) = store.mint_new("proj-b", "test", "2026-01-01T00:00:00.000Z").unwrap();
        let state = Arc::new(McpState::new(
            Arc::new(RwLock::new(store)),
            flow,
            Limits { max_in_flight_per_client: 4, requests_per_minute_per_client: 10, max_connections: 64 },
            dir.join("tokens.json"),
            32768,
            "127.0.0.1".to_string(),
        ));
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = tokio::spawn(async move {
            let _ = axum::serve(listener, router(state)).await;
        });

        let (status, head, body) = raw_http(port, "POST", None, Some(r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#)).await;
        assert_eq!(status, 401);
        assert!(head.to_ascii_lowercase().contains("www-authenticate: bearer"), "{head}");
        assert!(body.is_empty());
        assert!(response_header(&head, "bodyHash").is_none(), "{head}");

        let (status, _, _) = raw_http(port, "GET", Some(&raw_a), None).await;
        assert_eq!(status, 405);
        let (status, _, _) = raw_http(port, "DELETE", Some(&raw_a), None).await;
        assert_eq!(status, 405);

        let init = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26","capabilities":{},"clientInfo":{"name":"probe","version":"0"}}}"#;
        let (status, head, body) = raw_http(port, "POST", Some(&raw_a), Some(init)).await;
        assert_eq!(status, 200);
        assert!(!head.to_ascii_lowercase().contains("mcp-session-id"), "stateless: no session id: {head}");
        assert!(body.contains("\"protocolVersion\":\"2025-03-26\""), "{body}");
        assert!(body.contains("\"name\":\"gatehouse\""), "{body}");
        let version_field = format!("\"version\":\"{}\"", env!("CARGO_PKG_VERSION"));
        assert!(body.contains(&version_field), "{body}");

        let init_new = r#"{"jsonrpc":"2.0","id":2,"method":"initialize","params":{"protocolVersion":"2099-01-01","capabilities":{},"clientInfo":{"name":"probe","version":"0"}}}"#;
        let (_, _, body) = raw_http(port, "POST", Some(&raw_a), Some(init_new)).await;
        assert!(body.contains("\"protocolVersion\":\"2025-06-18\""), "unsupported version falls back to latest: {body}");

        let (_, _, body) = raw_http(port, "POST", Some(&raw_a), Some(r#"{"jsonrpc":"2.0","id":3,"method":"tools/list"}"#)).await;
        assert!(body.contains("\"name\":\"ask\"") && body.contains("\"name\":\"result\""), "{body}");

        let (_, _, body) = raw_http(port, "POST", Some(&raw_a), Some(r#"{"jsonrpc":"2.0","id":4,"method":"ping"}"#)).await;
        assert!(body.contains("\"result\":{}"), "{body}");

        let (_, _, body) = raw_http(port, "POST", Some(&raw_a), Some(r#"{"jsonrpc":"2.0","id":5,"method":"bogus"}"#)).await;
        assert!(body.contains("\"code\":-32601"), "unknown method: {body}");

        let (_, _, body) = raw_http(port, "POST", Some(&raw_a), Some(r#"{"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"nope","arguments":{}}}"#)).await;
        assert!(body.contains("\"code\":-32602"), "unknown tool: {body}");

        let bad_call = r#"{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"ask","arguments":{"query":"q","urls":[]}}}"#;
        let (_, _, body) = raw_http(port, "POST", Some(&raw_a), Some(bad_call)).await;
        assert!(body.contains("\"isError\":true") && body.contains("invalid"), "schema fail is a tool error: {body}");

        let good_call = r#"{"jsonrpc":"2.0","id":8,"method":"tools/call","params":{"name":"ask","arguments":{"query":"q","urls":["https://example.com/"]}}}"#;
        let (_, _, body) = raw_http(port, "POST", Some(&raw_a), Some(good_call)).await;
        assert!(body.contains("\"isError\":false") && body.contains("answered"), "{body}");

        let (status, _, body) = raw_http(port, "POST", Some(&raw_a), Some(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#)).await;
        assert_eq!(status, 202, "{body}");

        // Rate limit is per client: proj-b gets ten accepted pings,
        // the eleventh is 429 before JSON-RPC handling.
        let ping = r#"{"jsonrpc":"2.0","id":9,"method":"ping"}"#;
        for i in 0..10 {
            let (status, _, _) = raw_http(port, "POST", Some(&raw_b), Some(ping)).await;
            assert_eq!(status, 200, "ping {i} must pass");
        }
        let (status, head, body) = raw_http(port, "POST", Some(&raw_b), Some(ping)).await;
        assert_eq!(status, 429);
        assert!(body.is_empty());
        assert!(response_header(&head, "bodyHash").is_none(), "{head}");

        server.abort();
        let _ = std::fs::remove_dir_all(&dir);
    }

    async fn submit_running(flow: &Arc<TaskFlow>, task_id: &str) {
        let now = now_iso();
        flow.save_record(TaskRecord {
            task_id: task_id.to_string(),
            client: "local".to_string(),
            state: "running".to_string(),
            outcome: None,
            reason: None,
            created_at: now.clone(),
            updated_at: now,
            cancel_requested: false,
            read: false,
        })
        .await;
        let envelope = json!({
            "v": 1, "taskId": task_id, "client": "local", "query": "q",
            "urls": ["https://example.com/"], "engine": "chromium",
            "budget": {"bodyBytes": 4194304, "answerTokens": 512},
            "deadlineMs": 60000, "schema": "record-v1", "createdAt": now_iso()
        });
        assert!(matches!(
            flow.forward.submit(&envelope).await,
            gatehouse_forward::SubmitOutcome::Accepted { .. }
        ));
    }

    #[tokio::test]
    async fn result_background_race_returns_once_no_resurrection_no_lost() {
        let (flow, _fake, dir) = make_flow(Mode::DoneNow, "race").await;
        let cfg = flow.config().await;
        for i in 0..40 {
            let task_id = format!("race-{i:04}-abcd");
            submit_running(&flow, &task_id).await;
            let barrier = Arc::new(tokio::sync::Barrier::new(2));
            let flow_result = flow.clone();
            let tid_result = task_id.clone();
            let b_result = barrier.clone();
            let result_task = tokio::spawn(async move {
                b_result.wait().await;
                flow_result
                    .result("local", &json!({"taskId": tid_result}))
                    .await
            });
            let flow_bg = flow.clone();
            let tid_bg = task_id.clone();
            let record = fake_record("local", &task_id, "answered");
            let bg_task = tokio::spawn(async move {
                barrier.wait().await;
                flow_bg
                    .finish_record(&tid_bg, "local", record, false)
                    .await
            });
            let reply = result_task.await.unwrap();
            let _ = bg_task.await.unwrap();
            let ToolReply::Success(record) = reply else {
                panic!("iteration {i}: result must return the record once: {reply:?}");
            };
            assert_eq!(
                record.get("taskId").and_then(Value::as_str),
                Some(task_id.as_str())
            );
            let again = flow.result("local", &json!({"taskId": task_id})).await;
            let (code, details) = error_code(&again);
            assert_eq!(code, "not_found", "iteration {i}: {again:?}");
            assert_eq!(
                details.unwrap().get("reason").and_then(Value::as_str),
                Some("consumed"),
                "iteration {i}"
            );
            {
                let records = flow.records.read().await;
                let meta = records.record(&task_id).unwrap();
                assert_eq!(meta.state, "done", "iteration {i}: consumed task lost");
                assert!(meta.read, "iteration {i}");
            }
            let present = {
                let mut cache = flow.cache.write().await;
                cache.peek(&task_id, now_ms(), cfg.retention_ms)
            };
            assert!(!present, "iteration {i}: consumed record was reinserted");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn cache_drop_marks_unread_but_never_consumed_task_lost() {
        let (flow, _fake, dir) = make_flow(Mode::DoneNow, "drop").await;
        let mut cfg = flow.config().await;
        cfg.results_max = 1;
        flow.update_config(cfg).await;
        submit_running(&flow, "task-drop-b").await;
        let _ = flow
            .finish_record(
                "task-drop-b",
                "local",
                fake_record("local", "task-drop-b", "answered"),
                true,
            )
            .await;
        submit_running(&flow, "task-drop-a").await;
        let _ = flow
            .finish_record(
                "task-drop-a",
                "local",
                fake_record("local", "task-drop-a", "answered"),
                false,
            )
            .await;
        submit_running(&flow, "task-drop-c").await;
        let _ = flow
            .finish_record(
                "task-drop-c",
                "local",
                fake_record("local", "task-drop-c", "answered"),
                false,
            )
            .await;
        {
            let records = flow.records.read().await;
            let a = records.record("task-drop-a").unwrap();
            assert_eq!(a.state, "lost");
            assert_eq!(a.reason.as_deref(), Some("evicted"));
            let b = records.record("task-drop-b").unwrap();
            assert_eq!(b.state, "done");
            assert!(b.read);
            let c = records.record("task-drop-c").unwrap();
            assert_eq!(c.state, "done");
            assert!(!c.read);
        }
        let consumed = flow
            .result("local", &json!({"taskId": "task-drop-b"}))
            .await;
        let (code, details) = error_code(&consumed);
        assert_eq!(code, "not_found");
        assert_eq!(
            details.unwrap().get("reason").and_then(Value::as_str),
            Some("consumed")
        );
        let lost = flow
            .result("local", &json!({"taskId": "task-drop-a"}))
            .await;
        let (code, details) = error_code(&lost);
        assert_eq!(code, "lost");
        assert_eq!(
            details.unwrap().get("reason").and_then(Value::as_str),
            Some("evicted")
        );
        let cached = flow
            .result("local", &json!({"taskId": "task-drop-c"}))
            .await;
        assert!(matches!(cached, ToolReply::Success(_)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn stopping_ask_returns_unavailable_stopping() {
        use std::time::Duration;
        let (flow, fake, dir) = make_flow(Mode::RunningUntilFlip, "stopping").await;
        let mut cfg = flow.config().await;
        cfg.ask_wait_ms = 5000;
        flow.update_config(cfg).await;
        let flow_ask = flow.clone();
        let ask_task = tokio::spawn(async move {
            flow_ask.ask("local", &ask_args()).await
        });
        for _ in 0..200 {
            if !fake.lock().await.clients.is_empty() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        flow.set_stopping();
        let reply = tokio::time::timeout(Duration::from_secs(3), ask_task)
            .await
            .expect("ask must return after stopping")
            .unwrap();
        let (code, details) = error_code(&reply);
        assert_eq!(code, "unavailable");
        assert_eq!(
            details.unwrap().get("reason").and_then(Value::as_str),
            Some("stopping")
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn flush_last_used_preserves_cli_rotate_and_applies_stamps() {
        let (flow, _fake, dir) = make_flow(Mode::DoneNow, "flush").await;
        let store_path = dir.join("tokens.json");
        let mut store = gatehouse_tokens::TokenStore::default();
        let (old_raw, _) = store
            .mint_new("local", "test", "2026-01-01T00:00:00.000Z")
            .unwrap();
        store.tokens[0].last_used_at = Some("2026-01-02T00:00:00.000Z".to_string());
        store.save(&store_path).unwrap();
        let state = Arc::new(McpState::new(
            Arc::new(RwLock::new(store)),
            flow,
            Limits {
                max_in_flight_per_client: 4,
                requests_per_minute_per_client: 10,
                max_connections: 64,
            },
            store_path.clone(),
            32768,
            "127.0.0.1".to_string(),
        ));
        {
            let _lock = gatehouse_tokens::StoreLock::acquire(&store_path).unwrap();
            let mut disk = gatehouse_tokens::TokenStore::load(&store_path).unwrap();
            disk.rotate_new("local", "2026-01-03T00:00:00.000Z")
                .unwrap();
            disk.mint_new("extra", "test", "2026-01-03T00:00:00.000Z")
                .unwrap();
            disk.save(&store_path).unwrap();
        }
        flush_store_last_used(&state).await;
        let merged = gatehouse_tokens::TokenStore::load(&store_path).unwrap();
        assert!(merged.entry_for_client("extra").is_some());
        let local = merged.entry_for_client("local").unwrap();
        assert_eq!(local.last_used_at, None);
        assert!(gatehouse_tokens::verify_token(&merged, &old_raw).is_none());
        let new_prefix = local.prefix.clone();
        {
            let mut memory = state.store.write().await;
            let entry = memory
                .tokens
                .iter_mut()
                .find(|e| e.client == "local")
                .unwrap();
            entry.prefix = new_prefix;
            entry.last_used_at = Some("2026-01-04T00:00:00.000Z".to_string());
        }
        flush_store_last_used(&state).await;
        let final_store = gatehouse_tokens::TokenStore::load(&store_path).unwrap();
        assert_eq!(
            final_store
                .entry_for_client("local")
                .unwrap()
                .last_used_at
                .as_deref(),
            Some("2026-01-04T00:00:00.000Z")
        );
        assert!(final_store.entry_for_client("extra").is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn metadata_eviction_drops_cache_and_reports_lost_evicted() {
        let (flow, _fake, dir) = make_flow(Mode::DoneNow, "metaevict").await;
        let mut cfg = flow.config().await;
        cfg.max_records = 1;
        flow.update_config(cfg).await;
        submit_running(&flow, "task-evict-a").await;
        let first = flow
            .finish_record(
                "task-evict-a",
                "local",
                fake_record("local", "task-evict-a", "answered"),
                false,
            )
            .await;
        assert!(matches!(first, FinishOutcome::Cached));
        assert!(!flow.cache.read().await.is_empty());
        submit_running(&flow, "task-evict-b").await;
        assert!(
            flow.cache.read().await.is_empty(),
            "metadata eviction must drop the orphan cached record"
        );
        let reply = flow
            .result("local", &json!({"taskId": "task-evict-a"}))
            .await;
        let (code, details) = error_code(&reply);
        assert_eq!(code, "lost", "{reply:?}");
        assert_eq!(
            details.unwrap().get("reason").and_then(Value::as_str),
            Some("evicted")
        );
        let records = flow.records.read().await;
        assert!(records.record("task-evict-a").is_none());
        assert!(records.record("task-evict-b").is_some());
        drop(records);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn poll_background_deadline_marks_expired_not_retention() {
        let (flow, _fake, dir) = make_flow(Mode::RunningUntilFlip, "expired").await;
        submit_running(&flow, "task-expire-a").await;
        flow.spawn_background(
            "task-expire-a".to_string(),
            "local".to_string(),
            now_ms() + 80,
        );
        let mut reason = None;
        for _ in 0..200 {
            let current = {
                let records = flow.records.read().await;
                records
                    .record("task-expire-a")
                    .map(|r| (r.state.clone(), r.reason.clone()))
            };
            if let Some((state, found)) = current {
                if state == "lost" {
                    reason = found;
                    break;
                }
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        assert_eq!(reason.as_deref(), Some("expired"));
        let reply = flow
            .result("local", &json!({"taskId": "task-expire-a"}))
            .await;
        let (code, details) = error_code(&reply);
        assert_eq!(code, "lost", "{reply:?}");
        assert_eq!(
            details.unwrap().get("reason").and_then(Value::as_str),
            Some("expired")
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn background_poll_failures_are_rate_limited() {
        let (flow, _fake, dir) = make_flow_logged(Mode::GetFail, "pollrate").await;
        submit_running(&flow, "task-pollrate").await;
        flow.spawn_background(
            "task-pollrate".to_string(),
            "local".to_string(),
            now_ms() + 250,
        );
        let mut state = None;
        for _ in 0..200 {
            state = {
                let records = flow.records.read().await;
                records
                    .record("task-pollrate")
                    .map(|r| (r.state.clone(), r.reason.clone()))
            };
            if matches!(&state, Some((s, _)) if s == "lost") {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        assert_eq!(state, Some(("lost".to_string(), Some("expired".to_string()))));
        let log = std::fs::read_to_string(dir.join("gatehouse.log")).unwrap();
        let failures = log
            .lines()
            .filter(|line| line.contains("forward get failed"))
            .count();
        assert_eq!(failures, 1, "repeated poll failures must be rate limited: {log}");
        assert!(log.contains("suppressed=0"), "{log}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn unknown_client_mismatch_logs_client_id() {
        let (flow, _fake, dir) = make_flow_logged(Mode::UnknownClient, "unknownlog").await;
        let reply = flow.ask("ghost", &ask_args()).await;
        assert_eq!(error_code(&reply).0, "internal");
        let log = std::fs::read_to_string(dir.join("gatehouse.log")).unwrap();
        assert!(log.contains("unknown_client configuration mismatch"), "{log}");
        assert!(log.contains("client=ghost"), "{log}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn records_persistence_is_durable_for_sequential_transitions() {
        let (flow, _fake, dir) = make_flow(Mode::DoneNow, "persist").await;
        for i in 0..8 {
            let task_id = format!("persist-{i:04}");
            submit_running(&flow, &task_id).await;
            let outcome = flow
                .finish_record(
                    &task_id,
                    "local",
                    fake_record("local", &task_id, "answered"),
                    true,
                )
                .await;
            assert!(matches!(outcome, FinishOutcome::Consumed(_)));
        }
        assert!(flow.update_record("persist-0000", |r| r.cancel_requested = true).await);
        let path = dir.join("tasks.json");
        let loaded = RecordsFile::load(&path).expect("durable records snapshot loads");
        assert_eq!(loaded.records.len(), 8);
        let first = loaded.record("persist-0000").unwrap();
        assert_eq!(first.state, "done");
        assert!(first.read);
        assert!(first.cancel_requested);
        flow.flush_records().await;
        assert!(RecordsFile::load(&path).is_ok());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn reload_store_path_flushes_last_used_to_new_file() {
        let (flow, _fake, dir) = make_flow(Mode::DoneNow, "reloadstore").await;
        let old_path = dir.join("old-tokens.json");
        let new_path = dir.join("new-tokens.json");
        let mut old_store = gatehouse_tokens::TokenStore::default();
        let (old_raw, _) = old_store
            .mint_new("local", "test", "2026-01-01T00:00:00.000Z")
            .unwrap();
        old_store.save(&old_path).unwrap();
        let mut new_store = gatehouse_tokens::TokenStore::default();
        let (new_raw, _) = new_store
            .mint_new("local", "test", "2026-01-02T00:00:00.000Z")
            .unwrap();
        new_store.save(&new_path).unwrap();
        let state = Arc::new(McpState::new(
            Arc::new(RwLock::new(old_store)),
            flow,
            Limits {
                max_in_flight_per_client: 4,
                requests_per_minute_per_client: 10,
                max_connections: 64,
            },
            old_path.clone(),
            32768,
            "127.0.0.1".to_string(),
        ));
        state.update_store(new_store, new_path.clone()).await;
        {
            let mut memory = state.store.write().await;
            assert!(gatehouse_tokens::verify_token(&memory, &new_raw).is_some());
            assert!(gatehouse_tokens::verify_token(&memory, &old_raw).is_none());
            let entry = memory
                .tokens
                .iter_mut()
                .find(|e| e.client == "local")
                .unwrap();
            entry.last_used_at = Some("2026-01-03T00:00:00.000Z".to_string());
        }
        flush_store_last_used(&state).await;
        let old_disk = gatehouse_tokens::TokenStore::load(&old_path).unwrap();
        assert_eq!(
            old_disk.entry_for_client("local").unwrap().last_used_at,
            None,
            "old token file must not be rewritten after reload"
        );
        let new_disk = gatehouse_tokens::TokenStore::load(&new_path).unwrap();
        assert_eq!(
            new_disk
                .entry_for_client("local")
                .unwrap()
                .last_used_at
                .as_deref(),
            Some("2026-01-03T00:00:00.000Z")
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn update_limits_keeps_connection_bound_and_ignores_unchanged_limits() {
        let (flow, _fake, dir) = make_flow(Mode::DoneNow, "connlimit").await;
        let limits = Limits {
            max_in_flight_per_client: 4,
            requests_per_minute_per_client: 10,
            max_connections: 2,
        };
        let state = Arc::new(McpState::new(
            Arc::new(RwLock::new(gatehouse_tokens::TokenStore::default())),
            flow,
            limits,
            dir.join("tokens.json"),
            32768,
            "127.0.0.1".to_string(),
        ));
        let p1 = state.try_acquire_connection().expect("permit 1");
        let p2 = state.try_acquire_connection().expect("permit 2");
        assert!(state.try_acquire_connection().is_none());
        state.update_limits(limits).await;
        assert!(
            state.try_acquire_connection().is_none(),
            "unchanged limits must not replace the limiter or free held permits"
        );
        drop(p1);
        state
            .update_limits(Limits {
                max_connections: 1,
                ..limits
            })
            .await;
        assert!(
            state.try_acquire_connection().is_none(),
            "lowered limit must count the surviving permit"
        );
        drop(p2);
        let p3 = state.try_acquire_connection().expect("permit after drain");
        assert!(state.try_acquire_connection().is_none());
        drop(p3);
        state
            .update_limits(Limits {
                max_connections: 3,
                ..limits
            })
            .await;
        let a = state.try_acquire_connection().expect("raised 1");
        let b = state.try_acquire_connection().expect("raised 2");
        let c = state.try_acquire_connection().expect("raised 3");
        assert!(state.try_acquire_connection().is_none());
        drop((a, b, c));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

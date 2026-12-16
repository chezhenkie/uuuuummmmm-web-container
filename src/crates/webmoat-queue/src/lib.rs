//! One queue in webmoat with one FIFO lane per client, served
//! round-robin starting after the lane last served. A batch takes
//! consecutive tasks from one lane only, serial, never mixing clients
//! (spec 02 section 5). Completed records are held in memory for
//! 300000 ms, at most 512, oldest evicted first. Canonical-body
//! idempotency sits here: a repeated task id with an equal canonical
//! envelope replays its current state, a different body conflicts.

use serde_json::{json, Value};
use std::collections::{BTreeMap, VecDeque};
use std::sync::Mutex;
use tokio::sync::Notify;
use webmoat_intake::TaskSpec;
use webstack_core::{format_iso, now_ms};

pub const RETENTION_MS: i64 = 300_000;
pub const MAX_COMPLETED: usize = 512;

#[derive(Debug, Clone, PartialEq)]
pub enum EnqueueOutcome {
    Accepted { state: String, queued_at: String },
    Replay { state: String, queued_at: String },
}

#[derive(Debug, Clone, PartialEq)]
pub enum EnqueueError {
    Conflict,
    ClientPending,
    QueueFull,
    Closed,
}

#[derive(Debug, Clone, PartialEq)]
pub enum CancelView {
    /// Queued task completed cancelled; its record can be fetched.
    QueuedDone,
    /// Running task took the cancel mark.
    RunningPending,
    DoneConflict,
    NotFound,
}

#[derive(Debug, Clone)]
pub struct TaskView {
    pub state: String,
    pub record: Option<Value>,
}

/// One task handed to a batch.
#[derive(Debug, Clone)]
pub struct BatchTask {
    pub spec: TaskSpec,
    pub deadline_at_ms: i64,
    pub queued_at_ms: i64,
    pub received_at_ms: i64,
}

#[derive(Debug, Clone)]
struct Task {
    spec: TaskSpec,
    canonical: String,
    state: String,
    queued_at_ms: i64,
    deadline_at_ms: i64,
    completed_at_ms: Option<i64>,
    record: Option<Value>,
    cancel_requested: bool,
    stop_requested: bool,
}

struct Inner {
    tasks: BTreeMap<String, Task>,
    lanes: BTreeMap<String, VecDeque<String>>,
    last_served: Option<String>,
    completed_order: VecDeque<String>,
    closed: bool,
    seq: u64,
}

pub struct Queue {
    inner: Mutex<Inner>,
    notify: Notify,
}

impl Default for Queue {
    fn default() -> Self {
        Self::new()
    }
}

impl Queue {
    pub fn new() -> Self {
        Queue {
            inner: Mutex::new(Inner {
                tasks: BTreeMap::new(),
                lanes: BTreeMap::new(),
                last_served: None,
                completed_order: VecDeque::new(),
                closed: false,
                seq: 0,
            }),
            notify: Notify::new(),
        }
    }

    pub fn notify(&self) -> &Notify {
        &self.notify
    }

    /// Admit one normalized task. `deadline_at` is receive time plus
    /// the clamped deadline; the caller passes the receive time so
    /// intake and queue agree on one clock reading.
    pub fn enqueue(
        &self,
        spec: TaskSpec,
        received_at_ms: i64,
        client_pending_max: u64,
        global_max: u64,
    ) -> Result<EnqueueOutcome, EnqueueError> {
        let canonical = serde_json::to_string(&spec).unwrap_or_default();
        let mut inner = self.inner.lock().unwrap();
        self.prune(&mut inner, received_at_ms);
        if inner.closed {
            return Err(EnqueueError::Closed);
        }
        if let Some(existing) = inner.tasks.get(&spec.task_id) {
            if existing.canonical == canonical {
                return Ok(EnqueueOutcome::Replay {
                    state: existing.state.clone(),
                    queued_at: format_iso(existing.queued_at_ms),
                });
            }
            return Err(EnqueueError::Conflict);
        }
        let (client_pending, total) = pending_counts(&inner);
        let mine = client_pending.get(&spec.client).copied().unwrap_or(0);
        if mine >= client_pending_max {
            return Err(EnqueueError::ClientPending);
        }
        if total >= global_max {
            return Err(EnqueueError::QueueFull);
        }
        let deadline_at_ms = received_at_ms.saturating_add(
            spec.deadline_ms.min(i64::MAX as u64) as i64,
        );
        let task_id = spec.task_id.clone();
        let client = spec.client.clone();
        inner.seq += 1;
        inner.tasks.insert(
            task_id.clone(),
            Task {
                spec,
                canonical,
                state: "queued".to_string(),
                queued_at_ms: received_at_ms,
                deadline_at_ms,
                completed_at_ms: None,
                record: None,
                cancel_requested: false,
                stop_requested: false,
            },
        );
        inner
            .lanes
            .entry(client)
            .or_default()
            .push_back(task_id);
        drop(inner);
        self.notify.notify_waiters();
        Ok(EnqueueOutcome::Accepted {
            state: "queued".to_string(),
            queued_at: format_iso(received_at_ms),
        })
    }

    /// Read state or record. A record past retention reads as absent.
    pub fn get(&self, task_id: &str) -> Option<TaskView> {
        let mut inner = self.inner.lock().unwrap();
        self.prune(&mut inner, now_ms());
        inner.tasks.get(task_id).map(|t| TaskView {
            state: t.state.clone(),
            record: t.record.clone(),
        })
    }

    /// Cancel one task: queued completes cancelled now, running takes
    /// the mark, done conflicts, unknown is absent.
    pub fn cancel(&self, task_id: &str) -> CancelView {
        let mut inner = self.inner.lock().unwrap();
        let now = now_ms();
        self.prune(&mut inner, now);
        let state = match inner.tasks.get(task_id) {
            None => return CancelView::NotFound,
            Some(task) => task.state.clone(),
        };
        match state.as_str() {
            "done" => CancelView::DoneConflict,
            "running" => {
                if let Some(task) = inner.tasks.get_mut(task_id) {
                    task.cancel_requested = true;
                }
                drop(inner);
                self.notify.notify_waiters();
                CancelView::RunningPending
            }
            _ => {
                let client = {
                    let task = inner.tasks.get_mut(task_id).expect("task present");
                    let record = cancelled_record(task, "queued", now);
                    task.state = "done".to_string();
                    task.record = Some(record);
                    task.completed_at_ms = Some(now);
                    task.spec.client.clone()
                };
                remove_from_lane(&mut inner, task_id, &client);
                inner.completed_order.push_back(task_id.to_string());
                drop(inner);
                self.notify.notify_waiters();
                CancelView::QueuedDone
            }
        }
    }

    /// Expire queued tasks past their deadline, then take one batch:
    /// up to `max_tasks` consecutive tasks from the next round-robin
    /// lane whose deadlines fit before `batch_deadline_at_ms`.
    pub fn take_batch(
        &self,
        max_tasks: usize,
        batch_deadline_at_ms: i64,
        now: i64,
    ) -> Vec<BatchTask> {
        let mut inner = self.inner.lock().unwrap();
        self.prune(&mut inner, now);
        // Queued-deadline expiry across every lane.
        let expired: Vec<String> = inner
            .lanes
            .values()
            .flat_map(|lane| lane.iter().cloned().collect::<Vec<_>>())
            .into_iter()
            .filter(|id| {
                inner
                    .tasks
                    .get(id)
                    .is_some_and(|t| t.deadline_at_ms < now)
            })
            .collect();
        for id in expired {
            if let Some(task) = inner.tasks.get_mut(&id) {
                task.record = Some(terminal_record(task, "expired", "queued_deadline", now));
                task.state = "done".to_string();
                task.completed_at_ms = Some(now);
                let client = task.spec.client.clone();
                remove_from_lane(&mut inner, &id, &client);
                inner.completed_order.push_back(id);
            }
        }
        // Round-robin lane order starting after the lane last served.
        let lane_names: Vec<String> = inner.lanes.keys().cloned().collect();
        if lane_names.is_empty() {
            return Vec::new();
        }
        let start = match &inner.last_served {
            Some(last) => lane_names
                .iter()
                .position(|n| n == last)
                .map(|p| p + 1)
                .unwrap_or(0),
            None => 0,
        };
        let mut chosen: Option<String> = None;
        for offset in 0..lane_names.len() {
            let name = &lane_names[(start + offset) % lane_names.len()];
            let fits = inner.lanes.get(name).and_then(|lane| lane.front()).is_some_and(|id| {
                inner
                    .tasks
                    .get(id)
                    .is_some_and(|t| t.deadline_at_ms <= batch_deadline_at_ms)
            });
            if fits {
                chosen = Some(name.clone());
                break;
            }
        }
        let Some(client) = chosen else {
            return Vec::new();
        };
        let mut picked: Vec<BatchTask> = Vec::new();
        loop {
            let Some(front) = inner
                .lanes
                .get(&client)
                .and_then(|lane| lane.front().cloned())
            else {
                break;
            };
            let Some((spec, deadline_at_ms, queued_at_ms)) = inner.tasks.get(&front).map(|task| {
                (
                    task.spec.clone(),
                    task.deadline_at_ms,
                    task.queued_at_ms,
                )
            }) else {
                if let Some(lane) = inner.lanes.get_mut(&client) {
                    lane.pop_front();
                }
                continue;
            };
            if picked.len() >= max_tasks || deadline_at_ms > batch_deadline_at_ms {
                break;
            }
            if let Some(lane) = inner.lanes.get_mut(&client) {
                lane.pop_front();
            }
            picked.push(BatchTask {
                spec,
                deadline_at_ms,
                queued_at_ms,
                received_at_ms: queued_at_ms,
            });
        }
        for picked_task in &picked {
            if let Some(task) = inner.tasks.get_mut(&picked_task.spec.task_id) {
                task.state = "running".to_string();
            }
        }
        if !picked.is_empty() {
            inner.last_served = Some(client);
        }
        picked
    }

    /// Store the terminal record for a task (runner outcomes, cancel
    /// and stop completions from the runner side).
    pub fn complete(&self, task_id: &str, record: Value) -> bool {
        let mut inner = self.inner.lock().unwrap();
        let now = now_ms();
        let Some(task) = inner.tasks.get_mut(task_id) else {
            return false;
        };
        if task.state == "done" {
            return false;
        }
        let client = task.spec.client.clone();
        task.record = Some(record);
        task.state = "done".to_string();
        task.completed_at_ms = Some(now);
        remove_from_lane(&mut inner, task_id, &client);
        inner.completed_order.push_back(task_id.to_string());
        self.prune(&mut inner, now);
        drop(inner);
        self.notify.notify_waiters();
        true
    }

    pub fn is_cancel_requested(&self, task_id: &str) -> bool {
        self.inner
            .lock()
            .unwrap()
            .tasks
            .get(task_id)
            .is_some_and(|t| t.cancel_requested)
    }

    pub fn is_stop_requested(&self, task_id: &str) -> bool {
        self.inner
            .lock()
            .unwrap()
            .tasks
            .get(task_id)
            .is_some_and(|t| t.stop_requested)
    }

    /// A stop: intake closes, queued tasks complete cancelled with
    /// reason stopped, running tasks take the stop mark for the
    /// runner to discard and complete.
    pub fn close_intake(&self) {
        let mut inner = self.inner.lock().unwrap();
        let now = now_ms();
        inner.closed = true;
        let queued: Vec<String> = inner
            .lanes
            .values()
            .flat_map(|lane| lane.iter().cloned().collect::<Vec<_>>())
            .collect();
        for id in queued {
            if let Some(task) = inner.tasks.get_mut(&id) {
                task.record = Some(terminal_record(task, "cancelled", "stopped", now));
                task.state = "done".to_string();
                task.completed_at_ms = Some(now);
                let client = task.spec.client.clone();
                remove_from_lane(&mut inner, &id, &client);
                inner.completed_order.push_back(id);
            }
        }
        for task in inner.tasks.values_mut() {
            if task.state == "running" {
                task.stop_requested = true;
            }
        }
        drop(inner);
        self.notify.notify_waiters();
    }

    pub fn is_closed(&self) -> bool {
        self.inner.lock().unwrap().closed
    }

    /// (pending total, clients holding tasks) for the status snapshot.
    pub fn pending_summary(&self) -> (u64, u64) {
        let inner = self.inner.lock().unwrap();
        let (per_client, total) = pending_counts(&inner);
        (total, per_client.len() as u64)
    }

    fn prune(&self, inner: &mut Inner, now: i64) {
        let expired: Vec<String> = inner
            .tasks
            .iter()
            .filter(|(_, t)| {
                t.state == "done"
                    && t.completed_at_ms
                        .is_some_and(|done| now - done > RETENTION_MS)
            })
            .map(|(id, _)| id.clone())
            .collect();
        for id in expired {
            inner.tasks.remove(&id);
        }
        // Oldest-first capacity eviction over completed records.
        let mut done_count = inner
            .tasks
            .values()
            .filter(|t| t.state == "done")
            .count();
        while done_count > MAX_COMPLETED {
            let Some(oldest) = inner.completed_order.pop_front() else {
                break;
            };
            if inner.tasks.remove(&oldest).is_some() {
                done_count -= 1;
            }
        }
        inner.completed_order.retain(|id| inner.tasks.contains_key(id));
    }
}

fn pending_counts(inner: &Inner) -> (BTreeMap<String, u64>, u64) {
    let mut per_client: BTreeMap<String, u64> = BTreeMap::new();
    let mut total = 0u64;
    for task in inner.tasks.values() {
        if task.state == "queued" || task.state == "running" {
            *per_client.entry(task.spec.client.clone()).or_default() += 1;
            total += 1;
        }
    }
    (per_client, total)
}

fn remove_from_lane(inner: &mut Inner, task_id: &str, client: &str) {
    if let Some(lane) = inner.lanes.get_mut(client) {
        lane.retain(|id| id != task_id);
    }
}

/// A record for queue-owned terminal outcomes (cancel, queued
/// expiry, stop). Runner-built records carry sources and warnings;
/// these carry the same record-v1 shape with empty content arrays.
fn terminal_record(task: &Task, outcome: &str, reason: &str, now: i64) -> Value {
    json!({
        "v": 1,
        "taskId": task.spec.task_id,
        "client": task.spec.client,
        "outcome": outcome,
        "reason": reason,
        "answer": "",
        "quotes": [],
        "sources": [],
        "warnings": [],
        "partial": false,
        "createdAt": format_iso(now),
        "elapsedMs": (now - task.queued_at_ms).max(0),
    })
}

fn cancelled_record(task: &Task, reason: &str, now: i64) -> Value {
    // Queued cancel and stop both land on the cancelled outcome; the
    // queued-deadline caller rebuilds with the expired outcome.
    let outcome = if reason == "queued_deadline" {
        "expired"
    } else {
        "cancelled"
    };
    terminal_record(task, outcome, reason, now)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use webmoat_intake::TaskSpec;

    fn spec(id: &str, client: &str, deadline_ms: u64) -> TaskSpec {
        serde_json::from_value(json!({
            "v": 1, "taskId": id, "client": client, "query": "q",
            "urls": ["https://example.com/"], "engine": "chromium",
            "budget": {"bodyBytes": 1048576, "answerTokens": 128},
            "deadlineMs": deadline_ms, "schema": "record-v1",
            "createdAt": "2026-01-01T00:00:00.000Z"
        }))
        .unwrap()
    }

    #[test]
    fn quota_replay_and_conflict() {
        let q = Queue::new();
        let now = now_ms();
        assert!(q.enqueue(spec("task-0001", "a", 60_000), now, 1, 10).is_ok());
        assert!(matches!(
            q.enqueue(spec("task-0002", "a", 60_000), now, 1, 10),
            Err(EnqueueError::ClientPending)
        ));
        assert!(matches!(
            q.enqueue(spec("task-0001", "a", 60_000), now, 1, 10),
            Ok(EnqueueOutcome::Replay { .. })
        ));
        assert!(matches!(
            q.enqueue(spec("task-0001", "a", 30_000), now, 1, 10),
            Err(EnqueueError::Conflict)
        ));
    }

    #[test]
    fn round_robin_batches_never_mix_clients() {
        let q = Queue::new();
        let now = now_ms();
        for (id, client) in [
            ("task-a001", "a"),
            ("task-a002", "a"),
            ("task-b001", "b"),
            ("task-a003", "a"),
        ] {
            q.enqueue(spec(id, client, 60_000), now, 10, 10).unwrap();
        }
        let first = q.take_batch(2, now + 60_000, now);
        assert_eq!(first.len(), 2);
        assert!(first.iter().all(|t| t.spec.client == "a"));
        let second = q.take_batch(2, now + 60_000, now);
        assert_eq!(second.len(), 1);
        assert_eq!(second[0].spec.client, "b");
        let third = q.take_batch(2, now + 60_000, now);
        assert_eq!(third.len(), 1);
        assert_eq!(third[0].spec.task_id, "task-a003");
    }

    #[test]
    fn cancel_flows() {
        let q = Queue::new();
        let now = now_ms();
        q.enqueue(spec("task-q001", "a", 60_000), now, 10, 10).unwrap();
        q.enqueue(spec("task-r001", "a", 60_000), now, 10, 10).unwrap();
        let batch = q.take_batch(1, now + 60_000, now);
        assert_eq!(batch[0].spec.task_id, "task-q001");
        assert_eq!(q.cancel("task-r001"), CancelView::QueuedDone);
        let view = q.get("task-r001").unwrap();
        assert_eq!(view.state, "done");
        assert_eq!(view.record.unwrap()["outcome"], "cancelled");
        assert_eq!(q.cancel("task-q001"), CancelView::RunningPending);
        assert!(q.is_cancel_requested("task-q001"));
        assert_eq!(q.cancel("missing"), CancelView::NotFound);
    }

    #[test]
    fn queued_expiry_completes_expired() {
        let q = Queue::new();
        let now = now_ms();
        q.enqueue(spec("task-x001", "a", 5_000), now, 10, 10).unwrap();
        let picked = q.take_batch(4, now + 120_000, now + 6_000);
        assert!(picked.is_empty());
        let view = q.get("task-x001").unwrap();
        assert_eq!(view.record.unwrap()["outcome"], "expired");
    }

    #[test]
    fn cancel_prunes_expired_completed_task_like_get() {
        let q = Queue::new();
        let now = now_ms();
        q.enqueue(spec("task-c001", "a", 60_000), now, 10, 10).unwrap();
        let picked = q.take_batch(1, now + 60_000, now);
        assert_eq!(picked.len(), 1);
        assert!(q.complete("task-c001", json!({"outcome": "answered"})));
        {
            let mut inner = q.inner.lock().unwrap();
            let task = inner.tasks.get_mut("task-c001").unwrap();
            task.completed_at_ms = Some(now_ms() - RETENTION_MS - 1_000);
        }
        assert_eq!(q.cancel("task-c001"), CancelView::NotFound);
        assert!(q.get("task-c001").is_none());
    }

    #[test]
    fn huge_deadline_does_not_wrap_negative() {
        let q = Queue::new();
        let now = now_ms();
        q.enqueue(spec("task-h001", "a", u64::MAX), now, 10, 10).unwrap();
        let inner = q.inner.lock().unwrap();
        let task = inner.tasks.get("task-h001").unwrap();
        assert!(task.deadline_at_ms > now);
    }
}

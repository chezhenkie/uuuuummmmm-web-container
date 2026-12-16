//! Task metadata records and the in-memory result cache: metadata
//! only, never content, in the file; records themselves live in memory
//! only and are read once (spec 03 section 8). The file loads and
//! validates, applies the restart rule (queued and running records,
//! and done records never read, become lost with reason restart), and
//! takes capped inserts that evict the oldest record first.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use webstack_core::write_atomic;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaskRecord {
    #[serde(rename = "taskId")]
    pub task_id: String,
    pub client: String,
    pub state: String,
    pub outcome: Option<String>,
    pub reason: Option<String>,
    #[serde(rename = "createdAt")]
    pub created_at: String,
    #[serde(rename = "updatedAt")]
    pub updated_at: String,
    #[serde(rename = "cancelRequested")]
    pub cancel_requested: bool,
    pub read: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecordsFile {
    pub v: u32,
    pub records: Vec<TaskRecord>,
}

impl Default for RecordsFile {
    fn default() -> Self {
        Self {
            v: 1,
            records: Vec::new(),
        }
    }
}

impl RecordsFile {
    /// Load the records file. A missing file starts empty and is created
    /// on first write.
    pub fn load(path: &Path) -> Result<Self, String> {
        let text = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Self::default())
            }
            Err(e) => return Err(format!("cannot read records {}: {e}", path.display())),
        };
        let parsed: RecordsFile = serde_json::from_str(&text)
            .map_err(|e| format!("records {} is invalid: {e}", path.display()))?;
        if parsed.v != 1 {
            return Err(format!("records {} has unknown version {}", path.display(), parsed.v));
        }
        Ok(parsed)
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        let text = serde_json::to_string(self)
            .map_err(|e| format!("cannot encode records: {e}"))?;
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(|e| {
                    format!("cannot create records directory {}: {e}", parent.display())
                })?;
            }
        }
        write_atomic(path, text.as_bytes())
            .map_err(|e| format!("cannot write records {}: {e}", path.display()))
    }

    pub fn pending(&self) -> usize {
        self.records
            .iter()
            .filter(|r| r.state == "queued" || r.state == "running")
            .count()
    }

    pub fn done(&self) -> usize {
        self.records.iter().filter(|r| r.state == "done").count()
    }

    pub fn lost(&self) -> usize {
        self.records.iter().filter(|r| r.state == "lost").count()
    }

    pub fn last(&self) -> Option<&TaskRecord> {
        self.records.iter().max_by(|a, b| a.created_at.cmp(&b.created_at))
    }

    pub fn record(&self, task_id: &str) -> Option<&TaskRecord> {
        self.records.iter().find(|r| r.task_id == task_id)
    }

    pub fn record_mut(&mut self, task_id: &str) -> Option<&mut TaskRecord> {
        self.records.iter_mut().find(|r| r.task_id == task_id)
    }

    /// Insert or replace one record, then drop the oldest records by
    /// createdAt until the cap holds. Returns the evicted task ids.
    pub fn put(&mut self, record: TaskRecord, max_records: usize) -> Vec<String> {
        self.put_evicting(record, max_records)
            .into_iter()
            .map(|r| r.task_id)
            .collect()
    }

    /// Same as `put`, returning the evicted records so callers can
    /// clean up cached results and remember their client owner.
    pub fn put_evicting(&mut self, record: TaskRecord, max_records: usize) -> Vec<TaskRecord> {
        match self.records.iter_mut().find(|r| r.task_id == record.task_id) {
            Some(existing) => *existing = record,
            None => self.records.push(record),
        }
        let mut evicted = Vec::new();
        while self.records.len() > max_records && !self.records.is_empty() {
            let mut oldest = 0;
            for i in 1..self.records.len() {
                if self.records[i].created_at < self.records[oldest].created_at {
                    oldest = i;
                }
            }
            evicted.push(self.records.remove(oldest));
        }
        evicted
    }

    /// Restart rule: queued and running records, and done records with
    /// read false, become lost with reason restart. Returns true when
    /// anything changed.
    pub fn mark_restart_lost(&mut self, now_iso: &str) -> bool {
        let mut changed = false;
        for record in &mut self.records {
            let restart_lost = record.state == "queued"
                || record.state == "running"
                || (record.state == "done" && !record.read);
            if restart_lost {
                record.state = "lost".to_string();
                record.outcome = None;
                record.reason = Some("restart".to_string());
                record.updated_at = now_iso.to_string();
                changed = true;
            }
        }
        changed
    }
}

pub fn records_path(root: &Path, file: &str) -> PathBuf {
    root.join(file)
}

/// Outcome of inserting one cached record: which entries the insert
/// dropped as expired, and which it evicted for capacity. The caller
/// marks those tasks lost with the matching reason.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct PutOutcome {
    pub expired: Vec<String>,
    pub evicted: Vec<String>,
}

/// Why a cache read missed.
#[derive(Debug, PartialEq, Eq)]
pub enum TakeOutcome {
    Hit(Value),
    Expired,
    Miss,
}

/// The read-once result cache: task id to record, memory only, capped
/// by count and by retention time. The oldest entry goes first.
#[derive(Debug, Default)]
pub struct ResultCache {
    entries: HashMap<String, (i64, Value)>,
    order: VecDeque<String>,
}

impl ResultCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    fn drop_entry(&mut self, task_id: &str) {
        self.entries.remove(task_id);
        self.order.retain(|id| id != task_id);
    }

    /// Remove one entry without consuming it, reporting whether it was present.
    pub fn remove(&mut self, task_id: &str) -> bool {
        if self.entries.remove(task_id).is_some() {
            self.order.retain(|id| id != task_id);
            true
        } else {
            false
        }
    }

    fn purge_expired(&mut self, now_ms: i64, retention_ms: i64) -> Vec<String> {
        let expired: Vec<String> = self
            .entries
            .iter()
            .filter(|(_, (fetched, _))| now_ms - fetched > retention_ms)
            .map(|(id, _)| id.clone())
            .collect();
        for id in &expired {
            self.drop_entry(id);
        }
        expired
    }

    pub fn put(
        &mut self,
        task_id: &str,
        record: Value,
        now_ms: i64,
        max_records: usize,
        retention_ms: i64,
    ) -> PutOutcome {
        let expired = self.purge_expired(now_ms, retention_ms);
        if self.entries.contains_key(task_id) {
            self.drop_entry(task_id);
        }
        self.entries.insert(task_id.to_string(), (now_ms, record));
        self.order.push_back(task_id.to_string());
        let mut evicted = Vec::new();
        while self.entries.len() > max_records {
            let Some(oldest) = self.order.pop_front() else {
                break;
            };
            if self.entries.remove(&oldest).is_some() {
                evicted.push(oldest);
            }
        }
        PutOutcome { expired, evicted }
    }

    /// Read and remove one record. An entry past its retention is
    /// removed and reported as expired rather than a miss.
    pub fn take(&mut self, task_id: &str, now_ms: i64, retention_ms: i64) -> TakeOutcome {
        match self.entries.get(task_id) {
            None => TakeOutcome::Miss,
            Some((fetched, _)) if now_ms - fetched > retention_ms => {
                self.drop_entry(task_id);
                TakeOutcome::Expired
            }
            Some(_) => {
                let (_, record) = self.entries.remove(task_id).unwrap();
                self.order.retain(|id| id != task_id);
                TakeOutcome::Hit(record)
            }
        }
    }

    /// Presence check without consuming, applying retention.
    pub fn peek(&mut self, task_id: &str, now_ms: i64, retention_ms: i64) -> bool {
        match self.entries.get(task_id) {
            None => false,
            Some((fetched, _)) if now_ms - fetched > retention_ms => {
                self.drop_entry(task_id);
                false
            }
            Some(_) => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(state: &str, read: bool) -> TaskRecord {
        TaskRecord {
            task_id: "t1".to_string(),
            client: "local".to_string(),
            state: state.to_string(),
            outcome: Some("answered".to_string()),
            reason: None,
            created_at: "2026-01-01T00:00:00.000Z".to_string(),
            updated_at: "2026-01-01T00:00:00.000Z".to_string(),
            cancel_requested: false,
            read,
        }
    }

    #[test]
    fn restart_rule_marks_unfinished_and_unread() {
        let mut file = RecordsFile {
            v: 1,
            records: vec![
                record("running", false),
                record("done", false),
                record("done", true),
                record("lost", true),
            ],
        };
        assert!(file.mark_restart_lost("2026-01-01T01:00:00.000Z"));
        assert_eq!(file.records[0].state, "lost");
        assert_eq!(file.records[0].reason.as_deref(), Some("restart"));
        assert_eq!(file.records[1].state, "lost");
        assert_eq!(file.records[2].state, "done");
        assert!(!file.mark_restart_lost("2026-01-01T02:00:00.000Z"));
    }

    #[test]
    fn put_evicts_oldest_past_the_cap() {
        let mut file = RecordsFile::default();
        let rec = |id: &str, created: &str| TaskRecord {
            task_id: id.to_string(),
            client: "local".to_string(),
            state: "running".to_string(),
            outcome: None,
            reason: None,
            created_at: created.to_string(),
            updated_at: created.to_string(),
            cancel_requested: false,
            read: false,
        };
        assert!(file.put(rec("a", "2026-01-01T00:00:00.000Z"), 2).is_empty());
        assert!(file.put(rec("b", "2026-01-01T01:00:00.000Z"), 2).is_empty());
        let evicted = file.put(rec("c", "2026-01-01T02:00:00.000Z"), 2);
        assert_eq!(evicted, vec!["a".to_string()]);
        assert!(file.record("a").is_none());
        let replaced = rec("b", "2026-01-01T03:00:00.000Z");
        assert!(file.put(replaced, 2).is_empty());
        assert_eq!(file.records.len(), 2);
        assert_eq!(file.record("b").unwrap().created_at, "2026-01-01T03:00:00.000Z");
    }

    #[test]
    fn save_creates_missing_parent_directory() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "gh-tasks-parent-{}-{nanos}",
            std::process::id()
        ));
        let path = dir.join("nested").join("deeper").join("tasks.json");
        let mut file = RecordsFile::default();
        file.records.push(record("done", true));
        file.save(&path).expect("first save creates parent directories");
        assert!(path.is_file());
        let loaded = RecordsFile::load(&path).unwrap();
        assert_eq!(loaded.records.len(), 1);
        assert_eq!(loaded.record("t1").unwrap().state, "done");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn cache_remove_drops_entry_without_reading() {
        let mut cache = ResultCache::new();
        cache.put("t1", serde_json::json!({"v": 1}), 1_000, 4, 10_000);
        assert!(cache.remove("t1"));
        assert!(!cache.remove("t1"));
        assert!(cache.is_empty());
        assert_eq!(cache.take("t1", 1_000, 10_000), TakeOutcome::Miss);
    }

    #[test]
    fn cache_read_once_retention_and_eviction() {
        let mut cache = ResultCache::new();
        let out = cache.put("t1", serde_json::json!({"v": 1}), 1_000, 2, 10_000);
        assert_eq!(out, PutOutcome::default());
        cache.put("t2", serde_json::json!({"v": 2}), 2_000, 2, 10_000);
        let out = cache.put("t3", serde_json::json!({"v": 3}), 3_000, 2, 10_000);
        assert_eq!(out.evicted, vec!["t1".to_string()]);
        assert_eq!(cache.take("t1", 3_000, 10_000), TakeOutcome::Miss);
        assert_eq!(
            cache.take("t2", 4_000, 10_000),
            TakeOutcome::Hit(serde_json::json!({"v": 2}))
        );
        // Read once: the second take misses.
        assert_eq!(cache.take("t2", 4_000, 10_000), TakeOutcome::Miss);
        assert_eq!(cache.take("t3", 20_000, 10_000), TakeOutcome::Expired);
        assert!(cache.is_empty());
        // An insert purges expired entries and reports them.
        cache.put("t4", serde_json::json!({"v": 4}), 20_000, 4, 10_000);
        let out = cache.put("t5", serde_json::json!({"v": 5}), 31_000, 4, 10_000);
        assert_eq!(out.expired, vec!["t4".to_string()]);
    }
}

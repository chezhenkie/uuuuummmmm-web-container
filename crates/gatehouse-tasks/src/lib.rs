//! Task metadata records: metadata only, never content. Phase 1 loads
//! and validates the records file and applies the restart rule (queued
//! and running records, and done records never read, become lost with
//! reason restart). The ask and result flow and the result cache land
//! in Phase 2.

use serde::{Deserialize, Serialize};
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
}

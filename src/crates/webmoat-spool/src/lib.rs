//! Spool layout helpers: `in/` requests read-only in the container,
//! `out/` results writable. The parent spool stays owner-only while
//! `in/` is readable and `out/` is writable by the non-root container
//! user; the bind mount sees the directory modes directly. The spool
//! is swept on every start and at the end of every batch; a `.part`
//! file is never read.

use serde_json::{json, Value};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use webmoat_intake::TaskSpec;
use webstack_core::create_dir_private;

pub const REQUEST_MAX_BYTES: usize = 32 * 1024;
pub const BATCH_MAX_BYTES: usize = 1024;

pub fn in_dir(spool: &Path) -> PathBuf {
    spool.join("in")
}

pub fn out_dir(spool: &Path) -> PathBuf {
    spool.join("out")
}

pub fn ensure_layout(spool: &Path) -> io::Result<()> {
    create_dir_private(&in_dir(spool))?;
    create_dir_private(&out_dir(spool))?;
    set_spool_dir_modes(&in_dir(spool), &out_dir(spool))
}

#[cfg(unix)]
fn set_spool_dir_modes(in_dir: &Path, out_dir: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(in_dir, std::fs::Permissions::from_mode(0o755))?;
    std::fs::set_permissions(out_dir, std::fs::Permissions::from_mode(0o777))
}

#[cfg(not(unix))]
fn set_spool_dir_modes(_in_dir: &Path, _out_dir: &Path) -> io::Result<()> {
    Ok(())
}

#[cfg(unix)]
fn set_in_file_mode(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o644))
}

#[cfg(not(unix))]
fn set_in_file_mode(_path: &Path) -> io::Result<()> {
    Ok(())
}

pub fn layout_writable(spool: &Path) -> bool {
    [in_dir(spool), out_dir(spool)]
        .iter()
        .all(|d| d.is_dir())
        && probe_writable(&in_dir(spool))
        && probe_writable(&out_dir(spool))
}

fn probe_writable(dir: &Path) -> bool {
    let probe = dir.join(format!(".probe-{}", std::process::id()));
    let ok = std::fs::write(&probe, b"").is_ok();
    if ok {
        let _ = std::fs::remove_file(&probe);
    }
    ok
}

/// Delete every entry under in/ and out/, recursively one tree at a
/// time. Returns the number of top-level entries removed.
pub fn sweep(spool: &Path) -> usize {
    let mut removed = 0usize;
    for dir in [in_dir(spool), out_dir(spool)] {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let done = if path.is_dir() {
                std::fs::remove_dir_all(&path).is_ok()
            } else {
                std::fs::remove_file(&path).is_ok()
            };
            if done {
                removed += 1;
            }
        }
    }
    removed
}

/// Write through a `.part` sibling then rename, so a reader never
/// sees a partial file. Hash hooks for traffic integrity belong in
/// this write loop when the JSON hash field pin settles; no field ships yet.
fn write_part_rename(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let part = path.with_extension("json.part");
    let part = if path.extension().is_some() {
        part
    } else {
        let mut name = path.as_os_str().to_os_string();
        name.push(".part");
        PathBuf::from(name)
    };
    let write = (|| {
        let mut file = std::fs::File::create(&part)?;
        file.write_all(bytes)?;
        file.flush()?;
        drop(file);
        set_in_file_mode(&part)?;
        std::fs::rename(&part, path)
    })();
    if write.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    write
}

/// `in/batch.json` under its 1 KiB cap. The tag is a per-batch
/// selector for the egress listener, never logged by callers.
pub fn write_batch(
    spool: &Path,
    batch_id: &str,
    tag: &str,
    deadline_at: &str,
    max_tasks: usize,
    per_file_bytes: u64,
) -> io::Result<()> {
    let bytes = serde_json::to_vec(&json!({
        "v": 1,
        "batchId": batch_id,
        "tag": tag,
        "deadlineAt": deadline_at,
        "maxTasks": max_tasks,
        "perFileBytes": per_file_bytes,
    }))
    .map_err(io::Error::other)?;
    if bytes.len() > BATCH_MAX_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "batch file over the 1 KiB cap",
        ));
    }
    write_part_rename(&in_dir(spool).join("batch.json"), &bytes)
}

/// One `in/<task-id>.json` request file under the 32 KiB cap. No
/// client id, host list, key, or token budget travels inside.
pub fn write_task(
    spool: &Path,
    spec: &TaskSpec,
    deadline_at: &str,
) -> io::Result<()> {
    let bytes = serde_json::to_vec(&json!({
        "v": 1,
        "taskId": spec.task_id,
        "query": spec.query,
        "urls": spec.urls,
        "engine": spec.engine,
        "deadlineAt": deadline_at,
        "maxBytes": spec.budget.body_bytes,
    }))
    .map_err(io::Error::other)?;
    if bytes.len() > REQUEST_MAX_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "request file over the 32 KiB cap",
        ));
    }
    write_part_rename(&in_dir(spool).join(format!("{}.json", spec.task_id)), &bytes)
}

/// The `in/end` marker that ends a batch drain.
pub fn write_end(spool: &Path) -> io::Result<()> {
    let path = in_dir(spool).join("end");
    std::fs::write(&path, b"")?;
    set_in_file_mode(&path)
}

#[derive(Debug, Clone, PartialEq)]
pub enum ResultReadError {
    Missing,
    /// The result file exceeds `spool.perFileBytes` (16 MiB default).
    Oversize,
    Malformed(String),
}

/// Read one `out/<task-id>.json` result under its byte cap. A `.part`
/// file is never read. Hash verification belongs in this read loop
/// when the JSON hash field pin settles; nothing is trusted from the container.
pub fn read_result(spool: &Path, task_id: &str, cap_bytes: u64) -> Result<Value, ResultReadError> {
    let path = out_dir(spool).join(format!("{task_id}.json"));
    let meta = match std::fs::metadata(&path) {
        Ok(m) => m,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Err(ResultReadError::Missing),
        Err(e) => return Err(ResultReadError::Malformed(format!("stat result: {e}"))),
    };
    if meta.len() > cap_bytes {
        return Err(ResultReadError::Oversize);
    }
    let file = std::fs::File::open(&path)
        .map_err(|e| ResultReadError::Malformed(format!("open result: {e}")))?;
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    // Read at most cap+1 so a racing append cannot balloon memory.
    file.take(cap_bytes + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| ResultReadError::Malformed(format!("read result: {e}")))?;
    if bytes.len() as u64 > cap_bytes {
        return Err(ResultReadError::Oversize);
    }
    serde_json::from_slice(&bytes)
        .map_err(|e| ResultReadError::Malformed(format!("result is not JSON: {e}")))
}

pub fn count_entries(dir: &Path) -> usize {
    std::fs::read_dir(dir)
        .map(|mut entries| entries.by_ref().count())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_and_sweep() {
        let base = std::env::temp_dir().join(format!("webmoat-spool-{}", std::process::id()));
        let spool = base.join("spool");
        ensure_layout(&spool).unwrap();
        assert!(layout_writable(&spool));
        std::fs::write(in_dir(&spool).join("batch.json"), b"{}").unwrap();
        std::fs::write(out_dir(&spool).join("t1.json.part"), b"x").unwrap();
        assert_eq!(sweep(&spool), 2);
        assert_eq!(count_entries(&in_dir(&spool)), 0);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[cfg(unix)]
    #[test]
    fn layout_modes_reach_the_container_user() {
        use std::os::unix::fs::PermissionsExt;
        let base = std::env::temp_dir().join(format!("webmoat-spool-modes-{}", std::process::id()));
        let spool = base.join("spool");
        ensure_layout(&spool).unwrap();
        let mode = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&spool), 0o700);
        assert_eq!(mode(&in_dir(&spool)), 0o755);
        assert_eq!(mode(&out_dir(&spool)), 0o777);
        write_part_rename(&in_dir(&spool).join("batch.json"), b"{}").unwrap();
        write_end(&spool).unwrap();
        assert_eq!(mode(&in_dir(&spool).join("batch.json")), 0o644);
        assert_eq!(mode(&in_dir(&spool).join("end")), 0o644);
        let _ = std::fs::remove_dir_all(&base);
    }
}

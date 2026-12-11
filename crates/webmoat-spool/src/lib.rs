//! Spool layout helpers: `in/` requests read-only in the container,
//! `out/` results writable. The spool is swept on every start and at
//! the end of every batch; a `.part` file is never read. Batch file
//! writes and the container lifecycle land in Phase 2.

use std::io;
use std::path::{Path, PathBuf};
use webstack_core::create_dir_private;

pub fn in_dir(spool: &Path) -> PathBuf {
    spool.join("in")
}

pub fn out_dir(spool: &Path) -> PathBuf {
    spool.join("out")
}

pub fn ensure_layout(spool: &Path) -> io::Result<()> {
    create_dir_private(&in_dir(spool))?;
    create_dir_private(&out_dir(spool))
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
}

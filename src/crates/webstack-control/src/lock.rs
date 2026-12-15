//! Lock acquisition: create_new before the endpoint exists. A live pid
//! with a matching exe is held (exit 4 for run). A dead pid or another
//! image is replaced once. An unreadable lock fails closed. Stale-lock
//! replacement is serialized through a sibling guard file so two
//! starters cannot remove a newly created live lock.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use webstack_core::platform::{instance_identity, ExeIdentity};
use webstack_core::{canonical, exe_matches_instance, pid_alive, write_atomic};
use webstack_types::LockBody;

#[derive(Debug)]
pub enum LockError {
    /// A live matching instance holds the lock; carries its pid.
    Held(u32),
    /// The existing lock could not be read; fail closed.
    Unreadable(String),
    /// A filesystem failure while creating the lock.
    Io(String),
}

pub struct LockGuard {
    path: PathBuf,
    body: LockBody,
}

impl LockGuard {
    pub fn acquire(root: &Path, lock_name: &str, binary: &str) -> Result<Self, LockError> {
        let path = root.join(lock_name);
        let body = LockBody {
            v: 1,
            pid: std::process::id(),
            started: webstack_core::now_iso(),
            phase: "starting".to_string(),
            exe: canonical(&webstack_core::current_exe())
                .display()
                .to_string(),
        };
        let _guard = lock_operation_guard(&path)
            .map_err(|e| LockError::Io(e.to_string()))?;
        match create_new(&path, &body) {
            Ok(()) => {
                return Ok(Self { path, body });
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(LockError::Io(e.to_string())),
        }
        let existing = read_lock(&path).map_err(LockError::Unreadable)?;
        if pid_alive(existing.pid) {
            match instance_identity(
                existing.pid,
                Path::new(&existing.exe),
                root,
                binary,
            ) {
                ExeIdentity::Match | ExeIdentity::Unknown => {
                    return Err(LockError::Held(existing.pid));
                }
                ExeIdentity::Other => {}
            }
        }
        // Dead pid or another image: replace while holding the guard so
        // another starter cannot create between removal and recreation.
        match std::fs::remove_file(&path) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(LockError::Io(e.to_string())),
        }
        match create_new(&path, &body) {
            Ok(()) => Ok(Self { path, body }),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                match read_lock(&path) {
                    Ok(existing) => Err(LockError::Held(existing.pid)),
                    Err(msg) => Err(LockError::Unreadable(msg)),
                }
            }
            Err(e) => Err(LockError::Io(e.to_string())),
        }
    }

    pub fn phase(&self) -> &str {
        &self.body.phase
    }

    pub fn pid(&self) -> u32 {
        self.body.pid
    }

    pub fn body(&self) -> &LockBody {
        &self.body
    }

    /// Rewrite the lock through a temp sibling and rename. The in-memory
    /// phase changes only when the write succeeds.
    pub fn set_phase(&mut self, phase: &str) -> Result<(), String> {
        let mut next = self.body.clone();
        next.phase = phase.to_string();
        let text = serde_json::to_string(&next).map_err(|e| e.to_string())?;
        write_atomic(&self.path, text.as_bytes())
            .map_err(|e| format!("cannot write lock {}: {e}", self.path.display()))?;
        self.body = next;
        Ok(())
    }

    /// Remove the lock only when its pid is this process.
    pub fn release(&self) {
        if let Ok(existing) = read_lock(&self.path) {
            if existing.pid == self.body.pid {
                let _ = std::fs::remove_file(&self.path);
            }
        }
    }
}

impl Drop for LockGuard {
    fn drop(&mut self) {
        self.release();
    }
}

fn lock_operation_guard(lock_path: &Path) -> std::io::Result<std::fs::File> {
    let name = lock_path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "lock".to_string());
    let guard_path = lock_path.with_file_name(format!("{name}.guard"));
    let mut opts = std::fs::OpenOptions::new();
    opts.read(true).write(true).create(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let file = opts.open(&guard_path)?;
    file.lock()?;
    Ok(file)
}

static LOCK_TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn create_new(path: &Path, body: &LockBody) -> std::io::Result<()> {
    create_new_with(path, body, |file, bytes| file.write_all(bytes))
}

fn create_new_with<F>(path: &Path, body: &LockBody, write: F) -> std::io::Result<()>
where
    F: FnOnce(&mut std::fs::File, &[u8]) -> std::io::Result<()>,
{
    let text = serde_json::to_string(body)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "lock".to_string());
    let n = LOCK_TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp = path.with_file_name(format!(
        ".{name}.tmp-{}-{n}",
        std::process::id()
    ));
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut file = opts.open(&tmp)?;
    let result = write(&mut file, text.as_bytes()).and_then(|()| file.flush());
    drop(file);
    if let Err(e) = result {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    let linked = std::fs::hard_link(&tmp, path);
    let _ = std::fs::remove_file(&tmp);
    match linked {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Err(e),
        Err(_) => write_new_direct(path, text.as_bytes()),
    }
}

fn write_new_direct(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut file = opts.open(path)?;
    let result = file
        .write_all(bytes)
        .and_then(|()| file.flush());
    if let Err(e) = result {
        drop(file);
        let _ = std::fs::remove_file(path);
        return Err(e);
    }
    Ok(())
}

pub fn read_lock(path: &Path) -> Result<LockBody, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("cannot read lock {}: {e}", path.display()))?;
    serde_json::from_str(&text)
        .map_err(|e| format!("lock {} is unreadable: {e}", path.display()))
}

/// The lock body when the pid is alive and the exe matches this binary
/// installed in the root or running now.
pub fn lock_live(
    root: &Path,
    lock_name: &str,
    binary: &str,
) -> Option<LockBody> {
    let body = read_lock(&root.join(lock_name)).ok()?;
    if pid_alive(body.pid)
        && exe_matches_instance(body.pid, Path::new(&body.exe), root, binary)
    {
        Some(body)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::sync::{Arc, Barrier, mpsc};

    fn temp_root(label: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "webstack-lock-{label}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_lock_file(root: &Path, name: &str, body: &LockBody) {
        std::fs::write(
            root.join(name),
            serde_json::to_string(body).unwrap(),
        )
        .unwrap();
    }

    #[test]
    fn concurrent_stale_replacements_have_one_winner() {
        let root = temp_root("race");
        let lock_name = "test.lock";
        let stale = LockBody {
            v: 1,
            pid: u32::MAX - 1,
            started: "2026-01-01T00:00:00.000Z".to_string(),
            phase: "starting".to_string(),
            exe: root.join("old-binary").display().to_string(),
        };
        write_lock_file(&root, lock_name, &stale);
        let threads = 8usize;
        let barrier = Arc::new(Barrier::new(threads));
        let (tx, rx) = mpsc::channel();
        for _ in 0..threads {
            let root = root.clone();
            let barrier = barrier.clone();
            let tx = tx.clone();
            std::thread::spawn(move || {
                barrier.wait();
                let result = LockGuard::acquire(&root, lock_name, "testbin");
                let _ = tx.send(result);
            });
        }
        drop(tx);
        let results: Vec<Result<LockGuard, LockError>> = rx.iter().take(threads).collect();
        drop(rx);
        let mut winners = Vec::new();
        let mut held = 0usize;
        for result in results {
            match result {
                Ok(guard) => winners.push(guard),
                Err(LockError::Held(_)) => held += 1,
                Err(other) => panic!("unexpected acquire error: {other:?}"),
            }
        }
        assert_eq!(winners.len(), 1, "exactly one starter must hold the lock");
        assert_eq!(held, threads - 1);
        let body = read_lock(&root.join(lock_name)).unwrap();
        assert_eq!(body.pid, std::process::id());
        assert_eq!(body.pid, winners[0].pid());
        drop(winners);
        assert!(!root.join(lock_name).exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn live_pid_with_foreign_recorded_exe_is_replaced() {
        let root = temp_root("foreign");
        let lock_name = "test.lock";
        let foreign = root.join("foreign-binary");
        std::fs::write(&foreign, b"x").unwrap();
        let stale = LockBody {
            v: 1,
            pid: std::process::id(),
            started: "2026-01-01T00:00:00.000Z".to_string(),
            phase: "ready".to_string(),
            exe: foreign.display().to_string(),
        };
        write_lock_file(&root, lock_name, &stale);
        let guard = LockGuard::acquire(&root, lock_name, "testbin")
            .expect("foreign recorded exe is not this instance");
        let body = read_lock(&root.join(lock_name)).unwrap();
        assert_eq!(body.pid, std::process::id());
        assert_eq!(guard.phase(), "starting");
        drop(guard);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn malformed_or_partial_lock_fails_closed() {
        for text in ["{\"v\":1,\"pid\":", "not json"] {
            let root = temp_root("malformed");
            let lock_name = "test.lock";
            let path = root.join(lock_name);
            std::fs::write(&path, text).unwrap();
            match LockGuard::acquire(&root, lock_name, "testbin") {
                Err(LockError::Unreadable(_)) => {}
                other => panic!("malformed lock must fail closed: {:?}", other.err()),
            }
            assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
            let _ = std::fs::remove_dir_all(&root);
        }
    }

    #[test]
    fn partial_create_write_is_removed() {
        let root = temp_root("partial");
        let path = root.join("test.lock");
        let body = LockBody::default();
        let result = create_new_with(&path, &body, |file, bytes| {
            file.write_all(&bytes[..3])?;
            file.flush()?;
            Err(std::io::Error::new(std::io::ErrorKind::Other, "disk full"))
        });
        assert!(result.is_err());
        assert!(!path.exists(), "partial lock file must be removed");
        let entries = std::fs::read_dir(&root).unwrap().count();
        assert_eq!(entries, 0, "temp lock file must be removed");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn phase_write_failure_is_returned_and_keeps_old_phase() {
        let root = temp_root("phase");
        let lock_name = "test.lock";
        let mut guard = LockGuard::acquire(&root, lock_name, "testbin").unwrap();
        guard.set_phase("ready").unwrap();
        assert_eq!(guard.phase(), "ready");
        assert_eq!(read_lock(&root.join(lock_name)).unwrap().phase, "ready");
        std::fs::remove_dir_all(&root).unwrap();
        let err = guard.set_phase("draining").unwrap_err();
        assert!(!err.is_empty());
        assert_eq!(guard.phase(), "ready");
    }
}

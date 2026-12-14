//! Lock acquisition: create_new before the endpoint exists. A live pid
//! with a matching exe is held (exit 4 for run). A dead pid or another
//! image is replaced once. An unreadable lock fails closed.

use std::path::{Path, PathBuf};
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
        for _attempt in 0..2 {
            match create_new(&path, &body) {
                Ok(()) => {
                    return Ok(Self {
                        path,
                        body,
                    })
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                    let existing = read_lock(&path).map_err(LockError::Unreadable)?;
                    if pid_alive(existing.pid)
                        && exe_matches_instance(
                            Path::new(&existing.exe),
                            root,
                            binary,
                        )
                    {
                        return Err(LockError::Held(existing.pid));
                    }
                    // Dead pid or another image: replace once.
                    let _ = std::fs::remove_file(&path);
                }
                Err(e) => return Err(LockError::Io(e.to_string())),
            }
        }
        match read_lock(&path) {
            Ok(existing) => Err(LockError::Held(existing.pid)),
            Err(msg) => Err(LockError::Unreadable(msg)),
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

    /// Rewrite the lock through a temp sibling and rename.
    pub fn set_phase(&mut self, phase: &str) {
        self.body.phase = phase.to_string();
        if let Ok(text) = serde_json::to_string(&self.body) {
            let _ = write_atomic(&self.path, text.as_bytes());
        }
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

fn create_new(path: &Path, body: &LockBody) -> std::io::Result<()> {
    use std::io::Write;
    let text = serde_json::to_string(body).unwrap_or_default();
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut file = opts.open(path)?;
    file.write_all(text.as_bytes())?;
    file.flush()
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
        && exe_matches_instance(Path::new(&body.exe), root, binary)
    {
        Some(body)
    } else {
        None
    }
}

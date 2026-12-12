//! Atomic sibling writes, root resolution, and small file helpers shared
//! by both binaries.

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Write through a temp sibling and rename, so a reader never sees half a
/// body. On Unix the file is created owner-only (0600).
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "tmp".to_string());
    let n = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp_name = format!("{name}.tmp-{}-{n}", std::process::id());
    let tmp = path.with_file_name(tmp_name);
    let result = (|| {
        let mut opts = std::fs::OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut file = opts.open(&tmp)?;
        file.write_all(bytes)?;
        file.flush()?;
        drop(file);
        std::fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

/// Resolution order: an explicit --config path makes its parent the root;
/// else the environment override; else the platform default folder under
/// the user data directory. One root folder per binary, executable inside.
pub fn resolve_root(
    env_var: &str,
    folder: &str,
    config_arg: Option<&Path>,
) -> PathBuf {
    if let Some(cfg) = config_arg {
        return match cfg.parent() {
            Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
            _ => PathBuf::from("."),
        };
    }
    if let Ok(v) = std::env::var(env_var) {
        if !v.is_empty() {
            return PathBuf::from(v);
        }
    }
    platform_default_root(folder)
}

fn platform_default_root(folder: &str) -> PathBuf {
    if cfg!(windows) {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            if !local.is_empty() {
                return PathBuf::from(local).join(folder);
            }
        }
        if let Ok(profile) = std::env::var("USERPROFILE") {
            if !profile.is_empty() {
                return PathBuf::from(profile)
                    .join("AppData")
                    .join("Local")
                    .join(folder);
            }
        }
        PathBuf::from(folder)
    } else {
        match std::env::var("HOME") {
            Ok(home) if !home.is_empty() => PathBuf::from(home)
                .join(".local")
                .join("share")
                .join(folder),
            _ => PathBuf::from(".local").join("share").join(folder),
        }
    }
}

/// Create a directory owner-only on Unix (0700). No-op when it exists.
pub fn create_dir_private(path: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(path)
    }
    #[cfg(not(unix))]
    {
        std::fs::create_dir_all(path)
    }
}

pub fn managed_marker_present(root: &Path, marker: &str) -> bool {
    root.join(marker).exists()
}

/// Count temp and partial files under the root (depth limited), for the
/// `root clean` status row.
pub fn count_residue(root: &Path) -> usize {
    let mut count = 0usize;
    let mut stack: Vec<(PathBuf, usize)> = vec![(root.to_path_buf(), 0)];
    while let Some((dir, depth)) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.contains(".tmp-") || name.ends_with(".part") {
                count += 1;
            } else if path.is_dir() && depth < 3 {
                stack.push((path, depth + 1));
            }
        }
    }
    count
}

pub fn last_log_line(path: &Path) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .last()
        .map(|l| l.to_string())
}

pub fn display(path: &Path) -> String {
    path.display().to_string()
}

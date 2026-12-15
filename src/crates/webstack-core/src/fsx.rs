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

/// Absolute form of `path`, resolved against the current directory when
/// relative, without requiring the path to exist.
pub fn absolute_path(path: &Path) -> PathBuf {
    std::path::absolute(path).unwrap_or_else(|_| {
        if path.is_absolute() {
            path.to_path_buf()
        } else {
            std::env::current_dir()
                .map(|cwd| cwd.join(path))
                .unwrap_or_else(|_| path.to_path_buf())
        }
    })
}

/// Resolution order: an explicit --config path makes its parent the root;
/// else the environment override; else the platform default folder under
/// the user data directory. One root folder per binary, executable inside.
/// The returned root is absolute.
pub fn resolve_root(
    env_var: &str,
    folder: &str,
    config_arg: Option<&Path>,
) -> PathBuf {
    if let Some(cfg) = config_arg {
        let cfg = absolute_path(cfg);
        return match cfg.parent() {
            Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
            _ => absolute_path(Path::new(".")),
        };
    }
    if let Ok(v) = std::env::var(env_var) {
        if !v.is_empty() {
            return absolute_path(Path::new(&v));
        }
    }
    absolute_path(&platform_default_root(folder))
}

/// Resolve the invocation root and config path together, keeping an
/// explicit config filename and returning both absolute.
pub fn resolve_paths(
    env_var: &str,
    folder: &str,
    config_arg: Option<&Path>,
) -> (PathBuf, PathBuf) {
    match config_arg {
        Some(cfg) => {
            let config = absolute_path(cfg);
            let root = match config.parent() {
                Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
                _ => absolute_path(Path::new(".")),
            };
            (root, config)
        }
        None => {
            let root = resolve_root(env_var, folder, None);
            let config = root.join("config.json");
            (root, config)
        }
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_paths_keeps_custom_name_and_returns_absolute() {
        let cwd = std::env::current_dir().unwrap();
        let rel = Path::new("nested").join("custom.json");
        let (root, config) = resolve_paths("WEBSTACK_FSX_UNUSED_HOME", "app", Some(&rel));
        assert!(root.is_absolute());
        assert!(config.is_absolute());
        assert_eq!(root, cwd.join("nested"));
        assert_eq!(config, cwd.join("nested").join("custom.json"));
        let plain = Path::new("custom.json");
        let (root2, config2) =
            resolve_paths("WEBSTACK_FSX_UNUSED_HOME", "app", Some(plain));
        assert_eq!(root2, cwd);
        assert_eq!(config2, cwd.join("custom.json"));
    }

    #[test]
    fn resolve_root_with_relative_config_is_absolute() {
        let cwd = std::env::current_dir().unwrap();
        let root = resolve_root(
            "WEBSTACK_FSX_UNUSED_HOME",
            "app",
            Some(Path::new("custom.json")),
        );
        assert!(root.is_absolute());
        assert_eq!(root, cwd);
    }
}

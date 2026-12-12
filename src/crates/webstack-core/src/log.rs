//! Hand-rolled log writer: one formatted line per event, 5 MiB rotation to
//! a single `.1` copy, and a write failure never stops the process.

use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

struct Inner {
    file: File,
    size: u64,
}

pub struct Logger {
    path: PathBuf,
    max_bytes: u64,
    inner: Mutex<Inner>,
}

impl Logger {
    pub fn new(path: &Path, max_bytes: u64) -> io::Result<Self> {
        let file = OpenOptions::new().create(true).append(true).open(path)?;
        let size = file.metadata().map(|m| m.len()).unwrap_or(0);
        Ok(Self {
            path: path.to_path_buf(),
            max_bytes,
            inner: Mutex::new(Inner { file, size }),
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn info(&self, msg: &str, fields: &[(&str, String)]) {
        self.line("INFO", msg, fields);
    }

    pub fn warn(&self, msg: &str, fields: &[(&str, String)]) {
        self.line("WARN", msg, fields);
    }

    pub fn error(&self, msg: &str, fields: &[(&str, String)]) {
        self.line("ERROR", msg, fields);
    }

    pub fn line(&self, level: &str, msg: &str, fields: &[(&str, String)]) {
        let mut out = format!("{} {level} {msg}", crate::time::now_iso());
        for (key, value) in fields {
            out.push(' ');
            out.push_str(key);
            out.push('=');
            out.push_str(&sanitize(value));
        }
        out.push('\n');
        let Ok(mut inner) = self.inner.lock() else {
            return;
        };
        if inner.size > 0 && inner.size + out.len() as u64 > self.max_bytes {
            self.rotate(&mut inner);
        }
        if inner.file.write_all(out.as_bytes()).is_ok() {
            inner.size += out.len() as u64;
        }
    }

    fn rotate(&self, inner: &mut Inner) {
        let rotated = rotated_path(&self.path);
        let _ = std::fs::remove_file(&rotated);
        let _ = std::fs::rename(&self.path, &rotated);
        match OpenOptions::new().create(true).append(true).open(&self.path) {
            Ok(file) => {
                inner.file = file;
                inner.size = 0;
            }
            Err(_) => {
                // Keep writing to the old handle if reopening fails.
            }
        }
    }
}

fn rotated_path(path: &Path) -> PathBuf {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    path.with_file_name(format!("{name}.1"))
}

fn sanitize(value: &str) -> String {
    value
        .chars()
        .map(|c| {
            if c.is_whitespace() || c == '=' {
                '_'
            } else {
                c
            }
        })
        .collect()
}

//! Installer and remove shared by both binaries, each carrying its own
//! spec: its own executable beside the installer, previous-copy rules,
//! write-once config, rewritten definitions, dry run, and the 0, 2, 4
//! exit table. The installer never edits any other project's config.

use std::path::{Path, PathBuf};
use webstack_core::{binary_file_name, create_dir_private, current_exe, display, write_atomic, FieldError};
use crate::control::{stop_instance, verify_instance};
use crate::ensure::ensure_instance;
use crate::startup::{self, Registered};

pub struct InstallerSpec {
    pub binary: String,
    pub lock_name: String,
    pub marker_name: String,
    /// Directories to create under the root, slash-separated relatives.
    pub subdirs: Vec<String>,
    pub config_template: Box<dyn Fn(&Path) -> String>,
    /// (root-relative path, file content) rewritten on every install.
    pub definitions: Box<dyn Fn(&Path) -> Vec<(PathBuf, String)>>,
    /// Full check-equivalent validation of the written config.
    pub validate: Box<dyn Fn(&Path, &Path) -> Result<(), FieldError>>,
    /// Extra note lines printed after a successful install.
    pub notes: Vec<String>,
}

fn dest(root: &Path, binary: &str) -> PathBuf {
    root.join(binary_file_name(binary))
}

fn previous_name(binary: &str, slot: Option<u32>) -> String {
    let suffix = match slot {
        Some(n) => format!(".previous.{n}"),
        None => ".previous".to_string(),
    };
    if cfg!(windows) {
        format!("{binary}{suffix}.exe")
    } else {
        format!("{binary}{suffix}")
    }
}

fn bytes_equal(a: &Path, b: &Path) -> bool {
    let (Ok(x), Ok(y)) = (std::fs::read(a), std::fs::read(b)) else {
        return false;
    };
    x == y
}

async fn stop_live(spec: &InstallerSpec, root: &Path) -> Result<(), i32> {
    if verify_instance(root, &spec.lock_name, &spec.binary).is_ok() {
        let code = stop_instance(root, &spec.lock_name, &spec.binary).await;
        if code == 4 {
            eprintln!("FAIL install: cannot stop the running instance");
            return Err(2);
        }
    }
    Ok(())
}

pub async fn run_install(
    spec: &InstallerSpec,
    root: &Path,
    config_path: &Path,
    no_autostart: bool,
    dry_run: bool,
) -> i32 {
    let target = dest(root, &spec.binary);
    if dry_run {
        println!("plan install {} -> {}", display(&current_exe()), display(&target));
        println!("plan stop a live instance before replacing the executable");
        println!("plan create root {} and directories {:?}", display(root), spec.subdirs);
        println!("plan write config {} only when absent", display(config_path));
        for (rel, _) in (spec.definitions)(root) {
            println!("plan rewrite definition {}", display(&root.join(&rel)));
        }
        println!("plan validate the written config");
        if no_autostart {
            println!("plan remove startup entries, write managed marker {}, start none", spec.marker_name);
        } else {
            println!("plan register ensure startup entries, remove managed marker, start through ensure");
        }
        println!("plan dry run: nothing changes, no stop and no start");
        return 0;
    }

    let src = current_exe();
    if !src.is_file() {
        eprintln!("FAIL install: executable beside the installer is missing: {}", display(&src));
        return 2;
    }
    if let Err(code) = stop_live(spec, root).await {
        return code;
    }
    // Root and working directories.
    for rel in std::iter::once(String::new()).chain(spec.subdirs.iter().cloned()) {
        let dir = if rel.is_empty() { root.to_path_buf() } else { root.join(&rel) };
        if let Err(e) = create_dir_private(&dir) {
            eprintln!("FAIL install: cannot create {}: {e}", display(&dir));
            return 2;
        }
    }
    // Executable copy, only when bytes differ, with previous copies.
    let same = target.is_file() && bytes_equal(&target, &src);
    if !same {
        let mut backup: Option<PathBuf> = None;
        if target.is_file() {
            let mut placed = false;
            for slot in std::iter::once(None).chain((2..=9u32).map(Some)) {
                let candidate = root.join(previous_name(&spec.binary, slot));
                if std::fs::rename(&target, &candidate).is_ok() {
                    backup = Some(candidate);
                    placed = true;
                    break;
                }
            }
            if !placed {
                eprintln!("FAIL install: cannot keep a previous copy of {}", display(&target));
                return 2;
            }
        }
        let tmp = root.join(format!("{}.install-tmp-{}", binary_file_name(&spec.binary), std::process::id()));
        let copied = std::fs::copy(&src, &tmp).map(|_| ()).and_then(|_| std::fs::rename(&tmp, &target));
        if let Err(e) = copied {
            let _ = std::fs::remove_file(&tmp);
            if let Some(backup_path) = &backup {
                let _ = std::fs::rename(backup_path, &target);
            }
            eprintln!("FAIL install: cannot copy the executable: {e}");
            return 2;
        }
    }
    // Config written once.
    if !config_path.exists() {
        let text = (spec.config_template)(root);
        if let Err(e) = write_atomic(config_path, text.as_bytes()) {
            eprintln!("FAIL install: cannot write {}: {e}", display(config_path));
            return 2;
        }
    }
    // Definitions rewritten on every install.
    for (rel, content) in (spec.definitions)(root) {
        let path = root.join(&rel);
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Err(e) = write_atomic(&path, content.as_bytes()) {
            eprintln!("FAIL install: cannot write {}: {e}", display(&path));
            return 2;
        }
        #[cfg(unix)]
        if path.extension().map(|e| e == "sh").unwrap_or(false) {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755));
        }
        println!("definition {}", display(&path));
    }
    // Validate the written config with the same validation as check.
    if let Err(e) = (spec.validate)(root, config_path) {
        eprintln!("FAIL install: {e}");
        return 2;
    }
    windows_env_var(&spec.binary, root);
    if no_autostart {
        if startup::remove(&spec.binary, root).is_err() {
            eprintln!("FAIL install: removing startup entries failed");
            return 4;
        }
        let marker = root.join(&spec.marker_name);
        if let Err(e) = write_atomic(&marker, br#"{"version":1,"mode":"managed"}"#) {
            eprintln!("FAIL install: cannot write {}: {e}", display(&marker));
            return 2;
        }
        println!("managed marker {}", display(&marker));
    } else {
        let marker = root.join(&spec.marker_name);
        let _ = std::fs::remove_file(&marker);
        match startup::register(&spec.binary, root, &target, config_path) {
            Ok(Registered::Done) => {}
            Ok(Registered::NoSession) => {
                println!("WARN no autostart: no systemd user session answers");
            }
            Err(code) => return code,
        }
        let code = ensure_instance(root, &spec.binary, &spec.lock_name, &spec.marker_name).await;
        if code != 0 {
            return 2;
        }
    }
    for note in &spec.notes {
        println!("{note}");
    }
    0
}

pub async fn run_remove(
    spec: &InstallerSpec,
    root: &Path,
    dry_run: bool,
) -> i32 {
    let target = dest(root, &spec.binary);
    if dry_run {
        println!("plan stop the instance in {}", display(root));
        println!("plan delete startup entries naming {}", display(root));
        println!("plan delete {} and its previous copies", display(&target));
        println!("plan keep config, tokens, state, logs and spool");
        println!("plan dry run: nothing changes");
        return 0;
    }
    let _ = stop_live_best_effort(spec, root).await;
    if startup::remove(&spec.binary, root).is_err() {
        eprintln!("FAIL remove: deleting startup entries failed");
        return 4;
    }
    let mut targets = vec![target.clone()];
    if let Ok(entries) = std::fs::read_dir(root) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with(&format!("{}.previous", spec.binary)) {
                targets.push(entry.path());
            }
        }
    }
    for path in targets {
        if !path.exists() {
            continue;
        }
        match std::fs::remove_file(&path) {
            Ok(()) => println!("deleted {}", display(&path)),
            Err(_) => println!("kept {}", display(&path)),
        }
    }
    0
}

async fn stop_live_best_effort(spec: &InstallerSpec, root: &Path) {
    if verify_instance(root, &spec.lock_name, &spec.binary).is_ok() {
        let _ = stop_instance(root, &spec.lock_name, &spec.binary).await;
    }
}

fn windows_env_var(binary: &str, root: &Path) {
    if !cfg!(windows) {
        return;
    }
    let var = format!("{}_HOME", binary.to_uppercase());
    match std::env::var(&var) {
        Ok(v) if !v.is_empty() => {
            if Path::new(&v) != root {
                println!("WARN {var}={v} names another root");
            }
        }
        _ => {
            let root_s = root.display().to_string().replace('\'', "''");
            let script = format!(
                "[Environment]::SetEnvironmentVariable('{var}', '{root_s}', 'User')"
            );
            let _ = std::process::Command::new("powershell")
                .args(["-NoProfile", "-NonInteractive", "-Command", &script])
                .status();
        }
    }
}

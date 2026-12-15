//! Installer and remove shared by both binaries, each carrying its own
//! spec: its own executable beside the installer, previous-copy rules,
//! write-once config, rewritten definitions, dry run, and the 0, 2, 4
//! exit table. The installer never edits any other project's config.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use webstack_core::{binary_file_name, create_dir_private, current_exe, display, write_atomic, FieldError};
use crate::control::{stop_instance, verify_instance};
use crate::ensure::ensure_instance;
use crate::lock::lock_live;
use crate::startup::{self, Registered};

static INSTALL_COUNTER: AtomicU64 = AtomicU64::new(0);

pub struct InstallerSpec {
    pub binary: String,
    pub lock_name: String,
    pub marker_name: String,
    /// Directories to create under the root, slash-separated relatives.
    pub subdirs: Vec<String>,
    pub config_template: Box<dyn Fn(&Path) -> String>,
    /// (root-relative path, file content) rewritten on every install.
    /// Receives the resolved root and explicit config path.
    pub definitions: Box<dyn Fn(&Path, &Path) -> Vec<(PathBuf, String)>>,
    /// Full check-equivalent validation of the config at the given path
    /// against the definitions install plans to write, run before any
    /// instance stop or file replacement.
    pub validate: Box<dyn Fn(&Path, &Path, &[(PathBuf, String)]) -> Result<(), FieldError>>,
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

fn previous_names(binary: &str) -> Vec<String> {
    std::iter::once(None)
        .chain((2..=9u32).map(Some))
        .map(|slot| previous_name(binary, slot))
        .collect()
}

fn read_chunk(file: &mut std::fs::File, buf: &mut [u8]) -> std::io::Result<usize> {
    let mut filled = 0usize;
    while filled < buf.len() {
        match file.read(&mut buf[filled..]) {
            Ok(0) => break,
            Ok(n) => filled += n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
    Ok(filled)
}

/// Compare two files in fixed-size chunks without loading either whole.
fn files_equal(a: &Path, b: &Path) -> bool {
    let (mut fa, mut fb) = match (std::fs::File::open(a), std::fs::File::open(b)) {
        (Ok(x), Ok(y)) => (x, y),
        _ => return false,
    };
    match (fa.metadata(), fb.metadata()) {
        (Ok(ma), Ok(mb)) if ma.len() == mb.len() => {}
        _ => return false,
    }
    let mut buf_a = vec![0u8; 64 * 1024];
    let mut buf_b = vec![0u8; 64 * 1024];
    loop {
        let na = match read_chunk(&mut fa, &mut buf_a) {
            Ok(n) => n,
            Err(_) => return false,
        };
        let nb = match read_chunk(&mut fb, &mut buf_b) {
            Ok(n) => n,
            Err(_) => return false,
        };
        if na != nb {
            return false;
        }
        if na == 0 {
            return true;
        }
        if buf_a[..na] != buf_b[..nb] {
            return false;
        }
    }
}

fn check_source_executable(src: &Path) -> Result<(), String> {
    let meta = std::fs::metadata(src).map_err(|e| {
        format!(
            "executable beside the installer is missing: {}: {e}",
            display(src)
        )
    })?;
    if !meta.is_file() {
        return Err(format!(
            "executable beside the installer is not a regular file: {}",
            display(src)
        ));
    }
    std::fs::File::open(src)
        .map(|_| ())
        .map_err(|e| format!("executable beside the installer is unreadable: {}: {e}", display(src)))
}

async fn stop_live(spec: &InstallerSpec, root: &Path) -> Result<(), i32> {
    let live_before = lock_live(root, &spec.lock_name, &spec.binary).is_some();
    let verified = verify_instance(root, &spec.lock_name, &spec.binary).is_ok();
    if !live_before && !verified {
        return Ok(());
    }
    let code = stop_instance(root, &spec.lock_name, &spec.binary).await;
    if code == 0 {
        if lock_live(root, &spec.lock_name, &spec.binary).is_none() {
            return Ok(());
        }
        eprintln!("FAIL install: instance is still running after stop");
        return Err(2);
    }
    if code == 3 && lock_live(root, &spec.lock_name, &spec.binary).is_none() {
        return Ok(());
    }
    eprintln!(
        "FAIL install: cannot stop the running instance (stop exit {code})"
    );
    Err(2)
}

struct TempFileGuard(PathBuf);

impl Drop for TempFileGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn validate_plan(
    spec: &InstallerSpec,
    root: &Path,
    config_path: &Path,
    planned_config: Option<&str>,
    planned_definitions: &[(PathBuf, String)],
) -> Result<(), FieldError> {
    match planned_config {
        Some(text) => {
            let n = INSTALL_COUNTER.fetch_add(1, Ordering::Relaxed);
            let staged = std::env::temp_dir().join(format!(
                "webstack-install-validate-{}-{n}.json",
                std::process::id()
            ));
            let _guard = TempFileGuard(staged.clone());
            write_atomic(&staged, text.as_bytes()).map_err(|e| {
                FieldError::new(
                    "config",
                    format!("cannot stage config validation: {e}"),
                )
            })?;
            (spec.validate)(root, &staged, planned_definitions)
        }
        None => (spec.validate)(root, config_path, planned_definitions),
    }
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
        for (rel, _) in (spec.definitions)(root, config_path) {
            println!("plan rewrite definition {}", display(&root.join(&rel)));
        }
        println!("plan validate the written config and definitions");
        if no_autostart {
            println!("plan remove startup entries, write managed marker {}, start none", spec.marker_name);
        } else {
            println!("plan register ensure startup entries, remove managed marker, start through ensure");
        }
        println!("plan dry run: nothing changes, no stop and no start");
        return 0;
    }

    let src = current_exe();
    if let Err(e) = check_source_executable(&src) {
        eprintln!("FAIL install: {e}");
        return 2;
    }
    // Plan and validate config and definitions before stopping or replacing.
    let planned_config = if config_path.exists() {
        None
    } else {
        Some((spec.config_template)(root))
    };
    let planned_definitions = (spec.definitions)(root, config_path);
    if let Err(e) = validate_plan(
        spec,
        root,
        config_path,
        planned_config.as_deref(),
        &planned_definitions,
    ) {
        eprintln!("FAIL install: {e}");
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
    let same = target.is_file() && files_equal(&target, &src);
    if !same {
        let mut backup: Option<PathBuf> = None;
        if target.is_file() {
            let mut placed = false;
            for slot in std::iter::once(None).chain((2..=9u32).map(Some)) {
                let candidate = root.join(previous_name(&spec.binary, slot));
                if candidate.symlink_metadata().is_ok() {
                    continue;
                }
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
        let n = INSTALL_COUNTER.fetch_add(1, Ordering::Relaxed);
        let tmp = root.join(format!(
            "{}.install-tmp-{}-{n}",
            binary_file_name(&spec.binary),
            std::process::id()
        ));
        let copied = std::fs::copy(&src, &tmp)
            .map(|_| ())
            .and_then(|()| std::fs::rename(&tmp, &target));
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
    if let Some(text) = &planned_config {
        if !config_path.exists() {
            if let Err(e) = write_atomic(config_path, text.as_bytes()) {
                eprintln!("FAIL install: cannot write {}: {e}", display(config_path));
                return 2;
            }
        }
    }
    // Definitions rewritten on every install from the validated plan.
    for (rel, content) in planned_definitions {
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
    windows_env_var(&spec.binary, root);
    if no_autostart {
        if startup::remove(&spec.binary, root, config_path).is_err() {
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
        match std::fs::remove_file(&marker) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => {
                eprintln!("FAIL install: cannot remove {}: {e}", display(&marker));
                return 2;
            }
        }
        match startup::register(&spec.binary, root, &target, config_path) {
            Ok(Registered::Done) => {}
            Ok(Registered::NoSession) => {
                println!("WARN no autostart: no systemd user session answers");
            }
            Err(code) => return code,
        }
        let code = ensure_instance(
            root,
            &spec.binary,
            &spec.lock_name,
            &spec.marker_name,
            config_path,
        )
        .await;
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
    config_path: &Path,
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
    if startup::remove(&spec.binary, root, config_path).is_err() {
        eprintln!("FAIL remove: deleting startup entries failed");
        return 4;
    }
    let mut targets = vec![target.clone()];
    let exact_previous: std::collections::HashSet<String> =
        previous_names(&spec.binary).into_iter().collect();
    if let Ok(entries) = std::fs::read_dir(root) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if exact_previous.contains(&name) {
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;
    use std::sync::{Arc, Mutex};

    fn temp_root(label: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "webstack-installer-{label}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn simple_spec(binary: &str, marker: &str) -> InstallerSpec {
        InstallerSpec {
            binary: binary.to_string(),
            lock_name: format!("{binary}.lock"),
            marker_name: marker.to_string(),
            subdirs: vec!["bridge".to_string(), "logs".to_string()],
            config_template: Box::new(|_root| "{\"v\":1}\n".to_string()),
            definitions: Box::new(|_root, _config| Vec::new()),
            validate: Box::new(|_root, _config, _defs| Ok(())),
            notes: Vec::new(),
        }
    }

    fn write_starting_lock(root: &Path, lock_name: &str) {
        let body = webstack_types::LockBody {
            v: 1,
            pid: std::process::id(),
            started: "2026-01-01T00:00:00.000Z".to_string(),
            phase: "starting".to_string(),
            exe: webstack_core::canonical(&current_exe())
                .display()
                .to_string(),
        };
        std::fs::write(
            root.join(lock_name),
            serde_json::to_string(&body).unwrap(),
        )
        .unwrap();
    }

    #[tokio::test]
    async fn starting_instance_blocks_install_before_replacement() {
        let root = temp_root("starting");
        let spec = simple_spec("webtest", "m.json");
        let config = root.join("config.json");
        let target = root.join(binary_file_name("webtest"));
        std::fs::write(&target, b"old-binary").unwrap();
        write_starting_lock(&root, &spec.lock_name);
        let code = run_install(&spec, &root, &config, true, false).await;
        assert_eq!(code, 2);
        assert_eq!(std::fs::read(&target).unwrap(), b"old-binary");
        assert!(!config.exists());
        assert!(root.join(&spec.lock_name).exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn invalid_config_fails_before_stop_or_replace() {
        let root = temp_root("invalid");
        let mut spec = simple_spec("webtest", "m.json");
        let validated = Arc::new(AtomicBool::new(false));
        let flag = validated.clone();
        spec.validate = Box::new(move |_root, _config, _defs| {
            flag.store(true, Ordering::SeqCst);
            Err(FieldError::new("config", "bad pre-existing config"))
        });
        let config = root.join("config.json");
        std::fs::write(&config, b"not json").unwrap();
        let target = root.join(binary_file_name("webtest"));
        std::fs::write(&target, b"old-binary").unwrap();
        write_starting_lock(&root, &spec.lock_name);
        let code = run_install(&spec, &root, &config, true, false).await;
        assert_eq!(code, 2);
        assert!(
            validated.load(Ordering::SeqCst),
            "validation must run before stop_live"
        );
        assert_eq!(std::fs::read(&target).unwrap(), b"old-binary");
        assert!(root.join(&spec.lock_name).exists());
        assert_eq!(std::fs::read(&config).unwrap(), b"not json");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn undeletable_marker_fails_plain_install_before_start() {
        let root = temp_root("marker");
        let spec = simple_spec("webtest", "m.json");
        let config = root.join("config.json");
        let marker = root.join("m.json");
        std::fs::create_dir(&marker).unwrap();
        let code = run_install(&spec, &root, &config, false, false).await;
        assert_eq!(code, 2);
        assert!(marker.is_dir(), "marker path remains undeleted");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn backup_chain_uses_next_free_previous_slot() {
        let root = temp_root("backup");
        let spec = simple_spec("webtest", "m.json");
        let config = root.join("config.json");
        let target = root.join(binary_file_name("webtest"));
        std::fs::write(&target, b"old-target").unwrap();
        let slot1 = root.join(previous_name("webtest", None));
        let slot2 = root.join(previous_name("webtest", Some(2)));
        let slot3 = root.join(previous_name("webtest", Some(3)));
        std::fs::write(&slot1, b"older-1").unwrap();
        std::fs::write(&slot2, b"older-2").unwrap();
        std::fs::write(&slot3, b"older-3").unwrap();
        let code = run_install(&spec, &root, &config, true, false).await;
        assert_eq!(code, 0);
        assert_eq!(std::fs::read(&slot1).unwrap(), b"older-1");
        assert_eq!(std::fs::read(&slot2).unwrap(), b"older-2");
        assert_eq!(std::fs::read(&slot3).unwrap(), b"older-3");
        let slot4 = root.join(previous_name("webtest", Some(4)));
        assert_eq!(std::fs::read(&slot4).unwrap(), b"old-target");
        assert!(files_equal(&target, &current_exe()));
        // Same bytes on the next install keep the chain unchanged.
        let code = run_install(&spec, &root, &config, true, false).await;
        assert_eq!(code, 0);
        assert_eq!(std::fs::read(&slot4).unwrap(), b"old-target");
        assert!(!root.join(previous_name("webtest", Some(5))).exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn remove_deletes_exact_names_and_keeps_unrelated_prefix_files() {
        let root = temp_root("remove");
        let spec = simple_spec("webtest", "m.json");
        let config = root.join("config.json");
        let target = root.join(binary_file_name("webtest"));
        let prev1 = root.join(previous_name("webtest", None));
        let prev2 = root.join(previous_name("webtest", Some(2)));
        let prev9 = root.join(previous_name("webtest", Some(9)));
        let unrelated = root.join(format!(
            "{}.previous-notes.txt",
            binary_file_name("webtest")
        ));
        let slot10 = root.join(previous_name("webtest", Some(10)));
        for path in [&target, &prev1, &prev2, &prev9, &unrelated, &slot10] {
            std::fs::write(path, b"x").unwrap();
        }
        let code = run_remove(&spec, &root, &config, false).await;
        assert_eq!(code, 0);
        assert!(!target.exists());
        assert!(!prev1.exists());
        assert!(!prev2.exists());
        assert!(!prev9.exists());
        assert!(unrelated.exists(), "unrelated prefix file must be kept");
        assert!(slot10.exists(), "slot above 9 must be kept");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn remove_failed_deletion_reports_kept_and_exits_zero() {
        let root = temp_root("remove-kept");
        let spec = simple_spec("webtest", "m.json");
        let config = root.join("config.json");
        let target = root.join(binary_file_name("webtest"));
        let prev = root.join(previous_name("webtest", None));
        std::fs::write(&target, b"x").unwrap();
        std::fs::create_dir(&prev).unwrap();
        let code = run_remove(&spec, &root, &config, false).await;
        assert_eq!(code, 0);
        assert!(!target.exists());
        assert!(prev.exists(), "undeletable previous path stays kept");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn fresh_install_validates_staged_config_and_planned_definitions() {
        let root = temp_root("validate-plan");
        let config = root.join("custom.json");
        let seen: Arc<Mutex<Option<(PathBuf, Vec<(PathBuf, String)>)>>> =
            Arc::new(Mutex::new(None));
        let seen_spec = seen.clone();
        let mut spec = simple_spec("webtest", "m.json");
        spec.definitions = Box::new(|_root, _config| {
            vec![(PathBuf::from("bridge/test.json"), "{\"v\":1}".to_string())]
        });
        spec.validate = Box::new(move |_root, staged_config, defs| {
            let text = std::fs::read_to_string(staged_config).unwrap();
            assert_eq!(text, "{\"v\":1}\n");
            *seen_spec.lock().unwrap() = Some((staged_config.to_path_buf(), defs.to_vec()));
            Ok(())
        });
        let code = run_install(&spec, &root, &config, true, false).await;
        assert_eq!(code, 0);
        let (staged_path, defs) = seen.lock().unwrap().clone().unwrap();
        assert_eq!(defs.len(), 1);
        assert_eq!(defs[0].0, PathBuf::from("bridge/test.json"));
        assert!(!staged_path.exists(), "validation temp file cleaned up");
        assert!(config.exists());
        assert!(root.join("bridge/test.json").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn files_equal_compares_streamed_chunks() {
        let root = temp_root("equal");
        let a = root.join("a");
        let b = root.join("b");
        let data = vec![7u8; 200_000];
        std::fs::write(&a, &data).unwrap();
        std::fs::write(&b, &data).unwrap();
        assert!(files_equal(&a, &b));
        let mut changed = data.clone();
        *changed.last_mut().unwrap() = 8;
        std::fs::write(&b, &changed).unwrap();
        assert!(!files_equal(&a, &b));
        std::fs::write(&b, &data[..100]).unwrap();
        assert!(!files_equal(&a, &b));
        assert!(!files_equal(&a, &root.join("missing")));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn source_readability_checks_missing_directories_and_permissions() {
        let root = temp_root("source");
        let file = root.join("tool");
        std::fs::write(&file, b"binary").unwrap();
        assert!(check_source_executable(&file).is_ok());
        assert!(check_source_executable(&root).is_err());
        assert!(check_source_executable(&root.join("absent")).is_err());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o000)).unwrap();
            if std::fs::File::open(&file).is_err() {
                let err = check_source_executable(&file).unwrap_err();
                assert!(err.contains("unreadable"), "{err}");
            }
            let _ = std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600));
        }
        let _ = std::fs::remove_dir_all(&root);
    }
}

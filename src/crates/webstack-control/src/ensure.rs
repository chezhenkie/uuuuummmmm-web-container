//! The ensure command: print managed under the marker, report a live
//! lock, or start the installed binary's run detached with stdin closed
//! and output redirected to logs/, then wait up to 60 seconds for a live
//! lock. The detached child inherits no caller pipe, so a captured
//! ensure returns while the instance runs.

use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;
use webstack_core::managed_marker_present;
use crate::lock::lock_live;

pub async fn ensure_instance(
    root: &Path,
    binary: &str,
    lock_name: &str,
    marker_name: &str,
    config_path: &Path,
) -> i32 {
    if managed_marker_present(root, marker_name) {
        println!("managed");
        return 0;
    }
    if let Some(lock) = lock_live(root, lock_name, binary) {
        if lock.phase == "ready" {
            println!("running pid={}", lock.pid);
        } else {
            println!("starting pid={}", lock.pid);
        }
        return 0;
    }
    let stderr_path = root.join("logs").join(format!("{binary}-stderr.log"));
    let stderr_display = stderr_path.display().to_string();
    if !root.is_dir() {
        eprintln!("FAIL ensure: root {} is missing; see {stderr_display}", root.display());
        return 1;
    }
    let logs = root.join("logs");
    if let Err(e) = std::fs::create_dir_all(&logs) {
        eprintln!("FAIL ensure: cannot create {}: {e}; see {stderr_display}", logs.display());
        return 1;
    }
    prepare_log(&logs.join(format!("{binary}-stdout.log")));
    prepare_log(&stderr_path);
    let stdout = match std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(logs.join(format!("{binary}-stdout.log")))
    {
        Ok(f) => f,
        Err(e) => {
            eprintln!("FAIL ensure: cannot open stdout log: {e}; see {stderr_display}");
            return 1;
        }
    };
    let stderr = match std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&stderr_path)
    {
        Ok(f) => f,
        Err(e) => {
            eprintln!("FAIL ensure: cannot open stderr log: {e}; see {stderr_display}");
            return 1;
        }
    };
    let installed = root.join(webstack_core::binary_file_name(binary));
    let mut cmd = Command::new(&installed);
    cmd.arg("run")
        .arg("--config")
        .arg(config_path)
        .stdin(Stdio::null())
        .stdout(Stdio::from(stdout))
        .stderr(Stdio::from(stderr));
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        detach_parent_stdio();
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            eprintln!(
                "FAIL ensure: cannot start {}: {e}; see {stderr_display}",
                installed.display()
            );
            return 1;
        }
    };
    let deadline = tokio::time::Instant::now() + Duration::from_secs(60);
    loop {
        if let Some(lock) = lock_live(root, lock_name, binary) {
            println!("started pid={}", lock.pid);
            return 0;
        }
        match child.try_wait() {
            Ok(Some(_status)) => {
                eprintln!("FAIL ensure: {binary} exited during start; see {stderr_display}");
                return 1;
            }
            Ok(None) => {}
            Err(_) => {}
        }
        if tokio::time::Instant::now() >= deadline {
            eprintln!("FAIL ensure: {binary} did not take the lock in 60 seconds; see {stderr_display}");
            return 1;
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
}

fn prepare_log(path: &Path) {
    // One rotated copy by truncation once the file passes 1 MiB.
    if let Ok(meta) = std::fs::metadata(path) {
        if meta.len() > 1_048_576 {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// Clear the inherit flag on this process's standard handles so a
/// Windows child does not carry the caller's captured pipes.
#[cfg(windows)]
fn detach_parent_stdio() {
    use std::ffi::c_void;
    #[link(name = "kernel32")]
    extern "system" {
        fn GetStdHandle(std_handle: u32) -> *mut c_void;
        fn SetHandleInformation(object: *mut c_void, mask: u32, flags: u32) -> i32;
    }
    const STD_INPUT_HANDLE: u32 = -10i32 as u32;
    const STD_OUTPUT_HANDLE: u32 = -11i32 as u32;
    const STD_ERROR_HANDLE: u32 = -12i32 as u32;
    const HANDLE_FLAG_INHERIT: u32 = 1;
    for id in [STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, STD_ERROR_HANDLE] {
        let handle = unsafe { GetStdHandle(id) };
        if handle.is_null() || handle as isize == -1 {
            continue;
        }
        unsafe {
            SetHandleInformation(handle, HANDLE_FLAG_INHERIT, 0);
        }
    }
}

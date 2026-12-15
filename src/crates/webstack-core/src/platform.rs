//! Pid liveness and exe identity checks, with no extra dependency:
//! a kill(2) probe on Unix and OpenProcess on Windows.

use std::path::{Path, PathBuf};

pub fn binary_file_name(name: &str) -> String {
    if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    }
}

pub fn current_exe() -> PathBuf {
    std::env::current_exe().unwrap_or_default()
}

pub fn canonical(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

fn same_path(a: &Path, b: &Path) -> bool {
    let (ca, cb) = (canonical(a), canonical(b));
    if cfg!(windows) {
        ca.to_string_lossy().to_lowercase() == cb.to_string_lossy().to_lowercase()
    } else {
        ca == cb
    }
}

/// Result of checking a lock against the process that owns its pid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExeIdentity {
    /// The recorded path and the running image both name this binary in
    /// the root or the currently running copy.
    Match,
    /// The recorded path or the running image names another program.
    Other,
    /// The pid is alive but its image could not be read (for example a
    /// protected process that denies access).
    Unknown,
}

fn recorded_candidates(lock_exe: &Path, root: &Path, binary: &str) -> (PathBuf, PathBuf, bool, bool) {
    let root_exe = root.join(binary_file_name(binary));
    let cur_exe = current_exe();
    let recorded_root = same_path(lock_exe, &root_exe);
    let recorded_cur = same_path(lock_exe, &cur_exe);
    (root_exe, cur_exe, recorded_root, recorded_cur)
}

/// Check that `lock_exe` names this binary installed in `root` or the
/// running copy, and that the process owning `pid` actually runs that
/// same image. A reused pid under a foreign image is `Other`.
pub fn instance_identity(
    pid: u32,
    lock_exe: &Path,
    root: &Path,
    binary: &str,
) -> ExeIdentity {
    let (root_exe, cur_exe, recorded_root, recorded_cur) =
        recorded_candidates(lock_exe, root, binary);
    if !recorded_root && !recorded_cur {
        return ExeIdentity::Other;
    }
    match process_image(pid) {
        Some(image) => {
            let matches = (recorded_root && same_path(&image, &root_exe))
                || (recorded_cur && same_path(&image, &cur_exe));
            if matches {
                ExeIdentity::Match
            } else {
                ExeIdentity::Other
            }
        }
        None => {
            if pid_alive(pid) {
                ExeIdentity::Unknown
            } else {
                ExeIdentity::Other
            }
        }
    }
}

/// True when the lock pid's running image and recorded path both name
/// this binary installed in `root` or the copy running right now.
pub fn exe_matches_instance(pid: u32, lock_exe: &Path, root: &Path, binary: &str) -> bool {
    instance_identity(pid, lock_exe, root, binary) == ExeIdentity::Match
}

#[cfg(target_os = "linux")]
fn process_image(pid: u32) -> Option<PathBuf> {
    if pid == 0 {
        return None;
    }
    std::fs::read_link(format!("/proc/{pid}/exe")).ok()
}

#[cfg(all(unix, not(target_os = "linux")))]
fn process_image(_pid: u32) -> Option<PathBuf> {
    None
}

#[cfg(not(any(unix, windows)))]
fn process_image(_pid: u32) -> Option<PathBuf> {
    None
}

#[cfg(windows)]
fn process_image(pid: u32) -> Option<PathBuf> {
    use std::ffi::OsString;
    use std::os::raw::c_void;
    use std::os::windows::ffi::OsStringExt;
    if pid == 0 {
        return None;
    }
    extern "system" {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut c_void;
        fn CloseHandle(handle: *mut c_void) -> i32;
        fn QueryFullProcessImageNameW(
            handle: *mut c_void,
            flags: u32,
            name: *mut u16,
            size: *mut u32,
        ) -> i32;
    }
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if handle.is_null() {
        return None;
    }
    let mut buf = vec![0u16; 32768];
    let mut size = buf.len() as u32;
    let ok = unsafe {
        QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut size)
    };
    unsafe {
        CloseHandle(handle);
    }
    if ok == 0 || size == 0 {
        return None;
    }
    let wide = &buf[..size as usize];
    Some(PathBuf::from(OsString::from_wide(wide)))
}

#[cfg(unix)]
pub fn pid_alive(pid: u32) -> bool {
    if pid == 0 || pid > i32::MAX as u32 {
        return false;
    }
    extern "C" {
        fn kill(pid: i32, sig: i32) -> i32;
    }
    let rc = unsafe { kill(pid as i32, 0) };
    if rc == 0 {
        return !is_zombie(pid);
    }
    // EPERM means the process exists but belongs to another user. A
    // zombie still answers kill but is dead, so report it gone.
    std::io::Error::last_os_error().raw_os_error() == Some(1) && !is_zombie(pid)
}

#[cfg(target_os = "linux")]
fn is_zombie(pid: u32) -> bool {
    let Ok(stat) = std::fs::read_to_string(format!("/proc/{pid}/stat")) else {
        return false;
    };
    // Format: pid (comm) state ... where comm may contain spaces.
    let Some((_, rest)) = stat.rsplit_once(')') else {
        return false;
    };
    rest.split_whitespace().next() == Some("Z")
}

#[cfg(all(unix, not(target_os = "linux")))]
fn is_zombie(_pid: u32) -> bool {
    false
}

#[cfg(windows)]
pub fn pid_alive(pid: u32) -> bool {
    use std::os::raw::c_void;
    if pid == 0 {
        return false;
    }
    extern "system" {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut c_void;
        fn GetExitCodeProcess(handle: *mut c_void, code: *mut u32) -> i32;
        fn CloseHandle(handle: *mut c_void) -> i32;
        fn GetLastError() -> u32;
    }
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    const STILL_ACTIVE: u32 = 259;
    const ERROR_ACCESS_DENIED: u32 = 5;
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if handle.is_null() {
        // Access denied means the process exists but is protected or
        // elevated; treat it as alive/unknown rather than dead.
        return unsafe { GetLastError() } == ERROR_ACCESS_DENIED;
    }
    let mut code: u32 = 0;
    let ok = unsafe { GetExitCodeProcess(handle, &mut code) };
    unsafe {
        CloseHandle(handle);
    }
    ok != 0 && code == STILL_ACTIVE
}

#[cfg(not(any(unix, windows)))]
pub fn pid_alive(_pid: u32) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "webstack-platform-{label}-{}-{}",
            std::process::id(),
            webstack_now_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn webstack_now_nanos() -> u128 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    }

    #[test]
    fn exe_identity_checks_running_image_not_only_recorded_path() {
        let root = temp_root("identity");
        let cur = canonical(&current_exe());
        let pid = std::process::id();
        assert!(exe_matches_instance(pid, &cur, &root, "webmoat-test"));
        // A recorded installed path matches the root binary string but the
        // running image is the test process, so it is not a match.
        let fake_installed = root.join(binary_file_name("installed"));
        std::fs::write(&fake_installed, b"placeholder").unwrap();
        assert!(!exe_matches_instance(
            pid,
            &fake_installed,
            &root,
            "installed"
        ));
        // A foreign recorded path matches neither candidate.
        let foreign = root.join("foreign");
        std::fs::write(&foreign, b"placeholder").unwrap();
        assert!(!exe_matches_instance(pid, &foreign, &root, "installed"));
        // A dead pid is not a live instance even with the current path.
        assert!(!exe_matches_instance(
            999_999_999,
            &cur,
            &root,
            "webmoat-test"
        ));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn pid_alive_bounds_and_self() {
        assert!(!pid_alive(0));
        assert!(!pid_alive(u32::MAX));
        assert!(!pid_alive(i32::MAX as u32 + 1));
        assert!(pid_alive(std::process::id()));
    }
}

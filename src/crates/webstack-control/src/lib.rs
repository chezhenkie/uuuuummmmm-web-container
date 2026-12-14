//! Common process form for webmoat and gatehouse: lock, endpoint file,
//! control token checks, CLI control client, ensure, ensure-only
//! startup entries, and the installer. No executables live here.

pub mod control;
pub mod ensure;
pub mod installer;
pub mod lock;
pub mod startup;
pub mod transport;

pub use control::{
    endpoint_path, fetch_snapshot, read_endpoint, reload_instance, remove_endpoint,
    stop_instance, token_ok, unauthorized, verify_instance, wait_pid_exit, write_endpoint,
};
pub use ensure::ensure_instance;
pub use installer::{run_install, run_remove, InstallerSpec};
pub use lock::{lock_live, read_lock, LockError, LockGuard};

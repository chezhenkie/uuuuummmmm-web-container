//! Shared process primitives for webmoat and gatehouse: UTC timestamps,
//! OS randomness as hex, the log writer, atomic sibling writes, root
//! resolution, secret references, and pid and exe identity checks.
//! No executables live here; both binaries link this crate at build time.

pub mod coding;
pub mod fsx;
pub mod log;
pub mod platform;
pub mod secret;
pub mod time;

pub use fsx::{count_residue, create_dir_private, display, last_log_line, managed_marker_present, resolve_root, write_atomic};
pub use log::Logger;
pub use platform::{binary_file_name, canonical, current_exe, exe_matches_instance, pid_alive};
pub use secret::{FieldError, SecretRef};
pub use time::{format_iso, now_iso, now_ms};

/// Random lowercase hex from OS randomness. `bytes` random bytes become
/// twice as many hex characters.
pub fn random_hex(bytes: usize) -> Result<String, String> {
    let mut buf = vec![0u8; bytes];
    getrandom::fill(&mut buf).map_err(|e| format!("os randomness unavailable: {e}"))?;
    Ok(hex(&buf))
}

pub fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(DIGITS[(b >> 4) as usize] as char);
        out.push(DIGITS[(b & 0x0f) as usize] as char);
    }
    out
}

/// Constant-time equality for token and hash comparison.
pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_renders_lowercase_padded_pairs() {
        assert_eq!(hex(&[]), "");
        assert_eq!(hex(&[0x00, 0x0f, 0xa5, 0xff]), "000fa5ff");
        assert_eq!(hex(&[0x12, 0x34, 0x56, 0x78]), "12345678");
    }
}

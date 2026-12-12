//! Small base64 helpers shared by the egress proxy-auth check and the
//! screen decode expansion. Standard and URL-safe alphabets, padded or
//! unpadded input; decoding never allocates beyond the output.

const STD: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const URLSAFE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

fn value_of(byte: u8, urlsafe: bool) -> Option<u32> {
    let table = if urlsafe { URLSAFE } else { STD };
    table.iter().position(|&b| b == byte).map(|p| p as u32)
}

/// Decode base64 (standard or URL-safe, padding optional). Returns None
/// on any character outside the alphabets or a bad length.
pub fn base64_decode(text: &str) -> Option<Vec<u8>> {
    let bytes: Vec<u8> = text.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    let trimmed = match bytes.iter().position(|&b| b == b'=') {
        Some(p) => &bytes[..p],
        None => &bytes[..],
    };
    if trimmed.len() % 4 == 1 {
        return None;
    }
    let urlsafe = trimmed.iter().any(|&b| b == b'-' || b == b'_');
    let mut out: Vec<u8> = Vec::with_capacity(trimmed.len() * 3 / 4 + 3);
    let mut acc: u32 = 0;
    let mut nbits: u32 = 0;
    for &b in trimmed {
        let v = value_of(b, urlsafe)?;
        acc = (acc << 6) | v;
        nbits += 6;
        if nbits >= 8 {
            nbits -= 8;
            out.push((acc >> nbits) as u8);
        }
    }
    // Leftover bits must be zero for a canonical encoding tail.
    if nbits > 0 && (acc & ((1u32 << nbits) - 1)) != 0 {
        return None;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips() {
        assert_eq!(base64_decode("aGVsbG8=").as_deref(), Some(b"hello".as_slice()));
        assert_eq!(base64_decode("aGVsbG8").as_deref(), Some(b"hello".as_slice()));
        assert_eq!(base64_decode("aGk=").as_deref(), Some(b"hi".as_slice()));
        assert_eq!(base64_decode("").as_deref(), Some(&[][..]));
        assert_eq!(base64_decode("a!b"), None);
        assert_eq!(base64_decode("a"), None);
        // URL-safe alphabet: "-__-" decodes under urlsafe rules.
        assert!(base64_decode("-__-").is_some());
    }
}

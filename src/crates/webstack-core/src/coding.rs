//! Small base64 helpers shared by the egress proxy-auth check and the
//! screen decode expansion. Standard and URL-safe alphabets, padded or
//! unpadded input; no whitespace. Input is scanned in place and decoding
//! never allocates beyond the output.

fn value_of(byte: u8, urlsafe: bool) -> Option<u32> {
    match byte {
        b'A'..=b'Z' => Some((byte - b'A') as u32),
        b'a'..=b'z' => Some((byte - b'a' + 26) as u32),
        b'0'..=b'9' => Some((byte - b'0' + 52) as u32),
        b'+' if !urlsafe => Some(62),
        b'/' if !urlsafe => Some(63),
        b'-' if urlsafe => Some(62),
        b'_' if urlsafe => Some(63),
        _ => None,
    }
}

/// Decode base64 (standard or URL-safe, padding optional). Returns None
/// on any character outside the alphabets, a bad length, malformed
/// padding, trailing data after padding, or non-zero tail bits.
pub fn base64_decode(text: &str) -> Option<Vec<u8>> {
    let bytes = text.as_bytes();
    let mut pad_start = bytes.len();
    let mut urlsafe: Option<bool> = None;
    for (i, &b) in bytes.iter().enumerate() {
        if b == b'=' {
            if pad_start == bytes.len() {
                pad_start = i;
            }
            continue;
        }
        if pad_start != bytes.len() {
            return None;
        }
        let url_char = b == b'-' || b == b'_';
        let std_char = b == b'+' || b == b'/';
        if url_char {
            if urlsafe == Some(false) {
                return None;
            }
            urlsafe = Some(true);
        } else if std_char {
            if urlsafe == Some(true) {
                return None;
            }
            urlsafe = Some(false);
        }
    }
    let data_len = pad_start;
    let pad_len = bytes.len() - pad_start;
    let tail = data_len % 4;
    if tail == 1 {
        return None;
    }
    if pad_len > 0 {
        if bytes[pad_start..].iter().any(|&b| b != b'=') || pad_len > 2 {
            return None;
        }
        if bytes.len() % 4 != 0 {
            return None;
        }
        let expected_pad = match tail {
            2 => 2,
            3 => 1,
            _ => 0,
        };
        if pad_len != expected_pad {
            return None;
        }
    }
    let out_len = (data_len / 4) * 3 + match tail {
        2 => 1,
        3 => 2,
        _ => 0,
    };
    let urlsafe = urlsafe.unwrap_or(false);
    let mut out: Vec<u8> = Vec::with_capacity(out_len);
    let mut acc: u32 = 0;
    let mut nbits: u32 = 0;
    for &b in &bytes[..data_len] {
        let v = value_of(b, urlsafe)?;
        acc = (acc << 6) | v;
        nbits += 6;
        if nbits >= 8 {
            nbits -= 8;
            out.push((acc >> nbits) as u8);
        }
    }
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
        assert_eq!(base64_decode("aGk").as_deref(), Some(b"hi".as_slice()));
        assert_eq!(base64_decode("").as_deref(), Some(&[][..]));
        assert_eq!(base64_decode("YQ==").as_deref(), Some(b"a".as_slice()));
        assert_eq!(base64_decode("-__-").as_deref(), Some(&[0xfb, 0xff, 0xfe][..]));
    }

    #[test]
    fn rejects_invalid_alphabet_length_padding_and_trailing_data() {
        assert_eq!(base64_decode("a!b"), None);
        assert_eq!(base64_decode("a"), None);
        assert_eq!(base64_decode("===="), None);
        assert_eq!(base64_decode("aGk=="), None);
        assert_eq!(base64_decode("aGVsbG8=="), None);
        assert_eq!(base64_decode("aGVsbG8=!!!"), None);
        assert_eq!(base64_decode("aGVsbG8=aGk="), None);
        assert_eq!(base64_decode("aGVs bG8="), None);
        assert_eq!(base64_decode("aG+lbG8-"), None);
        assert_eq!(base64_decode("aGl="), None);
        assert_eq!(base64_decode("aG1="), None);
    }
}

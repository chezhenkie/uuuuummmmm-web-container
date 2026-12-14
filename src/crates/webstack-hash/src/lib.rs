//! Traffic-integrity hashing for proxied bodies.
//!
//! One algorithm and one value shape: BLAKE3, `blake3:` followed by 64
//! lowercase hex characters, over the exact bytes as transferred. The
//! hash runs in this process as a linked library, never as a separate
//! program, and on the loopback hop the carrier is the `bodyHash` head
//! field beside the body, so the bytes hashed are never nested, escaped
//! or re-serialized.
//!
//! Absent is the caller's policy, not this library's: a receiver skips a
//! missing carrier (v1 accepts it) and fails closed on a present but
//! wrong one. A mismatch names the body length and the first eight hex
//! characters from each side, never body bytes.

pub const HEADER: &str = "bodyHash";
pub const PREFIX: &str = "blake3:";

const HEX_LEN: usize = 64;
const SHORT_LEN: usize = 8;

/// One-shot digest of the exact bytes as transferred.
pub fn digest(bytes: &[u8]) -> String {
    format!("{PREFIX}{}", blake3::hash(bytes).to_hex())
}

/// Streaming digest for a copy loop: update per buffer as the bytes are
/// read or written, finish once. One pass, no whole-body buffer.
#[derive(Default)]
pub struct Hasher {
    inner: blake3::Hasher,
}

impl Hasher {
    pub fn new() -> Self {
        Self { inner: blake3::Hasher::new() }
    }

    pub fn update(&mut self, bytes: &[u8]) {
        self.inner.update(bytes);
    }

    pub fn finish(self) -> String {
        format!("{PREFIX}{}", self.inner.finalize().to_hex())
    }
}

/// A present but wrong or malformed hash. Rendering it prints the body
/// length and short prefixes only, so a log line never carries bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mismatch {
    pub body_len: usize,
    pub expected: String,
    pub actual: String,
}

impl std::fmt::Display for Mismatch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "hash-mismatch bodyLength={} expected={} actual={}",
            self.body_len, self.expected, self.actual
        )
    }
}

impl std::error::Error for Mismatch {}

/// Verify a received field over the received bytes, before the caller
/// parses, queues, forwards or acts on them.
pub fn verify(bytes: &[u8], expected: &str) -> Result<(), Mismatch> {
    let actual = digest(bytes);
    if expected == actual {
        return Ok(());
    }
    Err(Mismatch {
        body_len: bytes.len(),
        expected: short(expected),
        actual: short(&actual),
    })
}

/// The value as it may be logged: `blake3:` plus eight lowercase hex
/// characters when the shape is right, otherwise `invalid` with no echo
/// of whatever arrived.
fn short(value: &str) -> String {
    let Some(hex) = value.strip_prefix(PREFIX) else {
        return "invalid".to_string();
    };
    if hex.len() != HEX_LEN || !hex.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) {
        return "invalid".to_string();
    }
    format!("{PREFIX}{}", &hex[..SHORT_LEN])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn algorithm_vectors_match_the_bridge_set() {
        let cases: [(&[u8], &str); 3] = [
            (
                b"",
                "blake3:af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262",
            ),
            (
                b"webmoat gatehouse",
                "blake3:12e063bbec772bfb2bf1d940fcd30455e181ba792e26f628b0235457f5edb390",
            ),
            (
                b"caf\xc3\xa9",
                "blake3:e4e52b2a0ab9d8584bf4b913af316d96865f92f305b17a0d50b6677bd9ec71c0",
            ),
        ];
        for (bytes, expected) in cases {
            assert_eq!(digest(bytes), expected);
            assert!(verify(bytes, expected).is_ok());
        }
    }

    #[test]
    fn streaming_pass_equals_one_shot() {
        let a = b"the exact bytes as transferred";
        let b = b", split across buffers";
        let mut hasher = Hasher::new();
        hasher.update(a);
        hasher.update(b);
        let joined = [a.as_slice(), b.as_slice()].concat();
        assert_eq!(hasher.finish(), digest(&joined));
    }

    #[test]
    fn a_wrong_or_malformed_field_fails_closed_without_bytes() {
        let body = b"{\"answer\":\"secret\"}";
        let good = digest(body);
        let wrong = format!("{PREFIX}{}", "0".repeat(64));

        let m = verify(body, &wrong).unwrap_err();
        assert_eq!(m.body_len, body.len());
        assert_eq!(m.expected, format!("{PREFIX}{}", "0".repeat(8)));
        assert_eq!(m.actual, format!("{PREFIX}{}", &good[PREFIX.len()..PREFIX.len() + 8]));
        assert!(m.to_string().contains("hash-mismatch"));
        assert!(!m.to_string().contains("secret"));

        for bad in ["", "blake3:", &good.to_uppercase(), "sha256:abc", &good[..20]] {
            let m = verify(body, bad).unwrap_err();
            assert_eq!(m.expected, "invalid", "field {bad:?}");
            assert!(!m.to_string().contains("secret"));
        }

        // A tampered body keeps its field and still fails.
        assert!(verify(b"{\"answer\":\"secreu\"}", &good).is_err());
    }
}

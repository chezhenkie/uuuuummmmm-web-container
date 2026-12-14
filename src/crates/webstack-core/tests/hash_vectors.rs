//! Known-answer vectors for the combined hashing set the bridge hub
//! published on 2026-12-14 after collecting the four surfaces. The
//! five shared unkeyed vectors are the bridge set; the three web
//! surface vectors are this repository's. Every input is hashed after
//! decoding, over the exact bytes, never over escaped JSON text and
//! never after re-serialization.

const SHARED_TILE: &str = "---\nid: 77\ntitle: Vector tile\nstatus: messages\npriority: medium\nclass: standard\ncreated: 2026-12-14T00:00:00Z\n---\n\nBody line one.\nBody line two.\n";

const SHARED_ENVELOPE: &str = r#"{"v":1,"id":"0123456789abcdef","kind":"request","bridge":"bridge:kanban","target":{"project":"proj-a","session":null},"action":"read_board","args":{"board":"proj-a"},"reply":null}"#;

const WEB_TASK_SUBMIT: &str = r#"{"v":1,"taskId":"01jg8r6t9k2m4p7q","client":"proj-a","query":"What does the page say about the release date?","urls":["https://example.com/page"],"engine":"chromium","budget":{"bodyBytes":4194304,"answerTokens":512},"deadlineMs":60000,"schema":"record-v1","createdAt":"2026-01-01T10:00:00.000Z"}"#;

const WEB_RECORD: &str = r#"{"v":1,"taskId":"01jg8r6t9k2m4p7q","client":"proj-a","outcome":"answered","reason":null,"answer":"...","quotes":[{"text":"...","url":"https://example.com/page","source":1}],"sources":[{"url":"https://example.com/page","finalUrl":"https://example.com/page","redirects":[],"status":200,"contentType":"text/html","charset":"utf-8","bytes":123456,"fetchedAt":"2026-01-01T10:00:10.000Z","engine":"chromium","truncated":false}],"warnings":[{"rule":"S3","class":"tool_bait","severity":"high","count":1,"sources":[1]}],"partial":false,"createdAt":"2026-01-01T10:00:00.000Z","elapsedMs":4210}"#;

fn digest(bytes: &[u8]) -> String {
    format!("blake3:{}", blake3::hash(bytes).to_hex())
}

#[test]
fn shared_vectors_match_the_bridge_set() {
    let cases: [(&str, &[u8], &str); 5] = [
        (
            "empty",
            b"",
            "blake3:af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262",
        ),
        (
            "short",
            b"foton bridge",
            "blake3:0a534f79752a022900660b747bbf5d460f0edc0a7f89644ae5620fcaf74d41e5",
        ),
        (
            "tile",
            SHARED_TILE.as_bytes(),
            "blake3:9dfa9ebd599518cf6e28512836d4da6f57a04542d24d4a0e75c34e169c331b31",
        ),
        (
            "envelope",
            SHARED_ENVELOPE.as_bytes(),
            "blake3:3d783645fe19b85c229bf7d4798213ec3aaab40062804ca9611badac87d4ce49",
        ),
        (
            "unicode",
            b"caf\xc3\xa9",
            "blake3:e4e52b2a0ab9d8584bf4b913af316d96865f92f305b17a0d50b6677bd9ec71c0",
        ),
    ];
    for (name, bytes, expected) in cases {
        assert_eq!(digest(bytes), expected, "{name}");
    }
    assert_eq!(SHARED_TILE.len(), 145);
    assert_eq!(SHARED_ENVELOPE.len(), 179);
}

#[test]
fn web_surface_vectors_match_our_package() {
    let cases: [(&str, &[u8], &str); 3] = [
        (
            "short",
            b"webmoat gatehouse",
            "blake3:12e063bbec772bfb2bf1d940fcd30455e181ba792e26f628b0235457f5edb390",
        ),
        (
            "task-submit",
            WEB_TASK_SUBMIT.as_bytes(),
            "blake3:381dcc06be6019360608c7c938f87ac88cf04974be042873338da990e7fc39df",
        ),
        (
            "record",
            WEB_RECORD.as_bytes(),
            "blake3:62f6a896d0d110fe373c2eb7e32f231ba6bd29837b2ff0a154880b3637cb86dc",
        ),
    ];
    for (name, bytes, expected) in cases {
        assert_eq!(digest(bytes), expected, "{name}");
    }
    assert_eq!(WEB_TASK_SUBMIT.len(), 295);
    assert_eq!(WEB_RECORD.len(), 583);
}

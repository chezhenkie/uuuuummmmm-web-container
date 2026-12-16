# 08-traffic-hashing.md - traffic-integrity hashing

Status: design specification. Hashing is built on the loopback hop between gatehouse and webmoat (`bodyHash` head fields, library `webstack-hash`, commit 5a88857). This part is the normative home for body-byte hashing: algorithm and value shape, loopback carriers, error shape, library API, pinned vectors and the bridge decisions still open. `02-webmoat.md` section 13 keeps the bridge contract and lifecycle and points here for hashing; `03-gatehouse.md` section 7 keeps the task flow and forward client and points here for the hash carrier on it.
This part covers only the shared value pin and what gatehouse and webmoat ship on the loopback hop. The shared pin (`bodyHash`, BLAKE3, value shape, opt-in by presence with absent accepted in v1) is settled in `foton-api-bridge-proj/docs/specsheet/11-traffic-hashing.md`; carriers of other surfaces are not specified here.

## 1. Scope and place in the chain

- Chain: agent to gatehouse over MCP, gatehouse directly to webmoat over loopback, webmoat to the container. Hashing covers the loopback hop: the `POST /v1/tasks` task submit request body from gatehouse to webmoat and the `GET /v1/tasks/{id}` task state reply body from webmoat to gatehouse.
- The spool read and write loops, the egress copy loop, the container side, the model call, the control endpoints and the bridge line carry no hash field. The container is untrusted: a hash arriving from inside the container is untrusted data and is never trusted. Any spool manifest is produced and verified inside webmoat outside the container. The egress listener has no verifying peer on the public internet, so hashing tunnel bytes there is telemetry only and never a forwarding gate. The batch password value is a per-batch selector and proxy password, not a hash key.
- Hashing runs inside each binary as a linked library (`webstack-hash`), never as a separate hasher process. The library holds no key and persists no digest.
- No shared code: the algorithm comes from the upstream `blake3` crate; `webstack-hash` is workspace-local to this repository.

## 2. Algorithm and value

- Algorithm: unkeyed BLAKE3 (upstream `blake3` crate 1.8.9, pinned in the workspace).
- Field name: `bodyHash`, one spelling.
- Value shape: `blake3:` followed by 64 lowercase hex characters; no other shape is valid.
- Bytes covered: the exact bytes of the body as transferred. Hash after decoding, over those exact bytes, never over escaped JSON text and never after re-serialization.
- Opt-in by presence. Absent is accepted in v1. A present but wrong or malformed value fails closed.
- Unkeyed hashing detects corruption, truncation and wrong-body delivery, not a hand that alters bytes and recomputes the digest; endpoint checks stay the authentication.

## 3. Loopback carrier

- The carrier is an HTTP head field, `bodyHash`, beside the body, never inside the JSON body. A nested body cannot be verified over the exact transferred bytes without re-serialization or unescaping, which the pin forbids; the wrapper formats posted to the bridge hub on 2026-12-14 are withdrawn as the web carrier, while the value and the bytes it covers are unchanged.
- Task submit: gatehouse serializes the task JSON body to bytes, sets `bodyHash` over those exact bytes and sends them unchanged; on the endpoint re-read retry it serializes the same value to identical bytes. webmoat verifies the head field over the exact received bytes before parsing or admission.
- State reply: webmoat serializes the `GET /v1/tasks/{id}` reply once, sets `bodyHash` over those bytes and sends them unchanged. The hash covers the entire serialized `{"ok":true,"data":{...}}` envelope bytes, not only the `record` or `data` member. gatehouse verifies the head field over the exact received bytes before parsing; a 404 reply carries no field.
- Other routes: the forward client computes the head field on any request body it sends (the cancel request carries `{}`) and verifies any reply that carries the field; webmoat verifies only the submit and sets the field only on the task state reply. Absent on either side is accepted in v1.
- A present but wrong or malformed field fails closed. webmoat answers 400 `hash-mismatch` with details `{"length": <body length>, "expected": <short>, "actual": <short>}` and no body bytes. gatehouse maps that submit refusal to tool error `internal` with the same length and short-prefix detail and metadata `lost` with reason `forward` (spec 03 section 7 admission table). On a reply, gatehouse treats the mismatch as a forward transport error carrying the body length and short prefixes only: tool error `unavailable` with `{"reason":"forward"}` and metadata `lost` with reason `forward` (spec 03 section 7). The batch password value is not a hash key.
- Short form: `blake3:` plus the first eight lowercase hex characters of a well-formed value, the literal `invalid` for a malformed value, never received bytes. A mismatch message prints `hash-mismatch bodyLength=<n> expected=<short> actual=<short>` and never body bytes.
- The head field is not logged; the screen log line's `bodyHash` field (spec 02 section 12) is a separate per-page log value over rendered body bytes, not this carrier. The Layer B pilot tool writes that screen-log value into manifest rows under `contentHash`.

## 4. Library API

`src/crates/webstack-hash/src/lib.rs` exports:

- `HEADER` = `bodyHash` and `PREFIX` = `blake3:`.
- `digest(&[u8]) -> String`: one-shot digest of the exact bytes.
- `Hasher::new()`, `update(&mut self, &[u8])`, `finish(self) -> String`: streaming digest for copy loops, one pass, no whole-body buffer.
- `verify(&[u8], &str) -> Result<(), Mismatch>`: verifies a received field over the received bytes before the caller parses, queues, forwards or acts on them. A malformed value returns `Mismatch` with `expected` set to `invalid`.
- `Mismatch { body_len, expected, actual }`: `Display` prints the length and short prefixes only.

Production paths are buffered: gatehouse serializes to a `Vec`, reads the whole reply with `resp.bytes()` and verifies; webmoat verifies buffered request bytes and serializes replies to a `Vec`. The streaming `Hasher` exists and is tested (streaming equals one-shot) but is not wired into production paths; the spool read/write and egress loops keep hooks for the streaming, keyed and file forms (accepted audit finding DOC32; building streaming hashing is new work by spec change).
The carrier sits beside the body bytes, so the `webstack-types` response and error envelopes are unchanged.

## 5. Vectors and tests

The combined vector set was published by the bridge hub on 2026-12-14 and is closed. `src/crates/webstack-core/tests/hash_vectors.rs` pins eight inputs with expected digests and explicit length checks for the 145-byte tile, 179-byte envelope, 295-byte task submit and 583-byte record body.

| name | input bytes | length | digest |
|---|---|---|---|
| shared empty | empty | 0 | blake3:af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262 |
| shared short | ASCII `foton bridge` | 12 | blake3:0a534f79752a022900660b747bbf5d460f0edc0a7f89644ae5620fcaf74d41e5 |
| shared tile | the 145-byte tile, LF, trailing LF | 145 | blake3:9dfa9ebd599518cf6e28512836d4da6f57a04542d24d4a0e75c34e169c331b31 |
| shared envelope | the 179-byte envelope, compact, no trailing newline | 179 | blake3:3d783645fe19b85c229bf7d4798213ec3aaab40062804ca9611badac87d4ce49 |
| shared unicode | UTF-8 bytes `63 61 66 c3 a9` | 5 | blake3:e4e52b2a0ab9d8584bf4b913af316d96865f92f305b17a0d50b6677bd9ec71c0 |
| web short | ASCII `webmoat gatehouse` | 17 | blake3:12e063bbec772bfb2bf1d940fcd30455e181ba792e26f628b0235457f5edb390 |
| web task-submit | the 295-byte task submit body | 295 | blake3:381dcc06be6019360608c7c938f87ac88cf04974be042873338da990e7fc39df |
| web record | the 583-byte record body | 583 | blake3:62f6a896d0d110fe373c2eb7e32f231ba6bd29837b2ff0a154880b3637cb86dc |

The first five rows are the shared unkeyed vectors; the last three are the web surface vectors. The exact input bytes follow and match `src/crates/webstack-core/tests/hash_vectors.rs`.

Shared tile, 145 bytes: these lines joined by LF, ending with LF after `Body line two.`

```
---
id: 77
title: Vector tile
status: messages
priority: medium
class: standard
created: 2026-12-14T00:00:00Z
---

Body line one.
Body line two.
```

Shared envelope, 179 bytes, one line with no trailing newline:

```
{"v":1,"id":"0123456789abcdef","kind":"request","bridge":"bridge:kanban","target":{"project":"proj-a","session":null},"action":"read_board","args":{"board":"proj-a"},"reply":null}
```

Web task submit body, 295 bytes, one line with no trailing newline:

```
{"v":1,"taskId":"01jg8r6t9k2m4p7q","client":"proj-a","query":"What does the page say about the release date?","urls":["https://example.com/page"],"engine":"chromium","budget":{"bodyBytes":4194304,"answerTokens":512},"deadlineMs":60000,"schema":"record-v1","createdAt":"2026-01-01T10:00:00.000Z"}
```

Web record body, 583 bytes, one line with no trailing newline:

```
{"v":1,"taskId":"01jg8r6t9k2m4p7q","client":"proj-a","outcome":"answered","reason":null,"answer":"...","quotes":[{"text":"...","url":"https://example.com/page","source":1}],"sources":[{"url":"https://example.com/page","finalUrl":"https://example.com/page","redirects":[],"status":200,"contentType":"text/html","charset":"utf-8","bytes":123456,"fetchedAt":"2026-01-01T10:00:10.000Z","engine":"chromium","truncated":false}],"warnings":[{"rule":"S3","class":"tool_bait","severity":"high","count":1,"sources":[1]}],"partial":false,"createdAt":"2026-01-01T10:00:00.000Z","elapsedMs":4210}
```

The `webstack-hash` unit tests hold the algorithm vectors, streaming equals one-shot, and the wrong/malformed fail-closed case; the `gatehouse-forward` tests cover the submit head field, reply verification, absent form and fail-closed case against a scripted webmoat; the webmoat process test `body_hash_carrier_verifies_and_fails_closed` covers acceptance, rejection and the state reply field.

## 6. Verification checklist

- A task submit with a correct `bodyHash` head field is accepted; a wrong or malformed field answers 400 `hash-mismatch` with length, expected and actual short forms and no body bytes; an absent field is accepted.
- The state reply carries a `bodyHash` head field that verifies over its exact bytes; gatehouse verifies it before parsing; a present but wrong or malformed reply field fails closed as a transport error with short prefixes only.
- A tampered body with the original field fails verification; a field carrying any value other than `blake3:` plus 64 lowercase hex fails as malformed without echoing received bytes.
- Hashing covers the exact bytes as transferred: hashing after decoding, never escaped JSON text and never a re-serialized body.
- The streaming `Hasher` equals the one-shot digest over the same bytes.
- No hash field exists on spool files, egress tunnel bytes, container responses, model calls, control endpoints or the bridge line, and no key or persisted digest exists in `webstack-hash`.

## 7. Open items

- Keying per transfer, the stream chunk and trailer format, file attachment hashing, and the log and error format for those forms are still undecided in the bridge project (bridge spec 09/11). The streaming, keyed and file forms wait on those decisions; the built carrier is the unkeyed loopback head field above.
- Production paths hash buffered bodies (accepted audit finding DOC32). Streaming hashing on the spool read/write and egress copy loops, or any other route, is new work by spec change with its own vectors.
- The bridge pin accepts an absent `bodyHash` in v1 and adding the field as a new optional field that older versions ignore is the shared pin's design intent (bridge spec 11). No relay carrier is built or specified here.

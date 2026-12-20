# 08-traffic-hashing.md - traffic-integrity hashing

## 1. Scope and place in the chain

Version 1 carries one hash per transfer, `bodyHash`. On the loopback hop the built carrier covers the `POST /v1/tasks` task submit request body from gatehouse to webmoat and the `GET /v1/tasks/{id}` task state reply body from webmoat to gatehouse. Gatehouse `/mcp` carries the same field on `POST /mcp` request bodies and on every `/mcp` reply that carries a body. The bridge reads neither carrier; spool and task content stay outside hashing. The spool, egress copy loop, container, model call, control endpoints and bridge line carry no hash field. The container is untrusted: any hash arriving from inside it is untrusted data and never trusted;
any spool manifest is produced and verified inside webmoat outside the container. Egress tunnel bytes are never a forwarding gate.

Hashing runs inside each binary as workspace library `webstack-hash`, never a separate hasher process, sidecar or external command. The library holds no key and persists no digest. No shared code beyond upstream `blake3` crate; `webstack-hash` is workspace local.

## 2. Algorithm and value

- Algorithm: unkeyed BLAKE3 version 1 (upstream `blake3` crate 1.8.9, pinned in workspace); keying per hop is parked.
- Field name: `bodyHash`, one spelling. Value shape: `blake3:` followed by 64 lowercase hex characters (32-byte digest). A later algorithm takes its own tag in the same `<algorithm>:<hex>` shape; no other shape is valid.
- Bytes covered: exact bytes of the body as transferred, after transport decoding and before parsing, never escaped JSON text and never re-serialization. Sender computes over exact bytes it writes; receiver verifies over exact bytes it reads before parsing, forwarding, delivering or queueing. A proxy that transforms payload verifies received segment then computes a new hash over transformed segment; old hash stays with old segment record.
- Opt-in by presence: absent accepted in v1; present wrong or malformed fails closed. Version 1 is per transfer; a carried content hash separate from `bodyHash` is out of scope and needs its own name if it returns.
- Unkeyed hashing detects corruption, truncation and wrong-body delivery, not a hand that alters bytes and recomputes; it is not authentication or a MAC; access control stays where it is.

## 3. Head-field carriers

### 3.1 Loopback hop

Carrier is HTTP head field `bodyHash` beside body, never inside JSON. Task submit: gatehouse serializes task JSON to bytes, sets `bodyHash` and sends unchanged; webmoat verifies before parsing or admission. State reply: webmoat serializes `GET /v1/tasks/{id}` reply once and sets field over entire serialized `{"ok":true,"data":{...}}` envelope bytes; gatehouse verifies before parsing; 404 carries no field. Other routes: forward client computes head on any request body sent (cancel sends `{}`) and verifies any reply carrying the field; webmoat verifies only submit and sets field only on task state reply. Absent on either side accepted v1.

Present wrong or malformed field fails closed. Webmoat answers 400 `hash-mismatch` with details `{"length": <body length>, "expected": <short>, "actual": <short>}` and no body bytes. Gatehouse maps submit refusal to tool error `internal` with same length and short-prefix detail and metadata `lost` reason `forward`; reply mismatch maps to tool error `unavailable` `{"reason":"forward"}` with metadata `lost` reason `forward`. Short form: `blake3:` plus first eight lowercase hex characters of a well-formed value, literal `invalid` for malformed, never received bytes. Mismatch message prints `hash-mismatch bodyLength=<n> expected=<short> actual=<short>` and never body bytes.
Bodies and full hashes are never logged; head field is not logged. The webmoat screen log `bodyHash` field is a separate per-page content digest over rendered body bytes, not this carrier.

### 3.2 Gatehouse `/mcp`

Carrier is the same HTTP head field `bodyHash` beside JSON-RPC body, never inside JSON-RPC object: on every `POST /mcp` request body from a relay client and every `/mcp` reply that carries a body. Request verification runs in gate middleware over buffered exact received bytes before rmcp handler and JSON-RPC parsing. Present field verified for every client; wrong or malformed fails closed. Client listed in `mcp.requireHashClients` must carry field, so missing fails closed for it; unlisted clients (direct stdio shim and other MCP clients) keep absent-accepted v1. Default list empty leaves existing clients unchanged; relay client id is listed by operator.

Request hash refusal: HTTP 400 with JSON-RPC error body `{"jsonrpc":"2.0","id":null,"error":{"code":-32600,"message":"hash-mismatch","data":{"length":<body length>,"expected":<short>,"actual":<short>}}}` and `bodyHash` over exact error body; missing required field reports expected `invalid`; no body bytes returned; full hashes never logged.

Reply sealing: every `/mcp` reply carrying a body (tool success, tool error, JSON-RPC error, hash-mismatch refusal) carries `bodyHash` over exact serialized response bytes covering whole body. Empty 202 notification acknowledgement and status-only front refusals 401, 429, 405, 503 stay bodyless with no head field; relay maps 401 and 429 by status with body discarded unparsed. The relay is strict peer on this route; gatehouse `mcp.requireHashClients` supplies matching strict inbound rule.

`/mcp` uses same `webstack-hash` library and pin as loopback; request and reply bytes are buffered once for verify and attach; no streaming hasher used.

## 4. Library API

`src/crates/webstack-hash/src/lib.rs` exports: `HEADER` = `bodyHash` and `PREFIX` = `blake3:`; `digest(&[u8]) -> String` one-shot; `Hasher::new()`, `update(&mut self, &[u8])`, `finish(self) -> String` streaming; `verify(&[u8], &str) -> Result<(), Mismatch>` verifying field over received bytes before caller parses/queues/forwards/acts, malformed returns `Mismatch` with expected `invalid`; `Mismatch { body_len, expected, actual }` whose `Display` prints length and short prefixes only.

Production paths are buffered: gatehouse serializes to `Vec`, reads whole reply with `resp.bytes()` and verifies; webmoat verifies buffered request bytes and serializes replies to `Vec`. Streaming `Hasher` exists and is tested (streaming equals one-shot) but is not wired into production paths; spool read/write and egress loops keep hooks for streaming, keyed and file forms; streaming hashing is new work by spec change. Envelopes in `webstack-types` are unchanged because carrier sits beside body bytes.

## 5. Vectors and tests

Closed vector set published by bridge hub on 2026-12-14; `src/crates/webstack-core/tests/hash_vectors.rs` pins eight inputs with expected digests and explicit length checks for 145-byte tile, 179-byte envelope, 295-byte task submit and 583-byte record body.

| Name | Length | Digest |
|---|---:|---|
| shared empty | 0 | `blake3:af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262` |
| shared short (`foton bridge`) | 12 | `blake3:0a534f79752a022900660b747bbf5d460f0edc0a7f89644ae5620fcaf74d41e5` |
| shared tile | 145 | `blake3:9dfa9ebd599518cf6e28512836d4da6f57a04542d24d4a0e75c34e169c331b31` |
| shared envelope | 179 | `blake3:3d783645fe19b85c229bf7d4798213ec3aaab40062804ca9611badac87d4ce49` |
| shared unicode (`caf\xc3\xa9`) | 5 | `blake3:e4e52b2a0ab9d8584bf4b913af316d96865f92f305b17a0d50b6677bd9ec71c0` |
| web short (`webmoat gatehouse`) | 17 | `blake3:12e063bbec772bfb2bf1d940fcd30455e181ba792e26f628b0235457f5edb390` |
| web task-submit | 295 | `blake3:381dcc06be6019360608c7c938f87ac88cf04974be042873338da990e7fc39df` |
| web record | 583 | `blake3:62f6a896d0d110fe373c2eb7e32f231ba6bd29837b2ff0a154880b3637cb86dc` |

Exact input bytes are in `hash_vectors.rs`: shared tile is lines joined by LF ending with LF; shared envelope, task submit and record are one line with no trailing newline. `webstack-hash` unit tests cover algorithm vectors, streaming equals one-shot and wrong/malformed fail-closed; `gatehouse-forward` tests cover submit head field, reply verification, absent form and fail-closed against scripted webmoat; webmoat process test `body_hash_carrier_verifies_and_fails_closed` covers acceptance, rejection and state reply field.

## 6. Verification checklist and open items

- Correct submit `bodyHash` accepted; wrong or malformed answers 400 `hash-mismatch` with length and short prefixes and no body bytes; absent accepted.
- State reply carries verifiable `bodyHash`; gatehouse verifies before parsing; wrong or malformed reply fails closed with short prefixes only.
- Tampered body with original field fails; any value other than `blake3:` plus 64 lowercase hex fails as malformed without echoing received bytes; streaming equals one-shot.
- No hash field on spool files, egress bytes, container responses, external model calls, control endpoints or bridge line; no key, config file, persisted digest or separate hasher exists here.
- `/mcp` strict client missing, wrong, malformed or tampered field answers 400 `hash-mismatch` JSON-RPC error with verifying `bodyHash` head; unlisted absent accepted; wrong or malformed fails closed for every client; every bodied reply sealed; 202 and status-only 401, 429, 405, 503 bodyless; `mcp.requireHashClients` defaults `[]` and validates ids.
- Keying per hop is parked with transport encryption in bridge spec 12; stream chunk/trailer format and file attachment hashing are deferred to paths that own prompt attachments and result files; no carrier here.
- Target: new artifact transfers (screenshots, PDFs, downloads, traces, HAR, video) and the rebuilt task/capability schemas must define their integrity carriers in an owner-approved spec change; no untrusted container hash is trusted.

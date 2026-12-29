# 03-gatehouse.md - gatehouse specification

## 1. Place in the stack

Gatehouse is the MCP entry above webmoat. It authenticates each client's bearer token, admits and tracks tasks, forwards them directly to webmoat over loopback in both modes and returns the record. It holds no browser, model key, credential, screen code or container runtime, never calls the bridge, never starts a container and never reads a webmoat control token.

In bridged mode gatehouse is an on-demand supervised service: stopped by default, started by the bridge on the first web ask after webmoat reaches lock phase `ready`, and stopped at whole-group idle `idleAfterMs` 900000. In standalone mode the OS service manager or the five-minute `ensure` command starts it. Chain in both modes: agent -> gatehouse MCP -> webmoat loopback -> spool -> Firecrawl container.

## 2. Root, lock, endpoint and lifecycle

A root holds `config.json` (strict, installer writes once), `tokens.json` (salted client token hashes, mode 0600 on Unix), optional `tokens/local.token` raw shim token mode 0600, `tasks.json` (task metadata only, capped), `gatehouse.lock`, `endpoint.json` (control pid, port, per-process token), `gatehouse.log` with one rotated copy, `bridge/gatehouse.json`, optional `gatehouse-managed.json` and `logs/` for `ensure` output. No question, answer, URL, quotation, page text, model key or host list is written to any root file; task content never goes to `tasks.json`, logs or errors.

Control endpoint routes: `GET /v1/status`, `POST /v1/stop`, `POST /v1/reload`, `POST /v1/cancel` (cancel by task id); control token required. Same transport rules as webmoat: one request per connection, `Connection: close`, 5 s deadline with 408, body cap 16 KiB, over-cap 413 `oversize`, error envelope. Commands: `install`, `remove`, `ensure`, `run`, `status`, `stop`, `reload`, `check`, `cancel`, `token ...`, `mcp`, `version`. `run` exit 0 clean, 2 config/usage, 3 startup failure (MCP bind, invalid token store, invalid records file), 4 lock held. `status` is a fixed-order plain report, always exits 0.
`check` validates config, token store, shim token state and records file. Lock ready requires pid, canonical executable, started within 30 s and phase `ready`.

## 3. Config

Strict JSON, unknown fields fail, `v` is 1. Relative paths `tokens.file`, `tokens.shimFile` and `records.file` reject absolute paths and `..`; `forward.webmoatEndpoint` and `logging.file` may be absolute. Key fields and bounds:

| Field | Rule or template |
|---|---|
| `mcp.bind`, `mcp.port` | non-empty bind string; fixed port 1024-65535 |
| `mcp.maxBodyBytes`, `mcp.maxInFlightPerClient`, `mcp.requestsPerMinutePerClient`, `mcp.maxConnections` | 8192-1048576 default 32768; 1-16 default 4; 10-600 default 60; default 64 (over cap HTTP 429 with `Retry-After: 1`) |
| `mcp.requireHashClients` | array of valid client ids, default `[]`; listed must send valid `bodyHash` on every `/mcp` POST; unlisted keep absent-accepted v1 |
| `forward.webmoatEndpoint` | path to webmoat `endpoint.json`, required in both modes |
| `task.askWaitMs`, `task.pollMs`, `task.deadlineMs` | 5000-300000 default 60000; 100-5000 default 500; 5000-300000 default 60000 |
| `task.bodyBytes`, `task.answerTokens` | 1-8 MiB default 4194304; 128-1024 default 512 |
| `task.maxUrls`, `task.maxQueryChars` | runtime caps 1-10 default 5 and 1-4000 default 2000; advertised MCP schema stays maxItems 5 and maxLength 2000 |
| `tokens.file`, `tokens.shimClient`, `tokens.shimFile` | relative path; default client `local`; relative path |
| `records.file`, `records.maxRecords` | tasks file; 100-10000 default 1000 |
| `results.retentionMs`, `results.maxRecords` | 60000-900000 default 300000; 32-4096 default 512 |
| `logging.maxBytes` | 1-32 MiB |

A change to `mcp`, `forward`, `records.file` or `logging` requires restart; `reload` returns `restart_required` for those. `task` and `results` apply on reload; token store applies on reload unless `tokens.file` or `shimClient` changed. Reload re-reads `tokens.json` and task limits; exit 0 applied, 1 refused, 3 no instance.

## 4. Token store and token CLI

Format: `gh_` plus 32 lowercase hex characters from OS randomness, one active token per client. `tokens.json` stores client id, label, prefix, SHA-256 hash over 16 salt bytes followed by the UTF-8 token string in hex, timestamps and count; compare in constant time. Raw token never goes to `tokens.json`, logs, argv or MCP results; list and status print client, label and prefix only. One entry per client: `mint` refuses an existing client, `rotate` replaces and invalidates immediately, `revoke` deletes it and removes the shim file when it belongs to `shimClient`. Missing store starts empty; first `mint` creates it; invalid store is a startup failure.

Token CLI commands: `mint --client <id> [--label] [--out] [--dry-run]`, `list [--json]`, `rotate --client <id> [--out] [--dry-run]`, `revoke --client <id> [--dry-run]`, `status`. `--out` writes raw token plus newline atomically and restores prior bytes or removes the file if store save fails. Without `--out` the raw token prints once on stdout and no file is written. Exit codes: 0 success, 2 usage/config, 3 store/write, 4 conflict (mint existing), 5 unknown client, per built CLI table.

## 5. MCP endpoint (built)

- Streamable HTTP at `POST /mcp` on `mcp.bind:mcp.port`; stateless JSON responses, one JSON-RPC object per request, JSON-RPC 2.0. Requests over `mcp.maxBodyBytes` fail 413; rate/per-client limits return 429; connection cap 429 with `Retry-After: 1`; 405 for wrong method; 401 for missing, unknown or revoked bearer token with no detail.
- `initialize` returns `serverInfo` `{"name":"gatehouse","version":"<workspace version 0.7.0>"}`, `capabilities: {"tools":{}}`, supported protocol up to 2025-06-18, no `instructions`. Peer may negotiate older supported version; notifications receive 202 with empty body.
- `tools/list` returns exactly `ask` and `result` with their schemas. `ask` input: `query` (string, advertised maxLength 2000), `urls` (array of 1-5 http/https strings, advertised maxItems 5), optional `engine` enum `chromium|firefox`; no additional properties. `result` input: `taskId` string. Runtime acceptance uses configured caps; schema remains advertised bounds.
- `tools/call` `ask` admits the task, assigns a task id, forwards to webmoat; when done within `task.askWaitMs` it returns the record, otherwise a task id and state with the record readable later by `result` until retention expires. `result` returns the record once, then `not_found` with reason `consumed`; expired returns `not_found` with reason `expired`.
- Tool errors use stable codes (`invalid`, `forbidden`, `unavailable`, `internal`, `not_found`, etc.) with details; a refused admission creates no task record. Quotas: per-client pending max, `queue.maxPending`, `mcp.maxInFlightPerClient`, requests per minute and connection cap.
- Transport hash: every `/mcp` reply carrying a body carries `bodyHash` over exact bytes; request carrier verified before JSON-RPC parsing per spec 08 section 3.2. Refusal is HTTP 400 JSON-RPC error `-32600` message `hash-mismatch` with length/expected/actual short forms and own bodyHash header. 202 and status-only 401, 429, 405, 503 stay bodyless.

## 6. Task flow

`ask` validates schema and inputs, maps admission errors to MCP tool errors without creating a record, and sends `POST /v1/tasks` to webmoat's loopback endpoint with `bodyHash` head over exact serialized bytes. It retries once on a refused submit and polls `GET /v1/tasks/{id}` (500 ms default) until record, wait timeout or deadline. Webmoat refusal maps to tool error `internal` with metadata `lost` reason `forward` for hash mismatch, or the named admission code for validation. A running task outlives `askWaitMs`: `ask` returns task id/state; `result` reads cached record later.

Task records in `tasks.json` are metadata only: id, client, state, timestamps, outcome and reason, consumed flag, expiry; no query, URL, quote or content. Completed result cache is in memory/disk-limited according to `results.retentionMs` and `results.maxRecords`; a second read answers `not_found` `consumed`. `cancel` control route forwards cancellation to webmoat if the task is still owned; queued cancels complete `cancelled`. Startup marks previously in-flight tasks lost or interrupted according to record rules.

## 7. Stdio shim

`gatehouse mcp` is a stdio shim that reads newline-delimited JSON-RPC on stdin, forwards each request to the configured MCP HTTP listener with the shim token from `tokens/local.token`, re-reads config and token on every request, and retries once after reloading on 401. The raw token stays in that file; the agent host never carries it in its own config. Shim output is newline-delimited JSON-RPC responses. Token CLI `mint --out tokens/local.token` (or rotate) provisions it.

## 8. Status, logging and bridge start/stop behaviour

Plain `status` prints fixed-order rows for binary/version, root, config, lock, endpoint, MCP bind, forward target reachability, tasks, clients, tokens store and shim state, last task, root cleanliness and log tail; always exits 0. `--json` returns snapshot. Logs rotate at `logging.maxBytes` to one `.1` copy; no task content, tokens or secret values. Gatehouse logs `ready`, `stopped`, task completion, forward failures and save failures.

Gatehouse has no bridge endpoint contact; the bridge starts and stops it as an on-demand service under `bridge/gatehouse.json`, with `idleAfterMs` 900000 as the whole-group idle stop. Stop sequence: reject new asks, let in-flight `result` finish and cache, flush `tasks.json` and token last-used values, remove endpoint, phase `draining`, remove lock, exit 0; forwarded tasks continue in webmoat and unread results are lost.

## 9. Target capability surface

The rebuild extends MCP tools beyond `ask`/`result` only through an explicitly approved architecture plan that keeps authentication, bodyHash carriers, quotas, records and prompt defense boundaries intact. Required capability categories are scrape and parse, map, crawl, batch scrape, local search, structured extract and LLM formats, direct browser control and session/artifact retrieval; exact tool names, schemas, wait/poll behavior, artifact result shapes and task record fields must be specified and tested before building. The built fetch-only schema above describes the code today, not the final capability bar.

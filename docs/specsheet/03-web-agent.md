# 03-web-agent.md - web-agent specification

Status: design specification. Design only; nothing here runs. This document is the normative home for the agent-facing daemon. `01-system-plan.md` is the authority for the zones and the chain, `AGENT-NOTES-WEBCONTAINER.md` for the service-level decisions, `02-webmoat.md` for the task envelope, record and task routes, and `foton-api-bridge-proj/docs/specsheet/02-service-definitions.md`, `04-readiness-and-lifecycle.md` and `06-web-stack.md` for the bridge definition and lifecycle. Bridge spec 10 is the relay control line only: the bridge calls no daemon control route and reads no daemon control token.
`web-agent` is the current name; the naming step may rename it across the bridge, the installer and these documents.

## 1. Place in the stack

The daemon is the MCP entry above webmoat. It authenticates each client's bearer token, admits and tracks tasks, forwards them to webmoat through the client's frontend server in bridged mode or directly over loopback standalone, and returns the record. It holds no browser, no model key, no host list, no screen and no task content in persistent state.

| the daemon owns | the daemon does not own |
|---|---|
| MCP listener and per-client bearer tokens | browser authentication |
| token store and token CLI | host lists, quotas for the task queue |
| admission, task ids, task metadata | screening, model calls, the record |
| forwarding client to the frontend server or webmoat | the container and the bridge records |
| result cache and read-once delivery | the frontend server's local endpoint and start request |
| lock, status, local control endpoint | the MCP model keys |

The chain in bridged mode is agent to daemon (MCP) to frontend server (start request and forward) to webmoat, then to the Firecrawl container, which runs on Docker or Podman. The daemon never calls the bridge, never runs a container runtime and never reads webmoat's control token. The frontend server is the only start requester; the daemon's task submit is what triggers the start request. In standalone the frontend server is absent and the daemon calls webmoat's task endpoint directly.

The daemon is resident in bridged mode with no TTL (`idleAfter: null`), kept beside the frontend server. It has no dependency on the frontend server: it retries the submit once on a refused connection. In standalone the OS service manager or the five-minute `ensure` watchdog starts it.

## 2. Root and files

Root resolution: `WEB_AGENT_HOME`, else `%LOCALAPPDATA%\web-agent` on Windows and `~/.local/share/web-agent` on Linux. The root is per user; on Windows the inherited `%LOCALAPPDATA%` ACL is the boundary, and on Unix the root is `0700`.

| path | purpose |
|---|---|
| `config.json` | strict config; installer writes once |
| `tokens.json` | hashed client tokens, `0600`, owner-only |
| `tokens/local.token` | raw token for the stdio shim, `0600`; optional |
| `tasks.json` | task metadata only, capped; no content |
| `web-agent.lock` | lock JSON, readiness source for the bridge |
| `endpoint.json` | local control endpoint, pid, port and per-process token |
| `web-agent.log` | log, one rotated copy |
| `bridge/web-agent.json` | bridge definition for the process |
| `web-agent-managed.json` | managed-install marker `{"version":1,"mode":"managed"}` for `ensure`; the bridge never reads it |
| `logs/web-agent-stdout.log`, `logs/web-agent-stderr.log` | `ensure` child output, 1 MiB rotation |

No question, answer, URL, quotation, page text, model key or host list is written to any of these files. `tasks.json` carries metadata only; `tokens.json` carries salted hashes and prefixes, never a raw token. The result cache is memory only.

## 3. Lock, endpoint and lifecycle

Lock body:

```json
{"v":1,"pid":1234,"started":"2026-01-01T10:00:00.000Z","phase":"starting","exe":"C:\\Users\\user\\AppData\\Local\\web-agent\\web-agent.exe"}
```

- Acquired with `create_new` before the control endpoint exists. A live matching pid and exe is reported and the process exits 4. A dead pid or another image is replaced once. An unreadable lock fails closed with exit 4. The exe comparison is case-insensitive on Windows.
- `phase` is `starting`, `ready` or `draining`, rewritten through a temp sibling and a rename. A body without a phase reads as `starting`.
- Ready means the MCP listener is bound and the lock holds `ready`. The frontend server and webmoat are not part of readiness; the daemon retries them. The model key is webmoat's and irrelevant here.
- The lock is removed on clean exit only when its pid matches.
- The bridge reads `pid`, `started`, `exe` and `phase` from the lock and never parses `status` for readiness. A pid alone is not evidence: the canonical exe must match the child and `started` is a secondary check within the 30 second tolerance of bridge spec 04, because it is written at lock acquisition, after process start.

Control endpoint body:

```json
{"v":1,"pid":1234,"port":51234,"token":"0123456789abcdef0123456789abcdef","started":"2026-01-01T10:00:00.000Z"}
```

- Bound on `127.0.0.1:0`; the token is 32 lowercase hex from OS randomness, fresh per process, never logged and never in argv. Written `0600`, replaced atomically on every start, removed on clean exit.
- The bridge never reads the token; it may read the file pid and presence only, to tell a missing endpoint from a dead pid. The CLI reads the token for the control routes and re-reads the file once on a 401, retrying the request once, because a restart writes a new token. The MCP listener is separate and fixed; it is not this file.
- The JSON status snapshot is the machine read for the CLI, which composes the plain `status` rows from it. The bridge runs `status` off the supervisor loop for display and never gates readiness on it, and it calls no control route: stop goes through the declared `web-agent stop` command.
- The lock's `create_new` rejects a second instance before the endpoint exists. The second run logs the pid and exits 4.

Control routes:

| route | method | auth | purpose |
|---|---|---|---|
| `/v1/status` | GET | control token | JSON snapshot for the CLI |
| `/v1/stop` | POST | control token | graceful stop |
| `/v1/reload` | POST | control token | reload the token store and task limits |
| `/v1/cancel` | POST | control token | cancel a task by id |

One request per connection, `Connection: close`, head cap 8 KiB, body cap 16 KiB, request deadline 5 s. Responses use the `{"ok":true,"data":{...}}` / `{"ok":false,"error":{...}}` envelope. The status snapshot is `{"v":1,"pid","phase","uptimeMs","mcp":{"bind","port"},"forward":{"mode","reachable"},"tasks":{"pending","done","lost"},"clients"}`. The control endpoint is for the CLI; the bridge reads the lock and runs `status` for display.

CLI:

```text
web-agent run --config <path>
web-agent status [--config <path>]
web-agent stop [--config <path>]
web-agent ensure [--config <path>]
web-agent reload [--config <path>]
web-agent cancel <task-id> [--config <path>]
web-agent check [--config <path>]
web-agent mcp [--config <path>]
web-agent token mint --client <id> [--label <text>] [--out <file>] [--dry-run]
web-agent token list [--json]
web-agent token rotate --client <id> [--out <file>]
web-agent token revoke --client <id> [--dry-run]
web-agent token status
web-agent version
```

- `run` exit codes: 0 clean stop, 2 config or usage, 3 startup failure (MCP bind, an invalid token store, an unwritable records directory), 4 lock held.
- `status` always exits 0 and is a report, never a readiness gate.
- `stop` posts `/v1/stop` with the control token and waits 10 s for the pid; exit 0 stopped, 1 still running, 3 no instance, 4 a failed request.
- `ensure` prints `managed` and exits 0 under `web-agent-managed.json`; a live lock prints `running pid=N` or `starting pid=N`; otherwise it starts `run` detached with stdin closed and output redirected to `logs/` and waits up to 60 s for the lock, printing `started pid=N`. A failed start exits 1 and names the log. The detached child inherits no caller pipe, so a captured `ensure` or install returns while the daemon runs.
- `reload` re-reads `tokens.json` and the `task` limits; exit 0 applied, 1 refused, 3 no instance.
- `cancel` posts `/v1/cancel`; exit 0 cancelled or pending, 1 already done, 3 no instance, 4 not found.
- `check` validates config, the token store, the shim token state and the records file; prints mode, MCP endpoint, forward target, clients and shim state; exits 0 or 2.
- `mcp` is the stdio shim in section 11, not a supervised process.
- `token` verbs are in section 5.

Stop sequence:

1. Close MCP intake. New tool calls get a transport `503` while stopping.
2. In-flight `ask` calls return a tool error `unavailable` with `stopping`; `result` calls finish and are written to the cache if already fetched.
3. Flush `tasks.json` and the token `lastUsedAt` values; remove the endpoint file, set phase `draining`, remove the lock, exit 0.
4. Forwarded tasks are not cancelled. They continue in webmoat; an unread result is lost on restart. No container is touched.

The bridge's 10 s `stopGraceMs` and the declared `web-agent stop` command with a 20000 ms timeout cover the sequence. Exit 0 is a clean reap; exit 1 means still running and the bridge terminates its job object or cgroup; exit 3 means no instance and the bridge does not kill a pid named only by a stale endpoint file.

## 4. Configuration

Strict JSON, unknown fields fail, `v` is 1. Paths are root-relative unless absolute.

```json
{
  "v": 1,
  "mcp": {
    "bind": "127.0.0.1",
    "port": 8898,
    "maxBodyBytes": 32768,
    "maxInFlightPerClient": 4,
    "requestsPerMinutePerClient": 60,
    "maxConnections": 64
  },
  "forward": {
    "mode": "bridged",
    "frontendServerEndpoint": "<frontend server root>/endpoint.json"
  },
  "task": {
    "askWaitMs": 60000,
    "pollMs": 500,
    "deadlineMs": 60000,
    "bodyBytes": 4194304,
    "answerTokens": 512,
    "maxUrls": 5,
    "maxQueryChars": 2000
  },
  "tokens": {
    "file": "tokens.json",
    "shimClient": "local",
    "shimFile": "tokens/local.token"
  },
  "records": { "file": "tasks.json", "maxRecords": 1000 },
  "results": { "retentionMs": 300000, "maxRecords": 512 },
  "logging": { "file": "web-agent.log", "maxBytes": 5242880 }
}
```

| block | rules |
|---|---|
| `mcp.bind` | `127.0.0.1` or `0.0.0.0`; a name is resolved at load |
| `mcp.port` | 1024 to 65535; fixed for the install, not the control endpoint |
| `mcp.maxBodyBytes` | 8192 to 1048576, default 32768 |
| `mcp.maxInFlightPerClient` | 1 to 16, default 4 |
| `mcp.requestsPerMinutePerClient` | 10 to 600, default 60 |
| `mcp.maxConnections` | connection cap; default 64, above it the listener refuses the connection |
| `forward.mode` | `bridged` or `standalone`; exactly one endpoint |
| `forward.frontendServerEndpoint` | bridged only; path to the frontend server endpoint file |
| `forward.webmoatEndpoint` | standalone only; path to webmoat's `endpoint.json` |
| `task.askWaitMs` | 5000 to 300000, default 60000 |
| `task.pollMs` | 100 to 5000, default 500 |
| `task.deadlineMs` | 5000 to 300000, default 60000 |
| `task.bodyBytes` | 1 to 8 MiB, default 4194304 |
| `task.answerTokens` | 128 to 1024, default 512 |
| `task.maxUrls` | 1 to 10, fixed at 5 in v1 |
| `task.maxQueryChars` | 1 to 4000, fixed at 2000 in v1 |
| `tokens.file` | bare file or root-relative path; rejects `..` |
| `tokens.shimClient` | client id; default `local` |
| `tokens.shimFile` | root-relative path; rejects `..` |
| `records.maxRecords` | 100 to 10000, default 1000 |
| `results.retentionMs` | 60000 to 900000, default 300000 |
| `results.maxRecords` | 32 to 4096, default 512 |
| `logging.maxBytes` | 1 to 32 MiB |

Cross-checks at load:

- `forward.mode` is `bridged` and `frontendServerEndpoint` is set, or `standalone` and `webmoatEndpoint` is set. Both or neither fails.
- The token store, when present, is valid JSON and is owner-only on Unix. A missing store starts empty; the first `token mint` creates it. An invalid store is a startup failure.
- The records file may be absent and is created on first write; its directory must exist and be writable.
- The shim file is optional; a missing file is reported by `status` and `check` but does not stop the daemon.
- The MCP port is not the bridge's, not webmoat's control port and not the daemon's control port. A bind failure exits 3.
- A change to `mcp`, `forward`, `records.file` or `logging` requires a restart; `reload` returns `restart_required` for those. `task`, `results` and the token store apply on reload.

## 5. Token store and token CLI

Format: `wa_` plus 32 lowercase hex characters from OS randomness, 128 bits. One active token per client. The store is `tokens.json`:

```json
{
  "v": 1,
  "tokens": [
    {
      "client": "proj-a",
      "label": "opencode",
      "prefix": "wa_1a2b3c4d",
      "salt": "0123456789abcdef0123456789abcdef",
      "hash": "9f2c...64 hex...",
      "createdAt": "2026-01-01T10:00:00.000Z",
      "lastUsedAt": null
    }
  ]
}
```

- `hash` is SHA-256 over the 16 salt bytes followed by the UTF-8 token string, hex. The token is high entropy, so a fast hash is sufficient; the salt prevents a precomputed table. Compare in constant time.
- The store is `0600` on Unix, owner-only under the root ACL on Windows, written through a temp sibling and a rename. Unknown fields and duplicate client ids fail.
- `lastUsedAt` is updated in memory and flushed at most once per minute and on stop; a stale value is acceptable.
- The token is never written to `tokens.json`, a log, argv or the MCP result. `list`, `status` and errors print the client, label and prefix only.
- One client per entry. `mint` refuses an existing client; `rotate` replaces it and invalidates the old token immediately; `revoke` deletes it. A missing store is created by the first `mint`; the daemon starts with an empty store and refuses every token until one exists.

Token CLI rules:

| verb | behaviour |
|---|---|
| `mint --client <id>` | create the entry, print the raw token once, or write it to `--out` and print the path and prefix |
| `mint` on an existing client | exit 4 `conflict`; use `rotate` |
| `rotate --client <id>` | new token and salt, replace the entry, print once or write to `--out`; the old token fails at the next request |
| `revoke --client <id>` | delete the entry; when the client is `tokens.shimClient`, delete the shim file; exit 0 or 3 |
| `list [--json]` | client, label, prefix, created, last used; never a token |
| `status` | store path and mode, entries, shim file state `present|missing|stale`, `result: ok|incomplete`; exit 0 or 3 |
| `--dry-run` | print the plan, write nothing, print no token |
| `--out <file>` | write the raw token `0600` through a temp sibling and a rename; print the path and prefix |

- A successful store write is followed by a best-effort `POST /v1/reload` so a running daemon swaps the store without a restart. If the daemon is not running, the CLI prints `reload: skipped`; if the reload fails, it prints `FAIL reload` and the next start or reload applies the store.
- The raw token is not accepted as a CLI argument and is not read from the environment by the CLI. The token is generated in the process.
- The shim token file contains the raw token and a trailing newline, `0600`. `mint --client local --out tokens/local.token` is the supported provisioning; `rotate` rewrites it; `revoke --client local` deletes it.
- `status` computes the shim file's hash and compares it with the store entry without printing either. `stale` means the file's token is not the current entry.
- Token verb exit codes: 0 ok, 2 usage or config, 3 not found or incomplete, 4 refused, conflict or write failure.

A client id is `^[a-z0-9][a-z0-9_-]{0,63}$`. The id must also exist in webmoat's `clients` map; the daemon does not read that map. A token for a client webmoat does not know yields a 403 `unknown_client` at the first task, which the daemon reports as an internal error and logs as a configuration mismatch.

## 6. MCP surface

The MCP listener is a fixed port from `config.mcp`, separate from the control endpoint. It speaks MCP Streamable HTTP:

- Endpoint `/mcp`, POST only. GET and DELETE return 405; there are no server-initiated messages.
- Request bodies are one JSON-RPC 2.0 object, not a batch. Body cap `mcp.maxBodyBytes` (32 KiB default). Response cap 64 KiB.
- `Content-Type: application/json`. The client may send `Accept: application/json, text/event-stream`; the daemon answers `application/json`. A notification gets HTTP 202 with an empty body.
- Every POST requires `Authorization: Bearer <raw token>`. A missing, malformed, unknown or revoked token gets 401 with `WWW-Authenticate: Bearer` and no detail. The token is hashed and compared in constant time; the match yields the client id.
- The listener is stateless: no `Mcp-Session-Id` is issued, and a supplied one is ignored for identity and quota. Session ids are correlation only and may appear in logs, never in task metadata as an authority.
- The listener binds `mcp.bind`. Remote clients need `0.0.0.0` and a private link or a TLS terminator; the daemon terminates no TLS and sets no CORS headers. It is an agent-facing listener, not a browser-facing one.
- Rate limit: `mcp.requestsPerMinutePerClient` and `mcp.maxInFlightPerClient` per client; over the limit returns 429 with `Retry-After: 1`. The connection cap is `mcp.maxConnections`; above it the listener refuses the connection.
- Timeouts: request read 10 s; `ask` handler up to `task.askWaitMs` plus 5 s; other tool calls 10 s. The client's own execution timeout is not the queue budget; the task id path removes that dependency.

JSON-RPC:

| method | answer |
|---|---|
| `initialize` | `protocolVersion` echoed when supported, else the daemon's latest, `capabilities: {"tools":{}}`, `serverInfo: {"name":"web-agent","version":"0.1.0"}` |
| `notifications/initialized` | 202, no body |
| `ping` | `{}` |
| `tools/list` | two tools with the schemas below |
| `tools/call` | a tool result, or a tool error with `isError: true` |
| unknown method | JSON-RPC error `-32601` |
| bad params or unknown tool | JSON-RPC error `-32602` |
| parse error | HTTP 400, JSON-RPC `-32700` |

Tools:

```json
{
  "name": "ask",
  "description": "Fetch the given pages, screen them and answer the query from their text. Returns the record, or a task id and state when it is not done within the wait.",
  "inputSchema": {
    "type": "object",
    "required": ["query", "urls"],
    "additionalProperties": false,
    "properties": {
      "query": { "type": "string", "minLength": 1, "maxLength": 2000 },
      "urls": { "type": "array", "minItems": 1, "maxItems": 5, "items": { "type": "string" } },
      "engine": { "type": "string", "enum": ["chromium", "firefox"], "default": "chromium" }
    }
  }
}
```

```json
{
  "name": "result",
  "description": "Read the record for a task id returned by ask. A record is returned once.",
  "inputSchema": {
    "type": "object",
    "required": ["taskId"],
    "additionalProperties": false,
    "properties": {
      "taskId": { "type": "string", "pattern": "^[A-Za-z0-9_-]{8,64}$" }
    }
  }
}
```

- A tool success is `{"content":[{"type":"text","text":"<json>"}],"isError":false}`. The text is the record, or `{"taskId","state"}` while the task is not done.
- `ask` returns the record when it is done inside the wait, otherwise the task id and `state: "running"`. `result` returns the record or the current state.
- A record with `outcome` `refused_screen`, `host_denied`, `busy`, `expired`, `container_expired`, `cancelled` or `failed` is a successful tool result; the agent reads the outcome. Only transport, admission and lookup failures are tool errors.
- A tool error is `{"content":[{"type":"text","text":"<json>"}],"isError":true}` with `{"error":{"code","message","details"}}`. Codes: `invalid`, `busy`, `host_denied`, `not_found`, `lost`, `unavailable`, `internal`. `details` may carry `retryAfterMs`, `deniedHosts`, `taskId` or `reason`; it never carries page content.
- A malformed JSON-RPC request, a missing `name` or a non-object `arguments` is a JSON-RPC `-32602` error. A well-formed `tools/call` whose arguments fail the tool's schema is a tool result with `isError: true` and code `invalid`.
- The `ask` input has no client, task id, budget or deadline. The daemon supplies the client from the token, mints the task id, and sets the budget and deadline from its config. An unknown argument is `invalid`.
- The record text is the v1 record from `02-webmoat.md`, unchanged: `v`, `taskId`, `client`, `outcome`, `reason`, `answer`, `quotes`, `sources`, `warnings`, `partial`, `createdAt`, `elapsedMs`.
- The stdio shim uses the same JSON-RPC and tool schemas.

## 7. Task flow

### ask

1. Authenticate the token and map it to the client id.
2. Validate `query`, `urls` and `engine` against the tool schema and the daemon caps. A bad shape is a tool error `invalid`.
3. Mint a task id: 16 lowercase hex from OS randomness, checked against the metadata for a collision.
4. Build the webmoat envelope: `v 1`, `taskId`, `client`, `query`, normalized `urls`, `engine`, `budget` from `task.bodyBytes` and `task.answerTokens`, `deadlineMs` from `task.deadlineMs`, `schema: "record-v1"`, `createdAt` now.
5. Persist metadata `queued`, then POST `/v1/tasks` to the forward target with a 5000 ms timeout.
6. On 202, persist metadata `running` and poll `GET /v1/tasks/{id}` every `task.pollMs` up to `task.askWaitMs`.
7. On a done record, fetch it, cache it, mark metadata `done` with the outcome and `read: true`, and return it. The record is consumed.
8. On the wait expiring, return `{"taskId","state":"running"}` and keep the task on the background poll; `result` reads the cached record.
9. On a refused admission, map it as in the table below; no record is cached.
10. On a forward transport error, return a tool error and mark the metadata `lost` with reason `forward`. The agent retries with a new task; no task id is reusable.

### result

1. Authenticate and map the client.
2. Look up the task by id. An unknown id, or a task owned by another client, is `not_found` with no detail.
3. A cached record is returned and removed from the cache; metadata `read: true`. A second read is `not_found` with reason `consumed`.
4. A running task is on the background poll; a direct `GET /v1/tasks/{id}` may return the record and cache it. Still running returns `{"taskId","state":"running"}`; 404 marks the metadata `lost` and returns `lost`; a transport error returns `unavailable`.
5. A `lost` task returns `lost` with the recorded reason `restart`, `retention`, `evicted`, `forward` or `auth`.
6. A `done` task with no cached record and `read: true` returns `not_found` with reason `consumed`; with `read: false` it is a state error and returns `lost` with reason `evicted`.

### Admission mapping

| forward answer | daemon result | metadata |
|---|---|---|
| 202 accepted | poll and return the record or the task state | `running`, then `done` |
| 400 `invalid` | tool error `internal` with the field | `lost`, reason `forward` |
| 403 `host_denied` | tool error `host_denied` with `deniedHosts` | `done`, outcome `host_denied`, no record |
| 403 `unknown_client` | tool error `internal` with `config` | `lost`, reason `auth` |
| 429 `busy` | tool error `busy` with `retryAfterMs` | `done`, outcome `busy`, no record |
| 503 `busy` with `held` or `exhausted` | tool error `busy` with the reason | `done`, outcome `busy`, no record |
| 401 | tool error `internal` | `lost`, reason `auth` |
| 5xx, refused connection, timeout | tool error `unavailable` | `lost`, reason `forward` |

A 400 means the daemon built an envelope webmoat rejected; it is a contract error, not a client error, and the task is marked `lost` with reason `forward`. The frontend server's submit returns a 503 `busy` when the start request finds the service held or exhausted; the daemon passes it as an MCP error, never as a task. webmoat's own 429 `busy` is also an MCP error, because the task never entered the queue.
A refused admission from the client's side has no record; the metadata is marked `done` with `read: true`, so `result` reports `consumed` rather than a loss.

### Forward client

- Bridged: read `forward.frontendServerEndpoint` for `{"pid","port"}`, use `http://127.0.0.1:<port>`. The frontend server exposes the same `/v1/tasks`, `/v1/tasks/{id}` and `/v1/tasks/{id}/cancel` routes and the same envelope and record as webmoat. Its submit triggers the start request; the daemon makes no separate call.
- Standalone: read `forward.webmoatEndpoint` (webmoat's `endpoint.json`) for `pid` and `port`, use `http://127.0.0.1:<port>`. The task routes are loopback-trusted; the daemon reads only the port and never the control token.
- Envelopes are the `{"ok":true,"data":{...}}` / `{"ok":false,"error":{...}}` shape. Timeouts: 5000 ms submit, 2000 ms get and cancel.
- A refused connection re-reads the endpoint file and retries once. A pid mismatch re-reads. A generation is not present on these files.
- The daemon passes the client id unchanged and never sends a host list. It never calls the bridge, never runs a container runtime and never reads webmoat's control token.
- The frontend server's local task endpoint belongs to `fotonfrontend-proj`. This document defines the daemon's client side; the frontend server must implement the same routes, body caps, task id pass-through and client-id pass-through. Standalone mode does not need it.

### cancel

There is no cancel tool. The operator cancels through the control endpoint:

1. `POST /v1/cancel` with the control token and `{"taskId":"..."}`.
2. The daemon looks up the task and its client, then posts `/v1/tasks/{id}/cancel` to the forward target.
3. A queued task returns `cancelled`: the daemon fetches the cancelled record, caches it, and marks metadata `done`, outcome `cancelled`, `read: false`.
4. A running task returns `cancel_pending`: metadata `cancelRequested: true`; the background poll fetches the eventual record, or `result` fetches it on demand. webmoat discards the result and returns `cancelled` when the page finishes or its deadline passes.
5. A done task returns 409; the metadata is unchanged. An unknown task is 404.
6. The CLI prints `cancelled`, `cancel_pending`, `done` or `not found` and exits 0, 0, 1 or 4; no running instance is exit 3.

## 8. Task records and results

`tasks.json` holds metadata only:

```json
{
  "v": 1,
  "records": [
    {
      "taskId": "01jg8r6t9k2m4p7q",
      "client": "proj-a",
      "state": "done",
      "outcome": "answered",
      "reason": null,
      "createdAt": "2026-01-01T10:00:00.000Z",
      "updatedAt": "2026-01-01T10:00:05.000Z",
      "cancelRequested": false,
      "read": true
    }
  ]
}
```

- States: `queued`, `running`, `done`, `lost`. `done` carries the webmoat outcome, or `busy`/`host_denied` when a refusal created no record; `lost` carries `restart`, `retention`, `evicted`, `forward` or `auth`.
- Fields: task id, client, state, outcome, reason, created, updated, cancel requested, read. No query, URL, answer, quotation, warning, source or page text.
- Cap `records.maxRecords` (1000 default); the oldest by `createdAt` is dropped on overflow. Writes are atomic through a temp sibling and a rename. A write failure logs and keeps the in-memory map; the next write retries.
- The file is read at start. Every `queued` or `running` record becomes `lost` with reason `restart`, and every `done` record with `read: false` becomes `lost` with reason `restart`. A `done`, `read: true` record stays. A restart never brings back an unread result, even if webmoat still holds it.
- The result cache is `taskId` to the record, memory only, at most `results.maxRecords` (512 default), retained `results.retentionMs` (300000 default) after it is fetched. The oldest is evicted first. Evicting an unread record marks the metadata `lost` with reason `retention`; the agent sees `lost`.
- A task that `ask` returns as `running` stays on a background poll at `task.pollMs` until the record is fetched, the task is marked `lost`, or its deadline plus 5000 ms passes. A fetched record is cached with metadata `done`, `read: false`; `result` then reads the cache. The poll uses the same `GET /v1/tasks/{id}` route and does not extend the task.
- A record is consumed by the first successful `ask` or `result` that returns it; the cache entry is removed and metadata `read: true` is written. A second read is `not_found` `consumed`.
- A completed record is never written to `tasks.json`, a log or the spool. The only copy outside webmoat is the memory cache.

## 9. Quotas and transport limits

- Task queue quotas are webmoat's, keyed on the client id the daemon supplies. The daemon does not duplicate them. A webmoat `429 busy` becomes an MCP error `busy` with `retryAfterMs`.
- The daemon's per-client limits are transport limits: `mcp.maxInFlightPerClient` (4) and `mcp.requestsPerMinutePerClient` (60). Over either returns HTTP 429 with `Retry-After: 1` before JSON-RPC parsing.
- The body cap, connection cap and handler timeouts are in section 6.
- The record and result caps are in section 8; they bound memory and the metadata file, not tasks.
- There is no daily quota in the daemon. A daily quota, if wanted, belongs in webmoat's client config with the host list.

## 10. Status and readiness

`web-agent status` prints fixed rows and always exits 0:

```text
binary C:\Users\user\AppData\Local\web-agent\web-agent.exe 0.1.0
root C:\Users\user\AppData\Local\web-agent
config C:\Users\user\AppData\Local\web-agent\config.json ok
lock C:\Users\user\AppData\Local\web-agent\web-agent.lock pid=1234 alive phase=ready
endpoint C:\Users\user\AppData\Local\web-agent\endpoint.json port=51234 listening
mcp 127.0.0.1:8898 bound
forward frontend-server C:\Users\user\AppData\Local\fotonfrontend\endpoint.json reachable
tasks pending=0 done=12 lost=1
clients 2
last task 01jg8r6t9k2m4p7q done answered 2026-01-01T10:00:05.000Z
tokens store=ok shim=present
root clean
log 2026-01-01T10:00:00.000Z INFO web-agent ready pid=1234
result: ok
```

- Rows: binary, root, config, lock, endpoint, mcp, forward, tasks, clients, last task, tokens, root clean, log, result. The order is fixed.
- `forward` prints `frontend-server` or `webmoat`, the endpoint path and `reachable|unreachable|missing`. Reachability is a 500 ms TCP connect to the endpoint's port; it is display only and never changes readiness.
- `tasks` counts `queued` and `running` as pending, `done` and `lost` separately.
- `clients` counts token store entries. `tokens` reports the store (`ok|unreadable|absent`) and the shim file (`present|missing|stale`).
- `root clean` or `residue=N` counts temp files and stray files in the root; it does not judge task state.
- The internal bound is 1800 ms; each external probe gets 500 ms, and a timeout prints `timeout`. The bridge definition's 2000 ms status timeout covers it.
- Ready is the MCP listener bound and the lock phase `ready`; the forward endpoint is not required. The bridge reads the lock for readiness and runs `status` off the supervisor loop for display.

## 11. Stdio shim

`web-agent mcp` is the local transport for clients that spawn a process instead of speaking HTTP. It is not supervised by the daemon and holds no state.

- Resolves the root and config like `run`. Reads `tokens.shimFile` for the raw token and `mcp.port` (a `0.0.0.0` bind is reached on `127.0.0.1`).
- Proxies newline-delimited JSON-RPC from stdin to `POST http://127.0.0.1:<port>/mcp` with the bearer token, and writes the response body to stdout as one line. A notification's 202 writes nothing.
- The HTTP timeout is `task.askWaitMs` plus 10 s, so an `ask` tool call can complete. Other calls use 10 s.
- Writes only protocol messages to stdout. Errors go to stderr as one `FAIL <code>: <message>` line. A missing config or shim token exits 3; a refused connection exits 1 with the daemon address; a 401 exits 1 with `FAIL unauthorized`.
- The shim token is a normal client token for `tokens.shimClient` (default `local`). The `local` client must exist in webmoat's `clients` map for tasks to pass; the operator adds it. A rotated token applies when the client restarts the shim; the file is read at start.
- The shim never logs the token, reads no task content and writes no file.

## 12. Logging and failure modes

Log format: UTC ISO timestamp, level, message, key=value fields; one line per event; append; 5 MiB rotation to `.1`; one file plus the rotated copy. A write failure never stops the process or a tool call.

Never logged: query, URLs with paths or queries, answer, quotations, page text, warnings with text, raw token, hash, salt, request or response body. Logged instead: task id, client id, tool name, state, outcome, reason, durations, byte counts, status codes and endpoint paths.

| condition | behaviour |
|---|---|
| config invalid | `run` exits 2; `check` prints the field and exits 2 |
| lock held by a live image | exit 4 and log the pid |
| MCP bind fails or port is in use | exit 3, remove the lock and endpoint |
| token store invalid | exit 3; `check` names the file |
| token store missing | starts empty; `status` shows absent; the first `token mint` creates it |
| token store not owner-only on Unix | exit 3; `check` names the mode |
| records file unwritable | log; keep the in-memory map; a later write retries |
| unknown or revoked token | 401; log the client id when known, never the token |
| rate or in-flight limit | 429 with `Retry-After: 1`; the task is not created |
| frontend server missing or unreachable | submit fails; tool error `unavailable`; metadata `lost` `forward`; one retry after re-reading the endpoint |
| start request held or exhausted (via frontend server) | tool error `busy` with the reason; metadata `done` `busy` |
| webmoat busy | tool error `busy`; metadata `done` `busy` |
| webmoat host denied at admission | tool error `host_denied` with `deniedHosts`; metadata `done` `host_denied` |
| webmoat unknown client | tool error `internal`; metadata `lost` `auth`; log the client id |
| `ask` wait expires | success with task id and `state: "running"`; the daemon keeps polling and caches the record; `result` reads the cache |
| webmoat record missing on read | `lost`; metadata `lost` `retention` or `restart` |
| daemon restart | queued and running tasks and unread done records become `lost` `restart` |
| stop with in-flight calls | `ask` returns `unavailable` `stopping`; `result` finishes; no task is cancelled |
| result cache full | oldest evicted; an unread record becomes `lost` `retention` |

## 13. Bridge contract

The `web-agent` definition in `foton-api-bridge-proj/docs/specsheet/02-service-definitions.md` carries the stop command:

```json
"commands": {
  "stop": { "program": "<root>/web-agent.exe", "args": ["stop"], "timeoutMs": 20000 }
}
```

Everything else matches: managed launch `web-agent run --config <root>/config.json`, lock readiness with `staleAfterMs` 5000, status timeout 2000, `readyTimeoutMs` 5000, `stopGraceMs` 10000, `restartLimit` 2, `idleAfter` null, and no dependencies because the daemon retries the frontend server. The MCP port and the token store stay in the daemon's config and are not in the definition. The frontend server's bridge definition belongs to `fotonfrontend-proj`.

The `run` exit classification is bridge spec 04: 0 clean stop, 2 config or usage, 3 startup failure, 4 a live foreign instance holds the lock. Exit 4 is unowned, not a crash: the bridge reports it, holds, and neither retries nor kills. Exit 0 while the bridge is not stopping is reported and restarted under the budget.

No wake poll or ack endpoint is added to the daemon control endpoint. The daemon never calls the bridge; the frontend server pushes the start request on the bridge line protocol when a submit arrives, so a relay-style pulled wake would duplicate that line. A fresh root reaches ready with an empty token store; the first `token mint` creates the store and best-effort reloads the running daemon.

The bridge lane carries bridge-to-agent traffic over the relay endpoint; no lane envelope enters this daemon, webmoat, the spool or the container, and agents still reach this daemon over MCP exactly as section 7 specifies. Resource leases sit outside this daemon: the bridge leases two capacity-1 toolchain slots (one on the OpenCode host, one on a peer) and the installed Firefox and ungoogled Chromium on dedicated profiles, each lease carrying an owner, endpoint and expiry, and the next agent gets `busy`. This daemon gets no runtime socket under any lease, and no lease client is defined here. The bridge-to-foton operational snapshot (systems, GPU, provider, token and queue data) is undefined in payload, port, cadence and authentication; no snapshot client is defined in this daemon or in webmoat, and the bridge endpoint file is the local control discovery file and carries no snapshot.

## 14. Verification checklist

- `token mint` writes one entry, prints the raw token once or the file path, and `tokens.json` contains no raw token.
- `token list` and `token status` print prefixes only; the shim state is `present` after `--out`, `stale` after a store rewrite, and `missing` after the file is removed.
- `token rotate` invalidates the old token at the next request; `token revoke` deletes the entry and the shim file; `--dry-run` writes nothing.
- A valid token maps to its client; a missing, wrong, revoked or malformed token gets 401; a second client cannot read the first client's task.
- `initialize` returns the server info and tools capability; `tools/list` returns `ask` and `result`; `ping` answers; an unknown method is `-32601`; a malformed `tools/call` envelope is `-32602` and an argument that fails the tool schema is a tool result with `invalid`.
- The MCP body cap, connection cap and per-client rate limit hold; the control endpoint and the MCP port are separate; the bridge never reads the control token.
- `ask` validates and clamps, mints one task id, persists metadata, forwards the envelope, polls to the wait, and returns the record or the id and state.
- `result` returns a fetched record once, then `not_found` `consumed`; a running task returns its state; an unknown id is `not_found`.
- A webmoat `host_denied` is a tool error with `deniedHosts`; a `busy` is a tool error with `retryAfterMs`; a webmoat record with `refused_screen` or `failed` is a successful tool result.
- Bridged forwarding reaches the frontend server and its start request; standalone reaches webmoat; the daemon never calls the bridge or a container runtime.
- A held or exhausted start request from the frontend server is an MCP error; a stopped webmoat in standalone is `unavailable` after one retry.
- The metadata file holds no content; 1000 records cap and oldest eviction hold; a restart marks queued, running and unread done tasks `lost`.
- The result cache holds 512 records, retention expires an unread record as `lost`, and a read removes the cache entry.
- `cancel` removes a queued task and caches its cancelled record; a running task is marked pending and fetches `cancelled` later; a done task is 409.
- `status` rows are fixed and exit 0 within 1800 ms; the lock ready condition holds; the bridge reads pid, exe, `started` (30 second tolerance) and phase from the lock and runs status off the loop. Under the bridge, a foreign live lock exits 4 and is reported unowned with no retry and no kill; the CLI re-reads the endpoint file once on a 401 and retries once.
- `stop` completes within the 10 s grace; in-flight `ask` calls get `unavailable`; no forwarded task is cancelled.
- `ensure` reports managed under the marker and starts a standalone instance otherwise.
- The stdio shim proxies initialize and a tool call, writes no protocol noise to stdout, exits 3 on a missing token and 1 on a refused connection.
- Logs carry no query, URL, answer, token, hash or page text.

## 15. Open items

- Names: `web-agent`, the MCP server name and the tools `ask` and `result` are the bridge contract's current names; the naming step may rename them across the bridge, installer and docs.
- The frontend server's local task endpoint in `fotonfrontend-proj`: endpoint file, body caps, the same task routes, task id and client id pass-through, and the start request triggered by submit. Bridged mode needs it; standalone mode does not.
- Rate-limit and in-flight values: 60 requests per minute and 4 in flight are initial; measure before fixing them.
- Per-client budget and deadline overrides. v1 uses one global task budget; webmoat clamps.
- The MCP protocol version set and remote TLS. The daemon answers the current stable version over plain HTTP behind a private link or a terminator.
- A daily quota. Task queue quotas stay in webmoat; no daily counter is defined here.
- The `local` client's host list in webmoat's config and the shim token provisioning at install.

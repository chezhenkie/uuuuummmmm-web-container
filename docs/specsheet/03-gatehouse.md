# 03-gatehouse.md - gatehouse specification

Status: design specification. Phase 1 startup commands and lock and endpoint handling and the gatehouse half of Phase 2 are built (root folder, lock file, control endpoint, strict config, status, stop, ensure and installer, token store and token CLI, MCP ask and result over rmcp in stateless JSON mode, the forward client, task records and the read-once result cache, admission mapping, quotas, cancel, and the stdio shim), and the Phase 5 standalone-roundtrip runner proved the MCP chain end to end on the real image under Docker (the Docker gate passes). This document is the normative home for gatehouse.
`01-system-plan.md` is the authority for the zones and the chain, `AGENT-NOTES-WEBCONTAINER.md` for the service-level decisions, `02-webmoat.md` for the task JSON body, record and task routes, and `foton-api-bridge-proj/docs/specsheet/02-service-definitions.md`, `04-readiness-and-lifecycle.md` and `06-web-stack.md` for the bridge definition and lifecycle. Bridge spec 11 carries the shared `bodyHash` pin; `08-traffic-hashing.md` is the normative part for the loopback carrier that section 7 ships on the forward client and the `/mcp` head carrier that section 6 ships for the relay route. Bridge spec 10 is the relay control line only: the bridge calls no gatehouse control route and reads no gatehouse control token.
`gatehouse` is the decided name. The bridge spec 02 definition carries the same name.

## 1. Place in the stack

Gatehouse is the MCP entry above webmoat. It authenticates each client's bearer token, admits and tracks tasks, forwards them directly to webmoat over loopback in both modes, and returns the record. It holds no browser, no model key, no host list, no screen and no task content in persistent state.

| gatehouse owns | gatehouse does not own |
|---|---|
| MCP listener and per-client bearer tokens | browser authentication |
| token store and token CLI | host lists, quotas for the task queue |
| admission, task ids, task metadata | screening, model calls, the record |
| forwarding client to webmoat | the container and the bridge records |
| result cache and read-once delivery | browser-facing services of any sibling project |
| lock, status, local control endpoint | the MCP model keys |

The chain in both modes is agent to gatehouse (MCP) to webmoat over loopback, then to the Firecrawl container, which runs on Docker. Gatehouse never calls the bridge, never runs a container runtime and never reads webmoat's control token. No project outside this group of programs sits in the chain or sends start requests for it; webmoat starts in bridged mode only on the `bridge:web` lane ask, first in the start order, and gatehouse reads no bridge endpoint and is not a start requester.

In bridged mode the bridge is the only boot process and parent of the environment, and gatehouse is an on-demand service exactly like webmoat and the container: stopped by default, started on demand under its definition policy, and shut down by the bridge when its time expires. The first web ask starts webmoat, gatehouse and the container and is not gatehouse's doing: the agent's initial web ask reaches the bridge through the relay sending paths (`bridge:web`), the bridge starts webmoat first, waits for its lock phase `ready`, then starts gatehouse and waits for lock phase `ready`, before answering on the lane, and the task then arrives here over MCP.
This gatehouse itself never calls the bridge and reads no bridge endpoint. Gatehouse `idleAfterMs` is 900000, the whole-group idle stop counting from the last bridge-visible activity (bridge starting webmoat and gatehouse, webmoat demand, release or status line): at expiry the bridge shuts down the container, webmoat and gatehouse alike, and the next episode starts again with a `bridge:web` lane ask. Webmoat carries no expiry of its own. It has no dependency on webmoat readiness: it retries the submit once on a refused connection. In standalone the OS service manager or the five-minute `ensure` command starts it.

## 2. Root and files

Root resolution: `GATEHOUSE_HOME`, else `%LOCALAPPDATA%\gatehouse` on Windows and `~/.local/share/gatehouse` on Linux. If the platform home variable is unset or empty, the code falls back to `%USERPROFILE%\AppData\Local\gatehouse` and then a relative `gatehouse` folder on Windows, or a relative `.local/share/gatehouse` path on other platforms. The installer sets the Windows variable only when it is unset, and warns when it names another root; on Linux the installer never sets it. An explicit `--config <path>` makes its parent directory the root folder for that invocation. Install creates the root folder; `run`, `status` and `ensure` never create it. A missing config fails `run` with exit 2 before the lock is attempted. Each user has a separate root folder; on Windows the inherited `%LOCALAPPDATA%` ACL is the boundary, and a root folder outside it is warned by `check` only (`status` prints the root path without reporting this). On Unix the installer creates the root folder with mode `0700`.

| path | purpose |
|---|---|
| `config.json` | strict config; installer writes once |
| `tokens.json` | hashed client tokens, `0600`, user-only |
| `tokens/local.token` | raw token for the stdio shim, `0600`; optional |
| `tasks.json` | task metadata only, capped; no content |
| `gatehouse.lock` | lock JSON, readiness source for the bridge |
| `endpoint.json` | local control endpoint, pid, port and per-process token |
| `gatehouse.log` | log, one rotated copy |
| `bridge/gatehouse.json` | bridge definition for the process |
| `gatehouse-managed.json` | managed-install marker `{"version":1,"mode":"managed"}` for `ensure`; the bridge never reads it |
| `logs/gatehouse-stdout.log`, `logs/gatehouse-stderr.log` | `ensure` child output, truncated by deletion at the next `ensure` start when over 1 MiB; no rotated copy is kept |

No question, answer, URL, quotation, page text, model key or host list is written to any of these files. `tasks.json` carries metadata only; `tokens.json` carries salted hashes and prefixes, never a raw token. The result cache is memory only.

## 3. Lock, endpoint and lifecycle

Lock body:

```json
{"v":1,"pid":1234,"started":"2026-01-01T10:00:00.000Z","phase":"starting","exe":"C:\\Users\\user\\AppData\\Local\\gatehouse\\gatehouse.exe"}
```

- Acquired with `create_new` before the control endpoint exists. A live matching pid and exe is reported and the process exits 4. A dead pid or another image is replaced once. An unreadable lock fails closed with exit 4. The exe comparison is case-insensitive on Windows.
- `phase` is `starting`, `ready` or `draining`, rewritten through a temp sibling and a rename. A body without a phase reads as `starting`.
- Ready means the MCP listener is bound and the lock holds `ready`. Webmoat is not part of readiness; gatehouse retries it. The model key is webmoat's and irrelevant here.
- The lock is removed on clean exit only when its pid matches.
- The bridge reads `pid`, `started`, `exe` and `phase` from the lock and never parses `status` for readiness. A pid alone is not evidence: the canonical exe must match the child and `started` is a secondary check within the 30 second tolerance of bridge spec 04, because it is written at lock acquisition, after process start.

Control endpoint body:

```json
{"v":1,"pid":1234,"port":51234,"token":"0123456789abcdef0123456789abcdef","started":"2026-01-01T10:00:00.000Z"}
```

- Bound on `127.0.0.1:0`; the token is 32 lowercase hex from OS randomness, fresh per process, never logged and never in argv. Written `0600`, replaced atomically on every start, removed on clean exit. A stale file is accepted only when the pid is alive and the request is answered.
- The bridge never reads the token; it may read the file pid and presence only, to tell a missing endpoint from a dead pid. The CLI reads the token for the control routes and re-reads the file once on a 401, retrying the request once, because a restart writes a new token. Stop, reload, cancel and the plain `status` snapshot fetch use that retry. The MCP listener is separate and fixed; it is not this file.
- The JSON status snapshot is the machine read for the CLI; plain `status` composes most rows (tasks, clients, tokens, last task) from the root folder files and uses snapshot success only for the endpoint and MCP liveness rows. The bridge runs `status` off the supervisor loop for display and never gates readiness on it, and it calls no control route: stop goes through the declared `gatehouse stop` command.
- The lock's `create_new` rejects a second instance before the endpoint exists. The second run logs the pid and exits 4.

Control routes:

| route | method | auth | purpose |
|---|---|---|---|
| `/v1/status` | GET | control token | JSON snapshot for the CLI |
| `/v1/stop` | POST | control token | graceful stop |
| `/v1/reload` | POST | control token | reload the token store and task limits |
| `/v1/cancel` | POST | control token | cancel a task by id |

One request per connection, `Connection: close`, body cap 16 KiB, request deadline 5 s; a declared body over the cap answers 413 `oversize` and a missed deadline answers 408 `timeout`, both with the error envelope. Handler responses use the `{"ok":true,"data":{...}}` / `{"ok":false,"error":{...}}` envelope; unknown paths and methods return Axum's empty-body 404 or 405, still with `Connection: close`. The status snapshot is `{"v":1,"pid","phase","uptimeMs","mcp":{"bind","port"},"forward":{"reachable"},"tasks":{"pending","done","lost"},"clients"}`. The control endpoint is for the CLI; the bridge reads the lock and runs `status` for display.

CLI:

```text
gatehouse run --config <path>
gatehouse status [--config <path>]
gatehouse stop [--config <path>]
gatehouse ensure [--config <path>]
gatehouse reload [--config <path>]
gatehouse cancel <task-id> [--config <path>]
gatehouse check [--config <path>]
gatehouse install [--config <path>] [--no-autostart] [--dry-run]
gatehouse remove [--config <path>] [--dry-run]
gatehouse mcp [--config <path>]
gatehouse token mint --client <id> [--label <text>] [--out <file>] [--dry-run] [--config <path>]
gatehouse token list [--json] [--config <path>]
gatehouse token rotate --client <id> [--out <file>] [--dry-run] [--config <path>]
gatehouse token revoke --client <id> [--dry-run] [--config <path>]
gatehouse token status [--config <path>]
gatehouse version
```

- `run` exit codes: 0 clean stop, 2 config or usage, 3 startup failure (MCP bind, an invalid token store, an invalid records file), 4 lock held.
- `status` always exits 0 and is a report, never a readiness gate.
- `stop` reads the endpoint file and the lock, verifies that the endpoint pid equals the lock pid and that the lock exe matches the installed exe in the root folder or the currently running copy of this binary (canonicalized, case-insensitive on Windows), then posts `/v1/stop` with the control token and waits 10 s for the pid. A mismatch or a dead pid is exit 3, sends nothing and kills nothing. Exit 0 stopped, 1 still running, 3 no instance, 4 a failed request. The CLI re-reads the endpoint file once on a 401 and retries the request once.
- `ensure` prints `managed` and exits 0 under `gatehouse-managed.json`; a live lock prints `running pid=N` or `starting pid=N`; otherwise it starts `run` detached with stdin closed and output redirected to `logs/` and waits up to 60 s for the lock, printing `started pid=N`. A failed start exits 1 and names the log. The detached child inherits no caller pipe, so a captured `ensure` or install returns while gatehouse runs.
- Plain install registers startup entries that run `ensure` only, never `run` directly. On Windows one task named `gatehouse-startup` carries a logon trigger and a five-minute repeat trigger, with the interactive token, least privilege, IgnoreNew, StartWhenAvailable, a ten minute limit and no console window. On Linux a oneshot user unit `gatehouse-startup.service` wanted by `default.target` runs `ensure`, and a timer `gatehouse-ensure.timer` with `gatehouse-ensure.service` runs `ensure` every five minutes. When no systemd user session answers, install writes no unit, warns that there is no autostart, and still installs and starts once.
  Entry names are global per binary, so installing to a second root folder rewrites the entries to point at that root folder. An OS service unit running `run` directly is an operator choice outside the installer; never run both.
- `reload` re-reads `tokens.json` and the `task` limits; exit 0 applied, 1 refused, 3 no instance.
- `cancel` posts `/v1/cancel`; exit 0 cancelled or pending, 1 already done, 3 no instance, 4 not found.
- `check` validates config, the token store, the shim token state and the records file; prints the root path, mode, config ok path, MCP endpoint, forward target, clients and shim state; exits 0 or 2.
- `install` and `remove` are installer subcommands on this binary. Install refuses before any change when its own executable beside the installer is missing or unreadable. It stops a live instance before replacing the executable, requiring stop exit 0 or 3 with no live instance left; exit 1 or another nonzero fails the install with exit 2 before replacement. It copies the executable into the root folder only when the bytes differ, keeps the outgoing image as `gatehouse.previous.exe` on Windows or `gatehouse.previous` on Linux, or as `.previous.N` for N from 2 to 9 when a running image holds the name, and restores the backup on a failed copy.
  It creates the root folder and `tokens/`, writes `config.json` only when absent with `forward.webmoatEndpoint` set to the absolute resolved webmoat `endpoint.json` path, rewrites `bridge/gatehouse.json` on every install, and validates the written config with the same validation as `check`, refusing with the field name on a failure. It does not create `tokens.json` or `tasks.json`; the first token mint creates the store and the first task write creates the records file. Plain install registers the ensure startup entries and starts the instance through `ensure`. Install `--no-autostart` removes the startup entries, writes the managed marker, stops a live instance and starts none.
  `--dry-run` prints the plan and changes nothing, and runs no stop and no start. `remove` stops the instance, deletes the startup entries that name this root folder, deletes the executable and its previous copies, and keeps every other file in the root folder. A failed deletion of the executable or a previous copy is reported as `kept` and does not fail the remove, which still exits 0. Install and remove exit 0 on success, 2 when refused or a file operation fails, and 4 when a platform command fails; Linux registration unit-directory and unit-file failures also return 4, while Linux startup-entry removal is best-effort and ignores disable and file failures.
- `version` prints `gatehouse 0.7.0` and exits 0. An unknown subcommand, an unknown flag, or a bad argument on any subcommand exits 2 and prints one usage line to stderr. Token subcommands keep the exit table in section 5. The token parser generically accepts `--config`, `--client`, `--label`, `--out`, `--dry-run` and `--json` after any token subcommand; list and status reject `--client`, `--label`, `--out` and `--dry-run` (status also rejects `--json`), while mint, rotate and revoke accept `--json` unused, rotate and revoke accept `--label` unused, and revoke accepts `--out` unused; only mint uses `--label`, only list uses `--json`, and only mint and rotate use `--out`.
- `mcp` is the stdio shim in section 11, not a supervised process.
- `token` subcommands are in section 5.

Stop sequence:

`/v1/stop`, SIGTERM and Ctrl+C run one sequence:

1. Close MCP intake. New tool calls get a transport `503` while stopping.
2. In-flight `ask` calls return a tool error `unavailable` with `stopping`; `result` calls finish and are written to the cache if already fetched.
3. Flush `tasks.json` and the token `lastUsedAt` values; remove the endpoint file, set phase `draining`, remove the lock, exit 0.
4. Forwarded tasks are not cancelled. They continue in webmoat; an unread result is lost on restart. No container is touched.

The bridge's 10 s `stopGraceMs` and the declared `gatehouse stop` command with a 20000 ms timeout cover the sequence. Exit 0 is a clean reap; exit 1 means still running and the bridge terminates its job object or cgroup; exit 3 means no instance and the bridge does not kill a pid named only by a stale endpoint file.

## 4. Configuration

Strict JSON, unknown fields fail, `v` is 1. `tokens.file`, `tokens.shimFile` and `records.file` are relative to the root folder only and reject absolute paths and `..`; `forward.webmoatEndpoint` and `logging.file` may be relative to the root folder or absolute. Gatehouse never rewrites `config.json`; config writes belong to the installer and the operator.

```json
{
  "v": 1,
  "mcp": {
    "bind": "127.0.0.1",
    "port": 8898,
    "maxBodyBytes": 32768,
    "maxInFlightPerClient": 4,
    "requestsPerMinutePerClient": 60,
    "maxConnections": 64,
    "requireHashClients": []
  },
  "forward": {
    "webmoatEndpoint": "<webmoat root>/endpoint.json"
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
  "logging": { "file": "gatehouse.log", "maxBytes": 5242880 }
}
```

| block | rules |
|---|---|
| `mcp.bind` | any non-empty bind string; validation does not resolve it and `run` binds it, exiting 3 on failure. `0.0.0.0` and `::` are reached on loopback by the stdio shim |
| `mcp.port` | 1024 to 65535; fixed for the install, not the control endpoint |
| `mcp.maxBodyBytes` | 8192 to 1048576, default 32768 |
| `mcp.maxInFlightPerClient` | 1 to 16, default 4 |
| `mcp.requestsPerMinutePerClient` | 10 to 600, default 60 |
| `mcp.maxConnections` | connection cap; default 64, above it gatehouse returns HTTP 429 with `Retry-After: 1` (the connection permit is tried before bearer authentication) |
| `mcp.requireHashClients` | array of client ids, each matching the client id rule; default `[]`; listed clients must send a valid `bodyHash` head field on every `/mcp` POST; unlisted clients keep the absent-accepted form while a present field is always verified |
| `forward.webmoatEndpoint` | path to webmoat's `endpoint.json`; required in both modes |
| `task.askWaitMs` | 5000 to 300000, default 60000 |
| `task.pollMs` | 100 to 5000, default 500 |
| `task.deadlineMs` | 5000 to 300000, default 60000 |
| `task.bodyBytes` | 1 to 8 MiB, default 4194304 |
| `task.answerTokens` | 128 to 1024, default 512 |
| `task.maxUrls` | 1 to 10, default 5; `ask` runtime validation uses the configured cap while the advertised MCP schema stays `maxItems: 5` |
| `task.maxQueryChars` | 1 to 4000, default 2000; `ask` runtime validation uses the configured cap while the advertised MCP schema stays `maxLength: 2000` |
| `tokens.file` | bare file or path relative to the root folder; rejects `..` |
| `tokens.shimClient` | client id; default `local` |
| `tokens.shimFile` | path relative to the root folder; rejects `..` |
| `records.maxRecords` | 100 to 10000, default 1000 |
| `results.retentionMs` | 60000 to 900000, default 300000 |
| `results.maxRecords` | 32 to 4096, default 512 |
| `logging.maxBytes` | 1 to 32 MiB |

Cross-checks at load:

- `forward.webmoatEndpoint` is set. A missing endpoint fails.
- The token store, when present, is valid JSON and is user-only on Unix. A missing store starts empty; the first `token mint` creates it. An invalid store is a startup failure.
- The records file may be absent (including a missing parent directory) and is created on first write; its directory is not checked at load. An invalid existing records file is a startup failure; later write failures are logged and the in-memory map is kept.
- The shim file is optional; a missing file is reported by `status` and `check` but does not stop gatehouse.
- The MCP port is not the bridge's, not webmoat's control port and not gatehouse's control port. A bind failure exits 3.
- A change to `mcp`, `forward`, `records.file` or `logging` requires a restart; `reload` returns `restart_required` for those. `task` and `results` apply on reload. The token store applies on reload; changing `tokens.file` swaps the in-memory store and the `lastUsedAt` flush path to the new store file.

## 5. Token store and token CLI

Format: `gh_` plus 32 lowercase hex characters from OS randomness, 128 bits. One active token per client. The store is `tokens.json`:

```json
{
  "v": 1,
  "tokens": [
    {
      "client": "proj-a",
      "label": "opencode",
      "prefix": "gh_1a2b3c4d",
      "salt": "0123456789abcdef0123456789abcdef",
      "hash": "9f2c...64 hex...",
      "createdAt": "2026-01-01T10:00:00.000Z",
      "lastUsedAt": null
    }
  ]
}
```

- `hash` is SHA-256 over the 16 salt bytes followed by the UTF-8 token string, hex. The token is high entropy, so a fast hash is sufficient; the salt prevents a precomputed table. Compare in constant time.
- The store is `0600` on Unix, user-only under the root folder ACL on Windows, written through a temp sibling and a rename. Unknown fields and duplicate client ids fail.
- `lastUsedAt` is updated in memory and flushed at most once per minute and on stop; a stale value is acceptable.
- The token is never written to `tokens.json`, a log, argv or the MCP result. `list`, `status` and errors print the client, label and prefix only.
- One client per entry. `mint` refuses an existing client; `rotate` replaces it and invalidates the old token immediately; `revoke` deletes it. A missing store is created by the first `mint`; gatehouse starts with an empty store and refuses every token until one exists.

Token CLI rules:

| subcommand | behaviour |
|---|---|
| `mint --client <id>` | create the entry, print the raw token once, or write it to `--out` and print the path and prefix |
| `mint` on an existing client | exit 4 `conflict`; use `rotate` |
| `rotate --client <id>` | new token and salt, replace the entry, print once or write to `--out`; the old token fails at the next request |
| `revoke --client <id>` | delete the entry; when the client is `tokens.shimClient`, delete the shim file; exit 0 or 3 |
| `list [--json]` | client, label, prefix, created, last used; never a token |
| `status` | store path and mode, entries, shim file state `present|missing|stale|unreadable`, `result: ok|incomplete`; exit 0 or 3 |
| `--dry-run` | print the plan, write nothing, print no token |
| `--out <file>` | write the raw token `0600` through a temp sibling and a rename; print the path and prefix |

- A successful store write is followed by a best-effort `POST /v1/reload` so running gatehouse swaps the store without a restart. If gatehouse is not running, the CLI prints `reload: skipped`; if the reload fails, it prints `FAIL reload` and the next start or reload applies the store.
- The raw token is not accepted as a CLI argument and is not read from the environment by the CLI. The token is generated in the process.
- The shim token file contains the raw token and a trailing newline, `0600`. `mint --client local --out tokens/local.token` is the supported provisioning; `rotate --client local --out tokens/local.token` rewrites it (rotate without `--out` prints the raw token and leaves the shim file unchanged); `revoke --client local` deletes it.
- `status` verifies the shim file token against the store without printing either value. `present` means the file token verifies for some store client; the code does not enforce that that client is `tokens.shimClient`. `stale` means the file token verifies for no client; `unreadable` means the file exists but cannot be read.
- Token subcommand exit codes: 0 ok, 2 usage or config, 3 not found or incomplete, 4 refused, conflict or write failure.

A client id is `^[a-z0-9][a-z0-9_-]{0,63}$`. The id must also exist in webmoat's `clients` map; gatehouse does not read that map. A token for a client webmoat does not know yields a 403 `unknown_client` at the first task, which gatehouse reports as an internal error and logs as a configuration mismatch.

## 6. MCP endpoint

The client-facing discovery and guidance view is in `07-mcp-surface.md`. This section stays normative for the endpoint, authentication, limits and tool results.

The MCP listener is a fixed port from `config.mcp`, separate from the control endpoint. It speaks MCP Streamable HTTP:

- Endpoint `/mcp`, POST only. GET and DELETE return 405; there are no server-initiated messages.
- Request bodies are one JSON-RPC 2.0 object, not a batch. Body cap `mcp.maxBodyBytes` (32 KiB default). No response cap is configured in the MCP router.
- `Content-Type: application/json`. The client may send `Accept: application/json, text/event-stream`; gatehouse answers `application/json`. A notification gets HTTP 202 with an empty body.
- Every POST requires `Authorization: Bearer <raw token>`. A missing, malformed, unknown or revoked token gets 401 with `WWW-Authenticate: Bearer` and no detail. The token is hashed and compared in constant time; the match yields the client id.
- The listener is stateless: no `Mcp-Session-Id` is issued, and a supplied one is ignored for identity and quota. Session ids are correlation only and may appear in logs, never in task metadata as an authority.
- The listener binds `mcp.bind`. Remote clients need `0.0.0.0` and a private link or a TLS terminator; gatehouse terminates no TLS and sets no CORS headers. It is an agent-facing listener, not a browser-facing one.
- Gatehouse-mcp uses the rmcp SDK streamable HTTP server transport in stateless JSON response mode. Bearer token check, body cap, connection cap, bodyHash carrier, and rate limits run before the SDK handler. The protocol negotiation rows in the table below are amended only where rmcp negotiation differs, proven by interop tests against agent clients in phase 2. Tool names and schemas do not change.
  Phase 2 interop evidence (raw JSON-RPC probes in the gatehouse-mcp and gatehouse process tests): the server supports protocol versions up to 2025-06-18 and answers an unsupported requested version with 2025-06-18; no session id is issued; GET and DELETE answer 405; an unknown method answers -32601 and an unknown tool answers -32602; a tool/schema failure answers a tool error with `invalid`. RMCP answers 406 when no Accept header arrives, so the gate defaults a missing Accept to `application/json, text/event-stream` before the SDK handler and gatehouse answers JSON.
  A live chain of both real binaries over raw JSON-RPC returned a record in the webmoat Phase 2 evidence run; the Phase 5 standalone-roundtrip runner drove both real binaries on the real container image under Docker (the Docker gate passes) with a minted bearer token and through a spawned `gatehouse mcp` stdio shim (initialize, tools/list, ask returning the running task id, result polling to the record, read-once), the spawned-client path agent clients use.
- Body hash head field (spec 08 section 3.2): every `/mcp` POST may carry `bodyHash` over the exact request bytes. A present field is verified over the exact received bytes before the rmcp handler and before JSON-RPC parsing; a wrong or malformed value fails closed with HTTP 400 and a JSON-RPC error body (`code` `-32600`, `message` `hash-mismatch`, `data` `{"length","expected","actual"}`, where each well-formed side is `blake3:` plus eight lowercase hex characters and a malformed value or absent required field is `invalid` for the expected side), never body bytes. Clients listed in `mcp.requireHashClients` must carry the field, so a missing field fails closed for them; direct stdio shim and other unlisted MCP clients keep absent accepted in v1, and a present wrong or malformed field fails closed for every client.
- Every `/mcp` reply that carries a body (tool success, tool error, JSON-RPC error, the hash-mismatch refusal) carries `bodyHash` over the exact response bytes. The empty 202 notification acknowledgement and the status-only front refusals (401, 429, 405, 503) stay bodyless with no head field.
- Rate limit: `mcp.requestsPerMinutePerClient` and `mcp.maxInFlightPerClient` per client; over the limit returns 429 with `Retry-After: 1`. The connection cap is `mcp.maxConnections`; above it gatehouse returns HTTP 429 with `Retry-After: 1` (the connection permit is tried before bearer authentication).
- Timeouts: no server-side request-read or other-call timeout is configured in the MCP router; `ask` is bounded by its poll wait loop (`task.askWaitMs`) and the forward-call timeouts, and other tool calls run to their handler and forward timeouts. The client's own execution timeout is not the queue budget; the task id path removes that dependency.

JSON-RPC:

| method | answer |
|---|---|
| `initialize` | `protocolVersion` echoed when supported, else gatehouse's latest, `capabilities: {"tools":{}}`, `serverInfo: {"name":"gatehouse","version":"0.7.0"}`, no `instructions` field |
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
- The `ask` input has no client, task id, budget or deadline. Gatehouse supplies the client from the token, mints the task id, and sets the budget and deadline from its config. An unknown argument is `invalid`. An explicit null `engine` also defaults to `chromium` in the flow, although the advertised schema remains a string enum.
- The record text is the v1 record from `02-webmoat.md`, unchanged: `v`, `taskId`, `client`, `outcome`, `reason`, `answer`, `quotes`, `sources`, `warnings`, `partial`, `createdAt`, `elapsedMs`.
- The stdio shim uses the same JSON-RPC and tool schemas.

## 7. Task flow

### ask

1. Authenticate the token and map it to the client id.
2. Validate `query`, `urls` and `engine` against the tool schema and gatehouse caps. A bad shape is a tool error `invalid`.
3. Mint a task id: 16 lowercase hex from OS randomness, checked against the metadata for a collision.
4. Build the webmoat task JSON body: `v 1`, `taskId`, `client`, `query`, `urls`, `engine`, `budget` from `task.bodyBytes` and `task.answerTokens`, `deadlineMs` from `task.deadlineMs`, `schema: "record-v1"`, `createdAt` now.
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
5. A `lost` task returns `lost` with the recorded reason `restart`, `retention`, `evicted`, `expired`, `forward` or `auth`.
6. A `done` task with no cached record and `read: true` returns `not_found` with reason `consumed`; with `read: false` it is a state error and returns `lost` with reason `evicted`.

### Admission mapping

| forward answer | gatehouse result | metadata |
|---|---|---|
| 202 accepted | poll and return the record or the task state | `running`, then `done` |
| 400 `invalid` | tool error `internal` with the field | `lost`, reason `forward` |
| 400 `hash-mismatch` | tool error `internal`, the reply names lengths and short prefixes | `lost`, reason `forward` |
| 403 `host_denied` | tool error `host_denied` with `deniedHosts` | `done`, outcome `host_denied`, no record |
| 403 `unknown_client` | tool error `internal` with `config` | `lost`, reason `auth` |
| 429 `busy` | tool error `busy` with `retryAfterMs` | `done`, outcome `busy`, no record |
| 401 | tool error `internal` | `lost`, reason `auth` |
| 5xx, refused connection, timeout | tool error `unavailable` | `lost`, reason `forward` |

A 400 means gatehouse built a task JSON body webmoat rejected; it is a contract error, not a client error, and the task is marked `lost` with reason `forward`. webmoat's 429 `busy` is an MCP error, because the task never entered the queue. A held or exhausted bridge demand in bridged mode arrives instead as a done `busy` record (spec 02 outcome codes) and returns as a record, never as an admission refusal.
A refused admission from the client's side has no record; the metadata is marked `done` with `read: true`, so `result` reports `consumed` rather than a loss.

### Forward client

- Read `forward.webmoatEndpoint` (webmoat's `endpoint.json`) for `pid` and `port`, use `http://127.0.0.1:<port>`, in both modes. The task routes are loopback-trusted; gatehouse reads only the port and never the control token.
- Response bodies are the `{"ok":true,"data":{...}}` / `{"ok":false,"error":{...}}` shape. Timeouts: 5000 ms submit, 2000 ms get and cancel.
- A refused connection, a timeout, or a missing endpoint re-reads the endpoint file and retries once. The pid is read with the port, but no pid comparison is made; no generation is present on these files.
- Gatehouse passes the client id unchanged and never sends a host list. It never calls the bridge, never runs a container runtime and never reads webmoat's control token. Gatehouse validates task JSON body fields and types and caps only; URL normalization and host rejection are webmoat receiving-task rules settled in spec 02 section 5.
- Every request body is serialized once and sent with the `bodyHash` head field over exactly those bytes, and every reply carrying the field is verified over the exact received bytes before parsing, per `08-traffic-hashing.md` section 3. A present but wrong or malformed field is a transport error `hash-mismatch` carrying the length and short prefixes only, never body bytes.
- No other project implements any part of this client: there is no forwarding endpoint, task-id pass-through duty or start-request trigger outside webmoat and gatehouse, in either mode.

### cancel

There is no cancel tool. The operator cancels through the control endpoint:

1. `POST /v1/cancel` with the control token and `{"taskId":"..."}`.
2. Gatehouse looks up the task and its client, then posts `/v1/tasks/{id}/cancel` to the forward target.
3. A queued task returns `cancelled`: gatehouse fetches the cancelled record, caches it, and marks metadata `done`, outcome `cancelled`, `read: false`.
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

- States: `queued`, `running`, `done`, `lost`. `done` carries the webmoat outcome, or `busy`/`host_denied` when a refusal created no record; `lost` carries `restart`, `retention`, `evicted`, `expired`, `forward` or `auth`.
- Fields: task id, client, state, outcome, reason, created, updated, cancel requested, read. No query, URL, answer, quotation, warning, source or page text.
- Cap `records.maxRecords` (1000 default); the oldest by `createdAt` is dropped on overflow. Writes are atomic through a temp sibling and a rename. A write failure logs and keeps the in-memory map; the next write retries.
- The file is read at start. Every `queued` or `running` record becomes `lost` with reason `restart`, and every `done` record with `read: false` becomes `lost` with reason `restart`. A `done`, `read: true` record stays. A restart never brings back an unread result, even if webmoat still holds it.
- The result cache is `taskId` to the record, memory only, at most `results.maxRecords` (512 default), retained `results.retentionMs` (300000 default) after it is fetched. The oldest is evicted first. Capacity eviction of an unread record marks the metadata `lost` with reason `evicted`; a record past its retention is marked `lost` with reason `retention`; the agent sees `lost`.
- A task that `ask` returns as `running` stays on a background poll at `task.pollMs` until the record is fetched, the task is marked `lost`, or its deadline plus 5000 ms passes; exhausting that bound marks the active task `lost` with reason `expired`. A fetched record is cached with metadata `done`, `read: false`; `result` then reads the cache. The poll uses the same `GET /v1/tasks/{id}` route and does not extend the task.
- A record is consumed by the first successful `ask` or `result` that returns it; the cache entry is removed and metadata `read: true` is written. A second read is `not_found` `consumed`.
- A completed record is never written to `tasks.json`, a log or the spool. The only copy outside webmoat is the memory cache.

## 9. Quotas and transport limits

- Task queue quotas are webmoat's, keyed on the client id gatehouse supplies. Gatehouse does not duplicate them. A webmoat `429 busy` becomes an MCP error `busy` with `retryAfterMs`.
- Gatehouse's per-client limits are transport limits: `mcp.maxInFlightPerClient` (4) and `mcp.requestsPerMinutePerClient` (60). Over either returns HTTP 429 with `Retry-After: 1` before JSON-RPC parsing.
- The body cap, connection cap and handler timeouts are in section 6.
- The record and result caps are in section 8; they bound memory and the metadata file, not tasks.
- There is no daily quota in gatehouse. A daily quota, if wanted, belongs in webmoat's client config with the host list.

## 10. Status and readiness

`gatehouse status` prints fixed rows and always exits 0:

```text
binary C:\Users\user\AppData\Local\gatehouse\gatehouse.exe 0.7.0
root C:\Users\user\AppData\Local\gatehouse
config C:\Users\user\AppData\Local\gatehouse\config.json ok
lock C:\Users\user\AppData\Local\gatehouse\gatehouse.lock pid=1234 alive phase=ready
endpoint C:\Users\user\AppData\Local\gatehouse\endpoint.json port=51234 listening
mcp 127.0.0.1:8898 bound
forward webmoat C:\Users\user\AppData\Local\webmoat\endpoint.json reachable
tasks pending=0 done=12 lost=1
clients 2
last task 01jg8r6t9k2m4p7q done answered 2026-01-01T10:00:05.000Z
tokens store=ok shim=present
root clean
log 2026-01-01T10:00:00.000Z INFO gatehouse ready pid=1234
result: ok
```

- Rows: binary, root, config, lock, endpoint, mcp, forward, tasks, clients, last task, tokens, root clean, log, result. The order is fixed.
- `forward` prints `webmoat`, the endpoint path and `reachable|unreachable|missing`, or `forward unknown` when the config cannot be loaded. Reachability is a 500 ms TCP connect to the endpoint's port; it is display only and never changes readiness.
- `tasks` counts `queued` and `running` as pending, `done` and `lost` separately. When the records file cannot be loaded, `tasks` prints `pending=0 done=0 lost=0` and the row is not marked unresolved, so `result` can still read `ok`.
- `clients` counts token store entries. `tokens` reports the store (`ok|unreadable|absent`) and the shim file (`present|missing|stale|unreadable`). The `config` row reads `ok`, `missing`, or `invalid` with the field name. The `lock` row reads `alive` with its phase when live, `absent` when stopped, or `stale pid=N` when the pid is dead or holds another exe, or `stale` without a pid when an existing lock file is unreadable. Config-missing fallback rows print `mcp unknown` and `forward unknown`. The `result` row reads `ok` only when every row resolved, and `incomplete` otherwise. Exit stays 0 in all three cases.
- `root clean` or `residue=N` counts only names containing `.tmp-` or ending `.part`, within depth 3 under the root folder; it does not judge task state.
- The internal limit is 1800 ms; each external probe gets 500 ms, and a failed or timed-out probe prints `unreachable` on its endpoint or forward row. The bridge definition's 2000 ms status timeout covers it.
- Ready is the MCP listener bound and the lock phase `ready`; the forward endpoint is not required. The bridge reads the lock for readiness and runs `status` off the supervisor loop for display.

## 11. Stdio shim

`gatehouse mcp` is the local transport for clients that spawn a process instead of speaking HTTP. It is not supervised by gatehouse and holds no state.

- Resolves the root folder like `run`, and re-reads the config and `tokens.shimFile` on every request for the raw token and `mcp.port` (a `0.0.0.0` bind is reached on `127.0.0.1`). After a 401 it reloads the config and token once and retries the request once; a transient reload failure keeps the last good config and token.
- Proxies newline-delimited JSON-RPC from stdin to `POST http://127.0.0.1:<port>/mcp` with the bearer token, and writes the response body to stdout as one line. A notification's 202 writes nothing.
- The HTTP timeout is `task.askWaitMs` plus 10 s, so an `ask` tool call can complete. Other calls use 10 s.
- Writes only protocol messages to stdout. Errors go to stderr as one `FAIL <code>: <message>` line. A missing config or shim token at startup exits 3; a refused connection exits 1 with gatehouse address; a malformed input line answers with a JSON-RPC parse error and the shim stays alive; a non-200 or empty response answers with a JSON-RPC error on stdout (after the 401 reload retry the error is `unauthorized`); token read errors distinguish unreadable from missing.
- The shim token is provisioned as a normal client token for `tokens.shimClient` (default `local`); the shim and the HTTP gate accept any token from the shim file that verifies for some store client, without enforcing that the client is `tokens.shimClient`. The `local` client must exist in webmoat's `clients` map for tasks to pass; the operator adds it. The config and shim token file are re-read on every request, and reloaded again before one retry after a 401, so a rotated token applies without restarting the shim.
- The shim never logs the token, reads no task content and writes no file.

## 12. Logging and failure modes

Log format: UTC ISO timestamp, level, message, key=value fields; one line per event; append; 5 MiB rotation to `.1`; one file plus the rotated copy. A write failure never stops the process or a tool call. `run` writes to the log file only and writes nothing to stdout or stderr.

Never logged: query, URLs with paths or queries, answer, quotations, page text, warnings with text, raw token, hash, salt, request or response body. Logged instead: task id, client id, tool name, state, outcome, reason, durations, byte counts, status codes and endpoint paths.

| condition | behaviour |
|---|---|
| config invalid | `run` exits 2; `check` prints the field and exits 2 |
| lock held by a live image | exit 4 and log the pid |
| MCP bind fails or port is in use | exit 3, remove the lock and endpoint |
| token store invalid | exit 3; `check` names the file |
| token store missing | starts empty; `status` shows absent; the first `token mint` creates it |
| token store not user-only on Unix | exit 3; `check` names the mode |
| records file unwritable | log; keep the in-memory map; a later write retries |
| unknown or revoked token | 401; log the client id when known, never the token |
| rate or in-flight limit | 429 with `Retry-After: 1`; the task is not created |
| webmoat endpoint missing or unreachable | submit fails; tool error `unavailable`; metadata `lost` `forward`; one retry after re-reading the endpoint |
| webmoat busy | tool error `busy`; metadata `done` `busy` |
| webmoat host denied at admission | tool error `host_denied` with `deniedHosts`; metadata `done` `host_denied` |
| webmoat unknown client | tool error `internal`; metadata `lost` `auth`; log the client id |
| `ask` wait expires | success with task id and `state: "running"`; gatehouse keeps polling and caches the record; `result` reads the cache |
| background poll deadline passes | metadata `lost` `expired`; `result` returns `lost` `expired` |
| webmoat record missing on read | `lost`; metadata `lost` `retention` (`restart` is startup only) |
| gatehouse restart | queued and running tasks and unread done records become `lost` `restart` |
| stop with in-flight calls | `ask` returns `unavailable` `stopping`; `result` finishes; no task is cancelled |
| result cache full | oldest evicted; an unread record becomes `lost` `evicted` |

## 13. Bridge contract

The `gatehouse` definition in `foton-api-bridge-proj/docs/specsheet/02-service-definitions.md` carries the stop command:

```json
"commands": {
  "stop": { "program": "<root>/gatehouse.exe", "args": ["stop"], "timeoutMs": 20000 }
}
```

Everything else matches: managed launch `gatehouse run --config <root>/config.json`, lock readiness with `staleAfterMs` 5000, status timeout 2000, `readyTimeoutMs` 5000, `stopGraceMs` 10000, `restartLimit` 2, `idleAfterMs` 900000 as the whole-group idle stop (webmoat carries `idleAfterMs` null; the container keeps `maxLifetimeMs` 900000 per batch), and no dependencies because gatehouse calls webmoat over loopback at task time and its readiness does not depend on webmoat being ready first. The MCP port and the token store stay in gatehouse's config and are not in the definition. No definition in this group of programs belongs to any sibling project.

The `run` exit classification is bridge spec 04: 0 clean stop, 2 config or usage, 3 startup failure, 4 a live lock held by a different executable copy. Exit 4 is unowned, not a crash: the bridge reports it, holds, and neither retries nor kills. Exit 0 while the bridge is not stopping is reported and restarted under the budget.

No wake poll or ack endpoint is added to gatehouse control endpoint. Gatehouse never calls the bridge and reads no bridge endpoint; a relay-style pulled wake would duplicate the demand path webmoat itself drives. A fresh root reaches ready with an empty token store; the first `token mint` creates the store and best-effort reloads the running gatehouse.

Traffic between bridge and agent travels over the relay endpoint on the bridge sending paths; no bridge answer JSON object enters gatehouse, webmoat, the spool or the container, and agents still reach gatehouse over MCP exactly as section 7 specifies. Resource leases sit outside gatehouse: the bridge leases two capacity-1 toolchain slots (one on the OpenCode host, one on a peer) and the installed Firefox and ungoogled Chromium on dedicated profiles, each lease carrying the holding user, an endpoint and an expiry, and the next agent gets `busy`. Gatehouse gets no Docker socket under any lease, and no lease client is defined here.
The bridge-to-sibling operating-data exchange (systems, GPU, provider, token and queue data) is undefined in payload, port, cadence and authentication and wholly outside this group of programs (bridge spec 09); no client for undefined bridge-to-sibling operating data is defined in gatehouse or in webmoat, and the bridge endpoint file is the local control discovery file and carries no snapshot.

## 14. Verification checklist

- `token mint` writes one entry, prints the raw token once or the file path, and `tokens.json` contains no raw token.
- `token list` and `token status` print prefixes only; the shim state is `present` after `--out`, `stale` after a store rewrite, and `missing` after the file is removed.
- `token rotate` invalidates the old token at the next request; `token revoke` deletes the entry and the shim file; `--dry-run` writes nothing.
- A valid token maps to its client; a missing, wrong, revoked or malformed token gets 401; a second client cannot read the first client's task.
- Every `/mcp` JSON reply carries a `bodyHash` head field verifying over its exact bytes; for a client listed in `mcp.requireHashClients` a correct field is accepted, a tampered body, wrong or malformed field, and a missing field answer 400 `hash-mismatch` JSON-RPC error with body length and short prefixes only; an unlisted client without the field stays accepted; a present wrong or malformed field fails closed for every client; 202 and status-only 401/429 carry no field.
- `initialize` returns the server info and tools capability; `tools/list` returns `ask` and `result`; `ping` answers; an unknown method is `-32601`; a malformed `tools/call` envelope is `-32602` and an argument that fails the tool schema is a tool result with `invalid`.
- The MCP body cap, connection cap and per-client rate limit hold; the control endpoint and the MCP port are separate; the bridge never reads the control token.
- `ask` validates and clamps, mints one task id, persists metadata, forwards the task JSON body, polls to the wait, and returns the record or the id and state.
- `result` returns a fetched record once, then `not_found` `consumed`; a running task returns its state; an unknown id is `not_found`.
- A webmoat `host_denied` is a tool error with `deniedHosts`; a `busy` is a tool error with `retryAfterMs`; a webmoat record with `refused_screen` or `failed` is a successful tool result.
- Forwarding reaches webmoat over loopback in both modes; gatehouse never calls the bridge or a container runtime.
- A stopped webmoat is `unavailable` after one retry; a held or exhausted bridge demand returns as a done `busy` record.
- The metadata file holds no content; 1000 records cap and oldest eviction hold; a restart marks queued, running and unread done tasks `lost`.
- The result cache holds 512 records, retention expires an unread record as `lost`, and a read removes the cache entry.
- `cancel` removes a queued task and caches its cancelled record; a running task is marked pending and fetches `cancelled` later; a done task is 409.
- `status` rows are fixed and exit 0 within 1800 ms; the lock ready condition holds; the bridge reads pid, exe, `started` (30 second tolerance) and phase from the lock and runs status as a separate display command. Under the bridge, a foreign live lock exits 4 and is reported unowned with no retry and no kill; the CLI re-reads the endpoint file once on a 401 and retries once.
- `stop` completes within the 10 s grace; in-flight `ask` calls get `unavailable`; no forwarded task is cancelled.
- `ensure` reports managed under the marker and starts a standalone instance otherwise.
- A reinstall with changed bytes keeps one previous copy, a dry run changes nothing, configs survive reinstall and remove, and install and remove exit 0, 2 or 4 as section 3 states.
- Plain install registers the `gatehouse-startup` and `gatehouse-ensure` entries running `ensure` only, and a managed install removes them and writes the marker.
- The stdio shim proxies initialize and a tool call, writes no protocol noise to stdout, exits 3 on a missing token and 1 on a refused connection.
- A token store write by the CLI reloads a running gatehouse best-effort, prints `reload: skipped` when none runs and `FAIL reload` on failure, and `--out` writes are 0600 with path and prefix only.
- The stdio shim re-reads config and shim token on every request and reloads before one retry after a 401, so a rotated shim token applies without restarting the shim, and missing config or token at startup exits 3.
- Logs carry no query, URL, answer, token, hash or page text.

## 15. Open items

- Names and install layout are decided in step 1 of docs/HISTORICAL-PHASE-0-DISCUSSION.md and integrated here: gatehouse, /mcp, ask, result, installer subcommands on each binary, and no separate deploy binary in version 0.1.0. Step 3 common process shape is decided in step 3 of the same document and integrated here. Step 4 gatehouse contract is decided in step 4 of the same document and integrated here. Phase 0 is closed in steps 8 and 9 of the same document, and building started at phase 1 in `docs/HISTORICAL-BUILD-PLAN.md`.
- How webmoat starts in bridged mode is decided in step 7 (docs/HISTORICAL-PHASE-0-DISCUSSION.md): the bridge starts webmoat first on a `bridge:web` ask, waits for lock phase `ready`, then starts gatehouse, with no dependencies field on either definition. This gatehouse is not a start requester and reads no bridge endpoint.
- Rate-limit and in-flight values: 60 requests per minute and 4 in flight are the initial values built in Phase 2 and kept since; fixing them by spec change waits on measured evidence (step 8.4).
- Per-client budget and deadline overrides. v1 uses one global task budget; webmoat clamps.
- MCP protocol negotiation follows the rmcp SDK versions gatehouse-mcp supports (up to 2025-06-18 in the Phase 2 build, proven by raw JSON-RPC interop probes and by the Phase 5 standalone runner's spawned-shim drive against the real image under Docker, the Docker gate passes), and remote TLS. Gatehouse answers plain HTTP behind a private link or a terminator.
- A daily quota. Task queue quotas stay in webmoat; no daily counter is defined here.
- The `local` client's host list in webmoat's config, settled with the webmoat contract in step 5. Shim token provisioning is decided in step 4: mint or rotate the shim client with `--out` to the shim file, and the shim re-reads it on every request.

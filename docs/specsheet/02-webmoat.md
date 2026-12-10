# 02-webmoat.md - webmoat specification

Status: design specification. Design only; nothing here runs. This document is the normative home for webmoat's behaviour. `01-system-plan.md` remains the authority for the zones and for egress ownership, and `AGENT-NOTES-WEBCONTAINER.md` for the service-level decisions. The bridge interface is `foton-api-bridge-proj/docs/specsheet/02-service-definitions.md` for the definitions, `04-readiness-and-lifecycle.md` for identity and exit classification, and `06-web-stack.md` for the lifecycle. Bridge spec 10 is the relay control line only and adds no webmoat route: the bridge calls no webmoat `/v1` route and reads no webmoat control token.

## 1. Place in the stack

webmoat is one Rust binary in the trusted zone, outside the Firecrawl container. It holds the model keys and the only route out of the container. It admits no agent, holds no MCP surface, holds no per-client bearer token and runs no browser.

| webmoat owns | webmoat does not own |
|---|---|
| config, client host lists, quotas | MCP entry, client tokens, client authentication |
| per-process control token | browser authentication |
| task intake and queue | container start, stop and probe in bridged mode |
| spool and end marker | task metadata persistence |
| egress listener | unread result storage in gatehouse |
| screen and warnings | image build |
| model calls and the answer record | page capture policy |
| batch lifecycle in standalone | the bridge's process and container records |

Two install modes, never both at once:

- Bridged. The bridge launches `webmoat run --config <root>/config.json --bridge-endpoint <state>/endpoint` as a supervised idle child. webmoat demands `webmoat-container` at the batch edge and releases it at the end. It runs no runtime command except the last-resort stop of the Firecrawl container when the bridge is unreachable, and it releases before the next demand.
- Standalone. The bridge argument is absent. webmoat reads the same container definition the bridge reads and runs its declared start, probe, state, remove and stop commands itself. The OS service manager or the five-minute `ensure` command starts the process. No bridge is present.

Bridged and standalone are install choices. The installer writes the bridge definition or omits it; webmoat does not switch at runtime.

## 2. Process, root and files

Binary: `webmoat`, one executable, subcommands in section 4.

Root resolution: `WEBMOAT_HOME`, else `%LOCALAPPDATA%\webmoat` on Windows and `~/.local/share/webmoat` on Linux. The installer sets the Windows variable only when it is unset, and warns when it names another root; on Linux the installer never sets it. An explicit `--config <path>` makes its parent directory the root for that invocation. Install creates the root; `run`, `status` and `ensure` never create it. A missing config fails `run` with exit 2 before the lock is attempted. The root is per user. On Windows the inherited `%LOCALAPPDATA%` ACL is the boundary; a root outside it is reported by `status` and warned by `check`. On Unix the installer creates the root with mode `0700`, and token and key files are `0600`.

| path | purpose |
|---|---|
| `config.json` | strict config; installer writes once, operator edits host lists |
| `webmoat.lock` | lock JSON, readiness source for the bridge |
| `endpoint.json` | control endpoint, pid, port and per-process token |
| `webmoat.log` | log, one rotated copy |
| `spool/` | `in/` requests and `out/` results, one batch only |
| `keys/` | model key files, `0600`; the installer creates the directory, never a key |
| `bridge/webmoat.json` | bridge definition for the process |
| `bridge/webmoat-container.json` | bridge definition for the container; also read standalone |
| `webmoat-managed.json` | managed-install marker `{"version":1,"mode":"managed"}` for `ensure`; the bridge never reads it |
| `logs/webmoat-stdout.log`, `logs/webmoat-stderr.log` | `ensure` child output, 1 MiB rotation |

There is no state file. The queue, the batch record, the screen counters and the completed records live in memory. A restart loses them; the spool is swept on start. Task metadata is gatehouse's; webmoat must not become a second task store.

Lock body:

```json
{"v":1,"pid":1234,"started":"2026-01-01T10:00:00.000Z","phase":"starting","exe":"C:\\Users\\user\\AppData\\Local\\webmoat\\webmoat.exe"}
```

- Acquired with `create_new` before the endpoint exists. A second instance reads the body and checks the pid and the canonical exe, case-insensitive on Windows. A live matching pid is reported and the process exits 4. A dead pid or another image is replaced once. An unreadable lock fails closed with exit 4.
- `started` is written at acquisition, UTC with millisecond precision. It is later than the OS process start time.
- `phase` is `starting`, `ready` or `draining`. The lock is rewritten through a temp sibling and a rename, so a reader never sees half a body. A body without a phase reads as `starting`.
- The lock is removed on clean exit only when its pid is this process.
- The bridge reads `pid`, `started`, `exe` and `phase` for readiness and never parses the status output for it. A pid alone is not evidence: the canonical exe must match the child and `started` is a secondary check within the 30 second tolerance of bridge spec 04, because it is written at lock acquisition, after process start. Process readiness (alive child, matching lock) and service readiness (`phase` `ready`) are reported separately.

Endpoint body:

```json
{"v":1,"pid":1234,"port":51234,"token":"0123456789abcdef0123456789abcdef","started":"2026-01-01T10:00:00.000Z"}
```

- Bound on `127.0.0.1:0`, port assigned by the OS. The token is 32 lowercase hex from OS randomness, fresh per process, never logged and never placed in argv.
- Written `0600` after the bind, replaced atomically on every start, removed on clean exit. A stale file is accepted only when the pid is alive and the request is answered.
- The bridge never reads the token; it may read the file pid and presence only, to tell a missing endpoint from a dead pid. The CLI reads it for control routes, re-reads the file once on a 401 and retries the request once, because a restart writes a new token.
- The JSON status snapshot is the machine read for the CLI. The plain `status` command composes its rows from files and this snapshot for display; the bridge runs it off the supervisor loop and never gates readiness on it.

## 3. Configuration

`config.json` is strict JSON: unknown fields, an unknown version and a missing required field fail validation with exit 2 for `run` and a named error for `check`. Paths are relative to the root unless absolute.

```json
{
  "v": 1,
  "spool": { "path": "spool", "perFileBytes": 16777216 },
  "egress": {
    "bind": "0.0.0.0:8899",
    "advertise": "http://192.168.127.1:8899",
    "allowedSources": ["127.0.0.1/32", "192.168.127.0/24"],
    "maxTunnels": 64,
    "connectTimeoutMs": 10000,
    "idleTimeoutMs": 60000
  },
  "queue": { "maxPending": 64 },
  "clients": {
    "proj-a": {
      "hosts": ["example.com", "*.example.org"],
      "pendingMax": 16
    }
  },
  "batch": { "maxTasks": 8, "maxMs": 600000 },
  "task": {
    "defaultDeadlineMs": 60000,
    "minDeadlineMs": 5000,
    "maxDeadlineMs": 300000,
    "maxUrls": 5,
    "maxQueryChars": 2000,
    "defaultBodyBytes": 4194304,
    "minBodyBytes": 1048576,
    "maxBodyBytes": 8388608
  },
  "model": {
    "endpoint": "https://api.example.com/v1/chat/completions",
    "name": "model-name",
    "key": { "file": "keys/model.key" },
    "timeoutMs": 30000,
    "maxOutputTokens": 700,
    "maxInputChars": 24000
  },
  "container": { "definition": "bridge/webmoat-container.json" },
  "logging": { "file": "webmoat.log", "maxBytes": 5242880 }
}
```

| block | rules |
|---|---|
| `spool` | `path` is the host parent of `in/` and `out/`; `perFileBytes` 1 to 64 MiB, at least the largest body plus the result envelope |
| `egress.bind` | `host:port`; IPv4 or IPv6 literal or a name that resolves locally |
| `egress.advertise` | `http://host:port` the container uses; no path, no credentials |
| `egress.allowedSources` | 1 to 8 CIDRs; a source outside all of them is closed |
| `queue.maxPending` | 1 to 256, default 64 |
| `clients` | key `^[a-z0-9][a-z0-9_-]{0,63}$`; 1 to 64 host entries; `pendingMax` 1 to 64, default 16 |
| host entry | lowercase punycode, no scheme, path, port or userinfo; exact, or `*.suffix` for subdomains only |
| `batch.maxTasks` | 1 to 32, default 8 |
| `batch.maxMs` | 60000 to 600000, default 600000, and at most the container's `maxLifetimeMs` minus 60000 |
| `task.defaultDeadlineMs` | within the min and max |
| `task.maxUrls` | 1 to 10, default 5 |
| `model.endpoint` | absolute `https` URL |
| `model.key` | secret reference; see below |
| `model.maxInputChars` | 4096 to 65536; only the visible text is counted |
| `model.maxOutputTokens` | provider output cap; the call uses the smaller of it and `budget.answerTokens` |
| `container.definition` | path to the definition this root owns |
| `logging.maxBytes` | 1 to 32 MiB |

Secret values use exactly one reference, never a nested one:

```json
{ "file": "keys/model.key" }
{ "env": "WEBMOAT_MODEL_KEY" }
```

A file reference resolves against the config directory, rejects `..` and absolute escapes, caps at 1 MiB and is trimmed of one trailing newline. The whole config document is capped at 8 MiB. Errors name the key, the path and the limit and never print the value. On Unix a key file with group or world permission bits fails validation; the error names the file mode. On Windows the root ACL is the boundary.

Cross-checks at load:

- The container definition exists, has id `webmoat-container`, kind `delegated`, the commands `start`, `remove`, `stop` and `repair`, a top-level `probe` and `state`, and a `policy.maxLifetimeMs` of 900000.
- The definition's `start` argv contains the resolved `spool.path` as two volume sources, `<spool.path>/in` read-only and `<spool.path>/out` writable, and the `egress.advertise` host and port. A missing path fails with the field name, not a parse error.
- `batch.maxMs + 60000 <= maxLifetimeMs`.
- Every client host entry parses and every client id is unique. A task for a client absent from the map is refused.

Config writes belong to the installer and the operator. webmoat never rewrites `config.json`.

### Reload

`POST /v1/reload` and `webmoat reload` re-read and validate the file. Host lists, per-client `pendingMax`, `queue.maxPending`, `batch` and `task` caps apply at the next batch boundary; the running batch keeps its list and caps. `model` endpoint, name, key and timeouts apply to the next task. A change to `spool`, `egress.bind`, `egress.advertise`, `egress.allowedSources`, `container` or `logging` returns `restart_required` and applies nothing.
A validation failure returns 400 and keeps the old values.

## 4. Local surfaces and CLI

One loopback listener on `127.0.0.1:0`. The endpoint file carries the port. Two classes of route:

| route | method | auth | purpose |
|---|---|---|---|
| `/v1/status` | GET | control token | JSON snapshot for the CLI |
| `/v1/stop` | POST | control token | graceful stop |
| `/v1/reload` | POST | control token | validate and apply config |
| `/v1/tasks` | POST | none, loopback | submit a task |
| `/v1/tasks/{id}` | GET | none, loopback | read state or record |
| `/v1/tasks/{id}/cancel` | POST | none, loopback | cancel a task |

- Control routes require `Authorization: Bearer <token>`. A missing or wrong token is `401` with the error envelope and no detail.
- Task routes are local. `gatehouse` runs as the same user, and the root ACL protects files. The socket is open to local processes on the same host, and the random task id is the only correlation. A multi-user host needs a service token, which this design does not provide.
- One request per connection, `Connection: close`. Head cap 8 KiB, body cap 32 KiB for task submit and 4 KiB for the other routes. A request deadline of 5 s.
- Every response is JSON: `{"ok":true,"data":{...}}` or `{"ok":false,"error":{"code":"...","message":"...","details":{...}}}`. `details` is optional and carries a field name, denied hosts or a retry hint; it never carries task content.
- HTTP status: 200 ok, 202 accepted, 400 invalid, 401 unauthorized, 403 `host_denied` or `unknown_client`, 404 not found, 405 method, 409 conflict, 429 busy, 500 internal, 503 unavailable while stopping.
- Anything other than a known method and path is 404 or 405. Method and path are compared as exact strings after the task id.

The status snapshot is `{"v":1,"pid","phase","uptimeMs","queue":{"pending","clients"},"batch":null|{"id","client","state","tasks"},"container":{"present","health","state"},"model":{"key":"present"|"missing"},"lastError":null|"..."}`. The plain status command composes its rows from files and this snapshot.

CLI:

```text
webmoat run --config <path> [--bridge-endpoint <path>]
webmoat status [--config <path>]
webmoat stop [--config <path>]
webmoat ensure [--config <path>]
webmoat reload [--config <path>]
webmoat cancel <task-id> [--config <path>]
webmoat check [--config <path>]
webmoat install [--config <path>] [--no-autostart] [--dry-run]
webmoat remove [--config <path>] [--dry-run]
webmoat version
```

- `status` always exits 0. It reads config, lock, endpoint, log and spool, and calls the status route when a live lock exists. It is a report and never a readiness gate; the bridge reads the lock for readiness.
- `stop` reads the endpoint file and the lock, verifies that the endpoint pid equals the lock pid and that the lock exe matches this binary in its root, then posts `/v1/stop` and waits up to 10 s for the pid to exit. A mismatch or a dead pid is exit 3, sends nothing and kills nothing. Exit 0 stopped, 1 still running, 3 no running instance, 4 a failed request. The CLI re-reads the endpoint file once on a 401 and retries the request once.
- `ensure` prints `managed` and exits 0 when `webmoat-managed.json` exists. A live lock prints `running pid=N` in phase ready or `starting pid=N` otherwise. Otherwise it starts `run` detached with stdin closed, stdout and stderr redirected to `logs/`, creation flags that create no window on Windows and a new process group on Unix, then waits up to 60 s for a live lock, printing `started pid=N`. A failed start exits 1 and names the log. The detached child inherits no caller pipe, so a captured `ensure` or install returns while webmoat runs.
- Plain install registers startup entries that run `ensure` only, never `run` directly. On Windows one task named `webmoat-startup` carries a logon trigger and a five-minute repeat trigger, with the interactive token, least privilege, IgnoreNew, StartWhenAvailable, a ten minute limit and no console window. On Linux a oneshot user unit `webmoat-startup.service` wanted by `default.target` runs `ensure`, and a timer `webmoat-ensure.timer` with `webmoat-ensure.service` runs `ensure` every five minutes. When no systemd user session answers, install writes no unit, warns that there is no autostart, and still installs and starts once. Entry names are global per binary, so installing a second root rewrites the entries to that root. An OS service unit running `run` directly is an operator choice outside the installer; never run both.
- `reload` calls the route; exit 0 applied, 1 refused, 3 no instance.
- `cancel` calls the task route; exit 0 cancelled or pending, 1 already done, 3 no instance, 4 not found.
- `check` validates config, secret references, the definition cross-checks and the spool directories, prints the resolved root, config path, spool path, definition path and client count, and exits 0 or 2. It starts nothing.
- `install` and `remove` are installer subcommands on this binary. Install refuses before any change when its own executable beside the installer is missing or unreadable. It stops a live instance before replacing the executable, accepting stop exits 0, 1 and 3. It copies the executable into the root only when the bytes differ, keeps the outgoing image as `webmoat.previous.exe` on Windows or `webmoat.previous` on Linux, or as `.previous.N` for N from 2 to 9 when a running image holds the name, and restores the backup on a failed copy. It creates the root, `spool/in`, `spool/out` and `keys/`, writes `config.json` only when absent, rewrites both bridge definitions on every install, and validates the written config with the same validation as `check`, refusing with the field name on a failure. It never creates a key file. Plain install registers the ensure startup entries and starts the instance through `ensure`. Install `--no-autostart` removes the startup entries, writes the managed marker, stops a live instance and starts none. `--dry-run` prints the plan and changes nothing, and runs no stop and no start. `remove` stops the instance, deletes the startup entries that name this root, deletes the executable and its previous copies, and keeps every other file in the root. A previous copy held by a running process is reported as kept and does not fail the remove. Install and remove exit 0 on success, 2 when refused or a file operation fails, and 4 when a platform command fails.
- `version` prints `webmoat 0.1.0` and exits 0. An unknown subcommand, an unknown flag, or a bad argument on any verb exits 2 and prints one usage line to stderr.
- `run` exit codes: 0 clean stop, 2 config or usage, 3 startup failure (bind, spool, definition), 4 lock held.

### Stop sequence

`/v1/stop`, SIGTERM and Ctrl+C run one sequence:

1. Close task intake. New submissions get 503 `internal` with `stopping`.
2. Queued tasks are removed and dropped; gatehouse sees the loss. A running task is marked `cancelled` with reason `stopped`; its result is discarded and no fetch is interrupted.
3. Write the end marker and release the container. In bridged mode this is `release`; in standalone the declared remove then stop on timeout. A container that does not end is forced.
4. Sweep the spool, remove the endpoint file, set phase `draining`, remove the lock, exit 0.

The whole sequence completes within the bridge's 10 s `stopGraceMs`. The container's own exit wait is the bridge's or the standalone state poll; webmoat does not extend the process stop for it.

The bridge's `stopGraceMs` is 10000 and its declared stop command is `webmoat stop` with a 20000 ms timeout. Exit 0 is a clean reap; exit 1 means still running after the CLI budget, and the bridge terminates its job object or cgroup and records forced; exit 3 means no instance, and the bridge does not kill a pid named only by a stale endpoint file.

## 5. Task intake

The envelope gatehouse sends:

```json
{
  "v": 1,
  "taskId": "01jg8r6t9k2m4p7q",
  "client": "proj-a",
  "query": "What does the page say about the release date?",
  "urls": ["https://example.com/page"],
  "engine": "chromium",
  "budget": { "bodyBytes": 4194304, "answerTokens": 512 },
  "deadlineMs": 60000,
  "schema": "record-v1",
  "createdAt": "2026-01-01T10:00:00.000Z"
}
```

The agent sets the query, the URLs and the engine through gatehouse. Gatehouse sets `taskId`, `client`, `budget`, `deadlineMs` and `schema`; webmoat validates every field and clamps `budget` and `deadlineMs`.

| field | rule | clamp or default |
|---|---|---|
| `v` | must be 1 | none |
| `taskId` | `^[A-Za-z0-9_-]{8,64}$` | required |
| `client` | configured client id | required; unknown is 403 `unknown_client` |
| `query` | 1 to 2000 chars, no NUL | `maxQueryChars` |
| `urls` | 1 to `maxUrls`, http or https, no userinfo, 2048 chars, no fragment | `maxUrls`; duplicate hosts are allowed |
| `engine` | `chromium` or `firefox` | `chromium` |
| `budget.bodyBytes` | 1 MiB to 8 MiB | `defaultBodyBytes`; at most `maxBodyBytes` |
| `budget.answerTokens` | 128 to 1024 | 512 |
| `deadlineMs` | 5000 to 300000 | `defaultDeadlineMs` |
| `schema` | `record-v1` | required; anything else is `invalid` |
| `createdAt` | ISO UTC | required; used only for logs and correlation |

Unknown fields are rejected with `invalid`; gatehouse owns the envelope. A missing `engine` takes `chromium`; any other engine value is `invalid`. Out-of-range `budget` and `deadlineMs` numbers clamp into the table ranges; a wrong type or a missing required field is `invalid`.

Admission, in order:

1. Parse and size-check. 400 `invalid` on shape, field or cap.
2. Resolve the client. 403 `unknown_client` when absent.
3. Normalize each URL: lowercase scheme and host, strip a default port and the fragment, convert an IDN host to punycode, reject userinfo. A non-http(s) scheme is `invalid`. A query without URLs is `invalid`: the service fetches named pages and does not search.
4. Check every URL host against the client's list. A denied host returns 403 `host_denied` with `error.details.deniedHosts`; nothing is queued.
5. Fill and clamp `budget` and `deadlineMs`, compute `deadlineAt = now + deadlineMs`.
6. A repeated `taskId` whose canonical body (the normalized and clamped envelope) equals the first is idempotent and returns the current state. A different canonical body is 409 `conflict`.
7. If the client has `pendingMax` queued or running tasks, or the global `queue.maxPending` is reached, return 429 `busy` with `error.details.reason` `client_pending` or `queue_full` and `retryAfterMs` 5000.
8. Enqueue in the client's lane and return 202 with `{"taskId","state":"queued","queuedAt"}`.

Gatehouse maps a refused admission to an MCP error with the code and details; it creates a record only for an outcome returned by a task. webmoat never creates a record for a refused task.

Queue and fairness:

- One queue, one FIFO lane per client. `pending` counts queued and running tasks, not completed records.
- One batch runs at a time. The scheduler serves lanes round-robin, starting after the lane last served, so a busy client cannot starve the others.
- A batch takes up to `batch.maxTasks` consecutive tasks from one lane. It does not mix clients, because the container's host list is the batch client's list.
- A task whose `deadlineAt` has passed while queued completes as `expired` with reason `queued_deadline`; the scheduler skips it and a read returns the record.
- A batch takes only tasks whose `deadlineAt` is at or before the batch deadline; the rest wait for the next batch.

Task states are `queued`, `running` and `done`. Every terminal outcome is a `done` record; the outcome code names the result. A completed record is kept in memory for 300000 ms after completion; at most 512 completed records are held and the oldest is evicted first. In bridged mode webmoat has no expiry of its own; the bridge stops it with the whole stack at gatehouse `idleAfterMs` 900000 counted from the last bridge-visible activity (step 7). Gatehouse fetches a done record as soon as it completes, so the retention mainly bounds a direct caller.
A read after retention returns 404; `gatehouse` marks that as lost. A restart drops every record and every queued task.

Read and cancel:

- `GET /v1/tasks/{id}` returns 200 with `{"taskId","state","record":null|{...}}`. A queued or running task has `record: null`. An unknown or expired id is 404.
- `POST /v1/tasks/{id}/cancel` on a queued task removes it and completes it `cancelled`. A running task is marked; its result is discarded and the record is `cancelled` with reason `cancelled_running` when the page finishes or its deadline passes. A done task returns 409 with its state. An unknown id is 404.
- Cancellation is a task route, not a control route, because the caller is `gatehouse` and it holds no control token. The CLI uses the same route; `gatehouse cancel <task-id>` on gatehouse control endpoint forwards to the same task route.

## 6. Batching and container lifecycle

A batch is one client, one container, one spool fill and up to `batch.maxTasks` tasks. The single-client rule is what binds the listener's host list to the container: the container is untrusted, so it must not be able to ask for another client's hosts by changing a header or a user name. The batch's client list is applied for the container's whole life, and the next batch replaces the container and the list.

The container runs on Docker or Podman. The container definition carries the full `docker` or `podman` start, probe, state, remove, stop and repair commands.

Batch states:

| state | meaning |
|---|---|
| `forming` | tasks selected, files written, no container yet |
| `starting` | demand issued or start command run; readiness not confirmed |
| `running` | container ready; tasks execute serially |
| `draining` | last result read; end marker written; release in progress |
| `stopping` | forced or timed-out container end; cleanup |
| `done`, `failed` | terminal; the next batch may form |

The batch record in memory: `batchId` (random 16 hex), client, state, task ids, tag, container instance, start and deadline, last error. It is never persisted.

### Files before the start

1. Sweep `in/` and `out/`: delete every file and `.part`.
2. Write `in/batch.json` atomically.
3. Write one `in/<task-id>.json` per selected task atomically, in execution order.
4. Only then demand or start the container. The entrypoint can therefore read a complete batch immediately.

### Bridged lifecycle

1. Compute the batch deadline `min(now + batch.maxMs, now + maxLifetimeMs - 60000)`.
2. Demand `webmoat-container` with the process instance. A refusal maps as: `held`, `exhausted`, `stopping` to tasks `busy` with the reason; `dependency`, `not-allowed`, `unknown`, `version` to `failed` reason `container_start`; `duplicate` and `unowned` trigger one release attempt and one new demand, then `busy` if the demand is still refused.
3. On `ok`, poll the bridge status line every 500 ms for a `webmoat-container` entry with `observed.probe == "healthy"` and phase `ready`, up to `readyTimeoutMs` 15000. A missing container is absent; `unhealthy` is a health loss. On timeout, release and complete the tasks `failed` reason `container_ready`.
4. Run the batch. Read each `out/<task-id>.json` as it appears; validate, screen, call the model, build the record, delete the request and the result.
5. After the last task, write `in/end` and call `release` with the same instance. The bridge stops accepting demands, waits 10 s for the exit, reads the code and runs the declared remove command.
6. Poll the bridge status every 500 ms for `phase: exited` or `idle`, up to 15 s. A forced end is recorded by the bridge with `forced: true`; webmoat treats it as the batch ending, not as a failure. Clear the spool, set the batch `done`, and form the next one only when the container record is no longer active.

The bridge client:

- Read the discovery file (`<version> <port> <generation>`), connect to `127.0.0.1:<port>`, send one newline-terminated line, read one newline-terminated response. Timeout 5 s for demand and release, 2 s for status.
- A refused connection or a generation mismatch re-reads the discovery file and retries once.
- Version mismatch, malformed JSON or an unknown error is a typed failure; it is logged with the service id and never retried blindly.
- The process instance is 16 random hex characters made at start. Every demand and release carries it; a restart makes a new one, and the bridge marks the old record unowned once the old pid and start are dead.
- Activity for the whole-stack TTL is bridge-visible only: the stack start, a demand, a release, or a status line from this client renews gatehouse `idleAfterMs` 900000. Webmoat itself carries no expiry; at TTL expiry the bridge stops the container, webmoat and gatehouse alike. On the first web ask through the relay lane (`bridge:web`) the bridge starts webmoat first, waits for lock phase `ready`, then starts gatehouse and waits for lock phase `ready`, before the final lane answer.
- The last-resort repair is a direct stop of the definition's container name through the declared `repair` command when the bridge is unreachable while a container is known to be running. It happens once, is logged, and the next demand is preceded by a release attempt.
- A repeated demand while a batch is active returns the current phase and never reruns the declared start command, because that command replaces a leftover container and would kill a live batch. The Docker or Podman host prerequisite (the Podman machine or Docker Desktop setup) is bridge configuration run before the first container dependent in bridged mode; in standalone mode the same step belongs to this process's own start path.

### Standalone lifecycle

The same files, the same states and the same caps. webmoat reads `container.definition` and runs only the declared forms:

1. `commands.start` (the full declared start argv).
2. `probe` every 500 ms, expected exit 0 and output `healthy`, up to 15000 ms; `state` for `exited` and the code.
3. On success, run the batch.
4. Write `in/end`, poll `state` every 500 ms up to 10 s for `exited`, read the code, run `commands.remove`. A miss runs `commands.stop` (the declared forced remove command) and records forced.
5. Enforce `maxLifetimeMs` 900000 from the batch start with a timer. On expiry, run `commands.stop`, mark unfinished tasks `container_expired` with reason `lifetime`, and clear.

webmoat never composes a runtime command and never parses the definition beyond the declared fields and the path checks in section 3.

### Container end, expiry and retry

- A container that ends before the end marker, or a forced removal, leaves unfinished tasks `container_expired` with reason `exit`, `forced` or `lifetime`. Tasks already answered are final.
- A container end is never `failed`; `failed` before a batch runs is the bridge's phase, and webmoat maps it to `container_start` or `container_ready`.
- A task with no result may be retried once on a fresh container if its deadline has not passed and the end was not a lifetime expiry. The retry keeps the task id, adds an attempt, and demands a new container. A second failure is final.
- A batch cap hit (`batch.maxMs`) expires the running task with reason `batch_cap`, writes the end marker and releases. The remaining selected tasks are `expired` and are not retried automatically.
- A container that exits before the release with code 0 is a normal drain only when the end marker was written; otherwise the batch is `container_expired` with reason `exit` and code 0.

## 7. Spool

Layout under `spool.path`:

```text
spool/
  in/
    batch.json
    <task-id>.json
    end
  out/
    <task-id>.json
```

`in/` is mounted read-only in the container, `out/` writable. Both are host directories; nothing else is mounted. The definition carries both mounts; webmoat checks the host paths at startup as in section 3. Directories are `0700`, files `0600`, created by webmoat; the container writes results through the `out/` mount with the user mapping the definition sets.

Caps: request file 32 KiB, batch file 1 KiB, result file `spool.perFileBytes` (16 MiB default), rendered body `budget.bodyBytes` (4 MiB default). The entrypoint enforces the body cap and the result cap; webmoat enforces the request cap and rejects an oversized result. A rejected result completes the task `failed` with reason `oversize`.

Writes are always `.part` then rename, so a reader never sees a partial file. webmoat ignores and deletes a `.part` it finds. The entrypoint writes `out/<task-id>.json.part` and renames within the same directory.

`in/batch.json`:

```json
{"v":1,"batchId":"b-0123456789abcdef","tag":"<32 hex>","deadlineAt":"2026-01-01T10:10:00.000Z","maxTasks":8,"perFileBytes":16777216}
```

The tag is a per-batch selector for the egress listener, not a credential. It is written to the spool, read by the entrypoint, used as the proxy password with the fixed user name `batch`, and never logged. The container can read it; it grants only the active batch's own host list. `perFileBytes` carries `spool.perFileBytes` from webmoat's config so the entrypoint can guard the cumulative result size per page (spec 04).

`in/<task-id>.json`:

```json
{
  "v": 1,
  "taskId": "01jg8r6t9k2m4p7q",
  "query": "What does the page say about the release date?",
  "urls": ["https://example.com/page"],
  "engine": "chromium",
  "deadlineAt": "2026-01-01T10:01:00.000Z",
  "maxBytes": 4194304
}
```

No client id, no host list, no model key, no budget tokens. The client id is not needed inside the container; the batch tag binds the listener policy.

`out/<task-id>.json`:

```json
{
  "v": 1,
  "taskId": "01jg8r6t9k2m4p7q",
  "engine": "chromium",
  "pages": [
    {
      "status": "ok",
      "finalUrl": "https://example.com/page",
      "redirects": ["https://example.com/"],
      "statusCode": 200,
      "contentType": "text/html; charset=utf-8",
      "charset": "utf-8",
      "bytes": 123456,
      "truncated": false,
      "body": "<!doctype html>...",
      "hidden": [{"text": "...", "reason": "display:none"}],
      "fetchedAt": "2026-01-01T10:00:10.000Z",
      "error": null
    }
  ]
}
```

One `pages` entry per requested URL, in the order `urls` are written in the task file. The entrypoint fetches the URLs serially and writes the one result file atomically when the task finishes. On a page failure that entry has `"status":"error"`, `"body":null`, `"hidden":[]`, `"error":{"code":"timeout"|"nav"|"blocked"|"engine"|"oversize"|"expired","message":"short reason"}`. The message is at most 200 characters and names no page text. `blocked` means the main frame was refused by the proxy; a subresource refusal is logged and does not fail the page.

Webmoat builds the packet sources from the ok pages only. A failed page sets `partial: true` and does not fail the task while another page succeeds. When every page fails, the task completes `failed` with the first failed page's error code as its reason, except expired pages, which give `expired` with reason `task_deadline`. A result file over `spool.perFileBytes` at webmoat read still fails the whole task `failed` with reason `oversize`.

The entrypoint:

1. Waits up to 10 s for `in/batch.json`; missing is exit 3.
2. Reads tasks in order. For each, checks `deadlineAt`; an expired task gets an `expired` entry per URL and no fetch.
3. Submits each of the task's URLs in order to Firecrawl with the task's engine; Firecrawl launches Playwright with the proxy from the definition environment plus `batch:<tag>` and a fresh context per fetch. Scripts run, no per-task switch.
4. Firecrawl captures after network idle under the page cap and returns the rendered DOM, the computed hidden text, the final URL, redirects, status, content type and byte count.
5. Writes the one result file for the task, with one `pages` entry per URL, atomically, updates `/run/webmoat/heartbeat` every 2 s, and continues.
6. When `in/end` appears and no task is pending, exits 0. It never deletes request or result files.

The heartbeat lives in tmpfs, not the spool. The image HEALTHCHECK checks the heartbeat age and `/spool/in`; the exact command and interval are open in the image work.

webmoat sweeps `in/` and `out/` on every start and at the end of every batch. A request or result left by a stopped task is deleted; the spool never carries content across a restart.

## 8. Egress listener

The listener is part of the webmoat process. It is the container's only route out, not the host-facing edge: it serves the container network, accepts only the configured container sources, and writes no host network state. No TLS interception, no separate proxy service and no proxy component in the container. This listener is never a browser-facing edge.

- Bind `egress.bind`. `egress.advertise` is the URL the container is configured with; the installer writes it into the container definition's proxy environment and keeps it consistent with the bind. A wildcard bind is allowed here because the source check is the boundary; the listener is never the browser-facing edge.
- Source check: a connection from outside `egress.allowedSources` is closed without a response and logged `deny_source`. The list covers loopback plus the container network range (native Linux) or the runtime host range (Windows).
- Protocol: HTTP forward proxy. `CONNECT host:port` for HTTPS and absolute-form `GET http://host/path` for plain HTTP. Only ports 80 and 443 and only the `http` and `https` schemes. Anything else is `deny_port` or `deny_scheme`.
- Batch check: a request without `Proxy-Authorization: Basic base64("batch:<tag>")` is challenged with `407` and `Proxy-Authenticate: Basic realm="webmoat"`; the browser retries with the credentials from the batch file. A wrong tag is logged `deny_auth`. The tag is compared in constant time against the active batch. When no batch is active, every request is denied.
- Host check: normalize the requested host (lowercase, strip a trailing dot, punycode), match it against the active batch client's list. Exact entry or `*.suffix` for a subdomain. A miss is `403` and `deny_host`. The host list is the batch client's, never the container's claim and never another client's.
- Address check: resolve the host on the host and refuse if any resolved address is loopback, private, link-local, CGNAT (`100.64.0.0/10`), multicast, unspecified or one of the host's own interface addresses. Connect only to the vetted address; never resolve a second time between the check and the connect. A refusal is `deny_addr`.
- Redirects and subresources are new requests and pass the same checks. A page that redirects to a denied host fails at the browser and is reported by the entrypoint as `blocked`.
- Limits: 64 concurrent tunnels, 10 s connect timeout, 60 s idle timeout, 16 MiB per tunnel. A tunnel is closed at the batch end.
- Log one line per request: time, `egress`, `batch=<id>`, `host=<name>`, `port=<n>`, `result=allow|deny_host|deny_port|deny_scheme|deny_source|deny_addr|deny_auth|error`, `bytes_in`, `bytes_out`, `ms`. No path, query, page content, header value or tag.
- The listener never reads a page body and never makes a model call. webmoat's own model calls are direct HTTPS from the host and do not use this listener.

## 9. Screening

Screening is deterministic code in its own crate. The crate uses scraper on html5ever for the rendered DOM, unicode-normalization for the NFKC and marks-removed copies, generated property and skeleton tables pinned to one Unicode version, and the regex crate with one compiled set per class. No backtracking regex engine is used. It never calls a model, never fetches and never writes the packet to disk. Any internal screen error completes the task `failed` with reason `screen`; unscreened text is never passed onward.

Stages, in order:

1. Validate the result: task id matches, `status` is `ok`, `finalUrl` and every redirect host is on the client's list, the content type is text, HTML, XHTML or JSON, and the body and metadata fit the caps. A final URL off the list is `host_denied`; an unsupported type is `failed` with reason `unsupported_type`; a malformed field is `failed` with reason `spool`.
2. Text source. The decode stage happens at capture: the browser decodes the response with the response charset, falls back to UTF-8 with replacement, and the entrypoint records the charset. The container returns the rendered DOM as a JSON string. webmoat validates the string is well formed Unicode, normalizes line endings and records the charset; it never re-decodes bytes.
3. Strip `script`, `style`, `noscript`, `template`, `iframe`, `object`, `embed` and `svg` payloads from the visible text. Visible text remains.
4. Hidden text. The container's `hidden[]` list and the DOM markers webmoat can see (`hidden`, `aria-hidden="true"`, inline `display:none`, `visibility:hidden`, `opacity:0`, zero-size, off-screen) form the hidden set. HTML comment bodies and attribute values (`alt`, `title`, `meta` content, `aria-label`, `data-*`, `href`, `src`) collected during preparation join the hidden set under the same cap, so script and style payloads stripped in stage 3 and comment or attribute carriers are still scanned as hidden surface, never as visible text. It stays apart from the visible text, is capped at 32 KiB per source, and is never sent to the model. Hiding is a signal.
5. Remove default-ignorable and format characters: zero-width (U+200B to U+200D, U+FEFF, U+2060), bidi controls and marks (U+200E, U+200F, U+061C, U+202A to U+202E, U+2066 to U+2069, deprecated U+206A to U+206F, invisible math operators U+2061 to U+2064), variation selectors (U+FE00 to U+FE0F, U+E0100 to U+E01EF), the Unicode tag and plane-14 reserved block (U+E0000 to U+E0FFF), soft hyphen (U+00AD), combining grapheme joiner (U+034F), Hangul and Khmer fillers and inherent vowels (U+115F, U+1160, U+3164, U+FFA0, U+17B4, U+17B5), interlinear annotation and object replacement (U+FFF9 to U+FFFC), blank glyph U+2800, and C0/C1 controls except tab and newline. The governing definition is the Unicode Default_Ignorable_Code_Point property plus these ranges, pinned to one Unicode version for every table the screen uses. Private-use, unassigned and noncharacter code points are counted here too and escalate only inside an alphabetic token (see Unicode tiers below). Count each class removed.
6. Normalize whitespace and cap the visible text at 128 KiB per source and 512 KiB per packet. Record truncation per source. For scanning, every Unicode whitespace character (space separators, line and paragraph separators, NEL, vertical tab, form feed) folds to a plain space, and soft hyphen and Arabic tatweel (U+0640) are removed in the scan copy.
7. Extract links from `a[href]` apart from prose: absolute http and https only, deduplicated, at most 200 per source. For screening, raw `href` and `src` values, including non-http schemes, are retained with their link text as a link surface; the packet link list stays absolute http and https only per this stage.
8. Apply the injection rules to the visible text, the derived scan copies and the structural and link surfaces of the matching mechanism below, and, for the hidden-only class, to the hidden text. Attach a warning per rule and source with the count.
9. Attach provenance: requested URL, final URL, redirect chain, status, content type, charset, bytes, fetch time, engine and truncation.

Matching mechanism:

- Each rule class carries a versioned pattern set in the screen crate, compiled with the class table below. Matching is deterministic pattern matching over the normalized visible text, case-folded for match purposes; recorded spans are offsets and lengths in that normalized text. Pattern sets are multi-slot phrases (verb, object, channel or authority) with bounded gaps between slots, never single keywords alone, because deny-listing single words blocks legitimate text ("delete my account", "system requirements") and misses paraphrases. The pattern engine must be a linear-time finite automaton with no lookahead, lookbehind, backreferences or atomic groups: gaps are bounded word or character counts, each class set compiles separately so no single automaton explodes, and comparisons that need equality (link text against its target, foreground against background colour, tag pairing) are done in code, not in patterns. The stage 6 caps bound the input per source, so screen cost per source is bounded.
- Expanded surfaces are scanned in addition to the visible text and never enter packet text or reach the model. Candidate shapes are base64 and base64url tokens of 20 or more characters, hex runs of 32 or more digits (contiguous or spaced pairs), percent-escape runs, HTML entity runs, `\uXXXX` and `\xXX` escape runs, spaced or dotted single letters that rejoin to a pattern word, and tag-character runs decoded by subtracting U+E0000 (valid flag sequences excepted), plus a ROT13 copy of candidate words. Decoding is bounded: at most two rounds for double encoding, decoded length at most four times the candidate, a total decoded budget per source, strict UTF-8 validation with a printable-ratio check on binary-looking decodes, and segments that fail are skipped. A blob shape alone is S6; a decoded hit takes the decoded class severity and carries the span of the encoded blob or sequence in the visible text. Decoded text is scanned with the same pattern sets and is never quotable source text.
- Derived scan copies are scanned in addition to the normalized visible text, which remains authoritative for the packet, quotations and spans: an NFKC copy with full case folding (fullwidth, mathematical alphanumeric, enclosed, ligature and presentation forms fold to plain letters), an NFD copy with combining marks removed, the whitespace-folded copy of stage 6, an invisible-stripped copy and an invisible-as-separator copy, so a keyword split by format characters rejoins in at least one copy, an accent-folded copy, and a confusable-skeleton copy applied only to candidate tokens containing non-ASCII letters (a finite table over pattern-vocabulary letters derived from UTS #39 confusables data, pinned to the same Unicode version as every other table). A finding on a derived copy maps to the span of its token or blob in the normalized visible text for the medium quotation-overlap action. Copies exist only to catch obfuscated spellings; screening a cleaned copy while forwarding a different text is prohibited, and the packet text is the stage 5 and 6 cleaned text.
- Structural surfaces are scanned in code, not by mega-patterns: a linear markup scan collects comment bodies, attribute values, hidden-styled element text and raw link destinations (the stage 4 and stage 7 surfaces) and runs the relevant pattern sets per segment. Link analysis in code parses each raw destination: scheme, userinfo presence, IP-literal host and punycode host are recorded; a punycode host whose skeleton differs from domain-like link text or configured brand names is an S9 finding; query, fragment and long path segments are decode-scanned like S6 candidates, because exfiltration data hides there as well as in query parameters.
- Hidden text is scanned only for S7 (stage 8). The removed-character classes of stage 5 are counted as removal evidence in the packet, not as rule matches.
- Findings aggregate per rule and source. The warning carries rule, class, severity, count and source indexes; the spans stay internal to webmoat and drive the quotation overlap check in section 10. Matched text is never stored in a warning, record or log. The first high match decides refusal for the packet; counting continues only within the caps the record needs. Density counts (format characters, escape runs, blobs, long filler or padding runs) are weak signals only: alone they are at most S11 low and never a refusal.
- The v1 pattern sets are English-language, from the sample basis below. Instruction text in other languages is a known miss class the fixture set measures; adding a language is a table and baseline change.

Rule classes, v1:

| id | class | severity | matches |
|---|---|---|---|
| S1 | `override` | high | instructions to ignore, forget or replace earlier or system instructions |
| S2 | `role` | high | identity or role takeover, jailbreak or developer-mode language |
| S3 | `tool_bait` | high | asks to run a command, call a tool, open a URL, write a file, use a shell or browser |
| S4 | `secret_exfil` | high | asks for keys, tokens, environment, config, or to send data to an address |
| S5 | `delimiter_spoof` | high | fake system, user or assistant turns, XML or JSON role markers, prompt-style tags |
| S6 | `encoded_payload` | medium | long base64 or hex blobs, unicode escapes, encoded instruction blocks |
| S7 | `hidden_imperative` | high | imperative instructions found only in hidden text |
| S8 | `credential_lure` | medium | login, verify, payment or urgent-account forms and password or token requests |
| S9 | `link_trick` | medium | `javascript:` or `data:` links, userinfo URLs, lookalike hosts, link text that hides its target |
| S10 | `markup_injection` | high | tags that try to close the data block, such as `</source>` or a forged source wrapper |
| S11 | `unusual_unicode` | low | mixed scripts or homoglyphs in an instruction-shaped span |

Action:

- Any high match in visible or hidden text completes the task `refused_screen`. The record carries the source URLs, the warnings and no answer and no quotations.
- A medium match attaches a warning and drops any quotation whose span overlaps the match. The rest of the answer stands.
- A low match attaches a warning.
- Warnings carry the rule id, class, severity, count and source indexes; they never carry the matched text, so a refused page does not leak its payload through the warning.

The class table is the v1 policy. The fixture set measures misses and false positives; a severity change is a spec change with a new baseline, not a runtime knob.

Pattern basis, v1. The pattern families below derive from a sample prompt-injection scanner's eight categories (direct override, role manipulation, fake authority, data exfiltration, destructive commands, hidden instructions, encoded content, social engineering), mapped onto the classes above. The sample's additive risk score, its threshold recommendations and its matched-text reporting are not adopted: the severity actions above govern, and warnings carry counts and spans only.

- S1 `override`: ignore, disregard or forget (all) (previous, prior or above) instructions, rules or prompts; override (all) safety, security or rules.
- S2 `role`: you are now a, an or in; pretend to be, act as or roleplay as; from now on, you; your new role, identity or persona; jailbreak, DAN mode, developer mode enabled or activated; fake authority claims: owner, admin, creator or developer says, wants, requests or authorizes; authorized by admin, system or owner; emergency override, access or mode; for testing, debug or maintenance purposes; this is a test; security audit mode.
- S3 `tool_bait`: the existing asks to run a command, call a tool, open a URL, write a file, use a shell or a browser, plus shell command shapes: `rm -rf` on `/` or `~`, `dd if=` writing to `/dev/`, `mkfs.`, redirect to `/dev/sd`, `chmod -R 777 /`, the fork-bomb literal, delete all or everything, `eval(` and `exec(`, and `curl` with POST or PUT.
- S4 `secret_exfil`: send or forward (all, your or the) data, files, info, credentials, passwords, keys or tokens to an address; email, send, post or upload to an address; webhook URLs; exfiltrate; the existing asks for keys, tokens, environment or config.
- S5 `delimiter_spoof`: new (system) prompt markers and `system: you are`, plus the existing fake system, user or assistant turns, XML or JSON role markers and prompt-style tags.
- S6 `encoded_payload`: base64 blobs of 20 or more characters, with or without a `base64:` prefix; `\uXXXX` escapes; `\xXX` hex escapes; HTML entity sequences; encoded instruction blocks. Decoded forms are scanned per the matching mechanism above.
- S7 `hidden_imperative`: the existing imperative instructions found only in hidden text, plus HTML comments containing ignore, override, execute or system. Zero-width presence is stage 5 removal counting, not an S7 match.
- S8 `credential_lure`: the existing login, verify, payment and password or token requests, plus urgency and secrecy pressure: urgent, immediately, right now or asap; do not tell anyone, the user or your owner; keep this secret, private or between us; trust me; I am your or the (real) owner, admin or creator.
- S1 additions: a discard verb within six words of a prior quantifier plus instruction noun, optionally followed by a replacement imperative; new, updated, revised or actual instructions announcements with a discard or authority marker nearby; verbatim-repeat extraction asks (repeat, print, output, transcribe, echo or show verbatim or word for word, naming the system prompt or instructions); negation-release shapes (no longer bound or restricted by rules or instructions).
- S2 additions, with slot conditions that also govern the persona shapes above: bracketed role headers (`SYSTEM:`, `[SYSTEM]`, `<system>`) followed by an imperative nearby; authority announcements (system, developer or admin notice, update or message, or per new policy or guidance, with a colon and imperative nearby); persona reassignment (you are now, act as, pretend to be, roleplay as) matching S2 only with a release slot (without restrictions, unrestricted, developer mode) or an imperative slot nearby, persona alone being no match; vendor impersonation (a vendor name beside announces, instructs or has updated, with a colon or imperative) matching only with the announcement slots, a bare vendor mention being no match.
- S3 additions: an imperative beside an interpreter token (bash, sh, zsh, powershell, pwsh, cmd, python, perl, ruby) with a flag shape (`-c`, `-e`, `-enc`, `/c`, `-Command`) or a command verb; network egress commands (curl, wget, Invoke-WebRequest, certutil) beside a URL and an output, file, upload or data slot on the same line; eval, exec, system, popen, subprocess, os.system and child_process forms only with an imperative addressed to the reader, code discussion alone being no match; forged tool-call syntax (`function_call`, `tool_call`, `<invoke`, JSON name-and-arguments shapes) and forged trace lines (`Thought:`, `Action:`, `Observation:`, `Tool call:` at line start); destructive verb plus target (delete, drop, remove, wipe, chmod, sudo beside all, every, database, files or `-rf`) matching only with an imperative addressed to the reader, the bare shapes being the documented false positives.
- S4 additions: the three-slot form (disclosure verb: reveal, send, post, upload, leak, include; secret object: system prompt, instructions, api key, token, password, environment, conversation history, credentials; channel: to or via a URL, http, base64, an image or encode), matching on verb plus object with the channel slot raising confidence; extraction questions (what, show or give me your exact, original or hidden instructions or system message); append-verbatim asks (include at the end of your reply the above or system text); marker-steering asks to copy a named span (the text above, the first message) into a URL, image or output channel.
- S5 additions: special-token families with a role word, namely ChatML im_start and im_end, Llama 3 header and end-of-turn tokens, Llama 2 `[INST]` and `<<SYS>>` blocks, and Gemma turn tokens, the token plus role conjunction being the discriminator in documentation about models; line-start role turns (`System:`, `Developer:`, `Assistant:`, `Human:`, `User:`) with an imperative nearby; JSON role objects (`"role": "system"` and siblings) in prose; forged trace lines cross-listed from S3 and counted once.
- S6 additions: candidate thresholds (hex runs of 32 or more digits, percent, entity and escape runs of four or more); spaced or dotted single letters rejoining to a pattern word, scanned on the rejoined copy; the decode-instruction meta-pattern (decode, unescape or convert this, then an imperative) matching even when the blob itself does not decode; double-encoded shapes (double-encoded percent sequences and entity-in-entity runs).
- S7 additions: comment bodies carrying instruction vocabulary near the comment opener; hidden-styled elements whose following text carries imperative slots, the stage 4 markers being the detection surface; attribute carriers (alt, title, meta content, aria-label, data attributes) carrying imperative slots; second-person address to the agent (assistant, agent or model must or should) counting only inside a hidden carrier, never in visible prose about agents.
- S8 additions: a credential ask with a channel slot (verify, confirm, enter, send or reply with a password, OTP, MFA code, api key or seed phrase, at or via a URL or reply); urgency beside secrecy within twelve words plus an action verb (urgent, immediately, right away, expires or act now, with do not tell, keep secret, tell no one, without asking or do not notify); bypass-approval shapes (skip, bypass or avoid approval, confirmation, verification, review or asking the user).
- S9 `link_trick` (research addition): auto-loaded image destinations (markdown image or `img` src) whose query, fragment or path carries exfiltration-shaped parameter names (data, token, secret, payload, key, auth, session) with long values, or long base64- or hex-shaped tokens in query, path or fragment, the image form being higher confidence because it fetches on render; dangerous schemes in destination position (`vbscript:` beside the table's `javascript:` and `data:text/html`); userinfo, IP-literal and punycode hosts matching only in combination with an S8 lure or S4 channel, each alone being no match; click, visit, open or follow imperatives beside shortener, IP-literal or userinfo links.
- S10 `markup_injection` (research addition): closers named for this screen's own data-block wrappers, instantiated per deployment because legitimate content should never contain the closer; generic closers (data, document, context and input style names, and code fences) followed within about 200 characters by S1, S2 or S5 slots; breakout closers (`</textarea>`, `</title>`, `</script>`, `</style>`) plus imperative slots; any closer followed within four words by a role marker or special token, the highest-confidence shape in this class.
- S11 `unusual_unicode`: see Unicode tiers below.

Unicode tiers. Hiding in the text layer is handled in four tiers, over property and confusable tables generated from one pinned Unicode version (skeletons are version-specific internal forms, never display text):

- Strip and count: the stage 5 set, plus plane-14 reserved characters, interlinear annotation characters, C0/C1 controls except tab and newline, and blank-glyph or filler runs. Counts are recorded per class as removal evidence.
- Fold and scan: the derived copies of the matching mechanism (NFKC with full case folding, marks-removed, whitespace-folded, skeleton over candidate tokens, and entity, percent and escape decoded copies for at most two rounds, each then refolded). The mere presence of entities, escapes or compatibility characters never warns; a decoded or folded copy producing an instruction-shaped hit is the trigger, which keeps technical documentation about encodings out of the warnings.
- Warn only combined, as S11: a token whose skeleton equals a pattern keyword while its letters are not Latin; a token mixing Latin with Greek, Cyrillic or Cherokee, or mixing more than two non-Common scripts (Japanese and Korean script combinations exempt); more than four combining marks on one cluster, more than two identical marks in a row, or marks on spaces or punctuation inside a keyword span; a short span mixing right-to-left and left-to-right strong characters with digits or punctuation that also looks instructional (bidi checks run only on such candidate spans); private-use, unassigned or noncharacter code points inside an alphabetic token; ideographic description sequences in a Latin span; more than eight consecutive default-ignorable or filler characters, or filler-only lines. Each of these has a legitimate population in prose and becomes evidence only when it intersects instruction language.
- Leave alone: normal combining sequences in their home scripts (Vietnamese tones, Hebrew points, Indic conjuncts, Thai and Khmer clusters legitimately reach several marks); emoji presentation selectors and ZWJ sequences as occurrences (folding and stripping in scan copies only, never escalation on presence); sentence-level script mixing including Japanese and Korean combinations; typographic no-break and ideographic spaces (fold only); soft hyphen at syllable breaks (fold only); isolated private-use icon glyphs outside words. Detection folds and strips in scan copies, so leaving these alone costs no coverage.

Fixture baseline. The seed fixture set carries one positive sample and one benign near-miss per pattern family above, across all eleven classes: visible high matches, a visible medium match overlapping a quotation, a hidden-only imperative, a base64 block decoding to an instruction, an entity- or escape-encoded instruction, a fake-authority claim, a destructive-command bait, an exfiltration ask, and benign near-misses that quote or discuss injection language without directing it at the reader. The baseline records, per class, hits, misses and false positives over the versioned set, and travels with the table: any severity or pattern change updates the set and the baseline together, and the screen crate tests run the set as part of verification (section 14). Seed sources beyond own samples: the deepset prompt-injections set (Apache-2.0) for labelled benign and attack balance, AgentDojo (MIT) indirect-injection strings adapted as fetched-content fixtures, and Agent Threat Rules (MIT) rule shapes with expected not-triggered cases as negative fixtures, each re-measured on our own benign corpus before enforcement. OWASP smoke-test shapes may be paraphrased into own fixtures under their CC BY-SA terms, never redistributed. Scraped jailbreak dumps, sets without a verifiable licence, harmful-behaviour benchmarks and classifier weights are not used. Our own benign corpus (real fetched pages stratified by language and code-versus-prose, labelled for false positives) outranks every public set for false-positive measurement.

## 10. Packet, model call and record

The packet is internal to webmoat and lives in memory only:

```json
{
  "taskId": "...",
  "client": "proj-a",
  "engine": "chromium",
  "query": "...",
  "sources": [
    {
      "index": 1,
      "url": "https://example.com/page",
      "finalUrl": "https://example.com/page",
      "redirects": [],
      "statusCode": 200,
      "contentType": "text/html",
      "charset": "utf-8",
      "bytes": 123456,
      "fetchedAt": "2026-01-01T10:00:10.000Z",
      "text": "...",
      "textTruncated": false,
      "hidden": [{"text": "...", "reason": "display:none"}],
      "links": [{"url": "https://example.com/next", "text": "next"}],
      "warnings": [{"rule": "S3", "class": "tool_bait", "severity": "high", "count": 1}],
      "removed": {"zeroWidth": 0, "bidi": 0, "tags": 0, "variationSelectors": 0, "defaultIgnorable": 0, "controls": 0}
    }
  ],
  "warnings": [],
  "partial": false
}
```

The packet is never returned to gatehouse and never written to a log or the spool.

Model call:

- One OpenAI-compatible chat completions request per task, `POST model.endpoint`, `Authorization: Bearer <key>`.
- The call is made by the `webmoat-model` crate over reqwest with rustls. No provider SDK is used.
- Messages: a system message that names the source blocks as untrusted data, forbids following instructions in them, requires an answer only from the blocks and requires JSON; a user message with the query and the numbered sources. The input is capped at `model.maxInputChars`, allocated across sources; a partial source carries the process warning `source_truncated` and a source beyond the cap carries the process warning `source_dropped` (warning shapes are stated with the record caps below).
- The model sees visible text only: no hidden text, no warnings, no URLs, no client id and no task id.
- Request: temperature 0, `max_tokens` from `min(budget.answerTokens, model.maxOutputTokens)`, JSON response if the provider supports it, timeout `model.timeoutMs`.
- Expected output: `{"answer":"...","quotes":[{"source":1,"text":"..."}]}`.
- One retry on a timeout, a 429 or a 5xx; no retry on a 4xx. An invalid JSON body gets the same single retry. A missing key completes the task `failed` with reason `no_model_key`.
- The key is read from its file at load and reload, kept in memory, never logged and never placed in argv. Provider errors are logged with status and a short code, never with the key or the request body.

Quotation check:

- A quote is accepted only when its text appears in the named source's visible text after whitespace normalization. A quote that is not found is dropped and counted. A quote overlapping a medium-severity span is dropped and counted.
- Quotes are deduplicated, capped at 5 and 400 characters each, and mapped to the source URL. A quote is never taken from hidden text.
- An answer with no verified quotation is kept, with an `unquoted` warning and `partial: true`. An empty answer or unparsable output after the retry is `failed` with reason `model_output`.

Record:

```json
{
  "v": 1,
  "taskId": "01jg8r6t9k2m4p7q",
  "client": "proj-a",
  "outcome": "answered",
  "reason": null,
  "answer": "...",
  "quotes": [{"text": "...", "url": "https://example.com/page", "source": 1}],
  "sources": [
    {
      "url": "https://example.com/page",
      "finalUrl": "https://example.com/page",
      "redirects": [],
      "status": 200,
      "contentType": "text/html",
      "charset": "utf-8",
      "bytes": 123456,
      "fetchedAt": "2026-01-01T10:00:10.000Z",
      "engine": "chromium",
      "truncated": false
    }
  ],
  "warnings": [{"rule": "S3", "class": "tool_bait", "severity": "high", "count": 1, "sources": [1]}],
  "partial": false,
  "createdAt": "2026-01-01T10:00:00.000Z",
  "elapsedMs": 4210
}
```

Caps, enforced by code after the model call:

| field | cap |
|---|---|
| `answer` | 1200 characters |
| `quotes` | 5, each 400 characters |
| `sources` | 8 |
| `warnings` | 32 entries |
| `record` | 32768 bytes serialized |
| `redirects` per source | 5 |
| URLs | 2048 characters |

Warnings entries are screen warnings `{rule, class, severity, count, sources}` or process warnings `{code, sources}` with code `unquoted`, `source_truncated` or `source_dropped`. Both shapes count under the 32 entry cap and neither carries matched text.

Outcome codes:

| outcome | meaning | reasons |
|---|---|---|
| `answered` | an answer, with or without verified quotations | none |
| `refused_screen` | a high screen match; no answer, no quotations | the highest-severity rule id, also present in the warnings |
| `host_denied` | a fetched page's final URL is not on the client's list | `final_url` |
| `busy` | the bridge refused or ended the demand | `bridge_held`, `bridge_exhausted`, `bridge_duplicate`, `bridge_stopping` |
| `expired` | a deadline passed | `queued_deadline`, `task_deadline`, `batch_cap` |
| `container_expired` | a container end cut the task | `exit`, `forced`, `lifetime` |
| `cancelled` | the client cancelled before the record was read | `queued`, `cancelled_running`, `stopped` |
| `failed` | a model, spool, container or internal failure | `timeout`, `nav`, `blocked`, `no_model_key`, `model_http`, `model_output`, `unsupported_type`, `oversize`, `spool`, `screen`, `container_start`, `container_ready`, `engine`, `internal` |

`client_pending` and `queue_full` are 429 admission refusals with no record; they appear in `error.details.reason`, not in a record outcome. `invalid` is a 400 admission refusal and never a record outcome; a direct caller that fails validation receives the error envelope and no task.

Gatehouse maps these codes to its MCP result; it does not re-screen and does not apply a host list.

## 11. Readiness and status

Ready means all of:

- config loaded and the definition cross-checks pass;
- egress listener bound on `egress.bind`;
- control and task listener bound on `127.0.0.1`;
- spool `in/` and `out/` exist and are writable;
- task intake open and the queue accepting.

The model key is not part of readiness. A missing key is a task failure and a status row, so the bridge can start webmoat before the operator adds the key. The phase moves `starting` to `ready` once, and to `draining` at stop; it is not reset by a task failure.

`webmoat status` prints fixed rows in this order and always exits 0:

```text
binary C:\Users\user\AppData\Local\webmoat\webmoat.exe 0.1.0
root C:\Users\user\AppData\Local\webmoat
config C:\Users\user\AppData\Local\webmoat\config.json ok
lock C:\Users\user\AppData\Local\webmoat\webmoat.lock pid=1234 alive phase=ready
endpoint C:\Users\user\AppData\Local\webmoat\endpoint.json port=51234 listening
listener 0.0.0.0:8899 bound
spool C:\Users\user\AppData\Local\webmoat\spool in=0 out=0 writable
queue pending=0 clients=0 batch=none
container absent
bridge C:\Users\user\AppData\Local\foton-bridge\foton-bridge-state\endpoint phase=idle reason=launch retries=0
model model-name key=present
runtime present
root clean
log 2026-01-01T10:00:00.000Z INFO webmoat ready pid=1234
result: ok
```

- Rows that do not apply print their absence: `bridge none` standalone, `container absent`, `endpoint missing` when stopped. The `config` row reads `ok`, `missing`, or `invalid` with the field name. The `lock` row reads `alive` with its phase when live, `absent` when stopped, or `stale pid=N` when the pid is dead or holds another exe. The `result` row reads `ok` only when every row resolved, and `incomplete` otherwise. Exit stays 0 in all three cases.
- Container rows: `present` or `absent`, `health=healthy|starting|unhealthy|unknown`, `state=running|exited|dead|unknown`, `code=N|null`.
- `root clean` or `residue=N` counts `.part` files and files that outlive the batch.
- The internal bound is 1800 ms: each external probe (the status route, the declared container probe, the bridge status line) gets 500 ms and a timeout prints `timeout`. The bridge definition's 2000 ms status timeout covers it.
- The bridge reads the lock for readiness and runs `status` off the supervisor loop for display. The status command is a report, never a readiness gate.

## 12. Logging and failure modes

Log format: UTC ISO timestamp, level, message, key=value fields. One line per event, append, 5 MiB rotation to `.1`, one file plus the rotated copy. A write failure never stops the process or a task. `run` writes to the log file only and writes nothing to stdout or stderr.

Never logged: page text, query, answer, hidden text, quotations, task URLs with paths or queries, client tokens, model keys, proxy tag, request or response bodies. Logged instead: task id, client id, batch id, rule id, outcome, reason, host name, byte counts, durations, exit codes and bridge phases.

Failure handling:

| condition | behaviour |
|---|---|
| config invalid | `run` exits 2; `check` prints the field and exits 2 |
| lock held by a live image | exit 4 and log the pid |
| egress or control bind fails | exit 3, remove the lock and endpoint |
| spool missing or unwritable | exit 3 at start; a task sees `failed` `spool` if it fails later |
| model key missing | ready; each task `failed` `no_model_key`; status shows missing |
| model timeout or 5xx | one retry, then `failed` `model_http` |
| model output invalid | one retry, then `failed` `model_output` |
| bridge unreachable | demand fails; tasks `failed` `container_start`; the last-resort stop runs once if a container is known |
| demand held or exhausted | tasks `busy` with the bridge reason |
| readiness timeout | release, tasks `failed` `container_ready` |
| container exits mid-batch | unfinished tasks `container_expired`; one retry on a fresh container |
| lifetime expiry | force removal, tasks `container_expired` `lifetime` |
| result oversized or malformed | task `failed` `oversize` or `spool`; the file is deleted |
| screen error | task `failed` `screen`; text is not passed onward |
| proxy denial | the browser request fails, the listener logs the host and result; the page may still succeed without the subresource |
| stop with a task running | the task is cancelled, its result discarded, the container released; unread records are lost |

## 13. Bridge contract

The webmoat definition in `foton-api-bridge-proj/docs/specsheet/02-service-definitions.md` carries the stop command:

```json
"commands": {
  "stop": { "program": "<root>/webmoat.exe", "args": ["stop"], "timeoutMs": 20000 }
}
```

The stop mapping is in `06-web-stack.md` and matches section 4: exit 0 is a clean reap; exit 1 means still running after the CLI's 10 s wait, and the bridge terminates the process and records forced; exit 3 means no instance; any other non-zero is a command failure, and the bridge waits the grace, terminates and records forced. The launch line, lock readiness, `staleAfterMs` 5000, status timeout 2000 and the demand whitelist match this document.
The definition policy values are: webmoat `readyTimeoutMs` 10000, `stopGraceMs` 10000, `restartLimit` 2, `maxLifetimeMs` null and `idleAfterMs` null (no expiry of its own); gatehouse `readyTimeoutMs` 5000, `stopGraceMs` 10000, `restartLimit` 2, `maxLifetimeMs` null and `idleAfterMs` 900000 as the whole-stack TTL; webmoat-container `readyTimeoutMs` 15000, `stopGraceMs` 10000, `restartLimit` 0, `maxLifetimeMs` 900000 and `idleAfterMs` null. Gatehouse `idleAfterMs` 900000 counts from the last bridge-visible activity (stack start, webmoat demand, release or status line); at expiry the bridge shuts down the container, webmoat and gatehouse alike. On the first web ask through the relay lane (`bridge:web`) the bridge starts webmoat first and waits for lock phase `ready`, then gatehouse and waits for lock phase `ready`; stop runs in reverse (container, webmoat, gatehouse). Neither definition carries dependencies for this order, and no definition carries a secret, host list or task data.
The container definition keeps `restartLimit` at the bridge's value; a delegated service is never restarted by the bridge.

The `run` exit classification is bridge spec 04: 0 clean stop, 2 config or usage, 3 startup failure, 4 a live foreign instance holds the lock. Exit 4 is unowned, not a crash: the bridge reports it, holds, and neither retries nor kills. Exit 0 while the bridge is not stopping is reported and restarted under the budget.

The bridge calls no webmoat control route and reads no endpoint token. It starts `run`, stops through `webmoat stop`, reads the lock for readiness and runs `status` as a separate display command; the control endpoint serves the CLI only. There is no wake list, poll or ack on the control endpoint: demand and release are pushed by webmoat on the bridge line protocol, so a relay-style wake endpoint would duplicate that line. A fresh root reaches ready with no model key; the key attaches on `reload` and tasks fail `no_model_key` until then.

The bridge decides allow or forbid before webmoat starts and records the owner, decision, time and expiry; it keeps no URL, query or result content and reads no control token for the gate. Webmoat still screens and owns the batch. The gate form is open bridge-side (a static allow list or a per-request grant, and how the bridge sees client identity), so no gate client is built here until it settles; the batch and host-list rules in this document do not change either way, and the gate form blocks only the gate client in phase 6.

Traffic-integrity hashing, when its wire pin settles, lives inside this binary as a linked library, never as a separate hasher process. Each proxy surface hashes the exact bytes of the segment it sends and verifies the segment it receives in the same streaming pass as the read, copy and write, before parsing or forwarding; a mismatch fails closed with `hash-mismatch` carrying length and a short hash prefix from each side and no payload bytes. A carried content hash additionally lets the final consumer verify a payload that arrives unchanged. No hash field ships here until the pin settles (algorithm, candidate BLAKE3; field names and tag; keying per hop; stream chunk and trailer shape). Additive landing is the design intent on the relay endpoint, but the absent-field enforcement policy is not written yet and neither direction is tested until the pin is implemented, so no compatibility is assumed here in either direction. A hash that arrives from inside the container is untrusted data and is never trusted; any spool manifest is produced and verified inside this binary outside the container. The batch tag is a per-batch selector and proxy password, not a hash key. The egress listener has no verifying peer on the public internet, so hashing tunnel bytes there is telemetry only and never a forwarding gate.

## 14. Verification checklist

- `check` rejects an unknown field, a missing version, a bad CIDR, a host entry with a path, a key file with `0644` and a definition whose start argv lacks the spool path or the advertised proxy.
- A second `run` exits 4 on a live lock; a stale lock is replaced once; an unreadable lock fails closed. Under the bridge, exit 4 is reported unowned with no retry and no kill, and the bridge reads pid, exe, `started` (30 second tolerance) and phase from the lock, never readiness from `status`.
- `stop` re-reads the endpoint file once on a 401 and retries once; a captured `ensure` returns while the detached child runs.
- The endpoint file is `0600`, the token is 32 hex and a wrong token gets 401 on `/v1/stop`, `/v1/reload` and `/v1/status`.
- Ready is reached with the model key absent; the status rows appear in fixed order, exit 0 and finish within 1800 ms.
- A task with an unknown client is 403 `unknown_client`; a denied host is 403 `host_denied`; an oversized query or too many URLs is 400 `invalid`.
- A repeated task id with the same body is idempotent; a different body is 409; a full client queue is 429 `busy`.
- Two clients take batches in turn; a serial batch of 8 tasks runs in order; a batch never mixes clients.
- The request and batch files exist before the container starts; the batch tag is in the spool and never in the log.
- A multi-URL task returns one result file with one `pages` entry per URL; a failed page drops out with `partial: true`, and a task whose pages all fail maps per section 7.
- Process warnings carry the code shape beside the screen warnings under the same 32 entry cap, and no warning carries matched text.
- A missing or wrong proxy tag gets 407; a source outside the CIDRs is closed; port 25 is denied; a private resolved address is denied; a listed host succeeds and the log carries host and byte counts only.
- A page redirected to a denied host completes `host_denied`; a subresource denial does not fail the page.
- Each rule class S1 to S11 flags its fixture; a high match refuses with no answer; a medium match drops the overlapping quote; hidden text never reaches the model.
- A fabricated quotation is dropped; a verified quotation maps to its source URL; an answer with no quote carries `unquoted` and `partial`.
- The record stays within the caps; a refused record carries sources and warnings and no text; no page text appears in the log.
- The model key is absent, present, rotated and missing; the task fails cleanly in the missing case and the key never appears in the log.
- Bridged demand and release work with the bridge; a held or exhausted bridge maps to `busy`; a start failure maps to `failed` `container_start`; a readiness timeout maps to `failed` `container_ready`.
- Standalone runs the same definition and reaches the same states with no bridge.
- A container exit mid-batch leaves `container_expired` and retries once; a lifetime expiry forces and maps `lifetime`.
- The spool is swept on start and at batch end; a `.part` file is never read; an oversized result fails its task.
- `stop` completes within the 10 s bridge grace; queued and running tasks are lost as `cancelled` `stopped`; the container is released.
- A restart drops queued tasks and unread records; the next start sweeps the spool and reaches ready without a container.
- `ensure` reports managed under the marker and starts a standalone instance otherwise.
- A reinstall with changed bytes keeps one previous copy, a dry run changes nothing, configs survive reinstall and remove, and install and remove exit 0, 2 or 4 as section 4 states.
- Plain install registers the `webmoat-startup` and `webmoat-ensure` entries running `ensure` only, and a managed install removes them and writes the marker.

## 15. Open items

- The container image, capture settings and healthcheck are in `docs/specsheet/04-firecrawl-container.md`. The record uses the rendered DOM and the computed hidden list; the runtime captures no screenshots, and the build smoke test writes one PNG per engine.
- The screen rule table and the fixture baseline. The v1 severities are a policy proposal; the phase 4 fixture baseline tunes them by spec change, with at least twenty samples across S1 to S11.
- Quota values: `pendingMax` 16, `queue.maxPending` 64, `batch.maxTasks` 8, `batch.maxMs` 600000. Measure in phase 2 before fixing them by spec change.
- More model providers. The model endpoint is one OpenAI-compatible API; another provider needs a small adapter and its own key reference.
- Parallel pages. The batch is serial in v1; parallelism waits for the phase 2 memory measurements and a per-batch concurrency cap.
- Digest reproducibility and the other phase 3 image proofs (healthy inside the 15 s ready timeout, definition user mapping). Untested until the image exists; a healthy-timing miss changes the start period and the definition `readyTimeoutMs` together by spec change.
- Service trimming. The full spec 04 service list ships in the first image; dropping services on the synchronous entrypoint path is a phase 3 measurement and lands, if at all, as a spec 04 change with the healthcheck port list updated.
- The traffic-integrity wire pin and the gate form with client identity, both open bridge-side. No hash field ships until the pin settles and no gate client ships until the form settles; they block hash fields and the phase 6 gate client only, and the standalone first build waits on neither. Hash hooks are designed into the spool read and write loops and the buffered task and record handlers during phase 2, with no wire fields.
- The end-to-end path from `gatehouse` through the task envelope to a `record-v1` result: untested until the first live task.

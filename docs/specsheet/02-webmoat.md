# 02-webmoat.md - webmoat specification

Status: design specification. Phase 1 startup commands and lock and endpoint handling are built (root folder, lock file, control endpoint, strict config, status, stop, ensure and installer) and Phase 2 is built (receiving task submissions, queue and batches, spool, standalone container lifecycle, egress protocol with the operator blocklist, screen per spec 06, model call and record); the Phase 3 container image is built per spec 04 under Docker and the Phase 5 end-to-end smoke gate passes under Docker; the bridged line client is built fake-first and the real-bridge proof passed. This document is the normative home for webmoat's behaviour.
`01-system-plan.md` remains the authority for the zones and for who runs the egress listener, and `AGENT-NOTES-WEBCONTAINER.md` for the service-level decisions.
The bridge interface is `foton-api-bridge-proj/docs/specsheet/02-service-definitions.md` for the definitions, `04-readiness-and-lifecycle.md` for identity and exit classification, and `06-web-stack.md` for the lifecycle. Bridge spec 11 carries the `bodyHash` pin and carrier that section 13 ships on loopback. Bridge spec 10 is the relay control line only and adds no webmoat route: the bridge calls no webmoat `/v1` route and reads no webmoat control token.

## 1. Place in the group of programs

webmoat is one Rust binary in the trusted zone, outside the Firecrawl container. It holds the model keys and the container's only configured route out. It admits no agent, holds no MCP endpoint, holds no per-client bearer token and runs no browser.

| webmoat owns | webmoat does not own |
|---|---|
| config, client host lists, quotas | MCP entry, client tokens, client authentication |
| per-process control token | browser authentication |
| receiving task submissions and queue | container start, stop and probe in bridged mode |
| spool and end marker | task metadata persistence |
| egress listener | unread result storage in gatehouse |
| screen and warnings | image build |
| model calls and the answer record | page capture policy |
| batch lifecycle in standalone | the bridge's process and container records |

Two install modes, never both at once:

- Bridged. The bridge launches `webmoat run --config <root>/config.json --bridge-endpoint <state>/endpoint` as a supervised idle child. webmoat demands `webmoat-container` when a batch starts and releases it at the end. It runs no Docker command except the last-resort stop of the Firecrawl container when the bridge is unreachable, and it releases before the next demand.
- Standalone. The bridge argument is absent. webmoat reads the same container definition the bridge reads and runs its declared start, probe, state, remove and stop commands itself. The OS service manager or the five-minute `ensure` command starts the process. No bridge is present.

Bridged and standalone are install choices. The installer writes the bridge definition or omits it; webmoat does not switch at runtime.

## 2. Process, root and files

Binary: `webmoat`, one executable, subcommands in section 4.

Root resolution: `WEBMOAT_HOME`, else `%LOCALAPPDATA%\webmoat` on Windows and `~/.local/share/webmoat` on Linux. If the platform home variable is unset or empty, the code falls back to `%USERPROFILE%\AppData\Local\webmoat` and then a relative `webmoat` folder on Windows, or a relative `.local/share/webmoat` path on other platforms. The installer sets the Windows variable only when it is unset, and warns when it names another root; on Linux the installer never sets it. An explicit `--config <path>` makes its parent directory the root folder for that invocation. Install creates the root folder; `run`, `status` and `ensure` never create it. A missing config fails `run` with exit 2 before the lock is attempted. Each user has a separate root folder. On Windows the inherited `%LOCALAPPDATA%` ACL is the boundary; a root folder outside it is warned by `check`. On Unix the installer creates the root folder with mode `0700`, and token and key files are `0600`.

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
| `logs/webmoat-stdout.log`, `logs/webmoat-stderr.log` | `ensure` child output, truncated by deletion at the next `ensure` start when over 1 MiB; no rotated copy is kept |
| `blocklist.json` | blocklist index owned by the blocklist CLI subcommands: enabled feeds, custom feed addresses, last fetch time and short content hash prefixes |
| `blocklists/` | fetched feed texts named by the index; an absent or empty index means no blocking |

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
- Written `0600` after the bind, replaced atomically on every start, removed on clean exit. Stop, reload and cancel verify the endpoint pid against a live lock pid before sending; the plain `status` snapshot fetch is gated on the endpoint file being present and has no pid-liveness check. Stop, reload, cancel and the plain `status` snapshot fetch re-read the endpoint file once on a 401 and retry once.
- The bridge never reads the token; it may read the file pid and presence only, to tell a missing endpoint from a dead pid. The CLI reads it for control routes, re-reads the file once on a 401 and retries the request once, because a restart writes a new token.
- The JSON status snapshot is the machine read for the CLI. The plain `status` command composes its rows from files and, when an endpoint file is present, one snapshot fetch for display; the bridge runs it off the supervisor loop and never gates readiness on it.

## 3. Configuration

`config.json` is strict JSON: unknown fields, an unknown version and a missing required field fail validation with exit 2 for `run` and a named error for `check`. Paths are relative to the root folder unless absolute.

```json
{
  "v": 1,
  "spool": { "path": "spool", "perFileBytes": 16777216 },
  "egress": {
    "bind": "127.0.0.1:8899",
    "advertise": "http://host.docker.internal:8899",
    "allowedSources": ["127.0.0.1/32"],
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
  "container": { "definition": "bridge/webmoat-container.json", "memoryMiB": 4096 },
  "screen": { "profile": "standard" },
  "logging": { "file": "webmoat.log", "maxBytes": 5242880 }
}
```

| block | rules |
|---|---|
| `spool` | `path` is the host parent of `in/` and `out/`; `perFileBytes` 1 to 64 MiB (1048576 to 67108864 bytes, and at least `task.maxBodyBytes` plus 4096 for the result JSON body) |
| `egress.bind` | `host:port`; IPv4 or IPv6 literal or a name that resolves locally |
| `egress.advertise` | `http://` prefix with no path, credentials or query; the container uses it as the proxy address; validation does not require or parse a port |
| `egress.allowedSources` | 1 to 8 CIDRs; a source outside all of them is closed |
| `egress.maxTunnels` | concurrent tunnels, template 64 |
| `egress.connectTimeoutMs` | connect timeout, template 10000 |
| `egress.idleTimeoutMs` | idle timeout, template 60000 |
| `task.maxQueryChars` | 1 to 10000, template 2000 |
| `task.minDeadlineMs` and `task.maxDeadlineMs` | 1 to 86400000 each, min at most max; defaults 5000 and 300000 |
| `task.minBodyBytes` and `task.maxBodyBytes` | at most the default at most the max, the max at most 16 MiB; defaults 1048576 and 8388608 |
| `queue.maxPending` | 1 to 256, default 64 |
| `clients` | key `^[a-z0-9][a-z0-9_-]{0,63}$`; 1 to 64 host entries; `pendingMax` 1 to 64, default 16 |
| host entry | lowercase punycode, no scheme, path, port or userinfo; exact, or `*.suffix` for subdomains only; the bare entry after the optional `*.` must contain a dot, so single-label names such as `localhost` and `*.tld` are rejected |
| `batch.maxTasks` | 1 to 32, default 8 |
| `batch.maxMs` | 60000 to 600000, default 600000, and at most the container's `maxLifetimeMs` minus 60000 |
| `task.defaultDeadlineMs` | 1 to 86400000, within the min and max; default 60000 |
| `task.maxUrls` | 1 to 10, default 5 |
| `model.endpoint` | absolute `https` URL |
| `model.key` | secret reference; see below |
| `model.maxInputChars` | 4096 to 65536; only the visible text is counted |
| `model.maxOutputTokens` | provider output cap; the call uses the smaller of it and `budget.answerTokens` |
| `container.definition` | path to the definition this root folder owns |
| `container.memoryMiB` | required with no default; the container memory limit in MiB, 512 to 16384. The installer template ships a starting value to edit; the code never supplies one. The installer writes it into the definition start argv as the `--memory` limit on every install, so a changed value applies on reinstall and restart, never on reload |
| `screen.profile` | optional; `cheap`, `standard` or `max`; default `standard` when the `screen` block is absent. The operator-selected screen defence tier (spec 06, defence tiers), applied at startup and on restart, never on reload and never from a task or a client. An unknown value fails validation naming `screen.profile` |
| `logging.maxBytes` | 1 to 32 MiB |

Secret values use exactly one reference, never a nested one:

```json
{ "file": "keys/model.key" }
{ "env": "WEBMOAT_MODEL_KEY" }
```

A file reference resolves against the config directory, rejects `..` and absolute escapes, caps at 1 MiB and is trimmed of one trailing newline. The whole config document is capped at 8 MiB. Errors name the key, the path and the limit and never print the value. On Unix a key file with group or world permission bits fails validation; the error names the file mode. On Windows the root folder ACL is the boundary.

Cross-checks at load:

- The container definition exists, has id `webmoat-container`, kind `delegated`, the commands `start`, `remove`, `stop` and `repair`, a top-level `probe` and `state`, and a `policy.maxLifetimeMs` of 900000.
- The definition's `start` argv contains the resolved `spool.path` as two volume sources, `<spool.path>/in` read-only and `<spool.path>/out` writable, the `egress.advertise` host and port, and the `container.memoryMiB` value as the `--memory` limit, and a dns setting with no usable server (`--dns 127.0.0.1`), the container network name on `--network`, and `--add-host host.docker.internal:host-gateway`. A missing path, limit, dns setting, network name or add-host fails with the field name, not a parse error. The cross-check is substring checks on the space-joined start argv; the read-only attribute of the `in` mount and the writability of the `out` mount are builder conventions and are not separately cross-checked.
- `batch.maxMs + 60000 <= maxLifetimeMs`.
- Every client host entry parses and every client id is unique. A task for a client absent from the map is refused.

Config writes belong to the installer and the operator. webmoat never rewrites `config.json`.

### Reload

`POST /v1/reload` and `webmoat reload` re-read and validate the file. Host lists, per-client `pendingMax`, `queue.maxPending`, `batch` and `task` caps apply at the next batch boundary; the running batch keeps its list and caps. `model` endpoint, name, key and timeouts apply to the next task. A change to `spool`, the whole `egress` block (including `maxTunnels`, `connectTimeoutMs` and `idleTimeoutMs`), `container`, `screen` or `logging` returns HTTP 400 `restart_required` and applies nothing.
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

- Control routes require `Authorization: Bearer <token>`. A missing or wrong token is `401` with the error response body and no detail.
- Task routes are local. `gatehouse` runs as the same user, and the root folder ACL protects files. The socket is open to local processes on the same host, and the random task id is the only correlation. A multi-user host needs a service token, which this design does not provide.
- One request per connection, `Connection: close`. Body cap 32 KiB for task submit and 4 KiB for the other routes; a declared body over the cap answers 413 `oversize` with the error envelope. A request deadline of 5 s; a missed deadline answers 408 `timeout` with the error envelope.
- Handler responses are JSON: `{"ok":true,"data":{...}}` or `{"ok":false,"error":{"code":"...","message":"...","details":{...}}}`. `details` is optional and carries a field name, denied hosts or a retry hint; it never carries task content. Unknown paths and methods return Axum's empty-body 404 or 405, still with `Connection: close` from the transport middleware.
- HTTP status: 200 ok, 202 accepted, 400 invalid, 401 unauthorized, 403 `host_denied` or `unknown_client`, 404 not found, 405 method, 408 timeout, 409 conflict, 413 oversize, 429 busy, 500 internal, 503 unavailable while stopping.
- Anything other than a known method and path is 404 or 405. Method and path are compared as exact strings after the task id.

The status snapshot is `{"v":1,"pid","phase","uptimeMs","queue":{"pending","clients"},"batch":null|{"id","client","state","tasks"},"container":{"present","health","state","code"},"model":{"key":"present"|"missing"},"bridgeEndpoint":null|"<path>","lastError":null|"..."}`. The plain status command composes its rows from files and this snapshot.

CLI:

```text
webmoat run --config <path> [--bridge-endpoint <path>]
webmoat status [--config <path>]
webmoat stop [--config <path>]
webmoat ensure [--config <path>]
webmoat reload [--config <path>]
webmoat cancel <task-id> [--config <path>]
webmoat check [--config <path>]
webmoat blocklist providers [--config <path>]
webmoat blocklist enable <name>... [--config <path>]
webmoat blocklist disable <name>... [--config <path>]
webmoat blocklist update [--config <path>]
webmoat blocklist status [--config <path>]
webmoat install [--config <path>] [--no-autostart] [--dry-run]
webmoat remove [--config <path>] [--dry-run]
webmoat version
```

- `status` always exits 0. It reads config, lock, endpoint, log and spool, and makes one status-route fetch when an endpoint file is present, regardless of lock liveness. It is a report and never a readiness gate; the bridge reads the lock for readiness.
- `stop` reads the endpoint file and the lock, verifies that the endpoint pid equals the lock pid and that the lock exe matches the installed exe in the root folder or the currently running copy of this binary (canonicalized, case-insensitive on Windows), then posts `/v1/stop` and waits up to 10 s for the pid to exit. A mismatch or a dead pid is exit 3, sends nothing and kills nothing. Exit 0 stopped, 1 still running, 3 no running instance, 4 a failed request. The CLI re-reads the endpoint file once on a 401 and retries the request once.
- `ensure` prints `managed` and exits 0 when `webmoat-managed.json` exists. A live lock prints `running pid=N` in phase ready or `starting pid=N` otherwise. Otherwise it starts `run` detached with stdin closed, stdout and stderr redirected to `logs/`, creation flags that create no window on Windows and a new process group on Unix, then waits up to 60 s for a live lock, printing `started pid=N`. A failed start exits 1 and names the log. The detached child inherits no caller pipe, so a captured `ensure` or install returns while webmoat runs.
- Plain install registers startup entries that run `ensure` only, never `run` directly. On Windows one task named `webmoat-startup` carries a logon trigger and a five-minute repeat trigger, with the interactive token, least privilege, IgnoreNew, StartWhenAvailable, a ten minute limit and no console window. On Linux a oneshot user unit `webmoat-startup.service` wanted by `default.target` runs `ensure`, and a timer `webmoat-ensure.timer` with `webmoat-ensure.service` runs `ensure` every five minutes. When no systemd user session answers, install writes no unit, warns that there is no autostart, and still installs and starts once.
  Entry names are global per binary, so installing to a second root folder rewrites the entries to point at that root folder. An OS service unit running `run` directly is an operator choice outside the installer; never run both.
- `reload` calls the route; exit 0 applied, 1 refused, 3 no instance.
- `cancel` calls the task route; exit 0 cancelled or pending, 1 already done, 3 no instance, 4 not found.
- `check` validates config, secret references, the definition cross-checks and the spool directories, prints the resolved root folder, config path, spool path, definition path and client count, plus `egress <bind> advertise <advertise>` and `model <name> key=present|missing`, warns on stderr when the root folder is outside `%LOCALAPPDATA%` on Windows, and exits 0 or 2. It starts nothing.
- `blocklist` subcommands manage operator blocklist policy only; no agent route or tool touches them. `providers` prints the premade registry entries (name, feed address, licence, `[format]` and one-line description) a human picks from before enabling anything. `enable` fetches each named feed at once, verifies and parses it, writes the feed text and the index, and prints counts; `disable` removes the named feeds from the index; `update` refetches every enabled feed; `status` prints enabled feeds, entry counts, short hash prefixes, last fetch times and the skipped-rule counts from the last parse.
  A successful write is followed by a best-effort reload of a running instance, printing `reload: applied` on a successful reload, `reload: skipped` when none runs and `FAIL reload` on failure while the write stands. Exit 0 ok, 2 usage or config, 3 a named feed is unknown to `enable` or a refresh failed with no prior feed text kept (reload is then skipped), 4 an index write failure. A failed refresh of an existing feed keeps its prior feed text and index entry when a prior text exists; `prior_kept` is true only in that case and the command exits 0 after reload.
  A fresh enable whose fetch, parse or feed-text write fails exits 3 and does not save an enabled index entry, and a failed refresh with no prior text also exits 3. `disable` of an unknown or not-enabled name is a no-op that prints `disabled <name>` and exits 0.
- `install` and `remove` are installer subcommands on this binary. Install refuses before any change when its own executable beside the installer is missing or unreadable. It stops a live instance before replacing the executable, requiring stop exit 0 or 3 with no live instance left; exit 1 or another nonzero fails the install with exit 2 before replacement. It copies the executable into the root folder only when the bytes differ, keeps the outgoing image as `webmoat.previous.exe` on Windows or `webmoat.previous` on Linux, or as `.previous.N` for N from 2 to 9 when a running image holds the name, and restores the backup on a failed copy.
  It creates the root folder and the fixed subdirectories `spool/in`, `spool/out`, `keys/`, `blocklists/`, `bridge/` and `logs/` (regardless of an existing config's `spool.path`), writes `config.json` only when absent, rewrites both bridge definitions on every install, and validates the config structure and the definition cross-checks only, refusing with the field name on a failure; it does not perform `check`'s spool-layout or secret-resolution checks. It never creates a key file. Plain install registers the ensure startup entries and starts the instance through `ensure`. Install `--no-autostart` removes the startup entries, writes the managed marker, stops a live instance and starts none. `--dry-run` prints the plan and changes nothing, and runs no stop and no start.
  `remove` stops the instance, deletes the startup entries that name this root folder, deletes the executable and its previous copies, and keeps every other file in the root folder. A failed deletion of the executable or a previous copy is reported as `kept` and does not fail the remove, which still exits 0. Install and remove exit 0 on success, 2 when refused or a file operation fails, and 4 when a platform command fails; Linux registration unit-directory and unit-file failures also return 4, while Linux startup-entry removal is best-effort and ignores disable and file failures.
- `version` prints `webmoat 0.1.0` and exits 0. An unknown subcommand, an unknown flag, or a bad argument on any subcommand exits 2 and prints one usage line to stderr.
- `run` exit codes: 0 clean stop, 2 config or usage, 3 startup failure (bind, spool, definition), 4 lock held.

### Stop sequence

`/v1/stop`, SIGTERM and Ctrl+C run one sequence:

1. Close receiving task submissions. New submissions get 503 `internal` with `stopping`.
2. Queued tasks are removed and dropped; gatehouse sees the loss. A running task is marked `cancelled` with reason `stopped`; its result is discarded and no fetch is interrupted.
3. Write the end marker and release the container. In bridged mode this is `release`; in standalone the declared remove then stop on timeout. A container that does not end is forced.
4. Delete the spool files, remove the endpoint file, set phase `draining`, remove the lock, exit 0.

The whole sequence completes within the bridge's 10 s `stopGraceMs`. The container's own exit wait is the bridge's or the standalone state poll; webmoat does not extend the process stop for it.

The bridge's `stopGraceMs` is 10000 and its declared stop command is `webmoat stop` with a 20000 ms timeout. Exit 0 is a clean reap; exit 1 means still running after the CLI budget, and the bridge terminates its job object or cgroup and records forced; exit 3 means no instance, and the bridge does not kill a pid named only by a stale endpoint file.

## 5. Receiving task submissions

The task JSON body gatehouse sends:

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
| `query` | 1 to `task.maxQueryChars` chars, no NUL | `task.maxQueryChars` |
| `urls` | 1 to `maxUrls`, http or https, no userinfo, 2048 chars, no fragment | `maxUrls`; duplicate hosts are allowed |
| `engine` | `chromium` or `firefox` | `chromium` |
| `budget.bodyBytes` | `task.minBodyBytes` to `task.maxBodyBytes` | `task.defaultBodyBytes`; at most `task.maxBodyBytes` |
| `budget.answerTokens` | 128 to 1024 | 512 |
| `deadlineMs` | `task.minDeadlineMs` to `task.maxDeadlineMs` | `task.defaultDeadlineMs` |
| `schema` | `record-v1` | required; anything else is `invalid` |
| `createdAt` | ISO UTC | required; used only for logs and correlation |

Unknown fields are rejected with `invalid`; gatehouse builds the task JSON body. A missing `engine` takes `chromium`; any other engine value is `invalid`. Out-of-range `budget` and `deadlineMs` numbers clamp into the table ranges; a wrong type or a missing required field is `invalid`.

Admission, in order:

1. Parse and size-check. 400 `invalid` on shape, field or cap.
2. Resolve the client. 403 `unknown_client` when absent.
3. Normalize each URL: lowercase scheme and host, strip a default port and the fragment, convert an IDN host to punycode, reject userinfo. A non-http(s) scheme is `invalid`. A query without URLs is `invalid`: the service fetches named pages and does not search.
4. Check every URL host against the client's list. A denied host returns 403 `host_denied` with `error.details.deniedHosts`; nothing is queued.
5. Fill and clamp `budget` and `deadlineMs`, compute `deadlineAt = now + deadlineMs`.
6. A repeated `taskId` whose canonical body (the normalized and clamped task JSON body) equals the first is idempotent and returns the current state. A different canonical body is 409 `conflict`.
7. If the client has `pendingMax` queued or running tasks, or the global `queue.maxPending` is reached, return 429 `busy` with `error.details.reason` `client_pending` or `queue_full` and `retryAfterMs` 5000.
8. Enqueue in the client's lane and return 202 with `{"taskId","state":"queued","queuedAt"}`.

Gatehouse maps a refused admission to an MCP error with the code and details; it creates a record only for an outcome returned by a task. webmoat never creates a record for a refused task.

Queue and fairness:

- One queue, one FIFO lane per client. `pending` counts queued and running tasks, not completed records.
- One batch runs at a time. The scheduler serves lanes round-robin, starting after the lane last served, so a busy client cannot starve the others.
- A batch takes up to `batch.maxTasks` consecutive tasks from one lane. It does not mix clients, because the container's host list is the batch client's list.
- A task whose `deadlineAt` has passed while queued completes as `expired` with reason `queued_deadline`; the scheduler skips it and a read returns the record.
- A batch takes only tasks whose `deadlineAt` is at or before the batch deadline; the rest wait for the next batch.

Task states are `queued`, `running` and `done`. Every terminal outcome is a `done` record; the outcome code names the result. A completed record is kept in memory for 300000 ms after completion; at most 512 completed records are held and the oldest is evicted first. In bridged mode webmoat has no expiry of its own; the bridge stops it with the whole group at gatehouse `idleAfterMs` 900000 counted from the last bridge-visible activity (docs/HISTORICAL-PHASE-0-DISCUSSION.md step 7, idle stop duration and activity). Gatehouse fetches a done record as soon as it completes, so the retention mainly bounds a user posting task submissions directly.
A read after retention returns 404; `gatehouse` marks that as lost. A restart drops every record and every queued task.

Read and cancel:

- `GET /v1/tasks/{id}` returns 200 with `{"taskId","state","record":null|{...}}`. A queued or running task has `record: null`. An unknown or expired id is 404.
- `POST /v1/tasks/{id}/cancel` on a queued task removes it and completes it `cancelled`. A running task is marked; its result is discarded and the record is `cancelled` with reason `cancelled_running` when the page finishes or its deadline passes. A done task returns 409 with its state. An unknown id is 404.
- Cancellation is a task route, not a control route, because the sender is `gatehouse` and it holds no control token. The CLI uses the same route; `gatehouse cancel <task-id>` on gatehouse control endpoint forwards to the same task route.

## 6. Batching and container lifecycle

A batch is one client, one container, one spool fill and up to `batch.maxTasks` tasks. The single-client rule is what binds the listener's host list to the container: the container is untrusted, so it must not be able to ask for another client's hosts by changing a header or a user name. The batch's client list is applied for the container's whole life, and the next batch replaces the container and the list.

The container runs on Docker. The container definition carries the full `docker` start, probe, state, remove, stop and repair commands.

When the standalone start path runs the declared start command, webmoat first checks the container network with `docker network inspect webmoat-net`; it never creates or changes anything. A missing network fails the tasks `failed` with reason `container_start`, and the run log carries the network name, Docker's first stderr line and the `docker network create webmoat-net` command; a Docker CLI that cannot be started fails the same way naming `docker`.
In bridged mode the bridge runs the declared start command, so the failure comes from the bridge and webmoat maps the end record. That check is the only part of the host prerequisite in code (section 4); the engine starts with `docker desktop start` (spec 01 Deployment modes) and the network is created once by `docker network create webmoat-net`.

Batch states:

| state | meaning |
|---|---|
| `forming` | tasks selected, files written, no container yet |
| `starting` | demand issued or start command run; readiness not confirmed |
| `running` | container ready; tasks execute serially |
| `draining` | last result read; end marker written; release in progress |
| `stopping` | forced or timed-out container end; cleanup |
| `done`, `failed` | terminal; the next batch may form |

The batch record in memory: `batchId` (`b-` plus 16 random hex), client, state, task ids, batch password value, container instance, start and deadline, last error. It is never persisted.

### Files before the start

1. Delete every file in `in/` and `out/` and `.part`.
2. Write `in/batch.json` atomically.
3. Write one `in/<task-id>.json` per selected task atomically, in execution order (the entrypoint reads task files sorted by mtime with filename tie-break).
4. Only then demand or start the container. The entrypoint can therefore read a complete batch immediately.

### Bridged lifecycle

1. Compute the batch deadline `min(now + batch.maxMs, now + maxLifetimeMs - 60000)`.
2. Demand `webmoat-container` with the process instance. A refusal maps as: `held`, `exhausted`, `stopping` to tasks `busy` with the reason; `dependency`, `not-allowed`, `unknown`, `version` to `failed` reason `container_start`; `duplicate` and `unowned` trigger one release attempt and one new demand, then `busy` if the demand is still refused.
3. On `ok`, poll the bridge status line every 500 ms for a `webmoat-container` entry with `observed.probe == "healthy"` and phase `ready`, up to `readyTimeoutMs` 15000. A missing container is absent; `unhealthy` is a health loss. On timeout, release and complete the tasks `failed` reason `container_ready`.
4. Run the batch. Read each `out/<task-id>.json` as it appears; validate, screen, call the model and build the record.
5. After the last task, write `in/end` and call `release` with the same instance. The bridge stops accepting demands, waits 10 s for the exit, reads the code and runs the declared remove command.
6. Poll the bridge status every 500 ms for `phase: exited`, `idle` or `stopped`, or an absent container entry, up to 15 s. A forced end is recorded by the bridge with `forced: true`; webmoat treats it as the batch ending, not as a failure. Clear the spool and set the batch `done`. If the record is still active after 15 s, log the finish as failed; the next batch is not formed until the container record is no longer active, and a demand that still returns `stopping` maps to `busy` per step 2 above.

The bridge client:

- Read the discovery file (`<version> <port> <generation>`), connect to `127.0.0.1:<port>`, send one newline-terminated line, read one newline-terminated response. The 5 s demand/release and 2 s status values are per-operation timeouts applied separately to connect, write and read on each attempt (at most two attempts), not one total call deadline.
- A refused connection or a generation mismatch re-reads the discovery file and retries once.
- Version mismatch, malformed JSON or an unknown error is a typed failure; it is logged with the service id and never retried blindly.
- The process instance is 16 random hex characters made at start. Every demand and release carries it; a restart makes a new one, and the bridge marks the old record unowned once the owner pid captured at demand is confirmed dead or its image no longer matches (demand records are persisted in the bridge project, so a bridge restart keeps the original demand time and expiry).
- Demand and release lines are `<version> <generation> demand|release <service> <instance>` and the status line is `<version> <generation> status`; no other fields are carried. No content, URL, query, host list, model key or control token is sent to the bridge.
- Activity for the whole-group idle stop is bridge-visible only: the stack start, a demand, a release, or a status line from this client renews gatehouse `idleAfterMs` 900000. Webmoat itself carries no expiry; at the idle stop the bridge stops the container, webmoat and gatehouse alike. On the first web ask through the relay sending paths (`bridge:web`) the bridge starts webmoat first, waits for lock phase `ready`, then starts gatehouse and waits for lock phase `ready`, before the final answer on the relay sending path.
- The last-resort repair is a direct stop of the definition's container name through the declared `repair` command when the bridge is unreachable while a container is known to be running. It happens once per holding episode (the once-flag resets on the next successful demand), is logged, and the next demand is preceded by a release attempt.
- A repeated demand while a batch is active returns the current phase and never reruns the declared start command, because that command replaces a leftover container and would kill a live batch. The Docker host prerequisite (the engine, the `webmoat-net` network and the Docker Desktop settings on Windows) is an operator step completed before the first container dependent in either mode. The standalone start path checks the network before the declared start command and fails the batch `container_start` with the create command when it is missing; in bridged mode the bridge's start command fails instead. No shipped process creates the network (the Phase 5 smoke runners create `webmoat-net` when it is missing).

### Standalone lifecycle

The same files, the same states and the same caps. webmoat reads `container.definition` and runs only the declared forms:

1. `commands.start` (the full declared start argv).
2. `probe` every 500 ms up to 15000 ms; `probe_command` returns the declared expected output on an exit-and-output match and raw stdout otherwise, and the runner treats trimmed stdout `healthy` as ready, so a non-zero probe exit with `healthy` stdout also passes; `state` for `exited` and the code.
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

`in/` is mounted read-only in the container, `out/` writable. Both are host directories; nothing else is mounted. The definition carries both mounts; webmoat checks the host paths at startup as in section 3. Directories are created by the installer (`0700` on Unix) and `run` does not create missing spool directories; spool `.part` files are written through rename with the default `File::create` mode, not an explicit `0600` mode; the container writes results through the `out/` mount, and the Docker smokes prove webmoat can read and delete them.

Caps: request file 32 KiB, batch file 1 KiB, result file `spool.perFileBytes` (16 MiB default), rendered body `budget.bodyBytes` (4 MiB default). The entrypoint enforces the body cap and the result cap; webmoat enforces the request cap and rejects an oversized result. A rejected result completes the task `failed` with reason `oversize`.

Writes are always `.part` then rename, so webmoat never sees a part-finished file. webmoat ignores and deletes a `.part` it finds. The entrypoint writes `out/<task-id>.json.part` and renames within the same directory.

`in/batch.json`:

```json
{"v":1,"batchId":"b-0123456789abcdef","tag":"<32 hex>","deadlineAt":"2026-01-01T10:10:00.000Z","maxTasks":8,"perFileBytes":16777216}
```

The batch password value (the `tag` spool field) is a per-batch selector for the egress listener, not a credential. It is written to the spool, read by the entrypoint, used as the proxy password with the fixed user name `batch`, and never logged. The container can read it; it grants only the active batch's own host list. `perFileBytes` carries `spool.perFileBytes` from webmoat's config so the entrypoint can guard the cumulative result size per page (spec 04).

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

No client id, no host list, no model key, no budget tokens. The client id is not needed inside the container; the batch password value binds the listener policy.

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

Webmoat builds the screened JSON object from the ok pages only. A failed page sets `partial: true` and does not fail the task while another page succeeds. When every page fails, the task completes `failed` with the first failed page's error code as its reason, except expired pages, which give `expired` with reason `task_deadline`. A result file over `spool.perFileBytes` at webmoat read still fails the whole task `failed` with reason `oversize`.

The entrypoint:

1. Waits up to 10 s for `in/batch.json`; missing is exit 3.
2. Reads task files sorted by mtime with filename tie-break. For each, checks `deadlineAt`; an expired task gets an `expired` entry per URL and no fetch.
3. Submits each of the task's URLs in order to Firecrawl with the task's engine; Firecrawl launches Playwright with the proxy from the definition environment plus `batch:<tag>` and a fresh context per fetch. Scripts run, no per-task switch.
4. Firecrawl captures after network idle under the page cap; the Playwright service returns the rendered DOM, final URL, status code, content type and error message, and the entrypoint computes hidden text from the DOM, sets redirects to that one final URL and records status, content type, byte count and fetch time.
5. Writes the one result file for the task, with one `pages` entry per URL, atomically, updates `/run/webmoat/heartbeat` every 2 s, and continues.
6. When `in/end` appears and no task is pending, exits 0. It never deletes request or result files.

The heartbeat lives in tmpfs, not the spool. The image `HEALTHCHECK` runs `/usr/local/bin/healthcheck` every 5 s (timeout 2 s, start period 10 s, retries 3; spec 04 Readiness) and passes only when the heartbeat is at most 15 s old and `/spool/in` exists and is readable.

webmoat deletes every file in `in/` and `out/` on every start and at the end of every batch. A request or result left by a stopped task is deleted; the spool never carries content across a restart.

## 8. Egress listener

The listener is part of the webmoat process. It is the container's only configured route out, not the browser-reachable listener: it serves the container network, accepts only the configured container sources, and writes no host network state. No TLS interception, no separate proxy service and no proxy component in the container. This listener is never a browser-reachable listener.

- Bind `egress.bind`. `egress.advertise` is the URL the container is configured with; the installer writes it into the container definition's proxy environment and keeps it consistent with the bind. On Docker Desktop the bind is `127.0.0.1` and `egress.advertise` is `http://host.docker.internal:<port>`: the container reaches the listener through the Docker Desktop forwarder, which connects from host loopback. On a native Linux Docker host the bind is the container network gateway address in the host kernel and `egress.advertise` names that address. A wildcard bind is allowed where the source check is the boundary; the listener is never the browser-reachable listener.
`egress.advertise` is never the source address `egress.allowedSources` should expect.
- Source check: a connection from outside `egress.allowedSources` is closed without a response and logged `deny_source`. The list is `127.0.0.1/32` on the Docker Desktop shape (the forwarder connects from loopback) and the container subnet range on a native Linux Docker host.
- Proxy-only browsing: the browsers reach the internet only through this listener (definition proxy environment and the Playwright service proxy context), and the container has no usable nameserver (the definition passes `--dns 127.0.0.1`, so the runtime `/etc/resolv.conf` lists `127.0.0.1` and the image carries no resolver config), so name resolution inside the container fails. The container network (`webmoat-net`) is a regular Docker network created by the operator before the first batch as a runtime prerequisite and checked by the start path; the project writes no runtime configuration beyond the definition argv. The definition adds `host.docker.internal:host-gateway` so the advertise name resolves in the container on Docker Desktop.
- Host firewall: the project writes no rule, requests none and never elevates (spec 01 Host network). The Docker Desktop loopback bind raises no prompt and needs no rule. A non-loopback bind raises the Windows per-program prompt for `webmoat.exe`; do not answer it, and remove any prompt-created set elevated with `netsh advfirewall firewall delete rule name="webmoat.exe"`. For a non-loopback bind the only accepted rule is administrator-owned: the installed `webmoat.exe`, TCP only, the egress port, the exact observed source address, edge traversal blocked, with the adapter pin on a physical adapter. The top README carries the operator lines.
- Protocol: HTTP forward proxy. `CONNECT host:port` for HTTPS and absolute-form `GET http://host/path` for plain HTTP. Only ports 80 and 443 and only the `http` and `https` schemes. Anything else is `deny_port` or `deny_scheme`.
- Batch check: with an active batch, a request without `Proxy-Authorization: Basic base64("batch:<tag>")` is challenged with `407` and `Proxy-Authenticate: Basic realm="webmoat"`; the browser retries with the credentials from the batch file. A wrong batch password value is logged `deny_auth`. The batch password value is compared in constant time against the active batch. When no batch is active, every request is denied with 403 `Forbidden` (logged `deny_auth`), not a 407 challenge.
- Host check: normalize the requested host (lowercase, strip a trailing dot, punycode), match it against the active batch client's list. Exact entry or `*.suffix` for a subdomain. A miss is `403` and `deny_host`. The host list is the batch client's, never the container's claim and never another client's.
- Address check: resolve the host on the host and refuse if any resolved address is loopback, private, link-local, CGNAT (`100.64.0.0/10`), multicast, unspecified or one of the host's own interface addresses. Connect only to the vetted address; never resolve a second time between the check and the connect. A refusal is `deny_addr`.
- Redirects and subresources are new requests and pass the same checks. A page that redirects to a denied host fails at the browser and is reported by the entrypoint as `blocked`.
- Limits: `egress.maxTunnels` concurrent tunnels, `egress.connectTimeoutMs` connect timeout, `egress.idleTimeoutMs` idle timeout, 16 MiB per tunnel (template values 64, 10000 ms and 60000 ms). A tunnel is closed at the batch end.
- Log one line per request: time, `egress`, `batch=<id>`, `host=<name>` (`host=-` before the target is known), `port=<n>` (`port=0` before the target is known), `result=allow|deny_host|deny_port|deny_scheme|deny_source|deny_addr|deny_auth|deny_blocklist|error`, `bytes_in`, `bytes_out`, `ms`. No path, query, page content, header value or tag.
- The listener never reads a page body and never makes a model call. webmoat's own model calls are direct HTTPS from the host and do not use this listener.

### Blocklists

Status: built with the egress work in Phase 2. The matcher crate at `src/crates/webmoat-blocklist/` carries the parsers and the lookup, the egress listener consults the active batch snapshot after the batch check and before the allowlist, and the `blocklist` CLI subcommands manage the index and feed texts. The one-core performance evidence is recorded in `src/crates/webmoat-blocklist/PERF.md`.

- Matcher: deterministic code in the `webmoat-blocklist` crate with no network code. A listed domain blocks itself and every subdomain under it. Hosts are normalized before lookup (lowercase, one trailing dot stripped) and lookup walks parent labels against one hash set, so cost per host scales with label count, not list size. Ordinary coded foreign domains are under the same rule as every other name; no finding exists beyond the listed name itself.
- Parsers: easylist-style domain-anchored network rules (the `||domain` form, options after the anchor ignored) and plain hosts entries (one domain per line, optionally preceded by an address field). Comments, blank lines, exceptions, cosmetic rules, regex rules, script rules and wildcard paths are counted in parse stats and skipped, never guessed. Skipping an exception can over-block a host a full filter engine would allow, which is why lists stay operator-chosen below.
- Precedence and logging: after the source and batch checks and before the allowlist check, a listed host is refused with log result `deny_blocklist` and no connection. A blocklist hit therefore wins over the allowlist, inside wildcard allow entries as well. The value over the allowlist alone is narrow: wildcard entries and an allowed host serving hostile subresources from its own subdomains.
- State and configuration: blocklist policy lives outside `config.json` in the CLI-owned `blocklist.json` index and the `blocklists/` feed texts from section 2, so blocklist subcommands never rewrite the strict config. An absent or empty index means no blocking and the egress behavior is exactly as above without this subsection. Reload re-reads the index and feed texts; a running batch keeps its snapshot and new lists apply at the next batch boundary, like host lists.
- Providers: the binary registry (`PROVIDERS` in `src/bins/webmoat/src/blocklist.rs`; the crate carries only the matcher and parsers) carries premade feed entries the operator picks from in the `blocklist providers` subcommand, each printed with its address and licence before it can be enabled. V1 entries are EasyList, EasyPrivacy, StevenBlack's unified hosts file, Peter Lowe's ad-server list and HaGeZi's TIF medium threat list, plus a custom HTTPS address the operator adds by hand in the index. The evidence and exclusions behind this menu are recorded in `docs/blocklist-research/`. Premade entries need no account, key or signup to fetch; a feed that requires credentials is never a premade entry. No feed is enabled or shipped by default in 0.1.0.
  The running process never fetches on a timer; fetches happen only inside the operator-run `enable` and `update` subcommands.
- Fetch guardrails: HTTPS addresses only, redirects refused, operator-configured addresses only, 16 MiB per feed cap, domain-subset parse as above. A failed refresh of an existing feed keeps the last good feed text and its index entry only when a prior feed text exists; `prior_kept` is true only in that case, `update` reports the failure per feed, and the command exits 0 after reload.
  A fresh enable whose fetch, parse or feed-text write fails exits 3 and does not save an enabled index entry; a failed refresh with no prior text also exits 3. Only an index-save failure exits 4. Feed texts carry no secrets and no machine-specific content beyond the operator's own configured addresses in the index file, which stays in the private root like every other state file.
- Performance evidence, recorded in `src/crates/webmoat-blocklist/PERF.md` from a one-core run of `src/crates/webmoat-blocklist/examples/perf.rs` against the real EasyList, EasyPrivacy, StevenBlack, Peter Lowe and HaGeZi TIF medium texts fetched fresh into scratch for the run and never committed (licence, staleness and size all forbid baking them in): parse time, accepted and skipped counts, stored domains, key bytes, peak memory, and lookup cost at batch scale. The matcher is platform-independent logic; the numbers are evidence for limited-core installs, not a platform promise. No list-size guidance is fixed by the record; lists stay operator-chosen.

## 9. Screening

Screening is deterministic code in the `webmoat-screen` crate and never makes a model call. The normative rules - the stages, the matching mechanism, rule classes S1 to S11, severities and actions, the pattern basis, the unicode tiers and the fixture baseline - live in `docs/specsheet/06-prompt-injection-defense.md`. Webmoat owns the screen call and outcome mapping here: it validates each result, screens every byte the container returns, and refuses, warns or drops overlapping quotations per spec 06. Warnings carry rule, class, severity, count and sources, never matched text, and hidden text never reaches the model. Per-source screen metrics (packet bytes and pre-truncation packet bytes, decode budget consumed including hidden-partition bytes and candidates, the max-only multilingual slot-match count, screen duration and the rendered body content hash) are logged per section 12 and never enter the record. Outcome mapping stays in section 10. The defence tier (`screen.profile` in section 3: cheap, standard or max, default standard) is threaded into every screen call from the runner settings; it changes scanned surfaces and budgets only, never severities or actions (spec 06, defence tiers).

## 10. Screened JSON object, model call and record

The screened JSON object is internal to webmoat and lives in memory only:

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
      "removed": {"zeroWidth": 0, "bidi": 0, "tags": 0, "variationSelectors": 0, "defaultIgnorable": 0, "controls": 0},
      "decodeBytesConsumed": 0,
      "decodeCandidatesConsumed": 0,
      "hiddenDecodeBytesConsumed": 0,
      "hiddenDecodeCandidatesConsumed": 0,
      "packetBytesPreTruncation": 0,
      "multilingualMatches": 0
    }
  ],
  "warnings": [],
  "partial": false
}
```

The screened JSON object is never returned to gatehouse and never written to a log or the spool.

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

- A quote is accepted only when its text appears in the named source's visible text after whitespace normalization. A quote that is not found is dropped. A quote overlapping a medium-severity span is dropped.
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
| `sources` | one per ok page, up to `task.maxUrls` (1 to 10); `gatehouse` rejects a record with more than 10 sources |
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

`client_pending` and `queue_full` are 429 admission refusals with no record; they appear in `error.details.reason`, not in a record outcome. `invalid` is a 400 admission refusal and never a record outcome; a direct caller that fails validation receives the error response body and no task.

Gatehouse maps these codes to its MCP result; it does not re-screen and does not apply a host list.

## 11. Readiness and status

Ready means all of:

- config loaded and the definition cross-checks pass;
- egress listener bound on `egress.bind`;
- control and task listener bound on `127.0.0.1`;
- spool `in/` and `out/` exist and are writable;
- receiving task submissions open and the queue accepting.

The model key is not part of readiness. A missing key is a task failure and a status row, so the bridge can start webmoat before the operator adds the key. The phase moves `starting` to `ready` once, and to `draining` at stop; it is not reset by a task failure.

`webmoat status` prints fixed rows in this order and always exits 0:

```text
binary C:\Users\user\AppData\Local\webmoat\webmoat.exe 0.1.0
root C:\Users\user\AppData\Local\webmoat
config C:\Users\user\AppData\Local\webmoat\config.json ok
lock C:\Users\user\AppData\Local\webmoat\webmoat.lock pid=1234 alive phase=ready
endpoint C:\Users\user\AppData\Local\webmoat\endpoint.json port=51234 listening
listener 127.0.0.1:8899 bound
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

- Rows that do not apply print their absence: `bridge none` standalone, `container absent`, `endpoint missing` when stopped. The `config` row reads `ok`, `missing`, or `invalid` with the field name. The `lock` row reads `alive` with its phase when live, `absent` when stopped, or `stale pid=N` when the pid is dead or holds another exe, or `stale` without a pid when an existing lock file is unreadable. The `result` row reads `ok` only when every row resolved, and `incomplete` otherwise. Exit stays 0 in all three cases. When the config is missing or invalid, the listener, spool and model rows print `listener unknown`, `spool unknown` and `model unknown key=unknown`.
- Container rows: `present` with `health=healthy|starting|unhealthy|unknown`, `state=running|exited|dead|unknown`, `code=N|null` (the container exit code, null while running), or `absent`.
- Bridge row: `bridge <path> phase=<phase> reason=<reason> retries=<n>` from a bridge status poll of the webmoat entry in bridged mode; a missing reason or retries value prints `none`, and a poll timeout prints `timeout` for phase, reason and retries.
- `root clean` or `residue=N` counts only names containing `.tmp-` or ending `.part`, within depth 3 under the root folder.
- The internal limit is 1800 ms: each external probe (the status route, the declared container probe, the bridge status line) gets 500 ms and a timeout prints `timeout`. The bridge definition's 2000 ms status timeout covers it.
- The bridge reads the lock for readiness and runs `status` off the supervisor loop for display. The status command is a report, never a readiness gate.

## 12. Logging and failure modes

Log format: UTC ISO timestamp, level, message, key=value fields. One line per event, append, rotation at `logging.maxBytes` to `.1`, one file plus the rotated copy. A write failure never stops the process or a task. `run` writes to the log file only and, after argument parsing, writes nothing to stdout or stderr.

Never logged: page text, query, answer, hidden text, quotations, task URLs with paths or queries, client tokens, model keys, batch password value, request or response bodies. Logged instead: task id, client id, batch id, rule id, outcome, reason, host name, byte counts, durations, exit codes and bridge phases. One `screen` line per screened source carries task, client, source, packetBytes, decodeBytes, decodeCandidates, hiddenDecodeBytes, hiddenDecodeCandidates, packetBytesPreTruncation, multilingualMatches, screenMs and bodyHash (`blake3:` plus 64 lowercase hex over the rendered body bytes); metrics and the hash never enter the record.

Failure handling:

| condition | behaviour |
|---|---|
| config invalid | `run` exits 2; `check` prints the field and exits 2 |
| lock held by a live image | exit 4 and log the pid |
| egress or control bind fails | exit 3, remove the lock and endpoint |
| spool missing or unwritable | exit 3 at start; a task sees `failed` `spool` if it fails later |
| model key missing | ready; each task `failed` `no_model_key`; status shows missing |
| model timeout, 429 or 5xx | one retry, then `failed` `model_http` |
| model output invalid | one retry, then `failed` `model_output` |
| bridge unreachable | demand fails; tasks `failed` `container_start`; the last-resort stop runs once per holding episode if a container is known |
| demand held, exhausted or stopping | tasks `busy` with the bridge reason |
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
The definition policy values are: webmoat `readyTimeoutMs` 10000, `stopGraceMs` 10000, `restartLimit` 2, `maxLifetimeMs` null and `idleAfterMs` null (no expiry of its own); gatehouse `readyTimeoutMs` 5000, `stopGraceMs` 10000, `restartLimit` 2, `maxLifetimeMs` null and `idleAfterMs` 900000 as the whole-group idle stop; webmoat-container `readyTimeoutMs` 15000, `stopGraceMs` 10000, `restartLimit` 0, `maxLifetimeMs` 900000 and `idleAfterMs` null, with `backoffMs` 1000 and `backoffCapMs` 4000 on all three definitions. Gatehouse `idleAfterMs` 900000 counts from the last bridge-visible activity (bridge starting webmoat and gatehouse, webmoat demand, release or status line); at expiry the bridge shuts down the container, webmoat and gatehouse alike.
On the first web ask through the relay sending paths (`bridge:web`) the bridge starts webmoat first and waits for lock phase `ready`, then gatehouse and waits for lock phase `ready`; stop runs in reverse (container, webmoat, gatehouse). Neither definition carries dependencies for this order, and no definition carries a secret, host list or task data.
The container definition keeps `restartLimit` at the bridge's value; a delegated service is never restarted by the bridge.

The `run` exit classification is bridge spec 04: 0 clean stop, 2 config or usage, 3 startup failure, 4 a live lock held by a different executable copy. Exit 4 is unowned, not a crash: the bridge reports it, holds, and neither retries nor kills. Exit 0 while the bridge is not stopping is reported and restarted under the budget.

The bridge calls no webmoat control route and reads no endpoint token. It starts `run`, stops through `webmoat stop`, reads the lock for readiness and runs `status` as a separate display command; the control endpoint serves the CLI only. There is no relay wake list, poll or ack on the control endpoint: demand and release are pushed by webmoat on the bridge line protocol, so a relay-style wake endpoint would duplicate that line. A fresh root reaches ready with no model key; the key attaches on `reload` and tasks fail `no_model_key` until then.

The bridge decides whether to allow or forbid the container before webmoat starts; that decision lives only in the bridge project. It uses a fixed allow list keyed by the target project in the lane envelope, with the session recorded when present and lane arguments never inspected for identity. A project not on the list, or no list at all, is refused and starts nothing. The bridge records the project, session, decision, time and expiry (decision time plus gatehouse `idleAfterMs` 900000); it keeps no URL, query or result content and reads no control token for that decision. Webmoat still screens and owns the batch. This project has no client for that decision and builds none; the agent's spontaneous `bridge:web` request is the only input, and the batch and host-list rules in this document do not change either way.

Hashing of body bytes lives inside this binary as a linked library (`webstack-hash`), never as a separate hasher process. Each transfer hashes the exact bytes it sends and verifies the exact bytes it receives over the buffered body, before parsing or forwarding; streaming hashing is not built. A mismatch fails closed with `hash-mismatch` carrying length and a short hash prefix from each side and no body bytes. A carried content hash additionally lets the final consumer verify body bytes that arrive unchanged.
The field is `bodyHash`, BLAKE3 with `blake3:` plus 64 lowercase hex over the exact bytes as transferred, beside the body at top level, opted in by presence, with the sender computing it and the receiver verifying it before forwarding or acting, and a mismatch failing closed. On the loopback hop the field travels in an HTTP head field on a `POST /v1/tasks` request body and on a `GET /v1/tasks/{id}` response body: the field sits beside the exact bytes, never inside them, so a receiver verifies the received bytes without re-serializing or unescaping a nested body. The bare body with no head field is the absent form v1 accepts; a present but wrong or malformed field is `400` `hash-mismatch` with `length`, `expected` and `actual` (`blake3:` plus eight hex characters from each well-formed side, or `invalid` for a malformed field; never bytes). The wrapper formats posted to the bridge hub on 2026-12-14 are withdrawn as the web format for that reason; the value and the bytes it covers are unchanged.
The bridge hub published the combined vector set on 2026-12-14 after collecting the four sources: five shared unkeyed vectors (empty, `foton bridge`, the 145-byte tile, the 179-byte envelope, and `caf` plus U+00E9) and three web vectors (`webmoat gatehouse`, the 295-byte task submit body, the 583-byte record body). The set held here is eight inputs and eight digests (five shared plus three web), with explicit length checks for the 145-byte tile, 179-byte envelope, 295-byte task submit and 583-byte record body. The set is held in `src/crates/webstack-core/tests/hash_vectors.rs`; hash after decoding, over the exact bytes, never over escaped JSON text and never after re-serialization. The combined set is closed and no further collection is needed. The `webstack-hash` unit tests hold the algorithm vectors and the streaming equals one-shot; the forward client and the webmoat process test cover the hash fields, the absent form and the fail-closed answer.
Adding the field as a new optional field that older versions ignore is the design intent on the relay endpoint; the bridge pin accepts an absent `bodyHash` in v1. On the loopback hop gatehouse computes the submit field and verifies the state and record reply before parsing, and webmoat verifies the submit before admission and computes the state reply. A hash that arrives from inside the container is untrusted data and is never trusted; any spool manifest is produced and verified inside this binary outside the container. The batch password value is a per-batch selector and proxy password, not a hash key.
The egress listener has no verifying peer on the public internet, so hashing tunnel bytes there is telemetry only and never a forwarding gate.

## 14. Verification checklist

- `check` rejects an unknown field, a missing version, a bad CIDR, a host entry with a path, a key file with `0644` and a definition whose start argv lacks the spool path, the advertised proxy, the `--memory` limit, the dns setting, the network name or the host add-host.
- A second `run` exits 4 on a live lock; a stale lock is replaced once; an unreadable lock fails closed. Under the bridge, exit 4 is reported unowned with no retry and no kill, and the bridge reads pid, exe, `started` (30 second tolerance) and phase from the lock, never readiness from `status`.
- `stop` re-reads the endpoint file once on a 401 and retries once; a captured `ensure` returns while the detached child runs.
- The endpoint file is `0600`, the token is 32 hex and a wrong token gets 401 on `/v1/stop`, `/v1/reload` and `/v1/status`.
- Ready is reached with the model key absent; the status rows appear in fixed order, exit 0 and finish within 1800 ms.
- A task with an unknown client is 403 `unknown_client`; a denied host is 403 `host_denied`; an oversized query or too many URLs is 400 `invalid`.
- A repeated task id with the same body is idempotent; a different body is 409; a full client queue is 429 `busy`.
- Two clients take batches in turn; a serial batch of 8 tasks runs in order; a batch never mixes clients.
- The request and batch files exist before the container starts; the batch password value is in the spool and never in the log.
- A multi-URL task returns one result file with one `pages` entry per URL; a failed page drops out with `partial: true`, and a task whose pages all fail maps per section 7.
- Process warnings carry the code shape beside the screen warnings under the same 32 entry cap, and no warning carries matched text.
- A missing or wrong proxy password gets 407; a source outside the CIDRs is closed; port 25 is denied; a private resolved address is denied; a listed host succeeds and the log carries host and byte counts only.
- A page redirected to a denied host completes `host_denied`; a subresource denial does not fail the page.
- Each rule class S1 to S11 flags its fixture; a high match refuses with no answer; a medium match drops the overlapping quote; hidden text never reaches the model.
- A fabricated quotation is dropped; a verified quotation maps to its source URL; an answer with no quote carries `unquoted` and `partial`.
- The record stays within the caps; a refused record carries sources and warnings and no text; no page text appears in the log.
- A task submit with a correct `bodyHash` head field is accepted; a wrong or malformed field answers 400 `hash-mismatch` with length and short prefixes and no body bytes; an absent field is accepted; the state reply carries a field that verifies over its exact bytes.
- The model key is absent, present, rotated and missing; the task fails cleanly in the missing case and the key never appears in the log.
- Bridged demand and release work against the scripted fake bridge; the real-bridge run passed with the bridge feature that reads registered definition files and the definitions as written (gate refusal starting nothing, cold-start hold then ready acked after delivery, container demand to healthy, egress fetch, exit record 0 unforced and remove, task record back, idle stack down at 900000 ms in reverse order); a held, exhausted or stopping bridge maps to `busy`; a start failure maps to `failed` `container_start`; a readiness timeout maps to `failed` `container_ready`.
- Standalone runs the same definition and reaches the same states with no bridge.
- A container exit mid-batch leaves `container_expired` and retries once; a lifetime expiry forces and maps `lifetime`.
- The spool is swept on start and at batch end; a `.part` file is never read; an oversized result fails its task.
- `stop` completes within the 10 s bridge grace; queued and running tasks are lost as `cancelled` `stopped`; the container is released.
- A restart drops queued tasks and unread records; the next start deletes every file in the spool input and output folders and reaches ready without a container.
- `ensure` reports managed under the marker and starts a standalone instance otherwise.
- A reinstall with changed bytes keeps one previous copy, a dry run changes nothing, configs survive reinstall and remove, and install and remove exit 0, 2 or 4 as section 4 states.
- Plain install registers the `webmoat-startup` and `webmoat-ensure` entries running `ensure` only, and a managed install removes them and writes the marker.

## 15. Open items

- The container image, capture settings and healthcheck are in `docs/specsheet/04-firecrawl-container.md`. The record uses the rendered DOM and the computed hidden list; the runtime captures no screenshots, and the container smoke writes one PNG per engine.
- The screen rule table and the fixture baseline. The v1 severities stand as built; fixture baseline v1 (27 cases, Phase 4) records 0 misses and 0 false positives on the own paraphrased shapes, and severities change only by spec change with a new baseline on a broader corpus.
- Quota values: `pendingMax` 16, `queue.maxPending` 64, `batch.maxTasks` 8, `batch.maxMs` 600000. These are the Phase 2 build values (config defaults, exercised by the Phase 2 tests and through the Phase 5 check run); no measurement has changed them, and fixing them by spec change waits on later measurements.
- More model providers. The model endpoint is one OpenAI-compatible API; another provider needs a small adapter and its own key reference.
- Parallel pages. The batch is serial in v1; parallelism waits on further memory measurements against the real image (the Phase 3 build recorded 578293760 bytes current after both-engine scrapes; the Docker container smoke printed 1.207GiB usage after both-engine scrapes) and a per-batch concurrency cap.
- Digest reproducibility was proven at the Phase 3 build, again at the Phase 5 rebuild for the init-proxy fix, and again at the css-what 8.1.0 rebuild, and under Docker at the Docker rebuild (two builds, one digest `sha256:d83f28a284e78c79e78d3ee5c31cf2595961c6272c863938d8ef0da6d1fb4bfb` at 2253040433 bytes; healthy in 6 s inside the 15 s ready timeout in the Docker container smoke; spool mount access proven by the Docker smokes reading and writing the spool mounts).
The current definition pin is `sha256:58ff6bae41c9098f2342fe343d16602620c578b9052e23e9eb70ff58d13be489` at 539184737 bytes from the GitHub Actions two-build proof run 49697486928, which passed the pin checks, image metadata, container smoke, container contract, P15 non-root process checks and P16 startup-failure exit checks.
A healthy-timing miss on other hardware changes the start period and the definition `readyTimeoutMs` together by spec change.
- Service trimming was measured at the Phase 3 build and landed in spec 04: the synchronous entrypoint path ships without the Firecrawl API, worker, PostgreSQL, RabbitMQ and Redis, with the healthcheck port list updated to the two Playwright services.
- The bridge project settled the body-byte hash field: `bodyHash`, BLAKE3 with `blake3:` plus 64 lowercase hex over the exact bytes as transferred, beside the body at top level, opted in by presence, with the sender computing it and the receiver verifying it before forwarding or acting, and a wrong hash failing closed. Keying per transfer, the stream chunk and trailer format, file attachment hashing, and the log and error format are still undecided there.
  The loopback hop ships the field in an HTTP head field (section 13): gatehouse sets it on the task submit and verifies the state reply, webmoat verifies the submit before admission and sets it on the state reply; an absent field is accepted and a wrong or malformed field answers 400 `hash-mismatch`. The spool read and write loops, the egress copy loop and the container side carry no hash field: the container is untrusted, the egress tunnel has no verifying peer, and the streaming, keyed and file-attachment forms wait on the bridge project's decisions.
- The end-to-end path from `gatehouse` through the task JSON body to a `record-v1` result is proven against fakes (fake container runtime and model endpoint, scripted webmoat for gatehouse) and live on the real image at the Phase 3 build and under Docker: the Phase 5 standalone-roundtrip runner drove gatehouse MCP over HTTP and through the spawned stdio shim to a screened record on the built image, and the Docker gate (container-smoke, spool-roundtrip, egress-only, standalone-roundtrip, screen-fixtures) passes under Docker.

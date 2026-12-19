# 09-files-and-writes.md - files and writes

## Header

- Scope: every file webmoat, gatehouse and the container image scripts create, rewrite, append, remove or stage as a temp file; where it lives; when it is written and how often; the config and declared files they only read; and the per-event write counts. One inventory, so write volume is checkable instead of assumed.
- Status: built state. State writes are transition-gated or change-gated and atomic through a sibling temp file; spool request and result writes stage through `.part` siblings; logs append and rotate to one `.1` copy; the container writes only its tmpfs files and `out/` results. This part is the peer of the bridge spec part `14-files-and-writes.md`.
- Related: 02 section 2 (root and files), 03 section 2 (root and files), 04 Entrypoint and Network, 08 traffic hashing (in memory only), bridge spec 14.

## Principle

- webmoat and gatehouse running processes write regular files only in their root folder. The container writes only tmpfs files under `/run`, results through the mounted `out/` spool, and container-local scratch under tmpfs (`HOME=/tmp` in the service wrappers), which vanishes with the container. Outside the root, the installers write only the OS startup entries and the Windows user environment variable when unset, plus one transient validation config in the OS temp folder; the gatehouse token CLI writes the operator-named `--out` path. No program writes another project's folder or a sibling file.
- Atomic state writes go through `webstack-core` `write_atomic`: a create-new sibling `{name}.tmp-<pid>-<n>`, owner-only `0600` on Unix, written and synced, renamed over the target, with the parent directory synced on Unix. A write or rename failure removes the temp and leaves the target alone. Leftover temps are what `status` counts as `root residue=N` (names containing `.tmp-` or ending `.part`).
- Lock acquisition stages `.{lock-name}.tmp-<pid>-<n>`, hard-links it to the lock path and removes the temp, with a direct `create_new` fallback. Each root keeps a persistent zero-byte `<lock-name>.guard` sibling, opened and locked on every acquire to serialize stale-lock replacement; it is never removed. Phase rewrites use the atomic sibling form.
- Spool requests are staged through `.part` siblings and renamed; the end marker is a direct empty write; container results stage through `.part` and rename. One sweep removes every entry under `spool/in` and `spool/out` at run start, after every batch and before a retry. Layout writability is probed with a transient `.probe-<pid>` empty file in each spool directory (run start and `check`).
- An idle webmoat or gatehouse process writes nothing. webmoat has no state file. Gatehouse writes `tasks.json` only on persisted task transitions, and `tokens.json` last-used stamps at most once per 60 s per client plus the stop flush. The container heartbeat, one small tmpfs file every 2 s, is the only timer write.

## Files written

Paths are relative to the program's root unless stated; defaults are shown, with the configurable names in 02 and 03.

| file | written when |
|---|---|
| `webmoat.lock`, `gatehouse.lock` | `run`: acquire create at start, atomic rewrite on each phase change (`ready`, `draining`); removed on exit when its pid is this process; a dead-pid or other-image lock is replaced once. |
| `webmoat.lock.guard`, `gatehouse.lock.guard` | created or opened and locked on every lock acquire; persistent zero-byte sibling, never removed. |
| `endpoint.json` | each `run`: atomic write after the control bind and before ready; removed on the stop path. |
| `webmoat.log` (`logging.file`) | `webmoat run`: created and appended at run start before the lock; lines on `ready` and `stopped`, batch, task, screen metrics, model errors, egress connections and warnings or errors; rotated to `.1` (Logs). |
| `gatehouse.log` (`logging.file`) | `gatehouse run`: created and appended at run start before the lock; lines on `ready` and `stopped`, task completion, forward failures and save failures; rotated to `.1` (Logs). |
| `spool/in/batch.json` | each batch attempt by webmoat before container start: atomic, at most 1 KiB; swept. |
| `spool/in/<task-id>.json` | each task in the batch by webmoat before container start: atomic, at most 32 KiB; swept. |
| `spool/in/end` | empty end marker written directly with no temp at normal batch end or early stop or abort, before the container ends; swept. |
| `tasks.json` (`records.file`) | gatehouse: atomic on every persisted task record change (queued, running, done cached or consumed, lost, cancelRequested, read), on startup restart marking only when something changed, and always on the stop flush; metadata only, capped by `records.maxRecords`. |
| `tokens.json` (`tokens.file`) | gatehouse token CLI `mint`, `rotate` and `revoke` atomic; gatehouse server last-used flush atomic at most once per 60 s per client and unconditionally at stop (creates an empty store if none exists); salted hashes and prefixes only. |
| `tokens.json.lock` | sibling store lock opened or created (`0600` on Unix) by every gatehouse token CLI write and every server last-used flush; persistent, never removed. |
| `tokens/local.token` (`tokens.shimFile`) or any `--out` path | gatehouse token CLI `mint` or `rotate --out`: atomic raw token plus newline, parent directories created; restored to the prior bytes or removed if the store save then fails. Removed by `token revoke` when the client is `tokens.shimClient`. Without `--out` the raw token is printed once on stdout and no file is written. |
| `blocklist.json` | webmoat blocklist CLI `enable` or `update`: atomic once when at least one feed succeeded; `disable`: rewritten atomically every time; never written by `run`. |
| `blocklists/<name>.txt` | `enable` or `update`: one atomic write per successful feed (full fetched text, 16 MiB cap); a failed feed leaves its prior text; `disable` leaves the text file on disk. |
| `webmoat-managed.json`, `gatehouse-managed.json` | installer `--no-autostart`: atomic `{"version":1,"mode":"managed"}`; plain install removes it; read by `ensure`. |
| `logs/webmoat-stdout.log`, `logs/webmoat-stderr.log`, `logs/gatehouse-stdout.log`, `logs/gatehouse-stderr.log` | created and appended by `ensure` as the detached child's stdout and stderr; deleted first when over 1 MiB (Logs). |
| installed executable and previous copies | install copies the executable when its bytes differ through a temp file and rename, renaming an existing target to the first free previous slot: `<binary>.previous`, then `.previous.2` to `.previous.9` (`.exe` suffix on Windows, such as `webmoat.previous.exe`); `remove` deletes them. |
| `bridge/webmoat.json`, `bridge/webmoat-container.json`, `bridge/gatehouse.json` | installer rewrites every install atomic (webmoat writes 2, gatehouse writes 1); read by the bridge; `webmoat-container.json` is also read by webmoat. |
| `config.json` | installer atomic only when absent; operator edits; the running binaries never rewrite it (the installer and operator own config writes, 02 and 03). |

### Startup entries and environment

- On Windows, plain install registers the scheduled task `<binary>-startup` through PowerShell (logon and five-minute repeat triggers running `<root>/<binary>.exe ensure --config <config>`), and sets the user environment variable `WEBMOAT_HOME` or `GATEHOUSE_HOME` when unset (warns when it names another root). Install `--no-autostart` and `remove` delete the task only when its action matches the installed exe and argument.
- On Linux, when `systemctl --user show-environment` answers, plain install writes `~/.config/systemd/user/<binary>-startup.service`, `<binary>-ensure.service` and `<binary>-ensure.timer` directly (not atomic), then reloads and enables them; with no user session it writes no unit, prints a warning and still starts once. `--no-autostart` and `remove` disable and delete the matching unit files.
- These entries live outside the root; the rest of the root is never touched by the startup registration.

## Container files

Inside the container `/run` is tmpfs, the root filesystem is read-only, `/spool/in` is a read-only bind and `/spool/out` a writable bind. Every tmpfs file is fresh per container and vanishes when the container is removed.

| path | written when |
|---|---|
| `/run/proxy.env` | `init-proxy-run` creates and truncates it as root and sets its mode; `init-proxy` writes the proxy lines once after reading `in/batch.json` (missing or unreadable batch exits 3 before the write and the wrapper halts); the Playwright service run scripts source it at start. |
| `/run/webmoat/heartbeat` | `entrypoint` creates `/run/webmoat` and writes the current epoch milliseconds immediately and every 2 s from an independent timer through waits, fetches and idle; read by `healthcheck`; never deleted by the scripts. |
| `/run/s6-linux-init-container-results/exitcode` | `init-proxy-run` writes the exit code when init-proxy fails; the s6 `entrypoint/finish` hook writes the entrypoint exit code on exit (when existing content is empty or `0`), then halts the supervision tree so the container exit status carries it. |
| `/spool/out/<task-id>.json` (with transient `.part`) | `entrypoint` writes each task result to `out/<task-id>.json.part` and renames it to `out/<task-id>.json`; one per task; an over-budget result is skipped with no file; never writes `in/` and never deletes spool files. |

No image script writes any other regular file. The service wrappers set `HOME=/tmp`, so any temp files the runtime or browser tools create stay in container-local scratch and vanish with the container.

## Temp writes

- `{name}.tmp-<pid>-<n>`: the `write_atomic` staging sibling of every atomic target above (phase lock rewrites, endpoint, config, definitions, managed marker, blocklist index and feed text, token store, shim token or `--out` file, tasks records, staged validation config). One process-local counter gives the suffix; the file is created new, written, synced and renamed over the target; removed on write or rename error.
- `.{lock-name}.tmp-<pid>-<n>`: `LockGuard` lock creation staging (for example `.webmoat.lock.tmp-1234-0`); hard-linked to the lock path and removed, with direct `create_new` as fallback and removal on write failure.
- `spool/in/batch.json.part`, `spool/in/<task-id>.json.part`, `spool/out/<task-id>.json.part`: spool request and result staging; each is renamed to its final name and removed on write error; the sweep removes leftover temp and partial entries from `in/` and `out/` at run start, after every batch and before a retry. `in/end` has no temp.
- `spool/in/.probe-<pid>`, `spool/out/.probe-<pid>`: empty writability probe files created and removed immediately by `layout_writable` in `run` startup and `check`.
- `<exe-name>.install-tmp-<pid>-<n>`: the installed executable's staging copy in the root (`webmoat.exe.install-tmp-...` on Windows); renamed to the installed executable when the copy succeeds, removed on failure with the prior copy restored to the target name.
- `webstack-install-validate-<pid>-<n>.json` plus its atomic temp sibling in the OS temp folder: the staged config written only when the config is absent during install plan validation; removed by a guard after validation; never in the root.

No other temp file exists in the code: no gatehouse spool, no per-request file in task handling, and no model call staging file.

## Per-event write counts

Counts name target-file writes; each atomic target write also stages the one temp sibling already listed, and log lines are named separately.

### webmoat run

| event | file writes |
|---|---|
| idle (no task, connection, reload or stop) | 0; no log line. |
| start and clean stop | `webmoat.lock` created, rewritten to `ready`, rewritten to `draining`, removed (3 writes); `webmoat.lock.guard` created or opened and kept; `endpoint.json` 1 write, then removed; one `.probe-<pid>` in `in/` and one in `out/` written and removed; log file created or appended, `ready` and `stopped` lines; sweep removes any leftover entries in `in/` and `out/`. |
| submit, get, cancel, status, reload | 0. A submit replay, cancel or status response stays in memory; reload swaps config, key and blocklist in memory. |
| batch attempt (normal) | sweep; `in/batch.json` 1 atomic write; `in/<task-id>.json` 1 atomic write per task in the batch (`batch.maxTasks`, default 8); `in/end` 1 direct write; after the container ends, sweep removes every entry in `in/` and `out/`. Logs: 1 `batch`, 1 `task` per completed task, 1 `screen` per screened ok source, model failure warning lines, 1 `egress` per egress connection or denial. Each `out/<task-id>.json` is written by the container. |
| stop before container is ready | requests already written; `in/end` 1 direct write, container abort, then sweep removes the spool entries. |
| retry after a container died mid-batch | sweep, then a fresh request set for the retry attempt (1 `in/batch.json`, 1 per retried task, 1 `in/end`); logs as a batch attempt. |
| `blocklist enable` or `update` | 1 `blocklists/<name>.txt` per successful feed, then 1 `blocklist.json` when at least one feed succeeded; a failed feed with prior text kept writes nothing; a fresh failure with no successful feed saves no index; the best-effort reload is HTTP only. |
| `blocklist disable` | 1 `blocklist.json` rewrite always; feed text files stay on disk. `providers`, `status`: 0. `check`: only the two `.probe-<pid>` transient writes. |
| `ensure` | 0 under the managed marker or a live lock; otherwise creates `logs/` if missing, deletes `logs/webmoat-stdout.log` or `logs/webmoat-stderr.log` when over 1 MiB, opens both append or create for the detached child, and the child `run` follows the rows above. |

### gatehouse run

| event | file writes |
|---|---|
| idle (no MCP request, task, reload or stop) | 0; no log line. |
| start and clean stop | `gatehouse.lock` created, rewritten to `ready`, rewritten to `draining`, removed (3 writes); `gatehouse.lock.guard` created or opened and kept; `endpoint.json` 1 write, then removed; startup restart marking writes `tasks.json` once only when queued or running records or unread done records became lost; stop `flush_records` writes `tasks.json` once always (creating the file if absent); stop last-used flush writes `tokens.json` once always (creating an empty store if absent) and opens `tokens.json.lock`; log file created or appended, `ready` and `stopped` lines. |
| authenticated `/mcp` request | 0 task files for initialize, list and other non-task calls. Every served request updates its client's last-used stamp in memory; `tokens.json` is rewritten once when 60 s have elapsed since that client's gate was created or last flushed, and at most once per 60 s per client while requests continue; `tokens.json.lock` is opened on each flush. |
| `ask` answered inline | 3 `tasks.json` writes: queued record, running after forward accepts, done with read true on completion; 1 `task` log line on completion. Invalid arguments: 0. Accepted then refused `host_denied` or busy: 2 writes (queued, then done with read true). Queued then submit transport, auth or forward failure: 2 writes (queued, then lost). Wait deadline expires while running: 2 writes so far, then the background poll adds 1 when it caches done and a later result consume adds 1. |
| `result` | consume cached done: 1 `tasks.json` write (read true); poll directly to done: 1 write (done, read true); running, unknown, foreign or already consumed: 0; a lost or retention transition: 1 write when the state changes; an evicted unread done record: 1 write. |
| background poll | done: 1 `tasks.json` write (done, read false cached) and 1 `task` log line; task not found or bound expired: 1 write (lost); each running poll: 0. |
| cancel | done record: 2 `tasks.json` writes (done cached unread, then cancelRequested); pending or running: 1 write (cancelRequested); not found: 1 write (lost); conflict or transport failure: 0; a later result consume adds 1. |
| `token mint`, `rotate`, `revoke` | 1 `tokens.json` atomic write and `tokens.json.lock` opened or created; `--out` adds 1 token file write plus parent directories if needed (restored or removed if the store save fails); revoking the shim client removes the shim token file when present; `--dry-run`, `list` and `status`: 0. |
| `mcp` shim | 0 writes; stdout carries protocol messages only; config and shim token are re-read on every line and again before the one 401 retry. |
| `/v1/reload` and `reload` CLI | 0 file writes; config and token store are re-read and swapped in memory. |

### Container

| event | file writes |
|---|---|
| start | `init-proxy-run` creates and truncates `/run/proxy.env` (1); `init-proxy` writes `/run/proxy.env` (1); `entrypoint` writes `/run/webmoat/heartbeat` (1); the finish hook writes the exit code file when the entrypoint exits. A failed init-proxy writes the exit code file instead and skips the rest of the start. |
| every 2 s while entrypoint runs | 1 write of `/run/webmoat/heartbeat`, through waits, fetches and idle; no spool writes while idle. |
| per task | `out/<task-id>.json.part` written and renamed to `out/<task-id>.json` (1 target and 1 transient part per task); an over-budget result is skipped with no write; each URL adds 0 writes. Never writes `in/` and never deletes spool files. |
| healthcheck and Playwright service wrappers | 0 script writes; healthcheck reads the heartbeat and spool directory and opens TCP connects; each run wrapper sources `/run/proxy.env` and starts the service. |

### install, --no-autostart and remove

- Dry run: 0 writes, no stop, no start.
- Plain install: creates missing root and subdirectories; when config is absent, stages the validation copy in the OS temp folder and removes it after validation; stops a live instance (its stop writes above); copies the executable only when its bytes differ (1 temp, 1 rename to target, plus 1 rename of an existing target to the first free previous slot); writes `config.json` once when absent (1 atomic write); rewrites definitions (webmoat 2, gatehouse 1 atomic writes); removes a managed marker if present; registers the startup entries; runs `ensure` to start the service.
- `--no-autostart`: removes startup entries, writes the managed marker once atomic, starts none.
- `remove`: stops the verified live instance, removes matching startup entries, deletes the installed executable and matching previous copies; keeps config, definitions, tokens, tasks, logs, spool, blocklists and the managed marker.

## Logs and reporting

- The logger opens the configured `logging.file` create and append before the lock on each `run`; a config failure before the logger creates no log file. Each line is UTC timestamp, level, fixed message and `key=value` fields whose values have whitespace and `=` replaced by `_`. A fresh root gets an empty log file at run start even when no line is written.
- Rotation happens when a new line would push a non-empty log past `logging.maxBytes` (default 5242880, range 1048576 to 33554432): remove `<log>.1`, rename the current log to `<log>.1`, reopen a fresh current log. Only one rotated copy is kept. A failed log write never stops the process.
- `ensure` logs are not written by the logger: `logs/<binary>-stdout.log` and `logs/<binary>-stderr.log` are opened create and append and redirect the detached child; before opening, each is removed when it exceeds 1 MiB (deletion, no rotated copy).
- Log lines carry ids, client names, host names, ports, counts, byte sizes, durations, status and outcome codes, reasons and the screen content digest beside its byte and timing counts. They never carry page text, hidden text, query text, model reply content, raw tokens, key values, feed text or received and expected body hashes from a hash mismatch (08 section 3).
- A background forward poll failure logs at most once per 60 s per task with the skipped count in `suppressed`; a direct ask, result or cancel forward failure logs its warning on that call. Success paths log nothing beyond the ready and stopped lines, the webmoat batch, task, screen and egress lines, and the gatehouse task completion line.

## Files only read

- webmoat reads `config.json` at run start, reload, check and status; the model key named by `model.key` (an env variable or a file under the config directory, template `keys/model.key`, owner-only `0600` on Unix, at most 1 MiB) at run start, reload, check and status; the container definition `container.definition` (default `bridge/webmoat-container.json`) at run start for standalone commands or bridged repair command and timeout, and for check and the status probe; and `blocklist.json` with each `blocklists/<file>` it names at run start and reload. It never writes those files.
- webmoat reads the bridge endpoint discovery file passed by `--bridge-endpoint` before every demand, release and status call, with one retry per call; the bridge writes it. It reads container results at `spool/out/<task-id>.json` only (never `.part`; symlinks, special files and oversize or malformed results are refused). `status` reads config, lock, endpoint, log tail, spool entries and residue, and runs the declared container probe; `stop` and `reload` read the lock and endpoint and re-read the endpoint once on a 401 before one retry; `cancel` reads the lock and endpoint and posts once.
- gatehouse reads `config.json` at run start, reload, check, status, shim startup and every shim line, and every token CLI call; `tokens.json` at run start, reload, check, status, token CLI calls and under the store lock before each last-used merge; the shim token file at shim startup, every shim line and the 401 reload, and in check, status and token status; `tasks.json` at run start, check and status; and the webmoat endpoint file at `forward.webmoatEndpoint` for pid and port only before every forward submit, get and cancel (re-read on retry) and for the status reachability check. It never reads the webmoat control token.
- The container reads `/spool/in/batch.json` (`init-proxy` reads `tag`; `entrypoint` reads `perFileBytes`), lists `/spool/in/*.json` other than `batch.json` sorted by mtime with filename tie-break to read each task (`taskId`, `engine`, `urls`, `maxBytes`, `deadlineAt`), and waits on `/spool/in/end` existence. The Playwright service wrappers source `/run/proxy.env`; `init-proxy-run` reads `/run/s6/container_environment/*` to export the recorded container environment; `healthcheck` reads `/run/webmoat/heartbeat`; the finish hook reads any existing exit code before writing.
- The installers read the executable beside themselves, existing config and definitions for validation, and the startup entries they match before delete; `remove` reads the root's previous-copy names. The bridge reads `bridge/webmoat.json`, `bridge/webmoat-container.json` and `bridge/gatehouse.json`; gatehouse itself reads none of the bridge definitions.

## Not written

- Gatehouse never writes task content: `tasks.json` carries metadata only (task id, client id, state, outcome, reason, timestamps, cancelRequested, read). Query, URLs, page text, hidden text, model reply and the delivered record stay in memory (the result cache is memory-only) and in loopback messages and the MCP reply. webmoat's only task content on disk is the spool exchange itself: `in/batch.json` and `in/<task-id>.json` (query, URLs, engine, caps, deadline) and the container-written `out/<task-id>.json` (page bodies and hidden entries), swept at run start and after every batch.
- Raw bearer tokens never enter `tokens.json`, which holds a salted SHA-256 hash and a prefix per client. The raw token is printed once by the token CLI on stdout, or written only to the operator-named `--out` file (the default shim file `tokens/local.token` when the operator names it); `tokens/local.token` is not created automatically. Model key values are never written by webmoat; only the env or key file the operator supplies is read. webmoat's per-process control token exists only in `endpoint.json` for the process lifetime; gatehouse reads only pid and port of that file and the bridge reads only pid and presence (02, 03).
- No hash files, persisted digest state or config-carried hashes exist; `bodyHash` values are computed in memory per transfer (08). The screen metrics log line carries a content digest beside byte and timing counts (02 section 12).
- No host network state is written: no routes, portproxy rows, firewall rules, DNS records and no elevation. The container writes no host path outside the mounted `out/` spool and no tmpfs file persists after it is removed.
- webmoat has no state file: queue, batch snapshot, screen counters and completed records are memory-only and lost on restart; the spool is swept at run start. Gatehouse's result cache is memory-only; its records file is metadata only and capped.
- The container never writes `/spool/in` (read-only bind) and never deletes request or result files; the end marker is webmoat's write.

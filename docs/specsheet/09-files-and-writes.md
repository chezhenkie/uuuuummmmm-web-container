# 09-files-and-writes.md - files and writes

## Header and principle

Scope: every file webmoat, gatehouse and container image scripts create, rewrite, append, remove or stage as temp; where it lives, when it is written and how often; files only read; per-event write counts. Status: built state for the fetch-only stack. Target artifact and session stores will be added to this inventory by the explicitly approved rebuild spec before implementation.

webmoat and gatehouse running processes write regular files only in their root folder. The container writes only tmpfs files under `/run`, results through mounted `out/`, and container-local scratch under tmpfs (`HOME=/tmp`), which vanishes with the container. Outside the root, installers write only OS startup entries, the Windows user environment variable when unset and one transient validation config in OS temp; gatehouse token CLI writes the operator-named `--out` path. Nothing writes another project's folder.

Atomic state writes use `webstack-core` `write_atomic`: create-new sibling `{name}.tmp-<pid>-<n>`, owner-only `0600` on Unix, write and sync, rename over target, sync parent on Unix; failure removes temp and leaves target. Leftover temps count as `root residue=N` (`*.tmp-*` or `*.part`). Lock acquisition stages `.{lock-name}.tmp-<pid>-<n>`, hard-links to lock path and removes temp, with direct `create_new` fallback; each root keeps persistent zero-byte `<lock-name>.guard` opened and locked on every acquire and never removed. Phase rewrites use atomic sibling form. Spool requests stage through `.part` and rename; end marker is direct empty write;
container results stage through `.part` and rename. One sweep removes every entry under `spool/in` and `spool/out` at run start, after every batch and before retry. Layout writability probes with transient `.probe-<pid>` in each spool directory at run start and check. An idle process writes nothing; webmoat has no state file.

## Files written (current built stack)

| File | Written when |
|---|---|
| `webmoat.lock`, `gatehouse.lock` | `run` acquire create at start, atomic rewrite on phase changes (`ready`, `draining`), remove on exit when pid matches; dead-pid or other-image lock replaced once |
| `webmoat.lock.guard`, `gatehouse.lock.guard` | created or opened and locked on every lock acquire; persistent zero-byte sibling, never removed |
| `endpoint.json` | each `run` atomic write after control bind before ready; removed on stop |
| `webmoat.log`, `gatehouse.log` (`logging.file`) | created and appended at run start before lock; ready/stopped/batch/task/screen (prompt defense)/egress/error lines; rotated to `.1` at `logging.maxBytes` |
| `spool/in/batch.json` | per batch attempt before container start, atomic, at most 1 KiB, swept |
| `spool/in/<task-id>.json` | per task in batch before container start, atomic, at most 32 KiB, swept |
| `spool/in/end` | empty end marker written directly at normal batch end or stop/abort; swept |
| `tasks.json` (`records.file`) | gatehouse atomic on persisted task transitions (queued, running, done cached/consumed, lost, cancelRequested, read), startup restart marking and stop flush; metadata only, capped by `records.maxRecords` |
| `tokens.json` (`tokens.file`) | token CLI `mint`, `rotate`, `revoke` atomic; server last-used flush at most once per 60 s per client and at stop (creates empty store if none); salted hashes and prefixes only |
| `tokens.json.lock` | sibling store lock created or opened by token CLI writes and server last-used flush; persistent, never removed |
| `tokens/local.token` (`tokens.shimFile`) or `--out` | token CLI `mint`/`rotate --out`: atomic raw token plus newline, parent dirs created; restored or removed if store save fails; revoke removes for shim client; without `--out` raw token prints once on stdout only |
| `blocklist.json` | ad and malware blocker CLI `enable`/`update` atomic once when at least one feed succeeded; `disable` rewritten atomically; never written by `run` |
| `blocklists/<name>.txt` | ad and malware blocker `enable`/`update` one atomic write per successful feed (full text, 16 MiB cap); failed feed leaves prior text; disable leaves file on disk |
| `webmoat-managed.json`, `gatehouse-managed.json` | installer `--no-autostart` atomic `{"version":1,"mode":"managed"}`; plain install removes it; read by `ensure` |
| `logs/<binary>-stdout.log`, `logs/<binary>-stderr.log` | `ensure` creates/appends as detached child output; deleted first when over 1 MiB |
| installed executable and previous copies | install copies when bytes differ via temp then rename, renaming existing target to `<binary>.previous`, `.previous.2` to `.previous.9`; remove deletes them |
| `bridge/webmoat.json`, `bridge/webmoat-container.json`, `bridge/gatehouse.json` | installer rewrites every install atomic; read by bridge; container definition also read by webmoat |
| `config.json` | installer atomic only when absent; operator edits; running binaries never rewrite it |

Startup entries: on Windows plain install registers scheduled task `<binary>-startup` (logon and five-minute repeat running `<root>/<binary>.exe ensure --config <config>`) and sets user env `WEBMOAT_HOME`/`GATEHOUSE_HOME` when unset; `--no-autostart` and remove delete task only when action matches installed exe/argument. On Linux with user systemd session, install writes `~/.config/systemd/user/<binary>-startup.service`, `<binary>-ensure.service` and `<binary>-ensure.timer`, reloads and enables them; no session warns and starts once; remove disables and deletes matching units. These entries live outside root; no other root files are touched by startup registration.

## Container files (current built stack)

Inside the container `/run` is tmpfs, root read-only, `/spool/in` read-only bind, `/spool/out` writable bind; every tmpfs file is fresh per container and vanishes on removal.

| Path | Written when |
|---|---|
| `/run/proxy.env` | `init-proxy-run` creates/truncates as root and sets mode; `init-proxy` writes proxy lines once after reading `in/batch.json`; Playwright service run scripts source it at start |
| `/run/webmoat/heartbeat` | entrypoint creates `/run/webmoat` and writes epoch milliseconds immediately and every 2 s from independent timer through waits/fetches/idle; read by healthcheck; never deleted |
| `/run/s6-linux-init-container-results/exitcode` | `init-proxy-run` on init-proxy failure; s6 finish hook on entrypoint exit, then halts supervision so exit status carries it |
| `/spool/out/<task-id>.json` plus `.part` | entrypoint writes `.part` then renames; one per task; over-budget result skipped with no file; never writes `in/` or deletes spool files |

Service wrappers set `HOME=/tmp` so runtime/browser scratch stays in container-local tmpfs; no other regular file is written by image scripts.

## Temp writes

- `{name}.tmp-<pid>-<n>`: atomic staging sibling for every atomic target above; one process-local counter; created new, written, synced, renamed; removed on write or rename error.
- `.{lock-name}.tmp-<pid>-<n>`: lock creation staging sibling (e.g. `.webmoat.lock.tmp-1234-0`); hard-linked to lock path then removed, direct `create_new` fallback; removed on write failure.
- `spool/in/batch.json.part`, `spool/in/<task-id>.json.part`, `spool/out/<task-id>.json.part`: spool staging, renamed and on error removed; sweep removes leftover temp/partial at run start, after batch and before retry; `in/end` has no temp.
- `spool/in/.probe-<pid>`, `spool/out/.probe-<pid>`: empty writability probes created/removed by `layout_writable` at run start and check.
- `<exe-name>.install-tmp-<pid>-<n>`: installed executable staging copy; renamed on success, removed on failure with prior copy restored.
- `webstack-install-validate-<pid>-<n>.json` plus atomic temp sibling in OS temp folder: staged config only when config absent during install plan validation; removed by guard after validation; never in root.

## Per-event write counts

Counts name target-file writes; each atomic target also stages its one temp sibling listed above; log lines are named separately. Full built rows: idle 0 writes and no log line. Start and clean stop: lock created, rewritten ready, rewritten draining, removed; guard created/opened; endpoint 1 write then removed; one probe in each spool dir; log created/appended with ready and stopped; sweep leftover spool. Submit/get/cancel/status/reload: 0.

Normal batch attempt: sweep; `in/batch.json` 1 atomic; `in/<task-id>.json` 1 atomic per task; `in/end` 1 direct; after container ends sweep removes every entry in both spool dirs; logs 1 batch, 1 task per completed task, 1 screen log line per screened ok source, model failure warnings, 1 egress per connection or denial; each `out/<task-id>.json` written by container. Retry after container died mid-batch: sweep then fresh request set and logs as batch attempt. Stop before container ready: `in/end` direct, abort, sweep. Ad and malware blocker enable/update: 1 feed file per successful feed then 1 index when at least one succeeded; failed feed with prior text writes nothing; fresh failure saves nothing. Ad and malware blocker disable:
index rewrite always; feed files stay. Ensure: 0 under managed marker or live lock; otherwise creates logs if missing, deletes logs over 1 MiB, opens append/create for detached child; child run follows rows above.

Gatehouse run: idle 0 writes. Start/stop: lock writes/removal; guard; endpoint 1 write/remove; startup restart marking writes `tasks.json` once only when queued/running/unread became lost; stop `flush_records` writes `tasks.json` once always; stop last-used flush writes `tokens.json` once always (creating empty store if absent) and opens lock; log ready/stopped. Authenticated non-task `/mcp` requests: 0 task files; last-used stamp rewritten when 60 s elapsed since last flush, at most once per 60 s per client. `ask` inline answered: 3 `tasks.json` writes (queued, running accepted, done read); invalid arguments 0; accepted then refused host_denied or busy 2 (queued, done read);
queued then forward failure 2 (queued, lost); wait deadline while running 2 then background poll adds 1 caching done and later result consume adds 1. `result`: consume cached done 1 write; poll directly to done 1; running/unknown/foreign/already consumed 0; lost or retention transition 1 when state changes; evicted unread done 1. Background poll done: 1 write (done cached unread) and task log line; not found/expired 1 (lost); each running poll 0. Cancel: done record 2 writes (done cached unread, cancelRequested); pending/running 1; not found 1 (lost); conflict/transport failure 0; later consume adds 1. Token commands: 1 `tokens.json` atomic plus lock;
`--out` adds 1 token file write plus parent dirs (restored/removed if store save fails); revoking shim client removes shim file; dry-run/list/status 0. Shim: 0 writes; stdout protocol only; config/token re-read per line and before 401 retry. Reload: 0 file writes; config and store swapped in memory.

Container: start writes `/run/proxy.env` twice (wrapper and init-proxy), heartbeat once, finish hook exitcode when exiting; every 2 s while entrypoint runs 1 heartbeat write; per task one `.part` then renamed target result; over-budget result skipped with no write; each URL adds 0 writes; never writes `in/`; healthcheck and service wrappers 0 script writes.

Install, `--no-autostart`, remove: dry run 0 writes and no stop/start. Plain install creates missing root/subdirs, stages validation config only when config absent, stops live instance if any, copies executable only when bytes differ (temp, rename target, optional rename existing to previous), writes config once when absent, rewrites definitions (webmoat 2, gatehouse 1), removes managed marker if present, registers startup entries and runs ensure. `--no-autostart` removes startup entries, writes managed marker once atomic, starts none.
Remove stops verified live instance, removes matching startup entries, deletes installed executable and matching previous copies; it keeps config, definitions, tokens, tasks, logs, spool, ad and malware blocker feeds and managed marker.

## Logs and reporting

Logger opens configured `logging.file` create/append before lock on each `run`; config failure before logger creates no log file. Each line is UTC timestamp, level, fixed message and `key=value` fields with whitespace and `=` replaced by `_`. Fresh root gets empty log at run start. Rotation happens when a new line would push non-empty log past `logging.maxBytes` (default 5242880, range 1048576-33554432): remove `<log>.1`, rename current to `<log>.1`, reopen fresh current; only one rotated copy. Failed log write never stops process.
`ensure` logs are not logger-written: `logs/<binary>-stdout.log` and `-stderr.log` are opened create/append and redirect detached child, deleted first when over 1 MiB.

Log lines carry ids, client names, host names, ports, counts, byte sizes, durations, status/outcome codes, reasons and screen content digest beside byte and timing counts. They never carry page text, hidden text, query text, model reply content, raw tokens, key values, feed text or received/expected body hashes from hash mismatch. A background forward poll failure logs at most once per 60 s per task with `suppressed` count; direct ask/result/cancel failure logs warning on that call. Success paths log only ready/stopped, webmoat batch/task/screen/egress lines and gatehouse task completion.

## Files only read

- webmoat reads `config.json` at run start, reload, check, status; model key named by `model.key` (env or file under config dir, template `keys/model.key`, owner-only 0600 on Unix, at most 1 MiB) at run start, reload, check, status; container definition (`container.definition`, default `bridge/webmoat-container.json`) at run start for standalone commands or bridged repair command/timeout, check and status probe; `blocklist.json` and each `blocklists/<file>` at run start and reload. It never writes those files.
- webmoat reads bridge endpoint discovery file passed by `--bridge-endpoint` before every demand/release/status call with one retry; container results at `spool/out/<task-id>.json` only (never `.part`; symlinks, special files, oversize or malformed results refused); status reads config, lock, endpoint, log tail, spool entries/residue and runs declared container probe; stop/reload read lock and endpoint and re-read endpoint once on 401 before retry; cancel reads lock and endpoint and posts once.
- gatehouse reads `config.json` at run start, reload, check, status, shim startup and every shim line, every token CLI call; `tokens.json` at run start, reload, check, status, token CLI calls and under store lock before each last-used merge; shim token file at shim startup, every shim line, 401 reload, check, status, token status; `tasks.json` at run start, check, status; webmoat endpoint file at `forward.webmoatEndpoint` for pid/port only before every forward submit/get/cancel (re-read on retry) and status reachability check. It never reads webmoat control token.
- Container reads `/spool/in/batch.json` (`init-proxy` reads `tag`; entrypoint reads `perFileBytes`), lists `/spool/in/*.json` other than batch sorted by mtime then filename (`taskId`, `engine`, `urls`, `maxBytes`, `deadlineAt`), waits on `/spool/in/end`; Playwright wrappers source `/run/proxy.env`; `init-proxy-run` reads `/run/s6/container_environment/*`; healthcheck reads `/run/webmoat/heartbeat`; finish hook reads existing exit code before writing.
- Installers read executable beside themselves, existing config/definitions for validation, and startup entries they match before delete; remove reads previous-copy names. Bridge reads `bridge/webmoat.json`, `bridge/webmoat-container.json` and `bridge/gatehouse.json`; gatehouse reads none of them.

## Not written

- Gatehouse never writes task content: `tasks.json` carries metadata only (task id, client id, state, outcome, reason, timestamps, cancelRequested, read). Query, URLs, page text, hidden text, model reply and delivered record stay in memory (result cache memory-only) and in loopback messages/MCP reply. webmoat's only task content on disk is spool exchange: `in/batch.json`, `in/<task-id>.json` and container-written `out/<task-id>.json`, swept at run start and after every batch.
- Raw bearer tokens never enter `tokens.json` (salted SHA-256 hash and prefix only). Raw token prints once by token CLI or writes only to operator-named `--out` file (default shim file when named); `tokens/local.token` is not created automatically. Model key values never written by webmoat; only operator-supplied env/key file read. webmoat per-process control token exists only in `endpoint.json` for process lifetime; gatehouse reads only pid/port and bridge only pid/presence.
- No hash files, persisted digest state or config-carried hashes exist; `bodyHash` values computed in memory per transfer. Screen metrics log line carries content digest beside byte/timing counts.
- No host network state is written: no routes, portproxy rows, firewall rules, DNS records and no elevation. Container writes no host path outside mounted `out/` spool and no tmpfs persists after removal.
- webmoat has no state file: queue, batch snapshot, screen counters and completed records are memory-only and lost on restart; spool swept at run start. Gatehouse result cache is memory-only; records file metadata only and capped. Container never writes `/spool/in` and never deletes request or result files; end marker is webmoat's write.

## Target additions

The rebuilt container and host stores must add explicit entries for any artifact or session paths created by the full Firecrawl stack and bundled Playwright control: where screenshots, PDFs, downloads, traces, HAR, video and session profiles live inside the container tmpfs or host spool, caps, TTL and cleanup, and per-event write counts. Those paths cannot be introduced until the explicitly approved architecture plan defines them; this document remains the current built inventory.

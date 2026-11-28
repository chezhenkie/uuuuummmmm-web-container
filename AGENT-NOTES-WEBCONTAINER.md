# Agent-facing web service: decisions 2026-11-28

Status: decision record for the service above webmoat. It supersedes the raw session notes of the same date. `unified-internet-container.md` remains normative; the accepted items are folded into it. Cross-project answers come from the bridge and ntfy reviews of 2026-11-28. The stable sync copy is `AGENT-NOTES-WEBCONTAINER.md`; the private repo is https://github.com/chezhenkie/uuuuummmmm-web-container.

## Scope and chain

The service is the agent-facing daemon, placeholder `web-agent`, above webmoat. It owns the MCP surface, admission, client tokens, task records and the client-facing result. It holds no browser, no web credential and no screen.

Chain: agent to daemon (MCP) to web role (wake and forward) to webmoat to browser container. The bridge supervises webmoat and the container, keeps the web role and the daemon resident, and has no user-facing listener. The daemon never calls the bridge directly; the web role is the only wake door and the only task forwarder.

Standalone is the same stack without the bridge or the web role: the daemon calls webmoat over loopback, webmoat owns the container, and the OS service manager or the ensure watchdog starts the processes. Both shapes are permanent; the shape is install state, not a runtime mode.

The relationship is two-way. The bridge owns lifecycle: start, stop, health, TTL and restart. webmoat owns the batch: intake, release, retry and screening. Each reads the other's status: the bridge reads webmoat's lock and status command; webmoat reads the bridge record for phase, deadline, reason and retries. Where they differ, the bridge's process and container observation wins for liveness; webmoat's status wins for batch and queue state. The definition is the install-time contract; runtime state travels on the status channels.

## Accepted

### 1. Entry and residency

- In bridged mode the daemon is a bridge child, kept resident across dormancy beside the web role. In standalone it runs under its own service manager with the same binary and status. It serves MCP Streamable HTTP to local and remote clients and authenticates each client.
- The web role remains the browser entry and the only wake door. The daemon calls the web role for a wake and for task forwarding; it never calls the bridge.
- The bridge spec must say two children stay resident and narrow the listener rule to browser-facing: the web role is the only browser-facing listener, the daemon is the MCP entry, and the bridge has no listener.
- The daemon has no TTL (`idle_after: null`), no dependency on the web role (it retries), and restart limits with backoff. The lock is the readiness source; the status command is display.
- The client is sandboxed and tool-less: only the MCP transport, no shell, browser, resolver or key. The no-capability claim holds; the screen is the second layer.

### 2. Wake and call shape

- The bridge adds a `wake` action, distinct from operator start and from demand. It starts the service and dependencies in order, does not reset the crash budget, and returns phase with a readiness deadline. A repeated wake returns the phase. Held or exhausted passes to the web role, the daemon and the MCP error.
- The web role does not hold the HTTP call through the wake; it returns 202 with a task id. Maximum wake time is the dependency ready timeouts plus webmoat's 10 s ready timeout.
- `ask` starts a task and waits a bounded 60 s. It returns the record if done, otherwise the task id and state. `result` reads by task id. The stdio shim uses the same schema. Cancellation is a control-endpoint operation; a queued task is removed, a running task runs to its deadline.
- The 11 minute OpenCode execution timeout is not the queue budget; the task id path removes the dependency.

### 3. Task path and client identity

- The web role owns a local task-forwarding endpoint: transport, endpoint file, body caps, cancellation and task id. This is a new interface for `fotonfrontend-proj`; this project writes the envelope and the acceptance tests.
- The daemon passes the client id; the web role passes it to webmoat unchanged; the bridge never sees it. The web role forwards the task and the record without filtering or rewriting, so warnings and provenance survive.
- The envelope carries URLs or a query, engine, budget, deadline, output schema, client id and task id. The server clamps budget and deadline; the agent may set URLs or query and the engine. The exact field set is open in the daemon spec.
- The bridge sees no task data. The rule holds.

### 4. Queue and quotas

- One queue in webmoat, the batch former. The daemon admits, authenticates, tracks and forwards; it does not form batches and does not own a second queue.
- Per-client limits and quotas are webmoat's, keyed by the authenticated client id. The daemon maps the bearer token to the client id. Session ids are correlation only.
- Per-client host lists live in webmoat's config keyed by client id. The daemon never sends a host list. The container's own list remains the narrowest.
- Batch concurrency is serial in the first build; the entrypoint reads tasks in order. Parallel pages are a later change after memory measurements, and the wait budget assumes serial.

### 5. Result, screening and retention

- The record is a short answer, quotation-led, with source URLs from the allowlisted hosts, warnings and provenance attached by code, hard caps, and outcome codes (`answered`, `refused_screen`, `host_denied`, `busy`, `expired`, `failed`). The screened packet stays internal to webmoat and is not the agent-facing record.
- Results live in memory until read. Task records persist metadata only: client id, task id, state, timestamps, outcome. No question or answer content in logs or persistent state; a daemon restart drops unread results as a typed loss.
- The daemon validates shape, size and ids only. webmoat screens and attaches warnings; the daemon never re-screens, never rejects a secret-shaped string and never applies a host list.

### 6. Page scripts

- Scripts run inside the container, no per-task switch. Capture after network idle under a hard page cap; the screen sees the post-script DOM. The container is the boundary.

### 7. Container lifecycle

- One container per batch. In bridged mode the bridge runs `podman run --replace` only at the demand edge, guarded by the ownership record; a repeated demand or an operator start while active returns the phase and replaces nothing. In standalone mode webmoat runs the same command at the same edge; see section 8.
- The definition carries image digest, name, spool mount, network, proxy environment and limits; no secret and no host list. The spool path is in the definition, not the demand. The bridge runs the declared commands and implements no podman API.
- Readiness is `podman inspect --format '{{.State.Health.Status}}'` equals `healthy`; a missing container maps to absent. Provisional timing: interval 5 s, timeout 2 s, start period 10 s, retries 3, `readyTimeoutMs` 15000. The image's HEALTHCHECK checks a tmpfs heartbeat and `/spool/in`, no render.
- Release sequence: webmoat writes the end marker and calls release. The bridge stops accepting demands, starts a 10 s deadline, waits for the exit, then reads the code and runs `podman rm --ignore`. Normal path: the entrypoint drains and exits 0; this is `remove`, not `stop`.
- Fallback: if the container is still running after the wait, or the maximum lifetime expires, the bridge runs `podman rm --force --ignore`, which kills and removes it, and records the reason as forced. webmoat treats a forced release as the batch ending, not as a failure.
- Every container end is an `exited` record with `exitCode`, `exitedAt` and `forced`. The bridge never records a container end as `failed`; exit 0 is a normal drain, not a success verdict. A forced release, expiry or abandoned batch carries reason `forced` or `release` with `forced: true`; 137 and 143 are forced. `failed` is reserved for a start, readiness or restart-budget failure before a batch runs. webmoat maps the batch outcome. The bridge removes the container, suppresses restart and never restarts a delegated service. Poll 5 s.
- Mid-task death: record, remove, reason exit; webmoat fails the unfinished tasks and may demand once on a fresh container.
- The release guard accepts the owning instance only; a foreign instance gets duplicate and no stop. After a webmoat restart, the bridge marks the record unowned once the old pid and started are dead and allows cleanup; the 15 minute maximum is the backstop, not the cleanup path.

### 8. Hybrid ownership, standalone, packaging and status

- The stack ships in both modes. Standalone is first-class, not a fallback: one binary, one config root, one container definition, and the same policy.
- Bridged mode: the bridge owns the container. It runs the start and stop commands, the health probe and the exit record. webmoat does not call podman, except the last-resort repair when the bridge is unreachable; it releases before the next demand.
- Standalone mode: webmoat owns the container. It runs the same definition and applies the same batch cap, maximum, probe and stop policy. There is no bridge record and no demand. The last-resort clause is bridged-only.
- In standalone the daemon calls webmoat's local task endpoint directly over loopback; the web role forwarder is bridged-only. The same task envelope and result record apply.
- Never both. One owner at a time. A mode switch stops the batch, lets the container exit or forces it, clears the record, and starts the other owner; no adoption and no live handover. A standalone instance is outside bridge ownership; the bridge reports it unowned and does not adopt.
- Restart path: either the OS service manager restarts the process, or the five minute `ensure` watchdog from the relay pattern. Never both. The watchdog only starts the process and waits for the lock; it owns no TTL, no stop and no container.
- Install: root under the profile with an environment override, binary placement, previous-copy swap, config write-once, `--no-autostart` for bridge-managed install, one marker per app root, remove keeps config, tokens and state. Windows tasks and Linux user units follow the relay pattern.
- Status: plain text, fixed order, exit 0 always. Lock with pid, `started` written at acquisition within the contract's 30 s tolerance, and phase; the bridge reads the lock for readiness, with `staleAfterMs` 5000, and runs the status command off the loop for display. The JSON status file in the earlier contract draft is not adopted.
- Rows for webmoat: binary, podman binary, podman machine, container present, container health, listener bound, spool mounted, bridge endpoint, tasks pending, root clean.
- Rows for the daemon: binary, lock, web role endpoint, queue depth, clients, last task, root clean.
- Local control endpoint: 127.0.0.1:0, endpoint file with pid, port and per-process token, one request per connection, 8 KiB head, 16 KiB body. The bridge never reads it; it is for the CLI. The lock's `create_new` rejects a duplicate before the endpoint exists; the second run logs the pid and exits 4. The network MCP listener is separate, fixed port, per-client tokens; it is not the endpoint file.

### 9. Tokens and MCP surface

- Per-client bearer tokens for the daemon. Minted at install or by a CLI, printed once, stored hashed with owner-only permissions, atomic replace, revoked by deleting the entry. The ntfy file rules copy: owner-only, atomic, no secrets in argv or logs, prefix-only output. The bridge never reads them. The web role authenticates browser users separately.
- Network MCP Streamable HTTP for remote clients; a stdio shim, `web-agent mcp`, for local clients, spawned per directory like the relay's `mcp` and not supervised by the daemon. One tool schema, `ask` plus `result`. `pool` and `codemode` are OpenCode-version details, not normative.

### 10. Toolchain containers and naming

- Toolchain containers are bridge one-shot helpers, generic: full `podman run --rm` argv, image pinned by digest, network name, timeout, workspace mount, result directory and caps. The bridge runs the command, writes `exit.json` (code, signal, started, ended) plus `stdout.log` and `stderr.log`, each capped at 64 KiB, and cleans up. It does not interpret image or mount semantics. The daemon gets no runtime socket. If the bridge declines, the bridge spec says they are out of scope and this project drops the claim.
- Naming: drop `proxy` from the contract class. Use observed service and delegated service. Do not introduce `gate`. Rename the file to `service-control-contract.md`. webmoat is a delegated service for its container and an observed service for its own readiness.

### 11. Definitions and the bridge channel

- The web installer writes the bridge definitions. The bridge reads them and never generates or edits the podman command. The bridge is pointed at the directories by its own config; the installer does not write into the bridge's state.
- Confirmed locations: `<webmoat root>/bridge/webmoat.json` for the managed service, `<webmoat root>/bridge/webmoat-container.json` for the delegated container, and `<web-agent root>/bridge/web-agent.json` for the daemon. The app root follows the relay pattern, `%LOCALAPPDATA%` or the platform equivalent with an environment override.
- The bridge keys each definition by its `id` field, not the file name, and its config lists the directories. The installer writes only its own `bridge/` directory and prints the path; it does not edit the bridge config or bridge state. A duplicate id is refused at load.
- webmoat definition: id `webmoat`, kind managed, launch `webmoat run --config <root>/config.json --bridge-endpoint <state>/endpoint`, observe the status command, lock, log, `ready: lockPhase` and `staleAfterMs` 5000, demand `webmoat-container`, no dependencies, policy readyTimeout 10000, stopGrace 10000, restartLimit 2, `idleAfter` 60000.
- Container definition: id `webmoat-container`, kind delegated, start the full `podman run --replace` command, stop `podman rm --force --ignore`, probe the health command with expected `healthy` and a state read, no dependencies, policy maxLifetime 900000, readyTimeout 15000, stopGrace 10000, restartLimit 1.
- Daemon definition: id `web-agent`, kind managed, launch `web-agent run --config <root>/config.json`, observe the status command, lock with `ready: lockPhase` and `staleAfterMs` 5000, no dependencies, policy readyTimeout 5000, stopGrace 10000, restartLimit 2, `idleAfter` null.
- No definition carries a secret, a host list, a credential or task data. The runtime channel is separate: webmoat reports instance, phase, queue, container and last error; the bridge reports phase, deadline, reason and retries. The definition is not edited at runtime.

## Rejected

- A second queue in the daemon.
- Daemon-side content screening, secret-pattern filters or host-list checks.
- Persistent result content, or a result on disk without a TTL and an exception.
- A standalone TTL or stop supervisor that duplicates the bridge. A restart-only watchdog is accepted.
- `podman rm --force` as the trigger that ends a live batch without the exit wait.
- Per-client web role authorization. The daemon identifies the client; the web role is a transport hop.
- An ordinary coding agent as the default client. The client is sandboxed and tool-less; an ordinary agent is outside the supported profile.
- A resident daemon described as "not a listener" or a second wake door.

## Open

Settled with the ntfy records:
- Bridge definitions: the installer writes and prints `<root>/bridge/`; the operator runs `foton-bridge definitions add <path>`, which updates the config atomically and reloads. The installer never edits the bridge config; a duplicate id is refused at load. This closes the old registration item.
- Held-lock exit: 4, as this record already says. ntfy's sibling paragraph still says 2 and is the outlier.
- Managed shape: `install --no-autostart`, one marker per root, `ensure` prints `managed`, the bridge runs `run` directly, no adoption, and a marker or record mismatch is reported and settled by an install with the matching mode. An install runs with the bridge stopped. The podman machine starts before the first demand, by the bridge in bridged mode and by `ensure` or the unit pre-start standalone, with no step on Linux.
- Container exception: the bridged last-resort `podman stop` stays, because a batch must not outlive a dead bridge; the next bridge reconciles from podman state. It is the one deliberate divergence from ntfy, whose relay never touches its container.

Still open, with the ntfy reading as the proposal:

1. Process stop and task cancellation. Adopt ntfy's stop route: a `stop` verb over the loopback control endpoint, a small admin CLI, declared as `commands.stop`; 10 s grace, then group termination. The bridge contract declares no stop command for webmoat or web-agent today. Residual: the request shape, and how the daemon drains or drops unread results on stop. Cancellation stays separate: queued tasks are removed, running tasks go to deadline; the web role forwards the cancel.
2. Ready condition. ntfy separates ownership (pid, exe, started), dependent readiness (`phase=ready`) and health (heartbeat age). Define webmoat ready as listener bound, spool mounted and intake open, and web-agent ready as the MCP listener bound and the lock written. Residual: whether to add a heartbeat line for health or declare process liveness the only signal; the status command stays display-only.
3. Task envelope fields. Unchanged; ntfy has no analogue. The agent sets URLs or query and engine; the server clamps budget and deadline.
4. Binaries and install. Apply ntfy's role split: webmoat, web-agent, a deploy binary for install, remove and definitions, and an admin binary for stop, status and tokens. Residual: one deploy binary for both roots or one per service, since the bridge contract speaks of a web installer and a daemon installer; and whether token mint is a deploy or admin verb.
5. Token CLI. Adopt ntfy's auth rules: strict JSON, idempotent apply and status, dry-run, 0600 or root ACLs, atomic write, print the path or a prefix and never the secret, mint separate from rotate and revoke. The model differs: many hashed client entries, revoke by deleting the entry. Residual: the list and rotate verbs and their output.
6. Config secrets. Adopt ntfy's one-reference rule: one `{env:NAME}` or `{file:path}` per value, 1 MiB value and 8 MiB document caps, resolution against the config directory, and errors that name the key, path and limit but never the value. Model keys live in files outside the config.
7. Healthcheck and status timing. The image HEALTHCHECK checks the tmpfs heartbeat and `/spool/in`; fix its interval once the image exists. Declare the status command's internal bound and a larger bridge timeout, as ntfy does with 8 s health GET, 10 s per platform command and a 30 s timeout. Probe semantic state, never a port.
8. Web role forwarder. Deferred to `fotonfrontend-proj`; the envelope and the client id pass-through are its contract. The standalone direct path is the first build; the bridged daemon path waits for this.
9. Page capture. Unchanged: network-idle threshold, hard page cap, screenshot policy, engine switch.
10. Digest reproducibility. Unchanged until the image builds twice from the same pins.

## Cross-project record

Bridge accepted: drop `egress-proxy` and its dependency; health probe as a declared command; start `podman run --replace`; stop `podman rm --force --ignore`; exited record; standalone is outside the contract and the bridge owns the container only in bridged mode; helpers generic; mount in the definition; loopback trust; wake action; two kept children; daemon definition accepted in the contract. Exit mapping accepted as the exited record with `exitCode`, `exitedAt` and `forced`, with webmoat mapping the batch outcome; the bridge's release deadline and 10 s wait accepted; the unowned-after-restart cleanup accepted in the contract, which marks a dead owner's record unowned and lets the new instance release and remove it. The contract now matches this note: plain-text status command with the lock, `stopGrace` 10000 and launch `run --config ... --bridge-endpoint`. The ntfy record's web-container sibling paragraph now matches on plain status, `staleAfterMs` 5000 and the 10 s grace; it still says the web stack exits 2 on a held lock, against this record's 4. B1 choice: option 1, the daemon is a bridge child with a remote MCP listener and the web role stays the browser entry and wake door. Naming: contract renamed to the service control contract, no `gate`. Definitions: the web installer writes them under the app root's `bridge/` directory, keyed by id; the bridge config lists the directories, a duplicate id is refused at load, and the bridge never generates the podman command. The relationship is two-way: the bridge owns lifecycle, webmoat owns the batch, and each reads the other's status. The bridge agent note is marked superseded.

ntfy reusable: `run`/`ensure`/`status`; root with environment override; lock; endpoint file; install and remove; previous swap; config write-once; tasks and units; the five minute ensure; plain-text status; token file rules; stdio MCP pattern. Not reusable for this project: the relay's long-lived container pattern, the ntfy token, discovery, SSE, asks and forms, and the VBS podman machine start in bridged mode, where the bridge owns it. The ntfy container is stopped with `podman stop`, started or repaired with `ntfy-deploy apply`, reuses a healthy container, recreates a stopped one and keeps a persistent cache volume. The web container is per batch: `run --replace` at the demand edge, no reuse, no cache volume, one spool mount. Adopted: lock-held exit 4, install flag with marker, ensure reports managed, no content in logs or persistent state, in-memory results with a typed loss. Contract renamed to `docs/service-control-contract.md`; ntfy has no old-name references. No open blocker.

fotonfrontend: deferred. The web role local task-forwarding endpoint and the client id pass-through are required for bridged mode; without it the daemon cannot reach webmoat without violating the plan. The standalone direct path is the first build.

## Plan sync

The accepted items are folded into `unified-internet-container.md`: the daemon and web role in the topology and components, the client id and per-client host lists, the token split, the answer record versus the internal packet, the wake path and dormancy, the sandboxed client, serial batch concurrency, scripts on, the release sequence and exited record with `forced`, the 5 s poll, the orphan cleanup, hybrid ownership and the install shapes, the definitions registration, the batch cap location, the service control contract name, and the failure modes. The plan's open items now point at this record for the service-level items.

The flow page is rebuilt from the simpleflow template and accepted: fixed toolbar, nine themes, mode switch, brightness and saturation, and the print view. Three sections hold the request path, the attack path and the zone view; the daemon, web role, record, model keys and token owners appear in the cards and side blocks. The template owns the theme, toolbar and print checks.

## Next steps

1. Write the webmoat specification: listener and per-client host lists, denial reading, screen stages and rule classes, packet schema, agent record caps, spool lifecycle, model calls, status rows.
2. Write the daemon specification: CLI, root, lock, status, endpoint, token mint and revoke, task records, MCP schema and error codes, stdio shim, cancellation, quotas.
3. Define the task envelope and the result record: fields, clamps, answer, quotations, source URLs, warnings, provenance, caps, outcome codes.
4. Settle names: binary, root, MCP server and tool names, install commands.
5. Define page capture: network-idle threshold, hard page cap, screenshot policy, engine switch.
6. Define the healthcheck command and the status command's timing, then build the image, run the two-engine smoke test, and build twice for the digest.
7. Build the screen fixture set, at least twenty samples, and record the miss rate.
8. Set quota values and the fair scheduling policy.
9. Recheck the flow page after further changes at narrow and wide widths, both themes and print.
10. Update the handoff at session end.

# Agent-facing web service: decisions 2026-11-28

Status: decision record for the service above webmoat. It supersedes the raw session notes of the same date. `unified-internet-container.md` remains normative for the zones and the chain; the service internals are specified in `webmoat-spec.md` and `web-agent-spec.md`. Cross-project answers come from the bridge and ntfy reviews of 2026-11-28. The stable sync copy is `AGENT-NOTES-WEBCONTAINER.md`; the public repository is https://github.com/chezhenkie/uuuuummmmm-web-container.

## Repository

The repository is public. The live map is https://chezhenkie.github.io/uuuuummmmm-web-container/; its source is `docs/index.html`, and `README.md` carries the clickable overview. The tree holds specifications and the map, no service code. The map shows the resident and one-shot processes, both supervision shapes, the crate groups and the protocols. The docs in this repository name the browser container and use the declared definition commands; they carry no runtime brand names.

## Scope and chain

The service is the agent-facing daemon, placeholder `web-agent`, above webmoat. It owns the MCP surface, admission, client tokens, task records and the client-facing result. It holds no browser, no web credential and no screen.

Chain: agent to daemon (MCP) to web role (wake and forward) to webmoat to browser container. The bridge supervises webmoat and the container, keeps the daemon resident, and has no user-facing listener; the web role's idle expiry is open in the bridge contract. The daemon never calls the bridge directly; the web role is the only wake door and the only task forwarder.

Standalone is the same stack without the bridge or the web role: the daemon calls webmoat over loopback, webmoat owns the browser container, and the OS service manager or the ensure watchdog starts the processes. Both shapes are permanent; the shape is install state, not a runtime mode.

The relationship is two-way. The bridge owns lifecycle: start, stop, health, TTL and restart. webmoat owns the batch: intake, release, retry and screening. Each reads the other's status: the bridge reads webmoat's lock and status command; webmoat reads the bridge record for phase, deadline, reason and retries. Where they differ, the bridge's process and browser container observation wins for liveness; webmoat's status wins for batch and queue state. The definition is the install-time contract; runtime state travels on the status channels.

## Accepted

### 1. Entry and residency

- In bridged mode the daemon is a bridge child, kept resident across dormancy. In standalone it runs under its own service manager with the same binary and status. It serves MCP Streamable HTTP to local and remote clients and authenticates each client.
- The web role remains the browser entry and the only wake door. The daemon calls the web role for a wake and for task forwarding; it never calls the bridge.
- The bridge spec still leaves the web role's idle expiry open; this project's position is that two children stay resident. The listener rule is already browser-facing: the web role is the only browser-facing listener, the daemon is the MCP entry, and the bridge has no user-facing listener.
- The daemon has no TTL (`idleAfterMs: null`), no dependency on the web role (it retries), and restart limits with backoff. The lock is the readiness source; the status command is display.
- The client is sandboxed and tool-less: only the MCP transport, no shell, browser, resolver or key. The no-capability claim holds; the screen is the second layer.

### 2. Wake and call shape

- The bridge adds a `wake` action, distinct from operator start and from demand. It starts the service and dependencies in order, does not reset the crash budget, and returns phase with a readiness deadline. A repeated wake returns the phase. Held or exhausted passes to the web role, the daemon and the MCP error.
- The web role does not hold the HTTP call through the wake; it returns 202 with a task id. Maximum wake time is the dependency ready timeouts plus webmoat's 10 s ready timeout.
- `ask` starts a task and waits `task.askWaitMs`, 60 s by default. It returns the record if done, otherwise the task id and state. `result` reads by task id. The stdio shim uses the same schema. Cancellation is an operator action: `web-agent cancel <task-id>` on the daemon control endpoint forwards to the task route; a queued task is removed, and a running task is marked and cancelled when it finishes or reaches its deadline.
- The 11 minute OpenCode execution timeout is not the queue budget; the task id path removes the dependency.

### 3. Task path and client identity

- The web role owns a local task-forwarding endpoint: transport, endpoint file, body caps, cancellation and task id. This is a new interface for `fotonfrontend-proj`; this project writes the envelope and the acceptance tests.
- The daemon passes the client id; the web role passes it to webmoat unchanged; the bridge never sees it. The web role forwards the task and the record without filtering or rewriting, so warnings and provenance survive.
- The envelope is fixed in `webmoat-spec.md` section 5: v, task id, client, query, URLs, engine, budget, deadline, schema and createdAt. The agent sets the query, the URLs and the engine; the daemon sets the ids and clamps budget and deadline. URLs are required; a query without URLs is invalid because the service fetches named pages and does not search.
- The bridge sees no task data. The rule holds.

### 4. Queue and quotas

- One queue in webmoat, the batch former. The daemon admits, authenticates, tracks and forwards; it does not form batches and does not own a second queue.
- Per-client limits and quotas are webmoat's, keyed by the authenticated client id. The daemon maps the bearer token to the client id. Session ids are correlation only.
- Per-client host lists live in webmoat's config keyed by client id. The daemon never sends a host list. The container's own list remains the narrowest.
- Batch concurrency is serial in the first build; the entrypoint reads tasks in order. Parallel pages are a later change after memory measurements, and the wait budget assumes serial.

### 5. Result, screening and retention

- The record is a short answer, quotation-led, with source URLs from the allowlisted hosts, warnings and provenance attached by code, hard caps, and outcome codes (`answered`, `refused_screen`, `host_denied`, `busy`, `expired`, `container_expired`, `cancelled`, `failed`). The screened packet stays internal to webmoat and is not the agent-facing record.
- Results live in memory until read, within the result retention cap; a task returned as running is polled until its record is cached, so the 60 s bridged idle stop does not lose it. Task records persist metadata only: client id, task id, state, timestamps, outcome. No question or answer content in logs or persistent state; a daemon restart drops unread results as a typed loss.
- The daemon validates shape, size and ids only. webmoat screens and attaches warnings; neither side applies a secret-pattern filter, and the daemon never applies a host list. S4 flags requests for secrets.
- The model request's `max_tokens` is the smaller of the task's `answerTokens` and `model.maxOutputTokens`.

### 6. Page scripts

- Scripts run inside the browser container, no per-task switch. Capture after network idle under a hard page cap; the screen sees the post-script DOM. The browser container is the boundary.

### 7. Browser container lifecycle

- One browser container per batch. In bridged mode the bridge runs the declared start command only at the demand edge, guarded by the ownership record; a repeated demand or an operator start while active returns the phase and replaces nothing. In standalone mode webmoat runs the same command at the same edge; see section 8.
- The definition carries image digest, name, spool mounts (`in/` read-only, `out/` writable), network, proxy environment and limits; no secret and no host list. The spool path is in the definition, not the demand. The bridge runs the declared commands and implements no runtime API.
- Spool caps are 32 KiB per request, 1 KiB for the batch file and 16 MiB per result, body plus envelope; the body default is 4 MiB.
- Readiness is the declared health probe equals `healthy`; a missing browser container maps to absent. Provisional timing: interval 5 s, timeout 2 s, start period 10 s, retries 3, `readyTimeoutMs` 15000. The image's HEALTHCHECK checks a tmpfs heartbeat and `/spool/in`, no render.
- Release sequence: webmoat writes the end marker and calls release. The bridge stops accepting demands, starts a 10 s deadline, waits for the exit, then reads the code and runs the declared remove command. Normal path: the entrypoint drains and exits 0; this is `remove`, not `stop`.
- Fallback: if the browser container is still running after the wait, or the maximum lifetime expires, the bridge runs the declared forced remove command, which kills and removes it, and records the reason as forced. webmoat treats a forced release as the batch ending, not as a failure.
- Every container end is an `exited` record with `exitCode`, `exitedAt` and `forced`. The bridge never records a container end as `failed`; exit 0 is a normal drain, not a success verdict. A forced release, expiry or abandoned batch carries reason `forced` or `release` with `forced: true`; 137 and 143 are forced. `failed` is reserved for a start, readiness or restart-budget failure before a batch runs. webmoat maps the batch outcome. The bridge removes the container, suppresses restart and never restarts a delegated service. Poll 5 s.
- Mid-task death: record, remove, reason exit; webmoat fails the unfinished tasks and may demand once on a fresh container.
- The release guard accepts the owning instance only; a foreign instance gets duplicate and no stop. After a webmoat restart, the bridge marks the record unowned once the old pid and started are dead and allows cleanup; the 15 minute maximum is the backstop, not the cleanup path.

### 8. Hybrid ownership, standalone, packaging and status

- The stack ships in both modes. Standalone is first-class, not a fallback: one binary, one config root, one browser container definition, and the same policy.
- Bridged mode: the bridge owns the browser container. It runs the start and stop commands, the health probe and the exit record. webmoat does not call the container runtime, except the last-resort repair when the bridge is unreachable; it releases before the next demand.
- Standalone mode: webmoat owns the browser container. It runs the same definition and applies the same batch cap, maximum, probe and stop policy. There is no bridge record and no demand. The last-resort clause is bridged-only.
- In standalone the daemon calls webmoat's local task endpoint directly over loopback; the web role forwarder is bridged-only. The same task envelope and result record apply.
- Never both. One owner at a time. A mode switch stops the batch, lets the browser container exit or forces it, clears the record, and starts the other owner; no adoption and no live handover. A standalone instance is outside bridge ownership; the bridge reports it unowned and does not adopt.
- Restart path: either the OS service manager restarts the process, or the five minute `ensure` watchdog from the relay pattern. Never both. The watchdog only starts the process and waits for the lock; it owns no TTL, no stop and no browser container.
- Install: root under the profile with an environment override, binary placement, previous-copy swap, config write-once, `--no-autostart` for bridge-managed install, one marker per app root, remove keeps config, tokens and state. Windows tasks and Linux user units follow the relay pattern.
- Status: plain text, fixed order, exit 0 always. Lock with pid, `started` written at acquisition within the contract's 30 s tolerance, and phase; the bridge reads the lock for readiness, with `staleAfterMs` 5000, and runs the status command off the loop for display. The JSON status file in the earlier contract draft is not adopted.
- Rows for webmoat: binary, root, config, lock, endpoint, listener, spool, queue, container, bridge, model, runtime, root clean, log, result.
- Rows for the daemon: binary, root, config, lock, endpoint, mcp, forward, tasks, clients, last task, tokens, root clean, log, result.
- Local control endpoint: 127.0.0.1:0, endpoint file with pid, port and per-process token, one request per connection, 8 KiB head, 16 KiB body. The bridge never reads it; it is for the CLI. The lock's `create_new` rejects a duplicate before the endpoint exists; the second run logs the pid and exits 4. The network MCP listener is separate, fixed port, per-client tokens; it is not the endpoint file.

### 9. Tokens and MCP surface

- Per-client bearer tokens for the daemon. Minted by the token CLI, printed once, stored hashed with owner-only permissions, atomic replace, revoked by deleting the entry. The ntfy file rules copy: owner-only, atomic, no secrets in argv or logs, prefix-only output. The bridge never reads them. The web role authenticates browser users separately.
- Network MCP Streamable HTTP for remote clients; a stdio shim, `web-agent mcp`, for local clients, spawned per directory like the relay's `mcp` and not supervised by the daemon. One tool schema, `ask` plus `result`. `pool` and `codemode` are OpenCode-version details, not normative.

### 10. Toolchain containers and naming

- Toolchain containers are bridge one-shot helpers, generic: full declared run argv, image pinned by digest, network name, timeout, workspace mount, result directory and caps. The bridge runs the command, writes `exit.json` (code, signal, started, ended) plus `stdout.log` and `stderr.log`, each capped at 64 KiB, and cleans up. It does not interpret image or mount semantics. The daemon gets no runtime socket. The bridge spec carries a one-shot helper definition for this.
- Naming: use observed service and delegated service, not `proxy` and not `gate`. The bridge contract is the split specsheet in `foton-api-bridge-proj/docs/specsheet/00` to `09`; `02-service-definitions.md` and `06-web-stack.md` carry the web definitions. webmoat is a delegated service for its browser container and an observed service for its own readiness.

### 11. Definitions and the bridge channel

- The web installer writes the bridge definitions. The bridge reads them and never generates or edits the runtime command. The bridge is pointed at the directories by its own config; the installer does not write into the bridge's state.
- Confirmed locations: `<webmoat root>/bridge/webmoat.json` for the managed service, `<webmoat root>/bridge/webmoat-container.json` for the delegated container, and `<web-agent root>/bridge/web-agent.json` for the daemon. The app root follows the relay pattern, `%LOCALAPPDATA%` or the platform equivalent with an environment override.
- The bridge keys each definition by its `id` field, not the file name, and its config lists the directories. The installer writes only its own `bridge/` directory and prints the path; it does not edit the bridge config or bridge state. A duplicate id is refused at load.
- webmoat definition: id `webmoat`, kind managed, launch `webmoat run --config <root>/config.json --bridge-endpoint <state>/endpoint`, observe the status command, lock, log, `ready: lockPhase` and `staleAfterMs` 5000, demand `webmoat-container`, no dependencies, commands.stop `webmoat stop` with a 20 s timeout, policy readyTimeout 10000, stopGrace 10000, restartLimit 2, `idleAfter` 60000.
- Container definition: id `webmoat-container`, kind delegated, start with the declared command, remove with the declared remove command, stop with the declared forced remove command, repair with the declared last-resort stop command, probe the health command with expected `healthy` and a state read, no dependencies, policy maxLifetime 900000, readyTimeout 15000, stopGrace 10000, restartLimit 0; a delegated service is never restarted.
- Daemon definition: id `web-agent`, kind managed, launch `web-agent run --config <root>/config.json`, observe the status command, lock with `ready: lockPhase` and `staleAfterMs` 5000, no dependencies, commands.stop `web-agent stop` with a 20 s timeout, policy readyTimeout 5000, stopGrace 10000, restartLimit 2, `idleAfter` null.
- No definition carries a secret, a host list, a credential or task data. The runtime channel is separate: webmoat reports instance, phase, queue, browser container and last error; the bridge reports phase, deadline, reason and retries. The definition is not edited at runtime.

### 12. Host network and VPN switching

- The browser-facing edge is the web role. webmoat's task and control listeners stay on loopback; its egress listener serves the container network and admits only the configured sources. The daemon's MCP listener is local by default; a remote bind is an agent-facing option, not the browser edge. The browser container publishes nothing.
- The project never owns the host network. It writes no route, portproxy row, firewall rule, task, service, registry entry, DNS record or network script, and needs no elevation to switch. The VPN client owns reachability. The old portproxy model is retired on both platforms.
- The host edge's control tool owns one profile record. `version` is 1; `active` names one profile; each profile has an `id` and a `kind` of `direct` or `proxy`. A direct profile carries `interface` and `port`; a proxy profile carries `url` and `target`. `interface` is the OS name, never an address. The record holds no secret, real address or machine name.
- A direct profile binds every usable address of the interface, IPv4 first then IPv6, and closes and rebinds when the set changes. While the interface is absent it reports unhealthy and retries. A proxy profile opens no public listener: the client terminates TLS and forwards to the loopback front, `[::1]:<port>` on Windows and `127.0.0.1:<port>` on Linux.
- A switch writes only `active`. The edge rebinds; the application does not restart, and the pinned active profile wins when more than one interface is up. There is no guessing, no silent fallback and no dual path.
- Tailscale is a proxy profile: `tailscale serve` lives in the client, and the framework probes the public name by TCP and never runs `tailscale`. Nord Meshnet is a direct profile: the interface name is `NordLynx` on Windows or `nordlynx` on Linux, and the client's peer allowance is the only inbound allowance. On Windows the first direct bind may raise the per-program firewall prompt; decline it, because a program rule admits every source on the checked profiles and the client's peer rule already carries the traffic.
- Health reports the active profile only: interface and address, listener state for a direct profile, forwarder state for a proxy profile, and application health. Exit 0 healthy, 2 invalid record, 3 unhealthy, 4 platform failure. A failed profile is reported, never repaired with admin rights.
- Rejected: portproxy, firewall, route or DNS writes; scheduled tasks, services, watchdogs and repair scripts; elevation; VPN brand detection in code; stored addresses; wildcard binds on the browser-facing edge; silent fallback; restarting the application for a network change.
- A new VPN is a new profile, not a code change. The full standard is `ntfy-proj/docs/specsheet/13-network-vpn-switching.md`; this repository keeps no copy. The web role's implementation lives in `fotonfrontend-proj`. The record and these docs carry placeholders, never real addresses, host names, machine interface names, paths or tokens.

## Rejected

- A second queue in the daemon.
- Daemon-side content screening, secret-pattern filters or host-list checks.
- Persistent result content, or a result on disk without a TTL and an exception.
- A standalone TTL or stop supervisor that duplicates the bridge. A restart-only watchdog is accepted.
- The declared forced remove as the trigger that ends a live batch without the exit wait.
- Per-client web role authorization. The daemon identifies the client; the web role is a transport hop.
- An ordinary coding agent as the default client. The client is sandboxed and tool-less; an ordinary agent is outside the supported profile.
- A resident daemon described as "not a listener" or a second wake door.

## Open

Settled with the ntfy records:
- Bridge definitions: the web installer writes and prints `<root>/bridge/`; the ntfy installer writes no definition file. The operator runs `foton-bridge definitions add <path>`, which updates the config atomically and reloads. Neither installer edits the bridge config; a duplicate id is refused at load. This closes the old registration item.
- Held-lock exit: 4, as this record already says and the bridge contract carries. ntfy's current record no longer has a web-container sibling paragraph.
- Managed shape: `install --no-autostart`, one marker per root, `ensure` prints `managed`, the bridge runs `run` directly, no adoption, and a marker or record mismatch is reported and settled by an install with the matching mode. An install runs with the bridge stopped. The runtime host prerequisite starts before the first demand, by the bridge in bridged mode and by `ensure` or the unit pre-start standalone, with no step on Linux.
- Container exception: the bridged last-resort browser container stop stays, because a batch must not outlive a dead bridge; the next bridge reconciles from runtime state. It is the one deliberate divergence from ntfy, whose relay never touches its container.

Settled by the two service specifications:

- Process stop and task cancellation. `webmoat stop` and `web-agent stop` are declared stop commands with a 10 s grace and a 20 s bridge timeout; the bridge contract carries both. Queued tasks are removed and dropped, running tasks are cancelled and discarded, and `web-agent cancel <task-id>` forwards a cancel through the task route.
- Ready condition. webmoat ready is the egress listener bound, the control and task listener bound, the spool writable and intake open; web-agent ready is the MCP listener bound and the lock phase `ready`. No heartbeat line; the status command stays display-only.
- Task envelope. Fixed in `webmoat-spec.md` section 5; the server clamps budget and deadline, URLs are required and a query alone is invalid.
- Token CLI. `web-agent token mint|rotate|revoke|list|status`; one salted SHA-256 hash per client; owner-only atomic store; prefix-only output; mint and rotate print the raw token once or write it with `--out`; the shim token file is `tokens/local.token`.
- Config secrets. One `{"env":"NAME"}` or `{"file":"path"}` object per value, 1 MiB value and 8 MiB document caps, resolution against the config directory, errors name the key, path and limit and never the value.
- Status timing and rows. Both status commands are plain text, fixed order, exit 0 and bound at 1800 ms; the bridge timeout stays 2000 ms. The exact image HEALTHCHECK command remains open.
- Task record and result. `record-v1` with outcome codes, answer and quote caps, sources, warnings, provenance; read-once results, metadata-only task records and a typed loss on restart.

Still open:

- Names and install shape. `webmoat` and `web-agent` are the current binaries and roots; the MCP server is `web-agent` with the tools `ask` and `result`. The deploy binary (one for both roots or one per service) and the install commands remain open; token mint is a `web-agent` subcommand, not deploy.
- Architecture and crate split. Candidate crates, responsibilities and dependencies, the async runtime, the HTTP and MCP stack, the parser and screen crates, the model adapter and shared code.
- Web role forwarder. Deferred to `fotonfrontend-proj`; the daemon spec fixes the client side, and the web role must expose the same task routes and wake on submit.
- Page capture. Network-idle threshold, hard page cap and engine switch. The runtime captures no screenshots; the build smoke test writes one PNG per engine.
- Exact image HEALTHCHECK command and timing.
- Digest reproducibility. Untested until the image builds twice.
- Screen fixture baseline. The S1 to S11 severities are v1; a severity change is a spec change.
- Quota values and fair scheduling. Per-client pending 16, global queue 64, batch 8 and the daemon transport limits are initial; measure before fixing.

## Cross-project record

Current sibling state: the bridge is the only startup task and the environment root; the relay is its child and sleeper. The bridge repo is at `f497291`; ntfy is 0.7.5 at `a89e050`. The web definitions are in the bridge specsheet `02-service-definitions.md` and `06-web-stack.md`; the host network standard is ntfy spec 13.

Bridge accepted: drop `egress-proxy` and its dependency; health probe as a declared command; start with the declared command; stop with the declared forced remove command; exited record; standalone is outside the contract and the bridge owns the browser container only in bridged mode; helpers generic; mount in the definition; loopback trust; wake action; two kept children; daemon definition accepted in the contract. Exit mapping accepted as the exited record with `exitCode`, `exitedAt` and `forced`, with webmoat mapping the batch outcome; the bridge's release deadline and 10 s wait accepted; the unowned-after-restart cleanup accepted in the contract, which marks a dead owner's record unowned and lets the new instance release and remove it. The contract now matches this note: plain-text status command with the lock, `stopGrace` 10000 and launch `run --config ... --bridge-endpoint`. The ntfy record no longer carries a web-container sibling paragraph; its current note says the relay installer writes no definition file. The plain status, `staleAfterMs` 5000, the 10 s grace and the held-lock exit 4 are this project's and the bridge contract's. The bridge contract now carries `commands.stop` for webmoat and web-agent and the managed stop mapping; those changes are in the bridge project. B1 choice: option 1, the daemon is a bridge child with a remote MCP listener and the web role stays the browser entry and wake door. Naming: the contract is the split bridge specsheet; the old service control contract file is gone. Definitions: the web installer writes them under the app root's `bridge/` directory, keyed by id; the bridge config lists the directories, a duplicate id is refused at load, and the bridge never generates the runtime command. The relationship is two-way: the bridge owns lifecycle, webmoat owns the batch, and each reads the other's status. The bridge agent note is the current entry point; only its sections below the current model are marked historical.

ntfy reusable: `run`/`ensure`/`status`; root with environment override; lock; endpoint file; install and remove; previous swap; config write-once; tasks and units; the five minute ensure; plain-text status; token file rules; stdio MCP pattern. Not reusable for this project: the relay's long-lived container pattern, the ntfy token, discovery, SSE, asks and forms, and the VBS runtime host start in bridged mode, where the bridge owns it. The ntfy container is stopped with the declared stop command, started or repaired with `ntfy-deploy apply`, reuses a healthy container, recreates a stopped one and keeps a persistent cache volume. The browser container is per batch: the declared start command at the demand edge, no reuse, no cache volume, two spool mounts from one host directory. Adopted: lock-held exit 4, install flag with marker, ensure reports managed, no content in logs or persistent state, in-memory results with a typed loss. The bridge contract was later split into `docs/specsheet/`; the definitions are in `02-service-definitions.md` and the lifecycle in `06-web-stack.md`. ntfy has no old-name references. No open blocker.

fotonfrontend: deferred. The web role local task-forwarding endpoint and the client id pass-through are required for bridged mode; without it the daemon cannot reach webmoat without violating the plan. The standalone direct path is the first build.

## Plan sync

The accepted items are folded into `unified-internet-container.md`: the daemon and web role in the topology and components, the client id and per-client host lists, the token split, the answer record versus the internal packet, the wake path and dormancy, the sandboxed client, serial batch concurrency, scripts on, the release sequence and exited record with `forced`, the 5 s poll, the orphan cleanup, hybrid ownership and the install shapes, the definitions registration, the batch cap location, the service control contract name, and the failure modes. The plan's open items now point at this record and the two specifications for the service-level items.

The flow page is rebuilt from the simpleflow template and accepted: fixed toolbar, nine themes, mode switch, brightness and saturation, and the print view. Three sections hold the request path, the attack path and the zone view; the daemon, web role, record, model keys and token owners appear in the cards and side blocks. The template owns the theme, toolbar and print checks.

The apps-and-crates map is published from `docs/index.html` at https://chezhenkie.github.io/uuuuummmmm-web-container/. It separates resident, per-batch, client-spawned and single-shot processes, shows the bridged and standalone supervision trees, groups the crates and names the protocols. `README.md` uses the map crop as a clickable link to the page.

## Next steps

1. Hold the architecture and crate split discussion: candidate crates for webmoat and web-agent, their responsibilities and dependencies, the async runtime, the HTTP and MCP stack, the HTML parser and screen crate, the model adapter and any shared code.
2. Settle names and the install shape: deploy binary, roots, MCP server and tool names, install commands and where token mint lives.
3. Define page capture: network-idle threshold, hard page cap, engine switch.
4. Define the exact image HEALTHCHECK, build the image, run the two-engine smoke test and build twice for the digest.
5. Build the screen fixture set, at least twenty samples, and record the miss rate.
6. Set quota values and the fair scheduling policy.
7. Recheck the flow page and the map at narrow and wide widths, both themes and print.
8. Update the handoff at session end.

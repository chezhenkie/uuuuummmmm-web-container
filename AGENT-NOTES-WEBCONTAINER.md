# webmoat stack: decisions

This repository specifies the webmoat stack: a disposable browser container, the trusted webmoat service outside it, and the agent-facing daemon `web-agent`. The container runs ungoogled Chromium and Firefox through Playwright; Firecrawl is deferred to a later build. webmoat holds the model keys, screens the returned bytes, makes the model calls, owns the spool and runs the only egress path out of the container.
`web-agent` owns admission, client tokens and task records; the container holds no agent, key, credential or business logic. The tree carries specifications and a published map, no code.

Status: decision record for the webmoat stack. `docs/unified-internet-container.md` is normative for the zones and the chain; the service internals are specified in `docs/webmoat-spec.md` and `docs/web-agent-spec.md`. This file is the sync copy for sibling agents; the public repository is https://github.com/chezhenkie/uuuuummmmm-web-container.

## Repository

The repository is public. The live map is https://chezhenkie.github.io/uuuuummmmm-web-container/; its source is `docs/index.html`, and `README.md` carries the clickable overview. The map shows the resident and one-shot processes, both supervision shapes, the crate groups and the protocols.

## Scope and chain

The service is the agent-facing daemon, placeholder `web-agent`, above webmoat. It owns the MCP surface, admission, client tokens, task records and the client-facing result. It holds no browser, no web credential and no screen.

Chain: agent to daemon (MCP) to web role (start request and forward) to webmoat to browser container. The bridge supervises webmoat and the container, keeps the daemon resident, and has no user-facing listener; the web role's idle expiry is open in the bridge contract. The daemon never calls the bridge directly; the web role is the only start requester and the only task forwarder.

Standalone is the same stack without the bridge or the web role: the daemon calls webmoat over loopback, webmoat owns the browser container, and the OS service manager or the ensure watchdog starts the processes. Both shapes are permanent; the shape is install state, not a runtime mode.

The relationship is two-way. The bridge owns lifecycle: start, stop, health, TTL and restart. webmoat owns the batch: intake, release, retry and screening. Each reads the other's status: the bridge reads webmoat's lock and status command; webmoat reads the bridge record for phase, deadline, reason and retries. Where they differ, the bridge's process and browser container observation wins for liveness; webmoat's status wins for batch and queue state.
The definition is the install-time contract; runtime state travels on the status channels.

## Accepted

### 1. Entry and residency

- In bridged mode the daemon is a bridge child, kept resident across dormancy. In standalone it runs under its own service manager with the same binary and status. It serves MCP Streamable HTTP to local and remote clients and authenticates each client.
- The web role remains the browser entry and the only start requester. The daemon calls the web role for the start request and for task forwarding; it never calls the bridge.
- The bridge spec still leaves the web role's idle expiry open; this project's position is that two children stay resident. The listener rule is already browser-facing: the web role is the only browser-facing listener, the daemon is the MCP entry, and the bridge has no user-facing listener.
- The daemon has no TTL (`idleAfterMs: null`), no dependency on the web role (it retries), and restart limits with backoff. The lock is the readiness source; the status command is display.
- The client is sandboxed and tool-less: only the MCP transport, no shell, browser, resolver or key. The no-capability claim holds; the screen is the second layer.

### 2. Start request and call shape

- The bridge adds a `wake` line, distinct from operator start and from demand; the web role sends it as a start request. It starts the service and dependencies in order, does not reset the crash budget, and returns phase with a readiness deadline. A repeated start request returns the phase. Held or exhausted passes to the web role, the daemon and the MCP error.
- The web role does not hold the HTTP call through the start request; it returns 202 with a task id. Maximum start request time is the dependency ready timeouts plus webmoat's 10 s ready timeout.
- `ask` starts a task and waits `task.askWaitMs`, 60 s by default. It returns the record if done, otherwise the task id and state. `result` reads by task id. The stdio shim uses the same schema. Cancellation is an operator action: `web-agent cancel <task-id>` on the daemon control endpoint forwards to the task route; a queued task is removed, and a running task is marked and cancelled when it finishes or reaches its deadline.
- The client's own execution timeout is not the queue budget; the task id path removes the dependency.

### 3. Task path and client identity

- The web role owns a local task-forwarding endpoint: transport, endpoint file, body caps, cancellation and task id. This is a new interface for `fotonfrontend-proj`; this project writes the envelope and the acceptance tests.
- The daemon passes the client id; the web role passes it to webmoat unchanged; the bridge never sees it. The web role forwards the task and the record without filtering or rewriting, so warnings and provenance survive.
- The envelope is fixed in `docs/webmoat-spec.md` section 5: v, task id, client, query, URLs, engine, budget, deadline, schema and createdAt. The agent sets the query, the URLs and the engine; the daemon sets the ids and clamps budget and deadline. URLs are required; a query without URLs is invalid because the service fetches named pages and does not search.
- The bridge sees no task data. The rule holds.

### 4. Queue and quotas

- One queue in webmoat, the batch former. The daemon admits, authenticates, tracks and forwards; it does not form batches and does not own a second queue.
- Per-client limits and quotas are webmoat's, keyed by the authenticated client id. The daemon maps the bearer token to the client id. Session ids are correlation only.
- Per-client host lists live in webmoat's config keyed by client id. The daemon never sends a host list. The container's own list remains the narrowest.
- Batch concurrency is serial in the first build; the entrypoint reads tasks in order. Parallel pages are a later change after memory measurements, and the wait budget assumes serial.

### 5. Result, screening and retention

- The record is `record-v1`: a short answer, quotation-led, with source URLs from the allowlisted hosts, warnings and provenance attached by code, hard caps, and outcome codes (`answered`, `refused_screen`, `host_denied`, `busy`, `expired`, `container_expired`, `cancelled`, `failed`). The screened packet stays internal to webmoat and is not the agent-facing record.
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
- Every container end is an `exited` record with `exitCode`, `exitedAt` and `forced`. The bridge never records a container end as `failed`; exit 0 is a normal drain, not a success verdict. A forced release, expiry or abandoned batch carries reason `forced` or `release` with `forced: true`; 137 and 143 are forced. `failed` is reserved for a start, readiness or restart-budget failure before a batch runs. webmoat maps the batch outcome.
  The bridge removes the container, suppresses restart and never restarts a delegated service. Poll 5 s.
- Mid-task death: record, remove, reason exit; webmoat fails the unfinished tasks and may demand once on a fresh container.
- The release guard accepts the owning instance only; a foreign instance gets duplicate and no stop. After a webmoat restart, the bridge marks the record unowned once the previous instance's pid and start are dead and allows cleanup; the 15 minute maximum is the backstop, not the cleanup path.

### 8. Hybrid ownership, standalone, packaging and status

- The stack ships in both modes. Standalone is first-class, not a fallback: one binary, one config root, one browser container definition, and the same policy.
- Bridged mode: the bridge owns the browser container. It runs the start and stop commands, the health probe and the exit record. webmoat does not call the container runtime, except the last-resort repair when the bridge is unreachable; it releases before the next demand.
- Standalone mode: webmoat owns the browser container. It runs the same definition and applies the same batch cap, maximum, probe and stop policy. There is no bridge record and no demand. The last-resort clause is bridged-only.
- In standalone the daemon calls webmoat's local task endpoint directly over loopback; the web role forwarder is bridged-only. The same task envelope and result record apply.
- Never both. One owner at a time. A mode switch stops the batch, lets the browser container exit or forces it, clears the record, and starts the other owner; no adoption and no live handover. A standalone instance is outside bridge ownership; the bridge reports it unowned and does not adopt.
- Restart path: either the OS service manager restarts the process, or the five minute `ensure` watchdog from the relay pattern. Never both. The watchdog only starts the process and waits for the lock; it owns no TTL, no stop and no browser container.
- Install: root under the profile with an environment override, binary placement, previous-copy swap, config write-once, `--no-autostart` for bridge-managed install, one marker per app root, remove keeps config, tokens and state. An install runs with the bridge stopped; `ensure` prints `managed`; a marker or record mismatch is settled by reinstalling with the matching mode. Windows tasks and Linux user units follow the relay pattern.
- The runtime host prerequisite starts before the first demand: the bridge in bridged mode, `ensure` or the unit pre-start in standalone, with no step on Linux.
- Status: plain text, fixed order, exit 0 always, bound at 1800 ms; the bridge timeout stays 2000 ms. Lock with pid, `started` written at acquisition within the contract's 30 s tolerance, and phase; the bridge reads the lock for readiness, with `staleAfterMs` 5000, and runs the status command off the loop for display. No JSON status file.
- Ready condition: webmoat is ready with the config loaded, the definition cross-checks passed, the egress listener bound, the control and task listeners bound, the spool writable and intake open; the daemon is ready with the MCP listener bound and the lock phase `ready`. No heartbeat line; the status command stays display-only.
- `webmoat stop` and `web-agent stop` are the declared stop commands: 10 s grace and a 20 s bridge timeout, mapped as the managed stop.
- Rows for webmoat: binary, root, config, lock, endpoint, listener, spool, queue, container, bridge, model, runtime, root clean, log, result.
- Rows for the daemon: binary, root, config, lock, endpoint, mcp, forward, tasks, clients, last task, tokens, root clean, log, result.
- Local control endpoint: 127.0.0.1:0, endpoint file with pid, port and per-process token, one request per connection, 8 KiB head, 16 KiB body. The bridge never reads it; it is for the CLI. The lock's `create_new` rejects a duplicate before the endpoint exists; the second run logs the pid and exits 4. The network MCP listener is separate, fixed port, per-client tokens; it is not the endpoint file.

### 9. Tokens and MCP surface

- Per-client bearer tokens for the daemon, managed by `web-agent token mint|rotate|revoke|list|status`: one salted SHA-256 hash per client, printed once or written with `--out`, owner-only atomic store, revoked by deleting the entry, and the stdio shim reads `tokens/local.token`. The ntfy file rules apply: owner-only, atomic replace, no secret in argv or logs, prefix-only output. The bridge never reads them. The web role authenticates browser users separately.
- Config values that carry a secret use one `{"env":"NAME"}` or `{"file":"path"}` object, resolved against the config directory, with a 1 MiB value cap and an 8 MiB document cap; errors name the key, the path and the limit and never the value.
- Network MCP Streamable HTTP for remote clients; a stdio shim, `web-agent mcp`, for local clients, spawned per directory like the relay's `mcp` and not supervised by the daemon. One tool schema, `ask` plus `result`. `pool` and `codemode` are OpenCode-version details, not normative.

### 10. Toolchain containers and naming

- Toolchain containers are bridge one-shot helpers, generic: full declared run argv, image pinned by digest, network name, timeout, workspace mount, result directory and caps. The bridge runs the command, writes `exit.json` (code, signal, started, ended) plus `stdout.log` and `stderr.log`, each capped at 64 KiB, and cleans up. It does not interpret image or mount semantics. The daemon gets no runtime socket. The bridge spec carries a one-shot helper definition for this.
- Naming: use observed service and delegated service, not `proxy` and not `gate`. The bridge contract is the split specsheet in `foton-api-bridge-proj/docs/specsheet/00` to `09`; `02-service-definitions.md` and `06-web-stack.md` carry the web definitions. webmoat is a delegated service for its browser container and an observed service for its own readiness.

### 11. Definitions and the bridge channel

- The web installer writes the bridge definitions. The bridge reads them and never generates or edits the runtime command. The bridge is pointed at the directories by its own config; the installer does not write into the bridge's state.
- Confirmed locations: `<webmoat root>/bridge/webmoat.json` for the managed service, `<webmoat root>/bridge/webmoat-container.json` for the delegated container, and `<web-agent root>/bridge/web-agent.json` for the daemon. The app root follows the relay pattern, `%LOCALAPPDATA%` or the platform equivalent with an environment override.
- The bridge keys each definition by its `id` field, not the file name, and its config lists the directories. The installer writes only its own `bridge/` directory and prints the path; it does not edit the bridge config or bridge state. The operator registers the printed directory with `foton-bridge definitions add <path>`; the config update is atomic and reloads. A duplicate id is refused at load.
- webmoat definition: id `webmoat`, kind managed, launch `webmoat run --config <root>/config.json --bridge-endpoint <state>/endpoint`, observe the status command, lock, log, `ready: lockPhase` and `staleAfterMs` 5000, demand `webmoat-container`, no dependencies, commands.stop `webmoat stop` with a 20 s timeout, policy readyTimeout 10000, stopGrace 10000, restartLimit 2, `idleAfter` 60000.
- Container definition: id `webmoat-container`, kind delegated, start with the declared command, remove with the declared remove command, stop with the declared forced remove command, repair with the declared last-resort stop command, probe the health command with expected `healthy` and a state read, no dependencies, policy maxLifetime 900000, readyTimeout 15000, stopGrace 10000, restartLimit 0; a delegated service is never restarted.
- Daemon definition: id `web-agent`, kind managed, launch `web-agent run --config <root>/config.json`, observe the status command, lock with `ready: lockPhase` and `staleAfterMs` 5000, no dependencies, commands.stop `web-agent stop` with a 20 s timeout, policy readyTimeout 5000, stopGrace 10000, restartLimit 2, `idleAfter` null.
- No definition carries a secret, a host list, a credential or task data. The runtime channel is separate: webmoat reports instance, phase, queue, browser container and last error; the bridge reports phase, deadline, reason and retries. The definition is not edited at runtime.

### 12. Host network and VPN switching

- The browser-facing edge is the web role. webmoat's task and control listeners stay on loopback; its egress listener serves the container network and admits only the configured sources. The daemon's MCP listener is local by default; a remote bind is an agent-facing option, not the browser edge. The browser container publishes nothing.
- The project never owns the host network. It writes no route, portproxy row, firewall rule, task, service, registry entry, DNS record or network script, and needs no elevation to switch. The VPN client owns reachability.
- The host edge's control tool owns one profile record. `version` is 1; `active` names one profile; each profile has an `id` and a `kind` of `direct` or `proxy`. A direct profile carries `interface` and `port`; a proxy profile carries `url` and `target`. `interface` is the OS name, never an address. The record holds no secret, real address or machine name.
- A direct profile binds every usable address of the interface, IPv4 first then IPv6, and closes and rebinds when the set changes. While the interface is absent it reports unhealthy and retries. A proxy profile opens no public listener: the client terminates TLS and forwards to the loopback front, `[::1]:<port>` on Windows and `127.0.0.1:<port>` on Linux.
- A switch writes only `active`. The edge rebinds; the application does not restart, and the pinned active profile wins when more than one interface is up. There is no guessing, no silent fallback and no dual path.
- Tailscale is a proxy profile: `tailscale serve` lives in the client, and the framework probes the public name by TCP and never runs `tailscale`. Nord Meshnet is a direct profile: the interface name is `NordLynx` on Windows or `nordlynx` on Linux, and the client's peer allowance is the only inbound allowance.
  On Windows the first direct bind may raise the per-program firewall prompt; decline it, because a program rule admits every source on the checked profiles and the client's peer rule already carries the traffic.
- Health reports the active profile only: interface and address, listener state for a direct profile, forwarder state for a proxy profile, and application health. Exit 0 healthy, 2 invalid record, 3 unhealthy, 4 platform failure. A failed profile is reported, never repaired with admin rights.
- Rejected: portproxy, firewall, route or DNS writes; scheduled tasks, services, watchdogs and repair scripts; elevation; VPN brand detection in code; stored addresses; wildcard binds on the browser-facing edge; silent fallback; restarting the application for a network change.
- A new VPN is a new profile, not a code change. The full standard is `ntfy-proj/docs/specsheet/13-network-vpn-switching.md`. The web role's implementation lives in `fotonfrontend-proj`. The record and these docs carry placeholders, never real addresses, host names, machine interface names, paths or tokens.

## Rejected

- A second queue in the daemon.
- Daemon-side content screening, secret-pattern filters or host-list checks.
- Persistent result content, or a result on disk without a TTL and an exception.
- A standalone TTL or stop supervisor that duplicates the bridge. A restart-only watchdog is accepted.
- The declared forced remove as the trigger that ends a live batch without the exit wait.
- Per-client web role authorization. The daemon identifies the client; the web role is a transport hop.
- An ordinary coding agent as the default client. The client is sandboxed and tool-less; an ordinary agent is outside the supported profile.
- Treating the daemon as a non-listener, or as a second start requester.

## Open

- Names and install shape. `webmoat` and `web-agent` are the current binaries and roots; the MCP server is `web-agent` with the tools `ask` and `result`. The deploy binary (one for both roots or one per service) and the install commands remain open; token mint is a `web-agent` subcommand, not deploy.
- Architecture and crate split. Candidate crates, responsibilities and dependencies, the async runtime, the HTTP and MCP stack, the parser and screen crates, the model adapter and shared code.
- Web role forwarder. Deferred to `fotonfrontend-proj`; the daemon spec fixes the client side, and the web role must expose the same task routes and the start request on submit.
- Page capture. Network-idle threshold, hard page cap and engine switch. The runtime captures no screenshots; the build smoke test writes one PNG per engine.
- Exact image HEALTHCHECK command and timing.
- Digest reproducibility. Untested until the image builds twice.
- Screen fixture baseline. The S1 to S11 severities are v1; a severity change is a spec change.
- Quota values and fair scheduling. Per-client pending 16, global queue 64, batch 8 and the daemon transport limits are initial; measure before fixing.

## Cross-project record

- Bridge: the only startup task and the environment root; the relay is its child and sleeper. The contract is the split specsheet `02-service-definitions.md` and `06-web-stack.md`; the bridge runs the declared commands and implements no runtime API. The loader, `definitions add/list`, demand, wake, release, the relay observe path, the container bootstrap and the web stack have no code, so installed definition files stay unread.
- ntfy: 0.7.5 is the pattern source for `run`/`ensure`/`status`, the root with an environment override, the lock, the endpoint file, install and remove, the previous-copy swap, config write-once, tasks and units, the five-minute ensure, plain-text status, the token file rules and the stdio MCP pattern. Its spec 13 is the host network standard. The relay's long-lived container, the ntfy token, discovery, SSE, asks and forms, and the VBS runtime host start do not carry over.
  The browser container is per batch: the declared start command at the demand edge, no reuse, no cache volume, two spool mounts from one host directory.
- fotonfrontend: the web role forwarder is deferred. The local task-forwarding endpoint, the same task routes and the client-id pass-through are required for bridged mode; the standalone direct path is the first build.

## Next steps

1. Model the repository on the finished repos: their root layout, README, doc set, specsheet structure, release and packaging files, and test and verification shape.
2. Hold the architecture and crate split discussion: candidate crates for webmoat and web-agent, their responsibilities and dependencies, the async runtime, the HTTP and MCP stack, the HTML parser and screen crate, the model adapter and any shared code.
3. Settle names and the install shape: deploy binary, roots, MCP server and tool names, install commands and where token mint lives.
4. Define page capture: network-idle threshold, hard page cap, engine switch.
5. Define the exact image HEALTHCHECK, build the image, run the two-engine smoke test and build twice for the digest.
6. Build the screen fixture set, at least twenty samples, and record the miss rate.
7. Set quota values and the fair scheduling policy.
8. Recheck the map at narrow and wide widths, both themes and print.

# webmoat stack

This repository specifies the webmoat stack: a disposable Docker or Podman container running Firecrawl, the trusted webmoat service outside it, and the agent-facing daemon `web-agent`. Firecrawl is the crawler in the container; it includes Playwright and runs ungoogled Chromium and Firefox.
The image carries Firecrawl, which includes Playwright, and the ungoogled Chromium and Firefox builds. Outside the container, webmoat and `web-agent` are Rust binaries; a standalone install has no Node, Python, JavaScript runtime or package manager.
webmoat holds the model keys, screens the returned bytes, makes the model calls, owns the spool and runs the only egress path out of the container. `web-agent` owns admission, client tokens and task records. The tree carries specifications and a published map, no code.

## Runtime and dependencies

- The container runtime is Docker or Podman. The installer writes the full `docker` or `podman` argv into the container definition; the bridge runs it unchanged and never composes it.
- The image is minimal Ubuntu 26.04 pinned by digest. It runs Firecrawl's API and worker on Node.js, its Playwright service, Redis, RabbitMQ and PostgreSQL, with Playwright driving ungoogled Chromium and Firefox.
- Outside the container, the stack is two Rust binaries, webmoat and `web-agent`. A standalone install needs no Node, Python, JavaScript runtime or package manager; the host runs Docker or Podman for the container.
- The container holds Firecrawl, Playwright, ungoogled Chromium and Firefox. It holds no agent, model key, credential, screen code, task record or trusted logic. webmoat validates and screens every byte that comes back.
- webmoat's egress listener is the container's only route out. There is no separate egress service and no egress component inside the container. Direct 80 and 443 are dropped, the container has no resolver, host names travel to the listener, and TLS is not intercepted.
- The screen is deterministic code in its own crate and never makes a model call. Warnings stay attached to the packet and the record. The fixture set measures the miss rate.

## Processes and ownership

- In bridged mode the bridge owns container start, stop, probe and TTL; webmoat is a supervised idle child; `web-agent` is resident; the frontend server is the browser entry, the start requester and the task forwarder. The bridge has no user-facing listener.
- In standalone mode webmoat owns the container; `web-agent` runs under the OS service manager; the frontend server and bridge are absent.
- One owner at a time. A mode switch finishes or cancels the batch, lets the container end or forces it, clears the record and starts the other owner. The bridge does not adopt a process it did not start.
- webmoat owns the model keys, its per-process control token, the screen, the model calls, the spool, the egress listener, the queue and the batch.
- `web-agent` owns the MCP surface, admission, client tokens, task records and the result cache. It is resident and has no TTL.
- The frontend server owns the browser entry, browser user authentication, the start request and task forwarding. It is the only start requester.
- The client is sandboxed and tool-less: MCP transport only, with no shell, browser, resolver or key.

## Chain

Agent to `web-agent` over MCP, then to the frontend server for the start request and forwarding, then to webmoat, then to the Firecrawl container. In standalone mode `web-agent` calls webmoat directly over loopback. `web-agent` never calls the bridge; the frontend server is the only start requester and the only task forwarder.

## Task path

- The frontend server owns the local task-forwarding endpoint: transport, endpoint file, body caps, cancellation and task id. This interface belongs to `fotonfrontend-proj`.
- `web-agent` passes the client id; the frontend server passes it unchanged; the bridge never sees it. The frontend server forwards the task and the record without filtering or rewriting.
- The envelope, fixed in `docs/specsheet/02-webmoat.md` section 5: v, task id, client, query, URLs, engine, budget, deadline, schema and createdAt. The agent sets the query, the URLs and the engine; `web-agent` sets the ids and clamps the budget and deadline. URLs are required; a query without URLs is invalid.
- `ask` waits `task.askWaitMs`, 60 s by default, and returns the record or the task id and state. `result` reads by task id. The stdio shim uses the same schema. `web-agent cancel <task-id>` forwards a cancel: a queued task is removed, a running task is marked and cancelled when it finishes or reaches its deadline.

## Queue and quotas

- One queue in webmoat. `web-agent` admits, authenticates, tracks and forwards; it does not form batches and does not keep a second queue.
- Quotas are keyed by the authenticated client id. `web-agent` maps the bearer token to the client id; session ids are correlation only.
- Per-client host lists live in webmoat's config keyed by client id. `web-agent` never sends a host list. The container's list is the narrowest.
- One client per batch. The batch is serial: one task is in flight at a time. Parallel pages wait for memory measurements.

## Result and screening

- `record-v1` is a short answer, quotation-led, with source URLs from the allowlisted hosts, warnings and provenance attached by code, hard caps and outcome codes.
- The screened packet stays inside webmoat; the record is what the agent sees.
- Results live in memory until read, within the retention cap. A running task is polled until its record is cached. Task records persist metadata only: client id, task id, state, timestamps and outcome. No question or answer content in logs or persistent state; a restart drops unread results and marks them lost.
- `web-agent` validates shape, size and ids only. webmoat screens and attaches warnings; neither side applies a secret-pattern filter, and `web-agent` never applies a host list.
- The model call uses the smaller of the task's `answerTokens` and `model.maxOutputTokens`. The result file cap is 16 MiB; the body default is 4 MiB.
- Traffic-integrity hashing ships no field yet. When the wire pin settles (candidate BLAKE3; field names and tag, keying per hop and stream chunk and trailer shape open bridge-side), hashing lives inside webmoat as a linked library, in the same streaming pass as the read, copy and write, and fails closed on a mismatch. A hash arriving from inside the container is untrusted data and is never trusted; any spool manifest is produced and verified inside webmoat. The batch tag is a per-batch selector, not a hash key, and egress tunnel hashing is telemetry only because no verifying peer exists on the public internet. Additive landing is the design intent relay-side, but the absent-field policy is unwritten and neither direction is tested until the pin lands.

## Container lifecycle

- One container per batch. In bridged mode the bridge runs the declared start command when a batch starts; in standalone mode webmoat runs the same command. The image is specified in `docs/specsheet/04-firecrawl-container.md`.
- The container definition carries the Docker or Podman argv, image digest, name, spool mounts (`in/` read-only, `out/` writable), network, proxy environment and limits; no secret and no host list. The bridge runs the declared commands and implements no runtime API.
- Spool caps: 32 KiB per request, 1 KiB for the batch file, 16 MiB per result (body plus envelope); the body default is 4 MiB.
- Readiness is the declared health probe equal to `healthy`; a missing container is absent. Timing: interval 5 s, timeout 2 s, start period 10 s, retries 3, readyTimeout 15000. The image's HEALTHCHECK reads a tmpfs heartbeat and `/spool/in`; it does not render.
- Release: webmoat writes the end marker and calls release. The bridge stops accepting demands, waits 10 s for the exit, reads the code and runs the declared remove command. The forced remove is the fallback for a missed exit, expiry or an abandoned batch.
- Every container end is an `exited` record with `exitCode`, `exitedAt` and `forced`. The bridge never records a container end as `failed`; `failed` is reserved for a start, readiness or restart-budget failure before a batch. webmoat maps the batch outcome.
- Mid-task death: record, remove, reason exit; webmoat fails the unfinished tasks and may demand once on a fresh container.
- The release check accepts the owning instance only; a foreign instance gets duplicate and no stop. After a webmoat restart, the bridge marks the record unowned once the previous instance's pid and start are dead and allows cleanup; the 15-minute maximum is the backstop.
- The maximum lifetime is 15 minutes from the batch start; the batch cap is 10 minutes. A batch takes only tasks whose deadline fits before the batch deadline.
- In bridged mode the bridge decides allow or forbid before webmoat starts, recording the owner, decision, time and expiry and keeping no URL, query or result content; it reads no webmoat control token for the gate. The gate shape is open bridge-side (a static allow list or a per-request grant, and how the bridge sees client identity); no gate client is built here until it settles, and the batch and host-list rules do not change either way.

## Packaging and status

- Both modes ship. Standalone is first-class: one binary, one config root, one container definition and the same policy.
- Install: root under the profile with an environment override; binary placement; previous-copy swap; config write-once; `--no-autostart` for bridge-managed install; one marker per app root; remove keeps config, tokens and state. An install runs with the bridge stopped; `ensure` prints `managed`; a marker or record mismatch is settled by reinstalling with the matching mode.
- Install follows the ntfy rules, adapted per root: refuse before any change when an executable beside the installer is missing; copy a binary only when its bytes differ, keep the outgoing image as the canonical `.previous` copy and as `.previous.N` (2 to 9) when a running image holds the name, and restore the backup on a failed copy; write configs only when absent; `--dry-run` prints the plan and changes nothing. The installer binary layout stays open.
- Managed shape: `install --no-autostart` removes the autostart entry, writes `{"version":1,"mode":"managed"}` as `webmoat-managed.json` or `web-agent-managed.json` in its own root, stops a live instance and starts none; plain install deletes the marker and restores the autostart. The marker is the installer's local autostart state; the bridge never reads it and the bridge record wins for ownership. The handoff to managed is a planned stop, `install --no-autostart` with the bridge stopped, then a start under the bridge. A running instance is never adopted.
- Bridge integration for the web services: the bridge starts `run`, stops through the declared `webmoat stop` and `web-agent stop` commands, reads the lock for readiness (pid and canonical exe must match, `started` within the 30 second tolerance of bridge spec 04, then the phase condition), and runs the plain `status` command off the loop for display. It may read the endpoint file pid and presence and never reads a control token. The JSON `/v1/status` snapshot on each control endpoint is the machine read for the CLI, which composes the plain rows from it; the plain status command always exits 0 in this stack and is never a readiness gate.
- No relay-style control line here: the bridge calls no `/v1` route on webmoat or `web-agent` and reads no endpoint token, because it needs no action from them beyond lifecycle. The relay exception in bridge spec 10 (the bridge reads the relay endpoint token to call OpenCode actions) does not transfer. Stop stays with the CLI, which re-reads the endpoint file once on a 401 and retries once.
- No wake poll here: the relay wake is pulled by the bridge from the relay control endpoint and acknowledged there. This stack pushes instead. webmoat demands the container and the frontend server sends the start request on the bridge line protocol (bridge spec 03); no wake list, poll or ack endpoint is added to a web control endpoint.
- Managed `run` exits 0 on a clean stop, 2 on config or usage, 3 on a startup failure and 4 when a live foreign instance holds the lock. Exit 4 is unowned, not a crash: the bridge reports it, holds, and neither retries nor kills. Exit 0 while the bridge is not stopping is reported and restarted under the budget.
- A fresh root reaches ready without its operator secret: webmoat runs with no model key (tasks fail `no_model_key`, the key attaches on `reload`) and `web-agent` starts with an empty token store (the first `token mint` creates it and best-effort reloads a running daemon). Neither process exits for the missing secret.
- Restart: the OS service manager or the five-minute `ensure` watchdog, never both. The watchdog only starts the process and waits for the lock; it owns no TTL, stop or container.
- Status: plain text, fixed order, exit 0, bound at 1800 ms; the bridge timeout is 2000 ms. The lock carries pid, started at acquisition, exe and phase; the bridge reads the lock for readiness, with `staleAfterMs` 5000, and runs status off the loop. No JSON status file.
- Ready: webmoat has the config loaded, the definition cross-checks passed, the egress listener bound, the control and task listeners bound, the spool writable and intake open. `web-agent` has the MCP listener bound and the lock phase `ready`. No heartbeat line.
- `webmoat stop` and `web-agent stop` are the declared stop commands: 10 s grace and a 20 s bridge timeout.
- Rows for webmoat: binary, root, config, lock, endpoint, listener, spool, queue, container, bridge, model, runtime, root clean, log, result.
- Rows for `web-agent`: binary, root, config, lock, endpoint, mcp, forward, tasks, clients, last task, tokens, root clean, log, result.
- Local control endpoint: 127.0.0.1:0, endpoint file with pid, port and per-process token; one request per connection, 8 KiB head, 16 KiB body. The bridge never reads it; it is for the CLI. The MCP listener is separate, fixed port, per-client tokens.
- The runtime host prerequisite starts before the first demand: the bridge in bridged mode, `ensure` or the unit pre-start in standalone; no step on Linux.

## Tokens and MCP

- Per-client bearer tokens, managed by `web-agent token mint|rotate|revoke|list|status`: one salted SHA-256 hash per client, printed once or written with `--out`, owner-only atomic store, revoked by deleting the entry. The stdio shim reads `tokens/local.token`. The ntfy file rules apply: owner-only, atomic replace, no secret in argv or logs, prefix-only output.
- Config values that carry a secret use one `{"env":"NAME"}` or `{"file":"path"}` object, resolved against the config directory; 1 MiB value cap, 8 MiB document cap; errors name the key, path and limit, never the value.
- MCP Streamable HTTP for remote clients; `web-agent mcp` stdio shim for local clients, spawned per directory. One tool schema, `ask` plus `result`.

## Toolchain containers

- Bridge one-shot helpers: full declared run argv, image by digest, network name, timeout, workspace mount, result directory and caps. The bridge runs the command, writes `exit.json` plus `stdout.log` and `stderr.log` (64 KiB each) and cleans up. `web-agent` gets no runtime socket.
- Toolchain containers also run as two leased capacity-1 slots (one on the OpenCode host, one on a peer) started or woken by the bridge, and the installed host Firefox and ungoogled Chromium on dedicated profiles are leased the same way, each lease carrying an owner, endpoint and expiry; the next agent gets `busy`. The one-shot helper above stays for a single declared run. `web-agent` gets no runtime socket under any lease. The webcontainer remains the only internet path.

## Definitions

- The web installer writes the definitions under each app root's `bridge/` directory and prints the path; the operator registers it with `foton-bridge definitions add <path>`. The bridge config lists the directories; a duplicate id is refused at load. Unlike the relay installer, which writes no definition file, the web installer writes its three definitions at install time.
- Locations: `<webmoat root>/bridge/webmoat.json`, `<webmoat root>/bridge/webmoat-container.json` and `<web-agent root>/bridge/web-agent.json`. The app root follows the relay pattern.
- Definitions are keyed by `id`: `webmoat`, `webmoat-container` and `web-agent`. No definition carries a secret, host list, credential or task data.
- webmoat: managed; launch `webmoat run --config <root>/config.json --bridge-endpoint <state>/endpoint`; stop `webmoat stop` (20 s); readyTimeout 10000; stopGrace 10000; restartLimit 2; idleAfter 60000.
- container: delegated; Docker or Podman start, remove, forced stop and repair commands; probe `healthy`; maxLifetime 900000; readyTimeout 15000; stopGrace 10000; restartLimit 0; a delegated service is never restarted.
- `web-agent`: managed; launch `web-agent run --config <root>/config.json`; stop `web-agent stop` (20 s); readyTimeout 5000; stopGrace 10000; restartLimit 2; idleAfter null.
- Status channel: webmoat reports instance, phase, queue, container and last error; the bridge reports phase, deadline, reason and retries.

## Host network

- The frontend server is the browser-facing endpoint. webmoat's task and control listeners are loopback; its egress listener serves the container network and admits only configured sources. `web-agent`'s MCP listener is local by default. The container publishes nothing.
- The project never owns the host network: no route, portproxy row, firewall rule, task, service, registry entry, DNS record or network script; no elevation.
- One profile record: `version` 1; `active`; each profile has `id` and `kind` (`direct` or `proxy`). A direct profile carries `interface` and `port`; a proxy profile carries `url` and `target`. The record holds no secret, real address or machine name.
- A direct profile binds every usable address of the interface, IPv4 then IPv6, and rebinds when the set changes. A proxy profile opens no public listener; the client terminates TLS and forwards to the loopback front.
- A switch writes only `active`; the frontend server rebinds; the application does not restart; the pinned active profile wins when more than one interface is up. No fallback.
- Tailscale is a proxy profile; Nord Meshnet is a direct profile (`NordLynx` on Windows, `nordlynx` on Linux).
- Host firewall follows ntfy spec 14, adapted: the project writes no rule, requests none, depends on none and does not test a host firewall configuration. The browser-facing listener is the frontend server, so the Windows per-program prompt belongs to the frontend server binary; `web-agent` raises it only when the operator sets a non-loopback MCP bind, and webmoat's listeners are loopback or the container network and raise none. Leave the prompt unanswered and the VPN peer allowance carries the traffic. Allow writes wide any-remote rules for the program; Cancel or close writes block rules with the same scope that override the peer allowance and cut the path, so a prompt-created set is never left in place and is deleted elevated with `netsh advfirewall firewall delete rule name="<binary>"`.
- The only accepted rule is administrator-owned and never applied by the project: one tight inbound rule with the installed frontend server program, TCP only, the profile port, the peer's exact address (`/32` or `/128`), the VPN adapter, the adapter's network profile and no edge traversal. It is per adapter and address and fails closed on a mismatch. A direct LAN profile is blocked on a Public profile without an allow; with one, every LAN peer that can reach the host is admitted to the gated port while the profile is active, so the default record is VPN-only, the LAN profile is opt-in and a proxy profile is the guaranteed path.
- Health reports the active profile only. Exit 0 healthy, 2 invalid record, 3 unhealthy, 4 platform failure. A failed profile is reported, never repaired with admin rights.
- A new VPN is a new profile, not a code change. The standards are `ntfy-proj/docs/specsheet/13-network-vpn-switching.md` and `14-security-firewall.md`. The frontend server's implementation is in `fotonfrontend-proj`.

## Cross-project

- Bridge: the only startup task and environment root; the relay is its child and sleeper. The contract is the split specsheet in `foton-api-bridge-proj/docs/specsheet/` `00` to `10`: `02-service-definitions.md`, `04-readiness-and-lifecycle.md` and `06-web-stack.md` for this stack, `10-relay-control-line.md` for the relay only; the bridge runs the declared commands and implements no runtime API. The loader, `definitions add/list`, demand, wake, release, the relay child and control client, the container bootstrap and the web stack have no bridge code; the installed definitions stay unread. The first web build codes the webmoat bridge line client against a fake behind the same interface (bridge spec 03 wire: demand and release with the 16-hex instance and release guard, status poll every 500 ms for phase ready with probe healthy, repair only when the bridge is unreachable and release before the next demand); the fake carries no dependency on the loader, and the step 1 bridge code with its 1 s socket timeout is not the wire to copy. On the relay side the control actions, the bridge lane and `frontAsleep` are implemented and live in ntfy 0.7.9 (its spec 12), and bridge spec 10 records that current state; the bridge client and agent tool are target, not built, and no wake producer is wired yet, so the relay wake list is empty until one is. See `docs/sync-notes/BRIDGE-UPDATE-NOTE.md` for the bridge changes since the 0.7.8 sync, and `docs/sync-notes/WEB-AGENT-BRIDGE-PROXY-NOTE.md` beside it for the bridge data matrix and the traffic-integrity surfaces.
- `fotonfrontend-proj`: the frontend server forwarder is a separate project. Bridged mode needs its local task-forwarding endpoint, task routes and client-id pass-through; standalone mode does not.

## ntfy reference

The ntfy project at `C:\Users\lap1user\ocdev\ntfy-proj` is the mature reference implementation for this stack. Read its `AGENT-NOTES-NTFY.md` and specsheet `00` to `14` before implementing the install, status, lock, endpoint, token, MCP shim or host network parts. Its cross-project record now carries this project: same two shapes, same profile record and spec 13 standard, same start and stop pattern, marker rules and readiness split, and no relay dependency, ntfy token or topic here.
Reuse its `run`/`ensure`/`status`, root with environment override, previous-copy install and remove, config write-once, tasks and units, the five-minute ensure, plain status, token file rules and stdio MCP shim. Its spec 13 is the host network standard and spec 14 the host firewall standard. Adopt its managed marker shape and handoff sequence, its install copy rules, its observe split (lock for readiness, plain status for display, JSON snapshot for the CLI) and its fresh-root rule (hold the lock, answer stop, attach the secret on reload).

Do not copy its relay container shape, ntfy token, discovery, SSE, asks and forms, the VBS runtime host start, or the bridge-mode OpenCode control actions and wake poll from 0.7.8. Three deliberate differences stand: the five-minute ensure watchdog stays in this stack because the bridge contract carries it for standalone, where ntfy has none; plain `status` always exits 0 here by the bridge web contract, where the relay status exits 1 on an unreadable config; and the bridge never reads a web control endpoint token and calls no web `/v1` route, where bridge spec 10 has it read the relay endpoint token for the relay control line. ntfy is at 0.7.9, published and installed live; both deployment shapes are implemented and the live install is standalone and native.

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

- In bridged mode the bridge owns container start, stop, probe and TTL; webmoat is a supervised idle child; `web-agent` is resident; the web role is the browser entry, the start requester and the task forwarder. The bridge has no user-facing listener.
- In standalone mode webmoat owns the container; `web-agent` runs under the OS service manager; the web role and bridge are absent.
- One owner at a time. A mode switch finishes or cancels the batch, lets the container end or forces it, clears the record and starts the other owner. The bridge does not adopt a process it did not start.
- webmoat owns the model keys, its per-process control token, the screen, the model calls, the spool, the egress listener, the queue and the batch.
- `web-agent` owns the MCP surface, admission, client tokens, task records and the result cache. It is resident and has no TTL.
- The web role owns the browser entry, browser user authentication, the start request and task forwarding. It is the only start requester.
- The client is sandboxed and tool-less: MCP transport only, with no shell, browser, resolver or key.

## Chain

Agent to `web-agent` over MCP, then to the web role for the start request and forwarding, then to webmoat, then to the Firecrawl container. In standalone mode `web-agent` calls webmoat directly over loopback. `web-agent` never calls the bridge; the web role is the only start requester and the only task forwarder.

## Task path

- The web role owns the local task-forwarding endpoint: transport, endpoint file, body caps, cancellation and task id. This interface belongs to `fotonfrontend-proj`.
- `web-agent` passes the client id; the web role passes it unchanged; the bridge never sees it. The web role forwards the task and the record without filtering or rewriting.
- The envelope, fixed in `docs/webmoat-spec.md` section 5: v, task id, client, query, URLs, engine, budget, deadline, schema and createdAt. The agent sets the query, the URLs and the engine; `web-agent` sets the ids and clamps the budget and deadline. URLs are required; a query without URLs is invalid.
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

## Container lifecycle

- One container per batch. In bridged mode the bridge runs the declared start command when a batch starts; in standalone mode webmoat runs the same command. The image is specified in `docs/firecrawl-container.md`.
- The container definition carries the Docker or Podman argv, image digest, name, spool mounts (`in/` read-only, `out/` writable), network, proxy environment and limits; no secret and no host list. The bridge runs the declared commands and implements no runtime API.
- Spool caps: 32 KiB per request, 1 KiB for the batch file, 16 MiB per result (body plus envelope); the body default is 4 MiB.
- Readiness is the declared health probe equal to `healthy`; a missing container is absent. Timing: interval 5 s, timeout 2 s, start period 10 s, retries 3, readyTimeout 15000. The image's HEALTHCHECK reads a tmpfs heartbeat and `/spool/in`; it does not render.
- Release: webmoat writes the end marker and calls release. The bridge stops accepting demands, waits 10 s for the exit, reads the code and runs the declared remove command. The forced remove is the fallback for a missed exit, expiry or an abandoned batch.
- Every container end is an `exited` record with `exitCode`, `exitedAt` and `forced`. The bridge never records a container end as `failed`; `failed` is reserved for a start, readiness or restart-budget failure before a batch. webmoat maps the batch outcome.
- Mid-task death: record, remove, reason exit; webmoat fails the unfinished tasks and may demand once on a fresh container.
- The release check accepts the owning instance only; a foreign instance gets duplicate and no stop. After a webmoat restart, the bridge marks the record unowned once the previous instance's pid and start are dead and allows cleanup; the 15-minute maximum is the backstop.
- The maximum lifetime is 15 minutes from the batch start; the batch cap is 10 minutes. A batch takes only tasks whose deadline fits before the batch deadline.

## Packaging and status

- Both modes ship. Standalone is first-class: one binary, one config root, one container definition and the same policy.
- Install: root under the profile with an environment override; binary placement; previous-copy swap; config write-once; `--no-autostart` for bridge-managed install; one marker per app root; remove keeps config, tokens and state. An install runs with the bridge stopped; `ensure` prints `managed`; a marker or record mismatch is settled by reinstalling with the matching mode.
- Restart: the OS service manager or the five-minute `ensure` watchdog, never both. The watchdog only starts the process and waits for the lock; it owns no TTL, stop or container.
- Status: plain text, fixed order, exit 0, bound at 1800 ms; the bridge timeout is 2000 ms. The lock carries pid, started at acquisition and phase; the bridge reads the lock for readiness, with `staleAfterMs` 5000, and runs status off the loop. No JSON status file.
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

## Definitions

- The web installer writes the definitions under each app root's `bridge/` directory and prints the path; the operator registers it with `foton-bridge definitions add <path>`. The bridge config lists the directories; a duplicate id is refused at load.
- Locations: `<webmoat root>/bridge/webmoat.json`, `<webmoat root>/bridge/webmoat-container.json` and `<web-agent root>/bridge/web-agent.json`. The app root follows the relay pattern.
- Definitions are keyed by `id`: `webmoat`, `webmoat-container` and `web-agent`. No definition carries a secret, host list, credential or task data.
- webmoat: managed; launch `webmoat run --config <root>/config.json --bridge-endpoint <state>/endpoint`; stop `webmoat stop` (20 s); readyTimeout 10000; stopGrace 10000; restartLimit 2; idleAfter 60000.
- container: delegated; Docker or Podman start, remove, forced stop and repair commands; probe `healthy`; maxLifetime 900000; readyTimeout 15000; stopGrace 10000; restartLimit 0; a delegated service is never restarted.
- `web-agent`: managed; launch `web-agent run --config <root>/config.json`; stop `web-agent stop` (20 s); readyTimeout 5000; stopGrace 10000; restartLimit 2; idleAfter null.
- Status channel: webmoat reports instance, phase, queue, container and last error; the bridge reports phase, deadline, reason and retries.

## Host network

- The web role is the browser-facing endpoint. webmoat's task and control listeners are loopback; its egress listener serves the container network and admits only configured sources. `web-agent`'s MCP listener is local by default. The container publishes nothing.
- The project never owns the host network: no route, portproxy row, firewall rule, task, service, registry entry, DNS record or network script; no elevation.
- One profile record: `version` 1; `active`; each profile has `id` and `kind` (`direct` or `proxy`). A direct profile carries `interface` and `port`; a proxy profile carries `url` and `target`. The record holds no secret, real address or machine name.
- A direct profile binds every usable address of the interface, IPv4 then IPv6, and rebinds when the set changes. A proxy profile opens no public listener; the client terminates TLS and forwards to the loopback front.
- A switch writes only `active`; the web role rebinds; the application does not restart; the pinned active profile wins when more than one interface is up. No fallback.
- Tailscale is a proxy profile; Nord Meshnet is a direct profile (`NordLynx` on Windows, `nordlynx` on Linux). On Windows, decline the per-program firewall prompt on the first direct bind.
- Health reports the active profile only. Exit 0 healthy, 2 invalid record, 3 unhealthy, 4 platform failure. A failed profile is reported, never repaired with admin rights.
- A new VPN is a new profile, not a code change. The full standard is `ntfy-proj/docs/specsheet/13-network-vpn-switching.md`. The web role's implementation is in `fotonfrontend-proj`.

## Cross-project

- Bridge: the only startup task and environment root; the relay is its child and sleeper. The contract is the split specsheet in `foton-api-bridge-proj/docs/specsheet/`: `02-service-definitions.md` and `06-web-stack.md`; the bridge runs the declared commands and implements no runtime API. The loader, `definitions add/list`, demand, wake, release, the relay observe path, the container bootstrap and the web stack have no code; the installed definitions stay unread.
- `fotonfrontend-proj`: the web role forwarder is a separate project. Bridged mode needs its local task-forwarding endpoint, task routes and client-id pass-through; standalone mode does not.

## ntfy reference

The ntfy project at `C:\Users\lap1user\ocdev\ntfy-proj` is the mature reference implementation for this stack. Read its `AGENT-NOTES-NTFY.md` and specsheet `00` to `13` before implementing the install, status, lock, endpoint, token, MCP shim or host network parts.
Reuse its `run`/`ensure`/`status`, root with environment override, previous-copy install and remove, config write-once, tasks and units, the five-minute ensure, plain status, token file rules and stdio MCP shim. Its spec 13 is the host network standard.

Do not copy its relay long-lived container, ntfy token, discovery, SSE, asks and forms, or the VBS runtime host start. ntfy is at 0.7.5; both deployment modes are implemented; the live install is standalone and stopped.

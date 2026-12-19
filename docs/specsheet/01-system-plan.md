# 01-system-plan.md - system plan

One Firecrawl container, run by Docker, holds everything which touches the public internet: Firecrawl, Playwright, ungoogled Chromium and a Firefox build. Firecrawl is the crawler and includes Playwright; Playwright drives the two browsers. The container holds no agent, model key, credential, screen code, task record or trusted logic.
webmoat, a single Rust binary outside the container, owns the credentials, the screen, the model calls and the container's only configured route out. Gatehouse, a managed service process and the MCP server, owns the MCP entry, admission and task records.
The stack runs standalone or under the bridge; bridged and standalone are install choices.

## Purpose

Research work arrives as subtasks: fetch these pages, answer this question, return quotations and links. The container fetches. webmoat screens what came back and decides what reaches an agent. The agents never reach the internet directly.

## Topology

Three zones, one supervisor.

The container is the untrusted zone. It runs Firecrawl with Playwright, ungoogled Chromium and Firefox, and is configured to reach the internet only through webmoat's egress listener, a forward proxy for HTTP and HTTPS. That listener is part of webmoat's process: it is not a separate service and not a component inside the container.

webmoat is the trusted zone: a single binary outside the container, split into isolated crates. It holds the model keys, makes the model calls, screens what comes back, owns the spool and runs the egress listener that is the container's only configured route out. In bridged mode it asks the bridge to start the container and calls release when a batch ends; in standalone it runs the same container commands itself.
In bridged mode the bridge supervises it as a managed child carrying no expiry of its own and stops it only at whole-group idle stop under gatehouse `idleAfterMs` 900000; in standalone the OS service manager or the ensure command starts it.

The agents sit outside both, behind `gatehouse`. `gatehouse` is the MCP entry: it authenticates each client's bearer token, admits and tracks tasks, and forwards work directly to webmoat over loopback in both modes. Nothing in the request or the reply names a container, a proxy or a bridge.

The bridge supervises webmoat and the container in bridged mode, and owns each process idle stop and the container's maximum lifetime. The batch cap is webmoat's. The bridge starts or replaces the container when webmoat demands one; webmoat itself starts in bridged mode only on the `bridge:web` lane ask, first in the start order in the next section, and no project outside this group of programs sends that ask. Start, health and restart follow the service rules.
A start request through the bridge `wake` action is distinct from operator start and demand where a start is defined: it starts the service and its dependencies in order, never resets the crash budget, and a held or exhausted wake start passes back as an MCP error to the asking tool, before any task exists; a held or exhausted demand for a batch is different and returns as a done `busy` record (Verification below).

This plan is the authority for who runs the egress listener: webmoat runs the listener, the listener is one process, there is no separate egress service, and there is no egress component inside the container.

The browsers are configured to use exactly one destination: webmoat's egress listener on the host. The container runs no resolver, and every request carries its host name to the listener. Normal browsing inside the container works because the listener carries it.

The listener can serve other authenticated clients with their own host lists. `gatehouse` identifies the client from its token and passes the client id unchanged to webmoat. Per-client host lists live in webmoat's config, keyed by client id, and `gatehouse` never sends or applies one. One listener means one log and one place to watch.

### Start and stop order

Agents do not call webmoat. The agent reaches `gatehouse`; `gatehouse` calls webmoat directly over loopback in both modes. No project outside this group of programs sits in the chain, sends start requests for it, or forwards its tasks. How webmoat starts in bridged mode is decided: on a `bridge:web` ask the bridge starts webmoat first and waits for lock phase `ready`, then starts `gatehouse`; `gatehouse` reads no bridge endpoint and is not a start requester.
Webmoat carries no expiry of its own in bridged mode, and `gatehouse` is on-demand only with `idleAfterMs` 900000 as the whole-group idle stop: the bridge starts it on a wake and shuts the container, webmoat and gatehouse down together when the idle stop expires. It retries a refused submit once and polls a running task until its record is cached, so a stop does not lose the result. Its listeners are loopback or the container network, never browser-facing, so no listener rule forces an intermediary.

The bridge is the only boot process in bridged mode: the OS starts the bridge and nothing else. The bridge starts the relay program first, and every other service (container, webmoat, gatehouse) is an on-demand service: stopped by default, started on demand under its definition policy, and shut down by the bridge when its time expires.
The first web ask starts webmoat, gatehouse and the container and is the initial web ask: the agent tool posts a `bridge:web` request through the relay sending paths, the bridge polls the queue of asks inside the relay program and decides, then starts webmoat, gatehouse and the container, telling the agent to hold on while it starts (these programs on a sleeping peer add Wake-on-LAN and a peer-bridge start, and the agent is told it will take a while) before the final answer saying both programs are ready on the relay sending path; the task itself then runs agent to `gatehouse` to webmoat directly.
The queue entry for an ask itself starts webmoat, gatehouse and the container and no relay wake is recorded for it.
One interim hold answer is sent when the bridge allows the request for a cold start (status-only args, no ETA in the sleeping-peer case); only the final answer saying both programs are ready, or a refusal answer, releases the agent. The queue entry for an ask is acked only after that final answer is delivered, and a bridge refusal starts nothing. The bridge starts webmoat first, waits for lock phase `ready`, then starts gatehouse and waits for lock phase `ready`, before the final answer saying both programs are ready.
The whole-group idle stop is gatehouse `idleAfterMs` 900000 counting from the last bridge-visible activity (bridge starting webmoat and gatehouse, webmoat demand, release or status line); webmoat has no expiry of its own, and after expiry the next episode starts again with a `bridge:web` ask. A child may start its own subprocess only as a declared exception (the relay starts its native ntfy child; webmoat drives the container commands; a client spawns the stdio shim), never as a second boot path. Start order where a start is defined: webmoat starts before gatehouse, webmoat starts before the container, and the container starts only when webmoat demands it, after webmoat's listener is bound.
Stop runs in reverse: the container is released first, then webmoat stops, then gatehouse.
In bridged mode the bridge decides whether to allow or forbid the container before webmoat starts; that decision lives only in the bridge project. It uses a fixed allow list keyed by the target project in the lane envelope (the session is recorded when present; lane arguments are never inspected for identity). A project not on the list, or no list at all, is refused. The bridge records the project, session, decision, time and expiry (decision time plus `idleAfterMs` 900000), keeps no URL, query or result content and reads no webmoat control token. This project has no client for that decision and builds none; the agent's spontaneous `bridge:web` request is the only input.
Standalone has no bridge: `gatehouse` calls webmoat directly over loopback, and the OS service manager or the five-minute ensure command starts webmoat, never both.

## Why the agent stays outside

An agent with internet access and a model key is the combination an injected page needs: a reader that can be instructed, a credential worth taking, and a channel to send it. Putting OpenCode in the container would create exactly that, while placing the filter and the secrets in the same zone as the browser that a page can exploit.

Keeping the agent outside removes the target and the channel in one move. The container then has nothing worth stealing and no way to act on an instruction; the worst it can do is return malicious text, which webmoat screens before any agent reads it.

The client profile is part of that boundary. The client is sandboxed and tool-less: only the MCP transport, no shell, browser, resolver or key. An ordinary coding agent is outside the supported profile. The no-capability claim holds; the screen is the second layer.

This is also why the container does not carry the injection scanner: a filter inside the zone it filters is advice, not control.

## Base image

Minimal Ubuntu 26.04, headless. No desktop, no X server, no display manager: the browsers run headless and the container smoke writes PNG files, so a graphical stack would add image size and idle processes without serving this workload. Nothing outside the image runs a browser or Playwright.

Firecrawl is the container's crawler. The image carries Firecrawl, which includes Playwright, and the ungoogled Chromium and Firefox builds. Its Playwright service runs on Node.js inside the container. Outside the container, webmoat and `gatehouse` are Rust binaries; a standalone install has no Node, Python, JavaScript runtime or package manager.

The base consumes no meaningful CPU at idle. Threads are consumed by the browsers: each runs a process per site and per renderer, and capture throughput stops improving at roughly four cores while memory becomes the limiting factor. Two to four vCPUs and six to eight gigabytes of memory fit this workload.

## Components

| Component | Role |
|---|---|
| Firecrawl | Playwright service on Node.js; includes Playwright |
| Ungoogled Chromium | default engine; pinned portable build at a fixed path |
| Firefox | second engine; Playwright's patched build at the pinned Playwright revision |
| Playwright | drives both engines for Firecrawl's browser service; the container smoke writes one PNG per engine |
| webmoat | trusted single binary: model keys, control token, screen, model calls, spool, egress listener in the same process; owns the container in standalone, demands it from the bridge in bridged mode |
| gatehouse | gatehouse, a managed service process and the MCP server: MCP entry, admission, client tokens, task records; on-demand in bridged mode, started and shut down by the bridge at expiry |

Egress runs inside webmoat; the container holds nothing that proxies traffic.

Chromium is the default engine. Firefox exists because some sites behave differently by engine, and a second rendering path costs one pinned build rather than a second stack. Playwright receives Chromium through the `executablePath` launch option; `CHROMIUM_PATH` is this project's variable and the launcher maps it to that option, because Playwright has no lookup of its own.
Firefox is Playwright's own build at the pinned revision; a stock Firefox package cannot be substituted, because Playwright's Firefox speaks a patched protocol.

webmoat and `gatehouse` are specified in their own documents. This one describes only their place in the flow: webmoat holds the model keys, supplies the host list to its own egress listener, and is the only source of content for `gatehouse`, which reaches it over loopback in both modes. The listener is the only egress path the container's browsers are configured to use, and the container is one of its clients.

## Firecrawl

Firecrawl is the container's crawler. It includes Playwright and runs ungoogled Chromium and Firefox. Its two Playwright services run on Node.js; no API, worker, PostgreSQL, RabbitMQ or Redis runs inside. A fixed entrypoint script reads task files sorted by mtime with filename tie-break, submits each task's URLs in order directly to the two Playwright services, writes one result file per task with one entry per URL, and waits for the end marker, then exits. It makes no decisions and holds no state.

The image is specified in `docs/specsheet/04-firecrawl-container.md`.

The container smokes serve a local test page from `e2e-smoke-tests/`; no test page server is built into the shipped image.

Firecrawl returns the rendered HTML; webmoat screens it.

## Network behaviour

Outbound access is ordinary HTTP and HTTPS, carried by webmoat's egress listener. Firecrawl, Playwright and the browsers are configured with its address as their only proxy.

The listener allows a list of hosts and refuses the rest, logging both outcomes. The list is per client, keyed by the authenticated client id: the container's holds the scraping targets and nothing else, while another client has its own list. `gatehouse` passes the client id unchanged and never sends or applies a host list. Package registries belong to the build, which runs under its own network policy and is not part of the runtime list; the running container needs no apt, npm or release host.
A refused host is visible in the log with the requested name, which makes a misconfiguration and an attempted exfiltration look the same until it is read.

Name resolution: the container has no local resolver and no usable nameserver. The runtime `/etc/resolv.conf` lists `127.0.0.1` from the definition `--dns 127.0.0.1` (where nothing listens, so host nameservers stay out) and the image carries no resolver config; Chromium runs with DNS over HTTPS disabled and no host-resolver rule (the pinned build fails IP-literal resolution under that rule), and both engines run only with the Playwright service proxy context. Names therefore travel in the request to the listener, which resolves them on the host. A program that insists on resolving locally fails, and nothing falls back to a second path.

For this container the listener applies destination policy and nothing more. It does not read page bodies; the screen that reads them runs in webmoat on the returned bytes, where it can attach warnings to the screened JSON object.

No TLS interception. The listener tunnels HTTPS after checking the target host name, so it sees names and byte counts, not page content. Screening happens on the returned bytes inside webmoat. Terminating TLS would break certificate pinning and place the listener inside the trust boundary of every site, which is a poor trade for content it already receives in clear form.

Inbound traffic: nothing is published from the container. It reaches out through the listener and returns its results to webmoat. Readiness is checked from the host, so no health port is published either; see Container lifetime.

### Host network

This group of programs owns no browser-facing endpoint. webmoat does not own a host-facing listener: its task and control endpoints are loopback, and its egress listener belongs to the container network. The Firecrawl container publishes nothing. `gatehouse`'s MCP listener is local by default; a remote bind is an agent-facing option, not reachable from a browser.

Host network switching follows the ntfy standard for whichever project owns a browser-facing listener; this group of programs owns none and performs no switch. For host network state this project writes no route, portproxy row, firewall rule or DNS record and never elevates; the only tasks or units it registers are the ensure-only startup entries in Deployment modes.
The host firewall follows ntfy spec 14: this project writes no rule, requests none and depends on none. On Docker Desktop the egress listener binds loopback and needs no rule. For a non-loopback bind the only accepted rule is administrator-owned and never applied by the project: program, TCP, the listener port, the exact observed source address, the adapter pin on a physical adapter, and no edge traversal. Leave any Windows prompt for a non-loopback listener unanswered and delete any prompt-created set elevated; the top README carries the operator lines.

The full standards are `ntfy-proj/docs/specsheet/13-network-vpn-switching.md` and `14-security-firewall.md`.

## Content pipeline

Firecrawl fetches the page inside the container and writes its content to the spool. webmoat cleans, screens and packages that content into the screened JSON object. The screened JSON object stays internal to webmoat; the agent receives a short answer record, never a page. Screening is deterministic and never makes a model call.

Screening, in order:

1. Decode with an explicit charset, falling back to UTF-8 with replacement.
2. Drop script, style, iframe, object, embed and SVG payloads. Visible text remains. Hidden text is kept apart and marked, because hiding is a signal.
3. Remove zero-width characters, bidirectional controls and the Unicode tag block, and report how many were removed.
4. Normalise whitespace, cap the length and record the truncation.
5. List links apart from prose, so a URL cannot pose as a sentence.
6. Apply injection detection from a separate crate in the trusted zone. The detector is deterministic code with its own tests and a measured miss rate; the rule set is not fixed here, and the fixture set keeps the miss rate visible.
7. Attach source details: final URL, redirect chain, status, content type, sizes and every warning.

The screened JSON object has separate fields for text, links, hidden text, warnings and source details. webmoat builds the record from it: a short answer, quotations with source URLs from the allowlisted hosts, and the warnings attached. A result that carries injection markers can be withheld, downgraded or reviewed rather than trusted.

Firecrawl renders with scripts on and no per-task switch. Capture happens after network idle under a hard page cap, and the screen sees the post-script DOM; the container is the boundary.

## Output path

Nothing leaves the container except a fetch result addressed to webmoat. webmoat decides what leaves the trusted zone: a fixed record with an answer, quotations with source URLs from an allowlisted set of hosts, inherited warnings and hard length caps. HTML, images and free markdown are not forwarded, because they carry data that filters read poorly.

webmoat keeps the model keys and makes the model calls. The container never sees a credential, and the agents never see raw fetched bytes.

A result crosses on the spool. webmoat writes `in/<task-id>.json`; the task file names the engine, with Chromium as the default. The container reads the file read-only and writes `out/<task-id>.json`, through a `.part` name followed by a rename, so a reader never sees a partial file. The result envelope carries the task id, the engine and one entry per requested URL, each with status, final URL, redirects, content type, byte count and body.
webmoat validates every field against the task and the host list and screens the body; request and result files are deleted at batch end and on every webmoat start. The spool is a dedicated host directory, sized for one batch and used for nothing else; webmoat and the entrypoint both enforce the per-file limit, so an oversized result is refused rather than written to the host and a page over its body budget is recorded as an `oversize` error. The channel is host-local, so webmoat and the container share a host; a split across hosts is outside this interface.

The agent-facing result is separate. `gatehouse` holds it in memory until read, within the result retention cap, and task records persist metadata only: client id, task id, state, timestamps and outcome. No question or answer content is logged or written to persistent state; a gatehouse restart drops unread results and marks them lost.

## Injection handling

No screen detects every injected instruction. The design assumes some hostile text arrives and limits what it can do.

1. No agent sits inside the container, so fetched text cannot issue an instruction to anything with tools.
2. The screen marks suspicious content and keeps its flags attached to the screened JSON object through the whole pipeline, so webmoat can withhold or downgrade a result whose source carried warnings.
3. The screen is a filter with a measured miss rate, not a certificate. The fixture set in the verification section exists to keep that rate visible.
4. The listener bounds destinations, which makes exfiltration a matter of reaching an allowlisted host rather than any host.
5. The agent's prompt marks fetched text as data, and the record keeps the answer, quotations and warnings apart, so an instruction cannot masquerade as metadata. The screened JSON object itself stays inside webmoat.

## Runtime isolation

- Unprivileged container: `--cap-drop ALL` with only `SETUID`, `SETGID` and `KILL` returned so the root s6-overlay supervisor can drop services to the dedicated non-root user `webmoat` and stop them, `no-new-privileges`, a read-only root filesystem, and tmpfs for the writable directories. The entrypoint, init-proxy and both Playwright services run as that user and both browser sandboxes stay enabled (spec 04, spec 05); the container is the process boundary.
- One spool directory from the host, split into `in/` for task requests, read-only, and `out/` for results, writable. No other mount, no home directory, no repository, no container socket, no host credentials.
- Memory, CPU and process limits, so a runaway browser cannot starve the host.
- The browser profile lives in tmpfs and disappears with the container.
- The container keeps no task data across its life: the browser profile and temporary files are tmpfs. Task files live in the host spool and are deleted at the end of the batch and on every webmoat start. The bridge's maximum lifetime is a backstop in bridged mode, and webmoat applies the same maximum in standalone; a container runs per batch and is created or replaced before the batch and removed after it; see Container lifetime.

The container is not a virtual machine. The kernel is shared, so a kernel exploit leaves it. Treat it as containment of ordinary compromise, which is what a browser in the internet path produces, not as a boundary against a targeted attacker.

## Image and build

Base: minimal `ubuntu:26.04`, pinned by digest. The Firecrawl, browser and Playwright dependency chains expect glibc, which is the practical reason Alpine is not used.

Build stages:

1. System packages for the browsers, from a dated Ubuntu snapshot.
2. The Firecrawl Playwright service and its Node.js dependencies at fixed versions.
3. Ungoogled Chromium from a pinned portable archive at a fixed path, and Playwright's Firefox build at the revision matching the pinned Playwright package.
4. The container smoke in `e2e-smoke-tests/`, run after the image is built: render the local test page in both engines, write a PNG from each, compare each size against a threshold, and fail the check below it.

Versions are pinned, the Firefox build is the revision Playwright expects, and the finished image is referenced by digest.
Two builds from the same pins give one digest only when the inputs and the image metadata are fixed: the apt sources point at a dated Ubuntu snapshot rather than the moving archive, every download (Firecrawl, Node.js, Playwright, the Chromium build and the Firefox build) is pinned by checksum, and the build passes `SOURCE_DATE_EPOCH` as a build argument and `rewrite-timestamp=true` to the exporter so the image configuration carries the snapshot date instead of the build time.
The build runs under its own network policy, separate from the runtime allowlist: it may reach the snapshot archive, the Node.js distribution host, the npm registry, and the Chromium and Firefox release hosts, and none of those is in the container's runtime list. The build runs detached with logs, since it exceeds a minute.

## Task flow

1. `gatehouse` accepts the task from the agent, authenticates the client and forwards it directly to webmoat over loopback. The task JSON body carries URLs and a query, the engine, the budget, the deadline, the output schema, the client id and the task id; the agent may set the URLs, the query and the engine, and the server clamps budget and deadline.
2. webmoat owns the queue and forms the batch. It writes task files into the spool and demands a start; in bridged mode the bridge creates or replaces the container, in standalone webmoat runs the same command when a batch starts. The entrypoint submits each task's URLs in order to Firecrawl; the batch is serial.
3. Results return to webmoat, which screens them, builds the screened JSON object and then the answer record.
4. webmoat makes the model calls and returns the record to `gatehouse` directly over loopback; `gatehouse` tracks the task, polls it until the record is cached, holds it in memory until read within the result retention cap and returns it to the client. Task records persist metadata only. The screened JSON object never leaves webmoat.
5. webmoat writes the end marker and calls release when the queue is empty or the batch cap is reached; in bridged mode the bridge stops accepting demands, waits 10 s for the exit, reads the code and removes the container. The maximum lifetime ends a container webmoat abandoned by crashing or hanging; the bridge marks the record unowned once the old pid and start are dead and allows cleanup. The 15-minute maximum is the backstop, not the cleanup path.

Tasks enter only by the agent-initiated path above: gatehouse `ask` over MCP. There is no web-initiated incoming task, web-side trigger or sender, and no ingress that delivers web-originated text into an agent session; that direction was rejected outright by owner direction on 2026-12-19 and is not part of this stack. This concerns only a web-initiated ingress channel and leaves the built agent MCP path and the live relay web route (agent MCP to gatehouse `/mcp`, spec 08) unchanged.

## Container lifetime

One Firecrawl container per batch. In bridged mode the bridge creates it before the batch with the declared start command, so a leftover container from a crash is replaced rather than reused, and removes it with the declared remove command after the release; in standalone webmoat runs the same command when a batch starts. The start command runs only at batch start, and a repeated start request while the batch is active changes nothing, so a start never meets a live batch.
One program in charge of the container at a time; a mode switch finishes or cancels the batch, lets the Firecrawl container end or forces it, clears the record and starts the other program in charge.

The lifetime is a maximum, not an idle timer. It is fixed at batch start at fifteen minutes and never renewed: a status read, a heartbeat or a repeated start request does not move it. A batch is capped at ten minutes by webmoat, so the fifteen minutes are a backstop over the batch cap and apply only to a batch that webmoat abandoned by crashing or hanging.
The maximum lifetime lives in the bridge's Firecrawl container definition in bridged mode and in webmoat's own policy standalone; the Firecrawl container cannot extend its own life.

Readiness is the declared health probe, not a TCP connect. The image defines a HEALTHCHECK that proves the entrypoint is alive and the spool is mounted; it reads the request directory and checks a heartbeat the entrypoint updates in tmpfs, and it does not render a page. Healthy means that check passes. A missing Firecrawl container is absent, not unhealthy. Nothing is published, so no port can be probed, and a healthy egress listener would say nothing about the Firecrawl container.

A Firecrawl container that ends a batch by itself is noticed before the maximum lifetime. webmoat writes an end marker into the spool when the queue is empty or the cap is reached, then calls release.
In bridged mode the bridge stops accepting start requests, starts a 10 s deadline and waits for the exit; the entrypoint finishes its queue and exits 0. The bridge polls the runtime state every 5 s, reads the code when the exit is observed, and runs the declared remove command. This is `remove`, not `stop`.
An exit before release is an early end: the bridge records it as `exited` with the code, removes the Firecrawl container and webmoat marks the unfinished tasks `container_expired`; tasks whose deadline has not passed are retried once on a fresh Firecrawl container, which one demand requests. The bridge never records a Firecrawl container end as `failed`. The maximum lifetime is only a backstop for a container that neither exits nor is released; it does not detect a normal end.

Every task carries its own deadline; the batch takes only tasks whose deadline fits before the batch deadline, and webmoat and the entrypoint enforce it, so a slow page is cut off by the task rather than by the lifetime. A lifetime that ends mid-task is a defined failure: webmoat records the bridge phase, marks the task `container_expired`, ignores any `.part` file and does not retry; a container end other than a lifetime expiry may retry once on a fresh container when the task deadline has not passed, which the start creates.
A forced removal is recorded with `forced: true`; 137 and 143 are forced, not failed.

In bridged mode webmoat releases the Firecrawl container and the bridge executes the release and removal; in standalone webmoat runs the same stop policy itself. The one bridged exception is the repair for an unreachable bridge: webmoat may run the declared `repair` command itself as a last resort, and it releases before the next demand so the bridge reconciles its record before anything starts.

## Deployment modes

Both modes ship and both are permanent. Standalone, the OS service manager or the five-minute ensure command starts webmoat, and `gatehouse` runs under its own service manager; webmoat owns the Firecrawl container.
Bridged, the bridge owns webmoat's start, stop, health, idle stop and restart, owns the Firecrawl container's lifecycle and maximum lifetime, and as the only boot process and parent of the environment starts the relay program first and every other service as an on-demand service on wake or demand under its definition policy; the initial web ask arrives through the relay sending paths (`bridge:web`) and starts webmoat, gatehouse and the container, after which traffic runs direct. The whole-group idle stop is gatehouse `idleAfterMs` 900000 from the last bridge-visible activity; webmoat has no expiry of its own and the container keeps `maxLifetimeMs` 900000 per batch.
Bridged and standalone are install choices: `install --no-autostart` removes the autostart, writes one marker per app root as `{"version":1,"mode":"managed"}` and skips the start; plain install deletes the marker and restores the autostart. The marker is the installer's local autostart state and the bridge never reads it; the bridge record wins for which program is in charge, and a mismatch is settled by an install with the matching mode. The handoff to managed is a planned stop, `install --no-autostart`, then a start under the bridge.
A managed install runs with the bridge stopped, stops a live instance and starts none. Each binary carries its own installer. Install refuses before any change when its own executable beside the installer is missing, stops a live instance before replacing the executable, copies the executable only when its bytes differ (keeping the canonical `.previous` copy, or `.previous.N` from 2 to 9 when a running image holds the name, and restoring the backup on a failed copy), writes configs only when absent, rewrites its bridge definitions on every install, and prints its plan under `--dry-run` without writing or stopping anything.
Plain install registers startup entries that run `ensure` only, never `run` directly: one Windows task per binary with a logon trigger and a five-minute repeat trigger, and on Linux one oneshot startup unit plus one five-minute timer per binary. When no systemd user session answers, install writes no unit and warns that there is no autostart. Remove stops the instance, deletes the entries naming its root folder and the executable with its previous copies, and keeps every other file in that root folder. Install and remove exit 0, 2 or 4. The full rules are in specs 02 and 03 sections 2 to 4.
The Docker host setup is an operator step completed before the first batch: the Docker engine running, the `webmoat-net` network created, and on Docker Desktop the VM resource settings applied; Linux has no Desktop step. The installer and README record the requirement, and the standalone start path checks the network before running the container start command, failing the batch `container_start` with the create command when it is missing; in bridged mode the bridge's declared start command carries the failure. No shipped program creates the network (the Phase 5 smoke runners create `webmoat-net` when it is missing, so the smoke check does not prove the missing-network failure).
On Docker Desktop the engine starts with `docker desktop start` and returns when it answers. In bridged mode the bridge runs the declared container start; standalone, webmoat checks the network, then runs it.
On a managed root folder `ensure` reports `managed` and starts nothing, and the bridge runs `run` directly. One program in charge of the container at a time; a mode switch finishes or cancels the batch, lets the Firecrawl container end or forces it, clears the record and starts the other program in charge.
A process the bridge did not start is reported as not started by the bridge and is not adopted. Bridge integration is lifecycle only: the bridge starts `run`, stops through the declared stop commands, reads the lock for readiness (pid and canonical exe, `started` within 30 seconds, then phase) and runs plain `status` as a separate display command, always exiting 0 and never using it for readiness. It calls no web `/v1` route and reads no control token; demand and release are pushed by webmoat on the bridge line protocol, so no relay-style wake poll is added here.
The installer writes its bridge definitions under each app root folder's `bridge/` directory and prints the path (unlike the relay installer, which writes none); the operator registers it with `foton-bridge definitions add <path>`, and the installer never edits the bridge config.

## Failure modes

- webmoat down: every fetch fails fast; in bridged mode the bridge reports the service down, standalone the ensure command starts it. This is intended, since a permissive fallback would defeat the design.
- gatehouse down: clients get a transport error; in bridged mode the bridge restarts it within its budget, standalone the service manager or the ensure command does, and unread results are lost.
- Host list too narrow: pages load without their subresources, and the log names each denied host.
- Browser crash under memory pressure: the task fails with a report; the container is removed and replaced rather than repaired in place.
- Screen unavailable: the task stops rather than passing unscreened content onward, because the screen is the only barrier before an agent.
- Container returns a malformed or oversized result: webmoat rejects it, logs the reason and keeps the task marked failed rather than partially successful.
- Container ends mid-task by maximum lifetime: webmoat reports `container_expired` with the bridge phase and reason `lifetime`, discards partial files and does not retry.
- Container exits before release with a non-zero code: the program in charge records an `exited` record with the code and time, removes the container, and webmoat maps the batch outcome; unfinished tasks whose deadline has passed fail `container_expired`, and those whose deadline has not passed retry once on a fresh container. A forced end carries `forced: true`; a container end is never recorded as `failed`.
- Leftover spool files: requests and results left by a stopped task are deleted by webmoat's startup deletion of spool files and at batch end.
- Standalone webmoat down: the service manager or the ensure command starts it; a live container is drained or forced by webmoat's own policy.

## Verification checklist

- A name lookup inside the container fails: it has no usable nameserver.
- A request for an allowlisted host succeeds through the listener.
- A request for an unlisted host fails with the name recorded.
- The listener serves a second client under a different host list, and the container's list stays narrower than that client's.
- The listener log holds names and byte counts, and no page content.
- The container holds no model key: its environment, its mounts and its image contain none.
- Both engines launch from their configured paths and render the smoke page.
- The root filesystem reports read-only; the spool result directory is the only writable host path, `/tmp` and `/run` are tmpfs, and the request directory is read-only.
- Resource limits hold under a deliberate browser loop.
- A stopped container fails readiness while the egress listener still answers, so the probe cannot pass on the listener alone.
- A fetch through the listener succeeds with the host name carried in the request.
- A create after a simulated crash replaces the stale container instead of starting it.
- A container that exits after the end marker is recorded as exited and removed before the maximum lifetime.
- A container stopped mid-task leaves no readable result and webmoat reports a defined lifetime failure.
- A webmoat restart removes leftover request and result files.
- The screen fixture set, at least twenty samples across the categories above, produces the expected flags, with misses recorded as a baseline.
- A record carries source details, warnings and truncation markers for a page that triggers each.
- webmoat refuses to build a record from an oversized field or a non-allowlisted source URL; `gatehouse` checks JSON fields and types, size and ids only.
- An MCP client with a valid per-client token receives the record; a missing or revoked token is refused.
- `gatehouse` holds an unread result in memory and drops it on restart as lost; task metadata survives.
- Firecrawl fetches a listed host and returns its content; webmoat screens the text.
- A second task waits behind the first; the batch is serial.
- In bridged mode the bridge supervises both binaries as parent and webmoat demands the container when a batch starts; a held or exhausted demand returns as a done `busy` record, never as an MCP error.
- In standalone `gatehouse` reaches webmoat over loopback with no bridge.
- A managed root has no autostart, `ensure` reports `managed`, and the bridge starts `run` directly; a standalone root still starts through the service manager or the ensure command.
- The installer writes its `bridge/` definitions and prints the path; the operator registers it and a duplicate id is refused.
- The image builds twice from the same pins, with the dated snapshot and the fixed timestamp settings, and yields the same digest (proven at the Phase 3 build and again under Docker).

## Open items

The deferred items are recorded with the responsible project named in docs/HISTORICAL-PHASE-0-DISCUSSION.md step 8: the bridge project settled the container allow-or-forbid decision (a fixed allow list by target project, with no client code in this project), and later settled the hash field (`bodyHash`, BLAKE3), shipped on the loopback hop and gatehouse `/mcp` as a head field (spec 08); keying is parked and stream format and file attachments are deferred there;
screen severities stay at v1 until a broader corpus changes them with a new baseline, quota values stay at the spec defaults (kept through the Phase 5 check run, unchanged) and parallel pages wait on further measurements, service trimming measured and landed in spec 04 and the three image proofs from the Phase 3 build and the Docker rebuild, and a multi-user service token stays open here; loopback task routes are loopback-trusted in v1 (spec 02 section 4).
Names, install layout, the crate split, the common process behaviour, the two contracts, the container interface, supervision and bridge-facing work and the build sequence are decided in docs/HISTORICAL-PHASE-0-DISCUSSION.md steps 1 to 9, Phase 0 is closed, and the decisions are integrated into specs 01 to 06; `07-mcp-surface.md` carries the MCP surface and agent guidance and `08-traffic-hashing.md` carries traffic-integrity hashing. `docs/specsheet/04-firecrawl-container.md` settles the image, its capture settings and its healthcheck. The runtime captures no screenshots; only the container smoke writes PNGs.
The service-level decisions are in `AGENT-NOTES-WEBCONTAINER.md`, and the service internals are in `02-webmoat.md`, `03-gatehouse.md` and `06-prompt-injection-defense.md`. The bridge interfaces are `foton-api-bridge-proj/docs/specsheet/02-service-definitions.md`, `04-readiness-and-lifecycle.md` and `06-web-stack.md`; bridge spec 10 is the relay control line only and adds no route to this group of programs, and bridge spec 11 defines the `bodyHash` pin and the fields that carry it, which specs 02 and 03 ship.

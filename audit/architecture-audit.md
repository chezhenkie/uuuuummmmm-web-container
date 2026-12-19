# Architecture audit

Status: findings for the architecture discussion. No decision is taken here and no specification is changed by this audit. Names are plain in this repository.

Phase 0 disposition: Phase 0 is closed and building starts at phase 1 (`docs/HISTORICAL-PHASE-0-DISCUSSION.md` steps 1 to 9, `docs/HISTORICAL-BUILD-PLAN.md`). This audit is retained as findings history and is not a build instruction. Findings 1 (forwarding hop removed), 4 (webmoat carries no expiry; gatehouse `idleAfterMs` 900000 is the whole-stack TTL), 5 (standalone first on the same declared definition) and 6 (model success stays a hard requirement until standalone evidence argues otherwise) are settled there. Finding 7 is settled in step 2 (shared crates) and steps 4 and 5 (cap and provisioning ownership). Finding 3 (service trimming) is settled by the Phase 3 measurement landed in spec 04.
Findings 2 (multi-user service token) and 8 (parallel pages and client switching) stay open only as recorded in step 8: loopback-local task routes with no caller authentication in v1, and parallel pages waiting on further measurements. The repository layout pass the last section calls open is done.

Superseded note added 2026-12-12 (findings below unchanged): the `web-deploy` row, the nine-services count at line 23, the start-requester clause in finding 1, and decision 1 are settled - no separate deploy binary in 0.1.0, installer subcommand per binary (read 'per binary' at line 26); bridged start order per Phase 0 step 7.2; the container service set after Phase 3 trimming is `init-proxy`, both Playwright services and the entrypoint, with no Firecrawl API, worker, PostgreSQL, RabbitMQ or Redis. The bridge's definition loader, demand, release and web stack are built in the bridge project since, so finding 5's build-order premise and the 'first step built' row are history.

Scope: the specifications in this repository (`docs/specsheet/02-webmoat.md`, `docs/specsheet/03-gatehouse.md`, `docs/specsheet/01-system-plan.md`, `docs/specsheet/04-firecrawl-container.md`), the published map (`docs/index.html`), and the bridge contract this stack answers to (definitions, lifecycle, and the web stack chapter). The audit ran before anything was built, so every finding is about the design on paper, not about observed behaviour; Phases 1 to 5, and the Phase 6 fake-first line client, have since been built against the settled decisions above, and this file stays as findings history.

## Binary and process count

The design names these host executables:

| Executable | State | Long-running process |
|---|---|---|
| `webmoat` | specified here | yes, webmoat |
| `gatehouse` | specified here | yes, gatehouse, a managed service process and the MCP server |
| bridge | external project, first step built | yes, in bridged mode only |
| `web-deploy` | proposed on the map only | no, install and remove only |

The CLI subcommands (`status`, `stop`, `ensure`, `reload`, `cancel`, `token`, `check`) belong to the binaries webmoat and gatehouse, and the per-client stdio shim is a `gatehouse mcp` subcommand, so those add processes but no binaries. Processes are the real cost. In bridged mode the operating system starts the bridge, which starts gatehouse and webmoat, plus one container per batch holding nine supervised services (see the container finding below), plus one shim process per client directory.

Two binaries, webmoat and gatehouse, are defensible: webmoat holds model keys and host lists and reads fetched pages, while gatehouse holds client tokens and reads agent requests, so the secrets and the untrusted inputs sit in different processes with different lifecycles (gatehouse stayed running, webmoat stopped when idle). On a single-user host both run as the same user, so the separation is about blast radius and failure isolation, not an operating-system boundary.
A third host binary (`web-deploy`) is not justified yet: installing both roots without linking gatehouse code is the only argument for it, and a deploy subcommand in each binary, webmoat and gatehouse, or one deploy mode linked into both, reaches the same place with one fewer executable to version and place.

## Findings

### 1. The external forwarding hop in bridged mode

Bridged mode routed every task agent to gatehouse to an external UI server to webmoat, and that server was also the only sender of the start request (the bridge's name for "start this service now", distinct from an operator start). Standalone mode proves gatehouse can call webmoat directly over loopback. The external server's own jobs are the browser interface and browser sign-in, which are a real product, plus forwarding tasks unchanged and sending the start request.
Only the forwarding touched this stack, and its one benefit, being the only start requester, was a policy statement rather than an enforced boundary: the bridge line protocol carries no credential, so any local process can send the same line. The cost was a second project's endpoint contract, duplicated body caps and timeouts, and one more failure point on every task. Decision since taken: the hop is removed, gatehouse calls webmoat directly in both modes, and no sibling UI project has any interface with this stack. How the webmoat starts in bridged mode remains open pending that recording (bridge spec 06 names no start requester).

### 2. Task routes have no caller authentication

The webmoat's task routes (submit, read, cancel) carry no token. Quotas and per-client host lists are keyed on the client id string inside the task envelope, which the caller asserts. The control routes do carry the per-process token, so the design protects `status` and `stop` while leaving the powerful routes (internet fetching, model spending, reading finished records) open to any process running as the same user on the same host. The webmoat specification states this plainly in its local-surfaces section, including that a multi-user host would need a service token the design does not provide.
Open decision: authenticate gatehouse as caller, for example with a shared secret file under the root folder, or state the accepted risk in a threat model where a reader will actually see it.

### 3. The container runs a crawl platform as a synchronous scraper

One container serves one batch of at most eight tasks, serially, one client at a time. Inside it, nine services start under a supervisor: PostgreSQL, RabbitMQ, Redis, two Playwright services, the Firecrawl API, the Firecrawl worker, a proxy setup script that runs once and exits, and the entrypoint script that reads the spool. The entrypoint calls the Firecrawl API synchronously per task, so the database queue, the message broker and the cache sit idle between the entrypoint and the browser.
The design itself shows the shorter path exists: the Firefox engine calls its Playwright service directly and bypasses the API and worker entirely, while Chromium goes through API, worker, queue and broker. Requests also ask only for rendered HTML, so the crawler's extraction features are unused. All six listening services must pass one healthcheck inside a ready timeout of 15 seconds that is still marked provisional. Open decision: measure whether the entrypoint can call both Playwright services directly and drop the API, worker, PostgreSQL, RabbitMQ and Redis, keeping the full Firecrawl stack only if a used feature requires it.

### 4. The webmoat stops itself after 60 quiet seconds

In bridged mode the bridge stops webmoat 60 seconds after the last batch ends (its idle expiry), then starts it again on the next start request. It is the only service that idles out: gatehouse kept running, and the bridge and relay kept running. The recorded reason, that webmoat running all the time would be a second browser-facing listener, does not hold, because its listeners are loopback and the container network and never face a browser.
The costs are concrete: the first task after a quiet minute pays a service start (up to 10 seconds) plus a container start (up to 15 seconds), held and exhausted states surface to agents as errors, and gatehouse carries background polling machinery whose only job is to cache a finished record before the idle stop lands. Open decision: keep webmoat running like gatehouse and measure the startup cost it avoids, or keep the idle stop and record what it buys.

### 5. Standalone mode implements container supervision twice

In bridged mode the bridge starts, probes, stops and removes the container and enforces its maximum lifetime. In standalone mode webmoat reads the same container definition and runs the same declared commands itself, with the same caps applied directly. One container lifecycle therefore has two implementations to keep in step forever, plus a mode-switch ceremony (finish or cancel the batch, clear the record, reinstall with the matching marker) to move between owners. The reference stack avoids this form: its relay owns its child process in both deployment modes and the manager only starts the relay.
Our build order also runs against the headline topology: standalone ships first, while the bridge's web stack is the last build step in its own plan and the bridge itself is still at its first step (no definition loader, no demand, wake or release handling, no child paths for these services). Open decision: accept the duplication with a named sunset condition, or ship standalone as the bridge binary carrying only these definitions, so one supervisor code path serves both modes.

### 6. A model failure discards a successful fetch

The webmoat screens the fetched page, then makes a model call, then checks quotations, and only then builds the record an agent receives. A missing model key or a provider outage at that last step completes the task as failed, and the screened text is thrown away even though fetching and screening succeeded. The short, quotation-led record is the product, and framing fetched text as untrusted data for the model is part of the injection defence, but coupling every task to model availability is a choice. Open decision: allow a screened-text record (capped, warnings attached, no model call) as a degraded result, or keep model success as a hard requirement for every task.

### 7. Duplicated settings and provisioning between webmoat and gatehouse

Task caps (maximum URLs, body bytes, answer tokens, deadline, query length) are configured in the configs of webmoat and gatehouse and clamped twice, once at admission and once at webmoat. A client must also be created by hand in two places, the gatehouse token store and the webmoat client map, and a mismatch surfaces only at the first task as an internal error. The lock, endpoint file, control routes, status rows, `ensure` start and `stop` command sections are near-verbatim in both specifications, and the shared crates that would prevent the drift (the map proposes `core`, `control`, `types` and `definition`) are still an open milestone.
Open decision: settle which service owns each cap, provision a client in both stores in one step, and settle the shared crate split before writing the second binary, gatehouse.

### 8. One client per container, revisited later

A batch holds one client's tasks because the container's proxy credentials bind it to that client's host list for the container's whole life, which is sound given the listener design. The cost is a cold container start on every client switch, with round-robin fairness between clients still served serially. Per-task proxy credentials with the listener switching the active list per request could keep one container warm across clients, but the container sees the current credentials either way, so the gain is startup time, not isolation. Revisit only with v1 measurements in hand.

## What is sound

The zone split is the core of the design and should not be reopened casually: nothing holding a key, a token or an agent runs inside the browser container, and screening runs outside the zone it filters. Single egress ownership in webmoat, with no resolver in the container and the listener resolving once and connecting only to the vetted address, is a sound SSRF and DNS-rebinding defence. The token forms (hashed per-client bearer tokens, per-process control tokens, model keys by file or environment reference) follow a proven pattern. A standalone mode that works without the bridge is the right first build.

## Decisions for the architecture discussion

1. Binary map: keep two binaries, webmoat and gatehouse, and settle whether install is a third binary or a subcommand per gatehouse.
2. External forwarding hop: keep it, or remove it and call webmoat directly in both modes. (Since decided: removed.)
3. Caller authentication for the webmoat task routes, or a written accepted risk.
4. Webmoat start: on-demand start, or idle stop with a recorded benefit.
5. Container diet: full Firecrawl stack, or Playwright services plus entrypoint only.
6. Standalone duplication: accept with a sunset condition, or one supervisor for both modes.
7. Model coupling: hard requirement, or a screened-text degraded record.
8. Ownership of duplicated caps and client provisioning, and the shared crate split.

## Repository layout

Written before anything was built, when this repository was still a document set. The repository pass is done (Phases 1 to 5 and the Phase 6 fake-first line client are built in the layout recorded above), and the audit folder remains its structural record.

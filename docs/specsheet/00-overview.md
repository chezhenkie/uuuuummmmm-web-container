# 00-overview.md - webmoat, gatehouse and the container

## Header

- Title: webmoat, gatehouse and the container - screened web access for agents, through a disposable container.
- Purpose: the reference for the system: webmoat that screens fetched pages and makes the model calls, gatehouse that admits agents and hands out records, and the container that touches the public internet. Phase 1 is built: both binaries run their startup commands and lock and endpoint handling (root folder, lock file, control endpoint, strict config, status, stop, ensure and installer). Phase 2 is built in both halves (gatehouse: token CLI, MCP ask and result over rmcp, forward client, task records and cache; webmoat: receiving task submissions, queue, spool, egress with the operator blocklist, standalone container lifecycle, screen, screened JSON object, model call and record).
  The specifications and the map describe the whole system.
- Stakeholders: the operator of the host, the agents that send questions, and the sibling project this group of programs answers to: the bridge that supervises it in bridged mode.
- Status: Phase 1 startup commands and lock and endpoint handling built, Phase 2 standalone stack built in both halves, Phase 3 container image built (trimmed list and measurements in spec 04), Phase 4 fixture set v1 and first baseline built, Phase 5 end-to-end smoke built; its earlier check run is superseded (Docker rebuild and gate done); Phase 6 bridged mode built (bridge line client built fake-first against a scripted fake bridge; the definition loader and container demand lifecycle are built in the bridge project, and the real-bridge run passed with the installer definitions as written against the real relay).
  The task JSON body and `record-v1`, outcome codes, token rules, lock and status shapes, stop paths, and container lifecycle are settled in the parts below. The screening rules live in `06` as their own part; `02` section 9 keeps the screen call and outcome mapping.
  Phase 0 is closed: the deferred items, with the responsible project named, are recorded in `docs/HISTORICAL-PHASE-0-DISCUSSION.md` step 8. The bridge project later settled the container allow-or-forbid decision as a fixed allow list and kept the client code there; it also settled the hash field as `bodyHash` with BLAKE3, shipped on the loopback hop and gatehouse `/mcp` as a head field in spec 08, with keying parked and stream format and file attachments deferred there;
  screen severities at v1 until a broader corpus changes them with a new baseline; quota values kept at the spec defaults through the Phase 5 check run, with final fixing by spec change on later measurements; service trimming measured and landed in spec 04 and image proofs from the Phase 3 build (Docker rebuild done); loopback task routes are loopback-trusted per spec 02 section 4).
  The build sequence is `docs/HISTORICAL-BUILD-PLAN.md`; the Phase 4 fixture set v1 and first baseline are built, and the Phase 5 end-to-end smoke is built; its earlier check run is superseded by the Docker-only change and the Docker gate passes.
- Related documents: `README.md` (entry point), `CHANGELOG.md` (change list), `AGENT-NOTES-WEBCONTAINER.md` (decision record), `audit/audit-archive/architecture-audit.md` (audit findings history), `docs/index.html` (published map), `LICENSE` (MIT).

## Short description

An agent sends gatehouse a question and up to five URLs over MCP. Gatehouse authenticates the client, forwards the task to webmoat directly over loopback in both modes, and returns a short quotation-led record. Webmoat puts the batch in a host spool, starts one disposable Docker container running Firecrawl with Playwright, ungoogled Chromium and Firefox, and screens every byte the container returns before a model call turns it into the record. The container holds no agent, model key, credential, screen code or task record, and its only configured route out is webmoat's egress listener. Agents never reach the internet, a browser, or a model key directly.

Two deployment modes are permanent. Standalone: no bridge, webmoat owns the container, and the operating system service manager or the five-minute `ensure` command starts webmoat and gatehouse. Bridged: the bridge is the only boot process and parent of the whole environment. It starts the relay program first, and every other service (container, webmoat, gatehouse) is an on-demand service: stopped by default, started on demand under its definition policy, and shut down by the bridge when its time expires.
The first web ask starts webmoat, gatehouse and the container and is the initial web ask: the agent tool posts a `bridge:web` request through the relay sending paths, the bridge polls the queue of asks inside the relay program and decides, then starts webmoat, gatehouse and the container, telling the agent to hold on while it starts (for these programs on a sleeping peer: Wake-on-LAN first, then the peer bridge starts them, and the agent is told it will take a while) before the final answer saying both programs are ready on the relay sending path; the task itself then runs agent to gatehouse to webmoat directly.
The queue entry for an ask itself starts webmoat, gatehouse and the container and no relay wake is recorded for it. The bridge starts webmoat first, waits for lock phase `ready`, then starts gatehouse and waits for lock phase `ready`.
The whole-group idle stop is gatehouse `idleAfterMs` 900000 from the last bridge-visible activity; webmoat has no expiry of its own. The bridge owns the container lifecycle while webmoat demands it per batch and releases it at the end. Webmoat is the bridge's only correspondent in this group of programs: it informs the bridge on traffic and state and asks permission for batches, while gatehouse has no bridge contact at all. The mode is install state, never a runtime switch, and one program in charge holds the container at a time.

## Table of contents

The parts are numbered in reading order and cover one subject each. Section references inside the parts keep their numbering, so a citation such as "02 section 5" keeps resolving.

| part | covers |
|---|---|
| [01-system-plan.md](01-system-plan.md) | the folded system plan: zones, who runs the egress listener, content pipeline, task flow, container lifetime, deployment modes, host network, failure modes and verification |
| [02-webmoat.md](02-webmoat.md) | webmoat: root and lock, strict config with secret references, control endpoint and CLI, receiving task submissions, queue and batches, spool, container lifecycles, egress listener, screen call and outcome mapping, model call, record, status and readiness |
| [03-gatehouse.md](03-gatehouse.md) | gatehouse: root folder, lock and control endpoint, hashed client tokens and the token CLI, the MCP endpoint with `ask` and `result`, forwarding, task records and the result cache, quotas, status, and the stdio shim |
| [04-firecrawl-container.md](04-firecrawl-container.md) | the container image: pinned base, Firecrawl, Node.js, Playwright, browsers, the two Playwright services, entrypoint, healthcheck, build and verification |
| [05-browser-runtime.md](05-browser-runtime.md) | the browser runtime note: launch configuration, engine switch, sandbox flags, verification and troubleshooting |
| [06-prompt-injection-defense.md](06-prompt-injection-defense.md) | prompt injection defense: screening stages, matching mechanism, rule classes S1 to S11, severities and actions, pattern basis, unicode tiers, defence tiers and fixture baseline |
| [07-mcp-surface.md](07-mcp-surface.md) | MCP surface and agent guidance: what a client discovers, tool naming, the instructions field, guidance versus enforcement, and availability in each mode |
| [08-traffic-hashing.md](08-traffic-hashing.md) | traffic-integrity hashing: BLAKE3 `bodyHash` value, loopback and gatehouse `/mcp` head carriers, error shape, `webstack-hash` API, pinned vectors and open bridge decisions |
| [09-files-and-writes.md](09-files-and-writes.md) | every file webmoat, gatehouse and the container image scripts create, rewrite, append, remove and stage as a temp file, the files they only read, and the per-event write counts |

## Design rules

1. The container is untrusted and disposable. It holds Firecrawl, Playwright, ungoogled Chromium and Firefox, and nothing else of value. Screening runs in webmoat, outside the zone it filters.
2. One program runs egress: the webmoat listener, in the same process. The container has no resolver, host names travel to the listener, which resolves once and connects only to a vetted address, and TLS is never intercepted.
3. Token holding is split. The webmoat holds the model keys and its per-process control token. Gatehouse holds the per-client bearer tokens, hashed at rest. The bridge reads no token of either kind.
4. One queue, in webmoat. Gatehouse admits, authenticates, tracks and forwards. Quotas key on the authenticated client id, per-client host lists live in the webmoat config, and one batch holds one client's tasks so the proxy credentials bind the container to that list.
5. The agent-facing record is a short answer, quotation-led, with source URLs from the allowlisted hosts, warnings and source details attached by code. The screened JSON object stays inside webmoat.
6. Lifecycle has one program in charge at a time. In bridged mode the bridge owns service and container start, stop, probe and expiry; in standalone mode webmoat runs the same declared container commands itself. A running process the bridge did not start is reported as not started by the bridge and never adopted.
7. Readiness comes from the lock (pid, canonical executable, `started`, phase), never from the status command. Plain `status` is a fixed-order display report that always exits 0 and runs off the bridge loop.
8. The project never writes host network state: no routes, portproxy rows, firewall rules, tasks, services or DNS records, and never elevates. Network switching follows the named standards in `01`; a switch writes only the active profile.
9. Names in this repository are plain. Parts are named by what they do, and bridge contract messages (demand, release, start request, wake) are defined where they are first used.

## Authority and reading order

Read this part first, then `01` to `09` in order. `01` is the authority for the zones and for who runs the egress listener. `02` is the normative home for webmoat behaviour, `03` for gatehouse, `06` for the prompt-injection screen, `07` for the MCP surface and agent guidance, `08` for traffic-integrity hashing, and `09` for every file the programs write, stage as temp and only read. `04` pins the container image and `05` the browser launch inside it. Service-level decisions that cut across the parts live in `AGENT-NOTES-WEBCONTAINER.md`; the bridge contract itself lives in the bridge project's specsheet, parts 02, 04, 06 and 11.

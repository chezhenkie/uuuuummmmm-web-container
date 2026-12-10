# 00-overview.md - webmoat stack

## Header

- Title: webmoat stack - screened web access for agents, through a disposable container.
- Purpose: the reference for the system: the trusted service that screens fetched pages and makes the model calls, the daemon that admits agents and hands out records, and the container that touches the public internet. The files together have no code yet; the specifications and the map describe the system.
- Stakeholders: the operator of the host, the agents that send questions, and the sibling project this stack answers to: the bridge that supervises it in bridged mode.
- Status: design only, nothing runs. The task envelope and `record-v1`, outcome codes, token rules, lock and status shapes, stop paths, and container lifecycle are settled in the parts below. Open items are the architecture and crate split, names and install layout, how webmoat starts in bridged mode, image digest reproducibility, the screen fixture baseline, and quota values.
- Related documents: `README.md` (entry point), `CHANGELOG.md` (change list), `AGENT-NOTES-WEBCONTAINER.md` (decision record), `audit/architecture-audit.md` (audit findings and open decisions), `docs/index.html` (published map), `LICENSE` (MIT).

## Short description

An agent sends the daemon a question and up to five URLs over MCP. The daemon authenticates the client, forwards the task to the trusted service directly over loopback in both modes, and returns a short quotation-led record. The trusted service puts the batch in a host spool, starts one disposable Docker or Podman container running Firecrawl with Playwright, ungoogled Chromium and Firefox, and screens every byte the container returns before a model call turns it into the record. The container holds no agent, model key, credential, screen code or task record, and its only route out is the trusted service's egress listener. Agents never reach the internet, a browser, or a model key directly.

Two deployment shapes are permanent. Standalone: no bridge, the trusted service owns the container, and the operating system service manager or the five-minute `ensure` watchdog starts the daemons. Bridged: the bridge is the only boot process and parent of the whole environment. It starts the relay first as its sleeper front, and every other service (container, webmoat, web-agent) is a TTL service: stopped by default, started on demand under its definition policy, and shut down by the bridge when its time expires. Cold start is the initial web ask: the agent tool posts a `bridge:web` request through the relay lane, the bridge polls the relay inbox and decides, then starts the stack, telling the agent to hold on while it starts (for a stack on a sleeping peer: Wake-on-LAN first, then the peer bridge starts its stack, and the agent is told it will take a while) before the stack-up answer on the lane; the task itself then runs agent to daemon to trusted service directly. The inbox entry itself is the producer path and no relay wake is recorded for it. Fan-out order between the two binaries and the expiry duration remain open pending decision. The bridge owns the container lifecycle while the trusted service demands it per batch and releases it at the end. The trusted service is the bridge's only correspondent in this stack: it informs the bridge on traffic and state and asks permission for batches, while the daemon has no bridge contact at all. The shape is install state, never a runtime switch, and one owner holds the container at a time.

## Table of contents

The parts are numbered in reading order and cover one subject each. Section references inside the parts keep their numbering, so a citation such as "02 section 5" keeps resolving.

| part | covers |
|---|---|
| [01-system-plan.md](01-system-plan.md) | the folded system plan: zones, egress ownership, content pipeline, task flow, container lifetime, deployment modes, host network, failure modes and verification |
| [02-webmoat.md](02-webmoat.md) | the trusted service: root and lock, strict config with secret references, control endpoint and CLI, task intake, queue and batches, spool, container lifecycles, egress listener, screen rules, model call, record, status and readiness |
| [03-web-agent.md](03-web-agent.md) | the daemon: root, lock and control endpoint, hashed client tokens and the token CLI, the MCP surface with `ask` and `result`, forwarding, task records and the result cache, quotas, status, and the stdio shim |
| [04-firecrawl-container.md](04-firecrawl-container.md) | the container image: pinned base, Firecrawl, Node.js, Playwright, browsers, queue services, entrypoint, healthcheck, build and verification |
| [05-browser-runtime.md](05-browser-runtime.md) | the browser runtime note: launch configuration, engine switch, sandbox flags, verification and troubleshooting |

## Design rules

1. The container is untrusted and disposable. It holds Firecrawl, Playwright, ungoogled Chromium and Firefox, and nothing else of value. Screening runs in the trusted service, outside the zone it filters.
2. One egress owner: the trusted service's listener, in the same process. The container has no resolver, direct port 80 and 443 are dropped, host names travel to the listener, resolves once and connects only to a vetted address, and TLS is never intercepted.
3. Token ownership is split. The trusted service holds the model keys and its per-process control token. The daemon holds the per-client bearer tokens, hashed at rest. The bridge reads no token of either kind.
4. One queue, in the trusted service. The daemon admits, authenticates, tracks and forwards. Quotas key on the authenticated client id, per-client host lists live in the trusted service config, and one batch holds one client's tasks so the proxy credentials bind the container to that list.
5. The agent-facing record is a short answer, quotation-led, with source URLs from the allowlisted hosts, warnings and provenance attached by code. The screened packet stays inside the trusted service.
6. Lifecycle has one owner at a time. In bridged mode the bridge owns service and container start, stop, probe and expiry; in standalone mode the trusted service runs the same declared container commands itself. A running process the bridge did not start is reported unowned and never adopted.
7. Readiness comes from the lock (pid, canonical executable, `started`, phase), never from the status command. Plain `status` is a fixed-order display report that always exits 0 and runs off the bridge loop.
8. The project never writes host network state: no routes, portproxy rows, firewall rules, tasks, services or DNS records, and never elevates. Network switching follows the named standards in `01`; a switch writes only the active profile.
9. Names in this repository are plain. Parts are named by what they do, and bridge contract verbs (demand, release, start request, wake) are defined where they are first used.

## Authority and reading order

Read this part first, then `01` to `05` in order. `01` is the authority for the zones and egress ownership. `02` is the normative home for the trusted service behaviour, `03` for the daemon. `04` pins the container image and `05` the browser launch inside it. Service-level decisions that cut across the parts live in `AGENT-NOTES-WEBCONTAINER.md`; the bridge contract itself lives in the bridge project's specsheet, parts 02, 04 and 06 for this stack.

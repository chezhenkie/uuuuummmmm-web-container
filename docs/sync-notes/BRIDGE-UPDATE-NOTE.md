# Bridge update note: what changed on the bridge side

Status: sync note for agents working in this repository. The bridge project is `..\..\foton-api-bridge-proj`; its split specsheet there is normative for the bridge contract, and the relay wire contract is `..\..\ntfy-proj\docs\specsheet\12-control-path.md`. Where this note and those specs differ, the specs win. This note records what is new since this repository last synced to relay 0.7.8 and the bridge control line. It changes no rule in this repository's own specs; it brings the bridge facts those specs cite up to date.

Name map, because the bridge project renamed two roles: its trusted service is webmoat, and its frontend server is the foton server. Older bridge and frontend notes use older single-word names for the foton server and for `web-agent`; in this repository those are the foton server and `web-agent` respectively. The bridge has no user-facing listener and never serves HTML.

## Relay 0.7.9 is live, and the lane is real

Relay 0.7.9 is published (tag `v0.7.9` at `c66f1c8`) and installed live on the development host. The bridge-mode control actions from 0.7.8 stand, and 0.7.9 adds the bridge lane (four routes, in-memory inbox), a per-route 1 MiB body cap on the three lane POST routes with 16 KiB unchanged elsewhere, 35 second waits on sessions, prompt, reply and bridge delivery, and `frontAsleep` on `stats`. It was proven by a scratch smoke against real OpenCode with the ntfy child stopped, live lane checks, a clean stop/start cycle and a phone check after restart. The bridge spec 10 status text that called the relay actions unbuilt was stale and is fixed bridge-side; do not treat the relay control line as design only any more.

Two client facts matter here. First, the bridge client can call a standalone relay's endpoint today through the endpoint file and token alone; ownership is separate, and the handoff to a bridge-owned relay is a planned stop with `ntfy-admin stop`, `install --no-autostart` with the bridge stopped, then a start under the bridge. Nothing is adopted live. Second, `frontAsleep` is true while the relay front answers 503 with `"healthy":false` and false while awake or with no native front; the bridge skips its heartbeat and subscribed gates while it is true, and an absent field on an older relay counts as unknown. Neither fact adds a route to this stack: bridge spec 10 stays the relay control line only, the bridge calls no webmoat or web-agent `/v1` route, and it reads no web control token.

## Bridge lane answers settled bridge-side

The lane runs between the bridge and the OpenCode agent over the relay endpoint and never enters ntfy. Direction is fixed per route: `POST /v1/bridge` is bridge-to-agent only, `POST /v1/bridge/reply` is agent-to-bridge only and queues in the relay inbox, and the bridge polls and acks. Every envelope carries a fresh originator-generated 16-hex id and a `kind` of `request` or `response`, with a non-null `reply` pointer on responses. A null target session resolves as a prompt resolves. The first-build return path is an explicit bridge-owned agent tool; event-feed capture is deferred. The relay knows only the `bridge` prefix and passes the rest unchanged.

For this stack the consequence is separation, not a new path. Agents still reach `web-agent` over MCP and the foton forwarder, exactly as `docs/specsheet/03-web-agent.md` section 7 specifies; the lane carries bridge-to-agent traffic such as mail, Kanban and lease decisions, and no lane envelope enters webmoat, the spool or the container. One endpoint token stays for every relay control action in the first lane build; per-action tokens are a separate security decision, not lane build work.

## Container and machine ownership, restated once

In bridged mode the bridge is the parent of all containers and machines it starts, and proxies ask it to start them. In standalone mode the proxy is the parent and owns them itself. This repository already implements that split for the Firecrawl container (bridge-owned when bridged, webmoat-owned standalone, one owner at a time, demand at the batch edge only, declared commands only, no runtime API in the bridge). The restatement adds two explicit points. First, the Docker or Podman host prerequisite (the Podman machine or Docker Desktop setup) is bridge configuration run before the first container dependent in bridged mode, and the same step belongs to webmoat's own start path in standalone mode; neither proxy starts a machine behind the owner's back in bridged mode. Second, a repeated demand while a batch is active returns the current phase and never reruns the declared start, because that command replaces a leftover container and would kill a live batch. The repair exception is unchanged: webmoat may run the declared repair command only when the bridge is unreachable, then releases before the next demand.

The relay container shape follows the same principle and does not affect this stack: on the development host the relay runs native with no container step, the public relay keeps the container root as an option for hosts that choose it, and in a managed container root the bridge as manager owns the Podman machine and container lifecycle through declared commands.

## Webcontainer gate and resource leases

Two bridge duties now sit in front of this stack's start path and are the main reason this note exists.

The webcontainer gate: the webcontainer is capacity 1, one client per batch, as this stack already specifies. The bridge now also decides allow or forbid before webmoat starts, and records the owner, decision, time and expiry while keeping no URL, query or result content. Webmoat still screens and owns the batch, and the bridge reads no webmoat control token for the gate. Still open bridge-side, and therefore open here: whether the gate is a static allow list or a per-request grant, and how the bridge sees the client identity. Do not build a gate client until the bridge settles it; the batch and host-list rules in this repository do not change either way.

Resource leases: toolchain containers are two capacity-1 leased slots (one on the OpenCode host, one on a peer) started or woken by the bridge, with a one-shot helper kept for a single declared run; `web-agent` still gets no runtime socket. Host Firefox and ungoogled Chromium are installed processes with dedicated profiles, leased to an agent when no project browser is available, and the webcontainer remains the only internet path. This matches the container and browser split in `docs/specsheet/04-firecrawl-container.md` and `05-browser-runtime.md`; no socket, profile or task content crosses to the bridge.

## Traffic integrity hashing

The bridge now carries a hashing design, and its boundary for this stack is explicit. Hashing lives inside each proxy binary as a linked library, never as a separate hasher process: a proxy streams a hash over the exact bytes of a segment it sends and verifies the segment it receives before forwarding, in the same pass as the copy, and a mismatch fails closed. Version 1 on the relay endpoint covers buffered control bodies only, and lane traffic carries no hash fields in the current build, so nothing here changes until the wire pin (algorithm, candidate BLAKE3; field names and tag; keying; stream trailer) settles additively on both sides.

For this stack: the bridge never reads the spool, task content, host lists or credentials, so it never hashes spool or result bytes. If integrity manifests for spool files or result packets are ever adopted, webmoat must produce and verify them inside its own binary outside the container, because the container holds no trusted logic. That is a future constraint to design against, not a requirement this note adds.

## Foton server, final Rust build

The user is building the final Rust foton server as its own process in `fotonfrontend-proj`, superseding the older single-Go-binary end state in that project's notes. The bridge contract already matches that shape: the foton server is a separate supervised process the bridge build does not package, it owns browser authentication, second-factor checks and sessions, it is the only start requester, and bridged mode waits on its local task forwarder. The forwarder client side is already normative in this repository (`03-web-agent.md`, Forward client): `web-agent` reads the forwarder endpoint file for `{"pid","port"}`, calls the loopback submit, get and cancel routes with the same envelope and record as webmoat, passes client and task ids unchanged, and its submit triggers the start request with no separate wake call. The bridge-to-foton operational snapshot payload, port and cadence (systems, GPU, provider, token and queue data from the bridge and local services to the server) is still open bridge-side, as are the foton server's idle expiry and browser start path while stopped; the foton project records the server staying resident beside `web-agent`.

## Wake, unchanged for this stack

No producer is wired in the first build and none is planned until concrete mid-work scenarios are listed; the bridge demand path covers services the bridge starts on request. Nothing here changes: webmoat still demands the container after its listener binds, the foton server still pushes the start request on the bridge line protocol at submit, and no wake poll or ack endpoint is added to any web control endpoint.

## Bridge code state

Bridge code is still step 1 (supervisor, local control, state, native backends). The definition loader, demand, wake, release, the relay child path, the control client, the lane poll and the agent tool, and the web stack itself have no bridge code, and installed definitions stay unread until the loader ships. The architecture and crate discussion is the next bridge session's first step, before building; the hash wire pin and the wake producer are queued behind it and block nothing. The first web build remains standalone: `web-agent` calls webmoat over loopback with no foton server and no bridge.

## What to update here from this note

- The relay version references: ntfy is at 0.7.9 installed live, not 0.7.8, and bridge spec 10 is current, not stale.
- Any text that assumes the bridge does not own containers or machines in bridged mode, or that a proxy may start a machine or container itself there.
- Any start-path text that omits the bridge webcontainer allow/forbid decision before webmoat starts, once the gate shape settles.
- Any plan to embed the frontend into the bridge binary or to give the bridge a user-facing listener; both are rejected bridge-side.

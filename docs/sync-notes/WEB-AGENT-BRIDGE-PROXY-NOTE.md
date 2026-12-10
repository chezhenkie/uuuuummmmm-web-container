# Web-agent and webmoat proxy note: bridge data and traffic integrity

Status: sync note for agents implementing `web-agent` and webmoat in this repository. It complements `BRIDGE-UPDATE-NOTE.md` in this folder, which already records the relay 0.7.9 state, the container ownership restatement and the webcontainer gate. This note covers the two things that note leaves to this stack: exactly what data `web-agent` and webmoat get from the bridge side, and how the traffic-integrity hashing design from the relay and bridge work lands on the webmoat proxy surfaces. Where this note and a normative spec differ, the specs win: this repository's `docs/specsheet/01-system-plan.md`, `02-webmoat.md` and `03-web-agent.md`; the bridge project's `docs/specsheet/02-service-definitions.md`, `04-readiness-and-lifecycle.md`, `06-web-stack.md` and `07-routing-and-peers.md`; the relay's `docs/specsheet/12-control-path.md` for relay patterns only. This note changes no rule in those specs.

## What is real now

- Relay 0.7.9 is published and installed live. The bridge lane, `stats.frontAsleep`, the per-route 1 MiB lane cap and the control actions are implemented relay-side and proven live. None of that adds a route to this stack: the bridge calls no webmoat or `web-agent` `/v1` route and reads no web control token (bridge spec 06 and 10).
- Bridge code is still step 1 in the bridge project: the code that exists there is a hasty temporary construction ahead of the real build, stale against its own specsheet, and not a reference implementation for the target shape beyond the process, job and cgroup mechanics it already proves. The definition loader, demand, wake, release, the relay child path and control client, and the web stack itself have no bridge code yet, and installed definitions stay unread until the loader ships. Docs are the bridge truth for now; do not code against bridge behaviour that only exists in its specsheet without a fake or a stub behind the same interfaces.
- The first web build is standalone: `web-agent` calls webmoat over loopback, with no frontend server and no bridge. Everything bridge-shaped in this note is the bridged-mode contract to build against, not a first-build dependency.

## Data from the bridge side, per consumer

The bridge is a lifecycle and gate authority for this stack, never a data path for task content. The matrix below is the whole surface; anything not listed here does not cross.

| From | To | Data | Transport and authority |
|---|---|---|---|
| Bridge | webmoat | Start and stop lifecycle, by running the declared `run` and `webmoat stop` commands from the definition | Process supervision from `02-service-definitions.md`; webmoat implements no bridge command surface beyond its CLI |
| Bridge | webmoat | Demand and release replies: phase, reason, retries, expiry fields, and refusal reasons `held`, `exhausted`, `dependency`, `duplicate`, `not-allowed`, `unknown`, `stopping`, `version` | Bridge line protocol (bridge spec 03), 5 s timeout. webmoat maps held and exhausted to `busy`, start failures to `failed` with reason `container_start` or `container_ready` (`02-webmoat.md` section 6) |
| Bridge | webmoat | Container status line entries for `webmoat-container`: phase plus `observed.probe`, `observed.state`, `exitCode` where the definition declares a state read | Bridge line protocol `status`, 2 s timeout, polled every 500 ms up to the 15 s ready timeout. `starting` is a wait, `healthy` with phase `ready` is ready, `timeout` is not ready, `exited` and absent are not ready |
| Bridge | webmoat | The webcontainer allow or forbid decision before webmoat starts, recorded with owner, decision, time and expiry and no URL, query or result content | Bridge-side gate (bridge spec 06). Shape still open: static allow list or per-request grant, and how the bridge sees client identity. Do not build a gate client until the bridge settles it |
| Bridge | `web-agent` | Nothing directly. The daemon never calls the bridge and the bridge never calls the daemon | `web-agent` is a resident managed child with no TTL and no dependencies in its definition, because it retries the frontend server. The bridge reads its lock for readiness and runs plain `status` off the loop for display |
| Bridge | frontend server | Operational snapshots: systems, GPU, provider, token and queue data from the bridge and local services | Payload, port and cadence open bridge-side (bridge spec 06). Do not invent a snapshot client in webmoat or `web-agent` for this; the local JSON status snapshots in specs 02 and 03 are the machine reads the CLI composes from, and the bridge status channel for webmoat is instance, phase, queue, container and last error |
| Frontend server | Bridge | Start request for webmoat, on the bridge `wake` line verb, triggered by a task submit with no separate wake call from `web-agent` | Bridge line protocol (bridge spec 03). A held or exhausted service answers back and the daemon surfaces it as an MCP `busy` error, never as a task |
| Frontend server | webmoat and `web-agent` | The task envelope and the record, forwarded unfiltered and unrewritten, client id and task id unchanged | The forwarder contract is `03-web-agent.md` section 7 and the frontend project's spec. The bridge is not in this path and never sees the client id in task traffic |
| webmoat | Bridge | Demand and release, each carrying the 16-hex process instance made at start; status polls for the container entry | Bridge line protocol. A repeated demand while a batch is active returns the current phase and never reruns the declared start command, because that command replaces a leftover container and would kill a live batch |
| Bridge | nobody in this stack | Spool content, task files, result files, host lists, queries, URLs, answers, model keys, control tokens | The bridge never reads the spool, task content, host lists or credentials, and never reads a web control endpoint token. It may read an endpoint file pid and presence only, to tell a missing endpoint from a dead pid |

Two consequences follow from the matrix. First, the only bridge-shaped client webmoat needs in bridged mode is the line-protocol client in `02-webmoat.md` section 6, plus the gate decision once its shape settles. Second, `web-agent` needs no bridge client at all in either mode: its forward client talks to the frontend server endpoint file in bridged mode and to webmoat's endpoint file in standalone, reading pid and port only and never a control token.

## Patterns reused from the relay, and where they stop

These are settled in this repository's specs already and match the relay's current implementation. They are listed here because the relay work just proved them live, and because two deliberate differences exist.

- Local control endpoint: loopback on an OS-assigned port, endpoint file with pid, port and 32-hex per-process token, one request per connection, 8 KiB head cap. webmoat bodies: 32 KiB on task submit, 4 KiB elsewhere. `web-agent` control bodies: 16 KiB, same as the relay. The CLI re-reads the endpoint file once on a 401 and retries once; a restart writes a new token.
- The bridge never reads a web control token and calls no web `/v1` route. This is the deliberate difference from the relay, where bridge spec 10 has the bridge read the relay endpoint token. Stop for both web services stays with the declared CLI commands (`webmoat stop`, `web-agent stop`, 20 s timeout), never with a bridge control call.
- Lock readiness: `create_new` acquisition, pid plus canonical exe plus `started` within the 30 second tolerance, then the phase condition (`lockPhase: ready` for these services). A pid alone is not evidence. Exit 4 on a held lock is a live foreign instance: reported unowned, held, never retried and never killed by the bridge.
- Plain `status` always exits 0 here and is a display report composed from the JSON snapshot, bound at 1800 ms internally against the bridge definition timeout of 2000 ms. The relay's status exits 1 on an unreadable config; that difference is deliberate and stays.
- Fresh root reaches ready without its operator secret: webmoat with no model key (tasks fail `no_model_key`, the key attaches on reload) and `web-agent` with an empty token store (the first `token mint` creates it and best-effort reloads a running daemon). Neither process exits for the missing secret. This mirrors the relay rule for a missing ntfy token.
- Install and managed shape: root with environment override, previous-copy swap with numbered copies, config write-once, `--dry-run` plan, `--no-autostart` marker per app root that the bridge never reads, planned-stop handoff with no adoption. The five-minute `ensure` watchdog stays in this stack for standalone, where the relay has none.
- Wake: none here. The relay wake is pulled by the bridge from the relay endpoint. This stack pushes: webmoat demands and releases, the frontend server sends the start request, both on the bridge line protocol. No wake list, poll or ack endpoint is added to any web control endpoint, and no wake producer exists in the relay first build either.

## The webmoat proxy surfaces

webmoat is a proxy binary in three distinct roles. Hashing applies per role, and the roles must not be conflated.

1. Egress listener: the forward proxy between the container and the public internet. HTTP absolute-form and HTTPS `CONNECT` tunnels, ports 80 and 443 only, no TLS interception, destination policy only. It never reads a page body for screening; screening reads the spool result inside webmoat.
2. Spool: webmoat writes `in/batch.json` and `in/<task-id>.json`, the container entrypoint reads them, and webmoat reads `out/<task-id>.json` written by the untrusted container through a `.part` name and rename.
3. Task and record HTTP endpoints: loopback submit, get and cancel, plus the control routes. Bodies are buffered and small by cap: 32 KiB submit, 16 MiB result file cap at the spool layer, 32768 bytes serialized record cap.

The container is an endpoint of the spool surface and a client of the egress surface. It holds no trusted logic, no screen code and no hasher that webmoat may trust. Any hash value that arrives from inside the container is untrusted data, exactly like the result body it would describe.

## Traffic integrity on the webmoat proxy

Direction, from bridge spec 07 as applied to this stack:

- A hop hash covers the exact bytes of one segment between two endpoints. The sender computes it over the bytes it writes; the receiver verifies it over the bytes it reads, before parsing, forwarding or delivering. A proxy that transforms a payload verifies the received segment, then computes a new hop hash over the transformed segment it sends.
- A content hash covers the payload an originator hands to the first proxy. It travels unchanged beside the payload, and the final consumer verifies it before acting. A proxy that transforms the payload computes a new content hash over its output.
- The hash runs in the same streaming pass as the read, copy and write, over the buffer the proxy already reuses. No separate hasher process, daemon, sidecar or external command runs per message or per file. A discrete message or file is verified in full before onward delivery. A stream is hashed chunk by chunk and closed by a trailer hash; a receiver treats the stream as complete only when the trailer verifies and aborts on a chunk mismatch.
- A mismatch fails closed: not forwarded, not delivered, not acknowledged. The error is `hash-mismatch` carrying length and a short hash prefix from each side, never payload bytes. Logs and records carry length, a short hash prefix and hop names only.
- An unkeyed hash detects corruption, truncation and stale or wrong-payload delivery. It does not stop a hand that alters a payload and recomputes the hash. Authentication stays with endpoint tokens, the batch tag checks and file permissions. Keyed hashing per hop is open.
- The algorithm must be a streaming in-process library on Windows and Linux with no second pass and no whole-payload buffer for streams. The candidate is BLAKE3. Field names, the algorithm tag, keying per hop, the stream chunk and trailer shape and the mismatch code per surface are still open bridge-side (bridge spec 09). Nothing in this stack builds hash fields until that pin settles. The relay endpoint accepted the same interim in 0.7.9: lane and control bodies carry no hash fields, and fields land additively later. Design the hooks now, ship no fields yet, and do not block the standalone first build on the pin.

Per surface, applied honestly:

| Surface | Segment endpoints | Buffering | What a hash buys | Gate on mismatch |
|---|---|---|---|---|
| Task submit and record get, loopback and forwarded | `web-agent` or frontend server to webmoat; webmoat back with the record | Buffered, capped (32 KiB submit, 32 KiB record) | Hop verification before intake parse and before record delivery, once fields land. This is the relay-endpoint v1 scope: buffered bodies up to each route cap, verified before the handler runs | Refuse the body before intake; a bad record hash is not cached by `web-agent` |
| Spool request files, webmoat to container | webmoat writes, entrypoint reads | Discrete files, verified in full | Consistency of the bytes the entrypoint reads against the bytes webmoat wrote. Integrity only: both sides are on one host and the reader is untrusted | webmoat already rejects malformed or oversized results; a hash field, if adopted, is checked as part of result validation, never trusted from the container |
| Spool result files, container to webmoat | Entrypoint writes, webmoat reads | Discrete files, verified in full by webmoat while reading | webmoat recomputes over the bytes it read and compares any manifest it issued or recorded. The screen and field validation in `02-webmoat.md` section 9 remain the actual control for untrusted content | Reject the result as `failed` with reason `spool`; discard partial `.part` files as today |
| Egress tunnels and absolute-form HTTP | Container to webmoat listener, then webmoat to the public host | Streaming, chunk by chunk in the copy loop | Byte accounting and corruption detection on the webmoat side only. There is no verifying peer on the public internet, and for HTTPS the bytes are TLS ciphertext | No forwarding gate: no counterparty exists to verify against. Keep the existing log line (host, port, result, byte counts, no content, no tag) and treat any future hash here as telemetry, not as a delivery condition |
| Model call, webmoat to provider | webmoat to the provider HTTPS endpoint | Response may stream | At most an internal binding between the screened packet and the model input. The packet never leaves webmoat and no second party verifies a hash of it | None. Provider errors already fail the task; a hash changes nothing here |
| Bridge line protocol, demand and release | webmoat to bridge | One line, no payload body | None, by design: generation framing and the process instance are the integrity mechanism, and the lines carry no body to hash (bridge spec 07) | Existing typed failures; never retry blindly |

Two hard rules fall out of the table. First, do not put a hasher inside the container or trust a container-supplied hash: the spool manifests, if ever adopted, are produced and verified inside the webmoat binary outside the container. Second, do not read page bodies in the egress listener to hash them as content: the listener's policy is destination-only, and hashing tunnel bytes in the copy pass does not require interpreting them.

The batch tag needs one explicit sentence because it looks like a credential in this design: it is a per-batch selector written to the spool, used as the proxy password with the fixed user `batch`, comparable in constant time, and never logged. It is not a hash key. Any future hop keying on the egress or task surfaces uses a real shared secret at that hop, decided in the pin, never the tag the container can read.

## Stale points found in this repository

Checked against the bridge specsheet, the relay at 0.7.9 and `BRIDGE-UPDATE-NOTE.md`. This note records them; it edits none of them.

- No traffic-integrity section exists in `01`, `02` or `03`, and no hash field exists in the task envelope, the spool files or the result envelope. That is correct until the wire pin settles, but the design constraint above (hooks in the copy, read and write loops; container-supplied hashes never trusted; no hasher process) should be recorded in spec 02 when the pin lands, not discovered during implementation.
- The webcontainer gate is absent from the start path in `01-system-plan.md`. The bridge decides allow or forbid before webmoat starts; the start order web-agent, frontend server, webmoat, container needs that decision recorded as a bridge-side precondition of accepting the start request. Its shape is open, so the spec change is one precondition sentence, not a gate client.
- Resource leases beyond the bridge one-shot helper are absent from `03-web-agent.md` and the agent notes toolchain section. Current bridge contract: two capacity-1 toolchain slots (one on the OpenCode host, one on a peer) and host Firefox and ungoogled Chromium on dedicated profiles, leased by the bridge with owner, endpoint and expiry, next agent gets `busy`. The line that matters here is unchanged and should stay prominent: `web-agent` gets no runtime socket under any lease.
- `01-system-plan.md` keeps the frontend server resident beside `web-agent`. That is this project's stated position; the bridge contract leaves the frontend server's idle expiry and browser start path while stopped open. Keep the label as a local position wherever it is restated.
- `02-webmoat.md` section 4 leaves task routes loopback-trusted with no service token, by design for a same-user host. The relay pattern does not transfer to task routes (its endpoint token covers control routes only). If a multi-user host ever enters scope, this is an open security decision, not a stale bug.
- No other stale relay or bridge claims were found: the 500 ms container status poll with probe `healthy` and phase `ready`, the 5 s demand and release and 2 s status timeouts with one retry after re-reading discovery, the demand refusal mapping, the stop mapping at 20 s, lock readiness with the 30 second tolerance, and the never-read-the-token rule all match bridge specs 02, 04 and 06 as they now stand.

## Build order implied by the above

Standalone first, nothing bridge-shaped blocking it:

1. webmoat and `web-agent` process shapes from specs 02 and 03: root, lock, endpoint, strict config, status always exit 0, stop exits, fresh-root secret attach on reload.
2. `web-agent` MCP surface, token store and forward client in standalone mode (webmoat endpoint file, pid and port only, submit 5 s, get and cancel 2 s, one retry after re-reading the endpoint file).
3. webmoat intake, queue, batch formation, spool writes, standalone container lifecycle from the same declared definition, egress listener policy, screen, packet, model call and record.
4. Hash hooks designed into the spool read and write loops and the buffered task and record handlers, with no wire fields shipped.

Bridged mode after that, in dependency order: the frontend server forwarder from its own project, the webmoat bridge line client (demand, release, status poll, repair-once rule), the start-request refusal mapping to MCP `busy`, and the gate decision point once the bridge settles its shape. The bridge-to-frontend snapshot payload remains open and no client here should invent it.

## Open decisions

Blockers for bridged mode only: the frontend server forwarder contract in its own project; the webcontainer gate shape and client-identity visibility; the bridge-to-frontend snapshot payload, port and cadence.

Blockers for hashing fields only: algorithm and tag, hop and content field names, keying per hop, stream chunk and trailer shape, mismatch code per surface. Until then the accepted interim on every surface in this stack is no hash fields, exactly as on the relay endpoint in 0.7.9.

Blockers for nothing: the wake producer (no producer in the first relay build, and this stack pushes demand and start requests instead of polling wakes), per-action tokens (single endpoint token retained on the relay; web control tokens stay CLI-only and bridge-unread), and event-feed capture of agent turns (the lane return path is the explicit bridge-owned agent tool; no lane envelope enters webmoat, the spool or the container).

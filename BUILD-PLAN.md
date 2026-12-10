# Build plan

The sequence for taking this stack from specifications to running binaries. Standalone goes first throughout: it needs no bridge, proves the whole task path, and every bridged feature lands behind the same interfaces afterwards. The specifications in `docs/specsheet/` stay normative; this plan sequences the work and names the evidence each phase must produce before the next phase starts.

## Principles the plan obeys

- Two binaries outside the container: `webmoat` and `gatehouse`, Rust, each with `run` and subcommands that run once and exit. The stdio shim is the `gatehouse mcp` subcommand, not a third binary.
- One Cargo workspace. Shared crates (`core`, `control`, `wire`, `definition`) are libraries with no executables of their own; both binaries link them at build time and nothing else is installed beside the two executables. The screen is its own crate so determinism and the no-model-call rule are compile-time facts, not promises.
- Webmoat is the only outside link in the environment and the only process that holds the model keys and screens returned bytes: it holds the model keys, owns the spool, runs the egress listener that is the container's only route out, screens every returned byte, and makes the model calls. The container holds no key, credential, screen code or trusted logic.
- Zero touching points with sibling projects. This stack defines no interface with any sibling UI project: no forwarding, no endpoint files, no start requests, no snapshot clients, no shared definitions. Agent traffic is agent to `gatehouse` to webmoat over loopback in both modes; bridged and standalone differ only in who supervises the stack and owns the container.
- The bridge, in bridged mode, is the only boot process and parent of the whole environment, and lifecycle owner only: the OS starts the bridge and nothing else, the bridge starts the relay sleeper first, and every other service (container, webmoat, gatehouse) is a TTL service (stopped by default, started on demand under its definition policy, shut down by the bridge when its time expires), through declared definitions and commands, lock reads, plain status for display, and the demand, release and status line protocol with webmoat. The first web ask starts the whole stack and is the initial web ask through the relay lane (`bridge:web`): the agent tool posts it, the bridge polls the relay inbox, decides, starts the whole stack (telling the agent to hold on while it starts; a stack on a sleeping peer adds Wake-on-LAN and a peer-bridge start, and the agent is told it will take a while, with no ETA), answers on the lane, and at TTL expiry shuts the whole stack down to bridge and relay again. The inbox entry itself starts the stack and no relay wake is recorded for it; interim answers are repeated status-only response envelopes, the entry is acked only after the final answer is delivered, and a gate refusal starts nothing. A child may start its own subprocess only as a declared exception (the relay starts its native ntfy child; webmoat drives the container commands; a client spawns the stdio shim), never as a second boot path. It stages no task data and reads no web control token.
- Folder separation mirrors ntfy: `container/` for the image build, `e2e-smoke-tests/` for smoke runners and their tools, `tools/` for build and check utilities, `prompt-injection-defense/` for all screen tools, fixtures and results. Temporary work goes in the root `scratch/` folder, which is local and gitignored.

## Phase 0: decisions and documentation rewrite

Nothing is built on the pre-decision bridged chain. This phase closes the open design points that code layout depends on:

1. Strip every external forwarder and start-requester role from specs 00 to 03, this note set and the map: chain, start order, forward client and its config key, status and failure rows, host-network and firewall assignments, build-order dependency. Spec 03's forward client is direct-to-webmoat loopback in both modes.
2. Record the TTL start policies for `gatehouse` and webmoat in specs 01 to 03: wake triggers, the order in which the bridge starts webmoat and gatehouse, and expiry values per service. TTL is the basis of the system: the bridge is the only boot process and parent of the environment, it starts the relay sleeper first, and every other service (container, webmoat, gatehouse) is on-demand only, stopped by default until a wake or a demand starts it and shut down by the bridge when its time expires. No expiry exemptions: gatehouse's current null expiry in the bridge definition is superseded by this rule. The bridge specs deliberately leave the webmoat start open pending the web-container decision (`06-web-stack.md` Start and demand, `09-open-points.md` bridged webmoat start), and gatehouse is a TTL service on the same terms, including removing any at-boot assumption for it. The first web ask starts the whole stack and is the initial web ask through the relay lane (`bridge:web`): the agent tool posts it, the bridge polls the relay inbox, decides, starts the stack and answers on the lane. Definition values (`idleAfter`, dependencies) are updated bridge-side to match: gatehouse's `idleAfterMs` carries the whole-stack TTL as placeholder `<gatehouse-ttl-ms>` until the owner duration lands, and the loader must refuse the placeholder rather than treat it as a number.
3. Settle the crate split on the approved structure: shared crates, screen crate, per-binary feature crates (webmoat: intake, queue, spool, egress, container runner, bridge client, model; gatehouse: tokens, tasks, forward, MCP), thin binary crates. Choose the async runtime, HTTP and MCP stack, HTML parser and model adapter boundaries in the same pass.
4. Settle names and install layout: binary, root, MCP server and tool names are current bridge-contract names until renamed here; decide whether deploy is a separate binary or a subcommand per binary, since the screen-crate isolation argument differs.
5. Dispose of the audit questions explicitly: the forwarding hop is removed by decision 1; webmoat on-demand start versus idle stop is decision 2; the nine-service container question is measured in phase 3, not guessed; task-route caller authentication stays loopback same-user for v1 (spec 02 section 4), with a multi-user service token recorded as an open security decision; model-call failure policy stays as specified (missing key and bad output fail the task) until standalone evidence argues otherwise.

Evidence: specs, agent notes and map agree with each other and with the rewritten bridge specs; `python tools/check-docs.py` passes.

## Phase 1: workspace skeleton

Create the Cargo workspace at the repository root with the phase 0 crates, two thin binary crates, and CI running the docs check plus `cargo test`. Each binary gets its full process form before any feature: root resolution with environment override, lock acquisition with the exit 4 foreign-instance rule, loopback control endpoint with per-process token and atomic endpoint file, strict config with secret references, plain `status` always exiting 0 composed from the JSON snapshot, `stop` with the 10 second grace, `ensure` reporting managed under the marker, and logging that carries no content. Fresh roots reach ready with no model key and an empty token store.

Evidence: both binaries start, report ready, stop cleanly and refuse a second instance; the spec 02 and spec 03 process-form checklist items pass.

## Phase 2: standalone stack

Web-agent first, then webmoat; the container lifecycle in this phase runs from the declared definition by webmoat itself.

1. Web-agent: token store and token CLI (mint, rotate, revoke, list, status; salted hashes, owner-only atomic store), MCP Streamable HTTP surface with `ask` and `result`, admission and quota mapping, task metadata and the read-once result cache with the background poll that caches a running task before any idle stop can lose it, the forward client over loopback (submit 5 s, get and cancel 2 s, one retry after re-reading the endpoint file), and the stdio shim.
2. Webmoat: task intake with envelope validation and per-client quotas, the single queue and single-client batch formation, spool request writes under the caps, the egress listener (destination policy only, per-client host lists, batch tag as proxy password, resolved-address checks), standalone container start, probe, release and forced remove from the declared commands, the screen crate per spec 02 section 9, packet assembly, the model call with the output clamp, quotation verification, and `record-v1` under its caps and outcome codes.
3. Traffic-integrity hooks designed into the spool read and write loops and the buffered task and record handlers, with no wire fields shipped until the bridge wire pin settles.

Evidence: the spec 02 and spec 03 verification checklists pass against a fake spool writer; a standalone task round-trips envelope to record with screening, warnings and provenance attached by code.

## Phase 3: container image

Build the image in `container/` per spec 04: digest-pinned minimal Ubuntu base, Firecrawl with Playwright, ungoogled Chromium and Firefox, Redis, RabbitMQ and PostgreSQL under s6-overlay, the spool entrypoint, and the healthcheck reading the tmpfs heartbeat and `/spool/in` without rendering. All downloads checksum-pinned at build time; the build runs detached with logs.

Evidence: two builds from the same pins produce the same digest; the both-engine smoke test renders the test page on each engine and writes one PNG per engine (build-time only); the container passes the phase 5 spool and egress smokes. The service-trimming measurement (whether the synchronous entrypoint path can drop the API, worker, PostgreSQL, RabbitMQ and Redis) is taken here and, if it favours trimming, lands as a spec 04 change with the measurements recorded.

## Phase 4: screen fixtures and tuning

In `prompt-injection-defense/`: build the fixture set of spec 02 section 9 (one positive and one benign near-miss per pattern family across S1 to S11, seeded from deepset prompt-injections, AgentDojo strings, Agent Threat Rules shapes and OWASP shapes paraphrased, plus our own benign corpus), write the runner tool there, and record the first baseline in `results/` (per class hits, misses and false positives). Experiments with pattern variants run from that folder's tools against the fixtures; a variant earns a place in the Rust screen crate only with a baseline behind it, and severity changes are spec changes with a new baseline, never runtime knobs.

Evidence: a versioned fixture set and baseline record exist, the screen crate tests run the set, and every pattern family in the table has at least one positive and one negative case.

## Phase 5: end-to-end smoke

In `e2e-smoke-tests/`, entered through `run-windows.ps1` and `run-linux.sh` once the runners exist: container smoke, spool round-trip, egress-only (direct 80 and 443 dropped, no resolver, fetches only through webmoat's listener), the standalone MCP-to-record round-trip, and the screen-fixtures check invoking the runner from `prompt-injection-defense/`. Exit 0 pass, 1 check failed, 2 setup wrong, as in ntfy.

Evidence: every check passes against the built image and binaries on Windows; Linux entry points exist for the layers that run there.

## Phase 6: bridged mode

After standalone is proven end to end. Webmoat's bridge line client (demand, release, status poll, repair-once rule) is built and tested against a fake behind the spec 03 wire first, then against the real bridge when its loader ships; the fake carries no dependency on the loader. Bridge-side handling of the initial `bridge:web` lane ask (inbox poll, gate decision, interim hold-on answers while starting locally or remotely after Wake-on-LAN and a peer-bridge start, final stack-up or refusal lane response, whole-stack shutdown at TTL expiry) is bridge work this stack depends on for the first web ask that starts the whole stack but does not build. The inbox entry itself starts the stack, with no relay wake recorded; interim holds stay sparse because each arrives as a prompt delivery, and the agent tool dedupes a repeated final answer. Relay-side constraints recorded for that client: interim answers deliver independently with no relay linkage or dedupe, so the bridge throttles cadence and marks interim versus final itself; id and ack discipline are bridge-side (409 on retry means already queued, ack frees the id, relay restart empties the inbox so reissue uses a new id); delivery can refuse an undiscovered project or session, so the ack follows successful final delivery; the endpoint has four request workers with 35 s delivery holds, 503 busy on a fifth concurrent request to retry, and 35 s client read timeouts; the token 401 re-read retry applies, and the fresh-root token-wait window is retryable bootstrap, not a lane fault. The installer writes the three definitions (`webmoat`, `webmoat-container`, `gatehouse`) under each app root's `bridge/` directory and prints the path for `foton-bridge definitions add`; managed mode (`install --no-autostart` marker, planned-stop handoff, no adoption) lands in both binaries. The gate decision point is implemented only when the bridge settles its form and client-identity visibility; no gate client is built before then. The Docker or Podman host prerequisite is bridge configuration in this mode and webmoat's own start path in standalone, started before the first container dependent in each.

Evidence: bridged demand and release work against the real bridge; held and exhausted map to `busy`; a container end records `exited` with `forced` semantics per spec; definitions stay unread until the loader exists and no code path depends on them before then.

## Open decisions register

- TTL wake triggers, the order in which the bridge starts webmoat and gatehouse and expiry values for `gatehouse` and webmoat (phase 0, blocks phase 6 definitions and policies).
- Gate form and client-identity visibility (bridge-side; blocks only the gate client, phase 6).
- Traffic-integrity wire pin: algorithm (candidate BLAKE3), field names and tag, keying per hop, stream chunk and trailer form (blocks hash fields only; hooks ship in phase 2).
- Deploy as separate binary or subcommand (phase 0).
- Quota values (per-client pending, queue, batch) and parallel-page concurrency: initial values in specs, measured and fixed after phase 2 evidence.
- Screen severities: v1 proposal until the phase 4 baseline tunes them by spec change.
- Image digest reproducibility: proven or refuted in phase 3.
- Wake producer and bridge-to-sibling snapshot: bridge-and-relay or bridge-and-sibling decisions, wholly outside this stack; nothing here waits on either.

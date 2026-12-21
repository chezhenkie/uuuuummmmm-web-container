# webmoat, gatehouse and the container - decision record

This record keeps the service-level decisions that cut across the specifications. Normative behavior lives in `docs/specsheet/00-09`; verified upstream Firecrawl and Playwright facts live in `docs/firecrawl-info/`. Where a decision was superseded, the current decision is stated first and the old scope is named as rejected.

## Current direction (owner, 2026-12-20)

- Verdict: total architecture failure, worst failure with an agent, AI slop at peak. The shipped product is a glorified URL fetcher with no screenshots, no page actions, no sessions, no PDF or Office parsing, no search, map, crawl or discovery, and zero Firecrawl platform capabilities.
- Firecrawl is the centre of the project and stays, service and name included. Its full local scraping platform must run locally: scrape engines and formats, `/v2/parse`, map, crawl, batch scrape, SearXNG or DuckDuckGo search, local-LLM extraction and formats, webhooks and queue workers.
- Playwright is bundled with Firecrawl, not separate. Direct browser control (screenshots, PDF, actions, evaluate, waits, network capture, dialogs, downloads, frames, sessions, tracing, video, HAR) must be exposed through Firecrawl's bundled Playwright because Firecrawl's local API gates those behind hosted Fire-engine. Never suggest dropping Firecrawl, building on raw Playwright alone or treating Playwright as separate.
- Local only, no cloud API or hosted service. State the exact layer that gates a capability; never present Firecrawl's hosted gate or a trimmed stack as a local engine limitation.
- Standard agent tools already took screenshots and searched the web without any web container. The agent is the problem: it trimmed the stack, wrote fetch-only specs, audited itself against those specs and did not flag capability loss. Compliance is not adequacy.
- Rebuild implementation waits on an owner-approved architecture plan covering container topology, capability and artifact schemas, screening of new outputs, session storage and resource limits.

## Architecture decisions

- Two Rust binaries outside the container: `webmoat` (egress listener, screening, spool, model keys, model calls, record) and `gatehouse` (MCP entry, bearer tokens, admission, forwarding, task records, result cache). The bridge supervises only in bridged mode and reads no webmoat control token.
- One disposable Docker container is the untrusted zone for Firecrawl and its bundled Playwright and browsers. It holds no agent, model key, client credential, screen code or record; it reaches the network only through webmoat's egress listener; TLS is never intercepted; no usable resolver in the container.
- The container target is the full local Firecrawl stack plus direct control through Firecrawl's bundled Playwright, after owner approval. Current Compose research: `api`, `worker`, `extract-worker`, `nuq-worker` pool, `nuq-prefetch-worker`, `nuq-reconciler`, `playwright-service`, Redis, RabbitMQ and NuQ Postgres, with optional FoundationDB. Firecrawl publishes no official single-container image; a supervised single container is an inference that needs an approved plan and proof.
- Playwright 1.58.1 is bundled in Firecrawl at `apps/playwright-service-ts`; the current image runs `playwright-chromium` on port 3000 and `playwright-firefox` on port 3001. Chromium currently runs unsandboxed because Playwright appends `--no-sandbox` unless `chromiumSandbox: true` is passed and the service adds explicit no-sandbox flags; Firefox keeps its sandbox. The target must genuinely enable the Chromium sandbox.
- Docker is the only container runtime; the previous runtime is purged and no tracked file mentions it. `webmoat-net` is an operator-created prerequisite; a missing network fails start naming the create command. Image digest pin current: `sha256:167c2a9659855b13a1ea6a75ee9c0946f051c5e1000c844db4f97d46e7f026b6` at 539184732 bytes from GHA run 50247710385; container edits require a new proof and updated pin before release.
- One task entry: gatehouse MCP `ask`/`result` today, extended capability surface after approved design. Tasks enter only through the agent-initiated gatehouse MCP path; no web-initiated ingress. The relay web route is an agent MCP client reaching gatehouse `/mcp`, not an ingress.
- Token split: webmoat holds model keys and its per-process control token; gatehouse holds salted-hash client tokens and the optional raw shim token file; bridge reads neither. Config is strict and operator-owned; webmoat and gatehouse never rewrite config; model selection stays single operator-configured with no auto fallback or self-editing in webmoat.

## Screening and data path decisions

- Screening is deterministic code in `webmoat-screen`, never a model call: high refuses, medium warns and drops overlapping quotes, low warns. Warnings carry rule, class, severity, count and sources, never matched text; cap 32. Hidden text is 1 MiB per source, visible and pre-stage-5 text 16 MiB, links 1000, decode budgets cheap 1 round 64 KiB/64 candidates, standard 2 rounds 256 KiB/256, max 3 rounds 512 KiB/512 with hidden partition 128 KiB/128; spans u32; severities stay v1 in every tier.
- Screen tiers cheap, standard and max are built; extend-max phases A-E are built and documented; braille is approved for standard and max but not built pending cost measurement; fresh Layer B pilot and phase 8 tuning wait.
- Container capture format in the spool result JSON file `out/<task-id>.json` (JSON fields `body` and `hidden[]`): returned `body` and `hidden[]` are pinned by `container-contract` fixtures; computed-style hiding, shadow DOM and canvas are not captured today and are audit findings for the rebuild.
- Target new content: markdown and cleaned HTML keep text and link screening; PDF and Office text joins visible/hidden screening with per-format caps; binary artifacts are untrusted and need declared caps, host validation and screening or withholding policy before agent exposure. Exact rules require fixtures, spec change and baseline before implementation.
- Spool caps built: request 32 KiB, batch file 1 KiB, result 16 MiB, body default 4 MiB; failed page keeps `partial:true`; task fails only when every page fails. Spool carries JSON only today; target artifact and session paths require owner-approved spec and write inventory.
- Outcome/record: agent-facing record is short, quotation-led, sources from allowlisted hosts, warnings/source details attached by code; screened JSON stays inside webmoat; cap 32 KiB; model input bounded by `model.maxInputChars` default 24000 max 65536; missing key yields `failed/no_model_key`.

## Network, tokens and hashing decisions

- Egress is webmoat's listener in the same process; per-client host lists bind batches to one client; container has no resolver, listener resolves once and connects only vetted addresses; built egress allows ports 80 and 443 and denies private, loopback, link-local, CGNAT and interface addresses; target local/intranet or nonstandard port support needs explicit bounded design.
- `blocklist` research records premade and custom feed evidence in `docs/blocklist-research/`; no feed enabled by default; custom feeds keyless HTTPS, redirects refused, 16 MiB cap.
- `bodyHash` v1: unkeyed BLAKE3 `blake3:` plus 64 lowercase hex over exact transferred bytes; loopback carriers on `POST /v1/tasks` and `GET /v1/tasks/{id}` reply; gatehouse `/mcp` request and bodied reply carriers; `mcp.requireHashClients` strict inbound list; absent accepted v1 for unlisted clients; wrong or malformed fails closed; short prefixes only in errors and logs; keyed and streaming hashing are not used in production paths yet. Spec 08 is normative.
- Control endpoints: one request per connection, `Connection: close`, 5 s deadline with 408, caps 32 KiB task submit, 4 KiB other webmoat routes, 16 KiB gatehouse; 413 over-cap envelope. Status plain text fixed order always exits 0. Lock ready requires pid, canonical exe, start within 30 s and phase ready.

## Deployment and bridge decisions

- Standalone: no bridge; OS service manager or five-minute `ensure` starts webmoat and gatehouse; webmoat owns the container. Bridged: bridge is only boot process, starts relay first; webmoat, gatehouse and container are on-demand; gatehouse `idleAfterMs` 900000 is whole-group idle stop; webmoat has no expiry; bridge owns container start, probe, expiry and release. Start order webmoat then gatehouse; stop reverse.
- First web ask arrives on relay lane `bridge:web`; bridge starts webmoat, waits lock ready, starts gatehouse, then answers. Gatehouse never calls the bridge. Mode is install state, never a runtime switch.
- Project writes no host network state, no routes, portproxy rows, firewall rules, DNS records and never elevates; only its own ensure-only startup entries.

## Release and documentation decisions

- Release rules: CHANGELOG only Added, Changed and Fixed sections, no spec links or duplicated spec detail; release text uses same sections plus extra info. Local gitignored `releases/` holds verified assets of newest GitHub release. `v0.7.0` is published (commit d58aa68, tag v0.7.0, workflow 50469484374 green) with five assets; its container is rejected fetch-only scope.
- Docker disk rule: never build, pull, load or run Docker images locally unless a Docker task was explicitly requested; keep `DockerDesktop.vhdx` under 6 GiB; never prune volumes, reset Docker data or start/stop Docker Desktop or compact without explicit owner instruction. Plan `DOCKER-DISK-BLOAT-PLAN.md` is paused behind the architecture rebuild.
- Public restraint: tracked files stay machine-neutral, no secrets or machine specifics. Handoff is lean state and pointers, not a specsheet. Docs use ASCII, straight quotes, hyphen dashes, short paragraphs and lines at most 700 characters with no broken paragraphs.
- Research record: `docs/firecrawl-info/` holds verified stack, feature, Playwright, skills and gap-audit reports; `docs/blocklist-research/` holds provider evidence; `ARCHITECTURE-FAILURE-REPORT.md` holds the owner verdict and failure analysis; `docs/specsheet/` holds the rewritten target specifications.

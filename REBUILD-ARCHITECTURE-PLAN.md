# Rebuild architecture plan

Status: plan direction approved by the owner 2026-12-22; Phase 1 (architecture and boundary freeze) in progress. Step 1.1 and Gate G1.1 passed 2026-12-27; step 1.2 is next. Phase 1 edits only this plan and, after decisions, specs and docs; no application code changes before its gates pass.

Authority: [AGENTS.md](AGENTS.md), [ARCHITECTURE-FAILURE-REPORT.md](ARCHITECTURE-FAILURE-REPORT.md), [docs/specsheet/00-overview.md](docs/specsheet/00-overview.md) through [09-files-and-writes.md](docs/specsheet/09-files-and-writes.md), and the verified upstream research in [docs/firecrawl-info/README.md](docs/firecrawl-info/README.md). This plan fills the open architecture decisions those documents record; it does not override a spec until the matching gate passes and the spec is updated.

## Direction and scope

Firecrawl is the centre of the product and runs as Firecrawl locally: scrape engines and formats, PDF and Office parsing, map, crawl, batch scrape, local search, extraction, local-LLM formats, queue workers and webhooks, with no cloud API or hosted service. Playwright stays bundled with Firecrawl as its browser driver and service component; direct browser control is exposed through Firecrawl's bundled Playwright, not as a separate Playwright product.

Owner decision 2026-12-22: audio and video are out of the restore plan. Firecrawl audio/video formats and Playwright video recording are excluded. All other target capabilities stay in unless the owner approves a change.

Hosted-only pieces are not restore targets and stay named as local gates: Fire-engine engines, cloud browser/interact, hosted OCR, hosted search/highlights, index cache and lockdown, change tracking, hosted agents, PII redaction, deterministic JSON code sandbox, product/menu formats, and cloud extraction. WebKit stays uninstalled.

Invariants that every phase keeps:

- Firecrawl, its workers and its bundled Playwright and browsers live in one disposable container boundary. The container holds no agent, model key, client token or credential, prompt injection defense code or task record.
- The spool is the only data exchange between host and container; the container reaches the network only through webmoat's egress listener. No container ports are published, no TLS is intercepted, no usable resolver is supplied, and the project writes no host network state.
- All returned text and artifacts pass webmoat validation, byte caps and the relevant deterministic prompt injection defense or declared artifact policy before model input or agent delivery. Prompt injection defense never calls a model and runs outside the zone it filters.
- Model keys stay host-side. No raw page text reaches a model before prompt injection defense.
- Docker builds, pulls, loads and runtime proofs happen only through the approved GitHub Actions `workflow_dispatch` path, never locally.
- Tracked documents stay machine-neutral, ASCII and checked by `python tools/check-docs.py`.

## Four phases and exit gates

| Phase | Goal | Exit gate |
|---|---|---|
| 1 | Architecture and boundary freeze | Owner-approved decisions, updated specs and verification matrix; no implementation code changed |
| 2 | Foundation vertical slice: screenshot and PDF end to end | Contract, container and MCP tests prove schema, artifact path, prompt injection defense, sandbox and retrieval |
| 3 | Playwright control expansion | Full approved Playwright control matrix minus video passes in both engines with caps, sessions and artifacts |
| 4 | Firecrawl local stack restore and release | Every in-scope local Firecrawl feature and browser capability verified end to end; release checks green |

A gate is binary. A failed gate stops the phase; a change to scope, topology, caps or security policy returns to the owner before work continues.

## Phase 1: Architecture and boundary freeze

Purpose: settle every decision the specs mark open before production code changes. Phase 1 may edit this plan and, after decisions are approved, specs and docs. It does not edit application code, container code, schemas in code or tests.

### 1.1 Baseline, capability matrix and exclusions

Work:

- Record the built v0.7.0 boundary and exact change sites: gatehouse MCP `ask`/`result`, webmoat intake/queue/runner/spool, screen, egress, `webstack-definition`, container entrypoint and patched Playwright service.
- Publish the capability matrix: Firecrawl scrape engines/formats/options, parse, map, crawl, batch, search, extract and local-LLM formats; Playwright screenshots, PDF, interaction, evaluate, waits, network control, emulation, sessions, tracing and HAR; host prompt injection defense, records and artifact retrieval.
- Record exclusions explicitly: audio/video formats and Playwright video recording; hosted-only pieces listed above; WebKit; optional services such as FoundationDB and OCR.
- Put ambiguous local v1 features to the owner for explicit disposition instead of silent trimming: deep research, llms.txt, webhooks, monitors, upload-reference parse flow and optional SearXNG packaging.

Deliverable: capability matrix, exclusion list and evidence pointers in this plan.

Gate G1.1: owner confirms the in/out matrix, exclusions and dispositions. No in-scope capability is removed without an owner decision.
Status: passed 2026-12-27. Matrix and exclusions confirmed 2026-12-23; dispositions recorded below.

#### 1.1 record: built v0.7.0 baseline and exact change sites (2026-12-22)

The shipped v0.7.0 build (commit d58aa68, tag v0.7.0, container image digest `sha256:167c2a9659855b13a1ea6a75ee9c0946f051c5e1000c844db4f97d46e7f026b6`) is the rejected fetch-only stack. Its chain is agent -> gatehouse MCP `ask`/`result` -> webmoat -> host spool JSON -> one disposable container -> Firecrawl `apps/playwright-service-ts` `POST /scrape` -> entrypoint cheerio hidden extraction -> webmoat prompt injection defense -> host model -> `record-v1`. Evidence: `ARCHITECTURE-FAILURE-REPORT.md` sections 1-4 and `docs/firecrawl-info/05-project-gap-audit.md`.

- **gatehouse MCP surface.** `tools/list` returns exactly `ask` and `result` (`src/crates/gatehouse-mcp/src/lib.rs`, `tool_schemas`, `call_tool`). `ask` accepts `query`, 1-5 `urls`, optional `engine` `chromium|firefox`, `additionalProperties: false`; `result` accepts `taskId`; any other tool name is rejected. Specs 03 section 5 and 07. Change site: capability tools, `result-v1`, artifact retrieval, uploads and cancel in 1.5, with metadata in `gatehouse-tasks` and forwarding and carriers in `gatehouse-forward` and `gatehouse-mcp`.
- **gatehouse forward and records.** Loopback `POST /v1/tasks`, `GET /v1/tasks/{id}` and cancel carry `bodyHash`; `tasks.json` is metadata-only; the result cache is memory-only and read-once (`src/crates/gatehouse-forward/src/lib.rs`, `src/crates/gatehouse-tasks/src/lib.rs`). Change site: capability state, artifact descriptors and counts, quota fields and carriers for any new route (1.4-1.6).
- **webmoat intake.** Strict 10-field envelope `v`, `taskId`, `client`, `query`, `urls`, `engine`, `budget`, `deadlineMs`, `schema`, `createdAt`; unknown fields fail; `schema` must be `record-v1`; engines are `chromium|firefox` (`src/crates/webmoat-intake/src/lib.rs`, `ENVELOPE_FIELDS`, `TaskSpec`). Change site: capability-aware envelope and validation (1.4, 1.5).
- **webmoat queue and batches.** Per-client lanes, one batch at a time, task states `queued`, `running`, `done`; completed records in memory 300000 ms and at most 512; cancel discards a running result with `cancelled_running` (`src/crates/webmoat-queue/src/lib.rs`, spec 02 section 6). Change site: capability kind, job states, cancel propagation and lifetime policy (1.6).
- **webmoat runner.** 4115 lines mixing container lifecycle, spool polling, `parse_page`, screen call, model call, quote verification, `enforce_record_caps` and `record-v1` (`src/crates/webmoat-runner/src/lib.rs`; `src/crates/webmoat-model/src/lib.rs`). Change site: capability dispatch, `result-v1` pipeline, artifacts and stores; separate the record pipeline from container lifecycle where 1.6 requires it.
- **webmoat spool.** JSON only: `in/batch.json` at most 1 KiB, `in/<task-id>.json` at most 32 KiB, `in/end`, `out/<task-id>.json` up to the configured result cap (16 MiB); `.part` then rename; sweep at run start and after each batch (`src/crates/webmoat-spool/src/lib.rs`, `REQUEST_MAX_BYTES`, `BATCH_MAX_BYTES`, `read_result`). Change site: spool v2 layout, uploads directory, artifact descriptors, atomic order, caps and trusted manifest (1.4).
- **webmoat prompt injection defense.** 7802-line deterministic prompt injection defense for HTML and text with `screen_page` entry, S1-S11 rules, caps 16 MiB visible, 1 MiB hidden and 1000 links; accepted types are `text/*`, `application/xhtml+xml`, `application/json` and `+json`; fixtures and baselines are built (`src/crates/webmoat-screen/src/lib.rs`; spec 06). Change site: keep the rule engine; add format adapters and declared artifact policies with fixtures and a fresh baseline (1.7).
- **webmoat egress.** In-process listener; per-client host list; ports 80 and 443 only (line 759); `addr_refused` (line 248) denies private, loopback, link-local, CGNAT and interface addresses; one resolution and vetted connect; no TLS interception (`src/crates/webmoat-egress/src/lib.rs`, spec 02 section 8). Change site: bounded local-target rule and webhook, SearXNG and model destination policy if approved (1.7).
- **webstack-definition.** `container_definition` emits `docker run -d` with `--network webmoat-net`, `--add-host host.docker.internal:host-gateway`, `--dns 127.0.0.1`, `--read-only`, `--cap-drop ALL` plus `SETUID`, `SETGID` and `KILL`, `--security-opt no-new-privileges`, spool bind mounts, tmpfs `/run` and `/tmp`, proxy env, `--memory`, `--cpus 2`, `--pids-limit 512` and the digest-pinned image; policy readyTimeoutMs 15000 and maxLifetimeMs 900000 (`src/crates/webstack-definition/src/lib.rs`, `validate_container_definition`). Change site: resource envelope, tmpfs budgets, pids and CPU, readiness bound and definition cross-checks (1.2, 1.3).
- **container image and entrypoint.** Ubuntu 26.04 base, Node 22, Firecrawl `v2.11.162` `apps/playwright-service-ts` only, Playwright 1.58.1, ungoogled Chromium 145 and Firefox 146.0.1, s6-overlay 3.2.1.0; services `playwright-chromium` 3000, `playwright-firefox` 3001, `init-proxy`, `entrypoint`; `entrypoint.mjs` (705 lines) serial loop, fixed `POST /scrape` `{url, wait_after_load: 1000, timeout <= 30000}`, cheerio `extractHidden`, 2 s heartbeat, exits 0 on `in/end` (`container/Containerfile`, `container/build.lock`, `container/entrypoint/entrypoint.mjs`, `container/s6/`; spec 04).
  Change site: full local Firecrawl stack, supervisor and service graph, entrypoint tasks for each capability and artifact staging (1.2, 1.3, 1.8, phase 2, phase 4).
- **Playwright service patch.** 93-line patch adds the Firefox branch, `BROWSER` switch, `CHROMIUM_PATH`, DNS-over-HTTPS off, `finalUrl`, error message and SIGTERM shutdown; it removes the literal `--no-sandbox` but keeps `--disable-setuid-sandbox` and `--no-zygote` and never passes `chromiumSandbox: true`, so Chromium runs unsandboxed; only `GET /health` and `POST /scrape` exist (`container/patches/playwright-service.patch`; spec 05; `docs/firecrawl-info/03-firecrawl-playwright.md`). Change site: sandbox fix and bounded control routes with a session manager (1.3, 1.8; phases 2-3).
- **Kept host core.** `webstack-control`, `webstack-core`, `webstack-hash` (`bodyHash` carrier), `webstack-types` envelopes, `webmoat-bridge`, `webmoat-blocklist`, `gatehouse-tokens`, model key handling and the prompt injection defense rule engine stay; they change only where a gate approves a new carrier, store or definition field.

#### 1.1 record: capability matrix (in scope unless excluded below)

Firecrawl local platform inside the container (evidence: `docs/firecrawl-info/02-firecrawl-local-features.md`):

| Capability | In-scope local mechanism |
|---|---|
| Scrape engines | `playwright`, `fetch` (undici), `pdf` (local text PDF, `pdf-parse` fallback, parsers, `maxPages`, fast mode), `document` (`.docx .doc .odt .rtf .xlsx .xls`) |
| Scrape formats | `markdown` (default), cleaned `html`, `rawHtml`, `links`, `images`, `attributes` |
| Scrape options | `onlyMainContent`, `onlyCleanContent`, `includeTags`, `excludeTags`, `removeBase64Images`, `headers` (Cookie seeding across redirects), `waitFor` (at most 60 s and at most half of `timeout`), `timeout`, `skipTlsVerification`, `fastMode`, `blockAds` (local always blocks; false is unsupported) |
| Parse | `POST /v2/parse` multipart for HTML, HTM, XHTML, PDF, DOCX, DOC, ODT, RTF, XLSX and XLS up to 50 MB; no PPTX; local engines only; upload-reference route excluded (multipart host upload path only, G1.1) |
| Map | Local sitemap, robots.txt and link graph discovery, domain and path filters, query handling and limits; local ranking over sitemap results for `search` |
| Crawl | Async crawl with include and exclude paths, `maxDiscoveryDepth`, `limit`, whole-domain and subdomain switches, external link switch, sitemap modes, dedupe, query stripping, delay, concurrency, scrape options, status pagination, errors, cancel, params preview |
| Batch scrape | Async list scrape with append, invalid URL filtering, concurrency, cancel, status and errors |
| Search | Local SearXNG endpoint (web) running inside the container (G1.1); DuckDuckGo HTML fallback is fragile and anti-bot; github, research and pdf categories via `site:`; include and exclude domains, language, country, timeout, limit and result scraping |
| Extract | `POST /v1/extract` and `POST /v2/extract` with URLs or prompt (prompt-only uses search), schema, systemPrompt, limit, ignoreSitemap, includeSubdomains, allowExternalLinks, enableWebSearch, scrapeOptions, showSources, timeout; RabbitMQ `extract.jobs`, Redis state; model path per 1.7 |
| Local-LLM formats | Scrape formats `json` (schema or prompt), `summary`, `question` and `query` freeform through a local OpenAI-compatible or Ollama endpoint; model path per 1.7 |
| Local workflows | `POST /v2/crawl/params-preview` (local-LLM), `POST /v2/scrape/:jobId`, crawl WebSocket, ongoing and active, concurrency check, queue status, `useMock` fixtures |
| Webhooks | Local crawl, batch and extract events, unsigned delivery (G1.1); payloads carry event metadata only (job id, status, URL, counts) and never page content or artifacts; the receiver fetches data through authenticated MCP `result` and `artifact`; destination policy in 1.7; `ALLOW_LOCAL_WEBHOOKS` stays off |
| Monitors | Excluded as a named local gate (G1.1): upstream scheduler is default-disabled behind DB auth and monitoring flags and needs main schema plus external email, Slack and Gemini; no monitor work in the rebuild phases |
| Deep research, llms.txt | In scope (G1.1): `/v1/deep-research` (LOCAL+LLM+SEARCH, BullMQ) and `/v1/llmstxt` (LOCAL+LLM, BullMQ); Supabase cache excluded |

Playwright direct browser control through Firecrawl's bundled Playwright (evidence: `docs/firecrawl-info/03-firecrawl-playwright.md` and spec 05):

| Group | In-scope operations |
|---|---|
| Screenshots | `page.screenshot` and `locator.screenshot` with fullPage, clip, mask and maskColor, omitBackground, PNG or JPEG quality, animations, caret, scale, style and timeout |
| PDF | Chromium `page.pdf` with format, width, height, margin, scale, landscape, printBackground, header and footer templates, pageRanges, preferCSSPageSize, tagged and outline; Firefox returns the named unsupported error |
| Locators and readers | CSS, role, text, label, placeholder, alt, title, test-id and XPath locators, frameLocator, filter, has, nth, first and last, ariaSnapshot, boundingBox, visibility and state checks, attributes, innerHTML, innerText, textContent and inputValue |
| Interaction | click, dblclick, hover, tap, check, uncheck, fill, clear, press, pressSequentially, selectOption, setInputFiles, dragTo, dispatchEvent, focus, blur, scrollIntoViewIfNeeded; keyboard, mouse and touchscreen controls |
| Page events | Dialogs accept and dismiss with prompt text; downloads with saveAs, stream, cancel, delete and failure; file choosers and buffer uploads; popups, tabs, opener and navigation; frames and workers |
| JavaScript and clock | evaluate, evaluateHandle, selector, locator, frame and worker evaluate; addInitScript, addScriptTag, addStyleTag; exposeFunction and exposeBinding; clock install, setFixedTime, setSystemTime, pauseAt, resume, runFor and fastForward |
| Waits | waitForSelector and locator waitFor with attached, detached, visible and hidden states; waitForFunction, waitForURL, waitForLoadState, waitForRequest, waitForResponse and waitForEvent; back, forward and reload |
| Network | Request, response, finished, failed and WebSocket events and readers; route, unroute and unrouteAll with continue, abort, fallback, fetch and fulfill; routeWebSocket; HAR record and replay; APIRequestContext |
| Emulation | viewport, screen, deviceScaleFactor, hasTouch, isMobile (Firefox rejects), userAgent, locale, timezoneId, geolocation, permissions, colorScheme, reducedMotion, forcedColors, contrast, offline, javaScriptEnabled, extraHTTPHeaders, httpCredentials, clientCertificates, ignoreHTTPSErrors, bypassCSP, baseURL, serviceWorkers and acceptDownloads |
| Sessions and state | Cookies add, read and clear; storageState export and import with cookies, localStorage and optional IndexedDB; sessionStorage through evaluate or init script; launchPersistentContext; multiple isolated contexts; host-held opaque snapshots per 1.6 |
| Tracing | `context.tracing` start, stop, startChunk and stopChunk with screenshots, DOM snapshots, network and optional sources; trace viewer output |
| ARIA snapshots | `locator.ariaSnapshot()` |
| Coverage and internal CDP | Chromium-only JS and CSS coverage and bounded internal CDP helpers; no raw CDP across the container boundary; evaluate and CDP policy settled in 1.8 |
| Excluded engine surface | Video recording, audio and WebKit (see exclusions) |

Host trust layer and delivery (evidence: specs 02, 03, 06, 08, 09 and gates 1.4-1.8):

| Area | Rebuild scope |
|---|---|
| Prompt injection defense | Keep the deterministic prompt injection defense; add per-format adapters and declared artifact policies for markdown, cleaned and raw HTML, links, images and attributes, PDF and Office text, JSON, extract and search results, ARIA and evaluate text, network data and HAR, screenshots, PDFs, downloads, traces and session state; binary artifacts never enter model input; new rules and fixtures before code (1.7) |
| Records | `ask` keeps `record-v1`; non-model capabilities return `result-v1`; gatehouse stores metadata only, never query, page content, URLs, quotes or bytes (1.5) |
| Artifacts | Host-owned store outside gatehouse with validation, caps, host-verified manifest built by webmoat, host-side byte count and digest, MCP retrieval with bounded chunks or image content, TTL and quota (1.4-1.6) |
| Uploads | Chunked MCP upload through gatehouse to a webmoat-owned staging store with TTL, quota, exact byte count and `bodyHash`, or an approved alternative; no container path leaks (1.5) |
| Model | The container performs acquisition only; webmoat runs prompt injection defense on returned text then calls the operator-configured host model; keys stay host-side (1.7) |
| Integrity | Existing `bodyHash` carriers stay; new artifact and capability carriers are defined; no container manifest or digest is trusted (1.4, spec 08) |

#### 1.1 record: exclusions

- Audio and video: Firecrawl audio and video formats and Playwright video recording are out of the restore plan by owner decision 2026-12-22. This stays fixed unless the owner later changes scope.
- Hosted-only Firecrawl pieces stay named local gates and are not restore targets: Fire-engine engines (`fire-engine;chrome-cdp`, `tlsclient`, stealth), cloud browser, interact and agents (`/v2/browser`, `/v2/interact`, `/v2/scrape/:jobId/interact`, `/v2/agent`), hosted OCR and layout PDF services (MinerU, FirePDF, RunPod), hosted search and highlights (and the developer search category needing `RESEARCH_PROXY_URL`),
  index cache and lockdown (`maxAge`, `minAge`, `storeInCache`, `lockdown`, profiles, cached screenshots), change tracking (main schema and GCS), hosted agents, PII redaction (`FIRE_PRIVACY_URL`), deterministic JSON code sandbox (`CODE_SANDBOX_URL`), product and menu formats, cloud extraction, and the external engines exchange, wikipedia and x-twitter.
- Hosted-key formats and options: `highlights`, `query` mode `directQuote` (Fireworks), `screenshot`, `branding`, `actions`, `mobile` and `location` through Firecrawl's own API (browser control comes through Firecrawl's bundled Playwright per 1.8, not through Firecrawl's hosted gates), `deterministicJson`, `changeTracking`, `redactPII` and the index cache family.
- WebKit: not installed and not a target; the engines are Chromium and Firefox.
- Optional services: FoundationDB (`NUQ_BACKEND=fdb`), OCR (local PDF parsing is text-only), and the Supabase cache in llms.txt (G1.1: llms.txt stays in scope, external cache excluded).
- Monitors (`/v2/monitor*`): excluded as a named local gate (G1.1, owner 2026-12-27). Stock scheduler is default-disabled behind DB auth, tables live in the main application schema, and Resend email, Slack OAuth and Gemini `judgeChange` are not local.
- Upload-reference parse flow (`POST /v2/parse/upload-url`, `PUT /v2/parse/upload/:uploadId`, `PARSE_UPLOAD_REF_SECRET`): excluded as a named local gate (G1.1, owner 2026-12-27). Parse uses multipart `/v2/parse` through the approved host upload path only.
- Webhook HMAC signing (`SELF_HOSTED_WEBHOOK_HMAC_SECRET`, `X-Firecrawl-Signature`): excluded (G1.1, owner 2026-12-27). Webhooks stay in scope as unsigned metadata-only notifications; payloads never carry page content or artifacts; `ALLOW_LOCAL_WEBHOOKS` stays off.

#### 1.1 record: owner dispositions (Gate G1.1)

Matrix and exclusions confirmed as written by the owner 2026-12-23. Remaining dispositions given 2026-12-27; Gate G1.1 passed 2026-12-27.

1. Deep research (`/v1/deep-research`): keep in scope (owner, 2026-12-23). Needs the BullMQ worker, search and model paths.
2. llms.txt (`/v1/llmstxt`): keep in scope (owner, 2026-12-23). The Supabase cache stays excluded; local scrape and the host model path only.
3. Webhooks (crawl, batch and extract events): keep in scope, unsigned delivery (owner, 2026-12-27, choice 3B).
   Destination policy is settled in 1.7; `ALLOW_LOCAL_WEBHOOKS` stays off and never becomes a global bypass. HMAC signing with `SELF_HOSTED_WEBHOOK_HMAC_SECRET` is dropped.
   Payloads carry event metadata only (job id, status, URL, counts) and never page content or artifacts, so nothing bypasses webmoat validation and prompt injection defense; the receiver uses authenticated MCP `result` and `artifact` for the data.
4. Monitors (`/v2/monitor*`): exclude as a named local gate (owner, 2026-12-27, choice 1A).
   Upstream starts the scheduler only when `USE_DB_AUTHENTICATION && !DISABLE_MONITORING`; tables live in the main application schema, not `nuq.sql`; Resend email, Slack OAuth and Gemini `judgeChange` are not local. No monitor work in the rebuild phases.
5. Upload-reference parse flow (`POST /v2/parse/upload-url`, `PUT /v2/parse/upload/:uploadId`): exclude as a named local gate (owner, 2026-12-27, choice 2A).
   The parse capability stays in scope through the approved host upload path (gatehouse MCP upload, webmoat staging store, spool) and multipart `/v2/parse` inside the container. `PARSE_UPLOAD_REF_SECRET` and the two-step upload-url route do not enter the container.
6. Optional SearXNG packaging: inside the container (owner, 2026-12-23). 1.2 topology and 1.3 envelope account for its size and memory; no host local-target rule is opened for search.

### 1.2 Container topology, supervision and upstream pin

Work:

- Decide one topology. Recommended: one supervised container running the Firecrawl API harness (API, queue worker, extract worker, NuQ workers, prefetch worker, reconciler), PostgreSQL 17 with `pg_cron` and NuQ schema, Redis, RabbitMQ, the Playwright services for Chromium and Firefox, and SearXNG inside the container per the G1.1 disposition. Internal services bind loopback only; no ports are published.
- Decide supervisor and service graph: s6-overlay or chosen supervisor; dependency order from databases and brokers to Firecrawl API and Playwright; readiness checks per service; graceful stop order; crash restart policy; exit-code propagation to the container finish hook.
- Compare and record alternatives: narrower worker counts or reduced local process set while keeping every in-scope feature reachable, and a multi-container alternative inside the same container boundary. State why the chosen topology wins.
- Decide the Firecrawl pin: keep `v2.11.162` or move to a verified tag that includes the Playwright DNS-rebinding fix noted in `docs/firecrawl-info/01-firecrawl-local-stack.md`. Record the diff, lockfile and build-input changes, and re-verification needed.
- Fix local-only configuration: `USE_DB_AUTHENTICATION=false`, `ENV=local`, `FIRE_ENGINE_BETA_URL` unset, no cloud or hosted keys, no telemetry, no external database or object storage, no persistent volumes.
- Keep the container filesystem read-only with tmpfs for runtime data, spool mounts as today, non-root user and dropped capabilities.

Deliverable: topology diagram, process/port/user/mount/environment table, startup and shutdown sequence, pin decision.

Gate G1.2: owner approves the topology, process list, supervisor, pin and local-only flags. The one disposable container boundary and no-published-ports rule stay intact.

### 1.3 Resource envelope, readiness and sandbox baseline

Work:

- Set one resource envelope for the full stack: `container.memoryMiB`, CPU count, pids limit, tmpfs budgets for PostgreSQL data/WAL, Redis, RabbitMQ, Firecrawl caches, browser profiles and `/tmp`, and log caps. Reconcile upstream PostgreSQL tuning (`max_wal_size` 16 GB, `min_wal_size` 4 GB) with the tmpfs budget or record an approved override.
- Propose starting values for owner approval and calibration: memory template 12288 MiB inside the existing 512-16384 range, 4 CPUs, pids limit 2048, readiness bound 180000 ms with per-service health checks, and explicit tmpfs sizes. These numbers are proposals; Phase 2 and Phase 4 must measure them and return to the owner before changing them.
- Define the readiness probe: supervisor heartbeat freshness, spool readability, PostgreSQL, Redis and RabbitMQ readiness, Firecrawl API health, and both Playwright service health endpoints. Keep the 2 s heartbeat and fatal startup exit code 3.
- Fix the sandbox rule: Chromium launches with `chromiumSandbox: true`; explicit `--no-sandbox` and `--disable-setuid-sandbox` flags are removed; namespace/seccomp capability is verified; a sandbox launch failure fails closed, never falls back to unsandboxed Chromium; Firefox keeps its sandbox.

Deliverable: numeric envelope table, readiness probe definition and sandbox rule, with required config, definition and spec deltas.

Gate G1.3: owner approves the envelope, readiness bound and fail-closed sandbox rule. Any resource change later needs owner approval.

### 1.4 Host-container boundary and spool v2

Work:

- Confirm the one-way spool as the only host-container channel. The host never calls container ports; the entrypoint calls Firecrawl and Playwright internally inside the container.
- Define the spool v2 layout and atomic order: batch metadata, task request JSON, input upload directory, end marker; result JSON written last after every artifact is staged as `.part` and renamed; no container-written manifest is trusted.
- Define the wire schema and caps as proposals for owner approval: one canonical versioned schema or schema fixtures validated by both Rust host and Node container tests; request JSON up to 256 KiB; result JSON up to 16 MiB; uploads up to the 50 MiB parse limit per file; artifacts up to 64 MiB per file, 64 MiB per task, 256 MiB per batch and 32 files per task; per-batch total spool budget; unknown fields rejected.
- Define artifact descriptors: relative name, kind, media type and byte length from the container; webmoat rejects traversal, symlinks, special files, duplicate names, missing files, wrong media type and over-cap files, computes its own byte count and digest, and builds the trusted manifest outside the container.
- Decide integrity carrier rules under spec 08: no container digest is trusted; host-side digest coverage and recording; whether any new loopback/MCP carrier is needed for artifact retrieval.
- Define sweep, TTL and cleanup of partial files, failed tasks and batch leftovers without trusting container cleanup.

Deliverable: field list, directory layout, cap table, atomic ordering and validation rules.

Gate G1.4: owner approves layout, field names, caps, schema authority, atomic order, manifest and hash rules. Spec 02, 08 and 09 deltas are ready.

### 1.5 Capability surface, result shapes, uploads and retrieval

Work:

- Keep `ask` and `result` semantics for model-answered question-over-pages. Add a structured capability surface for non-model results. Recommended MCP tools: retain `ask`, `result` and add `capability` (discriminated capability request), `cancel` and `artifact`. Compare with per-capability tools and let the owner choose.
- Define `result-v1`: non-model result envelope with version, task id, client, capability, status/outcome, reason, capability payload, warnings, artifact descriptors, sources/partial metadata, timestamps. Inline payload cap proposed at 256 KiB; larger text becomes an artifact. `ask` keeps `record-v1`.
- Define per-capability request parameters and bounds as a bounded subset of Firecrawl request options and Playwright browser controls. Unknown fields fail. Reject unsupported engine/format combinations with named errors.
- Define artifact retrieval through MCP: authenticated client, task ownership check, bounded chunks or MCP image content for screenshots, media type and size caps, no host paths exposed, TTL and read-once or repeat policy decided.
- Define upload path for parse and browser file inputs: chunked MCP upload tool through gatehouse to a webmoat-owned staging store, short TTL, quota, exact byte count and bodyHash rules; or another owner-approved flow. The upload-reference parse route and `PARSE_UPLOAD_REF_SECRET` are excluded by G1.1, so no container credential is needed.
- Extend gatehouse metadata only: capability kind and state, artifact descriptors/counts, timestamps, quotas; never query, page content, URLs, quotes or bytes in `tasks.json`. Keep `bodyHash` rules and define carriers for any new loopback or MCP route.

Deliverable: exact tool names, JSON schemas, result and record shapes, upload flow and spec 03/07/08 deltas.

Gate G1.5: owner approves the MCP surface, schemas, caps, artifact retrieval, upload flow and gatehouse metadata changes.

### 1.6 Sessions, async jobs, lifetime and host stores

Work:

- Decide container and batch lifetime. Recommended: keep one container per batch, one client host list per batch, bounded `batch.maxMs` and `maxLifetimeMs`, no always-on container. Async Firecrawl crawl/batch/extract jobs map to one task that completes, times out or cancels inside its batch deadline; container teardown cancels work. Record whether crawl jobs need higher approved bounds.
- Decide task states and cancel propagation: queued, running, done plus capability kind; cancel reaches the in-container Firecrawl job or Playwright action; result discarded with named reason; restart loses in-flight work with truthful state.
- Decide session support. Recommended: host-held opaque session snapshots under the webmoat root with TTL, per-client quota and mode 0600; host writes snapshots into the next batch input only by reference; container restores them through the approved Playwright route. Sessions never enter model input or logs.
- Decide host stores for returned artifacts and uploads: owned by webmoat, outside gatehouse, no container path leaks, per-client quota, TTL, read-once or repeat rule, cleanup at expiry and stop. Tie TTL to result retention or choose an approved value.
- Specify restart, crash and TTL behavior for results, jobs, sessions and artifacts.

Deliverable: lifetime state diagram, store table with path, format, cap, TTL, quota and cleanup, plus spec 01/02/05/09 deltas.

Gate G1.6: owner approves lifetime policy, job cancel/timeout rules, session and artifact/upload stores, TTLs and quotas.

### 1.7 Prompt injection defense, egress, search and model placement

Work:

- Build the prompt injection defense policy matrix for every new content type: markdown, cleaned HTML, raw HTML, links, images and attributes; parsed PDF and Office text; JSON/extract/search results; ARIA/evaluate text; network data and HAR; screenshots, PDFs, downloads, traces and session state. Assign each a cap, deterministic format adapter or declared artifact policy, and refusal/warning behavior.
- State which types require new spec 06 rules and fixtures with a fresh baseline before code. Binary or opaque artifacts never enter model input. Screenshots and downloads are untrusted visual/binary input; if delivered to the agent, say so and record the accepted risk; no OCR or antivirus is in scope.
- Fix egress rules: keep deny for private, loopback, link-local, CGNAT and interface addresses and ports 80/443 unless the owner approves a bounded local-target rule. `ALLOW_LOCAL_WEBHOOKS` never becomes a global bypass. Decide webhook destinations and internal-versus-external proxy routing inside the full stack; webhooks are unsigned and metadata-only (no page content or artifacts), and the receiver fetches data through authenticated MCP `result` and `artifact`.
- Local search placement is decided (owner, 2026-12-23): SearXNG runs inside the container, with its size and memory counted in the approved envelope; no bounded host target rule is opened for search. 1.7 confirms the search configuration and that no external search dependency remains.
- Decide model placement for Firecrawl LLM-backed formats, extract, deep research and llms.txt. Recommended: the container performs acquisition only; webmoat runs prompt injection defense on returned text then calls its operator-configured host model, keeping keys host-side and running prompt injection defense before model input. Record the alternative and its risks. No OpenCode credentials are copied.
- Record the model provider/key details still waiting on the owner.

Deliverable: prompt injection defense policy matrix, baseline/fixture plan, egress rules, search and model placement decision.

Gate G1.7: owner approves prompt injection defense policies and the spec 06 change plan, egress/local-target rule, search placement and model placement.

### 1.8 Browser-control route and safety envelope

Work:

- Choose one integration route from spec 05. Recommended: extend Firecrawl's `apps/playwright-service-ts` with bounded internal control routes and a session manager built from the same Playwright 1.58.1 and Chromium/Firefox setup; keep `POST /scrape` compatible for Firecrawl's API; one Chromium service on 3000 and one Firefox service on 3001. A separate browser-control worker inside the same stack is the fallback if session isolation needs it; patching Firecrawl's engine path alone does not cover reusable sessions.
- Define the internal control API groups and bounds: sessions, actions/locators/readers, screenshots/PDF, evaluate, waits, network capture/routing/HAR, context emulation, cookies/storage, tracing. Exclude video recording and audio.
- Decide evaluate and CDP policy: structured actions plus owner-approved JavaScript evaluation; no raw CDP across the container boundary; internal Playwright APIs such as Chromium-only PDF/coverage are allowed where approved.
- Define concurrency and quotas: scraper pool separate from session browser contexts, max contexts/sessions per client, per-action timeout, body caps, session idle TTL and crash cleanup.
- Fix browser security: every context uses the egress proxy path and destination policy, no second unmanaged proxy, no route that bypasses webmoat egress, sandbox fail-closed.

Deliverable: route decision, control API contract table, evaluate/CDP policy and concurrency limits.

Gate G1.8: owner approves the integration route, control API surface, evaluate/CDP stance, quotas and sandbox rule.

### 1.9 Frozen plan, spec updates and verification matrix

Work:

- Apply all approved decisions to the specs and docs: specs 00-09 plus the affected README, note, container and e2e docs. Fix the known doc issues while there: spec 07 cross-references, audio/video target entries marked excluded by owner decision, and new write/store entries in spec 09.
- Publish a verification matrix mapping every capability and invariant to its phase test, contract test, smoke runner, workflow or manual runtime proof.
- Run `python tools/check-docs.py` and record the result.

Deliverable: approved plan, updated specs/docs and verification matrix.

Gate G1.9 (Phase 1 exit): owner signs off all decisions; docs check passes; no implementation code has changed; explicit go-ahead for Phase 2. Unresolved decisions block Phase 2.

## Phase 2: Foundation vertical slice (screenshot and PDF end to end)

Purpose: prove the new boundary and artifact path with the smallest real browser capability through Firecrawl's bundled Playwright.

### 2.1 Host schema, stores and capability plumbing

Work: implement the approved shared schema/validators and contract fixtures in Rust and Node; extend intake, queue, spool, runner, gatehouse forward and MCP for capability tasks and `result-v1`; implement host artifact store, validation, caps, trusted manifest and host-side digest; cleanup and TTL.

Gate G2.1: unit and schema contract tests pass on Linux and Windows; malformed, traversal, symlink, wrong-type and oversize results fail closed; no container manifest or digest is trusted.

### 2.2 Bundled Playwright control routes and sandbox fix

Work: add bounded screenshot routes (page and locator, PNG/JPEG options, Chromium and Firefox) and Chromium PDF route inside `apps/playwright-service-ts`; Firefox PDF returns the named unsupported error; entrypoint handles the new task form and writes artifact files then result JSON atomically; pass `chromiumSandbox: true`, remove no-sandbox flags, fail closed when sandbox is unavailable; rebuild through the container workflow and update pins.

Gate G2.2: reproducible container build and smoke pass; both engines produce valid screenshots, Chromium produces PDF, unsupported/limit cases fail with named reasons, sandbox and egress-only checks pass.

### 2.3 Prompt injection defense, artifact policy and MCP delivery

Work: host validation and prompt injection defense policy for PNG/JPEG/PDF; artifact storage and retrieval through MCP; caps, TTL, quotas and cleanup; end-to-end tests from authenticated MCP call through spool, container and back to the client.

Gate G2.3 (Phase 2 exit): end-to-end screenshot and PDF tests pass, artifacts are retrieved within caps, cleanup leaves no spool or store residue, docs and tests are green. No video recording is added.

## Phase 3: Playwright control expansion

Purpose: expose the full approved Playwright control surface through the same bundled service and host pipeline, one capability group per gated substep.

### 3.1 Interaction, locators and page events

Work: click, dblclick, hover, tap, check/uncheck, fill/clear, press/pressSequentially, selectOption, drag, scroll into view, file uploads from spool, keyboard/mouse/touch, locators/readers, frames/workers, dialogs, downloads, tabs/popups and navigation.

Gate G3.1: action schema and tests pass in both engines; uploads/downloads work as bounded artifacts; engine limits return named errors; downloads pass host validation and artifact policy.

### 3.2 JavaScript, waits and network control

Work: evaluate/evaluateHandle, init scripts/bindings, clock control, waits; request/response readers, routing with continue/abort/fulfill/fetch, WebSocket routing, APIRequestContext and HAR record/replay; bounds on input/output sizes and timeouts.

Gate G3.2: tests prove evaluation, waits, routing and HAR; every route still goes through webmoat egress; eval/network text passes prompt injection defense; caps and timeouts hold.

### 3.3 Context emulation, cookies and sessions

Work: viewport/device/touch/locale/timezone/geolocation/permissions/color scheme/offline/JS/headers/auth/certificates; cookies, storageState, persistent contexts and multiple contexts; session store import/export, TTL, idle reaping and crash cleanup.

Gate G3.3: session lifecycle and per-client isolation pass; cookies and storage state never reach model input, records or logs; TTL cleanup and crash recovery verified.

### 3.4 Traces, ARIA snapshots, coverage and artifact hardening

Work: tracing start/stop/chunks as artifacts; ARIA snapshots; Chromium-only coverage and internal CDP helpers; prompt injection defense/artifact rules and fixtures for each new artifact type.

Gate G3.4 (Phase 3 exit): every approved Playwright capability in spec 05 minus video passes with caps, prompt injection defense policy, artifacts and cleanup; Chromium and Firefox limits are accurately reported.

## Phase 4: Firecrawl local stack restore and release

Purpose: restore Firecrawl's local platform on the approved topology and connect every in-scope capability through the gated host pipeline.

### 4.1 Container stack integration

Work: add PostgreSQL 17 with `pg_cron` and NuQ schema, Redis, RabbitMQ, Firecrawl API harness and workers, Playwright services and chosen SearXNG to the image; apply local-only settings and approved pin; implement supervision, service health, readiness, shutdown and resource envelope; rebuild through the workflow and update pins.

Gate G4.1: stack boots healthy within the approved envelope and readiness bound; local-only environment verified; no published ports; workers restart and exit codes propagate; no cloud endpoints used; resource measurements stay inside limits.

### 4.2 Container capability bridge

Work: entrypoint tasks for Firecrawl scrape engines, formats and options; multipart parse and approved upload flow; map, crawl, batch scrape, search, extract and local-LLM formats through the approved model path; async submit/poll/cancel; results and artifacts staged to spool.

Gate G4.2: every in-scope capability reaches local Firecrawl inside the container and returns validated results or artifacts; async status, cancel, timeout and oversize behavior tested; hosted-only gaps return named local gates.

### 4.3 Host prompt injection defense, MCP tools and result pipeline

Work: format adapters and spec 06 rules/fixtures for markdown, HTML, PDF/Office text, search, extract and structured output; capability tools and result envelopes from 1.5; model-mediated LLM features with prompt injection defense before model input; quotas and errors.

Gate G4.3: full end-to-end matrix from MCP passes with prompt injection defense, caps, warnings and refusal behavior; no text without prompt injection defense reaches a model; no key enters the container; docs/specs match behavior.

### 4.4 Hardening, verification and release

Work: full Rust tests both platforms, contract tests, container smoke/contract/e2e extensions, sandbox/egress/resolver proofs, session/artifact/TTL cleanup proofs, resource measurements, docs and installer updates, changelog and release checks.

Gate G4.4 (Phase 4 exit): all workflows and release checks green; no open gap against the approved scope; owner accepts the rebuild release. Audio/video remains excluded unless the owner later changes scope.

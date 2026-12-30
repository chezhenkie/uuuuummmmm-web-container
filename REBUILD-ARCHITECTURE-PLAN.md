# Rebuild architecture plan

Status: plan direction approved by the owner 2026-12-22; Phase 1 (architecture and boundary freeze) in progress. Step 1.1 and Gate G1.1 passed 2026-12-27; step 1.2 and Gate G1.2 passed 2026-12-27; step 1.3 and Gate G1.3 passed 2026-12-27; step 1.4 is next. Phase 1 edits only this plan and, after decisions, specs and docs; no application code changes before its gates pass.

Authority: [AGENTS.md](AGENTS.md), [ARCHITECTURE-FAILURE-REPORT.md](ARCHITECTURE-FAILURE-REPORT.md), [docs/specsheet/00-overview.md](docs/specsheet/00-overview.md) through [09-files-and-writes.md](docs/specsheet/09-files-and-writes.md), and the verified upstream research in [docs/firecrawl-info/README.md](docs/firecrawl-info/README.md). This plan fills the open architecture decisions those documents record; it does not override a spec until the matching gate passes and the spec is updated.

## Direction and scope

Firecrawl is the centre of the product and runs as Firecrawl locally: scrape engines and formats, PDF and Office parsing, map, crawl, batch scrape, local search, local-LLM formats and queue workers, with no cloud API or hosted service. Playwright stays bundled with Firecrawl as its browser driver and service component; direct browser control is exposed through Firecrawl's bundled Playwright, not as a separate Playwright product.

Owner decision 2026-12-22: audio and video are out of the restore plan. Firecrawl audio/video formats and Playwright video recording are excluded. All other target capabilities stay in unless the owner approves a change.

Hosted-only pieces are not restore targets and stay named as local gates: Fire-engine engines, cloud browser/interact, hosted OCR, hosted search/highlights, index cache and lockdown, change tracking, hosted agents, PII redaction, deterministic JSON code sandbox, product/menu formats, and cloud extraction. WebKit stays uninstalled.

Owner decision 2026-12-30: SearXNG is in scope inside the container as the local search backend with no hosted search or Fire-engine dependency. Web search goes through Firecrawl `/v2/search` to SearXNG. Image and news search use SearXNG categories `images` and `news` as the primary path, with direct browser control through Firecrawl's bundled Playwright as the fallback and escalation path when results are empty or a task needs interaction. Firecrawl's own image/news `sources` path and `developer` category need hosted services and stay named local gates.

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
| Search | Local SearXNG endpoint running inside the container (G1.1); web search through Firecrawl `/v2/search` to SearXNG; image and news search through SearXNG categories `images` and `news` as the primary path with bundled Playwright direct browser control as the fallback and escalation path (owner decision 2026-12-30); DuckDuckGo HTML fallback stays Firecrawl's backup and is fragile and anti-bot; github, research and pdf categories via `site:`; include and exclude domains, language, country, timeout, limit and result scraping |
| Extract | Excluded by owner scope change 2026-12-27: upstream removed `/v1/extract`, `/v2/extract` and the extract worker at `v2.11.865`; the rebuild pins latest `v2.11.987` and drops extract (no vendoring) |
| Local-LLM formats | Scrape formats `json` (schema or prompt), `summary`, `question` and `query` freeform through a local OpenAI-compatible or Ollama endpoint; model path per 1.7 |
| Local workflows | `POST /v2/crawl/params-preview` (local-LLM), `POST /v2/scrape/:jobId`, crawl WebSocket, ongoing and active, concurrency check, queue status, `useMock` fixtures |
| Webhooks | Excluded by owner scope change 2026-12-27: dropped. Job completion reaches the host through the spool and MCP `result`; no container-to-host notification path is opened; `ALLOW_LOCAL_WEBHOOKS` stays off |
| Monitors | Excluded as a named local gate (G1.1; confirmed by owner 2026-12-27): upstream scheduler is default-disabled behind DB auth and monitoring flags and needs main schema plus external email, Slack and Gemini; no monitor, no email, no Slack; cron or scheduling work is handled outside the container; no monitor work in the rebuild phases |
| Deep research, llms.txt | Excluded by owner scope change 2026-12-27: upstream removed `/v1/deep-research` and `/v1/llmstxt` at `v2.11.865`; the rebuild pins latest `v2.11.987` and drops both |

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
| Prompt injection defense | Keep the deterministic prompt injection defense; add per-format adapters and declared artifact policies for markdown, cleaned and raw HTML, links, images and attributes, PDF and Office text, JSON and search results, ARIA and evaluate text, network data and HAR, screenshots, PDFs, downloads, traces and session state; binary artifacts never enter model input; new rules and fixtures before code (1.7) |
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
- Optional services: FoundationDB (`NUQ_BACKEND=fdb`) and OCR (local PDF parsing is text-only). llms.txt and its Supabase cache are out of scope (owner 2026-12-27).
- Monitors (`/v2/monitor*`): excluded as a named local gate (G1.1, owner 2026-12-27). Stock scheduler is default-disabled behind DB auth, tables live in the main application schema, and Resend email, Slack OAuth and Gemini `judgeChange` are not local.
- Upload-reference parse flow (`POST /v2/parse/upload-url`, `PUT /v2/parse/upload/:uploadId`, `PARSE_UPLOAD_REF_SECRET`): excluded as a named local gate (G1.1, owner 2026-12-27). Parse uses multipart `/v2/parse` through the approved host upload path only.
- Webhook HMAC signing (`SELF_HOSTED_WEBHOOK_HMAC_SECRET`, `X-Firecrawl-Signature`): excluded (G1.1, owner 2026-12-27). Webhooks are excluded entirely by owner scope change 2026-12-27; `ALLOW_LOCAL_WEBHOOKS` stays off.

#### 1.1 record: owner dispositions (Gate G1.1)

Matrix and exclusions confirmed as written by the owner 2026-12-23. Remaining dispositions given 2026-12-27; Gate G1.1 passed 2026-12-27.

1. Deep research (`/v1/deep-research`): keep in scope (owner, 2026-12-23). Needs the BullMQ worker, search and model paths.
2. llms.txt (`/v1/llmstxt`): keep in scope (owner, 2026-12-23). The Supabase cache stays excluded; local scrape and the host model path only.
3. Webhooks: keep in scope, unsigned delivery (owner, 2026-12-27, choice 3B); dropped by owner 2026-12-27 (webhooks excluded entirely, see owner scope change below).
   `ALLOW_LOCAL_WEBHOOKS` stays off and never becomes a global bypass.
   Payloads carry event metadata only (job id, status, URL, counts) and never page content or artifacts, so nothing bypasses webmoat validation and prompt injection defense; the receiver uses authenticated MCP `result` and `artifact` for the data.
4. Monitors (`/v2/monitor*`): exclude as a named local gate (owner, 2026-12-27, choice 1A; confirmed 2026-12-27: no monitor, no email, no Slack; cron or scheduling work is handled outside the container).
   Upstream starts the scheduler only when `USE_DB_AUTHENTICATION && !DISABLE_MONITORING`; tables live in the main application schema, not `nuq.sql`; Resend email, Slack OAuth and Gemini `judgeChange` are not local. No monitor work in the rebuild phases.
5. Upload-reference parse flow (`POST /v2/parse/upload-url`, `PUT /v2/parse/upload/:uploadId`): exclude as a named local gate (owner, 2026-12-27, choice 2A).
   The parse capability stays in scope through the approved host upload path (gatehouse MCP upload, webmoat staging store, spool) and multipart `/v2/parse` inside the container. `PARSE_UPLOAD_REF_SECRET` and the two-step upload-url route do not enter the container.
6. Optional SearXNG packaging: inside the container (owner, 2026-12-23). 1.2 topology and 1.3 envelope account for its size and memory; no host local-target rule is opened for search.

Owner scope change 2026-12-27 (1.2 pin decision): the rebuild pins the newest Firecrawl tag `v2.11.987`. Upstream removed `/v2/extract`, `/v1/extract`, `/v1/deep-research`, `/v1/llmstxt`, the extract worker and the `/v1` routes at `v2.11.865`. The owner also dropped webhooks: job completion already reaches the host through the spool and MCP `result`, so no container-to-host notification path is opened. The owner dropped extract, deep research, llms.txt and webhooks from scope; no vendoring of removed upstream code. Dispositions 1, 2 and 3 above are superseded.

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
Status: passed 2026-12-27. Owner approved the topology, process list, supervisor, pin `v2.11.987`, local-only flags, read-only root with tmpfs and the crash policy.

#### 1.2 record: container topology, supervision, pin and update procedure (Gate G1.2, 2026-12-27)

Owner decisions 2026-12-27:

1. One disposable stateless container holds the full local stack: Firecrawl API and workers, PostgreSQL 17 with `pg_cron` and the NuQ schema, Redis, RabbitMQ, the Playwright Chromium and Firefox services and SearXNG.
2. s6-overlay 3.2.1.0 stays the supervisor (`container/build.lock`, `container/s6/`).
3. Move the Firecrawl pin to a newer tag and adopt a standard container update procedure for every bump.
4. Local-only flags confirmed.
5. Read-only root filesystem with tmpfs for runtime data and the existing spool bind mounts confirmed.

**What it is, in plain words.** A disposable box is started for each batch of work and deleted when the batch ends. Inside it sits everything a local Firecrawl needs, so nothing depends on a cloud service:

- Firecrawl API and its workers: the scraper itself. It fetches pages, crawls sites, maps links, runs local web search, reads PDF and Office documents, and runs the slower jobs (crawls, batches) in the background.
- PostgreSQL: the job database where crawl and batch tasks wait their turn and keep their status.
- Redis: short-lived state such as crawl progress, rate limits and queued jobs.
- RabbitMQ: the message broker for Firecrawl job notifications.
- Playwright Chromium and Playwright Firefox: the two browser services. Firecrawl's scraper uses them when a page needs a real browser, and they are also where direct browser control (screenshots, clicks, sessions) lives.
- SearXNG: a local search engine, so web search needs no external search API.
- The entrypoint: a small dispatcher. It reads the request files the host drops into the spool folder, asks the right service to do the work, and writes results and files back to the spool.

Only the entrypoint talks to the host, and only through spool files. Every service listens on localhost inside the box; nothing is exposed on a host port. Outbound traffic goes through the host's webmoat egress proxy. All data lives in memory and vanishes when the box is deleted; no volumes.

**The Firecrawl processes in plain words.** At `v2.11.987` Firecrawl runs as several Node processes from one code base, each started as `node dist/src/main.js <role>`: `api` answers HTTP requests on port 3002; `queue-worker` runs the BullMQ worker process; five `nuq-worker` processes run crawl, batch and search jobs from the Postgres queue; `nuq-prefetch-worker` prepares queued URLs ahead; `nuq-reconciler-worker` recovers jobs left behind by a crash; `harness` is Firecrawl's own launcher that would start them all, which s6 replaces here (kept as fallback). There is no extract worker or index worker at this pin.

**Topology.** One container, no published ports, no persistent volumes, internal services on `127.0.0.1` only. The existing definition stays: `--network webmoat-net`, `--add-host host.docker.internal:host-gateway`, `--dns 127.0.0.1`, `--read-only`, `--cap-drop ALL` plus `SETUID`, `SETGID`, `KILL`, `--security-opt no-new-privileges`, spool binds, tmpfs `/run` and `/tmp`, proxy env, memory/cpu/pids limits, digest-pinned image, no `-p` (`src/crates/webstack-definition/src/lib.rs:107-164`).

```
Host (webmoat, loopback)                        Docker network webmoat-net, no published ports
  gatehouse MCP -> webmoat                      +-------------------------------------------------------+
  queue, spool owner, egress, screen, model     | webmoat-container: --read-only, --cap-drop ALL        |
  spool/in (ro)   spool/out (rw) -------------->|   + SETUID SETGID KILL, no-new-privileges, uid 10001  |
  egress listener (host.docker.internal:8899) <-| HTTP(S)_PROXY=advertise for Node processes;          |
        per-batch credential in /run/proxy.env  | Playwright browsers use PROXY_SERVER from that file   |
                                                | s6-overlay 3.2.1.0 (PID 1) -> s6-svscan (root)        |
                                                |   oneshot gates -> longrun services on 127.0.0.1     |
                                                |   PostgreSQL 17 :5432   Redis :6379                   |
                                                |   RabbitMQ :5672   SearXNG :8888                      |
                                                |   Playwright Chromium :3000   Playwright Firefox :3001 |
                                                |   Firecrawl API :3002 + worker ports :3004-3012       |
                                                |   entrypoint: spool loop, heartbeat 2 s               |
                                                |   tmpfs: /run, /tmp, runtime data areas (1.3)         |
                                                +-------------------------------------------------------+
```

- Loopback internal calls use literal `127.0.0.1` and bypass the proxy through `NO_PROXY=localhost,127.0.0.1` (`lib.rs:146-147`). Outbound HTTP from Firecrawl and its workers uses the proxy env; Playwright browsers read `PROXY_SERVER`, `PROXY_USERNAME=batch` and `PROXY_PASSWORD=<batch tag>` from `/run/proxy.env`, written by `init-proxy` from `in/batch.json` (`container/init-proxy.mjs:10-55`). SearXNG outbound requests must use the same egress proxy (configured in 1.7). Hostnames are resolved by the webmoat egress listener, never inside the container.
- Stateless: no volumes, all runtime data in tmpfs, container removal discards everything. `NUQ_BACKEND` stays unset (PostgreSQL NuQ default).

**Processes, ports and readiness.**

| s6 service | Kind | Role | Listen / port | Readiness |
|---|---|---|---|---|
| `init-proxy` (extended to `prepare`) | oneshot | create tmpfs dirs and ownership; read `in/batch.json` within 15 s; write `/run/proxy.env` 0600 | - | exit 0; failure halts with exit 3 (`container/init-proxy-run:23-32`) |
| `postgres-init`, `nuq-schema` | oneshots | `initdb` into `/run/postgresql/data`; apply `nuq.sql` (`pgcrypto`, `pg_cron`, NuQ schema) | - | exit 0; failure exits 3 |
| `postgres` | longrun | PostgreSQL 17, `pg_cron`, NuQ job queue | 127.0.0.1:5432 | `pg_isready` |
| `redis` | longrun | crawl state, rate limits and BullMQ job state | 127.0.0.1:6379 | `redis-cli ping` |
| `rabbitmq` | longrun | NuQ job notifications; management plugin off | 127.0.0.1:5672 (epmd 4369, dist 25672 loopback to verify) | `rabbitmq-diagnostics -q check_running` |
| `searxng` | longrun | local search | 127.0.0.1:8888 | HTTP readiness |
| `playwright-chromium` | longrun | Firecrawl `/scrape` engine plus direct Playwright control routes (1.8) | 127.0.0.1:3000 | `GET /health` |
| `playwright-firefox` | longrun | Firefox engine plus control routes | 127.0.0.1:3001 | `GET /health` |
| `firecrawl-api` | longrun | Firecrawl API, `HOST=127.0.0.1`, `PORT=3002` | 127.0.0.1:3002 | `/health/liveness`, `/health/readiness` exist at `v2.11.987` (placeholder checks) |
| `firecrawl-queue-worker` | longrun | BullMQ worker process (`queue-worker` role) | 127.0.0.1:3005 | port or health to verify |
| `nuq-worker` x5 | longrun | NuQ async jobs: crawl, batch scrape, search result scraping | 127.0.0.1:3006-3010 | port or health to verify |
| `nuq-prefetch-worker` | longrun | NuQ prefetch | 127.0.0.1:3011 | port or health to verify |
| `nuq-reconciler-worker` | longrun | stale job reconciliation | 127.0.0.1:3012 | port or health to verify |
| `entrypoint` | longrun | spool reader; calls Firecrawl API and Playwright control on loopback; writes results and artifacts atomically; heartbeat every 2 s; exit 0 on `in/end`, 3 on startup failure | none | starts after `firecrawl-ready`; exit code through `finish` hook |
| Docker `HEALTHCHECK` | probe | heartbeat freshness, spool readable, all service checks | none | webmoat probes `.State.Health.Status == healthy` (`lib.rs:159`) |

Common: s6 init and supervisor run as root; every service process runs as `webmoat` uid/gid 10001 through `s6-setuidgid` (`container/Containerfile:135-140`). One shared uid is the starting proposal; per-service uids is an open item for 1.3/4.1. `NUQ_WORKER_COUNT=5` baseline (upstream default) is the one worker-count lever that does not remove a capability.

**Mounts, user, capabilities.**

| Item | Value |
|---|---|
| `/spool/in` | bind mount, read-only |
| `/spool/out` | bind mount, read-write; `.part` then rename |
| `/` | read-only (`--read-only`) |
| `/run`, `/tmp` | tmpfs `exec` today; per-area tmpfs sizes (PostgreSQL data/WAL, Redis, RabbitMQ, SearXNG, browser profiles, `/dev/shm`) set in 1.3 |
| volumes | none |
| user | root only for s6 init and supervisor; services `webmoat` 10001:10001 |
| capabilities | `--cap-drop ALL --cap-add SETUID --cap-add SETGID --cap-add KILL`, `--security-opt no-new-privileges` |
| network | `--network webmoat-net`, `--add-host host.docker.internal:host-gateway`, `--dns 127.0.0.1`, no published ports |

**Local-only environment.** Set explicitly: `USE_DB_AUTHENTICATION=false` (no longer in the config schema at `v2.11.987`; `SELF_HOST.md` still sets it false), `ENV=local`, `POSTGRES_HOST=localhost`, `POSTGRES_PORT=5432`, `POSTGRES_USER=postgres`, local-only `POSTGRES_PASSWORD` (never tracked), `POSTGRES_DB=postgres`, `NUQ_DATABASE_URL` and `NUQ_DATABASE_URL_LISTEN` (`postgresql://postgres:<local password>@127.0.0.1:5432/postgres`), `NUQ_RABBITMQ_URL` (`amqp://guest:guest@127.0.0.1:5672`), `REDIS_URL` and `REDIS_RATE_LIMIT_URL` (`redis://127.0.0.1:6379`), `PLAYWRIGHT_MICROSERVICE_URL=http://127.0.0.1:3000/scrape`, `SEARXNG_ENDPOINT=http://127.0.0.1:8888`, `SEARXNG_ENGINES` and `SEARXNG_CATEGORIES` unset for Firecrawl web search (Firecrawl sends any set values globally as `engines` and `categories` on every search and its SearXNG provider ignores result type; any approved values are decided in 1.7, while image and news queries use the category route in 4.2), `HOST=127.0.0.1`, `PORT=3002`, `WORKER_PORT=3005`, `NUQ_WORKER_COUNT=5`, concurrency defaults (`NUM_WORKERS_PER_QUEUE=8`, `CRAWL_CONCURRENT_REQUESTS=10`, `MAX_CONCURRENT_JOBS=5`, `BROWSER_POOL_SIZE=5`), proxy env (`HTTP_PROXY`, `HTTPS_PROXY`, `http_proxy`, `https_proxy` = `egress.advertise`; `NO_PROXY`, `no_proxy` = `localhost,127.0.0.1`), per-batch `/run/proxy.env`, `HOME=/tmp`, `NODE_ENV=production`, `PLAYWRIGHT_BROWSERS_PATH=/opt/playwright`, `CHROMIUM_PATH`. `NUQ_BACKEND` unset.

Absent: `FIRE_ENGINE_BETA_URL`; model keys and endpoints (`OPENAI_API_KEY`, `OPENAI_BASE_URL`, `OLLAMA_BASE_URL`, `MODEL_NAME`, `MODEL_EMBEDDING_NAME`; model placement is settled in 1.7); hosted or excluded endpoints (`FIRE_PRIVACY_URL`, `CODE_SANDBOX_URL`, `RESEARCH_PROXY_URL`, `EXTRACT_V3_BETA_URL`, `BROWSER_SERVICE_URL`, `BROWSER_SERVICE_API_KEY`, `HIGHLIGHT_MODEL_URL`, `INDEX_DATABASE_URL`, `GCS_*`, `SUPABASE_*`); billing, Slack and Resend email variables; `SELF_HOSTED_WEBHOOK_HMAC_SECRET`, `PARSE_UPLOAD_REF_SECRET`, `BULL_AUTH_KEY`, `TEST_API_KEY`. `ALLOW_LOCAL_WEBHOOKS` is absent for Firecrawl API and workers (webhooks excluded 2026-12-27); the Playwright run scripts currently set it for their own internal address guard and it stays scoped to them only (`container/s6/playwright-*/run`). No telemetry configuration, no external database or object storage, no persistent volumes.

**Supervision.** s6-overlay 3.2.1.0 with one s6 longrun per Firecrawl process class directly under s6 (`node dist/src/main.js api`, `... queue-worker`, five `... nuq-worker`, `... nuq-prefetch-worker`, `... nuq-reconciler-worker` at `v2.11.987`; per-child args and env to copy from `harness.ts` in 4.1), not the Firecrawl harness that spawns children, so s6 is the single supervisor with per-process readiness, restart and stop order. The harness (`node dist/src/harness.js --start-docker` with `NUQ_DATABASE_URL`, `NUQ_DATABASE_URL_LISTEN`, `NUQ_RABBITMQ_URL`, `REDIS_URL`, `PLAYWRIGHT_MICROSERVICE_URL` preset and `POSTGRES_HOST=localhost`; `docs/firecrawl-info/01-firecrawl-local-stack.md` lines 30, 34) is the documented fallback if 4.1 finds a child needs harness-only setup.

Startup order: webmoat writes `in/batch.json` and task files, then `docker run`; s6 `prepare` writes `/run/proxy.env`; `postgres-init` -> `postgres` -> `postgres-ready` -> `nuq-schema`; `redis`, `rabbitmq`, `searxng`, `playwright-chromium`, `playwright-firefox` start in parallel with readiness gates; the Firecrawl tier starts after `nuq-schema`, `redis-ready`, `rabbitmq-ready`; `firecrawl-ready` polls the API health route and worker ports; `entrypoint` starts; Docker health becomes `healthy`; tasks run; `in/end` makes the entrypoint exit 0; the `finish` hook writes the exit code and halts. Any gate timeout or oneshot failure writes exit 3 and halts.

Graceful stop order: entrypoint, Firecrawl workers, Firecrawl API, Playwright Chromium and Firefox, SearXNG, RabbitMQ, Redis, PostgreSQL, then `finish` halts (s6 reverse ordering; verify in 4.1). webmoat `stop` is `docker rm --force` and lifetime expiry is force, so those have no graceful path; in-memory state is lost and task state stays truthful per 1.6.

Crash policy: startup failures exit 3. After healthy, s6 restarts application-tier processes (Firecrawl workers and API, Playwright, SearXNG) in place. A PostgreSQL, Redis or RabbitMQ crash loses batch state; confirmed by owner 2026-12-27: their `finish` hook writes exit code 3 and halts the container so webmoat fails the batch instead of returning misleading partial results. The `entrypoint` exit code propagates through the existing `finish` hook; signals convert to `128 + signal`.

**Alternatives compared.**

- Fewer workers or processes: `NUQ_WORKER_COUNT` is the only safe count lever (crawl, batch and search scraping stay reachable); dropping NuQ workers loses crawl and batch, dropping SearXNG returns to the fragile DuckDuckGo fallback, dropping PostgreSQL or Redis removes the default queue and state. `queue-worker` and RabbitMQ stay in the upstream role set at `v2.11.987`. Baseline keeps 5 NuQ workers.
- Multi-container or nested runtime: sidecar containers per batch break the one-container invariant and add host orchestration, naming, probes and teardown; Docker-in-Docker or Podman needs privileged mode or capabilities, and a mounted socket is a host credential inside the container. Rejected; separate s6 longruns already provide per-process supervision.
- Harness versus direct s6: same process list and ports; direct s6 has per-process readiness, restart and stop order and no docker or podman management path; harness fidelity is the fallback.

**Firecrawl pin.** Owner direction 2026-12-27: move to a newer tag. Verified 2026-12-27:

- Current pin: `v2.11.162`, commit `7666c1f9ae8720a6bba271e0f60b6a217f8a5210`, 2026-07-30.
- Latest tag: `v2.11.987`, annotated tag `12f3936618a0b33c84448c6ea1fca3c77fb7e187`, commit `16d94e5b2d984ff905b1bc32662c96d380799db0`, 2026-12-22, source tarball SHA256 `82eb22eb730909e0946af9d3362022b61c236bdb85bc555e371c5a55ce5a57d2`. It has the Playwright DNS-rebinding fix (commit `5e74ff37b41ac650d6bccff170a9be0a6decb946`, present from `v2.11.586`; `apps/playwright-service-ts/helpers/ssrf.ts` resolves once and pins the checked address), but it no longer has `/v2/extract`, the extract worker, `/v1/extract`, `/v1/llmstxt`, `/v1/deep-research`, `/v2/monitor`, `/v2/browser`, `/v2/interact` or `/v2/agent`. Those were removed in one commit at `v2.11.865` (`edd2574beed4b92a12cd83198de6f9ac6f0030ae`, `refactor(api): complete modular service architecture, env cleanup, and deployment switch removal [downstream-sync] (#6058)`), which also removed `USE_DB_AUTHENTICATION` from the config schema (auth bypass is fixed open). The kept OSS surface is the commodity scraping core (scrape, crawl, map, search, batch, parse); the removed surfaces are the LLM and paid-tier features, and `[downstream-sync]` marks the open-source tree as synced from the cloud repository. That reading is inference from the diff and commit message, not a published statement.
- Newest tag retaining the G1.1 in-scope capabilities: `v2.11.864`, annotated tag `29e4487e596e3d6db485bb8baec915191309f998`, commit `0519b26a2b73c13048c0d29bce12c0306f7601ec`, 2026-11-25. It has `/v2/extract`, `/v1/extract`, `/v1/llmstxt`, `/v1/deep-research`, `extract-worker.ts`, `queue-worker.ts`, the `helpers/ssrf.ts` DNS-rebinding fix, `USE_DB_AUTHENTICATION`, `ALLOW_LOCAL_WEBHOOKS`, `SEARXNG_ENDPOINT`, `/v2/monitor`, `/v2/browser`, `/v2/interact` and `/v2/agent` routes, and Playwright `^1.65.0`. It lacks the 123 tags after it (modular service architecture, env cleanup, later fixes). Monitor endpoints exist there; the owner confirmed 2026-12-27 that monitors stay excluded: no monitor, no email, no Slack, and any cron or scheduling work is handled outside the container.

Choice and owner decision 2026-12-27: pin latest `v2.11.987` (option B) and drop extract, deep research and llms.txt from scope; no vendoring of removed upstream code. The tag keeps the Playwright DNS-rebinding fix and the scraping core (scrape, parse, map, crawl, batch, search). `v2.11.864` is recorded as the last tag that still carried the dropped features.

**Pin bump touch list (first application in Phase 2/4.1).** `container/build.lock`: `ENGINE_VERSION` `v2.11.162` -> `v2.11.987`, `ENGINE_SHA256` -> `82eb22eb730909e0946af9d3362022b61c236bdb85bc555e371c5a55ce5a57d2`, `PLAYWRIGHT_VERSION` `1.58.1` -> `1.66.0`, `FIREFOX_SHA256` recomputed for the Playwright 1.66 Firefox build, `UNGOOGLED_VERSION`/`UNGOOGLED_SHA256` matched to the Chromium build Playwright 1.66 expects (`160.0.8195.19`; latest ungoogled release checked 2026-12-27 is `159.0.8154.112-1`, so verify the pair), and new build pins for the Firecrawl API stage (at `v2.11.987`: `node:22.23.5-slim` pinned by digest, `golang:1.27`, rustup `1.29.3` with Rust `1.99.0` native workspace, `pnpm 11.4.0`). `container/patches/playwright-service.patch` needs a rebase: upstream `v2.11.987` `api.ts` still calls `app.listen(port)` without a loopback host, still passes `--no-sandbox`, has no `SIGTERM` handler, adds a local `proxy-chain` SSRF proxy, and the response uses `url` (no `finalUrl`; the entrypoint reads `body.finalUrl`). `container/Containerfile` post-patch checks and `container/entrypoint/entrypoint.mjs` follow; Firefox remains our own add-on (upstream still installs Chromium only). Re-verification: strict patch dry run against the tarball, two clean GHA container builds yielding one digest, digest re-pin in `webstack-definition` and the smoke scripts, `container-smoke`, `container-contract`, P15/P16, browser launch with Playwright 1.66 and the matched browsers, egress through webmoat with the new SSRF pre-check under `--dns 127.0.0.1` (no resolver inside the container; verify how the Playwright run scripts' scoped `ALLOW_LOCAL_WEBHOOKS=TRUE` interacts with it and state which layer gates), `python tools/check-docs.py`.

**Standard container update procedure.**

1. Propose: resolve upstream tags (`git ls-remote --tags`, GitHub API), compare with the current pin (commit list, diff), read Compose, Dockerfiles, package and lock files, the Playwright service, `nuq.sql` and self-host docs; record evidence URLs, date, security fixes and capability changes.
2. Scope gate: if a candidate removes or changes a capability required by the specs or plan, stop and ask the owner; no silent capability loss.
3. Update pins and patches: `container/build.lock` only with verified tags and SHA256 values; rebase `container/patches/playwright-service.patch` and `Containerfile` checks; update entrypoint and smoke expectations; update specs and docs references and remove stale version claims.
4. Prove in GitHub Actions: `.github/workflows/container.yml` `workflow_dispatch` only, never a local Docker build; a strict patch dry run and all smoke, contract, P15 and P16 checks go green; two clean builds yield one digest; recompute browser tree hashes from the failed pin check output.
5. Re-pin the digest: `src/crates/webstack-definition/src/lib.rs`, e2e smoke script defaults, `container/README.md`, spec 04; record the GHA run ID and image size.
6. Security fixes: same steps, prioritized; cite the advisory or fix commit, verify the fix is present and effective under the container's no-resolver and webmoat-egress design, and state which layer gates.
7. Routine bumps: run this review when a relevant fix lands or on a periodic check; no automatic pin changes; rollback is reverting the pin, patch and digest commit to the last proven digest.

Deferred to later gates: 1.3 resource envelope numbers (proposal: 10240 MiB, 4 CPUs, pids 2048, readiness 180000 ms, per-area tmpfs sizes, PostgreSQL WAL override of upstream 16 GB/4 GB, Redis maxmemory, Chromium sandbox and seccomp, single versus per-service uid); 1.7 SearXNG config and egress destination policy, model placement; 1.8 control routes; 4.1 verification: exact bind hosts for Firecrawl worker ports, per-child command lines and env at the chosen pin, `ALLOW_LOCAL_WEBHOOKS` scoping, read-only write audit, telemetry audit of the chosen pin, packaging pins for PostgreSQL 17 with `pg_cron`, Redis, RabbitMQ and SearXNG and their reproducible build.

### 1.3 Resource envelope, readiness and sandbox baseline

Work:

- Set one resource envelope for the full stack: `container.memoryMiB`, CPU count, pids limit, tmpfs budgets for PostgreSQL data/WAL, Redis, RabbitMQ, Firecrawl caches, browser profiles and `/tmp`, and log caps. Reconcile upstream PostgreSQL tuning (`max_wal_size` 16 GB, `min_wal_size` 4 GB) with the tmpfs budget or record an approved override.
- Propose starting values for owner approval and calibration: memory template 10240 MiB inside the existing 512-16384 range (owner changed from the earlier 12288 proposal), 4 CPUs, pids limit 2048, readiness bound 180000 ms with per-service health checks, and explicit tmpfs sizes. These numbers are proposals; Phase 2 and Phase 4 must measure them and return to the owner before changing them.
- Define the readiness probe: supervisor heartbeat freshness, spool readability, PostgreSQL, Redis and RabbitMQ readiness, Firecrawl API health, and both Playwright service health endpoints. Keep the 2 s heartbeat and fatal startup exit code 3.
- Fix the sandbox rule: Chromium launches with `chromiumSandbox: true`; explicit `--no-sandbox` and `--disable-setuid-sandbox` flags are removed; namespace/seccomp capability is verified; a sandbox launch failure fails closed, never falls back to unsandboxed Chromium; Firefox keeps its sandbox.

Deliverable: numeric envelope table, readiness probe definition and sandbox rule, with required config, definition and spec deltas.

Gate G1.3: owner approves the envelope, readiness bound and fail-closed sandbox rule. Any resource change later needs owner approval.
Status: passed 2026-12-27. Owner approved the envelope as amended (10240 MiB template, 5 MiB log cap, scaled service limits), the readiness rule and the fail-closed sandbox rule. All numbers are starting values to measure and calibrate in Phase 2 and Phase 4; any later change returns to the owner.

#### 1.3 record: resource envelope, readiness and sandbox baseline (Gate G1.3, 2026-12-27)

**In plain words.** The container gets one fixed budget so it cannot starve the host or itself. It may use 10 GiB of memory in total (the operator's `container.memoryMiB` template goes from 4096 to 10240), 4 CPUs, and room for 2048 processes and threads. Part of the 10 GiB is in-memory scratch space with hard caps: 2.4 GiB across the runtime folders (database, cache, broker, browser profiles, temp files, shared memory); roughly 7.1 GiB stays for the programs themselves. Everything inside counts against the same 10 GiB, so the scratch caps are kept far below the limit. The database's upstream defaults assume a 16 GB disk WAL, which is impossible in memory, so the container writes a small override (256 MB WAL, 64 MB minimum, 384 MB shared buffers, 150 connections, 8 MB work memory). Redis is capped at 384 MB and told never to evict silently; RabbitMQ gets a 384 MB memory watermark and a 16 MB disk floor; each Node process gets a heap ceiling. Logs stay in Docker's log files on the host disk, capped at 5 MB per container, so they never fill memory.

A container is healthy only when everything is actually up: the entrypoint heartbeat is fresh (2 s beat, stale after 15 s), the spool folder is readable, a `ready` marker proves every startup gate passed, and PostgreSQL, Redis, RabbitMQ, SearXNG, the Firecrawl API and its worker ports, and both Playwright services answer. Docker asks every 5 s with a 10 s timeout and a 180 s start period; webmoat waits up to 180 s for `healthy` before failing the batch. After healthy, if Docker reports the container unhealthy, the batch ends and is retried once on a fresh container instead of waiting for the task deadline. A PostgreSQL, Redis or RabbitMQ crash still ends the container with exit code 3 as agreed at G1.2.

Chromium runs with its own sandbox turned on; the flags that disabled it are removed. For that sandbox to work, Docker must stop blocking user namespaces, so the host passes a pinned seccomp profile that allows only that. If the sandbox cannot start (for example the host forbids user namespaces), the browser service fails with a named error and the container stops with exit code 3; it never falls back to an unsandboxed browser. Firefox keeps its built-in sandbox. No privileged mode, no extra capabilities, no host IPC.

**Envelope (proposal).**

| Setting | Current | Proposal | Note |
|---|---|---|---|
| `container.memoryMiB` template | 4096 | 10240 | inside the existing 512-16384 range; operator value becomes `--memory 10240m` |
| `--cpus` | 2 | 4 | shared quota for all services |
| `--pids-limit` | 512 | 2048 | threads are counted |
| `policy.readyTimeoutMs` | 15000 | 180000 | 180000 + batch.maxMs 600000 + 60000 = 840000 <= maxLifetimeMs 900000 |
| `stopGraceMs`, `restartLimit`, `maxLifetimeMs` | 10000, 0, 900000 | unchanged | |
| `--ulimit nofile` | none | 65535:65535 | upstream common-service value |
| `--shm-size` | Docker default 64m | 256m | browser shared memory and PostgreSQL DSM |
| logs | unbounded json-file | `--log-driver json-file --log-opt max-size=5m --log-opt max-file=1` | at most 5 MiB on the host disk, outside memory |
| `--init` | none | none | s6 `/init` is already PID 1 |
| `HEALTHCHECK` | 5s / 2s / 10s / 3 | 5s / 10s / 180s / 3 | interval / timeout / start-period / retries; start-period equals the readiness bound |

**Tmpfs budget (proposal).** All tmpfs pages count against `--memory`, so the caps stay far below 10240 MiB.

| Mount | Size (MiB) | Flags | Holds |
|---|---:|---|---|
| `/run` | 64 | rw,exec,nosuid,nodev,size=64m | s6 state, `/run/proxy.env`, heartbeat |
| `/run/postgresql` | 1024 | rw,noexec,nosuid,nodev,size=1024m | PGDATA, WAL, socket, temp files (nested under `/run`; verify mount order in 4.1) |
| `/run/redis` | 32 | rw,noexec,nosuid,nodev,size=32m | Redis working dir and pid; data lives in RAM |
| `/run/rabbitmq` | 64 | rw,noexec,nosuid,nodev,size=64m | Mnesia, Erlang cookie, pid |
| `/tmp` | 1024 | rw,exec,nosuid,nodev,size=1024m | browser profiles, downloads, traces, parse multipart temp, HOME |
| `/var/cache/searxng` | 32 | rw,noexec,nosuid,nodev,size=32m | SearXNG cache |
| `/dev/shm` (`--shm-size 256m`) | 256 | Docker-managed tmpfs | browser shared memory, PostgreSQL DSM |
| **Total** | **2496** | | 24% of 10240; 7744 MiB remains for anonymous memory |

The `prepare` oneshot creates the service-writable tmpfs roots and sets mode 1777 (root cannot chown under `--cap-drop ALL`). Estimated non-tmpfs ceilings: PostgreSQL 640, Redis 448, RabbitMQ 640, SearXNG 192, Chromium service 896, Firefox service 896, Firecrawl Node 3560 = 7272 MiB; plus tmpfs 2496 = 9768 of 10240, about 472 MiB for kernel tables. These are estimates, not measurements; cgroup OOM fails the batch.

**Service limits (proposal).**

PostgreSQL override, written by `postgres-init` after upstream `nuq.sql` (tracked `container/postgres/override.sql` with `ALTER SYSTEM`, never editing upstream `nuq.sql`):

| Parameter | Upstream | Proposal |
|---|---|---|
| `shared_buffers` | 128MB (default) | 384MB |
| `max_connections` | 100 (default) | 150 |
| `max_wal_size` | 16GB | 256MB |
| `min_wal_size` | 4GB | 64MB |
| `wal_buffers` | 64MB | 16MB |
| `maintenance_work_mem` | 256MB | 128MB |
| `work_mem` | 4MB (default) | 8MB |
| `checkpoint_timeout` | 15min | 5min |
| `temp_file_limit` | unlimited | 256MB |
| logging | default | stderr only (Docker log caps) |
| `shared_preload_libraries`, `cron.database_name` | `pg_cron`, `postgres` | keep |

- Redis (`/etc/redis/redis.conf` baked read-only): bind 127.0.0.1, port 6379, `save ""`, `appendonly no`, dir `/run/redis`, `maxmemory 384mb`, `maxmemory-policy noeviction`, log to stdout.
- RabbitMQ (`/etc/rabbitmq/rabbitmq.conf` baked): `listeners.tcp.default = 127.0.0.1:5672`, `vm_memory_high_watermark.absolute = 384MiB`, `disk_free_limit.absolute = 16MiB`, console logging only, management plugin off, Mnesia and cookie under `/run/rabbitmq`.
- SearXNG (`/etc/searxng/settings.yml` baked): port 8888, bind 127.0.0.1, limiter false, valkey off, `search.formats: [html, json]` (Firecrawl calls `/search?format=json`), default worker count, log to stdout.
- Node heap caps (`NODE_OPTIONS=--max-old-space-size=<MB>` per run script): api 384, queue-worker 192, each nuq-worker 320, nuq-prefetch-worker 128, nuq-reconciler-worker 128, entrypoint 128; total 2560 MB.
- Concurrency: `NUQ_WORKER_COUNT=5`; `MAX_CONCURRENT_PAGES=2` per Playwright service (currently 1); `PDF_EXTRACTION_CONCURRENCY=1` (upstream default 3) while calibrating. `NUM_WORKERS_PER_QUEUE`, `CRAWL_CONCURRENT_REQUESTS`, `MAX_CONCURRENT_JOBS` and `BROWSER_POOL_SIZE` are emitted by Compose but read by no code at `v2.11.987`; drop them from the 1.2 environment list (4.1 confirms).

**Readiness probe (proposal).** `/usr/local/bin/healthcheck` exits 0 only when every check passes; it unsets proxy variables (loopback probes must not go through egress), uses `--noproxy '*'`, and prints one reason line on first failure. Checks in order: (1) `/run/webmoat/heartbeat` exists and is at most 15 s old (2 s cadence, 7 missed ticks); (2) `/spool/in` exists and is readable; (3) `/run/webmoat/ready` exists, written once by the root s6 `ready` oneshot (atomic rename to mode 0644) after all startup gates pass; (4) `pg_isready -q -t 2 -h 127.0.0.1 -p 5432 -d postgres`; (5) `redis-cli -h 127.0.0.1 -p 6379 ping` returns PONG; (6) `rabbitmq-diagnostics -q check_running`; (7) SearXNG `GET http://127.0.0.1:8888/healthz` (route to verify, fallback `GET /`); (8) Firecrawl API `GET http://127.0.0.1:3002/health/readiness` (placeholder ok at `v2.11.987`, proves the HTTP server is up); (9) TCP connect to Firecrawl worker ports 3005-3012 (replace with HTTP routes if 4.1 finds them); (10) Playwright Chromium 3000 and Firefox 3001 `GET /health`.

- Docker `HEALTHCHECK`: `--interval=5s --timeout=10s --start-period=180s --retries=3`. The start period equals the readiness bound so Docker stays `starting` while webmoat waits; first success sets `healthy` (seen within one interval plus the 500 ms probe poll). After ready, 3 failed probes in 10-20 s mark `unhealthy`.
- Startup bound: definition `policy.readyTimeoutMs` 180000; the runner fails the batch `container_ready` at the deadline. Startup gates stay exit 3: each gate wrapper runs an internal timeout, writes 3 to `/run/s6-linux-init-container-results/exitcode` and halts; `ready` depends on all gates and the entrypoint depends on `ready`. Proposed gate timeouts: prepare 20 s, postgres-init 30 s, postgres-ready 20 s, nuq-schema 25 s, redis-ready 20 s, rabbitmq-ready 60 s, searxng-ready 45 s, playwright-ready 45 s each, firecrawl-ready 60 s; critical path 155 s, under 180 s; normal boot expected in 20-40 s.
- Post-ready `unhealthy` (proposal): after `healthy`, the runner reads the Docker health status about every 2 s beside its state poll. One `unhealthy` reading ends the batch: abort the container as `BatchEnd::Died { reason: "unhealthy" }` (not a graceful `in/end`); tasks still inside their deadline get the existing one retry on a fresh container, the rest complete `container_expired` reason `unhealthy`. App-tier crashes are restarted in place by s6; a restart that finishes before 3 failed probes never flips `unhealthy`. Stateful crashes keep exit 3 per G1.2.

**Sandbox rule (proposal).** Chromium is launched only with `chromium.launch({ chromiumSandbox: true, headless: true, executablePath: ... })` and args `--disable-dev-shm-usage --disable-accelerated-2d-canvas --no-first-run --disable-gpu --disable-features=DnsOverHttps`; `--no-sandbox`, `--disable-setuid-sandbox` and `--no-zygote` are absent from the service, patch and runtime arguments. The namespace sandbox needs unprivileged user namespaces, which Docker's default seccomp profile blocks under `--cap-drop ALL`; the host passes a pinned seccomp profile (Playwright `v1.66.0` `utils/docker/seccomp_profile.json`: Docker default plus allow for `clone`, `setns`, `unshare`) as `--security-opt seccomp=<host path>`. `--cap-drop ALL` with only `SETUID`, `SETGID`, `KILL`, `--security-opt no-new-privileges`, `--read-only`, tmpfs, `--dns 127.0.0.1`, no published ports and non-root uid 10001 stay. `--privileged`, `--cap-add SYS_ADMIN`, `seccomp=unconfined`, `--ipc=host` and host sysctl changes are forbidden. A sandbox launch failure fails closed: named error `SandboxLaunchError` with message `Chromium sandbox launch failed: <cause>`, the service does not listen (health returns 503 with that error), the startup gate writes exit 3 and halts; no path retries without the sandbox. Firefox keeps its own default sandbox (`firefox.launch({ headless: true })`, no launch flag and no pref lowering it): on Linux its content processes run under seccomp-bpf, and at the default level 4 (Mozilla wiki and `SandboxLaunch.cpp`) additionally take a user-namespace chroot jail that blocks network access, local sockets and filesystem reads; Firefox checks user namespaces at startup and, when they are unavailable, keeps the seccomp-bpf layer while dropping the namespace layer instead of refusing to start. Env `MOZ_DISABLE_CONTENT_SANDBOX` and lower `security.sandbox.content.level` values are forbidden. GHA proof records the Firefox `about:support` Sandbox section (seccomp-bpf enabled, user namespaces true, content sandbox level 4); if the namespace layer is unavailable under the pinned seccomp profile, the gate fails and returns to the owner. `--no-zygote` goes because the Chromium sandbox needs the zygote; `--disable-setuid-sandbox` goes because under `no-new-privileges` the SUID helper cannot elevate and must not be a fallback; `--disable-dev-shm-usage` stays (uses `/tmp` instead of `/dev/shm`; `--ipc=host` is rejected).

**Config, definition and spec deltas.**

- `webstack-definition` `container_definition`: `--cpus 4`, `--pids-limit 2048`, `--ulimit nofile=65535:65535`, `--shm-size 256m`, the log driver options, the sized `--tmpfs` entries above, `--security-opt seccomp=<path>`, `policy.readyTimeoutMs` 180000. Validator checks them, rejects missing or unconfined seccomp, `SYS_ADMIN`, `privileged`, `ipc=host`, and keeps `maxLifetimeMs == 900000`.
- `webmoat` config: range 512-16384 unchanged; template `container.memoryMiB` 4096 -> 10240; add cross-check `readyTimeoutMs + batch.maxMs + 60000 <= maxLifetimeMs` (180000 + 600000 + 60000 = 840000 passes).
- Runner: default `unwrap_or(15_000)` becomes 180_000 or fail closed; post-ready health watch.
- Image: Containerfile HEALTHCHECK numbers; new healthcheck; `prepare` creates and chmods tmpfs roots; `ready` oneshot; baked config files `container/postgres/override.sql`, `container/redis/redis.conf`, `container/rabbitmq/rabbitmq.conf`, `container/searxng/settings.yml`; per-role NODE_OPTIONS; build.lock pins for PostgreSQL 17 + pg_cron, Redis, RabbitMQ, SearXNG; neutralise any setuid bit on `/opt/ungoogled-chromium/chrome-sandbox` and assert it.
- Seccomp profile asset: pinned copy with SHA256 bundled in `webstack-definition`, written by the installer under the webmoat root, path emitted in the definition; every smoke runner that calls `docker run` directly passes the same profile; `png-check.mjs` uses `chromiumSandbox: true` and drops the removed flags.
- Specs: 01 (envelope), 02 (readiness source, post-ready rule, template 10240), 04 (tmpfs table, healthcheck, sandbox rule, exit-3 path), 05 (sandbox rule, LaunchError, `--no-zygote`), 09 (`/run/webmoat/ready` marker and staging sibling); smoke waits 180 s.
- GHA proof for sandbox: static grep shows `chromiumSandbox: true` and no forbidden flags; a real launch shows renderer in its own namespaces and all browser processes uid 10001; a negative run without the profile fails before healthy, exits 3, logs `Chromium sandbox launch failed`, and writes no result.

**Open items to verify in GHA/4.1.** Nested tmpfs mount order and flag parsing; tmpfs/shmem cgroup accounting; tmpfs root ownership without chown; SearXNG `/healthz`; RabbitMQ nodename and `check_running` cost every 5 s; Firecrawl worker ports and API health status at `v2.11.987`; tools present in the runtime image (`pg_isready`, `redis-cli`, `rabbitmq-diagnostics`, `curl`, `timeout`); s6 gate wrapper producing container exit 3; measured boot time and per-service RSS/tmpfs peaks; PostgreSQL override precedence over `nuq.sql`; Redis noeviction behavior under load; host user-namespace and AppArmor allowance for the seccomp profile; ungoogled Chromium version matched to Playwright 1.66; Firefox `about:support` sandbox values under the pinned profile.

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

- Decide container and batch lifetime. Recommended: keep one container per batch, one client host list per batch, bounded `batch.maxMs` and `maxLifetimeMs`, no always-on container. Async Firecrawl crawl and batch jobs map to one task that completes, times out or cancels inside its batch deadline; container teardown cancels work. Record whether crawl jobs need higher approved bounds.
- Decide task states and cancel propagation: queued, running, done plus capability kind; cancel reaches the in-container Firecrawl job or Playwright action; result discarded with named reason; restart loses in-flight work with truthful state.
- Decide session support. Recommended: host-held opaque session snapshots under the webmoat root with TTL, per-client quota and mode 0600; host writes snapshots into the next batch input only by reference; container restores them through the approved Playwright route. Sessions never enter model input or logs.
- Decide host stores for returned artifacts and uploads: owned by webmoat, outside gatehouse, no container path leaks, per-client quota, TTL, read-once or repeat rule, cleanup at expiry and stop. Tie TTL to result retention or choose an approved value.
- Specify restart, crash and TTL behavior for results, jobs, sessions and artifacts.

Deliverable: lifetime state diagram, store table with path, format, cap, TTL, quota and cleanup, plus spec 01/02/05/09 deltas.

Gate G1.6: owner approves lifetime policy, job cancel/timeout rules, session and artifact/upload stores, TTLs and quotas.

### 1.7 Prompt injection defense, egress, search and model placement

Work:

- Build the prompt injection defense policy matrix for every new content type: markdown, cleaned HTML, raw HTML, links, images and attributes; parsed PDF and Office text; JSON/search results; ARIA/evaluate text; network data and HAR; screenshots, PDFs, downloads, traces and session state. Assign each a cap, deterministic format adapter or declared artifact policy, and refusal/warning behavior.
- State which types require new spec 06 rules and fixtures with a fresh baseline before code. Binary or opaque artifacts never enter model input. Screenshots and downloads are untrusted visual/binary input; if delivered to the agent, say so and record the accepted risk; no OCR or antivirus is in scope.
- Fix egress rules: keep deny for private, loopback, link-local, CGNAT and interface addresses and ports 80/443 unless the owner approves a bounded local-target rule. `ALLOW_LOCAL_WEBHOOKS` never becomes a global bypass (webhooks are excluded, owner 2026-12-27). Decide internal-versus-external proxy routing for SearXNG and Firecrawl inside the full stack.
- Local search placement is decided (owner, 2026-12-23): SearXNG runs inside the container, with its size and memory counted in the approved envelope; no bounded host target rule is opened for search. 1.7 confirms the search configuration and that no external search dependency remains.
- Image and news search direction is decided (owner, 2026-12-30; recorded in the plan direction): SearXNG categories `images` and `news` are the primary path; bundled Playwright direct browser control is the fallback and escalation path when results are empty or a task needs a live page. Firecrawl's own image/news `sources` path and `developer` category need hosted services (Fire-engine, `RESEARCH_PROXY_URL`) and stay named local gates. 1.7 confirms the search configuration (enabled engines and categories, `SEARXNG_ENGINES`/`SEARXNG_CATEGORIES` values, safesearch, autocomplete) and that no external search dependency remains; the category request shape and fields are settled with 1.5.
- Decide model placement for Firecrawl LLM-backed scrape formats (json, summary, question, query). Recommended: the container performs acquisition only; webmoat runs prompt injection defense on returned text then calls its operator-configured host model, keeping keys host-side and running prompt injection defense before model input. Record the alternative and its risks. No OpenCode credentials are copied.
- Record the model provider/key details still waiting on the owner.

Deliverable: prompt injection defense policy matrix, baseline/fixture plan, egress rules, search and model placement decision.

Gate G1.7: owner approves prompt injection defense policies and the spec 06 change plan, egress/local-target rule, search placement and configuration, and model placement.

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

Work: entrypoint tasks for Firecrawl scrape engines, formats and options; multipart parse and approved upload flow; map, crawl, batch scrape, search (web through Firecrawl `/v2/search`; image and news through SearXNG categories with bundled Playwright control as fallback and escalation) and local-LLM formats through the approved model path; async submit/poll/cancel; results and artifacts staged to spool.

Gate G4.2: every in-scope capability reaches local Firecrawl inside the container and returns validated results or artifacts; async status, cancel, timeout and oversize behavior tested; hosted-only gaps return named local gates.

### 4.3 Host prompt injection defense, MCP tools and result pipeline

Work: format adapters and spec 06 rules/fixtures for markdown, HTML, PDF/Office text, search and structured output; capability tools and result envelopes from 1.5; model-mediated LLM features with prompt injection defense before model input; quotas and errors.

Gate G4.3: full end-to-end matrix from MCP passes with prompt injection defense, caps, warnings and refusal behavior; no text without prompt injection defense reaches a model; no key enters the container; docs/specs match behavior.

### 4.4 Hardening, verification and release

Work: full Rust tests both platforms, contract tests, container smoke/contract/e2e extensions, sandbox/egress/resolver proofs, session/artifact/TTL cleanup proofs, resource measurements, docs and installer updates, changelog and release checks.

Gate G4.4 (Phase 4 exit): all workflows and release checks green; no open gap against the approved scope; owner accepts the rebuild release. Audio/video remains excluded unless the owner later changes scope.

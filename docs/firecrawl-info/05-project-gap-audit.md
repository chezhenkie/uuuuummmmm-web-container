# Project gap audit

Independent read-only audit of this repository on 2026-12-20, checked against Firecrawl `v2.11.162`, Playwright 1.58.1 and the owner direction that Firecrawl is the centre of the project. Findings were verified in local code and official upstream sources. The specification rewrite of the same date applies the corrections listed at the end.

## Broken in the project

**False Chromium sandbox claim.** `container/patches/playwright-service.patch` removes the literal `--no-sandbox` flag but never passes `chromiumSandbox: true`. Playwright 1.58.1 appends `--no-sandbox` whenever `chromiumSandbox` is not true, and the patch keeps `--disable-setuid-sandbox` and `--no-zygote`. Chromium therefore runs unsandboxed; Firefox keeps its sandbox.

**Fetch-only task JSON fields end to end.** Gatehouse `ask` accepts only `query`, `urls`, `engine` and rejects other keys (`src/crates/gatehouse-mcp/src/lib.rs`). Intake allows only ten fixed envelope fields and engines `chromium|firefox` (`src/crates/webmoat-intake/src/lib.rs`). Spool task JSON carries only `v`, `taskId`, `query`, `urls`, `engine`, `deadlineAt`, `maxBytes` (`src/crates/webmoat-spool/src/lib.rs`). The entrypoint sends only `{url, wait_after_load: 1000, timeout}` (`container/entrypoint/entrypoint.mjs`). No screenshot, action, format, wait, header, cookie, session, file, PDF or interaction field exists anywhere.

**Service options dropped.** Firecrawl's `apps/playwright-service-ts/api.ts` accepts `headers`, `check_selector` and `skip_tls_verification`; the entrypoint never sends them. Its user-agent override, selector wait, cookie seeding and TLS toggle paths are dead. Navigation is fixed to `waitUntil: "load"`; the service uses a fixed random user agent, 1280x800 viewport, blocked service workers, an always-on 12-domain ad abort list and a fresh context per URL. `BLOCK_MEDIA` is unset.

**Non-200 pages lose body and metadata.** Firecrawl's error path returns a message for every status 300 and above; the service maps that to `pageError`. Entrypoint lines 522-533 turn it into an error entry with `statusCode: 0`, `finalUrl` set to the requested URL, `contentType: ""` and `body: null` (`entrypoint.mjs` lines 175-190). Returned `pageStatusCode`, `finalUrl` and `contentType` are discarded, so 403, 404 and 500 HTML is never screened or seen.

**Response headers lost.** The service computes `headers = await response.allHeaders()` but returns only `content`, `pageStatusCode`, `contentType`, plus patched `finalUrl` and `pageError`. The patch does not add `headers`, and the entrypoint never reads them. No response headers reach screen or record.

**Redirects fabricated.** Every ok page records `redirects: [finalUrl]` (`entrypoint.mjs` line 647), even with no redirect. There is no chain, hop status, timing or size; `webmoat-screen` treats the array as redirect history.

**Sessions never reusable.** Each `/scrape` creates a fresh `BrowserContext` and closes it in `finally`; one call per URL means cookies, localStorage, storageState, persistent profiles and login state never carry across URLs or tasks.

**Hidden extraction is static and narrow.** `extractHidden` (`entrypoint.mjs` lines 86-173) uses cheerio on returned HTML: comments, `hidden`, `aria-hidden="true"`, inline `display:none`, `visibility:hidden`, `opacity:0`, literal zero width and height, `left|top <= -999`, plus `alt`, `title`, `aria-label`, `data-*` and meta `content`. It misses computed styles, stylesheet classes, tiny font, colour camouflage, clipping, occlusion, scale-zero, shadow DOM, pseudo-elements and canvas. The `container-contract` check asserts computed hiding is omitted from the `hidden[]` JSON field, and the screen re-parses the same static HTML.

**Frames, shadow DOM and canvas absent from body.** Firecrawl returns top-level `page.content()` light DOM only. Child frame documents, open shadow roots and rendered canvas text are not in `body` at all.

**JSON and text bodies mangled by hidden extraction.** The service returns raw `response.body()` for `application/json` and `text/plain`, but the entrypoint always runs `cheerio.load(html)` over it and can invent `hidden` entries from markup-like strings. The screen treats JSON and text as plain text, so container and screen disagree.

**Charset hardcoded.** Entrypoint records `charset: "utf-8"` always; the service decodes JSON and text with `.toString("utf8")` and ignores `Content-Type` charset. Non-UTF-8 text or JSON can garble.

**Error entries lose returned metadata.** Even where the service returned `pageStatusCode: 403` for a blocked page, the entrypoint error path records `statusCode: 0` and drops `finalUrl`.

**Spool carries JSON only.** The entrypoint writes only `out/<taskId>.json`; spool read and write handle JSON only, reject non-regular files and count JSON bytes (`webmoat-spool/src/lib.rs`). The runner parses text fields only; record cap is 32 KiB. There is no binary read path, no byte budget for images, PDFs, traces, HAR or video, and no file attachment path in MCP. Screenshots, PDFs, traces, video and HAR cannot flow through the stack.

**Egress limits capability.** Egress allows only ports 80 and 443 and denies private, loopback, link-local, CGNAT and interface addresses (`webmoat-egress/src/lib.rs` lines 217, 759-767, 798). Nonstandard-port sites and local or intranet services cannot be scraped.

**No concurrency.** Entrypoint fetches URLs and tasks serially; `MAX_CONCURRENT_PAGES=1` for both Playwright services; one container serves one batch.

**Smoke coverage overstates.** `container-smoke.sh` checks only a local 200 `text/html` page, one hidden marker, health, `resolv.conf` and exit 0. PNGs come from `png-check.mjs`, which launches Playwright directly, not through the spool entrypoint as `container/README.md` claimed, and also launches Chromium without `chromiumSandbox: true`. The `container-contract` check asserts computed hiding is absent from the `hidden[]` JSON field in the spool result JSON file. `standalone-roundtrip` expects `failed/no_model_key` (`e2e-smoke-tests/smoke/standalone-check.py` lines 93-98); `.proof-live/webmoat-root/webmoat.log` shows both live runs ended `failed reason=no_model_key`. No live test produces an answered record.

## Missing Firecrawl local features

The shipped image builds only `apps/playwright-service-ts` (`container/Containerfile` lines 50-65 and 127-131; `build.lock` pins Firecrawl `v2.11.162` and Playwright 1.58.1). Everything else in the local Firecrawl stack is absent:

- Firecrawl API server and routers `/v0`, `/v1`, `/v2`, `/labs` and the scrape pipeline.
- Scrape engines `fetch` (undici), `pdf` (`pdf-parse` and `@mendable/firecrawl-rs`), `document` (docx, doc, odt, rtf, xlsx, xls) and Playwright fallback orchestration.
- Formats markdown, cleaned HTML, rawHtml, links, images, attributes and LLM formats json, summary or query through OpenAI-compatible or Ollama endpoints.
- Scrape options `onlyMainContent`, `includeTags`, `excludeTags`, `removeBase64Images`, `headers` with Cookie seeding, `waitFor`, `skipTlsVerification`, `fastMode`, `blockAds` and proxy selection; only `wait_after_load` and `timeout` reach the service.
- `/v2/parse` multipart and upload-reference flow with 50 MB limit.
- `/v2/map`, `/v2/crawl` with WebSocket status, cancel and errors, `/v2/batch/scrape` with status, cancel and errors.
- `/v2/search` with SearXNG or DuckDuckGo fallback and result scraping.
- `/v2/extract`, `/v1/extract`, extract worker and local LLM providers.
- NuQ Postgres, Redis, RabbitMQ, queue workers and extract worker.
- Webhooks, monitoring, params preview, deep research, llms.txt and the other local endpoints listed in [02-firecrawl-local-features.md](02-firecrawl-local-features.md).
- Firecrawl-local hosted-gated pieces: screenshots, actions, branding, change tracking, index cache, product, menu, audio, video, PII redaction and OCR are not locally provided by Firecrawl either; direct control through Firecrawl's bundled Playwright is required for browser capabilities.

## Missing Playwright browser control

Playwright 1.58.1 is in the image (`build.lock` line 17, `Containerfile` lines 64 and later), and the repository exposes none of it. Missing from task and runtime: screenshot and PDF output, ARIA snapshots, tracing, video and HAR; click, type, fill, press, scroll, hover, check, select, drag, upload, keyboard, mouse and touch; dialogs, downloads, file choosers, popups, frames and workers; locator engines and readers; evaluate, init scripts, style and script tags, bindings and clock control; selector, function, URL and load-state waits; request and response inspection and routing, fulfill, abort, fallback, fetch, WebSocket routing and APIRequestContext; context emulation for viewport, locale,
timezone, geolocation, permissions, color scheme, offline, JavaScript, headers, credentials and certificates; cookies, storageState, persistent contexts and multiple contexts; CDP sessions and coverage; launch controls including custom user agent, args, `chromiumSandbox: true`, downloads path, traces directory, slowMo, Firefox prefs and per-context proxy; WebKit is not installed. The full list is in [03-firecrawl-playwright.md](03-firecrawl-playwright.md).

## What works today

- Gatehouse MCP `/mcp` Streamable HTTP with bearer tokens, `ask` and `result`, stdio shim, quotas, read-once cache and `bodyHash` head field; unit tests and standalone smoke.
- Webmoat control and task pipeline: strict config, lock, intake URL normalization and client host allowlist, queues and batches, spool write and sweep, egress proxy with batch credentials, host allowlist, private-address vetting and blocklist, per-request logs.
- Screening and record: deterministic cheap/standard/max profiles, S1-S11 rules, hidden, link and decode analysis, quotation verification, `record-v1` caps and OpenAI-compatible model client with one retry.
- Container fetch path: pinned reproducible image with s6 supervision, non-root user `webmoat` (uid 10001), init-proxy, heartbeat healthcheck, two Playwright services on ports 3000 and 3001, and serial entrypoint fetching up to five URLs with a fixed 1000 ms wait and 30 s timeout.
- Screenshots work only in smoke: direct `page.screenshot` in `png-check.mjs` for both engines proves rendering works but no runtime task can request it.
- Live proof is partial: `.proof-live` logs show gatehouse to webmoat to container to egress to screen ending `failed reason=no_model_key`; no answered record was produced. At the 2026-12-20 check both processes were stopped with stale locks.

## Documentation corrections applied by this overhaul

The audit found false claims in `container/README.md` and `CHANGELOG.md` ("both browser sandboxes enabled"), `docs/index.html` ("both browser sandboxes enabled"), `docs/HISTORICAL-PHASE-0-DISCUSSION.md` and `docs/HISTORICAL-BUILD-PLAN.md` (same claim), `audit/records/web-container-0.1.0-record.md` (records sandbox issue fixed while Chromium was unsandboxed; the audit record stays immutable as a historical record), `container/README.md` (smoke PNG "through the spool entrypoint"), `docs/specsheet/05-browser-runtime.md` (sandbox troubleshooting and verification snippet lacking `chromiumSandbox: true`), and `docs/specsheet/02-webmoat.md` ("computed hidden list" naming a static list).

Active documents were rewritten to remove these errors: specifications `00-09`, root `README.md`, `AGENT-NOTES-WEBCONTAINER.md`, `CHANGELOG.md`, `docs/FUTURE-GOALS.md`, `container/README.md`, `e2e-smoke-tests/README.md`, `docs/index.html` and the historical plans carry correction notices. The immutable audit record keeps its original text. The `docs/firecrawl-info/` folder records the verified Firecrawl and Playwright facts separately from project specifications.

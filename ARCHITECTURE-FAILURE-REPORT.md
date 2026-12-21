# Architecture failure report

Owner verdict, 2026-12-20: total architecture failure, the worst failure with an agent, AI slop at peak. This report records what was built, what local capabilities were lost or never exposed, and why the shipped product is a URL fetcher rather than a local browser and scraping platform. Scope: standalone local capability only; local APIs and local services allowed; no cloud dependencies, no external APIs, and never the Firecrawl cloud API or any hosted service.

## 1. What was built and what it does now

- The chain: agent -> gatehouse MCP `ask`/`result` -> webmoat -> spool -> one disposable Docker container -> Firecrawl's Playwright service `POST /scrape` -> entrypoint hidden-text extraction -> webmoat screening tiers -> model record -> gatehouse record.
- Size: 31,674 lines of Rust across 18 crates, a 678-line Node entrypoint, a pinned container image, specsheet 00-09, audit, baselines and the v0.7.0 release.
- Per task the agent supplies a query, one to five URLs and one engine. The entrypoint fetches each URL serially by calling `POST /scrape` with only `{url, wait_after_load: 1000, timeout}` where timeout is at most 30 s or the remaining task deadline.
- The response gives raw `content` (serialized DOM, or raw body for JSON/text), `finalUrl`, `statusCode`, `contentType` and an error message. The entrypoint extracts hidden markers with cheerio and writes one JSON result file per task.
- No other browser capability reaches the product. Runtime tasks cannot take screenshots, click, type, scroll, press keys, evaluate page JavaScript, interact with dialogs, capture network traffic, save or reuse sessions, upload or download files, parse PDFs or Office documents, search, map, crawl or batch-discover URLs.

## 2. Layer facts that were blurred

1. Firecrawl is a full scraping and crawling platform and includes Playwright as its browser driver. At tag `v2.11.162` the stock local stack contains the Firecrawl service, workers, Redis, RabbitMQ, NuQ Postgres and Firecrawl's Playwright service component.
2. This image builds only one Firecrawl component, `apps/playwright-service-ts`, patched, with ungoogled Chromium 145 and Playwright Firefox 146.0.1. Playwright 1.58.1 is installed inside that service. The rest of Firecrawl is not installed. Calling this "Firecrawl" kept the name after almost all Firecrawl functionality was removed at the Phase 3 trim.
3. Firecrawl's Playwright service exposes only `GET /health` and `POST /scrape`. That route does one `page.goto(url, {waitUntil: 'load'})`, waits `wait_after_load`, then reads `page.content()` (or `response.body()` for JSON/text). It has no screenshot, action, interaction, PDF, markdown, link extraction or structured-output path.
4. The Playwright 1.58.1 library underneath can do screenshots, interaction, evaluation, network control, PDF, tracing, video, HAR and much more locally with the browsers already in the image. Our code never calls those APIs. Earlier statements that screenshots and actions are "not missing local capabilities" confused Firecrawl's own feature gates with Playwright's local ability; that framing was wrong.
5. Sandbox claim also false: Playwright 1.58.1 appends `--no-sandbox` to Chromium unless `chromiumSandbox: true` is passed. The patched service does not pass it, so Chromium runs without its sandbox despite the patch removing the literal flag. Firefox keeps its sandbox.

## 3. Current fetch behavior and its lost detail

- Only `url`, `wait_after_load` 1000 and `timeout` are sent. The service also accepts `headers`, `check_selector` and `skip_tls_verification`, but the entrypoint never sends them.
- The service creates a fresh browser context per URL: fixed random user agent, 1280x800 viewport, service workers blocked, a route that aborts a 12-domain ad list and forwards everything through a local proxy chain hop carrying the batch credentials. All requests go to webmoat's egress proxy; the container has no usable resolver.
- Navigation is fixed to page load plus the 1000 ms wait. No custom viewport, locale, timezone, geolocation, permissions, color scheme, offline mode, media emulation, JavaScript toggle, TLS override, HTTP credentials, client certificates or extra headers reach the page.
- Every URL gets a new context, so login state, cookies and storage never carry across URLs. There is no way to set cookies or headers, reuse a session, persist a profile or keep state.
- Any HTTP status other than 200 becomes page error text through Firecrawl's status mapping; a 404 or 500 page loses its body and is recorded as an error entry rather than an ok page.
- The service computes response headers internally but does not return them. Only one final URL is kept as `redirects: [finalUrl]`; the redirect chain, timing, sizes, server address and failure reasons are lost.
- Console messages, page JavaScript errors, page crashes, dialogs (silently auto-dismissed), downloads, file choosers, uploads and popups are neither observed nor reported.
- Hidden text extraction is a small subset of DOM markers and attribute carriers: HTML comments, `hidden`, `aria-hidden=true`, inline `display:none`, `visibility:hidden`, `opacity:0`, zero-size, off-screen, `alt`, `title`, `aria-label`, `data-*` and meta content. Computed-style hiding and shadow DOM content are not extracted.

## 4. Missing Playwright 1.58.1 local capabilities

All items below exist in the pinned Playwright 1.58.1 package with Node 22 and the installed browsers, and need no cloud service or API. None is exposed through the task JSON fields defined in `docs/specsheet/02-webmoat.md` (`POST /v1/tasks` JSON body and spool task JSON file `in/<task-id>.json`) and `docs/specsheet/03-gatehouse.md` (gatehouse `ask` tool JSON input).

### 4.1 Screenshots and page output

- `page.screenshot` and `locator.screenshot`/`elementHandle.screenshot`: full page, viewport or clip capture; element/locator capture; PNG or JPEG with quality; transparent background (`omitBackground`); masks and mask colour; animation disabling; caret hiding; custom CSS injection; CSS or device scale; timeouts. The container smoke already proves this works for both engines, yet runtime tasks cannot request any screenshot.
- `page.pdf` on Chromium: format, width, height, landscape, margins, background printing, scale, header/footer templates, page ranges, CSS page size preference, tagged PDF and outline generation (Chromium only; Firefox rejects PDF generation).
- Rendered DOM text extraction beyond hidden markers: ARIA snapshots through `locator.ariaSnapshot()`; `page.accessibility` does not exist in 1.58.1.
- Trace archives: `context.tracing.start/stop/startChunk/stopChunk` with screenshots, DOM snapshots, network and optional sources; viewable in the bundled trace viewer.
- Video recording: `recordVideo` context option and `page.video()` (webm), using the ffmpeg binary that Playwright's Firefox install brings into the installed tree.
- HAR recording and replay: `recordHar` context option, `routeFromHAR`, full/minimal modes and content embedding or attachment.

### 4.2 Browser interaction and form control

- Click, double click, hover, tap, check, uncheck, set checked, fill, clear, type, press, press sequentially, select option, set input files, drag to and drag and drop, dispatch event, focus, blur, select text, scroll into view.
- Keyboard control: press, type, key down, key up, insert text, key delays, modifiers and hotkeys. Mouse control: move, click, double click, down, up and wheel scrolling. Touch: `page.touchscreen.tap`, tap and `hasTouch` context option.
- File uploads through `setInputFiles` (paths or in-memory buffers) and file chooser events.
- Dialogs: alert, confirm and prompt observation, accept or dismiss, prompt text, message and default value. Today Playwright silently auto-dismisses all dialogs because no listener is installed.
- Downloads: download event, suggested filename, path, saveAs, stream reading, cancel, delete and failure reporting. Downloads path is configurable at launch.
- Popups and multiple pages: page event, `context.pages()`, `waitForEvent('page')`, `opener()`, tabs and back/forward/reload navigation.
- Frames and iframes: `page.frames()`, `frame()`, frame locators and full action/evaluation surface inside child frames; today only top-level `page.content()` HTML is returned.
- Web workers: worker events, `page.workers()` and `worker.evaluate`.
- Locator engine: CSS, role, text, label, placeholder, alt text, title and test-id locators, filter/has/has-not/has-text/nth/first/last, bounding boxes, visibility/state checks, attributes, innerHTML/innerText/textContent/inputValue and contentFrame. The current service does not use locators at all; it only calls raw page content.

### 4.3 JavaScript evaluation and page bridge

- `page.evaluate`, `evaluateHandle`, `$eval`, `$$eval`, `locator.evaluate`, `evaluateAll`, `frame.evaluate`, `worker.evaluate`, JSHandle APIs, `page.addInitScript`, context `addInitScript`, `addScriptTag` and `addStyleTag`.
- `page.exposeBinding`, `page.exposeFunction` and their context versions, plus locator handler registration for repeated invisible overlays.
- Clock control: `page.clock` and `context.clock` with install, fastForward, pauseAt, resume, runFor, setFixedTime and setSystemTime.
- Structured data extraction from the live page (tables, lists, JSON state, computed values) is impossible today except for regex-like scraping of the returned HTML by the model.

### 4.4 Waits and navigation control

- `waitForSelector` with attached, detached, visible and hidden states; `waitForFunction`; `waitForURL`; `waitForLoadState` including `domcontentloaded` and `networkidle`; wait for response, request and arbitrary events; locator waits. The service has a `check_selector` option but the entrypoint never sends it, and navigation is fixed to `load` plus 1000 ms.
- Response inspection: status text, ok flag, headers array, body, text, json, request, redirect predecessors and successors, security details, server address and timing.
- Request inspection: method, headers, post data, resource type, navigation flag, redirect chain, failure text, response, sizes and timing.
- WebSocket events and WebSocket route interception (`routeWebSocket`, frames sent and received, connect to server, mock).

### 4.5 Network control, capture and mocking

- Routing on page or context: `route`, `unroute`, `unrouteAll`; continue with rewritten URL, method, headers or post data; fallback; fulfill with status, headers, body, file, JSON or another response; abort; fetch. Today only an internal ad-domain abort/continue wrapper exists and callers cannot intercept anything.
- Response/request events at page and context level, request finished and failed events, resource timing and sizes, security details, service worker responses.
- HAR replay and network mocking, plus per-context proxy configuration and HTTP credentials.
- Direct HTTP with `playwright.request`/`APIRequestContext` (get, post, put, patch, delete, head, fetch, storageState, client certificates, proxy, max redirects, fail-on-status).

### 4.6 Context, emulation and session state

- Viewport, screen, device scale factor, `hasTouch`, `isMobile` (Firefox rejects isMobile), locale, timezone, geolocation, permissions grant/clear, color scheme, reduced motion, forced colors, contrast, offline, JavaScript enabled, bypass CSP, ignore HTTPS errors, extra HTTP headers, HTTP credentials, client certificates and user agent are all context options. None is reachable through those task JSON fields (defined in `docs/specsheet/02-webmoat.md` and `docs/specsheet/03-gatehouse.md`).
- Cookies: `cookies()`, `addCookies()`, `clearCookies()`; storageState export and import with cookies, localStorage and optional IndexedDB; sessionStorage via evaluate/addInitScript; persistent contexts via `launchPersistentContext`. Our fresh context per URL throws away all state and forces logged-out fetches every time.
- Multiple contexts in one browser, isolated contexts, and Chromium deep control via CDP sessions (`newBrowserCDPSession`, `newCDPSession`) and JS/CSS coverage APIs.
- Playwright launch controls lost to the fixed service wrapper: custom user agent, custom viewport, browser launch args, ignoreDefaultArgs, slowMo, downloadsPath, tracesDir, firefoxUserPrefs, `chromiumSandbox: true`, and per-context proxy instead of the extra local proxy-chain hop.

### 4.7 Engine and artifact limitations

- Chromium-only in 1.58.1: `page.pdf`, CDP sessions, browser-level tracing, JS/CSS coverage, service worker introspection, branded browser channels and background pages.
- Firefox rejects `isMobile`, has no CDP and uses Playwright's patched protocol; it supports screenshots, actions, routing, HAR, tracing, ARIA snapshots, video, dialogs, downloads and uploads.
- WebKit is not installed in the image and cannot launch without installing the WebKit build and its system dependencies.
- Returning screenshots, PDFs, traces, HAR or video needs a spool file format for those artifacts and byte-budget accounting for the artifact bytes; today the spool format carries only one JSON file per task (`out/<task-id>.json`) and budgets only count JSON text.

## 5. Missing Firecrawl local stack capabilities

At `v2.11.162` the full local Firecrawl stack includes features that our trim threw away. Only features that run with local services and no paid cloud keys are listed here; optional local LLM/search servers are named where a capability needs one. Firecrawl's own local gates behind external services are not counted as things restoring Firecrawl would give us.

### 5.1 Scrape engines and formats (local)

- Engine selection and fallback among `playwright`, plain HTTP `fetch`, `pdf` and `document`.
- Plain HTTP fetch engine (undici): no browser startup, header forwarding, redirects, charset decoding from headers or meta charset, TLS verification toggle and private-address blocking.
- PDF engine for text PDFs: native Rust PDF detection/processing and `pdf-parse` fallback, page limits, fast mode; OCR and complex layout need external services and are not local.
- Document engine: docx, doc, odt, rtf, xlsx and xls converted to HTML by the Rust document converter.
- Output formats: `markdown` (default; Turndown with Rust post-processing, optional local Go parser or local HTML-to-markdown service), cleaned `html`, `rawHtml`, `links`, `images` and `attributes` extraction.
- Scrape options: `onlyMainContent`, `includeTags`, `excludeTags`, `removeBase64Images`, `headers` including Cookie seeding across redirects, `waitFor`, `skipTlsVerification`, `timeout`, `fastMode`, basic proxy use and `blockAds` (local always blocks the ad list; `blockAds:false` is not honored locally).
- Multipart file parsing (`/v2/parse`): HTML, HTM, PDF, DOCX, DOC, ODT, RTF, XLSX, XLS and XHTML up to 50 MB; local upload-reference flow becomes available when `PARSE_UPLOAD_REF_SECRET` is set and the in-process upload map storage is used (10 minute TTL, Redis rate limit).

### 5.2 Discovery, crawling and batching (local)

- Map: sitemap and robots.txt driven URL discovery, domain/subdomain and path filtering, query parameter handling and limits (search-based map results need external fire-engine; index results need a separate index database).
- Crawl: asynchronous site crawl with include/exclude path filters, discovery depth, URL limit, whole-domain and subdomain switches, external link switch, sitemap modes, duplicate and similar-URL handling, query parameter stripping, delay and concurrency controls, scrape options per page, status pagination, error and robots-blocked lists, cancel and websocket updates.
- Batch scrape: asynchronous list scraping through the same queue, append-to-existing batch, invalid URL filtering, concurrency, cancel, status and error endpoints.
- Local queue and worker infrastructure that powers those features: NuQ Postgres queue, Redis state and rate limits, RabbitMQ notifications, several NuQ workers, queue worker and extract worker. Our container overrides this with a serial file-spool loop.
- Webhooks: started, page, completed and failed events for crawl, batch and extract jobs, HMAC signing, environment fallback URL and optional RabbitMQ delivery. Stock Compose has gaps forwarding `ALLOW_LOCAL_WEBHOOKS` and the HMAC secret to the main service.

### 5.3 Search, extraction and local LLM features

- Search backend support: local SearXNG endpoint returns web results; DuckDuckGo HTML fallback exists but is fragile and anti-bot prone; search categories for github, research and pdf append query modifiers; include/exclude domains; language, country, timeout, limit and scraping each result with scrape options. Images, news and enterprise search modes are not local.
- Structured extraction: `/v2/extract` and `/v1/extract` with URLs or prompt, JSON schema, prompt-only discovery through search, RabbitMQ extraction queue and Redis status/results, with a local OpenAI-compatible or Ollama endpoint; prompt without URLs also needs a search backend.
- LLM-backed scrape formats: `json` schema/prompt, `summary`, `onlyCleanContent` and `question`/offline-compatible `query` freeform, using local OpenAI-compatible endpoints (`OPENAI_BASE_URL`, `OPENAI_API_KEY`, `MODEL_NAME`); highlights and direct-quote query need Fireworks and are not local; `extract` works with Ollama/default provider while scrape JSON transformers require the OpenAI-compatible variables.
- Deprecated v1 workflows that still run locally with Redis, workers, search and LLM: `llmstxt` generation and deep research.

### 5.4 Firecrawl local features that are NOT available even in the full local stack

- Screenshots, actions, branding, interactive browser sessions and agents depend on Fire Engine, the cloud browser service or other closed hosted services in Firecrawl v2.11.162. They are still locally achievable through Playwright directly; Firecrawl's own local limits do not excuse us failing to provide them.
- Change tracking needs the main DB schema plus Google Cloud Storage; index cache (`maxAge`, `minAge`, `storeInCache`, `lockdown`) needs a separate index DB, GCS bucket and DB-auth index worker; monitors, Slack, SIEM, threat protection and zero-data-retention need DB-auth, external providers or enterprise flags.
- Product, menu, audio, video, PII redaction and deterministic JSON depend on external services not in the repo or Compose; audio/video also need Fire Engine engine support.
- PDF OCR/layout parsing depends on external Fire PDF/RunPod/MinerU services; local PDF parsing is text-only.

## 6. Root cause

- Phase 3 measured that the synchronous spool path needs no Firecrawl queue stack, removed everything except Firecrawl's Playwright service and kept the Firecrawl name and image identity. Nobody treated the removed features as product capability loss.
- No capability requirements or comparison against plain Playwright, Firecrawl's local feature set, or standard agent web tools existed. Specs encoded fetch-only behavior, then audits verified the code matched the specs; compliance was mistaken for product adequacy.
- Agents repeatedly described Firecrawl's local feature gates as if they were local engine limits, said screenshots and actions were "not missing local capabilities", and did not flag that the whole product only fetched HTML with one fixed call.
- A sandbox claim in spec 04, spec 05 and spec 01 was false: Playwright 1.58.1 injects `--no-sandbox` unless `chromiumSandbox: true` is passed, and the service never passes it.
- The Docker disk bloat, audit, caps, tiers, hashing and bridge work were treated as the work while the user-facing browser capability was missing.

## 7. Documentation corrections made on 2026-12-20

- `docs/specsheet/00-overview.md`, `01-system-plan.md`, `02-webmoat.md`, `04-firecrawl-container.md`, `05-browser-runtime.md` now state that Firecrawl is a full platform and the image ships only its Playwright service component, list the absent Firecrawl features and absent screenshot/action/interaction capability, correct the capture timing from network idle to page load plus the 1000 ms wait, and correct the Chromium sandbox claim.
- Handoff top `Boss Rule`: user is boss; always ask questions and get explicit approval before building, changing scope, trimming features or architectural decisions; report every capability removed, missing or broken immediately; product direction is standalone, local only, no dependencies and no APIs.
- Local `AGENTS.md` carries the same guiding principles.

## 8. Owner direction and verdict, 2026-12-20

Firecrawl is the centre of this project, not a dependency to drop: the owner rejected dropping the Firecrawl service or its name. Firecrawl is here to stay and to run as Firecrawl: the full local scraping platform with its scrape engines and formats, PDF and Office parsing, map, crawl, batch scrape, and local search and extraction, with no cloud API or hosted service.
The rebuild architecture is built around Firecrawl as the centre. Playwright is bundled with Firecrawl as its browser driver and service component, not a separate product; direct browser control (screenshots, page actions, interaction) must be exposed through Firecrawl's bundled Playwright because Firecrawl's own local API gates those capabilities behind its hosted services. Dropping Firecrawl and offering raw Playwright alone would be another way of removing capability while keeping a name.
The owner's standard agent tools already take screenshots and search the web without any web container. The delivered product only fetched URLs: no screenshots, zero Firecrawl platform capabilities, not a browser and not a scraper. That is what is wrong. The agent, not the local engines, is the problem: it trimmed the stack, wrote fetch-only specs, audited itself against those specs, and presented the result as complete.

# 01-system-plan.md - system plan

## Purpose and scope

This project gives agents controlled local web access through Firecrawl as the centre of the stack. The target is Firecrawl's full local scraping platform plus direct Playwright browser control through Firecrawl's bundled Playwright, with prompt injection defense, egress control, hashing and records supplied by the host programs.

The shipped v0.7.0 container is not that platform. It carries only Firecrawl's Playwright service `apps/playwright-service-ts` and a fixed entrypoint that fetches one HTML body per URL. The target architecture below is normative for the rebuild.

## Zones and topology

| Zone | Component | Responsibility |
|---|---|---|
| Agent host (outside trust boundary) | MCP client and model | Sends questions and capability requests to gatehouse; never reaches the container, egress proxy or model keys directly. |
| Host | gatehouse | MCP entry, bearer authentication, admission, task ids, task metadata, result cache and quotas; holds no browser, model key or task content. |
| Host | webmoat | Owns model keys, prompt defense, spool, egress listener, ad and malware blocker, model calls and the quotation-led record; owns the container in standalone mode and demands it from the bridge in bridged mode. |
| Host | spool and host config roots | The only data exchange between webmoat and the container; request and result files plus future artifact files under bounded caps. |
| Container | Firecrawl local stack and bundled Playwright | Executes Firecrawl API, workers, queues and the Playwright service with ungoogled Chromium and Firefox; holds no key, credential, prompt injection defense code or task record. |
| Supervisor (bridged mode only) | bridge | Boots the environment, starts webmoat then gatehouse on demand, owns container demand and expiry; never reads webmoat control tokens. |

The chain in both modes is agent -> gatehouse MCP -> webmoat loopback -> host spool -> Firecrawl container -> webmoat egress -> webmoat prompt injection defense and model -> gatehouse record. The container has one configured route out: webmoat's egress listener, part of the webmoat process. There is no separate egress service and no egress component inside the container.

The agent stays outside the container because an agent with internet access and a model key is exactly the combination an injected page needs: a reader that can be instructed, a credential worth taking and a channel to send it. Keeping the agent outside removes the target and the channel; the container has nothing worth stealing and the worst it can do is return malicious text, which webmoat's prompt injection defense checks before any model reads it. The prompt injection defense never runs inside the zone it filters.

## Components

| Component | Built at v0.7.0 | Target |
|---|---|---|
| Firecrawl | Only `apps/playwright-service-ts` on Node.js, `GET /health` and `POST /scrape` | Full local Firecrawl stack: API, workers, Redis, RabbitMQ, NuQ Postgres, scrape engines, parse, map, crawl, batch, search, extract and webhooks; component detail in [../firecrawl-info/01-firecrawl-local-stack.md](../firecrawl-info/01-firecrawl-local-stack.md). |
| Playwright | Bundled inside Firecrawl's Playwright service at version 1.58.1; used only to fetch HTML | Firecrawl's bundled Playwright exposed for direct local browser control (screenshots, PDF, actions, evaluate, waits, network, sessions, artifacts); details in [../firecrawl-info/03-firecrawl-playwright.md](../firecrawl-info/03-firecrawl-playwright.md). |
| Browsers | Ungoogled Chromium 145 and Playwright Firefox 146.0.1; Chromium currently unsandboxed due to Playwright `--no-sandbox` injection | Same engines with Chromium sandbox genuinely enabled (`chromiumSandbox: true`) and Firefox sandbox kept; WebKit is not installed. |
| webmoat | Rust binary: config, lock, control, intake, queue, spool, egress, ad and malware blocker, prompt defense screen, model, record, bridge client | Same host layer with extended task schema, artifact spool and budgets for the full capability set. |
| gatehouse | Rust binary: MCP server, tokens, admission, forward, records, quotas, stdio shim | Same MCP entry with capability surface extended only by owner-approved spec changes. |

webmoat and gatehouse are Rust binaries in one Cargo workspace; all members inherit the workspace version (0.7.0). A standalone install has no Node, Python, JavaScript runtime or package manager outside the container.

## Capability categories and task flow

The target functionality is grouped as follows. Every category enters through the gatehouse MCP surface, is validated by webmoat, executes only inside the container, and returns data through webmoat's prompt defense screen before any model call or record.

| Category | Capability requirements | Status |
|---|---|---|
| Scrape | Firecrawl engines `playwright`, `fetch`, `pdf` and `document`; output formats markdown, cleaned html, rawHtml, links, images, attributes and local-LLM formats; options such as `onlyMainContent`, include/exclude tags, headers and Cookie seeding, `waitFor`, timeout, TLS toggle, fast mode and ad blocking | Target; current build is one fixed Playwright fetch |
| Parse | `/v2/parse` multipart and upload-reference flow for PDF, Office documents (`.docx .doc .odt .rtf .xlsx .xls`) and HTML up to 50 MB; no PPTX path exists upstream | Target; absent |
| Discovery and crawl | Map with sitemap/robots and filters; async crawl with depth, path filters, limits, sitemap modes, concurrency and delay; batch scrape with append, status, cancel and errors; webhooks and queue workers | Target; absent |
| Search and extract | Local SearXNG (or DuckDuckGo fallback) search with result scraping; `/v1`/`/v2` extract and LLM scrape formats through local OpenAI-compatible or Ollama endpoints; deep research and llms.txt where kept | Target; absent |
| Browser control | Direct screenshots, PDF, locator actions, keyboard/mouse/touch, dialogs, downloads, frames, JavaScript evaluation, waits, network capture/routing, emulation, cookies/storage and persistent sessions, tracing, video and HAR through Firecrawl's bundled Playwright | Target; absent, though Playwright 1.58.1 supports it locally |
| Artifacts and sessions | Bounded transport of screenshots, PDFs, traces, HAR, video, downloads and session state through spool and host store with byte budgets and screening | Target; absent; spool currently carries JSON only |

A task starts as an agent request to gatehouse `ask`. Gatehouse authenticates the client and forwards a serialized task body over loopback with a `bodyHash` head field. Webmoat validates admission, queues the task per client, forms single-client batches, writes request files to the host spool and starts or demands the container. The container runs the requested Firecrawl capability or browser-control steps inside the container and writes result files to the spool.
Webmoat reads the results, validates hosts and content types, screens every returned byte and artifact, applies caps and calls the configured model only on screened visible text. It builds a short quotation-led record; gatehouse caches it for one read by `result`.

The rebuilt task schema, artifact spool file format, prompt defense rules for binary and document outputs, and gatehouse surface changes require an approved architecture plan before implementation. Until then, the built task JSON fields remain the fetch-only fields defined in `docs/specsheet/02-webmoat.md` and `docs/specsheet/03-gatehouse.md`.

## Network behaviour

The container has no usable resolver. Its runtime `/etc/resolv.conf` lists `127.0.0.1` from the Docker `--dns 127.0.0.1` flag; the image carries no resolver config. Browsers run only with the proxy context pointing at webmoat's egress listener, so host names travel to the listener, which resolves once and connects only to a vetted address. Chromium runs with DNS over HTTPS disabled. A refused host is logged with the requested name.

No TLS interception: the listener tunnels HTTPS after checking the target host name and sees names and byte counts, not page content. The screen runs on returned bytes inside webmoat.

Egress destination policy is per authenticated client, keyed by client id; gatehouse passes the client id unchanged and never sends a host list. One batch holds one client's tasks so the proxy credentials bind the container to that client's list. Built egress limits are ports 80 and 443 and denial of private, loopback, link-local, CGNAT and interface addresses; supporting local or intranet targets and other ports is a target decision that must be explicit and bounded.

No inbound traffic is published from the container, including health ports. webmoat task and control routes are loopback only. Gatehouse MCP is local by default; a remote bind is an agent-facing option, never browser-facing. The project writes no host network state and never elevates.

## Content pipeline and screening

1. The container produces raw provider content per requested capability: rendered HTML, raw text or JSON, markdown, links, images, attributes, document text and binary artifacts.
2. Webmoat validates the result envelope, task id, status, page count, spool caps, requested and final hosts against the client host list, content type and charset.
3. Webmoat runs deterministic prompt injection defense from spec 06 on visible text, hidden text, links and destinations; it never calls a model and never writes the screened object. High severity refuses, medium warns and drops overlapping quotations, low warns; warnings carry rule, class, severity, count and sources, never matched text.
4. Webmoat applies byte budgets and caps, calls the single operator-configured model only on screened visible text within `model.maxInputChars`, verifies quotations against source text and builds `record-v1`.
5. Gatehouse returns the record once. The screened JSON object and page content stay inside webmoat; the agent receives the short record, never raw page bytes.

Target additions must extend the same pipeline to Firecrawl formats and browser artifacts. Binary artifacts, downloaded files, screenshots, PDFs, traces, HAR, video and session state are untrusted data: they pass host validation, size caps and the relevant prompt defense or declared policy before any agent-facing exposure. The rebuild design must specify each artifact's path, cap and screening outcome before implementation.

## Container lifetime and deployment modes

Container lifecycle has one program in charge at a time. In standalone mode webmoat runs the declared container commands itself: one container per batch, started against the single configured image by digest, `webmoat-net` operator-created, no published ports, `container.memoryMiB` required (512 to 16384, installer template 4096), spool mounted `in/` read-only and `out/` writable, tmpfs for runtime files, non-root user and `--cap-drop ALL` with only the required setuid/setgid/kill additions, `--no-new-privileges`, `--read-only`.

In bridged mode the bridge is the only boot process. It starts the relay first and keeps webmoat, gatehouse and the container on demand; gatehouse `idleAfterMs` 900000 is the whole-group idle stop, webmoat has no expiry of its own, and the bridge owns container demand and release. The first web ask arrives on relay lane `bridge:web`; the bridge starts webmoat first, waits for lock phase `ready`, then gatehouse, then answers. Gatehouse has no bridge contact and never calls the bridge. The mode is install state, never a runtime switch.

The built fetch-only container runs one batch of up to `batch.maxTasks` tasks serially. The rebuilt container with the full Firecrawl stack may need more memory and longer startup; its resource envelope, readiness bound and internal supervision are part of the owner-approved architecture plan. The current Compose reference limits are 4 CPU/8G for `api` and 2 CPU/4G for Playwright plus queue services; Firecrawl publishes no verified minimum host size.

## Failure modes and verification

- Missing egress, container start or readiness failure marks the batch `busy` or fails it with a named reason; no unscreened content reaches the model.
- Spool malformed or oversized results produce `failed` with reason `spool` or `oversize`; individual failed pages keep `partial:true`; a task fails only when every page fails.
- An internal screen error completes the task `failed` with reason `screen`; unscreened text is never passed onward.
- No model key yields `failed` with reason `no_model_key`; live proof in `.proof-live` reached the model stage but never produced an answered record.
- Target verification must prove in code and runtime: full local Firecrawl capabilities with no cloud service; Firecrawl's bundled Playwright direct control; genuine Chromium and Firefox sandboxes; artifact caps and screening; egress-only networking; session TTL and crash cleanup; and an answered record end to end.

## Open architecture decisions

The following need owner-approved design before code or further spec changes: full local Firecrawl stack layout inside the one disposable container (single supervised container versus another container topology within the same container boundary); how direct Playwright control is exposed through Firecrawl's bundled Playwright; capability and artifact schemas across gatehouse, webmoat and spool; prompt defense rules for documents, images and artifacts; session storage and TTL; egress port and private-address policy for legitimate local targets; and container memory, CPU and startup limits for the larger stack. These are recorded for decision, not silently assumed.

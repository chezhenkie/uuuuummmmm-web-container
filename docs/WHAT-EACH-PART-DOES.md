# What each part does, in plain words

This document says what each part of the system does and which part does which job. It describes the rebuild target. The built stack only runs the fixed fetch pipeline (ask, screen, model call, record); the longer feature lists below are the destination, not current behaviour.

There are three parts, each with one job:

- **Webmoat**: the host guard. Owns the network exit, the prompt injection defense screen, model keys, records, the spool, the queue and the container's life.
- **Webagent** (called `gatehouse` in the code): the agent's front door. The only piece an AI agent talks to.
- **Container**: one short-lived box per batch, holding Firecrawl and its bundled Playwright. It does the scraping and browsing and holds nothing trusted.

A request always moves the same way:

agent -> webagent -> webmoat -> spool files -> container -> spool files -> webmoat -> webagent -> agent

The container never talks to the agent and never reaches the internet directly.

## Webmoat: the host guard

Webmoat runs on the host beside the agent and is trusted. It does the things that must not happen inside the disposable box.

**Admission, queue and batches.** It checks every request it receives from the agent's door, queues work per client, and groups one client's tasks into a batch. One batch gets one container.

**The spool.** Webmoat owns the folder both sides use to talk. It writes the batch file, the task files and the end marker into `in/`, and reads results and files from `out/`. It validates everything that comes back, rejects missing or oversized or wrong-typed files, counts bytes, computes hashes itself and builds its own trusted manifest. It never trusts a container's own claim about a file.

**The only network exit (egress).** Whatever the container fetches goes out through Webmoat's egress listener. It resolves each hostname once itself, allows only hosts on the client's list, refuses private and loopback addresses, sticks to ports 80 and 443, and never intercepts TLS. A request for a host that is not allowed simply does not leave.

**The ad and malware blocker.** The blocklists (the ad and malware blocker) stop known ad and malware hosts at the same exit.

**The screen (prompt injection defense).** Returned page text and files pass a deterministic check that looks for hidden text and instructions aimed at the model. It is plain rule code, never a model call. The screen also caps how much text is let through. For the rebuild it grows format adapters for markdown, cleaned and raw HTML, links, images and attributes, parsed PDF and Office text, JSON and search results, ARIA and evaluate text, network data and HAR; binary artifacts (screenshots, PDFs, downloads, traces, session state) never enter model input and get their own declared policy.

**Model keys and the model call.** The model key stays on the host, in Webmoat only. After the screen has passed text, Webmoat calls the operator's local model for question-answering and builds the record. How Firecrawl's model-backed scrape formats (json, summary, question, query) reach a local model is decided in Phase 1.7; no key ever enters the container.

**Records and results.** Question-answering produces `record-v1`: the answer, quotations with their sources, warnings. Non-model capabilities produce `result-v1`: capability, status, data, warnings and descriptors of any artifacts. Webmoat builds both; the agent's door only stores and delivers them.

**Artifact, upload and session stores (target).** Screenshots, PDFs, downloads, traces and HAR files land in a Webmoat-owned store outside the agent's door, with caps, TTL, quota and cleanup. Files the agent wants to upload (for parse or a file input) are staged there too, then carried into the container through the spool. Browser session snapshots (cookies, storage) are held host-side, opaque to the agent, and written to the next batch by reference.

**Container life.** In standalone mode Webmoat starts the container against the pinned image digest for a batch, watches its health, reads its exit code, stops or expires it, and sweeps the spool afterwards.

**Control, status and CLI.** Existing operator surface: config, status, locks, the control endpoint, and bridged mode for another supervisor.

What Webmoat does not do: browse pages, run browsers, run Firecrawl jobs or keep page content in the agent-facing metadata. That is the container's work.

## Webagent (gatehouse): the agent's front door

This is the piece the AI agent actually talks to. In the repository it is called `gatehouse`.

**Entry and identity.** A single MCP endpoint at `/mcp`, guarded by per-client bearer tokens. There is also a stdio shim for local clients. Clients can be required to carry a valid traffic hash (`bodyHash`) on every request.

**Tools.** Today: `ask` (question plus 1 to 5 URLs) and `result` (fetch a finished record once). The rebuild adds a structured capability surface for non-model work: the recommended set is `capability` (a discriminated request for any scrape, map, crawl, batch, search or parser job), `cancel`, and `artifact` (bounded retrieval of a screenshot, PDF, download, trace and so on). The exact tool list is settled in Phase 1.5.

**Task records and delivery.** It keeps task metadata only: task id, client, state, timestamps, artifact descriptors and counts. Never the query, page content, URLs, quotes or bytes. Finished results sit in a read-once cache until the agent collects them, then they are gone or expire.

**Forwarding.** It passes each task to Webmoat over loopback, with the traffic hash that proves the request was not altered, and receives the final record or result back.

**Limits.** It applies admission limits and quotas and rejects anything malformed before Webmoat sees it.

What the agent's door does not do: screening, model calls, network access, container work or storing page content. Its job is to be the narrow, checked doorway between the agent and the guard.

## Container: Firecrawl and Playwright

The container is a disposable worker: started for a batch, destroyed when the batch ends. The root filesystem is read-only, it runs as a non-root user with capabilities dropped, its scratch space is in-memory tmpfs, nothing is published on a host port, and it holds no agent, key, credential, screening code or record. Only spool files come in and out.

Inside, a supervisor (`s6-overlay`) keeps everything running: it starts the databases and brokers first, then Firecrawl and the browser services, reports readiness, restarts a crashed service, and stops things in order on shutdown.

### Firecrawl: the local scraping platform

Firecrawl runs as its API plus background workers, with the supporting services it needs beside it.

**Scrape.** Fetch a page and return it in a chosen form. Engines: a real browser (`playwright`), plain HTTP (`fetch`), text PDF (`pdf`), and Office documents (`document`). Formats: markdown (default), cleaned HTML, raw HTML, links, images, attributes, and the model-backed formats json, summary, question and query through a local model endpoint. Options cover main-content-only trimming, tag include/exclude, `waitFor`, timeouts, headers and cookies, fast mode and ad blocking.

**Parse.** Read an uploaded document: `POST /v2/parse` with a multipart upload for HTML, PDF, DOCX, DOC, ODT, RTF, XLSX and XLS up to 50 MB. (PPTX is not supported.)

**Map.** Discover a site's URLs from its sitemap, robots.txt and link graph, with domain, path, query and limit options.

**Crawl.** Crawl a site asynchronously with include and exclude paths, depth and page limits, domain and subdomain switches, sitemap modes, deduplication, delay and concurrency; check status, read errors, cancel, preview parameters.

**Batch scrape.** Scrape a list of URLs as one asynchronous job, with append, concurrency, status, errors and cancel.

**Search.** Local web search through SearXNG inside the container (the DuckDuckGo page-scrape fallback stays as a backup), with language, country, category and domain filters, and optional scraping of the results. Image and news search use SearXNG's image and news categories, with direct Playwright browser control as the fallback when results are empty or a page needs interaction (owner decision 2026-12-30, recorded in the architecture plan).

**The services beside it.** PostgreSQL 17 with `pg_cron` and the NuQ schema is the job queue. Redis holds crawl progress, rate limits and BullMQ job state. RabbitMQ is the message broker for Firecrawl job notifications. SearXNG provides web, image and news search. Workers: `api` answers requests; five `nuq-worker` processes run crawl, batch and search jobs; `nuq-prefetch-worker` prepares queued URLs; `nuq-reconciler-worker` recovers jobs left by a crash; `queue-worker` runs the BullMQ worker process.

Not in the container: cloud Firecrawl engines, cloud browser or agent services, cloud search, OCR services and hosted extraction. Also excluded: extract, deep research, llms.txt, webhooks and monitors; upstream removed the first three from the newest Firecrawl tag (`v2.11.987`), job completion comes back through the spool and MCP `result`, and monitors need outside services.

### Playwright: the bundled browser driver

Playwright ships inside Firecrawl, as the browser driver for its `playwright` scrape engine and as the thing that gives agents direct browser control. It is not a separate product.

**Two browser services.** One for ungoogled Chromium on port 3000 and one for Firefox on port 3001, each with a `/health` endpoint. Firecrawl's scraper calls them for rendered pages. Our patch adds a bounded set of internal control routes on the same services, so direct browser work goes through the same bundled Playwright.

**What direct control covers.**

- Screenshots: page or element, full page, clip, mask, PNG or JPEG quality; PDF from Chromium (Firefox returns a named unsupported error).
- Locators and readers: CSS, role, text, label, placeholder, alt, title, test id, XPath; frames; state and value checks; ARIA snapshots.
- Interaction: click, double click, hover, tap, check, fill, clear, press, type, select, upload, drag, scroll, keyboard, mouse, touch.
- Page events: dialogs accept and dismiss, downloads saved as artifacts, file choosers, popups and tabs, frames and workers.
- JavaScript and time: evaluate, init scripts, bindings, clock control.
- Waits and navigation: wait for selector, function, URL, load state, request or response; back, forward, reload.
- Network: request, response, web socket events; route, abort, fulfil and fallback; HAR record and replay; API request context.
- Emulation: viewport, device, locale, timezone, geolocation, permissions, colour scheme, offline mode, headers, HTTP credentials, certificates, service workers.
- Sessions and state: cookies, storage state export and import, multiple isolated contexts, persistent context; host-held session snapshots between batches.
- Tracing and coverage: Playwright traces with screenshots and DOM snapshots, Chromium-only JS and CSS coverage, bounded internal CDP helpers.

Excluded: video recording and Firecrawl's audio and video formats, and WebKit.

**The entrypoint.** A small dispatcher inside the container reads each request file from the spool, calls Firecrawl's API or the Playwright control routes on loopback, writes result files and artifacts as `.part` then renames them, and keeps a heartbeat every two seconds. When the host writes the end marker it exits cleanly.

What the container does not do: hold model keys or client tokens, screen content, call the model, write records, publish ports or keep anything after it is removed.

## At a glance: which part does what

| Feature | Part |
|---|---|
| Agent login, tokens, MCP tools, task metadata, result delivery | Webagent (gatehouse) |
| Request validation, queue, batches, container lifecycle | Webmoat |
| Spool files and trusted manifest | Webmoat owns and validates; the container writes results into `out/` |
| Network exit, allowed hosts, ad and malware blocker | Webmoat egress |
| Prompt injection defense (the screen), caps | Webmoat |
| Model keys and the model call | Webmoat |
| Records (`record-v1`) and non-model results (`result-v1`) | Webmoat builds; Webagent delivers |
| Artifact store, upload staging, session snapshots | Webmoat |
| Scrape, parse, map, crawl, batch, search | Container: Firecrawl and SearXNG |
| Screenshots, PDF, clicks, typing, sessions, network capture, traces | Container: bundled Playwright control routes |
| Job queue, cache, message queue, search engine | Container services: PostgreSQL, Redis, RabbitMQ, SearXNG |
| Start order, readiness, restart, stop order | Container supervisor (s6-overlay) |

## The line between them

The container is treated as untrusted and disposable. It never holds a model key, client token, credential, screening code or record. Everything it returns is validated, screened and recorded on the host before an agent or a model sees it. Everything it fetches leaves through Webmoat's egress listener. Nothing from outside can call into the container because no port is published.

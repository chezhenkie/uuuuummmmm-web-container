# Firecrawl local feature inventory

All code references are at tag `v2.11.162` (`https://github.com/firecrawl/firecrawl/blob/v2.11.162/<path>`); docs references are at `https://docs.firecrawl.dev/features/<name>` unless stated. Markers: **LOCAL** works in the Compose stack without external services; **LOCAL+LLM** needs a local OpenAI-compatible endpoint or Ollama; **LOCAL+SEARCH** needs a local SearXNG or the DuckDuckGo fallback; **HOSTED** needs Fire-engine or an unshipped service; **ABSENT** endpoint code exists but fails or warns without an unshipped service.

## Corrections to earlier project claims

The earlier claim that screenshots and actions were "not missing local capabilities" was wrong. `apps/api/src/scraper/scrapeURL/engines/index.ts` marks the `playwright` and `fetch` engines with `actions:false`, `screenshot:false`, `mobile:false`, `location:false` and `branding:false`. Actions without a capable engine return HTTP 400 `SCRAPE_ACTIONS_NOT_SUPPORTED` ("Actions require Fire Engine (fire-engine) to be enabled"). Screenshot or branding requests select no engine or raise a branding-not-supported error. The shipped Playwright service itself exposes only `GET /health` and `POST /scrape`, and its body accepts only `url`, `wait_after_load`, `timeout`, `headers`,
`check_selector` and `skip_tls_verification`. The scraper never sends `check_selector` or mobile flags to it.

The docs page `features/parse` advertises PowerPoint "and more", but code supports only `.html .htm .xhtml .pdf .docx .doc .odt .rtf .xlsx .xls`; there is no PPTX path.

## Stack and local-only boundaries

Compose runs `api`, `playwright-service`, `redis`, `rabbitmq`, `nuq-postgres` and optional `foundationdb`. Queues are NuQ on Postgres (default), BullMQ on Redis for deep research and llms.txt, RabbitMQ for extract jobs and NuQ notifications. Auth is bypassed with `USE_DB_AUTHENTICATION=false`. Markdown, HTML, document and PDF native crates are built into the API image (`@mendable/firecrawl-rs`, `libhtml-to-markdown.so`). Full service detail and environment variables are in [01-firecrawl-local-stack.md](01-firecrawl-local-stack.md).

## Scrape: endpoints, engines and options

`/v1/scrape` and `/v2/scrape` share `scrapeURL`; v1 adds `jsonOptions`/`extract`, `changeTrackingOptions`, deprecated `geolocation` and `parsePDF`. Schema lives in `apps/api/src/controllers/v2/types.ts`.

| Engine | Status | Notes |
|---|---|---|
| `fetch` | LOCAL | Plain HTTP with undici; `skipTlsVerification`, `useFastMode`, local PDF and document detection. No browser JavaScript. |
| `playwright` | LOCAL | Calls `playwright-service:3000/scrape`; JavaScript rendering, `waitFor`, `headers` including `Cookie` seeded into the cookie jar, `timeout`, `skipTlsVerification`; unconditional ad-domain blocking; basic env proxy. |
| `pdf` | LOCAL, hosted extras | Rust `processPdf`/`detectPdf` when `PDF_RUST_EXTRACT_ENABLE` is set, fallback `pdf-parse`; parsers `pdf`, `{type:"pdf",maxPages,mode:"fast"|"auto"|"ocr"}`. RunPod MinerU, FirePDF and MinerU hosted options need external vars. |
| `document` | LOCAL | `.docx .doc .odt .rtf .xlsx .xls` through `@mendable/firecrawl-rs` `DocumentConverter`. |
| `fire-engine;chrome-cdp`, `tlsclient`, stealth | HOSTED | Registered only when `FIRE_ENGINE_BETA_URL` is set; source of actions, live screenshots, mobile, location, proxy stealth and branding. |
| `index` | HOSTED-equivalent | Needs `INDEX_DATABASE_URL` and GCS bucket; serves cache, cached screenshots, `maxAge`, `minAge`, `storeInCache`, `lockdown`. `lockdown:true` without index returns 404 `SCRAPE_LOCKDOWN_CACHE_MISS`. |
| `exchange`, `wikipedia`, `x-twitter` | HOSTED/external | Need `FIRE_EXCHANGE_URL` plus team flag, or Wikipedia/Twitter credentials. |

Formats and options:

- LOCAL formats: `markdown`, `html`, `rawHtml`, `links`, `images`, `attributes`; `onlyMainContent`, `onlyCleanContent`, `includeTags`, `excludeTags`, `removeBase64Images`; `headers`, `waitFor` (at most 60 s and at most half of `timeout`), `timeout`, `skipTlsVerification`, `fastMode`, `blockAds` default true (`blockAds:false` is unsupported by Playwright and fetch).
- LOCAL+LLM formats: `json` (schema or prompt), `summary`, `question`, `query` freeform. `llmExtract.ts` hardcodes provider `"openai"` with `OPENAI_API_KEY`, `OPENAI_BASE_URL` and `MODEL_NAME`; native Ollama works where provider is omitted.
- External or hosted formats: `highlights` and `query` mode `directQuote` need Fireworks; freeform query chain tries Google Gemini first, then OpenAI or a local OpenAI-compatible endpoint; `deterministicJson` needs `CODE_SANDBOX_URL` and a main DB table; `changeTracking` needs main Postgres RPC and GCS snapshots; `screenshot`, `branding`, `product`, `menu`, `audio` and `video` need Fire-engine or unshipped services; `redactPII` needs `FIRE_PRIVACY_URL`.
- `mobile`, `location`, `actions`, `screenshot`, `branding` and stealth or enhanced proxy are hosted or need Fire-engine; `actions` schema exists in types and lists wait, click, screenshot, write, press, scroll, scrape, executeJavascript and pdf, but none runs locally.
- `profiles`, `maxAge`, `minAge`, `storeInCache` and cache lockdown depend on index storage; `useMock`, `FORCED_ENGINE_DOMAINS`, `DISABLE_BLOCKLIST`, `REMOVE_BASE64_IMAGES` default true are utility flags.

The `playwright-service-ts` service accepts `headers`, `check_selector` and `skip_tls_verification`, but the API never forwards `check_selector`; the raw service can wait for a selector if called directly.

## Parse

`POST /v2/parse` is a synchronous multipart endpoint (`file` plus optional `options` JSON) or JSON with a signed `uploadRef`. Maximum file size is 50 MB (`multer` limit). Kind detection covers PDF, Office documents (`.docx .doc .odt .rtf .xlsx .xls`) and HTML (`.html .htm .xhtml`); no PPTX path exists.

Parse forces local engines (`fetch`, `pdf`, `document`) and runs the normal scrape transformers, so output formats match scrape formats. It forbids `actions`, `screenshot`, `branding`, `changeTracking`, `waitFor`, `location`, `mobile` and non-basic proxy.

The upload-reference flow uses `POST /v2/parse/upload-url`, which returns a signed HMAC `uploadRef` valid 10 minutes; `PARSE_UPLOAD_REF_SECRET` is mandatory. The local driver uses an in-memory map allowed only when `ENV` is `local`, `development` or `test`; the other driver is GCS (`GCS_PARSE_UPLOAD_BUCKET_NAME`). `PUT /v2/parse/upload/:uploadId` serves the local driver. A Redis per-team unparsed limit of 10 per 24 hours applies in the upstream code.

## Map, crawl, batch scrape and preview

Map uses local sitemap, robots.txt and link graph discovery (`lib/map-utils.ts`). Search-based map results need Fire-engine (`fireEngineMap` returns `[]` otherwise) and index results need `INDEX_DATABASE_URL` (inert locally). Map `search` degrades to local cosine ranking over sitemap results.

Crawl is LOCAL with full options in `controllers/v2/types.ts`: `includePaths`, `excludePaths`, `maxDiscoveryDepth`, `limit`, `crawlEntireDomain`, `allowExternalLinks`, `allowSubdomains`, `ignoreRobotsTxt`, `robotsUserAgent`, `sitemap` (`skip|include|only`), `deduplicateSimilarURLs`, `ignoreQueryParameters`, `regexOnFullURL`, `delay`, `scrapeOptions`, `webhook`, `maxConcurrency` and `prompt`. `prompt` calls an LLM to generate crawler options (LOCAL+LLM). Crawl and batch scrape are NuQ grouped jobs with local status, errors, cancel, ongoing and WebSocket status endpoints.

Batch scrape reuses the same queue: list scraping, append, invalid URL filtering, concurrency, cancel, status and error endpoints.

## Search

`/v1/search` and `/v2/search` try in order: Fire-engine (HOSTED, needed for images, news, highlights and extra sources), SearXNG (`SEARXNG_ENDPOINT`, `SEARXNG_ENGINES`, `SEARXNG_CATEGORIES`; web only), then DuckDuckGo HTML scraping (web only, external site and anti-bot fragile), else empty result.

Local schema: `query`, `limit` up to 100, `tbs`, `filter`, `sources` (`web`, `images`, `news`), `categories` (`github`, `research`, `pdf`, `developer`), `includeDomains`, `excludeDomains`, `lang`, `country`, `location`, `timeout`, `scrapeOptions`. The github, research and pdf categories append `site:` filters and work on SearXNG or DuckDuckGo; the developer category calls `RESEARCH_PROXY_URL/v2/code/search` and returns `[]` when unset. Result scraping runs the same NuQ scrape pipeline. Search highlights need index DB, GCS and `HIGHLIGHT_MODEL_URL`.

## Extract, deep research and llms.txt

`/v1/extract` and `/v2/extract` are LOCAL+LLM+SEARCH. Both enqueue through RabbitMQ `extract.jobs`; the extract worker runs `performExtraction_F0` in `services/extract-worker.ts`. Inputs: `urls` up to 10, `prompt`, `systemPrompt`, `schema`, `limit`, `ignoreSitemap`, `includeSubdomains`, `allowExternalLinks`, `enableWebSearch`, `scrapeOptions`, `showSources`, `webhook`, `timeout` and `agent` model hint. If `urls` is omitted it calls local `search()` first. Default model `getModel("gpt-4o-mini")` honours `OLLAMA_BASE_URL` and `MODEL_NAME`, else OpenAI-compatible env vars in `lib/generic-ai.ts` and `lib/extract/fire-0/llmExtract-f0.ts`. State lives in Redis; zero-data-retention is excluded.

`/v2/agent` is hosted/absent: it proxies to `EXTRACT_V3_BETA_URL/internal/extracts` and throws "Agent beta is not enabled." when unset. `/v1/deep-research` is LOCAL+LLM+SEARCH in code (BullMQ queue, iterative local search and scrape, LLM through the default provider). `/v1/llmstxt` is LOCAL+LLM (BullMQ job, local scrape with `generateCompletions`, optional Supabase cache). `/v1/fireclaw` is a credits game endpoint, not scraping.

## Webhooks, workers and operational features

Webhooks are LOCAL: per-request or `SELF_HOSTED_WEBHOOK_URL` with a `JOB_ID` placeholder; HMAC header `X-Firecrawl-Signature` with `SELF_HOSTED_WEBHOOK_HMAC_SECRET`; `ALLOW_LOCAL_WEBHOOKS` permits private IP destinations; `DISABLE_WEBHOOK_DELIVERY` disables delivery; `WEBHOOK_USE_RABBITMQ` plus `NUQ_RABBITMQ_URL` queues delivery. Events include `crawl.*`, `batch_scrape.*`, `extract.*` and `monitor.*`.

Queues and workers are LOCAL: NuQ Postgres default, RabbitMQ notifications optional, Redis for crawl state and rate limits, FoundationDB experimental. `NUQ_RABBITMQ_URL` is required by the extract queue; NuQ URLs derive from `POSTGRES_*` or `NUQ_DATABASE_URL`.

Monitors exist in code but are default-disabled: endpoints `/v2/monitor*` exist, while the scheduler starts only when `USE_DB_AUTHENTICATION && !DISABLE_MONITORING` (`services/queue-worker.ts`). Monitor tables live in the main application schema, not in `nuq.sql`; email needs Resend, Slack needs OAuth, and `judgeChange` hardcodes Google Gemini. Change tracking needs the main DB RPC and GCS.

Other locally available surfaces: `POST /v2/crawl/params-preview` (LOCAL+LLM), `/v2/scrape/:jobId`, `/v2/crawl/:jobId` WebSocket, `/v2/crawl/ongoing`, `/v2/crawl/active`, `/v2/concurrency-check`, `/v2/team/queue-status`, credit or token usage (billing inert under auth bypass), `/v2/feedback`, `/v2/search/:jobId/feedback`, `/v2/keyless/eligibility` (secret gated), optional Spy/Google Web Risk threat protection, SIEM/Slack endpoints, `useMock` fixtures and `FORCED_ENGINE_DOMAINS`.

## Hosted-only browser and session surfaces

`/v2/browser` and `/v2/interact` return 503 "BROWSER_SERVICE_URL is missing" unless an unshipped Browser service is configured with `BROWSER_SERVICE_URL` and `BROWSER_SERVICE_API_KEY`. `/v2/scrape/:jobId/interact` returns 501 unless `USE_DB_AUTHENTICATION===true`, then also needs `BROWSER_SERVICE_URL`; prompt mode uses a cloud Gemini model. Branding, live screenshots and actions run only through Fire-engine. Screenshots cached through the index are the only screenshot path outside Fire-engine.

## Practical local set

Inside the Compose stack with no hosted extras, a full local Firecrawl provides: scrape through fetch, Playwright, PDF and document engines; markdown, html, rawHtml, links, images and attributes formats; LLM formats via local OpenAI-compatible endpoint; JSON extraction; `/v2/parse` with upload refs; map, crawl and batch with sitemap and robots; SearXNG or DuckDuckGo search with result scraping; LLM extract via Ollama or OpenAI-compatible; RabbitMQ, NuQ and Redis workers; webhooks; params preview; llms.txt; deep research.

Missing by design from Firecrawl's local stack and requiring Fire-engine or unshipped services: actions, live screenshots, branding, mobile/location/stealth proxy, index cache and lockdown, change tracking, search highlights, developer search category, monitors by default, agent, browser/interact, audio/video/product/menu formats, deterministicJson code sandbox and PII redaction. Those browser-control gaps are filled through Firecrawl's bundled Playwright, not by calling Firecrawl cloud. See [03-firecrawl-playwright.md](03-firecrawl-playwright.md).

## Sources

- `https://github.com/firecrawl/firecrawl/blob/v2.11.162/docker-compose.yaml`
- `https://github.com/firecrawl/firecrawl/tree/v2.11.162/apps/api/src/scraper/scrapeURL`
- `https://github.com/firecrawl/firecrawl/blob/v2.11.162/apps/api/src/controllers/v2/types.ts`
- `https://github.com/firecrawl/firecrawl/blob/v2.11.162/apps/api/src/controllers/v2/parse.ts`
- `https://github.com/firecrawl/firecrawl/blob/v2.11.162/apps/api/src/controllers/v2/parse-upload.ts`
- `https://github.com/firecrawl/firecrawl/blob/v2.11.162/apps/api/src/search/v2/index.ts`
- `https://github.com/firecrawl/firecrawl/blob/v2.11.162/apps/api/src/services/extract-worker.ts`
- `https://github.com/firecrawl/firecrawl/blob/v2.11.162/apps/api/src/services/queue-worker.ts`
- `https://docs.firecrawl.dev/contributing/self-host`
- `https://docs.firecrawl.dev/features/scrape`
- `https://docs.firecrawl.dev/features/parse`
- `https://docs.firecrawl.dev/features/crawl`
- `https://docs.firecrawl.dev/features/search`
- `https://docs.firecrawl.dev/features/llm-extract`

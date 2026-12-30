# 10-searxng.md - SearXNG specification

## 1. Status and purpose

Target: SearXNG runs inside the single disposable container as the local metasearch service, supervised by s6-overlay as a longrun on `127.0.0.1:8888`, and provides web, image and news search for the product. Bundled Playwright direct browser control is the browser layer and the fallback path when search results are empty or a task needs interaction.

Built: absent. The current image is the fetch-only build and holds no SearXNG service, settings file, pin or s6 definition. Upstream facts, API details, configuration reference and build evidence live in [../searxng-info/README.md](../searxng-info/README.md).

Authority: placement, envelope, service name, port, settings profile baseline and readiness rule come from the G1.1, G1.2 and G1.3 records in [REBUILD-ARCHITECTURE-PLAN.md](../../REBUILD-ARCHITECTURE-PLAN.md). Values marked open in section 9 are settled in the matching plan step before implementation. Where this part marks a feature Target or Absent, it is required for the rebuilt product and is not yet built.

## 2. Role and boundaries

- SearXNG is the local metasearch backend for Firecrawl: Firecrawl calls `SEARXNG_ENDPOINT=http://127.0.0.1:8888` with `GET /search?format=json`. It returns merged, normalised results from many external search engines through one local endpoint, with no search API key or paid search account.
- Image and news search (owner decision 2026-12-30, recorded in the architecture plan direction and step 1.7): SearXNG categories `images` and `news` are the primary path. When SearXNG returns no usable results or the task needs opening, clicking or reading a live page, bundled Playwright direct browser control (spec 05) is the fallback and escalation path.
- Firecrawl's own `/v1/search` and `/v2/search` path uses SearXNG for web results; its `sources` image/news path needs hosted Fire-engine (the SearXNG provider ignores the result type and returns web results only) and its `developer` category needs `RESEARCH_PROXY_URL` (returning an empty list when unset). These are gaps in Firecrawl's local API caused by missing hosted backends; the capability bridge maps unsupported requests to a named local gate, and the product reaches image and news results through SearXNG categories and Playwright, never through Fire-engine or another hosted service.
- SearXNG is not a crawler or index: it stores no index and opens no result page. Every query still goes to external search engines, through webmoat egress. Result scraping stays in Firecrawl's scrape pipeline; all returned text passes host-side validation and prompt injection defense before model input or agent delivery.
- The DuckDuckGo HTML scrape fallback inside Firecrawl stays Firecrawl's backup and is not replaced by SearXNG.
- Out of scope for SearXNG: public-instance features, bot limiter, its own Valkey or Redis database, image proxy, Tor proxy, public-facing themes and preferences, hosted Fire-engine search and highlights, the `developer` category, engines that need API keys or external accounts, and any direct external service other than the configured search engines.

## 3. Placement and lifecycle

- One disposable container per batch under s6-overlay, alongside Firecrawl's local stack and the Playwright services. No published ports and no host local-target rule are opened for search.
- Service definition: `container/s6/searxng`, type longrun, listening only on `127.0.0.1:8888`. It depends on `prepare` only; it needs no PostgreSQL, Redis or RabbitMQ dependency.
- Startup: SearXNG starts in parallel with the Playwright services after `prepare`. A `searxng-ready` gate polls readiness with a 45 s bound; failure or timeout writes exit code 3 and halts the container. The root `ready` oneshot writes `/run/webmoat/ready` only after every gate passes; the entrypoint starts after `ready`.
- Readiness probe: `GET http://127.0.0.1:8888/healthz` returns 200 `OK` (route present at the research pin and exempt from the limiter; re-verified at the implementation pin in Phase 4.1). The probe unsets proxy variables and uses `--noproxy '*'` so loopback checks never leave the container.
- Healthy container health: the `searxng` check is part of the single healthcheck alongside the heartbeat, PostgreSQL, Redis, RabbitMQ, Firecrawl API and workers, and both Playwright services. Docker asks every 5 s with a 180 s start period; an unhealthy container after start fails the batch and is retried once on a fresh container.
- Crash policy: after healthy, an s6 crash of SearXNG restarts it in place as an application-tier service. A crash of PostgreSQL, Redis or RabbitMQ still ends the container with exit code 3.
- Graceful stop order: entrypoint, Firecrawl workers, Firecrawl API, Playwright Chromium and Firefox, SearXNG, RabbitMQ, Redis, PostgreSQL, then `finish` halts (reverse s6 ordering; verified in Phase 4.1).
- Envelope: SearXNG's non-tmpfs memory ceiling is estimated at 192 MiB inside the 10240 MiB container envelope; `/var/cache/searxng` is tmpfs `rw,noexec,nosuid,nodev,size=32m`. Estimates are measured and calibrated in Phase 4.1; a cgroup OOM fails the batch.

## 4. Configuration profile

The image bakes the base profile `/etc/searxng/settings.yml`; the root filesystem is read-only at runtime and only tmpfs paths and the spool mounts are writable. Per-batch egress credentials (`batch` and the batch tag from `/run/proxy.env`) and the per-container `server.secret_key` cannot live in a tracked or baked file: the 1.7-approved startup mechanism supplies them at container start, for example a runtime effective settings file in tmpfs with mode 0600 merged from the base profile plus `outgoing.proxies` and selected with `SEARXNG_SETTINGS_PATH`, or another proven mechanism. The proxy tag and secret never appear in logs or committed files. Required values from the G1.3 record:

| Setting | Target value | Reason |
|---|---|---|
| `GRANIAN_HOST` | `127.0.0.1` | Production WSGI server bind; Granian owns the socket |
| `GRANIAN_PORT` | `8888` | Loopback service port matching `SEARXNG_ENDPOINT` and the readiness probe |
| `GRANIAN_INTERFACE` | `wsgi` | Serves `searx.webapp:app` |
| `GRANIAN_WEBSOCKETS` | `false` | No websocket surface |
| `GRANIAN_BLOCKING_THREADS` | `4` | Upstream container value; worker count stays at the default 1 |
| `server.port` / `server.bind_address` | `8888` / `127.0.0.1` | Reference values for the Flask dev server only; Granian does not read them |
| `server.limiter` | `false` | Loopback single-consumer instance; no Valkey |
| `valkey` / `redis` | unset; `valkey.url: false` | SearXNG keeps no database; the container Redis on 6379 belongs to Firecrawl |
| `server.public_instance` | `false` | No public-instance features or link tokens |
| `server.image_proxy` | `false` | No image proxying through SearXNG |
| `search.formats` | `[html, json]` | Firecrawl calls `/search?format=json`; no environment override exists, so it must be baked in settings |
| `search.favicon_resolver` | `""` | No external favicon lookups; favicon cache stays unused |
| `general.debug` | `false` | No debug reloader or debugger in production |
| `outgoing.proxies` | `all://` entries pointing at the webmoat egress listener, in the effective settings | Every engine request leaves through webmoat; no direct egress and no environment override; credentials come from the batch at start |

Additional requirements settled in step 1.7 before implementation:

- `search.autocomplete` is set empty (`""`, off); the upstream default `duckduckgo` backend makes extra external calls the product does not need. The choice is confirmed in 1.7.
- `search.safe_search` and `search.default_lang` policy and the exact enabled engine set are recorded in 1.7. Enabled engines cover general web, images and news categories; engines that require API keys or accounts are disabled. Upstream enables six image engines and six news engines by default; the final set is checked at the implementation pin.
- `server.secret_key` is never stored in the baked base file: a real per-container local value is supplied at runtime (for example through `SEARXNG_SECRET` or the 1.7-approved runtime settings mechanism) because upstream production exits while it remains the placeholder `ultrasecretkey`. The runtime source and lifecycle are recorded in 1.7 and it is never a credential to an external service.
- `outgoing.proxies` is the only proxy hook SearXNG network code reads (no verified proxy environment override). Proxy entries, timeouts and retry values are recorded in 1.7 and verified in 4.1, including that search-engine host names reach the webmoat egress listener unresolved and whether curl_cffi or libcurl honors proxy environment variables under the no-resolver egress. If per-batch proxy values from `/run/proxy.env` are passed through a runtime settings file, the 1.7-approved startup mechanism writes effective settings on tmpfs at mode 0600 and sets `SEARXNG_SETTINGS_PATH`; the batch tag never appears in logs or tracked files.
- Plugins: the plugin set is limited to local-only plugins in 1.7. Plugins that make their own external calls or expose container details are disabled, including `time_zone`, `tor_check` and `self_info`; the remaining plugin answers and rewrites are recorded before code.
- Metrics and logging: `general.enable_metrics` and `general.open_metrics` are decided in 1.7; any metrics stay loopback-only and any `/metrics` password is a local value never tracked. Upstream logs to stderr at WARNING by default and s6 captures both streams; the log level and capture rule are recorded in 4.1. This corrects the 1.3 record wording "log to stdout".
- Granian runs one worker with 4 blocking threads per upstream guidance; measured memory and log handling are recorded in 4.1. The SQLite search caches default to `/tmp`; the cache location (`TMPDIR=/var/cache/searxng` or the existing `/tmp` tmpfs) is recorded in 4.1.
- `server.base_url` / `general.instance_name` and `general.contact_url` are not user-facing here; values are recorded in 1.7 with no external link invented.
- No external telemetry, no user preferences store, no favicon fetching for the API path, and no engines exchange or external engine sources.

## 5. API and use

- SearXNG listens on loopback only. The container entrypoint and Firecrawl API and workers reach it at `http://127.0.0.1:8888`; nothing host-side or agent-side connects to SearXNG directly. No auth is added at SearXNG because the loopback boundary and the one-way spool are the boundary; no web-initiated ingress exists.
- Endpoints used: `GET` and `POST` `/search` and `/`. POST bodies are form-urlencoded, not JSON. Parameters: `q` (required), `categories`, `engines`, `language`, `pageno`, `time_range`, `safesearch` and `format=json`. `format` must be listed in `search.formats` or the response is 403. The JSON output returns `query`, `results`, `answers`, `corrections`, `infoboxes`, `suggestions` and `unresponsive_engines`. Web results carry `url`, `title`, `content`, `engine`, `engines`, `parsed_url`, `template`, `positions`, `score` and `category`; image results add `img_src`, `thumbnail_src`, `resolution`, `img_format`, `source` and `formats`; news results add `publishedDate` and `pubdate` where the engine supplies them. Result titles are capped at 200 characters and `content` at 1200 characters in upstream code. Engine failures are reported in `unresponsive_engines`: SSL errors, request timeouts, other request exceptions, CAPTCHA, access-denied and too-many-requests errors suspend an engine in memory for the configured `search.suspended_times`, `search.ban_time_on_fail` and `search.max_ban_time_on_fail` values; a search thread still running when the wait ends is reported as `timeout` without suspension, and other errors are reported without suspension. `search.safe_search` and suspension values stay at safe defaults unless recorded in 1.7. Query tokens: `!name` and category bangs select engines or categories, `:lang` sets language and `<N` sets a per-query timeout; `site:`, `filetype:`, `intitle:`, quotes and `OR` are passed to engines unchanged. External bang redirects (`!!bang`) and the first-result redirect (`!!`) are not exposed by the capability surface (1.5/1.7).
- Web search path: Firecrawl `/v2/search` calls SearXNG at `SEARXNG_ENDPOINT` with `q`, `language`, `engines`, `categories`, `pageno` and `format=json`; its SearXNG provider maps only `url`, `title` and `content` into web results (20 per page; `v2.11.987` adds `safesearch=2` when safe search is true) and ignores other result fields. Result scraping runs through Firecrawl's NuQ scrape pipeline. Through the project capability bridge (plan 1.5 and 4.2), results return through the spool as a `result-v1` payload with artifact descriptors where applicable; host validation, caps and prompt injection defense run before agent or model exposure.
- Image and news path: category queries (`categories=images`, `categories=news`) are the primary route. Firecrawl's own SearXNG provider sends `SEARXNG_ENGINES` and `SEARXNG_CATEGORIES` as global values on every search and ignores the result type, so it cannot provide images or news; the product uses a dedicated SearXNG capability query or an extended search field chosen in 1.5 and reads the structured image and news fields directly. Result metadata (titles, URLs, image and thumbnail URLs, snippets, dates) is untrusted text and follows the same host validation, cap and prompt defense rules as search results. Image and thumbnail URLs are references only; fetching an image uses the approved scrape or browser path and its policy. When results are empty or a live page is needed, the task uses bundled Playwright control routes; the temporary failure of SearXNG does not remove browser access.
- Search results are treated as a distinct content type for the prompt injection defense matrix in 1.7, together with the JSON output, URLs and metadata fields.
- Query scope: task-level request fields and bounds (limit, time range, language, categories, result count) are defined in 1.5 and applied by the capability bridge; they are not passed through unbounded.

## 6. Build and packaging

- Built from pinned upstream source inside the image build: source tarball URL and SHA256, commit, and Python dependencies pinned in `container/build.lock`; SearXNG is added to the Containerfile as a source build stage or installed package. The research pin in `docs/searxng-info/` is commit `66aa12c6f5fa1a76d4be1918c6c1cd296f18a749` (2026-12-29); the implementation pin is recorded in `build.lock` and in this section during Phase 4.1. The upstream project is rolling with no release tags; pinning is by commit and tarball hash. Upstream requirements use exact `==` pins but ship no hashes, so a generated hashed dependency lock is pinned for our build. Python must be 3.10 or newer (upstream tests 3.11 to 3.14). `searx/version_frozen.py` is generated at build and `/config` reports the version, which the container proof records.
- Runtime layout: private Python virtual environment built in our image from the pinned source and a generated hashed dependency lock (upstream requirements ship exact pins but no hashes); Granian `searx.webapp:app` with one worker and 4 blocking threads on `127.0.0.1:8888`; base config baked at `/etc/searxng/settings.yml` with no secret, and the runtime secret and, where the 1.7 mechanism chooses it, per-batch proxy credentials supplied through effective settings selected by `SEARXNG_SETTINGS_PATH`; SQLite search caches in a writable tmpfs (`/tmp` by default or `TMPDIR=/var/cache/searxng`, decided in 4.1); `/var/cache/searxng` tmpfs remains the declared cache area; prebuilt static assets and committed translation files (`messages.mo`) in the image, with no asset or translation compile step; logs to stderr at WARNING by default, captured by s6. The container runs as non-root uid 10001, which needs a passwd entry because upstream code looks up its uid, and can read code and config while writing only tmp files and cache paths.
- No workflow depends on the official `searxng/searxng` image at runtime; the official image's port 8080 and Compose/Valkey layout are upstream packaging, not project requirements.
- Build and digest: GitHub Actions build workflow only, two-build digest check, then update the pinned digest in `webstack-definition`, smoke defaults, `container/README.md` and this spec. No local Docker builds, pulls or loads.
- The planned inputs are: `container/s6/searxng/run`, `container/searxng/settings.yml`, Containerfile build stage, `container/build.lock` pins, healthcheck addition, and smoke and contract fixture entries.

## 7. Security and prompt injection defense

- No model keys, client tokens, credentials, screening code or records live in the SearXNG process or its config. `secret_key` is a local service value only.
- SearXNG has no usable DNS resolver and no direct network route: every engine request is sent to webmoat's egress listener, which resolves and vets the host and applies the ad and malware blocker. Loopback calls to SearXNG never use the proxy.
- A search query carries user or agent text and leaves the container through egress; the client host list and egress policy decide which search engines are reachable. Egress rules for search engines are fixed in 1.7 and no private, loopback, link-local, CGNAT or interface target is opened for search.
- Search result JSON, titles, URLs, image metadata and suggestions are untrusted provider content. Webmoat validates hosts and content types, applies caps and runs the spec 06 prompt injection defense for search results before any model call or agent delivery. Binary images are never fetched into the model input path.
- The limiter, Valkey credentials and bot-detection state are absent by design for a loopback-only instance; no public-instance tokens or cookies exist.

## 8. Verification

| Check | Phase | Evidence |
|---|---|---|
| Base settings profile matches section 4 (limiter, valkey, formats, favicon resolver, debug, plugins); base file holds no secret; effective settings and credentials are mode 0600 in tmpfs and the batch tag and secret never appear in logs | G4.1 | Container file and runtime inspection in GHA |
| Runtime bind is loopback 8888 through Granian env; `/config` reports the pinned version; plugins produce no external calls and no container detail answers | G4.1 | Probe and version check in GHA |
| Service starts under s6 on loopback 8888; `/healthz` returns 200 `OK`; ready gate passes within 45 s; startup failure exits 3 | G4.1 | Smoke and contract run |
| JSON search query through egress returns structured results from `/search?format=json` (beyond the `/healthz` probe) | G4.1 | Container smoke and contract run |
| No published ports; SearXNG reachable only from inside the container | G4.1 | `docker inspect` and in-container probe |
| All engine traffic exits through webmoat egress; no direct DNS; blocklisted hosts refused | G4.1, G4.2 | Egress-only proof and egress logs |
| Crash after healthy restarts in place; stop order places SearXNG before RabbitMQ, Redis, PostgreSQL | G4.1 | Supervision test |
| Memory use and cache tmpfs stay inside the approved envelope | G4.1 | Measured RSS and tmpfs peak |
| Firecrawl `/v2/search` returns web results through SearXNG with result scraping | G4.2 | End-to-end capability test |
| Image and news queries through SearXNG categories return results; empty results fall back to Playwright control; unsupported `sources` image/news and `developer` requests map to the named local gate | G4.2 | End-to-end and contract tests |
| Search JSON, image and news metadata pass host validation, caps and spec 06 prompt defense before model input or agent delivery | G4.3 | Prompt defense tests and fixtures |
| Reproducible build and updated digest pin | G4.1, G4.4 | Workflow run and digest check |

## 9. Open decisions

- Exact implementation pin, source tarball SHA256 and Python dependency lock (4.1).
- `search.autocomplete` (empty, confirmed), `search.safe_search`, `search.default_lang`, enabled engine and category set, and disabled credential engines (1.7). Firecrawl's category filters `github` and `developer` at `v2.11.987` are re-checked in 4.1.
- `server.secret_key` runtime source and lifecycle, and the runtime settings mechanism for the per-container secret and per-batch proxy credentials (1.7, verified 4.1).
- `outgoing.proxies` entries and proxy timeout and retry values (1.7, verified 4.1).
- Plugin set, including disabling `time_zone`, `tor_check` and `self_info`; `general.enable_metrics`, `general.open_metrics`, `general.contact_url`, `general.instance_name`, `server.base_url` and `outgoing.useragent_suffix` (1.7).
- Cache location choice (`TMPDIR` or `/tmp`), measured memory ceiling and log handling (4.1).
- Whether image and news category queries are exposed through an extended Firecrawl search capability or a dedicated SearXNG query parameter in the capability schema, and the exact request fields and bounds (1.5, 4.2).
- Prompt injection defense adapter rules, caps and fixtures for search JSON and image and news metadata (1.7).
- Runtime version and commit reporting in container metadata (4.1).

# SearXNG build plan

Status: plan written; no implementation code has changed. SearXNG is in the product and runs inside the single disposable container. This plan sits inside the steps of [REBUILD-ARCHITECTURE-PLAN.md](REBUILD-ARCHITECTURE-PLAN.md) and does not open a separate track: decisions belong to 1.5, 1.7 and 1.9, container work to 4.1, capability work to 4.2, screening to 4.3 and verification to 4.4. No application or container code is written before Phase 1 exits at Gate G1.9.

Authority: [docs/specsheet/10-searxng.md](docs/specsheet/10-searxng.md), [REBUILD-ARCHITECTURE-PLAN.md](REBUILD-ARCHITECTURE-PLAN.md) records 1.1, 1.2, 1.3 and later gates, upstream research in [docs/searxng-info/README.md](docs/searxng-info/README.md), and the Firecrawl integration evidence in [docs/firecrawl-info/02-firecrawl-local-features.md](docs/firecrawl-info/02-firecrawl-local-features.md).

## Direction

- SearXNG runs inside the one disposable, s6-overlay-supervised container as a loopback longrun on `127.0.0.1:8888`, alongside Firecrawl's local stack and the two Playwright services.
- SearXNG is the local metasearch backend: Firecrawl `/v2/search` uses it for web results. Its `images` and `news` categories are the primary image and news search path (owner decision 2026-12-30, recorded in the plan; configuration settled at G1.7). Bundled Playwright direct browser control is the fallback and escalation when results are empty or a task needs a live page, click or extraction. Firecrawl's own `sources` path and `developer` category are gaps in its local API caused by missing hosted backends; the capability bridge maps unsupported requests to a named local gate, not capability limits.
- The instance is local-only and loopback-only: no published port, no host local-target rule for search, no search API key or account, no public-instance features, no limiter, no Valkey, no image proxy, no Tor.
- SearXNG has no network path of its own: every engine request goes through webmoat's egress listener, which resolves and vets the host and applies the ad and malware blocker. There is no usable container resolver.
- SearXNG keeps no records, keys, tokens or credentials. Its returned JSON, titles, URLs and image/news metadata are untrusted input and pass host validation, caps and prompt injection defense before model input or agent delivery.
- Docker builds, pulls, loads and runtime proofs happen only through the approved GitHub Actions `workflow_dispatch` path, never locally. Tracked files stay ASCII and machine-neutral and pass `python tools/check-docs.py`.

## Build stages and gates

### S1. Configuration and contract decisions (inside steps 1.5 and 1.7)

Work:

- Prepare the pin and dependency-lock procedure: source tarball URL and SHA256, Python version and our generated hashed dependency lock. The research pin is commit `66aa12c6f5fa1a76d4be1918c6c1cd296f18a749` (2026-12-29); the implementation pin is recorded in `container/build.lock` and spec 10 at 4.1 and may move only by a recorded re-research. Upstream has no tags or releases; pinning is by commit and tarball hash.
- Complete the settings profile in spec 10 section 4: `search.autocomplete` (empty), `search.safe_search`, `search.default_lang`, enabled engines for web, images and news, credential-needing engines disabled, `server.secret_key` runtime source (the baked base file holds no secret), `base_url`, `instance_name`, `contact_url`, `outgoing.useragent_suffix`, plugin set (disable `time_zone`, `tor_check` and `self_info`), and metrics settings (`general.enable_metrics`, `general.open_metrics`). Upstream has 82 non-inactive engine entries; two onion engines need Tor, so 80 load enabled by default, including six image engines and six news engines; seven `api_key` engines are inactive.
- Fix the SearXNG egress path in 1.7: `outgoing.proxies` entries pointing at the webmoat egress listener (no verified SearXNG proxy environment override; whether curl_cffi or libcurl honors proxy environment variables is verified in 4.1), timeouts and retry values, and the engine host names that must be reachable. Private, loopback, link-local, CGNAT and interface targets stay denied. Per-batch proxy credentials from `/run/proxy.env` and the per-container `server.secret_key` cannot be baked: choose the startup mechanism that supplies them at container start (for example effective settings in tmpfs at mode 0600 selected with `SEARXNG_SETTINGS_PATH`, or a proven alternative); the proxy host must be reachable without a container resolver and target host names must stay unresolved in the container. The batch tag and secret never log.
- Define the search request fields and bounds in 1.5: query, categories, language, time range, page, safe search, limit, result scraping, and how image and news category queries are exposed through the capability surface.
- Define the spec 06 prompt injection defense rules, caps and fixtures for search results and image and news metadata in 1.7, before code.

Deliverable: approved SearXNG decision record, updated spec 10 and the 1.5/1.7 spec deltas.

Gate S1: closes with Gate G1.7 (and G1.5 for request fields); G1.9 freezes specs. No open SearXNG decision blocks Phase 2.

### S2. Container build and supervision (inside step 4.1)

Work:

- Add a Containerfile stage that installs SearXNG from the pinned source into a private Python virtual environment built on our base image: requirements files at the pin are pinned with `==` but ship no hashes, so generate our own hashed lock and install `--require-hashes`; generate the untracked `searx/version_frozen.py`; prebuilt static assets and committed translation files (`messages.mo`) come from the repository with no asset or translation compile step; do not depend on the upstream `searxng/searxng` image at runtime.
- Bake the base `/etc/searxng/settings.yml` for the approved profile with no secret in it, and use the startup mechanism approved in 1.7 to supply the real per-container `server.secret_key` and the per-batch `outgoing.proxies` credentials from `/run/proxy.env`; where the approved mechanism is runtime effective settings, generate it at container start in tmpfs (mode 0600) from the base profile and select it with `SEARXNG_SETTINGS_PATH`. Set the Granian environment in the s6 run script: `GRANIAN_HOST=127.0.0.1`, `GRANIAN_PORT=8888`, `GRANIAN_INTERFACE=wsgi`, `GRANIAN_WEBSOCKETS=false`, `GRANIAN_BLOCKING_THREADS=4`, worker count left at 1. Base settings carry `use_default_settings: true`, limiter false, `valkey.url: false`, public instance false, image proxy false, `search.formats: [html, json]` (no env override exists), `search.favicon_resolver: ""`, debug false, approved plugin set, `search.autocomplete: ""`; `server.port`/`server.bind_address` are reference values only because Granian owns the socket. The runtime-supplied `server.secret_key` must not be the placeholder `ultrasecretkey` (production exits on it).
- Add `container/s6/searxng` as a longrun dependent on `prepare`, running as uid 10001 with a passwd entry (upstream code looks up its uid) and logging to stderr at WARNING or the approved level; add the `searxng-ready` gate with its 45 s bound on `GET /healthz` returning 200 `OK` (re-verified at the pin) writing exit 3 on failure; add the SearXNG check to `healthcheck`; choose the SQLite cache location (`/tmp` default or `TMPDIR=/var/cache/searxng`), keep `/var/cache/searxng` tmpfs at 32 MiB and the 192 MiB non-tmpfs estimate in the envelope; place SearXNG before RabbitMQ, Redis and PostgreSQL in the stop order; record `/config` version against the pin; add a JSON search check through egress (`GET /search?format=json` returns structured results) to the container smoke and contract proof because `/healthz` alone proves only the web app.
- Add build pins in `container/build.lock`; rebuild through the container workflow with the two-build digest check; update the digest pins in `webstack-definition`, smoke defaults, `container/README.md` and specs 04 and 10.

Deliverable: updated image inputs, s6 service, healthcheck, pins and rebuilt digest.

Gate S2 (part of G4.1): stack boots healthy within the 180 s readiness bound; `/healthz` answers and the ready gate passes; a JSON search query through egress returns structured results; SearXNG listens on loopback only with no published port; base settings match the profile with no secret baked, effective settings and credentials are mode 0600, and the batch tag and secret stay out of logs; a crash after healthy restarts in place; startup gate failure exits 3; stop order places SearXNG before RabbitMQ, Redis and PostgreSQL; measured memory and cache stay inside the envelope; build digest matches on two builds.

### S3. Firecrawl web search through SearXNG (inside step 4.2)

Work:

- Set `SEARXNG_ENDPOINT=http://127.0.0.1:8888` for the Firecrawl API and workers and any approved `SEARXNG_ENGINES` / `SEARXNG_CATEGORIES` values (Firecrawl sends them globally as `engines` and `categories` request parameters on every search); keep `NO_PROXY` covering loopback.
- Route `/v2/search` through the capability bridge to Firecrawl and verify the SearXNG JSON path returns web results with result scraping through the NuQ scrape pipeline; map failures to named local reasons without claiming hosted gates. At the implementation pin, verify the provider still maps only `url`, `title` and `content` into web results (20 per page), adds `safesearch=2` only when safe search is true, and leaves the hosted `sources` path out.
- Verify timeouts, result limits, no-result and engine-outage behavior (unresponsive engines suspend in memory and appear in `unresponsive_engines`), and that the DuckDuckGo HTML fallback is only Firecrawl's backup, not a silent replacement path.

Deliverable: bridge task for web search, environment, test fixtures and results shape.

Gate S3 (part of G4.2): web search returns results through SearXNG end to end and scrapes the requested results within caps; query and result text get host validation and prompt defense; no hosted service is called.

### S4. Image and news search and Playwright fallback (inside step 4.2)

Work:

- Enable and verify the SearXNG image and news engines at the pin (upstream enables six image and six news engines by default); define the category query path (a dedicated search capability or extended Firecrawl search fields, chosen in 1.5) that requests `categories=images` or `categories=news` and maps the returned fields (title, URL, `img_src`, `thumbnail_src`, `resolution`, `img_format`, `source`, snippet, date) to the result payload. Firecrawl's own SearXNG provider ignores the result type and returns web results only, so the category path queries SearXNG directly through the bridge.
- Implement the Playwright fallback and escalation: when SearXNG returns no usable results or the task needs a live page, the bridge uses the approved Playwright control routes (spec 05) to open the engine's image or news page, read results and capture artifacts under the artifact policy.
- Verify that Firecrawl's own API ignores the result type for `sources: [images, news]` (returns web results or empty) and returns an empty list for `developer` when `RESEARCH_PROXY_URL` is unset; the capability bridge maps those unsupported requests to the named local gate. The product capability reaches the categories through SearXNG directly and does not emulate Fire-engine.

Deliverable: image and news search capability, fallback path and tests.

Gate S4 (part of G4.2): image and news category queries return structured results; empty results fall back to Playwright control and succeed; unsupported `sources` image/news and `developer` requests map to the named local gate; no hosted Fire-engine call exists; URLs and metadata pass host checks.

### S5. Screening and result delivery (inside step 4.3)

Work:

- Add the spec 06 adapter, rules, caps and fixtures for search results and image and news metadata; refresh baseline evidence before code; ensure URLs are checked against client policy and no image or binary enters model input.
- Connect the `result-v1` payload, artifact descriptors and warnings for search results; ensure gatehouse metadata holds no query, content, URL or bytes.
- Add end-to-end tests from MCP through webmoat, spool, container and back for web, image and news search.

Deliverable: screening rules, fixtures, result pipeline wiring and end-to-end tests.

Gate S5 (part of G4.3): no search text reaches a model or agent without prompt defense; refusal and warning rules behave; caps hold; artifacts are validated and screened per policy; gatehouse metadata stays clean.

### S6. Hardening, proof and release (inside step 4.4)

Work:

- Prove egress-only operation for SearXNG: no direct DNS, blocked host refused, all engine traffic visible in the egress listener, loopback probes bypass the proxy.
- Verify read-only root, non-root uid, tmpfs size and cache cleanup, no secret in logs, clean start and stop over repeated batches, resource measurements in the approved envelope.
- Update specs 04 and 10, `container/README.md`, `docs/WHAT-EACH-PART-DOES.md` if needed, CHANGELOG and the release checks; recheck the linked SearXNG sources and the pin note in `docs/searxng-info/`.

Deliverable: proof results, updated docs and release checks.

Gate S6 (part of G4.4): SearXNG checks pass in the egress-only, sandbox, supervision, resource and reproducibility proofs; docs and specs match behaviour; release checks green.

## Test map

| Proof | Where | Covers |
|---|---|---|
| Settings and pin inspection | Container contract, 4.1 | Base profile (limiter, valkey, formats, favicon resolver, debug, plugins) with no secret baked, effective settings mode 0600 with secret and proxy credentials, batch tag and secret not in logs, source pin |
| Version and plugin check | Container contract, 4.1 | `/config` reports pinned version; plugins make no external calls and expose no container details |
| Service health and ready gate | Container smoke, 4.1 | `/healthz` 200 `OK`, 45 s gate, ready marker, loopback-only, no published port |
| JSON search through egress | Container smoke and contract, 4.1 | `GET /search?format=json` returns structured results through the egress proxy, beyond the `/healthz` probe |
| Startup failure and crash handling | Container contract, 4.1 | Exit 3 on gate timeout, restart in place after healthy, stop order |
| Memory and tmpfs measurement | GHA proof run, 4.1 | 192 MiB ceiling estimate and 32 MiB cache tmpfs inside the envelope |
| Egress-only proof | Egress-only smoke, 4.1 and 4.4 | No direct DNS, proxy resolution, blocklist refusal, loopback bypass |
| Web search end to end | Capability tests, 4.2 | `/v2/search` through SearXNG and result scraping |
| Image and news search | Capability tests, 4.2 | Categories JSON fields, empty-result Playwright fallback, unsupported `sources` image/news and `developer` mapped to the named local gate |
| Prompt defense for search | Prompt defense tests, 4.3 | Search text, metadata, URL checks, caps, refusal and warnings |
| Reproducible digest | Container workflow, 4.1 and 4.4 | Two-build digest, updated pins |

## Open points carried from research and plan

- Exact implementation pin and dependency hashes, and the build method for a rolling upstream source (4.1).
- Settings, plugin and metrics decisions listed in S1 and in spec 10 section 9 (1.7).
- Runtime effective settings mechanism for the per-container secret and per-batch proxy credentials, curl_cffi/libcurl proxy environment behavior, and proof that target host names stay unresolved with no container resolver (1.7 and 4.1).
- `general.contact_url`, `general.instance_name`, `server.base_url` and `outgoing.useragent_suffix` values (1.7).
- Verified `/healthz` behavior at the implementation pin, SQLite cache location and measured memory (4.1).
- Capability schema for category queries and the Playwright fallback trigger rule (1.5 and 4.2).
- Prompt defense rules and fixtures for search results and metadata (1.7).
- Re-check Firecrawl `v2.11.987` handling of the `github` and `developer` categories (4.1).
- Measured memory and cache behavior in the full container stack (4.1).

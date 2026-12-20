# 04-firecrawl-container.md - Firecrawl container specification

## Status and purpose

The container is the untrusted zone. It runs Firecrawl with its bundled Playwright and browsers, reached through webmoat's egress listener only, and holds no trusted logic,  keys, credentials, screen code or task record.

The shipped v0.7.0 image is rejected scope: it builds only Firecrawl's `apps/playwright-service-ts` component and fetches one fixed HTML body per URL. The target is the full local Firecrawl stack with direct browser control exposed through Firecrawl's bundled Playwright, with no cloud API or hosted service. Upstream component facts, environment variables and local feature gates live in [../firecrawl-info/01-firecrawl-local-stack.md](../firecrawl-info/01-firecrawl-local-stack.md), [../firecrawl-info/02-firecrawl-local-features.md](../firecrawl-info/02-firecrawl-local-features.md) and [../firecrawl-info/03-firecrawl-playwright.md](../firecrawl-info/03-firecrawl-playwright.md).

## Current image inputs and pins

| Part | Version and role |
|---|---|
| Base | Ubuntu 26.04, pinned by digest |
| Firecrawl source | `v2.11.162`, commit `7666c1f9ae8720a6bba271e0f60b6a217f8a5210`, source tarball pinned in `build.lock` |
| Node.js and pnpm | Node 22 LTS pinned patch and pinned pnpm; runtime Node runs the Playwright service and entrypoint |
| Playwright | 1.58.1 bundled inside Firecrawl's `apps/playwright-service-ts`; drives both engines |
| Ungoogled Chromium | pinned portable build exposed as `CHROMIUM_PATH`, reports 145.0.7632.159 |
| Firefox | Playwright's Firefox build at the pinned 1.58.1 revision, tree SHA256-pinned as `FIREFOX_SHA256` |
| s6-overlay | 3.2.1.0 process supervisor |
| Entrypoint | Node.js script `entrypoint.mjs` reading the spool and calling the Playwright service directly |
| cheerio | pinned, used only by the current entrypoint hidden-text extraction |

The pinned image digest is `sha256:167c2a9659855b13a1ea6a75ee9c0946f051c5e1000c844db4f97d46e7f026b6` at 539184732 bytes, earned by GitHub Actions run 50247710385 at commit a6b2a3e. `container/build.sh` builds twice and checks one digest; the release workflow rebuilds and fails unless the image ID equals the pin. Downloads are SHA256-pinned in `build.lock`; apt packages are version-pinned from a dated Ubuntu snapshot with a discarded-stage bootstrap exception.

## Current services and entrypoint

| Service | Port | Role |
|---|---|---|
| `playwright-chromium` | 3000 | Firecrawl Playwright service with `BROWSER=chromium`, ungoogled Chromium via `CHROMIUM_PATH` |
| `playwright-firefox` | 3001 | Firecrawl Playwright service with `BROWSER=firefox`, Playwright Firefox |
| `init-proxy` | none | oneshot, reads `in/batch.json` and writes `/run/proxy.env` |
| `entrypoint` | none | spool reader and result writer |

The current entrypoint is fixed: it waits for both Playwright services, reads task files sorted by mtime with filename tie-break, and for each URL calls `POST /scrape` on port 3000 or 3001 with `{url, wait_after_load: 1000, timeout: at most 30000 and remaining deadline}`. It writes one JSON result per task with `pages` entries containing `body`, hardcoded `charset: utf-8`, `finalUrl`, `statusCode`, `bytes`, `fetchedAt` and static `hidden` entries.
It extracts hidden markers with cheerio, enforces per-page and per-file byte caps, writes `out/<task-id>.json.part` then renames it, updates `/run/webmoat/heartbeat` every 2 s, and exits 0 on `in/end`. It makes no choices, keeps no state and calls no other route.

Known defects in the current capture path: non-200 responses become error entries with `statusCode: 0` and no body; response headers and redirect chains are lost and `redirects` is always `[finalUrl]`; JSON and text bodies are passed through cheerio; charset is hardcoded; computed-style hiding, shadow DOM, child frames and canvas text are not captured; Playwright capabilities exist in the image but no task field reaches them. The current spool carries JSON only and budgets JSON text only.

## Target container architecture

The target container runs Firecrawl as Firecrawl inside the untrusted boundary. Upstream `v2.11.162` Compose defines `api`, `playwright-service`, `redis`, `rabbitmq`, `nuq-postgres` and optional `foundationdb`, with the `api` harness supervising the API, queue worker, extract worker, five NuQ workers, prefetch worker and reconciler. Firecrawl publishes no official single-container image or guide. The owner-approved architecture plan must settle the local container topology before code: a supervised single container with PostgreSQL 17 plus `pg_cron`, Redis, RabbitMQ, Playwright service and the Firecrawl harness,
or another layout that stays local-only and keeps all untrusted work inside the disposable boundary.

Target requirements for the container stack:

- All Firecrawl local features that work without cloud services must be reachable: scrape engines and formats, parse, map, crawl, batch, local search, local-LLM extraction and formats, webhooks and queue workers, as listed in [../firecrawl-info/02-firecrawl-local-features.md](../firecrawl-info/02-firecrawl-local-features.md).
- Direct Playwright control must be exposed through Firecrawl's bundled Playwright and browser layer, not by dropping Firecrawl and not as a separate Playwright product. Screenshots, PDF, actions, evaluate, waits, network capture, dialogs, downloads, frames, sessions, tracing, video and HAR are required. Firecrawl's local API gates these behind hosted Fire-engine, so the route must be built inside the Firecrawl container stack as described in [05-browser-runtime.md](05-browser-runtime.md).
- Local-only configuration: `USE_DB_AUTHENTICATION=false`, no Fire-engine URL, no cloud keys, no hosted search or extraction providers; local SearXNG and local OpenAI-compatible or Ollama endpoints are allowed where a Firecrawl feature needs them. Optional hosted services stay disabled and their absence is reported as a local gate, never hidden.
- The stack is untrusted: it receives no model keys, client tokens, screen code or records. All returned content and artifacts leave through the spool and webmoat screening; webmoat validates final hosts and content, and never trusts a hash or manifest produced inside the container.
- Artifacts must be bounded and accounted: screenshots, PDFs, downloads, traces, HAR, video and session state are staged through the spool or an approved host-side store with explicit byte caps, TTL and cleanup. Base64 JSON blobs are not the primary transport.

## Network and sandbox

- Nothing is published from the container. Services listen on loopback or the internal container network; the entrypoint reaches Playwright services internally and webmoat reads results from the host spool.
- The container has no resolver: `--dns 127.0.0.1` produces `resolv.conf` listing only `127.0.0.1`; the image carries no resolver config. Browsers run only with the proxy context pointing at webmoat's egress listener; host names travel to the listener. Chromium launches with DNS over HTTPS disabled. Docker Desktop adds `--add-host host.docker.internal:host-gateway` and reaches the loopback-bound listener through the Docker forwarder; native Linux uses the gateway address. Operator creates `webmoat-net`; a missing network fails container start naming the create command. No TLS interception and no project-written firewall or network state.
- The built definition uses `--read-only`, tmpfs for runtime files and browser profiles, `--cap-drop ALL` with only `SETUID`, `SETGID` and `KILL` added back, `--no-new-privileges`, non-root user `webmoat` (uid 10001) for entrypoint, proxy init and Playwright services, and tmpfs `/tmp`.
- Sandbox correction: Playwright 1.58.1 appends `--no-sandbox` to Chromium unless `chromiumSandbox: true` is passed, and Firecrawl's service also passes `--no-sandbox` and `--disable-setuid-sandbox` explicitly. The current container therefore runs Chromium unsandboxed despite a patch removing the literal flag; Firefox keeps its sandbox. The target must pass `chromiumSandbox: true`, remove the explicit no-sandbox flags, and verify namespace and seccomp support; see [05-browser-runtime.md](05-browser-runtime.md).

## Readiness and build verification

Current readiness uses a 5 s HEALTHCHECK with 2 s timeout, 10 s start period and 3 retries, succeeding only when `/run/webmoat/heartbeat` is at most 15 s old, `/spool/in` is readable and TCP connects to 3000 and 3001 succeed. The Docker probe must reach healthy within the definition `readyTimeoutMs` 15000 ms. The larger Firecrawl stack will need its own readiness bound and probe in the approved plan.

Verification today: `container-smoke` starts the pinned image, checks health, renders a local page in both engines and writes one PNG per engine through `png-check.mjs` (direct Playwright launch, not through the spool entrypoint), checks the spool result, `resolv.conf` and exit 0; `container-contract` pins the existing capture body and hidden markers in both engines. The target checklist adds: full local Firecrawl endpoints on localhost only; no cloud calls or keys; direct browser control through bundled Playwright; sandbox verification; artifact caps and screening; worker supervision and graceful shutdown; reproducibility digest check in GitHub Actions.

Build commands live in `container/build.sh` and `container/README.md`. Never build, pull, load or run Docker images locally unless a Docker task was explicitly requested; container proofs go through `.github/workflows/container.yml` workflow_dispatch (owner approved) or the release workflow.

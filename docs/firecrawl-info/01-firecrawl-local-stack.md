# Firecrawl local stack

Upstream pin: Firecrawl `v2.11.162`, annotated tag `ebfe595c3e218266c627f8651ccbcbe38f4ecfdd` to commit `7666c1f9ae8720a6bba271e0f60b6a217f8a5210`, tagged 2026-07-30. Sources were checked on 2026-12-20 at `https://github.com/firecrawl/firecrawl/blob/v2.11.162/<path>` and the official self-host guide `https://docs.firecrawl.dev/contributing/self-host`.

## Services and processes

The root `docker-compose.yaml` defines six long-running services and an optional FoundationDB pair:

| Compose service | Directory or image | Language | Role and command | Ports | Compose limits |
|---|---|---|---|---|---|
| `playwright-service` | `apps/playwright-service-ts` | TypeScript, Node 22-slim, Playwright `^1.58.1` | Express renderer, `GET /health` and `POST /scrape`, `node dist/api.js` | 3000 internal | 2 CPU, 4G |
| `api` | `apps/api` | TypeScript Node 22, Go markdown library, Rust addon | `node dist/src/harness.js --start-docker`, supervises the Node processes below | 3002 published | 4 CPU, 8G |
| `redis` | `redis:alpine` | - | `redis-server --bind 0.0.0.0`, crawl state and BullMQ | internal | none |
| `rabbitmq` | `rabbitmq:3-management` | - | RabbitMQ broker, healthcheck `rabbitmq-diagnostics -q check_running` | internal | none |
| `nuq-postgres` | `apps/nuq-postgres` | PostgreSQL 17 plus `postgresql-17-cron`, init `nuq.sql` | NuQ job queue database | internal | none |
| `foundationdb` plus `foundationdb-init` | `foundationdb/foundationdb:7.3.63` | - | Optional queue backend when `NUQ_BACKEND=fdb` | internal | none |

The `api` harness starts these processes inside its container: `api` (`dist/src/index.js`, port 3002), `worker` (`dist/src/services/queue-worker.js`, port 3005, BullMQ for deep research and llms.txt), `extract-worker` (`dist/src/services/extract-worker.js`, port 3004, RabbitMQ `extract.jobs`), five `nuq-worker` processes default ports 3006-3010 (`NUQ_WORKER_COUNT` default 5), `nuq-prefetch-worker` (3011), and `nuq-reconciler` (3012). An `index-worker` starts only when `USE_DB_AUTHENTICATION` is truthy. Scripts `cclog-worker`, `zdr-worker` and `siem-logging/worker` exist in `apps/api/package.json` but are not started locally.

`apps/nuq-postgres/nuq.sql` requires `pgcrypto` and `pg_cron` and sets `max_wal_size='16GB'`, `min_wal_size='4GB'`, with heavy checkpoint tuning. `apps/api/Dockerfile` builds the Go `libhtml-to-markdown.so` (`golang:1.24`), installs the FoundationDB client, Rust toolchain and pnpm 11.4.0, and builds the Rust addon `@mendable/firecrawl-rs`.

## Compose environment

`x-common-env` in `docker-compose.yaml` wires: `REDIS_URL` default `redis://redis:6379`, `REDIS_RATE_LIMIT_URL` defaulting to `REDIS_URL`, `PLAYWRIGHT_MICROSERVICE_URL` default `http://playwright-service:3000/scrape`, `POSTGRES_USER`, `POSTGRES_PASSWORD`, `POSTGRES_DB` defaults `postgres`, `POSTGRES_HOST` default `nuq-postgres`, `POSTGRES_PORT` default 5432, `USE_DB_AUTHENTICATION` default false, `NUM_WORKERS_PER_QUEUE` default 8, `CRAWL_CONCURRENT_REQUESTS` default 10, `MAX_CONCURRENT_JOBS` default 5, `BROWSER_POOL_SIZE` default 5, and `NUQ_BACKEND`.

The `api` service adds `HOST=0.0.0.0`, `PORT`, `EXTRACT_WORKER_PORT` default 3004, `WORKER_PORT` default 3005, `NUQ_RABBITMQ_URL=amqp://rabbitmq:5672`, and `ENV=local`. Optional passthroughs include `OPENAI_API_KEY`, `OPENAI_BASE_URL`, `MODEL_NAME`, `MODEL_EMBEDDING_NAME`, `OLLAMA_BASE_URL`, `SEARXNG_ENDPOINT`, `SEARXNG_ENGINES`, `SEARXNG_CATEGORIES`, `PROXY_SERVER`, `PROXY_USERNAME`, `PROXY_PASSWORD`, `ALLOW_LOCAL_WEBHOOKS`, `BLOCK_MEDIA`, `SELF_HOSTED_WEBHOOK_URL`, `BULL_AUTH_KEY`, `TEST_API_KEY`, `AUTUMN_SECRET_KEY`, `SLACK_WEBHOOK_URL` and Supabase variables.

The official self-host guide for `v2.11.162` asks for a minimal root `.env` with `USE_DB_AUTHENTICATION=false`, `POSTGRES_USER`, `POSTGRES_PASSWORD` and `POSTGRES_DB=postgres`; `NUQ_BACKEND` and `BULL_AUTH_KEY` stay unset. `apps/api/.env.example` is a development file, not a drop-in Compose file. `SELF_HOST.md` documents Ollama, OpenAI-compatible endpoints, SearXNG, proxy, `ALLOW_LOCAL_WEBHOOKS`, `MAX_CPU`/`MAX_RAM` default 0.8, and other optional variables.

`apps/api/src/harness.ts` derives `NUQ_DATABASE_URL` from `POSTGRES_*` when `POSTGRES_HOST` is not `localhost`, and otherwise tries to start `docker` or `podman` containers. When `NUQ_DATABASE_URL` and `NUQ_RABBITMQ_URL` are preset it logs "is set, skipping container management". It never spawns Playwright, Redis, RabbitMQ or Postgres itself; it only spawns the Node processes above.

## Single container and local-only operation

Firecrawl publishes no official single-container image or single-container guide. Inference: one container is technically possible if its supervisor starts PostgreSQL 17 with `pg_cron` and `nuq.sql`, Redis, RabbitMQ, the Playwright service, and `node dist/src/harness.js --start-docker`, with `NUQ_DATABASE_URL`, `NUQ_DATABASE_URL_LISTEN`, `NUQ_RABBITMQ_URL`, `REDIS_URL`, `REDIS_RATE_LIMIT_URL`, `PLAYWRIGHT_MICROSERVICE_URL` and `POSTGRES_HOST=localhost` set explicitly. The project needs owner approval for that topology before building it.

Compose declares no persistent volumes for `nuq-postgres`, `redis` or `rabbitmq`; only optional FoundationDB has `fdb-data` and `fdb-cluster-file`. The self-host guide confirms no persistent volumes are declared for the queue services. Compose limits total 4 CPU / 8G for `api` and 2 CPU / 4G for Playwright; Firecrawl publishes no verified minimum host size and calls the compose limits not verified minimums.

Local-only mode uses `USE_DB_AUTHENTICATION=false`; the harness skips `index-worker`, auth is bypassed, and requests need no API key. Self-host docs state self-hosted instances have no Fire-engine access. `FIRE_ENGINE_BETA_URL` is unset by default, so fine-grained Fire-engine engines and hosted-only features are unavailable. GCS and billing or telemetry variables exist in `src/config.ts` as optional; their offline behaviour was not traced for every path.

## Playwright bundling

Playwright is part of Firecrawl: `apps/playwright-service-ts` lives in the Firecrawl repository with its own `package.json` (`playwright: ^1.58.1`), pnpm lockfile and Dockerfile, and ships as Firecrawl's `ghcr.io/firecrawl/playwright-service` image. Its Dockerfile uses `node:22-slim`, sets `PLAYWRIGHT_BROWSERS_PATH=/usr/local/share/playwright`, and runs `pnpm exec playwright install chromium --with-deps`; upstream installs only Chromium. This project also pins Playwright's Firefox build for the second engine.

`POST /scrape` accepts only `url`, `wait_after_load` (default 0), `timeout` (default 15000), `headers`, `check_selector` and `skip_tls_verification` (default false). It launches one shared headless Chromium with `--no-sandbox --disable-setuid-sandbox --disable-dev-shm-usage --disable-gpu`, creates a fresh context per request, and returns only `{content, pageStatusCode, contentType, pageError?}`. There are no session, action, screenshot, PDF, network-capture or CDP routes.

The API's Playwright engine posts `{url, wait_after_load: waitFor, timeout, headers, skip_tls_verification}` and does not send `check_selector`. Its engine feature matrix marks `actions`, `screenshot`, `pdf`, `location`, `mobile` and `branding` false and supports only `waitFor` and `skipTlsVerification`. Fire-engine engines are registered only when `FIRE_ENGINE_BETA_URL` is set; actions without a supporting engine throw `ActionsNotSupportedError` ("Actions require Fire Engine (fire-engine) to be enabled"). See [03-firecrawl-playwright.md](03-firecrawl-playwright.md).

## Version drift after v2.11.162

Latest tag checked on 2026-12-20 is `v2.11.981` (commit `6a7f7f1209c6a5c4419285c0af8c2cd789bd29fc`, tagged 2026-12-20T03:53:46Z); compare `v2.11.162...v2.11.981` is ahead by 1139 commits. Notable official changes: the Playwright service dependency moved to `playwright: ^1.66.0`; self-host docs require `v2.11.586` or later with restricted container egress for the Playwright DNS-rebinding fix (CVE-2026-116066, commit `5e74ff37`); FoundationDB init became idempotent; `nuq-postgres` gained a `pg_isready` healthcheck; admin path-key routes are disabled by default; private and loopback URL targets are rejected at request validation; and `firecrawl-local` (`apps/local`,
commit `9f66dd4c`) is a single Rust binary for local scrape, map, crawl and batch scrape with no DB or queue, while search, blocked pages and Alexandria go to Firecrawl Cloud unless `FIRECRAWL_CLOUD=off`.

Upstream `main` still has only `GET /health` and `POST /scrape` in the Playwright service, no local browser-control service in Compose, and docs still list Browser, Interact, screenshots and page actions as Cloud or Fire-engine features. No official source shows self-host support added.

## Sources

- `https://github.com/firecrawl/firecrawl/blob/v2.11.162/docker-compose.yaml`
- `https://github.com/firecrawl/firecrawl/blob/v2.11.162/SELF_HOST.md`
- `https://docs.firecrawl.dev/contributing/self-host`
- `https://github.com/firecrawl/firecrawl/blob/v2.11.162/apps/api/src/harness.ts`
- `https://github.com/firecrawl/firecrawl/blob/v2.11.162/apps/api/src/config.ts`
- `https://github.com/firecrawl/firecrawl/blob/v2.11.162/apps/api/Dockerfile`
- `https://github.com/firecrawl/firecrawl/blob/v2.11.162/apps/nuq-postgres/nuq.sql`
- `https://github.com/firecrawl/firecrawl/blob/v2.11.162/apps/playwright-service-ts/package.json`
- `https://github.com/firecrawl/firecrawl/blob/v2.11.162/apps/playwright-service-ts/Dockerfile`
- `https://github.com/firecrawl/firecrawl/blob/v2.11.162/apps/playwright-service-ts/api.ts`
- `https://github.com/firecrawl/firecrawl/tags`

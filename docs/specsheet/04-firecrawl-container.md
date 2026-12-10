# 04-firecrawl-container.md - Firecrawl container specification

The container is the untrusted zone. It runs Firecrawl, which includes Playwright, with ungoogled Chromium and Firefox. One container serves one batch. Docker or Podman runs it from the commands in the container definition.

## Image

| Part | Version and role |
|---|---|
| Base | Ubuntu 26.04, pinned by digest |
| Firecrawl | v2.11.162, built from the release source |
| Node.js | 22 LTS, pinned patch, for the Firecrawl API, worker and Playwright service |
| pnpm | pinned, builds and runs the Firecrawl services |
| Playwright | 1.58.1, the browser driver inside Firecrawl's Playwright service |
| Ungoogled Chromium | pinned portable build, exposed as `CHROMIUM_PATH` |
| Firefox | Playwright's Firefox build at 1.58.1 |
| Redis | 7.4, pinned patch |
| RabbitMQ | 4.0, pinned patch |
| PostgreSQL | 17, pinned patch, the NuQ queue |
| s6-overlay | 3.2.1.0, the process supervisor |
| Entrypoint | Node.js script that reads the spool and calls Firecrawl |
| cheerio | pinned, extracts hidden text from the returned HTML |

The exact patch versions live in `build.lock`; the build fails when a pin is missing. No Python is installed: the Firecrawl API, worker and Playwright service are Node.js.

## Services

| Service | Port | Role |
|---|---|---|
| postgresql | 5432 | NuQ queue and job state |
| rabbitmq | 5672 | job messages |
| redis | 6379 | rate limits and cache |
| playwright-chromium | 3000 | Firecrawl's Playwright service, ungoogled Chromium |
| playwright-firefox | 3001 | Firecrawl's Playwright service, Firefox |
| firecrawl-api | 3002 | `/v2/scrape`, points at `playwright-chromium` |
| firecrawl-worker | none | consumes the Firecrawl queue |
| init-proxy | none | runs once at start and exits: reads `in/batch.json`, writes `/run/proxy.env` |
| entrypoint | none | spool reader and result writer |

s6-overlay supervises the services. Start order: `init-proxy`, PostgreSQL, RabbitMQ and Redis, both Playwright services, the Firecrawl API and worker, then the entrypoint.

The Playwright service is Firecrawl's `apps/playwright-service-ts`, patched only at the launch call: `BROWSER=chromium` launches `CHROMIUM_PATH`, `BROWSER=firefox` launches Playwright's Firefox. The two instances share the same patched service code.

## Entrypoint

1. `init-proxy` reads `in/batch.json` and writes `/run/proxy.env` with `PROXY_SERVER`, `PROXY_USERNAME=batch` and `PROXY_PASSWORD=<tag>`. The Playwright services read it at start. A missing `in/batch.json` after 15 s is exit 3.
2. Wait for the Firecrawl API and both Playwright services to answer on their ports.
3. Read the tasks in order. For each task:
   - an expired task gets an `error` result with code `expired` and no fetch;
   - `engine: "chromium"` calls `POST http://127.0.0.1:3002/v2/scrape`;
   - `engine: "firefox"` calls `POST http://127.0.0.1:3001/scrape`;
   - the body is `{"url": <url>, "formats": ["html"], "onlyMainContent": false, "waitFor": 1000, "timeout": <remaining ms, at most 30000>}`.
4. Map the response to the result envelope in `docs/specsheet/02-webmoat.md` section 7: `body` is the returned HTML, `charset` is `utf-8`, `finalUrl` and `statusCode` come from Firecrawl metadata, `bytes` is the HTML byte count, `fetchedAt` is now. Firecrawl reports the final URL, not the redirect chain; `redirects` holds that one URL.
5. Extract hidden text from the HTML with cheerio and write it to `hidden`.
6. Check the body against the task's `budget.bodyBytes`; an oversized body is `error` code `oversize`. Check the result against the 16 MiB spool cap.
7. Write `out/<task-id>.json.part` and rename it atomically. Update `/run/webmoat/heartbeat` every 2 s.
8. On `in/end` with no pending task, stop the services and exit 0. Never delete request or result files.

Error mapping: Firecrawl timeout to `timeout`, a refused or blocked main frame to `blocked`, a browser launch failure to `engine`, any other response failure to `nav`. A subresource denial is logged and does not fail the task.

## Network

- The services bind `127.0.0.1`. Nothing is published from the container.
- The container has no resolver and no nameserver. `/etc/hosts` carries `localhost`; every external request goes through webmoat's egress listener.
- The Playwright services read `PROXY_SERVER`, `PROXY_USERNAME` and `PROXY_PASSWORD` from `/run/proxy.env`, written by `init-proxy` before they start. Firecrawl's API and worker do not fetch pages.
- Direct 80 and 443 are dropped by the container network. No TLS interception.

## Readiness

The image runs `HEALTHCHECK` every 5 s, timeout 2 s, start period 10 s, retries 3. The command `/usr/local/bin/healthcheck` exits 0 only when:

- `/run/webmoat/heartbeat` is at most 15 s old;
- `/spool/in` exists and is readable;
- TCP connects succeed to 5432, 5672, 6379, 3000, 3001 and 3002.

It never renders a page. The bridge's declared probe reads the health status; the container must reach `healthy` inside the container definition's 15 s `readyTimeoutMs`.

## Build

1. Base `ubuntu:26.04` by digest; apt packages from the dated snapshot.
2. Node.js 22, pnpm, s6-overlay and the pinned Firecrawl source.
3. Firecrawl API and worker built with pnpm; the Playwright service patched for the two browser instances.
4. Playwright 1.58.1, ungoogled Chromium from the pinned portable archive and Playwright's Firefox build.
5. Redis, RabbitMQ and PostgreSQL at their pinned versions.
6. The entrypoint, `init-proxy` and healthcheck installed under `/usr/local/bin`; s6 runs `init-proxy` before the Playwright services.
7. A smoke test starts the image, scrapes one local page with each engine, checks the spool result and the health status, and exits non-zero on failure.

Every download is checksum-pinned. The build passes `--source-date-epoch` and `--rewrite-timestamp`, runs detached with logs, and runs twice; the two image digests must match.

## Verification

- `init-proxy` writes the batch tag before the Playwright services start.
- Both engines return HTML for a listed host; the entrypoint writes a valid result envelope.
- Hidden text is present for a page with hidden elements.
- The healthcheck fails when the heartbeat is stale and passes when the services are up.
- A blocked main frame maps to `blocked`; a missing service fails readiness.
- The container reaches no host except through webmoat's listener.
- The build runs twice and produces one digest.

# Container image build and current scope

This folder builds the disposable Firecrawl container image specified in [spec 04](../docs/specsheet/04-firecrawl-container.md). The shipped v0.7.0 image is the rejected fetch-only scope: it builds only Firecrawl's `apps/playwright-service-ts` component with ungoogled Chromium and Firefox, the spool entrypoint, `init-proxy`, healthcheck and s6-overlay, and calls one fixed `POST /scrape` per URL. Firecrawl's API, workers, PostgreSQL, RabbitMQ, Redis, scrape pipeline, parse, map, crawl, batch, search and extract are not in the image.
The target is the full local Firecrawl stack with direct browser control through Firecrawl's bundled Playwright; research is in [docs/firecrawl-info](../docs/firecrawl-info/README.md).

## Image inputs and pin

The image pins Ubuntu 26.04 by digest, Node.js 22, pnpm, s6-overlay, Firecrawl `v2.11.162` source, ungoogled Chromium and Playwright 1.58.1 inside Firecrawl's bundled Playwright service; Firefox is Playwright's own build at the pinned revision through the ubuntu24.04 platform override because Playwright 1.58.1 registers no ubuntu26.04 Firefox host. Direct tarball downloads are SHA256-pinned in `build.lock`; Firefox tree is pinned as `FIREFOX_SHA256`; apt packages are version-pinned from a dated Ubuntu snapshot with a discarded-stage `ca-certificates` bootstrap. The entrypoint package versions are checked against `PARSE5_VERSION` and `PARSE5_ADAPTER_VERSION`. No Python runs in the runtime image.

The current image digest pin is `sha256:167c2a9659855b13a1ea6a75ee9c0946f051c5e1000c844db4f97d46e7f026b6` at 539184732 bytes from GitHub Actions two-build proof run 50247710385. Each release archive carries the image saved with `docker save`; the release workflow builds it once and fails unless the image ID equals the pinned digest. `docker load -i` loads it under build tag `webmoat-container:0.1.0` with that image ID.

`./build.sh` selects the container binary from `DOCKER` (default `docker`), refuses to build with under 10 GiB free, checks every required pin in `build.lock`, and builds twice-checked reproducible output: pinned epoch goes in as `SOURCE_DATE_EPOCH` with `rewrite-timestamp=true` on the image exporter so the `HEALTHCHECK` stays in image config. Two builds from the same pins must produce one digest. Generated files embedding build time or randomness are removed or rewritten to the pinned epoch during build.
The current reference commit is a6b2a3e; container proofs run through `.github/workflows/container.yml` workflow_dispatch only. Never build, pull, load or run Docker images locally unless a Docker task was explicitly requested.

## Patch and current behavior

`patches/playwright-service.patch` patches Firecrawl's `apps/playwright-service-ts` at the launch call and in the scrape response:

- `BROWSER=chromium` launches `CHROMIUM_PATH` (ungoogled Chromium); `BROWSER=firefox` launches Playwright's Firefox. The entrypoint, init-proxy and both Playwright services run as dedicated non-root user `webmoat` (uid 10001); s6-overlay init and supervisor stay root to drop privileges.
- Chromium keeps `--disable-features=DnsOverHttps` and carries no host-resolver rule because that rule breaks IP-literal resolution in the pinned Chromium build. Runtime `resolv.conf` lists `127.0.0.1` from `--dns 127.0.0.1`; image carries no resolver config and the proxy context keeps local resolution off.
- Scrape responses gain `finalUrl` and the error message for the entrypoint mapping.
- The service registers SIGTERM shutdown beside SIGINT (close browser with 2 s bound then exit); both Playwright s6 services carry 5000 ms `timeout-down` so the end marker exits promptly with code 0.

Sandbox correction: Playwright 1.58.1 appends `--no-sandbox` to Chromium unless `chromiumSandbox: true` is passed, and the patched service does not pass it and keeps `--disable-setuid-sandbox` and `--no-zygote`. Chromium therefore runs unsandboxed today; Firefox keeps its content sandbox. An earlier version of this file claimed both sandboxes were enabled; that was false. The target runtime must genuinely enable the Chromium sandbox and verify it.

Both Playwright services run with `ALLOW_LOCAL_WEBHOOKS=TRUE` because destination vetting belongs to webmoat's egress listener and the service's own local-address guard would resolve names inside a container with no resolver.

## Smoke checks: `container-smoke` and `container-contract`

Smoke runners live in [e2e-smoke-tests](../e2e-smoke-tests/README.md), entered through `run-linux.sh` or `run-windows.ps1`. The container smoke starts this image on a scratch spool, proves `healthy` inside the 15 s ready timeout, renders a local test page in both engines, writes one PNG per engine through `png-check.mjs`, checks `resolv.conf` has no usable nameserver and expects exit 0 on the end marker. Correction: `png-check.mjs` launches Playwright directly for the PNG proof, not through the spool entrypoint; the entrypoint writes JSON only and the shipped runtime cannot request screenshots.
`container-contract` fetches the capture pages in `e2e-smoke-tests/smoke/contract/` in both engines and asserts what the `body` and `hidden[]` JSON fields in the spool result JSON file `out/<task-id>.json` carry. The default image reference is the pinned Docker digest; `IMAGE` overrides it.

## Runtime notes

The image sets no memory limit; the container definition carries `--memory` from webmoat config `container.memoryMiB` at every install (required operator setting, range 512-16384, installer template 4096). Measured Phase 3 usage was about 578 MB current and 633 MB peak over both-engine test scrapes; Docker smoke printed 1.207 GiB after both-engine scrapes. Definition DNS `--dns 127.0.0.1` makes runtime `/etc/resolv.conf` list `127.0.0.1` and keeps host nameservers out. The full Firecrawl stack target needs a new resource and readiness plan before building.

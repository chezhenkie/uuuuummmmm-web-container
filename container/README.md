# Container image build

This folder builds the disposable Firecrawl container image specified in [spec 04](../docs/specsheet/04-firecrawl-container.md): one container per batch from that pinned image, both Playwright engines (ungoogled Chromium and Firefox) calling the patched Firecrawl Playwright service direct, the spool entrypoint, `init-proxy`, the healthcheck, and s6-overlay. The trimmed service list (no Firecrawl API, worker, PostgreSQL, RabbitMQ or Redis) and its measurements are recorded in spec 04.

## Build

Run `./build.sh` in this folder. It selects the container binary from the `PODMAN` environment variable (default `podman`), refuses to build with under 10 GiB free on the build disk, checks every pin in `build.lock`, and builds twice-checked reproducible output: `--source-date-epoch` and `--rewrite-timestamp` from the lock, plus `--format docker` under Podman so the `HEALTHCHECK` instruction stays in the image config (the Podman OCI default format drops it). Two builds from the same pins produce one digest; the Phase 3 builds gave `sha256:e5a6e02bd2f8ada130deb49b031087b7e96b43253b34d08526ed576760e1cfe7` at 1678916132 bytes.
The Phase 5 egress rebuild, for the init-proxy environment fix (`init-proxy-run` now loads the container environment s6-overlay recorded, without which init-proxy wrote no proxy server), gave one digest at `sha256:581627c785e4efc3daa5a8b59412bea9e5c1664b92d20d08167b168f7a382419` and 1678916067 bytes. A Docker build produces its own digest; pin that value in the definition builder when building with Docker.
The css-what 8.1.0 rebuild (entrypoint npm override) gave one digest at `sha256:0372b4519c4b1c02ff2ab6ad5c11bd8aa61423a885a93c612c4cd89247bf2987` and 1679430692 bytes, the reference the container definition pins now. Two builds from an empty machine peaked at 5470948 KiB of extra host disk (sampled every 5 s); the build preflight is 10 GiB, about twice the one-build peak.

Every download is checksum-pinned in `build.lock` (Ubuntu base by digest, a dated Ubuntu snapshot for apt packages, Node.js, pnpm, the Firecrawl release source, s6-overlay, ungoogled Chromium). Playwright's Firefox comes from the pinned Playwright revision through the ubuntu24.04 platform override (1.58.1 registers no ubuntu26.04 host). No Python runs in the runtime image.

Reproducibility removals in the Containerfile, each proven by a two-build digest diff: generated files whose bytes embed the build time or a random value are removed during the build (apt lists and logs, the fontconfig and ldconfig caches, the dbus machine-id), pnpm's two stamped metadata files in `node_modules` are rewritten to the pinned epoch as the last build-stage step, and the npm and Node compile caches are removed in the entrypoint install step.

## Patch

`patches/playwright-service.patch` patches Firecrawl's `apps/playwright-service-ts` at the launch call and in the scrape response:

- `BROWSER=chromium` launches `CHROMIUM_PATH` (ungoogled Chromium); `BROWSER=firefox` launches Playwright's Firefox with the content sandbox user preference at 0, because page creation hangs under the definition cap-drop and no-new-privileges flags while it is on.
- Chromium keeps `--disable-features=DnsOverHttps` and carries no host-resolver rule: that rule breaks IP-literal resolution in the pinned Chromium build, and the empty `resolv.conf` plus the proxy context keep local name resolution off.
- Scrape responses gain `finalUrl` and the error message, which the direct service does not return and the entrypoint mapping needs.
- The service registers a SIGTERM shutdown beside its SIGINT one (close the browser, then exit); both Playwright s6 services also carry a 5000 ms `timeout-down`, so the end marker exits the container with code 0 promptly.

Both Playwright services run with `ALLOW_LOCAL_WEBHOOKS=TRUE`: destination vetting belongs to webmoat's egress listener, and the service's own local-address guard would resolve names inside a container with no resolver.

## Smoke

The container smoke lives in [e2e-smoke-tests](../e2e-smoke-tests/README.md) and is entered through `run-linux.sh` or `run-windows.ps1` there. It starts this image on a scratch spool, proves `healthy` inside the 15 s ready timeout (7 s at the Phase 3 build), renders the local test page in both engines through the spool entrypoint, writes one PNG per engine, checks that `resolv.conf` lists no usable nameserver, and expects exit 0 on the end marker. The image reference defaults to the pinned digest and can be overridden with the `IMAGE` environment variable.

## Runtime notes

The image sets no memory limit: the container definition carries `--memory` from webmoat config `container.memoryMiB` at every install. At the Phase 3 measurement the container used 578293760 bytes current and 632532992 bytes peak since start over both-engine test scrapes, against the 4096 MiB installer template value. The image ships an empty `/etc/resolv.conf`; the definition dns setting (`--dns=none` on Podman, `--dns=127.0.0.1` on Docker) keeps host nameservers out at runtime.

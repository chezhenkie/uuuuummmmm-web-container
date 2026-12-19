# Container image build

This folder builds the disposable Firecrawl container image specified in [spec 04](../docs/specsheet/04-firecrawl-container.md): one container per batch from that pinned image, both Playwright engines (ungoogled Chromium and Firefox) calling the patched Firecrawl Playwright service direct, the spool entrypoint, `init-proxy`, the healthcheck, and s6-overlay. The trimmed service list (no Firecrawl API, worker, PostgreSQL, RabbitMQ or Redis) and its measurements are recorded in spec 04.

## Build

Run `./build.sh` in this folder. It selects the container binary from the `DOCKER` environment variable (default `docker`), refuses to build with under 10 GiB free on the build disk, checks every required pin in `build.lock`, and builds twice-checked reproducible output: the pinned epoch goes to the build as the `SOURCE_DATE_EPOCH` build argument with `rewrite-timestamp=true` on the image exporter, so the `HEALTHCHECK` instruction stays in the image config.
Two builds from the same pins produce one digest; the Phase 3 builds gave `sha256:e5a6e02bd2f8ada130deb49b031087b7e96b43253b34d08526ed576760e1cfe7` at 1678916132 bytes.
The Phase 5 egress rebuild, for the init-proxy environment fix (`init-proxy-run` now loads the container environment s6-overlay recorded, without which init-proxy wrote no proxy server), gave one digest at `sha256:581627c785e4efc3daa5a8b59412bea9e5c1664b92d20d08167b168f7a382419` and 1678916067 bytes.
The css-what rebuild (entrypoint npm override `^8.1.0`, locked at 8.1.0 in `package-lock.json`) gave one digest at `sha256:0372b4519c4b1c02ff2ab6ad5c11bd8aa61423a885a93c612c4cd89247bf2987` and 1679430692 bytes, the reference named in the container definition at that build. Two builds from an empty machine peaked at 5470948 KiB of extra host disk (sampled every 5 s); the required free disk at build start is 10 GiB, about twice the one-build peak.
The Docker rebuild gave one digest at `sha256:d83f28a284e78c79e78d3ee5c31cf2595961c6272c863938d8ef0da6d1fb4bfb` and 2253040433 bytes, the reference named in the container definition at that build; its two builds together peaked at 8490652 KiB of extra host disk sampled every 5 s. The current reference named in the container definition is `sha256:167c2a9659855b13a1ea6a75ee9c0946f051c5e1000c844db4f97d46e7f026b6` at 539184732 bytes from the GitHub Actions two-build proof run 50247710385.
Each release archive carries the image saved with `docker save` as `webmoat-container-<version>-x86_64-docker.tar`; the release workflow builds it once and fails unless the image ID equals this pinned digest, and `docker load -i` loads it under the build tag `webmoat-container:0.1.0` with that image ID.

Direct tarball downloads are SHA256-pinned in `build.lock` (Ubuntu base by digest, Node.js, pnpm, the Firecrawl release source, s6-overlay, ungoogled Chromium); apt packages are version-pinned from a dated Ubuntu snapshot rather than per-package checksums, with a discarded-stage `ca-certificates` bootstrap exception in the Containerfile. Playwright's Firefox comes from the pinned Playwright revision through the ubuntu24.04 platform override (1.58.1 registers no ubuntu26.04 host), and its installed browser tree is SHA256-pinned in `build.lock` (`FIREFOX_SHA256`) and verified after install. The entrypoint package version is checked against `CHEERIO_VERSION`. No Python runs in the runtime image.

Reproducibility removals in the Containerfile, each proven by a two-build digest diff at the Phase 3 build and again under Docker: generated files whose bytes embed the build time or a random value are removed during the build (apt lists and logs, the fontconfig and ldconfig caches, the dbus machine-id), pnpm's two stamped metadata files in `node_modules` are rewritten to the pinned epoch as the last build-stage step, and the npm and Node compile caches are removed in the entrypoint install step.

## Patch

`patches/playwright-service.patch` patches Firecrawl's `apps/playwright-service-ts` at the launch call and in the scrape response:

- `BROWSER=chromium` launches `CHROMIUM_PATH` (ungoogled Chromium); `BROWSER=firefox` launches Playwright's Firefox. Both browsers keep their sandboxes enabled; the entrypoint, init-proxy and both Playwright services run as the dedicated non-root user `webmoat` (uid 10001), with the s6-overlay init and supervisor staying root to drop privileges.
- Chromium keeps `--disable-features=DnsOverHttps` and carries no host-resolver rule: that rule breaks IP-literal resolution in the pinned Chromium build, and the runtime `resolv.conf` listing `127.0.0.1` (from `--dns 127.0.0.1`; the image carries no resolver config) plus the proxy context keep local name resolution off.
- Scrape responses gain `finalUrl` and the error message, which the direct service does not return and the entrypoint mapping needs.
- The service registers a SIGTERM shutdown beside its SIGINT one (close the browser with a 2 s bound, then exit); both Playwright s6 services also carry a 5000 ms `timeout-down`, so the end marker exits the container with code 0 promptly.

Both Playwright services run with `ALLOW_LOCAL_WEBHOOKS=TRUE`: destination vetting belongs to webmoat's egress listener, and the service's own local-address guard would resolve names inside a container with no resolver.

## Smoke

The container smoke lives in [e2e-smoke-tests](../e2e-smoke-tests/README.md) and is entered through `run-linux.sh` or `run-windows.ps1` there. It starts this image on a scratch spool, proves `healthy` inside the 15 s ready timeout (7 s at the Phase 3 build, 6 s under Docker), renders the local test page in both engines through the spool entrypoint, writes one PNG per engine, checks that `resolv.conf` lists no usable nameserver, and expects exit 0 on the end marker. The `container-contract` check in the same folder fetches the carrier contract pages in both engines and asserts what the capture body and hidden list carry. The image reference defaults to the pinned Docker digest and can be overridden with the `IMAGE` environment variable.

## Runtime notes

The image sets no memory limit: the container definition carries `--memory` from webmoat config `container.memoryMiB` at every install. At the Phase 3 measurement the container used 578293760 bytes current and 632532992 bytes peak since start over both-engine test scrapes, against the 4096 MiB installer template value. The Docker container smoke printed 1.207GiB usage after both-engine scrapes. The image carries no resolver config; the definition dns setting (`--dns 127.0.0.1`) makes the runtime `/etc/resolv.conf` list `127.0.0.1` and keeps host nameservers out.

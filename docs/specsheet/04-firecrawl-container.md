# 04-firecrawl-container.md - Firecrawl container specification

The container is the untrusted zone. It runs Firecrawl's Playwright service, with ungoogled Chromium and Firefox. One container serves one batch. Docker runs it from the commands in the container definition.

## Image

| Part | Version and role |
|---|---|
| Base | Ubuntu 26.04, pinned by digest |
| Firecrawl | v2.11.162, Playwright service built from the release source (see Services) |
| Node.js | 22 LTS, pinned patch, for the Playwright service and the entrypoint |
| pnpm | pinned, builds the Playwright service |
| Playwright | 1.58.1, the browser driver inside Firecrawl's Playwright service |
| Ungoogled Chromium | pinned portable build, exposed as `CHROMIUM_PATH` |
| Firefox | Playwright's Firefox build at 1.58.1 |
| s6-overlay | 3.2.1.0, the process supervisor |
| Entrypoint | Node.js script that reads the spool and calls the two Playwright services directly |
| cheerio | pinned, extracts hidden text from the returned HTML |

The exact patch versions live in `build.lock`; the build fails when a required pin is missing (the required list in `build.sh`). No Python runs in the image: the Playwright service and the entrypoint are Node.js and the rest are packaged binaries. The Phase 3 build and the Docker rebuild used no python3 in any stage; build tooling does not ship in the runtime image, and a proven runtime Python need would be a spec change with evidence.

## Services

| Service | Port | Role |
|---|---|---|
| playwright-chromium | 3000 | Firecrawl's Playwright service, ungoogled Chromium |
| playwright-firefox | 3001 | Firecrawl's Playwright service, Firefox |
| init-proxy | none | runs once at start and exits: reads `in/batch.json`, writes `/run/proxy.env` |
| entrypoint | none | spool reader and result writer |

s6-overlay supervises the services. Start order: `init-proxy` (oneshot) completes before the Playwright services and the entrypoint start; the entrypoint does not depend on the Playwright services in s6 and instead waits for their TCP answers itself before fetching.

The trimmed list above (no Firecrawl API, worker, PostgreSQL, RabbitMQ or Redis) is the Phase 3 measurement outcome, recorded at the first image build: the synchronous entrypoint path needs none of the queue stack, so the image ships without it; the Docker build re-measures only if its evidence differs.
Measurements from the Phase 3 build and its smoke (`e2e-smoke-tests/container-smoke.sh`; superseded as Docker evidence, kept as the measurement record): two builds from `container/build.lock` gave one digest (sha256:e5a6e02bd2f8ada130deb49b031087b7e96b43253b34d08526ed576760e1cfe7), the image is 1678916132 bytes at that build, the container reached `healthy` in 7 s against the 15 s ready timeout, memory after both-engine test scrapes was 578293760 bytes current with 632532992 bytes peak since start, and the container exited 0 on the end marker.
A later rebuild for the init-proxy environment fix (the oneshot loads the container environment s6-overlay recorded, see Entrypoint) again gave one digest from two builds at the init-proxy rebuild (sha256:581627c785e4efc3daa5a8b59412bea9e5c1664b92d20d08167b168f7a382419), at 1678916067 bytes. A later rebuild for css-what 8.1.0 (the entrypoint npm override `^8.1.0`, locked at 8.1.0 in `container/entrypoint/package-lock.json`) again gave one digest from two builds at the css-what rebuild (sha256:0372b4519c4b1c02ff2ab6ad5c11bd8aa61423a885a93c612c4cd89247bf2987), at 1679430692 bytes; that digest was the reference named in the container definition at that build.
The Docker rebuild gave one digest from two builds (sha256:d83f28a284e78c79e78d3ee5c31cf2595961c6272c863938d8ef0da6d1fb4bfb), at 2253040433 bytes; that digest was the reference named in the container definition at that build. The two builds together peaked at 8490652 KiB of extra host disk (sampled every 5 s). The container smoke under Docker reached `healthy` in 6 s, printed 1.207GiB usage after both-engine scrapes, and exited 0 on the end marker.
The current reference named in the container definition is `sha256:58ff6bae41c9098f2342fe343d16602620c578b9052e23e9eb70ff58d13be489` at 539184737 bytes from the GitHub Actions two-build proof run 49697486928, which passed the pin checks, image metadata, container smoke, container contract, P15 non-root process checks and P16 startup-failure exit checks.
Queue scaling beyond the one-container batch model would revisit this list by spec change.

The Playwright service is Firecrawl's `apps/playwright-service-ts`, patched at the launch call and in the scrape response (`container/patches/playwright-service.patch`): `BROWSER=chromium` launches `CHROMIUM_PATH` with `--disable-features=DnsOverHttps` and no host-resolver rule (that rule breaks IP-literal resolution in the pinned Chromium build; the runtime `resolv.conf` lists `127.0.0.1` from the definition `--dns 127.0.0.1`, the image carries no resolver config, and the proxy context keeps local name resolution off, see Network); `BROWSER=firefox` launches Playwright's Firefox with its default content sandbox; neither browser launches with `--no-sandbox` or the sandbox preference override.
The image creates a dedicated non-root user `webmoat` (uid 10001); the entrypoint, init-proxy and both Playwright services run as that user (the s6-overlay init and supervisor stay root to drop privileges), while the definition's `--cap-drop ALL` with only `--cap-add SETUID`, `--cap-add SETGID` and `--cap-add KILL` returned for that drop and stop, plus `--no-new-privileges` and `--read-only`, carry the container policy; scrape responses gain `finalUrl` and the error message (the direct service returns neither, and the entrypoint mapping needs both); the service registers a SIGTERM shutdown beside its SIGINT one (close the browser with a 2 s bound, then exit), and both Playwright s6 services carry a 5000 ms `timeout-down`, so the end marker exits the container promptly with code 0. The two instances share the same patched service code.

## Entrypoint

1. `init-proxy` reads `in/batch.json` and writes `/run/proxy.env` on tmpfs under `/run`, with `PROXY_SERVER` taken from the recorded container environment under `/run/s6/container_environment` (because oneshot services do not inherit it), preferring `PROXY_SERVER` if set and otherwise falling back to the definition-carried `HTTP_PROXY`/`HTTPS_PROXY` advertise value; `PROXY_USERNAME=batch` and `PROXY_PASSWORD=<tag>` are written only when both a server and the batch tag are present (with a server but no tag only `PROXY_SERVER` is written, and with no server no proxy variables are written). The Playwright services read it at start. Its root wrapper prepares `/run/webmoat`, makes `/tmp` mode 1777 and owns `/run/proxy.env` for `webmoat`, then runs `init-proxy` as `webmoat`. A missing `in/batch.json` after 15 s exits 3; the wrapper writes that exit code and halts the container with code 3.
2. Before waiting for the services, the entrypoint waits up to 10 s for `in/batch.json` (still missing is exit 3; normally `init-proxy` has already gated on it). Then wait for both Playwright services to answer on their ports, bounded at 15 s; when they still do not answer the entrypoint exits 3 and the finish hook halts the container with code 3. The definition's 15 s readiness probe remains the owner's readiness bound and releases and removes the container on timeout.
3. Read the task files sorted by mtime with filename tie-break. For each task, fetch its URLs serially, one scrape call per URL, each call in a fresh browser context:
   - check the task deadline before the first fetch and again before each URL; a passed deadline gives that URL an `expired` entry and no fetch;
   - `engine: "chromium"` calls `POST http://127.0.0.1:3000/scrape` on the Chromium Playwright service directly;
   - `engine: "firefox"` calls `POST http://127.0.0.1:3001/scrape` on the Firefox Playwright service directly;
   - the body is `{"url": <url>, "wait_after_load": 1000, "timeout": <remaining ms, at most 30000>}`.
4. Map each response to that URL's `pages` entry in the result envelope in `docs/specsheet/02-webmoat.md` section 7: `body` is the returned HTML, `charset` is `utf-8`, `finalUrl` and `statusCode` come from the Playwright service response, `bytes` is the HTML byte count, `fetchedAt` is now. The service reports the final URL, not the redirect chain; `redirects` holds that one URL.
5. Extract hidden text from the HTML with cheerio and write it to that page's `hidden`: HTML comments, elements marked by the `hidden` attribute, `aria-hidden="true"`, inline `display:none`, `visibility:hidden`, `opacity:0`, zero-size or off-screen style, and attribute carriers `alt`, `title`, `aria-label`, `data-*` and meta `content`. The capture body keeps title element text, input value and placeholder, cite, aria-describedby targets, SVG `desc`/`title`/`text`/`foreignObject`, stylesheet and inline hiding rules, JSON-LD and microdata text and multi-turn prose; the entrypoint does not add those to `hidden`, and the body does not carry computed-style hidden markers for colour camouflage, tiny font, clipping, occlusion or scale-zero (container-contract check below).
6. Check each page body against the spool task file's `maxBytes` (the spool translation of intake `budget.bodyBytes`) per page; an oversized body is that page's `error` entry with code `oversize`. Measure the final serialized `JSON.stringify` result in UTF-8 bytes, including hidden entries and JSON escaping, against `perFileBytes` from `batch.json`; a page that would cross it becomes an `oversize` entry with its body dropped, and later pages are still tried, and the hidden list is capped in UTF-8 bytes under the 32 KiB hidden cap.
7. When the task's pages finish, write `out/<task-id>.json.part` and rename it atomically to `out/<task-id>.json`. Update `/run/webmoat/heartbeat` every 2 s from an independent timer that runs through idle waits and in-flight fetches alike.
8. On `in/end` with no pending task, stop the services and exit 0. The entrypoint finish hook writes the entrypoint exit code (or 128 plus the signal number when killed) to `/run/s6-linux-init-container-results/exitcode` and halts the supervision tree, so a startup failure exits the container nonzero (3) and a normal end exits 0. Never delete request or result files.

Per page, the error mapping is: Firecrawl timeout to `timeout`, a refused or blocked main frame to `blocked`, a browser launch failure to `engine`, any other response failure to `nav`. A subresource denial is logged and does not fail the page.

## Network

- Nothing is published from the container. The shipped s6 scripts and patch set only `PORT` (3000/3001) and do not pin a listen host; the entrypoint and healthcheck reach the Playwright services at `127.0.0.1:3000/3001`.
- The container has no resolver and no usable nameserver. The image carries no resolver config; the definition start argv passes `--dns 127.0.0.1`, so the runtime `/etc/resolv.conf` lists `127.0.0.1` from that flag (where nothing listens) instead of host nameservers, and `--add-host host.docker.internal:host-gateway` gives the proxy advertise name its host gateway entry. Chromium launches with DNS over HTTPS disabled and no host-resolver rule, and its browser context carries only the Playwright service's proxy, so host names travel to the proxy unresolved; Firefox runs with the same proxy context. Every browser request goes through webmoat's egress listener.
- The Playwright services read whichever of `PROXY_SERVER`, `PROXY_USERNAME` and `PROXY_PASSWORD` `init-proxy` wrote to `/run/proxy.env` before they start (all three only when a server and the batch tag are present). Both services run with `ALLOW_LOCAL_WEBHOOKS=TRUE`, which delegates destination vetting to webmoat's egress listener: the service's own local-address guard would resolve names inside the container, where no resolver exists.
- The browsers reach the internet only through webmoat's egress listener: the definition carries the proxy environment and both Playwright services run with the proxy context from `init-proxy` (spec 02 section 8). The container network is a regular Docker network (`webmoat-net`). On Docker Desktop the listener binds host loopback and the advertise host is `host.docker.internal`, resolved in the container through the definition `--add-host host.docker.internal:host-gateway` entry and forwarded by Docker Desktop to the host listener; on a native Linux Docker host the listener binds the network gateway address. The image installs no firewall rules of its own. No TLS interception. The egress smoke proves name resolution fails in the container and a fetch succeeds through the listener; under Docker it passed with the listener reachable at `host.docker.internal`.
- Mounts: the spool `in/` read-only and `out/` writable, and nothing else from the host. The container services and both browsers run as the non-root user `webmoat` (uid 10001), so the host spool mounts must be readable by that user and `out/` writable by it (Docker Desktop binds are world-writable; on a native Linux host the spool ownership must grant uid 10001 access). The spec 01 runtime isolation flags (no added privileges, all capabilities dropped, `no-new-privileges`, read-only root filesystem with tmpfs for service data and browser profiles) are carried by the definition's start argv in both modes; the Docker spool and standalone smokes prove the mount access, where webmoat must be able to read and delete results and the container cannot write `in/`.

## Readiness

The image runs `HEALTHCHECK` every 5 s, timeout 2 s, start period 10 s, retries 3. The command `/usr/local/bin/healthcheck` exits 0 only when:

- `/run/webmoat/heartbeat` is at most 15 s old;
- `/spool/in` exists and is readable;
- TCP connects succeed to 3000 and 3001.

It never renders a page. The bridge's declared probe reads the health status; the container must reach `healthy` inside the container definition's 15 s `readyTimeoutMs`. The Phase 3 build reached `healthy` in 7 s and the Docker container smoke reached `healthy` in 6 s inside that timeout on the target hardware; if it is missed, the start period and the definition `readyTimeoutMs` change together as a spec change on both sides (step 8.6).

## Build

1. Base `ubuntu:26.04` by digest; apt packages shipped from the dated snapshot (the discarded build stage bootstraps `ca-certificates` from the default archive before the snapshot is configured).
2. Node.js 22, pnpm, s6-overlay and the pinned Firecrawl source.
3. The Playwright service built with pnpm and patched for the two browser instances (see Services).
4. Playwright 1.58.1, ungoogled Chromium from the pinned portable archive and Playwright's Firefox build.
5. Entrypoint code installed at `/opt/entrypoint/entrypoint.mjs`; `init-proxy.mjs`, `init-proxy-run` and `healthcheck` installed under `/usr/local/bin`; s6 runs `init-proxy` before the Playwright services.
6. The container smoke in `e2e-smoke-tests/` (entered through `run-linux.sh` and `run-windows.ps1` there) starts the image, renders one local page with each engine and writes one PNG per engine (compared against a size threshold), checks the spool result (one `pages` entry per URL), the health status and the empty nameserver list, and exits non-zero on failure.

Direct tarball downloads are SHA256-pinned in `build.lock`; apt packages are version-pinned from the dated snapshot, and Firefox comes from the pinned Playwright revision through the ubuntu24.04 platform override with its installed browser tree SHA256-pinned in `build.lock` (`FIREFOX_SHA256`) and verified after install so a mismatch fails the build. The installed entrypoint package version is checked against `CHEERIO_VERSION`, the patch hunks are strict-aligned, and the base image default is compared fixed-string. The Docker build takes the pinned epoch as the `SOURCE_DATE_EPOCH` build argument with `rewrite-timestamp=true` on the image exporter, runs detached with logs, and runs twice; the two image digests must match. The Docker build keeps the `HEALTHCHECK` instruction in the image config (the probe reads the resulting health status), and generated files whose bytes embed the build time or a random value (apt and fontconfig caches, the dbus machine-id, pnpm stamps, the Node compile cache) are removed or rewritten to the pinned epoch during the build.

## Verification

- `init-proxy` writes the batch password value before the Playwright services start.
- Both engines return HTML for a listed host; the entrypoint writes a valid result envelope with one `pages` entry per requested URL.
- Hidden text is present for a page with hidden elements.
- Container-contract fixtures (`e2e-smoke-tests/container-contract.sh`, entered through `run-linux.sh` or `run-windows.ps1` `container-contract`) fetch attribute-carriers, SVG-routing, computed-hiding and structured-and-sequence pages in both engines and assert what the body carries and what `hidden[]` omits: body retains title element text, input value and placeholder, cite, aria-describedby targets, SVG `desc`/`title`/`text`/`foreignObject`, stylesheet and inline hiding markup, JSON-LD and microdata text and multi-turn prose; `hidden[]` carries the inline hidden markers (`display:none`, `visibility:hidden`, `opacity:0`, zero-size, off-screen, hidden attribute, aria-hidden), existing attribute carriers and HTML comments (`comment` entries) only; computed-style hiding forms are not hidden markers.
- The healthcheck fails when the heartbeat is stale and passes when the services are up.
- A blocked main frame maps to `blocked` for that page without failing the task's other pages; a missing service fails readiness.
- Name resolution fails inside the container, and a fetch through the listener succeeds; browser traffic is configured to use only the listener.
- The build runs twice and produces one digest.

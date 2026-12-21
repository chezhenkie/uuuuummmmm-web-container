# 05-browser-runtime.md - Playwright bundled with Firecrawl

## Bundling and roles

Playwright is bundled with Firecrawl, not a separate product. In Firecrawl `v2.11.162`, `apps/playwright-service-ts` is Firecrawl's own TypeScript service inside the Firecrawl repository, pinned to Playwright 1.58.1, with its own package.json, lockfile and Dockerfile. It exposes only `GET /health` and `POST /scrape` today, and Firecrawl's API uses it as the rendering engine behind `PLAYWRIGHT_MICROSERVICE_URL`. Full upstream detail is in [../firecrawl-info/03-firecrawl-playwright.md](../firecrawl-info/03-firecrawl-playwright.md).

The current container runs two instances of that service: `playwright-chromium` on port 3000 with ungoogled Chromium via `CHROMIUM_PATH`, and `playwright-firefox` on port 3001 with Playwright's patched Firefox build. Playwright 1.58.1 corresponds to Chromium 145.0.7632.6, Firefox 146.0.1 and WebKit 26.0; WebKit is not installed in the image. Chromium is the default engine; Firefox exists for sites that behave differently by engine and costs one pinned build rather than a second stack.

## Engine launch and sandbox

Chromium launch uses `executablePath: process.env.CHROMIUM_PATH`, headless mode, `--disable-dev-shm-usage` and `--disable-features=DnsOverHttps`; the host-resolver rule is omitted because it breaks IP-literal resolution in the pinned build. Firefox launches through `firefox.launch({headless:true})` from the Playwright package. Profiles and `/tmp` live on tmpfs.

Sandbox facts and target rule: Playwright 1.58.1 appends `--no-sandbox` to Chromium unless `chromiumSandbox: true` is passed. Firecrawl's `api.ts` does not pass it and explicitly adds `--no-sandbox` and `--disable-setuid-sandbox`, so the current Chromium runs unsandboxed even though a patch removes the literal flag; Firefox keeps its sandbox. The target runtime must pass `chromiumSandbox: true`, remove the explicit no-sandbox flags, and verify unprivileged user namespaces, seccomp or the container security profile. A launch error naming namespaces or the sandbox means the host or container disallows it; do not silently fall back to unsandboxed Chromium.

## Current Playwright service `POST /scrape` JSON format

`POST /scrape` accepts only `url`, `wait_after_load` (default 0), `timeout` (default 15000), `headers`, `check_selector` and `skip_tls_verification` (default false). The service launches a shared browser, creates a fresh context per request with a random user agent unless overridden in headers, a 1280x800 viewport, blocked service workers, the configured proxy, an unconditional ad-domain abort list and optional media blocking, then navigates with `waitUntil: "load"`, waits `wait_after_load`, optionally waits for `check_selector`, and returns only `{content, pageStatusCode, contentType, pageError?}`. No session, action, screenshot, PDF, network-capture or CDP route exists.

The Firecrawl API's Playwright engine sends only `{url, wait_after_load, timeout, headers, skip_tls_verification}` and never sends `check_selector`; its engine feature matrix marks actions, screenshots, PDF, location, mobile and branding unsupported. Requests for actions without a capable engine fail HTTP 400 `SCRAPE_ACTIONS_NOT_SUPPORTED` ("Actions require Fire Engine (fire-engine) to be enabled"). Firecrawl's `/v2/browser`, `/v2/interact` and `/v2/scrape/{jobId}/interact` are clients of an unshipped external Browser service and are unavailable locally.

## Target browser control surface

All browser control below exists in Playwright 1.58.1 and runs locally with the browsers already in the image; none is exposed by the current product. The target exposes it through Firecrawl's bundled Playwright inside the container, with host validation, caps and screening in webmoat.

| Capability group | Required Playwright operations |
|---|---|
| Outputs and artifacts | `page.screenshot` and `locator.screenshot` with fullPage, clip, mask, omitBackground, PNG or JPEG quality, animations, caret, scale, style and timeout; Chromium `page.pdf` with format, margins, scale, background, headers and footers, page ranges, outline; `locator.ariaSnapshot`; tracing with screenshots, DOM snapshots and network; video recording; HAR recording and replay. |
| Interaction | click, dblclick, hover, tap, check, uncheck, fill, clear, press, pressSequentially, selectOption, setInputFiles, dragTo, dispatchEvent, focus, blur, scrollIntoViewIfNeeded; keyboard down/up/press/type/insertText; mouse move/down/up/click/dblclick/wheel; touchscreen tap. There is no dedicated scroll call. |
| Dialogs, downloads, files and tabs | Dialog event with accept prompt text or dismiss; downloads with path, saveAs, suggested filename, stream, cancel, delete and failure; file chooser and buffer uploads; popups, tabs, opener, back, forward and reload. |
| Frames and workers | `page.frames()`, `frame`, `frameLocator`, `contentFrame()`, action and evaluate inside child frames; workers and `worker.evaluate`; service workers are Chromium only. |
| Locators and readers | CSS, role, text, label, placeholder, alt text, title and test-id locators; filter, has, hasNot, nth, first, last; ariaSnapshot, boundingBox, visibility and state checks, attributes, innerHTML, innerText, textContent and inputValue. |
| JavaScript control | `evaluate`, `evaluateHandle`, selector evals, locator, frame and worker evaluate; addInitScript, addScriptTag, addStyleTag; exposeFunction and exposeBinding; `page.clock` and `context.clock` install, setFixedTime, setSystemTime, pauseAt, resume, runFor, fastForward. |
| Waits and navigation | waitForSelector and locator waitFor with attached, detached, visible and hidden states; waitForFunction; waitForURL; waitForLoadState including domcontentloaded and networkidle; waitForRequest, waitForResponse, waitForEvent; back, forward, reload. |
| Network control | request, response, requestfinished, requestfailed and websocket events; headers, status, body, JSON, redirect chain, timings and sizes; route, unroute, unrouteAll with continue, abort, fallback, fetch and fulfill; routeWebSocket; HAR replay; APIRequestContext through `playwright.request` or context request. |
| Context and emulation | viewport, screen, deviceScaleFactor, hasTouch, isMobile, userAgent, locale, timezoneId, geolocation, permissions, colorScheme, reducedMotion, forcedColors, contrast, offline, javaScriptEnabled, extraHTTPHeaders, httpCredentials, clientCertificates, ignoreHTTPSErrors, bypassCSP, baseURL, serviceWorkers, proxy, storageState and acceptDownloads; runtime setters. |
| Sessions and state | cookies add, read and clear; storageState export and import with cookies, localStorage and optional IndexedDB; sessionStorage through evaluate or init script; launchPersistentContext; multiple isolated contexts. |
| Launch controls | custom user agent, launch args, ignoreDefaultArgs, slowMo, downloadsPath, tracesDir, firefoxUserPrefs, chromiumSandbox true and per-context proxy instead of a second proxy hop. |
| CDP and engine limits | Chromium-only CDP sessions, PDF, service workers, browser-level tracing, coverage and branded channels; Firefox rejects isMobile, has no CDP and uses the patched protocol; WebKit is not installed. |

## Exposing control through Firecrawl's bundled Playwright

The rebuild architecture must choose and document one integration route for owner approval. All routes keep Firecrawl as the centre and keep browser work inside the disposable container.

- Extend Firecrawl's `apps/playwright-service-ts` with bounded browser-control routes and a session manager built from the same Playwright 1.58.1 and Chromium/Firefox setup. Firecrawl's API keeps using `/scrape`; a thin Firecrawl-side facade or the host stack calls the control routes. This keeps one bundled Playwright service and one browser stack.
- Add a browser-control worker inside the same Firecrawl container stack, built from Firecrawl's bundled Playwright package and browsers with its own port and entrypoint. A separate process keeps long-lived sessions from starving the scrape pool, but it remains part of the Firecrawl container stack, not a separate Playwright product.
- Patch Firecrawl's scrape engine path so `/v2/scrape` accepts local actions, screenshots and PDF through the bundled service. This requires API-side schema and result-transform changes and covers scripted one-shot steps, not reusable interactive sessions.

Do not emulate Fire-engine and do not expose raw CDP across the container boundary. Every browser-control endpoint must force traffic through the existing webmoat egress proxy and destination vetting; `ALLOW_LOCAL_WEBHOOKS` must not be used to bypass private-address checks globally. Long-lived sessions need TTL, idle reaping, quotas and a crash cleanup policy. Artifacts (screenshot buffers, PDFs, video, HAR, traces, downloads) return through bounded spool or host-store paths, never as unbounded base64 JSON. Any `exec`-style code route is higher risk than structured actions and needs explicit owner approval plus stronger isolation.

## Verification and troubleshooting

- `node -v` and `node -e "require('playwright')"` work inside the image; `CHROMIUM_PATH` names an existing executable; both engines launch headless and the existing smoke writes one PNG per engine. Note the current smoke launches Chromium without `chromiumSandbox: true`; the target smoke must verify the sandbox flag and process state.
- A wrong executable path fails with `Executable doesn't exist`; a Playwright/browser major version mismatch produces a protocol error; a missing namespace or seccomp permission produces a sandbox launch error.
- A blank screenshot at the expected size means fonts or animations were not settled; wait for load and `document.fonts.ready` or disable animations. Synthetic hidden text can be captured through `page.evaluate` or ARIA snapshots where computed styles matter.
- Verification checklist: both engines pass the `container-smoke` and `container-contract` checks; Chromium genuinely runs sandboxed; browser control covers every required group; every request goes through webmoat egress; artifacts obey caps and screening; sessions expire cleanly; container exit leaves no leftover browser or profile state.

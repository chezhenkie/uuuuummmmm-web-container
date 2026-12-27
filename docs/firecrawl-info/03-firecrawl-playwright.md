# Firecrawl bundled Playwright and browser control

Playwright is bundled with Firecrawl, not a separate product. At Firecrawl `v2.11.162`, `apps/playwright-service-ts` is a TypeScript microservice inside the Firecrawl repository with its own `package.json` (`"playwright": "^1.58.1"`, lockfile resolves `playwright@1.58.1` and `playwright-core@1.58.1`), its own pnpm lockfile and a Dockerfile running `node:22-slim` with `pnpm exec playwright install chromium --with-deps`. Upstream installs only Chromium; this project also pins Playwright's Firefox build for the second engine.

Sources: `https://github.com/firecrawl/firecrawl/tree/v2.11.162/apps/playwright-service-ts` (`package.json`, `pnpm-lock.yaml`, `Dockerfile`, `api.ts`). Playwright docs and code at `https://github.com/microsoft/playwright/tree/v1.58.1`.

## What Firecrawl's service exposes today

The service listens on port 3000 and exposes only `GET /health` and `POST /scrape`. `/scrape` accepts exactly `url`, `wait_after_load` (default 0), `timeout` (default 15000), `headers`, `check_selector` and `skip_tls_verification` (default false). There are no session, action, screenshot, PDF, network-capture or CDP routes.

`api.ts` launches one shared headless Chromium with `--no-sandbox --disable-setuid-sandbox --disable-dev-shm-usage --disable-gpu` and related flags, creates a fresh context per request (random user agent unless overridden in headers, 1280x800 viewport, `serviceWorkers: "block"`, configured proxy, ad-domain blocking, optional media blocking), navigates with `waitUntil: "load"`, optionally waits and waits for `check_selector`, then returns only `{content, pageStatusCode, contentType, pageError?}`.

The Firecrawl API's `scrapeURLWithPlaywright` posts only `{url, wait_after_load, timeout, headers, skip_tls_verification}` and never sends `check_selector`; it expects the four-field response above and parses JSON when `contentType` is `application/json`. Its engine feature matrix sets `actions`, `screenshot`, `pdf`, `location`, `mobile` and `branding` false and supports only `waitFor` and `skipTlsVerification`. Actions without a Fire-engine engine fail HTTP 400 `SCRAPE_ACTIONS_NOT_SUPPORTED`; screenshot or branding requests fail engine selection or branding unsupported.

## Firecrawl Browser and Interact are external clients

Firecrawl v2.11.162 has routes `/v2/browser` (aliases `/v2/interact`), execute, replay and delete, plus `/v2/scrape/:jobId/interact`. They need `BROWSER_SERVICE_URL` and `BROWSER_SERVICE_API_KEY`; the client calls `/browsers`, `/browsers/:id/exec`, `/browsers/:id/recording` and `/browsers/:id/recording/:pageId` (HLS). No such browser service exists in the repo or Compose. Browser creation returns 503 without `BROWSER_SERVICE_URL`; `scrapeInteractController` returns 501 unless `USE_DB_AUTHENTICATION === true`, and it uses a cloud Gemini model for prompt mode.
Firecrawl docs list Browser, Interact, screenshots and page actions as Cloud-only; self-host docs say screenshots and page actions require Fire-engine.

Upstream main at `v2.11.981` still has only `/health` and `/scrape`, still installs only Chromium, adds no browser-control service to Compose, and moves the Playwright dependency to `^1.66.0`. No official source shows self-host support added.

## Playwright 1.58.1 local control surface

All items below are in Playwright 1.58.1 and run locally with the browsers in the image, except where engine limits are stated. None is exposed by the current container runtime.

**Screenshots and documents.** `page.screenshot({fullPage, clip, mask, maskColor, omitBackground, type:"png"|"jpeg", quality, animations:"disabled"|"allow", caret, scale:"css"|"device", style, path, timeout})` and `locator.screenshot(...)` for element capture; `omitBackground` does not apply to JPEG. Chromium `page.pdf({format, width, height, margin, scale, landscape, printBackground, displayHeaderFooter, headerTemplate, footerTemplate, pageRanges, preferCSSPageSize, tagged, outline, path})`. Playwright 1.58.1 browsers are Chromium 145.0.7632.6, Firefox 146.0.1 and WebKit 26.0; WebKit is not installed in the image.

**Locators and readers.** `page.locator`, `getByRole`, `getByLabel`, `getByPlaceholder`, `getByText`, `getByAltText`, `getByTitle`, `getByTestId`, `frameLocator`, CSS, XPath and text selectors, `filter({has,hasText,hasNot,hasNotText})`, `and`, `or`, `nth`, `first`, `last`, strict mode, `ariaSnapshot`, `count`, `textContent`, `innerText`, `allTextContents`, `inputValue`, `getAttribute`, `boundingBox` and visibility checks; `selectors.register` and `selectors.setTestIdAttribute`.

**Actions and input.** `click`, `dblclick`, `fill`, `clear`, `press`, `pressSequentially` (`type` deprecated), `hover`, `check`, `uncheck`, `setChecked`, `selectOption`, `setInputFiles`, `dragTo`, `tap`, `focus`, `blur`, `scrollIntoViewIfNeeded`, `dispatchEvent` and `waitFor`. There is no dedicated scroll call; use `mouse.wheel`, `scrollIntoViewIfNeeded`, keyboard paging or `evaluate`. Keyboard `down/up/press/type/insertText`; mouse `move/down/up/click/dblclick/wheel`; touchscreen `tap` with `hasTouch`.

**Dialogs, downloads, files, tabs and frames.** Dialog event with `accept(promptText)` or `dismiss()`; downloads give `path`, `saveAs`, `suggestedFilename`, `createReadStream`, `cancel`, `delete`, `failure`; file choosers and `setInputFiles` accept paths or `{name,mimeType,buffer}` payloads; popups and tabs via `context.on("page")`, `page.on("popup")`, `waitForEvent("popup")`, `context.pages()/newPage()` and `page.opener()`; frames via `page.frames()`, `frame`, `frameByUrl`, `frameLocator`, `locator.contentFrame()`; workers via `page.workers()`, `page.on("worker")`, `worker.evaluate`, `context.serviceWorkers()` (Chromium only).

**JavaScript and clock.** `evaluate`, `evaluateHandle`, selector evals, `locator.evaluate/evaluateAll`, `frame.evaluate`, `worker.evaluate`; `addInitScript`, `addScriptTag`, `addStyleTag`; `exposeFunction` and `exposeBinding` on page or context; `page.clock` or `context.clock` with `install`, `setFixedTime`, `setSystemTime`, `pauseAt`, `resume`, `runFor`, `fastForward`.

**Waits and navigation.** `waitForSelector` and `locator.waitFor` (attached, detached, visible, hidden), `waitForFunction`, `waitForURL`, `waitForLoadState` (`load`, `domcontentloaded`, `networkidle`), `waitForRequest`, `waitForResponse`, `waitForEvent`; back, forward, reload and `waitForTimeout` (discouraged).

**Network.** Events `request`, `response`, `requestfinished`, `requestfailed`, `websocket`; Request and Response readers for URL, method, headers, post data, status, body, JSON, text, timing, sizes and redirects; `page.route` and `context.route` with `abort`, `continue`, `fallback`, `fetch` and `fulfill({status,headers,contentType,body,bodyBytes,json,path,response})`; `unroute`, `unrouteAll`, `routeWebSocket`; HAR recording via `newContext({recordHar:{path,content,mode,urlFilter}})` and replay via `routeFromHAR(har,{url,notFound:"abort"|"fallback",update,updateMode,updateContent})`.
Routing disables the HTTP cache and does not intercept service-worker requests unless `serviceWorkers:"block"`. `playwright.request` or `page.request`/`context.request` exposes `get/post/put/patch/delete/head/fetch`, `storageState` and `dispose`.

**Tracing and video.** `context.tracing.start({screenshots,snapshots,sources,name,title})`, `startChunk`, `stopChunk`, `stop({path})`, `group` and `groupEnd`; `newContext({recordVideo:{dir,size}})` then `page.video().saveAs/path/delete`. HAR, video and trace flush at `context.close()`.

**State and emulation.** `cookies`, `addCookies`, `clearCookies`, `storageState({path,indexedDB:true})`, `newContext({storageState})`, `launchPersistentContext(userDataDir, options)`. Context options include `viewport`, `screen`, `deviceScaleFactor`, `isMobile`, `hasTouch`, `userAgent`, `locale`, `timezoneId`, `geolocation`, `permissions`, `colorScheme`, `reducedMotion`, `forcedColors`, `contrast`, `offline`, `javaScriptEnabled`, `extraHTTPHeaders`, `httpCredentials`, `clientCertificates`, `ignoreHTTPSErrors`, `bypassCSP`, `baseURL`, `serviceWorkers`, `proxy`, `storageState` and `acceptDownloads`; runtime `setViewportSize`, `emulateMedia`, `setGeolocation`,
`grantPermissions`/`clearPermissions`, `setOffline`, `setExtraHTTPHeaders` and `setDefaultTimeout`; launches accept `headless`, `args`, `channel`, `executablePath`, `chromiumSandbox`, `downloadsPath`, `tracesDir`, `proxy`, `firefoxUserPrefs` and `env`.

**CDP and engine limits.** `context.newCDPSession(page|frame)`, `browser.newBrowserCDPSession()` and `browserType.connectOverCDP()` work on Chromium only; `cdp.send`, `on` and `detach`. PDF, CDP, service workers, browser-level tracing, coverage and branded channels are Chromium-only in 1.58.1. Firefox rejects `isMobile`, has no CDP and uses Playwright's patched protocol. WebKit is not installed. `page.accessibility` does not exist in 1.58.1; use `locator.ariaSnapshot()`.

## Exposing direct control through Firecrawl's bundled Playwright

The product must keep Firecrawl as the centre and expose browser control through Firecrawl's bundled Playwright and browser layer inside the container, without cloud services. The architecture plan must choose and document one of these routes for owner approval; none is built yet.

- Extend Firecrawl's `apps/playwright-service-ts` with bounded browser-control routes and a session manager, built from the same Playwright 1.58.1 and Chromium/Firefox setup. The Firecrawl API keeps calling `/scrape`; the host stack calls the control routes directly or through a thin Firecrawl-side facade. This keeps one bundled Playwright service and one browser stack.
- Add a browser-control worker inside the same Firecrawl stack, built from Firecrawl's bundled Playwright package and browsers, with its own port and entrypoint. It must stay inside the container boundary and pass every artifact through webmoat screening and byte budgets. A separate process avoids long sessions starving the scrape pool, but it is still part of the Firecrawl container, not a separate Playwright product.
- Patch Firecrawl's scrape engine path so `/v2/scrape` accepts local actions, screenshots and PDF through the bundled service. That requires API-side schema and result-transform changes, not only service changes, and covers scripted one-shot steps rather than reusable interactive sessions.

Do not implement or emulate Fire-engine, and do not expose raw CDP across the container boundary. Any browser-control endpoint must reuse the existing proxy and destination-vetting context rather than launching a bare browser.

## Pitfalls

**Sandbox.** Playwright's `chromiumSandbox` defaults to false and its Chromium launcher adds `--no-sandbox` unless `chromiumSandbox: true` is passed. Firecrawl additionally passes `--no-sandbox` and `--disable-setuid-sandbox` explicitly. The current container therefore runs Chromium unsandboxed even though a patch removes the literal flag; Firefox keeps its sandbox. The target runtime must pass `chromiumSandbox: true`, remove the explicit no-sandbox flags and verify user namespaces, seccomp or the container security profile. Arbitrary code execution plus unsandboxed Chromium is especially dangerous.

**SSRF and egress.** `api.ts` forces browser traffic through a local `proxy-chain` hop and a route guard that rejects non-unicast hosts unless `ALLOW_LOCAL_WEBHOOKS` is true; that flag disables private-address checks across the stack. With `PROXY_SERVER`, the upstream proxy resolves names again, so destination filtering must sit at webmoat's egress listener. The project already runs browsers through webmoat's egress proxy; new control routes must keep that path and must not bypass it for local or loopback targets.
Current egress allows only ports 80 and 443 and denies private, loopback, link-local and CGNAT addresses; supporting local test pages or nonstandard ports needs an explicit, bounded design decision.

**Resources and artifacts.** Compose caps the Playwright service at 2 CPU and 4 GB and declares only a 1 GB tmpfs for `/tmp/.cache`, with no artifact volume. Screenshot and PDF calls return buffers; video and HAR flush on context close; downloads live in temporary storage deleted on close. The service uses `express.json()` with its default body-size limit, so uploads or large scripts need explicit multipart or raw routes and caps. Long-lived sessions need TTL and idle reaping plus quotas separate from the existing `MAX_CONCURRENT_PAGES` scrape semaphore.

## Verification checklist for the target

- Both engines launch and pass the existing smoke; Chromium genuinely runs sandboxed with `chromiumSandbox: true`; Firefox keeps its sandbox.
- Browser control routes cover screenshots, PDF, actions, evaluate, waits, network capture, cookies and storage, traces, video, HAR, downloads and dialogs with explicit caps.
- Every browser request uses webmoat egress only; the container has no usable resolver.
- Artifacts return through webmoat prompt defense screening and byte budgets; no unscreened page bytes or binary artifacts reach the model or record.
- Session TTL, quotas, crash recovery and container exit cleanup are verified.

## Sources

- `https://github.com/firecrawl/firecrawl/tree/v2.11.162/apps/playwright-service-ts` (`package.json`, `pnpm-lock.yaml`, `Dockerfile`, `api.ts`)
- `https://github.com/firecrawl/firecrawl/blob/v2.11.162/docker-compose.yaml`
- `https://github.com/firecrawl/firecrawl/tree/v2.11.162/apps/api/src/scraper/scrapeURL` (`engines/playwright/index.ts`, `engines/index.ts`, `index.ts`)
- `https://github.com/firecrawl/firecrawl/tree/v2.11.162/apps/api/src` (`controllers/v2/browser.ts`, `controllers/v2/scrape-browser.ts`, `routes/v2.ts`, `config.ts`, `lib/scrape-interact/browser-service-client.ts`)
- `https://github.com/firecrawl/firecrawl/blob/v2.11.162/SELF_HOST.md`
- `https://docs.firecrawl.dev/contributing/self-host#self-hosted-feature-support`
- `https://docs.firecrawl.dev/features/interact`
- `https://docs.firecrawl.dev/features/browser`
- `https://github.com/microsoft/playwright/tree/v1.58.1/docs/src/api`
- `https://github.com/microsoft/playwright/tree/v1.58.1/packages/playwright-core/src/server`

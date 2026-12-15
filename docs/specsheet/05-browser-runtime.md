# 05-browser-runtime.md - Playwright with ungoogled Chromium and Firefox

Playwright (https://github.com/microsoft/playwright) controls a browser over the Chrome DevTools Protocol (https://chromedevtools.github.io/devtools-protocol/). Any Chromium based build that implements the protocol can serve as the target, including ungoogled Chromium, which is Chromium built without Google services and proprietary components. With such a browser present, Playwright needs no browser download of its own.
Firecrawl uses this browser stack inside a Docker container. Firecrawl, Playwright, ungoogled Chromium and Firefox run only inside that container; no host process runs them.

## Image inputs

The image build installs fixed versions of Firecrawl, which includes Playwright, and the ungoogled Chromium and Firefox builds at the revisions the package expects. Direct tarball downloads are SHA256-pinned in `build.lock` (apt is version-pinned from the dated snapshot, with a discarded-stage bootstrap exception) and installed at build time. The running container needs no apt, npm or browser release host.

The Chromium build is taken from a pinned portable archive at a fixed path and exposed as `CHROMIUM_PATH`. Distribution packages, PPAs and Flatpak are not used: none gives a checksum-pinned artifact at a fixed path, and the build must reproduce from the same pins. The image carries the shared libraries the build needs (`libnss3`, `libatk1.0-0t64`, `libgbm1`, `libxkbcommon0`); a portable build on the minimal base otherwise fails at startup naming the missing soname.
The command `npx playwright install` is not used for Chromium, because it downloads a Chromium build into a cache directory; the pinned `CHROMIUM_PATH` executable replaces that purpose. Firefox is installed at build time by `PLAYWRIGHT_HOST_PLATFORM_OVERRIDE=ubuntu24.04-x64 PLAYWRIGHT_BROWSERS_PATH=/opt/playwright pnpm exec playwright install firefox` at the pinned Playwright revision, because Playwright 1.58.1 registers no ubuntu26.04 Firefox host; the installed browser tree is SHA256-pinned in `build.lock` (`FIREFOX_SHA256`) and a mismatch fails the build.

Firefox is Playwright's own build at the pinned revision. A stock Firefox package cannot substitute, because Playwright's Firefox speaks a patched protocol. WebKit has no independent build to point at. Only Chromium based builds are interchangeable between distributions.

## Launch

Playwright takes the executable as a launch option:

```js
const { chromium } = require("playwright");

const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM_PATH,
  headless: true,
  args: ["--disable-dev-shm-usage", "--disable-features=DnsOverHttps"]
});
```

`channel` is not used. It discovers installed branded browsers by name, while the image has one Chromium build at one path.

## Engine switch

Changing the engine is a change of import and launch call:

```js
const { firefox } = require("playwright");
const browser = await firefox.launch({ headless: true });
```

Firefox runs from the Playwright package, so it needs no path. Chromium takes `executablePath`; the image sets `CHROMIUM_PATH`, the `playwright-chromium` s6 service exports it, and the patched Playwright service passes `process.env.CHROMIUM_PATH` as the launch option.

## Sandbox

Chromium sandboxes itself with unprivileged user namespaces. A kernel or distribution that disables them makes the browser refuse to start. Enable the namespaces where possible. The container runs the entrypoint, init-proxy and both Playwright services as the dedicated non-root user `webmoat` (uid 10001); s6-overlay init and supervision stay root and drop privileges per service. The Chromium namespace sandbox and the Firefox content sandbox stay enabled, with no `--no-sandbox` flag and no `security.sandbox.content.level` override. `--disable-dev-shm-usage` is required because the default shared memory mount is small, and Playwright profiles and `/tmp` are kept on the tmpfs mounted at `/tmp`.

## Verification

One launch, printing the version the browser reports:

```js
const { chromium } = require("playwright");

(async () => {
  const browser = await chromium.launch({
    executablePath: process.env.CHROMIUM_PATH,
    headless: true,
    args: ["--disable-dev-shm-usage"]
  });
  console.log(browser.version());
  await browser.close();
})().catch((error) => {
  console.error("FAIL", error.message);
  process.exit(1);
});
```

The output for the pinned build is `145.0.7632.159`. A wrong path produces a launch error from Playwright; missing user namespaces on Linux produce a sandbox error.

## Troubleshooting

- `Executable doesn't exist`: the path is wrong, or the code still requests Playwright's own build.
- Protocol error after an upgrade: the browser major version moved ahead of the Playwright version. The pair is unsupported, so pin both and retest after each upgrade.
- Launch hangs without output: a browser process from an earlier run is still alive. Playwright uses a temporary profile of its own.
- Blank screenshot at the expected size: fonts or animation state not settled. Wait for load and for `document.fonts.ready`.

## Checklist

- `node -v` and `node -e "require('playwright')"` work inside the image.
- `CHROMIUM_PATH` names an existing executable.
- The verification launch prints a version.
- Both engines launch headless and write one PNG in the container smoke.

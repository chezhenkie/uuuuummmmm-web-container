# Playwright with ungoogled Chromium

Playwright (https://github.com/microsoft/playwright) controls a browser over the Chrome DevTools Protocol (https://chromedevtools.github.io/devtools-protocol/). Any Chromium based build that implements the protocol can serve as the target, including ungoogled Chromium, which is Chromium built without Google services and proprietary components. With such a browser present, Playwright needs no browser download of its own. This document covers the browser runtime of the Unified internet access container; the container runs Node only, and the Python snippet below is for a host-side caller.

Paths below are environment variables and standard locations, not paths from one machine.

## Requirements

Node.js LTS with npm, because the Playwright driver is a Node package even when a host-side caller is Python. The playwright npm package. An ungoogled Chromium build. The command `npx playwright install` is not used: it downloads browser builds into a cache directory, and an existing executable replaces that purpose.

## Install ungoogled Chromium

### Windows

Three routes, in order of convenience:

1. Package manager: `winget install eloston.ungoogled-chromium`, with the manifest at https://github.com/microsoft/winget-pkgs/tree/master/manifests/e/eloston/ungoogled-chromium. The build is installed for the current user, with the executable under `%LOCALAPPDATA%\Chromium\Application\chrome.exe`.
2. Portable archive: from https://github.com/ungoogled-software/ungoogled-chromium-windows/releases take `ungoogled-chromium_<version>_windows_x64.zip`, extract it to a directory that will be kept, and run `chrome.exe` from the extracted folder. Nothing is installed and no registry entry is written, so removing the folder removes the browser.
3. Installer: the matching `installer_x64.exe` from the same page, for a normal per-machine installation.

The x86 and arm64 builds exist as well; the architecture must match the Node process that starts the browser. Updating means repeating the chosen route, since ungoogled builds carry no Google updater.

### Linux

1. Debian and Ubuntu: `sudo add-apt-repository ppa:xtradeb/apps` (https://launchpad.net/~xtradeb/+archive/ubuntu/apps), then `sudo apt update` and `sudo apt install ungoogled-chromium`. The binary lands at `/usr/bin/ungoogled-chromium` and updates arrive with the normal package updates. `software-properties-common` provides `add-apt-repository`.
2. Portable build: from https://github.com/ungoogled-software/ungoogled-chromium-portablelinux/releases take the `x86_64` AppImage or the `x86_64` tar.xz. The AppImage needs `chmod +x` and starts directly; the archive is extracted and contains the `ungoogled-chromium` binary and its libraries.
3. Flatpak: `flatpak install flathub io.github.ungoogled_software.ungoogled_chromium` (https://flathub.org/apps/io.github.ungoogled_software.ungoogled_chromium). The application then runs inside the Flatpak sandbox, so the executable that Playwright starts is the wrapper in the exports directory and additional flags are usually needed. The distribution package or the portable build avoids that layer.

Other distributions use their own repository, an AUR package on Arch, or the portable build. The upstream project with build instructions is https://github.com/ungoogled-software/ungoogled-chromium. The check is the same everywhere: `command -v ungoogled-chromium` returns a path.

Distribution packages bring the shared libraries the browser requires. A portable build on a minimal system can lack `libnss3`, `libatk1.0-0`, `libgbm1` and `libxkbcommon0`; the browser names the missing soname at startup.

## Install Playwright

### Windows

1. Node.js: `winget install OpenJS.NodeJS.LTS` or the MSI from https://nodejs.org/en/download. Check `node -v` and `npm -v`.
2. Playwright: `npm install -g playwright`, documented at https://playwright.dev/docs/browsers. Check `node -e "require('playwright')"`.
3. Remove an earlier browser download with `npx playwright uninstall --all`. The npm package stays.

### Linux

1. Node.js and npm from the distribution, or from NodeSource (https://github.com/nodesource/distributions) where the distribution ships a version older than 20.
2. Playwright: `npm install -g playwright`. Where global installs require root, run `npm config set prefix ~/.local` and keep `~/.local/bin` on PATH.
3. The browser download is not used here either.

## Configuration

Playwright takes the executable as a launch option:

```js
const { chromium } = require("playwright");

const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM_PATH,
  headless: true,
  args: ["--force-color-profile=srgb", "--hide-scrollbars"]
});
```

Python, for a host-side caller; the container does not include Python:

```python
import os
from playwright.sync_api import sync_playwright

with sync_playwright() as playwright:
    browser = playwright.chromium.launch(
        executable_path=os.environ["CHROMIUM_PATH"],
        headless=True,
    )
```

A tool that must work on another machine without setup resolves the path in a fixed order:

| Order | Windows | Linux |
|---|---|---|
| 1 | `CHROMIUM_PATH` | `CHROMIUM_PATH` |
| 2 | `%LOCALAPPDATA%\Chromium\Application\chrome.exe` | `ungoogled-chromium` on PATH |
| 3 | `%PROGRAMFILES%\Google\Chrome\Application\chrome.exe` | `chromium` on PATH |
| 4 | `%PROGRAMFILES(X86)%\Microsoft\Edge\Application\msedge.exe` | `google-chrome` on PATH |

An explicit path that does not exist is an error. A silent fallback would let a typo change which browser runs. When nothing is found, the error names the variable and the locations that were searched.

Headless is a launch option, so a separate headless binary is unnecessary. Repeating `--headless` in `args` conflicts with the option.

## Repointing to another browser or install

The launch option is the only coupling. Nothing in the Playwright package records the browser it should use, so a different binary is a different path and no further state changes.

Repointing happens at four levels, and the narrowest wins:

| Level | Set where | Applies to |
|---|---|---|
| Command line flag | the invocation | one run |
| Environment variable | the shell or service | every run in that context |
| Project configuration | the project | every run of that project |
| Search order | the code | machines with a standard install |

An environment variable set for the whole user is the most common source of surprise, because it silently affects every project on the machine. Where several installations must coexist, pin the path in the project configuration and leave the environment alone.

Per shell session:

```powershell
$env:CHROMIUM_PATH = "D:\tools\ungoogled\chrome.exe"
node version-test.js
```

```sh
export CHROMIUM_PATH=/opt/ungoogled/chrome
node version-test.js
```

A persistent value comes from `setx` on Windows or the shell profile on Linux; both apply to every later session, which is the effect described above.

Moving a portable build is a path change and nothing else. The profile Playwright creates is temporary and lives in the system temporary directory, so the old location leaves nothing behind.

### Switching the browser engine

Playwright exposes three engines: `chromium`, `firefox` and `webkit`. The `executablePath` option exists on all three, but only Chromium based builds are interchangeable between distributions, because Playwright ships patched Firefox and WebKit builds that speak a variant of the protocol.

A stock Firefox from the distribution or from Mozilla is therefore not a substitute, and WebKit has no independent build to point at. Repointing covers Chromium, Chrome, Edge, Brave, ungoogled Chromium and the headless shell.

Changing the engine is a change of import and launch call:

```js
const { firefox } = require("playwright");
const browser = await firefox.launch({ headless: true });
```

Playwright also resolves installed branded browsers by name through `channel`, which avoids a path entirely:

```js
const browser = await chromium.launch({ channel: "chrome", headless: true });
```

`channel` covers `chrome`, `chrome-beta`, `chrome-dev`, `chrome-canary`, `msedge` and their variants. It performs its own discovery of the installation directory, which is convenient on a known machine and less predictable than an explicit path.

After any repointing, run the verification launch and compare the printed version with the new binary, since a stale environment variable produces a working launch of the wrong browser.

## Verification

One launch, printing the version the browser reports:

```js
const { chromium } = require("playwright");

(async () => {
  const browser = await chromium.launch({
    executablePath: process.env.CHROMIUM_PATH,
    headless: true
  });
  console.log(browser.version());
  await browser.close();
})().catch((error) => {
  console.error("FAIL", error.message);
  process.exit(1);
});
```

The output is a version such as `146.0.7680.71`. A wrong path produces a launch error from Playwright; missing user namespaces on Linux produce a sandbox error.

## Linux sandbox

Chromium sandboxes itself with unprivileged user namespaces. A kernel or distribution that disables them makes the browser refuse to start. Enable the namespaces where possible; `--no-sandbox` removes process isolation and belongs in disposable containers. Containers also need `--disable-dev-shm-usage`, because the default shared memory mount is small. Root requires `--no-sandbox`; a dedicated user avoids that requirement.

## Troubleshooting

- `Executable doesn't exist`: the path is wrong, or the code still requests Playwright's own build.
- Protocol error after an upgrade: the browser major version moved ahead of the Playwright version. The pair is unsupported, so pin both and retest after each upgrade.
- Launch hangs without output: a profile lock from a manual instance on the same directory, or a missing display server. Playwright uses a temporary profile of its own.
- Blank screenshot at the expected size: fonts or animation state not settled. Wait for load and for `document.fonts.ready`.

## Checklist

- `node -v` and `npm -v` respond.
- `node -e "require('playwright')"` exits 0 in the project directory.
- `CHROMIUM_PATH` points at an existing executable, or the search finds a listed location.
- The verification launch prints a version.
- `npx playwright uninstall --all` leaves the setup working.

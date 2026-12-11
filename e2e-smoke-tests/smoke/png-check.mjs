// Build-time both-engine smoke (spec 04 and spec 05): launch each
// engine, render the local test page, write one PNG per engine to
// the spool out mount and compare each size against a threshold.
import { statSync } from 'node:fs';
import { createRequire } from 'node:module';

const require = createRequire('/opt/playwright-service/package.json');
const { chromium, firefox } = require('playwright');

let failed = false;
async function shot(name, browser) {
  const page = await browser.newPage();
  await page.goto('http://127.0.0.1:8099/test.html');
  await page.waitForTimeout(200);
  const path = `/spool/out/smoke-${name}.png`;
  await page.screenshot({ path });
  await page.close();
  const size = statSync(path).size;
  const ok = size > 3000;
  console.log(`${ok ? 'PASS' : 'FAIL'} png ${name} ${size} bytes`);
  if (!ok) failed = true;
}

const chromiumBrowser = await chromium.launch({
  executablePath: process.env.CHROMIUM_PATH,
  headless: true,
  args: ['--no-sandbox', '--disable-dev-shm-usage'],
});
console.log(`chromium version ${chromiumBrowser.version()}`);
await shot('chromium', chromiumBrowser);
await chromiumBrowser.close();

// Firefox content sandbox off, as in the service patch: page
// creation hangs under the container cap-drop flags otherwise.
const firefoxBrowser = await firefox.launch({ headless: true, firefoxUserPrefs: { 'security.sandbox.content.level': 0 } });
console.log(`firefox version ${firefoxBrowser.version()}`);
await shot('firefox', firefoxBrowser);
await firefoxBrowser.close();

process.exit(failed ? 1 : 0);

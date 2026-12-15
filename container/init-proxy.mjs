// init-proxy (spec 04): runs once at start, reads in/batch.json and
// writes /run/proxy.env for the Playwright services. PROXY_SERVER
// comes from the container environment the definition carries (the
// advertised egress host and port). A missing or unreadable batch
// file exits 3 and the wrapper halts the container with that code.
// The batch tag is never logged.

import { existsSync, readFileSync, writeFileSync } from 'node:fs';

const BATCH_FILE = '/spool/in/batch.json';
const PROXY_ENV = '/run/proxy.env';
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

const deadline = Date.now() + 15000;
while (!existsSync(BATCH_FILE) && Date.now() < deadline) {
  await sleep(250);
}
if (!existsSync(BATCH_FILE)) {
  console.error('init-proxy missing in/batch.json after 15 s');
  process.exit(3);
}

let tag = '';
try {
  const batch = JSON.parse(readFileSync(BATCH_FILE, 'utf8'));
  if (typeof batch.tag === 'string') tag = batch.tag;
} catch (err) {
  console.error(`init-proxy unreadable batch.json: ${err.message}`);
  process.exit(3);
}

const server =
  process.env.PROXY_SERVER ||
  process.env.HTTP_PROXY ||
  process.env.HTTPS_PROXY ||
  process.env.http_proxy ||
  process.env.https_proxy ||
  '';

const quote = (value) => `'${String(value).replaceAll("'", `'\\''`)}'`;

let content;
if (server && tag) {
  content = [
    `PROXY_SERVER=${quote(server)}`,
    `PROXY_USERNAME=${quote('batch')}`,
    `PROXY_PASSWORD=${quote(tag)}`,
    '',
  ].join('\n');
} else if (server) {
  content = `PROXY_SERVER=${quote(server)}\n`;
} else {
  content = '# no proxy server configured\n';
}
writeFileSync(PROXY_ENV, content, { mode: 0o600 });
console.log('init-proxy wrote /run/proxy.env');

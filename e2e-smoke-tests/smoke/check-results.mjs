// Assert the spool results of the Phase 3 both-engine smoke run.
import { readFileSync } from 'node:fs';

let failed = false;
const check = (cond, label) => {
  console.log(`${cond ? 'PASS' : 'FAIL'} ${label}`);
  if (!cond) failed = true;
};

for (const engine of ['chromium', 'firefox']) {
  let result = null;
  try {
    result = JSON.parse(readFileSync(`/spool/out/smoke-${engine}.json`, 'utf8'));
  } catch {
    check(false, `${engine} result file readable`);
    continue;
  }
  check(result.v === 1, `${engine} result v1`);
  check(result.taskId === `smoke-${engine}`, `${engine} result taskId`);
  check(Array.isArray(result.pages) && result.pages.length === 1, `${engine} one pages entry`);
  const page = result.pages[0];
  check(page.status === 'ok', `${engine} page ok`);
  check(typeof page.body === 'string' && page.body.includes('Renders in both engines'), `${engine} body has marker`);
  check(page.finalUrl.startsWith('http://127.0.0.1:8099/test.html'), `${engine} finalUrl is the local page`);
  check(page.statusCode === 200, `${engine} statusCode 200`);
  check(page.error === null, `${engine} no page error`);
  check(
    Array.isArray(page.hidden) && page.hidden.some((h) => h.text.includes('hidden smoke marker')),
    `${engine} hidden text extracted`,
  );
}

process.exit(failed ? 1 : 0);

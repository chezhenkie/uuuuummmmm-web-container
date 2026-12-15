// Spool entrypoint (spec 04): reads tasks in order, fetches each
// URL serially through the Playwright services in a fresh browser
// context per call, extracts hidden text with cheerio, writes one
// result file per task atomically, ticks the tmpfs heartbeat every
// 2 s and exits 0 when in/end appears. A startup failure (missing or
// unreadable batch, or services not answering in time) exits 3; the
// finish hook carries that code to the container exit status. It never
// deletes spool files and never logs the batch tag or page text.

import { existsSync, readFileSync, renameSync, statSync, writeFileSync, mkdirSync, readdirSync } from 'node:fs';
import { connect } from 'node:net';
import * as cheerio from 'cheerio';

const IN_DIR = '/spool/in';
const OUT_DIR = '/spool/out';
const HEARTBEAT = '/run/webmoat/heartbeat';
const BATCH_FILE = `${IN_DIR}/batch.json`;
const END_FILE = `${IN_DIR}/end`;
const PAGE_ALLOWANCE = 4096;
const HIDDEN_CAP = 32 * 1024;
const DEFAULT_PER_FILE = 16777216;
const WAIT_MS = 1000;
const MAX_TIMEOUT_MS = 30000;

const log = (...args) => console.log('entrypoint', ...args);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const hostOf = (u) => {
  try {
    return new URL(u).hostname;
  } catch {
    return 'invalid-url';
  }
};

// Heartbeat: an independent timer through startup waits, fetches
// and idle waits alike (spec 04 entrypoint step 7).
mkdirSync('/run/webmoat', { recursive: true });
const tick = () => {
  try {
    writeFileSync(HEARTBEAT, `${Date.now()}\n`);
  } catch {
    // A failed tick surfaces as a stale heartbeat in the healthcheck.
  }
};
tick();
const heartbeatTimer = setInterval(tick, 2000);

function tcpAnswer(port) {
  return new Promise((resolve) => {
    const sock = connect({ host: '127.0.0.1', port, timeout: 500 });
    sock.once('connect', () => {
      sock.destroy();
      resolve(true);
    });
    sock.once('error', () => resolve(false));
    sock.once('timeout', () => {
      sock.destroy();
      resolve(false);
    });
  });
}

async function waitForServices(deadlineMs) {
  let tries = 0;
  const deadline = Date.now() + deadlineMs;
  for (;;) {
    const [a, b] = await Promise.all([tcpAnswer(3000), tcpAnswer(3001)]);
    if (a && b) return true;
    tries += 1;
    if (tries % 20 === 1) log('waiting for playwright services on 3000 and 3001');
    if (Date.now() >= deadline) return false;
    await sleep(500);
  }
}

async function waitForBatch() {
  const deadline = Date.now() + 10000;
  while (Date.now() < deadline) {
    if (existsSync(BATCH_FILE)) return true;
    await sleep(250);
  }
  return existsSync(BATCH_FILE);
}

function markerReason(attribs) {
  if ('hidden' in attribs) return 'hidden';
  if ((attribs['aria-hidden'] || '').toLowerCase() === 'true') return 'aria-hidden';
  let widthZero = false;
  let heightZero = false;
  for (const decl of (attribs.style || '').split(';')) {
    const idx = decl.indexOf(':');
    if (idx < 0) continue;
    const key = decl.slice(0, idx).trim().toLowerCase();
    const value = decl.slice(idx + 1).trim().toLowerCase();
    if (key === 'display' && value === 'none') return 'display:none';
    if (key === 'visibility' && value === 'hidden') return 'visibility:hidden';
    if (key === 'opacity' && Number.parseFloat(value) === 0) return 'opacity:0';
    if (key === 'width' && (value === '0' || value === '0px')) widthZero = true;
    if (key === 'height' && (value === '0' || value === '0px')) heightZero = true;
    if (key === 'left' || key === 'top') {
      const num = Number.parseInt(value, 10);
      if (Number.isFinite(num) && num <= -999) return 'off-screen';
    }
  }
  if (widthZero && heightZero) return 'zero-size';
  return null;
}

function extractHidden(html) {
  const $ = cheerio.load(html);
  const entries = [];
  let total = 0;
  const push = (text, reason) => {
    if (typeof text !== 'string' || text.trim() === '') return;
    if (total >= HIDDEN_CAP) return;
    const room = HIDDEN_CAP - total;
    const slice = text.length > room ? text.slice(0, room) : text;
    total += slice.length;
    entries.push({ text: slice, reason });
  };
  const collectText = (node) => {
    let out = '';
    const visit = (n) => {
      if (n.type === 'text') out += n.data || '';
      for (const child of n.children || []) visit(child);
    };
    visit(node);
    return out;
  };
  const walk = (nodes, inMarked) => {
    for (const node of nodes || []) {
      if (node.type === 'comment') {
        push(node.data || '', 'comment');
        continue;
      }
      if (node.type !== 'tag') continue;
      const own = inMarked ? null : markerReason(node.attribs || {});
      if (own && !inMarked) {
        push(collectText(node), own);
        continue;
      }
      walk(node.children, inMarked);
    }
  };
  walk($.root()[0].children, false);
  $('*').each((_, el) => {
    const attribs = el.attribs || {};
    for (const [key, value] of Object.entries(attribs)) {
      const carrier =
        key === 'alt' ||
        key === 'title' ||
        key === 'aria-label' ||
        key.startsWith('data-') ||
        (key === 'content' && el.name === 'meta');
      if (carrier) push(value, 'attribute');
    }
  });
  return entries;
}

function errorEntry(url, code, message, fetchedAt, extra = {}) {
  return {
    status: 'error',
    finalUrl: extra.finalUrl || url,
    redirects: extra.finalUrl ? [extra.finalUrl] : [],
    statusCode: extra.statusCode || 0,
    contentType: extra.contentType || '',
    charset: 'utf-8',
    bytes: extra.bytes || 0,
    truncated: false,
    body: null,
    hidden: [],
    fetchedAt,
    error: { code, message: String(message).slice(0, 200) },
  };
}

function classifyMessage(message) {
  if (/timeout|timed out/i.test(message)) return 'timeout';
  if (/closed|launch|browser|engine|target page, context or browser/i.test(message)) return 'engine';
  return 'nav';
}

async function fetchPage(engine, url, timeoutMs) {
  const port = engine === 'firefox' ? 3001 : 3000;
  let res;
  try {
    res = await fetch(`http://127.0.0.1:${port}/scrape`, {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ url, wait_after_load: WAIT_MS, timeout: timeoutMs }),
      signal: AbortSignal.timeout(timeoutMs + 15000),
    });
  } catch (err) {
    if (err && (err.name === 'TimeoutError' || err.name === 'AbortError')) {
      return { kind: 'error', code: 'timeout', message: 'scrape timed out' };
    }
    return { kind: 'error', code: 'engine', message: 'browser service unavailable' };
  }
  let body = null;
  try {
    body = await res.json();
  } catch {
    return { kind: 'error', code: 'nav', message: 'unreadable service response' };
  }
  if (!res.ok) {
    const message = body && typeof body.message === 'string' ? body.message : 'service failure';
    return { kind: 'error', code: classifyMessage(message), message: 'scrape failed' };
  }
  const pageError = body && typeof body.pageError === 'string' ? body.pageError : '';
  if (/Blocked insecure|private\/internal|not allowed/i.test(pageError)) {
    return { kind: 'error', code: 'blocked', message: 'blocked by policy' };
  }
  return { kind: 'ok', body };
}

function errorFileName(name) {
  return name.replace(/[^A-Za-z0-9._-]/g, '_');
}

async function main() {
  if (!(await waitForBatch())) {
    console.error('entrypoint missing in/batch.json after 10 s');
    process.exitCode = 3;
    return;
  }
  let perFileBytes = DEFAULT_PER_FILE;
  try {
    const batch = JSON.parse(readFileSync(BATCH_FILE, 'utf8'));
    if (Number.isFinite(batch.perFileBytes) && batch.perFileBytes > 0) {
      perFileBytes = batch.perFileBytes;
    }
  } catch (err) {
    console.error(`entrypoint unreadable batch.json: ${err.message}`);
    process.exitCode = 3;
    return;
  }

  if (!(await waitForServices(15000))) {
    console.error('entrypoint playwright services not answering after 15 s');
    process.exitCode = 3;
    return;
  }
  log('playwright services answering');

  const taskFiles = readdirSync(IN_DIR)
    .filter((name) => name.endsWith('.json') && name !== 'batch.json')
    .map((name) => {
      let mtimeMs = 0;
      try {
        mtimeMs = statSync(`${IN_DIR}/${name}`).mtimeMs;
      } catch {
        mtimeMs = 0;
      }
      return { name, mtimeMs };
    })
    .sort((a, b) => a.mtimeMs - b.mtimeMs || (a.name < b.name ? -1 : 1));

  for (const { name } of taskFiles) {
    const stem = name.slice(0, -'.json'.length);
    let task = null;
    try {
      task = JSON.parse(readFileSync(`${IN_DIR}/${name}`, 'utf8'));
    } catch (err) {
      console.error(`entrypoint unreadable task file ${errorFileName(stem)}: ${err.message}`);
    }
    const taskId = task && typeof task.taskId === 'string' && task.taskId ? task.taskId : stem;
    const engine = task && task.engine === 'firefox' ? 'firefox' : 'chromium';
    const urls = task && Array.isArray(task.urls) ? task.urls.filter((u) => typeof u === 'string') : [];
    const maxBytes =
      task && Number.isFinite(task.maxBytes) && task.maxBytes > 0 ? task.maxBytes : 4194304;
    const deadlineMs = task ? Date.parse(task.deadlineAt || '') : NaN;

    const pages = [];
    let estimate = 0;
    for (const url of urls) {
      const fetchedAt = new Date().toISOString();
      if (Number.isFinite(deadlineMs) && Date.now() > deadlineMs) {
        pages.push(errorEntry(url, 'expired', 'task deadline passed', fetchedAt));
        estimate += PAGE_ALLOWANCE;
        continue;
      }
      const remaining = Number.isFinite(deadlineMs) ? deadlineMs - Date.now() : MAX_TIMEOUT_MS;
      if (remaining <= 0) {
        pages.push(errorEntry(url, 'expired', 'task deadline passed', fetchedAt));
        estimate += PAGE_ALLOWANCE;
        continue;
      }
      const timeoutMs = Math.max(1, Math.min(MAX_TIMEOUT_MS, Math.floor(remaining)));
      const result = await fetchPage(engine, url, timeoutMs);
      if (result.kind === 'error') {
        pages.push(errorEntry(url, result.code, result.message, fetchedAt));
        estimate += PAGE_ALLOWANCE;
        log(taskId, engine, hostOf(url), result.code);
        continue;
      }
      const body = result.body || {};
      const html = typeof body.content === 'string' ? body.content : '';
      const finalUrl = typeof body.finalUrl === 'string' && body.finalUrl ? body.finalUrl : url;
      const statusCode = Number.isFinite(body.pageStatusCode) ? body.pageStatusCode : 0;
      const contentType =
        typeof body.contentType === 'string' && body.contentType
          ? body.contentType
          : 'text/html; charset=utf-8';
      const bytes = Buffer.byteLength(html, 'utf8');
      const extra = { finalUrl, statusCode, contentType, bytes };
      if (bytes > maxBytes) {
        pages.push(errorEntry(url, 'oversize', 'page body over task budget', fetchedAt, extra));
        estimate += PAGE_ALLOWANCE;
        log(taskId, engine, hostOf(url), 'oversize', bytes);
        continue;
      }
      if (estimate + bytes + PAGE_ALLOWANCE > perFileBytes) {
        pages.push(errorEntry(url, 'oversize', 'result file budget reached', fetchedAt, extra));
        estimate += PAGE_ALLOWANCE;
        log(taskId, engine, hostOf(url), 'oversize-file', bytes);
        continue;
      }
      pages.push({
        status: 'ok',
        finalUrl,
        redirects: [finalUrl],
        statusCode,
        contentType,
        charset: 'utf-8',
        bytes,
        truncated: false,
        body: html,
        hidden: extractHidden(html),
        fetchedAt,
        error: null,
      });
      estimate += bytes + PAGE_ALLOWANCE;
      log(taskId, engine, hostOf(url), statusCode, bytes);
    }

    const result = { v: 1, taskId, engine, pages };
    const partPath = `${OUT_DIR}/${taskId}.json.part`;
    const finalPath = `${OUT_DIR}/${taskId}.json`;
    writeFileSync(partPath, JSON.stringify(result));
    renameSync(partPath, finalPath);
    log(taskId, engine, 'written', pages.length);
  }

  log('tasks done, waiting for end marker');
  while (!existsSync(END_FILE)) {
    await sleep(250);
  }
  log('end marker seen, exiting');
}

main()
  .catch((err) => {
    console.error(`entrypoint fatal: ${err && err.message ? err.message : err}`);
    process.exitCode = 1;
  })
  .finally(() => {
    clearInterval(heartbeatTimer);
  });

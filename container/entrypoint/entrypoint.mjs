// Spool entrypoint (spec 04): reads tasks in order, fetches each
// URL serially through the Playwright services in a fresh browser
// context per call, extracts hidden text with parse5, writes one
// result file per task atomically, ticks the tmpfs heartbeat every
// 2 s and exits 0 when in/end appears. A startup failure (missing or
// unreadable batch, or services not answering in time) exits 3; the
// finish hook carries that code to the container exit status. It never
// deletes spool files and never logs the batch tag or page text.

import { existsSync, readFileSync, renameSync, statSync, writeFileSync, mkdirSync, readdirSync } from 'node:fs';
import { connect } from 'node:net';
import { parse as parseHtml } from 'parse5';
import { adapter as htmlparser2Adapter } from 'parse5-htmlparser2-tree-adapter';

const IN_DIR = '/spool/in';
const OUT_DIR = '/spool/out';
const HEARTBEAT = '/run/webmoat/heartbeat';
const BATCH_FILE = `${IN_DIR}/batch.json`;
const END_FILE = `${IN_DIR}/end`;
const HIDDEN_CAP = 1024 * 1024;
const DEFAULT_PER_FILE = 16777216;
const WAIT_MS = 1000;
const MAX_TIMEOUT_MS = 30000;
const RESPONSE_MAX_EXPANSION = 6;
const RESPONSE_META_CAP = 1024 * 1024;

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
  if ((attribs['aria-hidden'] || '').trim().toLowerCase() === 'true') return 'aria-hidden';
  let widthZero = false;
  let heightZero = false;
  for (const decl of (attribs.style || '').split(';')) {
    const idx = decl.indexOf(':');
    if (idx < 0) continue;
    const key = decl.slice(0, idx).trim().toLowerCase();
    const value = decl
      .slice(idx + 1)
      .trim()
      .toLowerCase()
      .replace(/\s*!\s*important\s*$/, '');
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
  const doc = parseHtml(html, { treeAdapter: htmlparser2Adapter, scriptingEnabled: true });
  const entries = [];
  let total = 0;
  const push = (text, reason) => {
    if (typeof text !== 'string' || text.trim() === '') return;
    if (total >= HIDDEN_CAP) return;
    const room = HIDDEN_CAP - total;
    const textBytes = Buffer.byteLength(text, 'utf8');
    if (textBytes <= room) {
      total += textBytes;
      entries.push({ text, reason });
      return;
    }
    const buf = Buffer.from(text, 'utf8');
    let end = room;
    while (end > 0 && (buf[end] & 0xc0) === 0x80) end -= 1;
    if (end === 0) return;
    total += end;
    entries.push({ text: buf.subarray(0, end).toString('utf8'), reason });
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
  walk(doc.children, false);
  const visitElements = (nodes) => {
    for (const node of nodes || []) {
      const type = node.type;
      if (type === 'tag' || type === 'script' || type === 'style') {
        const attribs = node.attribs || {};
        for (const [key, value] of Object.entries(attribs)) {
          const carrier =
            key === 'alt' ||
            key === 'title' ||
            key === 'aria-label' ||
            key.startsWith('data-') ||
            (key === 'content' && node.name === 'meta');
          if (carrier) push(value, 'attribute');
        }
      }
      visitElements(node.children);
    }
  };
  visitElements(doc.children);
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

function serializeResult(taskId, engine, pages) {
  const json = JSON.stringify({ v: 1, taskId, engine, pages });
  return { json, bytes: Buffer.byteLength(json, 'utf8') };
}

function oversizeFromPage(page) {
  return {
    status: 'error',
    finalUrl: page.finalUrl,
    redirects: page.redirects,
    statusCode: page.statusCode,
    contentType: page.contentType,
    charset: 'utf-8',
    bytes: page.bytes,
    truncated: false,
    body: null,
    hidden: [],
    fetchedAt: page.fetchedAt,
    error: { code: 'oversize', message: 'result file budget reached' },
  };
}

function classifyMessage(message) {
  if (/timeout|timed out/i.test(message)) return 'timeout';
  if (/closed|launch|browser|engine|target page, context or browser/i.test(message)) return 'engine';
  return 'nav';
}

function isBlockedMessage(message) {
  return /Blocked insecure|private\/internal|not allowed/i.test(message);
}

// Counts the decoded UTF-8 bytes of the top-level content string while
// a service response streams in, so an oversized body can be aborted
// before the full JSON is buffered or parsed.
function createContentCounter(maxBytes) {
  const START = 0;
  const KEY_OR_END = 1;
  const KEY = 2;
  const COLON = 3;
  const VALUE = 4;
  const STRING = 5;
  const NESTED = 6;
  const PRIMITIVE = 7;
  const AFTER = 8;
  const DONE = 9;
  let state = START;
  let key = '';
  let keyEscape = false;
  let keyUsable = true;
  let contentKey = false;
  let esc = 0;
  let uniHex = '';
  let pendingHigh = false;
  let contentBytes = 0;
  let nestedDepth = 0;
  let nestedString = false;
  let nestedEscape = false;
  const isWs = (b) => b === 0x20 || b === 0x09 || b === 0x0a || b === 0x0d;
  const flushHigh = () => {
    if (pendingHigh) {
      contentBytes += 3;
      pendingHigh = false;
    }
  };
  const addUnit = (unit) => {
    if (pendingHigh) {
      if (unit >= 0xdc00 && unit <= 0xdfff) {
        contentBytes += 4;
        pendingHigh = false;
        return;
      }
      flushHigh();
    }
    if (unit >= 0xd800 && unit <= 0xdbff) pendingHigh = true;
    else if (unit <= 0x7f) contentBytes += 1;
    else if (unit <= 0x7ff) contentBytes += 2;
    else contentBytes += 3;
  };
  return (chunk) => {
    for (let i = 0; i < chunk.length; i += 1) {
      const b = chunk[i];
      if (state === START) {
        if (!isWs(b) && b === 0x7b) state = KEY_OR_END;
        continue;
      }
      if (state === KEY_OR_END) {
        if (isWs(b)) continue;
        if (b === 0x22) {
          key = '';
          keyEscape = false;
          keyUsable = true;
          state = KEY;
        } else if (b === 0x7d) {
          state = DONE;
        }
        continue;
      }
      if (state === KEY) {
        if (keyEscape) {
          keyEscape = false;
          continue;
        }
        if (b === 0x5c) {
          keyUsable = false;
          keyEscape = true;
          continue;
        }
        if (b === 0x22) {
          contentKey = keyUsable && key === 'content';
          state = COLON;
          continue;
        }
        if (keyUsable) {
          if (key.length >= 16) keyUsable = false;
          else key += String.fromCharCode(b);
        }
        continue;
      }
      if (state === COLON) {
        if (!isWs(b) && b === 0x3a) state = VALUE;
        continue;
      }
      if (state === VALUE) {
        if (isWs(b)) continue;
        if (b === 0x22) {
          state = STRING;
          esc = 0;
          uniHex = '';
          if (contentKey) {
            pendingHigh = false;
            contentBytes = 0;
          }
        } else if (b === 0x7b || b === 0x5b) {
          state = NESTED;
          nestedDepth = 1;
          nestedString = false;
          nestedEscape = false;
        } else {
          state = PRIMITIVE;
        }
        continue;
      }
      if (state === STRING) {
        if (!contentKey) {
          if (esc === 1) {
            esc = 0;
            continue;
          }
          if (b === 0x5c) {
            esc = 1;
            continue;
          }
          if (b === 0x22) {
            state = AFTER;
            contentKey = false;
          }
          continue;
        }
        if (esc === 2) {
          let hv = -1;
          if (b >= 0x30 && b <= 0x39) hv = b - 0x30;
          else if (b >= 0x61 && b <= 0x66) hv = b - 0x61 + 10;
          else if (b >= 0x41 && b <= 0x46) hv = b - 0x41 + 10;
          if (hv < 0) {
            flushHigh();
            contentBytes += 1;
            uniHex = '';
            esc = 0;
          } else {
            uniHex += String.fromCharCode(b);
            if (uniHex.length === 4) {
              const unit = Number.parseInt(uniHex, 16);
              if (Number.isFinite(unit)) addUnit(unit);
              else {
                flushHigh();
                contentBytes += 1;
              }
              uniHex = '';
              esc = 0;
            }
          }
          if (contentBytes > maxBytes) return true;
          continue;
        }
        if (esc === 1) {
          if (b === 0x75) {
            esc = 2;
            uniHex = '';
            continue;
          }
          flushHigh();
          contentBytes += 1;
          esc = 0;
          if (contentBytes > maxBytes) return true;
          continue;
        }
        if (b === 0x5c) {
          esc = 1;
          continue;
        }
        if (b === 0x22) {
          flushHigh();
          if (contentBytes > maxBytes) return true;
          state = AFTER;
          contentKey = false;
          continue;
        }
        flushHigh();
        contentBytes += 1;
        if (contentBytes > maxBytes) return true;
        continue;
      }
      if (state === NESTED) {
        if (nestedString) {
          if (nestedEscape) {
            nestedEscape = false;
            continue;
          }
          if (b === 0x5c) {
            nestedEscape = true;
            continue;
          }
          if (b === 0x22) nestedString = false;
          continue;
        }
        if (b === 0x22) {
          nestedString = true;
          continue;
        }
        if (b === 0x7b || b === 0x5b) {
          nestedDepth += 1;
          continue;
        }
        if (b === 0x7d || b === 0x5d) {
          nestedDepth -= 1;
          if (nestedDepth === 0) state = AFTER;
        }
        continue;
      }
      if (state === PRIMITIVE) {
        if (b === 0x2c) state = KEY_OR_END;
        else if (b === 0x7d) state = DONE;
        continue;
      }
      if (state === AFTER) {
        if (isWs(b)) continue;
        if (b === 0x2c) state = KEY_OR_END;
        else if (b === 0x7d) state = DONE;
        continue;
      }
      if (state === DONE) return false;
    }
    return false;
  };
}

async function readServiceBody(res, maxBytes) {
  if (!res.body) {
    return { kind: 'error', code: 'nav', message: 'unreadable service response' };
  }
  const reader = res.body.getReader();
  const chunks = [];
  let rawBytes = 0;
  const rawCap = maxBytes * RESPONSE_MAX_EXPANSION + RESPONSE_META_CAP;
  const feed = createContentCounter(maxBytes);
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    if (!value || value.byteLength === 0) continue;
    rawBytes += value.byteLength;
    if (rawBytes > rawCap || feed(value)) {
      await reader.cancel().catch(() => {});
      return { kind: 'error', code: 'oversize', message: 'page body over task budget' };
    }
    chunks.push(value);
  }
  try {
    const text = Buffer.concat(chunks, rawBytes).toString('utf8');
    return { kind: 'ok', body: JSON.parse(text) };
  } catch {
    return { kind: 'error', code: 'nav', message: 'unreadable service response' };
  }
}

function isTimeoutError(err, signal) {
  if (signal && signal.aborted) return true;
  return Boolean(err && (err.name === 'TimeoutError' || err.name === 'AbortError'));
}

async function fetchPage(engine, url, timeoutMs, abortMs, maxBytes) {
  const port = engine === 'firefox' ? 3001 : 3000;
  const timeoutSignal = AbortSignal.timeout(abortMs);
  let res;
  try {
    res = await fetch(`http://127.0.0.1:${port}/scrape`, {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ url, wait_after_load: WAIT_MS, timeout: timeoutMs }),
      signal: timeoutSignal,
    });
  } catch (err) {
    if (isTimeoutError(err, timeoutSignal)) {
      return { kind: 'error', code: 'timeout', message: 'scrape timed out' };
    }
    return { kind: 'error', code: 'engine', message: 'browser service unavailable' };
  }
  let parsed;
  try {
    parsed = await readServiceBody(res, maxBytes);
  } catch (err) {
    if (isTimeoutError(err, timeoutSignal)) {
      return { kind: 'error', code: 'timeout', message: 'scrape timed out' };
    }
    return { kind: 'error', code: 'nav', message: 'unreadable service response' };
  }
  if (parsed.kind === 'error') return parsed;
  const body = parsed.body;
  if (!res.ok) {
    const message = body && typeof body.message === 'string' ? body.message : '';
    if (isBlockedMessage(message)) {
      return { kind: 'error', code: 'blocked', message: 'blocked by policy' };
    }
    const code = classifyMessage(message);
    return {
      kind: 'error',
      code,
      message: code === 'timeout' ? 'scrape timed out' : 'scrape failed',
    };
  }
  const pageError = body && typeof body.pageError === 'string' ? body.pageError : '';
  if (pageError) {
    if (isBlockedMessage(pageError)) {
      return { kind: 'error', code: 'blocked', message: 'blocked by policy' };
    }
    const code = classifyMessage(pageError);
    return {
      kind: 'error',
      code,
      message: code === 'timeout' ? 'scrape timed out' : 'scrape failed',
    };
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
  } catch {
    console.error('entrypoint unreadable batch.json');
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
    } catch {
      console.error(`entrypoint unreadable task file ${errorFileName(stem)}`);
    }
    const taskId = task && typeof task.taskId === 'string' && task.taskId ? task.taskId : stem;
    const engine = task && task.engine === 'firefox' ? 'firefox' : 'chromium';
    const urls = task && Array.isArray(task.urls) ? task.urls.filter((u) => typeof u === 'string') : [];
    const maxBytes =
      task && Number.isFinite(task.maxBytes) && task.maxBytes > 0 ? task.maxBytes : 4194304;
    const deadlineMs = task ? Date.parse(task.deadlineAt || '') : NaN;

    const pages = [];
    const resultBaseBytes = serializeResult(taskId, engine, []).bytes;
    let pagesBytes = 0;
    const addPageWithinBudget = (page) => {
      const pageBytes = Buffer.byteLength(JSON.stringify(page), 'utf8');
      const separator = pages.length > 0 ? 1 : 0;
      const nextBytes = resultBaseBytes + pagesBytes + separator + pageBytes;
      if (nextBytes > perFileBytes) return false;
      pages.push(page);
      pagesBytes += separator + pageBytes;
      return true;
    };
    for (const url of urls) {
      const fetchedAt = new Date().toISOString();
      if (Number.isFinite(deadlineMs) && Date.now() > deadlineMs) {
        const entry = errorEntry(url, 'expired', 'task deadline passed', fetchedAt);
        if (!addPageWithinBudget(entry)) log(taskId, engine, hostOf(url), 'oversize-file', 0);
        continue;
      }
      const remaining = Number.isFinite(deadlineMs) ? deadlineMs - Date.now() : MAX_TIMEOUT_MS;
      if (remaining <= 0) {
        const entry = errorEntry(url, 'expired', 'task deadline passed', fetchedAt);
        if (!addPageWithinBudget(entry)) log(taskId, engine, hostOf(url), 'oversize-file', 0);
        continue;
      }
      const abortMs = Math.max(1, Math.floor(remaining));
      const timeoutMs = Math.max(1, Math.min(MAX_TIMEOUT_MS, abortMs));
      const result = await fetchPage(engine, url, timeoutMs, abortMs, maxBytes);
      if (result.kind === 'error') {
        const entry = errorEntry(url, result.code, result.message, fetchedAt);
        if (!addPageWithinBudget(entry)) log(taskId, engine, hostOf(url), 'oversize-file', 0);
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
        const entry = errorEntry(url, 'oversize', 'page body over task budget', fetchedAt, extra);
        if (!addPageWithinBudget(entry)) log(taskId, engine, hostOf(url), 'oversize-file', 0);
        log(taskId, engine, hostOf(url), 'oversize', bytes);
        continue;
      }
      const page = {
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
      };
      if (!addPageWithinBudget(page)) {
        const entry = errorEntry(url, 'oversize', 'result file budget reached', fetchedAt, extra);
        addPageWithinBudget(entry);
        log(taskId, engine, hostOf(url), 'oversize-file', bytes);
        continue;
      }
      log(taskId, engine, hostOf(url), statusCode, bytes);
    }

    let serialized = serializeResult(taskId, engine, pages);
    while (serialized.bytes > perFileBytes && pages.length > 0) {
      let converted = false;
      for (let i = pages.length - 1; i >= 0; i -= 1) {
        if (pages[i].status === 'ok') {
          pages[i] = oversizeFromPage(pages[i]);
          converted = true;
          break;
        }
      }
      if (!converted) pages.pop();
      serialized = serializeResult(taskId, engine, pages);
    }
    if (serialized.bytes > perFileBytes) {
      log(taskId, engine, 'result budget exceeded, skipping write');
      continue;
    }
    const partPath = `${OUT_DIR}/${taskId}.json.part`;
    const finalPath = `${OUT_DIR}/${taskId}.json`;
    writeFileSync(partPath, Buffer.from(serialized.json, 'utf8'));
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

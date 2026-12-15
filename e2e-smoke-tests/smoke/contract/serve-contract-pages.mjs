// Contract smoke static server. Runs inside the smoke container on
// loopback and serves the carrier contract pages beside this file.
import { readFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const dir = fileURLToPath(new URL('.', import.meta.url));
const names = new Set([
  'attribute-carriers.html',
  'svg-routing.html',
  'computed-hiding.html',
  'structured-and-sequence.html',
]);

createServer((req, res) => {
  const path = (req.url || '').split('?')[0];
  if (path === '/test.html') {
    res.writeHead(200, { 'content-type': 'text/plain; charset=utf-8' });
    res.end('ok');
    return;
  }
  const name = path.replace(/^\//, '');
  if (names.has(name)) {
    try {
      const page = readFileSync(join(dir, name), 'utf8');
      res.writeHead(200, { 'content-type': 'text/html; charset=utf-8' });
      res.end(page);
      return;
    } catch {
      // fall through to 404
    }
  }
  res.writeHead(404, { 'content-type': 'text/plain; charset=utf-8' });
  res.end('not found');
}).listen(8099, '127.0.0.1', () => console.log('contract test server on 8099'));

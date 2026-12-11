// Smoke-only static server for the local test page. Runs inside the
// smoke container on loopback; never shipped in the definition.
import { readFileSync } from 'node:fs';
import { createServer } from 'node:http';

const page = readFileSync('/smoke-test/test.html', 'utf8');
createServer((req, res) => {
  if (req.url === '/test.html') {
    res.writeHead(200, { 'content-type': 'text/html; charset=utf-8' });
    res.end(page);
  } else {
    res.writeHead(404, { 'content-type': 'text/plain' });
    res.end('not found');
  }
}).listen(8099, '127.0.0.1', () => console.log('smoke test server on 8099'));

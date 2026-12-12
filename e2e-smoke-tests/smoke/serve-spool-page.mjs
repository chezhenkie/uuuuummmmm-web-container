// Spool-roundtrip test page server. Copied into the webmoat
// container by spool-roundtrip.sh and run there on loopback, because
// the product definition mounts only the spool, never this folder.
import { readFileSync } from 'node:fs';
import { createServer } from 'node:http';

const page = readFileSync('/tmp/test.html', 'utf8');
createServer((req, res) => {
  if (req.url === '/test.html') {
    res.writeHead(200, { 'content-type': 'text/html; charset=utf-8' });
    res.end(page);
  } else {
    res.writeHead(404, { 'content-type': 'text/plain' });
    res.end('not found');
  }
}).listen(8099, '127.0.0.1', () => console.log('spool test server on 8099'));

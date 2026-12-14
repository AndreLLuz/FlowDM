// Local-only manual GUI fixture. Node.js built-ins; no packages.
// Run: node docs/testes/http-fixture.cjs
const http = require('node:http');
const payload = Buffer.alloc(2 * 1024 * 1024);
for (let i = 0; i < payload.length; i++) payload[i] = i % 251;
const crypto = require('node:crypto');
console.log('Expected SHA256: ' + crypto.createHash('sha256').update(payload).digest('hex'));
const server = http.createServer((req, res) => {
  if (req.url === '/missing') { res.writeHead(404); res.end(); return; }
  const unknown = req.url === '/unknown.bin';
  const changed = req.url === '/changed.bin' && req.headers.range;
  let start = 0, status = 200;
  const headers = { 'Content-Type': 'application/octet-stream', ETag: changed ? '"fixture-v2"' : '"fixture-v1"', 'Accept-Ranges': 'bytes' };
  if (!unknown && req.headers.range && !changed) {
    const match = /^bytes=(\d+)-$/.exec(req.headers.range);
    if (!match || req.headers['if-range'] !== '"fixture-v1"') { res.writeHead(412); res.end(); return; }
    start = Number(match[1]);
    if (start >= payload.length) { res.writeHead(416); res.end(); return; }
    status = 206;
    headers['Content-Range'] = 'bytes ' + start + '-' + (payload.length - 1) + '/' + payload.length;
  }
  if (!unknown) headers['Content-Length'] = payload.length - start;
  res.writeHead(status, headers);
  console.log(req.method + ' ' + req.url + ' status=' + status + ' start=' + start);
  const timer = setInterval(() => {
    const end = Math.min(start + 16384, payload.length);
    res.write(payload.subarray(start, end)); start = end;
    if (start === payload.length) { clearInterval(timer); res.end(); }
  }, 100);
  res.on('close', () => clearInterval(timer));
});
server.listen(18765, '127.0.0.1', () => console.log('READY http://127.0.0.1:18765/file.bin'));

// Test-only HTTP Range server for FluxoDM 0.0.5.
// Binds to 127.0.0.1 on an ephemeral port; never fetches remote URLs.
const http = require('node:http');
const crypto = require('node:crypto');

const SIZE = 16 * 1024 * 1024;
const data = Buffer.allocUnsafe(SIZE);
for (let i = 0; i < data.length; i++) {
  data[i] = (i * 71 + 13) % 251;
}
const etag = '"fluxodm-v005-loopback"';
const server = http.createServer((req, res) => {
  if (req.method !== 'GET' || req.url !== '/fixture.bin') {
    res.writeHead(404, {'Content-Length': '0'});
    res.end();
    return;
  }
  const range = req.headers.range;
  const match = /^bytes=(\d+)-(\d*)$/.exec(range || '');
  let start = 0, end = SIZE - 1;
  if (match) {
    start = Number(match[1]);
    end = match[2] ? Number(match[2]) : SIZE - 1;
    if (!Number.isSafeInteger(start) || !Number.isSafeInteger(end)
      || end < start || end >= SIZE) {
      res.writeHead(416, {'Content-Length': '0'});
      res.end();
      return;
    }
    if (req.headers['if-range'] && req.headers['if-range'] !== etag) {
      res.writeHead(200, {'Content-Length': String(SIZE), 'ETag': etag});
      res.end(data);
      return;
    }
  }
  const segmented = Boolean(match);
  res.writeHead(segmented ? 206 : 200, {
    'Content-Type': 'application/octet-stream',
    'Content-Length': String(end - start + 1),
    'Content-Range': segmented ? 'bytes ' + start + '-' + end + '/' + SIZE : undefined,
    'Accept-Ranges': 'bytes',
    'ETag': etag,
    'Cache-Control': 'no-store',
    'Connection': 'close'
  });
  // Slow down the test to exercise application shutdown during multiple active ranges.
  let offset = start;
  function send() {
    if (res.destroyed) return;
    if (offset > end) {res.end(); return;}
    const next = Math.min(offset + 16 * 1024, end + 1);
    const ok = res.write(data.subarray(offset, next));
    offset = next;
    if (ok) setTimeout(send, 15);
    else res.once('drain', () => setTimeout(send, 15));
  }
  send();
});
server.listen(0, '127.0.0.1', () => {
  const port = server.address().port;
  console.log(JSON.stringify({
    port,
    size: SIZE,
    sha256: crypto.createHash('sha256').update(data).digest('hex')
  }));
});

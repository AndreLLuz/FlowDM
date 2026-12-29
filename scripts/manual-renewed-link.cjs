// Local fixture for item 11. Run: node scripts/manual-renewed-link.cjs
const http = require('node:http');
const crypto = require('node:crypto');

const size = 8 * 1024 * 1024;
const original = Buffer.alloc(size);
for (let i = 0; i < size; i++) original[i] = (i * 71 + 13) % 251;
const changed = Buffer.from(original.map(value => value ^ 0xff));
const etag = '"flowdm-renewal-v1"';
let expired = false;

function showPage(res) {
  res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8', 'Cache-Control': 'no-store' });
  res.end(`<!doctype html><html lang="pt-BR"><meta charset="utf-8"><title>Teste local de link vencido</title>
    <h1>Teste local de link vencido</h1>
    <p>Endereço antigo: ${expired ? 'vencido (HTTP 403)' : 'válido'}</p>
    <ul>
      <li><a href="/arquivo.bin?token=antigo">Baixar arquivo original (8 MiB)</a></li>
      <li><a href="/expire">Vencer endereço antigo</a></li>
      <li><a href="/arquivo.bin?token=novo">Novo endereço, mesma versão</a></li>
      <li><a href="/arquivo.bin?token=alterado">Versão diferente, mesmo tamanho</a></li>
      <li><a href="/arquivo.bin?token=semrange">Servidor sem suporte a Range</a></li>
    </ul>
    <p>SHA-256 esperado: ${crypto.createHash('sha256').update(original).digest('hex')}</p>
    </html>`);
}

const server = http.createServer((req, res) => {
  const url = new URL(req.url, 'http://127.0.0.1');
  if (url.pathname === '/expire') { expired = true; return showPage(res); }
  if (url.pathname === '/') return showPage(res);
  const token = url.searchParams.get('token');
  if (url.pathname !== '/arquivo.bin' || !['antigo', 'novo', 'alterado', 'semrange'].includes(token)) {
    res.writeHead(404, { 'Content-Length': 0 }); return res.end();
  }
  if (token === 'antigo' && expired) {
    res.writeHead(403, { 'Content-Length': 0 }); return res.end();
  }
  const data = token === 'alterado' ? changed : original;
  const tag = token === 'alterado' ? '"flowdm-renewal-v2"' : etag;
  let start = 0, end = size - 1, status = 200;
  if (req.headers.range && token !== 'semrange' && (!req.headers['if-range'] || req.headers['if-range'] === tag)) {
    const range = /^bytes=(\d+)-(\d*)$/.exec(req.headers.range);
    if (!range) { res.writeHead(416, { 'Content-Length': 0 }); return res.end(); }
    start = Number(range[1]);
    end = range[2] ? Math.min(Number(range[2]), size - 1) : size - 1;
    if (start > end || !Number.isSafeInteger(start) || !Number.isSafeInteger(end)) {
      res.writeHead(416, { 'Content-Length': 0 }); return res.end();
    }
    status = 206;
  }
  const headers = {
    'Content-Type': 'application/octet-stream', 'Content-Disposition': 'attachment; filename="arquivo.bin"',
    'Content-Length': end - start + 1, 'Accept-Ranges': 'bytes', ETag: tag, 'Cache-Control': 'no-store',
  };
  if (status === 206) headers['Content-Range'] = `bytes ${start}-${end}/${size}`;
  res.writeHead(status, headers);
  console.log(`${token}: HTTP ${status}, bytes ${start}-${end}`);
  if (req.method === 'HEAD') return res.end();
  const timer = setInterval(() => {
    if (res.destroyed || start > end) { clearInterval(timer); if (!res.destroyed) res.end(); return; }
    const next = Math.min(start + 4096, end + 1);
    res.write(data.subarray(start, next)); start = next;
  }, token === 'antigo' ? 80 : 10);
  res.on('close', () => clearInterval(timer));
});

server.listen(0, '127.0.0.1', () => console.log(`Abra http://127.0.0.1:${server.address().port}/`));
module.exports = server;

// Isolated local HTTP Range test server for FluxoDM 0.0.6.
// Binds to localhost only and provides three byte-identical files.
const http = require('node:http');
const crypto = require('node:crypto');
const SIZE = 8 * 1024 * 1024;
const DELAY = Math.min(2000, Math.max(1, Number(process.env.FLUXODM_TEST_DELAY_MS || 32) || 32));
const data = Buffer.allocUnsafe(SIZE);
for (let i=0;i<SIZE;i++) data[i]=(i*71+13)%251;
const etag='"fluxodm-v006-loopback"';
const server=http.createServer((req,res)=>{
  if(req.method!=='GET'|| !/^\/file-[123]\.(?:bin|pdf)$/.test(req.url||'')) {
    res.writeHead(404,{'Content-Length':'0'});res.end();return;
  }
  const match=/^bytes=(\d+)-(\d*)$/.exec(req.headers.range||'');
  let start=0,end=SIZE-1;
  if(match){
    start=Number(match[1]);end=match[2]?Number(match[2]):SIZE-1;
    if(!Number.isSafeInteger(start)||!Number.isSafeInteger(end)||start>end||end>=SIZE){
      res.writeHead(416,{'Content-Length':'0'});res.end();return;
    }
    if(req.headers['if-range']&&req.headers['if-range']!==etag){
      res.writeHead(200,{'Content-Length':String(SIZE),'ETag':etag});
      res.end(data);return;
    }
  }
  const range=Boolean(match);
  res.writeHead(range?206:200,{
    'Content-Type':'application/octet-stream',
    'Content-Length':String(end-start+1),
    'Content-Range':range?'bytes '+start+'-'+end+'/'+SIZE:undefined,
    'Accept-Ranges':'bytes','ETag':etag,
    'Cache-Control':'no-store','Connection':'close'
  });
  let offset=start;
  function send(){
    if(res.destroyed)return;
    if(offset>end){res.end();return;}
    const next=Math.min(offset+16384,end+1);
    const ok=res.write(data.subarray(offset,next));
    offset=next;
    if(ok)setTimeout(send,DELAY);
    else res.once('drain',()=>setTimeout(send,DELAY));
  }
  send();
});
server.listen(0,'127.0.0.1',()=>{
  console.log(JSON.stringify({
    port:server.address().port,size:SIZE,
    sha256:crypto.createHash('sha256').update(data).digest('hex')
  }));
});
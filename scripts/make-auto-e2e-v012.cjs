const fs=require('fs');
let s=fs.readFileSync('docs/testes/check-browser-e2e-v012.cjs','utf8');
s=s.replace('ext=path.join(process.env.LOCALAPPDATA,"Programs","FluxoDM","browser-extension")','ext=path.join(root,"browser-extension")');
s=s.replace('browser-e2e-final-v012','browser-auto-e2e-v012');
s=s.replace('Buffer.alloc(1015,42)','Buffer.alloc(262135,42)');
s=s.replace('enabled:true,observeDownloads:true','enabled:true,autoCapture:true,observeDownloads:true');
const a=s.indexOf('  await click("#normal");'),b=s.indexOf(' }finally{',a);
if(a<0||b<a)throw Error('test anchors missing');
s=s.slice(0,a)+`
  await click("#normal");
  await wait(900);
  const url="http://127.0.0.1:"+port+"/sample.pdf";
  const items=await evalJs(pop,"chrome.downloads.search({url:"+JSON.stringify(url)+"})");
  assert.equal(items.length,1);
  assert.equal(items[0].state,"interrupted","browser transfer must be cancelled only after app acknowledgement");
  const sha=require('crypto').createHash('sha256').update(pdf).digest('hex');
  await new Promise((resolve,reject)=>{
   const q=spawn('powershell.exe',['-NoProfile','-ExecutionPolicy','Bypass','-File',path.join(__dirname,'confirm-browser-download-v012.ps1'),'-Url',url,'-Output',path.join(save,'automatic-sample.pdf'),'-Sha256',sha]);
   q.stdout.on('data',d=>process.stdout.write(name+' '+d));q.stderr.on('data',d=>process.stderr.write(d));
   q.on('exit',code=>code===0?resolve():reject(Error('Confirmation exit '+code)));
  });
  console.log(name,"AUTOMATIC_CLICK_TO_APP_SHA256_PASS");
  await wait(1800);
`+s.slice(b);
s=s.replace('res.end(pdf);return;',`let pos=0;const timer=setInterval(()=>{if(pos>=pdf.length){clearInterval(timer);res.end();return;}res.write(pdf.subarray(pos,pos+8192));pos+=8192;},30);res.on("close",()=>clearInterval(timer));return;`);
fs.writeFileSync('docs/testes/check-auto-browser-v012.cjs',s);

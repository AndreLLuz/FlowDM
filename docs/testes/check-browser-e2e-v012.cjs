// FluxoDM 0.1.2: real browser download observation, isolated profiles and target download directories.
"use strict";
const {spawn}=require("child_process"),fs=require("fs"),path=require("path"),http=require("http"),assert=require("assert").strict;
const root=path.resolve(__dirname,"../.."),ext=path.join(process.env.LOCALAPPDATA,"Programs","FluxoDM","browser-extension"),base=path.join(root,"target","browser-e2e-final-v012");
const browsers=[["Brave","C:/Program Files/BraveSoftware/Brave-Browser/Application/brave.exe"],["Chrome","C:/Program Files/Google/Chrome/Application/chrome.exe"],["Edge","C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe"]];
const port=19988,pdf=Buffer.concat([Buffer.from("%PDF-1.4\n"),Buffer.alloc(1015,42)]);
const wait=t=>new Promise(r=>setTimeout(r,t));
async function run(name,exe){
 const profile=path.join(base,name+"-capture"),save=fs.mkdtempSync(path.join(base,"downloads-"+name+"-"));
 fs.mkdirSync(profile,{recursive:true}); const fake=path.join(save,"user");const local=path.join(save,"local");fs.mkdirSync(path.join(fake,"Downloads"),{recursive:true});fs.mkdirSync(local,{recursive:true});
 const p=spawn(exe,["--user-data-dir="+profile,"--no-first-run","--no-default-browser-check","--remote-debugging-pipe","--enable-unsafe-extension-debugging","--disable-features=DisableLoadExtensionCommandLineSwitch","about:blank"],{env:{...process.env,USERPROFILE:fake,LOCALAPPDATA:local},stdio:["ignore","ignore","ignore","pipe","pipe"]});
 let seq=0,buf="",pending=new Map();
 p.stdio[4].on("data",b=>{buf+=b.toString();let idx;while((idx=buf.indexOf("\0"))>=0){let m;try{m=JSON.parse(buf.slice(0,idx))}catch{}buf=buf.slice(idx+1);if(m?.id&&pending.has(m.id)){const f=pending.get(m.id);pending.delete(m.id);f(m);}}});
 function call(method,params={},sessionId){return new Promise((resolve,reject)=>{const id=++seq,timer=setTimeout(()=>{pending.delete(id);reject(Error(method+" timeout"))},20000);pending.set(id,m=>{clearTimeout(timer);m.error?reject(Error(JSON.stringify(m.error))):resolve(m.result)});p.stdio[3].write(JSON.stringify({id,method,params,...(sessionId?{sessionId}:{})})+"\0");});}
 async function evalJs(sessionId,expression){const r=await call("Runtime.evaluate",{expression,returnByValue:true,awaitPromise:true},sessionId);if(r.exceptionDetails)throw Error(JSON.stringify(r.exceptionDetails));return r.result.value}
 try{
  await call("Browser.setDownloadBehavior",{behavior:"allow",downloadPath:save});
  const {id}=await call("Extensions.loadUnpacked",{path:ext});console.log(name,"MV3_EXTENSION",id);
  const {targetId:popId}=await call("Target.createTarget",{url:"chrome-extension://"+id+"/popup.html"});
  const pop=(await call("Target.attachToTarget",{targetId:popId,flatten:true})).sessionId;
  await call("Runtime.enable",{},pop);await wait(500);
  const hello=await evalJs(pop,"chrome.runtime.sendMessage({type: 'hello'})");assert(hello.ok,JSON.stringify(hello));console.log(name,"NATIVE_HELLO_PASS"); assert.equal(await evalJs(pop,"document.querySelector('h1').textContent"),"FluxoDM 0.1.2"); const v=await evalJs(pop,"chrome.runtime.getManifest().version");assert.equal(v,"0.1.2");
  await evalJs(pop,"chrome.storage.local.set({enabled:true,observeDownloads:true,observeMedia:true,excludedHosts:'',captureHistory:[]})");
  const {targetId:tabId}=await call("Target.createTarget",{url:"http://127.0.0.1:"+port+"/index.html"});
  const tab=(await call("Target.attachToTarget",{targetId:tabId,flatten:true})).sessionId;
  await call("Runtime.enable",{},tab);await wait(600);
  async function click(selector){await evalJs(tab,"document.querySelector("+JSON.stringify(selector)+").click()")}
  async function history(){return await evalJs(pop,"(async()=> (await chrome.storage.local.get({captureHistory:[]})).captureHistory)()")}
  await click("#normal");
  let seen=false;
  for(let t=0;t<60;t++){
   await wait(150);
   const list=await history();
   if(list.some(x=>x.url==="http://127.0.0.1:"+port+"/sample.pdf")){seen=true;break}
  }
  assert(seen,"observer failed to capture browser-native download");
  let completed=false;
  for(let t=0;t<60;t++){
   await wait(150);
   const files=fs.readdirSync(save).filter(x=>x.toLowerCase().endsWith(".pdf"));
   if(files.length&&fs.readFileSync(path.join(save,files[0])).equals(pdf)){completed=true;break}
  }
  assert(completed,"browser download failed to finish; observer must never cancel download");
  await click("#signed");
  await wait(850);
  const entries=await history();
  assert(!entries.some(x=>x.url.includes("token=")),"query-bearing URL recorded");
  assert(!entries.some(x=>x.url.includes("playlist.m3u8")),"playlist should not be listed");
  assert(entries.length===1,"unexpected automatic capture: "+JSON.stringify(entries));
  console.log(name,"CAPTURE_PASS browser download untouched, link listed, query-bearing link skipped, "+pdf.length+" bytes exact");

  const url="http://127.0.0.1:"+port+"/sample.pdf";
  const sent=await evalJs(pop,"chrome.runtime.sendMessage({type:'download',url:"+JSON.stringify(url)+"})");
  assert(sent.ok,JSON.stringify(sent));
  const sha=require('crypto').createHash('sha256').update(pdf).digest('hex');
  await new Promise((resolve,reject)=>{
   const q=spawn('powershell.exe',['-NoProfile','-ExecutionPolicy','Bypass','-File',path.join(__dirname,'confirm-browser-download-v012.ps1'),'-Url',url,'-Output',path.join(save,'fluxodm-sample.pdf'),'-Sha256',sha]);
   q.stdout.on('data',d=>process.stdout.write(name+' '+d));q.stderr.on('data',d=>process.stderr.write(d));
   q.on('exit',code=>code===0?resolve():reject(Error('GUI confirmation exit '+code)));
  });
  await wait(1800);
 }finally{try{await call("Browser.close")}catch{}p.kill();}
}
(async()=>{
 fs.mkdirSync(base,{recursive:true});
 const server=http.createServer((req,res)=>{
  if(req.url==="/index.html"){
   const html='<html><body><video src="/clip.mp4"></video><a id="normal" href="/sample.pdf" download>Normal</a><a id="signed" href="/sample.pdf?token=secret" download>Private</a></body></html>';
   const body=Buffer.from(html);res.writeHead(200,{"Content-Type":"text/html","Content-Length":body.length});res.end(body);return;
  }
  if(req.url?.startsWith("/sample.pdf")){
   res.writeHead(200,{"Content-Type":"application/pdf","Content-Disposition":"attachment; filename=\"sample.pdf\"","Content-Length":pdf.length});res.end(pdf);return;
  }
  if(req.url==="/clip.mp4"){res.writeHead(404);res.end();return}
  res.writeHead(404);res.end();
 });
 await new Promise(r=>server.listen(port,"127.0.0.1",r));
 let failures=0;
 try{for(const [name,exe] of browsers.filter(([name])=>name===(process.env.FLUXODM_TEST_BROWSER||"Brave"))){try{await run(name,exe)}catch(e){failures++;console.error(name,"CAPTURE_FAIL",e.message)}}}finally{server.close()}
 console.log("BROWSER_CAPTURE_V010",failures?"FAIL "+failures:"PASS");
 if(failures)process.exitCode=1;
})().catch(e=>{console.error(e);process.exitCode=1});

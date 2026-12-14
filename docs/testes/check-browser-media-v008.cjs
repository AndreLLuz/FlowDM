// v0.0.8: real Chrome/Brave/Edge DOM injection (test-only localhost host permission).
// The production manifest has NO permanent host permissions. The test copy is isolated under target/.
"use strict";
const {spawn}=require("child_process"),fs=require("fs"),path=require("path"),http=require("http"),assert=require("assert").strict;
const root=path.resolve(__dirname,"../.."),base=path.join(root,"target","browser-test-v008"),source=path.join(root,"browser-extension"),ext=path.join(base,"media-extension");
const browsers=[["Brave","C:/Program Files/BraveSoftware/Brave-Browser/Application/brave.exe"],["Chrome","C:/Program Files/Google/Chrome/Application/chrome.exe"],["Edge","C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe"]];
const port=19989,wait=t=>new Promise(r=>setTimeout(r,t));
async function run(name,exe){
 const profile=path.join(base,"media-"+name);fs.mkdirSync(profile,{recursive:true});
 const p=spawn(exe,["--user-data-dir="+profile,"--no-first-run","--no-default-browser-check","--remote-debugging-pipe","--enable-unsafe-extension-debugging","--disable-features=DisableLoadExtensionCommandLineSwitch","about:blank"],{stdio:["ignore","ignore","ignore","pipe","pipe"]});
 let seq=0,buf="",pending=new Map();
 p.stdio[4].on("data",b=>{buf+=b.toString();let idx;while((idx=buf.indexOf("\0"))>=0){let m;try{m=JSON.parse(buf.slice(0,idx))}catch{}buf=buf.slice(idx+1);if(m?.id&&pending.has(m.id)){const f=pending.get(m.id);pending.delete(m.id);f(m);}}});
 function call(method,params={},sessionId){return new Promise((resolve,reject)=>{const id=++seq,timer=setTimeout(()=>{pending.delete(id);reject(Error(method+" timeout"))},20000);pending.set(id,m=>{clearTimeout(timer);m.error?reject(Error(JSON.stringify(m.error))):resolve(m.result)});p.stdio[3].write(JSON.stringify({id,method,params,...(sessionId?{sessionId}:{})})+"\0");});}
 async function evalJs(sessionId,expression){const r=await call("Runtime.evaluate",{expression,returnByValue:true,awaitPromise:true},sessionId);if(r.exceptionDetails)throw Error(JSON.stringify(r.exceptionDetails));return r.result.value}
 try{
  const {id}=await call("Extensions.loadUnpacked",{path:ext});console.log(name,"MEDIA_TEST_EXTENSION",id);
  const {targetId:page}=await call("Target.createTarget",{url:"http://127.0.0.1:"+port+"/index.html"});
  const pageSession=(await call("Target.attachToTarget",{targetId:page,flatten:true})).sessionId;
  await call("Runtime.enable",{},pageSession);await wait(450);
  const {targetId:pop}=await call("Target.createTarget",{url:"chrome-extension://"+id+"/popup.html"});
  const popupSession=(await call("Target.attachToTarget",{targetId:pop,flatten:true})).sessionId;
  await call("Runtime.enable",{},popupSession);await wait(450);
  // Extensions may target a tab by chrome.tabs ID (distinct from CDP target ID).
  const tab=await evalJs(popupSession,'(async()=>{const tabs=await chrome.tabs.query({});return tabs.find(t=>t.url?.startsWith("http://127.0.0.1:'+port+'/index.html"))?.id})()');
  assert(Number.isInteger(tab),"page tab not found");
  const scanExpression='(async()=>{const r=await chrome.scripting.executeScript({target:{tabId:'+tab+'},func:scanPageMedia});return r[0].result})()';
  const found=await evalJs(popupSession,scanExpression);
  assert(Array.isArray(found),"injection failed");
  assert(found.some(x=>x.endsWith("/clip.mp4")),"video source not detected");
  assert(found.some(x=>x.endsWith("/music.mp3")),"direct audio anchor not detected");
  assert(!found.some(x=>x.startsWith("blob:")),"blob offered");
  assert(!found.some(x=>x.endsWith(".m3u8")),"HLS offered");
  const check=await evalJs(popupSession,'(async()=>{let ok=0;for(const u of '+JSON.stringify(found)+'){let r=await chrome.runtime.sendMessage({type:"capture",url:u});if(r?.ok)ok++}return {ok,entries:(await chrome.storage.local.get({captureHistory:[]})).captureHistory}})()');
  assert.equal(check.ok,2,"expected two direct media links");
  assert.equal(check.entries.length,2);
  console.log(name,"MEDIA_INJECTION_PASS two direct URLs, blob and HLS skipped (DRM logic checked in unit test)");
 }finally{try{await call("Browser.close")}catch{}p.kill()}
}
(async()=>{
 fs.mkdirSync(base,{recursive:true});if(fs.existsSync(ext))fs.rmSync(ext,{recursive:true,force:true});fs.cpSync(source,ext,{recursive:true});
 // A test-only copy grants ONLY localhost; the real extension remains activeTab-only.
 const m=JSON.parse(fs.readFileSync(path.join(source,"manifest.json"),"utf8"));
 assert(!m.host_permissions,"production manifest must not include host permissions");
 m.host_permissions=["http://127.0.0.1/*"];
 fs.writeFileSync(path.join(ext,"manifest.json"),JSON.stringify(m,null,2));
 const server=http.createServer((req,res)=>{
  if(req.url==="/index.html"){
   const html='<html><body><video src="/clip.mp4"></video><audio src="blob:http://127.0.0.1:'+port+'/blob"></audio><a href="/music.mp3">Audio</a><a href="/stream.m3u8">Playlist</a></body></html>';
   res.writeHead(200,{"Content-Type":"text/html"});res.end(html);return
  }
  res.writeHead(404);res.end();
 });
 await new Promise(r=>server.listen(port,"127.0.0.1",r));
 let failed=0;
 try{for(const [name,exe] of browsers){try{await run(name,exe)}catch(e){failed++;console.error(name,"MEDIA_FAIL",e.message)}}}finally{server.close()}
 console.log("BROWSER_MEDIA_V008",failed?"FAIL "+failed:"PASS");
 if(failed)process.exitCode=1
})().catch(e=>{console.error(e);process.exitCode=1});

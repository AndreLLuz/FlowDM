// Brave-only diagnostic E2E: two automatic captures. Logs come from a temporary instrumented extension copy.
"use strict";
const {spawn}=require("child_process"),fs=require("fs"),path=require("path"),http=require("http"),crypto=require("crypto"),assert=require("assert").strict;
const root=path.resolve(__dirname,"../.."),ext=path.join(root,"browser-extension"),base=path.join(root,"target","browser-auto-e2e-v012");
const exe="C:/Program Files/BraveSoftware/Brave-Browser/Application/brave.exe",port=19988;
const payloads={
 "/first.pdf":Buffer.concat([Buffer.from("%PDF-1.4\nFIRST\n"),Buffer.alloc(262135,0x41)]),
 "/second.pdf":Buffer.concat([Buffer.from("%PDF-1.4\nSECOND\n"),Buffer.alloc(393207,0x42)])
};
const wait=t=>new Promise(r=>setTimeout(r,t));
function sha(b){return crypto.createHash("sha256").update(b).digest("hex")}
async function run(){
 const runRoot=fs.mkdtempSync(path.join(base,"brave-two-")),profile=path.join(runRoot,"profile"),save=path.join(runRoot,"browser-downloads"),probeExt=path.join(runRoot,"extension"),nonce=path.basename(runRoot);
 fs.mkdirSync(save,{recursive:true});fs.mkdirSync(path.join(profile,"Default"),{recursive:true});fs.writeFileSync(path.join(profile,"Default","Preferences"),JSON.stringify({download:{default_directory:save,prompt_for_download:process.env.PROMPT_ON==="1",directory_upgrade:true}}));fs.cpSync(ext,probeExt,{recursive:true});
 const bgPath=path.join(probeExt,"background.js");let bg=fs.readFileSync(bgPath,"utf8");
 const injections=[
  ["async function automaticDownload(item){\n const cfg=await state(),kind=automaticKind(item);",
   "async function automaticDownload(item){\n const cfg=await state(),kind=automaticKind(item);console.log('FLUXDBG:auto',JSON.stringify({id:item?.id,url:item?.url,state:item?.state,mime:item?.mime,filename:item?.filename,kind,cfg}));"],
  ["chrome.downloads.onDeterminingFilename.addListener((item,suggest)=>{\n  let finished=false;",
   "chrome.downloads.onDeterminingFilename.addListener((item,suggest)=>{\n  console.log('FLUXDBG:determining',JSON.stringify({id:item?.id,url:item?.url,state:item?.state,mime:item?.mime,filename:item?.filename}));\n  let finished=false;"],
  ["}catch(e){\n  await chrome.storage.session.set({lastResult:{ok:false,error:e.message}});",
   "}catch(e){\n  console.log('FLUXDBG:error',String(e?.stack||e));\n  await chrome.storage.session.set({lastResult:{ok:false,error:e.message}});"]
 ];
 for(const [before,after] of injections){assert(bg.includes(before),"diagnostic injection anchor missing");bg=bg.replace(before,after)}
 fs.writeFileSync(bgPath,bg,"utf8");
 const p=spawn(exe,["--user-data-dir="+profile,"--no-first-run","--no-default-browser-check","--remote-debugging-pipe","--enable-unsafe-extension-debugging","--disable-features=DisableLoadExtensionCommandLineSwitch","about:blank"],{stdio:["ignore","ignore","ignore","pipe","pipe"]});
 let seq=0,buf="",pending=new Map(),debugLines=[];
 p.stdio[4].on("data",b=>{buf+=b.toString();let idx;while((idx=buf.indexOf("\0"))>=0){let m;try{m=JSON.parse(buf.slice(0,idx))}catch{}buf=buf.slice(idx+1);if(m?.id&&pending.has(m.id)){const f=pending.get(m.id);pending.delete(m.id);f(m)}else if(m?.method==="Runtime.consoleAPICalled"){debugLines.push((m.params.args||[]).map(a=>a.value??a.description??"").join(" "))}}});
 function call(method,params={},sessionId){return new Promise((resolve,reject)=>{const id=++seq,timer=setTimeout(()=>{pending.delete(id);reject(Error(method+" timeout"))},20000);pending.set(id,m=>{clearTimeout(timer);m.error?reject(Error(JSON.stringify(m.error))):resolve(m.result)});p.stdio[3].write(JSON.stringify({id,method,params,...(sessionId?{sessionId}:{})})+"\0")})}
 async function evaluate(session,expression){const r=await call("Runtime.evaluate",{expression,returnByValue:true,awaitPromise:true},session);if(r.exceptionDetails)throw Error(JSON.stringify(r.exceptionDetails));return r.result.value}
 const server=http.createServer((req,res)=>{
  if(req.url==="/index.html"){
   const html='<html><body><a id="first" href="/first.pdf?run='+nonce+'" target="_blank" style="display:block;width:300px;height:40px">First</a><a id="second" href="/second.pdf?run='+nonce+'" target="_blank" style="display:block;width:300px;height:40px">Second</a></body></html>';
   const body=Buffer.from(html);res.writeHead(200,{"Content-Type":"text/html","Content-Length":body.length});res.end(body);return;
  }
  const body=payloads[new URL(req.url,"http://127.0.0.1").pathname];
  if(body){res.writeHead(200,{"Content-Type":"application/pdf","Content-Disposition":'attachment; filename="'+path.basename(new URL(req.url,"http://127.0.0.1").pathname)+'"',"Content-Length":body.length});let pos=0;const timer=setInterval(()=>{if(pos>=body.length){clearInterval(timer);res.end();return}res.write(body.subarray(pos,Math.min(pos+8192,body.length)));pos+=8192},20);res.on("close",()=>clearInterval(timer));return}
  res.writeHead(404);res.end();
 });
 await new Promise(r=>server.listen(port,"127.0.0.1",r));
 let passed=false;
 try{
  const {id}=await call("Extensions.loadUnpacked",{path:probeExt});
  assert.equal(id,"hoijmklneijgogldgnhekipgponlhpph","extension ID differs from native host allowlist");
  const {targetId:popId}=await call("Target.createTarget",{url:"chrome-extension://"+id+"/popup.html"});
  const pop=(await call("Target.attachToTarget",{targetId:popId,flatten:true})).sessionId;await call("Runtime.enable",{},pop);await wait(500);
  const hello=await evaluate(pop,"chrome.runtime.sendMessage({type:'hello'})");assert(hello?.ok,JSON.stringify(hello));
  await evaluate(pop,"chrome.storage.local.set({enabled:true,autoCapture:true,observeDownloads:true,observeMedia:true,excludedHosts:'',captureHistory:[]})");
  await call("Target.setDiscoverTargets",{discover:true});
  const targets0=await call("Target.getTargets"),sw0=targets0.targetInfos?.find(x=>x.type==="service_worker");
  assert(sw0,"extension service worker target missing");
  const sw=(await call("Target.attachToTarget",{targetId:sw0.targetId,flatten:true})).sessionId;await call("Runtime.enable",{},sw);
  const {targetId:tabId}=await call("Target.createTarget",{url:"http://127.0.0.1:"+port+"/index.html"});
  const tab=(await call("Target.attachToTarget",{targetId:tabId,flatten:true})).sessionId;await call("Runtime.enable",{},tab);await wait(400);
  const urlA="http://127.0.0.1:"+port+"/first.pdf?run="+nonce,urlB="http://127.0.0.1:"+port+"/second.pdf?run="+nonce;
  const helper=path.join(__dirname,"confirm-browser-download-v012.ps1");
  if(process.env.BRIDGE_ONLY==="1"){
   const sentA=await evaluate(sw,"sendUrl("+JSON.stringify(urlA)+",'first.pdf',true)");assert(sentA?.ok,JSON.stringify(sentA));
   const one=await accept(urlA,path.join(runRoot,"first-from-fluxodm.pdf"),payloads["/first.pdf"]);
   const sentB=await evaluate(sw,"sendUrl("+JSON.stringify(urlB)+",'second.pdf',true)");assert(sentB?.ok,JSON.stringify(sentB));
   const two=await accept(urlB,path.join(runRoot,"second-from-fluxodm.pdf"),payloads["/second.pdf"],true);
   assert(one.includes("BROWSER_TO_FLUXODM_SHA256_PASS"));assert(two.includes("BROWSER_TO_FLUXODM_SHA256_PASS"));
   console.log("BRAVE_TWO_NATIVE_BRIDGE_CONFIRMATIONS=PASS");passed=true;return;
  }
  const clickAt=async(x,y)=>{await call("Input.dispatchMouseEvent",{type:"mouseMoved",x,y},tab);await call("Input.dispatchMouseEvent",{type:"mousePressed",x,y,button:"left",clickCount:1},tab);await call("Input.dispatchMouseEvent",{type:"mouseReleased",x,y,button:"left",clickCount:1},tab)};
  await clickAt(50,25);await wait(180);await clickAt(50,70);
  const deadline=Date.now()+20000;let a,b,escaped=false;
  do{
   [a,b]=await Promise.all([evaluate(pop,"chrome.downloads.search({url:"+JSON.stringify(urlA)+"})"),evaluate(pop,"chrome.downloads.search({url:"+JSON.stringify(urlB)+"})")]);
   if(a.length===1&&b.length===1&&a[0].state==="interrupted"&&b[0].state==="interrupted")break;
   if(a.some(x=>x.state==="complete")||b.some(x=>x.state==="complete")){escaped=true;await wait(500);break}
   await wait(200);
  }while(Date.now()<deadline);
  if(escaped){
   const local=await evaluate(pop,"chrome.storage.local.get(null)"),session=await evaluate(pop,"chrome.storage.session.get(null)");
   const workerState=await evaluate(sw,"({determining:chrome.downloads.onDeterminingFilename.hasListeners(),created:chrome.downloads.onCreated.hasListeners(),inFlight:inFlight.size,determiningIds:determiningIds.size,automaticIds:automaticIds.size})");
   throw Error("Browser download escaped; diagnostics="+JSON.stringify({a,b,local,session,workerState,debugLines}));
  }
  assert.equal(a.length,1);assert.equal(b.length,1);
  assert.equal(a[0].state,"interrupted");assert.equal(b[0].state,"interrupted");
  function accept(url,file,body,closeApp=false){return new Promise((resolve,reject)=>{const args=["-NoProfile","-ExecutionPolicy","Bypass","-File",helper,"-Url",url,"-Output",file,"-Sha256",sha(body)];if(closeApp)args.push("-CloseApp");const q=spawn("powershell.exe",args);let out="",err="";q.stdout.on("data",x=>out+=x);q.stderr.on("data",x=>err+=x);q.on("error",reject);q.on("exit",code=>code===0?resolve(out.trim()):reject(Error(err||out||"Confirmation helper exit "+code)))})}
  const one=await accept(urlA,path.join(runRoot,"first-from-fluxodm.pdf"),payloads["/first.pdf"]);
  const two=await accept(urlB,path.join(runRoot,"second-from-fluxodm.pdf"),payloads["/second.pdf"],true);
  assert(one.includes("BROWSER_TO_FLUXODM_SHA256_PASS"));assert(two.includes("BROWSER_TO_FLUXODM_SHA256_PASS"));
  console.log("BRAVE_TWO_SUCCESSIVE_AUTOCAPTURES=PASS");
  console.log("first="+sha(payloads["/first.pdf"])+" second="+sha(payloads["/second.pdf"]));passed=true;
 }finally{try{await call("Browser.close")}catch{}p.kill();server.close();if(passed)fs.rmSync(runRoot,{recursive:true,force:true});else console.error("Diagnostics preserved at "+runRoot)}
}
(async()=>{fs.mkdirSync(base,{recursive:true});await run()})().catch(e=>{console.error("BRAVE_TWO_SUCCESSIVE_AUTOCAPTURES=FAIL",e.stack||e);process.exitCode=1});

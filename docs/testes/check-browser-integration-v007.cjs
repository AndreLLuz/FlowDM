// v0.0.7 real isolated Brave/Chrome/Edge -> extension -> native host -> Win32 GUI -> HTTP.
"use strict";
const {spawn,spawnSync}=require("child_process"),fs=require("fs"),path=require("path"),http=require("http");
const root=path.resolve(__dirname,"../.."),ext=path.join(root,"browser-extension"),release=path.join(root,"target","release-v007","release"),appExe=path.join(release,"fluxodm.exe"),guiScript=path.join(__dirname,"check-browser-gui-v007.ps1");
const browsers=[["Brave","C:/Program Files/BraveSoftware/Brave-Browser/Application/brave.exe"],["Chrome","C:/Program Files/Google/Chrome/Application/chrome.exe"],["Edge","C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe"]];
const wait=ms=>new Promise(r=>setTimeout(r,ms));
function gui(action,url,output,expectedPid){
 const args=["-NoProfile","-ExecutionPolicy","Bypass","-File",guiScript,"-Action",action,"-ExpectedPid",String(expectedPid)];
 if(url)args.push("-Url",url);if(output)args.push("-Output",output);
 const r=spawnSync("powershell.exe",args,{encoding:"utf8",timeout:30000});
 if(r.status!==0)throw Error("GUI "+action+": "+(r.stderr||r.stdout||r.error));
 console.log("GUI",String(r.stdout).trim());
}
async function run(name,exe,port){
 const base=path.join(root,"target","browser-test-v007"),profile=path.join(base,name+"-integration"),sandbox=path.join(base,"app-"+name),download=path.join(base,"downloads",name.toLowerCase()+".bin"),url="http://127.0.0.1:"+port+"/"+name.toLowerCase()+".bin";
 for(const dir of [profile,sandbox,path.join(sandbox,"local"),path.dirname(download)])fs.mkdirSync(dir,{recursive:true});
 const app=spawn(appExe,[],{cwd:release,env:{...process.env,USERPROFILE:sandbox,LOCALAPPDATA:path.join(sandbox,"local")},stdio:"ignore",windowsHide:false});
 await wait(700);
 const p=spawn(exe,["--user-data-dir="+profile,"--no-first-run","--no-default-browser-check","--remote-debugging-pipe","--enable-unsafe-extension-debugging","--disable-features=DisableLoadExtensionCommandLineSwitch","about:blank"],{stdio:["ignore","ignore","ignore","pipe","pipe"]});
 let seq=0,buf="",pending=new Map();
 p.stdio[4].on("data",b=>{buf+=b.toString();let i;while((i=buf.indexOf("\0"))>=0){let m;try{m=JSON.parse(buf.slice(0,i))}catch{}buf=buf.slice(i+1);if(m?.id&&pending.has(m.id)){const f=pending.get(m.id);pending.delete(m.id);f(m);}}});
 function call(method,params={},sessionId){return new Promise((resolve,reject)=>{let id=++seq;let timer=setTimeout(()=>{pending.delete(id);reject(Error(method+" timeout"))},15000);pending.set(id,m=>{clearTimeout(timer);m.error?reject(Error(JSON.stringify(m.error))):resolve(m.result)});p.stdio[3].write(JSON.stringify({id,method,params,...(sessionId?{sessionId}:{})})+"\0");});}
 try{
  const {id}=await call("Extensions.loadUnpacked",{path:ext});
  console.log(name,"EXTENSION_ID",id);
  // A message sent by the service worker to itself may have no receiver. A real extension popup is the sender.
  const {targetId}=await call("Target.createTarget",{url:"chrome-extension://"+id+"/popup.html"});
  const {sessionId}=await call("Target.attachToTarget",{targetId,flatten:true});
  await call("Runtime.enable",{},sessionId);
  await wait(450);
  async function evaluate(expression){const result=await call("Runtime.evaluate",{expression,awaitPromise:true,returnByValue:true},sessionId);if(result.exceptionDetails)throw Error(JSON.stringify(result.exceptionDetails));return result.result.value;}
  async function send(message){return await evaluate("(async()=>await new Promise(resolve=>chrome.runtime.sendMessage("+JSON.stringify(message)+",r=>resolve({response:r,error:chrome.runtime.lastError?.message||null}))))()");}
  const hello=await send({type:"hello"});console.log(name,"HELLO",JSON.stringify(hello));if(!hello.response?.ok)throw Error("handshake failed");
  const invalid=await send({type:"download",url:"file:///C:/invalid"});if(invalid.response?.ok)throw Error("invalid scheme accepted");
  await evaluate("chrome.storage.local.set({enabled:false})");
  const disabled=await send({type:"download",url});if(disabled.response?.ok)throw Error("disabled extension accepted link");
  await evaluate("chrome.storage.local.set({enabled:true,excludedHosts:'127.0.0.1'})");
  const excluded=await send({type:"download",url});if(excluded.response?.ok)throw Error("blocked host accepted link");
  await evaluate("chrome.storage.local.set({enabled:true,excludedHosts:''})");
  const dispatched=await send({type:"download",url});console.log(name,"DISPATCH",JSON.stringify(dispatched));if(!dispatched.response?.ok)throw Error("dispatch failed");
  const busy=await send({type:"download",url});console.log(name,"BUSY",JSON.stringify(busy));if(busy.response?.ok)throw Error("busy dialog overwritten");
  gui("Start",url,download,app.pid);
  let good=false;
  for(let t=0;t<150;t++){await wait(100);try{const bytes=fs.readFileSync(download);if(bytes.length===1024&&bytes.every(b=>b===42)){good=true;break;}}catch{}}
  if(!good)throw Error("download incomplete or content mismatch: "+download);
  console.log(name,"PASS","real HTTP downloaded 1024 bytes; confirmation, no overwrite, disabled/excluded/invalid blocked");
 }finally{
  try{await call("Browser.close")}catch{}p.kill();
  try{gui("Close",null,null,app.pid)}catch(e){console.error(name,"GUI CLEANUP",e.message)}
  await wait(300);
  if(app.exitCode===null){app.kill();await wait(200)}
 }
}
(async()=>{
 // Do not dispatch links to the user's already-open application: WM_COPYDATA locates windows by title.
 const existing=spawnSync("powershell.exe",["-NoProfile","-Command","@(Get-Process fluxodm -ErrorAction SilentlyContinue).Count"],{encoding:"utf8",timeout:15000});
 if(existing.status!==0||Number(String(existing.stdout).trim())!==0)throw Error("FluxoDM already running: do not interfere with user's GUI");
 let failures=0;const port=19987;const data=Buffer.alloc(1024,42);
 const server=http.createServer((req,res)=>{
  const common={"Content-Type":"application/octet-stream","Accept-Ranges":"bytes","ETag":'"fdm007test"',"Last-Modified":"Mon, 14 Dec 2026 12:00:00 GMT"};
  let start=0,end=data.length-1,code=200;const match=/^bytes=(\d+)-(\d*)/.exec(req.headers.range||"");
  if(match){start=+match[1];if(match[2])end=Math.min(end,+match[2]);code=206;common["Content-Range"]="bytes "+start+"-"+end+"/"+data.length}
  if(start>=data.length||end<start){res.writeHead(416,{"Content-Range":"bytes */"+data.length});res.end();return;}
  const body=data.subarray(start,end+1);res.writeHead(code,{...common,"Content-Length":body.length});res.end(req.method==="HEAD"?undefined:body);
 });
 await new Promise(r=>server.listen(port,"127.0.0.1",r));
 try{for(const [name,exe] of browsers){try{await run(name,exe,port)}catch(e){failures++;console.error(name,"FAIL",e.message)}}}finally{server.close()}
 console.log("BROWSER_E2E",failures?"FAIL "+failures:"PASS");
 if(failures)process.exitCode=1
})().catch(e=>{console.error(e);process.exitCode=1});

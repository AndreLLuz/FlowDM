// FluxoDM v0.1.2: automated MV3 policy, consent, capture and user-confirmed transfer tests.
"use strict";
const fs=require("fs"),vm=require("vm"),path=require("path"),assert=require("assert").strict;
const root=path.resolve(__dirname,"../.."),dir=path.join(root,"browser-extension");
const manifest=JSON.parse(fs.readFileSync(path.join(dir,"manifest.json"),"utf8"));
assert.equal(manifest.manifest_version,3);assert.equal(manifest.version,"0.1.2");
for(const p of ["nativeMessaging","downloads","scripting","storage","activeTab","contextMenus"])assert(manifest.permissions.includes(p),p);
for(const p of ["cookies","webRequest","webRequestBlocking","declarativeNetRequest"])assert(!manifest.permissions.includes(p),"excess permission: "+p);
assert(!manifest.host_permissions,"no permanent host access");
const policy=require(path.join(dir,"capture.js"));
assert.equal(policy.hostname("https://example.org/a.zip"),"example.org");
assert(policy.blocked("a.test.local","*.test.local"));assert(!policy.blocked("test.local","*.test.local"));
assert(!policy.safeUrl("file:///C:/foo"));assert(!policy.safeUrl("https://alice:secret@site.test/a.zip"));
assert(!policy.safeCandidateUrl("https://site.test/file.zip?token=abc"));
assert(!policy.safeCandidateUrl("https://site.test/file.zip#fragment"));
assert.equal(policy.mediaKind("https://site.test/video.mp4",""),"media");
assert.equal(policy.mediaKind("https://site.test/live.m3u8","application/vnd.apple.mpegurl"),null);
assert.equal(policy.mediaKind("https://site.test/live.mpd","application/dash+xml"),null);
assert.equal(policy.downloadKind({url:"https://site.test/document.pdf",mime:"application/pdf",state:"in_progress"}),"file");
assert.equal(policy.downloadKind({url:"https://site.test/movie.mp4",state:"in_progress"}),"media");
assert.equal(policy.downloadKind({url:"https://site.test/live.mpd",mime:"application/octet-stream"}),null);
assert.equal(policy.downloadKind({url:"https://site.test/file.bin?sig=secret",mime:"application/octet-stream"}),null);
assert.equal(policy.downloadKind({url:"https://site.test/file.zip",byExtensionId:"other"}),null);
assert.equal(policy.downloadKind({url:"https://site.test/file.zip",state:"complete"}),null);
const scan=require(path.join(dir,"page-scan.js"));
const oldD=global.document,oldL=global.location;
try{
 global.location={href:"https://site.test/page"};
 const media=[
  {mediaKeys:null,currentSrc:"https://site.test/a.mp4",src:"",querySelectorAll:()=>[{src:"/b.mp3"}]},
  {mediaKeys:{},currentSrc:"https://site.test/encrypted.mp4",src:"",querySelectorAll:()=>[]},
  {mediaKeys:null,currentSrc:"blob:https://site.test/aaa",src:"",querySelectorAll:()=>[]}
 ];
 global.document={querySelectorAll:s=>s==="video,audio"?media:[{href:"https://site.test/c.webm"},{href:"https://site.test/other.html"},{href:"https://site.test/c.webm"}]};
 const found=scan();assert.deepEqual(found,["https://site.test/a.mp4","https://site.test/b.mp3","https://site.test/c.webm"]);
}finally{global.document=oldD;global.location=oldL}
const runtimeId="abcdefghijklmnopabcdefghijklmnop";
let installed,clicked,messageListener,downloadListener,lastResult;
const calls=[],menus=[];
let storage={autoCapture:false,enabled:true,excludedHosts:"",observeDownloads:false,observeMedia:false,captureHistory:[]};
const chrome={
 action:{onClicked:{addListener:()=>{}},setBadgeText:async()=>{},setBadgeBackgroundColor:async()=>{},setTitle:async()=>{}},
 runtime:{onStartup:{addListener:()=>{}},openOptionsPage:async()=>{},id:runtimeId,lastError:null,onInstalled:{addListener:f=>installed=f},onMessage:{addListener:f=>messageListener=f},sendNativeMessage:(host,payload,cb)=>{calls.push([host,payload]);cb({ok:true,app:"FluxoDM",release:"0.1.2",version:1})}},
 downloads:{onCreated:{addListener:f=>downloadListener=f}},
 contextMenus:{create:m=>menus.push(m),removeAll:cb=>{menus.length=0;cb()},onClicked:{addListener:f=>clicked=f}},
 storage:{onChanged:{addListener:()=>{}},
  local:{get:async defaults=>({...defaults,...storage}),set:async obj=>{storage={...storage,...obj}}},
  session:{set:async obj=>{lastResult=obj.lastResult}}
 }
};
const context=vm.createContext({chrome,URL,Promise,Date,setTimeout,clearTimeout,console});
context.importScripts=(file)=>vm.runInContext(fs.readFileSync(path.join(dir,file),"utf8"),context,{filename:file});
vm.runInContext(fs.readFileSync(path.join(dir,"background.js"),"utf8"),context,{filename:"background.js"});
installed();installed();assert.equal(menus.length,2);assert.equal(menus[0].title,"Baixar com FluxoDM");
assert.equal(typeof downloadListener,"function");
function ask(obj,id=runtimeId){return new Promise((resolve,reject)=>{const accepted=messageListener(obj,{id},resolve);if(!accepted)return resolve(null);setTimeout(()=>reject(Error("missing response "+obj.type)),2500)})}
(async()=>{
 let result=await ask({type:"hello"});assert(result.ok);
 assert.equal((await ask({type:"hello"},"wrong")),null);
 let count=calls.length;
 await downloadListener({url:"https://site.test/new.zip",state:"in_progress"});
 assert.equal(storage.captureHistory.length,0,"opt-in disabled");
 assert.equal(calls.length,count,"no automatic native request");
 storage.observeDownloads=true;
 await downloadListener({url:"https://site.test/new.zip",state:"in_progress"});
 assert.equal(storage.captureHistory.length,1);assert.equal(storage.captureHistory[0].kind,"file");
 await downloadListener({url:"https://site.test/new.zip",state:"in_progress"});
 assert.equal(storage.captureHistory.length,1,"dedup");
 await downloadListener({url:"https://site.test/private.zip?token=secret",state:"in_progress"});
 assert.equal(storage.captureHistory.length,1,"no signed links recorded");
 await downloadListener({url:"https://site.test/live.m3u8",mime:"application/octet-stream"});
 assert.equal(storage.captureHistory.length,1,"no playlist recording");
 await downloadListener({url:"https://site.test/av.mp4",mime:"video/mp4"});
 assert.equal(storage.captureHistory.length,1,"media separately opt-in");
 storage.observeMedia=true;
 await downloadListener({url:"https://site.test/av.mp4",mime:"video/mp4"});
 assert.equal(storage.captureHistory.length,2);
 storage.excludedHosts="*.blocked.test";
 await downloadListener({url:"https://a.blocked.test/data.zip"});
 assert.equal(storage.captureHistory.length,2);
 storage.observeMedia=false;
 result=await ask({type:"capture",url:"https://site.test/public.mp4"});
 assert(result.ok,"manual scan allowed with explicit click");
 result=await ask({type:"capture",url:"https://site.test/protected.mpd"});
 assert(!result.ok,"reject DASH");
 result=await ask({type:"capture",url:"https://site.test/media.mp4?auth=secret"});
 assert(!result.ok,"never store query-bearing candidate");
 result=await ask({type:"listCaptures"});assert(result.ok&&result.entries.length===3);
 assert(!JSON.stringify(result.entries).includes("secret"));
 storage.enabled=false;
 await downloadListener({url:"https://site.test/disallowed.zip"});
 assert.equal(storage.captureHistory.length,3,"disabled means no observation");
 result=await ask({type:"download",url:"https://site.test/manual.zip"});
 assert(!result.ok,"disabled means no native calls");
 storage.enabled=true;
 clicked({menuItemId:"fluxodm-send-link",linkUrl:"https://site.test/manual.zip"});
 await new Promise(r=>setTimeout(r,30));
 assert(lastResult.ok,"manual context menu");
 result=await ask({type:"download",url:"https://site.test/manual.zip"});
 assert(result.ok&&calls.at(-1)[1].type==="download");
 result=await ask({type:"clearCaptures"});assert(result.ok);
 assert.equal((await ask({type:"listCaptures"})).entries.length,0);
 for(let i=0;i<45;i++)await downloadListener({url:"https://site.test/item-"+i+".zip",state:"in_progress"});
 assert.equal((await ask({type:"listCaptures"})).entries.length,35,"bounded history");
 storage.captureHistory=[];
 await Promise.all(Array.from({length:30},(_,i)=>downloadListener({url:"https://site.test/concurrent-"+i+".zip",state:"in_progress"})));
 assert.equal((await ask({type:"listCaptures"})).entries.length,30,"concurrent observations must not overwrite one another");
 assert.equal(calls.length,count+2,"no native call on observation; only manual");
 console.log("EXTENSION_V010_TESTS=PASS: permissions, opt-in, history 35, dedupe, query privacy, MIME, HLS/DASH, EME, popup scanner, manual native handoff");
})().catch(e=>{console.error(e);process.exitCode=1});

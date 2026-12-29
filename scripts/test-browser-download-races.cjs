"use strict";
const fs=require("node:fs"),path=require("node:path"),vm=require("node:vm"),assert=require("node:assert/strict");
const extension=path.resolve(__dirname,"../browser-extension");
const stateRace="Download must be in progress";
const firefoxScripts=[];
vm.runInNewContext(fs.readFileSync(path.join(extension,"background.js"),"utf8"),{
 importScripts:name=>firefoxScripts.push(name)
});
firefoxScripts.push("background.js");

function fixture(options={}){
 const prefs={enabled:true,autoCapture:true,observeDownloads:true,observeMedia:true,excludedHosts:""};
 const session={},calls=[],unchecked=[],nativeMessages=[];
 let runtimeError=null,errorRead=false,determiningListener=null,requestListener=null,runtimeMessageListener=null,createdListener=null,headersListener=null,beforeRequestListener=null;
 const current={id:41,url:"https://site.test/file.pdf",finalUrl:"https://site.test/file.pdf",filename:"file.pdf",mime:"application/pdf",state:"in_progress",paused:false};
 const errors={pause:options.pauseError,cancel:options.cancelError,resume:options.resumeError};
 if(options.pauseError===stateRace||/cannot be paused since it is in state complete/.test(options.pauseError||""))current.state="complete";
 const chrome={
  runtime:{
   id:"race-test",
   get lastError(){if(runtimeError)errorRead=true;return runtimeError},
   onInstalled:{addListener:()=>{}},onStartup:{addListener:()=>{}},onMessage:{addListener:listener=>{runtimeMessageListener=listener}},
   sendNativeMessage(_host,message,callback){calls.push(["sendNativeMessage",message.type]);nativeMessages.push(message);
    if(message.type==="getSpecialKeys")return callback({ok:true,enabled:options.specialEnabled!==false,keys:options.specialKeys||["Del"],force_enabled:options.forceEnabled===true,force_keys:options.forceKeys||["Ins"],force_right_click:options.forceRightClick===true,force_downloads_only:options.forceDownloadsOnly!==false});
    if(message.type==="getUiPreferences")return callback({ok:true,context_download_link:true,panels:{media_enabled:true,media_compact:true,links_enabled:true,links_compact:false,formats:"mp4 webm mp3",excluded_sites:"",link_sites:""}});
    if(message.type==="getCaptureRules")return callback({ok:true,rules:{auto_capture:true,capture_files:true,capture_media:true,minimum_size_mb:0,excluded_hosts:[],excluded_url_patterns:[],excluded_extensions:[],file_extensions:["pdf"],media_extensions:["mp4"],...options.rules}});
    if(message.type==="download"&&message.automatic&&options.rules?.auto_capture===false)return callback({ok:false,excluded:true});
    if(message.type==="saveCaptureRules")return callback({ok:true});
    callback(options.reply||{ok:true})
   }
  },
  webRequest:{onBeforeSendHeaders:{addListener:listener=>{requestListener=listener}},
   onBeforeRequest:{addListener:listener=>{beforeRequestListener=listener}},
   onHeadersReceived:{addListener:listener=>{headersListener=listener}},
   onCompleted:{addListener:()=>{}},onErrorOccurred:{addListener:()=>{}}},
  storage:{
   local:{get:async defaults=>({...defaults,...prefs,captureRulesMigrated:true}),set:async values=>Object.assign(prefs,values),remove:async keys=>keys.forEach(key=>prefs[key]=undefined)},
   session:{get:async defaults=>({...defaults,...session}),set:async values=>Object.assign(session,values)},
   onChanged:{addListener:()=>{}}
  },
  action:{onClicked:{addListener:()=>{}},setBadgeText:async value=>calls.push(["badge",value.text]),setBadgeBackgroundColor:async()=>{},setTitle:async value=>calls.push(["title",value.title])},
  contextMenus:{removeAll:callback=>callback(),create:()=>{},onClicked:{addListener:()=>{}}},
  downloads:{
   onCreated:{addListener:listener=>{createdListener=listener}},
   onDeterminingFilename:{addListener:listener=>{determiningListener=listener}},
   pause(id,callback){return invoke("pause",id,callback)},
   cancel(id,callback){return invoke("cancel",id,callback)},
   resume(id,callback){return invoke("resume",id,callback)},
   search:async()=>[{...current}]
  }
 };
 function invoke(method,id,callback){
  calls.push([method,id]);
  const promiseError=options.promiseErrors?.[method];
  if(promiseError){if(method==="cancel")current.state="interrupted";return Promise.reject(new Error(promiseError))}
  const message=errors[method];
  runtimeError=message?{message}:null;errorRead=false;
  if(!message){
   if(method==="pause"){
    current.paused=true;
    if(options.firefox){current.state="interrupted";current.canResume=true;}
   }
   if(method==="cancel")current.state="interrupted";
   if(method==="resume"){current.paused=false;current.state="in_progress";}
  }
  callback();
  if(runtimeError&&!errorRead)unchecked.push(method+":"+runtimeError.message);
  runtimeError=null;
 }
 const browser=options.firefox?{storage:chrome.storage,action:chrome.action,downloads:{search:chrome.downloads.search}}:undefined;
 const context=vm.createContext({chrome,browser,URL,Promise,Set,Number,Error,TextEncoder,console,setTimeout,clearTimeout});
 const load=name=>vm.runInContext(fs.readFileSync(path.join(extension,name),"utf8"),context);
 if(options.firefox){
  delete chrome.downloads.onDeterminingFilename;
  for(const name of firefoxScripts)load(name);
 }else{
  context.importScripts=load;
  load("background.js");
 }
 return {context,calls,unchecked,session,current,nativeMessages,get determiningListener(){return determiningListener},get requestListener(){return requestListener},get runtimeMessageListener(){return runtimeMessageListener},get createdListener(){return createdListener},get headersListener(){return headersListener},get beforeRequestListener(){return beforeRequestListener}};
}
const item={id:41,url:"https://site.test/file.pdf",finalUrl:"https://site.test/file.pdf",filename:"file.pdf",mime:"application/pdf",state:"in_progress"};
(async()=>{
 const capture=fs.readFileSync(path.join(extension,"capture.js"),"utf8");
 assert(!/chrome\.downloads\.(?:pause|resume|cancel|erase)\s*\(/.test(capture),"capture policy must not call download state APIs");

 // Chromium implements suggest() by calling downloadsInternal.determineFilename
 // without a callback. A canceled item is rejected with kNotInProgress.
 let f=fixture();
 const googleUrl="https://takeout-download-drive.usercontent.google.com/download/archive.zip?token=test";
 assert.equal((await f.context.sendUrl(googleUrl,"archive.zip",true)).ok,false);
 f.requestListener({method:"GET",url:googleUrl,requestHeaders:[{name:"Cookie",value:"SID=synthetic"},{name:"User-Agent",value:"Browser/123"},{name:"Authorization",value:"ignored"}]});
 assert.equal((await f.context.sendUrl(googleUrl,"archive.zip",true)).ok,true);
 const googleMessage=f.nativeMessages.find(message=>message.type==="download");
 assert.equal(googleMessage.request_headers.cookie,"SID=synthetic");
 assert.equal(googleMessage.request_headers["user-agent"],"Browser/123");
 assert.equal(googleMessage.request_headers.authorization,undefined);
 const specialUrl="https://site.test/file.pdf";
 async function reportSpecial(f,keys,url=specialUrl,button=0){
  return new Promise(resolve=>{
   const pending=f.runtimeMessageListener({type:"specialKeyClick",url,keys,button},{id:"race-test",tab:{id:9}},resolve);
   assert.equal(pending,true,"special-key validation is asynchronous through the native host");
  });
 }
 for(const key of ["Alt","Shift","Ctrl","Del"]){
  f=fixture({specialKeys:[key]});
  assert.equal((await reportSpecial(f,[key])).ok,true,`${key} can be selected independently`);
  assert.equal(await f.context.automaticDownload({...item,id:72,url:specialUrl}),false,`${key} keeps the download in the browser`);
  assert.equal(f.calls.some(call=>call[0]==="pause"),false,"prevent key must not pause the browser download");
 }
 f=fixture({specialKeys:["Del"]});
 assert.equal((await reportSpecial(f,["Alt"])).ok,false,"an unselected key is ignored");
 assert.equal(await f.context.automaticDownload({...item,id:73,url:specialUrl}),true,"unselected key leaves normal capture behavior intact");
 f=fixture({specialEnabled:false,specialKeys:["Del"]});
 assert.equal((await reportSpecial(f,["Del"])).ok,false,"disabled special-key option does not block");
 for(const key of ["Alt","Shift","Ctrl","Ins"]){
  f=fixture({forceEnabled:true,forceKeys:[key],forceDownloadsOnly:true,rules:{auto_capture:false,file_extensions:[]}});
  const result=await reportSpecial(f,[key]);
  assert.equal(result.mode,"force",`${key} can independently force capture`);
  assert.equal(result.handled,true,"direct PDF opens FlowDM without waiting for a browser download event");
  assert(f.nativeMessages.some(message=>message.type==="download"&&message.url===specialUrl&&!message.automatic),"forced PDF reaches the native host as explicit confirmation even when removed from the list");
 }
 f=fixture({forceEnabled:true,forceKeys:["Ins"],forceDownloadsOnly:true});
 const neutralUrl="https://site.test/download";
 assert.equal((await reportSpecial(f,["Ins"],neutralUrl)).mode,"force");
 assert.equal(await f.context.automaticDownload({...item,id:75,url:neutralUrl,filename:"page.html",mime:"text/html"}),false,"download-only filter excludes web pages");
 f=fixture({forceEnabled:true,forceKeys:["Ins"],forceDownloadsOnly:false});
 assert.equal((await reportSpecial(f,["Ins"],"https://site.test/mystery.zzz")).handled,true,"disabling the filter forces an otherwise unclassified direct link");
 f=fixture({forceEnabled:true,forceKeys:["Ins"],rules:{auto_capture:false,file_extensions:[]}});
 assert.equal((await reportSpecial(f,["Ins"],neutralUrl)).mode,"force");
 f.current.finalUrl=neutralUrl;
 assert.equal(await f.context.automaticDownload({...item,id:76,url:neutralUrl,filename:"file.pdf",mime:"application/pdf"}),true,"actual download event also bypasses the native automatic filter");
 assert(f.nativeMessages.some(message=>message.type==="download"&&!message.automatic));
 f=fixture({forceEnabled:true,forceKeys:["Ins"],forceRightClick:true});
 assert.equal((await reportSpecial(f,["Ins"],specialUrl,0)).ok,false,"right-click mode ignores left clicks");
 assert.equal((await reportSpecial(f,["Ins"],specialUrl,2)).ok,true,"right-click mode sends the link directly");
 assert(f.nativeMessages.some(message=>message.type==="download"),"right-click force reaches the native host");
 f=fixture({specialKeys:["Del"],forceEnabled:true,forceKeys:["Del"]});
 assert.equal((await reportSpecial(f,["Del"])).mode,"prevent","prevent wins if a key is selected in both groups");
 const listeners={};let sent=[];
 let replayed=0;
 class FakeElement{closest(){return {href:specialUrl,isConnected:true,click:()=>{replayed++}}}}
 const keyboardContext=vm.createContext({document:{addEventListener:(name,listener)=>{listeners[name]=listener}},window:{addEventListener:()=>{}},Element:FakeElement,location:{href:"https://site.test/"},URL,chrome:{runtime:{sendMessage:message=>{sent.push(message);return Promise.resolve({ok:true,mode:"prevent",force_enabled:true,force_right_click:true,force_keys:["Ins"]})}}},setTimeout});
 vm.runInContext(fs.readFileSync(path.join(extension,"keyboard-override.js"),"utf8"),keyboardContext);
 listeners.keydown({key:"Alt",keyCode:18});
 await new Promise(resolve=>setTimeout(resolve,0));
 let clickPrevented=false;
 listeners.click({isTrusted:true,target:new FakeElement(),button:0,preventDefault:()=>{clickPrevented=true}});
 await new Promise(resolve=>setTimeout(resolve,0));
 assert.equal(clickPrevented,true,"special-key anchor click is held before its native download can race the service worker");
 assert.equal(replayed,1,"the browser click is replayed after the special-key intent is registered");
 listeners.keyup({key:"Alt",keyCode:18});
 assert.equal(JSON.stringify(sent.slice(0,2)),JSON.stringify([{type:"specialKeyPressed",key:"Alt"},{type:"specialKeyClick",url:specialUrl,keys:["Alt"],button:0}]),"content script refreshes settings and reports the held alternative key");
 listeners.keydown({key:"Insert",keyCode:45});
 await new Promise(resolve=>setTimeout(resolve,0));
 let rightPrevented=false;
 listeners.contextmenu({isTrusted:true,target:new FakeElement(),preventDefault:()=>{rightPrevented=true}});
 assert.equal(rightPrevented,true,"selected Insert force shortcut intercepts right-click when configured");
 assert.equal(JSON.stringify(sent.slice(2)),JSON.stringify([{type:"specialKeyPressed",key:"Ins"},{type:"specialKeyClick",url:specialUrl,keys:["Ins"],button:2}]));
 // Keep the real browser's default action behind the asynchronous intent
 // response, reproducing the ordering that previously let downloads win.
 const raceListeners={};let releaseIntent;let raceReplayCount=0,racePrevented=false;
 class RaceElement{closest(){return {href:specialUrl,isConnected:true,click:()=>{raceReplayCount++}}}}
 const raceContext=vm.createContext({document:{addEventListener:(name,listener)=>{raceListeners[name]=listener}},window:{addEventListener:()=>{}},Element:RaceElement,location:{href:"https://site.test/"},URL,chrome:{runtime:{sendMessage:message=>message.type==="specialKeyClick"?new Promise(resolve=>{releaseIntent=resolve}):Promise.resolve({enabled:true,keys:["Del"],force_enabled:true,force_keys:["Ins"]})}},setTimeout});
 vm.runInContext(fs.readFileSync(path.join(extension,"keyboard-override.js"),"utf8"),raceContext);
 raceListeners.keydown({key:"Delete",keyCode:46});
 await new Promise(resolve=>setTimeout(resolve,0));
 raceListeners.click({isTrusted:true,target:new RaceElement(),button:0,preventDefault:()=>{racePrevented=true}});
 assert.equal(racePrevented,true,"the original navigation is stopped synchronously while the background records intent");
 assert.equal(raceReplayCount,0,"the browser download cannot start before the background has its intent");
 releaseIntent({ok:true,mode:"prevent"});
 await new Promise(resolve=>setTimeout(resolve,0));
 assert.equal(raceReplayCount,1,"Delete releases the original browser action only after the prevent intent is ready");
 // Exercise the content script and background together, with the native host
 // rejecting automatic requests and PDF absent from its configured types.
 for(const rightClick of [false,true]){
  f=fixture({forceEnabled:true,forceKeys:["Alt","Shift","Ctrl","Ins"],forceRightClick:rightClick,rules:{auto_capture:false,file_extensions:[]}});
  const actualListeners={};let browserOpened=0,prevented=false;
  class ActualElement{closest(){return {href:specialUrl,isConnected:true,click:()=>{browserOpened++}}}}
  const actualContext=vm.createContext({document:{addEventListener:(name,listener)=>{actualListeners[name]=listener}},window:{addEventListener:()=>{}},Element:ActualElement,location:{href:"https://site.test/"},URL,chrome:{runtime:{sendMessage:message=>new Promise(resolve=>f.runtimeMessageListener(message,{id:"race-test",tab:{id:9}},resolve))}},setTimeout});
  vm.runInContext(fs.readFileSync(path.join(extension,"keyboard-override.js"),"utf8"),actualContext);
  actualListeners.keydown({key:"Insert",keyCode:45});
  await new Promise(resolve=>setTimeout(resolve,0));
  actualListeners[rightClick?"contextmenu":"click"]({isTrusted:true,target:new ActualElement(),button:rightClick?2:0,preventDefault:()=>{prevented=true}});
  await new Promise(resolve=>setTimeout(resolve,0));
  assert.equal(prevented,true);
  assert.equal(browserOpened,0,"successful forced handoff does not replay the browser click");
  const downloads=f.nativeMessages.filter(message=>message.type==="download");
  assert.equal(downloads.length,1,"one forced confirmation reaches the native host");
  assert.equal(downloads[0].url,specialUrl);
  assert.equal(downloads[0].automatic,undefined,"host must not apply automatic capture policy");
 }
 f=fixture();
 let suggestions=0;
 await new Promise(resolve=>{
  f.determiningListener(item,()=>{
   suggestions++;
   f.calls.push(["determineFilename",f.current.state,f.current.paused]);
   if(f.current.state!=="in_progress")f.unchecked.push("determineFilename:"+stateRace);
   setTimeout(resolve,0);
  });
 });
 assert.equal(suggestions,1);
 assert.deepEqual(f.unchecked,[],"internal determineFilename must run before browser cancellation");
 assert.deepEqual(f.calls.filter(x=>["pause","sendNativeMessage","determineFilename","cancel","resume"].includes(x[0])).map(x=>x[0]),
  ["sendNativeMessage","sendNativeMessage","pause","sendNativeMessage","determineFilename","cancel"]);
 assert.equal(f.current.state,"interrupted");
 assert.equal(f.session.lastResult.ok,true);

 f=fixture({pauseError:stateRace});
 assert.equal(await f.context.automaticDownload(item),false);
 assert.equal(f.calls.some(x=>x[0]==="sendNativeMessage"&&x[1]==="download"),false);
 assert.deepEqual(f.unchecked,[],"expected pause race must consume runtime.lastError");

 f=fixture({cancelError:stateRace});
 assert.equal(await f.context.automaticDownload(item),true);
 assert.equal(f.session.lastResult.ok,true);assert.equal(f.session.lastResult.status,"Download enviado ao FlowDM");
 assert.deepEqual(f.unchecked,[],"expected cancel race must not leave runtime.lastError unchecked");

 f=fixture({reply:{ok:false,error:"host indisponível"},resumeError:stateRace});
 assert.equal(await f.context.automaticDownload(item),false);
 assert.equal(f.session.lastResult.error,"host indisponível");
 assert.deepEqual(f.unchecked,[],"expected resume race must consume runtime.lastError");

 f=fixture({pauseError:"Permission denied"});
 assert.equal(await f.context.automaticDownload(item),false);
 assert.match(f.session.lastResult.error,/Permission denied/,"real pause error must remain visible");
 assert(f.calls.some(x=>x[0]==="badge"&&x[1]==="!"));
 assert.deepEqual(f.unchecked,[],"real pause error must still consume runtime.lastError");

 f=fixture({cancelError:"Permission denied"});
 assert.equal(await f.context.automaticDownload(item),false);
 assert.match(f.session.lastResult.error,/Permission denied/,"real cancel error must remain visible");
 assert.deepEqual(f.unchecked,[],"real cancel error must still consume runtime.lastError");

 f=fixture({reply:{ok:false,error:"host indisponível"},resumeError:"Permission denied"});
 assert.equal(await f.context.automaticDownload(item),false);
 assert.match(f.session.lastResult.error,/Falha ao devolver o download ao navegador: Permission denied/,"real resume error must be surfaced");
 assert.deepEqual(f.unchecked,[],"real resume error must still consume runtime.lastError");

 f=fixture({cancelError:stateRace});
 let suggested=false;
 await new Promise((resolve,reject)=>{
  f.determiningListener(item,()=>{suggested=true;setTimeout(resolve,0)});
  setTimeout(()=>reject(new Error("onDeterminingFilename did not finish after cancel race")),1000);
 });
 assert.equal(suggested,true,"real capture listener must return control to the browser");
 assert.equal(f.session.lastResult.status,"Download enviado ao FlowDM");
 assert.deepEqual(f.unchecked,[],"cancel race through the real capture listener must not leave lastError unchecked");

 // Reported sequence: direct link, native confirmation request, user cancels in
 // FlowDM, then acknowledges the unchecked-preferences warning. Exercise the
 // Promise-form cancel rejection used by some Brave API surfaces.
 f=fixture({promiseErrors:{cancel:stateRace}});
 suggested=false;
 await new Promise((resolve,reject)=>{
  f.determiningListener(item,()=>{suggested=true;setTimeout(resolve,0)});
  setTimeout(()=>reject(new Error("confirmation cancel Promise race did not finish")),1000);
 });
 assert.equal(suggested,true,"FlowDM cancellation warning OK must return to browser listener");
 assert.equal(f.session.lastResult.status,"Download enviado ao FlowDM");
 assert.deepEqual(f.unchecked,[],"Promise-form cancel race must not become unhandled");

 f=fixture({promiseErrors:{cancel:"Permission denied"}});
 assert.equal(await f.context.automaticDownload(item),false);
 assert.match(f.session.lastResult.error,/Permission denied/,"real Promise cancel failures must remain visible");

 f=fixture({reply:{ok:false,error:"Usuário cancelou a confirmação"},resumeError:stateRace});
 suggested=false;
 await new Promise((resolve,reject)=>{
  f.determiningListener(item,()=>{suggested=true;setTimeout(resolve,0)});
  setTimeout(()=>reject(new Error("onDeterminingFilename did not finish after user cancellation")),1000);
 });
 assert.equal(suggested,true,"user cancellation must return control to the browser");
 assert.equal(f.session.lastResult.error,"Usuário cancelou a confirmação");
 assert.deepEqual(f.unchecked,[],"resume race after user cancellation must not leave lastError unchecked");

 f=fixture({rules:{auto_capture:false}});
 assert.equal(await f.context.automaticDownload(item),false,"automatic capture can be disabled without disabling integration");
 assert.equal(f.calls.some(x=>x[0]==="pause"),false);
 assert.equal((await f.context.sendUrl(item.url,item.filename,false)).ok,true,"manual URL sending remains available when automatic capture is off");
 assert(f.calls.some(x=>x[0]==="sendNativeMessage"&&x[1]==="download"));

 const signed="https://site.test/file.pdf?token=PRIVATE_TEST";
 f=fixture({reply:{ok:false,error:"Network error "+signed}});
 f.current.url=signed;f.current.finalUrl=signed;
 assert.equal(await f.context.automaticDownload({...item,url:signed,finalUrl:signed}),false);
 assert.equal(f.nativeMessages.find(x=>x.type==="download").url,signed,"signed URL must reach host intact");
 assert(!JSON.stringify(f.session).includes("PRIVATE_TEST"),"diagnostics must not retain signed URL");
 assert.equal(f.current.paused,false,"failed handoff returns download to browser");

 f=fixture();
 const panelMessage=payload=>new Promise(resolve=>f.runtimeMessageListener(payload,{id:"race-test",url:"https://site.test/watch",tab:{id:1}},resolve));
 assert.equal((await panelMessage({type:"panelSettings"})).prefs.media_compact,true);
 assert.equal((await panelMessage({type:"panelDownload",kind:"media",url:"https://site.test/1080.webm"})).ok,true);
 assert.equal(f.nativeMessages.find(x=>x.type==="download").url,"https://site.test/1080.webm");
 assert.equal((await panelMessage({type:"panelDownload",kind:"media",url:"https://site.test/live.m3u8"})).ok,false);
 assert.equal(f.nativeMessages.filter(x=>x.type==="download").length,1);
 f=fixture({firefox:true});
 assert.equal(f.determiningListener,null);
 assert.equal(typeof f.createdListener,"function");
 await f.createdListener(item);
 assert.equal(f.nativeMessages.some(x=>x.type==="download"),true,"Firefox onCreated must hand off direct downloads");
 assert.ok(f.calls.findIndex(x=>x[0]==="pause")<f.calls.findIndex(x=>x[0]==="sendNativeMessage"&&x[1]==="getCaptureRules"),"Firefox pauses likely files before waiting for native capture rules");
 assert.equal(f.current.state,"interrupted","Firefox cancels only after native acceptance");
 assert.ok(f.calls.findIndex(x=>x[0]==="cancel")>f.calls.findIndex(x=>x[0]==="sendNativeMessage"&&x[1]==="download"));
 f=fixture({firefox:true,pauseError:"Download 41 cannot be paused since it is in state complete"});
 await f.createdListener(item);
 assert.equal(f.nativeMessages.some(x=>x.type==="download"),false,"Completed Firefox downloads must not be sent twice");
 assert.equal(f.calls.some(x=>x[0]==="badge"&&x[1]==="!"),false,"Expected completion race is not an integration failure");
 f=fixture({firefox:true,reply:{ok:false,error:"Host indisponível"}});
 await f.createdListener(item);
 assert.equal(f.current.state,"in_progress","Firefox must resume when the native host refuses the download");
 const originalArchive="https://github.test/releases/7z2606-extra.7z";
 const attachment={requestId:"archive",method:"GET",tabId:9,statusCode:200,url:"https://assets.test/download?token=SYNTHETIC",responseHeaders:[{name:"Content-Disposition",value:'attachment; filename="7z2606-extra.7z"'},{name:"Content-Type",value:"application/x-7z-compressed"},{name:"Content-Length",value:"1700000"}]};
 f=fixture({firefox:true,rules:{file_extensions:["7z"]}});
 f.beforeRequestListener({...attachment,url:originalArchive});
 f.beforeRequestListener(attachment);
 assert.equal((await f.headersListener(attachment)).cancel,true,"Firefox intercepts 7z before download creation, including redirected URL");
 assert.equal(f.nativeMessages.find(x=>x.type==="download").filename,"7z2606-extra.7z");
 assert.equal(f.nativeMessages.find(x=>x.type==="download").url,attachment.url);
 assert.equal(f.calls.some(x=>x[0]==="pause"),false);
 for(const options of [{rules:{auto_capture:false,file_extensions:["7z"]}},{rules:{file_extensions:["zip"]}},{rules:{file_extensions:["7z"],minimum_size_mb:2}},{rules:{file_extensions:["7z"],excluded_hosts:["assets.test"]}},{rules:{file_extensions:["7z"]},reply:{ok:false,error:"Host indisponível"}}]){
  f=fixture({firefox:true,...options});
  assert.notEqual((await f.headersListener(attachment)).cancel,true,"disabled, unmatched or refused attachment stays in Firefox");
 }
 f=fixture({firefox:true,rules:{file_extensions:["7z"],excluded_hosts:["github.test"]}});
 f.beforeRequestListener({...attachment,url:originalArchive});
 assert.notEqual((await f.headersListener(attachment)).cancel,true,"original URL exclusion is retained across redirection");
 assert.equal(f.nativeMessages.some(x=>x.type==="download"),false);
 f=fixture({firefox:true,rules:{file_extensions:["7z"]}});
 f.beforeRequestListener({...attachment,url:originalArchive});
 await reportSpecial(f,["Del"],originalArchive);
 assert.notEqual((await f.headersListener(attachment)).cancel,true,"bypass key survives redirection");
 assert.equal(f.nativeMessages.some(x=>x.type==="download"),false);
 assert.notEqual((await f.headersListener({...attachment,responseHeaders:[{name:"Content-Type",value:"text/html"}]})).cancel,true,"ordinary pages stay untouched");
 f=fixture();assert.equal(f.headersListener,null,"Chromium does not register blocking interception");
 console.log("DOWNLOAD_STATE_RACES=PASS: download races, capture preferences, signed URLs and panel handoff");
})().catch(error=>{console.error(error);process.exitCode=1});

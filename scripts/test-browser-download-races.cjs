"use strict";
const fs=require("node:fs"),path=require("node:path"),vm=require("node:vm"),assert=require("node:assert/strict");
const extension=path.resolve(__dirname,"../browser-extension");
const stateRace="Download must be in progress";

function fixture(options={}){
 const prefs={enabled:true,autoCapture:true,observeDownloads:true,observeMedia:true,excludedHosts:""};
 const session={},calls=[],unchecked=[],nativeMessages=[];
 let runtimeError=null,errorRead=false,determiningListener=null,requestListener=null;
 const current={id:41,url:"https://site.test/file.pdf",finalUrl:"https://site.test/file.pdf",filename:"file.pdf",mime:"application/pdf",state:"in_progress",paused:false};
 const errors={pause:options.pauseError,cancel:options.cancelError,resume:options.resumeError};
 if(options.pauseError===stateRace)current.state="complete";
 const chrome={
  runtime:{
   id:"race-test",
   get lastError(){if(runtimeError)errorRead=true;return runtimeError},
   onInstalled:{addListener:()=>{}},onStartup:{addListener:()=>{}},onMessage:{addListener:()=>{}},
   sendNativeMessage(_host,message,callback){calls.push(["sendNativeMessage",message.type]);nativeMessages.push(message);
    if(message.type==="getCaptureRules")return callback({ok:true,rules:{auto_capture:options.rules?.auto_capture!==false,capture_files:true,capture_media:true,minimum_size_mb:0,excluded_hosts:[],excluded_url_patterns:[],excluded_extensions:[],file_extensions:["pdf"],media_extensions:["mp4"]}});
    if(message.type==="saveCaptureRules")return callback({ok:true});
    callback(options.reply||{ok:true})
   }
  },
  webRequest:{onBeforeSendHeaders:{addListener:listener=>{requestListener=listener}}},
  storage:{
   local:{get:async defaults=>({...defaults,...prefs,captureRulesMigrated:true}),set:async values=>Object.assign(prefs,values),remove:async keys=>keys.forEach(key=>prefs[key]=undefined)},
   session:{get:async defaults=>({...defaults,...session}),set:async values=>Object.assign(session,values)},
   onChanged:{addListener:()=>{}}
  },
  action:{onClicked:{addListener:()=>{}},setBadgeText:async value=>calls.push(["badge",value.text]),setBadgeBackgroundColor:async()=>{},setTitle:async value=>calls.push(["title",value.title])},
  contextMenus:{removeAll:callback=>callback(),create:()=>{},onClicked:{addListener:()=>{}}},
  downloads:{
   onCreated:{addListener:()=>{}},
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
   if(method==="pause")current.paused=true;
   if(method==="cancel")current.state="interrupted";
   if(method==="resume")current.paused=false;
  }
  callback();
  if(runtimeError&&!errorRead)unchecked.push(method+":"+runtimeError.message);
  runtimeError=null;
 }
 const context=vm.createContext({chrome,URL,Promise,Set,Number,Error,TextEncoder,console,setTimeout,clearTimeout});
 context.importScripts=name=>vm.runInContext(fs.readFileSync(path.join(extension,name),"utf8"),context);
 vm.runInContext(fs.readFileSync(path.join(extension,"background.js"),"utf8"),context);
 return {context,calls,unchecked,session,current,nativeMessages,get determiningListener(){return determiningListener},get requestListener(){return requestListener}};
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
  ["sendNativeMessage","pause","sendNativeMessage","determineFilename","cancel"]);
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

 console.log("DOWNLOAD_STATE_RACES=PASS: onDeterminingFilename cancel/resume races are silent; real pause/cancel/resume failures remain visible; automatic capture toggle leaves manual send available; unchecked lastError=0");
})().catch(error=>{console.error(error);process.exitCode=1});

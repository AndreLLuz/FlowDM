"use strict";
const fs=require("node:fs"),path=require("node:path"),vm=require("node:vm");
const extension=path.resolve(__dirname,"../../browser-extension");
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

module.exports={fixture,stateRace,extension};

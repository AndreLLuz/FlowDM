"use strict";
if(typeof importScripts==="function"){
 importScripts("capture.js");
 importScripts("context-menu.js");
 importScripts("panel-policy.js");
}
const HOST="br.com.fluxodm.bridge",MENU=FLOWDM_LINK_MENU_ID;
const defaults=FluxCapture.defaults;
const LIMIT=35;
let uiPreferenceCache=null,uiPreferenceRefresh=null;
async function refreshBrowserUiPreferences(){
 if(uiPreferenceRefresh)return uiPreferenceRefresh;
 uiPreferenceRefresh=(async()=>{
  const response=await sendToHost({version:1,type:"getUiPreferences"});
  if(!response?.ok||typeof response.context_download_link!=="boolean")return;
  const enabled=response.context_download_link;
  if(uiPreferenceCache===enabled)return;
  const updated=await syncFlowDMContextMenu(chrome,enabled);
  if(updated)uiPreferenceCache=enabled;
 })().catch(()=>{}).finally(()=>{uiPreferenceRefresh=null});
 return uiPreferenceRefresh;
}
const SPECIAL_CLICK_TTL=10000,SPECIAL_INTENT_LIMIT=128;
const specialClickIntents=new Map();
let specialKeySettingsCache=null,specialKeySettingsPromise=null,specialKeySettingsLoadedAt=0;
function loadSpecialKeySettings(force=false){
 if(specialKeySettingsPromise)return specialKeySettingsPromise;
 if(!force&&specialKeySettingsCache&&Date.now()-specialKeySettingsLoadedAt<15000)return Promise.resolve(specialKeySettingsCache);
 specialKeySettingsPromise=sendToHost({version:1,type:"getSpecialKeys"}).then(settings=>{
  if(settings?.ok===true&&typeof settings.enabled==="boolean"&&Array.isArray(settings.keys)){
   const allowed=["Alt","Shift","Ctrl","Del"],allowedForce=["Alt","Shift","Ctrl","Ins"];
   const keys=settings.keys.filter(key=>allowed.includes(key));
   const forceKeys=Array.isArray(settings.force_keys)?settings.force_keys.filter(key=>allowedForce.includes(key)):[];
   specialKeySettingsCache={enabled:settings.enabled,keys,force_enabled:settings.force_enabled===true,force_keys:forceKeys,
    force_right_click:settings.force_right_click===true,force_downloads_only:settings.force_downloads_only!==false};
   specialKeySettingsLoadedAt=Date.now();
   return specialKeySettingsCache;
  }
  specialKeySettingsCache={enabled:false,keys:[]};specialKeySettingsLoadedAt=Date.now();return specialKeySettingsCache;
 }).catch(()=>({enabled:false,keys:[]})).finally(()=>{specialKeySettingsPromise=null});
 return specialKeySettingsPromise;
}
async function state(){return (globalThis.browser || chrome).storage.local.get(defaults)}
const HOST_REPLY_TIMEOUT=15000;
function diagnostic(value){return String(value||"").replace(/https?:\/\/[^\s<>"\x27]+/gi,"[URL omitida]")}
function sendToHost(message){return new Promise((resolve,reject)=>{
 let finished=false;
 const timer=setTimeout(()=>{if(finished)return;finished=true;reject(new Error("Tempo esgotado aguardando o aplicativo; o download continua no navegador"))},HOST_REPLY_TIMEOUT);
 chrome.runtime.sendNativeMessage(HOST,message,response=>{
  const error=chrome.runtime.lastError;
  if(finished)return;finished=true;clearTimeout(timer);
  if(error)reject(new Error(diagnostic(error.message)));else resolve(response?.error?{...response,error:diagnostic(response.error)}:response||{ok:false,error:"Host sem resposta"});
 });
})}
async function loadCaptureRules(){
 const response=await sendToHost({version:1,type:"getCaptureRules"});
 if(!response?.ok||!response.rules)throw new Error(response?.error||"Regras indisponíveis");
 let rules=response.rules;
 const old=await (globalThis.browser || chrome).storage.local.get({captureRulesMigrated:false,excludedHosts:"",autoCapture:true,observeDownloads:true,observeMedia:true});
 if(!old.captureRulesMigrated){
  const expected={...rules};
  Object.assign(rules,FluxCapture.mergeLegacyRules(rules,old));
  const saved=await sendToHost({version:1,type:"saveCaptureRules",expected,rules});
  if(!saved?.ok)throw new Error(saved?.error||"Migração das regras não foi salva");
  rules=saved.rules||rules;
  await (globalThis.browser || chrome).storage.local.set({captureRulesMigrated:true});
  await (globalThis.browser || chrome).storage.local.remove(["excludedHosts","autoCapture","observeDownloads","observeMedia"]);
 }
 return rules;
}
async function saveCaptureRules(rules,expected){
 const response=await sendToHost({version:1,type:"saveCaptureRules",expected,rules});
 if(!response?.ok)throw new Error(response?.error||"Não foi possível salvar as regras");
 await (globalThis.browser || chrome).storage.local.set({captureRulesMigrated:true});
 await (globalThis.browser || chrome).storage.local.remove(["excludedHosts","autoCapture","observeDownloads","observeMedia"]);
 return response.rules||rules;
}
const googleRequestHeaderHosts=new Set(["drive.usercontent.google.com","takeout-download-drive.usercontent.google.com"]);
const GOOGLE_HEADERS_KEY="googleDownloadRequestHeaders";
const GOOGLE_HEADERS_TTL=120000;
const GOOGLE_HEADERS_LIMIT=24;
const googleRequestHeaderMemory=new Map();
const googleRequestHeaderTasks=new Map();
registerExtensionEvent(chrome.webRequest?.onBeforeSendHeaders,details=>{
 if(details.method!=="GET")return;
 let host;try{const parsed=new URL(details.url);if(parsed.protocol!=="https:")return;host=parsed.hostname.toLowerCase()}catch(_){return}
 if(!googleRequestHeaderHosts.has(host))return;
 const headers={};
 for(const header of details.requestHeaders||[]){
  const name=String(header.name||"").toLowerCase();
  if(["cookie","user-agent","accept","referer"].includes(name)&&typeof header.value==="string"&&!/[\r\n\0]/.test(header.value))headers[name]=header.value;
 }
 if(!Object.keys(headers).length)return;
 const task=state().then(cfg=>{
  if(!cfg.enabled)return;
  const entry={seen:Date.now(),headers};
  googleRequestHeaderMemory.set(details.url,entry);
  while(googleRequestHeaderMemory.size>GOOGLE_HEADERS_LIMIT)googleRequestHeaderMemory.delete(googleRequestHeaderMemory.keys().next().value);
  return (globalThis.browser || chrome).storage.session.get({[GOOGLE_HEADERS_KEY]:{}}).then(result=>{
   const now=Date.now(),entries=Object.fromEntries(Object.entries(result[GOOGLE_HEADERS_KEY]||{}).filter(([,item])=>item&&Number.isFinite(item.seen)&&now-item.seen<GOOGLE_HEADERS_TTL));
   entries[details.url]=entry;
   const ordered=Object.entries(entries).sort((a,b)=>b[1].seen-a[1].seen).slice(0,GOOGLE_HEADERS_LIMIT);
   return (globalThis.browser || chrome).storage.session.set({[GOOGLE_HEADERS_KEY]:Object.fromEntries(ordered)});
  });
 }).catch(()=>{});
 googleRequestHeaderTasks.set(details.url,task);
 task.finally(()=>{if(googleRequestHeaderTasks.get(details.url)===task)googleRequestHeaderTasks.delete(details.url)});
},{urls:["https://drive.usercontent.google.com/*","https://takeout-download-drive.usercontent.google.com/*"]},typeof importScripts==="function"?["requestHeaders","extraHeaders"]:["requestHeaders"]);
async function takeGoogleRequestHeaders(url){
 let parsed;try{parsed=new URL(url)}catch(_){return undefined}
 if(parsed.protocol!=="https:"||!googleRequestHeaderHosts.has(parsed.hostname.toLowerCase()))return undefined;
 try{
  await googleRequestHeaderTasks.get(url);
  const memory=googleRequestHeaderMemory.get(url);
  if(memory&&Number.isFinite(memory.seen)&&Date.now()-memory.seen<GOOGLE_HEADERS_TTL){
   googleRequestHeaderMemory.delete(url);
   (globalThis.browser || chrome).storage.session.get({[GOOGLE_HEADERS_KEY]:{}}).then(result=>{const entries=result[GOOGLE_HEADERS_KEY]||{};if(entries[url]){delete entries[url];return (globalThis.browser || chrome).storage.session.set({[GOOGLE_HEADERS_KEY]:entries})}}).catch(()=>{});
   return memory.headers;
  }
  const result=await (globalThis.browser || chrome).storage.session.get({[GOOGLE_HEADERS_KEY]:{}}),entries=result[GOOGLE_HEADERS_KEY]||{},entry=entries[url];
  if(!entry||!Number.isFinite(entry.seen)||Date.now()-entry.seen>=GOOGLE_HEADERS_TTL)return undefined;
  delete entries[url];await (globalThis.browser || chrome).storage.session.set({[GOOGLE_HEADERS_KEY]:entries});
  return entry.headers&&typeof entry.headers==="object"?entry.headers:undefined;
 }catch(_){return undefined}
}
async function sendUrl(url,filename,automatic=false,forced=false){
 const cfg=await state();
 if(!cfg.enabled)return {ok:false,error:"Integração desativada"};
 if(!FluxCapture.safeUrl(url))return {ok:false,error:"URL inválida"};
 const name=FluxCapture.usableDownloadName(filename),request_headers=await takeGoogleRequestHeaders(url);
 const target=new URL(url);
 if((automatic||forced)&&target.protocol==="https:"&&googleRequestHeaderHosts.has(target.hostname)){
  // Do not cancel the browser's working download if its request was not observed.
  if(!request_headers)return {ok:false,error:"Google Drive: requisição original indisponível; o download continua no navegador"};
 }
 return sendToHost({version:1,type:"download",url,...(name?{filename:name}:{}),...(automatic&&!forced?{automatic:true}:{}),...(request_headers?{request_headers}:{})});
}
let recordQueue=Promise.resolve();
async function recordCandidate(candidate){
 const cfg=await state();let rules;
 try{rules=await loadCaptureRules()}catch(_){return false}
 if(!cfg.enabled||!FluxCapture.safeCandidateUrl(candidate.url)||FluxCapture.excludedByRules(candidate.url,rules))return false;
 if(candidate.source==="download"&&(!rules.auto_capture||(candidate.kind==="media"&&!rules.capture_media)||(candidate.kind==="file"&&!rules.capture_files)))return false;
 if(!FluxCapture.minimumSizeAllows(candidate.totalBytes,rules.minimum_size_mb))return false;
 const entries=(await (globalThis.browser || chrome).storage.local.get({captureHistory:[]})).captureHistory;
 const kept=(Array.isArray(entries)?entries:[]).filter(x=>x&&FluxCapture.safeCandidateUrl(x.url)&&x.url!==candidate.url);
 kept.unshift({url:candidate.url,kind:candidate.kind,source:candidate.source,seen:Date.now()});
 await (globalThis.browser || chrome).storage.local.set({captureHistory:kept.slice(0,LIMIT)});
 return true;
}
function record(candidate){
 const task=recordQueue.then(()=>recordCandidate(candidate));
 recordQueue=task.catch(()=>{});
 return task;
}
registerExtensionEvent(chrome.runtime?.onInstalled,()=>{
 // Idempotente após atualizar 0.0.7 -> 0.0.8 ou recarregar o MV3.
 chrome.contextMenus.removeAll(()=>{uiPreferenceCache=null;chrome.contextMenus.create({id:"fluxodm-options",title:"Opções e diagnóstico",contexts:["action"]});refreshBrowserUiPreferences();});
 refreshAction();
});
registerExtensionEvent(chrome.runtime?.onStartup,()=>refreshBrowserUiPreferences());
registerExtensionEvent(chrome.contextMenus?.onClicked,async (info,tab)=>{
 if(info.menuItemId==="fluxodm-options"){if(tab?.id)await (globalThis.browser || chrome).storage.session.set({sourceTabId:tab.id});await (globalThis.browser || chrome).runtime.openOptionsPage();return;}
 if(info.menuItemId!==MENU||!info.linkUrl)return;
 try{await (globalThis.browser || chrome).storage.session.set({lastResult:await sendUrl(info.linkUrl)})}
 catch(e){await (globalThis.browser || chrome).storage.session.set({lastResult:{ok:false,error:diagnostic(e.message)}})}
});

const inFlight=new Set(),determiningIds=new Set(),automaticIds=new Set(),retryableIds=new Set(),attemptedIds=new Set();
function expectedDownloadStateRace(error){
 const message=String(typeof error==="string"?error:error?.message||"").trim();
 return /^Download must be in progress\.?$/i.test(message)||
        /^Download \d+ cannot be paused since it is in state (complete|interrupted)\.?$/i.test(message)||
        /^Download \d+ is already complete\.?$/i.test(message);
}
function confirmedPausedDownload(item){
 return !!item?.paused&&(item.state==="in_progress"||
  (typeof importScripts!=="function"&&item.state==="interrupted"&&item.canResume===true));
}
function downloadAction(method,id){return new Promise((resolve,reject)=>{
 let settled=false;
 const succeed=value=>{if(settled)return;settled=true;resolve(value)};
 const fail=error=>{
  if(settled)return;settled=true;
  if(expectedDownloadStateRace(error)){resolve(false);return}
  reject(error instanceof Error?error:new Error(error?.message||("chrome.downloads."+method+" failed")));
 };
 const callback=()=>{
  const error=chrome.runtime.lastError;
  if(settled)return;
  if(!error){succeed(true);return}
  fail(error);
 };
 try{
  const result=chrome.downloads[method](id,callback);
  // Chromium uses either callbacks or Promises. Observe any returned thenable
  // defensively, while still reading lastError whenever the callback runs.
  if(result&&typeof result.then==="function")result.then(()=>succeed(true),fail);
 }catch(error){fail(error)}
})}
function pauseDownload(id){return downloadAction("pause",id)}
async function reportResumeFailure(error){
 const message="Falha ao devolver o download ao navegador: "+diagnostic(error?.message||error);
 try{await (globalThis.browser || chrome).storage.session.set({lastResult:{ok:false,error:message}})}catch(_){}
 try{
  await (globalThis.browser || chrome).action.setBadgeText({text:"!"});
  await (globalThis.browser || chrome).action.setTitle({title:"FlowDM: não foi possível devolver o download ao navegador. Confira o diagnóstico da extensão."});
 }catch(_){}
}
function pruneIds(set){if(set.size>200)for(const id of set){if(set.size<=100)break;set.delete(id)}}
function automaticKind(item,rules){
 if(!item||!FluxCapture.safeUrl(item.url))return null;
 const clean=new URL(item.url);clean.search="";clean.hash="";
 return FluxCapture.downloadKind({...item,url:clean.href},rules);
}
function forceAllowed(item,downloadsOnly){
 if(!item||!FluxCapture.safeUrl(item.url)||item.byExtensionId||item.byExtensionName)return false;
 const mime=String(item.mime||"").split(";")[0].trim().toLowerCase();
 const extensions=[new URL(item.url).pathname,item.filename||""].map(name=>name.toLowerCase());
 if(extensions.some(name=>/\.(m3u8?|mpd|ism|isml)$/.test(name))||/mpegurl|dash\+xml|smoothstreaming/.test(mime))return false;
 if(!downloadsOnly)return true;
 return !/^(text\/(html|css|javascript)|application\/(javascript|x-javascript|xhtml\+xml)|image\/)/.test(mime)&&
  !extensions.some(name=>/\.(html?|css|js|mjs|png|jpe?g|gif|webp|svg|ico|jxl|tiff?|bmp|avif)$/.test(name));
}
function fastFirefoxCandidate(item,cfg){
 if(!cfg.enabled||cfg.autoCapture===false||cfg.observeDownloads===false)return false;
 const kind=FluxCapture.downloadKind(item,{});
 if(!kind||(kind==="media"&&cfg.observeMedia===false))return false;
 return FluxCapture.minimumSizeAllows(item.totalBytes,cfg.minimumSizeMb||0);
}
async function automaticDownload(item,allowEarlyRetry=false,finishFilename,fastFirefox=false){
 const cfg=await state();let rules;
 if(!cfg.enabled)return false;
 if(!Number.isInteger(item?.id)||inFlight.has(item.id)||automaticIds.has(item.id)||attemptedIds.has(item.id))return false;
 inFlight.add(item.id);
 let paused=false,handedOff=false,hostAttempted=false;
 try{
  // Firefox only exposes onCreated, after its native download UI has started.
  // Pause likely file downloads before the native host round trip so small or
  // fast files do not finish while capture rules are being fetched.
  if(fastFirefox&&fastFirefoxCandidate(item,cfg)){
   paused=await pauseDownload(item.id);
   if(!paused)return false;
  }
  try{rules=await loadCaptureRules()}catch(_){return false}
  const special=takeSpecialMode(item);
  if(special?.mode==="prevent")return false;
  const force=special?.mode==="force";
  const matchedKind=automaticKind(item,rules);
  if(force?!forceAllowed(item,special.forceDownloadsOnly):!matchedKind)return false;
  const kind=matchedKind||"file";
  if(!force&&!rules.auto_capture)return false;
  if(!force&&FluxCapture.excludedByRules(item.url,rules))return false;
  if(!force&&((kind==="media"&&!rules.capture_media)||(kind==="file"&&!rules.capture_files)))return false;
  if(!force&&!FluxCapture.minimumSizeAllows(item.totalBytes,rules.minimum_size_mb))return false;
  if(!paused)paused=await pauseDownload(item.id);
  if(!paused)return false;
  const current=await (globalThis.browser || chrome).downloads.search({id:item.id});
  if(current.length!==1||!confirmedPausedDownload(current[0])){
   // Some Chromium/Brave versions cannot confirm the pause until suggest().
   // Retry once only if no native message has yet been sent.
   if(allowEarlyRetry&&(current.length!==1||current[0].state==="in_progress")){retryableIds.add(item.id);pruneIds(retryableIds);}
   return false;
  }
  const latest=current[0];
  const finalUrl=latest.finalUrl||item.finalUrl||item.url;
  if(!FluxCapture.safeUrl(finalUrl)||(!force&&FluxCapture.excludedByRules(finalUrl,rules)))return false;
  if(new URL(item.url).protocol==="https:"&&new URL(finalUrl).protocol==="http:")return false;
  const filename=FluxCapture.usableDownloadName(latest.filename)||FluxCapture.usableDownloadName(item.filename);
  hostAttempted=true; attemptedIds.add(item.id); pruneIds(attemptedIds); const response=await sendUrl(finalUrl,filename,true,force);
  if(response.excluded)return false;
  if(!response.ok)throw Error(response.error||"FlowDM não aceitou o download");
  // Chromium's suggest() sends determineFilename internally without a callback.
  // Complete the filename decision while the browser download is still paused
  // and in progress, before cancel changes it to an interrupted state.
  if(finishFilename)finishFilename();
  await downloadAction("cancel",item.id);handedOff=true;
  automaticIds.add(item.id);pruneIds(automaticIds);
  await (globalThis.browser || chrome).storage.session.set({lastResult:{ok:true,status:"Download enviado ao FlowDM"}});
  await refreshAction();
  return true;
 }catch(e){
  if(allowEarlyRetry&&!hostAttempted){retryableIds.add(item.id);pruneIds(retryableIds);}
  await (globalThis.browser || chrome).storage.session.set({lastResult:{ok:false,error:diagnostic(e.message)}});
  await (globalThis.browser || chrome).action.setBadgeText({text:"!"});
  await (globalThis.browser || chrome).action.setTitle({title:"FlowDM: conexão indisponível. O download continua no navegador. Botão direito para diagnóstico."});
  return false;
 }finally{
  if(paused&&!handedOff){try{await downloadAction("resume",item.id)}catch(error){await reportResumeFailure(error)}}
  inFlight.delete(item.id);
 }
}
function pruneSpecialIntents(){
 const now=Date.now();
 for(const [url,intent] of specialClickIntents)if(!intent||now-intent.seen>SPECIAL_CLICK_TTL)specialClickIntents.delete(url);
 while(specialClickIntents.size>SPECIAL_INTENT_LIMIT)specialClickIntents.delete(specialClickIntents.keys().next().value);
}
function takeSpecialMode(item){
 pruneSpecialIntents();
 for(const url of [item?.url,item?.finalUrl]){
  if(typeof url!=="string")continue;
  const intent=specialClickIntents.get(url);
  if(!intent||Date.now()-intent.seen>SPECIAL_CLICK_TTL)continue;
  specialClickIntents.delete(url);
  return intent;
 }
 return "";
}
// Firefox permits an asynchronous blocking response at the HTTP headers stage.
// Only explicit attachments from a tab navigation qualify; normal pages,
// embedded resources, and downloads without attachment headers use the old path.
const firefoxNavigations=new Map();
function attachmentDetails(details){
 if(details.method!=="GET"||details.tabId<0||details.statusCode!==200||!FluxCapture.safeUrl(details.url))return null;
 const header=name=>(details.responseHeaders||[]).find(h=>h.name.toLowerCase()===name)?.value||"";
 const disposition=header("content-disposition");
 if(!/^\s*attachment\s*(?:;|$)/i.test(disposition))return null;
 let filename="";
 const encoded=/;\s*filename\*\s*=\s*UTF-8'[^']*'([^;]+)/i.exec(disposition);
 if(encoded){try{filename=decodeURIComponent(encoded[1].trim())}catch(_){}}
 if(!filename){const plain=/;\s*filename\s*=\s*(?:"([^"]*)"|([^;]+))/i.exec(disposition);filename=plain?.[1]||plain?.[2]?.trim()||"";}
 return {url:details.url,filename:FluxCapture.usableDownloadName(filename),mime:header("content-type"),totalBytes:header("content-length")};
}
function preventFallbackCapture(url){
 specialClickIntents.set(url,{mode:"prevent",seen:Date.now()});pruneSpecialIntents();
}
async function captureFirefoxAttachment(details){
 const item=attachmentDetails(details);
 if(!item)return {};
 const navigation=firefoxNavigations.get(details.requestId);
 if(navigation&&navigation.method!=="GET")return {};
 const original=navigation?.url||item.url;
 try{
  const cfg=await state();if(!cfg.enabled)return {};
  const rules=await loadCaptureRules();
  const special=takeSpecialMode({url:original,finalUrl:item.url});
  if(special?.mode==="prevent"){preventFallbackCapture(item.url);return {};}
  const force=special?.mode==="force";
  const kind=automaticKind(item,rules);
  if(!kind&&!force)return {};
  if(force&&!forceAllowed(item,special.forceDownloadsOnly))return {};
  if(!force&&(!rules.auto_capture||FluxCapture.excludedByRules(original,rules)||FluxCapture.excludedByRules(item.url,rules)||
     (kind==="media"?!rules.capture_media:!rules.capture_files)||
     (Number(rules.minimum_size_mb)>0&&(!/^\d+$/.test(item.totalBytes)||!FluxCapture.minimumSizeAllows(item.totalBytes,rules.minimum_size_mb))))){
   preventFallbackCapture(item.url);return {};
  }
  if(new URL(original).protocol==="https:"&&new URL(item.url).protocol==="http:"){preventFallbackCapture(item.url);return {};}
  const response=await sendUrl(item.url,item.filename,true,force);
  if(!response.ok){
   preventFallbackCapture(item.url);
   if(!response.excluded)await (globalThis.browser || chrome).storage.session.set({lastResult:{ok:false,error:diagnostic(response.error||"FlowDM não aceitou o download")}}).catch(()=>{});
   return {};
  }
  await (globalThis.browser || chrome).storage.session.set({lastResult:{ok:true,status:"Download enviado ao FlowDM"}}).catch(()=>{});
  return {cancel:true};
 }catch(_){preventFallbackCapture(item.url);return {};}
}
if(typeof importScripts!=="function"&&chrome.webRequest?.onHeadersReceived){
 const filter={urls:["http://*/*","https://*/*"],types:["main_frame","sub_frame"]};
 registerExtensionEvent(chrome.webRequest.onBeforeRequest,details=>{
  if(details.tabId<0||firefoxNavigations.has(details.requestId))return;
  firefoxNavigations.set(details.requestId,{url:details.url,method:details.method});
  if(firefoxNavigations.size>512)firefoxNavigations.delete(firefoxNavigations.keys().next().value);
 },filter);
 const removeRequest=details=>firefoxNavigations.delete(details.requestId);
 registerExtensionEvent(chrome.webRequest.onCompleted,removeRequest,filter);
 registerExtensionEvent(chrome.webRequest.onErrorOccurred,removeRequest,filter);
 registerExtensionEvent(chrome.webRequest.onHeadersReceived,captureFirefoxAttachment,filter,["blocking","responseHeaders"]);
}
async function observeItem(item){
 let rules;try{rules=await loadCaptureRules()}catch(_){return}
 const kind=FluxCapture.downloadKind(item,rules);if(kind)await record({url:item.url,kind,source:"download",totalBytes:item.totalBytes});
}
if(chrome.downloads?.onDeterminingFilename?.addListener){
 // A captura automatica roda na definicao do nome, sem concorrer com o dialogo
 // nativo "Salvar como". O contrato exige suggest() em todos os caminhos.
 registerExtensionEvent(chrome.downloads?.onDeterminingFilename,(item,suggest)=>{
  let finished=false;
  const finish=()=>{if(finished)return;finished=true;try{suggest()}catch(_){}};
  if(!item||!Number.isInteger(item.id)){finish();return true}
  if(determiningIds.has(item.id)){finish();return true}
  determiningIds.add(item.id);pruneIds(determiningIds);
  (async()=>{
   try{
    let handedOff=false;
    try{handedOff=await automaticDownload(item,true,finish)}catch(_){handedOff=false}
    if(!handedOff&&!automaticIds.has(item.id))await observeItem(item);
   }catch(_){}finally{
    finish();
    if(retryableIds.delete(item.id)){
     setTimeout(async()=>{
      try{
       if(automaticIds.has(item.id)||inFlight.has(item.id))return;
       const current=await (globalThis.browser || chrome).downloads.search({id:item.id});
       if(current.length===1&&current[0].state==="in_progress"&&!current[0].paused)await automaticDownload(current[0]);
      }catch(_){}
     },250);
    }
   }
  })();
  return true;
 });
 // If the browser does not deliver onDeterminingFilename (or CDP changes
 // download behavior), try the same guarded handoff after the event delay.
 // Never retry after a native message, even if the response was lost.
 registerExtensionEvent(chrome.downloads?.onCreated,item=>{
  setTimeout(async()=>{
   try{
    if(!item||automaticIds.has(item.id)||determiningIds.has(item.id)||inFlight.has(item.id))return;
    const current=await (globalThis.browser || chrome).downloads.search({id:item.id});
    if(current.length===1&&current[0].state==="in_progress"&&!current[0].paused){
     if(await automaticDownload(current[0]))return;
    }
    await observeItem(item);
   }catch(_){}
  },250);
 });
}else{
 registerExtensionEvent(chrome.downloads?.onCreated,async item=>{
  try{
   if(await automaticDownload(item,false,undefined,typeof importScripts!=="function"))return;
   await observeItem(item);
  }catch(_){}
 });
}
async function refreshAction(){
 loadSpecialKeySettings().catch(()=>{});
 const cfg=await state();
 await (globalThis.browser || chrome).action.setBadgeText({text:cfg.enabled?"":"OFF"});
 await (globalThis.browser || chrome).action.setBadgeBackgroundColor({color:"#707070"});
 await (globalThis.browser || chrome).action.setTitle({title:cfg.enabled?"FlowDM: ativo — clique para desativar":"FlowDM: desativado — clique para ativar"});
}
let toggleQueue=Promise.resolve();
registerExtensionEvent(chrome.action?.onClicked,()=>{
 toggleQueue=toggleQueue.then(async()=>{const cfg=await state();await (globalThis.browser || chrome).storage.local.set({enabled:!cfg.enabled});await refreshAction()}).catch(()=>{});
 return toggleQueue;
});
registerExtensionEvent(chrome.runtime?.onStartup,refreshAction);
registerExtensionEvent(chrome.storage?.onChanged,(changes,area)=>{if(area==="local"&&changes.enabled)refreshAction()});
refreshAction().catch(()=>{});
registerExtensionEvent(chrome.runtime?.onMessage,(message,sender,reply)=>{
 if(sender.id!==chrome.runtime.id||!message||typeof message!=="object"||Array.isArray(message))return false;
 if(message.type==="panelSettings" || message.type==="panelDownload"){
  if(!sender.tab || !FluxCapture.safeUrl(sender.url))return false;
  (async()=>{
   const config=await state();
   const prefs=await sendToHost({version:1,type:"getUiPreferences"});
   const rules=await loadCaptureRules();
   if(!config.enabled || !prefs?.ok || !prefs.panels || FluxCapture.excludedByRules(sender.url,rules))return {ok:false};
   if(message.type==="panelSettings")return {ok:true,prefs:prefs.panels,rules};
   const links=message.kind==="links";
   const candidate=FlowPanel.direct(message.url);
   if(!candidate || !FlowPanel.allowedPage(sender.url,prefs.panels,links) || FluxCapture.excludedByRules(candidate.url,rules))return {ok:false};
   if(links ? !prefs.panels.links_enabled : (!prefs.panels.media_enabled || !FlowPanel.formats.has(candidate.ext) || !prefs.panels.formats.toLowerCase().split(/\s+/).includes(candidate.ext)))return {ok:false};
   return sendUrl(candidate.url);
  })().then(reply).catch(()=>reply({ok:false}));
  return true;
 }
 if(message.type==="specialKeyPressed"){
  if(Object.keys(message).some(key=>!["type","key"].includes(key))||!["Alt","Shift","Ctrl","Del","Ins"].includes(message.key)||!sender.tab||!Number.isInteger(sender.tab.id))return false;
  loadSpecialKeySettings(true).then(reply).catch(()=>reply({enabled:false,keys:[],force_enabled:false,force_keys:[]}));return true;
 }
 if(message.type==="specialKeyClick"){
  const allowedKeys=["Alt","Shift","Ctrl","Del","Ins"];
  if(Object.keys(message).some(key=>!["type","url","keys","button"].includes(key))||!FluxCapture.safeUrl(message.url)||!Array.isArray(message.keys)||message.keys.length<1||message.keys.length>5||message.keys.some(key=>!allowedKeys.includes(key))||![0,2].includes(message.button)||!sender.tab||!Number.isInteger(sender.tab.id))return false;
  (async()=>{
   const settings=await loadSpecialKeySettings();
   const prevent=settings?.enabled===true&&message.keys.some(key=>settings.keys.includes(key));
   const force=settings?.force_enabled===true&&message.keys.some(key=>settings.force_keys.includes(key));
   if(prevent){
    if(message.button===0){specialClickIntents.set(message.url,{mode:"prevent",seen:Date.now()});pruneSpecialIntents();}
    return {ok:true,mode:"prevent"};
   }
   if(!force)return {ok:false};
   if(message.button!==(settings.force_right_click?2:0))return {ok:false};
   // Inline PDFs never generate a downloads event. An explicit forced click
   // on a known file goes directly to the same manual confirmation as the menu.
   const candidate={url:message.url};
   if(forceAllowed(candidate,settings.force_downloads_only)&&
      (message.button===2||!settings.force_downloads_only||automaticKind(candidate,{}))){
    const response=await sendUrl(message.url,undefined,false,true);
    if(response.ok)return {...response,mode:"force",handled:true};
    if(message.button===2)return response;
   }
   if(message.button===2)return {ok:false};
   specialClickIntents.set(message.url,{mode:"force",forceDownloadsOnly:settings.force_downloads_only,seen:Date.now()});pruneSpecialIntents();
   return {ok:true,mode:"force"};
  })().then(reply).catch(()=>reply({ok:false}));
  return true;
 }
 const fields={hello:[],download:["url"],capture:["url","mime"],listCaptures:[],clearCaptures:[],getCaptureRules:[],saveCaptureRules:["rules","expected"],getUiPreferences:[],saveUiPreferences:["context_download_link"]};
 if(!Object.hasOwn(fields,message.type)||Object.keys(message).some(key=>key!=="type"&&!fields[message.type].includes(key)))return false;
 if(["download","capture"].includes(message.type)&&!FluxCapture.safeUrl(message.url))return false;
 if(message.mime!==undefined&&typeof message.mime!=="string")return false;
 (async()=>{
  try{
   if(message.type==="hello")return await sendToHost({version:1,type:"hello"});
   if(message.type==="getCaptureRules")return {ok:true,rules:await loadCaptureRules()};
   if(message.type==="saveCaptureRules")return {ok:true,rules:await saveCaptureRules(message.rules,message.expected)};
   if(message.type==="getUiPreferences"){const p=await sendToHost({version:1,...message});return p?.ok===true?p:{ok:false,error:p?.error||"Preferências de navegador indisponíveis"};}
   if(message.type==="saveUiPreferences"){const p=await sendToHost({version:1,...message});if(p?.ok===true){uiPreferenceCache=null;await refreshBrowserUiPreferences();return p;}return p||{ok:false,error:"Não foi possível salvar preferências do navegador"};}
   if(message.type==="download")return await sendUrl(message.url);
   if(message.type==="listCaptures"){
    const entries=(await (globalThis.browser || chrome).storage.local.get({captureHistory:[]})).captureHistory;
    const safe=Array.isArray(entries)?entries.filter(x=>x&&FluxCapture.safeCandidateUrl(x.url)).slice(0,LIMIT):[];
    if(!Array.isArray(entries)||safe.length!==entries.length)await (globalThis.browser || chrome).storage.local.set({captureHistory:safe});
    return {ok:true,entries:safe};
   }
   if(message.type==="clearCaptures"){
    await (globalThis.browser || chrome).storage.local.set({captureHistory:[]});return {ok:true};
   }
   if(message.type==="capture"){
    // Candidates are submitted explicitly by the extension popup, never by arbitrary webpages.
    const rules=await loadCaptureRules();
    const kind=FluxCapture.mediaKind(message.url,message.mime,undefined,rules);
    if(!kind)return {ok:false,error:"Não é uma URL de mídia direta suportada"};
    const accepted=await record({url:message.url,kind,source:"page"});
    return {ok:accepted,error:accepted?undefined:"Detecção de mídia desativada ou domínio excluído"};
   }
  }catch(e){
  return {ok:false,error:e.message}}
 })().then(reply).catch(e=>reply({ok:false,error:e.message}));
 return true;
});


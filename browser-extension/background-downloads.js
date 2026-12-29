"use strict";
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

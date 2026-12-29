"use strict";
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

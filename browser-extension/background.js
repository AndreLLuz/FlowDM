"use strict";
importScripts("capture.js");
const HOST="br.com.fluxodm.bridge",MENU="fluxodm-send-link";
const defaults=FluxCapture.defaults;
const LIMIT=35;
async function state(){return chrome.storage.local.get(defaults)}
function sendToHost(message){return new Promise((resolve,reject)=>{
 chrome.runtime.sendNativeMessage(HOST,message,response=>{
  const error=chrome.runtime.lastError;
  if(error)reject(new Error(error.message));else resolve(response||{ok:false,error:"Host sem resposta"});
 });
})}
async function sendUrl(url){
 const cfg=await state();
 if(!cfg.enabled)return {ok:false,error:"Integração desativada"};
 if(!FluxCapture.safeUrl(url)||FluxCapture.blocked(FluxCapture.hostname(url),cfg.excludedHosts))return {ok:false,error:"URL inválida ou domínio excluído"};
 return sendToHost({version:1,type:"download",url});
}
let recordQueue=Promise.resolve();
async function recordCandidate(candidate){
 const cfg=await state();
 if(!cfg.enabled||!FluxCapture.safeCandidateUrl(candidate.url)||FluxCapture.blocked(FluxCapture.hostname(candidate.url),cfg.excludedHosts))return false;
 if(candidate.source==="download"&&((candidate.kind==="media"&&!cfg.observeMedia)||(candidate.kind==="file"&&!cfg.observeDownloads)))return false;
 const entries=(await chrome.storage.local.get({captureHistory:[]})).captureHistory;
 const kept=(Array.isArray(entries)?entries:[]).filter(x=>x.url!==candidate.url);
 kept.unshift({url:candidate.url,kind:candidate.kind,source:candidate.source,seen:Date.now()});
 await chrome.storage.local.set({captureHistory:kept.slice(0,LIMIT)});
 return true;
}
function record(candidate){
 const task=recordQueue.then(()=>recordCandidate(candidate));
 recordQueue=task.catch(()=>{});
 return task;
}
chrome.runtime.onInstalled.addListener(()=>{
 // Idempotente após atualizar 0.0.7 -> 0.0.8 ou recarregar o MV3.
 chrome.contextMenus.removeAll(()=>chrome.contextMenus.create({id:MENU,title:"Baixar com FluxoDM",contexts:["link"]}));
});
chrome.contextMenus.onClicked.addListener(async info=>{
 if(info.menuItemId!==MENU||!info.linkUrl)return;
 try{await chrome.storage.session.set({lastResult:await sendUrl(info.linkUrl)})}
 catch(e){await chrome.storage.session.set({lastResult:{ok:false,error:e.message}})}
});
// Read-only observation of Chrome downloads. Browser download remains untouched and continues normally.
chrome.downloads.onCreated.addListener(async item=>{
 try{
  const kind=FluxCapture.downloadKind(item);if(!kind)return;
  await record({url:item.url,kind,source:"download"});
 }catch(_){}
});
chrome.runtime.onMessage.addListener((message,sender,reply)=>{
 if(sender.id!==chrome.runtime.id||!message||typeof message!=="object")return false;
 if(!["hello","download","capture","listCaptures","clearCaptures"].includes(message.type))return false;
 (async()=>{
  try{
   if(message.type==="hello")return await sendToHost({version:1,type:"hello"});
   if(message.type==="download")return await sendUrl(message.url);
   if(message.type==="listCaptures"){
    const entries=(await chrome.storage.local.get({captureHistory:[]})).captureHistory;
    return {ok:true,entries:Array.isArray(entries)?entries.slice(0,LIMIT):[]};
   }
   if(message.type==="clearCaptures"){
    await chrome.storage.local.set({captureHistory:[]});return {ok:true};
   }
   if(message.type==="capture"){
    // Candidates are submitted explicitly by the extension popup, never by arbitrary webpages.
    const kind=FluxCapture.mediaKind(message.url,message.mime);
    if(!kind)return {ok:false,error:"Não é uma URL de mídia direta suportada"};
    const accepted=await record({url:message.url,kind,source:"page"});
    return {ok:accepted,error:accepted?undefined:"Detecção de mídia desativada ou domínio excluído"};
   }
  }catch(e){return {ok:false,error:e.message}}
 })().then(reply).catch(e=>reply({ok:false,error:e.message}));
 return true;
});

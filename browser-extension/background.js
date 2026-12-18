"use strict";
importScripts("capture.js");
const HOST="br.com.fluxodm.bridge",MENU="fluxodm-send-link";
const defaults=FluxCapture.defaults;
const LIMIT=35;
async function state(){return chrome.storage.local.get(defaults)}
const HOST_REPLY_TIMEOUT=15000;
function sendToHost(message){return new Promise((resolve,reject)=>{
 let finished=false;
 const timer=setTimeout(()=>{if(finished)return;finished=true;reject(new Error("Tempo esgotado aguardando o aplicativo; o download continua no navegador"))},HOST_REPLY_TIMEOUT);
 chrome.runtime.sendNativeMessage(HOST,message,response=>{
  if(finished)return;finished=true;clearTimeout(timer);
  const error=chrome.runtime.lastError;
  if(error)reject(new Error(error.message));else resolve(response||{ok:false,error:"Host sem resposta"});
 });
})}
async function sendUrl(url,filename,automatic=false){
 const cfg=await state();
 if(!cfg.enabled)return {ok:false,error:"Integração desativada"};
 if(!FluxCapture.safeUrl(url)||FluxCapture.blocked(FluxCapture.hostname(url),cfg.excludedHosts))return {ok:false,error:"URL inválida ou domínio excluído"};
 const name=typeof filename==="string"?filename.split(/[\\/]/).pop():"";
 return sendToHost({version:1,type:"download",url,...(name?{filename:name}:{}),...(automatic?{automatic:true}:{})});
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
 chrome.contextMenus.removeAll(()=>{chrome.contextMenus.create({id:MENU,title:"Baixar com FluxoDM",contexts:["link"]});chrome.contextMenus.create({id:"fluxodm-options",title:"Opções e diagnóstico",contexts:["action"]});});
 refreshAction();
});
chrome.contextMenus.onClicked.addListener(async (info,tab)=>{
 if(info.menuItemId==="fluxodm-options"){if(tab?.id)await chrome.storage.session.set({sourceTabId:tab.id});await chrome.runtime.openOptionsPage();return;}
 if(info.menuItemId!==MENU||!info.linkUrl)return;
 try{await chrome.storage.session.set({lastResult:await sendUrl(info.linkUrl)})}
 catch(e){await chrome.storage.session.set({lastResult:{ok:false,error:e.message}})}
});

const inFlight=new Set(),determiningIds=new Set(),automaticIds=new Set();
function pruneIds(set){if(set.size>200)for(const id of set){if(set.size<=100)break;set.delete(id)}}
function automaticKind(item){
 if(!item||!FluxCapture.safeUrl(item.url))return null;
 const clean=new URL(item.url);clean.search="";clean.hash="";
 return FluxCapture.downloadKind({...item,url:clean.href});
}
async function automaticDownload(item){
 const cfg=await state(),kind=automaticKind(item);
 if(!cfg.enabled||!cfg.autoCapture||!kind||FluxCapture.blocked(FluxCapture.hostname(item.url),cfg.excludedHosts))return false;
 if((kind==="media"&&!cfg.observeMedia)||(kind==="file"&&!cfg.observeDownloads))return false;
 if(!Number.isInteger(item.id)||inFlight.has(item.id))return false;
 inFlight.add(item.id);
 let paused=false,handedOff=false;
 try{
  await chrome.downloads.pause(item.id);paused=true;
  const current=await chrome.downloads.search({id:item.id});
  if(current.length!==1||current[0].state!=="in_progress"||!current[0].paused)return false;
  const response=await sendUrl(item.finalUrl&&FluxCapture.safeUrl(item.finalUrl)?item.finalUrl:item.url,item.filename||current[0].filename,true);
  if(response.excluded){automaticIds.add(item.id);pruneIds(automaticIds);return true;}
  if(!response.ok)throw Error(response.error||"FluxoDM não aceitou o download");
  await chrome.downloads.cancel(item.id);handedOff=true;
  automaticIds.add(item.id);pruneIds(automaticIds);
  await chrome.storage.session.set({lastResult:{ok:true,status:"Download enviado ao FluxoDM"}});
  await refreshAction();
  return true;
 }catch(e){
  await chrome.storage.session.set({lastResult:{ok:false,error:e.message}});
  await chrome.action.setBadgeText({text:"!"});
  await chrome.action.setTitle({title:"FluxoDM: conexão indisponível. O download continua no navegador. Botão direito para diagnóstico."});
  return false;
 }finally{
  if(paused&&!handedOff){try{await chrome.downloads.resume(item.id)}catch(_){}}
  inFlight.delete(item.id);
 }
}
async function observeItem(item){
 const kind=FluxCapture.downloadKind(item);if(kind)await record({url:item.url,kind,source:"download"});
}
if(chrome.downloads.onDeterminingFilename&&chrome.downloads.onDeterminingFilename.addListener){
 // A captura automatica roda na definicao do nome, sem concorrer com o dialogo
 // nativo "Salvar como". O contrato exige suggest() em todos os caminhos.
 chrome.downloads.onDeterminingFilename.addListener((item,suggest)=>{
  let finished=false;
  const finish=()=>{if(finished)return;finished=true;try{suggest()}catch(_){}};
  if(!item||!Number.isInteger(item.id)){finish();return true}
  if(determiningIds.has(item.id)){finish();return true}
  determiningIds.add(item.id);pruneIds(determiningIds);
  (async()=>{
   try{
    let handedOff=false;
    try{handedOff=await automaticDownload(item)}catch(_){handedOff=false}
    if(!handedOff&&!automaticIds.has(item.id))await observeItem(item);
   }catch(_){}finally{finish()}
  })();
  return true;
 });
 // onCreated so registra o download que o determinador nao tratou (ex.: navegador
 // sem o evento ou download interceptado por outra ferramenta). O pequeno atraso
 // permite que onDeterminingFilename reivindique o mesmo id sem duplicar registro.
 chrome.downloads.onCreated.addListener(item=>{
  setTimeout(()=>{try{if(item&&!automaticIds.has(item.id)&&!determiningIds.has(item.id))observeItem(item).catch(()=>{})}catch(_){}},250);
 });
}else{
 chrome.downloads.onCreated.addListener(async item=>{
  try{
   if(await automaticDownload(item))return;
   await observeItem(item);
  }catch(_){}
 });
}
async function refreshAction(){
 const cfg=await state();
 await chrome.action.setBadgeText({text:cfg.enabled?"":"OFF"});
 await chrome.action.setBadgeBackgroundColor({color:"#707070"});
 await chrome.action.setTitle({title:cfg.enabled?"FluxoDM: ativo — clique para desativar":"FluxoDM: desativado — clique para ativar"});
}
let toggleQueue=Promise.resolve();
chrome.action.onClicked.addListener(()=>{
 toggleQueue=toggleQueue.then(async()=>{const cfg=await state();await chrome.storage.local.set({enabled:!cfg.enabled});await refreshAction()}).catch(()=>{});
 return toggleQueue;
});
chrome.runtime.onStartup.addListener(refreshAction);
chrome.storage.onChanged.addListener((changes,area)=>{if(area==="local"&&changes.enabled)refreshAction()});
refreshAction().catch(()=>{});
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


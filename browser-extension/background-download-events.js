"use strict";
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

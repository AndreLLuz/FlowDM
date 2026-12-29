"use strict";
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

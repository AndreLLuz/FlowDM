"use strict";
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

"use strict";
const $=id=>document.getElementById(id);
$("app-title").textContent="FlowDM "+chrome.runtime.getManifest().version;
function message(obj){return new Promise(resolve=>chrome.runtime.sendMessage(obj,response=>resolve(chrome.runtime.lastError?{ok:false,error:chrome.runtime.lastError.message}:response)))}
function show(r){const text=r?.ok?"OK: "+(r.status||"Operação concluída"):"Aviso: "+(r?.error||"Sem resposta");$("status").textContent=text.replace(/https?:\/\/[^\s<>"\x27]+/gi,"[URL omitida]")}
async function showLastDownloadResult(){
 const {lastResult}=await (globalThis.browser || chrome).storage.session.get({lastResult:null});
 $("last-download-result").textContent=lastResult?.ok===false?"Última tentativa de captura: "+String(lastResult.error||"Sem resposta").replace(/https?:\/\/[^\s<>"\x27]+/gi,"[URL omitida]"):"";
}
chrome.storage.onChanged.addListener((changes,area)=>{if(area==="session"&&changes.lastResult)showLastDownloadResult().catch(()=>{})});
showLastDownloadResult().catch(()=>{});
function tokens(value){return String(value||"").split(/[\s,;]+/).map(x=>x.trim().replace(/^\./,"").toLowerCase()).filter(Boolean)}
function validateHosts(value){const list=tokens(value);if(list.length>128)return null;return list.every(x=>{try{const domain=x.startsWith("*.")?x.slice(2):x;return !domain.includes("*")&&!!new URL("https://"+domain).hostname&&new URL("https://"+domain).hostname.replace(/\.$/,"")===domain.replace(/\.$/,"")&&!new URL("https://"+domain).port&&!domain.includes("@")&&!/[/?#\\]/.test(domain)}catch{return false}})?list:null}
function validatePatterns(value){const list=String(value||"").split(/\r?\n/).map(x=>x.trim()).filter(Boolean);return list.length<=128&&list.every(FluxCapture.validateAddressPattern)?list:null}
let currentRules=null;
async function settings(){
 const local=await (globalThis.browser || chrome).storage.local.get({enabled:true});$("enabled").checked=!!local.enabled;
 const response=await message({type:"getCaptureRules"});
 if(!response?.ok){show(response);$("save").disabled=true;return}
 const r=response.rules;currentRules=r;
 $("autoCapture").checked=!!r.auto_capture;
 $("observeDownloads").checked=!!r.capture_files;
 $("observeMedia").checked=!!r.capture_media;
 $("minimumSizeMb").value=Number(r.minimum_size_mb)||0;
 $("fileExtensions").value=(r.file_extensions||[]).join(", ").toUpperCase();
 $("mediaExtensions").value=(r.media_extensions||[]).join(", ");
 $("excludedHosts").value=(r.excluded_hosts||[]).join(", ");
 $("excludedPatterns").value=(r.excluded_url_patterns||[]).join("\n");
 $("excludedExtensions").value=(r.excluded_extensions||[]).join(", ");
}
async function captures(){
 const response=await message({type:"listCaptures"}),list=$("captures");list.replaceChildren();
 if(!response?.ok){show(response);return}
 if(!response.entries.length){const li=document.createElement("li");li.textContent="Nenhum link detectado.";list.append(li);return}
 for(const entry of response.entries){if(!entry||typeof entry.url!=="string")continue;
  const li=document.createElement("li"),kind=document.createElement("small"),url=document.createElement("span"),send=document.createElement("button");
  kind.textContent=(entry.kind==="media"?"Mídia":"Arquivo")+" — "+(entry.source==="download"?"Download do navegador":"Busca na aba");
  url.textContent=entry.url;send.textContent="Enviar ao FlowDM";
  send.addEventListener("click",async()=>{send.disabled=true;try{show(await message({type:"download",url:entry.url}))}finally{send.disabled=false}});
  li.append(kind,url,send);list.append(li);
 }
}
async function sourceTab(){
 const {sourceTabId}=await (globalThis.browser || chrome).storage.session.get({sourceTabId:null});
 if(sourceTabId){try{const t=await (globalThis.browser || chrome).tabs.get(sourceTabId);if(/^https?:/.test(t.url||""))return t}catch(_){}}
 return (await (globalThis.browser || chrome).tabs.query({active:true,currentWindow:true}))[0];
}
async function findMedia(){
 const tab=await sourceTab();
 if(!tab?.id||!/^https?:\/\//i.test(tab.url||"")){show({ok:false,error:"Abra uma página HTTP/HTTPS para procurar mídia."});return}
 let results;try{results=await (globalThis.browser || chrome).scripting.executeScript({target:{tabId:tab.id},func:scanPageMedia})}
 catch(e){show({ok:false,error:"Não foi possível examinar esta aba: "+e.message});return}
 let accepted=0;for(const url of results?.[0]?.result||[]){const answer=await message({type:"capture",url});if(answer?.ok)accepted++}
 await captures();show({ok:true,status:accepted+" link(s) direto(s) de mídia detectado(s). Conteúdo protegido ou incompatível é ignorado."});
}
$("save").addEventListener("click",async()=>{
 const files=currentRules?.file_extensions,media=FluxCapture.normalizeExtensionList($("mediaExtensions").value),
 hosts=validateHosts($("excludedHosts").value),patterns=validatePatterns($("excludedPatterns").value),
 excluded=FluxCapture.normalizeExtensionList($("excludedExtensions").value),minimum=Number($("minimumSizeMb").value);
 if(!files||!media||!hosts||!patterns||!excluded||!Number.isInteger(minimum)||minimum<0||minimum>1000000){show({ok:false,error:"Revise os nomes de extensão, domínios, padrões de URL e tamanho mínimo."});return}
 const rules={...currentRules,auto_capture:$("autoCapture").checked,capture_files:$("observeDownloads").checked,capture_media:$("observeMedia").checked,
  minimum_size_mb:minimum,file_extensions:files,media_extensions:media,excluded_hosts:hosts,excluded_url_patterns:patterns,excluded_extensions:excluded};
 const localResult=await (globalThis.browser || chrome).storage.local.set({enabled:$("enabled").checked});
  const response=await message({type:"saveCaptureRules",expected:currentRules,rules});
  if(!response?.ok){show(response);return}currentRules=response.rules;show({ok:true,status:"Preferências salvas"});await captures();
});
$("ping").addEventListener("click",async()=>show(await message({type:"hello"})));
$("page").addEventListener("click",async()=>{const tab=await sourceTab();if(!tab?.url){show({ok:false,error:"URL da página indisponível"});return}show(await message({type:"download",url:tab.url}))});
$("scan").addEventListener("click",async()=>{const btn=$("scan");btn.disabled=true;try{await findMedia()}finally{btn.disabled=false}});
$("refresh").addEventListener("click",captures);
$("clear").addEventListener("click",async()=>{show(await message({type:"clearCaptures"}));await captures()});
settings().then(captures).catch(e=>show({ok:false,error:e.message}));

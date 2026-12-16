"use strict";
const $=id=>document.getElementById(id);
$("app-title").textContent="FluxoDM "+chrome.runtime.getManifest().version;
const defaults={enabled:true,excludedHosts:"",observeDownloads:true,observeMedia:true,autoCapture:true};
function message(obj){return new Promise(resolve=>chrome.runtime.sendMessage(obj,response=>resolve(chrome.runtime.lastError?{ok:false,error:chrome.runtime.lastError.message}:response)))}
function show(r){$("status").textContent=r?.ok?"OK: "+(r.status||"Operação concluída"):"Aviso: "+(r?.error||"Sem resposta")}
async function settings(){
 const cfg=await chrome.storage.local.get(defaults);
 for(const key of ["enabled","observeDownloads","observeMedia","autoCapture"])$(key).checked=!!cfg[key];
 $("excludedHosts").value=cfg.excludedHosts||"";
}
async function captures(){
 const response=await message({type:"listCaptures"});
 const list=$("captures");list.replaceChildren();
 if(!response?.ok){show(response);return}
 if(!response.entries.length){
  const li=document.createElement("li");li.textContent="Nenhum link detectado.";list.append(li);return;
 }
 for(const entry of response.entries){
  if(!entry||typeof entry.url!=="string")continue;
  const li=document.createElement("li"),kind=document.createElement("small"),url=document.createElement("span"),send=document.createElement("button");
  kind.textContent=(entry.kind==="media"?"Mídia":"Arquivo")+" — "+(entry.source==="download"?"Download do navegador":"Busca na aba");
  url.textContent=entry.url;
  send.textContent="Enviar ao FluxoDM";
  send.addEventListener("click",async()=>{
   send.disabled=true;
   try{show(await message({type:"download",url:entry.url}))}
   finally{send.disabled=false}
  });
  li.append(kind,url,send);list.append(li);
 }
}
async function sourceTab(){
 const {sourceTabId}=await chrome.storage.session.get({sourceTabId:null});
 if(sourceTabId){try{const t=await chrome.tabs.get(sourceTabId);if(/^https?:/.test(t.url||""))return t;}catch(_){}}
 return (await chrome.tabs.query({active:true,currentWindow:true}))[0];
}
async function findMedia(){
 const tab=await sourceTab();
 if(!tab?.id||!/^https?:\/\//i.test(tab.url||"")){show({ok:false,error:"Abra uma página HTTP/HTTPS para procurar mídia."});return}
 let results;
 try{
  results=await chrome.scripting.executeScript({target:{tabId:tab.id},func:scanPageMedia});
 }catch(e){show({ok:false,error:"Não foi possível examinar esta aba: "+e.message});return}
 let accepted=0;
 for(const url of results?.[0]?.result||[]){
  const answer=await message({type:"capture",url});
  if(answer?.ok)accepted++;
 }
 await captures();
 show({ok:true,status:accepted+" link(s) direto(s) de mídia detectado(s). Conteúdo protegido ou não compatível é ignorado."});
}
$("save").addEventListener("click",async()=>{
 await chrome.storage.local.set({
  enabled:$("enabled").checked,autoCapture:$("autoCapture").checked,observeDownloads:$("observeDownloads").checked,
  observeMedia:$("observeMedia").checked,excludedHosts:$("excludedHosts").value.trim()
 });
 show({ok:true,status:"Preferências salvas"});await captures();
});
$("ping").addEventListener("click",async()=>show(await message({type:"hello"})));
$("page").addEventListener("click",async()=>{
 const tab=await sourceTab();
 if(!tab?.url){show({ok:false,error:"URL da página indisponível"});return}
 show(await message({type:"download",url:tab.url}));
});
$("scan").addEventListener("click",async()=>{const btn=$("scan");btn.disabled=true;try{await findMedia()}finally{btn.disabled=false}});
$("refresh").addEventListener("click",captures);
$("clear").addEventListener("click",async()=>{show(await message({type:"clearCaptures"}));await captures()});
settings().then(captures).catch(e=>show({ok:false,error:e.message}));

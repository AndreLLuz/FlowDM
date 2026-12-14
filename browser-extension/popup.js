"use strict";
const $=id=>document.getElementById(id);
const defaults={enabled:true,excludedHosts:""};
function message(obj){return new Promise(resolve=>chrome.runtime.sendMessage(obj,response=>resolve(chrome.runtime.lastError?{ok:false,error:chrome.runtime.lastError.message}:response)));}
function show(r){$("status").textContent=r?.ok ? "OK: "+(r.status||"Conectado ao FluxoDM") : "Aviso: "+(r?.error||"Sem resposta");}
chrome.storage.local.get(defaults).then(cfg=>{$("enabled").checked=cfg.enabled;$("excludedHosts").value=cfg.excludedHosts;});
$("save").addEventListener("click",async()=>{await chrome.storage.local.set({enabled:$("enabled").checked,excludedHosts:$("excludedHosts").value.trim()});show({ok:true,status:"Opções salvas"});});
$("ping").addEventListener("click",async()=>show(await message({type:"hello"})));
$("page").addEventListener("click",async()=>{
 const [tab]=await chrome.tabs.query({active:true,currentWindow:true});
 if(!tab?.url){show({ok:false,error:"URL da página não disponível"});return;}
 show(await message({type:"download",url:tab.url}));
});

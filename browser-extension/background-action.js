"use strict";
async function refreshAction(){
 loadSpecialKeySettings().catch(()=>{});
 const cfg=await state();
 await (globalThis.browser || chrome).action.setBadgeText({text:cfg.enabled?"":"OFF"});
 await (globalThis.browser || chrome).action.setBadgeBackgroundColor({color:"#707070"});
 await (globalThis.browser || chrome).action.setTitle({title:cfg.enabled?"FlowDM: ativo — clique para desativar":"FlowDM: desativado — clique para ativar"});
}
let toggleQueue=Promise.resolve();
registerExtensionEvent(chrome.action?.onClicked,()=>{
 toggleQueue=toggleQueue.then(async()=>{const cfg=await state();await (globalThis.browser || chrome).storage.local.set({enabled:!cfg.enabled});await refreshAction()}).catch(()=>{});
 return toggleQueue;
});
registerExtensionEvent(chrome.runtime?.onStartup,refreshAction);
registerExtensionEvent(chrome.storage?.onChanged,(changes,area)=>{if(area==="local"&&changes.enabled)refreshAction()});
refreshAction().catch(()=>{});

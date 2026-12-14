"use strict";
const HOST = "br.com.fluxodm.bridge";
const MENU = "fluxodm-send-link";
const defaults = { enabled: true, excludedHosts: "" };
function originHost(raw) { try { const u = new URL(raw); return ["http:","https:"].includes(u.protocol) ? u.hostname.toLowerCase() : ""; } catch { return ""; } }
function isExcluded(host, rules) {
  if (!host) return true;
  return String(rules).split(/[\s,;]+/).map(x => x.trim().toLowerCase()).filter(Boolean)
    .some(x => host === x || (x.startsWith("*.") && host.endsWith(x.substring(1)) && host !== x.substring(2)));
}
function sendToHost(message) {
  return new Promise((resolve,reject) => {
    chrome.runtime.sendNativeMessage(HOST, message, response => {
      const error = chrome.runtime.lastError;
      if (error) reject(new Error(error.message)); else resolve(response || {ok:false,error:"Host sem resposta"});
    });
  });
}
async function sendUrl(url) {
  const cfg = await chrome.storage.local.get(defaults);
  if (!cfg.enabled) return {ok:false,error:"Integração desativada"};
  if (isExcluded(originHost(url),cfg.excludedHosts)) return {ok:false,error:"Host bloqueado por regra ou URL inválida"};
  return sendToHost({version:1,type:"download",url});
}
chrome.runtime.onInstalled.addListener(() => {
  chrome.contextMenus.create({id:MENU,title:"Baixar com FluxoDM",contexts:["link"]});
});
chrome.contextMenus.onClicked.addListener(async info => {
  if (info.menuItemId !== MENU || !info.linkUrl) return;
  try {
    const result = await sendUrl(info.linkUrl);
    await chrome.storage.session.set({lastResult:result});
  } catch(e) { await chrome.storage.session.set({lastResult:{ok:false,error:e.message}}); }
});
chrome.runtime.onMessage.addListener((message, sender, reply) => {
  if (sender.id !== chrome.runtime.id || !message || !["hello","download"].includes(message.type)) return false;
  (async () => {
    try {
      const result = message.type === "hello" ? await sendToHost({version:1,type:"hello"}) : await sendUrl(message.url);
      reply(result);
    } catch(e) { reply({ok:false,error:e.message}); }
  })();
  return true;
});

"use strict";
const googleRequestHeaderHosts=new Set(["drive.usercontent.google.com","takeout-download-drive.usercontent.google.com"]);
const GOOGLE_HEADERS_KEY="googleDownloadRequestHeaders";
const GOOGLE_HEADERS_TTL=120000;
const GOOGLE_HEADERS_LIMIT=24;
const googleRequestHeaderMemory=new Map();
const googleRequestHeaderTasks=new Map();
registerExtensionEvent(chrome.webRequest?.onBeforeSendHeaders,details=>{
 if(details.method!=="GET")return;
 let host;try{const parsed=new URL(details.url);if(parsed.protocol!=="https:")return;host=parsed.hostname.toLowerCase()}catch(_){return}
 if(!googleRequestHeaderHosts.has(host))return;
 const headers={};
 for(const header of details.requestHeaders||[]){
  const name=String(header.name||"").toLowerCase();
  if(["cookie","user-agent","accept","referer"].includes(name)&&typeof header.value==="string"&&!/[\r\n\0]/.test(header.value))headers[name]=header.value;
 }
 if(!Object.keys(headers).length)return;
 const task=state().then(cfg=>{
  if(!cfg.enabled)return;
  const entry={seen:Date.now(),headers};
  googleRequestHeaderMemory.set(details.url,entry);
  while(googleRequestHeaderMemory.size>GOOGLE_HEADERS_LIMIT)googleRequestHeaderMemory.delete(googleRequestHeaderMemory.keys().next().value);
  return (globalThis.browser || chrome).storage.session.get({[GOOGLE_HEADERS_KEY]:{}}).then(result=>{
   const now=Date.now(),entries=Object.fromEntries(Object.entries(result[GOOGLE_HEADERS_KEY]||{}).filter(([,item])=>item&&Number.isFinite(item.seen)&&now-item.seen<GOOGLE_HEADERS_TTL));
   entries[details.url]=entry;
   const ordered=Object.entries(entries).sort((a,b)=>b[1].seen-a[1].seen).slice(0,GOOGLE_HEADERS_LIMIT);
   return (globalThis.browser || chrome).storage.session.set({[GOOGLE_HEADERS_KEY]:Object.fromEntries(ordered)});
  });
 }).catch(()=>{});
 googleRequestHeaderTasks.set(details.url,task);
 task.finally(()=>{if(googleRequestHeaderTasks.get(details.url)===task)googleRequestHeaderTasks.delete(details.url)});
},{urls:["https://drive.usercontent.google.com/*","https://takeout-download-drive.usercontent.google.com/*"]},typeof importScripts==="function"?["requestHeaders","extraHeaders"]:["requestHeaders"]);
async function takeGoogleRequestHeaders(url){
 let parsed;try{parsed=new URL(url)}catch(_){return undefined}
 if(parsed.protocol!=="https:"||!googleRequestHeaderHosts.has(parsed.hostname.toLowerCase()))return undefined;
 try{
  await googleRequestHeaderTasks.get(url);
  const memory=googleRequestHeaderMemory.get(url);
  if(memory&&Number.isFinite(memory.seen)&&Date.now()-memory.seen<GOOGLE_HEADERS_TTL){
   googleRequestHeaderMemory.delete(url);
   (globalThis.browser || chrome).storage.session.get({[GOOGLE_HEADERS_KEY]:{}}).then(result=>{const entries=result[GOOGLE_HEADERS_KEY]||{};if(entries[url]){delete entries[url];return (globalThis.browser || chrome).storage.session.set({[GOOGLE_HEADERS_KEY]:entries})}}).catch(()=>{});
   return memory.headers;
  }
  const result=await (globalThis.browser || chrome).storage.session.get({[GOOGLE_HEADERS_KEY]:{}}),entries=result[GOOGLE_HEADERS_KEY]||{},entry=entries[url];
  if(!entry||!Number.isFinite(entry.seen)||Date.now()-entry.seen>=GOOGLE_HEADERS_TTL)return undefined;
  delete entries[url];await (globalThis.browser || chrome).storage.session.set({[GOOGLE_HEADERS_KEY]:entries});
  return entry.headers&&typeof entry.headers==="object"?entry.headers:undefined;
 }catch(_){return undefined}
}
async function sendUrl(url,filename,automatic=false,forced=false){
 const cfg=await state();
 if(!cfg.enabled)return {ok:false,error:"Integração desativada"};
 if(!FluxCapture.safeUrl(url))return {ok:false,error:"URL inválida"};
 const name=FluxCapture.usableDownloadName(filename),request_headers=await takeGoogleRequestHeaders(url);
 const target=new URL(url);
 if((automatic||forced)&&target.protocol==="https:"&&googleRequestHeaderHosts.has(target.hostname)){
  // Do not cancel the browser's working download if its request was not observed.
  if(!request_headers)return {ok:false,error:"Google Drive: requisição original indisponível; o download continua no navegador"};
 }
 return sendToHost({version:1,type:"download",url,...(name?{filename:name}:{}),...(automatic&&!forced?{automatic:true}:{}),...(request_headers?{request_headers}:{})});
}

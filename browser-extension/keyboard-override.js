"use strict";
// Delay the anchor's native action while the service worker records the held
// special key. This makes the intent visible before downloads.onCreated fires.
(() => {
 const held=new Set();
 let replaying=false;
 let settings=null;
 const keyName=event=>{
  if(event.key==="Alt"||event.keyCode===18)return "Alt";
  if(event.key==="Shift"||event.keyCode===16)return "Shift";
  if(event.key==="Control"||event.keyCode===17)return "Ctrl";
  if(event.key==="Delete"||event.keyCode===46)return "Del";
  if(event.key==="Insert"||event.keyCode===45)return "Ins";
  return "";
 };
 const linkFor=event=>{
  const target=event.target instanceof Element?event.target:event.target?.parentElement;
  return target?.closest("a[href],area[href]");
 };
 const send=(message)=>new Promise(resolve=>{
  try{(globalThis.browser || chrome).runtime.sendMessage(message).then(resolve).catch(()=>resolve(null))}
  catch(_){resolve(null)}
 });
 const replay=link=>{
  if(!link?.isConnected)return;
  replaying=true;
  try{link.click()}catch(_){}
  finally{setTimeout(()=>{replaying=false},0)}
 };
 document.addEventListener("keydown",event=>{
  const key=keyName(event);if(!key)return;
  held.add(key);
  if(!event.repeat)send({type:"specialKeyPressed",key}).then(value=>{if(value)settings=value});
 },true);
 document.addEventListener("keyup",event=>{const key=keyName(event);if(key)held.delete(key)},true);
 window.addEventListener("blur",()=>held.clear(),true);
 document.addEventListener("click",event=>{
  if(replaying||!event.isTrusted||event.button!==0||held.size===0)return;
  const link=linkFor(event);if(!link)return;
  let url;try{url=new URL(link.href,location.href).href}catch(_){return}
  const keys=[...held];
  // Block the browser default now; wait until the service worker has recorded
  // prevent/force before replaying it, so the download event cannot win a race.
  event.preventDefault();
  event.stopImmediatePropagation?.();
  send({type:"specialKeyClick",url,keys,button:0}).then(result=>{
   if(!result?.handled)replay(link);
  });
 },true);
 document.addEventListener("contextmenu",event=>{
  if(!event.isTrusted||held.size===0)return;
  const forceRightClick=settings?.force_enabled===true&&settings.force_right_click===true&&
   [...held].some(key=>settings.force_keys?.includes(key))&&
   !(settings.enabled&&[...held].some(key=>settings.keys?.includes(key)));
  const link=linkFor(event);if(!link)return;
  let url;try{url=new URL(link.href,location.href).href}catch(_){return}
  if(forceRightClick)event.preventDefault();
  // The native settings refresh can still be pending when the user clicks.
  // Let the background decide, even if the local cache is not ready yet.
  send({type:"specialKeyClick",url,keys:[...held],button:2});
 },true);
})();

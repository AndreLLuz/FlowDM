"use strict";
function scanPageMedia(){
 // Runs only when the user explicitly invokes the extension on the active tab.
 // Read only public DOM media/link URL attributes. No cookies, tokens, response bodies or page scripts.
 const found=[],seen=new Set();
 function add(raw){
  try{
   const u=new URL(raw,location.href);
   if(!["http:","https:"].includes(u.protocol)||seen.has(u.href)||found.length>=40)return;
   seen.add(u.href);found.push(u.href);
  }catch{}
 }
 for(const el of document.querySelectorAll("video,audio")){
  if(el.mediaKeys)continue; // Attached Encrypted Media Extensions => do not offer it.
  if(el.currentSrc)add(el.currentSrc);
  if(el.src)add(el.src);
  for(const src of el.querySelectorAll("source[src]"))add(src.src);
 }
 for(const anchor of document.querySelectorAll("a[href]")){
  if(found.length>=40)break;
  if(/\.(mp4|m4v|webm|ogv|ogg|mp3|m4a|aac|wav|flac|opus)(?:[?#]|$)/i.test(anchor.href))add(anchor.href);
 }
 return found;
}
if(typeof module!=="undefined")module.exports=scanPageMedia;

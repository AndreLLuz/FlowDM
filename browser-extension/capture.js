"use strict";
// Shared MV3-safe policy. No cookies, auth headers, request interception or silent cancellation.
const FluxCapture=(()=>{
 const defaults={enabled:true,excludedHosts:"",observeDownloads:true,observeMedia:true,autoCapture:true};
 const mediaTypes=new Set(["video/mp4","video/webm","video/ogg","audio/mpeg","audio/mp4","audio/ogg","audio/wav","audio/webm"]);
 const mediaExtensions=new Set(["mp4","m4v","webm","ogv","ogg","mp3","m4a","aac","wav","flac","opus"]);
 const downloadsExtensions=new Set(["zip","rar","7z","exe","msi","pdf","iso","tar","gz","bz2","xz","doc","docx","xls","xlsx","ppt","pptx","jpg","jpeg","png","apk","epub","mp4","m4v","webm","ogg","mp3","m4a","wav","flac"]);
 const mimeDownload=new Set(["application/pdf","application/zip","application/x-zip-compressed","application/x-rar-compressed","application/vnd.rar","application/x-7z-compressed","application/octet-stream","application/x-msdownload","application/vnd.microsoft.portable-executable"]);
 const playlists=new Set(["m3u8","m3u","mpd","ism","isml"]);
 function hostname(input){
  try{const url=new URL(input);return (url.protocol==="http:"||url.protocol==="https:")&&!url.username&&!url.password?url.hostname.toLowerCase():"";}
  catch{return "";}
 }
 function blocked(host,rules){
  if(!host)return true;
  return String(rules||"").split(/[\s,;]+/).map(x=>x.trim().toLowerCase()).filter(Boolean).some(x=>x===host||(x.startsWith("*.")&&host!==x.slice(2)&&host.endsWith(x.slice(1))));
 }
 function safeUrl(value){
  if(typeof value!=="string"||value.length>8192||/[\u0000-\u001f\u007f]/.test(value))return false;
  try{const u=new URL(value);return ["http:","https:"].includes(u.protocol)&&!!u.hostname&&!u.username&&!u.password}
  catch{return false}
 }
 function extension(url){
  try{const path=new URL(url).pathname;const last=decodeURIComponent(path.split("/").pop()||"");return (last.match(/\.([a-z0-9]{1,8})$/i)||[])[1]?.toLowerCase()||""}
  catch{return ""}
 }
 // Never send Chromium temporary filenames as the requested final name.
 function usableDownloadName(value){
  if(typeof value!=="string")return "";
  const leaf=value.replace(/\\/g,"/").split("/").pop()||"";
  if(!leaf||new TextEncoder().encode(leaf).length>240||/[\u0000-\u001f\u007f-\u009f<>:"|?*]/.test(leaf)
     ||/[\u061c\u200e\u200f\u202a-\u202e\u2066-\u2069]/.test(leaf)
     ||/[. ]$/.test(leaf)||/\.(crdownload|part|tmp)$/i.test(leaf)||/^unconfirmed\s+[^.]+$/i.test(leaf))return "";
  const stem=leaf.split(".")[0].trimEnd().toUpperCase();
  if(/^(CON|PRN|AUX|NUL|CLOCK\$|CONIN\$|CONOUT\$|COM[0-9¹²³]|LPT[0-9¹²³])$/.test(stem))return "";
  return leaf;
 }
 // item.filename pode vir relativo ("arquivo.pdf") ou com caminho do Windows.
 function filenameExtension(name){
  if(typeof name!=="string"||!name)return "";
  const last=name.replace(/\\/g,"/").split("/").pop()||"";
  let decoded=last;try{decoded=decodeURIComponent(last)}catch{}
  return (decoded.match(/\.([a-z0-9]{1,8})$/i)||[])[1]?.toLowerCase()||"";
 }
 function safeCandidateUrl(value){
  if(!safeUrl(value))return false;
  try{
   const u=new URL(value);
   // Observed URLs with query strings frequently carry temporary credentials.
   // Skip them entirely; manual sending remains available separately.
   return !u.search && !u.hash;
  }catch{return false}
 }
 function mediaKind(url,mime,filename){
  if(!safeUrl(url))return null;
  const m=String(mime||"").split(";")[0].trim().toLowerCase(),ext=extension(url),nameExt=filenameExtension(filename);
  // HLS/DASH manifests and DRM are not direct files supported by the current HTTP engine.
  if(playlists.has(ext)||playlists.has(nameExt)||/mpegurl|dash\+xml|smoothstreaming/.test(m))return null;
  if(mediaTypes.has(m)||mediaExtensions.has(ext)||mediaExtensions.has(nameExt))return "media";
  return null;
 }
 function downloadKind(item){
  if(!item||!safeCandidateUrl(item.url))return null;
  if(item.byExtensionId||item.byExtensionName)return null;
  if(item.state==="complete"||item.state==="interrupted")return null;
  const m=String(item.mime||"").split(";")[0].toLowerCase().trim(),ext=extension(item.url),nameExt=filenameExtension(item.filename);
  if(playlists.has(ext)||playlists.has(nameExt)||/mpegurl|dash\+xml|smoothstreaming/.test(m))return null;
  // URLs sem extensao (ou com extensao neutra, ex. /download.php) usam o nome
  // sugerido pelo Content-Disposition/tentativa do navegador em item.filename.
  if(mediaTypes.has(m)||mediaExtensions.has(ext)||mediaExtensions.has(nameExt))return "media";
  if(downloadsExtensions.has(ext)||downloadsExtensions.has(nameExt)||mimeDownload.has(m))return "file";
  return null;
 }
 return Object.freeze({defaults,hostname,blocked,safeUrl,safeCandidateUrl,usableDownloadName,mediaKind,downloadKind});
})();
if(typeof module!=="undefined")module.exports=FluxCapture;

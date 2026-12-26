"use strict";
// Shared MV3-safe policy. No cookies, auth headers, request interception or silent cancellation.
const FluxCapture=(()=>{
 const defaults={enabled:true,excludedHosts:"",observeDownloads:true,observeMedia:true,autoCapture:true};
 const mediaTypes=new Set(["video/mp4","video/webm","video/ogg","audio/mpeg","audio/mp4","audio/ogg","audio/wav","audio/webm"]);
 const mediaExtensions=new Set(["mp4","m4v","webm","ogv","ogg","mp3","m4a","aac","wav","flac","opus"]);
 const downloadsExtensions=new Set("3gp 7z aac ace aif apk arj asf avi bin bz2 doc docx epub exe flac gz gzip img iso jpeg jpg jxl lzh m4a m4v mkv mov mp3 mp4 mpa mpe mpeg mpg msi msu ogg ogv pdf plj png pps ppt pptx qt r0* r1* ra rar rm rmvb sea sit sitx tar tif tiff wav webm webp wma wmv xls xlsx xz z zip".split(" "));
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
  if(typeof value!=="string"||new TextEncoder().encode(value).length>8192||value.trim()!==value||/[\u0000-\u001f\u007f-\u009f\\]/.test(value))return false;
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
 function minimumSizeAllows(totalBytes,minimumMb){
  if(totalBytes===undefined||totalBytes===null||totalBytes==="")return true;
  const size=Number(totalBytes),minimum=Number(minimumMb||0)*1000000;
  return !Number.isFinite(size)||size<0||size>=minimum;
 }
 function normalizeExtensionList(value){
  const list=(Array.isArray(value)?value:String(value||"").split(/[\s,;]+/)).map(x=>String(x).trim().replace(/^\./,"").toLowerCase()).filter(Boolean);
  return list.length<=128&&list.every(x=>/^[a-z0-9]{1,16}$/.test(x))?[...new Set(list)]:null;
 }
 function mergeLegacyRules(rules,legacy={}){
  const result={...rules};
  const hosts=String(legacy.excludedHosts||"").split(/[\s,;]+/).map(x=>x.trim().replace(/^\*\./,"").toLowerCase()).filter(Boolean);
  result.excluded_hosts=[...new Set([...(rules.excluded_hosts||[]),...hosts])];
  result.auto_capture=rules.auto_capture!==false&&legacy.autoCapture!==false;
  result.capture_files=rules.capture_files!==false&&legacy.observeDownloads!==false;
  result.capture_media=rules.capture_media!==false&&legacy.observeMedia!==false;
  return result;
 }
 function validateAddressPattern(pattern){
  if(typeof pattern!=="string"||new TextEncoder().encode(pattern).length>8192||/[\s\\\u0000-\u001f\u007f-\u009f]/u.test(pattern))return false;
  const match=/^https?:\/\/([^/?#]+)/.exec(pattern);
  if(!match||match[1].includes("@")||!/[a-z0-9]/i.test(match[1]))return false;
  try{const u=new URL(pattern.replaceAll("*","x"));return !!u.hostname&&!u.username&&!u.password}catch{return false}
 }
 function addressPatternMatches(pattern,value){
  if(typeof pattern!=="string"||pattern.length>8192||value.length>8192)return false;
  const parts=pattern.split("*");
  if(parts.length===1)return pattern===value;
  const first=parts.shift(),last=parts.pop();
  if(!value.startsWith(first)||!value.endsWith(last)||value.length<first.length+last.length)return false;
  let remaining=value.slice(first.length,value.length-last.length);
  for(const part of parts){if(!part)continue;const index=remaining.indexOf(part);if(index<0)return false;remaining=remaining.slice(index+part.length)}
  return true;
 }
 function excludedByRules(value,rules={}){
  if(!safeUrl(value))return true;
  const u=new URL(value),host=u.hostname.toLowerCase().replace(/\.$/,"");
  if((rules.excluded_hosts||[]).some(x=>x.startsWith("*.")?host.endsWith("."+x.slice(2)):host===x||host.endsWith("."+x)))return true;
  if((rules.excluded_url_patterns||[]).some(x=>addressPatternMatches(x,value)))return true;
  const ext=extension(value);
  return !!ext&&(rules.excluded_extensions||[]).some(x=>x.toLowerCase()===ext);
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
 function mediaKind(url,mime,filename,rules={}){
  if(!safeUrl(url))return null;
  const m=String(mime||"").split(";")[0].trim().toLowerCase(),ext=extension(url),nameExt=filenameExtension(filename);
  const media=new Set(Array.isArray(rules.media_extensions)?rules.media_extensions:mediaExtensions);
  // HLS/DASH manifests and DRM are not direct files supported by the current HTTP engine.
  if(playlists.has(ext)||playlists.has(nameExt)||/mpegurl|dash\+xml|smoothstreaming/.test(m))return null;
  if(mediaTypes.has(m)||media.has(ext)||media.has(nameExt))return "media";
  return null;
 }
 function downloadKind(item,rules={}){
  if(!item||!safeCandidateUrl(item.url))return null;
  if(item.byExtensionId||item.byExtensionName)return null;
  if(item.state==="complete"||item.state==="interrupted")return null;
  const m=String(item.mime||"").split(";")[0].toLowerCase().trim(),ext=extension(item.url),nameExt=filenameExtension(item.filename);
  const media=new Set(Array.isArray(rules.media_extensions)?rules.media_extensions:mediaExtensions);
  const files=new Set(Array.isArray(rules.file_extensions)?rules.file_extensions:downloadsExtensions);
  if(playlists.has(ext)||playlists.has(nameExt)||/mpegurl|dash\+xml|smoothstreaming/.test(m))return null;
  // URLs sem extensao (ou com extensao neutra, ex. /download.php) usam o nome
  // sugerido pelo Content-Disposition/tentativa do navegador em item.filename.
  if(media.has(ext)||media.has(nameExt))return "media";
  if([ext,nameExt].some(value=>value&&(files.has(value)||((value.startsWith("r0")&&files.has("r0*"))||(value.startsWith("r1")&&files.has("r1*"))))))return "file";
  if(!ext&&!nameExt&&mediaTypes.has(m))return "media";
  if(!ext&&!nameExt&&mimeDownload.has(m))return "file";
  return null;
 }
 return Object.freeze({defaults,hostname,blocked,validateAddressPattern,addressPatternMatches,excludedByRules,minimumSizeAllows,normalizeExtensionList,mergeLegacyRules,safeUrl,safeCandidateUrl,usableDownloadName,mediaKind,downloadKind});
})();
if(typeof module!=="undefined")module.exports=FluxCapture;

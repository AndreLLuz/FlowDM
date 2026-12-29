"use strict";
registerExtensionEvent(chrome.runtime?.onMessage,(message,sender,reply)=>{
 if(sender.id!==chrome.runtime.id||!message||typeof message!=="object"||Array.isArray(message))return false;
 if(message.type==="panelSettings" || message.type==="panelDownload"){
  if(!sender.tab || !FluxCapture.safeUrl(sender.url))return false;
  (async()=>{
   const config=await state();
   const prefs=await sendToHost({version:1,type:"getUiPreferences"});
   const rules=await loadCaptureRules();
   if(!config.enabled || !prefs?.ok || !prefs.panels || FluxCapture.excludedByRules(sender.url,rules))return {ok:false};
   if(message.type==="panelSettings")return {ok:true,prefs:prefs.panels,rules};
   const links=message.kind==="links";
   const candidate=FlowPanel.direct(message.url);
   if(!candidate || !FlowPanel.allowedPage(sender.url,prefs.panels,links) || FluxCapture.excludedByRules(candidate.url,rules))return {ok:false};
   if(links ? !prefs.panels.links_enabled : (!prefs.panels.media_enabled || !FlowPanel.formats.has(candidate.ext) || !prefs.panels.formats.toLowerCase().split(/\s+/).includes(candidate.ext)))return {ok:false};
   return sendUrl(candidate.url);
  })().then(reply).catch(()=>reply({ok:false}));
  return true;
 }
 if(message.type==="specialKeyPressed"){
  if(Object.keys(message).some(key=>!["type","key"].includes(key))||!["Alt","Shift","Ctrl","Del","Ins"].includes(message.key)||!sender.tab||!Number.isInteger(sender.tab.id))return false;
  loadSpecialKeySettings(true).then(reply).catch(()=>reply({enabled:false,keys:[],force_enabled:false,force_keys:[]}));return true;
 }
 if(message.type==="specialKeyClick"){
  const allowedKeys=["Alt","Shift","Ctrl","Del","Ins"];
  if(Object.keys(message).some(key=>!["type","url","keys","button"].includes(key))||!FluxCapture.safeUrl(message.url)||!Array.isArray(message.keys)||message.keys.length<1||message.keys.length>5||message.keys.some(key=>!allowedKeys.includes(key))||![0,2].includes(message.button)||!sender.tab||!Number.isInteger(sender.tab.id))return false;
  (async()=>{
   const settings=await loadSpecialKeySettings();
   const prevent=settings?.enabled===true&&message.keys.some(key=>settings.keys.includes(key));
   const force=settings?.force_enabled===true&&message.keys.some(key=>settings.force_keys.includes(key));
   if(prevent){
    if(message.button===0){specialClickIntents.set(message.url,{mode:"prevent",seen:Date.now()});pruneSpecialIntents();}
    return {ok:true,mode:"prevent"};
   }
   if(!force)return {ok:false};
   if(message.button!==(settings.force_right_click?2:0))return {ok:false};
   // Inline PDFs never generate a downloads event. An explicit forced click
   // on a known file goes directly to the same manual confirmation as the menu.
   const candidate={url:message.url};
   if(forceAllowed(candidate,settings.force_downloads_only)&&
      (message.button===2||!settings.force_downloads_only||automaticKind(candidate,{}))){
    const response=await sendUrl(message.url,undefined,false,true);
    if(response.ok)return {...response,mode:"force",handled:true};
    if(message.button===2)return response;
   }
   if(message.button===2)return {ok:false};
   specialClickIntents.set(message.url,{mode:"force",forceDownloadsOnly:settings.force_downloads_only,seen:Date.now()});pruneSpecialIntents();
   return {ok:true,mode:"force"};
  })().then(reply).catch(()=>reply({ok:false}));
  return true;
 }
 const fields={hello:[],download:["url"],capture:["url","mime"],listCaptures:[],clearCaptures:[],getCaptureRules:[],saveCaptureRules:["rules","expected"],getUiPreferences:[],saveUiPreferences:["context_download_link"]};
 if(!Object.hasOwn(fields,message.type)||Object.keys(message).some(key=>key!=="type"&&!fields[message.type].includes(key)))return false;
 if(["download","capture"].includes(message.type)&&!FluxCapture.safeUrl(message.url))return false;
 if(message.mime!==undefined&&typeof message.mime!=="string")return false;
 (async()=>{
  try{
   if(message.type==="hello")return await sendToHost({version:1,type:"hello"});
   if(message.type==="getCaptureRules")return {ok:true,rules:await loadCaptureRules()};
   if(message.type==="saveCaptureRules")return {ok:true,rules:await saveCaptureRules(message.rules,message.expected)};
   if(message.type==="getUiPreferences"){const p=await sendToHost({version:1,...message});return p?.ok===true?p:{ok:false,error:p?.error||"Preferências de navegador indisponíveis"};}
   if(message.type==="saveUiPreferences"){const p=await sendToHost({version:1,...message});if(p?.ok===true){uiPreferenceCache=null;await refreshBrowserUiPreferences();return p;}return p||{ok:false,error:"Não foi possível salvar preferências do navegador"};}
   if(message.type==="download")return await sendUrl(message.url);
   if(message.type==="listCaptures"){
    const entries=(await (globalThis.browser || chrome).storage.local.get({captureHistory:[]})).captureHistory;
    const safe=Array.isArray(entries)?entries.filter(x=>x&&FluxCapture.safeCandidateUrl(x.url)).slice(0,LIMIT):[];
    if(!Array.isArray(entries)||safe.length!==entries.length)await (globalThis.browser || chrome).storage.local.set({captureHistory:safe});
    return {ok:true,entries:safe};
   }
   if(message.type==="clearCaptures"){
    await (globalThis.browser || chrome).storage.local.set({captureHistory:[]});return {ok:true};
   }
   if(message.type==="capture"){
    // Candidates are submitted explicitly by the extension popup, never by arbitrary webpages.
    const rules=await loadCaptureRules();
    const kind=FluxCapture.mediaKind(message.url,message.mime,undefined,rules);
    if(!kind)return {ok:false,error:"Não é uma URL de mídia direta suportada"};
    const accepted=await record({url:message.url,kind,source:"page"});
    return {ok:accepted,error:accepted?undefined:"Detecção de mídia desativada ou domínio excluído"};
   }
  }catch(e){
  return {ok:false,error:e.message}}
 })().then(reply).catch(e=>reply({ok:false,error:e.message}));
 return true;
});

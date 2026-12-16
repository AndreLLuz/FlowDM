const fs=require('fs'),path=require('path');
const root=path.resolve(__dirname,'..'),dir=path.join(root,'browser-extension');
const read=f=>fs.readFileSync(path.join(dir,f),'utf8');
const write=(f,s)=>fs.writeFileSync(path.join(dir,f),s);
const m=JSON.parse(read('manifest.json'));delete m.action.default_popup;
m.options_ui={page:'popup.html',open_in_tab:true};
m.action.default_title='FluxoDM: ativo — clique para desativar';
write('manifest.json',JSON.stringify(m,null,2)+'\n');
for(const f of ['capture.js','popup.js']){
 let s=read(f).replace('observeDownloads:false,observeMedia:false','observeDownloads:true,observeMedia:true,autoCapture:true');
 if(f==='popup.js'){
 s=s.replace('["enabled","observeDownloads","observeMedia"]','["enabled","observeDownloads","observeMedia","autoCapture"]');
 s=s.replace('enabled:$("enabled").checked,','enabled:$("enabled").checked,autoCapture:$("autoCapture").checked,');
 }
 write(f,s);
}
let html=read('popup.html');
html=html.replace('<h1 id="app-title">FluxoDM</h1>','<h1 id="app-title">FluxoDM</h1>\n<label><input type="checkbox" id="autoCapture"> Capturar downloads automaticamente no FluxoDM</label>');
const a=html.indexOf('<small>Observa'),b=html.indexOf('</small>',a);
if(a>=0&&b>a)html=html.slice(0,a)+'<small>O ícone da barra ativa ou desativa a integração. Downloads compatíveis abrem a confirmação no FluxoDM; se a conexão falhar, continuam no navegador. A busca de mídia nesta página é manual. Não suporta DRM ou transmissões HLS/DASH.</small>'+html.slice(b+8);
write('popup.html',html);
let bg=read('background.js');
bg=bg.replace('chrome.contextMenus.removeAll(()=>chrome.contextMenus.create({id:MENU,title:"Baixar com FluxoDM",contexts:["link"]}));',
'chrome.contextMenus.removeAll(()=>{chrome.contextMenus.create({id:MENU,title:"Baixar com FluxoDM",contexts:["link"]});chrome.contextMenus.create({id:"fluxodm-options",title:"Opções e diagnóstico",contexts:["action"]});});\n refreshAction();');
bg=bg.replace(' if(info.menuItemId!==MENU||!info.linkUrl)return;',' if(info.menuItemId==="fluxodm-options"){await chrome.runtime.openOptionsPage();return;}\n if(info.menuItemId!==MENU||!info.linkUrl)return;');
const start=bg.indexOf('// Read-only observation');
const end=bg.indexOf('chrome.runtime.onMessage.addListener',start);
if(start<0||end<start)throw Error('capture anchor missing');
bg=bg.slice(0,start)+`
const inFlight=new Set();
function automaticKind(item){
 if(!item||!FluxCapture.safeUrl(item.url))return null;
 const clean=new URL(item.url);clean.search="";clean.hash="";
 return FluxCapture.downloadKind({...item,url:clean.href});
}
async function automaticDownload(item){
 const cfg=await state(),kind=automaticKind(item);
 if(!cfg.enabled||!cfg.autoCapture||!kind||FluxCapture.blocked(FluxCapture.hostname(item.url),cfg.excludedHosts))return false;
 if((kind==="media"&&!cfg.observeMedia)||(kind==="file"&&!cfg.observeDownloads))return false;
 if(!Number.isInteger(item.id)||inFlight.has(item.id))return false;
 inFlight.add(item.id);
 let paused=false,handedOff=false;
 try{
  await chrome.downloads.pause(item.id);paused=true;
  const current=await chrome.downloads.search({id:item.id});
  if(current.length!==1||current[0].state!=="in_progress"||!current[0].paused)return false;
  const response=await sendUrl(item.finalUrl&&FluxCapture.safeUrl(item.finalUrl)?item.finalUrl:item.url);
  if(!response.ok)throw Error(response.error||"FluxoDM não aceitou o download");
  await chrome.downloads.cancel(item.id);handedOff=true;
  await chrome.storage.session.set({lastResult:{ok:true,status:"Download enviado ao FluxoDM"}});
  await refreshAction();
  return true;
 }catch(e){
  await chrome.storage.session.set({lastResult:{ok:false,error:e.message}});
  await chrome.action.setBadgeText({text:"!"});
  await chrome.action.setTitle({title:"FluxoDM: conexão indisponível. O download continua no navegador. Botão direito para diagnóstico."});
  return false;
 }finally{
  if(paused&&!handedOff){try{await chrome.downloads.resume(item.id)}catch(_){}}
  inFlight.delete(item.id);
 }
}
chrome.downloads.onCreated.addListener(async item=>{
 try{
  if(await automaticDownload(item))return;
  const kind=FluxCapture.downloadKind(item);if(kind)await record({url:item.url,kind,source:"download"});
 }catch(_){}
});
async function refreshAction(){
 const cfg=await state();
 await chrome.action.setBadgeText({text:cfg.enabled?"":"OFF"});
 await chrome.action.setBadgeBackgroundColor({color:"#707070"});
 await chrome.action.setTitle({title:cfg.enabled?"FluxoDM: ativo — clique para desativar":"FluxoDM: desativado — clique para ativar"});
}
let toggleQueue=Promise.resolve();
chrome.action.onClicked.addListener(()=>{
 toggleQueue=toggleQueue.then(async()=>{const cfg=await state();await chrome.storage.local.set({enabled:!cfg.enabled});await refreshAction()}).catch(()=>{});
 return toggleQueue;
});
chrome.runtime.onStartup.addListener(refreshAction);
chrome.storage.onChanged.addListener((changes,area)=>{if(area==="local"&&changes.enabled)refreshAction()});
refreshAction().catch(()=>{});
`+bg.slice(end);
write('background.js',bg);
console.log('Simplified action and automatic handoff implemented');

// FluxoDM 0.1.2: contrato de onDeterminingFilename, suggest() e classificacao por item.filename.
"use strict";
const fs=require("fs"),path=require("path"),vm=require("vm"),assert=require("assert").strict;
const dir=path.resolve(__dirname,"../../browser-extension");
const policy=require(path.join(dir,"capture.js"));

// 4) URLs sem extensao explicita: usa tambem item.filename.
assert.equal(policy.downloadKind({url:"https://site.test/get-file",filename:"relatorio.pdf",mime:"application/x-unknown",state:"in_progress"}),"file");
assert.equal(policy.downloadKind({url:"https://site.test/get-file",filename:"video.mp4",mime:"application/x-unknown",state:"in_progress"}),"media");
assert.equal(policy.downloadKind({url:"https://site.test/download.php",filename:"C:\\Users\\x\\documento.pdf",mime:"application/x-unknown",state:"in_progress"}),"file");
assert.equal(policy.downloadKind({url:"https://site.test/get-file",filename:"playlist.m3u8",mime:"application/octet-stream",state:"in_progress"}),null);
assert.equal(policy.downloadKind({url:"https://site.test/get-file",filename:"stream.mpd",mime:"application/x-unknown",state:"in_progress"}),null);
assert.equal(policy.downloadKind({url:"https://site.test/get-file",filename:"arquivo.bin",mime:"application/x-unknown",state:"in_progress"}),null);
assert.equal(policy.downloadKind({url:"https://site.test/arquivo.pdf",filename:"",mime:"application/x-unknown",state:"in_progress"}),"file");
assert.equal(policy.mediaKind("https://site.test/get-file","", "clip.mp4"),"media");
assert.equal(policy.mediaKind("https://site.test/get-file","", "clip.bin"),null);

let prefs={},session={},createdListener,determiningListener,native=[],paused=[],resumed=[],cancelled=[],reply={ok:true},current=true,pauseError=false;
const chrome={
 runtime:{id:"test",lastError:null,onInstalled:{addListener:f=>{}},onStartup:{addListener:f=>{}},onMessage:{addListener:f=>{}},openOptionsPage:async()=>{},sendNativeMessage:(host,payload,cb)=>{native.push(payload);setTimeout(()=>cb(reply),5)}},
 action:{onClicked:{addListener:f=>{}},setBadgeText:async()=>{},setBadgeBackgroundColor:async()=>{},setTitle:async()=>{}},
 storage:{local:{get:async d=>({...d,...prefs}),set:async o=>Object.assign(prefs,o)},session:{set:async o=>Object.assign(session,o)},onChanged:{addListener:()=>{}}},
 contextMenus:{removeAll:cb=>cb(),create:()=>{},onClicked:{addListener:()=>{}}},
 downloads:{
  onCreated:{addListener:f=>{createdListener=f}},
  onDeterminingFilename:{addListener:f=>{determiningListener=f}},
  pause:(id,callback)=>{if(pauseError){chrome.runtime.lastError={message:"Download must be in progress"};callback();chrome.runtime.lastError=null;return}paused.push(id);callback()},
  search:async()=>current?[{state:"in_progress",paused:true}]:[],
  cancel:(id,callback)=>{cancelled.push(id);callback()},
  resume:(id,callback)=>{resumed.push(id);callback()}
 }
};
const ctx=vm.createContext({chrome,URL,Promise,Set,Number,Error,TextEncoder,console,setTimeout,clearTimeout});
ctx.importScripts=f=>vm.runInContext(fs.readFileSync(path.join(dir,f),"utf8"),ctx);
vm.runInContext(fs.readFileSync(path.join(dir,"background.js"),"utf8"),ctx);
const wait=t=>new Promise(r=>setTimeout(r,t));
function suggestSpy(){const calls=[];const fn=(arg)=>{calls.push(arg);fn.count++};fn.count=0;fn.calls=calls;return fn}
const base={state:"in_progress",mime:"application/octet-stream"};
(async()=>{
 assert.equal(typeof createdListener,"function");
 assert.equal(typeof determiningListener,"function");

 // Captura normal: onCreated chega antes de onDeterminingFilename, como observado no Brave.
 const a={...base,id:1,url:"https://test.example/Windows.iso?token=private"};
 const sa=suggestSpy();
 createdListener(a);
 assert.equal(determiningListener(a,sa),true,"listener deve retornar true para suggest assincrono");
 await wait(80);
 assert.equal(sa.count,1,"suggest exatamente uma vez");assert.equal(sa.calls[0],undefined,"suggest sem sobrescrever o nome");
 assert.equal(native.length,1);assert.equal(native[0].url,a.url);
 assert.deepEqual(paused,[1]);assert.deepEqual(cancelled,[1]);
 assert(!JSON.stringify(prefs).includes("private"),"URL assinada nao persistida");
 await wait(350);
 assert.equal(prefs.captureHistory?.length||0,0,"download capturado nao entra na lista de observacao");
 assert.equal(native.length,1,"sem tratamento duplicado");

 // Falha do host: retoma no navegador, sugere o nome e registra uma unica observacao.
 reply={ok:false,error:"host unavailable"};current=true;
 const b={...base,id:2,url:"https://test.example/arquivo.pdf"};
 const sb=suggestSpy();createdListener(b);determiningListener(b,sb);
 await wait(80);
 assert(sb.count===1,"suggest em falha");assert(resumed.includes(2));assert(!cancelled.includes(2));
 assert.equal(native.length,2);
 assert.equal(prefs.captureHistory?.length,1,"observacao registrada uma vez");assert.equal(prefs.captureHistory[0].url,b.url);
 await wait(350);
 assert.equal(prefs.captureHistory.length,1,"onCreated nao duplica observacao");

 // Desligado e dominio excluido: nao pausa, nao envia, informa o nome.
 reply={ok:true};prefs.enabled=false;prefs.captureHistory=[];
 const c={...base,id:3,url:"https://test.example/desligado.zip"};
 const sc=suggestSpy();createdListener(c);determiningListener(c,sc);await wait(60);
 assert(!paused.includes(3));assert.equal(sc.count,1);assert.equal(native.length,2);
 await wait(300);assert.equal(prefs.captureHistory.length,0);
 prefs.enabled=true;prefs.excludedHosts="test.example";
 const sc2=suggestSpy();determiningListener({...base,id:4,url:"https://test.example/excluido.zip"},sc2);await wait(60);
 assert.equal(sc2.count,1);assert(!paused.includes(4));
 prefs.excludedHosts="";

 // Corrida com conclusao: pausa nao confirma estado pausado, retoma e sugere.
 current=false;const sc3=suggestSpy();determiningListener({...base,id:5,url:"https://test.example/rapido.pdf"},sc3);await wait(60);
 assert(resumed.includes(5));assert(sb.count===1);assert.equal(sc3.count,1);
 current=true;

 // Playlist nao e capturada, mas suggest e chamado.
 const sc4=suggestSpy();determiningListener({...base,id:6,url:"https://test.example/live.m3u8",mime:"application/octet-stream"},sc4);await wait(60);
 assert(!paused.includes(6));assert.equal(sc4.count,1);

 // Evento duplicado para o mesmo id e item invalido.
 const before=native.length;const sc5=suggestSpy();determiningListener({...base,id:7,url:"https://test.example/setimo.pdf"},sc5);determiningListener({...base,id:7,url:"https://test.example/setimo.pdf"},sc5);await wait(60);
 assert.equal(native.length,before+1);assert.equal(sc5.count,2,"cada evento recebe um suggest");
 const sc6=suggestSpy();assert.equal(determiningListener(null,sc6),true);assert.equal(sc6.count,1,"suggest em item invalido");

 // Dois downloads simultaneos e isolamento por id.
 reply={ok:true};const sc7=suggestSpy(),sc8=suggestSpy();
 determiningListener({...base,id:8,url:"https://test.example/a.pdf"},sc7);
 determiningListener({...base,id:9,url:"https://test.example/b.pdf"},sc8);
 await wait(80);
 assert(sc7.count===1&&sc8.count===1);assert(paused.includes(8)&&paused.includes(9));assert(cancelled.includes(8)&&cancelled.includes(9));

 // Preserve the filename across a redirect to an opaque asset URL.
 const named={...base,id:21,url:"https://test.example/7z2606-x64.exe",finalUrl:"https://assets.example/opaque-id?signature=x",filename:"C:\\Downloads\\7z2606-x64.exe"};
 const sn=suggestSpy();determiningListener(named,sn);await wait(300);
 assert.equal(native.at(-1).filename,"7z2606-x64.exe");
 assert.equal(native.at(-1).url,named.finalUrl);assert.equal(sn.count,1);

 // Sem a API nova (navegador antigo), o caminho legado continua funcional.
 let legacyCreated;let legacyNative=0;
 const legacyChrome={
  ...chrome,
  runtime:{...chrome.runtime,sendNativeMessage:(h,p,cb)=>{legacyNative++;cb({ok:true})}},
  downloads:{onCreated:{addListener:f=>{legacyCreated=f}},pause:(_id,callback)=>callback(),search:async()=>[{state:"in_progress",paused:true}],cancel:(_id,callback)=>callback(),resume:(_id,callback)=>callback()}
 };
 const legacy=vm.createContext({chrome:legacyChrome,URL,Promise,Set,Number,Error,TextEncoder,console,setTimeout,clearTimeout});
 legacy.importScripts=f=>vm.runInContext(fs.readFileSync(path.join(dir,f),"utf8"),legacy);
 vm.runInContext(fs.readFileSync(path.join(dir,"background.js"),"utf8"),legacy);
 await legacyCreated({...base,id:10,url:"https://test.example/legado.pdf"});
 assert.equal(legacyNative,1,"fallback legado sem onDeterminingFilename");

 console.log("DETERMINING_FILENAME_TESTS=PASS: suggest em todos os caminhos, captura unica, falha retoma, concorrencia, fallback e item.filename");
})().catch(e=>{console.error(e);process.exitCode=1});


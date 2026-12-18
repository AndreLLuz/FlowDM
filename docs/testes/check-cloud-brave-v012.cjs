// Matriz E2E Brave 0.1.2: extensao e app novos, perfis isolados, override temporario de HKCU coordenado
// por cloud-registry-v012.ps1 (backup + restauracao verificada). Nao usa Browser.setDownloadBehavior.
"use strict";
const {spawn,spawnSync}=require("child_process");
const fs=require("fs"),path=require("path"),http=require("http"),crypto=require("crypto"),assert=require("assert").strict;

const root=path.resolve(__dirname,"../..");
const ext=path.join(root,"browser-extension");
const release=process.env.FLUXODM_TEST_RELEASE?path.resolve(process.env.FLUXODM_TEST_RELEASE):path.join(root,"target","dpi-fix-v012","release");
const cloud=process.env.FLUXODM_CLOUD_TEST_ROOT?path.resolve(process.env.FLUXODM_CLOUD_TEST_ROOT):path.join(root,"target","cloud-v012");
const base=path.join(cloud,"e2e");
const bin=path.join(cloud,"bin");
const winHelpExe=path.join(bin,"WinHelp.exe");
const regScript=path.join(__dirname,"cloud-registry-v012.ps1");
const backupDir=path.join(cloud,"registry-backup");
const backupState=path.join(backupDir,"state.json");
const restoreVerification=path.join(cloud,"registry-backup","restore-verification.json");
const winHelpSource=path.join(__dirname,"cloud-win-help-v012.cs");
const csc=path.join(process.env.WINDIR||"C:\\Windows","Microsoft.NET","Framework64","v4.0.30319","csc.exe");
const brave="C:/Program Files/BraveSoftware/Brave-Browser/Application/brave.exe";
const EXT_ID="hoijmklneijgogldgnhekipgponlhpph";
const port=19997, originBase="http://127.0.0.1:"+port;
const wait=ms=>new Promise(r=>setTimeout(r,ms));
const sha=b=>crypto.createHash("sha256").update(b).digest("hex");
const shaFile=f=>sha(fs.readFileSync(f));

// Payloads deterministicos: ISO sintetico de 16 MiB servido em URL sem extensao.
const big=Buffer.alloc(16*1024*1024); for(let i=0;i<big.length;i++) big[i]=(i*31+7)&255;
const simA=Buffer.alloc(1024*1024+123); for(let i=0;i<simA.length;i++) simA[i]=(i*17+3)&255;
const simB=Buffer.alloc(768*1024+77); for(let i=0;i<simB.length;i++) simB[i]=(i*13+9)&255;
const pdf=Buffer.concat([Buffer.from("%PDF-1.4\n"),Buffer.alloc(70000,42)]);
const fallbackPdf=Buffer.concat([Buffer.from("%PDF-1.4\n"),Buffer.alloc(71000,43)]);
const routes={
 "/baixar/iso":{data:big,name:"windows-cloud-16mb.iso",type:"application/x-iso9660-image"},
 "/baixar/sim-a":{data:simA,name:"sim-a.iso",type:"application/x-iso9660-image"},
 "/baixar/sim-b":{data:simB,name:"sim-b.iso",type:"application/x-iso9660-image"},
 "/baixar/arquivo":{data:pdf,name:"arquivo-cloud.pdf",type:"application/pdf"},
 "/baixar/ocupado":{data:pdf,name:"ocupado.pdf",type:"application/pdf"},
 "/baixar/fallback":{data:fallbackPdf,name:"fallback-cloud.pdf",type:"application/pdf"}
};
const hashes={ "/baixar/iso":sha(big),"/baixar/sim-a":sha(simA),"/baixar/sim-b":sha(simB),"/baixar/arquivo":sha(pdf),"/baixar/fallback":sha(fallbackPdf) };

const manifest=(name,exe)=>JSON.stringify({name:"br.com.fluxodm.bridge",description:"FluxoDM 0.1.2 - teste isolado Cloud",path:exe,type:"stdio",allowed_origins:["chrome-extension://"+EXT_ID+"/"]},null,2);
let hostMainManifest,hostTimeoutManifest,hostBadManifest,hostCrashManifest,missingManifest;
const logsDir=path.join(base,"logs");
const reportFile=path.join(base,"report.json");
const registryOpsFile=path.join(cloud,"registry-backup","operations.log");
const allRecords=[];

function ensureDir(d){fs.mkdirSync(d,{recursive:true});}
function compile(out,source,target="exe"){
 const src=out+".src.cs"; fs.writeFileSync(src,source);
 const r=spawnSync(csc,["/nologo","/target:"+target,"/out:"+out,src],{encoding:"utf8"});
 if(r.status!==0||!fs.existsSync(out)) throw Error("csc falhou para "+out+": "+(r.stdout||"")+(r.stderr||""));
}
function ensureTools(){
 const only=(process.env.CLOUD_CASES||"").split(",").map(x=>x.trim()).filter(Boolean);
 const wants=id=>!only.length||only.includes(id);
 for(const d of [bin,base,logsDir,path.join(base,"host-main")])ensureDir(d);
 if(wants("timeout"))ensureDir(path.join(base,"host-timeout"));
 if(wants("host-invalid"))ensureDir(path.join(base,"fake-bad"));
 if(wants("host-crash"))ensureDir(path.join(base,"fake-crash"));
 // Os casos host-missing e cancel-confirm precisam apenas do auxiliar WinHelp.
 let r=spawnSync(csc,["/nologo","/target:exe","/out:"+winHelpExe,winHelpSource],{encoding:"utf8"});
 if(r.status!==0||!fs.existsSync(winHelpExe)) throw Error("Falha ao compilar WinHelp: "+(r.stdout||"")+(r.stderr||""));
 for(const f of ["fluxodm.exe","fluxodm-native-host.exe"]){
  if(!fs.existsSync(path.join(release,f))) throw Error("Build canônico ausente: "+path.join(release,f));
 }
 fs.copyFileSync(path.join(release,"fluxodm.exe"),path.join(base,"host-main","fluxodm.exe"));
 fs.copyFileSync(path.join(release,"fluxodm-native-host.exe"),path.join(base,"host-main","fluxodm-native-host.exe"));
 hostMainManifest=path.join(base,"host-main","native-host.json");
 missingManifest=path.join(base,"missing-host","native-host.json");
 fs.writeFileSync(hostMainManifest,manifest("FluxoDM teste principal",path.join(base,"host-main","fluxodm-native-host.exe")));
 fs.mkdirSync(path.dirname(missingManifest),{recursive:true});
 if(wants("timeout")){
  fs.copyFileSync(path.join(release,"fluxodm-native-host.exe"),path.join(base,"host-timeout","fluxodm-native-host.exe"));
  hostTimeoutManifest=path.join(base,"host-timeout","native-host.json");
  fs.writeFileSync(hostTimeoutManifest,manifest("FluxoDM teste timeout",path.join(base,"host-timeout","fluxodm-native-host.exe")));
  compile(path.join(base,"host-timeout","fluxodm.exe"),"class P{static void Main(){System.Threading.Thread.Sleep(60000);}}","winexe");
 }
 if(wants("host-invalid")){
  hostBadManifest=path.join(base,"fake-bad","native-host.json");
  const badExe=path.join(base,"fake-bad","bad-host.exe");
  compile(badExe,`using System;using System.IO;using System.Text;
class P{static void Main(){var i=Console.OpenStandardInput();var o=Console.OpenStandardOutput();var h=new byte[4];if(i.Read(h,0,4)!=4)return;int n=BitConverter.ToInt32(h,0);var b=new byte[n];int off=0;while(off<n){int r=i.Read(b,off,n-off);if(r<=0)return;off+=r;}var msg=Encoding.UTF8.GetBytes("not-json!");o.Write(BitConverter.GetBytes((uint)msg.Length),0,4);o.Write(msg,0,msg.Length);o.Flush();}}`);
  fs.writeFileSync(hostBadManifest,manifest("FluxoDM teste resposta invalida",badExe));
 }
 if(wants("host-crash")){
  hostCrashManifest=path.join(base,"fake-crash","native-host.json");
  const crashExe=path.join(base,"fake-crash","crash-host.exe");
  compile(crashExe,`using System;
class P{static void Main(){var i=Console.OpenStandardInput();var h=new byte[4];if(i.Read(h,0,4)!=4)return;int n=BitConverter.ToInt32(h,0);var b=new byte[n];int off=0;while(off<n){int r=i.Read(b,off,n-off);if(r<=0)return;off+=r;}Environment.Exit(1);}}`);
  fs.writeFileSync(hostCrashManifest,manifest("FluxoDM teste host encerrado",crashExe));
 }
}

function regOp(args){
 const r=spawnSync("powershell.exe",["-NoProfile","-ExecutionPolicy","Bypass","-File",regScript,...args,"-BackupDir",backupDir],{encoding:"utf8"});
 const out=((r.stdout||"")+(r.stderr||"")).trim();
 fs.appendFileSync(registryOpsFile,`[${new Date().toISOString()}] ${args.join(" ")} exit=${r.status}\n${out}\n`);
 if(r.status!==0) throw Error("Operacao de Registro falhou ("+args.join(" ")+"): "+out);
 return out;
}
let currentRegistryValue="__unknown__";
function useRegistry(value){
 if(currentRegistryValue===value) return;
 if(currentRegistryValue==="__unknown__"||currentRegistryValue!==null){
  regOp(["-Action","Restore"]);
  regOp(["-Action","Verify"]);
  currentRegistryValue=null;
 }
 if(value===null) return;
 regOp(["-Action","SetValue","-Value",value]);
 currentRegistryValue=value;
}
function finalRestore(){
 const r=regOp(["-Action","Restore"]);
 const v=regOp(["-Action","Verify"]);
 currentRegistryValue=null;
 return {restore:r,verify:v};
}

function winHelp(args,opts={}){
 const r=spawnSync(winHelpExe,args,{encoding:"utf8",env:{...process.env,CLOUD_TEST_PORT:String(port)}});
 if(r.status!==0&&!opts.allowFail) throw Error("WinHelp "+args[0]+" falhou: "+(r.stdout||"")+(r.stderr||""));
 return (r.stdout||"").trim();
}
function winState(){
 const txt=winHelp(["state"]);
 const line=txt.split(/\r?\n/).find(x=>x.startsWith("STATE|"));
 if(!line) throw Error("WinHelp state sem linha STATE: "+txt);
 const p=line.split("|");
 if(p.length<20) throw Error("WinHelp state truncado: "+line);
 return {
  fgHwnd:p[1],fgPid:p[2],fgClass:p[3],fgTitle:p[4],
  mainHwnd:p[5],mainPid:p[6],mainVisible:p[7]==="1",mainIconic:p[8]==="1",mainTitle:p[9],
  confirmHwnd:p[10],confirmPid:p[11],confirmVisible:p[12]==="1",confirmFg:p[13]==="1",confirmUrl:p[14],confirmDest:p[15],
  saveCount:Number(p[16]||0),saveTitles:p[17]||"",otherCount:Number(p[18]||0),otherTitles:p[19]||""
 };
}
function snap(st){return {fgPid:st.fgPid,fgTitle:st.fgTitle,mainHwnd:st.mainHwnd,mainPid:st.mainPid,mainVisible:st.mainVisible,mainIconic:st.mainIconic,mainTitle:st.mainTitle,confirmHwnd:st.confirmHwnd,confirmPid:st.confirmPid,confirmVisible:st.confirmVisible,confirmFg:st.confirmFg,confirmUrl:st.confirmUrl,confirmDest:st.confirmDest,saveCount:st.saveCount,saveTitles:st.saveTitles,otherCount:st.otherCount,otherTitles:st.otherTitles};}
async function waitFor(fn,timeout=10000,interval=120,label="condicao"){
 const end=Date.now()+timeout; let last;
 while(Date.now()<end){
  try{last=await fn(); if(last)return last;}catch(e){last=e;}
  await wait(interval);
 }
 throw Error("Timeout aguardando "+label+" (ultimo="+(last instanceof Error?last.message:JSON.stringify(last))+")");
}
function listFluxPaths(){
 const r=spawnSync("powershell.exe",["-NoProfile","-NonInteractive","-Command","Get-Process fluxodm -ErrorAction SilentlyContinue | ForEach-Object { $_.Path }"],{encoding:"utf8"});
 return (r.stdout||"").split(/\r?\n/).map(s=>s.trim()).filter(Boolean);
}
function killTestApps(){
 spawnSync("powershell.exe",["-NoProfile","-NonInteractive","-Command","$b=$env:CLOUD_BASE; Get-Process fluxodm -ErrorAction SilentlyContinue | Where-Object { $_.Path -and $_.Path.StartsWith($b,[StringComparison]::OrdinalIgnoreCase) } | ForEach-Object { try { $_.Kill() } catch {} }"],{encoding:"utf8",env:{...process.env,CLOUD_BASE:base}});
}
function testFluxPaths(){const b=base.toLowerCase();return listFluxPaths().filter(p=>p.toLowerCase().startsWith(b));}

const pdfPage='<!doctype html><meta charset="utf-8"><title>cloud</title><body>'+
 '<a id="iso" href="/baixar/iso">ISO</a> '+
 '<a id="sim-a" href="/baixar/sim-a">SIM-A</a> '+
 '<a id="sim-b" href="/baixar/sim-b">SIM-B</a> '+
 '<a id="arquivo" href="/baixar/arquivo">ARQUIVO</a> '+
 '<a id="fallback" href="/baixar/fallback">FALLBACK</a></body>';
function serveEntry(req,res,e){
 const data=e.data;
 const common={"Content-Type":e.type,"Content-Disposition":`attachment; filename="${e.name}"`,"Accept-Ranges":"bytes","ETag":`"cloud-${e.name}"`,"Cache-Control":"no-store"};
 let start=0,end=data.length-1,code=200;
 const m=/^bytes=(\d+)-(\d*)$/.exec(req.headers.range||"");
 if(m){start=+m[1]; if(m[2])end=Math.min(end,+m[2]); if(start>=data.length||end<start){res.writeHead(416,{"Content-Range":"bytes */"+data.length});res.end();return;} code=206; common["Content-Range"]=`bytes ${start}-${end}/${data.length}`;}
 const body=data.subarray(start,end+1);
 res.writeHead(code,{...common,"Content-Length":body.length});
 if(req.method==="HEAD"){res.end();return;}
 res.end(body);
}
function startServer(){
 const server=http.createServer((req,res)=>{
  if(req.method!=="GET"&&req.method!=="HEAD"){res.writeHead(405);res.end();return;}
  if(req.url==="/index.html"){const b=Buffer.from(pdfPage);res.writeHead(200,{"Content-Type":"text/html; charset=utf-8","Content-Length":b.length,"Cache-Control":"no-store"});res.end(req.method==="HEAD"?undefined:b);return;}
  const entry=routes[req.url];
  if(entry){serveEntry(req,res,entry);return;}
  res.writeHead(404);res.end();
 });
 return new Promise((resolve,reject)=>{server.once("error",reject);server.listen(port,"127.0.0.1",()=>resolve(server));});
}

class BraveSession{
 constructor(id,promptOn){
  this.id=id; this.promptOn=promptOn;
  this.dir=path.join(base,"cases",id);
  fs.rmSync(this.dir,{recursive:true,force:true});
  this.profile=path.join(this.dir,"profile"); this.save=path.join(this.dir,"save");
  this.user=path.join(this.dir,"user"); this.local=path.join(this.dir,"local"); this.roaming=path.join(this.dir,"roaming");
  for(const d of [path.join(this.profile,"Default"),this.save,path.join(this.user,"Downloads"),this.local,this.roaming])fs.mkdirSync(d,{recursive:true});
  const prefs={download:{prompt_for_download:promptOn,default_directory:this.save},savefile:{default_directory:this.save},profile:{default_content_setting_values:{automatic_downloads:1}}};
  fs.writeFileSync(path.join(this.profile,"Default","Preferences"),JSON.stringify(prefs));
  this.closed=false; this.pending=new Map(); this.targetOf=new Map(); this.seq=0; this.buf="";
 }
 async start(){
  const env={...process.env,USERPROFILE:this.user,LOCALAPPDATA:this.local,APPDATA:this.roaming};
  this.proc=spawn(brave,["--user-data-dir="+this.profile,"--no-first-run","--no-default-browser-check","--remote-debugging-pipe","--enable-unsafe-extension-debugging","--disable-features=DisableLoadExtensionCommandLineSwitch","about:blank"],{env,stdio:["ignore","ignore","ignore","pipe","pipe"]});
  this.pid=this.proc.pid;
  this.proc.stdio[4].on("data",b=>{
   this.buf+=b.toString();
   let i; while((i=this.buf.indexOf("\0"))>=0){
    const raw=this.buf.slice(0,i); this.buf=this.buf.slice(i+1);
    let m; try{m=JSON.parse(raw);}catch{continue;}
    if(m.id&&this.pending.has(m.id)){const p=this.pending.get(m.id); this.pending.delete(m.id); clearTimeout(p.timer); m.error?p.reject(Error(JSON.stringify(m.error))):p.resolve(m.result);}
   }
  });
  this.proc.on("exit",()=>{for(const [id,p] of this.pending){clearTimeout(p.timer);p.reject(Error("Brave encerrou com chamada pendente "+id));}this.pending.clear();});
  this.proc.stderr&&this.proc.stderr.on("data",()=>{});
  const loaded=await this.call("Extensions.loadUnpacked",{path:ext});
  this.extId=loaded.id;
  assert.equal(this.extId,EXT_ID,"ID da extensao difere do manifest esperado");
  const {targetId:popId}=await this.call("Target.createTarget",{url:"chrome-extension://"+this.extId+"/popup.html"});
  this.popup=(await this.call("Target.attachToTarget",{targetId:popId,flatten:true})).sessionId;
  await this.call("Runtime.enable",{},this.popup);
  await wait(350);
  await this.eval(this.popup,"chrome.storage.session.clear().catch(()=>{})");
  await this.setStorage({enabled:true,autoCapture:true,observeDownloads:true,observeMedia:true,excludedHosts:"",captureHistory:[]});
  const {targetId:tabId}=await this.call("Target.createTarget",{url:originBase+"/index.html"});
  this.page=(await this.call("Target.attachToTarget",{targetId:tabId,flatten:true})).sessionId;
  this.targetOf.set(this.page,tabId);
  await this.call("Runtime.enable",{},this.page);
  await wait(500);
  const ready=await this.eval(this.page,"document.readyState==='complete'&&document.querySelectorAll('a').length===5",true);
  assert.equal(ready,true,"pagina de teste nao carregou");
  const v=await this.eval(this.popup,"chrome.runtime.getManifest().version");
  assert.equal(v,"0.1.2");
 }
 call(method,params={},sessionId){
  return new Promise((resolve,reject)=>{
   const id=++this.seq; const timer=setTimeout(()=>{this.pending.delete(id);reject(Error(method+" timeout"));},25000);
   this.pending.set(id,{resolve,reject,timer});
   this.proc.stdio[3].write(JSON.stringify({id,method,params,...(sessionId?{sessionId}:{})})+"\0");
  });
 }
 async eval(sessionId,expression,userGesture=false){
  const r=await this.call("Runtime.evaluate",{expression,returnByValue:true,awaitPromise:true,userGesture},sessionId);
  if(r.exceptionDetails)throw Error("JS exception: "+JSON.stringify(r.exceptionDetails));
  return r.result.value;
 }
 setStorage(obj){return this.eval(this.popup,"chrome.storage.local.set("+JSON.stringify(obj)+")");}
 async history(){return (await this.eval(this.popup,"chrome.storage.local.get({captureHistory:[]}).then(x=>x.captureHistory)"))||[];}
 async lastResult(){return await this.eval(this.popup,"chrome.storage.session.get({lastResult:null}).then(x=>x.lastResult)");}
 async badge(){return await this.eval(this.popup,"chrome.action.getBadgeText({})");}
 async downloads(){return await this.eval(this.popup,"chrome.downloads.search({})");}
 async click(sel){return this.eval(this.page,`document.querySelector(${JSON.stringify(sel)}).click()`,true);}
 async newPage(links=5,url=originBase+"/index.html"){
  const {targetId}=await this.call("Target.createTarget",{url});
  const session=(await this.call("Target.attachToTarget",{targetId,flatten:true})).sessionId;
  this.targetOf.set(session,targetId);
  await this.call("Runtime.enable",{},session);
  await wait(300);
  await waitFor(()=>this.eval(session,`document.readyState==='complete'&&document.querySelectorAll('a').length===${links}`,true).catch(()=>false),6000,120,"pagina auxiliar");
  return session;
 }
 async clickOn(session,sel){return this.eval(session,`document.querySelector(${JSON.stringify(sel)}).click()`,true);}
 async activate(session){
  const targetId=this.targetOf.get(session);
  if(!targetId)throw Error("aba sem targetId para ativar");
  await this.call("Target.activateTarget",{targetId});
  await wait(45);
 }
 async clickMany(sels){for(const sel of sels){await this.click(sel);await wait(40);}}
 async close(){
  if(this.closed)return; this.closed=true;
  try{await this.call("Browser.close");}catch{}
  await wait(250);
  try{this.proc.kill();}catch{}
  await wait(200);
 }
}

function createSession(id,promptOn){return new BraveSession(id,promptOn);}
async function cleanupScenario(session){
 const st=winState();
 if(st.confirmHwnd!=="0"){try{winHelp(["cancel"],{allowFail:true});await wait(150);}catch{}}
 for(let i=0;i<4;i++){
  const s=winState(); if(s.saveCount<1)break;
  try{winHelp(["save-cancel"],{allowFail:true});}catch{}
  await wait(180);
 }
 const s2=winState();
 if(s2.mainHwnd!=="0"){
  try{winHelp(["close-main"],{allowFail:true});}catch{}
  for(let i=0;i<15;i++){await wait(100);if(winState().mainHwnd==="0")break;}
 }
 if(session)await session.close();
 killTestApps(); await wait(250);
 const left=listFluxPaths();
 if(left.length)throw Error("Processos fluxodm remanescentes: "+left.join(", "));
}
async function focusBrave(s){
 let last="";
 for(let i=0;i<5;i++){
  const r=spawnSync(winHelpExe,["focus",String(s.pid)],{encoding:"utf8",env:{...process.env,CLOUD_TEST_PORT:String(port)}});
  last=((r.stdout||"")+(r.stderr||"")).trim();
  if(r.status===0){
   const st=winState();
   if(st.fgPid===String(s.pid)) return st;
  }
  await wait(200);
 }
 throw Error("Nao foi possivel colocar o Brave em primeiro plano: "+last);
}
async function waitConfirm(s,expectedUrl,timeout=12000){
 let st;
 await waitFor(()=>{st=winState();return st.confirmHwnd!=="0"&&st.confirmVisible;},timeout,120,"dialogo de confirmacao");
 st=winState();
 assert.equal(st.confirmUrl,expectedUrl,"URL no dialogo difere: actual="+JSON.stringify(st.confirmUrl)+" expected="+JSON.stringify(expectedUrl)+" full="+JSON.stringify(st));
 assert.equal(st.confirmFg,true,"Confirmacao nao esta em primeiro plano: "+JSON.stringify({fgPid:st.fgPid,fgTitle:st.fgTitle,confirmPid:st.confirmPid}));
 assert.equal(st.fgHwnd,st.confirmHwnd);
 return st;
}
async function waitBrowser(s,url,pred,timeout=12000,label="download"){
 let item;
 await waitFor(async()=>{const list=await s.downloads();item=list.find(d=>d.url===url);return item&&pred(item);},timeout,120,label);
 return item;
}
function fileNames(dir){return fs.existsSync(dir)?fs.readdirSync(dir):[];}
function nonTempFiles(dir){return fileNames(dir).filter(n=>! /\.(crdownload|tmp|part)$/i.test(n));}
async function waitFileHash(file,expectedHash,timeout=20000){
 await waitFor(()=>{try{return fs.existsSync(file)&&shaFile(file)===expectedHash;}catch{return false;}},timeout,120,"arquivo "+path.basename(file)+" com SHA-256");
}
function findFileWithHash(dir,expectedHash){
 for(const n of nonTempFiles(dir)){try{if(shaFile(path.join(dir,n))===expectedHash)return n;}catch{}}
 return null;
}
async function waitSavedHash(dir,expectedHash,timeout=15000){
 let name=null;
 await waitFor(()=>{name=findFileWithHash(dir,expectedHash);return !!name;},timeout,120,"download do navegador salvo com SHA-256");
 return name;
}
function waitSaveDialog(s,count=1,timeout=12000){
 return waitFor(()=>{const st=winState();return st.saveCount===count?st:null;},timeout,120,"dialogo Salvar como count="+count).then(()=>winState());
}
async function acceptSaveDialog(s,basename,expectedCount=1){
 const st=await waitSaveDialog(s,expectedCount);
 const out=path.join(s.save,basename);
 winHelp(["save-accept",out]);
 await waitFor(()=>winState().saveCount===0,5000,100,"fechamento do Salvar como");
 return {out,title:st.saveTitles};
}
async function acceptConfirm(s,output,expectedHash,timeout=20000){
 const r=winHelp(["accept",output]);
 assert(r.startsWith("ACCEPT|"),"accept retornou "+r);
 await waitFor(()=>{const st=winState();return st.confirmHwnd==="0"||!st.confirmVisible;},5000,100,"fechamento da confirmacao");
 await waitFileHash(output,expectedHash,timeout);
 return r.slice("ACCEPT|".length);
}
async function closeAppGracefully(s){
 const st=winState();
 if(st.mainHwnd!=="0"){
  winHelp(["close-main"],{allowFail:true});
  for(let i=0;i<25;i++){await wait(100);if(winState().mainHwnd==="0")break;}
 }
 await wait(150);
 const left=testFluxPaths();
 if(left.length){killTestApps();throw Error("App de teste nao encerrou normalmente: "+left.join(", "));}
}
async function startTestApp(s,title=false){
 const exe=path.join(base,"host-main","fluxodm.exe");
 spawn(exe,[],{env:{...process.env,USERPROFILE:s.user,LOCALAPPDATA:s.local,APPDATA:s.roaming},stdio:"ignore"});
 const st=await waitFor(()=>{const x=winState();return x.mainHwnd!=="0"&&x.mainVisible?x:null;},8000,120,"janela principal do app de teste");
 assert.equal(st.mainTitle,"Flux Download Manager v0.1.2");
 return st;
}
async function expectBrowserComplete(s,url,timeout=12000){
 const item=await waitBrowser(s,url,d=>d.state==="complete"&&!d.paused,timeout,"download completo no navegador");
 assert.equal(item.state,"complete"); assert.equal(item.paused,false);
 return item;
}
async function openConfirmViaManualSend(s,url){
 const res=await s.eval(s.popup,"chrome.runtime.sendMessage({type:'download',url:"+JSON.stringify(url)+"})");
 assert(res&&res.ok, "envio manual de ocupacao falhou: "+JSON.stringify(res));
 return res;
}

// ---------------- Cenarios ----------------
async function coldIso(s,{promptOn}){
 useRegistry(hostMainManifest);
 const url=originBase+"/baixar/iso";
 const ev={};
 await focusBrave(s);
 const t0=Date.now();
 await s.click("#iso");
 const st=await waitConfirm(s,url,15000);
 ev.coldStartMs=Date.now()-t0;
 ev.confirmState=snap(st);
 assert.equal(st.saveCount,0,"dialogo Salvar como abriu junto da confirmacao do app");
 assert.equal(st.mainVisible,true,"janela principal nao apareceu");
 const item=await waitBrowser(s,url,d=>d.state==="interrupted",6000,"cancelamento do download apos aceite");
 ev.browserAfterAck={state:item.state,paused:item.paused,url:item.url};
 assert.equal(findFileWithHash(s.save,hashes["/baixar/iso"]),null,"arquivo foi salvo pelo navegador");
 const out=path.join(s.save,"captured-iso.iso");
 const accepted=await acceptConfirm(s,out,hashes["/baixar/iso"],25000);
 assert.equal(accepted,url);
 await wait(350);
 const st2=winState();
 ev.afterAccept=snap(st2);
 assert.equal(st2.saveCount,0,"dialogo Salvar como apareceu indevidamente");
 assert.equal(findFileWithHash(s.save,hashes["/baixar/iso"]),"captured-iso.iso");
 ev.savedFile="captured-iso.iso"; ev.sha256=hashes["/baixar/iso"]; ev.bytes=big.length; ev.files=fileNames(s.save);
 await closeAppGracefully(s);
 return ev;
}
async function twoSimultaneous(s,{promptOn}){
 useRegistry(hostMainManifest);
 const uA=originBase+"/baixar/sim-a",uB=originBase+"/baixar/sim-b";
 const ev={};
 const stBefore=winState(); assert.equal(stBefore.mainHwnd,"0","app deveria estar fechado");
 const pageB=await s.newPage();
 await s.activate(s.page);
 await focusBrave(s);
 const t0=Date.now();
 await s.click("#sim-a");
 await wait(35);
 await s.activate(pageB);
 await s.clickOn(pageB,"#sim-b");
 let st;
 await waitFor(()=>{st=winState();return st.confirmHwnd!=="0"&&st.confirmVisible;},15000,100,"confirmacao do primeiro download");
 st=winState();
 ev.confirmState=snap(st);
 assert(uA===st.confirmUrl||uB===st.confirmUrl,"URL confirmada inesperada: "+st.confirmUrl);
 if(!promptOn)assert.equal(st.confirmFg,true,"confirmacao nao veio para primeiro plano: "+JSON.stringify(snap(st)));
 else{ev.confirmFgAtObservation=st.confirmFg;ev.saveDialogsAtObservation=st.saveCount;}
 const capturedUrl=st.confirmUrl, fallbackUrl=capturedUrl===uA?uB:uA;
 const capturedHash=hashes[capturedUrl.slice(originBase.length)], fallbackHash=hashes[fallbackUrl.slice(originBase.length)];
 ev.capturedUrl=capturedUrl; ev.fallbackUrl=fallbackUrl;
 const capturedItem=await waitBrowser(s,capturedUrl,d=>d.state==="interrupted",8000,"cancelamento do capturado");
 ev.capturedBrowser={state:capturedItem.state,paused:capturedItem.paused};
 if(promptOn){
  await waitSaveDialog(s,1,12000);
  assert.equal(winState().otherCount,0,"dialogo bloqueante inesperado: "+JSON.stringify(snap(winState())));
  const save=await acceptSaveDialog(s,"sim-fallback.iso",1);
  ev.fallbackSaveDialog=save.title;
  await waitFileHash(save.out,fallbackHash,15000);
  ev.fallbackFile=path.basename(save.out);
 }else{
  await waitFor(()=>winState().saveCount===0,2000,100,"sem dialogo Salvar como");
  try{const name=await waitSavedHash(s.save,fallbackHash,15000);ev.fallbackFile=name;}
  catch(e){
   const dl=(await s.downloads()).map(d=>({id:d.id,url:d.url,state:d.state,paused:d.paused,error:d.error,filename:d.filename,bytesReceived:d.bytesReceived,totalBytes:d.totalBytes,exists:d.exists,canResume:d.canResume}));
   const diag={capturedUrl,fallbackUrl,capturedItem:{id:capturedItem.id,url:capturedItem.url,state:capturedItem.state,paused:capturedItem.paused,bytesReceived:capturedItem.bytesReceived,totalBytes:capturedItem.totalBytes,error:capturedItem.error},downloads:dl,lastResult:await s.lastResult(),saveFiles:fileNames(s.save),userDownloads:fileNames(path.join(s.user,"Downloads"))};
   throw Error(e.message+" diag="+JSON.stringify(diag));
  }
 }
 const fallbackItem=await expectBrowserComplete(s,fallbackUrl,15000);
 ev.fallbackBrowser={state:fallbackItem.state,paused:fallbackItem.paused};
 assert.equal(winState().confirmUrl,capturedUrl,"confirmacao do primeiro foi sobrescrita");
 if(!promptOn){
  const after=winState(); ev.confirmFgAfterFallback=after.confirmFg;
  if(!after.confirmFg){
   // Outra janela do ambiente de teste pode assumir o foco; o que nao pode
   // acontecer e a janela principal do FluxoDM ou o navegador roubarem o foco.
   assert.notEqual(after.fgPid,after.mainPid,"janela principal roubou o foco da confirmacao: "+JSON.stringify(snap(after)));
   assert.notEqual(after.fgPid,String(s.pid),"navegador roubou o foco da confirmacao: "+JSON.stringify(snap(after)));
   ev.focusExterno={fgPid:after.fgPid,fgTitle:after.fgTitle};
  }
 }
 assert.equal(findFileWithHash(s.save,capturedHash),null,"capturado foi salvo tambem pelo navegador");
 const out=path.join(s.save,"sim-captured.iso");
 await acceptConfirm(s,out,capturedHash,20000);
 await wait(300);
 ev.savedCaptured=path.basename(out);
 ev.files=nonTempFiles(s.save).sort();
 assert.equal(ev.files.length,2,"esperados 2 arquivos finais, obtido "+JSON.stringify(ev.files));
 assert.equal(winState().saveCount,0,"dialogo Salvar como inesperado apos captura: "+JSON.stringify(snap(winState())));
 ev.otherDialogs=winState().otherCount;
 assert.equal(ev.otherDialogs,0,"dialogo extra do FluxoDM: "+winState().otherTitles);
 ev.elapsedMs=Date.now()-t0;
 await closeAppGracefully(s);
 return ev;
}
async function trayCase(s,{promptOn}){
 useRegistry(hostMainManifest);
 const url=originBase+"/baixar/arquivo";
 const ev={};
 await startTestApp(s);
 winHelp(["hide-main"]);
 await waitFor(()=>{const st=winState();return st.mainVisible===false&&st.mainHwnd!=="0";},3000,100,"app oculto na bandeja");
 ev.hidden=snap(winState());
 await focusBrave(s);
 const t0=Date.now();
 await s.click("#arquivo");
 const st=await waitConfirm(s,url,12000);
 ev.confirmMs=Date.now()-t0; ev.confirmState=snap(st);
 assert.equal(st.mainVisible,true,"janela principal nao foi restaurada da bandeja");
 assert.equal(st.saveCount,0);
 await waitBrowser(s,url,d=>d.state==="interrupted",6000,"cancelamento do download");
 const out=path.join(s.save,"tray-arquivo.pdf");
 await acceptConfirm(s,out,hashes["/baixar/arquivo"]);
 await wait(250);
 assert.equal(winState().saveCount,0);
 ev.savedFile="tray-arquivo.pdf"; ev.sha256=hashes["/baixar/arquivo"]; ev.files=fileNames(s.save);
 await closeAppGracefully(s);
 return ev;
}
async function minimizedCase(s,{promptOn}){
 useRegistry(hostMainManifest);
 const url=originBase+"/baixar/arquivo";
 const ev={};
 await startTestApp(s);
 winHelp(["minimize-main"]);
 await waitFor(()=>{const st=winState();return st.mainIconic===true&&st.mainVisible;},3000,100,"app minimizado");
 ev.minimized=snap(winState());
 await focusBrave(s);
 const t0=Date.now();
 await s.click("#arquivo");
 const st=await waitConfirm(s,url,12000);
 ev.confirmMs=Date.now()-t0; ev.confirmState=snap(st);
 assert.equal(st.mainIconic,false,"janela principal nao foi restaurada do minimizado");
 assert.equal(st.mainVisible,true,"janela principal nao esta visivel apos restaurar");
 assert.equal(st.saveCount,0);
 await waitBrowser(s,url,d=>d.state==="interrupted",6000,"cancelamento do download");
 const out=path.join(s.save,"minimized-arquivo.pdf");
 await acceptConfirm(s,out,hashes["/baixar/arquivo"]);
 await wait(250);
 assert.equal(winState().saveCount,0);
 ev.savedFile="minimized-arquivo.pdf"; ev.sha256=hashes["/baixar/arquivo"]; ev.files=fileNames(s.save);
 await closeAppGracefully(s);
 return ev;
}
async function olderVersion(s,{promptOn}){
 useRegistry(hostMainManifest);
 const url=originBase+"/baixar/arquivo";
 const ev={};
 await startTestApp(s);
 winHelp(["set-title","Flux Download Manager v0.1.1"]);
 const stTitle=winState(); assert.equal(stTitle.mainTitle,"Flux Download Manager v0.1.1");
 await focusBrave(s);
 await s.click("#arquivo");
 const st=await waitConfirm(s,url,12000);
 ev.confirmState=snap(st);
 assert.equal(st.mainTitle,"Flux Download Manager v0.1.1");
 assert.equal(st.saveCount,0);
 await waitBrowser(s,url,d=>d.state==="interrupted",6000,"cancelamento do download");
 const out=path.join(s.save,"older-version.pdf");
 await acceptConfirm(s,out,hashes["/baixar/arquivo"]);
 await wait(250);
 ev.savedFile=path.basename(out); ev.sha256=hashes["/baixar/arquivo"]; ev.files=fileNames(s.save);
 await closeAppGracefully(s);
 return ev;
}
async function busyCase(s,{promptOn}){
 useRegistry(hostMainManifest);
 const occupiedUrl=originBase+"/baixar/ocupado";
 const fallbackUrl=originBase+"/baixar/fallback";
 const ev={};
 await startTestApp(s);
 await openConfirmViaManualSend(s,occupiedUrl);
 const occ=await waitConfirm(s,occupiedUrl,8000);
 ev.occupiedConfirm=snap(occ);
 await focusBrave(s);
 const t0=Date.now();
 await s.click("#fallback");
 if(promptOn){
  await waitSaveDialog(s,1,12000);
  const save=await acceptSaveDialog(s,"busy-fallback.pdf",1);
  ev.fallbackSaveDialog=save.title;
  await waitFileHash(save.out,hashes["/baixar/fallback"],15000);
  ev.fallbackFile=path.basename(save.out);
 }else{
  const name=await waitSavedHash(s.save,hashes["/baixar/fallback"],15000);
  ev.fallbackFile=name;
 }
 const item=await expectBrowserComplete(s,fallbackUrl,15000);
 ev.fallbackBrowser={state:item.state,paused:item.paused};
 await waitFor(async()=>{const lr=await s.lastResult();return lr&&lr.ok===false?lr:null;},5000,120,"lastResult de ocupado");
 ev.lastResult=await s.lastResult();
 assert(/ocupado/i.test(ev.lastResult.error||""),"erro de ocupado inesperado: "+JSON.stringify(ev.lastResult));
 await wait(300);
 const st=winState();
 ev.confirmAfter=snap(st);
 assert.equal(st.confirmUrl,occupiedUrl,"confirmacao existente foi sobrescrita");
 assert.equal(st.saveCount,0,"Salvar como remanescente");
 assert.equal(st.otherCount,0,"dialogo extra: "+st.otherTitles);
 ev.elapsedMs=Date.now()-t0; ev.files=fileNames(s.save);
 // fecha a confirmacao ocupada e o app
 winHelp(["cancel"]);
 await waitFor(()=>winState().confirmHwnd==="0",4000,100,"fechamento da confirmacao ocupada");
 await closeAppGracefully(s);
 return ev;
}
async function disabledCase(s,{promptOn}){
 useRegistry(hostMainManifest);
 const url=originBase+"/baixar/arquivo";
 const ev={};
 await s.setStorage({enabled:false});
 await wait(250);
 ev.badge=await s.badge();
 assert.equal(ev.badge,"OFF");
 await focusBrave(s);
 const t0=Date.now();
 await s.click("#arquivo");
 let savedName;
 if(promptOn){
  await waitSaveDialog(s,1,12000);
  const save=await acceptSaveDialog(s,"disabled-saved.pdf",1);
  ev.saveDialogTitle=save.title;
  const h=await waitFileHash(save.out,hashes["/baixar/arquivo"],15000);
  savedName=path.basename(save.out);
 }else{
  savedName=await waitSavedHash(s.save,hashes["/baixar/arquivo"],15000);
 }
 const item=await expectBrowserComplete(s,url,10000);
 ev.browser={state:item.state,paused:item.paused};
 await wait(500);
 const st=winState();
 ev.state=snap(st);
 ev.elapsedMs=Date.now()-t0;
 assert.equal(st.confirmHwnd,"0","app nao deveria ser acionado com integracao desativada");
 assert.equal(st.saveCount,0);
 assert.equal(testFluxPaths().length,0,"processo do app iniciado com integracao desativada");
 ev.savedFile=savedName; ev.files=fileNames(s.save);
 ev.captureHistory=await s.history();
 assert.equal(ev.captureHistory.length,0,"historico nao deveria registrar com integracao desativada");
 return ev;
}
async function hostFailureCase(s,{promptOn},kind,manifestPath,expectedErrorPattern,timeoutMs){
 useRegistry(manifestPath);
 const url=originBase+"/baixar/arquivo";
 const ev={kind};
 await focusBrave(s);
 const t0=Date.now();
 await s.click("#arquivo");
 let lr;
 if(kind==="timeout"){
  lr=await waitFor(async()=>{const x=await s.lastResult();return x&&x.ok===false?x:null;},20000,180,"resposta de timeout");
 }else{
  lr=await waitFor(async()=>{const x=await s.lastResult();return x&&x.ok===false?x:null;},8000,120,"lastResult de falha do host");
 }
 ev.lastResult=lr; ev.errorMs=Date.now()-t0;
 assert(ev.errorMs>= (timeoutMs||0), "erro veio cedo demais: "+ev.errorMs);
 assert(expectedErrorPattern.test(lr.error||""),"erro inesperado: "+JSON.stringify(lr));
 let savedName;
 if(promptOn){
  const save=await waitSaveDialog(s,1,10000);
  assert.equal(winState().confirmHwnd,"0","confirmacao inesperada");
  ev.saveDialogTitle=save.saveTitles;
  const accepted=await acceptSaveDialog(s,"fallback-saved.pdf",1);
  await waitFileHash(accepted.out,hashes["/baixar/arquivo"],15000);
  savedName=path.basename(accepted.out);
 }else{
  savedName=await waitSavedHash(s.save,hashes["/baixar/arquivo"],15000);
 }
 const item=await expectBrowserComplete(s,url,15000);
 ev.browser={state:item.state,paused:item.paused};
 await wait(400);
 const st=winState(); ev.state=snap(st);
 assert.equal(st.confirmHwnd,"0","confirmacao inesperada");
 assert.equal(st.saveCount,0);
 assert.equal(st.otherCount,0,"dialogo extra: "+st.otherTitles);
 assert.equal(testFluxPaths().length,0,"processo fluxodm inesperado apos falha: "+testFluxPaths().join(", "));
 ev.savedFile=savedName; ev.files=fileNames(s.save);
 ev.badge=await s.badge();
 ev.captureHistory=await s.history();
 assert(ev.captureHistory.length<=1,"historico duplicado: "+JSON.stringify(ev.captureHistory));
 ev.elapsedMs=Date.now()-t0;
 return ev;
}
async function cancelConfirmCase(s,{promptOn}){
 useRegistry(hostMainManifest);
 const url=originBase+"/baixar/arquivo";
 const ev={};
 await focusBrave(s);
 await s.click("#arquivo");
 const st=await waitConfirm(s,url,12000);
 ev.confirmState=snap(st);
 const item=await waitBrowser(s,url,d=>d.state==="interrupted",6000,"cancelamento do navegador apos aceite");
 ev.browserBeforeCancel={state:item.state,paused:item.paused};
 assert.equal(st.saveCount,0);
 assert.equal(findFileWithHash(s.save,hashes["/baixar/arquivo"]),null);
 winHelp(["cancel"]);
 const warning=await waitFor(()=>{const parts=winHelp(["warn-state"]).split("|");return parts.length===4&&parts[3]==="1"?parts:null;},4000,100,"aviso Cancelando um download");
 ev.cancelWarningSeen=warning[3]==="1";
 winHelp(["warn-cancel"]);
 await waitFor(()=>winState().confirmHwnd==="0",4000,100,"fechamento da confirmacao apos fechar o aviso");
 await wait(700);
 const st2=winState(); ev.afterCancel=snap(st2);
 assert.equal(st2.saveCount,0,"Salvar como apareceu apos cancelar a confirmacao");
 assert.equal(findFileWithHash(s.save,hashes["/baixar/arquivo"]),null,"arquivo salvo apos cancelar");
 assert.equal(st2.otherCount,0,"dialogo extra: "+st2.otherTitles);
 const list=await s.downloads(); const it=list.find(d=>d.url===url);
 ev.browserAfterCancel=it?{state:it.state,paused:it.paused}:null;
 assert(it&&it.state==="interrupted","download do navegador nao permaneceu interrompido: "+JSON.stringify(it&&{state:it.state,paused:it.paused}));
 assert.equal(testFluxPaths().length,1,"app deveria permanecer aberto apos cancelar");
 assert.equal(st2.mainVisible,false,"janela principal deveria permanecer oculta apos cancelar a confirmacao");
 ev.files=fileNames(s.save);
 await closeAppGracefully(s);
 return ev;
}

const CASES=[
 {id:"cold-iso",run:coldIso},
 {id:"two-simultaneous",run:twoSimultaneous},
 {id:"tray",run:trayCase},
 {id:"minimized",run:minimizedCase},
 {id:"older-version",run:olderVersion},
 {id:"busy",run:busyCase},
 {id:"disabled",run:disabledCase},
 {id:"host-missing",run:(s,o)=>hostFailureCase(s,o,"missing",missingManifest,/native messaging host|not found|comunicar|comunica/i,0)},
 {id:"host-invalid",run:(s,o)=>hostFailureCase(s,o,"invalid",hostBadManifest,/comunicar|resposta|host|message/i,0)},
 {id:"host-crash",run:(s,o)=>hostFailureCase(s,o,"crash",hostCrashManifest,/comunicar|host|encerrad|message/i,0)},
 {id:"timeout",run:(s,o)=>hostFailureCase(s,o,"timeout",hostTimeoutManifest,/Tempo esgotado|continua no navegador/i,11000)},
 {id:"cancel-confirm",run:cancelConfirmCase}
];

function writeReport(extra){
 const report={generatedUtc:new Date().toISOString(),browser:"Brave "+(()=>{try{return spawnSync("powershell.exe",["-NoProfile","-Command","(Get-Item 'C:\\Program Files\\BraveSoftware\\Brave-Browser\\Application\\brave.exe').VersionInfo.ProductVersion"],{encoding:"utf8"}).stdout.trim();}catch{return "?";}})()+" (perfil isolado por caso)",extensionId:EXT_ID,port,server:"127.0.0.1 local HTTP com Range/ETag",cases:allRecords,...extra};
 fs.writeFileSync(reportFile,JSON.stringify(report,null,2));
}

(async()=>{
 let server=null; let fatal=false; let finalRegistry=null; let runError=null;
 try{
  ensureDir(cloud); ensureDir(base); ensureDir(logsDir);
  ensureTools();
  if(!fs.existsSync(backupState)) regOp(["-Action","Backup"]);
  regOp(["-Action","Verify"]);
  const pre=listFluxPaths();
  if(pre.length){throw Error("Ja existe fluxodm em execucao; teste abortado para nao interferir: "+pre.join(", "));}
  server=await startServer();
  console.log("ENV Brave="+(()=>{try{return spawnSync("powershell.exe",["-NoProfile","-Command","(Get-Item 'C:\\Program Files\\BraveSoftware\\Brave-Browser\\Application\\brave.exe').VersionInfo.ProductVersion"],{encoding:"utf8"}).stdout.trim();}catch{return "?";}})()+" ext="+EXT_ID+" port="+port+" backup="+backupState);
  const only=(process.env.CLOUD_CASES||"").split(",").map(x=>x.trim()).filter(Boolean);
  const onlyPrompt=(process.env.CLOUD_PROMPT||"").trim();
  for(const c of CASES){
   if(fatal)break;
   for(const promptOn of [false,true]){
    if(fatal)break;
    const caseId=c.id+"-"+(promptOn?"prompt-on":"prompt-off");
    if(only.length&&!only.includes(c.id)&&!only.includes(caseId))continue;
    if(onlyPrompt&&onlyPrompt!==(promptOn?"on":"off")&&onlyPrompt!==(promptOn?"prompt-on":"prompt-off"))continue;
    const started=Date.now();
    const rec={id:caseId,scenario:c.id,promptOn,expected:"ver docs/CORRECOES-CLOUD-0.1.2.md e assercoes do cenario",status:"FAIL",durationMs:0,evidence:{}};
    let session=null;
    console.log("RUN  "+caseId);
    try{
     await cleanupScenario(null);
     session=createSession(caseId,promptOn);
     await session.start();
     const evidence=await c.run(session,{promptOn,caseId});
     rec.evidence=evidence||{};
     rec.status="PASS";
    }catch(e){
     rec.error=e&&e.stack?e.stack:String(e);
     rec.status="FAIL";
     console.error("FAIL "+caseId+": "+(e&&e.message?e.message:e));
     if(/Operacao de Registro|REGISTRY|Processos fluxodm remanescentes|App de teste nao encerrou/.test(String(e&&e.message)))fatal=true;
    }finally{
     try{await cleanupScenario(session);}catch(e2){
      rec.status="FAIL"; rec.cleanupError=e2&&e2.stack?e2.stack:String(e2);
      console.error("CLEANUP_FAIL "+caseId+": "+(e2&&e2.message?e2.message:e2));
      if(/Processos fluxodm remanescentes/.test(String(e2&&e2.message)))fatal=true;
     }
    }
    rec.durationMs=Date.now()-started;
    allRecords.push(rec);
    fs.writeFileSync(path.join(logsDir,caseId+".json"),JSON.stringify(rec,null,2));
    console.log((rec.status==="PASS"?"PASS ":"FAIL ")+caseId+" ("+rec.durationMs+"ms)");
    writeReport({finalRegistry:null});
   }
  }
 }catch(e){
  runError=e&&e.stack?e.stack:String(e); fatal=true;
  console.error("FATAL: "+(e&&e.message?e.message:e));
 }finally{
  try{await cleanupScenario(null);}catch(e){console.error("FINAL_CLEANUP_FAIL: "+e.message); if(!runError)runError=e.message;}
  if(server)await new Promise(r=>server.close(r));
  if(fs.existsSync(backupState)){
   try{
    const r=finalRestore();
    finalRegistry={output:r,verification:fs.existsSync(restoreVerification)?JSON.parse(fs.readFileSync(restoreVerification,"utf8")):null};
    console.log("REGISTRY_FINAL_RESTORE=PASS");
    console.log(r.verify);
   }catch(e){
    finalRegistry={error:e&&e.stack?e.stack:String(e)};
    console.error("REGISTRY_FINAL_RESTORE=FAIL: "+(e&&e.message?e.message:e));
    if(!runError)runError="Falha na restauracao final do Registro: "+(e&&e.message?e.message:e);
   }
  }else{
   console.error("REGISTRY_FINAL_RESTORE=FAIL: backup ausente");
   if(!runError)runError="Backup de registro ausente";
  }
  const failed=allRecords.filter(x=>x.status!=="PASS").length;
  const summary={total:allRecords.length,passed:allRecords.length-failed,failed,blocked:0,fatal:fatal||!!runError,runError,finalRegistry};
  writeReport({summary,finalRegistry});
  console.log("CLOUD_BRAVE_MATRIX "+(failed||runError?"FAIL":"PASS")+" total="+allRecords.length+" passed="+(allRecords.length-failed)+" failed="+failed);
  if(failed||runError)process.exitCode=1;
 }
})();

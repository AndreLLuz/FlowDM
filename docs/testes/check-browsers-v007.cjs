// Real Chromium profiles isolated under target; CDP pipe, no remote debugging port.
const {spawn}=require('child_process'),fs=require('fs'),path=require('path');
const root=path.resolve(__dirname,'../..'), ext=path.join(root,'browser-extension');
const browsers=[['Brave','C:/Program Files/BraveSoftware/Brave-Browser/Application/brave.exe'],['Chrome','C:/Program Files/Google/Chrome/Application/chrome.exe'],['Edge','C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe']];
async function run(name,exe){
 const profile=path.join(root,'target','browser-test-v007',name);
 fs.mkdirSync(profile,{recursive:true});
 const p=spawn(exe,['--user-data-dir='+profile,'--no-first-run','--no-default-browser-check','--remote-debugging-pipe','--enable-unsafe-extension-debugging','--disable-features=DisableLoadExtensionCommandLineSwitch','about:blank'],{stdio:['ignore','ignore','ignore','pipe','pipe']});
 let seq=0,buf='',pending=new Map();
 p.stdio[4].on('data',b=>{buf+=b.toString();let i;while((i=buf.indexOf('\0'))>=0){let m;try{m=JSON.parse(buf.slice(0,i))}catch{}buf=buf.slice(i+1);if(m?.id&&pending.has(m.id)){const f=pending.get(m.id);pending.delete(m.id);f(m);}}});
 function call(method,params={},sessionId){return new Promise((resolve,reject)=>{let id=++seq;let timer=setTimeout(()=>{pending.delete(id);reject(Error(method+' timeout'))},12000);pending.set(id,m=>{clearTimeout(timer);m.error?reject(Error(JSON.stringify(m.error))):resolve(m.result)});p.stdio[3].write(JSON.stringify({id,method,params,...(sessionId?{sessionId}:{})})+'\0');});}
 try{
  console.log(name,await call('Browser.getVersion'));
  const {id}=await call('Extensions.loadUnpacked',{path:ext});console.log(name,'EXTENSION_ID='+id);
  fs.writeFileSync(path.join(profile,'extension-id.txt'),id);
 }finally{try{await call('Browser.close')}catch{}p.kill();}
}
(async()=>{for(const [n,e] of browsers){try{await run(n,e)}catch(e){console.error(n,e.message);process.exitCode=1}}})()

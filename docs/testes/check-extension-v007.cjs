// Teste da extensao MV3 sem alterar perfis nem permissoes de navegadores.
"use strict";
const fs=require("fs"),vm=require("vm"),path=require("path"),assert=require("assert").strict;
const root=path.resolve(__dirname,"../..");
const manifest=JSON.parse(fs.readFileSync(path.join(root,"browser-extension/manifest.json"),"utf8"));
assert.equal(manifest.manifest_version,3);
assert(manifest.permissions.includes("nativeMessaging"));
assert(!manifest.permissions.includes("downloads")); // sem interceptacao automatica em v007
let onMenu, onMessage,onInstalled;
const messages=[],created=[];
let config={enabled:true,excludedHosts:""},last;
const chrome={
 runtime:{
  id:"abcdefghijklmnopabcdefghijklmnop",
  onInstalled:{addListener:f=>onInstalled=f},
  onMessage:{addListener:f=>onMessage=f},
  lastError:null,
  sendNativeMessage:(host,payload,callback)=>{messages.push([host,payload]);callback({ok:true});}
 },
 contextMenus:{create:opts=>created.push(opts),onClicked:{addListener:f=>onMenu=f}},
 storage:{local:{get:async()=>({...config}),set:async obj=>Object.assign(config,obj)},
          session:{set:async obj=>last=obj.lastResult}}
};
vm.runInNewContext(fs.readFileSync(path.join(root,"browser-extension/background.js"),"utf8"),{chrome,URL,Promise});
onInstalled();
assert.equal(created[0].title,"Baixar com FluxoDM");
assert.deepEqual(Array.from(created[0].contexts),["link"]);
function sleep(){return new Promise(r=>setTimeout(r,15));}
(async()=>{
 config={enabled:false,excludedHosts:""};
 onMenu({menuItemId:"fluxodm-send-link",linkUrl:"https://example.org/a.zip"});
 await sleep();assert.equal(messages.length,0);
 assert.equal(last.ok,false);
 config={enabled:true,excludedHosts:"*.blocked.test, private.test"};
 onMenu({menuItemId:"fluxodm-send-link",linkUrl:"https://a.blocked.test/b.zip"});
 await sleep();assert.equal(messages.length,0);
 onMenu({menuItemId:"fluxodm-send-link",linkUrl:"file:///C:/pass.txt"});
 await sleep();assert.equal(messages.length,0);
 onMenu({menuItemId:"fluxodm-send-link",linkUrl:"https://example.org/a.zip"});
 await sleep();assert.equal(messages.length,1);assert.equal(messages[0][1].url,"https://example.org/a.zip");
 assert.equal(messages[0][0],"br.com.fluxodm.bridge");
 const response=await new Promise(resolve=>onMessage({type:"hello"},{id:chrome.runtime.id},resolve));
 assert.equal(response.ok,true);
 assert.equal(messages.length,2);
 console.log("PASS: Manifest V3, menu, bloqueio, excecoes, URL, handshake");
})().catch(e=>{console.error(e);process.exit(1)});

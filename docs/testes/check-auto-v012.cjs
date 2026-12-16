const fs=require('fs'),path=require('path'),vm=require('vm'),assert=require('assert').strict;
const dir=path.resolve(__dirname,'../../browser-extension');
let prefs={},listener,toggle,menuListener,menus=[],native=[],paused=[],resumed=[],cancelled=[],badge,title,reply={ok:true},pauseError=false,current=true;
const chrome={
 runtime:{id:'test',lastError:null,onInstalled:{addListener:f=>{}},onStartup:{addListener:f=>{}},onMessage:{addListener:f=>{}},openOptionsPage:async()=>{},sendNativeMessage:(host,payload,cb)=>{native.push(payload);cb(reply)}},
 action:{onClicked:{addListener:f=>toggle=f},setBadgeText:async o=>badge=o.text,setBadgeBackgroundColor:async()=>{},setTitle:async o=>title=o.title},
 storage:{local:{get:async d=>({...d,...prefs}),set:async o=>Object.assign(prefs,o)},session:{set:async()=>{}},onChanged:{addListener:()=>{}}},
 contextMenus:{removeAll:cb=>cb(),create:o=>menus.push(o),onClicked:{addListener:f=>menuListener=f}},
 downloads:{onCreated:{addListener:f=>listener=f},pause:async id=>{if(pauseError)throw Error('already complete');paused.push(id)},search:async()=>current?[{state:'in_progress',paused:true}]:[],cancel:async id=>cancelled.push(id),resume:async id=>resumed.push(id)}
};
const ctx=vm.createContext({chrome,URL,Promise,Set,Number,Error,console,setTimeout,clearTimeout});
ctx.importScripts=f=>vm.runInContext(fs.readFileSync(path.join(dir,f),'utf8'),ctx);
vm.runInContext(fs.readFileSync(path.join(dir,'background.js'),'utf8'),ctx);
const item={id:1,url:'https://test.example/Windows.iso?token=private',state:'in_progress',mime:'application/octet-stream'};
(async()=>{
 const m=JSON.parse(fs.readFileSync(path.join(dir,'manifest.json')));
 assert(!m.action.default_popup);assert.equal(m.options_ui.page,'popup.html');
 await listener(item);assert.equal(native.length,1);assert.equal(native[0].url,item.url);assert.deepEqual(cancelled,[1]);assert.equal(resumed.length,0);
 assert(!JSON.stringify(prefs).includes('private'),'signed URL not persisted');
 reply={ok:false,error:'host unavailable'};await listener({...item,id:2});assert(resumed.includes(2));assert(!cancelled.includes(2));assert.equal(badge,'!');
 prefs.enabled=false;const before=native.length;await listener({...item,id:3});assert.equal(native.length,before);assert(!paused.includes(3));
 await toggle();assert.equal(prefs.enabled,true);await toggle();assert.equal(prefs.enabled,false);assert.equal(badge,'OFF');
 prefs.enabled=true;prefs.excludedHosts='test.example';await listener({...item,id:4});assert(!paused.includes(4));
 prefs.excludedHosts='';pauseError=true;await listener({...item,id:5});assert.equal(native.length,before);pauseError=false;
 current=false;await listener({...item,id:6});assert(resumed.includes(6));assert(!cancelled.includes(6));current=true;
 reply={ok:true};await listener({...item,id:7,url:'https://test.example/live.m3u8'});assert(!paused.includes(7));
 await Promise.all([listener({...item,id:8}),listener({...item,id:8})]);assert.equal(native.filter(x=>x.url===item.url).length,3);
 console.log('AUTO_CAPTURE=PASS: signed URL, no secret persistence, pause/ack/cancel, failure resume, disabled, domain exclusions, completed race, playlists, duplicate events, icon toggle');
})().catch(e=>{console.error(e);process.exitCode=1});

const test = require('node:test');
const assert = require('node:assert/strict');
global.FluxCapture = require('../browser-extension/capture.js');
const panel = require('../browser-extension/panel-policy.js');
const {readPlayers} = require('../browser-extension/player-sources.js');
const prefs = {media_enabled:true, links_enabled:true, formats:'mp4 webm mp3', excluded_sites:'', link_sites:''};
const page = 'https://example.org/watch';
const player = () => ({currentSrc:'https://example.org/720.mp4', duration:10, videoHeight:720,
  querySelectorAll:()=>[{src:'https://example.org/1080.webm',getAttribute:key=>key==='data-quality'?'1080p':null}]});
test('direct sources show only detected resolutions and supported formats',()=>{
  assert.deepEqual(panel.mediaCandidates(player(),prefs,page).map(item=>item.label),['720p · MP4','1080p · WEBM']);
  assert.equal(panel.mediaCandidates(player(),{...prefs,formats:'webm'},page).length,1);
  assert.equal(panel.mediaCandidates(player(),{...prefs,media_enabled:false},page).length,0);
});
test('protected, live, blob and manifest sources are excluded',()=>{
  for(const overrides of [{mediaKeys:{}},{duration:Infinity},{srcObject:{}},{currentSrc:'blob:https://example.org/id'},{currentSrc:'https://example.org/live.m3u8'},{currentSrc:'https://example.org/live.mpd'}]) {
    assert.deepEqual(panel.mediaCandidates({...player(),...overrides},prefs,page),[]);
  }
  assert.deepEqual(panel.mediaCandidates(player(),prefs,page,true),[]);
  assert.equal(panel.direct('https://example.org/file.mp4?token=secret'),null);
});
test('selected links respect site filters and exclusion rules',()=>{
  const anchor={href:'https://example.org/file.zip',textContent:'Arquivo'};
  const selection={isCollapsed:false,containsNode:node=>node===anchor};
  assert.equal(panel.linkCandidates([anchor],selection,prefs,page).length,1);
  assert.equal(panel.linkCandidates([anchor],selection,{...prefs,link_sites:'other.org'},page).length,0);
  assert.equal(panel.linkCandidates([anchor],selection,{...prefs,excluded_sites:'example.org'},page).length,0);
});
test('a configured minimum hides unknown or undersized media',()=>{
  assert.equal(panel.sizeAllows(null,0),true);
  assert.equal(panel.sizeAllows(null,10),false);
  assert.equal(panel.sizeAllows(9999,10),false);
  assert.equal(panel.sizeAllows(10000,10),true);
});
test('dynamic player retains four direct qualities after removing source elements',()=>{
  const store=panel.createSourceStore();
  const sources=[240,360,720,1080].map(quality=>({tagName:'SOURCE',src:`https://example.org/${quality}.mp4`,type:'video/mp4',getAttribute:key=>key==='label'?`${quality}p`:null}));
  const dynamic={tagName:'VIDEO',currentSrc:'https://example.org/360.mp4',duration:73,videoHeight:360,querySelectorAll:()=>[]};
  // The parser/player inserts and consumes sources before the observer callback.
  store.observe([{type:'childList',target:dynamic,addedNodes:sources,removedNodes:[]},
    {type:'childList',target:dynamic,addedNodes:[],removedNodes:sources}]);
  const result=panel.mediaCandidates(dynamic,prefs,page,false,store);
  assert.equal(result.length,4);
  for(const quality of [240,360,720,1080]) {
    assert.equal(result.find(item=>item.label===`${quality}p · MP4`).url,`https://example.org/${quality}.mp4`);
  }
  dynamic.currentSrc='https://example.org/1080.mp4'; dynamic.videoHeight=1080;
  assert.equal(panel.mediaCandidates(dynamic,prefs,page,false,store).length,4);
  assert.deepEqual(panel.mediaCandidates(dynamic,prefs,page,true,store),[]);
  dynamic.currentSrc='https://example.org/another.mp4'; dynamic.videoHeight=480;
  assert.deepEqual(panel.mediaCandidates(dynamic,prefs,page,false,store).map(item=>item.url),['https://example.org/another.mp4']);
  const other={...dynamic,currentSrc:'https://example.org/360.mp4'};
  assert.equal(panel.mediaCandidates(other,prefs,page,false,store).length,1);
  const container={tagName:'DIV'};
  const replacement={...other,parentElement:container,videoHeight:360};
  store.observe([{type:'childList',target:container,addedNodes:[replacement],removedNodes:[dynamic]}]);
  assert.equal(panel.mediaCandidates(replacement,prefs,page,false,store).length,4);
});
test('Video.js JavaScript options expose four qualities and independent SD/HD sources',()=>{
  const media = (quality,htmlSources=[])=>({tagName:'VIDEO',duration:73,videoHeight:quality,currentSrc:`https://cdn.example.org/people_${quality}.mp4`,querySelectorAll:()=>htmlSources});
  const descriptor = (quality,label=`${quality}p`)=>({src:`//cdn.example.org/people_${quality}.mp4`,type:'video/mp4',res:String(quality),label});
  const first=media(360);
  const second=media(240,[{tagName:'SOURCE',src:'https://cdn.example.org/people_1080.mp4',type:'video/mp4',getAttribute:()=> 'HD'}]);
  const options = (element, configured, active)=>({el:()=>({tagName:'DIV',querySelector:()=>element}),options:()=>({sources:configured}),currentSources:()=>active});
  const players={first:options(first,[240,360,720,1080].map(q=>descriptor(q)),[descriptor(360)]),
    second:options(second,[descriptor(240,'SD'),descriptor(720,'HD')],[descriptor(240,'SD')])};
  const store=panel.createSourceStore();
  for(const result of readPlayers({getPlayers:()=>players},page)) store.rememberJavaScript(result.media,result.sources);
  const firstOptions=panel.mediaCandidates(first,prefs,page,false,store);
  assert.deepEqual(firstOptions.map(item=>item.label),['360p · MP4','240p · MP4','720p · MP4','1080p · MP4']);
  assert.equal(firstOptions.find(item=>item.label==='1080p · MP4').url,'https://cdn.example.org/people_1080.mp4');
  assert.deepEqual(panel.mediaCandidates(second,prefs,page,false,store).map(item=>item.label),['240p · MP4','720p · MP4']);
  assert.deepEqual(panel.mediaCandidates(first,prefs,page,true,store),[]);
  first.currentSrc='https://cdn.example.org/new.mp4';
  assert.deepEqual(panel.mediaCandidates(first,prefs,page,false,store).map(item=>item.url),['https://cdn.example.org/new.mp4']);
  store.beginJavaScriptScan();
  assert.equal(panel.mediaCandidates(second,prefs,page,false,store).length,2); // falls back to HTML/current source
});
test('page reader ignores protected video and credentials, signed links and unrelated configured sources',()=>{
  const video={tagName:'VIDEO',currentSrc:'https://cdn.example.org/new.mp4'};
  const active=[{src:video.currentSrc,type:'video/mp4'},{src:'https://cdn.example.org/private.mp4?token=secret',type:'video/mp4'},{src:'https://user:pass@cdn.example.org/other.mp4',type:'video/mp4'}];
  const player={el:()=>video,options:()=>({sources:[{src:'https://cdn.example.org/old.mp4'}]}),currentSources:()=>active};
  assert.deepEqual(readPlayers({getPlayers:()=>({player})},page)[0].sources.map(source=>source.src),[video.currentSrc]);
  video.mediaKeys={};
  assert.deepEqual(readPlayers({getPlayers:()=>({player})},page),[]);
});
test('manifest injects the Video.js reader in the page world and its event returns only source descriptors',()=>{
  const fs=require('node:fs'), path=require('node:path'), vm=require('node:vm');
  const manifest=require('../browser-extension/manifest.json');
  const script=manifest.content_scripts.find(entry=>entry.js.includes('player-sources.js'));
  assert.equal(script.world,'MAIN');
  assert.equal(script.run_at,'document_start');
  const listeners=new Map(), responses=[];
  const media={tagName:'VIDEO',currentSrc:'https://example.org/360.mp4',dispatchEvent:event=>responses.push(event)};
  const source={src:media.currentSrc,type:'video/mp4',res:'360',label:'360p',password:'ignored'};
  const context=vm.createContext({URL,document:{baseURI:page,addEventListener:(type,listener)=>listeners.set(type,listener)},
    window:{videojs:{getPlayers:()=>({player:{el:()=>media,options:()=>({sources:[source]})}})}},
    CustomEvent:class {constructor(type,options){this.type=type;this.detail=options.detail;}}});
  vm.runInContext(fs.readFileSync(path.join(__dirname,'../browser-extension/player-sources.js'),'utf8'),context);
  listeners.get('flowdm:query-player-sources')();
  assert.equal(responses[0].type,'flowdm:player-sources');
  assert.deepEqual(JSON.parse(responses[0].detail),[{src:media.currentSrc,type:'video/mp4',label:'360p',res:'360'}]);
});

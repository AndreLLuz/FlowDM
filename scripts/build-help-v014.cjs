// Offline, standalone HTML manual generated from the same catalogs embedded into the Win32 reader.
// No network, external dependencies, installers or use of third-party IDM content.
'use strict';
const fs = require('node:fs');
const path = require('node:path');
const root = path.resolve(__dirname, '..');
const esc = s => String(s).replaceAll('&','&amp;').replaceAll('<','&lt;').replaceAll('>','&gt;').replaceAll('"','&quot;');
const labels = {
  'pt-BR': {name:'Manual do FlowDM — gerenciador de downloads', contents:'Sumário', search:'Pesquisar ajuda...', back:'Voltar', print:'Imprimir', hide:'Ocultar', show:'Mostrar sumário', options:'Opções', intro:'Manual offline original do FlowDM • versão 0.1.4', previous:'Voltar à página anterior', lang:'Idioma'},
  'en-US': {name:'FlowDM — download manager manual', contents:'Contents', search:'Search help...', back:'Back', print:'Print', hide:'Hide', show:'Show contents', options:'Options', intro:'Original offline FlowDM manual • version 0.1.4', previous:'Back to the previous page', lang:'Language'}
};
function parse(file) {
 const lines=fs.readFileSync(file,'utf8').split(/\r?\n/);
 const pages=[]; let item=null;
 for(const line of lines) {
   const match=line.match(/^@@(\d+)\|(-?\d+)\|(.+)$/);
   if(match) {
     if(item) pages.push(item);
     item={id:Number(match[1]),parent:Number(match[2]),title:match[3],body:[]};
   } else if(item) item.body.push(line);
 }
 if(item) pages.push(item);
 if(pages.length!==19 || pages.some((x,i)=>x.id!==i || x.parent>=i)) {
   throw new Error('Invalid or incomplete help contents in '+file);
 }
 return pages;
}
function bodyHtml(text) {
 const output=[]; let kind='', buffer=[];
 function flush(){
  if(!buffer.length)return;
  if(kind==='ul'||kind==='ol')output.push('<'+kind+'>'+buffer.map(x=>'<li>'+esc(x)+'</li>').join('')+'</'+kind+'>');
  else output.push('<p>'+buffer.map(esc).join('<br>')+'</p>');
  buffer=[];kind='';
 }
 for(const raw of text.trim().split(/\r?\n/)) {
  const line=raw.trim();
  if(!line){flush();continue;}
  if(line.startsWith('## ')){flush();output.push('<h2>'+esc(line.slice(3))+'</h2>');continue;}
  let current='p',value=line;
  if(line.startsWith('- ')){current='ul';value=line.slice(2);}
  else if(/^\d+\. /.test(line)){current='ol';value=line.replace(/^\d+\. /,'');}
  if(kind!==current)flush();
  kind=current;buffer.push(value);
 }
 flush();
 return output.join('\n');
}
function build(locale) {
 const l=labels[locale], pages=parse(path.join(root,'help',locale,'manual.txt'));
 const nav=pages.map(t=>'<button type="button" class="topic depth'+(t.parent===-1?0:1)+'" data-id="'+t.id+'" aria-label="'+esc(t.title)+'">'+esc(t.title)+'</button>').join('\n');
 const articles=pages.map(t=>'<article class="page" data-page="'+t.id+'"><h1><span class="marker">▶</span> '+esc(t.title)+'</h1>'+bodyHtml(t.body.join('\n'))+'</article>').join('\n');
 const html=`<!doctype html>
<html lang="${locale}"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>${esc(l.name)}</title><link rel="icon" href="../favicon.ico">
<style>
:root{font:15px/1.55 "Segoe UI",Arial,sans-serif;color:#232323;background:white}*{box-sizing:border-box}body{margin:0}
header{height:53px;display:flex;align-items:center;gap:9px;padding:7px 13px;background:linear-gradient(#fcfcfc,#eaeaea);border-bottom:1px solid #b9b9b9}
header img{height:28px;width:28px;object-fit:contain}header strong{font-size:16px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
button{font:inherit;cursor:pointer}header button{padding:5px 11px;border:1px solid #c2c2c2;border-radius:3px;background:linear-gradient(white,#e8e8e8);color:#222}
header button:hover{background:#e4edf8}header .spacer{flex:1}
.wrap{display:flex;height:calc(100vh - 53px);min-height:360px}
aside{width:260px;flex-shrink:0;border-right:1px solid #c8c8c8;background:#f8f8f8;overflow:auto;padding:9px 5px}
aside h2{font-size:14px;margin:0 8px 8px}#search{margin:0 6px 12px;width:calc(100% - 12px);padding:6px;border:1px solid #bebebe}
.topic{display:block;border:0;background:transparent;width:100%;text-align:left;padding:5px 8px;color:#242424;border-radius:2px}
.topic.depth1{padding-left:23px;font-size:13.8px}.topic[hidden]{display:none}.topic:hover{background:#e0ecf9}.topic.active{background:#cce4ff;border-left:3px solid #2778c3;font-weight:600}
main{flex:1;overflow-y:auto;padding:18px 27px 90px;min-width:0;background:#fff}.page{display:none;max-width:1100px}.page.active{display:block}
h1{font-size:23px;font-weight:600;text-align:center;margin:0 0 24px;color:#242424}h1 .marker{color:#1b9846;font-size:17px}
h2{margin:24px 0 9px;color:#214c79;font-size:17px}p{margin:9px 0 14px}li{padding:2px 0}
.info{font-size:12px;color:#666;border-top:1px solid #ddd;margin-top:45px;padding-top:9px}
aside.collapsed{display:none}
@media(max-width:680px){aside{width:180px}main{padding:12px}header strong{max-width:130px}header button{font-size:12px;padding:4px}}
@media print{header,aside,.info{display:none!important}.wrap{height:auto;display:block}main{padding:0;overflow:visible}.page{display:none!important}.page.active{display:block!important}h1{margin:0 0 18px}}
</style></head>
<body><header><img alt="FlowDM" src="../favicon.ico"><strong>${esc(l.name)}</strong><button id="toggle" type="button">${esc(l.hide)}</button><button id="back" type="button">${esc(l.back)}</button><button id="print" type="button">${esc(l.print)}</button><div class="spacer"></div><label>${esc(l.lang)}: <select id="language"><option value="pt-BR">Português (Brasil)</option><option value="en-US">English</option></select></label></header>
<div class="wrap"><aside id="nav"><h2>${esc(l.contents)}</h2><input type="search" id="search" placeholder="${esc(l.search)}" aria-label="${esc(l.contents)}"><div id="chapters">${nav}</div></aside><main id="content">${articles}<p class="info">${esc(l.intro)}</p></main></div>
<script>
(()=>{'use strict';
const pages=[...document.querySelectorAll('.page')], buttons=[...document.querySelectorAll('.topic')], lang='${locale}';
const current=()=>{const n=Number(location.hash.slice(1));return Number.isInteger(n)&&n>=0&&n<pages.length?n:0;};
let previous=[];
function show(){const id=current();pages.forEach(p=>p.classList.toggle('active',Number(p.dataset.page)===id));buttons.forEach(b=>b.classList.toggle('active',Number(b.dataset.id)===id));document.querySelector('#content').scrollTop=0;document.title=buttons[id].textContent+' — ${esc(l.name)}';}
function choose(id){if(id===current())return;previous.push(current());location.hash='#'+id;show();}
buttons.forEach(b=>b.addEventListener('click',()=>choose(Number(b.dataset.id))));
document.querySelector('#back').addEventListener('click',()=>{if(previous.length)chooseBack();else history.back();});
function chooseBack(){const id=previous.pop();location.hash='#'+id;show();}
document.querySelector('#toggle').addEventListener('click',()=>{let n=document.querySelector('#nav');let hidden=n.classList.toggle('collapsed');document.querySelector('#toggle').textContent=hidden?'${esc(l.show)}':'${esc(l.hide)}';});
document.querySelector('#print').addEventListener('click',()=>window.print());
document.querySelector('#search').addEventListener('input',e=>{const v=e.target.value.toLocaleLowerCase();buttons.forEach((b,i)=>{b.hidden=!(b.textContent+' '+pages[i].textContent).toLocaleLowerCase().includes(v);});});
document.querySelector('#language').value=lang;
document.querySelector('#language').addEventListener('change',e=>{location.href='../'+e.target.value+'/index.html'+(location.hash||'#0');});
window.addEventListener('hashchange',show);if(!location.hash)history.replaceState(null,'','#0');show();
})();
</script></body></html>`;
 const destination=path.join(root,'help',locale,'index.html');
 fs.writeFileSync(destination,html,'utf8');
 console.log(locale+': '+pages.length+' chapters, '+Buffer.byteLength(html)+' bytes -> '+destination);
}
for(const locale of Object.keys(labels))build(locale);
const icon=path.join(root,'assets','fluxodm.ico');
fs.copyFileSync(icon,path.join(root,'help','favicon.ico'));
const releaseArg=process.argv.indexOf('--release-dir');
if(releaseArg>=0){
 const relative=process.argv[releaseArg+1];
 if(!relative)throw new Error('Expected directory after --release-dir');
 const dest=path.resolve(root,relative);
 const target=path.join(root,'target')+path.sep;
 if(!dest.toLowerCase().startsWith(target.toLowerCase()))throw new Error('Output must stay inside the project target directory');
 if(!fs.existsSync(path.join(dest,'fluxodm.exe')))throw new Error('Build fluxodm.exe first: '+dest);
 fs.cpSync(path.join(root,'help'),path.join(dest,'help'),{recursive:true,force:true});
 console.log('Help assets copied to '+path.join(dest,'help'));
}

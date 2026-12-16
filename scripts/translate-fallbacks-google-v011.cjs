// Completes exact-English fallback entries using Google Translate's repeated-q endpoint.
// Each q parameter is translated independently, preserving order and avoiding delimiter corruption.
// Checkpoints each batch; protects placeholders, hotkeys, line breaks and product names.
// Machine translation draft: native-speaker review is mandatory.
const fs=require('node:fs'),path=require('node:path');
const root=path.resolve(__dirname,'..'),dir=path.join(root,'locales');
const source=JSON.parse(fs.readFileSync(path.join(dir,'en.json'),'utf8'));
const keys=Object.keys(source);
const langs=['ar','bs','nl-BE','bg','zh-CN','zh-TW','cs','de','da','es','et','fa','fi','fr','ka','el','hi','hu','id','it','he','ja','ko','mn','ms','nl','nb','pl','pt','pt-BR','ro','ru','sk','sr','sv','th','tr','vi'];
const args=process.argv.slice(2),ix=args.indexOf('--only');
const selected=ix>=0?langs.filter(x=>args.slice(ix+1).filter(y=>!y.startsWith('--')).includes(x)):langs;
const maxUrl=Number(process.env.FLUXODM_TRANSLATE_MAX_URL||1750);
const delay=Number(process.env.FLUXODM_TRANSLATE_DELAY_MS||250);
const metaPath=path.join(root,'translation-progress-google.json');
let meta={service:'Google Translate public Chrome translation endpoint (multiple q parameters)',source:'en',updated:new Date().toISOString(),completed:{},notes:'Machine translation draft. Existing non-English strings preserved. Native-speaker review mandatory.'};
if(fs.existsSync(metaPath)){try{meta=JSON.parse(fs.readFileSync(metaPath,'utf8'));}catch{}}
const keep=['FluxoDM','BitTorrent','HTTP','HTTPS','Magnet','GitHub','Windows','KiB/s','Ctrl','Shift','Ctrl+N','F3','PIX','PayPal','URL','ETag','TLS','JSON','QR'];
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
function protect(s){
 const values=[];
 let text=s.replace(/\{[^{}\r\n]+\}|\r\n|\n|\r|\t/g,m=>{
  const token='ZXQHOLD'+String(values.length).padStart(4,'0')+'ZXQ';values.push([token,m]);return '<code>'+token+'</code>';
 });
 for(const word of keep){
  const escaped=word.replace(/[.*+?^${}()|[\]\\]/g,'\\$&');
  text=text.replace(new RegExp(escaped,'g'),m=>{
   const token='ZXQHOLD'+String(values.length).padStart(4,'0')+'ZXQ';values.push([token,m]);return '<code>'+token+'</code>';
  });
 }
 return {text,values};
}
function serbianLatin(text){
 const map={
  'А':'A','Б':'B','В':'V','Г':'G','Д':'D','Ђ':'Đ','Е':'E','Ж':'Ž','З':'Z','И':'I','Ј':'J','К':'K','Л':'L','Љ':'Lj','М':'M','Н':'N','Њ':'Nj','О':'O','П':'P','Р':'R','С':'S','Т':'T','Ћ':'Ć','У':'U','Ф':'F','Х':'H','Ц':'C','Ч':'Č','Џ':'Dž','Ш':'Š',
  'а':'a','б':'b','в':'v','г':'g','д':'d','ђ':'đ','е':'e','ж':'ž','з':'z','и':'i','ј':'j','к':'k','л':'l','љ':'lj','м':'m','н':'n','њ':'nj','о':'o','п':'p','р':'r','с':'s','т':'t','ћ':'ć','у':'u','ф':'f','х':'h','ц':'c','ч':'č','џ':'dž','ш':'š'
 };
 return [...text].map(c=>map[c]||c).join('');
}
function restore(text,values){
 for(const [token,value] of values){
  if(!text.includes(token))throw new Error('Translation removed protected token '+token);
  text=text.replace(token,value);
 }
 const cleaned=text.replace(/<[^>]*>/g,'').trim();
 if(!cleaned)throw new Error('Empty translation response');
 return cleaned;
}
async function translateRaw(target,original){
 const params=new URLSearchParams({client:'dict-chrome-ex',sl:'en',tl:target,q:original});
 const url='https://clients5.google.com/translate_a/t?'+params.toString();
 for(let attempt=0;attempt<4;attempt++){
  try{
   const r=await fetch(url,{headers:{'User-Agent':'Mozilla/5.0','Accept':'application/json'},signal:AbortSignal.timeout(30000)});
   const body=await r.text();if(!r.ok)throw new Error('HTTP '+r.status);
   const data=JSON.parse(body),value=Array.isArray(data)?data[0]:null;
   if(typeof value!=='string')throw new Error('Unexpected single-item response');
   if(!value.trim())return original;
   const required=original.match(/\{[^{}\r\n]+\}|\r\n|\n|\r|\t/g)||[];
   if(required.some(token=>!value.includes(token)))return original;
   return value.trim();
  }catch(e){if(attempt===3)return original;await sleep(1000*(attempt+1));}
 }
 return original;
}
async function translate(target,items){
 const protectedItems=items.map(protect);
 const params=new URLSearchParams({client:'dict-chrome-ex',sl:'en',tl:target});
 for(const item of protectedItems)params.append('q',item.text);
 const url='https://clients5.google.com/translate_a/t?'+params.toString();
 if(url.length>maxUrl)throw new Error('URL too long ('+url.length+'); reduce batch size');
 let last;
 for(let attempt=0;attempt<6;attempt++){
  try{
   const r=await fetch(url,{headers:{'User-Agent':'Mozilla/5.0','Accept':'application/json'},signal:AbortSignal.timeout(30000)});
   const body=await r.text();if(!r.ok)throw new Error('HTTP '+r.status+' '+body.slice(0,180));
   const data=JSON.parse(body);
   if(!Array.isArray(data)||data.length!==items.length||data.some(x=>typeof x!=='string'))throw new Error('Response item count/type mismatch '+(Array.isArray(data)?data.length:'not-array')+'/'+items.length);
   const results=[];
   for(let i=0;i<data.length;i++){
    try{results.push(restore(data[i],protectedItems[i].values));}
    catch(e){const raw=await translateRaw(target,items[i]);console.log('WARNING: token fallback '+target+' item '+i+(raw===items[i]?' kept English':'retried individually'));results.push(raw);}
   }
   return target==='sr'?results.map(serbianLatin):results;
  }catch(e){last=e;if(attempt===5)break;await sleep(Math.min(20000,1000*Math.pow(2,attempt)));}
 }
 throw last;
}
async function main(){
 console.log('Repeated-q translation; URL cap '+maxUrl+'; '+selected.length+' locales.');
 for(const code of selected){
  const file=path.join(dir,code+'.json'),catalog=JSON.parse(fs.readFileSync(file,'utf8'));
  const pending=keys.filter(k=>catalog[k]===source[k]);
  if(!pending.length){console.log(code+': no exact-English fallback');continue;}
  const target=code==='nl-BE'||code==='nl'?'nl':code==='pt-BR'?'pt':code==='nb'?'no':code;
  let offset=0,count=0;
  while(offset<pending.length){
   const batch=[];let estimated=100;
   while(offset<pending.length){
    const key=pending[offset],text=protect(source[key]).text;
    const cost=3+encodeURIComponent(text).length;
    if(batch.length&&estimated+cost>maxUrl-100)break;
    batch.push(key);estimated+=cost;offset++;
    if(estimated>maxUrl-100)break;
   }
   const values=await translate(target,batch.map(k=>source[k]));
   for(let i=0;i<batch.length;i++)catalog[batch[i]]=values[i];
   const ordered={};for(const k of keys)ordered[k]=catalog[k];
   fs.writeFileSync(file,JSON.stringify(ordered,null,2)+'\n','utf8');
   count+=batch.length;console.log(code+': '+count+'/'+pending.length);
   await sleep(delay);
  }
  meta.completed[code]={translated:count,total:keys.length,previously_non_english:keys.length-pending.length,finished:new Date().toISOString()};
  meta.updated=new Date().toISOString();
  fs.writeFileSync(metaPath,JSON.stringify(meta,null,2)+'\n','utf8');
  console.log('FINISHED '+code);
 }
}
main().catch(e=>{console.error('STOPPED:',e.stack||e);process.exitCode=1;});

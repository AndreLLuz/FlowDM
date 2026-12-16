const e=require('../locales/en.json');
const vals=Object.values(e).slice(0,10);
const q=vals.map((s,i)=>'<span id="k'+String(i).padStart(4,'0')+'">'+s.replace(/&/g,'&amp;').replace(/</g,'&lt;').replace(/>/g,'&gt;').replace(/\{[^{}]+\}|Ctrl\+N|FluxoDM|Magnet/g,'ZXQHOLD0000ZXQ')+'</span>').join(' ');
const u='https://clients5.google.com/translate_a/t?client=dict-chrome-ex&sl=en&tl=ka&q='+encodeURIComponent(q);
console.log('query',q.length,'url',u.length);
fetch(u,{headers:{'User-Agent':'Mozilla/5.0'},signal:AbortSignal.timeout(30000)}).then(r=>r.json()).then(data=>{
 const t=data[0];const ids=[...t.matchAll(/<span id="k(\d{4})">([\s\S]*?)<\/span>/gi)].map(m=>+m[1]);
 console.log('found',ids.length,'missing',Array.from({length:10},(_,i)=>i).filter(i=>!ids.includes(i)));console.log(t);
}).catch(e=>console.error(e.stack));

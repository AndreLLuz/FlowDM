const fs=require('node:fs');
const f='locales/sr.json',a=JSON.parse(fs.readFileSync(f,'utf8'));
Object.assign(a,{
 main_queue_name:'Glavna',
 toolbar:'Traka sa alatkama',
 font:'Font',
 magnet:'Magnet',
 github:'GitHub',
 video:'Video',
 torrents:'Torenti',
 enabled:'Uključeno',
 disabled:'Isključeno',
 'Imprimir':'Štampaj',
 'Restaurar':'Vrati',
 'Estado:':'Status:',
 'KBytes/seg':'KB/s',
 'seg':'sek.',
 'Dom':'Ned',
 'Qui':'Čet',
 'Sáb':'Sub',
 'Upload':'Slanje'
});
fs.writeFileSync(f,JSON.stringify(a,null,2)+'\n','utf8');
console.log('Serbian Latin labels reviewed.');

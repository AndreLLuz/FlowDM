const fs=require('node:fs');
const f='locales/es.json',a=JSON.parse(fs.readFileSync(f,'utf8'));
a.magnet='Magnet';
a.add_torrent='Agregar torrent / Magnet';
fs.writeFileSync(f,JSON.stringify(a,null,2)+'\n','utf8');
console.log('Spanish Magnet protocol label normalized.');

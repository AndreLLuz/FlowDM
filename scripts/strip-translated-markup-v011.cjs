const fs=require('node:fs'),path=require('node:path');
const dir=path.join(__dirname,'..','locales');
const en=JSON.parse(fs.readFileSync(path.join(dir,'en.json'),'utf8'));
let removed=0,empty=0;
for(const file of fs.readdirSync(dir).filter(x=>x.endsWith('.json'))){
 const full=path.join(dir,file),data=JSON.parse(fs.readFileSync(full,'utf8'));
 for(const key of Object.keys(data)){
  const before=data[key];
  const after=before.replace(/<[^>]*>/g,'').trim();
  if(after!==before){removed++;data[key]=after;}
  if(!data[key]){empty++;data[key]=en[key];console.log('Empty after cleanup; fallback:',file,key);}
 }
 fs.writeFileSync(full,JSON.stringify(data,null,2)+'\n','utf8');
}
console.log('Stripped translated HTML/code tags:',removed,'empty fallbacks:',empty);

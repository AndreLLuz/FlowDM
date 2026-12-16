const fs=require('node:fs'),path=require('node:path');
const dir=path.join(__dirname,'..','locales');
const en=JSON.parse(fs.readFileSync(path.join(dir,'en.json'),'utf8'));
let fixed=0;
for(const file of fs.readdirSync(dir).filter(x=>x.endsWith('.json')&&x!=='en.json')){
 const full=path.join(dir,file);let raw=fs.readFileSync(full,'utf8');
 // Recover from a literal backslash-n suffix left by a prior one-off PowerShell command.
 raw=raw.slice(0,raw.lastIndexOf('}')+1);
 const data=JSON.parse(raw);let changed=false;
 for(const key of Object.keys(data)){
  if(/ZXQ|QXZ/.test(data[key])||typeof data[key]!=='string'||!data[key].trim()){data[key]=en[key];changed=true;fixed++;console.log('Reset unresolved/empty entry:',file,key);}
 }
 fs.writeFileSync(full,JSON.stringify(data,null,2)+'\n','utf8');
}
console.log('Catalogs normalized; unresolved markers reset:',fixed);

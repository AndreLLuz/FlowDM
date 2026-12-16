// Normalize partially translated locale catalogs without inventing translations.
// Missing/invalid entries explicitly fall back to the reviewed English text.
const fs = require('node:fs');
const path = require('node:path');
const root = path.resolve(__dirname, '..', 'locales');
const source = fs.readFileSync(path.join(__dirname, '..', 'src/ui_i18n.rs'), 'utf8');
const section = source.split('const LANGUAGES:')[1].split('];')[0];
const codes = [...section.matchAll(/\(".*?",\s*"([^"]+)"\)/g)].map(m=>m[1]);
const en = JSON.parse(fs.readFileSync(path.join(root, 'en.json'), 'utf8'));
const placeholders = s => [...s.matchAll(/\{(\d+)\}/g)].map(m=>m[1]).sort().join(',');
for (const code of codes) {
  const file = path.join(root, code+'.json');
  const current = JSON.parse(fs.readFileSync(file,'utf8'));
  let missing=0,invalid=0;
  const complete = {};
  for(const [key, fallback] of Object.entries(en)) {
    const v=current[key];
    if(typeof v !== 'string' || !v.trim()) {complete[key]=fallback;missing++;continue;}
    if(placeholders(v)!==placeholders(fallback) ||
       /ZXQ|QXZ/.test(v) ||
       (fallback.includes('\t') && !v.endsWith(fallback.split('\t')[1]))) {
      complete[key]=fallback;invalid++;continue;
    }
    complete[key]=v;
  }
  fs.writeFileSync(file,JSON.stringify(complete,null,2)+'\n','utf8');
  console.log(code+': '+Object.keys(complete).length+' keys; filled '+missing+'; corrected '+invalid);
}
if(codes.length!==39)throw Error('Expected 39 languages, got '+codes.length);

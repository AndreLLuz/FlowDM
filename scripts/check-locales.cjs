// Offline localization validator; no external dependencies or network.
const fs=require('node:fs');
const path=require('node:path');
const root=path.resolve(__dirname,'..');
const i18n=fs.readFileSync(path.join(root,'src/ui_i18n.rs'),'utf8');
const codes=[...i18n.matchAll(/\("[^"]+", "([^"]+)"\)/g)].map(m=>m[1]);
const base=JSON.parse(fs.readFileSync(path.join(root,'locales/pt-BR.json'),'utf8'));
const keys=Object.keys(base).sort();
const parameters=s=>[...s.matchAll(/\{(\d+)\}/g)].map(m=>m[1]).sort().join(',');
for(const code of codes){
 const catalog=JSON.parse(fs.readFileSync(path.join(root,'locales',code+'.json'),'utf8'));
 if(JSON.stringify(Object.keys(catalog).sort())!==JSON.stringify(keys))throw Error(code+': different keys');
 for(const key of keys){
  const value=catalog[key];
  if(typeof value!=='string'||!value.trim())throw Error(code+': empty '+key);
  if(parameters(value)!==parameters(base[key]))throw Error(code+': parameters '+key);
  if(/ZXQ|QXZ/.test(value))throw Error(code+': unresolved translation marker');
  if(base[key].includes('\t')&&!value.endsWith(base[key].split('\t')[1]))throw Error(code+': keyboard shortcut '+key);
 }
 console.log(code+': '+keys.length+' strings OK');
}
for(const file of fs.readdirSync(path.join(root,'src')).filter(n=>/^ui.*\.rs$/.test(n))){
 const source=fs.readFileSync(path.join(root,'src',file),'utf8');
 for(const match of source.matchAll(/\bui_(?:text|format)\(\s*("(?:[^"\\]|\\.)*")/g)){
  const key=JSON.parse(match[1]);if(!(key in base))throw Error(file+': missing literal '+key);
 }
}
if(codes.length!==39)throw Error('Expected 39 active language indices');
console.log('All locale catalogs, placeholders, shortcuts and UI literal references passed.');

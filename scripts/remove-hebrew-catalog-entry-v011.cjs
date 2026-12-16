const fs=require('node:fs');
const p='src/ui_i18n.rs';
let s=fs.readFileSync(p,'utf8');
const before=s;
s=s.replace(/^\s*\([^\n]*, "he"\),\r?\n/m,'');
if(s===before)throw new Error('Hebrew entry not found');
fs.writeFileSync(p,s,'utf8');
console.log('Removed Hebrew from the visible language catalog.');

const fs=require('fs'),path=require('path');
const root=path.resolve(__dirname,'..');
const KEY='Pasta de destino inv\u00e1lida.';
const AFTER='  "Pasta ja usada por outro torrent.":';
const T={'ar':'\u0645\u062c\u0644\u062f \u0627\u0644\u0648\u062c\u0647\u0629 \u063a\u064a\u0631 \u0635\u0627\u0644\u062d.','bg':'\u041d\u0435\u0432\u0430\u043b\u0438\u0434\u043d\u0430 \u0446\u0435\u043b\u0435\u0432\u0430 \u043f\u0430\u043f\u043a\u0430.','bs':'Neva\u017ee\u0107a odredi\u0161na fascikla.','cs':'Neplatn\u00e1 c\u00edlov\u00e1 slo\u017eka.','da':'Ugyldig destinationsmappe.','de':'Ung\u00fcltiger Zielordner.','el':'\u039c\u03b7 \u03ad\u03b3\u03ba\u03c5\u03c1\u03bf\u03c2 \u03c6\u03ac\u03ba\u03b5\u03bb\u03bf\u03c2 \u03c0\u03c1\u03bf\u03bf\u03c1\u03b9\u03c3\u03bc\u03bf\u03cd.','en':'Invalid destination folder.','es':'Carpeta de destino no v\u00e1lida.','et':'Sihtkaust on vigane.','fa':'\u067e\u0648\u0634\u0647 \u0645\u0642\u0635\u062f \u0646\u0627\u0645\u0639\u062a\u0628\u0631 \u0627\u0633\u062a.','fi':'Virheellinen kohdekansio.','fr':'Dossier de destination non valide.','he':'\u05ea\u05d9\u05e7\u05d9\u05d9\u05ea \u05d4\u05d9\u05e2\u05d3 \u05d0\u05d9\u05e0\u05d4 \u05d7\u05d5\u05e7\u05d9\u05ea.','hi':'\u0917\u0902\u0924\u0935\u094d\u092f \u092b\u093c\u094b\u0932\u094d\u0921\u0930 \u0905\u092e\u093e\u0928\u094d\u092f \u0939\u0948\u0964','hu':'\u00c9rv\u00e9nytelen c\u00e9lmappa.','id':'Folder tujuan tidak valid.','it':'Cartella di destinazione non valida.','ja':'\u4fdd\u5b58\u5148\u30d5\u30a9\u30eb\u30c0\u30fc\u304c\u7121\u52b9\u3067\u3059\u3002','ka':'\u10d3\u10d0\u10dc\u10d8\u10e8\u10dc\u10e3\u10da\u10d4\u10d1\u10d8\u10e1 \u10e1\u10d0\u10e5\u10d0\u10e6\u10d0\u10da\u10d3\u10d4 \u10d0\u10e0\u10d0\u10e1\u10ec\u10dd\u10e0\u10d8\u10d0.','ko':'\ub300\uc0c1 \ud3f4\ub354\uac00 \uc62c\ubc14\ub974\uc9c0 \uc54a\uc2b5\ub2c8\ub2e4.','ms':'Folder destinasi tidak sah.','mn':'\u0425\u0430\u0434\u0433\u0430\u043b\u0430\u0445 \u0445\u0430\u0432\u0442\u0430\u0441 \u0431\u0443\u0440\u0443\u0443 \u0431\u0430\u0439\u043d\u0430.','nb':'Ugyldig m\u00e5lmappe.','nl':'Ongeldige doelmap.','nl-BE':'Ongeldige doelmap.','pl':'Nieprawid\u0142owy folder docelowy.','pt':'Pasta de destino inv\u00e1lida.','pt-BR':'Pasta de destino inv\u00e1lida.','ro':'Folder de destina\u021bie nevalid.','ru':'\u041d\u0435\u0434\u043e\u043f\u0443\u0441\u0442\u0438\u043c\u0430\u044f \u043f\u0430\u043f\u043a\u0430 \u043d\u0430\u0437\u043d\u0430\u0447\u0435\u043d\u0438\u044f.','sk':'Neplatn\u00fd cie\u013eov\u00fd prie\u010dinok.','sr':'Neispravan odredi\u0161ni direktorijum.','sv':'Ogiltig m\u00e5lmapp.','th':'\u0e42\u0e1f\u0e25\u0e40\u0e14\u0e2d\u0e23\u0e4c\u0e1b\u0e25\u0e32\u0e22\u0e17\u0e32\u0e07\u0e44\u0e21\u0e48\u0e16\u0e39\u0e01\u0e15\u0e49\u0e2d\u0e07','tr':'Hedef klas\u00f6r ge\u00e7ersiz.','vi':'Th\u01b0 m\u1ee5c \u0111\u00edch kh\u00f4ng h\u1ee3p l\u1ec7.','zh-CN':'\u76ee\u6807\u6587\u4ef6\u5939\u65e0\u6548\u3002','zh-TW':'\u76ee\u7684\u8cc7\u6599\u593e\u7121\u6548\u3002'};
let n=0;
for(const [code,val] of Object.entries(T)){
  const f=path.join(root,'locales',code+'.json');
  let s=fs.readFileSync(f,'utf8');
  if(s.includes('"'+KEY+'"')) continue;
  const i=s.indexOf(AFTER); if(i<0) throw Error('anchor '+code);
  const e=s.indexOf('\r\n',i); if(e<0) throw Error('eol '+code);
  const line='\r\n  '+JSON.stringify(KEY)+': '+JSON.stringify(val)+',';
  s=s.slice(0,e)+line+s.slice(e);
  fs.writeFileSync(f,s,'utf8'); n++;
}
console.log('locale files patched:',n);
const swaps=[
 ['src/ui_torrent.rs','FluxoDM 0.1.1','FluxoDM 0.1.2'],
 ['src/ui_queues.rs','FluxoDM 0.1.1','FluxoDM 0.1.2'],
 ['src/browser_bridge.rs','v0.1.1','v0.1.2'],
 ['help/pt-BR/manual.txt','instalada: 0.1.1.','instalada: 0.1.2.'],
 ['help/en-US/manual.txt','Version: 0.1.1.','Version: 0.1.2.'],
 ['help/pt-BR/index.html','instalada: 0.1.1.','instalada: 0.1.2.'],
 ['help/pt-BR/index.html','vers\u00e3o 0.1.1','vers\u00e3o 0.1.2'],
 ['help/en-US/index.html','Version: 0.1.1.','Version: 0.1.2.'],
 ['help/en-US/index.html','version 0.1.1','version 0.1.2'],
 ['scripts/build-help-v011.cjs','vers\u00e3o 0.1.1','vers\u00e3o 0.1.2'],
 ['scripts/build-help-v011.cjs','version 0.1.1','version 0.1.2'],
];
for(const f of fs.readdirSync(path.join(root,'locales')).filter(x=>x.endsWith('.json'))) swaps.push(['locales/'+f,'FluxoDM 0.1.1','FluxoDM 0.1.2']);
let c=0;
for(const [rel,a,b] of swaps){
  const f=path.join(root,rel); let s=fs.readFileSync(f,'utf8');
  if(!s.includes(a)) continue;
  s=s.split(a).join(b); fs.writeFileSync(f,s,'utf8'); c++;
}
console.log('version swaps applied in files:',c);
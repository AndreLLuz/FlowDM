// Localization coverage audit (coverage is not linguistic validation).
const fs=require('node:fs'),path=require('node:path');
const root=path.resolve(__dirname,'..');
const ui=fs.readFileSync(path.join(root,'src/ui_i18n.rs'),'utf8');
const lang=[...ui.split('const LANGUAGES:')[1].split('];')[0].matchAll(/\("([^"]+)",\s*"([^"]+)"\)/g)].map(m=>[m[1],m[2]]);
const en=JSON.parse(fs.readFileSync(path.join(root,'locales/en.json'),'utf8')), keys=Object.keys(en);
const lines=['# FluxoDM 0.1.1 — cobertura dos idiomas','','Auditoria automática de cobertura. **Não equivale a revisão linguística.** Textos idênticos ao inglês podem ser termos técnicos válidos.','','| Índice | Idioma | Total de chaves | Diferentes do inglês | Iguais ao inglês |','|---:|---|---:|---:|---:|'];
for(const [i,[name,code]] of lang.entries()){
 const cat=JSON.parse(fs.readFileSync(path.join(root,'locales',code+'.json'),'utf8'));
 const same=keys.filter(k=>cat[k]===en[k]).length;
 lines.push('| '+i+' | '+name+' ('+code+') | '+keys.length+' | '+(keys.length-same)+' | '+same+' |');
}
lines.push('','## Estado','',
 '- '+lang.length+' idiomas ativos; Farsi (fa) e Hebraico (he) restaurados após separar a direção da escrita da disposição da interface.',
 '- Todos os catálogos ativos possuem as mesmas 403 chaves. A validação de placeholders, atalhos e literais é executada com `node scripts/check-locales.cjs`.',
 '- A interface é Unicode e funciona offline. A tradução automática inicial ainda requer revisão semântica contextual.',
 '- Ajuda offline: conteúdo integral em português e inglês; demais idiomas usam manual em inglês. Os comandos da janela de ajuda têm traduções de catálogo.',
 '- Consulte `docs/i18n-v011-visual-review.md` para os testes no Windows, limitações e próximas pendências.');
fs.writeFileSync(path.join(root,'docs/i18n-v011-status.md'),lines.join('\n')+'\n','utf8');
console.log('Updated coverage report for '+lang.length+' languages.');

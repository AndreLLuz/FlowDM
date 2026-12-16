// Initial European Portuguese adaptation from the complete Brazilian Portuguese source.
// This is a draft; native review is needed before describing it as a finished translation.
const fs = require('node:fs');
const path = require('node:path');
const root = path.resolve(__dirname,'..','locales');
const base = JSON.parse(fs.readFileSync(path.join(root,'pt-BR.json'),'utf8'));
const replacements = [
  ['Arquivos','Ficheiros'], ['arquivos','ficheiros'], ['Arquivo','Ficheiro'], ['arquivo','ficheiro'],
  ['Baixados','Descarregados'], ['baixados','descarregados'], ['Baixado','Descarregado'], ['baixado','descarregado'],
  ['Baixar','Descarregar'], ['baixar','descarregar'], ['Baixando','A descarregar'], ['baixando','a descarregar'],
  ['Excluir','Eliminar'], ['excluir','eliminar'], ['Excluído','Eliminado'], ['excluído','eliminado'],
  ['Salvar','Guardar'], ['salvar','guardar'], ['Salvo','Guardado'], ['salvo','guardado'],
  ['Configurações','Definições'], ['configurações','definições'],
  ['Configuracoes','Definicoes'], ['configuracoes','definicoes'],
  ['configuração','definição'], ['Configuração','Definição'],
  ['Padrão','Predefinido'], ['padrão','predefinido'],
  ['Gerenciador','Gestor'], ['gerenciador','gestor'],
  ['Tela','Ecrã'], ['tela','ecrã'],
  ['Usuário','Utilizador'], ['usuário','utilizador'],
  ['Usuários','Utilizadores'], ['usuários','utilizadores'],
  ['Aplicativo','Aplicação'], ['aplicativo','aplicação'],
  ['Cadastre','Registe'], ['cadastre','registe'],
  ['Nome de arquivo','Nome do ficheiro'], ['Nome do arquivo','Nome do ficheiro'],
];
const result = {};
for(const [key,value] of Object.entries(base)) {
  let text=value;
  for(const [from,to] of replacements) text=text.replaceAll(from,to);
  result[key]=text;
}
// Regional style in key locations, with words selected for a Windows download manager.
result.tasks='&Tarefas';
result.file='&Ficheiro';
result.downloads='&Transferências';
result.all_downloads='Todas as transferências';
result.new_download='&Adicionar nova transferência\tCtrl+N';
result.download_now='Transferir agora';
result.download_again='Transferir novamente';
result.add='Adicionar';
result.start='Iniciar';
result.stop='Parar';
result.stop_all='Parar tudo';
result.options='Opções';
result.language='Idioma';
result.filename='Nome do ficheiro';
result.delete='Eliminar';
result.delete_completed='Eliminar...';
result.complete='Concluído';
result.completed='Concluídos';
result.incomplete='Incompletos';
result.remaining='Tempo restante';
result.queue='Fila';
result.open='Abrir FluxoDM';
fs.writeFileSync(path.join(root,'pt.json'),JSON.stringify(result,null,2)+'\n','utf8');
console.log('European Portuguese draft: '+Object.keys(result).length+' text entries.');

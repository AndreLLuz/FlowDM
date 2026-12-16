// Draft Spanish completion for text left in English by an earlier batch.
// Keep placeholders in the normalized {0}, {1} form.
const fs = require('node:fs');
const file = require('node:path').join(__dirname, '..', 'locales', 'es.json');
const catalog = JSON.parse(fs.readFileSync(file, 'utf8'));
const translations = {
  "Aguardando operações de rede terminarem; arquivos parciais serão preservados.": "Esperando a que finalicen las operaciones de red; se conservarán los archivos parciales.",
  "Fila {}: {} | {} ativo(s) | limite {} | {} pendente(s)": "Cola {0}: {1} | {2} activo(s) | límite {3} | {4} pendiente(s)",
  "{:02}. Tarefa #{}": "{0}. Tarea n.º {1}",
  "Fila {}": "Cola {0}",
  "Não foi possível salvar as filas: {e}": "No se pudieron guardar las colas: {0}",
  "Não foi possível salvar: {e}": "No se pudo guardar: {0}",
  "Arquivo anterior de filas inválido: gravação bloqueada para preservá-lo.": "El archivo de colas anterior no es válido; se ha bloqueado la escritura para conservarlo.",
  "FluxoDM — filas": "FluxoDM — colas",
  "Selecione a fila padrão.": "Seleccione la cola predeterminada.",
  "Revise o nome, os limites (1 a 16), os horários HH:MM e a pasta da categoria. A pasta deve existir.": "Revise el nombre, los límites (1 a 16), las horas HH:MM y la carpeta de la categoría. La carpeta debe existir.",
  "Limite de 8 filas atingido.": "Se ha alcanzado el límite de 8 colas.",
  "A fila Principal não pode ser excluída.": "No se puede eliminar la cola Principal.",
  "Selecione na lista principal um download HTTP/HTTPS que não esteja em execução.": "Seleccione en la lista principal una descarga HTTP/HTTPS que no esté en ejecución.",
  "Selecione um download na lista principal.": "Seleccione una descarga en la lista principal.",
  "FluxoDM 0.1.1 — Filas, categorias e agendamento": "FluxoDM 0.1.1 — Colas, categorías y programación",
  "Filas de downloads": "Colas de descargas",
  "Nova fila": "Nueva cola",
  "Excluir fila": "Eliminar cola",
  "Arquivos / ordem de prioridade": "Archivos / orden de prioridad",
  "Subir": "Subir",
  "Descer": "Bajar",
  "Configurações da fila selecionada": "Configuración de la cola seleccionada",
  "Nome": "Nombre",
  "Simultâneos (fila)": "Simultáneas (cola)",
  "Iniciar esta fila automaticamente ao abrir o FluxoDM": "Iniciar esta cola automáticamente al abrir FluxoDM",
  "Iniciar às (HH:MM)": "Iniciar a las (HH:MM)",
  "Parar às (HH:MM)": "Detener a las (HH:MM)",
  "Dias válidos para o agendamento:": "Días válidos para la programación:",
  "Dom": "Dom",
  "Seg": "Lun",
  "Ter": "Mar",
  "Qua": "Mié",
  "Qui": "Jue",
  "Sex": "Vie",
  "Sáb": "Sáb",
  "Máximo simultâneo global": "Máximo global de descargas simultáneas",
  "Fila padrão": "Cola predeterminada",
  "Pastas por categoria (a pasta precisa existir)": "Carpetas por categoría (la carpeta debe existir)",
  "Novos arquivos sugerem categoria pela extensão; alterar a pasta não move arquivos antigos.": "Los archivos nuevos sugieren una categoría según su extensión; cambiar la carpeta no mueve los archivos anteriores.",
  "Mover download selecionado da lista principal para esta fila": "Mover la descarga seleccionada de la lista principal a esta cola",
  "Salvar ajustes": "Guardar ajustes",
  "Tarefa #{id} - {}\\r\\n{}": "Tarea n.º {0} - {1}\\r\\n{2}",
  "Nao foi possivel preparar torrent: {e:#}": "No se pudo preparar el torrent: {0}",
  "Retomada segura indisponivel: {e:#}": "Reanudación segura no disponible: {0}",
  "BitTorrent: {} arquivo(s)": "BitTorrent: {0} archivo(s)",
  "BitTorrent: enviado {}": "BitTorrent: enviados {0}",
  "Link magnet ou caminho absoluto de um arquivo .torrent:": "Enlace magnet o ruta absoluta de un archivo .torrent:",
  "Nova pasta de destino (uma por tarefa):": "Nueva carpeta de destino (una por tarea):",
  "Ler metadados": "Leer metadatos",
  "Nova tarefa": "Nueva tarea",
  "Arquivos: Ctrl+clique seleciona individualmente; Shift seleciona intervalo.": "Archivos: Ctrl+clic selecciona individualmente; Mayús selecciona un intervalo.",
  "Limites em KiB/s (0 = ilimitado):": "Límites en KiB/s (0 = ilimitado):",
  "Aplicar": "Aplicar",
  "Iniciar selecionados": "Iniciar seleccionados",
  "BitTorrent envia partes enquanto baixa; ao concluir, o envio e parado.": "BitTorrent envía partes durante la descarga; al completarla, se detiene el envío.",
  "Nova tarefa: informe uma origem e leia os metadados. Cada tarefa aparece na lista principal.": "Nueva tarea: indique una fuente y lea los metadatos. Cada tarea aparecerá en la lista principal.",
  "Fechar janela": "Cerrar ventana",
  "Informe a origem e clique em Ler metadados. Downloads existentes continuam em paralelo.": "Indique la fuente y haga clic en Leer metadatos. Las descargas existentes continuarán en paralelo.",
  "Limites invalidos. Use valores de 0 a 4194303 KiB/s.": "Límites no válidos. Utilice valores de 0 a 4194303 KiB/s.",
  "Pasta ja usada por outro torrent.": "Otro torrent ya utiliza esta carpeta.",
  "Torrent: preparando metadados": "Torrent: preparando metadatos",
  "Selecione ao menos um arquivo.": "Seleccione al menos un archivo.",
  "Iniciando transferencia e verificando pecas...": "Iniciando transferencia y verificando piezas...",
  "Indices de arquivo alterados; escolha novamente.": "Los índices de archivos han cambiado; vuelva a seleccionar.",
  "Torrent restaurado - iniciar manualmente para verificar pecas": "Torrent restaurado: inícielo manualmente para verificar las piezas",
  "Nao foi possivel abrir este arquivo ou pasta. Confira se o destino ainda existe.": "No se pudo abrir este archivo o carpeta. Compruebe que el destino siga existiendo.",
  "Ctrl+N adiciona um novo download HTTP/HTTPS.": "Ctrl+N agrega una nueva descarga HTTP/HTTPS.",
  "Passe o mouse sobre um botão desativado para ler a explicação.": "Pase el cursor sobre un botón desactivado para leer su explicación.",
  "Excluir remove o registro da lista, não o arquivo baixado.": "Eliminar quita el registro de la lista, no el archivo descargado.",
  "Agende dias e horários das filas e mantenha o FluxoDM aberto.": "Programe los días y horarios de las colas y mantenga FluxoDM abierto.",
  "Um ETag forte ajuda a proteger a retomada segura de downloads.": "Un ETag fuerte ayuda a proteger la reanudación segura de las descargas.",
  "Para Torrent, escolha uma pasta nova e vazia.": "Para Torrent, elija una carpeta nueva y vacía.",
  "Use Visualizar para alterar tamanho dos botões e idioma.": "Use el menú Ver para cambiar el tamaño de los botones y el idioma."
};
const special = Object.keys(catalog).find(k=>k.startsWith('Tarefa #{id} - '));
if(!special) throw new Error('Special task key is missing');
catalog[special] = 'Tarea n.º {0} - {1}' + String.fromCharCode(13,10) + '{2}';
delete translations[Object.keys(translations).find(k=>k.startsWith('Tarefa #{id} - '))];
for(const [key,value] of Object.entries(translations)){
  if(!(key in catalog)) throw new Error('Key not found: '+key);
  catalog[key]=value;
}
catalog.downloads = '&Descargas';
fs.writeFileSync(file,JSON.stringify(catalog,null,2)+'\n','utf8');
console.log('Spanish: '+Object.keys(translations).length+' translations updated.');

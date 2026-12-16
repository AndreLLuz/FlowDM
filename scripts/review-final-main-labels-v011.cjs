// Short, natural labels from the complete 37-language main-window review.
const fs=require('node:fs'),path=require('node:path'),root=path.resolve(__dirname,'..');
const changes={
 de:{support_toolbar:'Unterstützen',Apoie:'Unterstützen',theme:'Thema',queue:'Warteschlange',stop_all:'Alle stoppen',start_queue:'Warteschl. an',stop_queue:'Warteschl. aus',schedule:'Zeitplan',last_attempt:'Letzter Versuch'},
 'nl-BE':{support_toolbar:'Steun',Apoie:'Steun',add:'Toevoegen',magnet:'Magnet',options:'Opties',schedule:'Planning',theme:'Thema',categories:'Categorieën',size:'Grootte',documents:'Documenten',programs:"Programma's",video:'Video',torrents:'Torrents',tasks_category:'Taken',start_queue:'Start wachtrij',stop_queue:'Stop wachtrij'},
 fr:{options:'Options',start_queue:'Lancer la file',stop_queue:'Arrêter la file'},
 ko:{delete_completed:'완료 삭제'},
 ru:{start_queue:'Пуск очереди',stop_queue:'Стоп очереди'},
 bg:{start_queue:'Пуск опашка',stop_queue:'Стоп опашка',stop_all:'Стоп всички'},
 ka:{start_queue:'რიგის გაშვ.',stop_queue:'რიგის შეჩ.'},
 sk:{queue:'Fronta',help:'&Pomoc',compressed:'Archívy',start_queue:'Spustiť frontu',stop_queue:'Zastaviť frontu'},
 fi:{queue:'Jono'},
};
for(const [code,entries] of Object.entries(changes)){const file=path.join(root,'locales',code+'.json'),cat=JSON.parse(fs.readFileSync(file,'utf8'));for(const [key,value] of Object.entries(entries)){if(!(key in cat))throw Error(code+'/'+key);cat[key]=value;}fs.writeFileSync(file,JSON.stringify(cat,null,2)+'\n','utf8');}

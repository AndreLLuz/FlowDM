// Provisional French UI core translation. Human language review remains necessary.
const fs=require('node:fs'), path=require('node:path');
const root=path.resolve(__dirname,'..','locales'), file=path.join(root,'fr.json');
const fr=JSON.parse(fs.readFileSync(file,'utf8'));
const change={
 tasks:"&Tâches",file:"&Fichier",downloads:"&Téléchargements",
 new_download:"&Ajouter un téléchargement\tCtrl+N",add_torrent:"Ajouter un torrent / Magnet",
 add_batch:"Ajouter des téléchargements par lot",
 add_clipboard_batch:"Ajouter des téléchargements par lot depuis le presse-papiers",
 site_capture:"Démarrer la capture du site",link_grabber:"Afficher le collecteur de liens",
 export:"Exporter",export_flux:"Vers un fichier d'exportation FluxoDM",export_text:"Vers un fichier texte",
 import:"Importer",import_flux:"Depuis un fichier d'exportation FluxoDM",import_text:"Depuis un fichier texte",
 exit:"Quitter",erase:"Supprimer",download_now:"Télécharger maintenant",download_again:"Télécharger à nouveau",
 about:"À propos de FluxoDM",help_index:"Sommaire de l'aide",help_tutorials:"Tutoriels",
 help_schedule:"Planification des files d'attente",help_torrent:"Aide Torrent et Magnet",
 help_tip:"Astuce du jour...",help_site:"Site web de FluxoDM",help_contact:"Nous contacter",
 help_updates:"Rechercher des mises à jour...",help_share:"Recommander à un ami",
 sort_start_date:"Date de début",sort_filename:"Nom du fichier",sort_size:"Taille",
 sort_progress:"Progression",sort_remaining:"Temps restant",sort_rate:"Vitesse de transfert",
 sort_description:"Description",sort_path:"Chemin",sort_reference:"Référence",
 sort_web_page:"Page web principale",open:"Ouvrir FluxoDM",
 unknown:"Inconnu",current_session:"Session en cours",demonstration:"Démonstration",
 main_queue_name:"Principale",sync_queue_name:"Synchronisation",
 view:"&Affichage",help:"&Aide",hide_categories:"Masquer les catégories",
 organize:"Trier les fichiers par...",toolbar:"Barre d'outils",
 tray_icon:"Icône FluxoDM dans la zone de notification",
 startup:"Démarrer automatiquement avec Windows",custom_urls:"Personnaliser la liste des URL...",
 dark_mode:"Activer le mode sombre",font:"Police",language:"Langue",
 choose_font:"Choisir une police...",default_font:"Rétablir la police par défaut",
 large_buttons:"Grands boutons",small_buttons:"Petits boutons",
 tray_3d:"Style 3D",tray_classic:"Style classique",tray_none:"Ne pas afficher",
 add:"Ajouter",magnet:"Magnet",start:"Démarrer",stop:"Arrêter",
 stop_all:"Tout arrêter",delete:"Supprimer",delete_completed:"Supprimer...",
 options:"Options",schedule:"Planifier",start_queue:"Démarrer la file",
 stop_queue:"Arrêter la file",theme:"Thème",github:"GitHub",support_toolbar:"Soutenir",
 categories:"Catégories",all_downloads:"Tous les téléchargements",
 incomplete:"Incomplets",completed:"Terminés",tasks_category:"Tâches",
 compressed:"Archives",documents:"Documents",music:"Musique",programs:"Programmes",
 video:"Vidéos",torrents:"Torrents",filename:"Nom du fichier",queue:"File d'attente",
 size:"Taille",progress:"Progression",remaining:"Temps restant",transfer_rate:"Vitesse de transfert",
 last_attempt:"Dernière tentative",description:"Description",start_date:"Date de début",
 path:"Chemin",reference:"Référence",web_page:"Page web principale",
 paused:"En pause",queued:"En attente",complete:"Terminé",cancelled:"Annulé",
 receiving:"Réception...",stop_download:"Arrêter le téléchargement",
 pause_all:"Tout mettre en pause",delete_all_completed:"Supprimer tous les téléchargements terminés",
 find:"Rechercher (Ctrl+F)",find_next:"Rechercher le suivant (F3)",
 start_main_queue:"Démarrer la file principale",start_sync_queue:"Démarrer la file de synchronisation",
 stop_main_queue:"Arrêter la file principale",stop_sync_queue:"Arrêter la file de synchronisation",
 enabled:"Activé",disabled:"Désactivé",speed_settings:"Paramètres...",
 speed_limiter:"Limiteur de vitesse",toolbar_large:"Grands boutons",toolbar_small:"Petits boutons",
 "Apoie":"Soutenir","Apoie o FluxoDM...":"Soutenir FluxoDM...",
 "Seja um colaborador":"Devenir contributeur","Agradecimentos":"Remerciements",
 "Não foi possível abrir o navegador.":"Impossible d'ouvrir le navigateur.",
 "Manual do Flux Download Manager":"Manuel de Flux Download Manager",
 "Ocultar":"Masquer","Voltar":"Retour","Imprimir":"Imprimer","Opções":"Options"
};
for(const [key,value] of Object.entries(change)){
 if(!(key in fr))throw Error('Missing source key: '+key);
 fr[key]=value;
}
fs.writeFileSync(file,JSON.stringify(fr,null,2)+'\n','utf8');
console.log('French core translated: '+Object.keys(change).length+' keys.');

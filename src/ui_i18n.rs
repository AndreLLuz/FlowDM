// Language catalog for Flux Download Manager.
// The catalog intentionally exposes the IDM language list; only fully translated
// locales are selectable until their UI strings have been reviewed.
const LANGUAGES: [(&str, &str); 39] = [
    ("English", "en"),
    ("Arabic", "ar"),
    ("Bosnian", "bs"),
    ("Belgian Dutch", "nl-BE"),
    ("Bulgarian", "bg"),
    ("简体中文", "zh-CN"),
    ("正體中文", "zh-TW"),
    ("Czech", "cs"),
    ("German", "de"),
    ("Dansk", "da"),
    ("Spanish", "es"),
    ("Estonian", "et"),
    ("Farsi", "fa"),
    ("Finnish", "fi"),
    ("Français", "fr"),
    ("Georgian", "ka"),
    ("Greek", "el"),
    ("Hindi", "hi"),
    ("Hungarian", "hu"),
    ("Indonesian", "id"),
    ("Italiano", "it"),
    ("עברית", "he"),
    ("Japanese", "ja"),
    ("Korean(한국어)", "ko"),
    ("Mongolian", "mn"),
    ("Malay", "ms"),
    ("Dutch", "nl"),
    ("Norwegian(Bokmål)", "nb"),
    ("Polski", "pl"),
    ("Português", "pt"),
    ("Português(Brasil)", "pt-BR"),
    ("Romanian", "ro"),
    ("Russian", "ru"),
    ("Slovak", "sk"),
    ("Serbian", "sr"),
    ("Swedish", "sv"),
    ("Thai (ไทย)", "th"),
    ("Türkçe", "tr"),
    ("Tiếng Việt", "vi"),
];

fn tr(language: u8, key: &'static str) -> &'static str {
    if language == 0 {
        match key {
            "tasks" => "&Tasks", "file" => "&File", "downloads" => "&Downloads",
            "new_download" => "&Add new download\tCtrl+N", "add_torrent" => "Add torrent / Magnet",
            "add_batch" => "Add batch download", "add_clipboard_batch" => "Add batch download from clipboard",
            "site_capture" => "Start site capture", "link_grabber" => "Show link grabber",
            "export" => "Export", "export_flux" => "To FluxDM export file", "export_text" => "To text file",
            "import" => "Import", "import_flux" => "From FluxDM export file", "import_text" => "From text file",
            "exit" => "Exit", "erase" => "Delete", "download_now" => "Download now",
            "download_again" => "Download again", "about" => "About Flux Download Manager",
            "sort_start_date" => "Start date", "sort_filename" => "File name", "sort_size" => "Size",
            "sort_progress" => "Progress", "sort_remaining" => "Time left", "sort_rate" => "Transfer rate",
            "sort_description" => "Description", "sort_path" => "Path", "sort_reference" => "Reference",
            "sort_web_page" => "Main web page", "open" => "Open FluxoDM",
            "unknown" => "Unknown", "current_session" => "Current session", "demonstration" => "Demonstration",
            "main_queue_name" => "Main", "sync_queue_name" => "Synchronization",
            "view" => "&View", "help" => "&Help", "hide_categories" => "Hide categories",
            "organize" => "Arrange files by...", "toolbar" => "Toolbar",
            "tray_icon" => "FluxoDM icon in notification area",
            "startup" => "Start automatically with Windows", "custom_urls" => "Customize URL list...",
            "dark_mode" => "Enable dark mode support", "font" => "Font",
            "language" => "Language", "choose_font" => "Choose font...",
            "default_font" => "Reset to default font", "large_buttons" => "Large buttons",
            "small_buttons" => "Small buttons", "tray_3d" => "3D style",
            "tray_classic" => "Classic style", "tray_none" => "Do not show",
            "add" => "Add", "magnet" => "Magnet", "start" => "Start",
            "stop" => "Stop", "stop_all" => "Stop all", "delete" => "Delete",
            "delete_completed" => "Delete...", "options" => "Options",
            "schedule" => "Schedule", "start_queue" => "Start queue",
            "stop_queue" => "Stop queue", "theme" => "Theme", "github" => "GitHub",
            "categories" => "Categories", "all_downloads" => "All downloads",
            "incomplete" => "Incomplete", "completed" => "Completed", "tasks_category" => "Tasks",
            "compressed" => "Compressed", "documents" => "Documents",
            "music" => "Music", "programs" => "Programs", "video" => "Video",
            "torrents" => "Torrents", "filename" => "File name", "queue" => "Queue",
            "size" => "Size", "progress" => "Progress", "remaining" => "Time left",
            "transfer_rate" => "Transfer rate", "last_attempt" => "Last attempt date",
            "description" => "Description", "start_date" => "Start date",
            "path" => "Path", "reference" => "Reference", "web_page" => "Main web page",
            "paused" => "Paused", "queued" => "Queued", "complete" => "Complete",
            "cancelled" => "Cancelled", "receiving" => "Receiving...",
            "stop_download" => "Stop download",
            "pause_all" => "Pause all", "delete_all_completed" => "Delete all completed",
            "find" => "Find (Ctrl+F)", "find_next" => "Find next (F3)",
            "start_main_queue" => "Start main download queue", "start_sync_queue" => "Start synchronization queue",
            "stop_main_queue" => "Stop main download queue", "stop_sync_queue" => "Stop synchronization queue",
            "enabled" => "On", "disabled" => "Off", "speed_settings" => "Settings...",
            "speed_limiter" => "Speed limiter", "toolbar_large" => "Large buttons",
            "toolbar_small" => "Small buttons",
            _ => return key,
        }
    } else {
        match key {
            "tasks" => "&Tarefas", "file" => "&Arquivo", "downloads" => "&Downloads",
            "new_download" => "&Adicionar novo download\tCtrl+N", "add_torrent" => "Adicionar torrent / Magnet",
            "add_batch" => "Adicionar download de arquivo por lotes", "add_clipboard_batch" => "Adicionar o download de lote da área de transferência",
            "site_capture" => "Iniciar captura do site", "link_grabber" => "Mostrar coletor de links",
            "export" => "Exportar", "export_flux" => "Para arquivo de exportação do FluxoDM", "export_text" => "Para arquivo de texto",
            "import" => "Importar", "import_flux" => "Do arquivo de exportação do FluxoDM", "import_text" => "Do arquivo de texto",
            "exit" => "Sair", "erase" => "Apagar", "download_now" => "Baixar agora",
            "download_again" => "Baixar novamente", "about" => "Sobre o Flux Download Manager",
            "sort_start_date" => "Data de início", "sort_filename" => "Nome de arquivo", "sort_size" => "Tamanho",
            "sort_progress" => "Progresso", "sort_remaining" => "Tempo restante", "sort_rate" => "Taxa de transferência",
            "sort_description" => "Descrição", "sort_path" => "Caminho", "sort_reference" => "Referência",
            "sort_web_page" => "Página da web principal", "open" => "Abrir FluxoDM",
            "unknown" => "Desconhecido", "current_session" => "Sessão atual", "demonstration" => "Demonstração",
            "main_queue_name" => "Principal", "sync_queue_name" => "Sincronização",
            "view" => "&Visualizar", "help" => "A&juda", "hide_categories" => "Ocultar categorias",
            "organize" => "Organizar arquivos por...", "toolbar" => "Barra de ferramentas",
            "tray_icon" => "Ícone do FluxoDM na Área de Notificação",
            "startup" => "Iniciar automaticamente com o Windows", "custom_urls" => "Personalizar lista de URLs...",
            "dark_mode" => "Habilitar suporte para o Modo Escuro", "font" => "Fonte",
            "language" => "Idioma", "choose_font" => "Escolher fonte...",
            "default_font" => "Redefinir para fonte padrão", "large_buttons" => "Botões grandes",
            "small_buttons" => "Botões pequenos", "tray_3d" => "Estilo 3D",
            "tray_classic" => "Estilo clássico", "tray_none" => "Não mostrar",
            "add" => "Adicionar", "magnet" => "Magnet", "start" => "Iniciar",
            "stop" => "Parar", "stop_all" => "Parar tudo", "delete" => "Excluir",
            "delete_completed" => "Excluir...", "options" => "Opções",
            "schedule" => "Agendar", "start_queue" => "Iniciar fila",
            "stop_queue" => "Parar fila", "theme" => "Tema", "github" => "GitHub",
            "categories" => "Categorias", "all_downloads" => "Todos os downloads",
            "incomplete" => "Incompletos", "completed" => "Completos", "tasks_category" => "Tarefas",
            "compressed" => "Compactados", "documents" => "Documentos",
            "music" => "Música", "programs" => "Programas", "video" => "Vídeo",
            "torrents" => "Torrents", "filename" => "Nome de arquivo", "queue" => "Fila",
            "size" => "Tamanho", "progress" => "Progresso", "remaining" => "Tempo restante",
            "transfer_rate" => "Taxa de transferência", "last_attempt" => "Data da última tentativa",
            "description" => "Descrição", "start_date" => "Data de início",
            "path" => "Caminho", "reference" => "Referência", "web_page" => "Página da web principal",
            "paused" => "Pausado", "queued" => "Na fila", "complete" => "Completo",
            "cancelled" => "Cancelado", "receiving" => "Recebendo...",
            "stop_download" => "Parar download",
            "pause_all" => "Pausar todos", "delete_all_completed" => "Excluir todos os concluídos",
            "find" => "Localizar (Ctrl+F)", "find_next" => "Localizar próxima (F3)",
            "start_main_queue" => "Iniciar Fila Principal de Download", "start_sync_queue" => "Iniciar Fila de Sincronização",
            "stop_main_queue" => "Parar Fila Principal de Download", "stop_sync_queue" => "Parar Fila de Sincronização",
            "enabled" => "Ligado", "disabled" => "Desligado", "speed_settings" => "Configurações...",
            "speed_limiter" => "Limitador de Velocidade", "toolbar_large" => "Botões grandes",
            "toolbar_small" => "Botões pequenos",
            _ => return key,
        }
    }
}

#[cfg(test)]
mod language_catalog_tests {
    use super::*;
    #[test]
    fn catalog_matches_reference_and_enabled_locales() {
        assert_eq!(LANGUAGES.len(), 39);
        assert_eq!(LANGUAGES[0], ("English", "en"));
        assert_eq!(LANGUAGES[30], ("Português(Brasil)", "pt-BR"));
        assert_eq!(tr(0, "language"), "Language");
        assert_eq!(tr(30, "language"), "Idioma");
        assert_eq!(tr(0, "filename"), "File name");
        assert_eq!(tr(30, "filename"), "Nome de arquivo");
        assert_eq!(tr(0, "new_download"), "&Add new download\tCtrl+N");
        assert_eq!(tr(0, "add_torrent"), "Add torrent / Magnet");
        assert_eq!(tr(0, "sort_rate"), "Transfer rate");
        assert_eq!(tr(0, "unknown"), "Unknown");
        assert_eq!(tr(0, "main_queue_name"), "Main");
        assert_eq!(tr(0, "sync_queue_name"), "Synchronization");
    }
}

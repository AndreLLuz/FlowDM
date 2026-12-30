// Native, offline help reader for FlowDM. Text is owned by the project.
// No IDM documentation is copied or loaded at runtime.
const FLUXODM_GITHUB: &str = "https://github.com/AndreLLuz/FlowDM";
const FLUXODM_ISSUES: &str = "https://github.com/AndreLLuz/FlowDM/issues";
const FLUXODM_RELEASES: &str = "https://github.com/AndreLLuz/FlowDM/releases";

#[derive(Debug, Clone)]
struct HelpArticle {
    title: String,
    parent: i32,
    body: String,
}

fn parse_help_articles(source: &str) -> Vec<HelpArticle> {
    let mut articles = Vec::new();
    let mut current: Option<HelpArticle> = None;
    for line in source.lines() {
        if let Some(meta) = line.strip_prefix("@@") {
            let parts: Vec<_> = meta.splitn(3, '|').collect();
            if parts.len() != 3 { continue; }
            let (Ok(index), Ok(parent)) = (parts[0].parse::<usize>(), parts[1].parse::<i32>()) else { continue; };
            if index != articles.len() + usize::from(current.is_some()) { continue; }
            if let Some(article) = current.take() { articles.push(article); }
            if parent >= index as i32 { continue; }
            current = Some(HelpArticle { title: parts[2].trim().to_owned(), parent, body: String::new() });
        } else if let Some(article) = current.as_mut() {
            if !article.body.is_empty() { article.body.push('\n'); }
            article.body.push_str(line);
        }
    }
    if let Some(article) = current { articles.push(article); }
    articles
}

fn help_articles(language: u8) -> Vec<HelpArticle> {
    parse_help_articles(if !matches!(LANGUAGES.get(language as usize).map(|entry| entry.1), Some("pt" | "pt-BR")) {
        include_str!("../help/en-US/manual.txt")
    } else {
        include_str!("../help/pt-BR/manual.txt")
    })
}
fn help_text(language: u8, pt: &'static str, en: &'static str) -> &'static str {
    locale_catalog(language).get(pt).and_then(|v| v.as_str()).unwrap_or(if matches!(LANGUAGES.get(language as usize).map(|entry| entry.1), Some("pt" | "pt-BR")) { pt } else { en })
}
// The native reader uses Unicode RichEdit text and selection formatting.
// Avoid RTF streaming callbacks: they were unreliable with the Windows theme.
fn help_display_text(article: &HelpArticle) -> String {
    let mut s = format!("{}\r\n\r\n", article.title);
    for line in article.body.lines() {
        if let Some(heading) = line.strip_prefix("## ") {
            s.push_str(heading);
        } else if let Some(bullet) = line.strip_prefix("- ") {
            s.push_str("• ");
            s.push_str(bullet);
        } else {
            s.push_str(line);
        }
        s.push_str("\r\n");
    }
    s
}
#[repr(C)]
#[derive(Clone, Copy)]
struct HelpCharRange { start: i32, end: i32 }
#[repr(C)]
struct HelpFindTextW {
    range: HelpCharRange,
    search: *const u16,
    found: HelpCharRange,
}
#[repr(C)]
struct HelpCharFormat2W {
    cb_size: u32,
    mask: u32,
    effects: u32,
    height: i32,
    offset: i32,
    text_color: u32,
    charset: u8,
    pitch_family: u8,
    face: [u16; 32],
    weight: u16,
    spacing: i16,
    back_color: u32,
    locale_id: u32,
    reserved: u32,
    style: i16,
    kerning: u16,
    underline_type: u8,
    animation: u8,
    revision_author: u8,
    underline_color: u8,
}
unsafe fn help_character_style(view: Hwnd, range: HelpCharRange, points_twips: i32, bold: bool, color: u32, face: bool) {
    let mut fmt: HelpCharFormat2W = zeroed();
    fmt.cb_size = size_of::<HelpCharFormat2W>() as u32;
    fmt.mask = 0x80000000 | 0x40000000 | 1; // CFM_SIZE | CFM_COLOR | CFM_BOLD
    fmt.effects = if bold { 1 } else { 0 };
    fmt.height = points_twips;
    fmt.text_color = color;
    if face {
        fmt.mask |= 0x20000000; // CFM_FACE
        let font = wide("Segoe UI");
        fmt.face[..font.len().min(32)].copy_from_slice(&font[..font.len().min(32)]);
    }
    SendMessageW(view, 0x437, 0, &range as *const _ as isize); // EM_EXSETSEL
    SendMessageW(view, 0x444, 1, &fmt as *const _ as isize); // EM_SETCHARFORMAT, SCF_SELECTION
}
unsafe fn help_format_rich_text(view: Hwnd, article: &HelpArticle) {
    help_character_style(view, HelpCharRange { start: 0, end: -1 }, 170, false, rgb(32, 32, 32), true);
    help_character_style(view, HelpCharRange { start: 0, end: article.title.encode_utf16().count() as i32 },
        285, true, rgb(33, 79, 133), false);
    for line in article.body.lines() {
        let Some(title) = line.strip_prefix("## ") else { continue };
        let searched = wide(title);
        let mut query = HelpFindTextW {
            range: HelpCharRange { start: article.title.encode_utf16().count() as i32, end: -1 },
            search: searched.as_ptr(),
            found: HelpCharRange { start: -1, end: -1 },
        };
        if SendMessageW(view, 0x47c, 1, &mut query as *mut _ as isize) >= 0 { // EM_FINDTEXTEXW, FR_DOWN
            help_character_style(view, query.found, 215, true, rgb(32, 80, 130), false);
        }
    }
}
#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryW(name: *const u16) -> Handle;
    fn GetLocalTime(time: *mut WinSystemTime);
    fn GlobalAlloc(flags: u32, bytes: usize) -> Handle;
    fn GlobalLock(memory: Handle) -> *mut c_void;
    fn GlobalUnlock(memory: Handle) -> i32;
    fn GlobalFree(memory: Handle) -> Handle;
}
#[repr(C)]
struct WinSystemTime {
    year: u16, month: u16, weekday: u16, day: u16,
    hour: u16, minute: u16, second: u16, millis: u16,
}
#[link(name = "user32")]
extern "system" {
    fn OpenClipboard(owner: Hwnd) -> i32;
    fn EmptyClipboard() -> i32;
    fn SetClipboardData(format: u32, data: Handle) -> Handle;
    fn CloseClipboard() -> i32;
}
fn help_html_path(language: u8) -> Option<PathBuf> {
    let locale = if !matches!(LANGUAGES.get(language as usize).map(|entry| entry.1), Some("pt" | "pt-BR")) { "en-US" } else { "pt-BR" };
    let relative = PathBuf::from("help").join(locale).join("index.html");
    let beside_executable = std::env::current_exe().ok()?.parent()?.join(&relative);
    if beside_executable.is_file() { return Some(beside_executable); }
    let source_tree = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(relative);
    if source_tree.is_file() { Some(source_tree) } else { None }
}
unsafe fn help_open_url(url: &str) {
    // Call sites pass only one of the three fixed project destinations above.
    if url != FLUXODM_GITHUB && url != FLUXODM_ISSUES && url != FLUXODM_RELEASES { return; }
    let result = ShellExecuteW(
        (*APP).main, wide("open").as_ptr(), wide(url).as_ptr(),
        null(), null(), 1,
    );
    if result as usize <= 32 {
        MessageBoxW((*APP).main,
            wide(help_text((*APP).language, "Não foi possível abrir o navegador.", "Could not open your browser.")).as_ptr(),
            wide("FlowDM").as_ptr(), 0x30);
    }
}
unsafe fn help_copy_share_link() -> bool { copy_support_text(FLUXODM_GITHUB) }
unsafe fn copy_support_text(value: &str) -> bool {
    if OpenClipboard((*APP).main) == 0 { return false; }
    let text = wide(value);
    let bytes = text.len() * size_of::<u16>();
    let memory = GlobalAlloc(0x2, bytes); // GMEM_MOVEABLE
    let mut ok = false;
    if !memory.is_null() {
        let ptr = GlobalLock(memory);
        if !ptr.is_null() {
            std::ptr::copy_nonoverlapping(text.as_ptr() as *const u8, ptr as *mut u8, bytes);
            GlobalUnlock(memory);
            if EmptyClipboard() != 0 && !SetClipboardData(13, memory).is_null() { // CF_UNICODETEXT
                ok = true;
            }
        }
        if !ok { GlobalFree(memory); }
    }
    CloseClipboard();
    ok
}

unsafe fn help_build_tree() {
    let tree = (*APP).help_tree;
    if tree.is_null() { return; }
    let topics = help_articles((*APP).language);
    (*APP).help_ignore_selection = true;
    SendMessageW(tree, 0xb, 0, 0); // WM_SETREDRAW FALSE
    SendMessageW(tree, 0x1101, 0, (-65536isize) as isize); // TVM_DELETEITEM / TVI_ROOT
    (*APP).help_nodes.clear();
    for (i, article) in topics.iter().enumerate() {
        let mut name = wide(&article.title);
        let mut ins: TvInsert = zeroed();
        ins.parent = if article.parent < 0 {
            (-65536isize) as Handle // TVI_ROOT
        } else {
            (&(*APP).help_nodes)[article.parent as usize]
        };
        ins.after = (-65534isize) as Handle; // TVI_LAST
        ins.item.mask = 1 | 4; // TVIF_TEXT | TVIF_PARAM
        ins.item.text = name.as_mut_ptr();
        ins.item.param = i as isize;
        let node = SendMessageW(tree, 0x1132, 0, &ins as *const _ as isize) as Handle;
        (*APP).help_nodes.push(node);
    }
    // Expand every top-level chapter for an immediate visible table of contents.
    for (i, article) in topics.iter().enumerate() {
        if article.parent < 0 {
            SendMessageW(tree, 0x1102, 2, (&(*APP).help_nodes)[i] as isize);
        }
    }
    SendMessageW(tree, 0xb, 1, 0);
    (*APP).help_ignore_selection = false;
    InvalidateRect(tree, null(), 1);
}
unsafe fn help_show_topic(index: usize, add_to_history: bool) {
    if (*APP).help_window.is_null() { return; }
    let topics = help_articles((*APP).language);
    let Some(article) = topics.get(index) else { return; };
    if add_to_history && index != (*APP).help_current {
        (*APP).help_history.push((*APP).help_current);
    }
    (*APP).help_current = index;
    set_text(item((*APP).help_window, 907), &article.title);
    let text_control = (*APP).help_view;
    let displayed = help_display_text(article);
    SetWindowTextW(text_control, wide(&displayed).as_ptr());
    if (*APP).help_rich_edit {
        help_format_rich_text(text_control, article);
    }
    SendMessageW(text_control, 0xb1, 0, 0); // EM_SETSEL
    SendMessageW(text_control, 0xb7, 0, 0); // EM_SCROLLCARET
    enable((*APP).help_window, 902, !(*APP).help_history.is_empty());
    if index < (*APP).help_nodes.len() {
        (*APP).help_ignore_selection = true;
        SendMessageW((*APP).help_tree, 0x110b, 9, (&(*APP).help_nodes)[index] as isize);
        (*APP).help_ignore_selection = false;
    }
}
unsafe fn help_layout() {
    let h = (*APP).help_window;
    if h.is_null() { return; }
    // Convert physical client pixels to the secondary-window layout units.
    // sc() deliberately applies 85% compact scaling; client() only removes DPI.
    // Mixing these units previously left a white strip at right and bottom.
    let mut rect = Rect::default();
    GetClientRect(h, &mut rect);
    let unit = sc(h, 1000).max(1);
    let width = rect.right.saturating_mul(1000) / unit;
    let height = rect.bottom.saturating_mul(1000) / unit;
    if width < 400 || height < 300 { return; }
    let sidebar = if (*APP).help_tree_visible { 620 } else { 0 };
    show(h, 905, (*APP).help_tree_visible);
    place(h, 901, [12, 7, 130, 29]);
    place(h, 902, [148, 7, 130, 29]);
    place(h, 903, [284, 7, 130, 29]);
    place(h, 904, [420, 7, 130, 29]);
    if (*APP).help_tree_visible {
        place(h, 905, [7, 50, sidebar - 12, height - 62]);
    }
    place(h, 906, [sidebar + 7, 50, width - sidebar - 18, height - 62]);
    InvalidateRect(h, null(), 1);
}
unsafe fn help_open(index: usize) {
    if !(*APP).help_window.is_null() {
        ShowWindow((*APP).help_window, 9);
        SetForegroundWindow((*APP).help_window);
        help_show_topic(index, false);
        return;
    }
    let h = window(help_text((*APP).language, "Manual do FlowDM — gerenciador de downloads", "FlowDM — download manager manual"),
        1300, 760, (*APP).main, false);
    if h.is_null() { return; }
    (*APP).help_window = h;
    (*APP).help_history.clear();
    (*APP).help_current = index;
    (*APP).help_tree_visible = true;
    // Standard native buttons keep the light, classic help-viewer appearance.
    for (label, id, x) in [
        (help_text((*APP).language, "Ocultar", "Hide"), 901, 12),
        (help_text((*APP).language, "Voltar", "Back"), 902, 148),
        (help_text((*APP).language, "Imprimir", "Print"), 903, 284),
        (help_text((*APP).language, "Opções", "Options"), 904, 420),
    ] {
        ctrl(h, "BUTTON", label, id, TABSTOP, [x, 7, 130, 29]);
    }
    (*APP).help_tree = ctrl(h, "SysTreeView32", "", 905,
        TABSTOP | 0x00800000 | 1 | 2 | 4 | 0x20, [7, 74, 246, 600]);
    (*APP).help_rich_edit = !LoadLibraryW(wide("Msftedit.dll").as_ptr()).is_null();
    (*APP).help_view = ctrl(h,
        if (*APP).help_rich_edit { "RICHEDIT50W" } else { "EDIT" },
        "", 906, TABSTOP | 0x00800000 | 0x00200000 | 4 | 0x800 | 0x40,
        [265, 77, 745, 595]); // WS_VSCROLL, ES_MULTILINE, ES_AUTOVSCROLL, ES_READONLY
    label(h, "", 907, [264, 49, 735, 24]);
    ShowWindow(item(h, 907), 0); // Heading is already rendered inside the article.
    // Use Windows' default GUI font for the help navigation and toolbar,
    // independent of the user's larger font preference in the main application.
    let help_font = GetStockObject(17); // DEFAULT_GUI_FONT (owned by Windows)
    for id in [901, 902, 903, 904, 905, 907] {
        SendMessageW(item(h, id), 0x30, help_font as usize, 1);
    }
    if !(*APP).help_rich_edit {
        SendMessageW((*APP).help_view, 0x30, help_font as usize, 1);
    }
    SetWindowTheme((*APP).help_tree, wide("Explorer").as_ptr(), null());
    SendMessageW((*APP).help_tree, 0x111d, 0, 0xffffff);
    SendMessageW((*APP).help_tree, 0x111e, 0, 0x161616);
    if (*APP).help_rich_edit {
        SendMessageW((*APP).help_view, 0x443, 0, 0xffffff); // EM_SETBKGNDCOLOR
        let margin = sc(h, 12).clamp(4, 40) as u32;
        SendMessageW((*APP).help_view, 0x00d3, 3, (margin | (margin << 16)) as isize); // EM_SETMARGINS
    }
    help_build_tree();
    help_layout();
    help_show_topic(index, false);
    ShowWindow(h, 5);
}
unsafe fn help_update_language() {
    if !(*APP).help_window.is_null() {
        set_text((*APP).help_window,
            help_text((*APP).language, "Manual do FlowDM — gerenciador de downloads", "FlowDM — download manager manual"));
        for (id, pt, en) in [
            (901,"Ocultar","Hide"),(902,"Voltar","Back"),(903,"Imprimir","Print"),(904,"Opções","Options")
        ] { set_text(item((*APP).help_window, id), help_text((*APP).language, pt, en)); }
        (*APP).help_history.clear();
        help_build_tree();
        help_show_topic((*APP).help_current, false);
    }
    if !(*APP).about_window.is_null() {
        close_window((*APP).about_window);
    }
}
unsafe fn help_tip_of_day() {
    let messages = if (*APP).language == 0 {
        [
          "Ctrl+N adds a new HTTP/HTTPS download.",
          "Hover over a disabled toolbar button to read its tooltip.",
          "Delete removes a list entry, not the downloaded file.",
          "Use Schedule to set weekday start/stop times; keep FlowDM running.",
          "A strong ETag helps protect safe HTTP resume.",
          "For Torrent tasks, select a new empty destination folder.",
          "Use the View menu to change toolbar size and language."
        ]
    } else {
        [
          ui_text("Ctrl+N adiciona um novo download HTTP/HTTPS."),
          ui_text("Passe o mouse sobre um botão desativado para ler a explicação."),
          ui_text("Excluir remove o registro da lista, não o arquivo baixado."),
          ui_text("Agende dias e horários das filas e mantenha o FlowDM aberto."),
          ui_text("Um ETag forte ajuda a proteger a retomada segura de downloads."),
          ui_text("Para Torrent, escolha uma pasta nova e vazia."),
          ui_text("Use Visualizar para alterar tamanho dos botões e idioma.")
        ]
    };
    let mut now: WinSystemTime = zeroed();
    GetLocalTime(&mut now);
    let day_key = now.year as usize * 372 + now.month as usize * 31 + now.day as usize;
    MessageBoxW((*APP).main, wide(messages[day_key % messages.len()]).as_ptr(),
        wide(help_text((*APP).language, "Dica do dia — FlowDM", "Tip of the day — FlowDM")).as_ptr(), 0x40);
}
unsafe fn help_about() {
    if !(*APP).about_window.is_null() {
        ShowWindow((*APP).about_window, 9);
        SetForegroundWindow((*APP).about_window);
        return;
    }
    let h = window(help_text((*APP).language, "Sobre o FlowDM", "About FlowDM"),
        540, 355, (*APP).main, false);
    if h.is_null() { return; }
    (*APP).about_window = h;
    let icon = ctrl(h, "STATIC", "", 920, 3, [30, 34, 60, 60]); // SS_ICON
    SendMessageW(icon, 0x170, LoadIconW(GetModuleHandleW(null()), 1usize as *const u16) as usize, 0);
    label(h, help_text((*APP).language, "FlowDM — gerenciador de downloads", "FlowDM — download manager"), 921, [98, 32, 407, 32]);
    let release_status = if env!("CARGO_PKG_VERSION") == "0.2.3" {
        if (*APP).language == 0 {
            "Published experimental preview"
        } else {
            "Prévia experimental pública"
        }
    } else {
        help_text((*APP).language, "Prévia experimental publicada", "Published experimental preview")
    };
    label(h, &format!("v{} — {}", env!("CARGO_PKG_VERSION"),
        release_status), 922, [100, 66, 390, 28]);
    let about_summary = if env!("CARGO_PKG_VERSION") == "0.2.3" {
        if (*APP).language == 0 {
            "HTTP/HTTPS and Torrent/Magnet downloads, early Firefox capture,\nfile selection before starting a magnet, and safe URL refresh resume."
        } else {
            "Downloads HTTP/HTTPS e Torrent/Magnet, captura antecipada no Firefox,\nseleção de arquivos no Magnet e retomada segura com novo endereço."
        }
    } else {
        help_text((*APP).language,
            "Gerenciador independente de downloads HTTP/HTTPS,\nTorrent/Magnet, categorias, filas e agendamento.",
            "Independent HTTP/HTTPS and Torrent/Magnet download\nmanager with categories, queues and scheduling.")
    };
    label(h, about_summary, 923, [30, 126, 470, 66]);
    label(h, help_text((*APP).language,
        "Desenvolvimento: André Luz  •  Windows 10/11\nLicença MIT • Prévia experimental.\nProjeto não afiliado ao Internet Download Manager.",
        "Development: André Luz  •  Windows 10/11\nMIT License • Experimental release.\nNot affiliated with Internet Download Manager."),
        924, [30, 203, 473, 72]);
    ctrl(h, "BUTTON", "GitHub", 925, TABSTOP, [292, 286, 95, 30]);
    ctrl(h, "BUTTON", help_text((*APP).language, "Fechar", "Close"), 926, TABSTOP, [396, 286, 96, 30]);
    ShowWindow(h, 5);
}
unsafe fn help_command(id: i32) -> bool {
    match id {
        1300 => help_open(0),
        1301 => help_open(15),
        1302 => help_open(13),
        1303 => help_open(14),
        1304 => help_tip_of_day(),
        1305 => help_open_url(FLUXODM_GITHUB),
        1306 => help_open_url(FLUXODM_ISSUES),
        1307 => check_for_update(true),
        1308 => {
            if help_copy_share_link() {
                MessageBoxW((*APP).main,
                    wide(help_text((*APP).language,
                        "O endereço do repositório FlowDM foi copiado para a área de transferência.",
                        "The FlowDM repository address was copied to your clipboard.")).as_ptr(),
                    wide("FlowDM").as_ptr(), 0x40);
            } else {
                help_open_url(FLUXODM_GITHUB);
            }
        }
        901 if !(*APP).help_window.is_null() => {
            (*APP).help_tree_visible = !(*APP).help_tree_visible;
            set_text(item((*APP).help_window,901), help_text((*APP).language,
                if (*APP).help_tree_visible { "Ocultar" } else { "Mostrar" },
                if (*APP).help_tree_visible { "Hide" } else { "Show" }));
            help_layout();
        }
        902 if !(*APP).help_window.is_null() => {
            if let Some(previous) = (*APP).help_history.pop() { help_show_topic(previous, false); }
        }
        903 if !(*APP).help_window.is_null() => {
            if let Some(file) = help_html_path((*APP).language) {
                let result = ShellExecuteW((*APP).help_window, wide("open").as_ptr(),
                    wide(&file.to_string_lossy()).as_ptr(),null(),null(),1);
                if result as usize <= 32 {
                    MessageBoxW((*APP).help_window,wide(help_text((*APP).language,
                        "Não foi possível abrir o manual HTML. Confira a pasta help ao lado do executável.",
                        "Could not open the HTML manual. Check the help folder beside the executable.")).as_ptr(),
                        wide("FlowDM").as_ptr(),0x30);
                }
            } else {
                MessageBoxW((*APP).help_window,
                    wide(help_text((*APP).language,
                        "Manual HTML não encontrado. Copie a pasta help para junto do executável.",
                        "HTML manual not found. Copy the help folder beside the executable.")).as_ptr(),
                    wide("FlowDM").as_ptr(),0x30);
            }
        }
        904 if !(*APP).help_window.is_null() => {
            MessageBoxW((*APP).help_window,
                wide(help_text((*APP).language,
                    "Pesquisar, navegar, escolher idioma e imprimir estão disponíveis na versão HTML offline.\nClique em Imprimir para abri-la no navegador; use Ctrl+P para imprimir.",
                    "Search, navigation, language and printing are available in the offline HTML edition.\nClick Print to open it in your browser, then press Ctrl+P.")).as_ptr(),
                wide(help_text((*APP).language,"Opções do manual","Manual options")).as_ptr(),0x40);
        }
        925 if !(*APP).about_window.is_null() => help_open_url(FLUXODM_GITHUB),
        926 if !(*APP).about_window.is_null() => close_window((*APP).about_window),
        _ => return false,
    }
    true
}

#[cfg(test)]
mod help_manual_tests {
    use super::*;
    #[test]
    fn both_catalogs_have_matching_structure_and_meaningful_content() {
        let pt=help_articles(28);let en=help_articles(0);
        assert_eq!(pt.len(),19);
        assert_eq!(en.len(),19);
        for (i,(a,b)) in pt.iter().zip(en.iter()).enumerate() {
            assert_eq!(a.parent,b.parent,"topic {i} hierarchy differs");
            assert!(a.body.len()>140 && b.body.len()>140,"topic {i} incomplete");
            assert!(!a.title.is_empty() && !b.title.is_empty());
        }
        assert_eq!(pt[13].title,"Agendar filas");
        assert_eq!(help_articles(27)[13].title, pt[13].title);
        assert_eq!(help_articles(30)[13].title, en[13].title);
        assert_eq!(help_articles(29)[13].title, en[13].title);
        assert_eq!(pt[14].title,"Torrent e Magnet");
        assert_eq!(pt[15].title,"Tutoriais");
    }
    #[test]
    fn native_manual_formats_unicode_sections_without_markdown_markers() {
        let article = HelpArticle {
            title: "Português".into(),
            parent: -1,
            body: "## Conteúdo\n- Usar botão Iniciar".into(),
        };
        let text = help_display_text(&article);
        assert!(text.contains("Português"));
        assert!(text.contains("Conteúdo"));
        assert!(text.contains("• Usar botão Iniciar"));
        assert!(!text.contains("## "));
        assert_eq!(size_of::<HelpCharFormat2W>(), 116);
    }
}

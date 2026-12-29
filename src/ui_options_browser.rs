#[link(name = "user32")]
extern "system" {
    #[link_name = "RedrawWindow"]
    fn redraw_options_window(h: Hwnd, rect: *const Rect, region: Handle, flags: u32) -> i32;
}
unsafe fn repaint_options(h: Hwnd) {
    // Redraw the complete client area and its visible children together.
    // RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN | RDW_UPDATENOW
    redraw_options_window(h, null(), null_mut(), 0x185);
}
unsafe fn save_special_keys_dialog(h: Hwnd) -> bool {
    let settings = crate::browser_rules::SpecialKeySettings {
        enabled: check(h, 1841),
        alt: check(h, 1842),
        shift: check(h, 1843),
        ctrl: check(h, 1844),
        delete: check(h, 1845),
        force_enabled: check(h, 1847),
        force_alt: check(h, 1848),
        force_shift: check(h, 1849),
        force_ctrl: check(h, 1850),
        force_insert: check(h, 1851),
        force_right_click: check(h, 1858),
        force_downloads_only: check(h, 1853),
    };
    if let Err(error) = crate::browser_rules::write_special_key_settings(&settings) {
        MessageBoxW(
            h,
            wide(&format!(
                "Não foi possível salvar as teclas especiais: {error}"
            ))
            .as_ptr(),
            wide("FlowDM").as_ptr(),
            0x30,
        );
        return false;
    }
    true
}
unsafe fn open_special_keys_dialog() {
    if !(*APP).keyboard_window.is_null() {
        present_window((*APP).keyboard_window);
        return;
    }
    let h = window(
        ui_text("Usando teclas especiais"),
        520,
        560,
        (*APP).options,
        false,
    );
    (*APP).keyboard_window = h;

    label(
        h,
        "________________________________________________________________________________",
        1840,
        [10, 10, 498, 12],
    );
    checkbox(
        h,
        ui_text("Usar a seguinte tecla para impedir downloads com o FlowDM em todos os links:"),
        1841,
        [12, 34, 490, 26],
    );
    let key_settings = crate::browser_rules::read_special_key_settings();
    set_check(h, 1841, key_settings.enabled);
    checkbox(h, "Alt", 1842, [144, 72, 58, 26]);
    checkbox(h, "Shift", 1843, [206, 72, 64, 26]);
    checkbox(h, "Ctrl", 1844, [275, 72, 58, 26]);
    checkbox(h, "Del", 1845, [341, 72, 62, 26]);
    set_check(h, 1842, key_settings.alt);
    set_check(h, 1843, key_settings.shift);
    set_check(h, 1844, key_settings.ctrl);
    set_check(h, 1845, key_settings.delete);
    for id in 1842..=1845 {
        enable(h, id, key_settings.enabled);
    }
    label(
        h,
        "________________________________________________________________________________",
        1846,
        [10, 103, 498, 12],
    );

    checkbox(
        h,
        ui_text("Usar a seguinte tecla para forçar downloads com o FlowDM em todos os links:"),
        1847,
        [12, 123, 490, 26],
    );
    set_check(h, 1847, key_settings.force_enabled);
    checkbox(h, "Alt", 1848, [144, 157, 58, 26]);
    checkbox(h, "Shift", 1849, [206, 157, 64, 26]);
    checkbox(h, "Ctrl", 1850, [275, 157, 58, 26]);
    checkbox(h, "Ins", 1851, [341, 157, 62, 26]);
    set_check(h, 1848, key_settings.force_alt);
    set_check(h, 1849, key_settings.force_shift);
    set_check(h, 1850, key_settings.force_ctrl);
    set_check(h, 1851, key_settings.force_insert);
    for id in 1848..=1851 {
        enable(h, id, key_settings.force_enabled);
    }

    label(
        h,
        ui_text("Dica: Às vezes, depois que você clica sobre um link para fazer o download, uma página da Web carregará dizendo que o download começa em X segundos. Neste caso você precisará desmarcar esta opção para forçar o carregamento com o FlowDM."),
        1852,
        [12, 190, 490, 78],
    );
    checkbox_multiline(
        h,
        ui_text("Usar o botão direito do mouse e clicar sobre o link junto com as teclas especiais, para forçar o download do link"),
        1858,
        [72, 272, 430, 42],
    );
    set_check(h, 1858, key_settings.force_right_click);
    enable(h, 1858, key_settings.force_enabled);
    label(
        h,
        ui_text("Nota 2: Às vezes quando você clica num link, seu navegador solicita outros arquivos AO MESMO TEMPO como scripts Java, páginas web, imagens, etc. Quando você mantém pressionada uma tecla especial, o FlowDM intercepta estes arquivos, e o navegador não solicitará o arquivo necessário pois ele não executará um JavaScript, o qual foi interceptado erroneamente pelo FlowDM. Se você deseja interceptar e baixar somente os arquivos necessários com o FlowDM, por favor, ative a opção abaixo:"),
        1854,
        [12, 322, 490, 108],
    );
    checkbox_multiline(
        h,
        ui_text("Ao pressionar uma tecla especial NÃO capture downloads como páginas web, imagens, scripts e etc."),
        1853,
        [72, 432, 430, 44],
    );
    set_check(h, 1853, key_settings.force_downloads_only);
    enable(h, 1853, key_settings.force_enabled);

    label(
        h,
        "________________________________________________________________________________",
        1855,
        [10, 505, 498, 12],
    );
    button(h, ui_text("OK"), 1856, [145, 518, 82, 30]);
    button(h, ui_text("Cancelar"), 1857, [291, 518, 82, 30]);
    for id in [1852, 1853, 1854, 1858] {
        set_small_control_font(h, id, 10);
    }

    theme();
    ShowWindow(h, 5);
    present_window(h);
}
unsafe fn open_context_menu_dialog() {
    if !(*APP).context_menu_window.is_null() {
        present_window((*APP).context_menu_window);
        return;
    }
    let h = window(
        ui_text("Personalizar o menu de contexto do FlowDM no navegador"),
        520,
        235,
        (*APP).options,
        false,
    );
    (*APP).context_menu_window = h;
    label(
        h,
        "Chrome • Edge • Brave • Opera • Firefox",
        1860,
        [24, 10, 470, 30],
    );
    label(
        h,
        ui_text("Selecione os itens que serão exibidos no menu de contexto do navegador:"),
        1862,
        [24, 55, 470, 30],
    );
    checkbox(
        h,
        ui_text("Fazer o download usando o FlowDM"),
        1863,
        [24, 93, 470, 28],
    );
    set_check(
        h,
        1863,
        crate::browser_rules::read_browser_ui_preferences().context_download_link,
    );
    checkbox(
        h,
        ui_text("Fazer o download de todos os links usando o FlowDM"),
        1864,
        [24, 127, 470, 30],
    );
    set_check(h, 1864, false);
    enable(h, 1864, false);
    label(
        h,
        ui_text("Baixar todos os links ainda não têm suporte."),
        1867,
        [24, 164, 470, 22],
    );
    button(h, ui_text("OK"), 1865, [315, 190, 82, 30]);
    button(h, ui_text("Cancelar"), 1866, [410, 190, 88, 30]);
    theme();
    ShowWindow(h, 5);
    present_window(h);
}
unsafe fn show_panel_custom_tab(h: Hwnd, tab: usize) {
    (*APP).panel_custom_tab = tab;
    set_text(
        item(h, 1871),
        if tab == 0 {
            "• Para players da web"
        } else {
            "Para players da web"
        },
    );
    set_text(
        item(h, 1872),
        if tab == 1 {
            "• Para arquivos selecionados"
        } else {
            "Para arquivos selecionados"
        },
    );
    for id in [
        1873, 1874, 1875, 1876, 1877, 1878, 1879, 1880, 1881, 1882, 1883, 1888, 1889, 1890, 1906,
        1907, 1908, 1909, 1910, 1911,
    ] {
        show(h, id, tab == 0);
    }
    for id in [
        1891, 1892, 1893, 1894, 1895, 1896, 1897, 1898, 1899, 1900, 1901, 1902, 1903, 1912, 1913,
    ] {
        show(h, id, tab == 1);
    }
}
unsafe fn open_panel_custom_dialog() {
    if !(*APP).panel_custom_window.is_null() {
        present_window((*APP).panel_custom_window);
        return;
    }
    let h = window(
        ui_text("Personalizar painéis de download do FlowDM"),
        590,
        510,
        (*APP).options,
        false,
    );
    (*APP).panel_custom_window = h;
    let prefs = crate::browser_rules::read_browser_ui_preferences().panels;
    checkbox(
        h,
        "Mostrar painel sobre players de vídeo e áudio",
        1876,
        [22, 20, 530, 28],
    );
    set_check(h, 1876, prefs.media_enabled);
    checkbox(h, "Modo compacto para players", 1877, [42, 52, 510, 28]);
    set_check(h, 1877, prefs.media_compact);
    label(
        h,
        "Formatos de mídia direta (separados por espaços)",
        1881,
        [22, 90, 530, 24],
    );
    ctrl(h, "EDIT", &prefs.formats, 1883, 0x80, [22, 116, 530, 29]);
    label(
        h,
        "Não mostrar painel nestes domínios (separados por espaços)",
        1908,
        [22, 157, 530, 26],
    );
    ctrl(
        h,
        "EDIT",
        &prefs.excluded_sites,
        1909,
        0x80,
        [22, 185, 530, 29],
    );
    checkbox(
        h,
        "Mostrar painel para links selecionados",
        1899,
        [22, 229, 530, 28],
    );
    set_check(h, 1899, prefs.links_enabled);
    checkbox(h, "Modo compacto para links", 1895, [42, 261, 510, 28]);
    set_check(h, 1895, prefs.links_compact);
    label(
        h,
        "Links somente nestes domínios (vazio = todos)",
        1901,
        [22, 300, 530, 25],
    );
    ctrl(h, "EDIT", &prefs.link_sites, 1902, 0x80, [22, 327, 530, 29]);
    label(
        h,
        "Tamanho mínimo da mídia em KB (0 = sem limite)",
        1888,
        [22, 365, 420, 26],
    );
    ctrl(
        h,
        "EDIT",
        &prefs.minimum_kb.to_string(),
        1889,
        0x80,
        [450, 365, 102, 28],
    );
    label(h, "Com limite, mídias de tamanho desconhecido ficam ocultas. HLS, DASH, DRM e ao vivo indisponíveis.", 1913, [22, 399, 530, 44]);
    button(h, ui_text("OK"), 1914, [382, 460, 82, 30]);
    button(h, ui_text("Cancelar"), 1915, [474, 460, 92, 30]);
    theme();
    ShowWindow(h, 5);
    present_window(h);
}
unsafe fn set_panel_format_checks(h: Hwnd, checked: bool) {
    let list = item(h, 1883);
    let count = SendMessageW(list, 0x1004, 0, 0).max(0) as usize;
    let mut state: LvItem = zeroed();
    state.state = if checked { 0x2000 } else { 0x1000 };
    state.state_mask = 0xf000;
    for row in 0..count {
        SendMessageW(list, 0x102b, row, &state as *const _ as isize);
    }
}
unsafe fn open_add_format_dialog(parent: Hwnd) {
    if !(*APP).add_format_window.is_null() {
        present_window((*APP).add_format_window);
        return;
    }
    let h = window(
        ui_text("Adicionar tipo de arquivo"),
        315,
        150,
        parent,
        false,
    );
    (*APP).add_format_window = h;
    (*APP).add_format_parent = parent;
    ctrl(h, "EDIT", "", 1921, 0x80, [18, 22, 278, 32]);
    button(h, ui_text("OK"), 1922, [55, 78, 88, 30]);
    button(h, ui_text("Cancelar"), 1923, [162, 78, 100, 30]);
    set_small_control_font(h, 1921, 10);
    theme();
    ShowWindow(h, 5);
    SetFocus(item(h, 1921));
    present_window(h);
}
unsafe fn commit_added_format(h: Hwnd) {
    let parent = (*APP).add_format_parent;
    let format = get_text(item(h, 1921))
        .trim()
        .trim_start_matches('.')
        .to_uppercase();
    if format.is_empty() || !format.chars().all(|c| c.is_ascii_alphanumeric()) || parent.is_null() {
        close_window(h);
        return;
    }
    let list = item(parent, 1883);
    let row = SendMessageW(list, 0x1004, 0, 0).max(0) as usize;
    let mut name = wide(&format);
    let mut entry: LvItem = zeroed();
    entry.mask = 1 | 8;
    entry.item = row as i32;
    entry.state = 0x2000;
    entry.state_mask = 0xf000;
    entry.text = name.as_mut_ptr();
    SendMessageW(list, 0x104d, row, &entry as *const _ as isize);
    SendMessageW(list, 0x102b, row, &entry as *const _ as isize);
    let mut clear_selection: LvItem = zeroed();
    clear_selection.state_mask = 2;
    SendMessageW(
        list,
        0x102b,
        usize::MAX,
        &clear_selection as *const _ as isize,
    );
    enable(parent, 1889, false);
    close_window(h);
}
unsafe fn save_address_exceptions(h: Hwnd) -> bool {
    let list = item(h, 1936);
    let count = SendMessageW(list, 0x18b, 0, 0).max(0) as usize; // LB_GETCOUNT
    let Some(original) = (*APP).address_exceptions_baseline.clone() else {
        return false;
    };
    let mut edited = original.clone();
    edited.excluded_url_patterns.clear();
    edited.suppress_cancel_warning = !check(h, 1935);
    for row in 0..count {
        let len = SendMessageW(list, 0x18a, row, 0).max(0) as usize; // LB_GETTEXTLEN
        let mut buffer = vec![0u16; len.saturating_add(1)];
        SendMessageW(list, 0x189, row, buffer.as_mut_ptr() as isize); // LB_GETTEXT
        edited
            .excluded_url_patterns
            .push(String::from_utf16_lossy(&buffer[..len]));
    }
    crate::browser_rules::write_warning_rules(&original, &edited).is_ok()
}

unsafe fn open_address_exceptions_dialog() {
    if !(*APP).address_exceptions_window.is_null() {
        present_window((*APP).address_exceptions_window);
        return;
    }
    let Ok((rules, _)) = crate::browser_rules::read_for_host() else {
        MessageBoxW(
            (*APP).options,
            wide(ui_text("Não foi possível salvar a lista de exceções.")).as_ptr(),
            wide("FlowDM").as_ptr(),
            0x30,
        );
        return;
    };
    (*APP).address_exceptions_baseline = Some(rules.clone());
    let h = window(
        ui_text("Lista de exceções de endereço"),
        620,
        480,
        (*APP).options,
        false,
    );
    (*APP).address_exceptions_window = h;
    checkbox_multiline(
        h,
        ui_text("Mostrar a caixa de diálogo para adicionar um endereço à lista de exceções de um download cancelado"),
        1935,
        [16, 12, 580, 42],
    );
    set_check(h, 1935, !rules.suppress_cancel_warning);
    let entries = rules.excluded_url_patterns;
    label(
        h,
        ui_text("Não iniciar o download automaticamente dos seguintes endereços:"),
        1940,
        [16, 58, 580, 25],
    );
    let list = ctrl(h, "LISTBOX", "", 1936, 0x50a00001, [16, 88, 580, 280]);
    for entry in entries {
        SendMessageW(list, 0x180, 0, wide(&entry).as_ptr() as isize); // LB_ADDSTRING
    }
    label(
        h,
        ui_text("Você pode usar o asterisco para o endereço padrão."),
        1944,
        [16, 370, 580, 22],
    );
    button(h, ui_text("Adicionar"), 1937, [18, 400, 110, 32]);
    button(h, ui_text("Apagar"), 1938, [135, 400, 110, 32]);
    button(h, ui_text("OK"), 1939, [390, 400, 96, 32]);
    button(h, ui_text("Cancelar"), 1945, [496, 400, 100, 32]);
    enable(h, 1938, false);
    for id in [1935, 1936, 1940] {
        set_small_control_font(h, id, 10);
    }
    theme();
    ShowWindow(h, 5);
    present_window(h);
}

unsafe fn open_add_address_exception_dialog() {
    if !(*APP).add_address_exception_window.is_null() {
        present_window((*APP).add_address_exception_window);
        SetFocus(item((*APP).add_address_exception_window, 1941));
        return;
    }
    let h = window(
        ui_text("Adicionar um endereço à lista de exceções"),
        660,
        120,
        (*APP).address_exceptions_window,
        false,
    );
    (*APP).add_address_exception_window = h;
    label(h, "URL", 1940, [14, 20, 60, 30]);
    ctrl(
        h,
        "EDIT",
        "",
        1941,
        TABSTOP | 0x00800000 | 0x0004 | 0x0080,
        [82, 16, 560, 36],
    );
    button(h, ui_text("OK"), 1942, [380, 70, 115, 32]);
    button(h, ui_text("Cancelar"), 1943, [510, 70, 132, 32]);
    set_small_control_font(h, 1940, 10);
    set_small_control_font(h, 1941, 10);
    theme();
    ShowWindow(h, 5);
    SetFocus(item(h, 1941));
    present_window(h);
}

unsafe fn commit_address_exception(h: Hwnd) {
    let parent = (*APP).address_exceptions_window;
    let entry = get_text(item(h, 1941)).trim().to_owned();
    if crate::browser_rules::validate_address_pattern(&entry).is_err() {
        MessageBoxW(
            h,
            wide(ui_text("Digite um endereço sem espaços.")).as_ptr(),
            wide(ui_text("Endereço inválido")).as_ptr(),
            0x30,
        );
        SetFocus(item(h, 1941));
        return;
    }
    if parent.is_null() {
        close_window(h);
        return;
    }
    let list = item(parent, 1936);
    let count = SendMessageW(list, 0x18b, 0, 0).max(0) as usize;
    for row in 0..count {
        let len = SendMessageW(list, 0x18a, row, 0).max(0) as usize;
        let mut buffer = vec![0u16; len.saturating_add(1)];
        SendMessageW(list, 0x189, row, buffer.as_mut_ptr() as isize);
        if String::from_utf16_lossy(&buffer[..len]).eq_ignore_ascii_case(&entry) {
            SendMessageW(list, 0x186, row, 0); // LB_SETCURSEL
            enable(parent, 1938, true);
            close_window(h);
            return;
        }
    }
    if count >= 128 {
        MessageBoxW(
            h,
            wide(ui_text("Limite de 128 padrões atingido.")).as_ptr(),
            wide("FlowDM").as_ptr(),
            0x30,
        );
        return;
    }
    let row = SendMessageW(list, 0x180, 0, wide(&entry).as_ptr() as isize);
    if row >= 0 {
        SendMessageW(list, 0x186, row as usize, 0);
        enable(parent, 1938, true);
    }
    close_window(h);
}

unsafe fn delete_selected_address_exception(h: Hwnd) {
    let list = item(h, 1936);
    let selected = SendMessageW(list, 0x188, 0, 0); // LB_GETCURSEL
    if selected >= 0 {
        SendMessageW(list, 0x182, selected as usize, 0); // LB_DELETESTRING
    }
    let count = SendMessageW(list, 0x18b, 0, 0);
    let next = if count <= 0 {
        -1
    } else {
        selected.min(count - 1)
    };
    if next >= 0 {
        SendMessageW(list, 0x186, next as usize, 0);
    }
    enable(h, 1938, next >= 0);
}

unsafe fn open_panel_exceptions_dialog(parent: Hwnd) {
    if !(*APP).exceptions_window.is_null() {
        present_window((*APP).exceptions_window);
        return;
    }
    let h = window(
        ui_text("Exceções do painel de download"),
        490,
        300,
        parent,
        false,
    );
    (*APP).exceptions_window = h;
    label(
        h,
        ui_text("Não mostrar o painel de download do FlowDM para os seguintes sites:"),
        1930,
        [18, 16, 450, 28],
    );
    ctrl(
        h,
        "EDIT",
        "*.gstatic.com media.tenor.co media*.giphy.com",
        1931,
        0x00200000 | 0x4 | 0x40 | 0x80,
        [18, 54, 450, 126],
    );
    label(
        h,
        ui_text("Separe os nomes por espaços. Você pode usar asterisco como curinga."),
        1934,
        [18, 190, 450, 28],
    );
    button(h, ui_text("OK"), 1932, [268, 230, 82, 30]);
    button(h, ui_text("Cancelar"), 1933, [360, 230, 106, 30]);
    set_small_control_font(h, 1930, 10);
    set_small_control_font(h, 1931, 10);
    set_small_control_font(h, 1934, 10);
    theme();
    ShowWindow(h, 5);
    present_window(h);
}
const BROWSER_REGISTRATION_DONE: u32 = 0x8006;
static BROWSER_REGISTRATION_PENDING: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);
static BROWSER_REGISTRATION_RESULT: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

unsafe fn refresh_browser_registration_status(h: Hwnd) {
    use std::sync::atomic::Ordering;
    let pending = BROWSER_REGISTRATION_PENDING.load(Ordering::Acquire);
    let mut failed = false;
    let mut any_registered = false;
    for (ids, key) in [
        (
            &[5020, 5021, 5024][..],
            crate::browser_registration::BRAVE_CHROME_KEY,
        ),
        (&[5022][..], crate::browser_registration::EDGE_KEY),
        (&[5023][..], crate::browser_registration::FIREFOX_KEY),
    ] {
        let value = crate::browser_registration::query_default_value(key);
        failed |= value.is_err();
        for &id in ids {
            any_registered |= value.as_ref().is_ok_and(|entry| entry.is_some());
            set_check(h, id, value.as_ref().is_ok_and(|entry| entry.is_some()));
            enable(h, id, !pending && value.is_ok());
        }
    }
    set_text(
        item(h, 5026),
        if failed {
            ui_text("Não foi possível consultar o Registro.")
        } else if any_registered {
            // Item 08: already installed guidance.
            ui_text("Extensão já registrada: confira a versão na página de extensões do navegador.")
        } else {
            ui_text("Marque um navegador para registrar a extensão do FlowDM.")
        },
    );
    enable(h, 5003, !pending && any_registered && !failed);
}

unsafe fn refresh_browser_registration(h: Hwnd) {
    use std::sync::atomic::Ordering;
    if BROWSER_REGISTRATION_PENDING.swap(true, Ordering::AcqRel) {
        refresh_browser_registration_status(h);
        return;
    }

    // Use the current checkbox snapshot: only explicitly enabled targets are
    // refreshed. Brave and Chrome share one registration.
    let mut targets = Vec::new();
    if check(h, 5020) || check(h, 5021) || check(h, 5024) {
        targets.push((
            "--BraveChrome",
            "Brave, Chrome e Opera (integração compartilhada)",
        ));
    }
    if check(h, 5022) {
        targets.push(("--Edge", "Microsoft Edge"));
    }
    if check(h, 5023) {
        targets.push(("--Firefox", "Mozilla Firefox"));
    }
    if targets.is_empty() {
        BROWSER_REGISTRATION_PENDING.store(false, Ordering::Release);
        refresh_browser_registration_status(h);
        return;
    }

    refresh_browser_registration_status(h);
    let executable = std::env::current_exe().map(|path| path.with_file_name("FluxoDM-Browser.exe"));
    let main = (*APP).main as usize;
    std::thread::spawn(move || {
        use std::process::Command;
        let mut report = Vec::new();
        for (argument, browser) in targets {
            let result = executable
                .as_ref()
                .map_err(|error| error.to_string())
                .and_then(|helper| {
                    Command::new(helper)
                        .args(["--refresh-registration", argument])
                        .output()
                        .map_err(|error| error.to_string())
                });
            match result {
                Ok(output) if output.status.success() => {
                    report.push(format!("{browser}: registro atualizado."));
                }
                Ok(output) => {
                    let detail = String::from_utf8_lossy(&output.stderr).trim().to_string();
                    let detail = if detail.is_empty() {
                        format!("o auxiliar terminou com código {}.", output.status)
                    } else {
                        detail
                    };
                    report.push(format!("{browser}: falha — {detail}"));
                }
                Err(error) => report.push(format!("{browser}: falha — {error}")),
            }
        }
        let message = report.join("\n");
        if let Ok(mut result) = BROWSER_REGISTRATION_RESULT.lock() {
            *result = Some(message);
        }
        BROWSER_REGISTRATION_PENDING.store(false, Ordering::Release);
        unsafe {
            PostMessageW(main as Hwnd, BROWSER_REGISTRATION_DONE, 1, 0);
        }
    });
}

unsafe fn change_browser_registration(h: Hwnd, id: i32) {
    use std::sync::atomic::Ordering;
    let Some(target) = crate::browser_registration::checkbox_target(id) else {
        return;
    };
    let desired = check(h, id);
    if BROWSER_REGISTRATION_PENDING.swap(true, Ordering::AcqRel) {
        refresh_browser_registration_status(h);
        return;
    }
    refresh_browser_registration_status(h);
    let action = if desired { "--enable" } else { "--disable" };
    let result = std::env::current_exe().and_then(|exe| {
        std::process::Command::new(exe.with_file_name("FluxoDM-Browser.exe"))
            .args(["--set-registration", action, target])
            .spawn()
    });
    match result {
        Ok(mut child) => {
            let main = (*APP).main as usize;
            std::thread::spawn(move || {
                let _ = child.wait();
                BROWSER_REGISTRATION_PENDING.store(false, Ordering::Release);
                PostMessageW(main as Hwnd, BROWSER_REGISTRATION_DONE, 0, 0);
            });
        }
        Err(error) => {
            BROWSER_REGISTRATION_PENDING.store(false, Ordering::Release);
            refresh_browser_registration_status(h);
            MessageBoxW(
                h,
                wide(&error.to_string()).as_ptr(),
                wide("FlowDM").as_ptr(),
                0x30,
            );
        }
    }
}

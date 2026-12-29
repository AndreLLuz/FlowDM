unsafe fn torrent_entry_name(source: &str, id: u64) -> String {
    if crate::torrent::is_magnet_source(source) {
        format!("Magnet #{id}")
    } else {
        std::path::Path::new(source)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| format!("Torrent #{id}"))
    }
}
unsafe fn torrent_new_view() {
    (*APP).torrent_focus = None;
    (*APP).torrent_displayed_id = None;
    if !(*APP).torrent_window.is_null() {
        let h = (*APP).torrent_window;
        set_text(item(h, 701), "");
        let folder = torrent_placeholder_destination(
            std::path::Path::new(&(*APP).remembered_paths[6]),
            (*APP).next_id,
        );
        set_text(item(h, 703), &folder.to_string_lossy());
        set_text(item(h, 710), "0");
        set_text(item(h, 712), "256");
        set_text(item(h, 729), "40");
        torrent_render_view();
    }
}
unsafe fn torrent_show_entry(id: u64) {
    if !(*APP).torrent_jobs.contains_key(&id) {
        return;
    }
    if (*APP).torrent_focus != Some(id) {
        (*APP).torrent_focus = Some(id);
    }
    open_torrent();
    torrent_render_view();
}
unsafe fn open_torrent_with_source(source: &str) {
    torrent_new_view();
    open_torrent();
    if !(*APP).torrent_window.is_null() {
        let h = (*APP).torrent_window;
        set_text(item(h, 701), source.trim());
        torrent_command(h, 704);
    }
}

const MAGNET_PASTED_MESSAGE: u32 = 0x8007;

fn pasted_magnet(text: &str) -> Option<&str> {
    let source = text.trim();
    (crate::torrent::is_magnet_source(source) && crate::torrent::torrent_info_hash(source).is_ok())
        .then_some(source)
}

// Defer preparation until the edit control has finished the native paste.
// This also covers pastes through its context menu without interrupting typing.
unsafe extern "system" fn magnet_paste_subclass(h: Hwnd, m: u32, w: usize, l: isize, id: usize, _data: usize) -> isize {
    if m == 0x82 { RemoveWindowSubclass(h, Some(magnet_paste_subclass), id); }
    let paste = m == 0x0302 || (m == 0x0102 && w == 0x16) // WM_PASTE or Ctrl+V
        || (m == 0x0100 && w == 0x2d && GetKeyState(0x10) < 0); // Shift+Insert
    let result = DefSubclassProc(h, m, w, l);
    if paste && pasted_magnet(&get_text(h)).is_some() {
        PostMessageW(GetParent(h), MAGNET_PASTED_MESSAGE, h as usize, 0);
    }
    result
}

unsafe fn handle_magnet_paste(h: Hwnd, edit: Hwnd) {
    if (*APP).closing { return; }
    if h == (*APP).torrent_window && edit == item(h, 701) && (*APP).torrent_focus.is_none() {
        if pasted_magnet(&get_text(edit)).is_some() { torrent_command(h, 704); }
    } else if (*APP).confirm_windows.contains(&h) && edit == item(h, 301) {
        let text = get_text(edit);
        if let Some(source) = pasted_magnet(&text) {
            cancel_confirmation_metadata(h);
            close_window(h);
            open_torrent_with_source(source);
        }
    }
}
unsafe fn open_torrent() {
    if (*APP).closing {
        return;
    }
    if !(*APP).torrent_window.is_null() {
        ShowWindow((*APP).torrent_window, 5);
        torrent_render_view();
        return;
    }
    let title = format!("FlowDM v{} - Torrent / Magnet", env!("CARGO_PKG_VERSION"));
    let h = window_with_style(
        &title, 1160, 810, (*APP).main, false,
        DIALOG_STYLE | 0x00040000 | 0x00010000, 0, // WS_THICKFRAME | WS_MAXIMIZEBOX
    );
    (*APP).torrent_window = h;
    list_create(h, 721, [20, 15, 1100, 191],
        &[ui_text("Nome"), ui_text("Tamanho"), ui_text("Progresso"), ui_text("Estado"), "Seeds", "Peers", ui_text("Velocidade de download"), ui_text("Velocidade de upload"), ui_text("Tempo restante")],
        &[220, 95, 90, 130, 60, 60, 155, 150, 130]);
    label(
        h,
        ui_text("Link magnet ou caminho absoluto de um arquivo .torrent:"),
        700,
        [20, 214, 1100, 22],
    );
    edit(
        h,
        &startup_argument("--torrent").unwrap_or_default(),
        701,
        [20, 239, 850, 28],
    );
    SetWindowSubclass(item(h, 701), Some(magnet_paste_subclass), 8, 0);
    label(
        h,
        ui_text("Nova pasta de destino (uma por tarefa):"),
        702,
        [20, 274, 1100, 22],
    );
    let folder = torrent_placeholder_destination(
        std::path::Path::new(&(*APP).remembered_paths[6]),
        (*APP).next_id,
    ).to_string_lossy().into_owned();
    edit(
        h,
        &startup_argument("--torrent-output").unwrap_or(folder),
        703,
        [20, 298, 1100, 28],
    );
    button(h, ui_text("Selecionar arquivo .torrent..."), 720, [885, 239, 235, 28]);
    button(h, ui_text("Ler metadados"), 704, [20, 334, 150, 30]);
    button(h, ui_text("Nova tarefa"), 705, [190, 334, 150, 30]);
    // Segmented tab buttons (version B): no native tab control, so no
    // white strip behind them in the dark theme (0.1.7 item 06). The
    // hidden tab control below only keeps the selected index.
    for (index, title) in [ui_text("Geral"), "Trackers", "Peers", ui_text("Conteúdo"), ui_text("Velocidade")].iter().enumerate() {
        button(h, title, 730 + index as i32, [20 + index as i32 * 112, 373, 108, 30]);
    }
    let tabs = ctrl(h, "SysTabControl32", "", 722, 0, [0, 0, 1, 1]);
    ShowWindow(tabs, 0);
    for (index, title) in [ui_text("Geral"), "Trackers", "Peers", ui_text("Conteúdo"), ui_text("Velocidade")].iter().enumerate() {
        let mut text = wide(title);
        let tab = TorrentTabItem { mask: 1, state: 0, state_mask: 0, text: text.as_mut_ptr(), text_max: 0, image: -1, param: 0 };
        SendMessageW(tabs, 0x133e, index, &tab as *const _ as isize);
    }
    label(h, "", 723, [35, 410, 1060, 169]);
    list_create(h, 724, [35, 410, 1060, 169], &[ui_text("Endereço"), ui_text("Estado")], &[830, 200]);
    list_create(h, 725, [35, 410, 1060, 169], &[ui_text("Endereço"), ui_text("Cliente"), ui_text("Conexão"), ui_text("Estado"), ui_text("Baixado"), ui_text("Enviado"), ui_text("Peças verificadas")], &[190, 210, 100, 100, 140, 140, 150]);
    list_create(h, 726, [35, 435, 1060, 144], &[ui_text("Tempo"), "Download", "Upload"], &[200, 220, 220]);
    label(h, ui_text("Histórico desta sessão; amostras antigas são espaçadas para limitar a memória."), 727, [35, 410, 1060, 22]);
    label(
        h,
        "Arquivos: clique na seta para expandir a pasta e na caixa para selecionar.",
        706,
        [365, 414, 730, 22],
    );
    button(h, ui_text("Selecionar tudo"), 735, [35, 410, 155, 29]);
    button(h, ui_text("Selecionar nada"), 736, [200, 410, 155, 29]);
    for (index, title) in [ui_text("Nome"), ui_text("Tamanho"), ui_text("Progresso"), ui_text("Restante")].iter().enumerate() {
        ctrl(h, "STATIC", title, 737 + index as i32, 0x00800000 | 0x200, [35, 444, 100, 24]);
    }
    let content = ctrl(
        h,
        "LISTBOX",
        "",
        707,
        TABSTOP | 0x00800000 | 0x00200000 | 0x0001 | 0x0010 | 0x0040 | 0x0100 | 0x1000, // LBS_OWNERDRAWFIXED | LBS_HASSTRINGS
        [35, 468, 1060, 110],
    );
    SetWindowSubclass(content, Some(torrent_content_subclass), 7, 0);
    label(
        h,
        ui_text("Limites em KiB/s (0 = ilimitado):"),
        708,
        [20, 605, 275, 22],
    );
    label(h, ui_text("Limite de download"), 709, [265, 605, 130, 22]);
    edit(h, "0", 710, [400, 600, 70, 28]);
    label(h, ui_text("Limite de upload"), 711, [480, 605, 120, 22]);
    edit(h, "256", 712, [605, 600, 70, 28]);
    label(h, "Peers", 728, [685, 605, 45, 22]);
    edit(h, "40", 729, [735, 600, 55, 28]);
    button(h, ui_text("Aplicar"), 713, [810, 600, 120, 30]);
    button(h, ui_text("Iniciar selecionados"), 714, [20, 640, 200, 32]);
    button(h, ui_text("Pausar"), 715, [240, 640, 140, 32]);
    button(h, ui_text("Continuar"), 716, [400, 640, 140, 32]);
    label(
        h,
        ui_text("BitTorrent envia partes enquanto baixa; ao concluir, o envio e parado."),
        717,
        [20, 682, 1100, 24],
    );
    label(h,ui_text("Nova tarefa: informe uma origem e leia os metadados. Cada tarefa aparece na lista principal."),718,[20,710,930,55]);
    button(h, ui_text("Fechar janela"), 719, [960, 725, 160, 30]);
    // The page controls are siblings of the native tab strip, above its background.
    SetWindowPos(tabs, 1isize as Hwnd, 0, 0, 0, 0, 0x13);
    SendMessageW(tabs, 0x130c, 3, 0);
    layout_torrent(h);
    torrent_render_view();
    theme();
    ShowWindow(h, 5);
}

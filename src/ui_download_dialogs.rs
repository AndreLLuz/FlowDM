unsafe fn close_window(h: Hwnd) {
    if !h.is_null() && h == (*APP).torrent_window {
        ShowWindow(h, 0);
        return;
    }
    if h == (*APP).main && !h.is_null() {
        save_main_window();
        if (*APP).tray_style != 0 && !(*APP).exit_requested {
            if tray_ensure_icon() {
                ShowWindow(h, 0);
            }
            return;
        }
        request_shutdown();
        return;
    }
    if h.is_null() {
        return;
    }
    if h == (*APP).update_window {
        (*APP).update_window = null_mut();
    }
    if h == (*APP).delete_window {
        EnableWindow((*APP).main, 1);
    }
    if h == (*APP).support_window {
        support_release(h);
    }
    if h == (*APP).keyboard_window {
        (*APP).keyboard_window = null_mut();
    }
    if h == (*APP).context_menu_window {
        (*APP).context_menu_window = null_mut();
    }
    if h == (*APP).panel_custom_window {
        (*APP).panel_custom_window = null_mut();
    }
    if h == (*APP).add_format_window {
        (*APP).add_format_window = null_mut();
        (*APP).add_format_parent = null_mut();
    }
    if h == (*APP).exceptions_window {
        (*APP).exceptions_window = null_mut();
    }
    if h == (*APP).address_exceptions_window {
        (*APP).address_exceptions_window = null_mut();
        (*APP).address_exceptions_baseline = None;
    }
    if h == (*APP).add_address_exception_window {
        (*APP).add_address_exception_window = null_mut();
    }
    if h == (*APP).add_save_category_window {
        (*APP).add_save_category_window = null_mut();
    }
    if h == (*APP).progress_options {
        (*APP).progress_options = null_mut();
    }
    if h == (*APP).start_download_options {
        (*APP).start_download_options = null_mut();
    }
    if h == (*APP).antivirus_options {
        (*APP).antivirus_options = null_mut();
    }
    if h == (*APP).proxy_advanced_window {
        (*APP).proxy_advanced_window = null_mut();
    }
    DestroyWindow(h);
}
unsafe fn open_add_url() {
    if (*APP).closing {
        return;
    }
    if !(*APP).add_url_window.is_null() {
        ShowWindow((*APP).add_url_window, 5);
        present_window((*APP).add_url_window);
        SetFocus(item((*APP).add_url_window, 1901));
        return;
    }
    let h = window(ui_text("Adicionar nova URL"), 560, 150, (*APP).main, false);
    (*APP).add_url_window = h;
    label(h, ui_text("URL"), 1900, [18, 24, 52, 26]);
    edit(h, "", 1901, [72, 20, 365, 30]);
    button(h, ui_text("OK"), 1904, [455, 20, 85, 30]);
    button(h, ui_text("Cancelar"), 1905, [455, 64, 85, 30]);
    checkbox(h, ui_text("Usar autorização"), 1906, [18, 64, 205, 24]);
    enable(h, 1906, false);
    label(h, ui_text("Em breve"), 1907, [225, 64, 80, 24]);
    label(h, ui_text("Usuário"), 1908, [18, 104, 52, 26]);
    edit(h, "", 1909, [72, 100, 150, 30]);
    enable(h, 1909, false);
    label(h, ui_text("Senha"), 1910, [237, 104, 55, 26]);
    edit(h, "", 1911, [300, 100, 137, 30]);
    enable(h, 1911, false);
    theme();
    ShowWindow(h, 5);
    present_window(h);
    SetFocus(item(h, 1901));
}
unsafe fn finish_add_url(h: Hwnd, accept: bool) {
    if !accept || h != (*APP).add_url_window {
        close_window(h);
        return;
    }
    let url = get_text(item(h, 1901)).trim().to_owned();
    if !crate::browser_bridge::valid_url(&url) {
        MessageBoxW(
            h,
            wide(ui_text("Informe uma URL HTTP ou HTTPS válida.")).as_ptr(),
            wide("FlowDM").as_ptr(),
            0x30,
        );
        SetFocus(item(h, 1901));
        return;
    }
    close_window(h);
    let preferences = read_download_preferences(&(*APP).persistence_dir).unwrap_or_default();
    let confirm = open_confirm(false);
    if confirm.is_null() {
        return;
    }
    set_text(item(confirm, 301), &url);
    if !preferences.start_show_confirmation {
        set_text(item(confirm, 306), &default_destination());
        accept_download(confirm, !preferences.start_queue_only);
        return;
    }
    refresh_confirmation_metadata(confirm, &url, None);
    present_window(confirm);
}
unsafe fn open_confirm(force_new: bool) -> Hwnd {
    if (*APP).closing {
        return null_mut();
    }
    if !force_new && !(*APP).confirm.is_null() {
        ShowWindow((*APP).confirm, 5);
        present_window((*APP).confirm);
        return (*APP).confirm;
    }
    let h = window(
        ui_text("Informação do arquivo de download"),
        700,
        325,
        null_mut(),
        false,
    );
    let cascade = ((*APP).confirm_windows.len() as i32 % 8) * 28;
    SetWindowPos(
        h,
        null_mut(),
        150 + cascade,
        100 + cascade,
        0,
        0,
        0x0001 | 0x0004,
    );
    (*APP).confirm = h;
    (*APP).confirm_windows.push(h);
    let initial_output = if !(*APP).startup_consumed {
        startup_argument("--output")
    } else {
        None
    };
    let initial_url = if !(*APP).startup_consumed {
        startup_argument("--url")
    } else {
        None
    };
    (*APP).startup_consumed = true;
    (*APP).suggested_destinations.remove(&h);
    label(h, "URL", 300, [20, 22, 94, 24]);
    edit(
        h,
        &initial_url.clone().unwrap_or_default(),
        301,
        [115, 18, 545, 28],
    );
    // Sugere um nome seguro ao colar URL, mas não altera escolhas manuais.
    SendMessageW(item(h, 301), 0xc5, 32768, 0);
    SetWindowSubclass(item(h, 301), Some(magnet_paste_subclass), 8, 0);
    label(h, ui_text("Categoria"), 302, [20, 63, 94, 24]);
    let combo = ctrl(
        h,
        "COMBOBOX",
        "",
        303,
        TABSTOP | 0x200003,
        [115, 59, 280, 250],
    );
    for i in 0..CATS.len() {
        SendMessageW(combo, 0x143, 0, wide(category_text(i)).as_ptr() as isize);
    }
    SendMessageW(combo, 0x14e, 0, 0);
    label(h, ui_text("Fila"), 314, [450, 63, 35, 24]);
    let queue_combo = ctrl(
        h,
        "COMBOBOX",
        "",
        315,
        TABSTOP | 0x200003,
        [485, 59, 175, 230],
    );
    for q in &(*APP).queue_plan.queues {
        SendMessageW(
            queue_combo,
            0x143,
            0,
            wide(localized_queue_name(active_language(), &q.name)).as_ptr() as isize,
        );
    }
    let qi = (*APP)
        .queue_plan
        .queues
        .iter()
        .position(|q| q.id == (*APP).queue_plan.default_queue)
        .unwrap_or(0);
    SendMessageW(queue_combo, 0x14e, qi, 0);
    button(h, "+", 304, [405, 59, 30, 28]);
    enable(h, 304, false);
    label(h, ui_text("Salvar como..."), 305, [20, 104, 94, 24]);
    let initial_destination = initial_output.clone().unwrap_or_else(default_destination);
    edit(h, &initial_destination, 306, [115, 100, 545, 28]);
    if let Some(name) = Path::new(&initial_destination)
        .file_name()
        .and_then(|n| n.to_str())
    {
        let suggested_category = queues::classify(name);
        if suggested_category > 0 {
            SendMessageW(combo, 0x14e, suggested_category, 0);
        }
    }
    checkbox(
        h,
        ui_text("Relembrar este caminho para a categoria"),
        307,
        [115, 141, 545, 24],
    );
    set_check(h, 307, (*APP).remember_path);
    label(h, ui_text("Descrição"), 308, [20, 181, 94, 24]);
    edit(h, "", 309, [115, 177, 545, 28]);
    // A escolha de conexões permanece na configuração geral; a confirmação
    // usa o valor padrão sem expor esse ajuste nesta tela.
    button(h, ui_text("Baixar mais tarde"), 311, [115, 250, 170, 34]);
    let queue_only = read_download_preferences(&(*APP).persistence_dir)
        .unwrap_or_default()
        .start_queue_only;
    button(
        h,
        if queue_only {
            "Adicionar à fila"
        } else {
            ui_text("Iniciar download")
        },
        312,
        [300, 250, 170, 34],
    );
    button(h, ui_text("Cancelar"), 313, [490, 250, 170, 34]);
    if initial_output.is_none() {
        (*APP).suggested_destinations.insert(h, initial_destination);
        if let Some(url) = initial_url {
            refresh_confirmation_metadata(h, &url, None);
        }
    }
    if (*APP).confirm_windows.len() == 1 {
        EnableWindow((*APP).main, 0);
    }
    theme();
    ShowWindow(h, 5);
    SetFocus(item(h, 301));
    h
}
unsafe fn focused_confirmation() -> Hwnd {
    let mut focused = GetFocus();
    while !focused.is_null() {
        if (*APP).confirm_windows.contains(&focused) {
            return focused;
        }
        focused = GetParent(focused);
    }
    (*APP).confirm
}
unsafe fn accept_download(h: Hwnd, start: bool) {
    if (*APP).closing || (*APP).metadata_pending.contains_key(&h) {
        return;
    }
    let preferences = read_download_preferences(&(*APP).persistence_dir).unwrap_or_default();
    let start = start && !preferences.start_queue_only;
    let url = get_text(item(h, 301));
    if crate::torrent::is_magnet_source(url.trim_start()) {
        close_window(h);
        open_torrent_with_source(&url);
        return;
    }
    // If the user passed an HTTP URL on the command line, the filename is
    // suggested by open_confirm; manual edits to the destination take precedence.
    let destination = get_text(item(h, 306));
    if url.trim().is_empty() || destination.trim().is_empty() {
        MessageBoxW(
            h,
            wide(ui_text(
                "Preencha URL e destino absoluto para baixar o arquivo.",
            ))
            .as_ptr(),
            wide("FlowDM").as_ptr(),
            0x30,
        );
        return;
    }
    let duplicate_approved = (*APP)
        .duplicate_bypass
        .take()
        .is_some_and(|approved| approved == url);
    if !duplicate_approved {
        if let Some(target) = duplicate_download_id(&url) {
            let policy = read_duplicate_policy();
            open_duplicate_dialog(h, target, start);
            if policy != 0 {
                set_check((*APP).duplicate_window, 1832, policy == 1);
                set_check((*APP).duplicate_window, 1833, policy == 2);
                set_check((*APP).duplicate_window, 1834, policy == 3);
                set_check((*APP).duplicate_window, 1835, true);
                finish_duplicate_dialog(true);
            }
            return;
        }
    }
    if !valid_new_download(h, &url, &destination) {
        (*APP).pending_replacement = None;
        return;
    }
    let mut d = Download::demo();
    d.browser_headers = (*APP)
        .pending_browser_headers
        .remove(&h)
        .filter(|(original, _)| original == &url)
        .map(|(_, headers)| headers)
        .unwrap_or_default();
    d.real = true;
    d.total = 0;
    d.total_known = false;
    d.set_resume_capability(None);
    d.connections = crate::server_connections::new_download_limit(
        &(*APP).persistence_dir,
        &url,
        (*APP).default_connections,
    );
    d.id = (*APP).next_id;
    (*APP).next_id += 1;
    d.name = destination
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or("Arquivo-demo")
        .to_string();
    d.url = url;
    d.destination = destination.clone();
    if let Some((stage, target)) = (*APP).pending_replacement.as_ref() {
        if stage == &destination {
            d.name = Path::new(target)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(&d.name)
                .to_owned();
        }
    }
    d.description = get_text(item(h, 309));
    d.parts = [0; 32];
    d.category = SendMessageW(item(h, 303), 0x147, 0, 0).clamp(0, 6) as usize;
    if d.category == 0 && !(*APP).manual_category_selection.contains(&h) {
        d.category = queues::classify(&d.name);
    }
    let queue_index = SendMessageW(item(h, 315), 0x147, 0, 0).max(0) as usize;
    let queue_id = (&(*APP).queue_plan.queues)
        .get(queue_index)
        .map(|q| q.id)
        .unwrap_or((*APP).queue_plan.default_queue);
    let download_id = d.id;
    if let Some((stage, target)) = (*APP).pending_replacement.take() {
        if stage == destination {
            (*APP).replacement_targets.insert(download_id, target);
            if let Err(error) = persist_replacement_targets() {
                set_text(
                    item((*APP).main, 13),
                    &format!("Replacement recovery metadata could not be saved: {error}"),
                );
            }
        }
    }
    (*APP).remember_path = check(h, 307);
    if (*APP).remember_path {
        let folder = destination
            .rsplit_once(['\\', '/'])
            .map(|(p, _)| p)
            .unwrap_or(FOLDERS[d.category]);
        (*APP).remembered_paths[d.category] = folder.into();
        (*APP).queue_plan.category_dirs[d.category] = folder.into();
        (*APP).queue_dirty = true;
    }
    d.status = Status::Queued;
    d.limit = active_user_settings().new_task_limit();
    close_window((*APP).progress);
    (*APP).downloads.push(d);
    (*APP).queue_plan.assign(download_id, queue_id);
    (*APP).queue_dirty = true;
    (*APP).persistence_dirty = true;
    (*APP).selection = (*APP).downloads.len() - 1;
    (*APP).category = -1;
    close_window(h);
    rebuild_list();
    if start {
        start_real((*APP).selection);
        open_progress_if_started();
    }
}
unsafe fn open_complete() {
    if !(*APP).complete.is_null() {
        return;
    }
    let Some(d) = progress_selected() else { return };
    let h = window(
        if d.real {
            ui_text("Download completo")
        } else {
            ui_text("Download completo — DEMONSTRAÇÃO")
        },
        640,
        320,
        (*APP).main,
        false,
    );
    (*APP).complete = h;
    (*APP).complete_download_id = Some(d.id);
    label(
        h,
        &ui_format(
            "Download completo\r\nBaixado {} ({} Bytes)",
            &[format!("{}", size(d.total)), format!("{}", d.total)],
        ),
        400,
        [65, 20, 550, 52],
    );
    label(h, ui_text("Endereço:"), 401, [20, 90, 580, 24]);
    edit(h, &d.url, 402, [20, 116, 600, 30]);
    label(
        h,
        if d.real {
            ui_text("O arquivo foi salvo como:")
        } else {
            ui_text("O arquivo foi salvo como (simulado):")
        },
        403,
        [20, 158, 600, 24],
    );
    edit(h, &d.destination, 404, [20, 184, 600, 30]);
    SendMessageW(item(h, 402), 0xcf, 1, 0);
    SendMessageW(item(h, 404), 0xcf, 1, 0);
    let completed_path = completed_local_file(&d);
    let open_with_enabled = completed_path
        .as_ref()
        .is_some_and(|path| supports_open_with(path));
    for (i, s) in [
        ui_text("Abrir"),
        ui_text("Abrir com..."),
        ui_text("Abrir pasta"),
        ui_text("Fechar"),
    ]
    .iter()
    .enumerate()
    {
        button(h, s, 410 + i as i32, [20 + i as i32 * 152, 236, 140, 32]);
        if i == 0 {
            enable(h, 410 + i as i32, completed_path.is_some());
        } else if i == 2 {
            enable(h, 412, open_folder_available(&d));
        } else if i == 1 {
            enable(h, 411, open_with_enabled);
        }
    }
    checkbox(
        h,
        ui_text("Não mostrar esta mensagem na próxima vez"),
        414,
        [20, 284, 600, 24],
    );
    theme();
    ShowWindow(h, 5);
}

unsafe fn make_menu() {
    let m = CreateMenu();
    (*APP).root_menu = m;

    // Tarefas: estrutura inspirada no IDM, mantendo os recursos próprios do FlowDM.
    let tasks = CreatePopupMenu();
    menu_add(tasks, tr((*APP).language, "new_download"), 100, 0);
    menu_add(tasks, tr((*APP).language, "add_torrent"), 150, 0);
    menu_add(tasks, tr((*APP).language, "add_batch"), 160, 0x101);
    menu_add(
        tasks,
        tr((*APP).language, "add_clipboard_batch"),
        161,
        0x101,
    );
    menu_add(tasks, tr((*APP).language, "site_capture"), 162, 0x101);
    menu_separator(tasks);
    menu_add(tasks, tr((*APP).language, "link_grabber"), 163, 0x101);
    menu_separator(tasks);

    let export_menu = CreatePopupMenu();
    menu_add(export_menu, tr((*APP).language, "export_flux"), 164, 0x101);
    menu_add(export_menu, tr((*APP).language, "export_text"), 165, 0x101);
    menu_add(
        tasks,
        tr((*APP).language, "export"),
        export_menu as usize,
        0x10,
    );

    let import_menu = CreatePopupMenu();
    menu_add(import_menu, tr((*APP).language, "import_flux"), 166, 0x101);
    menu_add(import_menu, tr((*APP).language, "import_text"), 167, 0x101);
    menu_add(
        tasks,
        tr((*APP).language, "import"),
        import_menu as usize,
        0x10,
    );

    menu_separator(tasks);
    menu_add(tasks, tr((*APP).language, "exit"), 199, 0);
    menu_add_root(m, tr((*APP).language, "tasks"), tasks as usize, 0x10);

    for (name, entries) in [
        (
            tr((*APP).language, "file"),
            vec![
                (tr((*APP).language, "stop_download"), 102, 0),
                (tr((*APP).language, "erase"), 104, 0),
                (tr((*APP).language, "download_now"), 101, 0),
                (tr((*APP).language, "download_again"), 144, 0),
            ],
        ),
        (tr((*APP).language, "downloads"), vec![]),
        (tr((*APP).language, "view"), vec![]),
        (tr((*APP).language, "help"), vec![]),
        (help_text((*APP).language, "Apoie", "Support"), vec![]),
    ] {
        let sub = CreatePopupMenu();
        if name == tr((*APP).language, "view") {
            (*APP).view_menu = sub;
            menu_add(sub, tr((*APP).language, "hide_categories"), 661, 0);
            let sort = CreatePopupMenu();
            (*APP).sort_menu = sort;
            for (label, id) in [
                (tr((*APP).language, "sort_start_date"), 650),
                (tr((*APP).language, "sort_filename"), 651),
                (tr((*APP).language, "sort_size"), 652),
                (tr((*APP).language, "sort_progress"), 653),
                (tr((*APP).language, "sort_remaining"), 654),
                (tr((*APP).language, "sort_rate"), 655),
                (tr((*APP).language, "sort_description"), 656),
                (tr((*APP).language, "sort_path"), 657),
                (tr((*APP).language, "sort_reference"), 658),
                (tr((*APP).language, "sort_web_page"), 659),
            ] {
                menu_add(sort, label, id, 0);
            }
            menu_add(sub, tr((*APP).language, "organize"), sort as usize, 0x10);
            let toolbar = CreatePopupMenu();
            menu_add(toolbar, tr((*APP).language, "toolbar_large"), 662, 0);
            menu_add(toolbar, tr((*APP).language, "toolbar_small"), 663, 0);
            menu_add(sub, tr((*APP).language, "toolbar"), toolbar as usize, 0x10);
            let tray = CreatePopupMenu();
            menu_add(tray, tr((*APP).language, "tray_3d"), 665, 0);
            menu_add(tray, tr((*APP).language, "tray_classic"), 666, 0);
            menu_add(tray, tr((*APP).language, "tray_none"), 667, 0);
            menu_add(sub, tr((*APP).language, "tray_icon"), tray as usize, 0x10);
            CheckMenuRadioItem(
                tray,
                665,
                667,
                match (*APP).tray_style {
                    1 => 665,
                    2 => 666,
                    _ => 667,
                },
                0,
            );
            // Preferência própria do FlowDM, posicionada após o ícone da bandeja.
            menu_add(sub, tr((*APP).language, "startup"), 668, 0);
            CheckMenuItem(sub, 668, if (*APP).startup_enabled { 0x8 } else { 0 });
            // Ordem das opções nativas segue a referência visual do IDM.
            menu_add(sub, tr((*APP).language, "custom_urls"), 669, 0);
            menu_add(sub, tr((*APP).language, "dark_mode"), 664, 0);
            CheckMenuItem(sub, 664, if (*APP).dark { 0x8 } else { 0 });
            let font_menu = CreatePopupMenu();
            menu_add(font_menu, tr((*APP).language, "choose_font"), 670, 0);
            menu_add(font_menu, tr((*APP).language, "default_font"), 671, 0);
            menu_add(sub, tr((*APP).language, "font"), font_menu as usize, 0x10);
            menu_separator(sub);
            let languages = CreatePopupMenu();
            (*APP).language_menu = languages;
            for &index in &LANGUAGE_MENU_ORDER {
                let (display_name, _code) = LANGUAGES[index];
                let flags = 0;
                menu_add(languages, display_name, (750 + index) as usize, flags);
            }
            let position = LANGUAGE_MENU_ORDER
                .iter()
                .position(|&i| i == (*APP).language as usize)
                .unwrap_or(0);
            CheckMenuRadioItem(
                languages,
                0,
                LANGUAGE_MENU_ORDER.len() as u32 - 1,
                position as u32,
                0x400,
            );
            menu_add(
                sub,
                tr((*APP).language, "language"),
                languages as usize,
                0x10,
            );
        }
        if name == tr((*APP).language, "file") {
            (*APP).file_menu = sub;
        }
        if name == tr((*APP).language, "downloads") {
            (*APP).downloads_menu = sub;
            menu_add(sub, tr((*APP).language, "pause_all"), 170, 0);
            menu_add(sub, ui_text("Cancelar todos os downloads"), 171, 0);
            menu_separator(sub);
            menu_add(sub, tr((*APP).language, "delete_all_completed"), 105, 0);
            menu_separator(sub);
            menu_add(sub, tr((*APP).language, "find"), 172, 0);
            menu_add(sub, tr((*APP).language, "find_next"), 173, 0);
            menu_separator(sub);
            menu_add(sub, tr((*APP).language, "schedule"), 107, 0);
            let start_queue = CreatePopupMenu();
            menu_add(start_queue, tr((*APP).language, "start_main_queue"), 108, 0);
            menu_add(start_queue, tr((*APP).language, "start_sync_queue"), 178, 0);
            menu_add(
                sub,
                tr((*APP).language, "start_queue"),
                start_queue as usize,
                0x10,
            );
            let stop_queue = CreatePopupMenu();
            menu_add(stop_queue, tr((*APP).language, "stop_main_queue"), 109, 0);
            menu_add(stop_queue, tr((*APP).language, "stop_sync_queue"), 179, 0);
            menu_add(
                sub,
                tr((*APP).language, "stop_queue"),
                stop_queue as usize,
                0x10,
            );
            menu_separator(sub);
            let speed = CreatePopupMenu();
            (*APP).speed_menu = speed;
            menu_add(speed, tr((*APP).language, "enabled"), 180, 0);
            menu_add(speed, tr((*APP).language, "disabled"), 181, 0);
            // Estado inicial: limitador desligado e selecionado.
            CheckMenuRadioItem(speed, 180, 181, 181, 0);
            menu_separator(speed);
            menu_add(speed, tr((*APP).language, "speed_settings"), 182, 0);
            menu_add(
                sub,
                tr((*APP).language, "speed_limiter"),
                speed as usize,
                0x10,
            );
            menu_separator(sub);
            menu_add(sub, tr((*APP).language, "options"), 106, 0);
        } else if name == tr((*APP).language, "help") {
            for (key, id) in [
                ("help_index", 1300),
                ("help_tutorials", 1301),
                ("help_schedule", 1302),
                ("help_torrent", 1303),
                ("help_tip", 1304),
            ] {
                menu_add(sub, tr((*APP).language, key), id, 0);
            }
            menu_separator(sub);
            menu_add(sub, tr((*APP).language, "help_site"), 1305, 0);
            menu_add(sub, tr((*APP).language, "help_contact"), 1306, 0);
            menu_separator(sub);
            menu_add(sub, tr((*APP).language, "help_updates"), 1307, 0);
            menu_separator(sub);
            menu_add(sub, tr((*APP).language, "about"), 130, 0);
            menu_add(sub, tr((*APP).language, "help_share"), 1308, 0);
        } else if name == help_text((*APP).language, "Apoie", "Support") {
            menu_add(
                sub,
                help_text((*APP).language, "Apoie o FlowDM...", "Support FlowDM..."),
                1400,
                0,
            );
            menu_add(
                sub,
                help_text(
                    (*APP).language,
                    "Seja um colaborador",
                    "Become a contributor",
                ),
                1401,
                0,
            );
            menu_separator(sub);
            menu_add(
                sub,
                help_text((*APP).language, "Agradecimentos", "Acknowledgments"),
                1402,
                0,
            );
        } else {
            for (text, id, flags) in entries {
                menu_add(sub, text, id, flags);
            }
        }
        menu_add_root(m, name, sub as usize, 0x10);
    }
    SetMenu((*APP).main, m);
    DrawMenuBar((*APP).main);
}
unsafe fn apply_language_ui() {
    if (*APP).main.is_null() {
        return;
    }
    preserve_ltr_layout();
    layout_main();
    apply_toolbar_size();
    let lang = (*APP).language;
    for control in (*APP).controls.clone() {
        if let Some(key) = control.locale_key {
            let caption = tr(lang, key);
            let old = GetWindowLongPtrW(control.h, GWL_EXSTYLE) as u32;
            let reading = if text_reading_flags(caption) != 0 {
                WS_EX_RTLREADING
            } else {
                0
            };
            let new = (old & !WS_EX_RTLREADING) | reading;
            if new != old {
                SetWindowLongPtrW(control.h, GWL_EXSTYLE, new as isize);
            }
            SetWindowTextW(control.h, wide(caption).as_ptr());
            InvalidateRect(control.h, null(), 1);
        }
    }
    for (window, key) in (*APP).window_locale_keys.clone() {
        SetWindowTextW(window, wide(tr(lang, key)).as_ptr());
    }
    SetWindowTextW(
        (*APP).main,
        wide(&format!(
            "{} v{}",
            help_text(
                (*APP).language,
                "FlowDM — gerenciador de downloads",
                "FlowDM — download manager"
            ),
            env!("CARGO_PKG_VERSION")
        ))
        .as_ptr(),
    );
    for (id, key) in [
        (100, "add"),
        (101, "start"),
        (102, "stop"),
        (103, "stop_all"),
        (104, "delete"),
        (105, "delete_completed"),
        (106, "options"),
        (107, "schedule"),
        (108, "start_queue"),
        (109, "stop_queue"),
        (110, "theme"),
        (150, "magnet"),
        (111, "github"),
        (112, "support_toolbar"),
    ] {
        SetWindowTextW(item((*APP).main, id), wide(tr(lang, key)).as_ptr());
    }
    refresh_toolbar_tooltips();
    refresh_localized_dialogs();
    help_update_language();
    SetWindowTextW(item((*APP).main, 10), wide(tr(lang, "categories")).as_ptr());
    rebuild_category_tree();
    if !(*APP).list.is_null() {
        for (column, heading) in headings().iter().enumerate() {
            let mut definition: LvColumn = zeroed();
            let mut text = wide(heading);
            definition.mask = 4;
            definition.text = text.as_mut_ptr();
            definition.text_max = text.len() as i32;
            SendMessageW(
                (*APP).list,
                0x101a,
                column,
                &definition as *const _ as isize,
            );
        }
        rebuild_list();
        InvalidateRect((*APP).list, null(), 1);
    }
    InvalidateRect((*APP).main, null(), 1);
}
unsafe fn set_toolbar_multiline(button: Hwnd, compact: bool) {
    if button.is_null() {
        return;
    }
    let style = GetWindowLongPtrW(button, -16) as u32;
    let next = if compact {
        style | 0x2000
    } else {
        style & !0x2000
    };
    if next != style {
        SetWindowLongPtrW(button, -16, next as isize);
        InvalidateRect(button, null(), 1);
    }
}
unsafe fn apply_toolbar_size() {
    let h = (*APP).main;
    if h.is_null() {
        return;
    }
    let (client_width, _) = client(h);
    let fit_large = (*APP).toolbar_large && client_width >= 1154;
    let arrow_width = 12;
    let available = client_width - 16 - 2 * arrow_width;
    let width = (if fit_large { 80 } else { 64 }).min((available / 14).max(44));
    let gap = ((available - 14 * width) / 13).clamp(0, 2);
    let mut x = 8;
    for id in [
        100, 150, 101, 102, 103, 104, 105, 106, 107, 108, 113, 109, 114, 110, 111, 112,
    ] {
        let arrow = matches!(id, 113 | 114);
        let button_width = if arrow { arrow_width } else { width };
        let b = item(h, id);
        if !b.is_null() {
            set_toolbar_multiline(b, !fit_large && !arrow);
            SetWindowPos(
                b,
                null_mut(),
                sc(h, x),
                sc(h, 4),
                sc(h, button_width),
                sc(h, 66),
                0x4,
            );
            InvalidateRect(b, null(), 0);
        }
        x += button_width;
        if !matches!(id, 108 | 109) {
            x += gap;
        }
    }
}

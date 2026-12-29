unsafe fn command(h: Hwnd, id: i32, code: u32) {
    if h == (*APP).queue_name_window {
        queue_name_dialog_commands(id);
        return;
    }
    if h == (*APP).scheduler && queue_ui_commands(id, code) {
        return;
    }
    if support_command(h, id) || help_command(id) {
        return;
    }
    if columns_dialog_command(h, id) {
        return;
    }
    match id {
        113 | 114 => {
            let menu = CreatePopupMenu();
            if id == 113 {
                menu_add(menu, tr((*APP).language, "start_main_queue"), 108, 0);
                menu_add(menu, tr((*APP).language, "start_sync_queue"), 178, 0);
            } else {
                menu_add(menu, tr((*APP).language, "stop_main_queue"), 109, 0);
                menu_add(menu, tr((*APP).language, "stop_sync_queue"), 179, 0);
            }
            let mut button_rect = Rect::default();
            GetWindowRect(item(h, id), &mut button_rect);
            let selected = TrackPopupMenu(
                menu,
                0x100 | 0x2,
                button_rect.left,
                button_rect.bottom,
                0,
                (*APP).main,
                null(),
            );
            DestroyMenu(menu);
            if selected != 0 {
                command((*APP).main, selected, 0);
            }
            InvalidateRect(item(h, id), null(), 0);
        }
        5820 if h == (*APP).options => browse_sound(h),
        5821 if h == (*APP).options => preview_sound(h),
        5701 if h == (*APP).options => update_dialup_controls(h),
        5704 if h == (*APP).options && code == 1 => update_dialup_controls(h),
        5605 if h == (*APP).options => open_site_user(None),
        5606 if h == (*APP).options => {
            if let Some(index) = selected_site_user(h) {
                open_site_user(Some(index));
            }
        }
        5607 if h == (*APP).options => {
            if let Some(index) = selected_site_user(h) {
                let mut values = (*APP).site_users.clone();
                values.remove(index);
                if save_site_credentials(&(*APP).persistence_dir, &values).is_ok() {
                    (*APP).site_users = values;
                    refresh_site_users(h);
                } else {
                    MessageBoxW(
                        h,
                        wide("Não foi possível apagar as credenciais.").as_ptr(),
                        wide("Usuário").as_ptr(),
                        0x30,
                    );
                }
            }
        }
        5658 if h == (*APP).site_user_window => {
            let path = get_text(item(h, 5652));
            let user = get_text(item(h, 5655));
            let password = get_text(item(h, 5657));
            if path.trim().is_empty() || user.trim().is_empty() {
                MessageBoxW(
                    h,
                    wide("Informe o servidor e o usuário.").as_ptr(),
                    wide("Usuário").as_ptr(),
                    0x30,
                );
                return;
            }
            let protocol = get_text(item(h, 5651));
            let site = if path.contains("://") {
                if !["https://", "http://", "ftp://", "mms://"]
                    .iter()
                    .any(|prefix| path.trim().starts_with(prefix))
                {
                    MessageBoxW(
                        h,
                        wide("Use um endereço HTTP, HTTPS ou FTP.").as_ptr(),
                        wide("Usuário").as_ptr(),
                        0x30,
                    );
                    return;
                }
                path.trim().to_owned()
            } else {
                format!("{protocol}{}", path.trim())
            };
            let site = match crate::transport::site_credential_prefix(&site) {
                Some(prefix) => prefix.to_string(),
                None => {
                    MessageBoxW(h, wide("Informe HTTPS ou HTTP local (IP de loopback), sem usuário, senha, consulta ou fragmento.").as_ptr(), wide("Usuário").as_ptr(), 0x30);
                    return;
                }
            };
            let value = (site, user.trim().to_owned(), password);
            let mut values = (*APP).site_users.clone();
            if let Some(index) = (*APP).site_user_edit {
                if let Some(entry) = values.get_mut(index) {
                    *entry = value;
                }
            } else {
                values.push(value);
            }
            if let Err(error) = save_site_credentials(&(*APP).persistence_dir, &values) {
                MessageBoxW(
                    h,
                    wide(&format!(
                        "Não foi possível salvar as credenciais do site: {error}"
                    ))
                    .as_ptr(),
                    wide("Usuário").as_ptr(),
                    0x30,
                );
                return;
            }
            (*APP).site_users = values;
            refresh_site_users((*APP).options);
            close_window(h);
        }
        5659 if h == (*APP).site_user_window => close_window(h),
        5408 if h == (*APP).options => update_download_limit_controls(h),
        5405 if h == (*APP).options => open_server_exception(None),
        5407 if h == (*APP).options => {
            if let Some(index) = selected_server_exception(h) {
                open_server_exception(Some(index));
            }
        }
        5406 if h == (*APP).options => {
            if let Some(index) = selected_server_exception(h) {
                let mut values = (*APP).server_exceptions.clone();
                values.remove(index);
                save_server_exceptions(h, values);
            }
        }
        5426 if h == (*APP).server_exception_window => {
            let host = get_text(item(h, 5422));
            let protocol = SendMessageW(item(h, 5421), 0x147, 0, 0);
            let count = SendMessageW(item(h, 5425), 0x147, 0, 0);
            if !(0..SERVER_PROTOCOLS.len() as isize).contains(&protocol)
                || !(0..SERVER_CONNECTION_CHOICES.len() as isize).contains(&count)
            {
                MessageBoxW(
                    h,
                    wide(ui_text(
                        "Endereço ou destino inválido, ocupado ou protegido pelo download.",
                    ))
                    .as_ptr(),
                    wide("FlowDM").as_ptr(),
                    0x30,
                );
                return;
            }
            let value = (
                format!("{}{host}", SERVER_PROTOCOLS[protocol as usize]),
                u64::from(SERVER_CONNECTION_CHOICES[count as usize]),
            );
            if !crate::server_connections::valid_rule(&value.0) {
                MessageBoxW(
                    h,
                    wide(ui_text(
                        "Endereço ou destino inválido, ocupado ou protegido pelo download.",
                    ))
                    .as_ptr(),
                    wide("FlowDM").as_ptr(),
                    0x30,
                );
                return;
            }
            let mut values = (*APP).server_exceptions.clone();
            if let Some(index) = (*APP).server_exception_edit {
                values[index] = value;
            } else {
                values.push(value);
            }
            if save_server_exceptions(h, values) {
                close_window(h);
            }
        }
        5427 if h == (*APP).server_exception_window => close_window(h),
        5302 if h == (*APP).options => open_progress_options(),
        5304 if h == (*APP).options => open_start_download_options(),
        5320 if h == (*APP).options => open_antivirus_options(),
        5362 if h == (*APP).antivirus_options => browse_antivirus(h),
        5346 if h == (*APP).progress_options => {
            let mut preferences =
                read_download_preferences(&(*APP).persistence_dir).unwrap_or_default();
            let mode = SendMessageW(item(h, 5341), 0x147, 0, 0);
            if !(0..4).contains(&mode) {
                MessageBoxW(
                    h,
                    wide("Escolha um modo de abertura válido.").as_ptr(),
                    wide("FlowDM").as_ptr(),
                    0x30,
                );
                return;
            }
            preferences.progress_start = mode as u8;
            preferences.progress_show_speed = check(h, 5343);
            preferences.progress_show_completion = check(h, 5344);
            preferences.progress_show_hide_buttons = check(h, 5345);
            if let Err(error) = write_download_preferences(&(*APP).persistence_dir, &preferences) {
                MessageBoxW(
                    h,
                    wide(&format!("Não foi possível salvar: {error}")).as_ptr(),
                    wide("FlowDM").as_ptr(),
                    0x30,
                );
                return;
            }
            if !(*APP).progress.is_null() {
                tab_visibility();
            }
            close_window(h);
        }
        5347 if h == (*APP).progress_options => close_window(h),
        5350 if h == (*APP).start_download_options => enable(h, 5351, check(h, 5350)),
        5355 if h == (*APP).start_download_options => {
            let mut preferences =
                read_download_preferences(&(*APP).persistence_dir).unwrap_or_default();
            preferences.start_show_confirmation = check(h, 5350);
            preferences.start_queue_only = preferences.start_show_confirmation && check(h, 5351);
            if let Err(error) = write_download_preferences(&(*APP).persistence_dir, &preferences) {
                MessageBoxW(
                    h,
                    wide(&format!("Não foi possível salvar: {error}")).as_ptr(),
                    wide("FlowDM").as_ptr(),
                    0x30,
                );
                return;
            }
            close_window(h);
        }
        5356 if h == (*APP).start_download_options => close_window(h),
        5366 if h == (*APP).antivirus_options => {
            let executable = get_text(item(h, 5361)).trim().to_owned();
            let arguments = get_text(item(h, 5364));
            if !executable.is_empty() {
                let path = PathBuf::from(&executable);
                if !path.is_absolute()
                    || !path.is_file()
                    || !path
                        .extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
                {
                    MessageBoxW(
                        h,
                        wide("Escolha um executável .exe existente usando o caminho completo.")
                            .as_ptr(),
                        wide("FlowDM").as_ptr(),
                        0x30,
                    );
                    return;
                }
            }
            let mut preferences =
                read_download_preferences(&(*APP).persistence_dir).unwrap_or_default();
            preferences.antivirus_executable = executable;
            preferences.antivirus_arguments = arguments;
            if let Err(error) = write_download_preferences(&(*APP).persistence_dir, &preferences) {
                MessageBoxW(
                    h,
                    wide(&format!(
                        "Não foi possível salvar a configuração antivírus: {error}"
                    ))
                    .as_ptr(),
                    wide("FlowDM").as_ptr(),
                    0x30,
                );
                return;
            }
            close_window(h);
        }
        5367 if h == (*APP).antivirus_options => close_window(h),
        800 if h == (*APP).find_window => {
            let term = get_text(item(h, 791)).trim().to_owned();
            if !term.is_empty() {
                (*APP).search_term = term;
                close_window(h);
                find_next();
            }
        }
        801 if h == (*APP).find_window => close_window(h),
        814 if h == (*APP).speed_window => {
            let value = get_text(item(h, 811)).trim().parse::<u64>();
            match value {
                Ok(kib) if (1..=102_400).contains(&kib) => {
                    let always = check(h, 812);
                    if !save_speed_preferences(
                        h,
                        UserSettings {
                            speed_limiter_enabled: true,
                            speed_limiter_always_start: always,
                            speed_limit_kib: kib,
                            ..active_user_settings()
                        },
                    ) {
                        return;
                    }
                    close_window(h);
                    sync_all_real_limits();
                    set_text(
                        item((*APP).main, 13),
                        &ui_format(
                            "Limitador global ligado: {kib} KiB/s.",
                            &[format!("{}", kib)],
                        )
                        .replace("KiB/s", ui_text("KBytes/seg")),
                    );
                }
                _ => {
                    MessageBoxW(
                        h,
                        wide(
                            &ui_text("Informe um limite entre 1 e 102400 KiB/s.")
                                .replace("KiB/s", ui_text("KBytes/seg")),
                        )
                        .as_ptr(),
                        wide("FlowDM").as_ptr(),
                        0x30,
                    );
                }
            }
        }
        815 if h == (*APP).speed_window => close_window(h),
        150 => {
            torrent_new_view();
            open_torrent();
        }
        650..=659 => {
            (*APP).header_sort = None;
            (*APP).header_sort_descending = false;
            (*APP).sort_mode = (id - 650) as usize;
            if !(*APP).sort_menu.is_null() {
                CheckMenuRadioItem((*APP).sort_menu, 650, 659, id as u32, 0);
            }
            rebuild_list();
        }
        661 => {
            (*APP).categories_visible = !(*APP).categories_visible;
            if !(*APP).view_menu.is_null() {
                CheckMenuItem(
                    (*APP).view_menu,
                    661,
                    0x400 | if (*APP).categories_visible { 0 } else { 0x8 },
                );
            }
            layout_main();
        }
        662 | 663 => {
            (*APP).toolbar_large = id == 662;
            apply_toolbar_size();
            let toolbar = GetSubMenu((*APP).view_menu, 2);
            if !toolbar.is_null() {
                CheckMenuRadioItem(toolbar, 662, 663, id as u32, 0);
            }
        }
        665..=667 => {
            (*APP).tray_style = match id {
                665 => 1,
                666 => 2,
                _ => 0,
            };
            if let Err(e) = write_tray_style(&(*APP).persistence_dir, (*APP).tray_style) {
                MessageBoxW(
                    h,
                    wide(&ui_format(
                        "Não foi possível salvar a preferência do ícone: {e}",
                        &[format!("{}", e)],
                    ))
                    .as_ptr(),
                    wide("FlowDM").as_ptr(),
                    0x30,
                );
            }
            tray_apply_style();
            let tray = GetSubMenu((*APP).view_menu, 3);
            if !tray.is_null() {
                CheckMenuRadioItem(tray, 665, 667, id as u32, 0);
            }
        }
        668 => {
            let enabled = !(*APP).startup_enabled;
            match set_startup_enabled(enabled) {
                Ok(()) => {
                    (*APP).startup_enabled = enabled;
                    CheckMenuItem((*APP).view_menu, 668, 0x400 | if enabled { 0x8 } else { 0 });
                }
                Err(e) => {
                    MessageBoxW(
                        h,
                        wide(&ui_format(
                            "Não foi possível alterar a inicialização com o Windows: {e}",
                            &[format!("{}", e)],
                        ))
                        .as_ptr(),
                        wide("FlowDM").as_ptr(),
                        0x30,
                    );
                }
            }
        }
        600..=640 => {}
        146 => open_scheduler(),
        750..=788 => {
            let selected_language = (id - 750) as u8;
            // Stable indices preserve existing saved language preferences.
            if selected_language as usize >= LANGUAGES.len() {
                return;
            }
            let previous_language = (*APP).language;
            (*APP).language = selected_language;
            if let Err(error) = save_current_settings() {
                (*APP).language = previous_language;
                MessageBoxW(
                    h,
                    wide(&ui_format(
                        "Não foi possível salvar o idioma: {error}",
                        &[format!("{}", error)],
                    ))
                    .as_ptr(),
                    wide("FlowDM — gerenciador de downloads").as_ptr(),
                    0x30,
                );
                return;
            }
            UI_LANGUAGE.store(selected_language, std::sync::atomic::Ordering::Relaxed);
            let old_menu = GetMenu((*APP).main);
            make_menu();
            if !old_menu.is_null() {
                DestroyMenu(old_menu);
            }
            apply_language_ui();
        }
        730..=734 if h == (*APP).torrent_window => {
            SendMessageW(item(h, 722), 0x130c, (id - 730) as usize, 0);
            torrent_render_view();
        }
        710 | 712 | 729 if h == (*APP).torrent_window => torrent_render_view(),
        735 | 736 if h == (*APP).torrent_window => torrent_command(h, id),
        700..=720 => torrent_command(h, id),
        112 => support_open(),
        111 => {
            let result = ShellExecuteW(
                h,
                wide("open").as_ptr(),
                wide(FLUXODM_GITHUB).as_ptr(),
                null(),
                null(),
                1,
            );
            if result as usize <= 32 {
                MessageBoxW(
                    h,
                    wide(ui_text(
                        "Não foi possível abrir a página do FlowDM — gerenciador de downloads no GitHub.",
                    ))
                    .as_ptr(),
                    wide("FlowDM — gerenciador de downloads").as_ptr(),
                    0x30,
                );
            }
        }
        100 => {
            if !(*APP).closing {
                open_add_url();
            }
        }
        1904 if h == (*APP).add_url_window => finish_add_url(h, true),
        1905 if h == (*APP).add_url_window => close_window(h),
        101 | 102 | 103 => {
            let selected = selected_downloads();
            let ids = if id == 103 {
                (*APP).downloads.iter().map(|d| d.id).collect()
            } else {
                batch_action_ids(&selected, id == 101)
            };
            for task_id in ids {
                let Some(idx) = (*APP).downloads.iter().position(|d| d.id == task_id) else {
                    continue;
                };
                if let Some(d) = (&(*APP).downloads).get(idx) {
                    if torrent_source(&d.url) {
                        if id == 101 {
                            torrent_resume_id(d.id);
                        } else {
                            torrent_pause_id(d.id);
                        }
                        continue;
                    }
                }
                if id == 101 {
                    start_real(idx);
                } else {
                    stop_real(idx, false);
                }
            }
            if id == 101 && selected.len() == 1 {
                open_progress_if_started();
            }
            update_list();
            update_progress();
        }
        108 => queue_start(1),
        109 => queue_stop(1),
        178 => queue_start(2),
        179 => queue_stop(2),
        170 | 171 => {
            let cancel = id == 171;
            if cancel && MessageBoxW(h, wide(ui_text("Cancelar todos os downloads HTTP? Os dados parciais serão apagados e será necessário baixar novamente. Os torrents serão pausados.")).as_ptr(), wide(ui_text("Confirmar cancelamento")).as_ptr(), 0x34 | 0x100) != 6 {
                return;
            }
            let indices: Vec<usize> = (*APP)
                .downloads
                .iter()
                .enumerate()
                .filter(|(_, d)| d.status != Status::Complete && d.status != Status::Stopping)
                .map(|(idx, _)| idx)
                .collect();
            for idx in indices {
                if let Some(d) = (&(*APP).downloads).get(idx) {
                    if torrent_source(&d.url) {
                        torrent_pause_id(d.id);
                    } else {
                        stop_real(idx, cancel);
                    }
                }
            }
            update_list();
            update_controls();
            if cancel {
                set_text(
                    item((*APP).main, 13),
                    ui_text("Cancelamento dos downloads HTTP solicitado."),
                );
            } else {
                set_text(
                    item((*APP).main, 13),
                    ui_text("Todos os downloads ativos foram pausados."),
                );
            }
        }
        172 => open_find_dialog(),
        173 => find_next(),
        180 => {
            if !save_global_speed(h, true, (*APP).speed_limit_kib) {
                return;
            }
            sync_all_real_limits();
            set_text(
                item((*APP).main, 13),
                &ui_format(
                    "Limitador global ligado: {} KiB/s.",
                    &[format!("{}", (*APP).speed_limit_kib)],
                )
                .replace("KiB/s", ui_text("KBytes/seg")),
            );
        }
        181 => {
            if !save_global_speed(h, false, (*APP).speed_limit_kib) {
                return;
            }
            sync_all_real_limits();
            set_text(
                item((*APP).main, 13),
                ui_text("Limitador global desligado."),
            );
        }
        182 => open_speed_dialog(),
        144 => {
            if let Some(d) = selected() {
                if d.real && !torrent_source(&d.url) && d.status == Status::Complete {
                    let original = PathBuf::from(&d.destination);
                    let parent = original
                        .parent()
                        .unwrap_or_else(|| std::path::Path::new(""));
                    let stem = original
                        .file_stem()
                        .and_then(|v| v.to_str())
                        .unwrap_or("download");
                    let extension = original.extension().and_then(|v| v.to_str()).unwrap_or("");
                    let mut number = 2u32;
                    let destination = loop {
                        let filename = if extension.is_empty() {
                            format!("{stem} ({number})")
                        } else {
                            format!("{stem} ({number}).{extension}")
                        };
                        let candidate = parent.join(filename);
                        if !candidate.exists()
                            && !crate::transport::part_path_public(&candidate).exists()
                        {
                            break candidate.to_string_lossy().into_owned();
                        }
                        number = number.saturating_add(1);
                        if number == u32::MAX {
                            MessageBoxW(
                                h,
                                wide(ui_text(
                                    "Não foi possível encontrar um nome de destino livre.",
                                ))
                                .as_ptr(),
                                wide("FlowDM").as_ptr(),
                                0x30,
                            );
                            return;
                        }
                    };
                    let confirm = open_confirm(false);
                    if !confirm.is_null() {
                        (*APP).suggested_destinations.remove(&confirm);
                        cancel_confirmation_metadata(confirm);
                        set_text(item(confirm, 301), &d.url);
                        set_text(item(confirm, 306), &destination);
                    }
                }
            }
        }
        104 => open_delete_confirmation(),
        1801 if h == (*APP).delete_window => {
            if check(h, 1801) {
                set_check(h, 1802, false);
            }
            enable(h, 1802, !check(h, 1801));
        }
        1803 if h == (*APP).delete_window => {
            let disk = check(h, 1801);
            if !(*APP).delete_target.is_empty() {
                let targets = (*APP).delete_target.clone();
                let skip = !disk && check(h, 1802);
                if let Err(e) = std::fs::write(
                    (*APP).persistence_dir.join("delete-list-confirmation.json"),
                    if skip { "true" } else { "false" },
                ) {
                    MessageBoxW(
                        h,
                        wide(&e.to_string()).as_ptr(),
                        wide("FlowDM").as_ptr(),
                        0x30,
                    );
                    return;
                }
                close_window(h);
                request_delete(targets, disk);
            }
        }
        1804 if h == (*APP).delete_window => close_window(h),
        105 => {
            torrent_remove_completed();
            close_window((*APP).progress);
            close_window((*APP).complete);
            let ids: Vec<_> = (*APP)
                .downloads
                .iter()
                .filter(|d| d.status == Status::Complete)
                .map(|d| d.id)
                .collect();
            (*APP)
                .downloads
                .retain(|d| d.status != Status::Complete || torrent_source(&d.url));
            for id in ids {
                (*APP).jobs.remove(&id);
                (*APP).queue_plan.remove(id);
            }
            (*APP).queue_dirty = true;
            (*APP).selection = usize::MAX;
            (*APP).persistence_dirty = true;
            rebuild_list();
            update_controls();
        }
        106 => open_options(),
        669 => open_columns_dialog(),
        670 => choose_application_font(),
        671 => reset_application_font(),
        107 => open_scheduler(),
        110 | 509 | 664 => {
            (*APP).dark = !(*APP).dark;
            if !(*APP).view_menu.is_null() {
                CheckMenuItem((*APP).view_menu, 664, if (*APP).dark { 0x8 } else { 0 });
            }
            theme();
            if let Err(e) = save_current_settings() {
                set_text(
                    item((*APP).main, 13),
                    &ui_format("Nao foi possivel salvar tema: {e}", &[format!("{}", e)]),
                );
            }
        }
        120 => {
            if let Some(d) = selected() {
                open_download_properties(d);
            }
        }
        145 => {
            if let Some(d) = selected().filter(|d| can_refresh_download_link(d)) {
                let id = d.id;
                open_download_properties(d.clone());
                if let Some((&window, _)) = (*APP)
                    .property_windows
                    .iter()
                    .find(|(_, (task, _))| *task == id)
                {
                    arm_link_refresh(window, &d);
                }
            }
        }
        130 => help_about(),
        199 => tray_exit(),
        200..=202 => {
            (*APP).tab = (id - 200) as usize;
            tab_visibility();
        }
        203 if h == (*APP).progress => download_tray_hide(h),
        230 => {
            (*APP).details = !(*APP).details;
            tab_visibility();
        }
        231 => {
            if progress_selected().is_some_and(|d| d.status == Status::Running) {
                stop_real((*APP).active, false);
            } else {
                start_real((*APP).active);
            }
            update_progress();
            update_list();
        }
        232 => {
            let Some(d) = progress_selected() else {
                return;
            };
            if MessageBoxW(h, wide(ui_text("Cancelar este download? O progresso parcial será perdido e será necessário baixar novamente. Para preservar o progresso, use Pausar.")).as_ptr(), wide(ui_text("Confirmar cancelamento")).as_ptr(), 0x34 | 0x100) != 6 {
                return;
            }
            if let Some(idx) = (*APP).downloads.iter().position(|item| item.id == d.id) {
                stop_real(idx, true);
                close_window((*APP).progress);
            }
            update_progress();
            update_list();
        }
        242 | 244 if h == (*APP).progress => {
            if id == 242
                || (id == 244
                    && check(h, 242)
                    && ((code == 0x300 && GetFocus() == item(h, 244)) || code == 0x200))
            {
                let on = check(h, 242);
                let value = if on {
                    let Some(value) = parse_task_speed(&get_text(item(h, 244))) else {
                        let message = format!(
                            "{} 1–10000000 KiB/s",
                            ui_text("Velocidade máxima do download:")
                        );
                        if id == 242 {
                            set_check(
                                h,
                                242,
                                progress_selected().is_some_and(|d| d.limit.is_some()),
                            );
                        }
                        if id == 242 || code == 0x200 {
                            MessageBoxW(h, wide(&message).as_ptr(), wide("FlowDM").as_ptr(), 0x30);
                        } else {
                            set_text(item((*APP).main, 13), &message);
                        }
                        return;
                    };
                    Some(value)
                } else {
                    None
                };
                if let Some(d) = (&mut (*APP).downloads).get_mut((*APP).active) {
                    d.limit = value;
                    (*APP).persistence_dirty = true;
                }
                for id in [243, 244, 245] {
                    enable(h, id, on);
                }
                sync_real_limit((*APP).active);
                if (*APP).remember_limit {
                    save_remembered_speed(h, true, value);
                }
                update_progress();
            }
        }
        246 if h == (*APP).progress => {
            let enabled = check(h, 246);
            let value = if enabled {
                progress_selected().and_then(|d| d.limit)
            } else {
                (*APP).remembered_limit
            };
            if !save_remembered_speed(h, enabled, value) {
                set_check(h, 246, (*APP).remember_limit);
            }
        }
        247 | 266 => {
            (*APP).tab = 0;
            tab_visibility();
        }
        261 => {
            (*APP).show_complete = check(h, 261);
            completion_options_enable(h);
            if let Err(e) = save_current_settings() {
                set_text(
                    item((*APP).main, 13),
                    &ui_format(
                        "Falha ao salvar aviso de conclusao: {e}",
                        &[format!("{}", e)],
                    ),
                );
            }
        }
        265 if h == (*APP).progress => completion_options_enable(h),
        311 => accept_download(h, false),
        312 => accept_download(h, true),
        140..=142 => selected_file_action(id, h),
        410..=412 => {
            selected_file_action(id, h);
            // The completion dialog is one-shot after any file action. The
            // launched application/Explorer window remains independent.
            if h == (*APP).complete {
                close_window(h);
            }
        }
        590..=598 if h == (*APP).options => {
            (*APP).options_tab = (id - 590) as usize;
            options_tab_visibility(h);
            if id == 590 {
                refresh_browser_registration_status(h);
            } else if id == 591 && (*APP).capture_rules_baseline.is_none() {
                // Reading or migrating shared rules can wait for another process.
                // Only do that work when the user opens the file types page.
                load_capture_type_controls(h);
            }
        }
        5501 if h == (*APP).options => import_system_proxy_settings(h),
        5535 if h == (*APP).options => open_proxy_advanced_dialog(),
        5510..=5513 if h == (*APP).options => {
            for radio_id in 5510..=5513 {
                set_check(h, radio_id, radio_id == id);
            }
            enable_manual_proxy(h, id == 5513);
        }
        5560 | 5565 | 5570 | 5575 if h == (*APP).proxy_advanced_window => {
            update_proxy_socks_controls(h);
        }
        5580 | 5581 if h == (*APP).proxy_advanced_window => {
            set_check(h, id, true);
            set_check(h, if id == 5580 { 5581 } else { 5580 }, false);
        }
        5583 if h == (*APP).proxy_advanced_window => {
            import_system_proxy_settings((*APP).options);
            let proxy = get_text(item((*APP).options, 5523));
            if !proxy.is_empty() {
                for field in [5561, 5566, 5571] {
                    set_text(item(h, field), &proxy);
                }
            }
        }
        5584 | 5585 if h == (*APP).proxy_advanced_window => close_window(h),
        5103 if h == (*APP).options => set_text(
            item(h, 5102),
            &crate::browser_rules::default_file_extensions()
                .join(" ")
                .to_ascii_uppercase(),
        ),
        5106 if h == (*APP).options => set_text(
            item(h, 5105),
            &crate::browser_rules::default_excluded_hosts().join(" "),
        ),
        5107 if h == (*APP).options => open_address_exceptions_dialog(),
        5207 if h == (*APP).options => {
            let selected = SendMessageW(item(h, 5203), 0x147, 0, 0);
            if selected >= 0 {
                let index = selected as usize;
                let current = if index < CATS.len() {
                    (*APP).queue_plan.category_dirs[index].clone()
                } else {
                    load_custom_save_categories()
                        .get(index - CATS.len())
                        .map(|category| category.folder.clone())
                        .unwrap_or_else(default_downloads_folder)
                };
                if let Some(folder) = browse_for_folder(h, 5206, PathBuf::from(current)) {
                    let path = folder.trim_end_matches('\\').to_string();
                    if index < CATS.len() {
                        (*APP).queue_plan.category_dirs[index] = path.clone();
                        (*APP).remembered_paths[index] = path;
                        (*APP).queue_dirty = true;
                    } else {
                        let mut categories = load_custom_save_categories();
                        if let Some(category) = categories.get_mut(index - CATS.len()) {
                            category.folder = folder;
                            let _ = save_custom_save_categories(&categories);
                        }
                    }
                }
            }
        }
        5211 if h == (*APP).options => {
            let current = temporary_folder_path(&(*APP).persistence_dir);
            if let Some(folder) = browse_for_folder(h, 5210, current) {
                let path = PathBuf::from(folder);
                if let Err(error) = save_temporary_folder(&(*APP).persistence_dir, &path) {
                    MessageBoxW(
                        h,
                        wide(&format!(
                            "Não foi possível salvar a pasta temporária: {error}"
                        ))
                        .as_ptr(),
                        wide("FlowDM").as_ptr(),
                        0x30,
                    );
                } else {
                    set_text(item(h, 5210), &format!("{}\\", path.to_string_lossy()));
                }
            }
        }
        5212 if h == (*APP).options => {
            (*APP).editing_standard_category = -1;
            open_new_save_category_dialog();
        }
        5204 if h == (*APP).options => {
            let selected = SendMessageW(item(h, 5203), 0x147, 0, 0);
            if selected > 0 && (selected as usize) < CATS.len() {
                open_edit_standard_category(selected as usize);
            }
        }
        5203 if h == (*APP).options && code == 1 => refresh_save_category_view(h),
        5225 if h == (*APP).add_save_category_window => {
            let enabled = check(h, 5225);
            enable(h, 5226, enabled);
            enable(h, 5227, enabled);
        }
        5231 if h == (*APP).add_save_category_window => browse_for_category_folder(h),
        5232 if h == (*APP).add_save_category_window => {
            if (*APP).editing_standard_category >= 0 {
                commit_standard_category_edit(h, (*APP).editing_standard_category as usize);
            } else {
                commit_new_save_category(h);
            }
        }
        5233 if h == (*APP).add_save_category_window => {
            (*APP).editing_standard_category = -1;
            close_window(h);
        }
        1937 if h == (*APP).address_exceptions_window => open_add_address_exception_dialog(),
        1938 if h == (*APP).address_exceptions_window => delete_selected_address_exception(h),
        1939 if h == (*APP).address_exceptions_window => {
            if !save_address_exceptions(h) {
                MessageBoxW(
                    h,
                    wide(ui_text("Não foi possível salvar a lista de exceções.")).as_ptr(),
                    wide("FlowDM").as_ptr(),
                    0x10,
                );
            } else {
                close_window(h);
            }
        }
        1945 if h == (*APP).address_exceptions_window => close_window(h),
        1936 if h == (*APP).address_exceptions_window && code == 1 => {
            enable(h, 1938, SendMessageW(item(h, 1936), 0x188, 0, 0) >= 0);
        }
        1942 if h == (*APP).add_address_exception_window => commit_address_exception(h),
        1943 if h == (*APP).add_address_exception_window => close_window(h),
        5004 if h == (*APP).options => {
            let requested = check(h, 5004);
            match set_startup_enabled(requested) {
                Ok(()) => {
                    refresh_startup_checkbox(h);
                    if (*APP).startup_enabled != requested {
                        show_startup_change_error(
                            h,
                            "O estado lido do Registro não corresponde à alteração solicitada.",
                        );
                    }
                }
                Err(error) => {
                    refresh_startup_checkbox(h);
                    show_startup_change_error(h, &error.to_string());
                }
            }
        }
        5003 if h == (*APP).options => refresh_browser_registration(h),
        5008 if h == (*APP).options => {
            MessageBoxW(
                h,
                wide(ui_text(
                    "Adicionar navegador manualmente ainda não está disponível nesta versão.",
                ))
                .as_ptr(),
                wide("FlowDM").as_ptr(),
                0x40,
            );
        }
        5020..=5024 if h == (*APP).options => change_browser_registration(h, id),
        5009 if h == (*APP).options => open_special_keys_dialog(),
        5010 if h == (*APP).options => open_context_menu_dialog(),
        5011 if h == (*APP).options => open_panel_custom_dialog(),
        1914 if h == (*APP).panel_custom_window => {
            let Ok(minimum_kb) = get_text(item(h, 1889)).trim().parse::<u32>() else {
                MessageBoxW(
                    h,
                    wide("Informe um tamanho mínimo inteiro a partir de zero.").as_ptr(),
                    wide("FlowDM").as_ptr(),
                    0x30,
                );
                return;
            };
            let mut prefs = crate::browser_rules::read_browser_ui_preferences();
            prefs.panels = crate::browser_rules::PanelPreferences {
                media_enabled: check(h, 1876),
                media_compact: check(h, 1877),
                links_enabled: check(h, 1899),
                links_compact: check(h, 1895),
                formats: get_text(item(h, 1883)),
                excluded_sites: get_text(item(h, 1909)),
                link_sites: get_text(item(h, 1902)),
                minimum_kb,
            };
            if crate::browser_rules::write_browser_ui_preferences(prefs).is_err() {
                MessageBoxW(
                    h,
                    wide("Não foi possível salvar os painéis.").as_ptr(),
                    wide("FlowDM").as_ptr(),
                    0x10,
                );
            } else {
                close_window(h);
            }
        }
        1915 if h == (*APP).panel_custom_window => close_window(h),
        1865 if h == (*APP).context_menu_window => {
            let mut prefs = crate::browser_rules::read_browser_ui_preferences();
            prefs.context_download_link = check(h, 1863);
            if crate::browser_rules::write_browser_ui_preferences(prefs).is_err() {
                MessageBoxW(
                    h,
                    wide(ui_text(
                        "Não foi possível salvar a preferência do menu do navegador.",
                    ))
                    .as_ptr(),
                    wide("FlowDM").as_ptr(),
                    0x10,
                );
            } else {
                close_window(h);
            }
        }
        1866 if h == (*APP).context_menu_window => close_window(h),
        1841 if h == (*APP).keyboard_window => {
            for key_id in 1842..=1845 {
                enable(h, key_id, check(h, 1841));
            }
        }
        1847 if h == (*APP).keyboard_window => {
            for key_id in 1848..=1851 {
                enable(h, key_id, check(h, 1847));
            }
            enable(h, 1858, check(h, 1847));
            enable(h, 1853, check(h, 1847));
        }
        1856 if h == (*APP).keyboard_window => {
            if save_special_keys_dialog(h) {
                close_window(h);
            }
        }
        1857 if h == (*APP).keyboard_window => close_window(h),
        535 if h == (*APP).options => {
            if !save_capture_type_controls(h) {
                return;
            }
            if !save_download_limits(h) {
                return;
            }
            let user_agent = get_text(item(h, 5317));
            if user_agent.trim().is_empty() || user_agent.contains(['\r', '\n']) {
                MessageBoxW(
                    h,
                    wide("Informe um User-Agent em uma única linha.").as_ptr(),
                    wide("FlowDM").as_ptr(),
                    0x30,
                );
                return;
            }
            if let Err(error) = std::fs::write(
                (*APP)
                    .persistence_dir
                    .join("manual-download-user-agent.txt"),
                user_agent.trim(),
            ) {
                MessageBoxW(
                    h,
                    wide(&format!("Não foi possível salvar o User-Agent: {error}")).as_ptr(),
                    wide("FlowDM").as_ptr(),
                    0x30,
                );
                return;
            }
            let duplicate_policy = SendMessageW(item(h, 541), 0x147, 0, 0);
            if !(0..=3).contains(&duplicate_policy) {
                MessageBoxW(
                    h,
                    wide("Escolha uma opcao valida para links duplicados.").as_ptr(),
                    wide("FlowDM").as_ptr(),
                    0x30,
                );
                return;
            }
            let duplicate_path = duplicate_policy_path();
            let policy_result = if duplicate_policy == 0 {
                std::fs::remove_file(duplicate_path).or_else(|e| {
                    if e.kind() == std::io::ErrorKind::NotFound {
                        Ok(())
                    } else {
                        Err(e)
                    }
                })
            } else {
                std::fs::create_dir_all(&(*APP).persistence_dir)
                    .and_then(|_| std::fs::write(duplicate_path, duplicate_policy.to_string()))
            };
            if let Err(error) = policy_result {
                MessageBoxW(
                    h,
                    wide(&format!(
                        "Nao foi possivel salvar a opcao de duplicidade: {error}"
                    ))
                    .as_ptr(),
                    wide("FlowDM").as_ptr(),
                    0x30,
                );
                return;
            }
            let selection = SendMessageW(item(h, 531), 0x147, 0, 0);
            if !(0..6).contains(&selection) {
                MessageBoxW(
                    h,
                    wide(ui_text("Escolha entre 1, 2, 4, 8, 16 e 32 conexões.")).as_ptr(),
                    wide("FlowDM").as_ptr(),
                    0x30,
                );
                return;
            }
            let count = SERVER_CONNECTION_CHOICES[selection as usize];
            let settings = UserSettings {
                connections: count,
                show_complete: check(h, 532),
                dark: check(h, 533),
                remember_path: check(h, 534),
                language: (*APP).language,
                use_server_creation_date: check(h, 5208),
                ..active_user_settings()
            };
            if (*APP).settings_blocked {
                MessageBoxW(h,wide(ui_text("O arquivo de configuracoes esta danificado. Ele foi preservado; corrija-o antes de salvar.")).as_ptr(),
                    wide("FlowDM").as_ptr(),0x30);
                return;
            }
            if let Err(e) = write_user_settings(&(*APP).persistence_dir, settings) {
                MessageBoxW(
                    h,
                    wide(&ui_format(
                        "Erro ao salvar configuracoes: {e}",
                        &[format!("{}", e)],
                    ))
                    .as_ptr(),
                    wide("FlowDM").as_ptr(),
                    0x30,
                );
                return;
            }
            let mut download_preferences = match read_download_preferences(&(*APP).persistence_dir)
            {
                Ok(value) => value,
                Err(error) => {
                    MessageBoxW(
                        h,
                        wide(&format!(
                            "Preferências de Downloads inválidas; arquivo preservado: {error}"
                        ))
                        .as_ptr(),
                        wide("FlowDM").as_ptr(),
                        0x30,
                    );
                    return;
                }
            };
            download_preferences.ignore_partial_mtime = check(h, 5306);
            if let Err(error) =
                write_download_preferences(&(*APP).persistence_dir, &download_preferences)
            {
                MessageBoxW(
                    h,
                    wide(&format!(
                        "Não foi possível salvar as opções de Downloads: {error}"
                    ))
                    .as_ptr(),
                    wide("FlowDM").as_ptr(),
                    0x30,
                );
                return;
            }
            if let Err(_error) = save_proxy_controls(h) {
                MessageBoxW(h, wide("Não foi possível salvar o proxy. Confira host, porta, protocolos e credenciais.").as_ptr(), wide("FlowDM").as_ptr(), 0x30);
                return;
            }
            if let Err(error) = save_sound_options(h) {
                MessageBoxW(
                    h,
                    wide(&format!("Não foi possível salvar os sons: {error}")).as_ptr(),
                    wide("FlowDM").as_ptr(),
                    0x30,
                );
                return;
            }
            if write_update_preference(&(*APP).persistence_dir, check(h, 5027)).is_err() {
                MessageBoxW(
                    h,
                    wide(ui_text("update_failed")).as_ptr(),
                    wide("FlowDM").as_ptr(),
                    0x30,
                );
                return;
            }
            let clipboard_requested = check(h, 5005);
            let clipboard_previous = (*APP).clipboard_auto_capture;
            if let Err(error) =
                write_clipboard_capture_preference(&(*APP).persistence_dir, clipboard_requested)
            {
                MessageBoxW(
                    h,
                    wide(&format!(
                        "Não foi possível salvar a preferência da área de transferência: {error}"
                    ))
                    .as_ptr(),
                    wide("FlowDM").as_ptr(),
                    0x30,
                );
                return;
            }
            if clipboard_requested != clipboard_previous {
                if let Err(error) = set_clipboard_capture_listener(clipboard_requested) {
                    let _ = write_clipboard_capture_preference(
                        &(*APP).persistence_dir,
                        clipboard_previous,
                    );
                    set_check(h, 5005, clipboard_previous);
                    MessageBoxW(h, wide(&format!("Não foi possível alterar o monitoramento da área de transferência: {error}")).as_ptr(),
                        wide("FlowDM").as_ptr(), 0x30);
                    return;
                }
                (*APP).clipboard_auto_capture = clipboard_requested;
            }
            let theme_changed = (*APP).dark != settings.dark;
            (*APP).default_connections = settings.connections;
            (*APP).show_complete = settings.show_complete;
            (*APP).remember_path = settings.remember_path;
            (*APP).use_server_creation_date = settings.use_server_creation_date;
            (*APP).dark = settings.dark;
            if !(*APP).progress.is_null() {
                set_check((*APP).progress, 261, settings.show_complete);
                completion_options_enable((*APP).progress);
            }
            if theme_changed {
                theme();
            }
            close_window(h);
            set_text(
                item((*APP).main, 13),
                ui_text(
                    "Configuracoes salvas. Novos downloads usarao o numero escolhido de conexoes.",
                ),
            );
        }
        537 if h == (*APP).options => {
            if let Err(e) = std::env::current_exe().and_then(|exe| {
                std::process::Command::new(exe.with_file_name("FluxoDM-Browser.exe")).spawn()
            }) {
                MessageBoxW(
                    h,
                    wide(&e.to_string()).as_ptr(),
                    wide("FlowDM").as_ptr(),
                    0x30,
                );
            }
        }
        536 if h == (*APP).options => close_window(h),
        313 if (*APP).auto_capture_windows.contains(&h) => {
            cancel_auto_capture_confirmation(h);
        }
        313 | 413 | 510 => close_window(h),
        19202 if h == (*APP).update_window => {
            if let Some(release) = &(*APP).update_release {
                help_open_url(&release.page());
            }
        }
        19203 if h == (*APP).update_window => begin_update(),
        19204 if h == (*APP).update_window => close_window(h),
        1825 if h == (*APP).cancel_warning => finish_browser_cancel_warning(true),
        1826 if h == (*APP).cancel_warning => finish_browser_cancel_warning(false),
        1827 if h == (*APP).cancel_warning => open_cancel_warning_pattern(),
        1828 if h == (*APP).cancel_warning => open_cancel_warning_domain(),
        1836 if h == (*APP).duplicate_window => finish_duplicate_dialog(true),
        1837 if h == (*APP).duplicate_window => finish_duplicate_dialog(false),
        414 => {
            (*APP).show_complete = !check(h, 414);
            if let Err(e) = save_current_settings() {
                set_text(
                    item((*APP).main, 13),
                    &ui_format(
                        "Falha ao salvar aviso de conclusao: {e}",
                        &[format!("{}", e)],
                    ),
                );
            }
        }
        _ => {}
    }
    update_controls();
}
unsafe fn notify(lp: isize) -> isize {
    let hdr = &*(lp as *const NmHdr);
    if hdr.hwnd == (*APP).list && hdr.code == (-108i32) as u32 {
        let click = &*(lp as *const SoundListChange);
        if let Some(sort) = main_header_sort_for_column(click.subitem) {
            let (sort, descending) =
                next_header_sort_state((*APP).header_sort, (*APP).header_sort_descending, sort);
            (*APP).header_sort = Some(sort);
            (*APP).header_sort_descending = descending;
            rebuild_list();
        }
        return 0;
    }
    if hdr.hwnd == (*APP).columns_list && hdr.code == (-101i32) as u32 && !(*APP).columns_refreshing
    {
        let change = &*(lp as *const SoundListChange);
        if let Some(column) = columns_list_column(&(*APP).columns_order, change.row) {
            if change.changed & 0x0008 != 0 && change.new_state & 0x0002 != 0 {
                columns_commit_width((*APP).columns_window);
                (*APP).columns_selected = column;
            }
            if let Some(visible) =
                columns_list_visibility(change.old_state, change.new_state, change.changed)
            {
                if !visible
                    && (*APP)
                        .columns_visible
                        .iter()
                        .filter(|value| **value)
                        .count()
                        == 1
                {
                    MessageBoxW(
                        (*APP).columns_window,
                        wide(ui_text("Mantenha pelo menos uma coluna visível.")).as_ptr(),
                        wide("FlowDM").as_ptr(),
                        0x30,
                    );
                } else if visible {
                    columns_show_last(
                        &mut (*APP).columns_order,
                        &mut (*APP).columns_visible,
                        column,
                    );
                    columns_list_rebuild();
                    apply_columns();
                } else if columns_hide(&mut (*APP).columns_visible, column) {
                    apply_columns();
                }
            }
            columns_dialog_refresh((*APP).columns_window);
        }
        return 0;
    }
    if !(*APP).torrent_window.is_null() && torrent_notify(hdr) {
        return 0;
    }
    if !(*APP).scheduler.is_null()
        && hdr.hwnd == item((*APP).scheduler, 626)
        && hdr.code == (-101i32) as u32
    {
        let row = SendMessageW(hdr.hwnd, 0x100c, usize::MAX, 2);
        let count = SendMessageW(hdr.hwnd, 0x1004, 0, 0);
        enable((*APP).scheduler, 627, row > 0);
        enable((*APP).scheduler, 628, row >= 0 && row + 1 < count);
    }
    if !(*APP).options.is_null()
        && hdr.hwnd == item((*APP).options, 5804)
        && hdr.code == (-101i32) as u32
    {
        update_sound_buttons((*APP).options);
    }
    if !(*APP).options.is_null()
        && hdr.hwnd == item((*APP).options, 5804)
        && hdr.code == (-100i32) as u32
        && !(*APP).sound_programmatic_update
    {
        let change = &*(lp as *const SoundListChange);
        if change.row >= 0
            && (change.row as usize) < SOUND_EVENTS.len()
            && change.changed & 8 != 0
            && change.old_state & 0xf000 == 0x1000
            && change.new_state & 0xf000 == 0x2000
        {
            // Veto the check until the file dialog returns a path. Open the
            // dialog after the native list has finished processing the click.
            PostMessageW(
                (*APP).options,
                BROWSE_SOUND_EVENT_MESSAGE,
                change.row as usize,
                0,
            );
            return 1;
        }
    }
    if !(*APP).options.is_null()
        && hdr.hwnd == item((*APP).options, 5604)
        && hdr.code == (-101i32) as u32
    {
        let selected = selected_site_user((*APP).options).is_some();
        enable((*APP).options, 5606, selected);
        enable((*APP).options, 5607, selected);
    }
    if !(*APP).options.is_null()
        && hdr.hwnd == item((*APP).options, 5404)
        && hdr.code == (-101i32) as u32
    {
        let selected = selected_server_exception((*APP).options).is_some();
        enable((*APP).options, 5406, selected);
        enable((*APP).options, 5407, selected);
    }
    if hdr.hwnd == item((*APP).panel_custom_window, 1883)
        && (hdr.code == (-2i32) as u32 || hdr.code == (-101i32) as u32)
    {
        let selected = SendMessageW(hdr.hwnd, 0x100c, usize::MAX, 2) >= 0;
        enable((*APP).panel_custom_window, 1889, selected);
    }
    if hdr.code == (-12i32) as u32 {
        let draw = &mut *(lp as *mut CustomDraw);
        let main_header = SendMessageW((*APP).list, 0x101f, 0, 0) as Hwnd;
        let con_header = if (*APP).connections.is_null() {
            null_mut()
        } else {
            SendMessageW((*APP).connections, 0x101f, 0, 0) as Hwnd
        };
        if hdr.hwnd == (*APP).list {
            if draw.stage == 1 {
                return 0x10;
            }
            if draw.stage == 2 {
                draw_grid_on_dc(hdr.hwnd, draw.dc);
            }
            return 0;
        }
        if hdr.hwnd == main_header || hdr.hwnd == con_header {
            if draw.stage == 1 {
                return 0x20;
            }
            if draw.stage == 0x10001 {
                let (_, _, bg, fg, border) = pal();
                fill(draw.dc, draw.rect, bg);
                frame(draw.dc, draw.rect, border);
                let headers: &[&str] = if hdr.hwnd == main_header {
                    headings()
                } else {
                    &["N.", ui_text("Baixado"), ui_text("Informações")]
                };
                if let Some(s) = headers.get(draw.item) {
                    let mut r = draw.rect;
                    r.left += 6;
                    let label = if hdr.hwnd == main_header {
                        main_header_sort_glyph(
                            draw.item as i32,
                            (*APP).header_sort,
                            (*APP).header_sort_descending,
                        )
                        .map(|glyph| format!("{s} {glyph}"))
                        .unwrap_or_else(|| (*s).to_string())
                    } else {
                        (*s).to_string()
                    };
                    draw_text(
                        draw.dc,
                        if hdr.hwnd == main_header {
                            (*APP).main
                        } else {
                            (*APP).progress
                        },
                        &label,
                        r,
                        fg,
                        4 | 0x20 | 0x8000,
                    );
                }
                return 4;
            }
        }
    }
    if hdr.hwnd == (*APP).list {
        if hdr.code == (-3i32) as u32 {
            if let Some(download) = selected() {
                if (*APP).double_click_open && completed_local_file(&download).is_some() {
                    selected_file_action(140, (*APP).main);
                } else if (*APP).double_click_open
                    && matches!(download.status, Status::Running | Status::Stopping)
                {
                    open_progress();
                } else {
                    open_download_properties(download);
                }
            }
        }
        if hdr.code == (-5i32) as u32 {
            context_menu();
        }
        if hdr.code == (-101i32) as u32 && !(*APP).updating {
            sync_main_selection();
            update_controls();
        }
    }
    if hdr.hwnd == (*APP).help_tree && hdr.code == (-451i32) as u32 {
        if !(*APP).help_ignore_selection {
            let selection = &*(lp as *const NmTree);
            if selection.new.param >= 0 {
                help_show_topic(selection.new.param as usize, true);
            }
        }
        return 0;
    }
    if hdr.hwnd == (*APP).tree && hdr.code == (-451i32) as u32 {
        let n = &*(lp as *const NmTree);
        (*APP).category = n.new.param;
        if n.new.param == -4 {
            open_scheduler();
        } else {
            rebuild_list();
        }
    }
    0
}

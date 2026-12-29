fn can_stop_download(d: &Download) -> bool {
    d.status == Status::Running
        || (d.real && torrent_source(&d.url) && d.status == Status::Queued)
        || (d.real
            && !torrent_source(&d.url)
            && d.pause_reason == PauseReason::Quota
            && matches!(d.status, Status::Paused | Status::Queued))
}
unsafe fn update_controls() {
    let h = (*APP).main;
    let d = selected();
    let batch = selected_downloads();
    let can_resume = batch.iter().any(can_resume_download);
    let can_pause = batch.iter().any(can_stop_download);
    enable(h, 101, can_resume);
    enable(h, 102, can_pause);
    enable(h, 104, d.is_some());
    enable(h, 103, (*APP).downloads.iter().any(can_stop_download));
    if !(*APP).file_menu.is_null() {
        let selected = selected();
        let states = [
            can_pause,
            selected.is_some(),
            can_resume,
            selected
                .as_ref()
                .is_some_and(|d| d.real && !torrent_source(&d.url) && d.status == Status::Complete),
        ];
        for (position, enabled) in states.into_iter().enumerate() {
            EnableMenuItem(
                (*APP).file_menu,
                position as u32,
                0x400 | if enabled { 0 } else { 1 },
            );
        }
        DrawMenuBar(h);
    }
    if !(*APP).downloads_menu.is_null() {
        let running = (*APP)
            .downloads
            .iter()
            .any(|d| can_stop_download(d) || d.status == Status::Queued);
        let completed = (*APP)
            .downloads
            .iter()
            .any(|d| d.status == Status::Complete);
        EnableMenuItem((*APP).downloads_menu, 170, if running { 0 } else { 1 });
        EnableMenuItem((*APP).downloads_menu, 171, if running { 0 } else { 1 });
        EnableMenuItem((*APP).downloads_menu, 105, if completed { 0 } else { 1 });
    }
    if !(*APP).sort_menu.is_null() {
        CheckMenuRadioItem(
            (*APP).sort_menu,
            650,
            659,
            (650 + (*APP).sort_mode) as u32,
            0,
        );
    }
    if !(*APP).view_menu.is_null() {
        CheckMenuItem(
            (*APP).view_menu,
            661,
            0x400 | if (*APP).categories_visible { 0 } else { 0x8 },
        );
        CheckMenuItem(
            (*APP).view_menu,
            664,
            0x400 | if (*APP).dark { 0x8 } else { 0 },
        );
        let toolbar = GetSubMenu((*APP).view_menu, 2);
        if !toolbar.is_null() {
            CheckMenuRadioItem(
                toolbar,
                662,
                663,
                if (*APP).toolbar_large { 662 } else { 663 },
                0,
            );
        }
        let tray = GetSubMenu((*APP).view_menu, 3);
        if !tray.is_null() {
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
        }
        CheckMenuItem(
            (*APP).view_menu,
            668,
            0x400 | if (*APP).startup_enabled { 0x8 } else { 0 },
        );
    }
    if !(*APP).speed_menu.is_null() {
        CheckMenuRadioItem(
            (*APP).speed_menu,
            180,
            181,
            if (*APP).speed_limiter_enabled {
                180
            } else {
                181
            },
            0,
        );
    }
}
unsafe fn context_queue_eligible(id: u64) -> bool {
    !(*APP).queue_blocked
        && !torrent_busy_ids().contains(&id)
        && (*APP).downloads.iter().any(|d| {
            d.id == id && d.real && !matches!(d.status, Status::Running | Status::Stopping)
        })
}
unsafe fn context_menu() {
    let Some(d) = selected() else { return };
    let m = CreatePopupMenu();
    let batch = selected_downloads();
    let completed_path = completed_local_file(&d);
    let file_exists = completed_path.is_some();
    let open_with_enabled = completed_path
        .as_ref()
        .is_some_and(|path| supports_open_with(path));
    let groups = [
        vec![
            (ui_text("Abrir"), 140, !file_exists),
            (ui_text("Abrir com..."), 141, !open_with_enabled),
            (ui_text("Abrir pasta"), 142, !open_folder_available(&d)),
        ],
        vec![(ui_text("Mover/Renomear"), 143, true)],
        vec![(
            ui_text("Baixar novamente"),
            144,
            !(d.real && !torrent_source(&d.url) && d.status == Status::Complete),
        )],
        vec![
            (
                ui_text("Continuar download"),
                101,
                !batch.iter().any(can_resume_download),
            ),
            (
                ui_text("Parar download"),
                102,
                !batch.iter().any(can_stop_download),
            ),
        ],
        vec![(
            ui_text("Atualizar endereço de download"),
            145,
            !can_refresh_download_link(&d),
        )],
        vec![(ui_text("Remover da lista"), 104, false)],
    ];
    for group in groups {
        for (label, id, disabled) in group {
            menu_add(m, label, id, if disabled { 1 } else { 0 });
        }
        AppendMenuW(m, 0x800, 0, null());
    }
    let eligible = context_queue_eligible(d.id);
    let current = (*APP).queue_plan.queue_for(d.id);
    let queues_menu = CreatePopupMenu();
    let mut destinations = Vec::new();
    for q in &(*APP).queue_plan.queues {
        if q.id != current {
            let cmd = 19000 + destinations.len();
            menu_add(
                queues_menu,
                localized_queue_name((*APP).language, &q.name),
                cmd,
                0,
            );
            destinations.push(q.id);
        }
    }
    menu_add(
        queues_menu,
        ui_text("Criar uma nova fila"),
        19010,
        if (*APP).queue_plan.queues.len() >= 8 {
            1
        } else {
            0
        },
    );
    menu_add(
        m,
        ui_text("Mover para fila"),
        queues_menu as usize,
        0x10 | if eligible { 0 } else { 1 },
    );
    menu_add(
        m,
        ui_text("Remover da fila de downloads"),
        19011,
        if eligible && current != 0 { 0 } else { 1 },
    );
    AppendMenuW(m, 0x800, 0, null());
    let action_menu = CreatePopupMenu();
    menu_add(action_menu, ui_text("Abrir"), 19012, 0);
    menu_add(action_menu, ui_text("Propriedades"), 19013, 0);
    CheckMenuRadioItem(
        action_menu,
        19012,
        19013,
        if (*APP).double_click_open {
            19012
        } else {
            19013
        },
        0,
    );
    menu_add(
        m,
        ui_text("Ação do clique duplo"),
        action_menu as usize,
        0x10,
    );
    AppendMenuW(m, 0x800, 0, null());
    menu_add(
        m,
        ui_text(if torrent_source(&d.url) {
            "Abrir janela Torrent"
        } else {
            "Abrir janela de progresso"
        }),
        19014,
        0,
    );
    menu_add(m, ui_text("Propriedades"), 120, 0);
    let mut p = Point::default();
    GetCursorPos(&mut p);
    let cmd = TrackPopupMenu(m, 0x100 | 2, p.x, p.y, 0, (*APP).main, null());
    DestroyMenu(m);
    match cmd {
        19000..=19007 if context_queue_eligible(d.id) => {
            if let Some(&queue) = destinations.get((cmd - 19000) as usize) {
                (*APP).queue_plan.assign(d.id, queue);
                (*APP).queue_dirty = true;
                rebuild_list();
                if !(*APP).scheduler.is_null() {
                    queue_ui_list((*APP).scheduler_selected, None);
                }
            }
        }
        19010 if context_queue_eligible(d.id) && (*APP).queue_name_window.is_null() => {
            (*APP).queue_context_target = Some(d.id);
            open_queue_name_dialog();
        }
        19011 if context_queue_eligible(d.id) => {
            (*APP).queue_plan.detach(d.id);
            (*APP).queue_dirty = true;
            rebuild_list();
            if !(*APP).scheduler.is_null() {
                queue_ui_list((*APP).scheduler_selected, None);
            }
        }
        19012 | 19013 => {
            let open = cmd == 19012;
            let path = (*APP).persistence_dir.join("double-click-action.txt");
            let result = std::fs::create_dir_all(&(*APP).persistence_dir)
                .and_then(|_| std::fs::write(path, if open { "open" } else { "properties" }));
            if let Err(error) = result {
                MessageBoxW(
                    (*APP).main,
                    wide(&error.to_string()).as_ptr(),
                    wide("FlowDM").as_ptr(),
                    0x30,
                );
            } else {
                (*APP).double_click_open = open;
            }
        }
        19014 => open_progress(),
        19000..=19013 | 0 => {}
        _ => command((*APP).main, cmd, 0),
    }
}

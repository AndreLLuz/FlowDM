unsafe fn torrent_render_table(h: Hwnd) {
    let list = item(h, 721);
    let mut ids: Vec<_> = (*APP).torrent_jobs.keys().copied().collect();
    ids.sort_unstable();
    (*APP).torrent_table_updating = true;
    let rebuild = ids != (*APP).torrent_rows;
    if rebuild {
        SendMessageW(list, 0x1009, 0, 0);
        (*APP).torrent_rows = ids.clone();
    }
    for (row, id) in ids.iter().enumerate() {
        let Some(index) = torrent_index(*id) else { continue; };
        let task = &(&(*APP).downloads)[index];
        let active = task.status == Status::Running;
        // Keep the last nonzero upload rate on screen between bursts, the
        // same anti-flicker rule as the download rate (item 03).
        {
            let job = (*APP).torrent_jobs.get_mut(id).unwrap();
            if active {
                if let Some(live) = &job.live {
                    if live.upload_bps > 0 {
                        job.shown_upload_bps = live.upload_bps;
                        job.shown_upload_at = Instant::now();
                    } else if job.shown_upload_at.elapsed().as_secs_f64() >= 10.0 {
                        job.shown_upload_bps = 0;
                    }
                }
            } else {
                job.shown_upload_bps = 0;
            }
        }
        let job = &(&(*APP).torrent_jobs)[id];
        let live = job.live.as_ref().filter(|_| active);
        let values = [task.name.clone(),
            if task.total_known { size(task.total) } else { String::new() },
            if task.total_known { format!("{:.2}%", task.fraction() * 100.0) } else { String::new() },
            if (active || (task.status == Status::Queued && job.worker.is_some() && job.files.is_empty())) && !job.last_text.is_empty() {
                job.last_text.lines().next().unwrap_or_default().to_owned()
            } else { status(task) },
            live.map(|s| s.seeds.to_string()).unwrap_or_default(),
            live.map(|s| s.peers.to_string()).unwrap_or_default(),
            if active { torrent_rate(task.rate()) } else { String::new() },
            if active { torrent_rate(job.shown_upload_bps) } else { String::new() },
            task.list_remaining().map(|s| format!("{} h {:02} min {:02} s", s / 3600, s % 3600 / 60, s % 60)).unwrap_or_default()];
        for (column, value) in values.iter().enumerate() {
            cell(list, row, column, value, rebuild && column == 0);
        }
        let desired = if (*APP).torrent_focus == Some(*id) { 2 } else { 0 };
        let current = SendMessageW(list, 0x102c, row, 2) as u32;
        if current != desired {
            let mut state: LvItem = zeroed();
            state.state = desired;
            state.state_mask = 2;
            SendMessageW(list, 0x102b, row, &state as *const _ as isize);
        }
    }
    (*APP).torrent_table_updating = false;
}

unsafe fn torrent_notify(hdr: &NmHdr) -> bool {
    let h = (*APP).torrent_window;
    if hdr.hwnd == item(h, 722) && hdr.code == (-551i32) as u32 {
        torrent_render_view();
        return true;
    }
    if hdr.hwnd == item(h, 721) && hdr.code == (-101i32) as u32 {
        if !(*APP).torrent_table_updating {
            let row = SendMessageW(hdr.hwnd, 0x100c, usize::MAX, 2);
            if row >= 0 {
                if let Some(id) = (&(*APP).torrent_rows).get(row as usize).copied() {
                    if (*APP).torrent_focus != Some(id) {
                        (*APP).torrent_focus = Some(id);
                        torrent_render_view();
                    }
                }
            }
        }
        return true;
    }
    false
}

unsafe fn torrent_render_view() {
    let h = (*APP).torrent_window;
    if h.is_null() {
        return;
    }
    torrent_render_table(h);
    let tab = SendMessageW(item(h, 722), 0x130b, 0, 0);
    for (index, title) in [ui_text("Geral"), "Trackers", "Peers", ui_text("Conteúdo"), ui_text("Velocidade")].iter().enumerate() {
        set_text(item(h, 730 + index as i32), &if tab == index as isize { format!("• {title}") } else { title.to_string() });
    }
    show(h, 706, tab == 3);
    show(h, 707, tab == 3);
    for id in 735..=740 { show(h, id, tab == 3); }
    show(h, 723, tab == 0);
    show(h, 724, tab == 1);
    show(h, 725, tab == 2);
    show(h, 726, tab == 4);
    show(h, 727, tab == 4);
    let Some(id) = (*APP).torrent_focus else {
        for ctl in [701, 703, 704, 720] {
            enable(h, ctl, true)
        }
        for ctl in [713, 714, 715, 716, 707, 735, 736] {
            enable(h, ctl, false)
        }
        if SendMessageW(item(h, 707), 0x18b, 0, 0) > 0 {
            SendMessageW(item(h, 707), 0x184, 0, 0);
        }
        (*APP).torrent_displayed_id = None;
        set_text(item(h,718),ui_text("Informe a origem e clique em Ler metadados. Downloads existentes continuam em paralelo."));
        set_text(item(h, 723), "");
        for id in [724, 725, 726] { torrent_detail_rows(item(h, id), &[]); }
        (*APP).torrent_history_view = None;
        return;
    };
    let Some(job) = (*APP).torrent_jobs.get_mut(&id) else {
        (*APP).torrent_focus = None;
        return;
    };
    let Some(idx) = torrent_index(id) else { return };
    let task = &(&mut (*APP).downloads)[idx];
    let new_focus = (*APP).torrent_displayed_id != Some(id);
    if new_focus {
        set_text(item(h, 701), &job.source);
        set_text(item(h, 703), &job.destination.to_string_lossy());
        set_text(item(h, 710), &(job.down / 1024).to_string());
        set_text(item(h, 712), &(job.up / 1024).to_string());
        set_text(item(h, 729), &job.peers.to_string());
    }
    for ctl in [701, 703, 704, 720] {
        enable(h, ctl, false)
    }
    let list = item(h, 707);

    if new_focus || job.content_rows.is_empty() || SendMessageW(list, 0x18b, 0, 0) != job.content_rows.len() as isize {
        let rows = content_tree_rows(job.torrent_name.as_deref().unwrap_or(&task.name), &job.files, &job.collapsed_folders);
        let top = if new_focus { 0 } else { SendMessageW(list, 0x18e, 0, 0).max(0) };
        let selected = if new_focus { -1 } else { SendMessageW(list, 0x188, 0, 0) };
        SendMessageW(list, 0x0b, 0, 0);
        SendMessageW(list, 0x184, 0, 0);
        job.content_rows = rows;
        for row in &job.content_rows {
            SendMessageW(list, 0x180, 0, wide(&row.name).as_ptr() as isize);
        }
        SendMessageW(list, 0x186, selected as usize, 0);
        SendMessageW(list, 0x197, top as usize, 0);
        SendMessageW(list, 0x0b, 1, 0);
        (*APP).torrent_displayed_id = Some(id);
    }
    InvalidateRect(list, null(), 0);
    let prepared = !job.files.is_empty();
    let editable = prepared && !job.pending_start && !(*APP).waiting_for_slot.contains(&id) && matches!(task.status, Status::Queued | Status::Paused);
    enable(h, 735, editable);
    enable(h, 736, editable);
    if tab == 3 {
        let message = if task.status == Status::Running || job.pending_start {
            "Arquivos: clique na seta para expandir. Pause para alterar a seleção."
        } else {
            "Arquivos: clique na seta para expandir a pasta e na caixa para selecionar."
        };
        set_text(item(h, 706), message);
    }
    // Geral is filled on every render, not only while its tab is active:
    // opening the window and clicking Geral must show the details at once
    // (0.1.7 item 06).
    {
        let total = if task.total_known { size(task.total) } else { String::new() };
        let progress = if task.total_known { format!("{:.2}%", task.fraction() * 100.0) } else { String::new() };
        let details = format!("{}\r\n{}: {}\r\nInfohash: {}\r\n{}: {}\r\n{}: {} / {} ({})\r\n{}: {}\r\n{}",
            task.name, ui_text("Destino"), job.destination.display(), job.info_hash.as_deref().unwrap_or_default(),
            ui_text("Estado"), status(task), ui_text("Baixado"), size(task.downloaded()), total, progress,
            ui_text("Enviado"), job.uploaded_bytes.map(size).unwrap_or_default(), job.last_text.lines().next().unwrap_or_default());
        set_text(item(h, 723), &details);
    }
    match tab {
        1 => {
            let rows = job.trackers.iter().map(|address| vec![mask_tracker_address(address), ui_text("Indisponível").to_owned()]).collect::<Vec<_>>();
            torrent_detail_rows(item(h, 724), &rows);
        }
        2 => {
            let rows = job.live.as_ref().filter(|_| task.status == Status::Running).map(|live| live.connected_peers.iter().map(|peer| vec![
                peer.address.to_string(), peer.client.clone().unwrap_or_default(), peer.connection.clone().unwrap_or_default(), peer.state.clone(),
                size(peer.downloaded), size(peer.uploaded), peer.checked_pieces.to_string(),
            ]).collect::<Vec<_>>()).unwrap_or_default();
            torrent_detail_rows(item(h, 725), &rows);
        }
        4 => {
            torrent_render_history(h, id, &job.history);
        }
        _ => {}
    }
    enable(
        h,
        707,
        prepared,
    );
    enable(
        h,
        714,
        job.worker.is_some() && torrent_start_selection(job, task.status, (*APP).waiting_for_slot.contains(&id)).is_some(),
    );
    let limits_changed = get_text(item(h, 710)).trim().parse::<u32>().ok() != Some(job.down / 1024)
        || get_text(item(h, 712)).trim().parse::<u32>().ok() != Some(job.up / 1024)
        || get_text(item(h, 729)).trim().parse::<u32>().ok() != Some(job.peers);
    enable(h, 713, prepared && job.worker.is_some() && limits_changed);
    enable(
        h,
        715,
        matches!(task.status, Status::Running | Status::Queued),
    );
    enable(
        h,
        716,
        matches!(task.status, Status::Queued | Status::Paused | Status::Error)
            && (job.worker.is_none() || !job.selected_files.is_empty()),
    );
    set_text(
        item(h, 718),
        &ui_format("Tarefa #{id} - {}\r\n{}", &[format!("{}", id), format!("{}", status(task)), format!("{}", if job.last_text.is_empty() {
                &task.description
            } else {
                &job.last_text
            })]),
    );
}

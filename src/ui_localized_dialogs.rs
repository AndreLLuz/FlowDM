unsafe fn refresh_category_combo(owner: Hwnd, id: i32) {
    if owner.is_null() {
        return;
    }
    let combo = item(owner, id);
    let selection = SendMessageW(combo, 0x147, 0, 0);
    SendMessageW(combo, 0x14b, 0, 0);
    for i in 0..CATS.len() {
        SendMessageW(combo, 0x143, 0, wide(category_text(i)).as_ptr() as isize);
    }
    if selection >= 0 {
        SendMessageW(combo, 0x14e, selection as usize, 0);
    }
}
fn localized_queue_name(language: u8, name: &str) -> &str {
    match name {
        "Principal" => tr(language, "main_queue_name"),
        "Sincronização" => tr(language, "sync_queue_name"),
        other => other,
    }
}
unsafe fn refresh_queue_combo(owner: Hwnd, id: i32) {
    if owner.is_null() {
        return;
    }
    let combo = item(owner, id);
    let selected = SendMessageW(combo, 0x147, 0, 0);
    SendMessageW(combo, 0x14b, 0, 0);
    for queue in &(*APP).queue_plan.queues {
        SendMessageW(
            combo,
            0x143,
            0,
            wide(localized_queue_name(active_language(), &queue.name)).as_ptr() as isize,
        );
    }
    if selected >= 0 {
        SendMessageW(combo, 0x14e, selected as usize, 0);
    }
}
unsafe fn refresh_localized_dialogs() {
    for &confirm in &(*APP).confirm_windows {
        refresh_queue_combo(confirm, 315);
    }
    refresh_queue_combo((*APP).scheduler, 632);
    for &confirm in &(*APP).confirm_windows {
        refresh_category_combo(confirm, 303);
    }
    refresh_category_combo((*APP).scheduler, 623);
    if !(*APP).options.is_null() {
        let combo = item((*APP).options, 531);
        let selection = SendMessageW(combo, 0x147, 0, 0);
        SendMessageW(combo, 0x14b, 0, 0);
        for count in crate::transport::HTTP_CONNECTION_CHOICES {
            let text = if count == 1 {
                ui_text("1 conexão").to_owned()
            } else {
                ui_format("{count} conexões", &[count.to_string()])
            };
            SendMessageW(combo, 0x143, 0, wide(&text).as_ptr() as isize);
        }
        if selection >= 0 {
            SendMessageW(combo, 0x14e, selection as usize, 0);
        }
    }
    if !(*APP).columns_window.is_null() {
        columns_dialog_refresh((*APP).columns_window);
    }
    if !(*APP).scheduler.is_null() {
        let selected = (*APP).scheduler_selected;
        let task_index = SendMessageW(item((*APP).scheduler, 626), 0x100c, usize::MAX, 2);
        let task = (*APP)
            .queue_plan
            .get(selected)
            .and_then(|q| q.order.get(task_index as usize))
            .copied();
        queue_ui_list(selected, task);
    }
    if !(*APP).torrent_window.is_null() {
        torrent_render_view();
    }
    if !(*APP).progress.is_null() {
        update_progress();
    }
    if !(*APP).complete.is_null() {
        if let Some(id) = (*APP).complete_download_id {
            if let Some(d) = (*APP).downloads.iter().find(|d| d.id == id) {
                set_text(
                    item((*APP).complete, 400),
                    &ui_format(
                        "Download completo\r\nBaixado {} ({} Bytes)",
                        &[size(d.total), d.total.to_string()],
                    ),
                );
            }
        }
    }
}

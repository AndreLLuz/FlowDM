// The skip preference only applies to list-only removal, never disk deletion.
unsafe fn open_delete_confirmation() {
    let targets: Vec<u64> = selected_downloads().iter().map(|d| d.id).collect();
    if targets.is_empty() { return; }
    if !(*APP).delete_window.is_null() { present_window((*APP).delete_window); return; }
    if !(*APP).pending_delete.is_empty() { return; }
    let skip = std::fs::read_to_string((*APP).persistence_dir.join("delete-list-confirmation.json"))
        .ok().is_some_and(|v| v.trim() == "true");
    if skip { request_delete(targets, false); return; }
    let h = window("Confirmação", 740, 250, (*APP).main, false);
    (*APP).delete_window = h;
    let count = targets.len();
    (*APP).delete_target = targets;
    let question = if count == 1 {
        "Tem certeza de que quer excluir o download selecionado da lista de downloads?".to_string()
    } else {
        format!("{}: {}", ui_text("Remover da lista"), count)
    };
    label(h, &question, 1800, [20, 20, 690, 48]);
    checkbox(h, "Excluir o arquivo baixado do disco rígido também. Seja cuidadoso!", 1801, [20, 82, 695, 28]);
    checkbox(h, "Não mostrar esta mensagem novamente", 1802, [20, 126, 695, 28]);
    // Torrent: the checkbox deletes only the files the torrent lists,
    // never the folder recursively (0.1.7 item 04).
    button(h, ui_text("Sim"), 1803, [365, 186, 150, 34]);
    button(h, ui_text("Não"), 1804, [535, 186, 150, 34]);
    EnableWindow((*APP).main, 0);
    theme(); ShowWindow(h, 5); SetFocus(item(h, 1804));
}
unsafe fn request_delete(ids: Vec<u64>, disk: bool) {
    for id in ids {
        if let Some(idx) = (*APP).downloads.iter().position(|d| d.id == id) {
            if torrent_source(&(&(*APP).downloads)[idx].url) {
                torrent_remove_id_with_files(id, disk);
            } else {
                (*APP).pending_delete.push_back((id, disk));
                if (*APP).jobs.get(&id).is_some_and(|j| j.worker.is_some()) {
                    stop_real(idx, false);
                }
            }
        }
    }
    finish_pending_delete();
}
unsafe fn finish_pending_delete() {
    while let Some((id, disk)) = (*APP).pending_delete.front().copied() {
        if (*APP).jobs.get(&id).is_some_and(|j| j.worker.is_some()) { return; }
        (*APP).pending_delete.pop_front();
        finish_delete_one(id, disk);
    }
}
unsafe fn finish_delete_one(id: u64, disk: bool) {
    let Some(idx) = (*APP).downloads.iter().position(|d| d.id == id) else { return; };
    let d = (&(*APP).downloads)[idx].clone();
    if disk && d.real {
        let result = if d.status == Status::Complete {
            // Exact known file only: never recurse or delete a directory.
            let path = PathBuf::from(&d.destination);
            if path.is_absolute() && path.is_file() { std::fs::remove_file(path) }
            else if !path.exists() { Ok(()) }
            else { Err(std::io::Error::other("O destino não é um arquivo válido.")) }
        } else if let Some(state) = (*APP).jobs.get_mut(&id).and_then(|j| j.state.as_mut()) {
            state.discard_partial()
        } else { Ok(()) };
        if let Err(e) = result {
            MessageBoxW((*APP).main, wide(&format!("Não foi possível excluir o arquivo: {e}\nO download foi mantido na lista.")).as_ptr(), wide("FlowDM").as_ptr(), 0x30);
            return;
        }
    }
    close_window((*APP).progress);
    close_window((*APP).complete);
    (*APP).jobs.remove(&id);
    (*APP).waiting_for_slot.remove(&id);
    (*APP).queue_plan.remove(id);
    (*APP).queue_dirty = true;
    (*APP).downloads.remove(idx);
    (*APP).selection = usize::MAX;
    (*APP).persistence_dirty = true;
    rebuild_list();
    update_controls();
}

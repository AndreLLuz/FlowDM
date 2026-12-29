unsafe fn torrent_pause_id(id: u64) {
    torrent_pause_id_with_reason(id, PauseReason::Manual);
}
unsafe fn torrent_pause_id_with_reason(id: u64, reason: PauseReason) {
    let Some(idx) = torrent_index(id) else { return };
    let status = (&(*APP).downloads)[idx].status;
    if reason == PauseReason::Manual {
        (*APP).requeue_after_stop.remove(&id);
        (*APP).waiting_for_slot.remove(&id);
    }
    match status {
        Status::Running => {
            (&mut (*APP).downloads)[idx].pause_reason = reason;
            if let Some(job) = (*APP).torrent_jobs.get_mut(&id) {
                if let Some(w) = &job.worker {
                    w.send(crate::torrent::Command::Pause);
                }
            }
            (*APP).torrent_dirty = true;
        }
        Status::Queued => {
            // Waiting for a slot or preparing metadata: revoke any
            // committed start. Queue stop keeps it queued for the next
            // queue start; manual pause parks it until resumed.
            if let Some(job) = (*APP).torrent_jobs.get_mut(&id) {
                job.pending_start = false;
            }
            let d = &mut (&mut (*APP).downloads)[idx];
            d.pause_reason = reason;
            d.status = if reason == PauseReason::Shutdown {
                Status::Queued
            } else {
                Status::Paused
            };
            d.actual_rate = 0;
            (*APP).torrent_dirty = true;
        }
        _ => {}
    }
    torrent_render_view();
}
unsafe fn torrent_resume_id(id: u64) {
    if (*APP).closing {
        return;
    }
    let Some(idx) = torrent_index(id) else { return };
    if matches!(
        (&(*APP).downloads)[idx].status,
        Status::Complete | Status::Stopping | Status::Running
    ) {
        return;
    }
    let Some(job) = (*APP).torrent_jobs.get_mut(&id) else {
        return;
    };
    if job.pending_start {
        return;
    }
    // A draft selection for a new torrent is only committed by Iniciar selecionados.
    // Resume and queue actions cannot start it implicitly.
    if !job.selected_files.is_empty() {
        if let Some(draft) = job.draft_files.take() {
            if draft.is_empty() {
                job.draft_files = Some(draft);
                torrent_show_entry(id);
                return;
            }
            job.selected_files = draft;
            (*APP).torrent_dirty = true;
        }
    }
    if job.selected_files.is_empty() {
        if job.worker.is_some() {
            // A newly prepared torrent must be started by selecting files in its detail window.
            torrent_show_entry(id);
            return;
        }
        // No worker and no selection yet: prepare metadata for selection.
        // It stays queued but can_dispatch keeps it out of auto-start.
        let source = job.source.clone();
        let dest = job.destination.clone();
        let peers = job.peers;
        let result = if dest.exists() {
            crate::torrent::Worker::resume_saved(source, dest, peers)
        } else {
            crate::torrent::Worker::prepare(source, dest, peers)
        };
        match result {
            Ok(worker) => {
                let job = (*APP).torrent_jobs.get_mut(&id).unwrap();
                job.worker = Some(worker);
                job.started = false;
                job.last_time = Instant::now();
                job.last_bytes = 0;
                let d = &mut (&mut (*APP).downloads)[idx];
                d.status = Status::Queued;
                d.error.clear();
                torrent_show_entry(id);
            }
            Err(e) => {
                let d = &mut (&mut (*APP).downloads)[idx];
                d.status = Status::Error;
                d.pause_reason = PauseReason::Manual;
                d.error = e.to_string();
                if let Some(job) = (*APP).torrent_jobs.get_mut(&id) {
                    job.last_text =
                        ui_format("Retomada segura indisponivel: {e:#}", &[format!("{:#}", e)]);
                }
            }
        }
        (*APP).torrent_dirty = true;
        torrent_render_view();
        return;
    }
    (*APP).requeue_after_stop.remove(&id);
    if torrent_slot_available(id) {
        torrent_begin_transfer(id);
    } else {
        (*APP).waiting_for_slot.insert(id);
        let d = &mut (&mut (*APP).downloads)[idx];
        d.status = Status::Queued;
        d.pause_reason = PauseReason::Shutdown;
        d.error.clear();
        set_text(
            item((*APP).main, 13),
            ui_text("Limite de downloads simultâneos atingido. A tarefa aguarda uma vaga na fila."),
        );
        (*APP).torrent_dirty = true;
    }
    torrent_render_view();
}

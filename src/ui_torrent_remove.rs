/// Deletes only the files the torrent itself lists, inside its own
/// destination folder. Never recurses into other content: a listed path
/// escaping the destination (.., absolute, drive) is refused, and only
/// directories left empty by these deletions are pruned, up to but not
/// including the destination folder itself.
fn delete_torrent_files(destination: &std::path::Path, source: &str, files: &[crate::torrent::FileEntry]) -> std::io::Result<()> {
    if crate::torrent::validate_resume_destination(destination, source).is_err() {
        return Err(std::io::Error::other(
            "pasta de destino não pertence a esta tarefa; arquivos mantidos",
        ));
    }
    let marker = destination.join(".fluxodm-torrent-v009");
    if files.is_empty() {
        // Without the metainfo file list, preserve every unknown user file.
        let entries = std::fs::read_dir(destination)?
            .collect::<std::io::Result<Vec<_>>>()?;
        if entries.iter().all(|entry| entry.path() == marker) {
            std::fs::remove_file(&marker)?;
            match std::fs::remove_dir(destination) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::DirectoryNotEmpty => {}
                Err(error) => return Err(error),
            }
        }
        return Ok(());
    }
    let mut first_error: Option<std::io::Error> = None;
    for entry in files {
        let rel = std::path::Path::new(&entry.name);
        let safe = !entry.name.is_empty()
            && rel.components().all(|c| matches!(c, std::path::Component::Normal(_)));
        if !safe {
            if first_error.is_none() {
                first_error = Some(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    format!("caminho do torrent recusado: {}", entry.name),
                ));
            }
            continue;
        }
        let path = destination.join(rel);
        match std::fs::remove_file(&path) {
            Ok(()) => {
                // Prune directories this deletion emptied, stopping at
                // the destination folder (kept even when empty).
                let mut dir = path.parent().map(|p| p.to_path_buf());
                while let Some(d) = dir {
                    if d == destination || std::fs::remove_dir(&d).is_err() {
                        break;
                    }
                    dir = d.parent().map(|p| p.to_path_buf());
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => {
                if first_error.is_none() {
                    first_error = Some(e);
                }
            }
        }
    }
    if first_error.is_none() {
        let entries = std::fs::read_dir(destination)?
            .collect::<std::io::Result<Vec<_>>>()?;
        if entries.iter().all(|entry| entry.path() == marker) {
            std::fs::remove_file(&marker)?;
            match std::fs::remove_dir(destination) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::DirectoryNotEmpty => {}
                Err(error) => return Err(error),
            }
        } else {
            // Remove our marker when unrelated user data keeps the folder alive.
            let _ = std::fs::remove_file(&marker);
        }
    }
    match first_error {
        Some(e) => Err(e),
        None => Ok(()),
    }
}
unsafe fn torrent_remove_id_with_files(id: u64, delete_files: bool) {
    if delete_files {
        if let Some(job) = (*APP).torrent_jobs.get_mut(&id) {
            job.delete_files_on_remove = true;
        }
    }
    torrent_remove_id(id);
}
unsafe fn torrent_remove_id(id: u64) {
    (*APP).waiting_for_slot.remove(&id);
    (*APP).queue_plan.remove(id);
    (*APP).queue_dirty = true;
    (*APP).requeue_after_stop.remove(&id);
    if let Some(job) = (*APP).torrent_jobs.get_mut(&id) {
        job.remove_on_stopped = true;
        if let Some(w) = &job.worker {
            w.stop();
            if let Some(i) = torrent_index(id) {
                (&mut (*APP).downloads)[i].status = Status::Stopping;
            }
            return;
        }
    }
    if let Some(job) = (*APP).torrent_jobs.remove(&id) {
        if job.delete_files_on_remove {
            if let Err(e) = delete_torrent_files(&job.destination, &job.source, &job.files) {
                MessageBoxW(
                    (*APP).main,
                    wide(&format!("A tarefa foi excluída, mas nem todos os arquivos do torrent puderam ser apagados: {e}"))
                        .as_ptr(),
                    wide("FlowDM").as_ptr(),
                    0x30,
                );
            }
        }
    }
    if let Some(i) = torrent_index(id) {
        (*APP).downloads.remove(i);
    }
    if (*APP).torrent_focus == Some(id) {
        (*APP).torrent_focus = None
    }
    (*APP).selection = usize::MAX;
    (*APP).torrent_dirty = true;
    rebuild_list();
    update_controls();
    torrent_render_view();
}
unsafe fn torrent_remove_completed() {
    let ids = (*APP).torrent_jobs.keys().copied().collect::<Vec<_>>();
    for id in ids {
        if torrent_index(id).is_some_and(|i| (&mut (*APP).downloads)[i].status == Status::Complete)
        {
            torrent_remove_id(id)
        }
    }
}

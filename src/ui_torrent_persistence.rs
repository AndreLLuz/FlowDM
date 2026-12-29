unsafe fn torrent_save() -> std::io::Result<()> {
    if (*APP).torrent_blocked {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "Historico torrent danificado: gravacao bloqueada",
        ));
    }
    let mut records = Vec::new();
    for (id, job) in &(*APP).torrent_jobs {
        if job.remove_on_stopped {
            continue;
        }
        let Some(idx) = torrent_index(*id) else {
            continue;
        };
        let d = &(&mut (*APP).downloads)[idx];
        let info_hash = crate::torrent::resolve_info_hash(&job.source, job.info_hash.as_deref())
            .unwrap_or_default();
        records.push(crate::torrent_registry::Entry {
            id: *id,
            source: job.source.clone(),
            destination: job.destination.clone(),
            files: job.selected_files.clone(),
            down: job.down,
            up: job.up,
            peers: job.peers,
            status: match d.status {
                Status::Complete => "complete",
                Status::Error => "error",
                Status::Queued => "pending",
                Status::Running | Status::Stopping => "running",
                _ => "paused",
            }
            .into(),
            progress: d.downloaded(),
            total: d.total,
            started_at: d.started_at.clone(),
            last_attempt_at: d.last_attempt_at.clone(),
            last_rate: d.last_rate,
            last_remaining: d.last_remaining,
            info_hash,
            pause_reason: d.pause_reason,
        });
    }
    records.sort_by_key(|r| r.id);
    crate::torrent_registry::save(&(*APP).persistence_dir, &records)?;
    (*APP).torrent_dirty = false;
    Ok(())
}
unsafe fn torrent_load() {
    let entries = match crate::torrent_registry::read(&(*APP).persistence_dir) {
        Ok(v) => v,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return,
        Err(e) => {
            (*APP).torrent_blocked = true;
            (*APP).torrent_error = Some(e.to_string());
            return;
        }
    };
    for entry in entries {
        if (*APP).downloads.iter().any(|d| d.id == entry.id) {
            (*APP).torrent_blocked = true;
            (*APP).torrent_error = Some("ID do torrent conflita com o catalogo HTTP".into());
            return;
        }
        let mut d = Download::demo();
        d.id = entry.id;
        d.real = true;
        d.category = 6;
        d.name = torrent_entry_name(&entry.source, entry.id);
        d.url = entry.source.clone();
        d.destination = entry.destination.to_string_lossy().into_owned();
        d.total = entry.total;
        d.parts = [0; 32];
        d.parts[0] = entry.progress;
        d.total_known = entry.total > 0;
        d.segment_lengths = [0; 32];
        d.segment_lengths[0] = entry.total;
        d.set_resume_capability(Some(true));
        d.actual_rate = 0;
        d.started_at = entry.started_at;
        d.last_attempt_at = entry.last_attempt_at;
        d.last_rate = entry.last_rate;
        d.last_remaining = entry.last_remaining;
        d.pause_reason = entry.pause_reason;
        d.status = if entry.status == "complete" {
            Status::Complete
        } else if entry.status == "error" {
            Status::Error
        } else {
            Status::Paused
        };
        d.description = ui_text("Torrent restaurado - iniciar manualmente para verificar pecas").into();
        if entry.status == "pending" {
            d.status = Status::Queued;
        }
        let info_hash = crate::torrent::resolve_info_hash(
            &entry.source,
            (!entry.info_hash.is_empty()).then_some(entry.info_hash.as_str()),
        );
        let mut job = TorrentJob::new(entry.source, info_hash, entry.destination, None);
        job.selected_files = entry.files;
        job.selected_files.sort_unstable();
        job.down = entry.down;
        job.up = entry.up;
        job.peers = entry.peers;
        (*APP).next_id = (*APP).next_id.max(entry.id.saturating_add(1));
        (*APP).downloads.push(d);
        (*APP).torrent_jobs.insert(entry.id, job);
    }
}

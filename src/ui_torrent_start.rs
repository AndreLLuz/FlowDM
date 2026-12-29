/// Starts/resumes a torrent whose slot was already reserved by dispatch
/// or checked by a manual start. Selection must be non-empty.
unsafe fn torrent_begin_transfer(id: u64) {
    (*APP).waiting_for_slot.remove(&id);
    let Some(idx) = torrent_index(id) else { return };
    let Some(job) = (*APP).torrent_jobs.get(&id) else { return };
    if job.selected_files.is_empty() || job.pending_start {
        return;
    }
    let ready = job.worker.is_some() && !job.files.is_empty();
    if ready {
        let already_running = (&(*APP).downloads)[idx].status == Status::Running;
        let count = active_transfer_count() + u64::from(!already_running);
        sync_all_real_limits_for_count(count);
    }
    let job = (*APP).torrent_jobs.get_mut(&id).unwrap();
    if let Some(worker) = &job.worker {
        if job.files.is_empty() {
            // Metadata still preparing; Prepared will send Start.
            job.pending_start = true;
            let d = &mut (&mut (*APP).downloads)[idx];
            d.status = Status::Queued;
            d.pause_reason = PauseReason::Shutdown;
            d.error.clear();
        } else if job.started {
            job.live = None;
            let count = active_transfer_count() + u64::from((&(*APP).downloads)[idx].status != Status::Running);
            let down = crate::torrent::effective_down_bps(job.down, global_rate(), count);
            worker.send(crate::torrent::Command::Limits { down, up: job.up });
            worker.send(crate::torrent::Command::ResumeSelected(job.selected_files.clone()));
            let d = &mut (&mut (*APP).downloads)[idx];
            d.status = Status::Running;
            d.pause_reason = PauseReason::Shutdown;
            d.error.clear();
            record_transfer_start(d);
        } else {
            let count = active_transfer_count() + u64::from((&(*APP).downloads)[idx].status != Status::Running);
            let down = crate::torrent::effective_down_bps(job.down, global_rate(), count);
            worker.send(crate::torrent::Command::Start {
                files: job.selected_files.clone(),
                down,
                up: job.up,
                concurrency: (*APP).queue_plan.global_concurrency,
            });
            job.started = true;
            let d = &mut (&mut (*APP).downloads)[idx];
            d.status = Status::Running;
            d.pause_reason = PauseReason::Shutdown;
            d.error.clear();
            record_transfer_start(d);
        }
    } else {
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
                job.worker = Some(worker);
                job.pending_start = true;
                job.started = false;
                job.last_time = Instant::now();
                job.last_bytes = 0;
                let d = &mut (&mut (*APP).downloads)[idx];
                d.status = Status::Queued;
                d.pause_reason = PauseReason::Shutdown;
                d.error.clear();
            }
            Err(e) => {
                let d = &mut (&mut (*APP).downloads)[idx];
                d.status = Status::Error;
                d.pause_reason = PauseReason::Manual;
                d.error = e.to_string();
                job.last_text =
                    ui_format("Retomada segura indisponivel: {e:#}", &[format!("{:#}", e)]);
            }
        }
    }
    (*APP).torrent_dirty = true;
}

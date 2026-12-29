unsafe fn poll_real() {
    let ids: Vec<u64> = (*APP).jobs.keys().copied().collect();
    let mut errors = Vec::new();
    for id in ids {
        let Some(idx) = (*APP).downloads.iter().position(|d| d.id == id) else {
            continue;
        };
        let job = (*APP).jobs.get_mut(&id).unwrap();
        let mut finished = false;
        if let Some(worker) = job.worker.as_mut() {
            let mut disconnected = false;
            loop {
                let event = match worker.events.try_recv() {
                    Ok(event) => event,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                    Err(_) => break,
                };
                let d = &mut (&mut (*APP).downloads)[idx];
                match event {
                    Event::RateWindowReset => {
                        job.rate_window.reset();
                        job.rate_epoch = Instant::now();
                        d.actual_rate = 0;
                        d.last_rate = 0;
                        d.last_remaining = 0;
                    }
                    Event::Snapshot {
                        total,
                        segments,
                        segment_lengths,
                        ..
                    } => {
                        d.set_resume_capability(worker.control.resume_capability());
                        d.parts = segments;
                        d.segment_lengths = segment_lengths;
                        d.total = total.unwrap_or(0);
                        d.total_known = total.is_some();
                    }
                    Event::Finished { result, state } => {
                        finished = true;
                        if d.status == Status::Running {
                            d.last_attempt_at = transfer_local_timestamp();
                        }
                        d.actual_rate = 0;
                        d.last_rate = 0;
                        d.last_remaining = 0;
                        match result {
                            Ok(outcome) => {
                                if outcome == TransferOutcome::Cancelled {
                                    d.cancelled_bytes = d.downloaded();
                                    d.parts = [0; 32];
                                    d.segment_lengths = [0; 32];
                                } else {
                                    (d.parts, d.segment_lengths) = state.segment_snapshot();
                                    d.total = state.total.unwrap_or(state.bytes);
                                    d.total_known = state.total.is_some()
                                        || outcome == TransferOutcome::Completed;
                                }
                                d.set_resume_capability(if outcome == TransferOutcome::Cancelled {
                                    None
                                } else {
                                    worker.control.resume_capability()
                                });
                                let manual_stop = d.status == Status::Stopping
                                    && d.pause_reason == PauseReason::Manual;
                                d.status = match outcome {
                                    TransferOutcome::Completed => {
                                        play_sound_event(0);
                                        Status::Complete
                                    }
                                    TransferOutcome::Paused => Status::Paused,
                                    TransferOutcome::QuotaPaused => Status::Paused,
                                    TransferOutcome::Cancelled => Status::Cancelled,
                                };
                                if outcome == TransferOutcome::QuotaPaused && !manual_stop {
                                    d.pause_reason = PauseReason::Quota;
                                    (*APP).quota_paused.insert(id);
                                } else {
                                    if outcome != TransferOutcome::Paused {
                                        d.pause_reason = PauseReason::Manual;
                                    }
                                    (*APP).quota_paused.remove(&id);
                                    let _ = (*APP).volume_quota.clear_paused(id);
                                }
                                if outcome == TransferOutcome::Cancelled {
                                    d.last_rate = 0;
                                }
                                job.state = if outcome == TransferOutcome::Cancelled {
                                    None
                                } else {
                                    Some(state)
                                };
                                (*APP).persistence_dirty = true;
                            }
                            Err(e) => {
                                play_sound_event(1);
                                (d.parts, d.segment_lengths) = state.segment_snapshot();
                                d.total = state.total.unwrap_or(0);
                                d.total_known = state.total.is_some();
                                d.set_resume_capability(worker.control.resume_capability());
                                job.state = Some(state);
                                d.status = Status::Error;
                                d.pause_reason = PauseReason::Manual;
                                d.error = ui_format(
                                    "{e} O parcial foi preservado, se criado.",
                                    &[format!("{}", e)],
                                );
                                errors.push(d.error.clone());
                                (*APP).persistence_dirty = true;
                            }
                        }
                    }
                }
            }
            if !finished && (&(*APP).downloads)[idx].status == Status::Running {
                let d = &mut (&mut (*APP).downloads)[idx];
                d.actual_rate = job
                    .rate_window
                    .sample(job.rate_epoch.elapsed(), d.downloaded());
            }
            if finished {
                if (*APP).requeue_after_stop.remove(&id)
                    && (&(*APP).downloads)[idx].status == Status::Paused
                {
                    (&mut (*APP).downloads)[idx].status = Status::Queued;
                    (*APP).persistence_dirty = true;
                }
            }
            if worker.is_finished() && (finished || disconnected) {
                let join = worker.join();
                if join.is_err()
                    || (!finished
                        && matches!(
                            (&(*APP).downloads)[idx].status,
                            Status::Running | Status::Stopping
                        ))
                {
                    let d = &mut (&mut (*APP).downloads)[idx];
                    d.status = Status::Error;
                    d.error =
                        ui_text("A tarefa foi encerrada inesperadamente; parcial preservado.")
                            .into();
                    errors.push(d.error.clone());
                }
                job.worker = None;
                (*APP).persistence_dirty = true;
            }
        }
    }
    sync_all_real_limits();
    let replacements: Vec<(u64, String, String, Status)> = (*APP)
        .replacement_targets
        .iter()
        .filter_map(|(id, target)| {
            let d = (*APP).downloads.iter().find(|d| d.id == *id)?;
            Some((*id, d.destination.clone(), target.clone(), d.status))
        })
        .collect();
    for (id, source, target, status) in replacements {
        if status == Status::Complete && !(*APP).replacement_failures.contains(&id) {
            match publish_replacement(Path::new(&source), Path::new(&target)) {
                Ok(()) => {
                    if let Some(d) = (*APP).downloads.iter_mut().find(|d| d.id == id) {
                        d.destination = target;
                    }
                    (*APP).replacement_targets.remove(&id);
                    (*APP).replacement_failures.remove(&id);
                    let _ = persist_replacement_targets();
                    (*APP).persistence_dirty = true;
                }
                Err(error) => {
                    (*APP).replacement_failures.insert(id);
                    errors.push(format!("Download finished, but safe replacement failed: {error}. The previous file remains intact; the new file is preserved at {source}."));
                }
            }
        }
    }
    finish_pending_delete();
    for error in errors {
        if !(*APP).closing {
            MessageBoxW(
                (*APP).main,
                wide(&error).as_ptr(),
                wide(ui_text("Falha no download")).as_ptr(),
                0x30,
            );
        }
    }
    match (*APP).volume_quota.claim_warning() {
        Ok(true) => notify_volume_quota(),
        Ok(false) => {}
        Err(error) => set_text(item((*APP).main, 13), &error.to_string()),
    }
}

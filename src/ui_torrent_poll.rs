unsafe fn poll_torrent() {
    use crate::torrent::Event;
    let ids: Vec<u64> = (*APP).torrent_jobs.keys().copied().collect();
    let mut remove = Vec::new();
    let mut ready_to_start = Vec::new();
    let mut refresh = false;
    let previous_count = active_transfer_count();
    for id in ids {
        let Some(idx) = torrent_index(id) else {
            continue;
        };
        let Some(job) = (*APP).torrent_jobs.get_mut(&id) else {
            continue;
        };
        let mut finished = false;
        if let Some(worker) = &job.worker {
            loop {
                let event = match worker.events.try_recv() {
                    Ok(event) => event,
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => { finished = true; break; }
                };
                match event {
                    Event::PauseBeforeStart => {
                        // The worker is still cleaning up. Do not dispatch or resume it
                        // again until its Stopped event clears this flag.
                        job.pending_start = true;
                        let d = &mut (&mut (*APP).downloads)[idx];
                        if !job.remove_on_stopped {
                            d.status = if (*APP).requeue_after_stop.remove(&id) { Status::Queued } else { Status::Paused };
                        }
                        d.actual_rate = 0;
                        job.live = None;
                        (*APP).torrent_dirty = true;
                        refresh = true;
                    }
                    Event::PauseConfirmed { progress_bytes, total_bytes, complete } => {
                        job.live = None;
                        let d = &mut (&mut (*APP).downloads)[idx];
                        d.total = total_bytes;
                        d.total_known = total_bytes > 0;
                        d.segment_lengths[0] = total_bytes;
                        d.parts[0] = progress_bytes.min(total_bytes);
                        d.actual_rate = 0;
                        d.last_attempt_at = transfer_local_timestamp();
                        if !job.remove_on_stopped && d.status != Status::Error {
                            d.status = if complete || d.status == Status::Complete {
                                d.pause_reason = PauseReason::Manual;
                                Status::Complete
                            } else if (*APP).requeue_after_stop.remove(&id) {
                                // Queue stop: wait in queue for next start.
                                Status::Queued
                            } else {
                                Status::Paused
                            };
                        }
                        (*APP).torrent_dirty = true;
                        refresh = true;
                    }
                    Event::Destination(destination) => {
                        job.destination = destination.clone();
                        (&mut (*APP).downloads)[idx].destination = destination.to_string_lossy().into_owned();
                        (*APP).torrent_dirty = true;
                        refresh = true;
                    }
                    Event::Name(name) => {
                        let name = name.chars().map(|c| if c.is_control() { ' ' } else { c }).collect::<String>();
                        job.torrent_name = Some(name.clone());
                        (&mut (*APP).downloads)[idx].name = name;
                        job.content_rows.clear();
                        refresh = true;
                    }
                    Event::Trackers(trackers) => {
                        job.trackers = trackers;
                        refresh = true;
                    }
                    Event::Prepared(files) => {
                        let total = files.iter().map(|x| x.length).sum::<u64>();
                        job.files = files;
                        if job.file_progress.is_empty() && !job.destination.exists() { job.file_progress = vec![0; job.files.len()]; }
                        job.content_rows.clear();
                        let d = &mut (&mut (*APP).downloads)[idx];
                        d.total = total;
                        d.total_known = true;
                        d.segment_lengths[0] = total;
                        d.description = ui_format("BitTorrent: {} arquivo(s)", &[format!("{}", job.files.len())]);
                        if job.pending_start && !(*APP).closing && !job.remove_on_stopped {
                            job.pending_start = false;
                            if job.selected_files.iter().all(|i| *i < job.files.len())
                                && !job.selected_files.is_empty()
                            {
                                ready_to_start.push(id);
                            } else {
                                d.status = Status::Error;
                                d.pause_reason = PauseReason::Manual;
                                d.error = ui_text("Indices de arquivo alterados; escolha novamente.").into();
                                worker.stop();
                            }
                        } else if job.selected_files.is_empty() && !job.remove_on_stopped {
                            job.last_text = format!("{} — {}", ui_text("Selecione ao menos um arquivo."), ui_text("Iniciar selecionados"));
                            if (*APP).torrent_focus == Some(id) && !(*APP).torrent_window.is_null() {
                                SendMessageW(item((*APP).torrent_window, 722), 0x130c, 3, 0);
                            }
                        }
                        (*APP).torrent_dirty = true;
                        refresh = true;
                    }
                    Event::Status(text) => {
                        job.last_text = if text == "Aguardando vaga para buscar metadados" {
                            ui_text("Aguardando vaga para buscar metadados").into()
                        } else {
                            text
                        };
                        refresh = true;
                    }
                    Event::Error(text) => {
                        play_sound_event(1);
                        job.last_text = text.clone();
                        job.pending_start = false;
                        let d = &mut (&mut (*APP).downloads)[idx];
                        d.status = Status::Error;
                        d.pause_reason = PauseReason::Manual;
                        d.error = text;
                        (*APP).torrent_dirty = true;
                        refresh = true;
                    }
                    Event::Stats {
                        text,
                        paused,
                        complete,
                        progress_bytes,
                        total_bytes,
                        uploaded_bytes,
                        file_progress,
                        live,
                    } => {
                        job.live = if paused || complete { None } else { live };
                        if let Some(live) = &job.live { job.history.record(live); }
                        job.uploaded_bytes = Some(uploaded_bytes);
                        if file_progress.len() == job.files.len() { job.file_progress = file_progress; }
                        job.last_text = text;
                        let d = &mut (&mut (*APP).downloads)[idx];
                        let newly_completed = complete && d.status != Status::Complete;
                        d.description = ui_format("BitTorrent: enviado {}", &[format!("{}", size(uploaded_bytes))]);
                        d.total = total_bytes;
                        d.total_known = total_bytes > 0;
                        d.segment_lengths[0] = total_bytes;
                        d.parts[0] = progress_bytes.min(total_bytes);
                        // Rolling 30 s average: pieces arrive in bursts at
                        // low limits, so an instant rate flickers between
                        // the burst and zero. The average stays honest.
                        job.rate_samples.push_back((Instant::now(), progress_bytes));
                        while job.rate_samples.len() > 2
                            && job.rate_samples.front().is_some_and(|(t, _)| t.elapsed().as_secs_f64() > 30.0)
                        {
                            job.rate_samples.pop_front();
                        }
                        if let (Some(&(t0, b0)), Some(&(t1, b1))) =
                            (job.rate_samples.front(), job.rate_samples.back())
                        {
                            let span = t1.duration_since(t0).as_secs_f64();
                            if span >= 3.0 {
                                d.actual_rate =
                                    (b1.saturating_sub(b0) as f64 / span) as u64;
                            }
                        }
                        job.last_bytes = progress_bytes;
                        job.last_time = Instant::now();
                        if d.status == Status::Running && !paused && !complete {
                            d.remember_transfer_sample();
                        }
                        if d.status == Status::Running && (paused || complete) {
                            d.last_attempt_at = transfer_local_timestamp();
                        }
                        if complete {
                            if newly_completed {
                                play_sound_event(0);
                            }
                            d.pause_reason = PauseReason::Manual;
                            job.pending_start = false;
                        }
                        d.status = if job.remove_on_stopped {
                            Status::Stopping
                        } else if complete {
                            Status::Complete
                        } else if paused {
                            d.status
                        } else {
                            Status::Running
                        };
                        (*APP).torrent_dirty = true;
                        refresh = true;
                    }
                    Event::Stopped => {
                        finished = true;
                    }
                }
            }
        }
        if finished {
            job.live = None;
            job.pending_start = false;
            job.started = false;
            if let Some(mut worker) = job.worker.take() {
                worker.stop();
                worker.join();
            }
            if job.remove_on_stopped {
                remove.push(id)
            } else {
                let d = &mut (&mut (*APP).downloads)[idx];
                if !(*APP).closing && matches!(d.status, Status::Running | Status::Stopping) {
                    d.status = Status::Error;
                    d.error = "Worker encerrado sem confirmação de pausa.".into();
                }
            }
            (*APP).torrent_dirty = true;
            refresh = true;
        }
    }
    for id in remove {
        torrent_remove_id(id)
    }
    if active_transfer_count() != previous_count {
        sync_all_real_limits();
    }
    for id in ready_to_start {
        if torrent_index(id).is_some_and(|i| (&(*APP).downloads)[i].status == Status::Queued) {
            torrent_begin_transfer(id);
        }
    }
    if refresh {
        update_list();
        update_controls();
        torrent_render_view();
    }
}

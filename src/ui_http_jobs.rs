unsafe fn start_real(idx: usize) {
    if (*APP).closing {
        return;
    }
    let Some(d) = (&(*APP).downloads).get(idx).cloned() else {
        return;
    };
    if !d.real
        || torrent_source(&d.url)
        || matches!(
            d.status,
            Status::Running | Status::Stopping | Status::Complete
        )
    {
        return;
    }
    match (*APP).volume_quota.status() {
        Ok(status) if status.full => {
            set_text(
                item((*APP).main, 13),
                if active_language() == 28 {
                    "Cota de volume atingida. A tarefa aguarda a renovação da janela."
                } else {
                    "Volume quota reached. The task is waiting for the window to renew."
                },
            );
            return;
        }
        Ok(_) => {}
        Err(error) => {
            set_text(item((*APP).main, 13), &error.to_string());
            return;
        }
    }
    if !queue_slot_available(d.id) {
        // Asked to start now, denied only by the limit: promote
        // automatically when a slot frees, queue started or not.
        (*APP).waiting_for_slot.insert(d.id);
        let task = &mut (&mut (*APP).downloads)[idx];
        task.status = Status::Queued;
        task.pause_reason = PauseReason::Shutdown;
        task.error.clear();
        (*APP).persistence_dirty = true;
        set_text(
            item((*APP).main, 13),
            ui_text("Limite de downloads simultâneos atingido. A tarefa aguarda uma vaga na fila."),
        );
        return;
    }
    (*APP).waiting_for_slot.remove(&d.id);
    let proxy = match read_download_proxy(&(*APP).persistence_dir) {
        Ok(proxy) => proxy,
        Err(_) => {
            MessageBoxW(
                (*APP).main,
                wide("Não foi possível ler a configuração do proxy. Download não iniciado.")
                    .as_ptr(),
                wide("FlowDM").as_ptr(),
                0x30,
            );
            return;
        }
    };
    let site_credentials = match read_site_credentials(&(*APP).persistence_dir) {
        Ok(values) => values,
        Err(_) => {
            MessageBoxW(
                (*APP).main,
                wide("Não foi possível ler as credenciais protegidas. Download não iniciado.")
                    .as_ptr(),
                wide("FlowDM").as_ptr(),
                0x30,
            );
            return;
        }
    };
    let options = crate::transport::HttpRequestOptions {
        reference: d.reference.clone(),
        username: d.http_username.clone(),
        password: d.http_password.clone(),
        browser_headers: d.browser_headers.clone(),
        proxy,
        site_credentials,
    };
    if let Err(error) = options.validate(&d.url) {
        let task = &mut (&mut (*APP).downloads)[idx];
        task.status = Status::Error;
        task.error = error.to_string();
        (*APP).persistence_dirty = true;
        MessageBoxW(
            (*APP).main,
            wide(&error.to_string()).as_ptr(),
            wide("FlowDM").as_ptr(),
            0x30,
        );
        open_download_properties((&(*APP).downloads)[idx].clone());
        return;
    }
    let timestamp = transfer_local_timestamp();
    let task = &mut (&mut (*APP).downloads)[idx];
    task.last_attempt_at = timestamp.clone();
    (*APP).persistence_dirty = true;
    if let Err(e) = prepare_download_parent(std::path::Path::new(&d.destination)) {
        let task = &mut (&mut (*APP).downloads)[idx];
        task.status = Status::Error;
        task.error = e.to_string();
        (*APP).persistence_dirty = true;
        return;
    }
    let prospective_count = active_transfer_count() + 1;
    let initial_rate = effective_rate_ratio(d.limit, global_rate(), prospective_count);
    let job = (*APP).jobs.entry(d.id).or_insert_with(|| RealJob {
        worker: None,
        state: None,
        rate_epoch: Instant::now(),
        rate_window: RateWindow::default(),
    });
    if job.worker.is_some() {
        return;
    }
    let saved_state = job.state.take();
    let destination = PathBuf::from(&d.destination);
    let temporary_directory = temporary_folder_path(&(*APP).persistence_dir);
    let temporary_partial =
        crate::transport::temporary_part_path_public(&destination, &temporary_directory);
    // Clear the previous pause before starting: a new worker may exhaust the quota immediately.
    let _ = (*APP).volume_quota.clear_paused(d.id);
    (*APP).quota_paused.remove(&d.id);
    let worker = if let Some(state) = saved_state {
        if state.bytes > 0
            && state.total != Some(state.bytes)
            && (state.validator.is_none() || state.total.is_none())
        {
            (*APP).jobs.get_mut(&d.id).unwrap().state = Some(state);
            let error=ui_text("O servidor não forneceu ETag forte e tamanho para retomada segura. Parcial preservado; crie outro download com novo destino.");
            let item = &mut (&mut (*APP).downloads)[idx];
            item.status = Status::Error;
            item.error = error.into();
            MessageBoxW(
                (*APP).main,
                wide(error).as_ptr(),
                wide(ui_text("Retomada indisponível")).as_ptr(),
                0x30,
            );
            return;
        }
        sync_all_real_limits_for_count(prospective_count);
        Ok(Worker::resume_with_quota_and_save_options(
            d.url.clone(),
            state,
            (*APP).use_server_creation_date,
            d.connections,
            options,
            initial_rate,
            (*APP).volume_quota.clone(),
            d.id,
            d.status != Status::Queued,
        ))
    } else if crate::transport::part_path_public(&destination).exists()
        || temporary_partial.exists()
    {
        Err(std::io::Error::new(
            std::io::ErrorKind::AlreadyExists,
            ui_text("Existe parcial sem metadados válidos. Escolha outro destino para não sobrescrevê-lo."),
        ))
    } else {
        sync_all_real_limits_for_count(prospective_count);
        Worker::start_with_quota_and_save_options(
            d.url.clone(),
            &destination,
            &temporary_directory,
            (*APP).use_server_creation_date,
            d.connections,
            options,
            initial_rate,
            (*APP).volume_quota.clone(),
            d.id,
            d.status != Status::Queued,
        )
    };
    match worker {
        Ok(worker) => {
            let job = (*APP).jobs.get_mut(&d.id).unwrap();
            job.rate_epoch = Instant::now();
            job.rate_window.reset();
            job.worker = Some(worker);
            let item = &mut (&mut (*APP).downloads)[idx];
            item.status = Status::Running;
            item.pause_reason = PauseReason::Shutdown;
            if d.status == Status::Cancelled {
                item.cancelled_bytes = 0;
                item.last_rate = 0;
                item.last_remaining = 0;
            }
            if item.started_at.is_empty() {
                item.started_at = timestamp;
            }
            item.set_resume_capability(None);
            item.error.clear();
            item.actual_rate = 0;
            item.last_rate = 0;
            item.last_remaining = 0;
            (*APP).persistence_dirty = true;
        }
        Err(e) => {
            let item = &mut (&mut (*APP).downloads)[idx];
            item.status = Status::Error;
            item.error = e.to_string();
            item.actual_rate = 0;
            item.last_rate = 0;
            item.last_remaining = 0;
            (*APP).persistence_dirty = true;
            MessageBoxW(
                (*APP).main,
                wide(&ui_format(
                    "Não foi possível iniciar: {e}",
                    &[format!("{}", e)],
                ))
                .as_ptr(),
                wide("FlowDM").as_ptr(),
                0x30,
            );
        }
    }
    sync_all_real_limits();
}
unsafe fn stop_real(idx: usize, cancel: bool) {
    if let Some(d) = (&(*APP).downloads).get(idx) {
        (*APP).requeue_after_stop.remove(&d.id);
        (*APP).waiting_for_slot.remove(&d.id);
    }
    stop_real_with_reason(idx, cancel, PauseReason::Manual);
}
unsafe fn stop_real_with_reason(idx: usize, cancel: bool, reason: PauseReason) {
    let Some(d) = (&mut (*APP).downloads).get_mut(idx) else {
        return;
    };
    if torrent_source(&d.url) {
        if cancel {
            torrent_remove_id(d.id);
        } else {
            torrent_pause_id_with_reason(d.id, reason);
        }
        return;
    }
    let was_quota_paused =
        d.pause_reason == PauseReason::Quota || (*APP).quota_paused.contains(&d.id);
    if !matches!(d.status, Status::Complete | Status::Cancelled) {
        d.pause_reason = reason;
    }
    if was_quota_paused {
        (*APP).quota_paused.remove(&d.id);
        let result = if reason == PauseReason::Manual {
            record_manual_pause(d, &(*APP).volume_quota)
        } else {
            (*APP).volume_quota.clear_paused(d.id)
        };
        if let Err(error) = result {
            (*APP).settings_error = Some(error.to_string());
        }
    }
    if let Some(worker) = (*APP).jobs.get(&d.id).and_then(|j| j.worker.as_ref()) {
        if d.status == Status::Running {
            d.last_attempt_at = transfer_local_timestamp();
        }
        d.actual_rate = 0;
        d.last_rate = 0;
        d.last_remaining = 0;
        if cancel {
            worker.control.cancel();
        } else {
            worker.control.pause();
        }
        d.status = Status::Stopping;
        (*APP).persistence_dirty = true;
    } else if !matches!(d.status, Status::Complete | Status::Cancelled) {
        if cancel {
            if crate::transport::part_path_public(Path::new(&d.destination)).exists()
                && !(*APP)
                    .jobs
                    .get(&d.id)
                    .is_some_and(|job| job.state.is_some())
            {
                MessageBoxW(
                    (*APP).main,
                    wide(ui_text(
                        "O arquivo parcial não pôde ser validado e foi preservado.",
                    ))
                    .as_ptr(),
                    wide("FlowDM").as_ptr(),
                    0x30,
                );
                return;
            }
            if let Some(state) = (*APP).jobs.get_mut(&d.id).and_then(|j| j.state.as_mut()) {
                if let Err(e) = state.discard_partial() {
                    d.error = e.to_string();
                    d.status = Status::Error;
                    return;
                }
            }
            if let Some(job) = (*APP).jobs.get_mut(&d.id) {
                job.state = None;
            }
            d.cancelled_bytes = d.downloaded();
            d.last_attempt_at = transfer_local_timestamp();
            d.parts = [0; 32];
            d.segment_lengths = [0; 32];
            d.last_rate = 0;
            d.last_remaining = 0;
            d.actual_rate = 0;
            d.set_resume_capability(None);
        }
        d.status = if cancel {
            Status::Cancelled
        } else {
            Status::Paused
        };
        (*APP).persistence_dirty = true;
    }
    sync_all_real_limits();
    if was_quota_paused && reason == PauseReason::Manual {
        if let Err(error) = save_persisted_downloads() {
            (*APP).settings_error = Some(error.to_string());
        }
    }
}
fn effective_rate_ratio(own: Option<u64>, global: Option<u64>, active: u64) -> (u64, u64) {
    let active = active.max(1);
    match (own.filter(|&n| n > 0), global.filter(|&n| n > 0)) {
        (Some(own), Some(global)) if u128::from(own) * u128::from(active) <= u128::from(global) => {
            (own, 1)
        }
        (_, Some(global)) => (global, active),
        (Some(own), None) => (own, 1),
        (None, None) => (0, 1),
    }
}
unsafe fn global_rate() -> Option<u64> {
    (*APP)
        .speed_limiter_enabled
        .then_some((*APP).speed_limit_kib * 1024)
}
/// Transfers sharing the global speed limiter: HTTP and torrents alike.
unsafe fn active_transfer_count() -> u64 {
    (*APP)
        .downloads
        .iter()
        .filter(|d| d.real && matches!(d.status, Status::Running | Status::Stopping))
        .count() as u64
}
unsafe fn sync_real_limit(idx: usize) {
    if let Some(d) = (&(*APP).downloads).get(idx) {
        if let Some(w) = (*APP).jobs.get(&d.id).and_then(|j| j.worker.as_ref()) {
            let (n, denominator) =
                effective_rate_ratio(d.limit, global_rate(), active_transfer_count());
            w.control.set_rate_limit_ratio(n, denominator);
        }
    }
}
unsafe fn sync_all_real_limits_for_count(count: u64) {
    for d in (*APP).downloads.iter().filter(|d| {
        d.real && !torrent_source(&d.url) && matches!(d.status, Status::Running | Status::Stopping)
    }) {
        if let Some(worker) = (*APP).jobs.get(&d.id).and_then(|job| job.worker.as_ref()) {
            let (n, denominator) = effective_rate_ratio(d.limit, global_rate(), count);
            worker.control.set_rate_limit_ratio(n, denominator);
        }
    }
    // Torrents share the same global download cap: each running torrent
    // gets the lower of its own limit and its equal share of the global
    // limiter. Upload keeps only the per-task limit.
    for d in (*APP).downloads.iter().filter(|d| {
        d.real && torrent_source(&d.url) && matches!(d.status, Status::Running | Status::Stopping)
    }) {
        if let Some(job) = (*APP).torrent_jobs.get(&d.id) {
            if let Some(worker) = &job.worker {
                let down = crate::torrent::effective_down_bps(job.down, global_rate(), count);
                worker.send(crate::torrent::Command::Limits { down, up: job.up });
            }
        }
    }
}
unsafe fn sync_all_real_limits() {
    sync_all_real_limits_for_count(active_transfer_count());
}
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
unsafe fn request_shutdown() {
    save_main_window();
    (*APP).closing = true;
    (*APP).metadata_service.shutdown();
    (*APP).metadata_pending.clear();
    for (id, job) in &(*APP).torrent_jobs {
        if let Some(worker) = &job.worker {
            worker.stop();
        }
        // Running/queued torrents resume via their queue on next launch,
        // like HTTP tasks paused by shutdown.
        if let Some(idx) = torrent_index(*id) {
            let d = &mut (&mut (*APP).downloads)[idx];
            if matches!(d.status, Status::Running | Status::Queued) && torrent_can_dispatch(d) {
                d.pause_reason = PauseReason::Shutdown;
            }
        }
    }
    (*APP).torrent_dirty = true;
    for i in 0..(*APP).downloads.len() {
        if (&(*APP).downloads)[i].status == Status::Running
            && !torrent_source(&(&(*APP).downloads)[i].url)
        {
            stop_real_with_reason(i, false, PauseReason::Shutdown);
        }
    }
    (*APP).persistence_dirty = true;
    set_text(
        (*APP).main,
        ui_text("FlowDM — encerrando transferências..."),
    );
    set_text(
        item((*APP).main, 13),
        ui_text("Aguardando operações de rede terminarem; arquivos parciais serão preservados."),
    );
    if (*APP).jobs.values().all(|j| j.worker.is_none())
        && (*APP).torrent_jobs.values().all(|j| j.worker.is_none())
    {
        finish_persisted_shutdown((*APP).main);
    }
}

fn startup_argument(name: &str) -> Option<String> {
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        if arg == name {
            return args.next().map(|s| s.to_string_lossy().into_owned());
        }
    }
    None
}

#[cfg(test)]
mod startup_tests {
    use super::*;
    use std::ffi::OsString;
    use std::path::Path;

    #[test]
    fn startup_run_command_is_quoted_and_matches_only_the_current_executable() {
        let current = Path::new(r"C:\Users\Andre LL\FlowDM\fluxodm.exe");
        let current_command = r#""C:\Users\Andre LL\FlowDM\fluxodm.exe" --tray"#;
        let stale_command = r#""C:\Old FlowDM\fluxodm.exe" --tray"#;
        assert_eq!(startup_command_for(current), current_command);
        assert!(startup_command_is_enabled(current_command, current));
        assert!(!startup_command_is_enabled(stale_command, current));
        assert!(!startup_command_is_enabled(
            r#""C:\Users\Andre LL\FlowDM\fluxodm.exe""#,
            current,
        ));
        assert!(!startup_command_targets_exe("malformed command", current));
        assert!(startup_command_is_enabled(
            r#""c:/users/andre ll/flowdm/FLUXODM.EXE" --tray"#,
            current,
        ));
    }

    #[test]
    fn startup_flag_is_standalone_and_not_consumed_as_another_argument_value() {
        let args = ["fluxodm.exe", "--tray"].map(OsString::from);
        assert!(startup_flag_present(args, "--tray"));

        let args = ["fluxodm.exe", "--url", "--tray"].map(OsString::from);
        assert!(!startup_flag_present(args, "--tray"));

        let args = ["fluxodm.exe", "--url", "https://example.test/a", "--tray"].map(OsString::from);
        assert!(startup_flag_present(args, "--tray"));
    }
}

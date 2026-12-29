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
include!("ui_transfer_limits.rs");
include!("ui_http_poll.rs");
include!("ui_shutdown_startup.rs");

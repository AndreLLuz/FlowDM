unsafe fn torrent_limits(h: Hwnd) -> Option<(u32, u32, u32)> {
    let parse = |id| -> Option<u32> {
        get_text(item(h, id))
            .trim()
            .parse::<u32>()
            .ok()?
            .checked_mul(1024)
    };
    let peers = get_text(item(h, 729))
        .trim()
        .parse::<u32>()
        .ok()
        .filter(|&peers| crate::torrent::valid_peer_limit(peers));
    let values = parse(710).zip(parse(712)).zip(peers).map(|((down, up), peers)| (down, up, peers));
    if values.is_none() {
        set_text(
            item(h, 718),
            ui_text("Limites invalidos. Velocidade de 0 a 4194303 KiB/s; peers de 1 a 500."),
        );
    }
    values
}
unsafe fn torrent_command(h: Hwnd, id: i32) {
    use crate::torrent::{Command, Worker};
    match id {
        735 | 736 => {
            if let Some(task_id) = (*APP).torrent_focus {
                if let Some(job) = (*APP).torrent_jobs.get_mut(&task_id) {
                    let editable = !job.pending_start && !(*APP).waiting_for_slot.contains(&task_id) && torrent_index(task_id).is_some_and(|i| matches!((&(*APP).downloads)[i].status, Status::Queued | Status::Paused));
                    if editable {
                        job.draft_files = Some(if id == 735 { (0..job.files.len()).collect() } else { Vec::new() });
                        torrent_render_view();
                    }
                }
            }
        }
        704 => {
            if (*APP).torrent_focus.is_some() || (*APP).torrent_jobs.len() >= 100 {
                return;
            }
            let source = crate::torrent::sanitize_magnet_source(get_text(item(h, 701)).trim());
            SendMessageW(item(h, 722), 0x130c, 3, 0);
            let dest = PathBuf::from(get_text(item(h, 703)).trim());
            let info_hash = match crate::torrent::torrent_info_hash(&source) {
                Ok(hash) => hash,
                Err(error) => {
                    set_text(item(h, 718), &format!("{error:#}"));
                    return;
                }
            };
            let mut existing_hashes = Vec::new();
            for job in (*APP).torrent_jobs.values_mut() {
                if let Some(existing) =
                    crate::torrent::resolve_info_hash(&job.source, job.info_hash.as_deref())
                {
                    if job.info_hash.is_none() {
                        job.info_hash = Some(existing.clone());
                        (*APP).torrent_dirty = true;
                    }
                    existing_hashes.push(existing);
                }
            }
            if crate::torrent::has_duplicate_info_hash(&info_hash, existing_hashes) {
                set_text(item(h, 718), "Este torrent já está na lista (infohash duplicado).");
                return;
            }
            let id = (*APP).next_id;
            let automatic_root = PathBuf::from((*APP).remembered_paths[6].clone());
            let auto_named = dest == torrent_placeholder_destination(&automatic_root, id);
            if auto_named {
                if !automatic_root.is_absolute() || !automatic_root.is_dir() {
                    set_text(item(h, 718), "Destino inválido: a pasta base não existe.");
                    return;
                }
            } else if let Err(error) = crate::torrent::validate_destination(&dest) {
                set_text(item(h, 718), &format!("Destino: {error:#}"));
                return;
            }
            if (*APP).torrent_jobs.values().any(|j| {
                j.destination
                    .to_string_lossy()
                    .eq_ignore_ascii_case(&dest.to_string_lossy())
            }) {
                set_text(item(h, 718), ui_text("Pasta ja usada por outro torrent."));
                return;
            }
            let Some((down, up, peers)) = torrent_limits(h) else {
                return;
            };
            let prepared = if auto_named {
                Worker::prepare_auto_named(source.clone(), automatic_root, peers)
            } else {
                Worker::prepare(source.clone(), dest.clone(), peers)
            };
            match prepared {
                Ok(worker) => {
                    (*APP).next_id = (*APP).next_id.saturating_add(1);
                    let mut task = Download::demo();
                    task.id = id;
                    task.real = true;
                    task.name = torrent_entry_name(&source, id);
                    task.url = source.clone();
                    task.destination = dest.to_string_lossy().into_owned();
                    task.category = 6;
                    task.description = ui_text("Torrent: preparando metadados").into();
                    task.status = Status::Queued;
                    task.total = 0;
                    task.total_known = false;
                    task.set_resume_capability(Some(true));
                    task.parts = [0; 32];
                    task.segment_lengths = [0; 32];
                    task.limit = None;
                    (*APP).downloads.push(task);
                    let mut job = TorrentJob::new(source, Some(info_hash), dest, Some(worker));
                    job.down = down;
                    job.up = up;
                    job.peers = peers;
                    (*APP).torrent_jobs.insert(id, job);
                    let default_queue = (*APP).queue_plan.default_queue;
                    (*APP).queue_plan.assign(id, default_queue);
                    (*APP).queue_dirty = true;
                    (*APP).torrent_focus = Some(id);
                    (*APP).selection = (*APP).downloads.len() - 1;
                    (*APP).category = -1;
                    (*APP).torrent_dirty = true;
                    rebuild_list();
                    torrent_render_view();
                }
                Err(e) => set_text(
                    item(h, 718),
                    &ui_format("Nao foi possivel preparar torrent: {e:#}", &[format!("{:#}", e)]),
                ),
            }
        }
        705 => torrent_new_view(),
        720 => {
            let filter = wide("Arquivos .torrent (*.torrent)\0*.torrent\0Todos os arquivos (*.*)\0*.*\0");
            let title = wide("Selecionar arquivo .torrent");
            let mut file = vec![0u16; 32768];
            let initial = wide("");
            let mut dialog = OpenFileNameW {
                size: size_of::<OpenFileNameW>() as u32,
                owner: h,
                instance: null_mut(),
                filter: filter.as_ptr(),
                custom_filter: null_mut(),
                max_custom_filter: 0,
                filter_index: 1,
                file: file.as_mut_ptr(),
                max_file: file.len() as u32,
                file_title: null_mut(),
                max_file_title: 0,
                initial_dir: initial.as_ptr(),
                title: title.as_ptr(),
                flags: 0x1000 | 0x800 | 0x80000,
                file_offset: 0,
                file_extension: 0,
                default_extension: null(),
                custom_data: 0,
                hook: null_mut(),
                template_name: null(),
                reserved: null_mut(),
                reserved_dword: 0,
                flags_ex: 0,
            };
            if get_open_file_name_native(&mut dialog) != 0 {
                let end = file.iter().position(|unit| *unit == 0).unwrap_or(file.len());
                set_text(item(h, 701), &String::from_utf16_lossy(&file[..end]));
            }
        },
        713 | 714 => {
            let Some(id_task) = (*APP).torrent_focus else {
                return;
            };
            let Some((down, up, peers)) = torrent_limits(h) else {
                return;
            };
            let Some(job) = (*APP).torrent_jobs.get_mut(&id_task) else {
                return;
            };
            job.down = down;
            job.up = up;
            job.peers = peers;
            (*APP).torrent_dirty = true;
            if id == 714 {
                let Some(status) = torrent_index(id_task).map(|i| (&(*APP).downloads)[i].status) else { return };
                let Some(selected) = torrent_start_selection(job, status, (*APP).waiting_for_slot.contains(&id_task)) else {
                    set_text(item(h, 718), ui_text("Selecione ao menos um arquivo."));
                    return;
                };
                if job.worker.is_none() { return; }
                job.selected_files = selected;
                job.draft_files = None;
                (*APP).requeue_after_stop.remove(&id_task);
                if torrent_slot_available(id_task) {
                    torrent_begin_transfer(id_task);
                    if let Some(job) = (*APP).torrent_jobs.get_mut(&id_task) {
                        job.last_text =
                            ui_text("Iniciando transferencia e verificando pecas...").into();
                    }
                } else {
                    // No slot: stay queued in its queue, in order, and
                    // promote automatically when a slot frees.
                    (*APP).waiting_for_slot.insert(id_task);
                    if let Some(i) = torrent_index(id_task) {
                        let d = &mut (&mut (*APP).downloads)[i];
                        d.status = Status::Queued;
                        d.pause_reason = PauseReason::Shutdown;
                    }
                    if let Some(job) = (*APP).torrent_jobs.get_mut(&id_task) {
                        job.last_text = ui_text(
                            "Limite de downloads simultâneos atingido. A tarefa aguarda uma vaga na fila.",
                        )
                        .into();
                    }
                    (*APP).torrent_dirty = true;
                }
            } else {
                // Speed limits apply immediately (global share included);
                // the peer limit takes effect at the next start, when the
                // session is recreated.
                sync_all_real_limits();
                if let Some(job) = (*APP).torrent_jobs.get(&id_task) {
                    if let Some(w) = &job.worker {
                        let running = torrent_index(id_task)
                            .is_some_and(|i| (&(*APP).downloads)[i].status == Status::Running);
                        if !running {
                            w.send(Command::Limits { down, up });
                        }
                    }
                }
            }
            torrent_render_view();
        }
        715 => {
            if let Some(id) = (*APP).torrent_focus {
                torrent_pause_id(id)
            }
        }
        716 => {
            if let Some(id) = (*APP).torrent_focus {
                torrent_resume_id(id)
            }
        }
        719 => close_window(h),
        _ => {}
    }
}

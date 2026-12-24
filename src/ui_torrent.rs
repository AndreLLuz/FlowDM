// Torrent v0.0.9: multiple isolated sessions and durable task index.
// Included from ui.rs: Win32 helpers and the HTTP catalog remain unchanged.
struct TorrentJob {
    worker: Option<crate::torrent::Worker>,
    source: String,
    info_hash: Option<String>,
    destination: PathBuf,
    files: Vec<crate::torrent::FileEntry>,
    selected_files: Vec<usize>,
    down: u32,
    up: u32,
    pending_start: bool,
    remove_on_stopped: bool,
    last_text: String,
    last_time: Instant,
    last_bytes: u64,
}
impl TorrentJob {
    fn new(source: String, info_hash: Option<String>, destination: PathBuf, worker: Option<crate::torrent::Worker>) -> Self {
        Self {
            worker,
            source,
            info_hash,
            destination,
            files: Vec::new(),
            selected_files: Vec::new(),
            down: 0,
            up: 256 * 1024,
            pending_start: false,
            remove_on_stopped: false,
            last_text: String::new(),
            last_time: Instant::now(),
            last_bytes: 0,
        }
    }
}
fn torrent_source(source: &str) -> bool {
    crate::torrent::is_torrent_source(source)
}
unsafe fn torrent_index(id: u64) -> Option<usize> {
    (*APP).downloads.iter().position(|d| d.id == id)
}
unsafe fn torrent_entry_name(source: &str, id: u64) -> String {
    if crate::torrent::is_magnet_source(source) {
        format!("Magnet #{id}")
    } else {
        std::path::Path::new(source)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| format!("Torrent #{id}"))
    }
}
unsafe fn torrent_new_view() {
    (*APP).torrent_focus = None;
    (*APP).torrent_displayed_id = None;
    if !(*APP).torrent_window.is_null() {
        let h = (*APP).torrent_window;
        set_text(item(h, 701), "");
        let folder = format!(
            "{}\\Torrents-{}-{}",
            (*APP).remembered_paths[6],
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
            (*APP).next_id
        );
        set_text(item(h, 703), &folder);
        set_text(item(h, 710), "0");
        set_text(item(h, 712), "256");
        torrent_render_view();
    }
}
unsafe fn torrent_show_entry(id: u64) {
    if !(*APP).torrent_jobs.contains_key(&id) {
        return;
    }
    (*APP).torrent_focus = Some(id);
    open_torrent();
    torrent_render_view();
}
unsafe fn open_torrent_with_source(source: &str) {
    torrent_new_view();
    open_torrent();
    if !(*APP).torrent_window.is_null() {
        set_text(item((*APP).torrent_window, 701), source.trim())
    }
}
unsafe fn open_torrent() {
    if (*APP).closing {
        return;
    }
    if !(*APP).torrent_window.is_null() {
        ShowWindow((*APP).torrent_window, 5);
        torrent_render_view();
        return;
    }
    let title = format!("FlowDM v{} - Torrent / Magnet", env!("CARGO_PKG_VERSION"));
    let h = window(
        &title,
        850,
        690,
        (*APP).main,
        false,
    );
    (*APP).torrent_window = h;
    label(
        h,
        ui_text("Link magnet ou caminho absoluto de um arquivo .torrent:"),
        700,
        [20, 15, 790, 22],
    );
    edit(
        h,
        &startup_argument("--torrent").unwrap_or_default(),
        701,
        [20, 40, 570, 28],
    );
    label(
        h,
        ui_text("Nova pasta de destino (uma por tarefa):"),
        702,
        [20, 77, 790, 22],
    );
    let folder = format!(
        "{}\\Torrents-{}-{}",
        (*APP).remembered_paths[6],
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs(),
        (*APP).next_id
    );
    edit(
        h,
        &startup_argument("--torrent-output").unwrap_or(folder),
        703,
        [20, 102, 790, 28],
    );
    button(h, ui_text("Selecionar arquivo .torrent..."), 720, [610, 40, 220, 28]);
    button(h, ui_text("Ler metadados"), 704, [20, 142, 150, 30]);
    button(h, ui_text("Nova tarefa"), 705, [190, 142, 150, 30]);
    label(
        h,
        ui_text("Arquivos: Ctrl+clique seleciona individualmente; Shift seleciona intervalo."),
        706,
        [20, 182, 790, 22],
    );
    ctrl(
        h,
        "LISTBOX",
        "",
        707,
        TABSTOP | 0x00800000 | 0x00200000 | 0x0801,
        [20, 208, 790, 165],
    );
    label(
        h,
        ui_text("Limites em KiB/s (0 = ilimitado):"),
        708,
        [20, 383, 275, 22],
    );
    label(h, ui_text("Download"), 709, [300, 383, 85, 22]);
    edit(h, "0", 710, [390, 378, 95, 28]);
    label(h, ui_text("Upload"), 711, [510, 383, 65, 22]);
    edit(h, "256", 712, [580, 378, 90, 28]);
    button(h, ui_text("Aplicar"), 713, [690, 378, 120, 30]);
    button(h, ui_text("Iniciar selecionados"), 714, [20, 421, 200, 32]);
    button(h, ui_text("Pausar"), 715, [240, 421, 140, 32]);
    button(h, ui_text("Continuar"), 716, [400, 421, 140, 32]);
    label(
        h,
        ui_text("BitTorrent envia partes enquanto baixa; ao concluir, o envio e parado."),
        717,
        [20, 465, 790, 24],
    );
    label(h,ui_text("Nova tarefa: informe uma origem e leia os metadados. Cada tarefa aparece na lista principal."),718,[20,496,790,135]);
    button(h, ui_text("Fechar janela"), 719, [650, 637, 160, 30]);
    torrent_render_view();
    theme();
    ShowWindow(h, 5);
}
unsafe fn torrent_render_view() {
    let h = (*APP).torrent_window;
    if h.is_null() {
        return;
    }
    let Some(id) = (*APP).torrent_focus else {
        for ctl in [701, 703, 704, 720] {
            enable(h, ctl, true)
        }
        for ctl in [713, 714, 715, 716, 707] {
            enable(h, ctl, false)
        }
        if (*APP).torrent_displayed_id.is_some() {
            SendMessageW(item(h, 707), 0x184, 0, 0);
            (*APP).torrent_displayed_id = None;
        }
        set_text(item(h,718),ui_text("Informe a origem e clique em Ler metadados. Downloads existentes continuam em paralelo."));
        return;
    };
    let Some(job) = (*APP).torrent_jobs.get(&id) else {
        (*APP).torrent_focus = None;
        return;
    };
    let Some(idx) = torrent_index(id) else { return };
    let task = &(&mut (*APP).downloads)[idx];
    let new_focus = (*APP).torrent_displayed_id != Some(id);
    if new_focus {
        set_text(item(h, 701), &job.source);
        set_text(item(h, 703), &job.destination.to_string_lossy());
        set_text(item(h, 710), &(job.down / 1024).to_string());
        set_text(item(h, 712), &(job.up / 1024).to_string());
    }
    for ctl in [701, 703, 704, 720] {
        enable(h, ctl, false)
    }
    let list = item(h, 707);
    let old_count = SendMessageW(list, 0x18b, 0, 0);
    if new_focus || old_count != job.files.len() as isize {
        SendMessageW(list, 0x184, 0, 0);
        for (i, file) in job.files.iter().enumerate() {
            let line = format!("{} - {}", file.name, size(file.length));
            SendMessageW(list, 0x180, 0, wide(&line).as_ptr() as isize);
            if job.selected_files.contains(&i) || job.selected_files.is_empty() {
                SendMessageW(list, 0x185, 1, i as isize);
            }
        }
        (*APP).torrent_displayed_id = Some(id);
    }
    let prepared = !job.files.is_empty();
    enable(
        h,
        707,
        prepared && matches!(task.status, Status::Queued | Status::Paused),
    );
    enable(
        h,
        714,
        prepared && matches!(task.status, Status::Queued | Status::Paused) && job.worker.is_some(),
    );
    enable(h, 713, prepared && job.worker.is_some());
    enable(h, 715, task.status == Status::Running);
    enable(
        h,
        716,
        matches!(task.status, Status::Queued | Status::Paused | Status::Error)
            && (job.worker.is_none() || !job.selected_files.is_empty()),
    );
    set_text(
        item(h, 718),
        &ui_format("Tarefa #{id} - {}\r\n{}", &[format!("{}", id), format!("{}", status(task)), format!("{}", if job.last_text.is_empty() {
                &task.description
            } else {
                &job.last_text
            })]),
    );
}
unsafe fn torrent_limits(h: Hwnd) -> Option<(u32, u32)> {
    let parse = |id| -> Option<u32> {
        get_text(item(h, id))
            .trim()
            .parse::<u32>()
            .ok()?
            .checked_mul(1024)
    };
    let values = parse(710).zip(parse(712));
    if values.is_none() {
        set_text(
            item(h, 718),
            ui_text("Limites invalidos. Use valores de 0 a 4194303 KiB/s."),
        );
    }
    values
}
unsafe fn torrent_command(h: Hwnd, id: i32) {
    use crate::torrent::{Command, Worker};
    match id {
        704 => {
            if (*APP).torrent_focus.is_some() || (*APP).torrent_jobs.len() >= 100 {
                return;
            }
            let source = get_text(item(h, 701)).trim().to_owned();
            let dest = PathBuf::from(get_text(item(h, 703)).trim());
            let info_hash = match crate::torrent::torrent_info_hash(&source) {
                Ok(hash) => hash,
                Err(error) => {
                    set_text(item(h, 718), &format!("{error:#}"));
                    return;
                }
            };
            let existing_hashes = (*APP)
                .torrent_jobs
                .values()
                .filter_map(|job| job.info_hash.clone())
                .collect::<Vec<_>>();
            if crate::torrent::has_duplicate_info_hash(&info_hash, existing_hashes) {
                set_text(item(h, 718), "Este torrent já está na lista (infohash duplicado).");
                return;
            }
            if let Err(error) = crate::torrent::validate_destination(&dest) {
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
            match Worker::prepare(source.clone(), dest.clone()) {
                Ok(worker) => {
                    let id = (*APP).next_id;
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
                    task.parts = [0; 20];
                    task.segment_lengths = [0; 20];
                    task.limit = None;
                    (*APP).downloads.push(task);
                    (*APP)
                        .torrent_jobs
                        .insert(id, TorrentJob::new(source, Some(info_hash), dest, Some(worker)));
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
            let Some((down, up)) = torrent_limits(h) else {
                return;
            };
            let Some(job) = (*APP).torrent_jobs.get_mut(&id_task) else {
                return;
            };
            job.down = down;
            job.up = up;
            (*APP).torrent_dirty = true;
            if id == 714 {
                if job.files.is_empty() {
                    return;
                }
                let selected = (0..job.files.len())
                    .filter(|&i| SendMessageW(item(h, 707), 0x187, i, 0) > 0)
                    .collect::<Vec<_>>();
                if selected.is_empty() {
                    set_text(item(h, 718), ui_text("Selecione ao menos um arquivo."));
                    return;
                }
                job.selected_files = selected.clone();
                if let Some(w) = &job.worker {
                    w.send(Command::Start {
                        files: selected,
                        down,
                        up,
                    });
                }
                if let Some(i) = torrent_index(id_task) {
                    let d = &mut (&mut (*APP).downloads)[i];
                    d.status = Status::Running;
                    record_transfer_start(d);
                }
                job.last_text = ui_text("Iniciando transferencia e verificando pecas...").into();
            } else if let Some(w) = &job.worker {
                w.send(Command::Limits { down, up });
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
unsafe fn torrent_pause_id(id: u64) {
    if let Some(job) = (*APP).torrent_jobs.get(&id) {
        if let Some(w) = &job.worker {
            w.send(crate::torrent::Command::Pause);
        }
    }
    if let Some(i) = torrent_index(id) {
        if (&mut (*APP).downloads)[i].status == Status::Running {
            let d = &mut (&mut (*APP).downloads)[i];
            d.last_attempt_at = transfer_local_timestamp();
            d.status = Status::Paused;
            (*APP).torrent_dirty = true;
        }
    }
    torrent_render_view();
}
unsafe fn torrent_resume_id(id: u64) {
    if (*APP).closing {
        return;
    }
    let Some(idx) = torrent_index(id) else { return };
    if matches!(
        (&mut (*APP).downloads)[idx].status,
        Status::Complete | Status::Stopping
    ) {
        return;
    }
    let Some(job) = (*APP).torrent_jobs.get_mut(&id) else {
        return;
    };
    if job.selected_files.is_empty() && job.worker.is_some() {
        // A newly prepared torrent must be started by selecting files in its detail window.
        torrent_show_entry(id);
        return;
    }
    if let Some(w) = &job.worker {
        w.send(crate::torrent::Command::Resume);
        let d = &mut (&mut (*APP).downloads)[idx];
        d.status = Status::Running;
        record_transfer_start(d);
    } else {
        let source = job.source.clone();
        let dest = job.destination.clone();
        let result = if dest.exists() {
            crate::torrent::Worker::resume_saved(source, dest)
        } else {
            crate::torrent::Worker::prepare(source, dest)
        };
        match result {
            Ok(worker) => {
                job.worker = Some(worker);
                job.pending_start = !job.selected_files.is_empty();
                job.last_time = Instant::now();
                job.last_bytes = 0;
                (&mut (*APP).downloads)[idx].status = Status::Queued;
                (&mut (*APP).downloads)[idx].error.clear();
            }
            Err(e) => {
                (&mut (*APP).downloads)[idx].status = Status::Error;
                (&mut (*APP).downloads)[idx].error = e.to_string();
                job.last_text = ui_format("Retomada segura indisponivel: {e:#}", &[format!("{:#}", e)]);
            }
        }
    }
    (*APP).torrent_dirty = true;
    torrent_render_view();
}
unsafe fn torrent_remove_id(id: u64) {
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
    (*APP).torrent_jobs.remove(&id);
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
unsafe fn poll_torrent() {
    use crate::torrent::Event;
    let ids: Vec<u64> = (*APP).torrent_jobs.keys().copied().collect();
    let mut remove = Vec::new();
    let mut refresh = false;
    for id in ids {
        let Some(idx) = torrent_index(id) else {
            continue;
        };
        let Some(job) = (*APP).torrent_jobs.get_mut(&id) else {
            continue;
        };
        let mut finished = false;
        if let Some(worker) = &job.worker {
            while let Ok(event) = worker.events.try_recv() {
                match event {
                    Event::Prepared(files) => {
                        let total = files.iter().map(|x| x.length).sum::<u64>();
                        job.files = files;
                        let d = &mut (&mut (*APP).downloads)[idx];
                        d.total = total;
                        d.total_known = true;
                        d.segment_lengths[0] = total;
                        d.description = ui_format("BitTorrent: {} arquivo(s)", &[format!("{}", job.files.len())]);
                        if job.pending_start {
                            job.pending_start = false;
                            if job.selected_files.iter().all(|i| *i < job.files.len())
                                && !job.selected_files.is_empty()
                            {
                                worker.send(crate::torrent::Command::Start {
                                    files: job.selected_files.clone(),
                                    down: job.down,
                                    up: job.up,
                                });
                                d.status = Status::Running;
                                record_transfer_start(d);
                            } else {
                                d.status = Status::Error;
                                d.error = ui_text("Indices de arquivo alterados; escolha novamente.").into();
                                worker.stop();
                            }
                        }
                        (*APP).torrent_dirty = true;
                        refresh = true;
                    }
                    Event::Status(text) => {
                        job.last_text = text;
                        refresh = true;
                    }
                    Event::Error(text) => {
                        job.last_text = text.clone();
                        let d = &mut (&mut (*APP).downloads)[idx];
                        d.status = Status::Error;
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
                    } => {
                        job.last_text = text;
                        let d = &mut (&mut (*APP).downloads)[idx];
                        d.description = ui_format("BitTorrent: enviado {}", &[format!("{}", size(uploaded_bytes))]);
                        d.total = total_bytes;
                        d.total_known = total_bytes > 0;
                        d.segment_lengths[0] = total_bytes;
                        d.parts[0] = progress_bytes.min(total_bytes);
                        let secs = job.last_time.elapsed().as_secs_f64().max(0.05);
                        d.actual_rate =
                            ((progress_bytes.saturating_sub(job.last_bytes)) as f64 / secs) as u64;
                        if d.status == Status::Running && !paused && !complete {
                            d.remember_transfer_sample();
                        }
                        if d.status == Status::Running && (paused || complete) {
                            d.last_attempt_at = transfer_local_timestamp();
                        }
                        job.last_bytes = progress_bytes;
                        job.last_time = Instant::now();
                        d.status = if complete {
                            Status::Complete
                        } else if paused {
                            Status::Paused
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
            if worker.finished() {
                finished = true;
            }
        }
        if finished {
            if let Some(mut worker) = job.worker.take() {
                worker.stop();
                worker.join();
            }
            if job.remove_on_stopped {
                remove.push(id)
            } else {
                let d = &mut (&mut (*APP).downloads)[idx];
                if matches!(
                    d.status,
                    Status::Running | Status::Stopping | Status::Queued
                ) {
                    d.status = Status::Paused;
                }
            }
            (*APP).torrent_dirty = true;
            refresh = true;
        }
    }
    for id in remove {
        torrent_remove_id(id)
    }
    if refresh {
        update_list();
        update_controls();
        torrent_render_view();
    }
}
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
        records.push(crate::torrent_registry::Entry {
            id: *id,
            source: job.source.clone(),
            destination: job.destination.clone(),
            files: job.selected_files.clone(),
            down: job.down,
            up: job.up,
            status: match d.status {
                Status::Complete => "complete",
                Status::Error => "error",
                Status::Queued => "pending",
                _ => "paused",
            }
            .into(),
            progress: d.downloaded(),
            total: d.total,
            started_at: d.started_at.clone(),
            last_attempt_at: d.last_attempt_at.clone(),
            last_rate: d.last_rate,
            last_remaining: d.last_remaining,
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
        d.parts = [0; 20];
        d.parts[0] = entry.progress;
        d.total_known = entry.total > 0;
        d.segment_lengths = [0; 20];
        d.segment_lengths[0] = entry.total;
        d.set_resume_capability(Some(true));
        d.actual_rate = 0;
        d.started_at = entry.started_at;
        d.last_attempt_at = entry.last_attempt_at;
        d.last_rate = entry.last_rate;
        d.last_remaining = entry.last_remaining;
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
        let info_hash = crate::torrent::torrent_info_hash(&entry.source).ok();
        let mut job = TorrentJob::new(entry.source, info_hash, entry.destination, None);
        job.selected_files = entry.files;
        job.down = entry.down;
        job.up = entry.up;
        (*APP).next_id = (*APP).next_id.max(entry.id.saturating_add(1));
        (*APP).downloads.push(d);
        (*APP).torrent_jobs.insert(entry.id, job);
    }
}

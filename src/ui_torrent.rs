// Torrent v0.0.9: multiple isolated sessions and durable task index.
// Included from ui.rs: Win32 helpers and the HTTP catalog remain unchanged.
unsafe fn torrent_any_active() -> bool {
    (*APP).torrent_jobs.values().any(|job| job.worker.is_some())
}
struct TorrentJob {
    worker: Option<crate::torrent::Worker>,
    source: String,
    info_hash: Option<String>,
    destination: PathBuf,
    files: Vec<crate::torrent::FileEntry>,
    torrent_name: Option<String>,
    selected_files: Vec<usize>,
    draft_files: Option<Vec<usize>>,
    collapsed_folders: std::collections::HashSet<String>,
    content_rows: Vec<ContentRow>,
    file_progress: Vec<u64>,
    live: Option<crate::torrent::LiveTransfer>,
    trackers: Vec<String>,
    history: TorrentSpeedHistory,
    uploaded_bytes: Option<u64>,
    down: u32,
    up: u32,
    peers: u32,
    pending_start: bool,
    /// Start was already sent to this worker; later resumes use Resume.
    started: bool,
    remove_on_stopped: bool,
    delete_files_on_remove: bool,
    last_text: String,
    last_time: Instant,
    last_bytes: u64,
    shown_upload_bps: u64,
    shown_upload_at: Instant,
    rate_samples: std::collections::VecDeque<(Instant, u64)>,
}
impl TorrentJob {
    fn new(source: String, info_hash: Option<String>, destination: PathBuf, worker: Option<crate::torrent::Worker>) -> Self {
        Self {
            worker,
            source,
            info_hash,
            destination,
            files: Vec::new(),
            torrent_name: None,
            selected_files: Vec::new(),
            draft_files: None,
            collapsed_folders: Default::default(),
            content_rows: Vec::new(),
            file_progress: Vec::new(),
            live: None,
            trackers: Vec::new(),
            history: TorrentSpeedHistory::new(),
            uploaded_bytes: None,
            down: 0,
            up: 256 * 1024,
            peers: crate::torrent::DEFAULT_PEER_LIMIT,
            pending_start: false,
            started: false,
            remove_on_stopped: false,
            delete_files_on_remove: false,
            last_text: String::new(),
            last_time: Instant::now(),
            last_bytes: 0,
            shown_upload_bps: 0,
            shown_upload_at: Instant::now(),
            rate_samples: std::collections::VecDeque::new(),
        }
    }

    fn can_dispatch(&self) -> bool {
        !self.selected_files.is_empty() && !self.pending_start
    }
}
fn torrent_source(source: &str) -> bool {
    crate::torrent::is_torrent_source(source)
}
fn torrent_placeholder_destination(root: &std::path::Path, id: u64) -> PathBuf {
    root.join(format!("Torrents-{id}"))
}
unsafe fn torrent_index(id: u64) -> Option<usize> {
    (*APP).downloads.iter().position(|d| d.id == id)
}
/// Torrents committed to start (dispatched or manually resumed) that are
/// still preparing metadata: they hold a queue/global slot.
unsafe fn torrent_busy_ids() -> std::collections::HashSet<u64> {
    (*APP)
        .torrent_jobs
        .iter()
        .filter(|(_, job)| job.pending_start && job.worker.is_some())
        .map(|(id, _)| *id)
        .collect()
}
/// A queued torrent may auto-start only after file selection; HTTP tasks
/// always may. A pending torrent is already starting.
unsafe fn torrent_can_dispatch(d: &Download) -> bool {
    if !torrent_source(&d.url) {
        return true;
    }
    (*APP)
        .torrent_jobs
        .get(&d.id)
        .is_some_and(TorrentJob::can_dispatch)
}
unsafe fn torrent_slot_available(id: u64) -> bool {
    (*APP)
        .queue_plan
        .slot_available_with_busy(id, &(*APP).downloads, &torrent_busy_ids())
}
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
        let folder = torrent_placeholder_destination(
            std::path::Path::new(&(*APP).remembered_paths[6]),
            (*APP).next_id,
        );
        set_text(item(h, 703), &folder.to_string_lossy());
        set_text(item(h, 710), "0");
        set_text(item(h, 712), "256");
        set_text(item(h, 729), "40");
        torrent_render_view();
    }
}
unsafe fn torrent_show_entry(id: u64) {
    if !(*APP).torrent_jobs.contains_key(&id) {
        return;
    }
    if (*APP).torrent_focus != Some(id) {
        (*APP).torrent_focus = Some(id);
    }
    open_torrent();
    torrent_render_view();
}
unsafe fn open_torrent_with_source(source: &str) {
    torrent_new_view();
    open_torrent();
    if !(*APP).torrent_window.is_null() {
        let h = (*APP).torrent_window;
        set_text(item(h, 701), source.trim());
        torrent_command(h, 704);
    }
}

const MAGNET_PASTED_MESSAGE: u32 = 0x8007;

fn pasted_magnet(text: &str) -> Option<&str> {
    let source = text.trim();
    (crate::torrent::is_magnet_source(source) && crate::torrent::torrent_info_hash(source).is_ok())
        .then_some(source)
}

// Defer preparation until the edit control has finished the native paste.
// This also covers pastes through its context menu without interrupting typing.
unsafe extern "system" fn magnet_paste_subclass(h: Hwnd, m: u32, w: usize, l: isize, id: usize, _data: usize) -> isize {
    if m == 0x82 { RemoveWindowSubclass(h, Some(magnet_paste_subclass), id); }
    let paste = m == 0x0302 || (m == 0x0102 && w == 0x16) // WM_PASTE or Ctrl+V
        || (m == 0x0100 && w == 0x2d && GetKeyState(0x10) < 0); // Shift+Insert
    let result = DefSubclassProc(h, m, w, l);
    if paste && pasted_magnet(&get_text(h)).is_some() {
        PostMessageW(GetParent(h), MAGNET_PASTED_MESSAGE, h as usize, 0);
    }
    result
}

unsafe fn handle_magnet_paste(h: Hwnd, edit: Hwnd) {
    if (*APP).closing { return; }
    if h == (*APP).torrent_window && edit == item(h, 701) && (*APP).torrent_focus.is_none() {
        if pasted_magnet(&get_text(edit)).is_some() { torrent_command(h, 704); }
    } else if (*APP).confirm_windows.contains(&h) && edit == item(h, 301) {
        let text = get_text(edit);
        if let Some(source) = pasted_magnet(&text) {
            cancel_confirmation_metadata(h);
            close_window(h);
            open_torrent_with_source(source);
        }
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
    let h = window_with_style(
        &title, 1160, 810, (*APP).main, false,
        DIALOG_STYLE | 0x00040000 | 0x00010000, 0, // WS_THICKFRAME | WS_MAXIMIZEBOX
    );
    (*APP).torrent_window = h;
    list_create(h, 721, [20, 15, 1100, 191],
        &[ui_text("Nome"), ui_text("Tamanho"), ui_text("Progresso"), ui_text("Estado"), "Seeds", "Peers", ui_text("Velocidade de download"), ui_text("Velocidade de upload"), ui_text("Tempo restante")],
        &[220, 95, 90, 130, 60, 60, 155, 150, 130]);
    label(
        h,
        ui_text("Link magnet ou caminho absoluto de um arquivo .torrent:"),
        700,
        [20, 214, 1100, 22],
    );
    edit(
        h,
        &startup_argument("--torrent").unwrap_or_default(),
        701,
        [20, 239, 850, 28],
    );
    SetWindowSubclass(item(h, 701), Some(magnet_paste_subclass), 8, 0);
    label(
        h,
        ui_text("Nova pasta de destino (uma por tarefa):"),
        702,
        [20, 274, 1100, 22],
    );
    let folder = torrent_placeholder_destination(
        std::path::Path::new(&(*APP).remembered_paths[6]),
        (*APP).next_id,
    ).to_string_lossy().into_owned();
    edit(
        h,
        &startup_argument("--torrent-output").unwrap_or(folder),
        703,
        [20, 298, 1100, 28],
    );
    button(h, ui_text("Selecionar arquivo .torrent..."), 720, [885, 239, 235, 28]);
    button(h, ui_text("Ler metadados"), 704, [20, 334, 150, 30]);
    button(h, ui_text("Nova tarefa"), 705, [190, 334, 150, 30]);
    // Segmented tab buttons (version B): no native tab control, so no
    // white strip behind them in the dark theme (0.1.7 item 06). The
    // hidden tab control below only keeps the selected index.
    for (index, title) in [ui_text("Geral"), "Trackers", "Peers", ui_text("Conteúdo"), ui_text("Velocidade")].iter().enumerate() {
        button(h, title, 730 + index as i32, [20 + index as i32 * 112, 373, 108, 30]);
    }
    let tabs = ctrl(h, "SysTabControl32", "", 722, 0, [0, 0, 1, 1]);
    ShowWindow(tabs, 0);
    for (index, title) in [ui_text("Geral"), "Trackers", "Peers", ui_text("Conteúdo"), ui_text("Velocidade")].iter().enumerate() {
        let mut text = wide(title);
        let tab = TorrentTabItem { mask: 1, state: 0, state_mask: 0, text: text.as_mut_ptr(), text_max: 0, image: -1, param: 0 };
        SendMessageW(tabs, 0x133e, index, &tab as *const _ as isize);
    }
    label(h, "", 723, [35, 410, 1060, 169]);
    list_create(h, 724, [35, 410, 1060, 169], &[ui_text("Endereço"), ui_text("Estado")], &[830, 200]);
    list_create(h, 725, [35, 410, 1060, 169], &[ui_text("Endereço"), ui_text("Cliente"), ui_text("Conexão"), ui_text("Estado"), ui_text("Baixado"), ui_text("Enviado"), ui_text("Peças verificadas")], &[190, 210, 100, 100, 140, 140, 150]);
    list_create(h, 726, [35, 435, 1060, 144], &[ui_text("Tempo"), "Download", "Upload"], &[200, 220, 220]);
    label(h, ui_text("Histórico desta sessão; amostras antigas são espaçadas para limitar a memória."), 727, [35, 410, 1060, 22]);
    label(
        h,
        "Arquivos: clique na seta para expandir a pasta e na caixa para selecionar.",
        706,
        [365, 414, 730, 22],
    );
    button(h, ui_text("Selecionar tudo"), 735, [35, 410, 155, 29]);
    button(h, ui_text("Selecionar nada"), 736, [200, 410, 155, 29]);
    for (index, title) in [ui_text("Nome"), ui_text("Tamanho"), ui_text("Progresso"), ui_text("Restante")].iter().enumerate() {
        ctrl(h, "STATIC", title, 737 + index as i32, 0x00800000 | 0x200, [35, 444, 100, 24]);
    }
    let content = ctrl(
        h,
        "LISTBOX",
        "",
        707,
        TABSTOP | 0x00800000 | 0x00200000 | 0x0001 | 0x0010 | 0x0040 | 0x0100 | 0x1000, // LBS_OWNERDRAWFIXED | LBS_HASSTRINGS
        [35, 468, 1060, 110],
    );
    SetWindowSubclass(content, Some(torrent_content_subclass), 7, 0);
    label(
        h,
        ui_text("Limites em KiB/s (0 = ilimitado):"),
        708,
        [20, 605, 275, 22],
    );
    label(h, ui_text("Limite de download"), 709, [265, 605, 130, 22]);
    edit(h, "0", 710, [400, 600, 70, 28]);
    label(h, ui_text("Limite de upload"), 711, [480, 605, 120, 22]);
    edit(h, "256", 712, [605, 600, 70, 28]);
    label(h, "Peers", 728, [685, 605, 45, 22]);
    edit(h, "40", 729, [735, 600, 55, 28]);
    button(h, ui_text("Aplicar"), 713, [810, 600, 120, 30]);
    button(h, ui_text("Iniciar selecionados"), 714, [20, 640, 200, 32]);
    button(h, ui_text("Pausar"), 715, [240, 640, 140, 32]);
    button(h, ui_text("Continuar"), 716, [400, 640, 140, 32]);
    label(
        h,
        ui_text("BitTorrent envia partes enquanto baixa; ao concluir, o envio e parado."),
        717,
        [20, 682, 1100, 24],
    );
    label(h,ui_text("Nova tarefa: informe uma origem e leia os metadados. Cada tarefa aparece na lista principal."),718,[20,710,930,55]);
    button(h, ui_text("Fechar janela"), 719, [960, 725, 160, 30]);
    // The page controls are siblings of the native tab strip, above its background.
    SetWindowPos(tabs, 1isize as Hwnd, 0, 0, 0, 0, 0x13);
    SendMessageW(tabs, 0x130c, 3, 0);
    layout_torrent(h);
    torrent_render_view();
    theme();
    ShowWindow(h, 5);
}
// The header and owner-drawn rows share the exact client-width column edges.
unsafe fn torrent_content_columns(h: Hwnd, width: i32) -> [i32; 5] {
    let remaining = sc(h, 135).min(width / 5);
    let progress = sc(h, 190).min(width / 4);
    let size = sc(h, 135).min(width / 5);
    let name = width - size - progress - remaining;
    [0, name, name + size, name + size + progress, width]
}

// The content cells depend on the final width, so preserved pixels from the
// old geometry are invalid. Move all children before queuing a single repaint
// of the complete window, including the native list views and their headers.
unsafe fn torrent_place(h: Hwnd, id: i32, r: [i32; 4]) {
    let child = item(h, id);
    if let Some(control) = (*APP).controls.iter_mut().find(|c| c.h == child) {
        control.r = r;
    }
    SetWindowPos(child, null_mut(), sc(h, r[0]), sc(h, r[1]), sc(h, r[2]), sc(h, r[3]),
        0x0100 | 0x0008 | 0x0010 | 0x0004); // NOCOPYBITS | NOREDRAW | NOACTIVATE | NOZORDER
}

unsafe fn layout_torrent(h: Hwnd) {
    if IsIconic(h) != 0 || item(h, 719).is_null() { return; }
    let mut rect = Rect::default();
    GetClientRect(h, &mut rect);
    let scale = sc(h, 10000).max(1) as i64;
    let logical = |pixels: i32| (pixels as i64 * 10000 / scale) as i32;
    let dx = logical(rect.right) - 1160;
    let dy = logical(rect.bottom) - 780;
    let wide = (1060 + dx).max(600);
    let content_height = (110 + dy).max(45);
    torrent_place(h, 721, [20, 15, (1100 + dx).max(650), 191]);
    torrent_place(h, 700, [20, 214, (1100 + dx).max(650), 22]);
    torrent_place(h, 701, [20, 239, (850 + dx).max(400), 28]);
    torrent_place(h, 720, [885 + dx, 239, 235, 28]);
    torrent_place(h, 702, [20, 274, (1100 + dx).max(650), 22]);
    torrent_place(h, 703, [20, 298, (1100 + dx).max(650), 28]);
    for id in [723, 724, 725] { torrent_place(h, id, [35, 410, wide, (169 + dy).max(70)]); }
    torrent_place(h, 726, [35, 435, wide, (144 + dy).max(45)]);
    torrent_place(h, 727, [35, 410, wide, 22]);
    torrent_place(h, 706, [365, 414, (730 + dx).max(270), 22]);
    torrent_place(h, 707, [35, 468, wide, content_height]);
    // A permanently reserved scrollbar keeps headers aligned even with few rows.
    let mut list_rect = Rect::default();
    GetClientRect(item(h, 707), &mut list_rect);
    let edges = torrent_content_columns(h, list_rect.right);
    for col in 0..4 {
        SetWindowPos(item(h, 737 + col as i32), null_mut(), sc(h, 35) + 1 + edges[col], sc(h, 444),
            edges[col + 1] - edges[col], sc(h, 24), 0x0100 | 0x0008 | 0x0010 | 0x0004);
    }
    for (id, x, y, w, ht) in [
        (708,20,605,275,22), (709,265,605,130,22), (710,400,600,70,28),
        (711,480,605,120,22), (712,605,600,70,28), (728,685,605,45,22),
        (729,735,600,55,28), (713,810,600,120,30), (714,20,640,200,32),
        (715,240,640,140,32), (716,400,640,140,32),
    ] { torrent_place(h, id, [x, y + dy, w, ht]); }
    torrent_place(h, 717, [20, 682 + dy, (1100 + dx).max(650), 24]);
    torrent_place(h, 718, [20, 710 + dy, (930 + dx).max(500), 55]);
    torrent_place(h, 719, [960 + dx, 725 + dy, 160, 30]);
    // RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN. Let WM_PAINT coalesce
    // consecutive resize messages, with every child invalidated in full.
    redraw_options_window(h, null(), null_mut(), 0x0085);
}

unsafe fn torrent_content_depth_offset(h: Hwnd, row: &ContentRow, width: i32) -> i32 {
    let edges = torrent_content_columns(h, width);
    sc(h, 4 + row.depth.min(30) as i32 * 20).min((edges[1] - sc(h, 100)).max(sc(h, 4)))
}

#[repr(C)]
struct TorrentTabItem {
    mask: u32,
    state: u32,
    state_mask: u32,
    text: *mut u16,
    text_max: i32,
    image: i32,
    param: isize,
}

const TORRENT_SPEED_SAMPLES: usize = 1200;
struct TorrentSpeedHistory {
    origin: Instant,
    revision: u64,
    samples: std::collections::VecDeque<(std::time::Duration, u64, u64)>,
}
impl TorrentSpeedHistory {
    fn new() -> Self {
        Self { origin: Instant::now(), revision: 0, samples: std::collections::VecDeque::new() }
    }
    fn record(&mut self, live: &crate::torrent::LiveTransfer) {
        if self.samples.len() == TORRENT_SPEED_SAMPLES {
            // Retain actual samples across the entire session, with full resolution
            // for the newest half. No averaged or synthetic points are inserted.
            let mut index = 0;
            self.samples.retain(|_| {
                let keep = index >= TORRENT_SPEED_SAMPLES / 2 || index % 2 == 0;
                index += 1;
                keep
            });
        }
        self.samples.push_back((live.sampled_at.saturating_duration_since(self.origin), live.download_bps, live.upload_bps));
        self.revision += 1;
    }
}
fn torrent_rate(bps: u64) -> String {
    crate::model::rate_text(bps)
}
// Reuse the native list view and only change cells whose contents differ.
unsafe fn torrent_detail_rows(list: Hwnd, rows: &[Vec<String>]) {
    let mut count = SendMessageW(list, 0x1004, 0, 0).max(0) as usize;
    while count > rows.len() {
        count -= 1;
        SendMessageW(list, 0x1008, count, 0);
    }
    for (row, values) in rows.iter().enumerate() {
        for (column, value) in values.iter().enumerate() {
            cell(list, row, column, value, row >= count && column == 0);
        }
    }
}
fn torrent_speed_row(sample: &(std::time::Duration, u64, u64)) -> Vec<String> {
    let (elapsed, down, up) = *sample;
    vec![format!("{:02}:{:02}:{:02}.{:01}", elapsed.as_secs() / 3600, elapsed.as_secs() % 3600 / 60, elapsed.as_secs() % 60, elapsed.subsec_millis() / 100), torrent_rate(down), torrent_rate(up)]
}
fn mask_tracker_address(address: &str) -> String {
    let Ok(mut url) = url::Url::parse(address) else {
        return address.to_owned();
    };
    let sensitive = ["passkey", "key", "auth", "token", "secret", "credential"];
    let mut changed = false;
    let pairs = url.query_pairs().map(|(key, value)| {
        if sensitive.iter().any(|name| key.eq_ignore_ascii_case(name)) {
            changed = true;
            (key.into_owned(), "•••".to_owned())
        } else {
            (key.into_owned(), value.into_owned())
        }
    }).collect::<Vec<_>>();
    if changed {
        url.set_query(None);
        url.query_pairs_mut().extend_pairs(pairs);
    }
    url.to_string()
}

#[cfg(test)]
#[test]
fn tracker_display_masks_sensitive_query_values_only() {
    assert_eq!(
        mask_tracker_address("https://tracker.example/announce?passkey=secret&foo=bar&token=hidden"),
        "https://tracker.example/announce?passkey=%E2%80%A2%E2%80%A2%E2%80%A2&foo=bar&token=%E2%80%A2%E2%80%A2%E2%80%A2"
    );
    assert_eq!(mask_tracker_address("https://tracker.example/announce?PASSKEY=secret"),
        "https://tracker.example/announce?PASSKEY=%E2%80%A2%E2%80%A2%E2%80%A2");
    assert_eq!(mask_tracker_address("https://tracker.example/announce?foo=bar"),
        "https://tracker.example/announce?foo=bar");
    assert_eq!(mask_tracker_address("tracker url malformed?passkey=secret"),
        "tracker url malformed?passkey=secret");
}

unsafe fn torrent_render_history(h: Hwnd, id: u64, history: &TorrentSpeedHistory) {
    let list = item(h, 726);
    let count = SendMessageW(list, 0x1004, 0, 0).max(0) as usize;
    let previous = (*APP).torrent_history_view;
    if let Some((shown_id, revision)) = previous {
        if shown_id == id && revision == history.revision && count == history.samples.len() { return; }
        if shown_id == id && revision < history.revision {
            let added = (history.revision - revision) as usize;
            if count.checked_add(added) == Some(history.samples.len()) {
                for sample in history.samples.iter().skip(count) {
                    for (column, value) in torrent_speed_row(sample).iter().enumerate() {
                        cell(list, 0, column, value, column == 0);
                    }
                }
                (*APP).torrent_history_view = Some((id, history.revision));
                return;
            }
        }
    }
    let rows = history.samples.iter().rev().map(torrent_speed_row).collect::<Vec<_>>();
    torrent_detail_rows(list, &rows);
    (*APP).torrent_history_view = Some((id, history.revision));
}

/// The entire file row (name and size) uses the same contrasting colors,
/// including selected rows in a disabled list while a transfer is running.
fn torrent_content_colors(dark: bool, selected: bool) -> (u32, u32) {
    if selected {
        (0x00904e12, 0x00ffffff)
    } else if dark {
        (0x00303030, 0x00f0f0f0)
    } else {
        (0x00ffffff, 0x00161616)
    }
}

unsafe fn torrent_content_item_height(h: Hwnd) -> u32 {
    let dc = GetDC(h);
    let old_font = SelectObject(dc, font(h));
    let mut rect = Rect::default();
    DrawTextW(dc, wide("Ag").as_ptr(), -1, &mut rect, 0x400 | 0x20);
    SelectObject(dc, old_font);
    ReleaseDC(h, dc);
    (rect.bottom - rect.top + sc(h, 4)).max(sc(h, 20)) as u32
}

unsafe fn draw_torrent_content_item(h: Hwnd, d: &DrawItem) {
    // The row's vertical position comes from the list box; the horizontal
    // bounds always come from its current client area, not a pre-resize rect.
    let mut client = Rect::default();
    GetClientRect(d.hwnd, &mut client);
    let row_rect = Rect { left: client.left, right: client.right, ..d.rect };
    let (background, foreground) = torrent_content_colors((*APP).dark, d.state & 1 != 0);
    fill(d.dc, row_rect, background);
    if d.item_id == u32::MAX {
        return;
    }

    let Some(job) = (*APP).torrent_focus.and_then(|id| (*APP).torrent_jobs.get(&id)) else { return };
    let Some(row) = job.content_rows.get(d.item_id as usize) else { return };
    let selected = job.draft_files.as_ref().unwrap_or(&job.selected_files);
    let all_default = job.draft_files.is_none() && selected.is_empty();
    let count = if all_default { row.indices.len() } else { row.indices.iter().filter(|i| selected.binary_search(i).is_ok()).count() };
    let marker = if count == 0 { "☐" } else if count == row.indices.len() { "☑" } else { "▣" };
    let arrow = row.folder.as_ref().map(|path| if job.collapsed_folders.contains(path) { "▸" } else { "▾" }).unwrap_or("");
    let width = row_rect.right - row_rect.left;
    let edges = torrent_content_columns(h, width);
    let mut rect = row_rect;
    rect.left += torrent_content_depth_offset(h, row, width);
    rect.right = rect.left + sc(h, 20);
    draw_text(d.dc, h, arrow, rect, foreground, 0x20 | 0x4 | 1);
    rect.left = rect.right;
    rect.right += sc(h, 22);
    draw_text(d.dc, h, marker, rect, foreground, 0x20 | 0x4 | 1);
    let icon_x = rect.right + sc(h, 3);
    let icon_y = row_rect.top + (row_rect.bottom - row_rect.top - sc(h, 15)) / 2;
    let icon_rect = |x1, y1, x2, y2| Rect { left: icon_x + sc(h, x1), top: icon_y + sc(h, y1), right: icon_x + sc(h, x2), bottom: icon_y + sc(h, y2) };
    // Small GDI pictograms use the FlowDM palette and remain visible over selection.
    if row.folder.is_some() {
        fill(d.dc, icon_rect(0, 1, 8, 5), 0x278ac1);
        fill(d.dc, icon_rect(0, 4, 16, 14), 0x278ac1);
        fill(d.dc, icon_rect(1, 5, 15, 13), 0x6bd6ff);
    } else {
        fill(d.dc, icon_rect(2, 0, 14, 15), 0x9d8271);
        fill(d.dc, icon_rect(3, 1, 13, 14), 0xf2f2f2);
        fill(d.dc, icon_rect(9, 1, 13, 5), 0xd2b9a5);
        fill(d.dc, icon_rect(5, 7, 11, 8), 0x9d8271);
        fill(d.dc, icon_rect(5, 10, 11, 11), 0x9d8271);
    }
    let total: u64 = row.indices.iter().map(|&i| job.files[i].length).sum();
    let progress = row.indices.iter().try_fold(0u64, |sum, &i| job.file_progress.get(i).map(|&n| sum.saturating_add(n.min(job.files[i].length))));
    rect.left = icon_x + sc(h, 20);
    rect.right = row_rect.left + edges[1] - sc(h, 4);
    draw_text(d.dc, h, &row.name, rect, foreground, 0x20 | 0x4 | 0x8000);
    let cell = |col: usize| Rect { left: row_rect.left + edges[col] + sc(h, 5), right: row_rect.left + edges[col + 1] - sc(h, 5), ..row_rect };
    draw_text(d.dc, h, &size(total), cell(1), foreground, 0x20 | 0x4 | 2 | 0x8000);
    let bar = Rect { top: row_rect.top + sc(h, 2), bottom: row_rect.bottom - sc(h, 2), ..cell(2) };
    let (track, filled, caption) = if (*APP).dark {
        (0x003b3b3b, 0x00904e12, 0x00ffffff)
    } else { (0x00eeeeee, 0x00fac891, 0x00161616) };
    fill(d.dc, bar, track);
    let percentage = if let Some(bytes) = progress {
        let fraction = if total == 0 { 1.0 } else { bytes as f64 / total as f64 };
        let extent = ((bar.right - bar.left).max(0) as f64 * fraction) as i32;
        if extent > 0 { fill(d.dc, Rect { right: bar.left + extent, ..bar }, filled); }
        format!("{:.2}%", fraction * 100.0)
    } else { "—".into() };
    frame(d.dc, bar, if (*APP).dark { 0x00777777 } else { 0x00999999 });
    draw_text(d.dc, h, &percentage, bar, caption, 0x20 | 0x4 | 1);
    let remaining = progress.map(|bytes| size(total.saturating_sub(bytes))).unwrap_or_else(|| "—".into());
    draw_text(d.dc, h, &remaining, cell(3), foreground, 0x20 | 0x4 | 2 | 0x8000);
    for edge in &edges[1..4] {
        let x = row_rect.left + edge;
        fill(d.dc, Rect { left: x, right: x + 1, ..row_rect }, if (*APP).dark { 0x00505050 } else { 0x00dddddd });
    }
    if d.state & 0x10 != 0 && d.state & 0x200 == 0 {
        frame(d.dc, row_rect, foreground);
    }
}

#[cfg(test)]
mod torrent_content_color_tests {
    use super::*;

    #[test]
    fn all_content_row_states_have_readable_contrast() {
        fn luminance(color: u32) -> f64 {
            let channel = |shift: u32| {
                let s = ((color >> shift) & 0xff) as f64 / 255.0;
                if s <= 0.04045 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
            };
            0.2126 * channel(0) + 0.7152 * channel(8) + 0.0722 * channel(16)
        }
        for dark in [false, true] {
            for selected in [false, true] {
                let (background, foreground) = torrent_content_colors(dark, selected);
                let (a, b) = (luminance(background), luminance(foreground));
                assert!((a.max(b) + 0.05) / (a.min(b) + 0.05) >= 4.5);
            }
        }
    }
}


#[derive(Clone, Debug, PartialEq, Eq)]
struct ContentRow {
    name: String,
    folder: Option<String>,
    depth: usize,
    indices: Vec<usize>,
}

#[derive(Default)]
struct ContentFolder {
    folders: std::collections::BTreeMap<String, ContentFolder>,
    files: Vec<(String, usize)>,
    indices: Vec<usize>,
}

fn content_tree_rows(name: &str, files: &[crate::torrent::FileEntry], collapsed: &std::collections::HashSet<String>) -> Vec<ContentRow> {
    let mut root = ContentFolder::default();
    for (i, file) in files.iter().enumerate() {
        let parts: Vec<_> = file.name.split(['/', '\\']).collect();
        let Some((name, folders)) = parts.split_last() else { continue };
        let mut folder = &mut root;
        for part in folders {
            folder = folder.folders.entry((*part).to_owned()).or_default();
            folder.indices.push(i);
        }
        folder.files.push(((*name).to_owned(), i));
    }
    fn append(folder: &ContentFolder, prefix: &str, depth: usize, collapsed: &std::collections::HashSet<String>, rows: &mut Vec<ContentRow>) {
        for (name, child) in &folder.folders {
            let path = format!("{prefix}/{name}");
            rows.push(ContentRow { name: name.clone(), folder: Some(path.clone()), depth, indices: child.indices.clone() });
            if !collapsed.contains(&path) {
                append(child, &path, depth + 1, collapsed, rows);
            }
        }
        for (name, index) in &folder.files {
            rows.push(ContentRow { name: name.clone(), folder: None, depth, indices: vec![*index] });
        }
    }
    if files.is_empty() { return Vec::new(); }
    let mut rows = vec![ContentRow { name: name.to_owned(), folder: Some(String::new()), depth: 0, indices: (0..files.len()).collect() }];
    if !collapsed.contains("") { append(&root, "", 1, collapsed, &mut rows); }
    rows
}

#[cfg(test)]
#[test]
fn torrent_content_tree_preserves_indices_and_hidden_descendants() {
    use crate::torrent::FileEntry;
    let files = vec![
        FileEntry { name: "root/sub/b.bin".into(), length: 2 },
        FileEntry { name: "root/a.bin".into(), length: 3 },
        FileEntry { name: "other.bin".into(), length: 4 },
    ];
    let mut collapsed = std::collections::HashSet::new();
    let rows = content_tree_rows("Torrent", &files, &collapsed);
    assert_eq!(rows[0].indices, vec![0, 1, 2]);
    assert_eq!(rows[1].indices, vec![0, 1]);
    assert_eq!(rows[2].indices, vec![0]);
    assert_eq!(rows[3].name, "b.bin");
    assert_eq!(rows[4].indices, vec![1]);
    collapsed.insert("/root".into());
    let rows = content_tree_rows("Torrent", &files, &collapsed);
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[1].indices, vec![0, 1]);
    assert_eq!(rows[2].indices, vec![2]);
    collapsed.insert(String::new());
    assert_eq!(content_tree_rows("Torrent", &files, &collapsed).len(), 1);
    let flat = content_tree_rows("Sintel", &files[2..], &Default::default());
    assert_eq!(flat[0].name, "Sintel");
    assert_eq!(flat[0].indices, vec![0]);
    assert_eq!(flat[1].depth, 1);
}

fn content_selection(job: &TorrentJob) -> Vec<usize> {
    job.draft_files.clone().unwrap_or_else(|| {
        if job.selected_files.is_empty() { (0..job.files.len()).collect() } else { job.selected_files.clone() }
    })
}

fn torrent_start_selection(job: &TorrentJob, status: Status, waiting: bool) -> Option<Vec<usize>> {
    if job.files.is_empty() || job.pending_start || waiting || !matches!(status, Status::Queued | Status::Paused) {
        return None;
    }
    let selection = content_selection(job);
    (!selection.is_empty() && selection.iter().all(|&index| index < job.files.len())).then_some(selection)
}

#[cfg(test)]
#[test]
fn magnet_paste_and_initial_selection_require_explicit_start() {
    let magnet = "magnet:?xt=urn:btih:0123456789012345678901234567890123456789";
    assert_eq!(pasted_magnet(&format!("  {magnet}\r\n")), Some(magnet));
    assert!(pasted_magnet("magnet:?xt=urn:btih:invalid").is_none());
    assert!(pasted_magnet("https://example.test/file.zip").is_none());
    let mut job = TorrentJob::new(magnet.to_owned(), None, PathBuf::new(), None);
    assert!(torrent_start_selection(&job, Status::Queued, false).is_none());
    job.files = vec![
        crate::torrent::FileEntry { name: "first.bin".into(), length: 100 },
        crate::torrent::FileEntry { name: "second.bin".into(), length: 200 },
    ];
    assert_eq!(torrent_start_selection(&job, Status::Queued, false), Some(vec![0, 1]));
    job.draft_files = Some(vec![1]);
    assert!(!job.can_dispatch(), "draft cannot dispatch through queue or resume");
    assert_eq!(torrent_start_selection(&job, Status::Queued, false), Some(vec![1]));
    assert!(torrent_start_selection(&job, Status::Queued, true).is_none());
    assert!(torrent_start_selection(&job, Status::Running, false).is_none());
    job.draft_files = Some(vec![]);
    assert!(torrent_start_selection(&job, Status::Queued, false).is_none());
    job.draft_files = Some(vec![2]);
    assert!(torrent_start_selection(&job, Status::Queued, false).is_none());
    job.selected_files = vec![1];
    assert!(job.can_dispatch(), "only the committed selection can be dispatched");
    job.pending_start = true;
    assert!(!job.can_dispatch());
}

unsafe extern "system" fn torrent_content_subclass(h: Hwnd, m: u32, w: usize, l: isize, _id: usize, _data: usize) -> isize {
    if m == 0x82 {
        RemoveWindowSubclass(h, Some(torrent_content_subclass), 7);
    }
    if m == 0x0005 { // WM_SIZE
        let result = DefSubclassProc(h, m, w, l);
        InvalidateRect(h, null(), 1);
        return result;
    }
    if m == 0x201 || (m == 0x100 && matches!(w, 0x20 | 0x25 | 0x27)) {
        let row = if m == 0x201 {
            let hit = SendMessageW(h, 0x1a9, 0, l) as u32;
            if hit >> 16 != 0 { return DefSubclassProc(h, m, w, l); }
            (hit & 0xffff) as usize
        } else {
            SendMessageW(h, 0x188, 0, 0) as usize
        };
        if let Some(id) = (*APP).torrent_focus {
            if let Some(job) = (*APP).torrent_jobs.get_mut(&id) {
                if let Some(entry) = job.content_rows.get(row).cloned() {
                    let x = (l as u16 as i16) as i32;
                    let mut client = Rect::default();
                    GetClientRect(h, &mut client);
                    let left = torrent_content_depth_offset(h, &entry, client.right);
                    let expand = if m == 0x201 { x >= left && x < left + sc(h, 20) } else { w == 0x25 || w == 0x27 };
                    let check = if m == 0x201 { x >= left + sc(h, 20) && x < left + sc(h, 42) } else { w == 0x20 };
                    if expand && entry.folder.is_some() {
                        let path = entry.folder.unwrap();
                        if m == 0x201 {
                            if !job.collapsed_folders.remove(&path) { job.collapsed_folders.insert(path); }
                        } else if w == 0x25 {
                            job.collapsed_folders.insert(path);
                        } else {
                            job.collapsed_folders.remove(&path);
                        }
                        SendMessageW(h, 0x186, row, 0);
                        SetFocus(h);
                        job.content_rows.clear();
                        torrent_render_view();
                        return 0;
                    }
                    let editable = !job.pending_start && !(*APP).waiting_for_slot.contains(&id) && torrent_index(id).is_some_and(|i| matches!((&(*APP).downloads)[i].status, Status::Queued | Status::Paused));
                    if check && editable {
                        let mut selected: std::collections::BTreeSet<_> = content_selection(job).into_iter().collect();
                        let all = entry.indices.iter().all(|i| selected.contains(i));
                        for i in entry.indices {
                            if all { selected.remove(&i); } else { selected.insert(i); }
                        }
                        job.draft_files = Some(selected.into_iter().collect());
                        SendMessageW(h, 0x186, row, 0);
                        SetFocus(h);
                        torrent_render_view();
                        return 0;
                    }
                }
            }
        }
    }
    DefSubclassProc(h, m, w, l)
}

unsafe fn torrent_render_table(h: Hwnd) {
    let list = item(h, 721);
    let mut ids: Vec<_> = (*APP).torrent_jobs.keys().copied().collect();
    ids.sort_unstable();
    (*APP).torrent_table_updating = true;
    let rebuild = ids != (*APP).torrent_rows;
    if rebuild {
        SendMessageW(list, 0x1009, 0, 0);
        (*APP).torrent_rows = ids.clone();
    }
    for (row, id) in ids.iter().enumerate() {
        let Some(index) = torrent_index(*id) else { continue; };
        let task = &(&(*APP).downloads)[index];
        let active = task.status == Status::Running;
        // Keep the last nonzero upload rate on screen between bursts, the
        // same anti-flicker rule as the download rate (item 03).
        {
            let job = (*APP).torrent_jobs.get_mut(id).unwrap();
            if active {
                if let Some(live) = &job.live {
                    if live.upload_bps > 0 {
                        job.shown_upload_bps = live.upload_bps;
                        job.shown_upload_at = Instant::now();
                    } else if job.shown_upload_at.elapsed().as_secs_f64() >= 10.0 {
                        job.shown_upload_bps = 0;
                    }
                }
            } else {
                job.shown_upload_bps = 0;
            }
        }
        let job = &(&(*APP).torrent_jobs)[id];
        let live = job.live.as_ref().filter(|_| active);
        let values = [task.name.clone(),
            if task.total_known { size(task.total) } else { String::new() },
            if task.total_known { format!("{:.2}%", task.fraction() * 100.0) } else { String::new() },
            if (active || (task.status == Status::Queued && job.worker.is_some() && job.files.is_empty())) && !job.last_text.is_empty() {
                job.last_text.lines().next().unwrap_or_default().to_owned()
            } else { status(task) },
            live.map(|s| s.seeds.to_string()).unwrap_or_default(),
            live.map(|s| s.peers.to_string()).unwrap_or_default(),
            if active { torrent_rate(task.rate()) } else { String::new() },
            if active { torrent_rate(job.shown_upload_bps) } else { String::new() },
            task.list_remaining().map(|s| format!("{} h {:02} min {:02} s", s / 3600, s % 3600 / 60, s % 60)).unwrap_or_default()];
        for (column, value) in values.iter().enumerate() {
            cell(list, row, column, value, rebuild && column == 0);
        }
        let desired = if (*APP).torrent_focus == Some(*id) { 2 } else { 0 };
        let current = SendMessageW(list, 0x102c, row, 2) as u32;
        if current != desired {
            let mut state: LvItem = zeroed();
            state.state = desired;
            state.state_mask = 2;
            SendMessageW(list, 0x102b, row, &state as *const _ as isize);
        }
    }
    (*APP).torrent_table_updating = false;
}

unsafe fn torrent_notify(hdr: &NmHdr) -> bool {
    let h = (*APP).torrent_window;
    if hdr.hwnd == item(h, 722) && hdr.code == (-551i32) as u32 {
        torrent_render_view();
        return true;
    }
    if hdr.hwnd == item(h, 721) && hdr.code == (-101i32) as u32 {
        if !(*APP).torrent_table_updating {
            let row = SendMessageW(hdr.hwnd, 0x100c, usize::MAX, 2);
            if row >= 0 {
                if let Some(id) = (&(*APP).torrent_rows).get(row as usize).copied() {
                    if (*APP).torrent_focus != Some(id) {
                        (*APP).torrent_focus = Some(id);
                        torrent_render_view();
                    }
                }
            }
        }
        return true;
    }
    false
}

unsafe fn torrent_render_view() {
    let h = (*APP).torrent_window;
    if h.is_null() {
        return;
    }
    torrent_render_table(h);
    let tab = SendMessageW(item(h, 722), 0x130b, 0, 0);
    for (index, title) in [ui_text("Geral"), "Trackers", "Peers", ui_text("Conteúdo"), ui_text("Velocidade")].iter().enumerate() {
        set_text(item(h, 730 + index as i32), &if tab == index as isize { format!("• {title}") } else { title.to_string() });
    }
    show(h, 706, tab == 3);
    show(h, 707, tab == 3);
    for id in 735..=740 { show(h, id, tab == 3); }
    show(h, 723, tab == 0);
    show(h, 724, tab == 1);
    show(h, 725, tab == 2);
    show(h, 726, tab == 4);
    show(h, 727, tab == 4);
    let Some(id) = (*APP).torrent_focus else {
        for ctl in [701, 703, 704, 720] {
            enable(h, ctl, true)
        }
        for ctl in [713, 714, 715, 716, 707, 735, 736] {
            enable(h, ctl, false)
        }
        if SendMessageW(item(h, 707), 0x18b, 0, 0) > 0 {
            SendMessageW(item(h, 707), 0x184, 0, 0);
        }
        (*APP).torrent_displayed_id = None;
        set_text(item(h,718),ui_text("Informe a origem e clique em Ler metadados. Downloads existentes continuam em paralelo."));
        set_text(item(h, 723), "");
        for id in [724, 725, 726] { torrent_detail_rows(item(h, id), &[]); }
        (*APP).torrent_history_view = None;
        return;
    };
    let Some(job) = (*APP).torrent_jobs.get_mut(&id) else {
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
        set_text(item(h, 729), &job.peers.to_string());
    }
    for ctl in [701, 703, 704, 720] {
        enable(h, ctl, false)
    }
    let list = item(h, 707);

    if new_focus || job.content_rows.is_empty() || SendMessageW(list, 0x18b, 0, 0) != job.content_rows.len() as isize {
        let rows = content_tree_rows(job.torrent_name.as_deref().unwrap_or(&task.name), &job.files, &job.collapsed_folders);
        let top = if new_focus { 0 } else { SendMessageW(list, 0x18e, 0, 0).max(0) };
        let selected = if new_focus { -1 } else { SendMessageW(list, 0x188, 0, 0) };
        SendMessageW(list, 0x0b, 0, 0);
        SendMessageW(list, 0x184, 0, 0);
        job.content_rows = rows;
        for row in &job.content_rows {
            SendMessageW(list, 0x180, 0, wide(&row.name).as_ptr() as isize);
        }
        SendMessageW(list, 0x186, selected as usize, 0);
        SendMessageW(list, 0x197, top as usize, 0);
        SendMessageW(list, 0x0b, 1, 0);
        (*APP).torrent_displayed_id = Some(id);
    }
    InvalidateRect(list, null(), 0);
    let prepared = !job.files.is_empty();
    let editable = prepared && !job.pending_start && !(*APP).waiting_for_slot.contains(&id) && matches!(task.status, Status::Queued | Status::Paused);
    enable(h, 735, editable);
    enable(h, 736, editable);
    if tab == 3 {
        let message = if task.status == Status::Running || job.pending_start {
            "Arquivos: clique na seta para expandir. Pause para alterar a seleção."
        } else {
            "Arquivos: clique na seta para expandir a pasta e na caixa para selecionar."
        };
        set_text(item(h, 706), message);
    }
    // Geral is filled on every render, not only while its tab is active:
    // opening the window and clicking Geral must show the details at once
    // (0.1.7 item 06).
    {
        let total = if task.total_known { size(task.total) } else { String::new() };
        let progress = if task.total_known { format!("{:.2}%", task.fraction() * 100.0) } else { String::new() };
        let details = format!("{}\r\n{}: {}\r\nInfohash: {}\r\n{}: {}\r\n{}: {} / {} ({})\r\n{}: {}\r\n{}",
            task.name, ui_text("Destino"), job.destination.display(), job.info_hash.as_deref().unwrap_or_default(),
            ui_text("Estado"), status(task), ui_text("Baixado"), size(task.downloaded()), total, progress,
            ui_text("Enviado"), job.uploaded_bytes.map(size).unwrap_or_default(), job.last_text.lines().next().unwrap_or_default());
        set_text(item(h, 723), &details);
    }
    match tab {
        1 => {
            let rows = job.trackers.iter().map(|address| vec![mask_tracker_address(address), ui_text("Indisponível").to_owned()]).collect::<Vec<_>>();
            torrent_detail_rows(item(h, 724), &rows);
        }
        2 => {
            let rows = job.live.as_ref().filter(|_| task.status == Status::Running).map(|live| live.connected_peers.iter().map(|peer| vec![
                peer.address.to_string(), peer.client.clone().unwrap_or_default(), peer.connection.clone().unwrap_or_default(), peer.state.clone(),
                size(peer.downloaded), size(peer.uploaded), peer.checked_pieces.to_string(),
            ]).collect::<Vec<_>>()).unwrap_or_default();
            torrent_detail_rows(item(h, 725), &rows);
        }
        4 => {
            torrent_render_history(h, id, &job.history);
        }
        _ => {}
    }
    enable(
        h,
        707,
        prepared,
    );
    enable(
        h,
        714,
        job.worker.is_some() && torrent_start_selection(job, task.status, (*APP).waiting_for_slot.contains(&id)).is_some(),
    );
    let limits_changed = get_text(item(h, 710)).trim().parse::<u32>().ok() != Some(job.down / 1024)
        || get_text(item(h, 712)).trim().parse::<u32>().ok() != Some(job.up / 1024)
        || get_text(item(h, 729)).trim().parse::<u32>().ok() != Some(job.peers);
    enable(h, 713, prepared && job.worker.is_some() && limits_changed);
    enable(
        h,
        715,
        matches!(task.status, Status::Running | Status::Queued),
    );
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

#[cfg(test)]
#[test]
fn torrent_speed_history_retains_session_and_recent_real_samples() {
    let mut history = TorrentSpeedHistory::new();
    assert!(history.samples.is_empty());
    for i in 0..=TORRENT_SPEED_SAMPLES {
        history.record(&crate::torrent::LiveTransfer {
            sampled_at: history.origin + std::time::Duration::from_millis(i as u64 * 500),
            download_bps: i as u64, upload_bps: 0, seeds: 2, peers: 5, connected_peers: Vec::new(),
        });
    }
    assert_eq!(history.samples.len(), TORRENT_SPEED_SAMPLES * 3 / 4 + 1);
    assert_eq!(history.samples.front().unwrap().1, 0);
    assert_eq!(history.samples[1].1, 2);
    assert_eq!(history.samples[history.samples.len() - 2].1, TORRENT_SPEED_SAMPLES as u64 - 1);
    assert_eq!(history.samples.back().unwrap().1, TORRENT_SPEED_SAMPLES as u64);
    assert_eq!(torrent_rate(1048576), "1,00 MiB/s");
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

#[cfg(test)]
#[test]
fn delete_torrent_files_only_removes_listed_files() {
    let root = std::env::temp_dir().join(format!("flowdm-item04-{}", std::process::id()));
    let dest = root.join("dest");
    std::fs::create_dir_all(dest.join("sub")).unwrap();
    let source = "magnet:?xt=urn:btih:0000000000000000000000000000000000000000";
    crate::torrent::write_resume_marker(&dest, source).unwrap();
    std::fs::write(dest.join("a.iso"), b"a").unwrap();
    std::fs::write(dest.join("sub/b.txt"), b"b").unwrap();
    std::fs::write(dest.join("keep.txt"), b"k").unwrap();
    std::fs::write(root.join("outside.txt"), b"o").unwrap();
    let files = vec![
        crate::torrent::FileEntry { name: "a.iso".into(), length: 1 },
        crate::torrent::FileEntry { name: "sub/b.txt".into(), length: 1 },
        crate::torrent::FileEntry { name: "../outside.txt".into(), length: 1 },
    ];
    let result = delete_torrent_files(&dest, source, &files);
    assert!(result.is_err(), "escaping path must be refused");
    assert!(!dest.join("a.iso").exists());
    assert!(!dest.join("sub").exists(), "emptied folder pruned");
    assert!(dest.join("keep.txt").exists(), "unlisted file kept");
    assert!(root.join("outside.txt").exists(), "outside file kept");
    assert!(dest.exists(), "folder with unlisted user data kept");
    std::fs::remove_dir_all(&root).ok();
}

#[cfg(test)]
#[test]
fn delete_torrent_removes_its_owned_destination_when_empty() {
    let root = std::env::temp_dir().join(format!("flowdm-item08-empty-{}-{}", std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    let dest = root.join("Sintel");
    std::fs::create_dir_all(&dest).unwrap();
    let source = "magnet:?xt=urn:btih:0000000000000000000000000000000000000000";
    crate::torrent::write_resume_marker(&dest, source).unwrap();
    std::fs::write(dest.join("Sintel.mp4"), b"owned torrent file").unwrap();
    let files = vec![crate::torrent::FileEntry { name: "Sintel.mp4".into(), length: 18 }];
    delete_torrent_files(&dest, source, &files).unwrap();
    assert!(!dest.exists(), "owned folder should be removed after becoming empty");
    assert!(root.exists(), "parent folder is not part of the task destination");
    std::fs::remove_dir_all(&root).ok();
}

#[cfg(test)]
#[test]
fn delete_torrent_preserves_unlisted_user_files_and_folder() {
    let root = std::env::temp_dir().join(format!("flowdm-item08-preserve-{}-{}", std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    let dest = root.join("Sintel");
    std::fs::create_dir_all(&dest).unwrap();
    let source = "magnet:?xt=urn:btih:0000000000000000000000000000000000000000";
    crate::torrent::write_resume_marker(&dest, source).unwrap();
    std::fs::write(dest.join("Sintel.mp4"), b"owned torrent file").unwrap();
    std::fs::write(dest.join("user.txt"), b"user data").unwrap();
    let files = vec![crate::torrent::FileEntry { name: "Sintel.mp4".into(), length: 18 }];
    delete_torrent_files(&dest, source, &files).unwrap();
    assert!(dest.is_dir());
    assert_eq!(std::fs::read(dest.join("user.txt")).unwrap(), b"user data");
    assert!(!dest.join("Sintel.mp4").exists());
    std::fs::remove_dir_all(&root).ok();
}

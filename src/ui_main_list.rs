unsafe fn cell(l: Hwnd, row: usize, col: usize, text: &str, insert: bool) {
    if !insert {
        let mut buffer = vec![0u16; text.encode_utf16().count() + 2];
        let mut current: LvItem = zeroed();
        current.sub = col as i32;
        current.text = buffer.as_mut_ptr();
        current.text_max = buffer.len() as i32;
        let count = SendMessageW(l, 0x1073, row, &mut current as *mut _ as isize);
        if count >= 0 && String::from_utf16_lossy(&buffer[..count as usize]) == text {
            return;
        }
    }
    let mut t = wide(text);
    let mut it: LvItem = zeroed();
    it.mask = 1;
    it.item = row as i32;
    it.sub = col as i32;
    it.text = t.as_mut_ptr();
    SendMessageW(
        l,
        if insert { 0x104d } else { 0x1074 },
        if insert { 0 } else { row },
        &it as *const _ as isize,
    );
}
unsafe fn tree_node(text: &str, parent: Handle, param: isize) -> Handle {
    let mut s = wide(text);
    let mut ins: TvInsert = zeroed();
    ins.parent = parent;
    ins.after = (-65534isize) as Handle;
    ins.item.mask = 1 | 4 | 2 | 32;
    ins.item.image = match param {
        -1 => 0,
        -2 => 7,
        -3 => 8,
        -4 => 9,
        0 => 9,
        n if (1..=6).contains(&n) => n as i32,
        _ => 9,
    };
    ins.item.selected_image = ins.item.image;
    ins.item.text = s.as_mut_ptr();
    ins.item.param = param;
    SendMessageW((*APP).tree, 0x1132, 0, &ins as *const _ as isize) as Handle
}
unsafe fn update_main_sort_indicator() {
    if (*APP).list.is_null() {
        return;
    }
    let header = SendMessageW((*APP).list, 0x101f, 0, 0) as Hwnd; // LVM_GETHEADER
    if header.is_null() {
        return;
    }
    for column in 0..12 {
        let mut entry: HeaderItemW = zeroed();
        entry.mask = 0x0004; // HDI_FORMAT
        if SendMessageW(header, 0x120b, column, &mut entry as *mut _ as isize) == 0 {
            continue;
        }
        entry.format &= !(0x0200 | 0x0400); // Clear HDF_SORTDOWN and HDF_SORTUP.
        if (*APP)
            .header_sort
            .is_some_and(|sort| main_header_sort_for_column(column as i32) == Some(sort))
        {
            entry.format |= if (*APP).header_sort_descending {
                0x0200
            } else {
                0x0400
            };
        }
        entry.mask = 0x0004;
        SendMessageW(header, 0x120c, column, &entry as *const _ as isize); // HDM_SETITEMW
    }
}
unsafe fn rebuild_list() {
    (*APP).updating = true;
    SendMessageW((*APP).list, 0xb, 0, 0);
    SendMessageW((*APP).list, 0x1009, 0, 0);
    let cat = (*APP).category;
    (*APP).visible = (*APP)
        .downloads
        .iter()
        .enumerate()
        .filter(|(_, d)| {
            cat == -1
                || (cat >= 0 && d.category == cat as usize)
                || (cat == -2 && d.status != Status::Complete)
                || (cat == -3 && d.status == Status::Complete)
        })
        .map(|(i, _)| i)
        .collect();
    let mode = (*APP).sort_mode;
    let downloads = &(*APP).downloads;
    if let Some(header_sort) = (*APP).header_sort {
        let descending = (*APP).header_sort_descending;
        (*APP).visible.sort_by(|a, b| {
            compare_header_downloads(&downloads[*a], &downloads[*b], header_sort, descending)
        });
    } else {
        (*APP).visible.sort_by(|a, b| {
            let da = &downloads[*a];
            let db = &downloads[*b];
            match mode {
                0 => da.id.cmp(&db.id),
                1 => da.name.to_lowercase().cmp(&db.name.to_lowercase()),
                2 => da.total.cmp(&db.total),
                3 => da
                    .list_fraction()
                    .partial_cmp(&db.list_fraction())
                    .unwrap_or(std::cmp::Ordering::Equal),
                4 => {
                    let ra = da.list_remaining().unwrap_or(u64::MAX);
                    let rb = db.list_remaining().unwrap_or(u64::MAX);
                    ra.cmp(&rb)
                }
                5 => db.list_rate().cmp(&da.list_rate()),
                6 => da
                    .description
                    .to_lowercase()
                    .cmp(&db.description.to_lowercase()),
                7 => da
                    .destination
                    .to_lowercase()
                    .cmp(&db.destination.to_lowercase()),
                8 | 9 => da.url.to_lowercase().cmp(&db.url.to_lowercase()),
                _ => da.id.cmp(&db.id),
            }
        });
    }
    let indices = (*APP).visible.clone();
    for (row, idx) in indices.iter().enumerate() {
        cell(
            (*APP).list,
            row,
            0,
            &(&(*APP).downloads)[*idx].name.clone(),
            true,
        );
    }
    update_list();
    update_main_sort_indicator();
    let preserve_multiple = (*APP).selected_ids.len() > 1
        && (&(*APP).downloads)
            .get((*APP).selection)
            .is_some_and(|d| (*APP).selected_ids.contains(&d.id));
    for (row, &idx) in (*APP).visible.iter().enumerate() {
        let id = (&(*APP).downloads)[idx].id;
        if if preserve_multiple {
            (*APP).selected_ids.contains(&id)
        } else {
            idx == (*APP).selection
        } {
            let mut it: LvItem = zeroed();
            it.state = if idx == (*APP).selection { 3 } else { 2 };
            it.state_mask = 3;
            SendMessageW((*APP).list, 0x102b, row, &it as *const _ as isize);
        }
    }
    SendMessageW((*APP).list, 0xb, 1, 0);
    InvalidateRect((*APP).list, null(), 1);
    (*APP).updating = false;
    sync_main_selection();
}
fn transfer_local_timestamp() -> String {
    let mut now: WinSystemTime = unsafe { zeroed() };
    unsafe { GetLocalTime(&mut now) };
    format!(
        "{:02}/{:02}/{:04} {:02}:{:02}:{:02}",
        now.day, now.month, now.year, now.hour, now.minute, now.second
    )
}
fn record_transfer_start(d: &mut Download) {
    let now = transfer_local_timestamp();
    if d.started_at.is_empty() {
        d.started_at = now.clone();
    }
    d.last_attempt_at = now;
}

fn cancelled_row_cells(d: &Download, language: u8) -> (String, String, String) {
    debug_assert_eq!(d.status, Status::Cancelled);
    (
        tr(language, "cancelled").into(),
        String::new(),
        String::new(),
    )
}

pub(crate) fn list_progress_value(d: &Download, language: u8) -> Option<String> {
    if d.status == Status::Cancelled {
        return Some(tr(language, "cancelled").into());
    }
    if d.status == Status::Complete {
        return Some(completed_status_label(d, language).into());
    }
    // A torrent row remains in the list while its worker acknowledges stop.
    // Do not render its last byte count during that short removal window.
    if d.status == Status::Stopping && torrent_source(&d.url) {
        return None;
    }
    (d.total_known && d.total > 0 && d.status != Status::Queued).then(|| {
        let pct = format!("{}%", decimal(d.list_fraction() * 100.0, 2));
        if d.status == Status::Paused {
            format!("{} ({})", pct, ui_text("Pausado"))
        } else {
            pct
        }
    })
}

fn completed_status_label(d: &Download, language: u8) -> &'static str {
    if d.real && !torrent_source(&d.url) && !Path::new(&d.destination).is_file() {
        tr(language, "Arquivo excluído")
    } else {
        tr(language, "complete")
    }
}

unsafe fn update_list() {
    for (row, idx) in (*APP).visible.clone().iter().enumerate() {
        let d = (&(*APP).downloads)[*idx].clone();
        let cancelled_cells =
            (d.status == Status::Cancelled).then(|| cancelled_row_cells(&d, (*APP).language));
        let display_rate = d.list_rate();
        let rate = if let Some((_, _, rate)) = &cancelled_cells {
            rate.clone()
        } else if display_rate > 0 {
            crate::model::rate_text(display_rate)
        } else {
            String::new()
        };
        let remaining = if let Some((_, remaining, _)) = &cancelled_cells {
            remaining.clone()
        } else {
            match d.list_remaining() {
                Some(seconds) if seconds >= 3600 => {
                    format!("{} h {} min", seconds / 3600, (seconds % 3600) / 60)
                }
                Some(seconds) if seconds >= 60 => {
                    format!("{} min {} s", seconds / 60, seconds % 60)
                }
                Some(seconds) => format!("{} s", seconds),
                None => String::new(),
            }
        };
        let queue_name = (*APP).queue_plan.queue_name(d.id);
        let queue_name = localized_queue_name((*APP).language, queue_name);
        let vals = [
            d.name.clone(),
            queue_name.into(),
            if d.total_known {
                size(d.total)
            } else {
                tr((*APP).language, "unknown").into()
            },
            if let Some((progress, _, _)) = &cancelled_cells {
                progress.clone()
            } else {
                list_progress_value(&d, (*APP).language).unwrap_or_else(|| status(&d))
            },
            remaining,
            rate,
            d.last_attempt_at.clone(),
            d.description.clone(),
            d.started_at.clone(),
            d.destination.clone(),
            d.reference.clone(),
            String::new(), // A página de origem ainda não é fornecida pela integração do navegador.
        ];
        for (col, v) in vals.iter().enumerate() {
            cell((*APP).list, row, col, v, false);
        }
    }
}
unsafe fn rebuild_category_tree() {
    if (*APP).tree.is_null() {
        return;
    }
    SendMessageW((*APP).tree, 0x1101, 0, (-65536isize) as isize);
    let root = tree_node(
        tr((*APP).language, "all_downloads"),
        (-65536isize) as Handle,
        -1,
    );
    tree_node(category_text(0), root, 0);
    for i in 1..CATS.len() {
        tree_node(category_text(i), root, i as isize);
    }
    SendMessageW((*APP).tree, 0x1102, 2, root as isize);
    tree_node(
        tr((*APP).language, "incomplete"),
        (-65536isize) as Handle,
        -2,
    );
    tree_node(
        tr((*APP).language, "completed"),
        (-65536isize) as Handle,
        -3,
    );
    tree_node(
        tr((*APP).language, "tasks_category"),
        (-65536isize) as Handle,
        -4,
    );
}
unsafe fn create_main() {
    let main_title = format!(
        "{} v{}",
        help_text(
            (*APP).language,
            "FlowDM — gerenciador de downloads",
            "FlowDM — download manager"
        ),
        env!("CARGO_PKG_VERSION")
    );
    let h = window(&main_title, 1160, 720, null_mut(), true);
    (*APP).main = h;
    make_menu();
    for (i, s) in TOOLS.iter().enumerate() {
        let slot = if i == 0 { 0 } else { i + 1 };
        button(h, s, 100 + i as i32, [8 + slot as i32 * 82, 4, 80, 66]);
    }
    button(h, "Magnet", 150, [90, 4, 80, 66]);
    button(h, "GitHub", 111, [992, 4, 80, 66]);
    button(h, "▼", 113, [746, 4, 12, 66]);
    button(h, "▼", 114, [828, 4, 12, 66]);
    button(
        h,
        tr((*APP).language, "support_toolbar"),
        112,
        [1074, 4, 80, 66],
    );
    init_toolbar_tooltips();
    label(h, "Categorias", 10, [12, 79, 160, 22]);
    (*APP).tree = ctrl(
        h,
        "SysTreeView32",
        "",
        11,
        0x00800000 | TABSTOP | 1 | 2 | 4 | 0x20,
        [8, 103, 206, 560],
    );
    category_icons::install((*APP).tree, sc(h, 16));
    rebuild_category_tree();
    (*APP).list = list_create(
        h,
        12,
        [224, 78, 928, 600],
        headings(),
        &DEFAULT_COLUMN_WIDTHS,
    );
    // A faixa inferior permanece como acabamento visual, sem texto tecnico.
    // Empty filler column so the header row ends in the theme color.
    {
        let mut col: LvColumn = zeroed();
        col.mask = 6;
        col.width = sc(h, 4000);
        let mut t = wide("");
        col.text = t.as_mut_ptr();
        SendMessageW((*APP).list, 0x1061, 12, &col as *const _ as isize);
    }
    apply_columns();
    apply_language_ui();
    layout_main();
    rebuild_list();
    update_controls();
    theme();
    fit_at_dpi(h, 1160, 720, MAIN_STYLE, true, dpi(h));
    layout_main();
    apply_toolbar_size();
    SetTimer(h, 1, 50, null_mut());
}
#[repr(C)]
struct MainWindowPlacement {
    length: u32,
    flags: u32,
    show_cmd: u32,
    min_position: Point,
    max_position: Point,
    normal_position: Rect,
}

#[link(name = "user32")]
extern "system" {
    fn GetWindowPlacement(h: Hwnd, placement: *mut MainWindowPlacement) -> i32;
    fn SetWindowPlacement(h: Hwnd, placement: *const MainWindowPlacement) -> i32;
    fn SetLayeredWindowAttributes(h: Hwnd, key: u32, alpha: u8, flags: u32) -> i32;
}
#[link(name = "dwmapi")]
extern "system" {
    fn DwmFlush() -> i32;
}

#[derive(Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct SavedMainWindow {
    normal: [i32; 4],
    maximized: bool,
}
impl SavedMainWindow {
    fn from_placement(p: &MainWindowPlacement) -> Option<Self> {
        let r = p.normal_position;
        let width = i64::from(r.right) - i64::from(r.left);
        let height = i64::from(r.bottom) - i64::from(r.top);
        if !(1..=32768).contains(&width) || !(1..=32768).contains(&height) {
            return None;
        }
        Some(Self {
            normal: [r.left, r.top, r.right, r.bottom],
            maximized: p.show_cmd == 3 || (p.show_cmd == 2 && p.flags & 2 != 0),
        })
    }
    fn placement(&self) -> MainWindowPlacement {
        let [left, top, right, bottom] = self.normal;
        MainWindowPlacement {
            length: size_of::<MainWindowPlacement>() as u32,
            flags: 0,
            show_cmd: if self.maximized { 3 } else { 1 },
            min_position: Point::default(),
            max_position: Point::default(),
            normal_position: Rect {
                left,
                top,
                right,
                bottom,
            },
        }
    }
}
#[cfg(test)]
mod main_window_placement_tests {
    use super::*;

    #[test]
    fn window_placement_roundtrips_normal_and_maximized() {
        for maximized in [false, true] {
            let saved = SavedMainWindow {
                normal: [-900, 70, 300, 790],
                maximized,
            };
            let native = saved.placement();
            assert_eq!(native.show_cmd, if maximized { 3 } else { 1 });
            let encoded = serde_json::to_vec(&saved).unwrap();
            let decoded: SavedMainWindow = serde_json::from_slice(&encoded).unwrap();
            assert_eq!(SavedMainWindow::from_placement(&native), Some(decoded));
        }
    }

    #[test]
    fn minimized_from_maximized_keeps_restore_rectangle() {
        let mut native = SavedMainWindow {
            normal: [100, 50, 1300, 800],
            maximized: true,
        }
        .placement();
        native.show_cmd = 2;
        native.flags = 2;
        let saved = SavedMainWindow::from_placement(&native).unwrap();
        assert!(saved.maximized);
        assert_eq!(saved.normal, [100, 50, 1300, 800]);
        native.flags = 0;
        assert!(!SavedMainWindow::from_placement(&native).unwrap().maximized);
        native.normal_position.right = native.normal_position.left;
        assert!(SavedMainWindow::from_placement(&native).is_none());
    }
}
unsafe fn save_main_window() {
    let h = (*APP).main;
    if !(*APP).main_presented || IsWindowVisible(h) == 0 {
        return;
    }
    let mut placement: MainWindowPlacement = zeroed();
    placement.length = size_of::<MainWindowPlacement>() as u32;
    if GetWindowPlacement(h, &mut placement) == 0 {
        return;
    }
    if let Some(saved) = SavedMainWindow::from_placement(&placement) {
        let path = (*APP).persistence_dir.join("main-window.json");
        if let Ok(bytes) = serde_json::to_vec(&saved) {
            let temporary = path.with_extension("tmp");
            if std::fs::write(&temporary, bytes).is_ok() {
                let _ = publish_replacement(&temporary, &path);
            }
        }
    }
}
unsafe fn show_main_initial() {
    let h = (*APP).main;
    // The window remains fully transparent to the compositor until all
    // visible children have been laid out and painted synchronously.
    let style = GetWindowLongPtrW(h, -20);
    SetWindowLongPtrW(h, -20, style | 0x80000); // WS_EX_LAYERED
    let transparent = SetLayeredWindowAttributes(h, 0, 0, 2) != 0;
    let saved = std::fs::read((*APP).persistence_dir.join("main-window.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<SavedMainWindow>(&bytes).ok())
        .filter(|saved| SavedMainWindow::from_placement(&saved.placement()).is_some());
    let restored = saved
        .as_ref()
        .is_some_and(|saved| SetWindowPlacement(h, &saved.placement()) != 0);
    if !restored {
        ShowWindow(h, 5);
    }
    layout_main();
    apply_toolbar_size();
    repaint_options(h);
    DwmFlush();
    if transparent {
        SetLayeredWindowAttributes(h, 0, 255, 2);
        DwmFlush();
    }
    // Do not replace the composited surface immediately after revealing it:
    // clearing WS_EX_LAYERED would invalidate the first painted frame.
    if !transparent {
        SetWindowLongPtrW(h, -20, style);
    }
    (*APP).main_presented = true;
}
unsafe fn layout_main() {
    let h = (*APP).main;
    if h.is_null() {
        return;
    }
    let (w, height) = client(h);
    (*APP).split = (*APP).split.clamp(160, (w - 400).max(160));
    let s = if (*APP).categories_visible {
        (*APP).split
    } else {
        0
    };
    show(h, 10, (*APP).categories_visible);
    show(h, 11, (*APP).categories_visible);
    if (*APP).categories_visible {
        place(h, 10, [12, 79, s - 22, 22]);
        place(h, 11, [8, 103, s - 14, height - 132]);
    }
    let list_x = s + 6;
    place(
        h,
        12,
        [
            list_x,
            78,
            w - s - 15,
            (height - 83 - MAIN_FOOTER_HEIGHT).max(1),
        ],
    );
}
unsafe fn selected_downloads() -> Vec<Download> {
    let mut result = Vec::new();
    let list = (*APP).list;
    if list.is_null() {
        return result;
    }
    let mut row = SendMessageW(list, 0x100c, usize::MAX, 2);
    while row >= 0 {
        if let Some(d) = (&(*APP).visible)
            .get(row as usize)
            .and_then(|&idx| (&(*APP).downloads).get(idx))
        {
            result.push(d.clone());
        }
        row = SendMessageW(list, 0x100c, row as usize, 2);
    }
    result
}

unsafe fn sync_main_selection() {
    let selected = selected_downloads();
    (*APP).selected_ids = selected.iter().map(|d| d.id).collect();
    (*APP).selection = selected
        .first()
        .and_then(|d| (*APP).downloads.iter().position(|item| item.id == d.id))
        .unwrap_or(usize::MAX);
}

fn can_resume_download(d: &Download) -> bool {
    matches!(
        d.status,
        Status::Paused | Status::Queued | Status::Cancelled | Status::Error
    )
}

fn batch_action_ids(selected: &[Download], resume: bool) -> Vec<u64> {
    selected
        .iter()
        .filter(|d| {
            selected.len() == 1
                || if resume {
                    can_resume_download(d)
                } else {
                    can_stop_download(d)
                }
        })
        .map(|d| d.id)
        .collect()
}

#[cfg(test)]
mod batch_selection_tests {
    use super::*;

    #[test]
    fn mixed_batch_actions_keep_only_eligible_selected_tasks() {
        let mut http = Download::demo();
        http.id = 10;
        http.real = true;
        http.url = "https://example.invalid/test.bin".into();
        http.status = Status::Running;
        let mut torrent = http.clone();
        torrent.id = 20;
        torrent.url = "magnet:?xt=urn:btih:0123456789012345678901234567890123456789".into();
        torrent.status = Status::Queued;
        let mut paused = http.clone();
        paused.id = 30;
        paused.status = Status::Paused;
        let mut complete = http.clone();
        complete.id = 40;
        complete.status = Status::Complete;
        let tasks = [http, torrent, paused, complete];
        assert_eq!(batch_action_ids(&tasks, false), vec![10, 20]);
        assert_eq!(batch_action_ids(&tasks, true), vec![20, 30]);
        assert_eq!(batch_action_ids(&tasks[3..], true), vec![40]);
        assert!(batch_action_ids(&[], true).is_empty());
    }
}

unsafe fn selected() -> Option<Download> {
    if (*APP).list.is_null() {
        return None;
    }
    let row = SendMessageW((*APP).list, 0x100c, usize::MAX, 2);
    if row < 0 {
        return None;
    }
    let index = *(&(*APP).visible).get(row as usize)?;
    (&(*APP).downloads).get(index).cloned()
}
unsafe fn progress_selected() -> Option<Download> {
    (&(*APP).downloads).get((*APP).active).cloned()
}

// Destination suggestions are kept per confirmation window.
unsafe fn status(d: &Download) -> String {
    match d.status {
        Status::Running => {
            if d.total_known {
                format!("{}%", decimal(d.fraction() * 100.0, 2))
            } else {
                tr((*APP).language, "receiving").into()
            }
        }
        Status::Paused => tr((*APP).language, "paused").into(),
        Status::Queued => tr((*APP).language, "queued").into(),
        Status::Complete => completed_status_label(d, (*APP).language).into(),
        Status::Cancelled => tr((*APP).language, "cancelled").into(),
        Status::Stopping => {
            if (*APP).language == 0 {
                ui_text("Waiting for operation to finish...").into()
            } else {
                ui_text("Aguardando término da operação...").into()
            }
        }
        Status::Error => {
            if d.error == "Arquivo concluído não encontrado no destino salvo."
                || d.error.contains("não foi encontrado no destino salvo")
                || d.error.contains("was not found at its saved destination")
            {
                if (*APP).language == 0 {
                    ui_text("Arquivo não encontrado ou excluído").into()
                } else {
                    ui_text("Arquivo não encontrado ou excluído").into()
                }
            } else {
                if (*APP).language == 0 {
                    ui_text("Error — open details").into()
                } else {
                    ui_text("Erro — abrir detalhes").into()
                }
            }
        }
    }
}

// Operational queue management and scheduler for the independent FluxoDM copy.
// Included by ui.rs; real HTTP/HTTPS and torrent tasks share the queues.
use crate::queues::{self, LocalMinute, QueuePlan};
use std::collections::HashSet;

#[repr(C)]
struct WindowsLocalTime {
    year: u16,
    month: u16,
    weekday: u16,
    day: u16,
    hour: u16,
    minute: u16,
    second: u16,
    millis: u16,
}
fn local_minute() -> LocalMinute {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetLocalTime(out: *mut WindowsLocalTime);
    }
    let mut t = WindowsLocalTime {
        year: 0,
        month: 0,
        weekday: 0,
        day: 0,
        hour: 0,
        minute: 0,
        second: 0,
        millis: 0,
    };
    unsafe {
        GetLocalTime(&mut t);
    }
    LocalMinute {
        stamp: t.year as u64 * 100000000
            + t.month as u64 * 1000000
            + t.day as u64 * 10000
            + t.hour as u64 * 100
            + t.minute as u64,
        weekday: t.weekday as u8,
        minute: t.hour * 60 + t.minute,
    }
}
unsafe fn queue_load() {
    let mut plan = match queues::read_plan(&(*APP).persistence_dir) {
        Ok(p) => p,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => QueuePlan::new(&default_folder()),
        Err(e) => {
            (*APP).queue_blocked = true;
            (*APP).queue_error = Some(e.to_string());
            QueuePlan::new(&default_folder())
        }
    };
    // A damaged HTTP history must not cause us to rewrite otherwise valid
    // queue assignments with an empty task list. Same for a damaged
    // torrent index: its tasks may be missing from the list, and
    // reconcile would drop their queue assignments on the next save.
    if (*APP).persistence_blocked || (*APP).torrent_blocked {
        (*APP).queue_blocked = true;
    }
    if !(*APP).queue_blocked {
        for q in &mut plan.queues {
            q.active = q.start_on_launch;
        }
    }
    // Migrate the old 0.0.6 preview defaults (all categories pointed to
    // Downloads) only when that original default is still in use.
    // Explicitly configured alternative paths are never overwritten.
    let mut upgraded_paths = false;
    if !(*APP).queue_blocked {
        let downloads = default_folder();
        let base = downloads.to_string_lossy().into_owned();
        for index in 1..queues::CATEGORY_FOLDER_NAMES.len() {
            let suggested = queues::category_default_folder(&downloads, index);
            // Category directories are created only when a transfer starts.
            if plan.category_dirs[index] == base {
                plan.category_dirs[index] = suggested.to_string_lossy().into_owned();
                upgraded_paths = true;
            }
        }
    }
    let startup_resumed = if (*APP).queue_blocked {
        false
    } else {
        let quota_available = (*APP).volume_quota.status().is_ok_and(|status| !status.full);
        // Torrents without file selection never auto-start.
        plan.prepare_startup_with(&mut (*APP).downloads, quota_available, |d| {
            torrent_can_dispatch(d)
        })
    };
    let reconciled = if (*APP).queue_blocked {
        false
    } else {
        plan.reconcile(&(*APP).downloads)
    };
    (*APP).remembered_paths = plan.category_dirs.clone();
    (*APP).queue_plan = plan;
    (*APP).queue_dirty = reconciled || upgraded_paths;
    if startup_resumed {
        (*APP).persistence_dirty = true;
        (*APP).torrent_dirty = true;
    }
}
unsafe fn queue_save() -> std::io::Result<()> {
    if (*APP).queue_blocked {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            ui_text("Arquivo anterior de filas inválido: gravação bloqueada para preservá-lo."),
        ));
    }
    (*APP).queue_plan.reconcile(&(*APP).downloads);
    queues::write_plan(&(*APP).persistence_dir, &(*APP).queue_plan)?;
    (*APP).queue_dirty = false;
    Ok(())
}
unsafe fn queue_running(queue_id: u64) -> usize {
    let busy = torrent_busy_ids();
    (*APP)
        .downloads
        .iter()
        .filter(|d| {
            d.real
                && (*APP).queue_plan.queue_for(d.id) == queue_id
                && (matches!(d.status, Status::Running | Status::Stopping)
                    || busy.contains(&d.id))
        })
        .count()
}
unsafe fn queue_slot_available(download_id: u64) -> bool {
    (*APP)
        .queue_plan
        .slot_available_with_busy(download_id, &(*APP).downloads, &torrent_busy_ids())
}
unsafe fn queue_start(queue_id: u64) {
    if (*APP).closing {
        return;
    }
    let (started, tasks) = if let Some(q) = (*APP).queue_plan.get_mut(queue_id) {
        let started = !q.active;
        q.active = true;
        (*APP).queue_dirty = true;
        (started, q.order.clone())
    } else {
        return;
    };
    if started {
        play_sound_event(2);
    }
    // Starting a queue must preserve individual manual pauses.
    let quota_available = (*APP).volume_quota.status().is_ok_and(|status| !status.full);
    for d in &mut (*APP).downloads {
        if d.real
            && tasks.contains(&d.id)
            && torrent_can_dispatch(d)
            && QueuePlan::auto_resume_allowed(d, quota_available)
        {
            d.status = Status::Queued;
            (*APP).persistence_dirty = true;
            (*APP).torrent_dirty = true;
        }
    }
    (*APP)
        .last_queue_start
        .insert(queue_id, local_minute().stamp);
    queue_dispatch();
    queue_ui_update_status();
}
unsafe fn queue_stop(queue_id: u64) {
    // Parar fila must not be bypassed by slot promotion: tasks of
    // this queue stop waiting and only return via Iniciar fila or
    // schedule.
    (*APP)
        .waiting_for_slot
        .retain(|id| (*APP).queue_plan.queue_for(*id) != queue_id);
    let stopped = if let Some(q) = (*APP).queue_plan.get_mut(queue_id) {
        let stopped = q.active;
        q.active = false;
        (*APP).queue_dirty = true;
        stopped
    } else {
        false
    };
    if stopped {
        play_sound_event(3);
    }
    (*APP)
        .last_queue_stop
        .insert(queue_id, local_minute().stamp);
    let busy = torrent_busy_ids();
    let ids: Vec<_> = (*APP)
        .downloads
        .iter()
        .enumerate()
        .filter(|(_, d)| {
            d.real
                && (d.status == Status::Running || busy.contains(&d.id))
                && (*APP).queue_plan.queue_for(d.id) == queue_id
        })
        .map(|(idx, d)| (idx, d.id))
        .collect();
    for (idx, id) in ids {
        (*APP).requeue_after_stop.insert(id);
        stop_real_with_reason(idx, false, PauseReason::Shutdown);
    }
    queue_ui_update_status();
}
unsafe fn queue_dispatch() {
    if (*APP).closing || (*APP).queue_blocked {
        return;
    }
    // Drop waiting marks of tasks that no longer exist or left Queued
    // by another path (manual pause clears its own mark as well).
    let waiting: std::collections::HashSet<u64> = (*APP)
        .waiting_for_slot
        .iter()
        .copied()
        .filter(|id| {
            (*APP)
                .downloads
                .iter()
                .any(|d| d.id == *id && d.real && d.status == Status::Queued)
        })
        .collect();
    (*APP).waiting_for_slot = waiting.clone();
    let jobs = (*APP).queue_plan.dispatch_candidates_with(
        &(*APP).downloads,
        &torrent_busy_ids(),
        &waiting,
        |d| torrent_can_dispatch(d),
    );
    for id in jobs {
        let Some(idx) = (*APP)
            .downloads
            .iter()
            .position(|d| d.id == id && d.real && d.status == Status::Queued)
        else {
            continue;
        };
        if torrent_source(&(&(*APP).downloads)[idx].url) {
            torrent_begin_transfer(id);
        } else {
            start_real(idx);
        }
    }
}
unsafe fn queue_tick() {
    if (*APP).closing {
        return;
    }
    let now = local_minute();
    let events: Vec<_> = (*APP)
        .queue_plan
        .queues
        .iter()
        .map(|q| (q.id, queues::schedule_due(q, now)))
        .collect();
    for (id, (_, stop)) in &events {
        if *stop && (*APP).last_queue_stop.get(id) != Some(&now.stamp) {
            queue_stop(*id);
        }
    }
    for (id, (start, _)) in &events {
        if *start && (*APP).last_queue_start.get(id) != Some(&now.stamp) {
            queue_start(*id);
        }
    }
    quota_resume_tick();
    queue_dispatch();
}
unsafe fn quota_resume_tick() {
    let Ok(status) = (*APP).volume_quota.status() else { return; };
    if status.full { return; }
    let ids = (*APP).quota_paused.iter().copied().collect::<Vec<_>>();
    for id in ids {
        let Some(idx) = (*APP).downloads.iter().position(|d| d.id == id) else {
            (*APP).quota_paused.remove(&id);
            let _ = (*APP).volume_quota.clear_paused(id);
            continue;
        };
        let d = &mut (&mut (*APP).downloads)[idx];
        if d.status == Status::Paused && d.pause_reason == PauseReason::Quota {
            let queue_id = (*APP).queue_plan.queue_for(id);
            if (*APP).volume_quota.was_manually_started(id) {
                start_real(idx);
            } else if (*APP).queue_plan.get(queue_id).is_some_and(|q| q.active) {
                d.status = Status::Queued;
                (*APP).persistence_dirty = true;
            } else if queue_id == 0 {
                start_real(idx);
            }
        } else if d.pause_reason != PauseReason::Quota || matches!(d.status, Status::Cancelled | Status::Complete | Status::Error) {
            (*APP).quota_paused.remove(&id);
            let _ = (*APP).volume_quota.clear_paused(id);
        }
    }
}
unsafe fn queue_ui_update_status() {
    let h = (*APP).scheduler;
    if h.is_null() {
        return;
    }
    let id = (*APP).scheduler_selected;
    let info = if let Some(q) = (*APP).queue_plan.get(id) {
        ui_format("Fila {}: {} | {} ativo(s) | limite {} | {} pendente(s)", &[format!("{}", localized_queue_name(active_language(), &q.name)), format!("{}", if q.active { tr(active_language(), "start") } else { tr(active_language(), "stop") }), format!("{}", queue_running(id)), format!("{}", q.concurrency), format!("{}", q.order
                .iter()
                .filter(|&&task| (*APP)
                    .downloads
                    .iter()
                    .any(|d| d.id == task && d.status == Status::Queued))
                .count())])
    } else {
        String::new()
    };
    set_text(item(h, 630), &info);
    let active = (*APP).queue_plan.get(id).is_some_and(|q| q.active);
    let queue_page = (*APP).scheduler_page != 2;
    enable(h, 608, queue_page && !active);
    enable(h, 609, queue_page && active);
    enable(h, 605, queue_page && id > 2);
}
unsafe fn queue_title(q: &queues::Queue) -> String {
    match q.id {
        1 => ui_text("Fila Principal de Download").to_owned(),
        2 => ui_text("Fila de Sincronização").to_owned(),
        _ => q.name.clone(),
    }
}

unsafe fn scheduler_show_page(h: Hwnd) {
    let page = (*APP).scheduler_page;
    let sync = (*APP).scheduler_selected == 2;
    for id in [610, 611, 612, 613, 614, 615, 616, 617, 618, 619, 620, 621, 6103, 6104, 6105, 6106, 6107, 6108, 6109, 6110, 6111, 6112, 6113, 6114, 6115, 6116, 6117] {
        show(h, id, page == 0);
    }
    for id in [603, 626, 627, 628, 635, 6118, 6119, 6120] {
        show(h, id, page == 1);
    }
    for id in [6105, 6106, 6107] {
        show(h, id, page == 0 && !sync);
    }
    for id in 6122..=6127 {
        show(h, id, page == 0 && sync);
    }
    for id in [602, 622, 623, 624, 632, 634, 637, 638, 639, 640] {
        show(h, id, false);
    }
    show(h, 633, page != 2);
    for id in [5408, 5409, 5410, 5411, 5412, 5413, 5416, 5417] {
        show(h, id, page == 2);
    }
    show(h, 6100, page != 2);
    show(h, 6101, page != 2);
    set_text(item(h, 6100), if page == 0 { "• Agendar" } else { "Agendar" });
    set_text(item(h, 6101), if page == 1 { "• Arquivos na lista da fila" } else { "Arquivos na lista da fila" });
    let title = if page == 2 { "Limites e configurações de filas".to_owned() } else {
        (*APP).queue_plan.get((*APP).scheduler_selected).map(|q| queue_title(q)).unwrap_or_default()
    };
    set_text(item(h, 633), &title);
    queue_ui_update_status();
    InvalidateRect(h, null(), 1);
}

unsafe fn scheduler_update_dependencies(h: Hwnd) {
    let start = check(h, 611);
    let sync = (*APP).scheduler_selected == 2;
    enable(h, 612, start);
    enable(h, 614, check(h, 613));
    enable(h, 6105, start && !sync);
    // Both radios stay enabled so the user can switch; disabling the
    // unselected one also made its label unreadable in dark theme.
    enable(h, 6103, true);
    enable(h, 6104, true);
    InvalidateRect(item(h, 6103), null(), 1);
    InvalidateRect(item(h, 6104), null(), 1);
    let once = start && !sync && check(h, 6105);
    let weekly = start && (sync || check(h, 6106));
    enable(h, 6106, start && !sync);
    enable(h, 6107, once);
    for id in 615..=621 { enable(h, id, weekly); }
    enable(h, 6122, start && sync);
    let repeat = start && sync && check(h, 6122);
    for id in 6123..=6126 {
        enable(h, id, repeat);
    }
    enable(h, 6127, start && sync);
    enable(h, 6108, true);
    enable(h, 6109, check(h, 6108));
    enable(h, 6110, true);
    enable(h, 6111, check(h, 6110));
    enable(h, 6112, check(h, 6110));
    enable(h, 6113, true);
    enable(h, 6114, true);
    enable(h, 6115, true);
    enable(h, 6116, check(h, 6115));
    enable(h, 6117, check(h, 6115));
}

unsafe fn queue_ui_list(selected: u64, selected_task: Option<u64>) {
    let h = (*APP).scheduler;
    if h.is_null() {
        return;
    }
    let lb = item(h, 601);
    SendMessageW(lb, 0x184, 0, 0);
    let mut queue_index = 0;
    for (index, q) in (*APP).queue_plan.queues.iter().enumerate() {
        let text = queue_title(q);
        SendMessageW(lb, 0x180, 0, wide(&text).as_ptr() as isize);
        if q.id == selected {
            queue_index = index;
        }
    }
    SendMessageW(lb, 0x180, 0, wide("Limites de download").as_ptr() as isize);
    if (*APP).scheduler_page == 2 { queue_index = (*APP).queue_plan.queues.len(); }
    SendMessageW(lb, 0x186, queue_index, 0);
    let tasks = item(h, 626);
    SendMessageW(tasks, 0x1009, 0, 0);
    if let Some(q) = (*APP).queue_plan.get(selected) {
        for (idx, id) in q.order.iter().enumerate() {
            if let Some(d) = (*APP).downloads.iter().find(|d| d.id == *id) {
                cell(tasks, idx, 0, &d.name, true);
                cell(tasks, idx, 1, &if d.total_known { size(d.total) } else { "—".into() }, false);
                let progress = if d.status == Status::Cancelled {
                    tr((*APP).language, "cancelled").into()
                } else if d.total_known {
                    format!("{}%", decimal(d.fraction() * 100.0, 2))
                } else {
                    "—".into()
                };
                cell(tasks, idx, 2, &progress, false);
                let remaining = if let Some(seconds) = d.list_remaining() {
                    format!("{} s", seconds)
                } else {
                    String::new()
                };
                cell(tasks, idx, 3, &remaining, false);
            } else {
                cell(tasks, idx, 0, &format!("Tarefa #{id}"), true);
            }
        }
        let task_index = selected_task
            .and_then(|id| q.order.iter().position(|&x| x == id))
            .unwrap_or(0);
        if !q.order.is_empty() {
            let mut state: LvItem = zeroed();
            state.state_mask = 2;
            state.state = 2;
            SendMessageW(tasks, 0x102b, task_index, &state as *const _ as isize);
        }
        enable(h, 627, task_index > 0 && !q.order.is_empty());
        enable(h, 628, task_index + 1 < q.order.len());
    }
    queue_ui_update_status();
}
unsafe fn queue_ui_show_fields() {
    let h = (*APP).scheduler;
    if h.is_null() {
        return;
    }
    let id = (*APP).scheduler_selected;
    let Some(q) = (*APP).queue_plan.get(id) else {
        return;
    };
    (*APP).scheduler_loading = true;
    set_text(item(h, 602), &q.name);
    set_text(item(h, 603), &q.concurrency.to_string());
    set_check(h, 610, q.start_on_launch);
    set_check(h, 611, q.scheduled_start.is_some());
    set_text(item(h, 612), &queues::format_time(q.scheduled_start.or(Some(23 * 60))));
    set_check(h, 613, q.scheduled_stop.is_some());
    set_text(item(h, 614), &queues::format_time(q.scheduled_stop.or(Some(7 * 60 + 30))));
    for day in 0..7 {
        set_check(h, 615 + day, q.weekdays & (1 << day) != 0);
    }
    set_text(
        item(h, 622),
        &(*APP).queue_plan.global_concurrency.to_string(),
    );
    set_text(
        item(h, 624),
        &(*APP).queue_plan.category_dirs[(*APP).scheduler_category],
    );
    let defaults = item(h, 632);
    SendMessageW(defaults, 0x14b, 0, 0);
    for q in &(*APP).queue_plan.queues {
        SendMessageW(defaults, 0x143, 0, wide(localized_queue_name(active_language(), &q.name)).as_ptr() as isize);
    }
    let index = (*APP)
        .queue_plan
        .queues
        .iter()
        .position(|q| q.id == (*APP).queue_plan.default_queue)
        .unwrap_or(0);
    SendMessageW(defaults, 0x14e, index, 0);
    set_check(h, 6103, id != 2);
    set_check(h, 6104, id == 2);
    scheduler_update_dependencies(h);
    (*APP).scheduler_loading = false;
    enable(h, 606, false);
    queue_ui_list(id, None);
    scheduler_show_page(h);
}
unsafe fn queue_ui_error(message: &str) {
    MessageBoxW(
        (*APP).scheduler,
        wide(message).as_ptr(),
        wide(ui_text("FlowDM — filas")).as_ptr(),
        0x30,
    );
}

unsafe fn open_queue_name_dialog() {
    if !(*APP).queue_name_window.is_null() {
        present_window((*APP).queue_name_window);
        return;
    }
    let owner = if (*APP).queue_context_target.is_some() { (*APP).main } else { (*APP).scheduler };
    let h = window("Entre com o nome da fila", 330, 190, owner, false);
    (*APP).queue_name_window = h;
    label(h, "Entre com um nome para a nova fila que será mostrada na lista de filas", 645, [16, 14, 292, 44]);
    edit(h, &format!("Fila #{}", (*APP).queue_plan.next_queue_id), 646, [16, 66, 292, 30]);
    button(h, "OK", 647, [72, 112, 82, 30]);
    button(h, "Cancelar", 648, [170, 112, 92, 30]);
    theme();
    ShowWindow(h, 5);
    present_window(h);
}

unsafe fn create_named_queue(h: Hwnd) {
    let name = get_text(item(h, 646)).trim().to_owned();
    if name.is_empty() {
        queue_ui_error("Informe um nome para a fila.");
        return;
    }
    let target = (*APP).queue_context_target;
    if target.is_none() && !queue_ui_apply() { return; }
    if target.is_some_and(|id| !context_queue_eligible(id)) { close_window(h); return; }
    if name.len() > 96 || name.chars().any(char::is_control) { queue_ui_error(ui_text("Nome de fila inválido.")); return; }
    if let Some(new_id) = (*APP).queue_plan.add_queue(&name) {
        (*APP).scheduler_selected = new_id;
        (*APP).scheduler_page = 0;
        (*APP).queue_dirty = true;
        if let Some(id) = target { (*APP).queue_plan.assign(id, new_id); }
        close_window((*APP).queue_name_window);
        rebuild_list();
        queue_ui_show_fields();
    } else {
        queue_ui_error(ui_text("Limite de 8 filas atingido."));
    }
}
unsafe fn queue_name_dialog_commands(id: i32) {
    match id {
        647 => create_named_queue((*APP).queue_name_window),
        648 => close_window((*APP).queue_name_window),
        _ => {}
    }
}
unsafe fn queue_ui_apply() -> bool {
    let h = (*APP).scheduler;
    if h.is_null() {
        return true;
    }
    if (*APP).scheduler_page == 2 { return save_download_limits(h); }
    let name = get_text(item(h, 602)).trim().to_string();
    let concurrency = queues::parse_limit(&get_text(item(h, 603)));
    let global = queues::parse_limit(&get_text(item(h, 622)));
    let start = if check(h, 611) {
        queues::parse_time(&get_text(item(h, 612)))
    } else {
        Some(u16::MAX)
    };
    let stop = if check(h, 613) {
        queues::parse_time(&get_text(item(h, 614)))
    } else {
        Some(u16::MAX)
    };
    let category_folder = get_text(item(h, 624)).trim().to_string();
    let default_idx = SendMessageW(item(h, 632), 0x147, 0, 0);
    let Some(default_queue) = (&(*APP).queue_plan.queues)
        .get(default_idx.max(0) as usize)
        .map(|q| q.id)
    else {
        queue_ui_error(ui_text("Selecione a fila padrão."));
        return false;
    };
    if name.is_empty()
        || concurrency.is_none()
        || global.is_none()
        || start.is_none()
        || stop.is_none()
        || !std::path::Path::new(&category_folder).is_absolute()
        || !available_folder(std::path::Path::new(&category_folder))
    {
        queue_ui_error(ui_text("Revise o nome, os limites (1 a 16), os horários HH:MM e a pasta da categoria. A pasta deve existir."));
        return false;
    }
    let mut plan = (*APP).queue_plan.clone();
    let Some(q) = plan.get_mut((*APP).scheduler_selected) else {
        return false;
    };
    q.name = name;
    q.concurrency = concurrency.unwrap();
    q.start_on_launch = check(h, 610);
    q.scheduled_start = (start.unwrap() != u16::MAX).then_some(start.unwrap());
    q.scheduled_stop = (stop.unwrap() != u16::MAX).then_some(stop.unwrap());
    q.weekdays = (0..7).fold(0u8, |mask, day| {
        mask | if check(h, 615 + day) { 1 << day } else { 0 }
    });
    plan.global_concurrency = global.unwrap();
    plan.default_queue = default_queue;
    plan.category_dirs[(*APP).scheduler_category] = category_folder;
    if let Err(e) = plan.validate() {
        queue_ui_error(&e.to_string());
        return false;
    }
    (*APP).queue_plan = plan;
    (*APP).remembered_paths = (*APP).queue_plan.category_dirs.clone();
    (*APP).queue_dirty = true;
    true
}
unsafe fn queue_ui_commands(id: i32, code: u32) -> bool {
    let h = (*APP).scheduler;
    if h.is_null() {
        return false;
    }
    if id == 601 && code == 1 {
        let index = SendMessageW(item(h, 601), 0x188, 0, 0);
        let new_id = (&(*APP).queue_plan.queues)
            .get(index.max(0) as usize)
            .map(|q| q.id);
        if index == (*APP).queue_plan.queues.len() as isize {
            if queue_ui_apply() {
                (*APP).scheduler_page = 2;
                scheduler_show_page(h);
            } else { queue_ui_list((*APP).scheduler_selected, None); }
        } else if let Some(new_id) = new_id {
            if queue_ui_apply() {
                (*APP).scheduler_selected = new_id;
                if (*APP).scheduler_page == 2 { (*APP).scheduler_page = 0; }
                queue_ui_show_fields();
            } else {
                queue_ui_list((*APP).scheduler_selected, None);
            }
        }
        return true;
    }
    if id == 623 && code == 1 {
        let index = SendMessageW(item(h, 623), 0x147, 0, 0);
        if queue_ui_apply() {
            (*APP).scheduler_category = index.clamp(0, 6) as usize;
            set_text(
                item(h, 624),
                &(*APP).queue_plan.category_dirs[(*APP).scheduler_category],
            );
        } else {
            SendMessageW(item(h, 623), 0x14e, (*APP).scheduler_category, 0);
        }
        return true;
    }
    match id {
        6100 | 6101 => {
            (*APP).scheduler_page = (id - 6100) as usize;
            scheduler_show_page(h);
        }
        610 | 611 | 613 | 6105 | 6106 | 6108 | 6110 | 6115 | 615..=621 | 602 | 603 | 612 | 614 | 622 | 624 | 632 => {
            scheduler_update_dependencies(h);
            if !(*APP).scheduler_loading && id != 6105 && id != 6106 && (code == 0 || code == 0x300 || code == 1) { enable(h, 606, true); }
        }
        6107 | 6109 | 6111 => enable(h, 606, true),
        6122 => scheduler_update_dependencies(h),
        5408 | 5412 if code == 0 => {
            update_download_limit_controls(h);
            enable(h, 606, true);
        }
        5410 | 5416 if code == 0x300 => enable(h, 606, true),
        604 => open_queue_name_dialog(),
        605 => {
            if queue_ui_apply() {
                let id = (*APP).scheduler_selected;
                if id == 1 {
                    queue_ui_error(ui_text("A fila Principal não pode ser excluída."));
                } else {
                    queue_stop(id);
                    if (*APP).queue_plan.delete_queue(id) {
                        (*APP).scheduler_selected = 1;
                        (*APP).queue_dirty = true;
                        queue_ui_show_fields();
                    }
                }
            }
        }
        606 => {
            if queue_ui_apply() {
                if let Err(e) = queue_save() {
                    queue_ui_error(&ui_format("Não foi possível salvar as filas: {e}", &[format!("{}", e)]));
                } else {
                    queue_ui_show_fields();
                }
            }
        }
        607 => {
            if queue_ui_apply() {
                if let Err(e) = queue_save() {
                    queue_ui_error(&ui_format("Não foi possível salvar: {e}", &[format!("{}", e)]));
                } else {
                    close_window(h);
                }
            }
        }
        608 => {
            if queue_ui_apply() {
                queue_start((*APP).scheduler_selected);
                queue_ui_list((*APP).scheduler_selected, None);
            }
        }
        609 => {
            if queue_ui_apply() {
                queue_stop((*APP).scheduler_selected);
                queue_ui_list((*APP).scheduler_selected, None);
            }
        }
        627 | 628 => {
            if queue_ui_apply() {
                let idx = SendMessageW(item(h, 626), 0x100c, usize::MAX, 2);
                if idx >= 0 {
                    let selected = (*APP)
                        .queue_plan
                        .get((*APP).scheduler_selected)
                        .and_then(|q| q.order.get(idx as usize))
                        .copied();
                    if let Some(task) = selected {
                        if (*APP)
                            .queue_plan
                            .reorder((*APP).scheduler_selected, task, id == 627)
                        {
                            (*APP).queue_dirty = true;
                            queue_ui_list((*APP).scheduler_selected, Some(task));
                        }
                    }
                }
            }
        }
        629 => {
            if queue_ui_apply() {
                if let Some(d) = selected() {
                    if !d.real
                        || matches!(d.status, Status::Running | Status::Stopping)
                        || torrent_busy_ids().contains(&d.id)
                    {
                        queue_ui_error(ui_text("Selecione na lista principal um download que não esteja em execução."));
                    } else if (*APP).queue_plan.assign(d.id, (*APP).scheduler_selected) {
                        (*APP).queue_dirty = true;
                        update_list();
                        queue_ui_list((*APP).scheduler_selected, Some(d.id));
                    }
                } else {
                    queue_ui_error(ui_text("Selecione um download na lista principal."));
                }
            }
        }
        _ => return false,
    }
    true
}
unsafe fn open_queue_scheduler() {
    if !(*APP).scheduler.is_null() {
        ShowWindow((*APP).scheduler, 5);
        present_window((*APP).scheduler);
        return;
    }
    let h = window(ui_text("Agendar"), 790, 560, (*APP).main, false);
    (*APP).scheduler = h;
    (*APP).scheduler_selected = (*APP).queue_plan.default_queue;
    (*APP).scheduler_category = 0;
    (*APP).scheduler_page = 0;
    (*APP).scheduler_loading = true;
    label(h, ui_text("Tarefas"), 600, [18, 19, 200, 25]);
    set_control_font_weight(h, 600, 12, 700);
    let queue_list = ctrl(h, "LISTBOX", "", 601, 0x00800000 | TABSTOP | 1 | 0x10 | 0x40, [18, 51, 200, 464]);
    // Owner-drawn fixed rows still store Unicode strings (LBS_HASSTRINGS).
    // LB_SETITEMHEIGHT makes room for the folder icon and the scaled font.
    SendMessageW(queue_list, 0x1a0, 0, sc(h, 20) as isize);
    button(h, ui_text("Nova tarefa"), 604, [18, 527, 96, 27]);
    button(h, ui_text("Apagar"), 605, [122, 527, 96, 27]);

    label(h, "", 633, [350, 12, 418, 24]);
    set_control_font_weight(h, 633, 12, 700);
    button(h, "Agendar", 6100, [242, 38, 94, 26]);
    button(h, "Arquivos na lista da fila", 6101, [340, 38, 224, 26]);

    radio(h, "Baixando a primeira vez", 6103, [250, 76, 240, 23], true);
    radio(h, "Sincronização periódica", 6104, [510, 76, 240, 23], false);
    checkbox(h, "Iniciar o download quando iniciar o FlowDM", 610, [250, 112, 510, 24]);
    checkbox(h, "Iniciar downloads às", 611, [250, 150, 195, 24]);
    edit(h, "23:00", 612, [452, 148, 108, 27]);
    radio(h, "Uma vez", 6105, [260, 190, 112, 24], true);
    ctrl(h, "SysDateTimePick32", "", 6107, TABSTOP | 0x2 | 0x80, [380, 188, 300, 27]);
    radio(h, "Toda semana", 6106, [260, 226, 118, 24], false);
    checkbox(h, "Iniciar todos novamente", 6122, [250, 190, 192, 24]);
    ctrl(h, "EDIT", "2", 6123, TABSTOP | 0x00800000 | 0x80 | 0x2000, [447, 188, 40, 27]);
    label(h, "horas", 6124, [494, 190, 50, 24]);
    ctrl(h, "EDIT", "0", 6125, TABSTOP | 0x00800000 | 0x80 | 0x2000, [552, 188, 40, 27]);
    label(h, "minutos", 6126, [601, 190, 78, 24]);
    label(h, "Diariamente", 6127, [260, 245, 118, 24]);
    set_check(h, 6106, true);
    enable(h, 6105, false);
    enable(h, 6106, false);
    enable(h, 6107, false);
    let days = ["Domingo", "Segunda-feira", "Terça-feira", "Quarta-feira", "Quinta-feira", "Sexta-feira", "Sábado"];
    for (i, day) in days.iter().enumerate() {
        let col = i / 3;
        let row = i % 3;
        checkbox(h, day, 615 + i as i32, [382 + col as i32 * 128, 226 + row as i32 * 22, 128, 22]);
    }
    checkbox(h, "Parar download às", 613, [250, 306, 195, 24]);
    edit(h, "07:30", 614, [452, 304, 108, 27]);
    checkbox(h, "Tentativas por arquivo em caso de falha:", 6108, [250, 340, 410, 24]);
    edit(h, "10", 6109, [660, 337, 65, 27]);
    checkbox(h, "Abrir o seguinte arquivo ao concluir:", 6110, [250, 378, 508, 24]);
    edit(h, "", 6111, [250, 404, 456, 27]);
    button(h, "...", 6112, [714, 404, 40, 27]);
    checkbox(h, "Desconectar o modem quando terminar", 6113, [250, 438, 500, 22]);
    checkbox(h, "Sair do FlowDM quando terminar", 6114, [250, 460, 500, 22]);
    checkbox(h, "Desligar o computador quando terminar", 6115, [250, 482, 380, 22]);
    let power = ctrl(h, "COMBOBOX", "", 6116, TABSTOP | 0x200003, [640, 480, 114, 90]);
    SendMessageW(power, 0x143, 0, wide("Desligar").as_ptr() as isize);
    SendMessageW(power, 0x14e, 0, 0);
    checkbox(h, "Forçar o término dos processos", 6117, [274, 505, 400, 22]);
    for id in [6103, 6104, 6105, 6107, 6108, 6109, 6110, 6111, 6112, 6113, 6114, 6115, 6116, 6117] {
        enable(h, id, false);
    }
    set_check(h, 6103, true);
    set_check(h, 6106, true);

    label(h, "Baixar", 635, [282, 84, 60, 24]);
    let count = ctrl(h, "EDIT", "2", 603, TABSTOP | 0x00800000 | 0x80 | 0x2000, [345, 80, 36, 27]);
    // Native up/down control, bound to the editable queue concurrency field.
    let count_arrows = ctrl(h, "msctls_updown32", "", 6120, 0x0002 | 0x0020, [381, 80, 17, 27]);
    SendMessageW(count_arrows, 0x469, count as usize, 0); // UDM_SETBUDDY
    SendMessageW(count_arrows, 0x46f, 1, 16); // UDM_SETRANGE32
    label(h, "arquivo(s) ao mesmo tempo", 6118, [409, 84, 320, 24]);
    list_create(h, 626, [244, 120, 520, 342],
        &["Nome de arquivo", "Tamanho", "Progresso", "Tempo restante"], &[242, 83, 81, 110]);
    button(h, "↓", 628, [248, 480, 33, 27]);
    button(h, "↑", 627, [288, 480, 33, 27]);
    button(h, "×", 6119, [328, 480, 33, 27]);
    enable(h, 6119, false);

    checkbox(h, ui_text("Limites de download"), 5408, [265, 36, 310, 26]);
    label(h, ui_text("Tamanho máximo"), 5409, [323, 78, 112, 24]);
    edit(h, "200", 5410, [438, 74, 48, 27]);
    label(h, "MB", 5411, [497, 78, 52, 24]);
    label(h, "a cada", 5413, [387, 114, 48, 24]);
    edit(h, "5", 5416, [438, 110, 48, 27]);
    label(h, "horas", 5417, [497, 114, 70, 24]);
    checkbox(h, ui_text("Avisar antes de parar os downloads"), 5412, [265, 152, 430, 26]);
    load_download_limits(h);
    update_download_limit_controls(h);
    label(h, "Nome da fila selecionada", 634, [250, 85, 208, 24]);
    edit(h, "", 602, [468, 82, 292, 27]);
    label(h, "Máximo simultâneo global", 637, [250, 130, 250, 24]);
    edit(h, "3", 622, [510, 126, 64, 27]);
    label(h, "Fila padrão", 638, [250, 174, 200, 24]);
    ctrl(h, "COMBOBOX", "", 632, TABSTOP | 0x200003, [468, 170, 292, 180]);
    label(h, "Pastas por categoria", 639, [250, 225, 510, 25]);
    let cats = ctrl(h, "COMBOBOX", "", 623, TABSTOP | 0x200003, [250, 260, 180, 180]);
    for i in 0..CATS.len() {
        SendMessageW(cats, 0x143, 0, wide(category_text(i)).as_ptr() as isize);
    }
    SendMessageW(cats, 0x14e, 0, 0);
    edit(h, "", 624, [250, 300, 510, 28]);
    label(h, "A pasta precisa existir. Alterar a pasta não move os arquivos antigos.", 640, [250, 338, 510, 42]);
    label(h, "", 630, [242, 510, 522, 18]);
    show(h, 630, false);
    button(h, "Iniciar agora", 608, [242, 527, 92, 27]);
    button(h, "Parar", 609, [342, 527, 80, 27]);
    button(h, "Ajuda", 6121, [430, 527, 80, 27]);
    button(h, "Aplicar", 606, [518, 527, 94, 27]);
    button(h, "Fechar", 607, [620, 527, 144, 27]);
    enable(h, 6121, false);
    queue_ui_show_fields();
    theme();
    ShowWindow(h, 5);
    present_window(h);
}

// Operational queue management and scheduler for the independent FluxoDM copy.
// Included by ui.rs; only real HTTP/HTTPS tasks participate.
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
    // queue assignments with an empty task list.
    if (*APP).persistence_blocked {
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
            if let Err(e) = std::fs::create_dir_all(&suggested) {
                eprintln!(
                    "FluxoDM: não foi possível criar pasta padrão {}: {}",
                    suggested.display(),
                    e
                );
                continue;
            }
            if plan.category_dirs[index] == base {
                plan.category_dirs[index] = suggested.to_string_lossy().into_owned();
                upgraded_paths = true;
            }
        }
    }
    let reconciled = if (*APP).queue_blocked {
        false
    } else {
        plan.reconcile(&(*APP).downloads)
    };
    (*APP).remembered_paths = plan.category_dirs.clone();
    (*APP).queue_plan = plan;
    (*APP).queue_dirty = reconciled || upgraded_paths;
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
    (*APP)
        .downloads
        .iter()
        .filter(|d| {
            d.real && !crate::torrent::is_torrent_source(&d.url)
                && (*APP).queue_plan.queue_for(d.id) == queue_id
                && matches!(d.status, Status::Running | Status::Stopping)
        })
        .count()
}
unsafe fn queue_running_total() -> usize {
    (*APP)
        .downloads
        .iter()
        .filter(|d| d.real && !crate::torrent::is_torrent_source(&d.url) && matches!(d.status, Status::Running | Status::Stopping))
        .count()
}
unsafe fn queue_slot_available(download_id: u64) -> bool {
    let id = (*APP).queue_plan.queue_for(download_id);
    let Some(queue) = (*APP).queue_plan.get(id) else {
        return false;
    };
    queue_running_total() < (*APP).queue_plan.global_concurrency as usize
        && queue_running(id) < queue.concurrency as usize
}
unsafe fn queue_start(queue_id: u64) {
    if (*APP).closing {
        return;
    }
    let tasks = if let Some(q) = (*APP).queue_plan.get_mut(queue_id) {
        q.active = true;
        (*APP).queue_dirty = true;
        q.order.clone()
    } else {
        return;
    };
    // An explicit or scheduled "Iniciar fila" also resumes paused tasks.
    // Failed tasks are never restarted automatically.
    for d in &mut (*APP).downloads {
        if d.real && !crate::torrent::is_torrent_source(&d.url) && tasks.contains(&d.id) && d.status == Status::Paused {
            d.status = Status::Queued;
            (*APP).persistence_dirty = true;
        }
    }
    (*APP)
        .last_queue_start
        .insert(queue_id, local_minute().stamp);
    queue_dispatch();
    queue_ui_update_status();
}
unsafe fn queue_stop(queue_id: u64) {
    if let Some(q) = (*APP).queue_plan.get_mut(queue_id) {
        q.active = false;
        (*APP).queue_dirty = true;
    }
    (*APP)
        .last_queue_stop
        .insert(queue_id, local_minute().stamp);
    let ids: Vec<_> = (*APP)
        .downloads
        .iter()
        .enumerate()
        .filter(|(_, d)| {
            d.real && !crate::torrent::is_torrent_source(&d.url) && d.status == Status::Running && (*APP).queue_plan.queue_for(d.id) == queue_id
        })
        .map(|(idx, d)| (idx, d.id))
        .collect();
    for (idx, id) in ids {
        (*APP).requeue_after_stop.insert(id);
        stop_real(idx, false);
    }
    queue_ui_update_status();
}
unsafe fn queue_dispatch() {
    if (*APP).closing || (*APP).queue_blocked {
        return;
    }
    let jobs: Vec<_> = (*APP)
        .queue_plan
        .queues
        .iter()
        .filter(|q| q.active)
        .flat_map(|q| q.order.iter().copied())
        .collect();
    for id in jobs {
        if !queue_slot_available(id) {
            continue;
        }
        let Some(idx) = (*APP)
            .downloads
            .iter()
            .position(|d| d.id == id && d.real && !crate::torrent::is_torrent_source(&d.url) && d.status == Status::Queued)
        else {
            continue;
        };
        start_real(idx);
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
    queue_dispatch();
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
        let text = format!(
            "{}{} ({})",
            localized_queue_name(active_language(), &q.name),
            if q.active { " [ON]" } else { "" },
            q.order.len()
        );
        SendMessageW(lb, 0x180, 0, wide(&text).as_ptr() as isize);
        if q.id == selected {
            queue_index = index;
        }
    }
    SendMessageW(lb, 0x186, queue_index, 0);
    let tasks = item(h, 626);
    SendMessageW(tasks, 0x184, 0, 0);
    if let Some(q) = (*APP).queue_plan.get(selected) {
        for (idx, id) in q.order.iter().enumerate() {
            let text = if let Some(d) = (*APP).downloads.iter().find(|d| d.id == *id) {
                format!("{:02}. {} — {}", idx + 1, d.name, status(d))
            } else {
                ui_format("{:02}. Tarefa #{}", &[format!("{:02}", idx + 1), format!("{}", id)])
            };
            SendMessageW(tasks, 0x180, 0, wide(&text).as_ptr() as isize);
        }
        let task_index = selected_task
            .and_then(|id| q.order.iter().position(|&x| x == id))
            .unwrap_or(0);
        if !q.order.is_empty() {
            SendMessageW(tasks, 0x186, task_index, 0);
        }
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
    set_text(item(h, 602), &q.name);
    set_text(item(h, 603), &q.concurrency.to_string());
    set_check(h, 610, q.start_on_launch);
    set_check(h, 611, q.scheduled_start.is_some());
    set_text(item(h, 612), &queues::format_time(q.scheduled_start));
    set_check(h, 613, q.scheduled_stop.is_some());
    set_text(item(h, 614), &queues::format_time(q.scheduled_stop));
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
    queue_ui_list(id, None);
}
unsafe fn queue_ui_error(message: &str) {
    MessageBoxW(
        (*APP).scheduler,
        wide(message).as_ptr(),
        wide(ui_text("FluxoDM — filas")).as_ptr(),
        0x30,
    );
}
unsafe fn queue_ui_apply() -> bool {
    let h = (*APP).scheduler;
    if h.is_null() {
        return true;
    }
    let name = get_text(item(h, 602)).trim().to_string();
    let concurrency = get_text(item(h, 603)).trim().parse::<u8>().ok();
    let global = get_text(item(h, 622)).trim().parse::<u8>().ok();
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
        || !std::path::Path::new(&category_folder).is_dir()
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
        if let Some(new_id) = new_id {
            if queue_ui_apply() {
                (*APP).scheduler_selected = new_id;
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
        604 => {
            if queue_ui_apply() {
                if let Some(new_id) = (*APP)
                    .queue_plan
                    .add_queue(&ui_format("Fila {}", &[format!("{}", (*APP).queue_plan.next_queue_id)]))
                {
                    (*APP).scheduler_selected = new_id;
                    (*APP).queue_dirty = true;
                    queue_ui_show_fields();
                } else {
                    queue_ui_error(ui_text("Limite de 8 filas atingido."));
                }
            }
        }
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
                let idx = SendMessageW(item(h, 626), 0x188, 0, 0);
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
                    if !d.real || crate::torrent::is_torrent_source(&d.url) || matches!(d.status, Status::Running | Status::Stopping) {
                        queue_ui_error(ui_text("Selecione na lista principal um download HTTP/HTTPS que não esteja em execução."));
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
        return;
    }
    let h = window(
        ui_text("FluxoDM 0.1.1 — Filas, categorias e agendamento"),
        1010,
        690,
        (*APP).main,
        false,
    );
    (*APP).scheduler = h;
    (*APP).scheduler_selected = (*APP).queue_plan.default_queue;
    (*APP).scheduler_category = 0;
    label(h, ui_text("Filas de downloads"), 600, [18, 14, 210, 25]);
    ctrl(
        h,
        "LISTBOX",
        "",
        601,
        0x00800000 | TABSTOP | 1,
        [18, 43, 196, 333],
    );
    button(h, ui_text("Nova fila"), 604, [18, 389, 92, 31]);
    button(h, ui_text("Excluir fila"), 605, [118, 389, 96, 31]);
    label(h, ui_text("Arquivos / ordem de prioridade"), 625, [18, 430, 208, 24]);
    ctrl(
        h,
        "LISTBOX",
        "",
        626,
        0x00800000 | TABSTOP | 1,
        [18, 458, 196, 123],
    );
    button(h, ui_text("Subir"), 627, [18, 590, 92, 30]);
    button(h, ui_text("Descer"), 628, [118, 590, 96, 30]);

    label(
        h,
        ui_text("Configurações da fila selecionada"),
        633,
        [240, 15, 580, 25],
    );
    label(h, ui_text("Nome"), 634, [240, 45, 70, 24]);
    edit(h, "", 602, [307, 41, 266, 28]);
    label(h, ui_text("Simultâneos (fila)"), 635, [593, 45, 175, 24]);
    edit(h, "2", 603, [772, 41, 75, 28]);
    checkbox(
        h,
        ui_text("Iniciar esta fila automaticamente ao abrir o FluxoDM"),
        610,
        [240, 91, 590, 25],
    );
    checkbox(h, ui_text("Iniciar às (HH:MM)"), 611, [240, 133, 275, 24]);
    edit(h, "00:00", 612, [539, 131, 107, 28]);
    checkbox(h, ui_text("Parar às (HH:MM)"), 613, [240, 172, 275, 24]);
    edit(h, "00:00", 614, [539, 170, 107, 28]);
    label(
        h,
        ui_text("Dias válidos para o agendamento:"),
        636,
        [240, 210, 500, 23],
    );
    for (i, label_text) in [ui_text("Dom"), ui_text("Seg"), ui_text("Ter"), ui_text("Qua"), ui_text("Qui"), ui_text("Sex"), ui_text("Sáb")]
        .iter()
        .enumerate()
    {
        checkbox(
            h,
            label_text,
            615 + i as i32,
            [240 + i as i32 * 91, 238, 88, 24],
        );
    }
    label(h, ui_text("Máximo simultâneo global"), 637, [240, 284, 280, 24]);
    edit(h, "3", 622, [508, 281, 73, 28]);
    label(h, ui_text("Fila padrão"), 638, [599, 284, 135, 23]);
    let defaults = ctrl(
        h,
        "COMBOBOX",
        "",
        632,
        TABSTOP | 0x200003,
        [729, 280, 183, 220],
    );
    let _ = defaults;

    label(
        h,
        ui_text("Pastas por categoria (a pasta precisa existir)"),
        639,
        [240, 332, 660, 24],
    );
    let cats = ctrl(
        h,
        "COMBOBOX",
        "",
        623,
        TABSTOP | 0x200003,
        [240, 363, 210, 230],
    );
    for i in 0..CATS.len() {
        SendMessageW(cats, 0x143, 0, wide(category_text(i)).as_ptr() as isize);
    }
    SendMessageW(cats, 0x14e, 0, 0);
    edit(h, "", 624, [462, 363, 450, 29]);
    label(h,ui_text("Novos arquivos sugerem categoria pela extensão; alterar a pasta não move arquivos antigos."),640,[240,400,670,42]);
    button(
        h,
        ui_text("Mover download selecionado da lista principal para esta fila"),
        629,
        [240, 452, 605, 32],
    );
    label(h, "", 630, [240, 502, 670, 47]);
    button(h, ui_text("Salvar ajustes"), 606, [240, 588, 145, 34]);
    button(h, ui_text("Iniciar fila"), 608, [400, 588, 140, 34]);
    button(h, ui_text("Parar fila"), 609, [554, 588, 140, 34]);
    button(h, ui_text("Fechar"), 607, [765, 588, 146, 34]);
    queue_ui_show_fields();
    theme();
    ShowWindow(h, 5);
}

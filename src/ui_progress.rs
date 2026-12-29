/// Automatic progress window after an add/start request: only when the
/// download actually started. A task left "Na fila" waiting for a slot
/// (or paused/error) stays on the main window; the user can still open
/// progress explicitly (double-click, Enter, tray).
unsafe fn open_progress_if_started() {
    if selected().is_some_and(|d| matches!(d.status, Status::Running | Status::Stopping)) {
        let preferences = read_download_preferences(&(*APP).persistence_dir).unwrap_or_default();
        match preferences.progress_start {
            2 => {}
            0 => open_progress(),
            1 => {
                open_progress();
                if !(*APP).progress.is_null() {
                    ShowWindow((*APP).progress, 6);
                }
            }
            _ => {
                open_progress();
                if !(*APP).progress.is_null() {
                    download_tray_hide((*APP).progress);
                }
            }
        }
    }
}
unsafe fn open_progress() {
    if !(*APP).progress.is_null() && (*APP).active != (*APP).selection {
        close_window((*APP).progress);
    }
    (*APP).active = (*APP).selection;
    if selected().is_none() {
        return;
    }
    if let Some(d) = selected() {
        download_tray_remove_id(d.id);
    }
    if selected().is_some_and(|d| torrent_source(&d.url)) {
        torrent_show_entry(selected().unwrap().id);
        return;
    }
    if selected().unwrap().status == Status::Complete {
        open_complete();
        return;
    }
    if !(*APP).progress.is_null() {
        present_window((*APP).progress);
        return;
    }
    let h = window_with_style(
        ui_text("FlowDM — Progresso"),
        820,
        if (*APP).details { 690 } else { 375 },
        null_mut(),
        false,
        PROGRESS_STYLE,
        0x00040000, // WS_EX_APPWINDOW: normal minimize is restorable from the taskbar.
    );
    (*APP).progress = h;
    (*APP).progress_normal_details = (*APP).details;
    button(
        h,
        ui_text("Minimizar para a bandeja"),
        203,
        [596, 12, 204, 26],
    );
    for (i, s) in [
        ui_text("Progresso do download"),
        ui_text("Limitar velocidade"),
        ui_text("Opções ao concluir"),
    ]
    .iter()
    .enumerate()
    {
        button(h, s, 200 + i as i32, [20 + i as i32 * 190, 12, 190, 26]);
    }
    label(h, "", 210, [38, 49, 745, 24]);
    for (i, (name, y)) in [
        (ui_text("Estado:"), 79),
        (ui_text("Tamanho"), 112),
        (ui_text("Baixando"), 138),
        (ui_text("Velocidade"), 164),
        (ui_text("Tempo restante"), 190),
        (ui_text("Capacidade de continuar"), 216),
    ]
    .iter()
    .enumerate()
    {
        label(h, name, 211 + i as i32, [38, *y, 160, 24]);
        label(h, "", 221 + i as i32, [200, *y, 410, 24]);
    }
    label(h, ui_text("Servidor"), 227, [38, 242, 160, 24]);
    label(h, "", 228, [226, 242, 555, 24]);
    label(h, ui_text("Velocidade"), 240, [38, 60, 150, 24]);
    label(h, "", 241, [200, 60, 220, 24]);
    checkbox(h, ui_text("Limitar a velocidade"), 242, [38, 91, 360, 25]);
    label(
        h,
        ui_text("Velocidade máxima do download:"),
        243,
        [38, 120, 380, 24],
    );
    edit(h, "1024", 244, [38, 146, 100, 27]);
    label(h, ui_text("KBytes/seg"), 245, [150, 148, 160, 24]);
    checkbox(
        h,
        ui_text("Lembrar configurações de velocidade para este arquivo"),
        246,
        [38, 191, 560, 25],
    );
    button(h, ui_text("Ocultar aba"), 247, [620, 194, 160, 30]);
    label(h, "", 260, [38, 58, 730, 24]);
    checkbox(
        h,
        ui_text("Ver mensagem de download completo"),
        261,
        [38, 90, 650, 25],
    );
    set_check(h, 261, (*APP).show_complete);
    label(
        h,
        ui_text("Opções de sistema indisponíveis neste protótipo."),
        262,
        [38, 120, 740, 24],
    );
    checkbox(
        h,
        ui_text("Desconectar o modem quando terminar"),
        263,
        [38, 151, 650, 24],
    );
    checkbox(
        h,
        ui_text("Sair do FlowDM quando terminar"),
        264,
        [38, 178, 650, 24],
    );
    checkbox(
        h,
        ui_text("Desligar o computador quando terminar"),
        265,
        [38, 205, 365, 24],
    );
    let power = ctrl(
        h,
        "COMBOBOX",
        "",
        267,
        TABSTOP | 0x200003,
        [410, 204, 190, 100],
    );
    for action in ["Desligar", "Suspender", "Hibernar"] {
        SendMessageW(power, 0x143, 0, wide(ui_text(action)).as_ptr() as isize);
    }
    SendMessageW(power, 0x14e, 0, 0);
    checkbox(
        h,
        ui_text("Forçar o término dos processos"),
        268,
        [62, 235, 520, 24],
    );
    button(h, ui_text("Ocultar aba"), 266, [620, 239, 160, 30]);
    button(h, ui_text("<< Ocultar detalhes"), 230, [38, 316, 210, 34]);
    button(h, ui_text("Continuar"), 231, [510, 316, 125, 34]);
    button(h, ui_text("Cancelar"), 232, [676, 316, 106, 34]);
    label(
        h,
        ui_text("Posição de início e progresso do download por conexões"),
        233,
        [90, 362, 640, 26],
    );
    (*APP).connections = list_create(
        h,
        234,
        [20, 422, 780, 235],
        &["N.", ui_text("Baixado"), ui_text("Informações")],
        &[48, 155, 570],
    );
    for i in 0..32 {
        cell((*APP).connections, i, 0, &(i + 1).to_string(), true);
    }
    label(h, "", 235, [20, 663, 780, 22]);
    if let Some(d) = selected() {
        set_check(h, 242, d.limit.is_some());
        if let Some(l) = d.limit {
            set_text(item(h, 244), &(l / 1024).to_string());
        } else if (*APP).remember_limit {
            if let Some(l) = (*APP).remembered_limit {
                set_text(item(h, 244), &(l / 1024).to_string());
            }
        }
    }
    set_check(h, 246, (*APP).remember_limit);
    create_progress_tray_caption(h);
    tab_visibility();
    update_progress();
    theme();
    ShowWindow(h, 5);
    sync_progress_tray_caption(h);
}
unsafe fn completion_options_enable(h: Hwnd) {
    let available = !check(h, 261);
    for id in 263..=265 {
        enable(h, id, available);
    }
    let power = available && check(h, 265);
    enable(h, 267, power);
    enable(h, 268, power);
    set_text(
        item(h, 262),
        if available {
            ui_text("Ações de sistema em desenvolvimento.")
        } else {
            ui_text("Desmarque o aviso de conclusão para configurar as opções abaixo.")
        },
    );
}
fn progress_tab_control_visible(tab: usize, id: i32, show_hide_buttons: bool) -> bool {
    match id {
        210..=228 => tab == 0,
        240..=246 => tab == 1,
        247 => tab == 1 && show_hide_buttons,
        260..=265 | 267..=268 => tab == 2,
        266 => tab == 2 && show_hide_buttons,
        _ => false,
    }
}

unsafe fn tab_visibility() {
    let h = (*APP).progress;
    if h.is_null() {
        return;
    }
    let preferences = read_download_preferences(&(*APP).persistence_dir).unwrap_or_default();
    if ((*APP).tab == 1 && !preferences.progress_show_speed)
        || ((*APP).tab == 2 && !preferences.progress_show_completion)
    {
        (*APP).tab = 0;
    }
    let tab = (*APP).tab;
    for (index, visible) in [
        (0, true),
        (1, preferences.progress_show_speed),
        (2, preferences.progress_show_completion),
    ] {
        show(h, 200 + index, visible);
    }
    for id in (210..=228).chain(240..=247).chain(260..=268) {
        show(
            h,
            id,
            progress_tab_control_visible(tab, id, preferences.progress_show_hide_buttons),
        );
    }
    completion_options_enable(h);
    for id in [243, 244, 245] {
        enable(h, id, check(h, 242));
    }
    for id in [233, 234, 235] {
        show(h, id, (*APP).details);
    }
    set_text(
        item(h, 230),
        if (*APP).details {
            ui_text("<< Ocultar detalhes")
        } else {
            ui_text("Mostrar detalhes >>")
        },
    );
    if IsZoomed(h) == 0 && IsIconic(h) == 0 && (*APP).progress_normal_details != (*APP).details {
        fit_progress_normal(h);
    }
    layout_progress(h);
    InvalidateRect(h, null(), 1);
}

#[cfg(test)]
mod progress_tab_visibility_tests {
    use super::progress_tab_control_visible;

    #[test]
    fn hide_buttons_only_appear_on_their_own_tab_when_enabled() {
        for (tab, speed_hide, completion_hide) in
            [(0, false, false), (1, true, false), (2, false, true)]
        {
            assert_eq!(progress_tab_control_visible(tab, 247, true), speed_hide);
            assert_eq!(progress_tab_control_visible(tab, 266, true), completion_hide);
            assert!(!progress_tab_control_visible(tab, 247, false));
            assert!(!progress_tab_control_visible(tab, 266, false));

            for id in 210..=228 {
                assert_eq!(progress_tab_control_visible(tab, id, false), tab == 0);
            }
            for id in 240..=246 {
                assert_eq!(progress_tab_control_visible(tab, id, false), tab == 1);
            }
            for id in (260..=265).chain(267..=268) {
                assert_eq!(progress_tab_control_visible(tab, id, false), tab == 2);
            }
        }
    }
}
unsafe fn fit_progress_normal(h: Hwnd) {
    (*APP).progress_normal_details = (*APP).details;
    fit(
        h,
        820,
        if (*APP).details { 690 } else { 375 },
        PROGRESS_STYLE,
        false,
    );
}
unsafe fn progress_dimensions(h: Hwnd) -> (i32, i32) {
    let mut rect = Rect::default();
    GetClientRect(h, &mut rect);
    let scale = sc(h, 10000).max(1) as i64;
    let logical = |pixels: i32| (pixels as i64 * 10000 / scale) as i32;
    (
        logical(rect.right).max(820),
        logical(rect.bottom).max(if (*APP).details { 690 } else { 375 }),
    )
}
unsafe fn layout_progress(h: Hwnd) {
    if IsIconic(h) != 0 || item(h, 234).is_null() {
        return;
    }
    let (width, height) = progress_dimensions(h);
    let extra_width = width - 820;
    let extra_height = (height - 690).max(0);
    place(h, 203, [596 + extra_width, 12, 204, 26]);
    place(h, 210, [38, 49, 745 + extra_width, 24]);
    place(h, 228, [226, 242, 555 + extra_width, 24]);
    place(h, 247, [620 + extra_width, 194, 160, 30]);
    place(h, 260, [38, 58, 730 + extra_width, 24]);
    place(h, 266, [620 + extra_width, 239, 160, 30]);
    place(h, 231, [510 + extra_width, 316, 125, 34]);
    place(h, 232, [676 + extra_width, 316, 106, 34]);
    place(h, 234, [20, 422, 780 + extra_width, 235 + extra_height]);
    place(h, 235, [20, 663 + extra_height, 780 + extra_width, 22]);
    SendMessageW(item(h, 234), 0x101e, 2, sc(h, 570 + extra_width) as isize);
    InvalidateRect(h, null(), 1);
}
unsafe fn update_progress() {
    let h = (*APP).progress;
    if h.is_null() {
        return;
    }
    let Some(d) = progress_selected() else { return };
    let percent = if d.total_known {
        format!("{}%", decimal(d.fraction() * 100.0, 0))
    } else {
        ui_text("Recebendo").into()
    };
    set_text(
        h,
        &format!(
            "{} {}{}",
            percent,
            d.name,
            if d.real {
                ""
            } else {
                ui_text(" — DEMONSTRAÇÃO")
            }
        ),
    );
    set_text(item(h, 210), &d.url);
    let server = if d.real {
        crate::server_location::host(&d.url).map(|host| {
            use crate::server_location::Location;
            let location = match crate::server_location::lookup(&host) {
                Location::Country(code) => format!(
                    "{} ({})",
                    crate::server_location::country_name(code),
                    ui_text("estimado")
                ),
                Location::Pending => ui_text("Identificando país...").to_owned(),
                Location::Unknown => ui_text("Localização indisponível").to_owned(),
            };
            format!("{location} · {host}")
        })
    } else {
        None
    };
    let server_text = server.as_deref().unwrap_or("—");
    if get_text(item(h, 228)) != server_text {
        set_text(item(h, 228), server_text);
        let flag_rect = boxr(h, 200, 242, 26, 24);
        InvalidateRect(h, &flag_rect, 1);
    }
    let state = if d.status == Status::Error {
        d.error.clone()
    } else {
        match d.status {
            Status::Running => ui_text("Recebendo...").into(),
            Status::Paused => ui_text("Pausado").into(),
            Status::Queued => ui_text("Na fila").into(),
            Status::Complete => ui_text("Completo").into(),
            Status::Cancelled => ui_text("cancelled").into(),
            Status::Stopping => ui_text("Aguardando operação de rede parar...").into(),
            Status::Error => unreachable!(),
        }
    };
    let detail_rate = d.rate();
    let rate = if detail_rate == 0 {
        String::new()
    } else {
        crate::model::rate_text(detail_rate)
    };
    let remain = match d.list_remaining() {
        Some(seconds) if seconds >= 3600 => {
            format!("{} h {} min", seconds / 3600, (seconds % 3600) / 60)
        }
        Some(seconds) if seconds >= 60 => format!("{} min {} s", seconds / 60, seconds % 60),
        Some(seconds) => ui_format("{} seg.", &[seconds.to_string()]),
        None => String::new(),
    };
    let downloaded = if d.total_known {
        format!(
            "{} ( {} % )",
            size(d.downloaded()),
            decimal(d.fraction() * 100.0, 2)
        )
    } else {
        size(d.downloaded())
    };
    for (id, text) in [
        (221, state.clone()),
        (
            222,
            if d.total_known {
                size(d.total)
            } else {
                tr((*APP).language, "unknown").into()
            },
        ),
        (223, downloaded),
        (224, rate.clone()),
        (225, remain),
        (
            226,
            if !d.real {
                ui_text("Sim (simulado)")
            } else if !d.resume_checked {
                tr((*APP).language, "unknown")
            } else if d.resumable {
                ui_text("Sim")
            } else {
                ui_text("Não")
            }
            .into(),
        ),
        (241, rate),
        (
            260,
            ui_format("Salvar em: {}", &[format!("{}", d.destination)]),
        ),
        (235, String::new()),
    ] {
        set_text(item(h, id), &text);
    }
    set_text(
        item(h, 231),
        if d.status == Status::Running {
            ui_text("Pausar")
        } else {
            ui_text("Continuar")
        },
    );
    enable(
        h,
        231,
        !matches!(d.status, Status::Stopping | Status::Complete),
    );
    enable(
        h,
        232,
        !matches!(
            d.status,
            Status::Stopping | Status::Complete | Status::Cancelled
        ),
    );
    for i in 0..32 {
        let used = d.connection_row_used(i);
        cell(
            (*APP).connections,
            i,
            1,
            &if used {
                size(d.parts[i])
            } else {
                String::new()
            },
            false,
        );
        let details = if used && d.real {
            let length = d.segment_lengths[i];
            if length == 0 {
                state.clone()
            } else {
                let start: u64 = d.segment_lengths[..i].iter().sum();
                ui_format(
                    "Início: {} • {:.1}% • {}",
                    &[
                        format!("{}", size(start)),
                        format!("{:.1}", 100.0 * d.parts[i] as f64 / length as f64),
                        format!("{}", state),
                    ],
                )
            }
        } else if used {
            state.clone()
        } else {
            String::new()
        };
        cell((*APP).connections, i, 2, &details, false);
    }
}

unsafe fn open_find_dialog() {
    if !(*APP).find_window.is_null() {
        ShowWindow((*APP).find_window, 5);
        return;
    }
    let h = window(
        ui_text("Localizar download - FlowDM"),
        430,
        160,
        (*APP).main,
        false,
    );
    (*APP).find_window = h;
    label(
        h,
        ui_text("Localizar por nome, URL ou descrição:"),
        790,
        [18, 16, 385, 24],
    );
    edit(h, &(*APP).search_term, 791, [18, 45, 385, 30]);
    button(h, ui_text("Localizar próxima"), 800, [190, 91, 130, 32]);
    button(h, ui_text("Fechar"), 801, [330, 91, 73, 32]);
    theme();
    ShowWindow(h, 5);
}
unsafe fn find_next() {
    let term = (*APP).search_term.trim().to_lowercase();
    if term.is_empty() {
        open_find_dialog();
        return;
    }
    let count = (*APP).downloads.len();
    if count == 0 {
        return;
    }
    let start = if (*APP).selection < count {
        ((*APP).selection + 1) % count
    } else {
        0
    };
    let found = (0..count).map(|n| (start + n) % count).find(|&idx| {
        let d = &(&(*APP).downloads)[idx];
        d.name.to_lowercase().contains(&term)
            || d.url.to_lowercase().contains(&term)
            || d.description.to_lowercase().contains(&term)
    });
    if let Some(idx) = found {
        (*APP).selection = idx;
        (*APP).category = -1;
        rebuild_list();
        update_controls();
        set_text(
            item((*APP).main, 13),
            &ui_format(
                "Resultado localizado: {}",
                &[format!("{}", (&(*APP).downloads)[idx].name)],
            ),
        );
    } else {
        MessageBoxW(
            (*APP).main,
            wide(ui_text("Nenhum download correspondente foi encontrado.")).as_ptr(),
            wide(ui_text("Localizar - FlowDM")).as_ptr(),
            0x40,
        );
    }
}
unsafe fn open_speed_dialog() {
    if !(*APP).speed_window.is_null() {
        ShowWindow((*APP).speed_window, 5);
        return;
    }
    let h = window(
        ui_text("Limitador de Velocidade - FlowDM"),
        430,
        285,
        (*APP).main,
        false,
    );
    (*APP).speed_window = h;
    label(
        h,
        &ui_text("Limite global de velocidade (KiB/s):").replace("KiB/s", ui_text("KBytes/seg")),
        810,
        [18, 18, 385, 24],
    );
    edit(
        h,
        &(*APP).speed_limit_kib.to_string(),
        811,
        [18, 48, 385, 30],
    );
    label(
        h,
        ui_text("O limite total será dividido entre os downloads ativos, incluindo torrents."),
        813,
        [18, 86, 385, 38],
    );
    label(
        h,
        ui_text("Nota: alguns servidores cancelam a conexão se a velocidade estiver muito limitada. Não é recomendado usar o limitador em servidores que não suportam retomar o download."),
        816,
        [18, 126, 385, 58],
    );
    checkbox(
        h,
        ui_text("Sempre iniciar o limitador ao iniciar o FlowDM"),
        812,
        [18, 188, 385, 24],
    );
    set_check(h, 812, (*APP).speed_limiter_always_start);
    button(h, "OK", 814, [230, 224, 82, 32]);
    button(h, ui_text("Cancelar"), 815, [320, 224, 82, 32]);
    theme();
    ShowWindow(h, 5);
}

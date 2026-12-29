unsafe fn open_complete() {
    if !(*APP).complete.is_null() {
        return;
    }
    let Some(d) = progress_selected() else { return };
    let h = window(
        if d.real {
            ui_text("Download completo")
        } else {
            ui_text("Download completo — DEMONSTRAÇÃO")
        },
        640,
        320,
        (*APP).main,
        false,
    );
    (*APP).complete = h;
    (*APP).complete_download_id = Some(d.id);
    label(
        h,
        &ui_format(
            "Download completo\r\nBaixado {} ({} Bytes)",
            &[format!("{}", size(d.total)), format!("{}", d.total)],
        ),
        400,
        [65, 20, 550, 52],
    );
    label(h, ui_text("Endereço:"), 401, [20, 90, 580, 24]);
    edit(h, &d.url, 402, [20, 116, 600, 30]);
    label(
        h,
        if d.real {
            ui_text("O arquivo foi salvo como:")
        } else {
            ui_text("O arquivo foi salvo como (simulado):")
        },
        403,
        [20, 158, 600, 24],
    );
    edit(h, &d.destination, 404, [20, 184, 600, 30]);
    SendMessageW(item(h, 402), 0xcf, 1, 0);
    SendMessageW(item(h, 404), 0xcf, 1, 0);
    let completed_path = completed_local_file(&d);
    let open_with_enabled = completed_path
        .as_ref()
        .is_some_and(|path| supports_open_with(path));
    for (i, s) in [
        ui_text("Abrir"),
        ui_text("Abrir com..."),
        ui_text("Abrir pasta"),
        ui_text("Fechar"),
    ]
    .iter()
    .enumerate()
    {
        button(h, s, 410 + i as i32, [20 + i as i32 * 152, 236, 140, 32]);
        if i == 0 {
            enable(h, 410 + i as i32, completed_path.is_some());
        } else if i == 2 {
            enable(h, 412, open_folder_available(&d));
        } else if i == 1 {
            enable(h, 411, open_with_enabled);
        }
    }
    checkbox(
        h,
        ui_text("Não mostrar esta mensagem na próxima vez"),
        414,
        [20, 284, 600, 24],
    );
    theme();
    ShowWindow(h, 5);
}

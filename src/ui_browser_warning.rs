

unsafe fn open_browser_cancel_warning(parent: Hwnd) {
    if (*APP).cancel_warning.is_null() {
        let h = window(ui_text("Cancelando um download"), 650, 270, parent, false);
        (*APP).cancel_warning = h;
        (*APP).cancel_warning_parent = parent;
        let url = get_text(item(parent, 301));
        let host = crate::browser_rules::host_for_url(&url).unwrap_or_default();
        let pattern = crate::browser_rules::similar_pattern(&url).unwrap_or_default();
        label(h, ui_text("Você cancelou um download iniciado automaticamente."), 1820, [20, 16, 600, 28]);
        label(h, ui_text("Você pode impedir novas capturas deste site ou de links semelhantes:"), 1821, [20, 50, 600, 28]);
        checkbox(h, &ui_format("Não iniciar downloads automaticamente deste site: {0}", &[host]), 1822, [24, 88, 590, 28]);
        checkbox(h, &ui_format("Não iniciar downloads de endereços semelhantes: {0}", &[pattern]), 1823, [24, 124, 590, 42]);
        checkbox(h, ui_text("Não mostrar esta mensagem novamente"), 1824, [24, 174, 590, 28]);
        button(h, "OK", 1825, [325, 214, 135, 34]);
        button(h, ui_text("Cancelar"), 1826, [475, 214, 135, 34]);
        EnableWindow(parent, 0);
        theme();
        ShowWindow(h, 5);
        SetFocus(item(h, 1826));
    } else {
        present_window((*APP).cancel_warning);
    }
}
unsafe fn finish_browser_cancel_warning(save: bool) {
    let h = (*APP).cancel_warning;
    let parent = (*APP).cancel_warning_parent;
    if save && !parent.is_null() {
        let url = get_text(item(parent, 301));
        let mut rules = crate::browser_rules::read();
        if check(h, 1822) { crate::browser_rules::add_host(&mut rules, &url); }
        if check(h, 1823) { crate::browser_rules::add_pattern(&mut rules, &url); }
        if check(h, 1824) { crate::browser_rules::suppress_warning(&mut rules); }
        if let Err(error) = crate::browser_rules::write(&rules) {
            MessageBoxW(h, wide(&ui_format("Não foi possível salvar as opções: {0}", &[error.to_string()])).as_ptr(), wide("FluxoDM").as_ptr(), 0x30);
            return;
        }
    }
    if !h.is_null() { DestroyWindow(h); }
    if !parent.is_null() { close_window(parent); }
}

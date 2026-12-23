

unsafe fn open_browser_cancel_warning(parent: Hwnd) {
    if (*APP).cancel_warning.is_null() {
        let h = window(ui_text("Cancelando um download"), 650, 320, parent, false);
        (*APP).cancel_warning = h;
        (*APP).cancel_warning_parent = parent;
        let url = get_text(item(parent, 301));
        let host = crate::browser_rules::host_for_url(&url).unwrap_or_default();
        let pattern = crate::browser_rules::similar_pattern(&url).unwrap_or_default();
        label(h, ui_text("Você cancelou um download iniciado automaticamente."), 1820, [20, 16, 600, 28]);
        label(h, ui_text("Você pode impedir novas capturas deste site ou de links semelhantes:"), 1821, [20, 50, 600, 28]);
        checkbox(h, ui_text("Não iniciar downloads automaticamente deste site:"), 1822, [24, 88, 590, 24]);
        ctrl(h, "STATIC", &host, 1828, 0x180, [47, 113, 555, 22]);
        checkbox(h, ui_text("Não iniciar downloads de endereços semelhantes usando este padrão:"), 1823, [24, 143, 590, 24]);
        ctrl(h, "STATIC", &pattern, 1827, 0x180, [47, 168, 555, 22]);
        label(h, ui_text("Depois, edite as exceções em Configuração → Tipos de arquivos ou no popup da extensão."), 1829, [24, 195, 590, 28]);
        set_check(h, 1823, crate::browser_rules::CancelWarningChoices::default().exclude_pattern);
        checkbox(h, ui_text("Não mostrar esta mensagem novamente"), 1824, [24, 230, 590, 24]);
        button(h, "OK", 1825, [325, 268, 135, 34]);
        button(h, ui_text("Cancelar"), 1826, [475, 268, 135, 34]);
        EnableWindow(parent, 0);
        theme();
        ShowWindow(h, 5);
        SetFocus(item(h, 1826));
    } else {
        present_window((*APP).cancel_warning);
    }
}
unsafe fn cancel_auto_capture_confirmation(parent: Hwnd) {
    if !cancel_warning_is_shown(true, crate::browser_rules::read().suppress_cancel_warning) {
        close_window(parent);
    } else {
        open_browser_cancel_warning(parent);
    }
}
fn cancel_warning_is_shown(auto_capture: bool, suppressed: bool) -> bool {
    auto_capture && !suppressed
}
unsafe fn open_cancel_warning_pattern() {
    let parent = (*APP).cancel_warning_parent;
    if parent.is_null() { return; }
    let url = get_text(item(parent, 301));
    let Some(prefix) = crate::browser_rules::pattern_link_target(&url) else { return; };
    let result = ShellExecuteW(
        (*APP).cancel_warning,
        wide("open").as_ptr(),
        wide(&prefix).as_ptr(),
        null(),
        null(),
        1,
    );
    if result as usize <= 32 {
        MessageBoxW((*APP).cancel_warning, wide(ui_text("Não foi possível abrir o padrão no navegador.")).as_ptr(), wide("FlowDM").as_ptr(), 0x30);
    }
}
unsafe fn open_cancel_warning_domain() {
    let parent = (*APP).cancel_warning_parent;
    if parent.is_null() { return; }
    let url = get_text(item(parent, 301));
    let Some(target) = crate::browser_rules::domain_link_target(&url) else { return; };
    let result = ShellExecuteW(
        (*APP).cancel_warning,
        wide("open").as_ptr(),
        wide(&target).as_ptr(),
        null(),
        null(),
        1,
    );
    if result as usize <= 32 {
        MessageBoxW((*APP).cancel_warning, wide(ui_text("Não foi possível abrir o padrão no navegador.")).as_ptr(), wide("FlowDM").as_ptr(), 0x30);
    }
}

#[cfg(test)]
mod browser_warning_tests {
    use super::cancel_warning_is_shown;

    #[test]
    fn auto_capture_cancel_and_close_share_warning_policy() {
        assert!(cancel_warning_is_shown(true, false));
        assert!(!cancel_warning_is_shown(true, true));
        assert!(!cancel_warning_is_shown(false, false));
    }
}
unsafe fn finish_browser_cancel_warning(save: bool) {
    let h = (*APP).cancel_warning;
    let parent = (*APP).cancel_warning_parent;
    if save && !parent.is_null() {
        let url = get_text(item(parent, 301));
        let original = match crate::browser_rules::read_for_host() {
            Ok((rules, _)) => rules,
            Err(error) => {
                MessageBoxW(h, wide(&ui_format("Não foi possível ler as regras de captura: {0}", &[error.to_string()])).as_ptr(), wide("FlowDM").as_ptr(), 0x30);
                return;
            }
        };
        let rules = crate::browser_rules::apply_cancel_warning_choices(
            original.clone(),
            &url,
            crate::browser_rules::CancelWarningChoices {
                exclude_host: check(h, 1822),
                exclude_pattern: check(h, 1823),
                suppress_warning: check(h, 1824),
            },
        );
        if let Err(error) = crate::browser_rules::write_warning_rules(&original, &rules) {
            MessageBoxW(h, wide(&ui_format("Não foi possível salvar as opções: {0}", &[error.to_string()])).as_ptr(), wide("FlowDM").as_ptr(), 0x30);
            return;
        }
    }
    if !h.is_null() { DestroyWindow(h); }
    if !parent.is_null() { close_window(parent); }
}

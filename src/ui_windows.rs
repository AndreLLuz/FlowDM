unsafe fn window(title: &str, w: i32, h: i32, owner: Hwnd, main: bool) -> Hwnd {
    let style = if main { MAIN_STYLE } else { DIALOG_STYLE };
    window_with_style(title, w, h, owner, main, style, 0)
}
// Independent resizable window using the native Windows title bar.
const PROGRESS_STYLE: u32 = DIALOG_STYLE | 0x00070000; // WS_THICKFRAME | WS_MINIMIZEBOX | WS_MAXIMIZEBOX
unsafe fn window_with_style(
    title: &str,
    w: i32,
    h: i32,
    owner: Hwnd,
    main: bool,
    style: u32,
    ex_style: u32,
) -> Hwnd {
    let handle = CreateWindowExW(
        ex_style,
        wide("FluxoDM.Native").as_ptr(),
        wide(title).as_ptr(),
        style,
        150,
        100,
        w,
        h,
        owner,
        null_mut(),
        GetModuleHandleW(null()),
        null_mut(),
    );
    if let Some(key) = locale_key_for_text(title) {
        (*APP).window_locale_keys.push((handle, key));
    }
    if main {
        fit_at_dpi(handle, w, h, style, false, dpi(handle));
    } else {
        fit(handle, w, h, style, false);
    }
    make_font(handle);
    handle
}

/// Traz uma janela do FlowDM para frente mesmo quando o navegador esta em foco.
/// Se o Windows bloquear a troca de foco, pisca na barra de tarefas sem descartar
/// a janela nem o download pendente.
unsafe fn present_window(h: Hwnd) {
    if h.is_null() {
        return;
    }
    if IsIconic(h) != 0 {
        ShowWindow(h, 9); // SW_RESTORE
    } else {
        ShowWindow(h, 5); // SW_SHOW
    }
    let foreground = GetForegroundWindow();
    let foreground_thread = if foreground.is_null() {
        0
    } else {
        GetWindowThreadProcessId(foreground, null_mut())
    };
    let current_thread = GetCurrentThreadId();
    let attached = foreground_thread != 0
        && foreground_thread != current_thread
        && AttachThreadInput(current_thread, foreground_thread, 1) != 0;
    BringWindowToTop(h);
    SetForegroundWindow(h);
    SetFocus(h);
    if attached {
        AttachThreadInput(current_thread, foreground_thread, 0);
    }
    if GetForegroundWindow() != h {
        // Fallback previsivel quando as restricoes de foco do Windows recusam a troca.
        SetWindowPos(h, (-1isize) as Hwnd, 0, 0, 0, 0, 0x0001 | 0x0002 | 0x0040);
        SetWindowPos(h, (-2isize) as Hwnd, 0, 0, 0, 0, 0x0001 | 0x0002 | 0x0040);
        FlashWindow(h, 1);
    }
}

unsafe fn close_window(h: Hwnd) {
    if !h.is_null() && h == (*APP).torrent_window {
        ShowWindow(h, 0);
        return;
    }
    if h == (*APP).main && !h.is_null() {
        save_main_window();
        if (*APP).tray_style != 0 && !(*APP).exit_requested {
            if tray_ensure_icon() {
                ShowWindow(h, 0);
            }
            return;
        }
        request_shutdown();
        return;
    }
    if h.is_null() {
        return;
    }
    if h == (*APP).update_window {
        (*APP).update_window = null_mut();
    }
    if h == (*APP).delete_window {
        EnableWindow((*APP).main, 1);
    }
    if h == (*APP).support_window {
        support_release(h);
    }
    if h == (*APP).keyboard_window {
        (*APP).keyboard_window = null_mut();
    }
    if h == (*APP).context_menu_window {
        (*APP).context_menu_window = null_mut();
    }
    if h == (*APP).panel_custom_window {
        (*APP).panel_custom_window = null_mut();
    }
    if h == (*APP).add_format_window {
        (*APP).add_format_window = null_mut();
        (*APP).add_format_parent = null_mut();
    }
    if h == (*APP).exceptions_window {
        (*APP).exceptions_window = null_mut();
    }
    if h == (*APP).address_exceptions_window {
        (*APP).address_exceptions_window = null_mut();
        (*APP).address_exceptions_baseline = None;
    }
    if h == (*APP).add_address_exception_window {
        (*APP).add_address_exception_window = null_mut();
    }
    if h == (*APP).add_save_category_window {
        (*APP).add_save_category_window = null_mut();
    }
    if h == (*APP).progress_options {
        (*APP).progress_options = null_mut();
    }
    if h == (*APP).start_download_options {
        (*APP).start_download_options = null_mut();
    }
    if h == (*APP).antivirus_options {
        (*APP).antivirus_options = null_mut();
    }
    if h == (*APP).proxy_advanced_window {
        (*APP).proxy_advanced_window = null_mut();
    }
    DestroyWindow(h);
}

// Bidirectional text must not change the physical layout of controls or icons.
fn text_reading_flags(text: &str) -> u32 {
    // Apply DT_RTLREADING for Arabic, Persian and Hebrew captions, not DT_RIGHT.
    if text.chars().find(|c| c.is_alphabetic()).is_some_and(|c| matches!(c, '\u{0590}'..='\u{08ff}' | '\u{fb1d}'..='\u{fdff}' | '\u{fe70}'..='\u{feff}')) { 0x20000 } else { 0 }
}
unsafe fn ensure_ltr_window(h: Hwnd) {
    if h.is_null() {
        return;
    }
    let old = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
    let new = old & !(WS_EX_LAYOUTRTL | WS_EX_RTLREADING | WS_EX_RIGHT);
    if new != old {
        SetWindowLongPtrW(h, GWL_EXSTYLE, new as isize);
        SetWindowPos(
            h,
            null_mut(),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED,
        );
    }
}
unsafe fn preserve_ltr_layout() {
    let app = &mut *APP;
    for h in [
        app.main,
        app.progress,
        app.confirm,
        app.complete,
        app.options,
        app.keyboard_window,
        app.context_menu_window,
        app.scheduler,
        app.torrent_window,
        app.tooltip_window,
        app.help_window,
        app.about_window,
        app.support_window,
        app.disabled_tip,
        app.find_window,
        app.speed_window,
        app.columns_window,
        app.cancel_warning,
        app.duplicate_window,
    ] {
        ensure_ltr_window(h);
    }
    for h in [
        app.tree,
        app.list,
        app.connections,
        app.help_tree,
        app.help_view,
    ] {
        ensure_ltr_window(h);
    }
    for control in app.controls.clone() {
        // Native STATIC/EDIT controls can retain alignment styles set at creation.
        ensure_ltr_window(control.h);
        if control.ltr_alignment_mask != 0 {
            let old = GetWindowLongPtrW(control.h, -16) as u32; // GWL_STYLE
            let new = (old & !control.ltr_alignment_mask) | control.ltr_alignment_bits;
            if new != old {
                SetWindowLongPtrW(control.h, -16, new as isize);
                InvalidateRect(control.h, null(), 1);
            }
        }
    }
    // Toolbar buttons are positioned explicitly in apply_toolbar_size; do not let
    // WS_EX_LAYOUTRTL mirror those coordinates a second time.
    for id in 100..=114 {
        ensure_ltr_window(item(app.main, id));
    }
    ensure_ltr_window(item(app.main, 150));
    if !app.main.is_null() {
        DrawMenuBar(app.main);
    }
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
unsafe fn pal() -> (u32, u32, u32, u32, u32) {
    if (*APP).dark {
        (0x383838, 0x202020, 0x181818, 0xf0f0f0, 0x777777)
    } else {
        (0xf0f0f0, 0xffffff, 0xe8e8e8, 0x161616, 0xaaaaaa)
    }
}
unsafe fn dpi(h: Hwnd) -> u32 {
    GetDpiForWindow(h).max(96)
}
unsafe fn window_scale(h: Hwnd) -> u32 {
    (*APP).window_scales.get(&h).copied().unwrap_or(100)
}
unsafe fn work_area(h: Hwnd) -> Rect {
    let monitor = MonitorFromWindow(h, 2); // MONITOR_DEFAULTTONEAREST
    if !monitor.is_null() {
        let mut info = MonitorInfo {
            size: size_of::<MonitorInfo>() as u32,
            monitor: Rect::default(),
            work: Rect::default(),
            flags: 0,
        };
        if GetMonitorInfoW(monitor, &mut info) != 0
            && info.work.right > info.work.left
            && info.work.bottom > info.work.top
        {
            return info.work;
        }
    }
    Rect {
        left: 0,
        top: 0,
        right: GetSystemMetrics(0),
        bottom: GetSystemMetrics(1),
    }
}
unsafe fn sc(h: Hwnd, n: i32) -> i32 {
    // Scale fonts and controls together. Secondary windows retain their existing
    // 85% size, with an additional uniform factor only when the work area is tight.
    let root = (*APP)
        .controls
        .iter()
        .find(|c| c.h == h)
        .map(|c| c.parent)
        .unwrap_or(h);
    let compact = !(*APP).main.is_null() && root != (*APP).main;
    let compact_percent = if compact { 85 } else { 100 };
    (n as i64 * dpi(h) as i64 * compact_percent as i64 * window_scale(h) as i64 / 960000) as i32
}
unsafe fn client(h: Hwnd) -> (i32, i32) {
    let mut r = Rect::default();
    GetClientRect(h, &mut r);
    let effective_dpi = dpi(h) as i64 * window_scale(h) as i64 / 100;
    if effective_dpi <= 0 {
        return (0, 0);
    }
    (
        (r.right as i64 * 96 / effective_dpi) as i32,
        (r.bottom as i64 * 96 / effective_dpi) as i32,
    )
}
unsafe fn get_text(h: Hwnd) -> String {
    let n = GetWindowTextLengthW(h);
    let mut t = vec![0u16; (n + 1) as usize];
    let got = GetWindowTextW(h, t.as_mut_ptr(), n + 1);
    String::from_utf16_lossy(&t[..got as usize])
}
unsafe fn set_text(h: Hwnd, s: &str) {
    if let Some(control) = (*APP).controls.iter_mut().find(|c| c.h == h) {
        if control.locale_key.is_some() {
            control.locale_key = locale_key_for_text(s);
        }
    }
    if get_text(h) != s {
        SetWindowTextW(h, wide(s).as_ptr());
    }
}
unsafe fn item(h: Hwnd, id: i32) -> Hwnd {
    GetDlgItem(h, id)
}
unsafe fn check(h: Hwnd, id: i32) -> bool {
    SendMessageW(item(h, id), 0xf0, 0, 0) == 1
}
unsafe fn set_check(h: Hwnd, id: i32, v: bool) {
    SendMessageW(item(h, id), 0xf1, v as usize, 0);
}
unsafe fn enable(h: Hwnd, id: i32, v: bool) {
    EnableWindow(item(h, id), v as i32);
}
unsafe fn show(h: Hwnd, id: i32, v: bool) {
    let control = item(h, id);
    if control.is_null() {
        return;
    }
    ShowWindow(control, if v { 5 } else { 0 });
}
unsafe fn font(h: Hwnd) -> Handle {
    (*APP)
        .fonts
        .iter()
        .find(|(w, _)| *w == h)
        .map(|(_, f)| *f)
        .unwrap_or(null_mut())
}
unsafe fn make_font(h: Hwnd) {
    if h.is_null() {
        return;
    }
    let prefs = &(*APP).font_preferences;
    let pixel_height = (prefs.size * 4 + 2) / 3;
    let f = CreateFontW(
        -sc(h, pixel_height),
        0,
        0,
        0,
        prefs.weight,
        prefs.italic as u32,
        prefs.underline as u32,
        prefs.strikeout as u32,
        1,
        0,
        0,
        5,
        0,
        wide(&prefs.family).as_ptr(),
    );
    let old = (*APP).fonts.iter().position(|(w, _)| *w == h);
    let previous = old.map(|i| {
        let p = (&(*APP).fonts)[i].1;
        (&mut (*APP).fonts)[i].1 = f;
        p
    });
    if old.is_none() {
        (*APP).fonts.push((h, f))
    }
    let controls = (*APP).controls.clone();
    for c in controls {
        if c.parent == h {
            SendMessageW(c.h, 0x30, f as usize, 1);
            if h == (*APP).torrent_window && c.h == item(h, 707) {
                SendMessageW(c.h, 0x1a0, 0, torrent_content_item_height(h) as isize);
            }
        }
    }
    if let Some(f) = previous {
        DeleteObject(f);
    }
}
unsafe fn set_small_control_font(parent: Hwnd, id: i32, size: i32) {
    let control = item(parent, id);
    if control.is_null() {
        return;
    }
    let prefs = (*APP).font_preferences.clone();
    let font_handle = CreateFontW(
        -sc(parent, (size * 4 + 2) / 3),
        0,
        0,
        0,
        prefs.weight,
        prefs.italic as u32,
        prefs.underline as u32,
        prefs.strikeout as u32,
        1,
        0,
        0,
        5,
        0,
        wide(&prefs.family).as_ptr(),
    );
    let previous = (*APP)
        .fonts
        .iter()
        .position(|(window, _)| *window == control);
    if let Some(index) = previous {
        let old = (&mut (*APP).fonts)[index].1;
        (&mut (*APP).fonts)[index].1 = font_handle;
        if !old.is_null() {
            DeleteObject(old);
        }
    } else {
        (*APP).fonts.push((control, font_handle));
    }
    SendMessageW(control, 0x30, font_handle as usize, 1);
}
unsafe fn set_control_font_weight(parent: Hwnd, id: i32, size: i32, weight: i32) {
    let control = item(parent, id);
    if control.is_null() {
        return;
    }
    let prefs = (*APP).font_preferences.clone();
    let font_handle = CreateFontW(
        -sc(parent, (size * 4 + 2) / 3),
        0,
        0,
        0,
        weight,
        prefs.italic as u32,
        prefs.underline as u32,
        prefs.strikeout as u32,
        1,
        0,
        0,
        5,
        0,
        wide(&prefs.family).as_ptr(),
    );
    if let Some(index) = (*APP)
        .fonts
        .iter()
        .position(|(window, _)| *window == control)
    {
        let old = (&mut (*APP).fonts)[index].1;
        (&mut (*APP).fonts)[index].1 = font_handle;
        if !old.is_null() {
            DeleteObject(old);
        }
    } else {
        (*APP).fonts.push((control, font_handle));
    }
    SendMessageW(control, 0x30, font_handle as usize, 1);
}
unsafe fn apply_font_preferences() {
    for h in [
        (*APP).main,
        (*APP).progress,
        (*APP).confirm,
        (*APP).complete,
        (*APP).options,
        (*APP).site_user_window,
        (*APP).proxy_advanced_window,
        (*APP).scheduler,
        (*APP).find_window,
        (*APP).speed_window,
        (*APP).columns_window,
        (*APP).torrent_window,
    ] {
        if !h.is_null() {
            make_font(h);
            InvalidateRect(h, null(), 1);
        }
    }
    if !(*APP).options.is_null() {
        for id in [5012, 5013, 5014] {
            set_small_control_font((*APP).options, id, 10);
        }
    }
    if !(*APP).main.is_null() {
        style_menu(GetMenu((*APP).main));
        DrawMenuBar((*APP).main);
    }
}
unsafe fn choose_application_font() {
    let prefs = (*APP).font_preferences.clone();
    let mut lf: LogFontW = zeroed();
    lf.height = -((prefs.size * 96 + 36) / 72);
    lf.weight = prefs.weight;
    lf.italic = prefs.italic as u8;
    lf.underline = prefs.underline as u8;
    lf.strikeout = prefs.strikeout as u8;
    lf.charset = 1;
    for (dst, src) in lf.face_name.iter_mut().zip(prefs.family.encode_utf16()) {
        *dst = src;
    }
    let mut data: ChooseFontW = zeroed();
    data.size = size_of::<ChooseFontW>() as u32;
    data.owner = (*APP).main;
    data.log_font = &mut lf;
    data.point_size = prefs.size * 10;
    data.flags = 0x00000001 | 0x00000040 | 0x00000100 | 0x00002000;
    data.size_min = 6;
    data.size_max = 32;
    if choose_font_dialog_native(&mut data) == 0 {
        return;
    }
    let end = lf.face_name.iter().position(|c| *c == 0).unwrap_or(32);
    let family = String::from_utf16_lossy(&lf.face_name[..end]);
    let updated = FontPreferences {
        family,
        size: ((data.point_size + 5) / 10).clamp(6, 32),
        weight: lf.weight.clamp(100, 900),
        italic: lf.italic != 0,
        underline: lf.underline != 0,
        strikeout: lf.strikeout != 0,
    };
    if let Err(e) = write_font_preferences(&(*APP).persistence_dir, &updated) {
        MessageBoxW(
            (*APP).main,
            wide(&ui_format(
                "A fonte foi aplicada, mas nao foi possivel salvar a preferencia: {e}",
                &[format!("{}", e)],
            ))
            .as_ptr(),
            wide("FlowDM — gerenciador de downloads").as_ptr(),
            0x30,
        );
    }
    (*APP).font_preferences = updated;
    apply_font_preferences();
}
unsafe fn reset_application_font() {
    let defaults = FontPreferences::default();
    if let Err(e) = write_font_preferences(&(*APP).persistence_dir, &defaults) {
        MessageBoxW(
            (*APP).main,
            wide(&ui_format(
                "Nao foi possivel salvar a fonte padrao: {e}",
                &[format!("{}", e)],
            ))
            .as_ptr(),
            wide("FlowDM — gerenciador de downloads").as_ptr(),
            0x30,
        );
        return;
    }
    (*APP).font_preferences = defaults;
    apply_font_preferences();
}
unsafe fn ctrl(h: Hwnd, class: &str, text: &str, id: i32, style: u32, r: [i32; 4]) -> Hwnd {
    // Paths, URLs, times and numeric fields keep LTR alignment in every locale.
    let ltr_alignment_mask = match class {
        "STATIC" => 0x1f,
        "EDIT" => 0x3,
        _ => 0,
    };
    let reading_style = if (class == "STATIC" || class == "BUTTON") && text_reading_flags(text) != 0
    {
        WS_EX_RTLREADING
    } else {
        0
    };
    let c = CreateWindowExW(
        reading_style,
        wide(class).as_ptr(),
        wide(text).as_ptr(),
        CHILD | VISIBLE | style,
        sc(h, r[0]),
        sc(h, r[1]),
        sc(h, r[2]),
        sc(h, r[3]),
        h,
        id as Handle,
        GetModuleHandleW(null()),
        null_mut(),
    );
    let locale_key = if class == "STATIC" || class == "BUTTON" {
        locale_key_for_text(text)
    } else {
        None
    };
    (*APP).controls.push(Control {
        h: c,
        parent: h,
        r,
        locale_key,
        ltr_alignment_mask,
        ltr_alignment_bits: style & ltr_alignment_mask,
    });
    SendMessageW(c, 0x30, font(h) as usize, 1);
    if class == "EDIT" {
        SendMessageW(c, 0xc5, 4096, 0);
    }
    c
}
unsafe fn button(h: Hwnd, s: &str, id: i32, r: [i32; 4]) {
    let b = ctrl(h, "BUTTON", s, id, TABSTOP | 0xb, r);
    SetWindowSubclass(b, Some(button_subclass), 2, 0);
}
// Native Win32 tooltip control: rectangular tooltip, light background, dark text,
// Windows drop shadow, 600 ms initial delay and 15 s auto-dismissal.
unsafe fn init_toolbar_tooltips() {
    let owner = (*APP).main;
    let tooltip = CreateWindowExW(
        0x8, // WS_EX_TOPMOST
        wide("tooltips_class32").as_ptr(),
        wide("").as_ptr(),
        0x80000000 | 0x1 | 0x2, // WS_POPUP | TTS_ALWAYSTIP | TTS_NOPREFIX
        0,
        0,
        0,
        0,
        owner,
        null_mut(),
        GetModuleHandleW(null()),
        null_mut(),
    );
    if tooltip.is_null() {
        return;
    }
    (*APP).tooltip_window = tooltip;
    // Let the native Windows tooltip renderer provide readable themed text and borders.
    SendMessageW(tooltip, 0x413, 0, 0xf0f0f0); // TTM_SETTIPBKCOLOR
    SendMessageW(tooltip, 0x414, 0, 0x111111); // TTM_SETTIPTEXTCOLOR
    SendMessageW(tooltip, 0x418, 0, sc(owner, 610) as isize); // TTM_SETMAXTIPWIDTH
    let margin = Rect {
        left: sc(owner, 6),
        top: sc(owner, 4),
        right: sc(owner, 6),
        bottom: sc(owner, 4),
    };
    SendMessageW(tooltip, 0x41a, 0, &margin as *const _ as isize); // TTM_SETMARGIN
    SendMessageW(tooltip, 0x403, 3, 600); // TTM_SETDELAYTIME, TTDT_INITIAL
    SendMessageW(tooltip, 0x403, 2, 15_000); // TTM_SETDELAYTIME, TTDT_AUTOPOP
    for id in TOOLTIP_BUTTON_IDS {
        let child = item(owner, id);
        if child.is_null() {
            continue;
        }
        let mut content: Box<[u16]> = wide(toolbar_tooltip((*APP).language, id)).into_boxed_slice();
        let tool = TooltipToolInfo {
            size: size_of::<TooltipToolInfo>() as u32,
            flags: 0x1 | 0x10, // TTF_IDISHWND | TTF_SUBCLASS
            owner,
            id: child as usize,
            rect: Rect::default(),
            instance: null_mut(),
            text: content.as_mut_ptr(),
            data: 0,
            reserved: null_mut(),
        };
        if SendMessageW(tooltip, 0x432, 0, &tool as *const _ as isize) != 0 {
            (*APP).tooltip_strings.push(content);
        }
    }
}

// Disabled child windows do not receive mouse messages. Track their bounds
// from the existing UI timer without enabling them or changing their actions.
unsafe fn poll_disabled_tooltip() {
    let owner = (*APP).main;
    let tip = (*APP).tooltip_window;
    if tip.is_null() {
        return;
    }
    let mut point = Point::default();
    let mut target = null_mut();
    if GetCursorPos(&mut point) != 0 && WindowFromPoint(point) == owner {
        for id in TOOLTIP_BUTTON_IDS {
            let child = item(owner, id);
            let mut r = Rect::default();
            if !child.is_null()
                && IsWindowEnabled(child) == 0
                && GetWindowRect(child, &mut r) != 0
                && point.x >= r.left
                && point.x < r.right
                && point.y >= r.top
                && point.y < r.bottom
            {
                target = child;
                break;
            }
        }
    }
    let mut tool = TooltipToolInfo {
        size: size_of::<TooltipToolInfo>() as u32,
        flags: 0x20 | 0x80, // TTF_TRACK | TTF_ABSOLUTE
        owner,
        id: 9001,
        rect: Rect::default(),
        instance: null_mut(),
        text: null_mut(),
        data: 0,
        reserved: null_mut(),
    };
    if target != (*APP).disabled_tip {
        if (*APP).disabled_tip_ticks >= 12 && (*APP).disabled_tip_ticks < 312 {
            SendMessageW(tip, 0x411, 0, &tool as *const _ as isize);
            SendMessageW(tip, 0x433, 0, &tool as *const _ as isize);
        }
        (*APP).disabled_tip = target;
        (*APP).disabled_tip_ticks = 0;
    }
    if target.is_null() {
        return;
    }
    (*APP).disabled_tip_ticks = (*APP).disabled_tip_ticks.saturating_add(1);
    if (*APP).disabled_tip_ticks == 12 {
        if let Some(id) = TOOLTIP_BUTTON_IDS
            .iter()
            .copied()
            .find(|id| item(owner, *id) == target)
        {
            (*APP).disabled_tip_text =
                wide(toolbar_tooltip((*APP).language, id)).into_boxed_slice();
            tool.text = (*APP).disabled_tip_text.as_mut_ptr();
            SendMessageW(tip, 0x432, 0, &tool as *const _ as isize);
            let pos = ((point.x as u16 as u32) | (((point.y + sc(owner, 18)) as u16 as u32) << 16))
                as isize;
            SendMessageW(tip, 0x412, 0, pos);
            SendMessageW(tip, 0x411, 1, &tool as *const _ as isize);
        }
    } else if (*APP).disabled_tip_ticks == 312 {
        SendMessageW(tip, 0x411, 0, &tool as *const _ as isize);
        SendMessageW(tip, 0x433, 0, &tool as *const _ as isize);
    }
}

unsafe fn refresh_toolbar_tooltips() {
    let tooltip = (*APP).tooltip_window;
    if tooltip.is_null() {
        return;
    }
    SendMessageW(tooltip, 0x41c, 0, 0); // TTM_POP: hide old-language text
    for (index, id) in TOOLTIP_BUTTON_IDS.iter().enumerate() {
        let child = item((*APP).main, *id);
        if child.is_null() || index >= (*APP).tooltip_strings.len() {
            continue;
        }
        let mut content: Box<[u16]> =
            wide(toolbar_tooltip((*APP).language, *id)).into_boxed_slice();
        let tool = TooltipToolInfo {
            size: size_of::<TooltipToolInfo>() as u32,
            flags: 0x1 | 0x10,
            owner: (*APP).main,
            id: child as usize,
            rect: Rect::default(),
            instance: null_mut(),
            text: content.as_mut_ptr(),
            data: 0,
            reserved: null_mut(),
        };
        SendMessageW(tooltip, 0x439, 0, &tool as *const _ as isize); // TTM_UPDATETIPTEXTW
        (&mut (*APP).tooltip_strings)[index] = content;
    }
}

unsafe fn label(h: Hwnd, s: &str, id: i32, r: [i32; 4]) {
    ctrl(h, "STATIC", s, id, 0x80, r);
}
unsafe fn edit(h: Hwnd, s: &str, id: i32, r: [i32; 4]) {
    ctrl(h, "EDIT", s, id, TABSTOP | 0x00800000 | 0x80, r);
}
unsafe fn checkbox(h: Hwnd, s: &str, id: i32, r: [i32; 4]) {
    ctrl(h, "BUTTON", s, id, TABSTOP | 3, r);
}
unsafe fn radio(h: Hwnd, s: &str, id: i32, r: [i32; 4], first_in_group: bool) {
    ctrl(
        h,
        "BUTTON",
        s,
        id,
        TABSTOP | 9 | if first_in_group { 0x20000 } else { 0 },
        r,
    );
}
unsafe fn checkbox_multiline(h: Hwnd, s: &str, id: i32, r: [i32; 4]) {
    ctrl(h, "BUTTON", s, id, TABSTOP | 3 | 0x2000, r);
}
unsafe fn place(h: Hwnd, id: i32, r: [i32; 4]) {
    let ch = item(h, id);
    if let Some(c) = (*APP).controls.iter_mut().find(|c| c.h == ch) {
        c.r = r;
    }
    MoveWindow(ch, sc(h, r[0]), sc(h, r[1]), sc(h, r[2]), sc(h, r[3]), 1);
}
unsafe fn fit_at_dpi(h: Hwnd, w: i32, height: i32, style: u32, menu: bool, dpi_value: u32) {
    if h.is_null() {
        return;
    }
    let dpi_value = dpi_value.max(96);
    (*APP).window_layouts.insert(
        h,
        WindowLayout {
            width: w,
            height,
            style,
            menu,
        },
    );
    let physical = |value: i32| (value as i64 * dpi_value as i64 / 96) as i32;
    let mut desired = Rect {
        left: 0,
        top: 0,
        right: physical(w),
        bottom: physical(height),
    };
    AdjustWindowRectExForDpi(&mut desired, style, menu as i32, 0, dpi_value);
    let desired_width = (desired.right - desired.left).max(1);
    let desired_height = (desired.bottom - desired.top).max(1);
    let area = work_area(h);
    let margin = 16;
    let available_width = (area.right - area.left - margin * 2).max(1);
    let available_height = (area.bottom - area.top - margin * 2).max(1);
    let fit_width = (available_width as i64 * 100 / desired_width as i64) as u32;
    let fit_height = (available_height as i64 * 100 / desired_height as i64) as u32;
    let factor = fit_width.min(fit_height).min(100).max(20);
    (*APP).window_scales.insert(h, factor);

    let mut fitted = Rect {
        left: 0,
        top: 0,
        right: physical((w as i64 * factor as i64 / 100) as i32),
        bottom: physical((height as i64 * factor as i64 / 100) as i32),
    };
    AdjustWindowRectExForDpi(&mut fitted, style, menu as i32, 0, dpi_value);
    let width = (fitted.right - fitted.left).max(1);
    let height = (fitted.bottom - fitted.top).max(1);

    let mut current = Rect::default();
    GetWindowRect(h, &mut current);
    let left_min = area.left + margin;
    let top_min = area.top + margin;
    let left_max = (area.right - width - margin).max(left_min);
    let top_max = (area.bottom - height - margin).max(top_min);
    let left = current.left.clamp(left_min, left_max);
    let top = current.top.clamp(top_min, top_max);
    SetWindowPos(h, null_mut(), left, top, width, height, 0x14);
}
unsafe fn refit_window_at_dpi(h: Hwnd, dpi_value: u32) {
    if let Some(layout) = (*APP).window_layouts.get(&h).copied() {
        fit_at_dpi(
            h,
            layout.width,
            layout.height,
            layout.style,
            layout.menu,
            dpi_value,
        );
    }
}
unsafe fn fit(h: Hwnd, w: i32, height: i32, style: u32, menu: bool) {
    // Match the 85% scale used by secondary-window controls.
    let (w, height) = if h != (*APP).main {
        (w * 85 / 100, height * 85 / 100)
    } else {
        (w, height)
    };
    fit_at_dpi(h, w, height, style, menu, dpi(h));
}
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
unsafe fn theme() {
    let (bg, tree, _, fg, _) = pal();
    let old = (*APP).bg;
    let old_edit = (*APP).edit_bg;
    (*APP).bg = CreateSolidBrush(bg);
    (*APP).edit_bg = CreateSolidBrush(if (*APP).dark { 0x303030 } else { 0xffffff });
    for h in [
        (*APP).main,
        (*APP).progress,
        (*APP).confirm,
        (*APP).complete,
        (*APP).options,
        (*APP).keyboard_window,
        (*APP).context_menu_window,
        (*APP).panel_custom_window,
        (*APP).add_format_window,
        (*APP).exceptions_window,
        (*APP).address_exceptions_window,
        (*APP).add_address_exception_window,
        (*APP).add_save_category_window,
        (*APP).scheduler,
        (*APP).find_window,
        (*APP).speed_window,
        (*APP).columns_window,
        (*APP).torrent_window,
    ] {
        if h.is_null() {
            continue;
        }
        let dark = (*APP).dark as i32;
        DwmSetWindowAttribute(h, 20, &dark as *const _ as *const c_void, 4);
        if h == (*APP).progress {
            sync_progress_tray_caption(h);
        }
        InvalidateRect(h, null(), 1);
    }
    for l in [
        (*APP).list,
        (*APP).connections,
        (*APP).columns_list,
        item((*APP).options, 5404),
        item((*APP).options, 5604),
        item((*APP).options, 5804),
        item((*APP).scheduler, 626),
        item((*APP).torrent_window, 721),
        item((*APP).torrent_window, 724),
        item((*APP).torrent_window, 725),
        item((*APP).torrent_window, 726),
    ] {
        if l.is_null() {
            continue;
        }
        let list_bg = if l == item((*APP).options, 5804) || l == item((*APP).scheduler, 626) {
            tree
        } else {
            bg
        };
        SendMessageW(l, 0x1001, 0, list_bg as isize);
        SendMessageW(l, 0x1026, 0, list_bg as isize);
        SendMessageW(l, 0x1024, 0, fg as isize);
        SetWindowTheme(
            l,
            wide(if (*APP).dark {
                "DarkMode_Explorer"
            } else {
                "Explorer"
            })
            .as_ptr(),
            null(),
        );
        InvalidateRect(l, null(), 1);
    }
    if !(*APP).tree.is_null() {
        SendMessageW((*APP).tree, 0x111d, 0, tree as isize);
        SendMessageW((*APP).tree, 0x111e, 0, fg as isize);
    }
    for c in (*APP).controls.clone() {
        // ComboBox só escurece o campo fechado com o tema CFD.
        let mut class = [0u16; 16];
        let len = GetClassNameW(c.h, class.as_mut_ptr(), class.len() as i32).max(0) as usize;
        let combo = String::from_utf16_lossy(&class[..len]).eq_ignore_ascii_case("ComboBox");
        // Themed radio buttons ignore WM_CTLCOLORBTN and keep black text
        // in dark mode; untheming them lets the palette color apply.
        let radio = String::from_utf16_lossy(&class[..len]).eq_ignore_ascii_case("Button")
            && matches!(GetWindowLongPtrW(c.h, -16) as u32 & 0xf, 4 | 9);
        if radio && (*APP).dark {
            SetWindowTheme(c.h, wide("").as_ptr(), wide("").as_ptr());
            InvalidateRect(c.h, null(), 1);
            continue;
        }
        SetWindowTheme(
            c.h,
            wide(match ((*APP).dark, combo) {
                (true, true) => "DarkMode_CFD",
                (true, false) => "DarkMode_Explorer",
                (false, _) => "Explorer",
            })
            .as_ptr(),
            null(),
        );
        InvalidateRect(c.h, null(), 1);
    }
    if !(*APP).main.is_null() {
        style_menu(GetMenu((*APP).main));
        DrawMenuBar((*APP).main);
    }
    if !old.is_null() {
        DeleteObject(old);
    }
    if !old_edit.is_null() {
        DeleteObject(old_edit);
    }
    if !(*APP).options.is_null() && IsWindowVisible((*APP).options) != 0 {
        repaint_options((*APP).options);
    }
}
unsafe fn menu_add(menu: Handle, text: &str, id: usize, flags: u32) {
    AppendMenuW(menu, flags, id, wide(text).as_ptr());
    let data = Box::new(MenuLabel {
        text: text.into(),
        root: menu == (*APP).root_menu,
    });
    let ptr = &*data as *const MenuLabel as usize;
    (*APP).menu_labels.push(data);
    let mut info: MenuItemInfo = zeroed();
    info.size = size_of::<MenuItemInfo>() as u32;
    info.mask = 0x100 | 0x20;
    info.kind = 0x100;
    info.data = ptr;
    SetMenuItemInfoW(menu, (GetMenuItemCount(menu) - 1) as u32, 1, &info);
    style_menu(menu);
}
unsafe fn menu_add_root(menu: Handle, text: &str, id: usize, flags: u32) {
    menu_add(menu, text, id, flags);
}
unsafe fn menu_separator(menu: Handle) {
    AppendMenuW(menu, 0x800, 0, null());
}

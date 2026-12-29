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

#[derive(Clone, Copy)]
struct WindowLayout {
    width: i32,
    height: i32,
    style: u32,
    menu: bool,
}

unsafe fn apply_window_dpi_change(h: Hwnd, dpi_value: u32, suggested: *const Rect) {
    if !suggested.is_null() {
        let rect = &*suggested;
        SetWindowPos(
            h,
            null_mut(),
            rect.left,
            rect.top,
            rect.right - rect.left,
            rect.bottom - rect.top,
            0x14, // SWP_NOZORDER | SWP_NOACTIVATE
        );
    }
    if h != (*APP).main && h != (*APP).torrent_window && (h != (*APP).progress || IsZoomed(h) == 0)
    {
        refit_window_at_dpi(h, dpi_value.max(96));
    }
    make_font(h);
    for control in (*APP).controls.clone() {
        if control.parent == h {
            MoveWindow(
                control.h,
                sc(h, control.r[0]),
                sc(h, control.r[1]),
                sc(h, control.r[2]),
                sc(h, control.r[3]),
                1,
            );
        }
    }
    if h == (*APP).help_window {
        help_layout();
    }
}

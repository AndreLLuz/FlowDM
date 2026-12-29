const TRAY_CALLBACK_MESSAGE: u32 = 0x8001;
const DOWNLOAD_TRAY_CALLBACK_MESSAGE: u32 = 0x8005;
const RESTORE_INSTANCE_MESSAGE: u32 = 0x8003;
const TRAY_UID: u32 = 1;
static mut TASKBAR_CREATED_MESSAGE: u32 = 0;
#[link(name = "user32")]
extern "system" {
    fn RegisterWindowMessageW(name: *const u16) -> u32;
}
unsafe fn tray_data() -> NotifyIconDataW {
    let mut data: NotifyIconDataW = zeroed();
    data.cb_size = size_of::<NotifyIconDataW>() as u32;
    data.hwnd = (*APP).main;
    data.id = TRAY_UID;
    data.flags = 0x1 | 0x2 | 0x4; // message, icon, tooltip
    data.callback_message = TRAY_CALLBACK_MESSAGE;
    data.icon = (*APP).tray_icon;
    let tip = wide("FlowDM — gerenciador de downloads");
    let n = tip.len().min(data.tip.len());
    data.tip[..n].copy_from_slice(&tip[..n]);
    data
}
unsafe fn notify_volume_quota() {
    let (title, message, status) = if active_language() == 28 {
        (
            "Cota de volume atingida",
            "Downloads HTTP/HTTPS pausados. Serão retomados quando houver saldo na janela.",
            "Cota de volume atingida; downloads pausados até a liberação da janela.",
        )
    } else {
        (
            "Volume quota reached",
            "HTTP/HTTPS downloads are paused and will resume when the window has room.",
            "Volume quota reached; downloads are paused until the window frees capacity.",
        )
    };
    let title = wide(title);
    let message = wide(message);
    let mut data = tray_data();
    data.flags |= 0x10;
    data.info_flags = 0x1;
    let title_len = title.len().min(data.info_title.len().saturating_sub(1));
    data.info_title[..title_len].copy_from_slice(&title[..title_len]);
    let message_len = message.len().min(data.info.len().saturating_sub(1));
    data.info[..message_len].copy_from_slice(&message[..message_len]);
    if !(*APP).tray_icon.is_null() {
        Shell_NotifyIconW(1, &mut data);
    }
    set_text(item((*APP).main, 13), status);
    FlashWindow((*APP).main, 1);
}
fn tray_style_path(dir: &std::path::Path) -> PathBuf {
    dir.join("tray-style-v1.dat")
}
fn read_tray_style(dir: &std::path::Path) -> u8 {
    std::fs::read(tray_style_path(dir))
        .ok()
        .and_then(|b| b.first().copied())
        .filter(|v| *v <= 2)
        .unwrap_or(1)
}
fn write_tray_style(dir: &std::path::Path, style: u8) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    std::fs::write(tray_style_path(dir), [style])
}
const STARTUP_RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
// Keep the value name historically owned by this app; the Run command itself
// uses the current public executable path and must not collide with other apps.
const STARTUP_VALUE_NAME: &str = "FluxoDM";

fn startup_command_parts(command: &str) -> Option<(&str, &str)> {
    let command = command.trim_start();
    if let Some(quoted) = command.strip_prefix('"') {
        let end = quoted.find('"')?;
        Some((&quoted[..end], quoted[end + 1..].trim()))
    } else {
        let end = command.find(char::is_whitespace).unwrap_or(command.len());
        (end > 0).then(|| (&command[..end], command[end..].trim()))
    }
}

fn windows_path_eq(left: &str, right: &str) -> bool {
    let normalize = |path: &str| {
        path.trim()
            .replace('/', "\\")
            .trim_end_matches('\\')
            .to_owned()
    };
    normalize(left).eq_ignore_ascii_case(&normalize(right))
}

fn startup_command_for(exe: &std::path::Path) -> String {
    format!("\"{}\" --tray", exe.to_string_lossy())
}

fn startup_command_targets_exe(command: &str, exe: &std::path::Path) -> bool {
    startup_command_parts(command)
        .is_some_and(|(path, _)| windows_path_eq(path, &exe.to_string_lossy()))
}

fn startup_command_is_enabled(command: &str, exe: &std::path::Path) -> bool {
    startup_command_parts(command).is_some_and(|(path, arguments)| {
        windows_path_eq(path, &exe.to_string_lossy()) && arguments == "--tray"
    })
}

fn startup_is_enabled() -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    crate::browser_registration::query_string(STARTUP_RUN_KEY, Some(STARTUP_VALUE_NAME))
        .ok()
        .flatten()
        .is_some_and(|command| startup_command_is_enabled(&command, &exe))
}

fn stale_startup_entry_error() -> std::io::Error {
    std::io::Error::other(
        "A entrada de inicialização existente aponta para outro executável; ela foi preservada.",
    )
}

fn set_startup_enabled(enabled: bool) -> std::io::Result<()> {
    let existing =
        crate::browser_registration::query_string(STARTUP_RUN_KEY, Some(STARTUP_VALUE_NAME))?;
    let exe = std::env::current_exe()?;
    if existing
        .as_deref()
        .is_some_and(|command| !startup_command_targets_exe(command, &exe))
    {
        // The named value may belong to an older installation. Never silently
        // replace or delete it; the checkbox stays off until that path is resolved.
        return Err(stale_startup_entry_error());
    }

    if enabled {
        let value = startup_command_for(&exe);
        crate::browser_registration::write_user_string(
            STARTUP_RUN_KEY,
            STARTUP_VALUE_NAME,
            Some(&value),
        )
    } else if existing.is_none() {
        Ok(())
    } else {
        crate::browser_registration::write_user_string(STARTUP_RUN_KEY, STARTUP_VALUE_NAME, None)
    }
}

unsafe fn refresh_startup_checkbox(h: Hwnd) {
    (*APP).startup_enabled = startup_is_enabled();
    set_check(h, 5004, (*APP).startup_enabled);
}

unsafe fn show_startup_change_error(h: Hwnd, error: &str) {
    MessageBoxW(
        h,
        wide(&ui_format(
            "Não foi possível alterar a inicialização com o Windows: {e}",
            &[error.to_owned()],
        ))
        .as_ptr(),
        wide("FlowDM").as_ptr(),
        0x30,
    );
}

fn startup_flag_present(args: impl IntoIterator<Item = std::ffi::OsString>, name: &str) -> bool {
    let mut args = args.into_iter();
    let _program = args.next();
    while let Some(arg) = args.next() {
        if arg == name {
            return true;
        }
        if arg == "--url" || arg == "--output" || arg == "--torrent" {
            let _value = args.next();
        }
    }
    false
}

fn startup_has_flag(name: &str) -> bool {
    startup_flag_present(std::env::args_os(), name)
}
unsafe fn tray_remove() {
    if (*APP).tray_added {
        let mut data = tray_data();
        Shell_NotifyIconW(2, &mut data);
        (*APP).tray_added = false;
    }
}
unsafe fn download_tray_data(uid: u32, download: &Download) -> NotifyIconDataW {
    let mut data: NotifyIconDataW = zeroed();
    data.cb_size = size_of::<NotifyIconDataW>() as u32;
    data.hwnd = (*APP).main;
    data.id = uid;
    data.flags = 0x1 | 0x2 | 0x4;
    data.callback_message = DOWNLOAD_TRAY_CALLBACK_MESSAGE;
    data.icon = LoadIconW(GetModuleHandleW(null()), 4usize as *const u16);
    let tip = format!("{} — {}", status(download), download.name);
    let units: Vec<_> = tip.encode_utf16().take(data.tip.len() - 1).collect();
    data.tip[..units.len()].copy_from_slice(&units);
    data
}
unsafe fn download_tray_remove(uid: u32) {
    let mut data: NotifyIconDataW = zeroed();
    data.cb_size = size_of::<NotifyIconDataW>() as u32;
    data.hwnd = (*APP).main;
    data.id = uid;
    Shell_NotifyIconW(2, &mut data);
    (*APP).download_tray.remove(&uid);
}
unsafe fn download_tray_remove_id(id: u64) {
    if let Some(uid) = (*APP)
        .download_tray
        .iter()
        .find_map(|(&uid, &value)| (value == id).then_some(uid))
    {
        download_tray_remove(uid);
    }
}
// Windows does not expose an extra native caption button. Keep the normal
// caption controls and use a small, non-activating owned window for our icon.
unsafe fn progress_tray_caption_color() -> u32 {
    if (*APP).dark {
        0x202020
    } else {
        0xf0f0f0
    }
}
unsafe extern "system" fn progress_tray_caption_proc(h: Hwnd, m: u32, w: usize, l: isize) -> isize {
    match m {
        0x21 => 3, // WM_MOUSEACTIVATE: MA_NOACTIVATE
        0x14 => 1,
        0xf => {
            let mut ps: Paint = zeroed();
            let dc = BeginPaint(h, &mut ps);
            let mut r = Rect::default();
            GetClientRect(h, &mut r);
            let color = if (*APP).progress_tray_hovered {
                if (*APP).dark {
                    rgb(39, 100, 174)
                } else {
                    rgb(69, 131, 211)
                }
            } else {
                progress_tray_caption_color()
            };
            fill(dc, r, color);
            let extent = (dpi((*APP).progress) as i32 * 16 / 96)
                .min(r.bottom - 4)
                .min(r.right - 4)
                .max(1);
            let icon = LoadIconW(GetModuleHandleW(null()), 3usize as *const u16);
            if !icon.is_null() {
                DrawIconEx(
                    dc,
                    (r.right - extent) / 2,
                    (r.bottom - extent) / 2,
                    icon,
                    extent,
                    extent,
                    0,
                    null_mut(),
                    3,
                );
            }
            EndPaint(h, &mut ps);
            0
        }
        0x200 => {
            // WM_MOUSEMOVE
            if !(*APP).progress_tray_hovered {
                let mut tracking = TrackMouse {
                    size: size_of::<TrackMouse>() as u32,
                    flags: 2,
                    hwnd: h,
                    time: 0,
                }; // TME_LEAVE
                if TrackMouseEvent(&mut tracking) != 0 {
                    (*APP).progress_tray_hovered = true;
                    InvalidateRect(h, null(), 0);
                }
            }
            0
        }
        0x2a3 => {
            // WM_MOUSELEAVE
            (*APP).progress_tray_hovered = false;
            InvalidateRect(h, null(), 0);
            0
        }
        0x18 => {
            // WM_SHOWWINDOW
            if w == 0 {
                (*APP).progress_tray_hovered = false;
            }
            DefWindowProcW(h, m, w, l)
        }
        0x201 => {
            SetCapture(h);
            0
        }
        0x202 => {
            ReleaseCapture();
            let mut r = Rect::default();
            GetClientRect(h, &mut r);
            let x = (l as i16) as i32;
            let y = ((l >> 16) as i16) as i32;
            if x >= 0 && x < r.right && y >= 0 && y < r.bottom && !(*APP).progress.is_null() {
                download_tray_hide((*APP).progress);
            }
            0
        }
        _ => DefWindowProcW(h, m, w, l),
    }
}
unsafe fn create_progress_tray_caption(h: Hwnd) {
    let class = wide("FluxoDM.ProgressTrayCaption");
    let wc = WndClass {
        style: 0,
        proc: Some(progress_tray_caption_proc),
        cls: 0,
        wnd: 0,
        instance: GetModuleHandleW(null()),
        icon: null_mut(),
        cursor: LoadCursorW(null_mut(), 32512usize as *const u16),
        background: null_mut(),
        menu: null(),
        name: class.as_ptr(),
    };
    // The class remains registered for subsequent progress windows.
    RegisterClassW(&wc);
    (*APP).progress_tray_caption = CreateWindowExW(
        0x08000080, // WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW
        class.as_ptr(),
        wide(ui_text("Minimizar para a bandeja")).as_ptr(),
        0x80000000, // WS_POPUP; owned by the progress window
        0,
        0,
        1,
        1,
        h,
        null_mut(),
        GetModuleHandleW(null()),
        null_mut(),
    );
}
unsafe fn sync_progress_tray_caption(h: Hwnd) {
    if h.is_null() || h != (*APP).progress {
        return;
    }
    let caption = (*APP).progress_tray_caption;
    if caption.is_null() {
        return;
    }
    if IsWindowVisible(h) == 0 || IsIconic(h) != 0 {
        ShowWindow(caption, 0);
        return;
    }
    let mut bounds = Rect::default();
    let mut window = Rect::default();
    let color = progress_tray_caption_color();
    // The explicit caption color keeps the small window consistent with DWM.
    // Older Windows builds can use the existing in-window button instead.
    let valid = DwmGetWindowAttribute(
        h,
        5,
        (&mut bounds as *mut Rect).cast(),
        size_of::<Rect>() as u32,
    ) == 0
        && GetWindowRect(h, &mut window) != 0
        && bounds.right > bounds.left
        && bounds.bottom > bounds.top
        && bounds.left > (bounds.right - bounds.left) / 3
        && DwmSetWindowAttribute(h, 35, (&color as *const u32).cast(), 4) == 0;
    if !valid {
        ShowWindow(caption, 0);
        show(h, 203, true);
        return;
    }
    let width = (bounds.right - bounds.left) / 3;
    let height = bounds.bottom - bounds.top;
    let x = window.left + bounds.left - width;
    let y = window.top + bounds.top;
    // SHOWWINDOW | NOACTIVATE | NOZORDER
    if SetWindowPos(caption, null_mut(), x, y, width, height, 0x0054) != 0 {
        show(h, 203, false);
        InvalidateRect(caption, null(), 0);
    } else {
        ShowWindow(caption, 0);
        show(h, 203, true);
    }
}
unsafe fn download_tray_hide(h: Hwnd) {
    let Some(download) = progress_selected() else {
        return;
    };
    if let Some(uid) = (*APP)
        .download_tray
        .iter()
        .find_map(|(&uid, &id)| (id == download.id).then_some(uid))
    {
        let mut data = download_tray_data(uid, &download);
        if Shell_NotifyIconW(1, &mut data) != 0 {
            ShowWindow(h, 0);
            return;
        }
        download_tray_remove(uid);
    }
    let Some(uid) = (2..u32::MAX).find(|uid| !(*APP).download_tray.contains_key(uid)) else {
        return;
    };
    let mut data = download_tray_data(uid, &download);
    if !data.icon.is_null() && Shell_NotifyIconW(0, &mut data) != 0 {
        (*APP).download_tray.insert(uid, download.id);
        ShowWindow(h, 0);
    }
}
unsafe fn download_tray_restore(uid: u32) {
    let Some(&id) = (*APP).download_tray.get(&uid) else {
        return;
    };
    download_tray_remove(uid);
    if let Some(index) = (*APP).downloads.iter().position(|d| d.id == id) {
        (*APP).selection = index;
        (*APP).category = -1;
        rebuild_list();
        open_progress();
        present_window((*APP).progress);
    }
}
unsafe fn download_tray_refresh() {
    let entries: Vec<_> = (*APP)
        .download_tray
        .iter()
        .map(|(&uid, &id)| (uid, id))
        .collect();
    for (uid, id) in entries {
        let download = (*APP).downloads.iter().find(|d| d.id == id).cloned();
        match download {
            Some(d) if d.status != Status::Complete => {
                let mut data = download_tray_data(uid, &d);
                if Shell_NotifyIconW(1, &mut data) == 0 {
                    Shell_NotifyIconW(0, &mut data);
                }
            }
            _ => download_tray_remove(uid),
        }
    }
}
unsafe fn tray_apply_style() {
    (*APP).tray_icon = match (*APP).tray_style {
        1 => LoadIconW(GetModuleHandleW(null()), 1usize as *const u16),
        2 => LoadIconW(GetModuleHandleW(null()), 2usize as *const u16),
        _ => null_mut(),
    };
    if (*APP).tray_style == 0 || (*APP).tray_icon.is_null() {
        tray_remove();
        return;
    }
    tray_ensure_icon();
}
unsafe fn tray_ensure_icon() -> bool {
    if (*APP).closing
        || (*APP).exit_requested
        || (*APP).tray_style == 0
        || (*APP).tray_icon.is_null()
    {
        return false;
    }
    let mut data = tray_data();
    (*APP).tray_added =
        Shell_NotifyIconW(1, &mut data) != 0 || Shell_NotifyIconW(0, &mut data) != 0;
    (*APP).tray_added
}
unsafe fn tray_show_main() {
    if !(*APP).main_presented {
        show_main_initial();
    }
    present_window((*APP).main);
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
unsafe fn tray_exit() {
    (*APP).exit_requested = true;
    tray_remove();
    request_shutdown();
}
unsafe fn tray_context_menu() {
    let menu = CreatePopupMenu();
    AppendMenuW(menu, 0, 1, wide(tr((*APP).language, "open")).as_ptr());
    AppendMenuW(menu, 0x800, 0, null());
    AppendMenuW(menu, 0, 2, wide(tr((*APP).language, "exit")).as_ptr());
    let mut point = Point::default();
    GetCursorPos(&mut point);
    SetForegroundWindow((*APP).main);
    let selected = TrackPopupMenu(menu, 0x100 | 0x2, point.x, point.y, 0, (*APP).main, null());
    DestroyMenu(menu);
    PostMessageW((*APP).main, 0, 0, 0);
    match selected {
        1 => tray_show_main(),
        2 => tray_exit(),
        _ => {}
    }
}
unsafe fn tray_callback(event: isize) {
    match event as u32 {
        0x202 | 0x203 => tray_show_main(), // left click / double click
        0x205 => tray_context_menu(),      // right click
        _ => {}
    }
}

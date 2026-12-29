use crate::{engine::*, model::*, transport::*, win32::*};
include!("ui_i18n.rs");
include!("ui_help.rs");
include!("ui_support.rs");
use std::{collections::HashMap, path::PathBuf, time::Instant};
use std::{
    ffi::c_void,
    mem::{size_of, zeroed},
    ptr::{null, null_mut},
};

#[link(name = "dwmapi")]
extern "system" {
    fn DwmGetWindowAttribute(h: Hwnd, a: u32, v: *mut c_void, s: u32) -> i32;
}

#[repr(C)]
#[derive(Clone, Copy)]
struct LogFontW {
    height: i32,
    width: i32,
    escapement: i32,
    orientation: i32,
    weight: i32,
    italic: u8,
    underline: u8,
    strikeout: u8,
    charset: u8,
    out_precision: u8,
    clip_precision: u8,
    quality: u8,
    pitch_and_family: u8,
    face_name: [u16; 32],
}
#[repr(C)]
struct ChooseFontW {
    size: u32,
    owner: Hwnd,
    dc: Handle,
    log_font: *mut LogFontW,
    point_size: i32,
    flags: u32,
    color: u32,
    custom_data: isize,
    hook: Handle,
    template_name: *const u16,
    instance: Handle,
    style: *mut u16,
    font_type: u16,
    alignment: u16,
    size_min: i32,
    size_max: i32,
}
#[repr(C)]
struct OpenFileNameW {
    size: u32,
    owner: Hwnd,
    instance: Handle,
    filter: *const u16,
    custom_filter: *mut u16,
    max_custom_filter: u32,
    filter_index: u32,
    file: *mut u16,
    max_file: u32,
    file_title: *mut u16,
    max_file_title: u32,
    initial_dir: *const u16,
    title: *const u16,
    flags: u32,
    file_offset: u16,
    file_extension: u16,
    default_extension: *const u16,
    custom_data: isize,
    hook: Handle,
    template_name: *const u16,
    reserved: *mut c_void,
    reserved_dword: u32,
    flags_ex: u32,
}
#[link(name = "comdlg32")]
extern "system" {
    #[link_name = "ChooseFontW"]
    fn choose_font_dialog_native(data: *mut ChooseFontW) -> i32;
    #[link_name = "GetOpenFileNameW"]
    fn get_open_file_name_native(data: *mut OpenFileNameW) -> i32;
}
#[link(name = "winmm")]
extern "system" {
    fn PlaySoundW(sound: *const u16, module: Handle, flags: u32) -> i32;
}
#[repr(C)]
struct BrowseInfoW {
    owner: Hwnd,
    root: *mut c_void,
    display_name: *mut u16,
    title: *const u16,
    flags: u32,
    callback: Option<unsafe extern "system" fn(Hwnd, u32, isize, isize) -> i32>,
    param: isize,
    image: i32,
}
#[link(name = "shell32")]
extern "system" {
    fn SHBrowseForFolderW(info: *mut BrowseInfoW) -> *mut c_void;
    fn SHGetPathFromIDListW(pidl: *mut c_void, path: *mut u16) -> i32;
}
include!("ui_categories.rs");
include!("ui_column_sort.rs");
const TOOLTIP_BUTTON_IDS: [i32; 14] = [
    100, 101, 102, 103, 104, 105, 106, 107, 108, 109, 110, 150, 111, 112,
];

#[repr(C)]
struct TooltipToolInfo {
    size: u32,
    flags: u32,
    owner: Hwnd,
    id: usize,
    rect: Rect,
    instance: Handle,
    text: *mut u16,
    data: isize,
    reserved: *mut c_void,
}

const TOOLS: [&str; 11] = [
    "Adicionar",
    "Iniciar",
    "Parar",
    "Parar tudo",
    "Excluir",
    "Excluir...",
    "Opções",
    "Agendar",
    "Iniciar fila",
    "Parar fila",
    "Tema",
];
#[derive(Clone, Copy)]
struct WindowLayout {
    width: i32,
    height: i32,
    style: u32,
    menu: bool,
}
#[derive(Clone, Copy)]
struct Control {
    h: Hwnd,
    parent: Hwnd,
    r: [i32; 4],
    locale_key: Option<&'static str>,
    ltr_alignment_mask: u32,
    ltr_alignment_bits: u32,
}
struct ConfirmationMetadata {
    key: u64,
    job_id: u64,
    url: String,
    deadline: Instant,
}
impl ConfirmationMetadata {
    fn matches(&self, result: &crate::metadata_service::MetadataResult, url: &str) -> bool {
        self.key == result.key
            && self.key == result.generation
            && self.job_id == result.job_id
            && self.url == result.url
            && self.url == url
            && Instant::now() < self.deadline
    }
}
struct App {
    main: Hwnd,
    main_presented: bool,
    progress: Hwnd,
    progress_tray_caption: Hwnd,
    progress_tray_hovered: bool,
    delete_window: Hwnd,
    delete_target: Vec<u64>,
    selected_ids: Vec<u64>,
    pending_delete: std::collections::VecDeque<(u64, bool)>,
    property_windows: HashMap<Hwnd, (u64, Handle)>,
    link_refresh_capture: Option<Hwnd>,
    confirm: Hwnd,
    add_url_window: Hwnd,
    confirm_windows: Vec<Hwnd>,
    suggested_destinations: HashMap<Hwnd, String>,
    pending_browser_headers: HashMap<Hwnd, (String, String)>,
    metadata_service: crate::metadata_service::MetadataService,
    metadata_pending: HashMap<Hwnd, ConfirmationMetadata>,
    metadata_next_key: u64,
    manual_category_selection: HashSet<Hwnd>,
    auto_capture_windows: HashSet<Hwnd>,
    clipboard_auto_capture: bool,
    clipboard_listener_active: bool,
    last_clipboard_candidate: Option<String>,
    cancel_warning: Hwnd,
    cancel_warning_parent: Hwnd,
    capture_rules_baseline: Option<crate::browser_rules::BrowserExclusions>,
    duplicate_window: Hwnd,
    duplicate_parent: Hwnd,
    duplicate_target: Option<u64>,
    duplicate_start: bool,
    duplicate_bypass: Option<String>,
    pending_replacement: Option<(String, String)>,
    replacement_targets: HashMap<u64, String>,
    replacement_failures: HashSet<u64>,
    complete: Hwnd,
    complete_download_id: Option<u64>,
    options: Hwnd,
    options_tab: usize,
    sound_programmatic_update: bool,
    server_exception_window: Hwnd,
    server_exception_edit: Option<usize>,
    server_exceptions: crate::server_connections::Rules,
    site_user_window: Hwnd,
    site_user_edit: Option<usize>,
    site_users: Vec<(String, String, String)>,
    progress_options: Hwnd,
    start_download_options: Hwnd,
    antivirus_options: Hwnd,
    proxy_advanced_window: Hwnd,
    keyboard_window: Hwnd,
    context_menu_window: Hwnd,
    panel_custom_window: Hwnd,
    panel_custom_tab: usize,
    add_format_window: Hwnd,
    add_format_parent: Hwnd,
    exceptions_window: Hwnd,
    address_exceptions_window: Hwnd,
    address_exceptions_baseline: Option<crate::browser_rules::BrowserExclusions>,
    add_address_exception_window: Hwnd,
    add_save_category_window: Hwnd,
    editing_standard_category: isize,
    scheduler: Hwnd,
    torrent_window: Hwnd,
    torrent_jobs: HashMap<u64, TorrentJob>,
    torrent_focus: Option<u64>,
    torrent_displayed_id: Option<u64>,
    torrent_rows: Vec<u64>,
    torrent_history_view: Option<(u64, u64)>,
    torrent_table_updating: bool,
    torrent_dirty: bool,
    torrent_blocked: bool,
    torrent_error: Option<String>,
    list: Hwnd,
    tree: Hwnd,
    connections: Hwnd,
    controls: Vec<Control>,
    window_layouts: HashMap<Hwnd, WindowLayout>,
    window_scales: HashMap<Hwnd, u32>,
    window_locale_keys: Vec<(Hwnd, &'static str)>,
    tooltip_window: Hwnd,
    help_window: Hwnd,
    about_window: Hwnd,
    support_window: Hwnd,
    help_tree: Hwnd,
    help_view: Hwnd,
    help_nodes: Vec<Handle>,
    help_current: usize,
    help_history: Vec<usize>,
    help_ignore_selection: bool,
    help_tree_visible: bool,
    help_rich_edit: bool,
    disabled_tip: Hwnd,
    disabled_tip_ticks: u32,
    disabled_tip_text: Box<[u16]>,
    tooltip_strings: Vec<Box<[u16]>>,
    fonts: Vec<(Hwnd, Handle)>,
    font_preferences: FontPreferences,
    language: u8,
    dark: bool,
    bg: Handle,
    edit_bg: Handle,
    downloads: Vec<Download>,
    selection: usize,
    active: usize,
    menu_labels: Vec<Box<MenuLabel>>,
    root_menu: Handle,
    file_menu: Handle,
    downloads_menu: Handle,
    speed_menu: Handle,
    view_menu: Handle,
    sort_menu: Handle,
    language_menu: Handle,
    sort_mode: usize,
    header_sort: Option<MainHeaderSort>,
    header_sort_descending: bool,
    categories_visible: bool,
    toolbar_large: bool,
    tray_style: u8,
    tray_icon: Handle,
    tray_added: bool,
    download_tray: HashMap<u32, u64>,
    startup_enabled: bool,
    exit_requested: bool,
    find_window: Hwnd,
    speed_window: Hwnd,
    columns_window: Hwnd,
    columns_list: Hwnd,
    columns_refreshing: bool,
    columns_order: Vec<usize>,
    columns_visible: [bool; 12],
    columns_widths: [i32; 12],
    columns_selected: usize,
    search_term: String,
    speed_limiter_enabled: bool,
    speed_limiter_always_start: bool,
    speed_limit_kib: u64,
    visible: Vec<usize>,
    category: isize,
    split: i32,
    dragging: bool,
    tab: usize,
    details: bool,
    progress_normal_details: bool,
    shine: u32,
    show_complete: bool,
    default_connections: u8,
    use_server_creation_date: bool,
    settings_blocked: bool,
    update_window: Hwnd,
    update_release: Option<UpdateRelease>,
    update_events: Option<std::sync::mpsc::Receiver<UpdateEvent>>,
    update_busy: bool,
    update_installer: Option<PathBuf>,
    settings_error: Option<String>,
    remember_limit: bool,
    remembered_limit: Option<u64>,
    remember_path: bool,
    remembered_paths: [String; 7],
    updating: bool,
    jobs: HashMap<u64, RealJob>,
    next_id: u64,
    persistence_dir: PathBuf,
    persistence_dirty: bool,
    persistence_blocked: bool,
    persistence_error: Option<String>,
    volume_quota: std::sync::Arc<crate::volume_quota::VolumeQuota>,
    quota_paused: std::collections::HashSet<u64>,
    queue_plan: QueuePlan,
    queue_dirty: bool,
    queue_blocked: bool,
    queue_error: Option<String>,
    scheduler_selected: u64,
    scheduler_category: usize,
    scheduler_page: usize,
    scheduler_loading: bool,
    queue_name_window: Hwnd,
    queue_context_target: Option<u64>,
    double_click_open: bool,
    requeue_after_stop: HashSet<u64>,
    /// Tasks whose manual start was denied only by a concurrency
    /// limit; promoted automatically when a slot frees, even with
    /// their queue not started. Cleared by manual pause, Parar fila,
    /// removal and actual start. Session-only by design.
    waiting_for_slot: HashSet<u64>,
    last_queue_start: HashMap<u64, u64>,
    last_queue_stop: HashMap<u64, u64>,
    closing: bool,
    startup_consumed: bool,
}
static mut APP: *mut App = null_mut();

include!("ui_controls.rs");

include!("ui_tray.rs");

include!("ui_main_menu.rs");
include!("ui_columns.rs");
include!("ui_main_list.rs");
include!("ui_properties.rs");
include!("ui_progress.rs");
include!("ui_download_dialogs.rs");

include!("ui_options_browser.rs");
include!("ui_options_storage.rs");

include!("ui_options_transfer.rs");

include!("ui_options_window.rs");
include!("ui_drawing.rs");
include!("ui_find_speed.rs");
include!("ui_paint.rs");
include!("ui_main_actions.rs");
include!("ui_commands.rs");
unsafe fn receive_browser_link(value: serde_json::Value) -> bool {
    if (*APP).closing {
        return false;
    }
    let Some((url, filename, request_headers)) =
        crate::browser_bridge::validate_local_payload(&value)
    else {
        return false;
    };
    if capture_refreshed_download_link(url, request_headers.as_deref()) {
        return true;
    }
    let confirm = open_confirm(true);
    if confirm.is_null() {
        return false;
    }
    if filename.is_some() {
        (*APP).auto_capture_windows.insert(confirm);
    }
    if let Some(headers) = request_headers.filter(|headers| !headers.is_empty()) {
        (*APP)
            .pending_browser_headers
            .insert(confirm, (url.to_owned(), headers));
    }
    set_text(item(confirm, 301), url);
    refresh_confirmation_metadata(confirm, url, filename);
    ShowWindow(confirm, 5);
    present_window(confirm);
    true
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
unsafe extern "system" fn proc(h: Hwnd, m: u32, w: usize, l: isize) -> isize {
    if APP.is_null() {
        return DefWindowProcW(h, m, w, l);
    }
    match m {
        message
            if h == (*APP).main
                && TASKBAR_CREATED_MESSAGE != 0
                && message == TASKBAR_CREATED_MESSAGE =>
        {
            (*APP).tray_added = false;
            tray_ensure_icon();
            0
        }
        0x031d if h == (*APP).main => {
            handle_clipboard_update();
            0
        }
        MAGNET_PASTED_MESSAGE => {
            handle_magnet_paste(h, w as Hwnd);
            0
        }
        0x0006 if h == (*APP).options => {
            if (w & 0xffff) != 0 && (*APP).options_tab == 0 && !item(h, 5026).is_null() {
                refresh_browser_registration_status(h);
            }
            DefWindowProcW(h, m, w, l)
        }
        0x02e0 if h == (*APP).main => {
            let suggested = if l != 0 { &*(l as *const Rect) } else { null() };
            apply_window_dpi_change(h, ((w >> 16) & 0xffff) as u32, suggested);
            layout_main();
            apply_toolbar_size();
            0
        }
        0x47 | 0x18 | 0x06 if h == (*APP).progress => {
            let result = DefWindowProcW(h, m, w, l);
            sync_progress_tray_caption(h);
            result
        }
        0x02e0 if h == (*APP).progress => {
            let suggested = if l != 0 { &*(l as *const Rect) } else { null() };
            apply_window_dpi_change(h, ((w >> 16) & 0xffff) as u32, suggested);
            layout_progress(h);
            0
        }
        0x0005 if h == (*APP).torrent_window => {
            layout_torrent(h);
            0
        }
        0x02e0 if h == (*APP).torrent_window => {
            let suggested = if l != 0 { &*(l as *const Rect) } else { null() };
            apply_window_dpi_change(h, ((w >> 16) & 0xffff) as u32, suggested);
            layout_torrent(h);
            0
        }
        0x0005 if h == (*APP).main => {
            if w == 1 {
                save_main_window();
                return 0;
            }
            layout_main();
            apply_toolbar_size();
            0
        }
        0xf => {
            paint(h);
            0
        }
        0x14 if h == (*APP).main => {
            let mut rect = Rect::default();
            GetClientRect(h, &mut rect);
            fill(w as Handle, rect, pal().0);
            1
        }
        0x14 => 1,
        0x4a if h == (*APP).main => 0,
        RESTORE_INSTANCE_MESSAGE if h == (*APP).main => {
            tray_show_main();
            1
        }
        BROWSER_REGISTRATION_DONE if h == (*APP).main => {
            if !(*APP).options.is_null() {
                refresh_browser_registration_status((*APP).options);
            }
            if w != 0 {
                let report = BROWSER_REGISTRATION_RESULT
                    .lock()
                    .ok()
                    .and_then(|mut result| result.take())
                    .unwrap_or_else(|| {
                        "Não foi possível obter o resultado do registro.".to_string()
                    });
                let failed = report.contains(": falha —");
                MessageBoxW(
                    if (*APP).options.is_null() {
                        (*APP).main
                    } else {
                        (*APP).options
                    },
                    wide(&report).as_ptr(),
                    wide("FlowDM").as_ptr(),
                    if failed { 0x30 } else { 0x40 },
                );
            }
            0
        }
        BROWSE_SOUND_EVENT_MESSAGE if h == (*APP).options => {
            browse_sound_for_row(h, w);
            0
        }
        TRAY_CALLBACK_MESSAGE if h == (*APP).main => {
            tray_callback(l);
            0
        }
        DOWNLOAD_TRAY_CALLBACK_MESSAGE if h == (*APP).main => {
            if matches!(l as u32, 0x202 | 0x203) {
                download_tray_restore(w as u32);
            }
            0
        }
        0x2c => {
            let d = &mut *(l as *mut MeasureItem);
            if h == (*APP).torrent_window && d.kind == 2 && d.id == 707 {
                d.height = torrent_content_item_height(h);
                return 1;
            }
            if d.kind == 1 && d.data != 0 {
                let info = &*(d.data as *const MenuLabel);
                // Measure the selected font instead of assuming Latin glyph widths.
                let dc = GetDC(h);
                let old_font = SelectObject(dc, font(h));
                let mut measured = Rect::default();
                let text = wide(&info.text);
                DrawTextW(dc, text.as_ptr(), -1, &mut measured, 0x400 | 0x20);
                SelectObject(dc, old_font);
                ReleaseDC(h, dc);
                let padding = sc(h, if info.root { 16 } else { 56 });
                d.width = (measured.right - measured.left + padding).max(if info.root {
                    0
                } else {
                    sc(h, 230)
                }) as u32;
                d.height = sc(h, if info.root { 23 } else { 27 }) as u32;
                return 1;
            }
            0
        }
        0x2b => {
            let d = &*(l as *const DrawItem);
            if d.ctl_type == 1 {
                menu_draw(d);
            } else if h == (*APP).torrent_window && d.ctl_type == 2 && d.ctl_id == 707 {
                draw_torrent_content_item(h, d);
            } else if h == (*APP).scheduler && d.ctl_id == 601 {
                draw_queue_item(d);
            } else {
                draw_button(d);
            }
            1
        }
        0x111 => {
            let id = (w & 0xffff) as i32;
            let code = (w >> 16) as u32;
            if (*APP).property_windows.contains_key(&h)
                && matches!(id, 1968 | 1969 | 1980 | 1983 | 1984)
            {
                properties_command(h, id);
                return 0;
            }
            if (*APP).confirm_windows.contains(&h) && id == 301 && code == 0x300 {
                let url = get_text(item(h, 301));
                refresh_confirmation_metadata(h, &url, None);
            }
            if (*APP).confirm_windows.contains(&h) && id == 306 && code == 0x300 {
                if (*APP).suggested_destinations.contains_key(&h)
                    && !automatic_confirmation_destination(h)
                {
                    (*APP).suggested_destinations.remove(&h);
                    cancel_confirmation_metadata(h);
                }
            }
            if (*APP).confirm_windows.contains(&h) && id == 303 && (code == 1 || code == 9) {
                (*APP).manual_category_selection.insert(h);
                let destination = get_text(item(h, 306));
                if let Some(name) = Path::new(&destination).file_name().and_then(|n| n.to_str()) {
                    update_named_destination(h, name);
                }
            }
            command(h, id, code);
            0
        }
        0x4e => notify(l),
        0x133 | 0x134 | 0x135 | 0x138 => {
            if h == (*APP).help_window || h == (*APP).about_window {
                SetBkColor(w as Handle, 0xffffff);
                SetTextColor(w as Handle, 0x161616);
                return GetStockObject(0) as isize; // WHITE_BRUSH
            }
            let (bg, _, _, fg, _) = pal();
            if (h == (*APP).cancel_warning
                && (l as Hwnd == item(h, 1827) || l as Hwnd == item(h, 1828)))
                || (h == (*APP).update_window && l as Hwnd == item(h, 19202))
            {
                SetTextColor(
                    w as Handle,
                    if (*APP).dark { 0x00ffb366 } else { 0x00cc6600 },
                );
                SetBkColor(w as Handle, bg);
                return (*APP).bg as isize;
            }
            if h == (*APP).update_window
                && l as Hwnd == item(h, 19215)
                && get_text(l as Hwnd) == "✓"
            {
                SetTextColor(w as Handle, 0x0038b86b);
                SetBkColor(w as Handle, bg);
                return (*APP).bg as isize;
            }
            let file_types_edit =
                h == (*APP).options && (l as Hwnd == item(h, 5102) || l as Hwnd == item(h, 5105));
            let is_edit = m == 0x133 || m == 0x134 || file_types_edit;
            SetTextColor(w as Handle, fg);
            SetBkColor(
                w as Handle,
                if is_edit {
                    if (*APP).dark {
                        0x303030
                    } else {
                        0xffffff
                    }
                } else {
                    bg
                },
            );
            if is_edit {
                (*APP).edit_bg as isize
            } else {
                (*APP).bg as isize
            }
        }
        5 => {
            if h == (*APP).progress && w != 1 {
                if w == 0 && (*APP).progress_normal_details != (*APP).details {
                    fit_progress_normal(h);
                }
                layout_progress(h);
            }
            if h == (*APP).main {
                if w == 1 && (*APP).tray_style != 0 {
                    ShowWindow(h, 0);
                }
                layout_main();
            }
            if h == (*APP).help_window {
                help_layout();
            }
            0
        }
        0x24 => {
            if h == (*APP).progress {
                let mm = &mut *(l as *mut MinMax);
                let mut bounds = Rect {
                    left: 0,
                    top: 0,
                    right: sc(h, 820),
                    bottom: sc(h, if (*APP).details { 690 } else { 375 }),
                };
                AdjustWindowRectExForDpi(&mut bounds, PROGRESS_STYLE, 0, 0x00040000, dpi(h));
                mm.min_track = Point {
                    x: bounds.right - bounds.left,
                    y: bounds.bottom - bounds.top,
                };
            }
            if h == (*APP).torrent_window {
                let mm = &mut *(l as *mut MinMax);
                mm.min_track = Point {
                    x: sc(h, 1150) + 16,
                    y: sc(h, 750) + 40,
                };
            }
            if h == (*APP).main {
                let mm = &mut *(l as *mut MinMax);
                mm.min_track = Point {
                    x: sc(h, 970),
                    y: sc(h, 420),
                };
            }
            0
        }
        0x2e0 => {
            let suggested = if l != 0 { &*(l as *const Rect) } else { null() };
            apply_window_dpi_change(h, ((w >> 16) & 0xffff) as u32, suggested);
            0
        }
        0x201 => {
            if h == (*APP).main {
                let x = (l as i16) as i32 * 96 / dpi(h) as i32;
                if (x - (*APP).split).abs() < 6 {
                    (*APP).dragging = true;
                    SetCapture(h);
                }
            }
            0
        }
        0x200 => {
            if h == (*APP).main && (*APP).dragging {
                (*APP).split = (l as i16) as i32 * 96 / dpi(h) as i32;
                layout_main();
                InvalidateRect(h, null(), 0);
            }
            0
        }
        0x202 => {
            if (*APP).dragging {
                (*APP).dragging = false;
                ReleaseCapture();
            }
            0
        }
        0x113 => {
            if h == (*APP).main {
                // Item 10: idle cadence. With nothing running, poll four
                // times a second instead of twenty; active downloads keep
                // the fast 50 ms tick for smooth progress.
                let active = (*APP).downloads.iter().any(|d| d.status == Status::Running)
                    || torrent_any_active();
                static mut TIMER_MS: u32 = 50;
                let want = if active { 50 } else { 250 };
                if TIMER_MS != want {
                    TIMER_MS = want;
                    SetTimer(h, 1, want, null_mut());
                }
                crate::browser_ipc::poll(|value| receive_browser_link(value));
                poll_confirmation_metadata();
                let was_closing = (*APP).closing;
                poll_update();
                // An update can complete shutdown and destroy the window inside this poll.
                if !was_closing && (*APP).closing {
                    return 0;
                }
                poll_disabled_tooltip();
                (*APP).shine = (*APP).shine.wrapping_add(1);
                let previous = progress_selected().map(|d| d.status);
                poll_real();
                poll_torrent();
                if (*APP).shine % 20 == 0 && (*APP).torrent_dirty && !(*APP).closing {
                    if let Err(e) = torrent_save() {
                        set_text(
                            item(h, 13),
                            &ui_format("Falha ao salvar torrents: {e}", &[format!("{}", e)]),
                        );
                    }
                }
                if (*APP).shine % 20 == 0 {
                    queue_tick();
                    if !(*APP).tray_added {
                        tray_ensure_icon();
                    }
                    download_tray_refresh();
                }
                if (*APP).shine % 20 == 0 && (*APP).persistence_dirty && !(*APP).closing {
                    if let Err(e) = save_persisted_downloads() {
                        set_text(
                            item(h, 13),
                            &ui_format("Falha ao salvar histórico: {e}", &[format!("{}", e)]),
                        );
                    }
                }
                if (*APP).shine % 20 == 0 && (*APP).queue_dirty && !(*APP).closing {
                    if let Err(e) = queue_save() {
                        set_text(
                            item(h, 13),
                            &ui_format("Falha ao salvar filas: {e}", &[format!("{}", e)]),
                        );
                    }
                }
                if (*APP).closing
                    && (*APP).jobs.values().all(|j| j.worker.is_none())
                    && (*APP).torrent_jobs.values().all(|j| j.worker.is_none())
                {
                    finish_persisted_shutdown(h);
                    return 0;
                }
                for d in &mut (*APP).downloads {
                    d.tick(50);
                }
                if (*APP).shine % 5 == 0 {
                    update_progress();
                    update_list();
                    update_controls();
                }
                let p = (*APP).progress;
                if !p.is_null() && IsWindowVisible(p) != 0 && IsIconic(p) == 0 {
                    let (width, _) = progress_dimensions(p);
                    let r = boxr(p, 20, 289, width - 40, 24);
                    InvalidateRect(p, &r, 0);
                    if (*APP).details {
                        let r = boxr(p, 20, 394, width - 40, 10);
                        InvalidateRect(p, &r, 0);
                    }
                }
                if previous == Some(Status::Running)
                    && progress_selected().map(|d| d.status) == Some(Status::Complete)
                {
                    if let Some(download) = progress_selected()
                        .filter(|download| download.real && !torrent_source(&download.url))
                    {
                        if let Err(error) = launch_configured_antivirus(
                            &(*APP).persistence_dir,
                            Path::new(&download.destination),
                        ) {
                            MessageBoxW(h, wide(&format!("O download terminou, mas a verificação antivírus não pôde iniciar: {error}")).as_ptr(), wide("FlowDM").as_ptr(), 0x30);
                        }
                    }
                    close_window(p);
                    if (*APP).show_complete {
                        open_complete();
                    }
                }
            }
            0
        }
        0x10 => {
            if (*APP).auto_capture_windows.contains(&h) {
                cancel_auto_capture_confirmation(h);
            } else {
                close_window(h);
            }
            0
        }
        2 => {
            if let Some((_, icon)) = (*APP).property_windows.remove(&h) {
                if !icon.is_null() {
                    DestroyIcon(icon);
                }
                if (*APP).link_refresh_capture == Some(h) {
                    (*APP).link_refresh_capture = None;
                }
                (*APP).pending_browser_headers.remove(&h);
            }
            (*APP).controls.retain(|c| c.parent != h);
            (*APP).window_locale_keys.retain(|(window, _)| *window != h);
            if let Some(i) = (*APP).fonts.iter().position(|(win, _)| *win == h) {
                let (_, f) = (*APP).fonts.remove(i);
                DeleteObject(f);
            }
            if h == (*APP).help_window {
                (*APP).help_window = null_mut();
                (*APP).help_tree = null_mut();
                (*APP).help_view = null_mut();
                (*APP).help_nodes.clear();
                (*APP).help_history.clear();
            }
            if h == (*APP).support_window {
                (*APP).support_window = null_mut();
            }
            if h == (*APP).about_window {
                (*APP).about_window = null_mut();
            }
            if h == (*APP).add_url_window {
                (*APP).add_url_window = null_mut();
            }
            if h == (*APP).main {
                if (*APP).clipboard_listener_active {
                    let _ = set_clipboard_capture_listener(false);
                }
                let icons: Vec<_> = (*APP).download_tray.keys().copied().collect();
                for uid in icons {
                    download_tray_remove(uid);
                }
                tray_remove();
                category_icons::release();
                KillTimer(h, 1);
                PostQuitMessage(0);
            }
            if h == (*APP).progress {
                if !(*APP).progress_tray_caption.is_null() {
                    DestroyWindow((*APP).progress_tray_caption);
                    (*APP).progress_tray_caption = null_mut();
                }
                (*APP).progress_tray_hovered = false;
                (*APP).progress = null_mut();
                (*APP).connections = null_mut();
            }
            if h == (*APP).delete_window {
                (*APP).delete_window = null_mut();
                (*APP).delete_target.clear();
                EnableWindow((*APP).main, 1);
            }
            if (*APP).confirm_windows.contains(&h) {
                if let Some(pending) = (*APP).metadata_pending.remove(&h) {
                    (*APP).metadata_service.cancel_key(pending.key);
                }
                (*APP).confirm_windows.retain(|&window| window != h);
                (*APP).auto_capture_windows.remove(&h);
                (*APP).suggested_destinations.remove(&h);
                (*APP).pending_browser_headers.remove(&h);
                (*APP).manual_category_selection.remove(&h);
                if (*APP).confirm == h {
                    (*APP).confirm = (*APP).confirm_windows.last().copied().unwrap_or(null_mut());
                }
                if (*APP).confirm_windows.is_empty() {
                    EnableWindow((*APP).main, 1);
                }
            }
            if h == (*APP).duplicate_window {
                (*APP).duplicate_window = null_mut();
                let parent = (*APP).duplicate_parent;
                (*APP).duplicate_parent = null_mut();
                (*APP).duplicate_target = None;
                if !parent.is_null() {
                    EnableWindow(parent, 1);
                    present_window(parent);
                }
            }
            if h == (*APP).cancel_warning {
                (*APP).cancel_warning = null_mut();
                let parent = (*APP).cancel_warning_parent;
                (*APP).cancel_warning_parent = null_mut();
                if !parent.is_null() {
                    EnableWindow(parent, 1);
                    present_window(parent);
                }
            }
            if h == (*APP).complete {
                (*APP).complete = null_mut();
                (*APP).complete_download_id = None;
            }
            if h == (*APP).options {
                (*APP).options = null_mut();
                (*APP).capture_rules_baseline = None;
            }
            if h == (*APP).server_exception_window {
                (*APP).server_exception_window = null_mut();
                (*APP).server_exception_edit = None;
            }
            if h == (*APP).site_user_window {
                (*APP).site_user_window = null_mut();
                (*APP).site_user_edit = None;
                if !(*APP).options.is_null() {
                    EnableWindow((*APP).options, 1);
                }
            }
            if h == (*APP).torrent_window {
                (*APP).torrent_window = null_mut();
                (*APP).torrent_displayed_id = None;
                (*APP).torrent_rows.clear();
                (*APP).torrent_history_view = None;
            }
            if h == (*APP).scheduler {
                (*APP).scheduler = null_mut();
            }
            if h == (*APP).queue_name_window {
                (*APP).queue_name_window = null_mut();
                (*APP).queue_context_target = None;
            }
            if h == (*APP).find_window {
                (*APP).find_window = null_mut();
            }
            if h == (*APP).speed_window {
                (*APP).speed_window = null_mut();
            }
            if h == (*APP).columns_window {
                (*APP).columns_window = null_mut();
                (*APP).columns_list = null_mut();
                (*APP).columns_refreshing = false;
                let (order, visible, widths) = read_columns(&(*APP).persistence_dir);
                (*APP).columns_order = order;
                (*APP).columns_visible = visible;
                (*APP).columns_widths = widths;
                apply_columns();
                EnableWindow((*APP).main, 1);
            }
            0
        }
        _ => DefWindowProcW(h, m, w, l),
    }
}
pub fn run() {
    unsafe {
        SetProcessDpiAwarenessContext(-4);
        TASKBAR_CREATED_MESSAGE = RegisterWindowMessageW(wide("TaskbarCreated").as_ptr());
        let Some(_persistence_lock) = acquire_persistence_lock() else {
            return;
        };
        let start_in_tray = startup_has_flag("--tray");
        let ic = InitControls {
            size: size_of::<InitControls>() as u32,
            flags: 0x4000 | 0xff,
        };
        InitCommonControlsEx(&ic);
        APP = Box::into_raw(Box::new(App {
            main: null_mut(),
            main_presented: false,
            progress: null_mut(),
            progress_tray_caption: null_mut(),
            progress_tray_hovered: false,
            delete_window: null_mut(),
            delete_target: Vec::new(),
            selected_ids: Vec::new(),
            pending_delete: std::collections::VecDeque::new(),
            property_windows: HashMap::new(),
            link_refresh_capture: None,
            confirm: null_mut(),
            add_url_window: null_mut(),
            confirm_windows: Vec::new(),
            suggested_destinations: HashMap::new(),
            pending_browser_headers: HashMap::new(),
            metadata_service: crate::metadata_service::MetadataService::new(Default::default()),
            metadata_pending: HashMap::new(),
            metadata_next_key: 1,
            manual_category_selection: HashSet::new(),
            auto_capture_windows: HashSet::new(),
            clipboard_auto_capture: false,
            clipboard_listener_active: false,
            last_clipboard_candidate: None,
            cancel_warning: null_mut(),
            cancel_warning_parent: null_mut(),
            capture_rules_baseline: None,
            duplicate_window: null_mut(),
            duplicate_parent: null_mut(),
            duplicate_target: None,
            duplicate_start: false,
            duplicate_bypass: None,
            pending_replacement: None,
            replacement_targets: HashMap::new(),
            replacement_failures: HashSet::new(),
            complete: null_mut(),
            complete_download_id: None,
            options: null_mut(),
            options_tab: 0,
            sound_programmatic_update: false,
            server_exception_window: null_mut(),
            server_exception_edit: None,
            server_exceptions: Vec::new(),
            site_user_window: null_mut(),
            site_user_edit: None,
            site_users: Vec::new(),
            progress_options: null_mut(),
            start_download_options: null_mut(),
            antivirus_options: null_mut(),
            proxy_advanced_window: null_mut(),
            keyboard_window: null_mut(),
            context_menu_window: null_mut(),
            panel_custom_window: null_mut(),
            panel_custom_tab: 0,
            add_format_window: null_mut(),
            add_format_parent: null_mut(),
            exceptions_window: null_mut(),
            address_exceptions_window: null_mut(),
            address_exceptions_baseline: None,
            add_address_exception_window: null_mut(),
            add_save_category_window: null_mut(),
            editing_standard_category: -1,
            scheduler: null_mut(),
            torrent_window: null_mut(),
            torrent_jobs: HashMap::new(),
            torrent_focus: None,
            torrent_displayed_id: None,
            torrent_rows: Vec::new(),
            torrent_history_view: None,
            torrent_table_updating: false,
            torrent_dirty: false,
            torrent_blocked: false,
            torrent_error: None,
            list: null_mut(),
            tree: null_mut(),
            connections: null_mut(),
            controls: vec![],
            window_layouts: HashMap::new(),
            window_scales: HashMap::new(),
            window_locale_keys: vec![],
            tooltip_window: null_mut(),
            help_window: null_mut(),
            about_window: null_mut(),
            support_window: null_mut(),
            help_tree: null_mut(),
            help_view: null_mut(),
            help_nodes: vec![],
            help_current: 0,
            help_history: vec![],
            help_ignore_selection: false,
            help_tree_visible: true,
            help_rich_edit: false,
            disabled_tip: null_mut(),
            disabled_tip_ticks: 0,
            disabled_tip_text: vec![0].into_boxed_slice(),
            tooltip_strings: vec![],
            fonts: vec![],
            font_preferences: FontPreferences::default(),
            language: 28,
            dark: true,
            bg: CreateSolidBrush(0x383838),
            edit_bg: CreateSolidBrush(0x303030),
            downloads: Vec::new(),
            selection: usize::MAX,
            active: 0,
            menu_labels: Vec::new(),
            root_menu: null_mut(),
            file_menu: null_mut(),
            downloads_menu: null_mut(),
            speed_menu: null_mut(),
            view_menu: null_mut(),
            sort_menu: null_mut(),
            language_menu: null_mut(),
            sort_mode: 0,
            header_sort: None,
            header_sort_descending: false,
            categories_visible: true,
            toolbar_large: true,
            tray_style: 1,
            tray_icon: null_mut(),
            tray_added: false,
            download_tray: HashMap::new(),
            startup_enabled: false,
            exit_requested: false,
            find_window: null_mut(),
            speed_window: null_mut(),
            columns_window: null_mut(),
            columns_list: null_mut(),
            columns_refreshing: false,
            columns_order: (0..12).collect(),
            columns_visible: DEFAULT_COLUMN_VISIBILITY,
            columns_widths: DEFAULT_COLUMN_WIDTHS,
            columns_selected: 0,
            search_term: String::new(),
            speed_limiter_enabled: false,
            speed_limiter_always_start: false,
            speed_limit_kib: 512,
            visible: vec![],
            category: -1,
            split: 220,
            dragging: false,
            tab: 0,
            details: true,
            progress_normal_details: true,
            shine: 0,
            show_complete: true,
            default_connections: 8,
            use_server_creation_date: false,
            settings_blocked: false,
            update_window: null_mut(),
            update_release: None,
            update_events: None,
            update_busy: false,
            update_installer: None,
            settings_error: None,
            remember_limit: false,
            remembered_limit: None,
            remember_path: true,
            remembered_paths: std::array::from_fn(|_| {
                default_folder().to_string_lossy().into_owned()
            }),
            updating: false,
            jobs: HashMap::new(),
            next_id: 1,
            persistence_dir: default_persistence_dir(),
            persistence_dirty: false,
            persistence_blocked: false,
            persistence_error: None,
            volume_quota: std::sync::Arc::new(crate::volume_quota::VolumeQuota::open(
                &default_persistence_dir(),
            )),
            quota_paused: std::collections::HashSet::new(),
            queue_plan: QueuePlan::new(&default_folder()),
            queue_dirty: false,
            queue_blocked: false,
            queue_error: None,
            scheduler_selected: 1,
            scheduler_category: 0,
            scheduler_page: 0,
            scheduler_loading: false,
            queue_name_window: null_mut(),
            queue_context_target: None,
            double_click_open: false,
            requeue_after_stop: HashSet::new(),
            waiting_for_slot: HashSet::new(),
            last_queue_start: HashMap::new(),
            last_queue_stop: HashMap::new(),
            closing: false,
            startup_consumed: false,
        }));
        let class = wide("FluxoDM.Native");
        let wc = WndClass {
            style: 8,
            proc: Some(proc),
            cls: 0,
            wnd: 0,
            instance: GetModuleHandleW(null()),
            icon: LoadIconW(GetModuleHandleW(null()), 1usize as *const u16),
            cursor: LoadCursorW(null_mut(), 32512usize as *const u16),
            // Dark class background: windows must not flash white before
            // the first paint in the dark theme (0.1.7 item 09).
            background: CreateSolidBrush(0x383838),
            menu: null(),
            name: class.as_ptr(),
        };
        if RegisterClassW(&wc) == 0 {
            return;
        }
        load_persisted_downloads();
        load_replacement_targets();
        recover_completed_replacements();
        let ledger_pauses: std::collections::HashSet<_> =
            (*APP).volume_quota.paused_ids().into_iter().collect();
        for d in &mut (*APP).downloads {
            if d.pause_reason == PauseReason::Quota && !ledger_pauses.contains(&d.id) {
                // The ledger may already have recorded an explicit manual stop.
                d.pause_reason = PauseReason::Manual;
                (*APP).persistence_dirty = true;
            }
        }
        (*APP).quota_paused = (*APP)
            .downloads
            .iter()
            .filter(|d| d.status == Status::Paused && d.pause_reason == PauseReason::Quota)
            .map(|d| d.id)
            .collect();
        if let Err(error) = (*APP).volume_quota.retain_paused_ids(&(*APP).quota_paused) {
            (*APP).settings_error = Some(error.to_string());
        }
        // Torrents first: queue reconcile/startup must see them so their
        // assignments survive and start-on-launch queues can resume them.
        torrent_load();
        queue_load();
        restore_user_settings();
        (*APP).clipboard_auto_capture = read_clipboard_capture_preference(&(*APP).persistence_dir);
        (*APP).double_click_open =
            std::fs::read_to_string((*APP).persistence_dir.join("double-click-action.txt"))
                .ok()
                .as_deref()
                == Some("open");
        UI_LANGUAGE.store((*APP).language, std::sync::atomic::Ordering::Relaxed);
        let font_preferences_error = match read_font_preferences(&(*APP).persistence_dir) {
            Ok(Some(preferences)) => {
                (*APP).font_preferences = preferences;
                None
            }
            Ok(None) => None,
            Err(error) => Some(error.to_string()),
        };
        let (column_order, column_visible, column_widths) = read_columns(&(*APP).persistence_dir);
        (*APP).columns_order = column_order;
        (*APP).columns_visible = column_visible;
        (*APP).columns_widths = column_widths;
        (*APP).tray_style = read_tray_style(&(*APP).persistence_dir);
        // A hidden startup must always leave a way to restore the window. Keep
        // this fallback in memory only; do not rewrite the user's tray setting.
        if start_in_tray && (*APP).tray_style == 0 {
            (*APP).tray_style = 1;
        }
        (*APP).startup_enabled = startup_is_enabled();
        create_main();
        if (*APP).clipboard_auto_capture {
            if let Err(error) = set_clipboard_capture_listener(true) {
                MessageBoxW(
                    (*APP).main,
                    wide(&format!(
                        "O monitoramento da área de transferência não pôde ser ativado: {error}"
                    ))
                    .as_ptr(),
                    wide("FlowDM").as_ptr(),
                    0x30,
                );
            }
        }
        crate::browser_ipc::start();
        check_for_update(false);
        if let Some(error) = (*APP).volume_quota.error() {
            set_text(item((*APP).main, 13), &error);
        }
        if let Some(error) = font_preferences_error {
            MessageBoxW((*APP).main, wide(&ui_format("As preferencias de fonte nao puderam ser carregadas; o arquivo foi preservado e a fonte padrao sera usada.\\n{error}", &[format!("{}", error)])).as_ptr(),
                wide("FlowDM — gerenciador de downloads").as_ptr(), 0x30);
        }
        tray_apply_style();
        update_controls();
        if (!start_in_tray && !startup_has_flag("--host-spawn"))
            || (start_in_tray && !(*APP).tray_added)
        {
            show_main_initial();
        }
        if let Some(error) = &(*APP).persistence_error {
            let message = ui_format("O histórico anterior não pôde ser carregado: {error}\\n\\nO arquivo original foi preservado e a gravação automática está bloqueada para evitar perda dos dados.", &[format!("{}", error)]);
            MessageBoxW(
                (*APP).main,
                wide(&message).as_ptr(),
                wide(ui_text("FlowDM — histórico inválido")).as_ptr(),
                0x30,
            );
        }
        if let Some(error) = &(*APP).torrent_error {
            let message=ui_format("Historico Torrent invalido: {error}\\nO arquivo foi preservado; gravacao automatica bloqueada.", &[format!("{}", error)]);
            MessageBoxW(
                (*APP).main,
                wide(&message).as_ptr(),
                wide(ui_text("FlowDM - Torrent")).as_ptr(),
                0x30,
            );
        }
        if let Some(error) = &(*APP).settings_error {
            let message=ui_format("Configuracoes do FlowDM invalidas: {error}\nO arquivo original foi preservado. Ajustes nao serao gravados ate correcao manual.", &[format!("{}", error)]);
            MessageBoxW(
                (*APP).main,
                wide(&message).as_ptr(),
                wide(ui_text("FlowDM - configuracoes")).as_ptr(),
                0x30,
            );
        }
        if let Some(error) = &(*APP).queue_error {
            let message = ui_format("As filas anteriores não puderam ser carregadas: {error}\\nO arquivo original foi preservado e a gravação de filas foi bloqueada.", &[format!("{}", error)]);
            MessageBoxW(
                (*APP).main,
                wide(&message).as_ptr(),
                wide(ui_text("FlowDM — filas inválidas")).as_ptr(),
                0x30,
            );
        }
        if let Some(source) = startup_argument("--torrent") {
            open_torrent();
            if pasted_magnet(&source).is_some() {
                torrent_command((*APP).torrent_window, 704);
            }
        }
        if let Some(url) = startup_argument("--url") {
            if pasted_magnet(&url).is_some() {
                open_torrent_with_source(&url);
            } else {
                open_confirm(false);
            }
        }
        let mut m: Msg = zeroed();
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
            if m.message == 0x100 {
                let ctrl = GetKeyState(0x11) < 0;
                if ctrl && m.wp == 0x4e && (*APP).confirm.is_null() {
                    open_confirm(false);
                    continue;
                }
                if ctrl && m.wp == 0x54 {
                    command((*APP).main, 110, 0);
                    continue;
                }
                if ctrl && m.wp == 0x46 {
                    open_find_dialog();
                    continue;
                }
                if m.wp == 0x72 {
                    find_next();
                    continue;
                }
                if ctrl && m.wp == 9 && !(*APP).progress.is_null() {
                    (*APP).tab = ((*APP).tab + 1) % 3;
                    tab_visibility();
                    continue;
                }
                if m.wp == 0x1b {
                    let focused_confirm = focused_confirmation();
                    let h = if !(*APP).duplicate_window.is_null() {
                        (*APP).duplicate_window
                    } else if !(*APP).cancel_warning.is_null() {
                        (*APP).cancel_warning
                    } else if !focused_confirm.is_null() {
                        focused_confirm
                    } else if !(*APP).options.is_null() {
                        (*APP).options
                    } else if !(*APP).scheduler.is_null() {
                        (*APP).scheduler
                    } else if !(*APP).find_window.is_null() {
                        (*APP).find_window
                    } else if !(*APP).speed_window.is_null() {
                        (*APP).speed_window
                    } else if !(*APP).complete.is_null() {
                        (*APP).complete
                    } else {
                        (*APP).progress
                    };
                    if !h.is_null() {
                        close_window(h);
                        continue;
                    }
                }
                if m.wp == 0xd {
                    let confirm = focused_confirmation();
                    if !confirm.is_null() {
                        accept_download(confirm, true);
                        continue;
                    } else if GetFocus() == (*APP).list {
                        open_progress();
                        continue;
                    }
                }
                if m.wp == 0x2e && GetFocus() == (*APP).list {
                    command((*APP).main, 104, 0);
                    continue;
                }
            }
            let mut dialogs = (*APP).confirm_windows.clone();
            dialogs.extend([
                (*APP).torrent_window,
                (*APP).progress,
                (*APP).complete,
                (*APP).cancel_warning,
                (*APP).duplicate_window,
                (*APP).options,
                (*APP).scheduler,
                (*APP).find_window,
                (*APP).speed_window,
                (*APP).find_window,
                (*APP).speed_window,
                (*APP).main,
            ]);
            if dialogs
                .iter()
                .any(|&h| !h.is_null() && IsDialogMessageW(h, &mut m) != 0)
            {
                continue;
            }
            TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        let app = Box::from_raw(APP);
        DeleteObject(app.bg);
        DeleteObject(app.edit_bg);
        APP = null_mut();
    }
}

include!("ui_subclasses.rs");
struct RealJob {
    worker: Option<Worker>,
    state: Option<TransferState>,
    rate_epoch: Instant,
    rate_window: RateWindow,
}
include!("ui_confirmation_metadata.rs");
include!("ui_http_jobs.rs");

include!("ui_file_actions.rs");
include!("ui_browser_warning.rs");
include!("ui_browser_rules.rs");
include!("ui_duplicate.rs");
include!("ui_delete.rs");
include!("ui_settings.rs");
include!("ui_update.rs");
include!("ui_clipboard.rs");
include!("ui_torrent.rs");
include!("ui_persistence.rs");
include!("ui_queues.rs");

mod category_icons {
    include!("category_icons.rs");
}

include!("ui_localized_dialogs.rs");

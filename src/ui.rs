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
#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct CustomSaveCategory {
    name: String,
    extensions: String,
    auto_sites: bool,
    sites: String,
    folder: String,
    remember_last_path: bool,
}

const CATS: [&str; 7] = [
    "Geral",
    "Compactados",
    "Documentos",
    "Música",
    "Programas",
    "Vídeo",
    "Torrents",
];
fn category_text(index: usize) -> &'static str {
    match index {
        0 => tr(unsafe { (*APP).language }, "general"),
        1 => tr(unsafe { (*APP).language }, "compressed"),
        2 => tr(unsafe { (*APP).language }, "documents"),
        3 => tr(unsafe { (*APP).language }, "music"),
        4 => tr(unsafe { (*APP).language }, "programs"),
        5 => tr(unsafe { (*APP).language }, "video"),
        _ => tr(unsafe { (*APP).language }, "torrents"),
    }
}
const FOLDERS: [&str; 7] = [
    "Downloads",
    "Compressed",
    "Documents",
    "Music",
    "Programs",
    "Video",
    "Torrents",
];
const DEFAULT_CATEGORY_EXTENSIONS: [&str; 7] = [
    "",
    "zip rar r0* r1* arj gz sit sitx sea ace bz2 7z",
    "doc pdf ppt pps docx pptx",
    "mp3 wav wma mpa ram ra aac aif m4a tsa",
    "exe msi",
    "avi mpg mpe mpeg asf wmv mov qt rm mp4 flv m4v webm ogv ogg mkv ts tsv",
    "",
];
#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct StandardCategoryOverride {
    index: usize,
    extensions: String,
    auto_sites: bool,
    sites: String,
}
fn category_overrides_path() -> PathBuf {
    unsafe { (*APP).persistence_dir.join("save-category-overrides.json") }
}
fn load_category_overrides() -> Vec<StandardCategoryOverride> {
    std::fs::read(category_overrides_path())
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}
fn save_category_overrides(values: &[StandardCategoryOverride]) -> bool {
    serde_json::to_vec_pretty(values)
        .ok()
        .map(|bytes| std::fs::write(category_overrides_path(), bytes).is_ok())
        .unwrap_or(false)
}
fn category_properties(index: usize) -> (String, bool, String) {
    if let Some(value) = load_category_overrides()
        .into_iter()
        .find(|value| value.index == index)
    {
        (value.extensions, value.auto_sites, value.sites)
    } else {
        (
            DEFAULT_CATEGORY_EXTENSIONS
                .get(index)
                .copied()
                .unwrap_or("")
                .to_string(),
            false,
            String::new(),
        )
    }
}
const MAIN_FOOTER_HEIGHT: i32 = 24;
fn headings() -> &'static [&'static str; 12] {
    static HEADINGS: std::sync::OnceLock<Vec<[&'static str; 12]>> = std::sync::OnceLock::new();
    let all = HEADINGS.get_or_init(|| {
        (0..LANGUAGES.len())
            .map(|i| {
                [
                    tr(i as u8, "filename"),
                    tr(i as u8, "queue"),
                    tr(i as u8, "size"),
                    tr(i as u8, "progress"),
                    tr(i as u8, "remaining"),
                    tr(i as u8, "transfer_rate"),
                    tr(i as u8, "last_attempt"),
                    tr(i as u8, "description"),
                    tr(i as u8, "start_date"),
                    tr(i as u8, "path"),
                    tr(i as u8, "reference"),
                    tr(i as u8, "web_page"),
                ]
            })
            .collect()
    });
    &all[active_language() as usize]
}
const DEFAULT_COLUMN_WIDTHS: [i32; 12] =
    [240, 120, 95, 105, 110, 145, 155, 230, 135, 320, 220, 260];
const DEFAULT_COLUMN_VISIBILITY: [bool; 12] = [
    true, true, true, true, true, true, true, true, false, false, false, false,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MainHeaderSort {
    Name,
    Size,
    Progress,
    Remaining,
    TransferRate,
    LastAttempt,
}

fn main_header_sort_for_column(column: i32) -> Option<MainHeaderSort> {
    match column {
        0 => Some(MainHeaderSort::Name),
        2 => Some(MainHeaderSort::Size),
        3 => Some(MainHeaderSort::Progress),
        4 => Some(MainHeaderSort::Remaining),
        5 => Some(MainHeaderSort::TransferRate),
        6 => Some(MainHeaderSort::LastAttempt),
        _ => None,
    }
}

fn next_header_sort_state(
    current: Option<MainHeaderSort>,
    descending: bool,
    requested: MainHeaderSort,
) -> (MainHeaderSort, bool) {
    if current == Some(requested) {
        (requested, !descending)
    } else {
        (requested, false)
    }
}

fn main_header_sort_glyph(
    column: i32,
    current: Option<MainHeaderSort>,
    descending: bool,
) -> Option<&'static str> {
    (main_header_sort_for_column(column) == current && current.is_some()).then_some(if descending {
        "▼"
    } else {
        "▲"
    })
}

fn columns_visible_first(order: &[usize], visible: &[bool; 12]) -> Vec<usize> {
    order
        .iter()
        .copied()
        .filter(|id| visible.get(*id).copied().unwrap_or(false))
        .chain(
            order
                .iter()
                .copied()
                .filter(|id| !visible.get(*id).copied().unwrap_or(false)),
        )
        .collect()
}

#[repr(C)]
struct HeaderItemW {
    mask: u32,
    width: i32,
    text: *mut u16,
    bitmap: Handle,
    text_max: i32,
    format: i32,
    lparam: isize,
    image: i32,
    order: i32,
    item_type: u32,
    filter: *mut c_void,
    state: u32,
}

fn local_timestamp_key(value: &str) -> Option<(u32, u32, u32, u32, u32, u32)> {
    let (date, time) = value.split_once(' ')?;
    let mut date = date.split('/');
    let day = date.next()?.parse().ok()?;
    let month = date.next()?.parse().ok()?;
    let year = date.next()?.parse().ok()?;
    if date.next().is_some() {
        return None;
    }
    let mut time = time.split(':');
    let hour = time.next()?.parse().ok()?;
    let minute = time.next()?.parse().ok()?;
    let second = time.next()?.parse().ok()?;
    if time.next().is_some() {
        return None;
    }
    Some((year, month, day, hour, minute, second))
}

fn compare_header_downloads(
    a: &Download,
    b: &Download,
    sort: MainHeaderSort,
    descending: bool,
) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let ordering = match sort {
        MainHeaderSort::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
        MainHeaderSort::Size => a.total.cmp(&b.total),
        MainHeaderSort::Progress => a
            .list_fraction()
            .partial_cmp(&b.list_fraction())
            .unwrap_or(Ordering::Equal),
        MainHeaderSort::Remaining => match (a.list_remaining(), b.list_remaining()) {
            (None, None) => Ordering::Equal,
            (None, Some(_)) => Ordering::Greater,
            (Some(_), None) => Ordering::Less,
            (Some(a), Some(b)) if descending => b.cmp(&a),
            (Some(a), Some(b)) => a.cmp(&b),
        },
        MainHeaderSort::TransferRate => a.list_rate().cmp(&b.list_rate()),
        MainHeaderSort::LastAttempt => match (
            local_timestamp_key(&a.last_attempt_at),
            local_timestamp_key(&b.last_attempt_at),
        ) {
            (None, None) => Ordering::Equal,
            (None, Some(_)) => Ordering::Greater,
            (Some(_), None) => Ordering::Less,
            (Some(a), Some(b)) => {
                let order = a.cmp(&b);
                if descending {
                    order.reverse()
                } else {
                    order
                }
            }
        },
    };
    if matches!(
        sort,
        MainHeaderSort::LastAttempt | MainHeaderSort::Remaining
    ) {
        ordering
    } else if descending {
        ordering.reverse()
    } else {
        ordering
    }
}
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

unsafe fn make_menu() {
    let m = CreateMenu();
    (*APP).root_menu = m;

    // Tarefas: estrutura inspirada no IDM, mantendo os recursos próprios do FlowDM.
    let tasks = CreatePopupMenu();
    menu_add(tasks, tr((*APP).language, "new_download"), 100, 0);
    menu_add(tasks, tr((*APP).language, "add_torrent"), 150, 0);
    menu_add(tasks, tr((*APP).language, "add_batch"), 160, 0x101);
    menu_add(
        tasks,
        tr((*APP).language, "add_clipboard_batch"),
        161,
        0x101,
    );
    menu_add(tasks, tr((*APP).language, "site_capture"), 162, 0x101);
    menu_separator(tasks);
    menu_add(tasks, tr((*APP).language, "link_grabber"), 163, 0x101);
    menu_separator(tasks);

    let export_menu = CreatePopupMenu();
    menu_add(export_menu, tr((*APP).language, "export_flux"), 164, 0x101);
    menu_add(export_menu, tr((*APP).language, "export_text"), 165, 0x101);
    menu_add(
        tasks,
        tr((*APP).language, "export"),
        export_menu as usize,
        0x10,
    );

    let import_menu = CreatePopupMenu();
    menu_add(import_menu, tr((*APP).language, "import_flux"), 166, 0x101);
    menu_add(import_menu, tr((*APP).language, "import_text"), 167, 0x101);
    menu_add(
        tasks,
        tr((*APP).language, "import"),
        import_menu as usize,
        0x10,
    );

    menu_separator(tasks);
    menu_add(tasks, tr((*APP).language, "exit"), 199, 0);
    menu_add_root(m, tr((*APP).language, "tasks"), tasks as usize, 0x10);

    for (name, entries) in [
        (
            tr((*APP).language, "file"),
            vec![
                (tr((*APP).language, "stop_download"), 102, 0),
                (tr((*APP).language, "erase"), 104, 0),
                (tr((*APP).language, "download_now"), 101, 0),
                (tr((*APP).language, "download_again"), 144, 0),
            ],
        ),
        (tr((*APP).language, "downloads"), vec![]),
        (tr((*APP).language, "view"), vec![]),
        (tr((*APP).language, "help"), vec![]),
        (help_text((*APP).language, "Apoie", "Support"), vec![]),
    ] {
        let sub = CreatePopupMenu();
        if name == tr((*APP).language, "view") {
            (*APP).view_menu = sub;
            menu_add(sub, tr((*APP).language, "hide_categories"), 661, 0);
            let sort = CreatePopupMenu();
            (*APP).sort_menu = sort;
            for (label, id) in [
                (tr((*APP).language, "sort_start_date"), 650),
                (tr((*APP).language, "sort_filename"), 651),
                (tr((*APP).language, "sort_size"), 652),
                (tr((*APP).language, "sort_progress"), 653),
                (tr((*APP).language, "sort_remaining"), 654),
                (tr((*APP).language, "sort_rate"), 655),
                (tr((*APP).language, "sort_description"), 656),
                (tr((*APP).language, "sort_path"), 657),
                (tr((*APP).language, "sort_reference"), 658),
                (tr((*APP).language, "sort_web_page"), 659),
            ] {
                menu_add(sort, label, id, 0);
            }
            menu_add(sub, tr((*APP).language, "organize"), sort as usize, 0x10);
            let toolbar = CreatePopupMenu();
            menu_add(toolbar, tr((*APP).language, "toolbar_large"), 662, 0);
            menu_add(toolbar, tr((*APP).language, "toolbar_small"), 663, 0);
            menu_add(sub, tr((*APP).language, "toolbar"), toolbar as usize, 0x10);
            let tray = CreatePopupMenu();
            menu_add(tray, tr((*APP).language, "tray_3d"), 665, 0);
            menu_add(tray, tr((*APP).language, "tray_classic"), 666, 0);
            menu_add(tray, tr((*APP).language, "tray_none"), 667, 0);
            menu_add(sub, tr((*APP).language, "tray_icon"), tray as usize, 0x10);
            CheckMenuRadioItem(
                tray,
                665,
                667,
                match (*APP).tray_style {
                    1 => 665,
                    2 => 666,
                    _ => 667,
                },
                0,
            );
            // Preferência própria do FlowDM, posicionada após o ícone da bandeja.
            menu_add(sub, tr((*APP).language, "startup"), 668, 0);
            CheckMenuItem(sub, 668, if (*APP).startup_enabled { 0x8 } else { 0 });
            // Ordem das opções nativas segue a referência visual do IDM.
            menu_add(sub, tr((*APP).language, "custom_urls"), 669, 0);
            menu_add(sub, tr((*APP).language, "dark_mode"), 664, 0);
            CheckMenuItem(sub, 664, if (*APP).dark { 0x8 } else { 0 });
            let font_menu = CreatePopupMenu();
            menu_add(font_menu, tr((*APP).language, "choose_font"), 670, 0);
            menu_add(font_menu, tr((*APP).language, "default_font"), 671, 0);
            menu_add(sub, tr((*APP).language, "font"), font_menu as usize, 0x10);
            menu_separator(sub);
            let languages = CreatePopupMenu();
            (*APP).language_menu = languages;
            for &index in &LANGUAGE_MENU_ORDER {
                let (display_name, _code) = LANGUAGES[index];
                let flags = 0;
                menu_add(languages, display_name, (750 + index) as usize, flags);
            }
            let position = LANGUAGE_MENU_ORDER
                .iter()
                .position(|&i| i == (*APP).language as usize)
                .unwrap_or(0);
            CheckMenuRadioItem(
                languages,
                0,
                LANGUAGE_MENU_ORDER.len() as u32 - 1,
                position as u32,
                0x400,
            );
            menu_add(
                sub,
                tr((*APP).language, "language"),
                languages as usize,
                0x10,
            );
        }
        if name == tr((*APP).language, "file") {
            (*APP).file_menu = sub;
        }
        if name == tr((*APP).language, "downloads") {
            (*APP).downloads_menu = sub;
            menu_add(sub, tr((*APP).language, "pause_all"), 170, 0);
            menu_add(sub, ui_text("Cancelar todos os downloads"), 171, 0);
            menu_separator(sub);
            menu_add(sub, tr((*APP).language, "delete_all_completed"), 105, 0);
            menu_separator(sub);
            menu_add(sub, tr((*APP).language, "find"), 172, 0);
            menu_add(sub, tr((*APP).language, "find_next"), 173, 0);
            menu_separator(sub);
            menu_add(sub, tr((*APP).language, "schedule"), 107, 0);
            let start_queue = CreatePopupMenu();
            menu_add(start_queue, tr((*APP).language, "start_main_queue"), 108, 0);
            menu_add(start_queue, tr((*APP).language, "start_sync_queue"), 178, 0);
            menu_add(
                sub,
                tr((*APP).language, "start_queue"),
                start_queue as usize,
                0x10,
            );
            let stop_queue = CreatePopupMenu();
            menu_add(stop_queue, tr((*APP).language, "stop_main_queue"), 109, 0);
            menu_add(stop_queue, tr((*APP).language, "stop_sync_queue"), 179, 0);
            menu_add(
                sub,
                tr((*APP).language, "stop_queue"),
                stop_queue as usize,
                0x10,
            );
            menu_separator(sub);
            let speed = CreatePopupMenu();
            (*APP).speed_menu = speed;
            menu_add(speed, tr((*APP).language, "enabled"), 180, 0);
            menu_add(speed, tr((*APP).language, "disabled"), 181, 0);
            // Estado inicial: limitador desligado e selecionado.
            CheckMenuRadioItem(speed, 180, 181, 181, 0);
            menu_separator(speed);
            menu_add(speed, tr((*APP).language, "speed_settings"), 182, 0);
            menu_add(
                sub,
                tr((*APP).language, "speed_limiter"),
                speed as usize,
                0x10,
            );
            menu_separator(sub);
            menu_add(sub, tr((*APP).language, "options"), 106, 0);
        } else if name == tr((*APP).language, "help") {
            for (key, id) in [
                ("help_index", 1300),
                ("help_tutorials", 1301),
                ("help_schedule", 1302),
                ("help_torrent", 1303),
                ("help_tip", 1304),
            ] {
                menu_add(sub, tr((*APP).language, key), id, 0);
            }
            menu_separator(sub);
            menu_add(sub, tr((*APP).language, "help_site"), 1305, 0);
            menu_add(sub, tr((*APP).language, "help_contact"), 1306, 0);
            menu_separator(sub);
            menu_add(sub, tr((*APP).language, "help_updates"), 1307, 0);
            menu_separator(sub);
            menu_add(sub, tr((*APP).language, "about"), 130, 0);
            menu_add(sub, tr((*APP).language, "help_share"), 1308, 0);
        } else if name == help_text((*APP).language, "Apoie", "Support") {
            menu_add(
                sub,
                help_text((*APP).language, "Apoie o FlowDM...", "Support FlowDM..."),
                1400,
                0,
            );
            menu_add(
                sub,
                help_text(
                    (*APP).language,
                    "Seja um colaborador",
                    "Become a contributor",
                ),
                1401,
                0,
            );
            menu_separator(sub);
            menu_add(
                sub,
                help_text((*APP).language, "Agradecimentos", "Acknowledgments"),
                1402,
                0,
            );
        } else {
            for (text, id, flags) in entries {
                menu_add(sub, text, id, flags);
            }
        }
        menu_add_root(m, name, sub as usize, 0x10);
    }
    SetMenu((*APP).main, m);
    DrawMenuBar((*APP).main);
}
unsafe fn apply_language_ui() {
    if (*APP).main.is_null() {
        return;
    }
    preserve_ltr_layout();
    layout_main();
    apply_toolbar_size();
    let lang = (*APP).language;
    for control in (*APP).controls.clone() {
        if let Some(key) = control.locale_key {
            let caption = tr(lang, key);
            let old = GetWindowLongPtrW(control.h, GWL_EXSTYLE) as u32;
            let reading = if text_reading_flags(caption) != 0 {
                WS_EX_RTLREADING
            } else {
                0
            };
            let new = (old & !WS_EX_RTLREADING) | reading;
            if new != old {
                SetWindowLongPtrW(control.h, GWL_EXSTYLE, new as isize);
            }
            SetWindowTextW(control.h, wide(caption).as_ptr());
            InvalidateRect(control.h, null(), 1);
        }
    }
    for (window, key) in (*APP).window_locale_keys.clone() {
        SetWindowTextW(window, wide(tr(lang, key)).as_ptr());
    }
    SetWindowTextW(
        (*APP).main,
        wide(&format!(
            "{} v{}",
            help_text(
                (*APP).language,
                "FlowDM — gerenciador de downloads",
                "FlowDM — download manager"
            ),
            env!("CARGO_PKG_VERSION")
        ))
        .as_ptr(),
    );
    for (id, key) in [
        (100, "add"),
        (101, "start"),
        (102, "stop"),
        (103, "stop_all"),
        (104, "delete"),
        (105, "delete_completed"),
        (106, "options"),
        (107, "schedule"),
        (108, "start_queue"),
        (109, "stop_queue"),
        (110, "theme"),
        (150, "magnet"),
        (111, "github"),
        (112, "support_toolbar"),
    ] {
        SetWindowTextW(item((*APP).main, id), wide(tr(lang, key)).as_ptr());
    }
    refresh_toolbar_tooltips();
    refresh_localized_dialogs();
    help_update_language();
    SetWindowTextW(item((*APP).main, 10), wide(tr(lang, "categories")).as_ptr());
    rebuild_category_tree();
    if !(*APP).list.is_null() {
        for (column, heading) in headings().iter().enumerate() {
            let mut definition: LvColumn = zeroed();
            let mut text = wide(heading);
            definition.mask = 4;
            definition.text = text.as_mut_ptr();
            definition.text_max = text.len() as i32;
            SendMessageW(
                (*APP).list,
                0x101a,
                column,
                &definition as *const _ as isize,
            );
        }
        rebuild_list();
        InvalidateRect((*APP).list, null(), 1);
    }
    InvalidateRect((*APP).main, null(), 1);
}
unsafe fn set_toolbar_multiline(button: Hwnd, compact: bool) {
    if button.is_null() {
        return;
    }
    let style = GetWindowLongPtrW(button, -16) as u32;
    let next = if compact {
        style | 0x2000
    } else {
        style & !0x2000
    };
    if next != style {
        SetWindowLongPtrW(button, -16, next as isize);
        InvalidateRect(button, null(), 1);
    }
}
unsafe fn apply_toolbar_size() {
    let h = (*APP).main;
    if h.is_null() {
        return;
    }
    let (client_width, _) = client(h);
    let fit_large = (*APP).toolbar_large && client_width >= 1154;
    let arrow_width = 12;
    let available = client_width - 16 - 2 * arrow_width;
    let width = (if fit_large { 80 } else { 64 }).min((available / 14).max(44));
    let gap = ((available - 14 * width) / 13).clamp(0, 2);
    let mut x = 8;
    for id in [
        100, 150, 101, 102, 103, 104, 105, 106, 107, 108, 113, 109, 114, 110, 111, 112,
    ] {
        let arrow = matches!(id, 113 | 114);
        let button_width = if arrow { arrow_width } else { width };
        let b = item(h, id);
        if !b.is_null() {
            set_toolbar_multiline(b, !fit_large && !arrow);
            SetWindowPos(
                b,
                null_mut(),
                sc(h, x),
                sc(h, 4),
                sc(h, button_width),
                sc(h, 66),
                0x4,
            );
            InvalidateRect(b, null(), 0);
        }
        x += button_width;
        if !matches!(id, 108 | 109) {
            x += gap;
        }
    }
}
unsafe fn list_create(h: Hwnd, id: i32, r: [i32; 4], heads: &[&str], widths: &[i32]) -> Hwnd {
    let l = ctrl(
        h,
        "SysListView32",
        "",
        id,
        0x00800000 | TABSTOP | 1 | 8 | if id == 12 { 0 } else { 4 },
        r,
    );
    SendMessageW(l, 0x1036, 0, 0x10020);
    SetWindowSubclass(l, Some(list_subclass), 1, 0);
    let header = SendMessageW(l, 0x101f, 0, 0) as Hwnd;
    if !header.is_null() {
        SetWindowSubclass(header, Some(header_subclass), 3, 0);
    }
    for (i, title) in heads.iter().enumerate() {
        let mut t = wide(title);
        let mut col: LvColumn = zeroed();
        col.mask = 6;
        col.width = sc(h, widths[i]);
        col.text = t.as_mut_ptr();
        SendMessageW(l, 0x1061, i, &col as *const _ as isize);
    }
    l
}
fn columns_list_column(order: &[usize], row: i32) -> Option<usize> {
    usize::try_from(row)
        .ok()
        .and_then(|row| order.get(row).copied())
}

fn columns_list_visibility(old_state: u32, new_state: u32, changed: u32) -> Option<bool> {
    const LVIF_STATE: u32 = 0x0008;
    const LVIS_STATEIMAGEMASK: u32 = 0xf000;
    if changed & LVIF_STATE == 0
        || old_state & LVIS_STATEIMAGEMASK == new_state & LVIS_STATEIMAGEMASK
    {
        return None;
    }
    Some(new_state & LVIS_STATEIMAGEMASK == 0x2000)
}

fn columns_show_last(order: &mut Vec<usize>, visible: &mut [bool; 12], column: usize) -> bool {
    if column >= visible.len() || visible[column] || !order.contains(&column) {
        return false;
    }
    order.retain(|id| *id != column);
    let insert_at = order
        .iter()
        .rposition(|id| visible[*id])
        .map_or(0, |position| position + 1);
    order.insert(insert_at, column);
    visible[column] = true;
    true
}

fn columns_hide(visible: &mut [bool; 12], column: usize) -> bool {
    if column >= visible.len()
        || !visible[column]
        || visible.iter().filter(|shown| **shown).count() <= 1
    {
        return false;
    }
    visible[column] = false;
    true
}

#[cfg(test)]
mod columns_dialog_tests {
    use super::*;

    #[test]
    fn list_rows_follow_saved_order_and_reject_invalid_indices() {
        let order = [3, 8, 1];
        assert_eq!(columns_list_column(&order, 0), Some(3));
        assert_eq!(columns_list_column(&order, 2), Some(1));
        assert_eq!(columns_list_column(&order, -1), None);
        assert_eq!(columns_list_column(&order, 3), None);
    }

    #[test]
    fn checkbox_state_changes_are_separate_from_row_selection() {
        assert_eq!(columns_list_visibility(0x1000, 0x2000, 0x0008), Some(true));
        assert_eq!(columns_list_visibility(0x2000, 0x1000, 0x0008), Some(false));
        assert_eq!(columns_list_visibility(0x1000, 0x1002, 0x0008), None);
        assert_eq!(columns_list_visibility(0x1000, 0x2000, 0x0002), None);
    }

    #[test]
    fn showing_a_hidden_column_appends_it_after_the_visible_columns() {
        let mut order = vec![0, 1, 2, 3, 4];
        let mut visible = [false; 12];
        visible[0] = true;
        visible[2] = true;
        visible[4] = true;

        assert!(columns_show_last(&mut order, &mut visible, 1));
        assert_eq!(order, vec![0, 2, 3, 4, 1]);
        assert_eq!(&visible[..5], &[true, true, true, false, true]);
        assert!(!columns_show_last(&mut order, &mut visible, 1));
        assert!(!columns_show_last(&mut order, &mut visible, 12));
    }

    #[test]
    fn hiding_keeps_one_column_and_allows_the_name_column_to_be_hidden() {
        let mut visible = [true; 12];
        assert!(columns_hide(&mut visible, 0));
        assert!(!visible[0]);
        for (index, shown) in visible.iter_mut().enumerate().skip(1) {
            *shown = index == 1;
        }
        assert!(!columns_hide(&mut visible, 1));
        assert!(!columns_hide(&mut visible, 12));
    }

    #[test]
    fn opening_columns_groups_visible_first_without_reordering_visible_columns() {
        let order = [4, 0, 5, 2, 3, 1];
        let mut visible = [false; 12];
        for id in [4, 2, 1] {
            visible[id] = true;
        }
        assert_eq!(
            columns_visible_first(&order, &visible),
            vec![4, 2, 1, 0, 5, 3]
        );
        assert_eq!(order, [4, 0, 5, 2, 3, 1]);
    }

    #[test]
    fn header_sort_supports_only_the_requested_fields_and_toggles_direction() {
        assert_eq!(main_header_sort_for_column(0), Some(MainHeaderSort::Name));
        assert_eq!(main_header_sort_for_column(1), None);
        assert_eq!(main_header_sort_for_column(7), None);
        assert_eq!(
            next_header_sort_state(None, false, MainHeaderSort::Name),
            (MainHeaderSort::Name, false)
        );
        assert_eq!(
            next_header_sort_state(Some(MainHeaderSort::Name), false, MainHeaderSort::Name),
            (MainHeaderSort::Name, true)
        );
        assert_eq!(
            next_header_sort_state(Some(MainHeaderSort::Name), true, MainHeaderSort::Size),
            (MainHeaderSort::Size, false)
        );
        assert_eq!(
            main_header_sort_glyph(0, Some(MainHeaderSort::Name), false),
            Some("▲")
        );
        assert_eq!(
            main_header_sort_glyph(0, Some(MainHeaderSort::Name), true),
            Some("▼")
        );
        assert_eq!(
            main_header_sort_glyph(2, Some(MainHeaderSort::Name), false),
            None
        );
        assert_eq!(
            main_header_sort_glyph(1, Some(MainHeaderSort::Name), false),
            None
        );
        assert_eq!(
            main_header_sort_glyph(7, Some(MainHeaderSort::Name), false),
            None
        );
    }

    #[test]
    fn last_attempt_sort_uses_chronological_local_timestamp_order() {
        assert!(
            local_timestamp_key("02/01/2026 00:01:00") > local_timestamp_key("31/12/2025 23:59:59")
        );
        assert_eq!(local_timestamp_key("not a date"), None);
    }

    #[test]
    fn header_sort_compares_values_and_reverses_each_supported_field() {
        let mut smaller = Download::demo();
        smaller.name = "alpha.zip".into();
        smaller.total = 100;
        smaller.parts = [0; 32];
        smaller.parts[0] = 10;
        smaller.status = Status::Running;
        smaller.real = true;
        smaller.total_known = true;
        smaller.actual_rate = 10;
        smaller.last_attempt_at = "31/12/2025 23:59:59".into();

        let mut larger = smaller.clone();
        larger.name = "Beta.zip".into();
        larger.total = 200;
        larger.parts[0] = 60;
        larger.actual_rate = 20;
        larger.last_attempt_at = "02/01/2026 00:01:00".into();

        for sort in [
            MainHeaderSort::Name,
            MainHeaderSort::Size,
            MainHeaderSort::Progress,
            MainHeaderSort::TransferRate,
            MainHeaderSort::LastAttempt,
        ] {
            assert_eq!(
                compare_header_downloads(&smaller, &larger, sort, false),
                std::cmp::Ordering::Less,
                "{sort:?} ascending"
            );
            assert_eq!(
                compare_header_downloads(&smaller, &larger, sort, true),
                std::cmp::Ordering::Greater,
                "{sort:?} descending"
            );
        }
        assert_eq!(
            compare_header_downloads(&smaller, &larger, MainHeaderSort::Remaining, false),
            std::cmp::Ordering::Greater
        );
        assert_eq!(
            compare_header_downloads(&smaller, &larger, MainHeaderSort::Remaining, true),
            std::cmp::Ordering::Less
        );
    }
}

fn columns_path(dir: &std::path::Path) -> PathBuf {
    dir.join("columns-v1.dat")
}
fn read_columns(dir: &std::path::Path) -> (Vec<usize>, [bool; 12], [i32; 12]) {
    let mut order = (0..12).collect::<Vec<_>>();
    let mut visible = DEFAULT_COLUMN_VISIBILITY;
    let mut widths = DEFAULT_COLUMN_WIDTHS;
    let Ok(raw) = std::fs::read_to_string(columns_path(dir)) else {
        return (order, visible, widths);
    };
    let mut seen = [false; 12];
    let mut loaded = Vec::new();
    for line in raw.lines().take(12) {
        let fields = line.split(',').collect::<Vec<_>>();
        if fields.len() != 3 {
            return (
                (0..12).collect(),
                DEFAULT_COLUMN_VISIBILITY,
                DEFAULT_COLUMN_WIDTHS,
            );
        }
        let (Ok(id), Ok(show), Ok(width)) = (
            fields[0].parse::<usize>(),
            fields[1].parse::<u8>(),
            fields[2].parse::<i32>(),
        ) else {
            return (
                (0..12).collect(),
                DEFAULT_COLUMN_VISIBILITY,
                DEFAULT_COLUMN_WIDTHS,
            );
        };
        if id >= 12 || seen[id] || show > 1 || !(24..=1200).contains(&width) {
            return (
                (0..12).collect(),
                DEFAULT_COLUMN_VISIBILITY,
                DEFAULT_COLUMN_WIDTHS,
            );
        }
        seen[id] = true;
        loaded.push(id);
        visible[id] = show == 1;
        widths[id] = width;
    }
    if loaded.len() != 12 {
        return (
            (0..12).collect(),
            DEFAULT_COLUMN_VISIBILITY,
            DEFAULT_COLUMN_WIDTHS,
        );
    }
    order = loaded;
    (order, visible, widths)
}
fn write_columns(
    dir: &std::path::Path,
    order: &[usize],
    visible: &[bool; 12],
    widths: &[i32; 12],
) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let mut raw = String::new();
    for id in order {
        raw.push_str(&format!("{},{},{}\n", id, visible[*id] as u8, widths[*id]));
    }
    std::fs::write(columns_path(dir), raw)
}
unsafe fn apply_columns() {
    if (*APP).list.is_null() {
        return;
    }
    for id in 0..12 {
        let mut col: LvColumn = zeroed();
        col.mask = 2; // LVCF_WIDTH; without this the list view ignores width changes.
        col.width = if (*APP).columns_visible[id] {
            sc((*APP).main, (*APP).columns_widths[id])
        } else {
            0
        };
        SendMessageW((*APP).list, 0x1060, id, &col as *const _ as isize);
    }
    let order = (*APP)
        .columns_order
        .iter()
        .map(|v| *v as i32)
        .collect::<Vec<_>>();
    let mut order = order;
    order.push(12);
    SendMessageW((*APP).list, 0x103a, order.len(), order.as_ptr() as isize);
    InvalidateRect((*APP).list, null(), 1);
}
unsafe fn columns_commit_width(h: Hwnd) {
    if h.is_null() {
        return;
    }
    let value = get_text(item(h, 917)).trim().parse::<i32>();
    if let Ok(width) = value {
        if (24..=1200).contains(&width) {
            (*APP).columns_widths[(*APP).columns_selected] = width;
        }
    }
}
unsafe fn columns_list_rebuild() {
    let list = (*APP).columns_list;
    if list.is_null() {
        return;
    }
    (*APP).columns_refreshing = true;
    SendMessageW(list, 0x1009, 0, 0); // LVM_DELETEALLITEMS
    for (row, id) in (*APP).columns_order.iter().copied().enumerate() {
        let mut text = wide(headings()[id]);
        let mut entry: LvItem = zeroed();
        entry.mask = 1 | 8; // LVIF_TEXT | LVIF_STATE
        entry.item = row as i32;
        entry.state = (if (*APP).columns_visible[id] {
            0x2000
        } else {
            0x1000
        }) | if id == (*APP).columns_selected {
            0x0002
        } else {
            0
        };
        entry.state_mask = 0xf000 | 0x0002;
        entry.text = text.as_mut_ptr();
        entry.text_max = text.len() as i32;
        SendMessageW(list, 0x104d, 0, &entry as *const _ as isize); // LVM_INSERTITEMW
    }
    (*APP).columns_refreshing = false;
    if let Some(row) = (*APP)
        .columns_order
        .iter()
        .position(|id| *id == (*APP).columns_selected)
    {
        SendMessageW(list, 0x1013, row, 0); // LVM_ENSUREVISIBLE
    }
    InvalidateRect(list, null(), 1);
}
unsafe fn columns_dialog_refresh(h: Hwnd) {
    if !(*APP).columns_list.is_null() {
        (*APP).columns_refreshing = true;
        for (row, id) in (*APP).columns_order.iter().copied().enumerate() {
            let mut text = wide(headings()[id]);
            let mut entry: LvItem = zeroed();
            entry.mask = 1 | 8; // LVIF_TEXT | LVIF_STATE
            entry.item = row as i32;
            entry.state = (if (*APP).columns_visible[id] {
                0x2000
            } else {
                0x1000
            }) | if id == (*APP).columns_selected {
                0x0002
            } else {
                0
            };
            entry.state_mask = 0xf000 | 0x0002;
            entry.text = text.as_mut_ptr();
            entry.text_max = text.len() as i32;
            SendMessageW((*APP).columns_list, 0x104c, 0, &entry as *const _ as isize);
            // LVM_SETITEMW
        }
        (*APP).columns_refreshing = false;
    }
    set_text(
        item(h, 917),
        &(*APP).columns_widths[(*APP).columns_selected].to_string(),
    );
    set_text(
        item(h, 920),
        &ui_format(
            "Coluna selecionada: {}",
            &[format!("{}", headings()[(*APP).columns_selected])],
        ),
    );
    enable(
        h,
        912,
        (*APP).columns_order.first() != Some(&(*APP).columns_selected),
    );
    enable(
        h,
        913,
        (*APP).columns_order.last() != Some(&(*APP).columns_selected),
    );
    enable(h, 914, !(*APP).columns_visible[(*APP).columns_selected]);
    enable(h, 915, (*APP).columns_visible[(*APP).columns_selected]);
}
unsafe fn open_columns_dialog() {
    // Pick up manual header drags: read current widths back before showing.
    if !(*APP).list.is_null() {
        for id in 0..12 {
            if (*APP).columns_visible[id] {
                let w = SendMessageW((*APP).list, 0x101d, id, 0) as i32;
                if w > 0 {
                    let unit = sc((*APP).main, 100).max(1);
                    (*APP).columns_widths[id] = (w * 100 / unit).clamp(24, 1200);
                }
            }
        }
    }
    if !(*APP).columns_window.is_null() {
        ShowWindow((*APP).columns_window, 5);
        SetForegroundWindow((*APP).columns_window);
        return;
    }
    (*APP).columns_order = columns_visible_first(&(*APP).columns_order, &(*APP).columns_visible);
    let h = window(ui_text("Colunas"), 740, 590, (*APP).main, false);
    (*APP).columns_window = h;
    (*APP).columns_selected = 0;
    label(h, ui_text("Selecione as colunas que você gostaria de deixar visíveis. Utilize os botões mover para cima e mover para baixo para organizar as colunas."), 921, [22, 18, 690, 92]);
    let list = ctrl(
        h,
        "SysListView32",
        "",
        942,
        0x00800000 | TABSTOP | 1 | 4 | 8 | 0x4000,
        [24, 132, 450, 210],
    );
    (*APP).columns_list = list;
    SendMessageW(list, 0x1036, 0, 0x10024); // Double buffer, checkboxes and full-row selection.
    let mut title = wide(ui_text("filename"));
    let mut column: LvColumn = zeroed();
    column.mask = 6;
    column.width = sc(h, 420);
    column.text = title.as_mut_ptr();
    SendMessageW(list, 0x1061, 0, &column as *const _ as isize);
    button(h, ui_text("Mover para cima"), 912, [500, 135, 205, 42]);
    button(h, ui_text("Mover para baixo"), 913, [500, 187, 205, 42]);
    button(h, ui_text("Mostrar"), 914, [500, 239, 205, 42]);
    button(h, ui_text("Ocultar"), 915, [500, 291, 205, 42]);
    button(h, ui_text("Restaurar"), 916, [500, 355, 205, 42]);
    label(
        h,
        ui_text("A coluna selecionada deve ter"),
        922,
        [24, 390, 250, 28],
    );
    edit(
        h,
        &(*APP).columns_widths[0].to_string(),
        917,
        [282, 386, 76, 32],
    );
    label(h, ui_text("pixels de largura"), 923, [366, 390, 150, 28]);
    label(h, "", 920, [24, 360, 460, 24]);
    button(h, "OK", 918, [390, 535, 145, 36]);
    button(h, ui_text("Cancelar"), 919, [555, 535, 145, 36]);
    columns_list_rebuild();
    columns_dialog_refresh(h);
    EnableWindow((*APP).main, 0);
    theme();
    ShowWindow(h, 5);
    SetForegroundWindow(h);
}
unsafe fn columns_dialog_command(h: Hwnd, id: i32) -> bool {
    if h != (*APP).columns_window {
        return false;
    }
    match id {
        912 | 913 => {
            columns_commit_width(h);
            let pos = (*APP)
                .columns_order
                .iter()
                .position(|v| *v == (*APP).columns_selected)
                .unwrap_or(0);
            if id == 912 && pos > 0 {
                (*APP).columns_order.swap(pos, pos - 1);
            }
            if id == 913 && pos + 1 < 12 {
                (*APP).columns_order.swap(pos, pos + 1);
            }
            columns_list_rebuild();
            columns_dialog_refresh(h);
            apply_columns();
        }
        914 | 915 => {
            if id == 914 {
                columns_show_last(
                    &mut (*APP).columns_order,
                    &mut (*APP).columns_visible,
                    (*APP).columns_selected,
                );
            } else if !columns_hide(&mut (*APP).columns_visible, (*APP).columns_selected) {
                MessageBoxW(
                    h,
                    wide(ui_text("Mantenha pelo menos uma coluna visível.")).as_ptr(),
                    wide("FlowDM").as_ptr(),
                    0x30,
                );
            }
            columns_list_rebuild();
            columns_dialog_refresh(h);
            apply_columns();
        }
        916 => {
            columns_commit_width(h);
            (*APP).columns_order = (0..12).collect();
            (*APP).columns_visible = DEFAULT_COLUMN_VISIBILITY;
            (*APP).columns_widths = DEFAULT_COLUMN_WIDTHS;
            (*APP).columns_selected = 0;
            columns_list_rebuild();
            columns_dialog_refresh(h);
            apply_columns();
        }
        918 => {
            columns_commit_width(h);
            apply_columns();
            if let Err(e) = write_columns(
                &(*APP).persistence_dir,
                &(*APP).columns_order,
                &(*APP).columns_visible,
                &(*APP).columns_widths,
            ) {
                MessageBoxW(
                    h,
                    wide(&ui_format(
                        "Não foi possível salvar a personalização das colunas: {e}",
                        &[format!("{}", e)],
                    ))
                    .as_ptr(),
                    wide("FlowDM").as_ptr(),
                    0x30,
                );
            }
            close_window(h);
        }
        919 => close_window(h),
        _ => return false,
    }
    true
}
unsafe fn cell(l: Hwnd, row: usize, col: usize, text: &str, insert: bool) {
    if !insert {
        let mut buffer = vec![0u16; text.encode_utf16().count() + 2];
        let mut current: LvItem = zeroed();
        current.sub = col as i32;
        current.text = buffer.as_mut_ptr();
        current.text_max = buffer.len() as i32;
        let count = SendMessageW(l, 0x1073, row, &mut current as *mut _ as isize);
        if count >= 0 && String::from_utf16_lossy(&buffer[..count as usize]) == text {
            return;
        }
    }
    let mut t = wide(text);
    let mut it: LvItem = zeroed();
    it.mask = 1;
    it.item = row as i32;
    it.sub = col as i32;
    it.text = t.as_mut_ptr();
    SendMessageW(
        l,
        if insert { 0x104d } else { 0x1074 },
        if insert { 0 } else { row },
        &it as *const _ as isize,
    );
}
unsafe fn tree_node(text: &str, parent: Handle, param: isize) -> Handle {
    let mut s = wide(text);
    let mut ins: TvInsert = zeroed();
    ins.parent = parent;
    ins.after = (-65534isize) as Handle;
    ins.item.mask = 1 | 4 | 2 | 32;
    ins.item.image = match param {
        -1 => 0,
        -2 => 7,
        -3 => 8,
        -4 => 9,
        0 => 9,
        n if (1..=6).contains(&n) => n as i32,
        _ => 9,
    };
    ins.item.selected_image = ins.item.image;
    ins.item.text = s.as_mut_ptr();
    ins.item.param = param;
    SendMessageW((*APP).tree, 0x1132, 0, &ins as *const _ as isize) as Handle
}
unsafe fn update_main_sort_indicator() {
    if (*APP).list.is_null() {
        return;
    }
    let header = SendMessageW((*APP).list, 0x101f, 0, 0) as Hwnd; // LVM_GETHEADER
    if header.is_null() {
        return;
    }
    for column in 0..12 {
        let mut entry: HeaderItemW = zeroed();
        entry.mask = 0x0004; // HDI_FORMAT
        if SendMessageW(header, 0x120b, column, &mut entry as *mut _ as isize) == 0 {
            continue;
        }
        entry.format &= !(0x0200 | 0x0400); // Clear HDF_SORTDOWN and HDF_SORTUP.
        if (*APP)
            .header_sort
            .is_some_and(|sort| main_header_sort_for_column(column as i32) == Some(sort))
        {
            entry.format |= if (*APP).header_sort_descending {
                0x0200
            } else {
                0x0400
            };
        }
        entry.mask = 0x0004;
        SendMessageW(header, 0x120c, column, &entry as *const _ as isize); // HDM_SETITEMW
    }
}
unsafe fn rebuild_list() {
    (*APP).updating = true;
    SendMessageW((*APP).list, 0xb, 0, 0);
    SendMessageW((*APP).list, 0x1009, 0, 0);
    let cat = (*APP).category;
    (*APP).visible = (*APP)
        .downloads
        .iter()
        .enumerate()
        .filter(|(_, d)| {
            cat == -1
                || (cat >= 0 && d.category == cat as usize)
                || (cat == -2 && d.status != Status::Complete)
                || (cat == -3 && d.status == Status::Complete)
        })
        .map(|(i, _)| i)
        .collect();
    let mode = (*APP).sort_mode;
    let downloads = &(*APP).downloads;
    if let Some(header_sort) = (*APP).header_sort {
        let descending = (*APP).header_sort_descending;
        (*APP).visible.sort_by(|a, b| {
            compare_header_downloads(&downloads[*a], &downloads[*b], header_sort, descending)
        });
    } else {
        (*APP).visible.sort_by(|a, b| {
            let da = &downloads[*a];
            let db = &downloads[*b];
            match mode {
                0 => da.id.cmp(&db.id),
                1 => da.name.to_lowercase().cmp(&db.name.to_lowercase()),
                2 => da.total.cmp(&db.total),
                3 => da
                    .list_fraction()
                    .partial_cmp(&db.list_fraction())
                    .unwrap_or(std::cmp::Ordering::Equal),
                4 => {
                    let ra = da.list_remaining().unwrap_or(u64::MAX);
                    let rb = db.list_remaining().unwrap_or(u64::MAX);
                    ra.cmp(&rb)
                }
                5 => db.list_rate().cmp(&da.list_rate()),
                6 => da
                    .description
                    .to_lowercase()
                    .cmp(&db.description.to_lowercase()),
                7 => da
                    .destination
                    .to_lowercase()
                    .cmp(&db.destination.to_lowercase()),
                8 | 9 => da.url.to_lowercase().cmp(&db.url.to_lowercase()),
                _ => da.id.cmp(&db.id),
            }
        });
    }
    let indices = (*APP).visible.clone();
    for (row, idx) in indices.iter().enumerate() {
        cell(
            (*APP).list,
            row,
            0,
            &(&(*APP).downloads)[*idx].name.clone(),
            true,
        );
    }
    update_list();
    update_main_sort_indicator();
    let preserve_multiple = (*APP).selected_ids.len() > 1
        && (&(*APP).downloads)
            .get((*APP).selection)
            .is_some_and(|d| (*APP).selected_ids.contains(&d.id));
    for (row, &idx) in (*APP).visible.iter().enumerate() {
        let id = (&(*APP).downloads)[idx].id;
        if if preserve_multiple {
            (*APP).selected_ids.contains(&id)
        } else {
            idx == (*APP).selection
        } {
            let mut it: LvItem = zeroed();
            it.state = if idx == (*APP).selection { 3 } else { 2 };
            it.state_mask = 3;
            SendMessageW((*APP).list, 0x102b, row, &it as *const _ as isize);
        }
    }
    SendMessageW((*APP).list, 0xb, 1, 0);
    InvalidateRect((*APP).list, null(), 1);
    (*APP).updating = false;
    sync_main_selection();
}
fn transfer_local_timestamp() -> String {
    let mut now: WinSystemTime = unsafe { zeroed() };
    unsafe { GetLocalTime(&mut now) };
    format!(
        "{:02}/{:02}/{:04} {:02}:{:02}:{:02}",
        now.day, now.month, now.year, now.hour, now.minute, now.second
    )
}
fn record_transfer_start(d: &mut Download) {
    let now = transfer_local_timestamp();
    if d.started_at.is_empty() {
        d.started_at = now.clone();
    }
    d.last_attempt_at = now;
}

fn cancelled_row_cells(d: &Download, language: u8) -> (String, String, String) {
    debug_assert_eq!(d.status, Status::Cancelled);
    (
        tr(language, "cancelled").into(),
        String::new(),
        String::new(),
    )
}

pub(crate) fn list_progress_value(d: &Download, language: u8) -> Option<String> {
    if d.status == Status::Cancelled {
        return Some(tr(language, "cancelled").into());
    }
    if d.status == Status::Complete {
        return Some(completed_status_label(d, language).into());
    }
    // A torrent row remains in the list while its worker acknowledges stop.
    // Do not render its last byte count during that short removal window.
    if d.status == Status::Stopping && torrent_source(&d.url) {
        return None;
    }
    (d.total_known && d.total > 0 && d.status != Status::Queued).then(|| {
        let pct = format!("{}%", decimal(d.list_fraction() * 100.0, 2));
        if d.status == Status::Paused {
            format!("{} ({})", pct, ui_text("Pausado"))
        } else {
            pct
        }
    })
}

fn completed_status_label(d: &Download, language: u8) -> &'static str {
    if d.real && !torrent_source(&d.url) && !Path::new(&d.destination).is_file() {
        tr(language, "Arquivo excluído")
    } else {
        tr(language, "complete")
    }
}

unsafe fn update_list() {
    for (row, idx) in (*APP).visible.clone().iter().enumerate() {
        let d = (&(*APP).downloads)[*idx].clone();
        let cancelled_cells =
            (d.status == Status::Cancelled).then(|| cancelled_row_cells(&d, (*APP).language));
        let display_rate = d.list_rate();
        let rate = if let Some((_, _, rate)) = &cancelled_cells {
            rate.clone()
        } else if display_rate > 0 {
            crate::model::rate_text(display_rate)
        } else {
            String::new()
        };
        let remaining = if let Some((_, remaining, _)) = &cancelled_cells {
            remaining.clone()
        } else {
            match d.list_remaining() {
                Some(seconds) if seconds >= 3600 => {
                    format!("{} h {} min", seconds / 3600, (seconds % 3600) / 60)
                }
                Some(seconds) if seconds >= 60 => {
                    format!("{} min {} s", seconds / 60, seconds % 60)
                }
                Some(seconds) => format!("{} s", seconds),
                None => String::new(),
            }
        };
        let queue_name = (*APP).queue_plan.queue_name(d.id);
        let queue_name = localized_queue_name((*APP).language, queue_name);
        let vals = [
            d.name.clone(),
            queue_name.into(),
            if d.total_known {
                size(d.total)
            } else {
                tr((*APP).language, "unknown").into()
            },
            if let Some((progress, _, _)) = &cancelled_cells {
                progress.clone()
            } else {
                list_progress_value(&d, (*APP).language).unwrap_or_else(|| status(&d))
            },
            remaining,
            rate,
            d.last_attempt_at.clone(),
            d.description.clone(),
            d.started_at.clone(),
            d.destination.clone(),
            d.reference.clone(),
            String::new(), // A página de origem ainda não é fornecida pela integração do navegador.
        ];
        for (col, v) in vals.iter().enumerate() {
            cell((*APP).list, row, col, v, false);
        }
    }
}
unsafe fn rebuild_category_tree() {
    if (*APP).tree.is_null() {
        return;
    }
    SendMessageW((*APP).tree, 0x1101, 0, (-65536isize) as isize);
    let root = tree_node(
        tr((*APP).language, "all_downloads"),
        (-65536isize) as Handle,
        -1,
    );
    tree_node(category_text(0), root, 0);
    for i in 1..CATS.len() {
        tree_node(category_text(i), root, i as isize);
    }
    SendMessageW((*APP).tree, 0x1102, 2, root as isize);
    tree_node(
        tr((*APP).language, "incomplete"),
        (-65536isize) as Handle,
        -2,
    );
    tree_node(
        tr((*APP).language, "completed"),
        (-65536isize) as Handle,
        -3,
    );
    tree_node(
        tr((*APP).language, "tasks_category"),
        (-65536isize) as Handle,
        -4,
    );
}
unsafe fn create_main() {
    let main_title = format!(
        "{} v{}",
        help_text(
            (*APP).language,
            "FlowDM — gerenciador de downloads",
            "FlowDM — download manager"
        ),
        env!("CARGO_PKG_VERSION")
    );
    let h = window(&main_title, 1160, 720, null_mut(), true);
    (*APP).main = h;
    make_menu();
    for (i, s) in TOOLS.iter().enumerate() {
        let slot = if i == 0 { 0 } else { i + 1 };
        button(h, s, 100 + i as i32, [8 + slot as i32 * 82, 4, 80, 66]);
    }
    button(h, "Magnet", 150, [90, 4, 80, 66]);
    button(h, "GitHub", 111, [992, 4, 80, 66]);
    button(h, "▼", 113, [746, 4, 12, 66]);
    button(h, "▼", 114, [828, 4, 12, 66]);
    button(
        h,
        tr((*APP).language, "support_toolbar"),
        112,
        [1074, 4, 80, 66],
    );
    init_toolbar_tooltips();
    label(h, "Categorias", 10, [12, 79, 160, 22]);
    (*APP).tree = ctrl(
        h,
        "SysTreeView32",
        "",
        11,
        0x00800000 | TABSTOP | 1 | 2 | 4 | 0x20,
        [8, 103, 206, 560],
    );
    category_icons::install((*APP).tree, sc(h, 16));
    rebuild_category_tree();
    (*APP).list = list_create(
        h,
        12,
        [224, 78, 928, 600],
        headings(),
        &DEFAULT_COLUMN_WIDTHS,
    );
    // A faixa inferior permanece como acabamento visual, sem texto tecnico.
    // Empty filler column so the header row ends in the theme color.
    {
        let mut col: LvColumn = zeroed();
        col.mask = 6;
        col.width = sc(h, 4000);
        let mut t = wide("");
        col.text = t.as_mut_ptr();
        SendMessageW((*APP).list, 0x1061, 12, &col as *const _ as isize);
    }
    apply_columns();
    apply_language_ui();
    layout_main();
    rebuild_list();
    update_controls();
    theme();
    fit_at_dpi(h, 1160, 720, MAIN_STYLE, true, dpi(h));
    layout_main();
    apply_toolbar_size();
    SetTimer(h, 1, 50, null_mut());
}
#[repr(C)]
struct MainWindowPlacement {
    length: u32,
    flags: u32,
    show_cmd: u32,
    min_position: Point,
    max_position: Point,
    normal_position: Rect,
}

#[link(name = "user32")]
extern "system" {
    fn GetWindowPlacement(h: Hwnd, placement: *mut MainWindowPlacement) -> i32;
    fn SetWindowPlacement(h: Hwnd, placement: *const MainWindowPlacement) -> i32;
    fn SetLayeredWindowAttributes(h: Hwnd, key: u32, alpha: u8, flags: u32) -> i32;
}
#[link(name = "dwmapi")]
extern "system" {
    fn DwmFlush() -> i32;
}

#[derive(Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct SavedMainWindow {
    normal: [i32; 4],
    maximized: bool,
}
impl SavedMainWindow {
    fn from_placement(p: &MainWindowPlacement) -> Option<Self> {
        let r = p.normal_position;
        let width = i64::from(r.right) - i64::from(r.left);
        let height = i64::from(r.bottom) - i64::from(r.top);
        if !(1..=32768).contains(&width) || !(1..=32768).contains(&height) {
            return None;
        }
        Some(Self {
            normal: [r.left, r.top, r.right, r.bottom],
            maximized: p.show_cmd == 3 || (p.show_cmd == 2 && p.flags & 2 != 0),
        })
    }
    fn placement(&self) -> MainWindowPlacement {
        let [left, top, right, bottom] = self.normal;
        MainWindowPlacement {
            length: size_of::<MainWindowPlacement>() as u32,
            flags: 0,
            show_cmd: if self.maximized { 3 } else { 1 },
            min_position: Point::default(),
            max_position: Point::default(),
            normal_position: Rect {
                left,
                top,
                right,
                bottom,
            },
        }
    }
}
#[cfg(test)]
mod main_window_placement_tests {
    use super::*;

    #[test]
    fn window_placement_roundtrips_normal_and_maximized() {
        for maximized in [false, true] {
            let saved = SavedMainWindow {
                normal: [-900, 70, 300, 790],
                maximized,
            };
            let native = saved.placement();
            assert_eq!(native.show_cmd, if maximized { 3 } else { 1 });
            let encoded = serde_json::to_vec(&saved).unwrap();
            let decoded: SavedMainWindow = serde_json::from_slice(&encoded).unwrap();
            assert_eq!(SavedMainWindow::from_placement(&native), Some(decoded));
        }
    }

    #[test]
    fn minimized_from_maximized_keeps_restore_rectangle() {
        let mut native = SavedMainWindow {
            normal: [100, 50, 1300, 800],
            maximized: true,
        }
        .placement();
        native.show_cmd = 2;
        native.flags = 2;
        let saved = SavedMainWindow::from_placement(&native).unwrap();
        assert!(saved.maximized);
        assert_eq!(saved.normal, [100, 50, 1300, 800]);
        native.flags = 0;
        assert!(!SavedMainWindow::from_placement(&native).unwrap().maximized);
        native.normal_position.right = native.normal_position.left;
        assert!(SavedMainWindow::from_placement(&native).is_none());
    }
}
unsafe fn save_main_window() {
    let h = (*APP).main;
    if !(*APP).main_presented || IsWindowVisible(h) == 0 {
        return;
    }
    let mut placement: MainWindowPlacement = zeroed();
    placement.length = size_of::<MainWindowPlacement>() as u32;
    if GetWindowPlacement(h, &mut placement) == 0 {
        return;
    }
    if let Some(saved) = SavedMainWindow::from_placement(&placement) {
        let path = (*APP).persistence_dir.join("main-window.json");
        if let Ok(bytes) = serde_json::to_vec(&saved) {
            let temporary = path.with_extension("tmp");
            if std::fs::write(&temporary, bytes).is_ok() {
                let _ = publish_replacement(&temporary, &path);
            }
        }
    }
}
unsafe fn show_main_initial() {
    let h = (*APP).main;
    // The window remains fully transparent to the compositor until all
    // visible children have been laid out and painted synchronously.
    let style = GetWindowLongPtrW(h, -20);
    SetWindowLongPtrW(h, -20, style | 0x80000); // WS_EX_LAYERED
    let transparent = SetLayeredWindowAttributes(h, 0, 0, 2) != 0;
    let saved = std::fs::read((*APP).persistence_dir.join("main-window.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<SavedMainWindow>(&bytes).ok())
        .filter(|saved| SavedMainWindow::from_placement(&saved.placement()).is_some());
    let restored = saved
        .as_ref()
        .is_some_and(|saved| SetWindowPlacement(h, &saved.placement()) != 0);
    if !restored {
        ShowWindow(h, 5);
    }
    layout_main();
    apply_toolbar_size();
    repaint_options(h);
    DwmFlush();
    if transparent {
        SetLayeredWindowAttributes(h, 0, 255, 2);
        DwmFlush();
    }
    // Do not replace the composited surface immediately after revealing it:
    // clearing WS_EX_LAYERED would invalidate the first painted frame.
    if !transparent {
        SetWindowLongPtrW(h, -20, style);
    }
    (*APP).main_presented = true;
}
unsafe fn layout_main() {
    let h = (*APP).main;
    if h.is_null() {
        return;
    }
    let (w, height) = client(h);
    (*APP).split = (*APP).split.clamp(160, (w - 400).max(160));
    let s = if (*APP).categories_visible {
        (*APP).split
    } else {
        0
    };
    show(h, 10, (*APP).categories_visible);
    show(h, 11, (*APP).categories_visible);
    if (*APP).categories_visible {
        place(h, 10, [12, 79, s - 22, 22]);
        place(h, 11, [8, 103, s - 14, height - 132]);
    }
    let list_x = s + 6;
    place(
        h,
        12,
        [
            list_x,
            78,
            w - s - 15,
            (height - 83 - MAIN_FOOTER_HEIGHT).max(1),
        ],
    );
}
unsafe fn selected_downloads() -> Vec<Download> {
    let mut result = Vec::new();
    let list = (*APP).list;
    if list.is_null() {
        return result;
    }
    let mut row = SendMessageW(list, 0x100c, usize::MAX, 2);
    while row >= 0 {
        if let Some(d) = (&(*APP).visible)
            .get(row as usize)
            .and_then(|&idx| (&(*APP).downloads).get(idx))
        {
            result.push(d.clone());
        }
        row = SendMessageW(list, 0x100c, row as usize, 2);
    }
    result
}

unsafe fn sync_main_selection() {
    let selected = selected_downloads();
    (*APP).selected_ids = selected.iter().map(|d| d.id).collect();
    (*APP).selection = selected
        .first()
        .and_then(|d| (*APP).downloads.iter().position(|item| item.id == d.id))
        .unwrap_or(usize::MAX);
}

fn can_resume_download(d: &Download) -> bool {
    matches!(
        d.status,
        Status::Paused | Status::Queued | Status::Cancelled | Status::Error
    )
}

fn batch_action_ids(selected: &[Download], resume: bool) -> Vec<u64> {
    selected
        .iter()
        .filter(|d| {
            selected.len() == 1
                || if resume {
                    can_resume_download(d)
                } else {
                    can_stop_download(d)
                }
        })
        .map(|d| d.id)
        .collect()
}

#[cfg(test)]
mod batch_selection_tests {
    use super::*;

    #[test]
    fn mixed_batch_actions_keep_only_eligible_selected_tasks() {
        let mut http = Download::demo();
        http.id = 10;
        http.real = true;
        http.url = "https://example.invalid/test.bin".into();
        http.status = Status::Running;
        let mut torrent = http.clone();
        torrent.id = 20;
        torrent.url = "magnet:?xt=urn:btih:0123456789012345678901234567890123456789".into();
        torrent.status = Status::Queued;
        let mut paused = http.clone();
        paused.id = 30;
        paused.status = Status::Paused;
        let mut complete = http.clone();
        complete.id = 40;
        complete.status = Status::Complete;
        let tasks = [http, torrent, paused, complete];
        assert_eq!(batch_action_ids(&tasks, false), vec![10, 20]);
        assert_eq!(batch_action_ids(&tasks, true), vec![20, 30]);
        assert_eq!(batch_action_ids(&tasks[3..], true), vec![40]);
        assert!(batch_action_ids(&[], true).is_empty());
    }
}

unsafe fn selected() -> Option<Download> {
    if (*APP).list.is_null() {
        return None;
    }
    let row = SendMessageW((*APP).list, 0x100c, usize::MAX, 2);
    if row < 0 {
        return None;
    }
    let index = *(&(*APP).visible).get(row as usize)?;
    (&(*APP).downloads).get(index).cloned()
}
unsafe fn progress_selected() -> Option<Download> {
    (&(*APP).downloads).get((*APP).active).cloned()
}
#[repr(C)]
struct PropertyFileInfo {
    icon: Handle,
    icon_index: i32,
    attributes: u32,
    display_name: [u16; 260],
    type_name: [u16; 80],
}
#[link(name = "shell32")]
extern "system" {
    fn SHGetFileInfoW(
        path: *const u16,
        attributes: u32,
        info: *mut PropertyFileInfo,
        size: u32,
        flags: u32,
    ) -> usize;
}
#[link(name = "user32")]
extern "system" {
    fn DestroyIcon(icon: Handle) -> i32;
}
unsafe fn properties_file_icon(h: Hwnd, name: &str) -> Handle {
    let mut info: PropertyFileInfo = zeroed();
    SHGetFileInfoW(
        wide(name).as_ptr(),
        0x80,
        &mut info,
        size_of::<PropertyFileInfo>() as u32,
        0x100 | 0x10,
    );
    if !info.icon.is_null() {
        let control = ctrl(h, "STATIC", "", 1982, 3, [24, 15, 44, 44]);
        SendMessageW(control, 0x170, info.icon as usize, 0);
    }
    info.icon
}
unsafe fn properties_can_change_source(d: &Download) -> bool {
    d.real
        && !torrent_source(&d.url)
        && !matches!(
            d.status,
            Status::Running | Status::Stopping | Status::Complete
        )
        && !(*APP)
            .jobs
            .get(&d.id)
            .is_some_and(|job| job.worker.is_some() || job.state.is_some())
        && !crate::transport::part_path_public(Path::new(&d.destination)).exists()
        && !crate::transport::resume_path(Path::new(&d.destination)).exists()
        && !(*APP).replacement_targets.contains_key(&d.id)
}
unsafe fn can_refresh_download_link(d: &Download) -> bool {
    d.real
        && !torrent_source(&d.url)
        && matches!(d.status, Status::Paused | Status::Queued | Status::Error)
        && (*APP).jobs.get(&d.id).is_some_and(|job| {
            job.worker.is_none()
                && job
                    .state
                    .as_ref()
                    .is_some_and(|state| state.can_replace_link(&d.url, &d.url))
        })
}

unsafe fn arm_link_refresh(h: Hwnd, d: &Download) {
    if !can_refresh_download_link(d) {
        return;
    }
    (*APP).waiting_for_slot.remove(&d.id);
    (*APP).requeue_after_stop.remove(&d.id);
    if let Some(task) = (*APP).downloads.iter_mut().find(|task| task.id == d.id) {
        task.status = Status::Paused;
        task.pause_reason = PauseReason::Manual;
    }
    (*APP).persistence_dirty = true;
    (*APP).link_refresh_capture = Some(h);
    SendMessageW(item(h, 1961), 0xcf, 0, 0);
    enable(h, 1983, true);
    enable(h, 1984, true);
    set_text(
        item(h, 1967),
        "Aguardando novo link. Clique no download original no navegador ou cole o endereço acima.",
    );
    present_window(h);
}

unsafe fn capture_refreshed_download_link(url: &str, headers: Option<&str>) -> bool {
    let Some(h) = (*APP).link_refresh_capture else {
        return false;
    };
    let Some(&(id, _)) = (*APP).property_windows.get(&h) else {
        (*APP).link_refresh_capture = None;
        return false;
    };
    let Some(d) = (*APP).downloads.iter().find(|d| d.id == id) else {
        return false;
    };
    if !can_refresh_download_link(d)
        || d.url == url
        || !(*APP)
            .jobs
            .get(&id)
            .and_then(|job| job.state.as_ref())
            .is_some_and(|state| state.can_replace_link(&d.url, url))
    {
        return false;
    }
    (*APP).link_refresh_capture = None;
    (*APP)
        .pending_browser_headers
        .insert(h, (url.to_owned(), headers.unwrap_or_default().to_owned()));
    set_text(item(h, 1961), url);
    set_text(
        item(h, 1967),
        "Novo endereço capturado. Clique em Retomar novo endereço para verificar o parcial.",
    );
    present_window(h);
    true
}

unsafe fn resume_with_new_address(h: Hwnd, idx: usize, old: Download) {
    let candidate = get_text(item(h, 1961)).trim().to_owned();
    if !can_refresh_download_link(&old)
        || !crate::browser_bridge::valid_url(&candidate)
        || candidate == old.url
    {
        set_text(
            item(h, 1967),
            "Informe um novo endereço HTTP/HTTPS válido para o parcial.",
        );
        return;
    }
    let headers = (*APP)
        .pending_browser_headers
        .get(&h)
        .filter(|(url, _)| url == &candidate)
        .map(|(_, headers)| headers.clone())
        .unwrap_or_default();
    let options = crate::transport::HttpRequestOptions {
        reference: old.reference.clone(),
        username: old.http_username.clone(),
        password: old.http_password.clone(),
        browser_headers: headers.clone(),
        proxy: Default::default(),
        site_credentials: Vec::new(),
    };
    if let Err(error) = options.validate(&candidate) {
        set_text(item(h, 1967), &error.to_string());
        return;
    }
    let state = (*APP)
        .jobs
        .get_mut(&old.id)
        .and_then(|job| job.state.as_mut())
        .unwrap();
    if let Err(error) = state.prepare_link_replacement(&old.url, &candidate) {
        set_text(item(h, 1967), &error.to_string());
        return;
    }
    let d = &mut (&mut (*APP).downloads)[idx];
    d.url = candidate;
    d.browser_headers = headers;
    d.status = Status::Paused;
    d.pause_reason = PauseReason::Manual;
    d.error.clear();
    d.set_resume_capability(None);
    (*APP).waiting_for_slot.remove(&old.id);
    (*APP).requeue_after_stop.remove(&old.id);
    (*APP).persistence_dirty = true;
    // Persist the proposed URL and the original partial identity before any
    // new bytes can arrive. A restart repeats the same validation.
    if let Err(error) = save_persisted_downloads() {
        (&mut (*APP).downloads)[idx] = old;
        set_text(
            item(h, 1967),
            &format!("Não foi possível salvar o novo endereço: {error}"),
        );
        return;
    }
    (*APP).link_refresh_capture = None;
    close_window(h);
    set_text(
        item((*APP).main, 13),
        "Verificando novo endereço e os bytes do parcial antes de retomar…",
    );
    start_real(idx);
    rebuild_list();
    update_controls();
}
unsafe fn properties_can_change_http_options(d: &Download) -> bool {
    d.real
        && !torrent_source(&d.url)
        && !matches!(
            d.status,
            Status::Running | Status::Stopping | Status::Complete
        )
        && !(*APP)
            .jobs
            .get(&d.id)
            .is_some_and(|job| job.worker.is_some())
}
unsafe fn properties_command(h: Hwnd, id: i32) {
    let Some(&(download_id, _)) = (*APP).property_windows.get(&h) else {
        return;
    };
    let Some(idx) = (*APP).downloads.iter().position(|d| d.id == download_id) else {
        close_window(h);
        return;
    };
    let old = (&(*APP).downloads)[idx].clone();
    match id {
        1983 => arm_link_refresh(h, &old),
        1984 => resume_with_new_address(h, idx, old),
        1969 if properties_can_change_source(&old) => {
            let current = PathBuf::from(get_text(item(h, 1959)));
            if let (Some(parent), Some(name)) = (current.parent(), current.file_name()) {
                if let Some(folder) = browse_for_folder(h, 1959, parent.to_path_buf()) {
                    set_text(
                        item(h, 1959),
                        &Path::new(&folder).join(name).to_string_lossy(),
                    );
                }
            }
        }
        1980 => {
            if !file_action(&old, 140, h) {
                MessageBoxW(
                    h,
                    wide(ui_text("Arquivo não encontrado ou excluído")).as_ptr(),
                    wide("FlowDM").as_ptr(),
                    0x30,
                );
            }
        }
        1968 => {
            let destination = get_text(item(h, 1959));
            let url = get_text(item(h, 1961));
            let description = get_text(item(h, 1963));
            let editable_options = properties_can_change_http_options(&old);
            let mut options = crate::transport::HttpRequestOptions {
                reference: old.reference.clone(),
                username: old.http_username.clone(),
                password: old.http_password.clone(),
                browser_headers: old.browser_headers.clone(),
                proxy: Default::default(),
                site_credentials: Vec::new(),
            };
            if editable_options {
                options.reference = get_text(item(h, 1974)).trim().to_owned();
                options.username = get_text(item(h, 1976));
                let password = get_text(item(h, 1978));
                options.password = if password.is_empty() {
                    None
                } else {
                    Some(password)
                };
                let origin_changed = url::Url::parse(&url).ok().map(|u| u.origin())
                    != url::Url::parse(&old.url).ok().map(|u| u.origin());
                if origin_changed && !old.http_username.is_empty() && !options.username.is_empty() {
                    MessageBoxW(h, wide(ui_text("Limpe o usuário e a senha antes de alterar o servidor. Depois configure as credenciais do novo endereço.")).as_ptr(), wide("FlowDM").as_ptr(), 0x30);
                    return;
                }
                if old.downloaded() > 0
                    && (options.username != old.http_username || options.reference != old.reference)
                {
                    MessageBoxW(h, wide(ui_text("Para alterar usuário ou referência com progresso parcial, cancele o download primeiro. Você pode corrigir a senha do mesmo usuário.")).as_ptr(), wide("FlowDM").as_ptr(), 0x30);
                    return;
                }
                if let Err(e) = options.validate(&url) {
                    MessageBoxW(
                        h,
                        wide(&e.to_string()).as_ptr(),
                        wide("FlowDM").as_ptr(),
                        0x30,
                    );
                    return;
                }
            }
            let changed = destination != old.destination || url != old.url;
            if changed {
                if !properties_can_change_source(&old)
                    || !crate::browser_bridge::valid_url(&url)
                    || (*APP).downloads.iter().any(|d| {
                        d.id != download_id && d.destination.eq_ignore_ascii_case(&destination)
                    })
                {
                    MessageBoxW(
                        h,
                        wide(ui_text(
                            "Endereço ou destino inválido, ocupado ou protegido pelo download.",
                        ))
                        .as_ptr(),
                        wide("FlowDM").as_ptr(),
                        0x30,
                    );
                    return;
                }
                if !valid_new_download(h, &url, &destination) {
                    return;
                }
            }
            if old.real && !torrent_source(&old.url) {
                let d = &mut (&mut (*APP).downloads)[idx];
                d.description = description;
                if editable_options {
                    d.reference = options.reference;
                    d.http_username = options.username;
                    d.http_password = options.password;
                }
                if changed {
                    d.destination = destination;
                    d.url = url;
                    d.name = Path::new(&d.destination)
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned();
                    d.total = 0;
                    d.total_known = false;
                    d.cancelled_bytes = 0;
                    d.last_rate = 0;
                    d.last_remaining = 0;
                    d.set_resume_capability(None);
                    d.status = Status::Queued;
                    d.error.clear();
                    d.last_attempt_at.clear();
                    d.started_at.clear();
                }
                (*APP).persistence_dirty = true;
                rebuild_list();
                update_controls();
            }
            close_window(h);
        }
        _ => {}
    }
}
unsafe fn open_download_properties(d: Download) {
    if let Some((&h, _)) = (*APP)
        .property_windows
        .iter()
        .find(|(_, (id, _))| *id == d.id)
    {
        present_window(h);
        return;
    }
    let extension = Path::new(&d.name)
        .extension()
        .and_then(|value| value.to_str())
        .map(|value| format!("{} file", value.to_uppercase()))
        .unwrap_or_else(|| ui_text("Tipo desconhecido").to_owned());
    let size_text = if d.total_known {
        format!("{} ({} Bytes)", size(d.total), d.total)
    } else {
        ui_text("Desconhecido").to_owned()
    };
    let result = if !d.error.trim().is_empty() {
        d.error.clone()
    } else if d.status == Status::Cancelled {
        ui_text("O download foi cancelado pelo usuário.").to_owned()
    } else if d.status == Status::Paused {
        ui_text("Download pausado.").to_owned()
    } else {
        status(&d)
    };
    let h = window(
        ui_text("Propriedades do arquivo"),
        700,
        570,
        (*APP).main,
        false,
    );
    let icon = properties_file_icon(h, &d.name);
    (*APP).property_windows.insert(h, (d.id, icon));
    label(h, &d.name, 1951, [82, 22, 590, 30]);
    label(h, ui_text("Tipo:"), 1952, [24, 68, 145, 24]);
    label(h, &extension, 1953, [170, 68, 490, 24]);
    label(h, ui_text("Estado:"), 1954, [24, 98, 145, 24]);
    let progress =
        if matches!(d.status, Status::Paused | Status::Cancelled) && d.total_known && d.total > 0 {
            format!("{}%", decimal(d.list_fraction() * 100.0, 2))
        } else {
            status(&d)
        };
    label(h, &progress, 1955, [170, 98, 490, 24]);
    label(h, ui_text("Tamanho:"), 1956, [24, 128, 145, 24]);
    label(h, &size_text, 1957, [170, 128, 490, 24]);
    label(h, ui_text("Salvar em:"), 1958, [24, 165, 145, 24]);
    edit(h, &d.destination, 1959, [170, 160, 380, 30]);
    button(h, ui_text("Procurar..."), 1969, [560, 160, 110, 30]);
    label(h, ui_text("Endereço:"), 1960, [24, 205, 145, 24]);
    edit(h, &d.url, 1961, [170, 200, 500, 30]);
    label(h, ui_text("Descrição:"), 1962, [24, 245, 145, 24]);
    edit(h, &d.description, 1963, [170, 240, 500, 30]);
    let editable = properties_can_change_source(&d);
    let editable_description = d.real && !torrent_source(&d.url);
    let refreshable = can_refresh_download_link(&d);
    SendMessageW(item(h, 1959), 0xcf, (!editable) as usize, 0);
    SendMessageW(
        item(h, 1961),
        0xcf,
        (!(editable || refreshable)) as usize,
        0,
    );
    SendMessageW(item(h, 1963), 0xcf, (!editable_description) as usize, 0);
    enable(h, 1969, editable);
    if !editable {
        label(
            h,
            if refreshable {
                "Destino protegido. O novo endereço será verificado antes de retomar."
            } else {
                ui_text(
                    "Destino e endereço protegidos enquanto houver arquivo parcial ou concluído.",
                )
            },
            1970,
            [24, 272, 646, 30],
        );
    }
    label(h, ui_text("Página de origem:"), 1971, [24, 310, 145, 24]);
    label(
        h,
        if d.reference.is_empty() {
            ui_text("Desconhecido")
        } else {
            &d.reference
        },
        1972,
        [170, 310, 500, 24],
    );
    label(
        h,
        tr((*APP).language, "reference"),
        1973,
        [24, 344, 145, 24],
    );
    edit(h, &d.reference, 1974, [170, 340, 500, 30]);
    label(h, ui_text("Usuário"), 1975, [24, 382, 145, 24]);
    edit(h, &d.http_username, 1976, [170, 378, 215, 30]);
    label(h, ui_text("Senha"), 1977, [400, 382, 80, 24]);
    ctrl(
        h,
        "EDIT",
        d.http_password.as_deref().unwrap_or(""),
        1978,
        TABSTOP | 0x00800000 | 0x80 | 0x20,
        [480, 378, 190, 30],
    );
    for id in [1974, 1976, 1978] {
        enable(h, id, properties_can_change_http_options(&d));
    }
    label(
        h,
        ui_text("Senha apenas nesta sessão. Autenticação Basic por HTTPS."),
        1979,
        [24, 412, 646, 24],
    );
    label(h, ui_text("Última tentativa:"), 1964, [24, 449, 145, 24]);
    label(h, &d.last_attempt_at, 1965, [170, 449, 490, 24]);
    label(h, ui_text("Resultado:"), 1966, [24, 478, 145, 24]);
    label(h, &result, 1967, [170, 478, 500, 42]);
    button(h, "Capturar novo endereço", 1983, [24, 530, 195, 30]);
    button(h, "Retomar novo endereço", 1984, [226, 530, 187, 30]);
    enable(h, 1983, refreshable);
    enable(h, 1984, refreshable);
    button(h, ui_text("Abrir"), 1980, [420, 530, 120, 30]);
    enable(h, 1980, completed_local_file(&d).is_some());
    button(h, ui_text("OK"), 1968, [550, 530, 120, 30]);
    theme();
    ShowWindow(h, 5);
    present_window(h);
}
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
    for id in 210..=228 {
        show(h, id, tab == 0);
    }
    for id in 240..=247 {
        show(h, id, tab == 1);
    }
    for id in 260..=268 {
        show(h, id, tab == 2);
    }
    show(h, 247, preferences.progress_show_hide_buttons);
    show(h, 266, preferences.progress_show_hide_buttons);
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
unsafe fn open_add_url() {
    if (*APP).closing {
        return;
    }
    if !(*APP).add_url_window.is_null() {
        ShowWindow((*APP).add_url_window, 5);
        present_window((*APP).add_url_window);
        SetFocus(item((*APP).add_url_window, 1901));
        return;
    }
    let h = window(ui_text("Adicionar nova URL"), 560, 150, (*APP).main, false);
    (*APP).add_url_window = h;
    label(h, ui_text("URL"), 1900, [18, 24, 52, 26]);
    edit(h, "", 1901, [72, 20, 365, 30]);
    button(h, ui_text("OK"), 1904, [455, 20, 85, 30]);
    button(h, ui_text("Cancelar"), 1905, [455, 64, 85, 30]);
    checkbox(h, ui_text("Usar autorização"), 1906, [18, 64, 205, 24]);
    enable(h, 1906, false);
    label(h, ui_text("Em breve"), 1907, [225, 64, 80, 24]);
    label(h, ui_text("Usuário"), 1908, [18, 104, 52, 26]);
    edit(h, "", 1909, [72, 100, 150, 30]);
    enable(h, 1909, false);
    label(h, ui_text("Senha"), 1910, [237, 104, 55, 26]);
    edit(h, "", 1911, [300, 100, 137, 30]);
    enable(h, 1911, false);
    theme();
    ShowWindow(h, 5);
    present_window(h);
    SetFocus(item(h, 1901));
}
unsafe fn finish_add_url(h: Hwnd, accept: bool) {
    if !accept || h != (*APP).add_url_window {
        close_window(h);
        return;
    }
    let url = get_text(item(h, 1901)).trim().to_owned();
    if !crate::browser_bridge::valid_url(&url) {
        MessageBoxW(
            h,
            wide(ui_text("Informe uma URL HTTP ou HTTPS válida.")).as_ptr(),
            wide("FlowDM").as_ptr(),
            0x30,
        );
        SetFocus(item(h, 1901));
        return;
    }
    close_window(h);
    let preferences = read_download_preferences(&(*APP).persistence_dir).unwrap_or_default();
    let confirm = open_confirm(false);
    if confirm.is_null() {
        return;
    }
    set_text(item(confirm, 301), &url);
    if !preferences.start_show_confirmation {
        set_text(item(confirm, 306), &default_destination());
        accept_download(confirm, !preferences.start_queue_only);
        return;
    }
    refresh_confirmation_metadata(confirm, &url, None);
    present_window(confirm);
}
unsafe fn open_confirm(force_new: bool) -> Hwnd {
    if (*APP).closing {
        return null_mut();
    }
    if !force_new && !(*APP).confirm.is_null() {
        ShowWindow((*APP).confirm, 5);
        present_window((*APP).confirm);
        return (*APP).confirm;
    }
    let h = window(
        ui_text("Informação do arquivo de download"),
        700,
        325,
        null_mut(),
        false,
    );
    let cascade = ((*APP).confirm_windows.len() as i32 % 8) * 28;
    SetWindowPos(
        h,
        null_mut(),
        150 + cascade,
        100 + cascade,
        0,
        0,
        0x0001 | 0x0004,
    );
    (*APP).confirm = h;
    (*APP).confirm_windows.push(h);
    let initial_output = if !(*APP).startup_consumed {
        startup_argument("--output")
    } else {
        None
    };
    let initial_url = if !(*APP).startup_consumed {
        startup_argument("--url")
    } else {
        None
    };
    (*APP).startup_consumed = true;
    (*APP).suggested_destinations.remove(&h);
    label(h, "URL", 300, [20, 22, 94, 24]);
    edit(
        h,
        &initial_url.clone().unwrap_or_default(),
        301,
        [115, 18, 545, 28],
    );
    // Sugere um nome seguro ao colar URL, mas não altera escolhas manuais.
    SendMessageW(item(h, 301), 0xc5, 32768, 0);
    SetWindowSubclass(item(h, 301), Some(magnet_paste_subclass), 8, 0);
    label(h, ui_text("Categoria"), 302, [20, 63, 94, 24]);
    let combo = ctrl(
        h,
        "COMBOBOX",
        "",
        303,
        TABSTOP | 0x200003,
        [115, 59, 280, 250],
    );
    for i in 0..CATS.len() {
        SendMessageW(combo, 0x143, 0, wide(category_text(i)).as_ptr() as isize);
    }
    SendMessageW(combo, 0x14e, 0, 0);
    label(h, ui_text("Fila"), 314, [450, 63, 35, 24]);
    let queue_combo = ctrl(
        h,
        "COMBOBOX",
        "",
        315,
        TABSTOP | 0x200003,
        [485, 59, 175, 230],
    );
    for q in &(*APP).queue_plan.queues {
        SendMessageW(
            queue_combo,
            0x143,
            0,
            wide(localized_queue_name(active_language(), &q.name)).as_ptr() as isize,
        );
    }
    let qi = (*APP)
        .queue_plan
        .queues
        .iter()
        .position(|q| q.id == (*APP).queue_plan.default_queue)
        .unwrap_or(0);
    SendMessageW(queue_combo, 0x14e, qi, 0);
    button(h, "+", 304, [405, 59, 30, 28]);
    enable(h, 304, false);
    label(h, ui_text("Salvar como..."), 305, [20, 104, 94, 24]);
    let initial_destination = initial_output.clone().unwrap_or_else(default_destination);
    edit(h, &initial_destination, 306, [115, 100, 545, 28]);
    if let Some(name) = Path::new(&initial_destination)
        .file_name()
        .and_then(|n| n.to_str())
    {
        let suggested_category = queues::classify(name);
        if suggested_category > 0 {
            SendMessageW(combo, 0x14e, suggested_category, 0);
        }
    }
    checkbox(
        h,
        ui_text("Relembrar este caminho para a categoria"),
        307,
        [115, 141, 545, 24],
    );
    set_check(h, 307, (*APP).remember_path);
    label(h, ui_text("Descrição"), 308, [20, 181, 94, 24]);
    edit(h, "", 309, [115, 177, 545, 28]);
    // A escolha de conexões permanece na configuração geral; a confirmação
    // usa o valor padrão sem expor esse ajuste nesta tela.
    button(h, ui_text("Baixar mais tarde"), 311, [115, 250, 170, 34]);
    let queue_only = read_download_preferences(&(*APP).persistence_dir)
        .unwrap_or_default()
        .start_queue_only;
    button(
        h,
        if queue_only {
            "Adicionar à fila"
        } else {
            ui_text("Iniciar download")
        },
        312,
        [300, 250, 170, 34],
    );
    button(h, ui_text("Cancelar"), 313, [490, 250, 170, 34]);
    if initial_output.is_none() {
        (*APP).suggested_destinations.insert(h, initial_destination);
        if let Some(url) = initial_url {
            refresh_confirmation_metadata(h, &url, None);
        }
    }
    if (*APP).confirm_windows.len() == 1 {
        EnableWindow((*APP).main, 0);
    }
    theme();
    ShowWindow(h, 5);
    SetFocus(item(h, 301));
    h
}
unsafe fn focused_confirmation() -> Hwnd {
    let mut focused = GetFocus();
    while !focused.is_null() {
        if (*APP).confirm_windows.contains(&focused) {
            return focused;
        }
        focused = GetParent(focused);
    }
    (*APP).confirm
}
unsafe fn accept_download(h: Hwnd, start: bool) {
    if (*APP).closing || (*APP).metadata_pending.contains_key(&h) {
        return;
    }
    let preferences = read_download_preferences(&(*APP).persistence_dir).unwrap_or_default();
    let start = start && !preferences.start_queue_only;
    let url = get_text(item(h, 301));
    if crate::torrent::is_magnet_source(url.trim_start()) {
        close_window(h);
        open_torrent_with_source(&url);
        return;
    }
    // If the user passed an HTTP URL on the command line, the filename is
    // suggested by open_confirm; manual edits to the destination take precedence.
    let destination = get_text(item(h, 306));
    if url.trim().is_empty() || destination.trim().is_empty() {
        MessageBoxW(
            h,
            wide(ui_text(
                "Preencha URL e destino absoluto para baixar o arquivo.",
            ))
            .as_ptr(),
            wide("FlowDM").as_ptr(),
            0x30,
        );
        return;
    }
    let duplicate_approved = (*APP)
        .duplicate_bypass
        .take()
        .is_some_and(|approved| approved == url);
    if !duplicate_approved {
        if let Some(target) = duplicate_download_id(&url) {
            let policy = read_duplicate_policy();
            open_duplicate_dialog(h, target, start);
            if policy != 0 {
                set_check((*APP).duplicate_window, 1832, policy == 1);
                set_check((*APP).duplicate_window, 1833, policy == 2);
                set_check((*APP).duplicate_window, 1834, policy == 3);
                set_check((*APP).duplicate_window, 1835, true);
                finish_duplicate_dialog(true);
            }
            return;
        }
    }
    if !valid_new_download(h, &url, &destination) {
        (*APP).pending_replacement = None;
        return;
    }
    let mut d = Download::demo();
    d.browser_headers = (*APP)
        .pending_browser_headers
        .remove(&h)
        .filter(|(original, _)| original == &url)
        .map(|(_, headers)| headers)
        .unwrap_or_default();
    d.real = true;
    d.total = 0;
    d.total_known = false;
    d.set_resume_capability(None);
    d.connections = crate::server_connections::new_download_limit(
        &(*APP).persistence_dir,
        &url,
        (*APP).default_connections,
    );
    d.id = (*APP).next_id;
    (*APP).next_id += 1;
    d.name = destination
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or("Arquivo-demo")
        .to_string();
    d.url = url;
    d.destination = destination.clone();
    if let Some((stage, target)) = (*APP).pending_replacement.as_ref() {
        if stage == &destination {
            d.name = Path::new(target)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(&d.name)
                .to_owned();
        }
    }
    d.description = get_text(item(h, 309));
    d.parts = [0; 32];
    d.category = SendMessageW(item(h, 303), 0x147, 0, 0).clamp(0, 6) as usize;
    if d.category == 0 && !(*APP).manual_category_selection.contains(&h) {
        d.category = queues::classify(&d.name);
    }
    let queue_index = SendMessageW(item(h, 315), 0x147, 0, 0).max(0) as usize;
    let queue_id = (&(*APP).queue_plan.queues)
        .get(queue_index)
        .map(|q| q.id)
        .unwrap_or((*APP).queue_plan.default_queue);
    let download_id = d.id;
    if let Some((stage, target)) = (*APP).pending_replacement.take() {
        if stage == destination {
            (*APP).replacement_targets.insert(download_id, target);
            if let Err(error) = persist_replacement_targets() {
                set_text(
                    item((*APP).main, 13),
                    &format!("Replacement recovery metadata could not be saved: {error}"),
                );
            }
        }
    }
    (*APP).remember_path = check(h, 307);
    if (*APP).remember_path {
        let folder = destination
            .rsplit_once(['\\', '/'])
            .map(|(p, _)| p)
            .unwrap_or(FOLDERS[d.category]);
        (*APP).remembered_paths[d.category] = folder.into();
        (*APP).queue_plan.category_dirs[d.category] = folder.into();
        (*APP).queue_dirty = true;
    }
    d.status = Status::Queued;
    d.limit = active_user_settings().new_task_limit();
    close_window((*APP).progress);
    (*APP).downloads.push(d);
    (*APP).queue_plan.assign(download_id, queue_id);
    (*APP).queue_dirty = true;
    (*APP).persistence_dirty = true;
    (*APP).selection = (*APP).downloads.len() - 1;
    (*APP).category = -1;
    close_window(h);
    rebuild_list();
    if start {
        start_real((*APP).selection);
        open_progress_if_started();
    }
}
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

#[link(name = "user32")]
extern "system" {
    #[link_name = "RedrawWindow"]
    fn redraw_options_window(h: Hwnd, rect: *const Rect, region: Handle, flags: u32) -> i32;
}
unsafe fn repaint_options(h: Hwnd) {
    // Redraw the complete client area and its visible children together.
    // RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN | RDW_UPDATENOW
    redraw_options_window(h, null(), null_mut(), 0x185);
}
unsafe fn save_special_keys_dialog(h: Hwnd) -> bool {
    let settings = crate::browser_rules::SpecialKeySettings {
        enabled: check(h, 1841),
        alt: check(h, 1842),
        shift: check(h, 1843),
        ctrl: check(h, 1844),
        delete: check(h, 1845),
        force_enabled: check(h, 1847),
        force_alt: check(h, 1848),
        force_shift: check(h, 1849),
        force_ctrl: check(h, 1850),
        force_insert: check(h, 1851),
        force_right_click: check(h, 1858),
        force_downloads_only: check(h, 1853),
    };
    if let Err(error) = crate::browser_rules::write_special_key_settings(&settings) {
        MessageBoxW(
            h,
            wide(&format!(
                "Não foi possível salvar as teclas especiais: {error}"
            ))
            .as_ptr(),
            wide("FlowDM").as_ptr(),
            0x30,
        );
        return false;
    }
    true
}
unsafe fn open_special_keys_dialog() {
    if !(*APP).keyboard_window.is_null() {
        present_window((*APP).keyboard_window);
        return;
    }
    let h = window(
        ui_text("Usando teclas especiais"),
        520,
        560,
        (*APP).options,
        false,
    );
    (*APP).keyboard_window = h;

    label(
        h,
        "________________________________________________________________________________",
        1840,
        [10, 10, 498, 12],
    );
    checkbox(
        h,
        ui_text("Usar a seguinte tecla para impedir downloads com o FlowDM em todos os links:"),
        1841,
        [12, 34, 490, 26],
    );
    let key_settings = crate::browser_rules::read_special_key_settings();
    set_check(h, 1841, key_settings.enabled);
    checkbox(h, "Alt", 1842, [144, 72, 58, 26]);
    checkbox(h, "Shift", 1843, [206, 72, 64, 26]);
    checkbox(h, "Ctrl", 1844, [275, 72, 58, 26]);
    checkbox(h, "Del", 1845, [341, 72, 62, 26]);
    set_check(h, 1842, key_settings.alt);
    set_check(h, 1843, key_settings.shift);
    set_check(h, 1844, key_settings.ctrl);
    set_check(h, 1845, key_settings.delete);
    for id in 1842..=1845 {
        enable(h, id, key_settings.enabled);
    }
    label(
        h,
        "________________________________________________________________________________",
        1846,
        [10, 103, 498, 12],
    );

    checkbox(
        h,
        ui_text("Usar a seguinte tecla para forçar downloads com o FlowDM em todos os links:"),
        1847,
        [12, 123, 490, 26],
    );
    set_check(h, 1847, key_settings.force_enabled);
    checkbox(h, "Alt", 1848, [144, 157, 58, 26]);
    checkbox(h, "Shift", 1849, [206, 157, 64, 26]);
    checkbox(h, "Ctrl", 1850, [275, 157, 58, 26]);
    checkbox(h, "Ins", 1851, [341, 157, 62, 26]);
    set_check(h, 1848, key_settings.force_alt);
    set_check(h, 1849, key_settings.force_shift);
    set_check(h, 1850, key_settings.force_ctrl);
    set_check(h, 1851, key_settings.force_insert);
    for id in 1848..=1851 {
        enable(h, id, key_settings.force_enabled);
    }

    label(
        h,
        ui_text("Dica: Às vezes, depois que você clica sobre um link para fazer o download, uma página da Web carregará dizendo que o download começa em X segundos. Neste caso você precisará desmarcar esta opção para forçar o carregamento com o FlowDM."),
        1852,
        [12, 190, 490, 78],
    );
    checkbox_multiline(
        h,
        ui_text("Usar o botão direito do mouse e clicar sobre o link junto com as teclas especiais, para forçar o download do link"),
        1858,
        [72, 272, 430, 42],
    );
    set_check(h, 1858, key_settings.force_right_click);
    enable(h, 1858, key_settings.force_enabled);
    label(
        h,
        ui_text("Nota 2: Às vezes quando você clica num link, seu navegador solicita outros arquivos AO MESMO TEMPO como scripts Java, páginas web, imagens, etc. Quando você mantém pressionada uma tecla especial, o FlowDM intercepta estes arquivos, e o navegador não solicitará o arquivo necessário pois ele não executará um JavaScript, o qual foi interceptado erroneamente pelo FlowDM. Se você deseja interceptar e baixar somente os arquivos necessários com o FlowDM, por favor, ative a opção abaixo:"),
        1854,
        [12, 322, 490, 108],
    );
    checkbox_multiline(
        h,
        ui_text("Ao pressionar uma tecla especial NÃO capture downloads como páginas web, imagens, scripts e etc."),
        1853,
        [72, 432, 430, 44],
    );
    set_check(h, 1853, key_settings.force_downloads_only);
    enable(h, 1853, key_settings.force_enabled);

    label(
        h,
        "________________________________________________________________________________",
        1855,
        [10, 505, 498, 12],
    );
    button(h, ui_text("OK"), 1856, [145, 518, 82, 30]);
    button(h, ui_text("Cancelar"), 1857, [291, 518, 82, 30]);
    for id in [1852, 1853, 1854, 1858] {
        set_small_control_font(h, id, 10);
    }

    theme();
    ShowWindow(h, 5);
    present_window(h);
}
unsafe fn open_context_menu_dialog() {
    if !(*APP).context_menu_window.is_null() {
        present_window((*APP).context_menu_window);
        return;
    }
    let h = window(
        ui_text("Personalizar o menu de contexto do FlowDM no navegador"),
        520,
        235,
        (*APP).options,
        false,
    );
    (*APP).context_menu_window = h;
    label(
        h,
        "Chrome • Edge • Brave • Opera • Firefox",
        1860,
        [24, 10, 470, 30],
    );
    label(
        h,
        ui_text("Selecione os itens que serão exibidos no menu de contexto do navegador:"),
        1862,
        [24, 55, 470, 30],
    );
    checkbox(
        h,
        ui_text("Fazer o download usando o FlowDM"),
        1863,
        [24, 93, 470, 28],
    );
    set_check(
        h,
        1863,
        crate::browser_rules::read_browser_ui_preferences().context_download_link,
    );
    checkbox(
        h,
        ui_text("Fazer o download de todos os links usando o FlowDM"),
        1864,
        [24, 127, 470, 30],
    );
    set_check(h, 1864, false);
    enable(h, 1864, false);
    label(
        h,
        ui_text("Baixar todos os links ainda não têm suporte."),
        1867,
        [24, 164, 470, 22],
    );
    button(h, ui_text("OK"), 1865, [315, 190, 82, 30]);
    button(h, ui_text("Cancelar"), 1866, [410, 190, 88, 30]);
    theme();
    ShowWindow(h, 5);
    present_window(h);
}
unsafe fn show_panel_custom_tab(h: Hwnd, tab: usize) {
    (*APP).panel_custom_tab = tab;
    set_text(
        item(h, 1871),
        if tab == 0 {
            "• Para players da web"
        } else {
            "Para players da web"
        },
    );
    set_text(
        item(h, 1872),
        if tab == 1 {
            "• Para arquivos selecionados"
        } else {
            "Para arquivos selecionados"
        },
    );
    for id in [
        1873, 1874, 1875, 1876, 1877, 1878, 1879, 1880, 1881, 1882, 1883, 1888, 1889, 1890, 1906,
        1907, 1908, 1909, 1910, 1911,
    ] {
        show(h, id, tab == 0);
    }
    for id in [
        1891, 1892, 1893, 1894, 1895, 1896, 1897, 1898, 1899, 1900, 1901, 1902, 1903, 1912, 1913,
    ] {
        show(h, id, tab == 1);
    }
}
unsafe fn open_panel_custom_dialog() {
    if !(*APP).panel_custom_window.is_null() {
        present_window((*APP).panel_custom_window);
        return;
    }
    let h = window(
        ui_text("Personalizar painéis de download do FlowDM"),
        590,
        510,
        (*APP).options,
        false,
    );
    (*APP).panel_custom_window = h;
    let prefs = crate::browser_rules::read_browser_ui_preferences().panels;
    checkbox(
        h,
        "Mostrar painel sobre players de vídeo e áudio",
        1876,
        [22, 20, 530, 28],
    );
    set_check(h, 1876, prefs.media_enabled);
    checkbox(h, "Modo compacto para players", 1877, [42, 52, 510, 28]);
    set_check(h, 1877, prefs.media_compact);
    label(
        h,
        "Formatos de mídia direta (separados por espaços)",
        1881,
        [22, 90, 530, 24],
    );
    ctrl(h, "EDIT", &prefs.formats, 1883, 0x80, [22, 116, 530, 29]);
    label(
        h,
        "Não mostrar painel nestes domínios (separados por espaços)",
        1908,
        [22, 157, 530, 26],
    );
    ctrl(
        h,
        "EDIT",
        &prefs.excluded_sites,
        1909,
        0x80,
        [22, 185, 530, 29],
    );
    checkbox(
        h,
        "Mostrar painel para links selecionados",
        1899,
        [22, 229, 530, 28],
    );
    set_check(h, 1899, prefs.links_enabled);
    checkbox(h, "Modo compacto para links", 1895, [42, 261, 510, 28]);
    set_check(h, 1895, prefs.links_compact);
    label(
        h,
        "Links somente nestes domínios (vazio = todos)",
        1901,
        [22, 300, 530, 25],
    );
    ctrl(h, "EDIT", &prefs.link_sites, 1902, 0x80, [22, 327, 530, 29]);
    label(
        h,
        "Tamanho mínimo da mídia em KB (0 = sem limite)",
        1888,
        [22, 365, 420, 26],
    );
    ctrl(
        h,
        "EDIT",
        &prefs.minimum_kb.to_string(),
        1889,
        0x80,
        [450, 365, 102, 28],
    );
    label(h, "Com limite, mídias de tamanho desconhecido ficam ocultas. HLS, DASH, DRM e ao vivo indisponíveis.", 1913, [22, 399, 530, 44]);
    button(h, ui_text("OK"), 1914, [382, 460, 82, 30]);
    button(h, ui_text("Cancelar"), 1915, [474, 460, 92, 30]);
    theme();
    ShowWindow(h, 5);
    present_window(h);
}
unsafe fn set_panel_format_checks(h: Hwnd, checked: bool) {
    let list = item(h, 1883);
    let count = SendMessageW(list, 0x1004, 0, 0).max(0) as usize;
    let mut state: LvItem = zeroed();
    state.state = if checked { 0x2000 } else { 0x1000 };
    state.state_mask = 0xf000;
    for row in 0..count {
        SendMessageW(list, 0x102b, row, &state as *const _ as isize);
    }
}
unsafe fn open_add_format_dialog(parent: Hwnd) {
    if !(*APP).add_format_window.is_null() {
        present_window((*APP).add_format_window);
        return;
    }
    let h = window(
        ui_text("Adicionar tipo de arquivo"),
        315,
        150,
        parent,
        false,
    );
    (*APP).add_format_window = h;
    (*APP).add_format_parent = parent;
    ctrl(h, "EDIT", "", 1921, 0x80, [18, 22, 278, 32]);
    button(h, ui_text("OK"), 1922, [55, 78, 88, 30]);
    button(h, ui_text("Cancelar"), 1923, [162, 78, 100, 30]);
    set_small_control_font(h, 1921, 10);
    theme();
    ShowWindow(h, 5);
    SetFocus(item(h, 1921));
    present_window(h);
}
unsafe fn commit_added_format(h: Hwnd) {
    let parent = (*APP).add_format_parent;
    let format = get_text(item(h, 1921))
        .trim()
        .trim_start_matches('.')
        .to_uppercase();
    if format.is_empty() || !format.chars().all(|c| c.is_ascii_alphanumeric()) || parent.is_null() {
        close_window(h);
        return;
    }
    let list = item(parent, 1883);
    let row = SendMessageW(list, 0x1004, 0, 0).max(0) as usize;
    let mut name = wide(&format);
    let mut entry: LvItem = zeroed();
    entry.mask = 1 | 8;
    entry.item = row as i32;
    entry.state = 0x2000;
    entry.state_mask = 0xf000;
    entry.text = name.as_mut_ptr();
    SendMessageW(list, 0x104d, row, &entry as *const _ as isize);
    SendMessageW(list, 0x102b, row, &entry as *const _ as isize);
    let mut clear_selection: LvItem = zeroed();
    clear_selection.state_mask = 2;
    SendMessageW(
        list,
        0x102b,
        usize::MAX,
        &clear_selection as *const _ as isize,
    );
    enable(parent, 1889, false);
    close_window(h);
}
unsafe fn save_address_exceptions(h: Hwnd) -> bool {
    let list = item(h, 1936);
    let count = SendMessageW(list, 0x18b, 0, 0).max(0) as usize; // LB_GETCOUNT
    let Some(original) = (*APP).address_exceptions_baseline.clone() else {
        return false;
    };
    let mut edited = original.clone();
    edited.excluded_url_patterns.clear();
    edited.suppress_cancel_warning = !check(h, 1935);
    for row in 0..count {
        let len = SendMessageW(list, 0x18a, row, 0).max(0) as usize; // LB_GETTEXTLEN
        let mut buffer = vec![0u16; len.saturating_add(1)];
        SendMessageW(list, 0x189, row, buffer.as_mut_ptr() as isize); // LB_GETTEXT
        edited
            .excluded_url_patterns
            .push(String::from_utf16_lossy(&buffer[..len]));
    }
    crate::browser_rules::write_warning_rules(&original, &edited).is_ok()
}

unsafe fn open_address_exceptions_dialog() {
    if !(*APP).address_exceptions_window.is_null() {
        present_window((*APP).address_exceptions_window);
        return;
    }
    let Ok((rules, _)) = crate::browser_rules::read_for_host() else {
        MessageBoxW(
            (*APP).options,
            wide(ui_text("Não foi possível salvar a lista de exceções.")).as_ptr(),
            wide("FlowDM").as_ptr(),
            0x30,
        );
        return;
    };
    (*APP).address_exceptions_baseline = Some(rules.clone());
    let h = window(
        ui_text("Lista de exceções de endereço"),
        620,
        480,
        (*APP).options,
        false,
    );
    (*APP).address_exceptions_window = h;
    checkbox_multiline(
        h,
        ui_text("Mostrar a caixa de diálogo para adicionar um endereço à lista de exceções de um download cancelado"),
        1935,
        [16, 12, 580, 42],
    );
    set_check(h, 1935, !rules.suppress_cancel_warning);
    let entries = rules.excluded_url_patterns;
    label(
        h,
        ui_text("Não iniciar o download automaticamente dos seguintes endereços:"),
        1940,
        [16, 58, 580, 25],
    );
    let list = ctrl(h, "LISTBOX", "", 1936, 0x50a00001, [16, 88, 580, 280]);
    for entry in entries {
        SendMessageW(list, 0x180, 0, wide(&entry).as_ptr() as isize); // LB_ADDSTRING
    }
    label(
        h,
        ui_text("Você pode usar o asterisco para o endereço padrão."),
        1944,
        [16, 370, 580, 22],
    );
    button(h, ui_text("Adicionar"), 1937, [18, 400, 110, 32]);
    button(h, ui_text("Apagar"), 1938, [135, 400, 110, 32]);
    button(h, ui_text("OK"), 1939, [390, 400, 96, 32]);
    button(h, ui_text("Cancelar"), 1945, [496, 400, 100, 32]);
    enable(h, 1938, false);
    for id in [1935, 1936, 1940] {
        set_small_control_font(h, id, 10);
    }
    theme();
    ShowWindow(h, 5);
    present_window(h);
}

unsafe fn open_add_address_exception_dialog() {
    if !(*APP).add_address_exception_window.is_null() {
        present_window((*APP).add_address_exception_window);
        SetFocus(item((*APP).add_address_exception_window, 1941));
        return;
    }
    let h = window(
        ui_text("Adicionar um endereço à lista de exceções"),
        660,
        120,
        (*APP).address_exceptions_window,
        false,
    );
    (*APP).add_address_exception_window = h;
    label(h, "URL", 1940, [14, 20, 60, 30]);
    ctrl(
        h,
        "EDIT",
        "",
        1941,
        TABSTOP | 0x00800000 | 0x0004 | 0x0080,
        [82, 16, 560, 36],
    );
    button(h, ui_text("OK"), 1942, [380, 70, 115, 32]);
    button(h, ui_text("Cancelar"), 1943, [510, 70, 132, 32]);
    set_small_control_font(h, 1940, 10);
    set_small_control_font(h, 1941, 10);
    theme();
    ShowWindow(h, 5);
    SetFocus(item(h, 1941));
    present_window(h);
}

unsafe fn commit_address_exception(h: Hwnd) {
    let parent = (*APP).address_exceptions_window;
    let entry = get_text(item(h, 1941)).trim().to_owned();
    if crate::browser_rules::validate_address_pattern(&entry).is_err() {
        MessageBoxW(
            h,
            wide(ui_text("Digite um endereço sem espaços.")).as_ptr(),
            wide(ui_text("Endereço inválido")).as_ptr(),
            0x30,
        );
        SetFocus(item(h, 1941));
        return;
    }
    if parent.is_null() {
        close_window(h);
        return;
    }
    let list = item(parent, 1936);
    let count = SendMessageW(list, 0x18b, 0, 0).max(0) as usize;
    for row in 0..count {
        let len = SendMessageW(list, 0x18a, row, 0).max(0) as usize;
        let mut buffer = vec![0u16; len.saturating_add(1)];
        SendMessageW(list, 0x189, row, buffer.as_mut_ptr() as isize);
        if String::from_utf16_lossy(&buffer[..len]).eq_ignore_ascii_case(&entry) {
            SendMessageW(list, 0x186, row, 0); // LB_SETCURSEL
            enable(parent, 1938, true);
            close_window(h);
            return;
        }
    }
    if count >= 128 {
        MessageBoxW(
            h,
            wide(ui_text("Limite de 128 padrões atingido.")).as_ptr(),
            wide("FlowDM").as_ptr(),
            0x30,
        );
        return;
    }
    let row = SendMessageW(list, 0x180, 0, wide(&entry).as_ptr() as isize);
    if row >= 0 {
        SendMessageW(list, 0x186, row as usize, 0);
        enable(parent, 1938, true);
    }
    close_window(h);
}

unsafe fn delete_selected_address_exception(h: Hwnd) {
    let list = item(h, 1936);
    let selected = SendMessageW(list, 0x188, 0, 0); // LB_GETCURSEL
    if selected >= 0 {
        SendMessageW(list, 0x182, selected as usize, 0); // LB_DELETESTRING
    }
    let count = SendMessageW(list, 0x18b, 0, 0);
    let next = if count <= 0 {
        -1
    } else {
        selected.min(count - 1)
    };
    if next >= 0 {
        SendMessageW(list, 0x186, next as usize, 0);
    }
    enable(h, 1938, next >= 0);
}

unsafe fn open_panel_exceptions_dialog(parent: Hwnd) {
    if !(*APP).exceptions_window.is_null() {
        present_window((*APP).exceptions_window);
        return;
    }
    let h = window(
        ui_text("Exceções do painel de download"),
        490,
        300,
        parent,
        false,
    );
    (*APP).exceptions_window = h;
    label(
        h,
        ui_text("Não mostrar o painel de download do FlowDM para os seguintes sites:"),
        1930,
        [18, 16, 450, 28],
    );
    ctrl(
        h,
        "EDIT",
        "*.gstatic.com media.tenor.co media*.giphy.com",
        1931,
        0x00200000 | 0x4 | 0x40 | 0x80,
        [18, 54, 450, 126],
    );
    label(
        h,
        ui_text("Separe os nomes por espaços. Você pode usar asterisco como curinga."),
        1934,
        [18, 190, 450, 28],
    );
    button(h, ui_text("OK"), 1932, [268, 230, 82, 30]);
    button(h, ui_text("Cancelar"), 1933, [360, 230, 106, 30]);
    set_small_control_font(h, 1930, 10);
    set_small_control_font(h, 1931, 10);
    set_small_control_font(h, 1934, 10);
    theme();
    ShowWindow(h, 5);
    present_window(h);
}
const BROWSER_REGISTRATION_DONE: u32 = 0x8006;
static BROWSER_REGISTRATION_PENDING: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);
static BROWSER_REGISTRATION_RESULT: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

unsafe fn refresh_browser_registration_status(h: Hwnd) {
    use std::sync::atomic::Ordering;
    let pending = BROWSER_REGISTRATION_PENDING.load(Ordering::Acquire);
    let mut failed = false;
    let mut any_registered = false;
    for (ids, key) in [
        (
            &[5020, 5021, 5024][..],
            crate::browser_registration::BRAVE_CHROME_KEY,
        ),
        (&[5022][..], crate::browser_registration::EDGE_KEY),
        (&[5023][..], crate::browser_registration::FIREFOX_KEY),
    ] {
        let value = crate::browser_registration::query_default_value(key);
        failed |= value.is_err();
        for &id in ids {
            any_registered |= value.as_ref().is_ok_and(|entry| entry.is_some());
            set_check(h, id, value.as_ref().is_ok_and(|entry| entry.is_some()));
            enable(h, id, !pending && value.is_ok());
        }
    }
    set_text(
        item(h, 5026),
        if failed {
            ui_text("Não foi possível consultar o Registro.")
        } else if any_registered {
            // Item 08: already installed guidance.
            ui_text("Extensão já registrada: confira a versão na página de extensões do navegador.")
        } else {
            ui_text("Marque um navegador para registrar a extensão do FlowDM.")
        },
    );
    enable(h, 5003, !pending && any_registered && !failed);
}

unsafe fn refresh_browser_registration(h: Hwnd) {
    use std::sync::atomic::Ordering;
    if BROWSER_REGISTRATION_PENDING.swap(true, Ordering::AcqRel) {
        refresh_browser_registration_status(h);
        return;
    }

    // Use the current checkbox snapshot: only explicitly enabled targets are
    // refreshed. Brave and Chrome share one registration.
    let mut targets = Vec::new();
    if check(h, 5020) || check(h, 5021) || check(h, 5024) {
        targets.push((
            "--BraveChrome",
            "Brave, Chrome e Opera (integração compartilhada)",
        ));
    }
    if check(h, 5022) {
        targets.push(("--Edge", "Microsoft Edge"));
    }
    if check(h, 5023) {
        targets.push(("--Firefox", "Mozilla Firefox"));
    }
    if targets.is_empty() {
        BROWSER_REGISTRATION_PENDING.store(false, Ordering::Release);
        refresh_browser_registration_status(h);
        return;
    }

    refresh_browser_registration_status(h);
    let executable = std::env::current_exe().map(|path| path.with_file_name("FluxoDM-Browser.exe"));
    let main = (*APP).main as usize;
    std::thread::spawn(move || {
        use std::process::Command;
        let mut report = Vec::new();
        for (argument, browser) in targets {
            let result = executable
                .as_ref()
                .map_err(|error| error.to_string())
                .and_then(|helper| {
                    Command::new(helper)
                        .args(["--refresh-registration", argument])
                        .output()
                        .map_err(|error| error.to_string())
                });
            match result {
                Ok(output) if output.status.success() => {
                    report.push(format!("{browser}: registro atualizado."));
                }
                Ok(output) => {
                    let detail = String::from_utf8_lossy(&output.stderr).trim().to_string();
                    let detail = if detail.is_empty() {
                        format!("o auxiliar terminou com código {}.", output.status)
                    } else {
                        detail
                    };
                    report.push(format!("{browser}: falha — {detail}"));
                }
                Err(error) => report.push(format!("{browser}: falha — {error}")),
            }
        }
        let message = report.join("\n");
        if let Ok(mut result) = BROWSER_REGISTRATION_RESULT.lock() {
            *result = Some(message);
        }
        BROWSER_REGISTRATION_PENDING.store(false, Ordering::Release);
        unsafe {
            PostMessageW(main as Hwnd, BROWSER_REGISTRATION_DONE, 1, 0);
        }
    });
}

unsafe fn change_browser_registration(h: Hwnd, id: i32) {
    use std::sync::atomic::Ordering;
    let Some(target) = crate::browser_registration::checkbox_target(id) else {
        return;
    };
    let desired = check(h, id);
    if BROWSER_REGISTRATION_PENDING.swap(true, Ordering::AcqRel) {
        refresh_browser_registration_status(h);
        return;
    }
    refresh_browser_registration_status(h);
    let action = if desired { "--enable" } else { "--disable" };
    let result = std::env::current_exe().and_then(|exe| {
        std::process::Command::new(exe.with_file_name("FluxoDM-Browser.exe"))
            .args(["--set-registration", action, target])
            .spawn()
    });
    match result {
        Ok(mut child) => {
            let main = (*APP).main as usize;
            std::thread::spawn(move || {
                let _ = child.wait();
                BROWSER_REGISTRATION_PENDING.store(false, Ordering::Release);
                PostMessageW(main as Hwnd, BROWSER_REGISTRATION_DONE, 0, 0);
            });
        }
        Err(error) => {
            BROWSER_REGISTRATION_PENDING.store(false, Ordering::Release);
            refresh_browser_registration_status(h);
            MessageBoxW(
                h,
                wide(&error.to_string()).as_ptr(),
                wide("FlowDM").as_ptr(),
                0x30,
            );
        }
    }
}
unsafe fn options_tab_visibility(h: Hwnd) {
    let tab = (*APP).options_tab;
    let starts = [5000, 5100, 5200, 5300, 5400, 5500, 5600, 5700, 5800];

    // Close combo popups before changing pages; their drop-down windows can
    // otherwise remain painted after their parent control is hidden.
    for id in [5203, 531, 541, 5704] {
        let control = item(h, id);
        if !control.is_null() {
            SendMessageW(control, 0x14f, 0, 0);
        }
    }

    // Hide every page first, then reveal only the selected one. This avoids
    // old page controls painting over the active page during fast tab changes.
    for start in starts {
        for id in start..(start + 100) {
            show(h, id, false);
        }
    }
    for id in [531, 532, 533, 534, 537, 541] {
        show(h, id, false);
    }
    if let Some(start) = starts.get(tab) {
        for id in *start..(*start + 100) {
            show(h, id, true);
        }
    }
    show(h, 531, tab == 4);
    show(h, 532, tab == 3);
    show(h, 534, tab == 2);
    show(h, 537, tab == 0);
    show(h, 541, tab == 3);
    for i in 0..9 {
        let name = [
            ui_text("Geral"),
            ui_text("Tipos de arquivos"),
            ui_text("Salvar"),
            ui_text("Downloads"),
            ui_text("Conexão"),
            ui_text("Proxy/Socks"),
            ui_text("Sites e Usuários"),
            ui_text("Dial Up / VPN"),
            ui_text("Sons"),
        ][i];
        let caption = if tab == i {
            format!("• {name}")
        } else {
            name.to_owned()
        };
        set_text(item(h, 590 + i as i32), &caption);
    }
    repaint_options(h);
}
unsafe fn custom_save_categories_path() -> PathBuf {
    (*APP).persistence_dir.join("custom-save-categories.json")
}
unsafe fn load_custom_save_categories() -> Vec<CustomSaveCategory> {
    std::fs::read_to_string(custom_save_categories_path())
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}
unsafe fn save_custom_save_categories(categories: &[CustomSaveCategory]) -> bool {
    serde_json::to_vec_pretty(categories)
        .ok()
        .map(|bytes| std::fs::write(custom_save_categories_path(), bytes).is_ok())
        .unwrap_or(false)
}

fn default_downloads_folder() -> String {
    let mut path = std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    path.push("Downloads");
    let mut result = path.to_string_lossy().into_owned();
    if !result.ends_with('\\') {
        result.push('\\');
    }
    result
}

fn read_ie_proxy_setting(value_name: &str) -> Option<String> {
    let output = std::process::Command::new("reg.exe")
        .args([
            "query",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings",
            "/v",
            value_name,
        ])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .find_map(|line| {
            let mut fields = line.split_whitespace();
            let name = fields.next()?;
            if !name.eq_ignore_ascii_case(value_name) {
                return None;
            }
            fields.next()?;
            let value = fields.collect::<Vec<_>>().join(" ");
            (!value.is_empty()).then_some(value)
        })
}

unsafe fn import_system_proxy_settings(h: Hwnd) {
    for radio_id in 5510..=5513 {
        set_check(h, radio_id, radio_id == 5511);
    }
    enable_manual_proxy(h, false);
}
unsafe fn enable_manual_proxy(h: Hwnd, manual: bool) {
    for id in [5523, 5528, 5529, 5530, 5532, 5533, 5540] {
        enable(h, id, manual);
    }
}
unsafe fn load_proxy_controls(h: Hwnd) {
    let proxy = read_download_proxy(&(*APP).persistence_dir).unwrap_or_default();
    for id in 5510..=5513 {
        set_check(h, id, id == [5510, 5511, 5513][proxy.mode as usize]);
    }
    for (id, value) in [
        (5523, &proxy.host),
        (5528, &proxy.port),
        (5529, &proxy.username),
        (5530, &proxy.password),
        (5540, &proxy.bypass),
    ] {
        set_text(item(h, id), value);
    }
    set_check(h, 5532, proxy.http);
    set_check(h, 5533, proxy.https);
    enable_manual_proxy(h, proxy.mode == 2);
}
unsafe fn save_proxy_controls(h: Hwnd) -> std::io::Result<()> {
    // Refuse to overwrite an unreadable credential file.
    read_download_proxy(&(*APP).persistence_dir)?;
    let proxy = crate::transport::DownloadProxy {
        mode: if check(h, 5513) {
            2
        } else if check(h, 5511) {
            1
        } else {
            0
        },
        host: get_text(item(h, 5523)).trim().to_owned(),
        port: get_text(item(h, 5528)).trim().to_owned(),
        username: get_text(item(h, 5529)),
        password: get_text(item(h, 5530)),
        http: check(h, 5532),
        https: check(h, 5533),
        bypass: get_text(item(h, 5540)),
    };
    save_download_proxy(&(*APP).persistence_dir, &proxy)
}

unsafe fn update_proxy_socks_controls(h: Hwnd) {
    let socks_available = !check(h, 5560) || !check(h, 5565) || !check(h, 5570);
    enable(h, 5575, socks_available);
    let socks_active = socks_available && check(h, 5575);
    for id in [5576, 5577, 5578, 5579, 5580, 5581, 5582] {
        enable(h, id, socks_active);
    }
}

unsafe fn open_proxy_advanced_dialog() {
    if !(*APP).proxy_advanced_window.is_null() {
        present_window((*APP).proxy_advanced_window);
        return;
    }
    let h = window("Ajustes proxy avançados", 450, 565, (*APP).options, false);
    (*APP).proxy_advanced_window = h;
    for (title, check_id, edit_base, y) in [
        ("Usar proxy HTTP", 5560, 5561, 12),
        ("Usar proxy HTTPS", 5565, 5566, 103),
        ("Usar proxy FTP", 5570, 5571, 194),
    ] {
        checkbox(h, title, check_id, [20, y + 2, 400, 24]);
        for (offset, caption, x, width) in [
            (0, "Proxy", 20, 140),
            (1, "Porta", 172, 50),
            (2, "Usuário", 228, 82),
            (3, "Senha", 320, 92),
        ] {
            label(
                h,
                caption,
                5590 + ((check_id - 5560) / 5) * 4 + offset,
                [x, y + 27, width, 22],
            );
        }
        for (offset, x, width) in [(0, 20, 140), (1, 172, 50), (2, 228, 82), (3, 320, 92)] {
            edit(h, "", edit_base + offset, [x, y + 49, width, 25]);
        }
        set_check(h, check_id, true);
    }
    checkbox(h, "Usar socks", 5575, [20, 287, 180, 24]);
    label(h, "Endereço servidor socks", 5586, [20, 311, 140, 22]);
    label(h, "Porta", 5587, [172, 311, 50, 22]);
    label(h, "Usuário", 5588, [228, 311, 82, 22]);
    label(h, "Senha", 5589, [320, 311, 92, 22]);
    edit(h, "", 5576, [20, 333, 140, 25]);
    edit(h, "", 5577, [172, 333, 50, 25]);
    edit(h, "", 5578, [228, 333, 82, 25]);
    edit(h, "", 5579, [320, 333, 92, 25]);
    radio(h, "Socks 5", 5580, [20, 363, 100, 24], true);
    radio(h, "Socks 4", 5581, [20, 390, 100, 24], false);
    checkbox(h, "Proxy DNS", 5582, [132, 363, 140, 24]);
    label(
        h,
        "Nota: O FlowDM usará SOCKS somente nos protocolos desmarcados acima.",
        5602,
        [20, 416, 405, 34],
    );
    set_check(h, 5580, true);
    button(h, "Obter do sistema", 5583, [20, 462, 125, 28]);
    button(h, ui_text("OK"), 5584, [145, 510, 82, 28]);
    button(h, ui_text("Cancelar"), 5585, [246, 510, 90, 28]);
    update_proxy_socks_controls(h);
    theme();
    ShowWindow(h, 5);
    present_window(h);
}

unsafe extern "system" fn initial_folder_callback(
    h: Hwnd,
    message: u32,
    _selection: isize,
    initial_path: isize,
) -> i32 {
    if message == 1 {
        SendMessageW(h, 0x467, 1, initial_path); // BFFM_SETSELECTIONW
    }
    0
}

unsafe fn browse_for_folder(owner: Hwnd, target_id: i32, initial: PathBuf) -> Option<String> {
    let initial_text = initial.to_string_lossy().into_owned();
    let initial_wide = wide(&initial_text);
    let title = wide(ui_text("Selecionar pasta"));
    let mut display_name = vec![0u16; 32768];
    let mut info = BrowseInfoW {
        owner,
        root: null_mut(),
        display_name: display_name.as_mut_ptr(),
        title: title.as_ptr(),
        flags: 0x1 | 0x40,
        callback: Some(initial_folder_callback),
        param: initial_wide.as_ptr() as isize,
        image: 0,
    };
    let pidl = SHBrowseForFolderW(&mut info);
    if pidl.is_null() {
        return None;
    }
    let mut selected = vec![0u16; 32768];
    let result = if SHGetPathFromIDListW(pidl, selected.as_mut_ptr()) != 0 {
        let len = selected
            .iter()
            .position(|ch| *ch == 0)
            .unwrap_or(selected.len());
        let mut text = String::from_utf16_lossy(&selected[..len]);
        if !text.ends_with('\\') {
            text.push('\\');
        }
        set_text(item(owner, target_id), &text);
        Some(text)
    } else {
        None
    };
    CoTaskMemFree(pidl);
    result
}

unsafe fn browse_for_category_folder(owner: Hwnd) {
    let mut initial = std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    initial.push("Documents");
    let _ = browse_for_folder(owner, 5229, initial);
}

unsafe fn refresh_save_category_view(h: Hwnd) {
    let selected = SendMessageW(item(h, 5203), 0x147, 0, 0); // CB_GETCURSEL
    if selected < 0 {
        return;
    }
    let index = selected as usize;
    if index < CATS.len() {
        let name = CATS[index];
        set_text(
            item(h, 5205),
            &format!("Pasta de download padrão para categoria \"{}\" ", name).trim_end(),
        );
        let folder = (*APP)
            .queue_plan
            .category_dirs
            .get(index)
            .cloned()
            .unwrap_or_else(|| default_downloads_folder());
        let shown = if index < FOLDERS.len()
            && PathBuf::from(&folder) == queues::category_default_folder(&default_folder(), index)
        {
            format!("{}\\", FOLDERS[index])
        } else {
            folder
        };
        set_text(item(h, 5206), &shown);
        if index == 0 {
            set_text(
                item(h, 5214),
                "Tipos de arquivos que não estão listados em qualquer outra categoria",
            );
        } else {
            let (extensions, _, _) = category_properties(index);
            set_text(item(h, 5214), &extensions);
        }
        set_check(h, 534, (*APP).remember_path);
        enable(h, 5204, (1..=5).contains(&index));
        return;
    }
    let categories = load_custom_save_categories();
    let Some(category) = categories.get(index - CATS.len()) else {
        return;
    };
    set_text(
        item(h, 5205),
        &format!(
            "Pasta de download padrão para categoria \"{}\" ",
            category.name
        )
        .trim_end(),
    );
    set_text(item(h, 5206), &category.folder);
    set_text(item(h, 5214), &category.extensions);
    set_check(h, 534, category.remember_last_path);
    enable(h, 5204, true);
}

unsafe fn open_new_save_category_dialog() {
    if !(*APP).add_save_category_window.is_null() {
        present_window((*APP).add_save_category_window);
        SetFocus(item((*APP).add_save_category_window, 5221));
        return;
    }
    let h = window(
        ui_text("Adicionando a categoria na lista de categorias do FlowDM."),
        525,
        410,
        (*APP).options,
        false,
    );
    (*APP).add_save_category_window = h;
    label(h, ui_text("Nome de categoria"), 5220, [14, 18, 390, 22]);
    ctrl(
        h,
        "EDIT",
        "",
        5221,
        TABSTOP | 0x00800000 | 0x0080,
        [14, 42, 390, 30],
    );
    button(h, ui_text("OK"), 5232, [420, 42, 88, 32]);
    button(h, ui_text("Cancelar"), 5233, [420, 84, 88, 32]);
    label(
        h,
        ui_text("Colocar nesta categoria os seguintes tipos de arquivos:"),
        5222,
        [14, 82, 390, 22],
    );
    ctrl(
        h,
        "EDIT",
        "",
        5223,
        TABSTOP | 0x00800000 | 0x0004 | 0x0040,
        [14, 106, 390, 36],
    );
    label(
        h,
        ui_text("Nota: separe as extensões de arquivo com espaços (ex.: avi mpg mpeg)"),
        5224,
        [14, 145, 390, 24],
    );
    label(
        h,
        "────────────────────────────────────────",
        5234,
        [14, 171, 494, 12],
    );
    checkbox_multiline(
        h,
        ui_text("Automaticamente coloque nesta categoria os arquivos dos seguintes sites:"),
        5225,
        [14, 187, 494, 28],
    );
    ctrl(
        h,
        "EDIT",
        "",
        5226,
        TABSTOP | 0x00800000 | 0x0004 | 0x0040,
        [14, 218, 494, 36],
    );
    label(
        h,
        ui_text("Separe os nomes por espaços. Você pode usar asterisco como curinga."),
        5227,
        [14, 257, 494, 24],
    );
    enable(h, 5226, false);
    enable(h, 5227, false);
    label(
        h,
        "────────────────────────────────────────",
        5235,
        [14, 285, 494, 12],
    );
    label(
        h,
        ui_text("Salvar futuros downloads desta categoria na seguinte pasta:"),
        5228,
        [14, 302, 494, 22],
    );
    edit(h, &default_downloads_folder(), 5229, [14, 327, 390, 32]);
    button(h, ui_text("Procurar..."), 5231, [415, 327, 93, 32]);
    checkbox(
        h,
        ui_text("Lembrar o último caminho usado"),
        5230,
        [14, 366, 390, 26],
    );
    set_check(h, 5230, false);
    for id in [
        5220, 5221, 5222, 5223, 5224, 5225, 5226, 5227, 5228, 5229, 5230, 5231, 5232, 5233,
    ] {
        set_small_control_font(h, id, if id == 5224 || id == 5227 { 9 } else { 10 });
    }
    theme();
    ShowWindow(h, 5);
    SetFocus(item(h, 5221));
    present_window(h);
}

unsafe fn open_edit_standard_category(index: usize) {
    if !(1..=5).contains(&index) {
        return;
    }
    (*APP).editing_standard_category = index as isize;
    open_new_save_category_dialog();
    let h = (*APP).add_save_category_window;
    if h.is_null() {
        return;
    }
    SetWindowTextW(h, wide("Editando as propriedades da categoria.").as_ptr());
    let (extensions, auto_sites, sites) = category_properties(index);
    set_text(item(h, 5221), CATS[index]);
    SendMessageW(item(h, 5221), 0x00cf, 1, 0);
    set_text(item(h, 5223), &extensions);
    set_check(h, 5225, auto_sites);
    set_text(item(h, 5226), &sites);
    enable(h, 5226, auto_sites);
    enable(h, 5227, auto_sites);
    set_text(item(h, 5229), &(*APP).queue_plan.category_dirs[index]);
    set_check(h, 5230, (*APP).remember_path);
    SetFocus(item(h, 5223));
}

unsafe fn commit_standard_category_edit(h: Hwnd, index: usize) {
    let mut values = load_category_overrides();
    let updated = StandardCategoryOverride {
        index,
        extensions: get_text(item(h, 5223))
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" "),
        auto_sites: check(h, 5225),
        sites: get_text(item(h, 5226))
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" "),
    };
    if let Some(existing) = values.iter_mut().find(|value| value.index == index) {
        *existing = updated;
    } else {
        values.push(updated);
    }
    if !save_category_overrides(&values) {
        MessageBoxW(
            h,
            wide("Não foi possível salvar as propriedades da categoria.").as_ptr(),
            wide("FlowDM").as_ptr(),
            0x10,
        );
        return;
    }
    let folder = get_text(item(h, 5229)).trim().to_owned();
    if !folder.is_empty() {
        (*APP).queue_plan.category_dirs[index] = folder.trim_end_matches('\\').to_owned();
        (*APP).remembered_paths[index] = (*APP).queue_plan.category_dirs[index].clone();
        (*APP).queue_dirty = true;
    }
    (*APP).remember_path = check(h, 5230);
    refresh_save_category_view((*APP).options);
    (*APP).editing_standard_category = -1;
    close_window(h);
}

unsafe fn commit_new_save_category(h: Hwnd) {
    let name = get_text(item(h, 5221)).trim().to_owned();
    if name.is_empty() {
        MessageBoxW(
            h,
            wide(ui_text("Digite o nome da categoria.")).as_ptr(),
            wide(ui_text("Categoria")).as_ptr(),
            0x30,
        );
        SetFocus(item(h, 5221));
        return;
    }
    if name
        .chars()
        .any(|ch| ch == '\r' || ch == '\n' || ch == '\t')
    {
        MessageBoxW(
            h,
            wide(ui_text(
                "O nome da categoria não pode conter quebras de linha.",
            ))
            .as_ptr(),
            wide(ui_text("Categoria")).as_ptr(),
            0x30,
        );
        SetFocus(item(h, 5221));
        return;
    }
    let mut categories = load_custom_save_categories();
    if CATS.iter().any(|item| item.eq_ignore_ascii_case(&name))
        || categories
            .iter()
            .any(|item| item.name.eq_ignore_ascii_case(&name))
    {
        MessageBoxW(
            h,
            wide(ui_text("Já existe uma categoria com esse nome.")).as_ptr(),
            wide(ui_text("Categoria")).as_ptr(),
            0x30,
        );
        SetFocus(item(h, 5221));
        return;
    }
    let mut folder = get_text(item(h, 5229)).trim().to_owned();
    if folder.is_empty() {
        folder = default_downloads_folder();
    }
    let category = CustomSaveCategory {
        name: name.clone(),
        extensions: get_text(item(h, 5223))
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" "),
        auto_sites: check(h, 5225),
        sites: get_text(item(h, 5226))
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" "),
        folder,
        remember_last_path: check(h, 5230),
    };
    categories.push(category.clone());
    if !save_custom_save_categories(&categories) {
        MessageBoxW(
            h,
            wide(ui_text("Não foi possível salvar a categoria.")).as_ptr(),
            wide("FlowDM").as_ptr(),
            0x10,
        );
        return;
    }
    let parent = (*APP).options;
    if !parent.is_null() {
        let combo = item(parent, 5203);
        let index = SendMessageW(combo, 0x14a, 0, wide(&name).as_ptr() as isize);
        if index >= 0 {
            SendMessageW(combo, 0x14e, index as usize, 0);
        }
        refresh_save_category_view(parent);
    }
    close_window(h);
}

unsafe fn open_progress_options() {
    if !(*APP).progress_options.is_null() {
        present_window((*APP).progress_options);
        return;
    }
    let preferences = read_download_preferences(&(*APP).persistence_dir).unwrap_or_default();
    let h = window(
        "Personalizar diálogo de progresso de download",
        440,
        350,
        (*APP).options,
        false,
    );
    (*APP).progress_options = h;
    label(h, "Iniciar visualização:", 5340, [12, 12, 390, 24]);
    let combo = ctrl(
        h,
        "COMBOBOX",
        "",
        5341,
        TABSTOP | 0x200003,
        [12, 40, 210, 24],
    );
    for text in [
        "Tamanho normal",
        "Minimizado",
        "Não mostrar",
        "Minimizar para a barra",
    ] {
        SendMessageW(combo, 0x143, 0, wide(text).as_ptr() as isize);
    }
    SendMessageW(combo, 0x14e, preferences.progress_start as usize, 0);
    label(h, "Nota: A opção \"Iniciar visualização\" não se relaciona ao processamento de filas. Quando o FlowDM está processando filas, o diálogo \"Progresso do download\" sempre inicia minimizado na Área de Notificação do sistema.", 5342, [12, 74, 400, 92]);
    checkbox(
        h,
        "Mostrar aba \"Limitar velocidade\"",
        5343,
        [12, 176, 390, 25],
    );
    set_check(h, 5343, preferences.progress_show_speed);
    checkbox(
        h,
        "Mostrar aba \"Opções ao concluir\"",
        5344,
        [12, 208, 390, 25],
    );
    set_check(h, 5344, preferences.progress_show_completion);
    checkbox(
        h,
        "Mostrar botões \"Ocultar aba\"",
        5345,
        [12, 240, 390, 25],
    );
    set_check(h, 5345, preferences.progress_show_hide_buttons);
    button(h, "OK", 5346, [130, 290, 82, 28]);
    button(h, "Cancelar", 5347, [230, 290, 90, 28]);
    theme();
    ShowWindow(h, 5);
    present_window(h);
}
unsafe fn open_start_download_options() {
    if !(*APP).start_download_options.is_null() {
        present_window((*APP).start_download_options);
        return;
    }
    let preferences = read_download_preferences(&(*APP).persistence_dir).unwrap_or_default();
    let h = window(
        "Personalizar diálogo \"Iniciar download\"",
        500,
        330,
        (*APP).options,
        false,
    );
    (*APP).start_download_options = h;
    checkbox(
        h,
        "Ver mensagem de início de download",
        5350,
        [18, 22, 450, 27],
    );
    set_check(h, 5350, preferences.start_show_confirmation);
    checkbox(
        h,
        "Não começar a baixar, somente adicionar arquivos à fila",
        5351,
        [48, 51, 430, 28],
    );
    set_check(h, 5351, preferences.start_queue_only);
    enable(h, 5351, preferences.start_show_confirmation);
    label(
        h,
        "────────────────────────────────────────────────────────────────",
        5357,
        [18, 80, 455, 1],
    );
    label(h, "As opções de painel final por grupo e visualização Detalhes não se aplicam: o FlowDM ainda não tem inclusão em lote nem diálogo Salvar como separado.", 5358, [18, 100, 455, 76]);
    button(h, "OK", 5355, [170, 230, 82, 28]);
    button(h, "Cancelar", 5356, [265, 230, 90, 28]);
    theme();
    ShowWindow(h, 5);
    present_window(h);
}
unsafe fn open_antivirus_options() {
    if !(*APP).antivirus_options.is_null() {
        present_window((*APP).antivirus_options);
        return;
    }
    let preferences = read_download_preferences(&(*APP).persistence_dir).unwrap_or_default();
    let h = window("Procurar vírus", 650, 510, (*APP).options, false);
    (*APP).antivirus_options = h;
    label(
        h,
        "Executável do programa antivírus",
        5360,
        [12, 12, 500, 24],
    );
    edit(
        h,
        &preferences.antivirus_executable,
        5361,
        [12, 40, 470, 28],
    );
    button(h, "Procurar", 5362, [495, 40, 120, 28]);
    label(
        h,
        "Parâmetros da linha de comando (use [File] para o arquivo)",
        5363,
        [12, 76, 590, 24],
    );
    edit(
        h,
        &preferences.antivirus_arguments,
        5364,
        [12, 104, 603, 28],
    );
    label(h, "Se você quiser executar um programa antivírus ao concluir o download, digite ou defina o caminho completo do executável. Se o FlowDM conhecer os parâmetros necessários do antivírus, eles serão definidos automaticamente. Caso contrário, defina-os em \"Parâmetros da linha de comando\" conforme a documentação do antivírus.\nO arquivo verificado entre parâmetros deve ser escrito como\n[File]\n(você também deve digitar colchetes). Se nenhum parâmetro for definido, o FlowDM executará o programa antivírus anexando o caminho completo do arquivo baixado.\n\nOs antivírus modernos possuem proteção em tempo real, que verifica operações com arquivos e inclui os downloads do FlowDM. Configure uma verificação adicional apenas quando necessário. Em alguns casos, a proteção em tempo real pode deixar a montagem dos arquivos mais lenta. Siga a documentação do antivírus ao adicionar exceções e configurar esta janela.", 5365, [12, 144, 603, 365]);
    button(h, "OK", 5366, [190, 445, 82, 30]);
    button(h, "Cancelar", 5367, [290, 445, 90, 30]);
    theme();
    ShowWindow(h, 5);
    present_window(h);
}
unsafe fn browse_antivirus(owner: Hwnd) {
    let filter = wide("Executáveis (*.exe)\0*.exe\0Todos os arquivos (*.*)\0*.*\0");
    let mut file = vec![0u16; 32768];
    let initial = wide("C:\\Program Files (x86)");
    let title = wide("Selecionar antivírus");
    let mut data = OpenFileNameW {
        size: size_of::<OpenFileNameW>() as u32,
        owner,
        instance: null_mut(),
        filter: filter.as_ptr(),
        custom_filter: null_mut(),
        max_custom_filter: 0,
        filter_index: 1,
        file: file.as_mut_ptr(),
        max_file: file.len() as u32,
        file_title: null_mut(),
        max_file_title: 0,
        initial_dir: initial.as_ptr(),
        title: title.as_ptr(),
        flags: 0x1000 | 0x800 | 0x80000,
        file_offset: 0,
        file_extension: 0,
        default_extension: null(),
        custom_data: 0,
        hook: null_mut(),
        template_name: null(),
        reserved: null_mut(),
        reserved_dword: 0,
        flags_ex: 0,
    };
    if get_open_file_name_native(&mut data) != 0 {
        let len = file.iter().position(|c| *c == 0).unwrap_or(file.len());
        set_text(item(owner, 5361), &String::from_utf16_lossy(&file[..len]));
    }
}

fn split_antivirus_arguments(template: &str, file: &Path) -> Vec<String> {
    let mut arguments = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    let mut started = false;
    for character in template.chars() {
        match character {
            '"' => {
                quoted = !quoted;
                started = true;
            }
            value if value.is_whitespace() && !quoted => {
                if started {
                    arguments.push(std::mem::take(&mut current));
                    started = false;
                }
            }
            value => {
                current.push(value);
                started = true;
            }
        }
    }
    if started {
        arguments.push(current);
    }
    let path = file.to_string_lossy();
    let has_file = arguments.iter().any(|argument| argument.contains("[File]"));
    for argument in &mut arguments {
        *argument = argument.replace("[File]", &path);
    }
    if !has_file {
        arguments.push(path.into_owned());
    }
    arguments
}

fn launch_configured_antivirus(directory: &Path, file: &Path) -> std::io::Result<bool> {
    use std::os::windows::process::CommandExt;
    let preferences = read_download_preferences(directory)?;
    if preferences.antivirus_executable.trim().is_empty() {
        return Ok(false);
    }
    let executable = PathBuf::from(preferences.antivirus_executable.trim());
    if !executable.is_absolute() || !executable.is_file() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "O executável antivírus configurado não foi encontrado.",
        ));
    }
    std::process::Command::new(executable)
        .args(split_antivirus_arguments(
            &preferences.antivirus_arguments,
            file,
        ))
        .creation_flags(0x08000000)
        .spawn()?;
    Ok(true)
}

#[cfg(test)]
mod antivirus_argument_tests {
    use super::split_antivirus_arguments;
    use std::path::Path;
    #[test]
    fn substitutes_file_as_one_argument_and_appends_when_omitted() {
        let file = Path::new("C:\\Downloads\\two words.zip");
        assert_eq!(
            split_antivirus_arguments("--quiet [File]", file),
            vec!["--quiet", "C:\\Downloads\\two words.zip"]
        );
        assert_eq!(
            split_antivirus_arguments("--scan=\"[File]\"", file),
            vec!["--scan=C:\\Downloads\\two words.zip"]
        );
        assert_eq!(
            split_antivirus_arguments("--quiet", file),
            vec!["--quiet", "C:\\Downloads\\two words.zip"]
        );
    }
}
const SERVER_CONNECTION_CHOICES: [u8; 6] = crate::transport::HTTP_CONNECTION_CHOICES;
const SERVER_PROTOCOLS: [&str; 5] = ["http://", "https://", "ftp://", "rtmp://", "mms://"];

unsafe fn update_dialup_controls(h: Hwnd) {
    let requested = check(h, 5701);
    let has_profile = SendMessageW(item(h, 5704), 0x147, 0, 0) >= 0;
    let active = requested && has_profile;
    enable(h, 5704, requested);
    for control in [5706, 5708, 5709, 5712, 5713, 5716] {
        enable(h, control, active);
    }
}

const SOUND_EVENTS: [&str; 4] = [
    "Download concluído",
    "Falha no download",
    "Fila iniciada",
    "Fila encerrada",
];

fn decoded_sound_event(data: &[u8], row: usize) -> Option<(bool, String)> {
    let values: Vec<(bool, String)> = serde_json::from_slice(data).ok()?;
    values.get(row).cloned()
}

fn configured_sound_event(data: &[u8], row: usize) -> Option<String> {
    let (enabled, path) = decoded_sound_event(data, row)?;
    (enabled && !path.trim().is_empty()).then_some(path)
}

#[cfg(test)]
mod sound_event_tests {
    use super::{configured_sound_event, decoded_sound_event};

    #[test]
    fn sound_event_requires_enabled_and_nonempty_path() {
        let data = br#"[[true,"C:\\sounds\\done.wav"],[false,"C:\\sounds\\fail.wav"]]"#;
        assert_eq!(
            configured_sound_event(data, 0).as_deref(),
            Some("C:\\sounds\\done.wav")
        );
        assert_eq!(configured_sound_event(data, 1), None);
        assert_eq!(configured_sound_event(data, 2), None);
    }

    #[test]
    fn sound_event_ignores_malformed_or_empty_configuration() {
        assert_eq!(decoded_sound_event(b"not json", 0), None);
        assert_eq!(configured_sound_event(br#"[[true,"  "]]"#, 0), None);
    }
}

unsafe fn play_sound_event(row: usize) {
    if row >= SOUND_EVENTS.len() {
        return;
    }
    let path = (*APP).persistence_dir.join("sound-events.json");
    let Some(sound) = std::fs::read(path)
        .ok()
        .and_then(|bytes| configured_sound_event(&bytes, row))
    else {
        return;
    };
    let _ = PlaySoundW(wide(&sound).as_ptr(), null_mut(), 0x20000 | 1 | 2);
}

const BROWSE_SOUND_EVENT_MESSAGE: u32 = 0x8004;

#[repr(C)]
struct SoundListChange {
    header: NmHdr,
    row: i32,
    subitem: i32,
    new_state: u32,
    old_state: u32,
    changed: u32,
    action_point: Point,
    param: isize,
}

unsafe fn sound_file(list: Hwnd, row: usize) -> String {
    let mut buffer = vec![0u16; 32768];
    let mut entry: LvItem = zeroed();
    entry.sub = 1;
    entry.text = buffer.as_mut_ptr();
    entry.text_max = buffer.len() as i32;
    let count = SendMessageW(list, 0x1073, row, &mut entry as *mut _ as isize).max(0) as usize;
    String::from_utf16_lossy(&buffer[..count])
}

unsafe fn selected_sound_row(h: Hwnd) -> usize {
    SendMessageW(item(h, 5804), 0x100c, usize::MAX, 2).max(0) as usize
}

unsafe fn update_sound_buttons(h: Hwnd) {
    let list = item(h, 5804);
    let row = selected_sound_row(h);
    enable(h, 5821, !sound_file(list, row).is_empty());
}

unsafe fn browse_sound(h: Hwnd) {
    browse_sound_for_row(h, selected_sound_row(h));
}

unsafe fn browse_sound_for_row(h: Hwnd, row: usize) {
    if row >= SOUND_EVENTS.len() {
        return;
    }
    let list = item(h, 5804);
    let mut selected: LvItem = zeroed();
    selected.state = 2;
    selected.state_mask = 2;
    SendMessageW(list, 0x102b, row, &selected as *const _ as isize);
    let filter = wide("Arquivos de som WAV (*.wav)\0*.wav\0");
    let initial = wide(&default_downloads_folder());
    let title = wide("Selecionar arquivo de som");
    let mut file = vec![0u16; 32768];
    let mut data: OpenFileNameW = zeroed();
    data.size = size_of::<OpenFileNameW>() as u32;
    data.owner = h;
    data.filter = filter.as_ptr();
    data.filter_index = 1;
    data.file = file.as_mut_ptr();
    data.max_file = file.len() as u32;
    data.initial_dir = initial.as_ptr();
    data.title = title.as_ptr();
    data.flags = 0x1000 | 0x800 | 0x80000 | 8;
    if get_open_file_name_native(&mut data) != 0 {
        let len = file.iter().position(|&c| c == 0).unwrap_or(file.len());
        cell(list, row, 1, &String::from_utf16_lossy(&file[..len]), false);
        let mut state: LvItem = zeroed();
        state.state = 0x2002;
        state.state_mask = 0xf002;
        (*APP).sound_programmatic_update = true;
        SendMessageW(list, 0x102b, row, &state as *const _ as isize);
        (*APP).sound_programmatic_update = false;
        update_sound_buttons(h);
    }
}

unsafe fn preview_sound(h: Hwnd) {
    let path = sound_file(item(h, 5804), selected_sound_row(h));
    if !path.is_empty() && PlaySoundW(wide(&path).as_ptr(), null_mut(), 0x20000 | 1 | 2) == 0 {
        MessageBoxW(
            h,
            wide("Não foi possível reproduzir o arquivo de som.").as_ptr(),
            wide("FlowDM").as_ptr(),
            0x30,
        );
    }
}

unsafe fn save_sound_options(h: Hwnd) -> std::io::Result<()> {
    let list = item(h, 5804);
    let values: Vec<(bool, String)> = (0..SOUND_EVENTS.len())
        .map(|row| {
            let checked = SendMessageW(list, 0x102c, row, 0xf000) == 0x2000;
            (checked, sound_file(list, row))
        })
        .collect();
    let bytes = serde_json::to_vec(&values).map_err(std::io::Error::other)?;
    std::fs::write((*APP).persistence_dir.join("sound-events.json"), bytes)
}

unsafe fn load_download_limits(h: Hwnd) {
    let config = (*APP).volume_quota.config();
    set_check(h, 5408, config.enabled);
    set_text(item(h, 5410), &config.size_mb.to_string());
    set_text(item(h, 5416), &config.period_hours.to_string());
    set_check(h, 5412, config.warn);
    if let Some(error) = (*APP).volume_quota.error() {
        if !(*APP).main.is_null() {
            set_text(item((*APP).main, 13), &error);
        }
    }
}
unsafe fn save_download_limits(h: Hwnd) -> bool {
    let limits_active = check(h, 5408);
    let size = get_text(item(h, 5410)).trim().parse::<u64>();
    let hours = get_text(item(h, 5416)).trim().parse::<u64>();
    let (size_mb, period_hours) = match (size, hours) {
        (Ok(size), Ok(hours)) if size > 0 && hours > 0 => (size, hours),
        _ if !limits_active => (200, 5),
        _ => {
            MessageBoxW(
                h,
                wide("Informe valores positivos para o tamanho máximo e a quantidade de horas.")
                    .as_ptr(),
                wide("FlowDM").as_ptr(),
                0x30,
            );
            return false;
        }
    };
    let limits = crate::volume_quota::QuotaConfig {
        enabled: limits_active,
        size_mb,
        period_hours,
        warn: check(h, 5412),
    };
    if let Err(error) = limits
        .validate()
        .and_then(|_| (*APP).volume_quota.configure(limits))
    {
        MessageBoxW(
            h,
            wide(&format!("Não foi possível salvar os limites: {error}")).as_ptr(),
            wide("FlowDM").as_ptr(),
            0x30,
        );
        return false;
    }
    true
}
unsafe fn update_download_limit_controls(h: Hwnd) {
    let active = check(h, 5408);
    for id in [5409, 5410, 5411, 5412, 5413, 5416, 5417] {
        enable(h, id, active);
    }
}

unsafe fn selected_server_exception(h: Hwnd) -> Option<usize> {
    let row = SendMessageW(item(h, 5404), 0x100c, usize::MAX, 2);
    (row >= 0 && (row as usize) < (*APP).server_exceptions.len()).then_some(row as usize)
}

unsafe fn save_server_exceptions(h: Hwnd, values: crate::server_connections::Rules) -> bool {
    let result = crate::server_connections::save(&(*APP).persistence_dir, &values);
    if let Err(error) = result {
        MessageBoxW(
            h,
            wide(&ui_format(
                "Não foi possível salvar: {e}",
                &[error.to_string()],
            ))
            .as_ptr(),
            wide("FlowDM").as_ptr(),
            0x30,
        );
        return false;
    }
    (*APP).server_exceptions = values;
    refresh_server_exceptions((*APP).options);
    true
}

unsafe fn refresh_server_exceptions(h: Hwnd) {
    let list = item(h, 5404);
    SendMessageW(list, 0x1009, 0, 0);
    for (row, (server, count)) in (*APP).server_exceptions.iter().enumerate() {
        cell(list, row, 0, server, true);
        let displayed = crate::server_connections::normalize_count(*count)
            .map(u64::from)
            .unwrap_or(*count);
        cell(list, row, 1, &displayed.to_string(), false);
    }
    enable(h, 5406, false);
    enable(h, 5407, false);
    InvalidateRect(list, null(), 1);
}

unsafe fn open_server_exception(index: Option<usize>) {
    if !(*APP).server_exception_window.is_null() {
        present_window((*APP).server_exception_window);
        return;
    }
    let h = window("Conexões por servidor", 405, 195, (*APP).options, false);
    (*APP).server_exception_window = h;
    (*APP).server_exception_edit = index;
    label(h, "Servidor", 5420, [94, 12, 280, 24]);
    let protocol = ctrl(
        h,
        "COMBOBOX",
        "",
        5421,
        TABSTOP | 0x200003,
        [14, 40, 76, 28],
    );
    for name in SERVER_PROTOCOLS {
        SendMessageW(protocol, 0x143, 0, wide(name).as_ptr() as isize);
    }
    edit(h, "", 5422, [98, 40, 292, 28]);
    label(
        h,
        "Você pode usar o asterisco como padrão.",
        5423,
        [98, 72, 293, 25],
    );
    label(h, "Número máximo de conexões", 5424, [20, 111, 260, 24]);
    let count = ctrl(
        h,
        "COMBOBOX",
        "",
        5425,
        TABSTOP | 0x200003,
        [299, 106, 91, 28],
    );
    for value in SERVER_CONNECTION_CHOICES {
        SendMessageW(count, 0x143, 0, wide(&value.to_string()).as_ptr() as isize);
    }
    SendMessageW(protocol, 0x14e, 0, 0);
    SendMessageW(count, 0x14e, 0, 0);
    if let Some((server, number)) = index.and_then(|i| (&(*APP).server_exceptions).get(i).cloned())
    {
        for (i, prefix) in SERVER_PROTOCOLS.iter().enumerate() {
            if server
                .get(..prefix.len())
                .is_some_and(|head| head.eq_ignore_ascii_case(prefix))
            {
                let host = &server[prefix.len()..];
                SendMessageW(protocol, 0x14e, i, 0);
                set_text(item(h, 5422), host);
                break;
            }
        }
        let selection = crate::server_connections::normalize_count(number)
            .and_then(|n| SERVER_CONNECTION_CHOICES.iter().position(|v| *v == n))
            .unwrap_or(usize::MAX);
        SendMessageW(count, 0x14e, selection, 0);
    }
    button(h, "OK", 5426, [108, 153, 82, 28]);
    button(h, "Cancelar", 5427, [218, 153, 92, 28]);
    theme();
    ShowWindow(h, 5);
    present_window(h);
}

unsafe fn selected_site_user(h: Hwnd) -> Option<usize> {
    let row = SendMessageW(item(h, 5604), 0x100c, usize::MAX, 2);
    (row >= 0 && (row as usize) < (*APP).site_users.len()).then_some(row as usize)
}

unsafe fn refresh_site_users(h: Hwnd) {
    let list = item(h, 5604);
    SendMessageW(list, 0x1009, 0, 0);
    for (row, (site, user, password)) in (*APP).site_users.iter().enumerate() {
        cell(list, row, 0, site, true);
        cell(list, row, 1, user, false);
        cell(
            list,
            row,
            2,
            if password.is_empty() { "" } else { "*****" },
            false,
        );
    }
    enable(h, 5606, false);
    enable(h, 5607, false);
    InvalidateRect(list, null(), 1);
}

unsafe fn open_site_user(index: Option<usize>) {
    if !(*APP).site_user_window.is_null() {
        present_window((*APP).site_user_window);
        return;
    }
    let h = window("Usuário", 510, 190, (*APP).options, false);
    (*APP).site_user_window = h;
    (*APP).site_user_edit = index;
    label(h, "Servidor/Caminho", 5650, [98, 10, 390, 22]);
    let protocol = ctrl(
        h,
        "COMBOBOX",
        "",
        5651,
        TABSTOP | 0x200003,
        [14, 36, 78, 28],
    );
    for name in ["https://", "http://"] {
        SendMessageW(protocol, 0x143, 0, wide(name).as_ptr() as isize);
    }
    SendMessageW(protocol, 0x14e, 0, 0);
    edit(h, "", 5652, [98, 36, 395, 27]);
    label(h, "Nota: Informe o caminho se usar nomes de usuário diferentes para pastas do mesmo servidor.", 5653, [98, 69, 395, 41]);
    label(h, "Usuário", 5654, [105, 115, 70, 24]);
    edit(h, "", 5655, [181, 112, 170, 26]);
    label(h, "Senha", 5656, [105, 150, 70, 24]);
    ctrl(
        h,
        "EDIT",
        "",
        5657,
        TABSTOP | 0x00800000 | 0x80 | 0x20,
        [181, 147, 170, 26],
    );
    button(h, "OK", 5658, [400, 112, 90, 26]);
    button(h, "Cancelar", 5659, [400, 147, 90, 26]);
    if let Some((site, user, password)) = index.and_then(|i| (&(*APP).site_users).get(i).cloned()) {
        for (i, prefix) in ["https://", "http://"].iter().enumerate() {
            if let Some(path) = site.strip_prefix(prefix) {
                SendMessageW(protocol, 0x14e, i, 0);
                set_text(item(h, 5652), path);
                break;
            }
        }
        set_text(item(h, 5655), &user);
        set_text(item(h, 5657), &password);
    }
    EnableWindow((*APP).options, 0);
    theme();
    ShowWindow(h, 5);
    present_window(h);
}

unsafe fn open_options() {
    if !(*APP).options.is_null() {
        refresh_startup_checkbox((*APP).options);
        ShowWindow((*APP).options, 5);
        present_window((*APP).options);
        return;
    }
    let h = window(
        ui_text("Configuração do FlowDM"),
        525,
        640,
        (*APP).main,
        false,
    );
    (*APP).options = h;
    (*APP).options_tab = 0;
    // Parent painting must never overwrite the visible child controls.
    let style = GetWindowLongPtrW(h, -16);
    SetWindowLongPtrW(h, -16, style | 0x02000000); // WS_CLIPCHILDREN
    let names = [
        ui_text("Geral"),
        ui_text("Tipos de arquivos"),
        ui_text("Salvar"),
        ui_text("Downloads"),
        ui_text("Conexão"),
        ui_text("Proxy/Socks"),
        ui_text("Sites e Usuários"),
        ui_text("Dial Up / VPN"),
        ui_text("Sons"),
    ];
    // Match the IDM's two-row arrangement: connection tools above,
    // general download settings below.
    let upper_widths = [120, 140, 125, 80];
    let upper_gap = 3;
    let upper_total = upper_widths.iter().sum::<i32>() + upper_gap * 3;
    // Convert the real client width using the same compact scale as the controls.
    let mut client_rect = Rect::default();
    GetClientRect(h, &mut client_rect);
    let available_width =
        ((client_rect.right as i64 * 1000) / i64::from(sc(h, 1000).max(1))) as i32;
    let mut x = (available_width - upper_total).max(0) / 2;
    for i in 0..4 {
        let name = names[i + 5];
        let width = upper_widths[i];
        button(h, name, 590 + i as i32 + 5, [x, 8, width, 24]);
        x += width + upper_gap;
    }
    let lower_widths = [75, 125, 74, 95, 82];
    let lower_gap = 4;
    let lower_total = lower_widths.iter().sum::<i32>() + lower_gap * 4;
    x = (available_width - lower_total).max(0) / 2;
    for i in 0..5 {
        let width = lower_widths[i];
        button(h, names[i], 590 + i as i32, [x, 34, width, 24]);
        x += width + lower_gap;
    }
    label(
        h,
        ui_text("Navegador/Integração com o sistema"),
        5000,
        [92, 72, 340, 24],
    );
    label(
        h,
        "────────────────────────────────────────",
        5001,
        [32, 96, 456, 16],
    );
    label(
        h,
        ui_text("Integração avançada do navegador ativada"),
        5002,
        [54, 122, 282, 22],
    );
    button(h, ui_text("Reiniciar"), 5003, [354, 119, 134, 26]);
    checkbox(
        h,
        ui_text("Iniciar o FlowDM — gerenciador de downloads automaticamente"),
        5004,
        [32, 158, 456, 20],
    );
    refresh_startup_checkbox(h);
    checkbox(
        h,
        ui_text("Iniciar downloads automaticamente de URLs da área de transferência"),
        5005,
        [32, 181, 456, 20],
    );
    set_check(h, 5005, (*APP).clipboard_auto_capture);
    checkbox(h, ui_text("update_check_startup"), 5027, [32, 199, 470, 20]);
    set_check(h, 5027, update_preference(&(*APP).persistence_dir));
    label(
        h,
        ui_text("Capturar downloads nos seguintes navegadores:"),
        5006,
        [32, 224, 456, 20],
    );
    for (index, name) in [
        "Brave Browser",
        "Google Chrome",
        "Microsoft Edge",
        "Mozilla Firefox",
        "Opera",
    ]
    .iter()
    .enumerate()
    {
        let id = 5020 + index as i32;
        checkbox(h, name, id, [44, 250 + index as i32 * 23, 420, 20]);
        enable(h, id, false);
    }
    label(h, "", 5026, [44, 373, 420, 40]);
    button(h, ui_text("Adic. navegador..."), 5008, [348, 436, 140, 27]);
    label(
        h,
        ui_text("Usar teclas para impedir/forçar os downloads com o FlowDM"),
        5012,
        [32, 475, 362, 22],
    );
    button(h, ui_text("Teclas..."), 5009, [402, 472, 86, 26]);
    label(
        h,
        ui_text("Personalizar o menu de contexto do FlowDM no navegador"),
        5013,
        [32, 513, 362, 22],
    );
    button(h, ui_text("Editar..."), 5010, [402, 510, 86, 26]);
    label(
        h,
        ui_text("Personalizar painéis de Download do FlowDM nos navegadores"),
        5014,
        [32, 551, 362, 22],
    );
    for id in [5012, 5013, 5014] {
        set_small_control_font(h, id, 10);
    }
    button(h, ui_text("Editar..."), 5011, [402, 548, 86, 26]);
    for id in 5003..=5011 {
        enable(h, id, matches!(id, 5004 | 5005 | 5008 | 5009 | 5010 | 5011));
    }
    checkbox(h, ui_text("Usar tema escuro"), 533, [0, 0, 1, 1]);
    set_check(h, 533, (*APP).dark);

    label(
        h,
        ui_text("Tipos de arquivos baixados"),
        5100,
        [28, 74, 460, 28],
    );
    set_control_font_weight(h, 5100, 12, 700);
    label(
        h,
        ui_text("Iniciar download com os seguintes tipos de arquivos:"),
        5101,
        [28, 112, 460, 22],
    );
    ctrl(
        h,
        "EDIT",
        "",
        5102,
        TABSTOP | 0x00800000 | 0x00200000 | 0x0004 | 0x0040,
        [28, 138, 460, 78],
    );
    button(h, ui_text("Padrão"), 5103, [398, 223, 90, 26]);
    label(
        h,
        ui_text("Não iniciar automaticamente o download dos seguintes sites:"),
        5104,
        [28, 267, 460, 22],
    );
    ctrl(
        h,
        "EDIT",
        "",
        5105,
        TABSTOP | 0x00800000 | 0x00200000 | 0x0004 | 0x0040,
        [28, 293, 460, 65],
    );
    label(
        h,
        ui_text("(separar nomes com espaços)"),
        5108,
        [28, 365, 350, 22],
    );
    button(h, ui_text("Padrão"), 5106, [398, 365, 90, 26]);
    label(
        h,
        ui_text("Não iniciar o download automaticamente dos seguintes endereços:"),
        5109,
        [28, 405, 460, 22],
    );
    button(h, ui_text("Editar lista..."), 5107, [28, 431, 166, 27]);
    for id in [5101, 5102, 5103, 5104, 5105, 5106, 5107, 5108, 5109] {
        set_small_control_font(h, id, 10);
    }

    label(
        h,
        ui_text("Categorias, tipos de arquivos, pastas"),
        5200,
        [300, 78, 200, 26],
    );
    label(h, ui_text("Salvar como..."), 5201, [28, 140, 460, 25]);
    label(h, ui_text("Categoria"), 5202, [42, 185, 140, 25]);
    let save_category = ctrl(
        h,
        "COMBOBOX",
        "",
        5203,
        TABSTOP | 0x200003,
        [195, 180, 195, 30],
    );
    for category in CATS {
        SendMessageW(save_category, 0x143, 0, wide(category).as_ptr() as isize);
    }
    for category in load_custom_save_categories() {
        SendMessageW(
            save_category,
            0x143,
            0,
            wide(&category.name).as_ptr() as isize,
        );
    }
    SendMessageW(save_category, 0x14e, 0, 0);
    button(h, ui_text("Novo"), 5212, [405, 135, 88, 34]);
    button(h, ui_text("Editar"), 5204, [405, 180, 88, 34]);
    enable(h, 5204, false);
    label(
        h,
        ui_text("Colocar na categoria \"Geral\" os seguintes tipos de arquivos:"),
        5213,
        [42, 222, 450, 25],
    );
    ctrl(
        h,
        "EDIT",
        "Tipos de arquivos que não estão listados em qualquer outra categoria",
        5214,
        TABSTOP | 0x00800000 | 0x0004 | 0x0080 | 0x0800,
        [42, 249, 450, 27],
    );
    label(
        h,
        ui_text("Pasta de download padrão para categoria \"Geral\""),
        5205,
        [42, 286, 450, 25],
    );
    edit(h, "Downloads\\", 5206, [42, 315, 345, 32]);
    SendMessageW(item(h, 5206), 0x00cf, 1, 0); // EM_SETREADONLY
    button(h, ui_text("Procurar"), 5207, [395, 315, 98, 32]);
    checkbox(
        h,
        ui_text("Lembrar a última pasta usada para a categoria \"Geral\""),
        534,
        [42, 358, 450, 27],
    );
    set_check(h, 534, (*APP).remember_path);
    checkbox(
        h,
        ui_text("Definir data de criação do arquivo, assim como fornecido pelo servidor"),
        5208,
        [42, 400, 450, 27],
    );
    set_check(h, 5208, (*APP).use_server_creation_date);
    enable(h, 5208, true);
    label(h, ui_text("Pasta temporária"), 5209, [28, 440, 460, 25]);
    let temp_folder = temporary_folder_path(&(*APP).persistence_dir);
    let temp_display = format!("{}\\", temp_folder.to_string_lossy());
    edit(h, &temp_display, 5210, [42, 467, 345, 32]);
    SendMessageW(item(h, 5210), 0x00cf, 1, 0); // EM_SETREADONLY
    button(h, ui_text("Procurar"), 5211, [395, 467, 98, 32]);
    label(
        h,
        ui_text(
            "A pasta temporária é necessária para salvar as partes do arquivo durante o download.",
        ),
        5215,
        [42, 506, 450, 44],
    );
    enable(h, 5211, true);
    for id in [5203, 5206, 5207, 5210, 5212] {
        enable(h, id, true);
    }
    set_small_control_font(h, 5203, 10);
    set_small_control_font(h, 5204, 10);
    set_small_control_font(h, 5205, 10);
    set_small_control_font(h, 5206, 10);
    set_small_control_font(h, 5207, 10);
    set_small_control_font(h, 5208, 10);
    set_small_control_font(h, 5210, 10);
    set_small_control_font(h, 5211, 10);
    set_small_control_font(h, 5212, 10);
    set_small_control_font(h, 5213, 10);
    set_small_control_font(h, 5214, 9);
    set_small_control_font(h, 5215, 9);
    set_small_control_font(h, 5216, 9);
    refresh_save_category_view(h);

    ctrl(
        h,
        "STATIC",
        ui_text("Configuração padrão para downloads"),
        5300,
        1,
        [25, 78, 475, 26],
    );
    let download_preferences =
        read_download_preferences(&(*APP).persistence_dir).unwrap_or_default();
    label(
        h,
        ui_text("Personalizar diálogo de progresso de download"),
        5301,
        [28, 121, 358, 24],
    );
    button(h, ui_text("Editar..."), 5302, [395, 116, 99, 28]);
    label(
        h,
        ui_text("Personalizar diálogo Iniciar download"),
        5303,
        [28, 160, 358, 24],
    );
    button(h, ui_text("Editar..."), 5304, [395, 155, 99, 28]);
    checkbox(
        h,
        ui_text("Ver mensagem de download completo"),
        532,
        [28, 198, 466, 26],
    );
    set_check(h, 532, (*APP).show_complete);
    label(
        h,
        ui_text("Nota: esta configuração não está relacionada ao processo de filas"),
        5313,
        [28, 235, 466, 36],
    );
    checkbox(
        h,
        ui_text("Mostrar painel final ao adicionar um grupo de downloads"),
        5305,
        [28, 285, 466, 26],
    );
    set_check(h, 5305, false);
    checkbox_multiline(
        h,
        ui_text("Ignorar mudanças de horário do arquivo ao continuar download"),
        5306,
        [28, 317, 466, 32],
    );
    set_check(h, 5306, download_preferences.ignore_partial_mtime);
    label(
        h,
        "Painel por grupo indisponível: inclusão em lote ainda não implementada.",
        5314,
        [28, 350, 466, 23],
    );
    label(
        h,
        ui_text("Se um link duplicado for adicionado:"),
        5307,
        [28, 367, 466, 24],
    );
    let duplicate_combo = ctrl(
        h,
        "COMBOBOX",
        "",
        541,
        TABSTOP | 0x200003,
        [28, 395, 466, 28],
    );
    for text in [
        "Mostrar uma caixa de diálogo e perguntar o que fazer",
        "Adicionar o arquivo duplicado e numerá-lo. Ex. arquivo_2.xxx",
        "Adicionar o arquivo duplicado e sobrepor o arquivo existente",
        "Mostrar mensagem de download completo, ou então reiniciá-lo",
    ] {
        SendMessageW(duplicate_combo, 0x143, 0, wide(text).as_ptr() as isize);
    }
    SendMessageW(duplicate_combo, 0x14e, read_duplicate_policy() as usize, 0);
    label(
        h,
        ui_text("User-Agent para downloads adicionados manualmente:"),
        5316,
        [28, 447, 466, 24],
    );
    let user_agent_path = (*APP)
        .persistence_dir
        .join("manual-download-user-agent.txt");
    let user_agent = std::fs::read_to_string(&user_agent_path)
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| {
            "Mozilla/5.0 (Windows NT 6.1; Trident/7.0; rv:11.0) like Gecko".to_owned()
        });
    edit(h, &user_agent, 5317, [28, 475, 466, 28]);
    label(
        h,
        ui_text("Configurar verificação contra vírus"),
        5319,
        [28, 532, 358, 24],
    );
    button(h, ui_text("Editar..."), 5320, [395, 527, 99, 28]);
    label(
        h,
        "Ignorar data ainda valida o conteúdo por fingerprint; alterações nos bytes são recusadas.",
        5318,
        [28, 565, 466, 30],
    );
    enable(h, 5302, true);
    enable(h, 5304, true);
    enable(h, 5305, false);
    enable(h, 5306, true);
    enable(h, 5320, true);

    label(h, ui_text("Tipo de conexão"), 5400, [300, 76, 195, 28]);
    set_control_font_weight(h, 5400, 12, 700);
    label(
        h,
        ui_text("Número máximo de conexões"),
        5401,
        [28, 124, 260, 25],
    );
    label(h, ui_text("Padrão"), 5402, [312, 124, 55, 25]);
    let connection_combo = ctrl(
        h,
        "COMBOBOX",
        "",
        531,
        TABSTOP | 0x200003,
        [370, 119, 125, 28],
    );
    let connection_choices = crate::transport::HTTP_CONNECTION_CHOICES;
    for count in connection_choices {
        let text = if count == 1 {
            ui_text("1 conexão").to_string()
        } else {
            ui_format("{count} conexões", &[format!("{}", count)])
        };
        SendMessageW(connection_combo, 0x143, 0, wide(&text).as_ptr() as isize);
    }
    SendMessageW(
        connection_combo,
        0x14e,
        connection_choices
            .iter()
            .position(|&value| value == (*APP).default_connections)
            .unwrap_or(3),
        0,
    );
    label(h, ui_text("Exceções:"), 5403, [28, 171, 450, 24]);
    list_create(
        h,
        5404,
        [28, 198, 350, 172],
        &["Servidor", "Número"],
        &[250, 96],
    );
    (*APP).server_exceptions =
        crate::server_connections::load(&(*APP).persistence_dir).unwrap_or_default();
    refresh_server_exceptions(h);
    button(h, ui_text("Novo"), 5405, [395, 205, 100, 30]);
    button(h, ui_text("Apagar"), 5406, [395, 245, 100, 30]);
    button(h, ui_text("Editar"), 5407, [395, 285, 100, 30]);
    checkbox(h, ui_text("Limites de download"), 5408, [28, 405, 465, 27]);
    label(h, ui_text("Tamanho máximo"), 5409, [88, 441, 115, 25]);
    edit(h, "200", 5410, [207, 436, 58, 28]);
    label(h, "MB", 5411, [273, 441, 34, 25]);
    label(h, "a cada", 5413, [312, 441, 48, 25]);
    edit(h, "5", 5416, [364, 436, 48, 28]);
    label(h, "horas", 5417, [418, 441, 50, 25]);
    checkbox(
        h,
        ui_text("Avisar antes de parar os downloads"),
        5412,
        [48, 478, 420, 25],
    );
    load_download_limits(h);
    enable(h, 5404, true);
    enable(h, 5405, true);
    enable(h, 5406, false);
    enable(h, 5407, false);
    update_download_limit_controls(h);

    label(
        h,
        ui_text("Configuração proxy / socks"),
        5500,
        [155, 94, 205, 28],
    );
    set_control_font_weight(h, 5500, 12, 700);
    button(h, ui_text("Obter do sistema"), 5501, [365, 94, 110, 26]);
    checkbox_multiline(
        h,
        ui_text("Usar proxy/socks da solicitação de um navegador se houver erros para os downloads interceptados no navegador"),
        5502,
        [28, 130, 450, 38],
    );
    set_check(h, 5502, true);
    radio(h, "Sem proxy/socks", 5510, [28, 177, 450, 25], true);
    radio(
        h,
        "Usar configurações do sistema",
        5511,
        [28, 210, 450, 25],
        false,
    );
    radio(
        h,
        "Usar script de configuração automática",
        5512,
        [28, 243, 450, 25],
        false,
    );
    label(h, ui_text("URL"), 5520, [38, 274, 60, 23]);
    edit(h, "", 5521, [100, 270, 375, 27]);
    radio(
        h,
        "Configuração manual de proxy/socks",
        5513,
        [28, 307, 450, 25],
        false,
    );
    label(h, ui_text("Proxy"), 5522, [38, 337, 95, 22]);
    label(h, ui_text("Porta"), 5525, [140, 337, 48, 22]);
    label(h, ui_text("Usuário"), 5526, [195, 337, 83, 22]);
    label(h, ui_text("Senha"), 5527, [286, 337, 85, 22]);
    edit(h, "", 5523, [38, 359, 96, 27]);
    edit(h, "", 5528, [140, 359, 49, 27]);
    edit(h, "", 5529, [195, 359, 83, 27]);
    ctrl(
        h,
        "EDIT",
        "",
        5530,
        TABSTOP | 0x00800000 | 0x80 | 0x20,
        [286, 359, 85, 27],
    );
    label(
        h,
        ui_text("Usar este proxy para os seguintes protocolos:"),
        5531,
        [38, 391, 350, 22],
    );
    checkbox(h, "http", 5532, [38, 416, 72, 24]);
    checkbox(h, "https", 5533, [118, 416, 78, 24]);
    checkbox(h, "ftp", 5534, [204, 416, 72, 24]);
    button(
        h,
        ui_text("Avançado... / Socks..."),
        5535,
        [280, 416, 195, 28],
    );
    label(
        h,
        ui_text("Não usar servidor proxy para os endereços que começam com:"),
        5536,
        [38, 448, 437, 22],
    );
    ctrl(
        h,
        "EDIT",
        "",
        5540,
        TABSTOP | 0x4 | 0x40 | 0x00200000 | 0x80,
        [38, 470, 437, 32],
    );
    label(
        h,
        ui_text("Separar nome por espaços"),
        5537,
        [42, 503, 420, 20],
    );
    checkbox(
        h,
        ui_text("Usar FTP em modo PASV"),
        5524,
        [28, 532, 300, 25],
    );
    set_check(h, 5510, true);
    for id in [5532, 5533, 5534] {
        set_check(h, id, true);
    }
    for id in [5521, 5523, 5528, 5529, 5530, 5532, 5533, 5534, 5535, 5540] {
        enable(h, id, false);
    }
    label(h, "HTTP/HTTPS: proxy manual ou do Windows. PAC próprio, SOCKS, FTP e proxy do navegador indisponíveis.", 5538, [28, 565, 466, 46]);
    for id in [5502, 5512, 5521, 5524, 5534, 5535] {
        enable(h, id, false);
    }
    set_check(h, 5502, false);
    set_check(h, 5534, false);
    load_proxy_controls(h);

    label(
        h,
        ui_text("Usuários e senhas para sites"),
        5600,
        [240, 79, 260, 28],
    );
    set_control_font_weight(h, 5600, 12, 700);
    list_create(
        h,
        5604,
        [28, 118, 466, 330],
        &["Site/Caminho", "Usuário", "Senha"],
        &[280, 96, 84],
    );
    button(h, ui_text("Novo"), 5605, [40, 460, 95, 28]);
    button(h, ui_text("Editar"), 5606, [155, 460, 95, 28]);
    button(h, ui_text("Apagar"), 5607, [270, 460, 95, 28]);
    let loaded = read_site_credentials(&(*APP).persistence_dir);
    if let Ok(values) = &loaded {
        (*APP).site_users = values.clone();
    }
    refresh_site_users(h);
    label(
        h,
        if loaded.is_ok() {
            "Credenciais protegidas pelo Windows. HTTPS ou HTTP local (IP de loopback)."
        } else {
            "Não foi possível ler o cadastro protegido. Arquivo preservado."
        },
        5608,
        [28, 500, 466, 34],
    );
    if loaded.is_err() {
        enable(h, 5604, false);
        enable(h, 5605, false);
    }

    label(
        h,
        ui_text("Configuração de acesso à internet / VPN"),
        5700,
        [130, 78, 364, 28],
    );
    set_control_font_weight(h, 5700, 12, 700);
    checkbox(
        h,
        ui_text("Usar conexão discada do Windows / VPN"),
        5701,
        [28, 123, 466, 27],
    );
    label(h, ui_text("Opções de conexão:"), 5702, [36, 153, 200, 24]);
    label(h, ui_text("Conexão:"), 5703, [100, 187, 66, 24]);
    ctrl(
        h,
        "COMBOBOX",
        "",
        5704,
        TABSTOP | 0x200003,
        [172, 182, 298, 28],
    );
    label(h, ui_text("Usuário"), 5705, [108, 229, 58, 24]);
    edit(h, "", 5706, [172, 224, 232, 28]);
    label(h, ui_text("Senha"), 5707, [108, 270, 58, 24]);
    ctrl(
        h,
        "EDIT",
        "",
        5708,
        TABSTOP | 0x00800000 | 0x80 | 0x20,
        [172, 265, 232, 28],
    );
    checkbox(h, ui_text("Salvar senha"), 5709, [172, 304, 200, 25]);
    button(h, ui_text("Aplicar"), 5712, [371, 337, 98, 28]);
    label(h, ui_text("Opções de tentativa:"), 5710, [36, 393, 210, 24]);
    label(
        h,
        "Tentativas (use \"0\" para infinitas):",
        5711,
        [56, 429, 242, 24],
    );
    edit(h, "0", 5713, [306, 423, 56, 28]);
    label(h, "vezes", 5714, [372, 429, 70, 24]);
    label(h, "Tempo entre novas tentativas:", 5715, [56, 469, 242, 24]);
    edit(h, "30", 5716, [306, 463, 56, 28]);
    label(h, "segundos", 5717, [372, 469, 92, 24]);
    update_dialup_controls(h);
    label(h, "Discagem Dial Up é legada e não está integrada. O FlowDM não inicia nem gerencia VPN do Windows. Esta aba permanece desativada.", 5718, [28, 520, 466, 48]);
    for id in 5701..=5717 {
        enable(h, id, false);
    }

    label(
        h,
        ui_text("Configuração dos sons"),
        5800,
        [275, 78, 220, 28],
    );
    set_control_font_weight(h, 5800, 12, 700);
    label(
        h,
        ui_text("Selecionar sons para eventos do FlowDM — gerenciador de downloads"),
        5801,
        [28, 122, 466, 25],
    );
    let sounds = list_create(
        h,
        5804,
        [28, 151, 466, 302],
        &["Evento", "Arquivo de som"],
        &[235, 224],
    );
    (*APP).sound_programmatic_update = true;
    SendMessageW(sounds, 0x1036, 4, 4);
    let saved = std::fs::read((*APP).persistence_dir.join("sound-events.json")).ok();
    for (row, event) in SOUND_EVENTS.iter().enumerate() {
        cell(sounds, row, 0, event, true);
        if let Some((checked, path)) = saved
            .as_deref()
            .and_then(|data| decoded_sound_event(data, row))
        {
            cell(sounds, row, 1, &path, false);
            let mut state: LvItem = zeroed();
            state.state = if checked && !path.is_empty() {
                0x2000
            } else {
                0x1000
            };
            state.state_mask = 0xf000;
            SendMessageW(sounds, 0x102b, row, &state as *const _ as isize);
        }
    }
    (*APP).sound_programmatic_update = false;
    button(h, ui_text("Procurar..."), 5820, [124, 467, 110, 28]);
    button(h, ui_text("Iniciar"), 5821, [290, 467, 110, 28]);
    let mut selected: LvItem = zeroed();
    selected.state = 2;
    selected.state_mask = 2;
    SendMessageW(sounds, 0x102b, 0, &selected as *const _ as isize);
    update_sound_buttons(h);

    button(h, ui_text("OK"), 535, [374, 600, 65, 26]);
    button(h, ui_text("Ajuda"), 536, [444, 600, 65, 26]);
    enable(h, 536, false);
    options_tab_visibility(h);
    refresh_browser_registration_status(h);
    theme();
    ShowWindow(h, 5);
    repaint_options(h);
    present_window(h);
}
unsafe fn open_scheduler() {
    open_queue_scheduler();
}
unsafe fn fill(dc: Handle, r: Rect, color: u32) {
    let b = CreateSolidBrush(color);
    FillRect(dc, &r, b);
    DeleteObject(b);
}
unsafe fn draw_queue_folder(dc: Handle, h: Hwnd, x: i32, y: i32, green: bool) {
    // GDI COLORREF values are stored in BGR order.
    let (outline, paper, highlight) = if green {
        (0x368c39, 0x88df8e, 0xc8f5cb)
    } else {
        (0x278ac1, 0x6bd6ff, 0xaaedff)
    };
    for offset in [0, 2, 4] {
        let rect = |left, top, right, bottom| Rect {
            left: x + sc(h, offset + left),
            top: y + sc(h, offset + top),
            right: x + sc(h, offset + right),
            bottom: y + sc(h, offset + bottom),
        };
        fill(dc, rect(0, 0, 6, 4), outline);
        fill(dc, rect(1, 1, 5, 3), highlight);
        fill(dc, rect(0, 2, 13, 12), outline);
        fill(dc, rect(1, 3, 12, 11), paper);
        fill(dc, rect(1, 3, 12, 4), highlight);
    }
}
unsafe fn draw_queue_item(d: &DrawItem) {
    let h = d.hwnd;
    let (_, bg, _, fg, _) = pal();
    let selected = d.state & 1 != 0;
    let back = if selected { 0x00d77800 } else { bg };
    let text_color = if selected { 0x00ffffff } else { fg };
    fill(d.dc, d.rect, back);
    if d.item_id == u32::MAX {
        return;
    }
    let len = SendMessageW(h, 0x18a, d.item_id as usize, 0);
    if len < 0 {
        return;
    }
    let len = len as usize;
    let mut chars = vec![0u16; len + 1];
    SendMessageW(h, 0x189, d.item_id as usize, chars.as_mut_ptr() as isize);
    let text = String::from_utf16_lossy(&chars[..len]);
    let queue_id = (&(*APP).queue_plan.queues)
        .get(d.item_id as usize)
        .map(|q| q.id);
    let x = d.rect.left + sc(h, 3);
    let y = d.rect.top + (d.rect.bottom - d.rect.top - sc(h, 16)).max(0) / 2;
    draw_queue_folder(d.dc, h, x, y, queue_id == Some(2));
    if queue_id.is_none() {
        let left = x + sc(h, 8);
        let top = y + sc(h, 7);
        let pen = CreatePen(0, sc(h, 2), 0x002020d8);
        let old = SelectObject(d.dc, pen);
        MoveToEx(d.dc, left, top, null_mut());
        LineTo(d.dc, left + sc(h, 9), top + sc(h, 9));
        MoveToEx(d.dc, left + sc(h, 9), top, null_mut());
        LineTo(d.dc, left, top + sc(h, 9));
        SelectObject(d.dc, old);
        DeleteObject(pen);
    }
    draw_text(
        d.dc,
        h,
        &text,
        Rect {
            left: d.rect.left + sc(h, 24),
            top: d.rect.top,
            right: d.rect.right - sc(h, 2),
            bottom: d.rect.bottom,
        },
        text_color,
        0x20 | 0x4 | 0x8000,
    );
}
unsafe fn frame(dc: Handle, r: Rect, color: u32) {
    let b = CreateSolidBrush(color);
    FrameRect(dc, &r, b);
    DeleteObject(b);
}
unsafe fn boxr(h: Hwnd, x: i32, y: i32, w: i32, height: i32) -> Rect {
    Rect {
        left: sc(h, x),
        top: sc(h, y),
        right: sc(h, x + w),
        bottom: sc(h, y + height),
    }
}
unsafe fn draw_text(dc: Handle, h: Hwnd, s: &str, mut r: Rect, color: u32, flags: u32) {
    let old = SelectObject(dc, font(h));
    SetTextColor(dc, color);
    SetBkMode(dc, 1);
    // DT_RTLREADING changes reading direction, not the caller's alignment.
    let rtl_flags = text_reading_flags(s);
    DrawTextW(dc, wide(s).as_ptr(), -1, &mut r, flags | 0x800 | rtl_flags);
    SelectObject(dc, old);
}
unsafe fn stroke(dc: Handle, points: &[(i32, i32)], color: u32, width: i32) {
    if points.is_empty() {
        return;
    }
    let p = CreatePen(0, width, color);
    let old = SelectObject(dc, p);
    MoveToEx(dc, points[0].0, points[0].1, null_mut());
    for &(x, y) in &points[1..] {
        LineTo(dc, x, y);
    }
    SelectObject(dc, old);
    DeleteObject(p);
}
unsafe fn github_icon(dc: Handle, h: Hwnd, x: i32, y: i32, disabled: bool) {
    // Contorno vetorial extraido do SVG fornecido pelo usuario.
    const CONTOUR: &[(i32, i32)] = &[
        (3438, 1250),
        (2578, 1719),
        (1875, 2344),
        (1094, 3672),
        (938, 4219),
        (859, 5312),
        (1172, 6641),
        (1719, 7578),
        (2422, 8281),
        (3516, 8906),
        (3828, 8906),
        (3906, 8828),
        (3906, 8047),
        (3047, 8047),
        (2578, 7656),
        (2422, 7266),
        (1875, 6719),
        (2266, 6641),
        (2578, 6797),
        (2891, 7266),
        (3281, 7500),
        (3906, 7422),
        (3984, 7109),
        (4141, 6875),
        (3750, 6875),
        (3047, 6562),
        (2578, 6094),
        (2422, 5781),
        (2266, 4766),
        (2422, 4141),
        (2734, 3750),
        (2656, 3594),
        (2656, 2891),
        (2734, 2734),
        (2969, 2578),
        (3438, 2734),
        (3906, 3047),
        (4531, 2891),
        (5391, 2891),
        (6016, 3047),
        (6641, 2656),
        (7031, 2578),
        (7266, 2891),
        (7266, 3594),
        (7188, 3750),
        (7500, 4141),
        (7656, 5000),
        (7578, 5078),
        (7578, 5547),
        (7344, 6094),
        (6875, 6562),
        (6172, 6875),
        (5781, 6875),
        (6016, 7344),
        (6016, 8828),
        (6406, 8906),
        (7422, 8359),
        (8203, 7578),
        (8750, 6641),
        (9062, 5312),
        (8984, 4219),
        (8828, 3672),
        (8047, 2344),
        (7344, 1719),
        (6484, 1250),
        (5703, 1016),
        (4297, 1016),
    ];
    let size = sc(h, 32);
    let sx = sc(h, x - 2);
    let sy = sc(h, y - 2);
    let points: Vec<Point> = CONTOUR
        .iter()
        .map(|&(px, py)| Point {
            x: sx + (px * size + 5000) / 10000,
            y: sy + (py * size + 5000) / 10000,
        })
        .collect();
    let brush = CreateSolidBrush(if disabled {
        0x777777
    } else {
        rgb(190, 190, 190)
    });
    let old_brush = SelectObject(dc, brush);
    let old_pen = SelectObject(dc, GetStockObject(8));
    PolyPolygon(dc, points.as_ptr(), [points.len() as i32].as_ptr(), 1);
    SelectObject(dc, old_pen);
    SelectObject(dc, old_brush);
    DeleteObject(brush);
}
unsafe fn icon(dc: Handle, h: Hwnd, id: u32, x: i32, y: i32, disabled: bool) {
    if id == 112 {
        const MASK: [u32; 32] = [
            0, 0, 32768, 32768, 32768, 36864, 36864, 102400, 110592, 77824, 73728, 90112, 106496,
            45056, 0, 33554416, 117440528, 251658256, 159383600, 226492464, 226492464, 113246304,
            130023520, 65011904, 3146112, 1836800, 523264, 126976, 4194176, 4194176, 0, 0,
        ];
        let brush = CreateSolidBrush(if disabled {
            0x777777
        } else {
            rgb(190, 190, 190)
        });
        for (row, mask) in MASK.iter().enumerate() {
            for col in 0..32 {
                if mask & (1u32 << col) != 0 {
                    let r = Rect {
                        left: sc(h, x - 2 + col),
                        top: sc(h, y - 2 + row as i32),
                        right: sc(h, x - 1 + col),
                        bottom: sc(h, y - 1 + row as i32),
                    };
                    FillRect(dc, &r, brush);
                }
            }
        }
        DeleteObject(brush);
        return;
    }
    if id == 111 {
        github_icon(dc, h, x, y, disabled);
        return;
    }
    let colors = [
        rgb(92, 182, 164),
        rgb(172, 192, 200),
        rgb(141, 130, 208),
        rgb(210, 121, 151),
        if (*APP).dark {
            rgb(255, 126, 105)
        } else {
            rgb(195, 66, 53)
        },
        rgb(191, 128, 198),
        rgb(143, 130, 211),
        rgb(202, 151, 173),
        rgb(102, 176, 190),
        rgb(156, 133, 195),
        rgb(220, 181, 84),
    ];
    let c = if disabled {
        0x777777
    } else {
        colors[(id - 100) as usize % colors.len()]
    };
    let index = if id == 150 {
        1
    } else if id == 100 {
        0
    } else {
        (id - 99) as usize
    };
    let paths = if id == 105 {
        toolbar_icons::COMPLETED_ICON
    } else if let Some(paths) = toolbar_icons::ICONS.get(index) {
        *paths
    } else {
        return;
    };
    let size = sc(h, 32);
    let sx = sc(h, x - 2);
    let sy = sc(h, y - 2);
    let brush = CreateSolidBrush(c);
    let old_brush = SelectObject(dc, brush);
    let old_pen = SelectObject(dc, GetStockObject(8));
    let old_mode = SetPolyFillMode(dc, 1);
    for path in paths {
        let mut points = Vec::new();
        let mut counts = Vec::new();
        for contour in *path {
            counts.push(contour.len() as i32);
            points.extend(contour.iter().map(|&(x, y)| Point {
                x: sx + (x * size + 5000) / 10000,
                y: sy + (y * size + 5000) / 10000,
            }));
        }
        PolyPolygon(dc, points.as_ptr(), counts.as_ptr(), counts.len() as i32);
    }
    SetPolyFillMode(dc, old_mode);
    SelectObject(dc, old_pen);
    SelectObject(dc, old_brush);
    DeleteObject(brush);
}
mod toolbar_icons {
    include!("toolbar_icons.rs");
}
unsafe fn draw_button(d: &DrawItem) {
    let parent = (*APP)
        .controls
        .iter()
        .find(|c| c.h == d.hwnd)
        .map(|c| c.parent)
        .unwrap_or((*APP).main);
    let (bg, _, header, fg, border) = pal();
    let pressed = d.state & 1 != 0;
    let disabled = d.state & 4 != 0;
    let active = parent == (*APP).progress
        && d.ctl_id >= 200
        && d.ctl_id <= 202
        && (*APP).tab == (d.ctl_id - 200) as usize;
    let is_arrow = matches!(d.ctl_id, 113 | 114);
    let is_toolbar = (100..=114).contains(&d.ctl_id) || d.ctl_id == 150;
    let hovered = HOT == d.hwnd && !disabled;
    let color = if is_toolbar {
        if disabled {
            bg
        } else if pressed {
            if (*APP).dark {
                0x494949
            } else {
                0xc6d7e5
            }
        } else if hovered {
            if (*APP).dark {
                0x383f4a
            } else {
                0xe5eff8
            }
        } else {
            bg
        }
    } else if pressed || hovered {
        if (*APP).dark {
            0x555555
        } else {
            0xcccccc
        }
    } else if active {
        bg
    } else {
        header
    };
    fill(d.dc, d.rect, color);
    if is_toolbar && (hovered || pressed && !disabled) {
        let mut inset = d.rect;
        let margin = sc(parent, 1);
        inset.left += margin;
        inset.top += margin;
        inset.right -= margin;
        inset.bottom -= margin;
        frame(d.dc, inset, if (*APP).dark { 0x66605a } else { 0xd2ae86 });
    }
    if !is_toolbar {
        frame(
            d.dc,
            d.rect,
            if d.state & 0x10 != 0 {
                rgb(75, 155, 210)
            } else {
                border
            },
        );
    }
    let text = get_text(d.hwnd);
    if d.ctl_id == 203 && parent == (*APP).progress {
        let extent = sc(parent, 16).max(1).min(d.rect.bottom - d.rect.top - 2);
        let icon_x = d.rect.right - sc(parent, 7) - extent;
        let icon_y = (d.rect.top + d.rect.bottom - extent) / 2;
        let mut text_rect = d.rect;
        text_rect.left += sc(parent, 4);
        text_rect.right = icon_x - sc(parent, 4);
        draw_text(
            d.dc,
            parent,
            &text,
            text_rect,
            if disabled { 0x777777 } else { fg },
            1 | 4 | 0x20 | 0x8000,
        );
        let icon = LoadIconW(GetModuleHandleW(null()), 3usize as *const u16);
        if !icon.is_null() {
            DrawIconEx(d.dc, icon_x, icon_y, icon, extent, extent, 0, null_mut(), 3);
        }
    } else if is_arrow {
        let center = (d.rect.left + d.rect.right) / 2;
        let top = d.rect.top + sc(parent, 30);
        let half = sc(parent, 3).max(2);
        let points = [
            Point {
                x: center - half,
                y: top,
            },
            Point {
                x: center + half,
                y: top,
            },
            Point {
                x: center,
                y: top + sc(parent, 4),
            },
        ];
        let brush = CreateSolidBrush(fg);
        let old_brush = SelectObject(d.dc, brush);
        let old_pen = SelectObject(d.dc, GetStockObject(8));
        PolyPolygon(d.dc, points.as_ptr(), [3].as_ptr(), 1);
        SelectObject(d.dc, old_pen);
        SelectObject(d.dc, old_brush);
        DeleteObject(brush);
    } else if is_toolbar {
        let (button_width, _) = client(d.hwnd);
        icon(
            d.dc,
            parent,
            d.ctl_id,
            (button_width - 32) / 2 + 2,
            6,
            disabled,
        );
        let mut r = d.rect;
        r.top = sc(parent, 43);
        r.bottom = sc(parent, 64);
        draw_text(
            d.dc,
            parent,
            &text,
            r,
            if disabled { 0x777777 } else { fg },
            1 | 4 | 0x20 | 0x8000,
        );
    } else {
        draw_text(
            d.dc,
            parent,
            &text,
            d.rect,
            if disabled { 0x777777 } else { fg },
            1 | 4 | 0x20,
        );
    }
}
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
unsafe fn draw_server_flag(dc: Handle, h: Hwnd, code: [u8; 2]) {
    let Some((width, height, pixels)) = crate::server_location::flag(code) else {
        return;
    };
    let shown_width = (width * 14 / height).min(24) as i32;
    let rect = boxr(h, 200, 246, shown_width, 14);
    let bitmap: Vec<u32> = pixels
        .chunks_exact(3)
        .map(|p| u32::from(p[2]) | (u32::from(p[1]) << 8) | (u32::from(p[0]) << 16))
        .collect();
    // BITMAPINFOHEADER: 32-bit top-down pixel array, no palette.
    let info: [i32; 10] = [
        40,
        width as i32,
        -(height as i32),
        0x00200001,
        0,
        0,
        0,
        0,
        0,
        0,
    ];
    #[link(name = "gdi32")]
    extern "system" {
        fn StretchDIBits(
            dc: Handle,
            x: i32,
            y: i32,
            w: i32,
            h: i32,
            sx: i32,
            sy: i32,
            sw: i32,
            sh: i32,
            bits: *const c_void,
            info: *const c_void,
            usage: u32,
            rop: u32,
        ) -> i32;
    }
    StretchDIBits(
        dc,
        rect.left,
        rect.top,
        rect.right - rect.left,
        rect.bottom - rect.top,
        0,
        0,
        width as i32,
        height as i32,
        bitmap.as_ptr().cast(),
        info.as_ptr().cast(),
        0,
        0x00cc0020,
    );
}

unsafe fn paint(h: Hwnd) {
    let mut ps: Paint = zeroed();
    let target = BeginPaint(h, &mut ps);
    let mut r = Rect::default();
    GetClientRect(h, &mut r);
    let dc = CreateCompatibleDC(target);
    let bitmap = CreateCompatibleBitmap(target, r.right.max(1), r.bottom.max(1));
    let old = SelectObject(dc, bitmap);
    let (bg, _, _, _, border) = pal();
    fill(
        dc,
        r,
        if h == (*APP).help_window || h == (*APP).about_window {
            0xffffff
        } else {
            bg
        },
    );
    if h == (*APP).help_window {
        fill(
            dc,
            Rect {
                left: 0,
                top: 0,
                right: r.right,
                bottom: sc(h, 44),
            },
            0xf1f1f1,
        );
        fill(
            dc,
            Rect {
                left: 0,
                top: sc(h, 44),
                right: r.right,
                bottom: sc(h, 45),
            },
            0xc8c8c8,
        );
    }
    if h == (*APP).main {
        fill(dc, boxr(h, (*APP).split, 78, 2, client(h).1 - 103), border);
        let (main_width, main_height) = client(h);
        let footer_top = (main_height - MAIN_FOOTER_HEIGHT).max(0);
        let footer_color = if (*APP).dark { 0x303030 } else { 0xe8e8e8 };
        fill(
            dc,
            boxr(h, 0, footer_top, main_width, MAIN_FOOTER_HEIGHT),
            footer_color,
        );
        fill(
            dc,
            boxr(h, 0, (footer_top - 1).max(0), main_width, 1),
            border,
        );
    }
    if h == (*APP).options && (*APP).options_tab == 0 {
        frame(dc, boxr(h, 32, 239, 456, 194), border);
    }
    if h == (*APP).options && (*APP).options_tab == 3 {
        for y in [106, 275, 355, 434, 515] {
            fill(dc, boxr(h, 28, y, 466, 1), border);
        }
    }
    if h == (*APP).options && (*APP).options_tab == 4 {
        fill(dc, boxr(h, 28, 107, 466, 1), border);
        frame(dc, boxr(h, 18, 116, 486, 268), border);
        frame(dc, boxr(h, 18, 398, 486, 126), border);
        fill(dc, boxr(h, 28, 162, 466, 1), border);
    }
    if h == (*APP).options && (*APP).options_tab == 5 {
        for y in [171, 204, 237, 299, 526] {
            fill(dc, boxr(h, 28, y, 447, 1), border);
        }
        frame(dc, boxr(h, 32, 444, 451, 82), border);
    }
    if h == (*APP).options && (*APP).options_tab == 6 {
        fill(dc, boxr(h, 28, 108, 466, 1), border);
    }
    if h == (*APP).options && (*APP).options_tab == 7 {
        fill(dc, boxr(h, 28, 108, 466, 1), border);
        frame(dc, boxr(h, 28, 168, 466, 210), border);
        frame(dc, boxr(h, 28, 407, 466, 101), border);
    }
    if h == (*APP).options && (*APP).options_tab == 8 {
        fill(dc, boxr(h, 28, 108, 466, 1), border);
        frame(dc, boxr(h, 18, 138, 486, 370), border);
    }
    if h == (*APP).scheduler {
        fill(dc, boxr(h, 229, 13, 1, 536), border);
        if (*APP).scheduler_page != 2 {
            frame(dc, boxr(h, 237, 65, 534, 457), border);
        }
        if (*APP).scheduler_page == 0 {
            for y in [102, 142, 294, 369] {
                fill(dc, boxr(h, 248, y, 509, 1), border);
            }
        }
    }
    if h == (*APP).proxy_advanced_window {
        for y in [12, 103, 194] {
            frame(dc, boxr(h, 12, y, 425, 76), border);
        }
        frame(dc, boxr(h, 12, 285, 425, 170), border);
        fill(dc, boxr(h, 12, 497, 425, 1), border);
    }
    if h == (*APP).progress {
        let (window_width, _) = progress_dimensions(h);
        let bar_width = window_width - 40;
        frame(dc, boxr(h, 20, 37, bar_width, 239), border);
        if let Some(d) = progress_selected() {
            if (*APP).tab == 0 && d.real {
                if let Some(host) = crate::server_location::host(&d.url) {
                    if let crate::server_location::Location::Country(code) =
                        crate::server_location::lookup(&host)
                    {
                        draw_server_flag(dc, h, code);
                    }
                }
            }
            let progress = boxr(h, 20, 289, bar_width, 24);
            fill(dc, progress, 0xe6e6e6);
            let width = ((bar_width - 2) as f64 * d.fraction().clamp(0.0, 1.0)).floor() as i32;
            let fillr = boxr(h, 21, 290, width, 22);
            for y in 0..22 {
                let c = rgb(10, (118 + ((11i32 - y).abs() * 2)) as u8, 13);
                fill(dc, boxr(h, 21, 290 + y, width, 1), c);
            }
            if d.status == Status::Running && width > 0 {
                let pos = ((*APP).shine as i32 * 7) % (width + 100) - 80;
                for x in 0..80 {
                    let xx = pos + x;
                    if xx >= 0 && xx < width {
                        let strength = (40 - (40 - x).abs()).max(0) as u8;
                        fill(
                            dc,
                            boxr(h, 21 + xx, 291, 1, 20),
                            rgb(10 + strength, 130 + strength, 15 + strength),
                        );
                    }
                }
            }
            let _ = fillr;
            frame(dc, progress, border);
            if (*APP).details {
                let map = boxr(h, 20, 394, bar_width, 10);
                fill(dc, map, 0xe6e6e6);
                let count = if d.real {
                    d.segment_lengths.iter().filter(|&&n| n > 0).count().max(1)
                } else {
                    8
                };
                for i in 0..count {
                    let slot = (bar_width - 2) / count as i32;
                    let x = 21 + i as i32 * slot;
                    let w = ((slot - 1) as f64
                        * (d.parts[i] as f64 / d.bound(i).max(1) as f64).clamp(0.0, 1.0))
                        as i32;
                    for y in 0..8 {
                        fill(
                            dc,
                            boxr(h, x, 395 + y, w, 1),
                            match y {
                                0 => rgb(182, 207, 255),
                                1 => rgb(93, 151, 250),
                                2 | 3 => rgb(38, 80, 195),
                                4 | 5 => rgb(38, 126, 222),
                                _ => rgb(42, 194, 222),
                            },
                        );
                    }
                }
                frame(dc, map, border);
            }
        }
    }
    BitBlt(target, 0, 0, r.right, r.bottom, dc, 0, 0, 0x00cc0020);
    SelectObject(dc, old);
    DeleteObject(bitmap);
    DeleteDC(dc);
    EndPaint(h, &ps);
}
fn can_stop_download(d: &Download) -> bool {
    d.status == Status::Running
        || (d.real && torrent_source(&d.url) && d.status == Status::Queued)
        || (d.real
            && !torrent_source(&d.url)
            && d.pause_reason == PauseReason::Quota
            && matches!(d.status, Status::Paused | Status::Queued))
}
unsafe fn update_controls() {
    let h = (*APP).main;
    let d = selected();
    let batch = selected_downloads();
    let can_resume = batch.iter().any(can_resume_download);
    let can_pause = batch.iter().any(can_stop_download);
    enable(h, 101, can_resume);
    enable(h, 102, can_pause);
    enable(h, 104, d.is_some());
    enable(h, 103, (*APP).downloads.iter().any(can_stop_download));
    if !(*APP).file_menu.is_null() {
        let selected = selected();
        let states = [
            can_pause,
            selected.is_some(),
            can_resume,
            selected
                .as_ref()
                .is_some_and(|d| d.real && !torrent_source(&d.url) && d.status == Status::Complete),
        ];
        for (position, enabled) in states.into_iter().enumerate() {
            EnableMenuItem(
                (*APP).file_menu,
                position as u32,
                0x400 | if enabled { 0 } else { 1 },
            );
        }
        DrawMenuBar(h);
    }
    if !(*APP).downloads_menu.is_null() {
        let running = (*APP)
            .downloads
            .iter()
            .any(|d| can_stop_download(d) || d.status == Status::Queued);
        let completed = (*APP)
            .downloads
            .iter()
            .any(|d| d.status == Status::Complete);
        EnableMenuItem((*APP).downloads_menu, 170, if running { 0 } else { 1 });
        EnableMenuItem((*APP).downloads_menu, 171, if running { 0 } else { 1 });
        EnableMenuItem((*APP).downloads_menu, 105, if completed { 0 } else { 1 });
    }
    if !(*APP).sort_menu.is_null() {
        CheckMenuRadioItem(
            (*APP).sort_menu,
            650,
            659,
            (650 + (*APP).sort_mode) as u32,
            0,
        );
    }
    if !(*APP).view_menu.is_null() {
        CheckMenuItem(
            (*APP).view_menu,
            661,
            0x400 | if (*APP).categories_visible { 0 } else { 0x8 },
        );
        CheckMenuItem(
            (*APP).view_menu,
            664,
            0x400 | if (*APP).dark { 0x8 } else { 0 },
        );
        let toolbar = GetSubMenu((*APP).view_menu, 2);
        if !toolbar.is_null() {
            CheckMenuRadioItem(
                toolbar,
                662,
                663,
                if (*APP).toolbar_large { 662 } else { 663 },
                0,
            );
        }
        let tray = GetSubMenu((*APP).view_menu, 3);
        if !tray.is_null() {
            CheckMenuRadioItem(
                tray,
                665,
                667,
                match (*APP).tray_style {
                    1 => 665,
                    2 => 666,
                    _ => 667,
                },
                0,
            );
        }
        CheckMenuItem(
            (*APP).view_menu,
            668,
            0x400 | if (*APP).startup_enabled { 0x8 } else { 0 },
        );
    }
    if !(*APP).speed_menu.is_null() {
        CheckMenuRadioItem(
            (*APP).speed_menu,
            180,
            181,
            if (*APP).speed_limiter_enabled {
                180
            } else {
                181
            },
            0,
        );
    }
}
unsafe fn context_queue_eligible(id: u64) -> bool {
    !(*APP).queue_blocked
        && !torrent_busy_ids().contains(&id)
        && (*APP).downloads.iter().any(|d| {
            d.id == id && d.real && !matches!(d.status, Status::Running | Status::Stopping)
        })
}
unsafe fn context_menu() {
    let Some(d) = selected() else { return };
    let m = CreatePopupMenu();
    let batch = selected_downloads();
    let completed_path = completed_local_file(&d);
    let file_exists = completed_path.is_some();
    let open_with_enabled = completed_path
        .as_ref()
        .is_some_and(|path| supports_open_with(path));
    let groups = [
        vec![
            (ui_text("Abrir"), 140, !file_exists),
            (ui_text("Abrir com..."), 141, !open_with_enabled),
            (ui_text("Abrir pasta"), 142, !open_folder_available(&d)),
        ],
        vec![(ui_text("Mover/Renomear"), 143, true)],
        vec![(
            ui_text("Baixar novamente"),
            144,
            !(d.real && !torrent_source(&d.url) && d.status == Status::Complete),
        )],
        vec![
            (
                ui_text("Continuar download"),
                101,
                !batch.iter().any(can_resume_download),
            ),
            (
                ui_text("Parar download"),
                102,
                !batch.iter().any(can_stop_download),
            ),
        ],
        vec![(
            ui_text("Atualizar endereço de download"),
            145,
            !can_refresh_download_link(&d),
        )],
        vec![(ui_text("Remover da lista"), 104, false)],
    ];
    for group in groups {
        for (label, id, disabled) in group {
            menu_add(m, label, id, if disabled { 1 } else { 0 });
        }
        AppendMenuW(m, 0x800, 0, null());
    }
    let eligible = context_queue_eligible(d.id);
    let current = (*APP).queue_plan.queue_for(d.id);
    let queues_menu = CreatePopupMenu();
    let mut destinations = Vec::new();
    for q in &(*APP).queue_plan.queues {
        if q.id != current {
            let cmd = 19000 + destinations.len();
            menu_add(
                queues_menu,
                localized_queue_name((*APP).language, &q.name),
                cmd,
                0,
            );
            destinations.push(q.id);
        }
    }
    menu_add(
        queues_menu,
        ui_text("Criar uma nova fila"),
        19010,
        if (*APP).queue_plan.queues.len() >= 8 {
            1
        } else {
            0
        },
    );
    menu_add(
        m,
        ui_text("Mover para fila"),
        queues_menu as usize,
        0x10 | if eligible { 0 } else { 1 },
    );
    menu_add(
        m,
        ui_text("Remover da fila de downloads"),
        19011,
        if eligible && current != 0 { 0 } else { 1 },
    );
    AppendMenuW(m, 0x800, 0, null());
    let action_menu = CreatePopupMenu();
    menu_add(action_menu, ui_text("Abrir"), 19012, 0);
    menu_add(action_menu, ui_text("Propriedades"), 19013, 0);
    CheckMenuRadioItem(
        action_menu,
        19012,
        19013,
        if (*APP).double_click_open {
            19012
        } else {
            19013
        },
        0,
    );
    menu_add(
        m,
        ui_text("Ação do clique duplo"),
        action_menu as usize,
        0x10,
    );
    AppendMenuW(m, 0x800, 0, null());
    menu_add(
        m,
        ui_text(if torrent_source(&d.url) {
            "Abrir janela Torrent"
        } else {
            "Abrir janela de progresso"
        }),
        19014,
        0,
    );
    menu_add(m, ui_text("Propriedades"), 120, 0);
    let mut p = Point::default();
    GetCursorPos(&mut p);
    let cmd = TrackPopupMenu(m, 0x100 | 2, p.x, p.y, 0, (*APP).main, null());
    DestroyMenu(m);
    match cmd {
        19000..=19007 if context_queue_eligible(d.id) => {
            if let Some(&queue) = destinations.get((cmd - 19000) as usize) {
                (*APP).queue_plan.assign(d.id, queue);
                (*APP).queue_dirty = true;
                rebuild_list();
                if !(*APP).scheduler.is_null() {
                    queue_ui_list((*APP).scheduler_selected, None);
                }
            }
        }
        19010 if context_queue_eligible(d.id) && (*APP).queue_name_window.is_null() => {
            (*APP).queue_context_target = Some(d.id);
            open_queue_name_dialog();
        }
        19011 if context_queue_eligible(d.id) => {
            (*APP).queue_plan.detach(d.id);
            (*APP).queue_dirty = true;
            rebuild_list();
            if !(*APP).scheduler.is_null() {
                queue_ui_list((*APP).scheduler_selected, None);
            }
        }
        19012 | 19013 => {
            let open = cmd == 19012;
            let path = (*APP).persistence_dir.join("double-click-action.txt");
            let result = std::fs::create_dir_all(&(*APP).persistence_dir)
                .and_then(|_| std::fs::write(path, if open { "open" } else { "properties" }));
            if let Err(error) = result {
                MessageBoxW(
                    (*APP).main,
                    wide(&error.to_string()).as_ptr(),
                    wide("FlowDM").as_ptr(),
                    0x30,
                );
            } else {
                (*APP).double_click_open = open;
            }
        }
        19014 => open_progress(),
        19000..=19013 | 0 => {}
        _ => command((*APP).main, cmd, 0),
    }
}
unsafe fn command(h: Hwnd, id: i32, code: u32) {
    if h == (*APP).queue_name_window {
        queue_name_dialog_commands(id);
        return;
    }
    if h == (*APP).scheduler && queue_ui_commands(id, code) {
        return;
    }
    if support_command(h, id) || help_command(id) {
        return;
    }
    if columns_dialog_command(h, id) {
        return;
    }
    match id {
        113 | 114 => {
            let menu = CreatePopupMenu();
            if id == 113 {
                menu_add(menu, tr((*APP).language, "start_main_queue"), 108, 0);
                menu_add(menu, tr((*APP).language, "start_sync_queue"), 178, 0);
            } else {
                menu_add(menu, tr((*APP).language, "stop_main_queue"), 109, 0);
                menu_add(menu, tr((*APP).language, "stop_sync_queue"), 179, 0);
            }
            let mut button_rect = Rect::default();
            GetWindowRect(item(h, id), &mut button_rect);
            let selected = TrackPopupMenu(
                menu,
                0x100 | 0x2,
                button_rect.left,
                button_rect.bottom,
                0,
                (*APP).main,
                null(),
            );
            DestroyMenu(menu);
            if selected != 0 {
                command((*APP).main, selected, 0);
            }
            InvalidateRect(item(h, id), null(), 0);
        }
        5820 if h == (*APP).options => browse_sound(h),
        5821 if h == (*APP).options => preview_sound(h),
        5701 if h == (*APP).options => update_dialup_controls(h),
        5704 if h == (*APP).options && code == 1 => update_dialup_controls(h),
        5605 if h == (*APP).options => open_site_user(None),
        5606 if h == (*APP).options => {
            if let Some(index) = selected_site_user(h) {
                open_site_user(Some(index));
            }
        }
        5607 if h == (*APP).options => {
            if let Some(index) = selected_site_user(h) {
                let mut values = (*APP).site_users.clone();
                values.remove(index);
                if save_site_credentials(&(*APP).persistence_dir, &values).is_ok() {
                    (*APP).site_users = values;
                    refresh_site_users(h);
                } else {
                    MessageBoxW(
                        h,
                        wide("Não foi possível apagar as credenciais.").as_ptr(),
                        wide("Usuário").as_ptr(),
                        0x30,
                    );
                }
            }
        }
        5658 if h == (*APP).site_user_window => {
            let path = get_text(item(h, 5652));
            let user = get_text(item(h, 5655));
            let password = get_text(item(h, 5657));
            if path.trim().is_empty() || user.trim().is_empty() {
                MessageBoxW(
                    h,
                    wide("Informe o servidor e o usuário.").as_ptr(),
                    wide("Usuário").as_ptr(),
                    0x30,
                );
                return;
            }
            let protocol = get_text(item(h, 5651));
            let site = if path.contains("://") {
                if !["https://", "http://", "ftp://", "mms://"]
                    .iter()
                    .any(|prefix| path.trim().starts_with(prefix))
                {
                    MessageBoxW(
                        h,
                        wide("Use um endereço HTTP, HTTPS ou FTP.").as_ptr(),
                        wide("Usuário").as_ptr(),
                        0x30,
                    );
                    return;
                }
                path.trim().to_owned()
            } else {
                format!("{protocol}{}", path.trim())
            };
            let site = match crate::transport::site_credential_prefix(&site) {
                Some(prefix) => prefix.to_string(),
                None => {
                    MessageBoxW(h, wide("Informe HTTPS ou HTTP local (IP de loopback), sem usuário, senha, consulta ou fragmento.").as_ptr(), wide("Usuário").as_ptr(), 0x30);
                    return;
                }
            };
            let value = (site, user.trim().to_owned(), password);
            let mut values = (*APP).site_users.clone();
            if let Some(index) = (*APP).site_user_edit {
                if let Some(entry) = values.get_mut(index) {
                    *entry = value;
                }
            } else {
                values.push(value);
            }
            if let Err(error) = save_site_credentials(&(*APP).persistence_dir, &values) {
                MessageBoxW(
                    h,
                    wide(&format!(
                        "Não foi possível salvar as credenciais do site: {error}"
                    ))
                    .as_ptr(),
                    wide("Usuário").as_ptr(),
                    0x30,
                );
                return;
            }
            (*APP).site_users = values;
            refresh_site_users((*APP).options);
            close_window(h);
        }
        5659 if h == (*APP).site_user_window => close_window(h),
        5408 if h == (*APP).options => update_download_limit_controls(h),
        5405 if h == (*APP).options => open_server_exception(None),
        5407 if h == (*APP).options => {
            if let Some(index) = selected_server_exception(h) {
                open_server_exception(Some(index));
            }
        }
        5406 if h == (*APP).options => {
            if let Some(index) = selected_server_exception(h) {
                let mut values = (*APP).server_exceptions.clone();
                values.remove(index);
                save_server_exceptions(h, values);
            }
        }
        5426 if h == (*APP).server_exception_window => {
            let host = get_text(item(h, 5422));
            let protocol = SendMessageW(item(h, 5421), 0x147, 0, 0);
            let count = SendMessageW(item(h, 5425), 0x147, 0, 0);
            if !(0..SERVER_PROTOCOLS.len() as isize).contains(&protocol)
                || !(0..SERVER_CONNECTION_CHOICES.len() as isize).contains(&count)
            {
                MessageBoxW(
                    h,
                    wide(ui_text(
                        "Endereço ou destino inválido, ocupado ou protegido pelo download.",
                    ))
                    .as_ptr(),
                    wide("FlowDM").as_ptr(),
                    0x30,
                );
                return;
            }
            let value = (
                format!("{}{host}", SERVER_PROTOCOLS[protocol as usize]),
                u64::from(SERVER_CONNECTION_CHOICES[count as usize]),
            );
            if !crate::server_connections::valid_rule(&value.0) {
                MessageBoxW(
                    h,
                    wide(ui_text(
                        "Endereço ou destino inválido, ocupado ou protegido pelo download.",
                    ))
                    .as_ptr(),
                    wide("FlowDM").as_ptr(),
                    0x30,
                );
                return;
            }
            let mut values = (*APP).server_exceptions.clone();
            if let Some(index) = (*APP).server_exception_edit {
                values[index] = value;
            } else {
                values.push(value);
            }
            if save_server_exceptions(h, values) {
                close_window(h);
            }
        }
        5427 if h == (*APP).server_exception_window => close_window(h),
        5302 if h == (*APP).options => open_progress_options(),
        5304 if h == (*APP).options => open_start_download_options(),
        5320 if h == (*APP).options => open_antivirus_options(),
        5362 if h == (*APP).antivirus_options => browse_antivirus(h),
        5346 if h == (*APP).progress_options => {
            let mut preferences =
                read_download_preferences(&(*APP).persistence_dir).unwrap_or_default();
            let mode = SendMessageW(item(h, 5341), 0x147, 0, 0);
            if !(0..4).contains(&mode) {
                MessageBoxW(
                    h,
                    wide("Escolha um modo de abertura válido.").as_ptr(),
                    wide("FlowDM").as_ptr(),
                    0x30,
                );
                return;
            }
            preferences.progress_start = mode as u8;
            preferences.progress_show_speed = check(h, 5343);
            preferences.progress_show_completion = check(h, 5344);
            preferences.progress_show_hide_buttons = check(h, 5345);
            if let Err(error) = write_download_preferences(&(*APP).persistence_dir, &preferences) {
                MessageBoxW(
                    h,
                    wide(&format!("Não foi possível salvar: {error}")).as_ptr(),
                    wide("FlowDM").as_ptr(),
                    0x30,
                );
                return;
            }
            if !(*APP).progress.is_null() {
                tab_visibility();
            }
            close_window(h);
        }
        5347 if h == (*APP).progress_options => close_window(h),
        5350 if h == (*APP).start_download_options => enable(h, 5351, check(h, 5350)),
        5355 if h == (*APP).start_download_options => {
            let mut preferences =
                read_download_preferences(&(*APP).persistence_dir).unwrap_or_default();
            preferences.start_show_confirmation = check(h, 5350);
            preferences.start_queue_only = preferences.start_show_confirmation && check(h, 5351);
            if let Err(error) = write_download_preferences(&(*APP).persistence_dir, &preferences) {
                MessageBoxW(
                    h,
                    wide(&format!("Não foi possível salvar: {error}")).as_ptr(),
                    wide("FlowDM").as_ptr(),
                    0x30,
                );
                return;
            }
            close_window(h);
        }
        5356 if h == (*APP).start_download_options => close_window(h),
        5366 if h == (*APP).antivirus_options => {
            let executable = get_text(item(h, 5361)).trim().to_owned();
            let arguments = get_text(item(h, 5364));
            if !executable.is_empty() {
                let path = PathBuf::from(&executable);
                if !path.is_absolute()
                    || !path.is_file()
                    || !path
                        .extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
                {
                    MessageBoxW(
                        h,
                        wide("Escolha um executável .exe existente usando o caminho completo.")
                            .as_ptr(),
                        wide("FlowDM").as_ptr(),
                        0x30,
                    );
                    return;
                }
            }
            let mut preferences =
                read_download_preferences(&(*APP).persistence_dir).unwrap_or_default();
            preferences.antivirus_executable = executable;
            preferences.antivirus_arguments = arguments;
            if let Err(error) = write_download_preferences(&(*APP).persistence_dir, &preferences) {
                MessageBoxW(
                    h,
                    wide(&format!(
                        "Não foi possível salvar a configuração antivírus: {error}"
                    ))
                    .as_ptr(),
                    wide("FlowDM").as_ptr(),
                    0x30,
                );
                return;
            }
            close_window(h);
        }
        5367 if h == (*APP).antivirus_options => close_window(h),
        800 if h == (*APP).find_window => {
            let term = get_text(item(h, 791)).trim().to_owned();
            if !term.is_empty() {
                (*APP).search_term = term;
                close_window(h);
                find_next();
            }
        }
        801 if h == (*APP).find_window => close_window(h),
        814 if h == (*APP).speed_window => {
            let value = get_text(item(h, 811)).trim().parse::<u64>();
            match value {
                Ok(kib) if (1..=102_400).contains(&kib) => {
                    let always = check(h, 812);
                    if !save_speed_preferences(
                        h,
                        UserSettings {
                            speed_limiter_enabled: true,
                            speed_limiter_always_start: always,
                            speed_limit_kib: kib,
                            ..active_user_settings()
                        },
                    ) {
                        return;
                    }
                    close_window(h);
                    sync_all_real_limits();
                    set_text(
                        item((*APP).main, 13),
                        &ui_format(
                            "Limitador global ligado: {kib} KiB/s.",
                            &[format!("{}", kib)],
                        )
                        .replace("KiB/s", ui_text("KBytes/seg")),
                    );
                }
                _ => {
                    MessageBoxW(
                        h,
                        wide(
                            &ui_text("Informe um limite entre 1 e 102400 KiB/s.")
                                .replace("KiB/s", ui_text("KBytes/seg")),
                        )
                        .as_ptr(),
                        wide("FlowDM").as_ptr(),
                        0x30,
                    );
                }
            }
        }
        815 if h == (*APP).speed_window => close_window(h),
        150 => {
            torrent_new_view();
            open_torrent();
        }
        650..=659 => {
            (*APP).header_sort = None;
            (*APP).header_sort_descending = false;
            (*APP).sort_mode = (id - 650) as usize;
            if !(*APP).sort_menu.is_null() {
                CheckMenuRadioItem((*APP).sort_menu, 650, 659, id as u32, 0);
            }
            rebuild_list();
        }
        661 => {
            (*APP).categories_visible = !(*APP).categories_visible;
            if !(*APP).view_menu.is_null() {
                CheckMenuItem(
                    (*APP).view_menu,
                    661,
                    0x400 | if (*APP).categories_visible { 0 } else { 0x8 },
                );
            }
            layout_main();
        }
        662 | 663 => {
            (*APP).toolbar_large = id == 662;
            apply_toolbar_size();
            let toolbar = GetSubMenu((*APP).view_menu, 2);
            if !toolbar.is_null() {
                CheckMenuRadioItem(toolbar, 662, 663, id as u32, 0);
            }
        }
        665..=667 => {
            (*APP).tray_style = match id {
                665 => 1,
                666 => 2,
                _ => 0,
            };
            if let Err(e) = write_tray_style(&(*APP).persistence_dir, (*APP).tray_style) {
                MessageBoxW(
                    h,
                    wide(&ui_format(
                        "Não foi possível salvar a preferência do ícone: {e}",
                        &[format!("{}", e)],
                    ))
                    .as_ptr(),
                    wide("FlowDM").as_ptr(),
                    0x30,
                );
            }
            tray_apply_style();
            let tray = GetSubMenu((*APP).view_menu, 3);
            if !tray.is_null() {
                CheckMenuRadioItem(tray, 665, 667, id as u32, 0);
            }
        }
        668 => {
            let enabled = !(*APP).startup_enabled;
            match set_startup_enabled(enabled) {
                Ok(()) => {
                    (*APP).startup_enabled = enabled;
                    CheckMenuItem((*APP).view_menu, 668, 0x400 | if enabled { 0x8 } else { 0 });
                }
                Err(e) => {
                    MessageBoxW(
                        h,
                        wide(&ui_format(
                            "Não foi possível alterar a inicialização com o Windows: {e}",
                            &[format!("{}", e)],
                        ))
                        .as_ptr(),
                        wide("FlowDM").as_ptr(),
                        0x30,
                    );
                }
            }
        }
        600..=640 => {}
        146 => open_scheduler(),
        750..=788 => {
            let selected_language = (id - 750) as u8;
            // Stable indices preserve existing saved language preferences.
            if selected_language as usize >= LANGUAGES.len() {
                return;
            }
            let previous_language = (*APP).language;
            (*APP).language = selected_language;
            if let Err(error) = save_current_settings() {
                (*APP).language = previous_language;
                MessageBoxW(
                    h,
                    wide(&ui_format(
                        "Não foi possível salvar o idioma: {error}",
                        &[format!("{}", error)],
                    ))
                    .as_ptr(),
                    wide("FlowDM — gerenciador de downloads").as_ptr(),
                    0x30,
                );
                return;
            }
            UI_LANGUAGE.store(selected_language, std::sync::atomic::Ordering::Relaxed);
            let old_menu = GetMenu((*APP).main);
            make_menu();
            if !old_menu.is_null() {
                DestroyMenu(old_menu);
            }
            apply_language_ui();
        }
        730..=734 if h == (*APP).torrent_window => {
            SendMessageW(item(h, 722), 0x130c, (id - 730) as usize, 0);
            torrent_render_view();
        }
        710 | 712 | 729 if h == (*APP).torrent_window => torrent_render_view(),
        735 | 736 if h == (*APP).torrent_window => torrent_command(h, id),
        700..=720 => torrent_command(h, id),
        112 => support_open(),
        111 => {
            let result = ShellExecuteW(
                h,
                wide("open").as_ptr(),
                wide(FLUXODM_GITHUB).as_ptr(),
                null(),
                null(),
                1,
            );
            if result as usize <= 32 {
                MessageBoxW(
                    h,
                    wide(ui_text(
                        "Não foi possível abrir a página do FlowDM — gerenciador de downloads no GitHub.",
                    ))
                    .as_ptr(),
                    wide("FlowDM — gerenciador de downloads").as_ptr(),
                    0x30,
                );
            }
        }
        100 => {
            if !(*APP).closing {
                open_add_url();
            }
        }
        1904 if h == (*APP).add_url_window => finish_add_url(h, true),
        1905 if h == (*APP).add_url_window => close_window(h),
        101 | 102 | 103 => {
            let selected = selected_downloads();
            let ids = if id == 103 {
                (*APP).downloads.iter().map(|d| d.id).collect()
            } else {
                batch_action_ids(&selected, id == 101)
            };
            for task_id in ids {
                let Some(idx) = (*APP).downloads.iter().position(|d| d.id == task_id) else {
                    continue;
                };
                if let Some(d) = (&(*APP).downloads).get(idx) {
                    if torrent_source(&d.url) {
                        if id == 101 {
                            torrent_resume_id(d.id);
                        } else {
                            torrent_pause_id(d.id);
                        }
                        continue;
                    }
                }
                if id == 101 {
                    start_real(idx);
                } else {
                    stop_real(idx, false);
                }
            }
            if id == 101 && selected.len() == 1 {
                open_progress_if_started();
            }
            update_list();
            update_progress();
        }
        108 => queue_start(1),
        109 => queue_stop(1),
        178 => queue_start(2),
        179 => queue_stop(2),
        170 | 171 => {
            let cancel = id == 171;
            if cancel && MessageBoxW(h, wide(ui_text("Cancelar todos os downloads HTTP? Os dados parciais serão apagados e será necessário baixar novamente. Os torrents serão pausados.")).as_ptr(), wide(ui_text("Confirmar cancelamento")).as_ptr(), 0x34 | 0x100) != 6 {
                return;
            }
            let indices: Vec<usize> = (*APP)
                .downloads
                .iter()
                .enumerate()
                .filter(|(_, d)| d.status != Status::Complete && d.status != Status::Stopping)
                .map(|(idx, _)| idx)
                .collect();
            for idx in indices {
                if let Some(d) = (&(*APP).downloads).get(idx) {
                    if torrent_source(&d.url) {
                        torrent_pause_id(d.id);
                    } else {
                        stop_real(idx, cancel);
                    }
                }
            }
            update_list();
            update_controls();
            if cancel {
                set_text(
                    item((*APP).main, 13),
                    ui_text("Cancelamento dos downloads HTTP solicitado."),
                );
            } else {
                set_text(
                    item((*APP).main, 13),
                    ui_text("Todos os downloads ativos foram pausados."),
                );
            }
        }
        172 => open_find_dialog(),
        173 => find_next(),
        180 => {
            if !save_global_speed(h, true, (*APP).speed_limit_kib) {
                return;
            }
            sync_all_real_limits();
            set_text(
                item((*APP).main, 13),
                &ui_format(
                    "Limitador global ligado: {} KiB/s.",
                    &[format!("{}", (*APP).speed_limit_kib)],
                )
                .replace("KiB/s", ui_text("KBytes/seg")),
            );
        }
        181 => {
            if !save_global_speed(h, false, (*APP).speed_limit_kib) {
                return;
            }
            sync_all_real_limits();
            set_text(
                item((*APP).main, 13),
                ui_text("Limitador global desligado."),
            );
        }
        182 => open_speed_dialog(),
        144 => {
            if let Some(d) = selected() {
                if d.real && !torrent_source(&d.url) && d.status == Status::Complete {
                    let original = PathBuf::from(&d.destination);
                    let parent = original
                        .parent()
                        .unwrap_or_else(|| std::path::Path::new(""));
                    let stem = original
                        .file_stem()
                        .and_then(|v| v.to_str())
                        .unwrap_or("download");
                    let extension = original.extension().and_then(|v| v.to_str()).unwrap_or("");
                    let mut number = 2u32;
                    let destination = loop {
                        let filename = if extension.is_empty() {
                            format!("{stem} ({number})")
                        } else {
                            format!("{stem} ({number}).{extension}")
                        };
                        let candidate = parent.join(filename);
                        if !candidate.exists()
                            && !crate::transport::part_path_public(&candidate).exists()
                        {
                            break candidate.to_string_lossy().into_owned();
                        }
                        number = number.saturating_add(1);
                        if number == u32::MAX {
                            MessageBoxW(
                                h,
                                wide(ui_text(
                                    "Não foi possível encontrar um nome de destino livre.",
                                ))
                                .as_ptr(),
                                wide("FlowDM").as_ptr(),
                                0x30,
                            );
                            return;
                        }
                    };
                    let confirm = open_confirm(false);
                    if !confirm.is_null() {
                        (*APP).suggested_destinations.remove(&confirm);
                        cancel_confirmation_metadata(confirm);
                        set_text(item(confirm, 301), &d.url);
                        set_text(item(confirm, 306), &destination);
                    }
                }
            }
        }
        104 => open_delete_confirmation(),
        1801 if h == (*APP).delete_window => {
            if check(h, 1801) {
                set_check(h, 1802, false);
            }
            enable(h, 1802, !check(h, 1801));
        }
        1803 if h == (*APP).delete_window => {
            let disk = check(h, 1801);
            if !(*APP).delete_target.is_empty() {
                let targets = (*APP).delete_target.clone();
                let skip = !disk && check(h, 1802);
                if let Err(e) = std::fs::write(
                    (*APP).persistence_dir.join("delete-list-confirmation.json"),
                    if skip { "true" } else { "false" },
                ) {
                    MessageBoxW(
                        h,
                        wide(&e.to_string()).as_ptr(),
                        wide("FlowDM").as_ptr(),
                        0x30,
                    );
                    return;
                }
                close_window(h);
                request_delete(targets, disk);
            }
        }
        1804 if h == (*APP).delete_window => close_window(h),
        105 => {
            torrent_remove_completed();
            close_window((*APP).progress);
            close_window((*APP).complete);
            let ids: Vec<_> = (*APP)
                .downloads
                .iter()
                .filter(|d| d.status == Status::Complete)
                .map(|d| d.id)
                .collect();
            (*APP)
                .downloads
                .retain(|d| d.status != Status::Complete || torrent_source(&d.url));
            for id in ids {
                (*APP).jobs.remove(&id);
                (*APP).queue_plan.remove(id);
            }
            (*APP).queue_dirty = true;
            (*APP).selection = usize::MAX;
            (*APP).persistence_dirty = true;
            rebuild_list();
            update_controls();
        }
        106 => open_options(),
        669 => open_columns_dialog(),
        670 => choose_application_font(),
        671 => reset_application_font(),
        107 => open_scheduler(),
        110 | 509 | 664 => {
            (*APP).dark = !(*APP).dark;
            if !(*APP).view_menu.is_null() {
                CheckMenuItem((*APP).view_menu, 664, if (*APP).dark { 0x8 } else { 0 });
            }
            theme();
            if let Err(e) = save_current_settings() {
                set_text(
                    item((*APP).main, 13),
                    &ui_format("Nao foi possivel salvar tema: {e}", &[format!("{}", e)]),
                );
            }
        }
        120 => {
            if let Some(d) = selected() {
                open_download_properties(d);
            }
        }
        145 => {
            if let Some(d) = selected().filter(|d| can_refresh_download_link(d)) {
                let id = d.id;
                open_download_properties(d.clone());
                if let Some((&window, _)) = (*APP)
                    .property_windows
                    .iter()
                    .find(|(_, (task, _))| *task == id)
                {
                    arm_link_refresh(window, &d);
                }
            }
        }
        130 => help_about(),
        199 => tray_exit(),
        200..=202 => {
            (*APP).tab = (id - 200) as usize;
            tab_visibility();
        }
        203 if h == (*APP).progress => download_tray_hide(h),
        230 => {
            (*APP).details = !(*APP).details;
            tab_visibility();
        }
        231 => {
            if progress_selected().is_some_and(|d| d.status == Status::Running) {
                stop_real((*APP).active, false);
            } else {
                start_real((*APP).active);
            }
            update_progress();
            update_list();
        }
        232 => {
            let Some(d) = progress_selected() else {
                return;
            };
            if MessageBoxW(h, wide(ui_text("Cancelar este download? O progresso parcial será perdido e será necessário baixar novamente. Para preservar o progresso, use Pausar.")).as_ptr(), wide(ui_text("Confirmar cancelamento")).as_ptr(), 0x34 | 0x100) != 6 {
                return;
            }
            if let Some(idx) = (*APP).downloads.iter().position(|item| item.id == d.id) {
                stop_real(idx, true);
                close_window((*APP).progress);
            }
            update_progress();
            update_list();
        }
        242 | 244 if h == (*APP).progress => {
            if id == 242
                || (id == 244
                    && check(h, 242)
                    && ((code == 0x300 && GetFocus() == item(h, 244)) || code == 0x200))
            {
                let on = check(h, 242);
                let value = if on {
                    let Some(value) = parse_task_speed(&get_text(item(h, 244))) else {
                        let message = format!(
                            "{} 1–10000000 KiB/s",
                            ui_text("Velocidade máxima do download:")
                        );
                        if id == 242 {
                            set_check(
                                h,
                                242,
                                progress_selected().is_some_and(|d| d.limit.is_some()),
                            );
                        }
                        if id == 242 || code == 0x200 {
                            MessageBoxW(h, wide(&message).as_ptr(), wide("FlowDM").as_ptr(), 0x30);
                        } else {
                            set_text(item((*APP).main, 13), &message);
                        }
                        return;
                    };
                    Some(value)
                } else {
                    None
                };
                if let Some(d) = (&mut (*APP).downloads).get_mut((*APP).active) {
                    d.limit = value;
                    (*APP).persistence_dirty = true;
                }
                for id in [243, 244, 245] {
                    enable(h, id, on);
                }
                sync_real_limit((*APP).active);
                if (*APP).remember_limit {
                    save_remembered_speed(h, true, value);
                }
                update_progress();
            }
        }
        246 if h == (*APP).progress => {
            let enabled = check(h, 246);
            let value = if enabled {
                progress_selected().and_then(|d| d.limit)
            } else {
                (*APP).remembered_limit
            };
            if !save_remembered_speed(h, enabled, value) {
                set_check(h, 246, (*APP).remember_limit);
            }
        }
        247 | 266 => {
            (*APP).tab = 0;
            tab_visibility();
        }
        261 => {
            (*APP).show_complete = check(h, 261);
            completion_options_enable(h);
            if let Err(e) = save_current_settings() {
                set_text(
                    item((*APP).main, 13),
                    &ui_format(
                        "Falha ao salvar aviso de conclusao: {e}",
                        &[format!("{}", e)],
                    ),
                );
            }
        }
        265 if h == (*APP).progress => completion_options_enable(h),
        311 => accept_download(h, false),
        312 => accept_download(h, true),
        140..=142 => selected_file_action(id, h),
        410..=412 => {
            selected_file_action(id, h);
            // The completion dialog is one-shot after any file action. The
            // launched application/Explorer window remains independent.
            if h == (*APP).complete {
                close_window(h);
            }
        }
        590..=598 if h == (*APP).options => {
            (*APP).options_tab = (id - 590) as usize;
            options_tab_visibility(h);
            if id == 590 {
                refresh_browser_registration_status(h);
            } else if id == 591 && (*APP).capture_rules_baseline.is_none() {
                // Reading or migrating shared rules can wait for another process.
                // Only do that work when the user opens the file types page.
                load_capture_type_controls(h);
            }
        }
        5501 if h == (*APP).options => import_system_proxy_settings(h),
        5535 if h == (*APP).options => open_proxy_advanced_dialog(),
        5510..=5513 if h == (*APP).options => {
            for radio_id in 5510..=5513 {
                set_check(h, radio_id, radio_id == id);
            }
            enable_manual_proxy(h, id == 5513);
        }
        5560 | 5565 | 5570 | 5575 if h == (*APP).proxy_advanced_window => {
            update_proxy_socks_controls(h);
        }
        5580 | 5581 if h == (*APP).proxy_advanced_window => {
            set_check(h, id, true);
            set_check(h, if id == 5580 { 5581 } else { 5580 }, false);
        }
        5583 if h == (*APP).proxy_advanced_window => {
            import_system_proxy_settings((*APP).options);
            let proxy = get_text(item((*APP).options, 5523));
            if !proxy.is_empty() {
                for field in [5561, 5566, 5571] {
                    set_text(item(h, field), &proxy);
                }
            }
        }
        5584 | 5585 if h == (*APP).proxy_advanced_window => close_window(h),
        5103 if h == (*APP).options => set_text(
            item(h, 5102),
            &crate::browser_rules::default_file_extensions()
                .join(" ")
                .to_ascii_uppercase(),
        ),
        5106 if h == (*APP).options => set_text(
            item(h, 5105),
            &crate::browser_rules::default_excluded_hosts().join(" "),
        ),
        5107 if h == (*APP).options => open_address_exceptions_dialog(),
        5207 if h == (*APP).options => {
            let selected = SendMessageW(item(h, 5203), 0x147, 0, 0);
            if selected >= 0 {
                let index = selected as usize;
                let current = if index < CATS.len() {
                    (*APP).queue_plan.category_dirs[index].clone()
                } else {
                    load_custom_save_categories()
                        .get(index - CATS.len())
                        .map(|category| category.folder.clone())
                        .unwrap_or_else(default_downloads_folder)
                };
                if let Some(folder) = browse_for_folder(h, 5206, PathBuf::from(current)) {
                    let path = folder.trim_end_matches('\\').to_string();
                    if index < CATS.len() {
                        (*APP).queue_plan.category_dirs[index] = path.clone();
                        (*APP).remembered_paths[index] = path;
                        (*APP).queue_dirty = true;
                    } else {
                        let mut categories = load_custom_save_categories();
                        if let Some(category) = categories.get_mut(index - CATS.len()) {
                            category.folder = folder;
                            let _ = save_custom_save_categories(&categories);
                        }
                    }
                }
            }
        }
        5211 if h == (*APP).options => {
            let current = temporary_folder_path(&(*APP).persistence_dir);
            if let Some(folder) = browse_for_folder(h, 5210, current) {
                let path = PathBuf::from(folder);
                if let Err(error) = save_temporary_folder(&(*APP).persistence_dir, &path) {
                    MessageBoxW(
                        h,
                        wide(&format!(
                            "Não foi possível salvar a pasta temporária: {error}"
                        ))
                        .as_ptr(),
                        wide("FlowDM").as_ptr(),
                        0x30,
                    );
                } else {
                    set_text(item(h, 5210), &format!("{}\\", path.to_string_lossy()));
                }
            }
        }
        5212 if h == (*APP).options => {
            (*APP).editing_standard_category = -1;
            open_new_save_category_dialog();
        }
        5204 if h == (*APP).options => {
            let selected = SendMessageW(item(h, 5203), 0x147, 0, 0);
            if selected > 0 && (selected as usize) < CATS.len() {
                open_edit_standard_category(selected as usize);
            }
        }
        5203 if h == (*APP).options && code == 1 => refresh_save_category_view(h),
        5225 if h == (*APP).add_save_category_window => {
            let enabled = check(h, 5225);
            enable(h, 5226, enabled);
            enable(h, 5227, enabled);
        }
        5231 if h == (*APP).add_save_category_window => browse_for_category_folder(h),
        5232 if h == (*APP).add_save_category_window => {
            if (*APP).editing_standard_category >= 0 {
                commit_standard_category_edit(h, (*APP).editing_standard_category as usize);
            } else {
                commit_new_save_category(h);
            }
        }
        5233 if h == (*APP).add_save_category_window => {
            (*APP).editing_standard_category = -1;
            close_window(h);
        }
        1937 if h == (*APP).address_exceptions_window => open_add_address_exception_dialog(),
        1938 if h == (*APP).address_exceptions_window => delete_selected_address_exception(h),
        1939 if h == (*APP).address_exceptions_window => {
            if !save_address_exceptions(h) {
                MessageBoxW(
                    h,
                    wide(ui_text("Não foi possível salvar a lista de exceções.")).as_ptr(),
                    wide("FlowDM").as_ptr(),
                    0x10,
                );
            } else {
                close_window(h);
            }
        }
        1945 if h == (*APP).address_exceptions_window => close_window(h),
        1936 if h == (*APP).address_exceptions_window && code == 1 => {
            enable(h, 1938, SendMessageW(item(h, 1936), 0x188, 0, 0) >= 0);
        }
        1942 if h == (*APP).add_address_exception_window => commit_address_exception(h),
        1943 if h == (*APP).add_address_exception_window => close_window(h),
        5004 if h == (*APP).options => {
            let requested = check(h, 5004);
            match set_startup_enabled(requested) {
                Ok(()) => {
                    refresh_startup_checkbox(h);
                    if (*APP).startup_enabled != requested {
                        show_startup_change_error(
                            h,
                            "O estado lido do Registro não corresponde à alteração solicitada.",
                        );
                    }
                }
                Err(error) => {
                    refresh_startup_checkbox(h);
                    show_startup_change_error(h, &error.to_string());
                }
            }
        }
        5003 if h == (*APP).options => refresh_browser_registration(h),
        5008 if h == (*APP).options => {
            MessageBoxW(
                h,
                wide(ui_text(
                    "Adicionar navegador manualmente ainda não está disponível nesta versão.",
                ))
                .as_ptr(),
                wide("FlowDM").as_ptr(),
                0x40,
            );
        }
        5020..=5024 if h == (*APP).options => change_browser_registration(h, id),
        5009 if h == (*APP).options => open_special_keys_dialog(),
        5010 if h == (*APP).options => open_context_menu_dialog(),
        5011 if h == (*APP).options => open_panel_custom_dialog(),
        1914 if h == (*APP).panel_custom_window => {
            let Ok(minimum_kb) = get_text(item(h, 1889)).trim().parse::<u32>() else {
                MessageBoxW(
                    h,
                    wide("Informe um tamanho mínimo inteiro a partir de zero.").as_ptr(),
                    wide("FlowDM").as_ptr(),
                    0x30,
                );
                return;
            };
            let mut prefs = crate::browser_rules::read_browser_ui_preferences();
            prefs.panels = crate::browser_rules::PanelPreferences {
                media_enabled: check(h, 1876),
                media_compact: check(h, 1877),
                links_enabled: check(h, 1899),
                links_compact: check(h, 1895),
                formats: get_text(item(h, 1883)),
                excluded_sites: get_text(item(h, 1909)),
                link_sites: get_text(item(h, 1902)),
                minimum_kb,
            };
            if crate::browser_rules::write_browser_ui_preferences(prefs).is_err() {
                MessageBoxW(
                    h,
                    wide("Não foi possível salvar os painéis.").as_ptr(),
                    wide("FlowDM").as_ptr(),
                    0x10,
                );
            } else {
                close_window(h);
            }
        }
        1915 if h == (*APP).panel_custom_window => close_window(h),
        1865 if h == (*APP).context_menu_window => {
            let mut prefs = crate::browser_rules::read_browser_ui_preferences();
            prefs.context_download_link = check(h, 1863);
            if crate::browser_rules::write_browser_ui_preferences(prefs).is_err() {
                MessageBoxW(
                    h,
                    wide(ui_text(
                        "Não foi possível salvar a preferência do menu do navegador.",
                    ))
                    .as_ptr(),
                    wide("FlowDM").as_ptr(),
                    0x10,
                );
            } else {
                close_window(h);
            }
        }
        1866 if h == (*APP).context_menu_window => close_window(h),
        1841 if h == (*APP).keyboard_window => {
            for key_id in 1842..=1845 {
                enable(h, key_id, check(h, 1841));
            }
        }
        1847 if h == (*APP).keyboard_window => {
            for key_id in 1848..=1851 {
                enable(h, key_id, check(h, 1847));
            }
            enable(h, 1858, check(h, 1847));
            enable(h, 1853, check(h, 1847));
        }
        1856 if h == (*APP).keyboard_window => {
            if save_special_keys_dialog(h) {
                close_window(h);
            }
        }
        1857 if h == (*APP).keyboard_window => close_window(h),
        535 if h == (*APP).options => {
            if !save_capture_type_controls(h) {
                return;
            }
            if !save_download_limits(h) {
                return;
            }
            let user_agent = get_text(item(h, 5317));
            if user_agent.trim().is_empty() || user_agent.contains(['\r', '\n']) {
                MessageBoxW(
                    h,
                    wide("Informe um User-Agent em uma única linha.").as_ptr(),
                    wide("FlowDM").as_ptr(),
                    0x30,
                );
                return;
            }
            if let Err(error) = std::fs::write(
                (*APP)
                    .persistence_dir
                    .join("manual-download-user-agent.txt"),
                user_agent.trim(),
            ) {
                MessageBoxW(
                    h,
                    wide(&format!("Não foi possível salvar o User-Agent: {error}")).as_ptr(),
                    wide("FlowDM").as_ptr(),
                    0x30,
                );
                return;
            }
            let duplicate_policy = SendMessageW(item(h, 541), 0x147, 0, 0);
            if !(0..=3).contains(&duplicate_policy) {
                MessageBoxW(
                    h,
                    wide("Escolha uma opcao valida para links duplicados.").as_ptr(),
                    wide("FlowDM").as_ptr(),
                    0x30,
                );
                return;
            }
            let duplicate_path = duplicate_policy_path();
            let policy_result = if duplicate_policy == 0 {
                std::fs::remove_file(duplicate_path).or_else(|e| {
                    if e.kind() == std::io::ErrorKind::NotFound {
                        Ok(())
                    } else {
                        Err(e)
                    }
                })
            } else {
                std::fs::create_dir_all(&(*APP).persistence_dir)
                    .and_then(|_| std::fs::write(duplicate_path, duplicate_policy.to_string()))
            };
            if let Err(error) = policy_result {
                MessageBoxW(
                    h,
                    wide(&format!(
                        "Nao foi possivel salvar a opcao de duplicidade: {error}"
                    ))
                    .as_ptr(),
                    wide("FlowDM").as_ptr(),
                    0x30,
                );
                return;
            }
            let selection = SendMessageW(item(h, 531), 0x147, 0, 0);
            if !(0..6).contains(&selection) {
                MessageBoxW(
                    h,
                    wide(ui_text("Escolha entre 1, 2, 4, 8, 16 e 32 conexões.")).as_ptr(),
                    wide("FlowDM").as_ptr(),
                    0x30,
                );
                return;
            }
            let count = SERVER_CONNECTION_CHOICES[selection as usize];
            let settings = UserSettings {
                connections: count,
                show_complete: check(h, 532),
                dark: check(h, 533),
                remember_path: check(h, 534),
                language: (*APP).language,
                use_server_creation_date: check(h, 5208),
                ..active_user_settings()
            };
            if (*APP).settings_blocked {
                MessageBoxW(h,wide(ui_text("O arquivo de configuracoes esta danificado. Ele foi preservado; corrija-o antes de salvar.")).as_ptr(),
                    wide("FlowDM").as_ptr(),0x30);
                return;
            }
            if let Err(e) = write_user_settings(&(*APP).persistence_dir, settings) {
                MessageBoxW(
                    h,
                    wide(&ui_format(
                        "Erro ao salvar configuracoes: {e}",
                        &[format!("{}", e)],
                    ))
                    .as_ptr(),
                    wide("FlowDM").as_ptr(),
                    0x30,
                );
                return;
            }
            let mut download_preferences = match read_download_preferences(&(*APP).persistence_dir)
            {
                Ok(value) => value,
                Err(error) => {
                    MessageBoxW(
                        h,
                        wide(&format!(
                            "Preferências de Downloads inválidas; arquivo preservado: {error}"
                        ))
                        .as_ptr(),
                        wide("FlowDM").as_ptr(),
                        0x30,
                    );
                    return;
                }
            };
            download_preferences.ignore_partial_mtime = check(h, 5306);
            if let Err(error) =
                write_download_preferences(&(*APP).persistence_dir, &download_preferences)
            {
                MessageBoxW(
                    h,
                    wide(&format!(
                        "Não foi possível salvar as opções de Downloads: {error}"
                    ))
                    .as_ptr(),
                    wide("FlowDM").as_ptr(),
                    0x30,
                );
                return;
            }
            if let Err(_error) = save_proxy_controls(h) {
                MessageBoxW(h, wide("Não foi possível salvar o proxy. Confira host, porta, protocolos e credenciais.").as_ptr(), wide("FlowDM").as_ptr(), 0x30);
                return;
            }
            if let Err(error) = save_sound_options(h) {
                MessageBoxW(
                    h,
                    wide(&format!("Não foi possível salvar os sons: {error}")).as_ptr(),
                    wide("FlowDM").as_ptr(),
                    0x30,
                );
                return;
            }
            if write_update_preference(&(*APP).persistence_dir, check(h, 5027)).is_err() {
                MessageBoxW(
                    h,
                    wide(ui_text("update_failed")).as_ptr(),
                    wide("FlowDM").as_ptr(),
                    0x30,
                );
                return;
            }
            let clipboard_requested = check(h, 5005);
            let clipboard_previous = (*APP).clipboard_auto_capture;
            if let Err(error) =
                write_clipboard_capture_preference(&(*APP).persistence_dir, clipboard_requested)
            {
                MessageBoxW(
                    h,
                    wide(&format!(
                        "Não foi possível salvar a preferência da área de transferência: {error}"
                    ))
                    .as_ptr(),
                    wide("FlowDM").as_ptr(),
                    0x30,
                );
                return;
            }
            if clipboard_requested != clipboard_previous {
                if let Err(error) = set_clipboard_capture_listener(clipboard_requested) {
                    let _ = write_clipboard_capture_preference(
                        &(*APP).persistence_dir,
                        clipboard_previous,
                    );
                    set_check(h, 5005, clipboard_previous);
                    MessageBoxW(h, wide(&format!("Não foi possível alterar o monitoramento da área de transferência: {error}")).as_ptr(),
                        wide("FlowDM").as_ptr(), 0x30);
                    return;
                }
                (*APP).clipboard_auto_capture = clipboard_requested;
            }
            let theme_changed = (*APP).dark != settings.dark;
            (*APP).default_connections = settings.connections;
            (*APP).show_complete = settings.show_complete;
            (*APP).remember_path = settings.remember_path;
            (*APP).use_server_creation_date = settings.use_server_creation_date;
            (*APP).dark = settings.dark;
            if !(*APP).progress.is_null() {
                set_check((*APP).progress, 261, settings.show_complete);
                completion_options_enable((*APP).progress);
            }
            if theme_changed {
                theme();
            }
            close_window(h);
            set_text(
                item((*APP).main, 13),
                ui_text(
                    "Configuracoes salvas. Novos downloads usarao o numero escolhido de conexoes.",
                ),
            );
        }
        537 if h == (*APP).options => {
            if let Err(e) = std::env::current_exe().and_then(|exe| {
                std::process::Command::new(exe.with_file_name("FluxoDM-Browser.exe")).spawn()
            }) {
                MessageBoxW(
                    h,
                    wide(&e.to_string()).as_ptr(),
                    wide("FlowDM").as_ptr(),
                    0x30,
                );
            }
        }
        536 if h == (*APP).options => close_window(h),
        313 if (*APP).auto_capture_windows.contains(&h) => {
            cancel_auto_capture_confirmation(h);
        }
        313 | 413 | 510 => close_window(h),
        19202 if h == (*APP).update_window => {
            if let Some(release) = &(*APP).update_release {
                help_open_url(&release.page());
            }
        }
        19203 if h == (*APP).update_window => begin_update(),
        19204 if h == (*APP).update_window => close_window(h),
        1825 if h == (*APP).cancel_warning => finish_browser_cancel_warning(true),
        1826 if h == (*APP).cancel_warning => finish_browser_cancel_warning(false),
        1827 if h == (*APP).cancel_warning => open_cancel_warning_pattern(),
        1828 if h == (*APP).cancel_warning => open_cancel_warning_domain(),
        1836 if h == (*APP).duplicate_window => finish_duplicate_dialog(true),
        1837 if h == (*APP).duplicate_window => finish_duplicate_dialog(false),
        414 => {
            (*APP).show_complete = !check(h, 414);
            if let Err(e) = save_current_settings() {
                set_text(
                    item((*APP).main, 13),
                    &ui_format(
                        "Falha ao salvar aviso de conclusao: {e}",
                        &[format!("{}", e)],
                    ),
                );
            }
        }
        _ => {}
    }
    update_controls();
}
unsafe fn notify(lp: isize) -> isize {
    let hdr = &*(lp as *const NmHdr);
    if hdr.hwnd == (*APP).list && hdr.code == (-108i32) as u32 {
        let click = &*(lp as *const SoundListChange);
        if let Some(sort) = main_header_sort_for_column(click.subitem) {
            let (sort, descending) =
                next_header_sort_state((*APP).header_sort, (*APP).header_sort_descending, sort);
            (*APP).header_sort = Some(sort);
            (*APP).header_sort_descending = descending;
            rebuild_list();
        }
        return 0;
    }
    if hdr.hwnd == (*APP).columns_list && hdr.code == (-101i32) as u32 && !(*APP).columns_refreshing
    {
        let change = &*(lp as *const SoundListChange);
        if let Some(column) = columns_list_column(&(*APP).columns_order, change.row) {
            if change.changed & 0x0008 != 0 && change.new_state & 0x0002 != 0 {
                columns_commit_width((*APP).columns_window);
                (*APP).columns_selected = column;
            }
            if let Some(visible) =
                columns_list_visibility(change.old_state, change.new_state, change.changed)
            {
                if !visible
                    && (*APP)
                        .columns_visible
                        .iter()
                        .filter(|value| **value)
                        .count()
                        == 1
                {
                    MessageBoxW(
                        (*APP).columns_window,
                        wide(ui_text("Mantenha pelo menos uma coluna visível.")).as_ptr(),
                        wide("FlowDM").as_ptr(),
                        0x30,
                    );
                } else if visible {
                    columns_show_last(
                        &mut (*APP).columns_order,
                        &mut (*APP).columns_visible,
                        column,
                    );
                    columns_list_rebuild();
                    apply_columns();
                } else if columns_hide(&mut (*APP).columns_visible, column) {
                    apply_columns();
                }
            }
            columns_dialog_refresh((*APP).columns_window);
        }
        return 0;
    }
    if !(*APP).torrent_window.is_null() && torrent_notify(hdr) {
        return 0;
    }
    if !(*APP).scheduler.is_null()
        && hdr.hwnd == item((*APP).scheduler, 626)
        && hdr.code == (-101i32) as u32
    {
        let row = SendMessageW(hdr.hwnd, 0x100c, usize::MAX, 2);
        let count = SendMessageW(hdr.hwnd, 0x1004, 0, 0);
        enable((*APP).scheduler, 627, row > 0);
        enable((*APP).scheduler, 628, row >= 0 && row + 1 < count);
    }
    if !(*APP).options.is_null()
        && hdr.hwnd == item((*APP).options, 5804)
        && hdr.code == (-101i32) as u32
    {
        update_sound_buttons((*APP).options);
    }
    if !(*APP).options.is_null()
        && hdr.hwnd == item((*APP).options, 5804)
        && hdr.code == (-100i32) as u32
        && !(*APP).sound_programmatic_update
    {
        let change = &*(lp as *const SoundListChange);
        if change.row >= 0
            && (change.row as usize) < SOUND_EVENTS.len()
            && change.changed & 8 != 0
            && change.old_state & 0xf000 == 0x1000
            && change.new_state & 0xf000 == 0x2000
        {
            // Veto the check until the file dialog returns a path. Open the
            // dialog after the native list has finished processing the click.
            PostMessageW(
                (*APP).options,
                BROWSE_SOUND_EVENT_MESSAGE,
                change.row as usize,
                0,
            );
            return 1;
        }
    }
    if !(*APP).options.is_null()
        && hdr.hwnd == item((*APP).options, 5604)
        && hdr.code == (-101i32) as u32
    {
        let selected = selected_site_user((*APP).options).is_some();
        enable((*APP).options, 5606, selected);
        enable((*APP).options, 5607, selected);
    }
    if !(*APP).options.is_null()
        && hdr.hwnd == item((*APP).options, 5404)
        && hdr.code == (-101i32) as u32
    {
        let selected = selected_server_exception((*APP).options).is_some();
        enable((*APP).options, 5406, selected);
        enable((*APP).options, 5407, selected);
    }
    if hdr.hwnd == item((*APP).panel_custom_window, 1883)
        && (hdr.code == (-2i32) as u32 || hdr.code == (-101i32) as u32)
    {
        let selected = SendMessageW(hdr.hwnd, 0x100c, usize::MAX, 2) >= 0;
        enable((*APP).panel_custom_window, 1889, selected);
    }
    if hdr.code == (-12i32) as u32 {
        let draw = &mut *(lp as *mut CustomDraw);
        let main_header = SendMessageW((*APP).list, 0x101f, 0, 0) as Hwnd;
        let con_header = if (*APP).connections.is_null() {
            null_mut()
        } else {
            SendMessageW((*APP).connections, 0x101f, 0, 0) as Hwnd
        };
        if hdr.hwnd == (*APP).list {
            if draw.stage == 1 {
                return 0x10;
            }
            if draw.stage == 2 {
                draw_grid_on_dc(hdr.hwnd, draw.dc);
            }
            return 0;
        }
        if hdr.hwnd == main_header || hdr.hwnd == con_header {
            if draw.stage == 1 {
                return 0x20;
            }
            if draw.stage == 0x10001 {
                let (_, _, bg, fg, border) = pal();
                fill(draw.dc, draw.rect, bg);
                frame(draw.dc, draw.rect, border);
                let headers: &[&str] = if hdr.hwnd == main_header {
                    headings()
                } else {
                    &["N.", ui_text("Baixado"), ui_text("Informações")]
                };
                if let Some(s) = headers.get(draw.item) {
                    let mut r = draw.rect;
                    r.left += 6;
                    let label = if hdr.hwnd == main_header {
                        main_header_sort_glyph(
                            draw.item as i32,
                            (*APP).header_sort,
                            (*APP).header_sort_descending,
                        )
                        .map(|glyph| format!("{s} {glyph}"))
                        .unwrap_or_else(|| (*s).to_string())
                    } else {
                        (*s).to_string()
                    };
                    draw_text(
                        draw.dc,
                        if hdr.hwnd == main_header {
                            (*APP).main
                        } else {
                            (*APP).progress
                        },
                        &label,
                        r,
                        fg,
                        4 | 0x20 | 0x8000,
                    );
                }
                return 4;
            }
        }
    }
    if hdr.hwnd == (*APP).list {
        if hdr.code == (-3i32) as u32 {
            if let Some(download) = selected() {
                if (*APP).double_click_open && completed_local_file(&download).is_some() {
                    selected_file_action(140, (*APP).main);
                } else if (*APP).double_click_open
                    && matches!(download.status, Status::Running | Status::Stopping)
                {
                    open_progress();
                } else {
                    open_download_properties(download);
                }
            }
        }
        if hdr.code == (-5i32) as u32 {
            context_menu();
        }
        if hdr.code == (-101i32) as u32 && !(*APP).updating {
            sync_main_selection();
            update_controls();
        }
    }
    if hdr.hwnd == (*APP).help_tree && hdr.code == (-451i32) as u32 {
        if !(*APP).help_ignore_selection {
            let selection = &*(lp as *const NmTree);
            if selection.new.param >= 0 {
                help_show_topic(selection.new.param as usize, true);
            }
        }
        return 0;
    }
    if hdr.hwnd == (*APP).tree && hdr.code == (-451i32) as u32 {
        let n = &*(lp as *const NmTree);
        (*APP).category = n.new.param;
        if n.new.param == -4 {
            open_scheduler();
        } else {
            rebuild_list();
        }
    }
    0
}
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

unsafe extern "system" fn list_subclass(
    h: Hwnd,
    m: u32,
    w: usize,
    l: isize,
    _id: usize,
    _data: usize,
) -> isize {
    if m == 0x4e && (*(l as *const NmHdr)).code == (-12i32) as u32 {
        return notify(l);
    }
    if m == 0x82 {
        RemoveWindowSubclass(h, Some(list_subclass), 1);
    }
    if m == 0xf && h != (*APP).list {
        let result = DefSubclassProc(h, m, w, l);
        draw_grid(h);
        return result;
    }
    DefSubclassProc(h, m, w, l)
}
unsafe extern "system" fn header_subclass(
    h: Hwnd,
    m: u32,
    w: usize,
    l: isize,
    _id: usize,
    _data: usize,
) -> isize {
    // Right-click anywhere on the header row opens Columns, like IDM.
    if m == 0x205 && h == SendMessageW((*APP).list, 0x101f, 0, 0) as Hwnd {
        // IDM-style floating "Colunas..." button: a one-item popup menu.
        let menu = CreatePopupMenu();
        AppendMenuW(
            menu,
            0,
            1,
            wide(&format!("{}...", ui_text("Colunas"))).as_ptr(),
        );
        let mut point = Point::default();
        GetCursorPos(&mut point);
        SetForegroundWindow((*APP).main);
        let selected = TrackPopupMenu(menu, 0x100 | 0x2, point.x, point.y, 0, (*APP).main, null());
        DestroyMenu(menu);
        if selected == 1 {
            open_columns_dialog();
        }
        return 0;
    }
    if m == 0x82 {
        RemoveWindowSubclass(h, Some(header_subclass), 3);
    }
    DefSubclassProc(h, m, w, l)
}

struct MenuLabel {
    text: String,
    root: bool,
}

static mut HOT: Hwnd = null_mut();
unsafe fn style_menu(menu: Handle) {
    let mut mi: MenuInfo = zeroed();
    mi.size = size_of::<MenuInfo>() as u32;
    mi.mask = 2 | 0x80000000;
    mi.brush = (*APP).bg;
    SetMenuInfo(menu, &mi);
}
unsafe fn menu_draw(d: &DrawItem) {
    if d.data == 0 {
        return;
    }
    let info = &*(d.data as *const MenuLabel);
    let (bg, _, _, fg, _) = pal();
    let selected = d.state & 1 != 0;
    fill(
        d.dc,
        d.rect,
        if selected {
            if (*APP).dark {
                0x555555
            } else {
                0xe0e0e0
            }
        } else {
            bg
        },
    );
    let mut r = d.rect;
    r.left += sc((*APP).main, if info.root { 8 } else { 22 });
    r.right -= sc((*APP).main, if info.root { 8 } else { 24 });
    let old = SelectObject(d.dc, font((*APP).main));
    SetBkMode(d.dc, 1);
    SetTextColor(d.dc, if d.state & 6 != 0 { 0x777777 } else { fg });
    // Indicador visual de rádio na coluna reservada à esquerda do texto.
    if d.state & 8 != 0 && !info.root {
        let mut mark = d.rect;
        mark.left += sc((*APP).main, 7);
        mark.right = mark.left + sc((*APP).main, 13);
        let glyph = if d.item_id == 661 || d.item_id == 664 {
            "✓"
        } else {
            "•"
        };
        DrawTextW(d.dc, wide(glyph).as_ptr(), -1, &mut mark, 4 | 0x20);
    }
    DrawTextW(
        d.dc,
        wide(&info.text).as_ptr(),
        -1,
        &mut r,
        4 | 0x20 | 0x40 | if info.root { 1 } else { 0 } | text_reading_flags(&info.text),
    );
    SelectObject(d.dc, old);
}
unsafe extern "system" fn button_subclass(
    h: Hwnd,
    m: u32,
    w: usize,
    l: isize,
    _id: usize,
    _data: usize,
) -> isize {
    if m == 0x200 && HOT != h {
        let old = HOT;
        HOT = h;
        if !old.is_null() {
            InvalidateRect(old, null(), 0);
        }
        InvalidateRect(h, null(), 0);
        let mut t = TrackMouse {
            size: size_of::<TrackMouse>() as u32,
            flags: 2,
            hwnd: h,
            time: 0,
        };
        TrackMouseEvent(&mut t);
    }
    if m == 0x2a3 {
        if HOT == h {
            HOT = null_mut();
        }
        InvalidateRect(h, null(), 0);
    }
    // Invalidate owner-drawn buttons when pressed or released, even without moving the mouse.
    if m == 0x201 || m == 0x202 || m == 0x203 || m == 0x205 {
        InvalidateRect(h, null(), 0);
    }
    if m == 0x82 {
        if HOT == h {
            HOT = null_mut();
        }
        RemoveWindowSubclass(h, Some(button_subclass), 2);
    }
    DefSubclassProc(h, m, w, l)
}
unsafe fn draw_grid(h: Hwnd) {
    let dc = GetDC(h);
    draw_grid_on_dc(h, dc);
    ReleaseDC(h, dc);
}
unsafe fn draw_grid_on_dc(h: Hwnd, dc: Handle) {
    let mut bounds = Rect::default();
    GetClientRect(h, &mut bounds);
    let header = SendMessageW(h, 0x101f, 0, 0) as Hwnd;
    let mut hr = Rect::default();
    GetWindowRect(header, &mut hr);
    let mut first = Rect::default();
    let mut row_height = sc(GetParent(h), 21);
    if SendMessageW(h, 0x100e, 0, &mut first as *mut _ as isize) != 0 {
        row_height = (first.bottom - first.top).max(1);
    }
    let top = hr.bottom - hr.top;
    let color = if (*APP).dark { 0x505050 } else { 0xd6d6d6 };
    let mut y = top + row_height;
    while y < bounds.bottom {
        stroke(dc, &[(0, y), (bounds.right, y)], color, 1);
        y += row_height;
    }
    let cols = SendMessageW(header, 0x1200, 0, 0).max(0) as usize;
    let mut x = -GetScrollPos(h, 0);
    for i in 0..cols {
        x += SendMessageW(h, 0x101d, i, 0) as i32;
        if x > 0 && x < bounds.right {
            stroke(dc, &[(x, top), (x, bounds.bottom)], color, 1);
        }
    }
}
struct RealJob {
    worker: Option<Worker>,
    state: Option<TransferState>,
    rate_epoch: Instant,
    rate_window: RateWindow,
}
fn managed_folder(p: &std::path::Path) -> bool {
    let base = default_folder();
    (0..queues::CATEGORY_FOLDER_NAMES.len()).any(|i| p == queues::category_default_folder(&base, i))
}
fn available_folder(p: &std::path::Path) -> bool {
    p.is_dir() || (!p.exists() && managed_folder(p))
}
fn prepare_download_parent(dest: &std::path::Path) -> std::io::Result<()> {
    if let Some(p) = dest.parent() {
        if !p.is_dir() && managed_folder(p) {
            std::fs::create_dir_all(p)?;
        }
    }
    Ok(())
}
fn default_folder() -> PathBuf {
    std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("C:\\Users\\Public"))
        .join("Downloads")
}
fn default_destination() -> String {
    default_folder()
        .join(format!(
            "download-{}.bin",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs()
        ))
        .to_string_lossy()
        .into_owned()
}
// Filename suggested from the URL path only. Server headers and redirect handling
// require a separate WinHTTP metadata step (not assumed here).
fn suggested_http_filename(url: &str) -> Option<String> {
    let u = url.trim();
    if !(u.starts_with("https://") || u.starts_with("http://")) {
        return None;
    }
    let authority_path = u.split_once("://")?.1;
    let (authority, path) = authority_path.split_once('/')?;
    if authority.is_empty() || authority.contains('@') || authority.contains('\\') {
        return None;
    }
    let leaf = path.split(['?', '#']).next()?.rsplit('/').next()?;
    if leaf.is_empty() || leaf.len() > 240 {
        return None;
    }
    let bytes = leaf.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hi = bytes.get(i + 1)?.to_ascii_lowercase();
            let lo = bytes.get(i + 2)?.to_ascii_lowercase();
            let hex = |b: u8| -> Option<u8> {
                match b {
                    b'0'..=b'9' => Some(b - b'0'),
                    b'a'..=b'f' => Some(b - b'a' + 10),
                    _ => None,
                }
            };
            decoded.push(hex(hi)? * 16 + hex(lo)?);
            i += 3;
        } else {
            decoded.push(bytes[i]);
            i += 1;
        }
    }
    let name = String::from_utf8(decoded).ok()?;
    if crate::torrent::validate_component(&name).is_err() {
        return None;
    }
    Some(name)
}
const CONFIRMATION_METADATA_WAIT: std::time::Duration = std::time::Duration::from_secs(5);
const CONFIRMATION_TLS_TEXT: &str =
    "HTTPS protege o tráfego com TLS validado pelo Windows. HTTP não é criptografado; prefira HTTPS.";

unsafe fn automatic_confirmation_destination(h: Hwnd) -> bool {
    (*APP)
        .suggested_destinations
        .get(&h)
        .is_some_and(|expected| *expected == get_text(item(h, 306)))
}
unsafe fn set_confirmation_wait(h: Hwnd, pending: bool) {
    enable(h, 311, !pending);
    enable(h, 312, !pending);
    set_text(
        item(h, 310),
        if pending {
            ui_text("Aguardando término da operação...")
        } else {
            ui_text(CONFIRMATION_TLS_TEXT)
        },
    );
}
unsafe fn cancel_confirmation_metadata(h: Hwnd) {
    if let Some(pending) = (*APP).metadata_pending.remove(&h) {
        (*APP).metadata_service.cancel_key(pending.key);
        set_confirmation_wait(h, false);
    }
}
unsafe fn refresh_confirmation_metadata(h: Hwnd, url: &str, provided: Option<&str>) {
    // EN_CHANGE can fire before the controls are fully created.
    if (*APP).closing || !automatic_confirmation_destination(h) {
        return;
    }
    cancel_confirmation_metadata(h);
    if !crate::browser_bridge::valid_url(url) {
        return;
    }
    let fallback = confirmation_fallback(url, provided);
    update_named_destination(h, &fallback);
    if !automatic_confirmation_destination(h) {
        return;
    }
    // A generated Drive archive may reject or consume its signed URL on HEAD/range probes.
    // The pinned metadata probe deliberately bypasses Windows proxies. Never
    // expose the destination to it when the user requested proxy routing.
    if crate::browser_bridge::google_download_url(url)
        || read_download_proxy(&(*APP).persistence_dir).map_or(true, |p| p.mode != 0)
    {
        return;
    }
    let key = (*APP).metadata_next_key;
    (*APP).metadata_next_key = key.checked_add(1).expect("metadata key exhausted");
    let mut request = crate::metadata_service::MetadataRequest::automatic(key, key, url);
    request.provided_filename = provided
        .filter(|name| {
            !crate::http_filename::is_provisional_filename(name)
                && crate::browser_bridge::valid_filename(name)
        })
        .map(str::to_owned);
    let job_id = (*APP).metadata_service.request(request);
    (*APP).metadata_pending.insert(
        h,
        ConfirmationMetadata {
            key,
            job_id,
            url: url.to_owned(),
            deadline: Instant::now() + CONFIRMATION_METADATA_WAIT,
        },
    );
    set_confirmation_wait(h, true);
}
fn confirmation_fallback(url: &str, provided: Option<&str>) -> String {
    provided
        .filter(|name| {
            !crate::http_filename::is_provisional_filename(name)
                && crate::browser_bridge::valid_filename(name)
        })
        .map(str::to_owned)
        .or_else(|| {
            suggested_http_filename(url).filter(|name| {
                !crate::http_filename::is_provisional_filename(name)
                    && crate::browser_bridge::valid_filename(name)
            })
        })
        .unwrap_or_else(|| {
            Path::new(&default_destination())
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        })
}
unsafe fn poll_confirmation_metadata() {
    if (*APP).closing {
        return;
    }
    for _ in 0..32 {
        let Some(result) = (*APP).metadata_service.poll() else {
            break;
        };
        let window = (*APP)
            .metadata_pending
            .iter()
            .find_map(|(&h, p)| (p.key == result.key).then_some(h));
        let Some(h) = window else {
            continue;
        };
        let url = get_text(item(h, 301));
        if !(*APP)
            .metadata_pending
            .get(&h)
            .is_some_and(|p| p.matches(&result, &url))
        {
            continue;
        }
        cancel_confirmation_metadata(h);
        if automatic_confirmation_destination(h) {
            if let Some(name) = result.outcome.filename() {
                update_named_destination(h, name);
            }
        }
    }
    let now = Instant::now();
    let expired: Vec<Hwnd> = (*APP)
        .metadata_pending
        .iter()
        .filter_map(|(&h, p)| (now >= p.deadline).then_some(h))
        .collect();
    for h in expired {
        cancel_confirmation_metadata(h);
    }
}
unsafe fn update_named_destination(h: Hwnd, name: &str) {
    if !automatic_confirmation_destination(h) || !crate::browser_bridge::valid_filename(name) {
        return;
    }
    let current = get_text(item(h, 306));
    let selected = SendMessageW(item(h, 303), 0x147, 0, 0).clamp(0, 6) as usize;
    let category = if (*APP).manual_category_selection.contains(&h) {
        selected
    } else {
        queues::classify(name)
    };
    let original_folder = Path::new(&current)
        .parent()
        .unwrap_or_else(|| Path::new(""))
        .to_path_buf();
    let preferred_folder = PathBuf::from(&(*APP).remembered_paths[category]);
    let folder = if available_folder(&preferred_folder) {
        preferred_folder
    } else {
        original_folder
    };
    if !available_folder(&folder) {
        return;
    }
    let mut reserved: Vec<PathBuf> = (*APP)
        .downloads
        .iter()
        .map(|d| PathBuf::from(&d.destination))
        .collect();
    reserved.extend(
        (*APP)
            .confirm_windows
            .iter()
            .copied()
            .filter(|&other| other != h)
            .map(|other| PathBuf::from(get_text(item(other, 306)))),
    );
    if let Some(candidate) = numbered_destination(&folder, name, &reserved) {
        let suggestion = candidate.to_string_lossy().into_owned();
        if selected != category {
            SendMessageW(item(h, 303), 0x14e, category, 0);
        }
        // Mark before the synchronous EN_CHANGE from SetWindowText.
        (*APP).suggested_destinations.insert(h, suggestion.clone());
        set_text(item(h, 306), &suggestion);
    }
}
fn numbered_destination(folder: &Path, name: &str, reserved: &[PathBuf]) -> Option<PathBuf> {
    let path = Path::new(name);
    let stem = path.file_stem()?.to_str()?;
    let ext = path.extension().and_then(|s| s.to_str());
    for n in 1..=10000 {
        let leaf = if n == 1 {
            name.to_owned()
        } else {
            format!(
                "{stem}_{n}{}",
                ext.map(|e| format!(".{e}")).unwrap_or_default()
            )
        };
        let candidate = folder.join(leaf);
        let taken = reserved.iter().any(|p| {
            p.to_string_lossy()
                .eq_ignore_ascii_case(&candidate.to_string_lossy())
        });
        if !taken
            && !candidate.exists()
            && !PathBuf::from(format!("{}.part", candidate.display())).exists()
        {
            return Some(candidate);
        }
    }
    None
}
#[cfg(test)]
mod filename_tests {
    use super::*;
    #[test]
    fn cancelled_main_row_shows_status_and_clears_transfer_cells() {
        let mut download = Download::demo();
        download.status = Status::Cancelled;
        download.total_known = true;
        download.total = 10_000;
        download.cancelled_bytes = 447;
        download.actual_rate = 8_192;
        download.last_rate = 8_192;
        download.last_remaining = 7_860;

        let (progress, remaining, rate) = cancelled_row_cells(&download, 0);

        assert_eq!(progress, tr(0, "cancelled"));
        assert_eq!(remaining, "");
        assert_eq!(rate, "");
    }

    #[test]
    fn progress_text_is_clamped_and_keeps_saved_progress_in_error_state() {
        let mut download = Download::demo();
        download.real = true;
        download.status = Status::Error;
        download.total_known = true;
        download.total = 100;
        download.parts = [0; 32];
        download.parts[0] = 150;
        // Item 07: error state never reads 100%, even past the byte count.
        assert_eq!(list_progress_value(&download, 0).as_deref(), Some("99,99%"));
    }

    #[test]
    fn removing_torrent_row_shows_stopping_state_instead_of_stale_percentage() {
        let mut download = Download::demo();
        download.real = true;
        download.url = "magnet:?xt=urn:btih:0123456789abcdef".into();
        download.status = Status::Stopping;
        download.total_known = true;
        download.total = 10_000;
        download.parts = [0; 32];
        download.parts[0] = 9_999;

        assert_eq!(list_progress_value(&download, 0), None);
    }

    #[test]
    fn global_limit_unit_uses_existing_localized_kbytes_label() {
        assert_eq!(tr(28, "KBytes/seg"), "KBytes/seg");
        assert_eq!(tr(0, "KBytes/seg"), "KB/s");
        let label =
            tr(28, "Limite global de velocidade (KiB/s):").replace("KiB/s", tr(28, "KBytes/seg"));
        assert!(!label.contains("KiB/s"));
    }

    #[test]
    fn metadata_reply_requires_current_job_url_and_deadline() {
        use crate::metadata_service::{MetadataOutcome, MetadataResult};
        let url = "https://example.org/download?id=1";
        let mut pending = ConfirmationMetadata {
            key: 41,
            job_id: 20,
            url: url.to_owned(),
            deadline: Instant::now() + std::time::Duration::from_secs(20),
        };
        let mut reply = MetadataResult {
            job_id: 20,
            key: 41,
            generation: 41,
            url: url.to_owned(),
            outcome: MetadataOutcome::SkippedManual,
        };
        assert!(pending.matches(&reply, url));
        assert!(!pending.matches(&reply, "https://example.org/download?id=2"));
        reply.job_id = 19;
        assert!(!pending.matches(&reply, url));
        reply.job_id = 20;
        reply.key = 40;
        assert!(!pending.matches(&reply, url));
        reply.key = 41;
        reply.generation = 40;
        assert!(!pending.matches(&reply, url));
        reply.generation = 41;
        pending.deadline = Instant::now();
        assert!(!pending.matches(&reply, url));
    }
    #[test]
    fn confirmation_fallback_ignores_browser_temporary_name() {
        assert_eq!(
            confirmation_fallback(
                "https://example.org/archive.zip",
                Some("Unconfirmed 123.crdownload")
            ),
            "archive.zip"
        );
        assert_eq!(
            confirmation_fallback("https://example.org/archive.zip", Some("file.pdf")),
            "file.pdf"
        );
        assert_eq!(
            confirmation_fallback("https://example.org/archive.zip", Some("../evil.exe")),
            "archive.zip"
        );
        assert!(confirmation_fallback("https://example.org/", None).ends_with(".bin"));
    }
    #[test]
    fn repeated_downloads_preserve_extensions_and_existing_files() {
        let dir = std::env::temp_dir().join(format!("fluxodm-names-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let base = dir.join("7z2606-x64.exe");
        std::fs::write(&base, b"original").unwrap();
        let two = numbered_destination(&dir, "7z2606-x64.exe", &[]).unwrap();
        assert_eq!(two.file_name().unwrap(), "7z2606-x64_2.exe");
        std::fs::write(&two, b"second").unwrap();
        let three = numbered_destination(&dir, "7z2606-x64.exe", &[]).unwrap();
        assert_eq!(three.file_name().unwrap(), "7z2606-x64_3.exe");
        let four = numbered_destination(&dir, "7z2606-x64.exe", &[three]).unwrap();
        assert_eq!(four.file_name().unwrap(), "7z2606-x64_4.exe");
        std::fs::write(dir.join("archive.zip.part"), b"active").unwrap();
        assert_eq!(
            numbered_destination(&dir, "archive.zip", &[])
                .unwrap()
                .file_name()
                .unwrap(),
            "archive_2.zip"
        );
        assert_eq!(std::fs::read(&base).unwrap(), b"original");
        assert_eq!(queues::classify("7z2606-x64_3.exe"), 4);
        assert_eq!(queues::classify("archive_2.zip"), 1);
        assert_eq!(queues::classify("Ubuntu.iso"), 0);
        assert_eq!(queues::classify("document.pdf"), 2);
        assert_eq!(queues::classify("song.mp3"), 3);
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn extracts_http_filename_without_query() {
        assert_eq!(
            suggested_http_filename("https://example.org/ubuntu%2026.iso?token=abc"),
            Some("ubuntu 26.iso".to_owned())
        );
        assert_eq!(
            suggested_http_filename("https://example.org/releases/Windows11.iso?t=123"),
            Some("Windows11.iso".to_owned())
        );
        assert_eq!(
            suggested_http_filename("http://example.org/path/a.zip#fragment"),
            Some("a.zip".to_owned())
        );
    }
    #[test]
    fn rejects_unsafe_filename_and_credentials() {
        for url in [
            "magnet:?xt=urn:btih:abc",
            "https://example.org/",
            "https://example.org/a%2Fb.iso",
            "https://example.org/CON.txt",
            "https://example.org/%2e%2e",
            "https://user@example.org/file.bin",
            "https://example.org/abc%00.pdf",
            "https://example.org/a%XY.txt",
        ] {
            assert!(suggested_http_filename(url).is_none(), "{url}");
        }
    }
}
unsafe fn valid_new_download(h: Hwnd, url: &str, path: &str) -> bool {
    let p = PathBuf::from(path);
    let mut part = p.as_os_str().to_os_string();
    part.push(".part");
    let error = if !(url.starts_with("https://") || url.starts_with("http://"))
        || url.chars().any(|c| c.is_control())
    {
        Some(ui_text(
            "Informe uma URL HTTP ou HTTPS válida. Use o botão Magnet para torrents.",
        ))
    } else if !p.is_absolute()
        || p.file_name().is_none()
        || !p.parent().is_some_and(available_folder)
    {
        Some(ui_text(
            "Use um caminho completo, com nome de arquivo, dentro de uma pasta existente.",
        ))
    } else if p.exists() || PathBuf::from(part).exists() {
        Some(ui_text("O destino ou seu .part já existe. Escolha outro nome; nenhum arquivo será sobrescrito."))
    } else {
        None
    };
    if let Some(error) = error {
        MessageBoxW(h, wide(error).as_ptr(), wide("FlowDM").as_ptr(), 0x30);
        false
    } else {
        true
    }
}
unsafe fn start_real(idx: usize) {
    if (*APP).closing {
        return;
    }
    let Some(d) = (&(*APP).downloads).get(idx).cloned() else {
        return;
    };
    if !d.real
        || torrent_source(&d.url)
        || matches!(
            d.status,
            Status::Running | Status::Stopping | Status::Complete
        )
    {
        return;
    }
    match (*APP).volume_quota.status() {
        Ok(status) if status.full => {
            set_text(
                item((*APP).main, 13),
                if active_language() == 28 {
                    "Cota de volume atingida. A tarefa aguarda a renovação da janela."
                } else {
                    "Volume quota reached. The task is waiting for the window to renew."
                },
            );
            return;
        }
        Ok(_) => {}
        Err(error) => {
            set_text(item((*APP).main, 13), &error.to_string());
            return;
        }
    }
    if !queue_slot_available(d.id) {
        // Asked to start now, denied only by the limit: promote
        // automatically when a slot frees, queue started or not.
        (*APP).waiting_for_slot.insert(d.id);
        let task = &mut (&mut (*APP).downloads)[idx];
        task.status = Status::Queued;
        task.pause_reason = PauseReason::Shutdown;
        task.error.clear();
        (*APP).persistence_dirty = true;
        set_text(
            item((*APP).main, 13),
            ui_text("Limite de downloads simultâneos atingido. A tarefa aguarda uma vaga na fila."),
        );
        return;
    }
    (*APP).waiting_for_slot.remove(&d.id);
    let proxy = match read_download_proxy(&(*APP).persistence_dir) {
        Ok(proxy) => proxy,
        Err(_) => {
            MessageBoxW(
                (*APP).main,
                wide("Não foi possível ler a configuração do proxy. Download não iniciado.")
                    .as_ptr(),
                wide("FlowDM").as_ptr(),
                0x30,
            );
            return;
        }
    };
    let site_credentials = match read_site_credentials(&(*APP).persistence_dir) {
        Ok(values) => values,
        Err(_) => {
            MessageBoxW(
                (*APP).main,
                wide("Não foi possível ler as credenciais protegidas. Download não iniciado.")
                    .as_ptr(),
                wide("FlowDM").as_ptr(),
                0x30,
            );
            return;
        }
    };
    let options = crate::transport::HttpRequestOptions {
        reference: d.reference.clone(),
        username: d.http_username.clone(),
        password: d.http_password.clone(),
        browser_headers: d.browser_headers.clone(),
        proxy,
        site_credentials,
    };
    if let Err(error) = options.validate(&d.url) {
        let task = &mut (&mut (*APP).downloads)[idx];
        task.status = Status::Error;
        task.error = error.to_string();
        (*APP).persistence_dirty = true;
        MessageBoxW(
            (*APP).main,
            wide(&error.to_string()).as_ptr(),
            wide("FlowDM").as_ptr(),
            0x30,
        );
        open_download_properties((&(*APP).downloads)[idx].clone());
        return;
    }
    let timestamp = transfer_local_timestamp();
    let task = &mut (&mut (*APP).downloads)[idx];
    task.last_attempt_at = timestamp.clone();
    (*APP).persistence_dirty = true;
    if let Err(e) = prepare_download_parent(std::path::Path::new(&d.destination)) {
        let task = &mut (&mut (*APP).downloads)[idx];
        task.status = Status::Error;
        task.error = e.to_string();
        (*APP).persistence_dirty = true;
        return;
    }
    let prospective_count = active_transfer_count() + 1;
    let initial_rate = effective_rate_ratio(d.limit, global_rate(), prospective_count);
    let job = (*APP).jobs.entry(d.id).or_insert_with(|| RealJob {
        worker: None,
        state: None,
        rate_epoch: Instant::now(),
        rate_window: RateWindow::default(),
    });
    if job.worker.is_some() {
        return;
    }
    let saved_state = job.state.take();
    let destination = PathBuf::from(&d.destination);
    let temporary_directory = temporary_folder_path(&(*APP).persistence_dir);
    let temporary_partial =
        crate::transport::temporary_part_path_public(&destination, &temporary_directory);
    // Clear the previous pause before starting: a new worker may exhaust the quota immediately.
    let _ = (*APP).volume_quota.clear_paused(d.id);
    (*APP).quota_paused.remove(&d.id);
    let worker = if let Some(state) = saved_state {
        if state.bytes > 0
            && state.total != Some(state.bytes)
            && (state.validator.is_none() || state.total.is_none())
        {
            (*APP).jobs.get_mut(&d.id).unwrap().state = Some(state);
            let error=ui_text("O servidor não forneceu ETag forte e tamanho para retomada segura. Parcial preservado; crie outro download com novo destino.");
            let item = &mut (&mut (*APP).downloads)[idx];
            item.status = Status::Error;
            item.error = error.into();
            MessageBoxW(
                (*APP).main,
                wide(error).as_ptr(),
                wide(ui_text("Retomada indisponível")).as_ptr(),
                0x30,
            );
            return;
        }
        sync_all_real_limits_for_count(prospective_count);
        Ok(Worker::resume_with_quota_and_save_options(
            d.url.clone(),
            state,
            (*APP).use_server_creation_date,
            d.connections,
            options,
            initial_rate,
            (*APP).volume_quota.clone(),
            d.id,
            d.status != Status::Queued,
        ))
    } else if crate::transport::part_path_public(&destination).exists()
        || temporary_partial.exists()
    {
        Err(std::io::Error::new(
            std::io::ErrorKind::AlreadyExists,
            ui_text("Existe parcial sem metadados válidos. Escolha outro destino para não sobrescrevê-lo."),
        ))
    } else {
        sync_all_real_limits_for_count(prospective_count);
        Worker::start_with_quota_and_save_options(
            d.url.clone(),
            &destination,
            &temporary_directory,
            (*APP).use_server_creation_date,
            d.connections,
            options,
            initial_rate,
            (*APP).volume_quota.clone(),
            d.id,
            d.status != Status::Queued,
        )
    };
    match worker {
        Ok(worker) => {
            let job = (*APP).jobs.get_mut(&d.id).unwrap();
            job.rate_epoch = Instant::now();
            job.rate_window.reset();
            job.worker = Some(worker);
            let item = &mut (&mut (*APP).downloads)[idx];
            item.status = Status::Running;
            item.pause_reason = PauseReason::Shutdown;
            if d.status == Status::Cancelled {
                item.cancelled_bytes = 0;
                item.last_rate = 0;
                item.last_remaining = 0;
            }
            if item.started_at.is_empty() {
                item.started_at = timestamp;
            }
            item.set_resume_capability(None);
            item.error.clear();
            item.actual_rate = 0;
            item.last_rate = 0;
            item.last_remaining = 0;
            (*APP).persistence_dirty = true;
        }
        Err(e) => {
            let item = &mut (&mut (*APP).downloads)[idx];
            item.status = Status::Error;
            item.error = e.to_string();
            item.actual_rate = 0;
            item.last_rate = 0;
            item.last_remaining = 0;
            (*APP).persistence_dirty = true;
            MessageBoxW(
                (*APP).main,
                wide(&ui_format(
                    "Não foi possível iniciar: {e}",
                    &[format!("{}", e)],
                ))
                .as_ptr(),
                wide("FlowDM").as_ptr(),
                0x30,
            );
        }
    }
    sync_all_real_limits();
}
unsafe fn stop_real(idx: usize, cancel: bool) {
    if let Some(d) = (&(*APP).downloads).get(idx) {
        (*APP).requeue_after_stop.remove(&d.id);
        (*APP).waiting_for_slot.remove(&d.id);
    }
    stop_real_with_reason(idx, cancel, PauseReason::Manual);
}
unsafe fn stop_real_with_reason(idx: usize, cancel: bool, reason: PauseReason) {
    let Some(d) = (&mut (*APP).downloads).get_mut(idx) else {
        return;
    };
    if torrent_source(&d.url) {
        if cancel {
            torrent_remove_id(d.id);
        } else {
            torrent_pause_id_with_reason(d.id, reason);
        }
        return;
    }
    let was_quota_paused =
        d.pause_reason == PauseReason::Quota || (*APP).quota_paused.contains(&d.id);
    if !matches!(d.status, Status::Complete | Status::Cancelled) {
        d.pause_reason = reason;
    }
    if was_quota_paused {
        (*APP).quota_paused.remove(&d.id);
        let result = if reason == PauseReason::Manual {
            record_manual_pause(d, &(*APP).volume_quota)
        } else {
            (*APP).volume_quota.clear_paused(d.id)
        };
        if let Err(error) = result {
            (*APP).settings_error = Some(error.to_string());
        }
    }
    if let Some(worker) = (*APP).jobs.get(&d.id).and_then(|j| j.worker.as_ref()) {
        if d.status == Status::Running {
            d.last_attempt_at = transfer_local_timestamp();
        }
        d.actual_rate = 0;
        d.last_rate = 0;
        d.last_remaining = 0;
        if cancel {
            worker.control.cancel();
        } else {
            worker.control.pause();
        }
        d.status = Status::Stopping;
        (*APP).persistence_dirty = true;
    } else if !matches!(d.status, Status::Complete | Status::Cancelled) {
        if cancel {
            if crate::transport::part_path_public(Path::new(&d.destination)).exists()
                && !(*APP)
                    .jobs
                    .get(&d.id)
                    .is_some_and(|job| job.state.is_some())
            {
                MessageBoxW(
                    (*APP).main,
                    wide(ui_text(
                        "O arquivo parcial não pôde ser validado e foi preservado.",
                    ))
                    .as_ptr(),
                    wide("FlowDM").as_ptr(),
                    0x30,
                );
                return;
            }
            if let Some(state) = (*APP).jobs.get_mut(&d.id).and_then(|j| j.state.as_mut()) {
                if let Err(e) = state.discard_partial() {
                    d.error = e.to_string();
                    d.status = Status::Error;
                    return;
                }
            }
            if let Some(job) = (*APP).jobs.get_mut(&d.id) {
                job.state = None;
            }
            d.cancelled_bytes = d.downloaded();
            d.last_attempt_at = transfer_local_timestamp();
            d.parts = [0; 32];
            d.segment_lengths = [0; 32];
            d.last_rate = 0;
            d.last_remaining = 0;
            d.actual_rate = 0;
            d.set_resume_capability(None);
        }
        d.status = if cancel {
            Status::Cancelled
        } else {
            Status::Paused
        };
        (*APP).persistence_dirty = true;
    }
    sync_all_real_limits();
    if was_quota_paused && reason == PauseReason::Manual {
        if let Err(error) = save_persisted_downloads() {
            (*APP).settings_error = Some(error.to_string());
        }
    }
}
fn effective_rate_ratio(own: Option<u64>, global: Option<u64>, active: u64) -> (u64, u64) {
    let active = active.max(1);
    match (own.filter(|&n| n > 0), global.filter(|&n| n > 0)) {
        (Some(own), Some(global)) if u128::from(own) * u128::from(active) <= u128::from(global) => {
            (own, 1)
        }
        (_, Some(global)) => (global, active),
        (Some(own), None) => (own, 1),
        (None, None) => (0, 1),
    }
}
unsafe fn global_rate() -> Option<u64> {
    (*APP)
        .speed_limiter_enabled
        .then_some((*APP).speed_limit_kib * 1024)
}
/// Transfers sharing the global speed limiter: HTTP and torrents alike.
unsafe fn active_transfer_count() -> u64 {
    (*APP)
        .downloads
        .iter()
        .filter(|d| d.real && matches!(d.status, Status::Running | Status::Stopping))
        .count() as u64
}
unsafe fn sync_real_limit(idx: usize) {
    if let Some(d) = (&(*APP).downloads).get(idx) {
        if let Some(w) = (*APP).jobs.get(&d.id).and_then(|j| j.worker.as_ref()) {
            let (n, denominator) =
                effective_rate_ratio(d.limit, global_rate(), active_transfer_count());
            w.control.set_rate_limit_ratio(n, denominator);
        }
    }
}
unsafe fn sync_all_real_limits_for_count(count: u64) {
    for d in (*APP).downloads.iter().filter(|d| {
        d.real && !torrent_source(&d.url) && matches!(d.status, Status::Running | Status::Stopping)
    }) {
        if let Some(worker) = (*APP).jobs.get(&d.id).and_then(|job| job.worker.as_ref()) {
            let (n, denominator) = effective_rate_ratio(d.limit, global_rate(), count);
            worker.control.set_rate_limit_ratio(n, denominator);
        }
    }
    // Torrents share the same global download cap: each running torrent
    // gets the lower of its own limit and its equal share of the global
    // limiter. Upload keeps only the per-task limit.
    for d in (*APP).downloads.iter().filter(|d| {
        d.real && torrent_source(&d.url) && matches!(d.status, Status::Running | Status::Stopping)
    }) {
        if let Some(job) = (*APP).torrent_jobs.get(&d.id) {
            if let Some(worker) = &job.worker {
                let down = crate::torrent::effective_down_bps(job.down, global_rate(), count);
                worker.send(crate::torrent::Command::Limits { down, up: job.up });
            }
        }
    }
}
unsafe fn sync_all_real_limits() {
    sync_all_real_limits_for_count(active_transfer_count());
}
unsafe fn poll_real() {
    let ids: Vec<u64> = (*APP).jobs.keys().copied().collect();
    let mut errors = Vec::new();
    for id in ids {
        let Some(idx) = (*APP).downloads.iter().position(|d| d.id == id) else {
            continue;
        };
        let job = (*APP).jobs.get_mut(&id).unwrap();
        let mut finished = false;
        if let Some(worker) = job.worker.as_mut() {
            let mut disconnected = false;
            loop {
                let event = match worker.events.try_recv() {
                    Ok(event) => event,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                    Err(_) => break,
                };
                let d = &mut (&mut (*APP).downloads)[idx];
                match event {
                    Event::RateWindowReset => {
                        job.rate_window.reset();
                        job.rate_epoch = Instant::now();
                        d.actual_rate = 0;
                        d.last_rate = 0;
                        d.last_remaining = 0;
                    }
                    Event::Snapshot {
                        total,
                        segments,
                        segment_lengths,
                        ..
                    } => {
                        d.set_resume_capability(worker.control.resume_capability());
                        d.parts = segments;
                        d.segment_lengths = segment_lengths;
                        d.total = total.unwrap_or(0);
                        d.total_known = total.is_some();
                    }
                    Event::Finished { result, state } => {
                        finished = true;
                        if d.status == Status::Running {
                            d.last_attempt_at = transfer_local_timestamp();
                        }
                        d.actual_rate = 0;
                        d.last_rate = 0;
                        d.last_remaining = 0;
                        match result {
                            Ok(outcome) => {
                                if outcome == TransferOutcome::Cancelled {
                                    d.cancelled_bytes = d.downloaded();
                                    d.parts = [0; 32];
                                    d.segment_lengths = [0; 32];
                                } else {
                                    (d.parts, d.segment_lengths) = state.segment_snapshot();
                                    d.total = state.total.unwrap_or(state.bytes);
                                    d.total_known = state.total.is_some()
                                        || outcome == TransferOutcome::Completed;
                                }
                                d.set_resume_capability(if outcome == TransferOutcome::Cancelled {
                                    None
                                } else {
                                    worker.control.resume_capability()
                                });
                                let manual_stop = d.status == Status::Stopping
                                    && d.pause_reason == PauseReason::Manual;
                                d.status = match outcome {
                                    TransferOutcome::Completed => {
                                        play_sound_event(0);
                                        Status::Complete
                                    }
                                    TransferOutcome::Paused => Status::Paused,
                                    TransferOutcome::QuotaPaused => Status::Paused,
                                    TransferOutcome::Cancelled => Status::Cancelled,
                                };
                                if outcome == TransferOutcome::QuotaPaused && !manual_stop {
                                    d.pause_reason = PauseReason::Quota;
                                    (*APP).quota_paused.insert(id);
                                } else {
                                    if outcome != TransferOutcome::Paused {
                                        d.pause_reason = PauseReason::Manual;
                                    }
                                    (*APP).quota_paused.remove(&id);
                                    let _ = (*APP).volume_quota.clear_paused(id);
                                }
                                if outcome == TransferOutcome::Cancelled {
                                    d.last_rate = 0;
                                }
                                job.state = if outcome == TransferOutcome::Cancelled {
                                    None
                                } else {
                                    Some(state)
                                };
                                (*APP).persistence_dirty = true;
                            }
                            Err(e) => {
                                play_sound_event(1);
                                (d.parts, d.segment_lengths) = state.segment_snapshot();
                                d.total = state.total.unwrap_or(0);
                                d.total_known = state.total.is_some();
                                d.set_resume_capability(worker.control.resume_capability());
                                job.state = Some(state);
                                d.status = Status::Error;
                                d.pause_reason = PauseReason::Manual;
                                d.error = ui_format(
                                    "{e} O parcial foi preservado, se criado.",
                                    &[format!("{}", e)],
                                );
                                errors.push(d.error.clone());
                                (*APP).persistence_dirty = true;
                            }
                        }
                    }
                }
            }
            if !finished && (&(*APP).downloads)[idx].status == Status::Running {
                let d = &mut (&mut (*APP).downloads)[idx];
                d.actual_rate = job
                    .rate_window
                    .sample(job.rate_epoch.elapsed(), d.downloaded());
            }
            if finished {
                if (*APP).requeue_after_stop.remove(&id)
                    && (&(*APP).downloads)[idx].status == Status::Paused
                {
                    (&mut (*APP).downloads)[idx].status = Status::Queued;
                    (*APP).persistence_dirty = true;
                }
            }
            if worker.is_finished() && (finished || disconnected) {
                let join = worker.join();
                if join.is_err()
                    || (!finished
                        && matches!(
                            (&(*APP).downloads)[idx].status,
                            Status::Running | Status::Stopping
                        ))
                {
                    let d = &mut (&mut (*APP).downloads)[idx];
                    d.status = Status::Error;
                    d.error =
                        ui_text("A tarefa foi encerrada inesperadamente; parcial preservado.")
                            .into();
                    errors.push(d.error.clone());
                }
                job.worker = None;
                (*APP).persistence_dirty = true;
            }
        }
    }
    sync_all_real_limits();
    let replacements: Vec<(u64, String, String, Status)> = (*APP)
        .replacement_targets
        .iter()
        .filter_map(|(id, target)| {
            let d = (*APP).downloads.iter().find(|d| d.id == *id)?;
            Some((*id, d.destination.clone(), target.clone(), d.status))
        })
        .collect();
    for (id, source, target, status) in replacements {
        if status == Status::Complete && !(*APP).replacement_failures.contains(&id) {
            match publish_replacement(Path::new(&source), Path::new(&target)) {
                Ok(()) => {
                    if let Some(d) = (*APP).downloads.iter_mut().find(|d| d.id == id) {
                        d.destination = target;
                    }
                    (*APP).replacement_targets.remove(&id);
                    (*APP).replacement_failures.remove(&id);
                    let _ = persist_replacement_targets();
                    (*APP).persistence_dirty = true;
                }
                Err(error) => {
                    (*APP).replacement_failures.insert(id);
                    errors.push(format!("Download finished, but safe replacement failed: {error}. The previous file remains intact; the new file is preserved at {source}."));
                }
            }
        }
    }
    finish_pending_delete();
    for error in errors {
        if !(*APP).closing {
            MessageBoxW(
                (*APP).main,
                wide(&error).as_ptr(),
                wide(ui_text("Falha no download")).as_ptr(),
                0x30,
            );
        }
    }
    match (*APP).volume_quota.claim_warning() {
        Ok(true) => notify_volume_quota(),
        Ok(false) => {}
        Err(error) => set_text(item((*APP).main, 13), &error.to_string()),
    }
}
unsafe fn request_shutdown() {
    save_main_window();
    (*APP).closing = true;
    (*APP).metadata_service.shutdown();
    (*APP).metadata_pending.clear();
    for (id, job) in &(*APP).torrent_jobs {
        if let Some(worker) = &job.worker {
            worker.stop();
        }
        // Running/queued torrents resume via their queue on next launch,
        // like HTTP tasks paused by shutdown.
        if let Some(idx) = torrent_index(*id) {
            let d = &mut (&mut (*APP).downloads)[idx];
            if matches!(d.status, Status::Running | Status::Queued) && torrent_can_dispatch(d) {
                d.pause_reason = PauseReason::Shutdown;
            }
        }
    }
    (*APP).torrent_dirty = true;
    for i in 0..(*APP).downloads.len() {
        if (&(*APP).downloads)[i].status == Status::Running
            && !torrent_source(&(&(*APP).downloads)[i].url)
        {
            stop_real_with_reason(i, false, PauseReason::Shutdown);
        }
    }
    (*APP).persistence_dirty = true;
    set_text(
        (*APP).main,
        ui_text("FlowDM — encerrando transferências..."),
    );
    set_text(
        item((*APP).main, 13),
        ui_text("Aguardando operações de rede terminarem; arquivos parciais serão preservados."),
    );
    if (*APP).jobs.values().all(|j| j.worker.is_none())
        && (*APP).torrent_jobs.values().all(|j| j.worker.is_none())
    {
        finish_persisted_shutdown((*APP).main);
    }
}

fn startup_argument(name: &str) -> Option<String> {
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        if arg == name {
            return args.next().map(|s| s.to_string_lossy().into_owned());
        }
    }
    None
}

#[cfg(test)]
mod startup_tests {
    use super::*;
    use std::ffi::OsString;
    use std::path::Path;

    #[test]
    fn startup_run_command_is_quoted_and_matches_only_the_current_executable() {
        let current = Path::new(r"C:\Users\Andre LL\FlowDM\fluxodm.exe");
        let current_command = r#""C:\Users\Andre LL\FlowDM\fluxodm.exe" --tray"#;
        let stale_command = r#""C:\Old FlowDM\fluxodm.exe" --tray"#;
        assert_eq!(startup_command_for(current), current_command);
        assert!(startup_command_is_enabled(current_command, current));
        assert!(!startup_command_is_enabled(stale_command, current));
        assert!(!startup_command_is_enabled(
            r#""C:\Users\Andre LL\FlowDM\fluxodm.exe""#,
            current,
        ));
        assert!(!startup_command_targets_exe("malformed command", current));
        assert!(startup_command_is_enabled(
            r#""c:/users/andre ll/flowdm/FLUXODM.EXE" --tray"#,
            current,
        ));
    }

    #[test]
    fn startup_flag_is_standalone_and_not_consumed_as_another_argument_value() {
        let args = ["fluxodm.exe", "--tray"].map(OsString::from);
        assert!(startup_flag_present(args, "--tray"));

        let args = ["fluxodm.exe", "--url", "--tray"].map(OsString::from);
        assert!(!startup_flag_present(args, "--tray"));

        let args = ["fluxodm.exe", "--url", "https://example.test/a", "--tray"].map(OsString::from);
        assert!(startup_flag_present(args, "--tray"));
    }
}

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

unsafe fn refresh_category_combo(owner: Hwnd, id: i32) {
    if owner.is_null() {
        return;
    }
    let combo = item(owner, id);
    let selection = SendMessageW(combo, 0x147, 0, 0);
    SendMessageW(combo, 0x14b, 0, 0);
    for i in 0..CATS.len() {
        SendMessageW(combo, 0x143, 0, wide(category_text(i)).as_ptr() as isize);
    }
    if selection >= 0 {
        SendMessageW(combo, 0x14e, selection as usize, 0);
    }
}
fn localized_queue_name(language: u8, name: &str) -> &str {
    match name {
        "Principal" => tr(language, "main_queue_name"),
        "Sincronização" => tr(language, "sync_queue_name"),
        other => other,
    }
}
unsafe fn refresh_queue_combo(owner: Hwnd, id: i32) {
    if owner.is_null() {
        return;
    }
    let combo = item(owner, id);
    let selected = SendMessageW(combo, 0x147, 0, 0);
    SendMessageW(combo, 0x14b, 0, 0);
    for queue in &(*APP).queue_plan.queues {
        SendMessageW(
            combo,
            0x143,
            0,
            wide(localized_queue_name(active_language(), &queue.name)).as_ptr() as isize,
        );
    }
    if selected >= 0 {
        SendMessageW(combo, 0x14e, selected as usize, 0);
    }
}
unsafe fn refresh_localized_dialogs() {
    for &confirm in &(*APP).confirm_windows {
        refresh_queue_combo(confirm, 315);
    }
    refresh_queue_combo((*APP).scheduler, 632);
    for &confirm in &(*APP).confirm_windows {
        refresh_category_combo(confirm, 303);
    }
    refresh_category_combo((*APP).scheduler, 623);
    if !(*APP).options.is_null() {
        let combo = item((*APP).options, 531);
        let selection = SendMessageW(combo, 0x147, 0, 0);
        SendMessageW(combo, 0x14b, 0, 0);
        for count in crate::transport::HTTP_CONNECTION_CHOICES {
            let text = if count == 1 {
                ui_text("1 conexão").to_owned()
            } else {
                ui_format("{count} conexões", &[count.to_string()])
            };
            SendMessageW(combo, 0x143, 0, wide(&text).as_ptr() as isize);
        }
        if selection >= 0 {
            SendMessageW(combo, 0x14e, selection as usize, 0);
        }
    }
    if !(*APP).columns_window.is_null() {
        columns_dialog_refresh((*APP).columns_window);
    }
    if !(*APP).scheduler.is_null() {
        let selected = (*APP).scheduler_selected;
        let task_index = SendMessageW(item((*APP).scheduler, 626), 0x100c, usize::MAX, 2);
        let task = (*APP)
            .queue_plan
            .get(selected)
            .and_then(|q| q.order.get(task_index as usize))
            .copied();
        queue_ui_list(selected, task);
    }
    if !(*APP).torrent_window.is_null() {
        torrent_render_view();
    }
    if !(*APP).progress.is_null() {
        update_progress();
    }
    if !(*APP).complete.is_null() {
        if let Some(id) = (*APP).complete_download_id {
            if let Some(d) = (*APP).downloads.iter().find(|d| d.id == id) {
                set_text(
                    item((*APP).complete, 400),
                    &ui_format(
                        "Download completo\r\nBaixado {} ({} Bytes)",
                        &[size(d.total), d.total.to_string()],
                    ),
                );
            }
        }
    }
}

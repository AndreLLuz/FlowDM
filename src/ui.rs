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
#[link(name = "comdlg32")]
extern "system" {
    #[link_name = "ChooseFontW"]
    fn choose_font_dialog_native(data: *mut ChooseFontW) -> i32;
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
        0 => tr(unsafe { (*APP).language }, "all_downloads"),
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
struct App {
    main: Hwnd,
    progress: Hwnd,
    delete_window: Hwnd,
    delete_target: Option<u64>,
    pending_delete: Option<(u64, bool)>,
    confirm: Hwnd,
    confirm_windows: Vec<Hwnd>,
    suggested_destinations: HashMap<Hwnd, String>,
    auto_capture_windows: HashSet<Hwnd>,
    cancel_warning: Hwnd,
    cancel_warning_parent: Hwnd,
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
    scheduler: Hwnd,
    torrent_window: Hwnd,
    torrent_jobs: HashMap<u64, TorrentJob>,
    torrent_focus: Option<u64>,
    torrent_displayed_id: Option<u64>,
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
    categories_visible: bool,
    toolbar_large: bool,
    tray_style: u8,
    tray_icon: Handle,
    tray_added: bool,
    startup_enabled: bool,
    exit_requested: bool,
    find_window: Hwnd,
    speed_window: Hwnd,
    columns_window: Hwnd,
    columns_checks: Vec<Hwnd>,
    columns_order: Vec<usize>,
    columns_visible: [bool; 12],
    columns_widths: [i32; 12],
    columns_selected: usize,
    search_term: String,
    speed_limiter_enabled: bool,
    speed_limit_kib: u64,
    visible: Vec<usize>,
    category: isize,
    split: i32,
    dragging: bool,
    tab: usize,
    details: bool,
    shine: u32,
    show_complete: bool,
    default_connections: u8,
    settings_blocked: bool,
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
    queue_plan: QueuePlan,
    queue_dirty: bool,
    queue_blocked: bool,
    queue_error: Option<String>,
    scheduler_selected: u64,
    scheduler_category: usize,
    requeue_after_stop: HashSet<u64>,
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
    for id in 100..=112 {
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
        Status::Complete => tr((*APP).language, "complete").into(),
        Status::Cancelled => tr((*APP).language, "cancelled").into(),
        Status::Stopping => {
            if (*APP).language == 0 {
                ui_text("Waiting for operation to finish...").into()
            } else {
                ui_text("Aguardando término da operação...").into()
            }
        }
        Status::Error => {
            if (*APP).language == 0 {
                ui_text("Error — open details").into()
            } else {
                ui_text("Erro — abrir detalhes").into()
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
    ShowWindow(item(h, id), if v { 5 } else { 0 });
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
        }
    }
    if let Some(f) = previous {
        DeleteObject(f);
    }
}
unsafe fn apply_font_preferences() {
    for h in [
        (*APP).main,
        (*APP).progress,
        (*APP).confirm,
        (*APP).complete,
        (*APP).options,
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
            wide("Flux Download Manager").as_ptr(),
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
            wide("Flux Download Manager").as_ptr(),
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
    let handle = CreateWindowExW(
        0,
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
        InvalidateRect(h, null(), 1);
    }
    for l in [(*APP).list, (*APP).connections] {
        if l.is_null() {
            continue;
        }
        SendMessageW(l, 0x1001, 0, bg as isize);
        SendMessageW(l, 0x1026, 0, bg as isize);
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
const RESTORE_INSTANCE_MESSAGE: u32 = 0x8003;
const TRAY_UID: u32 = 1;
unsafe fn tray_data() -> NotifyIconDataW {
    let mut data: NotifyIconDataW = zeroed();
    data.cb_size = size_of::<NotifyIconDataW>() as u32;
    data.hwnd = (*APP).main;
    data.id = TRAY_UID;
    data.flags = 0x1 | 0x2 | 0x4; // message, icon, tooltip
    data.callback_message = TRAY_CALLBACK_MESSAGE;
    data.icon = (*APP).tray_icon;
    let tip = wide("FluxoDM — Gerenciador de downloads");
    let n = tip.len().min(data.tip.len());
    data.tip[..n].copy_from_slice(&tip[..n]);
    data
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
fn startup_is_enabled() -> bool {
    std::process::Command::new("reg.exe")
        .args([
            "query",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
            "/v",
            "FluxoDM",
        ])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}
fn set_startup_enabled(enabled: bool) -> std::io::Result<()> {
    let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
    if enabled {
        let exe = std::env::current_exe()?;
        let value = format!("\"{}\" --tray", exe.to_string_lossy());
        let output = std::process::Command::new("reg.exe")
            .args([
                "add", key, "/v", "FluxoDM", "/t", "REG_SZ", "/d", &value, "/f",
            ])
            .output()?;
        if output.status.success() {
            Ok(())
        } else {
            Err(std::io::Error::other(
                String::from_utf8_lossy(&output.stderr).to_string(),
            ))
        }
    } else {
        let output = std::process::Command::new("reg.exe")
            .args(["delete", key, "/v", "FluxoDM", "/f"])
            .output()?;
        if output.status.success() {
            Ok(())
        } else if String::from_utf8_lossy(&output.stderr)
            .to_lowercase()
            .contains("unable to find")
        {
            Ok(())
        } else {
            Err(std::io::Error::other(
                String::from_utf8_lossy(&output.stderr).to_string(),
            ))
        }
    }
}
unsafe fn tray_remove() {
    if (*APP).tray_added {
        let mut data = tray_data();
        Shell_NotifyIconW(2, &mut data);
        (*APP).tray_added = false;
    }
}
unsafe fn tray_apply_style() {
    tray_remove();
    (*APP).tray_icon = match (*APP).tray_style {
        1 => LoadIconW(GetModuleHandleW(null()), 1usize as *const u16),
        2 => LoadIconW(GetModuleHandleW(null()), 2usize as *const u16),
        _ => null_mut(),
    };
    if (*APP).tray_style == 0 || (*APP).tray_icon.is_null() {
        return;
    }
    let mut data = tray_data();
    if Shell_NotifyIconW(0, &mut data) != 0 {
        (*APP).tray_added = true;
    }
}
unsafe fn tray_show_main() {
    ShowWindow((*APP).main, 9);
    present_window((*APP).main);
}
/// Traz uma janela do FluxoDM para frente mesmo quando o navegador esta em foco.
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

    // Tarefas: estrutura inspirada no IDM, mantendo os recursos próprios do FluxoDM.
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
            // Preferência própria do FluxoDM, posicionada após o ícone da bandeja.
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
            menu_add(sub, tr((*APP).language, "stop_all"), 171, 0);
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
                help_text((*APP).language, "Apoie o FluxoDM...", "Support FluxoDM..."),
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
        wide(concat!(
            "Flux Download Manager v",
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
unsafe fn apply_toolbar_size() {
    let h = (*APP).main;
    if h.is_null() {
        return;
    }
    let (width, height) = if (*APP).toolbar_large {
        (80, 66)
    } else {
        (64, 52)
    };
    for i in 0..11 {
        let slot = if i == 0 { 0 } else { i + 1 };
        let b = item(h, 100 + i);
        if !b.is_null() {
            let x = 8 + slot * 82;
            SetWindowPos(
                b,
                null_mut(),
                sc(h, x),
                sc(h, 4),
                sc(h, width),
                sc(h, height),
                0x4,
            );
        }
    }
    for (id, slot) in [(111, 12), (112, 13)] {
        let github = item(h, id);
        if !github.is_null() {
            let x = 8 + slot * 82;
            SetWindowPos(
                github,
                null_mut(),
                sc(h, x),
                sc(h, 4),
                sc(h, width),
                sc(h, height),
                0x4,
            );
        }
    }
    let b = item(h, 150);
    if !b.is_null() {
        let x = 90;
        SetWindowPos(
            b,
            null_mut(),
            sc(h, x),
            sc(h, 4),
            sc(h, width),
            sc(h, height),
            0x4,
        );
    }
}
unsafe fn list_create(h: Hwnd, id: i32, r: [i32; 4], heads: &[&str], widths: &[i32]) -> Hwnd {
    let l = ctrl(
        h,
        "SysListView32",
        "",
        id,
        0x00800000 | TABSTOP | 1 | 4 | 8,
        r,
    );
    SendMessageW(l, 0x1036, 0, 0x10020);
    SetWindowSubclass(l, Some(list_subclass), 1, 0);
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
        col.mask = 1;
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
unsafe fn columns_dialog_refresh(h: Hwnd) {
    for (row, id) in (*APP).columns_order.clone().iter().enumerate() {
        let check = (&(*APP).columns_checks)[*id];
        SetWindowTextW(
            check,
            wide(&format!(
                "{}{}",
                if *id == (*APP).columns_selected {
                    "› "
                } else {
                    ""
                },
                headings()[*id]
            ))
            .as_ptr(),
        );
        MoveWindow(
            check,
            sc(h, 24),
            sc(h, 137 + row as i32 * 27),
            sc(h, 440),
            sc(h, 25),
            1,
        );
        SendMessageW(check, 0xf1, (*APP).columns_visible[*id] as usize, 0);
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
    if !(*APP).columns_window.is_null() {
        ShowWindow((*APP).columns_window, 5);
        SetForegroundWindow((*APP).columns_window);
        return;
    }
    let h = window(ui_text("Colunas"), 740, 590, (*APP).main, false);
    (*APP).columns_window = h;
    (*APP).columns_checks.clear();
    (*APP).columns_selected = 0;
    label(h, ui_text("Selecione as colunas que você gostaria de deixar visíveis. Utilize os botões mover para cima e mover para baixo para organizar as colunas."), 921, [22, 18, 690, 92]);
    for (id, title) in headings().iter().enumerate() {
        checkbox(
            h,
            title,
            900 + id as i32,
            [24, 137 + id as i32 * 27, 440, 25],
        );
        let check = item(h, 900 + id as i32);
        SendMessageW(check, 0xf1, (*APP).columns_visible[id] as usize, 0);
        (*APP).columns_checks.push(check);
    }
    button(h, ui_text("Mover para cima"), 912, [500, 135, 205, 42]);
    button(h, ui_text("Mover para baixo"), 913, [500, 187, 205, 42]);
    button(h, ui_text("Mostrar"), 914, [500, 239, 205, 42]);
    button(h, ui_text("Ocultar"), 915, [500, 291, 205, 42]);
    button(h, ui_text("Restaurar"), 916, [500, 355, 205, 42]);
    label(
        h,
        ui_text("A coluna selecionada deve ter"),
        922,
        [24, 490, 250, 28],
    );
    edit(
        h,
        &(*APP).columns_widths[0].to_string(),
        917,
        [282, 486, 76, 32],
    );
    label(h, ui_text("pixels de largura"), 923, [366, 490, 150, 28]);
    label(h, "", 920, [24, 464, 460, 24]);
    button(h, "OK", 918, [390, 535, 145, 36]);
    button(h, ui_text("Cancelar"), 919, [555, 535, 145, 36]);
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
        900..=911 => {
            columns_commit_width(h);
            let col = (id - 900) as usize;
            (*APP).columns_selected = col;
            let requested = check(h, id);
            if !requested && (*APP).columns_visible.iter().filter(|v| **v).count() == 1 {
                MessageBoxW(
                    h,
                    wide(ui_text("Mantenha pelo menos uma coluna visível.")).as_ptr(),
                    wide("FluxoDM").as_ptr(),
                    0x30,
                );
            } else {
                (*APP).columns_visible[col] = requested;
            }
            columns_dialog_refresh(h);
        }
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
            columns_dialog_refresh(h);
        }
        914 | 915 => {
            if id == 915 && (*APP).columns_visible.iter().filter(|v| **v).count() == 1 {
                MessageBoxW(
                    h,
                    wide(ui_text("Mantenha pelo menos uma coluna visível.")).as_ptr(),
                    wide("FluxoDM").as_ptr(),
                    0x30,
                );
            } else {
                (*APP).columns_visible[(*APP).columns_selected] = id == 914;
            }
            columns_dialog_refresh(h);
        }
        916 => {
            columns_commit_width(h);
            (*APP).columns_order = (0..12).collect();
            (*APP).columns_visible = DEFAULT_COLUMN_VISIBILITY;
            (*APP).columns_widths = DEFAULT_COLUMN_WIDTHS;
            (*APP).columns_selected = 0;
            columns_dialog_refresh(h);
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
                    wide("FluxoDM").as_ptr(),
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
        n if (1..=6).contains(&n) => n as i32,
        _ => 9,
    };
    ins.item.selected_image = ins.item.image;
    ins.item.text = s.as_mut_ptr();
    ins.item.param = param;
    SendMessageW((*APP).tree, 0x1132, 0, &ins as *const _ as isize) as Handle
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
    (*APP).visible.sort_by(|a, b| {
        let da = &downloads[*a];
        let db = &downloads[*b];
        match mode {
            0 => da.id.cmp(&db.id),
            1 => da.name.to_lowercase().cmp(&db.name.to_lowercase()),
            2 => da.total.cmp(&db.total),
            3 => da
                .fraction()
                .partial_cmp(&db.fraction())
                .unwrap_or(std::cmp::Ordering::Equal),
            4 => {
                let ra = if da.rate() == 0 || !da.total_known {
                    u64::MAX
                } else {
                    da.total.saturating_sub(da.downloaded()) / da.rate()
                };
                let rb = if db.rate() == 0 || !db.total_known {
                    u64::MAX
                } else {
                    db.total.saturating_sub(db.downloaded()) / db.rate()
                };
                ra.cmp(&rb)
            }
            5 => db.rate().cmp(&da.rate()),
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
    if let Some(row) = (*APP).visible.iter().position(|i| *i == (*APP).selection) {
        let mut it: LvItem = zeroed();
        it.state = 3;
        it.state_mask = 3;
        SendMessageW((*APP).list, 0x102b, row, &it as *const _ as isize);
    }
    SendMessageW((*APP).list, 0xb, 1, 0);
    InvalidateRect((*APP).list, null(), 1);
    (*APP).updating = false;
}
unsafe fn update_list() {
    for (row, idx) in (*APP).visible.clone().iter().enumerate() {
        let d = (&(*APP).downloads)[*idx].clone();
        let rate = if d.rate() > 0 {
            format!(
                "{}/{}",
                size(d.rate()),
                if (*APP).language == 0 {
                    "s"
                } else {
                    ui_text("seg")
                }
            )
        } else {
            String::new()
        };
        let remaining = if d.rate() > 0 && d.total_known {
            format!(
                "{} {}",
                (d.total.saturating_sub(d.downloaded())) / d.rate(),
                if (*APP).language == 0 { "s" } else { "s" }
            )
        } else {
            String::new()
        };
        let queue_name = (*APP).queue_plan.queue_name(d.id);
        let queue_name = localized_queue_name((*APP).language, queue_name);
        let vals = [
            d.name.clone(),
            if torrent_source(&d.url) {
                "BitTorrent".into()
            } else {
                queue_name.into()
            },
            if d.total_known {
                size(d.total)
            } else {
                tr((*APP).language, "unknown").into()
            },
            status(&d),
            remaining,
            rate,
            if torrent_source(&d.url) {
                "BitTorrent".into()
            } else if d.real {
                tr((*APP).language, "current_session").into()
            } else {
                tr((*APP).language, "demonstration").into()
            },
            d.description.clone(),
            String::new(), // Data de início ainda não é registrada pelo modelo atual.
            d.destination.clone(),
            String::new(), // Referência HTTP não é coletada atualmente.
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
    let root = tree_node(category_text(0), (-65536isize) as Handle, -1);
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
    let h = window(
        concat!("Flux Download Manager v", env!("CARGO_PKG_VERSION")),
        1160,
        720,
        null_mut(),
        true,
    );
    (*APP).main = h;
    make_menu();
    for (i, s) in TOOLS.iter().enumerate() {
        let slot = if i == 0 { 0 } else { i + 1 };
        button(h, s, 100 + i as i32, [8 + slot as i32 * 82, 4, 80, 66]);
    }
    button(h, "Magnet", 150, [90, 4, 80, 66]);
    button(h, "GitHub", 111, [992, 4, 80, 66]);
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
    // A barra de status inferior foi removida para manter a lista em tela cheia, como no IDM.
    apply_columns();
    apply_language_ui();
    layout_main();
    rebuild_list();
    update_controls();
    theme();
    if !std::env::args_os().any(|arg| arg == "--host-spawn") {
        ShowWindow(h, 5);
    }
    // Re-measure after the window is attached to its monitor: GetDpiForWindow
    // can report the fallback DPI before the first ShowWindow on PMv2 systems.
    fit_at_dpi(h, 1160, 720, MAIN_STYLE, true, dpi(h));
    layout_main();
    apply_toolbar_size();
    SetTimer(h, 1, 50, null_mut());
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
    place(h, 12, [list_x, 78, w - s - 15, height - 83]);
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
unsafe fn open_progress() {
    if !(*APP).progress.is_null() && (*APP).active != (*APP).selection {
        close_window((*APP).progress);
    }
    (*APP).active = (*APP).selection;
    if selected().is_none() {
        return;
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
        ShowWindow((*APP).progress, 5);
        return;
    }
    let h = window(
        ui_text("FluxoDM — Progresso"),
        820,
        if (*APP).details { 690 } else { 375 },
        (*APP).main,
        false,
    );
    (*APP).progress = h;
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
        label(h, name, 211 + i as i32, [38, *y, 280, 24]);
        label(
            h,
            "",
            221 + i as i32,
            [if i == 5 { 335 } else { 200 }, *y, 410, 24],
        );
    }
    label(h, ui_text("Velocidade"), 240, [38, 60, 150, 24]);
    label(h, "", 241, [200, 60, 220, 24]);
    checkbox(h, ui_text("Limitar a velocidade"), 242, [38, 98, 360, 25]);
    label(
        h,
        ui_text("Velocidade máxima do download:"),
        243,
        [38, 132, 380, 24],
    );
    edit(h, "1024", 244, [38, 160, 120, 29]);
    label(h, ui_text("KBytes/seg"), 245, [174, 164, 160, 24]);
    checkbox(
        h,
        ui_text("Lembrar configurações de velocidade para este arquivo"),
        246,
        [38, 208, 560, 25],
    );
    button(h, ui_text("Ocultar aba"), 247, [620, 211, 160, 32]);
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
        [38, 126, 700, 24],
    );
    checkbox(
        h,
        ui_text("Desconectar o modem quando terminar"),
        263,
        [38, 154, 650, 24],
    );
    checkbox(
        h,
        ui_text("Sair do FluxoDM quando terminar"),
        264,
        [38, 182, 650, 24],
    );
    checkbox(
        h,
        ui_text("Desligar o computador quando terminar"),
        265,
        [38, 210, 650, 24],
    );
    for id in 263..=265 {
        enable(h, id, false);
    }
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
    for i in 0..20 {
        cell((*APP).connections, i, 0, &(i + 1).to_string(), true);
    }
    label(h, "", 235, [20, 663, 780, 22]);
    if let Some(d) = selected() {
        set_check(h, 242, d.limit.is_some());
        if let Some(l) = d.limit {
            set_text(item(h, 244), &(l / 1024).to_string());
        }
    }
    set_check(h, 246, (*APP).remember_limit);
    tab_visibility();
    update_progress();
    theme();
    ShowWindow(h, 5);
}
unsafe fn tab_visibility() {
    let h = (*APP).progress;
    if h.is_null() {
        return;
    }
    let tab = (*APP).tab;
    for id in 210..=226 {
        show(h, id, tab == 0);
    }
    for id in 240..=247 {
        show(h, id, tab == 1);
    }
    for id in 260..=266 {
        show(h, id, tab == 2);
    }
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
    fit(
        h,
        820,
        if (*APP).details { 690 } else { 375 },
        DIALOG_STYLE,
        false,
    );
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
    let rate = if d.rate() == 0 {
        "—".into()
    } else {
        format!(
            "{}/{}",
            size(d.rate()),
            if (*APP).language == 0 {
                "s"
            } else {
                ui_text("seg")
            }
        )
    };
    let remain = if d.rate() == 0 || !d.total_known {
        "—".into()
    } else {
        ui_format(
            "{} seg.",
            &[format!(
                "{}",
                d.total.saturating_sub(d.downloaded()) / d.rate()
            )],
        )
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
            } else if d.resumable {
                ui_text("Sim")
            } else {
                ui_text("Ainda não confirmada")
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
    for i in 0..20 {
        let used = i < if d.real {
            d.segment_lengths
                .iter()
                .filter(|&&len| len > 0)
                .count()
                .max(1)
        } else {
            8
        };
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
        if (*APP).tray_style != 0 && !(*APP).exit_requested {
            ShowWindow(h, 0);
            return;
        }
        request_shutdown();
        return;
    }
    if h.is_null() {
        return;
    }
    if h == (*APP).delete_window {
        EnableWindow((*APP).main, 1);
    }
    if h == (*APP).support_window {
        support_release(h);
    }
    DestroyWindow(h);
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
        390,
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
    edit(
        h,
        &startup_argument("--output").unwrap_or_else(default_destination),
        306,
        [115, 100, 545, 28],
    );
    if let Some(url) = initial_url {
        update_suggested_destination(h, &url);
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
    label(h, ui_text("Conexões HTTP:"), 317, [20, 219, 140, 25]);
    let connections = ctrl(
        h,
        "COMBOBOX",
        "",
        316,
        TABSTOP | 0x200003,
        [165, 215, 155, 150],
    );
    for count in 1..=20 {
        SendMessageW(
            connections,
            0x143,
            0,
            wide(&count.to_string()).as_ptr() as isize,
        );
    }
    let chosen = (*APP).default_connections.clamp(1, 20) as usize - 1;
    SendMessageW(connections, 0x14e, chosen, 0);
    label(
        h,
        ui_text("HTTPS protege o tráfego com TLS validado pelo Windows. HTTP não é criptografado; prefira HTTPS."),
        310,
        [20, 258, 650, 43],
    );
    button(h, ui_text("Baixar mais tarde"), 311, [115, 315, 170, 34]);
    button(h, ui_text("Iniciar download"), 312, [300, 315, 170, 34]);
    button(h, ui_text("Cancelar"), 313, [490, 315, 170, 34]);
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
    let url = get_text(item(h, 301));
    if url.trim_start().starts_with("magnet:") {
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
            wide("FluxoDM").as_ptr(),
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
    d.real = true;
    d.total = 0;
    d.total_known = false;
    d.resumable = false;
    let selected_connections = SendMessageW(item(h, 316), 0x147, 0, 0);
    if !(0..20).contains(&selected_connections) {
        (*APP).pending_replacement = None;
        MessageBoxW(
            h,
            wide(ui_text("Escolha entre 1 e 20 conexões HTTP.")).as_ptr(),
            wide("FluxoDM").as_ptr(),
            0x30,
        );
        return;
    }
    d.connections = selected_connections as u8 + 1;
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
    d.parts = [0; 20];
    d.category = SendMessageW(item(h, 303), 0x147, 0, 0).clamp(0, 6) as usize;
    if d.category == 0 {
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
    if (*APP).remember_limit {
        d.limit = (*APP).remembered_limit;
    }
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
        open_progress();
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
        if i == 0 || i == 2 {
            enable(h, 410 + i as i32, completed_path.is_some());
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

unsafe fn open_options() {
    if !(*APP).options.is_null() {
        ShowWindow((*APP).options, 5);
        return;
    }
    let h = window(
        ui_text("Configuracoes do FluxoDM - Avancado"),
        620,
        460,
        (*APP).main,
        false,
    );
    (*APP).options = h;
    label(
        h,
        ui_text("Configurações avançadas de downloads HTTP/HTTPS"),
        500,
        [22, 20, 570, 30],
    );
    label(
        h,
        ui_text("Conexões por arquivo (novos downloads):"),
        530,
        [25, 74, 360, 25],
    );
    let combo = ctrl(
        h,
        "COMBOBOX",
        "",
        531,
        TABSTOP | 0x200003,
        [390, 69, 165, 410],
    );
    for count in 1..=20 {
        let item_name = if count == 1 {
            ui_text("1 conexão").to_string()
        } else {
            ui_format("{count} conexões", &[format!("{}", count)])
        };
        SendMessageW(combo, 0x143, 0, wide(&item_name).as_ptr() as isize);
    }
    let selection = (*APP).default_connections.clamp(1, 20) as usize - 1;
    SendMessageW(combo, 0x14e, selection, 0);
    label(
        h,
        ui_text("O servidor pode permitir menos conexões. Retomadas usam os segmentos já salvos."),
        538,
        [25, 115, 565, 40],
    );
    checkbox(
        h,
        ui_text("Mostrar aviso quando um download terminar"),
        532,
        [25, 168, 560, 27],
    );
    set_check(h, 532, (*APP).show_complete);
    checkbox(h, ui_text("Usar tema escuro"), 533, [25, 206, 560, 27]);
    set_check(h, 533, (*APP).dark);
    checkbox(
        h,
        ui_text("Lembrar pasta escolhida para cada categoria"),
        534,
        [25, 244, 560, 27],
    );
    set_check(h, 534, (*APP).remember_path);
    label(
        h,
        ui_text("Ao encontrar uma URL duplicada:"),
        540,
        [25, 282, 245, 26],
    );
    let duplicate_combo = ctrl(
        h,
        "COMBOBOX",
        "",
        541,
        TABSTOP | 0x200003,
        [280, 278, 300, 130],
    );
    for text in [
        "Perguntar a cada link duplicado",
        "Adicionar e numerar duplicatas",
        "Substituir com seguranca apos o download",
        "Abrir ou reiniciar o download existente",
    ] {
        SendMessageW(duplicate_combo, 0x143, 0, wide(text).as_ptr() as isize);
    }
    SendMessageW(duplicate_combo, 0x14e, read_duplicate_policy() as usize, 0);
    label(
        h,
        ui_text("Essas opções alteram apenas o FluxoDM. Não modificam configurações do Windows."),
        539,
        [25, 322, 560, 34],
    );
    button(h, "Integrar com Brave", 537, [20, 390, 199, 34]);
    button(h, ui_text("Salvar opções"), 535, [230, 390, 170, 34]);
    button(h, ui_text("Cancelar"), 536, [420, 390, 170, 34]);
    theme();
    ShowWindow(h, 5);
}
unsafe fn open_scheduler() {
    open_queue_scheduler();
}
unsafe fn fill(dc: Handle, r: Rect, color: u32) {
    let b = CreateSolidBrush(color);
    FillRect(dc, &r, b);
    DeleteObject(b);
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
        rgb(190, 190, 190),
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
    let is_toolbar = (100..=112).contains(&d.ctl_id) || d.ctl_id == 150;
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
    if (100..=112).contains(&d.ctl_id) || d.ctl_id == 150 {
        icon(d.dc, parent, d.ctl_id, 26, 6, disabled);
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
        ui_text("Localizar download - FluxoDM"),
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
            wide(ui_text("Localizar - FluxoDM")).as_ptr(),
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
        ui_text("Limitador de Velocidade - FluxoDM"),
        430,
        205,
        (*APP).main,
        false,
    );
    (*APP).speed_window = h;
    label(
        h,
        ui_text("Limite global de velocidade (KiB/s):"),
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
        ui_text("O limite total será dividido entre os downloads HTTP/HTTPS ativos."),
        813,
        [18, 86, 385, 38],
    );
    button(h, ui_text("Salvar"), 814, [230, 137, 82, 32]);
    button(h, ui_text("Cancelar"), 815, [320, 137, 82, 32]);
    theme();
    ShowWindow(h, 5);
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
    }
    if h == (*APP).progress {
        frame(dc, boxr(h, 20, 37, 780, 239), border);
        if let Some(d) = progress_selected() {
            let progress = boxr(h, 20, 289, 780, 24);
            fill(dc, progress, 0xe6e6e6);
            let width = (778.0 * d.fraction().clamp(0.0, 1.0)).floor() as i32;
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
                let map = boxr(h, 20, 394, 780, 10);
                fill(dc, map, 0xe6e6e6);
                let count = if d.real {
                    d.segment_lengths.iter().filter(|&&n| n > 0).count().max(1)
                } else {
                    8
                };
                for i in 0..count {
                    let slot = 778 / count as i32;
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
unsafe fn update_controls() {
    let h = (*APP).main;
    let d = selected();
    enable(
        h,
        101,
        d.as_ref()
            .map(|d| {
                matches!(
                    d.status,
                    Status::Paused | Status::Queued | Status::Cancelled | Status::Error
                )
            })
            .unwrap_or(false),
    );
    enable(
        h,
        102,
        d.as_ref()
            .map(|d| d.status == Status::Running)
            .unwrap_or(false),
    );
    enable(h, 104, d.is_some());
    enable(
        h,
        103,
        (*APP).downloads.iter().any(|d| d.status == Status::Running),
    );
    if !(*APP).file_menu.is_null() {
        let selected = selected();
        let states = [
            selected
                .as_ref()
                .is_some_and(|d| d.status == Status::Running),
            selected.is_some(),
            selected.as_ref().is_some_and(|d| {
                matches!(
                    d.status,
                    Status::Paused | Status::Queued | Status::Cancelled | Status::Error
                )
            }),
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
            .any(|d| matches!(d.status, Status::Running | Status::Queued));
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
unsafe fn context_menu() {
    let Some(d) = selected() else { return };
    let m = CreatePopupMenu();
    let completed_path = completed_local_file(&d);
    let file_exists = completed_path.is_some();
    let open_with_enabled = completed_path
        .as_ref()
        .is_some_and(|path| supports_open_with(path));
    for (text, id, disabled) in [
        (ui_text("Abrir"), 140, !file_exists),
        (ui_text("Abrir com..."), 141, !open_with_enabled),
        (ui_text("Abrir pasta"), 142, !file_exists),
        (ui_text("Mover/Renomear"), 143, true),
        (ui_text("Baixar novamente"), 144, true),
        (
            ui_text("Continuar download"),
            101,
            matches!(
                d.status,
                Status::Running | Status::Complete | Status::Stopping
            ),
        ),
        (ui_text("Parar download"), 102, d.status != Status::Running),
        (ui_text("Atualizar endereço de download"), 145, true),
        (ui_text("Remover da lista"), 104, false),
        (
            ui_text("Mover para fila"),
            146,
            !d.real
                || torrent_source(&d.url)
                || matches!(d.status, Status::Running | Status::Stopping),
        ),
        (ui_text("Propriedades"), 120, false),
    ] {
        menu_add(m, text, id, if disabled { 1 } else { 0 });
    }
    let mut p = Point::default();
    GetCursorPos(&mut p);
    let cmd = TrackPopupMenu(m, 0x100 | 2, p.x, p.y, 0, (*APP).main, null());
    DestroyMenu(m);
    if cmd != 0 {
        command((*APP).main, cmd, 0);
    }
}
unsafe fn command(h: Hwnd, id: i32, code: u32) {
    if support_command(h, id) || help_command(id) {
        return;
    }
    if columns_dialog_command(h, id) {
        return;
    }
    match id {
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
                    (*APP).speed_limit_kib = kib;
                    (*APP).speed_limiter_enabled = true;
                    close_window(h);
                    sync_all_real_limits();
                    set_text(
                        item((*APP).main, 13),
                        &ui_format(
                            "Limitador global ligado: {kib} KiB/s.",
                            &[format!("{}", kib)],
                        ),
                    );
                }
                _ => {
                    MessageBoxW(
                        h,
                        wide(ui_text("Informe um limite entre 1 e 102400 KiB/s.")).as_ptr(),
                        wide("FluxoDM").as_ptr(),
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
                    wide("FluxoDM").as_ptr(),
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
                        wide("FluxoDM").as_ptr(),
                        0x30,
                    );
                }
            }
        }
        600..=640 => {
            if queue_ui_commands(id, code) {
                return;
            }
        }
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
                    wide("Flux Download Manager").as_ptr(),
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
        700..=719 => torrent_command(h, id),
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
                        "Não foi possível abrir a página do Flux Download Manager no GitHub.",
                    ))
                    .as_ptr(),
                    wide("Flux Download Manager").as_ptr(),
                    0x30,
                );
            }
        }
        100 => {
            if !(*APP).closing {
                open_confirm(false);
            }
        }
        101 | 102 | 103 => {
            let indices: Vec<usize> = if id == 103 {
                (0..(*APP).downloads.len()).collect()
            } else {
                vec![(*APP).selection]
            };
            for idx in indices {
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
            if id == 101 {
                open_progress();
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
                    ui_text("Parada de todos os downloads solicitada; parciais preservados."),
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
            (*APP).speed_limiter_enabled = true;
            sync_all_real_limits();
            set_text(
                item((*APP).main, 13),
                &ui_format(
                    "Limitador global ligado: {} KiB/s.",
                    &[format!("{}", (*APP).speed_limit_kib)],
                ),
            );
        }
        181 => {
            (*APP).speed_limiter_enabled = false;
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
                                wide("FluxoDM").as_ptr(),
                                0x30,
                            );
                            return;
                        }
                    };
                    let confirm = open_confirm(false);
                    if !confirm.is_null() {
                        set_text(item(confirm, 301), &d.url);
                        update_suggested_destination(confirm, &d.url);
                        set_text(item(confirm, 306), &destination);
                        (*APP).suggested_destinations.remove(&confirm);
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
            if let Some(id) = (*APP).delete_target {
                let skip = !disk && check(h, 1802);
                if let Err(e) = std::fs::write(
                    (*APP).persistence_dir.join("delete-list-confirmation.json"),
                    if skip { "true" } else { "false" },
                ) {
                    MessageBoxW(
                        h,
                        wide(&e.to_string()).as_ptr(),
                        wide("FluxoDM").as_ptr(),
                        0x30,
                    );
                    return;
                }
                close_window(h);
                request_delete(id, disk);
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
        120 => open_progress(),
        130 => help_about(),
        199 => tray_exit(),
        200..=202 => {
            (*APP).tab = (id - 200) as usize;
            tab_visibility();
        }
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
            stop_real((*APP).active, true);
            close_window((*APP).progress);
            update_progress();
            update_list();
        }
        242 | 244 => {
            if id == 242 || code == 0x300 {
                let on = check(h, 242);
                let v = get_text(item(h, 244)).parse::<u64>().unwrap_or(0);
                if let Some(d) = (&mut (*APP).downloads).get_mut((*APP).active) {
                    d.limit = if on {
                        Some(v.clamp(1, 10_000_000) * 1024)
                    } else {
                        None
                    };
                }
                for id in [243, 244, 245] {
                    enable(h, id, on);
                }
                sync_real_limit((*APP).active);
                if (*APP).remember_limit {
                    (*APP).remembered_limit = progress_selected().and_then(|d| d.limit);
                }
                update_progress();
            }
        }
        246 => {
            (*APP).remember_limit = check(h, 246);
            (*APP).remembered_limit = progress_selected().and_then(|d| d.limit);
        }
        247 | 266 => {
            (*APP).tab = 0;
            tab_visibility();
        }
        261 => {
            (*APP).show_complete = check(h, 261);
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
        303 => {
            if code == 1 {
                let cat = SendMessageW(item(h, 303), 0x147, 0, 0).clamp(0, 6) as usize;
                let dest = get_text(item(h, 306));
                let name = dest
                    .rsplit(['\\', '/'])
                    .next()
                    .unwrap_or("Arquivo-demo.iso");
                set_text(
                    item(h, 306),
                    &format!("{}\\{}", (*APP).remembered_paths[cat], name),
                );
            }
        }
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
        535 if h == (*APP).options => {
            let duplicate_policy = SendMessageW(item(h, 541), 0x147, 0, 0);
            if !(0..=3).contains(&duplicate_policy) {
                MessageBoxW(
                    h,
                    wide("Escolha uma opcao valida para links duplicados.").as_ptr(),
                    wide("FluxoDM").as_ptr(),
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
                    wide("FluxoDM").as_ptr(),
                    0x30,
                );
                return;
            }
            let selection = SendMessageW(item(h, 531), 0x147, 0, 0);
            if !(0..20).contains(&selection) {
                MessageBoxW(
                    h,
                    wide(ui_text("Escolha de 1 a 20 conexões.")).as_ptr(),
                    wide("FluxoDM").as_ptr(),
                    0x30,
                );
                return;
            }
            let count = selection as u8 + 1;
            let settings = UserSettings {
                connections: count,
                show_complete: check(h, 532),
                dark: check(h, 533),
                remember_path: check(h, 534),
                language: (*APP).language,
            };
            if (*APP).settings_blocked {
                MessageBoxW(h,wide(ui_text("O arquivo de configuracoes esta danificado. Ele foi preservado; corrija-o antes de salvar.")).as_ptr(),
                    wide("FluxoDM").as_ptr(),0x30);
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
                    wide("FluxoDM").as_ptr(),
                    0x30,
                );
                return;
            }
            let theme_changed = (*APP).dark != settings.dark;
            (*APP).default_connections = settings.connections;
            (*APP).show_complete = settings.show_complete;
            (*APP).remember_path = settings.remember_path;
            (*APP).dark = settings.dark;
            if !(*APP).progress.is_null() {
                set_check((*APP).progress, 261, settings.show_complete);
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
                    wide("FluxoDM").as_ptr(),
                    0x30,
                );
            }
        }
        536 if h == (*APP).options => close_window(h),
        313 if (*APP).auto_capture_windows.contains(&h) => {
            if crate::browser_rules::read().suppress_cancel_warning {
                close_window(h);
            } else {
                open_browser_cancel_warning(h);
            }
        }
        313 | 413 | 510 => close_window(h),
        1825 if h == (*APP).cancel_warning => finish_browser_cancel_warning(true),
        1826 if h == (*APP).cancel_warning => finish_browser_cancel_warning(false),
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
    if hdr.code == (-12i32) as u32 {
        let draw = &mut *(lp as *mut CustomDraw);
        let main_header = SendMessageW((*APP).list, 0x101f, 0, 0) as Hwnd;
        let con_header = if (*APP).connections.is_null() {
            null_mut()
        } else {
            SendMessageW((*APP).connections, 0x101f, 0, 0) as Hwnd
        };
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
                    draw_text(
                        draw.dc,
                        if hdr.hwnd == main_header {
                            (*APP).main
                        } else {
                            (*APP).progress
                        },
                        s,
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
            open_progress();
        }
        if hdr.code == (-5i32) as u32 {
            context_menu();
        }
        if hdr.code == (-101i32) as u32 && !(*APP).updating {
            let row = SendMessageW((*APP).list, 0x100c, usize::MAX, 2);
            if row >= 0 {
                if let Some(idx) = (&(*APP).visible).get(row as usize) {
                    (*APP).selection = *idx;
                }
            } else {
                (*APP).selection = usize::MAX;
            }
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
#[repr(C)]
struct BrowserCopyData {
    id: usize,
    bytes: u32,
    data: *const c_void,
}
unsafe fn receive_browser_link(data: isize) -> isize {
    if data == 0 || (*APP).closing {
        return 0;
    }
    let packet = &*(data as *const BrowserCopyData);
    if ![0xF107, 0xF108].contains(&packet.id)
        || packet.data.is_null()
        || packet.bytes < 4
        || packet.bytes > 2 * (crate::browser_bridge::MAX_URL as u32 + 2048)
        || packet.bytes % 2 != 0
    {
        return 0;
    }
    let slice = std::slice::from_raw_parts(packet.data as *const u16, (packet.bytes / 2) as usize);
    if slice.last() != Some(&0) || slice[..slice.len() - 1].contains(&0) {
        return 0;
    }
    let Ok(payload) = String::from_utf16(&slice[..slice.len() - 1]) else {
        return 0;
    };
    let (url, filename) = if packet.id == 0xF108 {
        let Ok(value) = serde_json::from_str::<serde_json::Value>(&payload) else {
            return 0;
        };
        let Some(url) = value.get("url").and_then(|v| v.as_str()) else {
            return 0;
        };
        let Some(name) = value.get("filename").and_then(|v| v.as_str()) else {
            return 0;
        };
        if !crate::browser_bridge::valid_filename(name) {
            return 0;
        }
        (url.to_owned(), Some(name.to_owned()))
    } else {
        (payload, None)
    };
    if !crate::browser_bridge::valid_url(&url) {
        return 0;
    }
    // Cada captura abre uma confirmação própria, sem restaurar a janela principal.
    // Assim, se ela estiver recolhida na bandeja ou minimizada, permanece assim.
    let confirm = open_confirm(true);
    if confirm.is_null() {
        return 0;
    }
    if packet.id == 0xF108 {
        (*APP).auto_capture_windows.insert(confirm);
    }
    set_text(item(confirm, 301), &url);
    update_suggested_destination(confirm, &url);
    if let Some(name) = filename {
        SendMessageW(item(confirm, 303), 0x14e, queues::classify(&name), 0);
        update_named_destination(confirm, &name);
    }
    ShowWindow(confirm, 5);
    present_window(confirm);
    0xF107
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
    refit_window_at_dpi(h, dpi_value.max(96));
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
        0x02e0 if h == (*APP).main => {
            let suggested = if l != 0 { &*(l as *const Rect) } else { null() };
            apply_window_dpi_change(h, ((w >> 16) & 0xffff) as u32, suggested);
            layout_main();
            apply_toolbar_size();
            0
        }
        0x0005 if h == (*APP).main => {
            layout_main();
            apply_toolbar_size();
            0
        }
        0xf => {
            paint(h);
            0
        }
        0x14 => 1,
        0x4a if h == (*APP).main => receive_browser_link(l),
        RESTORE_INSTANCE_MESSAGE if h == (*APP).main => {
            tray_show_main();
            1
        }
        TRAY_CALLBACK_MESSAGE if h == (*APP).main => {
            tray_callback(l);
            0
        }
        0x2c => {
            let d = &mut *(l as *mut MeasureItem);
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
            } else {
                draw_button(d);
            }
            1
        }
        0x111 => {
            let id = (w & 0xffff) as i32;
            let code = (w >> 16) as u32;
            if (*APP).confirm_windows.contains(&h) && id == 301 && code == 0x300 {
                let url = get_text(item(h, 301));
                update_suggested_destination(h, &url);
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
            SetTextColor(w as Handle, fg);
            SetBkColor(
                w as Handle,
                if m == 0x133 || m == 0x134 {
                    if (*APP).dark {
                        0x303030
                    } else {
                        0xffffff
                    }
                } else {
                    bg
                },
            );
            if m == 0x133 || m == 0x134 {
                (*APP).edit_bg as isize
            } else {
                (*APP).bg as isize
            }
        }
        5 => {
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
                if !p.is_null() {
                    let r = boxr(p, 20, 289, 780, 24);
                    InvalidateRect(p, &r, 0);
                    if (*APP).details {
                        let r = boxr(p, 20, 394, 780, 10);
                        InvalidateRect(p, &r, 0);
                    }
                }
                if previous == Some(Status::Running)
                    && progress_selected().map(|d| d.status) == Some(Status::Complete)
                {
                    close_window(p);
                    if (*APP).show_complete {
                        open_complete();
                    }
                }
            }
            0
        }
        0x10 => {
            close_window(h);
            0
        }
        2 => {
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
            if h == (*APP).main {
                tray_remove();
                category_icons::release();
                KillTimer(h, 1);
                PostQuitMessage(0);
            }
            if h == (*APP).progress {
                (*APP).progress = null_mut();
                (*APP).connections = null_mut();
            }
            if h == (*APP).delete_window {
                (*APP).delete_window = null_mut();
                (*APP).delete_target = None;
                EnableWindow((*APP).main, 1);
            }
            if (*APP).confirm_windows.contains(&h) {
                (*APP).confirm_windows.retain(|&window| window != h);
                (*APP).auto_capture_windows.remove(&h);
                (*APP).suggested_destinations.remove(&h);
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
            }
            if h == (*APP).torrent_window {
                (*APP).torrent_window = null_mut();
                (*APP).torrent_displayed_id = None;
            }
            if h == (*APP).scheduler {
                (*APP).scheduler = null_mut();
            }
            if h == (*APP).find_window {
                (*APP).find_window = null_mut();
            }
            if h == (*APP).speed_window {
                (*APP).speed_window = null_mut();
            }
            if h == (*APP).columns_window {
                (*APP).columns_window = null_mut();
                (*APP).columns_checks.clear();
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
        let Some(_persistence_lock) = acquire_persistence_lock() else {
            return;
        };
        let ic = InitControls {
            size: size_of::<InitControls>() as u32,
            flags: 0x4000 | 0xff,
        };
        InitCommonControlsEx(&ic);
        APP = Box::into_raw(Box::new(App {
            main: null_mut(),
            progress: null_mut(),
            delete_window: null_mut(),
            delete_target: None,
            pending_delete: None,
            confirm: null_mut(),
            confirm_windows: Vec::new(),
            suggested_destinations: HashMap::new(),
            auto_capture_windows: HashSet::new(),
            cancel_warning: null_mut(),
            cancel_warning_parent: null_mut(),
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
            scheduler: null_mut(),
            torrent_window: null_mut(),
            torrent_jobs: HashMap::new(),
            torrent_focus: None,
            torrent_displayed_id: None,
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
            categories_visible: true,
            toolbar_large: true,
            tray_style: 1,
            tray_icon: null_mut(),
            tray_added: false,
            startup_enabled: false,
            exit_requested: false,
            find_window: null_mut(),
            speed_window: null_mut(),
            columns_window: null_mut(),
            columns_checks: Vec::new(),
            columns_order: (0..12).collect(),
            columns_visible: DEFAULT_COLUMN_VISIBILITY,
            columns_widths: DEFAULT_COLUMN_WIDTHS,
            columns_selected: 0,
            search_term: String::new(),
            speed_limiter_enabled: false,
            speed_limit_kib: 512,
            visible: vec![],
            category: -1,
            split: 220,
            dragging: false,
            tab: 0,
            details: true,
            shine: 0,
            show_complete: true,
            default_connections: 8,
            settings_blocked: false,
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
            queue_plan: QueuePlan::new(&default_folder()),
            queue_dirty: false,
            queue_blocked: false,
            queue_error: None,
            scheduler_selected: 1,
            scheduler_category: 0,
            requeue_after_stop: HashSet::new(),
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
            background: null_mut(),
            menu: null(),
            name: class.as_ptr(),
        };
        if RegisterClassW(&wc) == 0 {
            return;
        }
        load_persisted_downloads();
        load_replacement_targets();
        recover_completed_replacements();
        queue_load();
        torrent_load();
        restore_user_settings();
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
        (*APP).startup_enabled = startup_is_enabled();
        create_main();
        if let Some(error) = font_preferences_error {
            MessageBoxW((*APP).main, wide(&ui_format("As preferencias de fonte nao puderam ser carregadas; o arquivo foi preservado e a fonte padrao sera usada.\\n{error}", &[format!("{}", error)])).as_ptr(),
                wide("Flux Download Manager").as_ptr(), 0x30);
        }
        tray_apply_style();
        if startup_argument("--tray").is_some() && (*APP).tray_style != 0 {
            ShowWindow((*APP).main, 0);
        }
        update_controls();
        if let Some(error) = &(*APP).persistence_error {
            let message = ui_format("O histórico anterior não pôde ser carregado: {error}\\n\\nO arquivo original foi preservado e a gravação automática está bloqueada para evitar perda dos dados.", &[format!("{}", error)]);
            MessageBoxW(
                (*APP).main,
                wide(&message).as_ptr(),
                wide(ui_text("FluxoDM — histórico inválido")).as_ptr(),
                0x30,
            );
        }
        if let Some(error) = &(*APP).torrent_error {
            let message=ui_format("Historico Torrent invalido: {error}\\nO arquivo foi preservado; gravacao automatica bloqueada.", &[format!("{}", error)]);
            MessageBoxW(
                (*APP).main,
                wide(&message).as_ptr(),
                wide(ui_text("FluxoDM - Torrent")).as_ptr(),
                0x30,
            );
        }
        if let Some(error) = &(*APP).settings_error {
            let message=ui_format("Configuracoes do FluxoDM invalidas: {error}\nO arquivo original foi preservado. Ajustes nao serao gravados ate correcao manual.", &[format!("{}", error)]);
            MessageBoxW(
                (*APP).main,
                wide(&message).as_ptr(),
                wide(ui_text("FluxoDM - configuracoes")).as_ptr(),
                0x30,
            );
        }
        if let Some(error) = &(*APP).queue_error {
            let message = ui_format("As filas anteriores não puderam ser carregadas: {error}\\nO arquivo original foi preservado e a gravação de filas foi bloqueada.", &[format!("{}", error)]);
            MessageBoxW(
                (*APP).main,
                wide(&message).as_ptr(),
                wide(ui_text("FluxoDM — filas inválidas")).as_ptr(),
                0x30,
            );
        }
        if startup_argument("--torrent").is_some() {
            open_torrent();
        }
        if startup_argument("--url").is_some() {
            open_confirm(false);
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
    if m == 0xf {
        let result = DefSubclassProc(h, m, w, l);
        draw_grid(h);
        return result;
    }
    DefSubclassProc(h, m, w, l)
}

struct MenuLabel {
    text: String,
    root: bool,
}

static mut HOT: Hwnd = null_mut();
unsafe fn style_menu(menu: Handle) {
    let (_, _, bg, _, _) = pal();
    let mut mi: MenuInfo = zeroed();
    mi.size = size_of::<MenuInfo>() as u32;
    mi.mask = 2 | 0x80000000;
    mi.brush = if (*APP).dark {
        (*APP).bg
    } else {
        (*APP).edit_bg
    };
    let _ = bg;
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
        4 | 0x20 | if info.root { 1 } else { 0 } | text_reading_flags(&info.text),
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
    let cols = if h == (*APP).list { 9 } else { 3 };
    let mut x = -GetScrollPos(h, 0);
    for i in 0..cols {
        x += SendMessageW(h, 0x101d, i, 0) as i32;
        if x > 0 && x < bounds.right {
            stroke(dc, &[(x, top), (x, bounds.bottom)], color, 1);
        }
    }
    ReleaseDC(h, dc);
}
struct RealJob {
    worker: Option<Worker>,
    state: Option<TransferState>,
    last_time: Instant,
    last_bytes: u64,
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
unsafe fn update_suggested_destination(h: Hwnd, url: &str) {
    if startup_argument("--output").is_some() {
        return;
    }
    let Some(name) = suggested_http_filename(url) else {
        return;
    };
    update_named_destination(h, &name);
}
unsafe fn update_named_destination(h: Hwnd, name: &str) {
    if startup_argument("--output").is_some() || !crate::browser_bridge::valid_filename(name) {
        return;
    }
    let current = get_text(item(h, 306));
    let current_path = std::path::Path::new(&current);
    let current_name = current_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("");
    let is_generated = current_name.starts_with("download-") && current_name.ends_with(".bin");
    let is_folder = current.ends_with(['\\', '/']);
    let is_suggested = (*APP)
        .suggested_destinations
        .get(&h)
        .is_some_and(|s| s == &current);
    if !is_generated && !is_folder && !is_suggested {
        return; // honor user changes
    }
    let selected_category = SendMessageW(item(h, 303), 0x147, 0, 0).clamp(0, 6) as usize;
    let classified = queues::classify(&name);
    let category = if selected_category == 0 && classified != 0 {
        SendMessageW(item(h, 303), 0x14e, classified, 0);
        classified
    } else {
        selected_category
    };
    let original_folder = if is_folder {
        PathBuf::from(&current)
    } else {
        current_path
            .parent()
            .unwrap_or_else(|| std::path::Path::new(""))
            .to_path_buf()
    };
    let preferred_folder = PathBuf::from(&(*APP).remembered_paths[category]);
    // Never change a manually edited output path. Suggestions may follow the
    // saved per-category folder, provided it exists on disk.
    let folder =
        if !is_folder && (is_generated || is_suggested) && available_folder(&preferred_folder) {
            preferred_folder
        } else {
            original_folder
        };
    if available_folder(&folder) {
        let reserved: Vec<PathBuf> = (*APP)
            .downloads
            .iter()
            .map(|d| PathBuf::from(&d.destination))
            .collect();
        if let Some(candidate) = numbered_destination(&folder, name, &reserved) {
            let suggestion = candidate.to_string_lossy().into_owned();
            set_text(item(h, 306), &suggestion);
            (*APP).suggested_destinations.insert(h, suggestion);
        }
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
        MessageBoxW(h, wide(error).as_ptr(), wide("FluxoDM").as_ptr(), 0x30);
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
    if !queue_slot_available(d.id) {
        set_text(
            item((*APP).main, 13),
            ui_text("Limite de downloads simultâneos atingido. A tarefa aguarda uma vaga na fila."),
        );
        return;
    }
    if let Err(e) = prepare_download_parent(std::path::Path::new(&d.destination)) {
        let task = &mut (&mut (*APP).downloads)[idx];
        task.status = Status::Error;
        task.error = e.to_string();
        (*APP).persistence_dirty = true;
        return;
    }
    let job = (*APP).jobs.entry(d.id).or_insert_with(|| RealJob {
        worker: None,
        state: None,
        last_time: Instant::now(),
        last_bytes: d.downloaded(),
    });
    if job.worker.is_some() {
        return;
    }
    let worker = if let Some(state) = job.state.take() {
        if state.bytes > 0
            && state.total != Some(state.bytes)
            && (state.validator.is_none() || state.total.is_none())
        {
            job.state = Some(state);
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
        Ok(Worker::resume_with_connections(
            d.url.clone(),
            state,
            d.connections,
        ))
    } else if crate::transport::part_path_public(&PathBuf::from(&d.destination)).exists() {
        Err(std::io::Error::new(
            std::io::ErrorKind::AlreadyExists,
            ui_text("Existe parcial sem metadados válidos. Escolha outro destino para não sobrescrevê-lo."),
        ))
    } else {
        Worker::start_with_connections(d.url.clone(), &PathBuf::from(&d.destination), d.connections)
    };
    match worker {
        Ok(worker) => {
            worker.control.set_rate_limit(d.limit);
            job.last_time = Instant::now();
            job.last_bytes = d.downloaded();
            job.worker = Some(worker);
            let item = &mut (&mut (*APP).downloads)[idx];
            item.status = Status::Running;
            item.error.clear();
            item.actual_rate = 0;
            (*APP).persistence_dirty = true;
        }
        Err(e) => {
            let item = &mut (&mut (*APP).downloads)[idx];
            item.status = Status::Error;
            item.error = e.to_string();
            (*APP).persistence_dirty = true;
            MessageBoxW(
                (*APP).main,
                wide(&ui_format(
                    "Não foi possível iniciar: {e}",
                    &[format!("{}", e)],
                ))
                .as_ptr(),
                wide("FluxoDM").as_ptr(),
                0x30,
            );
        }
    }
}
unsafe fn stop_real(idx: usize, cancel: bool) {
    let Some(d) = (&mut (*APP).downloads).get_mut(idx) else {
        return;
    };
    if torrent_source(&d.url) {
        if cancel {
            torrent_remove_id(d.id);
        } else {
            torrent_pause_id(d.id);
        }
        return;
    }
    if let Some(worker) = (*APP).jobs.get(&d.id).and_then(|j| j.worker.as_ref()) {
        if cancel {
            worker.control.cancel();
        } else {
            worker.control.pause();
        }
        d.status = Status::Stopping;
        (*APP).persistence_dirty = true;
    } else if d.status != Status::Complete {
        if cancel {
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
            d.parts = [0; 20];
            d.resumable = false;
        }
        d.status = if cancel {
            Status::Cancelled
        } else {
            Status::Paused
        };
        (*APP).persistence_dirty = true;
    }
}
unsafe fn effective_rate_limit(download_id: u64) -> Option<u64> {
    let d = (*APP).downloads.iter().find(|d| d.id == download_id)?;
    let mut limit = d.limit;
    if (*APP).speed_limiter_enabled
        && d.status == Status::Running
        && d.real
        && !torrent_source(&d.url)
    {
        let active = (*APP)
            .downloads
            .iter()
            .filter(|d| d.real && !torrent_source(&d.url) && d.status == Status::Running)
            .count()
            .max(1) as u64;
        let global = ((*APP).speed_limit_kib.saturating_mul(1024) / active).max(1);
        limit = Some(limit.map_or(global, |own| own.min(global)));
    }
    limit
}
unsafe fn sync_real_limit(idx: usize) {
    if let Some(d) = (&(*APP).downloads).get(idx) {
        if let Some(w) = (*APP).jobs.get(&d.id).and_then(|j| j.worker.as_ref()) {
            w.control.set_rate_limit(effective_rate_limit(d.id));
        }
    }
}
unsafe fn sync_all_real_limits() {
    let ids: Vec<u64> = (*APP)
        .downloads
        .iter()
        .filter(|d| d.real && !torrent_source(&d.url) && d.status == Status::Running)
        .map(|d| d.id)
        .collect();
    for id in ids {
        if let Some(idx) = (*APP).downloads.iter().position(|d| d.id == id) {
            sync_real_limit(idx);
        }
    }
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
                    Event::Snapshot {
                        bytes,
                        total,
                        segments,
                        segment_lengths,
                    } => {
                        d.resumable = worker
                            .control
                            .resumable
                            .load(std::sync::atomic::Ordering::Acquire);
                        d.parts = segments;
                        d.segment_lengths = segment_lengths;
                        d.total = total.unwrap_or(0);
                        d.total_known = total.is_some();
                        let elapsed = job.last_time.elapsed().as_secs_f64();
                        if elapsed >= 0.2 {
                            d.actual_rate =
                                (bytes.saturating_sub(job.last_bytes) as f64 / elapsed) as u64;
                            job.last_time = Instant::now();
                            job.last_bytes = bytes;
                        }
                    }
                    Event::Finished { result, state } => {
                        finished = true;
                        d.actual_rate = 0;
                        match result {
                            Ok(outcome) => {
                                (d.parts, d.segment_lengths) = state.segment_snapshot();
                                d.total = state.total.unwrap_or(state.bytes);
                                d.total_known =
                                    state.total.is_some() || outcome == TransferOutcome::Completed;
                                d.resumable = state.validator.is_some() && state.total.is_some();
                                d.status = match outcome {
                                    TransferOutcome::Completed => Status::Complete,
                                    TransferOutcome::Paused => Status::Paused,
                                    TransferOutcome::Cancelled => Status::Cancelled,
                                };
                                job.state = if outcome == TransferOutcome::Cancelled {
                                    None
                                } else {
                                    Some(state)
                                };
                                (*APP).persistence_dirty = true;
                            }
                            Err(e) => {
                                (d.parts, d.segment_lengths) = state.segment_snapshot();
                                d.total = state.total.unwrap_or(0);
                                d.total_known = state.total.is_some();
                                d.resumable = state.validator.is_some() && state.total.is_some();
                                job.state = Some(state);
                                d.status = Status::Error;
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
}
unsafe fn request_shutdown() {
    (*APP).closing = true;
    for job in (*APP).torrent_jobs.values() {
        if let Some(worker) = &job.worker {
            worker.stop();
        }
    }
    for i in 0..(*APP).downloads.len() {
        stop_real(i, false);
    }
    (*APP).persistence_dirty = true;
    set_text(
        (*APP).main,
        ui_text("FluxoDM — encerrando transferências..."),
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

include!("ui_file_actions.rs");
include!("ui_browser_warning.rs");
include!("ui_duplicate.rs");
include!("ui_delete.rs");
include!("ui_settings.rs");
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
        for count in 1..=20 {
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
        let task_index = SendMessageW(item((*APP).scheduler, 626), 0x188, 0, 0);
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

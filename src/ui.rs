use crate::{engine::*, model::*, transport::*, win32::*};
use std::{collections::HashMap, path::PathBuf, time::Instant};
use std::{
    ffi::c_void,
    mem::{size_of, zeroed},
    ptr::{null, null_mut},
};
const CATS: [&str; 7] = [
    "Geral",
    "Compactados",
    "Documentos",
    "Música",
    "Programas",
    "Vídeo",
    "Torrents",
];
const FOLDERS: [&str; 7] = [
    "Downloads",
    "Compressed",
    "Documents",
    "Music",
    "Programs",
    "Video",
    "Torrents",
];
const HEADS: [&str; 9] = [
    "Nome de arquivo",
    "Fila",
    "Tamanho",
    "Progresso",
    "Tempo restante",
    "Taxa de transferência",
    "Data da última tentativa",
    "Descrição",
    "Caminho",
];
const TOOLS: [&str; 11] = [
    "Adicionar",
    "Iniciar",
    "Parar",
    "Parar tudo",
    "Excluir",
    "Concluídos",
    "Opções",
    "Agendar",
    "Iniciar fila",
    "Parar fila",
    "Tema",
];
#[derive(Clone, Copy)]
struct Control {
    h: Hwnd,
    parent: Hwnd,
    r: [i32; 4],
}
struct App {
    main: Hwnd,
    progress: Hwnd,
    confirm: Hwnd,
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
    fonts: Vec<(Hwnd, Handle)>,
    dark: bool,
    bg: Handle,
    edit_bg: Handle,
    downloads: Vec<Download>,
    selection: usize,
    active: usize,
    menu_labels: Vec<Box<MenuLabel>>,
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
// Tracks only our automatic suggestion; user-edited filenames stay untouched.
thread_local! {
    static SUGGESTED_DESTINATION: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}
fn status(d: &Download) -> String {
    match d.status {
        Status::Running => {
            if d.total_known {
                format!("{}%", decimal(d.fraction() * 100.0, 2))
            } else {
                "Recebendo...".into()
            }
        }
        Status::Paused => "Pausado".into(),
        Status::Queued => "Na fila".into(),
        Status::Complete => "Completo".into(),
        Status::Cancelled => "Cancelado".into(),
        Status::Stopping => "Aguardando término da operação...".into(),
        Status::Error => "Erro — abrir detalhes".into(),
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
unsafe fn sc(h: Hwnd, n: i32) -> i32 {
    // Compact secondary windows while preserving the user's Windows DPI.
    let root = (*APP)
        .controls
        .iter()
        .find(|c| c.h == h)
        .map(|c| c.parent)
        .unwrap_or(h);
    let compact = !(*APP).main.is_null() && root != (*APP).main;
    n * dpi(h) as i32 * if compact { 85 } else { 100 } / 9600
}
unsafe fn client(h: Hwnd) -> (i32, i32) {
    let mut r = Rect::default();
    GetClientRect(h, &mut r);
    (r.right * 96 / dpi(h) as i32, r.bottom * 96 / dpi(h) as i32)
}
unsafe fn get_text(h: Hwnd) -> String {
    let n = GetWindowTextLengthW(h);
    let mut t = vec![0u16; (n + 1) as usize];
    let got = GetWindowTextW(h, t.as_mut_ptr(), n + 1);
    String::from_utf16_lossy(&t[..got as usize])
}
unsafe fn set_text(h: Hwnd, s: &str) {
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
    let f = CreateFontW(
        -sc(h, 14),
        0,
        0,
        0,
        400,
        0,
        0,
        0,
        1,
        0,
        0,
        5,
        0,
        wide("Segoe UI").as_ptr(),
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
unsafe fn ctrl(h: Hwnd, class: &str, text: &str, id: i32, style: u32, r: [i32; 4]) -> Hwnd {
    let c = CreateWindowExW(
        0,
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
    (*APP).controls.push(Control { h: c, parent: h, r });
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
unsafe fn fit(h: Hwnd, w: i32, height: i32, style: u32, menu: bool) {
    let mut r = Rect {
        left: 0,
        top: 0,
        right: sc(h, w),
        bottom: sc(h, height),
    };
    AdjustWindowRectExForDpi(&mut r, style, menu as i32, 0, dpi(h));
    SetWindowPos(
        h,
        null_mut(),
        0,
        0,
        r.right - r.left,
        r.bottom - r.top,
        0x16,
    );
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
    fit(handle, w, h, style, false);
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
        SetWindowTheme(
            c.h,
            wide(if (*APP).dark {
                "DarkMode_Explorer"
            } else {
                "Explorer"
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
        top: flags & 0x10 != 0,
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
unsafe fn make_menu() {
    let m = CreateMenu();
    for (name, entries) in [
        (
            "&Tarefas",
            vec![
                ("&Adicionar novo download\tCtrl+N", 100, 0),
                ("Adicionar torrent / Magnet", 150, 0),
                ("Sair", 199, 0),
            ],
        ),
        (
            "&Arquivo",
            vec![
                ("Propriedades\tEnter", 120, 0),
                ("Mover/Renomear (indisponível no protótipo)", 151, 1),
                ("Remover da lista\tDel", 104, 0),
            ],
        ),
        (
            "&Downloads",
            vec![
                ("Iniciar / Continuar", 101, 0),
                ("Parar download", 102, 0),
                ("Parar todos", 103, 0),
                ("Agendar", 107, 0),
            ],
        ),
        (
            "&Visualizar",
            vec![
                ("Alternar tema claro/escuro\tCtrl+T", 110, 0),
                ("Mostrar progresso", 120, 0),
            ],
        ),
        ("A&juda", vec![("Sobre FluxoDM", 130, 0)]),
    ] {
        let sub = CreatePopupMenu();
        for (s, id, flags) in entries {
            menu_add(sub, s, id, flags);
        }
        menu_add(m, name, sub as usize, 0x10);
    }
    SetMenu((*APP).main, m);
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
            format!("{}/seg", size(d.rate()))
        } else {
            String::new()
        };
        let remaining = if d.rate() > 0 && d.total_known {
            format!(
                "{} seg.",
                (d.total.saturating_sub(d.downloaded())) / d.rate()
            )
        } else {
            String::new()
        };
        let vals = [
            d.name.clone(),
            if torrent_source(&d.url) {
                "BitTorrent".into()
            } else {
                (*APP).queue_plan.queue_name(d.id).into()
            },
            if d.total_known {
                size(d.total)
            } else {
                "Desconhecido".into()
            },
            status(&d),
            remaining,
            rate,
            if torrent_source(&d.url) {
                "BitTorrent".into()
            } else if d.real {
                "Sessão atual".into()
            } else {
                "Demonstração".into()
            },
            d.description.clone(),
            d.destination.clone(),
        ];
        for (col, v) in vals.iter().enumerate() {
            cell((*APP).list, row, col, v, false);
        }
    }
}
unsafe fn create_main() {
    let h = window("FluxoDM v0.1.0 - Downloads", 1160, 720, null_mut(), true);
    (*APP).main = h;
    make_menu();
    for (i, s) in TOOLS.iter().enumerate() {
        let slot = if i == 0 { 0 } else { i + 1 };
        button(h, s, 100 + i as i32, [8 + slot as i32 * 82, 4, 80, 66]);
    }
    button(h, "Magnet", 150, [90, 4, 80, 66]);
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
    let root = tree_node("Todos os downloads", (-65536isize) as Handle, -1);
    for (i, c) in CATS.iter().enumerate().skip(1) {
        tree_node(c, root, i as isize);
    }
    SendMessageW((*APP).tree, 0x1102, 2, root as isize);
    tree_node("Incompletos", (-65536isize) as Handle, -2);
    tree_node("Completos", (-65536isize) as Handle, -3);
    tree_node("Tarefas", (-65536isize) as Handle, -4);
    (*APP).list = list_create(
        h,
        12,
        [224, 78, 928, 600],
        &HEADS,
        &[240, 120, 95, 105, 110, 145, 155, 230, 320],
    );
    label(
        h,
        "HTTP/HTTPS • até 8 conexões • filas reais, categorias e agendamento",
        13,
        [8, 690, 1000, 24],
    );
    layout_main();
    rebuild_list();
    theme();
    ShowWindow(h, 5);
    SetTimer(h, 1, 50, null_mut());
}
unsafe fn layout_main() {
    let h = (*APP).main;
    if h.is_null() {
        return;
    }
    let (w, height) = client(h);
    (*APP).split = (*APP).split.clamp(160, (w - 400).max(160));
    let s = (*APP).split;
    place(h, 10, [12, 79, s - 22, 22]);
    place(h, 11, [8, 103, s - 14, height - 132]);
    place(h, 12, [s + 6, 78, w - s - 14, height - 107]);
    place(h, 13, [8, height - 25, w - 16, 22]);
}
unsafe fn selected() -> Option<Download> {
    (&(*APP).downloads).get((*APP).selection).cloned()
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
        "FluxoDM — Progresso",
        820,
        if (*APP).details { 690 } else { 375 },
        (*APP).main,
        false,
    );
    (*APP).progress = h;
    for (i, s) in [
        "Progresso do download",
        "Limitar velocidade",
        "Opções ao concluir",
    ]
    .iter()
    .enumerate()
    {
        button(h, s, 200 + i as i32, [20 + i as i32 * 190, 12, 190, 26]);
    }
    label(h, "", 210, [38, 49, 745, 24]);
    for (i, (name, y)) in [
        ("Estado:", 79),
        ("Tamanho", 112),
        ("Baixando", 138),
        ("Velocidade", 164),
        ("Tempo restante", 190),
        ("Capacidade de continuar", 216),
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
    label(h, "Velocidade", 240, [38, 60, 150, 24]);
    label(h, "", 241, [200, 60, 220, 24]);
    checkbox(h, "Limitar a velocidade", 242, [38, 98, 360, 25]);
    label(h, "Velocidade máxima do download:", 243, [38, 132, 380, 24]);
    edit(h, "1024", 244, [38, 160, 120, 29]);
    label(h, "KBytes/seg", 245, [174, 164, 160, 24]);
    checkbox(
        h,
        "Lembrar configurações de velocidade para este arquivo",
        246,
        [38, 208, 560, 25],
    );
    button(h, "Ocultar aba", 247, [620, 211, 160, 32]);
    label(h, "", 260, [38, 58, 730, 24]);
    checkbox(
        h,
        "Ver mensagem de download completo",
        261,
        [38, 90, 650, 25],
    );
    set_check(h, 261, (*APP).show_complete);
    label(
        h,
        "Opções de sistema indisponíveis neste protótipo.",
        262,
        [38, 126, 700, 24],
    );
    checkbox(
        h,
        "Desconectar o modem quando terminar",
        263,
        [38, 154, 650, 24],
    );
    checkbox(
        h,
        "Sair do FluxoDM quando terminar",
        264,
        [38, 182, 650, 24],
    );
    checkbox(
        h,
        "Desligar o computador quando terminar",
        265,
        [38, 210, 650, 24],
    );
    for id in 263..=265 {
        enable(h, id, false);
    }
    button(h, "Ocultar aba", 266, [620, 239, 160, 30]);
    button(h, "<< Ocultar detalhes", 230, [38, 316, 210, 34]);
    button(h, "Continuar", 231, [510, 316, 125, 34]);
    button(h, "Cancelar", 232, [676, 316, 106, 34]);
    label(
        h,
        "Posição de início e progresso do download por conexões",
        233,
        [90, 362, 640, 26],
    );
    (*APP).connections = list_create(
        h,
        234,
        [20, 422, 780, 235],
        &["N.", "Baixado", "Informações"],
        &[48, 155, 570],
    );
    for i in 0..20 {
        cell((*APP).connections, i, 0, &(i + 1).to_string(), true);
    }
    label(
        h,
        "DEMONSTRAÇÃO • segmentos e velocidades simulados",
        235,
        [20, 663, 780, 22],
    );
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
            "<< Ocultar detalhes"
        } else {
            "Mostrar detalhes >>"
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
        "Recebendo".into()
    };
    set_text(
        h,
        &format!(
            "{} {}{}",
            percent,
            d.name,
            if d.real { "" } else { " — DEMONSTRAÇÃO" }
        ),
    );
    set_text(item(h, 210), &d.url);
    let state = if d.status == Status::Error {
        d.error.clone()
    } else {
        match d.status {
            Status::Running => "Recebendo...".into(),
            Status::Paused => "Pausado".into(),
            Status::Queued => "Na fila".into(),
            Status::Complete => "Completo".into(),
            Status::Cancelled => "Cancelado — parcial preservado".into(),
            Status::Stopping => "Aguardando operação de rede parar...".into(),
            Status::Error => unreachable!(),
        }
    };
    let rate = if d.rate() == 0 {
        "—".into()
    } else {
        format!("{}/seg", size(d.rate()))
    };
    let remain = if d.rate() == 0 || !d.total_known {
        "—".into()
    } else {
        format!("{} seg.", d.total.saturating_sub(d.downloaded()) / d.rate())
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
                "Desconhecido".into()
            },
        ),
        (223, downloaded),
        (224, rate.clone()),
        (225, remain),
        (
            226,
            if !d.real {
                "Sim (simulado)"
            } else if d.resumable {
                "Sim — ETag validado"
            } else {
                "Ainda não confirmada"
            }
            .into(),
        ),
        (241, rate),
        (260, format!("Salvar em: {}", d.destination)),
        (
            235,
            if d.real {
                format!(
                    "HTTP/HTTPS • {} conexão(ões) real(is) • parcial preservado ao interromper",
                    d.segment_lengths.iter().filter(|&&n| n > 0).count().max(1)
                )
            } else {
                "DEMONSTRAÇÃO • dados simulados".into()
            },
        ),
    ] {
        set_text(item(h, id), &text);
    }
    set_text(
        item(h, 231),
        if d.status == Status::Running {
            "Pausar"
        } else {
            "Continuar"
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
                format!(
                    "Início: {} • {:.1}% • {}",
                    size(start),
                    100.0 * d.parts[i] as f64 / length as f64,
                    state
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
        request_shutdown();
        return;
    }
    if h.is_null() {
        return;
    }
    if h == (*APP).confirm {
        EnableWindow((*APP).main, 1);
    }
    DestroyWindow(h);
}
unsafe fn open_confirm() {
    if (*APP).closing {
        return;
    }
    if !(*APP).confirm.is_null() {
        ShowWindow((*APP).confirm, 5);
        return;
    }
    let h = window(
        "Informação do arquivo de download",
        700,
        390,
        (*APP).main,
        false,
    );
    (*APP).confirm = h;
    let initial_url = if !(*APP).startup_consumed {
        startup_argument("--url")
    } else {
        None
    };
    (*APP).startup_consumed = true;
    SUGGESTED_DESTINATION.with(|s| *s.borrow_mut() = None);
    label(h, "URL", 300, [20, 22, 94, 24]);
    edit(
        h,
        &initial_url.clone().unwrap_or_default(),
        301,
        [115, 18, 545, 28],
    );
    // Sugere um nome seguro ao colar URL, mas não altera escolhas manuais.
    SendMessageW(item(h, 301), 0xc5, 32768, 0);
    label(h, "Categoria", 302, [20, 63, 94, 24]);
    let combo = ctrl(
        h,
        "COMBOBOX",
        "",
        303,
        TABSTOP | 0x200003,
        [115, 59, 280, 250],
    );
    for c in CATS {
        SendMessageW(combo, 0x143, 0, wide(c).as_ptr() as isize);
    }
    SendMessageW(combo, 0x14e, 0, 0);
    label(h, "Fila", 314, [450, 63, 35, 24]);
    let queue_combo = ctrl(
        h,
        "COMBOBOX",
        "",
        315,
        TABSTOP | 0x200003,
        [485, 59, 175, 230],
    );
    for q in &(*APP).queue_plan.queues {
        SendMessageW(queue_combo, 0x143, 0, wide(&q.name).as_ptr() as isize);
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
    label(h, "Salvar como...", 305, [20, 104, 94, 24]);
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
        "Relembrar este caminho para a categoria",
        307,
        [115, 141, 545, 24],
    );
    set_check(h, 307, (*APP).remember_path);
    label(h, "Descrição", 308, [20, 181, 94, 24]);
    edit(h, "", 309, [115, 177, 545, 28]);
    label(h, "Conexões HTTP:", 317, [20, 219, 140, 25]);
    let connections = ctrl(
        h,
        "COMBOBOX",
        "",
        316,
        TABSTOP | 0x200003,
        [165, 215, 155, 150],
    );
    for text in ["1", "2", "4", "8"] {
        SendMessageW(connections, 0x143, 0, wide(text).as_ptr() as isize);
    }
    let chosen = match (*APP).default_connections {
        1 => 0,
        2 => 1,
        4 => 2,
        _ => 3,
    };
    SendMessageW(connections, 0x14e, chosen, 0);
    label(
        h,
        "HTTP/HTTPS: escolha uma pasta e um arquivo novos. O servidor pode usar menos conexões.",
        310,
        [20, 265, 650, 24],
    );
    button(h, "Baixar mais tarde", 311, [115, 315, 170, 34]);
    button(h, "Iniciar download", 312, [300, 315, 170, 34]);
    button(h, "Cancelar", 313, [490, 315, 170, 34]);
    EnableWindow((*APP).main, 0);
    theme();
    ShowWindow(h, 5);
    SetFocus(item(h, 301));
}
unsafe fn accept_download(start: bool) {
    let h = (*APP).confirm;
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
            wide("Preencha URL e destino absoluto para baixar o arquivo.").as_ptr(),
            wide("FluxoDM").as_ptr(),
            0x30,
        );
        return;
    }
    if !valid_new_download(h, &url, &destination) {
        return;
    }
    let mut d = Download::demo();
    d.real = true;
    d.total = 0;
    d.total_known = false;
    d.resumable = false;
    d.connections = match SendMessageW(item(h, 316), 0x147, 0, 0) {
        0 => 1,
        1 => 2,
        2 => 4,
        _ => 8,
    };
    d.id = (*APP).next_id;
    (*APP).next_id += 1;
    d.name = destination
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or("Arquivo-demo")
        .to_string();
    d.url = url;
    d.destination = destination.clone();
    d.description = get_text(item(h, 309));
    d.parts = [0; 8];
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
            "Download completo"
        } else {
            "Download completo — DEMONSTRAÇÃO"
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
        &format!(
            "Download completo\r\nBaixado {} ({} Bytes)",
            size(d.total),
            d.total
        ),
        400,
        [65, 20, 550, 52],
    );
    label(h, "Endereço:", 401, [20, 90, 580, 24]);
    edit(h, &d.url, 402, [20, 116, 600, 30]);
    label(
        h,
        if d.real {
            "O arquivo foi salvo como:"
        } else {
            "O arquivo foi salvo como (simulado):"
        },
        403,
        [20, 158, 600, 24],
    );
    edit(h, &d.destination, 404, [20, 184, 600, 30]);
    SendMessageW(item(h, 402), 0xcf, 1, 0);
    SendMessageW(item(h, 404), 0xcf, 1, 0);
    for (i, s) in ["Abrir", "Abrir com...", "Abrir pasta", "Fechar"]
        .iter()
        .enumerate()
    {
        button(h, s, 410 + i as i32, [20 + i as i32 * 152, 236, 140, 32]);
        if i < 3 {
            enable(h, 410 + i as i32, completed_local_file(&d).is_some());
        }
    }
    checkbox(
        h,
        "Não mostrar esta mensagem na próxima vez",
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
        "Configuracoes do FluxoDM - Avancado",
        620,
        420,
        (*APP).main,
        false,
    );
    (*APP).options = h;
    label(
        h,
        "Configurações avançadas de downloads HTTP/HTTPS",
        500,
        [22, 20, 570, 30],
    );
    label(
        h,
        "Conexões por arquivo (novos downloads):",
        530,
        [25, 74, 360, 25],
    );
    let combo = ctrl(
        h,
        "COMBOBOX",
        "",
        531,
        TABSTOP | 0x200003,
        [390, 69, 165, 145],
    );
    for item_name in ["1 conexão", "2 conexões", "4 conexões", "8 conexões"] {
        SendMessageW(combo, 0x143, 0, wide(item_name).as_ptr() as isize);
    }
    let selection = match (*APP).default_connections {
        1 => 0,
        2 => 1,
        4 => 2,
        _ => 3,
    };
    SendMessageW(combo, 0x14e, selection, 0);
    label(
        h,
        "O servidor pode permitir menos conexões. Retomadas usam os segmentos já salvos.",
        538,
        [25, 115, 565, 40],
    );
    checkbox(
        h,
        "Mostrar aviso quando um download terminar",
        532,
        [25, 168, 560, 27],
    );
    set_check(h, 532, (*APP).show_complete);
    checkbox(h, "Usar tema escuro", 533, [25, 206, 560, 27]);
    set_check(h, 533, (*APP).dark);
    checkbox(
        h,
        "Lembrar pasta escolhida para cada categoria",
        534,
        [25, 244, 560, 27],
    );
    set_check(h, 534, (*APP).remember_path);
    label(
        h,
        "Essas opções alteram apenas o FluxoDM. Não modificam configurações do Windows.",
        539,
        [25, 289, 560, 38],
    );
    button(h, "Salvar opções", 535, [230, 351, 170, 34]);
    button(h, "Cancelar", 536, [420, 351, 170, 34]);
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
    DrawTextW(dc, wide(s).as_ptr(), -1, &mut r, flags | 0x800);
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
unsafe fn icon(dc: Handle, h: Hwnd, id: u32, x: i32, y: i32, disabled: bool) {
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
    let Some(paths) = toolbar_icons::ICONS.get(index) else {
        return;
    };
    let size = sc(h, 32);
    let sx = sc(h, x - 2);
    let sy = sc(h, y - 2);
    let brush = CreateSolidBrush(c);
    let old_brush = SelectObject(dc, brush);
    let old_pen = SelectObject(dc, GetStockObject(8));
    let old_mode = SetPolyFillMode(dc, 1);
    for path in *paths {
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
    let color = if pressed || HOT == d.hwnd {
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
    fill(
        d.dc,
        d.rect,
        if ((100..=110).contains(&d.ctl_id) || d.ctl_id == 150) && !pressed && HOT != d.hwnd {
            bg
        } else {
            color
        },
    );
    if !(100..=110).contains(&d.ctl_id) && d.ctl_id != 150 {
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
    if (100..=110).contains(&d.ctl_id) || d.ctl_id == 150 {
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
unsafe fn paint(h: Hwnd) {
    let mut ps: Paint = zeroed();
    let target = BeginPaint(h, &mut ps);
    let mut r = Rect::default();
    GetClientRect(h, &mut r);
    let dc = CreateCompatibleDC(target);
    let bitmap = CreateCompatibleBitmap(target, r.right.max(1), r.bottom.max(1));
    let old = SelectObject(dc, bitmap);
    let (bg, _, _, _, border) = pal();
    fill(dc, r, bg);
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
}
unsafe fn context_menu() {
    let Some(d) = selected() else { return };
    let m = CreatePopupMenu();
    let file_exists = completed_local_file(&d).is_some();
    for (text, id, disabled) in [
        ("Abrir", 140, !file_exists),
        ("Abrir com...", 141, !file_exists),
        ("Abrir pasta", 142, !file_exists),
        ("Mover/Renomear", 143, true),
        ("Baixar novamente", 144, true),
        (
            "Continuar download",
            101,
            matches!(
                d.status,
                Status::Running | Status::Complete | Status::Stopping
            ),
        ),
        ("Parar download", 102, d.status != Status::Running),
        ("Atualizar endereço de download", 145, true),
        ("Remover da lista", 104, false),
        (
            "Mover para fila",
            146,
            !d.real
                || torrent_source(&d.url)
                || matches!(d.status, Status::Running | Status::Stopping),
        ),
        ("Propriedades", 120, false),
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
    match id {
        150 => {
            torrent_new_view();
            open_torrent();
        }
        600..=640 => {
            if queue_ui_commands(id, code) {
                return;
            }
        }
        146 => open_scheduler(),
        700..=719 => torrent_command(h, id),
        100 => {
            if !(*APP).closing {
                open_confirm();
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
        108 => queue_start((*APP).queue_plan.default_queue),
        109 => queue_stop((*APP).queue_plan.default_queue),
        104 => {
            if let Some(d) = selected() {
                let message = format!(
                    "Tem certeza que deseja excluir \"{}\" da lista de downloads?\n\nO arquivo baixado no disco NÃO será apagado.",
                    d.name
                );
                // MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2:
                // no destructive action unless the user explicitly chooses SIM.
                if MessageBoxW(
                    (*APP).main,
                    wide(&message).as_ptr(),
                    wide("Confirmar exclusão — FluxoDM").as_ptr(),
                    0x4 | 0x20 | 0x100,
                ) != 6
                {
                    return;
                }
                if torrent_source(&d.url) {
                    torrent_remove_id(d.id);
                } else if (*APP).jobs.get(&d.id).is_some_and(|j| j.worker.is_some()) {
                    stop_real((*APP).selection, true);
                    MessageBoxW(h, wide("Cancelamento solicitado. Aguarde a parada antes de remover. O arquivo parcial será preservado.").as_ptr(), wide("FluxoDM").as_ptr(), 0x40);
                } else {
                    close_window((*APP).progress);
                    close_window((*APP).complete);
                    (*APP).jobs.remove(&d.id);
                    (*APP).queue_plan.remove(d.id);
                    (*APP).queue_dirty = true;
                    (*APP).downloads.remove((*APP).selection);
                    (*APP).persistence_dirty = true;
                    (*APP).selection = 0;
                    rebuild_list();
                }
            }
        }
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
            (*APP).selection = 0;
            (*APP).persistence_dirty = true;
            rebuild_list();
        }
        106 => open_options(),
        107 => open_scheduler(),
        110 | 509 => {
            (*APP).dark = !(*APP).dark;
            theme();
            if let Err(e) = save_current_settings() {
                set_text(
                    item((*APP).main, 13),
                    &format!("Nao foi possivel salvar tema: {e}"),
                );
            }
        }
        120 => open_progress(),
        130 => {
            MessageBoxW(h,wide("FluxoDM v0.1.0\nDownloads HTTP/HTTPS segmentados, recuperação, filas com limites, categorias e agendamento local.\nAté 8 conexões por arquivo e validação de ETag forte para retomada.\nTorrent/Magnet experimental. Integração opcional Brave/Chrome/Edge por Native Messaging. Múltiplos torrents e Magnet integrados na lista principal, com sessões independentes e retomada manual.").as_ptr(),wide("Sobre FluxoDM").as_ptr(),0x40);
        }
        199 => request_shutdown(),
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
                    &format!("Falha ao salvar aviso de conclusao: {e}"),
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
        311 => accept_download(false),
        312 => accept_download(true),
        140..=142 | 410..=412 => selected_file_action(id, h),
        535 if h == (*APP).options => {
            let count = match SendMessageW(item(h, 531), 0x147, 0, 0) {
                0 => 1,
                1 => 2,
                2 => 4,
                3 => 8,
                _ => {
                    MessageBoxW(
                        h,
                        wide("Escolha 1, 2, 4 ou 8 conexoes.").as_ptr(),
                        wide("FluxoDM").as_ptr(),
                        0x30,
                    );
                    return;
                }
            };
            let settings = UserSettings {
                connections: count,
                show_complete: check(h, 532),
                dark: check(h, 533),
                remember_path: check(h, 534),
            };
            if (*APP).settings_blocked {
                MessageBoxW(h,wide("O arquivo de configuracoes esta danificado. Ele foi preservado; corrija-o antes de salvar.").as_ptr(),
                    wide("FluxoDM").as_ptr(),0x30);
                return;
            }
            if let Err(e) = write_user_settings(&(*APP).persistence_dir, settings) {
                MessageBoxW(
                    h,
                    wide(&format!("Erro ao salvar configuracoes: {e}")).as_ptr(),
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
                "Configuracoes salvas. Novos downloads usarao o numero escolhido de conexoes.",
            );
        }
        536 if h == (*APP).options => close_window(h),
        313 | 413 | 510 => close_window(h),
        414 => {
            (*APP).show_complete = !check(h, 414);
            if let Err(e) = save_current_settings() {
                set_text(
                    item((*APP).main, 13),
                    &format!("Falha ao salvar aviso de conclusao: {e}"),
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
                    &HEADS
                } else {
                    &["N.", "Baixado", "Informações"]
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
                    update_controls();
                }
            }
        }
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
    if data == 0 || (*APP).closing || !(*APP).confirm.is_null() {
        return 0;
    }
    let packet = &*(data as *const BrowserCopyData);
    if packet.id != 0xF107
        || packet.data.is_null()
        || packet.bytes < 4
        || packet.bytes > 2 * (crate::browser_bridge::MAX_URL as u32 + 1)
        || packet.bytes % 2 != 0
    {
        return 0;
    }
    let slice = std::slice::from_raw_parts(packet.data as *const u16, (packet.bytes / 2) as usize);
    if slice.last() != Some(&0) || slice[..slice.len() - 1].contains(&0) {
        return 0;
    }
    let Ok(url) = String::from_utf16(&slice[..slice.len() - 1]) else {
        return 0;
    };
    if !crate::browser_bridge::valid_url(&url) {
        return 0;
    }
    open_confirm();
    if (*APP).confirm.is_null() {
        return 0;
    }
    set_text(item((*APP).confirm, 301), &url);
    update_suggested_destination((*APP).confirm, &url);
    ShowWindow((*APP).confirm, 5);
    0xF107
}
unsafe extern "system" fn proc(h: Hwnd, m: u32, w: usize, l: isize) -> isize {
    if APP.is_null() {
        return DefWindowProcW(h, m, w, l);
    }
    match m {
        0xf => {
            paint(h);
            0
        }
        0x14 => 1,
        0x4a if h == (*APP).main => receive_browser_link(l),
        0x2c => {
            let d = &mut *(l as *mut MeasureItem);
            if d.kind == 1 && d.data != 0 {
                let info = &*(d.data as *const MenuLabel);
                d.width = sc(
                    h,
                    if info.top {
                        info.text.chars().count() as i32 * 8 + 16
                    } else {
                        (info.text.chars().count() as i32 * 8 + 40).max(230)
                    },
                ) as u32;
                d.height = sc(h, if info.top { 23 } else { 27 }) as u32;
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
            if h == (*APP).confirm && id == 301 && code == 0x300 {
                let url = get_text(item(h, 301));
                update_suggested_destination(h, &url);
            }
            command(h, id, code);
            0
        }
        0x4e => notify(l),
        0x133 | 0x134 | 0x135 | 0x138 => {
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
                layout_main();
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
            let r = &*(l as *const Rect);
            SetWindowPos(
                h,
                null_mut(),
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
                0x14,
            );
            make_font(h);
            for c in (*APP).controls.clone() {
                if c.parent == h {
                    MoveWindow(
                        c.h,
                        sc(h, c.r[0]),
                        sc(h, c.r[1]),
                        sc(h, c.r[2]),
                        sc(h, c.r[3]),
                        1,
                    );
                }
            }
            if h == (*APP).main {
                layout_main();
            }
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
                (*APP).shine = (*APP).shine.wrapping_add(1);
                let previous = progress_selected().map(|d| d.status);
                poll_real();
                poll_torrent();
                if (*APP).shine % 20 == 0 && (*APP).torrent_dirty && !(*APP).closing {
                    if let Err(e) = torrent_save() {
                        set_text(item(h, 13), &format!("Falha ao salvar torrents: {e}"));
                    }
                }
                if (*APP).shine % 20 == 0 {
                    queue_tick();
                }
                if (*APP).shine % 20 == 0 && (*APP).persistence_dirty && !(*APP).closing {
                    if let Err(e) = save_persisted_downloads() {
                        set_text(item(h, 13), &format!("Falha ao salvar histórico: {e}"));
                    }
                }
                if (*APP).shine % 20 == 0 && (*APP).queue_dirty && !(*APP).closing {
                    if let Err(e) = queue_save() {
                        set_text(item(h, 13), &format!("Falha ao salvar filas: {e}"));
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
            if let Some(i) = (*APP).fonts.iter().position(|(win, _)| *win == h) {
                let (_, f) = (*APP).fonts.remove(i);
                DeleteObject(f);
            }
            if h == (*APP).main {
                category_icons::release();
                KillTimer(h, 1);
                PostQuitMessage(0);
            }
            if h == (*APP).progress {
                (*APP).progress = null_mut();
                (*APP).connections = null_mut();
            }
            if h == (*APP).confirm {
                (*APP).confirm = null_mut();
                EnableWindow((*APP).main, 1);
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
            confirm: null_mut(),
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
            fonts: vec![],
            dark: true,
            bg: CreateSolidBrush(0x383838),
            edit_bg: CreateSolidBrush(0x303030),
            downloads: Vec::new(),
            selection: 0,
            active: 0,
            menu_labels: Vec::new(),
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
        queue_load();
        torrent_load();
        restore_user_settings();
        create_main();
        update_controls();
        if let Some(error) = &(*APP).persistence_error {
            let message = format!("O histórico anterior não pôde ser carregado: {error}\\n\\nO arquivo original foi preservado e a gravação automática está bloqueada para evitar perda dos dados.");
            MessageBoxW(
                (*APP).main,
                wide(&message).as_ptr(),
                wide("FluxoDM — histórico inválido").as_ptr(),
                0x30,
            );
        }
        if let Some(error) = &(*APP).torrent_error {
            let message=format!("Historico Torrent invalido: {error}\\nO arquivo foi preservado; gravacao automatica bloqueada.");
            MessageBoxW(
                (*APP).main,
                wide(&message).as_ptr(),
                wide("FluxoDM - Torrent").as_ptr(),
                0x30,
            );
        }
        if let Some(error) = &(*APP).settings_error {
            let message=format!("Configuracoes do FluxoDM invalidas: {error}\nO arquivo original foi preservado. Ajustes nao serao gravados ate correcao manual.");
            MessageBoxW(
                (*APP).main,
                wide(&message).as_ptr(),
                wide("FluxoDM - configuracoes").as_ptr(),
                0x30,
            );
        }
        if let Some(error) = &(*APP).queue_error {
            let message = format!("As filas anteriores não puderam ser carregadas: {error}\\nO arquivo original foi preservado e a gravação de filas foi bloqueada.");
            MessageBoxW(
                (*APP).main,
                wide(&message).as_ptr(),
                wide("FluxoDM — filas inválidas").as_ptr(),
                0x30,
            );
        }
        if startup_argument("--torrent").is_some() {
            open_torrent();
        }
        if startup_argument("--url").is_some() {
            open_confirm();
        }
        let mut m: Msg = zeroed();
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
            if m.message == 0x100 {
                let ctrl = GetKeyState(0x11) < 0;
                if ctrl && m.wp == 0x4e && (*APP).confirm.is_null() {
                    open_confirm();
                    continue;
                }
                if ctrl && m.wp == 0x54 {
                    command((*APP).main, 110, 0);
                    continue;
                }
                if ctrl && m.wp == 9 && !(*APP).progress.is_null() {
                    (*APP).tab = ((*APP).tab + 1) % 3;
                    tab_visibility();
                    continue;
                }
                if m.wp == 0x1b {
                    let h = if !(*APP).confirm.is_null() {
                        (*APP).confirm
                    } else if !(*APP).options.is_null() {
                        (*APP).options
                    } else if !(*APP).scheduler.is_null() {
                        (*APP).scheduler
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
                    if !(*APP).confirm.is_null() {
                        accept_download(true);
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
            let dialogs = [
                (*APP).confirm,
                (*APP).torrent_window,
                (*APP).progress,
                (*APP).complete,
                (*APP).options,
                (*APP).scheduler,
                (*APP).main,
            ];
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
    top: bool,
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
    r.left += sc((*APP).main, if info.top { 8 } else { 22 });
    r.right -= sc((*APP).main, 8);
    let old = SelectObject(d.dc, font((*APP).main));
    SetBkMode(d.dc, 1);
    SetTextColor(d.dc, if d.state & 6 != 0 { 0x777777 } else { fg });
    DrawTextW(d.dc, wide(&info.text).as_ptr(), -1, &mut r, 4 | 0x20);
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
    let current = get_text(item(h, 306));
    let current_path = std::path::Path::new(&current);
    let current_name = current_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("");
    let is_generated = current_name.starts_with("download-") && current_name.ends_with(".bin");
    let is_folder = current.ends_with(['\\', '/']);
    let is_suggested = SUGGESTED_DESTINATION.with(|s| s.borrow().as_deref() == Some(&current));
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
    let folder = if !is_folder && (is_generated || is_suggested) && preferred_folder.is_dir() {
        preferred_folder
    } else {
        original_folder
    };
    if folder.is_dir() {
        let candidate = folder.join(name);
        if !candidate.exists() {
            let mut part = candidate.as_os_str().to_os_string();
            part.push(".part");
            if !std::path::Path::new(&part).exists() {
                let suggestion = candidate.to_string_lossy().into_owned();
                set_text(item(h, 306), &suggestion);
                SUGGESTED_DESTINATION.with(|s| *s.borrow_mut() = Some(suggestion));
            }
        }
    }
}
#[cfg(test)]
mod filename_tests {
    use super::suggested_http_filename;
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
        Some("Informe uma URL HTTP ou HTTPS válida. Use o botão Magnet para torrents.")
    } else if !p.is_absolute() || p.file_name().is_none() || !p.parent().is_some_and(|p| p.is_dir())
    {
        Some("Use um caminho completo, com nome de arquivo, dentro de uma pasta existente.")
    } else if p.exists() || PathBuf::from(part).exists() {
        Some("O destino ou seu .part já existe. Escolha outro nome; nenhum arquivo será sobrescrito.")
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
            "Limite de downloads simultâneos atingido. A tarefa aguarda uma vaga na fila.",
        );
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
            let error="O servidor não forneceu ETag forte e tamanho para retomada segura. Parcial preservado; crie outro download com novo destino.";
            let item = &mut (&mut (*APP).downloads)[idx];
            item.status = Status::Error;
            item.error = error.into();
            MessageBoxW(
                (*APP).main,
                wide(error).as_ptr(),
                wide("Retomada indisponível").as_ptr(),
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
            "Existe parcial sem metadados válidos. Escolha outro destino para não sobrescrevê-lo.",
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
                wide(&format!("Não foi possível iniciar: {e}")).as_ptr(),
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
        d.status = if cancel {
            Status::Cancelled
        } else {
            Status::Paused
        };
        (*APP).persistence_dirty = true;
    }
}
unsafe fn sync_real_limit(idx: usize) {
    if let Some(d) = (&(*APP).downloads).get(idx) {
        if let Some(w) = (*APP).jobs.get(&d.id).and_then(|j| j.worker.as_ref()) {
            w.control.set_rate_limit(d.limit);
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
                                job.state = Some(state);
                                (*APP).persistence_dirty = true;
                            }
                            Err(e) => {
                                (d.parts, d.segment_lengths) = state.segment_snapshot();
                                d.total = state.total.unwrap_or(0);
                                d.total_known = state.total.is_some();
                                d.resumable = state.validator.is_some() && state.total.is_some();
                                job.state = Some(state);
                                d.status = Status::Error;
                                d.error = format!("{e} O parcial foi preservado, se criado.");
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
                    d.error = "A tarefa foi encerrada inesperadamente; parcial preservado.".into();
                    errors.push(d.error.clone());
                }
                job.worker = None;
                (*APP).persistence_dirty = true;
            }
        }
    }
    for error in errors {
        if !(*APP).closing {
            MessageBoxW(
                (*APP).main,
                wide(&error).as_ptr(),
                wide("Falha no download").as_ptr(),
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
    set_text((*APP).main, "FluxoDM — encerrando transferências...");
    set_text(
        item((*APP).main, 13),
        "Aguardando operações de rede terminarem; arquivos parciais serão preservados.",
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
include!("ui_settings.rs");
include!("ui_torrent.rs");
include!("ui_persistence.rs");
include!("ui_queues.rs");

mod category_icons {
    include!("category_icons.rs");
}

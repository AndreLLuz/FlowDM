// The header and owner-drawn rows share the exact client-width column edges.
unsafe fn torrent_content_columns(h: Hwnd, width: i32) -> [i32; 5] {
    let remaining = sc(h, 135).min(width / 5);
    let progress = sc(h, 190).min(width / 4);
    let size = sc(h, 135).min(width / 5);
    let name = width - size - progress - remaining;
    [0, name, name + size, name + size + progress, width]
}

// The content cells depend on the final width, so preserved pixels from the
// old geometry are invalid. Move all children before queuing a single repaint
// of the complete window, including the native list views and their headers.
unsafe fn torrent_place(h: Hwnd, id: i32, r: [i32; 4]) {
    let child = item(h, id);
    if let Some(control) = (*APP).controls.iter_mut().find(|c| c.h == child) {
        control.r = r;
    }
    SetWindowPos(child, null_mut(), sc(h, r[0]), sc(h, r[1]), sc(h, r[2]), sc(h, r[3]),
        0x0100 | 0x0008 | 0x0010 | 0x0004); // NOCOPYBITS | NOREDRAW | NOACTIVATE | NOZORDER
}

unsafe fn layout_torrent(h: Hwnd) {
    if IsIconic(h) != 0 || item(h, 719).is_null() { return; }
    let mut rect = Rect::default();
    GetClientRect(h, &mut rect);
    let scale = sc(h, 10000).max(1) as i64;
    let logical = |pixels: i32| (pixels as i64 * 10000 / scale) as i32;
    let dx = logical(rect.right) - 1160;
    let dy = logical(rect.bottom) - 780;
    let wide = (1060 + dx).max(600);
    let content_height = (110 + dy).max(45);
    torrent_place(h, 721, [20, 15, (1100 + dx).max(650), 191]);
    torrent_place(h, 700, [20, 214, (1100 + dx).max(650), 22]);
    torrent_place(h, 701, [20, 239, (850 + dx).max(400), 28]);
    torrent_place(h, 720, [885 + dx, 239, 235, 28]);
    torrent_place(h, 702, [20, 274, (1100 + dx).max(650), 22]);
    torrent_place(h, 703, [20, 298, (1100 + dx).max(650), 28]);
    for id in [723, 724, 725] { torrent_place(h, id, [35, 410, wide, (169 + dy).max(70)]); }
    torrent_place(h, 726, [35, 435, wide, (144 + dy).max(45)]);
    torrent_place(h, 727, [35, 410, wide, 22]);
    torrent_place(h, 706, [365, 414, (730 + dx).max(270), 22]);
    torrent_place(h, 707, [35, 468, wide, content_height]);
    // A permanently reserved scrollbar keeps headers aligned even with few rows.
    let mut list_rect = Rect::default();
    GetClientRect(item(h, 707), &mut list_rect);
    let edges = torrent_content_columns(h, list_rect.right);
    for col in 0..4 {
        SetWindowPos(item(h, 737 + col as i32), null_mut(), sc(h, 35) + 1 + edges[col], sc(h, 444),
            edges[col + 1] - edges[col], sc(h, 24), 0x0100 | 0x0008 | 0x0010 | 0x0004);
    }
    for (id, x, y, w, ht) in [
        (708,20,605,275,22), (709,265,605,130,22), (710,400,600,70,28),
        (711,480,605,120,22), (712,605,600,70,28), (728,685,605,45,22),
        (729,735,600,55,28), (713,810,600,120,30), (714,20,640,200,32),
        (715,240,640,140,32), (716,400,640,140,32),
    ] { torrent_place(h, id, [x, y + dy, w, ht]); }
    torrent_place(h, 717, [20, 682 + dy, (1100 + dx).max(650), 24]);
    torrent_place(h, 718, [20, 710 + dy, (930 + dx).max(500), 55]);
    torrent_place(h, 719, [960 + dx, 725 + dy, 160, 30]);
    // RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN. Let WM_PAINT coalesce
    // consecutive resize messages, with every child invalidated in full.
    redraw_options_window(h, null(), null_mut(), 0x0085);
}

unsafe fn torrent_content_depth_offset(h: Hwnd, row: &ContentRow, width: i32) -> i32 {
    let edges = torrent_content_columns(h, width);
    sc(h, 4 + row.depth.min(30) as i32 * 20).min((edges[1] - sc(h, 100)).max(sc(h, 4)))
}

#[repr(C)]
struct TorrentTabItem {
    mask: u32,
    state: u32,
    state_mask: u32,
    text: *mut u16,
    text_max: i32,
    image: i32,
    param: isize,
}

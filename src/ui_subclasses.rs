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

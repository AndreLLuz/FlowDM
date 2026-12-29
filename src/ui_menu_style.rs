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

struct MenuLabel {
    text: String,
    root: bool,
}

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

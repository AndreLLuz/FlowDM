unsafe fn pal() -> (u32, u32, u32, u32, u32) {
    if (*APP).dark {
        (0x383838, 0x202020, 0x181818, 0xf0f0f0, 0x777777)
    } else {
        (0xf0f0f0, 0xffffff, 0xe8e8e8, 0x161616, 0xaaaaaa)
    }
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

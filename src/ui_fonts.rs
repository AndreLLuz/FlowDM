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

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

#[derive(Clone, Copy)]
struct Control {
    h: Hwnd,
    parent: Hwnd,
    r: [i32; 4],
    locale_key: Option<&'static str>,
    ltr_alignment_mask: u32,
    ltr_alignment_bits: u32,
}

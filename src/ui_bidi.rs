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

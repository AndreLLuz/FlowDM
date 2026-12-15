#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateDIBitmap(dc: Handle, header: *const c_void, init: u32, bits: *const c_void, info: *const c_void, usage: u32) -> Handle;
}
unsafe fn support_qr(h: Hwnd, id: i32, rect: [i32;4], bmp: &[u8]) {
    let child = ctrl(h, "STATIC", "", id, 0x0e | 0x40, rect);
    let offset = u32::from_le_bytes(bmp[10..14].try_into().unwrap()) as usize;
    let dc = GetDC(h);
    let bitmap = CreateDIBitmap(dc, bmp.as_ptr().add(14).cast(), 4, bmp.as_ptr().add(offset).cast(), bmp.as_ptr().add(14).cast(), 0);
    ReleaseDC(h, dc);
    if !bitmap.is_null() { SendMessageW(child, 0x172, 0, bitmap as isize); }
}
unsafe fn support_release(h: Hwnd) {
    for id in [1414,1423,1415,1421] {
        let child = item(h,id);
        if !child.is_null() {
            let bitmap = SendMessageW(child, 0x172, 0, 0) as Handle;
            if !bitmap.is_null() { DeleteObject(bitmap); }
        }
    }
}
unsafe fn support_open() {
    if !(*APP).support_window.is_null() {
        ShowWindow((*APP).support_window, 9);
        SetForegroundWindow((*APP).support_window);
        return;
    }
    let lang = (*APP).language;
    let h = window(help_text(lang, "Apoie o FluxoDM", "Support FluxoDM"), 620, 630, (*APP).main, false);
    if h.is_null() { return; }
    (*APP).support_window = h;
    let icon = ctrl(h, "STATIC", "", 1410, 3, [24, 24, 60, 60]);
    SendMessageW(icon, 0x170, LoadIconW(GetModuleHandleW(null()), 1usize as *const u16) as usize, 0);
    label(h, help_text(lang, "Apoie o desenvolvimento do FluxoDM", "Support FluxoDM development"), 1411, [94, 25, 490, 28]);
    label(h, help_text(lang, "Sua contribuição é voluntária. Nenhuma função exige pagamento.", "Contributions are voluntary. No feature requires payment."), 1412, [94, 56, 490, 44]);
    ctrl(h, "STATIC", help_text(lang, "Ajude a manter o projeto e a melhorar o gerenciador de downloads.", "Help maintain the project and improve the download manager."), 1413, 1 | 0x80, [24, 108, 565, 48]);
    support_qr(h, 1415, [35, 140, 240, 52], include_bytes!("../assets/support/pix-logo.bmp"));
    support_qr(h, 1414, [35, 200, 240, 240], include_bytes!("../assets/support/pix.bmp"));
    support_qr(h, 1421, [330, 140, 240, 52], include_bytes!("../assets/support/paypal-logo.bmp"));
    support_qr(h, 1423, [330, 200, 240, 240], include_bytes!("../assets/support/paypal.bmp"));
    button(h, help_text(lang, "Copiar chave PIX", "Copy PIX key"), 1417, [24, 450, 260, 32]);
    label(h, help_text(lang, "Escaneie o QR Code com o PayPal.", "Scan the QR code with PayPal."), 1422, [320, 450, 265, 40]);
    ctrl(h, "STATIC", help_text(lang, "Você também pode colaborar com sugestões e relatos de erros.", "You can also contribute suggestions and bug reports."), 1418, 1 | 0x80, [24, 495, 565, 44]);
    button(h, "GitHub", 1419, [24, 545, 145, 34]);
    button(h, help_text(lang, "Fechar", "Close"), 1420, [450, 545, 135, 34]);
    ShowWindow(h, 5);
}
unsafe fn support_command(h: Hwnd, id: i32) -> bool {
    let lang = (*APP).language;
    match id {
        1400 if h == (*APP).main => support_open(),
        1401 if h == (*APP).main => help_open_url(FLUXODM_ISSUES),
        1402 if h == (*APP).main => {
            MessageBoxW(h, wide(help_text(lang, "Obrigado a todos que utilizam, testam e ajudam a melhorar o FluxoDM. Cada sugestão e relato de erro contribui para o desenvolvimento do projeto.", "Thank you to everyone who uses, tests and helps improve FluxoDM. Every suggestion and bug report contributes to the project.")).as_ptr(), wide(help_text(lang, "Agradecimentos", "Acknowledgments")).as_ptr(), 0x40);
        }
        1417 if h == (*APP).support_window => {
            let ok = copy_support_text("b4e7436b-2eae-4371-86aa-02e5bd4ebaa3");
            MessageBoxW(h, wide(if ok { help_text(lang, "Chave PIX copiada.", "PIX key copied.") } else { help_text(lang, "Não foi possível copiar a chave PIX.", "Could not copy PIX key.") }).as_ptr(), wide("FluxoDM").as_ptr(), if ok { 0x40 } else { 0x30 });
        }
        1419 if h == (*APP).support_window => help_open_url(FLUXODM_GITHUB),
        1420 if h == (*APP).support_window => close_window(h),
        _ => return false,
    }
    true
}
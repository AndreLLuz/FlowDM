unsafe fn draw_server_flag(dc: Handle, h: Hwnd, code: [u8; 2]) {
    let Some((width, height, pixels)) = crate::server_location::flag(code) else {
        return;
    };
    let shown_width = (width * 14 / height).min(24) as i32;
    let rect = boxr(h, 200, 246, shown_width, 14);
    let bitmap: Vec<u32> = pixels
        .chunks_exact(3)
        .map(|p| u32::from(p[2]) | (u32::from(p[1]) << 8) | (u32::from(p[0]) << 16))
        .collect();
    // BITMAPINFOHEADER: 32-bit top-down pixel array, no palette.
    let info: [i32; 10] = [
        40,
        width as i32,
        -(height as i32),
        0x00200001,
        0,
        0,
        0,
        0,
        0,
        0,
    ];
    #[link(name = "gdi32")]
    extern "system" {
        fn StretchDIBits(
            dc: Handle,
            x: i32,
            y: i32,
            w: i32,
            h: i32,
            sx: i32,
            sy: i32,
            sw: i32,
            sh: i32,
            bits: *const c_void,
            info: *const c_void,
            usage: u32,
            rop: u32,
        ) -> i32;
    }
    StretchDIBits(
        dc,
        rect.left,
        rect.top,
        rect.right - rect.left,
        rect.bottom - rect.top,
        0,
        0,
        width as i32,
        height as i32,
        bitmap.as_ptr().cast(),
        info.as_ptr().cast(),
        0,
        0x00cc0020,
    );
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
        let (main_width, main_height) = client(h);
        let footer_top = (main_height - MAIN_FOOTER_HEIGHT).max(0);
        let footer_color = if (*APP).dark { 0x303030 } else { 0xe8e8e8 };
        fill(
            dc,
            boxr(h, 0, footer_top, main_width, MAIN_FOOTER_HEIGHT),
            footer_color,
        );
        fill(
            dc,
            boxr(h, 0, (footer_top - 1).max(0), main_width, 1),
            border,
        );
    }
    if h == (*APP).options && (*APP).options_tab == 0 {
        frame(dc, boxr(h, 32, 239, 456, 194), border);
    }
    if h == (*APP).options && (*APP).options_tab == 3 {
        for y in [106, 275, 355, 434, 515] {
            fill(dc, boxr(h, 28, y, 466, 1), border);
        }
    }
    if h == (*APP).options && (*APP).options_tab == 4 {
        fill(dc, boxr(h, 28, 107, 466, 1), border);
        frame(dc, boxr(h, 18, 116, 486, 268), border);
        frame(dc, boxr(h, 18, 398, 486, 126), border);
        fill(dc, boxr(h, 28, 162, 466, 1), border);
    }
    if h == (*APP).options && (*APP).options_tab == 5 {
        for y in [171, 204, 237, 299, 526] {
            fill(dc, boxr(h, 28, y, 447, 1), border);
        }
        frame(dc, boxr(h, 32, 444, 451, 82), border);
    }
    if h == (*APP).options && (*APP).options_tab == 6 {
        fill(dc, boxr(h, 28, 108, 466, 1), border);
    }
    if h == (*APP).options && (*APP).options_tab == 7 {
        fill(dc, boxr(h, 28, 108, 466, 1), border);
        frame(dc, boxr(h, 28, 168, 466, 210), border);
        frame(dc, boxr(h, 28, 407, 466, 101), border);
    }
    if h == (*APP).options && (*APP).options_tab == 8 {
        fill(dc, boxr(h, 28, 108, 466, 1), border);
        frame(dc, boxr(h, 18, 138, 486, 370), border);
    }
    if h == (*APP).scheduler {
        fill(dc, boxr(h, 229, 13, 1, 536), border);
        if (*APP).scheduler_page != 2 {
            frame(dc, boxr(h, 237, 65, 534, 457), border);
        }
        if (*APP).scheduler_page == 0 {
            for y in [102, 142, 294, 369] {
                fill(dc, boxr(h, 248, y, 509, 1), border);
            }
        }
    }
    if h == (*APP).proxy_advanced_window {
        for y in [12, 103, 194] {
            frame(dc, boxr(h, 12, y, 425, 76), border);
        }
        frame(dc, boxr(h, 12, 285, 425, 170), border);
        fill(dc, boxr(h, 12, 497, 425, 1), border);
    }
    if h == (*APP).progress {
        let (window_width, _) = progress_dimensions(h);
        let bar_width = window_width - 40;
        frame(dc, boxr(h, 20, 37, bar_width, 239), border);
        if let Some(d) = progress_selected() {
            if (*APP).tab == 0 && d.real {
                if let Some(host) = crate::server_location::host(&d.url) {
                    if let crate::server_location::Location::Country(code) =
                        crate::server_location::lookup(&host)
                    {
                        draw_server_flag(dc, h, code);
                    }
                }
            }
            let progress = boxr(h, 20, 289, bar_width, 24);
            fill(dc, progress, 0xe6e6e6);
            let width = ((bar_width - 2) as f64 * d.fraction().clamp(0.0, 1.0)).floor() as i32;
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
                let map = boxr(h, 20, 394, bar_width, 10);
                fill(dc, map, 0xe6e6e6);
                let count = if d.real {
                    d.segment_lengths.iter().filter(|&&n| n > 0).count().max(1)
                } else {
                    8
                };
                for i in 0..count {
                    let slot = (bar_width - 2) / count as i32;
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

unsafe fn fill(dc: Handle, r: Rect, color: u32) {
    let b = CreateSolidBrush(color);
    FillRect(dc, &r, b);
    DeleteObject(b);
}
unsafe fn draw_queue_folder(dc: Handle, h: Hwnd, x: i32, y: i32, green: bool) {
    // GDI COLORREF values are stored in BGR order.
    let (outline, paper, highlight) = if green {
        (0x368c39, 0x88df8e, 0xc8f5cb)
    } else {
        (0x278ac1, 0x6bd6ff, 0xaaedff)
    };
    for offset in [0, 2, 4] {
        let rect = |left, top, right, bottom| Rect {
            left: x + sc(h, offset + left),
            top: y + sc(h, offset + top),
            right: x + sc(h, offset + right),
            bottom: y + sc(h, offset + bottom),
        };
        fill(dc, rect(0, 0, 6, 4), outline);
        fill(dc, rect(1, 1, 5, 3), highlight);
        fill(dc, rect(0, 2, 13, 12), outline);
        fill(dc, rect(1, 3, 12, 11), paper);
        fill(dc, rect(1, 3, 12, 4), highlight);
    }
}
unsafe fn draw_queue_item(d: &DrawItem) {
    let h = d.hwnd;
    let (_, bg, _, fg, _) = pal();
    let selected = d.state & 1 != 0;
    let back = if selected { 0x00d77800 } else { bg };
    let text_color = if selected { 0x00ffffff } else { fg };
    fill(d.dc, d.rect, back);
    if d.item_id == u32::MAX {
        return;
    }
    let len = SendMessageW(h, 0x18a, d.item_id as usize, 0);
    if len < 0 {
        return;
    }
    let len = len as usize;
    let mut chars = vec![0u16; len + 1];
    SendMessageW(h, 0x189, d.item_id as usize, chars.as_mut_ptr() as isize);
    let text = String::from_utf16_lossy(&chars[..len]);
    let queue_id = (&(*APP).queue_plan.queues)
        .get(d.item_id as usize)
        .map(|q| q.id);
    let x = d.rect.left + sc(h, 3);
    let y = d.rect.top + (d.rect.bottom - d.rect.top - sc(h, 16)).max(0) / 2;
    draw_queue_folder(d.dc, h, x, y, queue_id == Some(2));
    if queue_id.is_none() {
        let left = x + sc(h, 8);
        let top = y + sc(h, 7);
        let pen = CreatePen(0, sc(h, 2), 0x002020d8);
        let old = SelectObject(d.dc, pen);
        MoveToEx(d.dc, left, top, null_mut());
        LineTo(d.dc, left + sc(h, 9), top + sc(h, 9));
        MoveToEx(d.dc, left + sc(h, 9), top, null_mut());
        LineTo(d.dc, left, top + sc(h, 9));
        SelectObject(d.dc, old);
        DeleteObject(pen);
    }
    draw_text(
        d.dc,
        h,
        &text,
        Rect {
            left: d.rect.left + sc(h, 24),
            top: d.rect.top,
            right: d.rect.right - sc(h, 2),
            bottom: d.rect.bottom,
        },
        text_color,
        0x20 | 0x4 | 0x8000,
    );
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
    // DT_RTLREADING changes reading direction, not the caller's alignment.
    let rtl_flags = text_reading_flags(s);
    DrawTextW(dc, wide(s).as_ptr(), -1, &mut r, flags | 0x800 | rtl_flags);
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
unsafe fn github_icon(dc: Handle, h: Hwnd, x: i32, y: i32, disabled: bool) {
    // Contorno vetorial extraido do SVG fornecido pelo usuario.
    const CONTOUR: &[(i32, i32)] = &[
        (3438, 1250),
        (2578, 1719),
        (1875, 2344),
        (1094, 3672),
        (938, 4219),
        (859, 5312),
        (1172, 6641),
        (1719, 7578),
        (2422, 8281),
        (3516, 8906),
        (3828, 8906),
        (3906, 8828),
        (3906, 8047),
        (3047, 8047),
        (2578, 7656),
        (2422, 7266),
        (1875, 6719),
        (2266, 6641),
        (2578, 6797),
        (2891, 7266),
        (3281, 7500),
        (3906, 7422),
        (3984, 7109),
        (4141, 6875),
        (3750, 6875),
        (3047, 6562),
        (2578, 6094),
        (2422, 5781),
        (2266, 4766),
        (2422, 4141),
        (2734, 3750),
        (2656, 3594),
        (2656, 2891),
        (2734, 2734),
        (2969, 2578),
        (3438, 2734),
        (3906, 3047),
        (4531, 2891),
        (5391, 2891),
        (6016, 3047),
        (6641, 2656),
        (7031, 2578),
        (7266, 2891),
        (7266, 3594),
        (7188, 3750),
        (7500, 4141),
        (7656, 5000),
        (7578, 5078),
        (7578, 5547),
        (7344, 6094),
        (6875, 6562),
        (6172, 6875),
        (5781, 6875),
        (6016, 7344),
        (6016, 8828),
        (6406, 8906),
        (7422, 8359),
        (8203, 7578),
        (8750, 6641),
        (9062, 5312),
        (8984, 4219),
        (8828, 3672),
        (8047, 2344),
        (7344, 1719),
        (6484, 1250),
        (5703, 1016),
        (4297, 1016),
    ];
    let size = sc(h, 32);
    let sx = sc(h, x - 2);
    let sy = sc(h, y - 2);
    let points: Vec<Point> = CONTOUR
        .iter()
        .map(|&(px, py)| Point {
            x: sx + (px * size + 5000) / 10000,
            y: sy + (py * size + 5000) / 10000,
        })
        .collect();
    let brush = CreateSolidBrush(if disabled {
        0x777777
    } else {
        rgb(190, 190, 190)
    });
    let old_brush = SelectObject(dc, brush);
    let old_pen = SelectObject(dc, GetStockObject(8));
    PolyPolygon(dc, points.as_ptr(), [points.len() as i32].as_ptr(), 1);
    SelectObject(dc, old_pen);
    SelectObject(dc, old_brush);
    DeleteObject(brush);
}
unsafe fn icon(dc: Handle, h: Hwnd, id: u32, x: i32, y: i32, disabled: bool) {
    if id == 112 {
        const MASK: [u32; 32] = [
            0, 0, 32768, 32768, 32768, 36864, 36864, 102400, 110592, 77824, 73728, 90112, 106496,
            45056, 0, 33554416, 117440528, 251658256, 159383600, 226492464, 226492464, 113246304,
            130023520, 65011904, 3146112, 1836800, 523264, 126976, 4194176, 4194176, 0, 0,
        ];
        let brush = CreateSolidBrush(if disabled {
            0x777777
        } else {
            rgb(190, 190, 190)
        });
        for (row, mask) in MASK.iter().enumerate() {
            for col in 0..32 {
                if mask & (1u32 << col) != 0 {
                    let r = Rect {
                        left: sc(h, x - 2 + col),
                        top: sc(h, y - 2 + row as i32),
                        right: sc(h, x - 1 + col),
                        bottom: sc(h, y - 1 + row as i32),
                    };
                    FillRect(dc, &r, brush);
                }
            }
        }
        DeleteObject(brush);
        return;
    }
    if id == 111 {
        github_icon(dc, h, x, y, disabled);
        return;
    }
    let colors = [
        rgb(92, 182, 164),
        rgb(172, 192, 200),
        rgb(141, 130, 208),
        rgb(210, 121, 151),
        if (*APP).dark {
            rgb(255, 126, 105)
        } else {
            rgb(195, 66, 53)
        },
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
    let paths = if id == 105 {
        toolbar_icons::COMPLETED_ICON
    } else if let Some(paths) = toolbar_icons::ICONS.get(index) {
        *paths
    } else {
        return;
    };
    let size = sc(h, 32);
    let sx = sc(h, x - 2);
    let sy = sc(h, y - 2);
    let brush = CreateSolidBrush(c);
    let old_brush = SelectObject(dc, brush);
    let old_pen = SelectObject(dc, GetStockObject(8));
    let old_mode = SetPolyFillMode(dc, 1);
    for path in paths {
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
    let is_arrow = matches!(d.ctl_id, 113 | 114);
    let is_toolbar = (100..=114).contains(&d.ctl_id) || d.ctl_id == 150;
    let hovered = HOT == d.hwnd && !disabled;
    let color = if is_toolbar {
        if disabled {
            bg
        } else if pressed {
            if (*APP).dark {
                0x494949
            } else {
                0xc6d7e5
            }
        } else if hovered {
            if (*APP).dark {
                0x383f4a
            } else {
                0xe5eff8
            }
        } else {
            bg
        }
    } else if pressed || hovered {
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
    fill(d.dc, d.rect, color);
    if is_toolbar && (hovered || pressed && !disabled) {
        let mut inset = d.rect;
        let margin = sc(parent, 1);
        inset.left += margin;
        inset.top += margin;
        inset.right -= margin;
        inset.bottom -= margin;
        frame(d.dc, inset, if (*APP).dark { 0x66605a } else { 0xd2ae86 });
    }
    if !is_toolbar {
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
    if d.ctl_id == 203 && parent == (*APP).progress {
        let extent = sc(parent, 16).max(1).min(d.rect.bottom - d.rect.top - 2);
        let icon_x = d.rect.right - sc(parent, 7) - extent;
        let icon_y = (d.rect.top + d.rect.bottom - extent) / 2;
        let mut text_rect = d.rect;
        text_rect.left += sc(parent, 4);
        text_rect.right = icon_x - sc(parent, 4);
        draw_text(
            d.dc,
            parent,
            &text,
            text_rect,
            if disabled { 0x777777 } else { fg },
            1 | 4 | 0x20 | 0x8000,
        );
        let icon = LoadIconW(GetModuleHandleW(null()), 3usize as *const u16);
        if !icon.is_null() {
            DrawIconEx(d.dc, icon_x, icon_y, icon, extent, extent, 0, null_mut(), 3);
        }
    } else if is_arrow {
        let center = (d.rect.left + d.rect.right) / 2;
        let top = d.rect.top + sc(parent, 30);
        let half = sc(parent, 3).max(2);
        let points = [
            Point {
                x: center - half,
                y: top,
            },
            Point {
                x: center + half,
                y: top,
            },
            Point {
                x: center,
                y: top + sc(parent, 4),
            },
        ];
        let brush = CreateSolidBrush(fg);
        let old_brush = SelectObject(d.dc, brush);
        let old_pen = SelectObject(d.dc, GetStockObject(8));
        PolyPolygon(d.dc, points.as_ptr(), [3].as_ptr(), 1);
        SelectObject(d.dc, old_pen);
        SelectObject(d.dc, old_brush);
        DeleteObject(brush);
    } else if is_toolbar {
        let (button_width, _) = client(d.hwnd);
        icon(
            d.dc,
            parent,
            d.ctl_id,
            (button_width - 32) / 2 + 2,
            6,
            disabled,
        );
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

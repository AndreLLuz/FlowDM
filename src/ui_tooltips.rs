// Native Win32 tooltip control: rectangular tooltip, light background, dark text,
// Windows drop shadow, 600 ms initial delay and 15 s auto-dismissal.
unsafe fn init_toolbar_tooltips() {
    let owner = (*APP).main;
    let tooltip = CreateWindowExW(
        0x8, // WS_EX_TOPMOST
        wide("tooltips_class32").as_ptr(),
        wide("").as_ptr(),
        0x80000000 | 0x1 | 0x2, // WS_POPUP | TTS_ALWAYSTIP | TTS_NOPREFIX
        0,
        0,
        0,
        0,
        owner,
        null_mut(),
        GetModuleHandleW(null()),
        null_mut(),
    );
    if tooltip.is_null() {
        return;
    }
    (*APP).tooltip_window = tooltip;
    // Let the native Windows tooltip renderer provide readable themed text and borders.
    SendMessageW(tooltip, 0x413, 0, 0xf0f0f0); // TTM_SETTIPBKCOLOR
    SendMessageW(tooltip, 0x414, 0, 0x111111); // TTM_SETTIPTEXTCOLOR
    SendMessageW(tooltip, 0x418, 0, sc(owner, 610) as isize); // TTM_SETMAXTIPWIDTH
    let margin = Rect {
        left: sc(owner, 6),
        top: sc(owner, 4),
        right: sc(owner, 6),
        bottom: sc(owner, 4),
    };
    SendMessageW(tooltip, 0x41a, 0, &margin as *const _ as isize); // TTM_SETMARGIN
    SendMessageW(tooltip, 0x403, 3, 600); // TTM_SETDELAYTIME, TTDT_INITIAL
    SendMessageW(tooltip, 0x403, 2, 15_000); // TTM_SETDELAYTIME, TTDT_AUTOPOP
    for id in TOOLTIP_BUTTON_IDS {
        let child = item(owner, id);
        if child.is_null() {
            continue;
        }
        let mut content: Box<[u16]> = wide(toolbar_tooltip((*APP).language, id)).into_boxed_slice();
        let tool = TooltipToolInfo {
            size: size_of::<TooltipToolInfo>() as u32,
            flags: 0x1 | 0x10, // TTF_IDISHWND | TTF_SUBCLASS
            owner,
            id: child as usize,
            rect: Rect::default(),
            instance: null_mut(),
            text: content.as_mut_ptr(),
            data: 0,
            reserved: null_mut(),
        };
        if SendMessageW(tooltip, 0x432, 0, &tool as *const _ as isize) != 0 {
            (*APP).tooltip_strings.push(content);
        }
    }
}

// Disabled child windows do not receive mouse messages. Track their bounds
// from the existing UI timer without enabling them or changing their actions.
unsafe fn poll_disabled_tooltip() {
    let owner = (*APP).main;
    let tip = (*APP).tooltip_window;
    if tip.is_null() {
        return;
    }
    let mut point = Point::default();
    let mut target = null_mut();
    if GetCursorPos(&mut point) != 0 && WindowFromPoint(point) == owner {
        for id in TOOLTIP_BUTTON_IDS {
            let child = item(owner, id);
            let mut r = Rect::default();
            if !child.is_null()
                && IsWindowEnabled(child) == 0
                && GetWindowRect(child, &mut r) != 0
                && point.x >= r.left
                && point.x < r.right
                && point.y >= r.top
                && point.y < r.bottom
            {
                target = child;
                break;
            }
        }
    }
    let mut tool = TooltipToolInfo {
        size: size_of::<TooltipToolInfo>() as u32,
        flags: 0x20 | 0x80, // TTF_TRACK | TTF_ABSOLUTE
        owner,
        id: 9001,
        rect: Rect::default(),
        instance: null_mut(),
        text: null_mut(),
        data: 0,
        reserved: null_mut(),
    };
    if target != (*APP).disabled_tip {
        if (*APP).disabled_tip_ticks >= 12 && (*APP).disabled_tip_ticks < 312 {
            SendMessageW(tip, 0x411, 0, &tool as *const _ as isize);
            SendMessageW(tip, 0x433, 0, &tool as *const _ as isize);
        }
        (*APP).disabled_tip = target;
        (*APP).disabled_tip_ticks = 0;
    }
    if target.is_null() {
        return;
    }
    (*APP).disabled_tip_ticks = (*APP).disabled_tip_ticks.saturating_add(1);
    if (*APP).disabled_tip_ticks == 12 {
        if let Some(id) = TOOLTIP_BUTTON_IDS
            .iter()
            .copied()
            .find(|id| item(owner, *id) == target)
        {
            (*APP).disabled_tip_text =
                wide(toolbar_tooltip((*APP).language, id)).into_boxed_slice();
            tool.text = (*APP).disabled_tip_text.as_mut_ptr();
            SendMessageW(tip, 0x432, 0, &tool as *const _ as isize);
            let pos = ((point.x as u16 as u32) | (((point.y + sc(owner, 18)) as u16 as u32) << 16))
                as isize;
            SendMessageW(tip, 0x412, 0, pos);
            SendMessageW(tip, 0x411, 1, &tool as *const _ as isize);
        }
    } else if (*APP).disabled_tip_ticks == 312 {
        SendMessageW(tip, 0x411, 0, &tool as *const _ as isize);
        SendMessageW(tip, 0x433, 0, &tool as *const _ as isize);
    }
}

unsafe fn refresh_toolbar_tooltips() {
    let tooltip = (*APP).tooltip_window;
    if tooltip.is_null() {
        return;
    }
    SendMessageW(tooltip, 0x41c, 0, 0); // TTM_POP: hide old-language text
    for (index, id) in TOOLTIP_BUTTON_IDS.iter().enumerate() {
        let child = item((*APP).main, *id);
        if child.is_null() || index >= (*APP).tooltip_strings.len() {
            continue;
        }
        let mut content: Box<[u16]> =
            wide(toolbar_tooltip((*APP).language, *id)).into_boxed_slice();
        let tool = TooltipToolInfo {
            size: size_of::<TooltipToolInfo>() as u32,
            flags: 0x1 | 0x10,
            owner: (*APP).main,
            id: child as usize,
            rect: Rect::default(),
            instance: null_mut(),
            text: content.as_mut_ptr(),
            data: 0,
            reserved: null_mut(),
        };
        SendMessageW(tooltip, 0x439, 0, &tool as *const _ as isize); // TTM_UPDATETIPTEXTW
        (&mut (*APP).tooltip_strings)[index] = content;
    }
}

const TOOLTIP_BUTTON_IDS: [i32; 14] = [
    100, 101, 102, 103, 104, 105, 106, 107, 108, 109, 110, 150, 111, 112,
];

#[repr(C)]
struct TooltipToolInfo {
    size: u32,
    flags: u32,
    owner: Hwnd,
    id: usize,
    rect: Rect,
    instance: Handle,
    text: *mut u16,
    data: isize,
    reserved: *mut c_void,
}

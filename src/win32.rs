#![allow(non_snake_case, dead_code)]
use std::ffi::c_void;
pub type Handle = *mut c_void;
pub type Hwnd = Handle;
pub type Proc = unsafe extern "system" fn(Hwnd, u32, usize, isize) -> isize;
#[repr(C)]
#[derive(Default, Clone, Copy)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}
#[repr(C)]
#[derive(Default, Clone, Copy)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}
#[repr(C)]
pub struct MonitorInfo {
    pub size: u32,
    pub monitor: Rect,
    pub work: Rect,
    pub flags: u32,
}
#[repr(C)]
pub struct WndClass {
    pub style: u32,
    pub proc: Option<Proc>,
    pub cls: i32,
    pub wnd: i32,
    pub instance: Handle,
    pub icon: Handle,
    pub cursor: Handle,
    pub background: Handle,
    pub menu: *const u16,
    pub name: *const u16,
}
#[repr(C)]
pub struct Msg {
    pub hwnd: Hwnd,
    pub message: u32,
    pub wp: usize,
    pub lp: isize,
    pub time: u32,
    pub pt: Point,
    pub private: u32,
}
#[repr(C)]
pub struct Paint {
    pub dc: Handle,
    pub erase: i32,
    pub rect: Rect,
    pub restore: i32,
    pub inc: i32,
    pub reserved: [u8; 32],
}
#[repr(C)]
pub struct InitControls {
    pub size: u32,
    pub flags: u32,
}
#[repr(C)]
pub struct NmHdr {
    pub hwnd: Hwnd,
    pub id: usize,
    pub code: u32,
}
#[repr(C)]
pub struct CustomDraw {
    pub hdr: NmHdr,
    pub stage: u32,
    pub dc: Handle,
    pub rect: Rect,
    pub item: usize,
    pub state: u32,
    pub param: isize,
}
#[repr(C)]
pub struct LvCustomDraw {
    pub base: CustomDraw,
    pub text: u32,
    pub background: u32,
    pub sub: i32,
    pub item_type: u32,
    pub face: u32,
    pub icon_effect: i32,
    pub icon_phase: i32,
    pub part: i32,
    pub state: i32,
    pub text_rect: Rect,
    pub align: u32,
}
#[repr(C)]
pub struct DrawItem {
    pub ctl_type: u32,
    pub ctl_id: u32,
    pub item_id: u32,
    pub action: u32,
    pub state: u32,
    pub hwnd: Hwnd,
    pub dc: Handle,
    pub rect: Rect,
    pub data: usize,
}
#[repr(C)]
pub struct LvColumn {
    pub mask: u32,
    pub fmt: i32,
    pub width: i32,
    pub text: *mut u16,
    pub text_max: i32,
    pub sub: i32,
    pub image: i32,
    pub order: i32,
    pub min: i32,
    pub default: i32,
    pub ideal: i32,
}
#[repr(C)]
pub struct LvItem {
    pub mask: u32,
    pub item: i32,
    pub sub: i32,
    pub state: u32,
    pub state_mask: u32,
    pub text: *mut u16,
    pub text_max: i32,
    pub image: i32,
    pub param: isize,
    pub indent: i32,
    pub group: i32,
    pub columns: u32,
    pub cols: *mut u32,
    pub formats: *mut i32,
    pub group_index: i32,
}
#[repr(C)]
pub struct TvItem {
    pub mask: u32,
    pub item: Handle,
    pub state: u32,
    pub state_mask: u32,
    pub text: *mut u16,
    pub text_max: i32,
    pub image: i32,
    pub selected_image: i32,
    pub children: i32,
    pub param: isize,
}
#[repr(C)]
pub struct TvInsert {
    pub parent: Handle,
    pub after: Handle,
    pub item: TvItem,
}
#[repr(C)]
pub struct NmTree {
    pub hdr: NmHdr,
    pub action: u32,
    pub old: TvItem,
    pub new: TvItem,
    pub drag: Point,
}
#[repr(C)]
pub struct MinMax {
    pub reserved: Point,
    pub max: Point,
    pub max_pos: Point,
    pub min_track: Point,
    pub max_track: Point,
}
#[link(name = "user32")]
extern "system" {
    pub fn RegisterClassW(c: *const WndClass) -> u16;
    pub fn LoadIconW(instance: Handle, name: *const u16) -> Handle;
    pub fn DrawIconEx(
        dc: Handle,
        x: i32,
        y: i32,
        icon: Handle,
        cx: i32,
        cy: i32,
        step: u32,
        brush: Handle,
        flags: u32,
    ) -> i32;
    pub fn CreateWindowExW(
        ex: u32,
        c: *const u16,
        t: *const u16,
        style: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: Hwnd,
        menu: Handle,
        instance: Handle,
        param: *mut c_void,
    ) -> Hwnd;
    pub fn DefWindowProcW(h: Hwnd, m: u32, w: usize, l: isize) -> isize;
    pub fn GetMessageW(m: *mut Msg, h: Hwnd, min: u32, max: u32) -> i32;
    pub fn TranslateMessage(m: *const Msg) -> i32;
    pub fn DispatchMessageW(m: *const Msg) -> isize;
    pub fn IsDialogMessageW(h: Hwnd, m: *mut Msg) -> i32;
    pub fn ShowWindow(h: Hwnd, c: i32) -> i32;
    pub fn UpdateWindow(h: Hwnd) -> i32;
    pub fn DestroyWindow(h: Hwnd) -> i32;
    pub fn PostQuitMessage(c: i32);
    pub fn BeginPaint(h: Hwnd, p: *mut Paint) -> Handle;
    pub fn EndPaint(h: Hwnd, p: *const Paint) -> i32;
    pub fn FillRect(dc: Handle, r: *const Rect, b: Handle) -> i32;
    pub fn FrameRect(dc: Handle, r: *const Rect, b: Handle) -> i32;
    pub fn InvalidateRect(h: Hwnd, r: *const Rect, e: i32) -> i32;
    pub fn GetClientRect(h: Hwnd, r: *mut Rect) -> i32;
    pub fn GetWindowRect(h: Hwnd, r: *mut Rect) -> i32;
    pub fn MoveWindow(h: Hwnd, x: i32, y: i32, w: i32, height: i32, repaint: i32) -> i32;
    pub fn SetWindowPos(
        h: Hwnd,
        after: Hwnd,
        x: i32,
        y: i32,
        w: i32,
        height: i32,
        flags: u32,
    ) -> i32;
    pub fn AdjustWindowRectExForDpi(r: *mut Rect, style: u32, menu: i32, ex: u32, dpi: u32) -> i32;
    pub fn SetProcessDpiAwarenessContext(ctx: isize) -> i32;
    pub fn GetDpiForWindow(h: Hwnd) -> u32;
    pub fn SendMessageW(h: Hwnd, m: u32, w: usize, l: isize) -> isize;
    pub fn SetWindowTextW(h: Hwnd, t: *const u16) -> i32;
    pub fn GetWindowLongPtrW(h: Hwnd, index: i32) -> isize;
    pub fn SetWindowLongPtrW(h: Hwnd, index: i32, value: isize) -> isize;
    pub fn GetWindowTextW(h: Hwnd, t: *mut u16, n: i32) -> i32;
    pub fn GetWindowTextLengthW(h: Hwnd) -> i32;
    pub fn GetDlgItem(h: Hwnd, id: i32) -> Hwnd;
    pub fn GetClassNameW(h: Hwnd, t: *mut u16, n: i32) -> i32;
    pub fn EnableWindow(h: Hwnd, e: i32) -> i32;
    pub fn IsWindowEnabled(h: Hwnd) -> i32;
    pub fn WindowFromPoint(p: Point) -> Hwnd;
    pub fn SetFocus(h: Hwnd) -> Hwnd;
    pub fn GetFocus() -> Hwnd;
    pub fn SetTimer(h: Hwnd, id: usize, ms: u32, cb: Handle) -> usize;
    pub fn KillTimer(h: Hwnd, id: usize) -> i32;
    pub fn CreateMenu() -> Handle;
    pub fn CreatePopupMenu() -> Handle;
    pub fn AppendMenuW(h: Handle, flags: u32, id: usize, text: *const u16) -> i32;
    pub fn InsertMenuW(h: Handle, position: u32, flags: u32, id: usize, text: *const u16) -> i32;
    pub fn SetMenu(h: Hwnd, menu: Handle) -> i32;
    pub fn EnableMenuItem(menu: Handle, item: u32, enable: u32) -> u32;
    pub fn CheckMenuRadioItem(menu: Handle, first: u32, last: u32, check: u32, flags: u32) -> i32;
    pub fn DestroyMenu(h: Handle) -> i32;
    pub fn TrackPopupMenu(
        h: Handle,
        flags: u32,
        x: i32,
        y: i32,
        res: i32,
        owner: Hwnd,
        r: *const Rect,
    ) -> i32;
    pub fn GetCursorPos(p: *mut Point) -> i32;
    pub fn SetForegroundWindow(h: Hwnd) -> i32;
    pub fn PostMessageW(h: Hwnd, m: u32, w: usize, l: isize) -> i32;
    pub fn LoadImageW(
        instance: Handle,
        name: *const u16,
        kind: u32,
        cx: i32,
        cy: i32,
        flags: u32,
    ) -> Handle;
    pub fn ClientToScreen(h: Hwnd, p: *mut Point) -> i32;
    pub fn MessageBoxW(h: Hwnd, text: *const u16, title: *const u16, flags: u32) -> i32;
    pub fn LoadCursorW(h: Handle, name: *const u16) -> Handle;
    pub fn DrawTextW(dc: Handle, t: *const u16, len: i32, r: *mut Rect, flags: u32) -> i32;
    pub fn GetKeyState(k: i32) -> i16;
    pub fn SetCapture(h: Hwnd) -> Hwnd;
    pub fn ReleaseCapture() -> i32;
    pub fn SetCursor(c: Handle) -> Handle;
    pub fn GetSystemMetrics(i: i32) -> i32;
    pub fn MonitorFromWindow(h: Hwnd, flags: u32) -> Handle;
    pub fn GetMonitorInfoW(monitor: Handle, info: *mut MonitorInfo) -> i32;
    pub fn IsIconic(h: Hwnd) -> i32;
    pub fn IsZoomed(h: Hwnd) -> i32;
    pub fn IsWindowVisible(h: Hwnd) -> i32;
    pub fn GetForegroundWindow() -> Hwnd;
    pub fn BringWindowToTop(h: Hwnd) -> i32;
    pub fn AttachThreadInput(attach: u32, attach_to: u32, enable: i32) -> i32;
    pub fn FlashWindow(h: Hwnd, invert: i32) -> i32;
    pub fn GetWindowThreadProcessId(h: Hwnd, pid: *mut u32) -> u32;
}
#[link(name = "kernel32")]
extern "system" {
    pub fn GetModuleHandleW(name: *const u16) -> Handle;
    pub fn GetCurrentThreadId() -> u32;
}
#[link(name = "comctl32")]
extern "system" {
    pub fn InitCommonControlsEx(c: *const InitControls) -> i32;
}
#[link(name = "uxtheme")]
extern "system" {
    pub fn SetWindowTheme(h: Hwnd, app: *const u16, list: *const u16) -> i32;
}
#[link(name = "dwmapi")]
extern "system" {
    pub fn DwmSetWindowAttribute(h: Hwnd, a: u32, v: *const c_void, s: u32) -> i32;
}
#[link(name = "gdi32")]
extern "system" {
    pub fn PolyPolygon(dc: Handle, points: *const Point, counts: *const i32, count: i32) -> i32;
    pub fn SetPolyFillMode(dc: Handle, mode: i32) -> i32;
    pub fn CreateSolidBrush(c: u32) -> Handle;
    pub fn DeleteObject(h: Handle) -> i32;
    pub fn CreateFontW(
        h: i32,
        w: i32,
        esc: i32,
        ori: i32,
        weight: i32,
        italic: u32,
        under: u32,
        strike: u32,
        charset: u32,
        out: u32,
        clip: u32,
        quality: u32,
        pitch: u32,
        face: *const u16,
    ) -> Handle;
    pub fn SelectObject(dc: Handle, obj: Handle) -> Handle;
    pub fn SetTextColor(dc: Handle, c: u32) -> u32;
    pub fn SetBkColor(dc: Handle, c: u32) -> u32;
    pub fn SetBkMode(dc: Handle, m: i32) -> i32;
    pub fn CreatePen(style: i32, w: i32, c: u32) -> Handle;
    pub fn MoveToEx(dc: Handle, x: i32, y: i32, p: *mut Point) -> i32;
    pub fn LineTo(dc: Handle, x: i32, y: i32) -> i32;
    pub fn Rectangle(dc: Handle, x: i32, y: i32, r: i32, b: i32) -> i32;
    pub fn Ellipse(dc: Handle, x: i32, y: i32, r: i32, b: i32) -> i32;
    pub fn GetStockObject(i: i32) -> Handle;
    pub fn CreateCompatibleDC(dc: Handle) -> Handle;
    pub fn CreateCompatibleBitmap(dc: Handle, w: i32, h: i32) -> Handle;
    pub fn BitBlt(
        dst: Handle,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        src: Handle,
        sx: i32,
        sy: i32,
        rop: u32,
    ) -> i32;
    pub fn DeleteDC(dc: Handle) -> i32;
}
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
pub fn rgb(r: u8, g: u8, b: u8) -> u32 {
    r as u32 | ((g as u32) << 8) | ((b as u32) << 16)
}
pub const CHILD: u32 = 0x40000000;
pub const VISIBLE: u32 = 0x10000000;
pub const TABSTOP: u32 = 0x10000;
pub const MAIN_STYLE: u32 = 0x02cf0000;
pub const DIALOG_STYLE: u32 = 0x02c80000;
pub const GWL_EXSTYLE: i32 = -20;
pub const WS_EX_RIGHT: u32 = 0x00001000;
pub const WS_EX_RTLREADING: u32 = 0x00002000;
pub const WS_EX_LAYOUTRTL: u32 = 0x00400000;
pub const SWP_NOSIZE: u32 = 0x0001;
pub const SWP_NOMOVE: u32 = 0x0002;
pub const SWP_NOZORDER: u32 = 0x0004;
pub const SWP_FRAMECHANGED: u32 = 0x0020;

#[repr(C)]
pub struct MeasureItem {
    pub kind: u32,
    pub id: u32,
    pub item: u32,
    pub width: u32,
    pub height: u32,
    pub data: usize,
}
#[repr(C)]
pub struct MenuInfo {
    pub size: u32,
    pub mask: u32,
    pub style: u32,
    pub height: u32,
    pub brush: Handle,
    pub help: u32,
    pub data: usize,
}
#[repr(C)]
pub struct TrackMouse {
    pub size: u32,
    pub flags: u32,
    pub hwnd: Hwnd,
    pub time: u32,
}
pub type SubProc = unsafe extern "system" fn(Hwnd, u32, usize, isize, usize, usize) -> isize;
#[link(name = "comctl32")]
extern "system" {
    pub fn SetWindowSubclass(h: Hwnd, proc: Option<SubProc>, id: usize, data: usize) -> i32;
    pub fn DefSubclassProc(h: Hwnd, m: u32, w: usize, l: isize) -> isize;
    pub fn RemoveWindowSubclass(h: Hwnd, proc: Option<SubProc>, id: usize) -> i32;
}
#[link(name = "user32")]
extern "system" {
    pub fn GetParent(h: Hwnd) -> Hwnd;
    pub fn GetMenu(h: Hwnd) -> Handle;
    pub fn GetSubMenu(menu: Handle, position: i32) -> Handle;
    pub fn CheckMenuItem(menu: Handle, item: u32, flags: u32) -> u32;
    pub fn SetMenuInfo(h: Handle, info: *const MenuInfo) -> i32;
    pub fn DrawMenuBar(h: Hwnd) -> i32;
    pub fn TrackMouseEvent(info: *mut TrackMouse) -> i32;
}

#[repr(C)]
pub struct MenuItemInfo {
    pub size: u32,
    pub mask: u32,
    pub kind: u32,
    pub state: u32,
    pub id: u32,
    pub submenu: Handle,
    pub checked: Handle,
    pub unchecked: Handle,
    pub data: usize,
    pub text: *mut u16,
    pub chars: u32,
    pub bitmap: Handle,
}
#[link(name = "user32")]
extern "system" {
    pub fn SetMenuItemInfoW(h: Handle, item: u32, position: i32, info: *const MenuItemInfo) -> i32;
    pub fn GetMenuItemCount(h: Handle) -> i32;
    pub fn GetDC(h: Hwnd) -> Handle;
    pub fn ReleaseDC(h: Hwnd, dc: Handle) -> i32;
    pub fn GetScrollPos(h: Hwnd, bar: i32) -> i32;
}

#[repr(C)]
pub struct NotifyIconDataW {
    pub cb_size: u32,
    pub hwnd: Hwnd,
    pub id: u32,
    pub flags: u32,
    pub callback_message: u32,
    pub icon: Handle,
    pub tip: [u16; 128],
    pub state: u32,
    pub state_mask: u32,
    pub info: [u16; 256],
    pub timeout_or_version: u32,
    pub info_title: [u16; 64],
    pub info_flags: u32,
    pub guid_item: [u8; 16],
    pub balloon_icon: Handle,
}

#[link(name = "shell32")]
extern "system" {
    pub fn Shell_NotifyIconW(message: u32, data: *mut NotifyIconDataW) -> i32;
}

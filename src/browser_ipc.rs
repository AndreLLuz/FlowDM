// Bridge seguro para a janela Win32 existente; recusa envio quando dialogo estiver ocupado.
#[cfg(windows)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForwardResult {
    NotRunning,
    Delivered,
    Busy,
}

#[cfg(windows)]
pub fn forward_to_running(url: &str) -> ForwardResult {
    use std::ffi::c_void;
    #[repr(C)]
    struct CopyData {
        id: usize,
        bytes: u32,
        data: *const c_void,
    }
    #[link(name = "user32")]
    extern "system" {
        fn FindWindowW(class: *const u16, title: *const u16) -> *mut c_void;
        fn SendMessageTimeoutW(
            hwnd: *mut c_void,
            msg: u32,
            wparam: usize,
            lparam: isize,
            flags: u32,
            timeout: u32,
            result: *mut usize,
        ) -> isize;
    }
    let wide = |s: &str| -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() };
    let class = wide("FluxoDM.Native");
    let title = wide("FluxoDM v0.0.7 - Navegadores");
    let payload = wide(url);
    let hwnd = unsafe { FindWindowW(class.as_ptr(), title.as_ptr()) };
    if hwnd.is_null() {
        return ForwardResult::NotRunning;
    }
    let data = CopyData {
        id: 0xF107,
        bytes: (payload.len() * 2) as u32,
        data: payload.as_ptr().cast(),
    };
    let mut answer = 0usize;
    let ok = unsafe {
        SendMessageTimeoutW(
            hwnd,
            0x4a,
            0,
            &data as *const _ as isize,
            0x2,
            1500,
            &mut answer,
        )
    };
    if ok != 0 && answer == 0xF107 {
        ForwardResult::Delivered
    } else {
        ForwardResult::Busy
    }
}

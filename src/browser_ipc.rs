// Bridge seguro para a janela Win32 existente; recusa envio quando dialogo estiver ocupado.
#[cfg(windows)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForwardResult {
    NotRunning,
    Delivered,
    Busy,
}

/// Regra compartilhada pela busca real e pelos testes: aceita qualquer versao pelo
/// prefixo do titulo, ignora dialogos (owned) e exige a classe registrada do app.
#[cfg(windows)]
fn is_main_window_candidate(class: &str, title: &str, owned: bool) -> bool {
    !owned && class == "FluxoDM.Native" && title.starts_with("Flux Download Manager v")
}

/// Localiza a janela principal do FluxoDM sem depender do titulo exato da versao.
/// Versoes anteriores/atuais usam `Flux Download Manager v<versao>`; dialogos sao
/// janelas proprietarias (owned) e ficam de fora.
#[cfg(windows)]
pub fn find_main_window() -> *mut std::ffi::c_void {
    use std::ffi::c_void;
    #[link(name = "user32")]
    extern "system" {
        fn EnumWindows(cb: extern "system" fn(*mut c_void, isize) -> i32, lparam: isize) -> i32;
        fn GetClassNameW(hwnd: *mut c_void, buf: *mut u16, max: i32) -> i32;
        fn GetWindowTextW(hwnd: *mut c_void, buf: *mut u16, max: i32) -> i32;
        fn GetWindow(hwnd: *mut c_void, cmd: u32) -> *mut c_void;
    }
    extern "system" fn visit(hwnd: *mut c_void, lparam: isize) -> i32 {
        // GW_OWNER = 4: dialogos e janelas auxiliares tem dono; a principal nao.
        unsafe {
            let owned = !GetWindow(hwnd, 4).is_null();
            let mut class = [0u16; 64];
            let class_len = GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32);
            if class_len <= 0 {
                return 1;
            }
            let mut title = [0u16; 128];
            let title_len = GetWindowTextW(hwnd, title.as_mut_ptr(), title.len() as i32);
            if title_len <= 0 {
                return 1;
            }
            let class = String::from_utf16_lossy(&class[..class_len as usize]);
            let title = String::from_utf16_lossy(&title[..title_len as usize]);
            if is_main_window_candidate(&class, &title, owned) {
                *(lparam as *mut *mut c_void) = hwnd;
                return 0;
            }
        }
        1
    }
    let mut found: *mut c_void = std::ptr::null_mut();
    unsafe {
        EnumWindows(visit, &mut found as *mut _ as isize);
    }
    found
}

#[cfg(windows)]
pub fn forward_to_running(url: &str) -> ForwardResult {
    forward_download(url, None)
}

#[cfg(windows)]
pub fn forward_download(url: &str, filename: Option<&str>) -> ForwardResult {
    use std::ffi::c_void;
    #[repr(C)]
    struct CopyData {
        id: usize,
        bytes: u32,
        data: *const c_void,
    }
    #[link(name = "user32")]
    extern "system" {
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
    let json;
    let (id, text) = if let Some(name) = filename {
        json = serde_json::json!({"url":url,"filename":name}).to_string();
        (0xF108, json.as_str())
    } else {
        (0xF107, url)
    };
    let payload = wide(text);
    let hwnd = find_main_window();
    if hwnd.is_null() {
        return ForwardResult::NotRunning;
    }
    let data = CopyData {
        id,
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

#[cfg(all(test, windows))]
mod tests {
    use super::is_main_window_candidate;
    #[test]
    fn main_window_match_accepts_other_versions_and_rejects_dialogs() {
        assert!(is_main_window_candidate(
            "FluxoDM.Native",
            "Flux Download Manager v0.1.2",
            false
        ));
        assert!(is_main_window_candidate(
            "FluxoDM.Native",
            "Flux Download Manager v0.1.1",
            false
        ));
        assert!(!is_main_window_candidate(
            "FluxoDM.Native",
            "Informação do arquivo de download",
            false
        ));
        assert!(!is_main_window_candidate(
            "FluxoDM.Native",
            "Flux Download Manager v0.1.2",
            true
        ));
        assert!(!is_main_window_candidate(
            "Other.Class",
            "Flux Download Manager v0.1.2",
            false
        ));
    }
}

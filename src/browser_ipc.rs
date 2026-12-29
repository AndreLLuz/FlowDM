// Bridge seguro para a janela Win32 existente; recusa envio quando dialogo estiver ocupado.
#[cfg(windows)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForwardResult {
    NotRunning,
    Delivered,
    Busy,
}

/// A busca aceita a marca atual e o título legado para manter a extensão compatível
/// com instalações anteriores; diálogos (owned) não são tratados como janela principal.
#[cfg(windows)]
fn is_main_window_candidate(class: &str, title: &str, owned: bool) -> bool {
    let current_brand = title.starts_with("FlowDM — gerenciador de downloads v")
        || title.starts_with("FlowDM — download manager v");
    let legacy_brand = title.starts_with("Flow Download Manager v")
        || title.starts_with("Flux Download Manager v");
    !owned && class == "FluxoDM.Native" && (current_brand || legacy_brand)
}

/// Localiza a janela principal por sua classe estável e pelo título atual ou legado.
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
    forward_download(url, None, None)
}

#[cfg(windows)]
mod local {
    use std::{
        ffi::c_void,
        fs::{File, OpenOptions},
        io::{Read, Write},
        os::windows::io::{AsRawHandle, FromRawHandle},
        path::Path,
        sync::{mpsc, Mutex, OnceLock},
        time::{Duration, Instant},
    };
    type Handle = *mut c_void;
    #[link(name = "kernel32")]
    extern "system" {
        fn CreateNamedPipeW(
            name: *const u16,
            open: u32,
            mode: u32,
            instances: u32,
            out_size: u32,
            in_size: u32,
            timeout: u32,
            security: Handle,
        ) -> Handle;
        fn ConnectNamedPipe(pipe: Handle, overlapped: Handle) -> i32;
        fn GetLastError() -> u32;
        fn PeekNamedPipe(
            pipe: Handle,
            buffer: Handle,
            size: u32,
            read: *mut u32,
            available: *mut u32,
            left: *mut u32,
        ) -> i32;
        fn GetNamedPipeClientProcessId(pipe: Handle, pid: *mut u32) -> i32;
        fn GetNamedPipeServerProcessId(pipe: Handle, pid: *mut u32) -> i32;
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> Handle;
        fn QueryFullProcessImageNameW(
            process: Handle,
            flags: u32,
            path: *mut u16,
            size: *mut u32,
        ) -> i32;
        fn CloseHandle(handle: Handle) -> i32;
    }
    #[link(name = "user32")]
    extern "system" {
        fn GetWindowThreadProcessId(window: Handle, pid: *mut u32) -> u32;
    }

    fn pipe_name(pid: u32) -> String {
        format!(r"\\.\pipe\FlowDM-Browser-v1-{pid}")
    }

    pub(super) fn allowed_image(image: &Path, root: &Path, names: &[&str]) -> bool {
        let Ok(image) = image.canonicalize() else {
            return false;
        };
        names.iter().any(|name| {
            root.join(name).canonicalize().is_ok_and(|expected| {
                image
                    .to_string_lossy()
                    .eq_ignore_ascii_case(&expected.to_string_lossy())
            })
        })
    }
    pub(super) fn peer_allowed(pid: u32, names: &[&str]) -> bool {
        let Ok(exe) = std::env::current_exe() else {
            return false;
        };
        let Some(root) = exe.parent() else {
            return false;
        };
        unsafe {
            let handle = OpenProcess(0x1000, 0, pid);
            if handle.is_null() {
                return false;
            }
            let mut buf = vec![0u16; 32768];
            let mut len = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut len) != 0;
            CloseHandle(handle);
            ok && allowed_image(
                Path::new(&String::from_utf16_lossy(&buf[..len as usize])),
                root,
                names,
            )
        }
    }

    fn wait_bytes(file: &File, needed: usize, deadline: Instant) -> bool {
        loop {
            let mut available = 0;
            let ok = unsafe {
                PeekNamedPipe(
                    file.as_raw_handle(),
                    std::ptr::null_mut(),
                    0,
                    std::ptr::null_mut(),
                    &mut available,
                    std::ptr::null_mut(),
                )
            };
            if ok == 0 {
                return false;
            }
            if available as usize >= needed {
                return true;
            }
            if Instant::now() >= deadline {
                return false;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn read_local_frame(file: &mut File) -> Option<serde_json::Value> {
        let deadline = Instant::now() + Duration::from_millis(1500);
        let mut header = [0; 4];
        if !wait_bytes(file, header.len(), deadline) || file.read_exact(&mut header).is_err() {
            return None;
        }
        let length = u32::from_le_bytes(header) as usize;
        if length == 0
            || length > crate::browser_bridge::MAX_MESSAGE
            || !wait_bytes(file, length, deadline)
        {
            return None;
        }
        let mut body = vec![0; length];
        file.read_exact(&mut body).ok()?;
        serde_json::from_slice(&body).ok()
    }

    struct Request {
        payload: serde_json::Value,
        deadline: Instant,
        result: mpsc::SyncSender<bool>,
    }
    static REQUESTS: OnceLock<Mutex<mpsc::Receiver<Request>>> = OnceLock::new();

    pub fn start() {
        let (tx, rx) = mpsc::sync_channel(8);
        if REQUESTS.set(Mutex::new(rx)).is_err() {
            return;
        }
        std::thread::spawn(move || {
            let name: Vec<u16> = pipe_name(std::process::id())
                .encode_utf16()
                .chain(Some(0))
                .collect();
            loop {
                // Duplex, first instance, local clients only.
                let handle = unsafe {
                    CreateNamedPipeW(
                        name.as_ptr(),
                        3 | 0x00080000,
                        8,
                        1,
                        65536,
                        65536,
                        1000,
                        std::ptr::null_mut(),
                    )
                };
                if handle as isize == -1 {
                    break;
                }
                let mut file = unsafe { File::from_raw_handle(handle) };
                let connected = unsafe {
                    ConnectNamedPipe(handle, std::ptr::null_mut()) != 0 || GetLastError() == 535
                };
                if !connected {
                    continue;
                }
                let mut pid = 0;
                if unsafe { GetNamedPipeClientProcessId(handle, &mut pid) } == 0
                    || !peer_allowed(pid, &["fluxodm-native-host.exe", "fluxodm.exe"])
                {
                    continue;
                }
                let Some(payload) = read_local_frame(&mut file) else {
                    continue;
                };
                let (result, received) = mpsc::sync_channel(1);
                let deadline = Instant::now() + Duration::from_millis(1500);
                let accepted = tx
                    .try_send(Request {
                        payload,
                        deadline,
                        result,
                    })
                    .is_ok()
                    && received
                        .recv_timeout(Duration::from_millis(1500))
                        .unwrap_or(false);
                if file.write_all(&[u8::from(accepted)]).is_ok() {
                    // Wait briefly for the receipt so closing the pipe cannot discard the answer.
                    if wait_bytes(&file, 1, Instant::now() + Duration::from_secs(1)) {
                        let _ = file.read_exact(&mut [0u8; 1]);
                    }
                }
            }
        });
    }

    pub fn poll(mut accept: impl FnMut(serde_json::Value) -> bool) {
        let Some(rx) = REQUESTS.get() else {
            return;
        };
        let Ok(rx) = rx.lock() else {
            return;
        };
        while let Ok(request) = rx.try_recv() {
            let accepted = Instant::now() < request.deadline && accept(request.payload);
            let _ = request.result.try_send(accepted);
        }
    }

    #[cfg(test)]
    #[test]
    fn kernel_reports_pipe_peers() {
        let name = format!("{}-security-test", pipe_name(std::process::id()));
        let wide: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
        let handle = unsafe {
            CreateNamedPipeW(
                wide.as_ptr(),
                3 | 0x00080000,
                8,
                1,
                1024,
                1024,
                1000,
                std::ptr::null_mut(),
            )
        };
        assert_ne!(handle as isize, -1);
        let mut pipe = unsafe { File::from_raw_handle(handle) };
        let client = std::thread::spawn(move || {
            let mut pipe = OpenOptions::new()
                .read(true)
                .write(true)
                .open(name)
                .unwrap();
            let mut pid = 0;
            assert_ne!(
                unsafe { GetNamedPipeServerProcessId(pipe.as_raw_handle(), &mut pid) },
                0
            );
            assert_eq!(pid, std::process::id());
            pipe.write_all(&[1]).unwrap();
            let mut ack = [0];
            pipe.read_exact(&mut ack).unwrap();
            assert_eq!(ack, [2]);
        });
        assert!(unsafe {
            ConnectNamedPipe(handle, std::ptr::null_mut()) != 0 || GetLastError() == 535
        });
        let mut pid = 0;
        assert_ne!(unsafe { GetNamedPipeClientProcessId(handle, &mut pid) }, 0);
        assert_eq!(pid, std::process::id());
        assert!(!peer_allowed(pid, &["foreign.exe"]));
        let exe = std::env::current_exe().unwrap();
        assert!(peer_allowed(
            pid,
            &[exe.file_name().unwrap().to_str().unwrap()]
        ));
        let mut data = [0];
        pipe.read_exact(&mut data).unwrap();
        assert_eq!(data, [1]);
        pipe.write_all(&[2]).unwrap();
        client.join().unwrap();
    }

    pub fn forward(
        url: &str,
        filename: Option<&str>,
        request_headers: Option<&str>,
    ) -> super::ForwardResult {
        use super::ForwardResult;
        let window = super::find_main_window();
        if window.is_null() {
            return ForwardResult::NotRunning;
        }
        let mut pid = 0;
        if unsafe { GetWindowThreadProcessId(window, &mut pid) } == 0
            || !peer_allowed(pid, &["fluxodm.exe"])
        {
            return ForwardResult::Busy;
        }
        let Ok(mut file) = OpenOptions::new()
            .read(true)
            .write(true)
            .open(pipe_name(pid))
        else {
            return ForwardResult::NotRunning;
        };
        let mut server = 0;
        if unsafe { GetNamedPipeServerProcessId(file.as_raw_handle(), &mut server) } == 0
            || server != pid
        {
            return ForwardResult::Busy;
        }
        let mut payload = serde_json::json!({"url":url});
        if let Some(name) = filename {
            payload["filename"] = serde_json::json!(name);
        }
        if let Some(headers) = request_headers {
            payload["request_headers"] = serde_json::json!(headers);
        }
        if crate::browser_bridge::write_frame(&mut file, &payload).is_err() {
            return ForwardResult::Busy;
        }
        let mut reply = [0u8; 1];
        if !wait_bytes(&file, 1, Instant::now() + Duration::from_secs(4))
            || file.read_exact(&mut reply).is_err()
        {
            return ForwardResult::Busy;
        }
        let _ = file.write_all(&[1]);
        if reply == [1] {
            ForwardResult::Delivered
        } else {
            ForwardResult::Busy
        }
    }
}

#[cfg(windows)]
pub fn forward_download(
    url: &str,
    filename: Option<&str>,
    request_headers: Option<&str>,
) -> ForwardResult {
    local::forward(url, filename, request_headers)
}

#[cfg(windows)]
pub use local::{poll, start};

#[cfg(all(test, windows))]
#[test]
fn local_peer_requires_installation_image() {
    let exe = std::env::current_exe().unwrap();
    let root = exe.parent().unwrap();
    let name = exe.file_name().unwrap().to_str().unwrap();
    assert!(local::allowed_image(&exe, root, &[name]));
    assert!(local::peer_allowed(std::process::id(), &[name]));
    assert!(!local::peer_allowed(
        std::process::id(),
        &["fluxodm-native-host.exe"]
    ));
    assert!(!local::allowed_image(
        &exe,
        root,
        &["fluxodm-native-host.exe"]
    ));
    assert!(!local::allowed_image(&exe, &root.join("foreign"), &[name]));
}

#[cfg(all(test, windows))]
mod tests {
    use super::is_main_window_candidate;
    #[test]
    fn main_window_match_accepts_current_and_legacy_titles_and_rejects_dialogs() {
        assert!(is_main_window_candidate(
            "FluxoDM.Native",
            "FlowDM — gerenciador de downloads v0.1.4",
            false
        ));
        assert!(is_main_window_candidate(
            "FluxoDM.Native",
            "FlowDM — download manager v0.1.4",
            false
        ));
        assert!(is_main_window_candidate(
            "FluxoDM.Native",
            "Flux Download Manager v0.1.2",
            false
        ));
        assert!(is_main_window_candidate(
            "FluxoDM.Native",
            "Flow Download Manager v0.1.3",
            false
        ));
        assert!(!is_main_window_candidate(
            "FluxoDM.Native",
            "Informação do arquivo de download",
            false
        ));
        assert!(!is_main_window_candidate(
            "FluxoDM.Native",
            "FlowDM — gerenciador de downloads v0.1.3",
            true
        ));
        assert!(!is_main_window_candidate(
            "Other.Class",
            "FlowDM — gerenciador de downloads v0.1.3",
            false
        ));
    }
}

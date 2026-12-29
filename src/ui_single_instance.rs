#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ExistingWindowRestore {
    MessageHandled,
    DirectActivationFallback,
}

fn existing_window_restore(message_succeeded: bool) -> ExistingWindowRestore {
    if message_succeeded {
        ExistingWindowRestore::MessageHandled
    } else {
        ExistingWindowRestore::DirectActivationFallback
    }
}

// Prevent concurrent instances from writing incompatible session histories.
struct PersistenceLock(Handle);
impl Drop for PersistenceLock {
    fn drop(&mut self) {
        #[link(name = "kernel32")]
        extern "system" {
            fn CloseHandle(handle: Handle) -> i32;
        }
        unsafe {
            CloseHandle(self.0);
        }
    }
}
unsafe fn acquire_persistence_lock() -> Option<PersistenceLock> {
    #[link(name = "kernel32")]
    extern "system" {
        fn CreateMutexW(
            security: *const std::ffi::c_void,
            initial_owner: i32,
            name: *const u16,
        ) -> Handle;
        fn GetLastError() -> u32;
        fn CloseHandle(handle: Handle) -> i32;
    }
    // Mesmo sob falha de captura o navegador continua o download; nenhuma URL e descartada.
    #[link(name = "user32")]
    extern "system" {
        fn GetWindowThreadProcessId(window: Hwnd, pid: *mut u32) -> u32;
        fn AllowSetForegroundWindow(pid: u32) -> i32;
        fn ShowWindow(window: Hwnd, command: i32) -> i32;
        fn BringWindowToTop(window: Hwnd) -> i32;
        fn SetForegroundWindow(window: Hwnd) -> i32;
        fn FlashWindow(window: Hwnd, invert: i32) -> i32;
        fn SendMessageTimeoutW(window: Hwnd, msg: u32, w: usize, l: isize,
            flags: u32, timeout: u32, result: *mut usize) -> isize;
    }
    let label = wide("Local\\FluxoDM-Chat-Persistence-v1");
    let handle = CreateMutexW(std::ptr::null(), 0, label.as_ptr());
    if handle.is_null() || GetLastError() == 183 {
        if !handle.is_null() {
            CloseHandle(handle);
            // The mutex remains the authority for exclusive history access.
            let pending_url = startup_argument("--url").filter(|url| crate::browser_bridge::valid_url(url));
            // O host pode iniciar mais de uma copia durante a mesma abertura a frio
            // (dois downloads simultaneos). A copia perdedora do mutex nao deve
            // restaurar/trazer a janela principal para frente nem exibir aviso:
            // apenas encerra; o host que a iniciou continua consultando a janela.
            if pending_url.is_none()
                && (startup_has_flag("--host-spawn") || startup_has_flag("--tray"))
            {
                return None;
            }
            // Retry briefly if the first instance is still creating its window.
            for _ in 0..30 {
                // Localiza pela classe/prefixo do titulo, aceitando qualquer versao
                // do FlowDM (inclusive uma instancia antiga ainda aberta).
                let window = crate::browser_ipc::find_main_window();
                if !window.is_null() {
                    let mut pid = 0;
                    GetWindowThreadProcessId(window, &mut pid);
                    if pid != 0 { AllowSetForegroundWindow(pid); }
                    if let Some(url) = &pending_url {
                        // Com URL, apenas encaminha: a janela principal nao deve vir
                        // para frente nem roubar o foco da confirmacao recem-aberta.
                        match crate::browser_ipc::forward_to_running(url) {
                            crate::browser_ipc::ForwardResult::Delivered => {}
                            crate::browser_ipc::ForwardResult::Busy => {
                                MessageBoxW(
                                    std::ptr::null_mut(),
                                    wide("FlowDM ocupado; feche a janela de confirmacao e tente novamente.").as_ptr(),
                                    wide("FlowDM").as_ptr(),
                                    0x30,
                                );
                            }
                            crate::browser_ipc::ForwardResult::NotRunning => {}
                        }
                        return None;
                    }
                    let mut result = 0;
                    let restored = SendMessageTimeoutW(
                        window,
                        RESTORE_INSTANCE_MESSAGE,
                        0,
                        0,
                        2,
                        1000,
                        &mut result,
                    ) != 0 && result == 1;
                    if existing_window_restore(restored)
                        == ExistingWindowRestore::DirectActivationFallback
                    {
                        // A janela ja foi identificada como pertencente a instancia
                        // que detem o historico. Se a thread da UI estiver ocupada,
                        // a mensagem pode expirar; ainda assim, restaure/ative o HWND
                        // diretamente e encerre a segunda abertura sem falso erro.
                        ShowWindow(window, 9); // SW_RESTORE
                        BringWindowToTop(window);
                        SetForegroundWindow(window);
                        if GetForegroundWindow() != window {
                            FlashWindow(window, 1);
                        }
                    }
                    return None;
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
        }
        let text = "Já existe outra instância do FlowDM usando este histórico ou não foi possível obter o bloqueio. Feche a outra instância antes de iniciar esta.";
        MessageBoxW(
            std::ptr::null_mut(),
            wide(text).as_ptr(),
            wide("FlowDM — histórico ocupado").as_ptr(),
            0x30,
        );
        None
    } else {
        Some(PersistenceLock(handle))
    }
}

#[cfg(all(test, windows))]
mod single_instance_tests {
    use super::{existing_window_restore, ExistingWindowRestore};

    #[test]
    fn restore_message_timeout_uses_direct_activation_instead_of_history_error() {
        assert_eq!(
            existing_window_restore(true),
            ExistingWindowRestore::MessageHandled
        );
        assert_eq!(
            existing_window_restore(false),
            ExistingWindowRestore::DirectActivationFallback
        );
    }
}

/// Tempo maximo para o FlowDM recem-iniciado abrir a confirmacao e aceitar a URL.
/// A extensao so cancela o download do navegador depois de `ok:true`; em timeout o
/// navegador retoma o download.
#[cfg(windows)]
pub const HOST_START_TIMEOUT: std::time::Duration = std::time::Duration::from_millis(12000);

#[cfg(windows)]
enum WaitOutcome {
    Delivered,
    Busy,
    Exited,
    TimedOut,
}

#[cfg(windows)]
fn wait_for_delivery<F, E>(
    mut probe: F,
    mut has_exited: E,
    timeout: std::time::Duration,
) -> WaitOutcome
where
    F: FnMut() -> crate::browser_ipc::ForwardResult,
    E: FnMut() -> bool,
{
    use crate::browser_ipc::ForwardResult;
    use std::time::{Duration, Instant};
    let deadline = Instant::now() + timeout;
    let mut exited_at: Option<Instant> = None;
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return WaitOutcome::TimedOut;
        }
        std::thread::sleep(Duration::from_millis(120).min(remaining));
        if Instant::now() >= deadline {
            return WaitOutcome::TimedOut;
        }
        match probe() {
            ForwardResult::Delivered => return WaitOutcome::Delivered,
            ForwardResult::Busy => return WaitOutcome::Busy,
            ForwardResult::NotRunning => {}
        }
        if exited_at.is_none() && has_exited() {
            exited_at = Some(Instant::now());
        }
        // Se o processo iniciado saiu (ex.: outra instancia venceu a corrida) ainda
        // damos uma janela curta para a instancia existente aparecer antes de falhar.
        if let Some(at) = exited_at {
            if at.elapsed() >= Duration::from_millis(2000) {
                return match probe() {
                    ForwardResult::Delivered => WaitOutcome::Delivered,
                    ForwardResult::Busy => WaitOutcome::Busy,
                    ForwardResult::NotRunning => WaitOutcome::Exited,
                };
            }
        }
        if Instant::now() >= deadline {
            return WaitOutcome::TimedOut;
        }
    }
}

#[cfg(windows)]
mod cold_start {
    use std::os::windows::process::CommandExt;
    use std::{ffi::c_void, io, path::Path, time::Duration};
    type Handle = *mut c_void;
    const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x01000000;
    const LAUNCH_MUTEX: &str = "Local\\FluxoDM-Chat-HostLaunch-v1";
    const PERSISTENCE_MUTEX: &str = "Local\\FluxoDM-Chat-Persistence-v1";

    #[repr(C)]
    struct ProcessEntry {
        size: u32,
        usage: u32,
        pid: u32,
        default_heap_id: usize,
        module_id: u32,
        threads: u32,
        parent_pid: u32,
        priority: i32,
        flags: u32,
        exe: [u16; 260],
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateMutexW(security: *const c_void, owner: i32, name: *const u16) -> Handle;
        fn OpenMutexW(access: u32, inherit: i32, name: *const u16) -> Handle;
        fn WaitForSingleObject(handle: Handle, timeout: u32) -> u32;
        fn ReleaseMutex(handle: Handle) -> i32;
        fn CloseHandle(handle: Handle) -> i32;
        fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> Handle;
        fn Process32FirstW(snapshot: Handle, entry: *mut ProcessEntry) -> i32;
        fn Process32NextW(snapshot: Handle, entry: *mut ProcessEntry) -> i32;
        fn ProcessIdToSessionId(pid: u32, session: *mut u32) -> i32;
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> Handle;
        fn QueryFullProcessImageNameW(
            process: Handle,
            flags: u32,
            path: *mut u16,
            size: *mut u32,
        ) -> i32;
    }

    fn wide(name: &str) -> Vec<u16> {
        name.encode_utf16().chain(Some(0)).collect()
    }

    struct OwnedHandle(Handle);
    impl Drop for OwnedHandle {
        fn drop(&mut self) {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }

    struct LaunchGuard(OwnedHandle);
    impl Drop for LaunchGuard {
        fn drop(&mut self) {
            unsafe {
                ReleaseMutex(self.0 .0);
            }
        }
    }

    fn lock(name: &str, timeout: Duration) -> io::Result<Option<LaunchGuard>> {
        let handle = unsafe { CreateMutexW(std::ptr::null(), 0, wide(name).as_ptr()) };
        if handle.is_null() {
            return Err(io::Error::last_os_error());
        }
        let handle = OwnedHandle(handle);
        match unsafe {
            WaitForSingleObject(
                handle.0,
                timeout.as_millis().min(u32::MAX as u128 - 1) as u32,
            )
        } {
            0 | 0x80 => Ok(Some(LaunchGuard(handle))), // acquired, including abandoned mutex
            0x102 => Ok(None),
            _ => Err(io::Error::last_os_error()),
        }
    }

    fn persistence_exists() -> io::Result<bool> {
        let handle = unsafe { OpenMutexW(0x00100000, 0, wide(PERSISTENCE_MUTEX).as_ptr()) };
        if !handle.is_null() {
            drop(OwnedHandle(handle));
            return Ok(true);
        }
        let error = io::Error::last_os_error();
        if error.raw_os_error() == Some(2) {
            Ok(false)
        } else {
            Err(error)
        }
    }

    // The GUI may still be loading before it creates its persistence mutex.
    // A process snapshot closes that gap even if the launching host has exited.
    fn executable_running(executable: &Path) -> io::Result<bool> {
        let expected = executable.canonicalize()?;
        let name = expected
            .file_name()
            .ok_or_else(|| io::Error::other("invalid executable"))?
            .to_string_lossy();
        let mut session = 0;
        if unsafe { ProcessIdToSessionId(std::process::id(), &mut session) } == 0 {
            return Err(io::Error::last_os_error());
        }
        let snapshot = unsafe { CreateToolhelp32Snapshot(2, 0) };
        if snapshot as isize == -1 {
            return Err(io::Error::last_os_error());
        }
        let snapshot = OwnedHandle(snapshot);
        let mut entry: ProcessEntry = unsafe { std::mem::zeroed() };
        entry.size = std::mem::size_of::<ProcessEntry>() as u32;
        if unsafe { Process32FirstW(snapshot.0, &mut entry) } == 0 {
            return Err(io::Error::last_os_error());
        }
        loop {
            let end = entry
                .exe
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(entry.exe.len());
            if String::from_utf16_lossy(&entry.exe[..end]).eq_ignore_ascii_case(&name) {
                let mut peer_session = 0;
                if unsafe { ProcessIdToSessionId(entry.pid, &mut peer_session) } != 0
                    && peer_session == session
                {
                    let process = unsafe { OpenProcess(0x1000, 0, entry.pid) };
                    if !process.is_null() {
                        let process = OwnedHandle(process);
                        let mut path = vec![0u16; 32768];
                        let mut len = path.len() as u32;
                        if unsafe {
                            QueryFullProcessImageNameW(process.0, 0, path.as_mut_ptr(), &mut len)
                        } != 0
                        {
                            let image = String::from_utf16_lossy(&path[..len as usize]);
                            if Path::new(&image).canonicalize().is_ok_and(|p| {
                                p.to_string_lossy()
                                    .eq_ignore_ascii_case(&expected.to_string_lossy())
                            }) {
                                return Ok(true);
                            }
                        }
                    }
                }
            }
            if unsafe { Process32NextW(snapshot.0, &mut entry) } == 0 {
                let error = io::Error::last_os_error();
                return if error.raw_os_error() == Some(18) {
                    Ok(false)
                } else {
                    Err(error)
                };
            }
        }
    }

    fn coordinate<T>(
        name: &str,
        timeout: Duration,
        already_running: impl FnOnce() -> io::Result<bool>,
        launch: impl FnOnce() -> io::Result<T>,
    ) -> io::Result<Option<T>> {
        let Some(_guard) = lock(name, timeout)? else {
            return Ok(None);
        };
        if already_running()? {
            return Ok(None);
        }
        launch().map(Some)
    }

    pub(super) fn launch_if_needed(
        executable: &Path,
        timeout: Duration,
        firefox: bool,
    ) -> io::Result<Option<std::process::Child>> {
        coordinate(
            LAUNCH_MUTEX,
            timeout,
            || Ok(persistence_exists()? || executable_running(executable)?),
            || {
                let mut command = std::process::Command::new(executable);
                command
                    .arg("--host-spawn")
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null());
                // Firefox terminates the native host's Windows job after a
                // one-shot message. The independent GUI must outlive that job.
                if firefox {
                    command.creation_flags(CREATE_BREAKAWAY_FROM_JOB);
                }
                command.spawn()
            },
        )
    }

    #[cfg(test)]
    #[test]
    fn cold_start_coordinates_simultaneous_hosts_and_recognizes_existing_process() {
        use std::sync::{
            atomic::{AtomicUsize, Ordering},
            Arc, Barrier,
        };
        let name = format!("Local\\FlowDM-ColdStart-Test-{}", std::process::id());
        let barrier = Arc::new(Barrier::new(8));
        let launches = Arc::new(AtomicUsize::new(0));
        let threads: Vec<_> = (0..8)
            .map(|_| {
                let (name, barrier, launches) = (name.clone(), barrier.clone(), launches.clone());
                std::thread::spawn(move || {
                    barrier.wait();
                    coordinate(
                        &name,
                        Duration::from_secs(2),
                        || Ok(launches.load(Ordering::SeqCst) != 0),
                        || {
                            launches.fetch_add(1, Ordering::SeqCst);
                            Ok(())
                        },
                    )
                    .unwrap()
                })
            })
            .collect();
        assert_eq!(
            threads
                .into_iter()
                .map(|t| t.join().unwrap())
                .filter(Option::is_some)
                .count(),
            1
        );
        assert_eq!(launches.load(Ordering::SeqCst), 1);
        // A host can time out and disappear while the original GUI is still
        // starting. A subsequent request must continue waiting for that GUI.
        use crate::browser_ipc::ForwardResult;
        let outcome = super::wait_for_delivery(
            || ForwardResult::NotRunning,
            || false,
            Duration::from_millis(20),
        );
        assert!(matches!(outcome, super::WaitOutcome::TimedOut));
        assert!(coordinate(
            &name,
            Duration::from_secs(1),
            || Ok(launches.load(Ordering::SeqCst) != 0),
            || {
                launches.fetch_add(1, Ordering::SeqCst);
                Ok(())
            }
        )
        .unwrap()
        .is_none());
        assert_eq!(launches.load(Ordering::SeqCst), 1);
        assert!(executable_running(&std::env::current_exe().unwrap()).unwrap());
        assert!(
            coordinate(&name, Duration::from_secs(1), || Ok(false), || Ok(()))
                .unwrap()
                .is_some()
        );
    }
}

#[cfg(windows)]
fn deliver_to_app(
    executable: &Path,
    url: &str,
    filename: Option<&str>,
    request_headers: Option<&str>,
    timeout: std::time::Duration,
    firefox: bool,
) -> Value {
    use crate::browser_ipc::{forward_download, ForwardResult};
    let delivered = json!({"ok":true,"status":"janela de confirmacao solicitada"});
    let busy = json!({
        "ok":false,
        "error":"FlowDM ocupado; feche a janela de confirmacao e tente novamente"
    });
    match forward_download(url, filename, request_headers) {
        ForwardResult::Delivered => return delivered,
        ForwardResult::Busy => return busy,
        ForwardResult::NotRunning => {}
    }
    // Only one host may decide to launch at a time. Other hosts wait for
    // the same GUI and independently deliver their own download request.
    let started = std::time::Instant::now();
    let Ok(mut child) = cold_start::launch_if_needed(executable, timeout, firefox) else {
        return json!({"ok":false,"error":"nao foi possivel abrir o FlowDM"});
    };
    let outcome = wait_for_delivery(
        || forward_download(url, filename, request_headers),
        || {
            child
                .as_mut()
                .is_some_and(|child| matches!(child.try_wait(), Ok(Some(_))))
        },
        timeout.saturating_sub(started.elapsed()),
    );
    match outcome {
        WaitOutcome::Delivered => delivered,
        WaitOutcome::Busy => busy,
        WaitOutcome::Exited => json!({
            "ok":false,
            "error":"O FlowDM nao abriu a janela de confirmacao; o download continua no navegador"
        }),
        // Dropping Child only closes our process handle. A slow GUI can
        // finish opening after the browser has recovered its download.
        WaitOutcome::TimedOut => json!({
            "ok":false,
            "error":"Tempo esgotado aguardando o FlowDM; o download continua no navegador"
        }),
    }
}

//! Native Messaging v0.1.2: host independente e canal local de integracao.
//! Nenhuma URL recebida sera executada por shell ou baixada automaticamente.
use serde_json::{json, Value};
#[cfg(not(windows))]
use std::process::Command;
use std::{
    io::{self, Read, Write},
    path::Path,
};
pub const MAX_MESSAGE: usize = 65536;
pub const MAX_URL: usize = 8192;
const OFFICIAL_ORIGIN: &str = "chrome-extension://hoijmklneijgogldgnhekipgponlhpph/";
const CHROME_STORE_ORIGIN: &str = "chrome-extension://cjiphijefhdnifffnohppmlphmahecff/";
const EDGE_STORE_ORIGIN: &str = "chrome-extension://ekcndpjplneiebpfchciobpfkhiegfpn/";
const FIREFOX_EXTENSION_ID: &str = "flowdm@andrelluz.github.io";
const OFFICIAL_ORIGINS: [&str; 4] = [
    OFFICIAL_ORIGIN,
    CHROME_STORE_ORIGIN,
    EDGE_STORE_ORIGIN,
    FIREFOX_EXTENSION_ID,
];

fn is_official_origin(origin: &str) -> bool {
    OFFICIAL_ORIGINS.iter().any(|approved| *approved == origin)
}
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
pub fn valid_origin(origin: &str) -> bool {
    if origin == FIREFOX_EXTENSION_ID {
        return true;
    }
    let Some(id) = origin
        .strip_prefix("chrome-extension://")
        .and_then(|s| s.strip_suffix('/'))
    else {
        return false;
    };
    id.len() == 32 && id.bytes().all(|b| (b'a'..=b'p').contains(&b))
}
/// Only a leaf name may cross the browser/host boundary, never a path.
pub fn valid_filename(name: &str) -> bool {
    if name.is_empty()
        || name.len() > 240
        || name.ends_with(['.', ' '])
        || name
            .chars()
            .any(|c| c.is_control() || matches!(c, '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}') || "<>:\"/\\|?*".contains(c))
    {
        return false;
    }
    let stem = name
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    !["CON", "PRN", "AUX", "NUL", "CLOCK$", "CONIN$", "CONOUT$"].contains(&stem.as_str())
        && !stem
            .strip_prefix("COM")
            .or_else(|| stem.strip_prefix("LPT"))
            .is_some_and(|suffix| {
                matches!(
                    suffix,
                    "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
                )
            })
}
pub fn valid_url(input: &str) -> bool {
    if input.is_empty()
        || input.len() > MAX_URL
        || input.chars().any(|c| c.is_control() || c == '\\')
        || input.trim() != input
    {
        return false;
    }
    let Ok(url) = url::Url::parse(input) else {
        return false;
    };
    matches!(url.scheme(), "http" | "https")
        && url.host_str().is_some()
        && url.username().is_empty()
        && url.password().is_none()
        && !url.host_str().is_some_and(|h| h.contains('%'))
}
const GOOGLE_DOWNLOAD_HOSTS: [&str; 2] = [
    "drive.usercontent.google.com",
    "takeout-download-drive.usercontent.google.com",
];
pub(crate) fn google_download_url(url: &str) -> bool {
    url::Url::parse(url).is_ok_and(|parsed| {
        parsed.scheme() == "https"
            && parsed
                .host_str()
                .is_some_and(|host| GOOGLE_DOWNLOAD_HOSTS.contains(&host))
            && parsed.username().is_empty()
            && parsed.password().is_none()
    })
}
fn safe_browser_header_value(value: &str, max: usize) -> bool {
    value.len() <= max && !value.chars().any(char::is_control)
}
fn browser_headers_from_value(url: &str, value: &Value) -> Option<String> {
    if !google_download_url(url) {
        return None;
    }
    let object = value.as_object()?;
    const ALLOWED: [(&str, &str, usize); 4] = [
        ("cookie", "Cookie", 16_384),
        ("user-agent", "User-Agent", 2_048),
        ("accept", "Accept", 2_048),
        ("referer", "Referer", 8_192),
    ];
    if object
        .keys()
        .any(|key| !ALLOWED.iter().any(|(name, _, _)| name == key))
    {
        return None;
    }
    let mut output = String::new();
    for (json_name, header_name, max) in ALLOWED {
        if let Some(value) = object.get(json_name) {
            let value = value.as_str()?;
            if !safe_browser_header_value(value, max) {
                return None;
            }
            if !value.is_empty() {
                output.push_str(&format!("{header_name}: {value}\r\n"));
            }
        }
    }
    (output.len() <= 28_672).then_some(output)
}
fn validate_browser_header_block(url: &str, headers: &str) -> Option<String> {
    if !google_download_url(url) || headers.len() > 28_672 {
        return None;
    }
    let mut values = serde_json::Map::new();
    for line in headers.lines() {
        let (name, value) = line.split_once(':')?;
        let json_name = match name.trim().to_ascii_lowercase().as_str() {
            "cookie" => "cookie",
            "user-agent" => "user-agent",
            "accept" => "accept",
            "referer" => "referer",
            _ => return None,
        };
        if values.contains_key(json_name) {
            return None;
        }
        values.insert(json_name.to_owned(), Value::String(value.trim().to_owned()));
    }
    browser_headers_from_value(url, &Value::Object(values))
}
pub fn validate_local_payload(value: &Value) -> Option<(&str, Option<&str>, Option<String>)> {
    let object = value.as_object()?;
    if object
        .keys()
        .any(|key| !matches!(key.as_str(), "url" | "filename" | "request_headers"))
    {
        return None;
    }
    let url = object.get("url")?.as_str()?;
    if !valid_url(url) {
        return None;
    }
    let filename = match object.get("filename") {
        Some(value) => Some(value.as_str().filter(|name| valid_filename(name))?),
        None => None,
    };
    let request_headers = match object.get("request_headers") {
        Some(value) => Some(validate_browser_header_block(url, value.as_str()?)?),
        None => None,
    };
    Some((url, filename, request_headers))
}

pub fn process_message(
    message: &Value,
    origin: &str,
    approved: &[String],
    executable: &Path,
) -> Value {
    if !is_official_origin(origin) || !valid_origin(origin) || !approved.iter().any(|o| o == origin)
    {
        return json!({"ok":false,"error":"origem nao autorizada"});
    }
    let Some(obj) = message.as_object() else {
        return json!({"ok":false,"error":"mensagem invalida"});
    };
    if obj.get("version").and_then(Value::as_u64) != Some(1) {
        return json!({"ok":false,"error":"protocolo invalido"});
    }
    match obj.get("type").and_then(Value::as_str) {
        Some("hello") if obj.len() == 2 => {
            json!({"ok":true,"version":1,"app":"FlowDM","release":env!("CARGO_PKG_VERSION")})
        }
        Some("getSpecialKeys") if obj.len() == 2 => {
            let settings = crate::browser_rules::read_special_key_settings();
            json!({"ok":true,"enabled":settings.enabled,"keys":settings.selected_keys(),
                "force_enabled":settings.force_enabled,"force_keys":settings.selected_force_keys(),
                "force_right_click":settings.force_right_click,"force_downloads_only":settings.force_downloads_only})
        }
        Some("getUiPreferences") if obj.len() == 2 => {
            let prefs = crate::browser_rules::read_browser_ui_preferences();
            json!({"ok":true,"context_download_link":prefs.context_download_link,"panels":prefs.panels})
        }
        Some("saveUiPreferences")
            if obj.len() == 3
                && obj
                    .get("context_download_link")
                    .is_some_and(Value::is_boolean) =>
        {
            let mut prefs = crate::browser_rules::read_browser_ui_preferences();
            prefs.context_download_link = obj["context_download_link"].as_bool().unwrap_or(true);
            match crate::browser_rules::write_browser_ui_preferences(prefs.clone()) {
                Ok(()) => json!({"ok":true,"context_download_link":prefs.context_download_link}),
                Err(_) => {
                    json!({"ok":false,"error":"preferencias do navegador nao puderam ser salvas"})
                }
            }
        }
        Some("getCaptureRules") if obj.len() == 2 => match crate::browser_rules::read_for_host() {
            Ok((rules, exists)) => json!({"ok":true,"exists":exists,"rules":{
                "excluded_hosts":rules.excluded_hosts,"excluded_url_patterns":rules.excluded_url_patterns,
                "excluded_extensions":rules.excluded_extensions,"file_extensions":rules.file_extensions,
                "media_extensions":rules.media_extensions,"minimum_size_mb":rules.minimum_size_mb,
                "auto_capture":rules.auto_capture,"capture_files":rules.capture_files,"capture_media":rules.capture_media
            }}),
            Err(error) => {
                json!({"ok":false,"error":format!("regras de captura indisponiveis: {error}")})
            }
        },
        Some("saveCaptureRules")
            if obj.len() == 4 && obj.contains_key("rules") && obj.contains_key("expected") =>
        {
            const RULE_KEYS: &[&str] = &[
                "excluded_hosts",
                "excluded_url_patterns",
                "excluded_extensions",
                "file_extensions",
                "media_extensions",
                "minimum_size_mb",
                "auto_capture",
                "capture_files",
                "capture_media",
            ];
            if !obj["rules"].as_object().is_some_and(|rules| {
                rules.len() == RULE_KEYS.len()
                    && rules.keys().all(|key| RULE_KEYS.contains(&key.as_str()))
            }) {
                return json!({"ok":false,"error":"campos de regras invalidos"});
            }
            if !obj["expected"].as_object().is_some_and(|rules| {
                rules.len() == RULE_KEYS.len()
                    && rules.keys().all(|key| RULE_KEYS.contains(&key.as_str()))
            }) {
                return json!({"ok":false,"error":"campos de regras de origem invalidos"});
            }
            let rules: crate::browser_rules::BrowserExclusions =
                match serde_json::from_value(obj["rules"].clone()) {
                    Ok(rules) => rules,
                    Err(_) => return json!({"ok":false,"error":"formato de regras invalido"}),
                };
            if let Err(error) = crate::browser_rules::validate_capture_rules(&rules) {
                return json!({"ok":false,"error":error});
            }
            let expected: crate::browser_rules::BrowserExclusions =
                match serde_json::from_value(obj["expected"].clone()) {
                    Ok(expected) => expected,
                    Err(_) => {
                        return json!({"ok":false,"error":"formato de regras de origem invalido"})
                    }
                };
            if let Err(error) = crate::browser_rules::validate_capture_rules(&expected) {
                return json!({"ok":false,"error":format!("regras de origem invalidas: {error}")});
            }
            let (current, _) = match crate::browser_rules::read_for_host() {
                Ok(current) => current,
                Err(error) => {
                    return json!({"ok":false,"error":format!("regras atuais indisponiveis: {error}")})
                }
            };
            if !crate::browser_rules::capture_settings_equal(&current, &expected) {
                return json!({"ok":false,"conflict":true,"error":"As regras mudaram em outra janela. Recarregue antes de salvar."});
            }
            match crate::browser_rules::write_if_unchanged(&expected, &rules) {
                Ok(()) => json!({"ok":true,"rules":{
                    "excluded_hosts":rules.excluded_hosts,"excluded_url_patterns":rules.excluded_url_patterns,
                    "excluded_extensions":rules.excluded_extensions,"file_extensions":rules.file_extensions,
                    "media_extensions":rules.media_extensions,"minimum_size_mb":rules.minimum_size_mb,
                    "auto_capture":rules.auto_capture,"capture_files":rules.capture_files,"capture_media":rules.capture_media
                }}),
                Err(error) => {
                    json!({"ok":false,"error":format!("nao foi possivel salvar regras: {error}")})
                }
            }
        }
        Some("download") if (3..=6).contains(&obj.len()) => {
            if obj.keys().any(|k| {
                ![
                    "version",
                    "type",
                    "url",
                    "filename",
                    "automatic",
                    "request_headers",
                ]
                .contains(&k.as_str())
            }) {
                return json!({"ok":false,"error":"campos nao permitidos"});
            }
            let automatic = match obj.get("automatic") {
                None => false,
                Some(Value::Bool(value)) => *value,
                Some(_) => return json!({"ok":false,"error":"campo automatic invalido"}),
            };
            let filename = obj.get("filename").and_then(Value::as_str);
            if obj.contains_key("filename") && !filename.is_some_and(valid_filename) {
                return json!({"ok":false,"error":"nome de arquivo invalido"});
            }
            let Some(url) = obj.get("url").and_then(Value::as_str) else {
                return json!({"ok":false,"error":"URL ausente"});
            };
            if !valid_url(url) {
                return json!({"ok":false,"error":"URL HTTP/HTTPS invalida"});
            }
            let request_headers = match obj.get("request_headers") {
                Some(value) => match browser_headers_from_value(url, value) {
                    Some(headers) => Some(headers),
                    None => return json!({"ok":false,"error":"cabecalhos de navegador invalidos"}),
                },
                None => None,
            };
            if automatic && !crate::browser_rules::automatic_capture_allowed(url) {
                return json!({"ok":false,"excluded":true,"error":"captura automatica desativada para esta regra"});
            }
            if !executable.is_file() {
                return json!({"ok":false,"error":"FlowDM nao encontrado"});
            }
            // Se o FlowDM ja esta aberto, entrega somente para a janela de confirmacao.
            // Nunca inicia outra instancia em cima do mesmo historico.
            #[cfg(windows)]
            {
                return deliver_to_app(
                    executable,
                    url,
                    filename,
                    request_headers.as_deref(),
                    HOST_START_TIMEOUT,
                    origin == FIREFOX_EXTENSION_ID,
                );
            }
            #[cfg(not(windows))]
            {
                match Command::new(executable).arg("--url").arg(url).spawn() {
                    Ok(_) => json!({"ok":true,"status":"janela de confirmacao solicitada"}),
                    Err(_) => json!({"ok":false,"error":"nao foi possivel abrir o FlowDM"}),
                }
            }
        }
        _ => json!({"ok":false,"error":"tipo ou campos nao permitidos"}),
    }
}
pub fn read_frame<R: Read>(reader: &mut R) -> io::Result<Option<Value>> {
    let mut len = [0u8; 4];
    if reader.read(&mut len[..1])? == 0 {
        return Ok(None);
    }
    reader.read_exact(&mut len[1..])?;
    let size = u32::from_le_bytes(len) as usize;
    if size == 0 || size > MAX_MESSAGE {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "mensagem longa ou vazia",
        ));
    }
    let mut bytes = vec![0; size];
    reader.read_exact(&mut bytes)?;
    let value = serde_json::from_slice(&bytes)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    Ok(Some(value))
}
pub fn write_frame<W: Write>(writer: &mut W, value: &Value) -> io::Result<()> {
    let bytes = serde_json::to_vec(value)?;
    if bytes.len() > MAX_MESSAGE {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "resposta longa"));
    }
    writer.write_all(&(bytes.len() as u32).to_le_bytes())?;
    writer.write_all(&bytes)?;
    writer.flush()
}
fn native_launch(
    args: &[String],
    exe_path: &Path,
) -> io::Result<(String, std::path::PathBuf, &'static str)> {
    let firefox_manifest = exe_path.with_file_name("native-host-firefox.json");
    let firefox = args.get(1).is_some_and(|id| id == FIREFOX_EXTENSION_ID)
        && args.first().is_some_and(|path| {
            let supplied = Path::new(path);
            supplied == firefox_manifest
                || supplied
                    .canonicalize()
                    .ok()
                    .zip(firefox_manifest.canonicalize().ok())
                    .is_some_and(|(left, right)| left == right)
        });
    let origin = if firefox {
        FIREFOX_EXTENSION_ID.to_owned()
    } else {
        args.first().cloned().unwrap_or_default()
    };
    if !firefox && origin == FIREFOX_EXTENSION_ID {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "origem nao autorizada",
        ));
    }
    Ok(if firefox {
        (origin, firefox_manifest, "allowed_extensions")
    } else {
        (
            origin,
            exe_path.with_file_name("native-host.json"),
            "allowed_origins",
        )
    })
}

pub fn run_host() -> io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let exe_path = std::env::current_exe()?;
    let (origin, manifest, allowlist) = native_launch(&args, &exe_path)?;
    let config: Value = serde_json::from_slice(&std::fs::read(&manifest)?)?;
    let origins = config
        .get(allowlist)
        .and_then(Value::as_array)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "allowed_origins ausente"))?
        .iter()
        .filter_map(Value::as_str)
        .map(ToOwned::to_owned)
        .collect::<Vec<_>>();
    if !is_official_origin(&origin)
        || !valid_origin(&origin)
        || !origins.iter().any(|x| x == &origin)
    {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "origem nao autorizada",
        ));
    }
    let exe = std::env::current_exe()?.with_file_name("fluxodm.exe");
    let stdin = io::stdin();
    let mut reader = stdin.lock();
    let stdout = io::stdout();
    let mut writer = stdout.lock();
    while let Some(value) = read_frame(&mut reader)? {
        let result = process_message(&value, &origin, &origins, &exe);
        write_frame(&mut writer, &result)?;
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    const ORIGIN: &str = OFFICIAL_ORIGIN;
    #[test]
    fn firefox_launch_requires_manifest_path_and_fixed_addon_id() {
        let executable = Path::new(r"C:\FlowDM\fluxodm-native-host.exe");
        let manifest = executable.with_file_name("native-host-firefox.json");
        let args = vec![
            manifest.to_string_lossy().into_owned(),
            FIREFOX_EXTENSION_ID.into(),
        ];
        let (origin, actual, key) = native_launch(&args, executable).unwrap();
        assert_eq!(origin, FIREFOX_EXTENSION_ID);
        assert_eq!(actual, manifest);
        assert_eq!(key, "allowed_extensions");
        assert!(native_launch(&[FIREFOX_EXTENSION_ID.into()], executable).is_err());
        let (_, _, key) = native_launch(&[OFFICIAL_ORIGIN.into()], executable).unwrap();
        assert_eq!(key, "allowed_origins");
        assert_eq!(
            process_message(
                &json!({"version":1,"type":"hello"}),
                FIREFOX_EXTENSION_ID,
                &[OFFICIAL_ORIGIN.into()],
                executable
            )["ok"],
            false
        );
    }
    #[test]
    fn filename_rules() {
        assert!(valid_filename("7z2606-x64.exe"));
        assert!(valid_filename("relatório.pdf"));
        for name in [
            "../evil.exe",
            "C:\\file.exe",
            "file.exe:payload",
            "CON.txt",
            "LPT1.exe",
            "x.",
            "x ",
            "",
            "a\n.exe",
        ] {
            assert!(!valid_filename(name), "{name}");
        }
    }
    #[test]
    fn origin_rules() {
        assert!(valid_origin(ORIGIN));
        assert!(!valid_origin("https://example.com/"));
        assert!(!valid_origin("chrome-extension://evil/"));
        for origin in OFFICIAL_ORIGINS {
            assert!(valid_origin(origin));
            assert!(is_official_origin(origin));
        }
        assert!(!is_official_origin(
            "chrome-extension://bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb/"
        ));
    }
    #[test]
    fn store_origins_are_accepted_only_when_present_in_manifest_allowlist() {
        let approved = OFFICIAL_ORIGINS
            .iter()
            .map(|origin| (*origin).to_owned())
            .collect::<Vec<_>>();
        let hello = json!({"version":1,"type":"hello"});
        let exe = Path::new("absent.exe");
        for origin in OFFICIAL_ORIGINS {
            assert_eq!(
                process_message(&hello, origin, &approved, exe)["ok"],
                true,
                "{origin}"
            );
        }
        let unlisted = "chrome-extension://bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb/";
        assert_eq!(
            process_message(&hello, unlisted, &approved, exe)["ok"],
            false
        );
        assert_eq!(
            process_message(&hello, CHROME_STORE_ORIGIN, &[ORIGIN.into()], exe)["ok"],
            false
        );
    }
    #[test]
    fn url_rules() {
        let cases: Vec<(String, bool)> =
            serde_json::from_str(include_str!("../scripts/browser-security-url-cases.json"))
                .unwrap();
        for (url, expected) in cases {
            assert_eq!(valid_url(&url), expected, "URL validation fixture");
        }
        for u in [
            "file:///C:/secret",
            "javascript:alert(1)",
            "ftp://x/a",
            "http://user:pass@example.org/a",
            "https://example.org/a\nfoo",
            "http://",
            "https://example.org/a\r",
        ] {
            assert!(!valid_url(u), "{u}");
        }
        assert!(valid_url("https://example.org/a.zip?x=1"));
    }
    #[test]
    fn browser_auth_headers_are_allowlisted_scoped_and_never_accept_header_injection() {
        let url =
            "https://takeout-download-drive.usercontent.google.com/download/export.zip?token=x";
        let headers = json!({
            "cookie":"SID=session-value; HSID=another",
            "user-agent":"Chrome/123",
            "accept":"*/*",
            "referer":"https://takeout.google.com/"
        });
        let block = browser_headers_from_value(url, &headers).unwrap();
        assert!(block.contains("Cookie: SID=session-value; HSID=another\r\n"));
        assert!(block.contains("User-Agent: Chrome/123\r\n"));
        assert!(browser_headers_from_value("https://example.org/file.zip", &headers).is_none());
        assert!(
            browser_headers_from_value(url, &json!({"cookie":"a\r\nHost: attacker.test"}))
                .is_none()
        );
        assert!(
            browser_headers_from_value(url, &json!({"authorization":"Bearer secret"})).is_none()
        );
        assert!(validate_browser_header_block(url, &block).is_some());
        assert!(validate_browser_header_block("https://example.org/file.zip", &block).is_none());
    }
    #[test]
    fn local_payload_carries_only_validated_google_headers() {
        let valid = json!({
            "url":"https://drive.usercontent.google.com/download?id=1",
            "filename":"export.zip",
            "request_headers":"Cookie: SID=session\r\n"
        });
        let (_, _, headers) = validate_local_payload(&valid).unwrap();
        assert_eq!(headers.as_deref(), Some("Cookie: SID=session\r\n"));
        let invalid = json!({
            "url":"https://example.org/file.zip",
            "request_headers":"Cookie: SID=session\r\n"
        });
        assert!(validate_local_payload(&invalid).is_none());
    }
    #[test]
    fn framing() {
        assert!(read_frame(&mut &[1u8][..]).is_err());
        assert!(read_frame(&mut &[4u8, 0, 0, 0, 123][..]).is_err());
        assert!(read_frame(&mut &[][..]).unwrap().is_none());
        let mut data = Vec::new();
        write_frame(&mut data, &json!({"version":1,"type":"hello"})).unwrap();
        assert_eq!(
            read_frame(&mut data.as_slice()).unwrap().unwrap()["type"],
            "hello"
        );
        assert!(read_frame(&mut [0xff, 0xff, 0xff, 0x7f].as_slice()).is_err());
    }
    #[test]
    fn rejects_unauthorized_and_extra_fields() {
        let foreign = "chrome-extension://aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/";
        assert!(!process_message(
            &json!({"version":1,"type":"hello"}),
            foreign,
            &[foreign.into()],
            Path::new("absent.exe")
        )["ok"]
            .as_bool()
            .unwrap());
        assert!(validate_local_payload(
            &json!({"url":"https://example.org/a?token=secret","filename":"a.pdf"})
        )
        .is_some());
        assert!(validate_local_payload(
            &json!({"url":"https://example.org/a","filename":"a.pdf","output":"C:/outside"})
        )
        .is_none());
        assert!(validate_local_payload(
            &json!({"url":"https://example.org/a","filename":"COM¹.txt"})
        )
        .is_none());
        let approved = vec![ORIGIN.into()];
        let exe = Path::new("absent.exe");
        assert_eq!(
            process_message(
                &json!({"version":1,"type":"hello"}),
                "chrome-extension://aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/",
                &approved,
                exe
            )["ok"],
            false
        );
        assert_eq!(
            process_message(
                &json!({"version":1,"type":"hello","command":"whoami"}),
                ORIGIN,
                &approved,
                exe
            )["ok"],
            false
        );
        assert_eq!(
            process_message(&json!({"version":1,"type":"hello"}), ORIGIN, &approved, exe)["ok"],
            true
        );
    }
    #[test]
    fn capture_rules_protocol_rejects_unauthorized_and_invalid_content() {
        let approved = vec![ORIGIN.into()];
        let exe = Path::new("absent.exe");
        let keys = process_message(
            &json!({"version":1,"type":"getSpecialKeys"}),
            ORIGIN,
            &approved,
            exe,
        );
        assert_eq!(keys["ok"], true);
        assert!(keys["enabled"].is_boolean());
        assert!(keys["force_enabled"].is_boolean());
        assert!(keys["force_right_click"].is_boolean());
        assert!(keys["force_downloads_only"].is_boolean());
        assert!(keys["keys"].as_array().is_some_and(|items| items
            .iter()
            .all(
                |key| ["Alt", "Shift", "Ctrl", "Del"].contains(&key.as_str().unwrap_or_default())
            )));
        assert!(keys["force_keys"].as_array().is_some_and(|items| items
            .iter()
            .all(
                |key| ["Alt", "Shift", "Ctrl", "Ins"].contains(&key.as_str().unwrap_or_default())
            )));
        let read = json!({"version":1,"type":"getCaptureRules"});
        let rules_response = process_message(&read, ORIGIN, &approved, exe);
        assert_eq!(rules_response["ok"], true, "{rules_response:?}");
        assert_eq!(
            process_message(
                &read,
                "chrome-extension://aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/",
                &approved,
                exe
            )["ok"],
            false
        );
        let expected = json!({"minimum_size_mb":0,"auto_capture":true,"capture_files":true,"capture_media":true,
            "excluded_hosts":[],"excluded_url_patterns":[],"excluded_extensions":[],"file_extensions":["pdf"],"media_extensions":["mp4"]});
        let invalid = json!({"version":1,"type":"saveCaptureRules","expected":expected.clone(),"rules":{
            "minimum_size_mb":1000001,"auto_capture":true,"capture_files":true,"capture_media":true,
            "excluded_hosts":[],"excluded_url_patterns":[],"excluded_extensions":[],"file_extensions":["pdf"],"media_extensions":["mp4"]
        }});
        let response = process_message(&invalid, ORIGIN, &approved, exe);
        assert_eq!(response["ok"], false);
        assert_eq!(response["error"], "minimum_size_mb fora do limite");
        let forbidden_rule = json!({"version":1,"type":"saveCaptureRules","expected":expected,"rules":{
            "minimum_size_mb":0,"auto_capture":true,"capture_files":true,"capture_media":true,
            "excluded_hosts":[],"excluded_url_patterns":[],"excluded_extensions":[],"file_extensions":["pdf"],"media_extensions":["mp4"],"suppress_cancel_warning":true
        }});
        assert_eq!(
            process_message(&forbidden_rule, ORIGIN, &approved, exe)["error"],
            "campos de regras invalidos"
        );
        let extra = json!({"version":1,"type":"getCaptureRules","command":"other"});
        assert_eq!(process_message(&extra, ORIGIN, &approved, exe)["ok"], false);
    }

    #[test]
    fn browser_ui_preferences_protocol_is_allowlisted_and_origin_scoped() {
        let approved = vec![ORIGIN.into()];
        let exe = Path::new("absent.exe");
        let read = process_message(
            &json!({"version":1,"type":"getUiPreferences"}),
            ORIGIN,
            &approved,
            exe,
        );
        assert_eq!(read["ok"], true);
        assert!(read["context_download_link"].is_boolean());
        assert_eq!(
            process_message(
                &json!({"version":1,"type":"getUiPreferences"}),
                "chrome-extension://aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/",
                &approved,
                exe
            )["ok"],
            false
        );
        assert_eq!(
            process_message(
                &json!({"version":1,"type":"saveUiPreferences","context_download_link":"yes"}),
                ORIGIN,
                &approved,
                exe
            )["ok"],
            false
        );
        assert_eq!(
            process_message(
                &json!({"version":1,"type":"saveUiPreferences","context_download_link":true,"unexpected":1}),
                ORIGIN,
                &approved,
                exe
            )["ok"],
            false
        );
    }

    #[test]
    fn accepts_automatic_download_payload_with_filename() {
        let approved = vec![ORIGIN.into()];
        let exe = Path::new("absent.exe");
        let response = process_message(
            &json!({
                "version":1,
                "type":"download",
                "url":"https://example.org/file.iso",
                "filename":"file.iso",
                "automatic":true
            }),
            ORIGIN,
            &approved,
            exe,
        );
        assert_eq!(response["error"], "FlowDM nao encontrado");
    }
    #[cfg(windows)]
    #[test]
    fn cold_start_waits_for_delivery_and_never_acks_without_confirmation() {
        use crate::browser_ipc::ForwardResult;
        use std::time::Duration;
        let delivered = wait_for_delivery(
            || ForwardResult::Delivered,
            || false,
            Duration::from_millis(400),
        );
        assert!(matches!(delivered, WaitOutcome::Delivered));
        let busy = wait_for_delivery(|| ForwardResult::Busy, || false, Duration::from_millis(400));
        assert!(matches!(busy, WaitOutcome::Busy));
        let mut calls = 0;
        let timed_out = wait_for_delivery(
            || {
                calls += 1;
                if calls >= 2 {
                    ForwardResult::Delivered
                } else {
                    ForwardResult::NotRunning
                }
            },
            || false,
            Duration::from_millis(2000),
        );
        assert!(matches!(timed_out, WaitOutcome::Delivered));
        let never = wait_for_delivery(
            || ForwardResult::NotRunning,
            || false,
            Duration::from_millis(250),
        );
        assert!(matches!(never, WaitOutcome::TimedOut));
    }
}

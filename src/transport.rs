//! WinHTTP transport using OS certificate validation. No insecure fallback.
use std::{
    ffi::c_void,
    fs::{self, File, OpenOptions},
    io::{self, Read, Seek, SeekFrom, Write},
    mem::{size_of, zeroed},
    os::windows::fs::{FileExt, OpenOptionsExt},
    path::{Path, PathBuf},
    ptr::{null, null_mut},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};
type Handle = *mut c_void;
#[repr(C)]
struct UrlComponents {
    size: u32,
    scheme_text: *mut u16,
    scheme_len: u32,
    scheme: i32,
    host: *mut u16,
    host_len: u32,
    port: u16,
    user: *mut u16,
    user_len: u32,
    password: *mut u16,
    password_len: u32,
    path: *mut u16,
    path_len: u32,
    extra: *mut u16,
    extra_len: u32,
}
#[link(name = "winhttp")]
extern "system" {
    fn WinHttpCrackUrl(url: *const u16, len: u32, flags: u32, parts: *mut UrlComponents) -> i32;
    fn WinHttpOpen(
        agent: *const u16,
        access: u32,
        proxy: *const u16,
        bypass: *const u16,
        flags: u32,
    ) -> Handle;
    fn WinHttpConnect(session: Handle, host: *const u16, port: u16, reserved: u32) -> Handle;
    fn WinHttpOpenRequest(
        connection: Handle,
        verb: *const u16,
        path: *const u16,
        version: *const u16,
        referer: *const u16,
        accept: *const *const u16,
        flags: u32,
    ) -> Handle;
    fn WinHttpSendRequest(
        request: Handle,
        headers: *const u16,
        len: u32,
        data: Handle,
        data_len: u32,
        total: u32,
        context: usize,
    ) -> i32;
    fn WinHttpReceiveResponse(request: Handle, reserved: Handle) -> i32;
    fn WinHttpQueryHeaders(
        request: Handle,
        info: u32,
        name: *const u16,
        buffer: Handle,
        len: *mut u32,
        index: *mut u32,
    ) -> i32;
    fn WinHttpReadData(request: Handle, buffer: Handle, len: u32, read: *mut u32) -> i32;
    fn WinHttpSetTimeouts(
        handle: Handle,
        resolve: i32,
        connect: i32,
        send: i32,
        receive: i32,
    ) -> i32;
    fn WinHttpSetOption(handle: Handle, option: u32, buffer: Handle, len: u32) -> i32;
    fn WinHttpCloseHandle(handle: Handle) -> i32;
}
struct Internet(Handle);
impl Internet {
    fn new(h: Handle) -> io::Result<Self> {
        if h.is_null() {
            Err(io::Error::last_os_error())
        } else {
            Ok(Self(h))
        }
    }
}
impl Drop for Internet {
    fn drop(&mut self) {
        unsafe {
            WinHttpCloseHandle(self.0);
        }
    }
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
fn check(ok: i32) -> io::Result<()> {
    if ok == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}
fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}
unsafe fn component(p: *mut u16, n: u32) -> String {
    if n == 0 {
        String::new()
    } else {
        String::from_utf16_lossy(std::slice::from_raw_parts(p, n as usize))
    }
}
struct Url {
    host: Vec<u16>,
    path: Vec<u16>,
    port: u16,
    secure: bool,
}
fn parse_url(url: &str) -> io::Result<Url> {
    if url.len() > 32768 || url.chars().any(|c| c.is_control()) {
        return Err(invalid("URL inválida."));
    }
    let text = wide(url);
    unsafe {
        let mut p: UrlComponents = zeroed();
        p.size = size_of::<UrlComponents>() as u32;
        p.host_len = u32::MAX;
        p.path_len = u32::MAX;
        p.extra_len = u32::MAX;
        p.user_len = u32::MAX;
        p.password_len = u32::MAX;
        check(WinHttpCrackUrl(text.as_ptr(), 0, 0, &mut p))?;
        if !matches!(p.scheme, 1 | 2) || p.host_len == 0 || p.user_len != 0 || p.password_len != 0 {
            return Err(invalid("Use HTTP/HTTPS sem credenciais embutidas."));
        }
        let host = component(p.host, p.host_len);
        let mut path = component(p.path, p.path_len);
        if path.is_empty() {
            path.push('/');
        }
        let extra = component(p.extra, p.extra_len);
        path.push_str(extra.split('#').next().unwrap_or(""));
        Ok(Url {
            host: wide(&host),
            path: wide(&path),
            port: p.port,
            secure: p.scheme == 2,
        })
    }
}
unsafe fn content_length(request: Handle) -> io::Result<Option<u64>> {
    let mut buf = [0u16; 32];
    let mut len = (buf.len() * 2) as u32;
    if WinHttpQueryHeaders(
        request,
        5,
        null(),
        buf.as_mut_ptr().cast(),
        &mut len,
        null_mut(),
    ) == 0
    {
        let error = io::Error::last_os_error();
        if error.raw_os_error() == Some(12150) {
            return Ok(None);
        }
        return Err(error);
    }
    let text = String::from_utf16_lossy(&buf[..len as usize / 2]);
    text.parse()
        .map(Some)
        .map_err(|_| invalid("Content-Length inválido."))
}
unsafe fn header(request: Handle, name: &str) -> io::Result<Option<String>> {
    let name = wide(name);
    let mut buf = vec![0u16; 4096];
    let mut len = (buf.len() * 2) as u32;
    if WinHttpQueryHeaders(
        request,
        0xFFFF,
        name.as_ptr(),
        buf.as_mut_ptr().cast(),
        &mut len,
        null_mut(),
    ) == 0
    {
        let e = io::Error::last_os_error();
        if e.raw_os_error() == Some(12150) {
            return Ok(None);
        }
        return Err(e);
    }
    Ok(Some(
        String::from_utf16_lossy(&buf[..len as usize / 2])
            .trim()
            .to_owned(),
    ))
}
fn strong_etag(value: Option<String>) -> Option<String> {
    value.filter(|v| {
        let bytes = v.as_bytes();
        bytes.len() >= 2
            && bytes[0] == b'"'
            && bytes[bytes.len() - 1] == b'"'
            && bytes[1..bytes.len() - 1]
                .iter()
                .all(|&b| b == 0x21 || (0x23..=0x7e).contains(&b) || b >= 0x80)
    })
}
#[cfg(test)]
#[test]
fn rejects_invalid_etag_for_resume() {
    for v in ["W/\"abc\"", "\"", "\"a\r\nb\"", "\"a b\"", "\"a\"b\""] {
        assert!(strong_etag(Some(v.into())).is_none());
    }
    assert_eq!(strong_etag(Some("\"abc\"".into())), Some("\"abc\"".into()));
}
pub fn part_path_public(destination: &Path) -> PathBuf {
    part_path(destination)
}
fn part_path(destination: &Path) -> PathBuf {
    let mut p = destination.as_os_str().to_os_string();
    p.push(".part");
    PathBuf::from(p)
}

/// Owned resumable transfer metadata and the exclusive handle to its `.part` file.
#[derive(Debug)]
pub struct TransferState {
    pub bytes: u64,
    pub total: Option<u64>,
    pub validator: Option<String>,
    segments: Option<Vec<SegmentProgress>>,
    destination: PathBuf,
    part: PathBuf,
    file: Option<File>,
}
impl TransferState {
    pub fn discard_partial(&mut self) -> io::Result<()> {
        // Never delete the final destination. A completed transfer has no owned partial.
        if self.file.is_none() {
            return Ok(());
        }
        drop(self.file.take());
        match fs::remove_file(&self.part) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
        remove_recovery(&self.destination)?;
        self.bytes = 0;
        self.total = None;
        self.validator = None;
        self.segments = None;
        Ok(())
    }
    pub fn new(destination: &Path) -> io::Result<Self> {
        validate_destination(destination)?;
        let part = part_path(destination);
        let file = OpenOptions::new()
            .write(true)
            .read(true)
            .create_new(true)
            .share_mode(0)
            .open(&part)?;
        Ok(Self {
            bytes: 0,
            total: None,
            validator: None,
            segments: None,
            destination: destination.to_owned(),
            part,
            file: Some(file),
        })
    }
}
fn validate_destination(destination: &Path) -> io::Result<()> {
    if !destination.is_absolute() || destination.file_name().is_none() {
        return Err(invalid("Informe um caminho absoluto para um arquivo novo."));
    }
    if destination.exists() {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "Destino já existe.",
        ));
    }
    Ok(())
}
#[derive(Default)]
pub struct TransferControl {
    pub resumable: AtomicBool,
    paused: AtomicBool,
    cancelled: AtomicBool,
    rate_limit: AtomicU64,
    rate_schedule: Mutex<Option<Instant>>,
}
impl TransferControl {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn pause(&self) {
        self.paused.store(true, Ordering::Release);
    }
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
    }
    pub fn set_rate_limit(&self, bytes_per_second: Option<u64>) {
        self.rate_limit
            .store(bytes_per_second.unwrap_or(0), Ordering::Release);
        *self.rate_schedule.lock().unwrap() = None;
    }
    fn stopped(&self) -> Option<TransferOutcome> {
        if self.cancelled.load(Ordering::Acquire) {
            Some(TransferOutcome::Cancelled)
        } else if self.paused.load(Ordering::Acquire) {
            Some(TransferOutcome::Paused)
        } else {
            None
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransferOutcome {
    Completed,
    Paused,
    Cancelled,
}

/// Run or resume a transfer. Return the state so its owner can resume or retain it.
#[cfg(test)]
pub fn run_transfer(
    url: &str,
    mut state: TransferState,
    control: Arc<TransferControl>,
    progress: impl FnMut(u64, Option<u64>),
) -> io::Result<(TransferOutcome, TransferState)> {
    let outcome = run_transfer_into(url, &mut state, control, progress)?;
    Ok((outcome, state))
}
pub fn run_transfer_into(
    url: &str,
    state: &mut TransferState,
    control: Arc<TransferControl>,
    mut progress: impl FnMut(u64, Option<u64>),
) -> io::Result<TransferOutcome> {
    if let Some(outcome) = control.stopped() {
        return Ok(outcome);
    }
    validate_destination(&state.destination)?;
    let file = state
        .file
        .as_mut()
        .ok_or_else(|| invalid("Estado sem arquivo .part proprietário."))?;
    let actual = file.metadata()?.len();
    if actual != state.bytes {
        return Err(invalid("O tamanho do .part não corresponde ao estado."));
    }
    // A pause may arrive after the last body byte but before publication.
    if state.bytes > 0 && state.total == Some(state.bytes) {
        file.sync_all()?;
        drop(state.file.take());
        fs::hard_link(&state.part, &state.destination)?;
        let _ = fs::remove_file(&state.part);
        return Ok(TransferOutcome::Completed);
    }
    if state.bytes > 0 && (state.validator.is_none() || state.total.is_none_or(|n| state.bytes > n))
    {
        return Err(invalid("Estado não retomável."));
    }
    let url = parse_url(url)?;
    unsafe {
        let session = Internet::new(WinHttpOpen(
            wide(concat!("FluxoDM/", env!("CARGO_PKG_VERSION"))).as_ptr(),
            4,
            null(),
            null(),
            0,
        ))?;
        check(WinHttpSetTimeouts(session.0, 15000, 15000, 30000, 30000))?;
        let connection = Internet::new(WinHttpConnect(session.0, url.host.as_ptr(), url.port, 0))?;
        let request = Internet::new(WinHttpOpenRequest(
            connection.0,
            wide("GET").as_ptr(),
            url.path.as_ptr(),
            null(),
            null(),
            null(),
            if url.secure { 0x00800000 } else { 0 },
        ))?;
        let mut disabled = 7u32;
        check(WinHttpSetOption(
            request.0,
            63,
            (&mut disabled as *mut u32).cast(),
            4,
        ))?;
        let headers = if state.bytes > 0 {
            format!(
                "Accept-Encoding: identity\r\nRange: bytes={}-\r\nIf-Range: {}\r\n",
                state.bytes,
                state.validator.as_ref().unwrap()
            )
        } else {
            "Accept-Encoding: identity\r\n".to_owned()
        };
        check(WinHttpSendRequest(
            request.0,
            wide(&headers).as_ptr(),
            u32::MAX,
            null_mut(),
            0,
            0,
            0,
        ))?;
        check(WinHttpReceiveResponse(request.0, null_mut()))?;
        let mut status = 0u32;
        let mut len = 4u32;
        check(WinHttpQueryHeaders(
            request.0,
            19 | 0x20000000,
            null(),
            (&mut status as *mut u32).cast(),
            &mut len,
            null_mut(),
        ))?;
        let raw_etag = header(request.0, "ETag")?;
        let response_etag = strong_etag(raw_etag.clone());
        if state.bytes > 0 {
            if status != 206 {
                return Err(io::Error::other(
                    "Servidor não honrou a retomada (esperado 206).",
                ));
            }
            let range = header(request.0, "Content-Range")?
                .ok_or_else(|| invalid("Content-Range ausente."))?;
            let parsed = parse_content_range(&range)?;
            if parsed.0 != state.bytes || Some(parsed.2) != state.total || parsed.1 != parsed.2 - 1
            {
                return Err(invalid("Content-Range não corresponde ao estado original."));
            }
            if raw_etag
                .as_ref()
                .is_some_and(|v| Some(v) != state.validator.as_ref())
            {
                return Err(invalid("ETag mudou durante a retomada."));
            }
        } else if status != 200 {
            return Err(io::Error::other(format!(
                "Resposta HTTP {status}; arquivo não salvo."
            )));
        }
        if state.bytes == 0 {
            state.total = content_length(request.0)?;
            state.validator = response_etag;
        }
        let response_len = content_length(request.0)?;
        if state.bytes > 0 && response_len.is_some_and(|n| n != state.total.unwrap() - state.bytes)
        {
            return Err(invalid("Content-Length incompatível com a retomada."));
        }
        control.resumable.store(
            state.validator.is_some()
                && state.total.is_some()
                && (status == 206
                    || header(request.0, "Accept-Ranges")?
                        .is_some_and(|v| v.eq_ignore_ascii_case("bytes"))),
            Ordering::Release,
        );
        file.seek(SeekFrom::Start(state.bytes))?;
        progress(state.bytes, state.total);
        let mut buffer = [0u8; 65536];

        loop {
            if let Some(outcome) = control.stopped() {
                file.sync_all()?;
                return Ok(outcome);
            }
            let chunk_start = Instant::now();
            let limit = control.rate_limit.load(Ordering::Acquire);
            let read_len = if limit == 0 {
                buffer.len()
            } else {
                (limit / 10).max(1).min(buffer.len() as u64) as usize
            };
            let mut read = 0u32;
            check(WinHttpReadData(
                request.0,
                buffer.as_mut_ptr().cast(),
                read_len as u32,
                &mut read,
            ))?;
            if let Some(outcome) = control.stopped() {
                file.sync_all()?;
                return Ok(outcome);
            }
            if read == 0 {
                break;
            }
            let new_bytes = state
                .bytes
                .checked_add(read as u64)
                .ok_or_else(|| invalid("Tamanho excedido."))?;
            if state.total.is_some_and(|n| new_bytes > n) {
                return Err(invalid("Resposta excede o tamanho anunciado."));
            }
            file.write_all(&buffer[..read as usize])?;
            state.bytes = new_bytes;
            progress(state.bytes, state.total);
            loop {
                if let Some(outcome) = control.stopped() {
                    file.sync_all()?;
                    return Ok(outcome);
                }
                let rate = control.rate_limit.load(Ordering::Acquire);
                if rate == 0
                    || chunk_start.elapsed() >= Duration::from_secs_f64(read as f64 / rate as f64)
                {
                    break;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
        }
        if state.total.is_some_and(|n| n != state.bytes) {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "Transferência incompleta; mantido .part.",
            ));
        }
        if let Some(outcome) = control.stopped() {
            file.sync_all()?;
            return Ok(outcome);
        }
        file.sync_all()?;
        let file = state.file.take().unwrap();
        drop(file);
        fs::hard_link(&state.part, &state.destination)?;
        let _ = fs::remove_file(&state.part);
        Ok(TransferOutcome::Completed)
    }
}
/// Split a known-length download into balanced, disjoint inclusive byte ranges.
/// Unknown-length downloads must use the original streaming transport.
pub fn plan_segments(total: u64, requested: usize) -> io::Result<Vec<(u64, u64)>> {
    if total == 0 || !(1..=20).contains(&requested) {
        return Err(invalid("Quantidade de conexoes ou tamanho invalido."));
    }
    let count = requested.min(usize::try_from(total).unwrap_or(usize::MAX));
    let base = total / count as u64;
    let extra = total % count as u64;
    let mut ranges = Vec::with_capacity(count);
    let mut start = 0u64;
    for index in 0..count {
        let size = base + u64::from((index as u64) < extra);
        let end = start + size - 1;
        ranges.push((start, end));
        start = end + 1;
    }
    debug_assert_eq!(start, total);
    Ok(ranges)
}
include!("transport_segmented.rs");
include!("transport_persistence.rs");

fn parse_content_range(s: &str) -> io::Result<(u64, u64, u64)> {
    let v = s
        .strip_prefix("bytes ")
        .ok_or_else(|| invalid("Content-Range inválido."))?;
    let (span, total) = v
        .split_once('/')
        .ok_or_else(|| invalid("Content-Range inválido."))?;
    let (start, end) = span
        .split_once('-')
        .ok_or_else(|| invalid("Content-Range inválido."))?;
    let (start, end, total) = (
        start
            .parse()
            .map_err(|_| invalid("Content-Range inválido."))?,
        end.parse()
            .map_err(|_| invalid("Content-Range inválido."))?,
        total
            .parse()
            .map_err(|_| invalid("Content-Range inválido."))?,
    );
    if end < start || end >= total {
        return Err(invalid("Content-Range inválido."));
    }
    Ok((start, end, total))
}
/// Downloads to a new .part then publishes without replacing an existing file.
/// Errors retain only the newly created .part for diagnosis; no resume yet.
#[allow(dead_code)]
pub fn download(
    url: &str,
    destination: &Path,
    mut progress: impl FnMut(u64, Option<u64>),
) -> io::Result<u64> {
    let url = parse_url(url)?;
    if !destination.is_absolute() || destination.file_name().is_none() {
        return Err(invalid("Informe um caminho absoluto para um arquivo novo."));
    }
    if destination.exists() {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "Destino já existe.",
        ));
    }
    let mut temporary = destination.as_os_str().to_os_string();
    temporary.push(".part");
    let temporary = std::path::PathBuf::from(temporary);
    unsafe {
        let session = Internet::new(WinHttpOpen(
            wide(concat!("FluxoDM/", env!("CARGO_PKG_VERSION"))).as_ptr(),
            4,
            null(),
            null(),
            0,
        ))?;
        check(WinHttpSetTimeouts(session.0, 15000, 15000, 30000, 30000))?;
        let connection = Internet::new(WinHttpConnect(session.0, url.host.as_ptr(), url.port, 0))?;
        let request = Internet::new(WinHttpOpenRequest(
            connection.0,
            wide("GET").as_ptr(),
            url.path.as_ptr(),
            null(),
            null(),
            null(),
            if url.secure { 0x00800000 } else { 0 },
        ))?;
        // No cookies, automatic authentication or redirects in this first transport.
        let mut disabled = 7u32;
        check(WinHttpSetOption(
            request.0,
            63,
            (&mut disabled as *mut u32).cast(),
            4,
        ))?;
        check(WinHttpSendRequest(
            request.0,
            wide("Accept-Encoding: identity\r\n").as_ptr(),
            u32::MAX,
            null_mut(),
            0,
            0,
            0,
        ))?;
        check(WinHttpReceiveResponse(request.0, null_mut()))?;
        let mut status = 0u32;
        let mut len = 4u32;
        check(WinHttpQueryHeaders(
            request.0,
            19 | 0x20000000,
            null(),
            (&mut status as *mut u32).cast(),
            &mut len,
            null_mut(),
        ))?;
        if status != 200 {
            return Err(io::Error::other(format!(
                "Resposta HTTP {status}; arquivo não salvo."
            )));
        }
        let total = content_length(request.0)?;
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)?;
        let mut buffer = [0u8; 65536];
        let mut bytes = 0u64;
        progress(0, total);
        loop {
            let mut read = 0u32;
            check(WinHttpReadData(
                request.0,
                buffer.as_mut_ptr().cast(),
                buffer.len() as u32,
                &mut read,
            ))?;
            if read == 0 {
                break;
            }
            bytes = bytes
                .checked_add(read as u64)
                .ok_or_else(|| invalid("Tamanho excedido."))?;
            if total.is_some_and(|n| bytes > n) {
                return Err(invalid("Resposta excede o tamanho anunciado."));
            }
            file.write_all(&buffer[..read as usize])?;
            progress(bytes, total);
        }
        if total.is_some_and(|n| n != bytes) {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "Transferência incompleta; mantido .part.",
            ));
        }
        file.sync_all()?;
        drop(file);
        // Same-directory hard link atomically refuses an existing destination.
        // Unsupported filesystems retain .part and report an error.
        fs::hard_link(&temporary, destination)?;
        fs::remove_file(&temporary)?;
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::Read,
        net::TcpListener,
        sync::atomic::{AtomicU64, Ordering},
    };
    static ID: AtomicU64 = AtomicU64::new(0);
    fn output() -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "fluxodm-test-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            ID.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&dir).unwrap();
        dir.join("result.bin")
    }
    fn serve(response: &'static [u8]) -> (String, std::thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/fixture", listener.local_addr().unwrap());
        let thread = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(std::time::Duration::from_secs(5)))
                .unwrap();
            let mut buf = [0u8; 4096];
            let _ = stream.read(&mut buf).unwrap();
            stream.write_all(response).unwrap();
        });
        (url, thread)
    }
    fn serve_checked(response: &'static [u8]) -> (String, std::thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/fixture", listener.local_addr().unwrap());
        let thread = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut request = [0u8; 4096];
            let n = stream.read(&mut request).unwrap();
            let text = String::from_utf8_lossy(&request[..n]).into_owned();
            stream.write_all(response).unwrap();
            text
        });
        (url, thread)
    }
    fn resumable(dest: &Path) -> TransferState {
        let mut state = TransferState::new(dest).unwrap();
        let file = state.file.as_mut().unwrap();
        file.write_all(b"hello").unwrap();
        state.bytes = 5;
        state.total = Some(10);
        state.validator = Some("\"v1\"".to_owned());
        state
    }
    #[test]
    fn completed_body_can_publish_after_pause() {
        let dest = output();
        let mut state = resumable(&dest);
        state.total = Some(state.bytes);
        let outcome = run_transfer_into(
            "http://127.0.0.1:1/not-contacted",
            &mut state,
            Arc::new(TransferControl::new()),
            |_, _| {},
        )
        .unwrap();
        assert_eq!(outcome, TransferOutcome::Completed);
        assert_eq!(fs::read(dest).unwrap(), b"hello");
    }
    #[test]
    fn rejects_credentials_and_non_http() {
        assert!(parse_url("https://user:secret@example.com/file").is_err());
        assert!(parse_url("file:///C:/test").is_err());
        assert!(parse_url("https://example.com/\r\nInjected:yes").is_err());
        let u = parse_url("https://example.com/file?q=1#fragment").unwrap();
        assert!(u.secure);
        assert_eq!(u.port, 443);
        assert_eq!(
            String::from_utf16_lossy(&u.path[..u.path.len() - 1]),
            "/file?q=1"
        );
    }
    #[test]
    fn segment_planner_covers_all_bytes_without_overlap() {
        for total in [1, 2, 3, 7, 20, 21, 1_048_577, u64::MAX] {
            for count in 1..=20 {
                let ranges = plan_segments(total, count).unwrap();
                assert_eq!(ranges.len(), (count as u64).min(total) as usize);
                assert_eq!(ranges.first().unwrap().0, 0);
                assert_eq!(ranges.last().unwrap().1, total - 1);
                for (i, &(start, end)) in ranges.iter().enumerate() {
                    assert!(start <= end);
                    if i > 0 {
                        assert_eq!(ranges[i - 1].1.checked_add(1), Some(start));
                    }
                }
            }
        }
        assert!(plan_segments(0, 8).is_err());
        assert!(plan_segments(42, 0).is_err());
        assert!(plan_segments(42, 21).is_err());
    }
    #[test]
    fn saves_exact_body_and_reports_progress() {
        let (url, thread) =
            serve(b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\nConnection: close\r\n\r\nhello");
        let dest = output();
        let mut seen = Vec::new();
        assert_eq!(download(&url, &dest, |b, t| seen.push((b, t))).unwrap(), 5);
        thread.join().unwrap();
        assert_eq!(fs::read(&dest).unwrap(), b"hello");
        assert_eq!(seen.last(), Some(&(5, Some(5))));
        assert!(!dest.with_extension("bin.part").exists());
        fs::remove_file(&dest).unwrap();
        fs::remove_dir(dest.parent().unwrap()).unwrap();
    }
    #[test]
    fn http_error_creates_no_file() {
        let (url, thread) =
            serve(b"HTTP/1.1 404 Not Found\r\nContent-Length: 3\r\nConnection: close\r\n\r\nbad");
        let dest = output();
        assert!(download(&url, &dest, |_, _| {}).is_err());
        thread.join().unwrap();
        assert!(!dest.exists());
        assert!(!dest.with_extension("bin.part").exists());
        fs::remove_dir(dest.parent().unwrap()).unwrap();
    }
    #[test]
    fn short_body_is_not_published() {
        let (url, thread) =
            serve(b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\nConnection: close\r\n\r\nshort");
        let dest = output();
        assert!(download(&url, &dest, |_, _| {}).is_err());
        thread.join().unwrap();
        assert!(!dest.exists());
        fs::remove_file(dest.with_extension("bin.part")).unwrap();
        fs::remove_dir(dest.parent().unwrap()).unwrap();
    }
    #[test]
    fn existing_destination_is_never_replaced() {
        let dest = output();
        fs::write(&dest, b"keep").unwrap();
        assert!(download("http://127.0.0.1:1/file", &dest, |_, _| {}).is_err());
        assert_eq!(fs::read(&dest).unwrap(), b"keep");
        fs::remove_file(&dest).unwrap();
        fs::remove_dir(dest.parent().unwrap()).unwrap();
    }
    #[test]
    fn resume_sends_range_and_appends_matching_response() {
        let (url, thread) = serve_checked(b"HTTP/1.1 206 Partial Content\r\nContent-Length: 5\r\nContent-Range: bytes 5-9/10\r\nETag: \"v1\"\r\nConnection: close\r\n\r\nworld");
        let dest = output();
        let state = resumable(&dest);
        let (outcome, _) =
            run_transfer(&url, state, Arc::new(TransferControl::new()), |_, _| {}).unwrap();
        let request = thread.join().unwrap();
        assert!(request.contains("Range: bytes=5-"));
        assert!(request.contains("If-Range: \"v1\""));
        assert_eq!(outcome, TransferOutcome::Completed);
        assert_eq!(fs::read(&dest).unwrap(), b"helloworld");
        fs::remove_file(&dest).unwrap();
        fs::remove_dir(dest.parent().unwrap()).unwrap();
    }
    #[test]
    fn ignored_range_does_not_change_prefix() {
        let (url, thread) = serve_checked(
            b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\nConnection: close\r\n\r\nother",
        );
        let dest = output();
        let state = resumable(&dest);
        let part = part_path(&dest);
        assert!(run_transfer(&url, state, Arc::new(TransferControl::new()), |_, _| {}).is_err());
        thread.join().unwrap();
        assert_eq!(fs::read(&part).unwrap(), b"hello");
        fs::remove_file(part).unwrap();
        fs::remove_dir(dest.parent().unwrap()).unwrap();
    }
    #[test]
    fn changed_validator_does_not_change_prefix() {
        let (url, thread) = serve_checked(b"HTTP/1.1 206 Partial Content\r\nContent-Length: 5\r\nContent-Range: bytes 5-9/10\r\nETag: \"v2\"\r\nConnection: close\r\n\r\nworld");
        let dest = output();
        let state = resumable(&dest);
        let part = part_path(&dest);
        assert!(run_transfer(&url, state, Arc::new(TransferControl::new()), |_, _| {}).is_err());
        thread.join().unwrap();
        assert_eq!(fs::read(&part).unwrap(), b"hello");
        fs::remove_file(part).unwrap();
        fs::remove_dir(dest.parent().unwrap()).unwrap();
    }
    #[test]
    fn cancellation_retains_part() {
        let url = "http://127.0.0.1:1/not-contacted";
        let dest = output();
        let state = TransferState::new(&dest).unwrap();
        let part = part_path(&dest);
        let control = Arc::new(TransferControl::new());
        control.cancel();
        let (outcome, _) = run_transfer(url, state, control, |_, _| {}).unwrap();
        assert_eq!(outcome, TransferOutcome::Cancelled);
        assert!(fs::read(&part).unwrap().is_empty());
        fs::remove_file(part).unwrap();
        fs::remove_dir(dest.parent().unwrap()).unwrap();
    }
    #[test]
    fn short_body_is_retained_without_publication() {
        let (url, thread) = serve_checked(b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\nETag: \"v1\"\r\nConnection: close\r\n\r\nshort");
        let dest = output();
        let part = part_path(&dest);
        assert!(run_transfer(
            &url,
            TransferState::new(&dest).unwrap(),
            Arc::new(TransferControl::new()),
            |_, _| {}
        )
        .is_err());
        thread.join().unwrap();
        assert_eq!(fs::read(&part).unwrap(), b"short");
        assert!(!dest.exists());
        fs::remove_file(part).unwrap();
        fs::remove_dir(dest.parent().unwrap()).unwrap();
    }
    #[test]
    fn new_state_never_overwrites_existing_part() {
        let dest = output();
        let part = part_path(&dest);
        fs::write(&part, b"keep").unwrap();
        assert!(TransferState::new(&dest).is_err());
        assert_eq!(fs::read(&part).unwrap(), b"keep");
        fs::remove_file(part).unwrap();
        fs::remove_dir(dest.parent().unwrap()).unwrap();
    }
}

#[cfg(test)]
mod cancel_cleanup_tests {
    use super::*;
    #[test]
    fn discards_owned_partial_but_preserves_final_file() {
        let dir = std::env::temp_dir().join(format!(
            "fluxodm-cancel-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        let dest = dir.join("file.exe");
        let mut state = TransferState::new(&dest).unwrap();
        state.file.as_mut().unwrap().write_all(b"partial").unwrap();
        fs::write(&dest, b"external file").unwrap();
        state.discard_partial().unwrap();
        assert!(!part_path(&dest).exists());
        assert_eq!(fs::read(&dest).unwrap(), b"external file");
        state.discard_partial().unwrap();
        fs::remove_dir_all(dir).unwrap();
    }
}

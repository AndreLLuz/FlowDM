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
// Only transport failures are retryable; HTTP/validator and filesystem errors are not.
pub(crate) fn transient_network_error(error: &io::Error) -> bool {
    error.kind() == io::ErrorKind::UnexpectedEof
        || matches!(error.raw_os_error(), Some(12002 | 12029 | 12030))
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

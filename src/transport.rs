//! WinHTTP transport using OS certificate validation. No insecure fallback.
use std::{
    ffi::c_void,
    fs::{self, File, OpenOptions},
    io::{self, Read, Seek, SeekFrom, Write},
    mem::{size_of, zeroed},
    os::windows::{
        ffi::OsStrExt,
        fs::{FileExt, FileTimesExt, OpenOptionsExt},
    },
    path::{Path, PathBuf},
    ptr::{null, null_mut},
    sync::{
        atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};
type Handle = *mut c_void;
#[link(name = "kernel32")]
unsafe extern "system" {
    fn MoveFileW(existing: *const u16, new_name: *const u16) -> i32;
}
pub const HTTP_CONNECTION_CHOICES: [u8; 6] = [1, 2, 4, 8, 16, 32];
pub fn normalize_http_connection_choice(value: u8) -> Option<u8> {
    if HTTP_CONNECTION_CHOICES.contains(&value) {
        return Some(value);
    }
    if (1..=20).contains(&value) {
        return HTTP_CONNECTION_CHOICES
            .iter()
            .copied()
            .filter(|&choice| choice <= value)
            .max();
    }
    None
}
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
// RFC 9110 permits a Last-Modified date as a strong validator when the
// client has a Date at least 60 seconds later and no entity tag exists.
fn strong_modified_date(last_modified: Option<String>, date: Option<String>) -> Option<String> {
    let modified = httpdate::parse_http_date(last_modified.as_deref()?).ok()?;
    let response_date = httpdate::parse_http_date(date.as_deref()?).ok()?;
    let age = response_date.duration_since(modified).ok()?;
    (age.as_secs() >= 60).then(|| httpdate::fmt_http_date(modified))
}
fn google_range_url(url: &str) -> bool {
    url::Url::parse(url).is_ok_and(|parsed| {
        parsed.scheme() == "https"
            && matches!(
                parsed.host_str(),
                Some(
                    "drive.usercontent.google.com"
                        | "takeout-download-drive.usercontent.google.com"
                )
            )
    })
}
const GOOGLE_ZIP_TAG_PREFIX: &str = "google-zip-tag:";
fn google_archive_url(url: &str) -> bool {
    url::Url::parse(url).is_ok_and(|parsed| {
        parsed.scheme() == "https"
            && parsed.host_str() == Some("takeout-download-drive.usercontent.google.com")
            && parsed.port_or_known_default() == Some(443)
            && parsed.username().is_empty()
            && parsed.password().is_none()
            && parsed.query().is_some_and(|query| !query.is_empty())
            && parsed.path().starts_with("/download/")
            && parsed.path().to_ascii_lowercase().ends_with(".zip")
    })
}
fn google_zip_tag(url: &str, etag: &str) -> Option<String> {
    if !google_archive_url(url)
        || etag.is_empty()
        || etag.len() > 4096
        || !etag.bytes().all(|b| (0x21..=0x7e).contains(&b))
    {
        return None;
    }
    let digest = ring::digest::digest(&ring::digest::SHA256, etag.as_bytes());
    let hex: String = digest.as_ref().iter().map(|b| format!("{b:02x}")).collect();
    Some(format!("{GOOGLE_ZIP_TAG_PREFIX}{hex}"))
}
fn is_google_zip_tag(value: &str) -> bool {
    value
        .strip_prefix(GOOGLE_ZIP_TAG_PREFIX)
        .is_some_and(|hash| hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()))
}
fn append_if_range(headers: &mut String, validator: &str) {
    // An opaque/weak Google archive tag is only a consistency check.
    // RFC 9110 prohibits using an ETag that is weak in If-Range.
    if !is_google_zip_tag(validator) {
        headers.push_str(&format!("If-Range: {validator}\r\n"));
    }
}
fn validate_google_zip(mut file: impl Read + Seek) -> io::Result<()> {
    file.seek(SeekFrom::Start(0))?;
    let mut archive = zip::ZipArchive::new(file)
        .map_err(|_| invalid("Arquivo ZIP do Google inválido; parcial preservado."))?;
    let mut buffer = [0u8; 65536];
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|_| invalid("Entrada ZIP do Google inválida; parcial preservado."))?;
        let expected_size = entry.size();
        let expected_crc = entry.crc32();
        let mut crc = crc32fast::Hasher::new();
        let mut size = 0u64;
        loop {
            let count = entry.read(&mut buffer)?;
            if count == 0 {
                break;
            }
            size = size
                .checked_add(count as u64)
                .ok_or_else(|| invalid("Tamanho ZIP excedido."))?;
            if size > expected_size {
                return Err(invalid("Tamanho ZIP divergente."));
            }
            crc.update(&buffer[..count]);
        }
        if size != expected_size || crc.finalize() != expected_crc {
            return Err(invalid(
                "CRC ou tamanho ZIP divergente; parcial preservado.",
            ));
        }
    }
    Ok(())
}
fn verify_google_archive_before_publish(
    file: &mut File,
    validator: Option<&str>,
) -> io::Result<()> {
    if validator.is_some_and(is_google_zip_tag) {
        validate_google_zip(file)?;
    }
    Ok(())
}
fn valid_resume_validator(url: &str, value: Option<&str>) -> bool {
    value.is_some_and(|value| {
        strong_etag(Some(value.to_owned())).is_some()
            || (google_archive_url(url) && is_google_zip_tag(value))
            || (google_range_url(url)
                && httpdate::parse_http_date(value)
                    .is_ok_and(|date| httpdate::fmt_http_date(date) == value))
    })
}

// Entity tags are scoped to a resource, not globally unique. A refreshed
// signed URL may change its query, but never silently switch origin or path.
pub fn same_resume_resource(original: &str, candidate: &str) -> bool {
    if parse_url(original).is_err() || parse_url(candidate).is_err() {
        return false;
    }
    let (Ok(original), Ok(candidate)) = (url::Url::parse(original), url::Url::parse(candidate))
    else {
        return false;
    };
    original.origin() == candidate.origin() && original.path() == candidate.path()
}
unsafe fn response_validator(request: Handle, url: &str) -> io::Result<Option<String>> {
    let etag = header(request, "ETag")?;
    if let Some(etag) = etag {
        return Ok(strong_etag(Some(etag.clone())).or_else(|| google_zip_tag(url, &etag)));
    }
    if !google_range_url(url) {
        return Ok(None);
    }
    Ok(strong_modified_date(
        header(request, "Last-Modified")?,
        header(request, "Date")?,
    ))
}
#[cfg(test)]
#[test]
fn google_resume_requires_strong_date_or_etag() {
    let url = "https://takeout-download-drive.usercontent.google.com/download/archive.zip";
    let modified = "Wed, 21 Oct 2015 07:28:00 GMT";
    let date = "Wed, 21 Oct 2015 07:29:00 GMT";
    assert_eq!(
        strong_modified_date(Some(modified.into()), Some(date.into())).as_deref(),
        Some(modified)
    );
    assert!(strong_modified_date(
        Some(modified.into()),
        Some("Wed, 21 Oct 2015 07:28:59 GMT".into())
    )
    .is_none());
    assert!(strong_modified_date(Some(modified.into()), None).is_none());
    assert!(valid_resume_validator(url, Some(modified)));
    assert!(!valid_resume_validator(
        "https://example.org/archive.zip",
        Some(modified)
    ));
    assert!(!valid_resume_validator(url, Some("W/\"weak\"")));
    assert!(valid_resume_validator(url, Some("\"strong\"")));
}
#[cfg(test)]
#[test]
fn google_zip_weak_tag_is_scoped_and_never_sent_as_if_range() {
    let url = "https://takeout-download-drive.usercontent.google.com/download/archive.zip?token=synthetic";
    let tag = google_zip_tag(url, "W/\"archive\"").unwrap();
    assert!(valid_resume_validator(url, Some(&tag)));
    assert_ne!(tag, google_zip_tag(url, "W/\"changed\"").unwrap());
    assert!(google_zip_tag(
        "https://example.org/archive.zip?token=synthetic",
        "W/\"archive\""
    )
    .is_none());
    assert!(!valid_resume_validator(
        "https://example.org/archive.zip",
        Some(&tag)
    ));
    assert!(google_zip_tag(
        "https://takeout-download-drive.usercontent.google.com/download/archive.zip",
        "W/\"archive\""
    )
    .is_none());
    assert!(google_zip_tag(url, "bad\r\nvalue").is_none());
    let mut headers = String::from("Range: bytes=0-65535\r\n");
    append_if_range(&mut headers, &tag);
    assert_eq!(headers, "Range: bytes=0-65535\r\n");
}
#[cfg(test)]
#[test]
fn google_zip_integrity_rejects_corrupt_entry() {
    let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    writer
        .start_file(
            "fixture.txt",
            zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored),
        )
        .unwrap();
    writer.write_all(b"fixture-payload").unwrap();
    let mut data = writer.finish().unwrap().into_inner();
    assert!(validate_google_zip(std::io::Cursor::new(&data)).is_ok());
    let offset = data
        .windows(b"fixture-payload".len())
        .position(|window| window == b"fixture-payload")
        .unwrap();
    data[offset] ^= 0x01;
    assert!(validate_google_zip(std::io::Cursor::new(&data)).is_err());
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
    load_recovery(destination)
        .map(|descriptor| descriptor.part_path)
        .unwrap_or_else(|_| part_path(destination))
}
pub fn temporary_part_path_public(destination: &Path, temporary_directory: &Path) -> PathBuf {
    temporary_part_path(destination, temporary_directory)
}
fn part_path(destination: &Path) -> PathBuf {
    let mut p = destination.as_os_str().to_os_string();
    p.push(".part");
    PathBuf::from(p)
}
fn temporary_part_path(destination: &Path, temporary_directory: &Path) -> PathBuf {
    let digest = ring::digest::digest(
        &ring::digest::SHA256,
        destination.to_string_lossy().as_bytes(),
    );
    let suffix: String = digest
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    temporary_directory.join(format!("flowdm-{suffix}.part"))
}

// Redirects are opt-in. Cross-origin redirects are accepted only from HTTPS
// to HTTPS; an HTTP -> HTTPS upgrade is also allowed for the same host and
// default ports. Sensitive request headers are dropped across origins. A
// redirected representation must not reuse validators or partial ranges.
const MAX_TRANSFER_REDIRECTS: usize = 5;
struct GetResponse {
    request: Internet,
    _connection: Internet,
    _session: Internet,
    status: u32,
    redirected: bool,
}
fn transfer_redirect_target(base: &url::Url, location: &str) -> io::Result<url::Url> {
    if location.is_empty()
        || location.len() > 32768
        || location.chars().any(|c| c.is_control())
        || location.contains('\\')
    {
        return Err(invalid("Location invalido."));
    }
    let mut target = base
        .join(location)
        .map_err(|_| invalid("Location invalido."))?;
    let same_origin = target.origin() == base.origin();
    let upgrade = base.scheme() == "http"
        && target.scheme() == "https"
        && base.host_str() == target.host_str()
        && base.port_or_known_default() == Some(80)
        && target.port_or_known_default() == Some(443);
    let secure_cross_origin = base.scheme() == "https" && target.scheme() == "https";
    if !matches!(target.scheme(), "http" | "https")
        || target.host_str().is_none()
        || !target.username().is_empty()
        || target.password().is_some()
        || (!same_origin && !upgrade && !secure_cross_origin)
    {
        return Err(invalid(
            "Redirecionamento para outra origem ou protocolo recusado. Use o link final.",
        ));
    }
    target.set_fragment(None);
    if target.as_str().len() > 32768 {
        return Err(invalid("URL de redirecionamento muito longa."));
    }
    Ok(target)
}

fn strip_sensitive_redirect_headers(headers: &str) -> String {
    headers
        .lines()
        .filter(|line| {
            let Some((name, _)) = line.split_once(':') else {
                return true;
            };
            !name.trim().eq_ignore_ascii_case("Authorization")
                && !name.trim().eq_ignore_ascii_case("Proxy-Authorization")
                && !name.trim().eq_ignore_ascii_case("Cookie")
                && !name.trim().eq_ignore_ascii_case("Referer")
        })
        .map(|line| format!("{line}\r\n"))
        .collect()
}

#[path = "http_base64.rs"]
mod http_base64;
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct DownloadProxy {
    pub mode: u8,
    pub host: String,
    pub port: String,
    pub username: String,
    pub password: String,
    pub http: bool,
    pub https: bool,
    pub bypass: String,
}
impl DownloadProxy {
    pub fn validate(&self) -> io::Result<()> {
        if self.mode > 2
            || self.username.chars().any(char::is_control)
            || self.password.chars().any(char::is_control)
            || self.username.contains(':')
            || (self.username.is_empty() && !self.password.is_empty())
        {
            return Err(invalid("Configuração de proxy inválida."));
        }
        if self.mode == 2
            && (self.port.parse::<u16>().ok().filter(|p| *p > 0).is_none()
                || url::Host::parse(&self.host).is_err()
                || self
                    .host
                    .chars()
                    .any(|c| c.is_whitespace() || "/@?#;\\".contains(c))
                || (!self.http && !self.https))
        {
            return Err(invalid(
                "Informe host, porta e protocolo HTTP/HTTPS válidos para o proxy.",
            ));
        }
        Ok(())
    }
    fn route(&self, target: &url::Url) -> (u32, Option<String>) {
        if self.mode == 1 {
            return (4, None);
        }
        let bypass = self.bypass.split_whitespace().any(|prefix| {
            let prefix = prefix.to_ascii_lowercase();
            target
                .host_str()
                .is_some_and(|host| host.to_ascii_lowercase().starts_with(&prefix))
                || target.as_str().to_ascii_lowercase().starts_with(&prefix)
        });
        if self.mode == 2
            && !bypass
            && (if target.scheme() == "https" {
                self.https
            } else {
                self.http
            })
        {
            (3, Some(format!("{}:{}", self.host, self.port)))
        } else {
            (1, None)
        }
    }
}

#[derive(Clone, Default)]
pub struct HttpRequestOptions {
    pub reference: String,
    pub username: String,
    pub password: Option<String>,
    /// Session-only, allow-listed headers copied from an authenticated browser request.
    pub browser_headers: String,
    pub proxy: DownloadProxy,
    pub site_credentials: Vec<(String, String, String)>,
}
pub fn site_credential_prefix(value: &str) -> Option<url::Url> {
    let parsed = url::Url::parse(value.trim()).ok()?;
    if !matches!(parsed.scheme(), "https" | "http")
        || parsed.host_str().is_none()
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.query().is_some()
        || parsed.fragment().is_some()
    {
        return None;
    }
    if parsed.scheme() == "http" && !loopback_url(&parsed) {
        return None;
    }
    Some(parsed)
}
fn loopback_url(target: &url::Url) -> bool {
    match target.host() {
        Some(url::Host::Ipv4(ip)) => ip.is_loopback(),
        Some(url::Host::Ipv6(ip)) => ip.is_loopback(),
        _ => false,
    }
}
pub fn site_credentials_for_url<'a>(
    entries: &'a [(String, String, String)],
    target: &url::Url,
) -> Option<(&'a str, &'a str)> {
    entries
        .iter()
        .filter_map(|(prefix, user, password)| {
            let prefix = site_credential_prefix(prefix)?;
            let tail = target.path().strip_prefix(prefix.path())?;
            let path_ok = prefix.path().ends_with('/') || tail.is_empty() || tail.starts_with('/');
            (prefix.origin() == target.origin() && path_ok).then_some((
                prefix.path().len(),
                user.as_str(),
                password.as_str(),
            ))
        })
        .max_by_key(|(length, _, _)| *length)
        .map(|(_, user, password)| (user, password))
}
impl HttpRequestOptions {
    pub fn validate(&self, original: &str) -> io::Result<()> {
        self.proxy.validate()?;
        if !self.reference.is_empty()
            && (self.reference.len() > 32768
                || self.reference.chars().any(char::is_control)
                || !url::Url::parse(&self.reference).is_ok_and(|u| {
                    matches!(u.scheme(), "http" | "https")
                        && u.host_str().is_some()
                        && u.username().is_empty()
                        && u.password().is_none()
                }))
        {
            return Err(invalid("Informe uma referência HTTP ou HTTPS válida."));
        }
        if self.username.len() > 1024
            || self.username.contains(':')
            || self.username.chars().any(char::is_control)
            || self
                .password
                .as_ref()
                .is_some_and(|p| p.len() > 4096 || p.chars().any(char::is_control))
        {
            return Err(invalid("Usuário ou senha inválidos."));
        }
        if !self.username.is_empty() && !original.starts_with("https://") {
            return Err(invalid("A autenticação por usuário e senha exige HTTPS."));
        }
        if !self.username.is_empty() && self.password.as_ref().is_none_or(|p| p.is_empty()) {
            return Err(invalid(
                "Informe novamente a senha nas propriedades do arquivo.",
            ));
        }
        if self.username.is_empty() && self.password.as_ref().is_some_and(|p| !p.is_empty()) {
            return Err(invalid("Informe o usuário para utilizar uma senha."));
        }
        if original.starts_with("http://")
            && !self.reference.is_empty()
            && url::Url::parse(&self.reference).is_ok_and(|u| u.scheme() == "https")
        {
            return Err(invalid(
                "Uma referência HTTPS não pode ser enviada a um download HTTP.",
            ));
        }
        Ok(())
    }
    fn request_headers(&self, original: &str, headers: &str) -> io::Result<String> {
        self.validate(original)?;
        let mut headers = headers.to_owned();
        if !self.reference.is_empty() {
            let mut reference =
                url::Url::parse(&self.reference).map_err(|_| invalid("Referência inválida."))?;
            reference.set_fragment(None);
            // Avoid sending a secure page URL over unencrypted HTTP.
            if original.starts_with("https://") || reference.scheme() == "http" {
                headers.push_str(&format!("Referer: {}\r\n", reference.as_str()));
            }
        }
        if !self.username.is_empty() {
            let plain = format!(
                "{}:{}",
                self.username,
                self.password.as_deref().unwrap_or_default()
            );
            headers.push_str(&format!(
                "Authorization: Basic {}\r\n",
                http_base64::base64_encode(plain.as_bytes())
            ));
        }
        if !self.browser_headers.is_empty() {
            let target = url::Url::parse(original).map_err(|_| invalid("URL inválida."))?;
            if target.scheme() == "https"
                && matches!(
                    target.host_str(),
                    Some(
                        "drive.usercontent.google.com"
                            | "takeout-download-drive.usercontent.google.com"
                    )
                )
            {
                headers.push_str(&self.browser_headers);
            }
        }
        Ok(headers)
    }
}
// Diagnostic for the two Drive download hosts. Never record URLs, raw ETags,
// cookies, request headers containing values, or response bodies.
fn trace_google_range(url: &str, request: Handle, status: u32, sent: &str) {
    if !google_range_url(url) {
        return;
    }
    let get = |name| unsafe { header(request, name).ok().flatten() };
    let etag = get("ETag");
    let modified = get("Last-Modified");
    let date = get("Date");
    let range = sent
        .lines()
        .find_map(|line| line.strip_prefix("Range: "))
        .unwrap_or("none");
    let range = if range == "none"
        || range
            .strip_prefix("bytes=")
            .is_some_and(|value| value.bytes().all(|b| b.is_ascii_digit() || b == b'-'))
    {
        range
    } else {
        "other"
    };
    let content_range = get("Content-Range").and_then(|v| parse_content_range(&v).ok());
    let accept_ranges = get("Accept-Ranges").map(|v| {
        if v.eq_ignore_ascii_case("bytes") {
            "bytes"
        } else if v.eq_ignore_ascii_case("none") {
            "none"
        } else {
            "other"
        }
    });
    let etag_kind = if etag.is_none() {
        "absent"
    } else if strong_etag(etag.clone()).is_some() {
        "strong"
    } else if etag.as_deref().is_some_and(|tag| tag.starts_with("W/")) {
        "weak"
    } else {
        "nonstandard"
    };
    let modified_kind = if modified.is_none() {
        "absent"
    } else if strong_modified_date(modified.clone(), date.clone()).is_some() {
        "strong-date"
    } else {
        "unverified-date"
    };
    let length = unsafe { content_length(request).ok().flatten() };
    let identity = identity_encoding(request).unwrap_or(false);
    let has_cookie = sent.lines().any(|line| line.starts_with("Cookie:"));
    let has_if_range = sent.lines().any(|line| line.starts_with("If-Range:"));
    let archive_scope = google_archive_url(url);
    let msg = format!("status={status} request_range={range} cookie={has_cookie} if_range={has_if_range} content_length={length:?} content_range={content_range:?} accept_ranges={accept_ranges:?} etag={etag_kind} last_modified={modified_kind} identity={identity} google_zip_scope={archive_scope}");
    if let Ok(mut file) = OpenOptions::new()
        .create(true)
        .append(true)
        .open(std::env::temp_dir().join("flowdm-google-range.log"))
    {
        if file
            .metadata()
            .is_ok_and(|metadata| metadata.len() < 131_072)
        {
            let _ = writeln!(file, "{msg}");
        }
    }
}
fn open_get(
    original: &str,
    headers: &str,
    allow_redirect: bool,
    options: &HttpRequestOptions,
    stopped: impl Fn() -> bool,
) -> io::Result<GetResponse> {
    let mut headers = options.request_headers(original, headers)?;
    let mut current = url::Url::parse(original).map_err(|_| invalid("URL invalida."))?;
    let original_origin = current.origin();
    current.set_fragment(None);
    let mut wire_url = original.to_owned();
    let mut seen = std::collections::HashSet::new();
    seen.insert(current.as_str().to_owned());
    let mut redirected = false;
    for hop in 0..=MAX_TRANSFER_REDIRECTS {
        if stopped() {
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "Transferencia interrompida.",
            ));
        }
        let parsed = parse_url(&wire_url)?;
        let browser_agent = headers.lines().find_map(|line| {
            let (name, value) = line.split_once(':')?;
            name.eq_ignore_ascii_case("User-Agent")
                .then(|| value.trim())
        });
        let user_agent =
            wide(browser_agent.unwrap_or(concat!("FlowDM/", env!("CARGO_PKG_VERSION"))));
        // WinHTTP supplies its own User-Agent from the session. Avoid a duplicate.
        let mut wire_headers: String = headers
            .lines()
            .filter(|line| {
                !line
                    .split_once(':')
                    .is_some_and(|(name, _)| name.eq_ignore_ascii_case("User-Agent"))
            })
            .map(|line| format!("{line}\r\n"))
            .collect();
        let (access, proxy) = options.proxy.route(&current);
        // Resolve credentials for each request, including redirects, without
        // modifying the task history or carrying a credential to another origin.
        if current.origin() == original_origin
            && options.username.is_empty()
            && (current.scheme() == "https" || (loopback_url(&current) && access == 1))
            && !headers.lines().any(|line| {
                line.split_once(':')
                    .is_some_and(|(name, _)| name.eq_ignore_ascii_case("Authorization"))
            })
        {
            if let Some((user, password)) =
                site_credentials_for_url(&options.site_credentials, &current)
            {
                let plain = format!("{user}:{password}");
                wire_headers.push_str(&format!(
                    "Authorization: Basic {}\r\n",
                    http_base64::base64_encode(plain.as_bytes())
                ));
            }
        }
        let proxy_name = proxy.as_deref().map(wide);
        let response = unsafe {
            let session = Internet::new(WinHttpOpen(
                user_agent.as_ptr(),
                access,
                proxy_name.as_ref().map_or(null(), |name| name.as_ptr()),
                null(),
                0,
            ))?;
            check(WinHttpSetTimeouts(session.0, 15000, 15000, 30000, 30000))?;
            let connection = Internet::new(WinHttpConnect(
                session.0,
                parsed.host.as_ptr(),
                parsed.port,
                0,
            ))?;
            let request = Internet::new(WinHttpOpenRequest(
                connection.0,
                wide("GET").as_ptr(),
                parsed.path.as_ptr(),
                null(),
                null(),
                null(),
                if parsed.secure { 0x00800000 } else { 0 },
            ))?;
            // Automatic redirects, cookies and implicit authentication remain disabled.
            let explicit_auth = proxy.is_some() && !options.proxy.username.is_empty();
            let mut disabled = if explicit_auth { 3u32 } else { 7u32 };
            if explicit_auth {
                let mut policy = 2u32;
                check(WinHttpSetOption(
                    request.0,
                    77,
                    (&mut policy as *mut u32).cast(),
                    4,
                ))?;
                for (option, value) in [
                    (0x1002, &options.proxy.username),
                    (0x1003, &options.proxy.password),
                ] {
                    let value = wide(value);
                    check(WinHttpSetOption(
                        request.0,
                        option,
                        value.as_ptr() as Handle,
                        (value.len() - 1) as u32,
                    ))?;
                }
            }
            check(WinHttpSetOption(
                request.0,
                63,
                (&mut disabled as *mut u32).cast(),
                4,
            ))?;
            check(WinHttpSendRequest(
                request.0,
                wide(&wire_headers).as_ptr(),
                u32::MAX,
                null_mut(),
                0,
                0,
                0,
            ))?;
            check(WinHttpReceiveResponse(request.0, null_mut()))?;
            let status = range_status(request.0)?;
            trace_google_range(current.as_str(), request.0, status, &headers);
            GetResponse {
                request,
                _connection: connection,
                _session: session,
                status,
                redirected,
            }
        };
        if !matches!(response.status, 301 | 302 | 303 | 307 | 308) {
            return Ok(response);
        }
        if !allow_redirect || hop == MAX_TRANSFER_REDIRECTS {
            return Err(invalid(
                "Redirecionamento nao permitido neste estado ou limite atingido.",
            ));
        }
        let location = unsafe { header(response.request.0, "Location")? }
            .ok_or_else(|| invalid("Redirecionamento sem Location."))?;
        let target = transfer_redirect_target(&current, &location)?;
        if !seen.insert(target.as_str().to_owned()) {
            return Err(invalid("Ciclo de redirecionamento."));
        }
        if target.origin() != current.origin() {
            headers = strip_sensitive_redirect_headers(&headers);
        }
        wire_url = target.as_str().to_owned();
        current = target;
        redirected = true;
        // Response is dropped without reading or writing its body.
    }
    Err(invalid("Limite de redirecionamentos atingido."))
}

/// Owned resumable transfer metadata and the exclusive handle to its `.part` file.
#[derive(Debug)]
pub struct TransferState {
    pub bytes: u64,
    pub total: Option<u64>,
    pub validator: Option<String>,
    // The URL whose representation originally supplied the partial. Keep it
    // across a renewed signed URL and across recovery snapshots.
    source_url: Option<String>,
    segments: Option<Vec<SegmentProgress>>,
    destination: PathBuf,
    part: PathBuf,
    file: Option<File>,
    server_modified: Option<std::time::SystemTime>,
    use_server_creation_date: bool,
}
impl TransferState {
    pub fn can_replace_link(&self, current: &str, candidate: &str) -> bool {
        self.file.is_some()
            && self.bytes > 0
            && self.total.is_some_and(|total| self.bytes <= total)
            && strong_etag(self.validator.clone()).is_some()
            && same_resume_resource(self.source_url.as_deref().unwrap_or(current), candidate)
    }
    pub fn prepare_link_replacement(&mut self, current: &str, candidate: &str) -> io::Result<()> {
        if !self.can_replace_link(current, candidate) || current == candidate {
            return Err(invalid("Novo endereço incompatível com o parcial: é necessário o mesmo servidor, caminho e ETag forte."));
        }
        if self.source_url.is_none() {
            self.source_url = Some(current.to_owned());
        }
        Ok(())
    }
    fn is_replaced_link(&self, url: &str) -> bool {
        self.source_url
            .as_deref()
            .is_some_and(|source| source != url)
    }
    pub(crate) fn can_retry_network(&self, url: &str) -> bool {
        self.file.is_some()
            && self
                .total
                .is_some_and(|total| total > 0 && self.bytes <= total)
            && valid_resume_validator(url, self.validator.as_deref())
    }

    pub(crate) fn sync_partial(&self) -> io::Result<()> {
        if let Some(file) = &self.file {
            file.sync_all()?;
        }
        Ok(())
    }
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
        self.source_url = None;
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
            source_url: None,
            segments: None,
            destination: destination.to_owned(),
            part,
            file: Some(file),
            server_modified: None,
            use_server_creation_date: false,
        })
    }
    pub fn new_in_temporary_directory(
        destination: &Path,
        temporary_directory: &Path,
    ) -> io::Result<Self> {
        validate_destination(destination)?;
        if !temporary_directory.is_absolute() {
            return Err(invalid(
                "A pasta temporária precisa ser um caminho absoluto.",
            ));
        }
        fs::create_dir_all(temporary_directory)?;
        let part = temporary_part_path(destination, temporary_directory);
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
            source_url: None,
            segments: None,
            destination: destination.to_owned(),
            part,
            file: Some(file),
            server_modified: None,
            use_server_creation_date: false,
        })
    }
    pub fn set_server_creation_date_enabled(&mut self, enabled: bool) {
        self.use_server_creation_date = enabled;
    }

    pub fn open_empty_partial(destination: &Path) -> io::Result<Self> {
        validate_destination(destination)?;
        let part = part_path(destination);
        let file = OpenOptions::new()
            .write(true)
            .read(true)
            .share_mode(0)
            .open(&part)?;
        if file.metadata()?.len() != 0 {
            return Err(invalid("Parcial sem descritor não está vazio."));
        }
        Ok(Self {
            bytes: 0,
            total: None,
            validator: None,
            source_url: None,
            segments: None,
            destination: destination.to_owned(),
            part,
            file: Some(file),
            server_modified: None,
            use_server_creation_date: false,
        })
    }
}
fn response_modified_time(request: Handle) -> Option<std::time::SystemTime> {
    unsafe { header(request, "Last-Modified").ok().flatten() }
        .and_then(|value| parse_server_modified_time(&value))
}
fn parse_server_modified_time(value: &str) -> Option<std::time::SystemTime> {
    httpdate::parse_http_date(value.trim()).ok()
}
fn apply_server_creation_time(
    file: &File,
    enabled: bool,
    modified: Option<std::time::SystemTime>,
) -> io::Result<()> {
    if enabled {
        if let Some(created) = modified {
            file.set_times(std::fs::FileTimes::new().set_created(created))?;
        }
    }
    Ok(())
}
fn publish_partial(state: &TransferState) -> io::Result<()> {
    static PUBLISH_ID: AtomicU64 = AtomicU64::new(1);
    let mut stage_name = state.destination.as_os_str().to_os_string();
    stage_name.push(format!(
        ".flowdm-publish-{}-{}.tmp",
        std::process::id(),
        PUBLISH_ID.fetch_add(1, Ordering::Relaxed)
    ));
    let stage = PathBuf::from(stage_name);
    let result: io::Result<()> = (|| {
        let reopened_source;
        let source = if let Some(file) = state.file.as_ref() {
            file
        } else {
            reopened_source = OpenOptions::new()
                .read(true)
                .write(true)
                .share_mode(0)
                .open(&state.part)?;
            &reopened_source
        };
        apply_server_creation_time(
            source,
            state.use_server_creation_date,
            state.server_modified,
        )?;
        let mut input = source.try_clone()?;
        input.seek(SeekFrom::Start(0))?;
        let mut output = OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .share_mode(0)
            .open(&stage)?;
        io::copy(&mut input, &mut output)?;
        output.sync_all()?;
        apply_server_creation_time(
            &output,
            state.use_server_creation_date,
            state.server_modified,
        )?;
        drop(output);
        // The stage lives beside the destination, so this remains an atomic
        // same-volume move even when the selected temporary folder is elsewhere.
        let source_wide = stage
            .as_os_str()
            .encode_wide()
            .chain(Some(0))
            .collect::<Vec<_>>();
        let destination_wide = state
            .destination
            .as_os_str()
            .encode_wide()
            .chain(Some(0))
            .collect::<Vec<_>>();
        if unsafe { MoveFileW(source_wide.as_ptr(), destination_wide.as_ptr()) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&stage);
    } else {
        let _ = fs::remove_file(&state.part);
    }
    result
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
struct RateSchedule {
    numerator: u64,
    denominator: u64,
    last_grant: Option<(Instant, usize)>,
    in_flight: usize,
}
impl RateSchedule {
    fn duration(&self, bytes: usize) -> Duration {
        let nanos = (bytes as u128 * self.denominator.max(1) as u128 * 1_000_000_000)
            .div_ceil(self.numerator.max(1) as u128);
        Duration::from_nanos(nanos.min(u64::MAX as u128) as u64)
    }
    fn grant(&mut self, now: Instant, capacity: usize) -> Result<usize, Duration> {
        if self.numerator == 0 {
            return Ok(capacity);
        }
        if let Some((last, bytes)) = self.last_grant {
            let elapsed = now.saturating_duration_since(last);
            let delay = self.duration(bytes);
            if elapsed < delay {
                return Err(delay - elapsed);
            }
        }
        let amount = (self.numerator as u128 / self.denominator.max(1) as u128 / 10)
            .max(1)
            .min(65536)
            .min(capacity as u128) as usize;
        self.last_grant = Some((now, amount));
        Ok(amount)
    }
}

// No rate mutex is held across network I/O or while waiting. With a limit,
// admit one outstanding block for the entire task, including all ranges.
struct ReadPermit<'a> {
    schedule: &'a Mutex<RateSchedule>,
    amount: usize,
    limited: bool,
    quota: Option<crate::volume_quota::QuotaPermit>,
}
impl ReadPermit<'_> {
    fn commit(&mut self, actual: usize) -> io::Result<()> {
        if let Some(quota) = self.quota.take() {
            quota.commit(actual)?;
        }
        Ok(())
    }
}
impl Drop for ReadPermit<'_> {
    fn drop(&mut self) {
        let mut schedule = self.schedule.lock().unwrap();
        schedule.in_flight -= 1;
        if self.limited && schedule.numerator != 0 {
            schedule.last_grant = Some((Instant::now(), self.amount));
        }
    }
}

#[cfg(test)]
mod speed_pacing_tests {
    use super::*;
    #[test]
    fn fractional_schedule_and_window_bound() {
        let start = Instant::now();
        let mut schedules: Vec<_> = (0..3)
            .map(|_| RateSchedule {
                numerator: 1024,
                denominator: 3,
                ..RateSchedule::default()
            })
            .collect();
        let mut grants = Vec::new();
        for tick in 0..=5000 {
            for schedule in &mut schedules {
                if let Ok(bytes) = schedule.grant(start + Duration::from_millis(tick), 65536) {
                    grants.push((tick, bytes));
                }
            }
        }
        for window in [1000, 5000] {
            for start in 0..=5000 - window {
                let bytes: usize = grants
                    .iter()
                    .filter(|(at, _)| *at >= start && *at < start + window)
                    .map(|(_, n)| *n)
                    .sum();
                assert!(bytes <= 1024 * window as usize / 1000 + 3 * 34);
            }
        }
        let mut tiny = RateSchedule {
            numerator: 1,
            denominator: 3,
            ..RateSchedule::default()
        };
        assert_eq!(tiny.grant(start, 65536), Ok(1));
        assert_eq!(
            tiny.grant(start + Duration::from_secs(1), 65536),
            Err(Duration::from_secs(2))
        );
        assert_eq!(tiny.grant(start + Duration::from_secs(3), 65536), Ok(1));
    }
    #[test]
    fn active_changes_and_interruptible_wait() {
        let control = Arc::new(TransferControl::new());
        control.set_rate_limit_ratio(1, 100);
        assert_eq!(
            control
                .paced_read_len(65536, || false)
                .unwrap()
                .map(|p| p.amount),
            Some(1)
        );
        control.set_rate_limit_ratio(1_000_000, 1);
        assert!(control.paced_read_len(65536, || false).unwrap().is_some());
        control.set_rate_limit(None);
        assert_eq!(
            control
                .paced_read_len(65536, || false)
                .unwrap()
                .map(|p| p.amount),
            Some(65536)
        );
        for cancel in [false, true] {
            let control = Arc::new(TransferControl::new());
            control.set_rate_limit_ratio(1, 100);
            assert_eq!(
                control
                    .paced_read_len(65536, || false)
                    .unwrap()
                    .map(|p| p.amount),
                Some(1)
            );
            let other = control.clone();
            let worker = std::thread::spawn(move || {
                other
                    .paced_read_len(65536, || false)
                    .unwrap()
                    .map(|p| p.amount)
            });
            std::thread::sleep(Duration::from_millis(30));
            let start = Instant::now();
            if cancel {
                control.cancel();
            } else {
                control.pause();
            }
            assert_eq!(worker.join().unwrap(), None);
            assert!(start.elapsed() < Duration::from_millis(250));
        }
    }
}

#[derive(Default)]
pub struct TransferControl {
    #[cfg(test)]
    pub(crate) retry_waiting: AtomicBool,
    request_options: HttpRequestOptions,
    resume_capability: AtomicU8,
    paused: AtomicBool,
    cancelled: AtomicBool,
    quota_paused: AtomicBool,
    quota_task_id: AtomicU64,
    quota_manual: AtomicBool,
    rate_schedule: Mutex<RateSchedule>,
    volume_quota: Mutex<Option<Arc<crate::volume_quota::VolumeQuota>>>,
}
impl TransferControl {
    #[cfg(test)]
    pub fn new() -> Self {
        Self::default()
    }
    pub fn with_request_options(request_options: HttpRequestOptions) -> Self {
        Self {
            request_options,
            ..Self::default()
        }
    }
    pub fn set_resume_capability(&self, capability: Option<bool>) {
        let value = match capability {
            None => 0,
            Some(false) => 1,
            Some(true) => 2,
        };
        self.resume_capability.store(value, Ordering::Release);
    }
    pub fn resume_capability(&self) -> Option<bool> {
        match self.resume_capability.load(Ordering::Acquire) {
            1 => Some(false),
            2 => Some(true),
            _ => None,
        }
    }
    pub fn pause(&self) {
        self.paused.store(true, Ordering::Release);
    }
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
    }
    pub fn set_volume_quota(
        &self,
        quota: Arc<crate::volume_quota::VolumeQuota>,
        task_id: u64,
        manual: bool,
    ) {
        *self.volume_quota.lock().unwrap() = Some(quota);
        self.quota_task_id.store(task_id, Ordering::Release);
        self.quota_manual.store(manual, Ordering::Release);
    }
    pub(crate) fn pause_for_quota_if_full(&self) -> io::Result<bool> {
        let Some(quota) = self.volume_quota.lock().unwrap().clone() else {
            return Ok(false);
        };
        if !quota.status()?.full {
            return Ok(false);
        }
        let id = self.quota_task_id.load(Ordering::Acquire);
        if id != 0 {
            quota.mark_paused(id, self.quota_manual.load(Ordering::Acquire))?;
        }
        self.quota_paused.store(true, Ordering::Release);
        Ok(true)
    }
    #[cfg(test)]
    pub fn set_rate_limit(&self, bytes_per_second: Option<u64>) {
        self.set_rate_limit_ratio(bytes_per_second.unwrap_or(0), 1);
    }
    pub fn set_rate_limit_ratio(&self, numerator: u64, denominator: u64) {
        let mut schedule = self.rate_schedule.lock().unwrap();
        schedule.numerator = numerator;
        schedule.denominator = denominator.max(1);
        if numerator == 0 {
            schedule.last_grant = None;
        }
    }
    fn paced_read_len(
        &self,
        capacity: usize,
        interrupted: impl Fn() -> bool,
    ) -> io::Result<Option<ReadPermit<'_>>> {
        loop {
            if self.stopped().is_some() || interrupted() {
                return Ok(None);
            }
            let grant = {
                let mut schedule = self.rate_schedule.lock().unwrap();
                let limited = schedule.numerator != 0;
                if limited && schedule.in_flight > 0 {
                    None
                } else {
                    match schedule.grant(Instant::now(), capacity) {
                        Ok(amount) => {
                            schedule.in_flight += 1;
                            Some(Ok((amount, limited)))
                        }
                        Err(wait) => Some(Err(wait)),
                    }
                }
            };
            let (amount, limited) = match grant {
                None => {
                    std::thread::sleep(Duration::from_millis(2));
                    continue;
                }
                Some(Err(wait)) => {
                    std::thread::sleep(wait.min(Duration::from_millis(20)));
                    continue;
                }
                Some(Ok(grant)) => grant,
            };
            let mut permit = ReadPermit {
                schedule: &self.rate_schedule,
                amount,
                limited,
                quota: None,
            };
            let quota = self.volume_quota.lock().unwrap().clone();
            let quota = match quota {
                Some(quota) => match quota.reserve(amount)? {
                    Some(reservation) => Some(reservation),
                    None => {
                        let id = self.quota_task_id.load(Ordering::Acquire);
                        if id != 0 {
                            quota.mark_paused(id, self.quota_manual.load(Ordering::Acquire))?;
                        }
                        self.quota_paused.store(true, Ordering::Release);
                        return Ok(None);
                    }
                },
                None => None,
            };
            permit.amount = quota
                .as_ref()
                .map_or(amount, |quota_permit| quota_permit.amount);
            permit.quota = quota;
            return Ok(Some(permit));
        }
    }
    pub(crate) fn stopped(&self) -> Option<TransferOutcome> {
        if self.cancelled.load(Ordering::Acquire) {
            Some(TransferOutcome::Cancelled)
        } else if self.paused.load(Ordering::Acquire) {
            Some(TransferOutcome::Paused)
        } else if self.quota_paused.load(Ordering::Acquire) {
            Some(TransferOutcome::QuotaPaused)
        } else {
            None
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransferOutcome {
    Completed,
    Paused,
    QuotaPaused,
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
#[cfg(test)]
pub fn run_transfer_into(
    url: &str,
    state: &mut TransferState,
    control: Arc<TransferControl>,
    progress: impl FnMut(u64, Option<u64>),
) -> io::Result<TransferOutcome> {
    if state.is_replaced_link(url) && state.total != Some(state.bytes) {
        if let Some(outcome) = verify_renewed_link(url, state, &control)? {
            return Ok(outcome);
        }
    }
    run_transfer_into_with_probe(url, state, control, None, false, progress)
}
fn run_transfer_into_with_probe(
    url: &str,
    state: &mut TransferState,
    control: Arc<TransferControl>,
    verified_range: Option<(u64, String)>,
    retry: bool,
    mut progress: impl FnMut(u64, Option<u64>),
) -> io::Result<TransferOutcome> {
    if let Some(outcome) = control.stopped() {
        return Ok(outcome);
    }
    validate_destination(&state.destination)?;
    let renewed_link = state.is_replaced_link(url);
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
        verify_google_archive_before_publish(file, state.validator.as_deref())?;
        drop(state.file.take());
        publish_partial(state)?;
        return Ok(TransferOutcome::Completed);
    }
    let resuming = retry || state.bytes > 0;
    if resuming
        && (!valid_resume_validator(url, state.validator.as_deref())
            || state.total.is_none_or(|n| state.bytes > n))
    {
        return Err(invalid("Estado não retomável."));
    }
    let headers = if resuming {
        let mut headers = format!(
            "Accept-Encoding: identity\r\nRange: bytes={}-\r\n",
            state.bytes
        );
        append_if_range(&mut headers, state.validator.as_ref().unwrap());
        headers
    } else {
        "Accept-Encoding: identity\r\n".to_owned()
    };
    let response = match open_get(url, &headers, !resuming, &control.request_options, || {
        control.stopped().is_some()
    }) {
        Ok(response) => response,
        Err(error) => {
            return match control.stopped() {
                Some(outcome) => Ok(outcome),
                None => Err(error),
            }
        }
    };
    let request = &response.request;
    let status = response.status;
    unsafe {
        if (renewed_link || (resuming && state.bytes > 0)) && status == 200 {
            control.set_resume_capability(Some(false));
            return Err(invalid("Servidor retornou HTTP 200 em vez de HTTP 206; parcial preservado. Atualize o endereço de download."));
        }
        if let Some(modified) = response_modified_time(request.0) {
            state.server_modified = Some(modified);
        }
        let validator = response_validator(request.0, url)?;
        let restarted_from_zero = resuming && status == 200;
        if restarted_from_zero && validator.is_none() {
            control.set_resume_capability(Some(false));
            return Err(invalid(
                "Resposta 200 sem validador forte para reinício seguro.",
            ));
        }
        if resuming && status == 206 {
            let parsed = match header(request.0, "Content-Range")?
                .ok_or_else(|| invalid("Content-Range ausente."))
                .and_then(|range| parse_content_range(&range))
            {
                Ok(parsed) => parsed,
                Err(error) => {
                    control.set_resume_capability(Some(false));
                    return Err(error);
                }
            };
            if parsed.0 != state.bytes || Some(parsed.2) != state.total || parsed.1 != parsed.2 - 1
            {
                control.set_resume_capability(Some(false));
                return Err(invalid("Content-Range não corresponde ao estado original."));
            }
            if validator
                .as_ref()
                .is_none_or(|v| Some(v) != state.validator.as_ref())
            {
                control.set_resume_capability(Some(false));
                return Err(invalid("ETag ausente ou divergente durante a retomada."));
            }
        } else if resuming && status != 200 {
            control.set_resume_capability(Some(false));
            return Err(io::Error::other(format!(
                "Servidor não honrou a retomada (HTTP {status})."
            )));
        } else if status != 200 {
            return Err(io::Error::other(format!(
                "Resposta HTTP {status}; arquivo não salvo."
            )));
        }
        if !resuming || restarted_from_zero {
            if restarted_from_zero {
                file.set_len(0)?;
                state.bytes = 0;
                remove_recovery(&state.destination)?;
            }
            state.total = content_length(request.0)?;
            state.validator = if response.redirected { None } else { validator };
        }
        let response_len = content_length(request.0)?;
        if resuming && !identity_encoding(request.0)? {
            control.set_resume_capability(Some(false));
            return Err(invalid("Codificação incompatível com a retomada."));
        }
        if resuming
            && !restarted_from_zero
            && response_len.is_some_and(|n| n != state.total.unwrap() - state.bytes)
        {
            control.set_resume_capability(Some(false));
            return Err(invalid("Content-Length incompatível com a retomada."));
        }
        let verified = verified_range.as_ref().is_some_and(|(total, tag)| {
            state.total == Some(*total) && state.validator.as_ref() == Some(tag)
        });
        let capability =
            if state.validator.is_none() || state.total.is_none() || !identity_encoding(request.0)?
            {
                Some(false)
            } else if status == 206 || verified {
                Some(true)
            } else if header(request.0, "Accept-Ranges")?
                .is_some_and(|v| v.eq_ignore_ascii_case("none"))
            {
                Some(false)
            } else {
                None // A declaration alone does not confirm a partial response.
            };
        control.set_resume_capability(capability);
        file.seek(SeekFrom::Start(state.bytes))?;
        progress(state.bytes, state.total);
        let mut buffer = [0u8; 65536];

        loop {
            if let Some(outcome) = control.stopped() {
                file.sync_all()?;
                return Ok(outcome);
            }
            let Some(mut permit) = control.paced_read_len(buffer.len(), || false)? else {
                file.sync_all()?;
                return Ok(control.stopped().unwrap());
            };
            let mut read = 0u32;
            check(WinHttpReadData(
                request.0,
                buffer.as_mut_ptr().cast(),
                permit.amount as u32,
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
            permit.commit(read as usize)?;
            state.bytes = new_bytes;
            progress(state.bytes, state.total);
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
        verify_google_archive_before_publish(file, state.validator.as_deref())?;
        let file = state.file.take().unwrap();
        drop(file);
        publish_partial(state)?;
        Ok(TransferOutcome::Completed)
    }
}
/// Split a known-length download into balanced, disjoint inclusive byte ranges.
/// Unknown-length downloads must use the original streaming transport.
pub fn plan_segments(total: u64, requested: usize) -> io::Result<Vec<(u64, u64)>> {
    if total == 0 || !(1..=32).contains(&requested) {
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
    let response = open_get(
        url,
        "Accept-Encoding: identity\r\n",
        true,
        &HttpRequestOptions::default(),
        || false,
    )?;
    let request = &response.request;
    let status = response.status;
    unsafe {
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
    #[test]
    fn configured_proxy_routes_http_and_requires_authentication() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let proxy = DownloadProxy {
            mode: 2,
            host: "127.0.0.1".into(),
            port: port.to_string(),
            username: "fixture".into(),
            password: "test-secret".into(),
            http: true,
            https: true,
            ..Default::default()
        };
        let worker = std::thread::spawn(move || {
            for _ in 0..2 {
                let (mut socket, _) = listener.accept().unwrap();
                socket
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .unwrap();
                let mut request = Vec::new();
                while !request.ends_with(b"\r\n\r\n") {
                    let mut byte = [0];
                    socket.read_exact(&mut byte).unwrap();
                    request.push(byte[0]);
                }
                let request = String::from_utf8(request).unwrap().to_ascii_lowercase();
                assert!(request.starts_with("get http://proxy-target.invalid/file http/"));
                if request.contains("proxy-authorization: basic zml4dhvyztp0zxn0lxnly3jlda==") {
                    socket
                        .write_all(
                            b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok",
                        )
                        .unwrap();
                    return;
                }
                socket.write_all(b"HTTP/1.1 407 Proxy Authentication Required\r\nProxy-Authenticate: Basic realm=\"fixture\"\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
            }
            panic!("proxy authentication missing");
        });
        let options = HttpRequestOptions {
            proxy,
            ..Default::default()
        };
        let response = open_get(
            "http://proxy-target.invalid/file",
            "",
            true,
            &options,
            || false,
        )
        .unwrap();
        assert_eq!(response.status, 200);
        worker.join().unwrap();
    }
    #[test]
    fn proxy_routing_is_per_protocol_and_bypass() {
        let p = DownloadProxy {
            mode: 2,
            host: "localhost".into(),
            port: "8080".into(),
            http: true,
            https: false,
            bypass: "local.test".into(),
            ..Default::default()
        };
        assert_eq!(
            p.route(&url::Url::parse("http://remote.test/x").unwrap()).0,
            3
        );
        assert_eq!(
            p.route(&url::Url::parse("https://remote.test/x").unwrap())
                .0,
            1
        );
        assert_eq!(
            p.route(&url::Url::parse("http://local.test/x").unwrap()).0,
            1
        );
    }
    #[test]
    fn configured_proxy_authenticates_https_connect() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let proxy = DownloadProxy {
            mode: 2,
            host: "127.0.0.1".into(),
            port: listener.local_addr().unwrap().port().to_string(),
            username: "fixture".into(),
            password: "test-secret".into(),
            https: true,
            ..Default::default()
        };
        let worker = std::thread::spawn(move || {
            for _ in 0..2 {
                let (mut socket, _) = listener.accept().unwrap();
                socket
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .unwrap();
                let mut head = Vec::new();
                while !head.ends_with(b"\r\n\r\n") {
                    let mut byte = [0];
                    socket.read_exact(&mut byte).unwrap();
                    head.push(byte[0]);
                }
                let head = String::from_utf8(head).unwrap().to_ascii_lowercase();
                assert!(head.starts_with("connect proxy-target.invalid:443 http/"));
                if head.contains("proxy-authorization: basic zml4dhvyztp0zxn0lxnly3jlda==") {
                    socket.write_all(b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
                    return true;
                }
                socket.write_all(b"HTTP/1.1 407 Proxy Authentication Required\r\nProxy-Authenticate: Basic realm=\"fixture\"\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
            }
            false
        });
        let options = HttpRequestOptions {
            proxy,
            ..Default::default()
        };
        let result = open_get(
            "https://proxy-target.invalid/file",
            "",
            true,
            &options,
            || false,
        );
        if let Err(error) = result {
            assert!(!error.to_string().contains("test-secret"));
        }
        assert!(worker.join().unwrap());
    }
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
    #[test]
    fn registered_site_credentials_select_longest_path_and_origin() {
        let entries = vec![
            (
                "https://example.test/".into(),
                "general".into(),
                "secret".into(),
            ),
            (
                "https://example.test/private".into(),
                "specific".into(),
                "secret".into(),
            ),
        ];
        for (address, expected) in [
            ("https://example.test/private/file", Some("specific")),
            ("https://example.test/private", Some("specific")),
            ("https://example.test/private-other", Some("general")),
            ("https://example.test:8443/private/file", None),
            ("https://example.test.evil/private/file", None),
            ("http://example.test/private/file", None),
        ] {
            assert_eq!(
                site_credentials_for_url(&entries, &url::Url::parse(address).unwrap())
                    .map(|(user, _)| user),
                expected
            );
        }
    }

    #[test]
    fn registered_site_credentials_authenticate_local_download() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let server = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut head = Vec::new();
            while !head.ends_with(b"\r\n\r\n") {
                let mut byte = [0];
                socket.read_exact(&mut byte).unwrap();
                head.push(byte[0]);
            }
            let expected = format!(
                "Authorization: Basic {}",
                http_base64::base64_encode(b"specific:fixture-secret")
            );
            let authorized = String::from_utf8_lossy(&head)
                .lines()
                .any(|line| line == expected);
            let response: &[u8] = if authorized {
                b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok"
            } else {
                b"HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: Basic realm=\"fixture\"\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            };
            socket.write_all(response).unwrap();
        });
        let options = HttpRequestOptions {
            site_credentials: vec![
                (base.clone(), "general".into(), "wrong".into()),
                (
                    format!("{base}/private"),
                    "specific".into(),
                    "fixture-secret".into(),
                ),
            ],
            ..Default::default()
        };
        let response = open_get(&format!("{base}/private/file"), "", true, &options, || {
            false
        })
        .unwrap();
        assert_eq!(response.status, 200);
        server.join().unwrap();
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
    fn transfer_redirect_target_policy() {
        let base = url::Url::parse("http://example.com/a/start").unwrap();
        assert_eq!(
            transfer_redirect_target(&base, "../file.pdf?q=1#ignored")
                .unwrap()
                .as_str(),
            "http://example.com/file.pdf?q=1"
        );
        assert!(transfer_redirect_target(&base, "https://example.com/file").is_ok());
        assert!(transfer_redirect_target(&base, "https://elsewhere.example/file").is_err());
        for invalid in [
            "http://127.0.0.1/file",
            "//elsewhere.example/file",
            "http://example.com:81/file",
            "http://user@example.com/file",
            "file:///tmp/file",
            "a\\b",
            "",
        ] {
            assert!(
                transfer_redirect_target(&base, invalid).is_err(),
                "{invalid}"
            );
        }
        let secure = url::Url::parse("https://example.com/a").unwrap();
        assert!(transfer_redirect_target(&secure, "http://example.com/b").is_err());
        assert!(transfer_redirect_target(
            &secure,
            "http://drive.usercontent.google.com/download?id=1"
        )
        .is_err());
        let drive_redirect =
            url::Url::parse("https://drive.google.com/uc?export=download&id=1").unwrap();
        assert_eq!(
            transfer_redirect_target(
                &drive_redirect,
                "https://drive.usercontent.google.com/download?id=1"
            )
            .unwrap()
            .host_str(),
            Some("drive.usercontent.google.com")
        );
    }

    #[test]
    fn browser_request_headers_are_sent_only_to_https_google_download_hosts() {
        let options = HttpRequestOptions {
            browser_headers: "Cookie: SID=session\r\nUser-Agent: Chrome/123\r\n".into(),
            ..HttpRequestOptions::default()
        };
        let trusted = options
            .request_headers(
                "https://takeout-download-drive.usercontent.google.com/download/export.zip",
                "Accept-Encoding: identity\r\n",
            )
            .unwrap();
        assert!(trusted.contains("Cookie: SID=session\r\n"));
        let foreign = options
            .request_headers("https://example.org/file.zip", "")
            .unwrap();
        assert!(!foreign.contains("SID=session"));
        let insecure = options
            .request_headers(
                "http://takeout-download-drive.usercontent.google.com/file.zip",
                "",
            )
            .unwrap();
        assert!(!insecure.contains("SID=session"));
    }
    #[test]
    fn cross_origin_redirect_strips_sensitive_request_headers() {
        let headers = concat!(
            "Accept-Encoding: identity\r\n",
            "Authorization: Basic test-value\r\n",
            "Proxy-Authorization: Basic proxy-value\r\n",
            "Cookie: session=test-value\r\n",
            "Referer: https://drive.google.com/uc?id=1\r\n",
        );

        let filtered = strip_sensitive_redirect_headers(headers);
        assert_eq!(filtered, "Accept-Encoding: identity\r\n");
    }
    fn redirect_fixture(responses: Vec<String>) -> (String, std::thread::JoinHandle<Vec<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let url = format!("http://{}/start.bin", listener.local_addr().unwrap());
        let thread = std::thread::spawn(move || {
            let mut requests = Vec::new();
            for response in responses {
                let deadline = Instant::now() + Duration::from_secs(4);
                let mut stream = loop {
                    match listener.accept() {
                        Ok((stream, _)) => break stream,
                        Err(e)
                            if e.kind() == io::ErrorKind::WouldBlock
                                && Instant::now() < deadline =>
                        {
                            std::thread::sleep(Duration::from_millis(5))
                        }
                        Err(e) => panic!("fixture did not receive expected request: {e}"),
                    }
                };
                stream.set_nonblocking(false).unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(2)))
                    .unwrap();
                let mut request = Vec::new();
                let mut byte = [0u8; 1];
                while !request.ends_with(b"\r\n\r\n") && request.len() < 16384 {
                    stream.read_exact(&mut byte).unwrap();
                    request.push(byte[0]);
                }
                requests.push(String::from_utf8(request).unwrap());
                stream.write_all(response.as_bytes()).unwrap();
            }
            requests
        });
        (url, thread)
    }
    fn redirect_response(status: u32, target: &str) -> String {
        format!("HTTP/1.1 {status} Redirect\r\nLocation: {target}\r\nContent-Length: 4\r\nConnection: close\r\n\r\nJUNK")
    }
    #[test]
    fn redirects_stream_without_writing_redirect_body_or_enabling_resume() {
        for status in [301, 302, 303, 307, 308] {
            let (url, server) = redirect_fixture(vec![
                redirect_response(status, "/real.pdf?x=1"),
                "HTTP/1.1 200 OK\r\nContent-Length: 5\r\nETag: \"v1\"\r\nAccept-Ranges: bytes\r\nConnection: close\r\n\r\nhello".into(),
            ]);
            let path = output();
            let mut state = TransferState::new(&path).unwrap();
            let control = Arc::new(TransferControl::new());
            assert_eq!(
                run_transfer_into(&url, &mut state, control.clone(), |_, _| {}).unwrap(),
                TransferOutcome::Completed
            );
            assert_eq!(fs::read(&path).unwrap(), b"hello");
            assert_eq!(control.resume_capability(), Some(false));
            let requests = server.join().unwrap();
            assert!(requests[1].starts_with("GET /real.pdf?x=1 HTTP/"));
            fs::remove_dir_all(path.parent().unwrap()).unwrap();
        }
    }
    #[test]
    fn redirects_loop_and_resume_fail_without_publishing() {
        let (url, server) = redirect_fixture(vec![redirect_response(302, "/start.bin")]);
        let dest = output();
        assert!(download(&url, &dest, |_, _| {}).is_err());
        assert!(!dest.exists());
        server.join().unwrap();
        fs::remove_dir_all(dest.parent().unwrap()).unwrap();
        let (url, server) = redirect_fixture(vec![redirect_response(302, "/new.bin")]);
        let dest = output();
        let mut state = resumable(&dest);
        assert!(run_transfer_into(
            &url,
            &mut state,
            Arc::new(TransferControl::new()),
            |_, _| {}
        )
        .is_err());
        assert_eq!(state.bytes, 5);
        assert!(!dest.exists());
        let requests = server.join().unwrap();
        assert!(requests[0].to_ascii_lowercase().contains("range: bytes=5-"));
        drop(state);
        fs::remove_dir_all(dest.parent().unwrap()).unwrap();
    }
    #[test]
    fn redirected_range_probe_falls_back_to_stream_without_mixing_representations() {
        let (url, server) = redirect_fixture(vec![
            redirect_response(302, "/real.bin"),
            "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes 0-0/200000\r\nContent-Length: 1\r\nETag: \"v1\"\r\nConnection: close\r\n\r\nx".into(),
            redirect_response(302, "/real.bin"),
            "HTTP/1.1 200 OK\r\nContent-Length: 5\r\nConnection: close\r\n\r\nhello".into(),
        ]);
        let dest = output();
        let mut state = TransferState::new(&dest).unwrap();
        assert_eq!(
            run_transfer_auto_into_with_connections(
                &url,
                &mut state,
                Arc::new(TransferControl::new()),
                8,
                |_, _, _, _| {}
            )
            .unwrap(),
            TransferOutcome::Completed
        );
        assert_eq!(fs::read(&dest).unwrap(), b"hello");
        let requests = server.join().unwrap();
        assert!(requests[0]
            .to_ascii_lowercase()
            .contains("range: bytes=0-0"));
        assert!(!requests[2].to_ascii_lowercase().contains("range:"));
        fs::remove_dir_all(dest.parent().unwrap()).unwrap();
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
            for count in 1..=32 {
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
        assert!(plan_segments(42, 33).is_err());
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
        let mut state = resumable(&dest);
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
    fn expired_signed_link_reopens_partial_and_resumes_matching_version() {
        let (base, server) = redirect_fixture(vec![
            "HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".into(),
            "HTTP/1.1 206 Partial Content\r\nContent-Length: 5\r\nContent-Range: bytes 0-4/10\r\nETag: \"v1\"\r\nConnection: close\r\n\r\nhello".into(),
            "HTTP/1.1 206 Partial Content\r\nContent-Length: 5\r\nContent-Range: bytes 5-9/10\r\nETag: \"v1\"\r\nConnection: close\r\n\r\nworld".into(),
        ]);
        let old = format!("{base}?token=expired");
        let new = format!("{base}?token=fresh");
        let dest = output();
        let mut state = resumable(&dest);
        assert!(run_transfer_auto_into_with_connections(
            &old,
            &mut state,
            Arc::new(TransferControl::new()),
            1,
            |_, _, _, _| {}
        )
        .is_err());
        state.prepare_link_replacement(&old, &new).unwrap();
        let saved = state.snapshot_for_recovery(&new).unwrap().unwrap();
        assert_eq!(
            saved.url, old,
            "the original identity survives an unverified candidate"
        );
        save_recovery(&dest, &saved).unwrap();
        drop(state);
        let mut recovered =
            TransferState::open_recovery(&dest, &load_recovery(&dest).unwrap()).unwrap();
        assert_eq!(
            run_transfer_auto_into_with_connections(
                &new,
                &mut recovered,
                Arc::new(TransferControl::new()),
                1,
                |_, _, _, _| {}
            )
            .unwrap(),
            TransferOutcome::Completed
        );
        assert_eq!(fs::read(&dest).unwrap(), b"helloworld");
        let requests = server.join().unwrap();
        assert!(requests[0].contains("token=expired"));
        assert!(requests[1].contains("token=fresh") && requests[1].contains("Range: bytes=0-4"));
        assert!(requests[2].contains("Range: bytes=5-"));
        fs::remove_dir_all(dest.parent().unwrap()).unwrap();
    }

    #[test]
    fn renewed_link_refuses_changed_bytes_etag_length_or_full_response_without_truncating() {
        let valid = "HTTP/1.1 206 Partial Content\r\nContent-Length: 5\r\nContent-Range: bytes 0-4/10\r\nETag: \"v1\"\r\nConnection: close\r\n\r\nhello";
        for responses in [
            vec![valid.replace("hello", "wrong")],
            vec![valid.replace("\"v1\"", "\"v2\"")],
            vec![valid.replace("0-4/10", "0-4/11")],
            vec![valid.replace("\"v1\"", "W/\"v1\"")],
            vec!["HTTP/1.1 200 OK\r\nContent-Length: 10\r\nETag: \"v1\"\r\nConnection: close\r\n\r\nhelloworld".into()],
            vec![valid.into(), "HTTP/1.1 200 OK\r\nContent-Length: 10\r\nETag: \"v2\"\r\nConnection: close\r\n\r\nnewcontent".into()],
        ] {
            let (base, server) = redirect_fixture(responses);
            let old = format!("{base}?old=1");
            let new = format!("{base}?new=1");
            let dest = output();
            let mut state = resumable(&dest);
            state.prepare_link_replacement(&old, &new).unwrap();
            let before = state.snapshot_for_recovery(&old).unwrap().unwrap();
            save_recovery(&dest, &before).unwrap();
            assert!(run_transfer_auto_into_with_connections(&new, &mut state, Arc::new(TransferControl::new()), 1, |_, _, _, _| {}).is_err());
            assert_eq!(state.bytes, 5);
            let after = state.snapshot_for_recovery(&new).unwrap().unwrap();
            assert_eq!(after.fingerprint, before.fingerprint);
            assert_eq!(after.url, old);
            assert_eq!(load_recovery(&dest).unwrap().fingerprint, before.fingerprint);
            drop(state);
            assert_eq!(fs::read(part_path(&dest)).unwrap(), b"hello");
            assert!(!dest.exists());
            server.join().unwrap();
            fs::remove_dir_all(dest.parent().unwrap()).unwrap();
        }
    }

    #[test]
    fn renewed_link_does_not_trust_etag_across_resources() {
        let dest = output();
        let mut state = resumable(&dest);
        let old = "https://example.test/object?old";
        for wrong in [
            "https://other.test/object?new",
            "https://example.test/another?new",
            "http://example.test/object?new",
            "https://example.test:8443/object?new",
        ] {
            assert!(state.prepare_link_replacement(old, wrong).is_err());
        }
        state.validator = Some("W/\"v1\"".into());
        assert!(state
            .prepare_link_replacement(old, "https://example.test/object?new")
            .is_err());
        drop(state);
        fs::remove_dir_all(dest.parent().unwrap()).unwrap();
    }
    #[test]
    fn resume_200_preserves_partial_and_recovery_without_second_request() {
        let (url, server) = serve_checked(
            b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\nETag: \"v2\"\r\nAccept-Ranges: bytes\r\nConnection: close\r\n\r\nnewcontent",
        );
        let dest = output();
        let mut state = resumable(&dest);
        let part = part_path(&dest);
        let recovery = state.snapshot_for_recovery(&url).unwrap().unwrap();
        save_recovery(&dest, &recovery).unwrap();
        assert!(run_transfer(&url, state, Arc::new(TransferControl::new()), |_, _| {}).is_err());
        let request = server.join().unwrap();
        assert!(request.contains("Range: bytes=5-"));
        assert!(request.contains("If-Range: \"v1\""));
        assert!(!dest.exists());
        assert_eq!(fs::read(&part).unwrap(), b"hello");
        assert_eq!(
            load_recovery(&dest).unwrap().fingerprint,
            recovery.fingerprint
        );
        fs::remove_dir_all(dest.parent().unwrap()).unwrap();
    }
    #[test]
    fn ignored_range_does_not_change_prefix() {
        let (url, thread) = serve_checked(
            b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\nETag: \"v2\"\r\nConnection: close\r\n\r\nother",
        );
        let dest = output();
        let state = resumable(&dest);
        let part = part_path(&dest);
        assert!(run_transfer(&url, state, Arc::new(TransferControl::new()), |_, _| {}).is_err());
        let request = thread.join().unwrap();
        assert!(request.contains("Range: bytes=5-"));
        assert!(request.contains("If-Range: \"v1\""));
        assert!(!dest.exists());
        assert_eq!(fs::read(&part).unwrap(), b"hello");
        fs::remove_dir_all(dest.parent().unwrap()).unwrap();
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
    fn missing_validator_does_not_change_prefix_or_publish() {
        let (url, thread) = serve_checked(b"HTTP/1.1 206 Partial Content\r\nContent-Length: 5\r\nContent-Range: bytes 5-9/10\r\nConnection: close\r\n\r\nworld");
        let dest = output();
        let mut state = resumable(&dest);
        let part = part_path(&dest);
        let recovery = state.snapshot_for_recovery(&url).unwrap().unwrap();
        save_recovery(&dest, &recovery).unwrap();
        let error = run_transfer_into(
            &url,
            &mut state,
            Arc::new(TransferControl::new()),
            |_, _| {},
        )
        .unwrap_err();
        thread.join().unwrap();
        assert!(error.to_string().contains("ETag ausente"));
        assert_eq!(state.bytes, 5);
        drop(state);
        assert_eq!(fs::read(&part).unwrap(), b"hello");
        assert!(resume_path(&dest).exists());
        assert_eq!(load_recovery(&dest).unwrap().bytes, 5);
        assert!(!dest.exists());
        fs::remove_dir_all(dest.parent().unwrap()).unwrap();
    }
    #[test]
    fn divergent_resume_response_matrix_preserves_partial_and_recovery() {
        let cases: &[(&str, &'static [u8])] = &[
            ("status-416", b"HTTP/1.1 416 Range Not Satisfiable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"),
            ("missing-content-range", b"HTTP/1.1 206 Partial Content\r\nContent-Length: 5\r\nETag: \"v1\"\r\nConnection: close\r\n\r\nworld"),
            ("malformed-content-range", b"HTTP/1.1 206 Partial Content\r\nContent-Length: 5\r\nContent-Range: bytes x-y/10\r\nETag: \"v1\"\r\nConnection: close\r\n\r\nworld"),
            ("range-start", b"HTTP/1.1 206 Partial Content\r\nContent-Length: 5\r\nContent-Range: bytes 4-9/10\r\nETag: \"v1\"\r\nConnection: close\r\n\r\nworld"),
            ("range-end", b"HTTP/1.1 206 Partial Content\r\nContent-Length: 4\r\nContent-Range: bytes 5-8/10\r\nETag: \"v1\"\r\nConnection: close\r\n\r\nworld"),
            ("range-total-larger", b"HTTP/1.1 206 Partial Content\r\nContent-Length: 6\r\nContent-Range: bytes 5-10/11\r\nETag: \"v1\"\r\nConnection: close\r\n\r\nworld!"),
            ("range-total-smaller", b"HTTP/1.1 206 Partial Content\r\nContent-Length: 4\r\nContent-Range: bytes 5-8/9\r\nETag: \"v1\"\r\nConnection: close\r\n\r\nworld"),
            ("etag-weak", b"HTTP/1.1 206 Partial Content\r\nContent-Length: 5\r\nContent-Range: bytes 5-9/10\r\nETag: W/\"v1\"\r\nConnection: close\r\n\r\nworld"),
            ("etag-different", b"HTTP/1.1 206 Partial Content\r\nContent-Length: 5\r\nContent-Range: bytes 5-9/10\r\nETag: \"v2\"\r\nConnection: close\r\n\r\nworld"),
            ("content-length-mismatch", b"HTTP/1.1 206 Partial Content\r\nContent-Length: 6\r\nContent-Range: bytes 5-9/10\r\nETag: \"v1\"\r\nConnection: close\r\n\r\nworld!"),
            ("gzip", b"HTTP/1.1 206 Partial Content\r\nContent-Length: 5\r\nContent-Range: bytes 5-9/10\r\nETag: \"v1\"\r\nContent-Encoding: gzip\r\nConnection: close\r\n\r\nworld"),
            ("unknown-encoding", b"HTTP/1.1 206 Partial Content\r\nContent-Length: 5\r\nContent-Range: bytes 5-9/10\r\nETag: \"v1\"\r\nContent-Encoding: br\r\nConnection: close\r\n\r\nworld"),
            ("short-body", b"HTTP/1.1 206 Partial Content\r\nContent-Length: 5\r\nContent-Range: bytes 5-9/10\r\nETag: \"v1\"\r\nConnection: close\r\n\r\nwo"),
            ("body-longer-than-range", b"HTTP/1.1 206 Partial Content\r\nContent-Range: bytes 5-9/10\r\nETag: \"v1\"\r\nConnection: close\r\n\r\nworld!"),
            ("status-401", b"HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"),
            ("status-403", b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"),
            ("status-404", b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"),
            ("status-410", b"HTTP/1.1 410 Gone\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"),
            ("status-429", b"HTTP/1.1 429 Too Many Requests\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"),
            ("status-500", b"HTTP/1.1 500 Internal Server Error\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"),
            ("html-200", b"HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: 23\r\nConnection: close\r\n\r\n<html>captcha denied</html>"),
        ];
        for (name, response) in cases {
            let (url, server) = serve_checked(response);
            let dest = output();
            let mut state = resumable(&dest);
            let part = part_path(&dest);
            let recovery = state.snapshot_for_recovery(&url).unwrap().unwrap();
            save_recovery(&dest, &recovery).unwrap();
            let result = run_transfer_into(
                &url,
                &mut state,
                Arc::new(TransferControl::new()),
                |_, _| {},
            );
            server.join().unwrap();
            assert!(result.is_err(), "{name} should be rejected");
            if *name == "short-body" {
                let refreshed = state.snapshot_for_recovery(&url).unwrap().unwrap();
                save_recovery(&dest, &refreshed).unwrap();
                assert_eq!(state.bytes, 7, "{name}: received prefix count");
            } else {
                assert_eq!(state.bytes, 5, "{name}: in-memory byte count");
            }
            assert!(!dest.exists(), "{name}: destination published");
            drop(state);
            let actual = fs::read(&part).unwrap();
            let expected_part: &[u8] = if *name == "short-body" {
                b"hellowo"
            } else {
                b"hello"
            };
            assert_eq!(actual, expected_part, "{name}: .part bytes");
            assert_eq!(
                load_recovery(&dest).unwrap().bytes,
                actual.len() as u64,
                "{name}: descriptor"
            );
            fs::remove_dir_all(dest.parent().unwrap()).unwrap();
        }
    }
    #[test]
    fn missing_content_length_is_allowed_when_range_body_is_exact() {
        let (url, server) = serve_checked(b"HTTP/1.1 206 Partial Content\r\nContent-Range: bytes 5-9/10\r\nETag: \"v1\"\r\nConnection: close\r\n\r\nworld");
        let dest = output();
        let state = resumable(&dest);
        assert_eq!(
            run_transfer(&url, state, Arc::new(TransferControl::new()), |_, _| {})
                .unwrap()
                .0,
            TransferOutcome::Completed
        );
        server.join().unwrap();
        assert_eq!(fs::read(&dest).unwrap(), b"helloworld");
        fs::remove_dir_all(dest.parent().unwrap()).unwrap();
    }
    #[test]
    fn exact_resume_with_mislabeled_content_type_is_accepted() {
        let (url, server) = serve_checked(b"HTTP/1.1 206 Partial Content\r\nContent-Type: text/html\r\nContent-Length: 5\r\nContent-Range: bytes 5-9/10\r\nETag: \"v1\"\r\nConnection: close\r\n\r\nworld");
        let dest = output();
        let state = resumable(&dest);
        assert_eq!(
            run_transfer(&url, state, Arc::new(TransferControl::new()), |_, _| {})
                .unwrap()
                .0,
            TransferOutcome::Completed
        );
        server.join().unwrap();
        assert_eq!(fs::read(&dest).unwrap(), b"helloworld");
        fs::remove_dir_all(dest.parent().unwrap()).unwrap();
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

//! Consulta de metadados HTTP para descobrir o nome real de um download.
//!
//! A sonda usa `HEAD` primeiro e recorre a um unico `GET` com
//! `Range: bytes=0-0` somente quando o servidor responde `405` ou `501`.
//! Nenhum corpo de resposta e lido, nenhum arquivo e criado e nenhum cookie,
//! credencial ou cabecalho de autenticacao e enviado ao servidor de origem.
//! Redirecionamentos sao seguidos manualmente com limite de saltos, validacao
//! de URL e bloqueio de destinos internos quando a origem e publica. A unica
//! autenticacao usada e um token efemero para o proxy local da propria sonda,
//! removido antes de qualquer encaminhamento.
#![allow(dead_code)]

use crate::http_filename::{
    extension_of, filename_from_url, parse_content_disposition, sanitize_filename,
    DestinationState, FilenameMetadata,
};
use ring::rand::{SecureRandom, SystemRandom};
use std::{
    collections::{HashMap, HashSet},
    ffi::c_void,
    fmt, io,
    io::{Read, Write},
    net::{
        IpAddr, Ipv4Addr, Ipv6Addr, Shutdown, SocketAddr, TcpListener, TcpStream, ToSocketAddrs,
    },
    ptr::{null, null_mut},
    sync::{
        atomic::AtomicUsize,
        atomic::{AtomicBool, Ordering},
        mpsc, Arc, Condvar, Mutex, OnceLock,
    },
    thread,
    time::{Duration, Instant},
};

/// Mesmo limite de URL usado pelo restante do aplicativo.
pub const MAX_PROBE_URL_LEN: usize = 8192;

type Handle = *mut c_void;

const WINHTTP_ACCESS_TYPE_NAMED_PROXY: u32 = 3;
const WINHTTP_FLAG_SECURE: u32 = 0x0080_0000;
const WINHTTP_FLAG_ASYNC: u32 = 0x1000_0000;
const WINHTTP_ADDREQ_FLAG_ADD: u32 = 0x2000_0000;
const WINHTTP_CALLBACK_STATUS_HEADERS_AVAILABLE: u32 = 0x0002_0000;
const WINHTTP_CALLBACK_STATUS_REQUEST_ERROR: u32 = 0x0020_0000;
const WINHTTP_CALLBACK_STATUS_SENDREQUEST_COMPLETE: u32 = 0x0040_0000;
const WINHTTP_OPTION_DISABLE_FEATURE: u32 = 63;
const WINHTTP_OPTION_AUTOLOGON_POLICY: u32 = 77;
const WINHTTP_AUTOLOGON_SECURITY_LEVEL_HIGH: u32 = 2;
const WINHTTP_OPTION_MAX_RESPONSE_HEADER_SIZE: u32 = 91;
const WINHTTP_DISABLE_COOKIES_AND_REDIRECTS: u32 = 3;
const WINHTTP_OPTION_PROXY_USERNAME: u32 = 0x1002;
const WINHTTP_OPTION_PROXY_PASSWORD: u32 = 0x1003;
const WINHTTP_QUERY_RAW_HEADERS_CRLF: u32 = 22;
const WINHTTP_QUERY_STATUS_CODE: u32 = 19;
const WINHTTP_QUERY_FLAG_NUMBER: u32 = 0x2000_0000;
const ERROR_INSUFFICIENT_BUFFER: i32 = 122;
const ERROR_WINHTTP_TIMEOUT: i32 = 12002;
const ERROR_WINHTTP_OPERATION_CANCELLED: i32 = 12017;
const ERROR_WINHTTP_SECURE_CERT_DATE_INVALID: i32 = 12037;
const ERROR_WINHTTP_SECURE_CERT_CN_INVALID: i32 = 12038;
const ERROR_WINHTTP_SECURE_INVALID_CA: i32 = 12045;
const ERROR_WINHTTP_SECURE_CERT_REV_FAILED: i32 = 12057;
const ERROR_WINHTTP_SECURE_CHANNEL_ERROR: i32 = 12157;
const ERROR_WINHTTP_SECURE_INVALID_CERT: i32 = 12169;
const ERROR_WINHTTP_SECURE_CERT_REVOKED: i32 = 12170;
const ERROR_WINHTTP_SECURE_FAILURE: i32 = 12175;
const ERROR_WINHTTP_SECURE_CERT_WRONG_USAGE: i32 = 12179;
const ERROR_WINHTTP_HEADER_NOT_FOUND: i32 = 12150;
const ERROR_WINHTTP_HEADER_COUNT_EXCEEDED: i32 = 12181;
const ERROR_WINHTTP_HEADER_SIZE_OVERFLOW: i32 = 12182;
const ERROR_WINHTTP_CHUNKED_HEADER_OVERFLOW: i32 = 12183;

#[link(name = "winhttp")]
extern "system" {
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
    fn WinHttpAddRequestHeaders(
        request: Handle,
        headers: *const u16,
        len: u32,
        modifiers: u32,
    ) -> i32;
    fn WinHttpSetStatusCallback(
        handle: Handle,
        callback: unsafe extern "system" fn(Handle, usize, u32, Handle, u32),
        flags: u32,
        reserved: usize,
    ) -> usize;
    fn WinHttpQueryHeaders(
        request: Handle,
        info: u32,
        name: *const u16,
        buffer: Handle,
        len: *mut u32,
        index: *mut u32,
    ) -> i32;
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

/// Falhas da consulta de metadados. As mensagens nao incluem a URL para nao
/// vazar tokens de URLs assinadas em logs ou dialogos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MetadataError {
    InvalidUrl,
    Cancelled,
    Timeout,
    HeaderTooLarge,
    OriginUnverified,
    RedirectMissingLocation,
    RedirectLimit,
    RedirectLoop,
    RedirectInvalid,
    RedirectBlockedTarget,
    RedirectUnverified,
    HttpStatus(u16),
    TlsFailure,
    Transport(i32),
    Internal,
}

impl fmt::Display for MetadataError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidUrl => write!(f, "URL invalida para consulta de metadados."),
            Self::Cancelled => write!(f, "Consulta de metadados cancelada."),
            Self::Timeout => write!(f, "Tempo esgotado na consulta de metadados."),
            Self::HeaderTooLarge => write!(f, "Cabecalhos HTTP acima do limite permitido."),
            Self::OriginUnverified => {
                write!(f, "Nao foi possivel verificar a origem da consulta.")
            }
            Self::RedirectMissingLocation => write!(f, "Redirecionamento sem Location."),
            Self::RedirectLimit => write!(f, "Limite de redirecionamentos excedido."),
            Self::RedirectLoop => write!(f, "Ciclo de redirecionamentos detectado."),
            Self::RedirectInvalid => write!(f, "Redirecionamento invalido ou inseguro."),
            Self::RedirectBlockedTarget => {
                write!(f, "Redirecionamento para destino nao publico bloqueado.")
            }
            Self::RedirectUnverified => {
                write!(f, "Nao foi possivel validar o destino do redirecionamento.")
            }
            Self::HttpStatus(code) => write!(f, "Resposta HTTP {code}."),
            Self::TlsFailure => write!(f, "Falha na validacao TLS."),
            Self::Transport(code) => write!(f, "Falha de transporte WinHTTP ({code})."),
            Self::Internal => write!(f, "Falha interna na consulta de metadados."),
        }
    }
}

impl std::error::Error for MetadataError {}

/// Limites da sonda HTTP. Todos os valores sao configurÃ¡veis nos testes.
#[derive(Debug, Clone)]
pub struct MetadataOptions {
    pub resolve_timeout: Duration,
    pub connect_timeout: Duration,
    pub send_timeout: Duration,
    pub receive_timeout: Duration,
    pub total_timeout: Duration,
    pub max_redirects: usize,
    pub max_header_bytes: usize,
}

impl Default for MetadataOptions {
    fn default() -> Self {
        Self {
            resolve_timeout: Duration::from_millis(3000),
            connect_timeout: Duration::from_millis(4000),
            send_timeout: Duration::from_millis(5000),
            receive_timeout: Duration::from_millis(6000),
            total_timeout: Duration::from_millis(10000),
            max_redirects: 5,
            max_header_bytes: 32 * 1024,
        }
    }
}

impl MetadataOptions {
    fn for_tests() -> Self {
        Self {
            resolve_timeout: Duration::from_millis(1000),
            connect_timeout: Duration::from_millis(1000),
            send_timeout: Duration::from_millis(1000),
            receive_timeout: Duration::from_millis(1000),
            total_timeout: Duration::from_millis(3000),
            max_redirects: 5,
            max_header_bytes: 16 * 1024,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProbeMethod {
    Head,
    GetRange,
}

/// Metadados obtidos sem baixar o corpo. `final_url` e a URL efetivamente
/// consultada depois dos redirecionamentos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpMetadata {
    pub requested_url: String,
    pub final_url: String,
    pub status: u16,
    pub method: ProbeMethod,
    pub redirect_count: usize,
    pub content_disposition: Vec<String>,
    pub content_type: Option<String>,
}

struct Internet(Handle);
impl Internet {
    fn new(handle: Handle) -> Result<Self, MetadataError> {
        if handle.is_null() {
            Err(map_win_error(io::Error::last_os_error()))
        } else {
            Ok(Self(handle))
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

fn check(ok: i32) -> Result<(), MetadataError> {
    if ok == 0 {
        Err(map_win_error(io::Error::last_os_error()))
    } else {
        Ok(())
    }
}

fn map_win_error(error: io::Error) -> MetadataError {
    match error.raw_os_error() {
        Some(ERROR_WINHTTP_TIMEOUT) => MetadataError::Timeout,
        Some(ERROR_WINHTTP_OPERATION_CANCELLED) => MetadataError::Cancelled,
        Some(
            ERROR_WINHTTP_SECURE_CERT_DATE_INVALID
            | ERROR_WINHTTP_SECURE_CERT_CN_INVALID
            | ERROR_WINHTTP_SECURE_INVALID_CA
            | ERROR_WINHTTP_SECURE_CERT_REV_FAILED
            | ERROR_WINHTTP_SECURE_CHANNEL_ERROR
            | ERROR_WINHTTP_SECURE_INVALID_CERT
            | ERROR_WINHTTP_SECURE_CERT_REVOKED
            | ERROR_WINHTTP_SECURE_FAILURE
            | ERROR_WINHTTP_SECURE_CERT_WRONG_USAGE,
        ) => MetadataError::TlsFailure,
        Some(
            ERROR_WINHTTP_HEADER_COUNT_EXCEEDED
            | ERROR_WINHTTP_HEADER_SIZE_OVERFLOW
            | ERROR_WINHTTP_CHUNKED_HEADER_OVERFLOW,
        ) => MetadataError::HeaderTooLarge,
        Some(code) => MetadataError::Transport(code),
        None => MetadataError::Internal,
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

fn valid_url_shape(url: &url::Url) -> bool {
    matches!(url.scheme(), "http" | "https")
        && url.host_str().is_some()
        && url.username().is_empty()
        && url.password().is_none()
        && !url.host_str().is_some_and(|host| host.contains('%'))
}

fn parse_probe_url(input: &str) -> Result<url::Url, MetadataError> {
    if input.is_empty() || input.len() > MAX_PROBE_URL_LEN || input.chars().any(|c| c.is_control())
    {
        return Err(MetadataError::InvalidUrl);
    }
    let mut url = url::Url::parse(input).map_err(|_| MetadataError::InvalidUrl)?;
    if !valid_url_shape(&url) {
        return Err(MetadataError::InvalidUrl);
    }
    url.set_fragment(None);
    if url.as_str().len() > MAX_PROBE_URL_LEN {
        return Err(MetadataError::InvalidUrl);
    }
    Ok(url)
}

/// Normaliza uma URL para uso como chave de cache/single-flight, removendo o
/// fragmento e preservando integralmente caminho e parametros de consulta.
pub fn normalize_probe_url(input: &str) -> Result<String, MetadataError> {
    Ok(parse_probe_url(input)?.to_string())
}

fn host_and_port(url: &url::Url) -> Result<(String, u16), MetadataError> {
    let host = url.host_str().ok_or(MetadataError::InvalidUrl)?;
    let port = url
        .port_or_known_default()
        .ok_or(MetadataError::InvalidUrl)?;
    Ok((host.to_owned(), port))
}

fn system_resolver(host: &str, port: u16) -> io::Result<Vec<IpAddr>> {
    let literal = host.trim_matches(['[', ']']);
    if let Ok(ip) = literal.parse::<IpAddr>() {
        return Ok(vec![ip]);
    }
    let mut addresses = Vec::new();
    for address in (host, port).to_socket_addrs()? {
        let ip = address.ip();
        if !addresses.contains(&ip) {
            addresses.push(ip);
        }
    }
    Ok(addresses)
}

const DEFAULT_MAX_CONCURRENT_DNS_RESOLUTIONS: usize = 4;
const MAX_CONCURRENT_DNS_RESOLUTIONS_LIMIT: usize = 64;

struct DnsLimiterState {
    active: usize,
    limit: usize,
}

/// Limite global de resolucoes DNS auxiliares ativas. Cada consulta ocupa um
/// slot antes de criar a thread; a thread so libera o slot quando o resolvedor
/// do sistema retorna, mesmo que o worker ja tenha desistido por prazo ou
/// cancelamento. Assim threads presas no SO nao acumulam sem limite.
struct DnsLimiter {
    state: Mutex<DnsLimiterState>,
    available: Condvar,
}

struct DnsLease {
    limiter: Arc<DnsLimiter>,
}

impl Drop for DnsLease {
    fn drop(&mut self) {
        let mut state = self
            .limiter
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        state.active = state.active.saturating_sub(1);
        self.limiter.available.notify_all();
    }
}

impl DnsLimiter {
    fn new(limit: usize) -> Arc<Self> {
        Arc::new(Self {
            state: Mutex::new(DnsLimiterState {
                active: 0,
                limit: limit.clamp(1, MAX_CONCURRENT_DNS_RESOLUTIONS_LIMIT),
            }),
            available: Condvar::new(),
        })
    }

    fn set_limit(&self, limit: usize) -> usize {
        let limit = limit.clamp(1, MAX_CONCURRENT_DNS_RESOLUTIONS_LIMIT);
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        state.limit = limit;
        self.available.notify_all();
        limit
    }

    fn limit(&self) -> usize {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .limit
    }

    fn active(&self) -> usize {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .active
    }

    fn acquire(
        self: &Arc<Self>,
        deadline: Instant,
        cancel: &AtomicBool,
    ) -> Result<DnsLease, LookupError> {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        loop {
            if cancel.load(Ordering::Acquire) {
                return Err(LookupError::Cancelled);
            }
            if state.active < state.limit {
                state.active += 1;
                return Ok(DnsLease {
                    limiter: Arc::clone(self),
                });
            }
            let now = Instant::now();
            if now >= deadline {
                return Err(LookupError::Timeout);
            }
            let wait = deadline
                .saturating_duration_since(now)
                .min(Duration::from_millis(10))
                .max(Duration::from_millis(1));
            let (guard, _) = self
                .available
                .wait_timeout(state, wait)
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            state = guard;
        }
    }
}

static GLOBAL_DNS_LIMITER: OnceLock<Arc<DnsLimiter>> = OnceLock::new();

fn global_dns_limiter() -> Arc<DnsLimiter> {
    Arc::clone(
        GLOBAL_DNS_LIMITER.get_or_init(|| DnsLimiter::new(DEFAULT_MAX_CONCURRENT_DNS_RESOLUTIONS)),
    )
}

/// Configura o limite global de resolucoes DNS simultaneas (faixa 1..=64).
/// Retorna o valor efetivamente aplicado.
pub fn set_max_concurrent_dns_resolutions(limit: usize) -> usize {
    global_dns_limiter().set_limit(limit)
}

/// Limite global atualmente configurado.
pub fn max_concurrent_dns_resolutions() -> usize {
    global_dns_limiter().limit()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OriginClass {
    Public,
    LocalOrPrivate,
    Unknown,
}

type ResolverFn = dyn Fn(&str, u16) -> io::Result<Vec<IpAddr>> + Send + Sync;
type Resolver = Arc<ResolverFn>;

struct ProbeContext {
    resolver: Resolver,
    dns_limiter: Arc<DnsLimiter>,
    /// Usado apenas pelos testes para simular uma origem publica sem rede.
    #[cfg(test)]
    origin_override: Option<OriginClass>,
}

impl ProbeContext {
    fn new(resolver: Resolver) -> Self {
        Self {
            resolver,
            dns_limiter: global_dns_limiter(),
            #[cfg(test)]
            origin_override: None,
        }
    }

    #[cfg(test)]
    fn for_tests(resolver: Resolver) -> Self {
        Self {
            resolver,
            dns_limiter: DnsLimiter::new(DEFAULT_MAX_CONCURRENT_DNS_RESOLUTIONS),
            origin_override: None,
        }
    }

    #[cfg(test)]
    fn for_tests_with_origin(resolver: Resolver, origin: OriginClass) -> Self {
        Self {
            origin_override: Some(origin),
            ..Self::for_tests(resolver)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LookupError {
    Cancelled,
    Timeout,
    Failed,
}

#[derive(Debug, Clone)]
struct ValidatedOrigin {
    class: OriginClass,
    addresses: Vec<SocketAddr>,
}

/// Executa a resolucao em thread auxiliar com vaga no limitador global e
/// aguarda no maximo o menor entre `resolve_timeout` e o prazo total,
/// verificando cancelamento a cada passo. Se o limite estiver ocupado, aguarda
/// uma vaga dentro do mesmo prazo; se a resolucao presa no SO estourar o
/// prazo, o worker retorna e a thread continua contabilizada ate o SO concluir.
fn resolve_target(
    resolver: &Resolver,
    limiter: &Arc<DnsLimiter>,
    host: &str,
    port: u16,
    options: &MetadataOptions,
    deadline: Instant,
    cancel: &AtomicBool,
) -> Result<Vec<SocketAddr>, LookupError> {
    if cancel.load(Ordering::Acquire) {
        return Err(LookupError::Cancelled);
    }
    let now = Instant::now();
    if now >= deadline || options.resolve_timeout.is_zero() {
        return Err(LookupError::Timeout);
    }
    let resolve_deadline = now
        .checked_add(options.resolve_timeout)
        .map(|limit| limit.min(deadline))
        .unwrap_or(deadline);
    if resolve_deadline <= now {
        return Err(LookupError::Timeout);
    }
    let lease = limiter.acquire(resolve_deadline, cancel)?;
    let (tx, rx) = mpsc::channel();
    let resolver = Arc::clone(resolver);
    let host_owned = host.to_owned();
    thread::Builder::new()
        .name("fluxodm-dns-lookup".to_owned())
        .spawn(move || {
            let _lease = lease;
            let result = resolver(&host_owned, port);
            let _ = tx.send(result);
        })
        .map_err(|_| LookupError::Failed)?;
    loop {
        if cancel.load(Ordering::Acquire) {
            return Err(LookupError::Cancelled);
        }
        let now = Instant::now();
        let limit = resolve_deadline.min(deadline);
        if now >= limit {
            return Err(LookupError::Timeout);
        }
        let wait = limit
            .saturating_duration_since(now)
            .min(Duration::from_millis(10))
            .max(Duration::from_millis(1));
        match rx.recv_timeout(wait) {
            Ok(Ok(ips)) => {
                if cancel.load(Ordering::Acquire) {
                    return Err(LookupError::Cancelled);
                }
                let now = Instant::now();
                if now >= deadline || now >= resolve_deadline {
                    return Err(LookupError::Timeout);
                }
                let mut addresses = Vec::new();
                for ip in ips {
                    let address = SocketAddr::new(ip, port);
                    if !addresses.contains(&address) {
                        addresses.push(address);
                    }
                }
                return Ok(addresses);
            }
            Ok(Err(_)) => return Err(LookupError::Failed),
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => return Err(LookupError::Failed),
        }
    }
}

/// Classifica um conjunto de enderecos. Respostas mistas (publicos e nao
/// publicos) sao `Unknown`, nunca uma origem privada confiavel.
fn classify_addresses(addresses: &[SocketAddr]) -> OriginClass {
    let mut public = false;
    let mut non_public = false;
    for address in addresses {
        if is_public_ip(address.ip()) {
            public = true;
        } else {
            non_public = true;
        }
    }
    match (public, non_public) {
        (true, false) => OriginClass::Public,
        (false, true) => OriginClass::LocalOrPrivate,
        _ => OriginClass::Unknown,
    }
}

fn classify_origin(
    url: &url::Url,
    context: &ProbeContext,
    options: &MetadataOptions,
    deadline: Instant,
    cancel: &AtomicBool,
) -> Result<ValidatedOrigin, MetadataError> {
    let (host, port) = host_and_port(url).map_err(|_| MetadataError::InvalidUrl)?;
    let addresses = resolve_target(
        &context.resolver,
        &context.dns_limiter,
        &host,
        port,
        options,
        deadline,
        cancel,
    )
    .map_err(|error| match error {
        LookupError::Cancelled => MetadataError::Cancelled,
        LookupError::Timeout => MetadataError::Timeout,
        LookupError::Failed => MetadataError::OriginUnverified,
    })?;
    if addresses.is_empty() {
        return Err(MetadataError::OriginUnverified);
    }
    let class = classify_addresses(&addresses);
    #[cfg(test)]
    let class = context.origin_override.unwrap_or(class);
    if class == OriginClass::Unknown {
        return Err(MetadataError::OriginUnverified);
    }
    Ok(ValidatedOrigin { class, addresses })
}

fn check_redirect_target(
    target: &url::Url,
    origin: OriginClass,
    context: &ProbeContext,
    options: &MetadataOptions,
    deadline: Instant,
    cancel: &AtomicBool,
) -> Result<ValidatedOrigin, MetadataError> {
    let (host, port) = host_and_port(target).map_err(|_| MetadataError::RedirectInvalid)?;
    let addresses = resolve_target(
        &context.resolver,
        &context.dns_limiter,
        &host,
        port,
        options,
        deadline,
        cancel,
    )
    .map_err(|error| match error {
        LookupError::Cancelled => MetadataError::Cancelled,
        LookupError::Timeout => MetadataError::Timeout,
        LookupError::Failed => MetadataError::RedirectUnverified,
    })?;
    if addresses.is_empty() {
        return Err(MetadataError::RedirectUnverified);
    }
    let class = classify_addresses(&addresses);
    match class {
        OriginClass::Public => Ok(ValidatedOrigin {
            class: OriginClass::Public,
            addresses,
        }),
        OriginClass::LocalOrPrivate => match origin {
            OriginClass::Public => Err(MetadataError::RedirectBlockedTarget),
            OriginClass::LocalOrPrivate => Ok(ValidatedOrigin {
                class: OriginClass::LocalOrPrivate,
                addresses,
            }),
            OriginClass::Unknown => Err(MetadataError::RedirectUnverified),
        },
        // Resultado misto (ou vazio) nunca e tratado como origem privada
        // confiavel; origem publica recebe bloqueio explicito.
        OriginClass::Unknown => match origin {
            OriginClass::Public => Err(MetadataError::RedirectBlockedTarget),
            _ => Err(MetadataError::RedirectUnverified),
        },
    }
}

fn v4_from_parts(hi: u16, lo: u16) -> Ipv4Addr {
    Ipv4Addr::new((hi >> 8) as u8, hi as u8, (lo >> 8) as u8, lo as u8)
}

fn is_public_v4(ip: Ipv4Addr) -> bool {
    let o = ip.octets();
    let blocked = o[0] == 0
        || o[0] == 10
        || (o[0] == 100 && (o[1] & 0xc0) == 64)
        || o[0] == 127
        || (o[0] == 169 && o[1] == 254)
        || (o[0] == 172 && (o[1] & 0xf0) == 16)
        || (o[0] == 192 && o[1] == 0 && (o[2] == 0 || o[2] == 2))
        || (o[0] == 192 && o[1] == 88 && o[2] == 99)
        || (o[0] == 192 && o[1] == 168)
        || (o[0] == 198 && (o[1] & 0xfe) == 18)
        || (o[0] == 198 && o[1] == 51 && o[2] == 100)
        || (o[0] == 203 && o[1] == 0 && o[2] == 113)
        || o[0] >= 224;
    !blocked
}

fn is_public_v6(ip: Ipv6Addr) -> bool {
    let s = ip.segments();
    if ip == Ipv6Addr::UNSPECIFIED || ip == Ipv6Addr::LOCALHOST {
        return false;
    }
    // IPv4 mapeado (::ffff:0:0/96): classifica o IPv4 embutido.
    if s[..5] == [0, 0, 0, 0, 0] && s[5] == 0xffff {
        return is_public_v4(v4_from_parts(s[6], s[7]));
    }
    // IPv4 compativel/depreciado (::/96) e nao-publico.
    if s[..6] == [0, 0, 0, 0, 0, 0] {
        return false;
    }
    // NAT64 bem conhecido (64:ff9b::/96): classifica o IPv4 embutido.
    if s[0] == 0x0064 && s[1] == 0xff9b && s[2..6] == [0, 0, 0, 0] {
        return is_public_v4(v4_from_parts(s[6], s[7]));
    }
    // NAT64 de uso local, 6to4, Teredo, documentacao, benchmarking e ORCHID.
    if (s[0] == 0x0064 && s[1] == 0xff9b && s[2] == 0x0001)
        || s[0] == 0x2002
        || (s[0] == 0x2001 && s[1] == 0x0000)
        || (s[0] == 0x2001 && s[1] == 0x0db8)
        || (s[0] == 0x2001 && s[1] == 0x0002 && s[2] == 0)
        || (s[0] == 0x2001 && matches!(s[1] & 0xfff0, 0x0010 | 0x0020))
        || (s[0] == 0x3fff && (s[1] & 0xf000) == 0)
        || (s[0] == 0x0100 && s[1..4] == [0, 0, 0])
    {
        return false;
    }
    // ULA, link-local, site-local, multicast e fora do unicast global 2000::/3.
    if (s[0] & 0xfe00) == 0xfc00
        || (s[0] & 0xffc0) == 0xfe80
        || (s[0] & 0xffc0) == 0xfec0
        || (s[0] & 0xff00) == 0xff00
    {
        return false;
    }
    (s[0] & 0xe000) == 0x2000
}

/// Classifica um IP como roteavel publicamente. Qualquer faixa privada,
/// loopback, link-local, CGNAT, documentacao, multicast ou reservada retorna
/// `false`.
pub fn is_public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => is_public_v4(ip),
        IpAddr::V6(ip) => is_public_v6(ip),
    }
}

fn next_redirect_url(
    base: &url::Url,
    location: Option<&str>,
    redirects_followed: usize,
    options: &MetadataOptions,
    visited: &mut HashSet<String>,
    origin: OriginClass,
    context: &ProbeContext,
    deadline: Instant,
    cancel: &AtomicBool,
) -> Result<(url::Url, ValidatedOrigin), MetadataError> {
    let raw = location.ok_or(MetadataError::RedirectMissingLocation)?;
    if redirects_followed >= options.max_redirects {
        return Err(MetadataError::RedirectLimit);
    }
    let location = raw.trim_matches([' ', '\t']);
    if location.is_empty() || location.chars().any(|c| c.is_control() || c == '\u{7f}') {
        return Err(MetadataError::RedirectInvalid);
    }
    let mut target = base
        .join(location)
        .map_err(|_| MetadataError::RedirectInvalid)?;
    if !valid_url_shape(&target) {
        return Err(MetadataError::RedirectInvalid);
    }
    if base.scheme() == "https" && target.scheme() == "http" {
        return Err(MetadataError::RedirectInvalid);
    }
    target.set_fragment(None);
    if target.as_str().len() > MAX_PROBE_URL_LEN {
        return Err(MetadataError::RedirectInvalid);
    }
    let key = target.as_str().to_owned();
    if visited.contains(&key) {
        return Err(MetadataError::RedirectLoop);
    }
    let target_origin = check_redirect_target(&target, origin, context, options, deadline, cancel)?;
    visited.insert(key);
    Ok((target, target_origin))
}

#[derive(Debug, Default)]
struct ParsedHeaders {
    content_disposition: Vec<String>,
    content_type: Option<String>,
    location: Option<String>,
}

fn parse_raw_headers(raw: &str) -> ParsedHeaders {
    let mut fields: Vec<(String, String)> = Vec::new();
    for line in raw.split("\r\n") {
        if line.is_empty() || line.starts_with("HTTP/") {
            continue;
        }
        if line.starts_with(' ') || line.starts_with('\t') {
            if let Some((_, value)) = fields.last_mut() {
                value.push(' ');
                value.push_str(line.trim());
            }
            continue;
        }
        if let Some((name, value)) = line.split_once(':') {
            fields.push((name.trim().to_ascii_lowercase(), value.trim().to_owned()));
        }
    }
    let mut parsed = ParsedHeaders::default();
    for (name, value) in fields {
        match name.as_str() {
            "content-disposition" if !value.is_empty() => {
                parsed.content_disposition.push(value);
            }
            "content-type" if parsed.content_type.is_none() && !value.is_empty() => {
                parsed.content_type = Some(value);
            }
            "location" if parsed.location.is_none() && !value.is_empty() => {
                parsed.location = Some(value);
            }
            _ => {}
        }
    }
    parsed
}

struct RawResponse {
    status: u16,
    headers: ParsedHeaders,
}

unsafe fn query_status(request: Handle) -> Result<u16, MetadataError> {
    let mut status = 0u32;
    let mut len = 4u32;
    let ok = WinHttpQueryHeaders(
        request,
        WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
        null(),
        (&mut status as *mut u32).cast(),
        &mut len,
        null_mut(),
    );
    if ok == 0 {
        let error = io::Error::last_os_error();
        if error.raw_os_error() == Some(ERROR_WINHTTP_HEADER_NOT_FOUND) {
            return Err(MetadataError::Internal);
        }
        return Err(map_win_error(error));
    }
    u16::try_from(status).map_err(|_| MetadataError::Internal)
}

unsafe fn query_raw_headers(
    request: Handle,
    max_header_bytes: usize,
) -> Result<String, MetadataError> {
    let words = (max_header_bytes / 2).saturating_add(1).max(1);
    let mut buffer = vec![0u16; words];
    let mut len = (buffer.len() * 2) as u32;
    let ok = WinHttpQueryHeaders(
        request,
        WINHTTP_QUERY_RAW_HEADERS_CRLF,
        null(),
        buffer.as_mut_ptr().cast(),
        &mut len,
        null_mut(),
    );
    if ok == 0 {
        let error = io::Error::last_os_error();
        if error.raw_os_error() == Some(ERROR_INSUFFICIENT_BUFFER) {
            return Err(MetadataError::HeaderTooLarge);
        }
        return Err(map_win_error(error));
    }
    let mut units = (len as usize / 2).min(buffer.len());
    while units > 0 && buffer[units - 1] == 0 {
        units -= 1;
    }
    if units.saturating_mul(2) > max_header_bytes.saturating_add(1) {
        return Err(MetadataError::HeaderTooLarge);
    }
    Ok(String::from_utf16_lossy(&buffer[..units]))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AsyncEvent {
    Sent,
    Headers,
    Error(u32),
}

#[repr(C)]
struct WinHttpAsyncResult {
    result: usize,
    error: u32,
}

// O contexto e um ID monotono, nao um ponteiro para memoria do worker.
// Callbacks tardios apos WinHttpCloseHandle encontram a entrada removida;
// nunca acessam memoria liberada nem usam o HINTERNET recebido.
fn async_callbacks() -> &'static Mutex<HashMap<usize, mpsc::Sender<AsyncEvent>>> {
    static CALLBACKS: OnceLock<Mutex<HashMap<usize, mpsc::Sender<AsyncEvent>>>> = OnceLock::new();
    CALLBACKS.get_or_init(|| Mutex::new(HashMap::new()))
}

unsafe extern "system" fn winhttp_callback(
    _handle: Handle,
    context: usize,
    status: u32,
    info: Handle,
    len: u32,
) {
    let event = match status {
        WINHTTP_CALLBACK_STATUS_SENDREQUEST_COMPLETE => AsyncEvent::Sent,
        WINHTTP_CALLBACK_STATUS_HEADERS_AVAILABLE => AsyncEvent::Headers,
        WINHTTP_CALLBACK_STATUS_REQUEST_ERROR => {
            if info.is_null() || (len as usize) < std::mem::size_of::<WinHttpAsyncResult>() {
                return;
            }
            // SAFETY: WinHTTP fornece WINHTTP_ASYNC_RESULT durante o callback.
            let result = unsafe { info.cast::<WinHttpAsyncResult>().read_unaligned() };
            AsyncEvent::Error(result.error)
        }
        _ => return,
    };
    if let Ok(callbacks) = async_callbacks().lock() {
        if let Some(sender) = callbacks.get(&context) {
            let _ = sender.send(event);
        }
    }
}

struct AsyncSubscription {
    id: usize,
    receiver: mpsc::Receiver<AsyncEvent>,
}

impl AsyncSubscription {
    fn new() -> Result<Self, MetadataError> {
        static NEXT: AtomicUsize = AtomicUsize::new(1);
        let mut id = NEXT.load(Ordering::Relaxed);
        loop {
            let next = id.checked_add(1).ok_or(MetadataError::Internal)?;
            match NEXT.compare_exchange_weak(id, next, Ordering::Relaxed, Ordering::Relaxed) {
                Ok(_) => break,
                Err(current) => id = current,
            }
        }
        let (sender, receiver) = mpsc::channel();
        async_callbacks()
            .lock()
            .map_err(|_| MetadataError::Internal)?
            .insert(id, sender);
        Ok(Self { id, receiver })
    }

    fn wait(
        &self,
        expected: AsyncEvent,
        deadline: Instant,
        cancel: &AtomicBool,
    ) -> Result<(), MetadataError> {
        loop {
            if cancel.load(Ordering::Acquire) {
                return Err(MetadataError::Cancelled);
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(MetadataError::Timeout);
            }
            match self
                .receiver
                .recv_timeout(remaining.min(Duration::from_millis(10)))
            {
                Ok(AsyncEvent::Error(error)) => {
                    return Err(map_win_error(io::Error::from_raw_os_error(error as i32)));
                }
                Ok(event) if event == expected => return Ok(()),
                Ok(_) => return Err(MetadataError::Internal),
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => return Err(MetadataError::Internal),
            }
        }
    }
}

impl Drop for AsyncSubscription {
    fn drop(&mut self) {
        if let Ok(mut callbacks) = async_callbacks().lock() {
            callbacks.remove(&self.id);
        }
    }
}

const PROXY_IO_POLL: Duration = Duration::from_millis(20);
/// Maximo de conexoes ainda NAO autenticadas atendidas ao mesmo tempo pelo
/// proxy local (rev4, M1). Conexoes excedentes sao fechadas imediatamente.
const MAX_PRE_AUTH_HANDLERS: usize = 8;
/// Prazo para o cliente enviar o cabecalho da requisicao antes de se
/// autenticar (rev4, M1). O WinHTTP envia o cabecalho de imediato em loopback.
const PROXY_PRE_AUTH_HEAD_TIMEOUT: Duration = Duration::from_millis(1500);

/// Vaga de atendimento pre-autenticacao. Liberada ao autenticar, ao encerrar o
/// handler ou ao ser descartada (inclusive em panic).
struct PreAuthSlot<'a> {
    counter: &'a std::sync::atomic::AtomicUsize,
    held: bool,
}

impl<'a> PreAuthSlot<'a> {
    fn try_acquire(counter: &'a std::sync::atomic::AtomicUsize, max: usize) -> Option<Self> {
        let mut current = counter.load(Ordering::Acquire);
        loop {
            if current >= max {
                return None;
            }
            match counter.compare_exchange_weak(
                current,
                current + 1,
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(_) => {
                    return Some(Self {
                        counter,
                        held: true,
                    })
                }
                Err(observed) => current = observed,
            }
        }
    }

    fn release(&mut self) {
        if self.held {
            self.held = false;
            self.counter.fetch_sub(1, Ordering::AcqRel);
        }
    }
}

impl Drop for PreAuthSlot<'_> {
    fn drop(&mut self) {
        self.release();
    }
}
const MAX_PROXY_HEAD_BYTES: usize = 64 * 1024;
const PROXY_AUTH_USERNAME: &str = "fluxodm";
const PROXY_AUTH_HEADER: &[u8] = b"proxy-authorization";
const PROXY_CONNECTION_HEADER: &[u8] = b"proxy-connection";

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &byte in bytes {
        out.push(HEX[(byte >> 4) as usize] as char);
        out.push(HEX[(byte & 0x0f) as usize] as char);
    }
    out
}

#[path = "http_base64.rs"]
mod http_base64;
use http_base64::base64_encode;

fn generate_proxy_password() -> Result<String, MetadataError> {
    let rng = SystemRandom::new();
    let mut token = [0u8; 32];
    rng.fill(&mut token).map_err(|_| MetadataError::Internal)?;
    Ok(hex_encode(&token))
}

fn expected_proxy_credential(password: &str) -> Vec<u8> {
    let plain = format!("{PROXY_AUTH_USERNAME}:{password}");
    base64_encode(plain.as_bytes()).into_bytes()
}

/// Comparacao sem retorno antecipado; o comprimento esperado e fixo e o
/// conteudo do token nunca e exposto por tempo de comparacao.
fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    let max_len = left.len().max(right.len());
    let mut diff = u8::from(left.len() != right.len());
    for index in 0..max_len {
        let a = *left.get(index).unwrap_or(&0);
        let b = *right.get(index).unwrap_or(&0);
        diff |= a ^ b;
    }
    diff == 0
}

fn trim_ascii(mut bytes: &[u8]) -> &[u8] {
    while let Some((first, rest)) = bytes.split_first() {
        if first.is_ascii_whitespace() {
            bytes = rest;
        } else {
            break;
        }
    }
    while let Some((last, rest)) = bytes.split_last() {
        if last.is_ascii_whitespace() {
            bytes = rest;
        } else {
            break;
        }
    }
    bytes
}

fn find_crlf(bytes: &[u8]) -> Option<usize> {
    bytes.windows(2).position(|window| window == b"\r\n")
}

fn header_name_is(line: &[u8], expected: &[u8]) -> bool {
    let name_end = line.iter().position(|&b| b == b':').unwrap_or(line.len());
    line[..name_end].eq_ignore_ascii_case(expected)
}

/// Valida exatamente um `Proxy-Authorization: Basic ...` contra a credencial
/// efemera. Duplicatas ou esquema diferente sao rejeitados.
fn proxy_authorization_valid(head: &[u8], first_end: usize, expected_credential: &[u8]) -> bool {
    let mut authorization: Option<&[u8]> = None;
    let mut start = first_end + 2;
    while start < head.len() {
        let Some(relative_end) = find_crlf(&head[start..]) else {
            break;
        };
        let end = start + relative_end;
        if end == start {
            break;
        }
        let line = &head[start..end];
        if header_name_is(line, PROXY_AUTH_HEADER) {
            if authorization.is_some() {
                return false;
            }
            if let Some(colon) = line.iter().position(|&b| b == b':') {
                authorization = Some(trim_ascii(&line[colon + 1..]));
            } else {
                return false;
            }
        }
        start = end + 2;
    }
    let Some(value) = authorization else {
        return false;
    };
    if value.len() < 6 || !value[..6].eq_ignore_ascii_case(b"basic ") {
        return false;
    }
    constant_time_eq(trim_ascii(&value[6..]), expected_credential)
}

/// Reconstroi os cabecalhos HTTP sem `Proxy-Authorization` (e sem
/// `Proxy-Connection`, hop-by-hop do proxy), preservando o restante.
fn forwarded_http_headers(head: &[u8], first_end: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(head.len());
    let mut start = first_end + 2;
    while start < head.len() {
        let Some(relative_end) = find_crlf(&head[start..]) else {
            break;
        };
        let end = start + relative_end;
        if end == start {
            out.extend_from_slice(b"\r\n");
            break;
        }
        let line = &head[start..end];
        if !header_name_is(line, PROXY_AUTH_HEADER)
            && !header_name_is(line, PROXY_CONNECTION_HEADER)
        {
            out.extend_from_slice(line);
            out.extend_from_slice(b"\r\n");
        }
        start = end + 2;
    }
    if !out.ends_with(b"\r\n\r\n") {
        out.extend_from_slice(b"\r\n");
    }
    out
}

fn write_proxy_auth_required(
    stream: &mut TcpStream,
    deadline: Instant,
    cancel: &AtomicBool,
    stop: &AtomicBool,
) {
    let _ = write_all_bounded(
        stream,
        b"HTTP/1.1 407 Proxy Authentication Required\r\nProxy-Authenticate: Basic realm=\"fluxodm\"\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        deadline,
        cancel,
        stop,
    );
}

fn io_would_retry(kind: io::ErrorKind) -> bool {
    matches!(
        kind,
        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut | io::ErrorKind::Interrupted
    )
}

fn write_all_bounded(
    stream: &mut TcpStream,
    mut bytes: &[u8],
    deadline: Instant,
    cancel: &AtomicBool,
    stop: &AtomicBool,
) -> bool {
    let _ = stream.set_write_timeout(Some(PROXY_IO_POLL));
    while !bytes.is_empty() {
        if stop.load(Ordering::Acquire)
            || cancel.load(Ordering::Acquire)
            || Instant::now() >= deadline
        {
            return false;
        }
        match stream.write(bytes) {
            Ok(0) => return false,
            Ok(written) => bytes = &bytes[written..],
            Err(error) if io_would_retry(error.kind()) => continue,
            Err(_) => return false,
        }
    }
    true
}

fn read_proxy_head(
    stream: &mut TcpStream,
    deadline: Instant,
    cancel: &AtomicBool,
    stop: &AtomicBool,
) -> Option<(Vec<u8>, Vec<u8>)> {
    let _ = stream.set_read_timeout(Some(PROXY_IO_POLL));
    let mut data = Vec::new();
    let mut buffer = [0u8; 2048];
    loop {
        if stop.load(Ordering::Acquire)
            || cancel.load(Ordering::Acquire)
            || Instant::now() >= deadline
        {
            return None;
        }
        match stream.read(&mut buffer) {
            Ok(0) => return None,
            Ok(count) => {
                data.extend_from_slice(&buffer[..count]);
                if let Some(position) = data.windows(4).position(|window| window == b"\r\n\r\n") {
                    let end = position + 4;
                    return Some((data[..end].to_vec(), data[end..].to_vec()));
                }
                if data.len() > MAX_PROXY_HEAD_BYTES {
                    return None;
                }
            }
            Err(error) if io_would_retry(error.kind()) => continue,
            Err(_) => return None,
        }
    }
}

/// Conexao TCP nao bloqueante (Winsock) com espera cancelavel (rev4, C1).
///
/// `TcpStream::connect_timeout` nao pode ser retomado: ao expirar descarta o
/// socket, entao dividir a espera em fatias reiniciava o handshake TCP a cada
/// fatia e impedia conexoes com latencia maior que a fatia; um erro imediato
/// (recusa, rede inalcancavel) fazia o laco girar ate o timeout. Aqui o socket
/// e criado uma unica vez por endereco, o `connect` e iniciado em modo nao
/// bloqueante e a espera usa `select` em fatias curtas, verificando
/// cancelamento, encerramento e prazo sem interromper o handshake em curso.
mod winsock_connect {
    use std::{
        net::{SocketAddr, TcpStream},
        os::windows::io::{FromRawSocket, RawSocket},
        ptr::null_mut,
        sync::{
            atomic::{AtomicBool, Ordering},
            Once,
        },
        time::{Duration, Instant},
    };

    type Socket = usize;

    const INVALID_SOCKET: Socket = usize::MAX;
    const AF_INET: i32 = 2;
    const AF_INET6: i32 = 23;
    const SOCK_STREAM: i32 = 1;
    const IPPROTO_TCP: i32 = 6;
    /// `FIONBIO` (`_IOW('f', 126, u_long)`).
    const FIONBIO: i32 = 0x8004_667Eu32 as i32;
    const SOL_SOCKET: i32 = 0xFFFF;
    const SO_ERROR: i32 = 0x1007;
    const WSAEWOULDBLOCK: i32 = 10035;
    const FD_SETSIZE: usize = 64;
    /// Granularidade da espera: define a latencia maxima de cancelamento.
    const WAIT_SLICE: Duration = Duration::from_millis(20);

    #[repr(C)]
    struct FdSet {
        fd_count: u32,
        fd_array: [Socket; FD_SETSIZE],
    }

    impl FdSet {
        fn single(socket: Socket) -> Self {
            let mut fd_array = [0; FD_SETSIZE];
            fd_array[0] = socket;
            Self {
                fd_count: 1,
                fd_array,
            }
        }
    }

    #[repr(C)]
    struct Timeval {
        tv_sec: i32,
        tv_usec: i32,
    }

    #[link(name = "ws2_32")]
    extern "system" {
        fn WSAStartup(version: u16, data: *mut u8) -> i32;
        fn WSAGetLastError() -> i32;
        fn socket(af: i32, kind: i32, protocol: i32) -> Socket;
        fn closesocket(s: Socket) -> i32;
        fn ioctlsocket(s: Socket, cmd: i32, argp: *mut u32) -> i32;
        fn connect(s: Socket, name: *const u8, namelen: i32) -> i32;
        fn select(
            nfds: i32,
            readfds: *mut FdSet,
            writefds: *mut FdSet,
            exceptfds: *mut FdSet,
            timeout: *const Timeval,
        ) -> i32;
        fn getsockopt(
            s: Socket,
            level: i32,
            optname: i32,
            optval: *mut u8,
            optlen: *mut i32,
        ) -> i32;
    }

    pub(super) enum Outcome {
        /// Handshake concluido; o `TcpStream` assume a propriedade do socket.
        Connected(TcpStream),
        /// Cancelamento ou encerramento solicitado durante a espera.
        Aborted,
        /// Erro imediato ou limite deste endereco atingido; tentar o proximo.
        Failed,
    }

    /// Dono exclusivo de um SOCKET: fecha em qualquer saida (erro, aborto,
    /// panic) e so abre mao do socket em `into_raw`.
    struct OwnedSocket(Socket);

    impl OwnedSocket {
        fn into_raw(self) -> Socket {
            let raw = self.0;
            std::mem::forget(self);
            raw
        }
    }

    impl Drop for OwnedSocket {
        fn drop(&mut self) {
            // SAFETY: `self.0` e um SOCKET valido criado por `socket()` e ainda
            // nao fechado; `into_raw` impede o fechamento duplo via `forget`.
            unsafe {
                closesocket(self.0);
            }
        }
    }

    fn ensure_winsock() {
        static INIT: Once = Once::new();
        INIT.call_once(|| {
            // WSADATA ocupa 408 bytes em x64; 512 bytes alinhados em 8 bastam.
            let mut data = [0u64; 64];
            // SAFETY: buffer valido e maior que WSADATA. A contagem de
            // referencias do WSAStartup e compartilhada com a biblioteca
            // padrao; nao ha WSACleanup (o processo mantem o Winsock ativo).
            unsafe {
                let _ = WSAStartup(0x0202, data.as_mut_ptr().cast());
            }
        });
    }

    /// Codifica `SOCKADDR_IN` (16 bytes) ou `SOCKADDR_IN6` (28 bytes).
    fn encode_sockaddr(address: &SocketAddr) -> ([u8; 28], i32, i32) {
        let mut buffer = [0u8; 28];
        match address {
            SocketAddr::V4(v4) => {
                buffer[0..2].copy_from_slice(&(AF_INET as u16).to_ne_bytes());
                buffer[2..4].copy_from_slice(&v4.port().to_be_bytes());
                buffer[4..8].copy_from_slice(&v4.ip().octets());
                (buffer, 16, AF_INET)
            }
            SocketAddr::V6(v6) => {
                buffer[0..2].copy_from_slice(&(AF_INET6 as u16).to_ne_bytes());
                buffer[2..4].copy_from_slice(&v6.port().to_be_bytes());
                // sin6_flowinfo (4..8) permanece 0.
                buffer[8..24].copy_from_slice(&v6.ip().octets());
                buffer[24..28].copy_from_slice(&v6.scope_id().to_ne_bytes());
                (buffer, 28, AF_INET6)
            }
        }
    }

    /// Conecta a `address` sem reiniciar o handshake. Retorna `Failed` assim
    /// que o erro for imediato ou `limit` for atingido; retorna `Aborted` em
    /// no maximo `WAIT_SLICE` apos `cancel`/`stop`.
    pub(super) fn connect_cancellable(
        address: &SocketAddr,
        limit: Instant,
        cancel: &AtomicBool,
        stop: &AtomicBool,
    ) -> Outcome {
        ensure_winsock();
        let (sockaddr, sockaddr_len, family) = encode_sockaddr(address);
        // SAFETY: todas as chamadas recebem ponteiros para valores locais que
        // vivem ate o fim do bloco; o SOCKET pertence ao `OwnedSocket`, que o
        // fecha em qualquer retorno antecipado; o socket so e entregue ao
        // `TcpStream` apos o handshake concluido e o retorno ao modo bloqueante.
        unsafe {
            let raw = socket(family, SOCK_STREAM, IPPROTO_TCP);
            if raw == INVALID_SOCKET {
                return Outcome::Failed;
            }
            let owned = OwnedSocket(raw);
            let mut mode: u32 = 1;
            if ioctlsocket(raw, FIONBIO, &mut mode) != 0 {
                return Outcome::Failed;
            }
            if connect(raw, sockaddr.as_ptr(), sockaddr_len) != 0 {
                if WSAGetLastError() != WSAEWOULDBLOCK {
                    return Outcome::Failed;
                }
                loop {
                    if stop.load(Ordering::Acquire) || cancel.load(Ordering::Acquire) {
                        return Outcome::Aborted;
                    }
                    let now = Instant::now();
                    if now >= limit {
                        return Outcome::Failed;
                    }
                    let slice = limit.saturating_duration_since(now).min(WAIT_SLICE);
                    let timeout = Timeval {
                        tv_sec: slice.as_secs() as i32,
                        tv_usec: slice.subsec_micros() as i32,
                    };
                    let mut writable = FdSet::single(raw);
                    let mut failed = FdSet::single(raw);
                    let ready = select(0, null_mut(), &mut writable, &mut failed, &timeout);
                    if ready < 0 {
                        return Outcome::Failed;
                    }
                    if ready == 0 {
                        continue;
                    }
                    let mut error: i32 = 0;
                    let mut size: i32 = std::mem::size_of::<i32>() as i32;
                    let queried = getsockopt(
                        raw,
                        SOL_SOCKET,
                        SO_ERROR,
                        (&mut error as *mut i32).cast(),
                        &mut size,
                    );
                    if queried != 0 || error != 0 || writable.fd_count == 0 {
                        return Outcome::Failed;
                    }
                    break;
                }
            }
            mode = 0;
            if ioctlsocket(raw, FIONBIO, &mut mode) != 0 {
                return Outcome::Failed;
            }
            Outcome::Connected(TcpStream::from_raw_socket(owned.into_raw() as RawSocket))
        }
    }
}

fn connect_pinned(
    addresses: &[SocketAddr],
    connect_timeout: Duration,
    deadline: Instant,
    cancel: &AtomicBool,
    stop: &AtomicBool,
) -> Option<TcpStream> {
    // Tenta cada endereco ja validado, na ordem, uma unica vez. O limite por
    // endereco e connect_timeout (ou o prazo total restante, se menor). Erro
    // imediato passa ao proximo endereco sem repeticao; o handshake em curso
    // nunca e reiniciado (rev4, C1). Somente os enderecos validados sao usados.
    for address in addresses {
        if stop.load(Ordering::Acquire) || cancel.load(Ordering::Acquire) {
            return None;
        }
        let now = Instant::now();
        if now >= deadline {
            return None;
        }
        let limit = now
            .checked_add(connect_timeout)
            .map_or(deadline, |limit| limit.min(deadline));
        match winsock_connect::connect_cancellable(address, limit, cancel, stop) {
            winsock_connect::Outcome::Connected(stream) => {
                let _ = stream.set_nodelay(true);
                return Some(stream);
            }
            winsock_connect::Outcome::Aborted => return None,
            winsock_connect::Outcome::Failed => continue,
        }
    }
    None
}

fn relay_direction(
    mut from: TcpStream,
    mut to: TcpStream,
    deadline: Instant,
    cancel: &AtomicBool,
    stop: &AtomicBool,
) {
    let _ = from.set_read_timeout(Some(PROXY_IO_POLL));
    let mut buffer = [0u8; 8192];
    loop {
        if stop.load(Ordering::Acquire)
            || cancel.load(Ordering::Acquire)
            || Instant::now() >= deadline
        {
            let _ = from.shutdown(Shutdown::Both);
            let _ = to.shutdown(Shutdown::Both);
            return;
        }
        match from.read(&mut buffer) {
            Ok(0) => {
                let _ = to.shutdown(Shutdown::Write);
                return;
            }
            Ok(count) => {
                if !write_all_bounded(&mut to, &buffer[..count], deadline, cancel, stop) {
                    let _ = from.shutdown(Shutdown::Both);
                    let _ = to.shutdown(Shutdown::Both);
                    return;
                }
            }
            Err(error) if io_would_retry(error.kind()) => continue,
            Err(_) => {
                let _ = from.shutdown(Shutdown::Both);
                let _ = to.shutdown(Shutdown::Both);
                return;
            }
        }
    }
}

fn relay_bidirectional(
    client: TcpStream,
    target: TcpStream,
    deadline: Instant,
    cancel: &AtomicBool,
    stop: &AtomicBool,
) {
    let (Ok(client_read), Ok(target_write)) = (client.try_clone(), target.try_clone()) else {
        return;
    };
    thread::scope(|scope| {
        scope.spawn(|| {
            relay_direction(client_read, target_write, deadline, cancel, stop);
        });
        relay_direction(target, client, deadline, cancel, stop);
    });
}

fn authority_matches(authority: &str, expected_host: &str, expected_port: u16) -> bool {
    if authority.contains(['@', '/', '?', '#']) {
        return false;
    }
    let (host, port) = if let Some(rest) = authority.strip_prefix('[') {
        let Some((host, after)) = rest.split_once(']') else {
            return false;
        };
        let port = match after.strip_prefix(':') {
            Some(port) => match port.parse::<u16>() {
                Ok(port) => port,
                Err(_) => return false,
            },
            None if after.is_empty() => 443,
            None => return false,
        };
        (host.to_owned(), port)
    } else {
        let Some((host, port)) = authority.rsplit_once(':') else {
            return false;
        };
        let Ok(port) = port.parse::<u16>() else {
            return false;
        };
        (host.to_owned(), port)
    };
    host.trim_matches(['[', ']'])
        .eq_ignore_ascii_case(expected_host)
        && port == expected_port
}

fn handle_proxy_connection(
    mut client: TcpStream,
    expected_host: &str,
    expected_port: u16,
    expected_credential: &[u8],
    https: bool,
    target_addresses: &[SocketAddr],
    connect_timeout: Duration,
    deadline: Instant,
    cancel: &AtomicBool,
    stop: &AtomicBool,
    mut slot: PreAuthSlot<'_>,
    pre_auth_timeout: Duration,
) {
    // Antes da autenticacao o cabecalho precisa chegar em prazo curto, para
    // que conexoes ociosas nao ocupem vagas ate o prazo total (rev4, M1).
    let pre_auth_deadline = Instant::now()
        .checked_add(pre_auth_timeout)
        .map_or(deadline, |limit| limit.min(deadline));
    let Some((head, rest)) = read_proxy_head(&mut client, pre_auth_deadline, cancel, stop) else {
        return;
    };
    let Some(first_end) = head.windows(2).position(|window| window == b"\r\n") else {
        return;
    };
    let first_line = String::from_utf8_lossy(&head[..first_end]);
    let mut parts = first_line.split_whitespace();
    let (Some(method), Some(request_target), Some(version)) =
        (parts.next(), parts.next(), parts.next())
    else {
        return;
    };
    if !version.starts_with("HTTP/") {
        return;
    }
    if !proxy_authorization_valid(&head, first_end, expected_credential) {
        write_proxy_auth_required(&mut client, deadline, cancel, stop);
        return;
    }
    // Autenticado: a vaga pre-autenticacao volta ao conjunto (o token so e
    // conhecido pelo WinHTTP deste intercambio).
    slot.release();
    if https {
        if method != "CONNECT" || !authority_matches(request_target, expected_host, expected_port) {
            return;
        }
        let Some(mut target) =
            connect_pinned(target_addresses, connect_timeout, deadline, cancel, stop)
        else {
            let _ = write_all_bounded(
                &mut client,
                b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                deadline,
                cancel,
                stop,
            );
            return;
        };
        if !write_all_bounded(
            &mut client,
            b"HTTP/1.1 200 Connection Established\r\n\r\n",
            deadline,
            cancel,
            stop,
        ) {
            return;
        }
        if !rest.is_empty() && !write_all_bounded(&mut target, &rest, deadline, cancel, stop) {
            return;
        }
        // A TLS (SNI, certificados e hostname) continua sendo feita ponta a
        // ponta pelo WinHTTP atraves deste tunel opaco.
        relay_bidirectional(client, target, deadline, cancel, stop);
        return;
    }
    if method != "HEAD" && method != "GET" {
        return;
    }
    let Ok(absolute) = url::Url::parse(request_target) else {
        return;
    };
    if absolute.scheme() != "http" {
        return;
    }
    let Some(host) = absolute.host_str() else {
        return;
    };
    let port = absolute.port_or_known_default().unwrap_or(80);
    if !host
        .trim_matches(['[', ']'])
        .eq_ignore_ascii_case(expected_host)
        || port != expected_port
    {
        return;
    }
    let mut origin_form = absolute.path().to_owned();
    if origin_form.is_empty() {
        origin_form.push('/');
    }
    if let Some(query) = absolute.query() {
        origin_form.push('?');
        origin_form.push_str(query);
    }
    let Some(mut target) =
        connect_pinned(target_addresses, connect_timeout, deadline, cancel, stop)
    else {
        return;
    };
    let mut outgoing = format!("{method} {origin_form} HTTP/1.1\r\n").into_bytes();
    outgoing.extend_from_slice(&forwarded_http_headers(&head, first_end));
    if !write_all_bounded(&mut target, &outgoing, deadline, cancel, stop)
        || (!rest.is_empty() && !write_all_bounded(&mut target, &rest, deadline, cancel, stop))
    {
        return;
    }
    relay_bidirectional(client, target, deadline, cancel, stop);
}

fn pinned_proxy_loop(
    listener: &TcpListener,
    expected_host: &str,
    expected_port: u16,
    expected_credential: &[u8],
    https: bool,
    target_addresses: &[SocketAddr],
    connect_timeout: Duration,
    deadline: Instant,
    cancel: &AtomicBool,
    stop: &AtomicBool,
) {
    pinned_proxy_loop_with_limits(
        listener,
        expected_host,
        expected_port,
        expected_credential,
        https,
        target_addresses,
        connect_timeout,
        deadline,
        cancel,
        stop,
        MAX_PRE_AUTH_HANDLERS,
        PROXY_PRE_AUTH_HEAD_TIMEOUT,
    );
}

fn pinned_proxy_loop_with_limits(
    listener: &TcpListener,
    expected_host: &str,
    expected_port: u16,
    expected_credential: &[u8],
    https: bool,
    target_addresses: &[SocketAddr],
    connect_timeout: Duration,
    deadline: Instant,
    cancel: &AtomicBool,
    stop: &AtomicBool,
    max_pre_auth: usize,
    pre_auth_timeout: Duration,
) {
    // Aceita conexoes concorrentes (o WinHTTP pode abrir mais de uma ao
    // responder a um desafio 407). Cada handler e limitado pelo prazo, pelo
    // cancelamento e pelo encerramento do proxy. Conexoes ainda nao
    // autenticadas ocupam uma de `max_pre_auth` vagas e perdem a vaga ao
    // autenticar ou apos `pre_auth_timeout`; sem vaga livre a conexao e
    // fechada na hora (rev4, M1), entao nao ha acumulo ilimitado de threads.
    let pre_auth_handlers = std::sync::atomic::AtomicUsize::new(0);
    thread::scope(|scope| loop {
        if stop.load(Ordering::Acquire)
            || cancel.load(Ordering::Acquire)
            || Instant::now() >= deadline
        {
            return;
        }
        match listener.accept() {
            Ok((client, _)) => {
                let Some(slot) = PreAuthSlot::try_acquire(&pre_auth_handlers, max_pre_auth) else {
                    // Sem vaga: fecha de imediato. A vaga volta em ate
                    // `pre_auth_timeout`; uma sondagem que coincida com a
                    // saturacao falha de forma graciosa (sem efeito alem do
                    // nome sugerido).
                    drop(client);
                    continue;
                };
                let _ = client.set_nonblocking(false);
                scope.spawn(move || {
                    handle_proxy_connection(
                        client,
                        expected_host,
                        expected_port,
                        expected_credential,
                        https,
                        target_addresses,
                        connect_timeout,
                        deadline,
                        cancel,
                        stop,
                        slot,
                        pre_auth_timeout,
                    );
                });
            }
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(2));
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(_) => return,
        }
    });
}

fn send_once(
    url: &url::Url,
    method: ProbeMethod,
    options: &MetadataOptions,
    deadline: Instant,
    cancel: &AtomicBool,
    target_addresses: &[SocketAddr],
) -> Result<RawResponse, MetadataError> {
    if cancel.load(Ordering::Acquire) {
        return Err(MetadataError::Cancelled);
    }
    let remaining = deadline
        .checked_duration_since(Instant::now())
        .ok_or(MetadataError::Timeout)?;
    if remaining.is_zero() {
        return Err(MetadataError::Timeout);
    }
    let max_ms = remaining.as_millis().clamp(1, i32::MAX as u128) as i32;
    let timeout_ms = |duration: Duration| -> i32 {
        (duration.as_millis().clamp(1, i32::MAX as u128) as i32).min(max_ms)
    };
    let (host, port) = host_and_port(url).map_err(|_| MetadataError::InvalidUrl)?;
    let host_w = wide(host.trim_matches(['[', ']']));
    let path = {
        let mut path = url.path().to_owned();
        if let Some(query) = url.query() {
            path.push('?');
            path.push_str(query);
        }
        if path.is_empty() {
            path.push('/');
        }
        path
    };
    let path_w = wide(&path);
    let method_w = wide(match method {
        ProbeMethod::Head => "HEAD",
        ProbeMethod::GetRange => "GET",
    });
    let agent = wide(concat!("FlowDM/", env!("CARGO_PKG_VERSION"), " (metadata)"));
    let headers = match method {
        ProbeMethod::Head => "Accept-Encoding: identity\r\nConnection: close\r\n".to_owned(),
        ProbeMethod::GetRange => {
            "Accept-Encoding: identity\r\nRange: bytes=0-0\r\nConnection: close\r\n".to_owned()
        }
    };
    let headers_w = wide(&headers);
    let flags = if url.scheme() == "https" {
        WINHTTP_FLAG_SECURE
    } else {
        0
    };
    // WinHTTP assincrono: somente o worker dono chama as APIs do request.
    // Aguarda notificacao de conclusao entre SendRequest e ReceiveResponse.
    // Em cancelamento/prazo, fecha o request depois que a chamada de inicio
    // retornou, mesmo que a operacao assincrona ainda esteja pendente.
    //
    // Para eliminar TOCTOU/DNS rebinding, o WinHTTP nao resolve o host de
    // destino: ele conversa somente com um proxy local efemero que aceita
    // apenas o host:porta esperado e conecta aos enderecos ja validados
    // (`target_addresses`). Em HTTP o proxy reescreve a linha de requisicao
    // para origin-form; em HTTPS ele apenas responde CONNECT e retransmite os
    // bytes, mantendo TLS, SNI e validacao de certificado/hostname no WinHTTP.
    // O proxy do Windows nao e usado nesta sonda (ver limitacoes no relatorio).
    let listener = TcpListener::bind(("127.0.0.1", 0)).map_err(|_| MetadataError::Internal)?;
    listener
        .set_nonblocking(true)
        .map_err(|_| MetadataError::Internal)?;
    let local_port = listener
        .local_addr()
        .map_err(|_| MetadataError::Internal)?
        .port();
    let expected_host = host.trim_matches(['[', ']']).to_ascii_lowercase();
    let https = url.scheme() == "https";
    let proxy_name = wide(&format!("127.0.0.1:{local_port}"));
    let proxy_password = generate_proxy_password()?;
    let expected_credential = expected_proxy_credential(&proxy_password);
    let proxy_username_w = wide(PROXY_AUTH_USERNAME);
    let proxy_password_w = wide(&proxy_password);
    let proxy_stop = AtomicBool::new(false);
    thread::scope(|outer| -> Result<RawResponse, MetadataError> {
        let proxy = outer.spawn(|| {
            pinned_proxy_loop(
                &listener,
                &expected_host,
                port,
                &expected_credential,
                https,
                target_addresses,
                options.connect_timeout,
                deadline,
                cancel,
                &proxy_stop,
            );
        });
        let outcome = (|| -> Result<RawResponse, MetadataError> {
            unsafe {
                let session = Internet::new(WinHttpOpen(
                    agent.as_ptr(),
                    WINHTTP_ACCESS_TYPE_NAMED_PROXY,
                    proxy_name.as_ptr(),
                    null(),
                    WINHTTP_FLAG_ASYNC,
                ))?;
                // O proxy observa prazo e cancelamento independentemente;
                // os timeouts por operacao tambem sao configurados e verificados:
                // uma falha aqui aborta a consulta em vez de seguir com os
                // valores padrao/infinitos do WinHTTP.
                check(WinHttpSetTimeouts(
                    session.0,
                    timeout_ms(options.resolve_timeout),
                    timeout_ms(options.connect_timeout),
                    timeout_ms(options.send_timeout),
                    timeout_ms(options.receive_timeout),
                ))?;
                let connection =
                    Internet::new(WinHttpConnect(session.0, host_w.as_ptr(), port, 0))?;
                let request = Internet::new(WinHttpOpenRequest(
                    connection.0,
                    method_w.as_ptr(),
                    path_w.as_ptr(),
                    null(),
                    null(),
                    null(),
                    flags,
                ))?;
                let request_handle = request.0;
                #[cfg(test)]
                tests::configure_test_tls_request(request_handle)?;
                let aborted = || -> Option<MetadataError> {
                    if cancel.load(Ordering::Acquire) {
                        Some(MetadataError::Cancelled)
                    } else if Instant::now() >= deadline {
                        Some(MetadataError::Timeout)
                    } else {
                        None
                    }
                };
                let active = || -> Result<(), MetadataError> {
                    match aborted() {
                        Some(error) => Err(error),
                        None => Ok(()),
                    }
                };
                let finish_call = |rc: i32| -> Result<(), MetadataError> {
                    if let Some(error) = aborted() {
                        return Err(error);
                    }
                    check(rc)
                };
                let outcome = (|| -> Result<RawResponse, MetadataError> {
                    active()?;
                    let request_timeouts = WinHttpSetTimeouts(
                        request_handle,
                        timeout_ms(options.resolve_timeout),
                        timeout_ms(options.connect_timeout),
                        timeout_ms(options.send_timeout),
                        timeout_ms(options.receive_timeout),
                    );
                    finish_call(request_timeouts)?;
                    active()?;
                    // Credenciais Basic efemeras usadas apenas entre o WinHTTP
                    // e este proxy local; o proxy valida em tempo constante e
                    // remove Proxy-Authorization antes de encaminhar.
                    let username_option = WinHttpSetOption(
                        request_handle,
                        WINHTTP_OPTION_PROXY_USERNAME,
                        proxy_username_w.as_ptr() as *mut c_void,
                        (proxy_username_w.len() - 1) as u32,
                    );
                    finish_call(username_option)?;
                    let password_option = WinHttpSetOption(
                        request_handle,
                        WINHTTP_OPTION_PROXY_PASSWORD,
                        proxy_password_w.as_ptr() as *mut c_void,
                        (proxy_password_w.len() - 1) as u32,
                    );
                    finish_call(password_option)?;
                    // Sem cookies, redirecionamento automatico ou credenciais
                    // padrao do Windows (autologon HIGH). A unica autenticacao
                    // possivel e a credencial explicita e efemera do proxy
                    // local abaixo; o servidor de origem nao recebe credenciais.
                    let mut disabled = WINHTTP_DISABLE_COOKIES_AND_REDIRECTS;
                    let option = WinHttpSetOption(
                        request_handle,
                        WINHTTP_OPTION_DISABLE_FEATURE,
                        (&mut disabled as *mut u32).cast(),
                        4,
                    );
                    finish_call(option)?;
                    let mut logon_policy = WINHTTP_AUTOLOGON_SECURITY_LEVEL_HIGH;
                    let logon_option = WinHttpSetOption(
                        request_handle,
                        WINHTTP_OPTION_AUTOLOGON_POLICY,
                        (&mut logon_policy as *mut u32).cast(),
                        4,
                    );
                    finish_call(logon_option)?;
                    // Limita o tamanho maximo que o proprio WinHTTP aceita para os
                    // cabecalhos da resposta. A falha desta configuracao aborta a
                    // consulta; o limite tambem e reforcado na leitura dos
                    // cabecalhos brutos.
                    let mut max_header = options.max_header_bytes.min(u32::MAX as usize) as u32;
                    let header_limit = WinHttpSetOption(
                        request_handle,
                        WINHTTP_OPTION_MAX_RESPONSE_HEADER_SIZE,
                        (&mut max_header as *mut u32).cast(),
                        4,
                    );
                    finish_call(header_limit)?;
                    active()?;
                    // Adiciona os cabecalhos antes da operacao assincrona; nao
                    // ha buffer de corpo nem ponteiros do worker retidos.
                    finish_call(WinHttpAddRequestHeaders(
                        request_handle,
                        headers_w.as_ptr(),
                        u32::MAX,
                        WINHTTP_ADDREQ_FLAG_ADD,
                    ))?;
                    let subscription = AsyncSubscription::new()?;
                    let previous = WinHttpSetStatusCallback(
                        request_handle,
                        winhttp_callback,
                        WINHTTP_CALLBACK_STATUS_SENDREQUEST_COMPLETE
                            | WINHTTP_CALLBACK_STATUS_HEADERS_AVAILABLE
                            | WINHTTP_CALLBACK_STATUS_REQUEST_ERROR,
                        0,
                    );
                    if previous == usize::MAX {
                        return Err(map_win_error(io::Error::last_os_error()));
                    }
                    active()?;
                    let sent = WinHttpSendRequest(
                        request_handle,
                        null(),
                        0,
                        null_mut(),
                        0,
                        0,
                        subscription.id,
                    );
                    finish_call(sent)?;
                    subscription.wait(AsyncEvent::Sent, deadline, cancel)?;
                    active()?;
                    let received = WinHttpReceiveResponse(request_handle, null_mut());
                    finish_call(received)?;
                    subscription.wait(AsyncEvent::Headers, deadline, cancel)?;
                    active()?;
                    let status = match query_status(request_handle) {
                        Ok(status) => status,
                        Err(error) => return Err(aborted().unwrap_or(error)),
                    };
                    active()?;
                    let raw = match query_raw_headers(request_handle, options.max_header_bytes) {
                        Ok(raw) => raw,
                        Err(error) => return Err(aborted().unwrap_or(error)),
                    };
                    active()?;
                    if Instant::now() >= deadline {
                        return Err(MetadataError::Timeout);
                    }
                    Ok(RawResponse {
                        status,
                        headers: parse_raw_headers(&raw),
                    })
                })();
                // A assinatura de callbacks ja foi removida. O request sera
                // fechado por Internet::drop nesta thread, apos o retorno das
                // chamadas de inicio; callbacks tardios nao usam o handle.
                aborted().map_or(outcome, Err)
            }
        })();
        proxy_stop.store(true, Ordering::Release);
        let _ = proxy.join();
        outcome
    })
}

fn build_metadata(
    requested_url: &str,
    final_url: &str,
    status: u16,
    method: ProbeMethod,
    redirect_count: usize,
    headers: ParsedHeaders,
) -> HttpMetadata {
    HttpMetadata {
        requested_url: requested_url.to_owned(),
        final_url: final_url.to_owned(),
        status,
        method,
        redirect_count,
        content_disposition: headers.content_disposition,
        content_type: headers.content_type,
    }
}

fn probe_with_context(
    url: &str,
    options: &MetadataOptions,
    cancel: &AtomicBool,
    context: &ProbeContext,
) -> Result<HttpMetadata, MetadataError> {
    if cancel.load(Ordering::Acquire) {
        return Err(MetadataError::Cancelled);
    }
    let initial = parse_probe_url(url)?;
    if options.total_timeout.is_zero() {
        return Err(MetadataError::Timeout);
    }
    let deadline = Instant::now()
        .checked_add(options.total_timeout)
        .ok_or(MetadataError::Timeout)?;
    let mut current = initial.clone();
    let mut origin = classify_origin(&current, context, options, deadline, cancel)?;
    let mut visited = HashSet::new();
    visited.insert(current.as_str().to_owned());
    let mut redirects = 0usize;
    let mut method = ProbeMethod::Head;
    loop {
        if cancel.load(Ordering::Acquire) {
            return Err(MetadataError::Cancelled);
        }
        if Instant::now() >= deadline {
            return Err(MetadataError::Timeout);
        }
        let response = send_once(
            &current,
            method,
            options,
            deadline,
            cancel,
            &origin.addresses,
        )?;
        let status = response.status;
        if matches!(status, 301 | 302 | 303 | 307 | 308) {
            let (target, target_origin) = next_redirect_url(
                &current,
                response.headers.location.as_deref(),
                redirects,
                options,
                &mut visited,
                origin.class,
                context,
                deadline,
                cancel,
            )?;
            redirects += 1;
            current = target;
            origin = target_origin;
            continue;
        }
        match method {
            ProbeMethod::Head => {
                if status == 405 || status == 501 {
                    method = ProbeMethod::GetRange;
                    continue;
                }
                if (200..=299).contains(&status) {
                    return Ok(build_metadata(
                        initial.as_str(),
                        current.as_str(),
                        status,
                        method,
                        redirects,
                        response.headers,
                    ));
                }
                return Err(MetadataError::HttpStatus(status));
            }
            ProbeMethod::GetRange => {
                if (200..=299).contains(&status) || status == 416 {
                    return Ok(build_metadata(
                        initial.as_str(),
                        current.as_str(),
                        status,
                        method,
                        redirects,
                        response.headers,
                    ));
                }
                return Err(MetadataError::HttpStatus(status));
            }
        }
    }
}

/// Consulta metadados HTTP de `url`. `HEAD` e sempre tentado primeiro; o
/// fallback `GET Range: bytes=0-0` ocorre somente para `405` e `501`. O corpo
/// do GET nunca e lido: os handles sao fechados logo apos os cabecalhos.
pub fn probe_http_metadata(
    url: &str,
    options: &MetadataOptions,
    cancel: &AtomicBool,
) -> Result<HttpMetadata, MetadataError> {
    let context = ProbeContext::new(Arc::new(system_resolver));
    probe_with_context(url, options, cancel, &context)
}

fn first_valid_content_disposition(headers: &[String]) -> Option<&str> {
    headers.iter().find_map(|header| {
        let parsed = parse_content_disposition(header);
        let usable = parsed
            .filename_ext
            .as_deref()
            .and_then(sanitize_filename)
            .is_some()
            || parsed
                .filename
                .as_deref()
                .and_then(sanitize_filename)
                .is_some();
        usable.then_some(header.as_str())
    })
}

/// Um leaf de URL final so e considerado nome utilizavel quando tem extensao
/// curta, alfanumerica e com ao menos uma letra (ex.: `.iso`, `.pdf`, `.7z`).
/// Identificadores opacos como `/blob/8f3a2c` nao substituem a URL original.
pub fn final_url_has_usable_filename(url: &str) -> bool {
    let Some(name) = filename_from_url(url) else {
        return false;
    };
    let Some(extension) = extension_of(&name) else {
        return false;
    };
    !extension.is_empty()
        && extension.len() <= 16
        && extension.bytes().all(|b| b.is_ascii_alphanumeric())
        && extension.bytes().any(|b| b.is_ascii_alphabetic())
}

/// Resolve o nome sugerido a partir dos metadados coletados usando as regras
/// da etapa 1. Quando a URL final tem apenas um identificador opaco, a URL
/// original e preservada como fonte do nome. `DestinationState::Manual`
/// sempre retorna `None`.
pub fn resolve_filename(
    metadata: &HttpMetadata,
    original_url: &str,
    provided_filename: Option<&str>,
    destination: DestinationState,
) -> Option<String> {
    if destination == DestinationState::Manual {
        return None;
    }
    let content_disposition = first_valid_content_disposition(&metadata.content_disposition);
    let final_url =
        final_url_has_usable_filename(&metadata.final_url).then_some(metadata.final_url.as_str());
    let input = FilenameMetadata {
        content_disposition,
        content_type: metadata.content_type.as_deref(),
        final_url,
        original_url: Some(original_url),
        provided_filename,
    };
    let name = input.resolve(destination)?;
    crate::browser_bridge::valid_filename(&name).then_some(name)
}

#[cfg(test)]
#[path = "http_metadata_rev4_tests.rs"]
mod rev4_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use schannel::{
        cert_context::CertContext,
        crypt_prov::{AcquireOptions, ProviderType},
        schannel_cred::{Direction, Protocol, SchannelCred},
        tls_stream, RawPointer,
    };
    use std::{
        cell::Cell,
        ffi::c_void,
        io::{Read, Write},
        net::{SocketAddr, TcpListener, TcpStream},
        ptr::null_mut,
        sync::{atomic::AtomicUsize, Arc, Barrier, Condvar, Mutex},
        thread::{self, JoinHandle},
        time::Duration,
    };

    #[derive(Clone)]
    struct TestResponse {
        delay_before: Option<Duration>,
        bytes: Vec<u8>,
        hold: Option<Duration>,
    }

    impl TestResponse {
        fn bytes(bytes: Vec<u8>) -> Self {
            Self {
                delay_before: None,
                bytes,
                hold: None,
            }
        }

        fn delayed(bytes: Vec<u8>, delay_before: Duration) -> Self {
            Self {
                delay_before: Some(delay_before),
                bytes,
                hold: None,
            }
        }

        fn held(bytes: Vec<u8>, hold: Duration) -> Self {
            Self {
                delay_before: None,
                bytes,
                hold: Some(hold),
            }
        }

        fn hold_only(hold: Duration) -> Self {
            Self {
                delay_before: None,
                bytes: Vec::new(),
                hold: Some(hold),
            }
        }
    }

    type Handler = Arc<dyn Fn(&str, usize) -> TestResponse + Send + Sync>;

    struct TestServer {
        addr: SocketAddr,
        requests: Arc<Mutex<Vec<String>>>,
        stop: Arc<AtomicBool>,
        handle: Option<JoinHandle<()>>,
    }

    impl TestServer {
        fn start(handler: impl Fn(&str, usize) -> TestResponse + Send + Sync + 'static) -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            listener.set_nonblocking(true).unwrap();
            let addr = listener.local_addr().unwrap();
            let requests = Arc::new(Mutex::new(Vec::new()));
            let stop = Arc::new(AtomicBool::new(false));
            let log = Arc::clone(&requests);
            let stop_flag = Arc::clone(&stop);
            let handler: Handler = Arc::new(handler);
            let handle = thread::spawn(move || {
                while !stop_flag.load(Ordering::Acquire) {
                    match listener.accept() {
                        Ok((stream, _)) => {
                            // O socket aceito pode herdar FIONBIO do listener de teste.
                            // Garanta leitura bloqueante antes de processar o HTTP.
                            stream
                                .set_nonblocking(false)
                                .expect("test server accepted socket blocking mode");
                            let log = Arc::clone(&log);
                            let handler = Arc::clone(&handler);
                            thread::spawn(move || handle_connection(stream, &log, &handler));
                        }
                        Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                            thread::sleep(Duration::from_millis(2));
                        }
                        Err(_) => break,
                    }
                }
            });
            Self {
                addr,
                requests,
                stop,
                handle: Some(handle),
            }
        }

        fn url(&self, path: &str) -> String {
            format!("http://{}{}", self.addr, path)
        }

        fn requests(&self) -> Vec<String> {
            self.requests.lock().unwrap().clone()
        }

        fn request_count(&self) -> usize {
            self.requests.lock().unwrap().len()
        }
    }

    impl Drop for TestServer {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::Release);
            if let Some(handle) = self.handle.take() {
                let _ = handle.join();
            }
        }
    }

    struct RawPinnedProxy {
        addr: SocketAddr,
        stop: Arc<AtomicBool>,
        handle: Option<JoinHandle<()>>,
    }

    impl RawPinnedProxy {
        fn start(
            expected_host: &str,
            expected_port: u16,
            credential: Vec<u8>,
            https: bool,
            target_addresses: Vec<SocketAddr>,
        ) -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            listener.set_nonblocking(true).unwrap();
            let addr = listener.local_addr().unwrap();
            let stop = Arc::new(AtomicBool::new(false));
            let stop_thread = Arc::clone(&stop);
            let host = expected_host.to_owned();
            let handle = thread::spawn(move || {
                let cancel = AtomicBool::new(false);
                pinned_proxy_loop(
                    &listener,
                    &host,
                    expected_port,
                    &credential,
                    https,
                    &target_addresses,
                    Duration::from_millis(500),
                    Instant::now() + Duration::from_secs(10),
                    &cancel,
                    &stop_thread,
                );
            });
            Self {
                addr,
                stop,
                handle: Some(handle),
            }
        }
    }

    impl Drop for RawPinnedProxy {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::Release);
            if let Some(handle) = self.handle.take() {
                let _ = handle.join();
            }
        }
    }

    fn raw_exchange(addr: SocketAddr, request: &[u8]) -> String {
        let mut stream = TcpStream::connect(addr).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        stream
            .set_write_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        stream.write_all(request).unwrap();
        stream.flush().unwrap();
        let mut response = Vec::new();
        let mut buffer = [0u8; 4096];
        loop {
            match stream.read(&mut buffer) {
                Ok(0) => break,
                Ok(count) => response.extend_from_slice(&buffer[..count]),
                Err(error) if io_would_retry(error.kind()) => break,
                Err(_) => break,
            }
        }
        String::from_utf8_lossy(&response).into_owned()
    }

    fn basic_proxy_header(password: &str) -> String {
        format!(
            "Proxy-Authorization: Basic {}",
            String::from_utf8(expected_proxy_credential(password)).unwrap()
        )
    }

    fn wait_for_requests(server: &TestServer, expected: usize) {
        let deadline = Instant::now() + Duration::from_secs(2);
        while server.request_count() < expected && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(2));
        }
    }

    fn handle_connection(mut stream: TcpStream, log: &Arc<Mutex<Vec<String>>>, handler: &Handler) {
        let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
        let mut request = Vec::new();
        let mut buffer = [0u8; 1024];
        while !request.windows(4).any(|w| w == b"\r\n\r\n") && request.len() < 16 * 1024 {
            match stream.read(&mut buffer) {
                Ok(0) => break,
                Ok(count) => request.extend_from_slice(&buffer[..count]),
                Err(_) => break,
            }
        }
        let text = String::from_utf8_lossy(&request).into_owned();
        let index = {
            let mut log = log.lock().unwrap();
            let index = log.len();
            log.push(text.clone());
            index
        };
        let response = (handler)(&text, index);
        if let Some(delay) = response.delay_before {
            thread::sleep(delay);
        }
        if !response.bytes.is_empty() {
            if stream.write_all(&response.bytes).is_err() {
                return;
            }
            let _ = stream.flush();
        }
        if let Some(hold) = response.hold {
            thread::sleep(hold);
        }
    }

    fn response(status: u16, reason: &str, headers: &[(&str, &str)], body: &[u8]) -> Vec<u8> {
        let mut out = format!("HTTP/1.1 {status} {reason}\r\n");
        let mut has_length = false;
        for (name, value) in headers {
            if name.eq_ignore_ascii_case("Content-Length") {
                has_length = true;
            }
            out.push_str(&format!("{name}: {value}\r\n"));
        }
        if !has_length {
            out.push_str(&format!("Content-Length: {}\r\n", body.len()));
        }
        out.push_str("Connection: close\r\n\r\n");
        let mut bytes = out.into_bytes();
        bytes.extend_from_slice(body);
        bytes
    }

    fn status_response(status: u16, reason: &str) -> Vec<u8> {
        response(status, reason, &[], &[])
    }

    fn options() -> MetadataOptions {
        MetadataOptions::for_tests()
    }

    fn request_first_line(request: &str) -> &str {
        request.lines().next().unwrap_or("")
    }

    fn request_has_header(request: &str, name: &str) -> bool {
        request
            .lines()
            .any(|line| line.to_ascii_lowercase().starts_with(&format!("{name}:")))
    }

    fn ip(text: &str) -> IpAddr {
        text.parse().unwrap()
    }

    #[test]
    fn classifies_public_and_non_public_addresses() {
        for public in [
            "8.8.8.8",
            "1.1.1.1",
            "203.0.114.1",
            "2606:4700:4700::1111",
            "2001:4860:4860::8888",
            "::ffff:8.8.8.8",
            "64:ff9b::8.8.8.8",
        ] {
            assert!(is_public_ip(ip(public)), "{public}");
        }
        for blocked in [
            "0.0.0.0",
            "10.1.2.3",
            "100.64.0.1",
            "127.0.0.1",
            "169.254.169.254",
            "172.16.0.1",
            "172.31.255.255",
            "192.0.0.1",
            "192.0.2.1",
            "192.168.1.1",
            "198.18.0.1",
            "198.51.100.7",
            "203.0.113.9",
            "224.0.0.1",
            "240.0.0.1",
            "255.255.255.255",
            "::",
            "::1",
            "::ffff:127.0.0.1",
            "64:ff9b::7f00:1",
            "64:ff9b:1::1",
            "fc00::1",
            "fd12:3456::1",
            "fe80::1",
            "fec0::1",
            "ff02::1",
            "2001:db8::1",
            "2001::1",
            "2002:7f00:1::1",
            "3fff::1",
            "100::1",
        ] {
            assert!(!is_public_ip(ip(blocked)), "{blocked}");
        }
    }

    #[test]
    fn validates_urls_and_keeps_query_while_dropping_fragment() {
        assert_eq!(
            normalize_probe_url("https://example.test/a%20b.iso?token=abc%2F1&expires=2#part")
                .unwrap(),
            "https://example.test/a%20b.iso?token=abc%2F1&expires=2"
        );
        for invalid in [
            "",
            "ftp://example.test/file",
            "file:///C:/file",
            "https://user:pass@example.test/file",
            "https://user@example.test/file",
            "https://",
            "https://example.test/controle\r\nx",
            "magnet:?xt=urn:btih:abc",
        ] {
            assert_eq!(
                normalize_probe_url(invalid),
                Err(MetadataError::InvalidUrl),
                "{invalid:?}"
            );
        }
        let long = format!("https://example.test/{}", "a".repeat(MAX_PROBE_URL_LEN));
        assert_eq!(normalize_probe_url(&long), Err(MetadataError::InvalidUrl));
    }

    #[test]
    fn secure_flag_is_only_used_for_https() {
        let https = parse_probe_url("https://example.test/file").unwrap();
        let http = parse_probe_url("http://example.test/file").unwrap();
        let flag = |url: &url::Url| {
            if url.scheme() == "https" {
                WINHTTP_FLAG_SECURE
            } else {
                0
            }
        };
        assert_eq!(flag(&https), 0x0080_0000);
        assert_eq!(flag(&http), 0);
    }

    #[test]
    fn redirect_policy_checks_scheme_credentials_downgrade_loop_and_budget() {
        let resolver = |host: &str, _port: u16| -> io::Result<Vec<IpAddr>> {
            match host {
                "public.test" => Ok(vec![ip("8.8.8.8")]),
                _ => Err(io::Error::new(io::ErrorKind::Other, "dns")),
            }
        };
        let context = ProbeContext::for_tests(Arc::new(resolver));
        let base = parse_probe_url("http://public.test/start?token=1").unwrap();
        let mut visited = HashSet::new();
        visited.insert(base.as_str().to_owned());
        let opts = options();
        let cancel = AtomicBool::new(false);
        let deadline = Instant::now() + Duration::from_secs(5);
        let follow = |location: &str, redirects: usize, visited: &mut HashSet<String>| {
            next_redirect_url(
                &base,
                Some(location),
                redirects,
                &opts,
                visited,
                OriginClass::Public,
                &context,
                deadline,
                &cancel,
            )
        };
        let (relative, origin) = follow("/next/file.iso?x=1#frag", 0, &mut visited).unwrap();
        assert_eq!(relative.as_str(), "http://public.test/next/file.iso?x=1");
        assert_eq!(origin.class, OriginClass::Public);

        let mut fresh = HashSet::new();
        for (location, expected) in [
            ("ftp://public.test/file", MetadataError::RedirectInvalid),
            ("file:///C:/file", MetadataError::RedirectInvalid),
            ("javascript:alert(1)", MetadataError::RedirectInvalid),
            (
                "http://user:pass@public.test/file",
                MetadataError::RedirectInvalid,
            ),
            (
                "http://user@public.test/file",
                MetadataError::RedirectInvalid,
            ),
            (
                "http://public.test/bad\u{0001}",
                MetadataError::RedirectInvalid,
            ),
        ] {
            assert_eq!(
                follow(location, 0, &mut HashSet::new()).unwrap_err(),
                expected,
                "{location}"
            );
        }
        assert_eq!(
            follow("/next", 5, &mut HashSet::new()).unwrap_err(),
            MetadataError::RedirectLimit
        );
        assert_eq!(
            follow("http://public.test/start?token=1", 0, &mut visited).unwrap_err(),
            MetadataError::RedirectLoop
        );

        let https = parse_probe_url("https://public.test/start").unwrap();
        let mut https_visited = HashSet::new();
        https_visited.insert(https.as_str().to_owned());
        assert_eq!(
            next_redirect_url(
                &https,
                Some("http://public.test/file"),
                0,
                &opts,
                &mut https_visited,
                OriginClass::Public,
                &context,
                deadline,
                &cancel,
            )
            .unwrap_err(),
            MetadataError::RedirectInvalid,
            "HTTPS para HTTP deve ser bloqueado"
        );
        assert!(
            next_redirect_url(
                &base,
                None,
                0,
                &opts,
                &mut fresh,
                OriginClass::Public,
                &context,
                deadline,
                &cancel,
            )
            .unwrap_err()
                == MetadataError::RedirectMissingLocation
        );
    }

    #[test]
    fn redirect_policy_blocks_public_to_private_and_unverifiable_targets() {
        let resolver = |host: &str, _port: u16| -> io::Result<Vec<IpAddr>> {
            match host {
                "public.test" => Ok(vec![ip("8.8.8.8")]),
                "private.test" => Ok(vec![ip("10.0.0.5")]),
                "loop.test" => Ok(vec![ip("127.0.0.1")]),
                "metadata.test" => Ok(vec![ip("169.254.169.254")]),
                "cgnat.test" => Ok(vec![ip("100.64.0.1")]),
                "v6ula.test" => Ok(vec![ip("fd00::1")]),
                "v6link.test" => Ok(vec![ip("fe80::1")]),
                "mixed.test" => Ok(vec![ip("8.8.8.8"), ip("192.168.1.9")]),
                _ => Err(io::Error::new(io::ErrorKind::Other, "dns")),
            }
        };
        let context = ProbeContext::for_tests(Arc::new(resolver));
        let opts = options();
        let cancel = AtomicBool::new(false);
        let deadline = Instant::now() + Duration::from_secs(5);
        let base = parse_probe_url("http://public.test/start").unwrap();
        let check = |location: &str, origin: OriginClass| {
            let mut visited = HashSet::new();
            visited.insert(base.as_str().to_owned());
            next_redirect_url(
                &base,
                Some(location),
                0,
                &opts,
                &mut visited,
                origin,
                &context,
                deadline,
                &cancel,
            )
        };
        for location in [
            "http://private.test/file",
            "http://loop.test/file",
            "http://metadata.test/latest/meta-data",
            "http://cgnat.test/file",
            "http://v6ula.test/file",
            "http://v6link.test/file",
            "http://mixed.test/file",
        ] {
            assert_eq!(
                check(location, OriginClass::Public).unwrap_err(),
                MetadataError::RedirectBlockedTarget,
                "{location}"
            );
        }
        assert_eq!(
            check("http://missing.invalid/file", OriginClass::Public).unwrap_err(),
            MetadataError::RedirectUnverified
        );
        assert_eq!(
            check("http://private.test/file", OriginClass::Unknown).unwrap_err(),
            MetadataError::RedirectUnverified
        );
        assert_eq!(
            check("http://public.test/next", OriginClass::Public)
                .unwrap()
                .1
                .class,
            OriginClass::Public
        );
        // Testes com servidores locais usam origem loopback e destino loopback.
        assert_eq!(
            check("http://loop.test/file", OriginClass::LocalOrPrivate)
                .unwrap()
                .1
                .class,
            OriginClass::LocalOrPrivate
        );
    }

    #[test]
    fn mixed_dns_origins_are_unknown_and_block_internal_redirects() {
        let sock = |text: &str, port: u16| SocketAddr::new(ip(text), port);
        assert_eq!(
            classify_addresses(&[sock("8.8.8.8", 443), sock("2606:4700:4700::1111", 443)]),
            OriginClass::Public
        );
        assert_eq!(
            classify_addresses(&[
                sock("10.0.0.5", 443),
                sock("127.0.0.1", 443),
                sock("fd00::1", 443),
            ]),
            OriginClass::LocalOrPrivate
        );
        assert_eq!(
            classify_addresses(&[sock("8.8.8.8", 443), sock("192.168.1.9", 443)]),
            OriginClass::Unknown
        );
        assert_eq!(
            classify_addresses(&[sock("2606:4700:4700::1111", 443), sock("fd00::1", 443),]),
            OriginClass::Unknown
        );
        assert_eq!(classify_addresses(&[]), OriginClass::Unknown);

        let resolver: Resolver = Arc::new(|host: &str, _port: u16| -> io::Result<Vec<IpAddr>> {
            if let Ok(literal) = host.trim_matches(['[', ']']).parse::<IpAddr>() {
                return Ok(vec![literal]);
            }
            match host {
                "public.test" => Ok(vec![ip("8.8.8.8"), ip("2606:4700:4700::1111")]),
                "private.test" => Ok(vec![ip("10.0.0.5"), ip("127.0.0.1"), ip("fd00::1")]),
                "mixed.test" => Ok(vec![ip("8.8.8.8"), ip("10.0.0.5")]),
                "mixed-v6.test" => Ok(vec![ip("2606:4700:4700::1111"), ip("fd00::1")]),
                _ => Ok(vec![]),
            }
        });
        let context = ProbeContext::for_tests(resolver);
        let opts = options();
        let cancel = AtomicBool::new(false);
        let deadline = Instant::now() + Duration::from_secs(2);
        let parse = |text: &str| parse_probe_url(text).unwrap();

        assert_eq!(
            classify_origin(
                &parse("http://public.test/"),
                &context,
                &opts,
                deadline,
                &cancel
            )
            .unwrap()
            .class,
            OriginClass::Public
        );
        assert_eq!(
            classify_origin(
                &parse("http://private.test/"),
                &context,
                &opts,
                deadline,
                &cancel
            )
            .unwrap()
            .class,
            OriginClass::LocalOrPrivate
        );
        for host in ["mixed.test", "mixed-v6.test"] {
            assert_eq!(
                classify_origin(
                    &parse(&format!("http://{host}/start")),
                    &context,
                    &opts,
                    deadline,
                    &cancel
                )
                .unwrap_err(),
                MetadataError::OriginUnverified,
                "{host}"
            );
        }

        // Origem mista (Unknown) nunca autoriza salto para loopback,
        // link-local/metadata ou IPv6 privado/link-local.
        let mixed_base = parse("http://mixed.test/start");
        for target in [
            "http://127.0.0.1/file.pdf",
            "http://169.254.169.254/latest/meta-data",
            "http://[fd00::1]/file.pdf",
            "http://[fe80::1]/file.pdf",
            "http://10.0.0.5/file.pdf",
        ] {
            let mut visited = HashSet::new();
            visited.insert(mixed_base.as_str().to_owned());
            assert_eq!(
                next_redirect_url(
                    &mixed_base,
                    Some(target),
                    0,
                    &opts,
                    &mut visited,
                    OriginClass::Unknown,
                    &context,
                    deadline,
                    &cancel,
                )
                .unwrap_err(),
                MetadataError::RedirectUnverified,
                "{target}"
            );
        }

        // Destino misto tambem nao e confiavel a partir de origem local.
        let local_base = parse("http://local.test/start");
        for target in [
            "http://mixed.test/file.pdf",
            "http://mixed-v6.test/file.pdf",
        ] {
            let mut visited = HashSet::new();
            visited.insert(local_base.as_str().to_owned());
            assert_eq!(
                next_redirect_url(
                    &local_base,
                    Some(target),
                    0,
                    &opts,
                    &mut visited,
                    OriginClass::LocalOrPrivate,
                    &context,
                    deadline,
                    &cancel,
                )
                .unwrap_err(),
                MetadataError::RedirectUnverified,
                "{target}"
            );
        }
    }

    #[test]
    fn slow_dns_respects_resolve_timeout_total_deadline_and_cancellation() {
        let slow: Resolver = Arc::new(|_host: &str, _port: u16| -> io::Result<Vec<IpAddr>> {
            thread::sleep(Duration::from_millis(800));
            Ok(vec![ip("8.8.8.8")])
        });
        let mut opts = options();
        opts.resolve_timeout = Duration::from_millis(100);
        opts.total_timeout = Duration::from_millis(1200);
        let context = ProbeContext::for_tests(Arc::clone(&slow));
        let started = Instant::now();
        let error = probe_with_context(
            "https://slow.test/arquivo.iso",
            &opts,
            &AtomicBool::new(false),
            &context,
        )
        .unwrap_err();
        assert_eq!(error, MetadataError::Timeout);
        assert!(
            started.elapsed() < Duration::from_millis(500),
            "resolve_timeout nao foi respeitado: {:?}",
            started.elapsed()
        );

        let mut opts_total = options();
        opts_total.resolve_timeout = Duration::from_secs(2);
        opts_total.total_timeout = Duration::from_millis(100);
        let context_total = ProbeContext::for_tests(Arc::clone(&slow));
        let started = Instant::now();
        let error = probe_with_context(
            "https://slow.test/arquivo.iso",
            &opts_total,
            &AtomicBool::new(false),
            &context_total,
        )
        .unwrap_err();
        assert_eq!(error, MetadataError::Timeout);
        assert!(
            started.elapsed() < Duration::from_millis(500),
            "prazo total nao foi respeitado durante DNS: {:?}",
            started.elapsed()
        );

        let cancel = Arc::new(AtomicBool::new(false));
        let cancel_probe = Arc::clone(&cancel);
        let opts_cancel = MetadataOptions {
            resolve_timeout: Duration::from_secs(2),
            total_timeout: Duration::from_secs(3),
            ..options()
        };
        let probe = thread::spawn(move || {
            let context = ProbeContext::for_tests(slow);
            let started = Instant::now();
            let result = probe_with_context(
                "https://slow.test/arquivo.iso",
                &opts_cancel,
                cancel_probe.as_ref(),
                &context,
            );
            (result, started.elapsed())
        });
        thread::sleep(Duration::from_millis(50));
        cancel.store(true, Ordering::Release);
        let (result, elapsed) = probe.join().unwrap();
        assert_eq!(result.unwrap_err(), MetadataError::Cancelled);
        assert!(
            elapsed < Duration::from_millis(500),
            "cancelamento nao interrompeu DNS: {elapsed:?}"
        );
    }

    #[test]
    fn dns_limiter_bounds_slow_lookups_and_counts_active_threads_until_release() {
        let limiter = DnsLimiter::new(2);
        let gate = Arc::new((Mutex::new(false), Condvar::new()));
        let started = Arc::new(AtomicUsize::new(0));
        let active = Arc::new(AtomicUsize::new(0));
        let max_active = Arc::new(AtomicUsize::new(0));
        let resolver: Resolver = {
            let gate = Arc::clone(&gate);
            let started = Arc::clone(&started);
            let active = Arc::clone(&active);
            let max_active = Arc::clone(&max_active);
            Arc::new(move |_host: &str, _port: u16| -> io::Result<Vec<IpAddr>> {
                started.fetch_add(1, Ordering::SeqCst);
                let current = active.fetch_add(1, Ordering::SeqCst) + 1;
                max_active.fetch_max(current, Ordering::SeqCst);
                let (lock, condvar) = gate.as_ref();
                let mut open = lock.lock().unwrap();
                while !*open {
                    open = condvar.wait(open).unwrap();
                }
                drop(open);
                active.fetch_sub(1, Ordering::SeqCst);
                Ok(vec![ip("8.8.8.8")])
            })
        };
        let opts = MetadataOptions {
            resolve_timeout: Duration::from_millis(120),
            ..options()
        };
        let mut handles = Vec::new();
        for _ in 0..5 {
            let resolver = Arc::clone(&resolver);
            let limiter = Arc::clone(&limiter);
            let opts = opts.clone();
            handles.push(thread::spawn(move || {
                let cancel = AtomicBool::new(false);
                let deadline = Instant::now() + Duration::from_secs(1);
                resolve_target(
                    &resolver,
                    &limiter,
                    "slow.test",
                    443,
                    &opts,
                    deadline,
                    &cancel,
                )
            }));
        }
        let wait_deadline = Instant::now() + Duration::from_secs(1);
        while started.load(Ordering::SeqCst) < 2 && Instant::now() < wait_deadline {
            thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(started.load(Ordering::SeqCst), 2);
        assert_eq!(limiter.active(), 2);
        let results: Vec<_> = handles
            .into_iter()
            .map(|handle| handle.join().unwrap())
            .collect();
        assert!(
            results
                .iter()
                .all(|result| matches!(result, Err(LookupError::Timeout))),
            "resolucoes devem estourar prazo sem bloquear: {results:?}"
        );
        thread::sleep(Duration::from_millis(30));
        assert_eq!(
            started.load(Ordering::SeqCst),
            2,
            "limite ocupado nao pode criar novas threads DNS"
        );
        assert_eq!(
            limiter.active(),
            2,
            "threads ainda presas no SO devem continuar contabilizadas"
        );
        {
            let (lock, condvar) = gate.as_ref();
            *lock.lock().unwrap() = true;
            condvar.notify_all();
        }
        let wait_deadline = Instant::now() + Duration::from_secs(1);
        while limiter.active() != 0 && Instant::now() < wait_deadline {
            thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(limiter.active(), 0);
        assert_eq!(active.load(Ordering::SeqCst), 0);
        assert!(
            max_active.load(Ordering::SeqCst) <= 2,
            "mais de duas resolucoes simultaneas: {}",
            max_active.load(Ordering::SeqCst)
        );
        let cancel = AtomicBool::new(false);
        let addresses = resolve_target(
            &resolver,
            &limiter,
            "slow.test",
            443,
            &opts,
            Instant::now() + Duration::from_secs(1),
            &cancel,
        )
        .unwrap();
        assert_eq!(addresses, vec![SocketAddr::new(ip("8.8.8.8"), 443)]);
        assert_eq!(started.load(Ordering::SeqCst), 3);
    }

    #[test]
    fn dns_limiter_waits_within_deadline_and_honors_cancellation_when_full() {
        let limiter = DnsLimiter::new(1);
        assert_eq!(limiter.set_limit(0), 1);
        assert_eq!(limiter.set_limit(999), 64);
        assert_eq!(limiter.set_limit(1), 1);
        let gate = Arc::new((Mutex::new(false), Condvar::new()));
        let started = Arc::new(AtomicUsize::new(0));
        let resolver: Resolver = {
            let gate = Arc::clone(&gate);
            let started = Arc::clone(&started);
            Arc::new(move |_host: &str, _port: u16| -> io::Result<Vec<IpAddr>> {
                started.fetch_add(1, Ordering::SeqCst);
                let (lock, condvar) = gate.as_ref();
                let mut open = lock.lock().unwrap();
                while !*open {
                    open = condvar.wait(open).unwrap();
                }
                Ok(vec![ip("8.8.8.8")])
            })
        };

        let first_opts = MetadataOptions {
            resolve_timeout: Duration::from_millis(50),
            ..options()
        };
        let cancel = AtomicBool::new(false);
        let first = resolve_target(
            &resolver,
            &limiter,
            "blocked.test",
            443,
            &first_opts,
            Instant::now() + Duration::from_secs(1),
            &cancel,
        );
        assert!(matches!(first, Err(LookupError::Timeout)));
        assert_eq!(limiter.active(), 1);
        assert_eq!(started.load(Ordering::SeqCst), 1);

        let second_started = Instant::now();
        let second = resolve_target(
            &resolver,
            &limiter,
            "queued.test",
            443,
            &first_opts,
            Instant::now() + Duration::from_secs(1),
            &cancel,
        );
        assert!(matches!(second, Err(LookupError::Timeout)));
        assert!(
            second_started.elapsed() < Duration::from_millis(400),
            "espera pela vaga excedeu o prazo: {:?}",
            second_started.elapsed()
        );
        assert_eq!(
            started.load(Ordering::SeqCst),
            1,
            "consulta nao pode criar thread com o limite ocupado"
        );

        let cancel_wait = Arc::new(AtomicBool::new(false));
        let cancel_thread = Arc::clone(&cancel_wait);
        let trigger = thread::spawn(move || {
            thread::sleep(Duration::from_millis(30));
            cancel_thread.store(true, Ordering::Release);
        });
        let wait_started = Instant::now();
        let long_opts = MetadataOptions {
            resolve_timeout: Duration::from_secs(2),
            ..options()
        };
        let cancelled = resolve_target(
            &resolver,
            &limiter,
            "cancelled.test",
            443,
            &long_opts,
            Instant::now() + Duration::from_secs(2),
            &cancel_wait,
        );
        trigger.join().unwrap();
        assert!(matches!(cancelled, Err(LookupError::Cancelled)));
        assert!(
            wait_started.elapsed() < Duration::from_millis(400),
            "cancelamento nao interrompeu espera pela vaga: {:?}",
            wait_started.elapsed()
        );
        assert_eq!(started.load(Ordering::SeqCst), 1);

        {
            let (lock, condvar) = gate.as_ref();
            *lock.lock().unwrap() = true;
            condvar.notify_all();
        }
        let wait_deadline = Instant::now() + Duration::from_secs(1);
        while limiter.active() != 0 && Instant::now() < wait_deadline {
            thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(limiter.active(), 0);
        let ok = resolve_target(
            &resolver,
            &limiter,
            "ok.test",
            443,
            &first_opts,
            Instant::now() + Duration::from_secs(1),
            &cancel,
        )
        .unwrap();
        assert_eq!(ok, vec![SocketAddr::new(ip("8.8.8.8"), 443)]);
        assert_eq!(started.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn successive_cancelled_slow_lookups_do_not_accumulate_threads_past_limit() {
        let limiter = DnsLimiter::new(2);
        let started = Arc::new(AtomicUsize::new(0));
        let active = Arc::new(AtomicUsize::new(0));
        let max_active = Arc::new(AtomicUsize::new(0));
        let resolver: Resolver = {
            let started = Arc::clone(&started);
            let active = Arc::clone(&active);
            let max_active = Arc::clone(&max_active);
            Arc::new(move |_host: &str, _port: u16| -> io::Result<Vec<IpAddr>> {
                started.fetch_add(1, Ordering::SeqCst);
                let current = active.fetch_add(1, Ordering::SeqCst) + 1;
                max_active.fetch_max(current, Ordering::SeqCst);
                thread::sleep(Duration::from_millis(600));
                active.fetch_sub(1, Ordering::SeqCst);
                Ok(vec![ip("8.8.8.8")])
            })
        };
        let opts = MetadataOptions {
            resolve_timeout: Duration::from_secs(2),
            total_timeout: Duration::from_secs(2),
            ..options()
        };
        let mut elapsed = Vec::new();
        for _ in 0..6 {
            let cancel = Arc::new(AtomicBool::new(false));
            let cancel_flag = Arc::clone(&cancel);
            let trigger = thread::spawn(move || {
                thread::sleep(Duration::from_millis(25));
                cancel_flag.store(true, Ordering::Release);
            });
            let resolver = Arc::clone(&resolver);
            let limiter = Arc::clone(&limiter);
            let opts = opts.clone();
            let started_at = Instant::now();
            let result = resolve_target(
                &resolver,
                &limiter,
                "cancelled.test",
                443,
                &opts,
                Instant::now() + Duration::from_secs(2),
                &cancel,
            );
            trigger.join().unwrap();
            assert!(matches!(result, Err(LookupError::Cancelled)));
            elapsed.push(started_at.elapsed());
            assert!(
                limiter.active() <= 2,
                "contagem ativa excedeu o limite: {}",
                limiter.active()
            );
        }
        assert!(
            elapsed
                .iter()
                .all(|duration| *duration < Duration::from_millis(400)),
            "cancelamentos sucessivos demoraram demais: {elapsed:?}"
        );
        assert!(started.load(Ordering::SeqCst) >= 2);
        assert!(
            max_active.load(Ordering::SeqCst) <= 2,
            "threads DNS ativas excederam o limite: {}",
            max_active.load(Ordering::SeqCst)
        );
        let wait_deadline = Instant::now() + Duration::from_secs(2);
        while limiter.active() != 0 && Instant::now() < wait_deadline {
            thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(limiter.active(), 0);
    }

    #[test]
    fn connection_is_pinned_to_validated_address_without_second_dns_lookup() {
        let server = TestServer::start(|_, _| {
            TestResponse::bytes(response(
                200,
                "OK",
                &[("Content-Disposition", "attachment; filename=\"pinned.iso\"")],
                b"",
            ))
        });
        let port = server.addr.port();
        let lookups = Arc::new(AtomicUsize::new(0));
        let resolver_lookups = Arc::clone(&lookups);
        let resolver: Resolver =
            Arc::new(move |host: &str, _port: u16| -> io::Result<Vec<IpAddr>> {
                if host.eq_ignore_ascii_case("pin.test") {
                    let call = resolver_lookups.fetch_add(1, Ordering::SeqCst);
                    if call == 0 {
                        Ok(vec![ip("127.0.0.1")])
                    } else {
                        // Simula DNS rebinding se houvesse nova consulta.
                        Ok(vec![ip("203.0.114.9")])
                    }
                } else {
                    Err(io::Error::new(io::ErrorKind::Other, "dns"))
                }
            });
        let context = ProbeContext::for_tests_with_origin(resolver, OriginClass::Public);
        let url = format!("http://pin.test:{port}/arquivos/pinned?token=abc");
        let metadata =
            probe_with_context(&url, &options(), &AtomicBool::new(false), &context).unwrap();
        assert_eq!(metadata.status, 200);
        assert_eq!(metadata.redirect_count, 0);
        assert_eq!(
            lookups.load(Ordering::SeqCst),
            1,
            "a conexao deve usar o endereco validado, sem nova resolucao DNS"
        );
        let requests = server.requests();
        assert_eq!(requests.len(), 1);
        assert!(request_first_line(&requests[0]).starts_with("HEAD /arquivos/pinned?token=abc "));
        assert!(
            request_has_header(&requests[0], "host"),
            "requisicao sem Host: {:?}",
            requests[0]
        );
        assert!(
            requests[0].to_ascii_lowercase().contains("host: pin.test"),
            "Host original alterado: {:?}",
            requests[0]
        );
    }

    #[repr(C)]
    struct TestSystemTime {
        year: u16,
        month: u16,
        day_of_week: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        milliseconds: u16,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct TestFileTime {
        low: u32,
        high: u32,
    }

    #[repr(C)]
    struct TestBlob {
        len: u32,
        data: *mut u8,
    }

    #[repr(C)]
    struct TestAlgorithm {
        oid: *const i8,
        parameters: TestBlob,
    }

    #[repr(C)]
    struct TestKeyProviderInfo {
        container: *mut u16,
        provider: *mut u16,
        provider_type: u32,
        flags: u32,
        param_count: u32,
        params: *mut c_void,
        key_spec: u32,
    }

    #[link(name = "crypt32")]
    extern "system" {
        fn CertStrToNameW(
            encoding: u32,
            x500: *const u16,
            string_type: u32,
            reserved: *mut c_void,
            out: *mut u8,
            out_len: *mut u32,
            error: *mut *const u16,
        ) -> i32;
        fn CertCreateSelfSignCertificate(
            provider: usize,
            subject: *mut TestBlob,
            flags: u32,
            key_info: *mut TestKeyProviderInfo,
            signature_algorithm: *mut TestAlgorithm,
            start: *mut TestSystemTime,
            end: *mut TestSystemTime,
            extensions: *mut c_void,
        ) -> *mut c_void;
    }

    #[link(name = "advapi32")]
    extern "system" {
        fn CryptGenKey(provider: usize, algorithm: u32, flags: u32, key: *mut usize) -> i32;
        fn CryptDestroyKey(key: usize) -> i32;
        fn CryptAcquireContextW(
            provider: *mut usize,
            container: *const u16,
            provider_name: *const u16,
            provider_type: u32,
            flags: u32,
        ) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetSystemTime(time: *mut TestSystemTime);
        fn SystemTimeToFileTime(time: *const TestSystemTime, file_time: *mut TestFileTime) -> i32;
        fn FileTimeToSystemTime(file_time: *const TestFileTime, time: *mut TestSystemTime) -> i32;
    }

    static HTTPS_TEST_LOCK: Mutex<()> = Mutex::new(());

    thread_local! {
        static ALLOW_UNKNOWN_CA_FOR_TEST: Cell<bool> = const { Cell::new(false) };
    }

    struct AllowUnknownCaForTest;

    impl AllowUnknownCaForTest {
        fn new() -> Self {
            ALLOW_UNKNOWN_CA_FOR_TEST.with(|enabled| {
                assert!(
                    !enabled.replace(true),
                    "override TLS de teste ja estava ativo nesta thread"
                );
            });
            Self
        }
    }

    impl Drop for AllowUnknownCaForTest {
        fn drop(&mut self) {
            ALLOW_UNKNOWN_CA_FOR_TEST.with(|enabled| enabled.set(false));
        }
    }

    /// Ignora somente a CA autoassinada dos testes nesta thread. Nome,
    /// validade e demais verificacoes TLS continuam sob responsabilidade
    /// do WinHTTP. Nenhum certificado e instalado no Windows.
    pub(super) fn configure_test_tls_request(handle: Handle) -> Result<(), MetadataError> {
        if !ALLOW_UNKNOWN_CA_FOR_TEST.with(|enabled| enabled.get()) {
            return Ok(());
        }
        const TEST_WINHTTP_OPTION_SECURITY_FLAGS: u32 = 31;
        const TEST_SECURITY_FLAG_IGNORE_UNKNOWN_CA: u32 = 0x0000_0100;
        let mut flags = TEST_SECURITY_FLAG_IGNORE_UNKNOWN_CA;
        let ok = unsafe {
            WinHttpSetOption(
                handle,
                TEST_WINHTTP_OPTION_SECURITY_FLAGS,
                (&mut flags as *mut u32).cast(),
                std::mem::size_of::<u32>() as u32,
            )
        };
        check(ok)
    }

    fn file_time_offset(base: TestFileTime, days: i64) -> TestSystemTime {
        let timestamp = (u64::from(base.low) | (u64::from(base.high) << 32)) as i64
            + days * 24 * 60 * 60 * 10_000_000;
        let shifted = TestFileTime {
            low: timestamp as u32,
            high: (timestamp >> 32) as u32,
        };
        let mut time = unsafe { std::mem::zeroed::<TestSystemTime>() };
        let ok = unsafe { FileTimeToSystemTime(&shifted, &mut time) };
        assert_ne!(
            ok,
            0,
            "FileTimeToSystemTime: {}",
            io::Error::last_os_error()
        );
        time
    }

    /// Certificado autoassinado com chave privada em container temporario do
    /// usuario atual. O guard RAII remove o container em saidas normais e em
    /// unwinds; o certificado nunca e instalado nos repositorios do Windows.
    struct TestTlsIdentity {
        cert: Option<CertContext>,
        _key_container: TestKeyContainerCleanup,
    }

    struct TestKeyContainerCleanup {
        container: Vec<u16>,
    }

    impl Drop for TestKeyContainerCleanup {
        fn drop(&mut self) {
            let mut provider = 0usize;
            unsafe {
                let _ = CryptAcquireContextW(
                    &mut provider,
                    self.container.as_ptr(),
                    std::ptr::null(),
                    1,
                    16,
                );
            }
        }
    }

    impl TestTlsIdentity {
        fn new(common_name: &str) -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let name = format!(
                "fluxodm-probe-{}-{}-{}",
                std::process::id(),
                nanos,
                NEXT.fetch_add(1, Ordering::SeqCst)
            );
            let container: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
            // Criado antes do provider: em qualquer panic, o provider local
            // cai primeiro e o guard tenta excluir o keyset depois.
            let key_container_cleanup = TestKeyContainerCleanup {
                container: container.clone(),
            };
            let provider = AcquireOptions::new()
                .container(&name)
                .new_keyset(true)
                .silent(true)
                .acquire(ProviderType::rsa_full())
                .unwrap_or_else(|error| panic!("CryptAcquireContextW: {error}"));
            let mut key = 0usize;
            let generated = unsafe {
                CryptGenKey(provider.as_ptr() as usize, 1, (2048u32 << 16) | 1, &mut key)
            };
            assert_ne!(generated, 0, "CryptGenKey: {}", io::Error::last_os_error());
            let subject_text = format!("CN={common_name}");
            let subject_w: Vec<u16> = subject_text.encode_utf16().chain(Some(0)).collect();
            let mut encoded = vec![0u8; 512];
            let mut encoded_len = encoded.len() as u32;
            let converted = unsafe {
                CertStrToNameW(
                    1 | 0x10000,
                    subject_w.as_ptr(),
                    3,
                    std::ptr::null_mut(),
                    encoded.as_mut_ptr(),
                    &mut encoded_len,
                    std::ptr::null_mut(),
                )
            };
            assert_ne!(
                converted,
                0,
                "CertStrToNameW: {}",
                io::Error::last_os_error()
            );
            let mut subject = TestBlob {
                len: encoded_len,
                data: encoded.as_mut_ptr(),
            };
            let oid = b"1.2.840.113549.1.1.11\0";
            let mut signature = TestAlgorithm {
                oid: oid.as_ptr().cast(),
                parameters: TestBlob {
                    len: 0,
                    data: std::ptr::null_mut(),
                },
            };
            let mut key_info = TestKeyProviderInfo {
                container: container.as_ptr() as *mut u16,
                provider: std::ptr::null_mut(),
                provider_type: 1,
                flags: 0,
                param_count: 0,
                params: std::ptr::null_mut(),
                key_spec: 1,
            };
            let mut now = unsafe { std::mem::zeroed::<TestSystemTime>() };
            unsafe { GetSystemTime(&mut now) };
            let mut file_time = TestFileTime { low: 0, high: 0 };
            let converted = unsafe { SystemTimeToFileTime(&now, &mut file_time) };
            assert_ne!(
                converted,
                0,
                "SystemTimeToFileTime: {}",
                io::Error::last_os_error()
            );
            let mut start = file_time_offset(file_time, -1);
            let mut end = file_time_offset(file_time, 1);
            let raw = unsafe {
                CertCreateSelfSignCertificate(
                    0,
                    &mut subject,
                    0,
                    &mut key_info,
                    &mut signature,
                    &mut start,
                    &mut end,
                    std::ptr::null_mut(),
                )
            };
            assert!(
                !raw.is_null(),
                "CertCreateSelfSignCertificate: {}",
                io::Error::last_os_error()
            );
            unsafe {
                CryptDestroyKey(key);
            }
            drop(provider);
            let cert = unsafe { CertContext::from_ptr(raw) };
            Self {
                cert: Some(cert),
                _key_container: key_container_cleanup,
            }
        }

        fn cert(&self) -> &CertContext {
            self.cert.as_ref().expect("certificado de teste")
        }
    }

    impl Drop for TestTlsIdentity {
        fn drop(&mut self) {
            // Libera o contexto antes do guard excluir o container de chave.
            self.cert = None;
        }
    }

    struct RecordingStream {
        inner: TcpStream,
        captured: Arc<Mutex<Vec<u8>>>,
    }

    impl Read for RecordingStream {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            let count = self.inner.read(buf)?;
            if count > 0 {
                let mut captured = self.captured.lock().unwrap();
                if captured.len() < 8192 {
                    let take = count.min(8192 - captured.len());
                    captured.extend_from_slice(&buf[..take]);
                }
            }
            Ok(count)
        }
    }

    impl Write for RecordingStream {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.inner.write(buf)
        }

        fn flush(&mut self) -> io::Result<()> {
            self.inner.flush()
        }
    }

    struct TlsProbeServer {
        port: u16,
        hello: Arc<Mutex<Vec<u8>>>,
        requests: Arc<Mutex<Vec<String>>>,
        stop: Arc<AtomicBool>,
        handle: Option<JoinHandle<()>>,
    }

    impl TlsProbeServer {
        fn start(identity: &TestTlsIdentity) -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            listener.set_nonblocking(true).unwrap();
            let port = listener.local_addr().unwrap().port();
            let hello = Arc::new(Mutex::new(Vec::new()));
            let requests = Arc::new(Mutex::new(Vec::new()));
            let stop = Arc::new(AtomicBool::new(false));
            let cert = identity.cert().clone();
            let hello_thread = Arc::clone(&hello);
            let requests_thread = Arc::clone(&requests);
            let stop_thread = Arc::clone(&stop);
            let handle = thread::spawn(move || {
                while !stop_thread.load(Ordering::Acquire) {
                    match listener.accept() {
                        Ok((stream, _)) => {
                            let _ = stream.set_nonblocking(false);
                            let _ = stream.set_read_timeout(Some(Duration::from_millis(1500)));
                            let _ = stream.set_write_timeout(Some(Duration::from_millis(1500)));
                            let creds = match SchannelCred::builder()
                                .enabled_protocols(&[Protocol::Tls12])
                                .cert(cert.clone())
                                .acquire(Direction::Inbound)
                            {
                                Ok(creds) => creds,
                                Err(error) => {
                                    eprintln!("DEBUG cred acquire failed: {error:?}");
                                    continue;
                                }
                            };
                            let recorded = RecordingStream {
                                inner: stream,
                                captured: Arc::clone(&hello_thread),
                            };
                            let mut tls = match tls_stream::Builder::new().accept(creds, recorded) {
                                Ok(tls) => tls,
                                Err(tls_stream::HandshakeError::Failure(error)) => {
                                    eprintln!("DEBUG accept failed: {error:?}");
                                    continue;
                                }
                                Err(tls_stream::HandshakeError::Interrupted(_)) => {
                                    eprintln!("DEBUG accept interrupted");
                                    continue;
                                }
                            };
                            let mut request = Vec::new();
                            let mut buffer = [0u8; 2048];
                            while request.len() < 64 * 1024 {
                                match tls.read(&mut buffer) {
                                    Ok(0) => break,
                                    Ok(count) => {
                                        request.extend_from_slice(&buffer[..count]);
                                        if request.windows(4).any(|window| window == b"\r\n\r\n") {
                                            break;
                                        }
                                    }
                                    Err(_) => break,
                                }
                            }
                            if request.windows(4).any(|window| window == b"\r\n\r\n") {
                                requests_thread
                                    .lock()
                                    .unwrap()
                                    .push(String::from_utf8_lossy(&request).into_owned());
                                let response = b"HTTP/1.1 200 OK\r\nContent-Disposition: attachment; filename=\"tls-valido.iso\"\r\nContent-Type: application/x-iso9660-image\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
                                let _ = tls.write_all(response);
                                let _ = tls.flush();
                                let _ = tls.shutdown();
                            }
                        }
                        Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                            thread::sleep(Duration::from_millis(2));
                        }
                        Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                        Err(_) => break,
                    }
                }
            });
            Self {
                port,
                hello,
                requests,
                stop,
                handle: Some(handle),
            }
        }
    }

    impl Drop for TlsProbeServer {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::Release);
            if let Some(handle) = self.handle.take() {
                let _ = handle.join();
            }
        }
    }

    fn tls_test_context(host: &'static str) -> ProbeContext {
        let resolver: Resolver = Arc::new(
            move |resolved: &str, _port: u16| -> io::Result<Vec<IpAddr>> {
                if resolved.eq_ignore_ascii_case(host) {
                    Ok(vec![ip("127.0.0.1")])
                } else {
                    Err(io::Error::new(io::ErrorKind::Other, "dns"))
                }
            },
        );
        ProbeContext::for_tests_with_origin(resolver, OriginClass::Public)
    }

    #[test]
    fn https_test_only_unknown_ca_override_preserves_sni_and_hostname() {
        let _guard = HTTPS_TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let identity = TestTlsIdentity::new("tls.test");
        let server = TlsProbeServer::start(&identity);
        let context = tls_test_context("tls.test");
        let _allow_unknown_ca = AllowUnknownCaForTest::new();
        let url = format!(
            "https://tls.test:{}/arquivos/ubuntu.iso?token=abc",
            server.port
        );
        let metadata =
            probe_with_context(&url, &options(), &AtomicBool::new(false), &context).unwrap();
        assert_eq!(metadata.status, 200);
        assert_eq!(metadata.method, ProbeMethod::Head);
        assert_eq!(metadata.final_url, url);
        assert_eq!(metadata.content_disposition.len(), 1);
        assert!(metadata.content_disposition[0].contains("tls-valido.iso"));
        assert_eq!(
            metadata.content_type.as_deref(),
            Some("application/x-iso9660-image")
        );
        let hello = server.hello.lock().unwrap().clone();
        assert!(
            hello.len() >= 5 && hello[0] == 0x16,
            "esperado ClientHello real atraves do tunel autenticado: {:?}",
            &hello[..hello.len().min(32)]
        );
        assert!(
            hello.windows(b"tls.test".len()).any(|w| w == b"tls.test"),
            "SNI/hostname original deve permanecer no ClientHello"
        );
        let requests = server.requests.lock().unwrap().clone();
        assert_eq!(requests.len(), 1);
        assert!(
            request_first_line(&requests[0]).starts_with("HEAD /arquivos/ubuntu.iso?token=abc ")
        );
        assert!(request_has_header(&requests[0], "host"));
        assert!(
            requests[0].to_ascii_lowercase().contains("host: tls.test"),
            "Host original alterado: {:?}",
            requests[0]
        );
        let lowered = requests[0].to_ascii_lowercase();
        assert!(
            !lowered.contains("proxy-authorization") && !lowered.contains("proxy-connection"),
            "cabecalho do proxy vazou para o servidor HTTPS: {:?}",
            requests[0]
        );
    }

    #[test]
    fn https_rejects_untrusted_origin_certificate_before_any_http_request() {
        let _guard = HTTPS_TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let identity = TestTlsIdentity::new("tls.test");
        let server = TlsProbeServer::start(&identity);
        let context = tls_test_context("tls.test");
        let url = format!("https://tls.test:{}/arquivo.iso", server.port);
        let error =
            probe_with_context(&url, &options(), &AtomicBool::new(false), &context).unwrap_err();
        assert_eq!(
            error,
            MetadataError::TlsFailure,
            "certificado autoassinado nao confiavel deve falhar validacao"
        );
        assert!(
            server.requests.lock().unwrap().is_empty(),
            "nenhuma requisicao HTTP pode chegar ao servidor apos falha TLS"
        );
        let hello = server.hello.lock().unwrap().clone();
        assert!(
            hello.windows(b"tls.test".len()).any(|w| w == b"tls.test"),
            "o ClientHello deveria ter iniciado a validacao TLS"
        );
    }

    #[test]
    fn https_test_only_unknown_ca_override_still_rejects_wrong_hostname() {
        let _guard = HTTPS_TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let identity = TestTlsIdentity::new("outro-host.test");
        let server = TlsProbeServer::start(&identity);
        let context = tls_test_context("tls.test");
        let _allow_unknown_ca = AllowUnknownCaForTest::new();
        let url = format!("https://tls.test:{}/arquivo.iso", server.port);
        let error =
            probe_with_context(&url, &options(), &AtomicBool::new(false), &context).unwrap_err();
        assert_eq!(
            error,
            MetadataError::TlsFailure,
            "certificado de outro hostname deve falhar mesmo ignorando somente a CA de teste"
        );
        assert!(
            server.requests.lock().unwrap().is_empty(),
            "nenhuma requisicao HTTP pode chegar ao servidor com hostname invalido"
        );
    }

    #[test]
    fn production_tls_policy_never_disables_verification_checks() {
        let source = include_str!("http_metadata.rs");
        let production = source.split("mod tests {").next().unwrap_or(source);
        for forbidden in [
            "WINHTTP_OPTION_SECURITY_FLAGS",
            "SECURITY_FLAG_IGNORE",
            "WINHTTP_OPTION_SERVER_CERT_CONTEXT",
        ] {
            assert!(
                !production.contains(forbidden),
                "configuracao insegura TLS encontrada na producao: {forbidden}"
            );
        }
        assert!(production.contains("WINHTTP_FLAG_SECURE"));
        assert!(production.contains("WINHTTP_AUTOLOGON_SECURITY_LEVEL_HIGH"));
    }

    #[test]
    fn production_timeout_configuration_checks_winhttp_returns() {
        let source = include_str!("http_metadata.rs");
        let production = source.split("mod tests {").next().unwrap_or(source);
        assert!(production.contains("check(WinHttpSetTimeouts("));
        assert!(production.contains("finish_call(request_timeouts)?"));
        assert!(!production.contains("let _ = WinHttpSetTimeouts"));
        assert!(!production.contains("let _ = WinHttpSetOption"));
        let failure = unsafe { check(WinHttpSetTimeouts(null_mut(), 1000, 1000, 1000, 1000)) };
        assert!(
            failure.is_err(),
            "retorno falsificado de WinHttpSetTimeouts deveria propagar erro"
        );
    }

    #[test]
    fn local_proxy_requires_per_query_token_and_strips_proxy_authorization() {
        let first = generate_proxy_password().unwrap();
        let second = generate_proxy_password().unwrap();
        assert_ne!(first, second, "token deve ser novo a cada consulta");
        assert_eq!(first.len(), 64);
        assert!(first.bytes().all(|byte| byte.is_ascii_hexdigit()));
        assert_ne!(
            expected_proxy_credential(&first),
            expected_proxy_credential(&second)
        );
        assert!(constant_time_eq(b"token", b"token"));
        assert!(!constant_time_eq(b"token", b"tokeN"));
        assert!(!constant_time_eq(b"token", b"token "));

        let target = TestServer::start(|_, _| {
            TestResponse::bytes(response(
                200,
                "OK",
                &[("Content-Disposition", "attachment; filename=\"auth.iso\"")],
                b"",
            ))
        });
        let target_port = target.addr.port();
        let password = "token-de-teste-do-proxy";
        let proxy = RawPinnedProxy::start(
            "pinned.test",
            target_port,
            expected_proxy_credential(password),
            false,
            vec![target.addr],
        );
        let request = |authorization: Option<&str>| {
            let mut request = format!(
                "GET http://pinned.test:{target_port}/arquivo.bin?x=1 HTTP/1.1\r\nHost: pinned.test:{target_port}\r\nX-Teste: preservado\r\n"
            );
            if let Some(header) = authorization {
                request.push_str(header);
                request.push_str("\r\n");
            }
            request.push_str("\r\n");
            request
        };

        let missing = raw_exchange(proxy.addr, request(None).as_bytes());
        assert!(
            missing.starts_with("HTTP/1.1 407"),
            "sem token deveria receber 407: {missing:?}"
        );
        assert!(
            missing
                .to_ascii_lowercase()
                .contains("proxy-authenticate: basic"),
            "desafio Basic ausente: {missing:?}"
        );
        assert_eq!(target.request_count(), 0, "sem token nao pode encaminhar");

        let wrong_header = basic_proxy_header("token-errado");
        let wrong = raw_exchange(proxy.addr, request(Some(&wrong_header)).as_bytes());
        assert!(
            wrong.starts_with("HTTP/1.1 407"),
            "token incorreto deveria receber 407: {wrong:?}"
        );
        assert_eq!(
            target.request_count(),
            0,
            "token incorreto nao pode encaminhar"
        );

        let valid_header = basic_proxy_header(password);
        let valid = raw_exchange(proxy.addr, request(Some(&valid_header)).as_bytes());
        assert!(
            valid.starts_with("HTTP/1.1 200"),
            "token correto deveria encaminhar: {valid:?}"
        );
        wait_for_requests(&target, 1);
        let requests = target.requests();
        assert_eq!(requests.len(), 1);
        let forwarded = &requests[0];
        assert!(
            forwarded.starts_with("GET /arquivo.bin?x=1 HTTP/1.1\r\n"),
            "requisicao deveria virar origin-form: {forwarded:?}"
        );
        assert!(
            forwarded.to_ascii_lowercase().contains("host: pinned.test"),
            "Host deveria ser preservado: {forwarded:?}"
        );
        assert!(
            forwarded
                .to_ascii_lowercase()
                .contains("x-teste: preservado"),
            "cabecalho comum deveria ser preservado: {forwarded:?}"
        );
        assert!(
            !forwarded
                .to_ascii_lowercase()
                .contains("proxy-authorization")
                && !forwarded.to_ascii_lowercase().contains("proxy-connection")
                && !forwarded.contains(password),
            "autenticacao do proxy nao pode chegar ao servidor: {forwarded:?}"
        );
    }

    #[test]
    fn local_proxy_handles_simultaneous_attempts_without_leaking_token() {
        let target = TestServer::start(|_, _| TestResponse::bytes(response(200, "OK", &[], b"")));
        let target_port = target.addr.port();
        let password = "token-concorrencia";
        let proxy = Arc::new(RawPinnedProxy::start(
            "pinned.test",
            target_port,
            expected_proxy_credential(password),
            false,
            vec![target.addr],
        ));
        let barrier = Arc::new(Barrier::new(8));
        let mut handles = Vec::new();
        for index in 0..8 {
            let proxy_addr = proxy.addr;
            let barrier = Arc::clone(&barrier);
            let password = password.to_owned();
            handles.push(thread::spawn(move || {
                let authorization = if index == 0 {
                    Some(basic_proxy_header(&password))
                } else if index % 2 == 1 {
                    None
                } else {
                    Some(basic_proxy_header(&format!("errado-{index}")))
                };
                let mut request = format!(
                    "GET http://pinned.test:{target_port}/concorrente/{index} HTTP/1.1\r\nHost: pinned.test:{target_port}\r\n"
                );
                if let Some(header) = authorization {
                    request.push_str(&header);
                    request.push_str("\r\n");
                }
                request.push_str("\r\n");
                barrier.wait();
                raw_exchange(proxy_addr, request.as_bytes())
            }));
        }
        let responses: Vec<String> = handles
            .into_iter()
            .map(|handle| handle.join().unwrap())
            .collect();
        assert!(
            responses[0].starts_with("HTTP/1.1 200"),
            "conexao legitima deveria passar: {:?}",
            responses[0]
        );
        for (index, response) in responses.iter().enumerate().skip(1) {
            assert!(
                response.starts_with("HTTP/1.1 407"),
                "tentativa {index} sem token valido deveria ser rejeitada: {response:?}"
            );
        }
        wait_for_requests(&target, 1);
        thread::sleep(Duration::from_millis(40));
        assert_eq!(
            target.request_count(),
            1,
            "somente a tentativa autenticada pode alcancar o servidor"
        );
        let requests = target.requests();
        assert!(requests[0].starts_with("GET /concorrente/0 HTTP/1.1\r\n"));
        assert!(!requests[0]
            .to_ascii_lowercase()
            .contains("proxy-authorization"));
        assert!(!requests[0].contains(password));
    }

    #[test]
    fn authenticated_proxy_preserves_connect_tunnel_for_https() {
        let target_listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let target_addr = target_listener.local_addr().unwrap();
        target_listener.set_nonblocking(true).unwrap();
        let accepted = Arc::new(AtomicUsize::new(0));
        let accepted_server = Arc::clone(&accepted);
        let stop_target = Arc::new(AtomicBool::new(false));
        let stop_server = Arc::clone(&stop_target);
        let target = thread::spawn(move || {
            while !stop_server.load(Ordering::Acquire) {
                match target_listener.accept() {
                    Ok((mut stream, _)) => {
                        // Listener nao bloqueante: o socket aceito deve ser bloqueante.
                        stream
                            .set_nonblocking(false)
                            .expect("CONNECT test target accepted socket blocking mode");
                        accepted_server.fetch_add(1, Ordering::SeqCst);
                        thread::spawn(move || {
                            let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
                            let mut buffer = [0u8; 128];
                            if let Ok(count) = stream.read(&mut buffer) {
                                if count > 0 {
                                    let _ = stream.write_all(&buffer[..count]);
                                }
                            }
                        });
                    }
                    Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(2));
                    }
                    Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                    Err(_) => break,
                }
            }
        });
        let target_port = target_addr.port();
        let password = "token-connect";
        let proxy = RawPinnedProxy::start(
            "tls.pinned.test",
            target_port,
            expected_proxy_credential(password),
            true,
            vec![target_addr],
        );
        let connect = |authorization: Option<&str>| {
            let mut request = format!(
                "CONNECT tls.pinned.test:{target_port} HTTP/1.1\r\nHost: tls.pinned.test:{target_port}\r\n"
            );
            if let Some(header) = authorization {
                request.push_str(header);
                request.push_str("\r\n");
            }
            request.push_str("\r\n");
            request
        };
        let missing = raw_exchange(proxy.addr, connect(None).as_bytes());
        assert!(missing.starts_with("HTTP/1.1 407"), "{missing:?}");
        let wrong = raw_exchange(
            proxy.addr,
            connect(Some(&basic_proxy_header("errado"))).as_bytes(),
        );
        assert!(wrong.starts_with("HTTP/1.1 407"), "{wrong:?}");
        thread::sleep(Duration::from_millis(20));
        assert_eq!(
            accepted.load(Ordering::SeqCst),
            0,
            "CONNECT sem token nao pode abrir tunel"
        );

        let valid_header = basic_proxy_header(password);
        let mut stream = TcpStream::connect(proxy.addr).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        stream
            .write_all(connect(Some(&valid_header)).as_bytes())
            .unwrap();
        stream.flush().unwrap();
        let mut head = Vec::new();
        let mut byte = [0u8; 1];
        while !head.windows(4).any(|window| window == b"\r\n\r\n") && head.len() < 8192 {
            let count = stream.read(&mut byte).unwrap();
            if count == 0 {
                break;
            }
            head.extend_from_slice(&byte[..count]);
        }
        let head_text = String::from_utf8_lossy(&head);
        assert!(
            head_text.starts_with("HTTP/1.1 200"),
            "CONNECT autenticado deveria abrir tunel: {head_text:?}"
        );
        let payload = b"tls-opaco-de-teste";
        stream.write_all(payload).unwrap();
        stream.flush().unwrap();
        let mut echoed = vec![0u8; payload.len()];
        stream.read_exact(&mut echoed).unwrap();
        assert_eq!(&echoed, payload);
        assert_eq!(accepted.load(Ordering::SeqCst), 1);
        drop(stream);
        drop(proxy);
        stop_target.store(true, Ordering::Release);
        target.join().unwrap();
    }

    #[test]
    fn opaque_final_url_preserves_original_and_usable_final_url_wins() {
        assert!(final_url_has_usable_filename(
            "https://cdn.test/files/Ubuntu.ISO?token=1"
        ));
        assert!(final_url_has_usable_filename("https://cdn.test/a.tar.gz"));
        assert!(final_url_has_usable_filename("https://cdn.test/a.7z"));
        for opaque in [
            "https://cdn.test/blob/8f3a2c",
            "https://cdn.test/blob/8f3a2c/download",
            "https://cdn.test/v1.2",
            "https://cdn.test/arquivo.123",
            "https://cdn.test/",
            "https://cdn.test/a%2Fb.iso",
        ] {
            assert!(!final_url_has_usable_filename(opaque), "{opaque}");
        }

        let metadata = |final_url: &str, cd: Option<&str>, ct: Option<&str>| HttpMetadata {
            requested_url: "https://origin.test/download/ubuntu-24.04.iso?token=abc".to_owned(),
            final_url: final_url.to_owned(),
            status: 200,
            method: ProbeMethod::Head,
            redirect_count: 1,
            content_disposition: cd.map(|v| vec![v.to_owned()]).unwrap_or_default(),
            content_type: ct.map(str::to_owned),
        };
        let original = "https://origin.test/download/ubuntu-24.04.iso?token=abc";
        let opaque = metadata("https://cdn.test/blob/8f3a2c", None, None);
        assert_eq!(
            resolve_filename(&opaque, original, None, DestinationState::Automatic).as_deref(),
            Some("ubuntu-24.04.iso")
        );
        let opaque_with_header = metadata(
            "https://cdn.test/blob/8f3a2c",
            Some("attachment; filename=\"real.pdf\""),
            Some("application/pdf"),
        );
        assert_eq!(
            resolve_filename(
                &opaque_with_header,
                original,
                None,
                DestinationState::Automatic
            )
            .as_deref(),
            Some("real.pdf")
        );
        let usable = metadata("https://cdn.test/files/actual.iso", None, None);
        assert_eq!(
            resolve_filename(&usable, original, None, DestinationState::Automatic).as_deref(),
            Some("actual.iso")
        );
        assert_eq!(
            resolve_filename(&usable, original, None, DestinationState::Manual),
            None
        );
    }

    #[test]
    fn resolution_preserves_stage_one_priorities_sanitization_and_mime_rules() {
        let base = HttpMetadata {
            requested_url: "https://origin.test/baixar".to_owned(),
            final_url: "https://cdn.test/blob/8f3a2c".to_owned(),
            status: 200,
            method: ProbeMethod::Head,
            redirect_count: 1,
            content_disposition: Vec::new(),
            content_type: None,
        };
        let resolved = |cd: Vec<&str>,
                        ct: Option<&str>,
                        original: &str,
                        provided: Option<&str>,
                        destination: DestinationState| {
            let metadata = HttpMetadata {
                content_disposition: cd.into_iter().map(str::to_owned).collect(),
                content_type: ct.map(str::to_owned),
                ..base.clone()
            };
            resolve_filename(&metadata, original, provided, destination)
        };
        let original = "https://origin.test/baixar/arquivo.bin?token=1";
        // Content-Disposition vence nome fornecido, URL final e URL original.
        assert_eq!(
            resolved(
                vec![
                    "attachment; filename=\"../..\"",
                    "attachment; filename=\"fallback.pdf\"; filename*=UTF-8''Relat%C3%B3rio%20Final.pdf",
                ],
                Some("application/octet-stream"),
                original,
                Some("navegador.bin"),
                DestinationState::Automatic,
            )
            .as_deref(),
            Some("Relat\u{00F3}rio Final.pdf")
        );
        // Vario Content-Disposition: usa o primeiro cabecalho com nome valido.
        assert_eq!(
            resolved(
                vec![
                    "inline; filename=\"..\"",
                    "attachment; filename=\"segundo.zip\""
                ],
                None,
                original,
                None,
                DestinationState::Automatic,
            )
            .as_deref(),
            Some("segundo.zip")
        );
        // Nome fornecido nao provisorio vence URL; provisorio e ignorado.
        assert_eq!(
            resolved(
                vec![],
                None,
                original,
                Some("escolhido.pdf"),
                DestinationState::Automatic
            )
            .as_deref(),
            Some("escolhido.pdf")
        );
        assert_eq!(
            resolved(
                vec![],
                Some("application/pdf"),
                "https://origin.test/download/ubuntu.iso",
                Some("Unconfirmed 42.crdownload"),
                DestinationState::Automatic
            )
            .as_deref(),
            Some("ubuntu.iso")
        );
        // Content-Type conhecido troca apenas .bin ou completa nome sem extensao.
        assert_eq!(
            resolved(
                vec![],
                Some("application/pdf"),
                original,
                None,
                DestinationState::Automatic
            )
            .as_deref(),
            Some("arquivo.pdf")
        );
        assert_eq!(
            resolved(
                vec![],
                Some("application/octet-stream"),
                original,
                None,
                DestinationState::Automatic
            )
            .as_deref(),
            Some("arquivo.bin")
        );
        assert_eq!(
            resolved(
                vec![],
                Some("image/png"),
                "https://origin.test/download/sem-extensao",
                None,
                DestinationState::Automatic
            )
            .as_deref(),
            Some("sem-extensao.png")
        );
        assert_eq!(
            resolved(
                vec![],
                Some("application/pdf"),
                "https://origin.test/download/arquivo.iso",
                None,
                DestinationState::Automatic
            )
            .as_deref(),
            Some("arquivo.iso")
        );
        // Sanitizacao: traversal, nome reservado, caracteres invalidos e limite.
        assert_eq!(
            resolved(
                vec!["attachment; filename=\"../../CON.txt\""],
                None,
                original,
                None,
                DestinationState::Automatic,
            )
            .as_deref(),
            Some("_CON.txt")
        );
        assert_eq!(
            resolved(
                vec!["attachment; filename=\"a:b?.pdf\""],
                None,
                original,
                None,
                DestinationState::Automatic,
            )
            .as_deref(),
            Some("a_b_.pdf")
        );
        let long = format!("attachment; filename=\"{}.pdf\"", "x".repeat(400));
        let long_name = resolved(
            vec![&long],
            None,
            original,
            None,
            DestinationState::Automatic,
        )
        .unwrap();
        assert_eq!(long_name.len(), crate::http_filename::MAX_FILENAME_BYTES);
        assert!(long_name.ends_with(".pdf"));
        assert!(crate::browser_bridge::valid_filename(&long_name));
        // Destino manual nunca e alterado, mesmo com todas as evidencias.
        assert_eq!(
            resolved(
                vec!["attachment; filename=\"servidor.pdf\""],
                Some("application/pdf"),
                original,
                Some("navegador.zip"),
                DestinationState::Manual,
            ),
            None
        );
    }

    fn wait_for_request_count(server: &TestServer, expected: usize) {
        let deadline = Instant::now() + Duration::from_secs(2);
        while Instant::now() < deadline {
            if server.request_count() >= expected {
                return;
            }
            thread::sleep(Duration::from_millis(5));
        }
        panic!(
            "servidor recebeu {} requisicoes; esperado ao menos {expected}",
            server.request_count()
        );
    }

    #[test]
    fn head_success_is_preferred_and_extracts_headers_without_sensitive_data() {
        let server = TestServer::start(|_request, _| {
            TestResponse::bytes(response(
                200,
                "OK",
                &[
                    (
                        "Content-Disposition",
                        "attachment; filename=\"servidor.pdf\"; filename*=UTF-8''Relat%C3%B3rio%20Final.pdf",
                    ),
                    ("Content-Type", "application/pdf; charset=binary"),
                ],
                b"",
            ))
        });
        let url = format!(
            "{}#fragmento-nao-enviado",
            server.url("/files/arquivo?token=abc%2F1&expires=99")
        );
        let cancel = AtomicBool::new(false);
        let metadata = probe_http_metadata(&url, &options(), &cancel).unwrap();
        assert_eq!(metadata.method, ProbeMethod::Head);
        assert_eq!(metadata.status, 200);
        assert_eq!(metadata.redirect_count, 0);
        assert_eq!(
            metadata.requested_url,
            server.url("/files/arquivo?token=abc%2F1&expires=99")
        );
        assert_eq!(metadata.final_url, metadata.requested_url);
        assert_eq!(metadata.content_disposition.len(), 1);
        assert_eq!(
            metadata.content_type.as_deref(),
            Some("application/pdf; charset=binary")
        );
        assert_eq!(
            resolve_filename(
                &metadata,
                &metadata.requested_url,
                None,
                DestinationState::Automatic
            )
            .as_deref(),
            Some("Relat\u{00F3}rio Final.pdf")
        );

        let requests = server.requests();
        assert_eq!(requests.len(), 1);
        let request = &requests[0];
        assert!(request_first_line(request)
            .starts_with("HEAD /files/arquivo?token=abc%2F1&expires=99 HTTP/1.1"));
        assert!(!request.contains("fragmento-nao-enviado"));
        assert!(request_has_header(request, "accept-encoding"));
        assert!(request
            .to_ascii_lowercase()
            .contains("accept-encoding: identity"));
        assert!(!request_has_header(request, "range"));
        for forbidden in ["cookie", "authorization", "proxy-authorization", "referer"] {
            assert!(!request_has_header(request, forbidden), "{forbidden}");
        }
    }

    #[test]
    fn head_405_and_501_fall_back_once_to_get_range_zero() {
        for (status, reason) in [(405u16, "Method Not Allowed"), (501u16, "Not Implemented")] {
            let server = TestServer::start(move |request, _| {
                if request.starts_with("HEAD ") {
                    TestResponse::bytes(status_response(status, reason))
                } else if request.starts_with("GET ") {
                    TestResponse::bytes(response(
                        206,
                        "Partial Content",
                        &[
                            ("Content-Disposition", "attachment; filename=\"real.iso\""),
                            ("Content-Type", "application/octet-stream"),
                            ("Content-Range", "bytes 0-0/500"),
                        ],
                        b"x",
                    ))
                } else {
                    TestResponse::bytes(status_response(500, "Unexpected"))
                }
            });
            let url = server.url("/download?token=xyz");
            let metadata = probe_http_metadata(&url, &options(), &AtomicBool::new(false)).unwrap();
            assert_eq!(metadata.method, ProbeMethod::GetRange, "status {status}");
            assert_eq!(metadata.status, 206);
            assert_eq!(metadata.redirect_count, 0);
            assert_eq!(
                resolve_filename(&metadata, &url, None, DestinationState::Automatic).as_deref(),
                Some("real.iso")
            );
            let requests = server.requests();
            assert_eq!(requests.len(), 2, "status {status}");
            assert!(
                request_first_line(&requests[0]).starts_with("HEAD /download?token=xyz HTTP/1.1")
            );
            assert!(
                request_first_line(&requests[1]).starts_with("GET /download?token=xyz HTTP/1.1")
            );
            let get = requests[1].to_ascii_lowercase();
            assert!(get.contains("range: bytes=0-0"), "{get}");
            assert!(get.contains("accept-encoding: identity"));
            for forbidden in ["cookie", "authorization", "proxy-authorization", "referer"] {
                assert!(!request_has_header(&requests[1], forbidden), "{forbidden}");
            }
        }
    }

    #[test]
    fn statuses_other_than_405_and_501_never_fall_back_to_get() {
        for (status, reason) in [
            (401u16, "Unauthorized"),
            (403u16, "Forbidden"),
            (404u16, "Not Found"),
            (407u16, "Proxy Authentication Required"),
            (429u16, "Too Many Requests"),
            (500u16, "Internal Server Error"),
            (503u16, "Service Unavailable"),
        ] {
            let server = TestServer::start(move |_request, _| {
                TestResponse::bytes(status_response(status, reason))
            });
            let error = probe_http_metadata(
                &server.url("/blocked?token=secret"),
                &options(),
                &AtomicBool::new(false),
            )
            .unwrap_err();
            assert_eq!(error, MetadataError::HttpStatus(status), "status {status}");
            let requests = server.requests();
            assert_eq!(requests.len(), 1, "status {status}");
            assert!(request_first_line(&requests[0]).starts_with("HEAD /blocked?token=secret "));
        }
    }

    #[test]
    fn receive_timeout_is_bounded_and_does_not_fall_back() {
        let server =
            TestServer::start(|_request, _| TestResponse::hold_only(Duration::from_millis(1500)));
        let mut opts = options();
        opts.receive_timeout = Duration::from_millis(150);
        opts.send_timeout = Duration::from_millis(150);
        opts.resolve_timeout = Duration::from_millis(150);
        opts.connect_timeout = Duration::from_millis(150);
        opts.total_timeout = Duration::from_millis(400);
        let started = Instant::now();
        let error =
            probe_http_metadata(&server.url("/slow"), &opts, &AtomicBool::new(false)).unwrap_err();
        assert_eq!(error, MetadataError::Timeout);
        assert!(
            started.elapsed() < Duration::from_millis(1100),
            "timeout demorou {:?}",
            started.elapsed()
        );
        let requests = server.requests();
        assert_eq!(requests.len(), 1);
        assert!(request_first_line(&requests[0]).starts_with("HEAD /slow "));
    }

    #[test]
    fn cancellation_before_and_during_probe_is_honored() {
        let server = TestServer::start(|_request, _| {
            TestResponse::bytes(response(
                200,
                "OK",
                &[("Content-Disposition", "attachment; filename=\"x.pdf\"")],
                b"",
            ))
        });
        let cancel = AtomicBool::new(true);
        assert_eq!(
            probe_http_metadata(&server.url("/file"), &options(), &cancel).unwrap_err(),
            MetadataError::Cancelled
        );
        assert_eq!(server.request_count(), 0);
        drop(server);

        let server = TestServer::start(|_request, _| {
            TestResponse::delayed(
                response(
                    200,
                    "OK",
                    &[("Content-Disposition", "attachment; filename=\"x.pdf\"")],
                    b"",
                ),
                Duration::from_millis(250),
            )
        });
        let url = server.url("/file");
        let cancel = Arc::new(AtomicBool::new(false));
        let cancel_thread = Arc::clone(&cancel);
        let handle =
            thread::spawn(move || probe_http_metadata(&url, &options(), cancel_thread.as_ref()));
        wait_for_request_count(&server, 1);
        cancel.store(true, Ordering::Release);
        let result = handle.join().unwrap();
        assert_eq!(result.unwrap_err(), MetadataError::Cancelled);
        assert_eq!(server.request_count(), 1);
    }

    #[test]
    fn async_callback_context_does_not_reach_a_later_request() {
        let first = AsyncSubscription::new().unwrap();
        let old_id = first.id;
        let second = AsyncSubscription::new().unwrap();
        assert_ne!(old_id, second.id);
        unsafe {
            winhttp_callback(
                null_mut(),
                old_id,
                WINHTTP_CALLBACK_STATUS_SENDREQUEST_COMPLETE,
                null_mut(),
                0,
            );
        }
        first
            .wait(
                AsyncEvent::Sent,
                Instant::now() + Duration::from_secs(1),
                &AtomicBool::new(false),
            )
            .unwrap();
        drop(first);
        assert!(!async_callbacks().lock().unwrap().contains_key(&old_id));
        unsafe {
            // Simula notificacao tardia de uma requisicao cancelada.
            winhttp_callback(
                null_mut(),
                old_id,
                WINHTTP_CALLBACK_STATUS_HEADERS_AVAILABLE,
                null_mut(),
                0,
            );
        }
        assert!(matches!(
            second.receiver.try_recv(),
            Err(mpsc::TryRecvError::Empty)
        ));
        let mut error = WinHttpAsyncResult {
            result: 0,
            error: ERROR_WINHTTP_TIMEOUT as u32,
        };
        unsafe {
            winhttp_callback(
                null_mut(),
                second.id,
                WINHTTP_CALLBACK_STATUS_REQUEST_ERROR,
                (&mut error as *mut WinHttpAsyncResult).cast(),
                std::mem::size_of::<WinHttpAsyncResult>() as u32,
            );
        }
        assert_eq!(
            second.wait(
                AsyncEvent::Headers,
                Instant::now() + Duration::from_secs(1),
                &AtomicBool::new(false)
            ),
            Err(MetadataError::Timeout)
        );
    }

    #[test]
    fn cancellation_interrupts_pending_receive_with_long_transport_timeout() {
        let server = TestServer::start(|_, _| TestResponse::hold_only(Duration::from_millis(1800)));
        let url = server.url("/pending");
        let cancel = Arc::new(AtomicBool::new(false));
        let token = Arc::clone(&cancel);
        let handle = thread::spawn(move || {
            let mut opts = options();
            opts.receive_timeout = Duration::from_secs(5);
            opts.total_timeout = Duration::from_secs(6);
            probe_http_metadata(&url, &opts, &token)
        });
        wait_for_request_count(&server, 1);
        let started = Instant::now();
        cancel.store(true, Ordering::Release);
        assert_eq!(
            handle.join().unwrap().unwrap_err(),
            MetadataError::Cancelled
        );
        assert!(
            started.elapsed() < Duration::from_millis(1000),
            "cancelamento demorou {:?}",
            started.elapsed()
        );
        assert_eq!(server.request_count(), 1);
    }

    #[test]
    fn follows_each_redirect_status_with_head_and_valid_location() {
        for status in [301u16, 302, 303, 307, 308] {
            let server = TestServer::start(move |request, _| {
                if request.starts_with("HEAD /start ") {
                    TestResponse::bytes(response(
                        status,
                        "Redirect",
                        &[("Location", "/next?keep=1")],
                        b"",
                    ))
                } else if request.starts_with("HEAD /next?keep=1 ") {
                    TestResponse::bytes(response(
                        200,
                        "OK",
                        &[("Content-Disposition", "attachment; filename=\"ok.pdf\"")],
                        b"",
                    ))
                } else {
                    TestResponse::bytes(status_response(500, "Unexpected"))
                }
            });
            let url = server.url("/start");
            let metadata = probe_http_metadata(&url, &options(), &AtomicBool::new(false)).unwrap();
            assert_eq!(metadata.redirect_count, 1, "status {status}");
            assert_eq!(metadata.method, ProbeMethod::Head);
            assert_eq!(metadata.final_url, server.url("/next?keep=1"));
            let requests = server.requests();
            assert_eq!(requests.len(), 2, "status {status}");
            assert!(request_first_line(&requests[0]).starts_with("HEAD /start "));
            assert!(request_first_line(&requests[1]).starts_with("HEAD /next?keep=1 "));
        }
    }

    #[test]
    fn follows_relative_and_absolute_redirects_preserving_queries() {
        let target = TestServer::start(|request, _| {
            if request_first_line(request).starts_with("HEAD /final/file.iso?token=from-target ") {
                TestResponse::bytes(response(
                    200,
                    "OK",
                    &[
                        ("Content-Disposition", "attachment; filename=\"final.iso\""),
                        ("Content-Type", "application/pdf"),
                    ],
                    b"",
                ))
            } else {
                TestResponse::bytes(status_response(500, "Unexpected"))
            }
        });
        let absolute_target = target.url("/final/file.iso?token=from-target");
        let first = TestServer::start(move |request, _| {
            if request_first_line(request).starts_with("HEAD /start?token=abc ") {
                TestResponse::bytes(response(
                    302,
                    "Found",
                    &[("Location", "/stage?step=2")],
                    b"",
                ))
            } else if request_first_line(request).starts_with("HEAD /stage?step=2 ") {
                TestResponse::bytes(response(
                    307,
                    "Temporary Redirect",
                    &[("Location", absolute_target.as_str())],
                    b"",
                ))
            } else {
                TestResponse::bytes(status_response(500, "Unexpected"))
            }
        });
        let original = first.url("/start?token=abc#frag");
        let metadata = probe_http_metadata(&original, &options(), &AtomicBool::new(false)).unwrap();
        assert_eq!(metadata.redirect_count, 2);
        assert_eq!(metadata.method, ProbeMethod::Head);
        assert_eq!(
            metadata.final_url,
            target.url("/final/file.iso?token=from-target")
        );
        assert_eq!(metadata.requested_url, first.url("/start?token=abc"));
        assert_eq!(
            resolve_filename(&metadata, &original, None, DestinationState::Automatic).as_deref(),
            Some("final.iso"),
            "extensao valida nao pode ser trocada por Content-Type diferente"
        );
        let first_requests = first.requests();
        assert_eq!(first_requests.len(), 2);
        assert!(request_first_line(&first_requests[0]).starts_with("HEAD /start?token=abc "));
        assert!(request_first_line(&first_requests[1]).starts_with("HEAD /stage?step=2 "));
        let target_requests = target.requests();
        assert_eq!(target_requests.len(), 1);
        assert!(request_first_line(&target_requests[0])
            .starts_with("HEAD /final/file.iso?token=from-target "));
    }

    #[test]
    fn rejects_invalid_redirects_without_extra_requests() {
        let missing =
            TestServer::start(|_, _| TestResponse::bytes(response(302, "Found", &[], b"")));
        assert_eq!(
            probe_http_metadata(&missing.url("/start"), &options(), &AtomicBool::new(false))
                .unwrap_err(),
            MetadataError::RedirectMissingLocation
        );
        assert_eq!(missing.request_count(), 1);

        for (index, location) in [
            "ftp://example.test/file",
            "file:///C:/Windows/win.ini",
            "javascript:alert(1)",
            "http://user:pass@127.0.0.1/file",
            "//user:pass@127.0.0.1/file",
        ]
        .into_iter()
        .enumerate()
        {
            let header = location.to_owned();
            let server = TestServer::start(move |_, _| {
                TestResponse::bytes(response(
                    302,
                    "Found",
                    &[("Location", header.as_str())],
                    b"",
                ))
            });
            let error =
                probe_http_metadata(&server.url("/start"), &options(), &AtomicBool::new(false))
                    .unwrap_err();
            assert_eq!(
                error,
                MetadataError::RedirectInvalid,
                "caso {index}: {location}"
            );
            assert_eq!(server.request_count(), 1, "caso {index}");
        }

        let loop_server = TestServer::start(|request, _| {
            if request_first_line(request).starts_with("HEAD /a ") {
                TestResponse::bytes(response(302, "Found", &[("Location", "/b")], b""))
            } else {
                TestResponse::bytes(response(302, "Found", &[("Location", "/a")], b""))
            }
        });
        assert_eq!(
            probe_http_metadata(&loop_server.url("/a"), &options(), &AtomicBool::new(false))
                .unwrap_err(),
            MetadataError::RedirectLoop
        );
        let loop_requests = loop_server.requests();
        assert_eq!(loop_requests.len(), 2);
        assert!(request_first_line(&loop_requests[0]).starts_with("HEAD /a "));
        assert!(request_first_line(&loop_requests[1]).starts_with("HEAD /b "));

        let chain = TestServer::start(|request, _| {
            let path = request_first_line(request)
                .split_whitespace()
                .nth(1)
                .unwrap_or("/r/0");
            let next = if path == "/r/2" {
                "/r/3".to_owned()
            } else if path == "/r/1" {
                "/r/2".to_owned()
            } else {
                "/r/1".to_owned()
            };
            TestResponse::bytes(response(302, "Found", &[("Location", next.as_str())], b""))
        });
        let mut opts = options();
        opts.max_redirects = 2;
        assert_eq!(
            probe_http_metadata(&chain.url("/r/0"), &opts, &AtomicBool::new(false)).unwrap_err(),
            MetadataError::RedirectLimit
        );
        let chain_requests = chain.requests();
        assert_eq!(chain_requests.len(), 3);
        for (index, request) in chain_requests.iter().enumerate() {
            assert!(request_first_line(request).starts_with(&format!("HEAD /r/{index} ")));
        }
    }

    #[test]
    fn blocks_redirect_from_public_origin_to_internal_or_unverifiable_target() {
        let target = TestServer::start(|_, _| {
            TestResponse::bytes(response(
                200,
                "OK",
                &[(
                    "Content-Disposition",
                    "attachment; filename=\"interna.pdf\"",
                )],
                b"",
            ))
        });
        let target_url = target.url("/arquivo-da-rede-interna");
        let first = TestServer::start(move |_, _| {
            TestResponse::bytes(response(
                302,
                "Found",
                &[("Location", target_url.as_str())],
                b"",
            ))
        });
        let context =
            ProbeContext::for_tests_with_origin(Arc::new(system_resolver), OriginClass::Public);
        let error = probe_with_context(
            &first.url("/publico"),
            &options(),
            &AtomicBool::new(false),
            &context,
        )
        .unwrap_err();
        assert_eq!(error, MetadataError::RedirectBlockedTarget);
        assert_eq!(first.request_count(), 1);
        assert_eq!(
            target.request_count(),
            0,
            "destino interno nao pode ser contatado"
        );

        let unresolvable = TestServer::start(|_, _| {
            TestResponse::bytes(response(
                302,
                "Found",
                &[("Location", "http://destino-invalido.invalid/file.pdf")],
                b"",
            ))
        });
        let error = probe_with_context(
            &unresolvable.url("/publico"),
            &options(),
            &AtomicBool::new(false),
            &context,
        )
        .unwrap_err();
        assert_eq!(error, MetadataError::RedirectUnverified);
        assert_eq!(unresolvable.request_count(), 1);

        // Origem loopback explicita (como nos testes locais) pode redirecionar
        // para loopback; a classificacao publica acima e que bloqueia.
        let local_target = TestServer::start(|_, _| {
            TestResponse::bytes(response(
                200,
                "OK",
                &[("Content-Disposition", "attachment; filename=\"local.pdf\"")],
                b"",
            ))
        });
        let local_target_url = local_target.url("/ok");
        let local_redirect = TestServer::start(move |_, _| {
            TestResponse::bytes(response(
                302,
                "Found",
                &[("Location", local_target_url.as_str())],
                b"",
            ))
        });
        let metadata = probe_http_metadata(
            &local_redirect.url("/local"),
            &options(),
            &AtomicBool::new(false),
        )
        .unwrap();
        assert_eq!(metadata.redirect_count, 1);
        assert_eq!(local_redirect.request_count(), 1);
        assert_eq!(local_target.request_count(), 1);
    }

    #[test]
    fn enforces_header_size_limit() {
        let padding = "A".repeat(4096);
        let server = TestServer::start(move |_, _| {
            TestResponse::bytes(response(
                200,
                "OK",
                &[
                    ("X-Padding", padding.as_str()),
                    ("Content-Disposition", "attachment; filename=\"x.pdf\""),
                ],
                b"",
            ))
        });
        let mut opts = options();
        opts.max_header_bytes = 1024;
        assert_eq!(
            probe_http_metadata(&server.url("/big-header"), &opts, &AtomicBool::new(false))
                .unwrap_err(),
            MetadataError::HeaderTooLarge
        );
        assert_eq!(server.request_count(), 1);

        let normal = TestServer::start(|_, _| {
            TestResponse::bytes(response(
                200,
                "OK",
                &[("Content-Disposition", "attachment; filename=\"ok.pdf\"")],
                b"",
            ))
        });
        opts.max_header_bytes = 2048;
        assert!(
            probe_http_metadata(&normal.url("/small-header"), &opts, &AtomicBool::new(false))
                .is_ok()
        );

        // Um limite rejeitado pelo WinHTTP nao pode ser ignorado em silencio:
        // a configuracao falha e a consulta e abortada antes de enviar a
        // requisicao (1 byte e abaixo do minimo aceito pelo WinHTTP).
        let invalid = TestServer::start(|_, _| {
            TestResponse::bytes(response(
                200,
                "OK",
                &[(
                    "Content-Disposition",
                    "attachment; filename=\"ignored.pdf\"",
                )],
                b"",
            ))
        });
        opts.max_header_bytes = 1;
        let error = probe_http_metadata(
            &invalid.url("/invalid-limit"),
            &opts,
            &AtomicBool::new(false),
        )
        .unwrap_err();
        assert!(
            matches!(
                error,
                MetadataError::Transport(_) | MetadataError::HeaderTooLarge
            ),
            "erro inesperado: {error:?}"
        );
        if matches!(error, MetadataError::Transport(_)) {
            assert_eq!(
                invalid.request_count(),
                0,
                "consulta nao pode prosseguir sem aplicar o limite de cabecalhos"
            );
        }
    }

    #[test]
    fn get_range_fallback_never_reads_body_when_server_ignores_range() {
        let server = TestServer::start(|request, _| {
            if request.starts_with("HEAD ") {
                TestResponse::bytes(status_response(405, "Method Not Allowed"))
            } else {
                TestResponse::held(
                    response(
                        200,
                        "OK",
                        &[
                            (
                                "Content-Disposition",
                                "attachment; filename=\"ignored-range.iso\"",
                            ),
                            ("Content-Length", "1000000"),
                        ],
                        b"",
                    ),
                    Duration::from_millis(900),
                )
            }
        });
        let started = Instant::now();
        let metadata =
            probe_http_metadata(&server.url("/large"), &options(), &AtomicBool::new(false))
                .unwrap();
        assert_eq!(metadata.method, ProbeMethod::GetRange);
        assert_eq!(metadata.status, 200);
        assert!(
            started.elapsed() < Duration::from_millis(600),
            "sonda aguardou o corpo: {:?}",
            started.elapsed()
        );
        let requests = server.requests();
        assert_eq!(requests.len(), 2);
        assert!(request_first_line(&requests[0]).starts_with("HEAD /large "));
        assert!(request_first_line(&requests[1]).starts_with("GET /large "));
        assert!(requests[1]
            .to_ascii_lowercase()
            .contains("range: bytes=0-0"));
    }

    #[test]
    fn opaque_redirect_target_preserves_original_url_filename() {
        let target = TestServer::start(|_, _| {
            TestResponse::bytes(response(
                200,
                "OK",
                &[("Content-Type", "application/octet-stream")],
                b"",
            ))
        });
        let target_url = target.url("/blob/8f3a2c");
        let origin = TestServer::start(move |_, _| {
            TestResponse::bytes(response(
                302,
                "Found",
                &[("Location", target_url.as_str())],
                b"",
            ))
        });
        let original = origin.url("/downloads/Ubuntu%2024.04.iso?token=assinado");
        let metadata = probe_http_metadata(&original, &options(), &AtomicBool::new(false)).unwrap();
        assert_eq!(metadata.redirect_count, 1);
        assert_eq!(metadata.final_url, target.url("/blob/8f3a2c"));
        assert_eq!(
            resolve_filename(&metadata, &original, None, DestinationState::Automatic).as_deref(),
            Some("Ubuntu 24.04.iso")
        );
    }
}

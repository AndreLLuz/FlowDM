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

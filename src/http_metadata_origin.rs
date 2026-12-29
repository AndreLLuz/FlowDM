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

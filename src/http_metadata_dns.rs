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

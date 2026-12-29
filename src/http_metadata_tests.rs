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

    // Keep the source-policy assertions covering every production fragment after
    // splitting the probe. Unknown includes must fail rather than escape review.
    fn production_metadata_source() -> String {
        let root = include_str!("http_metadata.rs");
        let fragments = [
            ("http_metadata_winhttp_ffi.rs", include_str!("http_metadata_winhttp_ffi.rs")),
            ("http_metadata_handles.rs", include_str!("http_metadata_handles.rs")),
            ("http_metadata_url.rs", include_str!("http_metadata_url.rs")),
            ("http_metadata_dns.rs", include_str!("http_metadata_dns.rs")),
            ("http_metadata_origin.rs", include_str!("http_metadata_origin.rs")),
            ("http_metadata_headers.rs", include_str!("http_metadata_headers.rs")),
            ("http_metadata_async.rs", include_str!("http_metadata_async.rs")),
            ("http_metadata_proxy_auth.rs", include_str!("http_metadata_proxy_auth.rs")),
            ("http_metadata_proxy_io.rs", include_str!("http_metadata_proxy_io.rs")),
            ("http_metadata_winsock.rs", include_str!("http_metadata_winsock.rs")),
            ("http_metadata_proxy.rs", include_str!("http_metadata_proxy.rs")),
            ("http_metadata_request.rs", include_str!("http_metadata_request.rs")),
            ("http_metadata_probe.rs", include_str!("http_metadata_probe.rs")),
            ("http_metadata_names.rs", include_str!("http_metadata_names.rs")),
        ];
        let mut production = root.to_owned();
        let mut included = std::collections::HashSet::new();
        for line in root.lines() {
            if let Some(name) = line.trim().strip_prefix("include!(\"").and_then(|line| line.strip_suffix("\");")) {
                if name == "http_metadata_tests.rs" {
                    continue;
                }
                let (_, source) = fragments.iter().find(|(file, _)| *file == name)
                    .unwrap_or_else(|| panic!("unreviewed metadata source fragment: {name}"));
                assert!(included.insert(name), "duplicate metadata source fragment: {name}");
                production.push('\n');
                production.push_str(source);
            }
        }
        assert_eq!(included.len(), fragments.len());
        production.push('\n');
        production.push_str(include_str!("http_base64.rs"));
        production
    }

    #[test]
    fn production_tls_policy_never_disables_verification_checks() {
        let production = production_metadata_source();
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
        let production = production_metadata_source();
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

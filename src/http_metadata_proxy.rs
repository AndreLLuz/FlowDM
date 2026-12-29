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

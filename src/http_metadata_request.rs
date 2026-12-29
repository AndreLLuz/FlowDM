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

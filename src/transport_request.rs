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

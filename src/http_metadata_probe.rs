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

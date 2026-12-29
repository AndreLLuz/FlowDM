type RangeRequest = GetResponse;
fn range_request(
    original_url: &str,
    start: u64,
    end: u64,
    validator: Option<&str>,
    options: &HttpRequestOptions,
) -> io::Result<RangeRequest> {
    let mut headers = format!("Accept-Encoding: identity\r\nRange: bytes={start}-{end}\r\n");
    if let Some(validator) = validator { append_if_range(&mut headers, validator); }
    // Only the initial probe can follow a redirect. Real segments must refer
    // to the exact resource observed in the original probe.
    open_get(original_url, &headers, validator.is_none(), options, || false)
}
fn range_status(request: Handle) -> io::Result<u32> {
    unsafe {
        let mut code = 0u32;
        let mut length = 4u32;
        check(WinHttpQueryHeaders(
            request, 19 | 0x20000000, null(),
            (&mut code as *mut u32).cast(), &mut length, null_mut(),
        ))?;
        Ok(code)
    }
}
fn identity_encoding(request: Handle) -> io::Result<bool> {
    unsafe {
        Ok(header(request, "Content-Encoding")?
            .is_none_or(|v| v.eq_ignore_ascii_case("identity")))
    }
}
/// A range probe must not write any bytes. Unsupported servers fall back
/// to the unchanged streaming engine, including servers without strong ETag.
enum ProbeResult {
    Stream(RangeRequest),
    Segmented(u64, String, Option<std::time::SystemTime>),
    RetryUnsegmented(Option<(u64, String)>),
}
fn probe_segments(url: &str, options: &HttpRequestOptions) -> io::Result<ProbeResult> {
    // Some archive endpoints reject a one-byte probe. Request a small bounded
    // range on Google and validate the exact returned interval before segmenting.
    let probe_end = if google_range_url(url) { 65_535 } else { 0 };
    let request = range_request(url, 0, probe_end, None, options)?;
    let status = range_status(request.request.0)?;
    if status == 200 {
        return Ok(ProbeResult::Stream(request));
    }
    if request.redirected || status == 416 {
        return Ok(ProbeResult::RetryUnsegmented(None));
    }
    if matches!(status, 405 | 501) || (google_range_url(url) && status == 400) {
        return Ok(ProbeResult::RetryUnsegmented(None));
    }
    if status != 206 {
        return Err(io::Error::other(format!(
            "Servidor respondeu HTTP {status} ao teste Range."
        )));
    }
    let content_range = unsafe { header(request.request.0, "Content-Range")? }
        .ok_or_else(|| invalid("Content-Range ausente no teste de segmentos."))?;
    let (start, end, total) = parse_content_range(&content_range)?;
    let expected_end = probe_end.min(total - 1);
    if (start, end) != (0, expected_end)
        || unsafe { content_length(request.request.0)? } != Some(expected_end + 1)
        || !identity_encoding(request.request.0)?
    {
        return Ok(ProbeResult::RetryUnsegmented(None));
    }
    let etag = unsafe { response_validator(request.request.0, url)? };
    Ok(etag.map_or(ProbeResult::RetryUnsegmented(None), |tag| {
        if total < 2 * 65536 {
            ProbeResult::RetryUnsegmented(Some((total, tag)))
        } else {
            ProbeResult::Segmented(total, tag, response_modified_time(request.request.0))
        }
    }))
}
/// A server that ignores Range has already supplied the complete HTTP 200
/// response: consume that same response instead of requesting the file twice.
fn stream_probe_response(
    request: RangeRequest,
    state: &mut TransferState,
    control: Arc<TransferControl>,
    mut progress: impl FnMut(u64, Option<u64>),
) -> io::Result<TransferOutcome> {
    validate_destination(&state.destination)?;
    if state.bytes != 0 || state.file.as_ref().unwrap().metadata()?.len() != 0 {
        return Err(invalid("Estado incompativel com transferencia inicial."));
    }
    if !identity_encoding(request.request.0)? {
        return Err(invalid("Codificacao HTTP nao suportada."));
    }
    if let Some(modified) = response_modified_time(request.request.0) { state.server_modified = Some(modified); }
    state.total = unsafe { content_length(request.request.0)? };
    state.validator = if request.redirected { None } else { unsafe { strong_etag(header(request.request.0, "ETag")?) } };
    // The server returned HTTP 200 to an explicit Range request.
    control.set_resume_capability(Some(false));
    let file = state.file.as_mut().unwrap();
    let mut buffer = [0u8; 65536];
    progress(0, state.total);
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
        unsafe {
            check(WinHttpReadData(
                request.request.0, buffer.as_mut_ptr().cast(), permit.amount as u32, &mut read,
            ))?;
        }
        if let Some(outcome) = control.stopped() {
            file.sync_all()?;
            return Ok(outcome);
        }
        if read == 0 {
            break;
        }
        let new_bytes = state.bytes.checked_add(read as u64)
            .ok_or_else(|| invalid("Tamanho excedido."))?;
        if state.total.is_some_and(|size| new_bytes > size) {
            return Err(invalid("Resposta excede o tamanho anunciado."));
        }
        file.write_all(&buffer[..read as usize])?;
        permit.commit(read as usize)?;
        state.bytes = new_bytes;
        progress(state.bytes, state.total);
    }
    if state.total.is_some_and(|total| total != state.bytes) {
        return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "Transferencia incompleta."));
    }
    if let Some(outcome) = control.stopped() {
        file.sync_all()?;
        return Ok(outcome);
    }
    file.sync_all()?;
    drop(state.file.take());
    publish_partial(state)?;
    Ok(TransferOutcome::Completed)
}

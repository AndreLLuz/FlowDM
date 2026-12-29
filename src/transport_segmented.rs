// Included by transport.rs: private WinHTTP range engine.
include!("transport_segmented_tests.rs");
// A segmented session only starts after verifying 206, exact Content-Range,
// a strong validator, identity encoding and an explicit total length.
#[derive(Debug, Clone)]
struct SegmentProgress {
    start: u64,
    end: u64,
    received: u64,
}
impl SegmentProgress {
    fn length(&self) -> u64 {
        self.end - self.start + 1
    }
}
impl TransferState {
    pub fn segment_snapshot(&self) -> ([u64; 32], [u64; 32]) {
        let mut received = [0u64; 32];
        let mut lengths = [0u64; 32];
        if let Some(segments) = &self.segments {
            for (i, segment) in segments.iter().enumerate().take(32) {
                received[i] = segment.received;
                lengths[i] = segment.length();
            }
        } else {
            received[0] = self.bytes;
            lengths[0] = self.total.unwrap_or(0);
        }
        (received, lengths)
    }
}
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
enum RangeEvent {
    Progress(u64),
    Finished(io::Result<()>),
}
fn get_range(
    url: &str,
    segment: SegmentProgress,
    total: u64,
    validator: &str,
    file: &File,
    control: &TransferControl,
    abort: &AtomicBool,
    tx: &std::sync::mpsc::Sender<(usize, RangeEvent)>,
    index: usize,
) -> io::Result<()> {
    if segment.received == segment.length() {
        return Ok(());
    }
    if control.stopped().is_some() || abort.load(Ordering::Acquire) {
        return Ok(());
    }
    let start = segment.start + segment.received;
    let request = range_request(url, start, segment.end, Some(validator), &control.request_options)?;
    if request.status != 206 {
        return Err(invalid(&format!("Servidor recusou Range durante o download segmentado (HTTP {}).", request.status)));
    }
    let range = unsafe { header(request.request.0, "Content-Range")? }
        .ok_or_else(|| invalid("Content-Range ausente no segmento."))?;
    if parse_content_range(&range)? != (start, segment.end, total) {
        return Err(invalid("Content-Range divergente; segmento recusado."));
    }
    if unsafe { content_length(request.request.0)? } != Some(segment.end - start + 1)
        || unsafe { response_validator(request.request.0, url)? }.as_deref() != Some(validator)
        || !identity_encoding(request.request.0)?
    {
        return Err(invalid("Servidor mudou ETag, tamanho ou codificacao do segmento."));
    }
    control.set_resume_capability(Some(true));
    let mut buffer = [0u8; 65536];
    let mut position = start;
    loop {
        if control.stopped().is_some() || abort.load(Ordering::Acquire) {
            return Ok(());
        }
        let available = (segment.end - position + 1).min(buffer.len() as u64) as usize;
        let Some(mut permit) = control.paced_read_len(available, || abort.load(Ordering::Acquire))? else {
            return Ok(());
        };
        let mut read = 0u32;
        unsafe {
            check(WinHttpReadData(
                request.request.0, buffer.as_mut_ptr().cast(), permit.amount as u32, &mut read,
            ))?;
        }
        if control.stopped().is_some() || abort.load(Ordering::Acquire) {
            return Ok(());
        }
        if read == 0 {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof, "Segmento truncado.",
            ));
        }
        let mut written = 0usize;
        while written < read as usize {
            let n = file.seek_write(
                &buffer[written..read as usize], position + written as u64,
            )?;
            if n == 0 {
                return Err(io::Error::new(io::ErrorKind::WriteZero, "Gravacao incompleta."));
            }
            written += n;
        }
        permit.commit(read as usize)?;
        position += read as u64;
        let received = position - segment.start;
        let _ = tx.send((index, RangeEvent::Progress(received)));
        if position > segment.end {
            return Ok(());
        }
    }
}
#[cfg(test)]
pub fn run_transfer_auto_into(
    url: &str,
    state: &mut TransferState,
    control: Arc<TransferControl>,
    progress: impl FnMut(u64, Option<u64>, [u64; 32], [u64; 32]),
) -> io::Result<TransferOutcome> {
    run_transfer_auto_into_with_connections(url, state, control, 8, progress)
}
#[cfg(test)]
pub fn run_transfer_auto_into_with_connections(
    url: &str,
    state: &mut TransferState,
    control: Arc<TransferControl>,
    requested: u8,
    progress: impl FnMut(u64, Option<u64>, [u64; 32], [u64; 32]),
) -> io::Result<TransferOutcome> {
    run_transfer_attempt(url, state, control, requested, false, progress)
}
pub(crate) fn run_transfer_attempt(
    url: &str,
    state: &mut TransferState,
    control: Arc<TransferControl>,
    requested: u8,
    retry: bool,
    mut progress: impl FnMut(u64, Option<u64>, [u64; 32], [u64; 32]),
) -> io::Result<TransferOutcome> {
    if !HTTP_CONNECTION_CHOICES.contains(&requested) {
        return Err(invalid("Número de conexões deve ser 1, 2, 4, 8, 16 ou 32."));
    }
    if state.source_url.is_none() { state.source_url = Some(url.to_owned()); }
    if state.is_replaced_link(url) && state.total != Some(state.bytes) {
        if let Some(outcome) = verify_renewed_link(url, state, &control)? { return Ok(outcome); }
    }
    let mut verified_range = None;
    // Probe with the authenticated request options. Drive endpoints that reject
    // Range fall back to an ordinary GET before any bytes are written.
    if !retry && state.segments.is_none() && state.bytes == 0 && control.stopped().is_none() {
        let probe = match probe_segments(url, &control.request_options) {
            Ok(result) => result,
            Err(_) if requested == 1 => ProbeResult::RetryUnsegmented(None),
            Err(error) => return Err(error),
        };
        match probe {
          ProbeResult::Stream(request) => {
            return stream_probe_response(request, state, control, |bytes, total| {
                let mut amounts = [0u64; 32];
                let mut lengths = [0u64; 32];
                amounts[0] = bytes;
                lengths[0] = total.unwrap_or(0);
                progress(bytes, total, amounts, lengths);
            });
          }
          ProbeResult::RetryUnsegmented(proof) => verified_range = proof,
          ProbeResult::Segmented(total, validator, modified) if requested == 1 => {
            verified_range = Some((total, validator));
            state.server_modified = modified;
          }
          ProbeResult::Segmented(total, validator, modified) => {
            state.server_modified = modified;
            let effective = (total / 65536).max(1).min(u64::from(requested));
            if effective == 1 {
                verified_range = Some((total, validator));
            } else {
                validate_destination(&state.destination)?;
                let ranges = plan_segments(total, effective as usize)?;
                let file = state.file.as_ref()
                    .ok_or_else(|| invalid("Estado sem arquivo parcial."))?;
                if file.metadata()?.len() != 0 {
                    return Err(invalid("Arquivo parcial inesperadamente preenchido."));
                }
                file.set_len(total)?;
                state.segments = Some(ranges.into_iter().map(|(start, end)| {
                    SegmentProgress { start, end, received: 0 }
                }).collect());
                state.total = Some(total);
                state.validator = Some(validator);
                control.set_resume_capability(Some(true));
            }
          }
        }
    }
    if state.segments.is_none() {
        return run_transfer_into_with_probe(url, state, control, verified_range, retry, |bytes, total| {
            let mut amounts = [0u64; 32];
            let mut lengths = [0u64; 32];
            amounts[0] = bytes;
            lengths[0] = total.unwrap_or(0);
            progress(bytes, total, amounts, lengths);
        });
    }
    if let Some(stopped) = control.stopped() {
        return Ok(stopped);
    }
    validate_destination(&state.destination)?;
    let segments = state.segments.as_ref().unwrap().clone();
    let total = state.total.ok_or_else(|| invalid("Sem tamanho segmentado."))?;
    let validator = state.validator.clone().filter(|v| valid_resume_validator(url, Some(v)))
        .ok_or_else(|| invalid("Sem validador seguro para segmentos."))?;
    if segments.len() > 32 || segments.is_empty()
        || segments.iter().map(SegmentProgress::length).sum::<u64>() != total
        || state.bytes != segments.iter().map(|s| s.received).sum::<u64>()
        || state.file.as_ref().unwrap().metadata()?.len() != total
        || !segments.iter().all(|s| s.received <= s.length())
    {
        return Err(invalid("Estado segmentado inconsistente."));
    }
    let (received, lengths) = state.segment_snapshot();
    progress(state.bytes, Some(total), received, lengths);
    let abort = AtomicBool::new(false);
    let (tx, rx) = std::sync::mpsc::channel();
    let mut files = Vec::new();
    for _ in &segments {
        files.push(state.file.as_ref().unwrap().try_clone()?);
    }
    let mut error: Option<io::Error> = None;
    let mut range_validation_failed = false;
    std::thread::scope(|scope| {
        for (index, (segment, file)) in segments.into_iter().zip(files).enumerate() {
            let tx = tx.clone();
            let control = Arc::clone(&control);
            let validator = validator.clone();
            let url = url.to_owned();
            let abort = &abort;
            scope.spawn(move || {
                let result = get_range(
                    &url, segment, total, &validator, &file, &control,
                    abort, &tx, index,
                );
                if result.is_err() {
                    abort.store(true, Ordering::Release);
                }
                let _ = tx.send((index, RangeEvent::Finished(result)));
            });
        }
        drop(tx);
        let mut finished = 0usize;
        while finished < state.segments.as_ref().unwrap().len() {
            let Some((i, event)) = rx.recv().ok() else { break };
            match event {
                RangeEvent::Progress(bytes) => {
                    let segment = &mut state.segments.as_mut().unwrap()[i];
                    if bytes > segment.received && bytes <= segment.length() {
                        state.bytes += bytes - segment.received;
                        segment.received = bytes;
                        let (amounts, lengths) = state.segment_snapshot();
                        progress(state.bytes, Some(total), amounts, lengths);
                    }
                }
                RangeEvent::Finished(result) => {
                    finished += 1;
                    if let Err(e) = result {
                        range_validation_failed |= e.kind() == io::ErrorKind::InvalidInput;
                        // A fatal response or disk error must not be hidden by a concurrent
                        // transient failure, otherwise the whole session could be retried.
                        if error.as_ref().is_none_or(|previous| transient_network_error(previous) && !transient_network_error(&e)) {
                            error = Some(e);
                        }
                    }
                }
            }
        }
    });
    state.file.as_ref().unwrap().sync_all()?;
    if let Some(e) = error {
        if range_validation_failed {
            control.set_resume_capability(Some(false));
        }
        return Err(e);
    }
    if let Some(stopped) = control.stopped() {
        return Ok(stopped);
    }
    if state.bytes != total {
        return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "Segmentos incompletos."));
    }
    verify_google_archive_before_publish(state.file.as_mut().unwrap(), state.validator.as_deref())?;
    drop(state.file.take());
    publish_partial(state)?;
    Ok(TransferOutcome::Completed)
}

// Compare every confirmed span, including non-contiguous segment prefixes,
// without opening a writable HTTP range or changing the saved progress.
fn verify_renewed_link(url: &str, state: &mut TransferState, control: &TransferControl) -> io::Result<Option<TransferOutcome>> {
    let source = state.source_url.as_deref().unwrap_or(url);
    if !state.can_replace_link(source, url) {
        return Err(invalid("Novo endereço não identifica o mesmo recurso retomável; parcial preservado."));
    }
    let total = state.total.unwrap();
    let validator = state.validator.clone().unwrap();
    let spans = match &state.segments {
        Some(segments) => segments.iter().filter(|s| s.received > 0).map(|s| (s.start, s.received)).collect::<Vec<_>>(),
        None => vec![(0, state.bytes)],
    };
    let file = state.file.as_mut().ok_or_else(|| invalid("Parcial indisponível."))?;
    let mut remote = [0u8; 65536];
    let mut local = [0u8; 65536];
    for (start, length) in spans {
        if let Some(outcome) = control.stopped() { return Ok(Some(outcome)); }
        let end = start.checked_add(length - 1).ok_or_else(|| invalid("Faixa inválida."))?;
        let request = range_request(url, start, end, Some(&validator), &control.request_options)?;
        if request.status != 206
            || unsafe { header(request.request.0, "Content-Range")? }.as_deref().and_then(|v| parse_content_range(v).ok()) != Some((start, end, total))
            || unsafe { content_length(request.request.0)? } != Some(length)
            || unsafe { strong_etag(header(request.request.0, "ETag")?) }.as_deref() != Some(&validator)
            || !identity_encoding(request.request.0)? {
            control.set_resume_capability(Some(false));
            return Err(invalid("Novo endereço não confirmou ETag, tamanho e intervalo originais; parcial preservado."));
        }
        file.seek(SeekFrom::Start(start))?;
        let mut remaining = length;
        while remaining > 0 {
            if let Some(outcome) = control.stopped() { return Ok(Some(outcome)); }
            let capacity = remaining.min(remote.len() as u64) as usize;
            let Some(mut permit) = control.paced_read_len(capacity, || false)? else { return Ok(control.stopped()); };
            let mut count = 0u32;
            unsafe { check(WinHttpReadData(request.request.0, remote.as_mut_ptr().cast(), permit.amount as u32, &mut count))?; }
            if let Some(outcome) = control.stopped() { return Ok(Some(outcome)); }
            if count == 0 { return Err(invalid("Resposta de verificação truncada; parcial preservado.")); }
            let count = count as usize;
            permit.commit(count)?;
            file.read_exact(&mut local[..count])?;
            if remote[..count] != local[..count] {
                control.set_resume_capability(Some(false));
                return Err(invalid("Conteúdo do novo endereço difere do parcial; nenhum byte foi alterado."));
            }
            remaining -= count as u64;
        }
    }
    Ok(None)
}


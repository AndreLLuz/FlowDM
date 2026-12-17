// Included by transport.rs: private WinHTTP range engine.
include!("transport_segmented_tests.rs");
// A segmented session only starts after verifying 206, exact Content-Range,
// strong ETag, identity transfer encoding and an explicit total length.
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
    pub fn segment_snapshot(&self) -> ([u64; 20], [u64; 20]) {
        let mut received = [0u64; 20];
        let mut lengths = [0u64; 20];
        if let Some(segments) = &self.segments {
            for (i, segment) in segments.iter().enumerate().take(20) {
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
impl TransferControl {
    /// Shared pacing budget: all range workers consume the same transfer limit.
    fn pace_ranges(&self, len: u64) -> Option<TransferOutcome> {
        if let Some(stopped) = self.stopped() {
            return Some(stopped);
        }
        let rate = self.rate_limit.load(Ordering::Acquire);
        if rate == 0 {
            return None;
        }
        let release = {
            let mut schedule = self.rate_schedule.lock().unwrap();
            let now = Instant::now();
            let release = schedule.unwrap_or(now).max(now);
            let delay = Duration::from_secs_f64(len as f64 / rate as f64);
            *schedule = release.checked_add(delay).or(Some(release));
            release
        };
        while Instant::now() < release {
            if let Some(stopped) = self.stopped() {
                return Some(stopped);
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        self.stopped()
    }
}
struct RangeRequest {
    request: Internet,
    _connection: Internet,
    _session: Internet,
}
fn range_request(
    original_url: &str,
    start: u64,
    end: u64,
    validator: Option<&str>,
) -> io::Result<RangeRequest> {
    let url = parse_url(original_url)?;
    unsafe {
        let session = Internet::new(WinHttpOpen(
            wide(concat!("FluxoDM/", env!("CARGO_PKG_VERSION"))).as_ptr(),
            4, null(), null(), 0,
        ))?;
        check(WinHttpSetTimeouts(session.0, 15000, 15000, 30000, 30000))?;
        let connection = Internet::new(WinHttpConnect(session.0, url.host.as_ptr(), url.port, 0))?;
        let request = Internet::new(WinHttpOpenRequest(
            connection.0, wide("GET").as_ptr(), url.path.as_ptr(),
            null(), null(), null(), if url.secure { 0x00800000 } else { 0 },
        ))?;
        // No automatic redirects, cookies or implicit HTTP authentication.
        let mut disabled = 7u32;
        check(WinHttpSetOption(
            request.0, 63, (&mut disabled as *mut u32).cast(), 4,
        ))?;
        let mut headers = format!("Accept-Encoding: identity\r\nRange: bytes={start}-{end}\r\n");
        if let Some(etag) = validator {
            headers.push_str(&format!("If-Range: {etag}\r\n"));
        }
        check(WinHttpSendRequest(
            request.0, wide(&headers).as_ptr(), u32::MAX,
            null_mut(), 0, 0, 0,
        ))?;
        check(WinHttpReceiveResponse(request.0, null_mut()))?;
        Ok(RangeRequest {
            request, _connection: connection, _session: session,
        })
    }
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
    Segmented(u64, String),
    RetryUnsegmented,
}
fn probe_segments(url: &str) -> io::Result<ProbeResult> {
    let request = range_request(url, 0, 0, None)?;
    let status = range_status(request.request.0)?;
    if status == 200 {
        return Ok(ProbeResult::Stream(request));
    }
    if status == 416 {
        return Ok(ProbeResult::RetryUnsegmented);
    }
    if status != 206 {
        return Err(io::Error::other(format!(
            "Servidor respondeu HTTP {status} ao teste Range."
        )));
    }
    let content_range = unsafe { header(request.request.0, "Content-Range")? }
        .ok_or_else(|| invalid("Content-Range ausente no teste de segmentos."))?;
    let (start, end, total) = parse_content_range(&content_range)?;
    if (start, end) != (0, 0)
        || total < 2 * 65536
        || unsafe { content_length(request.request.0)? } != Some(1)
        || !identity_encoding(request.request.0)?
    {
        return Ok(ProbeResult::RetryUnsegmented);
    }
    let etag = unsafe { strong_etag(header(request.request.0, "ETag")?) };
    Ok(etag.map_or(ProbeResult::RetryUnsegmented,
        |tag| ProbeResult::Segmented(total, tag)))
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
    state.total = unsafe { content_length(request.request.0)? };
    state.validator = unsafe { strong_etag(header(request.request.0, "ETag")?) };
    control.resumable.store(state.validator.is_some() && state.total.is_some()
        && unsafe { header(request.request.0, "Accept-Ranges")? }.is_some_and(|v| v.eq_ignore_ascii_case("bytes")), Ordering::Release);
    let file = state.file.as_mut().unwrap();
    let mut buffer = [0u8; 65536];
    progress(0, state.total);
    loop {
        if let Some(outcome) = control.stopped() {
            file.sync_all()?;
            return Ok(outcome);
        }
        let chunk_start = Instant::now();
        let limit = control.rate_limit.load(Ordering::Acquire);
        let amount = if limit == 0 {
            buffer.len()
        } else {
            (limit / 10).max(1).min(buffer.len() as u64) as usize
        };
        let mut read = 0u32;
        unsafe {
            check(WinHttpReadData(
                request.request.0, buffer.as_mut_ptr().cast(), amount as u32, &mut read,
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
        state.bytes = new_bytes;
        progress(state.bytes, state.total);
        loop {
            if let Some(outcome) = control.stopped() {
                file.sync_all()?;
                return Ok(outcome);
            }
            let rate = control.rate_limit.load(Ordering::Acquire);
            if rate == 0 || chunk_start.elapsed() >= Duration::from_secs_f64(read as f64 / rate as f64) {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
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
    fs::hard_link(&state.part, &state.destination)?;
    let _ = fs::remove_file(&state.part);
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
    let request = range_request(url, start, segment.end, Some(validator))?;
    if range_status(request.request.0)? != 206 {
        return Err(invalid("Servidor recusou Range durante o download segmentado."));
    }
    let range = unsafe { header(request.request.0, "Content-Range")? }
        .ok_or_else(|| invalid("Content-Range ausente no segmento."))?;
    if parse_content_range(&range)? != (start, segment.end, total) {
        return Err(invalid("Content-Range divergente; segmento recusado."));
    }
    if unsafe { content_length(request.request.0)? } != Some(segment.end - start + 1)
        || unsafe { header(request.request.0, "ETag")? }.as_deref() != Some(validator)
        || !identity_encoding(request.request.0)?
    {
        return Err(invalid("Servidor mudou ETag, tamanho ou codificacao do segmento."));
    }
    let mut buffer = [0u8; 65536];
    let mut position = start;
    loop {
        if control.stopped().is_some() || abort.load(Ordering::Acquire) {
            return Ok(());
        }
        let limit = control.rate_limit.load(Ordering::Acquire);
        let available = (segment.end - position + 1).min(buffer.len() as u64);
        let amount = if limit == 0 {
            available
        } else {
            available.min((limit / 10).max(1))
        } as u32;
        let mut read = 0u32;
        unsafe {
            check(WinHttpReadData(
                request.request.0, buffer.as_mut_ptr().cast(), amount, &mut read,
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
        position += read as u64;
        let received = position - segment.start;
        let _ = tx.send((index, RangeEvent::Progress(received)));
        if control.pace_ranges(read as u64).is_some() {
            return Ok(());
        }
        if position > segment.end {
            return Ok(());
        }
    }
}
pub fn run_transfer_auto_into(
    url: &str,
    state: &mut TransferState,
    control: Arc<TransferControl>,
    progress: impl FnMut(u64, Option<u64>, [u64; 20], [u64; 20]),
) -> io::Result<TransferOutcome> {
    run_transfer_auto_into_with_connections(url, state, control, 8, progress)
}
pub fn run_transfer_auto_into_with_connections(
    url: &str,
    state: &mut TransferState,
    control: Arc<TransferControl>,
    requested: u8,
    mut progress: impl FnMut(u64, Option<u64>, [u64; 20], [u64; 20]),
) -> io::Result<TransferOutcome> {
    if !(1..=20).contains(&requested) {
        return Err(invalid("Numero de conexoes deve estar entre 1 e 20."));
    }
    // A single connection uses the existing safe streaming transport without a probe.
    if requested == 1 && state.segments.is_none() {
        return run_transfer_into(url, state, control, |bytes, total| {
            let mut amounts = [0u64; 20];
            let mut lengths = [0u64; 20];
            amounts[0] = bytes;
            lengths[0] = total.unwrap_or(0);
            progress(bytes, total, amounts, lengths);
        });
    }
    if state.segments.is_none() && state.bytes == 0 && control.stopped().is_none() {
        match probe_segments(url)? {
          ProbeResult::Stream(request) => {
            return stream_probe_response(request, state, control, |bytes, total| {
                let mut amounts = [0u64; 20];
                let mut lengths = [0u64; 20];
                amounts[0] = bytes;
                lengths[0] = total.unwrap_or(0);
                progress(bytes, total, amounts, lengths);
            });
          }
          ProbeResult::RetryUnsegmented => {}
          ProbeResult::Segmented(total, validator) => {
            validate_destination(&state.destination)?;
            let ranges = plan_segments(total, ((total / 65536).min(u64::from(requested))) as usize)?;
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
          }
        }
    }
    if state.segments.is_none() {
        return run_transfer_into(url, state, control, |bytes, total| {
            let mut amounts = [0u64; 20];
            let mut lengths = [0u64; 20];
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
    let validator = state.validator.clone().ok_or_else(|| invalid("Sem ETag para segmentos."))?;
    if segments.len() > 20 || segments.is_empty()
        || segments.iter().map(SegmentProgress::length).sum::<u64>() != total
        || state.bytes != segments.iter().map(|s| s.received).sum::<u64>()
        || state.file.as_ref().unwrap().metadata()?.len() != total
        || !segments.iter().all(|s| s.received <= s.length())
    {
        return Err(invalid("Estado segmentado inconsistente."));
    }
    control.resumable.store(true, Ordering::Release);
    let (received, lengths) = state.segment_snapshot();
    progress(state.bytes, Some(total), received, lengths);
    let abort = AtomicBool::new(false);
    let (tx, rx) = std::sync::mpsc::channel();
    let mut files = Vec::new();
    for _ in &segments {
        files.push(state.file.as_ref().unwrap().try_clone()?);
    }
    let mut error: Option<io::Error> = None;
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
                        if error.is_none() {
                            error = Some(e);
                        }
                    }
                }
            }
        }
    });
    state.file.as_ref().unwrap().sync_all()?;
    if let Some(e) = error {
        return Err(e);
    }
    if let Some(stopped) = control.stopped() {
        return Ok(stopped);
    }
    if state.bytes != total {
        return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "Segmentos incompletos."));
    }
    drop(state.file.take());
    fs::hard_link(&state.part, &state.destination)?;
    let _ = fs::remove_file(&state.part);
    Ok(TransferOutcome::Completed)
}


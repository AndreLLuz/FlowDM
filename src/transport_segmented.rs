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
include!("transport_range_probe.rs");
include!("transport_range_worker.rs");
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

include!("transport_renewed_link.rs");


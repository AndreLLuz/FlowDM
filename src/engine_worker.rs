fn run_worker(
    url: String,
    mut state: TransferState,
    control: Arc<TransferControl>,
    tx: Sender<Event>,
    connections: u8,
    delays: [Duration; 3],
) {
    let mut last = std::time::Instant::now() - std::time::Duration::from_secs(1);
    let mut retries = 0;
    let mut result = loop {
        match control.pause_for_quota_if_full() {
            Ok(true) => break state.sync_partial().map(|_| TransferOutcome::QuotaPaused),
            Ok(false) => {}
            Err(error) => break Err(error),
        }
        let result = run_transfer_attempt(
            &url,
            &mut state,
            control.clone(),
            connections,
            retries > 0,
            |_bytes, total, segments, segment_lengths| {
                if last.elapsed() >= std::time::Duration::from_millis(100) {
                    let _ = tx.send(Event::Snapshot {
                        #[cfg(test)]
                        bytes: _bytes,
                        total,
                        segments,
                        segment_lengths,
                    });
                    last = std::time::Instant::now();
                }
            },
        );
        let Err(error) = result else {
            break result;
        };
        if !transient_network_error(&error) {
            break Err(error);
        }
        if let Some(outcome) = control.stopped() {
            break state.sync_partial().map(|_| outcome);
        }
        if !state.can_retry_network(&url) {
            break Err(error);
        }
        if retries == delays.len() {
            break Err(io::Error::other(format!(
                "Tentativas automáticas esgotadas; é possível iniciar novamente. {error}"
            )));
        }
        if let Err(error) = state.sync_partial() {
            break Err(error);
        }
        let _ = tx.send(Event::RateWindowReset);
        let deadline = Instant::now() + delays[retries];
        #[cfg(test)]
        control
            .retry_waiting
            .store(true, std::sync::atomic::Ordering::Release);
        let mut quota_error = None;
        while let Some(remaining) = deadline.checked_duration_since(Instant::now()) {
            if control.stopped().is_some() {
                break;
            }
            match control.pause_for_quota_if_full() {
                Ok(true) => break,
                Ok(false) => {}
                Err(error) => {
                    quota_error = Some(error);
                    break;
                }
            }
            thread::sleep(remaining.min(Duration::from_millis(20)));
        }
        #[cfg(test)]
        control
            .retry_waiting
            .store(false, std::sync::atomic::Ordering::Release);
        if let Some(error) = quota_error {
            break Err(error);
        }
        if let Some(outcome) = control.stopped() {
            break Ok(outcome);
        }
        // Start a fresh measurement origin after idle retry time has elapsed.
        let _ = tx.send(Event::RateWindowReset);
        retries += 1;
    };
    if matches!(result, Ok(TransferOutcome::Cancelled)) {
        let (segments, segment_lengths) = state.segment_snapshot();
        let _ = tx.send(Event::Snapshot {
            #[cfg(test)]
            bytes: state.bytes,
            total: state.total,
            segments,
            segment_lengths,
        });
        if let Err(e) = state.discard_partial() {
            result = Err(e);
        }
    }
    let _ = tx.send(Event::Finished { result, state });
}

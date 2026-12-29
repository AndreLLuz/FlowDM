#[cfg(test)]
mod segmented_tests {
    use super::*;
    use std::{
        io::{Read, Write},
        net::{TcpListener, TcpStream},
        sync::{
            atomic::{AtomicBool, AtomicU64, Ordering},
            Arc, Mutex,
        },
        thread::{self, JoinHandle},
        time::{Duration, Instant, SystemTime, UNIX_EPOCH},
    };
    #[derive(Clone, Copy, Debug)]
    enum Mode {
        Normal,
        StreamThenRange,
        InvalidEtag,
        IgnoreRange,
        RejectRange,
        ResumeMissingEtag,
        ResumeInvalidEtag,
        ResumeBadRange,
        ResumeStatusError,
    }
    struct Fixture {
        url: String,
        requests: Arc<Mutex<Vec<(u64, u64)>>>,
        stop: Arc<AtomicBool>,
        server: Option<JoinHandle<()>>,
    }
    impl Fixture {
        fn start(body: Vec<u8>, mode: Mode, slow: bool) -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            listener.set_nonblocking(true).unwrap();
            let url = format!("http://{}/fixture.bin", listener.local_addr().unwrap());
            let requests = Arc::new(Mutex::new(Vec::new()));
            let stop = Arc::new(AtomicBool::new(false));
            let stop_clone = Arc::clone(&stop);
            let log = Arc::clone(&requests);
            let body = Arc::new(body);
            let server = thread::spawn(move || {
                let mut handles = Vec::new();
                while !stop_clone.load(Ordering::Acquire) {
                    match listener.accept() {
                        Ok((socket, _)) => {
                            let data = Arc::clone(&body);
                            let log = Arc::clone(&log);
                            handles.push(thread::spawn(move || {
                                respond(socket, &data, &log, mode, slow)
                            }));
                        }
                        Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                            thread::sleep(Duration::from_millis(5));
                        }
                        Err(e) => panic!("listener failure: {e}"),
                    }
                }
                for handle in handles {
                    handle.join().unwrap();
                }
            });
            Self {
                url,
                requests,
                stop,
                server: Some(server),
            }
        }
        fn request_count(&self) -> usize {
            self.requests.lock().unwrap().len()
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::Release);
            if let Some(server) = self.server.take() {
                server.join().unwrap();
            }
        }
    }
    fn respond(
        mut stream: TcpStream,
        body: &[u8],
        log: &Arc<Mutex<Vec<(u64, u64)>>>,
        mode: Mode,
        slow: bool,
    ) {
        // TcpListener is nonblocking for clean shutdown; accepted sockets may inherit it.
        // Use blocking I/O to avoid WSAEWOULDBLOCK when writing full files in this fixture.
        stream.set_nonblocking(false).unwrap();
        stream.set_write_timeout(Some(Duration::from_secs(10))).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        let mut req = Vec::new();
        let mut byte = [0u8];
        while !req.ends_with(b"\r\n\r\n") {
            if req.len() > 8192 || stream.read_exact(&mut byte).is_err() {
                return;
            }
            req.push(byte[0]);
        }
        let request = String::from_utf8(req).unwrap();
        let range = request.lines().find_map(|line| {
            line.to_ascii_lowercase()
                .strip_prefix("range: bytes=")
                .map(str::to_owned)
        });
        if matches!(mode, Mode::RejectRange) && range.is_some() {
            log.lock().unwrap().push((0, body.len() as u64 - 1));
            let _ = stream.write_all(
                b"HTTP/1.1 405 Method Not Allowed\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            );
            return;
        }
        let range = if matches!(mode, Mode::IgnoreRange)
            || (matches!(mode, Mode::StreamThenRange) && range.as_deref() == Some("0-0"))
        { None } else { range };
        let Some(range) = range else {
            log.lock().unwrap().push((0,body.len() as u64-1));
            let response=format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nETag: \"fixture-v1\"\r\nConnection: close\r\n\r\n",body.len());
            if stream.write_all(response.as_bytes()).is_ok() {
                for chunk in body.chunks(4096) {
                    if stream.write_all(chunk).is_err() {break}
                    if slow {thread::sleep(Duration::from_millis(3));}
                }
            }
            return
        };
        let Some((start, end)) = range.split_once('-') else {
            return;
        };
        let Ok(start) = start.parse::<u64>() else {
            return;
        };
        let end = if end.is_empty() {
            body.len() as u64 - 1
        } else {
            let Ok(end) = end.parse::<u64>() else { return };
            end
        };
        if end >= body.len() as u64 || end < start {
            return;
        }
        log.lock().unwrap().push((start, end));
        let is_targeted_resume = matches!(mode, Mode::ResumeMissingEtag | Mode::ResumeInvalidEtag | Mode::ResumeBadRange | Mode::ResumeStatusError)
            && start == 1024;
        if is_targeted_resume && matches!(mode, Mode::ResumeStatusError) {
            let _ = stream.write_all(b"HTTP/1.1 500 Internal Server Error\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
            return;
        }
        let etag = if matches!(mode, Mode::InvalidEtag) && (start, end) != (0, 0) {
            "\"changed\""
        } else if is_targeted_resume && matches!(mode, Mode::ResumeInvalidEtag) {
            "\"changed\""
        } else {
            "\"fixture-v1\""
        };
        let len = end - start + 1;
        let content_range = if is_targeted_resume && matches!(mode, Mode::ResumeBadRange) {
            format!("bytes {}-{end}/{}", start + 1, body.len())
        } else {
            format!("bytes {start}-{end}/{}", body.len())
        };
        let etag_header = if is_targeted_resume && matches!(mode, Mode::ResumeMissingEtag) {
            String::new()
        } else {
            format!("ETag: {etag}\r\n")
        };
        let response = format!(
            "HTTP/1.1 206 Partial Content\r\nContent-Range: {content_range}\r\nContent-Length: {len}\r\n{etag_header}Connection: close\r\n\r\n",
        );
        if stream.write_all(response.as_bytes()).is_err() {
            return;
        }
        for chunk in body[start as usize..=end as usize].chunks(4096) {
            if stream.write_all(chunk).is_err() {
                return;
            }
            if slow {
                thread::sleep(Duration::from_millis(3));
            }
        }
    }
    fn destination() -> PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        // The Windows clock can return the same timestamp to parallel tests.
        static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);
        let sequence = NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed);
        let directory = std::env::temp_dir().join(format!(
            "fluxodm-segments-{}-{unique}-{sequence}", std::process::id()
        ));
        fs::create_dir(&directory).unwrap();
        directory.join("actual.bin")
    }
    fn cleanup(path: &Path) {
        if path.exists() {
            fs::remove_file(path).unwrap();
        }
        let part = part_path(path);
        if part.exists() {
            fs::remove_file(part).unwrap();
        }
        fs::remove_dir(path.parent().unwrap()).unwrap();
    }
    fn body(n: usize) -> Vec<u8> {
        (0..n).map(|i| ((i * 71 + 13) % 251) as u8).collect()
    }
    #[test]
    fn speed_single_and_32_ranges_share_fractional_global_cap() {
        let cap = 384 * 1024u64;
        let expected = body(2_097_152);
        let started = Instant::now();
        let traces = std::thread::scope(|scope| {
            let handles: Vec<_> = [1u8, 32].into_iter().map(|connections| {
                let expected = expected.clone();
                scope.spawn(move || {
                    let fixture = Fixture::start(expected.clone(), Mode::Normal, false);
                    let dest = destination();
                    let mut state = TransferState::new(&dest).unwrap();
                    let control = Arc::new(TransferControl::new());
                    control.set_rate_limit_ratio(cap * 2, 2);
                    let mut trace = Vec::new();
                    let mut previous = 0;
                    let result = run_transfer_auto_into_with_connections(&fixture.url, &mut state, control, connections, |bytes,_,_,_| {
                        if bytes > previous { trace.push((started.elapsed(), bytes - previous)); previous = bytes; }
                    }).unwrap();
                    assert_eq!(result, TransferOutcome::Completed);
                    assert_eq!(fs::read(&dest).unwrap(), expected);
                    assert!(started.elapsed().as_secs_f64() >= expected.len() as f64 / cap as f64 - 0.11);
                    cleanup(&dest);
                    trace
                })
            }).collect();
            handles.into_iter().map(|h| h.join().unwrap()).collect::<Vec<_>>()
        });
        for seconds in [1,5] {
            let window = Duration::from_secs(seconds);
            for trace in &traces {
                for (start, _) in trace {
                    let bytes: u64 = trace.iter().filter(|(at,_)| *at >= *start && *at < *start + window).map(|(_,n)| *n).sum();
                    assert!(bytes <= cap * seconds + cap / 10, "{seconds}s: {bytes}");
                }
            }
            for (start, _) in traces.iter().flatten() {
                let bytes: u64 = traces.iter().flatten().filter(|(at,_)| *at >= *start && *at < *start + window).map(|(_,n)| *n).sum();
                assert!(bytes <= 2 * (cap * seconds + cap / 10), "aggregate {seconds}s: {bytes}");
            }
        }
    }
    #[test]
    fn speed_limit_applies_when_range_is_ignored() {
        let expected = body(262_144);
        let fixture = Fixture::start(expected.clone(), Mode::IgnoreRange, false);
        let dest = destination();
        let mut state = TransferState::new(&dest).unwrap();
        let control = Arc::new(TransferControl::new());
        control.set_rate_limit(Some(256 * 1024));
        let started = Instant::now();
        assert_eq!(run_transfer_auto_into_with_connections(&fixture.url, &mut state, control, 32, |_,_,_,lengths| {
            assert!(lengths.iter().filter(|&&length| length > 0).count() <= 1);
        }).unwrap(), TransferOutcome::Completed);
        assert!(started.elapsed() >= Duration::from_millis(900));
        assert_eq!(fs::read(&dest).unwrap(), expected);
        assert_eq!(fixture.request_count(),1);
        cleanup(&dest);
    }
    #[test]
    fn speed_changes_live_and_stop_during_pacing_preserves_bytes() {
        let expected = body(262_144);
        let fixture = Fixture::start(expected.clone(), Mode::Normal, false);
        let dest = destination();
        let mut state = TransferState::new(&dest).unwrap();
        let control = Arc::new(TransferControl::new());
        control.set_rate_limit(Some(1));
        let mut changed = false;
        let mut disabled = false;
        assert_eq!(run_transfer_auto_into_with_connections(&fixture.url, &mut state, control.clone(), 1, |bytes,_,_,_| {
            if bytes > 0 && !changed { control.set_rate_limit(Some(1_048_576)); changed = true; }
            else if bytes > 1 && !disabled { control.set_rate_limit(None); disabled = true; }
        }).unwrap(), TransferOutcome::Completed);
        assert!(changed && disabled);
        assert_eq!(fs::read(&dest).unwrap(), expected);
        cleanup(&dest);
        for cancel in [false, true] {
            let fixture = Fixture::start(expected.clone(), Mode::Normal, false);
            let dest = destination();
            let mut state = TransferState::new(&dest).unwrap();
            let control = Arc::new(TransferControl::new());
            control.set_rate_limit(Some(1));
            let (tx, rx) = std::sync::mpsc::channel();
            let other = control.clone();
            let stopper = std::thread::spawn(move || {
                rx.recv_timeout(Duration::from_secs(3)).unwrap();
                std::thread::sleep(Duration::from_millis(50));
                if cancel { other.cancel(); } else { other.pause(); }
                Instant::now()
            });
            let mut notified = false;
            let outcome = run_transfer_auto_into_with_connections(&fixture.url, &mut state, control, 1, |bytes,_,_,_| {
                if bytes > 0 && !notified { tx.send(()).unwrap(); notified = true; }
            }).unwrap();
            assert!(stopper.join().unwrap().elapsed() < Duration::from_millis(500));
            assert_eq!(outcome, if cancel { TransferOutcome::Cancelled } else { TransferOutcome::Paused });
            assert_eq!(state.bytes, 1);
            drop(state);
            assert_eq!(fs::read(part_path(&dest)).unwrap(), expected[..1]);
            assert!(!dest.exists());
            cleanup(&dest);
        }
    }
    #[test]
    fn downloads_eight_http_ranges_and_reassembles_exact_file() {
        let expected = body(1_048_576);
        let fixture = Fixture::start(expected.clone(), Mode::Normal, false);
        let dest = destination();
        let mut state = TransferState::new(&dest).unwrap();
        let mut saw_eight = false;
        let result = run_transfer_auto_into(
            &fixture.url,
            &mut state,
            Arc::new(TransferControl::new()),
            |_, total, _, limits| {
                assert_eq!(total, Some(1_048_576));
                if limits.iter().filter(|&&length| length > 0).count() == 8 {
                    saw_eight = true;
                }
            },
        )
        .unwrap();
        assert_eq!(result, TransferOutcome::Completed);
        assert!(saw_eight);
        assert_eq!(state.bytes, expected.len() as u64);
        assert_eq!(fs::read(&dest).unwrap(), expected);
        assert_eq!(fixture.request_count(), 9); // one probe + eight ranges
        assert!(!part_path(&dest).exists());
        cleanup(&dest);
    }
    #[test]
    fn configurable_http_connection_counts_download_exact_bytes() {
        for desired in [1u8, 2, 4, 8, 16, 32] {
            let expected = body(2_097_152);
            let fixture = Fixture::start(expected.clone(), Mode::Normal, false);
            let dest = destination();
            let mut state = TransferState::new(&dest).unwrap();
            let mut most_connections = 0usize;
            let control = Arc::new(TransferControl::new());
            let result = run_transfer_auto_into_with_connections(
                &fixture.url, &mut state, control.clone(), desired,
                |_, _, _, lengths| {
                    most_connections = most_connections.max(lengths.iter().filter(|&&n|n>0).count());
                },
            ).unwrap_or_else(|e|panic!("Requested {desired} connections: {e:?}; got {} of {:?} bytes; requests={}",state.bytes,state.total,fixture.request_count()));
            assert_eq!(result, TransferOutcome::Completed);
            assert_eq!(fs::read(&dest).unwrap(), expected);
            assert_eq!(most_connections, desired as usize);
            assert_eq!(control.resume_capability(), Some(true));
            assert_eq!(fixture.request_count(), 1 + desired as usize);
            cleanup(&dest);
        }
    }
    #[test]
    fn downloads_thirty_two_http_ranges_contiguously_and_reassembles_exact_file() {
        let expected = body(2_097_152);
        let fixture = Fixture::start(expected.clone(), Mode::Normal, false);
        let dest = destination();
        let mut state = TransferState::new(&dest).unwrap();
        let mut most_connections = 0usize;
        let result = run_transfer_auto_into_with_connections(
            &fixture.url,
            &mut state,
            Arc::new(TransferControl::new()),
            32,
            |_, total, _, lengths| {
                assert_eq!(total, Some(expected.len() as u64));
                most_connections = most_connections.max(lengths.iter().filter(|&&n| n > 0).count());
            },
        )
        .unwrap();
        assert_eq!(result, TransferOutcome::Completed);
        assert_eq!(most_connections, 32);
        assert_eq!(fixture.request_count(), 33); // probe plus 32 data ranges
        let mut ranges = fixture.requests.lock().unwrap().clone();
        ranges.retain(|&(start, end)| start != 0 || end != 0);
        ranges.sort_unstable_by_key(|&(start, _)| start);
        assert_eq!(ranges.len(), 32);
        let mut next = 0u64;
        for (start, end) in ranges {
            assert_eq!(start, next);
            assert_eq!(end - start + 1, 65_536);
            next = end + 1;
        }
        assert_eq!(next, expected.len() as u64);
        assert_eq!(fs::read(&dest).unwrap(), expected);
        cleanup(&dest);
    }
    #[test]
    fn ignored_range_uses_probe_response_once_and_keeps_single_connection_shape() {
        let expected = body(524_288);
        let fixture = Fixture::start(expected.clone(), Mode::IgnoreRange, false);
        let dest = destination();
        let mut state = TransferState::new(&dest).unwrap();
        let mut max_used = 0usize;
        let result = run_transfer_auto_into_with_connections(
            &fixture.url,
            &mut state,
            Arc::new(TransferControl::new()),
            32,
            |_, _, _, lengths| max_used = max_used.max(lengths.iter().filter(|&&n| n > 0).count()),
        )
        .unwrap();
        assert_eq!(result, TransferOutcome::Completed);
        assert_eq!(max_used, 1);
        assert_eq!(fixture.request_count(), 1);
        assert_eq!(fs::read(&dest).unwrap(), expected);
        cleanup(&dest);
    }
    #[test]
    fn refused_range_retries_as_single_connection_without_corrupting_file() {
        let expected = body(524_288);
        let fixture = Fixture::start(expected.clone(), Mode::RejectRange, false);
        let dest = destination();
        let mut state = TransferState::new(&dest).unwrap();
        let mut max_used = 0usize;
        let result = run_transfer_auto_into_with_connections(
            &fixture.url,
            &mut state,
            Arc::new(TransferControl::new()),
            32,
            |_, _, _, lengths| max_used = max_used.max(lengths.iter().filter(|&&n| n > 0).count()),
        )
        .unwrap();
        assert_eq!(result, TransferOutcome::Completed);
        assert_eq!(max_used, 1);
        assert_eq!(fixture.request_count(), 2); // rejected Range probe plus plain GET
        assert_eq!(fs::read(&dest).unwrap(), expected);
        cleanup(&dest);
    }
    #[test]
    fn thirty_two_connection_cap_reduces_to_file_size_without_tiny_ranges() {
        let expected = body(10 * 65_536);
        let fixture = Fixture::start(expected.clone(), Mode::Normal, false);
        let dest = destination();
        let mut state = TransferState::new(&dest).unwrap();
        let mut most_connections = 0usize;
        let result = run_transfer_auto_into_with_connections(
            &fixture.url,
            &mut state,
            Arc::new(TransferControl::new()),
            32,
            |_, total, _, lengths| {
                assert_eq!(total, Some(expected.len() as u64));
                most_connections = most_connections.max(lengths.iter().filter(|&&n| n > 0).count());
            },
        )
        .unwrap();
        assert_eq!(result, TransferOutcome::Completed);
        assert_eq!(most_connections, 10);
        assert_eq!(fixture.request_count(), 11);
        assert_eq!(fs::read(&dest).unwrap(), expected);
        cleanup(&dest);
    }
    #[test]
    fn tiny_file_uses_one_connection_without_creating_tiny_segments() {
        let expected = body(32_768);
        let fixture = Fixture::start(expected.clone(), Mode::Normal, false);
        let dest = destination();
        let mut state = TransferState::new(&dest).unwrap();
        let mut most_connections = 0usize;
        let result = run_transfer_auto_into_with_connections(
            &fixture.url,
            &mut state,
            Arc::new(TransferControl::new()),
            32,
            |_, _, _, lengths| {
                most_connections = most_connections.max(lengths.iter().filter(|&&n| n > 0).count());
            },
        )
        .unwrap();
        assert_eq!(result, TransferOutcome::Completed);
        assert_eq!(most_connections, 1);
        assert_eq!(fixture.request_count(), 2); // probe then one complete GET
        assert_eq!(fs::read(&dest).unwrap(), expected);
        cleanup(&dest);
    }
    #[test]
    fn invalid_http_connection_count_never_creates_network_requests() {
        let dest = destination();
        let mut state = TransferState::new(&dest).unwrap();
        for invalid in [0u8, 3, 24, 31, 33, 255] {
            assert!(run_transfer_auto_into_with_connections(
                "http://127.0.0.1:1/unused",&mut state,Arc::new(TransferControl::new()),
                invalid,|_,_,_,_|{},
            ).is_err());
        }
        drop(state);
        cleanup(&dest);
    }
    #[test]
    fn pauses_and_resumes_individual_http_ranges() {
        let expected = body(2_097_152);
        let fixture = Fixture::start(expected.clone(), Mode::Normal, true);
        let dest = destination();
        let mut state = TransferState::new(&dest).unwrap();
        let control = Arc::new(TransferControl::new());
        let downloaded = Arc::new(AtomicU64::new(0));
        let stopper = {
            let control = Arc::clone(&control);
            let downloaded = Arc::clone(&downloaded);
            thread::spawn(move || {
                let start = Instant::now();
                while downloaded.load(Ordering::Acquire) == 0
                    && start.elapsed() < Duration::from_secs(5)
                {
                    thread::sleep(Duration::from_millis(5));
                }
                control.pause();
            })
        };
        let outcome =
            run_transfer_auto_into(&fixture.url, &mut state, control, |bytes, _, _, _| {
                downloaded.store(bytes, Ordering::Release);
            })
            .unwrap();
        stopper.join().unwrap();
        assert_eq!(outcome, TransferOutcome::Paused);
        assert!(state.bytes > 0 && state.bytes < expected.len() as u64);
        assert!(part_path(&dest).exists());
        assert!(!dest.exists());
        let outcome = run_transfer_auto_into(
            &fixture.url,
            &mut state,
            Arc::new(TransferControl::new()),
            |_, _, _, _| {},
        )
        .unwrap();
        assert_eq!(outcome, TransferOutcome::Completed);
        assert_eq!(fs::read(&dest).unwrap(), expected);
        assert!(fixture.request_count() > 9);
        cleanup(&dest);
    }
    #[test]
    fn pauses_before_first_byte_then_resumes_exact_single_stream() {
        let expected = body(262_144);
        let fixture = Fixture::start(expected.clone(), Mode::StreamThenRange, true);
        let dest = destination();
        let mut state = TransferState::new(&dest).unwrap();
        let control = Arc::new(TransferControl::new());
        let mut paused_at_zero = false;
        let result = run_transfer_auto_into_with_connections(
            &fixture.url, &mut state, control.clone(), 1,
            |bytes, _, _, _| {
                if bytes == 0 && !paused_at_zero {
                    paused_at_zero = true;
                    control.pause();
                }
            },
        ).unwrap();
        assert_eq!(result, TransferOutcome::Paused);
        assert!(paused_at_zero);
        assert_eq!(state.bytes, 0);
        assert_eq!(state.file.as_ref().unwrap().metadata().unwrap().len(), 0);
        assert!(!dest.exists());
        let result = run_transfer_auto_into_with_connections(
            &fixture.url, &mut state, Arc::new(TransferControl::new()), 1,
            |_, _, _, _| {},
        ).unwrap();
        assert_eq!(result, TransferOutcome::Completed);
        assert_eq!(fs::read(&dest).unwrap(), expected);
        cleanup(&dest);
    }
    #[test]
    fn segmented_pause_before_first_byte_then_resumes_exact_32_ranges() {
        let expected = body(2_097_152);
        let fixture = Fixture::start(expected.clone(), Mode::Normal, false);
        let dest = destination();
        let mut state = TransferState::new(&dest).unwrap();
        let control = Arc::new(TransferControl::new());
        let mut paused_at_zero = false;
        let result = run_transfer_auto_into_with_connections(
            &fixture.url, &mut state, control.clone(), 32,
            |bytes, _, _, lengths| {
                if bytes == 0 && lengths.iter().filter(|&&n| n > 0).count() == 32 && !paused_at_zero {
                    paused_at_zero = true;
                    control.pause();
                }
            },
        ).unwrap();
        assert_eq!(result, TransferOutcome::Paused);
        assert!(paused_at_zero);
        assert_eq!(state.bytes, 0);
        assert_eq!(state.file.as_ref().unwrap().metadata().unwrap().len(), expected.len() as u64);
        assert!(!dest.exists());
        let result = run_transfer_auto_into_with_connections(
            &fixture.url, &mut state, Arc::new(TransferControl::new()), 32,
            |_, _, _, _| {},
        ).unwrap();
        assert_eq!(result, TransferOutcome::Completed);
        assert_eq!(fs::read(&dest).unwrap(), expected);
        cleanup(&dest);
    }
    #[test]
    fn single_stream_survives_three_callback_gated_pause_resume_cycles() {
        let expected = body(524_288);
        let fixture = Fixture::start(expected.clone(), Mode::StreamThenRange, true);
        let dest = destination();
        let mut state = TransferState::new(&dest).unwrap();
        for _ in 0..3 {
            let before = state.bytes;
            let control = Arc::new(TransferControl::new());
            let mut requested_pause = false;
            let outcome = run_transfer_auto_into_with_connections(
                &fixture.url, &mut state, control.clone(), 1,
                |bytes, _, _, _| {
                    if bytes > before && !requested_pause {
                        requested_pause = true;
                        control.pause();
                    }
                },
            ).unwrap();
            assert_eq!(outcome, TransferOutcome::Paused);
            assert!(requested_pause);
            assert!(state.bytes > before && state.bytes < expected.len() as u64);
            assert_eq!(state.file.as_ref().unwrap().metadata().unwrap().len(), state.bytes);
        }
        let outcome = run_transfer_auto_into_with_connections(
            &fixture.url, &mut state, Arc::new(TransferControl::new()), 1,
            |_, _, _, _| {},
        ).unwrap();
        assert_eq!(outcome, TransferOutcome::Completed);
        assert_eq!(state.bytes, expected.len() as u64);
        assert_eq!(fs::read(&dest).unwrap(), expected);
        cleanup(&dest);
    }
    #[test]
    fn thirty_two_segments_survive_three_callback_gated_pause_resume_cycles() {
        let expected = body(2_097_152);
        let fixture = Fixture::start(expected.clone(), Mode::Normal, true);
        let dest = destination();
        let mut state = TransferState::new(&dest).unwrap();
        for _ in 0..3 {
            let before = state.bytes;
            let before_segments = state.segment_snapshot().0;
            let control = Arc::new(TransferControl::new());
            control.set_rate_limit(Some(8 * 1024));
            let mut requested_pause = false;
            let mut selected_segment = None;
            let outcome = run_transfer_auto_into_with_connections(
                &fixture.url, &mut state, control.clone(), 32,
                |bytes, _, amounts, lengths| {
                    if !requested_pause && bytes > before
                        && lengths.iter().filter(|&&n| n > 0).count() == 32
                    {
                        if let Some(index) = amounts.iter().enumerate()
                            .position(|(index, received)| *received > before_segments[index])
                        {
                            requested_pause = true;
                            selected_segment = Some(index);
                            control.pause();
                        }
                    }
                },
            ).unwrap();
            assert_eq!(outcome, TransferOutcome::Paused);
            assert!(requested_pause && selected_segment.is_some());
            assert!(state.bytes > before && state.bytes < expected.len() as u64);
            assert_eq!(state.file.as_ref().unwrap().metadata().unwrap().len(), expected.len() as u64);
            assert_eq!(state.segments.as_ref().unwrap().len(), 32);
        }
        let outcome = run_transfer_auto_into_with_connections(
            &fixture.url, &mut state, Arc::new(TransferControl::new()), 32,
            |_, _, _, _| {},
        ).unwrap();
        assert_eq!(outcome, TransferOutcome::Completed);
        assert_eq!(state.bytes, expected.len() as u64);
        assert_eq!(fs::read(&dest).unwrap(), expected);
        cleanup(&dest);
    }
    #[test]
    fn thirty_two_segment_resume_near_end_preserves_completed_and_active_ranges() {
        let expected = body(2_097_152);
        let fixture = Fixture::start(expected.clone(), Mode::Normal, true);
        let dest = destination();
        let mut state = TransferState::new(&dest).unwrap();
        let ranges = plan_segments(expected.len() as u64, 32).unwrap();
        let mut segments = Vec::new();
        let mut bytes = 0u64;
        {
            let file = state.file.as_mut().unwrap();
            file.set_len(expected.len() as u64).unwrap();
            for (index, (start, end)) in ranges.into_iter().enumerate() {
                let length = end - start + 1;
                let received = if index < 30 { length } else { length - 32_768 };
                file.seek(SeekFrom::Start(start)).unwrap();
                file.write_all(&expected[start as usize..(start + received) as usize]).unwrap();
                segments.push(SegmentProgress { start, end, received });
                bytes += received;
            }
        }
        state.bytes = bytes;
        state.total = Some(expected.len() as u64);
        state.validator = Some("\"fixture-v1\"".into());
        state.segments = Some(segments);
        let before = state.bytes;
        let control = Arc::new(TransferControl::new());
        control.set_rate_limit(Some(16 * 1024));
        let mut paused = false;
        let outcome = run_transfer_auto_into_with_connections(
            &fixture.url, &mut state, control.clone(), 32,
            |bytes, _, _, _| {
                if bytes > before && !paused {
                    paused = true;
                    control.pause();
                }
            },
        ).unwrap();
        assert_eq!(outcome, TransferOutcome::Paused);
        assert!(paused && state.bytes > before && state.bytes < expected.len() as u64);
        assert!(state.segments.as_ref().unwrap()[..30].iter().all(|s| s.received == s.length()));
        assert!(state.segments.as_ref().unwrap()[30..].iter().all(|s| s.received < s.length()));
        let outcome = run_transfer_auto_into_with_connections(
            &fixture.url, &mut state, Arc::new(TransferControl::new()), 32,
            |_, _, _, _| {},
        ).unwrap();
        assert_eq!(outcome, TransferOutcome::Completed);
        assert_eq!(fs::read(&dest).unwrap(), expected);
        cleanup(&dest);
    }
    #[test]
    fn pause_during_single_stream_rate_wait_keeps_file_count_exact() {
        let expected = body(262_144);
        let fixture = Fixture::start(expected.clone(), Mode::StreamThenRange, false);
        let dest = destination();
        let mut state = TransferState::new(&dest).unwrap();
        let control = Arc::new(TransferControl::new());
        control.set_rate_limit(Some(1));
        let (tx, rx) = std::sync::mpsc::channel();
        let stopper_control = Arc::clone(&control);
        let stopper = thread::spawn(move || {
            rx.recv_timeout(Duration::from_secs(3)).unwrap();
            thread::sleep(Duration::from_millis(30));
            let start = Instant::now();
            stopper_control.pause();
            start.elapsed()
        });
        let mut notified = false;
        let outcome = run_transfer_auto_into_with_connections(
            &fixture.url, &mut state, control.clone(), 1,
            |bytes, _, _, _| {
                if bytes > 0 && !notified {
                    notified = true;
                    tx.send(()).unwrap();
                }
            },
        ).unwrap();
        assert_eq!(outcome, TransferOutcome::Paused);
        assert!(notified);
        assert!(stopper.join().unwrap() < Duration::from_millis(500));
        assert_eq!(state.bytes, 1);
        assert_eq!(state.file.as_ref().unwrap().metadata().unwrap().len(), state.bytes);
        let outcome = run_transfer_auto_into_with_connections(
            &fixture.url, &mut state, Arc::new(TransferControl::new()), 1,
            |_, _, _, _| {},
        ).unwrap();
        assert_eq!(outcome, TransferOutcome::Completed);
        assert_eq!(fs::read(&dest).unwrap(), expected);
        cleanup(&dest);
    }
    #[test]
    fn sixteen_segment_transfer_survives_full_state_reopen() {
        let expected = body(2_097_152);
        let fixture = Fixture::start(expected.clone(), Mode::Normal, true);
        let dest = destination();
        let mut original = TransferState::new(&dest).unwrap();
        let control = Arc::new(TransferControl::new());
        let received = Arc::new(AtomicU64::new(0));
        let stopper = {
            let stop = Arc::clone(&control);
            let received = Arc::clone(&received);
            thread::spawn(move || {
                let since = Instant::now();
                while received.load(Ordering::Acquire) == 0
                    && since.elapsed() < Duration::from_secs(5)
                {
                    thread::sleep(Duration::from_millis(5));
                }
                stop.pause();
            })
        };
        let result =
            run_transfer_auto_into_with_connections(&fixture.url, &mut original, control, 16, |bytes, _, _, _| {
                received.store(bytes, Ordering::Release);
            })
            .unwrap();
        stopper.join().unwrap();
        assert_eq!(result, TransferOutcome::Paused);
        assert!(original.bytes > 0 && original.bytes < expected.len() as u64);
        let previous = original.bytes;
        let info = original
            .snapshot_for_recovery(&fixture.url)
            .unwrap()
            .unwrap();
        assert_eq!(info.segments.len(), 16);
        save_recovery(&dest, &info).unwrap();
        drop(original);
        let saved = load_recovery(&dest).unwrap();
        assert_eq!(saved.url, fixture.url);
        let mut restored = TransferState::open_recovery(&dest, &saved).unwrap();
        assert_eq!(restored.bytes, previous);
        let result = run_transfer_auto_into_with_connections(
            &fixture.url,
            &mut restored,
            Arc::new(TransferControl::new()),
            16,
            |_, _, _, _| {},
        )
        .unwrap();
        assert_eq!(result, TransferOutcome::Completed);
        assert_eq!(fs::read(&dest).unwrap(), expected);
        assert!(!part_path(&dest).exists());
        remove_recovery(&dest).unwrap();
        cleanup(&dest);
    }

    #[test]
    fn renewed_segmented_link_checks_each_saved_prefix_then_resumes_remaining_ranges() {
        let expected = body(262_144);
        let fixture = Fixture::start(expected.clone(), Mode::Normal, false);
        let old = format!("{}?token=expired", fixture.url);
        let new = format!("{}?token=fresh", fixture.url);
        let dest = destination();
        let mut state = TransferState::new(&dest).unwrap();
        state.total = Some(expected.len() as u64);
        state.validator = Some("\"fixture-v1\"".into());
        state.segments = Some(vec![
            SegmentProgress { start: 0, end: 131_071, received: 8_192 },
            SegmentProgress { start: 131_072, end: 262_143, received: 4_096 },
        ]);
        state.bytes = 12_288;
        let file = state.file.as_mut().unwrap();
        file.set_len(expected.len() as u64).unwrap();
        file.write_all(&expected[..8_192]).unwrap();
        file.seek(SeekFrom::Start(131_072)).unwrap();
        file.write_all(&expected[131_072..135_168]).unwrap();
        state.prepare_link_replacement(&old, &new).unwrap();
        assert_eq!(run_transfer_auto_into_with_connections(&new, &mut state, Arc::new(TransferControl::new()), 2, |_, _, _, _| {}).unwrap(), TransferOutcome::Completed);
        assert_eq!(fs::read(&dest).unwrap(), expected);
        let requests = fixture.requests.lock().unwrap();
        assert_eq!(&requests[..2], &[(0, 8_191), (131_072, 135_167)]);
        assert!(requests.contains(&(8_192, 131_071)));
        assert!(requests.contains(&(135_168, 262_143)));
        drop(requests);
        cleanup(&dest);
    }

    #[test]
    fn twenty_segment_descriptor_reopen_resumes_exact_bytes() {
        let expected = body(2_097_152);
        let fixture = Fixture::start(expected.clone(), Mode::Normal, true);
        let dest = destination();
        let ranges = plan_segments(expected.len() as u64, 20).unwrap();
        let segments: Vec<_> = ranges.into_iter().enumerate().map(|(index, (start, end))| {
            let received = if index == 0 { end - start + 1 } else if index == 1 { 7777 } else { 0 };
            (start, end, received)
        }).collect();
        let part = part_path(&dest);
        let mut file = OpenOptions::new().read(true).write(true).create_new(true).open(&part).unwrap();
        file.set_len(expected.len() as u64).unwrap();
        for &(start, _, received) in &segments {
            if received > 0 {
                file.seek(SeekFrom::Start(start)).unwrap();
                file.write_all(&expected[start as usize..(start + received) as usize]).unwrap();
            }
        }
        file.sync_all().unwrap();
        let part_last_write = file_time(&file).unwrap();
        let bytes: u64 = segments.iter().map(|segment| segment.2).sum();
        let fingerprint = fingerprint_file(&mut file, &fingerprint_spans(expected.len() as u64, &segments).unwrap()).unwrap();
        drop(file);
        let saved = RecoveryDescriptor {
            url: fixture.url.clone(),
            total: Some(expected.len() as u64),
            validator: Some("\"fixture-v1\"".into()),
            segments,
            bytes,
            part_size: expected.len() as u64,
            part_last_write,
            fingerprint,
            part_path: part_path(&dest),
            server_modified: None,
        };
        save_recovery(&dest, &saved).unwrap();
        let descriptor = load_recovery(&dest).unwrap();
        let mut restored = TransferState::open_recovery(&dest, &descriptor).unwrap();
        assert_eq!(restored.bytes, saved.bytes);
        let (received, _) = restored.segment_snapshot();
        assert_eq!(received[0], saved.segments[0].1 - saved.segments[0].0 + 1);
        assert_eq!(received[1], 7777);
        let outcome = run_transfer_auto_into_with_connections(
            &fixture.url, &mut restored, Arc::new(TransferControl::new()), 16,
            |_, _, _, _| {},
        ).unwrap();
        assert_eq!(outcome, TransferOutcome::Completed);
        assert_eq!(fs::read(&dest).unwrap(), expected);
        remove_recovery(&dest).unwrap();
        cleanup(&dest);
    }
    #[test]
    fn segmented_publish_never_replaces_existing_destination() {
        let fixture = Fixture::start(body(524_288), Mode::Normal, false);
        let dest = destination();
        let mut state = TransferState::new(&dest).unwrap();
        let mut injected = false;
        let result = run_transfer_auto_into(
            &fixture.url,
            &mut state,
            Arc::new(TransferControl::new()),
            |bytes, _, _, _| {
                if bytes > 0 && !injected {
                    fs::write(&dest, b"keep original").unwrap();
                    injected = true;
                }
            },
        );
        assert!(injected);
        assert!(result.is_err());
        assert_eq!(fs::read(&dest).unwrap(), b"keep original");
        assert!(part_path(&dest).exists());
        drop(state);
        cleanup(&dest);
    }
    #[test]
    fn etag_mismatch_does_not_publish_segmented_download() {
        let expected = body(524_288);
        let fixture = Fixture::start(expected, Mode::InvalidEtag, false);
        let dest = destination();
        let mut state = TransferState::new(&dest).unwrap();
        let result = run_transfer_auto_into(
            &fixture.url,
            &mut state,
            Arc::new(TransferControl::new()),
            |_, _, _, _| {},
        );
        assert!(result.is_err());
        assert!(!dest.exists());
        assert!(part_path(&dest).exists());
        drop(state); // release the exclusive .part handle before cleanup
        cleanup(&dest);
    }
    #[test]
    fn divergent_single_segment_resume_aborts_without_writing_bad_range() {
        for mode in [Mode::ResumeMissingEtag, Mode::ResumeInvalidEtag, Mode::ResumeBadRange, Mode::ResumeStatusError] {
            let expected = body(524_288);
            let fixture = Fixture::start(expected.clone(), mode, false);
            let dest = destination();
            let mut state = TransferState::new(&dest).unwrap();
            let ranges = plan_segments(expected.len() as u64, 4).unwrap();
            let mut segments = Vec::new();
            let mut bytes = 0;
            {
                let file = state.file.as_mut().unwrap();
                file.set_len(expected.len() as u64).unwrap();
                for (start, end) in ranges {
                    let received = 1024;
                    file.seek(SeekFrom::Start(start)).unwrap();
                    file.write_all(&expected[start as usize..(start + received) as usize]).unwrap();
                    segments.push(SegmentProgress { start, end, received });
                    bytes += received;
                }
            }
            state.bytes = bytes;
            state.total = Some(expected.len() as u64);
            state.validator = Some("\"fixture-v1\"".into());
            state.segments = Some(segments);
            let initial = state.snapshot_for_recovery(&fixture.url).unwrap().unwrap();
            save_recovery(&dest, &initial).unwrap();
            let result = run_transfer_auto_into_with_connections(
                &fixture.url,
                &mut state,
                Arc::new(TransferControl::new()),
                4,
                |_, _, _, _| {},
            );
            assert!(result.is_err(), "{mode:?} must fail");
            assert_eq!(fixture.request_count(), 4, "all segment workers ended");
            let (received, _) = state.segment_snapshot();
            assert_eq!(received[0], 1024, "divergent segment made no progress");
            assert_eq!(state.bytes, received.iter().sum::<u64>());
            let refreshed = state.snapshot_for_recovery(&fixture.url).unwrap().unwrap();
            save_recovery(&dest, &refreshed).unwrap();
            assert!(!dest.exists());
            drop(state);
            let part = fs::read(part_path(&dest)).unwrap();
            for (index, (start, end)) in plan_segments(expected.len() as u64, 4).unwrap().into_iter().enumerate() {
                let received_end = start + received[index];
                assert_eq!(
                    &part[start as usize..received_end as usize],
                    &expected[start as usize..received_end as usize],
                    "segment {index} recorded bytes match .part"
                );
                if received_end <= end {
                    assert_eq!(
                        &part[received_end as usize..=end as usize],
                        vec![0; (end + 1 - received_end) as usize],
                        "segment {index} unrecorded/divergent bytes were not written"
                    );
                }
            }
            assert_eq!(load_recovery(&dest).unwrap().bytes, received.iter().sum::<u64>());
            fs::remove_dir_all(dest.parent().unwrap()).unwrap();
        }
    }
}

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
    #[derive(Clone, Copy)]
    enum Mode {
        Normal,
        InvalidEtag,
        IgnoreRange,
        RejectRange,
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
        let range = if matches!(mode, Mode::IgnoreRange) { None } else { range };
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
        let Ok(end) = end.parse::<u64>() else { return };
        if end >= body.len() as u64 || end < start {
            return;
        }
        log.lock().unwrap().push((start, end));
        let etag = if matches!(mode, Mode::InvalidEtag) && (start, end) != (0, 0) {
            "\"changed\""
        } else {
            "\"fixture-v1\""
        };
        let len = end - start + 1;
        let response = format!(
            "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {start}-{end}/{}\r\nContent-Length: {len}\r\nETag: {etag}\r\nConnection: close\r\n\r\n",
            body.len()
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
}

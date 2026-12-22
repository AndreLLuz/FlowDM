// Local HTTP fixtures exercise the real worker and WinHTTP transport.
use std::net::TcpStream;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

struct NetworkFixture {
    url: String,
    count: Arc<AtomicUsize>,
    stop: Arc<AtomicBool>,
    server: Option<JoinHandle<()>>,
}

impl NetworkFixture {
    fn start(handler: impl Fn(usize, TcpStream, String) + Send + Sync + 'static) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let url = format!("http://{}/network.bin", listener.local_addr().unwrap());
        let count = Arc::new(AtomicUsize::new(0));
        let stop = Arc::new(AtomicBool::new(false));
        let (counter, stopped) = (count.clone(), stop.clone());
        let handler = Arc::new(handler);
        let server = thread::spawn(move || {
            let mut clients = Vec::new();
            while !stopped.load(Ordering::Acquire) {
                match listener.accept() {
                    Ok((mut socket, _)) => {
                        let index = counter.fetch_add(1, Ordering::AcqRel);
                        let handler = handler.clone();
                        clients.push(thread::spawn(move || {
                            socket.set_nonblocking(false).unwrap();
                            socket.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
                            socket.set_write_timeout(Some(Duration::from_secs(5))).unwrap();
                            let mut req = Vec::new();
                            let mut byte = [0];
                            while !req.ends_with(b"\r\n\r\n") {
                                socket.read_exact(&mut byte).unwrap();
                                req.push(byte[0]);
                            }
                            handler(index, socket, String::from_utf8(req).unwrap());
                        }));
                    }
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => thread::sleep(Duration::from_millis(2)),
                    Err(e) => panic!("{e}"),
                }
            }
            for client in clients { client.join().unwrap(); }
        });
        Self { url, count, stop, server: Some(server) }
    }
    fn requests(&self) -> usize { self.count.load(Ordering::Acquire) }
}
impl Drop for NetworkFixture {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        self.server.take().unwrap().join().unwrap();
    }
}

fn network_body() -> Vec<u8> {
    (0..262_144).map(|i| (i % 251 + 1) as u8).collect()
}
fn requested_range(request: &str, total: usize) -> Option<(usize, usize)> {
    request.lines().find_map(|line| {
        let lower = line.to_ascii_lowercase();
        let (start, end) = lower.strip_prefix("range: bytes=")?.split_once('-')?;
        Some((start.parse().unwrap(), if end.is_empty() { total - 1 } else { end.parse().unwrap() }))
    })
}
fn send_network_response(socket: &mut TcpStream, body: &[u8], range: Option<(usize, usize)>, length: usize, tag: &str) {
    let (start, end) = range.unwrap_or((0, body.len()-1));
    let range_header = range.map_or(String::new(), |_| format!("Content-Range: bytes {start}-{end}/{}\r\n", body.len()));
    write!(socket, "HTTP/1.1 {} OK\r\nContent-Length: {}\r\nETag: {tag}\r\n{range_header}Connection: close\r\n\r\n",
        if range.is_some() { 206 } else { 200 }, end-start+1).unwrap();
    let _ = socket.write_all(&body[start..start+length.min(end-start+1)]);
}

#[test]
fn network_single_truncated_then_retries_exact_bytes() {
    let body = network_body();
    let expected = body.clone();
    let fixture = NetworkFixture::start(move |index, mut socket, request| {
        let range = requested_range(&request, body.len());
        if index == 0 {
            // Ignore initial probe; send a truncated full response.
            send_network_response(&mut socket, &body, None, 65_536, "\"net-v1\"");
        } else {
            assert_eq!(range, Some((65_536, body.len()-1)));
            assert!(request.contains("If-Range: \"net-v1\""));
            send_network_response(&mut socket, &body, range, body.len(), "\"net-v1\"");
        }
    });
    let dest = destination("network-retry");
    let mut worker = network_worker(&fixture, &dest, 1, short_delays());
    let (result, state) = finish(&mut worker);
    assert_eq!(result.unwrap(), TransferOutcome::Completed);
    assert_eq!(state.bytes, expected.len() as u64);
    assert_eq!(fixture.requests(), 2);
    assert_eq!(fs::read(&dest).unwrap(), expected);
    fs::remove_file(dest).unwrap();
}

fn short_delays() -> [Duration; 3] {
    [Duration::from_millis(20), Duration::from_millis(40), Duration::from_millis(80)]
}
fn network_worker(fixture: &NetworkFixture, dest: &Path, connections: u8, delays: [Duration; 3]) -> Worker {
    Worker::from_state_with_delays(fixture.url.clone(), TransferState::new(dest).unwrap(),
        connections, HttpRequestOptions::default(), (0, 1), delays)
}
fn check_recoverable_partial(dest: &Path, url: &str, mut state: TransferState, expected: &[u8]) {
    use crate::transport::{save_recovery, load_recovery, resume_path, part_path_public};
    let (received, lengths) = state.segment_snapshot();
    let meta = state.snapshot_for_recovery(url).unwrap().unwrap();
    save_recovery(dest, &meta).unwrap();
    assert_eq!(meta.bytes, state.bytes);
    assert_eq!(meta.bytes, received.iter().sum::<u64>());
    drop(state);
    let partial = fs::read(part_path_public(dest)).unwrap();
    let mut start = 0usize;
    let segmented = lengths.iter().filter(|&&n| n > 0).count() > 1;
    for (&done, &len) in received.iter().zip(lengths.iter()) {
        if len == 0 { continue; }
        let end = start + done as usize;
        assert_eq!(&partial[start..end], &expected[start..end]);
        if segmented { assert!(partial[end..start+len as usize].iter().all(|&b| b == 0)); }
        start += len as usize;
    }
    let restored = TransferState::open_recovery(dest, &load_recovery(dest).unwrap()).unwrap();
    assert_eq!(restored.segment_snapshot(), (received, lengths));
    drop(restored);
    assert!(!dest.exists());
    fs::remove_file(part_path_public(dest)).unwrap();
    fs::remove_file(resume_path(dest)).unwrap();
}

#[test]
fn network_single_exhausts_three_retries_preserves_partial() {
    let body = network_body();
    let expected = body.clone();
    let fixture = NetworkFixture::start(move |index, mut socket, request| {
        let range = if index == 0 { None } else { requested_range(&request, body.len()) };
        if index > 0 {
            assert_eq!(range, Some((index * 16_384, body.len()-1)));
            assert!(request.contains("If-Range: \"net-v1\""));
        }
        send_network_response(&mut socket, &body, range, 16_384, "\"net-v1\"");
    });
    let dest = destination("network-exhausted");
    let started = Instant::now();
    let mut worker = network_worker(&fixture, &dest, 1, short_delays());
    let (result, state) = finish(&mut worker);
    assert!(result.unwrap_err().to_string().contains("Tentativas automáticas esgotadas"));
    assert_eq!(fixture.requests(), 4);
    assert_eq!(state.bytes, 65_536);
    assert!(started.elapsed() >= Duration::from_millis(140));
    assert!(started.elapsed() < Duration::from_secs(5));
    check_recoverable_partial(&dest, &fixture.url, state, &expected);
}

#[test]
fn network_retry_wait_pause_and_cancel_are_interruptible() {
    for cancel in [false, true] {
        let body = network_body();
        let expected = body.clone();
        let fixture = NetworkFixture::start(move |_, mut socket, _| {
            send_network_response(&mut socket, &body, None, 16_384, "\"net-v1\"");
        });
        let dest = destination(if cancel { "network-wait-cancel" } else { "network-wait-pause" });
        let mut worker = network_worker(&fixture, &dest, 1, RETRY_DELAYS);
        let deadline = Instant::now() + Duration::from_secs(5);
        while !worker.control.retry_waiting.load(Ordering::Acquire) {
            assert!(Instant::now() < deadline);
            thread::sleep(Duration::from_millis(2));
        }
        let stopped_at = Instant::now();
        if cancel { worker.control.cancel(); } else { worker.control.pause(); }
        let (result, state) = finish(&mut worker);
        assert!(stopped_at.elapsed() < Duration::from_millis(500));
        assert_eq!(fixture.requests(), 1);
        assert_eq!(result.unwrap(), if cancel { TransferOutcome::Cancelled } else { TransferOutcome::Paused });
        if cancel {
            assert_eq!(state.bytes, 0);
            assert!(!crate::transport::part_path_public(&dest).exists());
            assert!(!crate::transport::resume_path(&dest).exists());
            assert!(!dest.exists());
        } else {
            assert_eq!(state.bytes, 16_384);
            check_recoverable_partial(&dest, &fixture.url, state, &expected);
        }
    }
}

#[test]
fn network_retry_refuses_changed_etag_and_http_404() {
    for status_error in [false, true] {
        let body = network_body();
        let expected = body.clone();
        let fixture = NetworkFixture::start(move |index, mut socket, request| {
            if index == 0 {
                send_network_response(&mut socket, &body, None, 16_384, "\"net-v1\"");
            } else {
                assert_eq!(requested_range(&request, body.len()), Some((16_384, body.len()-1)));
                if status_error {
                    socket.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
                } else {
                    send_network_response(&mut socket, &body, Some((16_384, body.len()-1)), body.len(), "\"changed\"");
                }
            }
        });
        let dest = destination(if status_error { "network-404" } else { "network-etag" });
        let mut worker = network_worker(&fixture, &dest, 1, short_delays());
        let (result, state) = finish(&mut worker);
        assert!(!result.unwrap_err().to_string().contains("esgotadas"));
        assert_eq!(fixture.requests(), 2);
        assert_eq!(state.bytes, 16_384);
        check_recoverable_partial(&dest, &fixture.url, state, &expected);
    }
}

#[test]
fn network_segment_failure_retries_remaining_ranges_exactly() {
    let body = network_body();
    let expected = body.clone();
    let failed = AtomicBool::new(false);
    let fixture = NetworkFixture::start(move |_, mut socket, request| {
        let range = requested_range(&request, body.len()).unwrap();
        if range == (0, 0) {
            send_network_response(&mut socket, &body, Some(range), 1, "\"net-v1\"");
            return;
        }
        assert!(request.contains("If-Range: \"net-v1\""));
        let length = if range.0 == 0 && !failed.swap(true, Ordering::AcqRel) { 16_384 } else { range.1-range.0+1 };
        if range.0 > 0 && range.0 < 65_536 { assert_eq!(range.0, 16_384); }
        send_network_response(&mut socket, &body, Some(range), length, "\"net-v1\"");
    });
    let dest = destination("network-segment");
    let mut worker = network_worker(&fixture, &dest, 4, short_delays());
    let (result, state) = finish(&mut worker);
    assert_eq!(result.unwrap(), TransferOutcome::Completed);
    assert_eq!(state.bytes, expected.len() as u64);
    assert_eq!(state.segment_snapshot().0[..4], [65_536; 4]);
    assert!(fixture.requests() >= 3 && fixture.requests() <= 9);
    assert_eq!(fs::read(&dest).unwrap(), expected);
    fs::remove_file(dest).unwrap();
}

#[test]
fn network_zero_byte_segmented_exhaustion_keeps_recovery_map() {
    let body = network_body();
    let expected = body.clone();
    let fixture = NetworkFixture::start(move |_, mut socket, request| {
        let range = requested_range(&request, body.len()).unwrap();
        send_network_response(&mut socket, &body, Some(range), if range == (0, 0) { 1 } else { 0 }, "\"net-v1\"");
    });
    let dest = destination("network-segment-zero");
    let mut worker = network_worker(&fixture, &dest, 4, short_delays());
    let (result, state) = finish(&mut worker);
    assert!(result.unwrap_err().to_string().contains("esgotadas"));
    assert_eq!(state.bytes, 0);
    assert_eq!(state.segment_snapshot().1[..4], [65_536; 4]);
    check_recoverable_partial(&dest, &fixture.url, state, &expected);
}

#[test]
fn network_zero_byte_single_retry_uses_range_and_validator() {
    let body = network_body();
    let expected = body.clone();
    let fixture = NetworkFixture::start(move |index, mut socket, request| {
        if index == 0 {
            send_network_response(&mut socket, &body, None, 0, "\"net-v1\"");
        } else {
            assert_eq!(requested_range(&request, body.len()), Some((0, body.len()-1)));
            assert!(request.contains("If-Range: \"net-v1\""));
            send_network_response(&mut socket, &body, Some((0, body.len()-1)), body.len(), "\"net-v1\"");
        }
    });
    let dest = destination("network-single-zero");
    let mut worker = network_worker(&fixture, &dest, 1, short_delays());
    let (result, _) = finish(&mut worker);
    assert_eq!(result.unwrap(), TransferOutcome::Completed);
    assert_eq!(fixture.requests(), 2);
    assert_eq!(fs::read(&dest).unwrap(), expected);
    fs::remove_file(dest).unwrap();
}

#[test]
fn network_without_strong_validator_does_not_retry() {
    let body = network_body();
    let expected = body.clone();
    let fixture = NetworkFixture::start(move |_, mut socket, _| {
        send_network_response(&mut socket, &body, None, 16_384, "W/\"net-v1\"");
    });
    let dest = destination("network-no-validator");
    let mut worker = network_worker(&fixture, &dest, 1, short_delays());
    let (result, mut state) = finish(&mut worker);
    assert!(result.is_err());
    assert_eq!(fixture.requests(), 1);
    assert_eq!(state.bytes, 16_384);
    assert!(state.snapshot_for_recovery(&fixture.url).unwrap().is_none());
    drop(state);
    let part = crate::transport::part_path_public(&dest);
    assert_eq!(fs::read(&part).unwrap(), expected[..16_384]);
    assert!(!dest.exists());
    fs::remove_file(part).unwrap();
}

#[test]
fn network_receive_timeout_retries_confirmed_prefix() {
    let body = network_body();
    let expected = body.clone();
    let resumed = AtomicBool::new(false);
    let fixture = NetworkFixture::start(move |index, mut socket, request| {
        if index == 0 {
            send_network_response(&mut socket, &body, None, 65_536, "\"net-v1\"");
            let deadline = Instant::now() + Duration::from_secs(45);
            while !resumed.load(Ordering::Acquire) && Instant::now() < deadline {
                thread::sleep(Duration::from_millis(20));
            }
        } else {
            assert_eq!(requested_range(&request, body.len()), Some((65_536, body.len()-1)));
            assert!(request.contains("If-Range: \"net-v1\""));
            resumed.store(true, Ordering::Release);
            send_network_response(&mut socket, &body, Some((65_536, body.len()-1)), body.len(), "\"net-v1\"");
        }
    });
    let dest = destination("network-timeout");
    let started = Instant::now();
    let mut worker = network_worker(&fixture, &dest, 1, short_delays());
    let (result, state) = loop {
        if let Event::Finished { result, state } = worker.events.recv_timeout(Duration::from_secs(45)).unwrap() {
            worker.join().unwrap();
            break (result, state);
        }
    };
    assert_eq!(result.unwrap(), TransferOutcome::Completed);
    assert_eq!(state.bytes, expected.len() as u64);
    assert_eq!(fixture.requests(), 2);
    assert!(started.elapsed() >= Duration::from_secs(25));
    assert!(started.elapsed() < Duration::from_secs(45));
    assert_eq!(fs::read(&dest).unwrap(), expected);
    fs::remove_file(dest).unwrap();
}

fn reset_socket(socket: &TcpStream) {
    use std::os::windows::io::AsRawSocket;
    #[link(name = "ws2_32")]
    extern "system" {
        fn setsockopt(s: usize, level: i32, optname: i32, value: *const u8, len: i32) -> i32;
    }
    let linger = [1u16, 0u16];
    assert_eq!(unsafe { setsockopt(socket.as_raw_socket() as usize, 0xffff, 0x0080, linger.as_ptr().cast(), 4) }, 0);
}

#[test]
fn network_stop_during_blocked_read_wins_over_reset() {
    for cancel in [false, true] {
        let body = network_body();
        let (release, gate) = mpsc::channel();
        let gate = std::sync::Mutex::new(gate);
        let fixture = NetworkFixture::start(move |_, mut socket, _| {
            send_network_response(&mut socket, &body, None, 0, "\"net-v1\"");
            gate.lock().unwrap().recv_timeout(Duration::from_secs(5)).unwrap();
            reset_socket(&socket);
        });
        let dest = destination(if cancel { "network-reset-cancel" } else { "network-reset-pause" });
        let mut worker = Worker::start_with_connections(fixture.url.clone(), &dest, 1).unwrap();
        assert!(matches!(worker.events.recv_timeout(Duration::from_secs(5)).unwrap(), Event::Snapshot { bytes: 0, .. }));
        // Server has sent headers and will not send any body; allow the reader to enter WinHTTP.
        thread::sleep(Duration::from_millis(100));
        if cancel { worker.control.cancel(); } else { worker.control.pause(); }
        release.send(()).unwrap();
        let (result, state) = finish(&mut worker);
        assert_eq!(result.unwrap(), if cancel { TransferOutcome::Cancelled } else { TransferOutcome::Paused });
        assert_eq!(state.bytes, 0);
        assert!(!dest.exists());
        drop(state);
        let part = crate::transport::part_path_public(&dest);
        assert_eq!(part.exists(), !cancel);
        if !cancel { fs::remove_file(part).unwrap(); }
        assert_eq!(fixture.requests(), 1);
    }
}

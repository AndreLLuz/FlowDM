#[cfg(test)]
mod transfer_tests {
    use super::*;

    /// Self-contained loopback seed + tracker for the transfer tests.
    /// Replaces the external fixture executable: each test gets its own
    /// temporary root, seed session and tracker on 127.0.0.1, so the
    /// tests run in the default suite without external setup.
    struct LocalFixture {
        root: PathBuf,
        sources: [String; 2],
        finish: std::sync::Arc<std::sync::atomic::AtomicBool>,
        tracker_thread: Option<std::thread::JoinHandle<()>>,
        runtime: Option<tokio::runtime::Runtime>,
        session: Option<std::sync::Arc<Session>>,
    }
    impl LocalFixture {
        fn new() -> Self {
            use std::io::{Read, Write};
            static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let root = std::env::temp_dir().join(format!(
                "flowdm-fixture-{}-{stamp}-{}",
                std::process::id(),
                COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            ));
            std::fs::create_dir(&root).unwrap();
            let seed = root.join("seed");
            std::fs::create_dir(&seed).unwrap();
            for (name, offset) in [("primeiro.bin", 0), ("segundo.bin", 7)] {
                let bytes: Vec<u8> = (0..1048576).map(|i| ((i + offset) % 251) as u8).collect();
                std::fs::write(seed.join(name), bytes).unwrap();
            }
            let tracker = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            tracker.set_nonblocking(true).unwrap();
            let tracker_url = format!("http://{}/announce", tracker.local_addr().unwrap());
            let runtime = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .build()
                .unwrap();
            let (session, metadata, hash, port) = runtime.block_on(async {
                let torrent = librqbit::create_torrent(
                    &seed,
                    librqbit::CreateTorrentOptions {
                        name: Some("FluxoDM-local"),
                        trackers: vec![tracker_url.clone()],
                        piece_length: Some(32768),
                    },
                    &librqbit::spawn_utils::BlockingSpawner::new(2),
                )
                .await
                .unwrap();
                let metadata = torrent.as_bytes().unwrap();
                let session = Session::new_with_opts(
                    seed.clone(),
                    SessionOptions {
                        dht: None,
                        disable_trackers: true,
                        disable_local_service_discovery: true,
                        listen: Some(librqbit::ListenerOptions {
                            listen_addr: (std::net::Ipv4Addr::LOCALHOST, 0).into(),
                            enable_upnp_port_forwarding: false,
                            ..Default::default()
                        }),
                        ..Default::default()
                    },
                )
                .await
                .unwrap();
                let handle = session
                    .add_torrent(
                        AddTorrent::from_bytes(metadata.clone()),
                        Some(AddTorrentOptions {
                            overwrite: true,
                            output_folder: Some(seed.to_string_lossy().into_owned()),
                            disable_trackers: true,
                            ..Default::default()
                        }),
                    )
                    .await
                    .unwrap()
                    .into_handle()
                    .unwrap();
                handle.wait_until_initialized().await.unwrap();
                let port = session.listen_addr().unwrap().port();
                (session, metadata, torrent.info_hash().as_string(), port)
            });
            let finish = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
            let flag = finish.clone();
            let tracker_thread = std::thread::spawn(move || {
                while !flag.load(std::sync::atomic::Ordering::Relaxed) {
                    let Ok((mut stream, _)) = tracker.accept() else {
                        std::thread::sleep(Duration::from_millis(10));
                        continue;
                    };
                    let _ = stream.set_read_timeout(Some(Duration::from_secs(1)));
                    let mut request = [0; 8192];
                    if stream.read(&mut request).is_err() {
                        continue;
                    }
                    let mut body = b"d8:intervali5e5:peers6:".to_vec();
                    body.extend_from_slice(&[127, 0, 0, 1, (port >> 8) as u8, port as u8]);
                    body.push(b'e');
                    let _ = write!(
                        stream,
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    );
                    let _ = stream.write_all(&body);
                }
            });
            let torrent_path = root.join("fixture.torrent");
            std::fs::write(&torrent_path, metadata).unwrap();
            let sources = [
                torrent_path.to_string_lossy().into_owned(),
                format!("magnet:?xt=urn:btih:{hash}&tr={tracker_url}"),
            ];
            Self {
                root,
                sources,
                finish,
                tracker_thread: Some(tracker_thread),
                runtime: Some(runtime),
                session: Some(session),
            }
        }
        fn finish(mut self) {
            self.finish
                .store(true, std::sync::atomic::Ordering::Relaxed);
            if let Some(thread) = self.tracker_thread.take() {
                thread.join().unwrap();
            }
            if let (Some(runtime), Some(session)) = (self.runtime.take(), self.session.take()) {
                runtime.block_on(session.stop());
                drop(runtime);
            }
            std::fs::remove_dir_all(&self.root).unwrap();
        }
    }
    #[test]
    fn torrent_pause_shutdown_and_partial_resume_from_catalog() {
        use std::io::{Read, Write};
        let root = std::env::temp_dir().join(format!(
            "flowdm-item04-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&root).unwrap();
        let seed = root.join("seed");
        std::fs::create_dir(&seed).unwrap();
        let bytes: Vec<u8> = (0..1048576).map(|i| (i % 251) as u8).collect();
        std::fs::write(seed.join("a.bin"), &bytes).unwrap();
        std::fs::write(seed.join("b.bin"), &bytes).unwrap();
        let tracker = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        tracker.set_nonblocking(true).unwrap();
        let tracker_url = format!("http://{}/announce", tracker.local_addr().unwrap());
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap();
        let (session, metadata, hash, port) = rt.block_on(async {
            let torrent = librqbit::create_torrent(
                &seed,
                librqbit::CreateTorrentOptions {
                    name: Some("item04"),
                    trackers: vec![tracker_url.clone()],
                    piece_length: Some(32768),
                },
                &librqbit::spawn_utils::BlockingSpawner::new(2),
            )
            .await
            .unwrap();
            let metadata = torrent.as_bytes().unwrap();
            let session = Session::new_with_opts(
                seed.clone(),
                SessionOptions {
                    dht: None,
                    disable_trackers: true,
                    disable_local_service_discovery: true,
                    listen: Some(librqbit::ListenerOptions {
                        listen_addr: (std::net::Ipv4Addr::LOCALHOST, 0).into(),
                        enable_upnp_port_forwarding: false,
                        ..Default::default()
                    }),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
            let h = session
                .add_torrent(
                    AddTorrent::from_bytes(metadata.clone()),
                    Some(AddTorrentOptions {
                        overwrite: true,
                        output_folder: Some(seed.to_string_lossy().into_owned()),
                        disable_trackers: true,
                        ..Default::default()
                    }),
                )
                .await
                .unwrap()
                .into_handle()
                .unwrap();
            h.wait_until_initialized().await.unwrap();
            let port = session.listen_addr().unwrap().port();
            (session, metadata, torrent.info_hash().as_string(), port)
        });
        let finish = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let flag = finish.clone();
        let tracker_thread = std::thread::spawn(move || {
            while !flag.load(std::sync::atomic::Ordering::Relaxed) {
                let Ok((mut stream, _)) = tracker.accept() else {
                    std::thread::sleep(Duration::from_millis(10));
                    continue;
                };
                let _ = stream.set_read_timeout(Some(Duration::from_secs(1)));
                let mut request = [0; 8192];
                if stream.read(&mut request).is_err() {
                    continue;
                }
                let mut body = b"d8:intervali5e5:peers6:".to_vec();
                body.extend_from_slice(&[127, 0, 0, 1, (port >> 8) as u8, port as u8]);
                body.push(b'e');
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(&body);
            }
        });
        let path = root.join("fixture.torrent");
        std::fs::write(&path, metadata).unwrap();
        fn wait_event(worker: &Worker, predicate: impl Fn(&Event) -> bool) -> Event {
            let deadline = std::time::Instant::now() + Duration::from_secs(60);
            loop {
                assert!(
                    std::time::Instant::now() < deadline,
                    "torrent event timed out"
                );
                match worker.events.recv_timeout(Duration::from_secs(1)) {
                    Ok(Event::Error(e)) => panic!("torrent worker: {e}"),
                    Ok(event) if predicate(&event) => return event,
                    Ok(Event::Stopped) => panic!("worker stopped prematurely"),
                    _ => {}
                }
            }
        }
        for (index, source) in [
            path.to_string_lossy().into_owned(),
            format!("magnet:?xt=urn:btih:{hash}&tr={tracker_url}"),
        ]
        .into_iter()
        .enumerate()
        {
            let dest = root.join(format!("output-{index}"));
            let mut worker =
                Worker::prepare(source.clone(), dest.clone(), DEFAULT_PEER_LIMIT).unwrap();
            wait_event(
                &worker,
                |e| matches!(e, Event::Prepared(files) if files.len() == 2),
            );
            worker.send(Command::Start {
                files: vec![0],
                down: 128 * 1024,
                up: 0,
                concurrency: 3,
            });
            // Initial integrity checking also reports progress_bytes. Wait for
            // an actual live transfer before testing persistence of downloaded bytes.
            wait_event(
                &worker,
                |e| matches!(e, Event::Stats { progress_bytes, complete: false, live: Some(_), .. } if *progress_bytes > 0),
            );
            worker.send(Command::Pause);
            let paused = wait_event(&worker, |e| {
                matches!(
                    e,
                    Event::PauseConfirmed {
                        complete: false,
                        ..
                    }
                )
            });
            let Event::PauseConfirmed {
                progress_bytes: before,
                ..
            } = paused
            else {
                unreachable!()
            };
            // Switch to the other file once. The already verified bytes of the
            // deselected file must remain on disk and in the per-file counters.
            if index == 0 {
                let previous = std::fs::read(dest.join("a.bin")).unwrap();
                worker.send(Command::ResumeSelected(vec![1]));
                wait_event(
                    &worker,
                    |e| matches!(e, Event::Stats { paused: false, file_progress, .. } if file_progress.len() == 2 && file_progress[0] >= before && file_progress[1] > 0),
                );
                worker.send(Command::Pause);
                wait_event(&worker, |e| matches!(e, Event::PauseConfirmed { .. }));
                assert_eq!(std::fs::read(dest.join("a.bin")).unwrap(), previous);
            }
            worker.send(Command::ResumeSelected(vec![0]));
            wait_event(
                &worker,
                |e| matches!(e, Event::Stats { paused: false, file_progress, .. } if file_progress.len() == 2 && file_progress[0] >= before),
            );
            worker.stop();
            let final_event = wait_event(&worker, |e| matches!(e, Event::PauseConfirmed { .. }));
            let Event::PauseConfirmed {
                progress_bytes,
                total_bytes,
                ..
            } = final_event
            else {
                unreachable!()
            };
            assert!(progress_bytes >= before);
            wait_event(&worker, |e| matches!(e, Event::Stopped));
            worker.join();
            let entry = crate::torrent_registry::Entry {
                id: 1,
                source: source.clone(),
                destination: dest.clone(),
                files: vec![0],
                down: 0,
                up: 0,
                status: "paused".into(),
                progress: progress_bytes,
                total: total_bytes,
                started_at: String::new(),
                last_attempt_at: String::new(),
                last_rate: 0,
                last_remaining: 0,
                info_hash: hash.clone(),
                pause_reason: crate::model::PauseReason::Manual,
                peers: DEFAULT_PEER_LIMIT,
            };
            crate::torrent_registry::save(&root, &[entry.clone()]).unwrap();
            let restored = crate::torrent_registry::read(&root).unwrap().remove(0);
            assert_eq!(restored, entry);
            let mut resumed =
                Worker::resume_saved(restored.source, restored.destination, restored.peers)
                    .unwrap();
            wait_event(&resumed, |e| matches!(e, Event::Prepared(_)));
            resumed.send(Command::Start {
                files: restored.files,
                down: 0,
                up: 0,
                concurrency: 3,
            });
            wait_event(&resumed, |e| {
                matches!(e, Event::Stats { complete: true, .. })
            });
            resumed.stop();
            resumed.join();
            assert_eq!(std::fs::read(dest.join("a.bin")).unwrap(), bytes);
            assert!(
                !dest.join("b.bin").exists() || std::fs::read(dest.join("b.bin")).unwrap() != bytes
            );
            crate::torrent_registry::save(&root, &[]).unwrap();
            assert!(crate::torrent_registry::read(&root).unwrap().is_empty());
            assert_eq!(std::fs::read(dest.join("a.bin")).unwrap(), bytes);
            assert!(dest.join(MARKER).exists());
            std::fs::write(dest.join(MARKER), "invalid").unwrap();
            assert!(Worker::resume_saved(source, dest.clone(), DEFAULT_PEER_LIMIT).is_err());
            assert_eq!(std::fs::read(dest.join("a.bin")).unwrap(), bytes);
        }
        finish.store(true, std::sync::atomic::Ordering::Relaxed);
        tracker_thread.join().unwrap();
        rt.block_on(session.stop());
        drop(rt);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn concurrent_torrent_sessions_resume_exact_pieces() {
        let fixture = LocalFixture::new();
        let root = fixture.root.clone();
        let scratch = root.join("parallel");
        std::fs::create_dir(&scratch).unwrap();
        let sources = fixture.sources.clone();
        let dest = [scratch.join("first"), scratch.join("second")];
        let mut workers = Vec::new();
        for i in 0..2 {
            let worker =
                Worker::prepare(sources[i].clone(), dest[i].clone(), DEFAULT_PEER_LIMIT).unwrap();
            workers.push(worker);
        }
        for worker in &workers {
            let deadline = std::time::Instant::now() + Duration::from_secs(80);
            let mut prepared = false;
            while std::time::Instant::now() < deadline {
                match worker.events.recv_timeout(Duration::from_secs(2)) {
                    Ok(Event::Prepared(files)) => {
                        assert_eq!(files.len(), 2);
                        prepared = true;
                        break;
                    }
                    Ok(Event::Error(e)) => panic!("Metadata failed: {e}"),
                    Ok(Event::Stopped) => panic!("Stopped before start"),
                    _ => {}
                }
            }
            assert!(prepared, "Metadata timeout");
            worker.send(Command::Start {
                files: vec![0, 1],
                down: 128 * 1024,
                up: 256 * 1024,
                concurrency: 3,
            });
        }
        let mut partial = [false; 2];
        let deadline = std::time::Instant::now() + Duration::from_secs(25);
        while std::time::Instant::now() < deadline && !partial.iter().all(|x| *x) {
            for (i, w) in workers.iter().enumerate() {
                while let Ok(event) = w.events.try_recv() {
                    match event {
                        Event::Stats {
                            progress_bytes,
                            complete,
                            ..
                        } => {
                            assert!(
                                !complete,
                                "should observe partial transfer before completion"
                            );
                            if progress_bytes > 65536 {
                                partial[i] = true
                            }
                        }
                        Event::Error(e) => panic!("Transfer failed: {e}"),
                        _ => {}
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        assert!(
            partial.iter().all(|x| *x),
            "Two sessions did not transfer concurrently"
        );
        for mut worker in workers {
            worker.stop();
            worker.join();
        }
        for i in 0..2 {
            validate_resume_destination(&dest[i], &sources[i]).unwrap();
        }
        let mut resumed = Vec::new();
        for i in 0..2 {
            resumed.push(
                Worker::resume_saved(sources[i].clone(), dest[i].clone(), DEFAULT_PEER_LIMIT)
                    .unwrap(),
            );
        }
        for worker in &resumed {
            let deadline = std::time::Instant::now() + Duration::from_secs(90);
            let mut prepared = false;
            while std::time::Instant::now() < deadline {
                match worker.events.recv_timeout(Duration::from_secs(2)) {
                    Ok(Event::Prepared(_)) => {
                        prepared = true;
                        break;
                    }
                    Ok(Event::Error(e)) => panic!("Resume metadata failed: {e}"),
                    _ => {}
                }
            }
            assert!(prepared);
            worker.send(Command::Start {
                files: vec![0, 1],
                down: 0,
                up: 256 * 1024,
                concurrency: 3,
            });
        }
        for worker in &resumed {
            let deadline = std::time::Instant::now() + Duration::from_secs(90);
            let mut complete = false;
            while std::time::Instant::now() < deadline {
                match worker.events.recv_timeout(Duration::from_secs(2)) {
                    Ok(Event::Stats { complete: true, .. }) => {
                        complete = true;
                        break;
                    }
                    Ok(Event::Error(e)) => panic!("Resumed torrent error: {e}"),
                    _ => {}
                }
            }
            assert!(complete, "Resume timed out");
        }
        for mut worker in resumed {
            worker.stop();
            worker.join();
        }
        for output in &dest {
            for name in ["primeiro.bin", "segundo.bin"] {
                let expected = std::fs::read(root.join("seed").join(name)).unwrap();
                let actual = std::fs::read(output.join(name)).unwrap();
                assert_eq!(
                    actual,
                    expected,
                    "Resume checksum mismatch: {}",
                    output.display()
                );
            }
        }
        std::fs::remove_dir_all(scratch).unwrap();
        fixture.finish();
    }
    #[test]
    fn local_torrent_and_magnet() {
        let fixture = LocalFixture::new();
        let root = fixture.root.clone();
        let scratch = root.join("single");
        std::fs::create_dir(&scratch).unwrap();
        for (source, dest) in [
            (fixture.sources[0].clone(), scratch.join("download-torrent")),
            (fixture.sources[1].clone(), scratch.join("download-magnet")),
        ] {
            let mut worker = Worker::prepare(source, dest.clone(), DEFAULT_PEER_LIMIT).unwrap();
            let deadline = std::time::Instant::now() + Duration::from_secs(150);
            let mut complete = false;
            while std::time::Instant::now() < deadline {
                match worker.events.recv_timeout(Duration::from_secs(2)) {
                    Ok(Event::Prepared(files)) => {
                        assert_eq!(files.len(), 2);
                        worker.send(Command::Start {
                            files: vec![0, 1],
                            down: 0,
                            up: 262144,
                            concurrency: 3,
                        });
                    }
                    Ok(Event::Stats { complete: true, .. }) => {
                        complete = true;
                        break;
                    }
                    Ok(Event::Error(e)) => panic!("{e}"),
                    Ok(Event::Stopped) => panic!("worker stopped prematurely"),
                    _ => {}
                }
            }
            worker.stop();
            worker.join();
            assert!(complete, "transfer did not complete");
            for name in ["primeiro.bin", "segundo.bin"] {
                let expected = std::fs::read(root.join("seed").join(name)).unwrap();
                let actual = std::fs::read(dest.join(name)).unwrap();
                assert_eq!(actual, expected, "{name}");
            }
        }
        std::fs::remove_dir_all(scratch).unwrap();
        fixture.finish();
    }

    #[test]
    fn magnet_metadata_waits_for_explicit_selection_then_downloads_only_selected_file() {
        let fixture = LocalFixture::new();
        let dest = fixture.root.join("preview-selected");
        let mut worker =
            Worker::prepare(fixture.sources[1].clone(), dest.clone(), DEFAULT_PEER_LIMIT).unwrap();
        let deadline = std::time::Instant::now() + Duration::from_secs(150);
        let files = loop {
            assert!(std::time::Instant::now() < deadline, "metadata timed out");
            match worker.events.recv_timeout(Duration::from_secs(2)) {
                Ok(Event::Prepared(files)) => break files,
                Ok(Event::Error(error)) => panic!("{error}"),
                Ok(Event::Stopped) => panic!("worker stopped prematurely"),
                _ => {}
            }
        };
        assert_eq!(files.len(), 2);
        let wanted = files
            .iter()
            .position(|file| file.name == "segundo.bin")
            .unwrap();
        assert!(matches!(
            worker.events.recv_timeout(Duration::from_millis(250)),
            Err(mpsc::RecvTimeoutError::Timeout)
        ));
        for file in &files {
            assert!(
                !dest.join(&file.name).exists(),
                "payload created before Start"
            );
        }
        worker.send(Command::Start {
            files: vec![wanted],
            down: 0,
            up: 262144,
            concurrency: 3,
        });
        let deadline = std::time::Instant::now() + Duration::from_secs(150);
        loop {
            assert!(
                std::time::Instant::now() < deadline,
                "selected transfer timed out"
            );
            match worker.events.recv_timeout(Duration::from_secs(2)) {
                Ok(Event::Stats {
                    complete: true,
                    file_progress,
                    total_bytes,
                    ..
                }) => {
                    assert_eq!(total_bytes, files[wanted].length);
                    assert_eq!(file_progress[wanted], files[wanted].length);
                    assert_eq!(file_progress[1 - wanted], 0);
                    break;
                }
                Ok(Event::Error(error)) => panic!("{error}"),
                Ok(Event::Stopped) => panic!("worker stopped prematurely"),
                _ => {}
            }
        }
        worker.stop();
        worker.join();
        assert_eq!(
            std::fs::read(dest.join("segundo.bin")).unwrap(),
            std::fs::read(fixture.root.join("seed/segundo.bin")).unwrap()
        );
        // librqbit opens empty files for unselected entries when the transfer
        // starts. These aligned files share no pieces, so no unselected data
        // should be written even if a zero-length placeholder remains.
        assert_eq!(
            std::fs::metadata(dest.join("primeiro.bin"))
                .map(|meta| meta.len())
                .unwrap_or(0),
            0
        );
        fixture.finish();
    }
}

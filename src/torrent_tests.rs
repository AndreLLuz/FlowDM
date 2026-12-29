#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aggregate_peer_budget_accounts_for_metadata_and_transfer_reservations() {
        assert_eq!(
            MAX_METADATA_SEARCHES * METADATA_PEERS_PER_SEARCH + TRANSFER_PEER_BUDGET,
            GLOBAL_PEER_LIMIT
        );
        assert_eq!(transfer_peer_share(500, 1), 500);
        assert_eq!(transfer_peer_share(500, 3), 256);
        assert_eq!(transfer_peer_share(40, 3), 40);
        assert_eq!(transfer_peer_share(1, 16), 1);
        assert_eq!(transfer_peer_share(500, 16), 48);
        for concurrency in 1..=16 {
            assert!(
                transfer_peer_share(500, concurrency) as usize * usize::from(concurrency)
                    <= TRANSFER_PEER_BUDGET
            );
        }
        let budget = Semaphore::new(TRANSFER_PEER_BUDGET);
        let cap = transfer_peer_share(500, 3);
        let first = budget.try_acquire_many(cap).unwrap();
        let second = budget.try_acquire_many(cap).unwrap();
        let third = budget.try_acquire_many(cap).unwrap();
        assert!(budget.try_acquire_many(1).is_err());
        // Pause releases only the corresponding reservation; resume needs it back.
        drop(second);
        assert_eq!(budget.available_permits(), cap as usize);
        let resumed = budget.try_acquire_many(cap).unwrap();
        assert_eq!(budget.available_permits(), 0);
        // A change in configured concurrency cannot overcommit an existing session.
        assert!(budget
            .try_acquire_many(transfer_peer_share(500, 16))
            .is_err());
        drop((first, third, resumed));
        assert_eq!(budget.available_permits(), TRANSFER_PEER_BUDGET);
    }

    #[test]
    fn session_caps_rebalance_before_start_resume_and_after_pause() {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(async {
            let root = scratch("global-start-caps");
            let make_session = |path| {
                Session::new_with_opts(
                    path,
                    SessionOptions {
                        dht: None,
                        listen: None,
                        disable_local_service_discovery: true,
                        ..Default::default()
                    },
                )
            };
            let first = make_session(root.join("first")).await.unwrap();
            let second = make_session(root.join("second")).await.unwrap();
            let mut a = WorkerLimits::default();
            let mut b = WorkerLimits::default();
            let global = Some(1024 * 1024);
            let cap = |session: &Session| session.ratelimits.get_download_bps().unwrap().get();
            a.set(effective_down_bps(0, global, 1), 0);
            a.attach(&first);
            assert_eq!(cap(&first), 1024 * 1024);
            // Shrink the existing session before attaching the new one.
            a.set(effective_down_bps(0, global, 2), 0);
            b.set(effective_down_bps(0, global, 2), 0);
            b.attach(&second);
            assert_eq!(cap(&first) + cap(&second), 1024 * 1024);
            // Only after pause confirmation may the remaining session grow.
            a.set(effective_down_bps(0, global, 1), 0);
            assert_eq!(cap(&first), 1024 * 1024);
            // Resume must shrink the existing session and set the resumed cap first.
            a.set(effective_down_bps(0, global, 2), 0);
            b.set(effective_down_bps(128 * 1024, global, 2), 0);
            assert_eq!(cap(&first) + cap(&second), 640 * 1024);
            first.stop().await;
            second.stop().await;
        });
    }

    #[test]
    fn metadata_search_limit_waits_releases_and_cancels() {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(async {
            let gate = Semaphore::new(MAX_METADATA_SEARCHES);
            assert_eq!(MAX_METADATA_SEARCHES, 2);
            let first = gate.acquire().await.unwrap();
            let second = gate.acquire().await.unwrap();
            assert_eq!(gate.available_permits(), 0);
            let root = scratch("metadata-budget");
            let path = root.join("fixture.torrent");
            std::fs::write(&path, valid_torrent_bytes()).unwrap();
            let source = path.to_string_lossy().into_owned();
            let (_commands, rx) = channel::unbounded_channel();
            let (cancel, stop) = watch::channel(false);
            let (tx, events) = mpsc::channel();
            let limits = Mutex::new(WorkerLimits::default());
            let work = run(source.clone(), root.join("dest"), DEFAULT_PEER_LIMIT,
                rx, stop, &tx, false, false, &gate, &limits);
            tokio::pin!(work);
            // Poll once with both slots occupied: no session or metadata search may start.
            std::future::poll_fn(|cx| {
                use std::future::Future;
                assert!(work.as_mut().poll(cx).is_pending());
                std::task::Poll::Ready(())
            }).await;
            assert!(matches!(events.try_recv(), Ok(Event::Status(text)) if text == "Aguardando vaga para buscar metadados"));
            assert!(events.try_recv().is_err());
            cancel.send(true).unwrap();
            work.await.unwrap();
            assert_eq!(gate.available_permits(), 0);

            let (_commands, rx) = channel::unbounded_channel();
            let (cancel, stop) = watch::channel(false);
            let (tx, events) = mpsc::channel();
            let limits = Mutex::new(WorkerLimits::default());
            let work = run(source, root.join("dest"), DEFAULT_PEER_LIMIT,
                rx, stop, &tx, false, false, &gate, &limits);
            tokio::pin!(work);
            std::future::poll_fn(|cx| {
                use std::future::Future;
                assert!(work.as_mut().poll(cx).is_pending());
                std::task::Poll::Ready(())
            }).await;
            assert!(matches!(events.try_recv(), Ok(Event::Status(text)) if text == "Aguardando vaga para buscar metadados"));
            drop(first);
            // Drive the real worker to Prepared, leaving it waiting for Start.
            tokio::time::timeout(Duration::from_secs(10), async {
                loop {
                    tokio::select! {
                        result = &mut work => panic!("worker ended before selection: {result:?}"),
                        _ = tokio::time::sleep(Duration::from_millis(10)) => {}
                    }
                    if events.try_iter().any(|event| matches!(event, Event::Prepared(_))) {
                        break;
                    }
                }
            }).await.unwrap();
            assert_eq!(gate.available_permits(), 1, "selection must not hold a search slot");
            cancel.send(true).unwrap();
            work.await.unwrap();
            drop(second);
            assert_eq!(gate.available_permits(), MAX_METADATA_SEARCHES);
            std::fs::remove_dir_all(root).unwrap();
        });
    }

    #[test]
    fn rejects_windows_escape_and_device_names() {
        for s in [
            "..",
            ".",
            "a/b",
            "a\\b",
            "C:evil",
            "NUL",
            "COM1.txt",
            " COM1.txt",
            "trailing.",
            "x ",
            "",
        ] {
            assert!(validate_component(s).is_err(), "{s}");
        }
        assert!(validate_component("vídeo 01.mkv").is_ok());
    }

    #[test]
    fn stall_tracker_flags_no_peers_then_recovers() {
        let mut t = StallTracker::default();
        assert_eq!(t.observe(Duration::from_secs(0), 0, 0), Stall::Normal);
        assert_eq!(t.observe(Duration::from_secs(29), 0, 0), Stall::Normal);
        assert_eq!(t.observe(Duration::from_secs(30), 0, 0), Stall::NoPeers);
        // A peer appears: back to normal, progress clock starts.
        assert_eq!(t.observe(Duration::from_secs(40), 3, 100), Stall::Normal);
        assert_eq!(t.observe(Duration::from_secs(100), 3, 100), Stall::Normal);
        assert_eq!(
            t.observe(Duration::from_secs(220), 3, 100),
            Stall::NoProgress
        );
        // Progress resumes: normal again.
        assert_eq!(t.observe(Duration::from_secs(230), 3, 200), Stall::Normal);
    }

    #[test]
    fn engine_error_message_is_actionable() {
        let with = engine_error_message(Some("disk full"));
        assert!(with.contains("disk full") && with.contains("Continuar"));
        let without = engine_error_message(None);
        assert!(without.contains("Continuar"));
        assert_eq!(engine_error_message(Some("  ")), without);
    }

    #[test]
    fn magnet_peer_hints_are_stripped_before_storage() {
        let magnet = "magnet:?xt=urn:btih:5b1e0d988fc7a0c9e99bd852071681a59974b39f&dn=ubuntu&x.pe=203.0.113.7:6881&tr=https%3A%2F%2Ftracker.example%2Fannounce%3Fpasskey%3Dsecret&X.PE=%5B2001%3Adb8%3A%3A1%5D%3A6881";
        let clean = sanitize_magnet_source(magnet);
        assert!(!clean.to_ascii_lowercase().contains("x.pe"), "{clean}");
        assert!(!clean.contains("203.0.113.7"), "{clean}");
        // Infohash, name and tracker (including a private passkey) stay,
        // so the task still resumes against the same swarm.
        assert!(clean.contains("xt=urn:btih:5b1e"), "{clean}");
        assert!(clean.contains("dn=ubuntu"), "{clean}");
        assert!(clean.contains("passkey%3Dsecret"), "{clean}");
        // Non-magnet sources and magnets without hints are untouched.
        assert_eq!(
            sanitize_magnet_source(r"C:\Downloads\a.torrent"),
            r"C:\Downloads\a.torrent"
        );
        let plain = "magnet:?xt=urn:btih:5b1e0d988fc7a0c9e99bd852071681a59974b39f";
        assert_eq!(sanitize_magnet_source(plain), plain);
    }

    #[test]
    fn announced_client_name_has_no_version() {
        assert_eq!(CLIENT_NAME, "FlowDM");
        assert!(!CLIENT_NAME.contains('/'));
        assert!(!CLIENT_NAME.chars().any(|c| c.is_ascii_digit()));
    }

    #[test]
    fn effective_down_limit_combines_task_and_global_share() {
        // No limits: unlimited.
        assert_eq!(effective_down_bps(0, None, 1), 0);
        // Per-task only.
        assert_eq!(effective_down_bps(100_000, None, 3), 100_000);
        // Global only: equal share among active transfers.
        assert_eq!(effective_down_bps(0, Some(512 * 1024), 1), 512 * 1024);
        assert_eq!(effective_down_bps(0, Some(512 * 1024), 2), 256 * 1024);
        // Both: the lower wins, in either direction.
        assert_eq!(effective_down_bps(100_000, Some(512 * 1024), 1), 100_000);
        assert_eq!(effective_down_bps(100_000, Some(512 * 1024), 8), 65_536);
        // Zero active never divides by zero; zero global means disabled.
        assert_eq!(effective_down_bps(0, Some(1024), 0), 1024);
        assert_eq!(effective_down_bps(0, Some(0), 1), 0);
        assert!(valid_peer_limit(1) && valid_peer_limit(DEFAULT_PEER_LIMIT));
        assert!(!valid_peer_limit(0) && !valid_peer_limit(MAX_PEER_LIMIT + 1));
    }
    #[test]
    fn session_limit_reapplied_only_on_change() {
        // Re-applying the same cap must be a no-op: librqbit replaces the
        // governor limiter with a full token bucket on every set, and the
        // UI re-syncs limits on every 50 ms tick.
        assert!(!limit_changed(NonZeroU32::new(512 * 1024), 512 * 1024));
        assert!(!limit_changed(None, 0));
        assert!(limit_changed(None, 512 * 1024));
        assert!(limit_changed(NonZeroU32::new(512 * 1024), 0));
        assert!(limit_changed(NonZeroU32::new(512 * 1024), 256 * 1024));
    }
    #[test]
    fn rejects_oversized_metadata_and_components() {
        let root = std::env::temp_dir().join(
            format!(
                "fluxodm-security-{}-{:?}",
                std::process::id(),
                std::thread::current().id()
            )
            .replace(['(', ')', ' '], ""),
        );
        std::fs::create_dir(&root).unwrap();
        let path = root.join("test.torrent");
        let file = std::fs::File::create(&path).unwrap();
        file.set_len(16 * 1024 * 1024 + 1).unwrap();
        drop(file);
        assert!(read_torrent_bounded(&path).is_err());
        std::fs::write(&path, []).unwrap();
        assert!(read_torrent_bounded(&path).is_err());
        std::fs::write(&path, b"test").unwrap();
        assert_eq!(read_torrent_bounded(&path).unwrap(), b"test");
        std::fs::remove_file(&path).unwrap();
        std::fs::remove_dir(&root).unwrap();
        assert!(validate_component(&"a".repeat(256)).is_err());
        assert!(validate_component(&"a".repeat(255)).is_ok());
    }
    fn scratch(name: &str) -> PathBuf {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root =
            std::env::temp_dir().join(format!("flowdm-{name}-{}-{nonce}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        root
    }
    fn valid_torrent_bytes() -> &'static [u8] {
        b"d4:infod6:lengthi1e4:name4:test12:piece lengthi1e6:pieces20:01234567890123456789ee"
    }
    #[test]
    fn tracker_addresses_are_read_from_metainfo_without_network() {
        let tracker = "http://127.0.0.1:1234/announce";
        let mut bytes = format!(
            "d8:announce{}:{}13:announce-listll{}:{}el{}:{}ee",
            tracker.len(),
            tracker,
            tracker.len(),
            tracker,
            tracker.len(),
            tracker
        )
        .into_bytes();
        bytes.extend_from_slice(&valid_torrent_bytes()[1..]);
        assert_eq!(tracker_addresses(&bytes), vec![tracker.to_owned()]);
        assert!(tracker_addresses(valid_torrent_bytes()).is_empty());
        assert!(tracker_addresses(b"invalid").is_empty());
    }
    #[test]
    fn validates_missing_empty_large_and_malformed_torrent_files() {
        let root = scratch("torrent-source-errors");
        let missing = root.join("missing.torrent");
        assert!(torrent_info_hash(&missing.to_string_lossy())
            .unwrap_err()
            .to_string()
            .contains("Arquivo torrent inválido"));
        let path = root.join("candidate.torrent");
        std::fs::write(&path, []).unwrap();
        assert!(torrent_info_hash(&path.to_string_lossy())
            .unwrap_err()
            .to_string()
            .contains("vazio"));
        let large = std::fs::File::create(&path).unwrap();
        large.set_len(16 * 1024 * 1024 + 1).unwrap();
        drop(large);
        assert!(torrent_info_hash(&path.to_string_lossy())
            .unwrap_err()
            .to_string()
            .contains("16 MiB"));
        std::fs::write(&path, b"not a torrent").unwrap();
        assert!(torrent_info_hash(&path.to_string_lossy())
            .unwrap_err()
            .to_string()
            .contains("malformado"));
        assert!(Worker::prepare(
            path.to_string_lossy().into_owned(),
            root.join("out"),
            DEFAULT_PEER_LIMIT
        )
        .is_err());
        assert!(!root.join("out").exists());
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn accepts_v1_hybrid_and_case_insensitive_magnet_prefix_but_rejects_v2_only() {
        let v1_hash = "0123456789abcdef0123456789abcdef01234567";
        let v1 = format!("magnet:?xt=urn:btih:{v1_hash}");
        let upper = format!("MAGNET:?xt=urn:btih:{v1_hash}");
        let hybrid = format!("{v1}&xt=urn:btmh:1220{}", "a".repeat(64));
        assert!(is_magnet_source(&upper));
        assert!(is_torrent_source(&upper));
        assert_eq!(
            torrent_info_hash(&v1).unwrap(),
            torrent_info_hash(&upper).unwrap()
        );
        assert_eq!(torrent_info_hash(&upper).unwrap(), v1_hash);
        assert_eq!(torrent_info_hash(&hybrid).unwrap(), v1_hash);
        let v2 = format!("magnet:?xt=urn:btmh:1220{}", "b".repeat(64));
        let error = torrent_info_hash(&v2).unwrap_err().to_string();
        assert!(error.contains("v2 ainda não é compatível"), "{error}");
    }
    fn base32_encode_hex20(hex: &str) -> String {
        const ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
        let bytes: Vec<u8> = (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
            .collect();
        let mut out = String::with_capacity(32);
        let mut buffer = 0u16;
        let mut bits = 0u8;
        for byte in bytes {
            buffer = (buffer << 8) | byte as u16;
            bits += 8;
            while bits >= 5 {
                bits -= 5;
                out.push(ALPHABET[((buffer >> bits) & 0x1f) as usize] as char);
            }
        }
        if bits > 0 {
            out.push(ALPHABET[((buffer << (5 - bits)) & 0x1f) as usize] as char);
        }
        out
    }
    #[test]
    fn detects_duplicate_between_torrent_file_and_magnet_in_both_directions() {
        let root = scratch("torrent-duplicate-both");
        let path = root.join("same.torrent");
        let other_path = root.join("other.torrent");
        std::fs::write(&path, valid_torrent_bytes()).unwrap();
        let other_bytes =
            b"d4:infod6:lengthi2e4:name4:test12:piece lengthi2e6:pieces20:01234567890123456789ee";
        std::fs::write(&other_path, other_bytes).unwrap();
        let torrent_hash = torrent_info_hash(&path.to_string_lossy()).unwrap();
        let other_hash = torrent_info_hash(&other_path.to_string_lossy()).unwrap();
        assert_ne!(torrent_hash, other_hash);

        let magnets = [
            format!(
                "magnet:?xt=urn:btih:{torrent_hash}&dn=Exemplo&tr=http://127.0.0.1:8080/announce"
            ),
            format!("MAGNET:?xt=urn:btih:{}", torrent_hash.to_ascii_uppercase()),
            format!("magnet:?xt=urn:btih:{}", base32_encode_hex20(&torrent_hash)),
        ];
        for magnet in &magnets {
            let magnet_hash = torrent_info_hash(magnet).unwrap();
            assert_eq!(magnet_hash, torrent_hash, "{magnet}");
            // .torrent cadastrado primeiro, depois magnet
            assert!(
                has_duplicate_info_hash(&magnet_hash, [torrent_hash.clone()]),
                "{magnet}"
            );
            // magnet cadastrado primeiro, depois .torrent
            assert!(
                has_duplicate_info_hash(&torrent_hash, [magnet_hash.clone()]),
                "{magnet}"
            );
            // outro torrent nao e duplicado
            assert!(
                !has_duplicate_info_hash(&other_hash, [magnet_hash]),
                "{magnet}"
            );
        }
        // Fallback e persistencia: mesmo apos remover o arquivo .torrent, o hash salvo detecta o magnet.
        std::fs::remove_file(&path).unwrap();
        assert!(resolve_info_hash(&path.to_string_lossy(), None).is_none());
        let saved_hash = resolve_info_hash(
            &path.to_string_lossy(),
            Some(&torrent_hash.to_ascii_uppercase()),
        )
        .unwrap();
        assert_eq!(saved_hash, torrent_hash);
        let magnet_hash = torrent_info_hash(&magnets[0]).unwrap();
        assert!(has_duplicate_info_hash(&magnet_hash, [saved_hash]));
        // Hash salvo prevalece se o arquivo no mesmo caminho for trocado por outro torrent.
        let replaced =
            resolve_info_hash(&other_path.to_string_lossy(), Some(&torrent_hash)).unwrap();
        assert_eq!(replaced, torrent_hash);
        // Hash em cache invalido cai para a origem.
        assert_eq!(
            resolve_info_hash(&other_path.to_string_lossy(), Some("invalido")).unwrap(),
            other_hash
        );
        assert!(!has_duplicate_info_hash("", ["".to_string()]));
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn destination_errors_name_the_concrete_problem() {
        assert!(validate_destination(Path::new("relative"))
            .unwrap_err()
            .to_string()
            .contains("absoluto"));
        let root = scratch("torrent-destination");
        let missing_parent = root.join("missing").join("new");
        assert!(validate_destination(&missing_parent)
            .unwrap_err()
            .to_string()
            .contains("pasta-pai"));
        assert!(validate_destination(&root)
            .unwrap_err()
            .to_string()
            .contains("existente"));
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn verifies_resume_marker_and_source_integrity() {
        let root = std::env::temp_dir().join(format!("fluxodm-v009-marker-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let metadata = root.join("source.torrent");
        std::fs::write(&metadata, b"first metadata").unwrap();
        let source = metadata.to_string_lossy().into_owned();
        let destination = root.join("output");
        assert!(validate_destination(&destination).is_ok());
        std::fs::create_dir(&destination).unwrap();
        assert!(validate_resume_destination(&destination, &source).is_err());
        write_resume_marker(&destination, &source).unwrap();
        assert!(validate_resume_destination(&destination, &source).is_ok());
        assert!(validate_resume_destination(&destination, "magnet:?xt=urn:btih:dead").is_err());
        std::fs::write(&metadata, b"DIFFERENT metadata").unwrap();
        assert!(validate_resume_destination(&destination, &source).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn refuses_existing_destination() {
        assert!(validate_destination(&std::env::temp_dir()).is_err());
        assert!(validate_destination(Path::new("relative")).is_err());
    }
}

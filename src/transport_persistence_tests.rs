#[cfg(test)]
mod persistence_transport_tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn destination(label: &str) -> PathBuf {
        let id = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root =
            std::env::temp_dir().join(format!("fluxodm-v005-{label}-{}-{id}", std::process::id()));
        fs::create_dir(&root).unwrap();
        root.join("file.bin")
    }
    fn cleanup(dest: &Path) {
        for path in [dest.to_path_buf(), part_path(dest), resume_path(dest)] {
            if path.exists() {
                fs::remove_file(path).unwrap();
            }
        }
        fs::remove_dir(dest.parent().unwrap()).unwrap();
    }
    fn single_stream(dest: &Path) -> TransferState {
        let mut state = TransferState::new(dest).unwrap();
        state.file.as_mut().unwrap().write_all(b"hello").unwrap();
        state.bytes = 5;
        state.total = Some(10);
        state.validator = Some("\"fixture-etag\"".to_owned());
        state
    }
    #[test]
    fn single_stream_recovers_bytes_after_reopen() {
        let dest = destination("stream");
        let mut state = single_stream(&dest);
        let saved = state
            .snapshot_for_recovery("http://127.0.0.1/test")
            .unwrap()
            .unwrap();
        save_recovery(&dest, &saved).unwrap();
        drop(state);
        let disk = load_recovery(&dest).unwrap();
        let recovered = TransferState::open_recovery(&dest, &disk).unwrap();
        assert_eq!(recovered.bytes, 5);
        assert_eq!(recovered.total, Some(10));
        assert_eq!(recovered.validator, Some("\"fixture-etag\"".to_owned()));
        assert_eq!(recovered.segment_snapshot().0[0], 5);
        drop(recovered);
        cleanup(&dest);
    }
    #[test]
    fn fails_closed_when_partial_is_changed() {
        let dest = destination("tampered");
        let mut state = single_stream(&dest);
        let saved = state
            .snapshot_for_recovery("http://127.0.0.1/test")
            .unwrap()
            .unwrap();
        save_recovery(&dest, &saved).unwrap();
        drop(state);
        fs::write(part_path(&dest), b"jello").unwrap();
        let disk = load_recovery(&dest).unwrap();
        assert!(TransferState::open_recovery(&dest, &disk).is_err());
        assert_eq!(fs::read(part_path(&dest)).unwrap(), b"jello");
        cleanup(&dest);
    }

    #[test]
    fn fails_closed_when_partial_mtime_changes() {
        let dest = destination("mtime-changed");
        let mut state = single_stream(&dest);
        let saved = state.snapshot_for_recovery("http://127.0.0.1/test").unwrap().unwrap();
        save_recovery(&dest, &saved).unwrap();
        drop(state);
        let part = part_path(&dest);
        let file = fs::OpenOptions::new().write(true).open(&part).unwrap();
        file.set_times(fs::FileTimes::new().set_modified(SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1))).unwrap();
        drop(file);
        let disk = load_recovery(&dest).unwrap();
        assert!(TransferState::open_recovery(&dest, &disk).is_err());
        assert_eq!(fs::read(&part).unwrap(), b"hello");
        cleanup(&dest);
    }
    #[test]
    fn rejects_truncated_or_expanded_part_for_stream_and_segmented_state() {
        for actual_len in [4u64, 6] {
            let dest = destination("stream-size-mismatch");
            let mut state = single_stream(&dest);
            state.file.as_mut().unwrap().set_len(actual_len).unwrap();
            assert!(run_transfer_into(
                "http://127.0.0.1:1/not-contacted",
                &mut state,
                Arc::new(TransferControl::new()),
                |_, _| {},
            ).is_err());
            assert_eq!(state.file.as_ref().unwrap().metadata().unwrap().len(), actual_len);
            assert!(part_path(&dest).exists());
            assert!(!dest.exists());
            drop(state);
            cleanup(&dest);
        }
        let total = 65_536u64;
        for actual_len in [total - 1, total + 1] {
            let dest = destination("segmented-size-mismatch");
            let mut state = TransferState::new(&dest).unwrap();
            let ranges = plan_segments(total, 2).unwrap();
            {
                let file = state.file.as_mut().unwrap();
                file.set_len(total).unwrap();
            }
            state.total = Some(total);
            state.validator = Some("\"fixture-etag\"".into());
            state.segments = Some(ranges.into_iter().map(|(start, end)| SegmentProgress {
                start,
                end,
                received: 0,
            }).collect());
            state.file.as_mut().unwrap().set_len(actual_len).unwrap();
            assert!(run_transfer_auto_into_with_connections(
                "http://127.0.0.1:1/not-contacted",
                &mut state,
                Arc::new(TransferControl::new()),
                2,
                |_, _, _, _| {},
            ).is_err());
            assert_eq!(state.file.as_ref().unwrap().metadata().unwrap().len(), actual_len);
            assert!(part_path(&dest).exists());
            assert!(!dest.exists());
            drop(state);
            cleanup(&dest);
        }
    }
    #[test]
    fn reopened_single_stream_continues_over_real_http_range() {
        use std::net::TcpListener;
        use std::thread;
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/partial", listener.local_addr().unwrap());
        let server = thread::spawn(move || {
            let (mut connection, _) = listener.accept().unwrap();
            let mut request = Vec::new();
            let mut byte = [0u8];
            while !request.ends_with(b"\r\n\r\n") {
                connection.read_exact(&mut byte).unwrap();
                request.push(byte[0]);
            }
            let text = String::from_utf8(request).unwrap();
            assert!(text.contains("Range: bytes=5-"));
            assert!(text.contains("If-Range: \"fixture-etag\""));
            connection.write_all(
                b"HTTP/1.1 206 Partial Content\r\nContent-Range: bytes 5-9/10\r\nContent-Length: 5\r\nETag: \"fixture-etag\"\r\nConnection: close\r\n\r\nworld"
            ).unwrap();
        });
        let dest = destination("single-range");
        let mut state = single_stream(&dest);
        let saved = state.snapshot_for_recovery(&url).unwrap().unwrap();
        save_recovery(&dest, &saved).unwrap();
        drop(state);
        let metadata = load_recovery(&dest).unwrap();
        let mut resumed = TransferState::open_recovery(&dest, &metadata).unwrap();
        let result = run_transfer_auto_into(
            &url,
            &mut resumed,
            Arc::new(TransferControl::new()),
            |_, _, _, _| {},
        )
        .unwrap();
        assert_eq!(result, TransferOutcome::Completed);
        assert_eq!(fs::read(&dest).unwrap(), b"helloworld");
        server.join().unwrap();
        remove_recovery(&dest).unwrap();
        cleanup(&dest);
    }
    #[test]
    fn refuses_modified_metadata_and_foreign_destination() {
        let dest = destination("metadata");
        let mut state = single_stream(&dest);
        let saved = state
            .snapshot_for_recovery("https://example.org/file")
            .unwrap()
            .unwrap();
        save_recovery(&dest, &saved).unwrap();
        drop(state);
        let other = dest.parent().unwrap().join("other.bin");
        assert!(decode_descriptor(&fs::read(resume_path(&dest)).unwrap(), &other).is_err());
        let path = resume_path(&dest);
        let mut contents = fs::read(&path).unwrap();
        contents[48] ^= 0x80;
        fs::write(&path, &contents).unwrap();
        assert!(load_recovery(&dest).is_err());
        assert_eq!(fs::read(part_path(&dest)).unwrap(), b"hello");
        cleanup(&dest);
    }
    #[test]
    fn rejects_broken_segment_layout_and_unknown_validator() {
        let dest = destination("invalid");
        let mut state = single_stream(&dest);
        let mut descriptor = state
            .snapshot_for_recovery("https://example.org/file")
            .unwrap()
            .unwrap();
        descriptor.validator = Some("W/\"weak\"".into());
        assert!(save_recovery(&dest, &descriptor).is_err());
        descriptor.validator = Some("\"fixture-etag\"".into());
        descriptor.segments = vec![(0, 4, 5), (6, 9, 0)];
        assert!(save_recovery(&dest, &descriptor).is_err());
        drop(state);
        cleanup(&dest);
    }
    #[test]
    fn unverified_stream_is_not_marked_recoverable() {
        let dest = destination("unverified");
        let mut state = single_stream(&dest);
        state.validator = None;
        assert!(state
            .snapshot_for_recovery("https://example.org/file")
            .unwrap()
            .is_none());
        assert!(!resume_path(&dest).exists());
        drop(state);
        cleanup(&dest);
    }
    #[test]
    fn resume_descriptor_roundtrips_twenty_and_thirty_two_segments() {
        let dest = destination("segment-counts");
        for count in [20usize, 32] {
            let total = count as u64 * 1024;
            let segments = (0..count)
                .map(|index| {
                    let start = index as u64 * 1024;
                    (start, start + 1023, 0)
                })
                .collect();
            let descriptor = RecoveryDescriptor {
                url: "https://example.org/file.bin".into(),
                total: Some(total),
                validator: Some("\"fixture-etag\"".into()),
                segments,
                bytes: 0,
                part_size: total,
                part_last_write: 0,
                fingerprint: [0; 32],
            };
            let encoded = encode_descriptor(&descriptor, &dest).unwrap();
            let decoded = decode_descriptor(&encoded, &dest).unwrap();
            assert_eq!(decoded.segments.len(), count);
            assert_eq!(decoded.segments.last().unwrap().1, total - 1);
        }
        fs::remove_dir(dest.parent().unwrap()).unwrap();
    }
}

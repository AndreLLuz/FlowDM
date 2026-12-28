#[cfg(test)]
mod persistence_transport_tests {
    use super::*;
    use std::{io::{Read, Write}, net::TcpListener, thread, time::{SystemTime, UNIX_EPOCH}};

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
    #[test]
    fn temporary_directory_and_server_time_survive_recovery_roundtrip() {
        let dest = destination("temporary-directory");
        let temporary = dest.parent().unwrap().join("chosen-temp");
        let expected_time = httpdate::parse_http_date("Wed, 21 Oct 2015 07:28:00 GMT").unwrap();
        let mut state = TransferState::new_in_temporary_directory(&dest, &temporary).unwrap();
        assert_eq!(state.part.parent(), Some(temporary.as_path()));
        state.file.as_mut().unwrap().write_all(b"hello").unwrap();
        state.bytes = 5;
        state.total = Some(10);
        state.validator = Some("\"fixture-etag\"".into());
        state.server_modified = Some(expected_time);
        let descriptor = state.snapshot_for_recovery("http://127.0.0.1/file").unwrap().unwrap();
        save_recovery(&dest, &descriptor).unwrap();
        let stored = load_recovery(&dest).unwrap();
        assert_eq!(stored.part_path, temporary_part_path(&dest, &temporary));
        assert_eq!(stored.server_modified, Some(expected_time));
        // Windows does not allow the recovery handle to reopen the partial while
        // the original transfer still owns it.
        drop(state);
        let resumed = TransferState::open_recovery(&dest, &stored).unwrap();
        assert_eq!(resumed.part, stored.part_path);
        drop(resumed);
        fs::remove_dir_all(temporary).unwrap();
        cleanup(&dest);
    }

    #[test]
    fn server_creation_date_is_applied_only_when_enabled_and_http_date_is_valid() {
        let dest = destination("server-created-time");
        let file_path = part_path(&dest);
        let file = OpenOptions::new().write(true).create_new(true).open(&file_path).unwrap();
        let original = file.metadata().unwrap().created().unwrap();
        let server_time = httpdate::parse_http_date("Wed, 21 Oct 2015 07:28:00 GMT").unwrap();
        assert_eq!(parse_server_modified_time("Wed, 21 Oct 2015 07:28:00 GMT"), Some(server_time));
        assert_eq!(parse_server_modified_time("not an HTTP date"), None);
        apply_server_creation_time(&file, false, Some(server_time)).unwrap();
        assert_eq!(file.metadata().unwrap().created().unwrap(), original);
        apply_server_creation_time(&file, true, Some(server_time)).unwrap();
        assert_eq!(file.metadata().unwrap().created().unwrap(), server_time);
        drop(file);
        cleanup(&dest);
    }

    #[test]
    fn download_uses_custom_temporary_directory_and_server_creation_date() {
        let dest = destination("temporary-download");
        let temporary = dest.parent().unwrap().join("configured-temp");
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/file.bin", listener.local_addr().unwrap());
        let body = b"download-with-server-time".to_vec();
        let expected_time = httpdate::parse_http_date("Wed, 21 Oct 2015 07:28:00 GMT").unwrap();
        let server_body = body.clone();
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream.set_read_timeout(Some(std::time::Duration::from_secs(5))).unwrap();
            let mut request = Vec::new();
            let mut byte = [0u8; 1];
            while stream.read_exact(&mut byte).is_ok() {
                request.push(byte[0]);
                if request.ends_with(b"\r\n\r\n") { break; }
                assert!(request.len() < 32_768);
            }
            write!(stream,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nLast-Modified: Wed, 21 Oct 2015 07:28:00 GMT\r\nETag: \"server-time-v1\"\r\nConnection: close\r\n\r\n",
                server_body.len()).unwrap();
            stream.write_all(&server_body).unwrap();
        });
        let mut state = TransferState::new_in_temporary_directory(&dest, &temporary).unwrap();
        state.set_server_creation_date_enabled(true);
        assert_eq!(state.part.parent(), Some(temporary.as_path()));
        assert_eq!(run_transfer_auto_into_with_connections(
            &url, &mut state, Arc::new(TransferControl::new()), 1, |_, _, _, _| {},
        ).unwrap(), TransferOutcome::Completed);
        server.join().unwrap();
        assert_eq!(fs::read(&dest).unwrap(), body);
        assert_eq!(fs::metadata(&dest).unwrap().created().unwrap(), expected_time);
        assert!(!temporary_part_path(&dest, &temporary).exists());
        fs::remove_dir_all(temporary).unwrap();
        cleanup(&dest);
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
    fn ignoring_partial_mtime_still_checks_size_and_content_fingerprint() {
        let dest = destination("ignore-mtime-safe");
        let mut state = single_stream(&dest);
        let saved = state.snapshot_for_recovery("http://127.0.0.1/test").unwrap().unwrap();
        save_recovery(&dest, &saved).unwrap();
        drop(state);
        let part = part_path(&dest);
        let file = fs::OpenOptions::new().write(true).open(&part).unwrap();
        file.set_times(fs::FileTimes::new().set_modified(SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1))).unwrap();
        drop(file);
        let disk = load_recovery(&dest).unwrap();
        let recovered = TransferState::open_recovery_with_ignored_mtime(&dest, &disk, true).unwrap();
        assert_eq!(recovered.bytes, 5);
        drop(recovered);
        fs::write(&part, b"jello").unwrap();
        let disk = load_recovery(&dest).unwrap();
        assert!(TransferState::open_recovery_with_ignored_mtime(&dest, &disk, true).is_err());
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
                part_path: part_path(&dest),
                server_modified: None,
            };
            let encoded = encode_descriptor(&descriptor, &dest).unwrap();
            let decoded = decode_descriptor(&encoded, &dest).unwrap();
            assert_eq!(decoded.segments.len(), count);
            assert_eq!(decoded.segments.last().unwrap().1, total - 1);
        }
        fs::remove_dir(dest.parent().unwrap()).unwrap();
    }
    #[test]
    fn partial_stays_in_chosen_temp_during_download() {
        let dest = destination("live-temporary");
        let temporary = destination("live-chosen-temp").parent().unwrap().to_path_buf();
        let temporary_part = temporary_part_path(&dest, &temporary);
        let destination_part = part_path(&dest);
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/file.bin", listener.local_addr().unwrap());
        let (release_tx, release_rx) = std::sync::mpsc::channel();
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream.set_read_timeout(Some(std::time::Duration::from_secs(5))).unwrap();
            let mut request = Vec::new();
            let mut byte = [0u8; 1];
            while stream.read_exact(&mut byte).is_ok() {
                request.push(byte[0]);
                if request.ends_with(b"\r\n\r\n") { break; }
                assert!(request.len() < 32_768);
            }
            // Hold the response open after the first bytes until the live partial is checked.
            write!(stream, "HTTP/1.1 200 OK\r\nContent-Length: 131072\r\nConnection: close\r\n\r\n").unwrap();
            stream.write_all(&[b'x'; 65536]).unwrap();
            stream.flush().unwrap();
            release_rx.recv_timeout(std::time::Duration::from_secs(15)).unwrap();
            stream.write_all(&[b'y'; 65536]).unwrap();
        });
        let mut state = TransferState::new_in_temporary_directory(&dest, &temporary).unwrap();
        let mut observed = false;
        let outcome = run_transfer_auto_into_with_connections(
            &url, &mut state, Arc::new(TransferControl::new()), 1,
            |bytes, total, _, _| {
                if bytes > 0 && !observed {
                    assert_eq!(total, Some(131072));
                    assert!(bytes < 131072);
                    assert_eq!(temporary_part.parent(), Some(temporary.as_path()));
                    assert_eq!(temporary_part.extension().and_then(|s| s.to_str()), Some("part"));
                    assert_eq!(fs::metadata(&temporary_part).unwrap().len(), bytes);
                    assert!(!destination_part.exists());
                    assert!(!dest.exists());
                    assert!(!fs::read_dir(dest.parent().unwrap()).unwrap().any(|entry| entry.unwrap().path().extension().and_then(|s| s.to_str()) == Some("part")));
                    observed = true;
                    release_tx.send(()).unwrap();
                }
            },
        ).unwrap();
        assert!(observed, "no in-progress partial was observed");
        assert_eq!(outcome, TransferOutcome::Completed);
        server.join().unwrap();
        assert_eq!(fs::read(&dest).unwrap(), [vec![b'x'; 65536], vec![b'y'; 65536]].concat());
        assert!(!temporary_part.exists());
        assert!(!destination_part.exists());
        fs::remove_dir(&temporary).unwrap();
        cleanup(&dest);
    }
}

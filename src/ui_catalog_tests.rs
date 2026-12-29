#[cfg(test)]
mod persistence_catalog_tests {
    use super::*;
    use std::io::{Read, Seek, SeekFrom, Write};
    use std::net::TcpListener;
    use std::thread;
    fn test_dir(label: &str) -> PathBuf {
        let id = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("flowdm-item05-{label}-{}-{id}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        dir
    }
    fn http_record(destination: &Path, status: Status) -> Download {
        let mut d = Download::demo();
        d.id = 7001;
        d.real = true;
        d.status = status;
        d.name = "resume.bin".into();
        d.url = "http://127.0.0.1/resume.bin".into();
        d.destination = destination.to_string_lossy().into_owned();
        d.parts = [0; 32];
        d.segment_lengths = [0; 32];
        d
    }

    fn make_recovery(
        destination: &Path,
        url: &str,
        body: &[u8],
        segments: &[(u64, u64, u64)],
    ) {
        let part = crate::transport::part_path_public(destination);
        let mut file = std::fs::File::create(&part).unwrap();
        if segments.len() == 1 {
            file.write_all(&body[..segments[0].2 as usize]).unwrap();
        } else {
            file.set_len(body.len() as u64).unwrap();
            for &(start, _, received) in segments {
                if received > 0 {
                    file.seek(SeekFrom::Start(start)).unwrap();
                    file.write_all(&body[start as usize..(start + received) as usize]).unwrap();
                }
            }
        }
        file.sync_all().unwrap();
        let part_size = file.metadata().unwrap().len();
        let part_last_write = file.metadata().unwrap().modified().unwrap()
            .duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos().min(u64::MAX as u128) as u64;
        let mut fingerprint = ring::digest::Context::new(&ring::digest::SHA256);
        for &(start, _, received) in segments {
            if received > 0 {
                fingerprint.update(&start.to_le_bytes());
                fingerprint.update(&received.to_le_bytes());
                fingerprint.update(&body[start as usize..(start + received) as usize]);
            }
        }
        let bytes = segments.iter().map(|segment| segment.2).sum();
        let descriptor = crate::transport::RecoveryDescriptor {
            url: url.into(),
            total: Some(body.len() as u64),
            validator: Some("\"item05-v1\"".into()),
            segments: segments.to_vec(),
            bytes,
            part_size,
            part_last_write,
            fingerprint: fingerprint.finish().as_ref().try_into().unwrap(),
            part_path: crate::transport::part_path_public(destination),
            server_modified: None,
        };
        crate::transport::save_recovery(destination, &descriptor).unwrap();
    }

    #[test]
    fn pending_renewed_address_reopens_partial_in_custom_temporary_folder() {
        let dir = test_dir("renewed-link");
        let temp = dir.join("temporary");
        std::fs::create_dir(&temp).unwrap();
        let destination = dir.join("resume.bin");
        let old = "https://example.test/file.bin?expired";
        let new = "https://example.test/file.bin?fresh";
        make_recovery(&destination, old, b"helloworld", &[(0, 9, 5)]);
        let mut descriptor = crate::transport::load_recovery(&destination).unwrap();
        let custom_part = temp.join("resume.bin.part");
        std::fs::rename(&descriptor.part_path, &custom_part).unwrap();
        descriptor.part_path = custom_part.clone();
        crate::transport::save_recovery(&destination, &descriptor).unwrap();
        let mut record = http_record(&destination, Status::Paused);
        record.url = new.into();
        record.parts[0] = 5;
        record.total = 10;
        record.total_known = true;
        let (restored, state) = restore_download_record(record.clone(), 28);
        assert_eq!(restored.status, Status::Paused);
        assert_eq!(restored.downloaded(), 5);
        let mut state = state.expect("custom partial must be restored");
        assert_eq!(state.snapshot_for_recovery(new).unwrap().unwrap().url, old);
        drop(state);
        record.url = "https://example.test/another.bin?fresh".into();
        let (refused, state) = restore_download_record(record, 28);
        assert_eq!(refused.status, Status::Error);
        assert!(state.is_none());
        assert_eq!(std::fs::read(custom_part).unwrap(), b"hello");
        std::fs::remove_dir_all(dir).unwrap();
    }

    fn serve_resume_ranges(body: Vec<u8>, requests: usize) -> (String, thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/resume.bin", listener.local_addr().unwrap());
        let server = thread::spawn(move || {
            let mut workers = Vec::new();
            for _ in 0..requests {
                let (mut stream, _) = listener.accept().unwrap();
                let body = body.clone();
                workers.push(thread::spawn(move || {
                    stream.set_read_timeout(Some(std::time::Duration::from_secs(5))).unwrap();
                    let mut request = Vec::new();
                    let mut byte = [0u8; 1];
                    while !request.ends_with(b"\r\n\r\n") {
                        stream.read_exact(&mut byte).unwrap();
                        request.push(byte[0]);
                    }
                    let request = String::from_utf8(request).unwrap();
                    assert!(request.contains("If-Range: \"item05-v1\""));
                    let range = request.lines().find_map(|line| {
                        line.to_ascii_lowercase().strip_prefix("range: bytes=").map(str::to_owned)
                    }).unwrap();
                    let (start, end) = range.split_once('-').unwrap();
                    let start = start.parse::<usize>().unwrap();
                    let end = if end.is_empty() { body.len() - 1 } else { end.parse::<usize>().unwrap() };
                    let length = end - start + 1;
                    let headers = format!(
                        "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {start}-{end}/{}\r\nContent-Length: {length}\r\nETag: \"item05-v1\"\r\nConnection: close\r\n\r\n",
                        body.len()
                    );
                    stream.write_all(headers.as_bytes()).unwrap();
                    stream.write_all(&body[start..=end]).unwrap();
                }));
            }
            for worker in workers { worker.join().unwrap(); }
        });
        (url, server)
    }

    #[test]
    fn empty_partial_without_descriptor_restores_as_paused() {
        let dir = test_dir("empty-part");
        let destination = dir.join("resume.bin");
        let record = http_record(&destination, Status::Paused);
        drop(crate::transport::TransferState::new(&destination).unwrap());
        write_catalog_file(&dir, &[record]).unwrap();

        let mut records = read_catalog_file(&dir).unwrap();
        let (restored, state) = restore_download_record(records.remove(0), 0);

        assert_eq!(restored.status, Status::Paused, "{}", restored.error);
        assert_eq!(state.as_ref().unwrap().bytes, 0);
        assert!(crate::transport::part_path_public(&destination).is_file());
        assert!(!destination.exists());
        drop(state);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn catalog_stream_restore_resumes_to_exact_bytes() {
        let dir = test_dir("stream-reopen");
        let destination = dir.join("resume.bin");
        let body: Vec<u8> = (0u64..131_071).map(|n| (n.wrapping_mul(37) % 251) as u8).collect();
        let (resume_url, server) = serve_resume_ranges(body.clone(), 1);
        let url = resume_url.as_str();
        let received = 12_345u64;
        make_recovery(&destination, url, &body, &[(0, body.len() as u64 - 1, received)]);
        let mut record = http_record(&destination, Status::Running);
        record.url = url.into();
        record.total = body.len() as u64;
        record.total_known = true;
        record.connections = 1;
        record.category = 3;
        record.limit = Some(64 * 1024);
        record.parts[0] = received;
        record.segment_lengths[0] = body.len() as u64;
        write_catalog_file(&dir, &[record]).unwrap();

        let mut records = read_catalog_file(&dir).unwrap();
        assert_eq!(records[0].status, Status::Paused);
        let (restored, state) = restore_download_record(records.remove(0), 0);
        let mut state = state.unwrap_or_else(|| panic!("persisted partial should reopen: {}", restored.error));
        assert_eq!(restored.status, Status::Paused);
        assert_eq!(restored.downloaded(), received);
        assert_eq!(restored.connections, 1);
        assert_eq!(restored.category, 3);
        assert_eq!(restored.limit, Some(64 * 1024));
        assert_eq!(state.bytes, received);

        let outcome = crate::transport::run_transfer_auto_into_with_connections(
            &resume_url, &mut state, std::sync::Arc::new(crate::transport::TransferControl::new()), 1,
            |_, _, _, _| {},
        ).unwrap();
        server.join().unwrap();
        assert_eq!(outcome, crate::transport::TransferOutcome::Completed);
        assert_eq!(std::fs::read(&destination).unwrap(), body);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn catalog_32_segment_restore_resumes_complete_and_partial_ranges_exactly() {
        let dir = test_dir("segments32-reopen");
        let destination = dir.join("resume.bin");
        let segment_size = 4096u64;
        let body: Vec<u8> = (0u64..(segment_size * 32)).map(|n| (n.wrapping_mul(53) % 251) as u8).collect();
        let (resume_url, server) = serve_resume_ranges(body.clone(), 31);
        let url = resume_url.as_str();
        let segments: Vec<_> = (0..32u64).map(|index| {
            let start = index * segment_size;
            let received = match index { 0 => segment_size, 1 => 1024, _ => 0 };
            (start, start + segment_size - 1, received)
        }).collect();
        make_recovery(&destination, url, &body, &segments);
        let mut record = http_record(&destination, Status::Running);
        record.url = url.into();
        record.total = body.len() as u64;
        record.total_known = true;
        record.connections = 32;
        record.category = 4;
        record.limit = Some(96 * 1024);
        for (index, (_, _, received)) in segments.iter().enumerate() {
            record.parts[index] = *received;
            record.segment_lengths[index] = segment_size;
        }
        write_catalog_file(&dir, &[record]).unwrap();

        let mut records = read_catalog_file(&dir).unwrap();
        let (restored, state) = restore_download_record(records.remove(0), 0);
        let mut state = state.expect("32-range partial should reopen");
        let (received, lengths) = state.segment_snapshot();
        assert_eq!(restored.status, Status::Paused);
        assert_eq!(restored.connections, 32);
        assert_eq!(restored.category, 4);
        assert_eq!(restored.limit, Some(96 * 1024));
        assert_eq!(received[0], segment_size);
        assert_eq!(received[1], 1024);
        assert!(received[2..].iter().all(|&n| n == 0));
        assert!(lengths[..32].iter().all(|&n| n == segment_size));

        let outcome = crate::transport::run_transfer_auto_into_with_connections(
            &resume_url, &mut state, std::sync::Arc::new(crate::transport::TransferControl::new()), 32,
            |_, _, _, _| {},
        ).unwrap();
        server.join().unwrap();
        assert_eq!(outcome, crate::transport::TransferOutcome::Completed);
        assert_eq!(std::fs::read(&destination).unwrap(), body);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn legacy_catalog_with_twenty_segments_and_descriptor_resumes_exactly() {
        let dir = test_dir("legacy20-reopen");
        let destination = dir.join("resume.bin");
        let segment_size = 4096u64;
        let body: Vec<u8> = (0u64..(segment_size * 20)).map(|n| (n.wrapping_mul(71) % 251) as u8).collect();
        let (resume_url, server) = serve_resume_ranges(body.clone(), 19);
        let url = resume_url.as_str();
        let segments: Vec<_> = (0..20u64).map(|index| {
            let start = index * segment_size;
            let received = match index { 0 => segment_size, 1 => 777, _ => 0 };
            (start, start + segment_size - 1, received)
        }).collect();
        make_recovery(&destination, url, &body, &segments);
        let mut record = http_record(&destination, Status::Running);
        record.url = url.into();
        record.total = body.len() as u64;
        record.total_known = true;
        record.connections = 16;
        record.category = 2;
        record.limit = Some(32 * 1024);
        for (index, (_, _, received)) in segments.iter().enumerate() {
            record.parts[index] = *received;
            record.segment_lengths[index] = segment_size;
        }
        let legacy = legacy_catalog(&write_catalog(&[record]).unwrap(), 6, 20, 20);
        std::fs::write(catalog_path(&dir), legacy).unwrap();

        let mut records = read_catalog_file(&dir).unwrap();
        let (restored, state) = restore_download_record(records.remove(0), 0);
        let mut state = state.unwrap_or_else(|| panic!("legacy record did not reopen: {}", restored.error));
        assert_eq!(restored.status, Status::Paused);
        assert_eq!(restored.connections, 16);
        assert_eq!(restored.category, 2);
        assert_eq!(restored.limit, Some(32 * 1024));
        let (received, _) = state.segment_snapshot();
        assert_eq!(received[0], segment_size);
        assert_eq!(received[1], 777);
        assert!(received[2..].iter().all(|&value| value == 0));
        let outcome = crate::transport::run_transfer_auto_into_with_connections(
            &resume_url, &mut state, std::sync::Arc::new(crate::transport::TransferControl::new()), 16,
            |_, _, _, _| {},
        ).unwrap();
        server.join().unwrap();
        assert_eq!(outcome, crate::transport::TransferOutcome::Completed);
        assert_eq!(std::fs::read(&destination).unwrap(), body);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn missing_or_corrupt_recovery_files_preserve_partial_and_catalog() {
        // Catalog says bytes were received but the .part is absent.
        let missing_part_dir = test_dir("missing-part");
        let missing_part_dest = missing_part_dir.join("resume.bin");
        let mut missing_part = http_record(&missing_part_dest, Status::Paused);
        missing_part.parts[0] = 5;
        missing_part.segment_lengths[0] = 10;
        write_catalog_file(&missing_part_dir, &[missing_part]).unwrap();
        let mut records = read_catalog_file(&missing_part_dir).unwrap();
        let (restored, state) = restore_download_record(records.remove(0), 0);
        assert_eq!(restored.status, Status::Error);
        assert!(state.is_none());
        assert!(!missing_part_dest.exists());

        // The zero-byte fallback must not adopt a non-empty unverified .part.
        let unexpected_part_dir = test_dir("unexpected-nonempty-part");
        let unexpected_part_dest = unexpected_part_dir.join("resume.bin");
        let unexpected_part_path = crate::transport::part_path_public(&unexpected_part_dest);
        std::fs::write(&unexpected_part_path, b"unverified").unwrap();
        write_catalog_file(&unexpected_part_dir, &[http_record(&unexpected_part_dest, Status::Paused)]).unwrap();
        let mut records = read_catalog_file(&unexpected_part_dir).unwrap();
        let (restored, state) = restore_download_record(records.remove(0), 0);
        assert_eq!(restored.status, Status::Error);
        assert!(state.is_none());
        assert_eq!(std::fs::read(&unexpected_part_path).unwrap(), b"unverified");

        // A non-empty partial without a descriptor is kept and refused.
        let missing_descriptor_dir = test_dir("missing-descriptor");
        let missing_descriptor_dest = missing_descriptor_dir.join("resume.bin");
        let missing_descriptor_part = crate::transport::part_path_public(&missing_descriptor_dest);
        std::fs::write(&missing_descriptor_part, b"hello").unwrap();
        let mut missing_descriptor = http_record(&missing_descriptor_dest, Status::Paused);
        missing_descriptor.parts[0] = 5;
        missing_descriptor.segment_lengths[0] = 10;
        write_catalog_file(&missing_descriptor_dir, &[missing_descriptor]).unwrap();
        let mut records = read_catalog_file(&missing_descriptor_dir).unwrap();
        let (restored, state) = restore_download_record(records.remove(0), 0);
        assert_eq!(restored.status, Status::Error);
        assert!(state.is_none());
        assert_eq!(std::fs::read(&missing_descriptor_part).unwrap(), b"hello");

        // A corrupt descriptor and an existing final file are not overwritten.
        let corrupt_descriptor_dir = test_dir("corrupt-descriptor");
        let corrupt_descriptor_dest = corrupt_descriptor_dir.join("resume.bin");
        let body = b"hello world";
        make_recovery(&corrupt_descriptor_dest, "http://127.0.0.1/resume.bin", body,
            &[(0, body.len() as u64 - 1, 5)]);
        let corrupt_part = crate::transport::part_path_public(&corrupt_descriptor_dest);
        let corrupt_descriptor = crate::transport::resume_path(&corrupt_descriptor_dest);
        std::fs::write(&corrupt_descriptor, b"damaged").unwrap();
        std::fs::write(&corrupt_descriptor_dest, b"existing final").unwrap();
        let mut corrupt_record = http_record(&corrupt_descriptor_dest, Status::Paused);
        corrupt_record.parts[0] = 5;
        corrupt_record.segment_lengths[0] = body.len() as u64;
        write_catalog_file(&corrupt_descriptor_dir, &[corrupt_record]).unwrap();
        let mut records = read_catalog_file(&corrupt_descriptor_dir).unwrap();
        let (restored, state) = restore_download_record(records.remove(0), 0);
        assert_eq!(restored.status, Status::Error);
        assert!(state.is_none());
        assert!(corrupt_part.is_file());
        assert_eq!(std::fs::read(&corrupt_descriptor_dest).unwrap(), b"existing final");

        // Missing catalog leaves an orphan partial untouched; corrupt catalog is not rewritten.
        let orphan_dir = test_dir("orphan");
        let orphan_dest = orphan_dir.join("resume.bin");
        let orphan_part = crate::transport::part_path_public(&orphan_dest);
        std::fs::write(&orphan_part, b"orphan").unwrap();
        assert_eq!(read_catalog_file(&orphan_dir).err().unwrap().kind(), io::ErrorKind::NotFound);
        assert_eq!(std::fs::read(&orphan_part).unwrap(), b"orphan");
        let catalog_dir = test_dir("corrupt-catalog");
        let catalog_dest = catalog_dir.join("resume.bin");
        let record = http_record(&catalog_dest, Status::Queued);
        write_catalog_file(&catalog_dir, &[record]).unwrap();
        let catalog = catalog_path(&catalog_dir);
        let mut damaged = std::fs::read(&catalog).unwrap();
        damaged[20] ^= 1;
        std::fs::write(&catalog, &damaged).unwrap();
        assert!(read_catalog_file(&catalog_dir).is_err());
        assert_eq!(std::fs::read(catalog).unwrap(), damaged);

        for dir in [missing_part_dir, unexpected_part_dir, missing_descriptor_dir, corrupt_descriptor_dir, orphan_dir, catalog_dir] {
            std::fs::remove_dir_all(dir).unwrap();
        }
    }

    #[test]
    fn completed_cancelled_and_error_records_restore_safely() {
        let dir = test_dir("states");
        let queued_dest = dir.join("queued.bin");
        let (queued, state) = restore_download_record(http_record(&queued_dest, Status::Queued), 0);
        assert_eq!(queued.status, Status::Queued);
        assert!(state.is_none());
        let complete_dest = dir.join("complete.bin");
        std::fs::write(&complete_dest, b"done").unwrap();
        let (complete, state) = restore_download_record(http_record(&complete_dest, Status::Complete), 0);
        assert_eq!(complete.status, Status::Complete);
        assert!(state.is_none());
        assert_eq!(
            crate::ui::list_progress_value(&complete, 28).as_deref(),
            Some("Completo")
        );
        let missing_complete_dest = dir.join("missing-complete.bin");
        let (missing_complete, _) = restore_download_record(http_record(&missing_complete_dest, Status::Complete), 0);
        assert_eq!(missing_complete.status, Status::Complete);
        let cancelled_dest = dir.join("cancelled.bin");
        let (cancelled, state) = restore_download_record(http_record(&cancelled_dest, Status::Cancelled), 0);
        assert_eq!(cancelled.status, Status::Cancelled);
        assert!(state.is_none());
        assert!(!crate::transport::part_path_public(&cancelled_dest).exists());

        let error_dest = dir.join("error.bin");
        let body = b"error with recoverable partial";
        let error_url = "http://127.0.0.1/error.bin";
        make_recovery(&error_dest, error_url, body, &[(0, body.len() as u64 - 1, 9)]);
        let mut error_record = http_record(&error_dest, Status::Error);
        error_record.url = error_url.into();
        error_record.parts[0] = 9;
        error_record.segment_lengths[0] = body.len() as u64;
        let (restored_error, state) = restore_download_record(error_record, 0);
        assert_eq!(restored_error.status, Status::Paused);
        assert_eq!(state.unwrap().bytes, 9);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn completed_download_stays_complete_after_final_file_is_deleted_and_app_reopens() {
        let dir = test_dir("deleted-completed-file");
        let destination = dir.join("already-complete.bin");
        std::fs::write(&destination, b"download finished").unwrap();
        let mut record = http_record(&destination, Status::Complete);
        record.total = 17;
        record.total_known = true;
        record.parts[0] = 17;
        write_catalog_file(&dir, &[record]).unwrap();

        // The file is removed after a successful download, before the next launch.
        std::fs::remove_file(&destination).unwrap();
        let record = read_catalog_file(&dir).unwrap().remove(0);
        let (restored, state) = restore_download_record(record, 0);

        assert_eq!(restored.status, Status::Complete);
        assert!(state.is_none());
        assert_eq!(
            crate::ui::list_progress_value(&restored, 28).as_deref(),
            Some("Arquivo excluído")
        );
        assert!(!restored.destination.is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn legacy_missing_completed_file_error_is_migrated_to_complete_on_reopen() {
        let dir = test_dir("legacy-deleted-completed-file");
        let destination = dir.join("already-complete.bin");
        let mut record = http_record(&destination, Status::Error);
        record.total = 100;
        record.total_known = true;
        record.parts[0] = 100;
        record.error = "O arquivo concluído não foi encontrado no destino salvo; pode ter sido apagado ou movido.".into();

        let (restored, state) = restore_download_record(record, 0);

        assert_eq!(restored.status, Status::Complete);
        assert!(state.is_none());
        assert_eq!(
            crate::ui::list_progress_value(&restored, 28).as_deref(),
            Some("Arquivo excluído")
        );

        let mut partial = http_record(&destination, Status::Error);
        partial.total = 100;
        partial.total_known = true;
        partial.parts[0] = 50;
        partial.error = "Arquivo parcial anterior não encontrado; nenhum dado foi sobrescrito.".into();
        let (partial, _) = restore_download_record(partial, 0);
        assert_eq!(partial.status, Status::Error);
        assert_eq!(
            crate::ui::list_progress_value(&partial, 28).as_deref(),
            Some("50,00%")
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn legacy_completed_error_after_missing_partial_restart_is_migrated_on_reopen() {
        let dir = test_dir("legacy-missing-partial-after-complete");
        let destination = dir.join("already-complete.bin");
        let mut record = http_record(&destination, Status::Error);
        record.total = 100;
        record.total_known = true;
        record.parts[0] = 100;
        // This is the catalog state produced by the older recovery path after
        // it had already replaced the original completed-file error message.
        record.error = "Arquivo parcial anterior não encontrado; nenhum dado foi sobrescrito.".into();
        write_catalog_file(&dir, &[record]).unwrap();

        let persisted = read_catalog_file(&dir).unwrap().remove(0);
        let (restored, state) = restore_download_record(persisted, 0);

        assert_eq!(restored.status, Status::Complete);
        assert!(state.is_none());
        assert_eq!(
            crate::ui::list_progress_value(&restored, 28).as_deref(),
            Some("Arquivo excluído")
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    fn legacy_catalog(bytes: &[u8], version: u32, slots: usize, connections: u8) -> Vec<u8> {
        let mut body = bytes[..bytes.len() - 32].to_vec();
        const ARRAY_OFFSET: usize = 46;
        body.drain(ARRAY_OFFSET + 32 * 8 + slots * 8..ARRAY_OFFSET + 32 * 8 * 2);
        body.drain(ARRAY_OFFSET + slots * 8..ARRAY_OFFSET + 32 * 8);
        body[8..12].copy_from_slice(&version.to_le_bytes());
        if version >= 2 {
            body[36] = connections;
        } else {
            body.remove(36);
        }
        let mut legacy = CatalogReader {
            contents: &body,
            offset: ARRAY_OFFSET + slots * 8 * 2 - usize::from(version == 1),
        };
        for _ in 0..5 { legacy.string().unwrap(); }
        if version >= 4 {
            legacy.string().unwrap();
            legacy.string().unwrap();
            legacy.u64().unwrap();
            legacy.u64().unwrap();
        }
        if version >= 5 { legacy.u64().unwrap(); }
        if version >= 6 {
            legacy.string().unwrap();
            legacy.string().unwrap();
        }
        body.truncate(legacy.offset);
        let digest = ring::digest::digest(&ring::digest::SHA256, &body);
        body.extend_from_slice(digest.as_ref());
        body
    }
    #[test]
    fn catalog_v1_migrates_to_default_eight_connections() {
        let mut d=Download::demo();
        d.real=true;
        d.id=21;
        d.name="arquivo.bin".into();
        d.destination=std::env::temp_dir().join("fluxodm-v1-migration-test.bin").to_string_lossy().into();
        d.url="https://example.org/arquivo.bin".into();
        d.connections=2;
        let bytes=write_catalog(&[d]).unwrap();
        let body = legacy_catalog(&bytes, 1, 8, 8);
        let original=read_catalog(&body).unwrap();
        assert_eq!(original.len(),1);
        assert_eq!(original[0].connections,8);
        assert_eq!(original[0].id,21);
        let new=write_catalog(&original).unwrap();
        assert_eq!(read_catalog(&new).unwrap()[0].connections,8);
    }
    #[test]
    fn catalog_v2_migrates_eight_slots_into_thirty_two_without_losing_progress() {
        let mut task = Download::demo();
        task.real = true;
        task.id = 301;
        task.name = "legacy.bin".into();
        task.destination = std::env::temp_dir().join("fluxodm-v2-migration-test.bin").to_string_lossy().into_owned();
        task.url = "https://example.org/legacy.bin".into();
        task.connections = 4;
        task.parts = [0; 32];
        task.segment_lengths = [0; 32];
        task.parts[7] = 123;
        task.segment_lengths[7] = 456;
        let bytes = write_catalog(&[task]).unwrap();
        let body = legacy_catalog(&bytes, 2, 8, 4);
        let recovered = read_catalog(&body).unwrap();
        assert_eq!(recovered.len(), 1);
        assert_eq!(recovered[0].connections, 4);
        assert_eq!(recovered[0].parts[7], 123);
        assert_eq!(recovered[0].segment_lengths[7], 456);
        assert!(recovered[0].parts[8..].iter().all(|&n| n == 0));
        let migrated = write_catalog(&recovered).unwrap();
        assert_eq!(read_catalog(&migrated).unwrap()[0].parts[7], 123);
    }
    #[test]
    fn catalog_v7_roundtrips_thirty_two_physical_segments() {
        let mut task = Download::demo();
        task.real = true;
        task.id = 302;
        task.name = "thirty-two.bin".into();
        task.destination = std::env::temp_dir().join("fluxodm-v7-thirty-two.bin").to_string_lossy().into_owned();
        task.url = "https://example.org/thirty-two.bin".into();
        task.connections = 32;
        task.parts = std::array::from_fn(|i| i as u64 * 1024);
        task.segment_lengths = [65536; 32];
        let bytes = write_catalog(&[task]).unwrap();
        let recovered = read_catalog(&bytes).unwrap();
        assert_eq!(recovered[0].connections, 32);
        assert_eq!(recovered[0].parts[31], 31 * 1024);
        assert_eq!(recovered[0].segment_lengths[31], 65536);
    }
    #[test]
    fn catalogs_v1_through_v6_load_and_normalize_legacy_connection_counts() {
        let mut task = Download::demo();
        task.real = true;
        task.id = 303;
        task.name = "legacy-versions.bin".into();
        task.destination = std::env::temp_dir().join("fluxodm-legacy-versions.bin").to_string_lossy().into_owned();
        task.url = "https://example.org/legacy-versions.bin".into();
        task.connections = 16;
        task.parts = [0; 32];
        task.segment_lengths = [0; 32];
        task.parts[7] = 123;
        task.segment_lengths[7] = 456;
        let current = write_catalog(&[task]).unwrap();
        for version in 1..=6 {
            let slots = if version >= 3 { 20 } else { 8 };
            let legacy = legacy_catalog(&current, version, slots, 20);
            let loaded = read_catalog(&legacy).unwrap();
            assert_eq!(loaded[0].connections, if version == 1 { 8 } else { 16 }, "catalog v{version}");
            assert_eq!(loaded[0].parts[7], 123, "catalog v{version}");
            assert_eq!(loaded[0].segment_lengths[7], 456, "catalog v{version}");
            assert!(loaded[0].parts[slots..].iter().all(|&value| value == 0));
        }
    }
    #[test]
    fn catalog_roundtrip_and_corruption_rejected() {
        let mut d = Download::demo();
        d.real = true;
        d.id = 7;
        d.name = "arquivo.bin".into();
        d.url = "https://example.com/arquivo.bin".into();
        d.destination = std::env::temp_dir()
            .join("fluxodm-catalog-test.bin")
            .to_string_lossy()
            .into_owned();
        d.status = Status::Paused;
        d.parts = { let mut slots = [0u64; 32]; slots[0] = 100; slots };
        d.segment_lengths = { let mut slots = [0u64; 32]; slots[0] = 200; slots };
        d.last_rate = 12_345;
        d.last_remaining = 67;
        let bytes = write_catalog(&[d]).unwrap();
        let decoded = read_catalog(&bytes).unwrap();
        assert_eq!(decoded.len(), 1);
        assert_eq!(decoded[0].id, 7);
        assert_eq!(decoded[0].parts[0], 100);
        assert_eq!(decoded[0].status, Status::Paused);
        assert_eq!(decoded[0].last_rate, 0);
        assert_eq!(decoded[0].last_remaining, 0);
        let mut tampered = bytes;
        tampered[35] ^= 1;
        assert!(read_catalog(&tampered).is_err());
    }
    #[test]
    fn catalog_survives_disk_replacement_without_losing_entries() {
        let id = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("fluxodm-catalog-v005-{}-{id}", std::process::id()));
        let mut d = Download::demo();
        d.real = true;
        d.id = 99;
        d.name = "persistido.bin".into();
        d.url = "https://example.net/persistido.bin".into();
        d.destination = dir.join("persistido.bin").to_string_lossy().into_owned();
        d.status = Status::Queued;
        d.limit = Some(48 * 1024);
        write_catalog_file(&dir, &[d.clone()]).unwrap();
        let first = read_catalog_file(&dir).unwrap();
        assert_eq!(first.len(), 1);
        assert_eq!(first[0].status, Status::Queued);
        assert_eq!(first[0].limit, Some(48 * 1024));
        d.status = Status::Paused;
        d.total = 8;
        d.parts = { let mut slots = [0u64; 32]; slots[0] = 4; slots };
        write_catalog_file(&dir, &[d]).unwrap();
        let second = read_catalog_file(&dir).unwrap();
        assert_eq!(second.len(), 1);
        assert_eq!(second[0].parts[0], 4);
        assert_eq!(second[0].status, Status::Paused);
        assert_eq!(second[0].limit, Some(48 * 1024));
        assert!(!dir.join("downloads-v1.dat.new").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }
    #[test]
    fn active_downloads_restore_as_paused_not_auto_started() {
        let mut d = Download::demo();
        d.real = true;
        d.id = 13;
        d.url = "http://example.com/file".into();
        d.destination = std::env::temp_dir()
            .join("fluxodm-restart-test.bin")
            .to_string_lossy()
            .into_owned();
        d.status = Status::Running;
        assert_eq!(
            read_catalog(&write_catalog(&[d]).unwrap()).unwrap()[0].status,
            Status::Paused
        );
    }

    fn startup_plan(dir: &Path, id: u64) -> QueuePlan {
        let mut plan = QueuePlan::new(dir);
        plan.global_concurrency = 1;
        let queue = plan.get_mut(1).unwrap();
        queue.start_on_launch = true;
        queue.active = true;
        queue.concurrency = 1;
        plan.assign(id, 1);
        plan
    }

    #[test]
    fn legacy_pause_without_reason_preserves_partial_and_never_auto_resumes() {
        let dir = test_dir("legacy-pause-reason");
        let path = dir.join("legacy.bin");
        let mut record = http_record(&path, Status::Paused);
        record.pause_reason = PauseReason::Shutdown;
        let body = b"legacy partial preserved";
        make_recovery(&path, &record.url, body, &[(0, body.len() as u64 - 1, 9)]);
        record.parts[0] = 9;
        record.segment_lengths[0] = body.len() as u64;
        let bytes = legacy_catalog(&write_catalog(&[record.clone()]).unwrap(), 7, 32, record.connections);
        let (restored, state) = restore_download_record(read_catalog(&bytes).unwrap().remove(0), 0);
        assert_eq!(restored.pause_reason, PauseReason::Manual);
        assert_eq!(state.as_ref().unwrap().bytes, 9);
        let plan = startup_plan(&dir, record.id);
        let mut tasks = vec![restored];
        assert!(!plan.prepare_startup(&mut tasks, true));
        assert!(plan.dispatch_candidates(&tasks).is_empty());
        assert!(plan.slot_available(record.id, &tasks)); // Explicit start is still allowed.
        drop(state);
        assert_eq!(std::fs::read(crate::transport::part_path_public(&path)).unwrap(), body[..9]);
        assert!(crate::transport::resume_path(&path).exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn quota_pause_can_become_manual_and_survives_window_expiration_and_reopen() {
        use crate::volume_quota::{Clock, QuotaConfig, VolumeQuota};
        use std::sync::{Arc, atomic::{AtomicU64, Ordering}};
        struct FakeClock(AtomicU64);
        impl Clock for FakeClock {
            fn monotonic_ms(&self) -> u64 { self.0.load(Ordering::Acquire) }
            fn wall_ms(&self) -> i64 { 10_000_000 + self.monotonic_ms() as i64 }
        }
        let dir = test_dir("manual-quota-pause");
        let clock = Arc::new(FakeClock(0.into()));
        let quota = Arc::new(VolumeQuota::open_with_clock(&dir, clock.clone()));
        quota.configure(QuotaConfig { enabled: true, size_mb: 1, period_hours: 1, warn: false }).unwrap();
        quota.reserve(1_048_576).unwrap().unwrap().commit(1_048_576).unwrap();
        let path = dir.join("quota.bin");
        let mut record = http_record(&path, Status::Paused);
        let body = b"quota partial preserved";
        make_recovery(&path, &record.url, body, &[(0, body.len() as u64 - 1, 9)]);
        record.parts[0] = 9;
        record.segment_lengths[0] = body.len() as u64;
        record.pause_reason = PauseReason::Quota;
        quota.mark_paused(record.id, true).unwrap();
        write_catalog_file(&dir, &[record.clone()]).unwrap();
        let mut loaded = read_catalog_file(&dir).unwrap().remove(0);
        assert_eq!(loaded.pause_reason, PauseReason::Quota);
        assert!(!QueuePlan::auto_resume_allowed(&loaded, false));
        assert!(can_stop_download(&loaded));
        record_manual_pause(&mut loaded, &quota).unwrap();
        assert!(!can_stop_download(&loaded));
        write_catalog_file(&dir, &[loaded]).unwrap();
        drop(quota);
        clock.0.store(3_600_001, Ordering::Release);
        let reopened = VolumeQuota::open_with_clock(&dir, clock);
        assert!(!reopened.status().unwrap().full);
        assert!(reopened.paused_ids().is_empty());
        let (restored, state) = restore_download_record(read_catalog_file(&dir).unwrap().remove(0), 0);
        assert_eq!(restored.pause_reason, PauseReason::Manual);
        assert_eq!(state.as_ref().unwrap().bytes, 9);
        let plan = startup_plan(&dir, restored.id);
        let mut tasks = vec![restored];
        assert!(!plan.prepare_startup(&mut tasks, true));
        assert!(plan.dispatch_candidates(&tasks).is_empty());
        drop(state);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn shutdown_pause_restores_and_dispatches_only_with_opt_in_and_slot() {
        let dir = test_dir("shutdown-pause");
        let path = dir.join("shutdown.bin");
        let mut record = http_record(&path, Status::Paused);
        record.pause_reason = PauseReason::Shutdown;
        let body = b"shutdown partial preserved";
        make_recovery(&path, &record.url, body, &[(0, body.len() as u64 - 1, 9)]);
        record.parts[0] = 9;
        record.segment_lengths[0] = body.len() as u64;
        write_catalog_file(&dir, &[record.clone()]).unwrap();
        let (restored, state) = restore_download_record(read_catalog_file(&dir).unwrap().remove(0), 0);
        assert_eq!(restored.pause_reason, PauseReason::Shutdown);
        assert_eq!(state.as_ref().unwrap().bytes, 9);
        let mut plan = startup_plan(&dir, record.id);
        let mut tasks = vec![restored];
        plan.get_mut(1).unwrap().start_on_launch = false;
        assert!(!plan.prepare_startup(&mut tasks, true));
        plan.get_mut(1).unwrap().start_on_launch = true;
        assert!(plan.prepare_startup(&mut tasks, true));
        assert_eq!(plan.dispatch_candidates(&tasks), [record.id]);
        let mut running = http_record(&dir.join("running.bin"), Status::Running);
        running.id += 1;
        plan.assign(running.id, 1);
        tasks.push(running);
        assert!(plan.dispatch_candidates(&tasks).is_empty());
        drop(state);
        std::fs::remove_dir_all(dir).unwrap();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn example() -> Entry {
        Entry {
            id: 8,
            source: "C:\\test\\sample.torrent".into(),
            destination: PathBuf::from("C:\\downloads\\safe"),
            files: vec![0, 2],
            down: 0,
            up: 262144,
            status: "paused".into(),
            progress: 7,
            total: 100,
            started_at: String::new(),
            last_attempt_at: String::new(),
            last_rate: 0,
            last_remaining: 0,
            info_hash: String::new(),
            pause_reason: PauseReason::Manual,
            peers: crate::torrent::DEFAULT_PEER_LIMIT,
        }
    }
    #[test]
    fn roundtrip_checksum_and_duplicates() {
        let a = example();
        let data = encode(&[a.clone()]).unwrap();
        assert_eq!(decode(&data).unwrap(), vec![a.clone()]);
        let mut changed = data.clone();
        *changed.last_mut().unwrap() ^= 1;
        assert!(decode(&changed).is_err());
        assert!(decode(&data[..data.len() - 1]).is_err());
        assert!(encode(&[a.clone(), a]).is_err());
    }
    #[test]
    fn uppercase_magnet_scheme_is_valid_in_saved_registry() {
        let mut entry = example();
        entry.source = "MAGNET:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567".into();
        let encoded = encode(&[entry.clone()]).unwrap();
        assert_eq!(decode(&encoded).unwrap(), vec![entry]);
    }
    #[test]
    fn invalid_entries_are_rejected() {
        let mut a = example();
        a.source = "https://example.com".into();
        assert!(encode(&[a.clone()]).is_err());
        a = example();
        a.files = vec![0, 0];
        assert!(encode(&[a]).is_err());
        a = example();
        a.destination = PathBuf::from("relative");
        assert!(encode(&[a]).is_err());
        a = example();
        a.progress = 101;
        assert!(encode(&[a]).is_err());
    }
    #[test]
    fn persists_info_hash_and_reads_legacy_records() {
        let mut entry = example();
        entry.info_hash = "0123456789abcdef0123456789abcdef01234567".into();
        let encoded = encode(&[entry.clone()]).unwrap();
        assert_eq!(decode(&encoded).unwrap(), vec![entry.clone()]);

        let mut bad = entry.clone();
        bad.info_hash = "not-a-hash".into();
        assert!(encode(&[bad]).is_err());

        // Legacy 9-field and 13-field formats decode with empty info_hash.
        let legacy9 = serde_json::to_vec(&json!([{
            "id": 8,
            "source": "C:\\test\\sample.torrent",
            "destination": "C:\\downloads\\safe",
            "files": [0, 2],
            "down": 0,
            "up": 262144,
            "status": "paused",
            "progress": 7,
            "total": 100
        }]))
        .unwrap();
        let wrap = |body: &[u8]| {
            let hash = ring::digest::digest(&ring::digest::SHA256, body);
            let mut out = MAGIC.to_vec();
            out.extend_from_slice(&(body.len() as u32).to_le_bytes());
            out.extend_from_slice(hash.as_ref());
            out.extend_from_slice(body);
            out
        };
        assert_eq!(decode(&wrap(&legacy9)).unwrap()[0].info_hash, "");

        let legacy13 = serde_json::to_vec(&json!([{
            "id": 8,
            "source": "C:\\test\\sample.torrent",
            "destination": "C:\\downloads\\safe",
            "files": [0, 2],
            "down": 0,
            "up": 262144,
            "status": "paused",
            "progress": 7,
            "total": 100,
            "started_at": "2026-12-24",
            "last_attempt_at": "",
            "last_rate": 0,
            "last_remaining": 0
        }]))
        .unwrap();
        assert_eq!(decode(&wrap(&legacy13)).unwrap()[0].info_hash, "");

        let empty_hash_14 = serde_json::to_vec(&json!([{
            "id": 8,
            "source": "C:\\test\\sample.torrent",
            "destination": "C:\\downloads\\safe",
            "files": [0, 2],
            "down": 0,
            "up": 262144,
            "status": "paused",
            "progress": 7,
            "total": 100,
            "started_at": "",
            "last_attempt_at": "",
            "last_rate": 0,
            "last_remaining": 0,
            "info_hash": ""
        }]))
        .unwrap();
        assert!(decode(&wrap(&empty_hash_14)).is_err());

        let unknown_10 = serde_json::to_vec(&json!([{
            "id": 8,
            "source": "C:\\test\\sample.torrent",
            "destination": "C:\\downloads\\safe",
            "files": [0, 2],
            "down": 0,
            "up": 262144,
            "status": "paused",
            "progress": 7,
            "total": 100,
            "info_hash": "0123456789abcdef0123456789abcdef01234567"
        }]))
        .unwrap();
        assert!(decode(&wrap(&unknown_10)).is_err());
    }
    #[test]
    fn persists_pause_reason_and_reads_legacy_records_as_manual() {
        let mut entry = example();
        entry.pause_reason = PauseReason::Shutdown;
        let encoded = encode(&[entry.clone()]).unwrap();
        assert_eq!(decode(&encoded).unwrap(), vec![entry.clone()]);
        // With a known infohash both fields coexist (15 fields).
        entry.info_hash = "0123456789abcdef0123456789abcdef01234567".into();
        let encoded = encode(&[entry.clone()]).unwrap();
        assert_eq!(decode(&encoded).unwrap(), vec![entry]);
        // Manual pause keeps the legacy shape: no extra field is written.
        let manual = example();
        let encoded = encode(&[manual.clone()]).unwrap();
        assert_eq!(decode(&encoded).unwrap(), vec![manual]);
        assert_eq!(
            decode(&encoded).unwrap()[0].pause_reason,
            PauseReason::Manual
        );
    }
    #[test]
    fn persists_peer_limit_and_defaults_for_legacy_records() {
        // Default keeps the legacy shape and reads back as the default.
        let manual = example();
        let encoded = encode(&[manual.clone()]).unwrap();
        assert_eq!(decode(&encoded).unwrap(), vec![manual]);
        // A custom limit roundtrips, alone and with the other optional fields.
        let mut entry = example();
        entry.peers = 120;
        let encoded = encode(&[entry.clone()]).unwrap();
        assert_eq!(decode(&encoded).unwrap(), vec![entry.clone()]);
        entry.info_hash = "0123456789abcdef0123456789abcdef01234567".into();
        entry.pause_reason = PauseReason::Shutdown;
        let encoded = encode(&[entry.clone()]).unwrap();
        assert_eq!(decode(&encoded).unwrap(), vec![entry]);
        // Out-of-range limits are rejected on encode.
        let mut bad = example();
        bad.peers = 0;
        assert!(encode(&[bad.clone()]).is_err());
        bad.peers = crate::torrent::MAX_PEER_LIMIT + 1;
        assert!(encode(&[bad]).is_err());
    }
    #[test]
    fn unknown_json_fields_fail_closed() {
        let mut a = example();
        a.total = 0;
        let mut b = encode(&[a]).unwrap();
        let _ = b.pop();
        assert!(decode(&b).is_err());
    }
}

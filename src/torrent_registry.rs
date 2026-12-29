//! Durable torrent task index independent from HTTP catalog.
use crate::model::PauseReason;
use serde_json::{json, Value};
use std::{
    collections::HashSet,
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
};
const MAGIC: &[u8; 8] = b"FLUXTO09";
const MAX: usize = 2 * 1024 * 1024;
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub id: u64,
    pub source: String,
    pub destination: PathBuf,
    pub files: Vec<usize>,
    pub down: u32,
    pub up: u32,
    pub status: String,
    pub progress: u64,
    pub total: u64,
    pub started_at: String,
    pub last_attempt_at: String,
    pub last_rate: u64,
    pub last_remaining: u64,
    pub info_hash: String,
    /// Why the task is paused; Manual for legacy records. Queue stop and
    /// program shutdown record Shutdown so queues can auto-resume it,
    /// exactly like HTTP tasks. Persisted only when not Manual.
    pub pause_reason: PauseReason,
    /// Maximum connected peers for this torrent. Persisted only when it
    /// differs from the default, so default records keep the old format.
    pub peers: u32,
}
fn invalid(msg: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg)
}
fn validate(e: &Entry) -> io::Result<()> {
    if e.id == 0
        || e.source.is_empty()
        || e.source.len() > 8192
        || e.source.chars().any(char::is_control)
        || e.destination.to_string_lossy().len() > 32768
        || !e.destination.is_absolute()
        || e.destination.file_name().is_none()
        || e.files.len() > 10000
        || !["pending", "paused", "running", "complete", "error"].contains(&e.status.as_str())
        || e.total > 0 && e.progress > e.total
    {
        return Err(invalid("Registro de torrent invalido"));
    }
    if crate::torrent::is_magnet_source(&e.source) {
        if librqbit::Magnet::parse(&e.source)
            .ok()
            .and_then(|magnet| magnet.as_id20())
            .is_none()
        {
            return Err(invalid("Magnet invalido"));
        }
    } else if !Path::new(&e.source).is_absolute()
        || !Path::new(&e.source)
            .extension()
            .is_some_and(|x| x.eq_ignore_ascii_case("torrent"))
    {
        return Err(invalid("Origem torrent invalida"));
    }
    if e.files.iter().any(|&n| n >= 10000) {
        return Err(invalid("Indice de arquivo invalido"));
    }
    let mut unique = HashSet::new();
    if !e.files.iter().all(|n| unique.insert(*n)) {
        return Err(invalid("Arquivo repetido"));
    }
    if !crate::torrent::valid_peer_limit(e.peers) {
        return Err(invalid("Limite de peers invalido"));
    }
    if !e.info_hash.is_empty() && !crate::torrent::is_valid_info_hash(&e.info_hash) {
        return Err(invalid("Infohash invalido"));
    }
    Ok(())
}
pub fn encode(entries: &[Entry]) -> io::Result<Vec<u8>> {
    if entries.len() > 200 {
        return Err(invalid("Muitos torrents"));
    }
    let mut ids = HashSet::new();
    let mut destinations = HashSet::new();
    let mut values = Vec::new();
    for e in entries {
        validate(e)?;
        if !ids.insert(e.id) || !destinations.insert(e.destination.to_string_lossy().to_lowercase())
        {
            return Err(invalid("ID ou destino repetido"));
        }
        let mut value = json!({"id":e.id,"source":e.source,"destination":e.destination.to_string_lossy(),
     "files":e.files,"down":e.down,"up":e.up,"status":e.status,
     "progress":e.progress,"total":e.total});
        let non_manual_pause = e.pause_reason != PauseReason::Manual;
        if !e.started_at.is_empty()
            || !e.last_attempt_at.is_empty()
            || e.last_rate > 0
            || e.last_remaining > 0
            || !e.info_hash.is_empty()
            || non_manual_pause
        {
            value["started_at"] = json!(e.started_at);
            value["last_attempt_at"] = json!(e.last_attempt_at);
            value["last_rate"] = json!(e.last_rate);
            value["last_remaining"] = json!(e.last_remaining);
        }
        if !e.info_hash.is_empty() || non_manual_pause {
            value["info_hash"] = json!(e.info_hash.to_ascii_lowercase());
        }
        if e.peers != crate::torrent::DEFAULT_PEER_LIMIT {
            value["peers"] = json!(e.peers);
        }
        if non_manual_pause {
            value["pause_reason"] = json!(match e.pause_reason {
                PauseReason::Shutdown => "shutdown",
                PauseReason::Quota => "quota",
                PauseReason::Manual => unreachable!(),
            });
        }
        values.push(value);
    }
    let data = serde_json::to_vec(&values).map_err(io::Error::other)?;
    if data.len() > MAX - 48 {
        return Err(invalid("Historico grande demais"));
    }
    let hash = ring::digest::digest(&ring::digest::SHA256, &data);
    let mut out = MAGIC.to_vec();
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(hash.as_ref());
    out.extend_from_slice(&data);
    Ok(out)
}
pub fn decode(input: &[u8]) -> io::Result<Vec<Entry>> {
    if input.len() < 44 || input.len() > MAX || &input[..8] != MAGIC {
        return Err(invalid("Cabecalho de historico invalido"));
    }
    let len = u32::from_le_bytes(input[8..12].try_into().unwrap()) as usize;
    if len + 44 != input.len() {
        return Err(invalid("Tamanho de historico invalido"));
    }
    let body = &input[44..];
    let hash = ring::digest::digest(&ring::digest::SHA256, body);
    if &input[12..44] != hash.as_ref() {
        return Err(invalid("Checksum invalido"));
    }
    let v: Value = serde_json::from_slice(body)?;
    let list = v
        .as_array()
        .ok_or_else(|| invalid("Historico nao e lista"))?;
    if list.len() > 200 {
        return Err(invalid("Muitos torrents"));
    }
    let mut entries = Vec::new();
    for row in list {
        let map = row.as_object().ok_or_else(|| invalid("Linha invalida"))?;
        const KEYS: [&str; 16] = [
            "id",
            "source",
            "destination",
            "files",
            "down",
            "up",
            "status",
            "progress",
            "total",
            "started_at",
            "last_attempt_at",
            "last_rate",
            "last_remaining",
            "info_hash",
            "pause_reason",
            "peers",
        ];
        if map.keys().any(|key| !KEYS.contains(&key.as_str())) {
            return Err(invalid("Campos inesperados"));
        }
        // The extended block (timestamps/rates) is all-or-nothing, as encoded.
        let extended = [
            "started_at",
            "last_attempt_at",
            "last_rate",
            "last_remaining",
        ]
        .iter()
        .filter(|key| map.contains_key(**key))
        .count();
        if extended != 0 && extended != 4 {
            return Err(invalid("Campos inesperados"));
        }
        let extended = extended == 4;
        let str_field = |key: &str| -> io::Result<String> {
            map.get(key)
                .and_then(Value::as_str)
                .map(str::to_owned)
                .ok_or_else(|| invalid("Campo textual ausente"))
        };
        let number = |key: &str| -> io::Result<u64> {
            map.get(key)
                .and_then(Value::as_u64)
                .ok_or_else(|| invalid("Campo numerico ausente"))
        };
        let indices = map
            .get("files")
            .and_then(Value::as_array)
            .ok_or_else(|| invalid("Arquivos invalidos"))?;
        let mut files = Vec::new();
        for i in indices {
            files.push(
                usize::try_from(i.as_u64().ok_or_else(|| invalid("Indice invalido"))?)
                    .map_err(|_| invalid("Indice grande demais"))?,
            )
        }
        let down = u32::try_from(number("down")?).map_err(|_| invalid("Limite invalido"))?;
        let up = u32::try_from(number("up")?).map_err(|_| invalid("Limite invalido"))?;
        let row = Entry {
            id: number("id")?,
            source: str_field("source")?,
            destination: PathBuf::from(str_field("destination")?),
            files,
            down,
            up,
            status: str_field("status")?,
            progress: number("progress")?,
            total: number("total")?,
            started_at: if extended {
                str_field("started_at")?
            } else {
                String::new()
            },
            last_attempt_at: if extended {
                str_field("last_attempt_at")?
            } else {
                String::new()
            },
            last_rate: if extended { number("last_rate")? } else { 0 },
            last_remaining: if extended {
                number("last_remaining")?
            } else {
                0
            },
            info_hash: if map.contains_key("info_hash") {
                let hash = str_field("info_hash")?;
                // Empty only when another optional field forced the record
                // to carry it (pause reason); the consistency re-encode
                // below rejects any non-canonical combination.
                if hash.is_empty() && !map.contains_key("pause_reason") {
                    return Err(invalid("Infohash invalido"));
                }
                hash
            } else {
                String::new()
            },
            pause_reason: if map.contains_key("pause_reason") {
                match str_field("pause_reason")?.as_str() {
                    "shutdown" => PauseReason::Shutdown,
                    "quota" => PauseReason::Quota,
                    _ => return Err(invalid("Motivo de pausa invalido")),
                }
            } else {
                PauseReason::Manual
            },
            peers: if map.contains_key("peers") {
                u32::try_from(number("peers")?).map_err(|_| invalid("Limite de peers invalido"))?
            } else {
                crate::torrent::DEFAULT_PEER_LIMIT
            },
        };
        validate(&row)?;
        entries.push(row);
    }
    // Re-run uniqueness and consistency checks.
    if encode(&entries)?.len() != input.len() {
        return Err(invalid("Historico inconsistente"));
    }
    Ok(entries)
}
pub fn path(dir: &Path) -> PathBuf {
    dir.join("torrents-v1.dat")
}
pub fn read(dir: &Path) -> io::Result<Vec<Entry>> {
    let p = path(dir);
    if fs::metadata(&p)?.len() as usize > MAX {
        return Err(invalid("Historico muito grande"));
    }
    let file = fs::File::open(p)?;
    let mut bytes = Vec::new();
    file.take((MAX + 1) as u64).read_to_end(&mut bytes)?;
    decode(&bytes)
}
pub fn save(dir: &Path, entries: &[Entry]) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let data = encode(entries)?;
    let tmp = dir.join("torrents-v1.dat.new");
    let target = path(dir);
    {
        let mut f = fs::OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .open(&tmp)?;
        f.write_all(&data)?;
        f.sync_all()?
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        #[link(name = "kernel32")]
        extern "system" {
            fn MoveFileExW(from: *const u16, to: *const u16, flags: u32) -> i32;
        }
        let from: Vec<u16> = tmp.as_os_str().encode_wide().chain(Some(0)).collect();
        let to: Vec<u16> = target.as_os_str().encode_wide().chain(Some(0)).collect();
        if unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), 0x1 | 0x8) } == 0 {
            return Err(io::Error::last_os_error());
        }
    }
    #[cfg(not(windows))]
    {
        fs::rename(tmp, target)?;
    }
    Ok(())
}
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

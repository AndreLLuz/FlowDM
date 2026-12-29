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

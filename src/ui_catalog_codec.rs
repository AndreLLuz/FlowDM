fn invalid_catalog(reason: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, reason)
}
fn catalog_string(data: &mut Vec<u8>, value: &str) -> io::Result<()> {
    if value.len() > CATALOG_MAX_STRING {
        return Err(invalid_catalog("Campo de histórico muito longo."));
    }
    data.extend_from_slice(&(value.len() as u32).to_le_bytes());
    data.extend_from_slice(value.as_bytes());
    Ok(())
}
fn catalog_status(status: Status) -> u8 {
    match status {
        Status::Running => 1,
        Status::Paused => 2,
        Status::Queued => 3,
        Status::Complete => 4,
        Status::Cancelled => 5,
        Status::Stopping => 6,
        Status::Error => 7,
    }
}
fn decode_status(code: u8) -> io::Result<Status> {
    Ok(match code {
        1 | 6 => Status::Paused, // Never auto-resume transfers from a previous process.
        2 => Status::Paused,
        3 => Status::Queued,
        4 => Status::Complete,
        5 => Status::Cancelled,
        7 => Status::Error,
        _ => return Err(invalid_catalog("Estado salvo desconhecido.")),
    })
}
fn write_catalog(downloads: &[Download]) -> io::Result<Vec<u8>> {
    let items: Vec<_> = downloads.iter().filter(|d| d.real && !crate::torrent::is_torrent_source(&d.url)).collect();
    if items.len() > CATALOG_MAX_ITEMS {
        return Err(invalid_catalog("Muitas tarefas no histórico."));
    }
    let mut output = Vec::new();
    output.extend_from_slice(CATALOG_MAGIC);
    output.extend_from_slice(&CATALOG_VERSION.to_le_bytes());
    output.extend_from_slice(&(items.len() as u32).to_le_bytes());
    for item in items {
        output.extend_from_slice(&item.id.to_le_bytes());
        output.push(catalog_status(item.status));
        output.push(item.category.min(6) as u8);
        output.push(u8::from(item.total_known));
        output.push(u8::from(item.resumable));
        output.extend_from_slice(&item.total.to_le_bytes());
        if !crate::transport::HTTP_CONNECTION_CHOICES.contains(&item.connections) {
            return Err(invalid_catalog("Numero de conexoes invalido."));
        }
        output.push(item.connections);
        match item.limit {
            Some(value) => {
                output.push(1);
                output.extend_from_slice(&value.to_le_bytes());
            }
            None => {
                output.push(0);
                output.extend_from_slice(&0u64.to_le_bytes());
            }
        }
        for number in item.parts.iter().chain(item.segment_lengths.iter()) {
            output.extend_from_slice(&number.to_le_bytes());
        }
        for field in [
            &item.name,
            &item.url,
            &item.destination,
            &item.description,
            &item.error,
            &item.started_at,
            &item.last_attempt_at,
        ] {
            catalog_string(&mut output, field)?;
        }
        output.extend_from_slice(&item.last_rate.to_le_bytes());
        output.extend_from_slice(&item.last_remaining.to_le_bytes());
        output.extend_from_slice(&item.cancelled_bytes.to_le_bytes());
        catalog_string(&mut output, &item.reference)?;
        catalog_string(&mut output, &item.http_username)?;
        let reason = match item.status {
            Status::Running => PauseReason::Shutdown,
            Status::Paused | Status::Stopping | Status::Queued => item.pause_reason,
            _ => PauseReason::Manual,
        };
        output.push(match reason {
            PauseReason::Manual => 0,
            PauseReason::Quota => 1,
            PauseReason::Shutdown => 2,
        });
        // Passwords stay in memory, never in the catalog.
    }
    if output.len() as u64 > CATALOG_MAX_SIZE {
        return Err(invalid_catalog("Histórico acima do limite."));
    }
    let digest = ring::digest::digest(&ring::digest::SHA256, &output)
        .as_ref()
        .to_vec();
    output.extend_from_slice(&digest);
    Ok(output)
}
struct CatalogReader<'a> {
    contents: &'a [u8],
    offset: usize,
}
impl<'a> CatalogReader<'a> {
    fn take(&mut self, count: usize) -> io::Result<&'a [u8]> {
        let until = self
            .offset
            .checked_add(count)
            .ok_or_else(|| invalid_catalog("Comprimento inválido."))?;
        let range = self
            .contents
            .get(self.offset..until)
            .ok_or_else(|| invalid_catalog("Histórico truncado."))?;
        self.offset = until;
        Ok(range)
    }
    fn u8(&mut self) -> io::Result<u8> {
        Ok(self.take(1)?[0])
    }
    fn u32(&mut self) -> io::Result<u32> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn u64(&mut self) -> io::Result<u64> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
    fn string(&mut self) -> io::Result<String> {
        let len = self.u32()? as usize;
        if len > CATALOG_MAX_STRING {
            return Err(invalid_catalog("Campo muito longo."));
        }
        String::from_utf8(self.take(len)?.to_vec())
            .map_err(|_| invalid_catalog("Campo não está em UTF-8."))
    }
}
fn read_catalog(data: &[u8]) -> io::Result<Vec<Download>> {
    if data.len() as u64 > CATALOG_MAX_SIZE || data.len() < 16 + 32 {
        return Err(invalid_catalog("Arquivo de histórico inválido."));
    }
    let (body, digest) = data.split_at(data.len() - 32);
    if ring::digest::digest(&ring::digest::SHA256, body)
        .as_ref()
        .to_vec()
        != digest
    {
        return Err(invalid_catalog("Checksum do histórico não corresponde."));
    }
    let mut reader = CatalogReader {
        contents: body,
        offset: 0,
    };
    if reader.take(8)? != CATALOG_MAGIC {
        return Err(invalid_catalog("Formato de histórico incompatível."));
    }
    let version=reader.u32()?;
    if !(1..=CATALOG_VERSION).contains(&version) {
        return Err(invalid_catalog("Versao de historico incompatível."));
    }
    let count = reader.u32()? as usize;
    if count > CATALOG_MAX_ITEMS {
        return Err(invalid_catalog("Número de tarefas inválido."));
    }
    let mut downloads = Vec::with_capacity(count);
    let mut known_ids = std::collections::HashSet::new();
    for _ in 0..count {
        let id = reader.u64()?;
        if id == 0 || id == u64::MAX || !known_ids.insert(id) {
            return Err(invalid_catalog("Identificador duplicado ou inválido."));
        }
        let status = decode_status(reader.u8()?)?;
        let category = reader.u8()? as usize;
        if category > 6 {
            return Err(invalid_catalog("Categoria inválida."));
        }
        let total_known = reader.u8()? != 0;
        let resumable = reader.u8()? != 0;
        let total = reader.u64()?;
        let stored_connections=if version>=2 {reader.u8()?} else {8};
        let connections=if version < 7 {
            crate::transport::normalize_http_connection_choice(stored_connections)
                .ok_or_else(|| invalid_catalog("Numero de conexoes invalido."))?
        } else if crate::transport::HTTP_CONNECTION_CHOICES.contains(&stored_connections) {
            stored_connections
        } else {
            return Err(invalid_catalog("Numero de conexoes invalido."));
        };
        let limit = match reader.u8()? {
            0 => {
                reader.u64()?;
                None
            }
            1 => Some(reader.u64()?),
            _ => return Err(invalid_catalog("Limitador inválido.")),
        };
        let mut parts = [0u64; 32];
        let mut segment_lengths = [0u64; 32];
        // Catalog v1/v2 stored eight slots, v3-v6 stored twenty, and v7 stores 32.
        let slots = if version >= 7 { 32 } else if version >= 3 { 20 } else { 8 };
        for value in parts.iter_mut().take(slots) {
            *value = reader.u64()?;
        }
        for value in segment_lengths.iter_mut().take(slots) {
            *value = reader.u64()?;
        }
        let name = reader.string()?;
        let url = reader.string()?;
        let destination = reader.string()?;
        let description = reader.string()?;
        let error = reader.string()?;
        let (started_at, last_attempt_at) = if version >= 4 {
            let started_at = reader.string()?;
            let last_attempt_at = reader.string()?;
            let _ = reader.u64()?;
            let _ = reader.u64()?;
            (started_at, last_attempt_at)
        } else {
            (String::new(), String::new())
        };
        let cancelled_bytes = if version >= 5 { reader.u64()? } else { 0 };
        let (reference, http_username) = if version >= 6 {
            (reader.string()?, reader.string()?)
        } else { (String::new(), String::new()) };
        let pause_reason = if version < 8 {
            PauseReason::Manual
        } else {
            match reader.u8()? {
                0 => PauseReason::Manual,
                1 => PauseReason::Quota,
                2 => PauseReason::Shutdown,
                _ => return Err(invalid_catalog("Motivo de pausa inválido.")),
            }
        };
        if name.is_empty()
            || destination.is_empty()
            || !Path::new(&destination).is_absolute()
            || url.len() > 32768
            || url.chars().any(char::is_control)
            || !(url.starts_with("https://") || url.starts_with("http://"))
        {
            return Err(invalid_catalog("Tarefa com origem ou destino inválidos."));
        }
        let mut item = Download::demo();
        item.id = id;
        item.real = true;
        item.name = name;
        item.url = url;
        item.destination = destination;
        item.description = description;
        item.error = error;
        item.category = category;
        item.total = total;
        item.total_known = total_known;
        item.resumable = resumable;
        // The legacy catalog stores a boolean, without proof of a valid Range response.
        item.resume_checked = false;
        item.parts = parts;
        item.segment_lengths = segment_lengths;
        item.limit = limit;
        item.connections = connections;
        item.actual_rate = 0;
        item.started_at = started_at;
        item.last_attempt_at = last_attempt_at;
        item.last_rate = 0;
        item.last_remaining = 0;
        item.cancelled_bytes = cancelled_bytes;
        item.reference = reference;
        item.http_username = http_username;
        item.status = status;
        item.pause_reason = pause_reason;
        downloads.push(item);
    }
    if reader.offset != body.len() {
        return Err(invalid_catalog("Dados extras no histórico."));
    }
    Ok(downloads)
}

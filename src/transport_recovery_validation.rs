fn checksum(bytes: &[u8]) -> [u8; 32] {
    ring::digest::digest(&ring::digest::SHA256, bytes)
        .as_ref()
        .try_into()
        .expect("SHA256 must contain 32 bytes")
}
fn fingerprint_file(file: &mut File, positions: &[(u64, usize)]) -> io::Result<[u8; 32]> {
    let mut digest = ring::digest::Context::new(&ring::digest::SHA256);
    let mut buffer = [0u8; 65536];
    for &(offset, count) in positions {
        file.seek(SeekFrom::Start(offset))?;
        digest.update(&offset.to_le_bytes());
        digest.update(&(count as u64).to_le_bytes());
        let mut remaining = count;
        while remaining > 0 {
            let amount = remaining.min(buffer.len());
            file.read_exact(&mut buffer[..amount])?;
            digest.update(&buffer[..amount]);
            remaining -= amount;
        }
    }
    digest
        .finish()
        .as_ref()
        .try_into()
        .map_err(|_| invalid("SHA256 inválido."))
}
fn file_time(file: &File) -> io::Result<u64> {
    Ok(file
        .metadata()?
        .modified()?
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos()
        .min(u64::MAX as u128) as u64)
}
fn fingerprint_spans(
    part_size: u64,
    segments: &[(u64, u64, u64)],
) -> io::Result<Vec<(u64, usize)>> {
    let mut spans = Vec::with_capacity(segments.len());
    for &(start, end, received) in segments {
        if received > end.saturating_sub(start).saturating_add(1) {
            return Err(invalid("Segmento com mais bytes que o tamanho declarado."));
        }
        if received > 0 {
            let length = usize::try_from(received)
                .map_err(|_| invalid("Segmento excede tamanho endereçável."))?;
            if start
                .checked_add(received)
                .is_none_or(|end| end > part_size)
            {
                return Err(invalid("Bytes recebidos fora do parcial."));
            }
            spans.push((start, length));
        }
        if segments.len() > 1 && end.checked_add(1).is_none_or(|size| size > part_size) {
            return Err(invalid("Segmento fora do arquivo pré-alocado."));
        }
    }
    Ok(spans)
}
fn safe_resume_validator(url: &str, value: Option<&str>) -> bool {
    valid_resume_validator(url, value)
}
fn verify_descriptor(meta: &RecoveryDescriptor, destination: &Path) -> io::Result<()> {
    validate_destination(destination)?;
    if meta.url.len() > 32768 || parse_url(&meta.url).is_err() {
        return Err(invalid("URL de recuperação inválida."));
    }
    if !meta.part_path.is_absolute() || meta.part_path.file_name().is_none() || meta.part_path == destination {
        return Err(invalid("Caminho do parcial de recuperação inválido."));
    }
    if meta.segments.len() > 32
        || meta.segments.is_empty()
        || !safe_resume_validator(&meta.url, meta.validator.as_deref())
    {
        return Err(invalid("Dados de recuperação não são retomáveis."));
    }
    let total = meta.total.ok_or_else(|| invalid("Total desconhecido."))?;
    if total == 0 {
        return Err(invalid("Total de recuperação inválido."));
    }
    let mut cursor = 0u64;
    let mut accumulated = 0u64;
    for &(start, end, received) in &meta.segments {
        if start != cursor || start > end || end >= total || received > end - start + 1 {
            return Err(invalid("Mapa de segmentos inválido."));
        }
        cursor = end
            .checked_add(1)
            .ok_or_else(|| invalid("Mapa excedido."))?;
        accumulated = accumulated
            .checked_add(received)
            .ok_or_else(|| invalid("Bytes excedidos."))?;
    }
    if cursor != total || accumulated != meta.bytes || meta.bytes > total {
        return Err(invalid("Estado de recuperação inconsistente."));
    }
    if meta.segments.len() == 1 {
        if meta.segments[0] != (0, total - 1, meta.bytes) || meta.part_size != meta.bytes {
            return Err(invalid("Parcial de fluxo único inconsistente."));
        }
    } else if meta.part_size != total {
        return Err(invalid("Parcial segmentado não tem tamanho esperado."));
    }
    Ok(())
}

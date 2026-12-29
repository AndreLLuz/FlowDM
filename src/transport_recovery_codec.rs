fn encode_descriptor(meta: &RecoveryDescriptor, destination: &Path) -> io::Result<Vec<u8>> {
    verify_descriptor(meta, destination)?;
    let dest = destination.to_string_lossy();
    let mut bytes = Vec::new();
    bytes.extend_from_slice(RESUME_MAGIC);
    bytes.extend_from_slice(&RESUME_VERSION.to_le_bytes());
    let part = meta.part_path.to_string_lossy();
    let modified = meta.server_modified.map(httpdate::fmt_http_date).unwrap_or_default();
    for text in [&*dest, &meta.url, meta.validator.as_deref().unwrap_or(""), &*part, &modified] {
        let text = text.as_bytes();
        let length = u32::try_from(text.len()).map_err(|_| invalid("Campo longo."))?;
        bytes.extend_from_slice(&length.to_le_bytes());
        bytes.extend_from_slice(text);
    }
    for value in [
        meta.total.unwrap(),
        meta.bytes,
        meta.part_size,
        meta.part_last_write,
    ] {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    bytes.extend_from_slice(&meta.fingerprint);
    bytes.push(meta.segments.len() as u8);
    for &(start, end, received) in &meta.segments {
        for value in [start, end, received] {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
    }
    let digest = checksum(&bytes);
    bytes.extend_from_slice(&digest);
    if bytes.len() as u64 > RESUME_MAX {
        return Err(invalid("Metadados de recuperação excedem limite."));
    }
    Ok(bytes)
}
fn decode_descriptor(data: &[u8], destination: &Path) -> io::Result<RecoveryDescriptor> {
    if data.len() as u64 > RESUME_MAX || data.len() < 8 + 4 + 32 {
        return Err(invalid("Arquivo de recuperação inválido."));
    }
    let (body, hash) = data.split_at(data.len() - 32);
    if checksum(body) != hash {
        return Err(invalid("Checksum de recuperação divergente."));
    }
    let mut cursor = std::io::Cursor::new(body);
    let mut magic = [0u8; 8];
    cursor.read_exact(&mut magic)?;
    if &magic != RESUME_MAGIC {
        return Err(invalid("Formato de recuperação desconhecido."));
    }
    let mut version = [0u8; 4];
    cursor.read_exact(&mut version)?;
    let mut text = Vec::new();
    let descriptor_version = u32::from_le_bytes(version);
    if !matches!(descriptor_version, 1 | RESUME_VERSION) {
        return Err(invalid("Versão de recuperação incompatível."));
    }
    for _ in 0..if descriptor_version == 1 { 3 } else { 5 } {
        let mut length = [0u8; 4];
        cursor.read_exact(&mut length)?;
        let length = u32::from_le_bytes(length) as usize;
        if length > 32768 {
            return Err(invalid("Campo de recuperação muito longo."));
        }
        let mut content = vec![0u8; length];
        cursor.read_exact(&mut content)?;
        text.push(String::from_utf8(content).map_err(|_| invalid("Texto UTF8 inválido."))?);
    }
    if text[0] != destination.to_string_lossy() {
        return Err(invalid("Metadados não pertencem a este destino."));
    }
    let mut numbers = Vec::new();
    for _ in 0..4 {
        let mut array = [0u8; 8];
        cursor.read_exact(&mut array)?;
        numbers.push(u64::from_le_bytes(array));
    }
    let mut fingerprint = [0u8; 32];
    cursor.read_exact(&mut fingerprint)?;
    let mut count = [0u8; 1];
    cursor.read_exact(&mut count)?;
    if count[0] == 0 || count[0] > 32 {
        return Err(invalid("Número de segmentos inválido."));
    }
    let mut segments = Vec::new();
    for _ in 0..count[0] {
        let mut nums = [0u64; 3];
        for value in &mut nums {
            let mut bytes = [0u8; 8];
            cursor.read_exact(&mut bytes)?;
            *value = u64::from_le_bytes(bytes);
        }
        segments.push((nums[0], nums[1], nums[2]));
    }
    if cursor.position() != body.len() as u64 {
        return Err(invalid("Dados extras em metadados."));
    }
    let (url, validator, part_path, server_modified) = if descriptor_version == 1 {
        (text[1].clone(), text[2].clone(), part_path(destination), None)
    } else {
        (text[1].clone(), text[2].clone(), PathBuf::from(&text[3]),
            if text[4].is_empty() { None } else { Some(httpdate::parse_http_date(&text[4]).map_err(|_| invalid("Data Last-Modified inválida."))?) })
    };
    let meta = RecoveryDescriptor {
        url,
        total: Some(numbers[0]),
        validator: Some(validator),
        segments,
        bytes: numbers[1],
        part_size: numbers[2],
        part_last_write: numbers[3],
        fingerprint,
        part_path,
        server_modified,
    };
    verify_descriptor(&meta, destination)?;
    Ok(meta)
}

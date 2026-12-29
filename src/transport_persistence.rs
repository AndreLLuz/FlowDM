// Crash-safe recovery metadata for HTTP partial files.
// This file is included by transport.rs, alongside the range engine.
#[cfg(test)]
include!("transport_persistence_tests.rs");
const RESUME_MAGIC: &[u8; 8] = b"FLUXRS05";
const RESUME_VERSION: u32 = 2;
const RESUME_MAX: u64 = 128 * 1024;

pub fn resume_path(destination: &Path) -> PathBuf {
    let mut value = destination.as_os_str().to_os_string();
    value.push(".fluxresume");
    PathBuf::from(value)
}
#[derive(Debug, Clone)]
pub struct RecoveryDescriptor {
    pub url: String,
    pub total: Option<u64>,
    pub validator: Option<String>,
    pub segments: Vec<(u64, u64, u64)>,
    pub bytes: u64,
    pub part_size: u64,
    pub part_last_write: u64,
    pub fingerprint: [u8; 32],
    pub part_path: PathBuf,
    pub server_modified: Option<std::time::SystemTime>,
}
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
impl TransferState {
    pub fn snapshot_for_recovery(&mut self, url: &str) -> io::Result<Option<RecoveryDescriptor>> {
        if self.file.is_none()
            || (self.bytes == 0 && self.segments.is_none())
            || self.validator.is_none()
            || self.total.is_none()
        {
            return Ok(None);
        }
        let total = self.total.unwrap();
        if total == 0 || self.bytes > total {
            return Ok(None);
        }
        let segments: Vec<(u64, u64, u64)> = if let Some(segments) = &self.segments {
            segments
                .iter()
                .map(|s| (s.start, s.end, s.received))
                .collect()
        } else {
            vec![(0, total - 1, self.bytes)]
        };
        self.file.as_ref().unwrap().sync_all()?;
        let file = self.file.as_mut().unwrap();
        let part_size = file.metadata()?.len();
        let part_last_write = file_time(file)?;
        let fingerprint = fingerprint_file(file, &fingerprint_spans(part_size, &segments)?)?;
        let metadata = RecoveryDescriptor {
            url: self.source_url.as_deref().unwrap_or(url).to_owned(),
            total: Some(total),
            validator: self.validator.clone(),
            segments,
            bytes: self.bytes,
            part_size,
            part_last_write,
            fingerprint,
            part_path: self.part.clone(),
            server_modified: self.server_modified,
        };
        verify_descriptor(&metadata, &self.destination)?;
        Ok(Some(metadata))
    }
    pub fn open_recovery(destination: &Path, descriptor: &RecoveryDescriptor) -> io::Result<Self> {
        Self::open_recovery_with_ignored_mtime(destination, descriptor, false)
    }
    pub fn open_recovery_with_ignored_mtime(destination: &Path, descriptor: &RecoveryDescriptor, ignore_mtime: bool) -> io::Result<Self> {
        verify_descriptor(descriptor, destination)?;
        let part = descriptor.part_path.clone();
        let mut file = OpenOptions::new()
            .write(true)
            .read(true)
            .share_mode(0)
            .open(&part)?;
        if file.metadata()?.len() != descriptor.part_size
            || (!ignore_mtime && file_time(&file)? != descriptor.part_last_write)
            || fingerprint_file(
                &mut file,
                &fingerprint_spans(descriptor.part_size, &descriptor.segments)?,
            )? != descriptor.fingerprint
        {
            return Err(invalid(
                "Parcial modificado após salvar; recuperação recusada.",
            ));
        }
        let segments = if descriptor.segments.len() == 1 {
            None
        } else {
            Some(
                descriptor
                    .segments
                    .iter()
                    .map(|&(start, end, received)| SegmentProgress {
                        start,
                        end,
                        received,
                    })
                    .collect(),
            )
        };
        Ok(Self {
            bytes: descriptor.bytes,
            total: descriptor.total,
            validator: descriptor.validator.clone(),
            source_url: Some(descriptor.url.clone()),
            segments,
            destination: destination.to_owned(),
            part,
            file: Some(file),
            server_modified: descriptor.server_modified,
            use_server_creation_date: false,
        })
    }
}
pub fn save_recovery(destination: &Path, descriptor: &RecoveryDescriptor) -> io::Result<()> {
    let data = encode_descriptor(descriptor, destination)?;
    let path = resume_path(destination);
    let mut tmp_os = path.as_os_str().to_os_string();
    tmp_os.push(".new");
    let tmp = PathBuf::from(tmp_os);
    let mut file = OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .open(&tmp)?;
    file.write_all(&data)?;
    file.sync_all()?;
    drop(file);
    // Metadata is replaced only after the temporary file was synchronized.
    // Atomic MoveFileExW(REPLACE_EXISTING) preserves the old descriptor on failure.
    let src = wide(&tmp.to_string_lossy());
    let dst = wide(&path.to_string_lossy());
    unsafe {
        #[link(name = "kernel32")]
        extern "system" {
            fn MoveFileExW(source: *const u16, target: *const u16, flags: u32) -> i32;
        }
        check(MoveFileExW(src.as_ptr(), dst.as_ptr(), 0x1 | 0x8))?;
    }
    Ok(())
}
pub fn load_recovery(destination: &Path) -> io::Result<RecoveryDescriptor> {
    let path = resume_path(destination);
    let mut file = File::open(path)?;
    if file.metadata()?.len() > RESUME_MAX {
        return Err(invalid("Metadados excedem limite."));
    }
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    decode_descriptor(&bytes, destination)
}
pub fn remove_recovery(destination: &Path) -> io::Result<()> {
    match fs::remove_file(resume_path(destination)) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

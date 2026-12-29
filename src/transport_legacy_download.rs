/// Downloads to a new .part then publishes without replacing an existing file.
/// Errors retain only the newly created .part for diagnosis; no resume yet.
#[allow(dead_code)]
pub fn download(
    url: &str,
    destination: &Path,
    mut progress: impl FnMut(u64, Option<u64>),
) -> io::Result<u64> {
    if !destination.is_absolute() || destination.file_name().is_none() {
        return Err(invalid("Informe um caminho absoluto para um arquivo novo."));
    }
    if destination.exists() {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "Destino já existe.",
        ));
    }
    let mut temporary = destination.as_os_str().to_os_string();
    temporary.push(".part");
    let temporary = std::path::PathBuf::from(temporary);
    let response = open_get(
        url,
        "Accept-Encoding: identity\r\n",
        true,
        &HttpRequestOptions::default(),
        || false,
    )?;
    let request = &response.request;
    let status = response.status;
    unsafe {
        if status != 200 {
            return Err(io::Error::other(format!(
                "Resposta HTTP {status}; arquivo não salvo."
            )));
        }
        let total = content_length(request.0)?;
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)?;
        let mut buffer = [0u8; 65536];
        let mut bytes = 0u64;
        progress(0, total);
        loop {
            let mut read = 0u32;
            check(WinHttpReadData(
                request.0,
                buffer.as_mut_ptr().cast(),
                buffer.len() as u32,
                &mut read,
            ))?;
            if read == 0 {
                break;
            }
            bytes = bytes
                .checked_add(read as u64)
                .ok_or_else(|| invalid("Tamanho excedido."))?;
            if total.is_some_and(|n| bytes > n) {
                return Err(invalid("Resposta excede o tamanho anunciado."));
            }
            file.write_all(&buffer[..read as usize])?;
            progress(bytes, total);
        }
        if total.is_some_and(|n| n != bytes) {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "Transferência incompleta; mantido .part.",
            ));
        }
        file.sync_all()?;
        drop(file);
        // Same-directory hard link atomically refuses an existing destination.
        // Unsupported filesystems retain .part and report an error.
        fs::hard_link(&temporary, destination)?;
        fs::remove_file(&temporary)?;
        Ok(bytes)
    }
}

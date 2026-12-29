enum RangeEvent {
    Progress(u64),
    Finished(io::Result<()>),
}
fn get_range(
    url: &str,
    segment: SegmentProgress,
    total: u64,
    validator: &str,
    file: &File,
    control: &TransferControl,
    abort: &AtomicBool,
    tx: &std::sync::mpsc::Sender<(usize, RangeEvent)>,
    index: usize,
) -> io::Result<()> {
    if segment.received == segment.length() {
        return Ok(());
    }
    if control.stopped().is_some() || abort.load(Ordering::Acquire) {
        return Ok(());
    }
    let start = segment.start + segment.received;
    let request = range_request(url, start, segment.end, Some(validator), &control.request_options)?;
    if request.status != 206 {
        return Err(invalid(&format!("Servidor recusou Range durante o download segmentado (HTTP {}).", request.status)));
    }
    let range = unsafe { header(request.request.0, "Content-Range")? }
        .ok_or_else(|| invalid("Content-Range ausente no segmento."))?;
    if parse_content_range(&range)? != (start, segment.end, total) {
        return Err(invalid("Content-Range divergente; segmento recusado."));
    }
    if unsafe { content_length(request.request.0)? } != Some(segment.end - start + 1)
        || unsafe { response_validator(request.request.0, url)? }.as_deref() != Some(validator)
        || !identity_encoding(request.request.0)?
    {
        return Err(invalid("Servidor mudou ETag, tamanho ou codificacao do segmento."));
    }
    control.set_resume_capability(Some(true));
    let mut buffer = [0u8; 65536];
    let mut position = start;
    loop {
        if control.stopped().is_some() || abort.load(Ordering::Acquire) {
            return Ok(());
        }
        let available = (segment.end - position + 1).min(buffer.len() as u64) as usize;
        let Some(mut permit) = control.paced_read_len(available, || abort.load(Ordering::Acquire))? else {
            return Ok(());
        };
        let mut read = 0u32;
        unsafe {
            check(WinHttpReadData(
                request.request.0, buffer.as_mut_ptr().cast(), permit.amount as u32, &mut read,
            ))?;
        }
        if control.stopped().is_some() || abort.load(Ordering::Acquire) {
            return Ok(());
        }
        if read == 0 {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof, "Segmento truncado.",
            ));
        }
        let mut written = 0usize;
        while written < read as usize {
            let n = file.seek_write(
                &buffer[written..read as usize], position + written as u64,
            )?;
            if n == 0 {
                return Err(io::Error::new(io::ErrorKind::WriteZero, "Gravacao incompleta."));
            }
            written += n;
        }
        permit.commit(read as usize)?;
        position += read as u64;
        let received = position - segment.start;
        let _ = tx.send((index, RangeEvent::Progress(received)));
        if position > segment.end {
            return Ok(());
        }
    }
}

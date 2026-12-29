// Compare every confirmed span, including non-contiguous segment prefixes,
// without opening a writable HTTP range or changing the saved progress.
fn verify_renewed_link(url: &str, state: &mut TransferState, control: &TransferControl) -> io::Result<Option<TransferOutcome>> {
    let source = state.source_url.as_deref().unwrap_or(url);
    if !state.can_replace_link(source, url) {
        return Err(invalid("Novo endereço não identifica o mesmo recurso retomável; parcial preservado."));
    }
    let total = state.total.unwrap();
    let validator = state.validator.clone().unwrap();
    let spans = match &state.segments {
        Some(segments) => segments.iter().filter(|s| s.received > 0).map(|s| (s.start, s.received)).collect::<Vec<_>>(),
        None => vec![(0, state.bytes)],
    };
    let file = state.file.as_mut().ok_or_else(|| invalid("Parcial indisponível."))?;
    let mut remote = [0u8; 65536];
    let mut local = [0u8; 65536];
    for (start, length) in spans {
        if let Some(outcome) = control.stopped() { return Ok(Some(outcome)); }
        let end = start.checked_add(length - 1).ok_or_else(|| invalid("Faixa inválida."))?;
        let request = range_request(url, start, end, Some(&validator), &control.request_options)?;
        if request.status != 206
            || unsafe { header(request.request.0, "Content-Range")? }.as_deref().and_then(|v| parse_content_range(v).ok()) != Some((start, end, total))
            || unsafe { content_length(request.request.0)? } != Some(length)
            || unsafe { strong_etag(header(request.request.0, "ETag")?) }.as_deref() != Some(&validator)
            || !identity_encoding(request.request.0)? {
            control.set_resume_capability(Some(false));
            return Err(invalid("Novo endereço não confirmou ETag, tamanho e intervalo originais; parcial preservado."));
        }
        file.seek(SeekFrom::Start(start))?;
        let mut remaining = length;
        while remaining > 0 {
            if let Some(outcome) = control.stopped() { return Ok(Some(outcome)); }
            let capacity = remaining.min(remote.len() as u64) as usize;
            let Some(mut permit) = control.paced_read_len(capacity, || false)? else { return Ok(control.stopped()); };
            let mut count = 0u32;
            unsafe { check(WinHttpReadData(request.request.0, remote.as_mut_ptr().cast(), permit.amount as u32, &mut count))?; }
            if let Some(outcome) = control.stopped() { return Ok(Some(outcome)); }
            if count == 0 { return Err(invalid("Resposta de verificação truncada; parcial preservado.")); }
            let count = count as usize;
            permit.commit(count)?;
            file.read_exact(&mut local[..count])?;
            if remote[..count] != local[..count] {
                control.set_resume_capability(Some(false));
                return Err(invalid("Conteúdo do novo endereço difere do parcial; nenhum byte foi alterado."));
            }
            remaining -= count as u64;
        }
    }
    Ok(None)
}

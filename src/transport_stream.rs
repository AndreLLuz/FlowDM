/// Run or resume a transfer. Return the state so its owner can resume or retain it.
#[cfg(test)]
pub fn run_transfer(
    url: &str,
    mut state: TransferState,
    control: Arc<TransferControl>,
    progress: impl FnMut(u64, Option<u64>),
) -> io::Result<(TransferOutcome, TransferState)> {
    let outcome = run_transfer_into(url, &mut state, control, progress)?;
    Ok((outcome, state))
}
#[cfg(test)]
pub fn run_transfer_into(
    url: &str,
    state: &mut TransferState,
    control: Arc<TransferControl>,
    progress: impl FnMut(u64, Option<u64>),
) -> io::Result<TransferOutcome> {
    if state.is_replaced_link(url) && state.total != Some(state.bytes) {
        if let Some(outcome) = verify_renewed_link(url, state, &control)? {
            return Ok(outcome);
        }
    }
    run_transfer_into_with_probe(url, state, control, None, false, progress)
}
fn run_transfer_into_with_probe(
    url: &str,
    state: &mut TransferState,
    control: Arc<TransferControl>,
    verified_range: Option<(u64, String)>,
    retry: bool,
    mut progress: impl FnMut(u64, Option<u64>),
) -> io::Result<TransferOutcome> {
    if let Some(outcome) = control.stopped() {
        return Ok(outcome);
    }
    validate_destination(&state.destination)?;
    let renewed_link = state.is_replaced_link(url);
    let file = state
        .file
        .as_mut()
        .ok_or_else(|| invalid("Estado sem arquivo .part proprietário."))?;
    let actual = file.metadata()?.len();
    if actual != state.bytes {
        return Err(invalid("O tamanho do .part não corresponde ao estado."));
    }
    // A pause may arrive after the last body byte but before publication.
    if state.bytes > 0 && state.total == Some(state.bytes) {
        file.sync_all()?;
        verify_google_archive_before_publish(file, state.validator.as_deref())?;
        drop(state.file.take());
        publish_partial(state)?;
        return Ok(TransferOutcome::Completed);
    }
    let resuming = retry || state.bytes > 0;
    if resuming
        && (!valid_resume_validator(url, state.validator.as_deref())
            || state.total.is_none_or(|n| state.bytes > n))
    {
        return Err(invalid("Estado não retomável."));
    }
    let headers = if resuming {
        let mut headers = format!(
            "Accept-Encoding: identity\r\nRange: bytes={}-\r\n",
            state.bytes
        );
        append_if_range(&mut headers, state.validator.as_ref().unwrap());
        headers
    } else {
        "Accept-Encoding: identity\r\n".to_owned()
    };
    let response = match open_get(url, &headers, !resuming, &control.request_options, || {
        control.stopped().is_some()
    }) {
        Ok(response) => response,
        Err(error) => {
            return match control.stopped() {
                Some(outcome) => Ok(outcome),
                None => Err(error),
            }
        }
    };
    let request = &response.request;
    let status = response.status;
    unsafe {
        if (renewed_link || (resuming && state.bytes > 0)) && status == 200 {
            control.set_resume_capability(Some(false));
            return Err(invalid("Servidor retornou HTTP 200 em vez de HTTP 206; parcial preservado. Atualize o endereço de download."));
        }
        if let Some(modified) = response_modified_time(request.0) {
            state.server_modified = Some(modified);
        }
        let validator = response_validator(request.0, url)?;
        let restarted_from_zero = resuming && status == 200;
        if restarted_from_zero && validator.is_none() {
            control.set_resume_capability(Some(false));
            return Err(invalid(
                "Resposta 200 sem validador forte para reinício seguro.",
            ));
        }
        if resuming && status == 206 {
            let parsed = match header(request.0, "Content-Range")?
                .ok_or_else(|| invalid("Content-Range ausente."))
                .and_then(|range| parse_content_range(&range))
            {
                Ok(parsed) => parsed,
                Err(error) => {
                    control.set_resume_capability(Some(false));
                    return Err(error);
                }
            };
            if parsed.0 != state.bytes || Some(parsed.2) != state.total || parsed.1 != parsed.2 - 1
            {
                control.set_resume_capability(Some(false));
                return Err(invalid("Content-Range não corresponde ao estado original."));
            }
            if validator
                .as_ref()
                .is_none_or(|v| Some(v) != state.validator.as_ref())
            {
                control.set_resume_capability(Some(false));
                return Err(invalid("ETag ausente ou divergente durante a retomada."));
            }
        } else if resuming && status != 200 {
            control.set_resume_capability(Some(false));
            return Err(io::Error::other(format!(
                "Servidor não honrou a retomada (HTTP {status})."
            )));
        } else if status != 200 {
            return Err(io::Error::other(format!(
                "Resposta HTTP {status}; arquivo não salvo."
            )));
        }
        if !resuming || restarted_from_zero {
            if restarted_from_zero {
                file.set_len(0)?;
                state.bytes = 0;
                remove_recovery(&state.destination)?;
            }
            state.total = content_length(request.0)?;
            state.validator = if response.redirected { None } else { validator };
        }
        let response_len = content_length(request.0)?;
        if resuming && !identity_encoding(request.0)? {
            control.set_resume_capability(Some(false));
            return Err(invalid("Codificação incompatível com a retomada."));
        }
        if resuming
            && !restarted_from_zero
            && response_len.is_some_and(|n| n != state.total.unwrap() - state.bytes)
        {
            control.set_resume_capability(Some(false));
            return Err(invalid("Content-Length incompatível com a retomada."));
        }
        let verified = verified_range.as_ref().is_some_and(|(total, tag)| {
            state.total == Some(*total) && state.validator.as_ref() == Some(tag)
        });
        let capability =
            if state.validator.is_none() || state.total.is_none() || !identity_encoding(request.0)?
            {
                Some(false)
            } else if status == 206 || verified {
                Some(true)
            } else if header(request.0, "Accept-Ranges")?
                .is_some_and(|v| v.eq_ignore_ascii_case("none"))
            {
                Some(false)
            } else {
                None // A declaration alone does not confirm a partial response.
            };
        control.set_resume_capability(capability);
        file.seek(SeekFrom::Start(state.bytes))?;
        progress(state.bytes, state.total);
        let mut buffer = [0u8; 65536];

        loop {
            if let Some(outcome) = control.stopped() {
                file.sync_all()?;
                return Ok(outcome);
            }
            let Some(mut permit) = control.paced_read_len(buffer.len(), || false)? else {
                file.sync_all()?;
                return Ok(control.stopped().unwrap());
            };
            let mut read = 0u32;
            check(WinHttpReadData(
                request.0,
                buffer.as_mut_ptr().cast(),
                permit.amount as u32,
                &mut read,
            ))?;
            if let Some(outcome) = control.stopped() {
                file.sync_all()?;
                return Ok(outcome);
            }
            if read == 0 {
                break;
            }
            let new_bytes = state
                .bytes
                .checked_add(read as u64)
                .ok_or_else(|| invalid("Tamanho excedido."))?;
            if state.total.is_some_and(|n| new_bytes > n) {
                return Err(invalid("Resposta excede o tamanho anunciado."));
            }
            file.write_all(&buffer[..read as usize])?;
            permit.commit(read as usize)?;
            state.bytes = new_bytes;
            progress(state.bytes, state.total);
        }
        if state.total.is_some_and(|n| n != state.bytes) {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "Transferência incompleta; mantido .part.",
            ));
        }
        if let Some(outcome) = control.stopped() {
            file.sync_all()?;
            return Ok(outcome);
        }
        file.sync_all()?;
        verify_google_archive_before_publish(file, state.validator.as_deref())?;
        let file = state.file.take().unwrap();
        drop(file);
        publish_partial(state)?;
        Ok(TransferOutcome::Completed)
    }
}

fn response_modified_time(request: Handle) -> Option<std::time::SystemTime> {
    unsafe { header(request, "Last-Modified").ok().flatten() }
        .and_then(|value| parse_server_modified_time(&value))
}
fn parse_server_modified_time(value: &str) -> Option<std::time::SystemTime> {
    httpdate::parse_http_date(value.trim()).ok()
}
fn apply_server_creation_time(
    file: &File,
    enabled: bool,
    modified: Option<std::time::SystemTime>,
) -> io::Result<()> {
    if enabled {
        if let Some(created) = modified {
            file.set_times(std::fs::FileTimes::new().set_created(created))?;
        }
    }
    Ok(())
}
fn publish_partial(state: &TransferState) -> io::Result<()> {
    static PUBLISH_ID: AtomicU64 = AtomicU64::new(1);
    let mut stage_name = state.destination.as_os_str().to_os_string();
    stage_name.push(format!(
        ".flowdm-publish-{}-{}.tmp",
        std::process::id(),
        PUBLISH_ID.fetch_add(1, Ordering::Relaxed)
    ));
    let stage = PathBuf::from(stage_name);
    let result: io::Result<()> = (|| {
        let reopened_source;
        let source = if let Some(file) = state.file.as_ref() {
            file
        } else {
            reopened_source = OpenOptions::new()
                .read(true)
                .write(true)
                .share_mode(0)
                .open(&state.part)?;
            &reopened_source
        };
        apply_server_creation_time(
            source,
            state.use_server_creation_date,
            state.server_modified,
        )?;
        let mut input = source.try_clone()?;
        input.seek(SeekFrom::Start(0))?;
        let mut output = OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .share_mode(0)
            .open(&stage)?;
        io::copy(&mut input, &mut output)?;
        output.sync_all()?;
        apply_server_creation_time(
            &output,
            state.use_server_creation_date,
            state.server_modified,
        )?;
        drop(output);
        // The stage lives beside the destination, so this remains an atomic
        // same-volume move even when the selected temporary folder is elsewhere.
        let source_wide = stage
            .as_os_str()
            .encode_wide()
            .chain(Some(0))
            .collect::<Vec<_>>();
        let destination_wide = state
            .destination
            .as_os_str()
            .encode_wide()
            .chain(Some(0))
            .collect::<Vec<_>>();
        if unsafe { MoveFileW(source_wide.as_ptr(), destination_wide.as_ptr()) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&stage);
    } else {
        let _ = fs::remove_file(&state.part);
    }
    result
}
fn validate_destination(destination: &Path) -> io::Result<()> {
    if !destination.is_absolute() || destination.file_name().is_none() {
        return Err(invalid("Informe um caminho absoluto para um arquivo novo."));
    }
    if destination.exists() {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "Destino já existe.",
        ));
    }
    Ok(())
}

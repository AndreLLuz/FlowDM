fn native_launch(
    args: &[String],
    exe_path: &Path,
) -> io::Result<(String, std::path::PathBuf, &'static str)> {
    let firefox_manifest = exe_path.with_file_name("native-host-firefox.json");
    let firefox = args.get(1).is_some_and(|id| id == FIREFOX_EXTENSION_ID)
        && args.first().is_some_and(|path| {
            let supplied = Path::new(path);
            supplied == firefox_manifest
                || supplied
                    .canonicalize()
                    .ok()
                    .zip(firefox_manifest.canonicalize().ok())
                    .is_some_and(|(left, right)| left == right)
        });
    let origin = if firefox {
        FIREFOX_EXTENSION_ID.to_owned()
    } else {
        args.first().cloned().unwrap_or_default()
    };
    if !firefox && origin == FIREFOX_EXTENSION_ID {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "origem nao autorizada",
        ));
    }
    Ok(if firefox {
        (origin, firefox_manifest, "allowed_extensions")
    } else {
        (
            origin,
            exe_path.with_file_name("native-host.json"),
            "allowed_origins",
        )
    })
}

pub fn run_host() -> io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let exe_path = std::env::current_exe()?;
    let (origin, manifest, allowlist) = native_launch(&args, &exe_path)?;
    let config: Value = serde_json::from_slice(&std::fs::read(&manifest)?)?;
    let origins = config
        .get(allowlist)
        .and_then(Value::as_array)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "allowed_origins ausente"))?
        .iter()
        .filter_map(Value::as_str)
        .map(ToOwned::to_owned)
        .collect::<Vec<_>>();
    if !is_official_origin(&origin)
        || !valid_origin(&origin)
        || !origins.iter().any(|x| x == &origin)
    {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "origem nao autorizada",
        ));
    }
    let exe = std::env::current_exe()?.with_file_name("fluxodm.exe");
    let stdin = io::stdin();
    let mut reader = stdin.lock();
    let stdout = io::stdout();
    let mut writer = stdout.lock();
    while let Some(value) = read_frame(&mut reader)? {
        let result = process_message(&value, &origin, &origins, &exe);
        write_frame(&mut writer, &result)?;
    }
    Ok(())
}

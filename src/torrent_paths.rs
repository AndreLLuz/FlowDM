fn read_torrent_bounded(path: &Path) -> Result<Vec<u8>> {
    use std::io::Read;
    const MAX: u64 = 16 * 1024 * 1024;
    let file = std::fs::File::open(path)?;
    if !file.metadata()?.is_file() {
        bail!("Expected a regular torrent file.");
    }
    let mut bytes = Vec::new();
    file.take(MAX + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX {
        bail!("Metadados inválidos: o arquivo .torrent excede o limite de 16 MiB.");
    }
    if bytes.is_empty() {
        bail!("Metadados inválidos: o arquivo .torrent está vazio.");
    }
    Ok(bytes)
}
const MARKER: &str = ".fluxodm-torrent-v009";
fn marker_content(source: &str) -> Result<String> {
    // Bind the marker to the source AND the actual bytes of a local .torrent file.
    let mut digest = ring::digest::Context::new(&ring::digest::SHA256);
    digest.update(source.as_bytes());
    if !is_magnet_source(source) {
        digest.update(&read_torrent_bounded(Path::new(source))?);
    }
    let hash = digest.finish();
    let hex: String = hash.as_ref().iter().map(|b| format!("{b:02x}")).collect();
    Ok(format!("FLUXODM-TORRENT-009\n{hex}\n"))
}
fn reject_reparse(path: &Path) -> Result<()> {
    let meta = std::fs::symlink_metadata(path)?;
    if meta.file_type().is_symlink() {
        bail!("Link simbolico nao permitido em torrent recuperado");
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            bail!("Reparse point nao permitido");
        }
    }
    Ok(())
}
fn check_existing_tree(path: &Path) -> Result<()> {
    let mut stack = vec![path.to_path_buf()];
    let mut count = 0usize;
    while let Some(dir) = stack.pop() {
        reject_reparse(&dir)?;
        for entry in std::fs::read_dir(&dir)? {
            let entry = entry?;
            let candidate = entry.path();
            reject_reparse(&candidate)?;
            if entry.file_type()?.is_dir() {
                stack.push(candidate);
            }
            count += 1;
            if count > 20_000 {
                bail!("Pasta de retomada possui arquivos demais");
            }
        }
    }
    Ok(())
}
pub(crate) fn write_resume_marker(dest: &Path, source: &str) -> Result<()> {
    use std::io::Write;
    let path = dest.join(MARKER);
    let mut f = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)?;
    f.write_all(marker_content(source)?.as_bytes())?;
    f.sync_all()?;
    Ok(())
}
pub fn validate_resume_destination(path: &Path, source: &str) -> Result<()> {
    if !path.is_absolute() || !path.is_dir() || path.file_name().is_none() {
        bail!("Destino de retomada invalido")
    }
    let meta = std::fs::symlink_metadata(path)?;
    if meta.file_type().is_symlink() {
        bail!("Destino de retomada nao pode ser um link")
    }
    check_existing_tree(path)?;
    let marker = path.join(MARKER);
    if std::fs::metadata(&marker)?.len() > 128 {
        bail!("Marcador de retomada invalido")
    }
    if std::fs::read_to_string(marker)? != marker_content(source)? {
        bail!("Marcador de retomada nao corresponde a origem")
    }
    Ok(())
}
pub fn validate_destination(path: &Path) -> Result<()> {
    if !path.is_absolute() || path.file_name().is_none() || !path.parent().is_some_and(Path::is_dir)
    {
        if !path.is_absolute() {
            bail!("Destino inválido: informe um caminho absoluto.");
        }
        if path.file_name().is_none() {
            bail!("Destino inválido: informe o nome da nova pasta de destino.");
        }
        bail!("Destino inválido: a pasta-pai não existe ou não é uma pasta.");
    }
    if path.exists() {
        bail!("Destino já existente: escolha uma nova pasta para evitar sobrescritas.");
    }
    Ok(())
}

/// Picks a safe per-torrent directory name, adding a numeric suffix only on collision.
pub fn torrent_destination_for_name(root: &Path, name: &str) -> Result<PathBuf> {
    if !root.is_absolute() || !root.is_dir() {
        bail!("Destino inválido: a pasta base não existe.");
    }
    let mut component = name
        .trim()
        .trim_end_matches(['.', ' '])
        .chars()
        .map(|c| {
            if c.is_control() || "<>:\"/\\|?*".contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect::<String>();
    if component.is_empty() || component == "." || component == ".." {
        component = "Torrent".to_owned();
    }
    if component.encode_utf16().count() > 180 {
        component = component.chars().take(180).collect::<String>();
        component = component.trim_end_matches(['.', ' ']).to_owned();
    }
    if validate_component(&component).is_err() {
        component = "Torrent".to_owned();
    }
    let first = root.join(&component);
    if !first.exists() {
        return Ok(first);
    }
    for suffix in 2u32..=10_000 {
        let candidate = root.join(format!("{component} ({suffix})"));
        if !candidate.exists() {
            return Ok(candidate);
        }
    }
    bail!("Não foi possível encontrar um nome de pasta livre para o torrent.")
}
pub(crate) fn validate_component(s: &str) -> Result<()> {
    let stem = s
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.as_bytes()[3].is_ascii_digit())
        || matches!(
            stem.as_str(),
            "COM¹" | "COM²" | "COM³" | "LPT¹" | "LPT²" | "LPT³" | "CONIN$" | "CONOUT$"
        );
    if s.starts_with(' ')
        || s.encode_utf16().count() > 255
        || s.is_empty()
        || s == "."
        || s == ".."
        || s.ends_with(['.', ' '])
        || s.chars()
            .any(|c| c.is_control() || "<>:\"/\\|?*".contains(c))
        || reserved
    {
        bail!("Nome de arquivo incompatível com Windows: {s:?}");
    }
    Ok(())
}
fn validate_path(
    components: &[String],
    names: &mut std::collections::HashSet<String>,
    directories: &mut std::collections::HashSet<String>,
) -> Result<()> {
    if components.is_empty() {
        bail!("Caminho vazio.");
    }
    for component in components {
        validate_component(component)?;
    }
    let mut prefix = String::new();
    for (index, component) in components.iter().enumerate() {
        if index > 0 {
            prefix.push('/');
        }
        prefix.push_str(&component.to_lowercase());
        if index + 1 < components.len() {
            if names.contains(&prefix) {
                bail!("Conflito entre arquivo e pasta.");
            }
            directories.insert(prefix.clone());
        }
    }
    if directories.contains(&prefix) || !names.insert(prefix) {
        bail!("Caminhos conflitantes no torrent.");
    }
    Ok(())
}
#[cfg(test)]
#[test]
fn torrent_destination_uses_name_and_suffix_only_for_collision() {
    let root = std::env::temp_dir().join(format!(
        "flowdm-item08-name-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&root).unwrap();
    assert_eq!(
        torrent_destination_for_name(&root, "Sintel").unwrap(),
        root.join("Sintel")
    );
    std::fs::create_dir(root.join("Sintel")).unwrap();
    assert_eq!(
        torrent_destination_for_name(&root, "Sintel").unwrap(),
        root.join("Sintel (2)")
    );
    std::fs::create_dir(root.join("Sintel (2)")).unwrap();
    assert_eq!(
        torrent_destination_for_name(&root, "Sintel").unwrap(),
        root.join("Sintel (3)")
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn torrent_destination_sanitizes_windows_path_characters() {
    let root = std::env::temp_dir().join(format!(
        "flowdm-item08-sanitize-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&root).unwrap();
    let destination = torrent_destination_for_name(&root, "Sintel: movie").unwrap();
    assert_eq!(destination.file_name().unwrap(), "Sintel_ movie");
    assert_eq!(destination.parent(), Some(root.as_path()));
    std::fs::remove_dir_all(root).unwrap();
}

#[cfg(test)]
#[test]
fn rejects_path_conflicts_in_both_orders() {
    for paths in [
        vec![vec!["A"], vec!["a", "b"]],
        vec![vec!["a", "b"], vec!["A"]],
        vec![vec!["a", "B"], vec!["A", "b"]],
    ] {
        let mut names = std::collections::HashSet::new();
        let mut dirs = std::collections::HashSet::new();
        let first = paths[0].iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let second = paths[1].iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(validate_path(&first, &mut names, &mut dirs).is_ok());
        assert!(validate_path(&second, &mut names, &mut dirs).is_err());
    }
}

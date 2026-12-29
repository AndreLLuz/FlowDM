/// Name announced to trackers and peers. Deliberately without the
/// program version, to avoid fingerprinting the exact build.
pub(crate) const CLIENT_NAME: &str = "FlowDM";

/// Remove peer-address hints (`x.pe`) from a magnet link. They embed a
/// specific peer IP:port, go stale quickly and would otherwise be kept
/// in the local task index for as long as the task exists. All other
/// parameters (infohash, trackers, name, web seeds) are preserved, so
/// private trackers keep working.
pub(crate) fn sanitize_magnet_source(source: &str) -> String {
    if !is_magnet_source(source) {
        return source.to_owned();
    }
    let Some((head, query)) = source.split_once('?') else {
        return source.to_owned();
    };
    let kept: Vec<&str> = query
        .split('&')
        .filter(|param| {
            let key = param.split('=').next().unwrap_or("");
            !key.eq_ignore_ascii_case("x.pe")
        })
        .collect();
    format!("{head}?{}", kept.join("&"))
}

pub fn is_magnet_source(source: &str) -> bool {
    source
        .get(..7)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("magnet:"))
}
fn normalized_magnet_source(source: &str) -> String {
    if is_magnet_source(source) {
        format!("magnet:{}", &source[7..])
    } else {
        source.to_owned()
    }
}
pub fn is_torrent_source(source: &str) -> bool {
    is_magnet_source(source)
        || (Path::new(source).is_absolute()
            && Path::new(source)
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("torrent")))
}

/// Validate a source and return its v1 infohash in lowercase hexadecimal form.
pub fn torrent_info_hash(source: &str) -> Result<String> {
    if source.len() > 8192 || source.chars().any(char::is_control) {
        bail!("Origem inválida: o link ou caminho contém caracteres inválidos ou excede o limite.");
    }
    if is_magnet_source(source) {
        let normalized = normalized_magnet_source(source);
        let magnet = librqbit::Magnet::parse(&normalized)
            .context("Magnet inválido: confira o formato do link e o infohash.")?;
        return magnet.as_id20().map(|hash| hash.as_string()).ok_or_else(|| {
            if normalized.to_ascii_lowercase().contains("urn:btmh:") {
                anyhow::anyhow!("Magnet BitTorrent v2 ainda não é compatível nesta versão; use um link v1 ou híbrido.")
            } else {
                anyhow::anyhow!("Magnet inválido: é necessário um infohash BitTorrent v1.")
            }
        });
    }
    let path = Path::new(source);
    if !path.is_absolute() {
        bail!("Origem inválida: o caminho do arquivo .torrent precisa ser absoluto.");
    }
    if path
        .extension()
        .is_none_or(|ext| !ext.eq_ignore_ascii_case("torrent"))
    {
        bail!("Origem inválida: selecione um arquivo com extensão .torrent.");
    }
    let metadata = std::fs::metadata(path).map_err(|error| {
        anyhow::anyhow!("Arquivo torrent inválido: não foi possível abrir a origem ({error}).")
    })?;
    if !metadata.is_file() {
        bail!("Arquivo torrent inválido: a origem não é um arquivo.");
    }
    const MAX: u64 = 16 * 1024 * 1024;
    if metadata.len() > MAX {
        bail!("Metadados inválidos: o arquivo .torrent excede o limite de 16 MiB.");
    }
    let bytes = read_torrent_bounded(path)?;
    if bytes.is_empty() {
        bail!("Metadados inválidos: o arquivo .torrent está vazio.");
    }
    let parsed = librqbit::torrent_from_bytes(&bytes)
        .context("Metadados inválidos: o arquivo .torrent está malformado ou incompleto.")?;
    Ok(parsed.info_hash.as_string())
}
pub fn is_valid_info_hash(hash: &str) -> bool {
    hash.len() == 40 && hash.bytes().all(|b| b.is_ascii_hexdigit())
}
/// Resolve a task's v1 infohash using the persisted hash first, falling back to its source.
pub fn resolve_info_hash(source: &str, cached_hash: Option<&str>) -> Option<String> {
    cached_hash
        .filter(|hash| is_valid_info_hash(hash))
        .map(|hash| hash.to_ascii_lowercase())
        .or_else(|| torrent_info_hash(source).ok())
}
pub fn has_duplicate_info_hash(
    candidate_hash: &str,
    existing_hashes: impl IntoIterator<Item = String>,
) -> bool {
    !candidate_hash.is_empty()
        && existing_hashes
            .into_iter()
            .any(|existing| !existing.is_empty() && existing.eq_ignore_ascii_case(candidate_hash))
}

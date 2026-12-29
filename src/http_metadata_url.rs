fn valid_url_shape(url: &url::Url) -> bool {
    matches!(url.scheme(), "http" | "https")
        && url.host_str().is_some()
        && url.username().is_empty()
        && url.password().is_none()
        && !url.host_str().is_some_and(|host| host.contains('%'))
}

fn parse_probe_url(input: &str) -> Result<url::Url, MetadataError> {
    if input.is_empty() || input.len() > MAX_PROBE_URL_LEN || input.chars().any(|c| c.is_control())
    {
        return Err(MetadataError::InvalidUrl);
    }
    let mut url = url::Url::parse(input).map_err(|_| MetadataError::InvalidUrl)?;
    if !valid_url_shape(&url) {
        return Err(MetadataError::InvalidUrl);
    }
    url.set_fragment(None);
    if url.as_str().len() > MAX_PROBE_URL_LEN {
        return Err(MetadataError::InvalidUrl);
    }
    Ok(url)
}

/// Normaliza uma URL para uso como chave de cache/single-flight, removendo o
/// fragmento e preservando integralmente caminho e parametros de consulta.
pub fn normalize_probe_url(input: &str) -> Result<String, MetadataError> {
    Ok(parse_probe_url(input)?.to_string())
}

fn host_and_port(url: &url::Url) -> Result<(String, u16), MetadataError> {
    let host = url.host_str().ok_or(MetadataError::InvalidUrl)?;
    let port = url
        .port_or_known_default()
        .ok_or(MetadataError::InvalidUrl)?;
    Ok((host.to_owned(), port))
}

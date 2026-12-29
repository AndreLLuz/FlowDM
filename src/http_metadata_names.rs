fn first_valid_content_disposition(headers: &[String]) -> Option<&str> {
    headers.iter().find_map(|header| {
        let parsed = parse_content_disposition(header);
        let usable = parsed
            .filename_ext
            .as_deref()
            .and_then(sanitize_filename)
            .is_some()
            || parsed
                .filename
                .as_deref()
                .and_then(sanitize_filename)
                .is_some();
        usable.then_some(header.as_str())
    })
}

/// Um leaf de URL final so e considerado nome utilizavel quando tem extensao
/// curta, alfanumerica e com ao menos uma letra (ex.: `.iso`, `.pdf`, `.7z`).
/// Identificadores opacos como `/blob/8f3a2c` nao substituem a URL original.
pub fn final_url_has_usable_filename(url: &str) -> bool {
    let Some(name) = filename_from_url(url) else {
        return false;
    };
    let Some(extension) = extension_of(&name) else {
        return false;
    };
    !extension.is_empty()
        && extension.len() <= 16
        && extension.bytes().all(|b| b.is_ascii_alphanumeric())
        && extension.bytes().any(|b| b.is_ascii_alphabetic())
}

/// Resolve o nome sugerido a partir dos metadados coletados usando as regras
/// da etapa 1. Quando a URL final tem apenas um identificador opaco, a URL
/// original e preservada como fonte do nome. `DestinationState::Manual`
/// sempre retorna `None`.
pub fn resolve_filename(
    metadata: &HttpMetadata,
    original_url: &str,
    provided_filename: Option<&str>,
    destination: DestinationState,
) -> Option<String> {
    if destination == DestinationState::Manual {
        return None;
    }
    let content_disposition = first_valid_content_disposition(&metadata.content_disposition);
    let final_url =
        final_url_has_usable_filename(&metadata.final_url).then_some(metadata.final_url.as_str());
    let input = FilenameMetadata {
        content_disposition,
        content_type: metadata.content_type.as_deref(),
        final_url,
        original_url: Some(original_url),
        provided_filename,
    };
    let name = input.resolve(destination)?;
    crate::browser_bridge::valid_filename(&name).then_some(name)
}

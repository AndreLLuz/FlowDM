#[derive(Debug, Default)]
struct ParsedHeaders {
    content_disposition: Vec<String>,
    content_type: Option<String>,
    location: Option<String>,
}

fn parse_raw_headers(raw: &str) -> ParsedHeaders {
    let mut fields: Vec<(String, String)> = Vec::new();
    for line in raw.split("\r\n") {
        if line.is_empty() || line.starts_with("HTTP/") {
            continue;
        }
        if line.starts_with(' ') || line.starts_with('\t') {
            if let Some((_, value)) = fields.last_mut() {
                value.push(' ');
                value.push_str(line.trim());
            }
            continue;
        }
        if let Some((name, value)) = line.split_once(':') {
            fields.push((name.trim().to_ascii_lowercase(), value.trim().to_owned()));
        }
    }
    let mut parsed = ParsedHeaders::default();
    for (name, value) in fields {
        match name.as_str() {
            "content-disposition" if !value.is_empty() => {
                parsed.content_disposition.push(value);
            }
            "content-type" if parsed.content_type.is_none() && !value.is_empty() => {
                parsed.content_type = Some(value);
            }
            "location" if parsed.location.is_none() && !value.is_empty() => {
                parsed.location = Some(value);
            }
            _ => {}
        }
    }
    parsed
}

struct RawResponse {
    status: u16,
    headers: ParsedHeaders,
}

unsafe fn query_status(request: Handle) -> Result<u16, MetadataError> {
    let mut status = 0u32;
    let mut len = 4u32;
    let ok = WinHttpQueryHeaders(
        request,
        WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
        null(),
        (&mut status as *mut u32).cast(),
        &mut len,
        null_mut(),
    );
    if ok == 0 {
        let error = io::Error::last_os_error();
        if error.raw_os_error() == Some(ERROR_WINHTTP_HEADER_NOT_FOUND) {
            return Err(MetadataError::Internal);
        }
        return Err(map_win_error(error));
    }
    u16::try_from(status).map_err(|_| MetadataError::Internal)
}

unsafe fn query_raw_headers(
    request: Handle,
    max_header_bytes: usize,
) -> Result<String, MetadataError> {
    let words = (max_header_bytes / 2).saturating_add(1).max(1);
    let mut buffer = vec![0u16; words];
    let mut len = (buffer.len() * 2) as u32;
    let ok = WinHttpQueryHeaders(
        request,
        WINHTTP_QUERY_RAW_HEADERS_CRLF,
        null(),
        buffer.as_mut_ptr().cast(),
        &mut len,
        null_mut(),
    );
    if ok == 0 {
        let error = io::Error::last_os_error();
        if error.raw_os_error() == Some(ERROR_INSUFFICIENT_BUFFER) {
            return Err(MetadataError::HeaderTooLarge);
        }
        return Err(map_win_error(error));
    }
    let mut units = (len as usize / 2).min(buffer.len());
    while units > 0 && buffer[units - 1] == 0 {
        units -= 1;
    }
    if units.saturating_mul(2) > max_header_bytes.saturating_add(1) {
        return Err(MetadataError::HeaderTooLarge);
    }
    Ok(String::from_utf16_lossy(&buffer[..units]))
}

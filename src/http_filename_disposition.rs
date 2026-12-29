/// Interpreta um cabecalho `Content-Disposition`.
///
/// Aceita parametros com e sem aspas, escapes em strings entre aspas, `;`
/// dentro de aspas e nomes de parametros sem diferenciar maiusculas. Quando
/// `filename*` e valido, ele e mantido separado para ter prioridade sobre
/// `filename` na resolucao. Valores malformados sao ignorados.
pub fn parse_content_disposition(header: &str) -> ContentDisposition {
    let mut result = ContentDisposition::default();
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    let mut escaped = false;
    for c in header.chars() {
        if escaped {
            current.push(c);
            escaped = false;
            continue;
        }
        if in_quotes && c == '\\' {
            current.push(c);
            escaped = true;
            continue;
        }
        if c == '"' {
            in_quotes = !in_quotes;
            current.push(c);
            continue;
        }
        if c == ';' && !in_quotes {
            parts.push(std::mem::take(&mut current));
            continue;
        }
        current.push(c);
    }
    parts.push(current);
    let mut iter = parts.into_iter();
    result.disposition_type = iter.next().unwrap_or_default().trim().to_ascii_lowercase();
    for part in iter {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let Some((key, value)) = part.split_once('=') else {
            continue;
        };
        let key = key.trim().to_ascii_lowercase();
        let value = value.trim();
        match key.as_str() {
            "filename" if result.filename.is_none() => {
                if let Some(parsed) = parse_quoted_or_token(value) {
                    if !parsed.is_empty() {
                        result.filename = Some(parsed);
                    }
                }
            }
            "filename*" if result.filename_ext.is_none() => {
                if let Some(decoded) = decode_rfc5987(value) {
                    if !decoded.is_empty() {
                        result.filename_ext = Some(decoded);
                    }
                }
            }
            _ => {}
        }
    }
    result
}

/// Interpreta um valor `quoted-string` ou `token` de parametro.
fn parse_quoted_or_token(value: &str) -> Option<String> {
    let value = value.trim();
    if let Some(rest) = value.strip_prefix('"') {
        let mut out = String::new();
        let mut escaped = false;
        let mut closed = false;
        for c in rest.chars() {
            if escaped {
                out.push(c);
                escaped = false;
                continue;
            }
            if c == '\\' {
                escaped = true;
                continue;
            }
            if c == '"' {
                closed = true;
                break;
            }
            out.push(c);
        }
        if !closed || escaped {
            return None;
        }
        Some(out)
    } else {
        if value.contains('"') {
            return None;
        }
        Some(value.to_owned())
    }
}

/// Decodifica um valor `ext-value` do RFC 5987/6266:
/// `charset "'" [language] "'" value-chars`, com percent-encoding.
fn decode_rfc5987(value: &str) -> Option<String> {
    let value = value.trim();
    let value = value
        .strip_prefix('"')
        .and_then(|v| v.strip_suffix('"'))
        .unwrap_or(value);
    let first = value.find('\'')?;
    let charset = value[..first].trim().to_ascii_lowercase();
    let rest = &value[first + 1..];
    let second = rest.find('\'')?;
    let encoded = &rest[second + 1..];
    let decoded = percent_decode(encoded)?;
    match charset.as_str() {
        "utf-8" | "utf8" => String::from_utf8(decoded).ok(),
        "us-ascii" | "ascii" => {
            if decoded.iter().all(u8::is_ascii) {
                String::from_utf8(decoded).ok()
            } else {
                None
            }
        }
        "iso-8859-1" | "iso8859-1" | "latin1" => {
            Some(decoded.into_iter().map(char::from).collect())
        }
        _ => None,
    }
}

fn percent_decode(input: &str) -> Option<Vec<u8>> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hi = *bytes.get(i + 1)?;
            let lo = *bytes.get(i + 2)?;
            out.push(hex_value(hi)? * 16 + hex_value(lo)?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    Some(out)
}

fn hex_value(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

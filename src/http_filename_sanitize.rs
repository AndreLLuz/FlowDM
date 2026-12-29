/// Sanitiza um nome de arquivo para uso seguro no Windows.
///
/// - reduz caminhos ao ultimo componente (bloqueia path traversal);
/// - troca caracteres invalidos/controle por `_`;
/// - remove espacos e pontos nas pontas;
/// - prefixa `_` em nomes reservados do Windows (`CON`, `NUL`, `COM1`...);
/// - limita a [`MAX_FILENAME_BYTES`] bytes UTF-8 preservando a extensao e sem
///   quebrar caracteres multi-byte.
///
/// Retorna `None` quando nao sobra um nome utilizavel (vazio, `.`, `..` etc.).
pub fn sanitize_filename(raw: &str) -> Option<String> {
    if raw.is_empty() {
        return None;
    }
    let leaf = raw.rsplit(['/', '\\']).next()?;
    if leaf.is_empty() {
        return None;
    }
    let mut cleaned = String::with_capacity(leaf.len());
    for c in leaf.chars() {
        // Controles direcionais invisiveis podem fazer uma extensao executavel
        // parecer outra na interface. Preservar ZWJ/ZWNJ usados em escritas.
        let bidi_format = matches!(
            c,
            '\u{061C}' | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}'
                | '\u{2066}'..='\u{2069}'
        );
        if c.is_control()
            || bidi_format
            || matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
        {
            cleaned.push('_');
        } else {
            cleaned.push(c);
        }
    }
    let mut cleaned = cleaned.trim().to_owned();
    while cleaned.ends_with(['.', ' ']) {
        cleaned.pop();
    }
    if cleaned.is_empty() || cleaned == "." || cleaned == ".." {
        return None;
    }
    if is_windows_reserved(&cleaned) {
        cleaned.insert(0, '_');
    }
    let mut limited = truncate_filename(&cleaned, MAX_FILENAME_BYTES);
    while limited.ends_with(['.', ' ']) {
        limited.pop();
    }
    if limited.is_empty() {
        return None;
    }
    if is_windows_reserved(&limited) {
        limited.insert(0, '_');
        limited = truncate_filename(&limited, MAX_FILENAME_BYTES);
    }
    Some(limited)
}

fn is_windows_reserved(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or("").trim_end();
    let upper = stem.to_ascii_uppercase();
    if matches!(
        upper.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CLOCK$" | "CONIN$" | "CONOUT$"
    ) {
        return true;
    }
    let bytes = upper.as_bytes();
    if bytes.len() == 4
        && (upper.starts_with("COM") || upper.starts_with("LPT"))
        && (b'0'..=b'9').contains(&bytes[3])
    {
        return true;
    }
    matches!(
        upper.as_str(),
        "COM\u{00B9}"
            | "COM\u{00B2}"
            | "COM\u{00B3}"
            | "LPT\u{00B9}"
            | "LPT\u{00B2}"
            | "LPT\u{00B3}"
    )
}

fn truncate_filename(name: &str, max_bytes: usize) -> String {
    if name.len() <= max_bytes {
        return name.to_owned();
    }
    let extension = name.rfind('.').filter(|&dot| {
        dot > 0 && {
            let len = name.len() - dot;
            len > 1 && len <= MAX_EXTENSION_BYTES
        }
    });
    if let Some(dot) = extension {
        let ext = &name[dot..];
        let budget = max_bytes.saturating_sub(ext.len());
        if budget > 0 {
            let end = floor_char_boundary(&name[..dot], budget);
            let stem = name[..end].trim_end_matches([' ', '.']);
            if !stem.is_empty() {
                return format!("{stem}{ext}");
            }
        }
    }
    let end = floor_char_boundary(name, max_bytes);
    name[..end].trim_end_matches([' ', '.']).to_owned()
}

fn floor_char_boundary(text: &str, max: usize) -> usize {
    let mut index = max.min(text.len());
    while index > 0 && !text.is_char_boundary(index) {
        index -= 1;
    }
    index
}

/// Extensao do nome sanitizado (sem o ponto), se houver.
pub fn extension_of(name: &str) -> Option<&str> {
    let (stem, ext) = name.rsplit_once('.')?;
    if stem.is_empty() || ext.is_empty() {
        None
    } else {
        Some(ext)
    }
}

/// Indica nomes temporarios gerados pelo navegador que nao devem virar sugestao.
pub fn is_provisional_filename(name: &str) -> bool {
    let leaf = name.rsplit(['/', '\\']).next().unwrap_or(name).trim();
    let lower = leaf.to_ascii_lowercase();
    if lower.is_empty() {
        return false;
    }
    if let Some((_, ext)) = lower.rsplit_once('.') {
        if matches!(ext, "crdownload" | "part" | "tmp") {
            return true;
        }
    }
    lower.starts_with("unconfirmed ") && !lower.contains('.')
}

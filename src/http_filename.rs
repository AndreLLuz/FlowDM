//! Interpretacao de metadados HTTP para sugerir nomes de arquivo seguros.
//!
//! Camada pura e independente: nao faz requisicoes de rede, nao le arquivos e
//! nao altera o destino escolhido manualmente. A consulta HTTP (HEAD/GET) e a
//! integracao com a janela de confirmacao ficam para etapas posteriores.

/// Limite em bytes UTF-8 usado pelo restante do aplicativo para nomes de arquivo.
pub const MAX_FILENAME_BYTES: usize = 240;
/// Extensoes longas o bastante para nao serem tratadas como extensao preservavel.
const MAX_EXTENSION_BYTES: usize = 64;

/// Campos relevantes de `Content-Disposition` (RFC 6266) ja interpretados.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ContentDisposition {
    /// Tipo da disposicao em minusculas (`attachment`, `inline`, `form-data`...).
    pub disposition_type: String,
    /// Valor do parametro `filename` (aspas e escapes removidos, sem sanitizar).
    pub filename: Option<String>,
    /// Valor do parametro `filename*` decodificado conforme RFC 5987 (sem sanitizar).
    pub filename_ext: Option<String>,
}

/// Origem do nome fornecido pelo navegador/extensao.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DestinationState {
    /// O campo de destino ainda pode receber uma sugestao automatica.
    Automatic,
    /// O usuario editou o destino manualmente ou informou `--output`; nao substituir.
    Manual,
}

/// Metadados disponiveis para resolver o nome final. Todos sao opcionais e
/// podem vir de fontes diferentes; a prioridade esta documentada em [`resolve`].
#[derive(Debug, Clone, Copy, Default)]
pub struct FilenameMetadata<'a> {
    pub content_disposition: Option<&'a str>,
    pub content_type: Option<&'a str>,
    /// URL final (depois de redirecionamentos, quando conhecida).
    pub final_url: Option<&'a str>,
    /// URL original informada pelo usuario/navegador.
    pub original_url: Option<&'a str>,
    /// Nome ja proposto pelo navegador/extensao (`item.filename`), se houver.
    pub provided_filename: Option<&'a str>,
}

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

/// Mapeia `Content-Type` conhecido para uma extensao controlada.
///
/// Tipos genericos (`application/octet-stream`, `binary/octet-stream`) e tipos
/// desconhecidos retornam `None`: nunca sao evidencia suficiente para trocar
/// uma extensao existente. Parametros como `; charset=utf-8` sao ignorados.
pub fn mime_extension(content_type: &str) -> Option<&'static str> {
    let essence = content_type.split(';').next().unwrap_or("").trim();
    if essence.is_empty() {
        return None;
    }
    let lower = essence.to_ascii_lowercase();
    match lower.as_str() {
        "application/pdf" | "application/x-pdf" => Some("pdf"),
        "application/zip"
        | "application/x-zip"
        | "application/x-zip-compressed"
        | "multipart/x-zip" => Some("zip"),
        "application/vnd.rar" | "application/x-rar-compressed" | "application/x-rar" => Some("rar"),
        "application/x-7z-compressed" => Some("7z"),
        "application/x-tar" | "application/tar" => Some("tar"),
        "application/gzip" | "application/x-gzip" => Some("gz"),
        "application/x-bzip2" | "application/bzip2" => Some("bz2"),
        "application/x-xz" => Some("xz"),
        "application/zstd" | "application/x-zstd" => Some("zst"),
        "application/x-iso9660-image" | "application/x-cd-image" | "application/iso-image" => {
            Some("iso")
        }
        "application/vnd.microsoft.portable-executable"
        | "application/x-msdownload"
        | "application/x-msdos-program"
        | "application/x-dosexec"
        | "application/x-exe" => Some("exe"),
        "application/x-msi" | "application/x-ms-installer" | "application/vnd.microsoft.msi" => {
            Some("msi")
        }
        "application/vnd.android.package-archive" => Some("apk"),
        "application/msword" => Some("doc"),
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document" => Some("docx"),
        "application/vnd.ms-excel" => Some("xls"),
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet" => Some("xlsx"),
        "application/vnd.ms-powerpoint" => Some("ppt"),
        "application/vnd.openxmlformats-officedocument.presentationml.presentation" => Some("pptx"),
        "application/vnd.oasis.opendocument.text" => Some("odt"),
        "application/vnd.oasis.opendocument.spreadsheet" => Some("ods"),
        "application/epub+zip" => Some("epub"),
        "application/rtf" | "text/rtf" => Some("rtf"),
        "application/x-bittorrent" => Some("torrent"),
        "text/plain" => Some("txt"),
        "text/csv" | "application/csv" => Some("csv"),
        "text/html" => Some("html"),
        "application/xml" | "text/xml" => Some("xml"),
        "application/json" => Some("json"),
        "image/jpeg" | "image/jpg" => Some("jpg"),
        "image/png" => Some("png"),
        "image/gif" => Some("gif"),
        "image/webp" => Some("webp"),
        "image/bmp" | "image/x-ms-bmp" => Some("bmp"),
        "image/svg+xml" => Some("svg"),
        "image/tiff" => Some("tiff"),
        "image/x-icon" | "image/vnd.microsoft.icon" => Some("ico"),
        "audio/mpeg" | "audio/mp3" => Some("mp3"),
        "audio/mp4" | "audio/x-m4a" => Some("m4a"),
        "audio/wav" | "audio/x-wav" | "audio/wave" => Some("wav"),
        "audio/flac" | "audio/x-flac" => Some("flac"),
        "audio/ogg" | "application/ogg" => Some("ogg"),
        "audio/opus" => Some("opus"),
        "audio/aac" => Some("aac"),
        "audio/x-ms-wma" => Some("wma"),
        "video/mp4" => Some("mp4"),
        "video/x-m4v" => Some("m4v"),
        "video/x-matroska" => Some("mkv"),
        "video/webm" => Some("webm"),
        "video/quicktime" => Some("mov"),
        "video/x-msvideo" | "video/avi" => Some("avi"),
        "video/x-ms-wmv" => Some("wmv"),
        "video/mpeg" => Some("mpg"),
        "video/mp2t" => Some("ts"),
        "video/ogg" => Some("ogv"),
        _ => None,
    }
}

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

/// Extrai o nome sugerido pelo path de uma URL HTTP/HTTPS.
///
/// Decodifica percent-encoding, rejeita credenciais, caracteres de controle e
/// separadores codificados (`%2F`/`%5C`) antes de sanitizar. URLs sem path ou
/// terminadas em `/` retornam `None`.
pub fn filename_from_url(url: &str) -> Option<String> {
    let parsed = url::Url::parse(url).ok()?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return None;
    }
    if !parsed.username().is_empty() || parsed.password().is_some() || parsed.host_str().is_none() {
        return None;
    }
    let segment = parsed.path_segments()?.last()?;
    if segment.is_empty() {
        return None;
    }
    let decoded = percent_decode(segment)?;
    let decoded = String::from_utf8(decoded).ok()?;
    if decoded
        .chars()
        .any(|c| c.is_control() || c == '/' || c == '\\')
    {
        return None;
    }
    sanitize_filename(&decoded)
}

/// Aplica evidencia de `Content-Type` somente quando seguro:
/// - nome sem extensao recebe a extensao conhecida;
/// - extensao `.bin` generica pode ser trocada por extensao conhecida;
/// - qualquer outra extensao e preservada.
fn apply_content_type(name: String, content_type: Option<&str>) -> String {
    let Some(real_ext) = content_type.and_then(mime_extension) else {
        return name;
    };
    match extension_of(&name) {
        None => sanitize_filename(&format!("{name}.{real_ext}")).unwrap_or(name),
        Some(existing) if existing.eq_ignore_ascii_case("bin") => {
            let dot = name.len() - existing.len() - 1;
            let candidate = format!("{}.{real_ext}", &name[..dot]);
            sanitize_filename(&candidate).unwrap_or(name)
        }
        Some(_) => name,
    }
}

impl FilenameMetadata<'_> {
    /// Resolve o nome sugerido seguindo a prioridade:
    /// 1. `Content-Disposition` (`filename*` valido antes de `filename`);
    /// 2. nome fornecido pelo navegador/extensao, salvo se provisorio;
    /// 3. leaf da URL final;
    /// 4. leaf da URL original;
    /// e por fim aplica `Content-Type` apenas nas condicoes de [`apply_content_type`].
    ///
    /// Com [`DestinationState::Manual`] retorna sempre `None`: escolha manual do
    /// destino nunca e substituida.
    pub fn resolve(&self, destination: DestinationState) -> Option<String> {
        if destination == DestinationState::Manual {
            return None;
        }
        let mut base = None;
        if let Some(header) = self.content_disposition {
            let parsed = parse_content_disposition(header);
            if let Some(name) = parsed.filename_ext.as_deref().and_then(sanitize_filename) {
                base = Some(name);
            } else if let Some(name) = parsed.filename.as_deref().and_then(sanitize_filename) {
                base = Some(name);
            }
        }
        if base.is_none() {
            if let Some(name) = self.provided_filename {
                if !is_provisional_filename(name) {
                    base = sanitize_filename(name);
                }
            }
        }
        if base.is_none() {
            base = self.final_url.and_then(filename_from_url);
        }
        if base.is_none() {
            base = self.original_url.and_then(filename_from_url);
        }
        let base = base?;
        Some(apply_content_type(base, self.content_type))
    }
}

/// Escolha da categoria sugerida preservando selecao manual:
/// - escolha manual sempre prevalece;
/// - categoria ja alterada para outra diferente de Geral (0) e preservada;
/// - com Geral (0) selecionada automaticamente, aplica a classificacao do nome.
///
/// A categoria Geral continua usando a propria pasta Downloads (indices em
/// `crate::queues`).
pub fn category_suggestion(
    selected_category: usize,
    manual_selection: bool,
    classified_category: usize,
) -> usize {
    if manual_selection || selected_category != 0 || classified_category == 0 {
        selected_category
    } else {
        classified_category
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn automatic() -> DestinationState {
        DestinationState::Automatic
    }

    fn assert_safe(name: &str) {
        assert!(
            crate::browser_bridge::valid_filename(name),
            "nome sanitizado deve ser aceito pelo host: {name:?}"
        );
    }

    #[test]
    fn parses_quoted_and_unquoted_filenames() {
        let quoted = parse_content_disposition("attachment; filename=\"Relatorio Final.pdf\"");
        assert_eq!(quoted.disposition_type, "attachment");
        assert_eq!(quoted.filename.as_deref(), Some("Relatorio Final.pdf"));
        assert_eq!(quoted.filename_ext, None);

        let unquoted = parse_content_disposition("ATTACHMENT; FILENAME=relatorio.pdf; size=42");
        assert_eq!(unquoted.filename.as_deref(), Some("relatorio.pdf"));

        let semicolon = parse_content_disposition(
            "attachment; filename=\"a;b.txt\"; filename*=UTF-8''outro.txt",
        );
        assert_eq!(semicolon.filename.as_deref(), Some("a;b.txt"));
        assert_eq!(semicolon.filename_ext.as_deref(), Some("outro.txt"));

        let escaped = parse_content_disposition("inline; filename=\"say \\\"hi\\\".txt\"");
        assert_eq!(escaped.filename.as_deref(), Some("say \"hi\".txt"));
        assert_eq!(escaped.disposition_type, "inline");

        assert_eq!(
            parse_content_disposition("attachment; filename=\"sem-fechamento.pdf").filename,
            None
        );
    }

    #[test]
    fn decodes_rfc5987_utf8_and_prefers_filename_ext() {
        let parsed = parse_content_disposition(
            "attachment; filename=\"fallback.pdf\"; filename*=UTF-8''Relat%C3%B3rio%20Final.pdf",
        );
        assert_eq!(parsed.filename.as_deref(), Some("fallback.pdf"));
        assert_eq!(
            parsed.filename_ext.as_deref(),
            Some("Relat\u{00F3}rio Final.pdf")
        );

        let meta = FilenameMetadata {
            content_disposition: Some(
                "attachment; filename=\"fallback.pdf\"; filename*=utf-8'pt-BR'A%C3%A7%C3%A3o%20e%20Cora%C3%A7%C3%A3o.pdf",
            ),
            ..Default::default()
        };
        assert_eq!(
            meta.resolve(automatic()).as_deref(),
            Some("A\u{00E7}\u{00E3}o e Cora\u{00E7}\u{00E3}o.pdf")
        );
    }

    #[test]
    fn rfc5987_falls_back_to_filename_when_ext_value_is_invalid() {
        let bad_percent = FilenameMetadata {
            content_disposition: Some(
                "attachment; filename=\"ok.pdf\"; filename*=UTF-8''bad%ZZ.pdf",
            ),
            ..Default::default()
        };
        assert_eq!(bad_percent.resolve(automatic()).as_deref(), Some("ok.pdf"));

        let bad_charset = FilenameMetadata {
            content_disposition: Some(
                "attachment; filename=\"ok.pdf\"; filename*=x-unknown''outro.pdf",
            ),
            ..Default::default()
        };
        assert_eq!(bad_charset.resolve(automatic()).as_deref(), Some("ok.pdf"));

        let latin1 = FilenameMetadata {
            content_disposition: Some("attachment; filename*=ISO-8859-1''caf%E9.pdf"),
            ..Default::default()
        };
        assert_eq!(
            latin1.resolve(automatic()).as_deref(),
            Some("caf\u{00E9}.pdf")
        );
    }

    #[test]
    fn preserves_accents_and_unicode_names() {
        let accents = FilenameMetadata {
            content_disposition: Some(
                "attachment; filename=\"A\u{00E7}\u{00E3}o e Cora\u{00E7}\u{00E3}o.pdf\"",
            ),
            ..Default::default()
        };
        assert_eq!(
            accents.resolve(automatic()).as_deref(),
            Some("A\u{00E7}\u{00E3}o e Cora\u{00E7}\u{00E3}o.pdf")
        );

        for name in [
            "日本語ファイル.pdf",
            "résumé – café.iso",
            "🚀_foguete.zip",
            "Ελληνικά.txt",
            "ملف.pdf",
        ] {
            let header = format!("attachment; filename=\"{name}\"");
            let meta = FilenameMetadata {
                content_disposition: Some(&header),
                ..Default::default()
            };
            let resolved = meta.resolve(automatic()).expect(name);
            assert_eq!(resolved, name);
            assert_safe(&resolved);
        }

        let encoded = FilenameMetadata {
            content_disposition: Some(
                "attachment; filename*=UTF-8''%E6%96%87%E4%BB%B6%E5%90%8D.pdf",
            ),
            ..Default::default()
        };
        assert_eq!(encoded.resolve(automatic()).as_deref(), Some("文件名.pdf"));

        let mime_ext = FilenameMetadata {
            provided_filename: Some("relatório final"),
            content_type: Some("application/pdf"),
            ..Default::default()
        };
        assert_eq!(
            mime_ext.resolve(automatic()).as_deref(),
            Some("relatório final.pdf")
        );
    }

    #[test]
    fn sanitizes_malicious_paths_and_invalid_characters() {
        assert_eq!(
            sanitize_filename("../../evil.exe").as_deref(),
            Some("evil.exe")
        );
        assert_eq!(
            sanitize_filename("..\\..\\evil.exe").as_deref(),
            Some("evil.exe")
        );
        assert_eq!(
            sanitize_filename("C:\\Windows\\System32\\evil.dll").as_deref(),
            Some("evil.dll")
        );
        assert_eq!(sanitize_filename("/etc/passwd").as_deref(), Some("passwd"));
        assert_eq!(
            sanitize_filename("file.exe:payload").as_deref(),
            Some("file.exe_payload")
        );
        assert_eq!(
            sanitize_filename("relatorio:final?.pdf").as_deref(),
            Some("relatorio_final_.pdf")
        );
        assert_eq!(
            sanitize_filename("a\u{0000}b\nc.txt").as_deref(),
            Some("a_b_c.txt")
        );
        assert_eq!(
            sanitize_filename("  arquivo.pdf  ").as_deref(),
            Some("arquivo.pdf")
        );
        assert_eq!(
            sanitize_filename("arquivo.pdf. . ").as_deref(),
            Some("arquivo.pdf")
        );

        for bad in ["", ".", "..", "...", "../", "..\\", "pasta/", "C:\\"] {
            assert_eq!(sanitize_filename(bad), None, "{bad:?}");
        }

        let encoded_traversal = FilenameMetadata {
            content_disposition: Some("attachment; filename*=UTF-8''..%2F..%2Fsegredo%2Fevil.exe"),
            ..Default::default()
        };
        assert_eq!(
            encoded_traversal.resolve(automatic()).as_deref(),
            Some("evil.exe")
        );

        let dir_only_dp = FilenameMetadata {
            content_disposition: Some("attachment; filename=\"..\""),
            final_url: Some("https://example.test/downloads/real.iso"),
            ..Default::default()
        };
        assert_eq!(
            dir_only_dp.resolve(automatic()).as_deref(),
            Some("real.iso")
        );

        for original in [
            "../../evil.exe",
            "..\\..\\evil.exe",
            "C:\\Windows\\System32\\evil.dll",
            "file.exe:payload",
        ] {
            let name = sanitize_filename(original).unwrap();
            assert!(!name.contains('/') && !name.contains('\\') && !name.contains(':'));
            assert!(!name.contains(".."));
            assert_safe(&name);
        }

        let from_url = FilenameMetadata {
            original_url: Some("https://example.test/a%2Fb.iso"),
            ..Default::default()
        };
        assert_eq!(from_url.resolve(automatic()), None);
    }

    #[test]
    fn strips_bidi_spoofing_without_breaking_joiner_scripts() {
        for mark in [
            '\u{061C}', '\u{200E}', '\u{200F}', '\u{202A}', '\u{202B}', '\u{202C}', '\u{202D}',
            '\u{202E}', '\u{2066}', '\u{2067}', '\u{2068}', '\u{2069}',
        ] {
            let input = format!("arquivo{mark}gpj.exe");
            let out = sanitize_filename(&input).unwrap();
            assert_eq!(out, "arquivo_gpj.exe", "bidi mark U+{:04X}", mark as u32);
            assert_safe(&out);
        }
        for joiner in ['\u{200C}', '\u{200D}'] {
            let input = format!("escrita{joiner}local.pdf");
            assert_eq!(sanitize_filename(&input).as_deref(), Some(input.as_str()));
        }
        let spoofed = FilenameMetadata {
            content_disposition: Some("attachment; filename=\"foto\u{202E}gpj.exe\""),
            ..Default::default()
        };
        assert_eq!(
            spoofed.resolve(automatic()).as_deref(),
            Some("foto_gpj.exe")
        );
    }

    #[test]
    fn sanitizes_reserved_windows_names() {
        for (input, expected) in [
            ("CON", "_CON"),
            ("con.txt", "_con.txt"),
            ("PRN.log", "_PRN.log"),
            ("AUX", "_AUX"),
            ("NUL.bin", "_NUL.bin"),
            ("COM0", "_COM0"),
            ("com0.exe", "_com0.exe"),
            ("COM1", "_COM1"),
            ("com9.txt", "_com9.txt"),
            ("LPT0", "_LPT0"),
            ("lpt0.iso", "_lpt0.iso"),
            ("LPT1", "_LPT1"),
            ("lpt9.iso", "_lpt9.iso"),
            ("CLOCK$", "_CLOCK$"),
            ("CONIN$.txt", "_CONIN$.txt"),
            ("CONOUT$", "_CONOUT$"),
            ("CON .txt", "_CON .txt"),
            ("COM\u{00B9}.txt", "_COM\u{00B9}.txt"),
        ] {
            let out = sanitize_filename(input).unwrap_or_else(|| panic!("{input}"));
            assert_eq!(out, expected, "{input}");
            assert_safe(&out);
            assert!(!is_windows_reserved(&out));
        }

        let meta = FilenameMetadata {
            content_disposition: Some("attachment; filename=\"CON.txt\""),
            ..Default::default()
        };
        assert_eq!(meta.resolve(automatic()).as_deref(), Some("_CON.txt"));
    }

    #[test]
    fn enforces_filename_length_limit_preserving_extension() {
        let ascii = format!("{}.pdf", "a".repeat(300));
        let out = sanitize_filename(&ascii).unwrap();
        assert_eq!(out.len(), MAX_FILENAME_BYTES);
        assert!(out.ends_with(".pdf"));
        assert_eq!(out.matches('.').count(), 1);
        assert_safe(&out);

        let unicode = format!("{}.iso", "\u{00E9}".repeat(200));
        let out = sanitize_filename(&unicode).unwrap();
        assert!(out.len() <= MAX_FILENAME_BYTES);
        assert!(out.ends_with(".iso"));
        assert!(out.starts_with('\u{00E9}'));
        assert_safe(&out);

        let no_extension = "b".repeat(500);
        let out = sanitize_filename(&no_extension).unwrap();
        assert_eq!(out.len(), MAX_FILENAME_BYTES);
        assert!(out.chars().all(|c| c == 'b'));

        let mixed = format!("{}.pdf", "文".repeat(100));
        let out = sanitize_filename(&mixed).unwrap();
        assert!(out.len() <= MAX_FILENAME_BYTES);
        assert!(out.ends_with(".pdf"));
        assert_safe(&out);

        let long_with_mime = FilenameMetadata {
            provided_filename: Some(&"a".repeat(MAX_FILENAME_BYTES)),
            content_type: Some("application/pdf"),
            ..Default::default()
        };
        let out = long_with_mime.resolve(automatic()).unwrap();
        assert_eq!(out.len(), MAX_FILENAME_BYTES);
        assert!(out.ends_with(".pdf"));
        assert_safe(&out);

        let exact_limit = format!("{}.pdf", "x".repeat(236));
        assert_eq!(exact_limit.len(), MAX_FILENAME_BYTES);
        let meta = FilenameMetadata {
            provided_filename: Some(&exact_limit),
            ..Default::default()
        };
        assert_eq!(
            meta.resolve(automatic()).as_deref(),
            Some(exact_limit.as_str())
        );
    }

    #[test]
    fn mime_mapping_is_controlled_and_generic_types_are_not_evidence() {
        for (mime, expected) in [
            ("application/pdf", Some("pdf")),
            ("application/pdf; charset=binary", Some("pdf")),
            ("APPLICATION/ZIP", Some("zip")),
            ("application/x-rar-compressed", Some("rar")),
            ("application/x-7z-compressed", Some("7z")),
            ("application/x-iso9660-image", Some("iso")),
            ("application/vnd.microsoft.portable-executable", Some("exe")),
            ("application/x-msdownload", Some("exe")),
            ("application/x-msi", Some("msi")),
            ("application/vnd.android.package-archive", Some("apk")),
            ("image/jpeg", Some("jpg")),
            ("image/png", Some("png")),
            ("image/webp", Some("webp")),
            ("audio/mpeg", Some("mp3")),
            ("audio/mp4", Some("m4a")),
            ("audio/flac", Some("flac")),
            ("video/mp4", Some("mp4")),
            ("video/webm", Some("webm")),
            ("video/x-matroska", Some("mkv")),
            ("text/plain; charset=utf-8", Some("txt")),
            ("text/csv", Some("csv")),
            ("application/json", Some("json")),
            ("application/epub+zip", Some("epub")),
            ("application/octet-stream", None),
            ("binary/octet-stream", None),
            ("application/x-unknown", None),
            ("application/x-msdownload-x", None),
            ("text/x-unknown", None),
            ("", None),
            ("   ", None),
        ] {
            assert_eq!(mime_extension(mime), expected, "{mime}");
        }
    }

    #[test]
    fn applies_known_mime_only_when_missing_or_generic_bin() {
        let baseline = |name: &'static str, mime: &'static str| {
            FilenameMetadata {
                provided_filename: Some(name),
                content_type: Some(mime),
                ..Default::default()
            }
            .resolve(automatic())
        };
        assert_eq!(
            baseline("arquivo", "application/pdf").as_deref(),
            Some("arquivo.pdf")
        );
        assert_eq!(
            baseline("arquivo", "application/octet-stream").as_deref(),
            Some("arquivo")
        );
        assert_eq!(
            baseline("arquivo", "application/x-unknown").as_deref(),
            Some("arquivo")
        );

        assert_eq!(
            baseline("ubuntu.iso", "application/pdf").as_deref(),
            Some("ubuntu.iso")
        );
        assert_eq!(
            baseline("Ubuntu.ISO", "application/zip").as_deref(),
            Some("Ubuntu.ISO")
        );
        assert_eq!(
            baseline("archive.tar.gz", "application/pdf").as_deref(),
            Some("archive.tar.gz")
        );
        assert_eq!(
            baseline("documento.pdf", "application/octet-stream").as_deref(),
            Some("documento.pdf")
        );
        assert_eq!(
            baseline("foto.jpeg", "image/png").as_deref(),
            Some("foto.jpeg")
        );

        assert_eq!(
            baseline("arquivo.bin", "application/pdf").as_deref(),
            Some("arquivo.pdf")
        );
        assert_eq!(
            baseline("ARQUIVO.BIN", "image/jpeg").as_deref(),
            Some("ARQUIVO.jpg")
        );
        assert_eq!(
            baseline("download.Bin", "application/x-iso9660-image").as_deref(),
            Some("download.iso")
        );
        assert_eq!(
            baseline("arquivo.bin", "application/octet-stream").as_deref(),
            Some("arquivo.bin")
        );
        assert_eq!(
            baseline("arquivo.bin", "application/x-unknown").as_deref(),
            Some("arquivo.bin")
        );
        assert_eq!(baseline("arquivo.bin", "").as_deref(), Some("arquivo.bin"));
    }

    #[test]
    fn resolves_sources_by_priority() {
        let final_first = FilenameMetadata {
            final_url: Some("https://cdn.example.test/arquivo.pdf?token=abc"),
            original_url: Some("https://example.test/antigo/velho.zip"),
            ..Default::default()
        };
        assert_eq!(
            final_first.resolve(automatic()).as_deref(),
            Some("arquivo.pdf")
        );

        let provided_beats_url = FilenameMetadata {
            provided_filename: Some("relatorio.pdf"),
            final_url: Some("https://cdn.example.test/arquivo.zip"),
            ..Default::default()
        };
        assert_eq!(
            provided_beats_url.resolve(automatic()).as_deref(),
            Some("relatorio.pdf")
        );

        let cd_beats_provided_and_url = FilenameMetadata {
            content_disposition: Some("attachment; filename=\"servidor.pdf\""),
            provided_filename: Some("navegador.zip"),
            final_url: Some("https://cdn.example.test/arquivo.iso"),
            ..Default::default()
        };
        assert_eq!(
            cd_beats_provided_and_url.resolve(automatic()).as_deref(),
            Some("servidor.pdf")
        );

        let provisional = FilenameMetadata {
            provided_filename: Some("Unconfirmed 123456.crdownload"),
            final_url: Some("https://cdn.example.test/ubuntu.iso"),
            ..Default::default()
        };
        assert_eq!(
            provisional.resolve(automatic()).as_deref(),
            Some("ubuntu.iso")
        );

        let provisional_part = FilenameMetadata {
            provided_filename: Some("C:\\Downloads\\arquivo.pdf.part"),
            original_url: Some("https://example.test/arquivo.pdf"),
            ..Default::default()
        };
        assert_eq!(
            provisional_part.resolve(automatic()).as_deref(),
            Some("arquivo.pdf")
        );

        let provisional_without_url = FilenameMetadata {
            provided_filename: Some("Unconfirmed 77.crdownload"),
            ..Default::default()
        };
        assert_eq!(provisional_without_url.resolve(automatic()), None);

        assert!(is_provisional_filename("Unconfirmed 123.crdownload"));
        assert!(is_provisional_filename(
            "C:\\Users\\x\\Unconfirmed 9.crdownload"
        ));
        assert!(is_provisional_filename("arquivo.pdf.part"));
        assert!(is_provisional_filename("arquivo.tmp"));
        assert!(!is_provisional_filename("arquivo.pdf"));
        assert!(!is_provisional_filename("arquivo.bin"));
    }

    #[test]
    fn extracts_filenames_from_urls_safely() {
        assert_eq!(
            filename_from_url("https://example.org/ubuntu%2026.iso?token=abc").as_deref(),
            Some("ubuntu 26.iso")
        );
        assert_eq!(
            filename_from_url("https://example.org/releases/Windows11.iso?t=123#frag").as_deref(),
            Some("Windows11.iso")
        );
        assert_eq!(
            filename_from_url("http://example.org/path/a.zip#fragment").as_deref(),
            Some("a.zip")
        );
        for url in [
            "https://example.org/",
            "https://example.org/baixar/",
            "https://example.org/a%2Fb.iso",
            "https://example.org/a%5Cb.iso",
            "https://example.org/%2e%2e",
            "https://example.org/abc%00.pdf",
            "https://example.org/a%XY.txt",
            "https://user@example.org/file.bin",
            "https://user:pass@example.org/file.bin",
            "ftp://example.org/file.zip",
            "file:///C:/file.zip",
            "magnet:?xt=urn:btih:abc",
        ] {
            assert_eq!(filename_from_url(url), None, "{url}");
        }
    }

    #[test]
    fn preserves_manual_destination_and_category_choices() {
        let complete = FilenameMetadata {
            content_disposition: Some("attachment; filename=\"servidor.pdf\""),
            content_type: Some("application/pdf"),
            final_url: Some("https://cdn.example.test/arquivo.pdf"),
            original_url: Some("https://example.test/baixar"),
            provided_filename: Some("arquivo.bin"),
        };
        assert_eq!(
            complete.resolve(DestinationState::Manual),
            None,
            "destino editado manualmente nao pode ser substituido"
        );
        assert!(complete.resolve(automatic()).is_some());

        assert_eq!(category_suggestion(0, true, 4), 0);
        assert_eq!(category_suggestion(3, true, 2), 3);
        assert_eq!(category_suggestion(0, false, 4), 4);
        assert_eq!(category_suggestion(0, false, 0), 0);
        assert_eq!(category_suggestion(2, false, 4), 2);

        assert_eq!(crate::queues::classify("ubuntu-24.04.iso"), 0);
        assert_eq!(crate::queues::classify("DISK.ISO"), 0);
        let downloads = Path::new("downloads");
        assert_eq!(
            crate::queues::category_default_folder(downloads, 0),
            downloads
        );
    }

    #[test]
    fn resolved_names_remain_valid_for_unique_destination_logic() {
        let metas = [
            FilenameMetadata {
                content_disposition: Some("attachment; filename=\"../../CON.bin\""),
                content_type: Some("image/jpeg"),
                ..Default::default()
            },
            FilenameMetadata {
                original_url: Some("https://example.test/baixar/iso"),
                content_type: Some("application/x-iso9660-image"),
                ..Default::default()
            },
            FilenameMetadata {
                provided_filename: Some("Unconfirmed 5.crdownload"),
                content_type: Some("application/pdf"),
                original_url: Some("https://example.test/baixar/iso"),
                ..Default::default()
            },
        ];
        for meta in metas {
            let name = meta.resolve(automatic()).expect("nome resolvido");
            assert_safe(&name);
            assert!(name.len() <= MAX_FILENAME_BYTES);
        }
        assert_eq!(metas[0].resolve(automatic()).as_deref(), Some("_CON.jpg"));
        assert_eq!(metas[1].resolve(automatic()).as_deref(), Some("iso.iso"));
        assert_eq!(metas[2].resolve(automatic()).as_deref(), Some("iso.pdf"));
    }
}

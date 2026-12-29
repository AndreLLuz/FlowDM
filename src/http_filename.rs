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

include!("http_filename_disposition.rs");

include!("http_filename_mime.rs");

include!("http_filename_sanitize.rs");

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

include!("http_filename_tests.rs");

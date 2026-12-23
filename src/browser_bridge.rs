//! Native Messaging v0.1.2: host independente e canal local de integracao.
//! Nenhuma URL recebida sera executada por shell ou baixada automaticamente.
use serde_json::{json, Value};
use std::process::{Command, Stdio};
use std::{
    io::{self, Read, Write},
    path::Path,
};
pub const MAX_MESSAGE: usize = 65536;
pub const MAX_URL: usize = 8192;
const OFFICIAL_ORIGIN: &str = "chrome-extension://hoijmklneijgogldgnhekipgponlhpph/";
/// Tempo maximo para o FlowDM recem-iniciado abrir a confirmacao e aceitar a URL.
/// A extensao so cancela o download do navegador depois de `ok:true`; em timeout o
/// navegador retoma o download.
#[cfg(windows)]
pub const HOST_START_TIMEOUT: std::time::Duration = std::time::Duration::from_millis(12000);

#[cfg(windows)]
enum WaitOutcome {
    Delivered,
    Busy,
    Exited,
    TimedOut,
}

#[cfg(windows)]
fn wait_for_delivery<F, E>(
    mut probe: F,
    mut has_exited: E,
    timeout: std::time::Duration,
) -> WaitOutcome
where
    F: FnMut() -> crate::browser_ipc::ForwardResult,
    E: FnMut() -> bool,
{
    use crate::browser_ipc::ForwardResult;
    use std::time::{Duration, Instant};
    let deadline = Instant::now() + timeout;
    let mut exited_at: Option<Instant> = None;
    loop {
        std::thread::sleep(Duration::from_millis(120));
        match probe() {
            ForwardResult::Delivered => return WaitOutcome::Delivered,
            ForwardResult::Busy => return WaitOutcome::Busy,
            ForwardResult::NotRunning => {}
        }
        if exited_at.is_none() && has_exited() {
            exited_at = Some(Instant::now());
        }
        // Se o processo iniciado saiu (ex.: outra instancia venceu a corrida) ainda
        // damos uma janela curta para a instancia existente aparecer antes de falhar.
        if let Some(at) = exited_at {
            if at.elapsed() >= Duration::from_millis(2000) {
                return match probe() {
                    ForwardResult::Delivered => WaitOutcome::Delivered,
                    ForwardResult::Busy => WaitOutcome::Busy,
                    ForwardResult::NotRunning => WaitOutcome::Exited,
                };
            }
        }
        if Instant::now() >= deadline {
            return WaitOutcome::TimedOut;
        }
    }
}

#[cfg(windows)]
fn deliver_to_app(
    executable: &Path,
    url: &str,
    filename: Option<&str>,
    timeout: std::time::Duration,
) -> Value {
    use crate::browser_ipc::{forward_download, ForwardResult};
    let delivered = json!({"ok":true,"status":"janela de confirmacao solicitada"});
    let busy = json!({
        "ok":false,
        "error":"FlowDM ocupado; feche a janela de confirmacao e tente novamente"
    });
    match forward_download(url, filename) {
        ForwardResult::Delivered => return delivered,
        ForwardResult::Busy => return busy,
        ForwardResult::NotRunning => {}
    }
    // Instancia fechada: inicia sem passar a URL por argumento e so responde ok
    // depois que o proprio aplicativo confirmar a entrega pela janela de dialogo.
    // A GUI nao herda stdio do host: o protocolo Native Messaging e exclusivo do host.
    // O marcador identifica copias iniciadas pelo host: se outra copia vencer a
    // corrida do mutex, ela encerra em silencio sem roubar o foco da confirmacao.
    let Ok(mut child) = Command::new(executable)
        .arg("--host-spawn")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    else {
        return json!({"ok":false,"error":"nao foi possivel abrir o FlowDM"});
    };
    let outcome = wait_for_delivery(
        || forward_download(url, filename),
        || matches!(child.try_wait(), Ok(Some(_))),
        timeout,
    );
    match outcome {
        WaitOutcome::Delivered => delivered,
        WaitOutcome::Busy => busy,
        WaitOutcome::Exited => json!({
            "ok":false,
            "error":"O FlowDM nao abriu a janela de confirmacao; o download continua no navegador"
        }),
        WaitOutcome::TimedOut => {
            if matches!(child.try_wait(), Ok(None)) {
                let _ = child.kill();
                let _ = child.wait();
            }
            json!({
                "ok":false,
                "error":"Tempo esgotado aguardando o FlowDM; o download continua no navegador"
            })
        }
    }
}
pub fn valid_origin(origin: &str) -> bool {
    let Some(id) = origin
        .strip_prefix("chrome-extension://")
        .and_then(|s| s.strip_suffix('/'))
    else {
        return false;
    };
    id.len() == 32 && id.bytes().all(|b| (b'a'..=b'p').contains(&b))
}
/// Only a leaf name may cross the browser/host boundary, never a path.
pub fn valid_filename(name: &str) -> bool {
    if name.is_empty()
        || name.len() > 240
        || name.ends_with(['.', ' '])
        || name
            .chars()
            .any(|c| c.is_control() || matches!(c, '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}') || "<>:\"/\\|?*".contains(c))
    {
        return false;
    }
    let stem = name
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    !["CON", "PRN", "AUX", "NUL", "CLOCK$", "CONIN$", "CONOUT$"].contains(&stem.as_str())
        && !stem.strip_prefix("COM").or_else(|| stem.strip_prefix("LPT"))
            .is_some_and(|suffix| matches!(suffix, "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"))
}
pub fn valid_url(input: &str) -> bool {
    if input.is_empty() || input.len() > MAX_URL || input.chars().any(|c| c.is_control() || c == '\\') || input.trim() != input {
        return false;
    }
    let Ok(url) = url::Url::parse(input) else {
        return false;
    };
    matches!(url.scheme(), "http" | "https")
        && url.host_str().is_some()
        && url.username().is_empty()
        && url.password().is_none()
        && !url.host_str().is_some_and(|h| h.contains('%'))
}
pub fn validate_local_payload(value: &Value) -> Option<(&str, Option<&str>)> {
    let object = value.as_object()?;
    if object.keys().any(|key| !matches!(key.as_str(), "url" | "filename")) { return None; }
    let url = object.get("url")?.as_str()?;
    if !valid_url(url) { return None; }
    let filename = match object.get("filename") {
        Some(value) => Some(value.as_str().filter(|name| valid_filename(name))?),
        None => None,
    };
    Some((url, filename))
}

pub fn process_message(
    message: &Value,
    origin: &str,
    approved: &[String],
    executable: &Path,
) -> Value {
    if origin != OFFICIAL_ORIGIN || !valid_origin(origin) || !approved.iter().any(|o| o == origin) {
        return json!({"ok":false,"error":"origem nao autorizada"});
    }
    let Some(obj) = message.as_object() else {
        return json!({"ok":false,"error":"mensagem invalida"});
    };
    if obj.get("version").and_then(Value::as_u64) != Some(1) {
        return json!({"ok":false,"error":"protocolo invalido"});
    }
    match obj.get("type").and_then(Value::as_str) {
        Some("hello") if obj.len() == 2 => {
            json!({"ok":true,"version":1,"app":"FlowDM","release":env!("CARGO_PKG_VERSION")})
        }
        Some("getCaptureRules") if obj.len() == 2 => {
            match crate::browser_rules::read_for_host() {
                Ok((rules, exists)) => json!({"ok":true,"exists":exists,"rules":{
                    "excluded_hosts":rules.excluded_hosts,"excluded_url_patterns":rules.excluded_url_patterns,
                    "excluded_extensions":rules.excluded_extensions,"file_extensions":rules.file_extensions,
                    "media_extensions":rules.media_extensions,"minimum_size_mb":rules.minimum_size_mb,
                    "auto_capture":rules.auto_capture,"capture_files":rules.capture_files,"capture_media":rules.capture_media
                }}),
                Err(error) => json!({"ok":false,"error":format!("regras de captura indisponiveis: {error}")}),
            }
        }
        Some("saveCaptureRules") if obj.len() == 4 && obj.contains_key("rules") && obj.contains_key("expected") => {
            const RULE_KEYS: &[&str] = &["excluded_hosts","excluded_url_patterns","excluded_extensions","file_extensions","media_extensions","minimum_size_mb","auto_capture","capture_files","capture_media"];
            if !obj["rules"].as_object().is_some_and(|rules| rules.len() == RULE_KEYS.len() && rules.keys().all(|key| RULE_KEYS.contains(&key.as_str()))) {
                return json!({"ok":false,"error":"campos de regras invalidos"});
            }
            if !obj["expected"].as_object().is_some_and(|rules| rules.len() == RULE_KEYS.len() && rules.keys().all(|key| RULE_KEYS.contains(&key.as_str()))) {
                return json!({"ok":false,"error":"campos de regras de origem invalidos"});
            }
            let rules: crate::browser_rules::BrowserExclusions = match serde_json::from_value(obj["rules"].clone()) {
                Ok(rules) => rules,
                Err(_) => return json!({"ok":false,"error":"formato de regras invalido"}),
            };
            if let Err(error) = crate::browser_rules::validate_capture_rules(&rules) {
                return json!({"ok":false,"error":error});
            }
            let expected: crate::browser_rules::BrowserExclusions = match serde_json::from_value(obj["expected"].clone()) {
                Ok(expected) => expected,
                Err(_) => return json!({"ok":false,"error":"formato de regras de origem invalido"}),
            };
            if let Err(error) = crate::browser_rules::validate_capture_rules(&expected) {
                return json!({"ok":false,"error":format!("regras de origem invalidas: {error}")});
            }
            let (current, _) = match crate::browser_rules::read_for_host() {
                Ok(current) => current,
                Err(error) => return json!({"ok":false,"error":format!("regras atuais indisponiveis: {error}")}),
            };
            if !crate::browser_rules::capture_settings_equal(&current, &expected) {
                return json!({"ok":false,"conflict":true,"error":"As regras mudaram em outra janela. Recarregue antes de salvar."});
            }
            match crate::browser_rules::write_if_unchanged(&expected, &rules) {
                Ok(()) => json!({"ok":true,"rules":{
                    "excluded_hosts":rules.excluded_hosts,"excluded_url_patterns":rules.excluded_url_patterns,
                    "excluded_extensions":rules.excluded_extensions,"file_extensions":rules.file_extensions,
                    "media_extensions":rules.media_extensions,"minimum_size_mb":rules.minimum_size_mb,
                    "auto_capture":rules.auto_capture,"capture_files":rules.capture_files,"capture_media":rules.capture_media
                }}),
                Err(error) => json!({"ok":false,"error":format!("nao foi possivel salvar regras: {error}")}),
            }
        }
        Some("download") if (3..=5).contains(&obj.len()) => {
            if obj
                .keys()
                .any(|k| !["version", "type", "url", "filename", "automatic"].contains(&k.as_str()))
            {
                return json!({"ok":false,"error":"campos nao permitidos"});
            }
            let automatic = match obj.get("automatic") {
                None => false,
                Some(Value::Bool(value)) => *value,
                Some(_) => return json!({"ok":false,"error":"campo automatic invalido"}),
            };
            let filename = obj.get("filename").and_then(Value::as_str);
            if obj.contains_key("filename") && !filename.is_some_and(valid_filename) {
                return json!({"ok":false,"error":"nome de arquivo invalido"});
            }
            let Some(url) = obj.get("url").and_then(Value::as_str) else {
                return json!({"ok":false,"error":"URL ausente"});
            };
            if !valid_url(url) {
                return json!({"ok":false,"error":"URL HTTP/HTTPS invalida"});
            }
            if automatic && !crate::browser_rules::automatic_capture_allowed(url) {
                return json!({"ok":false,"excluded":true,"error":"captura automatica desativada para esta regra"});
            }
            if !executable.is_file() {
                return json!({"ok":false,"error":"FlowDM nao encontrado"});
            }
            // Se o FlowDM ja esta aberto, entrega somente para a janela de confirmacao.
            // Nunca inicia outra instancia em cima do mesmo historico.
            #[cfg(windows)]
            {
                return deliver_to_app(executable, url, filename, HOST_START_TIMEOUT);
            }
            #[cfg(not(windows))]
            {
                match Command::new(executable).arg("--url").arg(url).spawn() {
                    Ok(_) => json!({"ok":true,"status":"janela de confirmacao solicitada"}),
                    Err(_) => json!({"ok":false,"error":"nao foi possivel abrir o FlowDM"}),
                }
            }
        }
        _ => json!({"ok":false,"error":"tipo ou campos nao permitidos"}),
    }
}
pub fn read_frame<R: Read>(reader: &mut R) -> io::Result<Option<Value>> {
    let mut len = [0u8; 4];
    if reader.read(&mut len[..1])? == 0 { return Ok(None); }
    reader.read_exact(&mut len[1..])?;
    let size = u32::from_le_bytes(len) as usize;
    if size == 0 || size > MAX_MESSAGE {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "mensagem longa ou vazia",
        ));
    }
    let mut bytes = vec![0; size];
    reader.read_exact(&mut bytes)?;
    let value = serde_json::from_slice(&bytes)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    Ok(Some(value))
}
pub fn write_frame<W: Write>(writer: &mut W, value: &Value) -> io::Result<()> {
    let bytes = serde_json::to_vec(value)?;
    if bytes.len() > MAX_MESSAGE {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "resposta longa"));
    }
    writer.write_all(&(bytes.len() as u32).to_le_bytes())?;
    writer.write_all(&bytes)?;
    writer.flush()
}
pub fn run_host() -> io::Result<()> {
    // Chrome/Edge passam a origem autorizada como primeiro argumento; conferida no manifest.
    let origin = std::env::args().nth(1).unwrap_or_default();
    let manifest = std::env::current_exe()?.with_file_name("native-host.json");
    let config: Value = serde_json::from_slice(&std::fs::read(&manifest)?)?;
    let origins = config
        .get("allowed_origins")
        .and_then(Value::as_array)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "allowed_origins ausente"))?
        .iter()
        .filter_map(Value::as_str)
        .map(ToOwned::to_owned)
        .collect::<Vec<_>>();
    if origin != OFFICIAL_ORIGIN || !valid_origin(&origin) || !origins.iter().any(|x| x == &origin) {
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
#[cfg(test)]
mod tests {
    use super::*;
    const ORIGIN: &str = OFFICIAL_ORIGIN;
    #[test]
    fn filename_rules() {
        assert!(valid_filename("7z2606-x64.exe"));
        assert!(valid_filename("relatório.pdf"));
        for name in [
            "../evil.exe",
            "C:\\file.exe",
            "file.exe:payload",
            "CON.txt",
            "LPT1.exe",
            "x.",
            "x ",
            "",
            "a\n.exe",
        ] {
            assert!(!valid_filename(name), "{name}");
        }
    }
    #[test]
    fn origin_rules() {
        assert!(valid_origin(ORIGIN));
        assert!(!valid_origin("https://example.com/"));
        assert!(!valid_origin("chrome-extension://evil/"));
    }
    #[test]
    fn url_rules() {
        let cases: Vec<(String, bool)> = serde_json::from_str(include_str!("../scripts/browser-security-url-cases.json")).unwrap();
        for (url, expected) in cases {
            assert_eq!(valid_url(&url), expected, "URL validation fixture");
        }
        for u in [
            "file:///C:/secret",
            "javascript:alert(1)",
            "ftp://x/a",
            "http://user:pass@example.org/a",
            "https://example.org/a\nfoo",
            "http://",
            "https://example.org/a\r",
        ] {
            assert!(!valid_url(u), "{u}");
        }
        assert!(valid_url("https://example.org/a.zip?x=1"));
    }
    #[test]
    fn framing() {
        assert!(read_frame(&mut &[1u8][..]).is_err());
        assert!(read_frame(&mut &[4u8, 0, 0, 0, 123][..]).is_err());
        assert!(read_frame(&mut &[][..]).unwrap().is_none());
        let mut data = Vec::new();
        write_frame(&mut data, &json!({"version":1,"type":"hello"})).unwrap();
        assert_eq!(
            read_frame(&mut data.as_slice()).unwrap().unwrap()["type"],
            "hello"
        );
        assert!(read_frame(&mut [0xff, 0xff, 0xff, 0x7f].as_slice()).is_err());
    }
    #[test]
    fn rejects_unauthorized_and_extra_fields() {
        let foreign = "chrome-extension://aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/";
        assert!(!process_message(&json!({"version":1,"type":"hello"}), foreign, &[foreign.into()], Path::new("absent.exe"))["ok"].as_bool().unwrap());
        assert!(validate_local_payload(&json!({"url":"https://example.org/a?token=secret","filename":"a.pdf"})).is_some());
        assert!(validate_local_payload(&json!({"url":"https://example.org/a","filename":"a.pdf","output":"C:/outside"})).is_none());
        assert!(validate_local_payload(&json!({"url":"https://example.org/a","filename":"COM¹.txt"})).is_none());
        let approved = vec![ORIGIN.into()];
        let exe = Path::new("absent.exe");
        assert_eq!(
            process_message(
                &json!({"version":1,"type":"hello"}),
                "chrome-extension://aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/",
                &approved,
                exe
            )["ok"],
            false
        );
        assert_eq!(
            process_message(
                &json!({"version":1,"type":"hello","command":"whoami"}),
                ORIGIN,
                &approved,
                exe
            )["ok"],
            false
        );
        assert_eq!(
            process_message(&json!({"version":1,"type":"hello"}), ORIGIN, &approved, exe)["ok"],
            true
        );
    }
    #[test]
    fn capture_rules_protocol_rejects_unauthorized_and_invalid_content() {
        let approved = vec![ORIGIN.into()];
        let exe = Path::new("absent.exe");
        let read = json!({"version":1,"type":"getCaptureRules"});
        assert_eq!(process_message(&read, ORIGIN, &approved, exe)["ok"], true);
        assert_eq!(process_message(&read, "chrome-extension://aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/", &approved, exe)["ok"], false);
        let expected = json!({"minimum_size_mb":0,"auto_capture":true,"capture_files":true,"capture_media":true,
            "excluded_hosts":[],"excluded_url_patterns":[],"excluded_extensions":[],"file_extensions":["pdf"],"media_extensions":["mp4"]});
        let invalid = json!({"version":1,"type":"saveCaptureRules","expected":expected.clone(),"rules":{
            "minimum_size_mb":1000001,"auto_capture":true,"capture_files":true,"capture_media":true,
            "excluded_hosts":[],"excluded_url_patterns":[],"excluded_extensions":[],"file_extensions":["pdf"],"media_extensions":["mp4"]
        }});
        let response = process_message(&invalid, ORIGIN, &approved, exe);
        assert_eq!(response["ok"], false);
        assert_eq!(response["error"], "minimum_size_mb fora do limite");
        let forbidden_rule = json!({"version":1,"type":"saveCaptureRules","expected":expected,"rules":{
            "minimum_size_mb":0,"auto_capture":true,"capture_files":true,"capture_media":true,
            "excluded_hosts":[],"excluded_url_patterns":[],"excluded_extensions":[],"file_extensions":["pdf"],"media_extensions":["mp4"],"suppress_cancel_warning":true
        }});
        assert_eq!(process_message(&forbidden_rule, ORIGIN, &approved, exe)["error"], "campos de regras invalidos");
        let extra = json!({"version":1,"type":"getCaptureRules","command":"other"});
        assert_eq!(process_message(&extra, ORIGIN, &approved, exe)["ok"], false);
    }

    #[test]
    fn accepts_automatic_download_payload_with_filename() {
        let approved = vec![ORIGIN.into()];
        let exe = Path::new("absent.exe");
        let response = process_message(
            &json!({
                "version":1,
                "type":"download",
                "url":"https://example.org/file.iso",
                "filename":"file.iso",
                "automatic":true
            }),
            ORIGIN,
            &approved,
            exe,
        );
        assert_eq!(response["error"], "FlowDM nao encontrado");
    }
    #[cfg(windows)]
    #[test]
    fn cold_start_waits_for_delivery_and_never_acks_without_confirmation() {
        use crate::browser_ipc::ForwardResult;
        use std::time::Duration;
        let delivered = wait_for_delivery(
            || ForwardResult::Delivered,
            || false,
            Duration::from_millis(400),
        );
        assert!(matches!(delivered, WaitOutcome::Delivered));
        let busy = wait_for_delivery(|| ForwardResult::Busy, || false, Duration::from_millis(400));
        assert!(matches!(busy, WaitOutcome::Busy));
        let mut calls = 0;
        let timed_out = wait_for_delivery(
            || {
                calls += 1;
                if calls >= 2 {
                    ForwardResult::Delivered
                } else {
                    ForwardResult::NotRunning
                }
            },
            || false,
            Duration::from_millis(2000),
        );
        assert!(matches!(timed_out, WaitOutcome::Delivered));
        let never = wait_for_delivery(
            || ForwardResult::NotRunning,
            || false,
            Duration::from_millis(250),
        );
        assert!(matches!(never, WaitOutcome::TimedOut));
    }
}

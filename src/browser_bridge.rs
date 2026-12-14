//! Native Messaging v0.0.7: host independente e canal local de integracao.
//! Nenhuma URL recebida sera executada por shell ou baixada automaticamente.
use serde_json::{json, Value};
use std::{
    io::{self, Read, Write},
    path::Path,
    process::Command,
};
pub const MAX_MESSAGE: usize = 65536;
pub const MAX_URL: usize = 8192;
pub fn valid_origin(origin: &str) -> bool {
    let Some(id) = origin
        .strip_prefix("chrome-extension://")
        .and_then(|s| s.strip_suffix('/'))
    else {
        return false;
    };
    id.len() == 32 && id.bytes().all(|b| (b'a'..=b'p').contains(&b))
}
pub fn valid_url(input: &str) -> bool {
    if input.is_empty() || input.len() > MAX_URL || input.chars().any(char::is_control) {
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
pub fn process_message(
    message: &Value,
    origin: &str,
    approved: &[String],
    executable: &Path,
) -> Value {
    if !valid_origin(origin) || !approved.iter().any(|o| o == origin) {
        return json!({"ok":false,"error":"origem nao autorizada"});
    }
    let Some(obj) = message.as_object() else {
        return json!({"ok":false,"error":"mensagem invalida"});
    };
    if obj.len() > 3 || obj.get("version").and_then(Value::as_u64) != Some(1) {
        return json!({"ok":false,"error":"protocolo invalido"});
    }
    match obj.get("type").and_then(Value::as_str) {
        Some("hello") if obj.len() == 2 => {
            json!({"ok":true,"version":1,"app":"FluxoDM","release":"0.0.7"})
        }
        Some("download") if obj.len() == 3 => {
            let Some(url) = obj.get("url").and_then(Value::as_str) else {
                return json!({"ok":false,"error":"URL ausente"});
            };
            if !valid_url(url) {
                return json!({"ok":false,"error":"URL HTTP/HTTPS invalida"});
            }
            if !executable.is_file() {
                return json!({"ok":false,"error":"FluxoDM nao encontrado"});
            }
            // Se o FluxoDM ja esta aberto, entrega somente para a janela de confirmacao.
            // Nunca inicia outra instancia em cima do mesmo historico.
            #[cfg(windows)]
            match crate::browser_ipc::forward_to_running(url) {
                crate::browser_ipc::ForwardResult::Delivered => {
                    return json!({"ok":true,"status":"janela de confirmacao solicitada"})
                }
                crate::browser_ipc::ForwardResult::Busy => {
                    return json!({"ok":false,"error":"FluxoDM ocupado; feche a janela de confirmacao e tente novamente"})
                }
                crate::browser_ipc::ForwardResult::NotRunning => {}
            }
            match Command::new(executable).arg("--url").arg(url).spawn() {
                Ok(_) => json!({"ok":true,"status":"janela de confirmacao solicitada"}),
                Err(_) => json!({"ok":false,"error":"nao foi possivel abrir o FluxoDM"}),
            }
        }
        _ => json!({"ok":false,"error":"tipo ou campos nao permitidos"}),
    }
}
pub fn read_frame<R: Read>(reader: &mut R) -> io::Result<Option<Value>> {
    let mut len = [0u8; 4];
    match reader.read_exact(&mut len) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(e) => return Err(e),
    }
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
    if !valid_origin(&origin) || !origins.iter().any(|x| x == &origin) {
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
    const ORIGIN: &str = "chrome-extension://abcdefghijklmnopabcdefghijklmnop/";
    #[test]
    fn origin_rules() {
        assert!(valid_origin(ORIGIN));
        assert!(!valid_origin("https://example.com/"));
        assert!(!valid_origin("chrome-extension://evil/"));
    }
    #[test]
    fn url_rules() {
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
}

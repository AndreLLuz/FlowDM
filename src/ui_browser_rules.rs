fn capture_type_tokens(value: &str) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    let mut tokens = value.split(|c: char| c.is_whitespace() || c == ',' || c == ';')
        .map(|part| part.trim_start_matches('.').to_ascii_lowercase())
        .filter(|part| !part.is_empty() && seen.insert(part.clone()))
        .collect::<Vec<_>>();
    tokens.sort();
    tokens
}

fn merge_capture_type_edits(
    original: &crate::browser_rules::BrowserExclusions,
    current: &crate::browser_rules::BrowserExclusions,
    extensions: Vec<String>,
    hosts: Vec<String>,
) -> Result<crate::browser_rules::BrowserExclusions, &'static str> {
    let mut edited = current.clone();
    if extensions != original.file_extensions {
        if current.file_extensions != original.file_extensions && current.file_extensions != extensions {
            return Err("As regras mudaram em outra janela. Feche e reabra esta tela para recarregar antes de salvar.");
        }
        edited.file_extensions = extensions;
    }
    if hosts != original.excluded_hosts {
        if current.excluded_hosts != original.excluded_hosts && current.excluded_hosts != hosts {
            return Err("As regras mudaram em outra janela. Feche e reabra esta tela para recarregar antes de salvar.");
        }
        edited.excluded_hosts = hosts;
    }
    crate::browser_rules::validate_capture_rules(&edited)?;
    Ok(edited)
}

unsafe fn load_capture_type_controls(h: Hwnd) {
    match crate::browser_rules::read_for_host() {
        Ok((rules, _)) => {
            for id in [5102, 5103, 5105, 5106] { enable(h, id, true); }
            set_text(item(h, 5102), &rules.file_extensions.join(" ").to_ascii_uppercase());
            set_text(item(h, 5105), &rules.excluded_hosts.join(" "));
            (*APP).capture_rules_baseline = Some(rules);
        }
        Err(error) => {
            (*APP).capture_rules_baseline = None;
            for id in [5102, 5103, 5105, 5106] { enable(h, id, false); }
            MessageBoxW(h, wide(&ui_format("Não foi possível ler as regras de captura: {0}", &[error.to_string()])).as_ptr(), wide("FlowDM").as_ptr(), 0x30);
        }
    }
}

unsafe fn save_capture_type_controls(h: Hwnd) -> bool {
    let Some(original) = (*APP).capture_rules_baseline.clone() else { return true; };
    let extensions = capture_type_tokens(&get_text(item(h, 5102)));
    let hosts = capture_type_tokens(&get_text(item(h, 5105))).into_iter()
        .map(|host| host.trim_end_matches('.').to_owned()).collect::<Vec<_>>();
    if extensions == original.file_extensions && hosts == original.excluded_hosts { return true; }
    let (current, _) = match crate::browser_rules::read_for_host() {
        Ok(value) => value,
        Err(error) => {
            MessageBoxW(h, wide(&ui_format("Não foi possível ler as regras de captura: {0}", &[error.to_string()])).as_ptr(), wide("FlowDM").as_ptr(), 0x30);
            return false;
        }
    };
    let edited = match merge_capture_type_edits(&original, &current, extensions, hosts) {
        Ok(value) => value,
        Err(error) => {
            MessageBoxW(h, wide(&ui_format("Revise as regras: {0}", &[error.to_owned()])).as_ptr(), wide("FlowDM").as_ptr(), 0x30);
            return false;
        }
    };
    match crate::browser_rules::write_warning_rules(&current, &edited) {
        Ok(()) => {
            set_text(item(h, 5102), &edited.file_extensions.join(" ").to_ascii_uppercase());
            set_text(item(h, 5105), &edited.excluded_hosts.join(" "));
            (*APP).capture_rules_baseline = Some(edited);
            true
        }
        Err(error) => {
            MessageBoxW(h, wide(&ui_format("Não foi possível salvar as regras: {0}", &[error.to_string()])).as_ptr(), wide("FlowDM").as_ptr(), 0x30);
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn file_types_share_capture_rules_without_overwriting_concurrent_fields() {
        let original = crate::browser_rules::BrowserExclusions::default();
        let mut current = original.clone();
        current.minimum_size_mb = 20;
        current.excluded_url_patterns.push("https://example.test/*".into());
        let extensions = capture_type_tokens(" .ZIP, zip ISO ");
        assert_eq!(extensions, ["iso", "zip"]);
        assert_eq!(capture_type_tokens(".webm JXL docx APK R1* R0*"), ["apk", "docx", "jxl", "r0*", "r1*", "webm"]);
        let edited = merge_capture_type_edits(&original, &current, extensions.clone(), original.excluded_hosts.clone()).unwrap();
        assert_eq!(edited.file_extensions, extensions);
        assert_eq!(edited.minimum_size_mb, 20);
        assert_eq!(edited.excluded_url_patterns, current.excluded_url_patterns);
        current.file_extensions = vec!["pdf".into()];
        assert!(merge_capture_type_edits(&original, &current, extensions, original.excluded_hosts.clone()).is_err());
        assert!(merge_capture_type_edits(&original, &original, vec!["bad/name".into()], vec![]).is_err());
    }
}

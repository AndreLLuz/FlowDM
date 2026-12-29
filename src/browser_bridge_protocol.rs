pub fn process_message(
    message: &Value,
    origin: &str,
    approved: &[String],
    executable: &Path,
) -> Value {
    if !is_official_origin(origin) || !valid_origin(origin) || !approved.iter().any(|o| o == origin)
    {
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
        Some("getSpecialKeys") if obj.len() == 2 => {
            let settings = crate::browser_rules::read_special_key_settings();
            json!({"ok":true,"enabled":settings.enabled,"keys":settings.selected_keys(),
                "force_enabled":settings.force_enabled,"force_keys":settings.selected_force_keys(),
                "force_right_click":settings.force_right_click,"force_downloads_only":settings.force_downloads_only})
        }
        Some("getUiPreferences") if obj.len() == 2 => {
            let prefs = crate::browser_rules::read_browser_ui_preferences();
            json!({"ok":true,"context_download_link":prefs.context_download_link,"panels":prefs.panels})
        }
        Some("saveUiPreferences")
            if obj.len() == 3
                && obj
                    .get("context_download_link")
                    .is_some_and(Value::is_boolean) =>
        {
            let mut prefs = crate::browser_rules::read_browser_ui_preferences();
            prefs.context_download_link = obj["context_download_link"].as_bool().unwrap_or(true);
            match crate::browser_rules::write_browser_ui_preferences(prefs.clone()) {
                Ok(()) => json!({"ok":true,"context_download_link":prefs.context_download_link}),
                Err(_) => {
                    json!({"ok":false,"error":"preferencias do navegador nao puderam ser salvas"})
                }
            }
        }
        Some("getCaptureRules") if obj.len() == 2 => match crate::browser_rules::read_for_host() {
            Ok((rules, exists)) => json!({"ok":true,"exists":exists,"rules":{
                "excluded_hosts":rules.excluded_hosts,"excluded_url_patterns":rules.excluded_url_patterns,
                "excluded_extensions":rules.excluded_extensions,"file_extensions":rules.file_extensions,
                "media_extensions":rules.media_extensions,"minimum_size_mb":rules.minimum_size_mb,
                "auto_capture":rules.auto_capture,"capture_files":rules.capture_files,"capture_media":rules.capture_media
            }}),
            Err(error) => {
                json!({"ok":false,"error":format!("regras de captura indisponiveis: {error}")})
            }
        },
        Some("saveCaptureRules")
            if obj.len() == 4 && obj.contains_key("rules") && obj.contains_key("expected") =>
        {
            const RULE_KEYS: &[&str] = &[
                "excluded_hosts",
                "excluded_url_patterns",
                "excluded_extensions",
                "file_extensions",
                "media_extensions",
                "minimum_size_mb",
                "auto_capture",
                "capture_files",
                "capture_media",
            ];
            if !obj["rules"].as_object().is_some_and(|rules| {
                rules.len() == RULE_KEYS.len()
                    && rules.keys().all(|key| RULE_KEYS.contains(&key.as_str()))
            }) {
                return json!({"ok":false,"error":"campos de regras invalidos"});
            }
            if !obj["expected"].as_object().is_some_and(|rules| {
                rules.len() == RULE_KEYS.len()
                    && rules.keys().all(|key| RULE_KEYS.contains(&key.as_str()))
            }) {
                return json!({"ok":false,"error":"campos de regras de origem invalidos"});
            }
            let rules: crate::browser_rules::BrowserExclusions =
                match serde_json::from_value(obj["rules"].clone()) {
                    Ok(rules) => rules,
                    Err(_) => return json!({"ok":false,"error":"formato de regras invalido"}),
                };
            if let Err(error) = crate::browser_rules::validate_capture_rules(&rules) {
                return json!({"ok":false,"error":error});
            }
            let expected: crate::browser_rules::BrowserExclusions =
                match serde_json::from_value(obj["expected"].clone()) {
                    Ok(expected) => expected,
                    Err(_) => {
                        return json!({"ok":false,"error":"formato de regras de origem invalido"})
                    }
                };
            if let Err(error) = crate::browser_rules::validate_capture_rules(&expected) {
                return json!({"ok":false,"error":format!("regras de origem invalidas: {error}")});
            }
            let (current, _) = match crate::browser_rules::read_for_host() {
                Ok(current) => current,
                Err(error) => {
                    return json!({"ok":false,"error":format!("regras atuais indisponiveis: {error}")})
                }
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
                Err(error) => {
                    json!({"ok":false,"error":format!("nao foi possivel salvar regras: {error}")})
                }
            }
        }
        Some("download") if (3..=6).contains(&obj.len()) => {
            if obj.keys().any(|k| {
                ![
                    "version",
                    "type",
                    "url",
                    "filename",
                    "automatic",
                    "request_headers",
                ]
                .contains(&k.as_str())
            }) {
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
            let request_headers = match obj.get("request_headers") {
                Some(value) => match browser_headers_from_value(url, value) {
                    Some(headers) => Some(headers),
                    None => return json!({"ok":false,"error":"cabecalhos de navegador invalidos"}),
                },
                None => None,
            };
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
                return deliver_to_app(
                    executable,
                    url,
                    filename,
                    request_headers.as_deref(),
                    HOST_START_TIMEOUT,
                    origin == FIREFOX_EXTENSION_ID,
                );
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

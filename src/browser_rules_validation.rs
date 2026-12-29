fn clean_extensions(values: Vec<String>) -> Vec<String> {
    values
        .into_iter()
        .map(|value| value.trim().trim_start_matches('.').to_ascii_lowercase())
        .filter(|value| {
            !value.is_empty()
                && value.len() <= 16
                && value.bytes().all(|b| b.is_ascii_alphanumeric())
        })
        .take(MAX_RULES)
        .collect()
}

fn sanitize(mut rules: BrowserExclusions) -> BrowserExclusions {
    rules.excluded_hosts = rules
        .excluded_hosts
        .into_iter()
        .map(|host| host.trim().trim_end_matches('.').to_ascii_lowercase())
        .filter(|host| !host.is_empty() && host.len() <= 253 && !host.chars().any(char::is_control))
        .take(MAX_RULES)
        .collect();
    rules.excluded_url_patterns = rules
        .excluded_url_patterns
        .into_iter()
        .map(|pattern| pattern.trim().to_owned())
        .filter(|pattern| {
            !pattern.is_empty() && pattern.len() <= 8192 && !pattern.chars().any(char::is_control)
        })
        .take(MAX_RULES)
        .collect();
    rules.excluded_extensions = clean_extensions(rules.excluded_extensions);
    rules.file_extensions = rules
        .file_extensions
        .into_iter()
        .map(|value| value.trim().trim_start_matches('.').to_ascii_lowercase())
        .filter(|value| valid_file_extension(value))
        .take(MAX_RULES)
        .collect();
    rules.file_extensions.sort();
    rules.file_extensions.dedup();
    rules.media_extensions = clean_extensions(rules.media_extensions);
    rules.minimum_size_mb = rules.minimum_size_mb.min(1_000_000);
    rules
}

pub fn validate_capture_rules(rules: &BrowserExclusions) -> Result<(), &'static str> {
    if rules.minimum_size_mb > 1_000_000 {
        return Err("minimum_size_mb fora do limite");
    }
    if rules.excluded_hosts.len() > MAX_RULES
        || rules.excluded_url_patterns.len() > MAX_RULES
        || rules.excluded_extensions.len() > MAX_RULES
        || rules.file_extensions.len() > MAX_RULES
        || rules.media_extensions.len() > MAX_RULES
    {
        return Err("lista de regras longa demais");
    }
    for host in &rules.excluded_hosts {
        if host.is_empty() || host.len() > 253 || host.chars().any(char::is_control) {
            return Err("dominio invalido");
        }
        let domain = host.strip_prefix("*.").unwrap_or(host);
        if domain.is_empty() || domain.contains('*') {
            return Err("dominio invalido");
        }
        let Ok(parsed) = Url::parse(&format!("https://{domain}/")) else {
            return Err("dominio invalido");
        };
        if parsed.host_str().is_none()
            || parsed.host_str().is_some_and(|host| {
                !host
                    .trim_end_matches('.')
                    .eq_ignore_ascii_case(domain.trim_end_matches('.'))
            })
            || !parsed.username().is_empty()
            || parsed.password().is_some()
            || parsed.path() != "/"
            || parsed.query().is_some()
            || parsed.fragment().is_some()
        {
            return Err("dominio invalido");
        }
    }
    for pattern in &rules.excluded_url_patterns {
        validate_address_pattern(pattern)?;
    }
    if rules
        .file_extensions
        .iter()
        .any(|ext| !valid_file_extension(ext))
    {
        return Err("extensao invalida");
    }
    for list in [&rules.excluded_extensions, &rules.media_extensions] {
        if list.iter().any(|ext| {
            ext.is_empty() || ext.len() > 16 || !ext.bytes().all(|b| b.is_ascii_alphanumeric())
        }) {
            return Err("extensao invalida");
        }
    }
    Ok(())
}

pub fn validate_address_pattern(pattern: &str) -> Result<(), &'static str> {
    let invalid = "padrao de URL invalido";
    if pattern.len() > 8192
        || pattern
            .chars()
            .any(|c| c.is_control() || c.is_whitespace() || c == '\\')
    {
        return Err(invalid);
    }
    let rest = pattern
        .strip_prefix("https://")
        .or_else(|| pattern.strip_prefix("http://"))
        .ok_or(invalid)?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if authority.contains('@') || !authority.chars().any(|c| c.is_ascii_alphanumeric()) {
        return Err(invalid);
    }
    let parsed = Url::parse(&pattern.replace('*', "x")).map_err(|_| invalid)?;
    if parsed.host_str().is_none() || !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(invalid);
    }
    Ok(())
}

fn address_pattern_matches(pattern: &str, value: &str) -> bool {
    if pattern.len() > 8192 || value.len() > 8192 {
        return false;
    }
    let Some((first, rest)) = pattern.split_once('*') else {
        return pattern == value;
    };
    let Some(value) = value.strip_prefix(first) else {
        return false;
    };
    let (middle, last) = rest.rsplit_once('*').unwrap_or(("", rest));
    let Some(mut remaining) = value.strip_suffix(last) else {
        return false;
    };
    for part in middle.split('*').filter(|p| !p.is_empty()) {
        let Some(index) = remaining.find(part) else {
            return false;
        };
        remaining = &remaining[index + part.len()..];
    }
    true
}

pub fn automatic_capture_allowed(url: &str) -> bool {
    let Ok((rules, _)) = read_for_host() else {
        return false;
    };
    rules.auto_capture && !is_excluded_with_rules(url, &rules)
}

#[allow(dead_code)] // browser_rules.rs is also compiled into the native-host binary.
pub fn clipboard_download_candidate(value: &str, rules: &BrowserExclusions) -> Option<String> {
    if !crate::browser_bridge::valid_url(value) || value.chars().any(char::is_whitespace) {
        return None;
    }
    if is_excluded_with_rules(value, rules) {
        return None;
    }
    let parsed = Url::parse(value).ok()?;
    let filename = parsed.path().rsplit('/').next()?;
    let extension = filename.rsplit_once('.')?.1.to_ascii_lowercase();
    let configured = |rule: &str| {
        if rule.eq_ignore_ascii_case("r0*") {
            extension.starts_with("r0")
        } else if rule.eq_ignore_ascii_case("r1*") {
            extension.starts_with("r1")
        } else {
            rule.eq_ignore_ascii_case(&extension)
        }
    };
    let is_file = rules.capture_files && rules.file_extensions.iter().any(|rule| configured(rule));
    let is_media =
        rules.capture_media && rules.media_extensions.iter().any(|rule| configured(rule));
    (is_file || is_media).then(|| value.to_owned())
}

fn is_excluded_with_rules(url: &str, rules: &BrowserExclusions) -> bool {
    let Ok(parsed) = Url::parse(url) else {
        return false;
    };
    let host = parsed
        .host_str()
        .unwrap_or_default()
        .trim_end_matches('.')
        .to_ascii_lowercase();
    rules
        .excluded_hosts
        .iter()
        .any(|rule| match rule.strip_prefix("*.") {
            Some(domain) => host.ends_with(&format!(".{domain}")),
            None => host == *rule || host.ends_with(&format!(".{rule}")),
        })
        || rules
            .excluded_url_patterns
            .iter()
            .any(|rule| address_pattern_matches(rule, url))
        || parsed
            .path()
            .rsplit('/')
            .next()
            .and_then(|name| name.rsplit_once('.'))
            .map(|(_, ext)| {
                rules
                    .excluded_extensions
                    .iter()
                    .any(|rule| rule.eq_ignore_ascii_case(ext))
            })
            .unwrap_or(false)
}

pub fn host_for_url(url: &str) -> Option<String> {
    Url::parse(url)
        .ok()?
        .host_str()
        .map(str::to_ascii_lowercase)
}

pub fn similar_pattern(url: &str) -> Option<String> {
    let parsed = Url::parse(url).ok()?;
    let scheme = parsed.scheme().to_owned();
    let host = parsed.host_str()?.to_owned();
    let port = parsed
        .port()
        .map(|port| format!(":{port}"))
        .unwrap_or_default();
    let prefix = parsed
        .path()
        .rsplit_once('/')
        .map(|(parent, _)| parent.to_owned())
        .unwrap_or_default();
    let normalized = if prefix.is_empty() {
        format!("{scheme}://{host}{port}/")
    } else {
        format!("{scheme}://{host}{port}{prefix}/")
    };
    Some(format!("{}*", normalized))
}

#[allow(dead_code)] // UI-only helper; this module is also compiled into the native-host binary.
pub fn pattern_link_target(url: &str) -> Option<String> {
    let pattern = similar_pattern(url)?;
    let target = pattern.strip_suffix('*')?;
    Url::parse(target)
        .ok()
        .filter(|parsed| matches!(parsed.scheme(), "http" | "https"))?;
    Some(target.to_owned())
}

#[allow(dead_code)] // UI-only helper; this module is also compiled into the native-host binary.
pub fn domain_link_target(url: &str) -> Option<String> {
    let host = host_for_url(url)?;
    Url::parse(&format!("https://{host}/"))
        .ok()
        .filter(|parsed| matches!(parsed.scheme(), "http" | "https"))?;
    Some(format!("https://{host}/"))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)] // UI-only value; this module is also compiled into the native-host binary.
pub struct CancelWarningChoices {
    pub exclude_host: bool,
    pub exclude_pattern: bool,
    pub suppress_warning: bool,
}

#[allow(dead_code)]
impl Default for CancelWarningChoices {
    fn default() -> Self {
        Self {
            exclude_host: false,
            exclude_pattern: true,
            suppress_warning: false,
        }
    }
}

#[allow(dead_code)] // UI-only helper; this module is also compiled into the native-host binary.
pub fn apply_cancel_warning_choices(
    mut rules: BrowserExclusions,
    url: &str,
    choices: CancelWarningChoices,
) -> BrowserExclusions {
    if choices.exclude_host {
        add_host(&mut rules, url);
    }
    if choices.exclude_pattern {
        add_pattern(&mut rules, url);
    }
    if choices.suppress_warning {
        suppress_warning(&mut rules);
    }
    rules
}

pub fn add_host(rules: &mut BrowserExclusions, url: &str) -> bool {
    let Some(host) = host_for_url(url) else {
        return false;
    };
    if !rules
        .excluded_hosts
        .iter()
        .any(|item| item.eq_ignore_ascii_case(&host))
    {
        rules.excluded_hosts.push(host);
    }
    true
}

pub fn add_pattern(rules: &mut BrowserExclusions, url: &str) -> bool {
    let Some(pattern) = similar_pattern(url) else {
        return false;
    };
    if !rules
        .excluded_url_patterns
        .iter()
        .any(|item| item == &pattern)
    {
        rules.excluded_url_patterns.push(pattern);
    }
    true
}

pub fn suppress_warning(rules: &mut BrowserExclusions) {
    rules.suppress_cancel_warning = true;
}

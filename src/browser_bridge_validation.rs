pub fn valid_origin(origin: &str) -> bool {
    if origin == FIREFOX_EXTENSION_ID {
        return true;
    }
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
        && !stem
            .strip_prefix("COM")
            .or_else(|| stem.strip_prefix("LPT"))
            .is_some_and(|suffix| {
                matches!(
                    suffix,
                    "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
                )
            })
}
pub fn valid_url(input: &str) -> bool {
    if input.is_empty()
        || input.len() > MAX_URL
        || input.chars().any(|c| c.is_control() || c == '\\')
        || input.trim() != input
    {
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
const GOOGLE_DOWNLOAD_HOSTS: [&str; 2] = [
    "drive.usercontent.google.com",
    "takeout-download-drive.usercontent.google.com",
];
pub(crate) fn google_download_url(url: &str) -> bool {
    url::Url::parse(url).is_ok_and(|parsed| {
        parsed.scheme() == "https"
            && parsed
                .host_str()
                .is_some_and(|host| GOOGLE_DOWNLOAD_HOSTS.contains(&host))
            && parsed.username().is_empty()
            && parsed.password().is_none()
    })
}
fn safe_browser_header_value(value: &str, max: usize) -> bool {
    value.len() <= max && !value.chars().any(char::is_control)
}
fn browser_headers_from_value(url: &str, value: &Value) -> Option<String> {
    if !google_download_url(url) {
        return None;
    }
    let object = value.as_object()?;
    const ALLOWED: [(&str, &str, usize); 4] = [
        ("cookie", "Cookie", 16_384),
        ("user-agent", "User-Agent", 2_048),
        ("accept", "Accept", 2_048),
        ("referer", "Referer", 8_192),
    ];
    if object
        .keys()
        .any(|key| !ALLOWED.iter().any(|(name, _, _)| name == key))
    {
        return None;
    }
    let mut output = String::new();
    for (json_name, header_name, max) in ALLOWED {
        if let Some(value) = object.get(json_name) {
            let value = value.as_str()?;
            if !safe_browser_header_value(value, max) {
                return None;
            }
            if !value.is_empty() {
                output.push_str(&format!("{header_name}: {value}\r\n"));
            }
        }
    }
    (output.len() <= 28_672).then_some(output)
}
fn validate_browser_header_block(url: &str, headers: &str) -> Option<String> {
    if !google_download_url(url) || headers.len() > 28_672 {
        return None;
    }
    let mut values = serde_json::Map::new();
    for line in headers.lines() {
        let (name, value) = line.split_once(':')?;
        let json_name = match name.trim().to_ascii_lowercase().as_str() {
            "cookie" => "cookie",
            "user-agent" => "user-agent",
            "accept" => "accept",
            "referer" => "referer",
            _ => return None,
        };
        if values.contains_key(json_name) {
            return None;
        }
        values.insert(json_name.to_owned(), Value::String(value.trim().to_owned()));
    }
    browser_headers_from_value(url, &Value::Object(values))
}
pub fn validate_local_payload(value: &Value) -> Option<(&str, Option<&str>, Option<String>)> {
    let object = value.as_object()?;
    if object
        .keys()
        .any(|key| !matches!(key.as_str(), "url" | "filename" | "request_headers"))
    {
        return None;
    }
    let url = object.get("url")?.as_str()?;
    if !valid_url(url) {
        return None;
    }
    let filename = match object.get("filename") {
        Some(value) => Some(value.as_str().filter(|name| valid_filename(name))?),
        None => None,
    };
    let request_headers = match object.get("request_headers") {
        Some(value) => Some(validate_browser_header_block(url, value.as_str()?)?),
        None => None,
    };
    Some((url, filename, request_headers))
}

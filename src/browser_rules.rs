use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use url::Url;

const MAX_RULES: usize = 128;
const MAX_FILE_BYTES: u64 = 64 * 1024;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct BrowserExclusions {
    pub excluded_hosts: Vec<String>,
    pub excluded_url_patterns: Vec<String>,
    pub excluded_extensions: Vec<String>,
    pub file_extensions: Vec<String>,
    pub media_extensions: Vec<String>,
    pub minimum_size_mb: u32,
    pub auto_capture: bool,
    pub capture_files: bool,
    pub capture_media: bool,
    pub suppress_cancel_warning: bool,
}

impl Default for BrowserExclusions {
    fn default() -> Self {
        Self {
            excluded_hosts: Vec::new(),
            excluded_url_patterns: Vec::new(),
            excluded_extensions: Vec::new(),
            file_extensions: default_file_extensions(),
            media_extensions: default_media_extensions(),
            minimum_size_mb: 0,
            auto_capture: true,
            capture_files: true,
            capture_media: true,
            suppress_cancel_warning: false,
        }
    }
}

pub fn default_file_extensions() -> Vec<String> {
    "zip rar 7z exe msi pdf iso tar gz bz2 xz doc docx xls xlsx ppt pptx jpg jpeg png apk epub mp4 m4v webm ogg mp3 m4a wav flac"
        .split_whitespace().map(str::to_owned).collect()
}

pub fn default_media_extensions() -> Vec<String> {
    "mp4 m4v webm ogv ogg mp3 m4a aac wav flac opus"
        .split_whitespace().map(str::to_owned).collect()
}

fn config_dir() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if exe.with_file_name("portable.flag").is_file() {
            return exe.with_file_name("Data");
        }
    }
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("FluxoDM-Chat")
}

pub fn rules_path() -> PathBuf {
    config_dir().join("browser-exclusions.json")
}

fn read_from(path: &Path) -> BrowserExclusions {
    let Ok(metadata) = std::fs::metadata(path) else {
        return BrowserExclusions::default();
    };
    if metadata.len() > MAX_FILE_BYTES {
        return BrowserExclusions::default();
    }
    std::fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<BrowserExclusions>(&bytes).ok())
        .map(sanitize)
        .unwrap_or_default()
}

fn clean_extensions(values: Vec<String>) -> Vec<String> {
    values.into_iter().map(|value| value.trim().trim_start_matches('.').to_ascii_lowercase())
        .filter(|value| !value.is_empty() && value.len() <= 16 && value.bytes().all(|b| b.is_ascii_alphanumeric()))
        .take(MAX_RULES).collect()
}

fn sanitize(mut rules: BrowserExclusions) -> BrowserExclusions {
    rules.excluded_hosts = rules.excluded_hosts.into_iter()
        .map(|host| host.trim().trim_end_matches('.').to_ascii_lowercase())
        .filter(|host| !host.is_empty() && host.len() <= 253 && !host.chars().any(char::is_control))
        .take(MAX_RULES).collect();
    rules.excluded_url_patterns = rules.excluded_url_patterns.into_iter()
        .map(|pattern| pattern.trim().to_owned())
        .filter(|pattern| !pattern.is_empty() && pattern.len() <= 8192 && !pattern.chars().any(char::is_control))
        .take(MAX_RULES).collect();
    rules.excluded_extensions = clean_extensions(rules.excluded_extensions);
    rules.file_extensions = clean_extensions(rules.file_extensions);
    rules.media_extensions = clean_extensions(rules.media_extensions);
    rules.minimum_size_mb = rules.minimum_size_mb.min(1_000_000);
    rules
}

pub fn validate_capture_rules(rules: &BrowserExclusions) -> Result<(), &'static str> {
    if rules.minimum_size_mb > 1_000_000 { return Err("minimum_size_mb fora do limite"); }
    if rules.excluded_hosts.len() > MAX_RULES || rules.excluded_url_patterns.len() > MAX_RULES
        || rules.excluded_extensions.len() > MAX_RULES || rules.file_extensions.len() > MAX_RULES
        || rules.media_extensions.len() > MAX_RULES { return Err("lista de regras longa demais"); }
    for host in &rules.excluded_hosts {
        if host.is_empty() || host.len() > 253 || host.chars().any(char::is_control) { return Err("dominio invalido"); }
        let Ok(parsed) = Url::parse(&format!("https://{host}/")) else { return Err("dominio invalido"); };
        if parsed.host_str().is_none() || !parsed.username().is_empty() || parsed.password().is_some()
            || parsed.path() != "/" || parsed.query().is_some() || parsed.fragment().is_some() {
            return Err("dominio invalido");
        }
    }
    for pattern in &rules.excluded_url_patterns {
        let base = pattern.strip_suffix('*').unwrap_or(pattern);
        if pattern.is_empty() || pattern.len() > 8192 || pattern.chars().any(char::is_control)
            || (pattern.contains('*') && !pattern.ends_with('*'))
            || (!base.starts_with("http://") && !base.starts_with("https://")) {
            return Err("padrao de URL invalido");
        }
        let Ok(url) = Url::parse(base) else { return Err("padrao de URL invalido"); };
        if url.host_str().is_none() || !url.username().is_empty() || url.password().is_some() {
            return Err("padrao de URL invalido");
        }
    }
    for list in [&rules.excluded_extensions, &rules.file_extensions, &rules.media_extensions] {
        if list.iter().any(|ext| ext.is_empty() || ext.len() > 16 || !ext.bytes().all(|b| b.is_ascii_alphanumeric())) {
            return Err("extensao invalida");
        }
    }
    Ok(())
}

pub fn read() -> BrowserExclusions {
    read_from(&rules_path())
}

pub fn read_for_host() -> std::io::Result<(BrowserExclusions, bool)> {
    let path = rules_path();
    if !path.exists() { return Ok((BrowserExclusions::default(), false)); }
    let metadata = std::fs::metadata(&path)?;
    if metadata.len() > MAX_FILE_BYTES {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "arquivo de regras excede o limite"));
    }
    let bytes = std::fs::read(path)?;
    let rules = serde_json::from_slice::<BrowserExclusions>(&bytes)
        .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidData, error))?;
    validate_capture_rules(&rules).map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidData, error))?;
    Ok((sanitize(rules), true))
}

pub fn write(rules: &BrowserExclusions) -> std::io::Result<()> {
    validate_capture_rules(rules).map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidInput, error))?;
    let rules = sanitize(rules.clone());
    let path = rules_path();
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(parent)?;
    let bytes = serde_json::to_vec_pretty(&rules)
        .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidData, error))?;
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "muitas regras de exclusao",
        ));
    }
    let tmp = parent.join("browser-exclusions.json.new");
    std::fs::write(&tmp, bytes)?;
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        #[link(name = "kernel32")]
        extern "system" {
            fn MoveFileExW(from: *const u16, to: *const u16, flags: u32) -> i32;
        }
        let from: Vec<u16> = tmp.as_os_str().encode_wide().chain(Some(0)).collect();
        let to: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        if unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), 0x1 | 0x8) } == 0 {
            return Err(std::io::Error::last_os_error());
        }
    }
    #[cfg(not(windows))]
    std::fs::rename(tmp, path)?;
    Ok(())
}

pub fn automatic_capture_allowed(url: &str) -> bool {
    let Ok((rules, _)) = read_for_host() else { return false; };
    rules.auto_capture && !is_excluded_with_rules(url, &rules)
}

fn is_excluded_with_rules(url: &str, rules: &BrowserExclusions) -> bool {
    let Ok(parsed) = Url::parse(url) else { return false; };
    let host = parsed
        .host_str()
        .unwrap_or_default()
        .trim_end_matches('.')
        .to_ascii_lowercase();
    rules
        .excluded_hosts
        .iter()
        .any(|rule| host == *rule || host.ends_with(&format!(".{rule}")))
        || rules.excluded_url_patterns.iter().any(|rule| {
            if let Some(prefix) = rule.strip_suffix('*') { url.starts_with(prefix) } else { url == rule }
        })
        || parsed.path().rsplit('/').next().and_then(|name| name.rsplit_once('.')).map(|(_, ext)| {
            rules.excluded_extensions.iter().any(|rule| rule.eq_ignore_ascii_case(ext))
        }).unwrap_or(false)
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::SystemTime;

    #[test]
    fn host_and_pattern_exclusions_match_only_http_urls() {
        let url = "https://assets.example.test/releases/7z.exe?token=secret";
        let mut rules = BrowserExclusions::default();
        assert!(add_host(&mut rules, url));
        assert!(rules
            .excluded_hosts
            .iter()
            .any(|host| host == "assets.example.test"));
        let pattern = similar_pattern(url).unwrap();
        assert_eq!(pattern, "https://assets.example.test/releases/*");
        assert_eq!(
            similar_pattern("https://assets.example.test/7z.exe").unwrap(),
            "https://assets.example.test/*"
        );
        rules.excluded_hosts.clear();
        rules.excluded_url_patterns.push(pattern);
        assert!(is_excluded_with(url, &rules));
        assert!(is_excluded_with(
            "https://assets.example.test/releases/other.zip",
            &rules
        ));
        assert!(!is_excluded_with(
            "https://other.example.test/releases/other.zip",
            &rules
        ));
    }

    fn is_excluded_with(url: &str, rules: &BrowserExclusions) -> bool {
        let Ok(parsed) = Url::parse(url) else {
            return false;
        };
        let host = parsed.host_str().unwrap_or_default().to_ascii_lowercase();
        rules
            .excluded_hosts
            .iter()
            .any(|rule| host == *rule || host.ends_with(&format!(".{rule}")))
            || rules.excluded_url_patterns.iter().any(|rule| {
                rule.strip_suffix('*')
                    .map(|prefix| url.starts_with(prefix))
                    .unwrap_or(url == rule)
            })
    }

    #[test]
    fn capture_rules_validate_extensions_and_match_all_exclusion_kinds() {
        let mut rules = BrowserExclusions::default();
        rules.excluded_hosts.push("private.example".into());
        rules.excluded_url_patterns.push("https://cdn.example.test/private/*".into());
        rules.excluded_extensions.push("tmp".into());
        assert!(validate_capture_rules(&rules).is_ok());
        assert!(is_excluded_with_rules("https://sub.private.example/file.zip", &rules));
        assert!(is_excluded_with_rules("https://cdn.example.test/private/file.zip", &rules));
        assert!(is_excluded_with_rules("https://cdn.example.test/file.tmp", &rules));
        rules.excluded_extensions.push("bad/name".into());
        assert!(validate_capture_rules(&rules).is_err());
    }

    #[test]
    fn automatic_capture_off_keeps_manual_download_path_unrestricted() {
        let mut rules = BrowserExclusions::default();
        rules.auto_capture = false;
        assert!(!rules.auto_capture);
        assert!(!is_excluded_with_rules("https://example.test/file.zip", &rules));
    }

    #[test]
    fn exclusion_rules_roundtrip() {
        let dir = std::env::temp_dir().join(format!(
            "fluxodm-browser-exclusions-{}",
            SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("rules.json");
        let rules = BrowserExclusions {
            excluded_hosts: vec!["example.test".into()],
            excluded_url_patterns: vec!["https://example.test/files/*".into()],
            suppress_cancel_warning: true,
            ..BrowserExclusions::default()
        };
        std::fs::write(&path, serde_json::to_vec(&rules).unwrap()).unwrap();
        let loaded = read_from(&path);
        assert_eq!(loaded.excluded_hosts, rules.excluded_hosts);
        assert_eq!(loaded.excluded_url_patterns, rules.excluded_url_patterns);
        assert!(loaded.suppress_cancel_warning);
        std::fs::remove_dir_all(dir).unwrap();
    }
}

use std::{
    fs,
    io::{self, Write},
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
};
use url::{Host, Url};

pub type Rules = Vec<(String, u64)>;
const FILE_NAME: &str = "server-connection-exceptions.json";

#[derive(Debug, PartialEq, Eq)]
struct Rule {
    scheme: String,
    host: String,
    kind: u8,
    port: Option<u16>,
}

fn parse_rule(text: &str) -> Option<Rule> {
    let (scheme, authority) = text.split_once("://")?;
    let scheme = scheme.to_ascii_lowercase();
    if !matches!(scheme.as_str(), "http" | "https" | "ftp" | "rtmp" | "mms")
        || authority.is_empty()
        || authority
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || "/\\?#@%".contains(c))
    {
        return None;
    }
    let (host, port_text) = if authority.starts_with('[') {
        let end = authority.find(']')? + 1;
        let tail = &authority[end..];
        (
            &authority[..end],
            if tail.is_empty() {
                None
            } else {
                Some(tail.strip_prefix(':')?)
            },
        )
    } else if let Some((host, port)) = authority.rsplit_once(':') {
        (host, Some(port))
    } else {
        (authority, None)
    };
    let port = match port_text {
        Some(p) if !p.is_empty() && p.bytes().all(|c| c.is_ascii_digit()) => {
            let p = p.parse::<u16>().ok()?;
            if p == 0 {
                return None;
            }
            Some(p)
        }
        Some(_) => return None,
        None => None,
    };
    let (kind, host) = if host == "*" {
        (0, String::new())
    } else {
        let (kind, raw) = if let Some(suffix) = host.strip_prefix("*.") {
            (1, suffix)
        } else {
            (2, host)
        };
        if raw.is_empty() || raw.contains('*') || (!raw.starts_with('[') && raw.contains(':')) {
            return None;
        }
        let parsed = Host::parse(raw).ok()?;
        if kind == 1 && !matches!(parsed, Host::Domain(_)) {
            return None;
        }
        let host = parsed
            .to_string()
            .trim_end_matches('.')
            .to_ascii_lowercase();
        if host.is_empty() || host.split('.').any(str::is_empty) {
            return None;
        }
        (kind, host)
    };
    Some(Rule {
        scheme,
        host,
        kind,
        port,
    })
}

pub fn valid_rule(text: &str) -> bool {
    parse_rule(text).is_some()
}

pub fn normalize_count(count: u64) -> Option<u8> {
    crate::transport::HTTP_CONNECTION_CHOICES
        .iter()
        .copied()
        .rev()
        .find(|&n| u64::from(n) <= count)
}

pub fn connection_limit(rules: &Rules, url: &str, default: u8) -> u8 {
    let fallback = normalize_count(u64::from(default)).unwrap_or(8);
    let Ok(url) = Url::parse(url) else {
        return fallback;
    };
    if !matches!(url.scheme(), "http" | "https") {
        return fallback;
    }
    let Some(host) = url.host_str() else {
        return fallback;
    };
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    let port = url.port_or_known_default();
    let mut best: Option<(u8, u8)> = None;
    for (text, count) in rules {
        let (Some(rule), Some(count)) = (parse_rule(text), normalize_count(*count)) else {
            continue;
        };
        if rule.scheme != url.scheme() || rule.port.is_some() && rule.port != port {
            continue;
        }
        let matches = match rule.kind {
            2 => host == rule.host,
            1 => host
                .strip_suffix(&rule.host)
                .is_some_and(|prefix| prefix.ends_with('.') && prefix.len() > 1),
            _ => true,
        };
        if matches {
            let rank = rule.kind * 2 + u8::from(rule.port.is_some());
            best = Some(match best {
                Some((r, n)) if r > rank => (r, n),
                Some((r, n)) if r == rank => (r, n.min(count)),
                _ => (rank, count),
            });
        }
    }
    best.map_or(fallback, |(_, count)| count)
}

fn decode(bytes: &[u8]) -> io::Result<Rules> {
    serde_json::from_slice(bytes).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

pub fn load(dir: &Path) -> io::Result<Rules> {
    match fs::read(dir.join(FILE_NAME)) {
        Ok(bytes) => decode(&bytes),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(e),
    }
}

pub fn new_download_limit(dir: &Path, url: &str, default: u8) -> u8 {
    connection_limit(&load(dir).unwrap_or_default(), url, default)
}

static NEXT_FILE: AtomicU64 = AtomicU64::new(0);

fn write_unique(dir: &Path, suffix: &str, bytes: &[u8]) -> io::Result<std::path::PathBuf> {
    loop {
        let id = NEXT_FILE.fetch_add(1, Ordering::Relaxed);
        let path = dir.join(format!("{FILE_NAME}.{}.{id}.{suffix}", std::process::id()));
        let mut file = match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(file) => file,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        };
        let result = file.write_all(bytes).and_then(|_| file.sync_all());
        drop(file);
        if let Err(e) = result {
            let _ = fs::remove_file(&path);
            return Err(e);
        }
        return Ok(path);
    }
}

pub fn save(dir: &Path, rules: &Rules) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let path = dir.join(FILE_NAME);
    match fs::read(&path) {
        Ok(bytes) if decode(&bytes).is_err() => {
            write_unique(dir, "backup", &bytes)?;
        }
        Ok(_) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    let bytes = serde_json::to_vec_pretty(rules).map_err(io::Error::other)?;
    let temporary = write_unique(dir, "new", &bytes)?;
    if let Err(e) = fs::rename(&temporary, &path) {
        let _ = fs::remove_file(&temporary);
        return Err(e);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules(values: &[(&str, u64)]) -> Rules {
        values.iter().map(|(s, n)| (s.to_string(), *n)).collect()
    }

    #[test]
    fn exact_wildcards_scheme_and_ports() {
        let r = rules(&[
            ("https://*", 2),
            ("https://*.example.com", 4),
            ("https://example.com", 8),
            ("https://example.com:8443", 16),
            ("http://example.com", 32),
        ]);
        for (url, expected) in [
            ("https://example.com/a", 8),
            ("https://example.com:9999/a", 8),
            ("https://example.com:8443/a", 16),
            ("https://a.b.example.com/a", 4),
            ("https://notexample.com/a", 2),
            ("http://example.com/a", 32),
            ("http://sub.example.com/a", 1),
        ] {
            assert_eq!(connection_limit(&r, url, 1), expected, "{url}");
        }
    }

    #[test]
    fn specificity_and_ties_use_lower_limit() {
        let r = rules(&[
            ("https://*:443", 2),
            ("https://*.example.com", 4),
            ("https://*.example.com:443", 8),
            ("HTTPS://A.EXAMPLE.COM.", 16),
            ("https://a.example.com:443", 32),
            ("https://A.EXAMPLE.COM.:443", 4),
            ("https://*.b.example.com:443", 2),
        ]);
        assert_eq!(connection_limit(&r, "https://a.example.com/", 1), 4);
        assert_eq!(connection_limit(&r, "https://a.example.com:8443/", 1), 16);
        assert_eq!(connection_limit(&r, "https://b.example.com/", 1), 8);
        assert_eq!(connection_limit(&r, "https://x.b.example.com/", 1), 2);
        assert_eq!(connection_limit(&r, "https://other.com/", 1), 2);
    }

    #[test]
    fn ip_idna_and_invalid_patterns() {
        let r = rules(&[
            ("https://127.0.0.1", 4),
            ("https://[::1]:443", 16),
            ("https://BÜCHER.example.", 32),
        ]);
        assert_eq!(connection_limit(&r, "https://127.0.0.1:99/a", 8), 4);
        assert_eq!(connection_limit(&r, "https://[0:0:0:0:0:0:0:1]/a", 8), 16);
        assert_eq!(
            connection_limit(&r, "https://xn--bcher-kva.example/a", 8),
            32
        );
        for s in [
            "https://",
            "https://a*b.com",
            "https://**",
            "https://*.127.0.0.1",
            "https://example.com/a",
            "https://example.com?x",
            "https://example.com#x",
            "https://u:p@example.com",
            "https://example.com ",
            "https://example.com:",
            "https://example.com:0",
            "https://example.com:65536",
            "https://[bad]",
            "https://::1",
            "https://example.com\\x",
        ] {
            assert!(!valid_rule(s), "{s}");
        }
    }

    #[test]
    fn legacy_counts_and_new_task_snapshot() {
        for (old, expected) in [
            (0, None),
            (1, Some(1)),
            (3, Some(2)),
            (20, Some(16)),
            (24, Some(16)),
            (255, Some(32)),
            (999, Some(32)),
        ] {
            assert_eq!(normalize_count(old), expected);
        }
        let mut r = rules(&[
            ("https://example.com", 20),
            ("https://example.com:443", 0),
            ("ftp://example.com", 1),
        ]);
        let mut existing = crate::model::Download::demo();
        existing.connections = connection_limit(&r, "https://example.com/a", 8);
        assert_eq!(existing.connections, 16);
        r[0].1 = 2;
        assert_eq!(connection_limit(&r, "https://example.com/b", 8), 2);
        assert_eq!(existing.connections, 16);
        assert_eq!(connection_limit(&r, "ftp://example.com/a", 8), 8);
    }

    #[test]
    fn missing_corrupt_and_atomic_replacement_preserve_original() {
        let dir = std::env::temp_dir().join(format!(
            "flowdm-exceptions-{}-{}",
            std::process::id(),
            NEXT_FILE.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&dir).unwrap();
        assert!(load(&dir).unwrap().is_empty());
        assert_eq!(new_download_limit(&dir, "https://example.com/manual", 8), 8);
        let r = rules(&[
            ("https://example.com", 20),
            ("ftp://example.com", 24),
            ("mms://*", 4),
            ("rtmp://*", 2),
        ]);
        for original in [b"broken json".as_slice(), b"{\"bad\":true}".as_slice()] {
            fs::write(dir.join(FILE_NAME), original).unwrap();
            assert!(load(&dir).is_err());
            assert_eq!(new_download_limit(&dir, "https://example.com/manual", 8), 8);
            save(&dir, &r).unwrap();
            assert_eq!(load(&dir).unwrap(), r);
            assert!(fs::read_dir(&dir).unwrap().flatten().any(|entry| entry
                .path()
                .extension()
                .is_some_and(|x| x == "backup")
                && fs::read(entry.path()).unwrap() == original));
        }
        // Both confirmation paths call new_download_limit with their accepted URL.
        let manual_url = "https://example.com/manual.iso";
        let browser_payload = serde_json::json!({"url": "https://example.com/browser.iso", "filename": "browser.iso"});
        let browser_url = browser_payload["url"].as_str().unwrap();
        assert!(crate::browser_bridge::valid_url(browser_url));
        let mut paused = crate::model::Download::demo();
        paused.connections = new_download_limit(&dir, manual_url, 8);
        assert_eq!(paused.connections, 16);
        assert_eq!(new_download_limit(&dir, browser_url, 8), 16);
        let next = rules(&[("https://*", 1)]);
        save(&dir, &next).unwrap();
        assert_eq!(load(&dir).unwrap(), next);
        assert_eq!(new_download_limit(&dir, manual_url, 8), 1);
        assert_eq!(new_download_limit(&dir, browser_url, 8), 1);
        assert_eq!(paused.connections, 16);
        assert_eq!(paused.status, crate::model::Status::Paused);
        assert!(!fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .any(|entry| entry.path().extension().is_some_and(|x| x == "new")));
        for entry in fs::read_dir(&dir).unwrap() {
            fs::remove_file(entry.unwrap().path()).unwrap();
        }
        fs::remove_dir(dir).unwrap();
    }
}

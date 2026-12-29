#[path = "http_base64.rs"]
mod http_base64;
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct DownloadProxy {
    pub mode: u8,
    pub host: String,
    pub port: String,
    pub username: String,
    pub password: String,
    pub http: bool,
    pub https: bool,
    pub bypass: String,
}
impl DownloadProxy {
    pub fn validate(&self) -> io::Result<()> {
        if self.mode > 2
            || self.username.chars().any(char::is_control)
            || self.password.chars().any(char::is_control)
            || self.username.contains(':')
            || (self.username.is_empty() && !self.password.is_empty())
        {
            return Err(invalid("Configuração de proxy inválida."));
        }
        if self.mode == 2
            && (self.port.parse::<u16>().ok().filter(|p| *p > 0).is_none()
                || url::Host::parse(&self.host).is_err()
                || self
                    .host
                    .chars()
                    .any(|c| c.is_whitespace() || "/@?#;\\".contains(c))
                || (!self.http && !self.https))
        {
            return Err(invalid(
                "Informe host, porta e protocolo HTTP/HTTPS válidos para o proxy.",
            ));
        }
        Ok(())
    }
    fn route(&self, target: &url::Url) -> (u32, Option<String>) {
        if self.mode == 1 {
            return (4, None);
        }
        let bypass = self.bypass.split_whitespace().any(|prefix| {
            let prefix = prefix.to_ascii_lowercase();
            target
                .host_str()
                .is_some_and(|host| host.to_ascii_lowercase().starts_with(&prefix))
                || target.as_str().to_ascii_lowercase().starts_with(&prefix)
        });
        if self.mode == 2
            && !bypass
            && (if target.scheme() == "https" {
                self.https
            } else {
                self.http
            })
        {
            (3, Some(format!("{}:{}", self.host, self.port)))
        } else {
            (1, None)
        }
    }
}

#[derive(Clone, Default)]
pub struct HttpRequestOptions {
    pub reference: String,
    pub username: String,
    pub password: Option<String>,
    /// Session-only, allow-listed headers copied from an authenticated browser request.
    pub browser_headers: String,
    pub proxy: DownloadProxy,
    pub site_credentials: Vec<(String, String, String)>,
}
pub fn site_credential_prefix(value: &str) -> Option<url::Url> {
    let parsed = url::Url::parse(value.trim()).ok()?;
    if !matches!(parsed.scheme(), "https" | "http")
        || parsed.host_str().is_none()
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.query().is_some()
        || parsed.fragment().is_some()
    {
        return None;
    }
    if parsed.scheme() == "http" && !loopback_url(&parsed) {
        return None;
    }
    Some(parsed)
}
fn loopback_url(target: &url::Url) -> bool {
    match target.host() {
        Some(url::Host::Ipv4(ip)) => ip.is_loopback(),
        Some(url::Host::Ipv6(ip)) => ip.is_loopback(),
        _ => false,
    }
}
pub fn site_credentials_for_url<'a>(
    entries: &'a [(String, String, String)],
    target: &url::Url,
) -> Option<(&'a str, &'a str)> {
    entries
        .iter()
        .filter_map(|(prefix, user, password)| {
            let prefix = site_credential_prefix(prefix)?;
            let tail = target.path().strip_prefix(prefix.path())?;
            let path_ok = prefix.path().ends_with('/') || tail.is_empty() || tail.starts_with('/');
            (prefix.origin() == target.origin() && path_ok).then_some((
                prefix.path().len(),
                user.as_str(),
                password.as_str(),
            ))
        })
        .max_by_key(|(length, _, _)| *length)
        .map(|(_, user, password)| (user, password))
}
impl HttpRequestOptions {
    pub fn validate(&self, original: &str) -> io::Result<()> {
        self.proxy.validate()?;
        if !self.reference.is_empty()
            && (self.reference.len() > 32768
                || self.reference.chars().any(char::is_control)
                || !url::Url::parse(&self.reference).is_ok_and(|u| {
                    matches!(u.scheme(), "http" | "https")
                        && u.host_str().is_some()
                        && u.username().is_empty()
                        && u.password().is_none()
                }))
        {
            return Err(invalid("Informe uma referência HTTP ou HTTPS válida."));
        }
        if self.username.len() > 1024
            || self.username.contains(':')
            || self.username.chars().any(char::is_control)
            || self
                .password
                .as_ref()
                .is_some_and(|p| p.len() > 4096 || p.chars().any(char::is_control))
        {
            return Err(invalid("Usuário ou senha inválidos."));
        }
        if !self.username.is_empty() && !original.starts_with("https://") {
            return Err(invalid("A autenticação por usuário e senha exige HTTPS."));
        }
        if !self.username.is_empty() && self.password.as_ref().is_none_or(|p| p.is_empty()) {
            return Err(invalid(
                "Informe novamente a senha nas propriedades do arquivo.",
            ));
        }
        if self.username.is_empty() && self.password.as_ref().is_some_and(|p| !p.is_empty()) {
            return Err(invalid("Informe o usuário para utilizar uma senha."));
        }
        if original.starts_with("http://")
            && !self.reference.is_empty()
            && url::Url::parse(&self.reference).is_ok_and(|u| u.scheme() == "https")
        {
            return Err(invalid(
                "Uma referência HTTPS não pode ser enviada a um download HTTP.",
            ));
        }
        Ok(())
    }
    fn request_headers(&self, original: &str, headers: &str) -> io::Result<String> {
        self.validate(original)?;
        let mut headers = headers.to_owned();
        if !self.reference.is_empty() {
            let mut reference =
                url::Url::parse(&self.reference).map_err(|_| invalid("Referência inválida."))?;
            reference.set_fragment(None);
            // Avoid sending a secure page URL over unencrypted HTTP.
            if original.starts_with("https://") || reference.scheme() == "http" {
                headers.push_str(&format!("Referer: {}\r\n", reference.as_str()));
            }
        }
        if !self.username.is_empty() {
            let plain = format!(
                "{}:{}",
                self.username,
                self.password.as_deref().unwrap_or_default()
            );
            headers.push_str(&format!(
                "Authorization: Basic {}\r\n",
                http_base64::base64_encode(plain.as_bytes())
            ));
        }
        if !self.browser_headers.is_empty() {
            let target = url::Url::parse(original).map_err(|_| invalid("URL inválida."))?;
            if target.scheme() == "https"
                && matches!(
                    target.host_str(),
                    Some(
                        "drive.usercontent.google.com"
                            | "takeout-download-drive.usercontent.google.com"
                    )
                )
            {
                headers.push_str(&self.browser_headers);
            }
        }
        Ok(headers)
    }
}

// Redirects are opt-in. Cross-origin redirects are accepted only from HTTPS
// to HTTPS; an HTTP -> HTTPS upgrade is also allowed for the same host and
// default ports. Sensitive request headers are dropped across origins. A
// redirected representation must not reuse validators or partial ranges.
const MAX_TRANSFER_REDIRECTS: usize = 5;
struct GetResponse {
    request: Internet,
    _connection: Internet,
    _session: Internet,
    status: u32,
    redirected: bool,
}
fn transfer_redirect_target(base: &url::Url, location: &str) -> io::Result<url::Url> {
    if location.is_empty()
        || location.len() > 32768
        || location.chars().any(|c| c.is_control())
        || location.contains('\\')
    {
        return Err(invalid("Location invalido."));
    }
    let mut target = base
        .join(location)
        .map_err(|_| invalid("Location invalido."))?;
    let same_origin = target.origin() == base.origin();
    let upgrade = base.scheme() == "http"
        && target.scheme() == "https"
        && base.host_str() == target.host_str()
        && base.port_or_known_default() == Some(80)
        && target.port_or_known_default() == Some(443);
    let secure_cross_origin = base.scheme() == "https" && target.scheme() == "https";
    if !matches!(target.scheme(), "http" | "https")
        || target.host_str().is_none()
        || !target.username().is_empty()
        || target.password().is_some()
        || (!same_origin && !upgrade && !secure_cross_origin)
    {
        return Err(invalid(
            "Redirecionamento para outra origem ou protocolo recusado. Use o link final.",
        ));
    }
    target.set_fragment(None);
    if target.as_str().len() > 32768 {
        return Err(invalid("URL de redirecionamento muito longa."));
    }
    Ok(target)
}

fn strip_sensitive_redirect_headers(headers: &str) -> String {
    headers
        .lines()
        .filter(|line| {
            let Some((name, _)) = line.split_once(':') else {
                return true;
            };
            !name.trim().eq_ignore_ascii_case("Authorization")
                && !name.trim().eq_ignore_ascii_case("Proxy-Authorization")
                && !name.trim().eq_ignore_ascii_case("Cookie")
                && !name.trim().eq_ignore_ascii_case("Referer")
        })
        .map(|line| format!("{line}\r\n"))
        .collect()
}

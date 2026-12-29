fn managed_folder(p: &std::path::Path) -> bool {
    let base = default_folder();
    (0..queues::CATEGORY_FOLDER_NAMES.len()).any(|i| p == queues::category_default_folder(&base, i))
}
fn available_folder(p: &std::path::Path) -> bool {
    p.is_dir() || (!p.exists() && managed_folder(p))
}
fn prepare_download_parent(dest: &std::path::Path) -> std::io::Result<()> {
    if let Some(p) = dest.parent() {
        if !p.is_dir() && managed_folder(p) {
            std::fs::create_dir_all(p)?;
        }
    }
    Ok(())
}
fn default_folder() -> PathBuf {
    std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("C:\\Users\\Public"))
        .join("Downloads")
}
fn default_destination() -> String {
    default_folder()
        .join(format!(
            "download-{}.bin",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs()
        ))
        .to_string_lossy()
        .into_owned()
}
// Filename suggested from the URL path only. Server headers and redirect handling
// require a separate WinHTTP metadata step (not assumed here).
fn suggested_http_filename(url: &str) -> Option<String> {
    let u = url.trim();
    if !(u.starts_with("https://") || u.starts_with("http://")) {
        return None;
    }
    let authority_path = u.split_once("://")?.1;
    let (authority, path) = authority_path.split_once('/')?;
    if authority.is_empty() || authority.contains('@') || authority.contains('\\') {
        return None;
    }
    let leaf = path.split(['?', '#']).next()?.rsplit('/').next()?;
    if leaf.is_empty() || leaf.len() > 240 {
        return None;
    }
    let bytes = leaf.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hi = bytes.get(i + 1)?.to_ascii_lowercase();
            let lo = bytes.get(i + 2)?.to_ascii_lowercase();
            let hex = |b: u8| -> Option<u8> {
                match b {
                    b'0'..=b'9' => Some(b - b'0'),
                    b'a'..=b'f' => Some(b - b'a' + 10),
                    _ => None,
                }
            };
            decoded.push(hex(hi)? * 16 + hex(lo)?);
            i += 3;
        } else {
            decoded.push(bytes[i]);
            i += 1;
        }
    }
    let name = String::from_utf8(decoded).ok()?;
    if crate::torrent::validate_component(&name).is_err() {
        return None;
    }
    Some(name)
}
const CONFIRMATION_METADATA_WAIT: std::time::Duration = std::time::Duration::from_secs(5);
const CONFIRMATION_TLS_TEXT: &str =
    "HTTPS protege o tráfego com TLS validado pelo Windows. HTTP não é criptografado; prefira HTTPS.";

unsafe fn automatic_confirmation_destination(h: Hwnd) -> bool {
    (*APP)
        .suggested_destinations
        .get(&h)
        .is_some_and(|expected| *expected == get_text(item(h, 306)))
}
unsafe fn set_confirmation_wait(h: Hwnd, pending: bool) {
    enable(h, 311, !pending);
    enable(h, 312, !pending);
    set_text(
        item(h, 310),
        if pending {
            ui_text("Aguardando término da operação...")
        } else {
            ui_text(CONFIRMATION_TLS_TEXT)
        },
    );
}
unsafe fn cancel_confirmation_metadata(h: Hwnd) {
    if let Some(pending) = (*APP).metadata_pending.remove(&h) {
        (*APP).metadata_service.cancel_key(pending.key);
        set_confirmation_wait(h, false);
    }
}
unsafe fn refresh_confirmation_metadata(h: Hwnd, url: &str, provided: Option<&str>) {
    // EN_CHANGE can fire before the controls are fully created.
    if (*APP).closing || !automatic_confirmation_destination(h) {
        return;
    }
    cancel_confirmation_metadata(h);
    if !crate::browser_bridge::valid_url(url) {
        return;
    }
    let fallback = confirmation_fallback(url, provided);
    update_named_destination(h, &fallback);
    if !automatic_confirmation_destination(h) {
        return;
    }
    // A generated Drive archive may reject or consume its signed URL on HEAD/range probes.
    // The pinned metadata probe deliberately bypasses Windows proxies. Never
    // expose the destination to it when the user requested proxy routing.
    if crate::browser_bridge::google_download_url(url)
        || read_download_proxy(&(*APP).persistence_dir).map_or(true, |p| p.mode != 0)
    {
        return;
    }
    let key = (*APP).metadata_next_key;
    (*APP).metadata_next_key = key.checked_add(1).expect("metadata key exhausted");
    let mut request = crate::metadata_service::MetadataRequest::automatic(key, key, url);
    request.provided_filename = provided
        .filter(|name| {
            !crate::http_filename::is_provisional_filename(name)
                && crate::browser_bridge::valid_filename(name)
        })
        .map(str::to_owned);
    let job_id = (*APP).metadata_service.request(request);
    (*APP).metadata_pending.insert(
        h,
        ConfirmationMetadata {
            key,
            job_id,
            url: url.to_owned(),
            deadline: Instant::now() + CONFIRMATION_METADATA_WAIT,
        },
    );
    set_confirmation_wait(h, true);
}
fn confirmation_fallback(url: &str, provided: Option<&str>) -> String {
    provided
        .filter(|name| {
            !crate::http_filename::is_provisional_filename(name)
                && crate::browser_bridge::valid_filename(name)
        })
        .map(str::to_owned)
        .or_else(|| {
            suggested_http_filename(url).filter(|name| {
                !crate::http_filename::is_provisional_filename(name)
                    && crate::browser_bridge::valid_filename(name)
            })
        })
        .unwrap_or_else(|| {
            Path::new(&default_destination())
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        })
}
unsafe fn poll_confirmation_metadata() {
    if (*APP).closing {
        return;
    }
    for _ in 0..32 {
        let Some(result) = (*APP).metadata_service.poll() else {
            break;
        };
        let window = (*APP)
            .metadata_pending
            .iter()
            .find_map(|(&h, p)| (p.key == result.key).then_some(h));
        let Some(h) = window else {
            continue;
        };
        let url = get_text(item(h, 301));
        if !(*APP)
            .metadata_pending
            .get(&h)
            .is_some_and(|p| p.matches(&result, &url))
        {
            continue;
        }
        cancel_confirmation_metadata(h);
        if automatic_confirmation_destination(h) {
            if let Some(name) = result.outcome.filename() {
                update_named_destination(h, name);
            }
        }
    }
    let now = Instant::now();
    let expired: Vec<Hwnd> = (*APP)
        .metadata_pending
        .iter()
        .filter_map(|(&h, p)| (now >= p.deadline).then_some(h))
        .collect();
    for h in expired {
        cancel_confirmation_metadata(h);
    }
}
unsafe fn update_named_destination(h: Hwnd, name: &str) {
    if !automatic_confirmation_destination(h) || !crate::browser_bridge::valid_filename(name) {
        return;
    }
    let current = get_text(item(h, 306));
    let selected = SendMessageW(item(h, 303), 0x147, 0, 0).clamp(0, 6) as usize;
    let category = if (*APP).manual_category_selection.contains(&h) {
        selected
    } else {
        queues::classify(name)
    };
    let original_folder = Path::new(&current)
        .parent()
        .unwrap_or_else(|| Path::new(""))
        .to_path_buf();
    let preferred_folder = PathBuf::from(&(*APP).remembered_paths[category]);
    let folder = if available_folder(&preferred_folder) {
        preferred_folder
    } else {
        original_folder
    };
    if !available_folder(&folder) {
        return;
    }
    let mut reserved: Vec<PathBuf> = (*APP)
        .downloads
        .iter()
        .map(|d| PathBuf::from(&d.destination))
        .collect();
    reserved.extend(
        (*APP)
            .confirm_windows
            .iter()
            .copied()
            .filter(|&other| other != h)
            .map(|other| PathBuf::from(get_text(item(other, 306)))),
    );
    if let Some(candidate) = numbered_destination(&folder, name, &reserved) {
        let suggestion = candidate.to_string_lossy().into_owned();
        if selected != category {
            SendMessageW(item(h, 303), 0x14e, category, 0);
        }
        // Mark before the synchronous EN_CHANGE from SetWindowText.
        (*APP).suggested_destinations.insert(h, suggestion.clone());
        set_text(item(h, 306), &suggestion);
    }
}
fn numbered_destination(folder: &Path, name: &str, reserved: &[PathBuf]) -> Option<PathBuf> {
    let path = Path::new(name);
    let stem = path.file_stem()?.to_str()?;
    let ext = path.extension().and_then(|s| s.to_str());
    for n in 1..=10000 {
        let leaf = if n == 1 {
            name.to_owned()
        } else {
            format!(
                "{stem}_{n}{}",
                ext.map(|e| format!(".{e}")).unwrap_or_default()
            )
        };
        let candidate = folder.join(leaf);
        let taken = reserved.iter().any(|p| {
            p.to_string_lossy()
                .eq_ignore_ascii_case(&candidate.to_string_lossy())
        });
        if !taken
            && !candidate.exists()
            && !PathBuf::from(format!("{}.part", candidate.display())).exists()
        {
            return Some(candidate);
        }
    }
    None
}
#[cfg(test)]
mod filename_tests {
    use super::*;
    #[test]
    fn cancelled_main_row_shows_status_and_clears_transfer_cells() {
        let mut download = Download::demo();
        download.status = Status::Cancelled;
        download.total_known = true;
        download.total = 10_000;
        download.cancelled_bytes = 447;
        download.actual_rate = 8_192;
        download.last_rate = 8_192;
        download.last_remaining = 7_860;

        let (progress, remaining, rate) = cancelled_row_cells(&download, 0);

        assert_eq!(progress, tr(0, "cancelled"));
        assert_eq!(remaining, "");
        assert_eq!(rate, "");
    }

    #[test]
    fn progress_text_is_clamped_and_keeps_saved_progress_in_error_state() {
        let mut download = Download::demo();
        download.real = true;
        download.status = Status::Error;
        download.total_known = true;
        download.total = 100;
        download.parts = [0; 32];
        download.parts[0] = 150;
        // Item 07: error state never reads 100%, even past the byte count.
        assert_eq!(list_progress_value(&download, 0).as_deref(), Some("99,99%"));
    }

    #[test]
    fn removing_torrent_row_shows_stopping_state_instead_of_stale_percentage() {
        let mut download = Download::demo();
        download.real = true;
        download.url = "magnet:?xt=urn:btih:0123456789abcdef".into();
        download.status = Status::Stopping;
        download.total_known = true;
        download.total = 10_000;
        download.parts = [0; 32];
        download.parts[0] = 9_999;

        assert_eq!(list_progress_value(&download, 0), None);
    }

    #[test]
    fn global_limit_unit_uses_existing_localized_kbytes_label() {
        assert_eq!(tr(28, "KBytes/seg"), "KBytes/seg");
        assert_eq!(tr(0, "KBytes/seg"), "KB/s");
        let label =
            tr(28, "Limite global de velocidade (KiB/s):").replace("KiB/s", tr(28, "KBytes/seg"));
        assert!(!label.contains("KiB/s"));
    }

    #[test]
    fn metadata_reply_requires_current_job_url_and_deadline() {
        use crate::metadata_service::{MetadataOutcome, MetadataResult};
        let url = "https://example.org/download?id=1";
        let mut pending = ConfirmationMetadata {
            key: 41,
            job_id: 20,
            url: url.to_owned(),
            deadline: Instant::now() + std::time::Duration::from_secs(20),
        };
        let mut reply = MetadataResult {
            job_id: 20,
            key: 41,
            generation: 41,
            url: url.to_owned(),
            outcome: MetadataOutcome::SkippedManual,
        };
        assert!(pending.matches(&reply, url));
        assert!(!pending.matches(&reply, "https://example.org/download?id=2"));
        reply.job_id = 19;
        assert!(!pending.matches(&reply, url));
        reply.job_id = 20;
        reply.key = 40;
        assert!(!pending.matches(&reply, url));
        reply.key = 41;
        reply.generation = 40;
        assert!(!pending.matches(&reply, url));
        reply.generation = 41;
        pending.deadline = Instant::now();
        assert!(!pending.matches(&reply, url));
    }
    #[test]
    fn confirmation_fallback_ignores_browser_temporary_name() {
        assert_eq!(
            confirmation_fallback(
                "https://example.org/archive.zip",
                Some("Unconfirmed 123.crdownload")
            ),
            "archive.zip"
        );
        assert_eq!(
            confirmation_fallback("https://example.org/archive.zip", Some("file.pdf")),
            "file.pdf"
        );
        assert_eq!(
            confirmation_fallback("https://example.org/archive.zip", Some("../evil.exe")),
            "archive.zip"
        );
        assert!(confirmation_fallback("https://example.org/", None).ends_with(".bin"));
    }
    #[test]
    fn repeated_downloads_preserve_extensions_and_existing_files() {
        let dir = std::env::temp_dir().join(format!("fluxodm-names-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let base = dir.join("7z2606-x64.exe");
        std::fs::write(&base, b"original").unwrap();
        let two = numbered_destination(&dir, "7z2606-x64.exe", &[]).unwrap();
        assert_eq!(two.file_name().unwrap(), "7z2606-x64_2.exe");
        std::fs::write(&two, b"second").unwrap();
        let three = numbered_destination(&dir, "7z2606-x64.exe", &[]).unwrap();
        assert_eq!(three.file_name().unwrap(), "7z2606-x64_3.exe");
        let four = numbered_destination(&dir, "7z2606-x64.exe", &[three]).unwrap();
        assert_eq!(four.file_name().unwrap(), "7z2606-x64_4.exe");
        std::fs::write(dir.join("archive.zip.part"), b"active").unwrap();
        assert_eq!(
            numbered_destination(&dir, "archive.zip", &[])
                .unwrap()
                .file_name()
                .unwrap(),
            "archive_2.zip"
        );
        assert_eq!(std::fs::read(&base).unwrap(), b"original");
        assert_eq!(queues::classify("7z2606-x64_3.exe"), 4);
        assert_eq!(queues::classify("archive_2.zip"), 1);
        assert_eq!(queues::classify("Ubuntu.iso"), 0);
        assert_eq!(queues::classify("document.pdf"), 2);
        assert_eq!(queues::classify("song.mp3"), 3);
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn extracts_http_filename_without_query() {
        assert_eq!(
            suggested_http_filename("https://example.org/ubuntu%2026.iso?token=abc"),
            Some("ubuntu 26.iso".to_owned())
        );
        assert_eq!(
            suggested_http_filename("https://example.org/releases/Windows11.iso?t=123"),
            Some("Windows11.iso".to_owned())
        );
        assert_eq!(
            suggested_http_filename("http://example.org/path/a.zip#fragment"),
            Some("a.zip".to_owned())
        );
    }
    #[test]
    fn rejects_unsafe_filename_and_credentials() {
        for url in [
            "magnet:?xt=urn:btih:abc",
            "https://example.org/",
            "https://example.org/a%2Fb.iso",
            "https://example.org/CON.txt",
            "https://example.org/%2e%2e",
            "https://user@example.org/file.bin",
            "https://example.org/abc%00.pdf",
            "https://example.org/a%XY.txt",
        ] {
            assert!(suggested_http_filename(url).is_none(), "{url}");
        }
    }
}
unsafe fn valid_new_download(h: Hwnd, url: &str, path: &str) -> bool {
    let p = PathBuf::from(path);
    let mut part = p.as_os_str().to_os_string();
    part.push(".part");
    let error = if !(url.starts_with("https://") || url.starts_with("http://"))
        || url.chars().any(|c| c.is_control())
    {
        Some(ui_text(
            "Informe uma URL HTTP ou HTTPS válida. Use o botão Magnet para torrents.",
        ))
    } else if !p.is_absolute()
        || p.file_name().is_none()
        || !p.parent().is_some_and(available_folder)
    {
        Some(ui_text(
            "Use um caminho completo, com nome de arquivo, dentro de uma pasta existente.",
        ))
    } else if p.exists() || PathBuf::from(part).exists() {
        Some(ui_text("O destino ou seu .part já existe. Escolha outro nome; nenhum arquivo será sobrescrito."))
    } else {
        None
    };
    if let Some(error) = error {
        MessageBoxW(h, wide(error).as_ptr(), wide("FlowDM").as_ptr(), 0x30);
        false
    } else {
        true
    }
}

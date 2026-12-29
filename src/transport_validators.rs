fn strong_etag(value: Option<String>) -> Option<String> {
    value.filter(|v| {
        let bytes = v.as_bytes();
        bytes.len() >= 2
            && bytes[0] == b'"'
            && bytes[bytes.len() - 1] == b'"'
            && bytes[1..bytes.len() - 1]
                .iter()
                .all(|&b| b == 0x21 || (0x23..=0x7e).contains(&b) || b >= 0x80)
    })
}
// RFC 9110 permits a Last-Modified date as a strong validator when the
// client has a Date at least 60 seconds later and no entity tag exists.
fn strong_modified_date(last_modified: Option<String>, date: Option<String>) -> Option<String> {
    let modified = httpdate::parse_http_date(last_modified.as_deref()?).ok()?;
    let response_date = httpdate::parse_http_date(date.as_deref()?).ok()?;
    let age = response_date.duration_since(modified).ok()?;
    (age.as_secs() >= 60).then(|| httpdate::fmt_http_date(modified))
}
fn google_range_url(url: &str) -> bool {
    url::Url::parse(url).is_ok_and(|parsed| {
        parsed.scheme() == "https"
            && matches!(
                parsed.host_str(),
                Some(
                    "drive.usercontent.google.com"
                        | "takeout-download-drive.usercontent.google.com"
                )
            )
    })
}
const GOOGLE_ZIP_TAG_PREFIX: &str = "google-zip-tag:";
fn google_archive_url(url: &str) -> bool {
    url::Url::parse(url).is_ok_and(|parsed| {
        parsed.scheme() == "https"
            && parsed.host_str() == Some("takeout-download-drive.usercontent.google.com")
            && parsed.port_or_known_default() == Some(443)
            && parsed.username().is_empty()
            && parsed.password().is_none()
            && parsed.query().is_some_and(|query| !query.is_empty())
            && parsed.path().starts_with("/download/")
            && parsed.path().to_ascii_lowercase().ends_with(".zip")
    })
}
fn google_zip_tag(url: &str, etag: &str) -> Option<String> {
    if !google_archive_url(url)
        || etag.is_empty()
        || etag.len() > 4096
        || !etag.bytes().all(|b| (0x21..=0x7e).contains(&b))
    {
        return None;
    }
    let digest = ring::digest::digest(&ring::digest::SHA256, etag.as_bytes());
    let hex: String = digest.as_ref().iter().map(|b| format!("{b:02x}")).collect();
    Some(format!("{GOOGLE_ZIP_TAG_PREFIX}{hex}"))
}
fn is_google_zip_tag(value: &str) -> bool {
    value
        .strip_prefix(GOOGLE_ZIP_TAG_PREFIX)
        .is_some_and(|hash| hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()))
}
fn append_if_range(headers: &mut String, validator: &str) {
    // An opaque/weak Google archive tag is only a consistency check.
    // RFC 9110 prohibits using an ETag that is weak in If-Range.
    if !is_google_zip_tag(validator) {
        headers.push_str(&format!("If-Range: {validator}\r\n"));
    }
}
fn validate_google_zip(mut file: impl Read + Seek) -> io::Result<()> {
    file.seek(SeekFrom::Start(0))?;
    let mut archive = zip::ZipArchive::new(file)
        .map_err(|_| invalid("Arquivo ZIP do Google inválido; parcial preservado."))?;
    let mut buffer = [0u8; 65536];
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|_| invalid("Entrada ZIP do Google inválida; parcial preservado."))?;
        let expected_size = entry.size();
        let expected_crc = entry.crc32();
        let mut crc = crc32fast::Hasher::new();
        let mut size = 0u64;
        loop {
            let count = entry.read(&mut buffer)?;
            if count == 0 {
                break;
            }
            size = size
                .checked_add(count as u64)
                .ok_or_else(|| invalid("Tamanho ZIP excedido."))?;
            if size > expected_size {
                return Err(invalid("Tamanho ZIP divergente."));
            }
            crc.update(&buffer[..count]);
        }
        if size != expected_size || crc.finalize() != expected_crc {
            return Err(invalid(
                "CRC ou tamanho ZIP divergente; parcial preservado.",
            ));
        }
    }
    Ok(())
}
fn verify_google_archive_before_publish(
    file: &mut File,
    validator: Option<&str>,
) -> io::Result<()> {
    if validator.is_some_and(is_google_zip_tag) {
        validate_google_zip(file)?;
    }
    Ok(())
}
fn valid_resume_validator(url: &str, value: Option<&str>) -> bool {
    value.is_some_and(|value| {
        strong_etag(Some(value.to_owned())).is_some()
            || (google_archive_url(url) && is_google_zip_tag(value))
            || (google_range_url(url)
                && httpdate::parse_http_date(value)
                    .is_ok_and(|date| httpdate::fmt_http_date(date) == value))
    })
}

// Entity tags are scoped to a resource, not globally unique. A refreshed
// signed URL may change its query, but never silently switch origin or path.
pub fn same_resume_resource(original: &str, candidate: &str) -> bool {
    if parse_url(original).is_err() || parse_url(candidate).is_err() {
        return false;
    }
    let (Ok(original), Ok(candidate)) = (url::Url::parse(original), url::Url::parse(candidate))
    else {
        return false;
    };
    original.origin() == candidate.origin() && original.path() == candidate.path()
}
unsafe fn response_validator(request: Handle, url: &str) -> io::Result<Option<String>> {
    let etag = header(request, "ETag")?;
    if let Some(etag) = etag {
        return Ok(strong_etag(Some(etag.clone())).or_else(|| google_zip_tag(url, &etag)));
    }
    if !google_range_url(url) {
        return Ok(None);
    }
    Ok(strong_modified_date(
        header(request, "Last-Modified")?,
        header(request, "Date")?,
    ))
}
#[cfg(test)]
#[test]
fn google_resume_requires_strong_date_or_etag() {
    let url = "https://takeout-download-drive.usercontent.google.com/download/archive.zip";
    let modified = "Wed, 21 Oct 2015 07:28:00 GMT";
    let date = "Wed, 21 Oct 2015 07:29:00 GMT";
    assert_eq!(
        strong_modified_date(Some(modified.into()), Some(date.into())).as_deref(),
        Some(modified)
    );
    assert!(strong_modified_date(
        Some(modified.into()),
        Some("Wed, 21 Oct 2015 07:28:59 GMT".into())
    )
    .is_none());
    assert!(strong_modified_date(Some(modified.into()), None).is_none());
    assert!(valid_resume_validator(url, Some(modified)));
    assert!(!valid_resume_validator(
        "https://example.org/archive.zip",
        Some(modified)
    ));
    assert!(!valid_resume_validator(url, Some("W/\"weak\"")));
    assert!(valid_resume_validator(url, Some("\"strong\"")));
}
#[cfg(test)]
#[test]
fn google_zip_weak_tag_is_scoped_and_never_sent_as_if_range() {
    let url = "https://takeout-download-drive.usercontent.google.com/download/archive.zip?token=synthetic";
    let tag = google_zip_tag(url, "W/\"archive\"").unwrap();
    assert!(valid_resume_validator(url, Some(&tag)));
    assert_ne!(tag, google_zip_tag(url, "W/\"changed\"").unwrap());
    assert!(google_zip_tag(
        "https://example.org/archive.zip?token=synthetic",
        "W/\"archive\""
    )
    .is_none());
    assert!(!valid_resume_validator(
        "https://example.org/archive.zip",
        Some(&tag)
    ));
    assert!(google_zip_tag(
        "https://takeout-download-drive.usercontent.google.com/download/archive.zip",
        "W/\"archive\""
    )
    .is_none());
    assert!(google_zip_tag(url, "bad\r\nvalue").is_none());
    let mut headers = String::from("Range: bytes=0-65535\r\n");
    append_if_range(&mut headers, &tag);
    assert_eq!(headers, "Range: bytes=0-65535\r\n");
}
#[cfg(test)]
#[test]
fn google_zip_integrity_rejects_corrupt_entry() {
    let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    writer
        .start_file(
            "fixture.txt",
            zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored),
        )
        .unwrap();
    writer.write_all(b"fixture-payload").unwrap();
    let mut data = writer.finish().unwrap().into_inner();
    assert!(validate_google_zip(std::io::Cursor::new(&data)).is_ok());
    let offset = data
        .windows(b"fixture-payload".len())
        .position(|window| window == b"fixture-payload")
        .unwrap();
    data[offset] ^= 0x01;
    assert!(validate_google_zip(std::io::Cursor::new(&data)).is_err());
}
#[cfg(test)]
#[test]
fn rejects_invalid_etag_for_resume() {
    for v in ["W/\"abc\"", "\"", "\"a\r\nb\"", "\"a b\"", "\"a\"b\""] {
        assert!(strong_etag(Some(v.into())).is_none());
    }
    assert_eq!(strong_etag(Some("\"abc\"".into())), Some("\"abc\"".into()));
}

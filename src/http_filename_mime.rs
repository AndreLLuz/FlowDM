/// Mapeia `Content-Type` conhecido para uma extensao controlada.
///
/// Tipos genericos (`application/octet-stream`, `binary/octet-stream`) e tipos
/// desconhecidos retornam `None`: nunca sao evidencia suficiente para trocar
/// uma extensao existente. Parametros como `; charset=utf-8` sao ignorados.
pub fn mime_extension(content_type: &str) -> Option<&'static str> {
    let essence = content_type.split(';').next().unwrap_or("").trim();
    if essence.is_empty() {
        return None;
    }
    let lower = essence.to_ascii_lowercase();
    match lower.as_str() {
        "application/pdf" | "application/x-pdf" => Some("pdf"),
        "application/zip"
        | "application/x-zip"
        | "application/x-zip-compressed"
        | "multipart/x-zip" => Some("zip"),
        "application/vnd.rar" | "application/x-rar-compressed" | "application/x-rar" => Some("rar"),
        "application/x-7z-compressed" => Some("7z"),
        "application/x-tar" | "application/tar" => Some("tar"),
        "application/gzip" | "application/x-gzip" => Some("gz"),
        "application/x-bzip2" | "application/bzip2" => Some("bz2"),
        "application/x-xz" => Some("xz"),
        "application/zstd" | "application/x-zstd" => Some("zst"),
        "application/x-iso9660-image" | "application/x-cd-image" | "application/iso-image" => {
            Some("iso")
        }
        "application/vnd.microsoft.portable-executable"
        | "application/x-msdownload"
        | "application/x-msdos-program"
        | "application/x-dosexec"
        | "application/x-exe" => Some("exe"),
        "application/x-msi" | "application/x-ms-installer" | "application/vnd.microsoft.msi" => {
            Some("msi")
        }
        "application/vnd.android.package-archive" => Some("apk"),
        "application/msword" => Some("doc"),
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document" => Some("docx"),
        "application/vnd.ms-excel" => Some("xls"),
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet" => Some("xlsx"),
        "application/vnd.ms-powerpoint" => Some("ppt"),
        "application/vnd.openxmlformats-officedocument.presentationml.presentation" => Some("pptx"),
        "application/vnd.oasis.opendocument.text" => Some("odt"),
        "application/vnd.oasis.opendocument.spreadsheet" => Some("ods"),
        "application/epub+zip" => Some("epub"),
        "application/rtf" | "text/rtf" => Some("rtf"),
        "application/x-bittorrent" => Some("torrent"),
        "text/plain" => Some("txt"),
        "text/csv" | "application/csv" => Some("csv"),
        "text/html" => Some("html"),
        "application/xml" | "text/xml" => Some("xml"),
        "application/json" => Some("json"),
        "image/jpeg" | "image/jpg" => Some("jpg"),
        "image/png" => Some("png"),
        "image/gif" => Some("gif"),
        "image/webp" => Some("webp"),
        "image/bmp" | "image/x-ms-bmp" => Some("bmp"),
        "image/svg+xml" => Some("svg"),
        "image/tiff" => Some("tiff"),
        "image/x-icon" | "image/vnd.microsoft.icon" => Some("ico"),
        "audio/mpeg" | "audio/mp3" => Some("mp3"),
        "audio/mp4" | "audio/x-m4a" => Some("m4a"),
        "audio/wav" | "audio/x-wav" | "audio/wave" => Some("wav"),
        "audio/flac" | "audio/x-flac" => Some("flac"),
        "audio/ogg" | "application/ogg" => Some("ogg"),
        "audio/opus" => Some("opus"),
        "audio/aac" => Some("aac"),
        "audio/x-ms-wma" => Some("wma"),
        "video/mp4" => Some("mp4"),
        "video/x-m4v" => Some("m4v"),
        "video/x-matroska" => Some("mkv"),
        "video/webm" => Some("webm"),
        "video/quicktime" => Some("mov"),
        "video/x-msvideo" | "video/avi" => Some("avi"),
        "video/x-ms-wmv" => Some("wmv"),
        "video/mpeg" => Some("mpg"),
        "video/mp2t" => Some("ts"),
        "video/ogg" => Some("ogv"),
        _ => None,
    }
}

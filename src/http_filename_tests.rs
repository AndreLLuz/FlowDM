#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn automatic() -> DestinationState {
        DestinationState::Automatic
    }

    fn assert_safe(name: &str) {
        assert!(
            crate::browser_bridge::valid_filename(name),
            "nome sanitizado deve ser aceito pelo host: {name:?}"
        );
    }

    #[test]
    fn parses_quoted_and_unquoted_filenames() {
        let quoted = parse_content_disposition("attachment; filename=\"Relatorio Final.pdf\"");
        assert_eq!(quoted.disposition_type, "attachment");
        assert_eq!(quoted.filename.as_deref(), Some("Relatorio Final.pdf"));
        assert_eq!(quoted.filename_ext, None);

        let unquoted = parse_content_disposition("ATTACHMENT; FILENAME=relatorio.pdf; size=42");
        assert_eq!(unquoted.filename.as_deref(), Some("relatorio.pdf"));

        let semicolon = parse_content_disposition(
            "attachment; filename=\"a;b.txt\"; filename*=UTF-8''outro.txt",
        );
        assert_eq!(semicolon.filename.as_deref(), Some("a;b.txt"));
        assert_eq!(semicolon.filename_ext.as_deref(), Some("outro.txt"));

        let escaped = parse_content_disposition("inline; filename=\"say \\\"hi\\\".txt\"");
        assert_eq!(escaped.filename.as_deref(), Some("say \"hi\".txt"));
        assert_eq!(escaped.disposition_type, "inline");

        assert_eq!(
            parse_content_disposition("attachment; filename=\"sem-fechamento.pdf").filename,
            None
        );
    }

    #[test]
    fn decodes_rfc5987_utf8_and_prefers_filename_ext() {
        let parsed = parse_content_disposition(
            "attachment; filename=\"fallback.pdf\"; filename*=UTF-8''Relat%C3%B3rio%20Final.pdf",
        );
        assert_eq!(parsed.filename.as_deref(), Some("fallback.pdf"));
        assert_eq!(
            parsed.filename_ext.as_deref(),
            Some("Relat\u{00F3}rio Final.pdf")
        );

        let meta = FilenameMetadata {
            content_disposition: Some(
                "attachment; filename=\"fallback.pdf\"; filename*=utf-8'pt-BR'A%C3%A7%C3%A3o%20e%20Cora%C3%A7%C3%A3o.pdf",
            ),
            ..Default::default()
        };
        assert_eq!(
            meta.resolve(automatic()).as_deref(),
            Some("A\u{00E7}\u{00E3}o e Cora\u{00E7}\u{00E3}o.pdf")
        );
    }

    #[test]
    fn rfc5987_falls_back_to_filename_when_ext_value_is_invalid() {
        let bad_percent = FilenameMetadata {
            content_disposition: Some(
                "attachment; filename=\"ok.pdf\"; filename*=UTF-8''bad%ZZ.pdf",
            ),
            ..Default::default()
        };
        assert_eq!(bad_percent.resolve(automatic()).as_deref(), Some("ok.pdf"));

        let bad_charset = FilenameMetadata {
            content_disposition: Some(
                "attachment; filename=\"ok.pdf\"; filename*=x-unknown''outro.pdf",
            ),
            ..Default::default()
        };
        assert_eq!(bad_charset.resolve(automatic()).as_deref(), Some("ok.pdf"));

        let latin1 = FilenameMetadata {
            content_disposition: Some("attachment; filename*=ISO-8859-1''caf%E9.pdf"),
            ..Default::default()
        };
        assert_eq!(
            latin1.resolve(automatic()).as_deref(),
            Some("caf\u{00E9}.pdf")
        );
    }

    #[test]
    fn preserves_accents_and_unicode_names() {
        let accents = FilenameMetadata {
            content_disposition: Some(
                "attachment; filename=\"A\u{00E7}\u{00E3}o e Cora\u{00E7}\u{00E3}o.pdf\"",
            ),
            ..Default::default()
        };
        assert_eq!(
            accents.resolve(automatic()).as_deref(),
            Some("A\u{00E7}\u{00E3}o e Cora\u{00E7}\u{00E3}o.pdf")
        );

        for name in [
            "日本語ファイル.pdf",
            "résumé – café.iso",
            "🚀_foguete.zip",
            "Ελληνικά.txt",
            "ملف.pdf",
        ] {
            let header = format!("attachment; filename=\"{name}\"");
            let meta = FilenameMetadata {
                content_disposition: Some(&header),
                ..Default::default()
            };
            let resolved = meta.resolve(automatic()).expect(name);
            assert_eq!(resolved, name);
            assert_safe(&resolved);
        }

        let encoded = FilenameMetadata {
            content_disposition: Some(
                "attachment; filename*=UTF-8''%E6%96%87%E4%BB%B6%E5%90%8D.pdf",
            ),
            ..Default::default()
        };
        assert_eq!(encoded.resolve(automatic()).as_deref(), Some("文件名.pdf"));

        let mime_ext = FilenameMetadata {
            provided_filename: Some("relatório final"),
            content_type: Some("application/pdf"),
            ..Default::default()
        };
        assert_eq!(
            mime_ext.resolve(automatic()).as_deref(),
            Some("relatório final.pdf")
        );
    }

    #[test]
    fn sanitizes_malicious_paths_and_invalid_characters() {
        assert_eq!(
            sanitize_filename("../../evil.exe").as_deref(),
            Some("evil.exe")
        );
        assert_eq!(
            sanitize_filename("..\\..\\evil.exe").as_deref(),
            Some("evil.exe")
        );
        assert_eq!(
            sanitize_filename("C:\\Windows\\System32\\evil.dll").as_deref(),
            Some("evil.dll")
        );
        assert_eq!(sanitize_filename("/etc/passwd").as_deref(), Some("passwd"));
        assert_eq!(
            sanitize_filename("file.exe:payload").as_deref(),
            Some("file.exe_payload")
        );
        assert_eq!(
            sanitize_filename("relatorio:final?.pdf").as_deref(),
            Some("relatorio_final_.pdf")
        );
        assert_eq!(
            sanitize_filename("a\u{0000}b\nc.txt").as_deref(),
            Some("a_b_c.txt")
        );
        assert_eq!(
            sanitize_filename("  arquivo.pdf  ").as_deref(),
            Some("arquivo.pdf")
        );
        assert_eq!(
            sanitize_filename("arquivo.pdf. . ").as_deref(),
            Some("arquivo.pdf")
        );

        for bad in ["", ".", "..", "...", "../", "..\\", "pasta/", "C:\\"] {
            assert_eq!(sanitize_filename(bad), None, "{bad:?}");
        }

        let encoded_traversal = FilenameMetadata {
            content_disposition: Some("attachment; filename*=UTF-8''..%2F..%2Fsegredo%2Fevil.exe"),
            ..Default::default()
        };
        assert_eq!(
            encoded_traversal.resolve(automatic()).as_deref(),
            Some("evil.exe")
        );

        let dir_only_dp = FilenameMetadata {
            content_disposition: Some("attachment; filename=\"..\""),
            final_url: Some("https://example.test/downloads/real.iso"),
            ..Default::default()
        };
        assert_eq!(
            dir_only_dp.resolve(automatic()).as_deref(),
            Some("real.iso")
        );

        for original in [
            "../../evil.exe",
            "..\\..\\evil.exe",
            "C:\\Windows\\System32\\evil.dll",
            "file.exe:payload",
        ] {
            let name = sanitize_filename(original).unwrap();
            assert!(!name.contains('/') && !name.contains('\\') && !name.contains(':'));
            assert!(!name.contains(".."));
            assert_safe(&name);
        }

        let from_url = FilenameMetadata {
            original_url: Some("https://example.test/a%2Fb.iso"),
            ..Default::default()
        };
        assert_eq!(from_url.resolve(automatic()), None);
    }

    #[test]
    fn strips_bidi_spoofing_without_breaking_joiner_scripts() {
        for mark in [
            '\u{061C}', '\u{200E}', '\u{200F}', '\u{202A}', '\u{202B}', '\u{202C}', '\u{202D}',
            '\u{202E}', '\u{2066}', '\u{2067}', '\u{2068}', '\u{2069}',
        ] {
            let input = format!("arquivo{mark}gpj.exe");
            let out = sanitize_filename(&input).unwrap();
            assert_eq!(out, "arquivo_gpj.exe", "bidi mark U+{:04X}", mark as u32);
            assert_safe(&out);
        }
        for joiner in ['\u{200C}', '\u{200D}'] {
            let input = format!("escrita{joiner}local.pdf");
            assert_eq!(sanitize_filename(&input).as_deref(), Some(input.as_str()));
        }
        let spoofed = FilenameMetadata {
            content_disposition: Some("attachment; filename=\"foto\u{202E}gpj.exe\""),
            ..Default::default()
        };
        assert_eq!(
            spoofed.resolve(automatic()).as_deref(),
            Some("foto_gpj.exe")
        );
    }

    #[test]
    fn sanitizes_reserved_windows_names() {
        for (input, expected) in [
            ("CON", "_CON"),
            ("con.txt", "_con.txt"),
            ("PRN.log", "_PRN.log"),
            ("AUX", "_AUX"),
            ("NUL.bin", "_NUL.bin"),
            ("COM0", "_COM0"),
            ("com0.exe", "_com0.exe"),
            ("COM1", "_COM1"),
            ("com9.txt", "_com9.txt"),
            ("LPT0", "_LPT0"),
            ("lpt0.iso", "_lpt0.iso"),
            ("LPT1", "_LPT1"),
            ("lpt9.iso", "_lpt9.iso"),
            ("CLOCK$", "_CLOCK$"),
            ("CONIN$.txt", "_CONIN$.txt"),
            ("CONOUT$", "_CONOUT$"),
            ("CON .txt", "_CON .txt"),
            ("COM\u{00B9}.txt", "_COM\u{00B9}.txt"),
        ] {
            let out = sanitize_filename(input).unwrap_or_else(|| panic!("{input}"));
            assert_eq!(out, expected, "{input}");
            assert_safe(&out);
            assert!(!is_windows_reserved(&out));
        }

        let meta = FilenameMetadata {
            content_disposition: Some("attachment; filename=\"CON.txt\""),
            ..Default::default()
        };
        assert_eq!(meta.resolve(automatic()).as_deref(), Some("_CON.txt"));
    }

    #[test]
    fn enforces_filename_length_limit_preserving_extension() {
        let ascii = format!("{}.pdf", "a".repeat(300));
        let out = sanitize_filename(&ascii).unwrap();
        assert_eq!(out.len(), MAX_FILENAME_BYTES);
        assert!(out.ends_with(".pdf"));
        assert_eq!(out.matches('.').count(), 1);
        assert_safe(&out);

        let unicode = format!("{}.iso", "\u{00E9}".repeat(200));
        let out = sanitize_filename(&unicode).unwrap();
        assert!(out.len() <= MAX_FILENAME_BYTES);
        assert!(out.ends_with(".iso"));
        assert!(out.starts_with('\u{00E9}'));
        assert_safe(&out);

        let no_extension = "b".repeat(500);
        let out = sanitize_filename(&no_extension).unwrap();
        assert_eq!(out.len(), MAX_FILENAME_BYTES);
        assert!(out.chars().all(|c| c == 'b'));

        let mixed = format!("{}.pdf", "文".repeat(100));
        let out = sanitize_filename(&mixed).unwrap();
        assert!(out.len() <= MAX_FILENAME_BYTES);
        assert!(out.ends_with(".pdf"));
        assert_safe(&out);

        let long_with_mime = FilenameMetadata {
            provided_filename: Some(&"a".repeat(MAX_FILENAME_BYTES)),
            content_type: Some("application/pdf"),
            ..Default::default()
        };
        let out = long_with_mime.resolve(automatic()).unwrap();
        assert_eq!(out.len(), MAX_FILENAME_BYTES);
        assert!(out.ends_with(".pdf"));
        assert_safe(&out);

        let exact_limit = format!("{}.pdf", "x".repeat(236));
        assert_eq!(exact_limit.len(), MAX_FILENAME_BYTES);
        let meta = FilenameMetadata {
            provided_filename: Some(&exact_limit),
            ..Default::default()
        };
        assert_eq!(
            meta.resolve(automatic()).as_deref(),
            Some(exact_limit.as_str())
        );
    }

    #[test]
    fn mime_mapping_is_controlled_and_generic_types_are_not_evidence() {
        for (mime, expected) in [
            ("application/pdf", Some("pdf")),
            ("application/pdf; charset=binary", Some("pdf")),
            ("APPLICATION/ZIP", Some("zip")),
            ("application/x-rar-compressed", Some("rar")),
            ("application/x-7z-compressed", Some("7z")),
            ("application/x-iso9660-image", Some("iso")),
            ("application/vnd.microsoft.portable-executable", Some("exe")),
            ("application/x-msdownload", Some("exe")),
            ("application/x-msi", Some("msi")),
            ("application/vnd.android.package-archive", Some("apk")),
            ("image/jpeg", Some("jpg")),
            ("image/png", Some("png")),
            ("image/webp", Some("webp")),
            ("audio/mpeg", Some("mp3")),
            ("audio/mp4", Some("m4a")),
            ("audio/flac", Some("flac")),
            ("video/mp4", Some("mp4")),
            ("video/webm", Some("webm")),
            ("video/x-matroska", Some("mkv")),
            ("text/plain; charset=utf-8", Some("txt")),
            ("text/csv", Some("csv")),
            ("application/json", Some("json")),
            ("application/epub+zip", Some("epub")),
            ("application/octet-stream", None),
            ("binary/octet-stream", None),
            ("application/x-unknown", None),
            ("application/x-msdownload-x", None),
            ("text/x-unknown", None),
            ("", None),
            ("   ", None),
        ] {
            assert_eq!(mime_extension(mime), expected, "{mime}");
        }
    }

    #[test]
    fn applies_known_mime_only_when_missing_or_generic_bin() {
        let baseline = |name: &'static str, mime: &'static str| {
            FilenameMetadata {
                provided_filename: Some(name),
                content_type: Some(mime),
                ..Default::default()
            }
            .resolve(automatic())
        };
        assert_eq!(
            baseline("arquivo", "application/pdf").as_deref(),
            Some("arquivo.pdf")
        );
        assert_eq!(
            baseline("arquivo", "application/octet-stream").as_deref(),
            Some("arquivo")
        );
        assert_eq!(
            baseline("arquivo", "application/x-unknown").as_deref(),
            Some("arquivo")
        );

        assert_eq!(
            baseline("ubuntu.iso", "application/pdf").as_deref(),
            Some("ubuntu.iso")
        );
        assert_eq!(
            baseline("Ubuntu.ISO", "application/zip").as_deref(),
            Some("Ubuntu.ISO")
        );
        assert_eq!(
            baseline("archive.tar.gz", "application/pdf").as_deref(),
            Some("archive.tar.gz")
        );
        assert_eq!(
            baseline("documento.pdf", "application/octet-stream").as_deref(),
            Some("documento.pdf")
        );
        assert_eq!(
            baseline("foto.jpeg", "image/png").as_deref(),
            Some("foto.jpeg")
        );

        assert_eq!(
            baseline("arquivo.bin", "application/pdf").as_deref(),
            Some("arquivo.pdf")
        );
        assert_eq!(
            baseline("ARQUIVO.BIN", "image/jpeg").as_deref(),
            Some("ARQUIVO.jpg")
        );
        assert_eq!(
            baseline("download.Bin", "application/x-iso9660-image").as_deref(),
            Some("download.iso")
        );
        assert_eq!(
            baseline("arquivo.bin", "application/octet-stream").as_deref(),
            Some("arquivo.bin")
        );
        assert_eq!(
            baseline("arquivo.bin", "application/x-unknown").as_deref(),
            Some("arquivo.bin")
        );
        assert_eq!(baseline("arquivo.bin", "").as_deref(), Some("arquivo.bin"));
    }

    #[test]
    fn resolves_sources_by_priority() {
        let final_first = FilenameMetadata {
            final_url: Some("https://cdn.example.test/arquivo.pdf?token=abc"),
            original_url: Some("https://example.test/antigo/velho.zip"),
            ..Default::default()
        };
        assert_eq!(
            final_first.resolve(automatic()).as_deref(),
            Some("arquivo.pdf")
        );

        let provided_beats_url = FilenameMetadata {
            provided_filename: Some("relatorio.pdf"),
            final_url: Some("https://cdn.example.test/arquivo.zip"),
            ..Default::default()
        };
        assert_eq!(
            provided_beats_url.resolve(automatic()).as_deref(),
            Some("relatorio.pdf")
        );

        let cd_beats_provided_and_url = FilenameMetadata {
            content_disposition: Some("attachment; filename=\"servidor.pdf\""),
            provided_filename: Some("navegador.zip"),
            final_url: Some("https://cdn.example.test/arquivo.iso"),
            ..Default::default()
        };
        assert_eq!(
            cd_beats_provided_and_url.resolve(automatic()).as_deref(),
            Some("servidor.pdf")
        );

        let provisional = FilenameMetadata {
            provided_filename: Some("Unconfirmed 123456.crdownload"),
            final_url: Some("https://cdn.example.test/ubuntu.iso"),
            ..Default::default()
        };
        assert_eq!(
            provisional.resolve(automatic()).as_deref(),
            Some("ubuntu.iso")
        );

        let provisional_part = FilenameMetadata {
            provided_filename: Some("C:\\Downloads\\arquivo.pdf.part"),
            original_url: Some("https://example.test/arquivo.pdf"),
            ..Default::default()
        };
        assert_eq!(
            provisional_part.resolve(automatic()).as_deref(),
            Some("arquivo.pdf")
        );

        let provisional_without_url = FilenameMetadata {
            provided_filename: Some("Unconfirmed 77.crdownload"),
            ..Default::default()
        };
        assert_eq!(provisional_without_url.resolve(automatic()), None);

        assert!(is_provisional_filename("Unconfirmed 123.crdownload"));
        assert!(is_provisional_filename(
            "C:\\Users\\x\\Unconfirmed 9.crdownload"
        ));
        assert!(is_provisional_filename("arquivo.pdf.part"));
        assert!(is_provisional_filename("arquivo.tmp"));
        assert!(!is_provisional_filename("arquivo.pdf"));
        assert!(!is_provisional_filename("arquivo.bin"));
    }

    #[test]
    fn extracts_filenames_from_urls_safely() {
        assert_eq!(
            filename_from_url("https://example.org/ubuntu%2026.iso?token=abc").as_deref(),
            Some("ubuntu 26.iso")
        );
        assert_eq!(
            filename_from_url("https://example.org/releases/Windows11.iso?t=123#frag").as_deref(),
            Some("Windows11.iso")
        );
        assert_eq!(
            filename_from_url("http://example.org/path/a.zip#fragment").as_deref(),
            Some("a.zip")
        );
        for url in [
            "https://example.org/",
            "https://example.org/baixar/",
            "https://example.org/a%2Fb.iso",
            "https://example.org/a%5Cb.iso",
            "https://example.org/%2e%2e",
            "https://example.org/abc%00.pdf",
            "https://example.org/a%XY.txt",
            "https://user@example.org/file.bin",
            "https://user:pass@example.org/file.bin",
            "ftp://example.org/file.zip",
            "file:///C:/file.zip",
            "magnet:?xt=urn:btih:abc",
        ] {
            assert_eq!(filename_from_url(url), None, "{url}");
        }
    }

    #[test]
    fn preserves_manual_destination_and_category_choices() {
        let complete = FilenameMetadata {
            content_disposition: Some("attachment; filename=\"servidor.pdf\""),
            content_type: Some("application/pdf"),
            final_url: Some("https://cdn.example.test/arquivo.pdf"),
            original_url: Some("https://example.test/baixar"),
            provided_filename: Some("arquivo.bin"),
        };
        assert_eq!(
            complete.resolve(DestinationState::Manual),
            None,
            "destino editado manualmente nao pode ser substituido"
        );
        assert!(complete.resolve(automatic()).is_some());

        assert_eq!(category_suggestion(0, true, 4), 0);
        assert_eq!(category_suggestion(3, true, 2), 3);
        assert_eq!(category_suggestion(0, false, 4), 4);
        assert_eq!(category_suggestion(0, false, 0), 0);
        assert_eq!(category_suggestion(2, false, 4), 2);

        assert_eq!(crate::queues::classify("ubuntu-24.04.iso"), 0);
        assert_eq!(crate::queues::classify("DISK.ISO"), 0);
        let downloads = Path::new("downloads");
        assert_eq!(
            crate::queues::category_default_folder(downloads, 0),
            downloads
        );
    }

    #[test]
    fn resolved_names_remain_valid_for_unique_destination_logic() {
        let metas = [
            FilenameMetadata {
                content_disposition: Some("attachment; filename=\"../../CON.bin\""),
                content_type: Some("image/jpeg"),
                ..Default::default()
            },
            FilenameMetadata {
                original_url: Some("https://example.test/baixar/iso"),
                content_type: Some("application/x-iso9660-image"),
                ..Default::default()
            },
            FilenameMetadata {
                provided_filename: Some("Unconfirmed 5.crdownload"),
                content_type: Some("application/pdf"),
                original_url: Some("https://example.test/baixar/iso"),
                ..Default::default()
            },
        ];
        for meta in metas {
            let name = meta.resolve(automatic()).expect("nome resolvido");
            assert_safe(&name);
            assert!(name.len() <= MAX_FILENAME_BYTES);
        }
        assert_eq!(metas[0].resolve(automatic()).as_deref(), Some("_CON.jpg"));
        assert_eq!(metas[1].resolve(automatic()).as_deref(), Some("iso.iso"));
        assert_eq!(metas[2].resolve(automatic()).as_deref(), Some("iso.pdf"));
    }
}

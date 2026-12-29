#[cfg(test)]
mod tests {
    use super::*;
    const ORIGIN: &str = OFFICIAL_ORIGIN;
    #[test]
    fn firefox_launch_requires_manifest_path_and_fixed_addon_id() {
        let executable = Path::new(r"C:\FlowDM\fluxodm-native-host.exe");
        let manifest = executable.with_file_name("native-host-firefox.json");
        let args = vec![
            manifest.to_string_lossy().into_owned(),
            FIREFOX_EXTENSION_ID.into(),
        ];
        let (origin, actual, key) = native_launch(&args, executable).unwrap();
        assert_eq!(origin, FIREFOX_EXTENSION_ID);
        assert_eq!(actual, manifest);
        assert_eq!(key, "allowed_extensions");
        assert!(native_launch(&[FIREFOX_EXTENSION_ID.into()], executable).is_err());
        let (_, _, key) = native_launch(&[OFFICIAL_ORIGIN.into()], executable).unwrap();
        assert_eq!(key, "allowed_origins");
        assert_eq!(
            process_message(
                &json!({"version":1,"type":"hello"}),
                FIREFOX_EXTENSION_ID,
                &[OFFICIAL_ORIGIN.into()],
                executable
            )["ok"],
            false
        );
    }
    #[test]
    fn filename_rules() {
        assert!(valid_filename("7z2606-x64.exe"));
        assert!(valid_filename("relatório.pdf"));
        for name in [
            "../evil.exe",
            "C:\\file.exe",
            "file.exe:payload",
            "CON.txt",
            "LPT1.exe",
            "x.",
            "x ",
            "",
            "a\n.exe",
        ] {
            assert!(!valid_filename(name), "{name}");
        }
    }
    #[test]
    fn origin_rules() {
        assert!(valid_origin(ORIGIN));
        assert!(!valid_origin("https://example.com/"));
        assert!(!valid_origin("chrome-extension://evil/"));
        for origin in OFFICIAL_ORIGINS {
            assert!(valid_origin(origin));
            assert!(is_official_origin(origin));
        }
        assert!(!is_official_origin(
            "chrome-extension://bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb/"
        ));
    }
    #[test]
    fn store_origins_are_accepted_only_when_present_in_manifest_allowlist() {
        let approved = OFFICIAL_ORIGINS
            .iter()
            .map(|origin| (*origin).to_owned())
            .collect::<Vec<_>>();
        let hello = json!({"version":1,"type":"hello"});
        let exe = Path::new("absent.exe");
        for origin in OFFICIAL_ORIGINS {
            assert_eq!(
                process_message(&hello, origin, &approved, exe)["ok"],
                true,
                "{origin}"
            );
        }
        let unlisted = "chrome-extension://bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb/";
        assert_eq!(
            process_message(&hello, unlisted, &approved, exe)["ok"],
            false
        );
        assert_eq!(
            process_message(&hello, CHROME_STORE_ORIGIN, &[ORIGIN.into()], exe)["ok"],
            false
        );
    }
    #[test]
    fn url_rules() {
        let cases: Vec<(String, bool)> =
            serde_json::from_str(include_str!("../scripts/browser-security-url-cases.json"))
                .unwrap();
        for (url, expected) in cases {
            assert_eq!(valid_url(&url), expected, "URL validation fixture");
        }
        for u in [
            "file:///C:/secret",
            "javascript:alert(1)",
            "ftp://x/a",
            "http://user:pass@example.org/a",
            "https://example.org/a\nfoo",
            "http://",
            "https://example.org/a\r",
        ] {
            assert!(!valid_url(u), "{u}");
        }
        assert!(valid_url("https://example.org/a.zip?x=1"));
    }
    #[test]
    fn browser_auth_headers_are_allowlisted_scoped_and_never_accept_header_injection() {
        let url =
            "https://takeout-download-drive.usercontent.google.com/download/export.zip?token=x";
        let headers = json!({
            "cookie":"SID=session-value; HSID=another",
            "user-agent":"Chrome/123",
            "accept":"*/*",
            "referer":"https://takeout.google.com/"
        });
        let block = browser_headers_from_value(url, &headers).unwrap();
        assert!(block.contains("Cookie: SID=session-value; HSID=another\r\n"));
        assert!(block.contains("User-Agent: Chrome/123\r\n"));
        assert!(browser_headers_from_value("https://example.org/file.zip", &headers).is_none());
        assert!(
            browser_headers_from_value(url, &json!({"cookie":"a\r\nHost: attacker.test"}))
                .is_none()
        );
        assert!(
            browser_headers_from_value(url, &json!({"authorization":"Bearer secret"})).is_none()
        );
        assert!(validate_browser_header_block(url, &block).is_some());
        assert!(validate_browser_header_block("https://example.org/file.zip", &block).is_none());
    }
    #[test]
    fn local_payload_carries_only_validated_google_headers() {
        let valid = json!({
            "url":"https://drive.usercontent.google.com/download?id=1",
            "filename":"export.zip",
            "request_headers":"Cookie: SID=session\r\n"
        });
        let (_, _, headers) = validate_local_payload(&valid).unwrap();
        assert_eq!(headers.as_deref(), Some("Cookie: SID=session\r\n"));
        let invalid = json!({
            "url":"https://example.org/file.zip",
            "request_headers":"Cookie: SID=session\r\n"
        });
        assert!(validate_local_payload(&invalid).is_none());
    }
    #[test]
    fn framing() {
        assert!(read_frame(&mut &[1u8][..]).is_err());
        assert!(read_frame(&mut &[4u8, 0, 0, 0, 123][..]).is_err());
        assert!(read_frame(&mut &[][..]).unwrap().is_none());
        let mut data = Vec::new();
        write_frame(&mut data, &json!({"version":1,"type":"hello"})).unwrap();
        assert_eq!(
            read_frame(&mut data.as_slice()).unwrap().unwrap()["type"],
            "hello"
        );
        assert!(read_frame(&mut [0xff, 0xff, 0xff, 0x7f].as_slice()).is_err());
    }
    #[test]
    fn rejects_unauthorized_and_extra_fields() {
        let foreign = "chrome-extension://aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/";
        assert!(!process_message(
            &json!({"version":1,"type":"hello"}),
            foreign,
            &[foreign.into()],
            Path::new("absent.exe")
        )["ok"]
            .as_bool()
            .unwrap());
        assert!(validate_local_payload(
            &json!({"url":"https://example.org/a?token=secret","filename":"a.pdf"})
        )
        .is_some());
        assert!(validate_local_payload(
            &json!({"url":"https://example.org/a","filename":"a.pdf","output":"C:/outside"})
        )
        .is_none());
        assert!(validate_local_payload(
            &json!({"url":"https://example.org/a","filename":"COM¹.txt"})
        )
        .is_none());
        let approved = vec![ORIGIN.into()];
        let exe = Path::new("absent.exe");
        assert_eq!(
            process_message(
                &json!({"version":1,"type":"hello"}),
                "chrome-extension://aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/",
                &approved,
                exe
            )["ok"],
            false
        );
        assert_eq!(
            process_message(
                &json!({"version":1,"type":"hello","command":"whoami"}),
                ORIGIN,
                &approved,
                exe
            )["ok"],
            false
        );
        assert_eq!(
            process_message(&json!({"version":1,"type":"hello"}), ORIGIN, &approved, exe)["ok"],
            true
        );
    }
    #[test]
    fn capture_rules_protocol_rejects_unauthorized_and_invalid_content() {
        let approved = vec![ORIGIN.into()];
        let exe = Path::new("absent.exe");
        let keys = process_message(
            &json!({"version":1,"type":"getSpecialKeys"}),
            ORIGIN,
            &approved,
            exe,
        );
        assert_eq!(keys["ok"], true);
        assert!(keys["enabled"].is_boolean());
        assert!(keys["force_enabled"].is_boolean());
        assert!(keys["force_right_click"].is_boolean());
        assert!(keys["force_downloads_only"].is_boolean());
        assert!(keys["keys"].as_array().is_some_and(|items| items
            .iter()
            .all(
                |key| ["Alt", "Shift", "Ctrl", "Del"].contains(&key.as_str().unwrap_or_default())
            )));
        assert!(keys["force_keys"].as_array().is_some_and(|items| items
            .iter()
            .all(
                |key| ["Alt", "Shift", "Ctrl", "Ins"].contains(&key.as_str().unwrap_or_default())
            )));
        let read = json!({"version":1,"type":"getCaptureRules"});
        let rules_response = process_message(&read, ORIGIN, &approved, exe);
        assert_eq!(rules_response["ok"], true, "{rules_response:?}");
        assert_eq!(
            process_message(
                &read,
                "chrome-extension://aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/",
                &approved,
                exe
            )["ok"],
            false
        );
        let expected = json!({"minimum_size_mb":0,"auto_capture":true,"capture_files":true,"capture_media":true,
            "excluded_hosts":[],"excluded_url_patterns":[],"excluded_extensions":[],"file_extensions":["pdf"],"media_extensions":["mp4"]});
        let invalid = json!({"version":1,"type":"saveCaptureRules","expected":expected.clone(),"rules":{
            "minimum_size_mb":1000001,"auto_capture":true,"capture_files":true,"capture_media":true,
            "excluded_hosts":[],"excluded_url_patterns":[],"excluded_extensions":[],"file_extensions":["pdf"],"media_extensions":["mp4"]
        }});
        let response = process_message(&invalid, ORIGIN, &approved, exe);
        assert_eq!(response["ok"], false);
        assert_eq!(response["error"], "minimum_size_mb fora do limite");
        let forbidden_rule = json!({"version":1,"type":"saveCaptureRules","expected":expected,"rules":{
            "minimum_size_mb":0,"auto_capture":true,"capture_files":true,"capture_media":true,
            "excluded_hosts":[],"excluded_url_patterns":[],"excluded_extensions":[],"file_extensions":["pdf"],"media_extensions":["mp4"],"suppress_cancel_warning":true
        }});
        assert_eq!(
            process_message(&forbidden_rule, ORIGIN, &approved, exe)["error"],
            "campos de regras invalidos"
        );
        let extra = json!({"version":1,"type":"getCaptureRules","command":"other"});
        assert_eq!(process_message(&extra, ORIGIN, &approved, exe)["ok"], false);
    }

    #[test]
    fn browser_ui_preferences_protocol_is_allowlisted_and_origin_scoped() {
        let approved = vec![ORIGIN.into()];
        let exe = Path::new("absent.exe");
        let read = process_message(
            &json!({"version":1,"type":"getUiPreferences"}),
            ORIGIN,
            &approved,
            exe,
        );
        assert_eq!(read["ok"], true);
        assert!(read["context_download_link"].is_boolean());
        assert_eq!(
            process_message(
                &json!({"version":1,"type":"getUiPreferences"}),
                "chrome-extension://aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/",
                &approved,
                exe
            )["ok"],
            false
        );
        assert_eq!(
            process_message(
                &json!({"version":1,"type":"saveUiPreferences","context_download_link":"yes"}),
                ORIGIN,
                &approved,
                exe
            )["ok"],
            false
        );
        assert_eq!(
            process_message(
                &json!({"version":1,"type":"saveUiPreferences","context_download_link":true,"unexpected":1}),
                ORIGIN,
                &approved,
                exe
            )["ok"],
            false
        );
    }

    #[test]
    fn accepts_automatic_download_payload_with_filename() {
        let approved = vec![ORIGIN.into()];
        let exe = Path::new("absent.exe");
        let response = process_message(
            &json!({
                "version":1,
                "type":"download",
                "url":"https://example.org/file.iso",
                "filename":"file.iso",
                "automatic":true
            }),
            ORIGIN,
            &approved,
            exe,
        );
        assert_eq!(response["error"], "FlowDM nao encontrado");
    }
    #[cfg(windows)]
    #[test]
    fn cold_start_waits_for_delivery_and_never_acks_without_confirmation() {
        use crate::browser_ipc::ForwardResult;
        use std::time::Duration;
        let delivered = wait_for_delivery(
            || ForwardResult::Delivered,
            || false,
            Duration::from_millis(400),
        );
        assert!(matches!(delivered, WaitOutcome::Delivered));
        let busy = wait_for_delivery(|| ForwardResult::Busy, || false, Duration::from_millis(400));
        assert!(matches!(busy, WaitOutcome::Busy));
        let mut calls = 0;
        let timed_out = wait_for_delivery(
            || {
                calls += 1;
                if calls >= 2 {
                    ForwardResult::Delivered
                } else {
                    ForwardResult::NotRunning
                }
            },
            || false,
            Duration::from_millis(2000),
        );
        assert!(matches!(timed_out, WaitOutcome::Delivered));
        let never = wait_for_delivery(
            || ForwardResult::NotRunning,
            || false,
            Duration::from_millis(250),
        );
        assert!(matches!(never, WaitOutcome::TimedOut));
    }
}

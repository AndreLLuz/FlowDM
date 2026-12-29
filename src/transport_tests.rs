#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::Read,
        net::TcpListener,
        sync::atomic::{AtomicU64, Ordering},
    };
    static ID: AtomicU64 = AtomicU64::new(0);
    #[test]
    fn configured_proxy_routes_http_and_requires_authentication() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let proxy = DownloadProxy {
            mode: 2,
            host: "127.0.0.1".into(),
            port: port.to_string(),
            username: "fixture".into(),
            password: "test-secret".into(),
            http: true,
            https: true,
            ..Default::default()
        };
        let worker = std::thread::spawn(move || {
            for _ in 0..2 {
                let (mut socket, _) = listener.accept().unwrap();
                socket
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .unwrap();
                let mut request = Vec::new();
                while !request.ends_with(b"\r\n\r\n") {
                    let mut byte = [0];
                    socket.read_exact(&mut byte).unwrap();
                    request.push(byte[0]);
                }
                let request = String::from_utf8(request).unwrap().to_ascii_lowercase();
                assert!(request.starts_with("get http://proxy-target.invalid/file http/"));
                if request.contains("proxy-authorization: basic zml4dhvyztp0zxn0lxnly3jlda==") {
                    socket
                        .write_all(
                            b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok",
                        )
                        .unwrap();
                    return;
                }
                socket.write_all(b"HTTP/1.1 407 Proxy Authentication Required\r\nProxy-Authenticate: Basic realm=\"fixture\"\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
            }
            panic!("proxy authentication missing");
        });
        let options = HttpRequestOptions {
            proxy,
            ..Default::default()
        };
        let response = open_get(
            "http://proxy-target.invalid/file",
            "",
            true,
            &options,
            || false,
        )
        .unwrap();
        assert_eq!(response.status, 200);
        worker.join().unwrap();
    }
    #[test]
    fn proxy_routing_is_per_protocol_and_bypass() {
        let p = DownloadProxy {
            mode: 2,
            host: "localhost".into(),
            port: "8080".into(),
            http: true,
            https: false,
            bypass: "local.test".into(),
            ..Default::default()
        };
        assert_eq!(
            p.route(&url::Url::parse("http://remote.test/x").unwrap()).0,
            3
        );
        assert_eq!(
            p.route(&url::Url::parse("https://remote.test/x").unwrap())
                .0,
            1
        );
        assert_eq!(
            p.route(&url::Url::parse("http://local.test/x").unwrap()).0,
            1
        );
    }
    #[test]
    fn configured_proxy_authenticates_https_connect() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let proxy = DownloadProxy {
            mode: 2,
            host: "127.0.0.1".into(),
            port: listener.local_addr().unwrap().port().to_string(),
            username: "fixture".into(),
            password: "test-secret".into(),
            https: true,
            ..Default::default()
        };
        let worker = std::thread::spawn(move || {
            for _ in 0..2 {
                let (mut socket, _) = listener.accept().unwrap();
                socket
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .unwrap();
                let mut head = Vec::new();
                while !head.ends_with(b"\r\n\r\n") {
                    let mut byte = [0];
                    socket.read_exact(&mut byte).unwrap();
                    head.push(byte[0]);
                }
                let head = String::from_utf8(head).unwrap().to_ascii_lowercase();
                assert!(head.starts_with("connect proxy-target.invalid:443 http/"));
                if head.contains("proxy-authorization: basic zml4dhvyztp0zxn0lxnly3jlda==") {
                    socket.write_all(b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
                    return true;
                }
                socket.write_all(b"HTTP/1.1 407 Proxy Authentication Required\r\nProxy-Authenticate: Basic realm=\"fixture\"\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
            }
            false
        });
        let options = HttpRequestOptions {
            proxy,
            ..Default::default()
        };
        let result = open_get(
            "https://proxy-target.invalid/file",
            "",
            true,
            &options,
            || false,
        );
        if let Err(error) = result {
            assert!(!error.to_string().contains("test-secret"));
        }
        assert!(worker.join().unwrap());
    }
    fn output() -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "fluxodm-test-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            ID.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&dir).unwrap();
        dir.join("result.bin")
    }
    fn serve(response: &'static [u8]) -> (String, std::thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/fixture", listener.local_addr().unwrap());
        let thread = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(std::time::Duration::from_secs(5)))
                .unwrap();
            let mut buf = [0u8; 4096];
            let _ = stream.read(&mut buf).unwrap();
            stream.write_all(response).unwrap();
        });
        (url, thread)
    }
    fn serve_checked(response: &'static [u8]) -> (String, std::thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/fixture", listener.local_addr().unwrap());
        let thread = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut request = [0u8; 4096];
            let n = stream.read(&mut request).unwrap();
            let text = String::from_utf8_lossy(&request[..n]).into_owned();
            stream.write_all(response).unwrap();
            text
        });
        (url, thread)
    }
    #[test]
    fn registered_site_credentials_select_longest_path_and_origin() {
        let entries = vec![
            (
                "https://example.test/".into(),
                "general".into(),
                "secret".into(),
            ),
            (
                "https://example.test/private".into(),
                "specific".into(),
                "secret".into(),
            ),
        ];
        for (address, expected) in [
            ("https://example.test/private/file", Some("specific")),
            ("https://example.test/private", Some("specific")),
            ("https://example.test/private-other", Some("general")),
            ("https://example.test:8443/private/file", None),
            ("https://example.test.evil/private/file", None),
            ("http://example.test/private/file", None),
        ] {
            assert_eq!(
                site_credentials_for_url(&entries, &url::Url::parse(address).unwrap())
                    .map(|(user, _)| user),
                expected
            );
        }
    }

    #[test]
    fn registered_site_credentials_authenticate_local_download() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let server = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut head = Vec::new();
            while !head.ends_with(b"\r\n\r\n") {
                let mut byte = [0];
                socket.read_exact(&mut byte).unwrap();
                head.push(byte[0]);
            }
            let expected = format!(
                "Authorization: Basic {}",
                http_base64::base64_encode(b"specific:fixture-secret")
            );
            let authorized = String::from_utf8_lossy(&head)
                .lines()
                .any(|line| line == expected);
            let response: &[u8] = if authorized {
                b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok"
            } else {
                b"HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: Basic realm=\"fixture\"\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            };
            socket.write_all(response).unwrap();
        });
        let options = HttpRequestOptions {
            site_credentials: vec![
                (base.clone(), "general".into(), "wrong".into()),
                (
                    format!("{base}/private"),
                    "specific".into(),
                    "fixture-secret".into(),
                ),
            ],
            ..Default::default()
        };
        let response = open_get(&format!("{base}/private/file"), "", true, &options, || {
            false
        })
        .unwrap();
        assert_eq!(response.status, 200);
        server.join().unwrap();
    }
    fn resumable(dest: &Path) -> TransferState {
        let mut state = TransferState::new(dest).unwrap();
        let file = state.file.as_mut().unwrap();
        file.write_all(b"hello").unwrap();
        state.bytes = 5;
        state.total = Some(10);
        state.validator = Some("\"v1\"".to_owned());
        state
    }
    #[test]
    fn transfer_redirect_target_policy() {
        let base = url::Url::parse("http://example.com/a/start").unwrap();
        assert_eq!(
            transfer_redirect_target(&base, "../file.pdf?q=1#ignored")
                .unwrap()
                .as_str(),
            "http://example.com/file.pdf?q=1"
        );
        assert!(transfer_redirect_target(&base, "https://example.com/file").is_ok());
        assert!(transfer_redirect_target(&base, "https://elsewhere.example/file").is_err());
        for invalid in [
            "http://127.0.0.1/file",
            "//elsewhere.example/file",
            "http://example.com:81/file",
            "http://user@example.com/file",
            "file:///tmp/file",
            "a\\b",
            "",
        ] {
            assert!(
                transfer_redirect_target(&base, invalid).is_err(),
                "{invalid}"
            );
        }
        let secure = url::Url::parse("https://example.com/a").unwrap();
        assert!(transfer_redirect_target(&secure, "http://example.com/b").is_err());
        assert!(transfer_redirect_target(
            &secure,
            "http://drive.usercontent.google.com/download?id=1"
        )
        .is_err());
        let drive_redirect =
            url::Url::parse("https://drive.google.com/uc?export=download&id=1").unwrap();
        assert_eq!(
            transfer_redirect_target(
                &drive_redirect,
                "https://drive.usercontent.google.com/download?id=1"
            )
            .unwrap()
            .host_str(),
            Some("drive.usercontent.google.com")
        );
    }

    #[test]
    fn browser_request_headers_are_sent_only_to_https_google_download_hosts() {
        let options = HttpRequestOptions {
            browser_headers: "Cookie: SID=session\r\nUser-Agent: Chrome/123\r\n".into(),
            ..HttpRequestOptions::default()
        };
        let trusted = options
            .request_headers(
                "https://takeout-download-drive.usercontent.google.com/download/export.zip",
                "Accept-Encoding: identity\r\n",
            )
            .unwrap();
        assert!(trusted.contains("Cookie: SID=session\r\n"));
        let foreign = options
            .request_headers("https://example.org/file.zip", "")
            .unwrap();
        assert!(!foreign.contains("SID=session"));
        let insecure = options
            .request_headers(
                "http://takeout-download-drive.usercontent.google.com/file.zip",
                "",
            )
            .unwrap();
        assert!(!insecure.contains("SID=session"));
    }
    #[test]
    fn cross_origin_redirect_strips_sensitive_request_headers() {
        let headers = concat!(
            "Accept-Encoding: identity\r\n",
            "Authorization: Basic test-value\r\n",
            "Proxy-Authorization: Basic proxy-value\r\n",
            "Cookie: session=test-value\r\n",
            "Referer: https://drive.google.com/uc?id=1\r\n",
        );

        let filtered = strip_sensitive_redirect_headers(headers);
        assert_eq!(filtered, "Accept-Encoding: identity\r\n");
    }
    fn redirect_fixture(responses: Vec<String>) -> (String, std::thread::JoinHandle<Vec<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let url = format!("http://{}/start.bin", listener.local_addr().unwrap());
        let thread = std::thread::spawn(move || {
            let mut requests = Vec::new();
            for response in responses {
                let deadline = Instant::now() + Duration::from_secs(4);
                let mut stream = loop {
                    match listener.accept() {
                        Ok((stream, _)) => break stream,
                        Err(e)
                            if e.kind() == io::ErrorKind::WouldBlock
                                && Instant::now() < deadline =>
                        {
                            std::thread::sleep(Duration::from_millis(5))
                        }
                        Err(e) => panic!("fixture did not receive expected request: {e}"),
                    }
                };
                stream.set_nonblocking(false).unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(2)))
                    .unwrap();
                let mut request = Vec::new();
                let mut byte = [0u8; 1];
                while !request.ends_with(b"\r\n\r\n") && request.len() < 16384 {
                    stream.read_exact(&mut byte).unwrap();
                    request.push(byte[0]);
                }
                requests.push(String::from_utf8(request).unwrap());
                stream.write_all(response.as_bytes()).unwrap();
            }
            requests
        });
        (url, thread)
    }
    fn redirect_response(status: u32, target: &str) -> String {
        format!("HTTP/1.1 {status} Redirect\r\nLocation: {target}\r\nContent-Length: 4\r\nConnection: close\r\n\r\nJUNK")
    }
    #[test]
    fn redirects_stream_without_writing_redirect_body_or_enabling_resume() {
        for status in [301, 302, 303, 307, 308] {
            let (url, server) = redirect_fixture(vec![
                redirect_response(status, "/real.pdf?x=1"),
                "HTTP/1.1 200 OK\r\nContent-Length: 5\r\nETag: \"v1\"\r\nAccept-Ranges: bytes\r\nConnection: close\r\n\r\nhello".into(),
            ]);
            let path = output();
            let mut state = TransferState::new(&path).unwrap();
            let control = Arc::new(TransferControl::new());
            assert_eq!(
                run_transfer_into(&url, &mut state, control.clone(), |_, _| {}).unwrap(),
                TransferOutcome::Completed
            );
            assert_eq!(fs::read(&path).unwrap(), b"hello");
            assert_eq!(control.resume_capability(), Some(false));
            let requests = server.join().unwrap();
            assert!(requests[1].starts_with("GET /real.pdf?x=1 HTTP/"));
            fs::remove_dir_all(path.parent().unwrap()).unwrap();
        }
    }
    #[test]
    fn redirects_loop_and_resume_fail_without_publishing() {
        let (url, server) = redirect_fixture(vec![redirect_response(302, "/start.bin")]);
        let dest = output();
        assert!(download(&url, &dest, |_, _| {}).is_err());
        assert!(!dest.exists());
        server.join().unwrap();
        fs::remove_dir_all(dest.parent().unwrap()).unwrap();
        let (url, server) = redirect_fixture(vec![redirect_response(302, "/new.bin")]);
        let dest = output();
        let mut state = resumable(&dest);
        assert!(run_transfer_into(
            &url,
            &mut state,
            Arc::new(TransferControl::new()),
            |_, _| {}
        )
        .is_err());
        assert_eq!(state.bytes, 5);
        assert!(!dest.exists());
        let requests = server.join().unwrap();
        assert!(requests[0].to_ascii_lowercase().contains("range: bytes=5-"));
        drop(state);
        fs::remove_dir_all(dest.parent().unwrap()).unwrap();
    }
    #[test]
    fn redirected_range_probe_falls_back_to_stream_without_mixing_representations() {
        let (url, server) = redirect_fixture(vec![
            redirect_response(302, "/real.bin"),
            "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes 0-0/200000\r\nContent-Length: 1\r\nETag: \"v1\"\r\nConnection: close\r\n\r\nx".into(),
            redirect_response(302, "/real.bin"),
            "HTTP/1.1 200 OK\r\nContent-Length: 5\r\nConnection: close\r\n\r\nhello".into(),
        ]);
        let dest = output();
        let mut state = TransferState::new(&dest).unwrap();
        assert_eq!(
            run_transfer_auto_into_with_connections(
                &url,
                &mut state,
                Arc::new(TransferControl::new()),
                8,
                |_, _, _, _| {}
            )
            .unwrap(),
            TransferOutcome::Completed
        );
        assert_eq!(fs::read(&dest).unwrap(), b"hello");
        let requests = server.join().unwrap();
        assert!(requests[0]
            .to_ascii_lowercase()
            .contains("range: bytes=0-0"));
        assert!(!requests[2].to_ascii_lowercase().contains("range:"));
        fs::remove_dir_all(dest.parent().unwrap()).unwrap();
    }
    #[test]
    fn completed_body_can_publish_after_pause() {
        let dest = output();
        let mut state = resumable(&dest);
        state.total = Some(state.bytes);
        let outcome = run_transfer_into(
            "http://127.0.0.1:1/not-contacted",
            &mut state,
            Arc::new(TransferControl::new()),
            |_, _| {},
        )
        .unwrap();
        assert_eq!(outcome, TransferOutcome::Completed);
        assert_eq!(fs::read(dest).unwrap(), b"hello");
    }
    #[test]
    fn rejects_credentials_and_non_http() {
        assert!(parse_url("https://user:secret@example.com/file").is_err());
        assert!(parse_url("file:///C:/test").is_err());
        assert!(parse_url("https://example.com/\r\nInjected:yes").is_err());
        let u = parse_url("https://example.com/file?q=1#fragment").unwrap();
        assert!(u.secure);
        assert_eq!(u.port, 443);
        assert_eq!(
            String::from_utf16_lossy(&u.path[..u.path.len() - 1]),
            "/file?q=1"
        );
    }
    #[test]
    fn segment_planner_covers_all_bytes_without_overlap() {
        for total in [1, 2, 3, 7, 20, 21, 1_048_577, u64::MAX] {
            for count in 1..=32 {
                let ranges = plan_segments(total, count).unwrap();
                assert_eq!(ranges.len(), (count as u64).min(total) as usize);
                assert_eq!(ranges.first().unwrap().0, 0);
                assert_eq!(ranges.last().unwrap().1, total - 1);
                for (i, &(start, end)) in ranges.iter().enumerate() {
                    assert!(start <= end);
                    if i > 0 {
                        assert_eq!(ranges[i - 1].1.checked_add(1), Some(start));
                    }
                }
            }
        }
        assert!(plan_segments(0, 8).is_err());
        assert!(plan_segments(42, 0).is_err());
        assert!(plan_segments(42, 33).is_err());
    }
    #[test]
    fn saves_exact_body_and_reports_progress() {
        let (url, thread) =
            serve(b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\nConnection: close\r\n\r\nhello");
        let dest = output();
        let mut seen = Vec::new();
        assert_eq!(download(&url, &dest, |b, t| seen.push((b, t))).unwrap(), 5);
        thread.join().unwrap();
        assert_eq!(fs::read(&dest).unwrap(), b"hello");
        assert_eq!(seen.last(), Some(&(5, Some(5))));
        assert!(!dest.with_extension("bin.part").exists());
        fs::remove_file(&dest).unwrap();
        fs::remove_dir(dest.parent().unwrap()).unwrap();
    }
    #[test]
    fn http_error_creates_no_file() {
        let (url, thread) =
            serve(b"HTTP/1.1 404 Not Found\r\nContent-Length: 3\r\nConnection: close\r\n\r\nbad");
        let dest = output();
        assert!(download(&url, &dest, |_, _| {}).is_err());
        thread.join().unwrap();
        assert!(!dest.exists());
        assert!(!dest.with_extension("bin.part").exists());
        fs::remove_dir(dest.parent().unwrap()).unwrap();
    }
    #[test]
    fn short_body_is_not_published() {
        let (url, thread) =
            serve(b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\nConnection: close\r\n\r\nshort");
        let dest = output();
        assert!(download(&url, &dest, |_, _| {}).is_err());
        thread.join().unwrap();
        assert!(!dest.exists());
        fs::remove_file(dest.with_extension("bin.part")).unwrap();
        fs::remove_dir(dest.parent().unwrap()).unwrap();
    }
    #[test]
    fn existing_destination_is_never_replaced() {
        let dest = output();
        fs::write(&dest, b"keep").unwrap();
        assert!(download("http://127.0.0.1:1/file", &dest, |_, _| {}).is_err());
        assert_eq!(fs::read(&dest).unwrap(), b"keep");
        fs::remove_file(&dest).unwrap();
        fs::remove_dir(dest.parent().unwrap()).unwrap();
    }
    #[test]
    fn resume_sends_range_and_appends_matching_response() {
        let (url, thread) = serve_checked(b"HTTP/1.1 206 Partial Content\r\nContent-Length: 5\r\nContent-Range: bytes 5-9/10\r\nETag: \"v1\"\r\nConnection: close\r\n\r\nworld");
        let dest = output();
        let mut state = resumable(&dest);
        let (outcome, _) =
            run_transfer(&url, state, Arc::new(TransferControl::new()), |_, _| {}).unwrap();
        let request = thread.join().unwrap();
        assert!(request.contains("Range: bytes=5-"));
        assert!(request.contains("If-Range: \"v1\""));
        assert_eq!(outcome, TransferOutcome::Completed);
        assert_eq!(fs::read(&dest).unwrap(), b"helloworld");
        fs::remove_file(&dest).unwrap();
        fs::remove_dir(dest.parent().unwrap()).unwrap();
    }
    #[test]
    fn expired_signed_link_reopens_partial_and_resumes_matching_version() {
        let (base, server) = redirect_fixture(vec![
            "HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".into(),
            "HTTP/1.1 206 Partial Content\r\nContent-Length: 5\r\nContent-Range: bytes 0-4/10\r\nETag: \"v1\"\r\nConnection: close\r\n\r\nhello".into(),
            "HTTP/1.1 206 Partial Content\r\nContent-Length: 5\r\nContent-Range: bytes 5-9/10\r\nETag: \"v1\"\r\nConnection: close\r\n\r\nworld".into(),
        ]);
        let old = format!("{base}?token=expired");
        let new = format!("{base}?token=fresh");
        let dest = output();
        let mut state = resumable(&dest);
        assert!(run_transfer_auto_into_with_connections(
            &old,
            &mut state,
            Arc::new(TransferControl::new()),
            1,
            |_, _, _, _| {}
        )
        .is_err());
        state.prepare_link_replacement(&old, &new).unwrap();
        let saved = state.snapshot_for_recovery(&new).unwrap().unwrap();
        assert_eq!(
            saved.url, old,
            "the original identity survives an unverified candidate"
        );
        save_recovery(&dest, &saved).unwrap();
        drop(state);
        let mut recovered =
            TransferState::open_recovery(&dest, &load_recovery(&dest).unwrap()).unwrap();
        assert_eq!(
            run_transfer_auto_into_with_connections(
                &new,
                &mut recovered,
                Arc::new(TransferControl::new()),
                1,
                |_, _, _, _| {}
            )
            .unwrap(),
            TransferOutcome::Completed
        );
        assert_eq!(fs::read(&dest).unwrap(), b"helloworld");
        let requests = server.join().unwrap();
        assert!(requests[0].contains("token=expired"));
        assert!(requests[1].contains("token=fresh") && requests[1].contains("Range: bytes=0-4"));
        assert!(requests[2].contains("Range: bytes=5-"));
        fs::remove_dir_all(dest.parent().unwrap()).unwrap();
    }

    #[test]
    fn renewed_link_refuses_changed_bytes_etag_length_or_full_response_without_truncating() {
        let valid = "HTTP/1.1 206 Partial Content\r\nContent-Length: 5\r\nContent-Range: bytes 0-4/10\r\nETag: \"v1\"\r\nConnection: close\r\n\r\nhello";
        for responses in [
            vec![valid.replace("hello", "wrong")],
            vec![valid.replace("\"v1\"", "\"v2\"")],
            vec![valid.replace("0-4/10", "0-4/11")],
            vec![valid.replace("\"v1\"", "W/\"v1\"")],
            vec!["HTTP/1.1 200 OK\r\nContent-Length: 10\r\nETag: \"v1\"\r\nConnection: close\r\n\r\nhelloworld".into()],
            vec![valid.into(), "HTTP/1.1 200 OK\r\nContent-Length: 10\r\nETag: \"v2\"\r\nConnection: close\r\n\r\nnewcontent".into()],
        ] {
            let (base, server) = redirect_fixture(responses);
            let old = format!("{base}?old=1");
            let new = format!("{base}?new=1");
            let dest = output();
            let mut state = resumable(&dest);
            state.prepare_link_replacement(&old, &new).unwrap();
            let before = state.snapshot_for_recovery(&old).unwrap().unwrap();
            save_recovery(&dest, &before).unwrap();
            assert!(run_transfer_auto_into_with_connections(&new, &mut state, Arc::new(TransferControl::new()), 1, |_, _, _, _| {}).is_err());
            assert_eq!(state.bytes, 5);
            let after = state.snapshot_for_recovery(&new).unwrap().unwrap();
            assert_eq!(after.fingerprint, before.fingerprint);
            assert_eq!(after.url, old);
            assert_eq!(load_recovery(&dest).unwrap().fingerprint, before.fingerprint);
            drop(state);
            assert_eq!(fs::read(part_path(&dest)).unwrap(), b"hello");
            assert!(!dest.exists());
            server.join().unwrap();
            fs::remove_dir_all(dest.parent().unwrap()).unwrap();
        }
    }

    #[test]
    fn renewed_link_does_not_trust_etag_across_resources() {
        let dest = output();
        let mut state = resumable(&dest);
        let old = "https://example.test/object?old";
        for wrong in [
            "https://other.test/object?new",
            "https://example.test/another?new",
            "http://example.test/object?new",
            "https://example.test:8443/object?new",
        ] {
            assert!(state.prepare_link_replacement(old, wrong).is_err());
        }
        state.validator = Some("W/\"v1\"".into());
        assert!(state
            .prepare_link_replacement(old, "https://example.test/object?new")
            .is_err());
        drop(state);
        fs::remove_dir_all(dest.parent().unwrap()).unwrap();
    }
    #[test]
    fn resume_200_preserves_partial_and_recovery_without_second_request() {
        let (url, server) = serve_checked(
            b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\nETag: \"v2\"\r\nAccept-Ranges: bytes\r\nConnection: close\r\n\r\nnewcontent",
        );
        let dest = output();
        let mut state = resumable(&dest);
        let part = part_path(&dest);
        let recovery = state.snapshot_for_recovery(&url).unwrap().unwrap();
        save_recovery(&dest, &recovery).unwrap();
        assert!(run_transfer(&url, state, Arc::new(TransferControl::new()), |_, _| {}).is_err());
        let request = server.join().unwrap();
        assert!(request.contains("Range: bytes=5-"));
        assert!(request.contains("If-Range: \"v1\""));
        assert!(!dest.exists());
        assert_eq!(fs::read(&part).unwrap(), b"hello");
        assert_eq!(
            load_recovery(&dest).unwrap().fingerprint,
            recovery.fingerprint
        );
        fs::remove_dir_all(dest.parent().unwrap()).unwrap();
    }
    #[test]
    fn ignored_range_does_not_change_prefix() {
        let (url, thread) = serve_checked(
            b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\nETag: \"v2\"\r\nConnection: close\r\n\r\nother",
        );
        let dest = output();
        let state = resumable(&dest);
        let part = part_path(&dest);
        assert!(run_transfer(&url, state, Arc::new(TransferControl::new()), |_, _| {}).is_err());
        let request = thread.join().unwrap();
        assert!(request.contains("Range: bytes=5-"));
        assert!(request.contains("If-Range: \"v1\""));
        assert!(!dest.exists());
        assert_eq!(fs::read(&part).unwrap(), b"hello");
        fs::remove_dir_all(dest.parent().unwrap()).unwrap();
    }
    #[test]
    fn changed_validator_does_not_change_prefix() {
        let (url, thread) = serve_checked(b"HTTP/1.1 206 Partial Content\r\nContent-Length: 5\r\nContent-Range: bytes 5-9/10\r\nETag: \"v2\"\r\nConnection: close\r\n\r\nworld");
        let dest = output();
        let state = resumable(&dest);
        let part = part_path(&dest);
        assert!(run_transfer(&url, state, Arc::new(TransferControl::new()), |_, _| {}).is_err());
        thread.join().unwrap();
        assert_eq!(fs::read(&part).unwrap(), b"hello");
        fs::remove_file(part).unwrap();
        fs::remove_dir(dest.parent().unwrap()).unwrap();
    }
    #[test]
    fn missing_validator_does_not_change_prefix_or_publish() {
        let (url, thread) = serve_checked(b"HTTP/1.1 206 Partial Content\r\nContent-Length: 5\r\nContent-Range: bytes 5-9/10\r\nConnection: close\r\n\r\nworld");
        let dest = output();
        let mut state = resumable(&dest);
        let part = part_path(&dest);
        let recovery = state.snapshot_for_recovery(&url).unwrap().unwrap();
        save_recovery(&dest, &recovery).unwrap();
        let error = run_transfer_into(
            &url,
            &mut state,
            Arc::new(TransferControl::new()),
            |_, _| {},
        )
        .unwrap_err();
        thread.join().unwrap();
        assert!(error.to_string().contains("ETag ausente"));
        assert_eq!(state.bytes, 5);
        drop(state);
        assert_eq!(fs::read(&part).unwrap(), b"hello");
        assert!(resume_path(&dest).exists());
        assert_eq!(load_recovery(&dest).unwrap().bytes, 5);
        assert!(!dest.exists());
        fs::remove_dir_all(dest.parent().unwrap()).unwrap();
    }
    #[test]
    fn divergent_resume_response_matrix_preserves_partial_and_recovery() {
        let cases: &[(&str, &'static [u8])] = &[
            ("status-416", b"HTTP/1.1 416 Range Not Satisfiable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"),
            ("missing-content-range", b"HTTP/1.1 206 Partial Content\r\nContent-Length: 5\r\nETag: \"v1\"\r\nConnection: close\r\n\r\nworld"),
            ("malformed-content-range", b"HTTP/1.1 206 Partial Content\r\nContent-Length: 5\r\nContent-Range: bytes x-y/10\r\nETag: \"v1\"\r\nConnection: close\r\n\r\nworld"),
            ("range-start", b"HTTP/1.1 206 Partial Content\r\nContent-Length: 5\r\nContent-Range: bytes 4-9/10\r\nETag: \"v1\"\r\nConnection: close\r\n\r\nworld"),
            ("range-end", b"HTTP/1.1 206 Partial Content\r\nContent-Length: 4\r\nContent-Range: bytes 5-8/10\r\nETag: \"v1\"\r\nConnection: close\r\n\r\nworld"),
            ("range-total-larger", b"HTTP/1.1 206 Partial Content\r\nContent-Length: 6\r\nContent-Range: bytes 5-10/11\r\nETag: \"v1\"\r\nConnection: close\r\n\r\nworld!"),
            ("range-total-smaller", b"HTTP/1.1 206 Partial Content\r\nContent-Length: 4\r\nContent-Range: bytes 5-8/9\r\nETag: \"v1\"\r\nConnection: close\r\n\r\nworld"),
            ("etag-weak", b"HTTP/1.1 206 Partial Content\r\nContent-Length: 5\r\nContent-Range: bytes 5-9/10\r\nETag: W/\"v1\"\r\nConnection: close\r\n\r\nworld"),
            ("etag-different", b"HTTP/1.1 206 Partial Content\r\nContent-Length: 5\r\nContent-Range: bytes 5-9/10\r\nETag: \"v2\"\r\nConnection: close\r\n\r\nworld"),
            ("content-length-mismatch", b"HTTP/1.1 206 Partial Content\r\nContent-Length: 6\r\nContent-Range: bytes 5-9/10\r\nETag: \"v1\"\r\nConnection: close\r\n\r\nworld!"),
            ("gzip", b"HTTP/1.1 206 Partial Content\r\nContent-Length: 5\r\nContent-Range: bytes 5-9/10\r\nETag: \"v1\"\r\nContent-Encoding: gzip\r\nConnection: close\r\n\r\nworld"),
            ("unknown-encoding", b"HTTP/1.1 206 Partial Content\r\nContent-Length: 5\r\nContent-Range: bytes 5-9/10\r\nETag: \"v1\"\r\nContent-Encoding: br\r\nConnection: close\r\n\r\nworld"),
            ("short-body", b"HTTP/1.1 206 Partial Content\r\nContent-Length: 5\r\nContent-Range: bytes 5-9/10\r\nETag: \"v1\"\r\nConnection: close\r\n\r\nwo"),
            ("body-longer-than-range", b"HTTP/1.1 206 Partial Content\r\nContent-Range: bytes 5-9/10\r\nETag: \"v1\"\r\nConnection: close\r\n\r\nworld!"),
            ("status-401", b"HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"),
            ("status-403", b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"),
            ("status-404", b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"),
            ("status-410", b"HTTP/1.1 410 Gone\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"),
            ("status-429", b"HTTP/1.1 429 Too Many Requests\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"),
            ("status-500", b"HTTP/1.1 500 Internal Server Error\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"),
            ("html-200", b"HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: 23\r\nConnection: close\r\n\r\n<html>captcha denied</html>"),
        ];
        for (name, response) in cases {
            let (url, server) = serve_checked(response);
            let dest = output();
            let mut state = resumable(&dest);
            let part = part_path(&dest);
            let recovery = state.snapshot_for_recovery(&url).unwrap().unwrap();
            save_recovery(&dest, &recovery).unwrap();
            let result = run_transfer_into(
                &url,
                &mut state,
                Arc::new(TransferControl::new()),
                |_, _| {},
            );
            server.join().unwrap();
            assert!(result.is_err(), "{name} should be rejected");
            if *name == "short-body" {
                let refreshed = state.snapshot_for_recovery(&url).unwrap().unwrap();
                save_recovery(&dest, &refreshed).unwrap();
                assert_eq!(state.bytes, 7, "{name}: received prefix count");
            } else {
                assert_eq!(state.bytes, 5, "{name}: in-memory byte count");
            }
            assert!(!dest.exists(), "{name}: destination published");
            drop(state);
            let actual = fs::read(&part).unwrap();
            let expected_part: &[u8] = if *name == "short-body" {
                b"hellowo"
            } else {
                b"hello"
            };
            assert_eq!(actual, expected_part, "{name}: .part bytes");
            assert_eq!(
                load_recovery(&dest).unwrap().bytes,
                actual.len() as u64,
                "{name}: descriptor"
            );
            fs::remove_dir_all(dest.parent().unwrap()).unwrap();
        }
    }
    #[test]
    fn missing_content_length_is_allowed_when_range_body_is_exact() {
        let (url, server) = serve_checked(b"HTTP/1.1 206 Partial Content\r\nContent-Range: bytes 5-9/10\r\nETag: \"v1\"\r\nConnection: close\r\n\r\nworld");
        let dest = output();
        let state = resumable(&dest);
        assert_eq!(
            run_transfer(&url, state, Arc::new(TransferControl::new()), |_, _| {})
                .unwrap()
                .0,
            TransferOutcome::Completed
        );
        server.join().unwrap();
        assert_eq!(fs::read(&dest).unwrap(), b"helloworld");
        fs::remove_dir_all(dest.parent().unwrap()).unwrap();
    }
    #[test]
    fn exact_resume_with_mislabeled_content_type_is_accepted() {
        let (url, server) = serve_checked(b"HTTP/1.1 206 Partial Content\r\nContent-Type: text/html\r\nContent-Length: 5\r\nContent-Range: bytes 5-9/10\r\nETag: \"v1\"\r\nConnection: close\r\n\r\nworld");
        let dest = output();
        let state = resumable(&dest);
        assert_eq!(
            run_transfer(&url, state, Arc::new(TransferControl::new()), |_, _| {})
                .unwrap()
                .0,
            TransferOutcome::Completed
        );
        server.join().unwrap();
        assert_eq!(fs::read(&dest).unwrap(), b"helloworld");
        fs::remove_dir_all(dest.parent().unwrap()).unwrap();
    }
    #[test]
    fn cancellation_retains_part() {
        let url = "http://127.0.0.1:1/not-contacted";
        let dest = output();
        let state = TransferState::new(&dest).unwrap();
        let part = part_path(&dest);
        let control = Arc::new(TransferControl::new());
        control.cancel();
        let (outcome, _) = run_transfer(url, state, control, |_, _| {}).unwrap();
        assert_eq!(outcome, TransferOutcome::Cancelled);
        assert!(fs::read(&part).unwrap().is_empty());
        fs::remove_file(part).unwrap();
        fs::remove_dir(dest.parent().unwrap()).unwrap();
    }
    #[test]
    fn short_body_is_retained_without_publication() {
        let (url, thread) = serve_checked(b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\nETag: \"v1\"\r\nConnection: close\r\n\r\nshort");
        let dest = output();
        let part = part_path(&dest);
        assert!(run_transfer(
            &url,
            TransferState::new(&dest).unwrap(),
            Arc::new(TransferControl::new()),
            |_, _| {}
        )
        .is_err());
        thread.join().unwrap();
        assert_eq!(fs::read(&part).unwrap(), b"short");
        assert!(!dest.exists());
        fs::remove_file(part).unwrap();
        fs::remove_dir(dest.parent().unwrap()).unwrap();
    }
    #[test]
    fn new_state_never_overwrites_existing_part() {
        let dest = output();
        let part = part_path(&dest);
        fs::write(&part, b"keep").unwrap();
        assert!(TransferState::new(&dest).is_err());
        assert_eq!(fs::read(&part).unwrap(), b"keep");
        fs::remove_file(part).unwrap();
        fs::remove_dir(dest.parent().unwrap()).unwrap();
    }
}

#[cfg(test)]
mod cancel_cleanup_tests {
    use super::*;
    #[test]
    fn discards_owned_partial_but_preserves_final_file() {
        let dir = std::env::temp_dir().join(format!(
            "fluxodm-cancel-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        let dest = dir.join("file.exe");
        let mut state = TransferState::new(&dest).unwrap();
        state.file.as_mut().unwrap().write_all(b"partial").unwrap();
        fs::write(&dest, b"external file").unwrap();
        state.discard_partial().unwrap();
        assert!(!part_path(&dest).exists());
        assert_eq!(fs::read(&dest).unwrap(), b"external file");
        state.discard_partial().unwrap();
        fs::remove_dir_all(dir).unwrap();
    }
}

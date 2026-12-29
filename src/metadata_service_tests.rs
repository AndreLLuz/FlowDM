#[cfg(test)]
mod tests {
    use super::*;
    use crate::http_metadata::ProbeMethod;
    use std::{
        io::{Read, Write},
        net::TcpListener,
        sync::{atomic::AtomicUsize, Condvar},
        time::Duration,
    };

    fn base_config() -> ServiceConfig {
        ServiceConfig {
            workers: 2,
            max_concurrent: 2,
            max_pending_jobs: 8,
            cache_ttl: Duration::from_secs(5),
            max_cache_entries: 16,
            default_debounce: Duration::ZERO,
        }
    }

    fn probe_metadata(final_url: &str, filename: Option<&str>) -> HttpMetadata {
        HttpMetadata {
            requested_url: final_url.to_owned(),
            final_url: final_url.to_owned(),
            status: 200,
            method: ProbeMethod::Head,
            redirect_count: 0,
            content_disposition: filename
                .map(|name| vec![format!("attachment; filename=\"{name}\"")])
                .unwrap_or_default(),
            content_type: None,
        }
    }

    fn wait_result(service: &MetadataService, timeout: Duration) -> MetadataResult {
        let deadline = Instant::now() + timeout;
        loop {
            if let Some(result) = service.poll() {
                return result;
            }
            assert!(
                Instant::now() < deadline,
                "tempo esgotado aguardando resultado do servico"
            );
            thread::sleep(Duration::from_millis(2));
        }
    }

    fn collect_results(
        service: &MetadataService,
        count: usize,
        timeout: Duration,
    ) -> Vec<MetadataResult> {
        let deadline = Instant::now() + timeout;
        let mut results = Vec::with_capacity(count);
        while results.len() < count {
            if let Some(result) = service.poll() {
                results.push(result);
            } else {
                assert!(
                    Instant::now() < deadline,
                    "tempo esgotado: obtidos {} de {count} resultados",
                    results.len()
                );
                thread::sleep(Duration::from_millis(2));
            }
        }
        results
    }

    fn wait_until(mut condition: impl FnMut() -> bool, timeout: Duration) {
        let deadline = Instant::now() + timeout;
        while !condition() {
            assert!(Instant::now() < deadline, "condicao nao satisfeita a tempo");
            thread::sleep(Duration::from_millis(2));
        }
    }

    fn make_gate() -> Arc<(Mutex<bool>, Condvar)> {
        Arc::new((Mutex::new(false), Condvar::new()))
    }

    fn wait_gate(gate: &Arc<(Mutex<bool>, Condvar)>) {
        let (lock, condvar) = gate.as_ref();
        let mut open = lock.lock().unwrap();
        while !*open {
            open = condvar.wait(open).unwrap();
        }
    }

    fn open_gate(gate: &Arc<(Mutex<bool>, Condvar)>) {
        let (lock, condvar) = gate.as_ref();
        *lock.lock().unwrap() = true;
        condvar.notify_all();
    }

    #[test]
    fn request_and_poll_never_block_and_manual_choice_is_preserved() {
        let calls = Arc::new(AtomicUsize::new(0));
        let gate = make_gate();
        let calls_probe = Arc::clone(&calls);
        let gate_probe = Arc::clone(&gate);
        let probe: Probe = Arc::new(move |url, _cancel| {
            calls_probe.fetch_add(1, Ordering::SeqCst);
            wait_gate(&gate_probe);
            Ok(probe_metadata(url, Some("real.pdf")))
        });
        let service = MetadataService::with_probe(base_config(), probe);

        // Destino manual nunca chama a sonda e nao recebe nome de arquivo.
        let mut manual = MetadataRequest::automatic(1, 1, "https://cdn.example/manual");
        manual.destination = DestinationState::Manual;
        manual.provided_filename = Some("escolha-manual.pdf".to_owned());
        let started = Instant::now();
        let manual_id = service.request(manual);
        assert!(started.elapsed() < Duration::from_millis(100));
        let manual_result = wait_result(&service, Duration::from_secs(2));
        assert_eq!(manual_result.job_id, manual_id);
        assert_eq!(manual_result.key, 1);
        assert_eq!(manual_result.generation, 1);
        assert_eq!(manual_result.outcome, MetadataOutcome::SkippedManual);
        assert_eq!(calls.load(Ordering::SeqCst), 0);

        let automatic = MetadataRequest::automatic(2, 7, "https://cdn.example/arquivo");
        let started = Instant::now();
        let job_id = service.request(automatic);
        assert!(
            started.elapsed() < Duration::from_millis(100),
            "request bloqueou a chamada: {:?}",
            started.elapsed()
        );
        wait_until(|| calls.load(Ordering::SeqCst) == 1, Duration::from_secs(2));
        let started = Instant::now();
        assert!(service.poll().is_none());
        assert!(
            started.elapsed() < Duration::from_millis(100),
            "poll bloqueou a chamada: {:?}",
            started.elapsed()
        );
        assert!(service.poll().is_none(), "sonda ainda esta retida");

        open_gate(&gate);
        let result = wait_result(&service, Duration::from_secs(2));
        assert_eq!(result.job_id, job_id);
        assert_eq!(result.key, 2);
        assert_eq!(result.generation, 7);
        match result.outcome {
            MetadataOutcome::Resolved {
                filename,
                metadata,
                from_cache,
            } => {
                assert_eq!(filename, "real.pdf");
                assert_eq!(metadata.requested_url, "https://cdn.example/arquivo");
                assert!(!from_cache);
            }
            other => panic!("resultado inesperado: {other:?}"),
        }
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        service.join();
    }

    #[test]
    fn single_flight_deduplicates_same_normalized_url() {
        let calls = Arc::new(AtomicUsize::new(0));
        let gate = make_gate();
        let calls_probe = Arc::clone(&calls);
        let gate_probe = Arc::clone(&gate);
        let probe: Probe = Arc::new(move |url, _cancel| {
            calls_probe.fetch_add(1, Ordering::SeqCst);
            wait_gate(&gate_probe);
            Ok(probe_metadata(url, Some("unico.iso")))
        });
        let service = MetadataService::with_probe(base_config(), probe);
        let url = "https://cdn.example/files/unico.iso?token=assinado";
        let first = service.request(MetadataRequest::automatic(10, 1, url));
        let second = service.request(MetadataRequest::automatic(11, 2, format!("{url}#frag")));
        wait_until(|| calls.load(Ordering::SeqCst) == 1, Duration::from_secs(2));
        thread::sleep(Duration::from_millis(60));
        assert_eq!(
            calls.load(Ordering::SeqCst),
            1,
            "mesma URL normalizada deve compartilhar uma unica sonda"
        );
        assert!(service.poll().is_none());
        open_gate(&gate);
        let results = collect_results(&service, 2, Duration::from_secs(2));
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        let mut ids: Vec<(u64, u64, Option<String>)> = results
            .iter()
            .map(|result| {
                assert_eq!(result.url.trim_end_matches("#frag"), url);
                let filename = match &result.outcome {
                    MetadataOutcome::Resolved {
                        filename,
                        from_cache,
                        ..
                    } => {
                        assert!(!from_cache);
                        Some(filename.clone())
                    }
                    other => panic!("resultado inesperado: {other:?}"),
                };
                (result.job_id, result.generation, filename)
            })
            .collect();
        ids.sort();
        assert_eq!(
            ids,
            vec![
                (first, 1, Some("unico.iso".to_owned())),
                (second, 2, Some("unico.iso".to_owned())),
            ]
        );
        service.join();
    }

    #[test]
    fn cache_respects_query_fragment_and_ttl() {
        let calls = Arc::new(AtomicUsize::new(0));
        let calls_probe = Arc::clone(&calls);
        let probe: Probe = Arc::new(move |url, _cancel| {
            calls_probe.fetch_add(1, Ordering::SeqCst);
            Ok(probe_metadata(url, Some("cache.pdf")))
        });
        let mut config = base_config();
        config.cache_ttl = Duration::from_millis(80);
        let service = MetadataService::with_probe(config, probe);
        let url_a = "https://cdn.example/arquivo.pdf?token=assinatura-1";

        let first = service.request(MetadataRequest::automatic(20, 1, url_a));
        let result = wait_result(&service, Duration::from_secs(2));
        assert_eq!(result.job_id, first);
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert!(matches!(
            result.outcome,
            MetadataOutcome::Resolved {
                from_cache: false,
                ..
            }
        ));

        // Fragmento nao faz parte da chave normalizada do cache.
        let hit = service.request(MetadataRequest::automatic(21, 1, format!("{url_a}#parte")));
        let result = wait_result(&service, Duration::from_secs(2));
        assert_eq!(result.job_id, hit);
        assert_eq!(calls.load(Ordering::SeqCst), 1, "deveria usar o cache");
        match result.outcome {
            MetadataOutcome::Resolved {
                filename,
                from_cache,
                ..
            } => {
                assert_eq!(filename, "cache.pdf");
                assert!(from_cache);
            }
            other => panic!("resultado inesperado: {other:?}"),
        }

        // Query assinada diferente e outra chave de cache.
        let other_query = service.request(MetadataRequest::automatic(
            22,
            1,
            "https://cdn.example/arquivo.pdf?token=assinatura-2",
        ));
        let result = wait_result(&service, Duration::from_secs(2));
        assert_eq!(result.job_id, other_query);
        assert_eq!(calls.load(Ordering::SeqCst), 2);
        assert!(matches!(
            result.outcome,
            MetadataOutcome::Resolved {
                from_cache: false,
                ..
            }
        ));

        thread::sleep(Duration::from_millis(160));
        let expired = service.request(MetadataRequest::automatic(23, 1, url_a));
        let result = wait_result(&service, Duration::from_secs(2));
        assert_eq!(result.job_id, expired);
        assert_eq!(calls.load(Ordering::SeqCst), 3, "TTL expirado");
        assert!(matches!(
            result.outcome,
            MetadataOutcome::Resolved {
                from_cache: false,
                ..
            }
        ));
        service.join();
    }

    #[test]
    fn simultaneous_probes_are_bounded_by_worker_and_concurrency_limits() {
        let calls = Arc::new(AtomicUsize::new(0));
        let active = Arc::new(AtomicUsize::new(0));
        let max_active = Arc::new(AtomicUsize::new(0));
        let (calls_probe, active_probe, max_probe) = (
            Arc::clone(&calls),
            Arc::clone(&active),
            Arc::clone(&max_active),
        );
        let probe: Probe = Arc::new(move |url, _cancel| {
            calls_probe.fetch_add(1, Ordering::SeqCst);
            let now_active = active_probe.fetch_add(1, Ordering::SeqCst) + 1;
            max_probe.fetch_max(now_active, Ordering::SeqCst);
            thread::sleep(Duration::from_millis(60));
            active_probe.fetch_sub(1, Ordering::SeqCst);
            Ok(probe_metadata(url, Some("concorrente.bin")))
        });
        let mut config = base_config();
        config.workers = 2;
        config.max_concurrent = 2;
        config.max_pending_jobs = 16;
        let service = MetadataService::with_probe(config, probe);
        for index in 0..6u64 {
            let url = format!("https://cdn.example/item-{index}.iso");
            service.request(MetadataRequest::automatic(100 + index, 1, url));
        }
        let results = collect_results(&service, 6, Duration::from_secs(4));
        assert_eq!(calls.load(Ordering::SeqCst), 6);
        assert_eq!(
            max_active.load(Ordering::SeqCst),
            2,
            "no maximo dois workers e dois voos simultaneos"
        );
        assert_eq!(active.load(Ordering::SeqCst), 0);
        for result in &results {
            assert!(
                matches!(result.outcome, MetadataOutcome::Resolved { .. }),
                "{result:?}"
            );
        }
        service.join();
    }

    #[test]
    fn pending_queue_limit_evicts_queued_jobs_but_not_running_flight() {
        let calls = Arc::new(AtomicUsize::new(0));
        let gate = make_gate();
        let calls_probe = Arc::clone(&calls);
        let gate_probe = Arc::clone(&gate);
        let probe: Probe = Arc::new(move |url, _cancel| {
            let call = calls_probe.fetch_add(1, Ordering::SeqCst);
            if call == 0 {
                wait_gate(&gate_probe);
            }
            Ok(probe_metadata(url, Some("fila.iso")))
        });
        let mut config = base_config();
        config.workers = 1;
        config.max_concurrent = 1;
        config.max_pending_jobs = 2;
        let service = MetadataService::with_probe(config, probe);

        let running = service.request(MetadataRequest::automatic(
            30,
            1,
            "https://cdn.example/a.iso",
        ));
        wait_until(|| calls.load(Ordering::SeqCst) == 1, Duration::from_secs(2));

        let mut queued_requests = Vec::new();
        for (key, name) in [(31u64, "b"), (32, "c"), (33, "d")] {
            let mut request =
                MetadataRequest::automatic(key, 1, format!("https://cdn.example/{name}.iso"));
            request.delay = Some(Duration::from_millis(80));
            queued_requests.push(service.request(request));
        }
        thread::sleep(Duration::from_millis(30));
        open_gate(&gate);

        let results = collect_results(&service, 3, Duration::from_secs(3));
        let mut keys: Vec<(u64, u64)> = results
            .iter()
            .map(|result| (result.key, result.job_id))
            .collect();
        keys.sort();
        assert_eq!(
            keys,
            vec![
                (30, running),
                (32, queued_requests[1]),
                (33, queued_requests[2]),
            ],
            "a requisicao enfileirada mais antiga (31) deve ser descartada"
        );
        for result in &results {
            assert!(
                matches!(result.outcome, MetadataOutcome::Resolved { .. }),
                "{result:?}"
            );
        }
        thread::sleep(Duration::from_millis(120));
        assert!(
            service.poll().is_none(),
            "nao deve haver resultado atrasado para o job descartado"
        );
        service.join();
    }

    #[test]
    fn newer_request_for_same_key_supersedes_previous_generation() {
        let seen = Arc::new(Mutex::new(Vec::<String>::new()));
        let seen_probe = Arc::clone(&seen);
        let probe: Probe = Arc::new(move |url, cancel| {
            assert!(!cancel.load(Ordering::Acquire));
            seen_probe.lock().unwrap().push(url.to_owned());
            Ok(probe_metadata(url, None))
        });
        let mut config = base_config();
        config.default_debounce = Duration::from_millis(80);
        let service = MetadataService::with_probe(config, probe);

        let old = MetadataRequest::automatic(40, 1, "https://cdn.example/antigo.iso");
        let old_id = service.request(old);
        let mut newer = MetadataRequest::automatic(40, 2, "https://cdn.example/novo.iso");
        newer.delay = Some(Duration::ZERO);
        let new_id = service.request(newer);
        assert!(new_id > old_id);
        let result = wait_result(&service, Duration::from_secs(2));
        assert_eq!(result.key, 40);
        assert_eq!(result.generation, 2);
        assert_eq!(result.job_id, new_id);
        assert_eq!(result.url, "https://cdn.example/novo.iso");
        match result.outcome {
            MetadataOutcome::Resolved {
                filename,
                from_cache,
                ..
            } => {
                assert_eq!(filename, "novo.iso");
                assert!(!from_cache);
            }
            other => panic!("resultado inesperado: {other:?}"),
        }
        thread::sleep(Duration::from_millis(150));
        assert!(service.poll().is_none(), "geracao antiga nao pode emitir");
        assert_eq!(
            *seen.lock().unwrap(),
            vec!["https://cdn.example/novo.iso".to_owned()]
        );
        service.join();
    }

    #[test]
    fn cancel_key_and_cancel_all_suppress_stale_results_and_service_continues() {
        let started = Arc::new(AtomicUsize::new(0));
        let started_probe = Arc::clone(&started);
        let probe: Probe = Arc::new(move |url, cancel| {
            started_probe.fetch_add(1, Ordering::SeqCst);
            for _ in 0..8 {
                if cancel.load(Ordering::Acquire) {
                    return Err(MetadataError::Cancelled);
                }
                thread::sleep(Duration::from_millis(5));
            }
            Ok(probe_metadata(url, Some("resolvido.pdf")))
        });
        let service = MetadataService::with_probe(base_config(), probe);

        service.request(MetadataRequest::automatic(
            50,
            1,
            "https://cdn.example/cancelar.iso",
        ));
        service.request(MetadataRequest::automatic(
            51,
            1,
            "https://cdn.example/manter.iso",
        ));
        wait_until(
            || started.load(Ordering::SeqCst) >= 2,
            Duration::from_secs(2),
        );
        service.cancel_key(50);
        let result = wait_result(&service, Duration::from_secs(2));
        assert_eq!(result.key, 51);
        assert!(matches!(result.outcome, MetadataOutcome::Resolved { .. }));
        thread::sleep(Duration::from_millis(40));
        assert!(service.poll().is_none(), "job cancelado nao pode emitir");

        // O servico continua funcional depois do cancelamento pontual.
        service.request(MetadataRequest::automatic(
            52,
            1,
            "https://cdn.example/apos-cancel.iso",
        ));
        let result = wait_result(&service, Duration::from_secs(2));
        assert_eq!(result.key, 52);
        assert!(matches!(result.outcome, MetadataOutcome::Resolved { .. }));

        // cancel_all tambem descarta voos ativos sem travar os workers.
        service.request(MetadataRequest::automatic(
            53,
            1,
            "https://cdn.example/lote-a.iso",
        ));
        service.request(MetadataRequest::automatic(
            54,
            1,
            "https://cdn.example/lote-b.iso",
        ));
        wait_until(
            || started.load(Ordering::SeqCst) >= 5,
            Duration::from_secs(2),
        );
        service.cancel_all();
        thread::sleep(Duration::from_millis(80));
        assert!(service.poll().is_none(), "cancel_all nao pode emitir");
        service.request(MetadataRequest::automatic(
            55,
            1,
            "https://cdn.example/depois.iso",
        ));
        let result = wait_result(&service, Duration::from_secs(2));
        assert_eq!(result.key, 55);
        assert!(matches!(result.outcome, MetadataOutcome::Resolved { .. }));
        service.join();
    }

    #[test]
    fn shutdown_cancels_active_workers_and_join_is_bounded() {
        let started = Arc::new(AtomicUsize::new(0));
        let started_probe = Arc::clone(&started);
        let probe: Probe = Arc::new(move |_url, cancel| {
            started_probe.fetch_add(1, Ordering::SeqCst);
            let limit = Instant::now() + Duration::from_secs(5);
            while Instant::now() < limit {
                if cancel.load(Ordering::Acquire) {
                    return Err(MetadataError::Cancelled);
                }
                thread::sleep(Duration::from_millis(5));
            }
            Err(MetadataError::Timeout)
        });
        let service = MetadataService::with_probe(base_config(), probe);
        service.request(MetadataRequest::automatic(
            56,
            1,
            "https://cdn.example/encerramento.iso",
        ));
        wait_until(
            || started.load(Ordering::SeqCst) == 1,
            Duration::from_secs(2),
        );
        let closing = Instant::now();
        service.join();
        assert!(
            closing.elapsed() < Duration::from_millis(500),
            "join demorou {:?} com worker ativo",
            closing.elapsed()
        );
        assert!(started.load(Ordering::SeqCst) == 1);
    }

    #[test]
    fn failures_and_invalid_urls_are_reported_without_negative_cache() {
        let calls = Arc::new(AtomicUsize::new(0));
        let calls_probe = Arc::clone(&calls);
        let probe: Probe = Arc::new(move |url, _cancel| {
            calls_probe.fetch_add(1, Ordering::SeqCst);
            if url.contains("negado") {
                Err(MetadataError::HttpStatus(403))
            } else {
                Ok(probe_metadata(url, Some("liberado.pdf")))
            }
        });
        let service = MetadataService::with_probe(base_config(), probe);
        let denied = "https://cdn.example/negado.pdf?token=1";
        let first = service.request(MetadataRequest::automatic(60, 1, denied));
        let result = wait_result(&service, Duration::from_secs(2));
        assert_eq!(result.job_id, first);
        assert_eq!(
            result.outcome,
            MetadataOutcome::Failed(MetadataError::HttpStatus(403))
        );
        assert_eq!(calls.load(Ordering::SeqCst), 1);

        let second = service.request(MetadataRequest::automatic(61, 1, denied));
        let result = wait_result(&service, Duration::from_secs(2));
        assert_eq!(result.job_id, second);
        assert_eq!(
            result.outcome,
            MetadataOutcome::Failed(MetadataError::HttpStatus(403))
        );
        assert_eq!(
            calls.load(Ordering::SeqCst),
            2,
            "falhas nao devem ser guardadas em cache"
        );

        let invalid = service.request(MetadataRequest::automatic(
            62,
            1,
            "ftp://cdn.example/arquivo.iso",
        ));
        let result = wait_result(&service, Duration::from_secs(2));
        assert_eq!(result.job_id, invalid);
        assert_eq!(
            result.outcome,
            MetadataOutcome::Failed(MetadataError::InvalidUrl)
        );
        assert_eq!(calls.load(Ordering::SeqCst), 2);

        let ok = service.request(MetadataRequest::automatic(
            63,
            1,
            "https://cdn.example/liberado.iso",
        ));
        let result = wait_result(&service, Duration::from_secs(2));
        assert_eq!(result.job_id, ok);
        match result.outcome {
            MetadataOutcome::Resolved { filename, .. } => {
                assert_eq!(filename, "liberado.pdf");
            }
            other => panic!("resultado inesperado: {other:?}"),
        }
        assert_eq!(calls.load(Ordering::SeqCst), 3);
        service.join();
    }

    #[test]
    fn service_integrates_with_real_probe_against_local_tcp_server() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let requests = Arc::new(Mutex::new(Vec::<String>::new()));
        let requests_server = Arc::clone(&requests);
        let server = thread::spawn(move || {
            for _ in 0..2 {
                let (mut stream, _) = listener.accept().unwrap();
                let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                let mut buffer = [0u8; 2048];
                let count = stream.read(&mut buffer).unwrap_or(0);
                let request = String::from_utf8_lossy(&buffer[..count]).into_owned();
                requests_server.lock().unwrap().push(request.clone());
                let response: Vec<u8> = if request.starts_with("HEAD ") {
                    b"HTTP/1.1 405 Method Not Allowed\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                        .to_vec()
                } else {
                    b"HTTP/1.1 206 Partial Content\r\nContent-Disposition: attachment; filename=\"integracao.pdf\"\r\nContent-Type: application/pdf\r\nContent-Range: bytes 0-0/10\r\nContent-Length: 1\r\nConnection: close\r\n\r\nx"
                        .to_vec()
                };
                let _ = stream.write_all(&response);
                let _ = stream.flush();
            }
        });
        let mut config = base_config();
        config.workers = 1;
        config.max_concurrent = 1;
        let service = MetadataService::new(config);
        let url = format!("http://{addr}/download?token=assinado");
        let mut request = MetadataRequest::automatic(70, 3, url.clone());
        request.provided_filename = Some("Unconfirmed 123.crdownload".to_owned());
        let job_id = service.request(request);
        let result = wait_result(&service, Duration::from_secs(5));
        assert_eq!(result.job_id, job_id);
        assert_eq!(result.key, 70);
        assert_eq!(result.generation, 3);
        match result.outcome {
            MetadataOutcome::Resolved {
                filename,
                metadata,
                from_cache,
            } => {
                assert_eq!(filename, "integracao.pdf");
                assert!(!from_cache);
                assert_eq!(metadata.method, ProbeMethod::GetRange);
                assert_eq!(metadata.status, 206);
                assert_eq!(metadata.redirect_count, 0);
                assert_eq!(metadata.requested_url, url);
            }
            other => panic!("resultado inesperado: {other:?}"),
        }
        server.join().unwrap();
        let logged = requests.lock().unwrap().clone();
        assert_eq!(logged.len(), 2);
        assert!(logged[0].starts_with("HEAD /download?token=assinado "));
        assert!(logged[1].starts_with("GET /download?token=assinado "));
        assert!(logged[1].to_ascii_lowercase().contains("range: bytes=0-0"));
        for request in &logged {
            let lower = request.to_ascii_lowercase();
            for forbidden in ["cookie:", "authorization:", "proxy-authorization:"] {
                assert!(!lower.contains(forbidden), "{forbidden} em {request}");
            }
        }
        service.join();
    }
}

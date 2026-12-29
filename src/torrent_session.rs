async fn run(
    source: String,
    mut dest: PathBuf,
    peers: u32,
    mut commands: channel::UnboundedReceiver<Command>,
    mut stop: watch::Receiver<bool>,
    tx: &mpsc::Sender<Event>,
    resume: bool,
    auto_named: bool,
    metadata_searches: &Semaphore,
    limits: &Mutex<WorkerLimits>,
) -> Result<()> {
    let mut metadata_slot = Some(tokio::select! {
        biased;
        _ = stop.changed() => return Ok(()),
        permit = async {
            if let Ok(permit) = metadata_searches.try_acquire() {
                return Ok(permit);
            }
            let _ = tx.send(Event::Status("Aguardando vaga para buscar metadados".into()));
            metadata_searches.acquire().await
        } => permit?,
    });
    let magnet = is_magnet_source(&source);
    let source_for_engine = normalized_magnet_source(&source);
    let opts = SessionOptions {
        // DHT also for .torrent files: a dead tracker must not strand the
        // task. The engine itself disables DHT for private torrents.
        dht: if !cfg!(test) && std::env::var("FLUXODM_LOOPBACK_ONLY").ok().as_deref() != Some("1") {
            Some(DhtSessionConfig {
                persistence: None,
                ..Default::default()
            })
        } else {
            None
        },
        // No incoming listener and no UPnP port forwarding: peers are
        // reached through outgoing connections only.
        listen: None,
        persistence: None,
        fastresume: false,
        disable_local_service_discovery: true,
        peer_limit: Some(peers as usize),
        // Announce only the program name, not its version: trackers and
        // peers do not need a fingerprint of the exact build.
        client_name_and_version: Some(CLIENT_NAME.to_owned()),
        ..Default::default()
    };
    let session = tokio::select! {
        biased;
        _ = stop.changed() => return Ok(()),
        session = Session::new_with_opts(dest.clone(), opts) => session?,
    };
    // Keep the reservation outside the cancellable future, until session cleanup.
    let mut peer_reservation = None;
    let work = async {
        let _ = tx.send(Event::Status(
            if magnet {
                "Obtendo metadados do magnet…"
            } else {
                "Lendo arquivo torrent…"
            }
            .to_owned(),
        ));
        let add = if magnet {
            AddTorrent::from_url(source_for_engine.clone())
        } else {
            AddTorrent::from_bytes(read_torrent_bounded(Path::new(&source))?)
        };
        let add_future = session.add_torrent(
            add,
            Some(AddTorrentOptions {
                list_only: true,
                output_folder: Some(dest.to_string_lossy().into_owned()),
                ..Default::default()
            }),
        );
        tokio::pin!(add_future);
        let started = tokio::time::Instant::now();
        let response = loop {
            match tokio::time::timeout(Duration::from_secs(15), &mut add_future).await {
                Ok(response) => break response?,
                Err(_) => {
                    let waited = started.elapsed();
                    if waited >= Duration::from_secs(120) {
                        bail!(
                            "Tempo esgotado ao obter metadados (120s sem resposta de peers/trackers). Confira a conexão, se o magnet está completo e tente de novo."
                        );
                    }
                    let _ = tx.send(Event::Status(format!(
                        "Obtendo metadados… {}s sem resposta ainda, procurando peers",
                        waited.as_secs()
                    )));
                }
            }
        };
        let preview = match response {
            AddTorrentResponse::ListOnly(p) => p,
            _ => bail!("Resposta inesperada de metadados."),
        };
        let mut entries = Vec::new();
        let mut names = std::collections::HashSet::new();
        let mut directories = std::collections::HashSet::new();
        for f in preview.info.iter_file_details() {
            if f.attrs().symlink || f.symlink_path.is_some() {
                bail!("Torrent contem link simbolico, que nao e permitido nesta versao.");
            }
            let components = f.filename.to_vec();
            validate_path(&components, &mut names, &mut directories)?;
            let name = f.filename.to_string();
            entries.push(FileEntry {
                name,
                length: f.len,
            });
            if entries.len() > 10000 {
                bail!("Limite experimental: 10000 arquivos.");
            }
        }
        if entries.is_empty() {
            bail!("Torrent não contém arquivos.");
        }
        let count = entries.len();
        if auto_named {
            let root = dest.clone();
            let name = preview
                .info
                .name()
                .map(|name| name.into_owned())
                .unwrap_or_else(|| "Torrent".to_owned());
            dest = torrent_destination_for_name(&root, &name)?;
            std::fs::create_dir(&dest).context("Não foi possível reservar a pasta do torrent.")?;
            write_resume_marker(&dest, &source)?;
            let _ = tx.send(Event::Destination(dest.clone()));
        }
        // ListOnly retains the resolved metainfo, including its announce URLs.
        let trackers = tracker_addresses(&preview.torrent_bytes);
        let _ = tx.send(Event::Trackers(trackers));
        // Release the search slot before waiting for file selection or transfer.
        // On error/cancellation it remains held until session cleanup below.
        drop(metadata_slot.take());
        if let Some(name) = preview.info.name() {
            let _ = tx.send(Event::Name(name.into_owned()));
        }
        let _ = tx.send(Event::Prepared(entries));
        let (files, concurrency) = loop {
            match commands.recv().await.context("Comando interrompido.")? {
                Command::Start {
                    files, concurrency, ..
                } => break (files, concurrency),
                _ => continue,
            }
        };
        if files.is_empty() || files.iter().any(|&i| i >= count) {
            bail!("Selecione ao menos um arquivo válido.");
        }
        let peer_share = transfer_peer_share(peers, concurrency);
        // Reserve before opening the destination or starting the engine.
        let _ = tx.send(Event::Status(
            "Aguardando vaga no limite global de peers".into(),
        ));
        let reservation = TRANSFER_PEERS.acquire_many(peer_share);
        tokio::pin!(reservation);
        loop {
            tokio::select! {
                permit = &mut reservation => {
                    peer_reservation = Some(permit?);
                    break;
                }
                command = commands.recv() => {
                    if matches!(command.context("Comando interrompido.")?, Command::Pause) {
                        let _ = tx.send(Event::PauseBeforeStart);
                        return Ok(());
                    }
                }
            }
        }
        if resume || auto_named {
            validate_resume_destination(&dest, &source)?;
        } else {
            validate_destination(&dest)?;
            std::fs::create_dir(&dest).context("Não foi possível reservar a pasta nova.")?;
            write_resume_marker(&dest, &source)?;
        }
        let _ = tx.send(Event::Status(
            "Verificando peças e conectando aos peers…".into(),
        ));
        limits.lock().unwrap().attach(&session);
        let h = session
            .add_torrent(
                AddTorrent::from_bytes(preview.torrent_bytes),
                Some(AddTorrentOptions {
                    only_files: Some(files),
                    output_folder: Some(dest.to_string_lossy().into_owned()),
                    initial_peers: Some(preview.seen_peers),
                    overwrite: resume,
                    ratelimits: LimitsConfig::default(),
                    peer_limit: Some(peer_share as usize),
                    ..Default::default()
                }),
            )
            .await?
            .into_handle()
            .context("Torrent não iniciado.")?;
        let mut interval = tokio::time::interval(Duration::from_millis(500));
        let mut trackers = h
            .shared()
            .trackers
            .iter()
            .map(|url| url.to_string())
            .collect::<Vec<_>>();
        trackers.sort();
        let _ = tx.send(Event::Trackers(trackers));
        let mut completed = false;
        let mut stall = StallTracker::default();
        let run_started = std::time::Instant::now();
        loop {
            tokio::select! {
                c=commands.recv()=> {
                    match c.context("Comando interrompido.")? {
                        Command::Pause=> {
                            let old_live = h.live().map(|live| Arc::downgrade(&live));
                            if !h.is_paused() {
                                session.pause(&h).await?;
                            }
                            // Cancellation is asynchronous inside librqbit. Wait until
                            // the old live state and its connection tasks are gone.
                            while old_live.as_ref().is_some_and(|live| live.strong_count() != 0) {
                                tokio::time::sleep(Duration::from_millis(10)).await;
                            }
                            if h.is_paused() {
                                peer_reservation.take();
                                let stats = h.stats();
                                let _ = tx.send(Event::PauseConfirmed {
                                    progress_bytes: stats.progress_bytes,
                                    total_bytes: stats.total_bytes,
                                    complete: completed || stats.finished,
                                });
                            }
                        }
                        Command::ResumeSelected(files) => {
                            if !completed && h.is_paused() {
                                if files.is_empty() || files.iter().any(|&i| i >= count) { bail!("Selecione ao menos um arquivo válido."); }
                                let selected: std::collections::HashSet<_> = files.into_iter().collect();
                                let previous = h.only_files().map(|files| files.into_iter().collect::<std::collections::HashSet<_>>());
                                if previous.as_ref() != Some(&selected) {
                                    session.update_only_files(&h, &selected).await?;
                                }
                                let _ = tx.send(Event::Status("Aguardando vaga no limite global de peers".into()));
                                let reservation = TRANSFER_PEERS.acquire_many(peer_share);
                                tokio::pin!(reservation);
                                // Pausing again while waiting must not require another torrent to finish.
                                loop {
                                    tokio::select! {
                                        permit = &mut reservation => {
                                            peer_reservation = Some(permit?);
                                            session.unpause(&h).await?;
                                            break;
                                        }
                                        command = commands.recv() => {
                                            if matches!(command.context("Comando interrompido.")?, Command::Pause) {
                                                let stats = h.stats();
                                                let _ = tx.send(Event::PauseConfirmed {
                                                    progress_bytes: stats.progress_bytes,
                                                    total_bytes: stats.total_bytes,
                                                    complete: stats.finished,
                                                });
                                                break;
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        Command::Limits {..}=>{}
                        Command::Start {..}=>{}
                    }
                }
                _=interval.tick()=>{
                    let stats=h.stats();
                    if stats.finished && !completed {
                        let old_live = h.live().map(|live| Arc::downgrade(&live));
                        if !h.is_paused() { session.pause(&h).await?; }
                        while old_live.as_ref().is_some_and(|live| live.strong_count() != 0) {
                            tokio::time::sleep(Duration::from_millis(10)).await;
                        }
                        completed=true;
                        peer_reservation.take();
                    }
                    if matches!(stats.state, TorrentStatsState::Error) {
                        // Fatal engine error: end the worker so the task is
                        // marked Error, frees its queue slot and can be
                        // retried with Continuar instead of spinning forever.
                        bail!("{}", engine_error_message(stats.error.as_deref()));
                    }
                    let peers_now = stats.live.as_ref()
                        .map(|live| live.snapshot.peer_stats.live as u64).unwrap_or(0);
                    let stall_state = if completed || h.is_paused() {
                        Stall::Normal
                    } else {
                        stall.observe(run_started.elapsed(), peers_now, stats.progress_bytes)
                    };
                    let state=if completed {"Concluído — compartilhamento parado"}
                        else {match stats.state {TorrentStatsState::Initializing{..}=>"Verificando integridade",
                            TorrentStatsState::Live=>match stall_state {
                                Stall::NoPeers=>"Sem peers no momento — procurando na rede",
                                Stall::NoProgress=>"Sem progresso — tentando reconectar",
                                Stall::Normal=>"Transferindo",
                            },
                            TorrentStatsState::Paused=>"Pausado",
                            TorrentStatsState::Error=>"Erro"}};
                    let mut text=format!("{state}\r\nVerificado: {} / {} bytes\r\nEnviado: {} bytes",
                        stats.progress_bytes,stats.total_bytes,stats.uploaded_bytes);
                    if let Some(live)=&stats.live {text.push_str(&format!("\r\nDownload: {}   Upload: {}\r\nPeers conectados: {}   Seeds conectados: {}",
                        live.download_speed,live.upload_speed,live.snapshot.peer_stats.live,live.snapshot.peer_stats.live_seeders));}
                    let live = if completed || h.is_paused() { None } else {
                        stats.live.as_ref().and_then(|live| {
                            let state = h.live()?;
                            let mut connected_peers = state.per_peer_stats_snapshot(Default::default())
                                .peers.into_iter().filter_map(|(address, peer)| Some(PeerDetails {
                                    address: address.parse().ok()?,
                                    client: peer.client_name,
                                    connection: peer.conn_kind.map(|kind| kind.to_string()),
                                    state: peer.state.to_owned(),
                                    downloaded: peer.counters.fetched_bytes,
                                    uploaded: peer.counters.uploaded_bytes,
                                    checked_pieces: peer.counters.downloaded_and_checked_pieces,
                                })).collect::<Vec<_>>();
                            connected_peers.sort_by_key(|peer| peer.address);
                            Some(LiveTransfer {
                                sampled_at: std::time::Instant::now(),
                                download_bps: live.download_speed.as_bytes(),
                                upload_bps: live.upload_speed.as_bytes(),
                                seeds: live.snapshot.peer_stats.live_seeders as u64,
                                peers: live.snapshot.peer_stats.live as u64,
                                connected_peers,
                            })
                        })
                    };
                    if let Some(error)=stats.error {text.push_str(&format!("\r\n{error}"));}
                    let _=tx.send(Event::Stats {text,paused:h.is_paused(),complete:completed,
                        progress_bytes:stats.progress_bytes,total_bytes:stats.total_bytes,uploaded_bytes:stats.uploaded_bytes,file_progress:stats.file_progress,live});
                }
            }
        }
        #[allow(unreachable_code)]
        Ok::<(), anyhow::Error>(())
    };
    let result = tokio::select! {
        r=work=>r,
        _=stop.changed()=>Ok(()),
    };
    let _ = tokio::time::timeout(Duration::from_secs(5), session.stop()).await;
    // The session has stopped accepting transfers. Collect the final verified
    // counters before Stopped is sent, including when cancellation interrupted
    // the command or sampling loop.
    session.with_torrents(|torrents| {
        for (_, handle) in torrents {
            let stats = handle.stats();
            if handle.is_paused() || stats.finished {
                let _ = tx.send(Event::PauseConfirmed {
                    progress_bytes: stats.progress_bytes,
                    total_bytes: stats.total_bytes,
                    complete: stats.finished,
                });
            }
        }
    });
    result
}

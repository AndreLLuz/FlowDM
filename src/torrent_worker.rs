#[derive(Default)]
struct WorkerLimits {
    session: Weak<Session>,
    wanted: Option<(u32, u32)>,
}
impl WorkerLimits {
    fn set(&mut self, down: u32, up: u32) {
        self.wanted = Some((down, up));
        if let Some(session) = self.session.upgrade() {
            apply_session_limits(&session, down, up);
        }
    }
    fn attach(&mut self, session: &Arc<Session>) {
        self.session = Arc::downgrade(session);
        if let Some((down, up)) = self.wanted {
            apply_session_limits(session, down, up);
        }
    }
}
pub struct Worker {
    limits: Arc<Mutex<WorkerLimits>>,
    pub events: mpsc::Receiver<Event>,
    commands: channel::UnboundedSender<Command>,
    cancel: watch::Sender<bool>,
    join: Option<thread::JoinHandle<()>>,
}
impl Worker {
    pub fn prepare(source: String, destination: PathBuf, peers: u32) -> Result<Self> {
        Self::prepare_internal(source, destination, peers, false, false)
    }
    /// Resolves the final child directory from metainfo before any files are written.
    pub fn prepare_auto_named(source: String, download_root: PathBuf, peers: u32) -> Result<Self> {
        Self::prepare_internal(source, download_root, peers, false, true)
    }
    pub fn resume_saved(source: String, destination: PathBuf, peers: u32) -> Result<Self> {
        Self::prepare_internal(source, destination, peers, true, false)
    }
    fn prepare_internal(
        source: String,
        destination: PathBuf,
        peers: u32,
        resume: bool,
        auto_named: bool,
    ) -> Result<Self> {
        let peers = if valid_peer_limit(peers) {
            peers
        } else {
            DEFAULT_PEER_LIMIT
        };
        let _info_hash = torrent_info_hash(&source)?;
        if resume {
            validate_resume_destination(&destination, &source)?;
        } else if auto_named {
            if !destination.is_absolute() || !destination.is_dir() {
                bail!("Destino inválido: a pasta base não existe ou não é absoluta.");
            }
        } else {
            validate_destination(&destination)?;
        }
        let (tx, events) = mpsc::channel();
        let (commands, rx) = channel::unbounded_channel();
        let (cancel, stop) = watch::channel(false);
        let limits = Arc::new(Mutex::new(WorkerLimits::default()));
        let worker_limits = limits.clone();
        let join = thread::spawn(move || {
            let result = (|| -> Result<()> {
                let rt = tokio::runtime::Builder::new_multi_thread()
                    .worker_threads(2)
                    .enable_all()
                    .build()?;
                rt.block_on(run(
                    source,
                    destination,
                    peers,
                    rx,
                    stop,
                    &tx,
                    resume,
                    auto_named,
                    &METADATA_SEARCHES,
                    &worker_limits,
                ))
            })();
            if let Err(e) = result {
                let _ = tx.send(Event::Error(format!("{e:#}")));
            }
            let _ = tx.send(Event::Stopped);
        });
        Ok(Self {
            limits,
            events,
            commands,
            cancel,
            join: Some(join),
        })
    }
    pub fn send(&self, c: Command) {
        match &c {
            Command::Start { down, up, .. } | Command::Limits { down, up } => {
                self.limits.lock().unwrap().set(*down, *up);
            }
            _ => {}
        }
        // Limit changes are synchronous, including while add_torrent is awaiting initialization.
        if !matches!(c, Command::Limits { .. }) {
            let _ = self.commands.send(c);
        }
    }
    pub fn stop(&self) {
        let _ = self.cancel.send(true);
    }
    pub fn join(&mut self) {
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        self.stop();
        self.join();
    }
}

//! Native BitTorrent adapter. No HTTP control server or automatic Windows integration.
use anyhow::{bail, Context, Result};
use librqbit::{
    limits::LimitsConfig, AddTorrent, AddTorrentOptions, AddTorrentResponse, DhtSessionConfig,
    Session, SessionOptions, TorrentStatsState,
};
use std::{
    num::NonZeroU32,
    path::{Path, PathBuf},
    sync::{mpsc, Arc, Mutex, Weak},
    thread,
    time::Duration,
};
use tokio::sync::{mpsc as channel, watch, Semaphore};

/// Metadata preparation has its own budget, independent of transfer slots.
const MAX_METADATA_SEARCHES: usize = 2;
static METADATA_SEARCHES: Semaphore = Semaphore::const_new(MAX_METADATA_SEARCHES);

/// librqbit 9.1 uses a fixed 128-connection semaphore for each magnet lookup.
const METADATA_PEERS_PER_SEARCH: usize = 128;
pub const GLOBAL_PEER_LIMIT: usize = 1024;
const TRANSFER_PEER_BUDGET: usize =
    GLOBAL_PEER_LIMIT - MAX_METADATA_SEARCHES * METADATA_PEERS_PER_SEARCH;
static TRANSFER_PEERS: Semaphore = Semaphore::const_new(TRANSFER_PEER_BUDGET);

fn transfer_peer_share(requested: u32, concurrency: u8) -> u32 {
    requested.min((TRANSFER_PEER_BUDGET / usize::from(concurrency.clamp(1, 16))) as u32)
}

/// Default maximum connected peers per torrent (unchanged from earlier versions).
pub const DEFAULT_PEER_LIMIT: u32 = 40;
/// Accepted range for the per-torrent peer limit.
pub const MAX_PEER_LIMIT: u32 = 500;
pub fn valid_peer_limit(peers: u32) -> bool {
    (1..=MAX_PEER_LIMIT).contains(&peers)
}
/// Effective torrent download cap in bytes/s (0 = unlimited): the lower of
/// the per-task limit and this task's equal share of the global limiter,
/// mirroring how HTTP tasks share the global cap.
pub fn effective_down_bps(own_bps: u32, global_bps: Option<u64>, active: u64) -> u32 {
    let active = active.max(1);
    let share = global_bps.filter(|&g| g > 0).map(|g| g / active);
    match (own_bps, share) {
        (0, None) => 0,
        (0, Some(share)) => u32::try_from(share).unwrap_or(u32::MAX),
        (own, None) => own,
        (own, Some(share)) => own.min(u32::try_from(share).unwrap_or(u32::MAX)),
    }
}
/// Whether a session rate limit must be (re)applied. librqbit's
/// `set_download_bps`/`set_upload_bps` replace the governor limiter with a
/// fresh, full token bucket, so re-applying the same value on every UI tick
/// (poll_real runs every 50 ms) grants a new burst each time and multiplies
/// the effective rate far above the cap. Only touch the limiter on change.
fn limit_changed(current: Option<NonZeroU32>, wanted_bps: u32) -> bool {
    current.map(|v| v.get()).unwrap_or(0) != wanted_bps
}
fn apply_session_limits(session: &Session, down: u32, up: u32) {
    if limit_changed(session.ratelimits.get_download_bps(), down) {
        session.ratelimits.set_download_bps(NonZeroU32::new(down));
    }
    if limit_changed(session.ratelimits.get_upload_bps(), up) {
        session.ratelimits.set_upload_bps(NonZeroU32::new(up));
    }
}
/// Name announced to trackers and peers. Deliberately without the
/// program version, to avoid fingerprinting the exact build.
pub(crate) const CLIENT_NAME: &str = "FlowDM";

/// Remove peer-address hints (`x.pe`) from a magnet link. They embed a
/// specific peer IP:port, go stale quickly and would otherwise be kept
/// in the local task index for as long as the task exists. All other
/// parameters (infohash, trackers, name, web seeds) are preserved, so
/// private trackers keep working.
pub(crate) fn sanitize_magnet_source(source: &str) -> String {
    if !is_magnet_source(source) {
        return source.to_owned();
    }
    let Some((head, query)) = source.split_once('?') else {
        return source.to_owned();
    };
    let kept: Vec<&str> = query
        .split('&')
        .filter(|param| {
            let key = param.split('=').next().unwrap_or("");
            !key.eq_ignore_ascii_case("x.pe")
        })
        .collect();
    format!("{head}?{}", kept.join("&"))
}

pub fn is_magnet_source(source: &str) -> bool {
    source
        .get(..7)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("magnet:"))
}
fn normalized_magnet_source(source: &str) -> String {
    if is_magnet_source(source) {
        format!("magnet:{}", &source[7..])
    } else {
        source.to_owned()
    }
}
pub fn is_torrent_source(source: &str) -> bool {
    is_magnet_source(source)
        || (Path::new(source).is_absolute()
            && Path::new(source)
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("torrent")))
}

/// Validate a source and return its v1 infohash in lowercase hexadecimal form.
pub fn torrent_info_hash(source: &str) -> Result<String> {
    if source.len() > 8192 || source.chars().any(char::is_control) {
        bail!("Origem inválida: o link ou caminho contém caracteres inválidos ou excede o limite.");
    }
    if is_magnet_source(source) {
        let normalized = normalized_magnet_source(source);
        let magnet = librqbit::Magnet::parse(&normalized)
            .context("Magnet inválido: confira o formato do link e o infohash.")?;
        return magnet.as_id20().map(|hash| hash.as_string()).ok_or_else(|| {
            if normalized.to_ascii_lowercase().contains("urn:btmh:") {
                anyhow::anyhow!("Magnet BitTorrent v2 ainda não é compatível nesta versão; use um link v1 ou híbrido.")
            } else {
                anyhow::anyhow!("Magnet inválido: é necessário um infohash BitTorrent v1.")
            }
        });
    }
    let path = Path::new(source);
    if !path.is_absolute() {
        bail!("Origem inválida: o caminho do arquivo .torrent precisa ser absoluto.");
    }
    if path
        .extension()
        .is_none_or(|ext| !ext.eq_ignore_ascii_case("torrent"))
    {
        bail!("Origem inválida: selecione um arquivo com extensão .torrent.");
    }
    let metadata = std::fs::metadata(path).map_err(|error| {
        anyhow::anyhow!("Arquivo torrent inválido: não foi possível abrir a origem ({error}).")
    })?;
    if !metadata.is_file() {
        bail!("Arquivo torrent inválido: a origem não é um arquivo.");
    }
    const MAX: u64 = 16 * 1024 * 1024;
    if metadata.len() > MAX {
        bail!("Metadados inválidos: o arquivo .torrent excede o limite de 16 MiB.");
    }
    let bytes = read_torrent_bounded(path)?;
    if bytes.is_empty() {
        bail!("Metadados inválidos: o arquivo .torrent está vazio.");
    }
    let parsed = librqbit::torrent_from_bytes(&bytes)
        .context("Metadados inválidos: o arquivo .torrent está malformado ou incompleto.")?;
    Ok(parsed.info_hash.as_string())
}
pub fn is_valid_info_hash(hash: &str) -> bool {
    hash.len() == 40 && hash.bytes().all(|b| b.is_ascii_hexdigit())
}
/// Resolve a task's v1 infohash using the persisted hash first, falling back to its source.
pub fn resolve_info_hash(source: &str, cached_hash: Option<&str>) -> Option<String> {
    cached_hash
        .filter(|hash| is_valid_info_hash(hash))
        .map(|hash| hash.to_ascii_lowercase())
        .or_else(|| torrent_info_hash(source).ok())
}
pub fn has_duplicate_info_hash(
    candidate_hash: &str,
    existing_hashes: impl IntoIterator<Item = String>,
) -> bool {
    !candidate_hash.is_empty()
        && existing_hashes
            .into_iter()
            .any(|existing| !existing.is_empty() && existing.eq_ignore_ascii_case(candidate_hash))
}
#[derive(Debug, Clone)]
pub struct FileEntry {
    pub name: String,
    pub length: u64,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeerDetails {
    pub address: std::net::SocketAddr,
    pub client: Option<String>,
    pub connection: Option<String>,
    pub state: String,
    pub downloaded: u64,
    pub uploaded: u64,
    pub checked_pieces: u32,
}
#[derive(Debug, Clone)]
pub struct LiveTransfer {
    pub sampled_at: std::time::Instant,
    pub download_bps: u64,
    pub upload_bps: u64,
    pub seeds: u64,
    pub peers: u64,
    pub connected_peers: Vec<PeerDetails>,
}
fn tracker_addresses(metainfo: &[u8]) -> Vec<String> {
    let Ok(parsed) = librqbit::torrent_from_bytes(metainfo) else {
        return Vec::new();
    };
    let mut urls = parsed
        .iter_announce()
        .filter_map(|raw| std::str::from_utf8(raw.as_ref()).ok())
        .filter_map(|raw| url::Url::parse(raw).ok())
        .map(|url| url.to_string())
        .collect::<Vec<_>>();
    urls.sort();
    urls.dedup();
    urls
}
pub enum Event {
    Prepared(Vec<FileEntry>),
    Name(String),
    Trackers(Vec<String>),
    Status(String),
    PauseConfirmed {
        progress_bytes: u64,
        total_bytes: u64,
        complete: bool,
    },
    Stats {
        text: String,
        paused: bool,
        complete: bool,
        progress_bytes: u64,
        total_bytes: u64,
        uploaded_bytes: u64,
        file_progress: Vec<u64>,
        live: Option<LiveTransfer>,
    },
    Error(String),
    Destination(PathBuf),
    PauseBeforeStart,
    Stopped,
}
pub enum Command {
    Start {
        files: Vec<usize>,
        down: u32,
        up: u32,
        /// Configured maximum simultaneous downloads at dispatch time.
        concurrency: u8,
    },
    Pause,
    ResumeSelected(Vec<usize>),
    Limits {
        down: u32,
        up: u32,
    },
}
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
fn read_torrent_bounded(path: &Path) -> Result<Vec<u8>> {
    use std::io::Read;
    const MAX: u64 = 16 * 1024 * 1024;
    let file = std::fs::File::open(path)?;
    if !file.metadata()?.is_file() {
        bail!("Expected a regular torrent file.");
    }
    let mut bytes = Vec::new();
    file.take(MAX + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX {
        bail!("Metadados inválidos: o arquivo .torrent excede o limite de 16 MiB.");
    }
    if bytes.is_empty() {
        bail!("Metadados inválidos: o arquivo .torrent está vazio.");
    }
    Ok(bytes)
}
const MARKER: &str = ".fluxodm-torrent-v009";
fn marker_content(source: &str) -> Result<String> {
    // Bind the marker to the source AND the actual bytes of a local .torrent file.
    let mut digest = ring::digest::Context::new(&ring::digest::SHA256);
    digest.update(source.as_bytes());
    if !is_magnet_source(source) {
        digest.update(&read_torrent_bounded(Path::new(source))?);
    }
    let hash = digest.finish();
    let hex: String = hash.as_ref().iter().map(|b| format!("{b:02x}")).collect();
    Ok(format!("FLUXODM-TORRENT-009\n{hex}\n"))
}
fn reject_reparse(path: &Path) -> Result<()> {
    let meta = std::fs::symlink_metadata(path)?;
    if meta.file_type().is_symlink() {
        bail!("Link simbolico nao permitido em torrent recuperado");
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            bail!("Reparse point nao permitido");
        }
    }
    Ok(())
}
fn check_existing_tree(path: &Path) -> Result<()> {
    let mut stack = vec![path.to_path_buf()];
    let mut count = 0usize;
    while let Some(dir) = stack.pop() {
        reject_reparse(&dir)?;
        for entry in std::fs::read_dir(&dir)? {
            let entry = entry?;
            let candidate = entry.path();
            reject_reparse(&candidate)?;
            if entry.file_type()?.is_dir() {
                stack.push(candidate);
            }
            count += 1;
            if count > 20_000 {
                bail!("Pasta de retomada possui arquivos demais");
            }
        }
    }
    Ok(())
}
pub(crate) fn write_resume_marker(dest: &Path, source: &str) -> Result<()> {
    use std::io::Write;
    let path = dest.join(MARKER);
    let mut f = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)?;
    f.write_all(marker_content(source)?.as_bytes())?;
    f.sync_all()?;
    Ok(())
}
pub fn validate_resume_destination(path: &Path, source: &str) -> Result<()> {
    if !path.is_absolute() || !path.is_dir() || path.file_name().is_none() {
        bail!("Destino de retomada invalido")
    }
    let meta = std::fs::symlink_metadata(path)?;
    if meta.file_type().is_symlink() {
        bail!("Destino de retomada nao pode ser um link")
    }
    check_existing_tree(path)?;
    let marker = path.join(MARKER);
    if std::fs::metadata(&marker)?.len() > 128 {
        bail!("Marcador de retomada invalido")
    }
    if std::fs::read_to_string(marker)? != marker_content(source)? {
        bail!("Marcador de retomada nao corresponde a origem")
    }
    Ok(())
}
pub fn validate_destination(path: &Path) -> Result<()> {
    if !path.is_absolute() || path.file_name().is_none() || !path.parent().is_some_and(Path::is_dir)
    {
        if !path.is_absolute() {
            bail!("Destino inválido: informe um caminho absoluto.");
        }
        if path.file_name().is_none() {
            bail!("Destino inválido: informe o nome da nova pasta de destino.");
        }
        bail!("Destino inválido: a pasta-pai não existe ou não é uma pasta.");
    }
    if path.exists() {
        bail!("Destino já existente: escolha uma nova pasta para evitar sobrescritas.");
    }
    Ok(())
}

/// Picks a safe per-torrent directory name, adding a numeric suffix only on collision.
pub fn torrent_destination_for_name(root: &Path, name: &str) -> Result<PathBuf> {
    if !root.is_absolute() || !root.is_dir() {
        bail!("Destino inválido: a pasta base não existe.");
    }
    let mut component = name
        .trim()
        .trim_end_matches(['.', ' '])
        .chars()
        .map(|c| {
            if c.is_control() || "<>:\"/\\|?*".contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect::<String>();
    if component.is_empty() || component == "." || component == ".." {
        component = "Torrent".to_owned();
    }
    if component.encode_utf16().count() > 180 {
        component = component.chars().take(180).collect::<String>();
        component = component.trim_end_matches(['.', ' ']).to_owned();
    }
    if validate_component(&component).is_err() {
        component = "Torrent".to_owned();
    }
    let first = root.join(&component);
    if !first.exists() {
        return Ok(first);
    }
    for suffix in 2u32..=10_000 {
        let candidate = root.join(format!("{component} ({suffix})"));
        if !candidate.exists() {
            return Ok(candidate);
        }
    }
    bail!("Não foi possível encontrar um nome de pasta livre para o torrent.")
}
pub(crate) fn validate_component(s: &str) -> Result<()> {
    let stem = s
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.as_bytes()[3].is_ascii_digit())
        || matches!(
            stem.as_str(),
            "COM¹" | "COM²" | "COM³" | "LPT¹" | "LPT²" | "LPT³" | "CONIN$" | "CONOUT$"
        );
    if s.starts_with(' ')
        || s.encode_utf16().count() > 255
        || s.is_empty()
        || s == "."
        || s == ".."
        || s.ends_with(['.', ' '])
        || s.chars()
            .any(|c| c.is_control() || "<>:\"/\\|?*".contains(c))
        || reserved
    {
        bail!("Nome de arquivo incompatível com Windows: {s:?}");
    }
    Ok(())
}
fn validate_path(
    components: &[String],
    names: &mut std::collections::HashSet<String>,
    directories: &mut std::collections::HashSet<String>,
) -> Result<()> {
    if components.is_empty() {
        bail!("Caminho vazio.");
    }
    for component in components {
        validate_component(component)?;
    }
    let mut prefix = String::new();
    for (index, component) in components.iter().enumerate() {
        if index > 0 {
            prefix.push('/');
        }
        prefix.push_str(&component.to_lowercase());
        if index + 1 < components.len() {
            if names.contains(&prefix) {
                bail!("Conflito entre arquivo e pasta.");
            }
            directories.insert(prefix.clone());
        }
    }
    if directories.contains(&prefix) || !names.insert(prefix) {
        bail!("Caminhos conflitantes no torrent.");
    }
    Ok(())
}
#[cfg(test)]
#[test]
fn torrent_destination_uses_name_and_suffix_only_for_collision() {
    let root = std::env::temp_dir().join(format!(
        "flowdm-item08-name-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&root).unwrap();
    assert_eq!(
        torrent_destination_for_name(&root, "Sintel").unwrap(),
        root.join("Sintel")
    );
    std::fs::create_dir(root.join("Sintel")).unwrap();
    assert_eq!(
        torrent_destination_for_name(&root, "Sintel").unwrap(),
        root.join("Sintel (2)")
    );
    std::fs::create_dir(root.join("Sintel (2)")).unwrap();
    assert_eq!(
        torrent_destination_for_name(&root, "Sintel").unwrap(),
        root.join("Sintel (3)")
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn torrent_destination_sanitizes_windows_path_characters() {
    let root = std::env::temp_dir().join(format!(
        "flowdm-item08-sanitize-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&root).unwrap();
    let destination = torrent_destination_for_name(&root, "Sintel: movie").unwrap();
    assert_eq!(destination.file_name().unwrap(), "Sintel_ movie");
    assert_eq!(destination.parent(), Some(root.as_path()));
    std::fs::remove_dir_all(root).unwrap();
}

#[cfg(test)]
#[test]
fn rejects_path_conflicts_in_both_orders() {
    for paths in [
        vec![vec!["A"], vec!["a", "b"]],
        vec![vec!["a", "b"], vec!["A"]],
        vec![vec!["a", "B"], vec!["A", "b"]],
    ] {
        let mut names = std::collections::HashSet::new();
        let mut dirs = std::collections::HashSet::new();
        let first = paths[0].iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let second = paths[1].iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(validate_path(&first, &mut names, &mut dirs).is_ok());
        assert!(validate_path(&second, &mut names, &mut dirs).is_err());
    }
}
/// How long without any connected peer before the status says so.
const NO_PEERS_AFTER: Duration = Duration::from_secs(30);
/// How long with peers but zero progress before the status says so.
const NO_PROGRESS_AFTER: Duration = Duration::from_secs(180);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stall {
    Normal,
    NoPeers,
    NoProgress,
}

/// Watches peer count and verified progress so a stalled torrent is
/// distinguishable from a healthy transfer. The engine keeps retrying
/// trackers/DHT on its own; this only drives the status text.
#[derive(Debug, Default)]
struct StallTracker {
    no_peers_since: Option<Duration>,
    last_progress: u64,
    last_progress_at: Option<Duration>,
}

impl StallTracker {
    fn observe(&mut self, now: Duration, peers: u64, progress_bytes: u64) -> Stall {
        if peers == 0 {
            let since = *self.no_peers_since.get_or_insert(now);
            self.last_progress = progress_bytes;
            self.last_progress_at = Some(now);
            if now.saturating_sub(since) >= NO_PEERS_AFTER {
                return Stall::NoPeers;
            }
            return Stall::Normal;
        }
        self.no_peers_since = None;
        if progress_bytes > self.last_progress || self.last_progress_at.is_none() {
            self.last_progress = progress_bytes;
            self.last_progress_at = Some(now);
            return Stall::Normal;
        }
        match self.last_progress_at {
            Some(at) if now.saturating_sub(at) >= NO_PROGRESS_AFTER => Stall::NoProgress,
            _ => Stall::Normal,
        }
    }
}

/// Friendly, actionable message for a fatal engine error.
fn engine_error_message(detail: Option<&str>) -> String {
    match detail {
        Some(detail) if !detail.trim().is_empty() => format!(
            "O torrent parou por um erro do motor: {detail}. Confira a conexão e o destino e use Continuar para tentar de novo."
        ),
        _ => "O torrent parou por um erro do motor. Confira a conexão e o destino e use Continuar para tentar de novo."
            .to_owned(),
    }
}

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
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aggregate_peer_budget_accounts_for_metadata_and_transfer_reservations() {
        assert_eq!(
            MAX_METADATA_SEARCHES * METADATA_PEERS_PER_SEARCH + TRANSFER_PEER_BUDGET,
            GLOBAL_PEER_LIMIT
        );
        assert_eq!(transfer_peer_share(500, 1), 500);
        assert_eq!(transfer_peer_share(500, 3), 256);
        assert_eq!(transfer_peer_share(40, 3), 40);
        assert_eq!(transfer_peer_share(1, 16), 1);
        assert_eq!(transfer_peer_share(500, 16), 48);
        for concurrency in 1..=16 {
            assert!(
                transfer_peer_share(500, concurrency) as usize * usize::from(concurrency)
                    <= TRANSFER_PEER_BUDGET
            );
        }
        let budget = Semaphore::new(TRANSFER_PEER_BUDGET);
        let cap = transfer_peer_share(500, 3);
        let first = budget.try_acquire_many(cap).unwrap();
        let second = budget.try_acquire_many(cap).unwrap();
        let third = budget.try_acquire_many(cap).unwrap();
        assert!(budget.try_acquire_many(1).is_err());
        // Pause releases only the corresponding reservation; resume needs it back.
        drop(second);
        assert_eq!(budget.available_permits(), cap as usize);
        let resumed = budget.try_acquire_many(cap).unwrap();
        assert_eq!(budget.available_permits(), 0);
        // A change in configured concurrency cannot overcommit an existing session.
        assert!(budget
            .try_acquire_many(transfer_peer_share(500, 16))
            .is_err());
        drop((first, third, resumed));
        assert_eq!(budget.available_permits(), TRANSFER_PEER_BUDGET);
    }

    #[test]
    fn session_caps_rebalance_before_start_resume_and_after_pause() {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(async {
            let root = scratch("global-start-caps");
            let make_session = |path| {
                Session::new_with_opts(
                    path,
                    SessionOptions {
                        dht: None,
                        listen: None,
                        disable_local_service_discovery: true,
                        ..Default::default()
                    },
                )
            };
            let first = make_session(root.join("first")).await.unwrap();
            let second = make_session(root.join("second")).await.unwrap();
            let mut a = WorkerLimits::default();
            let mut b = WorkerLimits::default();
            let global = Some(1024 * 1024);
            let cap = |session: &Session| session.ratelimits.get_download_bps().unwrap().get();
            a.set(effective_down_bps(0, global, 1), 0);
            a.attach(&first);
            assert_eq!(cap(&first), 1024 * 1024);
            // Shrink the existing session before attaching the new one.
            a.set(effective_down_bps(0, global, 2), 0);
            b.set(effective_down_bps(0, global, 2), 0);
            b.attach(&second);
            assert_eq!(cap(&first) + cap(&second), 1024 * 1024);
            // Only after pause confirmation may the remaining session grow.
            a.set(effective_down_bps(0, global, 1), 0);
            assert_eq!(cap(&first), 1024 * 1024);
            // Resume must shrink the existing session and set the resumed cap first.
            a.set(effective_down_bps(0, global, 2), 0);
            b.set(effective_down_bps(128 * 1024, global, 2), 0);
            assert_eq!(cap(&first) + cap(&second), 640 * 1024);
            first.stop().await;
            second.stop().await;
        });
    }

    #[test]
    fn metadata_search_limit_waits_releases_and_cancels() {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(async {
            let gate = Semaphore::new(MAX_METADATA_SEARCHES);
            assert_eq!(MAX_METADATA_SEARCHES, 2);
            let first = gate.acquire().await.unwrap();
            let second = gate.acquire().await.unwrap();
            assert_eq!(gate.available_permits(), 0);
            let root = scratch("metadata-budget");
            let path = root.join("fixture.torrent");
            std::fs::write(&path, valid_torrent_bytes()).unwrap();
            let source = path.to_string_lossy().into_owned();
            let (_commands, rx) = channel::unbounded_channel();
            let (cancel, stop) = watch::channel(false);
            let (tx, events) = mpsc::channel();
            let limits = Mutex::new(WorkerLimits::default());
            let work = run(source.clone(), root.join("dest"), DEFAULT_PEER_LIMIT,
                rx, stop, &tx, false, false, &gate, &limits);
            tokio::pin!(work);
            // Poll once with both slots occupied: no session or metadata search may start.
            std::future::poll_fn(|cx| {
                use std::future::Future;
                assert!(work.as_mut().poll(cx).is_pending());
                std::task::Poll::Ready(())
            }).await;
            assert!(matches!(events.try_recv(), Ok(Event::Status(text)) if text == "Aguardando vaga para buscar metadados"));
            assert!(events.try_recv().is_err());
            cancel.send(true).unwrap();
            work.await.unwrap();
            assert_eq!(gate.available_permits(), 0);

            let (_commands, rx) = channel::unbounded_channel();
            let (cancel, stop) = watch::channel(false);
            let (tx, events) = mpsc::channel();
            let limits = Mutex::new(WorkerLimits::default());
            let work = run(source, root.join("dest"), DEFAULT_PEER_LIMIT,
                rx, stop, &tx, false, false, &gate, &limits);
            tokio::pin!(work);
            std::future::poll_fn(|cx| {
                use std::future::Future;
                assert!(work.as_mut().poll(cx).is_pending());
                std::task::Poll::Ready(())
            }).await;
            assert!(matches!(events.try_recv(), Ok(Event::Status(text)) if text == "Aguardando vaga para buscar metadados"));
            drop(first);
            // Drive the real worker to Prepared, leaving it waiting for Start.
            tokio::time::timeout(Duration::from_secs(10), async {
                loop {
                    tokio::select! {
                        result = &mut work => panic!("worker ended before selection: {result:?}"),
                        _ = tokio::time::sleep(Duration::from_millis(10)) => {}
                    }
                    if events.try_iter().any(|event| matches!(event, Event::Prepared(_))) {
                        break;
                    }
                }
            }).await.unwrap();
            assert_eq!(gate.available_permits(), 1, "selection must not hold a search slot");
            cancel.send(true).unwrap();
            work.await.unwrap();
            drop(second);
            assert_eq!(gate.available_permits(), MAX_METADATA_SEARCHES);
            std::fs::remove_dir_all(root).unwrap();
        });
    }

    #[test]
    fn rejects_windows_escape_and_device_names() {
        for s in [
            "..",
            ".",
            "a/b",
            "a\\b",
            "C:evil",
            "NUL",
            "COM1.txt",
            " COM1.txt",
            "trailing.",
            "x ",
            "",
        ] {
            assert!(validate_component(s).is_err(), "{s}");
        }
        assert!(validate_component("vídeo 01.mkv").is_ok());
    }

    #[test]
    fn stall_tracker_flags_no_peers_then_recovers() {
        let mut t = StallTracker::default();
        assert_eq!(t.observe(Duration::from_secs(0), 0, 0), Stall::Normal);
        assert_eq!(t.observe(Duration::from_secs(29), 0, 0), Stall::Normal);
        assert_eq!(t.observe(Duration::from_secs(30), 0, 0), Stall::NoPeers);
        // A peer appears: back to normal, progress clock starts.
        assert_eq!(t.observe(Duration::from_secs(40), 3, 100), Stall::Normal);
        assert_eq!(t.observe(Duration::from_secs(100), 3, 100), Stall::Normal);
        assert_eq!(
            t.observe(Duration::from_secs(220), 3, 100),
            Stall::NoProgress
        );
        // Progress resumes: normal again.
        assert_eq!(t.observe(Duration::from_secs(230), 3, 200), Stall::Normal);
    }

    #[test]
    fn engine_error_message_is_actionable() {
        let with = engine_error_message(Some("disk full"));
        assert!(with.contains("disk full") && with.contains("Continuar"));
        let without = engine_error_message(None);
        assert!(without.contains("Continuar"));
        assert_eq!(engine_error_message(Some("  ")), without);
    }

    #[test]
    fn magnet_peer_hints_are_stripped_before_storage() {
        let magnet = "magnet:?xt=urn:btih:5b1e0d988fc7a0c9e99bd852071681a59974b39f&dn=ubuntu&x.pe=203.0.113.7:6881&tr=https%3A%2F%2Ftracker.example%2Fannounce%3Fpasskey%3Dsecret&X.PE=%5B2001%3Adb8%3A%3A1%5D%3A6881";
        let clean = sanitize_magnet_source(magnet);
        assert!(!clean.to_ascii_lowercase().contains("x.pe"), "{clean}");
        assert!(!clean.contains("203.0.113.7"), "{clean}");
        // Infohash, name and tracker (including a private passkey) stay,
        // so the task still resumes against the same swarm.
        assert!(clean.contains("xt=urn:btih:5b1e"), "{clean}");
        assert!(clean.contains("dn=ubuntu"), "{clean}");
        assert!(clean.contains("passkey%3Dsecret"), "{clean}");
        // Non-magnet sources and magnets without hints are untouched.
        assert_eq!(
            sanitize_magnet_source(r"C:\Downloads\a.torrent"),
            r"C:\Downloads\a.torrent"
        );
        let plain = "magnet:?xt=urn:btih:5b1e0d988fc7a0c9e99bd852071681a59974b39f";
        assert_eq!(sanitize_magnet_source(plain), plain);
    }

    #[test]
    fn announced_client_name_has_no_version() {
        assert_eq!(CLIENT_NAME, "FlowDM");
        assert!(!CLIENT_NAME.contains('/'));
        assert!(!CLIENT_NAME.chars().any(|c| c.is_ascii_digit()));
    }

    #[test]
    fn effective_down_limit_combines_task_and_global_share() {
        // No limits: unlimited.
        assert_eq!(effective_down_bps(0, None, 1), 0);
        // Per-task only.
        assert_eq!(effective_down_bps(100_000, None, 3), 100_000);
        // Global only: equal share among active transfers.
        assert_eq!(effective_down_bps(0, Some(512 * 1024), 1), 512 * 1024);
        assert_eq!(effective_down_bps(0, Some(512 * 1024), 2), 256 * 1024);
        // Both: the lower wins, in either direction.
        assert_eq!(effective_down_bps(100_000, Some(512 * 1024), 1), 100_000);
        assert_eq!(effective_down_bps(100_000, Some(512 * 1024), 8), 65_536);
        // Zero active never divides by zero; zero global means disabled.
        assert_eq!(effective_down_bps(0, Some(1024), 0), 1024);
        assert_eq!(effective_down_bps(0, Some(0), 1), 0);
        assert!(valid_peer_limit(1) && valid_peer_limit(DEFAULT_PEER_LIMIT));
        assert!(!valid_peer_limit(0) && !valid_peer_limit(MAX_PEER_LIMIT + 1));
    }
    #[test]
    fn session_limit_reapplied_only_on_change() {
        // Re-applying the same cap must be a no-op: librqbit replaces the
        // governor limiter with a full token bucket on every set, and the
        // UI re-syncs limits on every 50 ms tick.
        assert!(!limit_changed(NonZeroU32::new(512 * 1024), 512 * 1024));
        assert!(!limit_changed(None, 0));
        assert!(limit_changed(None, 512 * 1024));
        assert!(limit_changed(NonZeroU32::new(512 * 1024), 0));
        assert!(limit_changed(NonZeroU32::new(512 * 1024), 256 * 1024));
    }
    #[test]
    fn rejects_oversized_metadata_and_components() {
        let root = std::env::temp_dir().join(
            format!(
                "fluxodm-security-{}-{:?}",
                std::process::id(),
                std::thread::current().id()
            )
            .replace(['(', ')', ' '], ""),
        );
        std::fs::create_dir(&root).unwrap();
        let path = root.join("test.torrent");
        let file = std::fs::File::create(&path).unwrap();
        file.set_len(16 * 1024 * 1024 + 1).unwrap();
        drop(file);
        assert!(read_torrent_bounded(&path).is_err());
        std::fs::write(&path, []).unwrap();
        assert!(read_torrent_bounded(&path).is_err());
        std::fs::write(&path, b"test").unwrap();
        assert_eq!(read_torrent_bounded(&path).unwrap(), b"test");
        std::fs::remove_file(&path).unwrap();
        std::fs::remove_dir(&root).unwrap();
        assert!(validate_component(&"a".repeat(256)).is_err());
        assert!(validate_component(&"a".repeat(255)).is_ok());
    }
    fn scratch(name: &str) -> PathBuf {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root =
            std::env::temp_dir().join(format!("flowdm-{name}-{}-{nonce}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        root
    }
    fn valid_torrent_bytes() -> &'static [u8] {
        b"d4:infod6:lengthi1e4:name4:test12:piece lengthi1e6:pieces20:01234567890123456789ee"
    }
    #[test]
    fn tracker_addresses_are_read_from_metainfo_without_network() {
        let tracker = "http://127.0.0.1:1234/announce";
        let mut bytes = format!(
            "d8:announce{}:{}13:announce-listll{}:{}el{}:{}ee",
            tracker.len(),
            tracker,
            tracker.len(),
            tracker,
            tracker.len(),
            tracker
        )
        .into_bytes();
        bytes.extend_from_slice(&valid_torrent_bytes()[1..]);
        assert_eq!(tracker_addresses(&bytes), vec![tracker.to_owned()]);
        assert!(tracker_addresses(valid_torrent_bytes()).is_empty());
        assert!(tracker_addresses(b"invalid").is_empty());
    }
    #[test]
    fn validates_missing_empty_large_and_malformed_torrent_files() {
        let root = scratch("torrent-source-errors");
        let missing = root.join("missing.torrent");
        assert!(torrent_info_hash(&missing.to_string_lossy())
            .unwrap_err()
            .to_string()
            .contains("Arquivo torrent inválido"));
        let path = root.join("candidate.torrent");
        std::fs::write(&path, []).unwrap();
        assert!(torrent_info_hash(&path.to_string_lossy())
            .unwrap_err()
            .to_string()
            .contains("vazio"));
        let large = std::fs::File::create(&path).unwrap();
        large.set_len(16 * 1024 * 1024 + 1).unwrap();
        drop(large);
        assert!(torrent_info_hash(&path.to_string_lossy())
            .unwrap_err()
            .to_string()
            .contains("16 MiB"));
        std::fs::write(&path, b"not a torrent").unwrap();
        assert!(torrent_info_hash(&path.to_string_lossy())
            .unwrap_err()
            .to_string()
            .contains("malformado"));
        assert!(Worker::prepare(
            path.to_string_lossy().into_owned(),
            root.join("out"),
            DEFAULT_PEER_LIMIT
        )
        .is_err());
        assert!(!root.join("out").exists());
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn accepts_v1_hybrid_and_case_insensitive_magnet_prefix_but_rejects_v2_only() {
        let v1_hash = "0123456789abcdef0123456789abcdef01234567";
        let v1 = format!("magnet:?xt=urn:btih:{v1_hash}");
        let upper = format!("MAGNET:?xt=urn:btih:{v1_hash}");
        let hybrid = format!("{v1}&xt=urn:btmh:1220{}", "a".repeat(64));
        assert!(is_magnet_source(&upper));
        assert!(is_torrent_source(&upper));
        assert_eq!(
            torrent_info_hash(&v1).unwrap(),
            torrent_info_hash(&upper).unwrap()
        );
        assert_eq!(torrent_info_hash(&upper).unwrap(), v1_hash);
        assert_eq!(torrent_info_hash(&hybrid).unwrap(), v1_hash);
        let v2 = format!("magnet:?xt=urn:btmh:1220{}", "b".repeat(64));
        let error = torrent_info_hash(&v2).unwrap_err().to_string();
        assert!(error.contains("v2 ainda não é compatível"), "{error}");
    }
    fn base32_encode_hex20(hex: &str) -> String {
        const ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
        let bytes: Vec<u8> = (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
            .collect();
        let mut out = String::with_capacity(32);
        let mut buffer = 0u16;
        let mut bits = 0u8;
        for byte in bytes {
            buffer = (buffer << 8) | byte as u16;
            bits += 8;
            while bits >= 5 {
                bits -= 5;
                out.push(ALPHABET[((buffer >> bits) & 0x1f) as usize] as char);
            }
        }
        if bits > 0 {
            out.push(ALPHABET[((buffer << (5 - bits)) & 0x1f) as usize] as char);
        }
        out
    }
    #[test]
    fn detects_duplicate_between_torrent_file_and_magnet_in_both_directions() {
        let root = scratch("torrent-duplicate-both");
        let path = root.join("same.torrent");
        let other_path = root.join("other.torrent");
        std::fs::write(&path, valid_torrent_bytes()).unwrap();
        let other_bytes =
            b"d4:infod6:lengthi2e4:name4:test12:piece lengthi2e6:pieces20:01234567890123456789ee";
        std::fs::write(&other_path, other_bytes).unwrap();
        let torrent_hash = torrent_info_hash(&path.to_string_lossy()).unwrap();
        let other_hash = torrent_info_hash(&other_path.to_string_lossy()).unwrap();
        assert_ne!(torrent_hash, other_hash);

        let magnets = [
            format!(
                "magnet:?xt=urn:btih:{torrent_hash}&dn=Exemplo&tr=http://127.0.0.1:8080/announce"
            ),
            format!("MAGNET:?xt=urn:btih:{}", torrent_hash.to_ascii_uppercase()),
            format!("magnet:?xt=urn:btih:{}", base32_encode_hex20(&torrent_hash)),
        ];
        for magnet in &magnets {
            let magnet_hash = torrent_info_hash(magnet).unwrap();
            assert_eq!(magnet_hash, torrent_hash, "{magnet}");
            // .torrent cadastrado primeiro, depois magnet
            assert!(
                has_duplicate_info_hash(&magnet_hash, [torrent_hash.clone()]),
                "{magnet}"
            );
            // magnet cadastrado primeiro, depois .torrent
            assert!(
                has_duplicate_info_hash(&torrent_hash, [magnet_hash.clone()]),
                "{magnet}"
            );
            // outro torrent nao e duplicado
            assert!(
                !has_duplicate_info_hash(&other_hash, [magnet_hash]),
                "{magnet}"
            );
        }
        // Fallback e persistencia: mesmo apos remover o arquivo .torrent, o hash salvo detecta o magnet.
        std::fs::remove_file(&path).unwrap();
        assert!(resolve_info_hash(&path.to_string_lossy(), None).is_none());
        let saved_hash = resolve_info_hash(
            &path.to_string_lossy(),
            Some(&torrent_hash.to_ascii_uppercase()),
        )
        .unwrap();
        assert_eq!(saved_hash, torrent_hash);
        let magnet_hash = torrent_info_hash(&magnets[0]).unwrap();
        assert!(has_duplicate_info_hash(&magnet_hash, [saved_hash]));
        // Hash salvo prevalece se o arquivo no mesmo caminho for trocado por outro torrent.
        let replaced =
            resolve_info_hash(&other_path.to_string_lossy(), Some(&torrent_hash)).unwrap();
        assert_eq!(replaced, torrent_hash);
        // Hash em cache invalido cai para a origem.
        assert_eq!(
            resolve_info_hash(&other_path.to_string_lossy(), Some("invalido")).unwrap(),
            other_hash
        );
        assert!(!has_duplicate_info_hash("", ["".to_string()]));
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn destination_errors_name_the_concrete_problem() {
        assert!(validate_destination(Path::new("relative"))
            .unwrap_err()
            .to_string()
            .contains("absoluto"));
        let root = scratch("torrent-destination");
        let missing_parent = root.join("missing").join("new");
        assert!(validate_destination(&missing_parent)
            .unwrap_err()
            .to_string()
            .contains("pasta-pai"));
        assert!(validate_destination(&root)
            .unwrap_err()
            .to_string()
            .contains("existente"));
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn verifies_resume_marker_and_source_integrity() {
        let root = std::env::temp_dir().join(format!("fluxodm-v009-marker-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let metadata = root.join("source.torrent");
        std::fs::write(&metadata, b"first metadata").unwrap();
        let source = metadata.to_string_lossy().into_owned();
        let destination = root.join("output");
        assert!(validate_destination(&destination).is_ok());
        std::fs::create_dir(&destination).unwrap();
        assert!(validate_resume_destination(&destination, &source).is_err());
        write_resume_marker(&destination, &source).unwrap();
        assert!(validate_resume_destination(&destination, &source).is_ok());
        assert!(validate_resume_destination(&destination, "magnet:?xt=urn:btih:dead").is_err());
        std::fs::write(&metadata, b"DIFFERENT metadata").unwrap();
        assert!(validate_resume_destination(&destination, &source).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn refuses_existing_destination() {
        assert!(validate_destination(&std::env::temp_dir()).is_err());
        assert!(validate_destination(Path::new("relative")).is_err());
    }
}

#[cfg(test)]
mod transfer_tests {
    use super::*;

    /// Self-contained loopback seed + tracker for the transfer tests.
    /// Replaces the external fixture executable: each test gets its own
    /// temporary root, seed session and tracker on 127.0.0.1, so the
    /// tests run in the default suite without external setup.
    struct LocalFixture {
        root: PathBuf,
        sources: [String; 2],
        finish: std::sync::Arc<std::sync::atomic::AtomicBool>,
        tracker_thread: Option<std::thread::JoinHandle<()>>,
        runtime: Option<tokio::runtime::Runtime>,
        session: Option<std::sync::Arc<Session>>,
    }
    impl LocalFixture {
        fn new() -> Self {
            use std::io::{Read, Write};
            static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let root = std::env::temp_dir().join(format!(
                "flowdm-fixture-{}-{stamp}-{}",
                std::process::id(),
                COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            ));
            std::fs::create_dir(&root).unwrap();
            let seed = root.join("seed");
            std::fs::create_dir(&seed).unwrap();
            for (name, offset) in [("primeiro.bin", 0), ("segundo.bin", 7)] {
                let bytes: Vec<u8> = (0..1048576).map(|i| ((i + offset) % 251) as u8).collect();
                std::fs::write(seed.join(name), bytes).unwrap();
            }
            let tracker = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            tracker.set_nonblocking(true).unwrap();
            let tracker_url = format!("http://{}/announce", tracker.local_addr().unwrap());
            let runtime = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .build()
                .unwrap();
            let (session, metadata, hash, port) = runtime.block_on(async {
                let torrent = librqbit::create_torrent(
                    &seed,
                    librqbit::CreateTorrentOptions {
                        name: Some("FluxoDM-local"),
                        trackers: vec![tracker_url.clone()],
                        piece_length: Some(32768),
                    },
                    &librqbit::spawn_utils::BlockingSpawner::new(2),
                )
                .await
                .unwrap();
                let metadata = torrent.as_bytes().unwrap();
                let session = Session::new_with_opts(
                    seed.clone(),
                    SessionOptions {
                        dht: None,
                        disable_trackers: true,
                        disable_local_service_discovery: true,
                        listen: Some(librqbit::ListenerOptions {
                            listen_addr: (std::net::Ipv4Addr::LOCALHOST, 0).into(),
                            enable_upnp_port_forwarding: false,
                            ..Default::default()
                        }),
                        ..Default::default()
                    },
                )
                .await
                .unwrap();
                let handle = session
                    .add_torrent(
                        AddTorrent::from_bytes(metadata.clone()),
                        Some(AddTorrentOptions {
                            overwrite: true,
                            output_folder: Some(seed.to_string_lossy().into_owned()),
                            disable_trackers: true,
                            ..Default::default()
                        }),
                    )
                    .await
                    .unwrap()
                    .into_handle()
                    .unwrap();
                handle.wait_until_initialized().await.unwrap();
                let port = session.listen_addr().unwrap().port();
                (session, metadata, torrent.info_hash().as_string(), port)
            });
            let finish = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
            let flag = finish.clone();
            let tracker_thread = std::thread::spawn(move || {
                while !flag.load(std::sync::atomic::Ordering::Relaxed) {
                    let Ok((mut stream, _)) = tracker.accept() else {
                        std::thread::sleep(Duration::from_millis(10));
                        continue;
                    };
                    let _ = stream.set_read_timeout(Some(Duration::from_secs(1)));
                    let mut request = [0; 8192];
                    if stream.read(&mut request).is_err() {
                        continue;
                    }
                    let mut body = b"d8:intervali5e5:peers6:".to_vec();
                    body.extend_from_slice(&[127, 0, 0, 1, (port >> 8) as u8, port as u8]);
                    body.push(b'e');
                    let _ = write!(
                        stream,
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    );
                    let _ = stream.write_all(&body);
                }
            });
            let torrent_path = root.join("fixture.torrent");
            std::fs::write(&torrent_path, metadata).unwrap();
            let sources = [
                torrent_path.to_string_lossy().into_owned(),
                format!("magnet:?xt=urn:btih:{hash}&tr={tracker_url}"),
            ];
            Self {
                root,
                sources,
                finish,
                tracker_thread: Some(tracker_thread),
                runtime: Some(runtime),
                session: Some(session),
            }
        }
        fn finish(mut self) {
            self.finish
                .store(true, std::sync::atomic::Ordering::Relaxed);
            if let Some(thread) = self.tracker_thread.take() {
                thread.join().unwrap();
            }
            if let (Some(runtime), Some(session)) = (self.runtime.take(), self.session.take()) {
                runtime.block_on(session.stop());
                drop(runtime);
            }
            std::fs::remove_dir_all(&self.root).unwrap();
        }
    }
    #[test]
    fn torrent_pause_shutdown_and_partial_resume_from_catalog() {
        use std::io::{Read, Write};
        let root = std::env::temp_dir().join(format!(
            "flowdm-item04-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&root).unwrap();
        let seed = root.join("seed");
        std::fs::create_dir(&seed).unwrap();
        let bytes: Vec<u8> = (0..1048576).map(|i| (i % 251) as u8).collect();
        std::fs::write(seed.join("a.bin"), &bytes).unwrap();
        std::fs::write(seed.join("b.bin"), &bytes).unwrap();
        let tracker = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        tracker.set_nonblocking(true).unwrap();
        let tracker_url = format!("http://{}/announce", tracker.local_addr().unwrap());
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap();
        let (session, metadata, hash, port) = rt.block_on(async {
            let torrent = librqbit::create_torrent(
                &seed,
                librqbit::CreateTorrentOptions {
                    name: Some("item04"),
                    trackers: vec![tracker_url.clone()],
                    piece_length: Some(32768),
                },
                &librqbit::spawn_utils::BlockingSpawner::new(2),
            )
            .await
            .unwrap();
            let metadata = torrent.as_bytes().unwrap();
            let session = Session::new_with_opts(
                seed.clone(),
                SessionOptions {
                    dht: None,
                    disable_trackers: true,
                    disable_local_service_discovery: true,
                    listen: Some(librqbit::ListenerOptions {
                        listen_addr: (std::net::Ipv4Addr::LOCALHOST, 0).into(),
                        enable_upnp_port_forwarding: false,
                        ..Default::default()
                    }),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
            let h = session
                .add_torrent(
                    AddTorrent::from_bytes(metadata.clone()),
                    Some(AddTorrentOptions {
                        overwrite: true,
                        output_folder: Some(seed.to_string_lossy().into_owned()),
                        disable_trackers: true,
                        ..Default::default()
                    }),
                )
                .await
                .unwrap()
                .into_handle()
                .unwrap();
            h.wait_until_initialized().await.unwrap();
            let port = session.listen_addr().unwrap().port();
            (session, metadata, torrent.info_hash().as_string(), port)
        });
        let finish = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let flag = finish.clone();
        let tracker_thread = std::thread::spawn(move || {
            while !flag.load(std::sync::atomic::Ordering::Relaxed) {
                let Ok((mut stream, _)) = tracker.accept() else {
                    std::thread::sleep(Duration::from_millis(10));
                    continue;
                };
                let _ = stream.set_read_timeout(Some(Duration::from_secs(1)));
                let mut request = [0; 8192];
                if stream.read(&mut request).is_err() {
                    continue;
                }
                let mut body = b"d8:intervali5e5:peers6:".to_vec();
                body.extend_from_slice(&[127, 0, 0, 1, (port >> 8) as u8, port as u8]);
                body.push(b'e');
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(&body);
            }
        });
        let path = root.join("fixture.torrent");
        std::fs::write(&path, metadata).unwrap();
        fn wait_event(worker: &Worker, predicate: impl Fn(&Event) -> bool) -> Event {
            let deadline = std::time::Instant::now() + Duration::from_secs(60);
            loop {
                assert!(
                    std::time::Instant::now() < deadline,
                    "torrent event timed out"
                );
                match worker.events.recv_timeout(Duration::from_secs(1)) {
                    Ok(Event::Error(e)) => panic!("torrent worker: {e}"),
                    Ok(event) if predicate(&event) => return event,
                    Ok(Event::Stopped) => panic!("worker stopped prematurely"),
                    _ => {}
                }
            }
        }
        for (index, source) in [
            path.to_string_lossy().into_owned(),
            format!("magnet:?xt=urn:btih:{hash}&tr={tracker_url}"),
        ]
        .into_iter()
        .enumerate()
        {
            let dest = root.join(format!("output-{index}"));
            let mut worker =
                Worker::prepare(source.clone(), dest.clone(), DEFAULT_PEER_LIMIT).unwrap();
            wait_event(
                &worker,
                |e| matches!(e, Event::Prepared(files) if files.len() == 2),
            );
            worker.send(Command::Start {
                files: vec![0],
                down: 128 * 1024,
                up: 0,
                concurrency: 3,
            });
            // Initial integrity checking also reports progress_bytes. Wait for
            // an actual live transfer before testing persistence of downloaded bytes.
            wait_event(
                &worker,
                |e| matches!(e, Event::Stats { progress_bytes, complete: false, live: Some(_), .. } if *progress_bytes > 0),
            );
            worker.send(Command::Pause);
            let paused = wait_event(&worker, |e| {
                matches!(
                    e,
                    Event::PauseConfirmed {
                        complete: false,
                        ..
                    }
                )
            });
            let Event::PauseConfirmed {
                progress_bytes: before,
                ..
            } = paused
            else {
                unreachable!()
            };
            // Switch to the other file once. The already verified bytes of the
            // deselected file must remain on disk and in the per-file counters.
            if index == 0 {
                let previous = std::fs::read(dest.join("a.bin")).unwrap();
                worker.send(Command::ResumeSelected(vec![1]));
                wait_event(
                    &worker,
                    |e| matches!(e, Event::Stats { paused: false, file_progress, .. } if file_progress.len() == 2 && file_progress[0] >= before && file_progress[1] > 0),
                );
                worker.send(Command::Pause);
                wait_event(&worker, |e| matches!(e, Event::PauseConfirmed { .. }));
                assert_eq!(std::fs::read(dest.join("a.bin")).unwrap(), previous);
            }
            worker.send(Command::ResumeSelected(vec![0]));
            wait_event(
                &worker,
                |e| matches!(e, Event::Stats { paused: false, file_progress, .. } if file_progress.len() == 2 && file_progress[0] >= before),
            );
            worker.stop();
            let final_event = wait_event(&worker, |e| matches!(e, Event::PauseConfirmed { .. }));
            let Event::PauseConfirmed {
                progress_bytes,
                total_bytes,
                ..
            } = final_event
            else {
                unreachable!()
            };
            assert!(progress_bytes >= before);
            wait_event(&worker, |e| matches!(e, Event::Stopped));
            worker.join();
            let entry = crate::torrent_registry::Entry {
                id: 1,
                source: source.clone(),
                destination: dest.clone(),
                files: vec![0],
                down: 0,
                up: 0,
                status: "paused".into(),
                progress: progress_bytes,
                total: total_bytes,
                started_at: String::new(),
                last_attempt_at: String::new(),
                last_rate: 0,
                last_remaining: 0,
                info_hash: hash.clone(),
                pause_reason: crate::model::PauseReason::Manual,
                peers: DEFAULT_PEER_LIMIT,
            };
            crate::torrent_registry::save(&root, &[entry.clone()]).unwrap();
            let restored = crate::torrent_registry::read(&root).unwrap().remove(0);
            assert_eq!(restored, entry);
            let mut resumed =
                Worker::resume_saved(restored.source, restored.destination, restored.peers)
                    .unwrap();
            wait_event(&resumed, |e| matches!(e, Event::Prepared(_)));
            resumed.send(Command::Start {
                files: restored.files,
                down: 0,
                up: 0,
                concurrency: 3,
            });
            wait_event(&resumed, |e| {
                matches!(e, Event::Stats { complete: true, .. })
            });
            resumed.stop();
            resumed.join();
            assert_eq!(std::fs::read(dest.join("a.bin")).unwrap(), bytes);
            assert!(
                !dest.join("b.bin").exists() || std::fs::read(dest.join("b.bin")).unwrap() != bytes
            );
            crate::torrent_registry::save(&root, &[]).unwrap();
            assert!(crate::torrent_registry::read(&root).unwrap().is_empty());
            assert_eq!(std::fs::read(dest.join("a.bin")).unwrap(), bytes);
            assert!(dest.join(MARKER).exists());
            std::fs::write(dest.join(MARKER), "invalid").unwrap();
            assert!(Worker::resume_saved(source, dest.clone(), DEFAULT_PEER_LIMIT).is_err());
            assert_eq!(std::fs::read(dest.join("a.bin")).unwrap(), bytes);
        }
        finish.store(true, std::sync::atomic::Ordering::Relaxed);
        tracker_thread.join().unwrap();
        rt.block_on(session.stop());
        drop(rt);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn concurrent_torrent_sessions_resume_exact_pieces() {
        let fixture = LocalFixture::new();
        let root = fixture.root.clone();
        let scratch = root.join("parallel");
        std::fs::create_dir(&scratch).unwrap();
        let sources = fixture.sources.clone();
        let dest = [scratch.join("first"), scratch.join("second")];
        let mut workers = Vec::new();
        for i in 0..2 {
            let worker =
                Worker::prepare(sources[i].clone(), dest[i].clone(), DEFAULT_PEER_LIMIT).unwrap();
            workers.push(worker);
        }
        for worker in &workers {
            let deadline = std::time::Instant::now() + Duration::from_secs(80);
            let mut prepared = false;
            while std::time::Instant::now() < deadline {
                match worker.events.recv_timeout(Duration::from_secs(2)) {
                    Ok(Event::Prepared(files)) => {
                        assert_eq!(files.len(), 2);
                        prepared = true;
                        break;
                    }
                    Ok(Event::Error(e)) => panic!("Metadata failed: {e}"),
                    Ok(Event::Stopped) => panic!("Stopped before start"),
                    _ => {}
                }
            }
            assert!(prepared, "Metadata timeout");
            worker.send(Command::Start {
                files: vec![0, 1],
                down: 128 * 1024,
                up: 256 * 1024,
                concurrency: 3,
            });
        }
        let mut partial = [false; 2];
        let deadline = std::time::Instant::now() + Duration::from_secs(25);
        while std::time::Instant::now() < deadline && !partial.iter().all(|x| *x) {
            for (i, w) in workers.iter().enumerate() {
                while let Ok(event) = w.events.try_recv() {
                    match event {
                        Event::Stats {
                            progress_bytes,
                            complete,
                            ..
                        } => {
                            assert!(
                                !complete,
                                "should observe partial transfer before completion"
                            );
                            if progress_bytes > 65536 {
                                partial[i] = true
                            }
                        }
                        Event::Error(e) => panic!("Transfer failed: {e}"),
                        _ => {}
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        assert!(
            partial.iter().all(|x| *x),
            "Two sessions did not transfer concurrently"
        );
        for mut worker in workers {
            worker.stop();
            worker.join();
        }
        for i in 0..2 {
            validate_resume_destination(&dest[i], &sources[i]).unwrap();
        }
        let mut resumed = Vec::new();
        for i in 0..2 {
            resumed.push(
                Worker::resume_saved(sources[i].clone(), dest[i].clone(), DEFAULT_PEER_LIMIT)
                    .unwrap(),
            );
        }
        for worker in &resumed {
            let deadline = std::time::Instant::now() + Duration::from_secs(90);
            let mut prepared = false;
            while std::time::Instant::now() < deadline {
                match worker.events.recv_timeout(Duration::from_secs(2)) {
                    Ok(Event::Prepared(_)) => {
                        prepared = true;
                        break;
                    }
                    Ok(Event::Error(e)) => panic!("Resume metadata failed: {e}"),
                    _ => {}
                }
            }
            assert!(prepared);
            worker.send(Command::Start {
                files: vec![0, 1],
                down: 0,
                up: 256 * 1024,
                concurrency: 3,
            });
        }
        for worker in &resumed {
            let deadline = std::time::Instant::now() + Duration::from_secs(90);
            let mut complete = false;
            while std::time::Instant::now() < deadline {
                match worker.events.recv_timeout(Duration::from_secs(2)) {
                    Ok(Event::Stats { complete: true, .. }) => {
                        complete = true;
                        break;
                    }
                    Ok(Event::Error(e)) => panic!("Resumed torrent error: {e}"),
                    _ => {}
                }
            }
            assert!(complete, "Resume timed out");
        }
        for mut worker in resumed {
            worker.stop();
            worker.join();
        }
        for output in &dest {
            for name in ["primeiro.bin", "segundo.bin"] {
                let expected = std::fs::read(root.join("seed").join(name)).unwrap();
                let actual = std::fs::read(output.join(name)).unwrap();
                assert_eq!(
                    actual,
                    expected,
                    "Resume checksum mismatch: {}",
                    output.display()
                );
            }
        }
        std::fs::remove_dir_all(scratch).unwrap();
        fixture.finish();
    }
    #[test]
    fn local_torrent_and_magnet() {
        let fixture = LocalFixture::new();
        let root = fixture.root.clone();
        let scratch = root.join("single");
        std::fs::create_dir(&scratch).unwrap();
        for (source, dest) in [
            (fixture.sources[0].clone(), scratch.join("download-torrent")),
            (fixture.sources[1].clone(), scratch.join("download-magnet")),
        ] {
            let mut worker = Worker::prepare(source, dest.clone(), DEFAULT_PEER_LIMIT).unwrap();
            let deadline = std::time::Instant::now() + Duration::from_secs(150);
            let mut complete = false;
            while std::time::Instant::now() < deadline {
                match worker.events.recv_timeout(Duration::from_secs(2)) {
                    Ok(Event::Prepared(files)) => {
                        assert_eq!(files.len(), 2);
                        worker.send(Command::Start {
                            files: vec![0, 1],
                            down: 0,
                            up: 262144,
                            concurrency: 3,
                        });
                    }
                    Ok(Event::Stats { complete: true, .. }) => {
                        complete = true;
                        break;
                    }
                    Ok(Event::Error(e)) => panic!("{e}"),
                    Ok(Event::Stopped) => panic!("worker stopped prematurely"),
                    _ => {}
                }
            }
            worker.stop();
            worker.join();
            assert!(complete, "transfer did not complete");
            for name in ["primeiro.bin", "segundo.bin"] {
                let expected = std::fs::read(root.join("seed").join(name)).unwrap();
                let actual = std::fs::read(dest.join(name)).unwrap();
                assert_eq!(actual, expected, "{name}");
            }
        }
        std::fs::remove_dir_all(scratch).unwrap();
        fixture.finish();
    }

    #[test]
    fn magnet_metadata_waits_for_explicit_selection_then_downloads_only_selected_file() {
        let fixture = LocalFixture::new();
        let dest = fixture.root.join("preview-selected");
        let mut worker =
            Worker::prepare(fixture.sources[1].clone(), dest.clone(), DEFAULT_PEER_LIMIT).unwrap();
        let deadline = std::time::Instant::now() + Duration::from_secs(150);
        let files = loop {
            assert!(std::time::Instant::now() < deadline, "metadata timed out");
            match worker.events.recv_timeout(Duration::from_secs(2)) {
                Ok(Event::Prepared(files)) => break files,
                Ok(Event::Error(error)) => panic!("{error}"),
                Ok(Event::Stopped) => panic!("worker stopped prematurely"),
                _ => {}
            }
        };
        assert_eq!(files.len(), 2);
        let wanted = files
            .iter()
            .position(|file| file.name == "segundo.bin")
            .unwrap();
        assert!(matches!(
            worker.events.recv_timeout(Duration::from_millis(250)),
            Err(mpsc::RecvTimeoutError::Timeout)
        ));
        for file in &files {
            assert!(
                !dest.join(&file.name).exists(),
                "payload created before Start"
            );
        }
        worker.send(Command::Start {
            files: vec![wanted],
            down: 0,
            up: 262144,
            concurrency: 3,
        });
        let deadline = std::time::Instant::now() + Duration::from_secs(150);
        loop {
            assert!(
                std::time::Instant::now() < deadline,
                "selected transfer timed out"
            );
            match worker.events.recv_timeout(Duration::from_secs(2)) {
                Ok(Event::Stats {
                    complete: true,
                    file_progress,
                    total_bytes,
                    ..
                }) => {
                    assert_eq!(total_bytes, files[wanted].length);
                    assert_eq!(file_progress[wanted], files[wanted].length);
                    assert_eq!(file_progress[1 - wanted], 0);
                    break;
                }
                Ok(Event::Error(error)) => panic!("{error}"),
                Ok(Event::Stopped) => panic!("worker stopped prematurely"),
                _ => {}
            }
        }
        worker.stop();
        worker.join();
        assert_eq!(
            std::fs::read(dest.join("segundo.bin")).unwrap(),
            std::fs::read(fixture.root.join("seed/segundo.bin")).unwrap()
        );
        // librqbit opens empty files for unselected entries when the transfer
        // starts. These aligned files share no pieces, so no unselected data
        // should be written even if a zero-length placeholder remains.
        assert_eq!(
            std::fs::metadata(dest.join("primeiro.bin"))
                .map(|meta| meta.len())
                .unwrap_or(0),
            0
        );
        fixture.finish();
    }
}

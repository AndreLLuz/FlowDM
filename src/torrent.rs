//! Native BitTorrent adapter. No HTTP control server or automatic Windows integration.
use anyhow::{bail, Context, Result};
use librqbit::{
    limits::LimitsConfig, AddTorrent, AddTorrentOptions, AddTorrentResponse, DhtSessionConfig,
    Session, SessionOptions, TorrentStatsState,
};
use std::{
    num::NonZeroU32,
    path::{Path, PathBuf},
    sync::mpsc,
    thread,
    time::Duration,
};
use tokio::sync::{mpsc as channel, watch};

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
    if path.extension().is_none_or(|ext| !ext.eq_ignore_ascii_case("torrent")) {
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
pub fn has_duplicate_info_hash(
    candidate_hash: &str,
    existing_hashes: impl IntoIterator<Item = String>,
) -> bool {
    existing_hashes
        .into_iter()
        .any(|existing| existing.eq_ignore_ascii_case(candidate_hash))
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
    let Ok(parsed) = librqbit::torrent_from_bytes(metainfo) else { return Vec::new() };
    let mut urls = parsed.iter_announce()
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
    Trackers(Vec<String>),
    Status(String),
    Stats {
        text: String,
        paused: bool,
        complete: bool,
        progress_bytes: u64,
        total_bytes: u64,
        uploaded_bytes: u64,
        live: Option<LiveTransfer>,
    },
    Error(String),
    Stopped,
}
pub enum Command {
    Start {
        files: Vec<usize>,
        down: u32,
        up: u32,
    },
    Pause,
    Resume,
    Limits {
        down: u32,
        up: u32,
    },
}
pub struct Worker {
    pub events: mpsc::Receiver<Event>,
    commands: channel::UnboundedSender<Command>,
    cancel: watch::Sender<bool>,
    join: Option<thread::JoinHandle<()>>,
}
impl Worker {
    pub fn prepare(source: String, destination: PathBuf) -> Result<Self> {
        Self::prepare_internal(source, destination, false)
    }
    pub fn resume_saved(source: String, destination: PathBuf) -> Result<Self> {
        Self::prepare_internal(source, destination, true)
    }
    fn prepare_internal(source: String, destination: PathBuf, resume: bool) -> Result<Self> {
        let _info_hash = torrent_info_hash(&source)?;
        if resume {
            validate_resume_destination(&destination, &source)?;
        } else {
            validate_destination(&destination)?;
        }
        let (tx, events) = mpsc::channel();
        let (commands, rx) = channel::unbounded_channel();
        let (cancel, stop) = watch::channel(false);
        let join = thread::spawn(move || {
            let result = (|| -> Result<()> {
                let rt = tokio::runtime::Builder::new_multi_thread()
                    .worker_threads(2)
                    .enable_all()
                    .build()?;
                rt.block_on(run(source, destination, rx, stop, &tx, resume))
            })();
            if let Err(e) = result {
                let _ = tx.send(Event::Error(format!("{e:#}")));
            }
            let _ = tx.send(Event::Stopped);
        });
        Ok(Self {
            events,
            commands,
            cancel,
            join: Some(join),
        })
    }
    pub fn send(&self, c: Command) {
        let _ = self.commands.send(c);
    }
    pub fn stop(&self) {
        let _ = self.cancel.send(true);
    }
    pub fn finished(&self) -> bool {
        self.join.as_ref().is_none_or(|j| j.is_finished())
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
fn write_resume_marker(dest: &Path, source: &str) -> Result<()> {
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
async fn run(
    source: String,
    dest: PathBuf,
    mut commands: channel::UnboundedReceiver<Command>,
    mut stop: watch::Receiver<bool>,
    tx: &mpsc::Sender<Event>,
    resume: bool,
) -> Result<()> {
    let magnet = is_magnet_source(&source);
    let source_for_engine = normalized_magnet_source(&source);
    let opts = SessionOptions {
        dht: if magnet
            && !cfg!(test)
            && std::env::var("FLUXODM_LOOPBACK_ONLY").ok().as_deref() != Some("1")
        {
            Some(DhtSessionConfig {
                persistence: None,
                ..Default::default()
            })
        } else {
            None
        },
        listen: None,
        persistence: None,
        fastresume: false,
        disable_local_service_discovery: true,
        peer_limit: Some(40),
        client_name_and_version: Some(format!("FlowDM/{}", env!("CARGO_PKG_VERSION"))),
        ..Default::default()
    };
    let session = Session::new_with_opts(dest.clone(), opts).await?;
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
        let response = tokio::time::timeout(
            Duration::from_secs(120),
            session.add_torrent(
                add,
                Some(AddTorrentOptions {
                    list_only: true,
                    output_folder: Some(dest.to_string_lossy().into_owned()),
                    ..Default::default()
                }),
            ),
        )
        .await
        .context("Tempo esgotado ao obter metadados.")??;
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
        // ListOnly retains the resolved metainfo, including its announce URLs.
        let trackers = tracker_addresses(&preview.torrent_bytes);
        let _ = tx.send(Event::Trackers(trackers));
        let _ = tx.send(Event::Prepared(entries));
        let (files, down, up) = loop {
            match commands.recv().await.context("Comando interrompido.")? {
                Command::Start { files, down, up } => break (files, down, up),
                _ => continue,
            }
        };
        if files.is_empty() || files.iter().any(|&i| i >= count) {
            bail!("Selecione ao menos um arquivo válido.");
        }
        if resume {
            validate_resume_destination(&dest, &source)?;
        } else {
            validate_destination(&dest)?;
            std::fs::create_dir(&dest).context("Não foi possível reservar a pasta nova.")?;
            write_resume_marker(&dest, &source)?;
        }
        let _ = tx.send(Event::Status(
            "Verificando peças e conectando aos peers…".into(),
        ));
        session.ratelimits.set_download_bps(NonZeroU32::new(down));
        session.ratelimits.set_upload_bps(NonZeroU32::new(up));
        let h = session
            .add_torrent(
                AddTorrent::from_bytes(preview.torrent_bytes),
                Some(AddTorrentOptions {
                    only_files: Some(files),
                    output_folder: Some(dest.to_string_lossy().into_owned()),
                    initial_peers: Some(preview.seen_peers),
                    overwrite: resume,
                    ratelimits: LimitsConfig::default(),
                    ..Default::default()
                }),
            )
            .await?
            .into_handle()
            .context("Torrent não iniciado.")?;
        let mut interval = tokio::time::interval(Duration::from_millis(500));
        let mut trackers = h.shared().trackers.iter().map(|url| url.to_string()).collect::<Vec<_>>();
        trackers.sort();
        let _ = tx.send(Event::Trackers(trackers));
        let mut completed = false;
        loop {
            tokio::select! {
                c=commands.recv()=> {
                    match c.context("Comando interrompido.")? {
                        Command::Pause=> {session.pause(&h).await?;}
                        Command::Resume=> {if !completed {session.unpause(&h).await?;}}
                        Command::Limits {down,up}=>{
                            session.ratelimits.set_download_bps(NonZeroU32::new(down));
                            session.ratelimits.set_upload_bps(NonZeroU32::new(up));
                        }
                        Command::Start {..}=>{}
                    }
                }
                _=interval.tick()=>{
                    let stats=h.stats();
                    if stats.finished && !completed {
                        session.pause(&h).await?;
                        completed=true;
                    }
                    let state=if completed {"Concluído — compartilhamento parado"}
                        else {match stats.state {TorrentStatsState::Initializing{..}=>"Verificando integridade",
                            TorrentStatsState::Live=>"Transferindo",TorrentStatsState::Paused=>"Pausado",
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
                        progress_bytes:stats.progress_bytes,total_bytes:stats.total_bytes,uploaded_bytes:stats.uploaded_bytes,live});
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
    result
}
#[cfg(test)]
mod tests {
    use super::*;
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
            .duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("flowdm-{name}-{}-{nonce}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        root
    }
    fn valid_torrent_bytes() -> &'static [u8] {
        b"d4:infod6:lengthi1e4:name4:test12:piece lengthi1e6:pieces20:01234567890123456789ee"
    }
    #[test]
    fn tracker_addresses_are_read_from_metainfo_without_network() {
        let tracker = "http://127.0.0.1:1234/announce";
        let mut bytes = format!("d8:announce{}:{}13:announce-listll{}:{}el{}:{}ee", tracker.len(), tracker, tracker.len(), tracker, tracker.len(), tracker).into_bytes();
        bytes.extend_from_slice(&valid_torrent_bytes()[1..]);
        assert_eq!(tracker_addresses(&bytes), vec![tracker.to_owned()]);
        assert!(tracker_addresses(valid_torrent_bytes()).is_empty());
        assert!(tracker_addresses(b"invalid").is_empty());
    }
    #[test]
    fn validates_missing_empty_large_and_malformed_torrent_files() {
        let root = scratch("torrent-source-errors");
        let missing = root.join("missing.torrent");
        assert!(torrent_info_hash(&missing.to_string_lossy()).unwrap_err().to_string().contains("Arquivo torrent inválido"));
        let path = root.join("candidate.torrent");
        std::fs::write(&path, []).unwrap();
        assert!(torrent_info_hash(&path.to_string_lossy()).unwrap_err().to_string().contains("vazio"));
        let large = std::fs::File::create(&path).unwrap();
        large.set_len(16 * 1024 * 1024 + 1).unwrap();
        drop(large);
        assert!(torrent_info_hash(&path.to_string_lossy()).unwrap_err().to_string().contains("16 MiB"));
        std::fs::write(&path, b"not a torrent").unwrap();
        assert!(torrent_info_hash(&path.to_string_lossy()).unwrap_err().to_string().contains("malformado"));
        assert!(Worker::prepare(path.to_string_lossy().into_owned(), root.join("out")).is_err());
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
        assert_eq!(torrent_info_hash(&v1).unwrap(), torrent_info_hash(&upper).unwrap());
        assert_eq!(torrent_info_hash(&upper).unwrap(), v1_hash);
        assert_eq!(torrent_info_hash(&hybrid).unwrap(), v1_hash);
        let v2 = format!("magnet:?xt=urn:btmh:1220{}", "b".repeat(64));
        let error = torrent_info_hash(&v2).unwrap_err().to_string();
        assert!(error.contains("v2 ainda não é compatível"), "{error}");
    }
    #[test]
    fn detects_duplicate_torrent_by_v1_infohash() {
        let root = scratch("torrent-duplicate");
        let path = root.join("same.torrent");
        std::fs::write(&path, valid_torrent_bytes()).unwrap();
        let hash = torrent_info_hash(&path.to_string_lossy()).unwrap();
        let magnet = format!("MAGNET:?xt=urn:btih:{hash}");
        let magnet_hash = torrent_info_hash(&magnet).unwrap();
        assert!(has_duplicate_info_hash(&magnet_hash, [hash.clone()]));
        assert!(!has_duplicate_info_hash(&magnet_hash, ["0000000000000000000000000000000000000000".to_string()]));
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn destination_errors_name_the_concrete_problem() {
        assert!(validate_destination(Path::new("relative")).unwrap_err().to_string().contains("absoluto"));
        let root = scratch("torrent-destination");
        let missing_parent = root.join("missing").join("new");
        assert!(validate_destination(&missing_parent).unwrap_err().to_string().contains("pasta-pai"));
        assert!(validate_destination(&root).unwrap_err().to_string().contains("existente"));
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
    #[test]
    #[ignore = "requires local fixture executable and FLUXODM_FIXTURE_ROOT"]
    fn concurrent_torrent_sessions_resume_exact_pieces() {
        let root = PathBuf::from(std::env::var_os("FLUXODM_FIXTURE_ROOT").unwrap());
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let scratch = root.join(format!("parallel-v009-{}-{stamp}", std::process::id()));
        std::fs::create_dir(&scratch).unwrap();
        let sources = [
            root.join("fixture.torrent").to_string_lossy().into_owned(),
            std::fs::read_to_string(root.join("magnet.txt")).unwrap(),
        ];
        let dest = [scratch.join("first"), scratch.join("second")];
        let mut workers = Vec::new();
        for i in 0..2 {
            let worker = Worker::prepare(sources[i].clone(), dest[i].clone()).unwrap();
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
            resumed.push(Worker::resume_saved(sources[i].clone(), dest[i].clone()).unwrap());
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
    }
    #[test]
    #[ignore = "requires local fixture executable and FLUXODM_FIXTURE_ROOT"]
    fn local_torrent_and_magnet() {
        let root = PathBuf::from(std::env::var_os("FLUXODM_FIXTURE_ROOT").unwrap());
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let scratch = root.join(format!("single-v009-{}-{stamp}", std::process::id()));
        std::fs::create_dir(&scratch).unwrap();
        for (source, dest) in [
            (
                root.join("fixture.torrent").to_string_lossy().into_owned(),
                scratch.join("download-torrent"),
            ),
            (
                std::fs::read_to_string(root.join("magnet.txt")).unwrap(),
                scratch.join("download-magnet"),
            ),
        ] {
            let mut worker = Worker::prepare(source, dest.clone()).unwrap();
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
    }
}

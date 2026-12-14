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

#[derive(Debug, Clone)]
pub struct FileEntry {
    pub name: String,
    pub length: u64,
}
pub enum Event {
    Prepared(Vec<FileEntry>),
    Status(String),
    Stats {
        text: String,
        paused: bool,
        complete: bool,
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
        validate_destination(&destination)?;
        if source.len() > 8192 || source.chars().any(char::is_control) {
            bail!("Origem inválida.");
        }
        if source.starts_with("magnet:") {
            librqbit::Magnet::parse(&source)?
                .as_id20()
                .context("Magnet precisa conter um infohash BitTorrent v1.")?;
        } else {
            let path = Path::new(&source);
            if !path.is_absolute()
                || path
                    .extension()
                    .is_none_or(|e| !e.eq_ignore_ascii_case("torrent"))
            {
                bail!("Informe um link magnet ou caminho absoluto de arquivo .torrent.");
            }
            if std::fs::metadata(path)?.len() > 16 * 1024 * 1024 {
                bail!("Metadados excedem 16 MiB.");
            }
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
                rt.block_on(run(source, destination, rx, stop, &tx))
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
    if bytes.len() as u64 > MAX || bytes.is_empty() {
        bail!("Invalid torrent metadata size.");
    }
    Ok(bytes)
}
pub fn validate_destination(path: &Path) -> Result<()> {
    if !path.is_absolute() || path.file_name().is_none() || !path.parent().is_some_and(Path::is_dir)
    {
        bail!("Informe uma nova subpasta absoluta dentro de uma pasta existente.");
    }
    if path.exists() {
        bail!("A pasta de destino já existe. Escolha uma nova para evitar sobrescritas.");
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
) -> Result<()> {
    let magnet = source.starts_with("magnet:");
    let opts = SessionOptions {
        dht: if magnet && !cfg!(test) {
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
        client_name_and_version: Some(format!("FluxoDM/{}", env!("CARGO_PKG_VERSION"))),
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
            AddTorrent::from_url(source)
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
        validate_destination(&dest)?;
        std::fs::create_dir(&dest).context("Não foi possível reservar a pasta nova.")?;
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
                    overwrite: false,
                    ratelimits: LimitsConfig::default(),
                    ..Default::default()
                }),
            )
            .await?
            .into_handle()
            .context("Torrent não iniciado.")?;
        let mut interval = tokio::time::interval(Duration::from_millis(500));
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
                    if let Some(live)=stats.live {text.push_str(&format!("\r\nDownload: {}   Upload: {}\r\nPeers conectados: {}   Seeds conectados: {}",
                        live.download_speed,live.upload_speed,live.snapshot.peer_stats.live,live.snapshot.peer_stats.live_seeders));}
                    if let Some(error)=stats.error {text.push_str(&format!("\r\n{error}"));}
                    let _=tx.send(Event::Stats {text,paused:h.is_paused(),complete:completed});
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
    #[test]
    fn malformed_torrent_is_rejected_without_creating_destination() {
        let root = std::env::temp_dir().join(format!("fluxodm-malformed-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let path = root.join("bad.torrent");
        for (i, data) in [b"not a torrent".as_slice(), b"d4:info", b"de"]
            .iter()
            .enumerate()
        {
            std::fs::write(&path, data).unwrap();
            let dest = root.join(format!("output-{i}"));
            let mut worker =
                Worker::prepare(path.to_string_lossy().into_owned(), dest.clone()).unwrap();
            let mut rejected = false;
            loop {
                match worker.events.recv_timeout(Duration::from_secs(10)).unwrap() {
                    Event::Error(_) => rejected = true,
                    Event::Stopped => break,
                    Event::Prepared(_) => panic!("Malformed metadata accepted"),
                    _ => {}
                }
            }
            worker.join();
            assert!(rejected);
            assert!(!dest.exists());
        }
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(root).unwrap();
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
    fn local_torrent_and_magnet() {
        let root = PathBuf::from(std::env::var_os("FLUXODM_FIXTURE_ROOT").unwrap());
        for (source, dest) in [
            (
                root.join("fixture.torrent").to_string_lossy().into_owned(),
                root.join("download-torrent"),
            ),
            (
                std::fs::read_to_string(root.join("magnet.txt")).unwrap(),
                root.join("download-magnet"),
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
    }
}

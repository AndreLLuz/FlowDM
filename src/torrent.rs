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

include!("torrent_limits.rs");
include!("torrent_source.rs");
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
include!("torrent_worker.rs");
include!("torrent_paths.rs");
include!("torrent_stall.rs");

include!("torrent_session.rs");
include!("torrent_tests.rs");

include!("torrent_transfer_tests.rs");

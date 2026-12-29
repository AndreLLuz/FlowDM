// Torrent v0.0.9: multiple isolated sessions and durable task index.
// Included from ui.rs: Win32 helpers and the HTTP catalog remain unchanged.
unsafe fn torrent_any_active() -> bool {
    (*APP).torrent_jobs.values().any(|job| job.worker.is_some())
}
struct TorrentJob {
    worker: Option<crate::torrent::Worker>,
    source: String,
    info_hash: Option<String>,
    destination: PathBuf,
    files: Vec<crate::torrent::FileEntry>,
    torrent_name: Option<String>,
    selected_files: Vec<usize>,
    draft_files: Option<Vec<usize>>,
    collapsed_folders: std::collections::HashSet<String>,
    content_rows: Vec<ContentRow>,
    file_progress: Vec<u64>,
    live: Option<crate::torrent::LiveTransfer>,
    trackers: Vec<String>,
    history: TorrentSpeedHistory,
    uploaded_bytes: Option<u64>,
    down: u32,
    up: u32,
    peers: u32,
    pending_start: bool,
    /// Start was already sent to this worker; later resumes use Resume.
    started: bool,
    remove_on_stopped: bool,
    delete_files_on_remove: bool,
    last_text: String,
    last_time: Instant,
    last_bytes: u64,
    shown_upload_bps: u64,
    shown_upload_at: Instant,
    rate_samples: std::collections::VecDeque<(Instant, u64)>,
}
impl TorrentJob {
    fn new(source: String, info_hash: Option<String>, destination: PathBuf, worker: Option<crate::torrent::Worker>) -> Self {
        Self {
            worker,
            source,
            info_hash,
            destination,
            files: Vec::new(),
            torrent_name: None,
            selected_files: Vec::new(),
            draft_files: None,
            collapsed_folders: Default::default(),
            content_rows: Vec::new(),
            file_progress: Vec::new(),
            live: None,
            trackers: Vec::new(),
            history: TorrentSpeedHistory::new(),
            uploaded_bytes: None,
            down: 0,
            up: 256 * 1024,
            peers: crate::torrent::DEFAULT_PEER_LIMIT,
            pending_start: false,
            started: false,
            remove_on_stopped: false,
            delete_files_on_remove: false,
            last_text: String::new(),
            last_time: Instant::now(),
            last_bytes: 0,
            shown_upload_bps: 0,
            shown_upload_at: Instant::now(),
            rate_samples: std::collections::VecDeque::new(),
        }
    }

    fn can_dispatch(&self) -> bool {
        !self.selected_files.is_empty() && !self.pending_start
    }
}
fn torrent_source(source: &str) -> bool {
    crate::torrent::is_torrent_source(source)
}
fn torrent_placeholder_destination(root: &std::path::Path, id: u64) -> PathBuf {
    root.join(format!("Torrents-{id}"))
}
unsafe fn torrent_index(id: u64) -> Option<usize> {
    (*APP).downloads.iter().position(|d| d.id == id)
}
/// Torrents committed to start (dispatched or manually resumed) that are
/// still preparing metadata: they hold a queue/global slot.
unsafe fn torrent_busy_ids() -> std::collections::HashSet<u64> {
    (*APP)
        .torrent_jobs
        .iter()
        .filter(|(_, job)| job.pending_start && job.worker.is_some())
        .map(|(id, _)| *id)
        .collect()
}
/// A queued torrent may auto-start only after file selection; HTTP tasks
/// always may. A pending torrent is already starting.
unsafe fn torrent_can_dispatch(d: &Download) -> bool {
    if !torrent_source(&d.url) {
        return true;
    }
    (*APP)
        .torrent_jobs
        .get(&d.id)
        .is_some_and(TorrentJob::can_dispatch)
}
unsafe fn torrent_slot_available(id: u64) -> bool {
    (*APP)
        .queue_plan
        .slot_available_with_busy(id, &(*APP).downloads, &torrent_busy_ids())
}
include!("ui_torrent_start.rs");
include!("ui_torrent_window.rs");
include!("ui_torrent_layout.rs");

include!("ui_torrent_history.rs");

include!("ui_torrent_content.rs");

include!("ui_torrent_view.rs");
include!("ui_torrent_commands.rs");
include!("ui_torrent_pause_resume.rs");
include!("ui_torrent_remove.rs");
include!("ui_torrent_poll.rs");

#[cfg(test)]
#[test]
fn torrent_speed_history_retains_session_and_recent_real_samples() {
    let mut history = TorrentSpeedHistory::new();
    assert!(history.samples.is_empty());
    for i in 0..=TORRENT_SPEED_SAMPLES {
        history.record(&crate::torrent::LiveTransfer {
            sampled_at: history.origin + std::time::Duration::from_millis(i as u64 * 500),
            download_bps: i as u64, upload_bps: 0, seeds: 2, peers: 5, connected_peers: Vec::new(),
        });
    }
    assert_eq!(history.samples.len(), TORRENT_SPEED_SAMPLES * 3 / 4 + 1);
    assert_eq!(history.samples.front().unwrap().1, 0);
    assert_eq!(history.samples[1].1, 2);
    assert_eq!(history.samples[history.samples.len() - 2].1, TORRENT_SPEED_SAMPLES as u64 - 1);
    assert_eq!(history.samples.back().unwrap().1, TORRENT_SPEED_SAMPLES as u64);
    assert_eq!(torrent_rate(1048576), "1,00 MiB/s");
}

include!("ui_torrent_persistence.rs");

include!("ui_torrent_remove_tests.rs");

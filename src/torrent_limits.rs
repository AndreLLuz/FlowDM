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

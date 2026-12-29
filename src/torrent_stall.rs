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

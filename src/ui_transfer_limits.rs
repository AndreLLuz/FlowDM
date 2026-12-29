fn effective_rate_ratio(own: Option<u64>, global: Option<u64>, active: u64) -> (u64, u64) {
    let active = active.max(1);
    match (own.filter(|&n| n > 0), global.filter(|&n| n > 0)) {
        (Some(own), Some(global)) if u128::from(own) * u128::from(active) <= u128::from(global) => {
            (own, 1)
        }
        (_, Some(global)) => (global, active),
        (Some(own), None) => (own, 1),
        (None, None) => (0, 1),
    }
}
unsafe fn global_rate() -> Option<u64> {
    (*APP)
        .speed_limiter_enabled
        .then_some((*APP).speed_limit_kib * 1024)
}
/// Transfers sharing the global speed limiter: HTTP and torrents alike.
unsafe fn active_transfer_count() -> u64 {
    (*APP)
        .downloads
        .iter()
        .filter(|d| d.real && matches!(d.status, Status::Running | Status::Stopping))
        .count() as u64
}
unsafe fn sync_real_limit(idx: usize) {
    if let Some(d) = (&(*APP).downloads).get(idx) {
        if let Some(w) = (*APP).jobs.get(&d.id).and_then(|j| j.worker.as_ref()) {
            let (n, denominator) =
                effective_rate_ratio(d.limit, global_rate(), active_transfer_count());
            w.control.set_rate_limit_ratio(n, denominator);
        }
    }
}
unsafe fn sync_all_real_limits_for_count(count: u64) {
    for d in (*APP).downloads.iter().filter(|d| {
        d.real && !torrent_source(&d.url) && matches!(d.status, Status::Running | Status::Stopping)
    }) {
        if let Some(worker) = (*APP).jobs.get(&d.id).and_then(|job| job.worker.as_ref()) {
            let (n, denominator) = effective_rate_ratio(d.limit, global_rate(), count);
            worker.control.set_rate_limit_ratio(n, denominator);
        }
    }
    // Torrents share the same global download cap: each running torrent
    // gets the lower of its own limit and its equal share of the global
    // limiter. Upload keeps only the per-task limit.
    for d in (*APP).downloads.iter().filter(|d| {
        d.real && torrent_source(&d.url) && matches!(d.status, Status::Running | Status::Stopping)
    }) {
        if let Some(job) = (*APP).torrent_jobs.get(&d.id) {
            if let Some(worker) = &job.worker {
                let down = crate::torrent::effective_down_bps(job.down, global_rate(), count);
                worker.send(crate::torrent::Command::Limits { down, up: job.up });
            }
        }
    }
}
unsafe fn sync_all_real_limits() {
    sync_all_real_limits_for_count(active_transfer_count());
}

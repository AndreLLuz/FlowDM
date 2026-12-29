const TORRENT_SPEED_SAMPLES: usize = 1200;
struct TorrentSpeedHistory {
    origin: Instant,
    revision: u64,
    samples: std::collections::VecDeque<(std::time::Duration, u64, u64)>,
}
impl TorrentSpeedHistory {
    fn new() -> Self {
        Self { origin: Instant::now(), revision: 0, samples: std::collections::VecDeque::new() }
    }
    fn record(&mut self, live: &crate::torrent::LiveTransfer) {
        if self.samples.len() == TORRENT_SPEED_SAMPLES {
            // Retain actual samples across the entire session, with full resolution
            // for the newest half. No averaged or synthetic points are inserted.
            let mut index = 0;
            self.samples.retain(|_| {
                let keep = index >= TORRENT_SPEED_SAMPLES / 2 || index % 2 == 0;
                index += 1;
                keep
            });
        }
        self.samples.push_back((live.sampled_at.saturating_duration_since(self.origin), live.download_bps, live.upload_bps));
        self.revision += 1;
    }
}
fn torrent_rate(bps: u64) -> String {
    crate::model::rate_text(bps)
}
// Reuse the native list view and only change cells whose contents differ.
unsafe fn torrent_detail_rows(list: Hwnd, rows: &[Vec<String>]) {
    let mut count = SendMessageW(list, 0x1004, 0, 0).max(0) as usize;
    while count > rows.len() {
        count -= 1;
        SendMessageW(list, 0x1008, count, 0);
    }
    for (row, values) in rows.iter().enumerate() {
        for (column, value) in values.iter().enumerate() {
            cell(list, row, column, value, row >= count && column == 0);
        }
    }
}
fn torrent_speed_row(sample: &(std::time::Duration, u64, u64)) -> Vec<String> {
    let (elapsed, down, up) = *sample;
    vec![format!("{:02}:{:02}:{:02}.{:01}", elapsed.as_secs() / 3600, elapsed.as_secs() % 3600 / 60, elapsed.as_secs() % 60, elapsed.subsec_millis() / 100), torrent_rate(down), torrent_rate(up)]
}
fn mask_tracker_address(address: &str) -> String {
    let Ok(mut url) = url::Url::parse(address) else {
        return address.to_owned();
    };
    let sensitive = ["passkey", "key", "auth", "token", "secret", "credential"];
    let mut changed = false;
    let pairs = url.query_pairs().map(|(key, value)| {
        if sensitive.iter().any(|name| key.eq_ignore_ascii_case(name)) {
            changed = true;
            (key.into_owned(), "•••".to_owned())
        } else {
            (key.into_owned(), value.into_owned())
        }
    }).collect::<Vec<_>>();
    if changed {
        url.set_query(None);
        url.query_pairs_mut().extend_pairs(pairs);
    }
    url.to_string()
}

#[cfg(test)]
#[test]
fn tracker_display_masks_sensitive_query_values_only() {
    assert_eq!(
        mask_tracker_address("https://tracker.example/announce?passkey=secret&foo=bar&token=hidden"),
        "https://tracker.example/announce?passkey=%E2%80%A2%E2%80%A2%E2%80%A2&foo=bar&token=%E2%80%A2%E2%80%A2%E2%80%A2"
    );
    assert_eq!(mask_tracker_address("https://tracker.example/announce?PASSKEY=secret"),
        "https://tracker.example/announce?PASSKEY=%E2%80%A2%E2%80%A2%E2%80%A2");
    assert_eq!(mask_tracker_address("https://tracker.example/announce?foo=bar"),
        "https://tracker.example/announce?foo=bar");
    assert_eq!(mask_tracker_address("tracker url malformed?passkey=secret"),
        "tracker url malformed?passkey=secret");
}

unsafe fn torrent_render_history(h: Hwnd, id: u64, history: &TorrentSpeedHistory) {
    let list = item(h, 726);
    let count = SendMessageW(list, 0x1004, 0, 0).max(0) as usize;
    let previous = (*APP).torrent_history_view;
    if let Some((shown_id, revision)) = previous {
        if shown_id == id && revision == history.revision && count == history.samples.len() { return; }
        if shown_id == id && revision < history.revision {
            let added = (history.revision - revision) as usize;
            if count.checked_add(added) == Some(history.samples.len()) {
                for sample in history.samples.iter().skip(count) {
                    for (column, value) in torrent_speed_row(sample).iter().enumerate() {
                        cell(list, 0, column, value, column == 0);
                    }
                }
                (*APP).torrent_history_view = Some((id, history.revision));
                return;
            }
        }
    }
    let rows = history.samples.iter().rev().map(torrent_speed_row).collect::<Vec<_>>();
    torrent_detail_rows(list, &rows);
    (*APP).torrent_history_view = Some((id, history.revision));
}

use std::{collections::VecDeque, time::Duration};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Status {
    Running,
    Paused,
    Queued,
    Complete,
    Cancelled,
    Stopping,
    Error,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PauseReason {
    #[default]
    Manual,
    Quota,
    Shutdown,
}
#[derive(Clone)]
pub struct Download {
    pub id: u64,
    pub real: bool,
    pub total_known: bool,
    pub actual_rate: u64,
    pub last_rate: u64,
    pub last_remaining: u64,
    pub cancelled_bytes: u64,
    pub started_at: String,
    pub last_attempt_at: String,
    pub error: String,
    pub resumable: bool,
    pub resume_checked: bool,
    pub name: String,
    pub url: String,
    pub destination: String,
    pub category: usize,
    pub description: String,
    pub reference: String,
    pub http_username: String,
    pub http_password: Option<String>,
    /// Session-only headers received from an authenticated browser handoff.
    /// Never serialized with the task history.
    pub browser_headers: String,
    pub total: u64,
    pub parts: [u64; 32],
    pub segment_lengths: [u64; 32],
    pub status: Status,
    pub pause_reason: PauseReason,
    pub limit: Option<u64>,
    /// Requested HTTP connection cap for a new transfer (1, 2, 4, 8, 16 or 32).
    pub connections: u8,
}
impl Download {
    pub fn set_resume_capability(&mut self, capability: Option<bool>) {
        self.resumable = capability == Some(true);
        self.resume_checked = capability.is_some();
    }
    pub fn demo() -> Self {
        let total = 8_731_574_272u64;
        Self {
            id: 0,
            real: false,
            total_known: true,
            actual_rate: 0,
            last_rate: 0,
            last_remaining: 0,
            cancelled_bytes: 0,
            started_at: String::new(),
            last_attempt_at: String::new(),
            error: String::new(),
            resumable: true,
            resume_checked: true,
            name: "Arquivo-demonstracao.iso".into(),
            url: "https://example.invalid/Arquivo-demonstracao.iso".into(),
            destination: "Downloads\\Arquivo-demonstracao.iso".into(),
            category: 0,
            description: "Dados simulados — nenhum arquivo será baixado".into(),
            reference: String::new(),
            http_username: String::new(),
            http_password: None,
            browser_headers: String::new(),
            total,
            parts: std::array::from_fn(|i| {
                if i < 8 {
                    ((total / 8) as f64 * (0.42 + i as f64 * 0.025)) as u64
                } else {
                    0
                }
            }),
            segment_lengths: [0; 32],
            status: Status::Paused,
            pause_reason: PauseReason::Manual,
            limit: None,
            connections: 8,
        }
    }
    pub fn bound(&self, i: usize) -> u64 {
        if self.real {
            return self.segment_lengths[i];
        }
        if i >= 8 {
            return 0;
        }
        self.total / 8 + if i == 7 { self.total % 8 } else { 0 }
    }
    pub fn downloaded(&self) -> u64 {
        self.parts.iter().sum()
    }
    pub fn connection_row_used(&self, index: usize) -> bool {
        if index >= 32 {
            return false;
        }
        if self.real {
            index
                < self
                    .segment_lengths
                    .iter()
                    .filter(|&&length| length > 0)
                    .count()
                    .max(1)
        } else {
            index < 8
        }
    }
    pub fn fraction(&self) -> f64 {
        if self.total == 0 {
            0.0
        } else {
            let value = (self.downloaded() as f64 / self.total as f64).clamp(0.0, 1.0);
            // 100% only when truly complete: a task that reached the byte
            // count but then errored must not read as finished (item 07).
            if self.status == Status::Complete {
                value
            } else {
                value.min(0.9999)
            }
        }
    }
    pub fn rate(&self) -> u64 {
        if self.real {
            return if self.status == Status::Running {
                self.actual_rate
            } else {
                0
            };
        }
        if self.status == Status::Running {
            self.limit.unwrap_or(65_970_176).min(65_970_176)
        } else {
            0
        }
    }
    pub fn remember_transfer_sample(&mut self) {
        if self.actual_rate > 0 {
            self.last_rate = self.actual_rate;
            self.last_remaining = if self.total_known {
                self.total
                    .saturating_sub(self.downloaded())
                    .div_ceil(self.actual_rate)
            } else {
                0
            };
        }
    }
    pub fn list_rate(&self) -> u64 {
        self.rate()
    }
    pub fn list_fraction(&self) -> f64 {
        if self.status == Status::Cancelled && self.total > 0 {
            self.cancelled_bytes.min(self.total) as f64 / self.total as f64
        } else {
            self.fraction()
        }
    }
    pub fn list_remaining(&self) -> Option<u64> {
        if self.status != Status::Running {
            return None;
        }
        let rate = self.rate();
        (rate > 0 && self.total_known)
            .then(|| self.total.saturating_sub(self.downloaded()).div_ceil(rate))
    }
    pub fn tick(&mut self, millis: u64) {
        if self.real || self.status != Status::Running {
            return;
        }
        let mut budget = self.rate().saturating_mul(millis) / 1000;
        for i in 0..8 {
            let remaining = self.bound(i) - self.parts[i];
            let grant = (budget / (8 - i) as u64).min(remaining);
            self.parts[i] += grant;
            budget -= grant;
        }
        for i in 0..8 {
            let extra = budget.min(self.bound(i) - self.parts[i]);
            self.parts[i] += extra;
            budget -= extra;
        }
        if self.downloaded() == self.total {
            self.status = Status::Complete
        }
    }
    #[cfg(test)]
    pub fn toggle(&mut self) {
        self.status = match self.status {
            Status::Running => Status::Paused,
            Status::Paused | Status::Queued | Status::Cancelled => Status::Running,
            Status::Complete => Status::Complete,
            Status::Stopping | Status::Error => self.status,
        }
    }
}

/// Rolling transfer rate over at most the previous two seconds.
/// Before the window fills, the average starts at the first sample.
#[derive(Default)]
pub struct RateWindow {
    samples: VecDeque<(Duration, u64)>,
}
impl RateWindow {
    pub const WINDOW: Duration = Duration::from_secs(2);

    pub fn reset(&mut self) {
        self.samples.clear();
    }

    pub fn sample(&mut self, elapsed: Duration, bytes: u64) -> u64 {
        if self
            .samples
            .back()
            .is_some_and(|(at, previous)| *at > elapsed || *previous > bytes)
        {
            self.reset();
        }
        if self
            .samples
            .back()
            .is_some_and(|(at, previous)| *at == elapsed && *previous == bytes)
        {
            return self.current_rate(elapsed);
        }
        self.samples.push_back((elapsed, bytes));
        let cutoff = elapsed.saturating_sub(Self::WINDOW);
        let rate = self.current_rate(elapsed);
        while self.samples.len() > 2 && self.samples.get(1).is_some_and(|(at, _)| *at < cutoff) {
            self.samples.pop_front();
        }
        rate
    }

    fn current_rate(&self, elapsed: Duration) -> u64 {
        let Some(&(first_at, first_bytes)) = self.samples.front() else {
            return 0;
        };
        let Some(&(_, last_bytes)) = self.samples.back() else {
            return 0;
        };
        let cutoff = elapsed.saturating_sub(Self::WINDOW);
        let (base_at, base_bytes) = if elapsed < Self::WINDOW || cutoff <= first_at {
            (first_at, first_bytes as f64)
        } else {
            let mut boundary = (first_at, first_bytes as f64);
            for (&(a_at, a_bytes), &(b_at, b_bytes)) in
                self.samples.iter().zip(self.samples.iter().skip(1))
            {
                if a_at <= cutoff && cutoff <= b_at && b_at > a_at {
                    let portion =
                        cutoff.saturating_sub(a_at).as_secs_f64() / (b_at - a_at).as_secs_f64();
                    boundary = (
                        cutoff,
                        a_bytes as f64 + (b_bytes as f64 - a_bytes as f64) * portion,
                    );
                    break;
                }
                if b_at <= cutoff {
                    boundary = (b_at, b_bytes as f64);
                }
            }
            boundary
        };
        let seconds = elapsed.saturating_sub(base_at).as_secs_f64();
        if seconds <= 0.0 || last_bytes as f64 <= base_bytes {
            0
        } else {
            ((last_bytes as f64 - base_bytes) / seconds) as u64
        }
    }
}

#[cfg(test)]
mod connection_row_tests {
    use super::*;

    #[test]
    fn all_thirty_two_active_segment_rows_are_used() {
        let mut download = Download::demo();
        download.real = true;
        download.segment_lengths = [65_536; 32];
        assert!((0..32).all(|index| download.connection_row_used(index)));
        assert!(!download.connection_row_used(32));
    }

    #[test]
    fn fallback_keeps_one_used_row_and_remaining_rows_blank() {
        let mut download = Download::demo();
        download.real = true;
        download.segment_lengths = [0; 32];
        download.parts = [0; 32];
        assert!(download.connection_row_used(0));
        assert!((1..32).all(|index| !download.connection_row_used(index)));
    }
}
pub fn decimal(v: f64, digits: usize) -> String {
    format!("{:.*}", digits, v).replace('.', ",")
}
/// One speed format everywhere (main list, progress, torrent window):
/// adaptive unit, comma decimal in pt-BR style.
pub fn rate_text(bps: u64) -> String {
    if bps < 1024 {
        format!("{bps} B/s")
    } else if bps < 1_048_576 {
        format!("{} KiB/s", decimal(bps as f64 / 1024.0, 2))
    } else {
        format!("{} MiB/s", decimal(bps as f64 / 1_048_576.0, 2))
    }
}
pub fn size(v: u64) -> String {
    if v >= 1_073_741_824 {
        format!("{} GB", decimal(v as f64 / 1_073_741_824.0, 3))
    } else {
        format!("{} MB", decimal(v as f64 / 1_048_576.0, 3))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rolling_rate_uses_two_seconds_and_tracks_sustained_change() {
        let mut rate = RateWindow::default();
        assert_eq!(rate.sample(Duration::ZERO, 0), 0);
        assert_eq!(rate.sample(Duration::from_millis(200), 100_000), 500_000);
        assert_eq!(rate.sample(Duration::from_secs(1), 100_000), 100_000);
        assert_eq!(rate.sample(Duration::from_secs(2), 200_000), 100_000);
    }
    #[test]
    fn short_burst_falls_out_of_the_two_second_window() {
        let mut rate = RateWindow::default();
        rate.sample(Duration::ZERO, 0);
        rate.sample(Duration::from_millis(200), 100_000);
        rate.sample(Duration::from_secs(1), 100_000);
        assert_eq!(rate.sample(Duration::from_millis(2200), 100_000), 0);
    }
    #[test]
    fn rolling_rate_tracks_a_sustained_change_after_the_window_moves() {
        let mut rate = RateWindow::default();
        rate.sample(Duration::ZERO, 0);
        rate.sample(Duration::from_secs(1), 100_000);
        assert_eq!(rate.sample(Duration::from_secs(2), 200_000), 100_000);
        assert_eq!(rate.sample(Duration::from_millis(2500), 350_000), 150_000);
    }
    #[test]
    fn simultaneous_downloads_keep_independent_rate_windows() {
        let mut first = RateWindow::default();
        let mut second = RateWindow::default();
        first.sample(Duration::ZERO, 0);
        second.sample(Duration::ZERO, 0);
        assert_eq!(first.sample(Duration::from_secs(2), 204_800), 102_400);
        assert_eq!(second.sample(Duration::from_secs(2), 400_000), 200_000);
    }
    #[test]
    fn rolling_rate_reset_excludes_idle_time_and_unknown_or_zero_rate_stays_zero() {
        let mut rate = RateWindow::default();
        assert_eq!(rate.sample(Duration::ZERO, 10), 0);
        assert_eq!(rate.sample(Duration::from_secs(1), 10), 0);
        rate.reset();
        assert_eq!(rate.sample(Duration::from_secs(100), 10), 0);
        assert_eq!(rate.sample(Duration::from_millis(100_200), 20_010), 100_000);
    }
    #[test]
    fn remaining_is_active_only_and_rounded_up() {
        let mut d = Download::demo();
        d.real = true;
        d.status = Status::Running;
        d.total_known = true;
        d.total = 1_000_000;
        d.parts = [0; 32];
        d.parts[0] = 250_000;
        d.actual_rate = 100_000;
        assert_eq!(d.list_remaining(), Some(8));
        d.parts = [0; 32];
        d.parts[0] = 999_999;
        assert_eq!(d.list_remaining(), Some(1));
        d.actual_rate = 0;
        assert_eq!(d.list_remaining(), None);
        d.actual_rate = 100_000;
        d.status = Status::Paused;
        d.last_remaining = 88;
        assert_eq!(d.list_remaining(), None);
        d.status = Status::Running;
        d.total_known = false;
        assert_eq!(d.list_remaining(), None);
        for status in [
            Status::Paused,
            Status::Stopping,
            Status::Cancelled,
            Status::Complete,
            Status::Error,
            Status::Queued,
        ] {
            d.status = status;
            assert_eq!(d.list_remaining(), None, "{status:?}");
        }
    }
    #[test]
    fn fraction_is_clamped_for_inconsistent_persisted_state() {
        let mut d = Download::demo();
        d.real = true;
        d.total = 100;
        d.parts[0] = 200;
        // Not complete: capped below 100% (0.1.7 item 07).
        assert_eq!(d.fraction(), 0.9999);
        d.status = Status::Complete;
        assert_eq!(d.fraction(), 1.0);
    }
    #[test]
    fn size_keeps_familiar_mb_gb_labels_and_binary_divisors() {
        assert_eq!(size(1_048_576), "1,000 MB");
        assert_eq!(size(1_073_741_824), "1,000 GB");
    }
    #[test]
    fn pause_preserves_bytes() {
        let mut d = Download::demo();
        let n = d.downloaded();
        d.tick(1000);
        assert_eq!(n, d.downloaded());
        d.toggle();
        d.tick(500);
        assert!(d.downloaded() > n);
        d.toggle();
        let n = d.downloaded();
        d.tick(2000);
        assert_eq!(n, d.downloaded());
    }
    #[test]
    fn limit_bounds_total_transfer() {
        let mut d = Download::demo();
        d.status = Status::Running;
        d.limit = Some(1024);
        let n = d.downloaded();
        d.tick(1000);
        assert_eq!(d.downloaded() - n, 1024);
    }
    #[test]
    fn completion_never_overflows_segments() {
        let mut d = Download::demo();
        d.status = Status::Running;
        for _ in 0..1000 {
            d.tick(1000)
        }
        assert_eq!(d.status, Status::Complete);
        assert_eq!(d.downloaded(), d.total);
        for i in 0..8 {
            assert_eq!(d.parts[i], d.bound(i))
        }
    }
    #[test]
    fn cancelled_does_not_advance() {
        let mut d = Download::demo();
        d.status = Status::Cancelled;
        let n = d.downloaded();
        d.tick(1000);
        assert_eq!(d.downloaded(), n)
    }
}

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
    pub total: u64,
    pub parts: [u64; 32],
    pub segment_lengths: [u64; 32],
    pub status: Status,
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
            index < self.segment_lengths.iter().filter(|&&length| length > 0).count().max(1)
        } else {
            index < 8
        }
    }
    pub fn fraction(&self) -> f64 {
        if self.total == 0 {
            0.0
        } else {
            self.downloaded() as f64 / self.total as f64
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
                self.total.saturating_sub(self.downloaded()).div_ceil(self.actual_rate)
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
        if matches!(self.status, Status::Paused | Status::Cancelled | Status::Stopping) {
            return (self.last_remaining > 0).then_some(self.last_remaining);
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

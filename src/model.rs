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
    pub error: String,
    pub resumable: bool,
    pub name: String,
    pub url: String,
    pub destination: String,
    pub category: usize,
    pub description: String,
    pub total: u64,
    pub parts: [u64; 20],
    pub segment_lengths: [u64; 20],
    pub status: Status,
    pub limit: Option<u64>,
    /// Requested HTTP connections for a new transfer (1 to 20). Stored in catalog v2.
    pub connections: u8,
}
impl Download {
    pub fn demo() -> Self {
        let total = 8_731_574_272u64;
        Self {
            id: 0,
            real: false,
            total_known: true,
            actual_rate: 0,
            error: String::new(),
            resumable: true,
            name: "Arquivo-demonstracao.iso".into(),
            url: "https://example.invalid/Arquivo-demonstracao.iso".into(),
            destination: "Downloads\\Arquivo-demonstracao.iso".into(),
            category: 0,
            description: "Dados simulados — nenhum arquivo será baixado".into(),
            total,
            parts: std::array::from_fn(|i| {
                if i < 8 {
                    ((total / 8) as f64 * (0.42 + i as f64 * 0.025)) as u64
                } else {
                    0
                }
            }),
            segment_lengths: [0; 20],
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

#[derive(Default)]
struct RateSchedule {
    numerator: u64,
    denominator: u64,
    last_grant: Option<(Instant, usize)>,
    in_flight: usize,
}
impl RateSchedule {
    fn duration(&self, bytes: usize) -> Duration {
        let nanos = (bytes as u128 * self.denominator.max(1) as u128 * 1_000_000_000)
            .div_ceil(self.numerator.max(1) as u128);
        Duration::from_nanos(nanos.min(u64::MAX as u128) as u64)
    }
    fn grant(&mut self, now: Instant, capacity: usize) -> Result<usize, Duration> {
        if self.numerator == 0 {
            return Ok(capacity);
        }
        if let Some((last, bytes)) = self.last_grant {
            let elapsed = now.saturating_duration_since(last);
            let delay = self.duration(bytes);
            if elapsed < delay {
                return Err(delay - elapsed);
            }
        }
        let amount = (self.numerator as u128 / self.denominator.max(1) as u128 / 10)
            .max(1)
            .min(65536)
            .min(capacity as u128) as usize;
        self.last_grant = Some((now, amount));
        Ok(amount)
    }
}

// No rate mutex is held across network I/O or while waiting. With a limit,
// admit one outstanding block for the entire task, including all ranges.
struct ReadPermit<'a> {
    schedule: &'a Mutex<RateSchedule>,
    amount: usize,
    limited: bool,
    quota: Option<crate::volume_quota::QuotaPermit>,
}
impl ReadPermit<'_> {
    fn commit(&mut self, actual: usize) -> io::Result<()> {
        if let Some(quota) = self.quota.take() {
            quota.commit(actual)?;
        }
        Ok(())
    }
}
impl Drop for ReadPermit<'_> {
    fn drop(&mut self) {
        let mut schedule = self.schedule.lock().unwrap();
        schedule.in_flight -= 1;
        if self.limited && schedule.numerator != 0 {
            schedule.last_grant = Some((Instant::now(), self.amount));
        }
    }
}

#[cfg(test)]
mod speed_pacing_tests {
    use super::*;
    #[test]
    fn fractional_schedule_and_window_bound() {
        let start = Instant::now();
        let mut schedules: Vec<_> = (0..3)
            .map(|_| RateSchedule {
                numerator: 1024,
                denominator: 3,
                ..RateSchedule::default()
            })
            .collect();
        let mut grants = Vec::new();
        for tick in 0..=5000 {
            for schedule in &mut schedules {
                if let Ok(bytes) = schedule.grant(start + Duration::from_millis(tick), 65536) {
                    grants.push((tick, bytes));
                }
            }
        }
        for window in [1000, 5000] {
            for start in 0..=5000 - window {
                let bytes: usize = grants
                    .iter()
                    .filter(|(at, _)| *at >= start && *at < start + window)
                    .map(|(_, n)| *n)
                    .sum();
                assert!(bytes <= 1024 * window as usize / 1000 + 3 * 34);
            }
        }
        let mut tiny = RateSchedule {
            numerator: 1,
            denominator: 3,
            ..RateSchedule::default()
        };
        assert_eq!(tiny.grant(start, 65536), Ok(1));
        assert_eq!(
            tiny.grant(start + Duration::from_secs(1), 65536),
            Err(Duration::from_secs(2))
        );
        assert_eq!(tiny.grant(start + Duration::from_secs(3), 65536), Ok(1));
    }
    #[test]
    fn active_changes_and_interruptible_wait() {
        let control = Arc::new(TransferControl::new());
        control.set_rate_limit_ratio(1, 100);
        assert_eq!(
            control
                .paced_read_len(65536, || false)
                .unwrap()
                .map(|p| p.amount),
            Some(1)
        );
        control.set_rate_limit_ratio(1_000_000, 1);
        assert!(control.paced_read_len(65536, || false).unwrap().is_some());
        control.set_rate_limit(None);
        assert_eq!(
            control
                .paced_read_len(65536, || false)
                .unwrap()
                .map(|p| p.amount),
            Some(65536)
        );
        for cancel in [false, true] {
            let control = Arc::new(TransferControl::new());
            control.set_rate_limit_ratio(1, 100);
            assert_eq!(
                control
                    .paced_read_len(65536, || false)
                    .unwrap()
                    .map(|p| p.amount),
                Some(1)
            );
            let other = control.clone();
            let worker = std::thread::spawn(move || {
                other
                    .paced_read_len(65536, || false)
                    .unwrap()
                    .map(|p| p.amount)
            });
            std::thread::sleep(Duration::from_millis(30));
            let start = Instant::now();
            if cancel {
                control.cancel();
            } else {
                control.pause();
            }
            assert_eq!(worker.join().unwrap(), None);
            assert!(start.elapsed() < Duration::from_millis(250));
        }
    }
}

#[derive(Default)]
pub struct TransferControl {
    #[cfg(test)]
    pub(crate) retry_waiting: AtomicBool,
    request_options: HttpRequestOptions,
    resume_capability: AtomicU8,
    paused: AtomicBool,
    cancelled: AtomicBool,
    quota_paused: AtomicBool,
    quota_task_id: AtomicU64,
    quota_manual: AtomicBool,
    rate_schedule: Mutex<RateSchedule>,
    volume_quota: Mutex<Option<Arc<crate::volume_quota::VolumeQuota>>>,
}
impl TransferControl {
    #[cfg(test)]
    pub fn new() -> Self {
        Self::default()
    }
    pub fn with_request_options(request_options: HttpRequestOptions) -> Self {
        Self {
            request_options,
            ..Self::default()
        }
    }
    pub fn set_resume_capability(&self, capability: Option<bool>) {
        let value = match capability {
            None => 0,
            Some(false) => 1,
            Some(true) => 2,
        };
        self.resume_capability.store(value, Ordering::Release);
    }
    pub fn resume_capability(&self) -> Option<bool> {
        match self.resume_capability.load(Ordering::Acquire) {
            1 => Some(false),
            2 => Some(true),
            _ => None,
        }
    }
    pub fn pause(&self) {
        self.paused.store(true, Ordering::Release);
    }
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
    }
    pub fn set_volume_quota(
        &self,
        quota: Arc<crate::volume_quota::VolumeQuota>,
        task_id: u64,
        manual: bool,
    ) {
        *self.volume_quota.lock().unwrap() = Some(quota);
        self.quota_task_id.store(task_id, Ordering::Release);
        self.quota_manual.store(manual, Ordering::Release);
    }
    pub(crate) fn pause_for_quota_if_full(&self) -> io::Result<bool> {
        let Some(quota) = self.volume_quota.lock().unwrap().clone() else {
            return Ok(false);
        };
        if !quota.status()?.full {
            return Ok(false);
        }
        let id = self.quota_task_id.load(Ordering::Acquire);
        if id != 0 {
            quota.mark_paused(id, self.quota_manual.load(Ordering::Acquire))?;
        }
        self.quota_paused.store(true, Ordering::Release);
        Ok(true)
    }
    #[cfg(test)]
    pub fn set_rate_limit(&self, bytes_per_second: Option<u64>) {
        self.set_rate_limit_ratio(bytes_per_second.unwrap_or(0), 1);
    }
    pub fn set_rate_limit_ratio(&self, numerator: u64, denominator: u64) {
        let mut schedule = self.rate_schedule.lock().unwrap();
        schedule.numerator = numerator;
        schedule.denominator = denominator.max(1);
        if numerator == 0 {
            schedule.last_grant = None;
        }
    }
    fn paced_read_len(
        &self,
        capacity: usize,
        interrupted: impl Fn() -> bool,
    ) -> io::Result<Option<ReadPermit<'_>>> {
        loop {
            if self.stopped().is_some() || interrupted() {
                return Ok(None);
            }
            let grant = {
                let mut schedule = self.rate_schedule.lock().unwrap();
                let limited = schedule.numerator != 0;
                if limited && schedule.in_flight > 0 {
                    None
                } else {
                    match schedule.grant(Instant::now(), capacity) {
                        Ok(amount) => {
                            schedule.in_flight += 1;
                            Some(Ok((amount, limited)))
                        }
                        Err(wait) => Some(Err(wait)),
                    }
                }
            };
            let (amount, limited) = match grant {
                None => {
                    std::thread::sleep(Duration::from_millis(2));
                    continue;
                }
                Some(Err(wait)) => {
                    std::thread::sleep(wait.min(Duration::from_millis(20)));
                    continue;
                }
                Some(Ok(grant)) => grant,
            };
            let mut permit = ReadPermit {
                schedule: &self.rate_schedule,
                amount,
                limited,
                quota: None,
            };
            let quota = self.volume_quota.lock().unwrap().clone();
            let quota = match quota {
                Some(quota) => match quota.reserve(amount)? {
                    Some(reservation) => Some(reservation),
                    None => {
                        let id = self.quota_task_id.load(Ordering::Acquire);
                        if id != 0 {
                            quota.mark_paused(id, self.quota_manual.load(Ordering::Acquire))?;
                        }
                        self.quota_paused.store(true, Ordering::Release);
                        return Ok(None);
                    }
                },
                None => None,
            };
            permit.amount = quota
                .as_ref()
                .map_or(amount, |quota_permit| quota_permit.amount);
            permit.quota = quota;
            return Ok(Some(permit));
        }
    }
    pub(crate) fn stopped(&self) -> Option<TransferOutcome> {
        if self.cancelled.load(Ordering::Acquire) {
            Some(TransferOutcome::Cancelled)
        } else if self.paused.load(Ordering::Acquire) {
            Some(TransferOutcome::Paused)
        } else if self.quota_paused.load(Ordering::Acquire) {
            Some(TransferOutcome::QuotaPaused)
        } else {
            None
        }
    }
}

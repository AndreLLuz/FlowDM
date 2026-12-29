//! Sliding-window accounting for bytes newly written by HTTP/HTTPS workers.
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex,
    },
    time::{Instant, SystemTime, UNIX_EPOCH},
};

const LEDGER_NAME: &str = "download-quota-v1.json";
const SETTINGS_NAME: &str = "download-limits.json";
static TEMP_ID: AtomicU64 = AtomicU64::new(1);

pub trait Clock: Send + Sync {
    fn monotonic_ms(&self) -> u64;
    fn wall_ms(&self) -> i64;
}

pub struct SystemClock {
    origin: Instant,
}
impl Default for SystemClock {
    fn default() -> Self {
        Self {
            origin: Instant::now(),
        }
    }
}
impl Clock for SystemClock {
    fn monotonic_ms(&self) -> u64 {
        self.origin.elapsed().as_millis().min(u64::MAX as u128) as u64
    }
    fn wall_ms(&self) -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis()
            .min(i64::MAX as u128) as i64
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QuotaConfig {
    pub enabled: bool,
    pub size_mb: u64,
    pub period_hours: u64,
    pub warn: bool,
}
impl Default for QuotaConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            size_mb: 200,
            period_hours: 5,
            warn: true,
        }
    }
}
impl QuotaConfig {
    pub fn byte_limit(self) -> io::Result<u64> {
        self.size_mb
            .checked_mul(1_048_576)
            .filter(|_| self.size_mb > 0)
            .ok_or_else(|| invalid("Tamanho da cota inválido ou grande demais."))
    }
    pub fn window_ms(self) -> io::Result<u64> {
        self.period_hours
            .checked_mul(3_600_000)
            .filter(|_| self.period_hours > 0)
            .ok_or_else(|| invalid("Período da cota inválido ou grande demais."))
    }
    pub fn validate(self) -> io::Result<()> {
        self.byte_limit()?;
        self.window_ms()?;
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QuotaStatus {
    pub enabled: bool,
    pub used: u64,
    pub remaining: u64,
    pub warning: bool,
    pub full: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Entry {
    id: u64,
    at_ms: u64,
    bytes: u64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
struct PersistedLedger {
    version: u8,
    logical_ms: u64,
    wall_floor_ms: i64,
    retention_ms: u64,
    next_id: u64,
    entries: Vec<Entry>,
    paused_ids: Vec<u64>,
    manual_paused_ids: Vec<u64>,
    warning_latched: bool,
}
struct State {
    config: QuotaConfig,
    entries: Vec<Entry>,
    logical_ms: u64,
    wall_floor_ms: i64,
    last_mono_ms: u64,
    backward_until_ms: Option<i64>,
    retention_ms: u64,
    next_id: u64,
    paused_ids: std::collections::HashSet<u64>,
    manual_paused_ids: std::collections::HashSet<u64>,
    warning_latched: bool,
    blocked: Option<String>,
}
pub struct VolumeQuota {
    dir: PathBuf,
    clock: Arc<dyn Clock>,
    state: Mutex<State>,
}

impl VolumeQuota {
    pub fn open(dir: &Path) -> Self {
        Self::open_with_clock(dir, Arc::new(SystemClock::default()))
    }
    pub fn open_with_clock(dir: &Path, clock: Arc<dyn Clock>) -> Self {
        let now_wall = clock.wall_ms();
        let now_mono = clock.monotonic_ms();
        let mut config = QuotaConfig::default();
        let mut blocked = None;
        let settings_path = dir.join(SETTINGS_NAME);
        match fs::read(&settings_path) {
            Ok(bytes) => match serde_json::from_slice::<(bool, u64, u64, bool)>(&bytes) {
                Ok((enabled, size_mb, period_hours, warn)) => {
                    let candidate = QuotaConfig {
                        enabled,
                        size_mb,
                        period_hours,
                        warn,
                    };
                    match candidate.validate() {
                        Ok(()) => config = candidate,
                        Err(error) => {
                            blocked = Some(format!(
                                "Configuração da cota inválida; arquivo preservado: {error}"
                            ))
                        }
                    }
                }
                Err(error) => {
                    blocked = Some(format!(
                        "Configuração da cota corrompida; arquivo preservado: {error}"
                    ))
                }
            },
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => {
                blocked = Some(format!(
                    "Configuração da cota não pôde ser lida; arquivo preservado: {error}"
                ))
            }
        }
        let ledger_path = dir.join(LEDGER_NAME);
        let mut logical_ms = now_wall.max(0) as u64;
        let mut wall_floor_ms = now_wall;
        let mut retention_ms = config.window_ms().unwrap_or(0);
        let mut next_id = 1;
        let mut entries = Vec::new();
        let mut paused_ids = std::collections::HashSet::new();
        let mut manual_paused_ids = std::collections::HashSet::new();
        let mut warning_latched = false;
        let mut backward_until_ms = None;
        match fs::read(&ledger_path) {
            Ok(bytes) => match serde_json::from_slice::<PersistedLedger>(&bytes) {
                Ok(saved) if saved.version == 1 && saved.next_id > 0 => {
                    logical_ms = saved.logical_ms;
                    wall_floor_ms = saved.wall_floor_ms;
                    retention_ms = retention_ms.max(saved.retention_ms);
                    next_id = saved.next_id;
                    entries = saved.entries;
                    paused_ids = saved.paused_ids.into_iter().collect();
                    manual_paused_ids = saved.manual_paused_ids.into_iter().collect();
                    warning_latched = saved.warning_latched;
                    if now_wall < wall_floor_ms {
                        backward_until_ms = Some(wall_floor_ms);
                    } else {
                        let elapsed = (now_wall - wall_floor_ms) as u64;
                        logical_ms = logical_ms.saturating_add(elapsed);
                        wall_floor_ms = now_wall;
                    }
                }
                Ok(_) => blocked = Some("Ledger de cota incompatível; arquivo preservado.".into()),
                Err(error) => {
                    blocked = Some(format!(
                        "Ledger de cota corrompido; arquivo preservado: {error}"
                    ))
                }
            },
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => {
                blocked = Some(format!(
                    "Ledger de cota não pôde ser lido; arquivo preservado: {error}"
                ))
            }
        }
        let quota = Self {
            dir: dir.to_owned(),
            clock,
            state: Mutex::new(State {
                config,
                entries,
                logical_ms,
                wall_floor_ms,
                last_mono_ms: now_mono,
                backward_until_ms,
                retention_ms,
                next_id,
                paused_ids,
                manual_paused_ids,
                warning_latched,
                blocked,
            }),
        };
        if quota.error().is_none() {
            let _ = quota.persist_locked();
        }
        quota
    }
    pub fn config(&self) -> QuotaConfig {
        self.state.lock().unwrap().config
    }
    pub fn error(&self) -> Option<String> {
        self.state.lock().unwrap().blocked.clone()
    }
    pub fn paused_ids(&self) -> Vec<u64> {
        self.state
            .lock()
            .unwrap()
            .paused_ids
            .iter()
            .copied()
            .collect()
    }
    pub fn was_manually_started(&self, id: u64) -> bool {
        self.state.lock().unwrap().manual_paused_ids.contains(&id)
    }
    pub fn retain_paused_ids(&self, valid: &std::collections::HashSet<u64>) -> io::Result<()> {
        let mut state = self.state.lock().unwrap();
        state.paused_ids.retain(|id| valid.contains(id));
        state.manual_paused_ids.retain(|id| valid.contains(id));
        self.persist(&mut state)
    }
    pub fn mark_paused(&self, id: u64, manual: bool) -> io::Result<()> {
        let mut state = self.state.lock().unwrap();
        if state.blocked.is_some() {
            return Err(invalid(
                state.blocked.as_deref().unwrap_or("Ledger bloqueado."),
            ));
        }
        let changed = state.paused_ids.insert(id) | (manual && state.manual_paused_ids.insert(id));
        if changed {
            self.persist(&mut state)?;
        }
        Ok(())
    }
    pub fn clear_paused(&self, id: u64) -> io::Result<()> {
        let mut state = self.state.lock().unwrap();
        let changed = state.paused_ids.remove(&id) | state.manual_paused_ids.remove(&id);
        if changed {
            self.persist(&mut state)?;
        }
        Ok(())
    }
    pub fn claim_warning(&self) -> io::Result<bool> {
        let mut state = self.state.lock().unwrap();
        if let Some(error) = &state.blocked {
            return Err(invalid(error));
        }
        self.advance(&mut state);
        self.prune(&mut state);
        let full = state.config.enabled && self.used(&state) >= state.config.byte_limit()?;
        if !full {
            if state.warning_latched {
                state.warning_latched = false;
                self.persist(&mut state)?;
            }
            return Ok(false);
        }
        if state.config.warn && !state.warning_latched {
            state.warning_latched = true;
            self.persist(&mut state)?;
            return Ok(true);
        }
        Ok(false)
    }
    pub fn configure(&self, config: QuotaConfig) -> io::Result<()> {
        config.validate()?;
        let mut state = self.state.lock().unwrap();
        if let Some(error) = &state.blocked {
            return Err(invalid(error));
        }
        let bytes = serde_json::to_vec(&(
            config.enabled,
            config.size_mb,
            config.period_hours,
            config.warn,
        ))
        .map_err(io::Error::other)?;
        atomic_write(&self.dir.join(SETTINGS_NAME), &bytes)?;
        self.advance(&mut state);
        state.retention_ms = state.retention_ms.max(config.window_ms()?);
        state.config = config;
        self.prune(&mut state);
        self.persist(&mut state)
    }
    pub fn status(&self) -> io::Result<QuotaStatus> {
        let mut state = self.state.lock().unwrap();
        if let Some(error) = &state.blocked {
            return Err(invalid(error));
        }
        self.advance(&mut state);
        self.prune(&mut state);
        let used = self.used(&state);
        let limit = state.config.byte_limit()?;
        Ok(QuotaStatus {
            enabled: state.config.enabled,
            used,
            remaining: if state.config.enabled {
                limit.saturating_sub(used)
            } else {
                u64::MAX
            },
            warning: state.config.warn,
            full: state.config.enabled && used >= limit,
        })
    }
    pub fn reserve(self: &Arc<Self>, requested: usize) -> io::Result<Option<QuotaPermit>> {
        let mut state = self.state.lock().unwrap();
        if let Some(error) = &state.blocked {
            return Err(invalid(error));
        }
        self.advance(&mut state);
        self.prune(&mut state);
        if !state.config.enabled {
            return Ok(Some(QuotaPermit {
                owner: None,
                id: 0,
                amount: requested,
                settled: true,
            }));
        }
        let limit = state.config.byte_limit()?;
        let used = self.used(&state);
        let remaining = limit.saturating_sub(used);
        if remaining == 0 {
            return Ok(None);
        }
        let amount = requested.min(remaining.min(usize::MAX as u64) as usize);
        let id = state.next_id;
        state.next_id = state
            .next_id
            .checked_add(1)
            .ok_or_else(|| invalid("Contador do ledger esgotado."))?;
        let at_ms = state.logical_ms;
        state.entries.push(Entry {
            id,
            at_ms,
            bytes: amount as u64,
        });
        self.persist(&mut state)?;
        Ok(Some(QuotaPermit {
            owner: Some(Arc::clone(self)),
            id,
            amount,
            settled: false,
        }))
    }
    fn advance(&self, state: &mut State) {
        let mono = self.clock.monotonic_ms();
        let wall = self.clock.wall_ms();
        let delta = mono.saturating_sub(state.last_mono_ms);
        state.last_mono_ms = mono;
        if let Some(until) = state.backward_until_ms {
            if wall < until {
                return;
            }
            state.backward_until_ms = None;
            state.wall_floor_ms = wall;
            return;
        }
        if wall < state.wall_floor_ms {
            state.backward_until_ms = Some(state.wall_floor_ms);
            return;
        }
        state.logical_ms = state.logical_ms.saturating_add(delta);
        state.wall_floor_ms = state
            .wall_floor_ms
            .saturating_add(delta.min(i64::MAX as u64) as i64);
    }
    fn prune(&self, state: &mut State) {
        let cutoff = state.logical_ms.saturating_sub(state.retention_ms);
        state.entries.retain(|entry| entry.at_ms >= cutoff);
    }
    fn used(&self, state: &State) -> u64 {
        let window = state.config.window_ms().unwrap_or(u64::MAX);
        let cutoff = state.logical_ms.saturating_sub(window);
        state
            .entries
            .iter()
            .filter(|entry| entry.at_ms > cutoff)
            .fold(0u64, |sum, entry| sum.saturating_add(entry.bytes))
    }
    fn settle(&self, id: u64, actual: u64) -> io::Result<()> {
        let mut state = self.state.lock().unwrap();
        if let Some(index) = state.entries.iter().position(|entry| entry.id == id) {
            if actual == 0 {
                state.entries.remove(index);
            } else {
                state.entries[index].bytes = actual;
            }
        }
        self.persist(&mut state)
    }
    fn persist(&self, state: &mut State) -> io::Result<()> {
        if let Err(error) = self.persist_locked_with(state) {
            state.blocked = Some(format!(
                "Ledger de cota não foi salvo; bloqueio preventivo ativo: {error}"
            ));
            return Err(error);
        }
        Ok(())
    }
    fn persist_locked(&self) -> io::Result<()> {
        let mut state = self.state.lock().unwrap();
        self.persist_locked_with(&mut state)
    }
    fn persist_locked_with(&self, state: &State) -> io::Result<()> {
        let saved = PersistedLedger {
            version: 1,
            logical_ms: state.logical_ms,
            wall_floor_ms: state.wall_floor_ms,
            retention_ms: state.retention_ms,
            next_id: state.next_id,
            entries: state.entries.clone(),
            paused_ids: state.paused_ids.iter().copied().collect(),
            manual_paused_ids: state.manual_paused_ids.iter().copied().collect(),
            warning_latched: state.warning_latched,
        };
        atomic_write(
            &self.dir.join(LEDGER_NAME),
            &serde_json::to_vec(&saved).map_err(io::Error::other)?,
        )
    }
}

pub struct QuotaPermit {
    owner: Option<Arc<VolumeQuota>>,
    id: u64,
    pub amount: usize,
    settled: bool,
}
impl QuotaPermit {
    pub fn commit(mut self, actual: usize) -> io::Result<()> {
        if let Some(owner) = self.owner.take() {
            owner.settle(self.id, actual.min(self.amount) as u64)?;
        }
        self.settled = true;
        Ok(())
    }
}
impl Drop for QuotaPermit {
    fn drop(&mut self) {
        if !self.settled {
            if let Some(owner) = self.owner.take() {
                let _ = owner.settle(self.id, 0);
            }
        }
    }
}

fn atomic_write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let dir = path
        .parent()
        .ok_or_else(|| invalid("Caminho de ledger inválido."))?;
    fs::create_dir_all(dir)?;
    let id = TEMP_ID.fetch_add(1, Ordering::Relaxed);
    let temp = dir.join(format!(".quota-{}-{id}.tmp", std::process::id()));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    replace_file(&temp, path)
}
#[cfg(windows)]
fn replace_file(source: &Path, target: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    extern "system" {
        fn MoveFileExW(old: *const u16, new: *const u16, flags: u32) -> i32;
    }
    let old: Vec<u16> = source.as_os_str().encode_wide().chain(Some(0)).collect();
    let new: Vec<u16> = target.as_os_str().encode_wide().chain(Some(0)).collect();
    if unsafe { MoveFileExW(old.as_ptr(), new.as_ptr(), 0x1 | 0x8) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
#[cfg(not(windows))]
fn replace_file(source: &Path, target: &Path) -> io::Result<()> {
    fs::rename(source, target)
}
fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};
    struct FakeClock {
        mono: AtomicU64,
        wall: AtomicI64,
    }
    impl FakeClock {
        fn new() -> Self {
            Self {
                mono: AtomicU64::new(0),
                wall: AtomicI64::new(1_000_000),
            }
        }
        fn advance(&self, ms: u64) {
            self.mono.fetch_add(ms, Ordering::SeqCst);
            self.wall.fetch_add(ms as i64, Ordering::SeqCst);
        }
        fn set_wall(&self, ms: i64) {
            self.wall.store(ms, Ordering::SeqCst);
        }
    }
    impl Clock for FakeClock {
        fn monotonic_ms(&self) -> u64 {
            self.mono.load(Ordering::SeqCst)
        }
        fn wall_ms(&self) -> i64 {
            self.wall.load(Ordering::SeqCst)
        }
    }
    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "flowdm-quota-{name}-{}-{}",
            std::process::id(),
            TEMP_ID.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }
    fn config(size_mb: u64, hours: u64) -> QuotaConfig {
        QuotaConfig {
            enabled: true,
            size_mb,
            period_hours: hours,
            warn: true,
        }
    }
    #[test]
    fn empty_and_corrupt_files_are_distinguished_and_corrupt_original_is_preserved() {
        let dir = temp_dir("load");
        let clock = Arc::new(FakeClock::new());
        let empty = VolumeQuota::open_with_clock(&dir, clock.clone());
        assert!(empty.error().is_none());
        fs::write(dir.join(LEDGER_NAME), b"not-json").unwrap();
        let corrupt = VolumeQuota::open_with_clock(&dir, clock);
        assert!(corrupt.error().is_some());
        assert_eq!(fs::read(dir.join(LEDGER_NAME)).unwrap(), b"not-json");
        let _ = fs::remove_dir_all(dir);
    }
    #[test]
    fn malformed_settings_fail_closed_and_warning_is_latched_until_space_returns() {
        let dir = temp_dir("settings-warning");
        fs::write(dir.join(SETTINGS_NAME), b"{broken").unwrap();
        let bad = VolumeQuota::open_with_clock(&dir, Arc::new(FakeClock::new()));
        assert!(bad.error().is_some());
        assert_eq!(fs::read(dir.join(SETTINGS_NAME)).unwrap(), b"{broken");
        let _ = fs::remove_dir_all(&dir);

        let dir = temp_dir("warning");
        let clock = Arc::new(FakeClock::new());
        let quota = Arc::new(VolumeQuota::open_with_clock(&dir, clock.clone()));
        quota.configure(config(1, 1)).unwrap();
        quota
            .reserve(1_048_576)
            .unwrap()
            .unwrap()
            .commit(1_048_576)
            .unwrap();
        assert!(quota.claim_warning().unwrap());
        assert!(!quota.claim_warning().unwrap());
        clock.advance(3_600_000);
        assert!(!quota.claim_warning().unwrap());
        quota
            .reserve(1_048_576)
            .unwrap()
            .unwrap()
            .commit(1_048_576)
            .unwrap();
        assert!(quota.claim_warning().unwrap());
        let silent_dir = temp_dir("warning-off");
        let silent = Arc::new(VolumeQuota::open_with_clock(
            &silent_dir,
            Arc::new(FakeClock::new()),
        ));
        silent
            .configure(QuotaConfig {
                warn: false,
                ..config(1, 1)
            })
            .unwrap();
        silent
            .reserve(1_048_576)
            .unwrap()
            .unwrap()
            .commit(1_048_576)
            .unwrap();
        assert!(!silent.claim_warning().unwrap());
        let _ = fs::remove_dir_all(silent_dir);
        let _ = fs::remove_dir_all(dir);
    }
    #[test]
    fn config_rejects_zero_and_overflow_without_mutating_saved_config() {
        let dir = temp_dir("config");
        let quota = VolumeQuota::open_with_clock(&dir, Arc::new(FakeClock::new()));
        assert!(quota.configure(config(0, 5)).is_err());
        assert!(quota.configure(config(1, 0)).is_err());
        assert!(quota.configure(config(u64::MAX, 5)).is_err());
        assert!(quota.configure(config(1, u64::MAX)).is_err());
        assert_eq!(quota.config(), QuotaConfig::default());
        assert!(!dir.join(SETTINGS_NAME).exists());
        let _ = fs::remove_dir_all(dir);
    }
    #[test]
    fn exact_budget_is_shared_by_reservations_and_window_expires_slidingly() {
        let dir = temp_dir("window");
        let clock = Arc::new(FakeClock::new());
        let quota = Arc::new(VolumeQuota::open_with_clock(&dir, clock.clone()));
        quota.configure(config(1, 1)).unwrap();
        let limit = 1_048_576usize;
        let first = quota.reserve(limit - 100).unwrap().unwrap();
        assert_eq!(first.amount, limit - 100);
        first.commit(limit - 100).unwrap();
        let second = quota.reserve(500).unwrap().unwrap();
        assert_eq!(second.amount, 100);
        second.commit(100).unwrap();
        assert!(quota.reserve(1).unwrap().is_none());
        clock.advance(3_600_000);
        assert_eq!(quota.status().unwrap().remaining, 1_048_576);
        let _ = fs::remove_dir_all(dir);
    }
    #[test]
    fn changing_config_and_reopening_preserves_consumption_and_clock_guards() {
        let dir = temp_dir("reopen");
        let clock = Arc::new(FakeClock::new());
        let quota = Arc::new(VolumeQuota::open_with_clock(&dir, clock.clone()));
        quota.configure(config(1, 1)).unwrap();
        quota
            .reserve(700_000)
            .unwrap()
            .unwrap()
            .commit(700_000)
            .unwrap();
        quota.configure(config(2, 2)).unwrap();
        assert_eq!(quota.status().unwrap().used, 700_000);
        drop(quota);
        let reopened = Arc::new(VolumeQuota::open_with_clock(&dir, clock.clone()));
        assert_eq!(reopened.status().unwrap().used, 700_000);
        clock.set_wall(900_000);
        assert_eq!(reopened.status().unwrap().used, 700_000);
        clock.advance(100_000);
        assert_eq!(reopened.status().unwrap().used, 700_000);
        clock.advance(7_200_000);
        assert_eq!(reopened.status().unwrap().used, 0);
        let _ = fs::remove_dir_all(dir);
    }
    #[test]
    fn disabling_does_not_clear_history_and_reenable_uses_remaining_window() {
        let dir = temp_dir("toggle");
        let clock = Arc::new(FakeClock::new());
        let quota = Arc::new(VolumeQuota::open_with_clock(&dir, clock));
        quota.configure(config(1, 2)).unwrap();
        quota
            .reserve(500_000)
            .unwrap()
            .unwrap()
            .commit(500_000)
            .unwrap();
        quota
            .configure(QuotaConfig {
                enabled: false,
                ..config(1, 2)
            })
            .unwrap();
        assert!(quota
            .reserve(900_000)
            .unwrap()
            .unwrap()
            .commit(900_000)
            .is_ok());
        quota.configure(config(1, 2)).unwrap();
        assert_eq!(quota.status().unwrap().used, 500_000);
        assert_eq!(quota.status().unwrap().remaining, 548_576);
        let _ = fs::remove_dir_all(dir);
    }
    #[test]
    fn forward_clock_change_does_not_advance_quota_window_during_session() {
        let dir = temp_dir("forward");
        let clock = Arc::new(FakeClock::new());
        let quota = Arc::new(VolumeQuota::open_with_clock(&dir, clock.clone()));
        quota.configure(config(1, 1)).unwrap();
        quota
            .reserve(1_048_576)
            .unwrap()
            .unwrap()
            .commit(1_048_576)
            .unwrap();
        clock.set_wall(1_000_000 + 3_600_000);
        assert!(quota.status().unwrap().full);
        clock.advance(3_600_000);
        assert!(!quota.status().unwrap().full);
        let _ = fs::remove_dir_all(dir);
    }
}

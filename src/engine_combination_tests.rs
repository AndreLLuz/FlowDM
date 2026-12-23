// Regression combinations using the real queue policy, quota ledger and HTTP worker.
use crate::{model::{Download, Status}, queues::QueuePlan, volume_quota::{Clock, QuotaConfig, VolumeQuota}};

const COMBINATION_BUDGET: usize = 1_048_576;

struct CombinationClock(std::sync::atomic::AtomicU64);
impl Clock for CombinationClock {
    fn monotonic_ms(&self) -> u64 { self.0.load(Ordering::Acquire) }
    fn wall_ms(&self) -> i64 { 10_000_000 + self.monotonic_ms() as i64 }
}
impl CombinationClock {
    fn expire(&self) { self.0.fetch_add(3_600_001, Ordering::AcqRel); }
}

struct CombinationFiles(std::path::PathBuf);
impl CombinationFiles {
    fn new(label: &str) -> Self {
        let dir = destination(label);
        fs::create_dir(&dir).unwrap();
        Self(dir)
    }
    fn path(&self, name: &str) -> std::path::PathBuf { self.0.join(name) }
    fn quota(&self, clock: Arc<CombinationClock>) -> Arc<VolumeQuota> {
        let quota = Arc::new(VolumeQuota::open_with_clock(&self.0, clock));
        quota.configure(QuotaConfig { enabled: true, size_mb: 1, period_hours: 1, warn: false }).unwrap();
        quota
    }
}
impl Drop for CombinationFiles {
    fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
}

fn combination_tasks(dir: &Path, urls: &[&str], slots: u8) -> (QueuePlan, Vec<Download>) {
    let mut plan = QueuePlan::new(dir);
    plan.global_concurrency = slots;
    let queue = plan.get_mut(1).unwrap();
    queue.concurrency = slots;
    queue.active = true;
    let downloads = urls.iter().enumerate().map(|(index, url)| {
        let id = index as u64 + 1;
        plan.assign(id, 1);
        let mut d = Download::demo();
        d.id = id;
        d.real = true;
        d.url = url.to_string();
        d.status = Status::Queued;
        d
    }).collect();
    (plan, downloads)
}

// The Win32 entry point performs both checks before it creates a worker.
fn combination_candidates(plan: &QueuePlan, tasks: &[Download], quota: &VolumeQuota) -> Vec<u64> {
    if quota.status().unwrap().full { Vec::new() } else { plan.dispatch_candidates(tasks) }
}

fn combination_body(size: usize) -> Vec<u8> { (0..size).map(|i| (i % 251) as u8).collect() }

fn combination_server(body: Vec<u8>) -> NetworkFixture {
    NetworkFixture::start(move |_, mut socket, request| {
        let range = requested_range(&request, body.len());
        send_network_response(&mut socket, &body, range, body.len(), "\"combination-v1\"");
    })
}

fn combination_worker(fixture: &NetworkFixture, state: TransferState, quota: &Arc<VolumeQuota>, id: u64, rate: u64, delays: [Duration; 3]) -> Worker {
    Worker::from_state_with_delays_and_quota(fixture.url.clone(), state, 1,
        HttpRequestOptions::default(), (rate, 1), delays, Some(quota.clone()), id, false)
}

#[test]
fn combination_quota_queue_global_rate() {
    let files = CombinationFiles::new("combination-rate");
    let clock = Arc::new(CombinationClock(0.into()));
    let quota = files.quota(clock.clone());
    let body = combination_body(COMBINATION_BUDGET + 65_536);
    let first = combination_server(body.clone());
    let second_body = combination_body(65_536);
    let second = combination_server(second_body.clone());
    let (plan, mut tasks) = combination_tasks(&files.0, &[&first.url, &second.url], 1);
    assert_eq!(combination_candidates(&plan, &tasks, &quota), [1]);
    tasks[0].status = Status::Running;
    assert!(combination_candidates(&plan, &tasks, &quota).is_empty());
    let path = files.path("first.bin");
    let started = Instant::now();
    let mut worker = combination_worker(&first, TransferState::new(&path).unwrap(), &quota, 1, 1024 * 1024, short_delays());
    let (result, mut state) = finish(&mut worker);
    assert_eq!(result.unwrap(), TransferOutcome::QuotaPaused);
    assert!(started.elapsed() >= Duration::from_millis(800));
    assert_eq!(state.bytes, COMBINATION_BUDGET as u64);
    let descriptor = state.snapshot_for_recovery(&first.url).unwrap().unwrap();
    crate::transport::save_recovery(&path, &descriptor).unwrap();
    drop(state); // The Windows transfer owns the file handle exclusively.
    assert_eq!(fs::read(crate::transport::part_path_public(&path)).unwrap(), body[..COMBINATION_BUDGET]);
    let state = TransferState::open_recovery(&path, &crate::transport::load_recovery(&path).unwrap()).unwrap();
    tasks[0].status = Status::Paused;
    assert!(combination_candidates(&plan, &tasks, &quota).is_empty());
    assert_eq!(second.requests(), 0);
    assert_eq!(quota.paused_ids(), [1]);
    clock.expire();
    tasks[0].status = Status::Queued;
    assert_eq!(combination_candidates(&plan, &tasks, &quota), [1]);
    tasks[0].status = Status::Running;
    let mut resumed = combination_worker(&first, state, &quota, 1, 1024 * 1024, short_delays());
    assert_eq!(finish(&mut resumed).0.unwrap(), TransferOutcome::Completed);
    assert_eq!(fs::read(&path).unwrap(), body);
    tasks[0].status = Status::Complete;
    assert_eq!(combination_candidates(&plan, &tasks, &quota), [2]);
    let path = files.path("second.bin");
    let mut next = combination_worker(&second, TransferState::new(&path).unwrap(), &quota, 2, 1024 * 1024, short_delays());
    assert_eq!(finish(&mut next).0.unwrap(), TransferOutcome::Completed);
    assert_eq!(fs::read(path).unwrap(), second_body);
    assert_eq!(quota.status().unwrap().used, 131_072);
}

#[test]
fn combination_retry_when_other_task_fills_quota() {
    let files = CombinationFiles::new("combination-retry");
    let clock = Arc::new(CombinationClock(0.into()));
    let quota = files.quota(clock.clone());
    let body = combination_body(262_144);
    let expected = body.clone();
    let first = NetworkFixture::start(move |index, mut socket, request| {
        if index == 0 { send_network_response(&mut socket, &body, None, 65_536, "\"retry-quota\""); }
        else {
            let range = requested_range(&request, body.len());
            assert_eq!(range, Some((65_536, body.len()-1)));
            send_network_response(&mut socket, &body, range, body.len(), "\"retry-quota\"");
        }
    });
    let second = combination_server(combination_body(COMBINATION_BUDGET));
    let (plan, mut tasks) = combination_tasks(&files.0, &[&first.url, &second.url, &second.url], 2);
    assert_eq!(combination_candidates(&plan, &tasks, &quota), [1, 2]);
    tasks[0].status = Status::Running;
    tasks[1].status = Status::Running;
    let path = files.path("retry.bin");
    let mut retry = combination_worker(&first, TransferState::new(&path).unwrap(), &quota, 1, 0, [Duration::from_secs(8); 3]);
    let deadline = Instant::now() + Duration::from_secs(5);
    while !retry.control.retry_waiting.load(Ordering::Acquire) {
        assert!(Instant::now() < deadline, "retry did not enter its wait");
        thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(quota.status().unwrap().used, 65_536);
    assert!(combination_candidates(&plan, &tasks, &quota).is_empty());
    let mut other = combination_worker(&second, TransferState::new(&files.path("other.bin")).unwrap(), &quota, 2, 0, short_delays());
    let (result, other_state) = finish(&mut other);
    assert_eq!(result.unwrap(), TransferOutcome::QuotaPaused);
    let (result, retry_state) = finish(&mut retry);
    assert_eq!(result.unwrap(), TransferOutcome::QuotaPaused);
    assert_eq!(first.requests(), 1);
    assert_eq!(retry_state.bytes, 65_536);
    assert_eq!(retry_state.bytes + other_state.bytes, COMBINATION_BUDGET as u64);
    assert!(quota.status().unwrap().full);
    clock.expire();
    let mut resumed = combination_worker(&first, retry_state, &quota, 1, 0, short_delays());
    assert_eq!(finish(&mut resumed).0.unwrap(), TransferOutcome::Completed);
    assert_eq!(fs::read(path).unwrap(), expected);
    assert_eq!(quota.status().unwrap().used, 262_144 - 65_536);
}

#[test]
fn combination_definitive_error_releases_slot_but_quota_blocks_network() {
    let files = CombinationFiles::new("combination-error");
    let clock = Arc::new(CombinationClock(0.into()));
    let quota = files.quota(clock.clone());
    let (entered, wait_entered) = std::sync::mpsc::channel();
    let (release, wait_release) = std::sync::mpsc::channel();
    let gate = std::sync::Mutex::new(wait_release);
    let failing = NetworkFixture::start(move |_, mut socket, _| {
        entered.send(()).unwrap();
        gate.lock().unwrap().recv_timeout(Duration::from_secs(5)).unwrap();
        socket.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
    });
    let pending_body = combination_body(32_768);
    let pending = combination_server(pending_body.clone());
    let (plan, mut tasks) = combination_tasks(&files.0, &[&failing.url, &pending.url], 1);
    tasks[0].status = Status::Running;
    let mut bad = Worker::from_state_with_delays_and_quota(failing.url.clone(),
        TransferState::new(&files.path("bad.bin")).unwrap(), 4,
        HttpRequestOptions::default(), (0, 1), short_delays(), Some(quota.clone()), 1, false);
    wait_entered.recv_timeout(Duration::from_secs(5)).unwrap();
    // Settle the budget while the server is waiting, before emitting the definitive 404.
    quota.reserve(COMBINATION_BUDGET).unwrap().unwrap().commit(COMBINATION_BUDGET).unwrap();
    release.send(()).unwrap();
    assert!(finish(&mut bad).0.is_err());
    tasks[0].status = Status::Error;
    assert!(plan.slot_available(2, &tasks));
    assert!(combination_candidates(&plan, &tasks, &quota).is_empty());
    assert_eq!(pending.requests(), 0);
    // Even if a caller reaches the worker while the quota is full, no HTTP
    // request may be issued. ID zero leaves the pending task's ledger untouched.
    let mut blocked = combination_worker(&pending, TransferState::new(&files.path("blocked.bin")).unwrap(), &quota, 0, 0, short_delays());
    let (blocked_result, blocked_state) = finish(&mut blocked);
    assert_eq!(blocked_result.unwrap(), TransferOutcome::QuotaPaused);
    assert_eq!(blocked_state.bytes, 0);
    assert_eq!(pending.requests(), 0);
    clock.expire();
    assert_eq!(combination_candidates(&plan, &tasks, &quota), [2]);
    tasks[1].status = Status::Running;
    let path = files.path("pending.bin");
    let mut next = combination_worker(&pending, TransferState::new(&path).unwrap(), &quota, 2, 0, short_delays());
    assert_eq!(finish(&mut next).0.unwrap(), TransferOutcome::Completed);
    tasks[1].status = Status::Complete;
    assert_eq!(pending.requests(), 2); // One range probe and one body request.
    assert_eq!(failing.requests(), 1);
    assert_eq!(fs::read(path).unwrap(), pending_body);
    assert!(combination_candidates(&plan, &tasks, &quota).is_empty());
}

#[test]
fn combination_server_exception_segmented_retry() {
    let files = CombinationFiles::new("combination-exception");
    let body = combination_body(262_144);
    let expected = body.clone();
    let failed = AtomicBool::new(false);
    let fixture = NetworkFixture::start(move |_, mut socket, request| {
        let range = requested_range(&request, body.len()).unwrap();
        if range == (0, 0) { send_network_response(&mut socket, &body, Some(range), 1, "\"exception-v1\""); return; }
        assert!(range.1 < body.len());
        let length = if range.0 == 0 && !failed.swap(true, Ordering::AcqRel) { 16_384 } else { range.1-range.0+1 };
        if range.0 > 0 && range.0 < 65_536 { assert_eq!(range.0, 16_384); }
        send_network_response(&mut socket, &body, Some(range), length, "\"exception-v1\"");
    });
    let rules = vec![("http://127.0.0.1".to_owned(), 4)];
    let cap = crate::server_connections::connection_limit(&rules, &fixture.url, 32);
    assert_eq!(cap, 4);
    let path = files.path("exception.bin");
    let mut worker = network_worker(&fixture, &path, cap, short_delays());
    let (result, state) = finish(&mut worker);
    assert_eq!(result.unwrap(), TransferOutcome::Completed);
    assert_eq!(state.segment_snapshot().0[..4], [65_536; 4]);
    assert!(state.segment_snapshot().0[4..].iter().all(|&n| n == 0));
    assert_eq!(fs::read(path).unwrap(), expected);
    assert!(fixture.requests() >= 6 && fixture.requests() <= 9);
}

#[test]
fn combination_reopen_distinguishes_manual_pause_from_quota_pause() {
    let files = CombinationFiles::new("combination-reopen");
    let clock = Arc::new(CombinationClock(0.into()));
    let quota = files.quota(clock.clone());
    let fixture = combination_server(combination_body(COMBINATION_BUDGET + 65_536));
    let manual_fixture = NetworkFixture::start(move |_, mut socket, _| {
        let body = combination_body(262_144);
        send_network_response(&mut socket, &body, None, 16_384, "\"manual-v1\"");
    });
    let (mut plan, mut tasks) = combination_tasks(&files.0, &[&fixture.url, &manual_fixture.url], 1);
    plan.get_mut(1).unwrap().start_on_launch = true;
    let manual_path = files.path("manual.bin");
    let mut manual = combination_worker(&manual_fixture, TransferState::new(&manual_path).unwrap(), &quota, 2, 0, RETRY_DELAYS);
    let deadline = Instant::now() + Duration::from_secs(5);
    while !manual.control.retry_waiting.load(Ordering::Acquire) {
        assert!(Instant::now() < deadline);
        thread::sleep(Duration::from_millis(2));
    }
    manual.control.pause();
    let (outcome, mut manual_state) = finish(&mut manual);
    assert_eq!(outcome.unwrap(), TransferOutcome::Paused);
    assert_eq!(manual_state.bytes, 16_384);
    let manual_descriptor = manual_state.snapshot_for_recovery(&manual_fixture.url).unwrap().unwrap();
    crate::transport::save_recovery(&manual_path, &manual_descriptor).unwrap();
    drop(manual_state);
    let quota_path = files.path("quota.bin");
    let mut worker = combination_worker(&fixture, TransferState::new(&quota_path).unwrap(), &quota, 1, 0, short_delays());
    let (outcome, mut quota_state) = finish(&mut worker);
    assert_eq!(outcome.unwrap(), TransferOutcome::QuotaPaused);
    assert_eq!(quota_state.bytes, (COMBINATION_BUDGET - 16_384) as u64);
    let descriptor = quota_state.snapshot_for_recovery(&fixture.url).unwrap().unwrap();
    crate::transport::save_recovery(&quota_path, &descriptor).unwrap();
    drop(quota_state);
    for (index, path) in [quota_path, manual_path].iter().enumerate() {
        let state = TransferState::open_recovery(path, &crate::transport::load_recovery(path).unwrap()).unwrap();
        (tasks[index].parts, tasks[index].segment_lengths) = state.segment_snapshot();
    }
    tasks[0].status = Status::Paused;
    tasks[0].pause_reason = crate::model::PauseReason::Quota;
    tasks[1].status = Status::Paused;
    crate::queues::write_plan(&files.0, &plan).unwrap();
    drop(quota);
    let reopened = VolumeQuota::open_with_clock(&files.0, clock.clone());
    let mut restored_plan = crate::queues::read_plan(&files.0).unwrap();
    restored_plan.get_mut(1).unwrap().active = true;
    assert_eq!(reopened.paused_ids(), [1]);
    assert!(reopened.status().unwrap().full);
    assert!(!restored_plan.prepare_startup(&mut tasks, false));
    assert_eq!(tasks[0].status, Status::Paused);
    clock.expire();
    assert!(restored_plan.prepare_startup(&mut tasks, true));
    assert_eq!(combination_candidates(&restored_plan, &tasks, &reopened), [1]);
    assert_eq!(tasks[1].status, Status::Paused, "manual pause must survive opt-in startup");
}

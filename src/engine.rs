//! UI independent worker wrapper for a single transport transfer.
use crate::transport::{
    run_transfer_attempt, transient_network_error, HttpRequestOptions, TransferControl,
    TransferOutcome, TransferState,
};
use std::{
    io,
    path::Path,
    sync::{
        mpsc::{self, Receiver, Sender},
        Arc,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
const RETRY_DELAYS: [Duration; 3] = [
    Duration::from_secs(2),
    Duration::from_secs(5),
    Duration::from_secs(10),
];

#[derive(Debug)]
pub enum Event {
    Snapshot {
        #[cfg(test)]
        bytes: u64,
        total: Option<u64>,
        segments: [u64; 32],
        segment_lengths: [u64; 32],
    },
    RateWindowReset,
    Finished {
        result: io::Result<TransferOutcome>,
        state: TransferState,
    },
}

pub struct Worker {
    pub events: Receiver<Event>,
    pub control: Arc<TransferControl>,
    join: Option<JoinHandle<()>>,
}
impl Worker {
    #[cfg(test)]
    pub fn start(url: String, destination: &Path) -> io::Result<Self> {
        Self::start_with_connections(url, destination, 8)
    }
    #[cfg(test)]
    pub fn start_with_connections(
        url: String,
        destination: &Path,
        connections: u8,
    ) -> io::Result<Self> {
        Self::start_with_options(url, destination, connections, HttpRequestOptions::default())
    }
    #[cfg(test)]
    pub fn start_with_options(
        url: String,
        destination: &Path,
        connections: u8,
        options: HttpRequestOptions,
    ) -> io::Result<Self> {
        Self::start_with_options_and_rate(url, destination, connections, options, (0, 1))
    }
    #[cfg(test)]
    pub fn start_with_options_and_rate(
        url: String,
        destination: &Path,
        connections: u8,
        options: HttpRequestOptions,
        rate: (u64, u64),
    ) -> io::Result<Self> {
        options.validate(&url)?;
        let state = TransferState::new(destination)?;
        Ok(Self::from_state(url, state, connections, options, rate))
    }
    pub fn start_with_quota(
        url: String,
        destination: &Path,
        connections: u8,
        options: HttpRequestOptions,
        rate: (u64, u64),
        quota: Arc<crate::volume_quota::VolumeQuota>,
        task_id: u64,
        manual: bool,
    ) -> io::Result<Self> {
        options.validate(&url)?;
        let state = TransferState::new(destination)?;
        Ok(Self::from_state_with_quota(
            url,
            state,
            connections,
            options,
            rate,
            quota,
            task_id,
            manual,
        ))
    }
    pub fn start_with_quota_and_save_options(
        url: String,
        destination: &Path,
        temporary_directory: &Path,
        use_server_creation_date: bool,
        connections: u8,
        options: HttpRequestOptions,
        rate: (u64, u64),
        quota: Arc<crate::volume_quota::VolumeQuota>,
        task_id: u64,
        manual: bool,
    ) -> io::Result<Self> {
        options.validate(&url)?;
        let mut state =
            TransferState::new_in_temporary_directory(destination, temporary_directory)?;
        state.set_server_creation_date_enabled(use_server_creation_date);
        Ok(Self::from_state_with_quota(
            url,
            state,
            connections,
            options,
            rate,
            quota,
            task_id,
            manual,
        ))
    }
    #[cfg(test)]
    pub fn resume(url: String, state: TransferState) -> Self {
        Self::resume_with_connections(url, state, 8)
    }
    #[cfg(test)]
    pub fn resume_with_connections(url: String, state: TransferState, connections: u8) -> Self {
        Self::resume_with_options(url, state, connections, HttpRequestOptions::default())
    }
    #[cfg(test)]
    pub fn resume_with_options(
        url: String,
        state: TransferState,
        connections: u8,
        options: HttpRequestOptions,
    ) -> Self {
        Self::resume_with_options_and_rate(url, state, connections, options, (0, 1))
    }
    #[cfg(test)]
    pub fn resume_with_options_and_rate(
        url: String,
        state: TransferState,
        connections: u8,
        options: HttpRequestOptions,
        rate: (u64, u64),
    ) -> Self {
        Self::from_state(url, state, connections, options, rate)
    }
    pub fn resume_with_quota(
        url: String,
        state: TransferState,
        connections: u8,
        options: HttpRequestOptions,
        rate: (u64, u64),
        quota: Arc<crate::volume_quota::VolumeQuota>,
        task_id: u64,
        manual: bool,
    ) -> Self {
        Self::from_state_with_quota(
            url,
            state,
            connections,
            options,
            rate,
            quota,
            task_id,
            manual,
        )
    }
    pub fn resume_with_quota_and_save_options(
        url: String,
        mut state: TransferState,
        use_server_creation_date: bool,
        connections: u8,
        options: HttpRequestOptions,
        rate: (u64, u64),
        quota: Arc<crate::volume_quota::VolumeQuota>,
        task_id: u64,
        manual: bool,
    ) -> Self {
        state.set_server_creation_date_enabled(use_server_creation_date);
        Self::from_state_with_quota(
            url,
            state,
            connections,
            options,
            rate,
            quota,
            task_id,
            manual,
        )
    }
    #[cfg(test)]
    fn from_state(
        url: String,
        state: TransferState,
        connections: u8,
        options: HttpRequestOptions,
        rate: (u64, u64),
    ) -> Self {
        Self::from_state_with_delays(url, state, connections, options, rate, RETRY_DELAYS)
    }
    fn from_state_with_quota(
        url: String,
        state: TransferState,
        connections: u8,
        options: HttpRequestOptions,
        rate: (u64, u64),
        quota: Arc<crate::volume_quota::VolumeQuota>,
        task_id: u64,
        manual: bool,
    ) -> Self {
        Self::from_state_with_delays_and_quota(
            url,
            state,
            connections,
            options,
            rate,
            RETRY_DELAYS,
            Some(quota),
            task_id,
            manual,
        )
    }
    #[cfg(test)]
    fn from_state_with_delays(
        url: String,
        state: TransferState,
        connections: u8,
        options: HttpRequestOptions,
        rate: (u64, u64),
        delays: [Duration; 3],
    ) -> Self {
        Self::from_state_with_delays_and_quota(
            url,
            state,
            connections,
            options,
            rate,
            delays,
            None,
            0,
            false,
        )
    }
    fn from_state_with_delays_and_quota(
        url: String,
        state: TransferState,
        connections: u8,
        options: HttpRequestOptions,
        rate: (u64, u64),
        delays: [Duration; 3],
        quota: Option<Arc<crate::volume_quota::VolumeQuota>>,
        task_id: u64,
        manual: bool,
    ) -> Self {
        let (tx, rx) = mpsc::channel();
        let control = Arc::new(TransferControl::with_request_options(options));
        control.set_rate_limit_ratio(rate.0, rate.1);
        if let Some(quota) = quota {
            control.set_volume_quota(quota, task_id, manual);
        }
        let worker_control = Arc::clone(&control);
        let join =
            thread::spawn(move || run_worker(url, state, worker_control, tx, connections, delays));
        Self {
            events: rx,
            control,
            join: Some(join),
        }
    }
    /// Join only after `is_finished()`; the worker's final event owns its transport state.
    pub fn is_finished(&self) -> bool {
        self.join.as_ref().is_none_or(JoinHandle::is_finished)
    }
    pub fn join(&mut self) -> thread::Result<()> {
        self.join.take().map_or(Ok(()), JoinHandle::join)
    }
}
fn run_worker(
    url: String,
    mut state: TransferState,
    control: Arc<TransferControl>,
    tx: Sender<Event>,
    connections: u8,
    delays: [Duration; 3],
) {
    let mut last = std::time::Instant::now() - std::time::Duration::from_secs(1);
    let mut retries = 0;
    let mut result = loop {
        match control.pause_for_quota_if_full() {
            Ok(true) => break state.sync_partial().map(|_| TransferOutcome::QuotaPaused),
            Ok(false) => {}
            Err(error) => break Err(error),
        }
        let result = run_transfer_attempt(
            &url,
            &mut state,
            control.clone(),
            connections,
            retries > 0,
            |_bytes, total, segments, segment_lengths| {
                if last.elapsed() >= std::time::Duration::from_millis(100) {
                    let _ = tx.send(Event::Snapshot {
                        #[cfg(test)]
                        bytes: _bytes,
                        total,
                        segments,
                        segment_lengths,
                    });
                    last = std::time::Instant::now();
                }
            },
        );
        let Err(error) = result else {
            break result;
        };
        if !transient_network_error(&error) {
            break Err(error);
        }
        if let Some(outcome) = control.stopped() {
            break state.sync_partial().map(|_| outcome);
        }
        if !state.can_retry_network(&url) {
            break Err(error);
        }
        if retries == delays.len() {
            break Err(io::Error::other(format!(
                "Tentativas automáticas esgotadas; é possível iniciar novamente. {error}"
            )));
        }
        if let Err(error) = state.sync_partial() {
            break Err(error);
        }
        let _ = tx.send(Event::RateWindowReset);
        let deadline = Instant::now() + delays[retries];
        #[cfg(test)]
        control
            .retry_waiting
            .store(true, std::sync::atomic::Ordering::Release);
        let mut quota_error = None;
        while let Some(remaining) = deadline.checked_duration_since(Instant::now()) {
            if control.stopped().is_some() {
                break;
            }
            match control.pause_for_quota_if_full() {
                Ok(true) => break,
                Ok(false) => {}
                Err(error) => {
                    quota_error = Some(error);
                    break;
                }
            }
            thread::sleep(remaining.min(Duration::from_millis(20)));
        }
        #[cfg(test)]
        control
            .retry_waiting
            .store(false, std::sync::atomic::Ordering::Release);
        if let Some(error) = quota_error {
            break Err(error);
        }
        if let Some(outcome) = control.stopped() {
            break Ok(outcome);
        }
        // Start a fresh measurement origin after idle retry time has elapsed.
        let _ = tx.send(Event::RateWindowReset);
        retries += 1;
    };
    if matches!(result, Ok(TransferOutcome::Cancelled)) {
        let (segments, segment_lengths) = state.segment_snapshot();
        let _ = tx.send(Event::Snapshot {
            #[cfg(test)]
            bytes: state.bytes,
            total: state.total,
            segments,
            segment_lengths,
        });
        if let Err(e) = state.discard_partial() {
            result = Err(e);
        }
    }
    let _ = tx.send(Event::Finished { result, state });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        io::{Read, Write},
        net::TcpListener,
        time::{Duration, SystemTime, UNIX_EPOCH},
    };
    include!("engine_network_tests.rs");

    fn finish(worker: &mut Worker) -> (io::Result<TransferOutcome>, TransferState) {
        loop {
            match worker
                .events
                .recv_timeout(Duration::from_secs(10))
                .expect("worker timeout")
            {
                Event::Snapshot { .. } | Event::RateWindowReset => {}
                Event::Finished { result, state } => {
                    worker.join().unwrap();
                    return (result, state);
                }
            }
        }
    }
    fn destination(label: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!(
            "fluxodm-worker-{label}-{}.bin",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ))
    }
    fn serve_one_transfer(listener: TcpListener, body: Vec<u8>) -> JoinHandle<()> {
        thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut request = Vec::new();
            let mut byte = [0u8; 1];
            while !request.ends_with(b"\r\n\r\n") {
                socket.read_exact(&mut byte).unwrap();
                request.push(byte[0]);
            }
            let request = String::from_utf8(request).unwrap();
            let start = request
                .lines()
                .find_map(|line| {
                    line.strip_prefix("Range: bytes=")
                        .and_then(|range| range.split('-').next())
                        .and_then(|value| value.parse::<usize>().ok())
                })
                .unwrap_or(0);
            let status = if start > 0 { 206 } else { 200 };
            let range = if start > 0 {
                format!(
                    "Content-Range: bytes {start}-{}/{}\r\n",
                    body.len() - 1,
                    body.len()
                )
            } else {
                String::new()
            };
            write!(socket,
                "HTTP/1.1 {status} OK\r\nContent-Length: {}\r\nETag: \"worker-v1\"\r\n{range}Connection: close\r\n\r\n",
                body.len() - start,
            ).unwrap();
            for chunk in body[start..].chunks(1024) {
                if socket.write_all(chunk).is_err() {
                    break;
                }
                thread::sleep(Duration::from_millis(2));
            }
        })
    }
    #[test]
    fn cancel_while_pause_is_pending_removes_owned_partial_and_preserves_final_file() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/cancel-pause", listener.local_addr().unwrap());
        let expected: Vec<u8> = (0..1_048_576).map(|n| (n % 251) as u8).collect();
        let server = serve_one_transfer(listener, expected);
        let dest = destination("cancel-pause");
        let mut worker = Worker::start_with_connections(url, &dest, 1).unwrap();
        loop {
            match worker.events.recv_timeout(Duration::from_secs(5)).unwrap() {
                Event::Snapshot { bytes, .. } if bytes > 0 => {
                    worker.control.pause();
                    // The final path appears after startup validation, while the pause is pending.
                    fs::write(&dest, b"preserve existing destination").unwrap();
                    worker.control.cancel();
                    break;
                }
                _ => {}
            }
        }
        let (result, state) = finish(&mut worker);
        assert_eq!(result.unwrap(), TransferOutcome::Cancelled);
        assert_eq!(state.bytes, 0);
        assert!(!crate::transport::part_path_public(&dest).exists());
        assert!(!crate::transport::resume_path(&dest).exists());
        assert_eq!(fs::read(&dest).unwrap(), b"preserve existing destination");
        server.join().unwrap();
        fs::remove_file(dest).unwrap();
    }
    #[test]
    fn cancel_during_resumed_transfer_removes_part_and_recovery_descriptor() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let first_url = format!(
            "http://{}/cancel-resume-first",
            listener.local_addr().unwrap()
        );
        let expected: Vec<u8> = (0..1_048_576).map(|n| (n % 251) as u8).collect();
        let dest = destination("cancel-resume");
        let first_server = serve_one_transfer(listener, expected.clone());
        let control = Arc::new(TransferControl::new());
        let mut pause_requested = false;
        let (outcome, mut state) = crate::transport::run_transfer(
            &first_url,
            TransferState::new(&dest).unwrap(),
            control.clone(),
            |bytes, _| {
                if bytes > 0 && !pause_requested {
                    pause_requested = true;
                    control.pause();
                }
            },
        )
        .unwrap();
        assert_eq!(outcome, TransferOutcome::Paused);
        assert!(pause_requested && state.bytes > 0);
        first_server.join().unwrap();
        let prefix = state.bytes;
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!(
            "http://{}/cancel-resume-second",
            listener.local_addr().unwrap()
        );
        let server = serve_one_transfer(listener, expected);
        let descriptor = state.snapshot_for_recovery(&url).unwrap().unwrap();
        crate::transport::save_recovery(&dest, &descriptor).unwrap();
        let mut worker = Worker::resume_with_connections(url, state, 1);
        loop {
            match worker.events.recv_timeout(Duration::from_secs(5)).unwrap() {
                Event::Snapshot { bytes, .. } if bytes > prefix => {
                    worker.control.cancel();
                    break;
                }
                _ => {}
            }
        }
        let (result, state) = finish(&mut worker);
        assert_eq!(result.unwrap(), TransferOutcome::Cancelled);
        assert_eq!(state.bytes, 0);
        assert!(!crate::transport::part_path_public(&dest).exists());
        assert!(!crate::transport::resume_path(&dest).exists());
        assert!(!dest.exists());
        server.join().unwrap();
    }
    #[test]
    fn worker_pauses_then_resumes_exact_bytes() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/test", listener.local_addr().unwrap());
        let server = thread::spawn(move || {
            for attempt in 0..2 {
                let (mut socket, _) = listener.accept().unwrap();
                socket
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .unwrap();
                let mut request = Vec::new();
                let mut byte = [0];
                while !request.ends_with(b"\r\n\r\n") {
                    socket.read_exact(&mut byte).unwrap();
                    request.push(byte[0]);
                }
                let request = String::from_utf8(request).unwrap();
                let start = if attempt == 0 {
                    0
                } else {
                    assert!(request.contains("If-Range: \"worker-v1\""));
                    request
                        .lines()
                        .find_map(|line| line.strip_prefix("Range: bytes="))
                        .unwrap()
                        .trim_end_matches('-')
                        .parse::<usize>()
                        .unwrap()
                };
                let total = 1048576;
                let range = if start > 0 {
                    format!("Content-Range: bytes {}-{}/{}\r\n", start, total - 1, total)
                } else {
                    String::new()
                };
                write!(socket, "HTTP/1.1 {} OK\r\nContent-Length: {}\r\nETag: \"worker-v1\"\r\n{}Connection: close\r\n\r\n",
                    if start > 0 {206} else {200}, total-start,range).unwrap();
                for offset in (start..total).step_by(1024) {
                    let bytes: Vec<u8> = (offset..(offset + 1024).min(total))
                        .map(|n| (n % 251) as u8)
                        .collect();
                    if socket.write_all(&bytes).is_err() {
                        break;
                    }
                    thread::sleep(Duration::from_millis(5));
                }
            }
        });
        let dest = destination("resume");
        let mut worker = Worker::start(url.clone(), &dest).unwrap();
        loop {
            if let Event::Snapshot { bytes, .. } =
                worker.events.recv_timeout(Duration::from_secs(5)).unwrap()
            {
                if bytes > 0 {
                    worker.control.pause();
                    break;
                }
            }
        }
        let (result, state) = finish(&mut worker);
        assert_eq!(result.unwrap(), TransferOutcome::Paused);
        assert!(state.bytes > 0 && state.bytes < 1048576);
        assert!(!dest.exists());
        let mut worker = Worker::resume(url, state);
        let (result, state) = finish(&mut worker);
        assert_eq!(result.unwrap(), TransferOutcome::Completed);
        assert_eq!(state.bytes, 1048576);
        assert_eq!(
            fs::read(&dest).unwrap(),
            (0..1048576).map(|n| (n % 251) as u8).collect::<Vec<_>>()
        );
        server.join().unwrap();
        fs::remove_file(dest).unwrap();
    }
    #[test]
    fn worker_completes_without_content_length() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/unknown", listener.local_addr().unwrap());
        let server = thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let mut request = [0; 4096];
            socket.read(&mut request).unwrap();
            socket
                .write_all(b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\nunknown-body")
                .unwrap();
        });
        let dest = destination("unknown");
        let mut worker = Worker::start(url, &dest).unwrap();
        let (result, state) = finish(&mut worker);
        assert_eq!(result.unwrap(), TransferOutcome::Completed);
        assert_eq!(state.total, None);
        assert_eq!(state.bytes, 12);
        assert_eq!(fs::read(&dest).unwrap(), b"unknown-body");
        server.join().unwrap();
        fs::remove_file(dest).unwrap();
    }
}

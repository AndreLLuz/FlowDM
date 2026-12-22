//! UI independent worker wrapper for a single transport transfer.
use crate::transport::{
    run_transfer_auto_into_with_connections, HttpRequestOptions, TransferControl, TransferOutcome, TransferState,
};
use std::{
    io,
    path::Path,
    sync::{
        mpsc::{self, Receiver, Sender},
        Arc,
    },
    thread::{self, JoinHandle},
};

#[derive(Debug)]
pub enum Event {
    Snapshot {
        bytes: u64,
        total: Option<u64>,
        segments: [u64; 32],
        segment_lengths: [u64; 32],
    },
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
    pub fn start(url: String, destination: &Path) -> io::Result<Self> {
        Self::start_with_connections(url, destination, 8)
    }
    pub fn start_with_connections(
        url: String,
        destination: &Path,
        connections: u8,
    ) -> io::Result<Self> {
        Self::start_with_options(url, destination, connections, HttpRequestOptions::default())
    }
    pub fn start_with_options(url: String, destination: &Path, connections: u8, options: HttpRequestOptions) -> io::Result<Self> {
        Self::start_with_options_and_rate(url, destination, connections, options, (0, 1))
    }
    pub fn start_with_options_and_rate(url: String, destination: &Path, connections: u8, options: HttpRequestOptions, rate: (u64, u64)) -> io::Result<Self> {
        options.validate(&url)?;
        let state = TransferState::new(destination)?;
        Ok(Self::from_state(url, state, connections, options, rate))
    }
    pub fn resume(url: String, state: TransferState) -> Self {
        Self::resume_with_connections(url, state, 8)
    }
    pub fn resume_with_connections(url: String, state: TransferState, connections: u8) -> Self {
        Self::resume_with_options(url, state, connections, HttpRequestOptions::default())
    }
    pub fn resume_with_options(url: String, state: TransferState, connections: u8, options: HttpRequestOptions) -> Self {
        Self::resume_with_options_and_rate(url, state, connections, options, (0, 1))
    }
    pub fn resume_with_options_and_rate(url: String, state: TransferState, connections: u8, options: HttpRequestOptions, rate: (u64, u64)) -> Self {
        Self::from_state(url, state, connections, options, rate)
    }
    fn from_state(url: String, state: TransferState, connections: u8, options: HttpRequestOptions, rate: (u64, u64)) -> Self {
        let (tx, rx) = mpsc::channel();
        let control = Arc::new(TransferControl::with_request_options(options));
        control.set_rate_limit_ratio(rate.0, rate.1);
        let worker_control = Arc::clone(&control);
        let join = thread::spawn(move || run_worker(url, state, worker_control, tx, connections));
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
) {
    let mut last = std::time::Instant::now() - std::time::Duration::from_secs(1);
    let mut result = run_transfer_auto_into_with_connections(
        &url,
        &mut state,
        control,
        connections,
        |bytes, total, segments, segment_lengths| {
            if last.elapsed() >= std::time::Duration::from_millis(100) {
                let _ = tx.send(Event::Snapshot {
                    bytes,
                    total,
                    segments,
                    segment_lengths,
                });
                last = std::time::Instant::now();
            }
        },
    );
    if matches!(result, Ok(TransferOutcome::Cancelled)) {
        let (segments, segment_lengths) = state.segment_snapshot();
        let _ = tx.send(Event::Snapshot {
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

    fn finish(worker: &mut Worker) -> (io::Result<TransferOutcome>, TransferState) {
        loop {
            match worker
                .events
                .recv_timeout(Duration::from_secs(10))
                .expect("worker timeout")
            {
                Event::Snapshot { .. } => {}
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

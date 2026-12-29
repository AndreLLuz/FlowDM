//! Servico limitado de consultas de metadados em segundo plano.
//!
//! Mantem um numero fixo de workers, uma unica consulta ativa por URL
//! (single-flight), debounce por solicitacao, cancelamento por janela/geracao,
//! cache curto por URL normalizada (incluindo a query string) e fila limitada.
//! A interface conversa apenas por mensagens; nenhuma thread de fundo toca o
//! estado da UI.
#![allow(dead_code)]

use crate::http_filename::DestinationState;
use crate::http_metadata::{
    normalize_probe_url, probe_http_metadata, resolve_filename, HttpMetadata, MetadataError,
    MetadataOptions,
};
use std::{
    collections::HashMap,
    panic::{catch_unwind, AssertUnwindSafe},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError},
        Arc, Mutex,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

/// Assinatura da sonda real ou de um substituto deterministico nos testes.
pub type Probe =
    Arc<dyn Fn(&str, &AtomicBool) -> Result<HttpMetadata, MetadataError> + Send + Sync>;

#[derive(Debug, Clone)]
pub struct ServiceConfig {
    pub workers: usize,
    pub max_concurrent: usize,
    pub max_pending_jobs: usize,
    pub cache_ttl: Duration,
    pub max_cache_entries: usize,
    pub default_debounce: Duration,
}

impl Default for ServiceConfig {
    fn default() -> Self {
        Self {
            workers: 2,
            max_concurrent: 2,
            max_pending_jobs: 64,
            cache_ttl: Duration::from_secs(30),
            max_cache_entries: 64,
            default_debounce: Duration::from_millis(500),
        }
    }
}

#[derive(Debug, Clone)]
pub struct MetadataRequest {
    pub key: u64,
    pub generation: u64,
    pub url: String,
    pub provided_filename: Option<String>,
    pub destination: DestinationState,
    pub delay: Option<Duration>,
}

impl MetadataRequest {
    pub fn automatic(key: u64, generation: u64, url: impl Into<String>) -> Self {
        Self {
            key,
            generation,
            url: url.into(),
            provided_filename: None,
            destination: DestinationState::Automatic,
            delay: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MetadataOutcome {
    Resolved {
        filename: String,
        metadata: HttpMetadata,
        from_cache: bool,
    },
    NoFilename {
        metadata: HttpMetadata,
        from_cache: bool,
    },
    Failed(MetadataError),
    SkippedManual,
}

impl MetadataOutcome {
    pub fn filename(&self) -> Option<&str> {
        match self {
            Self::Resolved { filename, .. } => Some(filename),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetadataResult {
    pub job_id: u64,
    pub key: u64,
    pub generation: u64,
    pub url: String,
    pub outcome: MetadataOutcome,
}

enum Command {
    Request(QueuedRequest),
    CancelKey(u64),
    CancelAll,
    WorkerDone {
        flight_id: u64,
        result: Result<HttpMetadata, MetadataError>,
    },
    Shutdown,
}

struct QueuedRequest {
    job_id: u64,
    key: u64,
    generation: u64,
    url: String,
    normalized: Result<String, MetadataError>,
    provided_filename: Option<String>,
    destination: DestinationState,
    not_before: Instant,
    cancel: Arc<AtomicBool>,
}

struct Task {
    flight_id: u64,
    url: String,
    cancel: Arc<AtomicBool>,
}

struct Job {
    job_id: u64,
    key: u64,
    generation: u64,
    url: String,
    normalized: Result<String, MetadataError>,
    provided_filename: Option<String>,
    destination: DestinationState,
    not_before: Instant,
    cancel: Arc<AtomicBool>,
    flight_id: Option<u64>,
}

struct Flight {
    url_key: String,
    waiters: Vec<u64>,
    cancel: Arc<AtomicBool>,
    cancelled: bool,
}

struct CacheEntry {
    metadata: HttpMetadata,
    stored_at: Instant,
}

/// Fronteira do servico com a UI (ou com os testes). `request`, `cancel_key`,
/// `cancel_all` e `poll` nao bloqueiam; `join` existe para encerramento
/// deterministico em testes.
pub struct MetadataService {
    cmd_tx: Sender<Command>,
    results_rx: Receiver<MetadataResult>,
    next_job_id: AtomicU64,
    scheduler: Mutex<Option<JoinHandle<()>>>,
    workers: Mutex<Vec<JoinHandle<()>>>,
    default_debounce: Duration,
}

impl MetadataService {
    pub fn new(config: ServiceConfig) -> Self {
        let options = MetadataOptions::default();
        let probe: Probe = Arc::new(move |url, cancel| probe_http_metadata(url, &options, cancel));
        Self::with_probe(config, probe)
    }

    pub fn with_probe(mut config: ServiceConfig, probe: Probe) -> Self {
        config.workers = config.workers.max(1);
        config.max_concurrent = config.max_concurrent.max(1).min(config.workers);
        config.max_pending_jobs = config.max_pending_jobs.max(1);
        let default_debounce = config.default_debounce;
        let workers_count = config.workers;
        let (cmd_tx, cmd_rx) = mpsc::channel::<Command>();
        let (task_tx, task_rx) = mpsc::channel::<Task>();
        let (results_tx, results_rx) = mpsc::channel::<MetadataResult>();
        let task_rx = Arc::new(Mutex::new(task_rx));
        let mut worker_handles = Vec::with_capacity(workers_count);
        for index in 0..workers_count {
            let receiver = Arc::clone(&task_rx);
            let sender = cmd_tx.clone();
            let probe = Arc::clone(&probe);
            let handle = thread::Builder::new()
                .name(format!("fluxodm-metadata-worker-{index}"))
                .spawn(move || worker_loop(receiver, sender, probe))
                .expect("falha ao criar worker de metadados");
            worker_handles.push(handle);
        }
        let scheduler_handle = thread::Builder::new()
            .name("fluxodm-metadata-scheduler".to_owned())
            .spawn(move || {
                let mut state = SchedulerState {
                    config,
                    jobs: HashMap::new(),
                    current: HashMap::new(),
                    flights: HashMap::new(),
                    url_flight: HashMap::new(),
                    cache: HashMap::new(),
                    next_flight_id: 1,
                    task_tx,
                    results_tx,
                };
                scheduler_loop(&mut state, cmd_rx);
            })
            .expect("falha ao criar agendador de metadados");
        Self {
            cmd_tx,
            results_rx,
            next_job_id: AtomicU64::new(1),
            scheduler: Mutex::new(Some(scheduler_handle)),
            workers: Mutex::new(worker_handles),
            default_debounce,
        }
    }

    pub fn default_debounce(&self) -> Duration {
        self.default_debounce
    }

    /// Agenda uma consulta e retorna o identificador do job. Uma solicitacao
    /// anterior da mesma chave e cancelada imediatamente.
    pub fn request(&self, request: MetadataRequest) -> u64 {
        let job_id = self.next_job_id.fetch_add(1, Ordering::Relaxed);
        let delay = request.delay.unwrap_or(self.default_debounce);
        let normalized = normalize_probe_url(&request.url);
        let queued = QueuedRequest {
            job_id,
            key: request.key,
            generation: request.generation,
            url: request.url,
            normalized,
            provided_filename: request.provided_filename,
            destination: request.destination,
            not_before: Instant::now() + delay,
            cancel: Arc::new(AtomicBool::new(false)),
        };
        let _ = self.cmd_tx.send(Command::Request(queued));
        job_id
    }

    pub fn cancel_key(&self, key: u64) {
        let _ = self.cmd_tx.send(Command::CancelKey(key));
    }

    pub fn cancel_all(&self) {
        let _ = self.cmd_tx.send(Command::CancelAll);
    }

    /// Le um resultado pronto sem bloquear a thread chamadora.
    pub fn poll(&self) -> Option<MetadataResult> {
        self.results_rx.try_recv().ok()
    }

    /// Sinaliza encerramento sem aguardar threads (uso na UI).
    pub fn shutdown(&self) {
        let _ = self.cmd_tx.send(Command::Shutdown);
    }

    /// Encerra e aguarda scheduler/workers; usado nos testes e em fechamento
    /// controlado, nunca no timer da interface.
    pub fn join(self) {
        let _ = self.cmd_tx.send(Command::Shutdown);
        if let Some(handle) = self.scheduler.lock().unwrap().take() {
            let _ = handle.join();
        }
        let workers = std::mem::take(&mut *self.workers.lock().unwrap());
        for handle in workers {
            let _ = handle.join();
        }
    }
}

impl Drop for MetadataService {
    fn drop(&mut self) {
        let _ = self.cmd_tx.send(Command::Shutdown);
    }
}

include!("metadata_worker.rs");

include!("metadata_scheduler.rs");

include!("metadata_service_tests.rs");

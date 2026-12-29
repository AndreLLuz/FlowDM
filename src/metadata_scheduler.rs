struct SchedulerState {
    config: ServiceConfig,
    jobs: HashMap<u64, Job>,
    current: HashMap<u64, u64>,
    flights: HashMap<u64, Flight>,
    url_flight: HashMap<String, u64>,
    cache: HashMap<String, CacheEntry>,
    next_flight_id: u64,
    task_tx: Sender<Task>,
    results_tx: Sender<MetadataResult>,
}

impl SchedulerState {
    fn send_result(&self, result: MetadataResult) {
        let _ = self.results_tx.send(result);
    }

    fn take_job(&mut self, job_id: u64) -> Option<Job> {
        let job = self.jobs.remove(&job_id)?;
        if self.current.get(&job.key) == Some(&job_id) {
            self.current.remove(&job.key);
        }
        Some(job)
    }

    fn detach_waiter(&mut self, job_id: u64, flight_id: u64) {
        if let Some(flight) = self.flights.get_mut(&flight_id) {
            flight.waiters.retain(|id| *id != job_id);
            if flight.waiters.is_empty() && !flight.cancelled {
                flight.cancelled = true;
                flight.cancel.store(true, Ordering::Release);
            }
        }
    }

    fn cancel_job(&mut self, job_id: u64) {
        let Some(job) = self.take_job(job_id) else {
            return;
        };
        job.cancel.store(true, Ordering::Release);
        if let Some(flight_id) = job.flight_id {
            self.detach_waiter(job_id, flight_id);
        }
    }

    fn cancel_key(&mut self, key: u64) {
        if let Some(job_id) = self.current.remove(&key) {
            self.cancel_job(job_id);
        }
    }

    fn cancel_all(&mut self) {
        for job in self.jobs.values() {
            job.cancel.store(true, Ordering::Release);
        }
        self.jobs.clear();
        self.current.clear();
        for flight in self.flights.values_mut() {
            flight.cancelled = true;
            flight.cancel.store(true, Ordering::Release);
            flight.waiters.clear();
        }
    }

    fn handle_request(&mut self, request: QueuedRequest) {
        if let Some(old_job) = self.current.remove(&request.key) {
            self.cancel_job(old_job);
        }
        // O limite recai sobre a fila (trabalhos ainda sem voo). Trabalhos ja
        // associados a um voo nao sao descartados por chegada de novos itens:
        // eles compartilham a mesma sonda ou estao limitados por
        // `max_concurrent`.
        loop {
            let queued = self
                .jobs
                .values()
                .filter(|job| job.flight_id.is_none())
                .count();
            if queued < self.config.max_pending_jobs {
                break;
            }
            let oldest = self
                .jobs
                .values()
                .filter(|job| job.flight_id.is_none())
                .map(|job| (job.not_before, job.job_id))
                .min()
                .map(|(_, job_id)| job_id);
            let Some(oldest) = oldest else {
                break;
            };
            self.cancel_job(oldest);
        }
        let job_id = request.job_id;
        self.current.insert(request.key, job_id);
        self.jobs.insert(
            job_id,
            Job {
                job_id,
                key: request.key,
                generation: request.generation,
                url: request.url,
                normalized: request.normalized,
                provided_filename: request.provided_filename,
                destination: request.destination,
                not_before: request.not_before,
                cancel: request.cancel,
                flight_id: None,
            },
        );
    }

    fn cache_get(&mut self, key: &str) -> Option<HttpMetadata> {
        if self.config.cache_ttl.is_zero() || self.config.max_cache_entries == 0 {
            return None;
        }
        let expired = self
            .cache
            .get(key)
            .is_some_and(|entry| entry.stored_at.elapsed() >= self.config.cache_ttl);
        if expired {
            self.cache.remove(key);
            return None;
        }
        self.cache.get(key).map(|entry| entry.metadata.clone())
    }

    fn cache_insert(&mut self, key: String, metadata: HttpMetadata) {
        if self.config.cache_ttl.is_zero() || self.config.max_cache_entries == 0 {
            return;
        }
        let ttl = self.config.cache_ttl;
        self.cache
            .retain(|_, entry| entry.stored_at.elapsed() < ttl);
        if self.cache.contains_key(&key) {
            self.cache.insert(
                key,
                CacheEntry {
                    metadata,
                    stored_at: Instant::now(),
                },
            );
            return;
        }
        while self.cache.len() >= self.config.max_cache_entries {
            let oldest = self
                .cache
                .iter()
                .min_by_key(|(_, entry)| entry.stored_at)
                .map(|(key, _)| key.clone());
            let Some(oldest) = oldest else {
                break;
            };
            self.cache.remove(&oldest);
        }
        self.cache.insert(
            key,
            CacheEntry {
                metadata,
                stored_at: Instant::now(),
            },
        );
    }

    fn complete_skipped(&mut self, job_id: u64) {
        let Some(job) = self.take_job(job_id) else {
            return;
        };
        self.send_result(MetadataResult {
            job_id: job.job_id,
            key: job.key,
            generation: job.generation,
            url: job.url,
            outcome: MetadataOutcome::SkippedManual,
        });
    }

    fn complete_metadata(&mut self, job_id: u64, metadata: HttpMetadata, from_cache: bool) {
        let Some(job) = self.take_job(job_id) else {
            return;
        };
        let filename = resolve_filename(
            &metadata,
            &job.url,
            job.provided_filename.as_deref(),
            job.destination,
        );
        let outcome = match filename {
            Some(filename) => MetadataOutcome::Resolved {
                filename,
                metadata,
                from_cache,
            },
            None => MetadataOutcome::NoFilename {
                metadata,
                from_cache,
            },
        };
        self.send_result(MetadataResult {
            job_id: job.job_id,
            key: job.key,
            generation: job.generation,
            url: job.url,
            outcome,
        });
    }

    fn complete_failed(&mut self, job_id: u64, error: MetadataError) {
        let Some(job) = self.take_job(job_id) else {
            return;
        };
        self.send_result(MetadataResult {
            job_id: job.job_id,
            key: job.key,
            generation: job.generation,
            url: job.url,
            outcome: MetadataOutcome::Failed(error),
        });
    }

    fn start_flight(&mut self, job_id: u64, url_key: String) {
        let flight_id = self.next_flight_id;
        self.next_flight_id = self.next_flight_id.saturating_add(1);
        let cancel = Arc::new(AtomicBool::new(false));
        let flight = Flight {
            url_key: url_key.clone(),
            waiters: vec![job_id],
            cancel: Arc::clone(&cancel),
            cancelled: false,
        };
        self.flights.insert(flight_id, flight);
        self.url_flight.insert(url_key.clone(), flight_id);
        if let Some(job) = self.jobs.get_mut(&job_id) {
            job.flight_id = Some(flight_id);
        }
        let task = Task {
            flight_id,
            url: url_key.clone(),
            cancel,
        };
        if self.task_tx.send(task).is_err() {
            self.url_flight.remove(&url_key);
            self.flights.remove(&flight_id);
            self.complete_failed(job_id, MetadataError::Internal);
        }
    }

    fn dispatch_due(&mut self, now: Instant) {
        let mut due: Vec<(Instant, u64)> = self
            .jobs
            .values()
            .filter(|job| job.flight_id.is_none() && job.not_before <= now)
            .map(|job| (job.not_before, job.job_id))
            .collect();
        due.sort();
        for (_, job_id) in due {
            let Some(job) = self.jobs.get(&job_id) else {
                continue;
            };
            if job.flight_id.is_some() {
                continue;
            }
            if job.cancel.load(Ordering::Acquire) {
                self.cancel_job(job_id);
                continue;
            }
            if job.destination == DestinationState::Manual {
                self.complete_skipped(job_id);
                continue;
            }
            let normalized = match &job.normalized {
                Ok(normalized) => normalized.clone(),
                Err(error) => {
                    let error = error.clone();
                    self.complete_failed(job_id, error);
                    continue;
                }
            };
            if let Some(metadata) = self.cache_get(&normalized) {
                self.complete_metadata(job_id, metadata, true);
                continue;
            }
            if let Some(&flight_id) = self.url_flight.get(&normalized) {
                let attachable = self
                    .flights
                    .get(&flight_id)
                    .is_some_and(|flight| !flight.cancelled);
                if attachable {
                    if let Some(flight) = self.flights.get_mut(&flight_id) {
                        flight.waiters.push(job_id);
                    }
                    if let Some(job) = self.jobs.get_mut(&job_id) {
                        job.flight_id = Some(flight_id);
                    }
                }
                continue;
            }
            if self.flights.len() >= self.config.max_concurrent {
                continue;
            }
            self.start_flight(job_id, normalized);
        }
    }

    fn worker_done(&mut self, flight_id: u64, result: Result<HttpMetadata, MetadataError>) {
        let Some(flight) = self.flights.remove(&flight_id) else {
            return;
        };
        if self.url_flight.get(&flight.url_key) == Some(&flight_id) {
            self.url_flight.remove(&flight.url_key);
        }
        if flight.cancelled {
            return;
        }
        match result {
            Ok(metadata) => {
                self.cache_insert(flight.url_key.clone(), metadata.clone());
                for job_id in flight.waiters {
                    self.complete_metadata(job_id, metadata.clone(), false);
                }
            }
            Err(error) => {
                for job_id in flight.waiters {
                    self.complete_failed(job_id, error.clone());
                }
            }
        }
    }
}

fn apply_command(state: &mut SchedulerState, command: Command) -> bool {
    match command {
        Command::Request(request) => state.handle_request(request),
        Command::CancelKey(key) => state.cancel_key(key),
        Command::CancelAll => state.cancel_all(),
        Command::WorkerDone { flight_id, result } => state.worker_done(flight_id, result),
        Command::Shutdown => {
            state.cancel_all();
            return true;
        }
    }
    false
}

fn scheduler_loop(state: &mut SchedulerState, commands: Receiver<Command>) {
    let mut shutdown = false;
    while !shutdown {
        loop {
            match commands.try_recv() {
                Ok(command) => {
                    if apply_command(state, command) {
                        shutdown = true;
                        break;
                    }
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    shutdown = true;
                    break;
                }
            }
        }
        if shutdown {
            break;
        }
        state.dispatch_due(Instant::now());
        let now = Instant::now();
        let mut wait = Duration::from_secs(3600);
        for job in state.jobs.values() {
            if job.flight_id.is_none() && job.not_before > now {
                let remaining = job.not_before.saturating_duration_since(now);
                if remaining < wait {
                    wait = remaining;
                }
            }
        }
        match commands.recv_timeout(wait) {
            Ok(command) => {
                if apply_command(state, command) {
                    shutdown = true;
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => shutdown = true,
        }
    }
}

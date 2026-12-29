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
include!("engine_worker.rs");

include!("engine_tests.rs");

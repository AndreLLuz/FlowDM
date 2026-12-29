//! Versioned, local-only queue settings. No network or Windows side effects.
use crate::model::Download;
use std::collections::{HashMap, HashSet};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

const MAGIC: &[u8; 8] = b"FLUXQ006";
const VERSION: u32 = 2;
const MAX_BYTES: u64 = 512 * 1024;
const MAX_TASKS: usize = 1000;
const MAX_QUEUES: usize = 8;
/// Subpastas criadas dentro de Downloads no primeiro uso, sem mover arquivos existentes.
pub const CATEGORY_FOLDER_NAMES: [&str; 7] = [
    "",
    "Compactados",
    "Documentos",
    "Música",
    "Programas",
    "Vídeos",
    "Torrents",
];
pub fn category_default_folder(downloads: &Path, index: usize) -> PathBuf {
    match CATEGORY_FOLDER_NAMES.get(index).copied() {
        Some("") | None => downloads.to_path_buf(),
        Some(name) => downloads.join(name),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Queue {
    pub id: u64,
    pub name: String,
    pub concurrency: u8,
    pub order: Vec<u64>,
    /// Runtime flag; deliberately NOT restored at launch unless start_on_launch.
    pub active: bool,
    pub start_on_launch: bool,
    pub scheduled_start: Option<u16>,
    pub scheduled_stop: Option<u16>,
    /// Seven bits: Sunday=bit0, Monday=bit1,... Saturday=bit6.
    pub weekdays: u8,
}
impl Queue {
    pub fn new(id: u64, name: &str) -> Self {
        Self {
            id,
            name: name.into(),
            concurrency: 2,
            order: Vec::new(),
            active: false,
            start_on_launch: false,
            scheduled_start: None,
            scheduled_stop: None,
            weekdays: 0x7f,
        }
    }
}
#[derive(Clone, Debug)]
pub struct QueuePlan {
    pub queues: Vec<Queue>,
    pub detached: HashSet<u64>,
    pub global_concurrency: u8,
    pub default_queue: u64,
    pub next_queue_id: u64,
    pub category_dirs: [String; 7],
}
impl QueuePlan {
    pub fn new(folder: &Path) -> Self {
        let mut sync = Queue::new(2, "Sincronização");
        sync.concurrency = 1;
        Self {
            queues: vec![Queue::new(1, "Principal"), sync],
            detached: HashSet::new(),
            global_concurrency: 3,
            default_queue: 1,
            next_queue_id: 3,
            category_dirs: std::array::from_fn(|i| {
                category_default_folder(folder, i)
                    .to_string_lossy()
                    .into_owned()
            }),
        }
    }
    pub fn get(&self, id: u64) -> Option<&Queue> {
        self.queues.iter().find(|q| q.id == id)
    }
    pub fn get_mut(&mut self, id: u64) -> Option<&mut Queue> {
        self.queues.iter_mut().find(|q| q.id == id)
    }
    /// Returns the next tasks that may start, in saved queue and task order.
    /// Running and stopping tasks (HTTP and torrent) both hold a slot.
    #[cfg(test)]
    pub fn dispatch_candidates(&self, downloads: &[Download]) -> Vec<u64> {
        self.dispatch_candidates_with(downloads, &HashSet::new(), &HashSet::new(), |_| true)
    }
    /// `busy` holds ids already committed to start but not yet Running
    /// (a torrent preparing metadata after dispatch/manual resume): they
    /// hold a slot and are not candidates again. `can_dispatch` excludes
    /// queued tasks that must not auto-start yet (a torrent still waiting
    /// for file selection); skipped tasks do not consume a slot.
    /// `waiting` holds tasks whose manual start was denied only by a
    /// concurrency limit: they are promoted as soon as a slot frees, even
    /// when their queue is not started. Queued tasks that never asked to
    /// start (start-later, scheduled, stopped by Parar fila) are not in
    /// `waiting` and still require an active queue.
    pub fn dispatch_candidates_with(
        &self,
        downloads: &[Download],
        busy: &HashSet<u64>,
        waiting: &HashSet<u64>,
        can_dispatch: impl Fn(&Download) -> bool,
    ) -> Vec<u64> {
        use crate::model::Status;

        let holds_slot = |d: &&Download| {
            d.real
                && (matches!(d.status, Status::Running | Status::Stopping) || busy.contains(&d.id))
        };
        let mut global = downloads.iter().filter(holds_slot).count();
        let mut per_queue: HashMap<u64, usize> = HashMap::new();
        for d in downloads.iter().filter(holds_slot) {
            *per_queue.entry(self.queue_for(d.id)).or_default() += 1;
        }
        let mut selected = HashSet::new();
        let mut candidates = Vec::new();
        for queue in &self.queues {
            let mut queue_count = per_queue.get(&queue.id).copied().unwrap_or(0);
            for id in &queue.order {
                if global >= self.global_concurrency as usize
                    || queue_count >= queue.concurrency as usize
                {
                    break;
                }
                let Some(download) = downloads.iter().find(|d| d.id == *id) else {
                    continue;
                };
                if (!queue.active && !waiting.contains(id))
                    || !download.real
                    || download.status != Status::Queued
                    || busy.contains(&download.id)
                    || !can_dispatch(download)
                    || !selected.insert(*id)
                {
                    continue;
                }
                candidates.push(*id);
                global += 1;
                queue_count += 1;
            }
            per_queue.insert(queue.id, queue_count);
        }
        // Detached tasks have no queue limit, only the global one.
        for download in downloads {
            if global >= self.global_concurrency as usize {
                break;
            }
            if !waiting.contains(&download.id)
                || self.queue_for(download.id) != 0
                || !download.real
                || download.status != Status::Queued
                || busy.contains(&download.id)
                || !can_dispatch(download)
                || !selected.insert(download.id)
            {
                continue;
            }
            candidates.push(download.id);
            global += 1;
        }
        candidates
    }
    #[cfg(test)]
    pub fn slot_available(&self, download_id: u64, downloads: &[Download]) -> bool {
        self.slot_available_with_busy(download_id, downloads, &HashSet::new())
    }
    pub fn slot_available_with_busy(
        &self,
        download_id: u64,
        downloads: &[Download],
        busy: &HashSet<u64>,
    ) -> bool {
        use crate::model::Status;
        let running: Vec<_> = downloads
            .iter()
            .filter(|d| {
                d.real
                    && (matches!(d.status, Status::Running | Status::Stopping)
                        || busy.contains(&d.id))
            })
            .collect();
        if running.len() >= self.global_concurrency as usize {
            return false;
        }
        let queue_id = self.queue_for(download_id);
        if queue_id == 0 {
            return true;
        }
        let Some(queue) = self.get(queue_id) else {
            return false;
        };
        running
            .iter()
            .filter(|d| self.queue_for(d.id) == queue_id)
            .count()
            < queue.concurrency as usize
    }
    /// Applies the approved opt-in startup behavior to recoverable paused tasks.
    #[cfg(test)]
    pub fn prepare_startup(&self, downloads: &mut [Download], quota_available: bool) -> bool {
        self.prepare_startup_with(downloads, quota_available, |_| true)
    }
    pub fn prepare_startup_with(
        &self,
        downloads: &mut [Download],
        quota_available: bool,
        can_auto_start: impl Fn(&Download) -> bool,
    ) -> bool {
        use crate::model::Status;

        let start_queues: HashSet<u64> = self
            .queues
            .iter()
            .filter(|q| q.start_on_launch)
            .map(|q| q.id)
            .collect();
        let mut changed = false;
        for d in downloads {
            if Self::auto_resume_allowed(d, quota_available)
                && can_auto_start(d)
                && start_queues.contains(&self.queue_for(d.id))
            {
                d.status = Status::Queued;
                changed = true;
            }
        }
        changed
    }
    pub fn auto_resume_allowed(download: &Download, quota_available: bool) -> bool {
        use crate::model::{PauseReason, Status};
        download.status == Status::Paused
            && match download.pause_reason {
                PauseReason::Manual => false,
                PauseReason::Quota => quota_available,
                PauseReason::Shutdown => true,
            }
    }
    pub fn queue_for(&self, download_id: u64) -> u64 {
        if self.detached.contains(&download_id) {
            return 0;
        }
        self.queues
            .iter()
            .find(|q| q.order.contains(&download_id))
            .map(|q| q.id)
            .unwrap_or(self.default_queue)
    }
    pub fn queue_name(&self, download_id: u64) -> &str {
        if self.detached.contains(&download_id) {
            return "";
        }
        self.get(self.queue_for(download_id))
            .map(|q| q.name.as_str())
            .unwrap_or("Principal")
    }
    pub fn assign(&mut self, download_id: u64, queue_id: u64) -> bool {
        if self.get(queue_id).is_none() {
            return false;
        }
        for queue in &mut self.queues {
            queue.order.retain(|&id| id != download_id);
        }
        self.detached.remove(&download_id);
        self.get_mut(queue_id).unwrap().order.push(download_id);
        true
    }
    pub fn detach(&mut self, download_id: u64) {
        self.remove(download_id);
        self.detached.insert(download_id);
    }
    pub fn remove(&mut self, download_id: u64) {
        self.detached.remove(&download_id);
        for queue in &mut self.queues {
            queue.order.retain(|&id| id != download_id);
        }
    }
    pub fn reorder(&mut self, queue_id: u64, download_id: u64, toward_front: bool) -> bool {
        let Some(queue) = self.get_mut(queue_id) else {
            return false;
        };
        let Some(idx) = queue.order.iter().position(|&id| id == download_id) else {
            return false;
        };
        let next = if toward_front {
            idx.checked_sub(1)
        } else {
            (idx + 1 < queue.order.len()).then_some(idx + 1)
        };
        if let Some(next) = next {
            queue.order.swap(idx, next);
            true
        } else {
            false
        }
    }
    pub fn reconcile(&mut self, downloads: &[Download]) -> bool {
        let valid: HashSet<u64> = downloads.iter().filter(|d| d.real).map(|d| d.id).collect();
        let before = self.detached.len();
        self.detached.retain(|id| valid.contains(id));
        let mut seen = self.detached.clone();
        let mut changed = before != self.detached.len();
        for q in &mut self.queues {
            let before = q.order.len();
            q.order.retain(|id| valid.contains(id) && seen.insert(*id));
            changed |= before != q.order.len();
        }
        for d in downloads.iter().filter(|d| d.real) {
            if seen.insert(d.id) {
                self.get_mut(self.default_queue).unwrap().order.push(d.id);
                changed = true;
            }
        }
        changed
    }
    pub fn add_queue(&mut self, name: &str) -> Option<u64> {
        if self.queues.len() >= MAX_QUEUES || self.next_queue_id == u64::MAX {
            return None;
        }
        let id = self.next_queue_id;
        self.next_queue_id += 1;
        self.queues.push(Queue::new(id, name));
        Some(id)
    }
    pub fn delete_queue(&mut self, id: u64) -> bool {
        if id == 1 || self.queues.len() == 1 {
            return false;
        }
        let Some(idx) = self.queues.iter().position(|q| q.id == id) else {
            return false;
        };
        let queue = self.queues.remove(idx);
        self.get_mut(1).unwrap().order.extend(queue.order);
        if self.default_queue == id {
            self.default_queue = 1;
        }
        true
    }
    pub fn validate(&self) -> io::Result<()> {
        if !(1..=16).contains(&self.global_concurrency)
            || self.queues.is_empty()
            || self.queues.len() > MAX_QUEUES
            || self.next_queue_id == 0
            || self.get(1).is_none()
            || self.get(self.default_queue).is_none()
        {
            return Err(invalid("Estrutura de filas inválida."));
        }
        let mut ids = HashSet::new();
        let mut downloads = self.detached.clone();
        if downloads.contains(&0) || downloads.len() > MAX_TASKS {
            return Err(invalid("Tarefas sem fila inválidas."));
        }
        for q in &self.queues {
            if q.id == 0
                || q.id >= self.next_queue_id
                || !ids.insert(q.id)
                || q.name.trim().is_empty()
                || q.name.len() > 96
                || q.name.chars().any(char::is_control)
                || !(1..=16).contains(&q.concurrency)
                || q.weekdays & !0x7f != 0
                || q.scheduled_start.is_some_and(|v| v >= 1440)
                || q.scheduled_stop.is_some_and(|v| v >= 1440)
                || ((q.scheduled_start.is_some() || q.scheduled_stop.is_some()) && q.weekdays == 0)
                || (q.scheduled_start.is_some() && q.scheduled_start == q.scheduled_stop)
            {
                return Err(invalid("Configuração de fila inválida."));
            }
            for id in &q.order {
                if *id == 0 || !downloads.insert(*id) || downloads.len() > MAX_TASKS {
                    return Err(invalid("Tarefa repetida ou inválida nas filas."));
                }
            }
        }
        for path in &self.category_dirs {
            if path.len() > 32768 || !Path::new(path).is_absolute() {
                return Err(invalid("Caminho de categoria inválido."));
            }
        }
        Ok(())
    }
}
pub fn parse_limit(value: &str) -> Option<u8> {
    value
        .trim()
        .parse::<u8>()
        .ok()
        .filter(|n| (1..=16).contains(n))
}
include!("queues_persistence.rs");
pub fn classify(name: &str) -> usize {
    let ext = name
        .rsplit_once('.')
        .map(|(_, ext)| ext.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "zip" | "rar" | "7z" | "tar" | "gz" | "bz2" | "xz" | "zst" => 1,
        "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "txt" | "csv" | "odt"
        | "ods" | "rtf" | "epub" => 2,
        "mp3" | "flac" | "wav" | "aac" | "ogg" | "m4a" | "wma" => 3,
        "exe" | "msi" | "msix" | "appx" | "apk" | "dmg" | "deb" | "rpm" => 4,
        "mp4" | "mkv" | "avi" | "mov" | "webm" | "wmv" | "m4v" | "ts" => 5,
        "torrent" => 6,
        "iso" => 0, // Imagens de disco ficam na categoria Geral.
        _ => 0,
    }
}
include!("queues_schedule.rs");
include!("queues_tests.rs");

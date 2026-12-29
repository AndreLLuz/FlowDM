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
fn invalid(msg: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg)
}
fn string(buf: &mut Vec<u8>, value: &str) -> io::Result<()> {
    if value.len() > 32768 {
        return Err(invalid("Campo muito grande."));
    }
    buf.extend_from_slice(&(value.len() as u32).to_le_bytes());
    buf.extend_from_slice(value.as_bytes());
    Ok(())
}
struct Reader<'a> {
    body: &'a [u8],
    at: usize,
}
impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> io::Result<&'a [u8]> {
        let end = self
            .at
            .checked_add(count)
            .ok_or_else(|| invalid("Comprimento inválido."))?;
        let part = self
            .body
            .get(self.at..end)
            .ok_or_else(|| invalid("Dados truncados."))?;
        self.at = end;
        Ok(part)
    }
    fn u8(&mut self) -> io::Result<u8> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> io::Result<u16> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }
    fn u32(&mut self) -> io::Result<u32> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn u64(&mut self) -> io::Result<u64> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
    fn string(&mut self) -> io::Result<String> {
        let len = self.u32()? as usize;
        if len > 32768 {
            return Err(invalid("String grande."));
        }
        String::from_utf8(self.take(len)?.to_vec()).map_err(|_| invalid("UTF-8 inválido."))
    }
}
pub fn serialize(plan: &QueuePlan) -> io::Result<Vec<u8>> {
    plan.validate()?;
    let mut out = Vec::new();
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&VERSION.to_le_bytes());
    out.push(plan.global_concurrency);
    out.extend_from_slice(&plan.default_queue.to_le_bytes());
    out.extend_from_slice(&plan.next_queue_id.to_le_bytes());
    for path in &plan.category_dirs {
        string(&mut out, path)?;
    }
    out.push(plan.queues.len() as u8);
    for q in &plan.queues {
        out.extend_from_slice(&q.id.to_le_bytes());
        string(&mut out, &q.name)?;
        out.push(q.concurrency);
        out.push(u8::from(q.start_on_launch));
        out.extend_from_slice(&q.scheduled_start.unwrap_or(u16::MAX).to_le_bytes());
        out.extend_from_slice(&q.scheduled_stop.unwrap_or(u16::MAX).to_le_bytes());
        out.push(q.weekdays);
        out.extend_from_slice(&(q.order.len() as u32).to_le_bytes());
        for id in &q.order {
            out.extend_from_slice(&id.to_le_bytes());
        }
    }
    let mut detached: Vec<_> = plan.detached.iter().copied().collect();
    detached.sort_unstable();
    out.extend_from_slice(&(detached.len() as u32).to_le_bytes());
    for id in detached {
        out.extend_from_slice(&id.to_le_bytes());
    }
    if out.len() as u64 > MAX_BYTES - 32 {
        return Err(invalid("Filas muito grandes."));
    }
    out.extend_from_slice(ring::digest::digest(&ring::digest::SHA256, &out).as_ref());
    Ok(out)
}
pub fn deserialize(data: &[u8]) -> io::Result<QueuePlan> {
    if data.len() < 60 || data.len() as u64 > MAX_BYTES {
        return Err(invalid("Arquivo de filas inválido."));
    }
    let (body, checksum) = data.split_at(data.len() - 32);
    if ring::digest::digest(&ring::digest::SHA256, body).as_ref() != checksum {
        return Err(invalid("Checksum das filas não corresponde."));
    }
    let mut r = Reader { body, at: 0 };
    if r.take(8)? != MAGIC {
        return Err(invalid("Versão das filas incompatível."));
    }
    let version = r.u32()?;
    if version != 1 && version != VERSION {
        return Err(invalid("Versão das filas incompatível."));
    }
    let global_concurrency = r.u8()?;
    let default_queue = r.u64()?;
    let next_queue_id = r.u64()?;
    let mut paths = Vec::new();
    for _ in 0..7 {
        paths.push(r.string()?);
    }
    let count = r.u8()? as usize;
    if count == 0 || count > MAX_QUEUES {
        return Err(invalid("Número de filas inválido."));
    }
    let mut queues = Vec::new();
    for _ in 0..count {
        let id = r.u64()?;
        let name = r.string()?;
        let concurrency = r.u8()?;
        let start_on_launch = match r.u8()? {
            0 => false,
            1 => true,
            _ => return Err(invalid("Booleano inválido.")),
        };
        let start = r.u16()?;
        let stop = r.u16()?;
        let weekdays = r.u8()?;
        let size = r.u32()? as usize;
        if size > MAX_TASKS {
            return Err(invalid("Muitas tarefas."));
        }
        let mut order = Vec::with_capacity(size);
        for _ in 0..size {
            order.push(r.u64()?);
        }
        queues.push(Queue {
            id,
            name,
            concurrency,
            order,
            active: false,
            start_on_launch,
            scheduled_start: (start != u16::MAX).then_some(start),
            scheduled_stop: (stop != u16::MAX).then_some(stop),
            weekdays,
        });
    }
    let mut detached = HashSet::new();
    if version >= 2 {
        let count = r.u32()? as usize;
        if count > MAX_TASKS {
            return Err(invalid("Muitas tarefas sem fila."));
        }
        for _ in 0..count {
            if !detached.insert(r.u64()?) {
                return Err(invalid("Tarefa sem fila repetida."));
            }
        }
    }
    if r.at != body.len() {
        return Err(invalid("Dados extras nas filas."));
    }
    let plan = QueuePlan {
        queues,
        detached,
        global_concurrency,
        default_queue,
        next_queue_id,
        category_dirs: paths
            .try_into()
            .map_err(|_| invalid("Categorias inválidas."))?,
    };
    plan.validate()?;
    Ok(plan)
}
pub fn queue_path(dir: &Path) -> PathBuf {
    dir.join("queues-v1.dat")
}
pub fn read_plan(dir: &Path) -> io::Result<QueuePlan> {
    let file = std::fs::File::open(queue_path(dir))?;
    if file.metadata()?.len() > MAX_BYTES {
        return Err(invalid("Arquivo de filas muito grande."));
    }
    let mut bytes = Vec::new();
    file.take(MAX_BYTES + 1).read_to_end(&mut bytes)?;
    deserialize(&bytes)
}
pub fn write_plan(dir: &Path, plan: &QueuePlan) -> io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let bytes = serialize(plan)?;
    let tmp = dir.join("queues-v1.dat.new");
    let target = queue_path(dir);
    {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(&tmp)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
    }
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    extern "system" {
        fn MoveFileExW(old: *const u16, new: *const u16, flags: u32) -> i32;
    }
    let source: Vec<u16> = tmp.as_os_str().encode_wide().chain(Some(0)).collect();
    let destination: Vec<u16> = target.as_os_str().encode_wide().chain(Some(0)).collect();
    if unsafe { MoveFileExW(source.as_ptr(), destination.as_ptr(), 0x1 | 0x8) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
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
#[derive(Clone, Copy, Debug)]
pub struct LocalMinute {
    pub stamp: u64,
    pub weekday: u8,
    pub minute: u16,
}
pub fn schedule_due(queue: &Queue, now: LocalMinute) -> (bool, bool) {
    let day = queue.weekdays & (1u8 << now.weekday) != 0;
    // If the queue runs across midnight, the stop belongs to the weekday
    // on which the run started (e.g. Monday 23:00 -> Tuesday 07:30).
    let stop_weekday = if queue.scheduled_start.is_some()
        && queue.scheduled_stop.is_some()
        && queue.scheduled_start > queue.scheduled_stop
    {
        (now.weekday + 6) % 7
    } else {
        now.weekday
    };
    let stop_day = queue.weekdays & (1u8 << stop_weekday) != 0;
    (
        day && queue.scheduled_start == Some(now.minute),
        stop_day && queue.scheduled_stop == Some(now.minute),
    )
}
pub fn format_time(value: Option<u16>) -> String {
    let minute = value.unwrap_or(0);
    format!("{:02}:{:02}", minute / 60, minute % 60)
}
pub fn parse_time(value: &str) -> Option<u16> {
    let (h, m) = value.trim().split_once(':')?;
    if h.is_empty() || h.len() > 2 || m.len() != 2 {
        return None;
    }
    let (h, m) = (h.parse::<u16>().ok()?, m.parse::<u16>().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn iso_images_are_classified_as_general() {
        assert_eq!(classify("ubuntu-24.04.iso"), 0);
        assert_eq!(classify("DISK.ISO"), 0);
    }
    #[test]
    fn general_category_uses_downloads_root_without_subfolder() {
        let downloads = Path::new("downloads");
        assert_eq!(category_default_folder(downloads, 0), downloads);
    }
    fn example() -> QueuePlan {
        QueuePlan::new(&std::env::temp_dir())
    }
    fn http_download(id: u64, status: crate::model::Status) -> Download {
        let mut d = Download::demo();
        d.id = id;
        d.real = true;
        d.status = status;
        d.url = format!("http://127.0.0.1/{id}");
        d
    }
    #[test]
    fn dispatch_obeys_queue_limit_order_and_promotes_first_pending() {
        use crate::model::Status;
        let mut p = example();
        p.global_concurrency = 3;
        p.get_mut(1).unwrap().concurrency = 2;
        p.get_mut(1).unwrap().active = true;
        for id in 1..=5 {
            p.assign(id, 1);
        }
        let mut downloads: Vec<_> = (1..=5)
            .map(|id| http_download(id, Status::Queued))
            .collect();
        assert_eq!(p.dispatch_candidates(&downloads), [1, 2]);
        downloads[0].status = Status::Running;
        downloads[1].status = Status::Running;
        assert!(p.dispatch_candidates(&downloads).is_empty());
        downloads[0].status = Status::Complete;
        assert_eq!(p.dispatch_candidates(&downloads), [3]);
    }
    #[test]
    fn dispatch_respects_global_limit_and_saved_queue_priority() {
        use crate::model::Status;
        let mut p = example();
        p.global_concurrency = 3;
        p.get_mut(1).unwrap().concurrency = 2;
        p.get_mut(2).unwrap().concurrency = 2;
        p.get_mut(1).unwrap().active = true;
        p.get_mut(2).unwrap().active = true;
        for id in [1, 2] {
            p.assign(id, 1);
        }
        for id in [3, 4] {
            p.assign(id, 2);
        }
        let downloads: Vec<_> = (1..=4)
            .map(|id| http_download(id, Status::Queued))
            .collect();
        assert_eq!(p.dispatch_candidates(&downloads), [1, 2, 3]);
    }
    #[test]
    fn manual_and_detached_starts_obey_global_slots_and_nonactive_states_release_them() {
        use crate::model::Status;
        let mut p = example();
        p.global_concurrency = 1;
        p.assign(1, 1);
        p.assign(2, 1);
        p.detach(2);
        let mut downloads = vec![
            http_download(1, Status::Running),
            http_download(2, Status::Queued),
        ];
        assert!(!p.slot_available(2, &downloads));
        for status in [
            Status::Paused,
            Status::Cancelled,
            Status::Complete,
            Status::Error,
            Status::Queued,
        ] {
            downloads[0].status = status;
            assert!(
                p.slot_available(2, &downloads),
                "{status:?} must release the slot"
            );
        }
        downloads[0].status = Status::Stopping;
        assert!(!p.slot_available(2, &downloads));
        assert!(!p.slot_available(1, &[http_download(1, Status::Running)]));
    }
    #[test]
    fn stopping_and_retry_hold_slots_but_error_releases_and_is_not_restarted() {
        use crate::model::Status;
        let mut p = example();
        p.global_concurrency = 1;
        p.get_mut(1).unwrap().concurrency = 1;
        p.get_mut(1).unwrap().active = true;
        p.assign(1, 1);
        p.assign(2, 1);
        let mut downloads = vec![
            http_download(1, Status::Stopping),
            http_download(2, Status::Queued),
        ];
        assert!(p.dispatch_candidates(&downloads).is_empty());
        downloads[0].status = Status::Running; // Retentativa mantém a tarefa ativa.
        assert!(p.dispatch_candidates(&downloads).is_empty());
        downloads[0].status = Status::Error;
        assert_eq!(p.dispatch_candidates(&downloads), [2]);
        assert_eq!(downloads[0].status, Status::Error);
    }
    #[test]
    fn startup_resumes_recoverable_paused_tasks_only_for_opted_in_queues() {
        use crate::model::Status;
        let mut p = example();
        p.get_mut(1).unwrap().start_on_launch = true;
        p.get_mut(1).unwrap().concurrency = 1;
        p.get_mut(2).unwrap().start_on_launch = false;
        p.assign(10, 1);
        p.assign(11, 2);
        let mut downloads = vec![
            http_download(10, Status::Paused),
            http_download(11, Status::Paused),
            http_download(12, Status::Queued),
            http_download(13, Status::Paused),
        ];
        p.assign(12, 1);
        p.assign(13, 1);
        downloads[0].pause_reason = crate::model::PauseReason::Shutdown;
        downloads[1].pause_reason = crate::model::PauseReason::Shutdown;
        assert!(p.prepare_startup(&mut downloads, true));
        assert_eq!(downloads[0].status, Status::Queued);
        assert_eq!(downloads[1].status, Status::Paused);
        assert_eq!(downloads[2].status, Status::Queued);
        assert_eq!(downloads[3].status, Status::Paused);
        p.get_mut(1).unwrap().active = true;
        assert_eq!(p.dispatch_candidates(&downloads), [10]);
    }
    #[test]
    fn startup_persists_queue_order_limits_and_opt_in() {
        let mut p = example();
        p.global_concurrency = 4;
        p.get_mut(1).unwrap().concurrency = 3;
        p.get_mut(1).unwrap().start_on_launch = true;
        p.assign(21, 1);
        p.assign(22, 1);
        assert!(p.reorder(1, 22, true));
        let restored = deserialize(&serialize(&p).unwrap()).unwrap();
        assert_eq!(restored.global_concurrency, 4);
        assert_eq!(restored.get(1).unwrap().concurrency, 3);
        assert_eq!(restored.get(1).unwrap().order, [22, 21]);
        assert!(restored.get(1).unwrap().start_on_launch);
        assert!(!restored.get(1).unwrap().active);
        assert!(!restored.get(2).unwrap().start_on_launch);
    }
    #[test]
    fn limit_input_accepts_only_one_through_sixteen_without_changing_saved_value() {
        assert_eq!(parse_limit("0"), None);
        assert_eq!(parse_limit("1"), Some(1));
        assert_eq!(parse_limit("16"), Some(16));
        assert_eq!(parse_limit("17"), None);
        assert_eq!(parse_limit(""), None);
        assert_eq!(parse_limit("abc"), None);
        let mut p = example();
        let saved = p.global_concurrency;
        if let Some(limit) = parse_limit("17") {
            p.global_concurrency = limit;
        }
        assert_eq!(p.global_concurrency, saved);
    }
    #[test]
    fn default_category_directories_are_under_downloads() {
        let folder = std::env::temp_dir().join("FluxoDM-Downloads");
        let plan = QueuePlan::new(&folder);
        assert_eq!(Path::new(&plan.category_dirs[0]), folder.as_path());
        assert_eq!(
            Path::new(&plan.category_dirs[1]),
            folder.join("Compactados")
        );
        assert_eq!(Path::new(&plan.category_dirs[2]), folder.join("Documentos"));
        assert_eq!(Path::new(&plan.category_dirs[3]), folder.join("Música"));
        assert_eq!(Path::new(&plan.category_dirs[4]), folder.join("Programas"));
        assert_eq!(Path::new(&plan.category_dirs[5]), folder.join("Vídeos"));
        assert_eq!(Path::new(&plan.category_dirs[6]), folder.join("Torrents"));
    }
    #[test]
    fn queue_assignment_and_priority() {
        let mut p = example();
        for n in [11, 22, 33] {
            assert!(p.assign(n, 1));
        }
        assert!(p.reorder(1, 33, true));
        assert_eq!(p.get(1).unwrap().order, [11, 33, 22]);
        assert!(p.assign(22, 2));
        assert_eq!(p.queue_for(22), 2);
        assert!(p.delete_queue(2));
        assert_eq!(p.queue_for(22), 1);
        assert_eq!(p.get(1).unwrap().order, [11, 33, 22]);
    }
    #[test]
    fn serialization_roundtrip_and_checksum() {
        let mut p = example();
        p.assign(19, 2);
        p.get_mut(2).unwrap().scheduled_start = Some(22 * 60 + 35);
        p.get_mut(2).unwrap().weekdays = 0b0111110;
        p.category_dirs[4] = std::env::temp_dir()
            .join("Apps")
            .to_string_lossy()
            .into_owned();
        let b = serialize(&p).unwrap();
        let a = deserialize(&b).unwrap();
        assert_eq!(a.get(2).unwrap().order, [19]);
        assert_eq!(a.get(2).unwrap().scheduled_start, Some(1355));
        let mut broken = b;
        broken[24] ^= 1;
        assert!(deserialize(&broken).is_err());
    }
    #[test]
    fn invalid_schedule_and_duplicate_ids_rejected() {
        let mut p = example();
        p.get_mut(1).unwrap().scheduled_start = Some(1440);
        assert!(serialize(&p).is_err());
        p.get_mut(1).unwrap().scheduled_start = None;
        p.assign(8, 1);
        p.get_mut(2).unwrap().order.push(8);
        assert!(serialize(&p).is_err());
    }
    #[test]
    fn schedule_and_category_tests() {
        assert_eq!(parse_time("23:59"), Some(1439));
        assert_eq!(parse_time("24:00"), None);
        assert_eq!(parse_time("02:70"), None);
        assert_eq!(classify("abc.PDF"), 2);
        assert_eq!(classify("video.MKV"), 5);
        let mut q = Queue::new(1, "Principal");
        q.weekdays = 0b0111110;
        q.scheduled_start = Some(600);
        assert_eq!(
            schedule_due(
                &q,
                LocalMinute {
                    stamp: 1,
                    weekday: 1,
                    minute: 600
                }
            ),
            (true, false)
        );
        assert_eq!(
            schedule_due(
                &q,
                LocalMinute {
                    stamp: 1,
                    weekday: 0,
                    minute: 600
                }
            ),
            (false, false)
        );
    }
    #[test]
    fn queue_file_roundtrip() {
        let tmp = std::env::temp_dir().join(format!(
            "fluxodm-queues-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let mut p = example();
        p.assign(21, 1);
        write_plan(&tmp, &p).unwrap();
        assert_eq!(read_plan(&tmp).unwrap().get(1).unwrap().order, [21]);
        std::fs::remove_dir_all(tmp).unwrap();
    }
    #[test]
    fn reads_v1_queue_plan_and_preserves_assignments() {
        let mut plan = example();
        plan.assign(21, 1);
        let bytes = serialize(&plan).unwrap();
        let mut legacy = bytes[..bytes.len() - 32 - 4].to_vec();
        legacy[8..12].copy_from_slice(&1u32.to_le_bytes());
        let digest = ring::digest::digest(&ring::digest::SHA256, &legacy);
        legacy.extend_from_slice(digest.as_ref());
        let restored = deserialize(&legacy).unwrap();
        assert_eq!(restored.queue_for(21), 1);
        assert!(restored.detached.is_empty());
    }
    #[test]
    fn overnight_schedule_uses_start_day_for_next_morning_stop() {
        let mut q = Queue::new(1, "Noite");
        q.weekdays = 1 << 1; // Monday
        q.scheduled_start = Some(23 * 60);
        q.scheduled_stop = Some(7 * 60 + 30);
        assert_eq!(
            schedule_due(
                &q,
                LocalMinute {
                    stamp: 202612142300,
                    weekday: 1,
                    minute: 1380
                }
            ),
            (true, false)
        );
        assert_eq!(
            schedule_due(
                &q,
                LocalMinute {
                    stamp: 202612150730,
                    weekday: 2,
                    minute: 450
                }
            ),
            (false, true)
        );
        assert_eq!(
            schedule_due(
                &q,
                LocalMinute {
                    stamp: 202612160730,
                    weekday: 3,
                    minute: 450
                }
            ),
            (false, false)
        );
    }
    #[test]
    fn runtime_active_is_not_restored_without_opt_in() {
        let mut p = example();
        p.get_mut(1).unwrap().active = true;
        assert!(
            !deserialize(&serialize(&p).unwrap())
                .unwrap()
                .get(1)
                .unwrap()
                .active
        );
        p.get_mut(1).unwrap().start_on_launch = true;
        assert!(
            deserialize(&serialize(&p).unwrap())
                .unwrap()
                .get(1)
                .unwrap()
                .start_on_launch
        );
    }
    fn torrent_download(id: u64, status: crate::model::Status) -> Download {
        let mut d = http_download(id, status);
        d.url = format!("magnet:?xt=urn:btih:{id:040x}");
        d
    }
    #[test]
    fn torrents_share_queue_and_global_limits_with_http_in_order() {
        use crate::model::Status;
        let mut p = example();
        p.global_concurrency = 2;
        p.get_mut(1).unwrap().concurrency = 2;
        p.get_mut(1).unwrap().active = true;
        for id in 1..=4 {
            p.assign(id, 1);
        }
        // Torrent first in queue order, then HTTP, then torrent: only the
        // first two may start, regardless of kind.
        let mut downloads = vec![
            torrent_download(1, Status::Queued),
            http_download(2, Status::Queued),
            torrent_download(3, Status::Queued),
            http_download(4, Status::Queued),
        ];
        assert_eq!(p.dispatch_candidates(&downloads), [1, 2]);
        downloads[0].status = Status::Running;
        downloads[1].status = Status::Running;
        assert!(p.dispatch_candidates(&downloads).is_empty());
        assert!(!p.slot_available(3, &downloads));
        // A running torrent holds its slot until it pauses/completes.
        downloads[0].status = Status::Paused;
        assert_eq!(p.dispatch_candidates(&downloads), [3]);
        assert!(p.slot_available(3, &downloads));
        // Reordering changes which task is promoted next.
        assert!(p.reorder(1, 4, true));
        assert!(p.reorder(1, 4, true));
        downloads[2].status = Status::Paused;
        assert_eq!(p.dispatch_candidates(&downloads), [4]);
    }
    #[test]
    fn busy_preparing_torrent_holds_slot_and_is_not_redispatched() {
        use crate::model::Status;
        let mut p = example();
        p.global_concurrency = 1;
        p.get_mut(1).unwrap().concurrency = 1;
        p.get_mut(1).unwrap().active = true;
        p.assign(1, 1);
        p.assign(2, 1);
        let downloads = vec![
            torrent_download(1, Status::Queued),
            http_download(2, Status::Queued),
        ];
        let busy: HashSet<u64> = [1].into_iter().collect();
        assert!(p
            .dispatch_candidates_with(&downloads, &busy, &HashSet::new(), |_| true)
            .is_empty());
        assert!(!p.slot_available_with_busy(2, &downloads, &busy));
        // Once preparation ends without starting, the slot is free again.
        assert_eq!(p.dispatch_candidates(&downloads), [1]);
    }
    #[test]
    fn torrent_awaiting_file_selection_is_skipped_without_consuming_slot() {
        use crate::model::Status;
        let mut p = example();
        p.global_concurrency = 1;
        p.get_mut(1).unwrap().concurrency = 1;
        p.get_mut(1).unwrap().active = true;
        p.assign(1, 1);
        p.assign(2, 1);
        let downloads = vec![
            torrent_download(1, Status::Queued),
            torrent_download(2, Status::Queued),
        ];
        let selected = |d: &Download| d.id == 2;
        assert_eq!(
            p.dispatch_candidates_with(&downloads, &HashSet::new(), &HashSet::new(), selected),
            [2]
        );
    }
    #[test]
    fn reconcile_assigns_torrents_to_default_and_persists_move_and_detach() {
        use crate::model::Status;
        let mut p = example();
        let downloads = vec![
            torrent_download(31, Status::Paused),
            http_download(32, Status::Paused),
        ];
        assert!(p.reconcile(&downloads));
        assert_eq!(p.queue_for(31), p.default_queue);
        assert_eq!(p.queue_name(31), "Principal");
        assert!(p.assign(31, 2));
        let restored = deserialize(&serialize(&p).unwrap()).unwrap();
        assert_eq!(restored.queue_for(31), 2);
        let mut p = restored;
        p.detach(31);
        assert_eq!(p.queue_for(31), 0);
        assert_eq!(p.queue_name(31), "");
        let restored = deserialize(&serialize(&p).unwrap()).unwrap();
        assert_eq!(restored.queue_for(31), 0);
        // Reconcile must not resurrect a detached torrent into a queue.
        let mut p = restored;
        p.reconcile(&downloads);
        assert_eq!(p.queue_for(31), 0);
    }
    #[test]
    fn startup_auto_resume_skips_torrent_without_selection() {
        use crate::model::Status;
        let mut p = example();
        p.get_mut(1).unwrap().start_on_launch = true;
        p.assign(41, 1);
        p.assign(42, 1);
        let mut downloads = vec![
            torrent_download(41, Status::Paused),
            torrent_download(42, Status::Paused),
        ];
        for d in &mut downloads {
            d.pause_reason = crate::model::PauseReason::Shutdown;
        }
        let has_selection = |d: &Download| d.id == 42;
        assert!(p.prepare_startup_with(&mut downloads, true, has_selection));
        assert_eq!(downloads[0].status, Status::Paused);
        assert_eq!(downloads[1].status, Status::Queued);
    }
    #[test]
    fn reconcile_keeps_valid_order_and_assigns_unknown_to_default() {
        let mut p = example();
        p.assign(25, 2);
        p.assign(24, 2);
        p.assign(99, 1);
        let mk = |id| {
            let mut d = Download::demo();
            d.id = id;
            d.real = true;
            d
        };
        assert!(p.reconcile(&[mk(24), mk(25), mk(26)]));
        assert_eq!(p.get(2).unwrap().order, [25, 24]);
        assert_eq!(p.get(1).unwrap().order, [26]);
        assert!(!p.reconcile(&[mk(24), mk(25), mk(26)]));
    }

    #[test]
    fn waiting_task_is_promoted_when_slot_frees_without_queue_started() {
        use crate::model::Status;
        let mut p = example();
        p.global_concurrency = 1;
        p.get_mut(1).unwrap().concurrency = 1;
        // Queue deliberately NOT active: torrent started manually,
        // HTTP asked to start and was denied by the limit.
        p.assign(1, 1);
        p.assign(2, 1);
        p.assign(3, 1);
        let mut downloads = vec![
            torrent_download(1, Status::Running),
            http_download(2, Status::Queued),
            http_download(3, Status::Queued),
        ];
        let waiting: HashSet<u64> = [2].into_iter().collect();
        // No free slot yet, and task 3 never asked to start.
        assert!(p
            .dispatch_candidates_with(&downloads, &HashSet::new(), &waiting, |_| true)
            .is_empty());
        // Manual pause of the occupant frees the slot: the waiting
        // task is promoted without Iniciar fila; task 3 stays queued.
        downloads[0].status = Status::Paused;
        downloads[0].pause_reason = crate::model::PauseReason::Manual;
        assert_eq!(
            p.dispatch_candidates_with(&downloads, &HashSet::new(), &waiting, |_| true),
            [2]
        );
        // Completion and error free the slot the same way.
        downloads[0].status = Status::Complete;
        assert_eq!(
            p.dispatch_candidates_with(&downloads, &HashSet::new(), &waiting, |_| true),
            [2]
        );
        downloads[0].status = Status::Error;
        assert_eq!(
            p.dispatch_candidates_with(&downloads, &HashSet::new(), &waiting, |_| true),
            [2]
        );
        // Removal of the occupant also frees it.
        downloads.remove(0);
        assert_eq!(
            p.dispatch_candidates_with(&downloads, &HashSet::new(), &waiting, |_| true),
            [2]
        );
    }
    #[test]
    fn stopped_queue_and_manual_pause_are_not_promoted() {
        use crate::model::Status;
        let mut p = example();
        p.global_concurrency = 2;
        p.get_mut(1).unwrap().concurrency = 2;
        p.assign(1, 1);
        p.assign(2, 1);
        p.assign(3, 1);
        let mut downloads = vec![
            http_download(1, Status::Queued),
            torrent_download(2, Status::Paused),
            http_download(3, Status::Queued),
        ];
        downloads[1].pause_reason = crate::model::PauseReason::Manual;
        // Parar fila clears the waiting set: queued tasks of a stopped
        // queue and manually paused tasks never auto-start, even with
        // free slots, until Iniciar fila/schedule.
        assert!(p
            .dispatch_candidates_with(&downloads, &HashSet::new(), &HashSet::new(), |_| true)
            .is_empty());
        // Even if a manually paused task were marked waiting, its
        // Paused status keeps it out of dispatch.
        let waiting: HashSet<u64> = [2].into_iter().collect();
        assert!(p
            .dispatch_candidates_with(&downloads, &HashSet::new(), &waiting, |_| true)
            .is_empty());
        downloads[0].status = Status::Paused;
        downloads[0].pause_reason = crate::model::PauseReason::Manual;
        assert!(p
            .dispatch_candidates_with(&downloads, &HashSet::new(), &waiting, |_| true)
            .is_empty());
    }
    #[test]
    fn waiting_torrent_without_selection_is_skipped_for_next_waiting() {
        use crate::model::Status;
        let mut p = example();
        p.global_concurrency = 1;
        p.get_mut(1).unwrap().concurrency = 1;
        p.assign(1, 1);
        p.assign(2, 1);
        let downloads = vec![
            torrent_download(1, Status::Queued),
            http_download(2, Status::Queued),
        ];
        let waiting: HashSet<u64> = [1, 2].into_iter().collect();
        let has_selection = |d: &Download| d.id == 2;
        assert_eq!(
            p.dispatch_candidates_with(&downloads, &HashSet::new(), &waiting, has_selection),
            [2]
        );
    }
    #[test]
    fn waiting_detached_task_obeys_global_limit() {
        use crate::model::Status;
        let mut p = example();
        p.global_concurrency = 1;
        p.assign(1, 1);
        p.detach(2);
        let mut downloads = vec![
            http_download(1, Status::Running),
            http_download(2, Status::Queued),
        ];
        let waiting: HashSet<u64> = [2].into_iter().collect();
        assert!(p
            .dispatch_candidates_with(&downloads, &HashSet::new(), &waiting, |_| true)
            .is_empty());
        downloads[0].status = Status::Paused;
        assert_eq!(
            p.dispatch_candidates_with(&downloads, &HashSet::new(), &waiting, |_| true),
            [2]
        );
    }
}

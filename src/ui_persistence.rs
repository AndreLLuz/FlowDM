// Persistent HTTP download catalog, included by ui.rs.
// No migrations from the original Work project. Only this copy's LOCALAPPDATA.
use std::io::{self, Read, Write};
use std::path::Path;
const CATALOG_MAGIC: &[u8; 8] = b"FLUXCA05";
const CATALOG_VERSION: u32 = 8;
const CATALOG_MAX_SIZE: u64 = 4 * 1024 * 1024;
const CATALOG_MAX_ITEMS: usize = 1000;
const CATALOG_MAX_STRING: usize = 32768;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ExistingWindowRestore {
    MessageHandled,
    DirectActivationFallback,
}

fn existing_window_restore(message_succeeded: bool) -> ExistingWindowRestore {
    if message_succeeded {
        ExistingWindowRestore::MessageHandled
    } else {
        ExistingWindowRestore::DirectActivationFallback
    }
}

// Prevent concurrent instances from writing incompatible session histories.
struct PersistenceLock(Handle);
impl Drop for PersistenceLock {
    fn drop(&mut self) {
        #[link(name = "kernel32")]
        extern "system" {
            fn CloseHandle(handle: Handle) -> i32;
        }
        unsafe {
            CloseHandle(self.0);
        }
    }
}
unsafe fn acquire_persistence_lock() -> Option<PersistenceLock> {
    #[link(name = "kernel32")]
    extern "system" {
        fn CreateMutexW(
            security: *const std::ffi::c_void,
            initial_owner: i32,
            name: *const u16,
        ) -> Handle;
        fn GetLastError() -> u32;
        fn CloseHandle(handle: Handle) -> i32;
    }
    // Mesmo sob falha de captura o navegador continua o download; nenhuma URL e descartada.
    #[link(name = "user32")]
    extern "system" {
        fn GetWindowThreadProcessId(window: Hwnd, pid: *mut u32) -> u32;
        fn AllowSetForegroundWindow(pid: u32) -> i32;
        fn ShowWindow(window: Hwnd, command: i32) -> i32;
        fn BringWindowToTop(window: Hwnd) -> i32;
        fn SetForegroundWindow(window: Hwnd) -> i32;
        fn FlashWindow(window: Hwnd, invert: i32) -> i32;
        fn SendMessageTimeoutW(window: Hwnd, msg: u32, w: usize, l: isize,
            flags: u32, timeout: u32, result: *mut usize) -> isize;
    }
    let label = wide("Local\\FluxoDM-Chat-Persistence-v1");
    let handle = CreateMutexW(std::ptr::null(), 0, label.as_ptr());
    if handle.is_null() || GetLastError() == 183 {
        if !handle.is_null() {
            CloseHandle(handle);
            // The mutex remains the authority for exclusive history access.
            let pending_url = startup_argument("--url").filter(|url| crate::browser_bridge::valid_url(url));
            // O host pode iniciar mais de uma copia durante a mesma abertura a frio
            // (dois downloads simultaneos). A copia perdedora do mutex nao deve
            // restaurar/trazer a janela principal para frente nem exibir aviso:
            // apenas encerra; o host que a iniciou continua consultando a janela.
            if pending_url.is_none()
                && (startup_has_flag("--host-spawn") || startup_has_flag("--tray"))
            {
                return None;
            }
            // Retry briefly if the first instance is still creating its window.
            for _ in 0..30 {
                // Localiza pela classe/prefixo do titulo, aceitando qualquer versao
                // do FlowDM (inclusive uma instancia antiga ainda aberta).
                let window = crate::browser_ipc::find_main_window();
                if !window.is_null() {
                    let mut pid = 0;
                    GetWindowThreadProcessId(window, &mut pid);
                    if pid != 0 { AllowSetForegroundWindow(pid); }
                    if let Some(url) = &pending_url {
                        // Com URL, apenas encaminha: a janela principal nao deve vir
                        // para frente nem roubar o foco da confirmacao recem-aberta.
                        match crate::browser_ipc::forward_to_running(url) {
                            crate::browser_ipc::ForwardResult::Delivered => {}
                            crate::browser_ipc::ForwardResult::Busy => {
                                MessageBoxW(
                                    std::ptr::null_mut(),
                                    wide("FlowDM ocupado; feche a janela de confirmacao e tente novamente.").as_ptr(),
                                    wide("FlowDM").as_ptr(),
                                    0x30,
                                );
                            }
                            crate::browser_ipc::ForwardResult::NotRunning => {}
                        }
                        return None;
                    }
                    let mut result = 0;
                    let restored = SendMessageTimeoutW(
                        window,
                        RESTORE_INSTANCE_MESSAGE,
                        0,
                        0,
                        2,
                        1000,
                        &mut result,
                    ) != 0 && result == 1;
                    if existing_window_restore(restored)
                        == ExistingWindowRestore::DirectActivationFallback
                    {
                        // A janela ja foi identificada como pertencente a instancia
                        // que detem o historico. Se a thread da UI estiver ocupada,
                        // a mensagem pode expirar; ainda assim, restaure/ative o HWND
                        // diretamente e encerre a segunda abertura sem falso erro.
                        ShowWindow(window, 9); // SW_RESTORE
                        BringWindowToTop(window);
                        SetForegroundWindow(window);
                        if GetForegroundWindow() != window {
                            FlashWindow(window, 1);
                        }
                    }
                    return None;
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
        }
        let text = "Já existe outra instância do FlowDM usando este histórico ou não foi possível obter o bloqueio. Feche a outra instância antes de iniciar esta.";
        MessageBoxW(
            std::ptr::null_mut(),
            wide(text).as_ptr(),
            wide("FlowDM — histórico ocupado").as_ptr(),
            0x30,
        );
        None
    } else {
        Some(PersistenceLock(handle))
    }
}

#[cfg(all(test, windows))]
mod single_instance_tests {
    use super::{existing_window_restore, ExistingWindowRestore};

    #[test]
    fn restore_message_timeout_uses_direct_activation_instead_of_history_error() {
        assert_eq!(
            existing_window_restore(true),
            ExistingWindowRestore::MessageHandled
        );
        assert_eq!(
            existing_window_restore(false),
            ExistingWindowRestore::DirectActivationFallback
        );
    }
}
fn portable_data() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    exe.with_file_name("portable.flag").is_file().then(|| exe.with_file_name("Data"))
}
fn default_persistence_dir() -> PathBuf {
    if let Some(data) = portable_data() { return data; }
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir())
        .join("FluxoDM-Chat")
}
fn catalog_path(dir: &Path) -> PathBuf {
    dir.join("downloads-v1.dat")
}
fn invalid_catalog(reason: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, reason)
}
fn catalog_string(data: &mut Vec<u8>, value: &str) -> io::Result<()> {
    if value.len() > CATALOG_MAX_STRING {
        return Err(invalid_catalog("Campo de histórico muito longo."));
    }
    data.extend_from_slice(&(value.len() as u32).to_le_bytes());
    data.extend_from_slice(value.as_bytes());
    Ok(())
}
fn catalog_status(status: Status) -> u8 {
    match status {
        Status::Running => 1,
        Status::Paused => 2,
        Status::Queued => 3,
        Status::Complete => 4,
        Status::Cancelled => 5,
        Status::Stopping => 6,
        Status::Error => 7,
    }
}
fn decode_status(code: u8) -> io::Result<Status> {
    Ok(match code {
        1 | 6 => Status::Paused, // Never auto-resume transfers from a previous process.
        2 => Status::Paused,
        3 => Status::Queued,
        4 => Status::Complete,
        5 => Status::Cancelled,
        7 => Status::Error,
        _ => return Err(invalid_catalog("Estado salvo desconhecido.")),
    })
}
fn write_catalog(downloads: &[Download]) -> io::Result<Vec<u8>> {
    let items: Vec<_> = downloads.iter().filter(|d| d.real && !crate::torrent::is_torrent_source(&d.url)).collect();
    if items.len() > CATALOG_MAX_ITEMS {
        return Err(invalid_catalog("Muitas tarefas no histórico."));
    }
    let mut output = Vec::new();
    output.extend_from_slice(CATALOG_MAGIC);
    output.extend_from_slice(&CATALOG_VERSION.to_le_bytes());
    output.extend_from_slice(&(items.len() as u32).to_le_bytes());
    for item in items {
        output.extend_from_slice(&item.id.to_le_bytes());
        output.push(catalog_status(item.status));
        output.push(item.category.min(6) as u8);
        output.push(u8::from(item.total_known));
        output.push(u8::from(item.resumable));
        output.extend_from_slice(&item.total.to_le_bytes());
        if !crate::transport::HTTP_CONNECTION_CHOICES.contains(&item.connections) {
            return Err(invalid_catalog("Numero de conexoes invalido."));
        }
        output.push(item.connections);
        match item.limit {
            Some(value) => {
                output.push(1);
                output.extend_from_slice(&value.to_le_bytes());
            }
            None => {
                output.push(0);
                output.extend_from_slice(&0u64.to_le_bytes());
            }
        }
        for number in item.parts.iter().chain(item.segment_lengths.iter()) {
            output.extend_from_slice(&number.to_le_bytes());
        }
        for field in [
            &item.name,
            &item.url,
            &item.destination,
            &item.description,
            &item.error,
            &item.started_at,
            &item.last_attempt_at,
        ] {
            catalog_string(&mut output, field)?;
        }
        output.extend_from_slice(&item.last_rate.to_le_bytes());
        output.extend_from_slice(&item.last_remaining.to_le_bytes());
        output.extend_from_slice(&item.cancelled_bytes.to_le_bytes());
        catalog_string(&mut output, &item.reference)?;
        catalog_string(&mut output, &item.http_username)?;
        let reason = match item.status {
            Status::Running => PauseReason::Shutdown,
            Status::Paused | Status::Stopping | Status::Queued => item.pause_reason,
            _ => PauseReason::Manual,
        };
        output.push(match reason {
            PauseReason::Manual => 0,
            PauseReason::Quota => 1,
            PauseReason::Shutdown => 2,
        });
        // Passwords stay in memory, never in the catalog.
    }
    if output.len() as u64 > CATALOG_MAX_SIZE {
        return Err(invalid_catalog("Histórico acima do limite."));
    }
    let digest = ring::digest::digest(&ring::digest::SHA256, &output)
        .as_ref()
        .to_vec();
    output.extend_from_slice(&digest);
    Ok(output)
}
struct CatalogReader<'a> {
    contents: &'a [u8],
    offset: usize,
}
impl<'a> CatalogReader<'a> {
    fn take(&mut self, count: usize) -> io::Result<&'a [u8]> {
        let until = self
            .offset
            .checked_add(count)
            .ok_or_else(|| invalid_catalog("Comprimento inválido."))?;
        let range = self
            .contents
            .get(self.offset..until)
            .ok_or_else(|| invalid_catalog("Histórico truncado."))?;
        self.offset = until;
        Ok(range)
    }
    fn u8(&mut self) -> io::Result<u8> {
        Ok(self.take(1)?[0])
    }
    fn u32(&mut self) -> io::Result<u32> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn u64(&mut self) -> io::Result<u64> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
    fn string(&mut self) -> io::Result<String> {
        let len = self.u32()? as usize;
        if len > CATALOG_MAX_STRING {
            return Err(invalid_catalog("Campo muito longo."));
        }
        String::from_utf8(self.take(len)?.to_vec())
            .map_err(|_| invalid_catalog("Campo não está em UTF-8."))
    }
}
fn read_catalog(data: &[u8]) -> io::Result<Vec<Download>> {
    if data.len() as u64 > CATALOG_MAX_SIZE || data.len() < 16 + 32 {
        return Err(invalid_catalog("Arquivo de histórico inválido."));
    }
    let (body, digest) = data.split_at(data.len() - 32);
    if ring::digest::digest(&ring::digest::SHA256, body)
        .as_ref()
        .to_vec()
        != digest
    {
        return Err(invalid_catalog("Checksum do histórico não corresponde."));
    }
    let mut reader = CatalogReader {
        contents: body,
        offset: 0,
    };
    if reader.take(8)? != CATALOG_MAGIC {
        return Err(invalid_catalog("Formato de histórico incompatível."));
    }
    let version=reader.u32()?;
    if !(1..=CATALOG_VERSION).contains(&version) {
        return Err(invalid_catalog("Versao de historico incompatível."));
    }
    let count = reader.u32()? as usize;
    if count > CATALOG_MAX_ITEMS {
        return Err(invalid_catalog("Número de tarefas inválido."));
    }
    let mut downloads = Vec::with_capacity(count);
    let mut known_ids = std::collections::HashSet::new();
    for _ in 0..count {
        let id = reader.u64()?;
        if id == 0 || id == u64::MAX || !known_ids.insert(id) {
            return Err(invalid_catalog("Identificador duplicado ou inválido."));
        }
        let status = decode_status(reader.u8()?)?;
        let category = reader.u8()? as usize;
        if category > 6 {
            return Err(invalid_catalog("Categoria inválida."));
        }
        let total_known = reader.u8()? != 0;
        let resumable = reader.u8()? != 0;
        let total = reader.u64()?;
        let stored_connections=if version>=2 {reader.u8()?} else {8};
        let connections=if version < 7 {
            crate::transport::normalize_http_connection_choice(stored_connections)
                .ok_or_else(|| invalid_catalog("Numero de conexoes invalido."))?
        } else if crate::transport::HTTP_CONNECTION_CHOICES.contains(&stored_connections) {
            stored_connections
        } else {
            return Err(invalid_catalog("Numero de conexoes invalido."));
        };
        let limit = match reader.u8()? {
            0 => {
                reader.u64()?;
                None
            }
            1 => Some(reader.u64()?),
            _ => return Err(invalid_catalog("Limitador inválido.")),
        };
        let mut parts = [0u64; 32];
        let mut segment_lengths = [0u64; 32];
        // Catalog v1/v2 stored eight slots, v3-v6 stored twenty, and v7 stores 32.
        let slots = if version >= 7 { 32 } else if version >= 3 { 20 } else { 8 };
        for value in parts.iter_mut().take(slots) {
            *value = reader.u64()?;
        }
        for value in segment_lengths.iter_mut().take(slots) {
            *value = reader.u64()?;
        }
        let name = reader.string()?;
        let url = reader.string()?;
        let destination = reader.string()?;
        let description = reader.string()?;
        let error = reader.string()?;
        let (started_at, last_attempt_at) = if version >= 4 {
            let started_at = reader.string()?;
            let last_attempt_at = reader.string()?;
            let _ = reader.u64()?;
            let _ = reader.u64()?;
            (started_at, last_attempt_at)
        } else {
            (String::new(), String::new())
        };
        let cancelled_bytes = if version >= 5 { reader.u64()? } else { 0 };
        let (reference, http_username) = if version >= 6 {
            (reader.string()?, reader.string()?)
        } else { (String::new(), String::new()) };
        let pause_reason = if version < 8 {
            PauseReason::Manual
        } else {
            match reader.u8()? {
                0 => PauseReason::Manual,
                1 => PauseReason::Quota,
                2 => PauseReason::Shutdown,
                _ => return Err(invalid_catalog("Motivo de pausa inválido.")),
            }
        };
        if name.is_empty()
            || destination.is_empty()
            || !Path::new(&destination).is_absolute()
            || url.len() > 32768
            || url.chars().any(char::is_control)
            || !(url.starts_with("https://") || url.starts_with("http://"))
        {
            return Err(invalid_catalog("Tarefa com origem ou destino inválidos."));
        }
        let mut item = Download::demo();
        item.id = id;
        item.real = true;
        item.name = name;
        item.url = url;
        item.destination = destination;
        item.description = description;
        item.error = error;
        item.category = category;
        item.total = total;
        item.total_known = total_known;
        item.resumable = resumable;
        // The legacy catalog stores a boolean, without proof of a valid Range response.
        item.resume_checked = false;
        item.parts = parts;
        item.segment_lengths = segment_lengths;
        item.limit = limit;
        item.connections = connections;
        item.actual_rate = 0;
        item.started_at = started_at;
        item.last_attempt_at = last_attempt_at;
        item.last_rate = 0;
        item.last_remaining = 0;
        item.cancelled_bytes = cancelled_bytes;
        item.reference = reference;
        item.http_username = http_username;
        item.status = status;
        item.pause_reason = pause_reason;
        downloads.push(item);
    }
    if reader.offset != body.len() {
        return Err(invalid_catalog("Dados extras no histórico."));
    }
    Ok(downloads)
}
fn write_catalog_file(dir: &Path, downloads: &[Download]) -> io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let contents = write_catalog(downloads)?;
    let path = catalog_path(dir);
    let tmp = dir.join("downloads-v1.dat.new");
    {
        let mut output = std::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&tmp)?;
        output.write_all(&contents)?;
        output.sync_all()?;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn MoveFileExW(old: *const u16, new: *const u16, flags: u32) -> i32;
    }
    let source = wide(&tmp.to_string_lossy());
    let destination = wide(&path.to_string_lossy());
    if unsafe { MoveFileExW(source.as_ptr(), destination.as_ptr(), 0x1 | 0x8) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
fn read_catalog_file(dir: &Path) -> io::Result<Vec<Download>> {
    let mut file = std::fs::File::open(catalog_path(dir))?;
    if file.metadata()?.len() > CATALOG_MAX_SIZE {
        return Err(invalid_catalog("Histórico muito grande."));
    }
    let mut data = Vec::new();
    file.read_to_end(&mut data)?;
    read_catalog(&data)
}
unsafe fn save_persisted_downloads() -> io::Result<()> {
    if (*APP).persistence_blocked {
        return Err(invalid_catalog(
            "Histórico original inválido; gravação bloqueada.",
        ));
    }
    let downloads = &(*APP).downloads;
    // Capture completed/paused HTTP transfers only when workers are stopped.
    for d in downloads.iter().filter(|d| d.real && !crate::torrent::is_torrent_source(&d.url)) {
        let dest = Path::new(&d.destination);
        if d.status == Status::Complete {
            crate::transport::remove_recovery(dest)?;
            continue;
        }
        if let Some(job) = (*APP).jobs.get_mut(&d.id) {
            if job.worker.is_some() {
                continue;
            }
            if let Some(state) = job.state.as_mut() {
                if let Some(meta) = state.snapshot_for_recovery(&d.url)? {
                    crate::transport::save_recovery(dest, &meta)?;
                }
            }
        }
    }
    write_catalog_file(&(*APP).persistence_dir, downloads)?;
    (*APP).persistence_dirty = false;
    Ok(())
}
#[cfg(test)]
pub(crate) fn restore_download_record(
    d: Download,
    _language: u8,
) -> (Download, Option<crate::transport::TransferState>) {
    restore_download_record_with_options(d, false)
}
fn restore_download_record_with_options(
    mut d: Download,
    ignore_partial_mtime: bool,
) -> (Download, Option<crate::transport::TransferState>) {
    let dest = PathBuf::from(&d.destination);
    let part = crate::transport::part_path_public(&dest);
    let mut recovered_state = None;
    // Older builds changed a completed download to Error when the final file
    // was missing. Recover that historical completion without treating it as
    // resumable partial data.
    if d.status == Status::Error && is_missing_completed_file_record(&d) {
        d.status = Status::Complete;
        d.error.clear();
    }
    if d.status == Status::Complete {
        // Completion is a historical fact. Availability is presented by the
        // UI from the destination path, so a missing file never becomes 99.99%.
    } else if part.exists() || crate::transport::resume_path(&dest).exists() {
        let recovery = crate::transport::load_recovery(&dest).and_then(|meta| {
            let state = crate::transport::TransferState::open_recovery_with_ignored_mtime(&dest, &meta, ignore_partial_mtime)?;
            if meta.url != d.url && !state.can_replace_link(&meta.url, &d.url) {
                return Err(invalid_catalog("URL da recuperação não corresponde a um endereço renovável."));
            }
            Ok(state)
        });
        let recovery = match recovery {
            Err(error) if error.kind() == io::ErrorKind::NotFound && d.downloaded() == 0 => {
                crate::transport::TransferState::open_empty_partial(&dest)
            }
            result => result,
        };
        match recovery {
            Ok(state) => {
                (d.parts, d.segment_lengths) = state.segment_snapshot();
                d.total = state.total.unwrap_or(0);
                d.total_known = state.total.is_some();
                d.set_resume_capability(None);
                d.status = Status::Paused;
                d.error.clear();
                recovered_state = Some(state);
            }
            Err(e) => {
                d.status = Status::Error;
                d.set_resume_capability(Some(false));
                d.error = format!("Recuperação segura indisponível: {e}. Parcial preservado.");
            }
        }
    } else if d.status == Status::Cancelled {
        // Cancelled progress is historical; there is no resumable partial.
        d.parts = [0; 32];
        d.segment_lengths = [0; 32];
    } else if d.downloaded() > 0 {
        d.status = Status::Error;
        d.set_resume_capability(Some(false));
        d.error = "Arquivo parcial anterior não encontrado; nenhum dado foi sobrescrito.".into();
    } else if d.status != Status::Paused {
        d.status = Status::Queued;
        d.error.clear();
    }
    (d, recovered_state)
}

fn is_missing_completed_file_error(error: &str) -> bool {
    error == "Arquivo concluído não encontrado no destino salvo."
        || error.contains("não foi encontrado no destino salvo")
        || error.contains("was not found at its saved destination")
}

fn is_missing_completed_file_record(download: &Download) -> bool {
    if is_missing_completed_file_error(&download.error) {
        return true;
    }
    download.total_known
        && download.total > 0
        && download.downloaded() >= download.total
        && download.error == "Arquivo parcial anterior não encontrado; nenhum dado foi sobrescrito."
}

fn record_manual_pause(d: &mut Download, quota: &crate::volume_quota::VolumeQuota) -> io::Result<()> {
    d.pause_reason = PauseReason::Manual;
    quota.clear_paused(d.id)
}

unsafe fn load_persisted_downloads() {
    let records = match read_catalog_file(&(*APP).persistence_dir) {
        Ok(items) => items,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return,
        Err(e) => {
            // A bad catalog is never silently discarded/overwritten.
            (*APP).persistence_blocked = true;
            (*APP).persistence_error = Some(e.to_string());
            (*APP).persistence_dirty = false;
            return;
        }
    };
    let ignore_partial_mtime = read_download_preferences(&(*APP).persistence_dir)
        .map(|preferences| preferences.ignore_partial_mtime).unwrap_or(false);
    for d in records {
        let (d, state) = restore_download_record_with_options(d, ignore_partial_mtime);
        if let Some(state) = state {
            (*APP).jobs.insert(
                d.id,
                RealJob {
                    worker: None,
                    state: Some(state),
                    rate_epoch: Instant::now(),
                    rate_window: RateWindow::default(),
                },
            );
        }
        (*APP).next_id = (*APP).next_id.max(d.id + 1);
        (*APP).downloads.push(d);
    }
    (*APP).persistence_dirty = false;
}
unsafe fn finish_persisted_shutdown(window: Hwnd) {
    KillTimer(window, 1);
    let history_error = save_persisted_downloads().err();
    let queues_error = queue_save().err();
    let torrents_error = torrent_save().err();
    let settings_error = save_current_settings().err();
    if history_error.is_some() || queues_error.is_some() || torrents_error.is_some() || settings_error.is_some() {
        let message = format!(
            "Não foi possível salvar completamente a sessão. Histórico: {:?}; filas: {:?}; torrents: {:?}; configuracoes: {:?}.\nOs arquivos parciais existentes foram preservados.",
            history_error, queues_error, torrents_error, settings_error
        );
        MessageBoxW(
            window,
            wide(&message).as_ptr(),
            wide("FlowDM — erro ao salvar sessão").as_ptr(),
            0x30,
        );
    }
    if history_error.is_none() && queues_error.is_none() && torrents_error.is_none() && settings_error.is_none() {
        launch_update_installer();
    }
    DestroyWindow(window);
}
#[cfg(test)]
mod persistence_catalog_tests {
    use super::*;
    use std::io::{Read, Seek, SeekFrom, Write};
    use std::net::TcpListener;
    use std::thread;
    fn test_dir(label: &str) -> PathBuf {
        let id = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("flowdm-item05-{label}-{}-{id}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        dir
    }
    fn http_record(destination: &Path, status: Status) -> Download {
        let mut d = Download::demo();
        d.id = 7001;
        d.real = true;
        d.status = status;
        d.name = "resume.bin".into();
        d.url = "http://127.0.0.1/resume.bin".into();
        d.destination = destination.to_string_lossy().into_owned();
        d.parts = [0; 32];
        d.segment_lengths = [0; 32];
        d
    }

    fn make_recovery(
        destination: &Path,
        url: &str,
        body: &[u8],
        segments: &[(u64, u64, u64)],
    ) {
        let part = crate::transport::part_path_public(destination);
        let mut file = std::fs::File::create(&part).unwrap();
        if segments.len() == 1 {
            file.write_all(&body[..segments[0].2 as usize]).unwrap();
        } else {
            file.set_len(body.len() as u64).unwrap();
            for &(start, _, received) in segments {
                if received > 0 {
                    file.seek(SeekFrom::Start(start)).unwrap();
                    file.write_all(&body[start as usize..(start + received) as usize]).unwrap();
                }
            }
        }
        file.sync_all().unwrap();
        let part_size = file.metadata().unwrap().len();
        let part_last_write = file.metadata().unwrap().modified().unwrap()
            .duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos().min(u64::MAX as u128) as u64;
        let mut fingerprint = ring::digest::Context::new(&ring::digest::SHA256);
        for &(start, _, received) in segments {
            if received > 0 {
                fingerprint.update(&start.to_le_bytes());
                fingerprint.update(&received.to_le_bytes());
                fingerprint.update(&body[start as usize..(start + received) as usize]);
            }
        }
        let bytes = segments.iter().map(|segment| segment.2).sum();
        let descriptor = crate::transport::RecoveryDescriptor {
            url: url.into(),
            total: Some(body.len() as u64),
            validator: Some("\"item05-v1\"".into()),
            segments: segments.to_vec(),
            bytes,
            part_size,
            part_last_write,
            fingerprint: fingerprint.finish().as_ref().try_into().unwrap(),
            part_path: crate::transport::part_path_public(destination),
            server_modified: None,
        };
        crate::transport::save_recovery(destination, &descriptor).unwrap();
    }

    #[test]
    fn pending_renewed_address_reopens_partial_in_custom_temporary_folder() {
        let dir = test_dir("renewed-link");
        let temp = dir.join("temporary");
        std::fs::create_dir(&temp).unwrap();
        let destination = dir.join("resume.bin");
        let old = "https://example.test/file.bin?expired";
        let new = "https://example.test/file.bin?fresh";
        make_recovery(&destination, old, b"helloworld", &[(0, 9, 5)]);
        let mut descriptor = crate::transport::load_recovery(&destination).unwrap();
        let custom_part = temp.join("resume.bin.part");
        std::fs::rename(&descriptor.part_path, &custom_part).unwrap();
        descriptor.part_path = custom_part.clone();
        crate::transport::save_recovery(&destination, &descriptor).unwrap();
        let mut record = http_record(&destination, Status::Paused);
        record.url = new.into();
        record.parts[0] = 5;
        record.total = 10;
        record.total_known = true;
        let (restored, state) = restore_download_record(record.clone(), 28);
        assert_eq!(restored.status, Status::Paused);
        assert_eq!(restored.downloaded(), 5);
        let mut state = state.expect("custom partial must be restored");
        assert_eq!(state.snapshot_for_recovery(new).unwrap().unwrap().url, old);
        drop(state);
        record.url = "https://example.test/another.bin?fresh".into();
        let (refused, state) = restore_download_record(record, 28);
        assert_eq!(refused.status, Status::Error);
        assert!(state.is_none());
        assert_eq!(std::fs::read(custom_part).unwrap(), b"hello");
        std::fs::remove_dir_all(dir).unwrap();
    }

    fn serve_resume_ranges(body: Vec<u8>, requests: usize) -> (String, thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/resume.bin", listener.local_addr().unwrap());
        let server = thread::spawn(move || {
            let mut workers = Vec::new();
            for _ in 0..requests {
                let (mut stream, _) = listener.accept().unwrap();
                let body = body.clone();
                workers.push(thread::spawn(move || {
                    stream.set_read_timeout(Some(std::time::Duration::from_secs(5))).unwrap();
                    let mut request = Vec::new();
                    let mut byte = [0u8; 1];
                    while !request.ends_with(b"\r\n\r\n") {
                        stream.read_exact(&mut byte).unwrap();
                        request.push(byte[0]);
                    }
                    let request = String::from_utf8(request).unwrap();
                    assert!(request.contains("If-Range: \"item05-v1\""));
                    let range = request.lines().find_map(|line| {
                        line.to_ascii_lowercase().strip_prefix("range: bytes=").map(str::to_owned)
                    }).unwrap();
                    let (start, end) = range.split_once('-').unwrap();
                    let start = start.parse::<usize>().unwrap();
                    let end = if end.is_empty() { body.len() - 1 } else { end.parse::<usize>().unwrap() };
                    let length = end - start + 1;
                    let headers = format!(
                        "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {start}-{end}/{}\r\nContent-Length: {length}\r\nETag: \"item05-v1\"\r\nConnection: close\r\n\r\n",
                        body.len()
                    );
                    stream.write_all(headers.as_bytes()).unwrap();
                    stream.write_all(&body[start..=end]).unwrap();
                }));
            }
            for worker in workers { worker.join().unwrap(); }
        });
        (url, server)
    }

    #[test]
    fn empty_partial_without_descriptor_restores_as_paused() {
        let dir = test_dir("empty-part");
        let destination = dir.join("resume.bin");
        let record = http_record(&destination, Status::Paused);
        drop(crate::transport::TransferState::new(&destination).unwrap());
        write_catalog_file(&dir, &[record]).unwrap();

        let mut records = read_catalog_file(&dir).unwrap();
        let (restored, state) = restore_download_record(records.remove(0), 0);

        assert_eq!(restored.status, Status::Paused, "{}", restored.error);
        assert_eq!(state.as_ref().unwrap().bytes, 0);
        assert!(crate::transport::part_path_public(&destination).is_file());
        assert!(!destination.exists());
        drop(state);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn catalog_stream_restore_resumes_to_exact_bytes() {
        let dir = test_dir("stream-reopen");
        let destination = dir.join("resume.bin");
        let body: Vec<u8> = (0u64..131_071).map(|n| (n.wrapping_mul(37) % 251) as u8).collect();
        let (resume_url, server) = serve_resume_ranges(body.clone(), 1);
        let url = resume_url.as_str();
        let received = 12_345u64;
        make_recovery(&destination, url, &body, &[(0, body.len() as u64 - 1, received)]);
        let mut record = http_record(&destination, Status::Running);
        record.url = url.into();
        record.total = body.len() as u64;
        record.total_known = true;
        record.connections = 1;
        record.category = 3;
        record.limit = Some(64 * 1024);
        record.parts[0] = received;
        record.segment_lengths[0] = body.len() as u64;
        write_catalog_file(&dir, &[record]).unwrap();

        let mut records = read_catalog_file(&dir).unwrap();
        assert_eq!(records[0].status, Status::Paused);
        let (restored, state) = restore_download_record(records.remove(0), 0);
        let mut state = state.unwrap_or_else(|| panic!("persisted partial should reopen: {}", restored.error));
        assert_eq!(restored.status, Status::Paused);
        assert_eq!(restored.downloaded(), received);
        assert_eq!(restored.connections, 1);
        assert_eq!(restored.category, 3);
        assert_eq!(restored.limit, Some(64 * 1024));
        assert_eq!(state.bytes, received);

        let outcome = crate::transport::run_transfer_auto_into_with_connections(
            &resume_url, &mut state, std::sync::Arc::new(crate::transport::TransferControl::new()), 1,
            |_, _, _, _| {},
        ).unwrap();
        server.join().unwrap();
        assert_eq!(outcome, crate::transport::TransferOutcome::Completed);
        assert_eq!(std::fs::read(&destination).unwrap(), body);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn catalog_32_segment_restore_resumes_complete_and_partial_ranges_exactly() {
        let dir = test_dir("segments32-reopen");
        let destination = dir.join("resume.bin");
        let segment_size = 4096u64;
        let body: Vec<u8> = (0u64..(segment_size * 32)).map(|n| (n.wrapping_mul(53) % 251) as u8).collect();
        let (resume_url, server) = serve_resume_ranges(body.clone(), 31);
        let url = resume_url.as_str();
        let segments: Vec<_> = (0..32u64).map(|index| {
            let start = index * segment_size;
            let received = match index { 0 => segment_size, 1 => 1024, _ => 0 };
            (start, start + segment_size - 1, received)
        }).collect();
        make_recovery(&destination, url, &body, &segments);
        let mut record = http_record(&destination, Status::Running);
        record.url = url.into();
        record.total = body.len() as u64;
        record.total_known = true;
        record.connections = 32;
        record.category = 4;
        record.limit = Some(96 * 1024);
        for (index, (_, _, received)) in segments.iter().enumerate() {
            record.parts[index] = *received;
            record.segment_lengths[index] = segment_size;
        }
        write_catalog_file(&dir, &[record]).unwrap();

        let mut records = read_catalog_file(&dir).unwrap();
        let (restored, state) = restore_download_record(records.remove(0), 0);
        let mut state = state.expect("32-range partial should reopen");
        let (received, lengths) = state.segment_snapshot();
        assert_eq!(restored.status, Status::Paused);
        assert_eq!(restored.connections, 32);
        assert_eq!(restored.category, 4);
        assert_eq!(restored.limit, Some(96 * 1024));
        assert_eq!(received[0], segment_size);
        assert_eq!(received[1], 1024);
        assert!(received[2..].iter().all(|&n| n == 0));
        assert!(lengths[..32].iter().all(|&n| n == segment_size));

        let outcome = crate::transport::run_transfer_auto_into_with_connections(
            &resume_url, &mut state, std::sync::Arc::new(crate::transport::TransferControl::new()), 32,
            |_, _, _, _| {},
        ).unwrap();
        server.join().unwrap();
        assert_eq!(outcome, crate::transport::TransferOutcome::Completed);
        assert_eq!(std::fs::read(&destination).unwrap(), body);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn legacy_catalog_with_twenty_segments_and_descriptor_resumes_exactly() {
        let dir = test_dir("legacy20-reopen");
        let destination = dir.join("resume.bin");
        let segment_size = 4096u64;
        let body: Vec<u8> = (0u64..(segment_size * 20)).map(|n| (n.wrapping_mul(71) % 251) as u8).collect();
        let (resume_url, server) = serve_resume_ranges(body.clone(), 19);
        let url = resume_url.as_str();
        let segments: Vec<_> = (0..20u64).map(|index| {
            let start = index * segment_size;
            let received = match index { 0 => segment_size, 1 => 777, _ => 0 };
            (start, start + segment_size - 1, received)
        }).collect();
        make_recovery(&destination, url, &body, &segments);
        let mut record = http_record(&destination, Status::Running);
        record.url = url.into();
        record.total = body.len() as u64;
        record.total_known = true;
        record.connections = 16;
        record.category = 2;
        record.limit = Some(32 * 1024);
        for (index, (_, _, received)) in segments.iter().enumerate() {
            record.parts[index] = *received;
            record.segment_lengths[index] = segment_size;
        }
        let legacy = legacy_catalog(&write_catalog(&[record]).unwrap(), 6, 20, 20);
        std::fs::write(catalog_path(&dir), legacy).unwrap();

        let mut records = read_catalog_file(&dir).unwrap();
        let (restored, state) = restore_download_record(records.remove(0), 0);
        let mut state = state.unwrap_or_else(|| panic!("legacy record did not reopen: {}", restored.error));
        assert_eq!(restored.status, Status::Paused);
        assert_eq!(restored.connections, 16);
        assert_eq!(restored.category, 2);
        assert_eq!(restored.limit, Some(32 * 1024));
        let (received, _) = state.segment_snapshot();
        assert_eq!(received[0], segment_size);
        assert_eq!(received[1], 777);
        assert!(received[2..].iter().all(|&value| value == 0));
        let outcome = crate::transport::run_transfer_auto_into_with_connections(
            &resume_url, &mut state, std::sync::Arc::new(crate::transport::TransferControl::new()), 16,
            |_, _, _, _| {},
        ).unwrap();
        server.join().unwrap();
        assert_eq!(outcome, crate::transport::TransferOutcome::Completed);
        assert_eq!(std::fs::read(&destination).unwrap(), body);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn missing_or_corrupt_recovery_files_preserve_partial_and_catalog() {
        // Catalog says bytes were received but the .part is absent.
        let missing_part_dir = test_dir("missing-part");
        let missing_part_dest = missing_part_dir.join("resume.bin");
        let mut missing_part = http_record(&missing_part_dest, Status::Paused);
        missing_part.parts[0] = 5;
        missing_part.segment_lengths[0] = 10;
        write_catalog_file(&missing_part_dir, &[missing_part]).unwrap();
        let mut records = read_catalog_file(&missing_part_dir).unwrap();
        let (restored, state) = restore_download_record(records.remove(0), 0);
        assert_eq!(restored.status, Status::Error);
        assert!(state.is_none());
        assert!(!missing_part_dest.exists());

        // The zero-byte fallback must not adopt a non-empty unverified .part.
        let unexpected_part_dir = test_dir("unexpected-nonempty-part");
        let unexpected_part_dest = unexpected_part_dir.join("resume.bin");
        let unexpected_part_path = crate::transport::part_path_public(&unexpected_part_dest);
        std::fs::write(&unexpected_part_path, b"unverified").unwrap();
        write_catalog_file(&unexpected_part_dir, &[http_record(&unexpected_part_dest, Status::Paused)]).unwrap();
        let mut records = read_catalog_file(&unexpected_part_dir).unwrap();
        let (restored, state) = restore_download_record(records.remove(0), 0);
        assert_eq!(restored.status, Status::Error);
        assert!(state.is_none());
        assert_eq!(std::fs::read(&unexpected_part_path).unwrap(), b"unverified");

        // A non-empty partial without a descriptor is kept and refused.
        let missing_descriptor_dir = test_dir("missing-descriptor");
        let missing_descriptor_dest = missing_descriptor_dir.join("resume.bin");
        let missing_descriptor_part = crate::transport::part_path_public(&missing_descriptor_dest);
        std::fs::write(&missing_descriptor_part, b"hello").unwrap();
        let mut missing_descriptor = http_record(&missing_descriptor_dest, Status::Paused);
        missing_descriptor.parts[0] = 5;
        missing_descriptor.segment_lengths[0] = 10;
        write_catalog_file(&missing_descriptor_dir, &[missing_descriptor]).unwrap();
        let mut records = read_catalog_file(&missing_descriptor_dir).unwrap();
        let (restored, state) = restore_download_record(records.remove(0), 0);
        assert_eq!(restored.status, Status::Error);
        assert!(state.is_none());
        assert_eq!(std::fs::read(&missing_descriptor_part).unwrap(), b"hello");

        // A corrupt descriptor and an existing final file are not overwritten.
        let corrupt_descriptor_dir = test_dir("corrupt-descriptor");
        let corrupt_descriptor_dest = corrupt_descriptor_dir.join("resume.bin");
        let body = b"hello world";
        make_recovery(&corrupt_descriptor_dest, "http://127.0.0.1/resume.bin", body,
            &[(0, body.len() as u64 - 1, 5)]);
        let corrupt_part = crate::transport::part_path_public(&corrupt_descriptor_dest);
        let corrupt_descriptor = crate::transport::resume_path(&corrupt_descriptor_dest);
        std::fs::write(&corrupt_descriptor, b"damaged").unwrap();
        std::fs::write(&corrupt_descriptor_dest, b"existing final").unwrap();
        let mut corrupt_record = http_record(&corrupt_descriptor_dest, Status::Paused);
        corrupt_record.parts[0] = 5;
        corrupt_record.segment_lengths[0] = body.len() as u64;
        write_catalog_file(&corrupt_descriptor_dir, &[corrupt_record]).unwrap();
        let mut records = read_catalog_file(&corrupt_descriptor_dir).unwrap();
        let (restored, state) = restore_download_record(records.remove(0), 0);
        assert_eq!(restored.status, Status::Error);
        assert!(state.is_none());
        assert!(corrupt_part.is_file());
        assert_eq!(std::fs::read(&corrupt_descriptor_dest).unwrap(), b"existing final");

        // Missing catalog leaves an orphan partial untouched; corrupt catalog is not rewritten.
        let orphan_dir = test_dir("orphan");
        let orphan_dest = orphan_dir.join("resume.bin");
        let orphan_part = crate::transport::part_path_public(&orphan_dest);
        std::fs::write(&orphan_part, b"orphan").unwrap();
        assert_eq!(read_catalog_file(&orphan_dir).err().unwrap().kind(), io::ErrorKind::NotFound);
        assert_eq!(std::fs::read(&orphan_part).unwrap(), b"orphan");
        let catalog_dir = test_dir("corrupt-catalog");
        let catalog_dest = catalog_dir.join("resume.bin");
        let record = http_record(&catalog_dest, Status::Queued);
        write_catalog_file(&catalog_dir, &[record]).unwrap();
        let catalog = catalog_path(&catalog_dir);
        let mut damaged = std::fs::read(&catalog).unwrap();
        damaged[20] ^= 1;
        std::fs::write(&catalog, &damaged).unwrap();
        assert!(read_catalog_file(&catalog_dir).is_err());
        assert_eq!(std::fs::read(catalog).unwrap(), damaged);

        for dir in [missing_part_dir, unexpected_part_dir, missing_descriptor_dir, corrupt_descriptor_dir, orphan_dir, catalog_dir] {
            std::fs::remove_dir_all(dir).unwrap();
        }
    }

    #[test]
    fn completed_cancelled_and_error_records_restore_safely() {
        let dir = test_dir("states");
        let queued_dest = dir.join("queued.bin");
        let (queued, state) = restore_download_record(http_record(&queued_dest, Status::Queued), 0);
        assert_eq!(queued.status, Status::Queued);
        assert!(state.is_none());
        let complete_dest = dir.join("complete.bin");
        std::fs::write(&complete_dest, b"done").unwrap();
        let (complete, state) = restore_download_record(http_record(&complete_dest, Status::Complete), 0);
        assert_eq!(complete.status, Status::Complete);
        assert!(state.is_none());
        assert_eq!(
            crate::ui::list_progress_value(&complete, 28).as_deref(),
            Some("Completo")
        );
        let missing_complete_dest = dir.join("missing-complete.bin");
        let (missing_complete, _) = restore_download_record(http_record(&missing_complete_dest, Status::Complete), 0);
        assert_eq!(missing_complete.status, Status::Complete);
        let cancelled_dest = dir.join("cancelled.bin");
        let (cancelled, state) = restore_download_record(http_record(&cancelled_dest, Status::Cancelled), 0);
        assert_eq!(cancelled.status, Status::Cancelled);
        assert!(state.is_none());
        assert!(!crate::transport::part_path_public(&cancelled_dest).exists());

        let error_dest = dir.join("error.bin");
        let body = b"error with recoverable partial";
        let error_url = "http://127.0.0.1/error.bin";
        make_recovery(&error_dest, error_url, body, &[(0, body.len() as u64 - 1, 9)]);
        let mut error_record = http_record(&error_dest, Status::Error);
        error_record.url = error_url.into();
        error_record.parts[0] = 9;
        error_record.segment_lengths[0] = body.len() as u64;
        let (restored_error, state) = restore_download_record(error_record, 0);
        assert_eq!(restored_error.status, Status::Paused);
        assert_eq!(state.unwrap().bytes, 9);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn completed_download_stays_complete_after_final_file_is_deleted_and_app_reopens() {
        let dir = test_dir("deleted-completed-file");
        let destination = dir.join("already-complete.bin");
        std::fs::write(&destination, b"download finished").unwrap();
        let mut record = http_record(&destination, Status::Complete);
        record.total = 17;
        record.total_known = true;
        record.parts[0] = 17;
        write_catalog_file(&dir, &[record]).unwrap();

        // The file is removed after a successful download, before the next launch.
        std::fs::remove_file(&destination).unwrap();
        let record = read_catalog_file(&dir).unwrap().remove(0);
        let (restored, state) = restore_download_record(record, 0);

        assert_eq!(restored.status, Status::Complete);
        assert!(state.is_none());
        assert_eq!(
            crate::ui::list_progress_value(&restored, 28).as_deref(),
            Some("Arquivo excluído")
        );
        assert!(!restored.destination.is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn legacy_missing_completed_file_error_is_migrated_to_complete_on_reopen() {
        let dir = test_dir("legacy-deleted-completed-file");
        let destination = dir.join("already-complete.bin");
        let mut record = http_record(&destination, Status::Error);
        record.total = 100;
        record.total_known = true;
        record.parts[0] = 100;
        record.error = "O arquivo concluído não foi encontrado no destino salvo; pode ter sido apagado ou movido.".into();

        let (restored, state) = restore_download_record(record, 0);

        assert_eq!(restored.status, Status::Complete);
        assert!(state.is_none());
        assert_eq!(
            crate::ui::list_progress_value(&restored, 28).as_deref(),
            Some("Arquivo excluído")
        );

        let mut partial = http_record(&destination, Status::Error);
        partial.total = 100;
        partial.total_known = true;
        partial.parts[0] = 50;
        partial.error = "Arquivo parcial anterior não encontrado; nenhum dado foi sobrescrito.".into();
        let (partial, _) = restore_download_record(partial, 0);
        assert_eq!(partial.status, Status::Error);
        assert_eq!(
            crate::ui::list_progress_value(&partial, 28).as_deref(),
            Some("50,00%")
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn legacy_completed_error_after_missing_partial_restart_is_migrated_on_reopen() {
        let dir = test_dir("legacy-missing-partial-after-complete");
        let destination = dir.join("already-complete.bin");
        let mut record = http_record(&destination, Status::Error);
        record.total = 100;
        record.total_known = true;
        record.parts[0] = 100;
        // This is the catalog state produced by the older recovery path after
        // it had already replaced the original completed-file error message.
        record.error = "Arquivo parcial anterior não encontrado; nenhum dado foi sobrescrito.".into();
        write_catalog_file(&dir, &[record]).unwrap();

        let persisted = read_catalog_file(&dir).unwrap().remove(0);
        let (restored, state) = restore_download_record(persisted, 0);

        assert_eq!(restored.status, Status::Complete);
        assert!(state.is_none());
        assert_eq!(
            crate::ui::list_progress_value(&restored, 28).as_deref(),
            Some("Arquivo excluído")
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    fn legacy_catalog(bytes: &[u8], version: u32, slots: usize, connections: u8) -> Vec<u8> {
        let mut body = bytes[..bytes.len() - 32].to_vec();
        const ARRAY_OFFSET: usize = 46;
        body.drain(ARRAY_OFFSET + 32 * 8 + slots * 8..ARRAY_OFFSET + 32 * 8 * 2);
        body.drain(ARRAY_OFFSET + slots * 8..ARRAY_OFFSET + 32 * 8);
        body[8..12].copy_from_slice(&version.to_le_bytes());
        if version >= 2 {
            body[36] = connections;
        } else {
            body.remove(36);
        }
        let mut legacy = CatalogReader {
            contents: &body,
            offset: ARRAY_OFFSET + slots * 8 * 2 - usize::from(version == 1),
        };
        for _ in 0..5 { legacy.string().unwrap(); }
        if version >= 4 {
            legacy.string().unwrap();
            legacy.string().unwrap();
            legacy.u64().unwrap();
            legacy.u64().unwrap();
        }
        if version >= 5 { legacy.u64().unwrap(); }
        if version >= 6 {
            legacy.string().unwrap();
            legacy.string().unwrap();
        }
        body.truncate(legacy.offset);
        let digest = ring::digest::digest(&ring::digest::SHA256, &body);
        body.extend_from_slice(digest.as_ref());
        body
    }
    #[test]
    fn catalog_v1_migrates_to_default_eight_connections() {
        let mut d=Download::demo();
        d.real=true;
        d.id=21;
        d.name="arquivo.bin".into();
        d.destination=std::env::temp_dir().join("fluxodm-v1-migration-test.bin").to_string_lossy().into();
        d.url="https://example.org/arquivo.bin".into();
        d.connections=2;
        let bytes=write_catalog(&[d]).unwrap();
        let body = legacy_catalog(&bytes, 1, 8, 8);
        let original=read_catalog(&body).unwrap();
        assert_eq!(original.len(),1);
        assert_eq!(original[0].connections,8);
        assert_eq!(original[0].id,21);
        let new=write_catalog(&original).unwrap();
        assert_eq!(read_catalog(&new).unwrap()[0].connections,8);
    }
    #[test]
    fn catalog_v2_migrates_eight_slots_into_thirty_two_without_losing_progress() {
        let mut task = Download::demo();
        task.real = true;
        task.id = 301;
        task.name = "legacy.bin".into();
        task.destination = std::env::temp_dir().join("fluxodm-v2-migration-test.bin").to_string_lossy().into_owned();
        task.url = "https://example.org/legacy.bin".into();
        task.connections = 4;
        task.parts = [0; 32];
        task.segment_lengths = [0; 32];
        task.parts[7] = 123;
        task.segment_lengths[7] = 456;
        let bytes = write_catalog(&[task]).unwrap();
        let body = legacy_catalog(&bytes, 2, 8, 4);
        let recovered = read_catalog(&body).unwrap();
        assert_eq!(recovered.len(), 1);
        assert_eq!(recovered[0].connections, 4);
        assert_eq!(recovered[0].parts[7], 123);
        assert_eq!(recovered[0].segment_lengths[7], 456);
        assert!(recovered[0].parts[8..].iter().all(|&n| n == 0));
        let migrated = write_catalog(&recovered).unwrap();
        assert_eq!(read_catalog(&migrated).unwrap()[0].parts[7], 123);
    }
    #[test]
    fn catalog_v7_roundtrips_thirty_two_physical_segments() {
        let mut task = Download::demo();
        task.real = true;
        task.id = 302;
        task.name = "thirty-two.bin".into();
        task.destination = std::env::temp_dir().join("fluxodm-v7-thirty-two.bin").to_string_lossy().into_owned();
        task.url = "https://example.org/thirty-two.bin".into();
        task.connections = 32;
        task.parts = std::array::from_fn(|i| i as u64 * 1024);
        task.segment_lengths = [65536; 32];
        let bytes = write_catalog(&[task]).unwrap();
        let recovered = read_catalog(&bytes).unwrap();
        assert_eq!(recovered[0].connections, 32);
        assert_eq!(recovered[0].parts[31], 31 * 1024);
        assert_eq!(recovered[0].segment_lengths[31], 65536);
    }
    #[test]
    fn catalogs_v1_through_v6_load_and_normalize_legacy_connection_counts() {
        let mut task = Download::demo();
        task.real = true;
        task.id = 303;
        task.name = "legacy-versions.bin".into();
        task.destination = std::env::temp_dir().join("fluxodm-legacy-versions.bin").to_string_lossy().into_owned();
        task.url = "https://example.org/legacy-versions.bin".into();
        task.connections = 16;
        task.parts = [0; 32];
        task.segment_lengths = [0; 32];
        task.parts[7] = 123;
        task.segment_lengths[7] = 456;
        let current = write_catalog(&[task]).unwrap();
        for version in 1..=6 {
            let slots = if version >= 3 { 20 } else { 8 };
            let legacy = legacy_catalog(&current, version, slots, 20);
            let loaded = read_catalog(&legacy).unwrap();
            assert_eq!(loaded[0].connections, if version == 1 { 8 } else { 16 }, "catalog v{version}");
            assert_eq!(loaded[0].parts[7], 123, "catalog v{version}");
            assert_eq!(loaded[0].segment_lengths[7], 456, "catalog v{version}");
            assert!(loaded[0].parts[slots..].iter().all(|&value| value == 0));
        }
    }
    #[test]
    fn catalog_roundtrip_and_corruption_rejected() {
        let mut d = Download::demo();
        d.real = true;
        d.id = 7;
        d.name = "arquivo.bin".into();
        d.url = "https://example.com/arquivo.bin".into();
        d.destination = std::env::temp_dir()
            .join("fluxodm-catalog-test.bin")
            .to_string_lossy()
            .into_owned();
        d.status = Status::Paused;
        d.parts = { let mut slots = [0u64; 32]; slots[0] = 100; slots };
        d.segment_lengths = { let mut slots = [0u64; 32]; slots[0] = 200; slots };
        d.last_rate = 12_345;
        d.last_remaining = 67;
        let bytes = write_catalog(&[d]).unwrap();
        let decoded = read_catalog(&bytes).unwrap();
        assert_eq!(decoded.len(), 1);
        assert_eq!(decoded[0].id, 7);
        assert_eq!(decoded[0].parts[0], 100);
        assert_eq!(decoded[0].status, Status::Paused);
        assert_eq!(decoded[0].last_rate, 0);
        assert_eq!(decoded[0].last_remaining, 0);
        let mut tampered = bytes;
        tampered[35] ^= 1;
        assert!(read_catalog(&tampered).is_err());
    }
    #[test]
    fn catalog_survives_disk_replacement_without_losing_entries() {
        let id = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("fluxodm-catalog-v005-{}-{id}", std::process::id()));
        let mut d = Download::demo();
        d.real = true;
        d.id = 99;
        d.name = "persistido.bin".into();
        d.url = "https://example.net/persistido.bin".into();
        d.destination = dir.join("persistido.bin").to_string_lossy().into_owned();
        d.status = Status::Queued;
        d.limit = Some(48 * 1024);
        write_catalog_file(&dir, &[d.clone()]).unwrap();
        let first = read_catalog_file(&dir).unwrap();
        assert_eq!(first.len(), 1);
        assert_eq!(first[0].status, Status::Queued);
        assert_eq!(first[0].limit, Some(48 * 1024));
        d.status = Status::Paused;
        d.total = 8;
        d.parts = { let mut slots = [0u64; 32]; slots[0] = 4; slots };
        write_catalog_file(&dir, &[d]).unwrap();
        let second = read_catalog_file(&dir).unwrap();
        assert_eq!(second.len(), 1);
        assert_eq!(second[0].parts[0], 4);
        assert_eq!(second[0].status, Status::Paused);
        assert_eq!(second[0].limit, Some(48 * 1024));
        assert!(!dir.join("downloads-v1.dat.new").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }
    #[test]
    fn active_downloads_restore_as_paused_not_auto_started() {
        let mut d = Download::demo();
        d.real = true;
        d.id = 13;
        d.url = "http://example.com/file".into();
        d.destination = std::env::temp_dir()
            .join("fluxodm-restart-test.bin")
            .to_string_lossy()
            .into_owned();
        d.status = Status::Running;
        assert_eq!(
            read_catalog(&write_catalog(&[d]).unwrap()).unwrap()[0].status,
            Status::Paused
        );
    }

    fn startup_plan(dir: &Path, id: u64) -> QueuePlan {
        let mut plan = QueuePlan::new(dir);
        plan.global_concurrency = 1;
        let queue = plan.get_mut(1).unwrap();
        queue.start_on_launch = true;
        queue.active = true;
        queue.concurrency = 1;
        plan.assign(id, 1);
        plan
    }

    #[test]
    fn legacy_pause_without_reason_preserves_partial_and_never_auto_resumes() {
        let dir = test_dir("legacy-pause-reason");
        let path = dir.join("legacy.bin");
        let mut record = http_record(&path, Status::Paused);
        record.pause_reason = PauseReason::Shutdown;
        let body = b"legacy partial preserved";
        make_recovery(&path, &record.url, body, &[(0, body.len() as u64 - 1, 9)]);
        record.parts[0] = 9;
        record.segment_lengths[0] = body.len() as u64;
        let bytes = legacy_catalog(&write_catalog(&[record.clone()]).unwrap(), 7, 32, record.connections);
        let (restored, state) = restore_download_record(read_catalog(&bytes).unwrap().remove(0), 0);
        assert_eq!(restored.pause_reason, PauseReason::Manual);
        assert_eq!(state.as_ref().unwrap().bytes, 9);
        let plan = startup_plan(&dir, record.id);
        let mut tasks = vec![restored];
        assert!(!plan.prepare_startup(&mut tasks, true));
        assert!(plan.dispatch_candidates(&tasks).is_empty());
        assert!(plan.slot_available(record.id, &tasks)); // Explicit start is still allowed.
        drop(state);
        assert_eq!(std::fs::read(crate::transport::part_path_public(&path)).unwrap(), body[..9]);
        assert!(crate::transport::resume_path(&path).exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn quota_pause_can_become_manual_and_survives_window_expiration_and_reopen() {
        use crate::volume_quota::{Clock, QuotaConfig, VolumeQuota};
        use std::sync::{Arc, atomic::{AtomicU64, Ordering}};
        struct FakeClock(AtomicU64);
        impl Clock for FakeClock {
            fn monotonic_ms(&self) -> u64 { self.0.load(Ordering::Acquire) }
            fn wall_ms(&self) -> i64 { 10_000_000 + self.monotonic_ms() as i64 }
        }
        let dir = test_dir("manual-quota-pause");
        let clock = Arc::new(FakeClock(0.into()));
        let quota = Arc::new(VolumeQuota::open_with_clock(&dir, clock.clone()));
        quota.configure(QuotaConfig { enabled: true, size_mb: 1, period_hours: 1, warn: false }).unwrap();
        quota.reserve(1_048_576).unwrap().unwrap().commit(1_048_576).unwrap();
        let path = dir.join("quota.bin");
        let mut record = http_record(&path, Status::Paused);
        let body = b"quota partial preserved";
        make_recovery(&path, &record.url, body, &[(0, body.len() as u64 - 1, 9)]);
        record.parts[0] = 9;
        record.segment_lengths[0] = body.len() as u64;
        record.pause_reason = PauseReason::Quota;
        quota.mark_paused(record.id, true).unwrap();
        write_catalog_file(&dir, &[record.clone()]).unwrap();
        let mut loaded = read_catalog_file(&dir).unwrap().remove(0);
        assert_eq!(loaded.pause_reason, PauseReason::Quota);
        assert!(!QueuePlan::auto_resume_allowed(&loaded, false));
        assert!(can_stop_download(&loaded));
        record_manual_pause(&mut loaded, &quota).unwrap();
        assert!(!can_stop_download(&loaded));
        write_catalog_file(&dir, &[loaded]).unwrap();
        drop(quota);
        clock.0.store(3_600_001, Ordering::Release);
        let reopened = VolumeQuota::open_with_clock(&dir, clock);
        assert!(!reopened.status().unwrap().full);
        assert!(reopened.paused_ids().is_empty());
        let (restored, state) = restore_download_record(read_catalog_file(&dir).unwrap().remove(0), 0);
        assert_eq!(restored.pause_reason, PauseReason::Manual);
        assert_eq!(state.as_ref().unwrap().bytes, 9);
        let plan = startup_plan(&dir, restored.id);
        let mut tasks = vec![restored];
        assert!(!plan.prepare_startup(&mut tasks, true));
        assert!(plan.dispatch_candidates(&tasks).is_empty());
        drop(state);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn shutdown_pause_restores_and_dispatches_only_with_opt_in_and_slot() {
        let dir = test_dir("shutdown-pause");
        let path = dir.join("shutdown.bin");
        let mut record = http_record(&path, Status::Paused);
        record.pause_reason = PauseReason::Shutdown;
        let body = b"shutdown partial preserved";
        make_recovery(&path, &record.url, body, &[(0, body.len() as u64 - 1, 9)]);
        record.parts[0] = 9;
        record.segment_lengths[0] = body.len() as u64;
        write_catalog_file(&dir, &[record.clone()]).unwrap();
        let (restored, state) = restore_download_record(read_catalog_file(&dir).unwrap().remove(0), 0);
        assert_eq!(restored.pause_reason, PauseReason::Shutdown);
        assert_eq!(state.as_ref().unwrap().bytes, 9);
        let mut plan = startup_plan(&dir, record.id);
        let mut tasks = vec![restored];
        plan.get_mut(1).unwrap().start_on_launch = false;
        assert!(!plan.prepare_startup(&mut tasks, true));
        plan.get_mut(1).unwrap().start_on_launch = true;
        assert!(plan.prepare_startup(&mut tasks, true));
        assert_eq!(plan.dispatch_candidates(&tasks), [record.id]);
        let mut running = http_record(&dir.join("running.bin"), Status::Running);
        running.id += 1;
        plan.assign(running.id, 1);
        tasks.push(running);
        assert!(plan.dispatch_candidates(&tasks).is_empty());
        drop(state);
        std::fs::remove_dir_all(dir).unwrap();
    }
}

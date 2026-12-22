// Persistent HTTP download catalog, included by ui.rs.
// No migrations from the original Work project. Only this copy's LOCALAPPDATA.
use std::io::{self, Read, Write};
use std::path::Path;
const CATALOG_MAGIC: &[u8; 8] = b"FLUXCA05";
const CATALOG_VERSION: u32 = 7;
const CATALOG_MAX_SIZE: u64 = 4 * 1024 * 1024;
const CATALOG_MAX_ITEMS: usize = 1000;
const CATALOG_MAX_STRING: usize = 32768;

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
            if pending_url.is_none() && std::env::args_os().any(|arg| arg == "--host-spawn") {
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
                    if SendMessageTimeoutW(window, RESTORE_INSTANCE_MESSAGE, 0, 0, 2, 1000, &mut result) != 0 && result == 1 {
                        return None;
                    }
                    break;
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
        let (started_at, last_attempt_at, last_rate, last_remaining) = if version >= 4 {
            (reader.string()?, reader.string()?, reader.u64()?, reader.u64()?)
        } else {
            (String::new(), String::new(), 0, 0)
        };
        let cancelled_bytes = if version >= 5 { reader.u64()? } else { 0 };
        let (reference, http_username) = if version >= 6 {
            (reader.string()?, reader.string()?)
        } else { (String::new(), String::new()) };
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
        item.last_rate = last_rate;
        item.last_remaining = last_remaining;
        item.cancelled_bytes = cancelled_bytes;
        item.reference = reference;
        item.http_username = http_username;
        item.status = status;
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
    for mut d in records {
        let dest = PathBuf::from(&d.destination);
        let part = crate::transport::part_path_public(&dest);
        if d.status == Status::Complete {
            if !dest.is_file() {
                d.status = Status::Error;
                d.error = ui_text("O arquivo concluído não foi encontrado no destino salvo; pode ter sido apagado ou movido.").into();
            }
        } else if part.exists() {
            match crate::transport::load_recovery(&dest).and_then(|meta| {
                if meta.url != d.url {
                    return Err(invalid_catalog("URL da recuperação não corresponde."));
                }
                let state = crate::transport::TransferState::open_recovery(&dest, &meta)?;
                Ok(state)
            }) {
                Ok(state) => {
                    (d.parts, d.segment_lengths) = state.segment_snapshot();
                    d.total = state.total.unwrap_or(0);
                    d.total_known = state.total.is_some();
                    d.set_resume_capability(None);
                    d.status = Status::Paused;
                    d.error.clear();
                    (*APP).jobs.insert(
                        d.id,
                        RealJob {
                            worker: None,
                            state: Some(state),
                            last_time: Instant::now(),
                            last_bytes: d.downloaded(),
                        },
                    );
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
            d.error =
                "Arquivo parcial anterior não encontrado; nenhum dado foi sobrescrito.".into();
        } else {
            d.status = Status::Queued;
            d.error.clear();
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
    DestroyWindow(window);
}
#[cfg(test)]
mod persistence_catalog_tests {
    use super::*;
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
        let bytes = write_catalog(&[d]).unwrap();
        let decoded = read_catalog(&bytes).unwrap();
        assert_eq!(decoded.len(), 1);
        assert_eq!(decoded[0].id, 7);
        assert_eq!(decoded[0].parts[0], 100);
        assert_eq!(decoded[0].status, Status::Paused);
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
}

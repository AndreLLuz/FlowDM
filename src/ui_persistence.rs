// Persistent HTTP download catalog, included by ui.rs.
// No migrations from the original Work project. Only this copy's LOCALAPPDATA.
use std::io::{self, Read, Write};
use std::path::Path;
const CATALOG_MAGIC: &[u8; 8] = b"FLUXCA05";
const CATALOG_VERSION: u32 = 8;
const CATALOG_MAX_SIZE: u64 = 4 * 1024 * 1024;
const CATALOG_MAX_ITEMS: usize = 1000;
const CATALOG_MAX_STRING: usize = 32768;

include!("ui_single_instance.rs");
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
include!("ui_catalog_codec.rs");
include!("ui_catalog_file.rs");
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
include!("ui_catalog_restore.rs");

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
include!("ui_catalog_tests.rs");

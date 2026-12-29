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

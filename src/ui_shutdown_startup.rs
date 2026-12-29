unsafe fn request_shutdown() {
    save_main_window();
    (*APP).closing = true;
    (*APP).metadata_service.shutdown();
    (*APP).metadata_pending.clear();
    for (id, job) in &(*APP).torrent_jobs {
        if let Some(worker) = &job.worker {
            worker.stop();
        }
        // Running/queued torrents resume via their queue on next launch,
        // like HTTP tasks paused by shutdown.
        if let Some(idx) = torrent_index(*id) {
            let d = &mut (&mut (*APP).downloads)[idx];
            if matches!(d.status, Status::Running | Status::Queued) && torrent_can_dispatch(d) {
                d.pause_reason = PauseReason::Shutdown;
            }
        }
    }
    (*APP).torrent_dirty = true;
    for i in 0..(*APP).downloads.len() {
        if (&(*APP).downloads)[i].status == Status::Running
            && !torrent_source(&(&(*APP).downloads)[i].url)
        {
            stop_real_with_reason(i, false, PauseReason::Shutdown);
        }
    }
    (*APP).persistence_dirty = true;
    set_text(
        (*APP).main,
        ui_text("FlowDM — encerrando transferências..."),
    );
    set_text(
        item((*APP).main, 13),
        ui_text("Aguardando operações de rede terminarem; arquivos parciais serão preservados."),
    );
    if (*APP).jobs.values().all(|j| j.worker.is_none())
        && (*APP).torrent_jobs.values().all(|j| j.worker.is_none())
    {
        finish_persisted_shutdown((*APP).main);
    }
}

fn startup_argument(name: &str) -> Option<String> {
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        if arg == name {
            return args.next().map(|s| s.to_string_lossy().into_owned());
        }
    }
    None
}

#[cfg(test)]
mod startup_tests {
    use super::*;
    use std::ffi::OsString;
    use std::path::Path;

    #[test]
    fn startup_run_command_is_quoted_and_matches_only_the_current_executable() {
        let current = Path::new(r"C:\Users\Andre LL\FlowDM\fluxodm.exe");
        let current_command = r#""C:\Users\Andre LL\FlowDM\fluxodm.exe" --tray"#;
        let stale_command = r#""C:\Old FlowDM\fluxodm.exe" --tray"#;
        assert_eq!(startup_command_for(current), current_command);
        assert!(startup_command_is_enabled(current_command, current));
        assert!(!startup_command_is_enabled(stale_command, current));
        assert!(!startup_command_is_enabled(
            r#""C:\Users\Andre LL\FlowDM\fluxodm.exe""#,
            current,
        ));
        assert!(!startup_command_targets_exe("malformed command", current));
        assert!(startup_command_is_enabled(
            r#""c:/users/andre ll/flowdm/FLUXODM.EXE" --tray"#,
            current,
        ));
    }

    #[test]
    fn startup_flag_is_standalone_and_not_consumed_as_another_argument_value() {
        let args = ["fluxodm.exe", "--tray"].map(OsString::from);
        assert!(startup_flag_present(args, "--tray"));

        let args = ["fluxodm.exe", "--url", "--tray"].map(OsString::from);
        assert!(!startup_flag_present(args, "--tray"));

        let args = ["fluxodm.exe", "--url", "https://example.test/a", "--tray"].map(OsString::from);
        assert!(startup_flag_present(args, "--tray"));
    }
}

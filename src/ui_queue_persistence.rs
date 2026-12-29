unsafe fn queue_load() {
    let mut plan = match queues::read_plan(&(*APP).persistence_dir) {
        Ok(p) => p,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => QueuePlan::new(&default_folder()),
        Err(e) => {
            (*APP).queue_blocked = true;
            (*APP).queue_error = Some(e.to_string());
            QueuePlan::new(&default_folder())
        }
    };
    // A damaged HTTP history must not cause us to rewrite otherwise valid
    // queue assignments with an empty task list. Same for a damaged
    // torrent index: its tasks may be missing from the list, and
    // reconcile would drop their queue assignments on the next save.
    if (*APP).persistence_blocked || (*APP).torrent_blocked {
        (*APP).queue_blocked = true;
    }
    if !(*APP).queue_blocked {
        for q in &mut plan.queues {
            q.active = q.start_on_launch;
        }
    }
    // Migrate the old 0.0.6 preview defaults (all categories pointed to
    // Downloads) only when that original default is still in use.
    // Explicitly configured alternative paths are never overwritten.
    let mut upgraded_paths = false;
    if !(*APP).queue_blocked {
        let downloads = default_folder();
        let base = downloads.to_string_lossy().into_owned();
        for index in 1..queues::CATEGORY_FOLDER_NAMES.len() {
            let suggested = queues::category_default_folder(&downloads, index);
            // Category directories are created only when a transfer starts.
            if plan.category_dirs[index] == base {
                plan.category_dirs[index] = suggested.to_string_lossy().into_owned();
                upgraded_paths = true;
            }
        }
    }
    let startup_resumed = if (*APP).queue_blocked {
        false
    } else {
        let quota_available = (*APP).volume_quota.status().is_ok_and(|status| !status.full);
        // Torrents without file selection never auto-start.
        plan.prepare_startup_with(&mut (*APP).downloads, quota_available, |d| {
            torrent_can_dispatch(d)
        })
    };
    let reconciled = if (*APP).queue_blocked {
        false
    } else {
        plan.reconcile(&(*APP).downloads)
    };
    (*APP).remembered_paths = plan.category_dirs.clone();
    (*APP).queue_plan = plan;
    (*APP).queue_dirty = reconciled || upgraded_paths;
    if startup_resumed {
        (*APP).persistence_dirty = true;
        (*APP).torrent_dirty = true;
    }
}
unsafe fn queue_save() -> std::io::Result<()> {
    if (*APP).queue_blocked {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            ui_text("Arquivo anterior de filas inválido: gravação bloqueada para preservá-lo."),
        ));
    }
    (*APP).queue_plan.reconcile(&(*APP).downloads);
    queues::write_plan(&(*APP).persistence_dir, &(*APP).queue_plan)?;
    (*APP).queue_dirty = false;
    Ok(())
}

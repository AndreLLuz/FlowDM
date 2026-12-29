unsafe fn queue_running(queue_id: u64) -> usize {
    let busy = torrent_busy_ids();
    (*APP)
        .downloads
        .iter()
        .filter(|d| {
            d.real
                && (*APP).queue_plan.queue_for(d.id) == queue_id
                && (matches!(d.status, Status::Running | Status::Stopping)
                    || busy.contains(&d.id))
        })
        .count()
}
unsafe fn queue_slot_available(download_id: u64) -> bool {
    (*APP)
        .queue_plan
        .slot_available_with_busy(download_id, &(*APP).downloads, &torrent_busy_ids())
}
unsafe fn queue_start(queue_id: u64) {
    if (*APP).closing {
        return;
    }
    let (started, tasks) = if let Some(q) = (*APP).queue_plan.get_mut(queue_id) {
        let started = !q.active;
        q.active = true;
        (*APP).queue_dirty = true;
        (started, q.order.clone())
    } else {
        return;
    };
    if started {
        play_sound_event(2);
    }
    // Starting a queue must preserve individual manual pauses.
    let quota_available = (*APP).volume_quota.status().is_ok_and(|status| !status.full);
    for d in &mut (*APP).downloads {
        if d.real
            && tasks.contains(&d.id)
            && torrent_can_dispatch(d)
            && QueuePlan::auto_resume_allowed(d, quota_available)
        {
            d.status = Status::Queued;
            (*APP).persistence_dirty = true;
            (*APP).torrent_dirty = true;
        }
    }
    (*APP)
        .last_queue_start
        .insert(queue_id, local_minute().stamp);
    queue_dispatch();
    queue_ui_update_status();
}
unsafe fn queue_stop(queue_id: u64) {
    // Parar fila must not be bypassed by slot promotion: tasks of
    // this queue stop waiting and only return via Iniciar fila or
    // schedule.
    (*APP)
        .waiting_for_slot
        .retain(|id| (*APP).queue_plan.queue_for(*id) != queue_id);
    let stopped = if let Some(q) = (*APP).queue_plan.get_mut(queue_id) {
        let stopped = q.active;
        q.active = false;
        (*APP).queue_dirty = true;
        stopped
    } else {
        false
    };
    if stopped {
        play_sound_event(3);
    }
    (*APP)
        .last_queue_stop
        .insert(queue_id, local_minute().stamp);
    let busy = torrent_busy_ids();
    let ids: Vec<_> = (*APP)
        .downloads
        .iter()
        .enumerate()
        .filter(|(_, d)| {
            d.real
                && (d.status == Status::Running || busy.contains(&d.id))
                && (*APP).queue_plan.queue_for(d.id) == queue_id
        })
        .map(|(idx, d)| (idx, d.id))
        .collect();
    for (idx, id) in ids {
        (*APP).requeue_after_stop.insert(id);
        stop_real_with_reason(idx, false, PauseReason::Shutdown);
    }
    queue_ui_update_status();
}
unsafe fn queue_dispatch() {
    if (*APP).closing || (*APP).queue_blocked {
        return;
    }
    // Drop waiting marks of tasks that no longer exist or left Queued
    // by another path (manual pause clears its own mark as well).
    let waiting: std::collections::HashSet<u64> = (*APP)
        .waiting_for_slot
        .iter()
        .copied()
        .filter(|id| {
            (*APP)
                .downloads
                .iter()
                .any(|d| d.id == *id && d.real && d.status == Status::Queued)
        })
        .collect();
    (*APP).waiting_for_slot = waiting.clone();
    let jobs = (*APP).queue_plan.dispatch_candidates_with(
        &(*APP).downloads,
        &torrent_busy_ids(),
        &waiting,
        |d| torrent_can_dispatch(d),
    );
    for id in jobs {
        let Some(idx) = (*APP)
            .downloads
            .iter()
            .position(|d| d.id == id && d.real && d.status == Status::Queued)
        else {
            continue;
        };
        if torrent_source(&(&(*APP).downloads)[idx].url) {
            torrent_begin_transfer(id);
        } else {
            start_real(idx);
        }
    }
}
unsafe fn queue_tick() {
    if (*APP).closing {
        return;
    }
    let now = local_minute();
    let events: Vec<_> = (*APP)
        .queue_plan
        .queues
        .iter()
        .map(|q| (q.id, queues::schedule_due(q, now)))
        .collect();
    for (id, (_, stop)) in &events {
        if *stop && (*APP).last_queue_stop.get(id) != Some(&now.stamp) {
            queue_stop(*id);
        }
    }
    for (id, (start, _)) in &events {
        if *start && (*APP).last_queue_start.get(id) != Some(&now.stamp) {
            queue_start(*id);
        }
    }
    quota_resume_tick();
    queue_dispatch();
}
unsafe fn quota_resume_tick() {
    let Ok(status) = (*APP).volume_quota.status() else { return; };
    if status.full { return; }
    let ids = (*APP).quota_paused.iter().copied().collect::<Vec<_>>();
    for id in ids {
        let Some(idx) = (*APP).downloads.iter().position(|d| d.id == id) else {
            (*APP).quota_paused.remove(&id);
            let _ = (*APP).volume_quota.clear_paused(id);
            continue;
        };
        let d = &mut (&mut (*APP).downloads)[idx];
        if d.status == Status::Paused && d.pause_reason == PauseReason::Quota {
            let queue_id = (*APP).queue_plan.queue_for(id);
            if (*APP).volume_quota.was_manually_started(id) {
                start_real(idx);
            } else if (*APP).queue_plan.get(queue_id).is_some_and(|q| q.active) {
                d.status = Status::Queued;
                (*APP).persistence_dirty = true;
            } else if queue_id == 0 {
                start_real(idx);
            }
        } else if d.pause_reason != PauseReason::Quota || matches!(d.status, Status::Cancelled | Status::Complete | Status::Error) {
            (*APP).quota_paused.remove(&id);
            let _ = (*APP).volume_quota.clear_paused(id);
        }
    }
}

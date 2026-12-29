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

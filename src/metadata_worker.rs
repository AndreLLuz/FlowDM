fn worker_loop(rx: Arc<Mutex<Receiver<Task>>>, tx: Sender<Command>, probe: Probe) {
    loop {
        let task = {
            let guard = rx.lock().unwrap();
            match guard.recv() {
                Ok(task) => task,
                Err(_) => return,
            }
        };
        let result = catch_unwind(AssertUnwindSafe(|| {
            (probe)(&task.url, task.cancel.as_ref())
        }))
        .unwrap_or(Err(MetadataError::Internal));
        if tx
            .send(Command::WorkerDone {
                flight_id: task.flight_id,
                result,
            })
            .is_err()
        {
            return;
        }
    }
}

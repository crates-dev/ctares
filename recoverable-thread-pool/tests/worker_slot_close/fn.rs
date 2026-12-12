use super::*;

fn wait_until_parked(slot: &WorkerSlot) {
    let deadline: Instant = Instant::now() + Duration::from_secs(5);
    loop {
        slot.lock_spin();
        let inner: &WorkerQueue = unsafe { &*slot.queue.get() };
        let parked: bool = inner.parker.is_some();
        slot.unlock_spin();
        if parked {
            return;
        }
        assert!(Instant::now() < deadline, "worker did not park");
        thread::yield_now();
    }
}

#[test]
fn test_close_unparks_registered_worker() {
    let slot: Arc<WorkerSlot> = Arc::new(WorkerSlot::new());
    let worker_slot: Arc<WorkerSlot> = Arc::clone(&slot);
    let (result_tx, result_rx): (Sender<bool>, Receiver<bool>) = channel();
    let worker: JoinHandle<()> = thread::spawn(move || {
        let mut batch: Vec<InlineTask> = Vec::new();
        let got_work: bool = worker_slot.park_and_drain(&mut batch);
        let _: Result<(), SendError<bool>> = result_tx.send(got_work);
    });
    wait_until_parked(&slot);
    slot.close();
    let got_work: bool = result_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(!got_work);
    worker.join().unwrap();
    slot.lock_spin();
    let inner: &WorkerQueue = unsafe { &*slot.queue.get() };
    let closed: bool = inner.closed;
    let parked: bool = inner.parker.is_some();
    let queued: usize = inner.jobs.len();
    slot.unlock_spin();
    assert!(closed);
    assert!(!parked);
    assert_eq!(queued, 0);
}

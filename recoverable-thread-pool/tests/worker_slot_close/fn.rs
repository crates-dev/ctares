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
    let parked_count: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    let worker_slot: Arc<WorkerSlot> = Arc::clone(&slot);
    let worker_parked: Arc<AtomicUsize> = Arc::clone(&parked_count);
    let (result_tx, result_rx): (Sender<bool>, Receiver<bool>) = channel();
    let worker: JoinHandle<()> = thread::spawn(move || {
        let mut batch: Vec<InlineTask> = Vec::new();
        let me: Thread = thread::current();
        let got_work: bool = worker_slot.park_and_drain(&mut batch, &me, &worker_parked);
        let _: Result<(), SendError<bool>> = result_tx.send(got_work);
    });
    wait_until_parked(&slot);
    assert_eq!(parked_count.load(Ordering::SeqCst), 1);
    slot.close(&parked_count);
    let got_work: bool = result_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(!got_work);
    worker.join().unwrap();
    assert_eq!(parked_count.load(Ordering::SeqCst), 0);
    slot.lock_spin();
    let inner: &WorkerQueue = unsafe { &*slot.queue.get() };
    let closed: bool = inner.closed;
    let parked: bool = inner.parker.is_some();
    let queued: usize = inner.jobs.len();
    slot.unlock_spin();
    assert!(closed);
    assert!(!parked);
    assert_eq!(queued, 0);
    let queue: SharedQueue = SharedQueue::new(2);
    let mut batch: Vec<InlineTask> = Vec::new();
    let me: Thread = thread::current();
    assert!(
        queue.slots[0]
            .register_park(&mut batch, &me, &queue.parked_count)
            .is_none()
    );
    assert_eq!(queue.parked_count.load(Ordering::SeqCst), 1);
    queue.slots[0].clear_park(&queue.parked_count);
    assert_eq!(queue.parked_count.load(Ordering::SeqCst), 0);
    queue.slots[0].clear_park(&queue.parked_count);
    queue.wake_any_parked(0);
    assert!(
        queue.slots[1]
            .register_park(&mut batch, &me, &queue.parked_count)
            .is_none()
    );
    queue.wake_any_parked(0);
    assert_eq!(queue.parked_count.load(Ordering::SeqCst), 0);
    let mut steal_batch: Vec<InlineTask> = Vec::new();
    assert!(!queue.slots[1].push(InlineTask::new_raw(|| {}), &queue.parked_count));
    assert!(queue.park_and_drain_or_steal(0, &mut steal_batch, &me, &queue.parked_count));
    assert_eq!(steal_batch.len(), 1);
    assert_eq!(queue.parked_count.load(Ordering::SeqCst), 0);
    steal_batch.clear();
    let shared_q: Arc<SharedQueue> = Arc::new(SharedQueue::new(2));
    let shared_q_w: Arc<SharedQueue> = Arc::clone(&shared_q);
    let wake_handle: JoinHandle<()> = thread::spawn(move || {
        wait_until_parked(&shared_q_w.slots[0]);
        assert!(!shared_q_w.slots[1].push(InlineTask::new_raw(|| {}), &shared_q_w.parked_count));
        shared_q_w.wake_any_parked(1);
    });
    assert!(shared_q.park_and_drain_or_steal(0, &mut steal_batch, &me, &shared_q.parked_count));
    assert_eq!(steal_batch.len(), 1);
    wake_handle.join().unwrap();
    steal_batch.clear();
}

#[test]
fn test_inline_task_drop_runs_destructors_for_inline_and_boxed_tasks() {
    struct DropCounter(Arc<AtomicUsize>);
    impl Drop for DropCounter {
        fn drop(&mut self) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }
    let dropped: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    let d1: DropCounter = DropCounter(Arc::clone(&dropped));
    let inline_raw: InlineTask = InlineTask::new_raw(move || {
        let _keep: DropCounter = d1;
    });
    drop(inline_raw);
    let d2: DropCounter = DropCounter(Arc::clone(&dropped));
    let inline_guarded: InlineTask = InlineTask::new_guarded(move || {
        let _keep: DropCounter = d2;
    });
    drop(inline_guarded);
    let d3: DropCounter = DropCounter(Arc::clone(&dropped));
    let big_arr: [u64; 8] = [1, 2, 3, 4, 5, 6, 7, 8];
    let boxed_raw: InlineTask = InlineTask::new_raw(move || {
        let _keep: (DropCounter, [u64; 8]) = (d3, big_arr);
    });
    drop(boxed_raw);
    let d4: DropCounter = DropCounter(Arc::clone(&dropped));
    let boxed_guarded: InlineTask = InlineTask::new_guarded(move || {
        let _keep: (DropCounter, [u64; 8]) = (d4, big_arr);
    });
    drop(boxed_guarded);
    assert_eq!(dropped.load(Ordering::SeqCst), 4);
}

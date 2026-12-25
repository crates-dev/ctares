use super::*;

fn wait_until_parked(slot: &WorkerSlot) {
    let deadline: Instant = Instant::now() + Duration::from_secs(5);
    loop {
        if slot.parked.load(Ordering::Acquire) {
            return;
        }
        assert!(Instant::now() < deadline, "worker did not park");
        thread::yield_now();
    }
}

#[test]
fn test_chase_lev_deque_grow_lifo_fifo_and_drop() {
    let deque: ChaseLevDeque = ChaseLevDeque::with_capacity(4);
    assert!(deque.pop_bottom().is_none());
    assert!(deque.steal_top().is_none());
    assert_eq!(deque.len_approx(), 0);
    let log: Arc<Mutex<Vec<usize>>> = Arc::new(Mutex::new(Vec::new()));
    for i in 0..10usize {
        let log_c: Arc<Mutex<Vec<usize>>> = Arc::clone(&log);
        deque.push_bottom(InlineTask::new_raw(move || {
            log_c.lock().unwrap().push(i);
        }));
    }
    assert_eq!(deque.len_approx(), 10);
    deque.steal_top().unwrap().run();
    deque.pop_bottom().unwrap().run();
    {
        let recorded: Vec<usize> = log.lock().unwrap().clone();
        assert_eq!(recorded, vec![0, 9]);
    }
    while let Some(task) = deque.pop_bottom() {
        task.run();
    }
    assert_eq!(deque.len_approx(), 0);
    assert!(deque.pop_bottom().is_none());
    deque.push_bottom(InlineTask::new_raw(|| {}));
    let won_top: Option<InlineTask> = deque.steal_top();
    assert!(won_top.is_some());
    assert!(deque.pop_bottom().is_none());
    let empty_deque: ChaseLevDeque = ChaseLevDeque::with_capacity(4);
    empty_deque.bottom.value.store(1, Ordering::Relaxed);
    empty_deque.top.value.store(2, Ordering::Relaxed);
    assert!(empty_deque.pop_bottom().is_none());
    empty_deque.top.value.store(2, Ordering::Relaxed);
    empty_deque.bottom.value.store(2, Ordering::Relaxed);
    let stolen_race: Arc<ChaseLevDeque> = Arc::new(ChaseLevDeque::with_capacity(4));
    for _ in 0..256usize {
        stolen_race.push_bottom(InlineTask::new_raw(|| {}));
    }
    let race_a: Arc<ChaseLevDeque> = Arc::clone(&stolen_race);
    let race_b: Arc<ChaseLevDeque> = Arc::clone(&stolen_race);
    let h1: JoinHandle<usize> = thread::spawn(move || {
        let mut n: usize = 0;
        while race_a.steal_top().is_some() {
            n += 1;
        }
        n
    });
    let h2: JoinHandle<usize> = thread::spawn(move || {
        let mut n: usize = 0;
        while race_b.steal_top().is_some() {
            n += 1;
        }
        n
    });
    let mut owner_n: usize = 0;
    while stolen_race.pop_bottom().is_some() {
        owner_n += 1;
    }
    assert_eq!(owner_n + h1.join().unwrap() + h2.join().unwrap(), 256);
    let drop_cnt: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    let drop_deque: ChaseLevDeque = ChaseLevDeque::with_capacity(2);
    for _ in 0..5usize {
        let c: Arc<AtomicUsize> = Arc::clone(&drop_cnt);
        drop_deque.push_bottom(InlineTask::new_raw(move || {
            let _: Arc<AtomicUsize> = c;
        }));
    }
    drop(drop_deque);
    assert_eq!(Arc::strong_count(&drop_cnt), 1);
}

#[test]
fn test_inbox_swap_and_spin_flag_contention() {
    let slot: WorkerSlot = WorkerSlot::new();
    let mut batch: Vec<InlineTask> = Vec::new();
    assert!(!slot.drain_inbox_swap(&mut batch));
    assert!(!slot.steal_peer_batch(&mut batch));
    let ran: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    for _ in 0..6usize {
        let r: Arc<AtomicUsize> = Arc::clone(&ran);
        let _: bool = slot.push_external(InlineTask::new_raw(move || {
            r.fetch_add(1, Ordering::SeqCst);
        }));
    }
    assert_eq!(slot.pending_approx(), 6);
    assert!(slot.steal_peer_batch(&mut batch));
    assert_eq!(batch.len(), 3);
    for task in batch.drain(..) {
        task.run();
    }
    assert!(slot.drain_inbox_swap(&mut batch));
    assert_eq!(batch.len(), 3);
    for task in batch.drain(..) {
        task.run();
    }
    assert_eq!(ran.load(Ordering::SeqCst), 6);
    assert!(!slot.drain_inbox_swap(&mut batch));
    let flag: Arc<AtomicBool> = Arc::new(AtomicBool::new(true));
    let flag_c: Arc<AtomicBool> = Arc::clone(&flag);
    let releaser: JoinHandle<()> = thread::spawn(move || {
        thread::sleep(Duration::from_millis(5));
        release_flag(&flag_c);
    });
    acquire_flag(&flag);
    release_flag(&flag);
    releaser.join().unwrap();
}

#[test]
fn test_close_unparks_registered_worker() {
    let queue: Arc<SharedQueue> = Arc::new(SharedQueue::new(2));
    let queue_w: Arc<SharedQueue> = Arc::clone(&queue);
    let (result_tx, result_rx): (Sender<bool>, Receiver<bool>) = channel();
    let worker: JoinHandle<()> = thread::spawn(move || {
        let me: Thread = thread::current();
        let mut batch: Vec<InlineTask> = Vec::new();
        let got_work: bool = queue_w.park_and_wait_batch(0, &mut batch, &me);
        let _: Result<(), SendError<bool>> = result_tx.send(got_work);
    });
    wait_until_parked(&queue.slots[0]);
    assert_eq!(queue.parked_count.load(Ordering::SeqCst), 1);
    queue.close();
    let got_work: bool = result_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(!got_work);
    worker.join().unwrap();
    assert_eq!(queue.parked_count.load(Ordering::SeqCst), 0);
    assert!(queue.slots[0].closed.load(Ordering::Acquire));
    assert!(!queue.slots[0].parked.load(Ordering::Acquire));
    assert_eq!(queue.pending_count(), 0);
    let me: Thread = thread::current();
    let mut batch: Vec<InlineTask> = Vec::new();
    queue.slots[0].push_external(InlineTask::new_raw(|| {}));
    assert!(queue.park_and_wait_batch(0, &mut batch, &me));
    batch.clear();
    queue.slots[1].push_external(InlineTask::new_raw(|| {}));
    assert!(queue.park_and_wait_batch(0, &mut batch, &me));
    batch.clear();
    let q2: SharedQueue = SharedQueue::new(2);
    assert!(q2.slots[0].register_park(&me, &q2.parked_count));
    assert_eq!(q2.parked_count.load(Ordering::SeqCst), 1);
    q2.slots[0].clear_park(&q2.parked_count);
    assert_eq!(q2.parked_count.load(Ordering::SeqCst), 0);
    q2.slots[0].clear_park(&q2.parked_count);
    q2.wake_any_parked(0);
    assert!(q2.slots[1].register_park(&me, &q2.parked_count));
    q2.wake_any_parked(0);
    assert_eq!(q2.parked_count.load(Ordering::SeqCst), 0);
    q2.slots[0].push_external(InlineTask::new_raw(|| {}));
    assert!(q2.park_and_wait_batch(0, &mut batch, &me));
    batch.clear();
    q2.slots[0].deque.push_bottom(InlineTask::new_raw(|| {}));
    q2.run_local_deque(0, &mut batch);
    batch.clear();
    q2.slots[1].push_external(InlineTask::new_raw(|| {}));
    assert!(q2.park_and_wait_batch(0, &mut batch, &me));
    batch.clear();
    assert_eq!(q2.parked_count.load(Ordering::SeqCst), 0);
    let shared_q: Arc<SharedQueue> = Arc::new(SharedQueue::new(2));
    let shared_q_w: Arc<SharedQueue> = Arc::clone(&shared_q);
    let wake_handle: JoinHandle<()> = thread::spawn(move || {
        wait_until_parked(&shared_q_w.slots[0]);
        shared_q_w.slots[1].push_external(InlineTask::new_raw(|| {}));
        shared_q_w.wake_any_parked(1);
    });
    assert!(shared_q.park_and_wait_batch(0, &mut batch, &me));
    batch.clear();
    wake_handle.join().unwrap();
    let wake_own_q: Arc<SharedQueue> = Arc::new(SharedQueue::new(2));
    let wake_own_w: Arc<SharedQueue> = Arc::clone(&wake_own_q);
    let wake_own_handle: JoinHandle<()> = thread::spawn(move || {
        wait_until_parked(&wake_own_w.slots[0]);
        wake_own_w.slots[0].push_external(InlineTask::new_raw(|| {}));
        let _: bool = wake_own_w.slots[0].wake_if_parked(&wake_own_w.parked_count);
    });
    assert!(wake_own_q.park_and_wait_batch(0, &mut batch, &me));
    batch.clear();
    wake_own_handle.join().unwrap();
    let q3: SharedQueue = SharedQueue::new(3);
    let mut rng: u64 = STEAL_RNG_SEED;
    q3.slots[2].deque.push_bottom(InlineTask::new_raw(|| {}));
    q3.slots[1].deque.push_bottom(InlineTask::new_raw(|| {}));
    let mut stolen_cnt: usize = 0;
    for _ in 0..16usize {
        if q3.try_steal_two_choice_batch(0, &mut batch, &mut rng) {
            stolen_cnt += batch.len();
            batch.clear();
        }
    }
    assert_eq!(stolen_cnt, 2);
    let q1: SharedQueue = SharedQueue::new(1);
    assert!(!q1.try_steal_two_choice_batch(0, &mut batch, &mut rng));
    let guard_one: ActiveWorkerGuard = ActiveWorkerGuard::enter(ptr::from_ref(&q1), 0);
    q1.enqueue(InlineTask::new_raw(|| {}));
    assert!(q1.slots[0].deque.pop_bottom().is_some());
    drop(guard_one);
    let guard_test: ActiveWorkerGuard = ActiveWorkerGuard::enter(ptr::from_ref(&q3), 0);
    assert!(q3.slots[1].register_park(&me, &q3.parked_count));
    q3.enqueue(InlineTask::new_raw(|| {}));
    assert_eq!(q3.parked_count.load(Ordering::SeqCst), 0);
    assert!(q3.slots[0].deque.pop_bottom().is_some());
    drop(guard_test);
    let race_deque: Arc<ChaseLevDeque> = Arc::new(ChaseLevDeque::new());
    let race_done: Arc<AtomicBool> = Arc::new(AtomicBool::new(false));
    let mut race_stealers: Vec<JoinHandle<usize>> = Vec::with_capacity(2);
    for _ in 0..2usize {
        let d_ref: Arc<ChaseLevDeque> = Arc::clone(&race_deque);
        let done_ref: Arc<AtomicBool> = Arc::clone(&race_done);
        race_stealers.push(thread::spawn(move || {
            let mut stolen: usize = 0;
            while !done_ref.load(Ordering::Relaxed) {
                if let Some(t) = d_ref.steal_top() {
                    t.run();
                    stolen += 1;
                }
            }
            while let Some(t) = d_ref.steal_top() {
                t.run();
                stolen += 1;
            }
            stolen
        }));
    }
    let mut popped: usize = 0;
    for _ in 0..25_000usize {
        race_deque.push_bottom(InlineTask::new_raw(|| {}));
        if let Some(t) = race_deque.pop_bottom() {
            t.run();
            popped += 1;
        }
    }
    race_done.store(true, Ordering::Release);
    let mut stolen_total: usize = 0;
    for h in race_stealers {
        stolen_total += h.join().unwrap();
    }
    assert_eq!(popped + stolen_total, 25_000);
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

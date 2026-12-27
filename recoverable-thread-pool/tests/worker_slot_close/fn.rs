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
    let batch_race: Arc<ChaseLevDeque> = Arc::new(ChaseLevDeque::with_capacity(16));
    let stop_race: Arc<AtomicBool> = Arc::new(AtomicBool::new(false));
    let start_race: Arc<Barrier> = Arc::new(Barrier::new(3));
    let mut steal_handles: Vec<JoinHandle<usize>> = Vec::with_capacity(2);
    for _ in 0..2usize {
        let dq: Arc<ChaseLevDeque> = Arc::clone(&batch_race);
        let done: Arc<AtomicBool> = Arc::clone(&stop_race);
        let ready: Arc<Barrier> = Arc::clone(&start_race);
        steal_handles.push(thread::spawn(move || {
            let _: BarrierWaitResult = ready.wait();
            let mut n: usize = 0;
            while !done.load(Ordering::Relaxed) {
                if dq.steal_top().is_some() {
                    n += 1;
                }
            }
            while dq.steal_top().is_some() {
                n += 1;
            }
            n
        }));
    }
    let _: BarrierWaitResult = start_race.wait();
    let mut local_pop: Vec<InlineTask> = Vec::with_capacity(8);
    let mut popped_total: usize = 0;
    let mut rounds: usize = 0;
    while rounds < 20_000 {
        for _ in 0..4usize {
            batch_race.push_bottom(InlineTask::new_raw(|| {}));
        }
        if batch_race.pop_batch_into(&mut local_pop, 8, 2) {
            popped_total += local_pop.len();
            local_pop.clear();
        }
        while batch_race.pop_bottom().is_some() {
            popped_total += 1;
        }
        if rounds & 1023 == 1023 {
            thread::yield_now();
        }
        rounds += 1;
    }
    stop_race.store(true, Ordering::Release);
    let mut stolen_sum: usize = 0;
    for h in steal_handles {
        stolen_sum += h.join().unwrap();
    }
    assert_eq!(popped_total + stolen_sum, rounds * 4);
    let refresh_deque: ChaseLevDeque = ChaseLevDeque::with_capacity(4);
    for _ in 0..4usize {
        refresh_deque.push_bottom(InlineTask::new_raw(|| {}));
    }
    assert!(refresh_deque.steal_top().is_some());
    refresh_deque.push_bottom(InlineTask::new_raw(|| {}));
    assert_eq!(refresh_deque.len_approx(), 4);
    let rollback_deque: ChaseLevDeque = ChaseLevDeque::with_capacity(8);
    for _ in 0..6usize {
        rollback_deque.push_bottom(InlineTask::new_raw(|| {}));
    }
    for _ in 0..4usize {
        assert!(rollback_deque.steal_top().is_some());
    }
    let mut rollback_dst: Vec<InlineTask> = Vec::new();
    assert!(rollback_deque.pop_batch_into(&mut rollback_dst, 8, 2));
    assert_eq!(rollback_dst.len(), 1);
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
    let empty_inbox_slot: WorkerSlot = WorkerSlot::new();
    empty_inbox_slot.inbox.len.store(1, Ordering::Release);
    assert!(!empty_inbox_slot.steal_peer_batch(&mut batch));
    assert!(!empty_inbox_slot.drain_inbox_swap(&mut batch));
    empty_inbox_slot.inbox.len.store(0, Ordering::Release);
    let q_fallback: SharedQueue = SharedQueue::new(2);
    let busy_tid: usize = SingleProducerLane::current_tid().wrapping_add(2) | 1;
    q_fallback.slots[1]
        .ring
        .owner_tid
        .store(busy_tid, Ordering::Relaxed);
    let fallback_total: usize = SP_HOME_WARMUP_TASKS + 64;
    for _ in 0..fallback_total {
        q_fallback.enqueue(InlineTask::new_raw(|| {}));
    }
    let mut drained_fb: usize = 0;
    let mut fb_buf: Vec<InlineTask> = Vec::new();
    for slot_ref in q_fallback.slots.iter() {
        while slot_ref.ring.drain_into(&mut fb_buf, false) {
            drained_fb += fb_buf.len();
            fb_buf.clear();
        }
        while slot_ref.drain_inbox_swap(&mut fb_buf) {
            drained_fb += fb_buf.len();
            fb_buf.clear();
        }
    }
    assert_eq!(drained_fb, fallback_total);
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
    assert_eq!(queue.parked_count.value.load(Ordering::SeqCst), 1);
    queue.close();
    let got_work: bool = result_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(!got_work);
    worker.join().unwrap();
    assert_eq!(queue.parked_count.value.load(Ordering::SeqCst), 0);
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
    assert!(q2.slots[0].register_park(&me, &q2.parked_count.value));
    assert_eq!(q2.parked_count.value.load(Ordering::SeqCst), 1);
    q2.slots[0].clear_park(&q2.parked_count.value);
    assert_eq!(q2.parked_count.value.load(Ordering::SeqCst), 0);
    q2.slots[0].clear_park(&q2.parked_count.value);
    q2.wake_any_parked(0);
    assert!(q2.slots[1].register_park(&me, &q2.parked_count.value));
    q2.wake_any_parked(0);
    assert_eq!(q2.parked_count.value.load(Ordering::SeqCst), 0);
    q2.slots[0].push_external(InlineTask::new_raw(|| {}));
    assert!(q2.park_and_wait_batch(0, &mut batch, &me));
    batch.clear();
    q2.slots[0].deque.push_bottom(InlineTask::new_raw(|| {}));
    SharedQueue::run_local_deque_slot(&q2.slots[0], q2.worker_count(), &mut batch);
    batch.clear();
    q2.slots[1].push_external(InlineTask::new_raw(|| {}));
    assert!(q2.park_and_wait_batch(0, &mut batch, &me));
    batch.clear();
    assert_eq!(q2.parked_count.value.load(Ordering::SeqCst), 0);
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
        let _: bool = wake_own_w.slots[0].wake_if_parked(&wake_own_w.parked_count.value);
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
    assert!(q3.slots[1].register_park(&me, &q3.parked_count.value));
    q3.enqueue(InlineTask::new_raw(|| {}));
    assert_eq!(q3.parked_count.value.load(Ordering::SeqCst), 0);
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
    let chunk_task: InlineTask = InlineTask::new_chunk(
        (0..2usize)
            .map(|_: usize| {
                let d: DropCounter = DropCounter(Arc::clone(&dropped));
                move || {
                    let _keep: DropCounter = d;
                }
            })
            .collect(),
    );
    drop(chunk_task);
    assert_eq!(dropped.load(Ordering::SeqCst), 6);
    let chunk_ran: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    let panic_chunk: InlineTask = InlineTask::new_chunk(
        [1usize, 10usize, 100usize]
            .into_iter()
            .map(|val: usize| {
                let c: Arc<AtomicUsize> = Arc::clone(&chunk_ran);
                move || {
                    c.fetch_add(val, Ordering::SeqCst);
                    if val == 10 {
                        panic!("mid-chunk panic recovery");
                    }
                }
            })
            .collect(),
    );
    panic_chunk.run();
    assert_eq!(chunk_ran.load(Ordering::SeqCst), 111);
}

#[test]
fn test_fast_ring_push_drain_wrap_steal_overflow_and_drop() {
    let ring: FastRing = FastRing::new();
    let mut batch: Vec<InlineTask> = Vec::new();
    assert!(ring.is_available_for(1));
    assert!(!ring.drain_into(&mut batch, false));
    assert!(!ring.drain_into(&mut batch, true));
    assert_eq!(ring.len_approx(), 0);
    let ran: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    for _ in 0..FAST_RING_CAP {
        let r: Arc<AtomicUsize> = Arc::clone(&ran);
        assert!(
            ring.try_push(
                1,
                InlineTask::new_raw(move || {
                    r.fetch_add(1, Ordering::Relaxed);
                }),
            )
            .is_ok()
        );
    }
    assert!(ring.is_available_for(1));
    assert!(!ring.is_available_for(2));
    assert_eq!(ring.len_approx(), FAST_RING_CAP);
    assert!(ring.try_push(2, InlineTask::new_raw(|| {})).is_err());
    assert!(ring.try_push(1, InlineTask::new_raw(|| {})).is_err());
    assert!(ring.drain_into(&mut batch, true));
    assert_eq!(batch.len(), FAST_RING_DRAIN_MAX);
    for task in batch.drain(..) {
        task.run();
    }
    while ring.drain_into(&mut batch, false) {
        for task in batch.drain(..) {
            task.run();
        }
    }
    assert_eq!(ran.load(Ordering::Acquire), FAST_RING_CAP);
    for _ in 0..32usize {
        let r: Arc<AtomicUsize> = Arc::clone(&ran);
        assert!(
            ring.try_push(
                1,
                InlineTask::new_raw(move || {
                    r.fetch_add(1, Ordering::Relaxed);
                }),
            )
            .is_ok()
        );
    }
    assert!(ring.drain_into(&mut batch, false));
    assert_eq!(batch.len(), 32);
    for task in batch.drain(..) {
        task.run();
    }
    assert_eq!(ran.load(Ordering::Acquire), FAST_RING_CAP + 32);
    let wrap_ring: FastRing = FastRing::new();
    for _ in 0..(FAST_RING_CAP - 4) {
        assert!(wrap_ring.try_push(7, InlineTask::new_raw(|| {})).is_ok());
    }
    while wrap_ring.drain_into(&mut batch, false) {
        batch.clear();
    }
    for _ in 0..16usize {
        assert!(wrap_ring.try_push(7, InlineTask::new_raw(|| {})).is_ok());
    }
    assert!(wrap_ring.drain_into(&mut batch, false));
    assert_eq!(batch.len(), 16);
    batch.clear();
    let drop_cnt: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    let drop_ring: FastRing = FastRing::new();
    for _ in 0..4usize {
        let c: Arc<AtomicUsize> = Arc::clone(&drop_cnt);
        assert!(
            drop_ring
                .try_push(
                    3,
                    InlineTask::new_raw(move || {
                        let _: Arc<AtomicUsize> = c;
                    }),
                )
                .is_ok()
        );
    }
    drop(drop_ring);
    assert_eq!(Arc::strong_count(&drop_cnt), 1);
    let race_ring: Arc<FastRing> = Arc::new(FastRing::new());
    for _ in 0..64usize {
        assert!(race_ring.try_push(1, InlineTask::new_raw(|| {})).is_ok());
    }
    let rr_a: Arc<FastRing> = Arc::clone(&race_ring);
    let rr_b: Arc<FastRing> = Arc::clone(&race_ring);
    let h_a: JoinHandle<usize> = thread::spawn(move || {
        let mut local: Vec<InlineTask> = Vec::new();
        let mut n: usize = 0;
        for _ in 0..64usize {
            if rr_a.drain_into(&mut local, true) {
                n += local.len();
                local.clear();
            }
        }
        n
    });
    let h_b: JoinHandle<usize> = thread::spawn(move || {
        let mut local: Vec<InlineTask> = Vec::new();
        let mut n: usize = 0;
        for _ in 0..64usize {
            if rr_b.drain_into(&mut local, false) {
                n += local.len();
                local.clear();
            }
        }
        n
    });
    let mut rem: Vec<InlineTask> = Vec::new();
    let mut got: usize = h_a.join().unwrap() + h_b.join().unwrap();
    while race_ring.drain_into(&mut rem, false) {
        got += rem.len();
        rem.clear();
    }
    assert_eq!(got, 64);
    let over_pool: Arc<ThreadPool> = Arc::new(ThreadPool::new(2));
    let over_done: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    let mut over_handles: Vec<JoinHandle<()>> = Vec::with_capacity(6);
    for _ in 0..6usize {
        let p: Arc<ThreadPool> = Arc::clone(&over_pool);
        let d: Arc<AtomicUsize> = Arc::clone(&over_done);
        over_handles.push(thread::spawn(move || {
            for _ in 0..400usize {
                let d_c: Arc<AtomicUsize> = Arc::clone(&d);
                assert!(
                    p.execute(move || {
                        d_c.fetch_add(1, Ordering::Relaxed);
                    })
                    .is_ok()
                );
            }
        }));
    }
    for h in over_handles {
        h.join().unwrap();
    }
    let deadline: Instant = Instant::now() + Duration::from_secs(5);
    while over_done.load(Ordering::Acquire) < 2_400 {
        assert!(Instant::now() < deadline);
        thread::yield_now();
    }
    let slot_steal: WorkerSlot = WorkerSlot::new();
    assert!(
        slot_steal
            .ring
            .try_push(9, InlineTask::new_raw(|| {}))
            .is_ok()
    );
    assert!(slot_steal.steal_peer_batch(&mut rem));
    assert_eq!(rem.len(), 1);
    rem.clear();
    let det_ring: Arc<FastRing> = Arc::new(FastRing::new());
    assert!(det_ring.try_push(11, InlineTask::new_raw(|| {})).is_ok());
    acquire_flag(&det_ring.consumer.consume_lock);
    assert!(!det_ring.drain_into(&mut rem, true));
    let det_ref: Arc<FastRing> = Arc::clone(&det_ring);
    let waiter_entered: Arc<AtomicBool> = Arc::new(AtomicBool::new(false));
    let waiter_entered_c: Arc<AtomicBool> = Arc::clone(&waiter_entered);
    let waiter: JoinHandle<bool> = thread::spawn(move || {
        let mut local: Vec<InlineTask> = Vec::new();
        waiter_entered_c.store(true, Ordering::Release);
        det_ref.drain_into(&mut local, false)
    });
    while !waiter_entered.load(Ordering::Acquire) {
        thread::yield_now();
    }
    thread::sleep(Duration::from_millis(2));
    let raw_slot: &UnsafeCell<MaybeUninit<InlineTask>> = &det_ring.slots[0];
    let consumed: InlineTask = unsafe { ptr::read(raw_slot.get()).assume_init() };
    drop(consumed);
    det_ring.consumer.head.store(1, Ordering::Release);
    release_flag(&det_ring.consumer.consume_lock);
    assert!(!waiter.join().unwrap());
    let local_panic_slot: WorkerSlot = WorkerSlot::new();
    let local_survivor: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    let surv_ref: Arc<AtomicUsize> = Arc::clone(&local_survivor);
    local_panic_slot
        .deque
        .push_bottom(InlineTask::new_raw(move || {
            surv_ref.fetch_add(1, Ordering::SeqCst);
        }));
    local_panic_slot.deque.push_bottom(InlineTask::new_raw(|| {
        panic!("expected local deque child panic");
    }));
    let mut local_panic_buf: Vec<InlineTask> = Vec::new();
    SharedQueue::run_local_deque_slot(&local_panic_slot, 1, &mut local_panic_buf);
    assert_eq!(local_survivor.load(Ordering::SeqCst), 1);
}

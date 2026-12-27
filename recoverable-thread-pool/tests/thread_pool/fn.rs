use super::*;

#[test]
fn test() {
    let thread_pool: ThreadPool = ThreadPool::new(1);
    let first_res: Result<(), SendError<Box<dyn RecoverableFunction>>> =
        thread_pool.execute(|| {
            println!("first");
        });
    println!("{first_res:?}");
    let panic_res: Result<(), SendError<Box<dyn RecoverableFunction>>> = thread_pool
        .execute_with_catch(
            || {
                panic!("[panic]");
            },
            |err: &str| {
                println!("Catch panic {err}");
            },
        );
    println!("{panic_res:?}");
    let second_res: Result<(), SendError<Box<dyn RecoverableFunction>>> = thread_pool
        .execute_with_catch_finally(
            || {
                panic!("[panic]");
            },
            |_err: &str| {
                panic!("[panic]");
            },
            || {
                println!("finally");
            },
        );
    println!("{second_res:?}");
    sleep(Duration::from_secs(10));
}

#[tokio::test(flavor = "multi_thread")]
async fn async_test() {
    let thread_pool: ThreadPool = ThreadPool::new(1);
    let first_res: Result<(), SendError<Box<dyn RecoverableFunction>>> =
        thread_pool.async_execute(|| async {
            println!("first");
        });
    println!("{first_res:?}");
    let panic_res: Result<(), SendError<Box<dyn RecoverableFunction>>> = thread_pool
        .async_execute_with_catch(
            || async {
                panic!("[panic]");
            },
            |err: Arc<String>| async move {
                println!("Catch panic {err}");
            },
        );
    println!("{panic_res:?}");
    let second_res: Result<(), SendError<Box<dyn RecoverableFunction>>> = thread_pool
        .async_execute_with_catch_finally(
            || async {
                panic!("[panic]");
            },
            |_err: Arc<String>| async {
                panic!("[panic]");
            },
            || async {
                println!("finally");
            },
        );
    println!("{second_res:?}");
    sleep(Duration::from_secs(10));
}

#[test]
fn test_zero_worker_pool_and_debug() {
    let pool: ThreadPool = ThreadPool::new(0);
    let debug_str: String = format!("{pool:?}");
    assert!(debug_str.contains("SharedQueue"));
    let live_pool: ThreadPool = ThreadPool::new(1);
    let done: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    for target in [&pool, &live_pool] {
        let done_raw: Arc<AtomicUsize> = Arc::clone(&done);
        let raw_res: Result<(), SendError<Box<dyn RecoverableFunction>>> =
            target.execute(move || {
                done_raw.fetch_add(1, Ordering::SeqCst);
            });
        let done_guarded: Arc<AtomicUsize> = Arc::clone(&done);
        let guarded_res: Result<(), SendError<Box<dyn RecoverableFunction>>> = target
            .execute_with_catch(
                move || {
                    done_guarded.fetch_add(1, Ordering::SeqCst);
                },
                |_err: &str| {},
            );
        assert_eq!(raw_res.is_ok(), guarded_res.is_ok());
    }
    while done.load(Ordering::SeqCst) < 2 {
        yield_now();
    }
    drop(live_pool);
    sleep(Duration::from_millis(20));
}

#[test]
fn test_worker_new_normal_and_poisoned_receiver() {
    type Job = Box<dyn RecoverableFunction>;
    let (tx, rx): (Sender<Job>, Receiver<Job>) = channel();
    let shared_rx: Arc<Mutex<Receiver<Job>>> = Arc::new(Mutex::new(rx));
    let worker: Worker = Worker::new(7, Arc::clone(&shared_rx)).unwrap();
    assert_eq!(worker.get_id(), 7);
    let (done_tx, done_rx): (Sender<usize>, Receiver<usize>) = channel();
    let done_a: Arc<Mutex<Sender<usize>>> = Arc::new(Mutex::new(done_tx.clone()));
    assert!(
        tx.send(Box::new(move || {
            let _: Result<(), SendError<usize>> = done_a.lock().unwrap().send(1);
        }))
        .is_ok()
    );
    assert!(
        tx.send(Box::new(|| {
            panic!("worker panic recovery");
        }))
        .is_ok()
    );
    let done_b: Arc<Mutex<Sender<usize>>> = Arc::new(Mutex::new(done_tx.clone()));
    assert!(
        tx.send(Box::new(move || {
            let _: Result<(), SendError<usize>> = done_b.lock().unwrap().send(2);
        }))
        .is_ok()
    );
    assert_eq!(done_rx.recv_timeout(Duration::from_secs(5)).unwrap(), 1);
    assert_eq!(done_rx.recv_timeout(Duration::from_secs(5)).unwrap(), 2);
    drop(tx);
    let (tx2, rx2): (Sender<Job>, Receiver<Job>) = channel();
    let poisoned_rx: Arc<Mutex<Receiver<Job>>> = Arc::new(Mutex::new(rx2));
    let poison_clone: Arc<Mutex<Receiver<Job>>> = Arc::clone(&poisoned_rx);
    let poison_handle: JoinHandle<()> = spawn(move || {
        let _guard: MutexGuard<'_, Receiver<Job>> = poison_clone.lock().unwrap();
        panic!("poison mutex intentionally");
    });
    let _: Result<(), Box<dyn Any + Send>> = poison_handle.join();
    let poisoned_worker: Worker = Worker::new(8, Arc::clone(&poisoned_rx)).unwrap();
    assert_eq!(poisoned_worker.get_id(), 8);
    let (done_tx2, done_rx2): (Sender<usize>, Receiver<usize>) = channel();
    let done_sync2: Arc<Mutex<Sender<usize>>> = Arc::new(Mutex::new(done_tx2));
    assert!(
        tx2.send(Box::new(move || {
            let _: Result<(), SendError<usize>> = done_sync2.lock().unwrap().send(99);
        }))
        .is_ok()
    );
    assert_eq!(done_rx2.recv_timeout(Duration::from_secs(5)).unwrap(), 99);
    drop(tx2);
    sleep(Duration::from_millis(20));
}

#[test]
fn test_non_pow2_stealing_and_burst_contention() {
    let pool3: ThreadPool = ThreadPool::new(3);
    let entered: Arc<Barrier> = Arc::new(Barrier::new(2));
    let release: Arc<Barrier> = Arc::new(Barrier::new(2));
    let entered_w: Arc<Barrier> = Arc::clone(&entered);
    let release_w: Arc<Barrier> = Arc::clone(&release);
    assert!(
        pool3
            .execute(move || {
                let _: BarrierWaitResult = entered_w.wait();
                let _: BarrierWaitResult = release_w.wait();
            })
            .is_ok()
    );
    let _: BarrierWaitResult = entered.wait();
    let batch_done: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    for _ in 0..64usize {
        let done: Arc<AtomicUsize> = Arc::clone(&batch_done);
        assert!(
            pool3
                .execute(move || {
                    done.fetch_add(1, Ordering::SeqCst);
                })
                .is_ok()
        );
    }
    while batch_done.load(Ordering::SeqCst) < 64 {
        yield_now();
    }
    let _: BarrierWaitResult = release.wait();
    let count3: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    for _ in 0..200usize {
        let c: Arc<AtomicUsize> = Arc::clone(&count3);
        assert!(
            pool3
                .execute(move || {
                    c.fetch_add(1, Ordering::SeqCst);
                })
                .is_ok()
        );
    }
    while count3.load(Ordering::SeqCst) < 200 {
        yield_now();
    }
    drop(pool3);
    let pool4: Arc<ThreadPool> = Arc::new(ThreadPool::new(4));
    let completed: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    let total_jobs: usize = 4000;
    let start_barrier: Arc<Barrier> = Arc::new(Barrier::new(4));
    let mut handles: Vec<JoinHandle<()>> = Vec::with_capacity(4);
    for _ in 0..4usize {
        let p: Arc<ThreadPool> = Arc::clone(&pool4);
        let done: Arc<AtomicUsize> = Arc::clone(&completed);
        let barrier: Arc<Barrier> = Arc::clone(&start_barrier);
        handles.push(spawn(move || {
            let _: BarrierWaitResult = barrier.wait();
            for i in 0..1000usize {
                let d: Arc<AtomicUsize> = Arc::clone(&done);
                assert!(
                    p.execute(move || {
                        d.fetch_add(1, Ordering::SeqCst);
                    })
                    .is_ok()
                );
                if i % 32 == 0 {
                    yield_now();
                }
            }
        }));
    }
    for handle in handles {
        assert!(handle.join().is_ok());
    }
    while completed.load(Ordering::SeqCst) < total_jobs {
        yield_now();
    }
    drop(pool4);
    sleep(Duration::from_millis(20));
    #[repr(align(16))]
    struct OverAligned(Arc<AtomicUsize>);
    let box_pool: ThreadPool = ThreadPool::new(2);
    let box_done: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    let big_payload: [u64; 6] = [1, 2, 3, 4, 5, 6];
    let done_large_raw: Arc<AtomicUsize> = Arc::clone(&box_done);
    assert!(
        box_pool
            .execute(move || {
                let sum: u64 = big_payload.iter().sum();
                if sum > 0 {
                    done_large_raw.fetch_add(1, Ordering::SeqCst);
                }
            })
            .is_ok()
    );
    let aligned_val: OverAligned = OverAligned(Arc::clone(&box_done));
    assert!(
        box_pool
            .execute(move || {
                let kept: OverAligned = aligned_val;
                kept.0.fetch_add(1, Ordering::SeqCst);
            })
            .is_ok()
    );
    let done_large_guarded: Arc<AtomicUsize> = Arc::clone(&box_done);
    assert!(
        box_pool
            .execute_with_catch(
                move || {
                    let sum: u64 = big_payload.iter().sum();
                    if sum > 0 {
                        done_large_guarded.fetch_add(1, Ordering::SeqCst);
                    }
                },
                |_err: &str| {},
            )
            .is_ok()
    );
    while box_done.load(Ordering::SeqCst) < 3 {
        yield_now();
    }
    drop(box_pool);
    sleep(Duration::from_millis(20));
}

#[test]
fn test_worker_count_pending_batch_and_small_burst_parallelism() {
    let zero_pool: ThreadPool = ThreadPool::new(0);
    assert_eq!(zero_pool.worker_count(), 0);
    assert_eq!(zero_pool.pending_count(), 0);
    let zero_sent: usize = zero_pool.execute_batch((0..4usize).map(|_: usize| move || {}));
    assert_eq!(zero_sent, 0);
    let pool: ThreadPool = ThreadPool::new(4);
    assert_eq!(pool.worker_count(), 4);
    let barrier: Arc<Barrier> = Arc::new(Barrier::new(4));
    let done: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    let sent: usize = pool.execute_batch((0..4usize).map(|_: usize| {
        let b: Arc<Barrier> = Arc::clone(&barrier);
        let d: Arc<AtomicUsize> = Arc::clone(&done);
        move || {
            let _: BarrierWaitResult = b.wait();
            d.fetch_add(1, Ordering::SeqCst);
        }
    }));
    assert_eq!(sent, 4);
    while done.load(Ordering::SeqCst) < 4 {
        yield_now();
    }
    assert_eq!(pool.pending_count(), 0);
    let large_done: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    let large_sent: usize = pool.execute_batch((0..256usize).map(|_: usize| {
        let d: Arc<AtomicUsize> = Arc::clone(&large_done);
        move || {
            d.fetch_add(1, Ordering::SeqCst);
        }
    }));
    assert_eq!(large_sent, 256);
    while large_done.load(Ordering::SeqCst) < 256 {
        yield_now();
    }
    let sparse_done: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    let sparse_sent: usize =
        pool.execute_batch((0..4usize).filter(|i: &usize| *i < 2).map(|_: usize| {
            let d: Arc<AtomicUsize> = Arc::clone(&sparse_done);
            move || {
                d.fetch_add(1, Ordering::SeqCst);
            }
        }));
    assert_eq!(sparse_sent, 2);
    while sparse_done.load(Ordering::SeqCst) < 2 {
        yield_now();
    }
    let single_pool: ThreadPool = ThreadPool::new(1);
    let single_done: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    let single_sent: usize = single_pool.execute_batch((0..32usize).map(|_: usize| {
        let d: Arc<AtomicUsize> = Arc::clone(&single_done);
        move || {
            d.fetch_add(1, Ordering::SeqCst);
        }
    }));
    assert_eq!(single_sent, 32);
    while single_done.load(Ordering::SeqCst) < 32 {
        yield_now();
    }
    let empty_sent: usize = single_pool.execute_batch(Vec::<fn()>::new());
    assert_eq!(empty_sent, 0);
    drop(single_pool);
    let wake_pool: ThreadPool = ThreadPool::new(2);
    sleep(Duration::from_millis(25));
    let busy_enter: Arc<Barrier> = Arc::new(Barrier::new(2));
    let busy_release: Arc<Barrier> = Arc::new(Barrier::new(2));
    let be_clone: Arc<Barrier> = Arc::clone(&busy_enter);
    let br_clone: Arc<Barrier> = Arc::clone(&busy_release);
    assert!(
        wake_pool.execute_batch([move || {
            let _: BarrierWaitResult = be_clone.wait();
            let _: BarrierWaitResult = br_clone.wait();
        }]) == 1
    );
    let _: BarrierWaitResult = busy_enter.wait();
    let busy2_enter: Arc<Barrier> = Arc::new(Barrier::new(2));
    let busy2_release: Arc<Barrier> = Arc::new(Barrier::new(2));
    let b2e_clone: Arc<Barrier> = Arc::clone(&busy2_enter);
    let b2r_clone: Arc<Barrier> = Arc::clone(&busy2_release);
    assert_eq!(
        wake_pool.execute_batch([move || {
            let _: BarrierWaitResult = b2e_clone.wait();
            let _: BarrierWaitResult = b2r_clone.wait();
        }]),
        1
    );
    let _: BarrierWaitResult = busy2_enter.wait();
    let stolen_done: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    let sd_clone: Arc<AtomicUsize> = Arc::clone(&stolen_done);
    assert_eq!(
        wake_pool.execute_batch([move || {
            sd_clone.fetch_add(1, Ordering::SeqCst);
        }]),
        1
    );
    let _: BarrierWaitResult = busy_release.wait();
    let _: BarrierWaitResult = busy2_release.wait();
    while stolen_done.load(Ordering::SeqCst) < 1 {
        yield_now();
    }
    let overflow_pool: Arc<ThreadPool> = Arc::new(ThreadPool::new(1));
    let gate_enter: Arc<Barrier> = Arc::new(Barrier::new(2));
    let gate_release: Arc<Barrier> = Arc::new(Barrier::new(2));
    let ge_clone: Arc<Barrier> = Arc::clone(&gate_enter);
    let gr_clone: Arc<Barrier> = Arc::clone(&gate_release);
    assert!(
        overflow_pool
            .execute(move || {
                let _: BarrierWaitResult = ge_clone.wait();
                let _: BarrierWaitResult = gr_clone.wait();
            })
            .is_ok()
    );
    let _: BarrierWaitResult = gate_enter.wait();
    let overflow_done: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    let od1: Arc<AtomicUsize> = Arc::clone(&overflow_done);
    assert_eq!(
        overflow_pool.execute_batch((0..8_500usize).map(move |_: usize| {
            let c: Arc<AtomicUsize> = Arc::clone(&od1);
            move || {
                c.fetch_add(1, Ordering::Relaxed);
            }
        })),
        8_500
    );
    let od_zero: Arc<AtomicUsize> = Arc::clone(&overflow_done);
    assert_eq!(
        overflow_pool.execute_batch((0..4usize).map(move |_: usize| {
            let c: Arc<AtomicUsize> = Arc::clone(&od_zero);
            move || {
                c.fetch_add(1, Ordering::Relaxed);
            }
        })),
        4
    );
    let other_pool: Arc<ThreadPool> = Arc::clone(&overflow_pool);
    let od2: Arc<AtomicUsize> = Arc::clone(&overflow_done);
    let other_handle: JoinHandle<()> = spawn(move || {
        assert_eq!(other_pool.execute_batch(Vec::<fn()>::new()), 0);
        let od_flt: Arc<AtomicUsize> = Arc::clone(&od2);
        assert_eq!(
            other_pool.execute_batch((0..6usize).filter(|i: &usize| i.is_multiple_of(2)).map(
                move |_: usize| {
                    let c: Arc<AtomicUsize> = Arc::clone(&od_flt);
                    move || {
                        c.fetch_add(1, Ordering::Relaxed);
                    }
                }
            )),
            3
        );
        assert_eq!(
            other_pool.execute_batch((0..16usize).map(move |_: usize| {
                let c: Arc<AtomicUsize> = Arc::clone(&od2);
                move || {
                    c.fetch_add(1, Ordering::Relaxed);
                }
            })),
            16
        );
    });
    let _: BarrierWaitResult = gate_release.wait();
    assert!(other_handle.join().is_ok());
    while overflow_done.load(Ordering::Acquire) < 8_523 {
        yield_now();
    }
    let od3: Arc<AtomicUsize> = Arc::clone(&overflow_done);
    assert_eq!(
        overflow_pool.execute_batch((0..200usize).map(move |_: usize| {
            let c: Arc<AtomicUsize> = Arc::clone(&od3);
            move || {
                c.fetch_add(1, Ordering::Relaxed);
            }
        })),
        200
    );
    while overflow_done.load(Ordering::Acquire) < 8_723 {
        yield_now();
    }
    sleep(Duration::from_millis(20));
    let od4: Arc<AtomicUsize> = Arc::clone(&overflow_done);
    assert_eq!(
        overflow_pool.execute_batch((0..2usize).map(move |_: usize| {
            let c: Arc<AtomicUsize> = Arc::clone(&od4);
            move || {
                c.fetch_add(1, Ordering::Relaxed);
            }
        })),
        2
    );
    while overflow_done.load(Ordering::Acquire) < 8_725 {
        yield_now();
    }
    sleep(Duration::from_millis(20));
    let parked_other_pool: Arc<ThreadPool> = Arc::clone(&overflow_pool);
    let od5: Arc<AtomicUsize> = Arc::clone(&overflow_done);
    let parked_other_handle: JoinHandle<()> = spawn(move || {
        assert_eq!(
            parked_other_pool.execute_batch((0..2usize).map(move |_: usize| {
                let c: Arc<AtomicUsize> = Arc::clone(&od5);
                move || {
                    c.fetch_add(1, Ordering::Relaxed);
                }
            })),
            2
        );
    });
    assert!(parked_other_handle.join().is_ok());
    while overflow_done.load(Ordering::Acquire) < 8_727 {
        yield_now();
    }
    let od6: Arc<AtomicUsize> = Arc::clone(&overflow_done);
    assert_eq!(
        overflow_pool.execute_batch((0..6usize).filter(|i: &usize| i.is_multiple_of(2)).map(
            move |_: usize| {
                let c: Arc<AtomicUsize> = Arc::clone(&od6);
                move || {
                    c.fetch_add(1, Ordering::Relaxed);
                }
            }
        )),
        3
    );
    while overflow_done.load(Ordering::Acquire) < 8_730 {
        yield_now();
    }
    let od7: Arc<AtomicUsize> = Arc::clone(&overflow_done);
    assert_eq!(
        overflow_pool.execute_batch((0..2usize).filter(|i: &usize| *i == 0).map(
            move |_: usize| {
                let c: Arc<AtomicUsize> = Arc::clone(&od7);
                move || {
                    c.fetch_add(1, Ordering::Relaxed);
                }
            }
        )),
        1
    );
    while overflow_done.load(Ordering::Acquire) < 8_731 {
        yield_now();
    }
    let fallback_pool: Arc<ThreadPool> = Arc::new(ThreadPool::new(2));
    let fallback_done: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    let claim_pool: Arc<ThreadPool> = Arc::clone(&fallback_pool);
    let claim_done: Arc<AtomicUsize> = Arc::clone(&fallback_done);
    let claim_handle: JoinHandle<()> = spawn(move || {
        assert_eq!(
            claim_pool.execute_batch((0..4usize).map(move |_: usize| {
                let c: Arc<AtomicUsize> = Arc::clone(&claim_done);
                move || {
                    c.fetch_add(1, Ordering::Relaxed);
                }
            })),
            4
        );
    });
    assert!(claim_handle.join().is_ok());
    for _ in 0..520usize {
        let c: Arc<AtomicUsize> = Arc::clone(&fallback_done);
        assert!(
            fallback_pool
                .execute(move || {
                    c.fetch_add(1, Ordering::Relaxed);
                })
                .is_ok()
        );
    }
    while fallback_done.load(Ordering::Acquire) < 524 {
        yield_now();
    }
    drop(fallback_pool);
    drop(overflow_pool);
    drop(wake_pool);
    drop(pool);
}

#[test]
fn test_thread_pool_throughput_benchmark() {
    #[repr(align(128))]
    struct PaddedCounter(AtomicUsize);
    static SP_COUNTERS: [PaddedCounter; 16] = [
        PaddedCounter(AtomicUsize::new(0)),
        PaddedCounter(AtomicUsize::new(0)),
        PaddedCounter(AtomicUsize::new(0)),
        PaddedCounter(AtomicUsize::new(0)),
        PaddedCounter(AtomicUsize::new(0)),
        PaddedCounter(AtomicUsize::new(0)),
        PaddedCounter(AtomicUsize::new(0)),
        PaddedCounter(AtomicUsize::new(0)),
        PaddedCounter(AtomicUsize::new(0)),
        PaddedCounter(AtomicUsize::new(0)),
        PaddedCounter(AtomicUsize::new(0)),
        PaddedCounter(AtomicUsize::new(0)),
        PaddedCounter(AtomicUsize::new(0)),
        PaddedCounter(AtomicUsize::new(0)),
        PaddedCounter(AtomicUsize::new(0)),
        PaddedCounter(AtomicUsize::new(0)),
    ];
    fn reset_counters(counters: &[PaddedCounter; 16]) {
        for c in counters {
            c.0.store(0, Ordering::Relaxed);
        }
    }
    fn sum_counters(counters: &[PaddedCounter; 16]) -> usize {
        let mut s: usize = 0;
        for c in counters {
            s += c.0.load(Ordering::Acquire);
        }
        s
    }
    let sp_pool: ThreadPool = ThreadPool::new(4);
    let sp_tasks: usize = 400_000;
    reset_counters(&SP_COUNTERS);
    let sp_start: Instant = Instant::now();
    for i in 0..sp_tasks {
        let stripe: usize = i & 15;
        assert!(
            sp_pool
                .execute(move || {
                    SP_COUNTERS[stripe].0.fetch_add(1, Ordering::Relaxed);
                })
                .is_ok()
        );
    }
    while sum_counters(&SP_COUNTERS) < sp_tasks {
        yield_now();
    }
    let sp_mops: f64 = sp_tasks as f64 * 1_000.0 / sp_start.elapsed().as_nanos() as f64;
    drop(sp_pool);
    let mp_pool: Arc<ThreadPool> = Arc::new(ThreadPool::new(4));
    let mp_producers: usize = 4;
    let mp_per_prod: usize = 100_000;
    let mp_total: usize = mp_producers * mp_per_prod;
    reset_counters(&SP_COUNTERS);
    let mp_barrier: Arc<Barrier> = Arc::new(Barrier::new(mp_producers));
    let mp_start: Instant = Instant::now();
    let mut mp_handles: Vec<JoinHandle<()>> = Vec::with_capacity(mp_producers);
    for counter in SP_COUNTERS.iter().take(mp_producers) {
        let p: Arc<ThreadPool> = Arc::clone(&mp_pool);
        let b: Arc<Barrier> = Arc::clone(&mp_barrier);
        mp_handles.push(spawn(move || {
            let _: BarrierWaitResult = b.wait();
            for _ in 0..mp_per_prod {
                assert!(
                    p.execute(move || {
                        counter.0.fetch_add(1, Ordering::Relaxed);
                    })
                    .is_ok()
                );
            }
        }));
    }
    for h in mp_handles {
        assert!(h.join().is_ok());
    }
    while sum_counters(&SP_COUNTERS) < mp_total {
        yield_now();
    }
    let mp_mops: f64 = mp_total as f64 * 1_000.0 / mp_start.elapsed().as_nanos() as f64;
    drop(mp_pool);
    let fj_pool: Arc<ThreadPool> = Arc::new(ThreadPool::new(4));
    let fj_parents: usize = 16_000;
    let fj_children: usize = 32;
    let fj_total: usize = fj_parents * fj_children;
    reset_counters(&SP_COUNTERS);
    let fj_start: Instant = Instant::now();
    for p_idx in 0..fj_parents {
        let p: Arc<ThreadPool> = Arc::clone(&fj_pool);
        let stripe: usize = p_idx & 15;
        assert!(
            fj_pool
                .execute(move || {
                    for _ in 0..fj_children {
                        assert!(
                            p.execute(move || {
                                SP_COUNTERS[stripe].0.fetch_add(1, Ordering::Relaxed);
                            })
                            .is_ok()
                        );
                    }
                })
                .is_ok()
        );
    }
    while sum_counters(&SP_COUNTERS) < fj_total {
        yield_now();
    }
    let fj_mops: f64 = fj_total as f64 * 1_000.0 / fj_start.elapsed().as_nanos() as f64;
    drop(fj_pool);
    let batch_pool: ThreadPool = ThreadPool::new(4);
    let batch_rounds: usize = 200;
    let batch_chunk: usize = 2_048;
    let batch_total: usize = batch_rounds * batch_chunk;
    reset_counters(&SP_COUNTERS);
    let batch_start: Instant = Instant::now();
    for _ in 0..batch_rounds {
        let _: usize = batch_pool.execute_batch((0..batch_chunk).map(|i: usize| {
            let stripe: usize = i & 15;
            move || {
                SP_COUNTERS[stripe].0.fetch_add(1, Ordering::Relaxed);
            }
        }));
    }
    while sum_counters(&SP_COUNTERS) < batch_total {
        yield_now();
    }
    let batch_mops: f64 = batch_total as f64 * 1_000.0 / batch_start.elapsed().as_nanos() as f64;
    drop(batch_pool);
    let non_pow2_pool: ThreadPool = ThreadPool::new(3);
    let non_pow2_done: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    for _ in 0..4_200usize {
        let d: Arc<AtomicUsize> = Arc::clone(&non_pow2_done);
        assert!(
            non_pow2_pool
                .execute(move || {
                    d.fetch_add(1, Ordering::Relaxed);
                })
                .is_ok()
        );
    }
    while non_pow2_done.load(Ordering::Acquire) < 4_200 {
        yield_now();
    }
    drop(non_pow2_pool);
    let partial_4w: ThreadPool = ThreadPool::new(4);
    let partial_done: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    let mut expected_partial: usize = 0;
    for count in [0usize, 1, 2, 3, 4, 5, 6, 7, 8, 9] {
        let d: Arc<AtomicUsize> = Arc::clone(&partial_done);
        let enq: usize =
            partial_4w.execute_batch((0..count).filter(|_: &usize| true).map(|_: usize| {
                let dc: Arc<AtomicUsize> = Arc::clone(&d);
                move || {
                    dc.fetch_add(1, Ordering::Relaxed);
                }
            }));
        assert_eq!(enq, count);
        expected_partial += count;
    }
    while partial_done.load(Ordering::Acquire) < expected_partial {
        yield_now();
    }
    drop(partial_4w);
    let partial_3w: ThreadPool = ThreadPool::new(3);
    let partial_3w_done: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    let mut expected_3w: usize = 0;
    for count in [0usize, 1, 2, 3, 4, 5, 7] {
        let d: Arc<AtomicUsize> = Arc::clone(&partial_3w_done);
        let enq: usize =
            partial_3w.execute_batch((0..count).filter(|_: &usize| true).map(|_: usize| {
                let dc: Arc<AtomicUsize> = Arc::clone(&d);
                move || {
                    dc.fetch_add(1, Ordering::Relaxed);
                }
            }));
        assert_eq!(enq, count);
        expected_3w += count;
    }
    while partial_3w_done.load(Ordering::Acquire) < expected_3w {
        yield_now();
    }
    sleep(Duration::from_millis(5));
    let wake_done: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    let wd: Arc<AtomicUsize> = Arc::clone(&wake_done);
    assert!(
        partial_3w
            .execute(move || {
                wd.fetch_add(1, Ordering::Release);
            })
            .is_ok()
    );
    while wake_done.load(Ordering::Acquire) < 1 {
        yield_now();
    }
    drop(partial_3w);
    let zero_pool: ThreadPool = ThreadPool::new(0);
    let mut zero_batch: ProducerBatch<'_, _> = zero_pool.producer_batch();
    assert!(!zero_batch.push(|| {}));
    assert_eq!(zero_batch.submitted(), 0);
    assert_eq!(zero_batch.flush(), 0);
    drop(zero_batch);
    assert_eq!(zero_pool.submit_many(8, |_: usize| || {}), 0);
    assert_eq!(zero_pool.submit_many_static(8, |_: usize| {}), 0);
    drop(zero_pool);
    let one_pool: ThreadPool = ThreadPool::new(1);
    let one_done: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    let one_ref: Arc<AtomicUsize> = Arc::clone(&one_done);
    assert_eq!(
        one_pool.submit_many(5, move |_: usize| {
            let d: Arc<AtomicUsize> = Arc::clone(&one_ref);
            move || {
                d.fetch_add(1, Ordering::Relaxed);
            }
        }),
        5
    );
    let one_ref2: Arc<AtomicUsize> = Arc::clone(&one_done);
    assert_eq!(
        one_pool.submit_many(1, move |_: usize| {
            let d: Arc<AtomicUsize> = Arc::clone(&one_ref2);
            move || {
                d.fetch_add(1, Ordering::Relaxed);
            }
        }),
        1
    );
    assert_eq!(one_pool.submit_many(0, |_: usize| || {}), 0);
    while one_done.load(Ordering::Acquire) < 6 {
        yield_now();
    }
    drop(one_pool);
    let pb3_pool: ThreadPool = ThreadPool::new(3);
    let pb3_done: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    {
        let mut pb3: ProducerBatch<'_, _> = pb3_pool.producer_batch_with_chunk_size(0);
        for idx in 0..7usize {
            let d: Arc<AtomicUsize> = Arc::clone(&pb3_done);
            assert!(pb3.push(move || {
                if idx == 3 {
                    panic!("expected batch panic");
                }
                d.fetch_add(1, Ordering::Relaxed);
            }));
        }
        assert_eq!(pb3.submitted(), 7);
    }
    let pb3_ref: Arc<AtomicUsize> = Arc::clone(&pb3_done);
    assert_eq!(
        pb3_pool.submit_many(10, move |_: usize| {
            let d: Arc<AtomicUsize> = Arc::clone(&pb3_ref);
            move || {
                d.fetch_add(1, Ordering::Relaxed);
            }
        }),
        10
    );
    let pb3_ref2: Arc<AtomicUsize> = Arc::clone(&pb3_done);
    assert_eq!(
        pb3_pool.submit_many(3 * 512 + 2, move |_: usize| {
            let d: Arc<AtomicUsize> = Arc::clone(&pb3_ref2);
            move || {
                d.fetch_add(1, Ordering::Relaxed);
            }
        }),
        3 * 512 + 2
    );
    {
        let mut pb3_flush: ProducerBatch<'_, _> = pb3_pool.producer_batch_with_chunk_size(8);
        for _ in 0..4usize {
            let d: Arc<AtomicUsize> = Arc::clone(&pb3_done);
            assert!(pb3_flush.push(move || {
                d.fetch_add(1, Ordering::Relaxed);
            }));
        }
        assert_eq!(pb3_flush.flush(), 4);
    }
    {
        let mut pb3_multi: ProducerBatch<'_, _> = pb3_pool.producer_batch_with_chunk_size(2);
        for _ in 0..7usize {
            let d: Arc<AtomicUsize> = Arc::clone(&pb3_done);
            assert!(pb3_multi.push(move || {
                d.fetch_add(1, Ordering::Relaxed);
            }));
        }
        assert_eq!(pb3_multi.submitted(), 7);
    }
    while pb3_done.load(Ordering::Acquire) < 16 + (3 * 512 + 2) + 4 + 7 {
        yield_now();
    }
    drop(pb3_pool);
    let pb4_pool: ThreadPool = ThreadPool::new(4);
    let pb4_done: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    let mut pb4_expected: usize = 0;
    for count in [0usize, 1, 2, 3, 4, 5, 6, 7, 8, 9] {
        let d: Arc<AtomicUsize> = Arc::clone(&pb4_done);
        let enq: usize = pb4_pool.submit_many(count, move |_: usize| {
            let dc: Arc<AtomicUsize> = Arc::clone(&d);
            move || {
                dc.fetch_add(1, Ordering::Relaxed);
            }
        });
        assert_eq!(enq, count);
        pb4_expected += count;
    }
    while pb4_done.load(Ordering::Acquire) < pb4_expected {
        yield_now();
    }
    reset_counters(&SP_COUNTERS);
    let pb_tasks: usize = 400_000;
    let pb_start: Instant = Instant::now();
    {
        let mut pb: ProducerBatch<'_, _> = pb4_pool.producer_batch();
        for i in 0..pb_tasks {
            let stripe: usize = i & 15;
            assert!(pb.push(move || {
                SP_COUNTERS[stripe].0.fetch_add(1, Ordering::Relaxed);
            }));
        }
        assert_eq!(pb.flush(), pb_tasks);
    }
    while sum_counters(&SP_COUNTERS) < pb_tasks {
        yield_now();
    }
    let pb_mops: f64 = pb_tasks as f64 * 1_000.0 / pb_start.elapsed().as_nanos() as f64;
    reset_counters(&SP_COUNTERS);
    let pbq_start: Instant = Instant::now();
    {
        let make_sp: fn(usize) -> _ = |stripe: usize| {
            move || {
                SP_COUNTERS[stripe].0.fetch_add(1, Ordering::Relaxed);
            }
        };
        let mut pbq: ProducerBatch<'_, _> = pb4_pool.producer_batch();
        let mut q_idx: usize = 0;
        while q_idx < pb_tasks {
            assert!(pbq.push_quad([
                make_sp(q_idx & 15),
                make_sp((q_idx + 1) & 15),
                make_sp((q_idx + 2) & 15),
                make_sp((q_idx + 3) & 15),
            ]));
            q_idx += 4;
        }
        assert_eq!(pbq.flush(), pb_tasks);
    }
    while sum_counters(&SP_COUNTERS) < pb_tasks {
        yield_now();
    }
    let pbq_mops: f64 = pb_tasks as f64 * 1_000.0 / pbq_start.elapsed().as_nanos() as f64;
    reset_counters(&SP_COUNTERS);
    let pbfn_start: Instant = Instant::now();
    {
        let mut pbfn: ProducerBatch<'_, _> = pb4_pool.producer_batch();
        assert_eq!(
            pbfn.push_batch_fn(pb_tasks, |i: usize| {
                let stripe: usize = i & 15;
                move || {
                    SP_COUNTERS[stripe].0.fetch_add(1, Ordering::Relaxed);
                }
            }),
            pb_tasks
        );
        assert_eq!(pbfn.flush(), pb_tasks);
    }
    while sum_counters(&SP_COUNTERS) < pb_tasks {
        yield_now();
    }
    let pbfn_mops: f64 = pb_tasks as f64 * 1_000.0 / pbfn_start.elapsed().as_nanos() as f64;
    {
        let d_edge: Arc<AtomicUsize> = Arc::clone(&pb4_done);
        let make_edge = move || {
            let dc: Arc<AtomicUsize> = Arc::clone(&d_edge);
            move || {
                dc.fetch_add(1, Ordering::Relaxed);
            }
        };
        let mut pb_edge: ProducerBatch<'_, _> = pb4_pool.producer_batch_with_chunk_size(2);
        assert_eq!(pb_edge.push_batch_fn(0, |_: usize| make_edge()), 0);
        assert!(pb_edge.push(make_edge()));
        assert_eq!(pb_edge.push_batch_fn(1, |_: usize| make_edge()), 1);
        assert!(pb_edge.push_quad([make_edge(), make_edge(), make_edge(), make_edge()]));
        assert_eq!(pb_edge.push_batch_fn(10, |_: usize| make_edge()), 10);
        assert_eq!(pb_edge.push_batch_fn(5, |_: usize| make_edge()), 5);
        assert_eq!(pb_edge.flush(), 21);
    }
    pb4_expected += 21;
    let zero_pb_pool: ThreadPool = ThreadPool::new(0);
    {
        let make_nop: fn() -> fn() = || || {};
        let mut zpb: ProducerBatch<'_, _> = zero_pb_pool.producer_batch();
        assert!(!zpb.push_quad([make_nop(), make_nop(), make_nop(), make_nop()]));
        assert_eq!(zpb.push_batch_fn(4, |_: usize| make_nop()), 0);
    }
    let two_pb_pool: ThreadPool = ThreadPool::new(2);
    let two_pb_done: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    {
        let d_two: Arc<AtomicUsize> = Arc::clone(&two_pb_done);
        let make_two = move || {
            let dc: Arc<AtomicUsize> = Arc::clone(&d_two);
            move || {
                dc.fetch_add(1, Ordering::Relaxed);
            }
        };
        let mut tpb: ProducerBatch<'_, _> = two_pb_pool.producer_batch_with_chunk_size(2);
        assert_eq!(tpb.push_batch_fn(5, |_: usize| make_two()), 5);
        assert!(tpb.push_quad([make_two(), make_two(), make_two(), make_two()]));
        assert_eq!(tpb.flush(), 9);
    }
    while two_pb_done.load(Ordering::Acquire) < 9 {
        yield_now();
    }
    drop(two_pb_pool);
    reset_counters(&SP_COUNTERS);
    let sm_start: Instant = Instant::now();
    for _ in 0..batch_rounds {
        let _: usize = pb4_pool.submit_many(batch_chunk, |i: usize| {
            let stripe: usize = i & 15;
            move || {
                SP_COUNTERS[stripe].0.fetch_add(1, Ordering::Relaxed);
            }
        });
    }
    while sum_counters(&SP_COUNTERS) < batch_total {
        yield_now();
    }
    let sm_mops: f64 = batch_total as f64 * 1_000.0 / sm_start.elapsed().as_nanos() as f64;
    assert_eq!(pb4_pool.submit_many_static(0, |_: usize| {}), 0);
    let pb4_zst_done: usize = pb4_pool.submit_many(6, |_: usize| || {});
    assert_eq!(pb4_zst_done, 6);
    let pb4_zst_big: usize = pb4_pool.submit_many(10, |_: usize| || {});
    assert_eq!(pb4_zst_big, 10);
    {
        let mut pb4_one: ProducerBatch<'_, _> = pb4_pool.producer_batch_with_chunk_size(1);
        for idx in 0..5usize {
            let d: Arc<AtomicUsize> = Arc::clone(&pb4_done);
            assert!(pb4_one.push(move || {
                if idx == 2 {
                    panic!("expected 4w single-chunk panic");
                }
                d.fetch_add(1, Ordering::Relaxed);
            }));
        }
        assert_eq!(pb4_one.submitted(), 5);
        assert_eq!(pb4_one.flush(), 5);
        assert_eq!(pb4_one.flush(), 5);
    }
    {
        let d_rearm: Arc<AtomicUsize> = Arc::clone(&pb4_done);
        let make_rearm = move || {
            let dc: Arc<AtomicUsize> = Arc::clone(&d_rearm);
            move || {
                dc.fetch_add(1, Ordering::Relaxed);
            }
        };
        let mut pb4_rearm: ProducerBatch<'_, _> = pb4_pool.producer_batch_with_chunk_size(4);
        assert_eq!(pb4_rearm.flush(), 0);
        assert!(pb4_rearm.push(make_rearm()));
        assert_eq!(pb4_rearm.flush(), 1);
        assert!(pb4_rearm.push(make_rearm()));
        assert_eq!(pb4_rearm.flush(), 2);
        assert_eq!(pb4_rearm.push_batch_fn(2, |_: usize| make_rearm()), 2);
        assert_eq!(pb4_rearm.flush(), 4);
        assert_eq!(pb4_rearm.push_batch_fn(20, |_: usize| make_rearm()), 20);
        assert_eq!(pb4_rearm.flush(), 24);
        let mut pb4_default: ProducerBatch<'_, _> = pb4_pool.producer_batch();
        assert_eq!(pb4_default.push_batch_fn(12, |_: usize| make_rearm()), 12);
        assert_eq!(pb4_default.flush(), 12);
        let mut pb4_exact_wave: ProducerBatch<'_, _> = pb4_pool.producer_batch_with_chunk_size(2);
        assert!(pb4_exact_wave.push(make_rearm()));
        assert_eq!(pb4_exact_wave.push_batch_fn(7, |_: usize| make_rearm()), 7);
        assert_eq!(pb4_exact_wave.flush(), 8);
    }
    pb4_expected += 44;
    {
        let mut pb4_slab_panic: ProducerBatch<'_, _> = pb4_pool.producer_batch_with_chunk_size(4);
        for idx in 0..10usize {
            let d: Arc<AtomicUsize> = Arc::clone(&pb4_done);
            assert!(pb4_slab_panic.push(move || {
                if idx == 5 {
                    panic!("expected 4w slab chunk panic");
                }
                d.fetch_add(1, Ordering::Relaxed);
            }));
        }
        assert_eq!(pb4_slab_panic.submitted(), 10);
    }
    while pb4_done.load(Ordering::Acquire) < pb4_expected + 4 + 9 {
        yield_now();
    }
    let static_panic_done: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    let static_panic_ref: Arc<AtomicUsize> = Arc::clone(&static_panic_done);
    assert_eq!(
        pb4_pool.submit_many_static(12, move |idx: usize| {
            if idx == 5 {
                panic!("expected static range panic");
            }
            static_panic_ref.fetch_add(1, Ordering::Relaxed);
        }),
        12
    );
    while static_panic_done.load(Ordering::Acquire) < 11 {
        yield_now();
    }
    let static_small_done: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    let static_small_ref: Arc<AtomicUsize> = Arc::clone(&static_small_done);
    assert_eq!(
        pb4_pool.submit_many_static(2, move |idx: usize| {
            if idx == 0 {
                panic!("expected small static range panic");
            }
            static_small_ref.fetch_add(1, Ordering::Relaxed);
        }),
        2
    );
    while static_small_done.load(Ordering::Acquire) < 1 {
        yield_now();
    }
    reset_counters(&SP_COUNTERS);
    let sms_start: Instant = Instant::now();
    for _ in 0..batch_rounds {
        let _: usize = pb4_pool.submit_many_static(batch_chunk, |i: usize| {
            let stripe: usize = i & 15;
            SP_COUNTERS[stripe].0.fetch_add(1, Ordering::Relaxed);
        });
    }
    while sum_counters(&SP_COUNTERS) < batch_total {
        yield_now();
    }
    let sms_mops: f64 = batch_total as f64 * 1_000.0 / sms_start.elapsed().as_nanos() as f64;
    drop(pb4_pool);
    let sp_ovf_pool: ThreadPool = ThreadPool::new(2);
    let ovf_enter_1: Arc<Barrier> = Arc::new(Barrier::new(2));
    let ovf_enter_2: Arc<Barrier> = Arc::new(Barrier::new(2));
    let ovf_release: Arc<Barrier> = Arc::new(Barrier::new(3));
    let e1: Arc<Barrier> = Arc::clone(&ovf_enter_1);
    let r1: Arc<Barrier> = Arc::clone(&ovf_release);
    assert_eq!(
        sp_ovf_pool.execute_batch([move || {
            let _: BarrierWaitResult = e1.wait();
            let _: BarrierWaitResult = r1.wait();
        }]),
        1
    );
    let _: BarrierWaitResult = ovf_enter_1.wait();
    let e2: Arc<Barrier> = Arc::clone(&ovf_enter_2);
    let r2: Arc<Barrier> = Arc::clone(&ovf_release);
    assert_eq!(
        sp_ovf_pool.execute_batch([move || {
            let _: BarrierWaitResult = e2.wait();
            let _: BarrierWaitResult = r2.wait();
        }]),
        1
    );
    let _: BarrierWaitResult = ovf_enter_2.wait();
    let sp_ovf_done: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    let sp_ovf_total: usize = 9_000;
    for _ in 0..sp_ovf_total {
        let c: Arc<AtomicUsize> = Arc::clone(&sp_ovf_done);
        assert!(
            sp_ovf_pool
                .execute(move || {
                    c.fetch_add(1, Ordering::Relaxed);
                })
                .is_ok()
        );
    }
    let _: BarrierWaitResult = ovf_release.wait();
    while sp_ovf_done.load(Ordering::Acquire) < sp_ovf_total {
        yield_now();
    }
    drop(sp_ovf_pool);
    println!(
        "[bench recoverable-thread-pool] sp_4w={sp_mops:.2}M/s mp_4p4w={mp_mops:.2}M/s fork_join_4w={fj_mops:.2}M/s batch_4w={batch_mops:.2}M/s producer_batch_4w={pb_mops:.2}M/s producer_batch_quad_4w={pbq_mops:.2}M/s producer_batch_fn_4w={pbfn_mops:.2}M/s submit_many_4w={sm_mops:.2}M/s submit_many_static_4w={sms_mops:.2}M/s"
    );
}

#[test]
fn test_wave25_small_batch_and_strided_range_coverage() {
    let pool4: ThreadPool = ThreadPool::new(4);
    let done4: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    let mut expected4: usize = 0;
    for count in [1usize, 3, 6, 7, 11] {
        let d: Arc<AtomicUsize> = Arc::clone(&done4);
        assert_eq!(
            pool4.submit_many(count, move |_: usize| {
                let c: Arc<AtomicUsize> = Arc::clone(&d);
                move || {
                    c.fetch_add(1, Ordering::Relaxed);
                }
            }),
            count
        );
        expected4 += count;
    }
    while done4.load(Ordering::Acquire) < expected4 {
        yield_now();
    }
    drop(pool4);
    let pool2: ThreadPool = ThreadPool::new(2);
    static STRIDED_SUM: AtomicUsize = AtomicUsize::new(0);
    STRIDED_SUM.store(0, Ordering::SeqCst);
    assert_eq!(
        pool2.submit_many_static(11, |i: usize| {
            if i == 3 {
                panic!("strided test panic");
            }
            STRIDED_SUM.fetch_add(i + 1, Ordering::Relaxed);
        }),
        11
    );
    let target_sum: usize = (1..=11usize).sum::<usize>() - 4;
    while STRIDED_SUM.load(Ordering::Acquire) < target_sum {
        yield_now();
    }
    drop(pool2);
}

#[test]
fn test_wave26_batch_unbounded_hint_and_lazy_producer_batch_coverage() {
    let pool4: ThreadPool = ThreadPool::new(4);
    let done4: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    let mut expected4: usize = 0;
    for count in [0usize, 1, 2, 3, 4, 5, 6, 7, 8, 9, 520] {
        let d: Arc<AtomicUsize> = Arc::clone(&done4);
        assert_eq!(
            pool4.execute_batch((0..count).filter(|_: &usize| true).map(move |_: usize| {
                let c: Arc<AtomicUsize> = Arc::clone(&d);
                move || {
                    c.fetch_add(1, Ordering::Relaxed);
                }
            })),
            count
        );
        expected4 += count;
    }
    while done4.load(Ordering::Acquire) < expected4 {
        yield_now();
    }
    drop(pool4);
    let pool3: ThreadPool = ThreadPool::new(3);
    let done3: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    let mut expected3: usize = 0;
    for count in [0usize, 1, 2, 3, 4, 5] {
        let d: Arc<AtomicUsize> = Arc::clone(&done3);
        assert_eq!(
            pool3.execute_batch((0..count).filter(|_: &usize| true).map(move |_: usize| {
                let c: Arc<AtomicUsize> = Arc::clone(&d);
                move || {
                    c.fetch_add(1, Ordering::Relaxed);
                }
            })),
            count
        );
        expected3 += count;
    }
    while done3.load(Ordering::Acquire) < expected3 {
        yield_now();
    }
    drop(pool3);
    let pool2: ThreadPool = ThreadPool::new(2);
    let done2: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    {
        let mut empty_pb: ProducerBatch<'_, fn()> = pool2.producer_batch();
        assert_eq!(empty_pb.flush(), 0);
    }
    {
        let mut lazy_pb: ProducerBatch<'_, _> = pool2.producer_batch();
        for _ in 0..4usize {
            let c: Arc<AtomicUsize> = Arc::clone(&done2);
            assert!(lazy_pb.push(move || {
                c.fetch_add(1, Ordering::Relaxed);
            }));
        }
        assert_eq!(lazy_pb.flush(), 4);
    }
    while done2.load(Ordering::Acquire) < 4 {
        yield_now();
    }
    drop(pool2);
}

fn make_wave28_inc_job(counter: Arc<AtomicUsize>) -> impl FnOnce() + Send + 'static {
    move || {
        counter.fetch_add(1, Ordering::Relaxed);
    }
}

#[test]
fn test_wave28_single_worker_nested_and_batch_rearm_coverage() {
    let one_pool: Arc<ThreadPool> = Arc::new(ThreadPool::new(1));
    let nested_done: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    let pool_clone: Arc<ThreadPool> = Arc::clone(&one_pool);
    let done_clone: Arc<AtomicUsize> = Arc::clone(&nested_done);
    one_pool
        .execute(move || {
            let inner_done: Arc<AtomicUsize> = Arc::clone(&done_clone);
            pool_clone
                .execute(move || {
                    inner_done.fetch_add(1, Ordering::Relaxed);
                })
                .unwrap();
        })
        .unwrap();
    while nested_done.load(Ordering::Acquire) < 1 {
        yield_now();
    }
    drop(one_pool);
    let pool4: ThreadPool = ThreadPool::new(4);
    let done4: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    {
        let mut pb: ProducerBatch<'_, _> = pool4.producer_batch_with_chunk_size(1);
        for _ in 0..3usize {
            assert!(pb.push(make_wave28_inc_job(Arc::clone(&done4))));
        }
        let d_ref: Arc<AtomicUsize> = Arc::clone(&done4);
        assert_eq!(
            pb.push_batch_fn(5, move |_: usize| make_wave28_inc_job(Arc::clone(&d_ref))),
            5
        );
        assert_eq!(pb.flush(), 8);
    }
    while done4.load(Ordering::Acquire) < 8 {
        yield_now();
    }
    drop(pool4);
}

#[test]
fn test_wave29_enqueue_many_general_and_4w_contiguous_coverage() {
    let pool3: ThreadPool = ThreadPool::new(3);
    let done3: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    let mut expected3: usize = 0;
    for n in [4usize, 15usize, 6_145usize] {
        let d_ref: Arc<AtomicUsize> = Arc::clone(&done3);
        assert_eq!(
            pool3.submit_many(n, move |_: usize| make_wave28_inc_job(Arc::clone(&d_ref))),
            n
        );
        expected3 += n;
    }
    while done3.load(Ordering::Acquire) < expected3 {
        yield_now();
    }
    drop(pool3);
    let pool4: ThreadPool = ThreadPool::new(4);
    let done4: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    let mut expected4: usize = 0;
    for n in [9usize, 10usize, 11usize, 17usize] {
        let d_ref: Arc<AtomicUsize> = Arc::clone(&done4);
        assert_eq!(
            pool4.submit_many(n, move |_: usize| make_wave28_inc_job(Arc::clone(&d_ref))),
            n
        );
        expected4 += n;
    }
    while done4.load(Ordering::Acquire) < expected4 {
        yield_now();
    }
    drop(pool4);
}

#[test]
fn test_wave30_pipelined_4w_batch_exact_tail_coverage() {
    let pool4: ThreadPool = ThreadPool::new(4);
    let done: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    let mut expected: usize = 0;
    for count in [9usize, 10, 11, 12, 17, 64] {
        let d_ref: Arc<AtomicUsize> = Arc::clone(&done);
        let accepted: usize = pool4.execute_batch((0..count).map(move |_: usize| {
            let c: Arc<AtomicUsize> = Arc::clone(&d_ref);
            move || {
                c.fetch_add(1, Ordering::Relaxed);
            }
        }));
        assert_eq!(accepted, count);
        expected += count;
    }
    while done.load(Ordering::Acquire) < expected {
        yield_now();
    }
    drop(pool4);
}

#[test]
fn test_wave31_producer_batch_non4w_push_batch_fn_coverage() {
    let pool2: ThreadPool = ThreadPool::new(2);
    let done: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    let mut expected: usize = 0;
    {
        let mut pb: ProducerBatch<'_, _> = pool2.producer_batch();
        let d_ref: Arc<AtomicUsize> = Arc::clone(&done);
        assert_eq!(
            pb.push_batch_fn(8, move |_: usize| make_wave28_inc_job(Arc::clone(&d_ref))),
            8
        );
        expected += 8;
        assert_eq!(pb.flush(), 8);
    }
    {
        let mut pb: ProducerBatch<'_, _> = pool2.producer_batch();
        let d_ref: Arc<AtomicUsize> = Arc::clone(&done);
        assert_eq!(
            pb.push_batch_fn(4_100, move |_: usize| make_wave28_inc_job(Arc::clone(
                &d_ref
            ))),
            4_100
        );
        expected += 4_100;
        assert_eq!(pb.flush(), 4_100);
    }
    {
        let mut pb: ProducerBatch<'_, _> = pool2.producer_batch_with_chunk_size(2);
        let d_ref: Arc<AtomicUsize> = Arc::clone(&done);
        assert_eq!(
            pb.push_batch_fn(3, move |_: usize| make_wave28_inc_job(Arc::clone(&d_ref))),
            3
        );
        expected += 3;
        assert_eq!(pb.flush(), 3);
    }
    {
        let mut pb: ProducerBatch<'_, _> = pool2.producer_batch_with_chunk_size(2);
        let d_ref: Arc<AtomicUsize> = Arc::clone(&done);
        assert_eq!(
            pb.push_batch_fn(10, move |_: usize| make_wave28_inc_job(Arc::clone(&d_ref))),
            10
        );
        expected += 10;
        assert_eq!(pb.flush(), 10);
    }
    {
        let mut pb: ProducerBatch<'_, _> = pool2.producer_batch_with_chunk_size(4);
        assert!(pb.push(make_wave28_inc_job(Arc::clone(&done))));
        let d_ref: Arc<AtomicUsize> = Arc::clone(&done);
        assert_eq!(
            pb.push_batch_fn(4, move |_: usize| make_wave28_inc_job(Arc::clone(&d_ref))),
            4
        );
        expected += 5;
        assert_eq!(pb.flush(), 5);
    }
    while done.load(Ordering::Acquire) < expected {
        yield_now();
    }
    drop(pool2);
}

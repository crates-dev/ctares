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
    let raw_res: Result<(), SendError<Box<dyn RecoverableFunction>>> = pool.execute(|| {});
    assert!(raw_res.is_err());
    let guarded_res: Result<(), SendError<Box<dyn RecoverableFunction>>> =
        pool.execute_with_catch(|| {}, |_err: &str| {});
    assert!(guarded_res.is_err());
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
}

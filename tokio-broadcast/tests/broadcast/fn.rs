use super::*;

#[tokio::test]
async fn test_broadcast() {
    let broadcast: Broadcast<usize> = Broadcast::new(10);
    let mut rec1: BroadcastReceiver<usize> = broadcast.subscribe();
    let mut rec2: BroadcastReceiver<usize> = broadcast.subscribe();
    broadcast.send(20).unwrap();
    assert_eq!(rec1.recv().await, Ok(20));
    assert_eq!(rec2.recv().await, Ok(20));
}

#[tokio::test]
async fn test_broadcast_default_and_receiver_count() {
    let broadcast: Broadcast<usize> = Broadcast::default();
    assert_eq!(broadcast.receiver_count(), 0);
    assert!(broadcast.send(1).is_err());
    let mut rec: BroadcastReceiver<usize> = broadcast.subscribe();
    assert_eq!(broadcast.receiver_count(), 1);
    assert!(rec.is_empty());
    assert_eq!(rec.len(), 0);
    assert_eq!(broadcast.send(7).unwrap(), 1);
    assert!(!rec.is_empty());
    assert_eq!(rec.len(), 1);
    let rec_clone: BroadcastReceiver<usize> = rec.resubscribe();
    assert_eq!(broadcast.receiver_count(), 2);
    assert!(rec.same_channel(&rec_clone));
    assert_eq!(rec.recv().await, Ok(7));
    drop(rec_clone);
    assert_eq!(broadcast.receiver_count(), 1);
    drop(rec);
    assert_eq!(broadcast.receiver_count(), 0);
}

#[test]
fn test_broadcast_blocking_recv_and_concurrent_receiver_count() {
    let broadcast: Broadcast<usize> = Broadcast::new(8);
    let mut rec: BroadcastReceiver<usize> = broadcast.subscribe();
    assert_eq!(broadcast.send(99).unwrap(), 1);
    assert_eq!(rec.blocking_recv(), Ok(99));
    drop(rec);
    assert_eq!(broadcast.receiver_count(), 0);
    assert_eq!(broadcast.send_batch([1usize, 2usize]), 0);
    let mut rx_opt: Option<BroadcastReceiver<usize>> = Some(broadcast.subscribe());
    let sent_count: usize = broadcast.send_batch((0..2usize).inspect(|idx: &usize| {
        if *idx == 1 {
            drop(rx_opt.take());
        }
    }));
    assert_eq!(sent_count, 1);
}

#[tokio::test]
async fn test_broadcast_ring_lag_close_cancel_and_async_wake() {
    let tx: Broadcast<String> = Broadcast::new(2);
    let tx_clone: Broadcast<String> = tx.clone();
    let mut rx: BroadcastReceiver<String> = tx.subscribe();
    assert!(format!("{tx:?}").contains("Broadcast"));
    assert!(format!("{rx:?}").contains("BroadcastReceiver"));
    assert_eq!(rx.try_recv(), Err(TryRecvError::Empty));
    assert_eq!(tx.send("m0".to_owned()).unwrap(), 1);
    assert_eq!(tx_clone.send("m1".to_owned()).unwrap(), 1);
    assert_eq!(tx.send("m2".to_owned()).unwrap(), 1);
    assert_eq!(rx.len(), 3);
    assert_eq!(rx.try_recv(), Err(TryRecvError::Lagged(1)));
    assert_eq!(rx.len(), 2);
    assert_eq!(rx.try_recv(), Ok("m1".to_owned()));
    assert_eq!(rx.try_recv(), Ok("m2".to_owned()));
    assert_eq!(rx.try_recv(), Err(TryRecvError::Empty));
    let cancelled: Result<Result<String, RecvError>, Elapsed> =
        timeout(Duration::from_millis(15), rx.recv()).await;
    assert!(cancelled.is_err());
    let sender_task: task::JoinHandle<()> = tokio::spawn(async move {
        sleep(Duration::from_millis(10)).await;
        assert_eq!(tx_clone.send("woken".to_owned()).unwrap(), 1);
    });
    assert_eq!(rx.recv().await, Ok("woken".to_owned()));
    sender_task.await.unwrap();
    assert_eq!(tx.send("last".to_owned()).unwrap(), 1);
    drop(tx);
    assert_eq!(rx.try_recv(), Ok("last".to_owned()));
    assert_eq!(rx.try_recv(), Err(TryRecvError::Closed));
    assert_eq!(rx.recv().await, Err(RecvError::Closed));
}

#[test]
fn test_broadcast_blocking_recv_wake_close_and_drop_accounting() {
    #[derive(Clone, Debug)]
    struct DropTracker {
        drops: Arc<AtomicUsize>,
    }
    impl Drop for DropTracker {
        fn drop(&mut self) {
            let _: usize = self.drops.fetch_add(1, Ordering::Relaxed);
        }
    }
    let drops: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    {
        let tx: Broadcast<DropTracker> = Broadcast::new(2);
        let mut rx: BroadcastReceiver<DropTracker> = tx.subscribe();
        for _ in 0..5usize {
            assert_eq!(
                tx.send(DropTracker {
                    drops: Arc::clone(&drops),
                })
                .unwrap(),
                1
            );
        }
        assert_eq!(rx.blocking_recv().unwrap_err(), RecvError::Lagged(3));
        let item: DropTracker = rx.blocking_recv().unwrap();
        drop(item);
    }
    assert_eq!(drops.load(Ordering::Relaxed), 6);
    let tx: Broadcast<u64> = Broadcast::new(4);
    let mut rx: BroadcastReceiver<u64> = tx.subscribe();
    let tx_bg: Broadcast<u64> = tx.clone();
    let waker: JoinHandle<()> = thread::spawn(move || {
        thread::sleep(Duration::from_millis(15));
        assert_eq!(tx_bg.send(777).unwrap(), 1);
    });
    assert_eq!(rx.blocking_recv(), Ok(777));
    waker.join().unwrap();
    let close_waker: JoinHandle<()> = thread::spawn(move || {
        thread::sleep(Duration::from_millis(15));
        drop(tx);
    });
    assert_eq!(rx.blocking_recv(), Err(RecvError::Closed));
    close_waker.join().unwrap();
}

#[test]
fn test_broadcast_multi_sender_multi_receiver_stress() {
    let tx: Broadcast<u64> = Broadcast::new(64);
    let barrier: Arc<Barrier> = Arc::new(Barrier::new(8));
    let mut rxs: Vec<BroadcastReceiver<u64>> = (0..4usize).map(|_: usize| tx.subscribe()).collect();
    let mut handles: Vec<JoinHandle<usize>> = Vec::with_capacity(8);
    for s_id in 0..4usize {
        let s_tx: Broadcast<u64> = tx.clone();
        let b: Arc<Barrier> = Arc::clone(&barrier);
        handles.push(thread::spawn(move || {
            b.wait();
            let mut ok: usize = 0;
            for i in 0..5_000usize {
                if s_tx.send(((s_id as u64) << 32) | (i as u64)).is_ok() {
                    ok += 1;
                }
            }
            ok
        }));
    }
    for mut rx in rxs.drain(..) {
        let b: Arc<Barrier> = Arc::clone(&barrier);
        handles.push(thread::spawn(move || {
            b.wait();
            let mut got: usize = 0;
            loop {
                match rx.blocking_recv() {
                    Ok(_) => got += 1,
                    Err(RecvError::Lagged(_)) => {}
                    Err(RecvError::Closed) => break,
                }
            }
            got
        }));
    }
    drop(tx);
    let mut sent_total: usize = 0;
    for (idx, h) in handles.into_iter().enumerate() {
        let count: usize = h.join().unwrap();
        if idx < 4 {
            sent_total += count;
        } else {
            assert!(count > 0);
        }
    }
    assert_eq!(sent_total, 20_000);
}

#[test]
fn test_broadcast_send_batch_and_try_recv_batch_into() {
    let tx: Broadcast<u64> = Broadcast::new(64);
    let mut rx: BroadcastReceiver<u64> = tx.subscribe();
    let mut out: Vec<u64> = Vec::new();
    assert_eq!(rx.try_recv_batch_into(&mut out, 0), Ok(0));
    assert_eq!(
        rx.try_recv_batch_into(&mut out, 8),
        Err(TryRecvError::Empty)
    );
    let exact_chunk: usize = tx.send_batch(0..64u64);
    assert_eq!(exact_chunk, 64);
    assert_eq!(rx.try_recv_batch_into(&mut out, 64), Ok(64));
    assert_eq!(out, (0..64u64).collect::<Vec<u64>>());
    out.clear();
    let slice_empty: [u64; 0] = [];
    assert_eq!(tx.send_slice(&slice_empty), 0);
    let slice_64: Vec<u64> = (0..64u64).collect();
    assert_eq!(tx.send_slice(&slice_64), 64);
    assert_eq!(rx.try_recv_batch_into(&mut out, 64), Ok(64));
    assert_eq!(out, slice_64);
    out.clear();
    let slice_70: Vec<u64> = (100..170u64).collect();
    assert_eq!(tx.send_slice(&slice_70), 70);
    assert_eq!(
        rx.try_recv_batch_into(&mut out, 64),
        Err(TryRecvError::Lagged(6))
    );
    assert_eq!(rx.try_recv_batch_into(&mut out, 64), Ok(64));
    assert_eq!(out[0], 106);
    assert_eq!(out[63], 169);
    out.clear();
    let no_rx_tx: Broadcast<u64> = Broadcast::new(8);
    assert_eq!(no_rx_tx.send_slice(&[1u64, 2u64]), 0);
    let wake_tx: Broadcast<u64> = tx.clone();
    let batch_waker: JoinHandle<()> = thread::spawn(move || {
        thread::sleep(Duration::from_millis(10));
        assert_eq!(wake_tx.send_batch([901u64, 902u64]), 2);
    });
    assert_eq!(rx.blocking_recv(), Ok(901));
    assert_eq!(rx.blocking_recv(), Ok(902));
    batch_waker.join().unwrap();
    let delivered: usize = tx.send_batch(0..40u64);
    assert_eq!(delivered, 40);
    assert_eq!(rx.try_recv_batch_into(&mut out, 16), Ok(16));
    assert_eq!(out, (0..16u64).collect::<Vec<u64>>());
    out.clear();
    assert_eq!(rx.try_recv_batch_into(&mut out, 64), Ok(24));
    assert_eq!(out, (16..40u64).collect::<Vec<u64>>());
    assert_eq!(
        rx.try_recv_batch_into(&mut out, 4),
        Err(TryRecvError::Empty)
    );
    assert_eq!(tx.send_batch(100..200u64), 100);
    assert_eq!(
        rx.try_recv_batch_into(&mut out, 10),
        Err(TryRecvError::Lagged(36))
    );
    out.clear();
    assert_eq!(rx.try_recv_batch_into(&mut out, 64), Ok(64));
    assert_eq!(out[0], 136);
    assert_eq!(out[63], 199);
    drop(tx);
    assert_eq!(
        rx.try_recv_batch_into(&mut out, 4),
        Err(TryRecvError::Closed)
    );
    let drop_count: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    #[derive(Clone, Debug)]
    struct BatchDrop {
        drops: Arc<AtomicUsize>,
        val: usize,
    }
    impl Drop for BatchDrop {
        fn drop(&mut self) {
            let _: usize = self.drops.fetch_add(1, Ordering::Relaxed);
        }
    }
    {
        let dtx: Broadcast<BatchDrop> = Broadcast::new(16);
        let mut drx: BroadcastReceiver<BatchDrop> = dtx.subscribe();
        let sent: usize = dtx.send_batch((0..50usize).map(|val: usize| BatchDrop {
            drops: Arc::clone(&drop_count),
            val,
        }));
        assert_eq!(sent, 50);
        let mut dout: Vec<BatchDrop> = Vec::new();
        assert_eq!(
            drx.try_recv_batch_into(&mut dout, 16),
            Err(TryRecvError::Lagged(34))
        );
        assert_eq!(drx.try_recv_batch_into(&mut dout, 16), Ok(16));
        assert_eq!(dout[0].val, 34);
        assert_eq!(dout[15].val, 49);
    }
    assert_eq!(drop_count.load(Ordering::Relaxed), 66);
    let wrap_tx: Broadcast<u64> = Broadcast::new(64);
    let mut wrap_rx: BroadcastReceiver<u64> = wrap_tx.subscribe();
    assert_eq!(wrap_tx.send_batch(0..48u64), 48);
    let mut wrap_out: Vec<u64> = Vec::new();
    assert_eq!(wrap_rx.try_recv_batch_into(&mut wrap_out, 48), Ok(48));
    assert_eq!(wrap_tx.send_batch(48..88u64), 40);
    wrap_out.clear();
    assert_eq!(wrap_rx.try_recv_batch_into(&mut wrap_out, 40), Ok(40));
    assert_eq!(wrap_out[0], 48);
    assert_eq!(wrap_out[39], 87);
    let tiny_tx: Broadcast<u64> = Broadcast::new(8);
    let mut tiny_rx: BroadcastReceiver<u64> = tiny_tx.subscribe();
    assert_eq!(tiny_tx.send(0).unwrap(), 1);
    assert_eq!(tiny_rx.try_recv(), Ok(0));
    assert_eq!(tiny_tx.send_batch(0..32u64), 32);
    wrap_out.clear();
    assert_eq!(
        tiny_rx.try_recv_batch_into(&mut wrap_out, 8),
        Err(TryRecvError::Lagged(24))
    );
    assert_eq!(tiny_rx.try_recv_batch_into(&mut wrap_out, 8), Ok(8));
    assert_eq!(wrap_out, vec![24, 25, 26, 27, 28, 29, 30, 31]);
    let owner_tx: Broadcast<u64> = Broadcast::new(16);
    let mut owner_rx: BroadcastReceiver<u64> = owner_tx.subscribe();
    assert_eq!(owner_tx.send(1).unwrap(), 1);
    assert_eq!(owner_rx.try_recv(), Ok(1));
    let recv_handle: JoinHandle<u64> = thread::spawn(move || {
        let first: u64 = owner_rx.blocking_recv().unwrap();
        let second: u64 = owner_rx.blocking_recv().unwrap();
        let third: u64 = owner_rx.blocking_recv().unwrap();
        first + second + third
    });
    thread::sleep(Duration::from_millis(10));
    assert_eq!(owner_tx.send(2).unwrap(), 1);
    thread::sleep(Duration::from_millis(10));
    assert_eq!(owner_tx.send_batch([3u64, 4u64]), 2);
    assert_eq!(recv_handle.join().unwrap(), 9);
    let biased_drop_tx: Broadcast<String> = Broadcast::new(16);
    let mut biased_drop_rx: BroadcastReceiver<String> = biased_drop_tx.subscribe();
    assert_eq!(biased_drop_tx.send(String::from("init")).unwrap(), 1);
    assert_eq!(biased_drop_rx.try_recv().unwrap(), "init");
    assert_eq!(
        biased_drop_tx.send_batch([String::from("a"), String::from("b")]),
        2
    );
    assert_eq!(biased_drop_rx.try_recv().unwrap(), "a");
    assert_eq!(biased_drop_rx.try_recv().unwrap(), "b");
}

#[test]
fn test_wave30_biased_subscribe_and_resubscribe_all_paths_coverage() {
    let tx: Broadcast<u64> = Broadcast::new(16);
    let mut rx0: BroadcastReceiver<u64> = tx.subscribe();
    assert_eq!(tx.send(10).unwrap(), 1);
    assert_eq!(rx0.try_recv(), Ok(10));
    let rx_fast: BroadcastReceiver<u64> = tx.subscribe();
    let rx_re_fast: BroadcastReceiver<u64> = rx0.resubscribe();
    assert_eq!(rx_fast.len(), 0);
    assert_eq!(rx_re_fast.len(), 0);
    let waker: Waker = Waker::noop().clone();
    let mut cx: Context<'_> = Context::from_waker(&waker);
    {
        let mut fut: Pin<&mut _> = pin!(rx0.recv());
        assert!(matches!(fut.as_mut().poll(&mut cx), Poll::Pending));
        let rx_blocked: BroadcastReceiver<u64> = tx.subscribe();
        let rx_re_blocked: BroadcastReceiver<u64> = rx_fast.resubscribe();
        assert_eq!(rx_blocked.len(), 0);
        assert_eq!(rx_re_blocked.len(), 0);
    }
    let tx_peer: Broadcast<u64> = tx.clone();
    let handle: JoinHandle<(usize, usize)> = thread::spawn(move || {
        let peer_sub: BroadcastReceiver<u64> = tx_peer.subscribe();
        let peer_resub: BroadcastReceiver<u64> = rx_fast.resubscribe();
        (peer_sub.len(), peer_resub.len())
    });
    assert_eq!(handle.join().unwrap(), (0, 0));
    drop(rx_re_fast);
    drop(rx0);
}

#[test]
fn test_wave31_biased_try_recv_fast_blocked_and_cross_thread_coverage() {
    let tx: Broadcast<u64> = Broadcast::new(16);
    let mut rx_fast: BroadcastReceiver<u64> = tx.subscribe();
    let mut rx_waiter: BroadcastReceiver<u64> = tx.subscribe();
    assert_eq!(tx.send(1).unwrap(), 2);
    assert_eq!(rx_waiter.try_recv(), Ok(1));
    assert_eq!(rx_fast.try_recv(), Ok(1));
    assert_eq!(tx.send(2).unwrap(), 2);
    assert_eq!(rx_waiter.try_recv(), Ok(2));
    let waker: Waker = Waker::noop().clone();
    let mut cx: Context<'_> = Context::from_waker(&waker);
    {
        let mut fut: Pin<&mut _> = pin!(rx_waiter.recv());
        assert!(matches!(fut.as_mut().poll(&mut cx), Poll::Pending));
        assert_eq!(rx_fast.try_recv(), Ok(2));
    }
    assert_eq!(tx.send(3).unwrap(), 2);
    let handle: JoinHandle<Result<u64, TryRecvError>> = thread::spawn(move || rx_fast.try_recv());
    assert_eq!(handle.join().unwrap(), Ok(3));
    drop(rx_waiter);
}

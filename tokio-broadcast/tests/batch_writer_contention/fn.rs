use super::*;

#[test]
fn test_try_send_batch_handles_active_writer_flag_and_overflow_fallback() {
    let map: Arc<BroadcastMap<u64>> = Arc::new(BroadcastMap::new());
    let _rx: BroadcastReceiver<u64> = map.subscribe_or_insert("k-busy", 16);
    let _empty_ch: Option<Broadcast<u64>> = map.insert("k-empty", 16);
    let bar: Arc<Barrier> = Arc::new(Barrier::new(2));
    let m_w: Arc<BroadcastMap<u64>> = Arc::clone(&map);
    let b_w: Arc<Barrier> = Arc::clone(&bar);
    let writer: JoinHandle<()> = thread::spawn(move || {
        let (_, shard): (u64, &BroadcastShard<u64>) = m_w.0.hash_and_shard("k-busy");
        let _guard: BroadcastWriteGuard<'_, u64> = m_w.0.write_shard(shard);
        b_w.wait();
        thread::sleep(Duration::from_millis(50));
    });
    bar.wait();
    let delivered: usize = map.try_send_batch([("k-busy", 1u64), ("k-empty", 2u64)]);
    assert_eq!(delivered, 1);
    writer.join().unwrap();
    let bar2: Arc<Barrier> = Arc::new(Barrier::new(2));
    let m_w2: Arc<BroadcastMap<u64>> = Arc::clone(&map);
    let b_w2: Arc<Barrier> = Arc::clone(&bar2);
    let writer2: JoinHandle<()> = thread::spawn(move || {
        let (_, shard): (u64, &BroadcastShard<u64>) = m_w2.0.hash_and_shard("k-empty");
        let _guard: BroadcastWriteGuard<'_, u64> = m_w2.0.write_shard(shard);
        b_w2.wait();
        thread::sleep(Duration::from_millis(50));
    });
    bar2.wait();
    assert_eq!(map.try_send_batch([("k-empty", 3u64)]), 0);
    writer2.join().unwrap();
    let bar3: Arc<Barrier> = Arc::new(Barrier::new(2));
    let m_w3: Arc<BroadcastMap<u64>> = Arc::clone(&map);
    let b_w3: Arc<Barrier> = Arc::clone(&bar3);
    let writer3: JoinHandle<()> = thread::spawn(move || {
        let (_, shard): (u64, &BroadcastShard<u64>) = m_w3.0.hash_and_shard("k-busy");
        let _guard: BroadcastWriteGuard<'_, u64> = m_w3.0.write_shard(shard);
        b_w3.wait();
        thread::sleep(Duration::from_millis(50));
    });
    bar3.wait();
    let mut slice_items: Vec<(&str, u64)> = Vec::with_capacity(20);
    slice_items.push(("k-busy", 10u64));
    slice_items.push(("k-busy", 11u64));
    slice_items.push(("k-empty", 12u64));
    slice_items.push(("k-missing", 13u64));
    for idx in 0..16u64 {
        let key: &str = if (idx & 1) == 0 { "k-busy" } else { "k-empty" };
        slice_items.push((key, 100 + idx));
    }
    assert_eq!(map.try_send_slice(&slice_items), 10);
    writer3.join().unwrap();
    let m_ov: Arc<BroadcastMap<u64>> = Arc::new(BroadcastMap::new());
    let _rx_ov: BroadcastReceiver<u64> = m_ov.subscribe_or_insert("k-ov", 128);
    let ov_bar: Arc<Barrier> = Arc::new(Barrier::new(72));
    let mut handles: Vec<JoinHandle<usize>> = Vec::with_capacity(72);
    for _ in 0..72usize {
        let mc: Arc<BroadcastMap<u64>> = Arc::clone(&m_ov);
        let bc: Arc<Barrier> = Arc::clone(&ov_bar);
        handles.push(thread::spawn(move || {
            bc.wait();
            mc.try_send_batch([("k-ov", 1u64), ("k-missing", 2u64)])
        }));
    }
    let mut total: usize = 0;
    for h in handles {
        total += h.join().unwrap();
    }
    assert_eq!(total, 72);
    let active_counter: AtomicU32 = AtomicU32::new(0);
    let mut paused_guard: BroadcastBatchGuard<'_> = BroadcastBatchGuard::enter(&active_counter);
    assert_eq!(active_counter.load(Ordering::Relaxed), 1);
    paused_guard.pause();
    assert_eq!(active_counter.load(Ordering::Relaxed), 0);
    drop(paused_guard);
    assert_eq!(active_counter.load(Ordering::Relaxed), 0);
}

#[test]
fn test_shard_table_tombstone_compaction_reuses_capacity() {
    let first: BroadcastSlot<u64> = BroadcastSlot {
        hash: 0,
        key: SmallKey::from_slice("cmp-0"),
        value: Broadcast::new(4),
    };
    let second: BroadcastSlot<u64> = BroadcastSlot {
        hash: 0,
        key: SmallKey::from_slice("cmp-1"),
        value: Broadcast::new(4),
    };
    let mut table: BroadcastShardTable<u64> = BroadcastShardTable::from_two(first, second);
    for idx in 2..27u32 {
        let key: String = format!("cmp-{idx}");
        let _: Option<Broadcast<u64>> = table.insert_with_hash(0, &key, Broadcast::new(4));
    }
    for idx in 0..16u32 {
        let key: String = format!("cmp-{idx}");
        assert!(table.remove_by_hash(0, &key).is_some());
    }
    assert!(
        table
            .insert_with_hash(0, "cmp-27", Broadcast::new(4))
            .is_none()
    );
    assert_eq!(table.len, 12);
    assert_eq!(table.cap, 32);
    assert!(table.get_by_hash(0, "cmp-27").is_some());
    assert!(table.get_by_hash(0, "cmp-16").is_some());
    assert!(table.get_by_hash(0, "cmp-0").is_none());
}

#[test]
fn test_drain_biased_owner_waits_for_active_owner_exit() {
    let tx: Broadcast<u64> = Broadcast::new(8);
    let _rx: BroadcastReceiver<u64> = tx.subscribe();
    assert_eq!(tx.send(1).unwrap(), 1);
    let inner: Arc<BroadcastInner<u64>> = Arc::clone(tx.get_inner());
    let _: u32 = inner.enter_biased_owner();
    let peer_inner: Arc<BroadcastInner<u64>> = Arc::clone(&inner);
    let peer: JoinHandle<()> = thread::spawn(move || {
        let _guard: TailLockGuard<'_> = peer_inner.lock_tail();
    });
    while (inner.lock_flags.load(Ordering::Acquire) & LOCK_BIT) == 0 {
        thread::yield_now();
    }
    thread::sleep(Duration::from_millis(2));
    inner.exit_biased_owner();
    peer.join().unwrap();
}

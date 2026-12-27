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
    let pk_busy: PrehashedKey = PrehashedKey::new("k-busy");
    let pk_empty: PrehashedKey = PrehashedKey::new("k-empty");
    let pk_missing: PrehashedKey = PrehashedKey::new("k-missing");
    let bar_pre: Arc<Barrier> = Arc::new(Barrier::new(2));
    let m_pw: Arc<BroadcastMap<u64>> = Arc::clone(&map);
    let b_pw: Arc<Barrier> = Arc::clone(&bar_pre);
    let pre_writer: JoinHandle<()> = thread::spawn(move || {
        let (_, shard): (u64, &BroadcastShard<u64>) = m_pw.0.hash_and_shard("k-busy");
        let _guard: BroadcastWriteGuard<'_, u64> = m_pw.0.write_shard(shard);
        b_pw.wait();
        thread::sleep(Duration::from_millis(50));
    });
    bar_pre.wait();
    assert_eq!(
        map.try_send_batch_prehashed([(&pk_busy, 1u64), (&pk_empty, 2u64)]),
        1
    );
    pre_writer.join().unwrap();
    let bar_quad_w: Arc<Barrier> = Arc::new(Barrier::new(2));
    let m_qw: Arc<BroadcastMap<u64>> = Arc::clone(&map);
    let b_qw: Arc<Barrier> = Arc::clone(&bar_quad_w);
    let quad_writer: JoinHandle<()> = thread::spawn(move || {
        let (_, shard): (u64, &BroadcastShard<u64>) = m_qw.0.hash_and_shard("k-busy");
        let _guard: BroadcastWriteGuard<'_, u64> = m_qw.0.write_shard(shard);
        b_qw.wait();
        thread::sleep(Duration::from_millis(50));
    });
    bar_quad_w.wait();
    assert_eq!(
        map.try_send_batch([
            ("k-busy", 1u64),
            ("k-empty", 2u64),
            ("k-missing", 3u64),
            ("k-other", 4u64),
        ]),
        1
    );
    quad_writer.join().unwrap();
    let bar_pre_sl: Arc<Barrier> = Arc::new(Barrier::new(2));
    let m_ps: Arc<BroadcastMap<u64>> = Arc::clone(&map);
    let b_ps: Arc<Barrier> = Arc::clone(&bar_pre_sl);
    let pre_sl_writer: JoinHandle<()> = thread::spawn(move || {
        let (_, shard): (u64, &BroadcastShard<u64>) = m_ps.0.hash_and_shard("k-busy");
        let _guard: BroadcastWriteGuard<'_, u64> = m_ps.0.write_shard(shard);
        b_ps.wait();
        thread::sleep(Duration::from_millis(50));
    });
    bar_pre_sl.wait();
    let mut pre_sl_items: Vec<(&PrehashedKey, u64)> = Vec::with_capacity(20);
    pre_sl_items.push((&pk_busy, 10u64));
    pre_sl_items.push((&pk_busy, 11u64));
    pre_sl_items.push((&pk_empty, 12u64));
    pre_sl_items.push((&pk_missing, 13u64));
    for idx in 0..16u64 {
        let key: &PrehashedKey = if (idx & 1) == 0 { &pk_busy } else { &pk_empty };
        pre_sl_items.push((key, 100 + idx));
    }
    assert_eq!(map.try_send_slice_prehashed(&pre_sl_items), 10);
    pre_sl_writer.join().unwrap();
    let bar_pre_burst: Arc<Barrier> = Arc::new(Barrier::new(2));
    let m_pb: Arc<BroadcastMap<u64>> = Arc::clone(&map);
    let b_pb: Arc<Barrier> = Arc::clone(&bar_pre_burst);
    let pre_burst_writer: JoinHandle<()> = thread::spawn(move || {
        let (_, shard): (u64, &BroadcastShard<u64>) = m_pb.0.hash_and_shard("k-busy");
        let _guard: BroadcastWriteGuard<'_, u64> = m_pb.0.write_shard(shard);
        b_pb.wait();
        thread::sleep(Duration::from_millis(50));
    });
    bar_pre_burst.wait();
    assert_eq!(
        map.try_send_batch_prehashed([(&pk_busy, 1u64), (&pk_busy, 2u64)]),
        2
    );
    pre_burst_writer.join().unwrap();
    let pk_busy_dup: PrehashedKey = PrehashedKey::new("k-busy");
    assert_eq!(
        map.try_send_slice_prehashed(&[(&pk_busy, 1u64), (&pk_busy_dup, 2u64)]),
        2
    );
    assert_eq!(
        map.try_send_slice_prehashed(&[(&pk_busy, 1u64), (&pk_empty, 2u64), (&pk_busy, 3u64)]),
        2
    );
    assert_eq!(map.try_send_slice_prehashed(&[(&pk_busy, 1u64)]), 1);
    let drop_map: BroadcastMap<String> = BroadcastMap::new();
    let _drx0: BroadcastReceiver<String> = drop_map.subscribe_or_insert("drop-0", 2);
    let _drx1: BroadcastReceiver<String> = drop_map.subscribe_or_insert("drop-1", 2);
    let dpk0: PrehashedKey = PrehashedKey::new("drop-0");
    let dpk1: PrehashedKey = PrehashedKey::new("drop-1");
    let drop_items: Vec<(&PrehashedKey, String)> = vec![
        (&dpk0, String::from("a0")),
        (&dpk1, String::from("b0")),
        (&dpk0, String::from("a1")),
        (&dpk1, String::from("b1")),
        (&dpk0, String::from("a2")),
        (&dpk1, String::from("b2")),
        (&dpk0, String::from("a3")),
        (&dpk1, String::from("b3")),
    ];
    assert_eq!(drop_map.try_send_slice_prehashed(&drop_items), 8);
    let waiter_tx0: Broadcast<u64> = Broadcast::new(4);
    let waiter_tx1: Broadcast<u64> = Broadcast::new(4);
    let waiter_tx2: Broadcast<u64> = Broadcast::new(4);
    let waiter_tx3: Broadcast<u64> = Broadcast::new(4);
    let _wrx0: BroadcastReceiver<u64> = waiter_tx0.subscribe();
    let _wrx1: BroadcastReceiver<u64> = waiter_tx1.subscribe();
    let _wrx2: BroadcastReceiver<u64> = waiter_tx2.subscribe();
    let _wrx3: BroadcastReceiver<u64> = waiter_tx3.subscribe();
    let tid_now: u64 = current_thread_token();
    assert_eq!(waiter_tx0.send_with_tid(1, tid_now).unwrap(), 1);
    assert_eq!(waiter_tx1.send_with_tid(2, tid_now).unwrap(), 1);
    assert_eq!(waiter_tx2.send_with_tid(3, tid_now).unwrap(), 1);
    assert_eq!(waiter_tx3.send_with_tid(4, tid_now).unwrap(), 1);
    let _: u32 = waiter_tx0
        .get_inner()
        .lock_flags
        .fetch_or(WAITER_BIT, Ordering::SeqCst);
    assert_eq!(
        Broadcast::send_pair_with_tid(&waiter_tx0, &waiter_tx1, 3, 4, tid_now),
        2
    );
    let _: u32 = waiter_tx0
        .get_inner()
        .lock_flags
        .fetch_or(WAITER_BIT, Ordering::SeqCst);
    assert_eq!(
        Broadcast::send_quad_with_tid(
            (&waiter_tx0, &waiter_tx1, &waiter_tx2, &waiter_tx3),
            (5, 6, 7, 8),
            tid_now,
        ),
        4
    );
    assert_eq!(
        Broadcast::send_quad_with_tid(
            (&waiter_tx0, &waiter_tx1, &waiter_tx0, &waiter_tx3),
            (9, 10, 11, 12),
            tid_now,
        ),
        4
    );
    assert_eq!(
        map.try_send_batch_prehashed([(&pk_missing, 1u64), (&pk_missing, 2u64), (&pk_busy, 3u64)]),
        1
    );
    let bar_run: Arc<Barrier> = Arc::new(Barrier::new(2));
    let m_rw: Arc<BroadcastMap<u64>> = Arc::clone(&map);
    let b_rw: Arc<Barrier> = Arc::clone(&bar_run);
    let run_writer: JoinHandle<()> = thread::spawn(move || {
        let (_, shard): (u64, &BroadcastShard<u64>) = m_rw.0.hash_and_shard("k-busy");
        let _guard: BroadcastWriteGuard<'_, u64> = m_rw.0.write_shard(shard);
        b_rw.wait();
        thread::sleep(Duration::from_millis(50));
    });
    bar_run.wait();
    assert_eq!(map.try_send_batch([("k-busy", 1u64), ("k-busy", 2u64)]), 2);
    run_writer.join().unwrap();
    assert_eq!(
        map.try_send_batch([("k-missing", 1u64), ("k-missing", 2u64), ("k-busy", 3u64)]),
        1
    );
    assert_eq!(
        map.try_send_batch([
            ("k-missing", 1u64),
            ("k-missing", 2u64),
            ("k-missing", 3u64)
        ]),
        0
    );
    assert_eq!(
        map.try_send_batch([("k-busy", 1u64), ("k-empty", 2u64), ("k-busy", 3u64),]),
        2
    );
    assert_eq!(
        map.try_send_batch([
            ("k-busy", 1u64),
            ("k-busy", 2u64),
            ("k-empty", 3u64),
            ("k-busy", 4u64),
        ]),
        3
    );
    assert_eq!(map.try_send_batch_prehashed([(&pk_busy, 1u64)]), 1);
    assert_eq!(
        map.try_send_batch_prehashed([(&pk_busy, 1u64), (&pk_busy, 2u64), (&pk_empty, 3u64)]),
        2
    );
    assert_eq!(
        map.try_send_batch_prehashed([(&pk_empty, 1u64), (&pk_empty, 2u64), (&pk_busy, 3u64)]),
        1
    );
    assert_eq!(
        map.try_send_batch_prehashed([(&pk_missing, 1u64), (&pk_missing, 2u64)]),
        0
    );
    assert_eq!(
        map.try_send_batch_prehashed([(&pk_busy, 1u64), (&pk_empty, 2u64), (&pk_missing, 3u64)]),
        1
    );
    assert_eq!(
        map.try_send_batch([
            ("k-busy", 1u64),
            ("k-empty", 2u64),
            ("k-missing", 3u64),
            ("k-other", 4u64),
            ("k-busy", 5u64),
        ]),
        2
    );
    let pk_ov: Arc<PrehashedKey> = Arc::new(PrehashedKey::new("k-ov"));
    let pk_ov_miss: Arc<PrehashedKey> = Arc::new(PrehashedKey::new("k-ov-missing"));
    let pre_ov_bar: Arc<Barrier> = Arc::new(Barrier::new(72));
    let mut pre_handles: Vec<JoinHandle<usize>> = Vec::with_capacity(72);
    for _ in 0..72usize {
        let mc: Arc<BroadcastMap<u64>> = Arc::clone(&m_ov);
        let bc: Arc<Barrier> = Arc::clone(&pre_ov_bar);
        let k_hit: Arc<PrehashedKey> = Arc::clone(&pk_ov);
        let k_miss: Arc<PrehashedKey> = Arc::clone(&pk_ov_miss);
        pre_handles.push(thread::spawn(move || {
            bc.wait();
            mc.try_send_batch_prehashed([(k_hit.as_ref(), 1u64), (k_miss.as_ref(), 2u64)])
        }));
    }
    let mut pre_total: usize = 0;
    for h in pre_handles {
        pre_total += h.join().unwrap();
    }
    assert_eq!(pre_total, 72);
    let sk_in: SmallKey = SmallKey::from_slice("short-key");
    let sk_hp: SmallKey = SmallKey::from_slice("very-long-channel-name-exceeding-twenty-two-bytes");
    assert!(!sk_in.eq_small(&sk_hp));
    assert!(!sk_hp.eq_small(&sk_in));
    let mut one_shard: ShardStorage<u64> = ShardStorage::new();
    let pk_a: PrehashedKey = PrehashedKey::new("shard-slot-a");
    let pk_b: PrehashedKey = PrehashedKey::new("shard-slot-b");
    let _: Option<Broadcast<u64>> =
        one_shard.insert_with_hash(pk_a.hash, pk_a.as_str(), Broadcast::new(4));
    assert!(one_shard.get_by_prehashed(&pk_a).is_some());
    assert!(one_shard.get_by_prehashed(&pk_b).is_none());
    let _: Option<Broadcast<u64>> =
        one_shard.insert_with_hash(pk_b.hash, pk_b.as_str(), Broadcast::new(4));
    assert!(one_shard.get_by_prehashed(&pk_b).is_some());
    let pk_exact_64: PrehashedKey = PrehashedKey::new("k-busy");
    assert_eq!(
        map.try_send_batch_prehashed((0..64u64).map(|v: u64| (&pk_exact_64, v))),
        64
    );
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
    let mut table: BroadcastShardTable<u64> = BroadcastShardTable::new();
    let _: Option<Broadcast<u64>> = table.insert_with_hash(0, "cmp-0", Broadcast::new(4));
    let _: Option<Broadcast<u64>> = table.insert_with_hash(0, "cmp-1", Broadcast::new(4));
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

#[test]
fn test_try_send_slice_edge_cases_burst_chunk_and_overflow_fallback() {
    let map: BroadcastMap<u64> = BroadcastMap::new();
    let empty_slice: &[(&str, u64)] = &[];
    assert_eq!(map.try_send_slice(empty_slice), 0);
    let _rx_a: BroadcastReceiver<u64> = map.subscribe_or_insert("slice-a", 128);
    let _rx_b: BroadcastReceiver<u64> = map.subscribe_or_insert("slice-b", 128);
    let _empty_ch: Option<Broadcast<u64>> = map.insert("slice-empty", 16);
    assert_eq!(map.try_send_slice(&[("slice-a", 1u64)]), 1);
    assert_eq!(
        map.try_send_slice(&[("slice-a", 2u64), ("slice-b", 3u64)]),
        2
    );
    assert_eq!(
        map.try_send_slice(&[("slice-a", 4u64), ("slice-b", 5u64), ("slice-a", 6u64)]),
        3
    );
    assert_eq!(
        map.try_send_slice(&[
            ("slice-a", 1u64),
            ("slice-b", 2u64),
            ("slice-empty", 3u64),
            ("slice-missing", 4u64),
            ("slice-a", 5u64),
        ]),
        3
    );
    let burst_70: Vec<(&str, u64)> = (0..70u64).map(|v: u64| ("slice-a", v)).collect();
    assert_eq!(map.try_send_slice(&burst_70), 70);
    let burst_64: Vec<(&str, u64)> = (0..64u64).map(|v: u64| ("slice-a", v)).collect();
    assert_eq!(map.try_send_slice(&burst_64), 64);
    let burst_empty: Vec<(&str, u64)> = (0..6u64).map(|v: u64| ("slice-empty", v)).collect();
    assert_eq!(map.try_send_slice(&burst_empty), 0);
    let burst_missing: Vec<(&str, u64)> = (0..6u64).map(|v: u64| ("slice-missing", v)).collect();
    assert_eq!(map.try_send_slice(&burst_missing), 0);
    let m_ov: Arc<BroadcastMap<u64>> = Arc::new(BroadcastMap::new());
    let _rx_ov: BroadcastReceiver<u64> = m_ov.subscribe_or_insert("slice-ov", 256);
    let ov_bar: Arc<Barrier> = Arc::new(Barrier::new(72));
    let mut handles: Vec<JoinHandle<usize>> = Vec::with_capacity(72);
    for _ in 0..72usize {
        let mc: Arc<BroadcastMap<u64>> = Arc::clone(&m_ov);
        let bc: Arc<Barrier> = Arc::clone(&ov_bar);
        handles.push(thread::spawn(move || {
            bc.wait();
            mc.try_send_slice(&[("slice-ov", 1u64), ("slice-ov-missing", 2u64)])
        }));
    }
    let mut total: usize = 0;
    for h in handles {
        total += h.join().unwrap();
    }
    assert_eq!(total, 72);
}

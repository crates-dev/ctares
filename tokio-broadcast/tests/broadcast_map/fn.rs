use super::*;

#[test]
fn public_storage_alias_retains_its_original_hasher() {
    let map: DashMapStringBroadcast<u64> = DashMapStringBroadcast::default();
    let _: &BuildHasherDefault<XxHash3_64> = map.hasher();
}

#[tokio::test]
async fn long_and_unicode_keys_remain_isolated_across_clones() {
    let map: BroadcastMap<Vec<u8>> = BroadcastMap::default();
    let keys: Vec<String> = vec![
        String::new(),
        "short".to_owned(),
        "x".repeat(241),
        "y".repeat(4096),
        "topic/连接".repeat(64),
    ];
    let mut receivers: Vec<BroadcastReceiver<Vec<u8>>> = keys
        .iter()
        .map(|key: &String| map.subscribe_or_insert(key, 64))
        .collect();
    let cloned: BroadcastMap<Vec<u8>> = map.clone();
    for (index, key) in keys.iter().enumerate() {
        assert_eq!(map.try_send(key, vec![index as u8]).unwrap(), Some(1));
        assert_eq!(cloned.try_send(key, vec![index as u8, 1]).unwrap(), Some(1));
    }
    for (index, receiver) in receivers.iter_mut().enumerate() {
        assert_eq!(receiver.recv().await.unwrap(), vec![index as u8]);
        assert_eq!(receiver.recv().await.unwrap(), vec![index as u8, 1]);
        assert!(receiver.try_recv().is_err());
    }
}

#[tokio::test]
async fn test_broadcast_map() {
    let broadcast_map: BroadcastMap<u128> = BroadcastMap::new();
    broadcast_map.insert("test_key", 10);
    let mut rec1: BroadcastReceiver<u128> = broadcast_map.subscribe("test_key").unwrap();
    let mut rec2: BroadcastReceiver<u128> = broadcast_map.subscribe("test_key").unwrap();
    let mut rec3: BroadcastReceiver<u128> =
        broadcast_map.subscribe_or_insert("another_key", DEFAULT_BROADCAST_SENDER_CAPACITY);
    broadcast_map.send("test_key", 20).unwrap();
    broadcast_map.send("another_key", 10).unwrap();
    assert_eq!(rec1.recv().await, Ok(20));
    assert_eq!(rec2.recv().await, Ok(20));
    assert_eq!(rec3.recv().await, Ok(10));
}

#[tokio::test]
async fn test_broadcast_map_unsubscribe() {
    let broadcast_map: BroadcastMap<u128> = BroadcastMap::new();
    broadcast_map.insert("test_key", 10);
    let mut rec1: BroadcastReceiver<u128> = broadcast_map.subscribe("test_key").unwrap();
    let removed: Option<Broadcast<u128>> = broadcast_map.unsubscribe("test_key");
    assert!(removed.is_some());
    drop(removed);
    let not_exist: Option<Broadcast<u128>> = broadcast_map.unsubscribe("nonexistent_key");
    assert!(not_exist.is_none());
    assert!(broadcast_map.subscribe("test_key").is_none());
    let send_result: Result<Option<usize>, SendError<u128>> =
        broadcast_map.try_send("test_key", 30);
    assert!(send_result.unwrap().is_none());
    let result: Result<Result<u128, RecvError>, Elapsed> =
        timeout(Duration::from_millis(100), rec1.recv()).await;
    assert!(result.is_ok(), "recv should not timeout after unsubscribe");
    assert_eq!(result.unwrap(), Err(RecvError::Closed));
}

#[tokio::test]
async fn test_broadcast_map_unsubscribe_and_reinsert() {
    let broadcast_map: BroadcastMap<u128> = BroadcastMap::new();
    broadcast_map.insert("test_key", 10);
    broadcast_map.subscribe("test_key").unwrap();
    let removed: Option<Broadcast<u128>> = broadcast_map.unsubscribe("test_key");
    assert!(removed.is_some());
    broadcast_map.insert("test_key", 10);
    let mut rec2: BroadcastReceiver<u128> = broadcast_map.subscribe("test_key").unwrap();
    broadcast_map.send("test_key", 100).unwrap();
    assert_eq!(rec2.recv().await, Ok(100));
}

#[tokio::test]
async fn test_broadcast_map_unsubscribe_receiver_count() {
    let broadcast_map: BroadcastMap<String> = BroadcastMap::new();
    broadcast_map.insert("test_key", 10);
    let _rec1: BroadcastReceiver<String> = broadcast_map.subscribe("test_key").unwrap();
    let _rec2: BroadcastReceiver<String> = broadcast_map.subscribe("test_key").unwrap();
    assert_eq!(broadcast_map.receiver_count("test_key"), Some(2));
    let removed: Option<Broadcast<String>> = broadcast_map.unsubscribe("test_key");
    assert!(removed.is_some());
    assert_eq!(broadcast_map.receiver_count("test_key"), None);
}

#[tokio::test]
async fn test_broadcast_map_send() {
    let broadcast_map: BroadcastMap<u128> = BroadcastMap::new();
    broadcast_map.insert("test_key", 10);
    let mut rec1: BroadcastReceiver<u128> = broadcast_map.subscribe("test_key").unwrap();
    let mut rec2: BroadcastReceiver<u128> = broadcast_map.subscribe("test_key").unwrap();
    let count: Option<usize> = broadcast_map.send("test_key", 42);
    assert_eq!(count, Some(2));
    assert_eq!(rec1.recv().await, Ok(42));
    assert_eq!(rec2.recv().await, Ok(42));
    let non_existent: Option<usize> = broadcast_map.send("non_existent_key", 100);
    assert_eq!(non_existent, None);
}

#[test]
fn test_subscribe_or_insert_is_atomic_for_concurrent_first_subscribers() {
    let map: Arc<BroadcastMap<u64>> = Arc::new(BroadcastMap::new());
    for round in 0..64 {
        let barrier: Arc<Barrier> = Arc::new(Barrier::new(16));
        let key: String = format!("race-{round}");
        let mut receivers: Vec<BroadcastReceiver<u64>> =
            thread::scope(|scope: &thread::Scope<'_, '_>| {
                let jobs: Vec<thread::ScopedJoinHandle<'_, BroadcastReceiver<u64>>> = (0..16)
                    .map(|_: usize| {
                        let map: Arc<BroadcastMap<u64>> = map.clone();
                        let barrier: Arc<Barrier> = barrier.clone();
                        let key: &str = &key;
                        scope.spawn(move || {
                            barrier.wait();
                            map.subscribe_or_insert(key, 64)
                        })
                    })
                    .collect();
                jobs.into_iter()
                    .map(
                        |job: thread::ScopedJoinHandle<'_, BroadcastReceiver<u64>>| {
                            job.join().unwrap()
                        },
                    )
                    .collect()
            });
        assert_eq!(map.receiver_count(&key), Some(16));
        assert_eq!(map.try_send(&key, round).unwrap(), Some(16));
        for receiver in &mut receivers {
            assert_eq!(receiver.try_recv(), Ok(round));
        }
        assert!(map.unsubscribe(&key).is_some());
    }
}

#[tokio::test]
async fn test_existing_channel_keeps_capacity_and_pending_receivers() {
    let map: BroadcastMap<u64> = BroadcastMap::new();
    let mut first: BroadcastReceiver<u64> = map.subscribe_or_insert("existing", 1);
    let mut second: BroadcastReceiver<u64> = map.subscribe_or_insert("existing", 1024);
    assert_eq!(map.try_send("existing", 1).unwrap(), Some(2));
    assert_eq!(map.try_send("existing", 2).unwrap(), Some(2));
    assert_eq!(first.recv().await, Err(RecvError::Lagged(1)));
    assert_eq!(second.recv().await, Err(RecvError::Lagged(1)));
    assert_eq!(first.recv().await, Ok(2));
    assert_eq!(second.recv().await, Ok(2));
}

#[tokio::test]
async fn test_short_keys_collisions_debug_replace_and_rehash() {
    let map: BroadcastMap<u64> = BroadcastMap::new();
    let mut r_a: BroadcastReceiver<u64> = map.subscribe_or_insert("a", 8);
    let mut r_ab: BroadcastReceiver<u64> = map.subscribe_or_insert("ab", 8);
    let mut r_abc: BroadcastReceiver<u64> = map.subscribe_or_insert("abc", 8);
    assert_eq!(map.send("a", 1), Some(1));
    assert_eq!(map.send("ab", 2), Some(1));
    assert_eq!(map.send("abc", 3), Some(1));
    assert_eq!(r_a.recv().await, Ok(1));
    assert_eq!(r_ab.recv().await, Ok(2));
    assert_eq!(r_abc.recv().await, Ok(3));
    let dbg_str: String = format!("{map:?}");
    assert!(dbg_str.contains("abc"));
    let replaced: Option<Broadcast<u64>> = map.insert("a", 16);
    assert!(replaced.is_some());
    let k31: &str = "aaaaaaaaaaaaaaaabbbbbbbcccccccc";
    let k32: &str = "aaaaaaaaaaaaaaaa^bbbbbbbcccccccc";
    let k32a: &str = "aaaaaaaabbbbbbbbcccccccccccccccc";
    let k32b: &str = "bbbbbbbbaaaaaaaacccccccccccccccc";
    let mut rx_k31: BroadcastReceiver<u64> = map.subscribe_or_insert(k31, 8);
    assert!(map.subscribe(k32).is_none());
    assert!(map.unsubscribe(k32).is_none());
    let mut rx_k32: BroadcastReceiver<u64> = map.subscribe_or_insert(k32, 8);
    assert_eq!(map.send(k31, 31), Some(1));
    assert_eq!(map.send(k32, 32), Some(1));
    assert_eq!(rx_k31.recv().await, Ok(31));
    assert_eq!(rx_k32.recv().await, Ok(32));
    assert!(map.unsubscribe(k31).is_some());
    assert!(map.unsubscribe(k32).is_some());
    assert!(map.insert("h2c_14066", 8).is_none());
    assert!(map.insert("h2c_43831", 8).is_none());
    assert!(map.insert("h2c_80295", 8).is_none());
    assert_eq!(map.receiver_count("h2c_80295"), Some(0));
    assert!(map.unsubscribe("h2c_80295").is_some());
    assert!(map.unsubscribe("h2c_43831").is_some());
    assert!(map.unsubscribe("h2c_14066").is_some());
    let mut rx_a: BroadcastReceiver<u64> = map.subscribe_or_insert(k32a, 8);
    let mut rx_b: BroadcastReceiver<u64> = map.subscribe_or_insert(k32b, 8);
    assert_eq!(map.send(k32a, 100), Some(1));
    assert_eq!(map.send(k32b, 200), Some(1));
    assert_eq!(rx_a.recv().await, Ok(100));
    assert_eq!(rx_b.recv().await, Ok(200));
    assert!(map.unsubscribe(k32a).is_some());
    assert!(map.unsubscribe(k32b).is_some());
    let shard0_keys: [&str; 10] = [
        "s0_17", "s0_21", "s0_44", "s0_74", "s0_92", "s0_103", "s0_136", "s0_147", "s0_164",
        "s0_171",
    ];
    let grow_map: BroadcastMap<u64> = BroadcastMap::new();
    let grow_keys: [&str; 8] = [
        k31, k32, "rk_16", "rk_27", "rk_30", "rk_51", "rk_85", "rk_88",
    ];
    for key in grow_keys {
        assert!(grow_map.insert(key, 4).is_none());
    }
    for key in grow_keys {
        assert_eq!(grow_map.receiver_count(key), Some(0));
    }
    let compact_map: BroadcastMap<u64> = BroadcastMap::new();
    for key in &shard0_keys[0..6] {
        assert!(compact_map.insert(key, 4).is_none());
    }
    for key in &shard0_keys[0..4] {
        assert!(compact_map.unsubscribe(key).is_some());
    }
    assert!(compact_map.insert(shard0_keys[6], 4).is_none());
    assert_eq!(compact_map.receiver_count(shard0_keys[4]), Some(0));
    assert_eq!(compact_map.receiver_count(shard0_keys[6]), Some(0));
    let two_tomb_map: BroadcastMap<u64> = BroadcastMap::new();
    assert!(two_tomb_map.insert("h2c_14066", 4).is_none());
    assert!(two_tomb_map.insert("h2c_43831", 4).is_none());
    assert!(two_tomb_map.insert("h2c_80295", 4).is_none());
    assert!(two_tomb_map.unsubscribe("h2c_14066").is_some());
    assert!(two_tomb_map.unsubscribe("h2c_43831").is_some());
    assert!(two_tomb_map.insert("h2c_80295", 8).is_some());
    assert!(two_tomb_map.insert(k31, 4).is_none());
}

#[test]
fn test_concurrent_shard_read_write_contention() {
    let map: Arc<BroadcastMap<u64>> = Arc::new(BroadcastMap::new());
    let _rx: BroadcastReceiver<u64> = map.subscribe_or_insert("s0_17", 64);
    let writers_left: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(6));
    let barrier: Arc<Barrier> = Arc::new(Barrier::new(10));
    let mut handles: Vec<JoinHandle<()>> = Vec::with_capacity(10);
    for tid in 0..6usize {
        let map_ref: Arc<BroadcastMap<u64>> = Arc::clone(&map);
        let left_ref: Arc<AtomicUsize> = Arc::clone(&writers_left);
        let bar_ref: Arc<Barrier> = Arc::clone(&barrier);
        let key: &'static str = match tid {
            0 => "s0_21",
            1 => "s0_44",
            2 => "s0_74",
            3 => "s0_92",
            4 => "s0_103",
            _ => "s0_136",
        };
        handles.push(thread::spawn(move || {
            bar_ref.wait();
            for _ in 0..4_000usize {
                let _: Option<Broadcast<u64>> = map_ref.insert(key, 4);
                let _: Option<Broadcast<u64>> = map_ref.unsubscribe(key);
            }
            let _: usize = left_ref.fetch_sub(1, Ordering::Release);
        }));
    }
    for _ in 0..4usize {
        let map_ref: Arc<BroadcastMap<u64>> = Arc::clone(&map);
        let left_ref: Arc<AtomicUsize> = Arc::clone(&writers_left);
        let bar_ref: Arc<Barrier> = Arc::clone(&barrier);
        handles.push(thread::spawn(move || {
            bar_ref.wait();
            while left_ref.load(Ordering::Acquire) > 0 {
                let _: Option<usize> = map_ref.receiver_count("s0_17");
                let _: Option<usize> = map_ref.receiver_count("s0_147");
            }
        }));
    }
    for handle in handles {
        handle.join().unwrap();
    }
    assert_eq!(map.receiver_count("s0_17"), Some(1));
}

#[test]
fn test_heap_key_debug_and_one_or_many_shard_miss_paths() {
    let map: BroadcastMap<u64> = BroadcastMap::new();
    let long_key: String = "heap_key_exceeding_twenty_two_bytes".to_owned();
    assert!(map.insert(&long_key, 4).is_none());
    assert!(map.insert(&long_key, 8).is_some());
    let dbg_single: String = format!("{map:?}");
    assert!(dbg_single.contains(&long_key));
    let s0_map: BroadcastMap<u64> = BroadcastMap::new();
    assert!(s0_map.insert("s0_17", 4).is_none());
    assert!(s0_map.receiver_count("s0_21").is_none());
    assert!(s0_map.unsubscribe("s0_21").is_none());
    assert!(s0_map.insert("s0_21", 4).is_none());
    assert!(s0_map.unsubscribe("s0_44").is_none());
    assert!(s0_map.unsubscribe("s0_17").is_some());
    assert!(s0_map.unsubscribe("s0_21").is_some());
    let col_map: BroadcastMap<u64> = BroadcastMap::new();
    let k31: &str = "aaaaaaaaaaaaaaaabbbbbbbcccccccc";
    let k32: &str = "aaaaaaaaaaaaaaaa^bbbbbbbcccccccc";
    assert!(col_map.insert(k31, 4).is_none());
    assert!(col_map.unsubscribe(k32).is_none());
    assert!(col_map.insert("rk_16", 4).is_none());
    assert!(col_map.insert(k32, 4).is_none());
    assert!(col_map.unsubscribe(k32).is_some());
    assert!(col_map.unsubscribe(k31).is_some());
    assert!(col_map.unsubscribe("rk_16").is_some());
}

#[tokio::test]
async fn test_broadcast_map_inspection_clear_and_prune_empty() {
    let map: BroadcastMap<u64> = BroadcastMap::new();
    assert!(map.is_empty());
    assert_eq!(map.len(), 0);
    assert!(!map.contains_key("room-a"));
    assert!(map.get_channel("room-a").is_none());
    assert!(!map.unsubscribe_if_empty("room-a"));
    let ch_a: Broadcast<u64> = map.get_or_insert("room-a", 16);
    let mut rx_a: BroadcastReceiver<u64> = ch_a.subscribe();
    let ch_a_again: Broadcast<u64> = map.get_or_insert("room-a", 32);
    assert_eq!(ch_a_again.receiver_count(), 1);
    assert_eq!(ch_a_again.send(77).unwrap(), 1);
    assert_eq!(rx_a.recv().await, Ok(77));
    assert!(map.contains_key("room-a"));
    assert!(map.get_channel("room-a").is_some());
    assert!(!map.is_empty());
    assert_eq!(map.len(), 1);
    assert!(!map.unsubscribe_if_empty("room-a"));
    let _: Option<Broadcast<u64>> = map.insert("room-empty", 8);
    let _: Option<Broadcast<u64>> = map.insert("room-empty-2", 8);
    assert_eq!(map.len(), 3);
    let mut keys: Vec<String> = map.keys();
    keys.sort_unstable();
    assert_eq!(
        keys,
        vec![
            "room-a".to_owned(),
            "room-empty".to_owned(),
            "room-empty-2".to_owned()
        ]
    );
    assert_eq!(map.prune_empty(), 2);
    assert_eq!(map.len(), 1);
    assert!(map.contains_key("room-a"));
    assert!(!map.contains_key("room-empty"));
    drop(rx_a);
    assert!(map.unsubscribe_if_empty("room-a"));
    assert!(map.is_empty());
    for i in 0..300usize {
        let key: String = format!("bulk-room-{i}");
        let _: Option<Broadcast<u64>> = map.insert(&key, 4);
    }
    assert_eq!(map.len(), 300);
    let mut keep_rxs: Vec<BroadcastReceiver<u64>> = Vec::with_capacity(50);
    for i in 0..50usize {
        let key: String = format!("bulk-room-{i}");
        keep_rxs.push(map.subscribe(&key).unwrap());
    }
    assert_eq!(map.prune_empty(), 250);
    assert_eq!(map.len(), 50);
    assert_eq!(map.keys().len(), 50);
    map.clear();
    assert!(map.is_empty());
    assert_eq!(map.len(), 0);
    map.clear();
    assert_eq!(map.prune_empty(), 0);
    drop(keep_rxs);
}

#[test]
fn test_broadcast_map_swar_groups_tombstones_rehash_and_race() {
    let map: BroadcastMap<u64> = BroadcastMap::new();
    let _: Option<Broadcast<u64>> = map.insert("single-seed", 4);
    for i in 0..256usize {
        let miss: String = format!("single-miss-{i}");
        assert!(map.unsubscribe(&miss).is_none());
    }
    assert!(map.unsubscribe("single-seed").is_some());
    for i in 0..8_000usize {
        let key: String = format!("swar-key-{i}");
        let _: Option<Broadcast<u64>> = map.insert(&key, 4);
    }
    assert_eq!(map.len(), 8_000);
    for i in 0..8_000usize {
        let key: String = format!("swar-key-{i}");
        assert!(map.get_channel(&key).is_some());
    }
    for i in 0..200usize {
        let key: String = format!("swar-key-{i}");
        assert!(map.insert(&key, 8).is_some());
    }
    for i in 0..400usize {
        let miss: String = format!("swar-absent-{i}");
        assert!(map.get_channel(&miss).is_none());
        assert!(map.unsubscribe(&miss).is_none());
    }
    for i in 0..800usize {
        let key: String = format!("swar-key-{i}");
        assert!(map.unsubscribe(&key).is_some());
    }
    for round in 0..6usize {
        for i in 0..600usize {
            let key: String = format!("tomb-churn-{round}-{i}");
            let _: Option<Broadcast<u64>> = map.insert(&key, 4);
        }
        for i in 0..600usize {
            let key: String = format!("tomb-churn-{round}-{i}");
            assert!(map.unsubscribe(&key).is_some());
        }
    }
    for i in 800..1_600usize {
        let key: String = format!("swar-key-{i}");
        let pk: PrehashedKey = map.prehash_key(&key);
        assert!(map.try_send_prehashed(&pk, i as u64).is_err());
    }
    for i in 0..800usize {
        let miss: String = format!("swar-prehash-miss-{i}");
        let pk: PrehashedKey = map.prehash_key(&miss);
        assert_eq!(map.try_send_prehashed(&pk, i as u64).unwrap(), None);
    }
    let compact_tomb_map: BroadcastMap<u64> = BroadcastMap::new();
    for i in 0..1_200usize {
        let key: String = format!("cmp-seed-{i}");
        let _: Option<Broadcast<u64>> = compact_tomb_map.insert(&key, 4);
    }
    for i in 0..1_180usize {
        let key: String = format!("cmp-seed-{i}");
        assert!(compact_tomb_map.unsubscribe(&key).is_some());
    }
    for round in 0..12usize {
        for i in 0..400usize {
            let key: String = format!("cmp-cycle-{round}-{i}");
            let _: Option<Broadcast<u64>> = compact_tomb_map.insert(&key, 4);
        }
        for i in 0..395usize {
            let key: String = format!("cmp-cycle-{round}-{i}");
            assert!(compact_tomb_map.unsubscribe(&key).is_some());
        }
    }
    assert!(!compact_tomb_map.is_empty());
    map.clear();
    for i in 0..1_400usize {
        let key: String = format!("prune-full-{i}");
        let _: Option<Broadcast<u64>> = map.insert(&key, 4);
    }
    assert_eq!(map.prune_empty(), 1_400);
    assert!(map.is_empty());
    let shared: Arc<BroadcastMap<u64>> = Arc::new(BroadcastMap::new());
    let threads: usize = 8;
    let barrier: Arc<Barrier> = Arc::new(Barrier::new(threads));
    let mut handles: Vec<JoinHandle<()>> = Vec::with_capacity(threads);
    for _ in 0..threads {
        let map_ref: Arc<BroadcastMap<u64>> = Arc::clone(&shared);
        let bar_ref: Arc<Barrier> = Arc::clone(&barrier);
        handles.push(thread::spawn(move || {
            for k in 0..128usize {
                let key: String = format!("race-room-{k}");
                bar_ref.wait();
                let _: Broadcast<u64> = map_ref.get_or_insert(&key, 4);
            }
        }));
    }
    for handle in handles {
        handle.join().unwrap();
    }
    assert_eq!(shared.len(), 128);
}

#[test]
fn test_broadcast_map_many_thread_reader_slots_overflow_and_len_consistency() {
    let map: Arc<BroadcastMap<u64>> = Arc::new(BroadcastMap::new());
    let mut kept_receivers: Vec<BroadcastReceiver<u64>> = Vec::with_capacity(64);
    for idx in 0..64usize {
        let key: String = format!("hot-channel-{idx:03}");
        kept_receivers.push(map.subscribe_or_insert(&key, 32));
    }
    assert_eq!(map.len(), 64);
    assert!(!map.is_empty());
    let reader_threads: usize = 72;
    let writer_threads: usize = 4;
    let total_threads: usize = reader_threads + writer_threads;
    let barrier: Arc<Barrier> = Arc::new(Barrier::new(total_threads));
    let mut handles: Vec<JoinHandle<()>> = Vec::with_capacity(total_threads);
    for tid in 0..reader_threads {
        let map_ref: Arc<BroadcastMap<u64>> = Arc::clone(&map);
        let bar_ref: Arc<Barrier> = Arc::clone(&barrier);
        handles.push(thread::spawn(move || {
            bar_ref.wait();
            for iter in 0..2_000usize {
                let key_idx: usize = (tid + iter) & 63;
                let key: String = format!("hot-channel-{key_idx:03}");
                assert!(map_ref.contains_key(&key));
                assert!(map_ref.receiver_count(&key).unwrap_or(0) >= 1);
                if (iter & 127) == 0 {
                    let _: usize = map_ref.len();
                    let _: bool = map_ref.is_empty();
                    let _: Option<Broadcast<u64>> = map_ref.get_channel(&key);
                }
            }
        }));
    }
    for wid in 0..writer_threads {
        let map_ref: Arc<BroadcastMap<u64>> = Arc::clone(&map);
        let bar_ref: Arc<Barrier> = Arc::clone(&barrier);
        handles.push(thread::spawn(move || {
            bar_ref.wait();
            for iter in 0..400usize {
                let key: String = format!("churn-{wid}-{}", iter & 15);
                let _: Option<Broadcast<u64>> = map_ref.insert(&key, 8);
                let _: bool = map_ref.contains_key(&key);
                if (iter & 3) == 0 {
                    let _: bool = map_ref.unsubscribe_if_empty(&key);
                } else {
                    let _: Option<Broadcast<u64>> = map_ref.unsubscribe(&key);
                }
            }
        }));
    }
    for handle in handles {
        handle.join().unwrap();
    }
    let _: usize = map.prune_empty();
    assert_eq!(map.len(), 64);
    assert!(!map.is_empty());
    let cloned: BroadcastMap<u64> = (*map).clone();
    assert_eq!(cloned.len(), 64);
    assert!(format!("{cloned:?}").contains("hot-channel-000"));
    drop(kept_receivers);
    assert_eq!(map.prune_empty(), 64);
    assert_eq!(map.len(), 0);
    assert!(map.is_empty());
    let _: Option<Broadcast<u64>> = map.insert("reinsert-after-prune", 4);
    assert_eq!(map.len(), 1);
    map.clear();
    assert_eq!(map.len(), 0);
    assert!(map.is_empty());
    let race_map: Arc<BroadcastMap<u64>> = Arc::new(BroadcastMap::new());
    let _: Option<Broadcast<u64>> = race_map.insert("s0_17", 4);
    assert!(race_map.unsubscribe("s0_21").is_none());
    assert!(!race_map.unsubscribe_if_empty("s0_21"));
    assert!(!race_map.unsubscribe_if_empty("missing-shard-key"));
    let r_bar: Arc<Barrier> = Arc::new(Barrier::new(3));
    let m1: Arc<BroadcastMap<u64>> = Arc::clone(&race_map);
    let b1: Arc<Barrier> = Arc::clone(&r_bar);
    let t1: JoinHandle<()> = thread::spawn(move || {
        b1.wait();
        for i in 0..6_000usize {
            let _: Option<Broadcast<u64>> = m1.insert("s0_17", 4);
            if (i & 1) == 0 {
                let rx: Option<BroadcastReceiver<u64>> = m1.subscribe("s0_17");
                thread::yield_now();
                drop(rx);
            } else {
                let _: Option<Broadcast<u64>> = m1.unsubscribe("s0_17");
            }
        }
    });
    let m2: Arc<BroadcastMap<u64>> = Arc::clone(&race_map);
    let b2: Arc<Barrier> = Arc::clone(&r_bar);
    let t2: JoinHandle<()> = thread::spawn(move || {
        b2.wait();
        for _ in 0..6_000usize {
            let _: bool = m2.unsubscribe_if_empty("s0_17");
        }
    });
    let m3: Arc<BroadcastMap<u64>> = Arc::clone(&race_map);
    let b3: Arc<Barrier> = Arc::clone(&r_bar);
    let t3: JoinHandle<()> = thread::spawn(move || {
        b3.wait();
        for _ in 0..2_000usize {
            let _: usize = m3.prune_empty();
        }
    });
    t1.join().unwrap();
    t2.join().unwrap();
    t3.join().unwrap();
    let det_map: BroadcastMap<u64> = BroadcastMap::new();
    let _: Option<Broadcast<u64>> = det_map.insert("room-live", 4);
    for idx in 0..256usize {
        let probe_key: String = format!("room-missing-probe-{idx}");
        assert!(!det_map.unsubscribe_if_empty(&probe_key));
    }
    assert!(det_map.unsubscribe_if_empty("room-live"));
}

#[test]
fn test_broadcast_map_batch_and_throughput_benchmark() {
    let map: BroadcastMap<u64> = BroadcastMap::new();
    let mut keys: Vec<String> = Vec::with_capacity(64);
    let mut rxs: Vec<BroadcastReceiver<u64>> = Vec::with_capacity(64);
    for idx in 0..64usize {
        let key: String = format!("room-{idx:03}");
        rxs.push(map.subscribe_or_insert(&key, 64));
        keys.push(key);
    }
    let key_refs: Vec<&str> = keys.iter().map(String::as_str).collect();
    let single_iters: usize = 200_000;
    let start_single: Instant = Instant::now();
    let mut single_ok: usize = 0;
    for i in 0..single_iters {
        let key: &str = key_refs[i & 63];
        if matches!(
            map.try_send(black_box(key), black_box(i as u64)),
            Ok(Some(_))
        ) {
            single_ok += 1;
        }
    }
    let single_ns: f64 = start_single.elapsed().as_nanos() as f64 / single_iters as f64;
    assert_eq!(single_ok, single_iters);
    let batch_rounds: usize = 3_125;
    let start_batch: Instant = Instant::now();
    let mut batch_ok: usize = 0;
    for r in 0..batch_rounds {
        batch_ok += map.try_send_batch(
            key_refs
                .iter()
                .enumerate()
                .map(|(idx, key): (usize, &&str)| {
                    (black_box(*key), black_box((r * 64 + idx) as u64))
                }),
        );
    }
    let batch_ns: f64 = start_batch.elapsed().as_nanos() as f64 / (batch_rounds * 64) as f64;
    assert_eq!(batch_ok, batch_rounds * 64);
    assert_eq!(
        map.try_send_batch([("missing-key", 1u64), (key_refs[0], 2u64)]),
        1
    );
    let small_slice: [(&str, u64); 2] = [("missing-key", 10u64), (key_refs[1], 11u64)];
    assert_eq!(map.try_send_slice(&small_slice), 1);
    let large_slice: Vec<(&str, u64)> = key_refs
        .iter()
        .enumerate()
        .map(|(idx, k): (usize, &&str)| (*k, idx as u64))
        .collect();
    assert_eq!(map.try_send_slice(&large_slice), 64);
    let short_rx: BroadcastReceiver<u64> = map.subscribe_or_insert("s1", 8);
    assert_eq!(map.try_send("s1", 42).unwrap(), Some(1));
    assert_eq!(map.try_send("s1\0", 42).unwrap(), None);
    let long_key: &str = "very-long-channel-name-exceeding-twenty-two-bytes";
    let long_rx: BroadcastReceiver<u64> = map.subscribe_or_insert(long_key, 8);
    assert_eq!(map.try_send(long_key, 99).unwrap(), Some(1));
    assert_eq!(
        map.try_send("very-long-channel-name-other-suffix", 99)
            .unwrap(),
        None
    );
    let mut burst_rx: BroadcastReceiver<u64> = map.subscribe_or_insert("burst-room", 128);
    let burst_rounds: usize = 3_125;
    let start_burst: Instant = Instant::now();
    let mut burst_ok: usize = 0;
    for r in 0..burst_rounds {
        burst_ok += map.try_send_batch(
            (0..64usize)
                .map(|idx: usize| (black_box("burst-room"), black_box((r * 64 + idx) as u64))),
        );
    }
    let burst_ns: f64 = start_burst.elapsed().as_nanos() as f64 / (burst_rounds * 64) as f64;
    assert_eq!(burst_ok, burst_rounds * 64);
    let mut recv_buf: Vec<u64> = Vec::with_capacity(128);
    let _: Result<usize, TryRecvError> = burst_rx.try_recv_batch_into(&mut recv_buf, 128);
    drop(burst_rx);
    assert_eq!(map.try_send_batch(Vec::<(&str, u64)>::new()), 0);
    assert_eq!(
        map.try_send_batch([
            ("burst-room", 1u64),
            ("burst-room", 2u64),
            (key_refs[0], 3u64)
        ]),
        1
    );
    assert_eq!(
        map.try_send_batch([
            ("burst-room", 1u64),
            ("burst-room", 2u64),
            ("burst-room", 3u64)
        ]),
        0
    );
    let mut run_rx_a: BroadcastReceiver<u64> = map.subscribe_or_insert("run-a", 128);
    let mut run_rx_b: BroadcastReceiver<u64> = map.subscribe_or_insert("run-b", 128);
    let mut mixed_batch: Vec<(&str, u64)> = Vec::with_capacity(96);
    for idx in 0..40u64 {
        mixed_batch.push(("run-a", idx));
    }
    for idx in 0..3u64 {
        mixed_batch.push(("burst-room", idx));
    }
    for idx in 0..40u64 {
        mixed_batch.push(("run-b", idx));
    }
    assert_eq!(map.try_send_batch(mixed_batch.iter().copied()), 80);
    assert_eq!(map.try_send_slice(&mixed_batch), 80);
    let tail_run: Vec<(&str, u64)> = (0..70u64).map(|idx: u64| ("run-a", idx)).collect();
    assert_eq!(map.try_send_slice(&tail_run), 70);
    let exact_run: Vec<(&str, u64)> = (0..64u64).map(|idx: u64| ("run-a", idx)).collect();
    assert_eq!(map.try_send_slice(&exact_run), 64);
    let no_rx_run: Vec<(&str, u64)> = (0..20u64).map(|idx: u64| ("burst-room", idx)).collect();
    assert_eq!(map.try_send_slice(&no_rx_run), 0);
    let mut missing_run: Vec<(&str, u64)> =
        (0..18u64).map(|idx: u64| ("no-such-room", idx)).collect();
    missing_run.push(("run-b", 999));
    assert_eq!(map.try_send_slice(&missing_run), 1);
    let mut check_a: Vec<u64> = Vec::new();
    let _: Result<usize, TryRecvError> = run_rx_a.try_recv_batch_into(&mut check_a, 128);
    let _: Result<usize, TryRecvError> = run_rx_a.try_recv_batch_into(&mut check_a, 128);
    assert_eq!(check_a.len(), 128);
    let mut check_b: Vec<u64> = Vec::new();
    let _: Result<usize, TryRecvError> = run_rx_b.try_recv_batch_into(&mut check_b, 128);
    assert_eq!(check_b.len(), 81);
    assert!(map.pin_topic("missing-topic").is_none());
    let pinned: BroadcastTopic<u64> = map.pin_or_insert("pinned-topic", 128);
    let mut pin_rx: BroadcastReceiver<u64> = pinned.subscribe();
    let pinned_again: BroadcastTopic<u64> = map.pin_topic("pinned-topic").unwrap();
    assert_eq!(pinned_again.receiver_count(), 1);
    assert_eq!(pinned_again.try_send(501).unwrap(), 1);
    assert_eq!(pinned_again.send_batch(502..505u64), 3);
    assert_eq!(pinned_again.send_slice(&[505u64, 506u64]), 2);
    let mut pin_out: Vec<u64> = Vec::new();
    assert_eq!(pin_rx.try_recv_batch_into(&mut pin_out, 16), Ok(6));
    assert_eq!(pin_out, vec![501, 502, 503, 504, 505, 506]);
    let pin_iters: usize = 200_000;
    let start_pin: Instant = Instant::now();
    let mut pin_ok: usize = 0;
    for i in 0..pin_iters {
        if pinned.try_send(black_box(i as u64)).is_ok() {
            pin_ok += 1;
        }
    }
    let pin_ns: f64 = start_pin.elapsed().as_nanos() as f64 / pin_iters as f64;
    assert_eq!(pin_ok, pin_iters);
    let owned_ch: Broadcast<u64> = pinned_again.into_channel();
    assert_eq!(owned_ch.receiver_count(), 1);
    assert!(map.topic_handle("missing-handle-topic").is_none());
    let handle: TopicHandle<u64> = map.topic_handle_or_insert("handle-topic", 128);
    let mut handle_rx: BroadcastReceiver<u64> = handle.subscribe();
    let handle_again: TopicHandle<u64> = map.topic_handle("handle-topic").unwrap();
    let handle_cloned: TopicHandle<u64> = handle_again.clone();
    assert!(format!("{handle_cloned:?}").contains("TopicHandle"));
    assert_eq!(handle_cloned.receiver_count(), 1);
    assert_eq!(handle_cloned.channel().receiver_count(), 1);
    assert_eq!(handle_cloned.try_send(601).unwrap(), 1);
    assert_eq!(handle_cloned.try_send_batch(602..605u64), 3);
    assert_eq!(handle_cloned.try_send_slice(&[605u64, 606u64]), 2);
    let mut handle_out: Vec<u64> = Vec::new();
    assert_eq!(handle_rx.try_recv_batch_into(&mut handle_out, 16), Ok(6));
    assert_eq!(handle_out, vec![601, 602, 603, 604, 605, 606]);
    let handle_iters: usize = 200_000;
    let start_handle: Instant = Instant::now();
    let mut handle_ok: usize = 0;
    for i in 0..handle_iters {
        if handle.try_send(black_box(i as u64)).is_ok() {
            handle_ok += 1;
        }
    }
    let handle_ns: f64 = start_handle.elapsed().as_nanos() as f64 / handle_iters as f64;
    assert_eq!(handle_ok, handle_iters);
    let handle_owned: Broadcast<u64> = handle_cloned.into_channel();
    assert_eq!(handle_owned.receiver_count(), 1);
    drop(handle_rx);
    assert!(handle.try_send(700).is_err());
    drop(pin_rx);
    drop(run_rx_a);
    drop(run_rx_b);
    drop(short_rx);
    drop(long_rx);
    drop(rxs);
    assert_eq!(map.try_send_batch([(key_refs[0], 3u64)]), 0);
    let compact_map: BroadcastMap<u64> = BroadcastMap::new();
    let mut compact_rxs: Vec<BroadcastReceiver<u64>> = Vec::new();
    let mut created_keys: Vec<String> = Vec::with_capacity(832);
    for idx in 0..832usize {
        let k: String = format!("cmp-a-{idx:04}");
        compact_rxs.push(compact_map.subscribe_or_insert(&k, 4));
        created_keys.push(k);
    }
    for k in &created_keys {
        let _: Option<Broadcast<u64>> = compact_map.unsubscribe(k);
    }
    for idx in 0..256usize {
        let k: String = format!("cmp-b-{idx:04}");
        compact_rxs.push(compact_map.subscribe_or_insert(&k, 4));
    }
    assert_eq!(
        compact_map.send_batch([("cmp-b-0000", 7u64), ("cmp-b-0000", 8u64)]),
        2
    );
    drop(compact_rxs);
    let ov_small: BroadcastMap<u64> = BroadcastMap::new();
    let mut ov_small_rxs: Vec<BroadcastReceiver<u64>> = Vec::with_capacity(512);
    for idx in 0..512usize {
        let k: String = format!("ovs-{idx:04}");
        ov_small_rxs.push(ov_small.subscribe_or_insert(&k, 4));
    }
    assert_eq!(ov_small.prune_empty(), 0);
    for idx in 0..512usize {
        let k: String = format!("ovs-{idx:04}");
        assert!(ov_small.insert(&k, 4).is_some());
    }
    assert_eq!(ov_small.keys().len(), 512);
    assert!(format!("{ov_small:?}").contains("ovs-0000"));
    let ov_small_clone: BroadcastMap<u64> = ov_small.clone();
    assert_eq!(ov_small_clone.len(), 512);
    let ov_small_slice: Vec<(String, u64)> = (0..64usize)
        .map(|idx: usize| (format!("ovs-{idx:04}"), idx as u64))
        .chain((0..64usize).map(|idx: usize| (format!("ovs-miss-{idx:04}"), idx as u64)))
        .collect();
    let _: usize = ov_small.try_send_slice(&ov_small_slice);
    for idx in 0..256usize {
        let k: String = format!("ovs-{idx:04}");
        let _: Option<Broadcast<u64>> = ov_small.unsubscribe(&k);
    }
    for idx in 0..128usize {
        let k: String = format!("ovs-new-{idx:04}");
        let _: Option<Broadcast<u64>> = ov_small.insert(&k, 4);
    }
    for idx in 256..512usize {
        let k: String = format!("ovs-{idx:04}");
        let _: Option<Broadcast<u64>> = ov_small.insert(&k, 4);
    }
    ov_small_rxs.truncate(128);
    assert!(ov_small.prune_empty() > 0);
    drop(ov_small_rxs);
    let _: usize = ov_small.prune_empty();
    assert_eq!(ov_small.len(), 0);
    let ov_big: BroadcastMap<u64> = BroadcastMap::new();
    let mut ov_big_rxs: Vec<BroadcastReceiver<u64>> = Vec::with_capacity(4_800);
    for idx in 0..4_800usize {
        let k: String = format!("ovb-{idx:04}");
        ov_big_rxs.push(ov_big.subscribe_or_insert(&k, 4));
    }
    assert_eq!(ov_big.prune_empty(), 0);
    assert_eq!(ov_big.keys().len(), 4_800);
    assert!(format!("{ov_big:?}").contains("ovb-0000"));
    let ov_big_clone: BroadcastMap<u64> = ov_big.clone();
    assert_eq!(ov_big_clone.len(), 4_800);
    let ov_big_slice: Vec<(String, u64)> = (0..128usize)
        .map(|idx: usize| (format!("ovb-{idx:04}"), idx as u64))
        .chain((0..256usize).map(|idx: usize| (format!("ovb-miss-{idx:04}"), idx as u64)))
        .collect();
    assert_eq!(ov_big.try_send_slice(&ov_big_slice), 128);
    assert!(!ov_big.unsubscribe_if_empty("ovb-missing-in-populated-shard"));
    for idx in 0..256usize {
        let k: String = format!("ovb-{idx:04}");
        assert!(ov_big.insert(&k, 4).is_some());
    }
    for idx in 0..64usize {
        let k: String = format!("ovb-{idx:04}");
        let _: Option<Broadcast<u64>> = ov_big.unsubscribe(&k);
    }
    ov_big_rxs.truncate(2_400);
    assert!(ov_big.prune_empty() > 0);
    drop(ov_big_rxs);
    assert!(ov_big.prune_empty() > 0);
    assert_eq!(ov_big.len(), 0);
    let eq_map: BroadcastMap<u64> = BroadcastMap::new();
    let k2: &str = "ab";
    let k5: &str = "abcde";
    let k10: &str = "abcdefghij";
    let k30: &str = "012345678901234567890123456789";
    let _rx2: BroadcastReceiver<u64> = eq_map.subscribe_or_insert(k2, 64);
    let _rx5: BroadcastReceiver<u64> = eq_map.subscribe_or_insert(k5, 64);
    let _rx10: BroadcastReceiver<u64> = eq_map.subscribe_or_insert(k10, 64);
    let _rx30: BroadcastReceiver<u64> = eq_map.subscribe_or_insert(k30, 64);
    let eq_owned: Vec<(String, u64)> = vec![
        (k2.to_owned(), 1),
        (k2.to_owned(), 2),
        ("ac".to_owned(), 3),
        (k5.to_owned(), 4),
        (k5.to_owned(), 5),
        ("abcdf".to_owned(), 6),
        (k10.to_owned(), 7),
        (k10.to_owned(), 8),
        ("abcdefghik".to_owned(), 9),
        (k30.to_owned(), 10),
        (k30.to_owned(), 11),
        ("012345678901234567890123456780".to_owned(), 12),
        (k2.to_owned(), 13),
        (k5.to_owned(), 14),
        (k10.to_owned(), 15),
        (k30.to_owned(), 16),
    ];
    assert_eq!(eq_map.try_send_slice(&eq_owned), 12);
    assert_eq!(eq_map.try_send_batch(eq_owned), 12);
    let pk_short: PrehashedKey = PrehashedKey::new("room-000");
    let pk_alias: TopicKey = TopicKey::new("room-000");
    let pk_diff_len: PrehashedKey = PrehashedKey::new("room-0000");
    let pk_diff_bytes: PrehashedKey = PrehashedKey::new("room-001");
    let pk_long_a: PrehashedKey = PrehashedKey::new(long_key);
    let pk_long_b: PrehashedKey = PrehashedKey::new("very-long-channel-name-other-suffix");
    assert_eq!(pk_short.as_str(), "room-000");
    assert_eq!(pk_short.as_ref(), "room-000");
    assert_eq!(pk_short.hash(), pk_alias.hash());
    assert_eq!(pk_short, pk_alias);
    assert_ne!(pk_short, pk_diff_len);
    assert_ne!(pk_short, pk_diff_bytes);
    assert_ne!(pk_short, pk_long_a);
    assert_ne!(pk_long_a, pk_short);
    assert_ne!(pk_long_a, pk_long_b);
    assert_eq!(pk_long_a, PrehashedKey::new(long_key));
    let pre_map: BroadcastMap<u64> = BroadcastMap::new();
    let mut pre_keys: Vec<PrehashedKey> = Vec::with_capacity(64);
    let mut pre_rxs: Vec<BroadcastReceiver<u64>> = Vec::with_capacity(64);
    for idx in 0..64usize {
        let name: String = format!("room-{idx:03}");
        pre_rxs.push(pre_map.subscribe_or_insert(&name, 64));
        pre_keys.push(pre_map.prehash_key(&name));
    }
    let pk_missing: PrehashedKey = pre_map.prehash_key("missing-prehashed-key");
    let pk_empty: PrehashedKey = pre_map.prehash_key("empty-prehashed-key");
    let _: Option<Broadcast<u64>> = pre_map.insert("empty-prehashed-key", 8);
    assert_eq!(
        pre_map.try_send_prehashed(&pre_keys[0], 10).unwrap(),
        Some(1)
    );
    assert_eq!(pre_map.try_send_prehashed(&pk_missing, 11).unwrap(), None);
    assert!(pre_map.try_send_prehashed(&pk_empty, 12).is_err());
    let pre_single_iters: usize = 200_000;
    let start_pre_single: Instant = Instant::now();
    let mut pre_single_ok: usize = 0;
    for i in 0..pre_single_iters {
        let key: &PrehashedKey = &pre_keys[i & 63];
        if matches!(
            pre_map.try_send_prehashed(black_box(key), black_box(i as u64)),
            Ok(Some(_))
        ) {
            pre_single_ok += 1;
        }
    }
    let pre_single_ns: f64 = start_pre_single.elapsed().as_nanos() as f64 / pre_single_iters as f64;
    assert_eq!(pre_single_ok, pre_single_iters);
    let pre_batch_rounds: usize = 3_125;
    let start_pre_batch: Instant = Instant::now();
    let mut pre_batch_ok: usize = 0;
    for r in 0..pre_batch_rounds {
        pre_batch_ok += pre_map.try_send_batch_prehashed(pre_keys.iter().enumerate().map(
            |(idx, key): (usize, &PrehashedKey)| (black_box(key), black_box((r * 64 + idx) as u64)),
        ));
    }
    let pre_batch_ns: f64 =
        start_pre_batch.elapsed().as_nanos() as f64 / (pre_batch_rounds * 64) as f64;
    assert_eq!(pre_batch_ok, pre_batch_rounds * 64);
    let pre_slice_items: Vec<(&PrehashedKey, u64)> = pre_keys
        .iter()
        .enumerate()
        .map(|(idx, key): (usize, &PrehashedKey)| (key, idx as u64))
        .collect();
    let start_pre_slice: Instant = Instant::now();
    let mut pre_slice_ok: usize = 0;
    for _ in 0..pre_batch_rounds {
        pre_slice_ok += pre_map.try_send_slice_prehashed(black_box(&pre_slice_items));
    }
    let pre_slice_ns: f64 =
        start_pre_slice.elapsed().as_nanos() as f64 / (pre_batch_rounds * 64) as f64;
    assert_eq!(pre_slice_ok, pre_batch_rounds * 64);
    let topic_handles: Vec<TopicHandle<u64>> = pre_keys
        .iter()
        .map(|k: &PrehashedKey| pre_map.topic_handle(k.as_ref()).unwrap())
        .collect();
    let handle_items: Vec<(&TopicHandle<u64>, u64)> = topic_handles
        .iter()
        .enumerate()
        .map(|(idx, h): (usize, &TopicHandle<u64>)| (h, idx as u64))
        .collect();
    let start_handles: Instant = Instant::now();
    let mut handles_ok: usize = 0;
    for _ in 0..pre_batch_rounds {
        handles_ok += pre_map.try_send_handles(black_box(&handle_items));
    }
    let handles_ns: f64 =
        start_handles.elapsed().as_nanos() as f64 / (pre_batch_rounds * 64) as f64;
    assert_eq!(handles_ok, pre_batch_rounds * 64);
    let th_batch_vals: [u64; 64] = [7u64; 64];
    let start_th_batch: Instant = Instant::now();
    let mut th_batch_ok: usize = 0;
    for _ in 0..pre_batch_rounds {
        th_batch_ok += topic_handles[0].try_send_batch(black_box(0..64u64));
    }
    let th_batch_ns: f64 =
        start_th_batch.elapsed().as_nanos() as f64 / (pre_batch_rounds * 64) as f64;
    assert_eq!(th_batch_ok, pre_batch_rounds * 64);
    let start_th_slice: Instant = Instant::now();
    let mut th_slice_ok: usize = 0;
    for _ in 0..pre_batch_rounds {
        th_slice_ok += topic_handles[0].try_send_slice(black_box(&th_batch_vals));
    }
    let th_slice_ns: f64 =
        start_th_slice.elapsed().as_nanos() as f64 / (pre_batch_rounds * 64) as f64;
    assert_eq!(th_slice_ok, pre_batch_rounds * 64);
    assert_eq!(pre_map.try_send_handles(&[]), 0);
    assert_eq!(pre_map.try_send_handles(&[(&topic_handles[0], 1u64)]), 1);
    assert_eq!(
        pre_map.try_send_handles(&[(&topic_handles[0], 1u64), (&topic_handles[1], 2u64)]),
        2
    );
    assert_eq!(
        pre_map.try_send_handles(&[
            (&topic_handles[0], 1u64),
            (&topic_handles[1], 2u64),
            (&topic_handles[2], 3u64),
        ]),
        3
    );
    let th_burst_70: Vec<(&TopicHandle<u64>, u64)> =
        (0..70u64).map(|v: u64| (&topic_handles[0], v)).collect();
    assert_eq!(pre_map.try_send_handles(&th_burst_70), 70);
    let th_burst_64: Vec<(&TopicHandle<u64>, u64)> =
        (0..64u64).map(|v: u64| (&topic_handles[0], v)).collect();
    assert_eq!(pre_map.try_send_handles(&th_burst_64), 64);
    let empty_handle_rx: BroadcastReceiver<u64> = pre_map.subscribe_or_insert("empty-th", 16);
    let empty_handle: TopicHandle<u64> = pre_map.topic_handle("empty-th").unwrap();
    drop(empty_handle_rx);
    let th_empty_run: Vec<(&TopicHandle<u64>, u64)> =
        (0..6u64).map(|v: u64| (&empty_handle, v)).collect();
    assert_eq!(pre_map.try_send_handles(&th_empty_run), 0);
    assert_eq!(pre_map.try_send_handles(&[(&empty_handle, 1u64)]), 0);
    let wrap_slice_vals: [u64; 5] = [1, 2, 3, 4, 5];
    let wrap_rx: BroadcastReceiver<u64> = pre_map.subscribe_or_insert("wrap-th", 8);
    let wrap_h: TopicHandle<u64> = pre_map.topic_handle("wrap-th").unwrap();
    for _ in 0..4usize {
        assert_eq!(wrap_h.try_send_slice(&wrap_slice_vals), 5);
    }
    drop(wrap_rx);
    assert_eq!(pre_map.try_send_slice_prehashed(&[]), 0);
    assert_eq!(
        pre_map.try_send_slice_prehashed(&[(&pk_missing, 1u64), (&pre_keys[0], 2u64)]),
        1
    );
    let pre_burst_exact: Vec<(&PrehashedKey, u64)> =
        (0..64u64).map(|v: u64| (&pre_keys[2], v)).collect();
    assert_eq!(pre_map.try_send_slice_prehashed(&pre_burst_exact), 64);
    let pre_burst_large: Vec<(&PrehashedKey, u64)> =
        (0..70u64).map(|v: u64| (&pre_keys[2], v)).collect();
    assert_eq!(pre_map.try_send_slice_prehashed(&pre_burst_large), 70);
    let pre_burst_empty: Vec<(&PrehashedKey, u64)> =
        (0..20u64).map(|v: u64| (&pk_empty, v)).collect();
    assert_eq!(pre_map.try_send_slice_prehashed(&pre_burst_empty), 0);
    let mut pre_burst_missing: Vec<(&PrehashedKey, u64)> =
        (0..18u64).map(|v: u64| (&pk_missing, v)).collect();
    pre_burst_missing.push((&pre_keys[3], 99));
    assert_eq!(pre_map.try_send_slice_prehashed(&pre_burst_missing), 1);
    let mut pre_mixed_slice: Vec<(&PrehashedKey, u64)> = Vec::with_capacity(40);
    for v in 0..10u64 {
        pre_mixed_slice.push((&pre_keys[4], v));
    }
    pre_mixed_slice.push((&pk_missing, 100));
    pre_mixed_slice.push((&pk_empty, 101));
    for v in 0..10u64 {
        pre_mixed_slice.push((&pre_keys[5], v));
    }
    assert_eq!(pre_map.try_send_slice_prehashed(&pre_mixed_slice), 20);
    assert_eq!(
        pre_map.try_send_batch_prehashed(Vec::<(&PrehashedKey, u64)>::new()),
        0
    );
    assert_eq!(
        pre_map.try_send_batch_prehashed([(&pk_missing, 1u64), (&pre_keys[0], 2u64)]),
        1
    );
    assert_eq!(
        pre_map.try_send_batch_prehashed([
            (&pk_missing, 1u64),
            (&pk_missing, 2u64),
            (&pk_missing, 3u64),
            (&pre_keys[0], 4u64),
        ]),
        1
    );
    assert_eq!(
        pre_map.try_send_batch_prehashed((0..70u64).map(|v: u64| (&pre_keys[1], v))),
        70
    );
    assert_eq!(
        pre_map.try_send_batch_prehashed((0..12u64).map(|v: u64| (&pk_empty, v))),
        0
    );
    let pre_ov_map: BroadcastMap<u64> = BroadcastMap::new();
    let mut pre_ov_rxs: Vec<BroadcastReceiver<u64>> = Vec::with_capacity(512);
    let mut pre_ov_keys: Vec<PrehashedKey> = Vec::with_capacity(512);
    for idx in 0..512usize {
        let name: String = format!("pov-{idx:04}");
        pre_ov_rxs.push(pre_ov_map.subscribe_or_insert(&name, 8));
        pre_ov_keys.push(pre_ov_map.prehash_key(&name));
    }
    let pre_ov_miss: PrehashedKey = pre_ov_map.prehash_key("pov-miss-9999");
    for k in &pre_ov_keys {
        assert_eq!(pre_ov_map.try_send_prehashed(k, 1).unwrap(), Some(1));
    }
    let pre_ov_other: BroadcastMap<u64> = BroadcastMap::new();
    assert_eq!(
        pre_ov_other.try_send_prehashed(&pre_ov_keys[0], 1).unwrap(),
        None
    );
    let pre_ov_stale: PrehashedKey = pre_ov_map.prehash_key("pov-0000");
    assert!(pre_ov_map.unsubscribe("pov-0000").is_some());
    assert_eq!(
        pre_ov_map.try_send_prehashed(&pre_ov_stale, 1).unwrap(),
        None
    );
    let _re_rx: BroadcastReceiver<u64> = pre_ov_map.subscribe_or_insert("pov-0000", 8);
    assert_eq!(
        pre_ov_map.try_send_prehashed(&pre_ov_stale, 1).unwrap(),
        Some(1)
    );
    assert_eq!(
        pre_ov_map.try_send_prehashed(&pre_ov_miss, 1).unwrap(),
        None
    );
    assert_eq!(
        pre_ov_map.try_send_batch_prehashed(
            pre_ov_keys
                .iter()
                .map(|k: &PrehashedKey| (k, 2u64))
                .chain([(&pre_ov_miss, 3u64)]),
        ),
        512
    );
    let pre_ov_slice: Vec<(&PrehashedKey, u64)> = pre_ov_keys
        .iter()
        .map(|k: &PrehashedKey| (k, 4u64))
        .chain([(&pre_ov_miss, 5u64)])
        .collect();
    assert_eq!(pre_ov_map.try_send_slice_prehashed(&pre_ov_slice), 512);
    drop(pre_ov_rxs);
    drop(pre_rxs);
    let drop_map: BroadcastMap<String> = BroadcastMap::new();
    let drop_rx: BroadcastReceiver<String> = drop_map.subscribe_or_insert("drop-topic", 128);
    let drop_handle: TopicHandle<String> = drop_map.topic_handle("drop-topic").unwrap();
    assert_eq!(
        drop_handle.try_send_batch((0..64usize).map(|i: usize| format!("m-{i}"))),
        64
    );
    assert_eq!(
        drop_handle.try_send_batch((0..65usize).map(|i: usize| format!("n-{i}"))),
        65
    );
    assert_eq!(
        drop_handle.try_send_slice(&[String::from("s0"), String::from("s1")]),
        2
    );
    let mut opt_rx: Option<BroadcastReceiver<String>> = Some(drop_rx);
    let partial_sent: usize = drop_handle.try_send_batch((0..4usize).map(|i: usize| {
        if i == 2 {
            let _: Option<BroadcastReceiver<String>> = opt_rx.take();
        }
        format!("p-{i}")
    }));
    assert_eq!(partial_sent, 2);
    let slice_map: BroadcastMap<u64> = BroadcastMap::new();
    let mut slice_rx: BroadcastReceiver<u64> = slice_map.subscribe_or_insert("slice-edge", 8);
    let _slice_rx2: BroadcastReceiver<u64> = slice_map.subscribe_or_insert("slice-edge-2", 8);
    let slice_handle: TopicHandle<u64> = slice_map.topic_handle("slice-edge").unwrap();
    let slice_handle2: TopicHandle<u64> = slice_map.topic_handle("slice-edge-2").unwrap();
    let big_slice: [u64; 20] = [1u64; 20];
    assert_eq!(slice_handle.try_send_slice(&big_slice), 20);
    assert_eq!(
        slice_map.try_send_handles(&[
            (&slice_handle, 1u64),
            (&slice_handle, 2u64),
            (&slice_handle, 3u64),
            (&slice_handle, 4u64),
        ]),
        4
    );
    assert_eq!(
        slice_map.try_send_handles(&[
            (&slice_handle, 10u64),
            (&slice_handle, 20u64),
            (&slice_handle2, 30u64),
            (&slice_handle2, 40u64),
        ]),
        4
    );
    while !matches!(slice_rx.try_recv(), Err(TryRecvError::Empty)) {}
    fn poll_pending_then<F, G>(fut: F, after: G)
    where
        F: Future,
        G: FnOnce(),
    {
        let mut pinned: Pin<&mut F> = pin!(fut);
        let waker: &Waker = Waker::noop();
        let mut cx: Context<'_> = Context::from_waker(waker);
        assert!(matches!(pinned.as_mut().poll(&mut cx), Poll::Pending));
        after();
    }
    poll_pending_then(slice_rx.recv(), || {
        assert_eq!(slice_handle.try_send_slice(&[77u64, 88u64]), 2);
    });
    assert_eq!(slice_rx.try_recv(), Ok(77u64));
    assert_eq!(slice_rx.try_recv(), Ok(88u64));
    let mut oct_rxs: Vec<BroadcastReceiver<u64>> = Vec::with_capacity(8);
    let mut oct_handles: Vec<TopicHandle<u64>> = Vec::with_capacity(8);
    for idx in 0..8usize {
        let name: String = format!("oct-edge-{idx}");
        oct_rxs.push(slice_map.subscribe_or_insert(&name, 16));
        oct_handles.push(slice_map.topic_handle(&name).unwrap());
    }
    let oct_items: [(&TopicHandle<u64>, u64); 8] = [
        (&oct_handles[0], 100u64),
        (&oct_handles[1], 101u64),
        (&oct_handles[2], 102u64),
        (&oct_handles[3], 103u64),
        (&oct_handles[4], 104u64),
        (&oct_handles[5], 105u64),
        (&oct_handles[6], 106u64),
        (&oct_handles[7], 107u64),
    ];
    assert_eq!(slice_map.try_send_handles(&oct_items), 8);
    assert_eq!(slice_map.try_send_handles(&oct_items), 8);
    assert_eq!(slice_map.try_send_handles(&oct_items[..4]), 4);
    let oct_burst_64: Vec<(&TopicHandle<u64>, u64)> =
        (0..64u64).map(|v: u64| (&oct_handles[0], v)).collect();
    assert_eq!(slice_map.try_send_handles(&oct_burst_64), 64);
    let oct_burst_65: Vec<(&TopicHandle<u64>, u64)> =
        (0..65u64).map(|v: u64| (&oct_handles[1], v)).collect();
    assert_eq!(slice_map.try_send_handles(&oct_burst_65), 65);
    while !matches!(oct_rxs[0].try_recv(), Err(TryRecvError::Empty)) {}
    poll_pending_then(oct_rxs[0].recv(), || {
        assert_eq!(slice_map.try_send_handles(&oct_items), 8);
    });
    assert_eq!(oct_rxs[0].try_recv(), Ok(100u64));
    let _oct_empty_rx: BroadcastReceiver<u64> = slice_map.subscribe_or_insert("oct-empty", 8);
    let oct_empty_handle: TopicHandle<u64> = slice_map.topic_handle("oct-empty").unwrap();
    drop(_oct_empty_rx);
    let oct_with_empty: [(&TopicHandle<u64>, u64); 8] = [
        (&oct_handles[0], 1u64),
        (&oct_handles[1], 2u64),
        (&oct_handles[2], 3u64),
        (&oct_handles[3], 4u64),
        (&oct_handles[4], 5u64),
        (&oct_handles[5], 6u64),
        (&oct_handles[6], 7u64),
        (&oct_empty_handle, 8u64),
    ];
    assert_eq!(slice_map.try_send_handles(&oct_with_empty), 7);
    let oct_empty_burst: [(&TopicHandle<u64>, u64); 8] = [(&oct_empty_handle, 9u64); 8];
    assert_eq!(slice_map.try_send_handles(&oct_empty_burst), 0);
    let overcap_rx: BroadcastReceiver<u64> = slice_map.subscribe_or_insert("overcap-burst", 8);
    let overcap_h: TopicHandle<u64> = slice_map.topic_handle("overcap-burst").unwrap();
    let overcap_pk: PrehashedKey = slice_map.prehash_key("overcap-burst");
    let overcap_h_items: Vec<(&TopicHandle<u64>, u64)> =
        (0..24u64).map(|v: u64| (&overcap_h, v)).collect();
    assert_eq!(slice_map.try_send_handles(&overcap_h_items), 24);
    assert_eq!(slice_map.try_send_handles(&overcap_h_items), 24);
    let overcap_pk_items: Vec<(&PrehashedKey, u64)> =
        (0..24u64).map(|v: u64| (&overcap_pk, v)).collect();
    assert_eq!(slice_map.try_send_slice_prehashed(&overcap_pk_items), 24);
    let overcap_str_items: Vec<(&str, u64)> =
        (0..24u64).map(|v: u64| ("overcap-burst", v)).collect();
    assert_eq!(slice_map.try_send_slice(&overcap_str_items), 24);
    let mut overcap_wait_rx: BroadcastReceiver<u64> = overcap_rx;
    while !matches!(overcap_wait_rx.try_recv(), Err(TryRecvError::Empty)) {}
    poll_pending_then(overcap_wait_rx.recv(), || {
        let short_run: [(&TopicHandle<u64>, u64); 5] = [(&overcap_h, 77u64); 5];
        assert_eq!(slice_map.try_send_handles(&short_run), 5);
    });
    assert_eq!(overcap_wait_rx.try_recv(), Ok(77u64));
    drop(overcap_wait_rx);
    let drop_map: BroadcastMap<String> = BroadcastMap::new();
    let mut drop_rx: BroadcastReceiver<String> = drop_map.subscribe_or_insert("drop-burst", 8);
    let drop_h: TopicHandle<String> = drop_map.topic_handle("drop-burst").unwrap();
    let drop_items: Vec<(&TopicHandle<String>, String)> = (0..10u64)
        .map(|v: u64| (&drop_h, format!("msg-{v}")))
        .collect();
    assert_eq!(drop_map.try_send_handles(&drop_items), 10);
    assert!(matches!(drop_rx.try_recv(), Err(TryRecvError::Lagged(_))));
    drop(drop_rx);
    drop(oct_rxs);
    println!(
        "[bench tokio-broadcast] try_send={single_ns:.2}ns/op try_send_batch={batch_ns:.2}ns/op try_send_burst={burst_ns:.2}ns/op pinned_try_send={pin_ns:.2}ns/op topic_handle_try_send={handle_ns:.2}ns/op topic_handle_try_send_batch={th_batch_ns:.2}ns/op topic_handle_try_send_slice={th_slice_ns:.2}ns/op try_send_handles={handles_ns:.2}ns/op try_send_prehashed={pre_single_ns:.2}ns/op try_send_batch_prehashed={pre_batch_ns:.2}ns/op try_send_slice_prehashed={pre_slice_ns:.2}ns/op"
    );
}

use super::*;

#[test]
fn test_jump_consistent_hash_distribution_and_monotonicity() {
    assert_eq!(KetamaHasher::jump_consistent_hash(12345, 0), 0);
    assert_eq!(KetamaHasher::jump_consistent_hash(12345, 1), 0);
    let mut moved: usize = 0;
    let total: u64 = 10_000;
    for k in 0..total {
        let b10: u32 = KetamaHasher::jump_consistent_hash(k, 10);
        let b11: u32 = KetamaHasher::jump_consistent_hash(k, 11);
        assert!(b10 < 10);
        assert!(b11 < 11);
        if b10 != b11 {
            assert_eq!(b11, 10);
            moved += 1;
        }
    }
    assert!(moved > 700 && moved < 1200);
}

#[test]
fn test_consistent_hash_ring_weighted_and_replicas() {
    let mut ring: ConsistentHashRing<&str> = ConsistentHashRing::new(64);
    assert!(ring.is_empty());
    ring.add_node("node-a", "10.0.0.1");
    ring.add_weighted_node("node-b", "10.0.0.2", 2);
    ring.add_node("node-c", "10.0.0.3");
    assert_eq!(ring.len(), 3);
    assert_eq!(ring.virtual_len(), 256);
    let first: &&str = ring.get(b"user:42").unwrap();
    assert_eq!(ring.get(b"user:42"), Some(first));
    let replicas: Vec<&&str> = ring.get_replicas(b"user:42", 3);
    assert_eq!(replicas.len(), 3);
    let unique: HashSet<&&str> = replicas.iter().copied().collect();
    assert_eq!(unique.len(), 3);
    for i in 0..32u32 {
        let rep: Vec<&&str> = ring.get_replicas(&i.to_le_bytes(), 3);
        assert_eq!(rep.len(), 3);
    }
    let removed: Option<&str> = ring.remove_node("node-b");
    assert_eq!(removed, Some("10.0.0.2"));
    assert_eq!(ring.len(), 2);
}

#[test]
fn test_maglev_table_balance_and_minimal_disruption() {
    let nodes_a: Vec<(String, usize)> = (0..5usize)
        .map(|i: usize| (format!("srv-{i}"), i))
        .collect();
    let nodes_b: Vec<(String, usize)> = (0..4usize)
        .map(|i: usize| (format!("srv-{i}"), i))
        .collect();
    let mag_a: MaglevHash<usize> = MaglevHash::with_table_size(nodes_a, 1009);
    let mag_b: MaglevHash<usize> = MaglevHash::with_table_size(nodes_b, 1009);
    assert_eq!(mag_a.table_size(), 1009);
    let mut kept: usize = 0;
    let mut stayed_eligible: usize = 0;
    for i in 0..2000usize {
        let key: String = format!("key-{i}");
        let a: usize = *mag_a.get(key.as_bytes()).unwrap();
        let b: usize = *mag_b.get(key.as_bytes()).unwrap();
        if a < 4 {
            stayed_eligible += 1;
            if a == b {
                kept += 1;
            }
        }
    }
    assert!(kept * 100 / stayed_eligible >= 90);
}

#[test]
fn test_hash_bytes_all_length_classes_and_hash_key() {
    let h0: u64 = KetamaHasher::hash_bytes(b"");
    let h1: u64 = KetamaHasher::hash_bytes(b"a");
    let h3: u64 = KetamaHasher::hash_bytes(b"abc");
    let h4: u64 = KetamaHasher::hash_bytes(b"abcd");
    let h8: u64 = KetamaHasher::hash_bytes(b"abcdefgh");
    let h16: u64 = KetamaHasher::hash_bytes(b"0123456789abcdef");
    let h24: u64 = KetamaHasher::hash_bytes(b"0123456789abcdef01234567");
    let h32: u64 = KetamaHasher::hash_bytes(b"0123456789abcdef0123456789abcdef");
    let h48: u64 = KetamaHasher::hash_bytes(b"0123456789abcdef0123456789abcdef0123456789abcdef");
    let h80: u64 = KetamaHasher::hash_bytes(&[b'x'; 80]);
    assert_ne!(h0, h1);
    assert_ne!(h1, h3);
    assert_ne!(h3, h4);
    assert_ne!(h4, h8);
    assert_ne!(h8, h16);
    assert_ne!(h16, h24);
    assert_ne!(h24, h32);
    assert_ne!(h32, h48);
    assert_ne!(h48, h80);
    assert_eq!(
        KetamaHasher::hash_key("consistent-key"),
        KetamaHasher::hash_key("consistent-key")
    );
    assert_ne!(KetamaHasher::hash_key(&1u64), KetamaHasher::hash_key(&2u64));
    let mut mix_ring: ConsistentHashRing<usize> = ConsistentHashRing::new(16);
    for idx in 0..8usize {
        mix_ring.add_node(format!("mix-{idx}"), idx);
    }
    let mix_med: [&[u8]; 4] = [
        b"0123456789abcdef0",
        b"0123456789abcdef0123",
        b"0123456789abcdef012345678",
        b"0123456789abcdef0123456789abcdef",
    ];
    let mut got_med: Vec<Option<&usize>> = Vec::new();
    mix_ring.get_batch_into(&mix_med, &mut got_med);
    for i in 0..4usize {
        assert_eq!(got_med[i], mix_ring.get(mix_med[i]));
    }
    let mix_short: [&[u8]; 4] = [
        b"01234567",
        b"0123456789",
        b"0123456789abc",
        b"0123456789abcdef",
    ];
    let mut got_short: Vec<Option<&usize>> = Vec::new();
    mix_ring.get_batch_into(&mix_short, &mut got_short);
    for i in 0..4usize {
        assert_eq!(got_short[i], mix_ring.get(mix_short[i]));
    }
}

#[test]
fn test_consistent_hash_ring_edge_and_large_bucket_paths() {
    let mut ring: ConsistentHashRing<&str> = ConsistentHashRing::default();
    assert!(ring.is_empty());
    assert_eq!(ring.get(b"any"), None);
    assert!(ring.get_replicas(b"any", 3).is_empty());
    assert_eq!(ring.remove_node("missing"), None);
    ring.add_node("only", "v1");
    assert!(ring.get_replicas(b"any", 0).is_empty());
    ring.add_weighted_node("only", "v1-updated", 1);
    assert_eq!(ring.get(b"any"), Some(&"v1-updated"));
    ring.add_weighted_node("only", "v1-reweighted", 2);
    assert_eq!(ring.virtual_len(), DEFAULT_VIRTUAL_NODES * 2);
    assert_eq!(ring.remove_node("only"), Some("v1-reweighted"));
    assert!(ring.is_empty());
    let mut tiny: ConsistentHashRing<usize> = ConsistentHashRing::new(1);
    assert!(tiny.get_replicas(b"empty", 3).is_empty());
    tiny.add_node("n0", 0);
    tiny.add_node("n1", 1);
    tiny.add_node("n2", 2);
    assert!(tiny.get_replicas(b"zero", 0).is_empty());
    for i in 0..64u32 {
        let key: [u8; 4] = i.to_le_bytes();
        assert!(tiny.get(&key).is_some());
        let all: Vec<&usize> = tiny.get_replicas(&key, 3);
        assert_eq!(all.len(), 3);
        let two: Vec<&usize> = tiny.get_replicas(&key, 2);
        assert_eq!(two.len(), 2);
    }
    let mut small_dup: ConsistentHashRing<usize> = ConsistentHashRing::new(16);
    small_dup.add_node("s0", 0);
    small_dup.add_node("s1", 1);
    small_dup.add_node("s2", 2);
    for i in 0..32u32 {
        let key: [u8; 4] = i.to_le_bytes();
        assert_eq!(small_dup.get_replicas(&key, 3).len(), 3);
    }
    let mut big_bucket: ConsistentHashRing<usize> = ConsistentHashRing::new(120_000);
    big_bucket.add_node("dense", 7);
    let mut max_point: u64 = 0;
    for v in 0..120_000u64 {
        let h: u64 = KetamaHasher::hash_bytes_seeded(b"dense", v + 1);
        if h > max_point {
            max_point = h;
        }
    }
    let mut wrapped: bool = false;
    for i in 0..500_000u32 {
        let key: [u8; 4] = i.to_le_bytes();
        let h: u64 = KetamaHasher::hash_bytes(&key);
        if i < 512 {
            assert_eq!(big_bucket.get(&key), Some(&7));
        }
        if h > max_point {
            assert_eq!(big_bucket.get(&key), Some(&7));
            wrapped = true;
            break;
        }
    }
    assert!(wrapped);
    let mut mid_ring: ConsistentHashRing<usize> = ConsistentHashRing::new(2);
    for i in 0..100usize {
        mid_ring.add_node(format!("mid-{i}"), i);
    }
    for i in 0..16u32 {
        let key: [u8; 4] = i.to_le_bytes();
        assert_eq!(mid_ring.get_replicas(&key, 100).len(), 100);
        assert_eq!(mid_ring.get_replicas(&key, 5).len(), 5);
    }
    let mut many_single: ConsistentHashRing<usize> = ConsistentHashRing::new(1);
    for i in 0..260usize {
        many_single.add_node(format!("node-{i}"), i);
    }
    for i in 0..16u32 {
        let key: [u8; 4] = i.to_le_bytes();
        assert_eq!(many_single.get_replicas(&key, 260).len(), 260);
        assert_eq!(many_single.get_replicas(&key, 5).len(), 5);
    }
    let mut many_dup: ConsistentHashRing<usize> = ConsistentHashRing::new(2);
    for i in 0..260usize {
        many_dup.add_node(format!("dup-{i}"), i);
    }
    assert_eq!(many_dup.get_replicas(b"replica-key", 260).len(), 260);
}

#[test]
fn test_maglev_empty_primes_and_all_table_widths() {
    let empty: MaglevHash<usize> = MaglevHash::new(Vec::new());
    assert!(empty.is_empty());
    assert_eq!(empty.len(), 0);
    assert_eq!(empty.table_size(), DEFAULT_MAGLEV_TABLE_SIZE);
    assert_eq!(empty.get(b"key"), None);
    let p3: MaglevHash<usize> = MaglevHash::with_table_size(vec![("a".to_string(), 1)], 1);
    assert_eq!(p3.table_size(), 3);
    assert!(!p3.is_empty());
    assert_eq!(p3.len(), 1);
    let p11: MaglevHash<usize> = MaglevHash::with_table_size(vec![("a".to_string(), 1)], 8);
    assert_eq!(p11.table_size(), 11);
    let p29: MaglevHash<usize> = MaglevHash::with_table_size(vec![("a".to_string(), 1)], 25);
    assert_eq!(p29.table_size(), 29);
    let p53: MaglevHash<usize> = MaglevHash::with_table_size(vec![("a".to_string(), 1)], 49);
    assert_eq!(p53.table_size(), 53);
    let nodes_u16: Vec<(String, usize)> = (0..260usize)
        .map(|i: usize| (format!("u16-{i}"), i))
        .collect();
    let mag_u16: MaglevHash<usize> = MaglevHash::with_table_size(nodes_u16, 521);
    assert_eq!(mag_u16.len(), 260);
    assert!(mag_u16.get(b"probe-u16").is_some());
    let nodes_u32: Vec<(String, usize)> = vec![(String::new(), 42usize); 65_535];
    let mag_u32: MaglevHash<usize> = MaglevHash::with_table_size(nodes_u32, 17);
    assert_eq!(mag_u32.len(), 65_535);
    assert_eq!(mag_u32.get(b"probe-u32"), Some(&42));
}

#[test]
fn test_consistent_hash_ring_batch_and_lookup_apis() {
    let empty_batch: ConsistentHashRing<usize> =
        ConsistentHashRing::from_nodes(16, Vec::<(&str, usize, usize)>::new());
    assert!(empty_batch.is_empty());
    assert_eq!(empty_batch.get_by_hash(12345), None);
    let mut ring: ConsistentHashRing<&str> = ConsistentHashRing::from_nodes(
        32,
        [
            ("n1", "10.0.0.1", 1),
            ("n2", "10.0.0.2", 2),
            ("n1", "10.0.0.11", 3),
        ],
    );
    assert_eq!(ring.len(), 2);
    assert_eq!(ring.virtual_len(), 32 * 5);
    assert!(ring.contains_node("n1"));
    assert!(!ring.contains_node("missing"));
    assert_eq!(ring.get_node("n1"), Some(&"10.0.0.11"));
    assert_eq!(ring.get_node("missing"), None);
    ring.add_nodes_batch(Vec::<(&str, &str, usize)>::new());
    ring.add_nodes_batch([("n2", "10.0.0.22", 2), ("n3", "10.0.0.3", 0)]);
    assert_eq!(ring.len(), 3);
    assert_eq!(ring.get_node("n2"), Some(&"10.0.0.22"));
    assert_eq!(ring.get_node("n3"), Some(&"10.0.0.3"));
    let collected: Vec<(&str, &str, usize)> = ring
        .iter_nodes()
        .map(|(id, val, w): (&str, &&str, usize)| (id, *val, w))
        .collect();
    assert_eq!(
        collected,
        vec![
            ("n1", "10.0.0.11", 3),
            ("n2", "10.0.0.22", 2),
            ("n3", "10.0.0.3", 1),
        ]
    );
    let hash: u64 = KetamaHasher::hash_bytes(b"session:99");
    assert_eq!(ring.get_by_hash(hash), ring.get(b"session:99"));
    let mut buf: Vec<&&str> = Vec::new();
    ring.get_replicas_into(b"session:99", 2, &mut buf);
    assert_eq!(buf, ring.get_replicas(b"session:99", 2));
    ring.get_replicas_into(b"session:99", 0, &mut buf);
    assert!(buf.is_empty());
    let large_nodes: Vec<(String, usize, usize)> = (0..260usize)
        .map(|i: usize| (format!("node-{i:03}"), i, 1))
        .collect();
    let large_ring: ConsistentHashRing<usize> = ConsistentHashRing::from_nodes(2, large_nodes);
    for seed in 0..500u32 {
        let r16: Vec<&usize> = large_ring.get_replicas(&seed.to_le_bytes(), 16);
        assert_eq!(r16.len(), 16);
    }
    let r20: Vec<&usize> = large_ring.get_replicas(b"hot-key-260", 20);
    assert_eq!(r20.len(), 20);
    let uniq20: HashSet<usize> = r20.iter().copied().copied().collect();
    assert_eq!(uniq20.len(), 20);
}

#[test]
fn test_consistent_hash_ring_eytzinger_oracle_and_benchmark() {
    let nodes: Vec<(String, usize, usize)> = (0..2048usize)
        .map(|i: usize| (format!("srv-{i:04}"), i, 1))
        .collect();
    let ring: ConsistentHashRing<usize> = ConsistentHashRing::from_nodes(128, nodes);
    assert_eq!(ring.virtual_len(), 262_144);
    let mut probe: u64 = 0;
    while probe < 2048 {
        let h: u64 = KetamaHasher::hash_bytes(&probe.to_le_bytes());
        assert!(ring.get_by_hash(h).is_some());
        probe += 1;
    }
    assert_eq!(ring.get_replicas(b"eytzinger-replica", 3).len(), 3);
    assert!(ring.get_by_hash(u64::MAX).is_some());
    assert!(ring.get_by_hash(0).is_some());
    let mut wrap_hit: bool = false;
    let mut wrap_key: u64 = 0;
    while wrap_key < 512 {
        let h: u64 = (wrap_key << 52) | ((1u64 << 52) - 1);
        assert!(ring.get_by_hash(h).is_some());
        let reps: Vec<&usize> = ring.get_replicas(&wrap_key.to_le_bytes(), 2);
        assert_eq!(reps.len(), 2);
        wrap_hit = true;
        wrap_key += 1;
    }
    let mut rep_key: u64 = 0;
    while rep_key < 1024 {
        let reps: Vec<&usize> = ring.get_replicas(&rep_key.to_be_bytes(), 2);
        assert_eq!(reps.len(), 2);
        rep_key += 1;
    }
    assert!(wrap_hit);
    let mut end_bucket: ConsistentHashRing<usize> = ConsistentHashRing::new(40_000);
    end_bucket.add_node("end-a", 1);
    end_bucket.add_node("end-b", 2);
    assert_eq!(end_bucket.get_replicas(&[0xFFu8; 8], 2).len(), 2);
    assert!(end_bucket.get_by_hash(u64::MAX).is_some());
    let mut best_k: u64 = 0;
    let mut best_h: u64 = 0;
    let mut scan_k: u64 = 0;
    while scan_k < 3_000_000 {
        let h: u64 = KetamaHasher::hash_bytes(&scan_k.to_le_bytes());
        if h > best_h {
            best_h = h;
            best_k = scan_k;
        }
        scan_k += 1;
    }
    assert_eq!(ring.get_replicas(&best_k.to_le_bytes(), 2).len(), 2);
    assert_eq!(end_bucket.get_replicas(&best_k.to_le_bytes(), 2).len(), 2);
    let small_nodes: Vec<(String, usize, usize)> = (0..32usize)
        .map(|i: usize| (format!("sm-{i:02}"), i, 1))
        .collect();
    let small_ring: ConsistentHashRing<usize> = ConsistentHashRing::from_nodes(128, small_nodes);
    let many_phys_nodes: Vec<(String, usize, usize)> = (0..4_100usize)
        .map(|i: usize| (format!("np-{i:04}"), i, 1))
        .collect();
    let many_phys_ring: ConsistentHashRing<usize> =
        ConsistentHashRing::from_nodes(40, many_phys_nodes);
    assert!(many_phys_ring.get_by_hash(0).is_some());
    assert!(many_phys_ring.get_by_hash(u64::MAX).is_some());
    let mut mp_bucket: u64 = 0;
    while mp_bucket < 64 {
        let h: u64 = (mp_bucket << 52) | ((1u64 << 52) - 1);
        assert!(many_phys_ring.get_by_hash(h).is_some());
        mp_bucket += 1;
    }
    assert_eq!(many_phys_ring.get_replicas(b"unpacked-key", 3).len(), 3);
    assert_eq!(
        many_phys_ring.get_replicas(&best_k.to_le_bytes(), 2).len(),
        2
    );
    let mut med_ring: ConsistentHashRing<usize> = ConsistentHashRing::new(1000);
    for i in 0..20usize {
        med_ring.add_node(format!("m-{i}"), i);
    }
    for probe in 0..256u64 {
        let h: u64 = probe.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        assert!(med_ring.get_by_hash(h).is_some());
        assert_eq!(med_ring.get_replicas(&h.to_le_bytes(), 2).len(), 2);
    }
    let iterations: usize = 500_000;
    let start_small: Instant = Instant::now();
    let mut acc_small: usize = 0;
    let mut i: u64 = 0;
    while (i as usize) < iterations {
        let h: u64 = black_box(i.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        if let Some(&v) = small_ring.get_by_hash(h) {
            acc_small = acc_small.wrapping_add(v);
        }
        i += 1;
    }
    let small_ns: f64 = start_small.elapsed().as_nanos() as f64 / iterations as f64;
    let start_large: Instant = Instant::now();
    let mut acc_large: usize = 0;
    let mut j: u64 = 0;
    while (j as usize) < iterations {
        let h: u64 = black_box(j.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        if let Some(&v) = ring.get_by_hash(h) {
            acc_large = acc_large.wrapping_add(v);
        }
        j += 1;
    }
    let large_ns: f64 = start_large.elapsed().as_nanos() as f64 / iterations as f64;
    black_box((acc_small, acc_large));
    println!(
        "[bench ketama-hash-ring] ring_4k_vnodes={small_ns:.2}ns/op ring_262k_vnodes={large_ns:.2}ns/op"
    );
}

#[test]
fn test_consistent_hash_ring_and_maglev_batch_routing_parity_and_bench() {
    let empty_ring: ConsistentHashRing<usize> = ConsistentHashRing::new(16);
    let keys_sample: Vec<&[u8]> = vec![b"k0", b"k1", b"k2", b"k3", b"k4", b"k5"];
    let hashes_sample: Vec<u64> = vec![0, 1, 2, 3, u64::MAX];
    assert_eq!(empty_ring.get_batch(&keys_sample), vec![None; 6]);
    assert_eq!(empty_ring.get_by_hash_batch(&hashes_sample), vec![None; 5]);
    assert!(empty_ring.get_batch(&[] as &[&[u8]]).is_empty());
    assert!(empty_ring.get_by_hash_batch(&[]).is_empty());
    let small_nodes: Vec<(String, usize, usize)> = (0..16usize)
        .map(|i: usize| (format!("bsm-{i:02}"), i, 1))
        .collect();
    let small_ring: ConsistentHashRing<usize> = ConsistentHashRing::from_nodes(64, small_nodes);
    let mut small_out: Vec<Option<&usize>> = vec![Some(&0usize); 3];
    small_ring.get_batch_into(&keys_sample, &mut small_out);
    let small_expected: Vec<Option<&usize>> = keys_sample
        .iter()
        .map(|k: &&[u8]| small_ring.get(k))
        .collect();
    assert_eq!(small_out, small_expected);
    let mut small_hash_out: Vec<Option<&usize>> = Vec::new();
    small_ring.get_by_hash_batch_into(&hashes_sample, &mut small_hash_out);
    let small_hash_expected: Vec<Option<&usize>> = hashes_sample
        .iter()
        .map(|&h: &u64| small_ring.get_by_hash(h))
        .collect();
    assert_eq!(small_hash_out, small_hash_expected);
    let large_nodes: Vec<(String, usize, usize)> = (0..256usize)
        .map(|i: usize| (format!("blg-{i:03}"), i, 1))
        .collect();
    let large_ring: ConsistentHashRing<usize> = ConsistentHashRing::from_nodes(1024, large_nodes);
    let owned_keys: Vec<Vec<u8>> = (0..4096usize)
        .map(|i: usize| format!("batch-route-key-{i:06}").into_bytes())
        .collect();
    let key_slices: Vec<&[u8]> = owned_keys.iter().map(Vec::as_slice).collect();
    let batch_res: Vec<Option<&usize>> = large_ring.get_batch(&key_slices);
    for (idx, &k) in key_slices.iter().enumerate() {
        assert_eq!(batch_res[idx], large_ring.get(k));
    }
    let test_hashes: Vec<u64> = (0..4096u64)
        .map(|i: u64| i.wrapping_mul(0x9E37_79B9_7F4A_7C15))
        .chain([0u64, u64::MAX, (1u64 << 52) - 1, (4095u64 << 52) | 1])
        .collect();
    let hash_res: Vec<Option<&usize>> = large_ring.get_by_hash_batch(&test_hashes);
    for (idx, &h) in test_hashes.iter().enumerate() {
        assert_eq!(hash_res[idx], large_ring.get_by_hash(h));
    }
    let many_phys_nodes: Vec<(String, usize, usize)> = (0..4_100usize)
        .map(|i: usize| (format!("bnp-{i:04}"), i, 1))
        .collect();
    let many_phys_ring: ConsistentHashRing<usize> =
        ConsistentHashRing::from_nodes(40, many_phys_nodes);
    let unpacked_res: Vec<Option<&usize>> = many_phys_ring.get_by_hash_batch(&test_hashes[..128]);
    for (idx, &h) in test_hashes[..128].iter().enumerate() {
        assert_eq!(unpacked_res[idx], many_phys_ring.get_by_hash(h));
    }
    let empty_mag: MaglevHash<usize> = MaglevHash::with_table_size(Vec::new(), 101);
    assert_eq!(empty_mag.get_batch(&keys_sample), vec![None; 6]);
    assert!(empty_mag.get_batch(&[] as &[&[u8]]).is_empty());
    let mag_u8: MaglevHash<usize> = MaglevHash::with_table_size(
        (0..8usize)
            .map(|i: usize| (format!("mu8-{i}"), i))
            .collect(),
        1009,
    );
    let mut mag_out: Vec<Option<&usize>> = Vec::new();
    mag_u8.get_batch_into(&key_slices[..64], &mut mag_out);
    for (idx, &k) in key_slices[..64].iter().enumerate() {
        assert_eq!(mag_out[idx], mag_u8.get(k));
    }
    let mag_u16: MaglevHash<usize> = MaglevHash::with_table_size(
        (0..260usize)
            .map(|i: usize| (format!("mu16-{i}"), i))
            .collect(),
        1009,
    );
    let mag_u16_res: Vec<Option<&usize>> = mag_u16.get_batch(&key_slices[..32]);
    for (idx, &k) in key_slices[..32].iter().enumerate() {
        assert_eq!(mag_u16_res[idx], mag_u16.get(k));
    }
    let mag_u32: MaglevHash<usize> = MaglevHash::with_table_size(
        (0..65_540usize)
            .map(|i: usize| (format!("mu32-{i}"), i))
            .collect(),
        65_537,
    );
    let mag_u32_res: Vec<Option<&usize>> = mag_u32.get_batch(&key_slices[..16]);
    for (idx, &k) in key_slices[..16].iter().enumerate() {
        assert_eq!(mag_u32_res[idx], mag_u32.get(k));
    }
    let rounds: usize = 64;
    let mut bench_out: Vec<Option<&usize>> = Vec::with_capacity(test_hashes.len());
    let start_batch: Instant = Instant::now();
    let mut batch_acc: usize = 0;
    for _ in 0..rounds {
        large_ring.get_by_hash_batch_into(black_box(&test_hashes), &mut bench_out);
        if let Some(&Some(&v)) = bench_out.first() {
            batch_acc = batch_acc.wrapping_add(v);
        }
    }
    let batch_ns: f64 =
        start_batch.elapsed().as_nanos() as f64 / (rounds * test_hashes.len()) as f64;
    black_box(batch_acc);
    let mut mag_out: Vec<Option<&usize>> = Vec::with_capacity(key_slices.len());
    let mut small_wrap: ConsistentHashRing<usize> = ConsistentHashRing::new(128);
    for i in 0..32usize {
        small_wrap.add_node(format!("sw-{i}"), i);
    }
    let mut sw_queries: Vec<u64> = (0..32u64).map(|b: u64| b << 52).collect();
    sw_queries.push(u64::MAX);
    let sw_res: Vec<Option<&usize>> = small_wrap.get_by_hash_batch(&sw_queries);
    for (idx, &h) in sw_queries.iter().enumerate() {
        assert_eq!(sw_res[idx], small_wrap.get_by_hash(h));
    }
    let mut big_unpacked: ConsistentHashRing<usize> = ConsistentHashRing::new(20);
    for i in 0..4_100usize {
        big_unpacked.add_node(format!("bu-{i}"), i);
    }
    let bu_res: Vec<Option<&usize>> = big_unpacked.get_by_hash_batch(&[u64::MAX, 0]);
    assert_eq!(bu_res[0], big_unpacked.get_by_hash(u64::MAX));
    assert_eq!(bu_res[1], big_unpacked.get_by_hash(0));
    for &n in &[0usize, 1, 2, 3, 4, 5, 7, 8, 63, 64, 65] {
        let mut ring_out: Vec<Option<&usize>> = Vec::new();
        large_ring.get_by_hash_batch_into(&test_hashes[..n], &mut ring_out);
        for (idx, &h) in test_hashes[..n].iter().enumerate() {
            assert_eq!(ring_out[idx], large_ring.get_by_hash(h));
        }
        mag_u16.get_batch_into(&key_slices[..n], &mut mag_out);
        for (idx, &k) in key_slices[..n].iter().enumerate() {
            assert_eq!(mag_out[idx], mag_u16.get(k));
        }
    }
    let start_mag: Instant = Instant::now();
    let mut mag_acc: usize = 0;
    for _ in 0..rounds {
        mag_u16.get_batch_into(black_box(&key_slices), &mut mag_out);
        if let Some(&Some(&v)) = mag_out.first() {
            mag_acc = mag_acc.wrapping_add(v);
        }
    }
    let mag_ns: f64 = start_mag.elapsed().as_nanos() as f64 / (rounds * key_slices.len()) as f64;
    black_box(mag_acc);
    let mut flat_key_data: Vec<u8> = Vec::with_capacity(key_slices.len() * 24);
    let mut flat_key_offs: Vec<u32> = Vec::with_capacity(key_slices.len() + 1);
    flat_key_offs.push(0);
    for &k in &key_slices {
        flat_key_data.extend_from_slice(k);
        flat_key_offs.push(flat_key_data.len() as u32);
    }
    let start_mag_flat: Instant = Instant::now();
    let mut mag_flat_acc: usize = 0;
    for _ in 0..rounds {
        mag_u16.get_nodes_flat_batch_into(
            black_box(&flat_key_data),
            black_box(&flat_key_offs),
            &mut mag_out,
        );
        if let Some(&Some(&v)) = mag_out.first() {
            mag_flat_acc = mag_flat_acc.wrapping_add(v);
        }
    }
    let mag_flat_ns: f64 =
        start_mag_flat.elapsed().as_nanos() as f64 / (rounds * key_slices.len()) as f64;
    black_box(mag_flat_acc);
    let start_ring_flat: Instant = Instant::now();
    let mut ring_flat_acc: usize = 0;
    for _ in 0..rounds {
        large_ring.get_nodes_flat_batch_into(
            black_box(&flat_key_data),
            black_box(&flat_key_offs),
            &mut mag_out,
        );
        if let Some(&Some(&v)) = mag_out.first() {
            ring_flat_acc = ring_flat_acc.wrapping_add(v);
        }
    }
    let ring_flat_ns: f64 =
        start_ring_flat.elapsed().as_nanos() as f64 / (rounds * key_slices.len()) as f64;
    black_box(ring_flat_acc);
    println!(
        "[bench ketama-hash-ring] ring_262k_batch={batch_ns:.2}ns/op maglev_batch={mag_ns:.2}ns/op ring_262k_flat_batch={ring_flat_ns:.2}ns/op maglev_flat_batch={mag_flat_ns:.2}ns/op"
    );
}

#[test]
fn test_maglev_and_ring_hash_bytes_4_and_large_table_prefetch_parity() {
    let nodes: Vec<(String, usize)> = (0..32usize)
        .map(|i: usize| (format!("node-{i:02}"), i))
        .collect();
    let mag_direct: MaglevHash<usize> = MaglevHash::with_table_size(nodes.clone(), 4_099);
    let mag_large_u8: MaglevHash<usize> = MaglevHash::with_table_size(nodes.clone(), 262_147);
    let mut ring: ConsistentHashRing<usize> = ConsistentHashRing::new(32);
    for (id, v) in nodes {
        ring.add_node(id, v);
    }
    let k28: Vec<String> = (0..45usize)
        .map(|i: usize| format!("ketama-twenty-eight-key-{i:04}"))
        .collect();
    let k12: Vec<String> = (0..45usize)
        .map(|i: usize| format!("k12-key-{i:04}"))
        .collect();
    let kmix: Vec<String> = (0..45usize)
        .map(|i: usize| match i % 3 {
            0 => format!("x{i}"),
            1 => format!("key-len-12-{i:02}"),
            _ => format!("very-long-ketama-key-beyond-thirty-two-bytes-{i:04}"),
        })
        .collect();
    for group in [&k28, &k12, &kmix] {
        let slices: Vec<&[u8]> = group.iter().map(|s: &String| s.as_bytes()).collect();
        for &n in &[0usize, 1, 3, 4, 15, 16, 17, 19, 20, 21, 35, 45] {
            let d_res: Vec<Option<&usize>> = mag_direct.get_batch(&slices[..n]);
            let l_res: Vec<Option<&usize>> = mag_large_u8.get_batch(&slices[..n]);
            let r_res: Vec<Option<&usize>> = ring.get_batch(&slices[..n]);
            let mut rn_buf: Vec<Option<&usize>> = Vec::new();
            ring.get_nodes_batch_into(&slices[..n], &mut rn_buf);
            assert_eq!(rn_buf, r_res);
            assert_eq!(ring.get_nodes_batch(&slices[..n]), r_res);
            for (idx, &k) in slices[..n].iter().enumerate() {
                assert_eq!(d_res[idx], mag_direct.get(k));
                assert_eq!(l_res[idx], mag_large_u8.get(k));
                assert_eq!(r_res[idx], ring.get(k));
            }
        }
    }
    let mut big_ring: ConsistentHashRing<usize> = ConsistentHashRing::new(1);
    for i in 0..4_100usize {
        big_ring.add_node(format!("big-{i}"), i);
    }
    let mut big_hashes: Vec<u64> = (0..64u64)
        .map(|i: u64| i.wrapping_mul(0x9e37_79b9_7f4a_7c15))
        .collect();
    big_hashes.push(0);
    big_hashes.push(u64::MAX);
    big_hashes.push(u64::MAX - 1);
    let mut big_out: Vec<Option<&usize>> = Vec::new();
    big_ring.get_by_hash_batch_into(&big_hashes, &mut big_out);
    for (idx, &h) in big_hashes.iter().enumerate() {
        assert_eq!(big_out[idx], big_ring.get_by_hash(h));
    }
    let big_keys: Vec<String> = (0..24usize)
        .map(|i: usize| format!("unpacked-ring-key-{i:04}"))
        .collect();
    let big_key_slices: Vec<&[u8]> = big_keys.iter().map(|s: &String| s.as_bytes()).collect();
    big_ring.get_batch_into(&big_key_slices, &mut big_out);
    for (idx, &k) in big_key_slices.iter().enumerate() {
        assert_eq!(big_out[idx], big_ring.get(k));
    }
    assert_eq!(big_ring.get_by_hash(u64::MAX), big_ring.get_by_hash(0));
    let mixed_nodes: Vec<(String, usize, usize)> = (0..512usize)
        .map(|i: usize| (format!("mx-{i:03}"), i, 1))
        .collect();
    let mixed_ring: ConsistentHashRing<usize> = ConsistentHashRing::from_nodes(128, mixed_nodes);
    let mixed_hashes: Vec<u64> = (0..128u64).map(|i: u64| i << 52).collect();
    let mut mixed_out: Vec<Option<&usize>> = Vec::new();
    mixed_ring.get_by_hash_batch_into(&mixed_hashes, &mut mixed_out);
    for (idx, &h) in mixed_hashes.iter().enumerate() {
        assert_eq!(mixed_out[idx], mixed_ring.get_by_hash(h));
    }
    let mixed_keys: Vec<String> = (0..75usize)
        .map(|i: usize| format!("fused-ring-batch-key-{i:04}"))
        .collect();
    let mixed_key_slices: Vec<&[u8]> = mixed_keys.iter().map(|s: &String| s.as_bytes()).collect();
    for &n in &[0usize, 1, 3, 4, 15, 16, 17, 19, 20, 21, 63, 75] {
        let mut out_k: Vec<Option<&usize>> = Vec::new();
        mixed_ring.get_batch_into(&mixed_key_slices[..n], &mut out_k);
        for (idx, &k) in mixed_key_slices[..n].iter().enumerate() {
            assert_eq!(out_k[idx], mixed_ring.get(k));
        }
    }
    let mut big_ring_eytz: ConsistentHashRing<usize> = ConsistentHashRing::new(512);
    for i in 0..512usize {
        big_ring_eytz.add_node(format!("eytz-{i:03}"), i);
    }
    let mut eytz_keys: Vec<String> = (0..64usize)
        .map(|i: usize| format!("eytz-fused-batch-key-{i:04}"))
        .collect();
    eytz_keys.push("z".to_owned());
    let eytz_slices: Vec<&[u8]> = eytz_keys.iter().map(|s: &String| s.as_bytes()).collect();
    for &n in &[0usize, 1, 3, 4, 15, 16, 17, 19, 20, 21, 65] {
        let mut out_e: Vec<Option<&usize>> = Vec::new();
        big_ring_eytz.get_batch_into(&eytz_slices[..n], &mut out_e);
        for (idx, &k) in eytz_slices[..n].iter().enumerate() {
            assert_eq!(out_e[idx], big_ring_eytz.get(k));
        }
    }
    let mut wrap_eytz_hashes: Vec<u64> = Vec::with_capacity(28);
    for i in 0..24u64 {
        let b: u64 = i & 15;
        wrap_eytz_hashes.push((b << 52) | ((1u64 << 52) - 1));
    }
    wrap_eytz_hashes.push(u64::MAX);
    wrap_eytz_hashes.push(u64::MAX - 1);
    wrap_eytz_hashes.push(0);
    wrap_eytz_hashes.push(1);
    let mut wrap_out: Vec<Option<&usize>> = Vec::new();
    big_ring_eytz.get_by_hash_batch_into(&wrap_eytz_hashes, &mut wrap_out);
    for (idx, &h) in wrap_eytz_hashes.iter().enumerate() {
        assert_eq!(wrap_out[idx], big_ring_eytz.get_by_hash(h));
    }
    let mut deep_ring: ConsistentHashRing<usize> = ConsistentHashRing::new(1024);
    for i in 0..512usize {
        deep_ring.add_node(format!("deep-{i:03}"), i);
    }
    let deep_hashes: Vec<u64> = (0..32u64)
        .map(|i: u64| i.wrapping_mul(0x9e37_79b9_7f4a_7c15))
        .collect();
    let mut deep_out: Vec<Option<&usize>> = Vec::new();
    deep_ring.get_by_hash_batch_into(&deep_hashes, &mut deep_out);
    for (idx, &h) in deep_hashes.iter().enumerate() {
        assert_eq!(deep_out[idx], deep_ring.get_by_hash(h));
    }
    let bench_keys: Vec<String> = (0..1024usize)
        .map(|i: usize| format!("ketama-bench-key-payload-{i:04}"))
        .collect();
    let bench_slices: Vec<&[u8]> = bench_keys.iter().map(|s: &String| s.as_bytes()).collect();
    let mut bench_out: Vec<Option<&usize>> = Vec::with_capacity(bench_slices.len());
    let start_kb: Instant = Instant::now();
    let mut kb_acc: usize = 0;
    for _ in 0..64usize {
        big_ring_eytz.get_batch_into(black_box(&bench_slices), &mut bench_out);
        if let Some(&Some(&v)) = bench_out.first() {
            kb_acc = kb_acc.wrapping_add(v);
        }
    }
    let kb_ns: f64 = start_kb.elapsed().as_nanos() as f64 / (64 * bench_slices.len()) as f64;
    black_box(kb_acc);
    println!("[bench ketama-hash-ring] ring_262k_key_batch={kb_ns:.2}ns/op");
    let packed_eytz_nodes: Vec<(String, usize, usize)> = (0..500usize)
        .map(|i: usize| (format!("pe-{i:03}"), i, 1))
        .collect();
    let packed_eytz_ring: ConsistentHashRing<usize> =
        ConsistentHashRing::from_nodes(128, packed_eytz_nodes);
    let mut pe_hashes: Vec<u64> = Vec::with_capacity(128);
    for b in 0..64u64 {
        pe_hashes.push(b << 52);
        pe_hashes.push((b << 52) | ((1u64 << 52) - 1));
    }
    let mut pe_out: Vec<Option<&usize>> = Vec::new();
    packed_eytz_ring.get_by_hash_batch_into(&pe_hashes, &mut pe_out);
    for (idx, &h) in pe_hashes.iter().enumerate() {
        assert_eq!(pe_out[idx], packed_eytz_ring.get_by_hash(h));
    }
    let pe_keys: Vec<String> = (0..72usize)
        .map(|i: usize| format!("packed-eytz-key-payload-{i:04}"))
        .collect();
    let pe_slices: Vec<&[u8]> = pe_keys.iter().map(|s: &String| s.as_bytes()).collect();
    packed_eytz_ring.get_batch_into(&pe_slices, &mut pe_out);
    for (idx, &k) in pe_slices.iter().enumerate() {
        assert_eq!(pe_out[idx], packed_eytz_ring.get(k));
        let top3: Vec<&usize> = packed_eytz_ring.get_replicas(k, 3);
        assert_eq!(top3.len(), 3);
    }
    let unpacked_eytz_nodes: Vec<(String, usize, usize)> = (0..4_100usize)
        .map(|i: usize| (format!("ue-{i:04}"), i, 1))
        .collect();
    let unpacked_eytz_ring: ConsistentHashRing<usize> =
        ConsistentHashRing::from_nodes(15, unpacked_eytz_nodes);
    let mut ue_out: Vec<Option<&usize>> = Vec::new();
    unpacked_eytz_ring.get_by_hash_batch_into(&pe_hashes, &mut ue_out);
    for (idx, &h) in pe_hashes.iter().enumerate() {
        assert_eq!(ue_out[idx], unpacked_eytz_ring.get_by_hash(h));
    }
    unpacked_eytz_ring.get_batch_into(&pe_slices, &mut ue_out);
    for (idx, &k) in pe_slices.iter().enumerate() {
        assert_eq!(ue_out[idx], unpacked_eytz_ring.get(k));
        let top2: Vec<&usize> = unpacked_eytz_ring.get_replicas(k, 2);
        assert_eq!(top2.len(), 2);
    }
    let large_unpacked_nodes: Vec<(String, usize, usize)> = (0..4_100usize)
        .map(|i: usize| (format!("lu-{i:04}"), i, 1))
        .collect();
    let large_unpacked_ring: ConsistentHashRing<usize> =
        ConsistentHashRing::from_nodes(16, large_unpacked_nodes);
    let mut lu_out: Vec<Option<&usize>> = Vec::new();
    large_unpacked_ring.get_by_hash_batch_into(&pe_hashes, &mut lu_out);
    for (idx, &h) in pe_hashes.iter().enumerate() {
        assert_eq!(lu_out[idx], large_unpacked_ring.get_by_hash(h));
    }
    large_unpacked_ring.get_batch_into(&pe_slices, &mut lu_out);
    for (idx, &k) in pe_slices.iter().enumerate() {
        assert_eq!(lu_out[idx], large_unpacked_ring.get(k));
    }
    for &n in &[31usize, 33, 37, 45] {
        packed_eytz_ring.get_batch_into(&pe_slices[..n], &mut pe_out);
        for (idx, &k) in pe_slices[..n].iter().enumerate() {
            assert_eq!(pe_out[idx], packed_eytz_ring.get(k));
        }
    }
    let mut b_big: Option<u64> = None;
    let mut b_med: Option<u64> = None;
    let mut b_scan: u64 = 0;
    while b_scan < 4096 && (b_big.is_none() || b_med.is_none()) {
        let base: u64 = b_scan << 52;
        let step: u64 = 1u64 << 44;
        let mut prev: Option<&usize> = packed_eytz_ring.get_by_hash(base);
        let mut transitions: usize = 0;
        let mut s: u64 = 1;
        while s < 256 {
            let cur: Option<&usize> = packed_eytz_ring.get_by_hash(base + s * step);
            if cur != prev {
                transitions += 1;
                prev = cur;
            }
            s += 1;
        }
        if transitions >= 32 && b_big.is_none() {
            b_big = Some(b_scan);
        } else if (25..=29).contains(&transitions) && b_med.is_none() {
            b_med = Some(b_scan);
        }
        b_scan += 1;
    }
    if let (Some(big_b), Some(med_b)) = (b_big, b_med) {
        let mut eytz4_hashes: Vec<u64> = Vec::with_capacity(80);
        for i in 0..40u64 {
            let off: u64 = if i % 8 >= 4 {
                (1u64 << 52) - 1
            } else {
                (i * 0x0001_0000_0000_0000) & ((1u64 << 52) - 1)
            };
            eytz4_hashes.push((big_b << 52) | off);
        }
        for i in 0..40u64 {
            let off: u64 = if i % 8 >= 4 {
                (1u64 << 52) - 1
            } else {
                (i * 0x0001_0000_0000_0000) & ((1u64 << 52) - 1)
            };
            eytz4_hashes.push((med_b << 52) | off);
        }
        packed_eytz_ring.get_by_hash_batch_into(&eytz4_hashes, &mut pe_out);
        for (idx, &h) in eytz4_hashes.iter().enumerate() {
            assert_eq!(pe_out[idx], packed_eytz_ring.get_by_hash(h));
        }
        packed_eytz_ring.get_by_hash_batch_into(&eytz4_hashes[..36], &mut pe_out);
        for (idx, &h) in eytz4_hashes[..36].iter().enumerate() {
            assert_eq!(pe_out[idx], packed_eytz_ring.get_by_hash(h));
        }
        let mut wrap_key_found: bool = false;
        let mut k_probe: usize = 0;
        while k_probe < 500_000 && !wrap_key_found {
            let cand: String = format!("w{k_probe}");
            let ch: u64 = KetamaHasher::hash_bytes(cand.as_bytes());
            if (ch >> 52) == big_b && (ch & ((1u64 << 52) - 1)) >= ((1u64 << 52) - (1u64 << 47)) {
                let reps: Vec<&usize> = packed_eytz_ring.get_replicas(cand.as_bytes(), 3);
                assert_eq!(reps.len(), 3);
                wrap_key_found = true;
            }
            k_probe += 1;
        }
        assert!(wrap_key_found);
    }
    let mut u_big: Option<u64> = None;
    let mut u_scan: u64 = 0;
    while u_scan < 4096 && u_big.is_none() {
        let base: u64 = u_scan << 52;
        let step: u64 = 1u64 << 44;
        let mut prev: Option<&usize> = unpacked_eytz_ring.get_by_hash(base);
        let mut transitions: usize = 0;
        let mut s: u64 = 1;
        while s < 256 {
            let cur: Option<&usize> = unpacked_eytz_ring.get_by_hash(base + s * step);
            if cur != prev {
                transitions += 1;
                prev = cur;
            }
            s += 1;
        }
        if transitions >= 26 {
            u_big = Some(u_scan);
        }
        u_scan += 1;
    }
    if let Some(ub) = u_big {
        let wrap_h: u64 = (ub << 52) | ((1u64 << 52) - 1);
        let u_batch: Vec<u64> = vec![wrap_h; 40];
        unpacked_eytz_ring.get_by_hash_batch_into(&u_batch, &mut ue_out);
        for (idx, &h) in u_batch.iter().enumerate() {
            assert_eq!(ue_out[idx], unpacked_eytz_ring.get_by_hash(h));
        }
    }
    let mut b4095_nodes: Vec<(String, usize, usize)> = Vec::with_capacity(4_130);
    for i in 0..4_100usize {
        b4095_nodes.push((format!("u4095-{i}"), i, 1));
    }
    let mut found_last: usize = 0;
    let mut probe_last: usize = 0;
    while found_last < 28 && probe_last < 400_000 {
        let id: String = format!("lastb-{probe_last}");
        if (KetamaHasher::hash_bytes_seeded(id.as_bytes(), 1) >> 52) == 4095 {
            b4095_nodes.push((id, 4_100 + found_last, 1));
            found_last += 1;
        }
        probe_last += 1;
    }
    assert_eq!(found_last, 28);
    let last_bucket_ring: ConsistentHashRing<usize> =
        ConsistentHashRing::from_nodes(1, b4095_nodes);
    let last_wrap_batch: Vec<u64> = vec![u64::MAX; 40];
    let mut last_out: Vec<Option<&usize>> = Vec::new();
    last_bucket_ring.get_by_hash_batch_into(&last_wrap_batch, &mut last_out);
    for (idx, &h) in last_wrap_batch.iter().enumerate() {
        assert_eq!(last_out[idx], last_bucket_ring.get_by_hash(h));
    }
    let first_ring_node: Option<&usize> = last_bucket_ring.get_by_hash(0);
    let mut last_key_found: bool = false;
    let mut lk: usize = 0;
    while lk < 2_000_000 && !last_key_found {
        let cand: String = format!("zlast-{lk}");
        let ch: u64 = KetamaHasher::hash_bytes(cand.as_bytes());
        if (ch >> 52) == 4095 && last_bucket_ring.get_by_hash(ch) == first_ring_node {
            let reps: Vec<&usize> = last_bucket_ring.get_replicas(cand.as_bytes(), 3);
            assert_eq!(reps.len(), 3);
            last_key_found = true;
        }
        lk += 1;
    }
    assert!(last_key_found);
    let mixed_mag: MaglevHash<usize> = MaglevHash::with_table_size(
        (0..16usize)
            .map(|i: usize| (format!("mm-{i:02}"), i))
            .collect(),
        1009,
    );
    let mixed_mag_keys: [&[u8]; 8] = [
        b"uniform-key-len-22-000",
        b"uniform-key-len-22-001",
        b"uniform-key-len-22-002",
        b"short",
        b"uniform-key-len-22-004",
        b"uniform-key-len-22-005",
        b"uniform-key-len-22-006",
        b"uniform-key-len-22-007",
    ];
    let mixed_mag_res: Vec<Option<&usize>> = mixed_mag.get_batch(&mixed_mag_keys);
    for (idx, &k) in mixed_mag_keys.iter().enumerate() {
        assert_eq!(mixed_mag_res[idx], mixed_mag.get(k));
    }
    let mixed_mag_keys_9: [&[u8]; 9] = [
        b"uniform-key-len-22-000",
        b"uniform-key-len-22-001",
        b"uniform-key-len-22-002",
        b"uniform-key-len-22-003",
        b"uniform-key-len-22-004",
        b"short",
        b"uniform-key-len-22-006",
        b"uniform-key-len-22-007",
        b"uniform-key-len-22-008",
    ];
    let mixed_mag_res_9: Vec<Option<&usize>> = mixed_mag.get_batch(&mixed_mag_keys_9);
    for (idx, &k) in mixed_mag_keys_9.iter().enumerate() {
        assert_eq!(mixed_mag_res_9[idx], mixed_mag.get(k));
    }
}

#[test]
fn test_flat_batch_apis_ring_and_maglev_parity_and_edges() {
    let empty_ring: ConsistentHashRing<usize> = ConsistentHashRing::new(16);
    let empty_mag: MaglevHash<usize> = MaglevHash::new(Vec::new());
    assert!(empty_ring.get_nodes_flat_batch(b"", &[]).is_empty());
    assert!(empty_ring.get_nodes_flat_batch(b"abc", &[0]).is_empty());
    assert_eq!(
        empty_ring.get_nodes_flat_batch(b"ab", &[0, 1, 2]),
        vec![None, None]
    );
    assert!(empty_mag.get_nodes_flat_batch(b"", &[]).is_empty());
    assert!(empty_mag.get_nodes_flat_batch(b"abc", &[0]).is_empty());
    assert_eq!(
        empty_mag.get_nodes_flat_batch(b"ab", &[0, 1, 2]),
        vec![None, None]
    );
    let nodes_u8: Vec<(String, usize)> = (0..16usize)
        .map(|i: usize| (format!("u8-{i:02}"), i))
        .collect();
    let nodes_u16: Vec<(String, usize)> = (0..260usize)
        .map(|i: usize| (format!("u16-{i:03}"), i))
        .collect();
    let nodes_u32: Vec<(String, usize)> = (0..65_600usize)
        .map(|i: usize| (format!("u32-{i:05}"), i))
        .collect();
    let mag_u8_dir: MaglevHash<usize> = MaglevHash::with_table_size(nodes_u8.clone(), 4_099);
    let mag_u8_big: MaglevHash<usize> = MaglevHash::with_table_size(nodes_u8.clone(), 262_147);
    let mag_u16: MaglevHash<usize> = MaglevHash::with_table_size(nodes_u16, 4_099);
    let mag_u32: MaglevHash<usize> = MaglevHash::with_table_size(nodes_u32, 65_609);
    let mut ring: ConsistentHashRing<usize> = ConsistentHashRing::new(64);
    for (id, v) in nodes_u8 {
        ring.add_node(id, v);
    }
    let mut uniform_data: Vec<u8> = b"PRE!".to_vec();
    let mut uniform_offs: Vec<u32> = vec![4];
    let mut uniform_keys: Vec<Vec<u8>> = Vec::new();
    for i in 0..45usize {
        let k: Vec<u8> = format!("ketama-flat-24-key-{i:05}").into_bytes();
        uniform_data.extend_from_slice(&k);
        uniform_offs.push(uniform_data.len() as u32);
        uniform_keys.push(k);
    }
    for &n in &[1usize, 3, 7, 8, 15, 16, 17, 21, 45] {
        let offs_sub: &[u32] = &uniform_offs[..=n];
        let r_res: Vec<Option<&usize>> = ring.get_nodes_flat_batch(&uniform_data, offs_sub);
        let d_res: Vec<Option<&usize>> = mag_u8_dir.get_nodes_flat_batch(&uniform_data, offs_sub);
        let b_res: Vec<Option<&usize>> = mag_u8_big.get_nodes_flat_batch(&uniform_data, offs_sub);
        for (idx, k) in uniform_keys[..n].iter().enumerate() {
            assert_eq!(r_res[idx], ring.get(k));
            assert_eq!(d_res[idx], mag_u8_dir.get(k));
            assert_eq!(b_res[idx], mag_u8_big.get(k));
        }
    }
    let u16_res: Vec<Option<&usize>> =
        mag_u16.get_nodes_flat_batch(&uniform_data, &uniform_offs[..=21]);
    let u32_res: Vec<Option<&usize>> =
        mag_u32.get_nodes_flat_batch(&uniform_data, &uniform_offs[..=17]);
    for (idx, k) in uniform_keys[..21].iter().enumerate() {
        assert_eq!(u16_res[idx], mag_u16.get(k));
    }
    for (idx, k) in uniform_keys[..17].iter().enumerate() {
        assert_eq!(u32_res[idx], mag_u32.get(k));
    }
    let mut short_data: Vec<u8> = Vec::new();
    let mut short_offs: Vec<u32> = vec![0];
    let mut short_keys: Vec<Vec<u8>> = Vec::new();
    for i in 0..12usize {
        let k: Vec<u8> = format!("k8-{i:05}").into_bytes();
        short_data.extend_from_slice(&k);
        short_offs.push(short_data.len() as u32);
        short_keys.push(k);
    }
    let d_short: Vec<Option<&usize>> = mag_u8_dir.get_nodes_flat_batch(&short_data, &short_offs);
    for (idx, k) in short_keys.iter().enumerate() {
        assert_eq!(d_short[idx], mag_u8_dir.get(k));
    }
    let mut var_data: Vec<u8> = Vec::new();
    let mut var_offs: Vec<u32> = vec![0];
    let mut var_keys: Vec<Vec<u8>> = Vec::new();
    for i in 0..43usize {
        let k: Vec<u8> = match i % 4 {
            0 => format!("s{i}").into_bytes(),
            1 => format!("med-var-key-{i:04}").into_bytes(),
            2 => format!("very-long-ketama-flat-batch-key-exceeding-32b-{i:04}").into_bytes(),
            _ => Vec::new(),
        };
        var_data.extend_from_slice(&k);
        var_offs.push(var_data.len() as u32);
        var_keys.push(k);
    }
    let r_var: Vec<Option<&usize>> = ring.get_nodes_flat_batch(&var_data, &var_offs);
    let d_var: Vec<Option<&usize>> = mag_u8_dir.get_nodes_flat_batch(&var_data, &var_offs);
    let b_var: Vec<Option<&usize>> = mag_u8_big.get_nodes_flat_batch(&var_data, &var_offs);
    for (idx, k) in var_keys.iter().enumerate() {
        assert_eq!(r_var[idx], ring.get(k));
        assert_eq!(d_var[idx], mag_u8_dir.get(k));
        assert_eq!(b_var[idx], mag_u8_big.get(k));
    }
}

#[test]
#[should_panic(expected = "non-decreasing")]
fn test_flat_batch_rejects_non_monotonic_offsets() {
    let ring: ConsistentHashRing<usize> = ConsistentHashRing::new(4);
    let _: Vec<Option<&usize>> = ring.get_nodes_flat_batch(b"abcd", &[0, 3, 1]);
}

#[test]
#[should_panic(expected = "exceeds backing data length")]
fn test_flat_batch_rejects_out_of_bounds_offsets() {
    let ring: ConsistentHashRing<usize> = ConsistentHashRing::new(4);
    let _: Vec<Option<&usize>> = ring.get_nodes_flat_batch(b"abcd", &[0, 2, 9]);
}

#[test]
#[should_panic(expected = "non-decreasing")]
fn test_flat_batch_large_non_monotonic_overflow_span_panics() {
    let ring: ConsistentHashRing<usize> = ConsistentHashRing::new(4);
    let mut offs: Vec<u32> = vec![10, 0];
    offs.resize(20, 0);
    let _: Vec<Option<&usize>> = ring.get_nodes_flat_batch(b"0123456789abcdef", &offs);
}

#[test]
fn test_round48_maglev_u8_256_and_uniform_aes_mismatch_coverage() {
    for node_count in [255usize, 256usize] {
        let nodes: Vec<(String, usize)> = (0..node_count)
            .map(|i: usize| (format!("n-{i:03}"), i))
            .collect();
        let mag: MaglevHash<usize> = MaglevHash::with_table_size(nodes, 1_009);
        assert_eq!(mag.len(), node_count);
        for i in 0..32usize {
            let k: String = format!("maglev-u8-256-key-{i:04}");
            let got: Option<&usize> = mag.get(k.as_bytes());
            assert!(got.is_some());
            assert!(*got.unwrap() < node_count);
        }
    }
    let nodes16: Vec<(String, usize)> = (0..16usize)
        .map(|i: usize| (format!("m-{i:02}"), i))
        .collect();
    let mag16: MaglevHash<usize> = MaglevHash::with_table_size(nodes16, 4_099);
    let mut keys_early_mismatch: Vec<Vec<u8>> = (0..20usize)
        .map(|i: usize| format!("uniform-len20-k-{i:04}").into_bytes())
        .collect();
    keys_early_mismatch[3] = b"short".to_vec();
    let early_res: Vec<Option<&usize>> = mag16.get_batch(&keys_early_mismatch);
    for (idx, k) in keys_early_mismatch.iter().enumerate() {
        assert_eq!(early_res[idx], mag16.get(k));
    }
    let mut keys_loop_mismatch: Vec<Vec<u8>> = (0..20usize)
        .map(|i: usize| format!("uniform-len20-k-{i:04}").into_bytes())
        .collect();
    keys_loop_mismatch[10] = b"short".to_vec();
    let loop_res: Vec<Option<&usize>> = mag16.get_batch(&keys_loop_mismatch);
    for (idx, k) in keys_loop_mismatch.iter().enumerate() {
        assert_eq!(loop_res[idx], mag16.get(k));
    }
}

#[test]
fn test_round53_radix_inline_packed32_collisions_and_maglev_stride36() {
    let nodes: Vec<(String, usize)> = (0..16usize)
        .map(|i: usize| (format!("m36-{i:02}"), i))
        .collect();
    let mag: MaglevHash<usize> = MaglevHash::with_table_size(nodes, 4_099);
    let mut flat36: Vec<u8> = Vec::with_capacity(20 * 36);
    let mut offs36: Vec<u32> = vec![0];
    for i in 0..20usize {
        let s: String = format!("maglev-uniform-stride36-key-idx-{i:04}");
        assert_eq!(s.len(), 36);
        flat36.extend_from_slice(s.as_bytes());
        offs36.push(flat36.len() as u32);
    }
    let mag_res: Vec<Option<&usize>> = mag.get_nodes_flat_batch(&flat36, &offs36);
    for i in 0..20usize {
        let s: usize = offs36[i] as usize;
        let e: usize = offs36[i + 1] as usize;
        assert_eq!(mag_res[i], mag.get(&flat36[s..e]));
    }
    let mut ring: ConsistentHashRing<usize> = ConsistentHashRing::new(100);
    for i in 0..40usize {
        ring.add_node(format!("r53-node-{i:02}"), i);
    }
    let mut exact_hashes: Vec<u64> = Vec::with_capacity(400);
    for i in 0..40usize {
        let name: String = format!("r53-node-{i:02}");
        for v in 1..=5u64 {
            let h: u64 = KetamaHasher::hash_bytes_seeded(name.as_bytes(), v);
            exact_hashes.push(h);
            exact_hashes.push(h.wrapping_add(1));
        }
    }
    let batch_res: Vec<Option<&usize>> = ring.get_by_hash_batch(&exact_hashes);
    for (idx, &h) in exact_hashes.iter().enumerate() {
        assert_eq!(batch_res[idx], ring.get_by_hash(h));
    }
}

#[test]
fn test_round58_large_eytzinger_clears_radix_inline_coverage() {
    let mut ring: ConsistentHashRing<usize> = ConsistentHashRing::new(190_000);
    ring.add_node("dense-r58", 42);
    let keys: [[u8; 4]; 16] = core::array::from_fn(|i: usize| (i as u32).to_le_bytes());
    let key_refs: Vec<&[u8]> = keys.iter().map(|k: &[u8; 4]| k.as_slice()).collect();
    let batch: Vec<Option<&usize>> = ring.get_batch(&key_refs);
    for (idx, &k) in key_refs.iter().enumerate() {
        assert_eq!(batch[idx], Some(&42));
        assert_eq!(ring.get(k), Some(&42));
    }
}

#[test]
fn test_round64_inline_keys_late_length_mismatch_coverage() {
    let mut ring: ConsistentHashRing<usize> = ConsistentHashRing::new(128);
    for i in 0..16usize {
        ring.add_node(format!("r64-node-{i:02}"), i);
    }
    let mut keys: Vec<Vec<u8>> = (0..44usize)
        .map(|i: usize| format!("r64-uniform-len24-k-{i:04}").into_bytes())
        .collect();
    keys[37] = b"short".to_vec();
    let res: Vec<Option<&usize>> = ring.get_batch(&keys);
    assert_eq!(res.len(), keys.len());
    for (idx, k) in keys.iter().enumerate() {
        assert_eq!(res[idx], ring.get(k));
    }
    let short_flat: Vec<Option<&usize>> =
        ring.get_nodes_flat_batch(b"abcd1234efgh5678", &[0, 8, 16]);
    assert_eq!(short_flat[0], ring.get(b"abcd1234"));
    assert_eq!(short_flat[1], ring.get(b"efgh5678"));
    let no_inline_nodes: Vec<(String, usize, usize)> = (0..4_100usize)
        .map(|i: usize| (format!("u-flat-{i:04}"), i, 1))
        .collect();
    let no_inline_ring: ConsistentHashRing<usize> =
        ConsistentHashRing::from_nodes(1, no_inline_nodes);
    let flat_data: Vec<u8> = b"r64-uniform-len24-k-0000r64-uniform-len24-k-0001".to_vec();
    let flat_res: Vec<Option<&usize>> =
        no_inline_ring.get_nodes_flat_batch(&flat_data, &[0, 24, 48]);
    assert_eq!(flat_res[0], no_inline_ring.get(&flat_data[..24]));
    assert_eq!(flat_res[1], no_inline_ring.get(&flat_data[24..]));
}

#[test]
fn test_round78_rebuild_radix_and_replicas_coverage() {
    let mut nodes: Vec<(String, usize, usize)> = Vec::with_capacity(230);
    nodes.push((String::new(), 0, 1));
    nodes.push(("ab".to_string(), 1, 1));
    nodes.push(("abcde".to_string(), 2, 1));
    nodes.push(("short-node-12".to_string(), 3, 1));
    nodes.push(("medium-aes-node-20ch".to_string(), 4, 1));
    nodes.push((
        "very-long-node-identifier-exceeding-32-bytes".to_string(),
        5,
        1,
    ));
    for i in 6..230usize {
        nodes.push((format!("backend-aes-node-{i:04}"), i, 1));
    }
    let big_ring: ConsistentHashRing<usize> = ConsistentHashRing::from_nodes(5, nodes);
    assert_eq!(big_ring.virtual_len(), 230 * 5);
    let hit: Option<&usize> = big_ring.get(b"probe-key-1");
    assert!(hit.is_some());
    let small_nodes: Vec<(String, usize, usize)> = (0..5usize)
        .map(|i: usize| (format!("n-{i}"), i, 1))
        .collect();
    let small_ring: ConsistentHashRing<usize> = ConsistentHashRing::from_nodes(3, small_nodes);
    let mut out: Vec<&usize> = Vec::new();
    for k in 0..64u32 {
        let kb: [u8; 4] = k.to_le_bytes();
        small_ring.get_replicas_into(&kb, 1, &mut out);
        assert_eq!(out.len(), 1);
        small_ring.get_replicas_into(&kb, 2, &mut out);
        assert_eq!(out.len(), 2);
        assert_ne!(out[0], out[1]);
        small_ring.get_replicas_into(&kb, 3, &mut out);
        assert_eq!(out.len(), 3);
        small_ring.get_replicas_into(&kb, 4, &mut out);
        assert_eq!(out.len(), 4);
    }
}

#[test]
fn test_round92_add_node_vnode_lengths_and_maglev_endgame_coverage() {
    let mut ring: ConsistentHashRing<usize> = ConsistentHashRing::new(5);
    ring.add_node("", 0);
    ring.add_node("ab", 1);
    ring.add_node("abcde", 2);
    ring.add_node("short-node-12", 3);
    ring.add_node("medium-aes-node-20ch", 4);
    ring.add_node("very-long-node-identifier-exceeding-32-bytes", 5);
    assert_eq!(ring.len(), 6);
    assert_eq!(ring.virtual_len(), 30);
    let mut rebuild_ring: ConsistentHashRing<usize> = ConsistentHashRing::from_nodes(
        5,
        [
            ("", 0, 1),
            ("ab", 1, 1),
            ("abcde", 2, 1),
            ("short-node-12", 3, 1),
            ("medium-aes-node-20ch", 4, 1),
            ("very-long-node-identifier-exceeding-32-bytes", 5, 1),
        ],
    );
    for k in 0..64u32 {
        let kb: [u8; 4] = k.to_le_bytes();
        assert_eq!(ring.get(&kb), rebuild_ring.get(&kb));
    }
    rebuild_ring.add_node("extra-node", 6);
    assert_eq!(rebuild_ring.len(), 7);
    let mut bucket0_nodes: Vec<(String, usize, usize)> = Vec::with_capacity(26);
    let mut cand: usize = 0;
    while bucket0_nodes.len() < 26 {
        let id: String = format!("b0-{cand}");
        if (KetamaHasher::hash_bytes_seeded(id.as_bytes(), 1) >> 52) == 0 {
            let idx: usize = bucket0_nodes.len();
            bucket0_nodes.push((id, idx, 1));
        }
        cand += 1;
    }
    let dense_ring: ConsistentHashRing<usize> = ConsistentHashRing::from_nodes(1, bucket0_nodes);
    assert_eq!(dense_ring.virtual_len(), 26);
    assert!(dense_ring.get_by_hash(0).is_some());
    assert!(dense_ring.get_by_hash(1u64 << 52).is_some());
    assert!(dense_ring.get_by_hash(u64::MAX).is_some());
}

#[test]
fn test_round94_remove_node_simd_compact_and_packed32_coverage() {
    let mut ring: ConsistentHashRing<usize> = ConsistentHashRing::from_nodes(
        13,
        (0..15usize).map(|i: usize| (format!("r94-node-{i:02}"), i, 1)),
    );
    assert_eq!(ring.virtual_len(), 15 * 13);
    assert_eq!(ring.remove_node("r94-node-07"), Some(7));
    assert_eq!(ring.virtual_len(), 14 * 13);
    assert_eq!(ring.remove_node("r94-node-13"), Some(13));
    assert_eq!(ring.virtual_len(), 13 * 13);
    assert_eq!(ring.remove_node("r94-node-00"), Some(0));
    assert_eq!(ring.virtual_len(), 12 * 13);
    let expected: ConsistentHashRing<usize> = ConsistentHashRing::from_nodes(
        13,
        (0..15usize)
            .filter(|&i: &usize| i != 7 && i != 13 && i != 0)
            .map(|i: usize| (format!("r94-node-{i:02}"), i, 1)),
    );
    for k in 0..256u32 {
        let kb: [u8; 4] = k.to_le_bytes();
        assert_eq!(ring.get(&kb), expected.get(&kb));
    }
    let mut tail_ring: ConsistentHashRing<usize> =
        ConsistentHashRing::from_nodes(3, [("a", 0usize, 1), ("b", 1usize, 1), ("c", 2usize, 1)]);
    assert_eq!(tail_ring.remove_node("b"), Some(1));
    assert_eq!(tail_ring.virtual_len(), 6);
    assert_eq!(tail_ring.remove_node("c"), Some(2));
    assert_eq!(tail_ring.virtual_len(), 3);
    assert_eq!(tail_ring.remove_node("a"), Some(0));
    assert!(tail_ring.is_empty());
    let mut big_ring: ConsistentHashRing<usize> = ConsistentHashRing::from_nodes(
        100,
        (0..12usize).map(|i: usize| (format!("big-r94-{i:02}"), i, 1)),
    );
    assert_eq!(big_ring.virtual_len(), 1200);
    assert_eq!(big_ring.remove_node("big-r94-05"), Some(5));
    assert_eq!(big_ring.virtual_len(), 1100);
}

#[test]
fn test_round97_flat_batch_wyhash_and_maglev_large_aes_parity() {
    let nodes64: Vec<(String, usize, usize)> = (0..64usize)
        .map(|i: usize| (format!("r97-node-{i:03}"), i, 1))
        .collect();
    let ring: ConsistentHashRing<usize> = ConsistentHashRing::from_nodes(160, nodes64);
    let m_small_nodes: Vec<(String, usize)> = (0..64usize)
        .map(|i: usize| (format!("r97-m-{i:03}"), i))
        .collect();
    let maglev_small: MaglevHash<usize> = MaglevHash::new(m_small_nodes);
    let m_large_nodes: Vec<(String, usize)> = (0..260usize)
        .map(|i: usize| (format!("r97-lg-{i:04}"), i))
        .collect();
    let maglev_large: MaglevHash<usize> = MaglevHash::with_table_size(m_large_nodes, 262_147);
    let mut out: Vec<Option<&usize>> = Vec::new();
    for stride in [4usize, 8usize, 16usize, 20usize, 24usize, 32usize, 40usize] {
        for count in [3usize, 18usize, 70usize] {
            let mut data: Vec<u8> = Vec::with_capacity(count * stride);
            let mut offs: Vec<u32> = Vec::with_capacity(count + 1);
            offs.push(0);
            for i in 0..count {
                for b in 0..stride {
                    data.push(((i * 31 + b * 17 + stride) & 0xFF) as u8);
                }
                offs.push(data.len() as u32);
            }
            ring.get_nodes_flat_batch_into(&data, &offs, &mut out);
            assert_eq!(out.len(), count);
            for i in 0..count {
                let k: &[u8] = &data[offs[i] as usize..offs[i + 1] as usize];
                assert_eq!(out[i], ring.get(k));
            }
            maglev_small.get_nodes_flat_batch_into(&data, &offs, &mut out);
            assert_eq!(out.len(), count);
            for i in 0..count {
                let k: &[u8] = &data[offs[i] as usize..offs[i + 1] as usize];
                assert_eq!(out[i], maglev_small.get(k));
            }
            maglev_large.get_nodes_flat_batch_into(&data, &offs, &mut out);
            assert_eq!(out.len(), count);
            for i in 0..count {
                let k: &[u8] = &data[offs[i] as usize..offs[i + 1] as usize];
                assert_eq!(out[i], maglev_large.get(k));
            }
        }
    }
    let mut var_data: Vec<u8> = Vec::new();
    let mut var_offs: Vec<u32> = vec![0];
    for i in 0..42usize {
        let len: usize = 6 + (i % 27);
        for b in 0..len {
            var_data.push(((i * 11 + b * 7) & 0xFF) as u8);
        }
        var_offs.push(var_data.len() as u32);
    }
    ring.get_nodes_flat_batch_into(&var_data, &var_offs, &mut out);
    for i in 0..42usize {
        let k: &[u8] = &var_data[var_offs[i] as usize..var_offs[i + 1] as usize];
        assert_eq!(out[i], ring.get(k));
    }
    maglev_large.get_nodes_flat_batch_into(&var_data, &var_offs, &mut out);
    for i in 0..42usize {
        let k: &[u8] = &var_data[var_offs[i] as usize..var_offs[i + 1] as usize];
        assert_eq!(out[i], maglev_large.get(k));
    }
}

#[test]
fn test_round100_ketama_long_fqdn_vnode_hash_and_bitset_replicas() {
    let fqdn_nodes: Vec<(String, String, usize)> = (0..6usize)
        .map(|i: usize| {
            let id: String =
                format!("cache-shard-{i:02}.us-east-1a.prod-cluster.internal.example.com:11211");
            (id.clone(), id, 1)
        })
        .collect();
    let mut ring_fqdn: ConsistentHashRing<String> = ConsistentHashRing::from_nodes(13, fqdn_nodes);
    let extra_id: String =
        "cache-shard-extra-long-identifier-with-more-than-sixty-four-bytes-0123456789.internal:11211"
            .to_string();
    ring_fqdn.add_node(extra_id.clone(), extra_id);
    assert_eq!(ring_fqdn.len(), 7);
    assert!(ring_fqdn.get(b"user:session:42").is_some());

    let nodes_300: Vec<(String, String, usize)> = (0..300usize)
        .map(|i: usize| {
            let id: String = format!("shard-node-{i:04}.svc.local");
            (id.clone(), id, 1)
        })
        .collect();
    let ring_300: ConsistentHashRing<String> = ConsistentHashRing::from_nodes(4, nodes_300);
    let mut reps: Vec<&String> = Vec::new();
    for key_idx in 0..32usize {
        let key: String = format!("replica-key-{key_idx:04}");
        ring_300.get_replicas_into(key.as_bytes(), 24, &mut reps);
        assert_eq!(reps.len(), 24);
        let uniq: HashSet<&String> = reps.iter().copied().collect();
        assert_eq!(uniq.len(), 24);
    }

    let nodes_4200: Vec<(String, String, usize)> = (0..4200usize)
        .map(|i: usize| {
            let id: String = format!("n{i:04}");
            (id.clone(), id, 1)
        })
        .collect();
    let ring_4200: ConsistentHashRing<String> = ConsistentHashRing::from_nodes(2, nodes_4200);
    for key_idx in 0..16usize {
        let key: String = format!("huge-ring-key-{key_idx:04}");
        ring_4200.get_replicas_into(key.as_bytes(), 24, &mut reps);
        assert_eq!(reps.len(), 24);
        let uniq: HashSet<&String> = reps.iter().copied().collect();
        assert_eq!(uniq.len(), 24);
    }
}

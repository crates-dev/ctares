use super::*;

#[test]
fn test_blocked_bloom_filter_accuracy_and_union() {
    let mut bf1: BlockedBloomFilter = BlockedBloomFilter::with_rate(1000, 0.01);
    let mut bf2: BlockedBloomFilter =
        BlockedBloomFilter::with_blocks(bf1.bit_len() / BLOCK_BITS, bf1.hash_count());
    for i in 0..500u32 {
        let key: String = format!("item-{i}");
        bf1.insert(key.as_bytes());
    }
    for i in 500..1000u32 {
        let key: String = format!("item-{i}");
        bf2.insert(key.as_bytes());
    }
    assert!(bf1.union_with(&bf2));
    for i in 0..1000u32 {
        let key: String = format!("item-{i}");
        assert!(bf1.contains(key.as_bytes()));
    }
    let mut false_positives: usize = 0;
    for i in 1000..2000u32 {
        let key: String = format!("miss-{i}");
        if bf1.contains(key.as_bytes()) {
            false_positives += 1;
        }
    }
    assert!(false_positives < 50);
    let est: f64 = bf1.estimated_count();
    assert!(est > 700.0 && est < 1300.0);
    bf1.clear();
    assert_eq!(bf1.count_ones(), 0);
}

#[test]
fn test_counting_bloom_insert_and_remove() {
    let mut cbf: CountingBloomFilter = CountingBloomFilter::with_rate(200, 0.01);
    cbf.insert(b"alpha");
    cbf.insert(b"alpha");
    cbf.insert(b"beta");
    assert!(cbf.contains(b"alpha"));
    assert!(cbf.contains(b"beta"));
    assert!(cbf.remove(b"alpha"));
    assert!(cbf.contains(b"alpha"));
    assert!(cbf.remove(b"alpha"));
    assert!(!cbf.contains(b"alpha"));
    assert!(cbf.contains(b"beta"));
    assert!(cbf.remove(b"beta"));
    assert!(!cbf.contains(b"beta"));
    assert!(!cbf.remove(b"beta"));
}

#[test]
fn test_hyperloglog_cardinality_and_merge() {
    let mut h1: HyperLogLog = HyperLogLog::new(12);
    let mut h2: HyperLogLog = HyperLogLog::new(12);
    for i in 0..5_000u32 {
        let s: String = format!("user-{i}");
        h1.insert(s.as_bytes());
    }
    for i in 2_500..7_500u32 {
        let s: String = format!("user-{i}");
        h2.insert(s.as_bytes());
    }
    assert!(h1.merge(&h2));
    let est: f64 = h1.estimate();
    assert!(est > 6_800.0 && est < 8_200.0);
}

#[test]
fn test_hash_lengths_and_key_pair() {
    let mut bf: BlockedBloomFilter = BlockedBloomFilter::with_blocks(2, 4);
    let samples: [&[u8]; 10] = [
        b"",
        b"a",
        b"ab",
        b"abc",
        b"abcd",
        b"12345678",
        b"1234567890123456",
        b"12345678901234567",
        b"12345678901234567890123456789012",
        b"12345678901234567890123456789012345678901234567890123456789012345",
    ];
    for sample in samples {
        let inserted: bool = bf.insert(sample);
        assert!(inserted);
        assert!(bf.contains(sample));
    }
    let pair_a: (u64, u64) = BloomHasher::hash_key_pair(&"hello");
    let pair_b: (u64, u64) = BloomHasher::hash_key_pair(&"hello");
    let pair_c: (u64, u64) = BloomHasher::hash_key_pair(&42u64);
    assert_eq!(pair_a, pair_b);
    assert_ne!(pair_a, pair_c);
}

#[test]
fn test_blocked_bloom_edge_cases() {
    let empty: BlockedBloomFilter = BlockedBloomFilter::with_blocks(1, 4);
    assert_eq!(empty.estimated_count(), 0.0);
    let mut full: BlockedBloomFilter = BlockedBloomFilter::with_blocks(1, 16);
    let mut idx: u32 = 0;
    while full.count_ones() < BLOCK_BITS {
        let key: String = format!("sat-{idx}");
        let _: bool = full.insert(key.as_bytes());
        idx += 1;
    }
    assert_eq!(full.estimated_count(), BLOCK_BITS as f64);
    let mut target: BlockedBloomFilter = BlockedBloomFilter::with_blocks(1, 4);
    let diff_blocks: BlockedBloomFilter = BlockedBloomFilter::with_blocks(2, 4);
    let diff_hashes: BlockedBloomFilter = BlockedBloomFilter::with_blocks(1, 5);
    assert!(!target.union_with(&diff_blocks));
    assert!(!target.union_with(&diff_hashes));
}

#[test]
fn test_counting_bloom_edge_cases() {
    let mut non_pow2: CountingBloomFilter = CountingBloomFilter::with_slots(100, 3);
    assert_eq!(non_pow2.slot_len(), 100);
    assert_eq!(non_pow2.hash_count(), 3);
    assert!(!non_pow2.contains(b"missing"));
    assert!(!non_pow2.remove(b"missing"));
    non_pow2.insert(b"present");
    assert!(non_pow2.contains(b"present"));
    assert!(non_pow2.remove(b"present"));
    assert!(!non_pow2.contains(b"present"));
    non_pow2.insert(b"reset");
    non_pow2.clear();
    assert!(!non_pow2.contains(b"reset"));
    let mut sat: CountingBloomFilter = CountingBloomFilter::with_slots(64, 3);
    assert!(!sat.contains(b"absent"));
    for _ in 0..16u8 {
        sat.insert(b"hot");
    }
    assert!(sat.remove(b"hot"));
    assert!(sat.contains(b"hot"));
    let unaligned_large: CountingBloomFilter = CountingBloomFilter::with_slots(130, 3);
    assert_eq!(unaligned_large.slot_len(), 130);
    let mut base: CountingBloomFilter = CountingBloomFilter::with_slots(2, 3);
    base.insert(&[0u8]);
    for probe in 1u8..16u8 {
        let mut copy: CountingBloomFilter = base.clone();
        assert!(copy.remove(&[probe]));
    }
    let mut wide_cbf: CountingBloomFilter = CountingBloomFilter::with_slots(128, 12);
    assert!(!wide_cbf.contains(b"wide"));
    assert!(!wide_cbf.remove(b"wide"));
    wide_cbf.insert(b"wide");
    assert!(wide_cbf.contains(b"wide"));
    assert!(wide_cbf.remove(b"wide"));
    assert!(!wide_cbf.contains(b"wide"));
    for _ in 0..16u8 {
        wide_cbf.insert(b"wide-sat");
    }
    assert!(wide_cbf.remove(b"wide-sat"));
    assert!(wide_cbf.contains(b"wide-sat"));
    let mut narrow_cbf: CountingBloomFilter = CountingBloomFilter::with_slots(128, 4);
    for _ in 0..16u8 {
        narrow_cbf.insert(b"narrow-sat");
    }
    assert!(narrow_cbf.remove(b"narrow-sat"));
    assert!(narrow_cbf.contains(b"narrow-sat"));
    let mut wide_bf: BlockedBloomFilter = BlockedBloomFilter::with_blocks(1, 16);
    assert!(!wide_bf.contains(b"wide-bf"));
    assert!(wide_bf.insert(b"wide-bf"));
    assert!(wide_bf.contains(b"wide-bf"));
    let nan_bf: BlockedBloomFilter = BlockedBloomFilter::with_rate(64, f64::NAN);
    assert!(nan_bf.bit_len() >= 512);
}

#[test]
fn test_hyperloglog_edge_cases() {
    let mut h_default: HyperLogLog = HyperLogLog::default();
    assert_eq!(h_default.precision(), HLL_DEFAULT_PRECISION);
    assert_eq!(h_default.register_len(), 1usize << HLL_DEFAULT_PRECISION);
    h_default.insert(b"hello");
    h_default.clear();
    assert_eq!(h_default.estimate(), 0.0);
    let mut h4: HyperLogLog = HyperLogLog::new(4);
    let h5: HyperLogLog = HyperLogLog::new(5);
    let h6: HyperLogLog = HyperLogLog::new(6);
    assert!(!h4.merge(&h5));
    assert_eq!(h5.estimate(), 0.0);
    assert_eq!(h6.estimate(), 0.0);
    let mut last_est: f64 = 0.0;
    for i in 0..300u32 {
        let key: String = format!("hll-{i}");
        h4.insert(key.as_bytes());
        last_est = h4.estimate();
    }
    assert!(last_est > 100.0);
}

#[test]
fn test_bloom_and_hll_additive_apis() {
    let mut bf1: BlockedBloomFilter = BlockedBloomFilter::with_blocks(2, 4);
    let mut bf2: BlockedBloomFilter = BlockedBloomFilter::with_blocks(2, 4);
    let added: usize = bf1.insert_batch(&[b"alpha", b"beta", b"alpha"]);
    assert_eq!(added, 2);
    assert_eq!(
        bf1.contains_batch(&[b"alpha", b"beta", b"gamma"]),
        vec![true, true, false]
    );
    assert!(bf1.fill_ratio() > 0.0 && bf1.fill_ratio() < 1.0);
    let _: usize = bf2.insert_batch(&[b"beta", b"gamma"]);
    let diff_blocks: BlockedBloomFilter = BlockedBloomFilter::with_blocks(3, 4);
    let diff_k: BlockedBloomFilter = BlockedBloomFilter::with_blocks(2, 5);
    assert!(!bf1.intersect_with(&diff_blocks));
    assert!(!bf1.intersect_with(&diff_k));
    assert!(bf1.intersect_with(&bf2));
    assert!(bf1.contains(b"beta"));
    let raw: Vec<u8> = bf1.to_bytes();
    let restored: BlockedBloomFilter = BlockedBloomFilter::from_bytes(&raw).unwrap();
    assert_eq!(restored, bf1);
    assert!(BlockedBloomFilter::from_bytes(&[0u8; 4]).is_none());
    let mut bad_zero_blocks: [u8; 8] = [0u8; 8];
    bad_zero_blocks[..4].copy_from_slice(&4u32.to_le_bytes());
    assert!(BlockedBloomFilter::from_bytes(&bad_zero_blocks).is_none());
    let mut bad_k: Vec<u8> = raw.clone();
    bad_k[..4].copy_from_slice(&0u32.to_le_bytes());
    assert!(BlockedBloomFilter::from_bytes(&bad_k).is_none());
    bad_k[..4].copy_from_slice(&17u32.to_le_bytes());
    assert!(BlockedBloomFilter::from_bytes(&bad_k).is_none());
    assert!(BlockedBloomFilter::from_bytes(&raw[..raw.len() - 1]).is_none());
    let mut cbf_narrow: CountingBloomFilter = CountingBloomFilter::with_slots(128, 4);
    assert_eq!(cbf_narrow.estimate_count(b"x"), 0);
    cbf_narrow.insert(b"x");
    cbf_narrow.insert(b"x");
    assert_eq!(cbf_narrow.estimate_count(b"x"), 2);
    let mut cbf_wide: CountingBloomFilter = CountingBloomFilter::with_slots(128, 12);
    assert_eq!(cbf_wide.estimate_count(b"y"), 0);
    cbf_wide.insert(b"y");
    cbf_wide.insert(b"y");
    cbf_wide.insert(b"y");
    assert_eq!(cbf_wide.estimate_count(b"y"), 3);
    let mut cbf_pow2: CountingBloomFilter = CountingBloomFilter::with_slots(64, 3);
    assert_eq!(cbf_pow2.estimate_count(b"z"), 0);
    cbf_pow2.insert(b"z");
    assert_eq!(cbf_pow2.estimate_count(b"z"), 1);
    let mut cbf_gen: CountingBloomFilter = CountingBloomFilter::with_slots(100, 3);
    assert_eq!(cbf_gen.estimate_count(b"w"), 0);
    cbf_gen.insert(b"w");
    cbf_gen.insert(b"w");
    assert_eq!(cbf_gen.estimate_count(b"w"), 2);
    let mut hll: HyperLogLog = HyperLogLog::new(10);
    for i in 0..500u32 {
        hll.insert(&i.to_le_bytes());
    }
    let regs: &[u8] = hll.as_registers();
    assert_eq!(regs.len(), 1024);
    let hll_restored: HyperLogLog = HyperLogLog::from_registers(10, regs).unwrap();
    assert_eq!(hll_restored.estimate(), hll.estimate());
    assert!(HyperLogLog::from_registers(3, &[0u8; 8]).is_none());
    assert!(HyperLogLog::from_registers(17, &[0u8; 8]).is_none());
    assert!(HyperLogLog::from_registers(10, &[0u8; 16]).is_none());
}

#[test]
fn test_simd_union_intersect_popcount_counting_estimate_and_hll_merge() {
    for block_count in [1usize, 3, 8, 17] {
        let mut a: BlockedBloomFilter = BlockedBloomFilter::with_blocks(block_count, 5);
        let mut b: BlockedBloomFilter = BlockedBloomFilter::with_blocks(block_count, 5);
        for i in 0u32..400 {
            let key: [u8; 4] = i.to_le_bytes();
            if i < 250 {
                let _: bool = a.insert(&key);
            }
            if i >= 150 {
                let _: bool = b.insert(&key);
            }
        }
        let ones_a: usize = a.count_ones();
        let ones_b: usize = b.count_ones();
        assert!(ones_a > 0);
        assert!(ones_b > 0);
        let mut u: BlockedBloomFilter = a.clone();
        assert!(u.union_with(&b));
        let ones_u: usize = u.count_ones();
        assert!(ones_u >= ones_a.max(ones_b));
        for i in 0u32..400 {
            assert!(u.contains(&i.to_le_bytes()));
        }
        let mut inter: BlockedBloomFilter = a.clone();
        assert!(inter.intersect_with(&b));
        assert!(inter.count_ones() <= ones_a.min(ones_b));
        for i in 150u32..250 {
            assert!(inter.contains(&i.to_le_bytes()));
        }
    }
    for k in 1u32..=8 {
        let mut cbf: CountingBloomFilter = CountingBloomFilter::with_slots(256, k);
        assert_eq!(cbf.estimate_count(b"probe-key"), 0);
        for expected in 1u8..=15 {
            cbf.insert(b"probe-key");
            assert_eq!(cbf.estimate_count(b"probe-key"), expected);
        }
        cbf.insert(b"probe-key");
        assert_eq!(cbf.estimate_count(b"probe-key"), 15);
    }
    for precision in [4u8, 5, 6, 10, 14] {
        let mut h1: HyperLogLog = HyperLogLog::new(precision);
        let mut h2: HyperLogLog = HyperLogLog::new(precision);
        for i in 0u32..300 {
            h1.insert(&i.to_le_bytes());
        }
        for i in 150u32..450 {
            h2.insert(&i.to_le_bytes());
        }
        let expected: Vec<u8> = h1
            .as_registers()
            .iter()
            .zip(h2.as_registers().iter())
            .map(|(&x, &y): (&u8, &u8)| x.max(y))
            .collect();
        assert!(h1.merge(&h2));
        assert_eq!(h1.as_registers(), expected.as_slice());
    }
}

#[test]
fn test_prefetched_batch_filters_and_benchmark() {
    let mut bf: BlockedBloomFilter = BlockedBloomFilter::with_rate(131_072, 0.01);
    let mut cbf: CountingBloomFilter = CountingBloomFilter::with_rate(65_536, 0.01);
    let mut keys: Vec<[u8; 8]> = Vec::with_capacity(4_096);
    for i in 0u64..4_096 {
        keys.push(i.to_le_bytes());
    }
    let key_refs: Vec<&[u8]> = keys.iter().map(|k: &[u8; 8]| k.as_slice()).collect();
    let empty: [&[u8]; 0] = [];
    assert_eq!(bf.insert_batch(&empty), 0);
    assert!(bf.contains_batch(&empty).is_empty());
    cbf.insert_batch(&empty);
    assert!(cbf.contains_batch(&empty).is_empty());
    let added: usize = bf.insert_batch(&key_refs);
    assert!(added > 4_000);
    let hits: Vec<bool> = bf.contains_batch(&key_refs);
    assert_eq!(hits.len(), key_refs.len());
    assert!(hits.iter().all(|&b: &bool| b));
    cbf.insert_batch(&key_refs);
    let c_hits: Vec<bool> = cbf.contains_batch(&key_refs);
    assert_eq!(c_hits.len(), key_refs.len());
    assert!(c_hits.iter().all(|&b: &bool| b));
    let mut cbf_small: CountingBloomFilter = CountingBloomFilter::with_slots(64, 3);
    cbf_small.insert_batch(&key_refs[..16]);
    assert!(
        cbf_small
            .contains_batch(&key_refs[..16])
            .iter()
            .all(|&b: &bool| b)
    );
    let mut cbf_wide: CountingBloomFilter = CountingBloomFilter::with_slots(1_024, 9);
    cbf_wide.insert_batch(&key_refs[..16]);
    assert!(
        cbf_wide
            .contains_batch(&key_refs[..16])
            .iter()
            .all(|&b: &bool| b)
    );
    let mut bf_wide: BlockedBloomFilter = BlockedBloomFilter::with_blocks(16, 12);
    let _: usize = bf_wide.insert_batch(&key_refs[..16]);
    assert!(
        bf_wide
            .contains_batch(&key_refs[..16])
            .iter()
            .all(|&b: &bool| b)
    );
    let rounds: usize = 32;
    let start_bf: Instant = Instant::now();
    let mut acc: usize = 0;
    for _ in 0..rounds {
        let res: Vec<bool> = bf.contains_batch(black_box(&key_refs));
        acc += res.len();
    }
    let bf_ns: f64 = start_bf.elapsed().as_nanos() as f64 / (rounds * key_refs.len()) as f64;
    let start_cbf: Instant = Instant::now();
    for _ in 0..rounds {
        let res: Vec<bool> = cbf.contains_batch(black_box(&key_refs));
        acc += res.len();
    }
    let cbf_ns: f64 = start_cbf.elapsed().as_nanos() as f64 / (rounds * key_refs.len()) as f64;
    black_box(acc);
    let keys_28: Vec<String> = (0..16_384usize)
        .map(|idx: usize| format!("bloom-key-28-byte-id-{idx:07}"))
        .collect();
    let refs_28: Vec<&[u8]> = keys_28.iter().map(String::as_bytes).collect();
    let mut bf_28: BlockedBloomFilter = BlockedBloomFilter::with_rate(131_072, 0.01);
    let _: usize = bf_28.insert_batch(&refs_28);
    let mut out_28: Vec<bool> = Vec::with_capacity(refs_28.len());
    let rounds_28: usize = 64;
    let start_28: Instant = Instant::now();
    let mut hits_28: usize = 0;
    for _ in 0..rounds_28 {
        bf_28.contains_batch_into(black_box(&refs_28), &mut out_28);
        hits_28 += usize::from(out_28[0]);
    }
    let mops_28: f64 =
        (rounds_28 * refs_28.len()) as f64 * 1_000.0 / start_28.elapsed().as_nanos() as f64;
    assert_eq!(hits_28, rounds_28);
    let mut bf_k8: BlockedBloomFilter = BlockedBloomFilter::with_blocks(4_096, 8);
    let _: usize = bf_k8.insert_batch(&refs_28[..64]);
    bf_k8.contains_batch_into(&refs_28[..64], &mut out_28);
    assert!(out_28.iter().all(|&b: &bool| b));
    let mut bf_k5: BlockedBloomFilter = BlockedBloomFilter::with_blocks(4_096, 5);
    let _: usize = bf_k5.insert_batch(&refs_28[..64]);
    bf_k5.contains_batch_into(&refs_28[..64], &mut out_28);
    assert!(out_28.iter().all(|&b: &bool| b));
    let mut mixed_8: Vec<&[u8]> = Vec::with_capacity(64);
    for (idx, item) in refs_28.iter().enumerate().take(64usize) {
        if idx % 7 == 0 {
            mixed_8.push(b"tiny");
        } else {
            mixed_8.push(*item);
        }
    }
    let _: usize = bf_k8.insert_batch(&mixed_8);
    bf_k8.contains_batch_into(&mixed_8, &mut out_28);
    assert!(out_28.iter().all(|&b: &bool| b));
    for c_len in [9usize, 12, 13] {
        cbf.contains_batch_into(&key_refs[..c_len], &mut out_28);
        assert_eq!(out_28.len(), c_len);
        assert!(out_28.iter().all(|&b: &bool| b));
    }
    let keys_28_fixed: Vec<[u8; 28]> = (0..16_384usize)
        .map(|idx: usize| {
            let mut buf: [u8; 28] = [0u8; 28];
            let s: String = format!("bloom-key-28-byte-id-{idx:07}");
            buf.copy_from_slice(s.as_bytes());
            buf
        })
        .collect();
    let start_fix: Instant = Instant::now();
    let mut hits_fix: usize = 0;
    for _ in 0..rounds_28 {
        bf_28.contains_batch_fixed_len(black_box(&keys_28_fixed), &mut out_28);
        hits_fix += usize::from(out_28[0]);
    }
    let mops_fix: f64 =
        (rounds_28 * keys_28_fixed.len()) as f64 * 1_000.0 / start_fix.elapsed().as_nanos() as f64;
    assert_eq!(hits_fix, rounds_28);
    let mut bf_k8_fix: BlockedBloomFilter = BlockedBloomFilter::with_blocks(4_096, 8);
    let _: usize = bf_k8_fix.insert_batch(&refs_28[..35]);
    bf_k8_fix.contains_batch_fixed_len(&keys_28_fixed[..35], &mut out_28);
    assert_eq!(out_28, vec![true; 35]);
    bf_28.contains_batch_fixed_len(&keys_28_fixed[..15], &mut out_28);
    assert_eq!(out_28, vec![true; 15]);
    bf_28.contains_batch_fixed_len(&keys_28_fixed[..35], &mut out_28);
    assert_eq!(out_28, vec![true; 35]);
    let mut bf_wide_fix: BlockedBloomFilter = BlockedBloomFilter::with_blocks(16, 12);
    let _: usize = bf_wide_fix.insert_batch(&refs_28[..20]);
    bf_wide_fix.contains_batch_fixed_len(&keys_28_fixed[..20], &mut out_28);
    assert_eq!(out_28, vec![true; 20]);
    let mut flat_28_data: Vec<u8> = Vec::with_capacity(16_384 * 28);
    let mut flat_28_offs: Vec<u32> = Vec::with_capacity(16_385);
    flat_28_offs.push(0);
    for k in &keys_28_fixed {
        flat_28_data.extend_from_slice(k);
        flat_28_offs.push(flat_28_data.len() as u32);
    }
    let start_flat: Instant = Instant::now();
    let mut hits_flat: usize = 0;
    for _ in 0..rounds_28 {
        bf_28.contains_flat_batch_into(
            black_box(&flat_28_data),
            black_box(&flat_28_offs),
            &mut out_28,
        );
        hits_flat += usize::from(out_28[0]);
    }
    let mops_flat: f64 =
        (rounds_28 * keys_28_fixed.len()) as f64 * 1_000.0 / start_flat.elapsed().as_nanos() as f64;
    assert_eq!(hits_flat, rounds_28);
    println!(
        "[bench bloom-bitset] blocked_batch={bf_ns:.2}ns/op counting_batch={cbf_ns:.2}ns/op batch_28B={mops_28:.1}M/s fixed_28B={mops_fix:.1}M/s flat_28B={mops_flat:.1}M/s"
    );
}

#[test]
fn blocked_bloom_contains_batch_into_and_hll_insert_batch_parity() {
    let keys: Vec<String> = (0..128usize)
        .map(|i: usize| format!("batch-elem-{i}"))
        .collect();
    let key_refs: Vec<&[u8]> = keys.iter().map(|s: &String| s.as_bytes()).collect();
    let absent: Vec<String> = (1000..1128usize)
        .map(|i: usize| format!("absent-elem-{i}"))
        .collect();
    let absent_refs: Vec<&[u8]> = absent.iter().map(|s: &String| s.as_bytes()).collect();
    let mut bf: BlockedBloomFilter = BlockedBloomFilter::with_rate(2_000, 0.01);
    let inserted: usize = bf.insert_batch(&key_refs);
    assert_eq!(inserted, key_refs.len());
    let mut out: Vec<bool> = vec![false; 3];
    bf.contains_batch_into(&key_refs[..4], &mut out);
    assert_eq!(out, vec![true; 4]);
    bf.contains_batch_into(&key_refs, &mut out);
    assert_eq!(out.len(), key_refs.len());
    assert!(out.iter().all(|&b: &bool| b));
    bf.contains_batch_into(&absent_refs, &mut out);
    let fp: usize = out.iter().filter(|&&b: &&bool| b).count();
    assert!(fp < 8);
    let mut bf_wide: BlockedBloomFilter = BlockedBloomFilter::with_blocks(32, 12);
    let _: usize = bf_wide.insert_batch(&key_refs);
    bf_wide.contains_batch_into(&key_refs, &mut out);
    assert_eq!(out.len(), key_refs.len());
    assert!(out.iter().all(|&b: &bool| b));
    let mut hll_scalar: HyperLogLog = HyperLogLog::new(10);
    let mut hll_batch: HyperLogLog = HyperLogLog::new(10);
    for &item in &key_refs {
        hll_scalar.insert(item);
    }
    hll_batch.insert_batch(&key_refs[..4]);
    hll_batch.insert_batch(&key_refs[4..]);
    assert_eq!(hll_batch.as_registers(), hll_scalar.as_registers());
    assert!((hll_batch.estimate() - hll_scalar.estimate()).abs() < 1e-9);
    let mut hll_small: HyperLogLog = HyperLogLog::new(4);
    hll_small.insert_batch(&key_refs);
    assert!(hll_small.estimate() > 50.0);
    let mut hll_a: HyperLogLog = HyperLogLog::new(6);
    let mut hll_b: HyperLogLog = HyperLogLog::new(6);
    hll_a.insert_batch(&key_refs[..64]);
    hll_b.insert_batch(&key_refs[64..]);
    assert!(hll_a.merge(&hll_b));
    let mut hll_all: HyperLogLog = HyperLogLog::new(6);
    hll_all.insert_batch(&key_refs);
    assert_eq!(hll_a.as_registers(), hll_all.as_registers());
    let mut cbf: CountingBloomFilter = CountingBloomFilter::with_rate(2_000, 0.01);
    cbf.insert_batch(&key_refs);
    cbf.contains_batch_into(&key_refs[..0], &mut out);
    assert!(out.is_empty());
    cbf.contains_batch_into(&key_refs[..4], &mut out);
    assert_eq!(out, vec![true; 4]);
    cbf.contains_batch_into(&key_refs, &mut out);
    assert_eq!(out, vec![true; key_refs.len()]);
    for blocks in [1usize, 2, 3, 4, 5, 7, 8, 9] {
        let mut a: BlockedBloomFilter = BlockedBloomFilter::with_blocks(blocks, 6);
        let mut b: BlockedBloomFilter = BlockedBloomFilter::with_blocks(blocks, 6);
        let _: usize = a.insert_batch(&key_refs[..64]);
        let _: usize = b.insert_batch(&key_refs[32..96]);
        let ones_a: usize = a.count_ones();
        let ones_b: usize = b.count_ones();
        let mut u: BlockedBloomFilter = a.clone();
        assert!(u.union_with(&b));
        let mut inter: BlockedBloomFilter = a.clone();
        assert!(inter.intersect_with(&b));
        assert_eq!(u.count_ones() + inter.count_ones(), ones_a + ones_b);
    }
}

#[test]
fn blocked_bloom_4way_batch_sizes_and_aliasing_parity() {
    let keys: Vec<String> = (0..70usize)
        .map(|i: usize| format!("unroll-k-{i:04}"))
        .collect();
    let refs: Vec<&[u8]> = keys.iter().map(|s: &String| s.as_bytes()).collect();
    for &n in &[0usize, 1, 7, 8, 9, 10, 11, 12, 13, 15, 16, 17, 65] {
        let mut bf_batch: BlockedBloomFilter = BlockedBloomFilter::with_blocks(16, 6);
        let mut bf_scalar: BlockedBloomFilter = BlockedBloomFilter::with_blocks(16, 6);
        let added_batch: usize = bf_batch.insert_batch(&refs[..n]);
        let mut added_scalar: usize = 0;
        for &k in &refs[..n] {
            added_scalar += usize::from(bf_scalar.insert(k));
        }
        assert_eq!(added_batch, added_scalar);
        assert_eq!(bf_batch.to_bytes(), bf_scalar.to_bytes());
        let mut out: Vec<bool> = Vec::new();
        bf_batch.contains_batch_into(&refs[..n], &mut out);
        assert_eq!(out.len(), n);
        assert!(out.iter().all(|&b: &bool| b));
        let mut all_out: Vec<bool> = Vec::new();
        bf_batch.contains_batch_into(&refs, &mut all_out);
        for (idx, &k) in refs.iter().enumerate() {
            assert_eq!(all_out[idx], bf_scalar.contains(k));
        }
    }
    let dup_refs: Vec<&[u8]> = vec![
        refs[0], refs[0], refs[1], refs[1], refs[2], refs[2], refs[3], refs[3], refs[0], refs[1],
        refs[2], refs[3], refs[4], refs[4], refs[5], refs[5],
    ];
    let mut bf_dup: BlockedBloomFilter = BlockedBloomFilter::with_blocks(4, 5);
    let mut bf_dup_ref: BlockedBloomFilter = BlockedBloomFilter::with_blocks(4, 5);
    let added_dup: usize = bf_dup.insert_batch(&dup_refs);
    let mut expected_dup: usize = 0;
    for &k in &dup_refs {
        expected_dup += usize::from(bf_dup_ref.insert(k));
    }
    assert_eq!(added_dup, expected_dup);
    assert_eq!(bf_dup.to_bytes(), bf_dup_ref.to_bytes());
    let mut bf_wide: BlockedBloomFilter = BlockedBloomFilter::with_blocks(16, 12);
    let added_wide: usize = bf_wide.insert_batch(&refs[..13]);
    assert_eq!(added_wide, 13);
    let mut wide_out: Vec<bool> = Vec::new();
    bf_wide.contains_batch_into(&refs[..13], &mut wide_out);
    assert_eq!(wide_out, vec![true; 13]);
    let keys_28: Vec<String> = (0..75usize)
        .map(|i: usize| format!("bloom-twenty-eight-key-{i:05}"))
        .collect();
    let refs_28: Vec<&[u8]> = keys_28.iter().map(|s: &String| s.as_bytes()).collect();
    let keys_12: Vec<String> = (0..75usize)
        .map(|i: usize| format!("k12-idx-{i:04}"))
        .collect();
    let refs_12: Vec<&[u8]> = keys_12.iter().map(|s: &String| s.as_bytes()).collect();
    let keys_mix: Vec<String> = (0..75usize)
        .map(|i: usize| match i % 3 {
            0 => format!("s{i}"),
            1 => format!("medium-key-len-{i:04}"),
            _ => format!("very-long-mixed-bloom-filter-key-exceeding-32-bytes-{i:05}"),
        })
        .collect();
    let refs_mix: Vec<&[u8]> = keys_mix.iter().map(|s: &String| s.as_bytes()).collect();
    for group in [&refs_28, &refs_12, &refs_mix] {
        for &n in &[0usize, 1, 31, 32, 33, 35, 36, 37, 64, 67, 75] {
            let mut bf_b: BlockedBloomFilter = BlockedBloomFilter::with_blocks(16, 7);
            let mut bf_s: BlockedBloomFilter = BlockedBloomFilter::with_blocks(16, 7);
            let a_b: usize = bf_b.insert_batch(&group[..n]);
            let mut a_s: usize = 0;
            for &k in &group[..n] {
                a_s += usize::from(bf_s.insert(k));
            }
            assert_eq!(a_b, a_s);
            assert_eq!(bf_b.to_bytes(), bf_s.to_bytes());
            let got: Vec<bool> = bf_b.contains_batch(group);
            for (idx, &k) in group.iter().enumerate() {
                assert_eq!(got[idx], bf_s.contains(k));
            }
        }
    }
    let mut bf_wide_big: BlockedBloomFilter = BlockedBloomFilter::with_blocks(16, 12);
    assert_eq!(bf_wide_big.insert_batch(&refs_28), 75);
    let wide_hits: Vec<bool> = bf_wide_big.contains_batch(&refs_28);
    assert_eq!(wide_hits, vec![true; 75]);
    let varied_aes: Vec<Vec<u8>> = (17usize..=65)
        .map(|len: usize| {
            (0..len)
                .map(|j: usize| ((len * 31 + j * 17) & 0xFF) as u8)
                .collect()
        })
        .collect();
    let varied_refs: Vec<&[u8]> = varied_aes.iter().map(Vec::as_slice).collect();
    let mut bf_var: BlockedBloomFilter = BlockedBloomFilter::with_rate(256, 0.01);
    assert_eq!(bf_var.insert_batch(&varied_refs), varied_refs.len());
    let mut var_out: Vec<bool> = Vec::new();
    bf_var.contains_batch_into(&varied_refs, &mut var_out);
    assert_eq!(var_out, vec![true; varied_refs.len()]);
    let mut cbf_var: CountingBloomFilter = CountingBloomFilter::with_rate(256, 0.01);
    cbf_var.insert_batch(&varied_refs);
    cbf_var.contains_batch_into(&varied_refs, &mut var_out);
    assert_eq!(var_out, vec![true; varied_refs.len()]);
    cbf_var.contains_batch_into(&varied_refs[..35], &mut var_out);
    assert_eq!(var_out, vec![true; 35]);
    let mut hll_24: HyperLogLog = HyperLogLog::new(10);
    hll_24.insert(b"twenty-four-byte-hll-key");
    assert!(hll_24.estimate() >= 1.0);
    let keys_48: Vec<String> = (0..75usize)
        .map(|i: usize| format!("bloom-filter-forty-eight-byte-aes-test-key-{i:05}"))
        .collect();
    let refs_48: Vec<&[u8]> = keys_48.iter().map(String::as_bytes).collect();
    let mut bf_48: BlockedBloomFilter = BlockedBloomFilter::with_blocks(16, 7);
    assert_eq!(bf_48.insert_batch(&refs_48), 75);
    let hits_48: Vec<bool> = bf_48.contains_batch(&refs_48);
    assert_eq!(hits_48, vec![true; 75]);
    for &n in &[35usize, 67] {
        let mut out_n: Vec<bool> = Vec::new();
        bf_48.contains_batch_into(&refs_48[..n], &mut out_n);
        assert_eq!(out_n, vec![true; n]);
    }
    let mut bf_large: BlockedBloomFilter = BlockedBloomFilter::with_blocks(9_000, 7);
    assert_eq!(bf_large.insert_batch(&refs_28), 75);
    let hits_large: Vec<bool> = bf_large.contains_batch(&refs_28);
    assert_eq!(hits_large, vec![true; 75]);
    let short_keys: Vec<String> = (0..45usize).map(|idx: usize| format!("s{idx}")).collect();
    let mut mix_aes_start: Vec<&[u8]> = Vec::with_capacity(45);
    for idx in 0..45usize {
        if idx % 5 == 4 {
            mix_aes_start.push(short_keys[idx].as_bytes());
        } else if idx % 5 == 3 {
            mix_aes_start.push(refs_48[idx]);
        } else {
            mix_aes_start.push(refs_28[idx]);
        }
    }
    let mut bf_mix_l2: BlockedBloomFilter = BlockedBloomFilter::with_blocks(16, 7);
    assert_eq!(bf_mix_l2.insert_batch(&mix_aes_start), 45);
    let hits_mix_l2: Vec<bool> = bf_mix_l2.contains_batch(&mix_aes_start);
    assert_eq!(hits_mix_l2, vec![true; 45]);
    let fixed_small: Vec<[u8; 28]> = (0..8usize)
        .map(|i: usize| {
            let mut buf: [u8; 28] = [0u8; 28];
            buf[..20].copy_from_slice(b"fixed-len-bloom-key-");
            buf[20..28].copy_from_slice(&(i as u64).to_le_bytes());
            buf
        })
        .collect();
    let fixed_small_refs: Vec<&[u8]> = fixed_small
        .iter()
        .map(|b: &[u8; 28]| b.as_slice())
        .collect();
    let mut bf_small_fixed: BlockedBloomFilter = BlockedBloomFilter::with_blocks(16, 7);
    assert_eq!(bf_small_fixed.insert_batch(&fixed_small_refs), 8);
    let mut fixed_out: Vec<bool> = Vec::new();
    bf_small_fixed.contains_batch_fixed_len(&fixed_small, &mut fixed_out);
    assert_eq!(fixed_out, vec![true; 8]);
    let fixed_20: Vec<[u8; 28]> = (0..20usize)
        .map(|i: usize| {
            let mut buf: [u8; 28] = [0u8; 28];
            buf[..20].copy_from_slice(b"fixed-huge-unit-key-");
            buf[20..28].copy_from_slice(&(i as u64).to_le_bytes());
            buf
        })
        .collect();
    let fixed_20_refs: Vec<&[u8]> = fixed_20.iter().map(|b: &[u8; 28]| b.as_slice()).collect();
    let mut bf_huge_units: BlockedBloomFilter = BlockedBloomFilter::with_blocks(9_000, 7);
    assert_eq!(bf_huge_units.insert_batch(&fixed_20_refs), 20);
    bf_huge_units.contains_batch_fixed_len(&fixed_20, &mut fixed_out);
    assert_eq!(fixed_out, vec![true; 20]);
    let fixed_8b: Vec<[u8; 8]> = (0..20u64).map(u64::to_le_bytes).collect();
    let fixed_8b_refs: Vec<&[u8]> = fixed_8b.iter().map(|b: &[u8; 8]| b.as_slice()).collect();
    let mut bf_8b: BlockedBloomFilter = BlockedBloomFilter::with_blocks(16, 7);
    assert_eq!(bf_8b.insert_batch(&fixed_8b_refs), 20);
    bf_8b.contains_batch_fixed_len(&fixed_8b, &mut fixed_out);
    assert_eq!(fixed_out, vec![true; 20]);
    for &k_hashes in &[5u32, 7u32, 8u32] {
        let mut bf_k: BlockedBloomFilter = BlockedBloomFilter::with_blocks(64, k_hashes);
        let keys_k: Vec<[u8; 28]> = (0..53usize)
            .map(|i: usize| {
                let mut buf: [u8; 28] = [0u8; 28];
                buf[..20].copy_from_slice(b"fixed-kmode-testing-");
                buf[20..28].copy_from_slice(&(i as u64).to_le_bytes());
                buf
            })
            .collect();
        let key_refs_k: Vec<&[u8]> = keys_k.iter().map(|b: &[u8; 28]| b.as_slice()).collect();
        assert_eq!(bf_k.insert_batch(&key_refs_k[..40]), 40);
        let mut out_fixed: Vec<bool> = Vec::new();
        let mut out_slice: Vec<bool> = Vec::new();
        bf_k.contains_batch_fixed_len(&keys_k, &mut out_fixed);
        bf_k.contains_batch_into(&key_refs_k, &mut out_slice);
        assert_eq!(out_fixed, out_slice);
        assert!(out_fixed[..40].iter().all(|&b: &bool| b));
        let mut out_tail: Vec<bool> = Vec::new();
        bf_k.contains_batch_fixed_len(&keys_k[..13], &mut out_tail);
        assert_eq!(out_tail, vec![true; 13]);
        let keys_8: Vec<[u8; 8]> = (0..53u64).map(u64::to_le_bytes).collect();
        let mut refs_8_mix: Vec<&[u8]> = keys_8.iter().map(|b: &[u8; 8]| b.as_slice()).collect();
        refs_8_mix[10] = b"short";
        refs_8_mix[14] = b"longer-12-bb";
        let mut bf_8: BlockedBloomFilter = BlockedBloomFilter::with_blocks(64, k_hashes);
        assert_eq!(bf_8.insert_batch(&refs_8_mix[..40]), 40);
        let mut out_8: Vec<bool> = Vec::new();
        bf_8.contains_batch_into(&refs_8_mix, &mut out_8);
        for (idx, &item) in refs_8_mix.iter().enumerate() {
            assert_eq!(out_8[idx], bf_8.contains(item));
        }
        let keys_12: Vec<[u8; 12]> = (0..53u64)
            .map(|i: u64| {
                let mut buf: [u8; 12] = [0u8; 12];
                buf[..4].copy_from_slice(b"k12-");
                buf[4..12].copy_from_slice(&i.to_le_bytes());
                buf
            })
            .collect();
        let mut refs_12_mix: Vec<&[u8]> = keys_12.iter().map(|b: &[u8; 12]| b.as_slice()).collect();
        refs_12_mix[9] = b"tiny";
        refs_12_mix[13] = b"12345678";
        let mut bf_12: BlockedBloomFilter = BlockedBloomFilter::with_blocks(64, k_hashes);
        assert_eq!(bf_12.insert_batch(&refs_12_mix[..40]), 40);
        let mut out_12: Vec<bool> = Vec::new();
        bf_12.contains_batch_into(&refs_12_mix, &mut out_12);
        for (idx, &item) in refs_12_mix.iter().enumerate() {
            assert_eq!(out_12[idx], bf_12.contains(item));
        }
    }
}

#[test]
fn flat_batch_apis_blocked_and_counting_parity_and_edges() {
    let mut bf: BlockedBloomFilter = BlockedBloomFilter::with_blocks(64, 7);
    let mut bf_k8: BlockedBloomFilter = BlockedBloomFilter::with_blocks(64, 8);
    let mut bf_k5: BlockedBloomFilter = BlockedBloomFilter::with_blocks(64, 5);
    let mut bf_wide: BlockedBloomFilter = BlockedBloomFilter::with_blocks(32, 12);
    let mut bf_big: BlockedBloomFilter = BlockedBloomFilter::with_blocks(16_385, 7);
    let mut cbf: CountingBloomFilter = CountingBloomFilter::with_slots(16_384, 7);
    let mut cbf_wide: CountingBloomFilter = CountingBloomFilter::with_slots(16_384, 10);
    assert_eq!(bf.insert_flat_batch(b"", &[]), 0);
    assert_eq!(bf.insert_flat_batch(b"abc", &[0]), 0);
    assert!(bf.contains_flat_batch(b"", &[]).is_empty());
    assert!(bf.contains_flat_batch(b"abc", &[0]).is_empty());
    cbf.insert_flat_batch(b"", &[]);
    assert!(cbf.contains_flat_batch(b"", &[]).is_empty());
    let mut flat_uniform: Vec<u8> = b"HDR!".to_vec();
    let mut offs_uniform: Vec<u32> = vec![4];
    for idx in 0..45usize {
        let s: String = format!("flat-uniform-24-key-{idx:04}");
        flat_uniform.extend_from_slice(s.as_bytes());
        offs_uniform.push(flat_uniform.len() as u32);
    }
    assert_eq!(bf.insert_flat_batch(&flat_uniform, &offs_uniform[..11]), 10);
    assert_eq!(bf.insert_flat_batch(&flat_uniform, &offs_uniform), 35);
    assert_eq!(bf_k8.insert_flat_batch(&flat_uniform, &offs_uniform), 45);
    assert_eq!(bf_k5.insert_flat_batch(&flat_uniform, &offs_uniform), 45);
    assert_eq!(bf_wide.insert_flat_batch(&flat_uniform, &offs_uniform), 45);
    assert_eq!(bf_big.insert_flat_batch(&flat_uniform, &offs_uniform), 45);
    cbf.insert_flat_batch(&flat_uniform, &offs_uniform[..6]);
    cbf.insert_flat_batch(&flat_uniform, &offs_uniform);
    cbf_wide.insert_flat_batch(&flat_uniform, &offs_uniform);
    assert_eq!(
        bf.contains_flat_batch(&flat_uniform, &offs_uniform),
        vec![true; 45]
    );
    assert_eq!(
        bf_k8.contains_flat_batch(&flat_uniform, &offs_uniform),
        vec![true; 45]
    );
    assert_eq!(
        bf_k5.contains_flat_batch(&flat_uniform, &offs_uniform),
        vec![true; 45]
    );
    assert_eq!(
        bf_wide.contains_flat_batch(&flat_uniform, &offs_uniform),
        vec![true; 45]
    );
    assert_eq!(
        bf_big.contains_flat_batch(&flat_uniform, &offs_uniform),
        vec![true; 45]
    );
    assert_eq!(
        bf.contains_flat_batch(&flat_uniform, &offs_uniform[..11]),
        vec![true; 10]
    );
    assert_eq!(
        cbf.contains_flat_batch(&flat_uniform, &offs_uniform),
        vec![true; 45]
    );
    assert_eq!(
        cbf.contains_flat_batch(&flat_uniform, &offs_uniform[..6]),
        vec![true; 5]
    );
    assert_eq!(
        cbf_wide.contains_flat_batch(&flat_uniform, &offs_uniform),
        vec![true; 45]
    );
    let mut flat_short: Vec<u8> = Vec::new();
    let mut offs_short: Vec<u32> = vec![0];
    for idx in 0..20usize {
        let s: String = format!("k{idx:07}");
        flat_short.extend_from_slice(s.as_bytes());
        offs_short.push(flat_short.len() as u32);
    }
    assert_eq!(bf.insert_flat_batch(&flat_short, &offs_short), 20);
    assert_eq!(
        bf.contains_flat_batch(&flat_short, &offs_short),
        vec![true; 20]
    );
    let mut cbf_small: CountingBloomFilter = CountingBloomFilter::with_slots(64, 7);
    cbf_small.insert_flat_batch(&flat_short, &offs_short);
    assert_eq!(
        cbf_small.contains_flat_batch(&flat_short, &offs_short),
        vec![true; 20]
    );
    let mut flat_var: Vec<u8> = Vec::new();
    let mut offs_var: Vec<u32> = vec![0];
    let mut var_refs: Vec<Vec<u8>> = Vec::new();
    for idx in 0..43usize {
        let item: Vec<u8> = match idx % 4 {
            0 => format!("s{idx}").into_bytes(),
            1 => format!("medium-var-key-{idx:04}").into_bytes(),
            2 => format!("longer-variable-flat-buffer-key-number-{idx:05}").into_bytes(),
            _ => Vec::new(),
        };
        flat_var.extend_from_slice(&item);
        offs_var.push(flat_var.len() as u32);
        var_refs.push(item);
    }
    let mut bf_var: BlockedBloomFilter = BlockedBloomFilter::with_blocks(64, 7);
    let mut bf_var_w: BlockedBloomFilter = BlockedBloomFilter::with_blocks(32, 11);
    let mut cbf_var: CountingBloomFilter = CountingBloomFilter::with_slots(16_384, 6);
    assert!(bf_var.insert_flat_batch(&flat_var, &offs_var[..38]) > 0);
    assert!(bf_var_w.insert_flat_batch(&flat_var, &offs_var[..38]) > 0);
    cbf_var.insert_flat_batch(&flat_var, &offs_var[..38]);
    let hits_var: Vec<bool> = bf_var.contains_flat_batch(&flat_var, &offs_var);
    let hits_var_w: Vec<bool> = bf_var_w.contains_flat_batch(&flat_var, &offs_var);
    let hits_cvar: Vec<bool> = cbf_var.contains_flat_batch(&flat_var, &offs_var);
    for (idx, item) in var_refs.iter().enumerate() {
        assert_eq!(hits_var[idx], bf_var.contains(item));
        assert_eq!(hits_var_w[idx], bf_var_w.contains(item));
        assert_eq!(hits_cvar[idx], cbf_var.contains(item));
    }
}

#[test]
#[should_panic(expected = "non-decreasing")]
fn flat_batch_rejects_non_monotonic_offsets() {
    let bf: BlockedBloomFilter = BlockedBloomFilter::with_blocks(8, 5);
    let _: Vec<bool> = bf.contains_flat_batch(b"abcdefgh", &[0, 4, 2]);
}

#[test]
#[should_panic(expected = "exceeds backing data length")]
fn flat_batch_rejects_out_of_bounds_offsets() {
    let bf: BlockedBloomFilter = BlockedBloomFilter::with_blocks(8, 5);
    let _: Vec<bool> = bf.contains_flat_batch(b"abcd", &[0, 2, 6]);
}

#[test]
fn flat_batch_stride32_and_stride20_neon_and_validate_edges() {
    let mut bf7: BlockedBloomFilter = BlockedBloomFilter::with_blocks(64, 7);
    let mut flat32: Vec<u8> = Vec::with_capacity(32 * 35);
    let mut offs32: Vec<u32> = vec![0];
    for idx in 0..35usize {
        let s: String = format!("bloom-key-32-byte-fixed-id-{idx:05}");
        assert_eq!(s.len(), 32);
        flat32.extend_from_slice(s.as_bytes());
        offs32.push(flat32.len() as u32);
    }
    assert_eq!(bf7.insert_flat_batch(&flat32, &offs32), 35);
    assert_eq!(bf7.contains_flat_batch(&flat32, &offs32), vec![true; 35]);
    let mut flat20: Vec<u8> = Vec::with_capacity(20 * 35);
    let mut offs20: Vec<u32> = vec![0];
    for idx in 0..35usize {
        let s: String = format!("bloom-key-20b-{idx:06}");
        assert_eq!(s.len(), 20);
        flat20.extend_from_slice(s.as_bytes());
        offs20.push(flat20.len() as u32);
    }
    assert_eq!(bf7.insert_flat_batch(&flat20, &offs20), 35);
    assert_eq!(bf7.contains_flat_batch(&flat20, &offs20), vec![true; 35]);
    let mut bf5: BlockedBloomFilter = BlockedBloomFilter::with_blocks(64, 5);
    let mut flat28: Vec<u8> = Vec::with_capacity(24 * 28);
    let mut offs28: Vec<u32> = Vec::with_capacity(25);
    offs28.push(0);
    for i in 0..24_u32 {
        flat28.extend_from_slice(format!("bf5-k28-payload-item-{i:07}").as_bytes());
        offs28.push(flat28.len() as u32);
    }
    assert_eq!(bf5.insert_flat_batch(&flat28, &offs28), 24);
    assert_eq!(bf5.contains_flat_batch(&flat28, &offs28), vec![true; 24]);
    let mut flat32_k5: Vec<u8> = Vec::with_capacity(24 * 32);
    let mut offs32_k5: Vec<u32> = Vec::with_capacity(25);
    offs32_k5.push(0);
    for i in 0..24_u32 {
        flat32_k5.extend_from_slice(format!("bf5-k32-payload-long-item-{i:06}").as_bytes());
        offs32_k5.push(flat32_k5.len() as u32);
    }
    assert_eq!(bf5.insert_flat_batch(&flat32_k5, &offs32_k5), 24);
    assert_eq!(
        bf5.contains_flat_batch(&flat32_k5, &offs32_k5),
        vec![true; 24]
    );
}

#[test]
#[should_panic(expected = "non-decreasing")]
fn flat_batch_large_non_monotonic_overflow_span_panics() {
    let bf: BlockedBloomFilter = BlockedBloomFilter::with_blocks(8, 5);
    let mut offs: Vec<u32> = vec![10, 0];
    offs.resize(20, 0);
    let _: Vec<bool> = bf.contains_flat_batch(b"0123456789abcdef", &offs);
}

#[test]
fn test_round53_flat_batch_k8_stride28_and_stride32_coverage() {
    let mut bf8: BlockedBloomFilter = BlockedBloomFilter::with_blocks(64, 8);
    let mut flat28: Vec<u8> = Vec::with_capacity(24 * 28);
    let mut offs28: Vec<u32> = vec![0];
    for i in 0..24_u32 {
        flat28.extend_from_slice(format!("bf8-k28-payload-item-{i:07}").as_bytes());
        offs28.push(flat28.len() as u32);
    }
    assert_eq!(bf8.insert_flat_batch(&flat28, &offs28), 24);
    assert_eq!(bf8.contains_flat_batch(&flat28, &offs28), vec![true; 24]);
    let mut flat32: Vec<u8> = Vec::with_capacity(24 * 32);
    let mut offs32: Vec<u32> = vec![0];
    for i in 0..24_u32 {
        flat32.extend_from_slice(format!("bf8-k32-payload-long-item-{i:06}").as_bytes());
        offs32.push(flat32.len() as u32);
    }
    assert_eq!(bf8.insert_flat_batch(&flat32, &offs32), 24);
    assert_eq!(bf8.contains_flat_batch(&flat32, &offs32), vec![true; 24]);
}

#[test]
fn test_round58_counting_l2_short_9_to_16_and_large_half_count_coverage() {
    let mut cbf_small: CountingBloomFilter = CountingBloomFilter::with_slots(4_096, 5);
    let keys_owned: Vec<String> = (0..43_u32).map(|i: u32| format!("key12_{i:06}")).collect();
    let key_refs: Vec<&[u8]> = keys_owned.iter().map(String::as_bytes).collect();
    for &k in &key_refs[..20] {
        cbf_small.insert(k);
    }
    let mut out_small: Vec<bool> = Vec::new();
    cbf_small.contains_batch_into(&key_refs, &mut out_small);
    assert_eq!(out_small.len(), 43);
    for (idx, &hit) in out_small.iter().enumerate() {
        assert_eq!(hit, cbf_small.contains(key_refs[idx]));
    }
    let mut cbf_large: CountingBloomFilter = CountingBloomFilter::with_slots(2_621_440, 5);
    for &k in &key_refs[..20] {
        cbf_large.insert(k);
    }
    let mut out_large: Vec<bool> = Vec::new();
    cbf_large.contains_batch_into(&key_refs, &mut out_large);
    assert_eq!(out_large.len(), 43);
    for (idx, &hit) in out_large.iter().enumerate() {
        assert_eq!(hit, cbf_large.contains(key_refs[idx]));
    }
}

#[test]
fn test_round71_blocked_contains_batch_mixed_half_and_wide_coverage() {
    let owned: Vec<String> = (0..40_usize)
        .map(|i: usize| match i % 4 {
            0 => format!("s{i}"),
            1 => format!("len12-k-{i:04}"),
            2 => format!("twenty-eight-byte-key-{i:06}"),
            _ => format!("forty-byte-mixed-bloom-filter-key-{i:06}"),
        })
        .collect();
    let refs: Vec<&[u8]> = owned.iter().map(String::as_bytes).collect();
    for k_hashes in [7_u32, 12_u32] {
        let mut bf: BlockedBloomFilter = BlockedBloomFilter::with_blocks(64, k_hashes);
        let added: usize = bf.insert_batch(&refs[..24]);
        assert_eq!(added, 24);
        let mut out: Vec<bool> = Vec::new();
        bf.contains_batch_into(&refs, &mut out);
        assert_eq!(out.len(), refs.len());
        for (idx, &item) in refs.iter().enumerate() {
            assert_eq!(out[idx], bf.contains(item));
        }
    }
}

#[test]
fn test_round76_hll_and_counting_batch_tail_coverage() {
    let owned: Vec<String> = (0..19_usize)
        .map(|i: usize| format!("tail-batch-key-{i:04}"))
        .collect();
    let refs: Vec<&[u8]> = owned.iter().map(String::as_bytes).collect();
    let mut hll_batch: HyperLogLog = HyperLogLog::new(10);
    let mut hll_ref: HyperLogLog = HyperLogLog::new(10);
    hll_batch.insert_batch(&refs);
    hll_batch.insert_batch(&refs);
    for &item in &refs {
        hll_ref.insert(item);
    }
    assert_eq!(hll_batch, hll_ref);
    let mut cbf_batch: CountingBloomFilter = CountingBloomFilter::with_slots(256, 5);
    cbf_batch.insert_batch(&refs);
    for &item in &refs {
        assert!(cbf_batch.contains(item));
    }
}

#[test]
fn test_round83_hll_uniform_batch_and_counting_neon_coverage() {
    let mut keys_20: Vec<String> = (0..40_usize)
        .map(|i: usize| format!("key-len-20-item-{:04}", i % 8))
        .collect();
    let refs_20: Vec<&[u8]> = keys_20.iter().map(String::as_bytes).collect();
    let mut hll_20: HyperLogLog = HyperLogLog::new(10);
    let mut hll_20_ref: HyperLogLog = HyperLogLog::new(10);
    hll_20.insert_batch(&refs_20);
    for &k in &refs_20 {
        hll_20_ref.insert(k);
    }
    assert_eq!(hll_20, hll_20_ref);
    keys_20[21] = "short".to_string();
    let refs_20_mix: Vec<&[u8]> = keys_20.iter().map(String::as_bytes).collect();
    let mut hll_20_mix: HyperLogLog = HyperLogLog::new(10);
    let mut hll_20_mix_ref: HyperLogLog = HyperLogLog::new(10);
    hll_20_mix.insert_batch(&refs_20_mix);
    for &k in &refs_20_mix {
        hll_20_mix_ref.insert(k);
    }
    assert_eq!(hll_20_mix, hll_20_mix_ref);
    let mut keys_12: Vec<String> = (0..40_usize)
        .map(|i: usize| format!("k12-item{:04}", i % 8))
        .collect();
    let refs_12: Vec<&[u8]> = keys_12.iter().map(String::as_bytes).collect();
    let mut hll_12: HyperLogLog = HyperLogLog::new(10);
    let mut hll_12_ref: HyperLogLog = HyperLogLog::new(10);
    hll_12.insert_batch(&refs_12);
    for &k in &refs_12 {
        hll_12_ref.insert(k);
    }
    assert_eq!(hll_12, hll_12_ref);
    keys_12[21] = "s".to_string();
    let refs_12_mix: Vec<&[u8]> = keys_12.iter().map(String::as_bytes).collect();
    let mut hll_12_mix: HyperLogLog = HyperLogLog::new(10);
    let mut hll_12_mix_ref: HyperLogLog = HyperLogLog::new(10);
    hll_12_mix.insert_batch(&refs_12_mix);
    for &k in &refs_12_mix {
        hll_12_mix_ref.insert(k);
    }
    assert_eq!(hll_12_mix, hll_12_mix_ref);
    let short_keys: Vec<String> = (0..40_usize).map(|i: usize| format!("k{i:02}")).collect();
    let short_refs: Vec<&[u8]> = short_keys.iter().map(String::as_bytes).collect();
    let mut hll_short: HyperLogLog = HyperLogLog::new(10);
    let mut hll_short_ref: HyperLogLog = HyperLogLog::new(10);
    hll_short.insert_batch(&short_refs);
    for &k in &short_refs {
        hll_short_ref.insert(k);
    }
    assert_eq!(hll_short, hll_short_ref);
    let mut cbf: CountingBloomFilter = CountingBloomFilter::with_slots(512, 6);
    assert!(!cbf.remove(b"absent-key"));
    for _ in 0..16_usize {
        cbf.insert(b"sat-key");
    }
    assert_eq!(cbf.estimate_count(b"sat-key"), 15);
    assert!(cbf.remove(b"sat-key"));
    assert_eq!(cbf.estimate_count(b"sat-key"), 15);
    cbf.insert(b"normal-key");
    cbf.insert(b"normal-key");
    assert_eq!(cbf.estimate_count(b"normal-key"), 2);
    assert!(cbf.remove(b"normal-key"));
    assert_eq!(cbf.estimate_count(b"normal-key"), 1);
    let mut bf: BlockedBloomFilter = BlockedBloomFilter::with_blocks(24, 4);
    for i in 0..200_usize {
        let key: String = format!("bf-key-{i}");
        let _: bool = bf.insert(key.as_bytes());
    }
    assert!(bf.count_ones() > 0);
}

#[test]
fn test_round92_hll_estimate_fixed_point_lut_and_high_registers() {
    let regs_low: [u8; 16] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
    let hll_low: HyperLogLog = HyperLogLog::from_registers(4, &regs_low).unwrap();
    let est_low: f64 = hll_low.estimate();
    let mut sum_low: f64 = 0.0;
    for &r in &regs_low {
        sum_low += 2.0_f64.powi(-i32::from(r));
    }
    let raw_low: f64 = 0.673 * 16.0 * 16.0 / sum_low;
    assert!((est_low - raw_low).abs() < 1e-9);
    let mut regs_mid: [u8; 32] = [0u8; 32];
    for (i, slot) in regs_mid.iter_mut().enumerate() {
        *slot = (i as u8) % 32;
    }
    let hll_mid: HyperLogLog = HyperLogLog::from_registers(5, &regs_mid).unwrap();
    let mut sum_mid: f64 = 0.0;
    for &r in &regs_mid {
        sum_mid += 2.0_f64.powi(-i32::from(r));
    }
    let exp_mid: f64 = 0.697 * 32.0 * 32.0 / sum_mid;
    assert!((hll_mid.estimate() - exp_mid).abs() < 1e-6);
    let mut regs_hi: [u8; 64] = [20u8; 64];
    regs_hi[0] = 32;
    regs_hi[1] = 48;
    regs_hi[2] = 64;
    regs_hi[3] = 75;
    regs_hi[4] = 5;
    let hll_hi: HyperLogLog = HyperLogLog::from_registers(6, &regs_hi).unwrap();
    let mut sum_hi: f64 = 0.0;
    for &r in &regs_hi {
        sum_hi += 2.0_f64.powi(-i32::from(r.min(64)));
    }
    let exp_hi: f64 = 0.709 * 64.0 * 64.0 / sum_hi;
    assert!((hll_hi.estimate() - exp_hi).abs() < 1e-3);
}

#[test]
fn test_round94_blocked_flat_batch_stride_and_var_neon_aes_coverage() {
    for &stride in &[5usize, 8, 12, 24, 32, 40] {
        for &count in &[37usize, 43] {
            let mut data: Vec<u8> = b"HDR".to_vec();
            let mut offsets: Vec<u32> = vec![3];
            let mut items: Vec<Vec<u8>> = Vec::with_capacity(count);
            for i in 0..count {
                let mut key: Vec<u8> = Vec::with_capacity(stride);
                for b in 0..stride {
                    key.push(b'a' + (((i * 7 + b * 3) % 26) as u8));
                }
                data.extend_from_slice(&key);
                offsets.push(data.len() as u32);
                items.push(key);
            }
            let mut bf_flat: BlockedBloomFilter = BlockedBloomFilter::with_blocks(64, 7);
            let mut bf_ref: BlockedBloomFilter = BlockedBloomFilter::with_blocks(64, 7);
            let added_flat: usize = bf_flat.insert_flat_batch(&data, &offsets);
            let mut added_ref: usize = 0;
            for item in &items {
                added_ref += usize::from(bf_ref.insert(item));
            }
            assert_eq!(added_flat, added_ref);
            assert_eq!(bf_flat.to_bytes(), bf_ref.to_bytes());
            assert_eq!(bf_flat.insert_flat_batch(&data, &offsets), 0);
            if stride == 24 && count == 37 {
                let mut bf_wide: BlockedBloomFilter = BlockedBloomFilter::with_blocks(64, 12);
                let mut bf_wide_ref: BlockedBloomFilter = BlockedBloomFilter::with_blocks(64, 12);
                let added_wide: usize = bf_wide.insert_flat_batch(&data, &offsets);
                let mut added_wide_ref: usize = 0;
                for item in &items {
                    added_wide_ref += usize::from(bf_wide_ref.insert(item));
                }
                assert_eq!(added_wide, added_wide_ref);
                assert_eq!(bf_wide.to_bytes(), bf_wide_ref.to_bytes());
            }
        }
    }
    let mut var_data: Vec<u8> = Vec::new();
    let mut var_offs: Vec<u32> = vec![0];
    let mut var_items: Vec<Vec<u8>> = Vec::new();
    for i in 0..37usize {
        let len: usize = 6 + (i % 29);
        let item: Vec<u8> = (0..len)
            .map(|b: usize| b'A' + (((i * 5 + b * 11) % 26) as u8))
            .collect();
        var_data.extend_from_slice(&item);
        var_offs.push(var_data.len() as u32);
        var_items.push(item);
    }
    let mut bf_var: BlockedBloomFilter = BlockedBloomFilter::with_blocks(64, 6);
    let mut bf_var_ref: BlockedBloomFilter = BlockedBloomFilter::with_blocks(64, 6);
    let added_var: usize = bf_var.insert_flat_batch(&var_data, &var_offs);
    let mut added_var_ref: usize = 0;
    for item in &var_items {
        added_var_ref += usize::from(bf_var_ref.insert(item));
    }
    assert_eq!(added_var, added_var_ref);
    assert_eq!(bf_var.to_bytes(), bf_var_ref.to_bytes());
    assert_eq!(bf_var.insert_flat_batch(&var_data, &var_offs), 0);
}

#[test]
fn test_round97_contains_flat_batch_neon_aes_and_large_parity() {
    fn make_fixed(n: usize, stride: usize, seed: u8) -> (Vec<u8>, Vec<u32>, Vec<Vec<u8>>) {
        let mut data: Vec<u8> = Vec::with_capacity(n * stride);
        let mut offs: Vec<u32> = Vec::with_capacity(n + 1);
        let mut items: Vec<Vec<u8>> = Vec::with_capacity(n);
        offs.push(0);
        for i in 0..n {
            let item: Vec<u8> = (0..stride)
                .map(|b: usize| seed.wrapping_add(((i * 13 + b * 7) & 0xFF) as u8))
                .collect();
            data.extend_from_slice(&item);
            offs.push(data.len() as u32);
            items.push(item);
        }
        (data, offs, items)
    }
    let mut out: Vec<bool> = Vec::new();
    for k in [7u32, 8u32, 9u32] {
        for stride in [4usize, 8usize, 16usize, 24usize, 28usize, 32usize, 40usize] {
            let (data, offs, items): (Vec<u8>, Vec<u32>, Vec<Vec<u8>>) =
                make_fixed(37, stride, (k as u8).wrapping_mul(17));
            let mut bf: BlockedBloomFilter = BlockedBloomFilter::with_blocks(64, k);
            let _: usize = bf.insert_flat_batch(&data, &offs[..19]);
            bf.contains_flat_batch_into(&data, &offs, &mut out);
            assert_eq!(out.len(), items.len());
            for (idx, item) in items.iter().enumerate() {
                assert_eq!(out[idx], bf.contains(item));
            }
            bf.contains_flat_batch_into(&data, &offs[..4], &mut out);
            assert_eq!(out.len(), 3);
            for (idx, item) in items[..3].iter().enumerate() {
                assert_eq!(out[idx], bf.contains(item));
            }
        }
    }
    let mut bf_large: BlockedBloomFilter = BlockedBloomFilter::with_blocks(80_000, 7);
    for stride in [8usize, 16usize, 24usize, 32usize] {
        let (data, offs, items): (Vec<u8>, Vec<u32>, Vec<Vec<u8>>) =
            make_fixed(37, stride, (stride as u8).wrapping_mul(3));
        let _: usize = bf_large.insert_flat_batch(&data, &offs[..19]);
        bf_large.contains_flat_batch_into(&data, &offs, &mut out);
        assert_eq!(out.len(), items.len());
        for (idx, item) in items.iter().enumerate() {
            assert_eq!(out[idx], bf_large.contains(item));
        }
    }
    let mut var_data: Vec<u8> = Vec::new();
    let mut var_offs: Vec<u32> = vec![0];
    let mut var_items: Vec<Vec<u8>> = Vec::new();
    for i in 0..37usize {
        let len: usize = 5 + (i % 31);
        let item: Vec<u8> = (0..len)
            .map(|b: usize| ((i * 19 + b * 3) & 0xFF) as u8)
            .collect();
        var_data.extend_from_slice(&item);
        var_offs.push(var_data.len() as u32);
        var_items.push(item);
    }
    let mut bf_var: BlockedBloomFilter = BlockedBloomFilter::with_blocks(64, 7);
    let _: usize = bf_var.insert_flat_batch(&var_data, &var_offs[..19]);
    bf_var.contains_flat_batch_into(&var_data, &var_offs, &mut out);
    assert_eq!(out.len(), var_items.len());
    for (idx, item) in var_items.iter().enumerate() {
        assert_eq!(out[idx], bf_var.contains(item));
    }
    let (d16, o16, _): (Vec<u8>, Vec<u32>, Vec<Vec<u8>>) = make_fixed(37, 16, 99);
    let owned: Vec<Vec<u8>> = (0..37usize)
        .map(|i: usize| d16[o16[i] as usize..o16[i + 1] as usize].to_vec())
        .collect();
    let mut bf_half: BlockedBloomFilter = BlockedBloomFilter::with_blocks(64, 7);
    let mut bf_half_ref: BlockedBloomFilter = BlockedBloomFilter::with_blocks(64, 7);
    let refs: Vec<&[u8]> = owned.iter().map(|v: &Vec<u8>| v.as_slice()).collect();
    let added: usize = bf_half.insert_batch(&refs);
    let mut ref_added: usize = 0;
    for s in &refs {
        ref_added += usize::from(bf_half_ref.insert(s));
    }
    assert_eq!(added, ref_added);
    assert_eq!(bf_half.to_bytes(), bf_half_ref.to_bytes());
}

#[test]
fn test_round100_blocked_bloom_fixed_len_dispatch_and_generic_paths() {
    let mut out: Vec<bool> = Vec::new();
    let bf_empty: BlockedBloomFilter = BlockedBloomFilter::with_blocks(64, 7);
    let empty_items: &[[u8; 16]] = &[];
    bf_empty.contains_batch_fixed_len(empty_items, &mut out);
    assert!(out.is_empty());

    let mut bf_small: BlockedBloomFilter = BlockedBloomFilter::with_blocks(64, 7);
    let keys4: Vec<[u8; 4]> = (0..45u32).map(|i: u32| i.to_le_bytes()).collect();
    for k in &keys4[..23] {
        let _: bool = bf_small.insert(k);
    }
    bf_small.contains_batch_fixed_len(&keys4, &mut out);
    assert_eq!(out.len(), keys4.len());
    for (idx, k) in keys4.iter().enumerate() {
        assert_eq!(out[idx], bf_small.contains(k));
    }

    let keys16: Vec<[u8; 16]> = (0..45u128)
        .map(|i: u128| i.wrapping_mul(0x9E37_79B9_7F4A_7C15).to_le_bytes())
        .collect();
    for k in &keys16[..23] {
        let _: bool = bf_small.insert(k);
    }
    bf_small.contains_batch_fixed_len(&keys16[..5], &mut out);
    assert_eq!(out.len(), 5);
    for (idx, k) in keys16[..5].iter().enumerate() {
        assert_eq!(out[idx], bf_small.contains(k));
    }
    bf_small.contains_batch_fixed_len(&keys16, &mut out);
    assert_eq!(out.len(), keys16.len());
    for (idx, k) in keys16.iter().enumerate() {
        assert_eq!(out[idx], bf_small.contains(k));
    }

    let mut bf_wide: BlockedBloomFilter = BlockedBloomFilter::with_blocks(64, 10);
    for k in &keys16[..23] {
        let _: bool = bf_wide.insert(k);
    }
    bf_wide.contains_batch_fixed_len(&keys16, &mut out);
    assert_eq!(out.len(), keys16.len());
    for (idx, k) in keys16.iter().enumerate() {
        assert_eq!(out[idx], bf_wide.contains(k));
    }

    let mut bf_mid: BlockedBloomFilter = BlockedBloomFilter::with_blocks(10_000, 7);
    for k in &keys4[..23] {
        let _: bool = bf_mid.insert(k);
    }
    bf_mid.contains_batch_fixed_len(&keys4, &mut out);
    assert_eq!(out.len(), keys4.len());
    for (idx, k) in keys4.iter().enumerate() {
        assert_eq!(out[idx], bf_mid.contains(k));
    }

    let mut bf_large: BlockedBloomFilter = BlockedBloomFilter::with_blocks(70_000, 7);
    let keys24: Vec<[u8; 24]> = (0..45usize)
        .map(|i: usize| {
            let mut buf: [u8; 24] = [0u8; 24];
            let v: u64 = (i as u64).wrapping_mul(0xD1B5_4A32_D192_ED03);
            buf[..8].copy_from_slice(&v.to_le_bytes());
            buf[8..16].copy_from_slice(&v.rotate_left(17).to_le_bytes());
            buf[16..24].copy_from_slice(&v.rotate_left(39).to_le_bytes());
            buf
        })
        .collect();
    for k in &keys24[..23] {
        let _: bool = bf_large.insert(k);
    }
    bf_large.contains_batch_fixed_len(&keys24, &mut out);
    assert_eq!(out.len(), keys24.len());
    for (idx, k) in keys24.iter().enumerate() {
        assert_eq!(out[idx], bf_large.contains(k));
    }
}

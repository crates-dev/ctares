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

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

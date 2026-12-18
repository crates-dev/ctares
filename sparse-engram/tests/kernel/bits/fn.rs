use super::*;

#[test]
fn inverted_bit_index_inserts_queries_removes_and_clears() {
    let mut index: InvertedBitIndex = InvertedBitIndex::with_width(64);
    let base_ram: usize = index.estimated_ram_bytes();
    let a: Sdr = Sdr::from_bits(64, vec![1, 5, 10, 20]).unwrap();
    let b: Sdr = Sdr::from_bits(64, vec![1, 5, 30, 40]).unwrap();
    let c: Sdr = Sdr::from_bits(64, vec![1, 10, 20, 50]).unwrap();
    let wrong_width: Sdr = Sdr::from_bits(32, vec![1, 5]).unwrap();
    index.insert(10, &a);
    index.insert(10, &a);
    index.insert(2, &b);
    index.insert(2, &b);
    index.insert(5, &c);
    index.insert(99, &wrong_width);
    let query: Sdr = Sdr::from_bits(64, vec![1, 5, 10, 20]).unwrap();
    let hits: Vec<BitOverlap> = index.query_overlaps(&query);
    assert_eq!(
        hits,
        vec![
            BitOverlap::new(10, 4),
            BitOverlap::new(5, 3),
            BitOverlap::new(2, 2),
        ]
    );
    let tie_query: Sdr = Sdr::from_bits(64, vec![1, 20]).unwrap();
    let tie_hits: Vec<BitOverlap> = index.query_overlaps(&tie_query);
    assert_eq!(
        tie_hits,
        vec![
            BitOverlap::new(5, 2),
            BitOverlap::new(10, 2),
            BitOverlap::new(2, 1),
        ]
    );
    assert!(index.query_overlaps(&wrong_width).is_empty());
    assert!(index.query_overlaps(&Sdr::empty(64)).is_empty());
    assert!(index.estimated_ram_bytes() > base_ram);
    index.remove(10, &a);
    index.remove(777, &a);
    index.remove(2, &wrong_width);
    let after_remove: Vec<BitOverlap> = index.query_overlaps(&query);
    assert_eq!(
        after_remove,
        vec![BitOverlap::new(5, 3), BitOverlap::new(2, 2)]
    );
    index.clear();
    assert!(index.query_overlaps(&query).is_empty());
}

#[test]
fn inverted_bit_index_matches_across_dense_heap_and_sparse_paths() {
    let mut index: InvertedBitIndex = InvertedBitIndex::with_width(64);
    let shared: Sdr = Sdr::from_bits(64, vec![0, 1, 2, 3]).unwrap();
    let partial: Sdr = Sdr::from_bits(64, vec![0, 1, 4, 5]).unwrap();
    for id in 0..200_u32 {
        index.insert(id, &partial);
    }
    index.insert(500, &shared);
    let stack_hits: Vec<BitOverlap> = index.query_overlaps_min(&shared, 3);
    assert_eq!(stack_hits, vec![BitOverlap::new(500, 4)]);
    index.insert(3_000, &shared);
    let heap_hits: Vec<BitOverlap> = index.query_overlaps_min(&shared, 3);
    assert_eq!(
        heap_hits,
        vec![BitOverlap::new(500, 4), BitOverlap::new(3_000, 4)]
    );
    index.insert(25_000, &shared);
    let sparse_hits: Vec<BitOverlap> = index.query_overlaps_min(&shared, 3);
    assert_eq!(
        sparse_hits,
        vec![
            BitOverlap::new(500, 4),
            BitOverlap::new(3_000, 4),
            BitOverlap::new(25_000, 4),
        ]
    );
    assert!(index.query_overlaps_min(&shared, 5).is_empty());
    let all_hits: Vec<BitOverlap> = index.query_overlaps(&shared);
    assert_eq!(all_hits.len(), 203);
    assert_eq!(all_hits[0], BitOverlap::new(500, 4));
    assert_eq!(all_hits[3], BitOverlap::new(0, 2));
}

#[test]
fn inverted_bit_index_falls_back_to_sparse_when_ratio_exceeded() {
    let mut index: InvertedBitIndex = InvertedBitIndex::with_width(16);
    let pair: Sdr = Sdr::from_bits(16, vec![0, 1]).unwrap();
    for id in 0..80_u32 {
        index.insert(id, &pair);
    }
    index.insert(10_000, &pair);
    let hits: Vec<BitOverlap> = index.query_overlaps_min(&pair, 2);
    assert_eq!(hits.len(), 81);
    assert_eq!(hits[0], BitOverlap::new(0, 2));
    assert_eq!(hits[80], BitOverlap::new(10_000, 2));
}

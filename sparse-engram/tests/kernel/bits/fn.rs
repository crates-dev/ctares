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

#[test]
fn inverted_bit_index_covers_heap_u8_u16_and_bucket_sort() {
    let mut index: InvertedBitIndex = InvertedBitIndex::with_width(64);
    let partial: Sdr = Sdr::from_bits(64, vec![0, 1]).unwrap();
    let full: Sdr = Sdr::from_bits(64, vec![0, 1, 2, 3]).unwrap();
    for id in 0..200_u32 {
        index.insert(id, &partial);
    }
    index.insert(5_000, &full);
    assert!(index.query_overlaps_min(&full, 4).len() == 1);
    assert!(
        index
            .query_overlaps_min(&Sdr::from_bits(64, vec![0, 1, 10, 11]).unwrap(), 3)
            .is_empty()
    );
    let all: Vec<BitOverlap> = index.query_overlaps_min(&full, 2);
    assert_eq!(all.len(), 201);
    assert_eq!(all[0], BitOverlap::new(5_000, 4));
    assert_eq!(all[1], BitOverlap::new(0, 2));
    let mut wide_index: InvertedBitIndex = InvertedBitIndex::with_width(300);
    let wide_bits: Vec<u16> = (0..260_u16).collect();
    let wide_sdr: Sdr = Sdr::from_bits(300, wide_bits).unwrap();
    let wide_half: Sdr = Sdr::from_bits(300, (0..130_u16).collect()).unwrap();
    wide_index.insert(1, &wide_half);
    wide_index.insert(2, &wide_sdr);
    let wide_hits: Vec<BitOverlap> = wide_index.query_overlaps_min(&wide_sdr, 1);
    assert_eq!(
        wide_hits,
        vec![BitOverlap::new(2, 260), BitOverlap::new(1, 130)]
    );
    assert!(wide_index.query_overlaps_min(&wide_sdr, 260).len() == 1);
    let wide_miss: Sdr = Sdr::from_bits(300, (0..260_u16).collect()).unwrap();
    let mut wide_only_half: InvertedBitIndex = InvertedBitIndex::with_width(300);
    wide_only_half.insert(1, &wide_half);
    assert!(
        wide_only_half
            .query_overlaps_min(&wide_miss, 200)
            .is_empty()
    );
    let mut sparse_wide: InvertedBitIndex = InvertedBitIndex::with_width(300);
    let wide_small: Sdr = Sdr::from_bits(300, vec![0]).unwrap();
    sparse_wide.insert(20_000, &wide_small);
    sparse_wide.insert(20_001, &wide_sdr);
    let sw_hits: Vec<BitOverlap> = sparse_wide.query_overlaps_min(&wide_sdr, 1);
    assert_eq!(
        sw_hits,
        vec![BitOverlap::new(20_001, 260), BitOverlap::new(20_000, 1)]
    );
    let mut small_idx: InvertedBitIndex = InvertedBitIndex::with_width(64);
    let noise: Sdr = Sdr::from_bits(64, vec![0]).unwrap();
    let mid: Sdr = Sdr::from_bits(64, vec![0, 1]).unwrap();
    let high: Sdr = Sdr::from_bits(64, vec![0, 1, 2, 3]).unwrap();
    for id in 0..200_u32 {
        small_idx.insert(id, &noise);
    }
    small_idx.insert(500, &high);
    small_idx.insert(501, &mid);
    small_idx.insert(499, &mid);
    let small_hits: Vec<BitOverlap> = small_idx.query_overlaps_min(&high, 2);
    assert_eq!(
        small_hits,
        vec![
            BitOverlap::new(500, 4),
            BitOverlap::new(499, 2),
            BitOverlap::new(501, 2),
        ]
    );
    assert!(small_idx.query_overlaps_min(&high, 300).is_empty());
    let bucket_hits: Vec<BitOverlap> = small_idx.query_overlaps_min(&high, 1);
    assert_eq!(bucket_hits.len(), 203);
    assert_eq!(bucket_hits[0], BitOverlap::new(500, 4));
    assert_eq!(bucket_hits[1], BitOverlap::new(499, 2));
    assert_eq!(bucket_hits[2], BitOverlap::new(501, 2));
}

#[test]
fn index_dense_u16_below_threshold_returns_empty() {
    let mut index: InvertedBitIndex = InvertedBitIndex::with_width(512);
    let doc: Sdr = Sdr::from_bits(512, (0..100_u16).collect()).unwrap();
    let query: Sdr = Sdr::from_bits(512, (0..300_u16).collect()).unwrap();
    for id in 0..8_u32 {
        index.insert(id, &doc);
    }
    assert!(index.query_overlaps_min(&query, 200).is_empty());
}

#[test]
fn index_tracks_revision_logical_equality_and_heap_dense_scratch() {
    let mut idx_a: InvertedBitIndex = InvertedBitIndex::with_width(64);
    let idx_b: InvertedBitIndex = InvertedBitIndex::with_width(64);
    let pat: Sdr = Sdr::from_bits(64, vec![0, 1, 2, 3]).unwrap();
    let empty: Sdr = Sdr::empty(64);
    let wrong: Sdr = Sdr::from_bits(32, vec![0, 1]).unwrap();
    assert_eq!((idx_a.get_revision(), idx_a.get_item_count()), (0, 0));
    idx_a.insert(1, &wrong);
    idx_a.insert(1, &empty);
    assert_eq!((idx_a.get_revision(), idx_a.get_item_count()), (0, 0));
    idx_a.insert(1, &pat);
    idx_a.insert(1, &pat);
    assert_eq!((idx_a.get_revision(), idx_a.get_item_count()), (1, 1));
    assert_ne!(idx_a, idx_b);
    idx_a.remove(1, &wrong);
    idx_a.remove(1, &empty);
    idx_a.remove(99, &pat);
    assert_eq!((idx_a.get_revision(), idx_a.get_item_count()), (1, 1));
    idx_a.remove(1, &pat);
    assert_eq!((idx_a.get_revision(), idx_a.get_item_count()), (2, 0));
    assert_eq!(idx_a, idx_b);
    idx_a.clear();
    assert_eq!((idx_a.get_revision(), idx_a.get_item_count()), (2, 0));
    assert_eq!(idx_a, idx_b);
    let b0: Sdr = Sdr::from_bits(64, vec![0]).unwrap();
    let b1: Sdr = Sdr::from_bits(64, vec![1]).unwrap();
    let b01: Sdr = Sdr::from_bits(64, vec![0, 1]).unwrap();
    idx_a.insert(1, &b0);
    idx_a.insert(1, &b1);
    assert_eq!(idx_a.get_item_count(), 1);
    idx_a.remove(1, &b01);
    assert_eq!(idx_a.get_item_count(), 0);
    idx_a.insert(2, &b01);
    idx_a.remove(2, &b0);
    assert_eq!(idx_a.get_item_count(), 1);
    let rev_before_clear: u64 = idx_a.get_revision();
    idx_a.clear();
    assert_eq!(
        (idx_a.get_revision(), idx_a.get_item_count()),
        (rev_before_clear + 1, 0)
    );
    assert_eq!(idx_a, idx_b);
    assert_ne!(idx_a, InvertedBitIndex::with_width(32));
    let mut big: InvertedBitIndex = InvertedBitIndex::with_width(64);
    let rare: Sdr = Sdr::from_bits(64, vec![0, 1, 2, 3, 4]).unwrap();
    for id in 0..200_u32 {
        big.insert(id, &pat);
    }
    big.insert(20_000, &rare);
    assert_eq!(big.get_item_count(), 201);
    let heap_one: Vec<BitOverlap> = big.query_overlaps_min(&rare, 5);
    assert_eq!(heap_one, vec![BitOverlap::new(20_000, 5)]);
    let policy: DispatchPolicy = DispatchPolicy::new();
    let heap_batch: Vec<Vec<BitOverlap>> =
        big.query_overlaps_batch(&[&rare, &pat], 4, &policy, None);
    assert_eq!(heap_batch[0].len(), 201);
    assert_eq!(heap_batch[0][0], BitOverlap::new(20_000, 5));
    assert_eq!(heap_batch[1].len(), 201);
    assert_eq!(heap_batch[1][200], BitOverlap::new(20_000, 4));
    big.insert(1_100_000, &rare);
    let sparse_far: Vec<BitOverlap> = big.query_overlaps_min(&rare, 5);
    assert_eq!(
        sparse_far,
        vec![BitOverlap::new(20_000, 5), BitOverlap::new(1_100_000, 5)]
    );
    let mut wide_ratio: InvertedBitIndex = InvertedBitIndex::with_width(300);
    let wide_doc: Sdr = Sdr::from_bits(300, (0..130_u16).collect()).unwrap();
    let wide_q: Sdr = Sdr::from_bits(300, (0..260_u16).collect()).unwrap();
    wide_ratio.insert(10_000, &wide_doc);
    assert_eq!(
        wide_ratio.query_overlaps_min(&wide_q, 1),
        vec![BitOverlap::new(10_000, 130)]
    );
}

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

#[test]
fn inverted_index_instance_id_overflow_degrees_top_k_and_sparse_scratch() {
    let empty_default: InvertedBitIndex = InvertedBitIndex::default();
    let idx_a: InvertedBitIndex = InvertedBitIndex::with_width(64);
    let idx_clone: InvertedBitIndex = idx_a.clone();
    assert_eq!(empty_default.get_width(), 0);
    assert_eq!(idx_a, idx_clone);
    assert_ne!(idx_a.get_instance_id(), idx_clone.get_instance_id());
    assert_ne!(empty_default.get_instance_id(), idx_a.get_instance_id());
    let mut ovf: InvertedBitIndex = InvertedBitIndex::with_width(64);
    let b0: Sdr = Sdr::from_bits(64, vec![0, 1]).unwrap();
    let b2: Sdr = Sdr::from_bits(64, vec![2, 3]).unwrap();
    let b02: Sdr = Sdr::from_bits(64, vec![0, 1, 2, 3]).unwrap();
    let high_id: u32 = 2_000_000;
    ovf.insert(high_id, &b0);
    assert_eq!(ovf.get_item_count(), 1);
    ovf.insert(high_id, &b2);
    assert_eq!(ovf.get_item_count(), 1);
    assert!(ovf.estimated_ram_bytes() > 0);
    ovf.remove(high_id, &b0);
    assert_eq!(ovf.get_item_count(), 1);
    ovf.remove(high_id, &b2);
    assert_eq!(ovf.get_item_count(), 0);
    ovf.insert(high_id, &b02);
    assert_eq!(ovf.query_top_k_min(&b02, 1, 0), Vec::new());
    assert_eq!(
        ovf.query_top_k_min(&b02, 2, 1),
        vec![BitOverlap::new(high_id, 4)]
    );
    ovf.clear();
    assert_eq!(ovf.get_item_count(), 0);
    let mut top_idx: InvertedBitIndex = InvertedBitIndex::with_width(64);
    let pat_lo: Sdr = Sdr::from_bits(64, vec![0, 1]).unwrap();
    let pat_mid: Sdr = Sdr::from_bits(64, vec![0, 1, 2]).unwrap();
    let pat_hi: Sdr = Sdr::from_bits(64, vec![0, 1, 2, 3]).unwrap();
    for id in 0..80_u32 {
        top_idx.insert(id, &pat_lo);
    }
    for id in 80..95_u32 {
        top_idx.insert(id, &pat_mid);
    }
    for id in 95..100_u32 {
        top_idx.insert(id, &pat_hi);
    }
    let full_hits: Vec<BitOverlap> = top_idx.query_overlaps_min(&pat_hi, 2);
    assert_eq!(full_hits.len(), 100);
    let top_7: Vec<BitOverlap> = top_idx.query_top_k_min(&pat_hi, 2, 7);
    assert_eq!(top_7, full_hits[..7].to_vec());
    let top_all: Vec<BitOverlap> = top_idx.query_top_k_min(&pat_hi, 2, 200);
    assert_eq!(top_all, full_hits);
    let small_hits: Vec<BitOverlap> = top_idx.query_top_k_min(&pat_hi, 3, 4);
    assert_eq!(
        small_hits,
        top_idx.query_overlaps_min(&pat_hi, 3)[..4].to_vec()
    );
    let mut scratch_idx: InvertedBitIndex = InvertedBitIndex::with_width(64);
    let sparse_q: Sdr = Sdr::from_bits(64, vec![10, 11, 12, 13]).unwrap();
    let dense_q: Sdr = Sdr::from_bits(64, vec![0, 1, 2, 3]).unwrap();
    for id in 0..5_000_u32 {
        scratch_idx.insert(id, &dense_q);
    }
    scratch_idx.insert(17_000, &dense_q);
    for id in 19_000..19_800_u32 {
        scratch_idx.insert(id, &sparse_q);
    }
    let cpu_1t: DispatchPolicy = {
        let mut p: DispatchPolicy = DispatchPolicy::cpu_only();
        let _: &mut DispatchPolicy = p.set_max_cpu_threads(1);
        p
    };
    let (batch_res, _): (Vec<Vec<BitOverlap>>, ComputeBackend) = scratch_idx
        .query_top_k_batch_with_backend(&[&sparse_q, &dense_q, &sparse_q], 2, 5, &cpu_1t, None);
    assert_eq!(batch_res[0].len(), 5);
    assert_eq!(batch_res[0][0], BitOverlap::new(19_000, 4));
    assert_eq!(batch_res[1].len(), 5);
    assert_eq!(batch_res[1][0], BitOverlap::new(0, 4));
    assert_eq!(batch_res[2], batch_res[0]);
    assert_eq!(
        scratch_idx
            .query_top_k_batch_with_backend(&[&sparse_q], 2, 0, &cpu_1t, None)
            .0,
        vec![Vec::new()]
    );
    let mut wide_top: InvertedBitIndex = InvertedBitIndex::with_width(300);
    let w_a: Sdr = Sdr::from_bits(300, (0..260_u16).collect()).unwrap();
    let w_b: Sdr = Sdr::from_bits(300, (0..200_u16).collect()).unwrap();
    for id in 0..4_u32 {
        wide_top.insert(id, &w_b);
    }
    wide_top.insert(5, &w_a);
    assert_eq!(
        wide_top.query_top_k_min(&w_a, 100, 2),
        vec![BitOverlap::new(5, 260), BitOverlap::new(0, 200)]
    );
    let sdr_cfg: SdrConfig = SdrConfig::new(64, 8, 8);
    let mut eps: Vec<Episode> = Vec::with_capacity(22);
    for id in 0..17_u32 {
        let mut ep: Episode = Episode::default();
        let _: &mut Episode = ep
            .set_id(id)
            .set_timestamp(u64::from(id) + 1)
            .set_pattern(pat_hi.clone())
            .set_salience_bps(5_000)
            .set_consolidated(true);
        eps.push(ep);
    }
    let mut ep_dense_zero: Episode = Episode::default();
    let _: &mut Episode = ep_dense_zero
        .set_id(17)
        .set_timestamp(18)
        .set_pattern(Sdr::empty(64))
        .set_salience_bps(5_000)
        .set_consolidated(true);
    eps.push(ep_dense_zero);
    let mut ep_dense_tail: Episode = Episode::default();
    let _: &mut Episode = ep_dense_tail
        .set_id(18)
        .set_timestamp(19)
        .set_pattern(pat_hi.clone())
        .set_salience_bps(5_000)
        .set_consolidated(true);
    eps.push(ep_dense_tail);
    let mut ep_dense_oob: Episode = Episode::default();
    let _: &mut Episode = ep_dense_oob
        .set_id(19)
        .set_timestamp(20)
        .set_pattern(Sdr::empty(64))
        .set_salience_bps(5_000)
        .set_consolidated(true);
    eps.push(ep_dense_oob);
    let mut ep_ovf: Episode = Episode::default();
    let _: &mut Episode = ep_ovf
        .set_id(2_000_000)
        .set_timestamp(21)
        .set_pattern(pat_hi)
        .set_salience_bps(5_000)
        .set_consolidated(true);
    eps.push(ep_ovf);
    let mut ep_ovf_empty: Episode = Episode::default();
    let _: &mut Episode = ep_ovf_empty
        .set_id(2_000_001)
        .set_timestamp(22)
        .set_pattern(Sdr::empty(64))
        .set_salience_bps(5_000)
        .set_consolidated(true);
    eps.push(ep_ovf_empty);
    let h_state: HippocampusState = HippocampusState::new(2_000_002, eps);
    let mut hippo: Hippocampus =
        Hippocampus::from_state(sdr_cfg, HippocampusConfig::default(), h_state).unwrap();
    assert_eq!(hippo.prune_consolidated(true), 22);
    assert_eq!(hippo.stats().get_episode_count(), 0);
}

#[test]
fn inverted_bit_index_round71_dense_top_k_and_tail_coverage() {
    let mut idx_large_k: InvertedBitIndex = InvertedBitIndex::with_width(64);
    let p_lo: Sdr = Sdr::from_bits(64, vec![0, 1]).unwrap();
    let p_mid: Sdr = Sdr::from_bits(64, vec![0, 1, 2]).unwrap();
    let p_hi: Sdr = Sdr::from_bits(64, vec![0, 1, 2, 3]).unwrap();
    for id in 0..50_u32 {
        idx_large_k.insert(id, &p_lo);
    }
    for id in 50..90_u32 {
        idx_large_k.insert(id, &p_mid);
    }
    for id in 90..120_u32 {
        idx_large_k.insert(id, &p_hi);
    }
    let full_120: Vec<BitOverlap> = idx_large_k.query_overlaps_min(&p_hi, 2);
    let top_70: Vec<BitOverlap> = idx_large_k.query_top_k_min(&p_hi, 2, 70);
    assert_eq!(top_70, full_120[..70].to_vec());
    let mut idx_255: InvertedBitIndex = InvertedBitIndex::with_width(300);
    let sdr_255: Sdr = Sdr::from_bits(300, (0..255_u16).collect()).unwrap();
    let sdr_120: Sdr = Sdr::from_bits(300, (0..120_u16).collect()).unwrap();
    for id in 0..10_u32 {
        idx_255.insert(id, &sdr_120);
    }
    idx_255.insert(10, &sdr_255);
    let hits_255: Vec<BitOverlap> = idx_255.query_top_k_min(&sdr_255, 100, 3);
    assert_eq!(hits_255.len(), 3);
    assert_eq!(hits_255[0], BitOverlap::new(10, 255));
    let mut idx_tail: InvertedBitIndex = InvertedBitIndex::with_width(64);
    for id in 0..10_u32 {
        idx_tail.insert(id, &p_lo);
    }
    idx_tail.insert(10, &p_hi);
    let hits_tail: Vec<BitOverlap> = idx_tail.query_top_k_min(&p_hi, 2, 3);
    assert_eq!(
        hits_tail,
        vec![
            BitOverlap::new(10, 4),
            BitOverlap::new(0, 2),
            BitOverlap::new(1, 2),
        ]
    );
    let mut idx_40: InvertedBitIndex = InvertedBitIndex::with_width(64);
    for id in 0..140_u32 {
        idx_40.insert(id, &p_lo);
    }
    for id in 140..144_u32 {
        idx_40.insert(id, &p_mid);
    }
    idx_40.insert(145, &p_hi);
    let hits_40: Vec<BitOverlap> = idx_40.query_top_k_min(&p_hi, 2, 4);
    assert_eq!(
        hits_40,
        vec![
            BitOverlap::new(145, 4),
            BitOverlap::new(140, 3),
            BitOverlap::new(141, 3),
            BitOverlap::new(142, 3),
        ]
    );
}

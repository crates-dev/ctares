use super::*;

#[test]
fn bit_weight_accessors_and_ordering() {
    let mut entry: BitWeight = BitWeight::new(7, 12);
    assert_eq!(entry.get_bit(), 7);
    assert_eq!(entry.get_weight(), 12);
    entry.set_weight(99);
    assert_eq!(entry.get_weight(), 99);
    assert!(BitWeight::new(2, 200) < BitWeight::new(3, 1));
}

#[test]
fn sdr_construction_and_validation() {
    let empty: Sdr = Sdr::empty(64);
    assert_eq!(empty.get_width(), 64);
    assert_eq!(empty.len(), 0);
    assert!(empty.is_empty());
    assert!(!empty.contains(0));
    let valid: Sdr = Sdr::from_bits(64, vec![2, 10, 63]).unwrap();
    assert_eq!(valid.len(), 3);
    assert!(valid.contains(10));
    assert!(!valid.contains(11));
    assert_eq!(
        Sdr::from_bits(64, vec![2, 64]),
        Err(EngramError::BitOutOfRange { bit: 64, width: 64 })
    );
    assert_eq!(
        Sdr::from_bits(64, vec![5, 3]),
        Err(EngramError::UnsortedOrDuplicateBits)
    );
    assert_eq!(
        Sdr::from_bits(64, vec![5, 5]),
        Err(EngramError::UnsortedOrDuplicateBits)
    );
    let sorted: Sdr = Sdr::from_unsorted(64, vec![9, 1, 9, 4, 1]).unwrap();
    assert_eq!(sorted.get_bits().as_slice(), &[1, 4, 9]);
    assert_eq!(
        Sdr::from_unsorted(64, vec![1, 70]),
        Err(EngramError::BitOutOfRange { bit: 70, width: 64 })
    );
}

#[test]
fn sdr_similarity_and_set_operations() {
    let a: Sdr = Sdr::from_bits(64, vec![1, 2, 3, 4]).unwrap();
    let b: Sdr = Sdr::from_bits(64, vec![3, 4, 5, 6, 7, 8]).unwrap();
    let other_w: Sdr = Sdr::from_bits(32, vec![1, 2, 3, 4]).unwrap();
    let empty: Sdr = Sdr::empty(64);
    assert_eq!(a.overlap(&b), 2);
    assert_eq!(a.similarity_bps(&b), 3_333);
    assert_eq!(a.containment_bps(&b), 5_000);
    assert_eq!(b.containment_bps(&a), 3_333);
    assert_eq!(a.jaccard_bps(&b), 2_500);
    assert_eq!(a.similarity_bps(&a), BPS_SCALE);
    assert_eq!(empty.similarity_bps(&empty), 0);
    assert_eq!(empty.containment_bps(&a), 0);
    assert_eq!(empty.jaccard_bps(&empty), 0);
    assert_eq!(a.overlap(&other_w), 0);
    assert_eq!(a.union(&b).get_bits().as_slice(), &[1, 2, 3, 4, 5, 6, 7, 8]);
    assert_eq!(b.union(&a).get_bits().as_slice(), &[1, 2, 3, 4, 5, 6, 7, 8]);
    assert_eq!(a.intersection(&b).get_bits().as_slice(), &[3, 4]);
    assert_eq!(b.intersection(&a).get_bits().as_slice(), &[3, 4]);
    assert_eq!(a.difference(&b).get_bits().as_slice(), &[1, 2]);
    assert_eq!(b.difference(&a).get_bits().as_slice(), &[5, 6, 7, 8]);
    assert!(a.union(&other_w).is_empty());
    assert!(a.intersection(&other_w).is_empty());
    assert!(a.difference(&other_w).is_empty());
}

#[test]
fn sdr_random_block_code_and_sbc_bind_unbind_permute() {
    let mut rng: SeededRng = SeededRng::new(123);
    assert!(Sdr::random_block_code(0, 8, &mut rng).is_err());
    assert!(Sdr::random_block_code(64, 0, &mut rng).is_err());
    assert!(Sdr::random_block_code(65, 8, &mut rng).is_err());
    assert!(Sdr::random_block_code(MAX_SDR_WIDTH + 64, 64, &mut rng).is_err());
    let width: u16 = 512;
    let block_size: u16 = 32;
    let a: Sdr = Sdr::random_block_code(width, block_size, &mut rng).unwrap();
    let b: Sdr = Sdr::random_block_code(width, block_size, &mut rng).unwrap();
    let c: Sdr = Sdr::random_block_code(width, block_size, &mut rng).unwrap();
    assert_eq!(a.len(), 16);
    let bound: Sdr = a.bind(&b, block_size);
    assert_eq!(bound, b.bind(&a, block_size));
    assert_eq!(bound.unbind(&a, block_size), b);
    assert_eq!(bound.unbind(&b, block_size), a);
    let mut a_prime_bits: Vec<u16> = a.get_bits().clone();
    a_prime_bits[..6].copy_from_slice(&c.get_bits()[..6]);
    let a_prime: Sdr = Sdr::from_bits(width, a_prime_bits).unwrap();
    let expected_overlap: u32 = a.overlap(&a_prime);
    assert_eq!(
        a.bind(&b, block_size)
            .overlap(&a_prime.bind(&b, block_size)),
        expected_overlap
    );
    let permuted: Sdr = a.permute_blocks(5, block_size);
    assert_eq!(permuted.permute_blocks(-5, block_size), a);
    assert_eq!(
        a.permute_blocks(-3, block_size)
            .permute_blocks(3, block_size),
        a
    );
    assert_eq!(a.permute_blocks(16, block_size), a);
    assert_eq!(
        a.permute_blocks(i32::MAX, block_size),
        a.permute_blocks(15, block_size)
    );
    assert_eq!(
        a.permute_blocks(i32::MAX, block_size)
            .permute_blocks(1, block_size),
        a
    );
    assert_eq!(a.permute_blocks(i32::MIN, block_size), a);
    let odd: Sdr = Sdr::from_bits(48, vec![2, 19, 41]).unwrap();
    assert_eq!(odd.permute_blocks(i32::MAX, 16), odd.permute_blocks(1, 16));
    assert_eq!(odd.permute_blocks(i32::MIN, 16), odd.permute_blocks(1, 16));
    assert!(a.bind(&b, 0).is_empty());
    assert!(a.unbind(&b, 0).is_empty());
    assert!(a.permute_blocks(1, 0).is_empty());
    assert!(a.permute_blocks(1, 30).is_empty());
    let wrong: Sdr = Sdr::empty(256);
    assert!(a.bind(&wrong, block_size).is_empty());
    assert!(a.unbind(&wrong, block_size).is_empty());
}

#[test]
fn sdr_bundle_blocks_thin_subsample_and_corrupt() {
    let a: Sdr = Sdr::from_bits(16, vec![1, 5, 10, 15]).unwrap();
    let b: Sdr = Sdr::from_bits(16, vec![2, 5, 9, 12]).unwrap();
    let c: Sdr = Sdr::from_bits(16, vec![0, 6, 11, 13]).unwrap();
    let wrong: Sdr = Sdr::from_bits(8, vec![0, 4]).unwrap();
    let bundled: Sdr = Sdr::bundle_blocks(16, 4, &[(&a, 2), (&b, 2), (&c, 0), (&wrong, 10)]);
    assert_eq!(bundled.get_bits().as_slice(), &[1, 5, 9, 12]);
    assert!(Sdr::bundle_blocks(16, 0, &[(&a, 1)]).is_empty());
    assert!(Sdr::bundle_blocks(16, 3, &[(&a, 1)]).is_empty());
    assert!(Sdr::bundle_blocks(16, 4, &[]).is_empty());
    let thinned: Sdr = Sdr::thin_top_w(
        16,
        &[(5, 10), (2, 10), (8, 30), (2, 5), (20, 99), (1, 0)],
        2,
    );
    assert_eq!(thinned.get_bits().as_slice(), &[2, 8]);
    assert!(Sdr::thin_top_w(16, &[(1, 5)], 0).is_empty());
    let mut rng_a: SeededRng = SeededRng::new(7);
    let mut rng_b: SeededRng = SeededRng::new(7);
    let base: Sdr = Sdr::random_block_code(256, 16, &mut rng_a).unwrap();
    let _: Sdr = Sdr::random_block_code(256, 16, &mut rng_b).unwrap();
    let sub: Sdr = base.subsample(6, &mut rng_a);
    let sub_dup: Sdr = base.subsample(6, &mut rng_b);
    assert_eq!(sub, sub_dup);
    assert_eq!(sub.len(), 6);
    assert_eq!(sub.overlap(&base), 6);
    assert!(base.subsample(0, &mut rng_a).is_empty());
    assert_eq!(base.subsample(100, &mut rng_a), base);
    let corrupted: Sdr = base.corrupt_blocks(5, 16, &mut rng_a);
    let corrupted_dup: Sdr = base.corrupt_blocks(5, 16, &mut rng_b);
    assert_eq!(corrupted, corrupted_dup);
    assert_eq!(corrupted.len(), base.len());
    assert_eq!(corrupted.overlap(&base), (base.len() - 5) as u32);
    let base_blocks: BTreeSet<u16> = base.get_bits().iter().map(|bit: &u16| bit / 16).collect();
    let corr_blocks: BTreeSet<u16> = corrupted
        .get_bits()
        .iter()
        .map(|bit: &u16| bit / 16)
        .collect();
    assert_eq!(base_blocks, corr_blocks);
    let all_corrupted: Sdr = base.corrupt_blocks(99, 16, &mut rng_a);
    assert_eq!(all_corrupted.overlap(&base), 0);
    assert_eq!(all_corrupted.len(), base.len());
    assert_eq!(base.corrupt_blocks(5, 1, &mut rng_a), base);
}

#[test]
fn sdr_permute_blocks_avoids_u16_overflow_at_large_widths() {
    let half_plus: Sdr = Sdr::from_bits(32_769, vec![32_768]).unwrap();
    assert_eq!(
        half_plus.permute_blocks(-1, 1).get_bits().as_slice(),
        &[32_767]
    );
    let max_edge: Sdr = Sdr::from_bits(65_535, vec![0, 1, 2]).unwrap();
    assert_eq!(
        max_edge.permute_blocks(-1, 1).get_bits().as_slice(),
        &[0, 1, 65_534]
    );
    let mid_wrap: Sdr = Sdr::from_bits(40_000, vec![35_000]).unwrap();
    assert_eq!(
        mid_wrap.permute_blocks(35_000, 1).get_bits().as_slice(),
        &[30_000]
    );
    let orig: Sdr = Sdr::from_bits(65_535, vec![0, 1, 32_767, 32_768, 65_533, 65_534]).unwrap();
    for shift in [-65_534_i32, -32_768, -1, 1, 32_767, 32_768, 65_534] {
        let shifted: Sdr = orig.permute_blocks(shift, 1);
        assert!(
            shifted
                .get_bits()
                .windows(2)
                .all(|pair: &[u16]| pair[0] < pair[1])
        );
        assert_eq!(shifted.permute_blocks(-shift, 1), orig);
    }
    assert_eq!(
        orig.permute_blocks(i32::MAX, 1),
        orig.permute_blocks(32_767, 1)
    );
    assert_eq!(
        orig.permute_blocks(i32::MIN, 1),
        orig.permute_blocks(32_767, 1)
    );
    assert_eq!(
        orig.permute_blocks(i32::MIN, 1).permute_blocks(-32_767, 1),
        orig
    );
    let all_wrapped: Sdr = Sdr::from_bits(65_535, vec![65_533, 65_534]).unwrap();
    assert_eq!(
        all_wrapped.permute_blocks(10, 1).get_bits().as_slice(),
        &[8, 9]
    );
    let none_wrapped: Sdr = Sdr::from_bits(65_535, vec![0, 1]).unwrap();
    assert_eq!(
        none_wrapped.permute_blocks(65_530, 1).get_bits().as_slice(),
        &[65_530, 65_531]
    );
}

#[test]
fn sdr_covers_combine_bundle_thin_subsample_and_multi_bit_corrupt_edges() {
    assert!(Sdr::empty(0).permute_blocks(1, 4).is_empty());
    assert!(Sdr::empty(0).bind(&Sdr::empty(0), 4).is_empty());
    let non_div_a: Sdr = Sdr::from_bits(10, vec![1]).unwrap();
    let non_div_b: Sdr = Sdr::from_bits(10, vec![2]).unwrap();
    assert!(non_div_a.bind(&non_div_b, 4).is_empty());
    let left_multi: Sdr = Sdr::from_bits(16, vec![1, 9, 13]).unwrap();
    let right_multi: Sdr = Sdr::from_bits(16, vec![5, 8, 10]).unwrap();
    assert_eq!(
        left_multi.bind(&right_multi, 4).get_bits().as_slice(),
        &[9, 11]
    );
    let sample: Sdr = Sdr::from_bits(16, vec![1, 5]).unwrap();
    let wrong: Sdr = Sdr::from_bits(8, vec![0]).unwrap();
    assert!(Sdr::bundle_blocks(0, 4, &[(&sample, 1)]).is_empty());
    assert!(Sdr::bundle_blocks(16, 4, &[(&sample, 0), (&wrong, 5)]).is_empty());
    assert!(Sdr::thin_top_w(0, &[(0, 1)], 1).is_empty());
    assert!(Sdr::thin_top_w(16, &[], 2).is_empty());
    assert!(Sdr::thin_top_w(16, &[(20, 5), (1, 0)], 2).is_empty());
    let mut rng: SeededRng = SeededRng::new(31);
    assert!(Sdr::empty(16).subsample(3, &mut rng).is_empty());
    assert_eq!(sample.corrupt_blocks(0, 4, &mut rng), sample);
    assert!(Sdr::empty(16).corrupt_blocks(1, 4, &mut rng).is_empty());
    assert_eq!(sample.corrupt_blocks(1, 3, &mut rng), sample);
    let multi: Sdr = Sdr::from_bits(12, vec![0, 4, 5, 8, 9, 10, 11]).unwrap();
    let corrupted: Sdr = multi.corrupt_blocks(3, 4, &mut rng);
    assert_eq!(corrupted.len(), 7);
    assert_eq!(corrupted.overlap(&multi), 5);
    assert!(corrupted.contains(8));
    assert!(corrupted.contains(9));
    assert!(corrupted.contains(10));
    assert!(corrupted.contains(11));
}

#[test]
fn sdr_covers_non_pow2_combine_and_bundle_fallbacks() {
    let a: Sdr = Sdr::from_bits(12, vec![1, 10]).unwrap();
    let b: Sdr = Sdr::from_bits(12, vec![4, 11]).unwrap();
    let bound: Sdr = a.bind(&b, 6);
    assert_eq!(bound.get_bits().as_slice(), &[5, 9]);
    assert_eq!(bound.unbind(&b, 6), a);
    assert_eq!(bound.unbind(&a, 6), b);
    let partial: Sdr = Sdr::from_bits(16, vec![2, 14]).unwrap();
    let bundled_sparse: Sdr = Sdr::bundle_blocks(16, 4, &[(&partial, 3)]);
    assert_eq!(bundled_sparse.get_bits().as_slice(), &[2, 14]);
    let wide_a: Sdr = Sdr::from_bits(4_160, vec![3, 130, 4_100]).unwrap();
    let wide_b: Sdr = Sdr::from_bits(4_160, vec![3, 131, 4_100]).unwrap();
    let wide_bundled: Sdr = Sdr::bundle_blocks(4_160, 64, &[(&wide_a, 1), (&wide_b, 2)]);
    assert_eq!(wide_bundled.get_bits().as_slice(), &[3, 131, 4_100]);
    let big_bundled: Sdr = Sdr::bundle_blocks(16, 4, &[(&partial, u32::MAX), (&partial, u32::MAX)]);
    assert_eq!(big_bundled.get_bits().as_slice(), &[2, 14]);
    let no_trunc: Sdr = Sdr::thin_top_w(16, &[(3, 2), (1, 5)], 5);
    assert_eq!(no_trunc.get_bits().as_slice(), &[1, 3]);
}

#[test]
fn sdr_const_len_and_large_width_bundle_blocks_edges() {
    const fn sdr_len_info(sdr: &Sdr) -> (usize, bool) {
        (sdr.len(), sdr.is_empty())
    }
    let empty: Sdr = Sdr::empty(4_104);
    assert_eq!(sdr_len_info(&empty), (0, true));
    let low: Sdr = Sdr::from_bits(4_104, vec![0]).unwrap();
    let high: Sdr = Sdr::from_bits(4_104, vec![1]).unwrap();
    let mid: Sdr = Sdr::from_bits(4_104, vec![2]).unwrap();
    let wrong: Sdr = Sdr::from_bits(64, vec![0]).unwrap();
    let zero_w: Sdr = Sdr::from_bits(4_104, vec![3]).unwrap();
    let bundled: Sdr = Sdr::bundle_blocks(
        4_104,
        8,
        &[
            (&zero_w, 0),
            (&wrong, 100),
            (&low, 1),
            (&high, 5),
            (&mid, 2),
        ],
    );
    assert_eq!(sdr_len_info(&bundled), (1, false));
    assert_eq!(bundled.get_bits().as_slice(), &[1]);
}

#[test]
fn sdr_round86_overlap_simd_and_short_rhs_coverage() {
    let long_a: Sdr = Sdr::from_bits(
        128,
        vec![
            1, 3, 5, 7, 9, 11, 13, 15, 20, 22, 24, 26, 28, 30, 32, 34, 40, 42, 44, 46,
        ],
    )
    .unwrap();
    let short_b: Sdr = Sdr::from_bits(128, vec![3, 24, 46]).unwrap();
    let long_b: Sdr = Sdr::from_bits(
        128,
        vec![
            2, 3, 6, 8, 10, 12, 14, 15, 16, 17, 24, 25, 28, 30, 35, 36, 46, 48,
        ],
    )
    .unwrap();
    assert_eq!(long_a.overlap(&short_b), 3);
    assert_eq!(short_b.overlap(&long_a), 3);
    assert_eq!(long_a.overlap(&long_b), 6);
}

#[test]
fn sdr_round88_intersection_simd_and_tail_coverage() {
    let long_a: Sdr = Sdr::from_bits(
        256,
        vec![
            1, 3, 5, 7, 9, 11, 13, 15, 20, 22, 24, 26, 28, 30, 32, 34, 40, 42, 44, 46,
        ],
    )
    .unwrap();
    let long_b: Sdr = Sdr::from_bits(
        256,
        vec![
            2, 3, 6, 8, 10, 12, 14, 15, 16, 17, 24, 25, 28, 30, 35, 36, 46, 48,
        ],
    )
    .unwrap();
    let disjoint_b: Sdr = Sdr::from_bits(
        256,
        vec![
            2, 4, 6, 8, 10, 12, 14, 16, 18, 21, 23, 25, 27, 29, 31, 33, 35, 37,
        ],
    )
    .unwrap();
    let short_b: Sdr = Sdr::from_bits(256, vec![3, 24, 46]).unwrap();
    assert_eq!(
        long_a.intersection(&long_b).get_bits().as_slice(),
        &[3, 15, 24, 28, 30, 46]
    );
    assert_eq!(
        long_b.intersection(&long_a).get_bits().as_slice(),
        &[3, 15, 24, 28, 30, 46]
    );
    assert!(long_a.intersection(&disjoint_b).is_empty());
    assert_eq!(
        long_a.intersection(&short_b).get_bits().as_slice(),
        &[3, 24, 46]
    );
    assert_eq!(
        short_b.intersection(&long_a).get_bits().as_slice(),
        &[3, 24, 46]
    );
}

#[test]
fn sdr_round92_union_difference_simd_and_tail_coverage() {
    let a_main: Sdr = Sdr::from_bits(
        512,
        vec![
            10, 12, 14, 16, 18, 20, 22, 24, 30, 32, 34, 36, 38, 40, 42, 44, 60, 62, 64, 66, 68, 70,
            72, 74, 100, 102, 104, 106, 108, 110, 112, 114, 150, 152, 154,
        ],
    )
    .unwrap();
    let b_main: Sdr = Sdr::from_bits(
        512,
        vec![
            1, 2, 3, 4, 5, 6, 7, 8, 12, 16, 18, 20, 21, 22, 23, 24, 30, 32, 34, 36, 38, 40, 42, 44,
            80, 82, 84, 86, 88, 90, 92, 94, 102, 106, 108, 152,
        ],
    )
    .unwrap();
    let diff_ab: Sdr = a_main.difference(&b_main);
    let mut expected_diff: Vec<u16> = Vec::new();
    for &bit in a_main.get_bits() {
        if !b_main.contains(bit) {
            expected_diff.push(bit);
        }
    }
    assert_eq!(diff_ab.get_bits().as_slice(), expected_diff.as_slice());
    let partial_a: Sdr = Sdr::from_bits(
        256,
        vec![
            10, 12, 14, 16, 18, 20, 22, 24, 30, 32, 34, 36, 38, 40, 42, 44, 46,
        ],
    )
    .unwrap();
    let partial_b: Sdr = Sdr::from_bits(
        256,
        vec![
            10, 11, 13, 15, 17, 19, 21, 23, 80, 82, 84, 86, 88, 90, 92, 94,
        ],
    )
    .unwrap();
    assert_eq!(
        partial_a.difference(&partial_b).get_bits().as_slice(),
        &[
            12, 14, 16, 18, 20, 22, 24, 30, 32, 34, 36, 38, 40, 42, 44, 46
        ]
    );
    let partial_end_a: Sdr = Sdr::from_bits(256, vec![10, 20, 30, 40, 50, 60, 70, 80, 90]).unwrap();
    let partial_end_b: Sdr =
        Sdr::from_bits(256, vec![10, 11, 12, 13, 14, 15, 16, 17, 18, 30, 55, 80]).unwrap();
    assert_eq!(
        partial_end_a
            .difference(&partial_end_b)
            .get_bits()
            .as_slice(),
        &[20, 40, 50, 60, 70, 90]
    );
    let exact_same: Sdr = Sdr::from_bits(256, vec![1, 2, 3, 4, 5, 6, 7, 8]).unwrap();
    assert!(exact_same.difference(&exact_same).is_empty());
    assert_eq!(exact_same.union(&exact_same), exact_same);
    let short_a: Sdr = Sdr::from_bits(256, vec![2, 5, 9]).unwrap();
    let short_b: Sdr = Sdr::from_bits(256, vec![1, 5, 8, 12]).unwrap();
    assert_eq!(
        short_a.union(&short_b).get_bits().as_slice(),
        &[1, 2, 5, 8, 9, 12]
    );
    assert_eq!(
        short_b.union(&short_a).get_bits().as_slice(),
        &[1, 2, 5, 8, 9, 12]
    );
    assert_eq!(short_a.difference(&short_b).get_bits().as_slice(), &[2, 9]);
    let long_a: Sdr = Sdr::from_bits(256, vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10]).unwrap();
    assert_eq!(
        long_a.difference(&short_a).get_bits().as_slice(),
        &[1, 3, 4, 6, 7, 8, 10]
    );
    let eq_max_a: Sdr = Sdr::from_bits(
        256,
        vec![0, 1, 2, 3, 4, 5, 6, 7, 20, 21, 22, 23, 24, 25, 26, 27],
    )
    .unwrap();
    let eq_max_b: Sdr = Sdr::from_bits(
        256,
        vec![0, 1, 2, 3, 4, 5, 6, 7, 30, 31, 32, 33, 34, 35, 36, 37],
    )
    .unwrap();
    assert_eq!(
        eq_max_a.difference(&eq_max_b).get_bits().as_slice(),
        &[20, 21, 22, 23, 24, 25, 26, 27]
    );
    let drain_end_a: Sdr = Sdr::from_bits(256, vec![0, 1, 2, 3, 4, 5, 6, 100]).unwrap();
    let drain_end_b: Sdr = Sdr::from_bits(256, vec![0, 1, 2, 3, 4, 5, 6, 7]).unwrap();
    assert_eq!(
        drain_end_a.difference(&drain_end_b).get_bits().as_slice(),
        &[100]
    );
    let lt_max_a: Sdr = Sdr::from_bits(256, vec![0, 1, 2, 3, 4, 5, 6, 7]).unwrap();
    let lt_max_b: Sdr = Sdr::from_bits(256, vec![5, 6, 7, 8, 9, 10, 11, 12]).unwrap();
    assert_eq!(
        lt_max_a.difference(&lt_max_b).get_bits().as_slice(),
        &[0, 1, 2, 3, 4]
    );
    let mut brain: EngramBrain = EngramBrain::new();
    let mut ids: Vec<u32> = Vec::new();
    for i in 0..8usize {
        let rep: ObservationReport = brain
            .observe_text(&format!("shared token cluster item_{i}"))
            .unwrap();
        if let Some(ep_id) = rep.get_episode_id() {
            ids.push(ep_id);
        }
    }
    assert!(ids.len() >= 4);
    assert!(brain.forget_episode(ids[1]));
    let _: SleepReport = brain.sleep(SleepConfig::default()).unwrap();
    let mut router: TextSparseRouter = TextSparseRouter::new();
    for doc_id in 0..6u32 {
        let text: &str = if doc_id == 2 {
            "disjoint_unique_quantum_marker"
        } else {
            "shared posting tail move cluster"
        };
        router.upsert(&format!("tail.doc.{doc_id}"), text);
    }
    assert_eq!(router.remove_batch(&["tail.doc.1"]), 1);
    assert_eq!(router.remove_batch(&["tail.doc.2"]), 1);
    assert_eq!(router.len(), 4);
}

#[test]
fn sdr_round94_from_bits_bundle_thin_top_w_simd_coverage() {
    let valid_25: Vec<u16> = (0..25u16).map(|i: u16| i * 3 + 1).collect();
    let sdr_25: Sdr = Sdr::from_bits(128, valid_25.clone()).unwrap();
    assert_eq!(sdr_25.get_bits().as_slice(), valid_25.as_slice());
    let mut bad_boundary: Vec<u16> = (0..16u16).map(|i: u16| i * 2).collect();
    bad_boundary[8] = bad_boundary[7];
    assert_eq!(
        Sdr::from_bits(128, bad_boundary),
        Err(EngramError::UnsortedOrDuplicateBits)
    );
    let mut bad_inner_dup: Vec<u16> = (0..16u16).map(|i: u16| i * 2).collect();
    bad_inner_dup[4] = bad_inner_dup[3];
    assert_eq!(
        Sdr::from_bits(128, bad_inner_dup),
        Err(EngramError::UnsortedOrDuplicateBits)
    );
    let mut bad_oob_mid: Vec<u16> = (0..16u16).map(|i: u16| i * 2).collect();
    bad_oob_mid[3] = 200;
    assert_eq!(
        Sdr::from_bits(128, bad_oob_mid),
        Err(EngramError::BitOutOfRange {
            bit: 200,
            width: 128
        })
    );
    let mut bad_oob_lane7: Vec<u16> = (0..16u16).map(|i: u16| i * 2).collect();
    bad_oob_lane7[7] = 128;
    assert_eq!(
        Sdr::from_bits(128, bad_oob_lane7),
        Err(EngramError::BitOutOfRange {
            bit: 128,
            width: 128
        })
    );
    let mut scores_stack: Vec<(u16, u32)> = Vec::new();
    for i in 0..20u16 {
        scores_stack.push((i * 2, u32::from(i % 5) + 1));
    }
    scores_stack.push((38, 10));
    scores_stack.push((39, 0));
    scores_stack.push((99, 5));
    let thinned_cut: Sdr = Sdr::thin_top_w(41, &scores_stack, 5);
    assert_eq!(thinned_cut.len(), 5);
    assert!(thinned_cut.contains(38));
    let thinned_all: Sdr = Sdr::thin_top_w(41, &scores_stack, 100);
    assert_eq!(thinned_all.len(), 20);
    let all_zero_scores: Vec<(u16, u32)> = vec![(0, 0); 20];
    assert!(Sdr::thin_top_w(32, &all_zero_scores, 4).is_empty());
    let mut overflow_scores: Vec<(u16, u32)> = vec![(1, u32::MAX), (1, 1)];
    for i in 2..18u16 {
        overflow_scores.push((i, 1));
    }
    let thinned_ov: Sdr = Sdr::thin_top_w(64, &overflow_scores, 2);
    assert!(thinned_ov.contains(1));
    let s1: Sdr = Sdr::from_bits(88, vec![2, 41, 66]).unwrap();
    let s2: Sdr = Sdr::from_bits(88, vec![2, 43, 66, 87]).unwrap();
    let bundled_22: Sdr = Sdr::bundle_blocks(88, 22, &[(&s1, 2), (&s2, 3), (&s1, 0)]);
    assert_eq!(bundled_22.get_bits().as_slice(), &[2, 43, 66]);
    let s_tail_win: Sdr = Sdr::from_bits(44, vec![21, 43]).unwrap();
    let bundled_tail: Sdr = Sdr::bundle_blocks(44, 22, &[(&s_tail_win, 5)]);
    assert_eq!(bundled_tail.get_bits().as_slice(), &[21, 43]);
    let s_narrow: Sdr = Sdr::from_bits(32, vec![1, 17]).unwrap();
    let bundled_8: Sdr = Sdr::bundle_blocks(32, 8, &[(&s_narrow, 2)]);
    assert_eq!(bundled_8.get_bits().as_slice(), &[1, 17]);
    let wide_scores: Vec<(u16, u32)> = (0..20u16)
        .map(|i: u16| (i * 100 + 3, u32::from(i) + 1))
        .collect();
    let thinned_wide: Sdr = Sdr::thin_top_w(8192, &wide_scores, 4);
    assert_eq!(thinned_wide.len(), 4);
    assert!(thinned_wide.contains(1903));
}

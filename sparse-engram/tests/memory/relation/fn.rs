use super::*;

#[test]
fn fact_status_default_is_observed() {
    assert_eq!(FactStatus::default(), FactStatus::Observed);
}

#[test]
fn sparse_bundle_single_pair_add_unbind_and_remove() {
    let mut rng: SeededRng = SeededRng::new(101);
    let key: Sdr = Sdr::random_block_code(512, 32, &mut rng).unwrap();
    let value: Sdr = Sdr::random_block_code(512, 32, &mut rng).unwrap();
    let bound: Sdr = key.bind(&value, 32);
    let wrong_width: Sdr = Sdr::empty(64);
    let mut bundle: SparseBundle = SparseBundle::with_width(512);
    assert_eq!(bundle.entry_count(), 0);
    assert_eq!(bundle.nonzero_count(), 0);
    assert_eq!(bundle.score_bound_bps(&bound, 32), 0);
    bundle.add(&wrong_width);
    assert_eq!(bundle.entry_count(), 0);
    bundle.add(&bound);
    assert_eq!(bundle.entry_count(), 1);
    assert_eq!(bundle.nonzero_count(), 16);
    assert_eq!(bundle.score_bound_bps(&bound, 32), BPS_SCALE);
    assert_eq!(bundle.score_bound_bps(&wrong_width, 32), 0);
    let recovered: Sdr = bundle.unbind_to_sdr(&key, 32);
    assert_eq!(recovered, value);
    bundle.remove(&bound);
    assert_eq!(bundle.entry_count(), 0);
    assert_eq!(bundle.nonzero_count(), 0);
    assert_eq!(bundle.score_bound_bps(&bound, 32), 0);
    bundle.remove(&bound);
    assert_eq!(bundle.entry_count(), 0);
}

#[test]
fn sparse_bundle_twenty_superposed_pairs_exact_and_noisy_unbinding() {
    let sdr_cfg: SdrConfig = SdrConfig::default();
    let width: u16 = sdr_cfg.get_width();
    let block_size: u16 = sdr_cfg.get_block_size();
    let mut rng: SeededRng = SeededRng::new(2026);
    let mut pairs: Vec<(Sdr, Sdr)> = Vec::new();
    let mut distractors: Vec<Sdr> = Vec::new();
    let mut bundle: SparseBundle = SparseBundle::with_width(width);
    let mut neocortex: Neocortex =
        Neocortex::with_config(sdr_cfg, NeocortexConfig::default()).unwrap();
    for idx in 0..20_u32 {
        let subj: Sdr = Sdr::random_block_code(width, block_size, &mut rng).unwrap();
        let obj: Sdr = Sdr::random_block_code(width, block_size, &mut rng).unwrap();
        let bound: Sdr = subj.bind(&obj.permute_blocks(1, block_size), block_size);
        bundle.add(&bound);
        let input: FactInput = FactInput::new(
            idx * 2,
            7,
            idx * 2 + 1,
            Some(subj.clone()),
            Some(obj.clone()),
            9_000,
            FactStatus::Observed,
        );
        assert!(neocortex.record_fact(input));
        pairs.push((subj, obj));
    }
    for _ in 0..100_u32 {
        let dist: Sdr = Sdr::random_block_code(width, block_size, &mut rng).unwrap();
        distractors.push(dist);
    }
    let mut exact_hits: u32 = 0;
    let mut noisy_hits: u32 = 0;
    for (idx, (subj, obj)) in pairs.iter().enumerate() {
        let exact_bound: Sdr = subj.bind(&obj.permute_blocks(1, block_size), block_size);
        let exact_score: u16 = bundle.score_bound_bps(&exact_bound, block_size);
        assert_eq!(exact_score, neocortex.score_bundle_object(7, subj, obj));
        let mut best_exact: u16 = exact_score;
        let mut exact_unique: bool = true;
        for (other_idx, (_, other_obj)) in pairs.iter().enumerate() {
            if other_idx == idx {
                continue;
            }
            let cand: Sdr = subj.bind(&other_obj.permute_blocks(1, block_size), block_size);
            let sc: u16 = bundle.score_bound_bps(&cand, block_size);
            if sc >= best_exact {
                best_exact = sc;
                exact_unique = false;
            }
        }
        for dist in &distractors {
            let cand: Sdr = subj.bind(&dist.permute_blocks(1, block_size), block_size);
            let sc: u16 = bundle.score_bound_bps(&cand, block_size);
            if sc >= best_exact {
                best_exact = sc;
                exact_unique = false;
            }
        }
        if exact_unique {
            exact_hits += 1;
        }
        let noisy_subj: Sdr = subj.corrupt_blocks(10, block_size, &mut rng);
        let noisy_score: u16 = neocortex.score_bundle_object(7, &noisy_subj, obj);
        let mut noisy_wins: bool = true;
        for (other_idx, (_, other_obj)) in pairs.iter().enumerate() {
            if other_idx == idx {
                continue;
            }
            if neocortex.score_bundle_object(7, &noisy_subj, other_obj) >= noisy_score {
                noisy_wins = false;
            }
        }
        for dist in &distractors {
            if neocortex.score_bundle_object(7, &noisy_subj, dist) >= noisy_score {
                noisy_wins = false;
            }
        }
        if noisy_wins {
            noisy_hits += 1;
        }
    }
    assert!(exact_hits >= 19);
    assert!(noisy_hits >= 17);
}

#[test]
fn sparse_bundle_saturated_baseline_retains_signal() {
    let mut rng: SeededRng = SeededRng::new(3030);
    let width: u16 = 256;
    let block_size: u16 = 16;
    let mut bundle: SparseBundle = SparseBundle::with_width(width);
    let target_k: Sdr = Sdr::random_block_code(width, block_size, &mut rng).unwrap();
    let target_v: Sdr = Sdr::random_block_code(width, block_size, &mut rng).unwrap();
    let target_b: Sdr = target_k.bind(&target_v, block_size);
    for _ in 0..3_u32 {
        bundle.add(&target_b);
    }
    for _ in 0..24_u32 {
        let k: Sdr = Sdr::random_block_code(width, block_size, &mut rng).unwrap();
        let v: Sdr = Sdr::random_block_code(width, block_size, &mut rng).unwrap();
        bundle.add(&k.bind(&v, block_size));
    }
    let distractor_v: Sdr = Sdr::random_block_code(width, block_size, &mut rng).unwrap();
    let distractor_b: Sdr = target_k.bind(&distractor_v, block_size);
    assert!(bundle.entry_count() > u32::from(block_size));
    assert!(
        bundle.score_bound_bps(&target_b, block_size)
            > bundle.score_bound_bps(&distractor_b, block_size)
    );
    assert!(bundle.estimated_ram_bytes() >= usize::from(width) * 2);
}

#[test]
fn sparse_bundle_boundary_guards_and_empty_blocks() {
    let mut bundle: SparseBundle = SparseBundle::with_width(64);
    let key: Sdr = Sdr::from_bits(64, vec![0]).unwrap();
    let val: Sdr = Sdr::from_bits(64, vec![3]).unwrap();
    let bound: Sdr = key.bind(&val, 16);
    let wrong: Sdr = Sdr::from_bits(16, vec![0]).unwrap();
    assert!(
        SparseBundle::with_width(0)
            .unbind_to_sdr(&Sdr::empty(0), 4)
            .is_empty()
    );
    assert!(bundle.unbind_to_sdr(&key, 16).is_empty());
    bundle.add(&bound);
    bundle.remove(&wrong);
    assert_eq!(bundle.entry_count(), 1);
    assert_eq!(bundle.score_bound_bps(&wrong, 16), 0);
    assert_eq!(bundle.score_bound_bps(&bound, 0), BPS_SCALE);
    assert_eq!(bundle.score_bound_bps(&bound, 3), BPS_SCALE);
    assert!(bundle.unbind_to_sdr(&key, 0).is_empty());
    assert!(bundle.unbind_to_sdr(&key, 3).is_empty());
    assert!(bundle.unbind_to_sdr(&wrong, 16).is_empty());
    assert_eq!(bundle.unbind_to_sdr(&key, 16), val);
    assert_eq!(bundle.score_bound_bps(&bound, 1), BPS_SCALE);
}

#[test]
fn sparse_bundle_chance_baseline_suppresses_random_noise_and_extreme_load() {
    let mut rng: SeededRng = SeededRng::new(4040);
    let mut bundle: SparseBundle = SparseBundle::with_width(2_048);
    let mut first_bound: Sdr = Sdr::empty(2_048);
    for idx in 0..30_u32 {
        let k: Sdr = Sdr::random_block_code(2_048, 64, &mut rng).unwrap();
        let v: Sdr = Sdr::random_block_code(2_048, 64, &mut rng).unwrap();
        let b: Sdr = k.bind(&v, 64);
        if idx == 0 {
            first_bound = b.clone();
        }
        bundle.add(&b);
    }
    assert_eq!(bundle.score_bound_bps(&first_bound, 64), BPS_SCALE);
    let mut noise_sum: u32 = 0;
    for _ in 0..20_u32 {
        let rk: Sdr = Sdr::random_block_code(2_048, 64, &mut rng).unwrap();
        let rv: Sdr = Sdr::random_block_code(2_048, 64, &mut rng).unwrap();
        noise_sum += u32::from(bundle.score_bound_bps(&rk.bind(&rv, 64), 64));
    }
    assert!(noise_sum / 20 < 1_000);
    let mut extreme: SparseBundle = SparseBundle::with_width(128);
    let target: Sdr = Sdr::random_block_code(128, 8, &mut rng).unwrap();
    for _ in 0..120_u32 {
        extreme.add(&target);
    }
    for _ in 0..400_u32 {
        let noise: Sdr = Sdr::random_block_code(128, 8, &mut rng).unwrap();
        extreme.add(&noise);
    }
    assert_eq!(extreme.score_bound_bps(&target, 8), BPS_SCALE);
    let miss: Sdr = Sdr::random_block_code(128, 8, &mut rng).unwrap();
    assert!(extreme.score_bound_bps(&miss, 8) < BPS_SCALE);
    assert_ne!(bundle, extreme);
    assert_eq!(bundle, bundle.clone());
}

use super::*;

#[test]
fn compute_backend_and_mode_formatting_and_ordering() {
    assert_eq!(ComputeBackend::default(), ComputeBackend::CpuSingle);
    assert_eq!(ComputeBackend::CpuSingle.as_str(), "cpu_single");
    assert_eq!(ComputeBackend::CpuMulti.as_str(), "cpu_multi");
    assert_eq!(ComputeBackend::Gpu.as_str(), "gpu");
    assert_eq!(format!("{}", ComputeBackend::CpuSingle), "cpu_single");
    assert_eq!(format!("{}", ComputeBackend::CpuMulti), "cpu_multi");
    assert_eq!(format!("{}", ComputeBackend::Gpu), "gpu");
    let mut set: BTreeSet<ComputeBackend> = BTreeSet::new();
    assert!(set.insert(ComputeBackend::Gpu));
    assert!(set.insert(ComputeBackend::CpuSingle));
    assert!(set.insert(ComputeBackend::CpuMulti));
    assert_eq!(set.len(), 3);
    assert!(ComputeBackend::CpuSingle < ComputeBackend::CpuMulti);
    assert!(ComputeBackend::CpuMulti < ComputeBackend::Gpu);
    assert_eq!(ComputeMode::default(), ComputeMode::Auto);
    assert_eq!(ComputeMode::Auto.as_str(), "auto");
    assert_eq!(ComputeMode::CpuSingle.as_str(), "cpu_single");
    assert_eq!(ComputeMode::Cpu.as_str(), "cpu");
    assert_eq!(ComputeMode::Gpu.as_str(), "gpu");
    assert_eq!(format!("{}", ComputeMode::Auto), "auto");
    assert_eq!(format!("{}", ComputeMode::CpuSingle), "cpu_single");
    assert_eq!(format!("{}", ComputeMode::Cpu), "cpu");
    assert_eq!(format!("{}", ComputeMode::Gpu), "gpu");
    let mut modes: BTreeSet<ComputeMode> = BTreeSet::new();
    assert!(modes.insert(ComputeMode::Gpu));
    assert!(modes.insert(ComputeMode::Auto));
    assert!(modes.insert(ComputeMode::Cpu));
    assert!(modes.insert(ComputeMode::CpuSingle));
    assert_eq!(modes.len(), 4);
    assert!(ComputeMode::Auto < ComputeMode::CpuSingle);
    assert!(ComputeMode::CpuSingle < ComputeMode::Cpu);
    assert!(ComputeMode::Cpu < ComputeMode::Gpu);
}

#[test]
fn dispatch_policy_defaults_cpu_only_and_selection_branches() {
    let policy: DispatchPolicy = DispatchPolicy::new();
    assert_eq!(policy, DispatchPolicy::default());
    assert_eq!(policy.get_compute_mode(), ComputeMode::Auto);
    assert_eq!(policy.get_batch_cpu_mt_work(), 400_000);
    assert_eq!(policy.get_batch_cpu_mt_min_queries(), 4);
    assert_eq!(policy.get_batch_gpu_resident_work(), 1_000_000);
    assert_eq!(policy.get_batch_gpu_cold_min_queries(), 256);
    assert_eq!(policy.get_batch_gpu_min_overlap(), 2);
    assert_eq!(policy.get_pairwise_cpu_mt_min_items(), 1_000);
    assert_eq!(policy.get_pairwise_gpu_min_items(), 5_000);
    assert_eq!(policy.get_cortex_gpu_single_min_segments(), 524_288);
    assert_eq!(policy.get_cortex_cpu_mt_batch_work(), 250_000);
    assert_eq!(policy.get_cortex_gpu_batch_work(), 524_288);
    assert_eq!(policy.get_cortex_gpu_batch_min_queries(), 16);
    assert_eq!(policy.get_max_cpu_threads(), 0);
    let cpu: DispatchPolicy = DispatchPolicy::cpu_only();
    assert_eq!(cpu, DispatchPolicy::with_mode(ComputeMode::Cpu));
    assert_eq!(cpu.get_compute_mode(), ComputeMode::Cpu);
    assert_eq!(cpu.get_batch_cpu_mt_work(), 400_000);
    assert_eq!(
        cpu.select_batch_backend(1_000_000, 16, 4, true, true),
        ComputeBackend::CpuMulti
    );
    assert_eq!(
        cpu.select_batch_backend(10, 1, 4, true, true),
        ComputeBackend::CpuSingle
    );
    let single_mode: DispatchPolicy = DispatchPolicy::with_mode(ComputeMode::CpuSingle);
    assert_eq!(single_mode.get_compute_mode(), ComputeMode::CpuSingle);
    assert_eq!(
        single_mode.select_cpu_batch_backend(1_000_000, 16),
        ComputeBackend::CpuSingle
    );
    assert_eq!(
        single_mode.select_batch_backend(1_000_000, 16, 4, true, true),
        ComputeBackend::CpuSingle
    );
    assert_eq!(
        single_mode.select_pairwise_backend(10_000, true, true),
        ComputeBackend::CpuSingle
    );
    assert_eq!(
        single_mode.select_cortex_backend(1_000_000, 32, true, true),
        ComputeBackend::CpuSingle
    );
    let gpu_mode: DispatchPolicy = DispatchPolicy::with_mode(ComputeMode::Gpu);
    assert_eq!(gpu_mode.get_compute_mode(), ComputeMode::Gpu);
    assert_eq!(
        gpu_mode.select_batch_backend(1, 1, 1, true, false),
        ComputeBackend::Gpu
    );
    assert_eq!(
        gpu_mode.select_batch_backend(0, 1, 1, true, true),
        ComputeBackend::CpuSingle
    );
    assert_eq!(
        gpu_mode.select_batch_backend(1, 0, 1, true, true),
        ComputeBackend::CpuSingle
    );
    assert_eq!(
        gpu_mode.select_batch_backend(100_000, 4, 2, false, true),
        ComputeBackend::CpuMulti
    );
    assert_eq!(
        gpu_mode.select_batch_backend(10, 1, 2, false, true),
        ComputeBackend::CpuSingle
    );
    assert_eq!(
        gpu_mode.select_pairwise_backend(1, true, false),
        ComputeBackend::Gpu
    );
    assert_eq!(
        gpu_mode.select_pairwise_backend(0, true, true),
        ComputeBackend::CpuSingle
    );
    assert_eq!(
        gpu_mode.select_pairwise_backend(1_000, false, true),
        ComputeBackend::CpuMulti
    );
    assert_eq!(
        gpu_mode.select_pairwise_backend(10, false, true),
        ComputeBackend::CpuSingle
    );
    assert_eq!(
        gpu_mode.select_cortex_backend(1, 1, true, false),
        ComputeBackend::Gpu
    );
    assert_eq!(
        gpu_mode.select_cortex_backend(0, 1, true, true),
        ComputeBackend::CpuSingle
    );
    assert_eq!(
        gpu_mode.select_cortex_backend(1, 0, true, true),
        ComputeBackend::CpuSingle
    );
    assert_eq!(
        gpu_mode.select_cortex_backend(100_000, 4, false, true),
        ComputeBackend::CpuMulti
    );
    assert_eq!(
        gpu_mode.select_cortex_backend(10, 1, false, true),
        ComputeBackend::CpuSingle
    );
    let mut single: DispatchPolicy = DispatchPolicy::new();
    let _: &mut DispatchPolicy = single.set_max_cpu_threads(1);
    assert_eq!(
        single.select_cpu_batch_backend(1_000_000, 16),
        ComputeBackend::CpuSingle
    );
    assert_eq!(
        policy.select_cpu_batch_backend(99_999, 4),
        ComputeBackend::CpuSingle
    );
    assert_eq!(
        policy.select_cpu_batch_backend(200_000, 3),
        ComputeBackend::CpuSingle
    );
    assert_eq!(
        policy.select_cpu_batch_backend(100_000, 4),
        ComputeBackend::CpuMulti
    );
    assert_eq!(
        policy.select_cpu_batch_backend(usize::MAX, 4),
        ComputeBackend::CpuMulti
    );
    assert_eq!(
        policy.select_batch_backend(1_000_000, 4, 2, false, true),
        ComputeBackend::CpuMulti
    );
    assert_eq!(
        policy.select_batch_backend(1_000_000, 4, 1, true, true),
        ComputeBackend::CpuMulti
    );
    assert_eq!(
        policy.select_batch_backend(249_999, 4, 2, true, true),
        ComputeBackend::CpuMulti
    );
    assert_eq!(
        policy.select_batch_backend(250_000, 4, 2, true, true),
        ComputeBackend::Gpu
    );
    assert_eq!(
        policy.select_batch_backend(10_000, 255, 2, true, false),
        ComputeBackend::CpuMulti
    );
    assert_eq!(
        policy.select_batch_backend(10_000, 256, 2, true, false),
        ComputeBackend::Gpu
    );
    assert_eq!(
        policy.select_batch_backend(usize::MAX, 2, 2, true, true),
        ComputeBackend::Gpu
    );
    assert_eq!(
        policy.select_pairwise_backend(999, false, false),
        ComputeBackend::CpuSingle
    );
    assert_eq!(
        policy.select_pairwise_backend(1_000, false, false),
        ComputeBackend::CpuMulti
    );
    assert_eq!(
        single.select_pairwise_backend(1_000, false, false),
        ComputeBackend::CpuSingle
    );
    assert_eq!(
        policy.select_pairwise_backend(5_000, true, false),
        ComputeBackend::CpuMulti
    );
    assert_eq!(
        policy.select_pairwise_backend(4_999, true, true),
        ComputeBackend::CpuMulti
    );
    assert_eq!(
        policy.select_pairwise_backend(5_000, true, true),
        ComputeBackend::Gpu
    );
    assert_eq!(
        policy.select_cortex_backend(524_288, 0, false, true),
        ComputeBackend::CpuSingle
    );
    assert_eq!(
        policy.select_cortex_backend(524_288, 1, true, false),
        ComputeBackend::CpuSingle
    );
    assert_eq!(
        policy.select_cortex_backend(524_287, 1, true, true),
        ComputeBackend::CpuSingle
    );
    assert_eq!(
        policy.select_cortex_backend(524_288, 1, true, true),
        ComputeBackend::Gpu
    );
    assert_eq!(
        policy.select_cortex_backend(10_000, 4, false, false),
        ComputeBackend::CpuSingle
    );
    assert_eq!(
        single.select_cortex_backend(100_000, 4, false, false),
        ComputeBackend::CpuSingle
    );
    assert_eq!(
        policy.select_cortex_backend(100_000, 16, false, true),
        ComputeBackend::CpuMulti
    );
    assert_eq!(
        policy.select_cortex_backend(100_000, 16, true, false),
        ComputeBackend::CpuMulti
    );
    assert_eq!(
        policy.select_cortex_backend(100_000, 15, true, true),
        ComputeBackend::CpuMulti
    );
    assert_eq!(
        policy.select_cortex_backend(32_767, 16, true, true),
        ComputeBackend::CpuMulti
    );
    assert_eq!(
        policy.select_cortex_backend(32_768, 16, true, true),
        ComputeBackend::Gpu
    );
    assert_eq!(
        policy.select_cortex_backend(usize::MAX, 16, true, true),
        ComputeBackend::Gpu
    );
}

#[test]
fn bit_plane_matrix_packs_words_and_guards_size() {
    let default_mat: BitPlaneMatrix = BitPlaneMatrix::default();
    assert!(default_mat.is_empty());
    assert_eq!(default_mat.plane(0), None);
    let mut index: InvertedBitIndex = InvertedBitIndex::with_width(64);
    let empty_mat: BitPlaneMatrix = BitPlaneMatrix::from_index(&index).unwrap();
    assert!(empty_mat.is_empty());
    assert_eq!(empty_mat.get_width(), 64);
    assert_eq!(empty_mat.get_item_capacity(), 0);
    assert_eq!(empty_mat.get_words_per_plane(), 0);
    assert_eq!(empty_mat.get_revision(), 0);
    assert_eq!(empty_mat.plane(0), Some(&[][..]));
    assert_eq!(empty_mat.plane(64), None);
    index.insert(0, &Sdr::from_bits(64, vec![0, 2]).unwrap());
    index.insert(31, &Sdr::from_bits(64, vec![0]).unwrap());
    index.insert(32, &Sdr::from_bits(64, vec![0, 5]).unwrap());
    index.insert(63, &Sdr::from_bits(64, vec![5]).unwrap());
    let mat: BitPlaneMatrix = BitPlaneMatrix::from_index(&index).unwrap();
    assert!(!mat.is_empty());
    assert_eq!(mat.get_width(), 64);
    assert_eq!(mat.get_item_capacity(), 64);
    assert_eq!(mat.get_words_per_plane(), 2);
    assert_eq!(mat.get_revision(), 4);
    assert_eq!(mat.get_words().len(), 128);
    assert_eq!(
        mat.plane(0),
        Some(&[(1_u32 << 0) | (1_u32 << 31), 1_u32][..])
    );
    assert_eq!(mat.plane(1), Some(&[0_u32, 0_u32][..]));
    assert_eq!(mat.plane(2), Some(&[1_u32, 0_u32][..]));
    assert_eq!(
        mat.plane(5),
        Some(&[0_u32, (1_u32 << 0) | (1_u32 << 31)][..])
    );
    assert_eq!(mat.plane(64), None);
    let mut huge: InvertedBitIndex = InvertedBitIndex::with_width(2);
    huge.insert(u32::MAX - 1, &Sdr::from_bits(2, vec![0]).unwrap());
    assert!(matches!(
        BitPlaneMatrix::from_index(&huge),
        Err(EngramError::PayloadTooLarge(_))
    ));
}

#[test]
fn query_overlaps_batch_dispatches_and_falls_back_deterministically() {
    let mut index: InvertedBitIndex = InvertedBitIndex::with_width(64);
    let p_a: Sdr = Sdr::from_bits(64, vec![0, 1, 2, 3]).unwrap();
    let p_b: Sdr = Sdr::from_bits(64, vec![0, 1, 2, 4]).unwrap();
    let p_c: Sdr = Sdr::from_bits(64, vec![0, 1, 5, 6]).unwrap();
    let p_d: Sdr = Sdr::from_bits(64, vec![0, 7, 8, 9]).unwrap();
    index.insert(10, &p_a);
    index.insert(5, &p_b);
    index.insert(20, &p_c);
    index.insert(30, &p_d);
    let queries: Vec<&Sdr> = vec![&p_a, &p_b, &p_c, &p_d];
    let expected: Vec<Vec<BitOverlap>> = queries
        .iter()
        .map(|q: &&Sdr| index.query_overlaps_min(q, 2))
        .collect();
    let default_policy: DispatchPolicy = DispatchPolicy::new();
    let (single_rows, single_be): (Vec<Vec<BitOverlap>>, ComputeBackend) =
        index.query_overlaps_batch_with_backend(&queries, 2, &default_policy, None);
    assert_eq!(single_be, ComputeBackend::CpuSingle);
    assert_eq!(single_rows, expected);
    let (empty_rows, empty_be): (Vec<Vec<BitOverlap>>, ComputeBackend) =
        index.query_overlaps_batch_with_backend(&[], 0, &default_policy, None);
    assert!(empty_rows.is_empty());
    assert_eq!(empty_be, ComputeBackend::CpuSingle);
    let min_zero: Vec<Vec<BitOverlap>> =
        index.query_overlaps_batch(&[&p_a], 0, &default_policy, None);
    assert_eq!(min_zero, vec![index.query_overlaps_min(&p_a, 1)]);
    let mut mt_policy: DispatchPolicy = DispatchPolicy::new();
    let _: &mut DispatchPolicy = mt_policy
        .set_batch_cpu_mt_work(1)
        .set_batch_cpu_mt_min_queries(1);
    let (one_q_rows, one_q_be): (Vec<Vec<BitOverlap>>, ComputeBackend) =
        index.query_overlaps_batch_with_backend(&[&p_a], 2, &mt_policy, None);
    assert_eq!(one_q_be, ComputeBackend::CpuSingle);
    assert_eq!(one_q_rows, vec![expected[0].clone()]);
    let (mt_rows, mt_be): (Vec<Vec<BitOverlap>>, ComputeBackend) =
        index.query_overlaps_batch_with_backend(&queries, 2, &mt_policy, None);
    assert_eq!(mt_be, ComputeBackend::CpuMulti);
    assert_eq!(mt_rows, expected);
    let _: &mut DispatchPolicy = mt_policy.set_max_cpu_threads(2);
    let (mt_cap_rows, mt_cap_be): (Vec<Vec<BitOverlap>>, ComputeBackend) =
        index.query_overlaps_batch_with_backend(&queries, 2, &mt_policy, None);
    assert_eq!(mt_cap_be, ComputeBackend::CpuMulti);
    assert_eq!(mt_cap_rows, expected);
    let _: &mut DispatchPolicy = mt_policy.set_max_cpu_threads(1);
    let (forced_1t_rows, forced_1t_be): (Vec<Vec<BitOverlap>>, ComputeBackend) =
        index.query_overlaps_batch_with_backend(&queries, 2, &mt_policy, None);
    assert_eq!(forced_1t_be, ComputeBackend::CpuSingle);
    assert_eq!(forced_1t_rows, expected);
    let mut gpu_policy: DispatchPolicy = DispatchPolicy::new();
    let _: &mut DispatchPolicy = gpu_policy
        .set_batch_gpu_resident_work(1)
        .set_batch_gpu_cold_min_queries(256)
        .set_batch_gpu_min_overlap(2);
    let rev: u64 = index.get_revision();
    let unavail: MockAccelerator = MockAccelerator::new(false, Some(rev), MockMode::Unsorted);
    let (unavail_rows, unavail_be): (Vec<Vec<BitOverlap>>, ComputeBackend) =
        index.query_overlaps_batch_with_backend(&queries, 2, &gpu_policy, Some(&unavail));
    assert_eq!(unavail_be, ComputeBackend::CpuSingle);
    assert_eq!(unavail_rows, expected);
    assert_eq!(unavail.resident_calls.load(Ordering::Relaxed), 0);
    assert_eq!(unavail.query_calls.load(Ordering::Relaxed), 0);
    let cold: MockAccelerator = MockAccelerator::new(true, Some(rev + 9), MockMode::Unsorted);
    let (cold_small_rows, cold_small_be): (Vec<Vec<BitOverlap>>, ComputeBackend) =
        index.query_overlaps_batch_with_backend(&queries, 2, &gpu_policy, Some(&cold));
    assert_eq!(cold_small_be, ComputeBackend::CpuSingle);
    assert_eq!(cold_small_rows, expected);
    assert_eq!(cold.resident_calls.load(Ordering::Relaxed), 1);
    assert_eq!(cold.query_calls.load(Ordering::Relaxed), 0);
    let cold_256: Vec<&Sdr> = (0..256_usize).map(|idx: usize| queries[idx % 4]).collect();
    let (cold_big_rows, cold_big_be): (Vec<Vec<BitOverlap>>, ComputeBackend) =
        index.query_overlaps_batch_with_backend(&cold_256, 2, &gpu_policy, Some(&cold));
    assert_eq!(cold_big_be, ComputeBackend::Gpu);
    assert_eq!(cold_big_rows.len(), 256);
    assert_eq!(cold_big_rows[0], expected[0]);
    assert_eq!(cold.query_calls.load(Ordering::Relaxed), 1);
    let resident: MockAccelerator = MockAccelerator::new(true, Some(rev), MockMode::Unsorted);
    let (ov1_rows, ov1_be): (Vec<Vec<BitOverlap>>, ComputeBackend) =
        index.query_overlaps_batch_with_backend(&queries, 1, &gpu_policy, Some(&resident));
    assert_eq!(ov1_be, ComputeBackend::CpuSingle);
    assert_eq!(ov1_rows[0], index.query_overlaps_min(&p_a, 1));
    let (gpu_rows, gpu_be): (Vec<Vec<BitOverlap>>, ComputeBackend) =
        index.query_overlaps_batch_with_backend(&queries, 2, &gpu_policy, Some(&resident));
    assert_eq!(gpu_be, ComputeBackend::Gpu);
    assert_eq!(gpu_rows, expected);
    let none_acc: MockAccelerator = MockAccelerator::new(true, Some(rev), MockMode::FallbackNone);
    let (fb_1t_rows, fb_1t_be): (Vec<Vec<BitOverlap>>, ComputeBackend) =
        index.query_overlaps_batch_with_backend(&queries, 2, &gpu_policy, Some(&none_acc));
    assert_eq!(fb_1t_be, ComputeBackend::CpuSingle);
    assert_eq!(fb_1t_rows, expected);
    let _: &mut DispatchPolicy = gpu_policy
        .set_batch_cpu_mt_work(1)
        .set_batch_cpu_mt_min_queries(2);
    let (fb_mt_rows, fb_mt_be): (Vec<Vec<BitOverlap>>, ComputeBackend) =
        index.query_overlaps_batch_with_backend(&queries, 2, &gpu_policy, Some(&none_acc));
    assert_eq!(fb_mt_be, ComputeBackend::CpuMulti);
    assert_eq!(fb_mt_rows, expected);
    let wrong_acc: MockAccelerator = MockAccelerator::new(true, Some(rev), MockMode::WrongLen);
    let (wl_rows, wl_be): (Vec<Vec<BitOverlap>>, ComputeBackend) =
        index.query_overlaps_batch_with_backend(&queries, 2, &gpu_policy, Some(&wrong_acc));
    assert_eq!(wl_be, ComputeBackend::CpuMulti);
    assert_eq!(wl_rows, expected);
    let cpu_probe: MockAccelerator = MockAccelerator::new(true, Some(rev), MockMode::Unsorted);
    let (cpu_mode_rows, cpu_mode_be): (Vec<Vec<BitOverlap>>, ComputeBackend) = index
        .query_overlaps_batch_with_backend(
            &queries,
            2,
            &DispatchPolicy::with_mode(ComputeMode::Cpu),
            Some(&cpu_probe),
        );
    assert_eq!(cpu_mode_be, ComputeBackend::CpuSingle);
    assert_eq!(cpu_mode_rows, expected);
    assert_eq!(cpu_probe.resident_calls.load(Ordering::Relaxed), 0);
    assert_eq!(cpu_probe.query_calls.load(Ordering::Relaxed), 0);
    let (single_mode_rows, single_mode_be): (Vec<Vec<BitOverlap>>, ComputeBackend) = index
        .query_overlaps_batch_with_backend(
            &queries,
            2,
            &DispatchPolicy::with_mode(ComputeMode::CpuSingle),
            Some(&cpu_probe),
        );
    assert_eq!(single_mode_be, ComputeBackend::CpuSingle);
    assert_eq!(single_mode_rows, expected);
    assert_eq!(cpu_probe.query_calls.load(Ordering::Relaxed), 0);
    let gpu_mode_acc: MockAccelerator =
        MockAccelerator::new(true, Some(rev + 9), MockMode::Unsorted);
    let (gpu_mode_rows, gpu_mode_be): (Vec<Vec<BitOverlap>>, ComputeBackend) = index
        .query_overlaps_batch_with_backend(
            &queries,
            1,
            &DispatchPolicy::with_mode(ComputeMode::Gpu),
            Some(&gpu_mode_acc),
        );
    assert_eq!(gpu_mode_be, ComputeBackend::Gpu);
    assert_eq!(gpu_mode_rows[0], index.query_overlaps_min(&p_a, 1));
    assert_eq!(gpu_mode_acc.query_calls.load(Ordering::Relaxed), 1);
}

#[test]
fn hippocampus_recall_batch_matches_single_recall_and_handles_guards() {
    let sdr_cfg: SdrConfig = SdrConfig::new(64, 8, 8);
    let hip_cfg: HippocampusConfig = HippocampusConfig::default();
    let mut hippo: Hippocampus = Hippocampus::with_config(sdr_cfg, hip_cfg).unwrap();
    let ep_a: Sdr = Sdr::from_bits(64, vec![0, 1, 2, 3]).unwrap();
    let ep_b: Sdr = Sdr::from_bits(64, vec![0, 10, 11, 12]).unwrap();
    let ctx_a: Sdr = Sdr::from_bits(64, vec![20, 21, 22, 23]).unwrap();
    let bad_ctx: Sdr = Sdr::from_bits(32, vec![1, 2]).unwrap();
    let _: RecordOutcome = hippo
        .record(EpisodeDraft::new(
            1,
            ep_a.clone(),
            Some(ctx_a.clone()),
            EpisodePayload::Labelled {
                label: Some(1),
                class_id: 1,
            },
            None,
            5_000,
        ))
        .unwrap();
    let _: RecordOutcome = hippo
        .record(EpisodeDraft::new(
            2,
            ep_b.clone(),
            None,
            EpisodePayload::Labelled {
                label: Some(2),
                class_id: 2,
            },
            None,
            5_000,
        ))
        .unwrap();
    let cue_short: Sdr = Sdr::from_bits(64, vec![0]).unwrap();
    let cue_long: Sdr = Sdr::from_bits(64, vec![0, 1, 2, 3]).unwrap();
    let cue_empty: Sdr = Sdr::empty(64);
    let cue_wrong: Sdr = Sdr::from_bits(32, vec![0]).unwrap();
    let policy: DispatchPolicy = DispatchPolicy::new();
    assert!(
        hippo
            .recall_batch(&[], None, 5, 0, &policy, None)
            .is_empty()
    );
    assert_eq!(
        hippo.recall_batch(&[&cue_long], None, 0, 0, &policy, None),
        vec![Vec::new()]
    );
    assert_eq!(
        hippo.recall_batch(&[&cue_long], None, 5, 10_001, &policy, None),
        vec![Vec::new()]
    );
    assert_eq!(
        hippo.recall_batch(&[&cue_long], Some(&bad_ctx), 5, 0, &policy, None),
        vec![Vec::new()]
    );
    assert_eq!(
        hippo.recall_batch(&[&cue_empty, &cue_wrong], None, 5, 0, &policy, None),
        vec![Vec::new(), Vec::new()]
    );
    let mixed_cues: Vec<&Sdr> = vec![&cue_empty, &cue_short, &cue_wrong, &cue_long];
    let mut mt_gpu: DispatchPolicy = DispatchPolicy::new();
    let _: &mut DispatchPolicy = mt_gpu
        .set_batch_cpu_mt_work(1)
        .set_batch_cpu_mt_min_queries(2)
        .set_batch_gpu_resident_work(1);
    let acc: MockAccelerator = MockAccelerator::new(true, Some(2), MockMode::FallbackNone);
    for ctx in [None, Some(&ctx_a)] {
        let batch: Vec<Vec<EpisodeMatch>> =
            hippo.recall_batch(&mixed_cues, ctx, 5, 0, &mt_gpu, Some(&acc));
        let expected: Vec<Vec<EpisodeMatch>> = mixed_cues
            .iter()
            .map(|cue: &&Sdr| hippo.recall(cue, ctx, 5, 0))
            .collect();
        assert_eq!(batch, expected);
    }
    let long_hits: Vec<Vec<EpisodeMatch>> =
        hippo.recall_batch(&[&cue_short, &cue_long], None, 5, 0, &policy, None);
    assert_eq!(long_hits[0].len(), 2);
    assert_eq!(long_hits[1].len(), 1);
    assert_eq!(long_hits[1][0].get_episode_id(), 0);
}

#[test]
fn dispatch_guards_cpu_only_max_and_untrusted_accelerator_rows() {
    let cpu: DispatchPolicy = DispatchPolicy::cpu_only();
    assert_eq!(
        cpu.select_batch_backend(usize::MAX, usize::MAX, usize::MAX, true, true),
        ComputeBackend::CpuMulti
    );
    assert_eq!(
        cpu.select_batch_backend(usize::MAX, usize::MAX, usize::MAX, true, false),
        ComputeBackend::CpuMulti
    );
    assert_eq!(
        cpu.select_pairwise_backend(usize::MAX, true, true),
        ComputeBackend::CpuMulti
    );
    assert_eq!(
        cpu.select_cortex_backend(usize::MAX, 1, true, true),
        ComputeBackend::CpuSingle
    );
    assert_eq!(
        cpu.select_cortex_backend(usize::MAX, usize::MAX, true, true),
        ComputeBackend::CpuMulti
    );
    let mut cold_disabled: DispatchPolicy = DispatchPolicy::new();
    let _: &mut DispatchPolicy = cold_disabled
        .set_batch_gpu_min_overlap(1)
        .set_batch_gpu_resident_work(1)
        .set_batch_gpu_cold_min_queries(usize::MAX);
    assert_eq!(
        cold_disabled.select_batch_backend(10, usize::MAX, 2, true, false),
        ComputeBackend::CpuMulti
    );
    let mut index: InvertedBitIndex = InvertedBitIndex::with_width(64);
    let p_short: Sdr = Sdr::from_bits(64, vec![0, 1]).unwrap();
    let p_full: Sdr = Sdr::from_bits(64, vec![0, 1, 2, 3]).unwrap();
    let p_wrong: Sdr = Sdr::from_bits(32, vec![0, 1]).unwrap();
    index.insert(0, &p_short);
    index.insert(1, &p_full);
    let rev: u64 = index.get_revision();
    let mut zero_gpu: DispatchPolicy = DispatchPolicy::new();
    let _: &mut DispatchPolicy = zero_gpu
        .set_batch_gpu_min_overlap(0)
        .set_batch_gpu_resident_work(0)
        .set_batch_gpu_cold_min_queries(0);
    let probe: MockAccelerator = MockAccelerator::new(true, Some(rev), MockMode::Unsorted);
    let (empty_rows, empty_be): (Vec<Vec<BitOverlap>>, ComputeBackend) =
        index.query_overlaps_batch_with_backend(&[], 0, &zero_gpu, Some(&probe));
    assert!(empty_rows.is_empty());
    assert_eq!(empty_be, ComputeBackend::CpuSingle);
    assert_eq!(probe.query_calls.load(Ordering::Relaxed), 0);
    let (norm_rows, norm_be): (Vec<Vec<BitOverlap>>, ComputeBackend) =
        index.query_overlaps_batch_with_backend(&[&p_full], 0, &zero_gpu, Some(&probe));
    assert_eq!(norm_be, ComputeBackend::Gpu);
    assert_eq!(probe.last_min_overlap.load(Ordering::Relaxed), 1);
    assert_eq!(norm_rows[0], index.query_overlaps_min(&p_full, 1));
    let expected_full: Vec<Vec<BitOverlap>> = vec![index.query_overlaps_min(&p_full, 2)];
    let bad_cases: [Vec<BitOverlap>; 4] = [
        vec![BitOverlap::new(1, 1)],
        vec![BitOverlap::new(1, 5)],
        vec![BitOverlap::new(1, 4), BitOverlap::new(1, 4)],
        vec![BitOverlap::new(1, 4), BitOverlap::new(1, 3)],
    ];
    for bad_row in bad_cases {
        let bad: MockAccelerator = MockAccelerator::with_rows(rev, vec![bad_row]);
        let (rows, be): (Vec<Vec<BitOverlap>>, ComputeBackend) =
            index.query_overlaps_batch_with_backend(&[&p_full], 2, &zero_gpu, Some(&bad));
        assert_eq!(be, ComputeBackend::CpuSingle);
        assert_eq!(rows, expected_full);
    }
    let wrong_ok: MockAccelerator = MockAccelerator::with_rows(rev, vec![Vec::new()]);
    let (wok_rows, wok_be): (Vec<Vec<BitOverlap>>, ComputeBackend) =
        index.query_overlaps_batch_with_backend(&[&p_wrong], 1, &zero_gpu, Some(&wrong_ok));
    assert_eq!(wok_be, ComputeBackend::Gpu);
    assert_eq!(wok_rows, vec![Vec::new()]);
    let wrong_bad: MockAccelerator =
        MockAccelerator::with_rows(rev, vec![vec![BitOverlap::new(0, 1)]]);
    let (wbad_rows, wbad_be): (Vec<Vec<BitOverlap>>, ComputeBackend) =
        index.query_overlaps_batch_with_backend(&[&p_wrong], 1, &zero_gpu, Some(&wrong_bad));
    assert_eq!(wbad_be, ComputeBackend::CpuSingle);
    assert_eq!(wbad_rows, vec![Vec::new()]);
    let mut hippo: Hippocampus =
        Hippocampus::with_config(SdrConfig::new(64, 8, 8), HippocampusConfig::default()).unwrap();
    let _: RecordOutcome = hippo
        .record(EpisodeDraft::new(
            1,
            p_short.clone(),
            None,
            EpisodePayload::Raw,
            None,
            5_000,
        ))
        .unwrap();
    let expected_recall: Vec<Vec<EpisodeMatch>> = vec![hippo.recall(&p_full, None, 4, 0)];
    let ok_gpu: MockAccelerator = MockAccelerator::new(true, Some(1), MockMode::Unsorted);
    let ok_hits: Vec<Vec<EpisodeMatch>> =
        hippo.recall_batch(&[&p_full], None, 4, 0, &zero_gpu, Some(&ok_gpu));
    assert_eq!(ok_hits, expected_recall);
    let short_ok_hits: Vec<Vec<EpisodeMatch>> =
        hippo.recall_batch(&[&p_short], None, 4, 0, &zero_gpu, Some(&ok_gpu));
    assert_eq!(short_ok_hits, vec![hippo.recall(&p_short, None, 4, 0)]);
    assert_eq!(short_ok_hits[0][0].get_episode_id(), 0);
    let stale_gpu: MockAccelerator =
        MockAccelerator::with_rows(1, vec![vec![BitOverlap::new(999_999, 3)]]);
    let stale_hits: Vec<Vec<EpisodeMatch>> =
        hippo.recall_batch(&[&p_full], None, 4, 0, &zero_gpu, Some(&stale_gpu));
    assert_eq!(stale_hits, expected_recall);
    let over_gpu: MockAccelerator =
        MockAccelerator::with_rows(1, vec![vec![BitOverlap::new(0, 4)]]);
    let over_hits: Vec<Vec<EpisodeMatch>> =
        hippo.recall_batch(&[&p_full], None, 4, 0, &zero_gpu, Some(&over_gpu));
    assert_eq!(over_hits, expected_recall);
}

#[test]
fn swar_bit_plane_kernel_and_auto_batch_parity() {
    let empty_idx: InvertedBitIndex = InvertedBitIndex::with_width(128);
    let empty_mat: BitPlaneMatrix = BitPlaneMatrix::from_index(&empty_idx).unwrap();
    let q_empty_check: Sdr = Sdr::from_bits(128, vec![0, 1, 2]).unwrap();
    assert!(
        empty_mat
            .query_overlaps_swar(&q_empty_check, 1, None)
            .is_empty()
    );
    let mut odd_idx: InvertedBitIndex = InvertedBitIndex::with_width(128);
    let doc_odd: Sdr = Sdr::from_bits(128, (0..70_u16).collect()).unwrap();
    let doc_short: Sdr = Sdr::from_bits(128, vec![0, 1, 2, 3, 4]).unwrap();
    odd_idx.insert(0, &doc_short);
    odd_idx.insert(15, &doc_odd);
    let odd_mat: BitPlaneMatrix = BitPlaneMatrix::from_index(&odd_idx).unwrap();
    assert_eq!(odd_mat.get_words_per_plane(), 1);
    assert!(
        odd_mat
            .query_overlaps_swar(&doc_short, 1, Some(0))
            .is_empty()
    );
    let wrong_w: Sdr = Sdr::from_bits(64, vec![0, 1]).unwrap();
    assert!(odd_mat.query_overlaps_swar(&wrong_w, 1, None).is_empty());
    assert!(odd_mat.query_overlaps_swar(&doc_short, 10, None).is_empty());
    assert_eq!(
        odd_mat.query_overlaps_swar(&doc_short, 2, None),
        odd_idx.query_overlaps_min(&doc_short, 2)
    );
    assert_eq!(
        odd_mat.query_overlaps_swar(&doc_odd, 3, Some(1)),
        odd_idx.query_top_k_min(&doc_odd, 3, 1)
    );
    let mut multi_word_idx: InvertedBitIndex = InvertedBitIndex::with_width(128);
    for id in [0_u32, 31, 32, 63, 64, 95, 130] {
        multi_word_idx.insert(id, &doc_odd);
    }
    multi_word_idx.insert(1, &doc_short);
    let multi_mat: BitPlaneMatrix = BitPlaneMatrix::from_index(&multi_word_idx).unwrap();
    assert_eq!(
        multi_mat.query_overlaps_swar(&doc_short, 2, Some(3)),
        multi_word_idx.query_top_k_min(&doc_short, 2, 3)
    );
    assert_eq!(
        multi_mat.query_overlaps_swar(&doc_odd, 5, Some(4)),
        multi_word_idx.query_top_k_min(&doc_odd, 5, 4)
    );
    let mut batch_idx: InvertedBitIndex = InvertedBitIndex::with_width(256);
    let mut rng: SeededRng = SeededRng::new(777);
    let mut docs: Vec<Sdr> = Vec::with_capacity(280);
    for id in 0..280_u32 {
        let sdr: Sdr = Sdr::random_block_code(256, 8, &mut rng).unwrap();
        batch_idx.insert(id, &sdr);
        docs.push(sdr);
    }
    let query_refs: Vec<&Sdr> = docs.iter().take(64).collect();
    let expected: Vec<Vec<BitOverlap>> = query_refs
        .iter()
        .map(|q: &&Sdr| batch_idx.query_top_k_min(q, 2, 4))
        .collect();
    let mut single_pol: DispatchPolicy = DispatchPolicy::cpu_only();
    let _: &mut DispatchPolicy = single_pol.set_max_cpu_threads(1);
    let (swar_1t, be_1t): (Vec<Vec<BitOverlap>>, ComputeBackend) =
        batch_idx.query_top_k_batch_with_backend(&query_refs, 2, 4, &single_pol, None);
    assert_eq!(be_1t, ComputeBackend::CpuSingle);
    assert_eq!(swar_1t, expected);
    let mut multi_pol: DispatchPolicy = DispatchPolicy::cpu_only();
    let _: &mut DispatchPolicy = multi_pol
        .set_batch_cpu_mt_work(1)
        .set_batch_cpu_mt_min_queries(1);
    let (swar_mt, _): (Vec<Vec<BitOverlap>>, ComputeBackend) =
        batch_idx.query_top_k_batch_with_backend(&query_refs, 2, 4, &multi_pol, None);
    assert_eq!(swar_mt, expected);
    let (one_q, one_be): (Vec<Vec<BitOverlap>>, ComputeBackend) =
        batch_idx.query_top_k_batch_with_backend(&[&docs[0]], 2, 4, &multi_pol, None);
    assert_eq!(one_be, ComputeBackend::CpuSingle);
    assert_eq!(one_q[0], expected[0]);
    let mut huge_sparse: InvertedBitIndex = InvertedBitIndex::with_width(2048);
    let mut rng2: SeededRng = SeededRng::new(888);
    let mut q_big: Vec<Sdr> = Vec::with_capacity(64);
    for id in 0..260_u32 {
        let sdr: Sdr = Sdr::random_block_code(2048, 64, &mut rng2).unwrap();
        let doc_id: u32 = if id == 259 { 200_000 } else { id };
        huge_sparse.insert(doc_id, &sdr);
        if q_big.len() < 64 {
            q_big.push(sdr);
        }
    }
    let q_big_refs: Vec<&Sdr> = q_big.iter().collect();
    let (fallback_swar, _): (Vec<Vec<BitOverlap>>, ComputeBackend) =
        huge_sparse.query_top_k_batch_with_backend(&q_big_refs, 2, 3, &single_pol, None);
    assert_eq!(
        fallback_swar[0],
        huge_sparse.query_top_k_min(&q_big[0], 2, 3)
    );
    let mut zero_gpu: DispatchPolicy = DispatchPolicy::new();
    let _: &mut DispatchPolicy = zero_gpu
        .set_batch_gpu_min_overlap(1)
        .set_batch_gpu_resident_work(1)
        .set_batch_gpu_cold_min_queries(1);
    let sorted_mock: MockAccelerator = MockAccelerator::with_rows(
        batch_idx.get_revision(),
        vec![batch_idx.query_overlaps_min(&docs[0], 2)],
    );
    let (gpu_top, gpu_be): (Vec<Vec<BitOverlap>>, ComputeBackend) =
        batch_idx.query_top_k_batch_with_backend(&[&docs[0]], 2, 3, &zero_gpu, Some(&sorted_mock));
    assert_eq!(gpu_be, ComputeBackend::Gpu);
    assert_eq!(gpu_top[0], batch_idx.query_top_k_min(&docs[0], 2, 3));
    let mut exact64_idx: InvertedBitIndex = InvertedBitIndex::with_width(128);
    let wide_doc: Sdr = Sdr::from_bits(128, (0..70_u16).collect()).unwrap();
    let fast_doc: Sdr = Sdr::from_bits(128, vec![0, 1, 2, 3, 4, 5]).unwrap();
    for id in 0..64_u32 {
        exact64_idx.insert(id, if id % 2 == 0 { &wide_doc } else { &fast_doc });
    }
    let exact64_mat: BitPlaneMatrix = BitPlaneMatrix::from_index(&exact64_idx).unwrap();
    assert_eq!(exact64_mat.get_words_per_plane(), 2);
    assert_eq!(
        exact64_mat.query_overlaps_swar(&fast_doc, 2, Some(8)),
        exact64_idx.query_top_k_min(&fast_doc, 2, 8)
    );
    assert_eq!(
        exact64_mat.query_overlaps_swar(&wide_doc, 5, Some(8)),
        exact64_idx.query_top_k_min(&wide_doc, 5, 8)
    );
    let mut cache_idx: InvertedBitIndex = InvertedBitIndex::with_width(256);
    for (id, sdr) in docs.iter().enumerate() {
        cache_idx.insert(id as u32, sdr);
    }
    let (warm_a, _): (Vec<Vec<BitOverlap>>, ComputeBackend) =
        cache_idx.query_top_k_batch_with_backend(&query_refs, 2, 4, &single_pol, None);
    let (warm_b, _): (Vec<Vec<BitOverlap>>, ComputeBackend) =
        cache_idx.query_top_k_batch_with_backend(&query_refs, 2, 4, &single_pol, None);
    assert_eq!(warm_a, warm_b);
    cache_idx.insert(280, &docs[0]);
    let (warm_c, _): (Vec<Vec<BitOverlap>>, ComputeBackend) =
        cache_idx.query_top_k_batch_with_backend(&query_refs, 2, 4, &single_pol, None);
    assert!(!warm_c[0].is_empty());
    let mut simd_idx: InvertedBitIndex = InvertedBitIndex::with_width(512);
    let mut rng_simd: SeededRng = SeededRng::new(2026);
    let mut simd_docs: Vec<Sdr> = Vec::with_capacity(520);
    for id in 0..520_u32 {
        let base_sdr: Sdr = Sdr::random_block_code(512, 32, &mut rng_simd).unwrap();
        let mut raw_bits: Vec<u16> = base_sdr.get_bits().clone();
        for extra in 0..5_u16 {
            raw_bits.push((id as u16 + extra * 97) % 512);
        }
        raw_bits.sort_unstable();
        raw_bits.dedup();
        let sdr: Sdr = Sdr::from_bits(512, raw_bits).unwrap();
        simd_idx.insert(id, &sdr);
        simd_docs.push(sdr);
    }
    let simd_mat: BitPlaneMatrix = BitPlaneMatrix::from_index(&simd_idx).unwrap();
    for q_idx in [0_usize, 17, 127, 255, 519] {
        let q: &Sdr = &simd_docs[q_idx];
        assert_eq!(
            simd_mat.query_overlaps_swar(q, 5, Some(10)),
            simd_idx.query_top_k_min(q, 5, 10)
        );
        assert_eq!(
            simd_mat.query_overlaps_swar(q, q.len() as u32, None),
            simd_idx.query_overlaps_min(q, q.len() as u32)
        );
    }
    let simd_q_refs: Vec<&Sdr> = simd_docs.iter().take(64).collect();
    let (mt_first, mt_be1): (Vec<Vec<BitOverlap>>, ComputeBackend) =
        simd_idx.query_top_k_batch_with_backend(&simd_q_refs, 4, 8, &multi_pol, None);
    let (mt_second, mt_be2): (Vec<Vec<BitOverlap>>, ComputeBackend) =
        simd_idx.query_top_k_batch_with_backend(&simd_q_refs, 4, 8, &multi_pol, None);
    assert_eq!(mt_be1, mt_be2);
    assert_eq!(mt_first, mt_second);
    let expected_mt0: Vec<BitOverlap> = simd_idx.query_top_k_min(&simd_docs[0], 4, 8);
    assert_eq!(mt_second[0], expected_mt0);
    simd_idx.insert(520, &simd_docs[0]);
    let (mt_after, _): (Vec<Vec<BitOverlap>>, ComputeBackend) =
        simd_idx.query_top_k_batch_with_backend(&simd_q_refs, 4, 8, &multi_pol, None);
    assert_eq!(mt_after[0], simd_idx.query_top_k_min(&simd_docs[0], 4, 8));
    let mut tail_neon_idx: InvertedBitIndex = InvertedBitIndex::with_width(512);
    for id in 0..=100_u32 {
        tail_neon_idx.insert(id, &simd_docs[id as usize]);
    }
    let tail_neon_mat: BitPlaneMatrix = BitPlaneMatrix::from_index(&tail_neon_idx).unwrap();
    assert_eq!(tail_neon_mat.get_words_per_plane(), 4);
    assert_eq!(
        tail_neon_mat.query_overlaps_swar(&simd_docs[100], 5, Some(5)),
        tail_neon_idx.query_top_k_min(&simd_docs[100], 5, 5)
    );
    let tail_zero_q: Sdr = Sdr::from_bits(512, (0..20_u16).collect()).unwrap();
    assert!(
        tail_neon_mat
            .query_overlaps_swar(&tail_zero_q, 20, Some(5))
            .is_empty()
    );
}

#[test]
fn bit_plane_matrix_multi_query_batch4_parity_and_throughput() {
    let mut rng: SeededRng = SeededRng::new(4242);
    let mut index: InvertedBitIndex = InvertedBitIndex::with_width(1024);
    let mut docs: Vec<Sdr> = Vec::with_capacity(2048);
    for id in 0..2048_u32 {
        let sdr: Sdr = Sdr::random_block_code(1024, 32, &mut rng).unwrap();
        index.insert(id, &sdr);
        docs.push(sdr);
    }
    let matrix: BitPlaneMatrix = BitPlaneMatrix::from_index(&index).unwrap();
    let mut queries: Vec<Sdr> = Vec::with_capacity(512);
    for idx in 0..512_usize {
        if idx < 256 {
            let base: &[u16] = docs[idx / 16].get_bits();
            let mut bits: Vec<u16> = base[..20].to_vec();
            for extra in 0..16_u16 {
                bits.push(((idx as u16 * 37 + extra * 53) % 1024).min(1023));
            }
            bits.sort_unstable();
            bits.dedup();
            queries.push(Sdr::from_bits(1024, bits).unwrap());
        } else {
            queries.push(Sdr::random_block_code(1024, 32, &mut rng).unwrap());
        }
    }
    let q_refs: Vec<&Sdr> = queries.iter().collect();
    let batch_res: Vec<Vec<BitOverlap>> = matrix.query_overlaps_batch_swar(&q_refs, 6, Some(10));
    for (idx, q) in queries.iter().enumerate() {
        let expected: Vec<BitOverlap> = matrix.query_overlaps_swar(q, 6, Some(10));
        assert_eq!(batch_res[idx], expected);
    }
    let empty_mat: BitPlaneMatrix = BitPlaneMatrix::default();
    assert_eq!(
        empty_mat.query_overlaps_batch_swar(&q_refs[..4], 4, Some(5)),
        vec![Vec::new(); 4]
    );
    assert_eq!(
        matrix.query_overlaps_batch_swar(&q_refs[..4], 4, Some(0)),
        vec![Vec::new(); 4]
    );
    let wide_q: Sdr = Sdr::from_bits(1024, (0..70_u16).collect()).unwrap();
    let short_q: Sdr = Sdr::from_bits(1024, vec![1, 2]).unwrap();
    let wrong_w_q: Sdr = Sdr::from_bits(512, vec![1, 2, 3, 4, 5, 6]).unwrap();
    let mixed: Vec<&Sdr> = vec![
        &queries[0],
        &wide_q,
        &short_q,
        &wrong_w_q,
        &queries[1],
        &queries[2],
        &queries[3],
    ];
    let mixed_res: Vec<Vec<BitOverlap>> = matrix.query_overlaps_batch_swar(&mixed, 4, Some(5));
    for (idx, &q) in mixed.iter().enumerate() {
        assert_eq!(mixed_res[idx], matrix.query_overlaps_swar(q, 4, Some(5)));
    }
    for cap in [60_u32, 100_u32, 190_u32, 220_u32] {
        let mut small_idx: InvertedBitIndex = InvertedBitIndex::with_width(1024);
        for id in 0..cap {
            small_idx.insert(id, &docs[id as usize]);
        }
        let small_mat: BitPlaneMatrix = BitPlaneMatrix::from_index(&small_idx).unwrap();
        let small_batch: Vec<Vec<BitOverlap>> =
            small_mat.query_overlaps_batch_swar(&q_refs[..8], 5, Some(8));
        for (i, &q) in q_refs[..8].iter().enumerate() {
            assert_eq!(small_batch[i], small_mat.query_overlaps_swar(q, 5, Some(8)));
        }
        let empty_batch: Vec<Vec<BitOverlap>> =
            small_mat.query_overlaps_batch_swar(&q_refs[..4], 32, Some(8));
        for row in empty_batch {
            assert!(row.is_empty());
        }
    }
    let mut wide_w_idx: InvertedBitIndex = InvertedBitIndex::with_width(4160);
    let wide_q0: Sdr = Sdr::from_bits(4160, (0..12_u16).collect()).unwrap();
    let wide_q1: Sdr = Sdr::from_bits(4160, (0..12_u16).collect()).unwrap();
    for id in 0..128_u32 {
        wide_w_idx.insert(id, &wide_q0);
    }
    let wide_w_mat: BitPlaneMatrix = BitPlaneMatrix::from_index(&wide_w_idx).unwrap();
    let wide_w_batch: Vec<Vec<BitOverlap>> =
        wide_w_mat.query_overlaps_batch_swar(&[&wide_q0, &wide_q1], 6, Some(4));
    assert_eq!(
        wide_w_batch[0],
        wide_w_mat.query_overlaps_swar(&wide_q0, 6, Some(4))
    );
    assert_eq!(
        wide_w_batch[1],
        wide_w_mat.query_overlaps_swar(&wide_q1, 6, Some(4))
    );
    let part_q0: Sdr = Sdr::from_bits(1024, (0..12_u16).collect()).unwrap();
    let part_q1: Sdr = Sdr::from_bits(1024, (0..12_u16).collect()).unwrap();
    let part_q2: Sdr = Sdr::from_bits(1024, (6..18_u16).collect()).unwrap();
    let part_res: Vec<Vec<BitOverlap>> =
        matrix.query_overlaps_batch_swar(&[&part_q0, &part_q1, &part_q2], 4, Some(5));
    assert_eq!(
        part_res[0],
        matrix.query_overlaps_swar(&part_q0, 4, Some(5))
    );
    assert_eq!(
        part_res[1],
        matrix.query_overlaps_swar(&part_q1, 4, Some(5))
    );
    assert_eq!(
        part_res[2],
        matrix.query_overlaps_swar(&part_q2, 4, Some(5))
    );
    let mut mt_policy: DispatchPolicy = DispatchPolicy::with_mode(ComputeMode::Cpu);
    let _: &mut DispatchPolicy = mt_policy.set_batch_cpu_mt_work(1);
    let (mt_res, mt_be): (Vec<Vec<BitOverlap>>, ComputeBackend) =
        index.query_top_k_batch_with_backend(&q_refs, 6, 10, &mt_policy, None);
    assert_eq!(mt_res, batch_res);
    sleep(Duration::from_millis(5));
    let mut cap2_policy: DispatchPolicy = mt_policy;
    let _: &mut DispatchPolicy = cap2_policy.set_max_cpu_threads(2);
    let (cap2_res, cap2_be): (Vec<Vec<BitOverlap>>, ComputeBackend) =
        index.query_top_k_batch_with_backend(&q_refs[..64], 6, 10, &cap2_policy, None);
    assert_eq!(cap2_be, ComputeBackend::CpuMulti);
    assert_eq!(cap2_res, batch_res[..64]);
    let (post_res, post_be): (Vec<Vec<BitOverlap>>, ComputeBackend) =
        index.query_top_k_batch_with_backend(&q_refs[..8], 1, 5, &mt_policy, None);
    assert_eq!(post_be, ComputeBackend::CpuMulti);
    assert_eq!(post_res[0], index.query_top_k_min(&queries[0], 1, 5));
    thread::scope(|scope: &Scope<'_, '_>| {
        let mut handles: Vec<ScopedJoinHandle<'_, Vec<Vec<BitOverlap>>>> = Vec::with_capacity(4);
        for _ in 0..4usize {
            let h: ScopedJoinHandle<'_, Vec<Vec<BitOverlap>>> = scope.spawn(|| {
                let mut last: Vec<Vec<BitOverlap>> = Vec::new();
                for _ in 0..4usize {
                    let (rows, _): (Vec<Vec<BitOverlap>>, ComputeBackend) = index
                        .query_top_k_batch_with_backend(&q_refs[..64], 6, 10, &mt_policy, None);
                    last = rows;
                }
                last
            });
            handles.push(h);
        }
        for h in handles {
            assert_eq!(h.join().unwrap(), batch_res[..64]);
        }
    });
    let iters: usize = 8;
    let start_1t: Instant = Instant::now();
    let mut h1: usize = 0;
    for _ in 0..iters {
        let rows: Vec<Vec<BitOverlap>> =
            matrix.query_overlaps_batch_swar(black_box(&q_refs), 6, Some(10));
        h1 += black_box(rows.len());
    }
    let qps_1t: f64 = (iters * q_refs.len()) as f64 / start_1t.elapsed().as_secs_f64();
    let start_mt: Instant = Instant::now();
    let mut hm: usize = 0;
    for _ in 0..iters {
        let (rows, _): (Vec<Vec<BitOverlap>>, ComputeBackend) =
            index.query_top_k_batch_with_backend(black_box(&q_refs), 6, 10, &mt_policy, None);
        hm += black_box(rows.len());
    }
    let qps_mt: f64 = (iters * q_refs.len()) as f64 / start_mt.elapsed().as_secs_f64();
    black_box((h1, hm, mt_be));
    println!(
        "[bench sparse-engram] swar_2048x512_1t={:.0}q/s swar_2048x512_mt={:.0}q/s",
        qps_1t, qps_mt
    );
}

#[test]
fn bit_plane_matrix_scattered_correlated_and_uncorrelated_large_batch_parity() {
    let mut rng: SeededRng = SeededRng::new(9090);
    let mut index: InvertedBitIndex = InvertedBitIndex::with_width(1024);
    for id in 0..1030_u32 {
        let sdr: Sdr = Sdr::random_block_code(1024, 32, &mut rng).unwrap();
        index.insert(id, &sdr);
    }
    let matrix: BitPlaneMatrix = BitPlaneMatrix::from_index(&index).unwrap();
    let mut topics: Vec<Vec<u16>> = Vec::with_capacity(8);
    for _ in 0..8usize {
        let sdr: Sdr = Sdr::random_block_code(1024, 32, &mut rng).unwrap();
        topics.push(sdr.get_bits()[..20].to_vec());
    }
    let mut queries: Vec<Sdr> = Vec::with_capacity(270);
    for idx in 0..270usize {
        let mut bits: Vec<u16> = topics[idx % 8].clone();
        for extra in 0..10_u16 {
            bits.push(((idx as u16 * 29 + extra * 71) % 1024).min(1023));
        }
        bits.sort_unstable();
        bits.dedup();
        queries.push(Sdr::from_bits(1024, bits).unwrap());
    }
    let q_refs: Vec<&Sdr> = queries.iter().collect();
    let batch_res: Vec<Vec<BitOverlap>> = matrix.query_overlaps_batch_swar(&q_refs, 4, Some(8));
    assert_eq!(batch_res.len(), queries.len());
    for (idx, q) in queries.iter().enumerate() {
        assert_eq!(batch_res[idx], matrix.query_overlaps_swar(q, 4, Some(8)));
    }
    let mut ultra_idx: InvertedBitIndex = InvertedBitIndex::with_width(2560);
    for id in 0..520_u32 {
        let sdr: Sdr = Sdr::random_block_code(2560, 20, &mut rng).unwrap();
        ultra_idx.insert(id, &sdr);
    }
    let ultra_mat: BitPlaneMatrix = BitPlaneMatrix::from_index(&ultra_idx).unwrap();
    let ultra_qs: Vec<Sdr> = (0..10usize)
        .map(|_: usize| Sdr::random_block_code(2560, 20, &mut rng).unwrap())
        .collect();
    let ultra_refs: Vec<&Sdr> = ultra_qs.iter().collect();
    let ultra_res: Vec<Vec<BitOverlap>> =
        ultra_mat.query_overlaps_batch_swar(&ultra_refs, 2, Some(4));
    assert_eq!(ultra_res.len(), ultra_qs.len());
    for (idx, q) in ultra_qs.iter().enumerate() {
        assert_eq!(ultra_res[idx], ultra_mat.query_overlaps_swar(q, 2, Some(4)));
    }
    let mut mid_idx: InvertedBitIndex = InvertedBitIndex::with_width(2048);
    for id in 0..520_u32 {
        let sdr: Sdr = Sdr::random_block_code(2048, 64, &mut rng).unwrap();
        mid_idx.insert(id, &sdr);
    }
    let mid_mat: BitPlaneMatrix = BitPlaneMatrix::from_index(&mid_idx).unwrap();
    let mid_qs: Vec<Sdr> = (0..10usize)
        .map(|_: usize| Sdr::random_block_code(2048, 64, &mut rng).unwrap())
        .collect();
    let mid_refs: Vec<&Sdr> = mid_qs.iter().collect();
    let mid_res: Vec<Vec<BitOverlap>> = mid_mat.query_overlaps_batch_swar(&mid_refs, 2, Some(4));
    assert_eq!(mid_res.len(), mid_qs.len());
    for (idx, q) in mid_qs.iter().enumerate() {
        assert_eq!(mid_res[idx], mid_mat.query_overlaps_swar(q, 2, Some(4)));
    }
    let mut pack_idx: InvertedBitIndex = InvertedBitIndex::with_width(128);
    for id in 0..8_200_u32 {
        let sdr: Sdr = Sdr::random_block_code(128, 16, &mut rng).unwrap();
        pack_idx.insert(id, &sdr);
    }
    let pack_mat: BitPlaneMatrix = BitPlaneMatrix::from_index(&pack_idx).unwrap();
    let pack_qs: Vec<Sdr> = (0..64usize)
        .map(|_: usize| Sdr::random_block_code(128, 16, &mut rng).unwrap())
        .collect();
    let pack_refs: Vec<&Sdr> = pack_qs.iter().collect();
    let pack_res: Vec<Vec<BitOverlap>> = pack_mat.query_overlaps_batch_swar(&pack_refs, 3, Some(6));
    assert_eq!(pack_res.len(), pack_qs.len());
    for (idx, q) in pack_qs.iter().enumerate() {
        assert_eq!(pack_res[idx], pack_mat.query_overlaps_swar(q, 3, Some(6)));
    }
    let mut mt_var: DispatchPolicy = DispatchPolicy::with_mode(ComputeMode::Cpu);
    let _: &mut DispatchPolicy = mt_var.set_batch_cpu_mt_work(1);
    for max_t in [2usize, 0, 3, 2, 4, 0] {
        let _: &mut DispatchPolicy = mt_var.set_max_cpu_threads(max_t);
        let (rows, be): (Vec<Vec<BitOverlap>>, ComputeBackend) =
            pack_idx.query_top_k_batch_with_backend(&pack_refs, 3, 6, &mt_var, None);
        assert_eq!(be, ComputeBackend::CpuMulti);
        assert_eq!(rows, pack_res);
    }
}

#[test]
fn bit_plane_matrix_dynamic_topk_pruning_and_exact_early_exit_parity() {
    let mut rng: SeededRng = SeededRng::new(4242);
    let mut index: InvertedBitIndex = InvertedBitIndex::with_width(512);
    let hot_a: Sdr = Sdr::random_block_code(512, 16, &mut rng).unwrap();
    let hot_b: Sdr = Sdr::random_block_code(512, 16, &mut rng).unwrap();
    for id in 0..8_500_u32 {
        let sdr: Sdr = if id < 12 {
            hot_a.clone()
        } else if id < 24 {
            hot_b.clone()
        } else {
            Sdr::random_block_code(512, 16, &mut rng).unwrap()
        };
        index.insert(id, &sdr);
    }
    let mat: BitPlaneMatrix = BitPlaneMatrix::from_index(&index).unwrap();
    let mut queries: Vec<Sdr> = Vec::with_capacity(48);
    queries.push(hot_a.clone());
    queries.push(hot_b.clone());
    for _ in 2..48usize {
        queries.push(Sdr::random_block_code(512, 16, &mut rng).unwrap());
    }
    let q_refs: Vec<&Sdr> = queries.iter().collect();
    for (min_ov, top_k) in [
        (4usize, Some(5usize)),
        (8usize, Some(5usize)),
        (12usize, Some(4usize)),
        (20usize, Some(3usize)),
        (24usize, None),
    ] {
        let got: Vec<Vec<BitOverlap>> = mat.query_overlaps_batch_swar(&q_refs, min_ov, top_k);
        assert_eq!(got.len(), queries.len());
        for (idx, q) in queries.iter().enumerate() {
            let expected: Vec<BitOverlap> = mat.query_overlaps_swar(q, min_ov as u32, top_k);
            assert_eq!(got[idx], expected);
        }
    }
    let mut small_idx: InvertedBitIndex = InvertedBitIndex::with_width(512);
    let short_q: Sdr = Sdr::from_bits(512, (0..10_u16).collect()).unwrap();
    let tiny_q: Sdr = Sdr::from_bits(512, vec![0, 1, 2, 3]).unwrap();
    for id in 0..2_115_u32 {
        let sdr: Sdr = if id < 6 {
            hot_a.clone()
        } else if id == 6 {
            short_q.clone()
        } else {
            Sdr::random_block_code(512, 16, &mut rng).unwrap()
        };
        small_idx.insert(id, &sdr);
    }
    let small_mat: BitPlaneMatrix = BitPlaneMatrix::from_index(&small_idx).unwrap();
    let mut small_qs: Vec<&Sdr> = queries.iter().take(6).collect();
    small_qs.push(&short_q);
    small_qs.push(&tiny_q);
    assert_eq!(
        small_mat.query_overlaps_swar(&tiny_q, 2, Some(4)),
        small_mat.query_overlaps_batch_swar(&[&tiny_q], 2, Some(4))[0]
    );
    for (min_ov, top_k) in [
        (8usize, None),
        (8usize, Some(4usize)),
        (8usize, Some(2usize)),
        (20usize, Some(3usize)),
    ] {
        let got: Vec<Vec<BitOverlap>> =
            small_mat.query_overlaps_batch_swar(&small_qs, min_ov, top_k);
        for (idx, &q) in small_qs.iter().enumerate() {
            assert_eq!(
                got[idx],
                small_mat.query_overlaps_swar(q, min_ov as u32, top_k)
            );
        }
    }
}

#[test]
fn bit_plane_matrix_jaccard_paired_2q_five_plane_exact_parity() {
    let mut rng: SeededRng = SeededRng::new(9001);
    let mut index: InvertedBitIndex = InvertedBitIndex::with_width(512);
    let full32: Sdr = Sdr::from_bits(512, (0..32_u16).collect()).unwrap();
    let unpaired_doc: Sdr = Sdr::from_bits(512, (480..491_u16).collect()).unwrap();
    let shared_base: Vec<u16> = (0..12_u16).collect();
    for id in 0..8_500_u32 {
        let sdr: Sdr = if id == 7 || id == 520 || id == 4_100 {
            full32.clone()
        } else if id == 11 || id == 19 {
            unpaired_doc.clone()
        } else {
            Sdr::random_block_code(512, 32, &mut rng).unwrap()
        };
        index.insert(id, &sdr);
    }
    let mat: BitPlaneMatrix = BitPlaneMatrix::from_index(&index).unwrap();
    let mut queries: Vec<Sdr> = Vec::with_capacity(65);
    queries.push(full32.clone());
    for pair_idx in 0..16usize {
        let mut bits_a: Vec<u16> = shared_base.clone();
        let mut bits_b: Vec<u16> = shared_base.clone();
        let off_a: u16 = 32 + ((pair_idx as u16) * 20);
        let off_b: u16 = 32 + (((pair_idx + 1) as u16) * 20);
        for j in 0..20_u16 {
            bits_a.push((off_a + j) % 512);
            bits_b.push((off_b + j) % 512);
        }
        bits_a.sort_unstable();
        bits_a.dedup();
        bits_b.sort_unstable();
        bits_b.dedup();
        queries.push(Sdr::from_bits(512, bits_a).unwrap());
        queries.push(Sdr::from_bits(512, bits_b).unwrap());
    }
    queries.push(Sdr::from_bits(512, (100..131_u16).collect()).unwrap());
    queries.push(Sdr::from_bits(512, (100..133_u16).collect()).unwrap());
    for shared_cnt in [2_usize, 3, 4, 5, 6, 7] {
        let base_off: u16 = 200 + ((shared_cnt as u16) - 2) * 40;
        let mut qa: Vec<u16> = (0..shared_cnt as u16).map(|k: u16| base_off + k).collect();
        let mut qb: Vec<u16> = qa.clone();
        for j in 0..10_u16 {
            qa.push(base_off + 10 + j);
            qb.push(base_off + 22 + j);
        }
        queries.push(Sdr::from_bits(512, qa).unwrap());
        queries.push(Sdr::from_bits(512, qb).unwrap());
    }
    while queries.len() < 65 {
        queries.push(Sdr::random_block_code(512, 32, &mut rng).unwrap());
    }
    let q_refs: Vec<&Sdr> = queries.iter().collect();
    for (min_ov, top_k) in [
        (1usize, Some(4usize)),
        (2usize, Some(5usize)),
        (3usize, Some(5usize)),
        (4usize, Some(6usize)),
        (5usize, Some(10usize)),
        (6usize, Some(8usize)),
        (7usize, Some(6usize)),
        (8usize, Some(6usize)),
        (9usize, Some(4usize)),
        (32usize, None),
    ] {
        let got: Vec<Vec<BitOverlap>> = mat.query_overlaps_batch_swar(&q_refs, min_ov, top_k);
        assert_eq!(got.len(), queries.len());
        for (idx, q) in queries.iter().enumerate() {
            let expected: Vec<BitOverlap> = mat.query_overlaps_swar(q, min_ov as u32, top_k);
            assert_eq!(got[idx], expected);
        }
    }
    let mut short_qs: Vec<Sdr> = Vec::with_capacity(37);
    for i in 0..36usize {
        let mut bits: Vec<u16> = (0..8_u16).collect();
        let off: u16 = 8 + ((i as u16) * 3);
        for j in 0..3_u16 {
            bits.push((off + j) % 450);
        }
        bits.sort_unstable();
        bits.dedup();
        short_qs.push(Sdr::from_bits(512, bits).unwrap());
    }
    short_qs.push(unpaired_doc.clone());
    let short_refs: Vec<&Sdr> = short_qs.iter().collect();
    for thr in [8usize, 9] {
        let got_short: Vec<Vec<BitOverlap>> = mat.query_overlaps_batch_swar(&short_refs, thr, None);
        for (idx, q) in short_qs.iter().enumerate() {
            assert_eq!(got_short[idx], mat.query_overlaps_swar(q, thr as u32, None));
        }
    }
    let mut sat_qs: Vec<Sdr> = Vec::with_capacity(35);
    sat_qs.push(full32.clone());
    sat_qs.push(Sdr::from_bits(512, (0..32_u16).collect()).unwrap());
    for i in 0..32usize {
        let mut bits: Vec<u16> = (0..8_u16).collect();
        for j in 0..24_u16 {
            bits.push(32 + ((i as u16) * 7 + j) % 400);
        }
        bits.sort_unstable();
        bits.dedup();
        sat_qs.push(Sdr::from_bits(512, bits).unwrap());
    }
    sat_qs.push(unpaired_doc);
    let sat_refs: Vec<&Sdr> = sat_qs.iter().collect();
    let got_sat: Vec<Vec<BitOverlap>> = mat.query_overlaps_batch_swar(&sat_refs, 8, Some(2));
    for (idx, q) in sat_qs.iter().enumerate() {
        assert_eq!(got_sat[idx], mat.query_overlaps_swar(q, 8, Some(2)));
    }
}

#[test]
fn bit_plane_matrix_packed_2q_prescaled_offsets_all_shared_lengths_exact() {
    let mut rng: SeededRng = SeededRng::new(0x5A17_C0DE);
    let mut index: InvertedBitIndex = InvertedBitIndex::with_width(2_560);
    let mut id: u32 = 0;
    while id < 8_400 {
        let sdr: Sdr = Sdr::random_block_code(2_560, 32, &mut rng).unwrap();
        index.insert(id, &sdr);
        id += 1;
    }
    let wide_doc_bits: Vec<u16> = (0..44_u16).map(|i: u16| i * 55 + 1).collect();
    let wide_doc: Sdr = Sdr::from_bits(2_560, wide_doc_bits.clone()).unwrap();
    index.insert(42, &wide_doc);
    index.insert(4_200, &wide_doc);
    let mat: BitPlaneMatrix = BitPlaneMatrix::from_index(&index).unwrap();
    let mut queries: Vec<Sdr> = Vec::new();
    for shared_cnt in [2_usize, 3, 4, 5, 6, 7, 8, 9, 12] {
        let base_off: u16 = (shared_cnt as u16) * 200;
        let mut qa: Vec<u16> = (0..shared_cnt as u16).map(|k: u16| base_off + k).collect();
        let mut qb: Vec<u16> = qa.clone();
        for j in 0..16_u16 {
            qa.push(base_off + 20 + j);
            qb.push(base_off + 40 + j);
        }
        queries.push(Sdr::from_bits(2_560, qa).unwrap());
        queries.push(Sdr::from_bits(2_560, qb).unwrap());
    }
    let mut wide_a: Vec<u16> = wide_doc_bits[..42].to_vec();
    let mut wide_b: Vec<u16> = wide_doc_bits[..12].to_vec();
    for j in 0..30_u16 {
        wide_b.push(2_100 + j * 11);
    }
    wide_a.sort_unstable();
    wide_b.sort_unstable();
    queries.push(Sdr::from_bits(2_560, wide_a).unwrap());
    queries.push(Sdr::from_bits(2_560, wide_b).unwrap());
    while queries.len() < 40 {
        queries.push(Sdr::random_block_code(2_560, 32, &mut rng).unwrap());
    }
    for blk in 0..70u16 {
        let bits: Vec<u16> = (blk * 32..blk * 32 + 32).collect();
        queries.push(Sdr::from_bits(2_560, bits).unwrap());
    }
    let q_refs: Vec<&Sdr> = queries.iter().collect();
    for (thr, top_k) in [
        (3usize, Some(5usize)),
        (5usize, None),
        (7usize, Some(4usize)),
    ] {
        let got: Vec<Vec<BitOverlap>> = mat.query_overlaps_batch_swar(&q_refs, thr, top_k);
        assert_eq!(got.len(), queries.len());
        for (idx, q) in queries.iter().enumerate() {
            assert_eq!(got[idx], mat.query_overlaps_swar(q, thr as u32, top_k));
        }
    }
}

#[test]
fn bit_plane_matrix_uniform_fast_thr_all_arms_and_super8_parity() {
    let mut rng: SeededRng = SeededRng::new(0x1337_BEEF);
    let mut full_idx: InvertedBitIndex = InvertedBitIndex::with_width(64);
    for id in 0..9_216_u32 {
        let sdr: Sdr = Sdr::random_block_code(64, 4, &mut rng).unwrap();
        full_idx.insert(id, &sdr);
    }
    let full_mat: BitPlaneMatrix = BitPlaneMatrix::from_index(&full_idx).unwrap();
    let mut queries: Vec<Sdr> = Vec::new();
    for tail in [1_u16, 2, 3, 4, 5, 6, 7, 8, 9, 12, 16, 17, 25, 26, 27, 28] {
        let s_cnt: u16 = 4;
        let mut qa: Vec<u16> = (0..s_cnt).collect();
        let mut qb: Vec<u16> = (0..s_cnt).collect();
        for j in 0..tail {
            qa.push(4 + j);
            qb.push(32 + (j % 28));
        }
        qa.sort_unstable();
        qa.dedup();
        qb.sort_unstable();
        qb.dedup();
        queries.push(Sdr::from_bits(64, qa).unwrap());
        queries.push(Sdr::from_bits(64, qb).unwrap());
    }
    let cover_all_a: Sdr = Sdr::from_bits(64, (0..32_u16).collect()).unwrap();
    let cover_all_b: Sdr = Sdr::from_bits(64, (32..64_u16).collect()).unwrap();
    queries.push(cover_all_a);
    queries.push(cover_all_b);
    let mut wide_s8_a: Vec<u16> = (0..32_u16).collect();
    let mut wide_s8_b: Vec<u16> = (0..8_u16).collect();
    for j in 0..24_u16 {
        wide_s8_b.push(32 + j);
    }
    wide_s8_a.sort_unstable();
    wide_s8_b.sort_unstable();
    queries.push(Sdr::from_bits(64, wide_s8_a).unwrap());
    queries.push(Sdr::from_bits(64, wide_s8_b).unwrap());
    queries.push(Sdr::from_bits(64, vec![0, 1, 2, 3]).unwrap());
    queries.push(Sdr::from_bits(64, vec![0, 1, 2, 3, 60]).unwrap());
    queries.push(Sdr::from_bits(64, vec![10, 11, 12, 13, 61]).unwrap());
    queries.push(Sdr::from_bits(64, vec![10, 11, 12, 13]).unwrap());
    queries.push(Sdr::from_bits(64, (0..34_u16).collect()).unwrap());
    let mut q34_b: Vec<u16> = (0..4_u16).collect();
    for j in 0..30_u16 {
        q34_b.push(34 + j);
    }
    queries.push(Sdr::from_bits(64, q34_b).unwrap());
    let q_refs: Vec<&Sdr> = queries.iter().collect();
    for thr in 1..=8usize {
        let got: Vec<Vec<BitOverlap>> = full_mat.query_overlaps_batch_swar(&q_refs, thr, Some(4));
        for (idx, q) in queries.iter().enumerate() {
            assert_eq!(
                got[idx],
                full_mat.query_overlaps_swar(q, thr as u32, Some(4))
            );
        }
    }
    let got_none: Vec<Vec<BitOverlap>> = full_mat.query_overlaps_batch_swar(&q_refs, 6, None);
    for (idx, q) in queries.iter().enumerate() {
        assert_eq!(got_none[idx], full_mat.query_overlaps_swar(q, 6, None));
    }
    let short_only: Vec<Sdr> = (0..34usize)
        .map(|i: usize| {
            let b0: u16 = ((i / 2) * 3) as u16 % 58;
            Sdr::from_bits(64, vec![b0, b0 + 1, b0 + 2, b0 + 3 + ((i & 1) as u16)]).unwrap()
        })
        .collect();
    let short_refs: Vec<&Sdr> = short_only.iter().collect();
    let got_short: Vec<Vec<BitOverlap>> = full_mat.query_overlaps_batch_swar(&short_refs, 5, None);
    for (idx, q) in short_only.iter().enumerate() {
        assert_eq!(got_short[idx], full_mat.query_overlaps_swar(q, 5, None));
    }
    let mut wide_idx: InvertedBitIndex = InvertedBitIndex::with_width(128);
    for id in 0..8_192_u32 {
        let sdr: Sdr = Sdr::random_block_code(128, 8, &mut rng).unwrap();
        wide_idx.insert(id, &sdr);
    }
    let wide_mat: BitPlaneMatrix = BitPlaneMatrix::from_index(&wide_idx).unwrap();
    let mut wide_qs: Vec<Sdr> = Vec::with_capacity(34);
    for pair_i in 0..17usize {
        let base: u16 = ((pair_i % 2) * 64) as u16;
        let mut qa: Vec<u16> = (0..4_u16).map(|k: u16| base + k).collect();
        let mut qb: Vec<u16> = qa.clone();
        for j in 0..30_u16 {
            qa.push(base + 4 + j);
            qb.push(base + 34 + j);
        }
        wide_qs.push(Sdr::from_bits(128, qa).unwrap());
        wide_qs.push(Sdr::from_bits(128, qb).unwrap());
    }
    let wide_refs: Vec<&Sdr> = wide_qs.iter().collect();
    let got_wide: Vec<Vec<BitOverlap>> = wide_mat.query_overlaps_batch_swar(&wide_refs, 5, Some(4));
    for (idx, q) in wide_qs.iter().enumerate() {
        assert_eq!(got_wide[idx], wide_mat.query_overlaps_swar(q, 5, Some(4)));
    }
}

#[test]
fn bit_plane_matrix_packed32_trailing_block_sat4_and_singles_parity() {
    let mut rng: SeededRng = SeededRng::new(0xBEEF_4242);
    let mut idx: InvertedBitIndex = InvertedBitIndex::with_width(132);
    for id in 0..9_344_u32 {
        let base_sdr: Sdr = Sdr::random_block_code(128, 8, &mut rng).unwrap();
        let mut bits: Vec<u16> = base_sdr.get_bits().to_vec();
        if id < 32 {
            bits.push(128);
            bits.push(129);
        }
        let sdr: Sdr = Sdr::from_bits(132, bits).unwrap();
        idx.insert(id, &sdr);
    }
    let mat: BitPlaneMatrix = BitPlaneMatrix::from_index(&idx).unwrap();
    let mut queries: Vec<Sdr> = Vec::with_capacity(42);
    for p in 0..14_usize {
        let base: u16 = ((p % 4) * 20) as u16;
        let mut qa: Vec<u16> = (0..10_u16).map(|k: u16| base + k).collect();
        let mut qb: Vec<u16> = qa.clone();
        for j in 0..8_u16 {
            qa.push(80 + (j + p as u16) % 24);
            qb.push(104 + (j + p as u16) % 24);
        }
        qa.sort_unstable();
        qa.dedup();
        qb.sort_unstable();
        qb.dedup();
        queries.push(Sdr::from_bits(132, qa).unwrap());
        queries.push(Sdr::from_bits(132, qb).unwrap());
    }
    for s in 0..8_u16 {
        queries.push(Sdr::from_bits(132, vec![80 + s * 4, 81 + s * 4]).unwrap());
    }
    queries.push(Sdr::from_bits(132, (0..40_u16).collect()).unwrap());
    queries.push(Sdr::from_bits(132, (2..42_u16).collect()).unwrap());
    queries.push(Sdr::from_bits(132, vec![128, 129]).unwrap());
    queries.push(Sdr::from_bits(132, vec![130, 131]).unwrap());
    let q_refs: Vec<&Sdr> = queries.iter().collect();
    for thr in [1_usize, 2, 5, 8, 9] {
        let got: Vec<Vec<BitOverlap>> = mat.query_overlaps_batch_swar(&q_refs, thr, None);
        for (qi, q) in queries.iter().enumerate() {
            assert_eq!(got[qi], mat.query_overlaps_swar(q, thr as u32, None));
        }
    }
    let topk_got: Vec<Vec<BitOverlap>> = mat.query_overlaps_batch_swar(&q_refs, 1, Some(2));
    for (qi, q) in queries.iter().enumerate() {
        assert_eq!(topk_got[qi], mat.query_overlaps_swar(q, 1, Some(2)));
    }
    let mut wide_idx: InvertedBitIndex = InvertedBitIndex::with_width(2_112);
    for id in 0..8_192_u32 {
        let b0: u16 = if id < 32 { 0 } else { (id % 64) as u16 };
        let b1: u16 = if id < 32 {
            64
        } else {
            64 + ((id / 64) % 64) as u16
        };
        let sdr: Sdr = Sdr::from_bits(2_112, vec![b0, b1]).unwrap();
        wide_idx.insert(id, &sdr);
    }
    let wide_mat: BitPlaneMatrix = BitPlaneMatrix::from_index(&wide_idx).unwrap();
    let mut wide_qs: Vec<Sdr> = (0..18_u16)
        .map(|k: u16| Sdr::from_bits(2_112, vec![k, 64 + k, 128 + k]).unwrap())
        .collect();
    wide_qs.push(Sdr::from_bits(2_112, vec![0, 64]).unwrap());
    let wide_q_refs: Vec<&Sdr> = wide_qs.iter().collect();
    let wide_res: Vec<Vec<BitOverlap>> =
        wide_mat.query_overlaps_batch_swar(&wide_q_refs, 1, Some(2));
    for (qi, q) in wide_qs.iter().enumerate() {
        assert_eq!(wide_res[qi], wide_mat.query_overlaps_swar(q, 1, Some(2)));
    }
    let mut budget_idx: InvertedBitIndex = InvertedBitIndex::with_width(640);
    for id in 0..8_192_u32 {
        let b0: u16 = (id % 64) as u16;
        let b1: u16 = 64 + ((id / 64) % 64) as u16;
        budget_idx.insert(id, &Sdr::from_bits(640, vec![b0, b1]).unwrap());
    }
    let budget_qs: Vec<Sdr> = (0..64_u16)
        .map(|k: u16| Sdr::from_bits(640, vec![k % 64, 64 + (k % 64)]).unwrap())
        .collect();
    let budget_q_refs: Vec<&Sdr> = budget_qs.iter().collect();
    let single_pol: DispatchPolicy = DispatchPolicy::with_mode(ComputeMode::CpuSingle);
    let (budget_res, _): (Vec<Vec<BitOverlap>>, ComputeBackend) =
        budget_idx.query_top_k_batch_with_backend(&budget_q_refs, 2, 4, &single_pol, None);
    assert_eq!(budget_res.len(), 64);
    let cloned: BitPlaneMatrix = mat.clone();
    assert_eq!(mat, cloned);
}

#[test]
fn worker_pool_unparks_parked_workers_deterministically() {
    let mut rng: SeededRng = SeededRng::new(0x7777_8888);
    let mut idx: InvertedBitIndex = InvertedBitIndex::with_width(64);
    for id in 0..2_000_u32 {
        let sdr: Sdr = Sdr::random_block_code(64, 4, &mut rng).unwrap();
        idx.insert(id, &sdr);
    }
    let queries: Vec<Sdr> = (0..64_usize)
        .map(|_: usize| Sdr::random_block_code(64, 4, &mut rng).unwrap())
        .collect();
    let q_refs: Vec<&Sdr> = queries.iter().collect();
    let mut policy: DispatchPolicy = DispatchPolicy::with_mode(ComputeMode::Cpu);
    let _: &mut DispatchPolicy = policy.set_batch_cpu_mt_work(1);
    let (r1, be1): (Vec<Vec<BitOverlap>>, ComputeBackend) =
        idx.query_top_k_batch_with_backend(&q_refs, 3, 5, &policy, None);
    assert_eq!(be1, ComputeBackend::CpuMulti);
    sleep(Duration::from_millis(80));
    let (r2, be2): (Vec<Vec<BitOverlap>>, ComputeBackend) =
        idx.query_top_k_batch_with_backend(&q_refs, 3, 5, &policy, None);
    assert_eq!(be2, ComputeBackend::CpuMulti);
    assert_eq!(r1, r2);
}

#[test]
fn packed32_prefix_groups_and_sat4_init_sizes_match_scalar() {
    let width: u16 = 256;
    let mut rng: SeededRng = SeededRng::new(0x5A17_C105);
    let mut idx: InvertedBitIndex = InvertedBitIndex::with_width(width);
    for id in 0..8_448_u32 {
        let mut bits: Vec<u16> = Vec::with_capacity(16);
        if id % 128 == 0 {
            for b in 0..12_u16 {
                bits.push(b);
            }
            bits.push(40 + ((id / 128) % 8) as u16);
        } else if id % 97 == 0 {
            for b in 100..112_u16 {
                bits.push(b);
            }
            bits.push(200);
        } else {
            let sdr: Sdr = Sdr::random_block_code(width, 32, &mut rng).unwrap();
            idx.insert(id, &sdr);
            continue;
        }
        bits.sort_unstable();
        idx.insert(id, &Sdr::from_bits(width, bits).unwrap());
    }
    let mat: BitPlaneMatrix = BitPlaneMatrix::from_index(&idx).unwrap();
    let mut queries: Vec<Sdr> = Vec::new();
    for q in 0..8_u16 {
        let mut bits: Vec<u16> = (0..10_u16).collect();
        if q < 2 {
            bits.push(20);
            bits.push(21);
        } else if q < 4 {
            bits.push(22);
        }
        bits.push(40 + q);
        bits.push(60 + q);
        bits.sort_unstable();
        queries.push(Sdr::from_bits(width, bits).unwrap());
    }
    for q in 0..4_u16 {
        let mut bits: Vec<u16> = (100..108_u16).collect();
        bits.push(120 + q);
        bits.sort_unstable();
        queries.push(Sdr::from_bits(width, bits).unwrap());
    }
    queries.push(Sdr::from_bits(width, vec![140, 141, 142, 143, 144]).unwrap());
    queries.push(Sdr::from_bits(width, vec![140, 141, 142, 150, 151]).unwrap());
    queries.push(Sdr::from_bits(width, vec![140, 141, 160, 161, 162]).unwrap());
    queries.push(Sdr::from_bits(width, vec![140, 141, 163, 164, 165]).unwrap());
    queries.push(Sdr::from_bits(width, vec![170, 171, 172]).unwrap());
    queries.push(Sdr::from_bits(width, vec![170, 171, 173]).unwrap());
    queries.push(Sdr::from_bits(width, vec![180]).unwrap());
    queries.push(Sdr::from_bits(width, vec![181, 182]).unwrap());
    queries.push(Sdr::from_bits(width, vec![183, 184, 185]).unwrap());
    queries.push(Sdr::from_bits(width, vec![186, 187, 188, 189]).unwrap());
    queries.push(Sdr::from_bits(width, (190..198_u16).collect()).unwrap());
    queries.push(Sdr::from_bits(width, (200..211_u16).collect()).unwrap());
    for s in 0..12_u16 {
        queries.push(Sdr::from_bits(width, vec![220 + s * 2, 221 + s * 2]).unwrap());
    }
    let q_refs: Vec<&Sdr> = queries.iter().collect();
    for thr in [1_usize, 2, 3, 4, 5, 6, 7, 8, 9] {
        let got: Vec<Vec<BitOverlap>> = mat.query_overlaps_batch_swar(&q_refs, thr, None);
        for (qi, q) in queries.iter().enumerate() {
            assert_eq!(got[qi], mat.query_overlaps_swar(q, thr as u32, None));
        }
    }
    let got_topk: Vec<Vec<BitOverlap>> = mat.query_overlaps_batch_swar(&q_refs, 4, Some(3));
    for (qi, q) in queries.iter().enumerate() {
        assert_eq!(got_topk[qi], mat.query_overlaps_swar(q, 4, Some(3)));
    }
    let mut big_idx: InvertedBitIndex = InvertedBitIndex::with_width(512);
    let exact_q: Sdr = Sdr::from_bits(512, (1..=10_u16).collect()).unwrap();
    big_idx.insert(0, &exact_q);
    for d in 1..10_000_u32 {
        let s: Sdr = Sdr::from_bits(512, vec![((d % 400) + 20) as u16]).unwrap();
        big_idx.insert(d, &s);
    }
    let big_mat: BitPlaneMatrix = BitPlaneMatrix::from_index(&big_idx).unwrap();
    let mut big_queries: Vec<Sdr> = Vec::new();
    big_queries.push(exact_q.clone());
    for i in 0..8_u16 {
        big_queries.push(Sdr::from_bits(512, (100 + i..110 + i).collect()).unwrap());
    }
    let big_refs: Vec<&Sdr> = big_queries.iter().collect();
    let big_got: Vec<Vec<BitOverlap>> = big_mat.query_overlaps_batch_swar(&big_refs, 9, Some(1));
    assert_eq!(
        big_got[0],
        big_mat.query_overlaps_swar(&exact_q, 9, Some(1))
    );
}

#[test]
fn bit_plane_matrix_two_level_prefix_tree_and_singles_parity() {
    let width: u16 = 512;
    let mut rng: SeededRng = SeededRng::new(7171);
    let mut index: InvertedBitIndex = InvertedBitIndex::with_width(width);
    for id in 0..8_500_u32 {
        let sdr: Sdr = Sdr::random_block_code(width, 16, &mut rng).unwrap();
        index.insert(id, &sdr);
    }
    let hot_a: Sdr = Sdr::from_bits(
        width,
        vec![
            0, 1, 2, 3, 4, 5, 6, 7, 10, 11, 12, 13, 14, 15, 16, 17, 20, 21,
        ],
    )
    .unwrap();
    let hot_b: Sdr = Sdr::from_bits(
        width,
        vec![
            0, 1, 2, 3, 4, 5, 6, 7, 30, 31, 32, 33, 34, 35, 36, 37, 40, 41,
        ],
    )
    .unwrap();
    let hot_solo_a: Sdr = Sdr::from_bits(width, vec![300, 301, 302, 310, 311, 312]).unwrap();
    let hot_solo_b: Sdr = Sdr::from_bits(width, vec![300, 301, 302, 320, 321, 322]).unwrap();
    index.insert(100, &hot_a);
    index.insert(200, &hot_b);
    index.insert(300, &hot_solo_a);
    index.insert(400, &hot_solo_b);
    let mat: BitPlaneMatrix = BitPlaneMatrix::from_index(&index).unwrap();
    let mut queries: Vec<Sdr> = Vec::new();
    for q in 0..4_u16 {
        let mut bits: Vec<u16> = (0..8_u16).chain(10..18_u16).collect();
        if q < 2 {
            bits.push(20);
            bits.push(21);
        }
        for u in 0..8_u16 {
            bits.push(100 + q * 8 + u);
        }
        bits.sort_unstable();
        queries.push(Sdr::from_bits(width, bits).unwrap());
    }
    for q in 0..4_u16 {
        let mut bits: Vec<u16> = (0..8_u16).chain(30..38_u16).collect();
        if q < 2 {
            bits.push(40);
            bits.push(41);
        }
        for u in 0..8_u16 {
            bits.push(140 + q * 8 + u);
        }
        bits.sort_unstable();
        queries.push(Sdr::from_bits(width, bits).unwrap());
    }
    for q in 0..4_u16 {
        let mut bits: Vec<u16> = (0..8_u16).chain(50..58_u16).collect();
        bits.push(200 + q);
        bits.push(210 + q);
        bits.sort_unstable();
        queries.push(Sdr::from_bits(width, bits).unwrap());
    }
    for q in 0..4_u16 {
        let mut bits: Vec<u16> = (0..3_u16).chain(70..78_u16).collect();
        bits.push(220 + q);
        bits.push(230 + q);
        bits.sort_unstable();
        queries.push(Sdr::from_bits(width, bits).unwrap());
    }
    queries.push(hot_solo_a);
    queries.push(hot_solo_b);
    for s in 0..18_u16 {
        let base: u16 = 340 + s * 4;
        queries.push(Sdr::from_bits(width, vec![base, base + 1, base + 2]).unwrap());
    }
    let q_refs: Vec<&Sdr> = queries.iter().collect();
    for thr in [3_usize, 5, 6] {
        let got: Vec<Vec<BitOverlap>> = mat.query_overlaps_batch_swar(&q_refs, thr, None);
        for (qi, q) in queries.iter().enumerate() {
            assert_eq!(got[qi], mat.query_overlaps_swar(q, thr as u32, None));
        }
    }
    let big_q: Sdr = Sdr::from_bits(width, (0..70_u16).collect()).unwrap();
    let tiny_q: Sdr = Sdr::from_bits(width, vec![0, 1, 2]).unwrap();
    let mixed_big_res: Vec<Vec<BitOverlap>> =
        mat.query_overlaps_batch_swar(&[&big_q, &tiny_q], 5, None);
    assert_eq!(mixed_big_res[0], mat.query_overlaps_swar(&big_q, 5, None));
    assert!(mixed_big_res[1].is_empty());
    let mut uncorr_idx: InvertedBitIndex = InvertedBitIndex::with_width(2_048);
    let uncorr_doc: Sdr = Sdr::from_bits(2_048, (0..32_u16).collect()).unwrap();
    for doc_id in 0..8_400_u32 {
        if doc_id < 4 {
            uncorr_idx.insert(doc_id, &uncorr_doc);
        } else {
            uncorr_idx.insert(doc_id, &Sdr::from_bits(2_048, vec![2_040, 2_041]).unwrap());
        }
    }
    let uncorr_mat: BitPlaneMatrix = BitPlaneMatrix::from_index(&uncorr_idx).unwrap();
    let mut uncorr_qs: Vec<Sdr> = Vec::with_capacity(147);
    for q_idx in 0..147usize {
        if q_idx == 140 {
            uncorr_qs.push(Sdr::from_bits(2_048, (1_800..1_816_u16).collect()).unwrap());
        } else if q_idx == 141 {
            uncorr_qs.push(Sdr::from_bits(2_048, (1_816..1_826_u16).collect()).unwrap());
        } else if q_idx == 142 {
            uncorr_qs.push(Sdr::from_bits(2_048, (1_826..1_831_u16).collect()).unwrap());
        } else if q_idx == 143 {
            uncorr_qs.push(Sdr::from_bits(2_048, (1_831..1_836_u16).collect()).unwrap());
        } else if q_idx == 144 {
            uncorr_qs.push(Sdr::from_bits(2_048, (1_836..1_852_u16).collect()).unwrap());
        } else if q_idx == 145 {
            uncorr_qs.push(Sdr::from_bits(2_048, (1_852..1_862_u16).collect()).unwrap());
        } else if q_idx == 146 {
            uncorr_qs.push(Sdr::from_bits(2_048, (1_870..1_883_u16).collect()).unwrap());
        } else {
            let pair_id: usize = q_idx / 2;
            let mut bits: Vec<u16> = Vec::with_capacity(13);
            bits.push((pair_id * 2) as u16);
            bits.push((pair_id * 2 + 1) as u16);
            let base: u16 = 200 + (q_idx as u16) * 11;
            for step in 0..11_u16 {
                bits.push(base + step);
            }
            bits.sort_unstable();
            uncorr_qs.push(Sdr::from_bits(2_048, bits).unwrap());
        }
    }
    let uncorr_refs: Vec<&Sdr> = uncorr_qs.iter().collect();
    let uncorr_got: Vec<Vec<BitOverlap>> =
        uncorr_mat.query_overlaps_batch_swar(&uncorr_refs, 5, Some(1));
    for (qi, q) in uncorr_qs.iter().enumerate() {
        assert_eq!(
            uncorr_got[qi],
            uncorr_mat.query_overlaps_swar(q, 5, Some(1))
        );
    }
    let mut dense_idx: InvertedBitIndex = InvertedBitIndex::with_width(512);
    let dense_doc: Sdr = Sdr::from_bits(512, (0..32_u16).collect()).unwrap();
    let odd_hit_doc: Sdr =
        Sdr::from_bits(512, vec![10, 11, 40, 41, 42, 43, 44, 45, 46, 47]).unwrap();
    for doc_id in 0..8_400_u32 {
        if doc_id < 32 {
            dense_idx.insert(doc_id, &dense_doc);
        } else if doc_id == 260 {
            dense_idx.insert(doc_id, &odd_hit_doc);
        } else {
            dense_idx.insert(doc_id, &Sdr::from_bits(512, vec![500, 501]).unwrap());
        }
    }
    let dense_mat: BitPlaneMatrix = BitPlaneMatrix::from_index(&dense_idx).unwrap();
    let mut cluster_qs: Vec<Sdr> = Vec::with_capacity(42);
    for c in 0..2_u16 {
        for q in 0..6_u16 {
            let mut bits: Vec<u16> = (10..16_u16).collect();
            for s in 0..6_u16 {
                bits.push(if c == 0 { 4 + s } else { 20 + s });
            }
            if q < 2 {
                bits.push(1 + c);
                bits.push(3);
            }
            if c == 0 && q == 4 {
                for u in 0..8_u16 {
                    bits.push(40 + u);
                }
            } else {
                for u in 0..8_u16 {
                    bits.push(80 + c * 100 + q * 8 + u);
                }
            }
            bits.sort_unstable();
            cluster_qs.push(Sdr::from_bits(512, bits).unwrap());
        }
    }
    for q in 0..20_u16 {
        let mut bits: Vec<u16> = (10..16_u16).collect();
        for s in 0..6_u16 {
            bits.push(30 + s);
        }
        for u in 0..8_u16 {
            bits.push(280 + q * 8 + u);
        }
        bits.sort_unstable();
        cluster_qs.push(Sdr::from_bits(512, bits).unwrap());
    }
    for s in 0..4_u16 {
        cluster_qs.push(
            Sdr::from_bits(
                512,
                vec![450 + s * 4, 451 + s * 4, 452 + s * 4, 453 + s * 4],
            )
            .unwrap(),
        );
    }
    let cluster_refs: Vec<&Sdr> = cluster_qs.iter().collect();
    let cluster_got: Vec<Vec<BitOverlap>> =
        dense_mat.query_overlaps_batch_swar(&cluster_refs, 2, Some(1));
    for (qi, q) in cluster_qs.iter().enumerate() {
        assert_eq!(
            cluster_got[qi],
            dense_mat.query_overlaps_swar(q, 2, Some(1))
        );
    }
    let cluster_odd_got: Vec<Vec<BitOverlap>> =
        dense_mat.query_overlaps_batch_swar(&cluster_refs, 7, None);
    for (qi, q) in cluster_qs.iter().enumerate() {
        assert_eq!(
            cluster_odd_got[qi],
            dense_mat.query_overlaps_swar(q, 7, None)
        );
    }
    let mut wide_idx: InvertedBitIndex = InvertedBitIndex::with_width(4_096);
    let wide_doc: Sdr = Sdr::from_bits(4_096, (0..24_u16).collect()).unwrap();
    for doc_id in 0..8_400_u32 {
        if doc_id < 20 {
            wide_idx.insert(doc_id, &wide_doc);
        } else {
            wide_idx.insert(doc_id, &Sdr::from_bits(4_096, vec![4090, 4091]).unwrap());
        }
    }
    let wide_mat: BitPlaneMatrix = BitPlaneMatrix::from_index(&wide_idx).unwrap();
    let mut wide_qs: Vec<Sdr> = Vec::with_capacity(34);
    for q in 0..34_u16 {
        if q == 0 {
            wide_qs.push(Sdr::from_bits(4_096, (0..8_u16).collect()).unwrap());
        } else {
            let mut bits: Vec<u16> = (0..16_u16).collect();
            bits.push(100 + q);
            wide_qs.push(Sdr::from_bits(4_096, bits).unwrap());
        }
    }
    let wide_refs: Vec<&Sdr> = wide_qs.iter().collect();
    let wide_got: Vec<Vec<BitOverlap>> = wide_mat.query_overlaps_batch_swar(&wide_refs, 2, Some(1));
    for (qi, q) in wide_qs.iter().enumerate() {
        assert_eq!(wide_got[qi], wide_mat.query_overlaps_swar(q, 2, Some(1)));
    }
    let mut odd_idx: InvertedBitIndex = InvertedBitIndex::with_width(128);
    let odd_doc: Sdr = Sdr::from_bits(128, (0..9_u16).collect()).unwrap();
    for doc_id in 0..8_400_u32 {
        if doc_id < 8 {
            odd_idx.insert(doc_id, &odd_doc);
        } else {
            odd_idx.insert(doc_id, &Sdr::from_bits(128, vec![126, 127]).unwrap());
        }
    }
    let odd_mat: BitPlaneMatrix = BitPlaneMatrix::from_index(&odd_idx).unwrap();
    let mut odd_qs: Vec<Sdr> = Vec::with_capacity(33);
    for q in 0..33_u16 {
        let base: u16 = q * 3;
        odd_qs.push(Sdr::from_bits(128, (base..base + 3).collect()).unwrap());
    }
    let odd_refs: Vec<&Sdr> = odd_qs.iter().collect();
    let odd_got: Vec<Vec<BitOverlap>> = odd_mat.query_overlaps_batch_swar(&odd_refs, 2, None);
    for (qi, q) in odd_qs.iter().enumerate() {
        assert_eq!(odd_got[qi], odd_mat.query_overlaps_swar(q, 2, None));
    }
    let mut pair4_idx: InvertedBitIndex = InvertedBitIndex::with_width(512);
    for doc_id in 0..8_400_u32 {
        if doc_id < 6 {
            pair4_idx.insert(doc_id, &Sdr::from_bits(512, (0..64_u16).collect()).unwrap());
        } else {
            pair4_idx.insert(doc_id, &Sdr::from_bits(512, vec![508, 509]).unwrap());
        }
    }
    let pair4_mat: BitPlaneMatrix = BitPlaneMatrix::from_index(&pair4_idx).unwrap();
    let mut pair4_qs: Vec<Sdr> = Vec::with_capacity(40);
    for p in 0..5_u16 {
        let base_s: u16 = p * 20;
        let mut qa: Vec<u16> = vec![base_s, base_s + 1, base_s + 2];
        let mut qb: Vec<u16> = vec![base_s, base_s + 1, base_s + 2];
        for k in 0..5_u16 {
            qa.push(base_s + 3 + k);
            qb.push(base_s + 9 + k);
        }
        qa.sort_unstable();
        qb.sort_unstable();
        pair4_qs.push(Sdr::from_bits(512, qa).unwrap());
        pair4_qs.push(Sdr::from_bits(512, qb).unwrap());
    }
    for s in 0..24_u16 {
        let base: u16 = 120 + s * 14;
        pair4_qs.push(Sdr::from_bits(512, (base..base + 13).collect()).unwrap());
    }
    let pair4_refs: Vec<&Sdr> = pair4_qs.iter().collect();
    let pair4_got: Vec<Vec<BitOverlap>> = pair4_mat.query_overlaps_batch_swar(&pair4_refs, 3, None);
    for (qi, q) in pair4_qs.iter().enumerate() {
        assert_eq!(pair4_got[qi], pair4_mat.query_overlaps_swar(q, 3, None));
    }
}

#[test]
fn test_neon_packed_singles32_and_sg_quad_prefetch_coverage() {
    let mut idx: InvertedBitIndex = InvertedBitIndex::with_width(512);
    let doc0: Sdr = Sdr::from_bits(512, (96..104_u16).collect()).unwrap();
    let doc1_bits: Vec<u16> = (0..8_u16).map(|b: u16| b * 16 + ((b * 3) % 16)).collect();
    let doc1: Sdr = Sdr::from_bits(512, doc1_bits).unwrap();
    let bg_doc: Sdr = Sdr::from_bits(512, vec![508, 509]).unwrap();
    for doc_id in 0..8_400_u32 {
        if doc_id == 0 {
            idx.insert(doc_id, &doc0);
        } else if doc_id == 1 {
            idx.insert(doc_id, &doc1);
        } else {
            idx.insert(doc_id, &bg_doc);
        }
    }
    let mat: BitPlaneMatrix = BitPlaneMatrix::from_index(&idx).unwrap();
    let mut cluster_qs: Vec<Sdr> = Vec::with_capacity(164);
    for g in 0..4_u16 {
        let g_base: u16 = g * 16;
        let sg_base: u16 = 64 + g * 8;
        for q in 0..40_u16 {
            let mut bits: Vec<u16> = Vec::with_capacity(32);
            bits.extend(g_base..g_base + 16);
            bits.extend(sg_base..sg_base + 8);
            let u_base: u16 = 96 + q * 8;
            bits.extend(u_base..u_base + 8);
            bits.sort_unstable();
            cluster_qs.push(Sdr::from_bits(512, bits).unwrap());
        }
    }
    for q in 0..4_u16 {
        let mut bits: Vec<u16> = (0..16_u16).collect();
        bits.extend(420..428_u16);
        let u_len: u16 = if q == 3 { 7 } else { 8 };
        let u_base: u16 = 428 + q * 8;
        bits.extend(u_base..u_base + u_len);
        bits.sort_unstable();
        cluster_qs.push(Sdr::from_bits(512, bits).unwrap());
    }
    for q in 0..4_u16 {
        let mut bits: Vec<u16> = (16..32_u16).collect();
        bits.extend(420..428_u16);
        let u_len: u16 = if q == 3 { 9 } else { 8 };
        let u_base: u16 = 460 + q * 9;
        bits.extend(u_base..u_base + u_len);
        bits.sort_unstable();
        cluster_qs.push(Sdr::from_bits(512, bits).unwrap());
    }
    let cluster_refs: Vec<&Sdr> = cluster_qs.iter().collect();
    let cluster_got: Vec<Vec<BitOverlap>> = mat.query_overlaps_batch_swar(&cluster_refs, 8, None);
    assert_eq!(
        cluster_got[0],
        mat.query_overlaps_swar(&cluster_qs[0], 8, None)
    );
    assert!(!cluster_got[0].is_empty());
    assert!(cluster_got[1].is_empty());
    let mut idx_s: InvertedBitIndex = InvertedBitIndex::with_width(1_024);
    let doc_s0_bits: Vec<u16> = (0..8_u16).map(|b: u16| b * 31).collect();
    let doc_s0: Sdr = Sdr::from_bits(1_024, doc_s0_bits).unwrap();
    let bg_s: Sdr = Sdr::from_bits(1_024, vec![1020, 1021]).unwrap();
    for doc_id in 0..8_400_u32 {
        if doc_id == 0 {
            idx_s.insert(doc_id, &doc_s0);
        } else {
            idx_s.insert(doc_id, &bg_s);
        }
    }
    let mat_s: BitPlaneMatrix = BitPlaneMatrix::from_index(&idx_s).unwrap();
    let mut singles_qs: Vec<Sdr> = Vec::with_capacity(160);
    for i in 0..160_u16 {
        let a: u16 = i / 31;
        let c: u16 = i % 31;
        let mut bits: Vec<u16> = (0..31_u16)
            .map(|b: u16| b * 31 + ((a * b + c) % 31))
            .collect();
        bits.push(992 + (i % 32));
        singles_qs.push(Sdr::from_bits(1_024, bits).unwrap());
    }
    let singles_refs: Vec<&Sdr> = singles_qs.iter().collect();
    let singles_got: Vec<Vec<BitOverlap>> = mat_s.query_overlaps_batch_swar(&singles_refs, 8, None);
    assert_eq!(
        singles_got[0],
        mat_s.query_overlaps_swar(&singles_qs[0], 8, None)
    );
    assert!(!singles_got[0].is_empty());
}

#[test]
fn bit_plane_matrix_round41_packed_pair32_2pair_lockstep_and_odd_tail() {
    let mut index: InvertedBitIndex = InvertedBitIndex::with_width(512);
    let mut pair_qs: Vec<Sdr> = Vec::new();
    let specs: [(u16, u16); 3] = [(8, 0), (5, 128), (3, 256)];
    for (s_len, base_bit) in specs {
        let shared: Vec<u16> = (base_bit..base_bit + s_len).collect();
        let u_len: u16 = 32 - s_len;
        let mut qa: Vec<u16> = shared.clone();
        qa.extend((base_bit + s_len)..(base_bit + s_len + u_len));
        let mut qb: Vec<u16> = shared;
        qb.extend((base_bit + s_len + u_len)..(base_bit + s_len + 2 * u_len));
        qa.sort_unstable();
        qb.sort_unstable();
        pair_qs.push(Sdr::from_bits(512, qa).unwrap());
        pair_qs.push(Sdr::from_bits(512, qb).unwrap());
    }
    let bg: Sdr = Sdr::from_bits(512, vec![508, 509, 510, 511]).unwrap();
    for doc_id in 0..8_400_u32 {
        if (doc_id as usize) < pair_qs.len() {
            index.insert(doc_id, &pair_qs[doc_id as usize]);
        } else {
            index.insert(doc_id, &bg);
        }
    }
    let mat: BitPlaneMatrix = BitPlaneMatrix::from_index(&index).unwrap();
    let even_refs: Vec<&Sdr> = pair_qs[..4].iter().collect();
    let even_got: Vec<Vec<BitOverlap>> = mat.query_overlaps_batch_swar(&even_refs, 6, None);
    for (idx, q) in pair_qs[..4].iter().enumerate() {
        assert_eq!(even_got[idx], mat.query_overlaps_swar(q, 6, None));
        assert!(!even_got[idx].is_empty());
    }
    let odd_refs: Vec<&Sdr> = pair_qs.iter().collect();
    let odd_got: Vec<Vec<BitOverlap>> = mat.query_overlaps_batch_swar(&odd_refs, 6, None);
    for (idx, q) in pair_qs.iter().enumerate() {
        assert_eq!(odd_got[idx], mat.query_overlaps_swar(q, 6, None));
        assert!(!odd_got[idx].is_empty());
    }
    let mut small_idx: InvertedBitIndex = InvertedBitIndex::with_width(256);
    let mut many_pairs: Vec<Sdr> = Vec::new();
    let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
    for p in 0..85usize {
        let s_len: usize = if p == 0 { 8 } else { 6 };
        let u_len: usize = 32 - s_len;
        let mut used: [bool; 256] = [false; 256];
        let mut shared: Vec<u16> = Vec::with_capacity(s_len);
        let mut ua: Vec<u16> = Vec::with_capacity(u_len);
        let mut ub: Vec<u16> = Vec::with_capacity(u_len);
        while shared.len() < s_len {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1);
            let b: usize = ((state >> 32) as usize) & 255;
            if !used[b] {
                used[b] = true;
                shared.push(b as u16);
            }
        }
        while ua.len() < u_len {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1);
            let b: usize = ((state >> 32) as usize) & 255;
            if !used[b] {
                used[b] = true;
                ua.push(b as u16);
            }
        }
        while ub.len() < u_len {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1);
            let b: usize = ((state >> 32) as usize) & 255;
            if !used[b] {
                used[b] = true;
                ub.push(b as u16);
            }
        }
        let mut qa: Vec<u16> = shared.clone();
        qa.extend_from_slice(&ua);
        qa.sort_unstable();
        let mut qb: Vec<u16> = shared;
        qb.extend_from_slice(&ub);
        qb.sort_unstable();
        many_pairs.push(Sdr::from_bits(256, qa).unwrap());
        many_pairs.push(Sdr::from_bits(256, qb).unwrap());
    }
    let small_bg: Sdr = Sdr::from_bits(256, vec![252, 253, 254, 255]).unwrap();
    for doc_id in 0..8_400_u32 {
        if (doc_id as usize) < many_pairs.len() {
            small_idx.insert(doc_id, &many_pairs[doc_id as usize]);
        } else {
            small_idx.insert(doc_id, &small_bg);
        }
    }
    let small_mat: BitPlaneMatrix = BitPlaneMatrix::from_index(&small_idx).unwrap();
    let many_refs: Vec<&Sdr> = many_pairs.iter().collect();
    let many_got: Vec<Vec<BitOverlap>> = small_mat.query_overlaps_batch_swar(&many_refs, 6, None);
    assert_eq!(many_got.len(), many_pairs.len());
    for trim in 1..=6usize {
        let sub_refs: &[&Sdr] = &many_refs[..many_refs.len() - trim];
        let sub_got: Vec<Vec<BitOverlap>> = small_mat.query_overlaps_batch_swar(sub_refs, 6, None);
        assert_eq!(sub_got.len(), sub_refs.len());
    }
    for (idx, q) in many_pairs.iter().take(6).enumerate() {
        assert_eq!(many_got[idx], small_mat.query_overlaps_swar(q, 6, None));
    }
}

#[test]
fn bit_plane_matrix_round45_uniform8_extra_shared_folding_and_neon_jaccard_edges() {
    let mut idx: InvertedBitIndex = InvertedBitIndex::with_width(512);
    let hit_doc: Sdr = Sdr::from_bits(512, (0..32_u16).collect()).unwrap();
    let bg_doc: Sdr = Sdr::from_bits(512, vec![508, 509, 510, 511]).unwrap();
    for doc_id in 0..8_400_u32 {
        if doc_id < 4 {
            idx.insert(doc_id, &hit_doc);
        } else {
            idx.insert(doc_id, &bg_doc);
        }
    }
    let mat: BitPlaneMatrix = BitPlaneMatrix::from_index(&idx).unwrap();
    let mut qs: Vec<Sdr> = Vec::with_capacity(48);
    for q in 0..16_u16 {
        let mut bits: Vec<u16> = (0..24_u16).collect();
        if q < 2 {
            bits.push(24);
            let base: u16 = 30 + q * 7;
            bits.extend(base..base + 7);
        } else {
            let base: u16 = 50 + q * 8;
            bits.extend(base..base + 8);
        }
        bits.sort_unstable();
        qs.push(Sdr::from_bits(512, bits).unwrap());
    }
    for q in 0..8_u16 {
        let mut bits: Vec<u16> = (200..224_u16).collect();
        if q < 2 {
            bits.extend(224..227_u16);
            let base: u16 = 230 + q * 5;
            bits.extend(base..base + 5);
        } else {
            let base: u16 = 245 + q * 8;
            bits.extend(base..base + 8);
        }
        bits.sort_unstable();
        qs.push(Sdr::from_bits(512, bits).unwrap());
    }
    for q in 0..8_u16 {
        let mut bits: Vec<u16> = (320..344_u16).collect();
        let u_len: u16 = if q == 0 { 6 } else { 8 };
        let base: u16 = 344 + q * 8;
        bits.extend(base..base + u_len);
        bits.sort_unstable();
        qs.push(Sdr::from_bits(512, bits).unwrap());
    }
    for q in 0..8_u16 {
        let mut bits: Vec<u16> = (416..440_u16).collect();
        let u_len: u16 = if q == 1 { 6 } else { 8 };
        let base: u16 = 440 + q * 8;
        bits.extend(base..base + u_len);
        bits.sort_unstable();
        qs.push(Sdr::from_bits(512, bits).unwrap());
    }
    let q_refs: Vec<&Sdr> = qs.iter().collect();
    let got: Vec<Vec<BitOverlap>> = mat.query_overlaps_batch_swar(&q_refs, 5, None);
    assert_eq!(got.len(), qs.len());
    for (i, q) in qs.iter().enumerate() {
        assert_eq!(got[i], mat.query_overlaps_swar(q, 5, None));
    }
    let mut small_idx: InvertedBitIndex = InvertedBitIndex::with_width(64);
    let small_hit: Sdr = Sdr::from_bits(64, (0..16_u16).collect()).unwrap();
    let small_bg: Sdr = Sdr::from_bits(64, vec![60, 61, 62, 63]).unwrap();
    for doc_id in 0..8_400_u32 {
        if doc_id < 4 {
            small_idx.insert(doc_id, &small_hit);
        } else {
            small_idx.insert(doc_id, &small_bg);
        }
    }
    let small_mat: BitPlaneMatrix = BitPlaneMatrix::from_index(&small_idx).unwrap();
    let mut small_qs: Vec<Sdr> = Vec::with_capacity(64);
    for row in 0..8_u16 {
        for m in 0..4_u16 {
            let mut bits: Vec<u16> = (0..8_u16).map(|col: u16| row * 8 + col).collect();
            let alt_row: u16 = (row + 1 + m) % 8;
            bits.push(alt_row * 8 + m);
            bits.push(alt_row * 8 + m + 4);
            bits.sort_unstable();
            bits.dedup();
            small_qs.push(Sdr::from_bits(64, bits).unwrap());
        }
    }
    for col in 0..8_u16 {
        for m in 0..4_u16 {
            let mut bits: Vec<u16> = (0..8_u16).map(|row: u16| row * 8 + col).collect();
            let alt_col: u16 = (col + 1 + m) % 8;
            bits.push(m * 8 + alt_col);
            bits.push((m + 4) * 8 + alt_col);
            bits.sort_unstable();
            bits.dedup();
            small_qs.push(Sdr::from_bits(64, bits).unwrap());
        }
    }
    let small_refs: Vec<&Sdr> = small_qs.iter().collect();
    let small_got: Vec<Vec<BitOverlap>> = small_mat.query_overlaps_batch_swar(&small_refs, 5, None);
    assert_eq!(small_got.len(), small_qs.len());
    for (i, q) in small_qs.iter().enumerate() {
        assert_eq!(small_got[i], small_mat.query_overlaps_swar(q, 5, None));
    }
}

#[test]
fn test_round48_neon_singles32_unrolled_hit_and_miss_coverage() {
    let mut idx: InvertedBitIndex = InvertedBitIndex::with_width(1_024);
    let doc0: Sdr = Sdr::from_bits(1_024, (0..10_u16).collect()).unwrap();
    let bg: Sdr = Sdr::from_bits(1_024, vec![1020, 1021]).unwrap();
    for doc_id in 0..8_400_u32 {
        if doc_id == 0 {
            idx.insert(doc_id, &doc0);
        } else {
            idx.insert(doc_id, &bg);
        }
    }
    let mat: BitPlaneMatrix = BitPlaneMatrix::from_index(&idx).unwrap();
    let qs: Vec<Sdr> = (0..32_u16)
        .map(|q: u16| Sdr::from_bits(1_024, (q * 32..(q + 1) * 32).collect()).unwrap())
        .collect();
    let q_refs: Vec<&Sdr> = qs.iter().collect();
    let got: Vec<Vec<BitOverlap>> = mat.query_overlaps_batch_swar(&q_refs, 8, None);
    assert_eq!(got.len(), qs.len());
    assert!(!got[0].is_empty());
    for (i, q) in qs.iter().enumerate() {
        assert_eq!(got[i], mat.query_overlaps_swar(q, 8, None));
    }
}

#[test]
fn test_round53_neon_init15_tail_lengths_coverage() {
    let mut idx: InvertedBitIndex = InvertedBitIndex::with_width(512);
    let doc0: Sdr = Sdr::from_bits(512, (0..32_u16).collect()).unwrap();
    let bg: Sdr = Sdr::from_bits(512, vec![508, 509, 510, 511]).unwrap();
    for doc_id in 0..8_400_u32 {
        if doc_id < 4 {
            idx.insert(doc_id, &doc0);
        } else {
            idx.insert(doc_id, &bg);
        }
    }
    let mat: BitPlaneMatrix = BitPlaneMatrix::from_index(&idx).unwrap();
    let specs: [(u16, u16, u16); 6] = [
        (0, 19, 19),
        (80, 21, 21),
        (160, 23, 23),
        (240, 23, 19),
        (320, 16, 16),
        (400, 19, 17),
    ];
    let mut qs: Vec<Sdr> = Vec::new();
    for (base, la, lb) in specs {
        let mut a: Vec<u16> = (base..base + la).collect();
        let mut b: Vec<u16> = (base..base + lb).collect();
        for q in 0..4_u16 {
            let mut qa: Vec<u16> = a.clone();
            qa.push(base + 30 + q);
            qa.sort_unstable();
            qs.push(Sdr::from_bits(512, qa).unwrap());
        }
        for q in 0..4_u16 {
            let mut qb: Vec<u16> = b.clone();
            qb.push(base + 40 + q);
            qb.sort_unstable();
            qs.push(Sdr::from_bits(512, qb).unwrap());
        }
        a.clear();
        b.clear();
    }
    qs.push(Sdr::from_bits(512, (450..469_u16).collect()).unwrap());
    qs.push(Sdr::from_bits(512, (470..487_u16).collect()).unwrap());
    let q_refs: Vec<&Sdr> = qs.iter().collect();
    let got: Vec<Vec<BitOverlap>> = mat.query_overlaps_batch_swar(&q_refs, 6, None);
    assert_eq!(got.len(), qs.len());
    for (i, q) in qs.iter().enumerate() {
        assert_eq!(got[i], mat.query_overlaps_swar(q, 6, None));
    }
    let mut idx32: InvertedBitIndex = InvertedBitIndex::with_width(2_048);
    let mut rng: SeededRng = SeededRng::new(0x5858_1234);
    for doc_id in 0..8_400_u32 {
        let sdr: Sdr = Sdr::random_block_code(2_048, 32, &mut rng).unwrap();
        idx32.insert(doc_id, &sdr);
    }
    let mat32: BitPlaneMatrix = BitPlaneMatrix::from_index(&idx32).unwrap();
    let mut uncorr32: Vec<Sdr> = Vec::with_capacity(64);
    for q_idx in 0..64_u16 {
        let base: u16 = (q_idx * 32) % 2_048;
        let bits: Vec<u16> = (0..32_u16).map(|k: u16| (base + k) % 2_048).collect();
        uncorr32.push(Sdr::from_bits(2_048, bits).unwrap());
    }
    let u_refs: Vec<&Sdr> = uncorr32.iter().collect();
    for thr in 1..=8usize {
        let batch: Vec<Vec<BitOverlap>> = mat32.query_overlaps_batch_swar(&u_refs, thr, Some(4));
        assert_eq!(batch.len(), uncorr32.len());
        for (qi, q) in uncorr32.iter().take(4).enumerate() {
            assert_eq!(batch[qi], mat32.query_overlaps_swar(q, thr as u32, Some(4)));
        }
    }
}

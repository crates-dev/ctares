use super::*;

fn build_synthetic_sdr(width: u16, active_bits: usize, seed: u64) -> Sdr {
    let mut state: u64 = seed.wrapping_add(0x517c_c1b7_2722_0a95);
    let mut bits: Vec<u16> = Vec::with_capacity(active_bits);
    let width_u64: u64 = u64::from(width);
    while bits.len() < active_bits {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        let candidate: u16 = ((state >> 32) % width_u64) as u16;
        if !bits.contains(&candidate) {
            bits.push(candidate);
        }
    }
    bits.sort_unstable();
    let built: Result<Sdr, EngramError> = Sdr::from_bits(width, bits);
    assert!(built.is_ok());
    let sdr: Sdr = built.unwrap_or_else(|_| Sdr::empty(width));
    assert_eq!(sdr.len(), active_bits);
    sdr
}

fn build_noisy_query(base: &Sdr, flip_count: usize, seed: u64) -> Sdr {
    let width: u16 = base.get_width();
    let mut bits: Vec<u16> = base.get_bits().clone();
    let keep: usize = bits.len().saturating_sub(flip_count);
    bits.truncate(keep);
    let mut state: u64 = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let width_u64: u64 = u64::from(width);
    while bits.len() < base.len() {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        let candidate: u16 = ((state >> 32) % width_u64) as u16;
        if !bits.contains(&candidate) {
            bits.push(candidate);
        }
    }
    bits.sort_unstable();
    let built: Result<Sdr, EngramError> = Sdr::from_bits(width, bits);
    assert!(built.is_ok());
    let query: Sdr = built.unwrap_or_else(|_| Sdr::empty(width));
    assert_eq!(query.len(), base.len());
    query
}

fn eager_gpu_policy() -> DispatchPolicy {
    let mut policy: DispatchPolicy = DispatchPolicy::new();
    let _: &mut DispatchPolicy = policy
        .set_batch_gpu_resident_work(1)
        .set_batch_gpu_cold_min_queries(1)
        .set_batch_gpu_min_overlap(1);
    policy
}

fn cpu_single_policy() -> DispatchPolicy {
    let mut policy: DispatchPolicy = DispatchPolicy::cpu_only();
    let _: &mut DispatchPolicy = policy.set_max_cpu_threads(1);
    policy
}

fn cpu_multi_policy() -> DispatchPolicy {
    let mut policy: DispatchPolicy = DispatchPolicy::cpu_only();
    let _: &mut DispatchPolicy = policy
        .set_batch_cpu_mt_work(1)
        .set_batch_cpu_mt_min_queries(1);
    policy
}

fn test_accelerator() -> WgpuSdrAccelerator {
    let mut cfg: WgpuAcceleratorConfig = WgpuAcceleratorConfig::new();
    let _: &mut WgpuAcceleratorConfig = cfg.set_allow_fallback_adapter(true);
    WgpuSdrAccelerator::with_config(cfg)
}

#[test]
fn live_gpu_parity_standard_w32_thresholds_and_residency() {
    let _gpu_guard: Result<MutexGuard<'_, ()>, _> = GPU_TEST_LOCK.lock();
    let mut index: InvertedBitIndex = InvertedBitIndex::with_width(2048);
    let mut corpus: Vec<Sdr> = Vec::with_capacity(1000);
    for id in 0..1000_u32 {
        let sdr: Sdr = build_synthetic_sdr(2048, 32, u64::from(id) + 1);
        index.insert(id, &sdr);
        corpus.push(sdr);
    }
    let mut queries_owned: Vec<Sdr> = Vec::with_capacity(16);
    for idx in 0..16_usize {
        let query: Sdr = build_noisy_query(&corpus[idx * 50], (idx % 4) * 6, idx as u64 + 77);
        queries_owned.push(query);
    }
    let queries: Vec<&Sdr> = queries_owned.iter().collect();
    let acc: WgpuSdrAccelerator = test_accelerator();
    assert_eq!(acc.status(), GpuStatus::Uninitialized);
    let gpu_ready: bool = acc.sync_index(&index);
    assert!(gpu_ready);
    assert_eq!(acc.status(), GpuStatus::Ready);
    assert!(acc.is_available());
    assert!(acc.is_resident(&index));
    let info: Option<GpuDeviceInfo> = acc.device_info();
    assert!(info.is_some());
    if let Some(dev) = info {
        assert!(!dev.get_name().is_empty());
        assert!(!dev.get_backend().is_empty());
        assert!(!dev.get_device_type().is_empty());
        assert!(dev.get_max_storage_buffer_binding_size() > 0);
    }
    assert_eq!(acc.stats().get_uploads(), 1);
    assert_eq!(
        acc.stats().get_resident_revision(),
        Some(index.get_revision())
    );
    assert!(acc.stats().get_resident_bytes() > 0);
    let single_policy: DispatchPolicy = cpu_single_policy();
    let multi_policy: DispatchPolicy = cpu_multi_policy();
    let gpu_policy: DispatchPolicy = eager_gpu_policy();
    for min_overlap in [0_usize, 2, 6, 10] {
        let (cpu_1t, b_1t): (Vec<Vec<BitOverlap>>, ComputeBackend) =
            index.query_overlaps_batch_with_backend(&queries, min_overlap, &single_policy, None);
        let (cpu_mt, _): (Vec<Vec<BitOverlap>>, ComputeBackend) =
            index.query_overlaps_batch_with_backend(&queries, min_overlap, &multi_policy, None);
        let (actual, backend): (Vec<Vec<BitOverlap>>, ComputeBackend) =
            index.query_overlaps_batch_with_backend(&queries, min_overlap, &gpu_policy, Some(&acc));
        assert_eq!(b_1t, ComputeBackend::CpuSingle);
        assert_eq!(cpu_1t, cpu_mt);
        assert_eq!(actual, cpu_1t);
        assert_eq!(backend, ComputeBackend::Gpu);
        let direct: Option<Vec<Vec<BitOverlap>>> = acc.query_batch(&index, &queries, min_overlap);
        assert_eq!(direct, Some(cpu_1t));
    }
    let (top_k_gpu, top_k_be): (Vec<Vec<BitOverlap>>, ComputeBackend) =
        index.query_top_k_batch_with_backend(&queries, 2, 3, &gpu_policy, Some(&acc));
    let (top_k_cpu, _): (Vec<Vec<BitOverlap>>, ComputeBackend) =
        index.query_top_k_batch_with_backend(&queries, 2, 3, &single_policy, None);
    assert_eq!(top_k_be, ComputeBackend::Gpu);
    assert_eq!(top_k_gpu, top_k_cpu);
    let zero_match_queries: Vec<&Sdr> = vec![&queries_owned[0]; 16];
    let zero_res: Option<Vec<Vec<BitOverlap>>> = acc.query_batch(&index, &zero_match_queries, 33);
    assert_eq!(zero_res, Some(vec![Vec::new(); 16]));
    assert_eq!(acc.stats().get_uploads(), 1);
    assert_eq!(acc.stats().get_dispatches(), 9);
    assert_eq!(acc.stats().get_fallbacks(), 0);
}

#[test]
fn live_gpu_parity_wide_queries_over_63_bits_and_edge_cases() {
    let _gpu_guard: Result<MutexGuard<'_, ()>, _> = GPU_TEST_LOCK.lock();
    let mut index: InvertedBitIndex = InvertedBitIndex::with_width(2048);
    let sparse_ids: [u32; 9] = [0, 1, 31, 32, 33, 63, 64, 127, 999];
    let mut corpus: Vec<Sdr> = Vec::with_capacity(sparse_ids.len());
    for (idx, &doc_id) in sparse_ids.iter().enumerate() {
        let sdr: Sdr = build_synthetic_sdr(2048, 70, (idx as u64 + 1) * 17);
        index.insert(doc_id, &sdr);
        corpus.push(sdr);
    }
    let exact_wide: Sdr = corpus[3].clone();
    let noisy_wide: Sdr = build_noisy_query(&corpus[8], 20, 999);
    let empty_query: Sdr = Sdr::empty(2048);
    let wrong_width_query: Sdr = build_synthetic_sdr(1024, 32, 123);
    let queries: [&Sdr; 4] = [&exact_wide, &noisy_wide, &empty_query, &wrong_width_query];
    let mut low_power_cfg: WgpuAcceleratorConfig = WgpuAcceleratorConfig::new();
    let _: &mut WgpuAcceleratorConfig = low_power_cfg
        .set_prefer_high_performance(false)
        .set_allow_fallback_adapter(true);
    let acc: WgpuSdrAccelerator = WgpuSdrAccelerator::with_config(low_power_cfg);
    assert!(acc.warm_up());
    let single_policy: DispatchPolicy = cpu_single_policy();
    let gpu_policy: DispatchPolicy = eager_gpu_policy();
    for min_overlap in [1_usize, 5, 20, 70, 3000] {
        let expected: Vec<Vec<BitOverlap>> =
            index.query_overlaps_batch(&queries, min_overlap, &single_policy, None);
        let (actual, backend): (Vec<Vec<BitOverlap>>, ComputeBackend) =
            index.query_overlaps_batch_with_backend(&queries, min_overlap, &gpu_policy, Some(&acc));
        assert_eq!(actual, expected);
        assert!(actual[2].is_empty());
        assert!(actual[3].is_empty());
        assert_eq!(backend, ComputeBackend::Gpu);
    }
    let only_invalid_queries: [&Sdr; 2] = [&empty_query, &wrong_width_query];
    assert_eq!(
        acc.query_batch(&index, &only_invalid_queries, 2),
        Some(vec![Vec::new(), Vec::new()])
    );
    let empty_batch: [&Sdr; 0] = [];
    assert_eq!(acc.query_batch(&index, &empty_batch, 2), Some(Vec::new()));
    let empty_index: InvertedBitIndex = InvertedBitIndex::with_width(2048);
    assert_eq!(
        acc.query_batch(&empty_index, &queries, 2),
        Some(vec![Vec::new(); queries.len()])
    );
    assert!(acc.sync_index(&empty_index));
    assert!(acc.is_resident(&empty_index));
    assert_eq!(acc.stats().get_resident_bytes(), 0);
}

#[test]
fn live_gpu_zero_hits_inline_and_two_stage_and_dense_width() {
    let _gpu_guard: Result<MutexGuard<'_, ()>, _> = GPU_TEST_LOCK.lock();
    let mut sparse_index: InvertedBitIndex = InvertedBitIndex::with_width(64);
    let doc_low: Result<Sdr, EngramError> = Sdr::from_bits(64, vec![0, 1]);
    assert!(doc_low.is_ok());
    let doc_low_sdr: Sdr = doc_low.unwrap_or_else(|_| Sdr::empty(64));
    sparse_index.insert(0, &doc_low_sdr);
    let disjoint_query: Result<Sdr, EngramError> = Sdr::from_bits(64, vec![10, 11]);
    assert!(disjoint_query.is_ok());
    let disjoint_sdr: Sdr = disjoint_query.unwrap_or_else(|_| Sdr::empty(64));
    let acc: WgpuSdrAccelerator = test_accelerator();
    let zero_hit_res: Option<Vec<Vec<BitOverlap>>> =
        acc.query_batch(&sparse_index, &[&disjoint_sdr], 1);
    assert_eq!(zero_hit_res, Some(vec![Vec::new()]));
    let mut dense_index: InvertedBitIndex = InvertedBitIndex::with_width(4);
    let full_bits: Result<Sdr, EngramError> = Sdr::from_bits(4, vec![0, 1, 2, 3]);
    assert!(full_bits.is_ok());
    let full_sdr: Sdr = full_bits.unwrap_or_else(|_| Sdr::empty(4));
    dense_index.insert(0, &full_sdr);
    let dense_res: Option<Vec<Vec<BitOverlap>>> = acc.query_batch(&dense_index, &[&full_sdr], 2);
    assert_eq!(dense_res, Some(vec![vec![BitOverlap::new(0, 4)]]));
    let mut wide_sparse: InvertedBitIndex = InvertedBitIndex::with_width(64);
    wide_sparse.insert(6_000, &doc_low_sdr);
    let large_zero: Option<Vec<Vec<BitOverlap>>> =
        acc.query_batch(&wide_sparse, &[&disjoint_sdr], 1);
    assert_eq!(large_zero, Some(vec![Vec::new()]));
}

#[test]
fn revision_invalidation_and_cache_clearing() {
    let _gpu_guard: Result<MutexGuard<'_, ()>, _> = GPU_TEST_LOCK.lock();
    let mut index: InvertedBitIndex = InvertedBitIndex::with_width(1024);
    let sdr_a: Sdr = build_synthetic_sdr(1024, 32, 11);
    let sdr_b: Sdr = build_synthetic_sdr(1024, 32, 22);
    index.insert(0, &sdr_a);
    let acc: WgpuSdrAccelerator = test_accelerator();
    assert!(acc.sync_index(&index));
    let rev_1: u64 = index.get_revision();
    let policy: DispatchPolicy = eager_gpu_policy();
    let cpu_policy: DispatchPolicy = cpu_single_policy();
    assert!(acc.is_resident(&index));
    assert_eq!(acc.stats().get_uploads(), 1);
    index.insert(1, &sdr_b);
    let rev_2: u64 = index.get_revision();
    assert_ne!(rev_1, rev_2);
    assert!(!acc.is_resident(&index));
    let queries: [&Sdr; 2] = [&sdr_a, &sdr_b];
    let after_insert_cpu: Vec<Vec<BitOverlap>> =
        index.query_overlaps_batch(&queries, 4, &cpu_policy, None);
    let after_insert_gpu: Vec<Vec<BitOverlap>> =
        index.query_overlaps_batch(&queries, 4, &policy, Some(&acc));
    assert_eq!(after_insert_gpu, after_insert_cpu);
    assert!(acc.is_resident(&index));
    assert_eq!(acc.stats().get_uploads(), 2);
    index.remove(0, &sdr_a);
    assert!(!acc.is_resident(&index));
    let after_remove_cpu: Vec<Vec<BitOverlap>> =
        index.query_overlaps_batch(&queries, 4, &cpu_policy, None);
    let after_remove_gpu: Vec<Vec<BitOverlap>> =
        index.query_overlaps_batch(&queries, 4, &policy, Some(&acc));
    assert_eq!(after_remove_gpu, after_remove_cpu);
    assert!(after_remove_gpu[0].is_empty());
    acc.clear_cache();
    assert!(!acc.is_resident(&index));
    assert_eq!(acc.stats().get_resident_revision(), None);
    assert_eq!(acc.stats().get_resident_bytes(), 0);
    assert_eq!(acc.status(), GpuStatus::Ready);
}

#[test]
fn hippocampus_and_engram_brain_batch_recall_parity() {
    let _gpu_guard: Result<MutexGuard<'_, ()>, _> = GPU_TEST_LOCK.lock();
    let mut brain: EngramBrain = EngramBrain::new();
    let facts: [(&str, &str, &str); 8] = [
        ("paris", "capital_of", "france"),
        ("berlin", "capital_of", "germany"),
        ("tokyo", "capital_of", "japan"),
        ("ottawa", "capital_of", "canada"),
        ("madrid", "capital_of", "spain"),
        ("rome", "capital_of", "italy"),
        ("lisbon", "capital_of", "portugal"),
        ("vienna", "capital_of", "austria"),
    ];
    for (subject, predicate, object) in facts {
        let report: Result<ObservationReport, EngramError> =
            brain.observe_triple(subject, predicate, object);
        assert!(report.is_ok());
    }
    let cues_owned: Vec<Sdr> = facts
        .iter()
        .map(|(subject, predicate, _): &(&str, &str, &str)| {
            brain
                .get_encoder()
                .encode_text(&format!("{subject} {predicate}"))
        })
        .collect();
    let cues: Vec<&Sdr> = cues_owned.iter().collect();
    let context: Sdr = brain.get_encoder().encode_text("capital_of");
    let acc: WgpuSdrAccelerator = test_accelerator();
    let cpu_policy: DispatchPolicy = cpu_single_policy();
    let gpu_policy: DispatchPolicy = eager_gpu_policy();
    let brain_cpu: Vec<Vec<EpisodeMatch>> =
        brain.recall_sdr_batch(&cues, None, 3, 1_000, &cpu_policy, None);
    let brain_gpu: Vec<Vec<EpisodeMatch>> =
        brain.recall_sdr_batch(&cues, None, 3, 1_000, &gpu_policy, Some(&acc));
    assert_eq!(brain_gpu, brain_cpu);
    let hippo_cpu: Vec<Vec<EpisodeMatch>> =
        brain
            .get_hippocampus()
            .recall_batch(&cues, Some(&context), 3, 1_000, &cpu_policy, None);
    let hippo_gpu: Vec<Vec<EpisodeMatch>> = brain.get_hippocampus().recall_batch(
        &cues,
        Some(&context),
        3,
        1_000,
        &gpu_policy,
        Some(&acc),
    );
    assert_eq!(hippo_gpu, hippo_cpu);
}

#[test]
fn concurrent_shared_accelerator_queries_are_exact() {
    let _gpu_guard: Result<MutexGuard<'_, ()>, _> = GPU_TEST_LOCK.lock();
    let mut index: InvertedBitIndex = InvertedBitIndex::with_width(1024);
    let mut corpus: Vec<Sdr> = Vec::with_capacity(200);
    for id in 0..200_u32 {
        let sdr: Sdr = build_synthetic_sdr(1024, 32, u64::from(id) + 300);
        index.insert(id, &sdr);
        corpus.push(sdr);
    }
    let queries: Vec<&Sdr> = corpus.iter().take(12).collect();
    let expected: Vec<Vec<BitOverlap>> =
        index.query_overlaps_batch(&queries, 4, &cpu_single_policy(), None);
    let acc: WgpuSdrAccelerator = test_accelerator();
    let policy: DispatchPolicy = eager_gpu_policy();
    thread::scope(|scope: &Scope<'_, '_>| {
        let mut handles: Vec<ScopedJoinHandle<'_, Vec<Vec<BitOverlap>>>> = Vec::with_capacity(4);
        for _ in 0..4_usize {
            let index_ref: &InvertedBitIndex = &index;
            let queries_ref: &[&Sdr] = &queries;
            let acc_ref: &WgpuSdrAccelerator = &acc;
            let policy_copy: DispatchPolicy = policy;
            let handle: ScopedJoinHandle<'_, Vec<Vec<BitOverlap>>> = scope.spawn(move || {
                index_ref.query_overlaps_batch(queries_ref, 4, &policy_copy, Some(acc_ref))
            });
            handles.push(handle);
        }
        for handle in handles {
            let joined: Option<Vec<Vec<BitOverlap>>> = handle.join().ok();
            assert_eq!(joined, Some(expected.clone()));
        }
    });
}

#[test]
fn simultaneous_two_indexes_with_identical_metadata_do_not_alias() {
    let _gpu_guard: Result<MutexGuard<'_, ()>, _> = GPU_TEST_LOCK.lock();
    let mut idx_a: InvertedBitIndex = InvertedBitIndex::with_width(2048);
    let mut idx_b: InvertedBitIndex = InvertedBitIndex::with_width(2048);
    let doc_a: Sdr = build_synthetic_sdr(2048, 8, 1001);
    let doc_b: Sdr = build_synthetic_sdr(2048, 8, 2002);
    idx_a.insert(0, &doc_a);
    idx_b.insert(0, &doc_b);
    assert_eq!(idx_a.get_revision(), idx_b.get_revision());
    assert_ne!(idx_a.get_instance_id(), idx_b.get_instance_id());
    assert_eq!(idx_a.get_width(), idx_b.get_width());
    assert_eq!(idx_a.get_item_count(), idx_b.get_item_count());
    let acc: WgpuSdrAccelerator = test_accelerator();
    assert!(acc.warm_up());
    let cpu_policy: DispatchPolicy = cpu_single_policy();
    let gpu_policy: DispatchPolicy = eager_gpu_policy();
    let queries: [&Sdr; 2] = [&doc_a, &doc_b];
    let expected_a: Vec<Vec<BitOverlap>> =
        idx_a.query_overlaps_batch(&queries, 2, &cpu_policy, None);
    let expected_b: Vec<Vec<BitOverlap>> =
        idx_b.query_overlaps_batch(&queries, 2, &cpu_policy, None);
    assert_ne!(expected_a, expected_b);
    let (actual_a, backend_a): (Vec<Vec<BitOverlap>>, ComputeBackend) =
        idx_a.query_overlaps_batch_with_backend(&queries, 2, &gpu_policy, Some(&acc));
    assert!(acc.is_resident(&idx_a));
    assert!(!acc.is_resident(&idx_b));
    let (actual_b, backend_b): (Vec<Vec<BitOverlap>>, ComputeBackend) =
        idx_b.query_overlaps_batch_with_backend(&queries, 2, &gpu_policy, Some(&acc));
    assert_eq!(actual_a, expected_a);
    assert_eq!(actual_b, expected_b);
    assert_eq!(backend_a, ComputeBackend::Gpu);
    assert_eq!(backend_b, ComputeBackend::Gpu);
    assert_eq!(acc.stats().get_uploads(), 2);
}

#[test]
fn aba_scope_reuse_and_clones_do_not_alias() {
    let _gpu_guard: Result<MutexGuard<'_, ()>, _> = GPU_TEST_LOCK.lock();
    let acc: WgpuSdrAccelerator = test_accelerator();
    assert!(acc.warm_up());
    let cpu_policy: DispatchPolicy = cpu_single_policy();
    let gpu_policy: DispatchPolicy = eager_gpu_policy();
    let doc_a: Sdr = build_synthetic_sdr(2048, 8, 3003);
    let doc_b: Sdr = build_synthetic_sdr(2048, 8, 4004);
    let queries: [&Sdr; 2] = [&doc_a, &doc_b];
    let mut index_slot: InvertedBitIndex = InvertedBitIndex::with_width(2048);
    index_slot.insert(0, &doc_a);
    let cloned_index: InvertedBitIndex = index_slot.clone();
    assert_eq!(cloned_index, index_slot);
    assert_ne!(cloned_index.get_instance_id(), index_slot.get_instance_id());
    let rev_a: u64 = index_slot.get_revision();
    let expected_a: Vec<Vec<BitOverlap>> =
        index_slot.query_overlaps_batch(&queries, 2, &cpu_policy, None);
    let (actual_a, backend_a): (Vec<Vec<BitOverlap>>, ComputeBackend) =
        index_slot.query_overlaps_batch_with_backend(&queries, 2, &gpu_policy, Some(&acc));
    assert_eq!(actual_a, expected_a);
    assert_eq!(backend_a, ComputeBackend::Gpu);
    assert!(acc.is_resident(&index_slot));
    assert!(!acc.is_resident(&cloned_index));
    index_slot = InvertedBitIndex::with_width(2048);
    index_slot.insert(0, &doc_b);
    assert_eq!(index_slot.get_revision(), rev_a);
    let expected_b: Vec<Vec<BitOverlap>> =
        index_slot.query_overlaps_batch(&queries, 2, &cpu_policy, None);
    let (actual_b, backend_b): (Vec<Vec<BitOverlap>>, ComputeBackend) =
        index_slot.query_overlaps_batch_with_backend(&queries, 2, &gpu_policy, Some(&acc));
    assert_ne!(expected_a, expected_b);
    assert_eq!(actual_b, expected_b);
    assert_eq!(backend_b, ComputeBackend::Gpu);
}

#[test]
fn multi_index_lru_residency_avoids_reupload_and_evicts_oldest() {
    let _gpu_guard: Result<MutexGuard<'_, ()>, _> = GPU_TEST_LOCK.lock();
    let acc: WgpuSdrAccelerator = test_accelerator();
    assert!(acc.warm_up());
    let mut indexes: Vec<InvertedBitIndex> = Vec::with_capacity(5);
    let mut docs: Vec<Sdr> = Vec::with_capacity(5);
    for idx in 0..5_usize {
        let mut index: InvertedBitIndex = InvertedBitIndex::with_width(512);
        let sdr: Sdr = build_synthetic_sdr(512, 16, (idx as u64 + 1) * 97);
        index.insert(0, &sdr);
        indexes.push(index);
        docs.push(sdr);
    }
    for index in indexes.iter().take(4_usize) {
        assert!(acc.sync_index(index));
        assert!(acc.is_resident(index));
    }
    assert_eq!(acc.stats().get_uploads(), 4);
    for idx in 0..4_usize {
        assert!(acc.is_resident(&indexes[idx]));
        let hits: Option<Vec<Vec<BitOverlap>>> = acc.query_batch(&indexes[idx], &[&docs[idx]], 4);
        assert_eq!(hits, Some(vec![vec![BitOverlap::new(0, 16)]]));
    }
    assert_eq!(acc.stats().get_uploads(), 4);
    assert!(acc.sync_index(&indexes[4]));
    assert!(acc.is_resident(&indexes[4]));
    assert!(!acc.is_resident(&indexes[0]));
    assert!(acc.is_resident(&indexes[1]));
    assert_eq!(acc.stats().get_uploads(), 5);
}

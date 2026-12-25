use super::*;

fn build_synthetic_sdr(width: u16, active_bits: usize, seed: u64) -> Sdr {
    let mut state: u64 = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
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

fn eager_gpu_policy() -> DispatchPolicy {
    let mut policy: DispatchPolicy = DispatchPolicy::new();
    let _: &mut DispatchPolicy = policy
        .set_batch_gpu_resident_work(1)
        .set_batch_gpu_cold_min_queries(1)
        .set_batch_gpu_min_overlap(1);
    policy
}

fn software_enabled_config() -> WgpuAcceleratorConfig {
    let mut cfg: WgpuAcceleratorConfig = WgpuAcceleratorConfig::new();
    let _: &mut WgpuAcceleratorConfig = cfg.set_allow_fallback_adapter(true);
    cfg
}

#[test]
fn disabled_accelerator_always_falls_back_to_cpu() {
    let _gpu_guard: Result<MutexGuard<'_, ()>, _> = GPU_TEST_LOCK.lock();
    let mut index: InvertedBitIndex = InvertedBitIndex::with_width(2048);
    let mut corpus: Vec<Sdr> = Vec::with_capacity(64);
    for id in 0..64_u32 {
        let sdr: Sdr = build_synthetic_sdr(2048, 32, u64::from(id) + 1);
        index.insert(id, &sdr);
        corpus.push(sdr);
    }
    let acc: WgpuSdrAccelerator = WgpuSdrAccelerator::disabled();
    assert!(!acc.is_available());
    assert!(!acc.sync_index(&index));
    assert!(!acc.is_resident(&index));
    let queries: Vec<&Sdr> = corpus.iter().take(8).collect();
    assert_eq!(acc.query_batch(&index, &queries, 2), None);
    assert_eq!(acc.stats().get_fallbacks(), 1);
    let policy: DispatchPolicy = eager_gpu_policy();
    let expected: Vec<Vec<BitOverlap>> =
        index.query_overlaps_batch(&queries, 2, &DispatchPolicy::cpu_only(), None);
    let (actual, backend): (Vec<Vec<BitOverlap>>, ComputeBackend) =
        index.query_overlaps_batch_with_backend(&queries, 2, &policy, Some(&acc));
    assert_ne!(backend, ComputeBackend::Gpu);
    assert_eq!(actual, expected);
}

#[test]
fn tiny_bit_plane_limit_triggers_exact_cpu_fallback() {
    let _gpu_guard: Result<MutexGuard<'_, ()>, _> = GPU_TEST_LOCK.lock();
    let mut index: InvertedBitIndex = InvertedBitIndex::with_width(2048);
    let mut corpus: Vec<Sdr> = Vec::with_capacity(32);
    for id in 0..32_u32 {
        let sdr: Sdr = build_synthetic_sdr(2048, 32, u64::from(id) + 100);
        index.insert(id, &sdr);
        corpus.push(sdr);
    }
    let mut cfg: WgpuAcceleratorConfig = software_enabled_config();
    let _: &mut WgpuAcceleratorConfig = cfg.set_max_bit_plane_bytes(64);
    let acc: WgpuSdrAccelerator = WgpuSdrAccelerator::with_config(cfg);
    assert!(!acc.sync_index(&index));
    assert!(!acc.is_resident(&index));
    let queries: Vec<&Sdr> = corpus.iter().take(4).collect();
    assert_eq!(acc.query_batch(&index, &queries, 2), None);
    assert!(acc.stats().get_fallbacks() >= 1);
    let policy: DispatchPolicy = eager_gpu_policy();
    let expected: Vec<Vec<BitOverlap>> =
        index.query_overlaps_batch(&queries, 2, &DispatchPolicy::cpu_only(), None);
    let (actual, backend): (Vec<Vec<BitOverlap>>, ComputeBackend) =
        index.query_overlaps_batch_with_backend(&queries, 2, &policy, Some(&acc));
    assert_ne!(backend, ComputeBackend::Gpu);
    assert_eq!(actual, expected);
}

#[test]
fn tiny_hit_buffer_overflow_triggers_exact_cpu_fallback() {
    let _gpu_guard: Result<MutexGuard<'_, ()>, _> = GPU_TEST_LOCK.lock();
    let mut index: InvertedBitIndex = InvertedBitIndex::with_width(2048);
    let mut corpus: Vec<Sdr> = Vec::with_capacity(32);
    for id in 0..32_u32 {
        let sdr: Sdr = build_synthetic_sdr(2048, 32, u64::from(id) + 500);
        index.insert(id, &sdr);
        corpus.push(sdr);
    }
    let mut cfg: WgpuAcceleratorConfig = software_enabled_config();
    let _: &mut WgpuAcceleratorConfig = cfg.set_max_hits_per_batch(1);
    let acc: WgpuSdrAccelerator = WgpuSdrAccelerator::with_config(cfg);
    let queries: Vec<&Sdr> = corpus.iter().take(8).collect();
    let direct: Option<Vec<Vec<BitOverlap>>> = acc.query_batch(&index, &queries, 2);
    assert_eq!(direct, None);
    assert!(acc.stats().get_fallbacks() >= 1);
    let policy: DispatchPolicy = eager_gpu_policy();
    let expected: Vec<Vec<BitOverlap>> =
        index.query_overlaps_batch(&queries, 2, &DispatchPolicy::cpu_only(), None);
    let (actual, backend): (Vec<Vec<BitOverlap>>, ComputeBackend) =
        index.query_overlaps_batch_with_backend(&queries, 2, &policy, Some(&acc));
    assert_ne!(backend, ComputeBackend::Gpu);
    assert_eq!(actual, expected);
}

#[test]
fn zero_hit_cap_falls_back_cleanly() {
    let _gpu_guard: Result<MutexGuard<'_, ()>, _> = GPU_TEST_LOCK.lock();
    let mut index: InvertedBitIndex = InvertedBitIndex::with_width(256);
    let sdr: Sdr = build_synthetic_sdr(256, 16, 42);
    index.insert(0, &sdr);
    let mut cfg: WgpuAcceleratorConfig = software_enabled_config();
    let _: &mut WgpuAcceleratorConfig = cfg.set_max_hits_per_batch(0);
    let acc: WgpuSdrAccelerator = WgpuSdrAccelerator::with_config(cfg);
    let queries: [&Sdr; 1] = [&sdr];
    assert_eq!(acc.query_batch(&index, &queries, 1), None);
    let policy: DispatchPolicy = eager_gpu_policy();
    let expected: Vec<Vec<BitOverlap>> =
        index.query_overlaps_batch(&queries, 1, &DispatchPolicy::cpu_only(), None);
    let (actual, backend): (Vec<Vec<BitOverlap>>, ComputeBackend) =
        index.query_overlaps_batch_with_backend(&queries, 1, &policy, Some(&acc));
    assert_ne!(backend, ComputeBackend::Gpu);
    assert_eq!(actual, expected);
}

#[test]
fn shutdown_marks_device_unavailable_and_triggers_cpu_fallback() {
    let _gpu_guard: Result<MutexGuard<'_, ()>, _> = GPU_TEST_LOCK.lock();
    let mut index: InvertedBitIndex = InvertedBitIndex::with_width(256);
    let sdr: Sdr = build_synthetic_sdr(256, 16, 77);
    index.insert(0, &sdr);
    let lazy_acc: WgpuSdrAccelerator = WgpuSdrAccelerator::with_config(software_enabled_config());
    lazy_acc.shutdown();
    assert_eq!(lazy_acc.status(), GpuStatus::Uninitialized);
    let acc: WgpuSdrAccelerator = WgpuSdrAccelerator::with_config(software_enabled_config());
    assert!(acc.sync_index(&index));
    assert_eq!(acc.status(), GpuStatus::Ready);
    assert!(acc.device_info().is_some());
    assert!(acc.is_resident(&index));
    acc.shutdown();
    assert_eq!(acc.status(), GpuStatus::Unavailable);
    assert_eq!(acc.device_info(), None);
    assert!(!acc.is_available());
    assert!(!acc.warm_up());
    assert!(!acc.is_resident(&index));
    assert!(!acc.sync_index(&index));
    let queries: [&Sdr; 1] = [&sdr];
    assert_eq!(acc.query_batch(&index, &queries, 1), None);
    assert!(acc.stats().get_fallbacks() >= 1);
    let policy: DispatchPolicy = eager_gpu_policy();
    let expected: Vec<Vec<BitOverlap>> =
        index.query_overlaps_batch(&queries, 1, &DispatchPolicy::cpu_only(), None);
    let (actual, backend): (Vec<Vec<BitOverlap>>, ComputeBackend) =
        index.query_overlaps_batch_with_backend(&queries, 1, &policy, Some(&acc));
    assert_ne!(backend, ComputeBackend::Gpu);
    assert_eq!(actual, expected);
}

#[test]
fn default_hardware_only_config_executes_exact_results_on_any_host() {
    let _gpu_guard: Result<MutexGuard<'_, ()>, _> = GPU_TEST_LOCK.lock();
    let mut index: InvertedBitIndex = InvertedBitIndex::with_width(256);
    let sdr: Sdr = build_synthetic_sdr(256, 16, 99);
    index.insert(0, &sdr);
    let acc: WgpuSdrAccelerator = WgpuSdrAccelerator::new();
    let ready: bool = acc.warm_up();
    if ready {
        assert_eq!(acc.status(), GpuStatus::Ready);
    } else {
        assert_eq!(acc.status(), GpuStatus::Unavailable);
    }
    let queries: [&Sdr; 1] = [&sdr];
    let expected: Vec<Vec<BitOverlap>> =
        index.query_overlaps_batch(&queries, 1, &DispatchPolicy::cpu_only(), None);
    let actual: Vec<Vec<BitOverlap>> =
        index.query_overlaps_batch(&queries, 1, &eager_gpu_policy(), Some(&acc));
    assert_eq!(actual, expected);
}

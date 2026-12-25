use super::*;

fn eager_text_router() -> TextSparseRouter {
    let mut router: TextSparseRouter = TextSparseRouter::new();
    router.upsert("doc.rust", "rust deterministic sparse engram memory");
    router.upsert("doc.gpu", "vulkan metal webgpu compute shader");
    router.upsert("doc.cjk", "深色主题 界面设置 夜间模式");
    let mut policy: DispatchPolicy = *router.get_dispatch_policy();
    let _: &mut DispatchPolicy = policy
        .set_batch_gpu_resident_work(1)
        .set_batch_gpu_cold_min_queries(1)
        .set_batch_gpu_min_overlap(1);
    let _: &mut TextSparseRouter = router.set_dispatch_policy(policy);
    router
}

#[test]
fn shared_singleton_is_stable_and_matches_cpu_parity() {
    let _gpu_guard: Result<MutexGuard<'_, ()>, _> = GPU_TEST_LOCK.lock();
    let first: &'static WgpuSdrAccelerator = WgpuSdrAccelerator::shared();
    let second: &'static WgpuSdrAccelerator = WgpuSdrAccelerator::shared();
    assert!(ptr::eq(first, second));
    let router: TextSparseRouter = eager_text_router();
    let queries: [&str; 3] = ["rust sparse engram", "vulkan metal gpu", "深色主题"];
    let (expected_rows, _): (Vec<Vec<SparseSearchHit>>, ComputeBackend) =
        router.query_batch_with_accelerator(&queries, 2, 2, None);
    let (shared_rows, shared_backend): (Vec<Vec<SparseSearchHit>>, ComputeBackend) =
        router.query_batch(&queries, 2, 2);
    assert_eq!(shared_rows, expected_rows);
    assert!(matches!(
        shared_backend,
        ComputeBackend::Gpu | ComputeBackend::CpuSingle | ComputeBackend::CpuMulti
    ));
}

#[test]
fn router_query_batch_runs_on_gpu_and_falls_back_when_disabled() {
    let _gpu_guard: Result<MutexGuard<'_, ()>, _> = GPU_TEST_LOCK.lock();
    let router: TextSparseRouter = eager_text_router();
    let queries: [&str; 2] = ["rust sparse engram", "vulkan metal gpu"];
    let (expected_rows, _): (Vec<Vec<SparseSearchHit>>, ComputeBackend) =
        router.query_batch_with_accelerator(&queries, 2, 2, None);
    let mut cfg: WgpuAcceleratorConfig = WgpuAcceleratorConfig::new();
    let _: &mut WgpuAcceleratorConfig = cfg.set_allow_fallback_adapter(true);
    let acc: WgpuSdrAccelerator = WgpuSdrAccelerator::with_config(cfg);
    let (gpu_rows, gpu_backend): (Vec<Vec<SparseSearchHit>>, ComputeBackend) =
        router.query_batch_with_accelerator(&queries, 2, 2, Some(&acc));
    assert_eq!(gpu_backend, ComputeBackend::Gpu);
    assert_eq!(gpu_rows, expected_rows);
    let disabled: WgpuSdrAccelerator = WgpuSdrAccelerator::disabled();
    let (fallback_rows, fallback_backend): (Vec<Vec<SparseSearchHit>>, ComputeBackend) =
        router.query_batch_with_accelerator(&queries, 2, 2, Some(&disabled));
    assert_ne!(fallback_backend, ComputeBackend::Gpu);
    assert_eq!(fallback_rows, expected_rows);
}

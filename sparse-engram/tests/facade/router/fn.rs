use super::*;

struct MockRouterAccelerator;

impl SdrAccelerator for MockRouterAccelerator {
    fn is_available(&self) -> bool {
        true
    }

    fn is_resident(&self, _revision: u64) -> bool {
        true
    }

    fn query_batch(
        &self,
        index: &InvertedBitIndex,
        queries: &[&Sdr],
        min_overlap: usize,
    ) -> Option<Vec<Vec<BitOverlap>>> {
        let rows: Vec<Vec<BitOverlap>> = queries
            .iter()
            .map(|query: &&Sdr| index.query_overlaps_min(query, min_overlap as u32))
            .collect();
        Some(rows)
    }
}

#[test]
fn sdr_config_compact_matches_brain_config_compact() {
    let compact: SdrConfig = SdrConfig::compact();
    let brain_compact: BrainConfig = BrainConfig::compact();
    assert_eq!(compact, *brain_compact.get_sdr());
    assert_eq!(compact.get_width(), 1024);
    assert_eq!(compact.get_target_active(), 32);
    assert_eq!(compact.get_block_size(), 32);
}

#[test]
fn sparse_search_hit_accessors_ordering_and_defaults() {
    let default_hit: SparseSearchHit = SparseSearchHit::default();
    assert!(default_hit.get_id().is_empty());
    assert_eq!(default_hit.get_overlap(), 0);
    assert_eq!(default_hit.get_score_bps(), 0);
    let mut hit: SparseSearchHit = SparseSearchHit::new("doc.alpha".to_string(), 16, 5_000);
    assert_eq!(hit.get_id(), "doc.alpha");
    assert_eq!(hit.get_overlap(), 16);
    assert_eq!(hit.get_score_bps(), 5_000);
    let _: &mut SparseSearchHit = hit
        .set_id("doc.beta".to_string())
        .set_overlap(24)
        .set_score_bps(7_500);
    hit.get_mut_id().push_str(".v2");
    *hit.get_mut_overlap() = 28;
    *hit.get_mut_score_bps() = 8_750;
    assert_eq!(hit.get_id(), "doc.beta.v2");
    assert_eq!(hit.get_overlap(), 28);
    assert_eq!(hit.get_score_bps(), 8_750);
    let set: BTreeSet<SparseSearchHit> = BTreeSet::from([default_hit, hit.clone()]);
    assert_eq!(set.len(), 2);
}

#[test]
fn text_sparse_router_upsert_update_remove_clear_and_query_boundaries() {
    let mut router: TextSparseRouter = TextSparseRouter::default();
    assert!(router.is_empty());
    assert_eq!(router.len(), 0);
    assert!(router.query("rust memory", 1, 0).is_empty());
    assert!(router.query("rust memory", 1, 5).is_empty());
    router.upsert("   ", "ignored blank identifier");
    assert!(router.is_empty());
    router.upsert("doc.rust", "rust deterministic sparse engram memory");
    router.upsert("doc.gpu", "vulkan metal webgpu compute shader");
    router.upsert("doc.cjk", "深色主题 界面设置 夜间模式");
    assert!(!router.is_empty());
    assert_eq!(router.len(), 3);
    assert!(router.query("   ", 1, 5).is_empty());
    assert!(router.query("!!!", 1, 5).is_empty());
    let hits: Vec<SparseSearchHit> = router.query("deterministic sparse engram", 0, 1);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].get_id(), "doc.rust");
    assert!(hits[0].get_overlap() > 0);
    assert!(hits[0].get_score_bps() > 0);
    assert!(hits[0].get_score_bps() <= 10_000);
    let cjk_hits: Vec<SparseSearchHit> = router.query("深色主题", 1, 3);
    assert!(!cjk_hits.is_empty());
    assert_eq!(cjk_hits[0].get_id(), "doc.cjk");
    router.upsert("doc.rust", "quantum photonics optical lattice");
    assert_eq!(router.len(), 3);
    let updated_hits: Vec<SparseSearchHit> = router.query("quantum photonics", 1, 2);
    assert_eq!(updated_hits[0].get_id(), "doc.rust");
    assert!(!router.remove("doc.missing"));
    assert!(router.remove("doc.rust"));
    assert_eq!(router.len(), 2);
    let cloned: TextSparseRouter = router.clone();
    assert_eq!(cloned.len(), 2);
    router.clear();
    assert!(router.is_empty());
    assert_eq!(router.len(), 0);
}

#[test]
fn text_sparse_router_batch_and_accelerator_dispatch() {
    let mut router: TextSparseRouter = TextSparseRouter::new();
    let (empty_rows, empty_backend): (Vec<Vec<SparseSearchHit>>, ComputeBackend) =
        router.query_batch(&[], 1, 3);
    assert!(empty_rows.is_empty());
    assert_eq!(empty_backend, ComputeBackend::CpuSingle);
    let (zero_k_rows, zero_k_backend): (Vec<Vec<SparseSearchHit>>, ComputeBackend) =
        router.query_batch(&["rust"], 1, 0);
    assert_eq!(zero_k_rows, vec![Vec::new()]);
    assert_eq!(zero_k_backend, ComputeBackend::CpuSingle);
    let (empty_idx_rows, empty_idx_backend): (Vec<Vec<SparseSearchHit>>, ComputeBackend) =
        router.query_batch(&["rust"], 1, 3);
    assert_eq!(empty_idx_rows, vec![Vec::new()]);
    assert_eq!(empty_idx_backend, ComputeBackend::CpuSingle);
    router.upsert("d1", "rust sparse engram retrieval");
    router.upsert("d2", "vulkan metal gpu compute");
    let (rows_cpu, backend_cpu): (Vec<Vec<SparseSearchHit>>, ComputeBackend) =
        router.query_batch(&["rust sparse engram", "!!!", "vulkan metal gpu"], 2, 2);
    assert_eq!(backend_cpu, ComputeBackend::CpuSingle);
    assert_eq!(rows_cpu.len(), 3);
    assert_eq!(rows_cpu[0][0].get_id(), "d1");
    assert!(rows_cpu[1].is_empty());
    assert_eq!(rows_cpu[2][0].get_id(), "d2");
    let mut policy: DispatchPolicy = *router.get_dispatch_policy();
    let _: &mut DispatchPolicy = policy
        .set_batch_gpu_resident_work(1)
        .set_batch_gpu_cold_min_queries(1)
        .set_batch_gpu_min_overlap(1);
    let _: &mut TextSparseRouter = router.set_dispatch_policy(policy);
    let _: &mut DispatchPolicy = router.get_mut_dispatch_policy();
    let acc: MockRouterAccelerator = MockRouterAccelerator;
    let (rows_gpu, backend_gpu): (Vec<Vec<SparseSearchHit>>, ComputeBackend) = router
        .query_batch_with_accelerator(
            &["rust sparse engram", "!!!", "vulkan metal gpu"],
            2,
            2,
            Some(&acc),
        );
    assert_eq!(backend_gpu, ComputeBackend::Gpu);
    assert_eq!(rows_gpu, rows_cpu);
}

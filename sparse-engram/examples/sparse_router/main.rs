mod r#const;

use sparse_engram::{
    AliasRouter, ComputeBackend, ComputeMode, EngramError, SparseSearchHit, TextSparseRouter,
    TextSparseRouterConfig,
};

use r#const::*;

/// Demonstrates `TextSparseRouter` tag filtering, slot compaction, persistence, and `AliasRouter` matching.
///
/// # Returns
///
/// - `Result<(), EngramError>` - `Ok(())` when every router and snapshot operation succeeds.
fn main() -> Result<(), EngramError> {
    let mut router: TextSparseRouter =
        TextSparseRouter::with_config(TextSparseRouterConfig::with_mode(ComputeMode::Auto))?;
    router.upsert_with_tags(DOC_ID_RUST, DOC_TEXT_RUST, &[TAG_CORE, TAG_PROD]);
    router.upsert_with_tags(DOC_ID_GPU, DOC_TEXT_GPU, &[TAG_CORE]);
    router.upsert_with_tags(DOC_ID_CJK, DOC_TEXT_CJK, &[TAG_UI]);
    let filtered: Vec<SparseSearchHit> =
        router.query_with_tags(SAMPLE_QUERY, &[TAG_CORE, TAG_PROD], 1, 3);
    let top_id: &str = filtered
        .first()
        .map_or(FALLBACK_NONE, |hit: &SparseSearchHit| hit.get_id().as_str());
    println!("filtered top hit: {top_id}");
    let (batch_rows, backend): (Vec<Vec<SparseSearchHit>>, ComputeBackend) =
        router.query_batch(&[SAMPLE_QUERY, DOC_TEXT_GPU], 1, 2);
    println!("batch queries={} backend={backend:?}", batch_rows.len());
    let removed: usize = router.remove_batch(&[DOC_ID_GPU]);
    let reclaimed: usize = router.compact();
    println!(
        "removed={removed} reclaimed={reclaimed} live={}",
        router.len()
    );
    let snapshot: Vec<u8> = router.to_bytes();
    let restored: TextSparseRouter = TextSparseRouter::from_bytes(&snapshot)?;
    println!(
        "restored router len={} snapshot={}B",
        restored.len(),
        snapshot.len()
    );
    let mut aliases: AliasRouter =
        AliasRouter::with_aliases(&[(ALIAS_TRIGGER_ZH, ALIAS_EXPANSION_EN)]);
    aliases.register(CMD_ID_DARK, CMD_LABEL_DARK, CMD_KEYWORDS_DARK);
    let alias_hits: Vec<SparseSearchHit> = aliases.match_query(ALIAS_TRIGGER_ZH, 1);
    let matched_cmd: &str = alias_hits
        .first()
        .map_or(FALLBACK_NONE, |hit: &SparseSearchHit| hit.get_id().as_str());
    println!("alias matched command: {matched_cmd}");
    Ok(())
}

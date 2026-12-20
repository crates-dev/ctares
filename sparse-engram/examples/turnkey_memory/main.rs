mod r#const;

use sparse_engram::{
    BrainConfig, ComputeMode, DataFormat, EngramError, GroundedMemory, GroundedMemoryResult,
    MemoryRecallHit,
};

use r#const::*;

/// Demonstrates `GroundedMemory` lifecycle, conflict-free updates, category recall, and `GMEN` snapshot persistence.
///
/// # Returns
///
/// - `Result<(), EngramError>` - `Ok(())` when every memory and snapshot operation succeeds.
fn main() -> Result<(), EngramError> {
    let mut config: BrainConfig = BrainConfig::compact();
    let _: &mut BrainConfig = config.set_compute_mode(ComputeMode::Auto);
    let mut memory: GroundedMemory = GroundedMemory::with_config(config)?;
    let _: Option<String> = memory.observe_entry(KEY_DB_PORT, CAT_INFRA, ENTRY_PORT_INITIAL);
    let _: Option<String> = memory.observe_entry(KEY_DEPLOY_NOTE, CAT_OPS, ENTRY_DEPLOY_NOTE);
    let _: Option<String> = memory.observe_fact(FACT_SUBJECT, FACT_RELATION, FACT_OBJECT);
    let _: Option<String> = memory.update_entry(KEY_DB_PORT, CAT_INFRA, ENTRY_PORT_UPDATED);
    let verdicts: Vec<GroundedMemoryResult> =
        memory.ask_grounded_batch(&[QUERY_PORT, QUERY_CAPITAL]);
    for verdict in &verdicts {
        println!(
            "verdict={:?} answer='{}' confidence_bps={}",
            verdict.get_verdict(),
            verdict.get_answer(),
            verdict.get_confidence_bps()
        );
    }
    let ops_hits: Vec<MemoryRecallHit> =
        memory.recall_text_with_category(RECALL_CUE_OPS, CAT_OPS, 3);
    println!("ops recall hits={}", ops_hits.len());
    let consolidated: usize = memory.consolidate();
    let bytes: Vec<u8> = memory.to_bytes()?;
    let restored: GroundedMemory = GroundedMemory::from_bytes(&bytes)?;
    let restored_ops: Vec<MemoryRecallHit> =
        restored.recall_text_with_category(RECALL_CUE_OPS, CAT_OPS, 3);
    let jsonl_len: usize = restored
        .export_exchange_string(DataFormat::Jsonl)
        .map_or(0, |payload: String| payload.len());
    println!(
        "consolidated={} snapshot={}B preserved_ops_hits={} jsonl={}B",
        consolidated,
        bytes.len(),
        restored_ops.len(),
        jsonl_len
    );
    Ok(())
}

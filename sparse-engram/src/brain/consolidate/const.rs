/// Maximum number of linked episodes followed per temporal chain during NREM replay.
pub(crate) const MAX_REPLAY_CHAIN_LEN: usize = 16;

/// Confidence in basis points assigned when promoting a triple episode to consolidated status.
pub(crate) const CONSOLIDATED_FACT_BPS: u16 = 9_500;

/// Minimum synapse permanence protected from homeostatic downscaling during sleep.
pub(crate) const STRONG_SYNAPSE_THRESHOLD: u8 = 160;

/// Maximum per-step cortical surprise in basis points allowed to verify sequence consolidation.
pub(crate) const CONSOLIDATION_SURPRISE_BPS: u16 = 3_000;

/// Default number of NREM sleep consolidation cycles.
pub(crate) const DEFAULT_NREM_CYCLES: u16 = 2;

/// Default maximum dendritic segments across the cortex.
pub(crate) const DEFAULT_MAX_SEGMENTS: u32 = 8_192;

/// Hard upper bound on `max_segments` accepted by [`BrainConfig::validate`].
pub(crate) const MAX_CORTEX_SEGMENTS: u32 = 1_048_576;

/// Default maximum eligibility traces retained.
pub(crate) const DEFAULT_MAX_TRACES: u32 = 256;

/// Default minimum synaptic support to induce a rule.
pub(crate) const DEFAULT_RULE_SUPPORT: u32 = 2;

/// Compact preset SDR width `N`.
pub(crate) const COMPACT_SDR_WIDTH: u16 = 1_024;

/// Default character n-gram length for text encoding.
pub(crate) const DEFAULT_CHAR_NGRAM: u8 = 3;

/// Default hippocampal cue weight in basis points.
pub(crate) const DEFAULT_CUE_WEIGHT: u16 = 7_500;

/// Default maximum neocortical concept assemblies.
pub(crate) const DEFAULT_MAX_CONCEPTS: u32 = 2_048;

/// Default maximum episodes stored in the hippocampus.
pub(crate) const DEFAULT_MAX_EPISODES: u32 = 4_096;

/// Default maximum query traversal hops in the neocortex.
pub(crate) const DEFAULT_MAX_HOPS: u8 = 4;

/// Default minimum dendritic segment matching threshold.
pub(crate) const DEFAULT_MIN_THRESHOLD: u16 = 6;

/// Default synapse permanence pruning threshold.
pub(crate) const DEFAULT_PRUNE_PERM: u8 = 12;

/// Rich preset SDR block size `L`.
pub(crate) const RICH_BLOCK_SIZE: u16 = 64;

/// Rich preset SDR active bit count `W`.
pub(crate) const RICH_SDR_ACTIVE: u16 = 64;

/// Rich preset SDR width `N`.
pub(crate) const RICH_SDR_WIDTH: u16 = 4_096;

/// Compact preset SDR block size `L`.
pub(crate) const COMPACT_BLOCK_SIZE: u16 = 32;

/// Compact preset SDR active bit count `W`.
pub(crate) const COMPACT_SDR_ACTIVE: u16 = 32;

/// Default cells per cortical minicolumn.
pub(crate) const DEFAULT_CELLS_PER_COL: u16 = 8;

/// Default connected synapse permanence threshold.
pub(crate) const DEFAULT_CONNECTED_PERM: u8 = 128;

/// Default cortical dendritic segment cap per cell.
pub(crate) const DEFAULT_CELL_SEGMENTS: u16 = 16;

/// Default initial synapse permanence on growth.
pub(crate) const DEFAULT_INITIAL_PERM: u8 = 104;

/// Default L1 hierarchical clustering vigilance in basis points.
pub(crate) const DEFAULT_L1_VIGILANCE: u16 = 2_200;

/// Default L2 hierarchical clustering vigilance in basis points.
pub(crate) const DEFAULT_L2_VIGILANCE: u16 = 1_800;

/// Default maximum new REM hypotheses generated per sleep.
pub(crate) const DEFAULT_MAX_HYPOTHESES: u32 = 64;

/// Default maximum synapses stored per dendritic segment.
pub(crate) const DEFAULT_MAX_SYNAPSES: u16 = 16;

/// Default minimum hippocampal recall score in basis points.
pub(crate) const DEFAULT_MIN_RECALL_BPS: u16 = 1_500;

/// Default synaptic permanence decrement on inactive presynaptic input.
pub(crate) const DEFAULT_PERM_DECREMENT: u8 = 14;

/// Default synaptic permanence increment on active presynaptic input.
pub(crate) const DEFAULT_PERM_INCREMENT: u8 = 36;

/// Default apical overlap bonus cap.
pub(crate) const DEFAULT_APICAL_CAP: u16 = 4;

/// Default hippocampal context weight in basis points.
pub(crate) const DEFAULT_CONTEXT_WEIGHT: u16 = 2_500;

/// Default NREM homeostatic downscale delta.
pub(crate) const DEFAULT_DOWNSCALE_DELTA: u8 = 8;

/// Default neocortical maximum support bits per concept.
pub(crate) const DEFAULT_MAX_SUPPORT: u16 = 64;

/// Default dendritic segment activation threshold.
pub(crate) const DEFAULT_ACTIVATION_THR: u16 = 10;

/// Default same-label concept merge similarity in basis points.
pub(crate) const DEFAULT_MERGE_SIM_BPS: u16 = 7_500;

/// Default minimum REM hypothesis confidence in basis points.
pub(crate) const DEFAULT_MIN_HYP_BPS: u16 = 2_500;

/// Default minimum eligibility trace strength in basis points.
pub(crate) const DEFAULT_MIN_TRACE_BPS: u16 = 200;

/// Default predicted-inactive synapse decrement.
pub(crate) const DEFAULT_PRED_DECREMENT: u8 = 2;

/// Default NREM replay batch size.
pub(crate) const DEFAULT_REPLAY_BATCH: u32 = 512;

/// Default reward EMA smoothing factor in basis points.
pub(crate) const DEFAULT_REWARD_EMA_BPS: u16 = 2_000;

/// Default rule induction precision in basis points.
pub(crate) const DEFAULT_RULE_PREC_BPS: u16 = 6_000;

/// Default scalar encoder resolution in milli-units.
pub(crate) const DEFAULT_SCALAR_RES: i64 = 1_000;

/// Default eligibility trace decay factor in basis points.
pub(crate) const DEFAULT_TRACE_DECAY_BPS: u16 = 7_500;

/// Default neocortical weight-halving threshold.
pub(crate) const DEFAULT_WEIGHT_HALVE: u8 = 250;

/// Compact preset cells per cortical minicolumn.
pub(crate) const COMPACT_CELLS_PER_COL: u16 = 4;

/// Default consolidation acetylcholine level in basis points.
pub(crate) const DEFAULT_CONSOL_ACH_BPS: u16 = 4_000;

/// Default consolidation norepinephrine level in basis points.
pub(crate) const DEFAULT_CONSOL_NE_BPS: u16 = 2_000;

/// Default NREM homeostatic downscale threshold.
pub(crate) const DEFAULT_DOWNSCALE_THR: u8 = 40;

/// Default hippocampal reconsolidation context similarity in basis points.
pub(crate) const DEFAULT_RECON_CTX_BPS: u16 = 7_000;

/// Default hippocampal reconsolidation pattern similarity in basis points.
pub(crate) const DEFAULT_RECON_SIM_BPS: u16 = 9_200;

/// Default supervised ART vigilance in basis points.
pub(crate) const DEFAULT_SUP_VIGILANCE: u16 = 2_800;

/// Default unsupervised ART vigilance in basis points.
pub(crate) const DEFAULT_UNSUP_VIGILANCE: u16 = 4_500;

/// Rich preset cells per cortical minicolumn (`4096 * 8 = 32768 <= 65535`).
pub(crate) const RICH_CELLS_PER_COL: u16 = 8;

/// Rich preset neocortical maximum support bits per concept.
pub(crate) const RICH_MAX_SUPPORT: u16 = 128;

/// Validation error when a basis-point field exceeds `BPS_SCALE`.
pub(crate) const ERR_BPS_RANGE: &str = "basis-point parameter exceeds 10000";

/// Validation error when `max_query_hops` is zero.
pub(crate) const ERR_MAX_HOPS: &str = "max_query_hops must be at least 1";

/// Validation error when `sdr.width` is outside the supported range.
pub(crate) const ERR_SDR_WIDTH: &str = "sdr width out of allowed range";

/// Validation error when `sdr.block_size` is below the minimum.
pub(crate) const ERR_BLOCK_SIZE: &str = "sdr block_size must be at least 8";

/// Validation error when `char_ngram_len` is zero.
pub(crate) const ERR_CHAR_NGRAM: &str = "char_ngram_len must be at least 1";

/// Validation error when `sdr.width * cortex.cells_per_column` exceeds `MAX_CELLS`.
pub(crate) const ERR_CELL_LIMIT: &str = "total cortical cells exceed u16::MAX";

/// Validation error when `cue_weight_bps + context_weight_bps != 10_000`.
pub(crate) const ERR_RECALL_SUM: &str = "cue_weight_bps + context_weight_bps must equal 10000";

/// Validation error when `default_scalar_resolution_milli <= 0`.
pub(crate) const ERR_SCALAR_RES: &str = "default_scalar_resolution_milli must be positive";

/// Validation error when `cells_per_column` is zero.
pub(crate) const ERR_CELLS_ZERO: &str = "cells_per_column must be at least 1";

/// Validation error when `max_segments` is zero.
pub(crate) const ERR_MAX_SEGS: &str = "max_segments must be at least 1";

/// Validation error when `sdr.width` is not a multiple of `sdr.block_size`.
pub(crate) const ERR_BLOCK_MULT: &str = "sdr width must be divisible by block_size";

/// Validation error when `min_threshold > activation_threshold`.
pub(crate) const ERR_MIN_ACT: &str = "min_threshold must not exceed activation_threshold";

/// Validation error when `prune_threshold > connected_threshold`.
pub(crate) const ERR_PRUNE_THR: &str = "prune_threshold must not exceed connected_threshold";

/// Validation error when `sdr.target_active` is below the minimum.
pub(crate) const ERR_TARGET_MIN: &str = "sdr target_active must be at least 8";

/// Validation error when `max_segments_per_cell` is zero.
pub(crate) const ERR_CELL_SEGS: &str = "max_segments_per_cell must be at least 1";

/// Validation error when `max_synapses_per_segment` is zero.
pub(crate) const ERR_MAX_SYN: &str = "max_synapses_per_segment must be at least 1";

/// Validation error when `activation_threshold > max_synapses_per_segment`.
pub(crate) const ERR_ACT_MAX: &str = "activation_threshold exceeds max_synapses_per_segment";

/// Validation error when `weight_halve_threshold < 2`.
pub(crate) const ERR_HALVE_THR: &str = "weight_halve_threshold must be at least 2";

/// Validation error when `sdr.width / sdr.block_size != sdr.target_active`.
pub(crate) const ERR_TARGET_EQ: &str = "sdr width / block_size must equal target_active";

/// Validation error when `max_episodes` is zero.
pub(crate) const ERR_MAX_EPISODES: &str = "max_episodes must be at least 1";

/// Validation error when `max_concepts` is zero.
pub(crate) const ERR_MAX_CONCEPTS: &str = "max_concepts must be at least 1";

/// Validation error when `max_support_bits` is zero.
pub(crate) const ERR_MAX_SUPPORT: &str = "max_support_bits must be at least 1";

/// Validation error when `max_synapses_per_segment` exceeds `total_cells`.
pub(crate) const ERR_MAX_SYN_CELLS: &str = "max_synapses_per_segment exceeds total cortical cells";

/// Validation error when `max_segments` exceeds `MAX_CORTEX_SEGMENTS`.
pub(crate) const ERR_MAX_SEGS_CAP: &str = "max_segments exceeds allowed maximum";

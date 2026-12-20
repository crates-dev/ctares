use super::*;

/// Sparse distributed representation and block-code geometry parameters.
#[derive(Clone, Copy, Data, Debug, Eq, Hash, New, PartialEq)]
pub struct SdrConfig {
    /// Total SDR width `N`.
    #[get(type(copy))]
    pub(crate) width: u16,
    /// Target active bit count `W` (equal to `width / block_size`).
    #[get(type(copy))]
    pub(crate) target_active: u16,
    /// Block size `L` for sparse block codes.
    #[get(type(copy))]
    pub(crate) block_size: u16,
}

/// Stateless deterministic sparse encoder parameters.
#[derive(Clone, Copy, Data, Debug, Eq, Hash, PartialEq)]
pub struct EncoderConfig {
    /// Deterministic base seed for token and symbol hashing.
    #[get(type(copy))]
    pub(crate) seed: u64,
    /// Whether text encoding includes bound adjacent word bigrams.
    #[get(type(copy))]
    pub(crate) use_bigrams: bool,
    /// Whether text encoding reserves every fourth block for character n-grams.
    #[get(type(copy))]
    pub(crate) use_char_ngrams: bool,
    /// Length of padded character n-grams used in text encoding.
    #[get(type(copy))]
    pub(crate) char_ngram_len: u8,
    /// Whether scalar encoding uses three multiscale quantization tiers.
    #[get(type(copy))]
    pub(crate) multiscale_scalar: bool,
    /// Default scalar resolution in milli-units when not specified by the caller.
    #[get(type(copy))]
    pub(crate) default_scalar_resolution_milli: i64,
}

/// Active dendritic predictive coding cortical parameters.
#[derive(Clone, Copy, Data, Debug, Eq, Hash, PartialEq)]
pub struct CortexConfig {
    /// Number of cells per cortical minicolumn.
    #[get(type(copy))]
    pub(crate) cells_per_column: u16,
    /// Initial permanence assigned to newly grown synapses.
    #[get(type(copy))]
    pub(crate) initial_permanence: u8,
    /// Minimum permanence for a synapse to be considered connected.
    #[get(type(copy))]
    pub(crate) connected_threshold: u8,
    /// Base permanence increment applied on reinforcement.
    #[get(type(copy))]
    pub(crate) permanence_increment: u8,
    /// Permanence decrement applied to inactive presynaptic synapses on active segments.
    #[get(type(copy))]
    pub(crate) permanence_decrement: u8,
    /// Gentle permanence decrement applied when a predicted column stays inactive.
    #[get(type(copy))]
    pub(crate) predicted_decrement: u8,
    /// Permanence strictly below which a synapse is pruned.
    #[get(type(copy))]
    pub(crate) prune_threshold: u8,
    /// Maximum number of synapses stored on a single dendritic segment.
    #[get(type(copy))]
    pub(crate) max_synapses_per_segment: u16,
    /// Connected overlap plus apical bonus required to depolarize a cell.
    #[get(type(copy))]
    pub(crate) activation_threshold: u16,
    /// Potential overlap required for a segment to count as matching.
    #[get(type(copy))]
    pub(crate) min_threshold: u16,
    /// Maximum dendritic segments retained per cell.
    #[get(type(copy))]
    pub(crate) max_segments_per_cell: u16,
    /// Global cap on dendritic segments across the cortex.
    #[get(type(copy))]
    pub(crate) max_segments: u32,
    /// Maximum bonus contribution from top-down apical feedback.
    #[get(type(copy))]
    pub(crate) apical_bonus_cap: u16,
}

/// Fast one-shot hippocampal episodic memory parameters.
#[derive(Clone, Copy, Data, Debug, Eq, Hash, PartialEq)]
pub struct HippocampusConfig {
    /// Maximum number of episodes retained before eviction.
    #[get(type(copy))]
    pub(crate) max_episodes: u32,
    /// Minimum pattern similarity in basis points to reconsolidate an episode in place.
    #[get(type(copy))]
    pub(crate) reconsolidate_similarity_bps: u16,
    /// Minimum context similarity in basis points to reconsolidate an episode in place.
    #[get(type(copy))]
    pub(crate) reconsolidate_context_bps: u16,
    /// Blend weight in basis points given to cue similarity during recall.
    #[get(type(copy))]
    pub(crate) cue_weight_bps: u16,
    /// Blend weight in basis points given to context similarity during recall.
    #[get(type(copy))]
    pub(crate) context_weight_bps: u16,
    /// Minimum blended similarity in basis points required to return a recall hit.
    #[get(type(copy))]
    pub(crate) min_recall_bps: u16,
}

/// Slow hierarchical neocortical semantic memory parameters.
#[derive(Clone, Copy, Data, Debug, Eq, Hash, PartialEq)]
pub struct NeocortexConfig {
    /// ART vigilance threshold in basis points for supervised concept absorption.
    #[get(type(copy))]
    pub(crate) supervised_vigilance_bps: u16,
    /// ART vigilance threshold in basis points for unsupervised concept absorption.
    #[get(type(copy))]
    pub(crate) unsupervised_vigilance_bps: u16,
    /// Maximum weighted support bits retained per concept assembly.
    #[get(type(copy))]
    pub(crate) max_support_bits: u16,
    /// Maximum number of concept assemblies stored in the neocortex.
    #[get(type(copy))]
    pub(crate) max_concepts: u32,
    /// Support weight threshold that triggers halving all weights on an assembly.
    #[get(type(copy))]
    pub(crate) weight_halve_threshold: u8,
    /// Maximum hop depth for relational inference queries.
    #[get(type(copy))]
    pub(crate) max_query_hops: u8,
}

/// Neuromodulator and three-factor eligibility trace parameters.
#[derive(Clone, Copy, Data, Debug, Eq, Hash, PartialEq)]
pub struct NeuromodConfig {
    /// Initial acetylcholine level in basis points.
    #[get(type(copy))]
    pub(crate) initial_ach_bps: u16,
    /// Initial norepinephrine level in basis points.
    #[get(type(copy))]
    pub(crate) initial_ne_bps: u16,
    /// Exponential moving-average smoothing factor for the reward baseline in basis points.
    #[get(type(copy))]
    pub(crate) reward_ema_alpha_bps: u16,
    /// Maximum number of active eligibility traces retained.
    #[get(type(copy))]
    pub(crate) max_traces: u32,
    /// Multiplicative per-step eligibility trace decay factor in basis points.
    #[get(type(copy))]
    pub(crate) trace_decay_bps: u16,
    /// Minimum strength in basis points below which an eligibility trace is dropped.
    #[get(type(copy))]
    pub(crate) min_trace_strength_bps: u16,
    /// Acetylcholine level in basis points applied during offline replay.
    #[get(type(copy))]
    pub(crate) consolidation_ach_bps: u16,
    /// Norepinephrine level in basis points applied during offline replay.
    #[get(type(copy))]
    pub(crate) consolidation_ne_bps: u16,
}

/// Offline NREM and REM sleep consolidation parameters.
#[derive(Clone, Copy, Data, Debug, Eq, Hash, PartialEq)]
pub struct SleepConfig {
    /// Number of NREM replay cycles to execute.
    #[get(type(copy))]
    pub(crate) nrem_cycles: u16,
    /// Maximum episodes sampled per NREM replay cycle.
    #[get(type(copy))]
    pub(crate) replay_batch_size: u32,
    /// Minimum similarity in basis points for merging same-label L0 concept assemblies.
    #[get(type(copy))]
    pub(crate) merge_similarity_bps: u16,
    /// Vigilance threshold in basis points for clustering L0 assemblies into L1.
    #[get(type(copy))]
    pub(crate) l1_vigilance_bps: u16,
    /// Vigilance threshold in basis points for clustering L1 assemblies into L2.
    #[get(type(copy))]
    pub(crate) l2_vigilance_bps: u16,
    /// Permanence at or below which synapses are downscaled during homeostasis.
    #[get(type(copy))]
    pub(crate) downscale_threshold: u8,
    /// Permanence subtracted from weak synapses during homeostasis.
    #[get(type(copy))]
    pub(crate) downscale_delta: u8,
    /// Permanence strictly below which synapses are pruned during homeostasis.
    #[get(type(copy))]
    pub(crate) prune_threshold: u8,
    /// Whether episodes marked consolidated are evicted from the hippocampus.
    #[get(type(copy))]
    pub(crate) prune_consolidated_episodes: bool,
    /// Whether the REM rule-induction and hypothesis phase is enabled.
    #[get(type(copy))]
    pub(crate) rem_enabled: bool,
    /// Minimum triangle support count required to induce a Horn rule.
    #[get(type(copy))]
    pub(crate) rule_min_support: u32,
    /// Minimum empirical precision in basis points required to induce a Horn rule.
    #[get(type(copy))]
    pub(crate) rule_min_precision_bps: u16,
    /// Maximum novel hypothesis facts emitted per REM cycle.
    #[get(type(copy))]
    pub(crate) max_new_hypotheses: u32,
    /// Minimum confidence in basis points required to retain a hypothesis fact.
    #[get(type(copy))]
    pub(crate) min_hypothesis_bps: u16,
}

/// Top-level configuration aggregate for an Engram brain instance.
#[derive(Clone, Copy, Data, Debug, Eq, Hash, PartialEq)]
pub struct BrainConfig {
    /// Root deterministic 64-bit seed.
    #[get(type(copy))]
    pub(crate) seed: u64,
    /// SDR and sparse block-code geometry.
    pub(crate) sdr: SdrConfig,
    /// Deterministic sparse encoder settings.
    pub(crate) encoder: EncoderConfig,
    /// Active dendritic predictive coding settings.
    pub(crate) cortex: CortexConfig,
    /// Hippocampal episodic store settings.
    pub(crate) hippocampus: HippocampusConfig,
    /// Neocortical semantic store settings.
    pub(crate) neocortex: NeocortexConfig,
    /// Neuromodulator and eligibility trace settings.
    pub(crate) neuromod: NeuromodConfig,
    /// Surprise threshold in basis points above which an observation is flagged anomalous.
    #[get(type(copy))]
    pub(crate) anomaly_threshold_bps: u16,
    /// Execution mode governing CPU/GPU backend dispatch for batch recall and consolidation workloads.
    #[get(type(copy))]
    pub(crate) compute_mode: ComputeMode,
}

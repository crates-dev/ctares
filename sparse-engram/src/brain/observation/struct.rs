use super::*;

/// Ranked next-state prediction combining cortical depolarization and episodic chaining.
#[derive(Clone, Debug, Default, Eq, Getter, New, PartialEq)]
pub struct Prediction {
    /// Decoded symbol or text label predicted to appear next.
    pub(crate) text: String,
    /// Combined confidence score in basis points (`0..=10_000`).
    #[get(type(copy))]
    pub(crate) confidence_bps: u16,
    /// Component score contributed by the predictive cortex in basis points.
    #[get(type(copy))]
    pub(crate) cortex_bps: u16,
    /// Component score contributed by hippocampal CA1 temporal chaining in basis points.
    #[get(type(copy))]
    pub(crate) episodic_bps: u16,
}

/// Ranked class assignment returned by supervised classification queries.
#[derive(Clone, Debug, Default, Eq, Getter, New, PartialEq)]
pub struct ClassificationResult {
    /// Human-readable class label resolved from the lexicon.
    pub(crate) label: String,
    /// Classification confidence score in basis points (`0..=10_000`).
    #[get(type(copy))]
    pub(crate) confidence_bps: u16,
    /// `true` when the winning score came from a consolidated neocortical assembly.
    #[get(type(copy))]
    pub(crate) from_neocortex: bool,
}

/// Ranked completion candidate for an analogy query `a : b :: c : ?`.
#[derive(Clone, Debug, Default, Eq, Getter, New, PartialEq)]
pub struct AnalogyResult {
    /// Predicted target symbol completing the analogy.
    pub(crate) answer: String,
    /// Bridging relation name when derived via relational matching or bundle unbinding.
    pub(crate) relation: String,
    /// Confidence score in basis points (`0..=10_000`).
    #[get(type(copy))]
    pub(crate) confidence_bps: u16,
    /// `true` when produced via sparse block-code vector algebra or bundle unbinding.
    #[get(type(copy))]
    pub(crate) via_vector_algebra: bool,
}

/// Ranked, provenance-tagged answer returned by recall, relational, or `ask` queries.
#[derive(Clone, Debug, Default, Eq, Getter, New, PartialEq)]
pub struct QueryAnswer {
    /// Primary answer text or formatted triple.
    pub(crate) text: String,
    /// Confidence score in basis points (`0..=10_000`).
    #[get(type(copy))]
    pub(crate) confidence_bps: u16,
    /// Subsystem that produced this answer.
    #[get(type(copy))]
    pub(crate) source: AnswerSource,
    /// `true` when backed by an unverified REM-induced hypothesis fact.
    #[get(type(copy))]
    pub(crate) is_hypothesis: bool,
    /// Human-readable provenance string or multi-hop derivation chain.
    pub(crate) explanation: String,
}

/// Summary returned after applying signed reward feedback to eligibility traces.
#[derive(Clone, Copy, Data, Debug, Default, Eq, New, PartialEq)]
pub struct FeedbackReport {
    /// Clamped external reward in signed basis points (`-10_000..=10_000`).
    #[get(type(copy))]
    pub(crate) reward_bps: i16,
    /// Running reward expectation baseline before this update.
    #[get(type(copy))]
    pub(crate) baseline_before_bps: i16,
    /// Running reward expectation baseline after this update.
    #[get(type(copy))]
    pub(crate) baseline_after_bps: i16,
    /// Computed dopamine reward prediction error (`reward - baseline_before`).
    #[get(type(copy))]
    pub(crate) rpe_bps: i16,
    /// Number of cortical synapses whose permanence changed during this update.
    #[get(type(copy))]
    pub(crate) synapses_updated: u32,
}

/// Diagnostic report emitted after observing or stepping an input through the brain.
#[derive(Clone, Copy, Data, Debug, Default, Eq, PartialEq)]
pub struct ObservationReport {
    /// Logical step counter of the brain after this operation.
    #[get(type(copy))]
    pub(crate) step: u64,
    /// Recorded or reconsolidated hippocampal episode identifier (`None` when `learn == false`).
    #[get(type(copy))]
    pub(crate) episode_id: Option<u32>,
    /// Hippocampal novelty score in basis points (`0..=10_000`).
    #[get(type(copy))]
    pub(crate) novelty_bps: u16,
    /// Cortical predictive surprise score in basis points (`0` for non-temporal writes).
    #[get(type(copy))]
    pub(crate) surprise_bps: u16,
    /// `true` when `surprise_bps` meets or exceeds `anomaly_threshold_bps`.
    #[get(type(copy))]
    pub(crate) is_anomaly: bool,
    /// Count of active cortical cells (`0` for non-temporal writes).
    #[get(type(copy))]
    pub(crate) active_cell_count: u32,
    /// Count of bursting unpredicted cortical columns (`0` for non-temporal writes).
    #[get(type(copy))]
    pub(crate) burst_column_count: u16,
    /// Neuromodulatory tone snapshot at the end of the operation.
    pub(crate) modulator: NeuromodulatorState,
}

/// Summary of replay, consolidation, pruning, rule induction, and byte compression during sleep.
#[derive(Clone, Copy, Data, Debug, Default, Eq, PartialEq)]
pub struct SleepReport {
    /// Number of NREM replay cycles executed.
    #[get(type(copy))]
    pub(crate) nrem_cycles_run: u16,
    /// Total episode replay evaluations performed across all NREM cycles.
    #[get(type(copy))]
    pub(crate) episodes_replayed: u32,
    /// Count of episodes newly transitioned from unconsolidated to consolidated.
    #[get(type(copy))]
    pub(crate) episodes_consolidated: u32,
    /// Count of consolidated episodes removed from the hippocampus.
    #[get(type(copy))]
    pub(crate) episodes_pruned: u32,
    /// Count of weak cortical synapses pruned during homeostasis.
    #[get(type(copy))]
    pub(crate) synapses_pruned: u32,
    /// Count of empty cortical dendritic segments pruned during homeostasis.
    #[get(type(copy))]
    pub(crate) segments_pruned: u32,
    /// Count of redundant same-label L0 concept assemblies merged.
    #[get(type(copy))]
    pub(crate) assemblies_merged: u32,
    /// Count of new L1 and L2 superordinate concept abstractions created.
    #[get(type(copy))]
    pub(crate) abstractions_created: u32,
    /// Count of new two-hop Horn rules induced during REM.
    #[get(type(copy))]
    pub(crate) rules_induced: u32,
    /// Count of novel hypothesis facts emitted during REM.
    #[get(type(copy))]
    pub(crate) hypotheses_created: u32,
    /// Count of weak hypothesis facts pruned during REM.
    #[get(type(copy))]
    pub(crate) hypotheses_pruned: u32,
    /// Encoded `.eng` snapshot byte length immediately before sleep.
    #[get(type(copy))]
    pub(crate) bytes_before: u32,
    /// Encoded `.eng` snapshot byte length immediately after sleep.
    #[get(type(copy))]
    pub(crate) bytes_after: u32,
}

/// Aggregated structural, codec, and RAM-footprint telemetry for an [`EngramBrain`].
#[derive(Clone, Copy, Data, Debug, Default, Eq, PartialEq)]
pub struct BrainStats {
    /// Total number of learning steps executed by this brain.
    #[get(type(copy))]
    pub(crate) step_count: u64,
    /// Total number of interned lexicon entries.
    #[get(type(copy))]
    pub(crate) lexicon_count: u32,
    /// Current neuromodulatory tone (`ACh`, `NE`, `DA`).
    pub(crate) modulator: NeuromodulatorState,
    /// Active dendritic cortex telemetry.
    pub(crate) cortex: CortexStats,
    /// Hippocampal episodic store telemetry.
    pub(crate) hippocampus: HippocampusStats,
    /// Neocortical semantic store telemetry.
    pub(crate) neocortex: NeocortexStats,
    /// Exact per-section `.eng` serialized byte breakdown.
    pub(crate) codec: CodecBreakdown,
    /// Estimated total resident RAM footprint in bytes across all subsystems.
    #[get(type(copy))]
    pub(crate) estimated_ram_bytes: usize,
}

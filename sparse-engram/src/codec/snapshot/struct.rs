use super::*;

/// Complete canonical serializable state snapshot of an Engram brain instance.
#[derive(Clone, Data, Debug, Default, Eq, PartialEq)]
pub struct BrainSnapshot {
    /// Active brain configuration persisted with the snapshot.
    pub(crate) config: BrainConfig,
    /// Total number of temporal observation steps completed.
    #[get(type(copy))]
    pub(crate) step_count: u64,
    /// Internal 64-bit SplitMix64 state of the brain-level RNG.
    #[get(type(copy))]
    pub(crate) rng_state: u64,
    /// Signed exponential moving-average reward baseline in basis points.
    #[get(type(copy))]
    pub(crate) reward_baseline_bps: i16,
    /// Current neuromodulatory tone (`ACh`, `NE`, `DA`).
    pub(crate) modulator: NeuromodulatorState,
    /// Identifier of the most recently recorded temporal episode, if any.
    #[get(type(copy))]
    pub(crate) last_episode_id: Option<u32>,
    /// Canonical bidirectional string lexicon.
    pub(crate) lexicon: Lexicon,
    /// Canonical hippocampal episodic memory state.
    pub(crate) hippocampus: HippocampusState,
    /// Canonical neocortical semantic memory state.
    pub(crate) neocortex: NeocortexState,
    /// Canonical cortical dendritic segment and temporal-activity state.
    pub(crate) cortex: CortexState,
}

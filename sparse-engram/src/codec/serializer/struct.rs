use super::*;

/// Zero-sized namespace implementing canonical `.eng` binary serialization and validation.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct EngramCodec;

/// Borrowed view of validated brain state shared by snapshot serialization and zero-alloc sizing.
#[derive(Debug)]
pub(crate) struct BrainEncodeView<'a> {
    /// Active brain configuration persisted with the snapshot.
    pub(crate) config: &'a BrainConfig,
    /// Total number of temporal observation steps completed.
    pub(crate) step_count: u64,
    /// Internal 64-bit SplitMix64 state of the brain-level RNG.
    pub(crate) rng_state: u64,
    /// Signed exponential moving-average reward baseline in basis points.
    pub(crate) reward_baseline_bps: i16,
    /// Current neuromodulatory tone (`ACh`, `NE`, `DA`).
    pub(crate) modulator: &'a NeuromodulatorState,
    /// Identifier of the most recently recorded resident temporal episode, if any.
    pub(crate) last_episode_id: Option<u32>,
    /// Canonical bidirectional string lexicon.
    pub(crate) lexicon: &'a Lexicon,
    /// Validated hippocampal episodic memory store.
    pub(crate) hippocampus: &'a Hippocampus,
    /// Validated neocortical semantic memory store.
    pub(crate) neocortex: &'a Neocortex,
    /// Validated cortical dendritic segment and temporal-activity store.
    pub(crate) cortex: &'a Cortex,
}

/// Validated, already-constructed brain components decoded from canonical `.eng` bytes.
#[derive(Debug)]
pub(crate) struct DecodedBrainParts {
    /// Validated brain configuration restored from the snapshot.
    pub(crate) config: BrainConfig,
    /// Total number of temporal observation steps completed.
    pub(crate) step_count: u64,
    /// Internal 64-bit SplitMix64 state of the brain-level RNG.
    pub(crate) rng_state: u64,
    /// Signed exponential moving-average reward baseline in basis points.
    pub(crate) reward_baseline_bps: i16,
    /// Current neuromodulatory tone (`ACh`, `NE`, `DA`).
    pub(crate) modulator: NeuromodulatorState,
    /// Identifier of the most recently recorded temporal episode, if any.
    pub(crate) last_episode_id: Option<u32>,
    /// Canonical bidirectional string lexicon.
    pub(crate) lexicon: Lexicon,
    /// Validated hippocampal episodic memory store with rebuilt derived indices.
    pub(crate) hippocampus: Hippocampus,
    /// Validated neocortical semantic memory store with rebuilt derived indices.
    pub(crate) neocortex: Neocortex,
    /// Validated cortical dendritic memory store with rebuilt derived indices.
    pub(crate) cortex: Cortex,
}

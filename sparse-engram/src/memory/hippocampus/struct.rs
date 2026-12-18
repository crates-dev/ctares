use super::*;

/// Fast one-shot episodic memory store backed by an inverted bit index and temporal links.
#[derive(Clone, Debug, Default, Eq, Getter, GetterMut, PartialEq)]
pub struct Hippocampus {
    /// Fixed SDR geometry enforced on all stored episodes and recall queries.
    #[get_mut(skip)]
    pub(crate) sdr_config: SdrConfig,
    /// Capacity, reconsolidation, and recall blending parameters.
    #[get_mut(skip)]
    pub(crate) config: HippocampusConfig,
    /// Next monotonically assigned episode identifier.
    #[get(pub(crate), type(copy))]
    #[get_mut(pub(crate))]
    pub(crate) next_id: u32,
    /// Maximum timestamp observed across all stored or recorded episodes.
    #[get(pub(crate), type(copy))]
    #[get_mut(pub(crate))]
    pub(crate) max_timestamp: u64,
    /// Retained episodes ordered deterministically by ascending identifier.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    pub(crate) episodes: BTreeMap<u32, Episode>,
    /// Derived inverted posting-list index over episode `pattern` SDRs.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    pub(crate) index: InvertedBitIndex,
}

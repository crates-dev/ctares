use super::*;

/// Sparse dendritic segment owned by a single cortical cell.
#[derive(Clone, Data, Debug, Default, Eq, Hash, New, PartialEq)]
pub struct DendriticSegment {
    /// Unique monotonic segment identifier within the cortex.
    #[get(type(copy))]
    pub(crate) id: u32,
    /// Postsynaptic cell identifier (`column * cells_per_column + row`).
    #[get(type(copy))]
    pub(crate) cell: u16,
    /// Dendritic compartment kind (`Distal` or `Apical`).
    #[get(type(copy))]
    pub(crate) kind: SegmentKind,
    /// Reward-modulated prediction ranking bias in `-100..=100`.
    #[get(type(copy))]
    pub(crate) value_bias: i8,
    /// Strictly ascending, unique synapses ordered by presynaptic index.
    pub(crate) synapses: Vec<Synapse>,
}

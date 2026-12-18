use super::*;

/// Decaying synaptic eligibility trace linking a recent distal activation to delayed reward.
#[derive(Clone, Data, Debug, Default, Eq, New, PartialEq)]
pub(crate) struct EligibilityTrace {
    /// Identifier of the tagged distal dendritic segment.
    #[get(type(copy))]
    pub(crate) segment_id: u32,
    /// Remaining eligibility trace strength in basis points (`0..=10_000`).
    #[get(type(copy))]
    pub(crate) strength_bps: u16,
    /// Sorted unique presynaptic cells that were active when the trace was recorded.
    pub(crate) active_presynaptic: Vec<u16>,
}
